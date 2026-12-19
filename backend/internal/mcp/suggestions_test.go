package mcp

import (
	"context"
	"fmt"
	"math"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/kanivet/backend/internal/k8s"
	"github.com/kanivet/backend/internal/metrics"
	mcpsdk "github.com/modelcontextprotocol/go-sdk/mcp"
)

func TestDesktopSuggestion(t *testing.T) {
	api := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != "GET" || r.URL.Path != "/api/v1/namespaces/demo/pods/web" {
			t.Errorf("unexpected request %s %s", r.Method, r.URL.Path)
			http.NotFound(w, r)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		fmt.Fprint(w, `{"apiVersion":"v1","kind":"Pod","metadata":{"name":"web","namespace":"demo","uid":"original"},"spec":{"containers":[{"name":"api"}]}}`)
	}))
	defer api.Close()
	dir := t.TempDir()
	t.Setenv("HOME", dir)
	path := filepath.Join(dir, "config")
	t.Setenv("KUBECONFIG", path)
	if err := os.WriteFile(path, []byte(fmt.Sprintf(`apiVersion: v1
kind: Config
clusters:
- name: sandbox
  cluster:
    server: %s
contexts:
- name: sandbox
  context:
    cluster: sandbox
    user: tester
current-context: sandbox
users:
- name: tester
  user: {}
`, api.URL)), 0600); err != nil {
		t.Fatal(err)
	}
	s, err := New(dir, Deps{K8s: k8s.NewClient()})
	if err != nil {
		t.Fatal(err)
	}
	srv := httptest.NewServer(s.Handler(false))
	defer srv.Close()
	ctx := context.Background()
	cs, err := mcpsdk.NewClient(&mcpsdk.Implementation{Name: "fixture"}, nil).Connect(ctx, &mcpsdk.StreamableClientTransport{Endpoint: srv.URL, HTTPClient: &http.Client{Transport: bearer{s.Token(), http.DefaultTransport}}}, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer cs.Close()
	for i := 0; i < 2; i++ {
		res, err := cs.CallTool(ctx, &mcpsdk.CallToolParams{Name: "open_resource", Arguments: map[string]any{"cluster": "sandbox", "kind": "Pod", "namespace": "demo", "name": "web", "view": "previous_logs"}})
		if err != nil {
			t.Fatal(err)
		}
		if res.IsError {
			t.Fatal(res.Content[0].(*mcpsdk.TextContent).Text)
		}
	}
	items := s.suggestions.pending("")
	if len(items) != 1 || items[0].UID != "original" || items[0].Container != "api" || items[0].View != "previous_logs" {
		t.Fatal(items)
	}
	if len(s.suggestions.pending(items[0].ID)) != 0 {
		t.Fatal("dismiss failed")
	}
	res, err := cs.CallTool(ctx, &mcpsdk.CallToolParams{Name: "suggest_port_forward", Arguments: map[string]any{"cluster": "sandbox", "kind": "Pod", "namespace": "demo", "name": "web", "port": 8080, "browser": "http"}})
	if err != nil || res.IsError {
		t.Fatalf("suggest port forward: %v %v", res, err)
	}
	if offers := s.suggestions.pending(""); len(offers) != 1 || offers[0].Port != 8080 || offers[0].Browser != "http" || offers[0].UID != "original" {
		t.Fatal(offers)
	}
	q := suggestionQueue{items: []suggestion{{ID: "old", Expires: time.Now().Add(-time.Minute)}}}
	if len(q.pending("")) != 0 {
		t.Fatal("expired offer visible")
	}
}

type chartFixture struct{}

func (chartFixture) DetectProvider(_, p string) (*metrics.ProviderInfo, error) {
	return &metrics.ProviderInfo{Found: true, Namespace: "monitoring", Service: p}, nil
}
func (chartFixture) QueryMetrics(_ context.Context, _, p string, q metrics.MetricQuery) (*metrics.MetricResponse, error) {
	v := metrics.Samples{math.NaN(), math.Inf(1)}
	if p == "mimir" && q.TimeRange == "1h" {
		v = append(v, 0)
	}
	return &metrics.MetricResponse{Values: v}, nil
}
func TestChartProposal(t *testing.T) {
	chart, err := findChart(context.Background(), chartFixture{}, suggestion{}, configureArgs{})
	if err != nil || chart.Provider != "mimir" || chart.Range != "1h" || chart.Samples != 1 {
		t.Fatal(chart, err)
	}
	for _, args := range []configureArgs{{Provider: "prometheus"}, {Range: "15m"}, {Metric: "invalid"}} {
		if _, err := findChart(context.Background(), chartFixture{}, suggestion{}, args); err == nil {
			t.Error("suggestion with no usable data", args)
		}
	}
}
