package incidents

import (
	"context"
	"errors"
	"fmt"
	"log"

	"github.com/kanivet/backend/internal/db"
	"github.com/kanivet/backend/internal/events"
)

const defaultFetchLimit = 5000

type Service struct {
	db       *db.DB
	listener *events.EventListener
	changes  ChangeSource
}

func NewService(database *db.DB, listener *events.EventListener) *Service {
	return &Service{db: database, listener: listener}
}

func (s *Service) GetTimeline(ctx context.Context, f TimelineFilters) (TimelineResponse, error) {
	if f.Cluster == "" {
		return TimelineResponse{}, errors.New("cluster is required")
	}
	listenerGap := false
	if s.listener != nil && !s.listener.IsListening(f.Cluster) {
		if err := s.listener.StartListening(f.Cluster); err != nil {
			listenerGap = true
			log.Printf("incidents: failed to start event listener for %s: %v", f.Cluster, err)
		}
	}
	// event_time is normalized by the event listener for both API versions.
	q := s.db.WithContext(ctx).Where("cluster = ?", f.Cluster)
	if !f.Since.IsZero() {
		q = q.Where("event_time >= ?", f.Since.UTC())
	}
	if !f.Until.IsZero() {
		q = q.Where("event_time <= ?", f.Until.UTC())
	}
	if len(f.Namespaces) > 0 {
		q = q.Where("involved_object_namespace IN ?", f.Namespaces)
	}
	if len(f.Kinds) > 0 {
		q = q.Where("involved_object_kind IN ?", f.Kinds)
	}
	if !f.Before.IsZero() {
		q = q.Where("(event_time, id) < (?, ?)", f.Before.UTC(), f.BeforeID)
	}
	var rows []db.K8sEvent
	err := q.Order("event_time DESC, id DESC").Limit(defaultFetchLimit + 1).Find(&rows).Error
	if err != nil {
		return TimelineResponse{}, err
	}
	more := len(rows) > defaultFetchLimit
	if more {
		rows = rows[:defaultFetchLimit]
	}
	resp := BuildTimeline(rows, f)
	resp.Truncated = more
	if more {
		last := rows[len(rows)-1]
		resp.Next = fmt.Sprintf("%d:%d", last.EventTime.UnixNano(), last.ID)
	}
	if len(rows) > 0 {
		oldest := eventTime(rows[len(rows)-1])
		resp.Oldest = &oldest
	}
	if !f.EventsOnly {
		s.withChanges(ctx, f.Cluster, &resp)
	}
	if listenerGap {
		resp.Warning = "Live event listener unavailable. Showing stored records. " + resp.Warning
	}
	return resp, nil
}
