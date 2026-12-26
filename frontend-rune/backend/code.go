package main

// Only save metadata for an explicit selection from a current local Space.
// LocationStore.Add also walks the folder and invokes Git, neither of which is
// necessary to register a mapping here. Review stays on /workspace/spaces/review.
import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"time"
	"unicode/utf8"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/mcp/investigate"
)

var codeLocationsMu sync.Mutex
var chartLabel = regexp.MustCompile("^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$")

type locationInput struct {
	Op, Address, Path, Remote, Charts string
	Confirm                           bool
	Hints                             investigate.SourceHints
}

func locationURL(raw string) bool {
	u, err := url.Parse(raw)
	return err == nil && len(raw) < 1024 && u.Scheme == "https" && u.Hostname() != "" && u.User == nil && u.RawQuery == "" && u.Fragment == "" && u.Path != ""
}

func selectedLocation(ctx context.Context, in locationInput) (investigate.CodeLocation, error) {
	var loc investigate.CodeLocation
	if !spaceAddress.MatchString(in.Address) || strings.Contains(in.Address, "/") || !filepath.IsAbs(in.Path) || filepath.Clean(in.Path) != in.Path || filepath.Dir(in.Path) == in.Path || strings.ContainsAny(in.Path, "\x00\n\r") || len(in.Path) > 8192 || !utf8.ValidString(in.Path) {
		return loc, errors.New("Choose a local project folder from Spaces.")
	}
	loc.Path = in.Path
	loc.Name = filepath.Base(in.Path)
	if in.Remote != "" {
		if !locationURL(in.Remote) {
			return loc, errors.New("Use an HTTPS repository URL without credentials, parameters or fragments.")
		}
		loc.Remotes = []string{in.Remote}
	}
	for _, raw := range strings.Split(in.Charts, ",") {
		chart := strings.TrimSpace(raw)
		if chart == "" {
			continue
		}
		if len(loc.Charts) >= 24 || !chartLabel.MatchString(chart) {
			return loc, errors.New("Use up to 24 comma-separated Helm chart names.")
		}
		loc.Charts = append(loc.Charts, chart)
	}
	ctx, cancel := context.WithTimeout(ctx, 6*time.Second)
	defer cancel()
	raw, err := spaceRequest(ctx, "terminal.list", gin.H{})
	var data struct{ Terminals []spaceSession }
	if err != nil || json.Unmarshal(raw, &data) != nil {
		return loc, errors.New("Could not verify local Spaces. Refresh and retry.")
	}
	for _, terminal := range data.Terminals {
		if terminal.Address == in.Address && terminal.summary()["cwd"] == in.Path {
			return loc, nil
		}
	}
	return loc, errors.New("The selected Space has moved or closed. Choose it again.")
}

const locationLimit = 1024 * 1024

func savedLocations(path string) ([]investigate.CodeLocation, error) {
	locations := []investigate.CodeLocation{}
	entry, err := os.Lstat(path)
	if os.IsNotExist(err) {
		return locations, nil
	}
	if err != nil || !entry.Mode().IsRegular() || entry.Size() > locationLimit {
		return nil, errors.New("Invalid location settings.")
	}
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer file.Close()
	opened, err := file.Stat()
	if err != nil || !os.SameFile(entry, opened) {
		return nil, errors.New("Location settings changed.")
	}
	raw, err := io.ReadAll(io.LimitReader(file, locationLimit+1))
	if err != nil || len(raw) > locationLimit || json.Unmarshal(raw, &locations) != nil || locations == nil {
		return nil, errors.New("Invalid location settings.")
	}
	return locations, nil
}

func saveLocations(path string, locations []investigate.CodeLocation) error {
	raw, err := json.MarshalIndent(locations, "", "  ")
	if err != nil || len(raw) > locationLimit {
		return errors.New("Too many code locations.")
	}
	dir := filepath.Dir(path)
	if err := os.MkdirAll(dir, 0700); err != nil {
		return err
	}
	f, err := os.CreateTemp(dir, ".locations-*")
	if err != nil {
		return err
	}
	defer os.Remove(f.Name())
	_, writeErr := f.Write(raw)
	closeErr := f.Close()
	if writeErr != nil {
		return writeErr
	}
	if closeErr != nil {
		return closeErr
	}
	return os.Rename(f.Name(), path)
}

func codeLocations(c *gin.Context) {
	c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 32<<10)
	var in locationInput
	if c.ShouldBindJSON(&in) != nil || (in.Op != "list" && in.Op != "add" && in.Op != "remove") {
		c.JSON(400, gin.H{"error": "Unknown code location request."})
		return
	}
	if in.Op != "list" && (!in.Confirm || in.Path == "") {
		c.JSON(400, gin.H{"error": "Confirm the selected location first."})
		return
	}
	home, err := os.UserHomeDir()
	if err != nil {
		c.JSON(500, gin.H{"error": "The settings folder is unavailable."})
		return
	}
	path := filepath.Join(home, ".kanivet-workspace-actions", "ai", "code-locations.json")
	var selected investigate.CodeLocation
	if in.Op == "add" {
		selected, err = selectedLocation(c.Request.Context(), in)
		if err != nil {
			c.JSON(400, gin.H{"error": err.Error()})
			return
		}
	}
	codeLocationsMu.Lock()
	defer codeLocationsMu.Unlock()
	locations, err := savedLocations(path)
	if err != nil {
		c.JSON(409, gin.H{"error": "Could not read the native code locations. No settings changed."})
		return
	}
	if in.Op != "list" {
		index := -1
		for i, l := range locations {
			if l.Path == in.Path {
				index = i
				break
			}
		}
		if in.Op == "remove" {
			if index < 0 {
				c.JSON(409, gin.H{"error": "Location no longer saved. Refresh the list."})
				return
			}
			locations = append(locations[:index], locations[index+1:]...)
		} else if index >= 0 {
			locations[index] = selected
		} else {
			locations = append(locations, selected)
		}
		if err := saveLocations(path, locations); err != nil {
			c.JSON(500, gin.H{"error": "Could not save code locations."})
			return
		}
	}
	// Never echo credentials if another client has populated a remote.
	for i, loc := range locations {
		locations[i].Remotes = nil
		for _, raw := range loc.Remotes {
			if locationURL(raw) {
				locations[i].Remotes = append(locations[i].Remotes, raw)
			}
		}
	}
	c.JSON(200, gin.H{"locations": locations, "suggestions": investigate.Suggest(locations, in.Hints)})
}
