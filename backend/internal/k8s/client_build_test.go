package k8s

import (
	"sync"
	"sync/atomic"
	"testing"
)

func TestClientBuildSharingAndInvalidation(t *testing.T) {
	c := &Client{}
	cache := map[string]int{}
	var calls atomic.Int32
	started, release := make(chan struct{}), make(chan struct{})
	done := make(chan int, 1)
	go func() {
		v, _ := getOrCreate(cache, "sandbox", func() (int, error) { close(started); <-release; return 1, nil }, c)
		done <- v
	}()
	<-started
	c.RefreshClusterCache("sandbox")
	var wg sync.WaitGroup
	for range 20 {
		wg.Add(1)
		go func() {
			defer wg.Done()
			v, err := getOrCreate(cache, "sandbox", func() (int, error) { calls.Add(1); return 2, nil }, c)
			if v != 2 || err != nil {
				t.Errorf("got %d, %v", v, err)
			}
		}()
	}
	wg.Wait()
	close(release)
	if <-done != 1 || cache["sandbox"] != 2 || calls.Load() != 1 {
		t.Fatal("stale or redundant build")
	}
}
