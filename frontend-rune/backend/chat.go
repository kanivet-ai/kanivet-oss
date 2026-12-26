package main

import (
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"

	"github.com/gin-gonic/gin"
	"github.com/google/uuid"
	"github.com/kanivet/backend/internal/mcp/investigate"
)

// Share the native Ask runner with the activity indicator. The runner has
// no live resource or code access. Log attachments are previewed locally.
var nativeChats = sync.OnceValues(func() (*investigate.ChatManager, error) {
	home, err := os.UserHomeDir()
	if err != nil {
		return nil, err
	}
	return investigate.NewChatManager(filepath.Join(home, ".kanivet-workspace-actions", "ai"), func() (string, string, bool) { return "", "", false }, nil)
})

type chatRequest struct {
	Cluster, Op, ID, Agent, Text, Title string
	IncludeCluster                      bool
	Target                              reference
	LogAttachment                       *investigate.ContextChip
	NetworkAttachment                   *investigate.ContextChip
}

func chatRoutes(v *gin.RouterGroup) {
	v.POST("/workspace/code", codeLocations)
	v.POST("/workspace/log-review", previewLogSelection)
	v.POST("/workspace/chat", func(c *gin.Context) {
		var req chatRequest
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 128<<10)
		if c.ShouldBindJSON(&req) != nil || req.Cluster == "" {
			c.JSON(400, gin.H{"error": "Select a cluster."})
			return
		}
		network, err := checkedNetworkChip(req)
		if err != nil {
			c.JSON(http.StatusBadRequest, gin.H{"error": err.Error()})
			return
		}
		m, err := nativeChats()
		if err != nil {
			c.JSON(500, gin.H{"error": err.Error()})
			return
		}
		get := func() (*investigate.Chat, error) {
			id, err := uuid.Parse(req.ID)
			if err != nil || id.String() != req.ID {
				return nil, fmt.Errorf("invalid conversation ID")
			}
			chat, _, err := m.Get(req.ID, -1)
			if err != nil {
				return nil, err
			}
			if chat.Cluster != req.Cluster || !chat.NoMCP || chat.Mode != investigate.ModeAsk {
				return nil, fmt.Errorf("choose a conversation from the current context")
			}
			return chat, nil
		}
		var chat *investigate.Chat
		if req.ID != "" {
			chat, err = get()
			if err != nil {
				c.JSON(400, gin.H{"error": err.Error()})
				return
			}
		}
		agents := investigate.DetectAgents()
		if os.Getenv("KANIVET_INTEGRATION") == "1" {
			for _, agent := range agents {
				if agent.Path != filepath.Join(os.Getenv("HOME"), "fake-agents", agent.ID) || agent.Version != "kanivet-fixture-agent" {
					c.JSON(403, gin.H{"error": "Integration tests require isolated CLI fixtures."})
					return
				}
			}
		}
		switch req.Op {
		case "read":
		case "send":
			text := strings.TrimSpace(req.Text)
			if text == "" || len(text) > 32768 {
				c.JSON(400, gin.H{"error": "Enter a question up to 32 KiB."})
				return
			}
			var chips []investigate.ContextChip
			if t := req.Target; t.Kind != "" && t.Name != "" {
				name := t.Name
				if t.Namespace != "" {
					name = t.Namespace + "/" + name
				}
				chips = []investigate.ContextChip{{Type: "resource", Cluster: req.Cluster, Label: t.Kind + " " + name, Kind: t.Kind, APIVersion: t.APIVersion, Namespace: t.Namespace, Name: t.Name}}
			}
			if req.IncludeCluster && chat == nil {
				chips = append(chips, investigate.ContextChip{Type: "cluster", Cluster: req.Cluster, Label: req.Cluster})
			}
			if req.LogAttachment != nil {
				chip, err := checkedLogChip(req.Cluster, *req.LogAttachment)
				if err != nil || chat != nil {
					c.JSON(400, gin.H{"error": "Select log lines again to prepare this attachment."})
					return
				}
				chips = append(chips, chip)
			}
			if chat == nil {
				if req.Agent != "codex" && req.Agent != "claude" {
					c.JSON(400, gin.H{"error": "Choose a CLI."})
					return
				}
				if network != nil {
					chips = append(chips, *network)
				}
				chat, err = m.Create(investigate.NewChatInput{Mode: investigate.ModeAsk, Cluster: req.Cluster, NoMCP: true, Agent: req.Agent, Text: text, Context: chips, Source: "native"})
			} else {
				err = m.Send(req.ID, text, chips)
				if err == nil {
					chat, err = get()
				}
			}
		case "cancel":
			if chat == nil {
				c.JSON(400, gin.H{"error": "No conversation selected."})
				return
			}
			err = m.Cancel(req.ID)
			if err == nil {
				chat, err = get()
			}
		case "rename":
			title := strings.TrimSpace(req.Title)
			if chat == nil || title == "" {
				c.JSON(400, gin.H{"error": "Select a conversation and enter a title."})
				return
			}
			err = m.Rename(req.ID, title)
			if err == nil {
				chat, err = get()
			}
		case "delete":
			if chat == nil || chat.Running {
				c.JSON(400, gin.H{"error": "Stop the conversation before deleting it."})
				return
			}
			err = m.Delete(req.ID)
			chat = nil
		default:
			c.JSON(400, gin.H{"error": "Unknown chat action."})
			return
		}
		if err != nil {
			c.JSON(400, gin.H{"error": err.Error()})
			return
		}
		chats := []investigate.ChatSummary{}
		for _, s := range m.List() {
			if s.Cluster == req.Cluster && s.Mode == investigate.ModeAsk {
				chats = append(chats, s)
			}
		}
		watchMCPChat(chat)
		c.JSON(200, gin.H{"agents": agents, "chats": chats, "chat": chat})
	})
}
