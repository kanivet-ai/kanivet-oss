package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/api"
	"github.com/kanivet/backend/internal/k8s"
	"github.com/kanivet/backend/internal/k8s/watcher"
	"github.com/kanivet/backend/internal/mcp"
	"github.com/kanivet/backend/internal/mcp/investigate"
)

// One bridge belongs to one native workspace process. Do not mount the
// upstream setup helper: that would reuse Electron's token and enabled state.
var desktopMCP *mcp.Service

func openNativeMCP(dir string, deps mcp.Deps) (*mcp.Service, error) {
	// OpenStore defaults to enabled with writes on a missing or invalid file.
	// Seed an isolated, private, disabled profile and reject invalid state.
	if err := os.MkdirAll(dir, 0700); err != nil {
		return nil, err
	}
	path := filepath.Join(dir, "mcp.json")
	f, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err == nil {
		err = json.NewEncoder(f).Encode(mcp.Settings{Token: mcp.NewToken()})
		closeErr := f.Close()
		if err != nil {
			return nil, err
		}
		if closeErr != nil {
			return nil, closeErr
		}
	} else if !os.IsExist(err) {
		return nil, err
	}
	info, err := os.Lstat(path)
	if err != nil || !info.Mode().IsRegular() {
		return nil, fmt.Errorf("unsafe native MCP settings path")
	}
	data, err := os.ReadFile(path)
	var expected mcp.Settings
	if err != nil || json.Unmarshal(data, &expected) != nil || expected.Token == "" {
		return nil, fmt.Errorf("invalid native MCP settings")
	}
	svc, err := mcp.New(dir, deps)
	if err != nil {
		return nil, err
	}
	if svc.Store().Settings() != expected {
		return nil, fmt.Errorf("native MCP settings changed during startup")
	}
	return svc, nil
}

func nativeMCP(r *gin.Engine, h *api.Handler, client *k8s.Client, watches *watcher.Service) {
	home, err := os.UserHomeDir()
	if err != nil {
		return
	}
	svc, err := openNativeMCP(filepath.Join(home, ".kanivet-workspace-actions", "external-mcp"), mcp.Deps{
		K8s: client, Watcher: watches, Search: h.GetSearchService(), Metrics: h.GetMetricsService(),
	})
	if err != nil {
		return
	}
	desktopMCP = svc
	// Exactly the upstream loopback and bearer guarded endpoints belong
	// before the desktop session middleware.
	svc.Mount(r)
}

func setNativeMCPPort(port int) {
	if desktopMCP != nil {
		desktopMCP.SetPort(port)
	}
}

// Only track chats started in this process. A saved running flag from a
// previous launch cannot turn on Investigating or trigger a disk-wide scan.
var nativeRunning sync.Map

func watchMCPChat(chat *investigate.Chat) {
	if chat == nil {
		return
	}
	if chat.Running && chat.NoMCP && chat.Mode == investigate.ModeAsk {
		nativeRunning.Store(chat.ID, chat.Cluster)
	} else {
		nativeRunning.Delete(chat.ID)
	}
}
func runningMCPChat(cluster string) string {
	current := ""
	var latest time.Time
	nativeRunning.Range(func(key, value any) bool {
		if value != cluster {
			return true
		}
		manager, err := nativeChats()
		if err != nil {
			return false
		}
		chat, _, err := manager.Get(key.(string), -1)
		if err != nil || !chat.Running || chat.Cluster != cluster || chat.Mode != investigate.ModeAsk || !chat.NoMCP {
			nativeRunning.Delete(key)
		} else if current == "" || chat.Updated.After(latest) {
			current = chat.ID
			latest = chat.Updated
		}
		return true
	})
	return current
}

func mcpSnapshot(svc *mcp.Service, cluster string, detail bool) gin.H {
	store := svc.Store()
	store.SetActiveCluster(cluster)
	access := store.Settings()
	at, clients := store.Activity(2 * time.Minute)
	sort.Strings(clients)
	result := gin.H{
		"enabled": access.Enabled, "allowWrites": access.AllowWrites, "allowExec": access.AllowExec,
		"activeCluster": cluster, "activeClients": clients, "live": access.Enabled && !at.IsZero() && time.Since(at) < 20*time.Second,
		"running": runningMCPChat(cluster),
	}
	if detail {
		status := svc.GetStatus()
		result["readOnlyUrl"] = status.ReadOnlyURL
		result["fullUrl"] = status.FullURL
		result["tools"] = status.Tools
		result["calls"] = store.Calls(100)
		result["tokenFile"] = status.TokenFile
	}
	return result
}

// Called only under the desktop session-secret middleware. Routine polls
// exclude credentials, setup snippets, chat contents and client configuration.
func nativeMCPRoutes(v *gin.RouterGroup) {
	svc := desktopMCP
	v.POST("/workspace/mcp", func(c *gin.Context) {
		if svc == nil {
			c.JSON(503, gin.H{"error": "Native MCP is unavailable. Check the workspace settings directory."})
			return
		}
		var req struct {
			Cluster string
			Detail  bool
			Agents  bool
		}
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 8192)
		if c.ShouldBindJSON(&req) != nil {
			c.JSON(400, gin.H{"error": "Invalid MCP status request."})
			return
		}
		c.Header("Cache-Control", "no-store")
		result := mcpSnapshot(svc, req.Cluster, req.Detail)
		if req.Detail && req.Agents {
			result["agents"] = investigate.DetectAgents()
		}
		c.JSON(200, result)
	})
	if svc == nil {
		return
	}
	// Restrict the upstream control surface to explicitly implemented actions.
	// Allow only listing proposals. Client configuration writes and dismissal remain unavailable.
	controls := v.Group("", func(c *gin.Context) {
		c.Header("Cache-Control", "no-store")
		switch c.Request.Method + " " + c.Request.URL.Path {
		case "GET /api/v1/mcp/suggestions", "GET /api/v1/mcp/status", "PUT /api/v1/mcp/settings", "POST /api/v1/mcp/token/rotate":
			c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 8192)
		default:
			c.AbortWithStatus(http.StatusNotFound)
		}
	})
	svc.RegisterAPI(controls)
}
