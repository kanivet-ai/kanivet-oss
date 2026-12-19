package mcp

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"

	mcpsdk "github.com/modelcontextprotocol/go-sdk/mcp"
)

func TestTenantTools(t *testing.T) {
	var mu sync.Mutex
	var writes []string
	tenant := ""
	router := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		defer mu.Unlock()
		if r.URL.Path != "/api/v1/metrics/settings" || r.URL.Query().Get("cluster") != "sandbox" {
			t.Errorf("unexpected request %s", r.URL)
			http.NotFound(w, r)
			return
		}
		if r.Method == http.MethodPut {
			var fields map[string]string
			if err := json.NewDecoder(r.Body).Decode(&fields); err != nil || len(fields) != 1 {
				t.Errorf("unexpected payload %v", fields)
			}
			tenant = fields["mimirTenant"]
			writes = append(writes, tenant)
		}
		json.NewEncoder(w).Encode(map[string]string{"clusterName": "sandbox", "mimirTenant": tenant, "mimirService": "gateway"})
	})
	s, err := New(t.TempDir(), Deps{Router: router})
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	for _, full := range []bool{false, true} {
		srv := httptest.NewServer(s.Handler(full))
		defer srv.Close()
		cs, err := mcpsdk.NewClient(&mcpsdk.Implementation{Name: "fixture"}, nil).Connect(ctx, &mcpsdk.StreamableClientTransport{Endpoint: srv.URL, HTTPClient: &http.Client{Transport: bearer{s.Token(), http.DefaultTransport}}}, nil)
		if err != nil {
			t.Fatal(err)
		}
		defer cs.Close()
		call := func(tool string, args map[string]any) bool {
			args["cluster"] = "sandbox"
			res, err := cs.CallTool(ctx, &mcpsdk.CallToolParams{Name: tool, Arguments: args})
			return err == nil && !res.IsError
		}
		if !call("get_mimir_settings", map[string]any{}) || !call("suggest_mimir_tenant", map[string]any{"tenant": "team-a"}) {
			t.Fatal("read or suggest failed")
		}
		if items := s.suggestions.pending(""); len(items) != 1 || items[0].Tenant != "team-a" {
			t.Fatal(items)
		}
		if call("set_mimir_tenant", map[string]any{"tenant": "a|b"}) || call("set_mimir_tenant", map[string]any{}) {
			t.Fatal("accepted invalid tenant")
		}
		if call("set_mimir_tenant", map[string]any{"tenant": "team-a"}) != full {
			t.Fatal("wrong write permission", full)
		}
		if full && !call("set_mimir_tenant", map[string]any{"tenant": ""}) {
			t.Fatal("clear failed")
		}
	}
	mu.Lock()
	defer mu.Unlock()
	if len(writes) != 2 || writes[0] != "team-a" || writes[1] != "" {
		t.Fatal(writes)
	}
}
