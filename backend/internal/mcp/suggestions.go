package mcp

import (
	"context"
	"errors"
	"fmt"
	"math"
	"net/http"
	"slices"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/google/uuid"
	"github.com/kanivet/backend/internal/mcp/mcpreg"
	"github.com/kanivet/backend/internal/metrics"
)

// The tool registry is process-wide. The pending offers belong to the desktop
// that authenticated the request, never to the first service registered.
type desktopKey struct{}
type suggestion struct {
	Port           int       `json:"port,omitempty"`
	LocalPort      int       `json:"localPort,omitempty"`
	Browser        string    `json:"browser,omitempty"`
	StoreCluster   string    `json:"storeCluster,omitempty"`
	Tenant         string    `json:"tenant,omitempty"`
	PreviousTenant string    `json:"previousTenant,omitempty"`
	Resource       string    `json:"resource"`
	ID             string    `json:"id"`
	Expires        time.Time `json:"expires"`
	Client         string    `json:"client"`
	Cluster        string    `json:"cluster"`
	Kind           string    `json:"kind"`
	APIVersion     string    `json:"apiVersion"`
	Namespace      string    `json:"namespace,omitempty"`
	Name           string    `json:"name"`
	UID            string    `json:"uid"`
	View           string    `json:"view"`
	Container      string    `json:"container,omitempty"`
	Provider       string    `json:"provider,omitempty"`
	Source         string    `json:"source,omitempty"`
	Metric         string    `json:"metric,omitempty"`
	Range          string    `json:"range,omitempty"`
	Samples        int       `json:"samples,omitempty"`
}

type suggestionQueue struct {
	mu    sync.Mutex
	items []suggestion
}

func (q *suggestionQueue) pending(remove string) []suggestion {
	q.mu.Lock()
	defer q.mu.Unlock()
	q.prune(remove)
	return slices.Clone(q.items)
}
func (q *suggestionQueue) prune(remove string) {
	now := time.Now()
	q.items = slices.DeleteFunc(q.items, func(s suggestion) bool { return s.ID == remove || !s.Expires.After(now) })
}
func (q *suggestionQueue) offer(s suggestion) (any, error) {
	q.mu.Lock()
	defer q.mu.Unlock()
	q.prune("")
	for _, old := range q.items {
		candidate := old
		candidate.ID = ""
		candidate.Expires = time.Time{}
		if candidate == s {
			return offered(old), nil
		}
	}
	if len(q.items) >= 6 {
		return nil, errors.New("Kanivet already has six pending suggestions. Wait for the user to review them")
	}
	s.ID = uuid.NewString()
	s.Expires = time.Now().Add(10 * time.Minute)
	q.items = append(q.items, s)
	return offered(s), nil
}
func offered(s suggestion) any {
	return map[string]any{"status": "suggested", "suggestion": s, "message": "Kanivet is showing an optional suggestion. Tell the user what to click. Nothing has been opened or changed."}
}
func (s *Service) registerSuggestions(g *gin.RouterGroup) {
	g.GET("/suggestions", func(c *gin.Context) {
		c.Header("Cache-Control", "no-store")
		if !s.store.Settings().Enabled {
			c.JSON(http.StatusOK, []suggestion{})
			return
		}
		c.JSON(http.StatusOK, append([]suggestion{}, s.suggestions.pending("")...))
	})
	g.DELETE("/suggestions/:id", func(c *gin.Context) {
		s.suggestions.pending(c.Param("id"))
		c.Status(http.StatusNoContent)
	})
}

type openArgs struct {
	mcpreg.ClusterArg
	Kind      string `json:"kind"`
	Namespace string `json:"namespace,omitempty" jsonschema:"required for namespaced objects"`
	Name      string `json:"name"`
	View      string `json:"view,omitempty" jsonschema:"overview (default) or for pods logs or previous_logs"`
	Container string `json:"container,omitempty" jsonschema:"pod container for logs"`
}
type configureArgs struct {
	mcpreg.ClusterArg
	Namespace string `json:"namespace"`
	Pod       string `json:"pod"`
	Metric    string `json:"metric,omitempty" jsonschema:"cpu (default) or memory"`
	Range     string `json:"range,omitempty" jsonschema:"5m, 15m, 1h, 6h or 24h. Omit to try 15m then 1h then 6h."`
	Provider  string `json:"provider,omitempty" jsonschema:"prometheus or mimir. Omit to check both."`
}

type forwardArgs struct {
	mcpreg.ClusterArg
	Namespace string `json:"namespace"`
	Kind      string `json:"kind" jsonschema:"Pod or Service"`
	Name      string `json:"name"`
	Port      int    `json:"port" jsonschema:"TCP port on the Pod or Service (not the Service targetPort)"`
	LocalPort int    `json:"localPort,omitempty" jsonschema:"Omit to assign a free loopback port"`
	Browser   string `json:"browser,omitempty" jsonschema:"Only when asked to open a web app: http or https"`
}

func suggestForward(ctx context.Context, call *mcpreg.Call, in forwardArgs) (any, error) {
	if (in.Kind != "Pod" && in.Kind != "Service") || in.Port < 1 || in.Port > 65535 || in.LocalPort < 0 || in.LocalPort > 65535 || (in.Browser != "" && in.Browser != "http" && in.Browser != "https") {
		return nil, errors.New("choose a Pod or Service, valid ports and optionally http or https")
	}
	s, target, _, err := verifiedTarget(ctx, call, in.Kind, in.Namespace, in.Name)
	if err != nil {
		return nil, err
	}
	target.View = "forward"
	target.Port, target.LocalPort, target.Browser = in.Port, in.LocalPort, in.Browser
	return s.suggestions.offer(target)
}

func registerSuggestions(r *mcpreg.Registry) {
	mcpreg.RegisterOn(r, mcpreg.Spec{Name: "suggest_port_forward", Title: "Suggest a port forward", Feature: "network", Description: "When the user asks to forward a Pod or Service port, show a confirmation in Kanivet. Only the user's click starts the tunnel and optionally opens a local web page. Never claim it started."}, suggestForward)
	mcpreg.RegisterOn(r, mcpreg.Spec{Name: "open_resource", Title: "Suggest a resource in Kanivet", Description: "When the user wants to see, inspect or go to a concrete resource, or logs would help explain a finding, offer it once. Verifies the object and shows an optional desktop action. Never navigates automatically. Use previous_logs for a crashed pod. Do not claim it opened."}, suggestResource)
	mcpreg.RegisterOn(r, mcpreg.Spec{Name: "configure_metrics", Title: "Find a working pod chart", Feature: "metrics", Description: "For missing samples or metrics setup, test the actual pod chart against discovered providers and offer a verified cluster preference and chart. Only the user's click in Kanivet can save the source. Never installs anything."}, suggestMetrics)
}

func verifiedTarget(ctx context.Context, call *mcpreg.Call, kind, namespace, name string) (*Service, suggestion, map[string]any, error) {
	s, _ := ctx.Value(desktopKey{}).(*Service)
	var target suggestion
	if s == nil || name == "" || call.Cluster == "" {
		return nil, target, nil, errors.New("a running Kanivet desktop, cluster and resource name are required")
	}
	k, err := s.deps.resolveKind(call.Cluster, kind)
	if err != nil {
		return nil, target, nil, err
	}
	if k.Namespaced != (namespace != "") {
		return nil, target, nil, errors.New("specify namespace only for namespaced resources and always include it for those resources")
	}
	obj, err := s.deps.fetch(ctx, call.Cluster, k, namespace, name)
	if err != nil {
		return nil, target, nil, err
	}
	meta, _ := obj["metadata"].(map[string]any)
	uid, _ := meta["uid"].(string)
	if uid == "" || meta["name"] != name || (namespace != "" && meta["namespace"] != namespace) {
		return nil, target, nil, errors.New("resource identity could not be verified")
	}
	target = suggestion{Resource: k.GVR.Resource, Client: call.Client, Cluster: call.Cluster, Kind: k.Kind, APIVersion: k.APIVersion(), Namespace: namespace, Name: name, UID: uid}
	return s, target, obj, nil
}

func suggestResource(ctx context.Context, call *mcpreg.Call, in openArgs) (any, error) {
	s, target, obj, err := verifiedTarget(ctx, call, in.Kind, in.Namespace, in.Name)
	if err != nil {
		return nil, err
	}
	target.View = orDefault(in.View, "overview")
	switch target.View {
	case "overview":
		if in.Container != "" {
			return nil, errors.New("container requires a log view")
		}
	case "logs", "previous_logs":
		if target.Kind != "Pod" {
			return nil, errors.New("select a Pod for logs")
		}
		spec, _ := obj["spec"].(map[string]any)
		containers, _ := spec["containers"].([]any)
		init, _ := spec["initContainers"].([]any)
		if in.Container == "" && len(containers) == 1 {
			item, _ := containers[0].(map[string]any)
			in.Container, _ = item["name"].(string)
		}
		for _, v := range slices.Concat(containers, init) {
			item, _ := v.(map[string]any)
			if item["name"] == in.Container {
				target.Container = in.Container
			}
		}
		if target.Container == "" {
			return nil, errors.New("provide a valid container name for the pod")
		}
	default:
		return nil, errors.New("view must be overview, logs or previous_logs")
	}
	return s.suggestions.offer(target)
}

type chartReader interface {
	DetectProvider(string, string) (*metrics.ProviderInfo, error)
	QueryMetrics(context.Context, string, string, metrics.MetricQuery) (*metrics.MetricResponse, error)
}

func findChart(ctx context.Context, reader chartReader, target suggestion, in configureArgs) (suggestion, error) {
	target.View = "metrics"
	target.Metric = orDefault(in.Metric, "cpu")
	if !slices.Contains([]string{"cpu", "memory"}, target.Metric) {
		return target, errors.New("choose cpu or memory")
	}
	providers := []string{"prometheus", "mimir"}
	if in.Provider != "" {
		if !slices.Contains(providers, in.Provider) {
			return target, errors.New("choose prometheus or mimir")
		}
		providers = []string{in.Provider}
	}
	ranges := []string{"15m", "1h", "6h"}
	if in.Range != "" {
		if !slices.Contains([]string{"5m", "15m", "1h", "6h", "24h"}, in.Range) {
			return target, errors.New("unsupported chart range")
		}
		ranges = []string{in.Range}
	}
	available := map[string]*metrics.ProviderInfo{}
	var checks []string
	for _, p := range providers {
		info, err := reader.DetectProvider(target.Cluster, p)
		if err != nil || info == nil || !info.Found {
			checks = append(checks, p+" unavailable")
			continue
		}
		if info.NeedsTenant {
			checks = append(checks, p+" needs a tenant")
			continue
		}
		available[p] = info
	}
	for _, window := range ranges {
		for _, p := range providers {
			info := available[p]
			if info == nil {
				continue
			}
			if ctx.Err() != nil {
				return target, ctx.Err()
			}
			data, err := reader.QueryMetrics(ctx, target.Cluster, p, metrics.MetricQuery{Namespace: target.Namespace, PodName: target.Name, TimeRange: window, MetricType: target.Metric})
			if err != nil || data == nil {
				checks = append(checks, p+" "+window+" query failed")
				continue
			}
			count := 0
			for _, v := range data.Values {
				if !math.IsNaN(v) && !math.IsInf(v, 0) {
					count++
				}
			}
			if count == 0 {
				checks = append(checks, p+" "+window+" empty")
				continue
			}
			target.Provider = p
			target.Source = info.Namespace + "/" + info.Service
			target.Range = window
			target.Samples = count
			return target, nil
		}
	}
	return target, fmt.Errorf("no usable samples for this pod. No settings changed. Checks: %v", checks)
}
func suggestMetrics(ctx context.Context, call *mcpreg.Call, in configureArgs) (any, error) {
	s, target, _, err := verifiedTarget(ctx, call, "Pod", in.Namespace, in.Pod)
	if err != nil {
		return nil, err
	}
	if s.deps.Metrics == nil {
		return nil, errors.New("metrics unavailable")
	}
	target, err = findChart(ctx, s.deps.Metrics, target, in)
	if err != nil {
		return nil, err
	}
	return s.suggestions.offer(target)
}
