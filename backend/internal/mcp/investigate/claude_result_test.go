package investigate

import (
	"strings"
	"testing"
)

func TestClaudeErrorIsNotAnAnswer(t *testing.T) {
	for _, line := range []string{
		`{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}`,
		`{"type":"result","subtype":"success","result":"Not logged in · Please run /login"}`,
		`{"type":"result","is_error":true,"result":"Rate limited"}`,
	} {
		p, _ := parseClaudeChatLine([]byte(line), false)
		if p.err == "" || p.final != "" {
			t.Fatalf("expected failure without answer: %+v", p)
		}
	}
	if !strings.Contains(hintFor(Agent{ID: "claude"}, "Not logged in · Please run /login"), "claude auth status") {
		t.Fatal("missing terminal guidance")
	}
	p := parseClaudeLine([]byte(`{"type":"result","is_error":false,"result":"The log says Not logged in · Please run /login"}`))
	if p.err != "" || p.final == "" {
		t.Fatal("ordinary explanation misclassified")
	}
}
