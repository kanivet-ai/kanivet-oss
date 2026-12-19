package topology

import (
	"context"
	"errors"
	apierrors "k8s.io/apimachinery/pkg/api/errors"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"sync/atomic"
	"testing"
	"time"
)

func TestClusterOverview(t *testing.T) {
	ov, err := newTestService(fixture()).ClusterOverview(context.Background(), "c")
	if err != nil {
		t.Fatal(err)
	}
	if len(ov.Namespaces) != 2 || ov.Namespaces[0].Namespace != "ns" || ov.Namespaces[1].Namespace != "other" {
		t.Fatalf("namespaces = %+v", ov.Namespaces)
	}
	s := ov.Namespaces[0]
	if s.Pods.Healthy+s.Pods.Warning+s.Pods.Error+s.Pods.Unknown == 0 {
		t.Errorf("no pods counted: %+v", s)
	}
	if s.Workloads.Healthy+s.Workloads.Warning+s.Workloads.Error+s.Workloads.Unknown != 1 {
		t.Errorf("want only the top-level Deployment counted, got %+v", s.Workloads)
	}
	if s.Health == "" {
		t.Error("missing rollup health")
	}
}

func TestClusterOverviewAllFail(t *testing.T) {
	errs := map[string]error{}
	for _, k := range overviewKinds {
		errs[k] = errors.New("boom")
	}
	if _, err := newTestService(&fakeSource{errs: errs}).ClusterOverview(context.Background(), "c"); err == nil {
		t.Error("expected an error")
	}
}

func TestHealthCountsWorst(t *testing.T) {
	if (HealthCounts{Healthy: 2, Warning: 1}).Worst() != HealthWarning {
		t.Error("warning should win over healthy")
	}
	if (HealthCounts{}).Worst() != HealthUnknown {
		t.Error("empty is unknown")
	}
}

type gatedSource struct {
	*fakeSource
	pods    atomic.Int32
	hold    chan struct{}
	started chan struct{}
}

func (s *gatedSource) List(ctx context.Context, k KindSpec, ns string) ([]*unstructured.Unstructured, error) {
	switch k.Kind {
	case "Pod":
		s.pods.Add(1)
	case "Deployment":
		close(s.started)
		select {
		case <-s.hold:
		case <-ctx.Done():
			return nil, ctx.Err()
		}
	case "StatefulSet":
		return nil, apierrors.NewForbidden(schema.GroupResource{Resource: k.Resource}, "", errors.New("denied"))
	}
	return s.fakeSource.List(ctx, k, ns)
}

func TestEarlyPodLayerAndDeniedKind(t *testing.T) {
	src := &gatedSource{fakeSource: fixture(), hold: make(chan struct{}), started: make(chan struct{})}
	svc := newTestService(src)
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	finished := make(chan *Overview, 1)
	go func() { ov, _ := svc.ClusterOverview(ctx, "sbx"); finished <- ov }()
	select {
	case <-src.started:
	case <-ctx.Done():
		t.Fatal("workload collection did not start")
	}
	pods, err := svc.PodOverview(ctx, "sbx")
	close(src.hold)
	if err != nil || len(pods.Namespaces) == 0 {
		t.Fatal(pods, err)
	}
	full := <-finished
	if full == nil || len(full.Warnings) == 0 || src.pods.Load() != 1 {
		t.Fatal(full, src.pods.Load())
	}
}
