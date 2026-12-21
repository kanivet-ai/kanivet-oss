package main

import (
	"context"
	"fmt"
	"net/http"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/k8s"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
)

// The dry run resolves missing versions on compact list rows. The caller must
// send those exact versions back to confirm. Preflight the entire selection
// again before the first write, then report each result independently.
func bulkResources(client *k8s.Client) gin.HandlerFunc {
	return func(c *gin.Context) {
		var q struct {
			Cluster, Op string
			Targets     []reference
			DryRun      bool
		}
		c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 8<<20)
		if c.ShouldBindJSON(&q) != nil || q.Cluster == "" || len(q.Targets) == 0 {
			c.JSON(400, gin.H{"error": "Choose a cluster and at least one resource."})
			return
		}
		switch q.Op {
		case "delete", "restart", "forceRefresh", "clearFinalizers":
		default:
			c.JSON(400, gin.H{"error": "Unsupported bulk action."})
			return
		}
		seen := map[string]bool{}
		for _, t := range q.Targets {
			if t.UID == "" || seen[t.UID] || (!q.DryRun && t.ResourceVersion == "") ||
				t.Kind != q.Targets[0].Kind || t.APIVersion != q.Targets[0].APIVersion {
				c.JSON(400, gin.H{"error": "Refresh the list and reselect the resources."})
				return
			}
			seen[t.UID] = true
		}
		ctx, cancel := context.WithTimeout(c.Request.Context(), 25*time.Second)
		defer cancel()
		errors := make([]string, len(q.Targets))
		run := func(i int, dry bool) error {
			if err := ctx.Err(); err != nil {
				return err
			}
			t := &q.Targets[i]
			if t.ResourceVersion == "" {
				ri, _, err := resolve(client, q.Cluster, *t)
				if err != nil {
					return err
				}
				obj, err := ri.Get(ctx, t.Name, metav1.GetOptions{})
				if err != nil {
					return err
				}
				if string(obj.GetUID()) != t.UID {
					return fmt.Errorf("resource replaced, reselect it")
				}
				t.ResourceVersion = obj.GetResourceVersion()
			}
			_, err := (actionRequest{Op: q.Op, Cluster: q.Cluster, Target: *t, DryRun: dry}).execute(ctx, client)
			return err
		}
		pass := func(dry bool) int {
			var workers sync.WaitGroup
			jobs := make(chan int)
			for i := 0; i < min(len(q.Targets), 4); i++ {
				workers.Add(1)
				go func() {
					defer workers.Done()
					for i := range jobs {
						if err := run(i, dry); err != nil {
							errors[i] = err.Error()
						}
					}
				}()
			}
			for i := range q.Targets {
				jobs <- i
			}
			close(jobs)
			workers.Wait()
			failed := 0
			for _, e := range errors {
				if e != "" {
					failed++
				}
			}
			return failed
		}
		failed := pass(true)
		commit := !q.DryRun && failed == 0
		if commit {
			failed = pass(false)
		}
		results := make([]gin.H, len(q.Targets))
		for i, t := range q.Targets {
			results[i] = gin.H{"name": t.Name, "namespace": t.Namespace, "uid": t.UID, "version": t.ResourceVersion, "error": errors[i], "applied": commit && errors[i] == ""}
		}
		c.JSON(200, gin.H{"results": results, "committed": commit, "failed": failed})
	}
}
