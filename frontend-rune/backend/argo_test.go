package main

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/argo"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
)

// This recorder has no transport, client config, or credentials.
type fakeArgo struct {
	calls       int
	name        string
	sync        argo.SyncRequest
	revision    int64
	hard, prune bool
}

func (a *fakeArgo) Sync(_ context.Context, name string, sync argo.SyncRequest) error {
	a.calls++
	a.name = name
	a.sync = sync
	return nil
}
func (a *fakeArgo) Refresh(_ context.Context, name string, hard bool) error {
	a.calls++
	a.name = name
	a.hard = hard
	return nil
}
func (a *fakeArgo) Rollback(_ context.Context, name string, id int64, prune bool) error {
	a.calls++
	a.name = name
	a.revision = id
	a.prune = prune
	return nil
}
func (a *fakeArgo) ManagedResources(_ context.Context, name string) ([]argo.ManagedResource, error) {
	a.calls++
	a.name = name
	return []argo.ManagedResource{
		{Name: "same", Kind: "Deployment", NormalizedLive: `{"metadata":{"uid":"noise","name":"same"}}`, TargetState: `{"metadata":{"name":"same"}}`},
		{Name: "modified", Kind: "Deployment", NormalizedLive: `{"spec":{"replicas":1}}`, LiveState: `{"spec":{"replicas":3}}`, TargetState: `{"spec":{"replicas":2}}`},
		{Name: "hidden", Kind: "Secret", LiveState: "never-render-this"},
	}, nil
}
func testArgoApp() (*unstructured.Unstructured, argoAction) {
	app := &unstructured.Unstructured{Object: map[string]any{
		"metadata": map[string]any{"name": "demo", "namespace": "argocd", "uid": "example", "resourceVersion": "23"},
		"spec":     map[string]any{"project": "shop", "source": map[string]any{"repoURL": "example.invalid", "helm": map[string]any{"values": "never-render-this"}}},
		"status": map[string]any{"sync": map[string]any{"status": "OutOfSync"}, "health": map[string]any{"status": "Degraded"},
			"history":   []any{map[string]any{"id": int64(4), "revision": "old", "deployedAt": "2026-01-01"}},
			"resources": []any{map[string]any{"namespace": "shop", "kind": "Deployment", "group": "apps", "name": "web"}}},
	}}
	return app, argoAction{Target: argoTarget{Cluster: "fake", Namespace: "argocd", Name: "demo", UID: "example", ResourceVersion: "23"},
		Action: "sync", Confirmed: true, Options: argo.SyncRequest{Strategy: "hook", Prune: true, DryRun: true, Revision: "main", Resources: []argo.SyncResourceRef{{Group: "apps", Kind: "Deployment", Namespace: "shop", Name: "web"}}}}
}

func TestArgoOnlyReviewedApplicationAndManagedResources(t *testing.T) {
	mock := &fakeArgo{}
	for _, change := range []func(*argoAction){
		func(q *argoAction) { q.Confirmed = false },
		func(q *argoAction) { q.Target.Namespace = "other" },
		func(q *argoAction) { q.Target.UID = "replaced" },
		func(q *argoAction) { q.Target.ResourceVersion = "old" },
		func(q *argoAction) { q.Options.Resources[0].Namespace = "different" },
		func(q *argoAction) { q.Action = "unknown" },
		func(q *argoAction) { q.Action = "rollback"; id := int64(22); q.HistoryID = &id },
	} {
		app, q := testArgoApp()
		change(&q)
		if _, err := q.execute(context.Background(), app, "argocd", mock); err == nil {
			t.Fatalf("invalid request accepted: %v", q)
		}
	}
	app, q := testArgoApp()
	if _, err := q.execute(context.Background(), app, "other", mock); err == nil {
		t.Fatal("wrong controller accepted")
	}
	if mock.calls != 0 {
		t.Fatal("unexpected API call")
	}
	if _, err := q.execute(context.Background(), app, "argocd", mock); err != nil {
		t.Fatal(err)
	}
	if mock.calls != 1 || mock.name != "demo" || !mock.sync.DryRun || !mock.sync.Prune || mock.sync.Strategy != "hook" || mock.sync.Revision != "main" || len(mock.sync.Resources) != 1 || mock.sync.Resources[0].Name != "web" {
		t.Fatal("wrong sync scope")
	}
	q.Action = "hard-refresh"
	if _, err := q.execute(context.Background(), app, "argocd", mock); err != nil || !mock.hard {
		t.Fatal("missing hard refresh")
	}
	q.Action = "rollback"
	id := int64(4)
	q.HistoryID = &id
	if _, err := q.execute(context.Background(), app, "argocd", mock); err != nil || mock.revision != 4 || !mock.prune {
		t.Fatal("incorrect rollback")
	}
}
func TestArgoDiffAndSummary(t *testing.T) {
	app, q := testArgoApp()
	summary := argoSummary(app, true)
	if summary["syncStatus"] != "OutOfSync" || summary["health"] != "Degraded" || summary["lastSyncedAt"] != "2026-01-01" {
		t.Fatal("summary projection failed")
	}
	q.Action = "diff"
	q.Confirmed = false
	result, err := q.execute(context.Background(), app, "argocd", &fakeArgo{})
	if err != nil {
		t.Fatal(err)
	}
	rows := result["items"].([]gin.H)
	if len(rows) != 1 || rows[0]["name"] != "modified" || result["hidden"] != 1 || !strings.Contains(rows[0]["live"].(string), "replicas: 1") || !strings.Contains(rows[0]["target"].(string), "replicas: 2") {
		t.Fatal("unexpected diff")
	}
	body, _ := json.Marshal([]gin.H{result, summary})
	if strings.Contains(string(body), "never-render-this") {
		t.Fatal("secret or raw source exposed")
	}
}
