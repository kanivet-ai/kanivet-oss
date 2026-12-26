package main

// Argo application inventory comes from the Kubernetes client for the selected
// cluster. Only the explicit Diff, Sync, Refresh and Rollback actions use the
// Argo API. The list and inspector therefore work without Argo API credentials.
import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/argo"
	"github.com/kanivet/backend/internal/k8s"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/apimachinery/pkg/util/validation"
	"sigs.k8s.io/yaml"
)

var applicationGVR = schema.GroupVersionResource{Group: argo.GroupArgoproj, Version: "v1alpha1", Resource: "applications"}

type argoTarget struct {
	Cluster, Namespace, Name, UID, ResourceVersion string
}
type argoAction struct {
	Action    string
	Target    argoTarget
	Options   argo.SyncRequest
	HistoryID *int64
	Confirmed bool
}

func (q argoTarget) valid() bool {
	return q.Cluster != "" && len(validation.IsDNS1123Label(q.Namespace)) == 0 &&
		len(validation.IsDNS1123Subdomain(q.Name)) == 0 && q.UID != ""
}

// Project only the fields used by the inspector. In particular do not expose
// arbitrary Helm parameter values, credentials or application annotations.
func argoSummary(app *unstructured.Unstructured, detail bool) gin.H {
	str := func(path ...string) string { v, _, _ := unstructured.NestedString(app.Object, path...); return v }
	out := gin.H{
		"name": app.GetName(), "namespace": app.GetNamespace(), "uid": string(app.GetUID()), "resourceVersion": app.GetResourceVersion(),
		"kind": "Application", "createdAt": str("metadata", "creationTimestamp"),
		"project": str("spec", "project"), "repoUrl": str("spec", "source", "repoURL"), "path": str("spec", "source", "path"),
		"targetRevision": str("spec", "source", "targetRevision"), "destNamespace": str("spec", "destination", "namespace"),
		"destName": str("spec", "destination", "name"), "destServer": str("spec", "destination", "server"),
		"syncStatus": str("status", "sync", "status"), "revision": str("status", "sync", "revision"),
		"health": str("status", "health", "status"), "reconciledAt": str("status", "reconciledAt"),
		"lastSyncedAt": str("status", "operationState", "finishedAt"), "operationPhase": str("status", "operationState", "phase"),
	}
	history, _, _ := unstructured.NestedSlice(app.Object, "status", "history")
	if len(history) > 0 && out["lastSyncedAt"] == "" {
		last, _ := history[len(history)-1].(map[string]any)
		out["lastSyncedAt"], _, _ = unstructured.NestedString(last, "deployedAt")
	}
	if !detail {
		return out
	}
	out["message"] = str("status", "operationState", "message")
	out["healthMessage"] = str("status", "health", "message")
	out["refreshRequested"] = app.GetAnnotations()["argocd.argoproj.io/refresh"] != ""
	selectRows := func(rows []any, keys ...string) []gin.H {
		values := []gin.H{}
		for _, raw := range rows {
			row, ok := raw.(map[string]any)
			if !ok {
				continue
			}
			fields := gin.H{}
			for _, key := range keys {
				path := strings.Split(key, ".")
				fields[key], _, _ = unstructured.NestedString(row, path...)
			}
			if id, ok := row["id"].(int64); ok {
				fields["id"] = id
			}
			values = append(values, fields)
		}
		return values
	}
	resources, _, _ := unstructured.NestedSlice(app.Object, "status", "resources")
	conditions, _, _ := unstructured.NestedSlice(app.Object, "status", "conditions")
	sources, _, _ := unstructured.NestedSlice(app.Object, "spec", "sources")
	out["sources"] = selectRows(sources, "repoURL", "path", "chart", "targetRevision")
	out["resources"] = selectRows(resources, "group", "version", "kind", "namespace", "name", "status", "health.status", "health.message")
	out["conditions"] = selectRows(conditions, "type", "message")
	out["history"] = selectRows(history, "revision", "deployedAt", "initiatedBy.username")
	return out
}

func argoState(raw string) (string, error) {
	if strings.TrimSpace(raw) == "" || strings.TrimSpace(raw) == "null" {
		return "", nil
	}
	var row map[string]any
	if json.Unmarshal([]byte(raw), &row) != nil {
		return "", errors.New("Argo returned invalid resource JSON.")
	}
	if meta, ok := row["metadata"].(map[string]any); ok {
		for _, key := range []string{"managedFields", "resourceVersion", "uid", "generation", "creationTimestamp"} {
			delete(meta, key)
		}
		if annotations, ok := meta["annotations"].(map[string]any); ok {
			delete(annotations, "kubectl.kubernetes.io/last-applied-configuration")
			delete(annotations, "deployment.kubernetes.io/revision")
		}
	}
	if row["kind"] == "Secret" {
		delete(row, "data")
		delete(row, "stringData")
	}
	result, err := yaml.Marshal(row)
	return string(result), err
}

func argoDifferences(rows []argo.ManagedResource) (gin.H, error) {
	items := []gin.H{}
	hidden := 0
	for _, r := range rows {
		if strings.EqualFold(r.Kind, "secret") {
			hidden++
			continue
		}
		raw := r.NormalizedLive
		if raw == "" {
			raw = r.LiveState
		}
		live, err := argoState(raw)
		if err != nil {
			return nil, err
		}
		desired, err := argoState(r.TargetState)
		if err != nil {
			return nil, err
		}
		if live != desired {
			items = append(items, gin.H{"namespace": r.Namespace, "kind": r.Kind, "name": r.Name, "group": r.Group, "live": live, "target": desired})
		}
	}
	return gin.H{"items": items, "hidden": hidden}, nil
}

// The upstream Argo client resolves an Application by name in the server's
// namespace. Never let a same-named Application elsewhere be silently targeted.
func (q argoAction) check(app *unstructured.Unstructured, server string) error {
	t := q.Target
	if !t.valid() || server != t.Namespace || app.GetNamespace() != t.Namespace || app.GetName() != t.Name ||
		string(app.GetUID()) != t.UID || app.GetDeletionTimestamp() != nil {
		return errors.New("Application identity or Argo CD namespace changed. Refresh Apps Overview.")
	}
	if q.Action == "diff" {
		return nil
	}
	if !q.Confirmed || t.ResourceVersion == "" || t.ResourceVersion != app.GetResourceVersion() {
		return errors.New("Application changed or confirmation is missing. Refresh and review it again.")
	}
	if q.Action == "refresh" || q.Action == "hard-refresh" {
		return nil
	}
	phase, _, _ := unstructured.NestedString(app.Object, "status", "operationState", "phase")
	if app.Object["operation"] != nil || phase == "Running" || phase == "Terminating" {
		return errors.New("An operation is already in progress.")
	}
	switch q.Action {
	case "rollback":
		if q.HistoryID != nil {
			rows, _, _ := unstructured.NestedSlice(app.Object, "status", "history")
			for _, r := range rows {
				if item, ok := r.(map[string]any); ok && item["id"] == *q.HistoryID {
					return nil
				}
			}
		}
		return errors.New("The selected history entry no longer exists.")
	case "sync":
		if q.Options.Strategy != "apply" && q.Options.Strategy != "hook" {
			return errors.New("Invalid sync strategy.")
		}
		if len(q.Options.Resources) > 0 {
			available := map[argo.SyncResourceRef]bool{}
			for _, r := range argoSummary(app, true)["resources"].([]gin.H) {
				available[argo.SyncResourceRef{Group: r["group"].(string), Kind: r["kind"].(string), Namespace: r["namespace"].(string), Name: r["name"].(string)}] = true
			}
			for _, r := range q.Options.Resources {
				if r.Name == "" || r.Kind == "" || !available[r] {
					return errors.New("Selected resource no longer belongs to this application.")
				}
			}
		}
		return nil
	}
	return errors.New("Unsupported application action.")
}

type argoAPI interface {
	ManagedResources(context.Context, string) ([]argo.ManagedResource, error)
	Refresh(context.Context, string, bool) error
	Sync(context.Context, string, argo.SyncRequest) error
	Rollback(context.Context, string, int64, bool) error
}

func (q argoAction) execute(ctx context.Context, app *unstructured.Unstructured, server string, client argoAPI) (gin.H, error) {
	if err := q.check(app, server); err != nil {
		return nil, err
	}
	name := q.Target.Name
	var err error
	switch q.Action {
	case "diff":
		rows, e := client.ManagedResources(ctx, name)
		if e != nil {
			return nil, e
		}
		return argoDifferences(rows)
	case "refresh", "hard-refresh":
		err = client.Refresh(ctx, name, q.Action == "hard-refresh")
	case "sync":
		err = client.Sync(ctx, name, q.Options)
	case "rollback":
		err = client.Rollback(ctx, name, *q.HistoryID, q.Options.Prune)
	}
	return gin.H{"accepted": err == nil}, err
}

func argoApps(v *gin.RouterGroup, client *k8s.Client) {
	v.GET("/workspace/argo", func(c *gin.Context) {
		target := argoTarget{Cluster: c.Query("cluster"), Namespace: c.Query("namespace"), Name: c.Query("name"), UID: c.Query("uid")}
		if target.Cluster == "" || ((target.Name != "" || target.Namespace != "" || target.UID != "") && !target.valid()) {
			c.JSON(400, gin.H{"error": "Select a valid cluster and application."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 20*time.Second)
		defer cancel()
		dyn, err := client.GetDynamicClient(target.Cluster)
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		apps := dyn.Resource(applicationGVR)
		if target.Name != "" {
			app, err := apps.Namespace(target.Namespace).Get(ctx, target.Name, metav1.GetOptions{})
			if err != nil {
				c.JSON(502, gin.H{"error": err.Error()})
				return
			}
			if string(app.GetUID()) != target.UID {
				c.JSON(409, gin.H{"error": "The application was replaced. Reopen it from Apps Overview."})
				return
			}
			c.JSON(200, argoSummary(app, true))
			return
		}
		rows, err := apps.List(ctx, metav1.ListOptions{})
		if apierrors.IsNotFound(err) {
			c.JSON(200, gin.H{"installed": false, "items": []gin.H{}})
			return
		}
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		items := make([]gin.H, 0, len(rows.Items))
		for i := range rows.Items {
			items = append(items, argoSummary(&rows.Items[i], false))
		}
		c.JSON(200, gin.H{"installed": true, "items": items})
	})
	v.POST("/workspace/argo", func(c *gin.Context) {
		var q argoAction
		if c.ShouldBindJSON(&q) != nil || !q.Target.valid() || q.Target.Cluster != c.Query("cluster") ||
			(q.Action != "diff" && !q.Confirmed) {
			c.JSON(400, gin.H{"error": "Invalid or unconfirmed Argo CD request."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 29*time.Second)
		defer cancel()
		dyn, err := client.GetDynamicClient(q.Target.Cluster)
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		kube, cfg, err := client.GetClientAndConfig(q.Target.Cluster)
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		meta, _ := client.GetMetadataClient(q.Target.Cluster)
		det, err := argo.Detect(ctx, kube, meta, dyn)
		if err != nil || det == nil || !det.HasAPI || det.Namespace != q.Target.Namespace {
			c.JSON(409, gin.H{"error": fmt.Sprintf("Could not verify an Argo CD API server for namespace %s. No request was sent to Argo CD.", q.Target.Namespace)})
			return
		}
		app, err := dyn.Resource(applicationGVR).Namespace(q.Target.Namespace).Get(ctx, q.Target.Name, metav1.GetOptions{})
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		response, err := q.execute(ctx, app, det.Namespace, argo.NewClient(kube, cfg, det.Namespace, det.ServerName))
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		c.JSON(200, response)
	})
}
