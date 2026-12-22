package main

import (
	"github.com/gin-gonic/gin"
	"net/http/httptest"
	"strings"
	"testing"
)

type syntheticVClusters struct{ disconnected string }

func (s *syntheticVClusters) ListVClusters(c *gin.Context)      { c.JSON(200, gin.H{"vclusters": []any{}}) }
func (s *syntheticVClusters) GetVClusterHostPod(c *gin.Context) { c.JSON(200, gin.H{"name": "demo"}) }
func (s *syntheticVClusters) ConnectVCluster(c *gin.Context) {
	var req struct{ Host, Namespace, Name string }
	if c.ShouldBindJSON(&req) != nil || req.Host != "arn:fake/host" || req.Namespace != "team" || req.Name != "west" {
		c.Status(422)
		return
	}
	c.JSON(200, gin.H{"id": "vcluster:arn:fake/host:team:west"})
}
func (s *syntheticVClusters) DisconnectVCluster(c *gin.Context) {
	s.disconnected = strings.TrimPrefix(c.Param("id"), "/")
	c.Status(200)
}

func TestVClusterHostScope(t *testing.T) {
	r := gin.New()
	fake := &syntheticVClusters{}
	vclusterRoutes(r.Group("/api/v1"), fake)
	for _, q := range []struct {
		method, path, body string
		code               int
	}{
		{"GET", "?cluster=host", "", 200},
		{"GET", "?cluster=vcluster:host:team:west", "", 400},
		{"POST", "/connect", `{"host":"arn:fake/host","namespace":"team","name":"west"}`, 200},
		{"POST", "/connect", `{"host":"vcluster:host:team:west","namespace":"team","name":"other"}`, 400},
		{"POST", "/connect", `{"host":"host","namespace":"team","name":"../invalid"}`, 400},
		{"DELETE", "/arn%3Afake%2Fhost", "", 400},
		{"DELETE", "/vcluster%3Aarn%3Afake%2Fhost%3Ateam%3Awest", "", 200},
	} {
		req := httptest.NewRequest(q.method, "/api/v1/cluster/vclusters"+q.path, strings.NewReader(q.body))
		resp := httptest.NewRecorder()
		r.ServeHTTP(resp, req)
		if resp.Code != q.code {
			t.Fatalf("%s %s expected %d, got %d", q.method, q.path, q.code, resp.Code)
		}
	}
	if fake.disconnected != "vcluster:arn:fake/host:team:west" {
		t.Fatal("lost virtual cluster identity")
	}
}
