package main

import (
	"encoding/json"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/localsecurity"
	"github.com/kanivet/backend/internal/mcp"
	"github.com/kanivet/backend/internal/mcp/mcpreg"
)

func TestMCPIsolatedAndAuthenticated(t *testing.T) {
	dir := t.TempDir()
	svc, err := openNativeMCP(dir, mcp.Deps{})
	if err != nil {
		t.Fatal(err)
	}
	desktopMCP = svc
	localsecurity.SetSessionSecret("fixture-session")
	t.Cleanup(func() { desktopMCP = nil; localsecurity.SetSessionSecret("") })
	s := svc.Store().Settings()
	if s.Enabled || s.AllowWrites || s.AllowExec || s.Token == "" {
		t.Fatal("MCP must start disabled with a dedicated token")
	}
	r := gin.New()
	svc.Mount(r)
	r.Use(localsecurity.SessionSecretMiddleware())
	nativeMCPRoutes(r.Group("/api/v1"))
	request := func(method, path, body string, auth bool, code int) string {
		req := httptest.NewRequest(method, path, strings.NewReader(body))
		req.RemoteAddr = "127.0.0.1:12345"
		if auth {
			req.Header.Set("X-Session-Secret", "fixture-session")
		}
		w := httptest.NewRecorder()
		r.ServeHTTP(w, req)
		if w.Code != code {
			t.Errorf("%s %s expected %d got %d", method, path, code, w.Code)
		}
		return w.Body.String()
	}
	request("POST", "/mcp-readonly", "", false, 503)
	request("GET", "/api/v1/mcp/status", "", false, 403)
	request("PUT", "/api/v1/mcp/settings", `{"enabled":true}`, false, 403)
	request("POST", "/api/v1/workspace/mcp", "{}", false, 403)
	request("PUT", "/api/v1/mcp/settings", `{"enabled":true}`, true, 200)
	request("POST", "/mcp-readonly", "", false, 401)
	svc.Store().Observe(mcpreg.Record{Time: time.Now(), Client: "fixture", Tool: "sample", OK: true})
	info := request("POST", "/api/v1/workspace/mcp", `{"cluster":"offline"}`, true, 200)
	var v map[string]any
	if json.Unmarshal([]byte(info), &v) != nil || v["activeCluster"] != "offline" || v["live"] != true || v["allowWrites"] != false || strings.Contains(info, s.Token) || v["calls"] != nil {
		t.Fatal("poll must report activity without disclosing credentials or call detail")
	}
	request("POST", "/api/v1/mcp/token/rotate", "{}", true, 200)
	if svc.Token() == s.Token {
		t.Fatal("token rotation did not update the isolated store")
	}
	request("PUT", "/api/v1/mcp/settings", `{"enabled":false}`, true, 200)
	request("POST", "/mcp", "", false, 503)
}
func TestMCPInvalidProfileRemainsDisabled(t *testing.T) {
	dir := t.TempDir()
	if err := os.WriteFile(filepath.Join(dir, "mcp.json"), []byte("{}"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err := openNativeMCP(dir, mcp.Deps{}); err == nil {
		t.Fatal("invalid profile unexpectedly enabled MCP")
	}
}
