package main

import (
	"bytes"
	core "k8s.io/api/core/v1"
	meta "k8s.io/apimachinery/pkg/apis/meta/v1"
	"testing"
	"time"
)

func syntheticNode() nodeRequest {
	return nodeRequest{nodeCommand: nodeCommand{Cluster: "fixture", Action: "drain", Target: reference{APIVersion: "v1", Kind: "Node", Name: "worker", UID: "uid1", ResourceVersion: "1"}, IgnoreDaemonsets: true, GracePeriod: 30}, DryRun: true}
}
func TestNodeReviewScope(t *testing.T) {
	q := syntheticNode()
	data := []byte(`{"cluster":"fixture","target":{"apiVersion":"v1","kind":"Node","namespace":"","name":"worker","uid":"uid1","resourceVersion":"1"},"action":"drain","ignoreDaemonsets":true,"deleteEmptyDir":false,"gracePeriod":30,"dryRun":true,"confirmed":false}`)
	for _, bad := range [][]byte{
		bytes.Replace(data, []byte(`"gracePeriod":30,`), nil, 1),
		bytes.Replace(data, []byte(`"ignoreDaemonsets":true`), []byte(`"ignoreDaemonsets":null`), 1),
		bytes.Replace(data, []byte(`"deleteEmptyDir":false`), []byte(`"force":true`), 1),
	} {
		if _, err := decodeNodeRequest(bytes.NewReader(bad)); err == nil {
			t.Fatal("missing or unsupported drain option accepted")
		}
	}
	if parsed, err := decodeNodeRequest(bytes.NewReader(data)); err != nil || parsed != q {
		t.Fatal("valid draft did not decode", err)
	}
	for _, change := range []func(*nodeRequest){
		func(r *nodeRequest) { r.Target.Namespace = "default" }, func(r *nodeRequest) { r.Target.Kind = "Pod" },
		func(r *nodeRequest) { r.Target.UID = "" }, func(r *nodeRequest) { r.Target.ResourceVersion = "" },
		func(r *nodeRequest) { r.GracePeriod = -1 }, func(r *nodeRequest) { r.GracePeriod = 3601 },
		func(r *nodeRequest) { r.Confirmed = true }, func(r *nodeRequest) { r.Review = "unexpected" },
		func(r *nodeRequest) { r.DryRun = false }, func(r *nodeRequest) { r.Action = "force" },
	} {
		changed := q
		change(&changed)
		if changed.validate() == nil {
			t.Fatalf("invalid command accepted %v", changed)
		}
	}
	reviews := &nodeReviews{plans: make(map[string]nodePlan)}
	plan := nodePlan{command: q.nodeCommand, expires: time.Now().Add(time.Minute)}
	id, err := reviews.remember(plan)
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := reviews.take(id, q.nodeCommand); !ok {
		t.Fatal("review rejected")
	}
	if _, ok := reviews.take(id, q.nodeCommand); ok {
		t.Fatal("review reused")
	}
	id, _ = reviews.remember(plan)
	changed := q.nodeCommand
	changed.Cluster = "fixture-other"
	if _, ok := reviews.take(id, changed); ok {
		t.Fatal("review used for another cluster")
	}
	id, _ = reviews.remember(plan)
	changed = q.nodeCommand
	changed.DeleteEmptyDir = true
	if _, ok := reviews.take(id, changed); ok {
		t.Fatal("review used after options changed")
	}
	plan.expires = time.Now().Add(-time.Minute)
	id, _ = reviews.remember(plan)
	if _, ok := reviews.take(id, q.nodeCommand); ok {
		t.Fatal("expired review accepted")
	}
}
func TestNodePodEligibility(t *testing.T) {
	q := syntheticNode()
	p := core.Pod{ObjectMeta: meta.ObjectMeta{Name: "web", Namespace: "shop", UID: "p1", ResourceVersion: "9"}, Spec: core.PodSpec{NodeName: "worker"}}
	system, empty, daemon, mirror, other := p, p, p, p, p
	system.Namespace = "kube-system"
	empty.Spec.Volumes = []core.Volume{{VolumeSource: core.VolumeSource{EmptyDir: &core.EmptyDirVolumeSource{}}}}
	daemon.OwnerReferences = []meta.OwnerReference{{Kind: "DaemonSet"}}
	mirror.Annotations = map[string]string{core.MirrorPodAnnotationKey: "static"}
	other.Spec.NodeName = "other"
	var result nodeOutcome
	pods := q.candidates([]core.Pod{system, daemon, mirror, other, empty, p}, &result)
	if len(result.Skipped) != 5 || len(pods) != 1 || pods[0].UID != "p1" || pods[0].ResourceVersion != "9" || pods[0].Namespace != "shop" {
		t.Fatal("incorrect drain eligibility")
	}
	eviction := q.eviction(pods[0])
	opts := eviction.DeleteOptions
	if eviction.Namespace != "shop" || eviction.Name != "web" || len(opts.DryRun) != 1 || opts.DryRun[0] != meta.DryRunAll ||
		*opts.GracePeriodSeconds != 30 || *opts.Preconditions.UID != "p1" || *opts.Preconditions.ResourceVersion != "9" {
		t.Fatal("missing dry-run or preconditions")
	}
	q.DryRun = false
	opts = q.eviction(pods[0]).DeleteOptions
	if len(opts.DryRun) != 0 || *opts.Preconditions.UID != "p1" || *opts.Preconditions.ResourceVersion != "9" {
		t.Fatal("commit lacks Pod identity")
	}
	q.IgnoreDaemonsets = false
	q.DeleteEmptyDir = true
	if q.exclusion(&empty) != "" || q.exclusion(&daemon) != "" || q.exclusion(&mirror) == "" || q.exclusion(&system) == "" {
		t.Fatal("exclusions not enforced")
	}
}
func TestNodeTaintPreservation(t *testing.T) {
	q := syntheticNode()
	q.Action = "taint"
	q.Key = "example.com/dedicated"
	q.Value = "gpu"
	q.Effect = "NoSchedule"
	node := core.Node{ObjectMeta: meta.ObjectMeta{Name: "worker", UID: "uid1", ResourceVersion: "1"}}
	node.Spec.Taints = []core.Taint{{Key: q.Key, Effect: core.TaintEffectNoExecute, Value: "other"}, {Key: q.Key, Effect: core.TaintEffectNoSchedule, Value: "old"}}
	if q.validate() != nil || q.prepare(&node) != nil || len(node.Spec.Taints) != 2 || node.Spec.Taints[0].Value != "other" || node.Spec.Taints[1].Value != "gpu" {
		t.Fatal("unrelated taint changed")
	}
	node.UID = "replaced"
	if q.prepare(&node) == nil {
		t.Fatal("accepted a replacement node")
	}
	q.Key = "bad/key/other"
	if q.validate() == nil {
		t.Fatal("invalid key accepted")
	}
}
