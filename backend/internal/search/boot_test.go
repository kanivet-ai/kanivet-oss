package search

import (
	"testing"
	"testing/synctest"
)

func TestOpeningTabWaitsForBootIndex(t *testing.T) {
	s := newDBBackedService(t)
	synctest.Test(t, func(t *testing.T) {
		s.bootLoaded = make(chan struct{})
		done := make(chan struct{})
		go func() { s.ensureClusterLoaded("sandbox"); close(done) }()
		synctest.Wait()
		select {
		case <-done:
			t.Fatal("tab reloaded its own copy before the persisted load finished")
		default:
		}
		s.loadedClusters["sandbox"] = true
		close(s.bootLoaded)
		<-done
	})
}
