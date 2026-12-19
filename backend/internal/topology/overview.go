package topology

import (
	"context"
	"fmt"
	"sort"
	"sync"
	"time"

	apierrors "k8s.io/apimachinery/pkg/api/errors"
)

// HealthCounts counts resources per health state.
type HealthCounts struct {
	Healthy int `json:"healthy"`
	Warning int `json:"warning"`
	Error   int `json:"error"`
	Unknown int `json:"unknown"`
}

func (c *HealthCounts) add(h Health) {
	switch h {
	case HealthHealthy:
		c.Healthy++
	case HealthWarning:
		c.Warning++
	case HealthError:
		c.Error++
	default:
		c.Unknown++
	}
}

// Worst is the rollup: the worst state any counted resource is in.
func (c HealthCounts) Worst() Health {
	switch {
	case c.Error > 0:
		return HealthError
	case c.Warning > 0:
		return HealthWarning
	case c.Healthy > 0:
		return HealthHealthy
	}
	return HealthUnknown
}

// NamespaceSummary is one namespace in the cluster overview.
type NamespaceSummary struct {
	Namespace string       `json:"namespace"`
	Health    Health       `json:"health"`
	Pods      HealthCounts `json:"pods"`
	Workloads HealthCounts `json:"workloads"`
	// Apps lists the application names found (see Node.App), sorted, at most 8.
	Apps     []string `json:"apps,omitempty"`
	AppCount int      `json:"appCount"`
}

// Overview is the cluster-wide rollup, one entry per namespace that has
// workloads or pods.
type Overview struct {
	Namespaces []NamespaceSummary `json:"namespaces"`
	Warnings   []string           `json:"warnings,omitempty"`
}

var overviewKinds = []string{"Pod", "Deployment", "StatefulSet", "DaemonSet", "CronJob"}

const overviewTTL = 10 * time.Second

type overviewEntry struct {
	at time.Time
	ov *Overview
}

// ClusterOverview shares the same pod projection with the initial pod-only view.
func (s *Service) ClusterOverview(ctx context.Context, cluster string) (*Overview, error) {
	return s.readOverview(ctx, cluster, false)
}

func (s *Service) PodOverview(ctx context.Context, cluster string) (*Overview, error) {
	return s.readOverview(ctx, cluster, true)
}

func (s *Service) readOverview(ctx context.Context, cluster string, podsOnly bool) (*Overview, error) {
	key := cluster
	if podsOnly {
		key += "\x00pods"
	}
	result := s.overviewFlight.DoChan(key, func() (any, error) {
		s.mu.Lock()
		cached, ok := s.overviews[key]
		s.mu.Unlock()
		if ok && s.now().Sub(cached.at) < overviewTTL {
			return cached.ov, nil
		}
		shared, cancel := context.WithTimeout(context.WithoutCancel(ctx), 30*time.Second)
		defer cancel()
		ov, err := s.collectOverview(shared, cluster, podsOnly)
		if err == nil && shared.Err() == nil {
			s.mu.Lock()
			if s.overviews == nil {
				s.overviews = map[string]overviewEntry{}
			}
			for k, entry := range s.overviews {
				if s.now().Sub(entry.at) >= overviewTTL {
					delete(s.overviews, k)
				}
			}
			s.overviews[key] = overviewEntry{at: s.now(), ov: ov}
			s.mu.Unlock()
		}
		return ov, err
	})
	select {
	case <-ctx.Done():
		return nil, ctx.Err()
	case r := <-result:
		if r.Err != nil {
			return nil, r.Err
		}
		return r.Val.(*Overview), nil
	}
}

func (s *Service) collectOverview(ctx context.Context, cluster string, podsOnly bool) (*Overview, error) {
	src, err := s.source(cluster)
	if err != nil {
		return nil, err
	}
	type res struct {
		kind  string
		items []Health
		apps  []string
		ns    []string
		err   error
	}
	kinds := overviewKinds
	if podsOnly {
		kinds = kinds[:1]
	}
	results := make([]res, len(kinds))
	var podSummary *Overview
	var wg sync.WaitGroup
	for i, kind := range kinds {
		i, kind := i, kind
		wg.Add(1)
		go func() {
			defer wg.Done()
			if kind == "Pod" && !podsOnly {
				var readErr error
				podSummary, readErr = s.PodOverview(ctx, cluster)
				results[i] = res{kind: kind, err: readErr}
				return
			}
			select {
			case s.overviewSlots <- struct{}{}:
				defer func() { <-s.overviewSlots }()
			case <-ctx.Done():
				results[i] = res{kind: kind, err: ctx.Err()}
				return
			}
			list, err := src.List(ctx, specByKind[kind], "")
			r := res{kind: kind, err: err}
			for _, u := range list {
				// Owned workloads (ReplicaSets aside) are counted via their top.
				if kind != "Pod" && len(u.GetOwnerReferences()) > 0 {
					continue
				}
				h, _ := healthOf(u)
				r.items = append(r.items, h)
				r.ns = append(r.ns, u.GetNamespace())
				r.apps = append(r.apps, appOf(u.GetLabels(), u.GetAnnotations()))
			}
			results[i] = r
		}()
	}
	wg.Wait()

	byNS := map[string]*NamespaceSummary{}
	apps := map[string]map[string]bool{}
	ov := &Overview{Namespaces: []NamespaceSummary{}}
	if podSummary != nil {
		for _, n := range podSummary.Namespaces {
			clone := n
			byNS[n.Namespace] = &clone
			apps[n.Namespace] = map[string]bool{}
		}
	}
	failed := 0
	for _, r := range results {
		if r.err != nil {
			failed++
			ov.Warnings = append(ov.Warnings, fmt.Sprintf("%s: %v", r.kind, shortErr(r.err)))
			continue
		}
		for i, h := range r.items {
			ns := r.ns[i]
			sum := byNS[ns]
			if sum == nil {
				sum = &NamespaceSummary{Namespace: ns}
				byNS[ns] = sum
				apps[ns] = map[string]bool{}
			}
			if r.kind == "Pod" {
				sum.Pods.add(h)
			} else {
				sum.Workloads.add(h)
				if a := r.apps[i]; a != "" {
					apps[ns][a] = true
				}
			}
		}
	}
	if failed == len(kinds) {
		return nil, fmt.Errorf("could not read the cluster: %s", ov.Warnings[0])
	}
	for ns, sum := range byNS {
		list := make([]string, 0, len(apps[ns]))
		for a := range apps[ns] {
			list = append(list, a)
		}
		sort.Strings(list)
		sum.AppCount = len(list)
		if len(list) > 8 {
			list = list[:8]
		}
		sum.Apps = list
		all := sum.Pods
		all.Healthy += sum.Workloads.Healthy
		all.Warning += sum.Workloads.Warning
		all.Error += sum.Workloads.Error
		all.Unknown += sum.Workloads.Unknown
		sum.Health = all.Worst()
		ov.Namespaces = append(ov.Namespaces, *sum)
	}
	sort.Slice(ov.Namespaces, func(i, j int) bool { return ov.Namespaces[i].Namespace < ov.Namespaces[j].Namespace })

	return ov, nil
}

func shortErr(err error) string {
	if apierrors.IsForbidden(err) {
		return "access denied"
	}
	return err.Error()
}
