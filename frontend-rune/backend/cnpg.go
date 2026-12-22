package main

// Preserve the UID and resourceVersion from the exact object that produced
// each summary. Operator requests must be reviewed against that snapshot.
import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"sort"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/cnpg"
	"github.com/kanivet/backend/internal/gitops"
	"github.com/kanivet/backend/internal/k8s"
	corev1 "k8s.io/api/core/v1"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/types"
	"k8s.io/apimachinery/pkg/util/validation"
	"k8s.io/client-go/dynamic"
	"k8s.io/client-go/kubernetes"
)

type pgSummary struct {
	cnpg.ClusterSummary
	UID             string `json:"uid"`
	Version         string `json:"resourceVersion"`
	BackupAvailable bool   `json:"backupAvailable"`
}

func pgSummaryOf(obj *unstructured.Unstructured, det *cnpg.Detection) pgSummary {
	base := cnpg.ParseCluster(obj)
	_, backup := det.Kind("Backup")
	return pgSummary{base, string(obj.GetUID()), obj.GetResourceVersion(), backup && base.BackupMethod != ""}
}

type pgTarget struct{ Cluster, Namespace, Name, UID, ResourceVersion string }

func (t pgTarget) valid() bool {
	return t.Cluster != "" && len(validation.IsDNS1123Label(t.Namespace)) == 0 &&
		len(validation.IsDNS1123Subdomain(t.Name)) == 0 && t.UID != ""
}
func (t pgTarget) get(ctx context.Context, dyn dynamic.Interface, det *cnpg.Detection) (*unstructured.Unstructured, error) {
	k, ok := det.Kind("Cluster")
	if !ok || !t.valid() {
		return nil, errors.New("Select a valid CloudNativePG cluster.")
	}
	obj, err := dyn.Resource(k.GVR()).Namespace(t.Namespace).Get(ctx, t.Name, metav1.GetOptions{})
	if err != nil {
		return nil, err
	}
	if string(obj.GetUID()) != t.UID || obj.GetName() != t.Name || obj.GetNamespace() != t.Namespace || obj.GetDeletionTimestamp() != nil {
		return nil, errors.New("The PostgreSQL cluster was replaced or is being deleted. Reopen it from the list.")
	}
	return obj, nil
}

func pgPod(p *corev1.Pod) cnpg.PodFacts {
	f := cnpg.PodFacts{Name: p.Name, Node: p.Spec.NodeName, Phase: string(p.Status.Phase), Role: p.Labels["cnpg.io/instanceRole"]}
	for _, cond := range p.Status.Conditions {
		if cond.Type == corev1.PodReady && cond.Status == corev1.ConditionTrue && p.DeletionTimestamp == nil {
			f.Ready = true
		}
	}
	for _, s := range p.Status.ContainerStatuses {
		f.Restarts += s.RestartCount
	}
	return f
}
func (t pgTarget) ownsPod(p *corev1.Pod) bool {
	if p.Namespace != t.Namespace || p.Labels["cnpg.io/cluster"] != t.Name || p.Labels["cnpg.io/podRole"] != "instance" {
		return false
	}
	owner := metav1.GetControllerOf(p)
	return owner == nil || (owner.Kind == "Cluster" && string(owner.UID) == t.UID)
}

// Use the upstream parsers, but report unavailable optional sections instead
// of treating an RBAC denial as an empty backup history.
func (t pgTarget) status(ctx context.Context, dyn dynamic.Interface, det *cnpg.Detection, kube kubernetes.Interface) (gin.H, error) {
	obj, err := t.get(ctx, dyn, det)
	if err != nil {
		return nil, err
	}
	summary := pgSummaryOf(obj, det)
	warnings := map[string]string{}
	instances := cnpg.ParseInstances(obj)
	uids := map[string]string{}
	if kube == nil {
		warnings["instances"] = "Pod readiness, node placement and lag are unavailable."
	} else {
		pods, err := kube.CoreV1().Pods(t.Namespace).List(ctx, metav1.ListOptions{LabelSelector: "cnpg.io/cluster=" + t.Name + ",cnpg.io/podRole=instance"})
		if err != nil {
			warnings["instances"] = err.Error()
		} else {
			var facts []cnpg.PodFacts
			for i := range pods.Items {
				p := &pods.Items[i]
				if t.ownsPod(p) {
					facts = append(facts, pgPod(p))
					uids[p.Name] = string(p.UID)
				}
			}
			instances = cnpg.MergePods(instances, facts)
		}
	}
	list := func(kind, key string, visit func(*unstructured.Unstructured)) {
		k, ok := det.Kind(kind)
		if !ok {
			if kind == "Backup" && summary.BackupMethod != "" {
				warnings[key] = "The Backup CRD is missing or inaccessible."
			}
			return
		}
		rows, e := dyn.Resource(k.GVR()).Namespace(t.Namespace).List(ctx, metav1.ListOptions{})
		if e != nil {
			warnings[key] = e.Error()
			return
		}
		for i := range rows.Items {
			r := &rows.Items[i]
			name, _, _ := unstructured.NestedString(r.Object, "spec", "cluster", "name")
			if name == t.Name {
				visit(r)
			}
		}
	}
	backups := []cnpg.Backup{}
	scheduled := []cnpg.ScheduledBackup{}
	poolers := []cnpg.Pooler{}
	list("Backup", "backups", func(r *unstructured.Unstructured) { backups = append(backups, cnpg.ParseBackup(r)) })
	list("ScheduledBackup", "scheduledBackups", func(r *unstructured.Unstructured) { scheduled = append(scheduled, cnpg.ParseScheduledBackup(r)) })
	list("Pooler", "poolers", func(r *unstructured.Unstructured) { poolers = append(poolers, cnpg.ParsePooler(r)) })
	started := func(b cnpg.Backup) string {
		if b.StartedAt != "" {
			return b.StartedAt
		}
		return b.CreatedAt
	}
	sort.SliceStable(backups, func(i, j int) bool { return started(backups[i]) > started(backups[j]) })
	if summary.LastSuccessfulBackup == "" {
		for _, b := range backups {
			if b.Phase == "completed" && b.StoppedAt != "" {
				summary.LastSuccessfulBackup = b.StoppedAt
				break
			}
		}
	}
	// Lag is best effort. A large number of replicas with no pods/proxy
	// permission must not delay the rest of the status response indefinitely.
	lagCtx, cancel := context.WithTimeout(ctx, 3*time.Second)
	defer cancel()
	for i := range instances {
		in := &instances[i]
		if kube == nil || !in.Ready || in.Role != "replica" || uids[in.Name] == "" || lagCtx.Err() != nil {
			continue
		}
		raw, e := kube.CoreV1().Pods(t.Namespace).ProxyGet("http", in.Name, "9187", "/metrics", nil).DoRaw(lagCtx)
		if e == nil {
			if lag, ok := cnpg.ParseReplicationLag(string(raw)); ok && !math.IsNaN(lag) && !math.IsInf(lag, 0) {
				in.LagSeconds = &lag
			}
		}
	}
	return gin.H{"cluster": summary, "instances": instances, "podUids": uids, "backups": backups,
		"scheduledBackups": scheduled, "poolers": poolers, "conditions": gitops.ReadConditions(obj), "warnings": warnings}, nil
}

type pgAction struct {
	Action           string
	Target           pgTarget
	Instance, PodUID string
	Confirmed        bool
}

func (q pgAction) apply(ctx context.Context, dyn dynamic.Interface, det *cnpg.Detection, kube kubernetes.Interface) (gin.H, error) {
	t := q.Target
	if !q.Confirmed || t.ResourceVersion == "" {
		return nil, errors.New("Review the current PostgreSQL cluster before continuing.")
	}
	obj, err := t.get(ctx, dyn, det)
	if err != nil {
		return nil, err
	}
	if obj.GetResourceVersion() != t.ResourceVersion {
		return nil, errors.New("The PostgreSQL cluster changed. Refresh and review it again.")
	}
	now := time.Now().UTC()
	if q.Action == "backup" {
		k, ok := det.Kind("Backup")
		if !ok {
			return nil, errors.New("The CloudNativePG Backup CRD is missing or inaccessible.")
		}
		backup, e := cnpg.NewBackup(obj, now)
		if e != nil {
			return nil, e
		}
		backup.SetAPIVersion(cnpg.Group + "/" + k.Version)
		created, e := dyn.Resource(k.GVR()).Namespace(t.Namespace).Create(ctx, backup, metav1.CreateOptions{})
		if e != nil {
			return nil, e
		}
		return gin.H{"accepted": true, "backup": created.GetName()}, nil
	}
	c := cnpg.ParseCluster(obj)
	if c.TargetPrimary != "" && c.CurrentPrimary != c.TargetPrimary {
		return nil, errors.New("A switchover is already in progress.")
	}
	// Include both object preconditions in the same API write.
	meta := gin.H{"uid": t.UID, "resourceVersion": t.ResourceVersion}
	patch := gin.H{"metadata": meta}
	var subresource []string
	switch q.Action {
	case "restart":
		meta["annotations"] = gin.H{cnpg.RestartAnnotation: now.Format(time.RFC3339)}
	case "promote":
		if err := cnpg.CheckPromote(obj, q.Instance); err != nil {
			return nil, err
		}
		if kube == nil || q.PodUID == "" || len(validation.IsDNS1123Subdomain(q.Instance)) != 0 {
			return nil, errors.New("The replica identity could not be verified.")
		}
		p, err := kube.CoreV1().Pods(t.Namespace).Get(ctx, q.Instance, metav1.GetOptions{})
		if err != nil {
			return nil, err
		}
		if !t.ownsPod(p) || p.Name != q.Instance || string(p.UID) != q.PodUID || !pgPod(p).Ready {
			return nil, errors.New("The replica changed or is no longer ready.")
		}
		for _, in := range cnpg.ParseInstances(obj) {
			if in.Name == q.Instance && in.Status == "failed" {
				return nil, errors.New("A failed replica cannot be promoted.")
			}
		}
		patch["status"] = gin.H{"targetPrimary": q.Instance, "targetPrimaryTimestamp": now.Format(metav1.RFC3339Micro), "phase": "Switchover in progress", "phaseReason": "Switching over to " + q.Instance}
		subresource = []string{"status"}
	default:
		return nil, errors.New("Unknown PostgreSQL operation.")
	}
	k, _ := det.Kind("Cluster")
	encoded, err := json.Marshal(patch)
	if err != nil {
		return nil, err
	}
	_, err = dyn.Resource(k.GVR()).Namespace(t.Namespace).Patch(ctx, t.Name, types.MergePatchType, encoded, metav1.PatchOptions{}, subresource...)
	if err != nil {
		return nil, err
	}
	return gin.H{"accepted": true}, nil
}

func postgresRoutes(v *gin.RouterGroup, client *k8s.Client) {
	handle := func(c *gin.Context) {
		cluster := c.Query("cluster")
		t := pgTarget{Cluster: cluster, Name: c.Query("name"), Namespace: c.Query("namespace"), UID: c.Query("uid")}
		var q pgAction
		write := c.Request.Method == "POST"
		if cluster == "" || (write && (c.ShouldBindJSON(&q) != nil || !q.Confirmed || !q.Target.valid() || q.Target.Cluster != cluster)) ||
			(!write && (t.Name != "" || t.Namespace != "" || t.UID != "") && !t.valid()) {
			c.JSON(400, gin.H{"error": "Select a valid Kubernetes context and PostgreSQL cluster."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 25*time.Second)
		defer cancel()
		dyn, err := client.GetDynamicClient(cluster)
		fail := func(err error) { c.JSON(502, gin.H{"error": err.Error()}) }
		if err != nil {
			fail(err)
			return
		}
		det, err := cnpg.Detect(ctx, dyn)
		if err != nil {
			fail(err)
			return
		}
		k, ok := det.Kind("Cluster")
		if !ok {
			fail(fmt.Errorf("CloudNativePG Cluster CRD not found or inaccessible in %s.", cluster))
			return
		}
		if !write && t.Name == "" {
			rows, e := dyn.Resource(k.GVR()).List(ctx, metav1.ListOptions{})
			if e != nil {
				fail(e)
				return
			}
			items := make([]pgSummary, 0, len(rows.Items))
			for i := range rows.Items {
				items = append(items, pgSummaryOf(&rows.Items[i], det))
			}
			sort.Slice(items, func(i, j int) bool {
				a, b := items[i], items[j]
				if a.Namespace == b.Namespace {
					return a.Name < b.Name
				}
				return a.Namespace < b.Namespace
			})
			c.JSON(200, gin.H{"items": items})
			return
		}
		var kube kubernetes.Interface
		if !write || q.Action == "promote" {
			if k, e := client.GetClientForCluster(cluster); e == nil && k != nil {
				kube = k
			}
		}
		var response gin.H
		if write {
			response, err = q.apply(ctx, dyn, det, kube)
		} else {
			response, err = t.status(ctx, dyn, det, kube)
		}
		if err != nil {
			fail(err)
			return
		}
		c.JSON(200, response)
	}
	v.GET("/workspace/cnpg", handle)
	v.POST("/workspace/cnpg", handle)
}
