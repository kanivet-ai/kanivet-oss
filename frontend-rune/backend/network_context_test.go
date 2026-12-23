package main

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/kanivet/backend/internal/mcp/investigate"
)

// These tests only decode a synthetic request and validate its local text.
// They do not create a conversation, discover agents or read a cluster.
func networkFixture(t *testing.T) chatRequest {
	t.Helper()
	var req chatRequest
	const body = `{
		"op":"send","id":"","agent":"codex","cluster":"demo-west","includeCluster":true,"target":null,
		"networkAttachment":{
			"type":"text","cluster":"demo-west",
			"label":"Path check: Deployment shop/checkout → Service shop/cart",
			"text":"Verdict: allowed (TCP/80)\nIngress: permitted"
		}
	}`
	if err := json.Unmarshal([]byte(body), &req); err != nil {
		t.Fatal(err)
	}
	return req
}

func TestMCPNetworkAttachment(t *testing.T) {
	req := networkFixture(t)
	for _, label := range []string{
		"Path check: Deployment shop/checkout → Service shop/cart",
		"Path check: CustomOwner shop/app.v2 → Pod platform/auth",
		"Path check: Pod shop/checkout → 192.0.2.1",
		"Path check: StatefulSet shop/api → 2001:db8::1",
	} {
		req.NetworkAttachment.Label = label
		chip, err := checkedNetworkChip(req)
		if err != nil || chip == nil || *chip != *req.NetworkAttachment {
			t.Fatalf("unexpected result for %q: %v", label, err)
		}
	}
	req.IncludeCluster = false
	req.NetworkAttachment.Text = strings.Repeat("x", maxPathEvidence)
	if chip, err := checkedNetworkChip(req); err != nil || chip == nil || len(chip.Text) != maxPathEvidence {
		t.Fatal("removing the separate cluster chip changed the path attachment")
	}
	req.NetworkAttachment = nil
	if chip, err := checkedNetworkChip(req); err != nil || chip != nil {
		t.Fatal("unrelated requests must not gain path evidence")
	}
}

func TestMCPNetworkAttachmentRedaction(t *testing.T) {
	req := networkFixture(t)
	req.NetworkAttachment.Label = "Path check: Pod shop/sk-abcdefghijklmnopqrst → Service shop/cart"
	req.NetworkAttachment.Text += "\nsecret: sample-secret-value\nBearer fixture-token-123456\npassword=fixture-password\nend"
	chip, err := checkedNetworkChip(req)
	if err != nil || chip == nil || chip == req.NetworkAttachment {
		t.Fatalf("missing redacted copy: %v", err)
	}
	if strings.Contains(chip.Label, "abcdefghijklmnopqrst") || !strings.HasPrefix(chip.Label, "Path check: ") ||
		strings.Contains(chip.Text, "fixture-") || strings.Contains(chip.Text, "sample-secret-value") ||
		!strings.HasPrefix(chip.Text, "Verdict: allowed (TCP/80)\nIngress: permitted\n") ||
		!strings.HasSuffix(chip.Text, "\nend") || strings.Count(chip.Text, "<redacted>") != 3 {
		t.Fatal("the path attachment did not use the shared redaction rules")
	}
}

func TestMCPNetworkAttachmentRejected(t *testing.T) {
	for name, modify := range map[string]func(*chatRequest){
		"read":                  func(r *chatRequest) { r.Op = "read" },
		"rename":                func(r *chatRequest) { r.Op = "rename" },
		"existing":              func(r *chatRequest) { r.ID = "11111111-1111-4111-8111-111111111111" },
		"resource":              func(r *chatRequest) { r.Target = reference{Kind: "Pod", Name: "checkout"} },
		"logs":                  func(r *chatRequest) { r.LogAttachment = &investigate.ContextChip{} },
		"empty cluster":         func(r *chatRequest) { r.Cluster = ""; r.NetworkAttachment.Cluster = "" },
		"control":               func(r *chatRequest) { r.Cluster = "a\nb"; r.NetworkAttachment.Cluster = r.Cluster },
		"wrong cluster":         func(r *chatRequest) { r.NetworkAttachment.Cluster = "demo-east" },
		"unscoped":              func(r *chatRequest) { r.NetworkAttachment.Cluster = "" },
		"type":                  func(r *chatRequest) { r.NetworkAttachment.Type = "resource" },
		"live":                  func(r *chatRequest) { r.NetworkAttachment.IncludeYAML = true },
		"kind":                  func(r *chatRequest) { r.NetworkAttachment.Kind = "Pod" },
		"version":               func(r *chatRequest) { r.NetworkAttachment.APIVersion = "v1" },
		"namespace":             func(r *chatRequest) { r.NetworkAttachment.Namespace = "shop" },
		"name":                  func(r *chatRequest) { r.NetworkAttachment.Name = "checkout" },
		"wrong label":           func(r *chatRequest) { r.NetworkAttachment.Label = "Logs · shop" },
		"newline":               func(r *chatRequest) { r.NetworkAttachment.Label += "\nother" },
		"multiple destinations": func(r *chatRequest) { r.NetworkAttachment.Label += " → Pod shop/other" },
		"empty label":           func(r *chatRequest) { r.NetworkAttachment.Label = "Path check:  → " },
		"invalid address":       func(r *chatRequest) { r.NetworkAttachment.Label = "Path check: Pod shop/app → 999.0.0.1" },
		"oversize label":        func(r *chatRequest) { r.NetworkAttachment.Label += strings.Repeat("x", 1537) },
		"empty":                 func(r *chatRequest) { r.NetworkAttachment.Text = " \t\n" },
		"nul":                   func(r *chatRequest) { r.NetworkAttachment.Text += "\x00" },
		"oversize":              func(r *chatRequest) { r.NetworkAttachment.Text = strings.Repeat("é", maxPathEvidence/2+1) },
		"expanded redactions":   func(r *chatRequest) { r.NetworkAttachment.Text = strings.Repeat("token=x\n", maxPathEvidence/8) },
	} {
		t.Run(name, func(t *testing.T) {
			req := networkFixture(t)
			modify(&req)
			if chip, err := checkedNetworkChip(req); chip != nil || err == nil || strings.Contains(err.Error(), "checkout") {
				t.Fatal("expected rejection without echoing any content")
			}
		})
	}
}
