package investigate

import (
	"github.com/gin-gonic/gin"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestGuardedPatch(t *testing.T) {
	for _, kind := range []string{"merge", "strategic", "json"} {
		p := &Proposal{PatchType: kind, ReviewedCluster: "a", ReviewedVersion: "123", ReviewedUID: "old", Patch: []byte(`{"spec":{"number":9007199254740993}}`)}
		if kind == "json" {
			p.Patch = []byte(`[{"op":"add","path":"/spec/number","value":9007199254740993}]`)
		}
		if _, err := guardedPatch("b", p); err == nil {
			t.Fatal("wrong cluster accepted")
		}
		b, err := guardedPatch("a", p)
		if err != nil || !strings.Contains(string(b), "old") || !strings.Contains(string(b), "123") || !strings.Contains(string(b), "9007199254740993") {
			t.Fatal(string(b), err)
		}
	}
}

func TestChatScope(t *testing.T) {
	if err := validateScope("sbx", []ContextChip{{Cluster: "prod"}}); err == nil {
		t.Fatal("cross-cluster evidence allowed")
	}
	if err := validateScope("", []ContextChip{{IncludeYAML: true}}); err == nil {
		t.Fatal("unscoped live object allowed")
	}
	if got := scopedEndpoint("http://127.0.0.1/mcp-readonly", "testing/a&b"); got != "http://127.0.0.1/mcp-readonly?chatCluster=testing%2Fa%26b" {
		t.Fatal(got)
	}
}

func TestPreviewScopeAndRedaction(t *testing.T) {
	engine := gin.New()
	m := &ChatManager{}
	m.RegisterChatRoutes(engine.Group("/api"))
	for _, tc := range []struct {
		cluster string
		status  int
	}{{"sbx", 200}, {"prod", 400}} {
		body := `{"cluster":"sbx","context":[{"type":"text","cluster":"` + tc.cluster + `","text":"password: secret-example"}]}`
		req := httptest.NewRequest("POST", "/api/ai/context-preview", strings.NewReader(body))
		w := httptest.NewRecorder()
		engine.ServeHTTP(w, req)
		if w.Code != tc.status || strings.Contains(w.Body.String(), "secret-example") || (w.Code == 200 && !strings.Contains(w.Body.String(), "rendered")) {
			t.Fatal(w.Code, w.Body.String())
		}
	}
}
