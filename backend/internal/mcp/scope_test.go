package mcp

import (
	"context"
	"testing"
)

func TestPinnedChatDoesNotFollowActiveCluster(t *testing.T) {
	s := &Service{}
	ctx := context.WithValue(context.Background(), chatScopeKey{}, "sbx")
	if name, err := s.resolveCluster(ctx, ""); err != nil || name != "sbx" {
		t.Fatal(name, err)
	}
	if _, err := s.resolveCluster(ctx, "prod"); err == nil {
		t.Fatal("accepted a different cluster")
	}
}
