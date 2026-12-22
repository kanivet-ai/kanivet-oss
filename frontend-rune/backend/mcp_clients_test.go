package main

import (
	"github.com/kanivet/backend/internal/mcp/install"
	"testing"
	"time"
)

func TestNativeClientReview(t *testing.T) {
	target := install.Target{Token: "fixture", ReadOnlyURL: "http://127.0.0.1:101/fixture"}
	rows := clientRows([]install.Status{
		{ID: "codex", State: install.StateOutdated, Mode: install.ModeReadOnly, CanInstall: true, Deeplink: "never-return", Detail: "fixture"},
		{ID: "claude-desktop", State: install.StateOutdated, Mode: install.ModeFull, CanInstall: true},
		{ID: "claude-code", State: install.StateBlocked, CanInstall: true},
	}, target.Token)
	if rows[0].Deeplink != "" || rows[0].Detail == "fixture" || rows[1].CanInstall {
		t.Fatal("unsafe client details")
	}
	// Plans are pure descriptions. No user home, discovery, file or command access.
	m := install.New(install.Env{Home: "/lab/empty", GOOS: "darwin"})
	for _, id := range []string{"claude-desktop", "claude-code", "unknown"} {
		if len(clientPlans(m, target, rows, id, "install", install.ModeFull)) != 0 {
			t.Fatal(id)
		}
	}
	p := clientPlans(m, target, rows, "", "update-all", install.ModeFull)
	if len(p) != 1 || p[0].Client.ID != "codex" || p[0].Mode != install.ModeReadOnly || !p[0].Plan.Backup {
		t.Fatal("incorrect update scope")
	}
	if len(clientPlans(m, target, rows, "codex", "install", "oops")) != 0 {
		t.Fatal("bad mode")
	}
}
func TestNativeClientApproval(t *testing.T) {
	now := time.Unix(100, 0)
	target := install.Target{Token: "A"}
	newReview := func() clientApproval {
		return clientApproval{"opaque", now.Add(time.Minute), target, []clientChange{{}}}
	}
	a := newReview()
	if a.take("", target, now) != nil || a.take("opaque", target, now) == nil || a.take("opaque", target, now) != nil {
		t.Fatal("single use")
	}
	a = newReview()
	if a.take("opaque", target, now.Add(time.Minute)) != nil {
		t.Fatal("expired")
	}
	a = newReview()
	if a.take("opaque", install.Target{Token: "B"}, now) != nil {
		t.Fatal("changed endpoint")
	}
}
