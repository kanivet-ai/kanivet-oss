package main

import (
	"context"
	"crypto/rand"
	"net/http"
	"reflect"
	"strings"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/mcp"
	"github.com/kanivet/backend/internal/mcp/install"
)

// All paths and commands come from the upstream client adapters. Never accept
// a path, executable, URL, token or CLI argument from the renderer.
type clientChange struct {
	Client install.Status `json:"client"`
	Mode   install.Mode   `json:"mode"`
	Plan   install.Plan   `json:"plan"`
}
type clientApproval struct {
	ticket  string
	expires time.Time
	target  install.Target
	changes []clientChange
}

func (a *clientApproval) take(ticket string, target install.Target, now time.Time) []clientChange {
	if a.ticket == "" || ticket != a.ticket {
		return nil
	}
	prev := *a
	*a = clientApproval{}
	if !now.Before(prev.expires) || !reflect.DeepEqual(prev.target, target) {
		return nil
	}
	return prev.changes
}

func clientRows(rows []install.Status, secret string) []install.Status {
	for i := range rows {
		c := &rows[i]
		// Deep links include a base64-encoded copy of the bearer credential.
		c.Deeplink = ""
		if secret != "" && strings.Contains(c.Detail, secret) {
			c.Detail = "Could not read the client configuration."
		}
		if c.ID == "claude-desktop" {
			c.CanInstall = false
			c.Detail = "Claude Desktop requires a stdio bridge unavailable in this build."
		}
	}
	return rows
}

func clientPlans(m *install.Manager, target install.Target, rows []install.Status, id, action string, mode install.Mode) []clientChange {
	if action != "install" && action != "uninstall" && action != "update-all" {
		return nil
	}
	if mode != install.ModeFull && mode != install.ModeReadOnly {
		return nil
	}
	var changes []clientChange
	for _, c := range rows {
		op, endpoint := action, mode
		if action == "update-all" {
			if id != "" || c.State != install.StateOutdated || !c.CanInstall {
				continue
			}
			op, endpoint = "install", c.Mode
			if endpoint != install.ModeFull && endpoint != install.ModeReadOnly {
				continue
			}
		} else if c.ID != id {
			continue
		}
		if c.ID == "claude-desktop" || !c.CanInstall || c.State == install.StateBlocked || c.State == install.StateUnknown || c.State == install.StateNotDetected {
			continue
		}
		installed := c.State == install.StateInstalled || c.State == install.StateOutdated
		if op == "uninstall" && !installed {
			continue
		}
		plan, err := m.Plan(c.ID, target, endpoint, op)
		if err != nil {
			return nil
		}
		changes = append(changes, clientChange{c, endpoint, plan})
	}
	return changes
}

// Mounted only behind the desktop session middleware. Unlike the public
// installer API the commit accepts only an opaque, short-lived review ticket.
func nativeClientRoutes(v *gin.RouterGroup, svc *mcp.Service) {
	var mu sync.Mutex
	var approval clientApproval
	manager := install.New(install.DefaultEnv())
	v.POST("/workspace/mcp/clients", func(c *gin.Context) {
		c.Header("Cache-Control", "no-store")
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 2048)
		var req struct {
			Action, ID, Ticket string
			Mode               install.Mode
		}
		if c.ShouldBindJSON(&req) != nil {
			c.JSON(400, gin.H{"error": "Invalid client request."})
			return
		}
		mu.Lock()
		defer mu.Unlock()
		ctx, cancel := context.WithTimeout(c.Request.Context(), 20*time.Second)
		defer cancel()
		target := svc.InstallTarget()
		if !svc.Store().Settings().Enabled || target.Token == "" || target.ReadOnlyURL == "" {
			approval = clientApproval{}
			c.JSON(409, gin.H{"error": "Start the native MCP server before connecting a client."})
			return
		}
		statuses := func() []install.Status { return clientRows(manager.Statuses(ctx, target), target.Token) }
		switch req.Action {
		case "list":
			approval = clientApproval{}
			c.JSON(200, gin.H{"clients": statuses()})
		case "install", "uninstall", "update-all":
			approval = clientApproval{}
			changes := clientPlans(manager, target, statuses(), req.ID, req.Action, req.Mode)
			if len(changes) == 0 || ctx.Err() != nil {
				c.JSON(409, gin.H{"error": "Client unavailable or changed. Refresh and review again."})
				return
			}
			approval = clientApproval{rand.Text(), time.Now().Add(2 * time.Minute), target, changes}
			c.JSON(200, gin.H{"changes": changes, "ticket": approval.ticket})
		case "confirm":
			changes := approval.take(req.Ticket, target, time.Now())
			if len(changes) == 0 {
				c.JSON(409, gin.H{"error": "Review expired. Check the client again."})
				return
			}
			current := statuses()
			for _, ch := range changes {
				fresh := clientPlans(manager, target, current, ch.Client.ID, ch.Plan.Action, ch.Mode)
				if len(fresh) != 1 || !reflect.DeepEqual(ch, fresh[0]) {
					c.JSON(409, gin.H{"error": "Client configuration changed. Refresh and review again."})
					return
				}
			}
			completed := 0
			for _, ch := range changes {
				if ctx.Err() != nil || !svc.Store().Settings().Enabled || !reflect.DeepEqual(target, svc.InstallTarget()) {
					break
				}
				var err error
				if ch.Plan.Action == "uninstall" {
					_, err = manager.Uninstall(ctx, ch.Client.ID, target)
				} else {
					_, err = manager.Install(ctx, ch.Client.ID, target, ch.Mode)
				}
				if err != nil {
					break
				}
				completed++
			}
			// Do not return CLI stderr, which may contain a command or credentials.
			c.JSON(200, gin.H{"clients": statuses(), "completed": completed, "requested": len(changes)})
		default:
			c.JSON(400, gin.H{"error": "Unknown client action."})
		}
	})
}
