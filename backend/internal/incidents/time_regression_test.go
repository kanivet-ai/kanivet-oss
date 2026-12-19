package incidents

import (
	"context"
	"fmt"
	"github.com/kanivet/backend/internal/db"
	"testing"
	"time"
)

func TestSummaryRespectsRange(t *testing.T) {
	now := time.Now()
	rows := []db.K8sEvent{mkEvent(1, "Pod", "a", "old", "BackOff", "Warning", "old", 1, now.Add(-time.Hour)), mkEvent(2, "Pod", "a", "new", "BackOff", "Warning", "new", 1, now)}
	r := BuildTimeline(rows, TimelineFilters{Since: now.Add(-15 * time.Minute), IncludeRoutine: true})
	t.Logf("entries=%d summary=%d", len(r.Entries), r.Summary.Total)
	if len(r.Entries) != 1 || r.Summary.Total != 1 {
		t.Error("expected a range-scoped summary")
	}
}

func TestScopeBeforeLimitAndCursor(t *testing.T) {
	d := newTestDB(t)
	now := time.Now().UTC().Truncate(time.Second)
	rows := []db.K8sEvent{mkEvent(1, "Pod", "rare", "only", "BackOff", "Warning", "old", 1, now.Add(-time.Hour))}
	for i := 2; i <= 5002; i++ {
		rows = append(rows, mkEvent(uint(i), "Pod", "busy", "web", "BackOff", "Warning", "new", 1, now))
	}
	if err := d.CreateInBatches(rows, 100).Error; err != nil {
		t.Fatal(err)
	}
	s := NewService(d, nil)
	check := func(f TimelineFilters) TimelineResponse {
		f.Cluster = "c1"
		r, err := s.GetTimeline(context.Background(), f)
		if err != nil {
			t.Fatal(err)
		}
		return r
	}
	rare := check(TimelineFilters{Namespaces: []string{"rare"}})
	if rare.Summary.Total != 1 || rare.Truncated {
		t.Fatalf("rare namespace lost: %+v", rare.Summary)
	}
	page := check(TimelineFilters{})
	if page.Next != fmt.Sprintf("%d:3", now.UnixNano()) || page.Summary.Total != 5000 {
		t.Fatal(page.Next, page.Summary)
	}
	last := check(TimelineFilters{Before: now, BeforeID: 3})
	if last.Truncated || last.Summary.Total != 2 {
		t.Fatal(last.Summary)
	}
}
func TestExcludeUnrelatedChanges(t *testing.T) {
	now := time.Now()
	e := []TimelineEntry{{Severity: SeverityCritical, Namespace: "a", Name: "api-worker", FirstTimestamp: now, LastTimestamp: now.Add(time.Hour)}}
	changes := []ChangeMarker{{Name: "api", Namespace: "a", Time: now}, {Name: "api-worker", Time: now}, {Name: "api-worker", Namespace: "a", Time: now.Add(time.Minute)}}
	if len(correlateChanges(e, changes)) != 0 {
		t.Fatal("unrelated or later changes attributed")
	}
}
