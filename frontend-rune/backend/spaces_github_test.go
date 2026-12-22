package main

import (
	"context"
	"encoding/json"
	"github.com/gin-gonic/gin"
	"strings"
	"testing"
)

func TestSpacesGitHubReadBoundary(t *testing.T) {
	for _, s := range []string{"git@github.com:org/demo.git\n", "ssh://git@github.com/org/demo.git", "https://github.com/org/demo/"} {
		if githubOrigin(s) != "org/demo" {
			t.Fatal("valid origin rejected")
		}
	}
	for _, s := range []string{"https://user@github.com/org/demo.git", "https://github.com.other/org/repo", "git@github.com:user/..", "https://github.com/org/demo?token=x", "ssh://git@github.com:22/org/demo", "https://github.com/org/demo\nhttps://github.com/org/other", "https://github.com/org/a%2fb"} {
		if githubOrigin(s) != "" {
			t.Fatal("ambiguous origin accepted")
		}
	}
	r := spaceReview{Address: "t1", Cwd: "/project", Root: "/project", View: "github-files", Repository: "org/demo", Login: "viewer", Pull: 9, Commit: strings.Repeat("a", 40)}
	if !r.valid() {
		t.Fatal("valid scoped PR read rejected")
	}
	for _, apply := range []func(*spaceReview){
		func(r *spaceReview) { r.Address = "ssh/t1" },
		func(r *spaceReview) { r.Repository = "org/../demo" },
		func(r *spaceReview) { r.Pull = 0 },
		func(r *spaceReview) { r.Commit = "main" },
		func(r *spaceReview) { r.Login = "" },
		func(r *spaceReview) { r.File = "checkout" },
		func(r *spaceReview) { r.View = "github-create" },
	} {
		changed := r
		apply(&changed)
		if changed.valid() {
			t.Fatal("invalid review accepted")
		}
	}
}

func TestSpacesGitHubReadSequence(t *testing.T) {
	ctx := context.Background()
	repo := "org/demo"
	r := spaceReview{Address: "t1", Cwd: "/project", Root: "/project", View: "github"}
	calls := 0
	sha := strings.Repeat("a", 40)
	login := "viewer"
	change := false
	read := func(_ context.Context, path, _ string, out any) error {
		calls++
		switch path {
		case "user":
			return json.Unmarshal([]byte(`{"login":"`+login+`"}`), out)
		case "repos/org/demo/pulls/7":
			return json.Unmarshal([]byte(`{"state":"open","sha":"`+sha+`","count":1}`), out)
		case "repos/org/demo/pulls/7/files?per_page=100":
			if change {
				sha = strings.Repeat("c", 40)
			}
			return json.Unmarshal([]byte(`[{"filename":"file"}]`), out)
		default:
			t.Fatalf("unexpected read %s", path)
		}
		return nil
	}
	if _, err := r.github(ctx, repo, gin.H{}, read); err != nil || calls != 0 {
		t.Fatal("origin initiated an external read")
	}
	r.View = "github-files"
	r.Login = "viewer"
	r.Pull = 7
	r.Commit = sha
	r.Repository = repo
	if _, err := r.github(ctx, "other/demo", gin.H{}, read); err == nil || calls != 0 {
		t.Fatal("origin drift accepted")
	}
	if result, err := r.github(ctx, repo, gin.H{}, read); err != nil || calls != 5 || result["files"] == nil {
		t.Fatal("missing bounded revision and identity checks")
	}
	change = true
	if result, err := r.github(ctx, repo, gin.H{}, read); err == nil || result != nil {
		t.Fatal("revision drift exposed a patch")
	}
	login = "other"
	calls = 0
	if _, err := r.github(ctx, repo, gin.H{}, read); err == nil || calls != 1 {
		t.Fatal("repository read despite account drift")
	}
}
