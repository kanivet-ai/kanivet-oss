package main

// Node operations require a fresh, one-use review. The review holds only
// identities and options. No client, Pod body or credentials are retained.
import (
	"context"
	"crypto/rand"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"slices"
	"sort"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/k8s"
	core "k8s.io/api/core/v1"
	policy "k8s.io/api/policy/v1"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	meta "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/fields"
	"k8s.io/apimachinery/pkg/types"
	"k8s.io/apimachinery/pkg/util/validation"
	"k8s.io/client-go/kubernetes"
)

type nodeCommand struct {
	Cluster                          string
	Target                           reference
	Action                           string
	IgnoreDaemonsets, DeleteEmptyDir bool
	GracePeriod                      int64
	Key, Value, Effect               string
}
type nodeRequest struct {
	nodeCommand
	DryRun, Confirmed bool
	Review            string
}
type nodePlan struct {
	expires time.Time
	command nodeCommand
	pods    []reference
}
type nodeReviews struct {
	sync.Mutex
	plans map[string]nodePlan
}

func (r *nodeReviews) remember(plan nodePlan) (string, error) {
	r.Lock()
	defer r.Unlock()
	for key, p := range r.plans {
		if !time.Now().Before(p.expires) {
			delete(r.plans, key)
		}
	}
	if len(r.plans) >= 128 {
		return "", errors.New("Too many active reviews. Wait a minute before retrying.")
	}
	key := rand.Text()
	r.plans[key] = plan
	return key, nil
}
func (r *nodeReviews) take(key string, q nodeCommand) (nodePlan, bool) {
	r.Lock()
	defer r.Unlock()
	p, ok := r.plans[key]
	delete(r.plans, key)
	return p, ok && time.Now().Before(p.expires) && p.command == q
}
func (q nodeRequest) validate() error {
	t := q.Target
	if q.Cluster == "" || t.Kind != "Node" || t.APIVersion != "v1" || t.Namespace != "" || t.UID == "" || t.ResourceVersion == "" || len(validation.IsDNS1123Subdomain(t.Name)) != 0 {
		return errors.New("Choose a current cluster-scoped Node.")
	}
	if q.DryRun == q.Confirmed || q.Confirmed != (q.Review != "") {
		return errors.New("Review this action before confirming.")
	}
	switch q.Action {
	case "taint":
		if len(validation.IsQualifiedName(q.Key)) != 0 || len(validation.IsValidLabelValue(q.Value)) != 0 || !slices.Contains([]string{"NoSchedule", "PreferNoSchedule", "NoExecute"}, q.Effect) {
			return errors.New("Check the taint key, value and effect.")
		}
	case "drain":
		if q.GracePeriod < 0 || q.GracePeriod > 3600 {
			return errors.New("Grace period must be 0–3600 seconds.")
		}
	case "cordon", "uncordon":
	default:
		return errors.New("Unknown Node operation.")
	}
	return nil
}
func (q nodeCommand) prepare(node *core.Node) error {
	if node.Name != q.Target.Name || node.Namespace != "" || string(node.UID) != q.Target.UID || node.ResourceVersion != q.Target.ResourceVersion || node.DeletionTimestamp != nil {
		return errors.New("Node changed or was replaced. Reopen it from the list.")
	}
	switch q.Action {
	case "drain", "cordon":
		node.Spec.Unschedulable = true
	case "uncordon":
		node.Spec.Unschedulable = false
	case "taint":
		t := core.Taint{Key: q.Key, Value: q.Value, Effect: core.TaintEffect(q.Effect)}
		for i, existing := range node.Spec.Taints {
			if existing.Key == t.Key && existing.Effect == t.Effect {
				node.Spec.Taints[i].Value = t.Value
				return nil
			}
		}
		node.Spec.Taints = append(node.Spec.Taints, t)
	}
	return nil
}
func (q nodeCommand) exclusion(p *core.Pod) string {
	if p.Spec.NodeName != q.Target.Name || p.Name == "" || p.Namespace == "" || p.UID == "" || p.ResourceVersion == "" {
		return "Unverified Pod identity"
	}
	if p.Namespace == "kube-system" {
		return "kube-system namespace"
	}
	if p.DeletionTimestamp != nil {
		return "Already terminating"
	}
	if _, ok := p.Annotations[core.MirrorPodAnnotationKey]; ok {
		return "Static mirror Pod"
	}
	if q.IgnoreDaemonsets {
		for _, owner := range p.OwnerReferences {
			if owner.Kind == "DaemonSet" {
				return "DaemonSet pod"
			}
		}
	}
	if !q.DeleteEmptyDir {
		for _, v := range p.Spec.Volumes {
			if v.EmptyDir != nil {
				return "has emptyDir volume"
			}
		}
	}
	return ""
}

type nodeOutcome struct {
	Deleted  []k8s.PodInfo `json:"deletedPods"`
	Skipped  []k8s.PodInfo `json:"skippedPods"`
	Failed   []k8s.PodInfo `json:"failedPods"`
	Eligible []k8s.PodInfo `json:"eligiblePods"`
}

func (q nodeCommand) candidates(rows []core.Pod, result *nodeOutcome) []reference {
	var out []reference
	for i := range rows {
		p := &rows[i]
		if reason := q.exclusion(p); reason != "" {
			result.Skipped = append(result.Skipped, k8s.PodInfo{Name: p.Name, Namespace: p.Namespace, Reason: reason})
			continue
		}
		out = append(out, reference{Kind: "Pod", APIVersion: "v1", Name: p.Name, Namespace: p.Namespace, UID: string(p.UID), ResourceVersion: p.ResourceVersion})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Namespace != out[j].Namespace {
			return out[i].Namespace < out[j].Namespace
		}
		return out[i].Name < out[j].Name
	})
	return out
}

// Copy both object preconditions and the reviewed grace period into each
// individual eviction. Dry runs use both the request parameter and the body.
func (q nodeRequest) eviction(p reference) *policy.Eviction {
	uid := types.UID(p.UID)
	opts := &meta.DeleteOptions{
		GracePeriodSeconds: &q.GracePeriod,
		Preconditions:      &meta.Preconditions{UID: &uid, ResourceVersion: &p.ResourceVersion},
	}
	if q.DryRun {
		opts.DryRun = []string{meta.DryRunAll}
	}
	return &policy.Eviction{ObjectMeta: meta.ObjectMeta{Name: p.Name, Namespace: p.Namespace}, DeleteOptions: opts}
}

func (q nodeRequest) execute(ctx context.Context, kube kubernetes.Interface, previous nodePlan) (nodePlan, nodeOutcome, error) {
	var result nodeOutcome
	plan := nodePlan{command: q.nodeCommand}
	nodes := kube.CoreV1().Nodes()
	node, err := nodes.Get(ctx, q.Target.Name, meta.GetOptions{})
	if err != nil {
		return plan, result, fmt.Errorf("read Node: %w", err)
	}
	if err = q.prepare(node); err != nil {
		return plan, result, err
	}
	if q.Action == "drain" {
		items, e := kube.CoreV1().Pods("").List(ctx, meta.ListOptions{FieldSelector: fields.OneTermEqualSelector("spec.nodeName", node.Name).String()})
		if e != nil {
			return plan, result, fmt.Errorf("list Pods on Node: %w", e)
		}
		plan.pods = q.candidates(items.Items, &result)
		if !q.DryRun && !slices.Equal(plan.pods, previous.pods) {
			return plan, result, errors.New("The Pods on this node changed. Review drain again.")
		}
	}
	var dry []string
	if q.DryRun {
		dry = []string{meta.DryRunAll}
	}
	// Kubernetes checks resourceVersion atomically. RBAC is enforced for the
	// selected client on both validation and submission.
	updated, err := nodes.Update(ctx, node, meta.UpdateOptions{DryRun: dry, FieldValidation: "Strict"})
	if err != nil {
		return plan, result, fmt.Errorf("update Node: %w", err)
	}
	if q.Action == "drain" && !updated.Spec.Unschedulable {
		return plan, result, errors.New("Node is still schedulable. No Pods were evicted.")
	}
	for _, p := range plan.pods {
		info := k8s.PodInfo{Name: p.Name, Namespace: p.Namespace}
		req := q.eviction(p)
		// Never fall back to a plain DELETE. Disruption budgets can still
		// reject an eviction after an earlier dry run succeeded.
		err = ctx.Err()
		if err == nil && q.DryRun {
			err = kube.PolicyV1().RESTClient().Post().
				AbsPath("/api/v1").Namespace(p.Namespace).Resource("pods").
				Name(p.Name).SubResource("eviction").Param("dryRun", meta.DryRunAll).
				Body(req).Do(ctx).Error()
		} else if err == nil {
			err = kube.PolicyV1().Evictions(p.Namespace).Evict(ctx, req)
		}
		if err != nil {
			switch {
			case apierrors.IsTooManyRequests(err):
				info.Reason = "Eviction refused by a disruption budget or rate limit"
			case apierrors.IsForbidden(err):
				info.Reason = "Eviction forbidden"
			case apierrors.IsConflict(err), apierrors.IsNotFound(err):
				info.Reason = "Pod changed or was removed"
			case ctx.Err() != nil:
				info.Reason = "Timed out. Check Pod status before retrying."
			default:
				info.Reason = "Eviction unavailable. Check Pod status."
			}
			result.Failed = append(result.Failed, info)
		} else if q.DryRun {
			result.Eligible = append(result.Eligible, info)
		} else {
			result.Deleted = append(result.Deleted, info)
		}
	}
	plan.expires = time.Now().Add(2 * time.Minute)
	return plan, result, nil
}

// A missing grace period must not turn into immediate eviction. Require
// explicit drain decisions even for false and zero.
func decodeNodeRequest(body io.Reader) (nodeRequest, error) {
	var wire struct {
		nodeRequest
		IgnoreDaemonsets, DeleteEmptyDir *bool
		GracePeriod                      *int64
	}
	input := json.NewDecoder(body)
	input.DisallowUnknownFields()
	if input.Decode(&wire) != nil || input.Decode(new(any)) != io.EOF {
		return nodeRequest{}, errors.New("Check the Node operation and options.")
	}
	q := wire.nodeRequest
	if q.Action == "drain" {
		if wire.IgnoreDaemonsets == nil || wire.DeleteEmptyDir == nil || wire.GracePeriod == nil {
			return nodeRequest{}, errors.New("Review all drain options before continuing.")
		}
		q.IgnoreDaemonsets = *wire.IgnoreDaemonsets
		q.DeleteEmptyDir = *wire.DeleteEmptyDir
		q.GracePeriod = *wire.GracePeriod
	} else if wire.IgnoreDaemonsets != nil || wire.DeleteEmptyDir != nil || wire.GracePeriod != nil {
		return nodeRequest{}, errors.New("Drain options require a drain operation.")
	}
	return q, q.validate()
}

func nodeActions(client *k8s.Client) gin.HandlerFunc {
	reviews := &nodeReviews{plans: make(map[string]nodePlan)}
	return func(c *gin.Context) {
		q, err := decodeNodeRequest(http.MaxBytesReader(c.Writer, c.Request.Body, 32<<10))
		if err != nil {
			c.JSON(400, gin.H{"error": err.Error()})
			return
		}
		var previous nodePlan
		if q.Confirmed {
			var ok bool
			previous, ok = reviews.take(q.Review, q.nodeCommand)
			if !ok {
				c.JSON(409, gin.H{"error": "Review expired or changed. Review the action again."})
				return
			}
		}
		kube, err := client.GetClientForCluster(q.Cluster)
		if err != nil {
			c.JSON(503, gin.H{"error": "Selected cluster is unavailable."})
			return
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 26*time.Second)
		defer cancel()
		plan, result, err := q.execute(ctx, kube, previous)
		if err != nil {
			c.JSON(422, gin.H{"error": err.Error()})
			return
		}
		key := ""
		if q.DryRun && len(result.Failed) == 0 {
			key, err = reviews.remember(plan)
			if err != nil {
				c.JSON(429, gin.H{"error": err.Error()})
				return
			}
		}
		c.JSON(200, gin.H{"result": result, "review": key, "success": len(result.Failed) == 0, "dryRun": q.DryRun})
	}
}
