package incidents

import (
	"context"
	"regexp"
	"sort"
	"strings"
	"time"
)

// ChangeMarker is a change to a resource (a rollout, a Helm upgrade, a sync,
// an edit) shown in the timeline next to the events it may explain.
type ChangeMarker struct {
	ID         string    `json:"id"`
	Source     string    `json:"source"`
	Time       time.Time `json:"time"`
	Group      string    `json:"group"`
	Version    string    `json:"version"`
	Kind       string    `json:"kind"`
	Namespace  string    `json:"namespace"`
	Name       string    `json:"name"`
	Title      string    `json:"title"`
	Summary    string    `json:"summary,omitempty"`
	Categories []string  `json:"categories"`
}

// ChangeSource reports changes in a cluster since a time. It is implemented
// by the changes package; incidents works without one.
type ChangeSource interface {
	ChangesSince(ctx context.Context, cluster string, since time.Time) ([]ChangeMarker, error)
}

// SetChangeSource adds "what changed before it broke" to timelines.
func (s *Service) SetChangeSource(cs ChangeSource) { s.changes = cs }

// correlationWindow is how long before an incident's first event a change
// is still considered a likely cause.
const correlationWindow = 2 * time.Hour

// relatedName reports whether a change to changeName can explain an event on
// eventName: same object, or the event's object is named after it (pods and
// ReplicaSets of a Deployment, pods of a StatefulSet).
var generatedSuffix = regexp.MustCompile(`^([a-z0-9]{4,10}-[a-z0-9]{5}|[0-9]+)$`)

func relatedName(changeName, eventName string) bool {
	return changeName == eventName || (changeName != "" && strings.HasPrefix(eventName, changeName+"-") && generatedSuffix.MatchString(strings.TrimPrefix(eventName, changeName+"-")))
}

// correlateChanges keeps the changes that precede a non-routine warning or
// critical entry in the same namespace and links each such entry to them,
// newest change first.
func correlateChanges(entries []TimelineEntry, changes []ChangeMarker) []ChangeMarker {
	// An exact object name and at most two generated suffixes can match.
	type key struct{ namespace, name string }
	index := make(map[key][]int, len(changes))
	for i := range changes {
		c := &changes[i]
		k := key{c.Namespace, c.Name}
		index[k] = append(index[k], i)
	}
	used := map[string]bool{}
	for i := range entries {
		e := &entries[i]
		if e.Routine || e.Severity == SeverityInfo {
			continue
		}
		start := e.FirstTimestamp
		if start.IsZero() {
			start = e.LastTimestamp
		}
		var rel []int
		name := e.Name
		for depth := 0; depth <= 2 && name != ""; depth++ {
			if relatedName(name, e.Name) {
				for _, idx := range index[key{e.Namespace, name}] {
					c := &changes[idx]
					if c.Time.After(start) || c.Time.Before(start.Add(-correlationWindow)) {
						continue
					}
					rel = append(rel, idx)
				}
			}
			cut := strings.LastIndexByte(name, '-')
			if cut < 0 {
				break
			}
			name = name[:cut]
		}
		if len(rel) > 1 {
			sort.SliceStable(rel, func(i, j int) bool { return changes[rel[i]].Time.After(changes[rel[j]].Time) })
		}
		for _, idx := range rel {
			c := &changes[idx]
			e.RelatedChanges = append(e.RelatedChanges, c.ID)
			used[c.ID] = true
		}
	}
	out := make([]ChangeMarker, 0, len(used))
	for _, c := range changes {
		if used[c.ID] {
			out = append(out, c)
		}
	}
	return out
}

// withChanges attaches correlated changes to a built timeline.
func (s *Service) withChanges(ctx context.Context, cluster string, resp *TimelineResponse) {
	if s.changes == nil || len(resp.Entries) == 0 {
		return
	}
	earliest := time.Now()
	for _, e := range resp.Entries {
		t := e.FirstTimestamp
		if t.IsZero() {
			t = e.LastTimestamp
		}
		if !t.IsZero() && t.Before(earliest) {
			earliest = t
		}
	}
	changes, err := s.changes.ChangesSince(ctx, cluster, earliest.Add(-correlationWindow))
	if err != nil && len(changes) == 0 {
		resp.Warning = "Change history unavailable"
		return
	}
	if err != nil {
		resp.Warning = "Some change sources unavailable"
	} else if len(changes) >= 2000 {
		resp.Warning = "Change history may be incomplete (2,000 records)"
	}
	resp.Changes = correlateChanges(resp.Entries, changes)
}
