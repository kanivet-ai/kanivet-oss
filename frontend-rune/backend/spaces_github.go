package main

// GitHub reads are deliberately separate from local file and diff previews.
// The CLI owns its account. The application never obtains an auth token.
import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/gin-gonic/gin"
)

var (
	githubOwner = regexp.MustCompile("^[A-Za-z0-9][A-Za-z0-9-]{0,38}$")
	githubName  = regexp.MustCompile("^[A-Za-z0-9_.-]{1,100}$")
	githubSHA   = regexp.MustCompile("^[a-f0-9]{40}$")
)

func githubRepository(s string) bool {
	owner, name, ok := strings.Cut(s, "/")
	return ok && githubOwner.MatchString(owner) && !strings.HasSuffix(owner, "-") &&
		githubName.MatchString(name) && name != "." && name != ".."
}

// Accept canonical GitHub URLs only. Reject embedded credentials, alternate
// ports, redirects via another host, path escapes and multi-valued origins.
func githubOrigin(raw string) string {
	raw = strings.TrimSuffix(strings.TrimSuffix(raw, "\n"), "\r")
	for _, prefix := range []string{"https://github.com/", "git@github.com:", "ssh://git@github.com/"} {
		if repo, ok := strings.CutPrefix(raw, prefix); ok {
			repo = strings.TrimSuffix(strings.TrimSuffix(repo, "/"), ".git")
			if githubRepository(repo) {
				return repo
			}
		}
	}
	return ""
}

func (r spaceReview) validGitHub() bool {
	if strings.Contains(r.Address, "/") || r.File != "" || r.Group != "" {
		return false
	}
	switch r.View {
	case "github":
		return r.Repository == "" && r.Login == "" && r.Pull == 0 && r.Commit == ""
	case "github-account", "github-pulls", "github-files":
		if r.Root == "" || !githubRepository(r.Repository) {
			return false
		}
		if r.View == "github-account" {
			return r.Login == "" && r.Pull == 0 && r.Commit == ""
		}
		if !githubOwner.MatchString(r.Login) {
			return false
		}
		if r.View == "github-pulls" {
			return r.Pull == 0 && r.Commit == ""
		}
		return r.Pull > 0 && r.Pull <= 2147483647 && githubSHA.MatchString(r.Commit)
	}
	return false
}

type githubBuffer struct{ data bytes.Buffer }

func (b *githubBuffer) Write(p []byte) (int, error) {
	if b.data.Len()+len(p) > 4<<20 {
		return 0, errors.New("GitHub response exceeds the preview limit")
	}
	return b.data.Write(p)
}

// Only fixed gh api GET requests use this helper. Never run from a checkout,
// inherit token overrides, print CLI stderr, launch a browser or prompt.
func githubRead(ctx context.Context, endpoint, projection string, out any) error {
	binary, err := exec.LookPath("gh")
	if err != nil || !filepath.IsAbs(binary) {
		return errors.New("Install GitHub CLI (gh), then try again.")
	}
	cmd := exec.CommandContext(ctx, binary, "api", "--hostname", "github.com", "--method", "GET", "--jq", projection, endpoint)
	cmd.Dir = os.TempDir()
	cmd.Env = []string{"GH_HOST=github.com", "GH_PROMPT_DISABLED=1", "GH_NO_UPDATE_NOTIFIER=1", "GH_NO_EXTENSION_UPDATE_NOTIFIER=1", "NO_COLOR=1"}
	for _, key := range []string{"HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "SYSTEMROOT", "XDG_CONFIG_HOME", "GH_CONFIG_DIR", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"} {
		if v := os.Getenv(key); v != "" {
			cmd.Env = append(cmd.Env, key+"="+v)
		}
	}
	var buf githubBuffer
	cmd.Stdout = &buf
	if cmd.Run() != nil || json.Unmarshal(buf.data.Bytes(), out) != nil {
		return errors.New("GitHub CLI could not complete the read. Check your github.com account, repository access and connection.")
	}
	return nil
}

func (r spaceReview) github(ctx context.Context, repo string, out gin.H, read func(context.Context, string, string, any) error) (gin.H, error) {
	if !githubRepository(repo) || !r.validGitHub() {
		return nil, errors.New("A local checkout with a github.com origin is required.")
	}
	out["repository"] = repo
	if r.View == "github" {
		return out, nil
	}
	if repo != r.Repository {
		return nil, errors.New("The repository changed. Reopen the GitHub tab.")
	}
	var account struct{ Login string }
	if err := read(ctx, "user", "{login: .login}", &account); err != nil {
		return nil, err
	}
	if !githubOwner.MatchString(account.Login) {
		return nil, errors.New("No active github.com account. Sign in with GitHub CLI outside Kanivet.")
	}
	out["login"] = account.Login
	if r.View == "github-account" {
		return out, nil
	}
	if account.Login != r.Login {
		return nil, errors.New("The active GitHub account changed. Reconnect before reviewing.")
	}
	// Do not display data if another process switched the CLI identity
	// while reading the repository.
	confirm := func() error {
		var current struct{ Login string }
		if err := read(ctx, "user", "{login: .login}", &current); err != nil {
			return err
		}
		if current.Login != r.Login {
			return errors.New("The active GitHub account changed. Reconnect before reviewing.")
		}
		return nil
	}
	path := "repos/" + repo + "/pulls"
	if r.View == "github-pulls" {
		var pulls []json.RawMessage
		err := read(ctx, path+"?state=open&per_page=50", "map({number,title,author:.user.login,date:.updated_at,draft,head:.head.ref,base:.base.ref,sha:.head.sha})", &pulls)
		if err != nil {
			return nil, err
		}
		if err := confirm(); err != nil {
			return nil, err
		}
		out["pulls"] = pulls
		return out, nil
	}
	path += fmt.Sprintf("/%d", r.Pull)
	var head struct {
		SHA, State string
		Count      int
	}
	verify := func() error {
		if err := read(ctx, path, "{sha:.head.sha,state,count:.changed_files}", &head); err != nil {
			return err
		}
		if head.State != "open" || head.SHA != r.Commit {
			return errors.New("The pull request changed. Refresh the list before reviewing.")
		}
		return nil
	}
	if err := verify(); err != nil {
		return nil, err
	}
	var files []json.RawMessage
	if err := read(ctx, path+"/files?per_page=100", "map({filename,previous_filename,status,additions,deletions,patch})", &files); err != nil {
		return nil, err
	}
	if err := verify(); err != nil {
		return nil, err
	}
	if err := confirm(); err != nil {
		return nil, err
	}
	out["files"], out["pull"], out["sha"], out["count"] = files, r.Pull, r.Commit, head.Count
	return out, nil
}
