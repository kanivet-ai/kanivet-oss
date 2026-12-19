package changes

import (
	"context"
	"testing"
	"time"
)

func TestBoundBeforeLimit(t *testing.T) {
	now := time.Now()
	feed := Feed{Collected: now}
	for i, ns := range []string{"rare", "other", "rare", "rare"} {
		feed.Entries = append(feed.Entries, Entry{Time: now.Add(-time.Duration(i) * time.Minute), Subject: ResourceRef{Namespace: ns, Kind: "Deployment"}})
	}
	svc := &Service{feedCache: map[string]cachedFeed{"sbx": {at: now, feed: feed}}}
	f := Filter{Namespaces: []string{"rare"}, Until: now.Add(-time.Minute), Since: now.Add(-2 * time.Minute), Limit: 1}
	page, err := svc.RecentChanges(context.Background(), "sbx", f)
	if err != nil || len(page.Entries) != 1 || page.Truncated || !page.Entries[0].Time.Equal(f.Since) || !page.Collected.Equal(now) {
		t.Fatal(page, err)
	}
	f.Since = now.Add(-4 * time.Minute)
	page, err = svc.RecentChanges(context.Background(), "sbx", f)
	if err != nil || !page.Truncated {
		t.Fatal(page, err)
	}
}
