package mcp

import (
	"context"
	"errors"
	"net/http"
	"net/url"
	"regexp"

	"github.com/kanivet/backend/internal/mcp/mcpreg"
	"github.com/kanivet/backend/internal/metrics"
)

type tenantArgs struct {
	mcpreg.ClusterArg
	Tenant string `json:"tenant" jsonschema:"Single Mimir X-Scope-OrgID. An explicit empty string clears the override."`
}

var tenantID = regexp.MustCompile(`^[a-zA-Z0-9_!.*'()-]{1,150}$`)

func registerTenantTools(r *mcpreg.Registry) {
	mcpreg.RegisterOn(r, mcpreg.Spec{Name: "get_mimir_settings", Feature: "metrics", Title: "Read Mimir settings", Description: "Read Kanivet's saved tenant and service overrides without contacting Mimir. A virtual cluster shares its host's settings."}, func(ctx context.Context, c *mcpreg.Call, _ mcpreg.ClusterArg) (any, error) {
		return tenantSettings(ctx, c, nil)
	})
	mcpreg.RegisterOn(r, mcpreg.Spec{Name: "suggest_mimir_tenant", Feature: "metrics", Title: "Suggest a Mimir tenant", Description: "Offer a tenant change in Kanivet for the user to save. No writes or navigation. Use when a tenant is missing or incorrect and the user hasn't explicitly requested a save."}, suggestTenant)
	mcpreg.RegisterOn(r, mcpreg.Spec{Name: "set_mimir_tenant", Feature: "metrics", Title: "Save Mimir tenant", Write: true, Idempotent: true, Description: "Save only Kanivet's local X-Scope-OrgID override after the user approves the tenant and cluster. For virtual clusters this affects the shared host. Empty string clears the override. No connectivity test or Kubernetes mutation."}, saveTenant)
}

func tenantSettings(ctx context.Context, c *mcpreg.Call, change *tenantArgs) (map[string]any, error) {
	s, _ := ctx.Value(desktopKey{}).(*Service)
	if s == nil || c.Cluster == "" {
		return nil, errors.New("Kanivet and a cluster are required")
	}
	method := http.MethodGet
	var body any
	if change != nil {
		method = http.MethodPut
		body = map[string]string{"mimirTenant": change.Tenant}
	}
	return CallRouter(ctx, s.deps.Router, method, "/metrics/settings", url.Values{"cluster": {c.Cluster}}, body)
}

func validateTenant(id string) error {
	if id != "" && (!tenantID.MatchString(id) || id == "." || id == "..") {
		return errors.New("provide a single Mimir tenant ID or an empty string to clear it")
	}
	return nil
}

func suggestTenant(ctx context.Context, c *mcpreg.Call, in tenantArgs) (any, error) {
	if err := validateTenant(in.Tenant); err != nil {
		return nil, err
	}
	settings, err := tenantSettings(ctx, c, nil)
	if err != nil {
		return nil, err
	}
	old, ok := settings["mimirTenant"].(string)
	if !ok {
		return nil, errors.New("could not read current tenant")
	}
	if old == in.Tenant {
		return map[string]any{"status": "unchanged", "cluster": metrics.StoreCluster(c.Cluster)}, nil
	}
	s := ctx.Value(desktopKey{}).(*Service)
	return s.suggestions.offer(suggestion{View: "tenant", Cluster: c.Cluster, StoreCluster: metrics.StoreCluster(c.Cluster), Client: c.Client, Tenant: in.Tenant, PreviousTenant: old})
}

func saveTenant(ctx context.Context, c *mcpreg.Call, in tenantArgs) (any, error) {
	if err := validateTenant(in.Tenant); err != nil {
		return nil, err
	}
	settings, err := tenantSettings(ctx, c, &in)
	if err != nil {
		return nil, err
	}
	if settings["mimirTenant"] != in.Tenant {
		return nil, errors.New("could not confirm saved tenant. Read get_mimir_settings before retrying")
	}
	return settings, nil
}
