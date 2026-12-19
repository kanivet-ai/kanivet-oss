package investigate

import (
	"context"
	"fmt"
	"strings"
	"testing"
	"time"
)

type gatedReads struct {
	fakeOps
	started chan string
	release chan struct{}
}

func (f *gatedReads) FetchRedacted(ctx context.Context, cluster, kind, ns, name string) (map[string]any, error) {
	f.started <- name
	select {
	case <-ctx.Done():
		return nil, ctx.Err()
	case <-f.release:
	}
	if name == "bad" {
		return nil, fmt.Errorf("read failed")
	}
	return map[string]any{"name": name, "cluster": cluster, "note": "sensitive"}, nil
}

func TestBoundedContextReads(t *testing.T) {
	f := &gatedReads{started: make(chan string, 10), release: make(chan struct{})}
	m := &ChatManager{ops: f}
	var chips []ContextChip
	for _, name := range []string{"a", "b", "a", "bad", "d", "e"} {
		chips = append(chips, ContextChip{Type: "resource", Kind: "Pod", Name: name, IncludeYAML: true})
	}
	result := make(chan []ContextChip, 1)
	go func() {
		result <- m.enrichChips(context.Background(), "sandbox", chips, func(s string) string { return strings.ReplaceAll(s, "sensitive", "REDACTED") })
	}()
	for range 4 {
		select {
		case <-f.started:
		case <-time.After(2 * time.Second):
			close(f.release)
			t.Fatal("reads did not overlap")
		}
	}
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	skipped := make(chan []ContextChip, 1)
	go func() { skipped <- m.enrichChips(ctx, "sandbox", chips[:1], nil) }()
	select {
	case out := <-skipped:
		if !strings.Contains(out[0].Text, "canceled") {
			t.Error(out)
		}
	case <-time.After(time.Second):
		t.Error("canceled request blocked on occupied slots")
	}
	if len(f.started) != 0 {
		t.Error("exceeded read budget")
	}
	close(f.release)
	out := <-result
	if len(f.started) != 1 || len(out) != len(chips) {
		t.Fatal("expected five distinct reads")
	}
	for i, ch := range out {
		if ch.Name != chips[i].Name || ch.Cluster != "sandbox" || ch.IncludeYAML || !chips[i].IncludeYAML {
			t.Fatal(ch)
		}
		if ch.Name == "bad" {
			if !strings.Contains(ch.Text, "read failed") {
				t.Fatal(ch)
			}
		} else if !strings.Contains(ch.Text, "REDACTED") || !strings.Contains(ch.Text, "name: "+ch.Name) {
			t.Fatal(ch)
		}
	}
}
