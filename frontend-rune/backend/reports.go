package main

import (
	"context"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/api"
	"github.com/kanivet/backend/internal/argo"
	"github.com/kanivet/backend/internal/cache"
	"github.com/kanivet/backend/internal/certs"
	"github.com/kanivet/backend/internal/changes"
	"github.com/kanivet/backend/internal/cis"
	"github.com/kanivet/backend/internal/compare"
	"github.com/kanivet/backend/internal/finops"
	"github.com/kanivet/backend/internal/health"
	"github.com/kanivet/backend/internal/helm"
	"github.com/kanivet/backend/internal/images"
	"github.com/kanivet/backend/internal/incidents"
	"github.com/kanivet/backend/internal/k8s"
	"github.com/kanivet/backend/internal/k8s/podcache"
	"github.com/kanivet/backend/internal/k8s/watcher"
	"github.com/kanivet/backend/internal/metrics"
	"github.com/kanivet/backend/internal/network"
	"github.com/kanivet/backend/internal/network/traffic"
	"github.com/kanivet/backend/internal/nodeload"
	"github.com/kanivet/backend/internal/rbac"
	"github.com/kanivet/backend/internal/rightsizing"
	"github.com/kanivet/backend/internal/upgrade"
	"k8s.io/apimachinery/pkg/util/validation"
)

func reports(r *gin.Engine, client *k8s.Client, h *api.Handler, watches *watcher.Service, shared *cache.Cache) func() {
	v := r.Group("/api/v1")
	pods := podcache.New(watches, podcache.DefaultIdleTimeout)
	nodeLoad := nodeload.NewHandler(nodeload.NewService(pods, h.GetMetricsService()))
	v.GET("/cluster/nodes/:name/pods", nodeLoad.GetNodePods)
	v.GET("/cluster/nodes/load", nodeLoad.GetNodeLoad)
	v.GET("/cluster/workloads/:kind/:namespace/:name/pods", h.GetWorkloadPods)
	v.GET("/workspace/inspector-metrics", inspectorMetrics(h.GetMetricsService()))
	v.GET("/cluster/argo/applications/:namespace/:name/topology", inspectorApplicationTopology(client))
	v.GET("/cluster/crossplane/trace/:group/:version/:kind/:namespace/:name", h.TraceCrossplaneResource)
	networkService, net := network.Wire(client, pods, network.QuerierFunc(func(ctx context.Context, cluster, query string, at time.Time) ([]traffic.Sample, error) {
		series, err := h.GetMetricsService().QueryInstant(ctx, cluster, query, at)
		if err != nil {
			return nil, err
		}
		samples := make([]traffic.Sample, 0, len(series))
		for _, s := range series {
			if n := len(s.Values); n > 0 {
				samples = append(samples, traffic.Sample{Labels: s.Labels, Value: float64(s.Values[n-1])})
			}
		}
		return samples, nil
	}))
	// Path evaluates a snapshot locally. Active probes run workloads and are a separate operation.
	v.GET("/network/targets", net.GetTargets)
	v.POST("/network/path", net.CheckPath)
	// Keep active operations separate from snapshot reads. The native review
	// permits named cluster objects and the built-in probe image only.
	v.POST("/network/probe", func(c *gin.Context) {
		var req network.ProbeRequest
		cluster := c.Query("cluster")
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 8192)
		if cluster == "" || c.ShouldBindJSON(&req) != nil || req.Image != "" || req.Source.Name == "" || req.Source.Namespace == "" || req.Destination.Name == "" || req.Destination.Namespace == "" || req.Destination.Kind == "IP" || req.Source.Kind == "IP" || req.Destination.IP != "" || req.Source.IP != "" || req.Port < 1 || req.Port > 65535 {
			c.JSON(400, gin.H{"error": "Choose a named source, destination and TCP port."})
			return
		}
		if !req.Confirm {
			c.JSON(428, gin.H{"error": "Review the live probe first."})
			return
		}
		result, err := networkService.Probe(c.Request.Context(), cluster, req)
		if err != nil {
			c.JSON(400, gin.H{"error": err.Error()})
			return
		}
		c.JSON(200, gin.H{"data": result})
	})
	v.GET("/network/coverage", net.GetCoverage)
	v.GET("/network/resource", net.GetResource)
	v.GET("/network/policy", net.GetPolicy)
	v.GET("/network/flows", net.GetFlows)
	roles := rbac.NewService(client, shared)
	rbac.NewHandler(roles).Register(v)
	costs := finops.NewService(client, shared)
	costs.SetPodLister(pods)
	costs.SetMetricsSource(h.GetMetricsService())
	costsAPI := finops.NewHandler(costs)
	v.GET("/finops/dashboard", costsAPI.GetDashboard)
	v.GET("/finops/workloads", costsAPI.GetWorkloadCosts)
	v.GET("/finops/pods", costsAPI.GetPodCosts)
	sizing := rightsizing.NewService(client, h.GetMetricsService(), costs, pods, h.GetDB())
	h.OnMetricsSettingsChanged(sizing.ForgetCluster)
	sizeAPI := rightsizing.NewHandler(sizing)
	v.GET("/rightsizing/report", sizeAPI.GetReport)
	v.GET("/rightsizing/workload", sizeAPI.GetWorkload)
	v.POST("/rightsizing/dismissals", sizeAPI.Dismiss)
	v.DELETE("/rightsizing/dismissals", sizeAPI.Undismiss)
	v.GET("/metrics/settings", h.GetMetricsSettings)
	v.PUT("/metrics/settings", h.PutMetricsSettings)
	hs := helm.NewService(client)
	diff := compare.NewHandler(compare.NewService(client, hs))
	v.POST("/compare", diff.Compare)
	v.GET("/compare/baselines", diff.Baselines)
	helmAPI := helm.NewHandler(hs)
	v.GET("/helm/releases", helmAPI.ListReleases)
	v.GET("/helm/releases/:namespace/:name", helmAPI.GetRelease)
	v.POST("/workspace/helm", helmActions(hs))
	v.GET("/helm/releases/:namespace/:name/history", helmAPI.GetReleaseHistory)
	v.GET("/helm/releases/:namespace/:name/values", helmAPI.GetReleaseValues)
	v.GET("/helm/releases/:namespace/:name/manifest", helmAPI.GetReleaseManifest)
	upgrades := upgrade.NewHandler(upgrade.NewService(client, hs))
	v.GET("/upgrade/report", upgrades.GetReport)
	v.GET("/upgrade/catalog", upgrades.GetCatalog)
	certificates := certs.NewService(client)
	certs.RegisterHealthSource(certificates)
	v.GET("/certs", certs.NewHandler(certificates).List)
	cs := changes.NewService(client, hs)
	changes.NewHandler(cs).Register(v)
	timeline := incidents.NewService(h.GetDB(), h.GetEventListener())
	timeline.SetChangeSource(cs.IncidentSource())
	v.GET("/incidents/timeline", api.NewIncidentTimelineHandler(timeline).GetTimeline)
	var events health.EventSource
	if e := h.GetEventListener(); e != nil {
		events = e.RecentEvents
	}
	var img *images.Service
	home, err := os.UserHomeDir()
	if err == nil {
		// Share the upstream manifest, filesystem and redaction code, but
		// keep layer storage isolated from the installed Electron client.
		if img, err = images.NewService(client, pods, filepath.Join(home, ".kanivet-workspace-actions", "images"), 0); err == nil {
			images.NewHandler(img).Register(v)
		}
		loader := health.NewLoader(client, pods, events)
		service := health.NewService(loader, health.NewIgnoreStore(filepath.Join(home, ".kanivet-workspace-actions", "health", "audit-ignores.json")))
		healthReads := v.Group("/cluster-health", func(c *gin.Context) {
			if c.Request.Method != "GET" {
				c.AbortWithStatus(405)
			}
		})
		health.NewHandler(service).Register(healthReads)
		overrides := cis.NewOverrideStore(filepath.Join(home, ".kanivet-workspace-actions", "health", "cis-overrides.json"))
		cis.NewHandler(cis.NewService(client, loader, roles, overrides)).Register(healthReads.Group("/cis"))
	}
	if img == nil {
		v.GET("/images/:operation", func(c *gin.Context) {
			c.JSON(503, gin.H{"kind": "internal", "error": "Image cache unavailable. Check your home directory and cache permissions."})
		})
	}
	return func() { pods.Close() }
}

// inspectorMetrics uses the desktop stream's query service for aligned chart samples.
func inspectorMetrics(service *metrics.Service) gin.HandlerFunc {
	return func(c *gin.Context) {
		cluster, metric, period := c.Query("cluster"), c.Query("metric"), c.Query("range")
		reject := func() { c.JSON(400, gin.H{"error": "Invalid inspector metrics target or range."}) }
		if cluster == "" || !slices.Contains(metrics.TimeRanges, period) {
			reject()
			return
		}
		switch metric {
		case "cpu", "memory", "network_rx", "network_tx", "disk_read", "disk_write":
		default:
			reject()
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 25*time.Second)
		defer cancel()
		node, namespace, pods := c.Query("node"), c.Query("namespace"), c.QueryArray("pod")
		var data any
		var err error
		if node != "" {
			if len(validation.IsDNS1123Subdomain(node)) != 0 || len(pods) != 0 || namespace != "" {
				reject()
				return
			}
			data, err = service.QueryMetrics(ctx, cluster, "", metrics.MetricQuery{NodeName: node, MetricType: metric, TimeRange: period})
		} else {
			if len(validation.IsDNS1123Label(namespace)) != 0 || len(pods) == 0 || len(pods) > 8 {
				reject()
				return
			}
			for i, pod := range pods {
				if len(validation.IsDNS1123Subdomain(pod)) != 0 || slices.Contains(pods[:i], pod) {
					reject()
					return
				}
			}
			data, err = service.QueryWorkloadMetrics(ctx, cluster, "", metrics.WorkloadMetricQuery{Namespace: namespace, PodNames: pods, MetricType: metric, TimeRange: period})
		}
		if err != nil {
			c.JSON(502, gin.H{"error": "Metrics provider unavailable. Check the monitoring settings and cluster access."})
			return
		}
		c.JSON(200, data)
	}
}

// inspectorApplicationTopology never opens a destination tunnel. Inspect only
// the selected application's cluster and keep its identity on the response.
func inspectorApplicationTopology(client *k8s.Client) gin.HandlerFunc {
	return func(c *gin.Context) {
		t := argoTarget{Cluster: c.Query("cluster"), Namespace: c.Param("namespace"), Name: c.Param("name"), UID: c.Query("uid")}
		if !t.valid() {
			c.JSON(400, gin.H{"error": "Invalid Argo CD application."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 30*time.Second)
		defer cancel()
		dyn, err := client.GetDynamicClient(t.Cluster)
		if err != nil {
			c.JSON(502, gin.H{"error": "Cluster unavailable."})
			return
		}
		app, err := argo.GetApplication(ctx, dyn, t.Namespace, t.Name)
		if err != nil || string(app.GetUID()) != t.UID {
			c.JSON(409, gin.H{"error": "Application changed. Reopen it from Apps Overview."})
			return
		}
		dest := argoSummary(app, false)
		if !argo.IsLocalDestination(dest["destServer"].(string), dest["destName"].(string)) {
			c.JSON(422, gin.H{"error": "Open the destination cluster to inspect remote resources."})
			return
		}
		var resolve argo.ResourceResolver
		if discovery, err := client.GetDiscoveryClient(t.Cluster); err == nil && discovery != nil {
			resolve = argo.DiscoveryResolver(discovery)
		}
		summary, err := argo.BuildAppTree(ctx, dyn, resolve, t.Namespace, t.Name)
		if err != nil || !argo.IsLocalDestination(summary.DestServer, summary.DestName) {
			c.JSON(502, gin.H{"error": "Could not resolve application resources."})
			return
		}
		nodes, err := argo.BuildTopology(ctx, dyn, resolve, summary, *app)
		if err != nil {
			c.JSON(502, gin.H{"error": "Could not build application topology."})
			return
		}
		if nodes == nil {
			nodes = []argo.TopologyNode{}
		}
		c.JSON(200, gin.H{"topology": nodes, "name": t.Name, "namespace": t.Namespace, "uid": t.UID})
	}
}
