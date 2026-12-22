package main

import (
	"encoding/json"
	"io"
	"net/http"
	"regexp"
	"strconv"
	"time"

	"github.com/gin-gonic/gin"
)

// Only show native Apple silicon packages. Do not treat Electron's published
// version or an untrusted release URL as an installer for the native binary.
var workspaceMac = regexp.MustCompile("^kanivet-workspace-([0-9]{1,6})\\.([0-9]{1,6})\\.([0-9]{1,6})-macos-arm64\\.(dmg|zip)$")

type publicRelease struct {
	Draft      bool `json:"draft"`
	Prerelease bool `json:"prerelease"`
	Assets     []struct {
		Name  string `json:"name"`
		State string `json:"state"`
		Size  int64  `json:"size"`
	} `json:"assets"`
}

func latestWorkspace(releases []publicRelease) string {
	var version string
	var highest int64
	for _, release := range releases {
		if release.Draft || release.Prerelease {
			continue
		}
		for _, asset := range release.Assets {
			if asset.State != "uploaded" || asset.Size <= 0 {
				continue
			}
			parts := workspaceMac.FindStringSubmatch(asset.Name)
			if len(parts) == 0 {
				continue
			}
			var number int64
			for _, part := range parts[1:4] {
				n, _ := strconv.ParseInt(part, 10, 64)
				number = number*1000000 + n
			}
			if number > highest {
				highest = number
				version = parts[1] + "." + parts[2] + "." + parts[3]
			}
		}
	}
	return version
}

func checkWorkspaceUpdates(c *gin.Context) {
	const releases = "https://api.github.com/repos/kanivet-ai/kanivet-oss/releases?per_page=30"
	req, err := http.NewRequestWithContext(c.Request.Context(), http.MethodGet, releases, nil)
	if err != nil {
		c.AbortWithStatus(http.StatusInternalServerError)
		return
	}
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("User-Agent", "Kanivet-Workspace")
	httpClient := &http.Client{Timeout: 8 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	res, err := httpClient.Do(req)
	if err != nil {
		c.AbortWithStatusJSON(502, gin.H{"error": "Release check failed"})
		return
	}
	defer res.Body.Close()
	if res.StatusCode != http.StatusOK {
		c.AbortWithStatusJSON(502, gin.H{"error": "Release check failed"})
		return
	}
	var rows []publicRelease
	data, err := io.ReadAll(io.LimitReader(res.Body, 4<<20))
	if err != nil || json.Unmarshal(data, &rows) != nil || rows == nil {
		c.AbortWithStatusJSON(502, gin.H{"error": "Release index unreadable"})
		return
	}
	c.JSON(http.StatusOK, gin.H{"version": latestWorkspace(rows)})
}
