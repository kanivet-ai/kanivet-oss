package main

import (
	"os"
	"path/filepath"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/api"
	"github.com/kanivet/backend/internal/cache"
	"github.com/kanivet/backend/internal/certs"
	"github.com/kanivet/backend/internal/changes"
	"github.com/kanivet/backend/internal/compare"
	"github.com/kanivet/backend/internal/finops"
	"github.com/kanivet/backend/internal/health"
	"github.com/kanivet/backend/internal/helm"
	"github.com/kanivet/backend/internal/images"
	"github.com/kanivet/backend/internal/incidents"
	"github.com/kanivet/backend/internal/k8s"
	"github.com/kanivet/backend/internal/k8s/podcache"
	"github.com/kanivet/backend/internal/k8s/watcher"
	"github.com/kanivet/backend/internal/rbac"
	"github.com/kanivet/backend/internal/rightsizing"
	"github.com/kanivet/backend/internal/upgrade"
)

func reports(r *gin.Engine, client *k8s.Client, h *api.Handler, watches *watcher.Service, shared *cache.Cache) func() {
	v := r.Group("/api/v1")
	pods := podcache.New(watches, podcache.DefaultIdleTimeout)
	rbac.NewHandler(rbac.NewService(client, shared)).Register(v)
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
	v.GET("/upgrade/report", upgrade.NewHandler(upgrade.NewService(client, hs)).GetReport)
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
		service := health.NewService(health.NewLoader(client, pods, events), health.NewIgnoreStore(filepath.Join(home, ".kanivet-workspace-actions", "health", "audit-ignores.json")))
		health.NewHandler(service).Register(v.Group("/cluster-health", func(c *gin.Context) {
			if c.Request.Method != "GET" {
				c.AbortWithStatus(405)
			}
		}))
	}
	if img == nil {
		v.GET("/images/:operation", func(c *gin.Context) {
			c.JSON(503, gin.H{"kind": "internal", "error": "Image cache unavailable. Check your home directory and cache permissions."})
		})
	}
	return func() { pods.Close() }
}
