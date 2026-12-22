package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/mcp/investigate"
)

func TestLogReviewPreview(t *testing.T) {
	r := gin.New()
	chatRoutes(r.Group("/api/v1"))
	for _, tc := range []struct {
		name, selected string
		ok             bool
	}{
		{"none", " \t\n", false},
		{"lines50", strings.Repeat("x\n", 49) + "y", true},
		{"lines51", strings.Repeat("x\n", 50) + "y", false},
		{"UTF16atLimit", " " + strings.Repeat("😀", 3000) + "\n", true},
		{"UTF16overLimit", strings.Repeat("😀", 3000) + "z", false},
		{"oversized", strings.Repeat("x", 70000), false},
		{"redact", "ok\nsecret: sample-secret-value\nBearer fixture-token-123456\npassword=fixture-password\nend", true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			body, _ := json.Marshal(logSelection{Cluster: "demo-west", Namespace: "shop", Name: "fixture", Container: "api", Previous: true, Text: tc.selected})
			rec := httptest.NewRecorder()
			req := httptest.NewRequest(http.MethodPost, "/api/v1/workspace/log-review", strings.NewReader(string(body)))
			req.Header.Set("Content-Type", "application/json")
			r.ServeHTTP(rec, req)
			if !tc.ok {
				if rec.Code != 400 || strings.Contains(rec.Body.String(), "context") {
					t.Fatal("invalid selection accepted")
				}
				return
			}
			var out struct{ Context []investigate.ContextChip }
			if rec.Code != 200 || json.Unmarshal(rec.Body.Bytes(), &out) != nil || len(out.Context) != 2 {
				t.Fatalf("invalid preview response %d", rec.Code)
			}
			chip := out.Context[1]
			if out.Context[0].Type != "cluster" || chip.Cluster != "demo-west" || chip.Type != "text" || !strings.HasPrefix(chip.Label, "Previous logs · shop · fixture · api · selected ") {
				t.Fatal("wrong preview scope")
			}
			if tc.name == "redact" {
				if !strings.HasPrefix(chip.Text, "ok\n") || !strings.HasSuffix(chip.Text, "\nend") || strings.Count(chip.Text, "<redacted>") != 3 || strings.Contains(chip.Text, "fixture-") || strings.Contains(chip.Text, "sample-secret-value") {
					t.Fatal("preview not redacted")
				}
			} else if chip.Text != strings.TrimSpace(tc.selected) {
				t.Fatal("changed selected text")
			}
			if _, err := checkedLogChip("other", chip); err == nil {
				t.Fatal("cross-cluster attachment accepted")
			}
			chip.IncludeYAML = true
			if _, err := checkedLogChip("demo-west", chip); err == nil {
				t.Fatal("live attachment accepted")
			}
		})
	}
}
