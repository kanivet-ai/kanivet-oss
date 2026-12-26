package main

// Desktop actions always carry the selected context. Individual mutations
// also bind the object identity and version the user actually reviewed.
import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"sort"
	"strings"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/api"
	"github.com/kanivet/backend/internal/k8s"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/apimachinery/pkg/types"
	yamlreader "k8s.io/apimachinery/pkg/util/yaml"
	"k8s.io/client-go/dynamic"
	"sigs.k8s.io/yaml"
)

type reference struct {
	APIVersion, Kind, Namespace, Name, UID, ResourceVersion string
}
type actionRequest struct {
	Op, Cluster, Manifest string
	Target                reference
	Replicas              *int32
	DryRun                bool
}

func workspaceRoutes(r *gin.Engine, h *api.Handler, client *k8s.Client) {
	v := r.Group("/api/v1")
	argoApps(v, client)
	postgresRoutes(v, client)
	gitOpsRoutes(v, client)
	vclusterRoutes(v, h)
	nativeMCPRoutes(v)
	chatRoutes(v)
	spaces(v)
	v.POST("/clusters/refresh", h.RefreshClusters)
	v.POST("/clusters/status/batch", h.GetBatchClusterStatus)
	v.POST("/workspace/bulk", bulkResources(client))
	v.POST("/workspace/nodes", nodeActions(client))
	v.GET("/cluster-aliases", h.GetClusterAliases)
	v.POST("/cluster-aliases", h.SetClusterAlias)
	v.DELETE("/cluster-aliases/*clusterName", h.DeleteClusterAlias)
	v.GET("/cluster-groups", h.ListClusterGroups)
	v.POST("/cluster-groups", h.CreateClusterGroup)
	v.PUT("/cluster-groups/order", h.UpdateGroupOrder)
	v.PUT("/cluster-groups/:id", h.UpdateClusterGroup)
	v.DELETE("/cluster-groups/:id", h.DeleteClusterGroup)
	v.POST("/cluster-groups/assign", h.AssignClusterToGroup)
	v.DELETE("/cluster-groups/assign/*clusterName", h.RemoveClusterFromGroup)
	v.GET("/cluster-groups/clusters", h.GetClustersByGroup)
	v.GET("/cluster-groups/assignments", h.GetClusterAssignments)
	v.GET("/resources/list", h.ListResourcesQuery)
	v.GET("/cluster/dashboard", h.GetClusterDashboard)
	v.GET("/cluster/events", func(c *gin.Context) {
		cluster := c.Query("cluster")
		if cluster == "" {
			c.JSON(400, gin.H{"error": "Choose a cluster."})
			return
		}
		kc, err := client.GetClientForCluster(cluster)
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 10*time.Second)
		defer cancel()
		result := []gin.H{}
		opts := metav1.ListOptions{Limit: 500}
		for {
			evs, err := kc.CoreV1().Events(c.Query("namespace")).List(ctx, opts)
			if err != nil {
				c.JSON(502, gin.H{"error": err.Error()})
				return
			}
			for _, e := range evs.Items {
				seen, n := e.LastTimestamp.Time, e.Count
				if seen.IsZero() {
					seen = e.EventTime.Time
				}
				if seen.IsZero() {
					seen = e.CreationTimestamp.Time
				}
				if e.Series != nil {
					seen, n = e.Series.LastObservedTime.Time, e.Series.Count
				}
				result = append(result, gin.H{"name": e.InvolvedObject.Name, "kind": e.InvolvedObject.Kind, "uid": e.InvolvedObject.UID, "namespace": e.Namespace, "type": e.Type, "reason": e.Reason, "count": n, "last": seen.Unix(), "message": e.Message})
			}
			opts.Continue = evs.Continue
			if opts.Continue == "" || len(result) >= 5000 {
				break
			}
		}
		sort.SliceStable(result, func(i, j int) bool { return result[i]["last"].(int64) > result[j]["last"].(int64) })
		c.JSON(200, gin.H{"events": result, "truncated": opts.Continue != ""})
	})
	v.GET("/cluster/topology/overview", h.GetTopologyOverview)
	v.GET("/cluster/topology/namespace/:namespace", h.GetTopologyNamespace)
	v.GET("/cluster/topology/neighbors/:group/:version/:kind/:namespace/:name", h.GetTopologyNeighbors)
	v.GET("/cluster/portforwards", h.ListPortForwards)
	v.POST("/cluster/portforward/start", h.StartPortForward)
	v.POST("/cluster/portforward/stop", h.StopPortForwardByID)
	v.POST("/cluster/pods/:namespace/:pod/portforward", verifyTarget(client, "Pod"), h.CreatePortForward)
	v.POST("/cluster/services/:namespace/:service/portforward", verifyTarget(client, "Service"), h.CreateServicePortForward)
	v.GET("/metrics/providers", h.GetAvailableMetricProviders)
	v.POST("/metrics/pods/:namespace/:pod", h.QueryPodMetrics)
	v.GET("/cluster/api-resources", h.ListAPIResources)
	v.GET("/cluster/resource-schema/:group/:version/:kind", h.GetResourceSchema)
	v.GET("/workspace/objects", catalog(client))
	v.POST("/workspace", func(c *gin.Context) {
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 8<<20)
		var req actionRequest
		if err := c.ShouldBindJSON(&req); err != nil || req.Cluster == "" {
			c.JSON(400, gin.H{"error": "Choose a cluster and check the request."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 25*time.Second)
		defer cancel()
		result, err := req.execute(ctx, client)
		if err != nil {
			message := err.Error()
			if apierrors.IsConflict(err) {
				message = "The object changed in the cluster. Refresh before applying."
			}
			c.JSON(422, gin.H{"error": message})
			return
		}
		c.JSON(http.StatusOK, result)
	})
}

func parseDocs(src string) ([]*unstructured.Unstructured, error) {
	rd := yamlreader.NewYAMLReader(bufio.NewReader(strings.NewReader(src)))
	var docs []*unstructured.Unstructured
	for {
		raw, err := rd.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, err
		}
		if len(bytes.TrimSpace(raw)) == 0 {
			continue
		}
		data, err := yaml.YAMLToJSONStrict(raw)
		if err != nil {
			return nil, fmt.Errorf("YAML document %d: %w", len(docs)+1, err)
		}
		if string(data) == "null" {
			continue
		}
		obj := new(unstructured.Unstructured)
		if err := obj.UnmarshalJSON(data); err != nil {
			return nil, err
		}
		if obj.GetKind() == "" || obj.GetAPIVersion() == "" || obj.GetName() == "" {
			return nil, fmt.Errorf("document %d needs apiVersion, kind and metadata.name", len(docs)+1)
		}
		docs = append(docs, obj)
	}
	if len(docs) == 0 {
		return nil, fmt.Errorf("enter a YAML document")
	}
	return docs, nil
}

// Resolve the actual API resource, including irregular CRD plurals. Never
// silently move a namespaced object to another namespace or cluster.
func resolve(client *k8s.Client, cluster string, t reference) (dynamic.ResourceInterface, schema.GroupVersionResource, error) {
	empty := schema.GroupVersionResource{}
	if t.Kind == "" || t.Name == "" || t.APIVersion == "" || strings.ContainsAny(t.Name+t.Namespace, "/\\") ||
		t.Name == ".." || t.Name == "." || t.Namespace == ".." || t.Namespace == "." {
		return nil, empty, fmt.Errorf("invalid resource identity")
	}
	gv, err := schema.ParseGroupVersion(t.APIVersion)
	if err != nil || gv.Version == "" || strings.Contains(t.APIVersion, "..") {
		return nil, empty, fmt.Errorf("invalid apiVersion")
	}
	discovery, err := client.GetDiscoveryClient(cluster)
	if err != nil {
		return nil, empty, err
	}
	list, err := discovery.ServerResourcesForGroupVersion(t.APIVersion)
	if err != nil {
		return nil, empty, err
	}
	for _, r := range list.APIResources {
		if r.Kind != t.Kind || strings.Contains(r.Name, "/") {
			continue
		}
		if r.Namespaced != (t.Namespace != "") {
			return nil, empty, fmt.Errorf("check metadata.namespace for %s", t.Kind)
		}
		dc, err := client.GetDynamicClient(cluster)
		if err != nil {
			return nil, empty, err
		}
		gvr := gv.WithResource(r.Name)
		if r.Namespaced {
			return dc.Resource(gvr).Namespace(t.Namespace), gvr, nil
		}
		return dc.Resource(gvr), gvr, nil
	}
	return nil, empty, fmt.Errorf("%s is unavailable in %s", t.Kind, t.APIVersion)
}
func objectRef(o *unstructured.Unstructured) reference {
	return reference{o.GetAPIVersion(), o.GetKind(), o.GetNamespace(), o.GetName(), string(o.GetUID()), o.GetResourceVersion()}
}
func manifest(o *unstructured.Unstructured) (gin.H, error) {
	o = o.DeepCopy()
	o.SetManagedFields(nil)
	a := o.GetAnnotations()
	delete(a, "kubectl.kubernetes.io/last-applied-configuration")
	if len(a) == 0 {
		a = nil
	}
	o.SetAnnotations(a)
	out, err := yaml.Marshal(o.Object)
	if err != nil {
		return nil, err
	}
	return gin.H{"yaml": string(out), "version": o.GetResourceVersion(), "uid": string(o.GetUID())}, nil
}

func (q actionRequest) create(ctx context.Context, client *k8s.Client, docs []*unstructured.Unstructured) (gin.H, error) {
	items := []string{}
	seen := map[string]bool{}
	targets := []dynamic.ResourceInterface{}
	for _, obj := range docs {
		ref := objectRef(obj)
		if ref.UID != "" || ref.ResourceVersion != "" {
			return nil, fmt.Errorf("remove uid and resourceVersion before creating a new object")
		}
		ri, gvr, err := resolve(client, q.Cluster, ref)
		if err != nil {
			return nil, err
		}
		id := gvr.GroupResource().String() + "/" + ref.Namespace + "/" + ref.Name
		if seen[id] {
			return nil, fmt.Errorf("duplicate object %s", id)
		}
		seen[id] = true
		targets = append(targets, ri)
		items = append(items, ref.Kind+" "+strings.TrimPrefix(ref.Namespace+"/"+ref.Name, "/"))
	}
	// Validate the entire set before submitting individual creates. Kubernetes
	// does not offer a multi-object transaction.
	for i, ri := range targets {
		if _, err := ri.Create(ctx, docs[i], metav1.CreateOptions{DryRun: []string{metav1.DryRunAll}, FieldValidation: "Strict"}); err != nil {
			return nil, fmt.Errorf("document %d: %w", i+1, err)
		}
	}
	if !q.DryRun {
		for i, ri := range targets {
			if _, err := ri.Create(ctx, docs[i], metav1.CreateOptions{FieldValidation: "Strict"}); err != nil {
				return nil, fmt.Errorf("%d created, stopped at document %d: %w", i, i+1, err)
			}
		}
	}
	return gin.H{"items": items}, nil
}

func (q actionRequest) execute(ctx context.Context, client *k8s.Client) (gin.H, error) {
	t := q.Target
	var edited *unstructured.Unstructured
	if q.Op == "edit" || q.Op == "create" {
		docs, err := parseDocs(q.Manifest)
		if err != nil {
			return nil, err
		}
		if q.Op == "create" {
			return q.create(ctx, client, docs)
		}
		if len(docs) != 1 || objectRef(docs[0]) != t {
			return nil, fmt.Errorf("an edit must keep the original apiVersion, kind, namespace, name, UID and resourceVersion")
		}
		edited = docs[0]
	}
	ri, gvr, err := resolve(client, q.Cluster, t)
	if err != nil {
		return nil, err
	}
	current, err := ri.Get(ctx, t.Name, metav1.GetOptions{})
	if err != nil {
		return nil, err
	}
	if t.UID == "" || string(current.GetUID()) != t.UID {
		return nil, fmt.Errorf("object replaced. Reopen it from the list")
	}
	if q.Op == "read" {
		return manifest(current)
	}
	if t.ResourceVersion == "" || current.GetResourceVersion() != t.ResourceVersion {
		return nil, fmt.Errorf("the object changed in the cluster. Refresh before applying")
	}
	var dry []string
	if q.DryRun {
		dry = []string{metav1.DryRunAll}
	}
	switch q.Op {
	case "edit":
		if q.DryRun {
			_, err = ri.Update(ctx, edited, metav1.UpdateOptions{DryRun: dry, FieldValidation: "Strict"})
		} else {
			// Same Kanivet client as the Electron editor. It retains the
			// last-applied annotation and never recreates a deleted resource.
			_, err = client.UpdateResource(ctx, q.Cluster, gvr, t.Namespace, t.Name, edited)
		}
	case "delete":
		uid := types.UID(t.UID)
		err = ri.Delete(ctx, t.Name, metav1.DeleteOptions{DryRun: dry, Preconditions: &metav1.Preconditions{UID: &uid, ResourceVersion: &t.ResourceVersion}})
	case "clearFinalizers", "forceRefresh":
		meta := gin.H{"uid": t.UID, "resourceVersion": t.ResourceVersion}
		if q.Op == "clearFinalizers" {
			meta["finalizers"] = []string{}
		} else {
			meta["annotations"] = gin.H{"kanivet.io/force-refreshed-at": time.Now().UTC().Format(time.RFC3339Nano)}
		}
		patch, _ := json.Marshal(gin.H{"metadata": meta})
		_, err = ri.Patch(ctx, t.Name, types.MergePatchType, patch, metav1.PatchOptions{DryRun: dry})
	case "scale", "restart":
		if gvr.Group != "apps" {
			return nil, fmt.Errorf("expected an apps workload")
		}
		var spec gin.H
		if q.Op == "scale" {
			if q.Replicas == nil || *q.Replicas < 0 || (t.Kind != "Deployment" && t.Kind != "StatefulSet" && t.Kind != "ReplicaSet") {
				return nil, fmt.Errorf("check the workload and desired replica count")
			}
			spec = gin.H{"replicas": *q.Replicas}
		} else {
			if t.Kind != "Deployment" && t.Kind != "StatefulSet" && t.Kind != "DaemonSet" {
				return nil, fmt.Errorf("unsupported rollout target")
			}
			spec = gin.H{"template": gin.H{"metadata": gin.H{"annotations": gin.H{"kubectl.kubernetes.io/restartedAt": time.Now().UTC().Format(time.RFC3339Nano)}}}}
		}
		patch, _ := json.Marshal(gin.H{"metadata": gin.H{"uid": t.UID, "resourceVersion": t.ResourceVersion}, "spec": spec})
		_, err = ri.Patch(ctx, t.Name, types.MergePatchType, patch, metav1.PatchOptions{DryRun: dry})
	default:
		return nil, fmt.Errorf("unknown resource action")
	}
	if err != nil {
		return nil, err
	}
	return gin.H{"items": []string{t.Kind + " " + t.Namespace + "/" + t.Name}}, nil
}

// Exec and forward APIs address a resource by name. Check its current
// identity again at the backend boundary before starting a new session.
func verifyTarget(client *k8s.Client, kind string) gin.HandlerFunc {
	return func(c *gin.Context) {
		target := reference{APIVersion: "v1", Kind: kind, Namespace: c.Param("namespace"), Name: c.Param(strings.ToLower(kind)), UID: c.Query("uid")}
		if kind == "Node" {
			if c.Query("reviewed") != "true" || c.Query("namespace") != "" || c.Query("node") == "" || c.Query("pod") != "" {
				c.AbortWithStatusJSON(400, gin.H{"error": "Review the selected Node before connecting."})
				return
			}
			target.Name = c.Query("node")
		} else if target.Name == "" {
			target.Name = c.Query("pod")
			target.Namespace = c.Query("namespace")
		}
		if c.Query("cluster") == "" || target.UID == "" {
			c.AbortWithStatusJSON(400, gin.H{"error": "Missing cluster or object UID"})
			return
		}
		ri, _, err := resolve(client, c.Query("cluster"), target)
		if err != nil {
			c.AbortWithStatusJSON(422, gin.H{"error": err.Error()})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 6*time.Second)
		defer cancel()
		obj, err := ri.Get(ctx, target.Name, metav1.GetOptions{})
		if err != nil {
			c.AbortWithStatusJSON(422, gin.H{"error": err.Error()})
			return
		}
		if string(obj.GetUID()) != target.UID {
			c.AbortWithStatusJSON(409, gin.H{"error": "The target was replaced. Select it again."})
			return
		}
		c.Next()
	}
}
