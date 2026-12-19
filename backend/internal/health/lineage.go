package health

import (
	"encoding/json"

	corev1 "k8s.io/api/core/v1"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
)

// Member records the object actually observed, separate from the host owner.
// Virtual labels are evidence for grouping only, never a patch destination.
type Member struct {
	ReadyPeer  *Peer    `json:"readyPeer,omitempty"`
	Name       string   `json:"name"`
	UID        string   `json:"uid"`
	Restarts   int64    `json:"restarts"`
	Containers []string `json:"containers,omitempty"`
}

// A ready peer is a comparison point, never a remediation target.
type Peer struct {
	Name     string `json:"name"`
	Restarts int64  `json:"restarts"`
}

type controllerKey struct{ namespace, kind, uid string }

func peerKey(p *corev1.Pod) (controllerKey, bool) {
	var key controllerKey
	for _, r := range p.OwnerReferences {
		if r.Controller == nil || !*r.Controller {
			continue
		}
		if key.uid != "" || r.UID == "" {
			return controllerKey{}, false
		}
		switch r.Kind {
		case "ReplicaSet", "StatefulSet", "DaemonSet", "ReplicationController":
			key = controllerKey{p.Namespace, r.Kind, string(r.UID)}
		default:
			return controllerKey{}, false
		}
	}
	return key, key.uid != ""
}
func attachLineage(signals []Signal, pods []*corev1.Pod) {
	byPod := map[string]*corev1.Pod{}
	for _, sig := range signals {
		if sig.Object.Kind == "Pod" {
			byPod[sig.Object.Namespace+"/"+sig.Object.Name] = nil
		}
	}
	if len(byPod) == 0 {
		return
	}
	peers := map[controllerKey]*corev1.Pod{}
	for _, p := range pods {
		if _, ok := byPod[p.Namespace+"/"+p.Name]; ok {
			byPod[p.Namespace+"/"+p.Name] = p
			continue
		}
		if p.DeletionTimestamp != nil || p.Status.Phase != corev1.PodRunning {
			continue
		}
		key, ok := peerKey(p)
		if !ok {
			continue
		}
		if old := peers[key]; old != nil && old.Name < p.Name {
			continue
		}
		for _, c := range p.Status.Conditions {
			if c.Type == corev1.PodReady && c.Status == corev1.ConditionTrue {
				peers[key] = p
				break
			}
		}
	}
	for i := range signals {
		sig := &signals[i]
		if sig.Object.Kind != "Pod" {
			continue
		}
		if sig.Group.Kind == "Service" {
			sig.partition = "/pod/" + sig.Object.Name
		}
		p := byPod[sig.Object.Namespace+"/"+sig.Object.Name]
		if p == nil {
			continue
		}
		m := &Member{Name: p.Name, UID: string(p.UID)}
		for _, cs := range allStatuses(p) {
			m.Restarts += int64(cs.RestartCount)
			if cs.State.Waiting != nil || (!cs.Ready && (cs.State.Terminated == nil || cs.State.Terminated.ExitCode != 0)) {
				m.Containers = append(m.Containers, cs.Name)
			}
		}
		if key, ok := peerKey(p); ok && sig.Group.Kind != "Service" {
			if peer := peers[key]; peer != nil {
				m.ReadyPeer = &Peer{Name: peer.Name}
				for _, cs := range allStatuses(peer) {
					m.ReadyPeer.Restarts += int64(cs.RestartCount)
				}
			}
		}
		sig.member = m
		if sig.Group.Kind != "Service" {
			continue
		}
		// Without a controller identity a shared Service is insufficient evidence.

		ns := p.Annotations["vcluster.loft.sh/object-namespace"]
		vc := p.Labels["vcluster.loft.sh/managed-by"]
		var refs []metav1.OwnerReference
		if ns == "" || vc == "" || json.Unmarshal([]byte(p.Annotations["vcluster.loft.sh/owner-references"]), &refs) != nil {
			continue
		}
		for _, r := range refs {
			if r.Controller != nil && *r.Controller && r.UID != "" && r.Kind != "" && r.Name != "" {
				sig.virtualOwner = vc + "/" + ns + "/" + r.Kind + "/" + r.Name
				sig.partition = "/virtual/" + sig.virtualOwner + "/" + string(r.UID)
				break
			}
		}
	}
}
