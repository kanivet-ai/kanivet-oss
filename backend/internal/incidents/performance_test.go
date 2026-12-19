package incidents

import (
	"fmt"
	"testing"
	"time"
)

// A full page of grouped events against the maximum change history.
// Reset output slices each iteration so only a single page is measured.
func BenchmarkCorrelatePage(b *testing.B) {
	now := time.Now()
	for _, scale := range []int{1, 10} {
		b.Run(fmt.Sprintf("%dx", scale), func(b *testing.B) {
			entries := make([]TimelineEntry, 500*scale)
			changes := make([]ChangeMarker, 2000*scale)
			for i := range entries {
				entries[i] = TimelineEntry{Name: fmt.Sprintf("app-%d-7d9f-abcde", i), Namespace: fmt.Sprintf("ns-%d", i%20), Severity: SeverityCritical, FirstTimestamp: now}
			}
			for i := range changes {
				changes[i] = ChangeMarker{ID: fmt.Sprint(i), Name: fmt.Sprintf("app-%d", i), Namespace: fmt.Sprintf("ns-%d", i%20), Time: now.Add(-time.Minute)}
			}
			b.ReportAllocs()
			for b.Loop() {
				for i := range entries {
					entries[i].RelatedChanges = nil
				}
				if len(correlateChanges(entries, changes)) != len(entries) {
					b.Fatal("missed matches")
				}
			}
		})
	}
}
