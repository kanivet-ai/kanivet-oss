package main

// Expose the upstream unified status and Flux projections with Kubernetes
// object identities attached. A source and its dependent are separate writes.
import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/argo"
	"github.com/kanivet/backend/internal/gitops"
	"github.com/kanivet/backend/internal/k8s"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/apimachinery/pkg/types"
	"k8s.io/apimachinery/pkg/util/validation"
	"k8s.io/client-go/dynamic"
)

type fluxRef struct {
	Kind      string `json:"kind"`
	Namespace string `json:"namespace"`
	Name      string `json:"name"`
	UID       string `json:"uid"`
	Version   string `json:"resourceVersion"`
	API       string `json:"apiVersion"`
}

func fluxIdentity(kind string, obj *unstructured.Unstructured) fluxRef {
	return fluxRef{kind, obj.GetNamespace(), obj.GetName(), string(obj.GetUID()), obj.GetResourceVersion(), obj.GetAPIVersion()}
}
func (r fluxRef) key() string { return r.Kind + "/" + r.Namespace + "/" + r.Name }
func (r fluxRef) valid() bool {
	return r.UID != "" && len(validation.IsDNS1123Label(r.Namespace)) == 0 && len(validation.IsDNS1123Subdomain(r.Name)) == 0
}

// Observe the same list and detail reads as the upstream service. This avoids
// re-listing to add UIDs, and keeps RBAC failures visible alongside other rows.
type gitOpsReads struct {
	dynamic.Interface
	mu       sync.Mutex
	ids      map[string]fluxRef
	sources  map[string]*gitops.ObjectRef
	failures []string
}
type gitOpsResource struct {
	dynamic.NamespaceableResourceInterface
	parent *gitOpsReads
	kind   string
}
type gitOpsNamespaced struct {
	dynamic.ResourceInterface
	resource *gitOpsResource
}

func (r *gitOpsReads) Resource(g schema.GroupVersionResource) dynamic.NamespaceableResourceInterface {
	kind := "Application"
	for _, k := range gitops.KnownFluxKinds {
		if k.Group == g.Group && k.Plural == g.Resource {
			kind = k.Kind
			break
		}
	}
	return &gitOpsResource{r.Interface.Resource(g), r, kind}
}
func (r *gitOpsResource) Namespace(ns string) dynamic.ResourceInterface {
	return &gitOpsNamespaced{r.NamespaceableResourceInterface.Namespace(ns), r}
}
func (r *gitOpsResource) save(obj *unstructured.Unstructured) {
	if obj == nil {
		return
	}
	ref := fluxIdentity(r.kind, obj)
	r.parent.ids[ref.key()] = ref
	for _, k := range gitops.KnownFluxKinds {
		if k.Kind == r.kind && k.Category != gitops.CategorySource {
			r.parent.sources[ref.key()] = gitops.ParseFluxObject(k, obj).SourceRef
			break
		}
	}
}
func (r *gitOpsResource) record(rows *unstructured.UnstructuredList, err error) (*unstructured.UnstructuredList, error) {
	r.parent.mu.Lock()
	defer r.parent.mu.Unlock()
	if err != nil {
		r.parent.failures = append(r.parent.failures, fmt.Sprintf("%s · %v", r.kind, err))
	} else if rows != nil {
		for i := range rows.Items {
			r.save(&rows.Items[i])
		}
	}
	return rows, err
}
func (r *gitOpsResource) List(ctx context.Context, o metav1.ListOptions) (*unstructured.UnstructuredList, error) {
	return r.record(r.NamespaceableResourceInterface.List(ctx, o))
}
func (r *gitOpsNamespaced) List(ctx context.Context, o metav1.ListOptions) (*unstructured.UnstructuredList, error) {
	return r.resource.record(r.ResourceInterface.List(ctx, o))
}
func (r *gitOpsNamespaced) Get(ctx context.Context, name string, o metav1.GetOptions, subs ...string) (*unstructured.Unstructured, error) {
	obj, err := r.ResourceInterface.Get(ctx, name, o, subs...)
	if err == nil {
		r.resource.parent.mu.Lock()
		r.resource.save(obj)
		r.resource.parent.mu.Unlock()
	}
	return obj, err
}
func newGitOpsReads(dyn dynamic.Interface) *gitOpsReads {
	return &gitOpsReads{Interface: dyn, ids: map[string]fluxRef{}, sources: map[string]*gitops.ObjectRef{}}
}
func (r *gitOpsReads) report(ctx context.Context, argoInstalled bool, argoNamespace string, det *gitops.FluxDetection) (gin.H, error) {
	status, err := gitops.GitOpsStatus(ctx, r, argoInstalled, det)
	if err != nil {
		return nil, err
	}
	if argoNamespace == "" {
		argoNamespace = "argocd"
	}
	return gin.H{"items": status.Items, "argoInstalled": status.ArgoInstalled, "argoNamespace": argoNamespace, "fluxInstalled": status.FluxInstalled,
		"flux": status.Flux, "identities": r.ids, "sources": r.sources, "errors": r.failures}, nil
}

type fluxRequest struct {
	Cluster, Action string
	Target          fluxRef
	Source          *fluxRef
	Confirmed       bool
}

func (t fluxRef) current(ctx context.Context, dyn dynamic.Interface, det *gitops.FluxDetection) (gitops.FluxObject, gitops.FluxKind, error) {
	k, ok := det.Kind(t.Kind)
	if !ok || !t.valid() || k.Kind != t.Kind || t.API != k.APIVersion() || t.Version == "" {
		return gitops.FluxObject{}, k, errors.New("Invalid Flux target. Refresh GitOps before continuing.")
	}
	obj, err := dyn.Resource(k.GVR()).Namespace(t.Namespace).Get(ctx, t.Name, metav1.GetOptions{})
	if err != nil {
		return gitops.FluxObject{}, k, err
	}
	if t != fluxIdentity(k.Kind, obj) || obj.GetDeletionTimestamp() != nil {
		return gitops.FluxObject{}, k, fmt.Errorf("%s changed. Refresh and review the operation again.", t.key())
	}
	return gitops.ParseFluxObject(k, obj), k, nil
}
func (t fluxRef) patch(ctx context.Context, dyn dynamic.Interface, k gitops.FluxKind, action, stamp string) error {
	meta := gin.H{"uid": t.UID, "resourceVersion": t.Version}
	data := gin.H{"metadata": meta}
	if action == "resume" || action == "reconcile" {
		meta["annotations"] = gin.H{gitops.ReconcileAnnotation: stamp}
	}
	if action == "resume" || action == "suspend" {
		data["spec"] = gin.H{"suspend": action == "suspend"}
	}
	payload, err := json.Marshal(data)
	if err != nil {
		return err
	}
	_, err = dyn.Resource(k.GVR()).Namespace(t.Namespace).Patch(ctx, t.Name, types.MergePatchType, payload, metav1.PatchOptions{})
	return err
}
func (q fluxRequest) apply(ctx context.Context, dyn dynamic.Interface, det *gitops.FluxDetection) error {
	if !q.Confirmed || q.Cluster == "" || (q.Action != "resume" && q.Action != "suspend" && q.Action != "reconcile") {
		return errors.New("Review and confirm a supported Flux operation first.")
	}
	target, k, err := q.Target.current(ctx, dyn, det)
	if err != nil {
		return err
	}
	if target.Suspended != (q.Action == "resume") {
		return errors.New("The Flux suspension state does not match the requested operation.")
	}
	stamp := time.Now().UTC().Format(time.RFC3339Nano)
	source := target.SourceRef
	if q.Source != nil {
		if q.Action != "reconcile" || source == nil || q.Source.Kind != source.Kind || q.Source.Namespace != source.Namespace || q.Source.Name != source.Name {
			return errors.New("The reviewed source does not match this Flux object.")
		}
		src, sk, err := q.Source.current(ctx, dyn, det)
		if err != nil {
			return err
		}
		if sk.Category != gitops.CategorySource || src.Suspended {
			return errors.New("Resume the referenced Flux source before reconciling.")
		}
		if err := q.Source.patch(ctx, dyn, sk, "reconcile", stamp); err != nil {
			return fmt.Errorf("reconcile source: %w", err)
		}
	} else if q.Action == "reconcile" && source != nil {
		if _, ok := det.Kind(source.Kind); ok {
			return errors.New("Review the referenced source before reconciling.")
		}
	}
	if err := q.Target.patch(ctx, dyn, k, q.Action, stamp); err != nil {
		if q.Source != nil {
			return fmt.Errorf("source reconcile requested, but the dependent request failed: %w", err)
		}
		return err
	}
	return nil
}

func gitOpsRoutes(v *gin.RouterGroup, client *k8s.Client) {
	handle := func(c *gin.Context) {
		cluster := c.Query("cluster")
		write := c.Request.Method == "POST"
		var q fluxRequest
		if cluster == "" || (write && (c.ShouldBindJSON(&q) != nil || q.Cluster != cluster || !q.Confirmed)) {
			c.JSON(400, gin.H{"error": "Select the original context and review the Flux operation."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 25*time.Second)
		defer cancel()
		fail := func(err error) { c.JSON(502, gin.H{"error": err.Error()}) }
		dyn, err := client.GetDynamicClient(cluster)
		if err != nil {
			fail(err)
			return
		}
		det, probeErr := gitops.DetectFlux(ctx, dyn)
		if write {
			if probeErr != nil {
				fail(probeErr)
				return
			}
			if err := q.apply(ctx, dyn, det); err != nil {
				fail(err)
				return
			}
			c.JSON(200, gin.H{"accepted": true})
			return
		}
		reads := newGitOpsReads(dyn)
		if kind := c.Query("kind"); kind != "" {
			t := fluxRef{Kind: kind, Namespace: c.Query("namespace"), Name: c.Query("name"), UID: c.Query("uid")}
			if !t.valid() {
				c.JSON(400, gin.H{"error": "Invalid Flux identity."})
				return
			}
			detail, err := gitops.GetFluxObject(ctx, reads, det, t.Kind, t.Namespace, t.Name)
			if err != nil {
				fail(err)
				return
			}
			id := reads.ids[t.key()]
			if t.UID != id.UID {
				c.JSON(409, gin.H{"error": "The Flux object was replaced. Reopen it from GitOps."})
				return
			}
			result := gin.H{"object": detail, "identity": id}
			if ref := detail.SourceRef; ref != nil {
				if sk, ok := det.Kind(ref.Kind); ok && sk.Category == gitops.CategorySource {
					if len(validation.IsDNS1123Label(ref.Namespace)) > 0 || len(validation.IsDNS1123Subdomain(ref.Name)) > 0 {
						result["sourceError"] = "Invalid source reference."
					} else {
						src, e := dyn.Resource(sk.GVR()).Namespace(ref.Namespace).Get(ctx, ref.Name, metav1.GetOptions{})
						if e != nil {
							result["sourceError"] = e.Error()
						} else {
							result["sourceIdentity"] = fluxIdentity(sk.Kind, src)
							result["sourceSuspended"] = gitops.ParseFluxObject(sk, src).Suspended
						}
					}
				}
			}
			c.JSON(200, result)
			return
		}
		if probeErr != nil {
			reads.failures = append(reads.failures, probeErr.Error())
		}
		kube, _ := client.GetClientForCluster(cluster)
		meta, _ := client.GetMetadataClient(cluster)
		argoDet, err := argo.Detect(ctx, kube, meta, dyn)
		if err != nil || argoDet == nil {
			argoDet = &argo.Detection{}
			reads.failures = append(reads.failures, "Could not detect Argo CD.")
		}
		out, err := reads.report(ctx, argoDet.Installed, argoDet.Namespace, det)
		if err != nil {
			fail(err)
			return
		}
		c.JSON(200, out)
	}
	v.GET("/workspace/gitops", handle)
	v.POST("/workspace/gitops", handle)
}
