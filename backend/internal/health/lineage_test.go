package health

import (
	v1 "k8s.io/api/core/v1"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"testing"
	"time"
)

func TestVirtualLineage(t *testing.T) {
	var pods []*v1.Pod
	var signals []Signal
	for _, name := range []string{"z", "a", "b", "unknown", "other"} {
		p := &v1.Pod{ObjectMeta: metav1.ObjectMeta{Name: name, Namespace: "host", Annotations: map[string]string{"vcluster.loft.sh/object-namespace": "virtual"}, Labels: map[string]string{"vcluster.loft.sh/managed-by": "vc"}}}
		if name == "a" || name == "z" {
			p.Annotations["vcluster.loft.sh/owner-references"] = `[{"controller":true,"uid":"r","kind":"ReplicaSet","name":"web"}]`
		}
		pods = append(pods, p)
		signals = append(signals, Signal{Object: podRef(p), Group: ResourceRef{Kind: "Service", Name: "vc"}, Rule: "crash", Message: name})
	}
	attachLineage(signals, pods)
	got := group(signals)
	if len(got) != 4 || got[0].Count != 2 || got[0].VirtualOwner != "vc/virtual/ReplicaSet/web" || got[0].Message != "a" {
		t.Fatalf("%+v", got)
	}
}

func TestIgnoreExpiry(t *testing.T) {
	store := NewIgnoreStore("")
	past := time.Now().Add(-time.Hour)
	ig := Ignore{Cluster: "sbx", CheckID: "privileged", ExpiresAt: &past}
	if err := store.Add(ig); err != nil {
		t.Fatal(err)
	}
	if len(store.List("sbx")) != 0 {
		t.Fatal("expired exception still active")
	}
	ig.ExpiresAt = nil
	if err := store.Add(ig); err != nil {
		t.Fatal(err)
	}
	if len(store.List("sbx")) != 1 {
		t.Fatal("could not renew exception")
	}
}

func TestReadyPeerRequiresUnambiguousController(t *testing.T) {
	yes := true
	failed := &v1.Pod{ObjectMeta: metav1.ObjectMeta{Name: "failed", Namespace: "ns", OwnerReferences: []metav1.OwnerReference{{Controller: &yes, Kind: "ReplicaSet", UID: "one"}}}}
	peer := failed.DeepCopy()
	peer.Name = "ready"
	peer.Status = v1.PodStatus{Phase: v1.PodRunning, Conditions: []v1.PodCondition{{Type: v1.PodReady, Status: v1.ConditionTrue}}}
	signals := []Signal{{Object: podRef(failed)}}
	check := func(expected bool) {
		t.Helper()
		attachLineage(signals, []*v1.Pod{peer, failed})
		if (signals[0].member.ReadyPeer != nil) != expected {
			t.Fatal("unexpected comparison", signals[0].member)
		}
	}
	check(true)
	peer.OwnerReferences[0].UID = "other"
	check(false)
	peer.OwnerReferences = failed.OwnerReferences
	peer.Status.Conditions[0].Status = v1.ConditionFalse
	check(false)
	peer.Status.Conditions[0].Status = v1.ConditionTrue
	peer.OwnerReferences = append(peer.OwnerReferences, peer.OwnerReferences[0])
	check(false)
}
