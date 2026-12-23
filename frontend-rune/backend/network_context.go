package main

import (
	"errors"
	"net/netip"
	"strings"
	"unicode"

	"github.com/kanivet/backend/internal/mcp"
	"github.com/kanivet/backend/internal/mcp/investigate"
	"k8s.io/apimachinery/pkg/util/validation"
)

const maxPathEvidence = 64 << 10

// A path may refer to a custom workload controller. Validate its identity
// without looking it up or limiting it to the built-in Kubernetes kinds.
func pathEndpointLabel(label string, destination bool) bool {
	if ip, err := netip.ParseAddr(label); err == nil {
		return destination && ip.Zone() == ""
	}
	kind, name, ok := strings.Cut(label, " ")
	if !ok || strings.Contains(kind, "/") || len(validation.IsQualifiedName(kind)) != 0 ||
		kind == "IP" || !destination && kind == "Service" {
		return false
	}
	if namespace, object, scoped := strings.Cut(name, "/"); scoped {
		if len(validation.IsDNS1123Label(namespace)) != 0 {
			return false
		}
		name = object
	}
	return len(validation.IsDNS1123Subdomain(name)) == 0
}

func pathEvidenceLabel(label string) bool {
	if len(label) > 1536 {
		return false
	}
	pair, ok := strings.CutPrefix(label, "Path check: ")
	from, to, arrow := strings.Cut(pair, " → ")
	return ok && arrow && pathEndpointLabel(from, false) && pathEndpointLabel(to, true)
}

// Reject invalid channels before touching the conversation store or looking up
// an agent. The chip is local snapshot text only, never a request for live YAML.
func checkedNetworkChip(req chatRequest) (*investigate.ContextChip, error) {
	ch := req.NetworkAttachment
	if ch == nil {
		return nil, nil
	}
	invalid := errors.New("Check the network path again to prepare this attachment.")
	if req.Op != "send" || req.ID != "" || req.LogAttachment != nil || req.Target != (reference{}) ||
		strings.TrimSpace(req.Cluster) == "" || strings.IndexFunc(req.Cluster, unicode.IsControl) >= 0 ||
		ch.Cluster != req.Cluster || ch.Type != "text" || ch.IncludeYAML ||
		ch.APIVersion != "" || ch.Kind != "" || ch.Namespace != "" || ch.Name != "" ||
		!pathEvidenceLabel(ch.Label) || len(ch.Text) > maxPathEvidence ||
		strings.TrimSpace(ch.Text) == "" || strings.ContainsRune(ch.Text, '\x00') {
		return nil, invalid
	}
	label := investigate.RedactText(ch.Label, mcp.ScrubText)
	text := investigate.RedactText(ch.Text, mcp.ScrubText)
	if len(label) > 1536 || len(text) > maxPathEvidence {
		return nil, invalid
	}
	return &investigate.ContextChip{Type: "text", Cluster: req.Cluster, Label: label, Text: text}, nil
}
