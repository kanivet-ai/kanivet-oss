package nodeload

import (
	"context"
	"fmt"
	"sort"
	"sync"
	"time"

	corev1 "k8s.io/api/core/v1"
	"k8s.io/apimachinery/pkg/api/resource"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"

	"github.com/kanivet/backend/internal/finops"
	"github.com/kanivet/backend/internal/k8s/podcache"
)

// PodUsageSource lists metrics-server's pod metrics. The metrics service
// implements it next to UsageSource; a usage source without it leaves pod
// usage out.
type PodUsageSource interface {
	ListPodMetrics(ctx context.Context, cluster, namespace string) (*unstructured.UnstructuredList, error)
}

// NodePod is one pod bound to a node, as the node's detail view lists it.
// CPU is in millicores and memory in bytes.
type NodePod struct {
	Namespace string `json:"namespace"`
	Name      string `json:"name"`
	// Status reads like kubectl's STATUS column: the waiting or terminated
	// reason of a container (CrashLoopBackOff, OOMKilled), Init:…, or
	// Terminating, falling back to the phase.
	Status          string    `json:"status"`
	Phase           string    `json:"phase"`
	Terminating     bool      `json:"terminating,omitempty"`
	Ready           int       `json:"ready"`
	Containers      int       `json:"containers"`
	Restarts        int32     `json:"restarts"`
	CreatedAt       time.Time `json:"createdAt"`
	OwnerKind       string    `json:"ownerKind,omitempty"`
	OwnerName       string    `json:"ownerName,omitempty"`
	OwnerAPIVersion string    `json:"ownerApiVersion,omitempty"`
	// Finished pods (Succeeded, Failed) are listed but no longer hold their
	// requests on the node.
	Finished       bool   `json:"finished,omitempty"`
	CPURequests    int64  `json:"cpuRequests"`
	MemoryRequests int64  `json:"memoryRequests"`
	CPULimits      int64  `json:"cpuLimits"`
	MemoryLimits   int64  `json:"memoryLimits"`
	CPUUsage       *int64 `json:"cpuUsage,omitempty"`
	MemoryUsage    *int64 `json:"memoryUsage,omitempty"`
}

// NodePods is every pod bound to one node.
type NodePods struct {
	Node string    `json:"node"`
	Pods []NodePod `json:"pods"`
	// UsageError says why usage is missing, typically that the cluster has
	// no metrics-server.
	UsageError string `json:"usageError,omitempty"`
	// Stale is set while the pod watch cannot reach the cluster: the pods are
	// as of LastSyncAt, not live.
	Stale      bool       `json:"stale,omitempty"`
	LastSyncAt *time.Time `json:"lastSyncAt,omitempty"`
}

// Pods lists the pods bound to node, from the shared pod cache, with
// metrics-server's usage joined when the cluster has it.
func (s *Service) Pods(ctx context.Context, cluster, node string) (*NodePods, error) {
	var (
		wg       sync.WaitGroup
		usage    *unstructured.UnstructuredList
		usageErr error
	)
	if src, ok := s.usage.(PodUsageSource); ok {
		wg.Add(1)
		go func() {
			defer wg.Done()
			usage, usageErr = src.ListPodMetrics(ctx, cluster, "")
		}()
	}
	all, err := s.pods.List(ctx, cluster)
	wg.Wait()
	if err != nil {
		return nil, err
	}

	out := &NodePods{Node: node, Pods: []NodePod{}}
	for _, p := range all {
		if p.Spec.NodeName == node {
			out.Pods = append(out.Pods, nodePod(p))
		}
	}
	sort.Slice(out.Pods, func(i, j int) bool {
		a, b := out.Pods[i], out.Pods[j]
		if a.Namespace != b.Namespace {
			return a.Namespace < b.Namespace
		}
		return a.Name < b.Name
	})

	if usageErr != nil {
		out.UsageError = usageErr.Error()
	} else if usage != nil {
		addPodUsage(out.Pods, usage)
	}
	if hr, ok := s.pods.(podcache.HealthReporter); ok {
		h := hr.Health(cluster)
		if h.Stale() {
			out.Stale = true
		}
		if !h.LastSyncAt.IsZero() {
			t := h.LastSyncAt
			out.LastSyncAt = &t
		}
	}
	return out, nil
}

func nodePod(p *corev1.Pod) NodePod {
	np := NodePod{
		Namespace:   p.Namespace,
		Name:        p.Name,
		Status:      podStatus(p),
		Phase:       string(p.Status.Phase),
		Terminating: p.DeletionTimestamp != nil,
		Containers:  len(p.Spec.Containers),
		CreatedAt:   p.CreationTimestamp.Time,
		Finished:    p.Status.Phase == corev1.PodSucceeded || p.Status.Phase == corev1.PodFailed,
	}
	for _, cs := range p.Status.ContainerStatuses {
		if cs.Ready {
			np.Ready++
		}
		np.Restarts += cs.RestartCount
	}
	// Native sidecars count towards READY, as in kubectl.
	for _, cs := range p.Status.InitContainerStatuses {
		if !isRestartableInit(p, cs.Name) {
			continue
		}
		np.Containers++
		if cs.Ready {
			np.Ready++
		}
		np.Restarts += cs.RestartCount
	}
	for _, ref := range p.OwnerReferences {
		if ref.Controller != nil && *ref.Controller {
			np.OwnerKind, np.OwnerName, np.OwnerAPIVersion = ref.Kind, ref.Name, ref.APIVersion
			break
		}
	}
	np.CPURequests, np.MemoryRequests = finops.PodRequests(&p.Spec)
	for _, c := range p.Spec.Containers {
		if q, ok := c.Resources.Limits[corev1.ResourceCPU]; ok {
			np.CPULimits += q.MilliValue()
		}
		if q, ok := c.Resources.Limits[corev1.ResourceMemory]; ok {
			np.MemoryLimits += q.Value()
		}
	}
	return np
}

// podStatus follows kubectl's printer: the pod's reason, then any init
// container that has not finished, then the app containers' waiting or
// terminated reasons, and Terminating once the pod is being deleted.
func podStatus(p *corev1.Pod) string {
	reason := string(p.Status.Phase)
	if p.Status.Reason != "" {
		reason = p.Status.Reason
	}

	initializing := false
	for i, c := range p.Status.InitContainerStatuses {
		switch {
		case c.State.Terminated != nil && c.State.Terminated.ExitCode == 0:
			continue
		case isRestartableInit(p, c.Name) && c.Started != nil && *c.Started:
			// A native sidecar that has started counts as initialized.
			continue
		case c.State.Terminated != nil:
			if c.State.Terminated.Reason != "" {
				reason = "Init:" + c.State.Terminated.Reason
			} else if c.State.Terminated.Signal != 0 {
				reason = fmt.Sprintf("Init:Signal:%d", c.State.Terminated.Signal)
			} else {
				reason = fmt.Sprintf("Init:ExitCode:%d", c.State.Terminated.ExitCode)
			}
		case c.State.Waiting != nil && c.State.Waiting.Reason != "" && c.State.Waiting.Reason != "PodInitializing":
			reason = "Init:" + c.State.Waiting.Reason
		default:
			reason = fmt.Sprintf("Init:%d/%d", i, len(p.Spec.InitContainers))
		}
		initializing = true
		break
	}

	if !initializing {
		hasRunning := false
		for i := len(p.Status.ContainerStatuses) - 1; i >= 0; i-- {
			c := p.Status.ContainerStatuses[i]
			switch {
			case c.State.Waiting != nil && c.State.Waiting.Reason != "":
				reason = c.State.Waiting.Reason
			case c.State.Terminated != nil && c.State.Terminated.Reason != "":
				reason = c.State.Terminated.Reason
			case c.State.Terminated != nil && c.State.Terminated.Signal != 0:
				reason = fmt.Sprintf("Signal:%d", c.State.Terminated.Signal)
			case c.State.Terminated != nil:
				reason = fmt.Sprintf("ExitCode:%d", c.State.Terminated.ExitCode)
			case c.Ready && c.State.Running != nil:
				hasRunning = true
			}
		}
		// A container that completed while others still run (a finished
		// sidecar) does not make the pod Completed.
		if reason == "Completed" && hasRunning {
			reason = "Running"
			if !podReady(p) {
				reason = "NotReady"
			}
		}
	}

	if p.DeletionTimestamp != nil {
		if p.Status.Reason == "NodeLost" {
			return "Unknown"
		}
		return "Terminating"
	}
	return reason
}

func isRestartableInit(p *corev1.Pod, name string) bool {
	for _, c := range p.Spec.InitContainers {
		if c.Name == name {
			return c.RestartPolicy != nil && *c.RestartPolicy == corev1.ContainerRestartPolicyAlways
		}
	}
	return false
}

func podReady(p *corev1.Pod) bool {
	for _, c := range p.Status.Conditions {
		if c.Type == corev1.PodReady {
			return c.Status == corev1.ConditionTrue
		}
	}
	return false
}

// addPodUsage joins metrics-server's per-container usage, summed per pod.
func addPodUsage(pods []NodePod, list *unstructured.UnstructuredList) {
	if len(pods) == 0 {
		return
	}
	index := make(map[string]int, len(pods))
	for i := range pods {
		index[pods[i].Namespace+"/"+pods[i].Name] = i
	}
	for i := range list.Items {
		item := &list.Items[i]
		idx, ok := index[item.GetNamespace()+"/"+item.GetName()]
		if !ok {
			continue
		}
		containers, _, _ := unstructured.NestedSlice(item.Object, "containers")
		var cpuMilli, memBytes int64
		seen := false
		for _, c := range containers {
			cm, ok := c.(map[string]interface{})
			if !ok {
				continue
			}
			usage, _, _ := unstructured.NestedStringMap(cm, "usage")
			cpu, cpuErr := resource.ParseQuantity(usage["cpu"])
			mem, memErr := resource.ParseQuantity(usage["memory"])
			if cpuErr != nil || memErr != nil {
				continue
			}
			cpuMilli += cpu.MilliValue()
			memBytes += mem.Value()
			seen = true
		}
		if seen {
			cpu, mem := cpuMilli, memBytes
			pods[idx].CPUUsage = &cpu
			pods[idx].MemoryUsage = &mem
		}
	}
}
