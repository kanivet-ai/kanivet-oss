package nodeload

import (
	"context"
	"errors"
	"strings"
	"testing"

	corev1 "k8s.io/api/core/v1"
	"k8s.io/apimachinery/pkg/api/resource"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
)

type stubPods []*corev1.Pod

func (s stubPods) List(context.Context, string) ([]*corev1.Pod, error) { return s, nil }

type stubUsage struct {
	list *unstructured.UnstructuredList
	err  error
}

func (s stubUsage) ListNodeMetrics(context.Context, string) (*unstructured.UnstructuredList, error) {
	return s.list, s.err
}

func pod(name, node string, phase corev1.PodPhase, cpu, mem string) *corev1.Pod {
	return &corev1.Pod{
		ObjectMeta: metav1.ObjectMeta{Name: name, Namespace: "ns"},
		Spec: corev1.PodSpec{
			NodeName: node,
			Containers: []corev1.Container{{
				Name: "c",
				Resources: corev1.ResourceRequirements{Requests: corev1.ResourceList{
					corev1.ResourceCPU:    resource.MustParse(cpu),
					corev1.ResourceMemory: resource.MustParse(mem),
				}},
			}},
		},
		Status: corev1.PodStatus{Phase: phase},
	}
}

func nodeMetrics(name, cpu, mem string) unstructured.Unstructured {
	return unstructured.Unstructured{Object: map[string]interface{}{
		"metadata": map[string]interface{}{"name": name},
		"usage":    map[string]interface{}{"cpu": cpu, "memory": mem},
	}}
}

var pods = stubPods{
	pod("a", "n1", corev1.PodRunning, "250m", "256Mi"),
	pod("b", "n1", corev1.PodPending, "500m", "1Gi"),
	pod("done", "n1", corev1.PodSucceeded, "4", "8Gi"),
	pod("failed", "n2", corev1.PodFailed, "4", "8Gi"),
	pod("unscheduled", "", corev1.PodPending, "4", "8Gi"),
	pod("c", "n2", corev1.PodRunning, "1", "512Mi"),
}

func TestLoadSumsRequestsOfPodsHoldingTheirReservation(t *testing.T) {
	report, err := NewService(pods, nil).Load(context.Background(), "c")
	if err != nil {
		t.Fatal(err)
	}
	n1 := report.Nodes["n1"]
	if n1 == nil || n1.Pods != 2 || n1.CPURequests != 750 || n1.MemoryRequests != (256+1024)<<20 {
		t.Fatalf("n1 = %+v", n1)
	}
	n2 := report.Nodes["n2"]
	if n2 == nil || n2.Pods != 1 || n2.CPURequests != 1000 {
		t.Fatalf("n2 = %+v", n2)
	}
	if len(report.Nodes) != 2 {
		t.Fatalf("nodes = %v, want only n1 and n2", report.Nodes)
	}
	if n1.CPUUsage != nil || report.UsageError != "" {
		t.Fatalf("usage without a source: %+v, %q", n1, report.UsageError)
	}
}

func TestLoadJoinsMetricsServerUsage(t *testing.T) {
	usage := stubUsage{list: &unstructured.UnstructuredList{Items: []unstructured.Unstructured{
		nodeMetrics("n1", "1200m", "2Gi"),
		nodeMetrics("idle", "15m", "300Mi"),
		nodeMetrics("broken", "", "1Gi"),
	}}}
	report, err := NewService(pods, usage).Load(context.Background(), "c")
	if err != nil {
		t.Fatal(err)
	}
	n1 := report.Nodes["n1"]
	if n1.CPUUsage == nil || *n1.CPUUsage != 1200 || *n1.MemoryUsage != 2<<30 || n1.Pods != 2 {
		t.Fatalf("n1 = %+v", n1)
	}
	// A node running no pods still gets its usage.
	if idle := report.Nodes["idle"]; idle == nil || idle.CPUUsage == nil || *idle.CPUUsage != 15 || idle.Pods != 0 {
		t.Fatalf("idle = %+v", idle)
	}
	if _, ok := report.Nodes["broken"]; ok {
		t.Fatal("node metrics without a CPU figure should be skipped")
	}
	if report.Nodes["n2"].CPUUsage != nil {
		t.Fatal("n2 has no metrics and should have no usage")
	}
}

func TestLoadReportsRequestsWithoutMetricsServer(t *testing.T) {
	usage := stubUsage{err: errors.New("the server could not find the requested resource")}
	report, err := NewService(pods, usage).Load(context.Background(), "c")
	if err != nil {
		t.Fatal(err)
	}
	if report.UsageError == "" || report.Nodes["n1"].CPURequests != 750 {
		t.Fatalf("report = %+v", report)
	}
}

type podUsage struct {
	stubUsage
	pods *unstructured.UnstructuredList
}

func (s podUsage) ListPodMetrics(context.Context, string, string) (*unstructured.UnstructuredList, error) {
	return s.pods, nil
}

func podMetrics(ns, name string, containers ...[2]string) unstructured.Unstructured {
	cs := make([]interface{}, 0, len(containers))
	for _, c := range containers {
		cs = append(cs, map[string]interface{}{"name": "c", "usage": map[string]interface{}{"cpu": c[0], "memory": c[1]}})
	}
	return unstructured.Unstructured{Object: map[string]interface{}{
		"metadata":   map[string]interface{}{"name": name, "namespace": ns},
		"containers": cs,
	}}
}

func TestPodsListsOnlyTheNodesPodsWithUsage(t *testing.T) {
	usage := podUsage{pods: &unstructured.UnstructuredList{Items: []unstructured.Unstructured{
		podMetrics("ns", "a", [2]string{"100m", "64Mi"}, [2]string{"50m", "32Mi"}),
		podMetrics("ns", "c", [2]string{"1", "1Gi"}),
	}}}
	got, err := NewService(pods, usage).Pods(context.Background(), "c", "n1")
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, p := range got.Pods {
		names = append(names, p.Name)
	}
	if want := "a,b,done"; strings.Join(names, ",") != want {
		t.Fatalf("pods = %v, want %s", names, want)
	}
	a := got.Pods[0]
	if a.CPURequests != 250 || a.MemoryRequests != 256<<20 || a.CPUUsage == nil || *a.CPUUsage != 150 || *a.MemoryUsage != 96<<20 {
		t.Fatalf("a = %+v", a)
	}
	if got.Pods[1].CPUUsage != nil {
		t.Fatalf("b has usage without metrics: %+v", got.Pods[1])
	}
	if !got.Pods[2].Finished || got.Pods[0].Finished {
		t.Fatalf("finished flags wrong: %+v", got.Pods)
	}
}

func TestPodsWithoutPodMetricsSourceStillLists(t *testing.T) {
	got, err := NewService(pods, stubUsage{}).Pods(context.Background(), "c", "n2")
	if err != nil {
		t.Fatal(err)
	}
	if len(got.Pods) != 2 || got.Pods[0].CPUUsage != nil || got.UsageError != "" {
		t.Fatalf("got %+v", got)
	}
}

func TestPodStatusReadsLikeKubectl(t *testing.T) {
	now := metav1.Now()
	always := corev1.ContainerRestartPolicyAlways
	started := true
	cases := []struct {
		name string
		pod  corev1.Pod
		want string
	}{
		{"running", corev1.Pod{Status: corev1.PodStatus{Phase: corev1.PodRunning, ContainerStatuses: []corev1.ContainerStatus{
			{Ready: true, State: corev1.ContainerState{Running: &corev1.ContainerStateRunning{}}}}}}, "Running"},
		{"crashloop", corev1.Pod{Status: corev1.PodStatus{Phase: corev1.PodRunning, ContainerStatuses: []corev1.ContainerStatus{
			{State: corev1.ContainerState{Waiting: &corev1.ContainerStateWaiting{Reason: "CrashLoopBackOff"}}}}}}, "CrashLoopBackOff"},
		{"evicted", corev1.Pod{Status: corev1.PodStatus{Phase: corev1.PodFailed, Reason: "Evicted"}}, "Evicted"},
		{"init waiting", corev1.Pod{
			Spec: corev1.PodSpec{InitContainers: []corev1.Container{{Name: "i"}}},
			Status: corev1.PodStatus{Phase: corev1.PodPending, InitContainerStatuses: []corev1.ContainerStatus{
				{Name: "i", State: corev1.ContainerState{Waiting: &corev1.ContainerStateWaiting{Reason: "ImagePullBackOff"}}}}}}, "Init:ImagePullBackOff"},
		{"init progress", corev1.Pod{
			Spec: corev1.PodSpec{InitContainers: []corev1.Container{{Name: "i1"}, {Name: "i2"}}},
			Status: corev1.PodStatus{Phase: corev1.PodPending, InitContainerStatuses: []corev1.ContainerStatus{
				{Name: "i1", State: corev1.ContainerState{Terminated: &corev1.ContainerStateTerminated{ExitCode: 0}}},
				{Name: "i2", State: corev1.ContainerState{Running: &corev1.ContainerStateRunning{}}}}}}, "Init:1/2"},
		{"started native sidecar", corev1.Pod{
			Spec: corev1.PodSpec{InitContainers: []corev1.Container{{Name: "istio-proxy", RestartPolicy: &always}}},
			Status: corev1.PodStatus{Phase: corev1.PodRunning,
				InitContainerStatuses: []corev1.ContainerStatus{{Name: "istio-proxy", Started: &started, State: corev1.ContainerState{Running: &corev1.ContainerStateRunning{}}}},
				ContainerStatuses:     []corev1.ContainerStatus{{Ready: true, State: corev1.ContainerState{Running: &corev1.ContainerStateRunning{}}}}}}, "Running"},
		{"oomkilled", corev1.Pod{Status: corev1.PodStatus{Phase: corev1.PodRunning, ContainerStatuses: []corev1.ContainerStatus{
			{State: corev1.ContainerState{Terminated: &corev1.ContainerStateTerminated{Reason: "OOMKilled", ExitCode: 137}}}}}}, "OOMKilled"},
		{"terminating", corev1.Pod{ObjectMeta: metav1.ObjectMeta{DeletionTimestamp: &now}, Status: corev1.PodStatus{Phase: corev1.PodRunning}}, "Terminating"},
	}
	for _, tc := range cases {
		if got := podStatus(&tc.pod); got != tc.want {
			t.Errorf("%s: status = %q, want %q", tc.name, got, tc.want)
		}
	}
}

func TestNodePodCountsNativeSidecarsAsKubectlDoes(t *testing.T) {
	always := corev1.ContainerRestartPolicyAlways
	p := &corev1.Pod{
		Spec: corev1.PodSpec{
			InitContainers: []corev1.Container{{Name: "setup"}, {Name: "istio-proxy", RestartPolicy: &always}},
			Containers:     []corev1.Container{{Name: "app"}},
		},
		Status: corev1.PodStatus{
			Phase: corev1.PodRunning,
			InitContainerStatuses: []corev1.ContainerStatus{
				{Name: "setup", State: corev1.ContainerState{Terminated: &corev1.ContainerStateTerminated{}}},
				{Name: "istio-proxy", Ready: true, RestartCount: 2},
			},
			ContainerStatuses: []corev1.ContainerStatus{{Name: "app", Ready: true, RestartCount: 1}},
		},
	}
	np := nodePod(p)
	if np.Ready != 2 || np.Containers != 2 || np.Restarts != 3 {
		t.Fatalf("ready %d/%d restarts %d, want 2/2 and 3", np.Ready, np.Containers, np.Restarts)
	}
}
