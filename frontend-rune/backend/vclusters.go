package main

import (
	"bytes"
	"encoding/json"
	"io"
	"net/http"
	"strings"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/k8s"
	"k8s.io/apimachinery/pkg/util/validation"
)

type vclusterAPI interface {
	ListVClusters(*gin.Context)
	ConnectVCluster(*gin.Context)
	DisconnectVCluster(*gin.Context)
	GetVClusterHostPod(*gin.Context)
}

func validVClusterTarget(host, namespace, name string) bool {
	return host != "" && !k8s.IsVClusterID(host) && len(validation.IsDNS1123Label(namespace)) == 0 && len(validation.IsDNS1123Subdomain(name)) == 0
}

// Use Kanivet's own connection supervisor, scoped kubeconfig cache, and
// credential handling. The UI only sends host, namespace and workload name.
// DisconnectVCluster also clears Kubernetes clients, so do not pass it a
// physical context name even if a stale caller requests one.
func vclusterRoutes(v *gin.RouterGroup, h vclusterAPI) {
	v.GET("/cluster/vclusters", func(c *gin.Context) {
		if k8s.IsVClusterID(c.Query("cluster")) {
			c.JSON(400, gin.H{"error": "Choose a host cluster."})
			return
		}
		h.ListVClusters(c)
	})
	v.POST("/cluster/vclusters/connect", func(c *gin.Context) {
		var target struct{ Host, Namespace, Name string }
		body, err := io.ReadAll(http.MaxBytesReader(c.Writer, c.Request.Body, 8192))
		if err != nil || json.Unmarshal(body, &target) != nil || !validVClusterTarget(target.Host, target.Namespace, target.Name) {
			c.JSON(400, gin.H{"error": "Invalid virtual cluster reference."})
			return
		}
		c.Request.Body = io.NopCloser(bytes.NewReader(body))
		h.ConnectVCluster(c)
	})
	v.GET("/cluster/vclusters/host-pod", h.GetVClusterHostPod)
	v.DELETE("/cluster/vclusters/*id", func(c *gin.Context) {
		host, ns, name, ok := k8s.ParseVClusterID(strings.TrimPrefix(c.Param("id"), "/"))
		if !ok || !validVClusterTarget(host, ns, name) {
			c.JSON(400, gin.H{"error": "Only virtual cluster sessions can be disconnected."})
			return
		}
		h.DisconnectVCluster(c)
	})
}
