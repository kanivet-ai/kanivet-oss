package health

import (
	"context"
	"k8s.io/client-go/kubernetes"
	"k8s.io/client-go/kubernetes/fake"
	"testing"
)

type blockingProvider struct{ started, release chan struct{} }

func (p *blockingProvider) GetClientForCluster(string) (kubernetes.Interface, error) {
	select {
	case <-p.started:
	default:
		close(p.started)
		<-p.release
	}
	return fake.NewSimpleClientset(), nil
}
func TestForgetDuringLoad(t *testing.T) {
	p := &blockingProvider{make(chan struct{}), make(chan struct{})}
	l := NewLoader(p, nil, nil)
	ctx := context.Background()
	done := make(chan *Snapshot)
	go func() { a, _ := l.kinds(ctx, "test"); done <- a }()
	<-p.started
	l.Forget("test")
	b, _ := l.kinds(ctx, "test")
	close(p.release)
	a := <-done
	c, _ := l.kinds(ctx, "test")
	if c == a && c != b {
		t.Fatal("pre-Forget result replaced refreshed snapshot")
	}
}
