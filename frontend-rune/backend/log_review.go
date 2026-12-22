package main

import (
	"errors"
	"net/http"
	"strings"
	"time"
	"unicode"
	"unicode/utf16"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/mcp"
	"github.com/kanivet/backend/internal/mcp/investigate"
)

// This endpoint only previews a selection in the local service. It never
// starts an agent, creates a chat, fetches a resource or saves log content.
type logSelection struct {
	Cluster, Namespace, Name, Container, Text string
	Previous                                  bool
}

func previewLogSelection(c *gin.Context) {
	var req logSelection
	c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 64<<10)
	if c.ShouldBindJSON(&req) != nil || req.Cluster == "" || req.Name == "" {
		c.JSON(http.StatusBadRequest, gin.H{"error": "Select lines in this log before preparing a draft."})
		return
	}
	selected := strings.TrimFunc(req.Text, func(r rune) bool { return unicode.IsSpace(r) && r != '\u0085' || r == '\uFEFF' })
	if selected == "" || strings.Count(selected, "\n") >= 50 || len(utf16.Encode([]rune(selected))) > 6000 {
		c.JSON(http.StatusBadRequest, gin.H{"error": "Select at most 50 lines and 6,000 characters."})
		return
	}
	kind := "Logs"
	if req.Previous {
		kind = "Previous logs"
	}
	parts := []string{kind}
	for _, part := range []string{req.Namespace, req.Name, req.Container} {
		if part != "" {
			parts = append(parts, part)
		}
	}
	parts = append(parts, "selected "+time.Now().UTC().Format("2006-01-02T15:04:05.000Z"))
	chip, err := checkedLogChip(req.Cluster, investigate.ContextChip{Type: "text", Label: strings.Join(parts, " · "), Cluster: req.Cluster, Text: selected})
	if err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": "Redaction unavailable. No draft created."})
		return
	}
	c.JSON(http.StatusOK, gin.H{"context": []investigate.ContextChip{{Type: "cluster", Label: req.Cluster, Cluster: req.Cluster}, chip}})
}

// Repeat the same scrubbing when a user explicitly submits a preview. Redaction
// may increase the size of the selected text, so enforce the selection limits
// on the original excerpt, not on the expansion of a redaction placeholder.
func checkedLogChip(cluster string, ch investigate.ContextChip) (investigate.ContextChip, error) {
	if cluster == "" || ch.Cluster != cluster || ch.Type != "text" || ch.IncludeYAML ||
		ch.Label == "" || len(ch.Label) > 1536 || strings.ContainsAny(ch.Label, "\r\n") ||
		strings.TrimSpace(ch.Text) == "" || len(ch.Text) > 64<<10 || strings.Count(ch.Text, "\n") >= 50 {
		return investigate.ContextChip{}, errors.New("invalid log attachment")
	}
	return investigate.ContextChip{Type: "text", Label: ch.Label, Cluster: cluster, Text: investigate.RedactText(ch.Text, mcp.ScrubText)}, nil
}
