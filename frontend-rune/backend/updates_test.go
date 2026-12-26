package main

import (
	"encoding/json"
	"testing"
)

func TestWorkspaceReleaseSelection(t *testing.T) {
	var rows []publicRelease
	err := json.Unmarshal([]byte(`[
 {"assets":[{"name":"Kanivet-9.2.3-arm64.dmg","size":20,"state":"uploaded"},{"name":"kanivet-workspace-4.2.5-macos-x64.zip","size":100,"state":"uploaded"}]},
 {"draft":true,"assets":[{"name":"kanivet-workspace-9.9.9-macos-arm64.zip","size":100,"state":"uploaded"}]},
 {"assets":[{"name":"kanivet-workspace-0.15.12-macos-arm64.zip","size":10,"state":"uploaded"},{"name":"kanivet-workspace-0.15.9-macos-arm64.dmg","size":20,"state":"uploaded"},{"name":"kanivet-workspace-0.17.0-macos-arm64.zip","size":0,"state":"starter"}]}
 ]`), &rows)
	if err != nil {
		t.Fatal(err)
	}
	if got := latestWorkspace(rows[:2]); got != "" {
		t.Fatalf("offered %s", got)
	}
	if got := latestWorkspace(rows); got != "0.15.12" {
		t.Fatalf("unexpected result %q", got)
	}
}
