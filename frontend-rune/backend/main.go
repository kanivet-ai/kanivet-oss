// Native desktop entry point. Built inside a private staging copy of Kanivet's
// Go module so the handlers, Kubernetes client and WebSocket protocol stay shared.
package main

import (
	"context"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"

	apierrors "k8s.io/apimachinery/pkg/api/errors"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/fields"
	"k8s.io/client-go/tools/clientcmd"
	clientapi "k8s.io/client-go/tools/clientcmd/api"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/api"
	"github.com/kanivet/backend/internal/cache"
	"github.com/kanivet/backend/internal/cloud"
	"github.com/kanivet/backend/internal/cluster"
	"github.com/kanivet/backend/internal/k8s"
	"github.com/kanivet/backend/internal/k8s/watcher"
	"github.com/kanivet/backend/internal/localsecurity"
	"github.com/kanivet/backend/internal/search"
	"github.com/kanivet/backend/internal/terminal/infrastructure"
	"github.com/kanivet/backend/internal/terminal/service"
	terminalws "github.com/kanivet/backend/internal/terminal/websocket"
	ws "github.com/kanivet/backend/internal/websocket"
	"github.com/kanivet/backend/internal/websocket/handlers"
)

// Forward normal websocket messages unchanged while indexing resources
// already watched by the user. Never start a watch on a second cluster to
// populate the comparison picker.
type indexedWatches struct {
	watcher.Broadcaster
	index *search.SearchBroadcaster
}

func (b indexedWatches) Broadcast(topic string, message watcher.Message) error {
	_ = b.index.Broadcast(topic, message)
	return b.Broadcaster.Broadcast(topic, message)
}
func (b indexedWatches) BroadcastDirect(topic string, message watcher.Message) error {
	_ = b.index.BroadcastDirect(topic, message)
	return b.Broadcaster.BroadcastDirect(topic, message)
}

// The picker requests cachedOnly. Never start the background all-context
// poller or construct a REST client to fill in missing statuses. Explicit
// reconnects and preference changes refresh the shared manager on demand.
type workspaceStatuses struct {
	*cluster.StatusManager
	client *k8s.Client
}

func (s workspaceStatuses) GetAllStatuses() map[string]*k8s.ClusterStatus {
	statuses := s.StatusManager.GetAllStatuses()
	contexts, err := s.client.ListClusters()
	if err != nil {
		return statuses
	}
	byFile := make(map[string][]string)
	for _, entry := range contexts {
		if entry.Disabled {
			statuses[entry.Name] = &k8s.ClusterStatus{
				Name: entry.Name, ErrorCode: "context_disabled",
				Error: "Context disabled in Kanivet. Enable it in the cluster selector.",
			}
		} else if statuses[entry.Name] == nil && entry.Kubeconfig != "" {
			byFile[entry.Kubeconfig] = append(byFile[entry.Kubeconfig], entry.Name)
		}
	}
	// Use paths from the client's context index only. Parse each file once
	// per batch and retain no auth material, paths or executable arguments.
	for path, names := range byFile {
		cfg, err := clientcmd.LoadFromFile(path)
		if err != nil {
			continue
		}
		for _, name := range names {
			ctx := cfg.Contexts[name]
			if ctx == nil {
				continue
			}
			if auth := cfg.AuthInfos[ctx.AuthInfo]; auth != nil && needsReconnect(auth.Exec) {
				statuses[name] = &k8s.ClusterStatus{
					Name: name, ErrorCode: "login_required",
					Error: "Sign-in required. Click Reconnect to run the credential plugin.",
				}
			}
		}
	}
	return statuses
}

// Match the unexported manualLogin in internal/k8s/login.go for initial
// display only. The shared client enforces the actual authentication gate.
func needsReconnect(e *clientapi.ExecConfig) bool {
	if e == nil {
		return false
	}
	if e.InteractiveMode == clientapi.AlwaysExecInteractiveMode {
		return true
	}
	switch strings.TrimSuffix(filepath.Base(e.Command), ".exe") {
	case "aws":
		for i, a := range e.Args {
			if a == "eks" && i+1 < len(e.Args) && e.Args[i+1] == "get-token" {
				return false
			}
		}
	case "aws-iam-authenticator", "gke-gcloud-auth-plugin":
		return false
	case "kubelogin":
		for i, a := range e.Args {
			if (a == "--login" || a == "-l") && i+1 < len(e.Args) && e.Args[i+1] == "azurecli" {
				return false
			}
		}
	}
	return true
}

func main() {
	if os.Getenv("KANIVET_SESSION_SECRET") == "" {
		log.Fatal("Launch from Kanivet Native")
	}
	// Initialize middleware in this process only. Neither PTYs nor
	// kubeconfig credential helpers inherit the bridge credential.
	localsecurity.SetSessionSecret(os.Getenv("KANIVET_SESSION_SECRET"))
	if err := os.Unsetenv("KANIVET_SESSION_SECRET"); err != nil {
		log.Fatal(err)
	}
	gin.SetMode(gin.ReleaseMode)
	client := k8s.NewClient()
	bus := cache.NewInvalidationBus()
	caches := cache.NewCacheWithInvalidation(5*time.Minute, 10*time.Minute, bus)
	h := api.NewHandlerWithDeps(client, caches.Cache, bus)
	defer h.GetDB().CloseMetricsCache()
	sockets := ws.NewServer()
	h.AttachHub(sockets.Hub())
	var out watcher.Broadcaster = sockets.GetBroadcaster()
	index := h.GetSearchService()
	var sink *search.SearchBroadcaster
	if index != nil && len(os.Args) == 2 && os.Args[1] == "--workspace" {
		sink = &search.SearchBroadcaster{}
		out = indexedWatches{out, sink}
	}
	watches := watcher.NewService(client, out)
	if sink != nil {
		bridge := search.NewWatcherBridge(index, watches)
		sink.SetBridge(bridge)
		index.SetWatchedChecker(watches.IsWatching)
		h.SetWatcherBridge(bridge)
	}
	watches.SetInvalidationBus(bus)
	sockets.SetupDefaultHandlers(watches)
	logs := handlers.NewLogsHandler(client)
	sockets.RegisterHandler("logs", logs)

	r := gin.New()
	if len(os.Args) == 2 && os.Args[1] == "--workspace" {
		nativeMCP(r, h, client, watches)
	}
	r.Use(gin.Recovery(), localsecurity.SessionSecretMiddleware())
	r.GET("/api/v1/workspace/releases", checkWorkspaceUpdates)
	r.GET("/api/v1/clusters", h.ListClusters)
	r.GET("/api/v1/cluster/namespaces", h.ListNamespaces)
	r.GET("/api/v1/cluster/resource/:group/:version/:kind/:namespace/:name", h.GetResourceDetailsQuery)
	r.GET("/api/v1/cluster/resource-events/:group/:version/:kind/:namespace/:name", resourceEvents(client))
	if len(os.Args) == 2 && os.Args[1] == "--workspace" {
		statuses := cluster.NewStatusManager(client)
		statuses.SetOnReachable(watches.RetryNow)
		h.SetStatusManager(workspaceStatuses{statuses, client})
		release := func(name string) {
			watches.StopAllForCluster(name)
			if events := h.GetEventListener(); events != nil {
				events.StopListening(name)
			}
		}
		workspaceRoutes(r, h, client)
		r.POST("/api/v1/clusters/release", func(c *gin.Context) {
			var body struct {
				Cluster string `json:"cluster"`
			}
			if err := c.ShouldBindJSON(&body); err != nil || body.Cluster == "" {
				c.JSON(http.StatusBadRequest, gin.H{"error": "cluster is required"})
				return
			}
			release(body.Cluster)
			c.JSON(http.StatusOK, gin.H{"status": "released"})
		})
		r.POST("/api/v1/cluster/login", h.LoginCluster)
		r.PUT("/api/v1/cluster/disabled", func(c *gin.Context) { h.SetContextDisabled(c, release) })
		r.GET("/api/v1/cluster/status", h.GetClusterStatusQuery)
		if sink != nil {
			r.GET("/api/v1/search", h.Search)
		}
		discovery := cloud.NewService(h.GetDB())
		discovery.SetKubeconfigResolver(client.KubeconfigPathForContext)
		client.SetAWSProfileResolver(discovery.AWSProfileForCluster)
		client.SetOnCacheReset(discovery.ForgetCredentialChecks)
		discovery.SetOnAuthChanged(func(provider cloud.Provider) {
			client.RefreshClusterCache("")
			h.BroadcastJSON(map[string]any{"type": "cloud_auth_changed", "provider": string(provider), "timestamp": time.Now().UnixMilli()})
		})
		refresh := func() {
			caches.Delete("clusters")
			client.RefreshClusterCache("")
			if inventory, err := client.ListClusters(); err == nil {
				caches.Set("clusters", inventory, time.Minute)
				h.BroadcastClustersRefreshed(inventory, "cloud_import")
			}
		}
		discovery.SetOnBatchComplete(refresh)
		ch := cloud.NewHandler(discovery)
		ch.SetOnClusterImported(refresh)
		ch.RegisterRoutes(r.Group("/api/v1"))
		sockets.RegisterHandler("cloud.discover", handlers.NewCloudDiscoveryHandler(discovery))
		defer reports(r, client, h, watches, caches.Cache)()
		terminals := service.NewTerminalService(infrastructure.NewPTYTerminalFactory())
		sockets.RegisterHandler("terminal", terminalws.NewTerminalHandler(terminals))
		r.GET("/api/v1/ws/exec", verifyTarget(client, "Pod"), h.HandleExecWebSocket)
		r.GET("/api/v1/ws/node-exec", verifyTarget(client, "Node"), h.HandleNodeExecWebSocket)
	}
	r.GET("/api/v1/ws", func(c *gin.Context) { sockets.ServeHTTP(c.Writer, c.Request) })

	listener, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		log.Fatal(err)
	}
	setNativeMCPPort(listener.Addr().(*net.TCPAddr).Port)
	server := &http.Server{Handler: r, ReadHeaderTimeout: 5 * time.Second}
	done := make(chan struct{})
	go func() { _, _ = io.Copy(io.Discard, os.Stdin); close(done) }()
	go func() {
		if err := server.Serve(listener); err != nil && err != http.ErrServerClosed {
			log.Fatal(err)
		}
	}()
	fmt.Printf("KANIVET_PORT=%d\n", listener.Addr().(*net.TCPAddr).Port)
	<-done
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	_ = server.Shutdown(ctx)
	logs.Shutdown()
	_ = sockets.Shutdown(ctx)
	watches.Shutdown()
	h.Shutdown()
	client.ShutdownVClusters()
}

// Use a single namespaced list. The general events handler also starts a
// cluster-wide listener and persists event history beyond the active tab.
func resourceEvents(client *k8s.Client) gin.HandlerFunc {
	return func(c *gin.Context) {
		cluster, ns, uid := c.Query("cluster"), c.Param("namespace"), c.Query("uid")
		if cluster == "" || ns == "" || uid == "" {
			c.AbortWithStatus(http.StatusBadRequest)
			return
		}
		kc, err := client.GetClientForCluster(cluster)
		if err != nil {
			c.AbortWithStatus(http.StatusBadGateway)
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 8*time.Second)
		defer cancel()
		list, err := kc.CoreV1().Events(ns).List(ctx, metav1.ListOptions{
			FieldSelector: fields.Set{"involvedObject.uid": uid, "involvedObject.name": c.Param("name"), "involvedObject.kind": c.Param("kind")}.String(),
		})
		if err != nil {
			if apierrors.IsForbidden(err) || apierrors.IsUnauthorized(err) {
				c.AbortWithStatus(http.StatusForbidden)
			} else {
				c.AbortWithStatus(http.StatusBadGateway)
			}
			return
		}
		type event struct {
			Type    string    `json:"type"`
			Reason  string    `json:"reason"`
			Message string    `json:"message"`
			Count   int32     `json:"count"`
			Last    time.Time `json:"lastTimestamp"`
		}
		rows := make([]event, 0, len(list.Items))
		for _, e := range list.Items {
			seen, count := e.LastTimestamp.Time, e.Count
			if seen.IsZero() {
				seen = e.EventTime.Time
			}
			if seen.IsZero() {
				seen = e.CreationTimestamp.Time
			}
			if e.Series != nil {
				seen, count = e.Series.LastObservedTime.Time, e.Series.Count
			}
			rows = append(rows, event{e.Type, e.Reason, e.Message, count, seen})
		}
		sort.SliceStable(rows, func(i, j int) bool { return rows[i].Last.After(rows[j].Last) })
		c.JSON(http.StatusOK, rows)
	}
}
