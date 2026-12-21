package main

import (
	"context"
	"fmt"
	"slices"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/k8s"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/runtime/schema"
	"k8s.io/apimachinery/pkg/util/validation"
	"k8s.io/client-go/metadata"
)

// Use the metadata API for arbitrary discovered kinds, including Secrets.
// Never return annotations, managed fields, or object contents in this list.
func catalog(client *k8s.Client) gin.HandlerFunc {
	return func(c *gin.Context) {
		cluster, ns := c.Query("cluster"), c.Query("namespace")
		gv := schema.GroupVersion{Group: c.Query("group"), Version: c.Query("version")}
		name := c.Query("resource")
		if cluster == "" || (gv.Group != "" && len(validation.IsDNS1123Subdomain(gv.Group)) != 0) || len(validation.IsDNS1035Label(gv.Version)) != 0 || len(validation.IsDNS1123Label(name)) != 0 || (ns != "" && len(validation.IsDNS1123Label(ns)) != 0) {
			c.JSON(400, gin.H{"error": "Check the context, API resource and namespace."})
			return
		}
		discovery, err := client.GetDiscoveryClient(cluster)
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		resources, err := discovery.ServerResourcesForGroupVersion(gv.String())
		if err != nil {
			c.JSON(502, gin.H{"error": err.Error()})
			return
		}
		for _, r := range resources.APIResources {
			if r.Name != name || !slices.Contains(r.Verbs, "list") || (!r.Namespaced && ns != "") {
				continue
			}
			md, err := client.GetMetadataClient(cluster)
			if err != nil {
				c.JSON(502, gin.H{"error": err.Error()})
				return
			}
			scoped := md.Resource(gv.WithResource(name))
			var ri metadata.ResourceInterface = scoped
			if r.Namespaced {
				ri = scoped.Namespace(ns)
			}
			ctx, cancel := context.WithTimeout(c.Request.Context(), 20*time.Second)
			defer cancel()
			result, err := ri.List(ctx, metav1.ListOptions{Limit: 250, Continue: c.Query("continue")})
			if err != nil {
				c.JSON(502, gin.H{"error": err.Error()})
				return
			}
			rows := make([]gin.H, 0, len(result.Items))
			for _, m := range result.Items {
				rows = append(rows, gin.H{"name": m.Name, "namespace": m.Namespace, "uid": m.UID, "resourceVersion": m.ResourceVersion, "created": m.CreationTimestamp, "labels": m.Labels, "owners": m.OwnerReferences})
			}
			c.JSON(200, gin.H{"items": rows, "continue": result.Continue})
			return
		}
		c.JSON(400, gin.H{"error": fmt.Sprintf("Cannot list %s in %s with this scope.", name, gv.String())})
	}
}
