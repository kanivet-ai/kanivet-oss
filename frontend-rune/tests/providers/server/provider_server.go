// Integration-only responses. There is no provider SDK or kubeconfig write.
package main

import (
	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/cloud"
	"sync"
)

func fixtures(v *gin.RouterGroup) {
	var mu sync.Mutex
	names := []string{}
	const portal = "https://example.invalid/start"
	var saved, valid, started bool
	var checks int
	var label string
	login := func(state cloud.SSOLoginState) cloud.SSOLoginSession {
		return cloud.SSOLoginSession{ID: "test-job", StartURL: portal, Region: "us-east-1", State: state, UserCode: "TEST-CODE", VerificationURL: "https://example.invalid/"}
	}
	v.POST("/cloud/aws/sso/login", func(c *gin.Context) {
		var req struct{ StartURL, Region string }
		if c.ShouldBindJSON(&req) != nil || req.StartURL != portal || req.Region != "us-east-1" {
			c.JSON(400, gin.H{"error": "portal scope"})
			return
		}
		c.JSON(202, login(cloud.SSOLoginPending))
	})
	v.GET("/cloud/aws/sso/login/test-job", func(c *gin.Context) { c.JSON(200, login(cloud.SSOLoginAuthorized)) })
	v.DELETE("/cloud/aws/sso/login/test-job", func(c *gin.Context) { c.JSON(200, gin.H{"success": true}) })
	change := func(c *gin.Context) {
		var req struct{ StartURL, Label string }
		if c.ShouldBindJSON(&req) != nil || req.StartURL != portal {
			c.JSON(400, gin.H{"error": "portal URL"})
			return
		}
		mu.Lock()
		defer mu.Unlock()
		switch c.FullPath() {
		case "/api/v1/cloud/aws/sso/session":
			saved = true
			valid = true
		case "/api/v1/cloud/aws/sso/session/label":
			label = req.Label
		case "/api/v1/cloud/aws/sso/signout":
			valid = false
		case "/api/v1/cloud/aws/sso/refresh":
			valid = true
		}
		c.JSON(200, gin.H{"success": true})
	}
	v.POST("/cloud/aws/sso/session", change)
	v.PUT("/cloud/aws/sso/session/label", change)
	v.POST("/cloud/aws/sso/signout", change)
	v.POST("/cloud/aws/sso/refresh", change)
	v.DELETE("/cloud/aws/sso/session", func(c *gin.Context) {
		if c.Query("startUrl") != portal {
			c.JSON(400, gin.H{"error": "remove URL"})
			return
		}
		mu.Lock()
		defer mu.Unlock()
		saved = false
		c.JSON(200, gin.H{"success": true})
	})
	v.GET("/cloud/aws/sso/accounts", func(c *gin.Context) {
		if c.Query("startUrl") != portal {
			c.JSON(400, gin.H{"error": "accounts URL"})
			return
		}
		c.JSON(200, gin.H{"accounts": []cloud.SSOAccount{{AccountID: "123", AccountName: "test"}}})
	})
	v.POST("/cloud/import/batch", func(c *gin.Context) {
		var req cloud.BatchImportRequest
		if c.ShouldBindJSON(&req) != nil || len(req.Clusters) != 2 {
			c.JSON(400, gin.H{"error": "batch size"})
			return
		}
		for i, r := range req.Clusters {
			if r.SSOStartURL != portal || r.AccountID != "123" || r.SSORoleName != []string{"operator", "viewer"}[i] || r.ClusterID != []string{"north", "south"}[i] {
				c.JSON(400, gin.H{"error": "incorrect account or role"})
				return
			}
		}
		mu.Lock()
		defer mu.Unlock()
		started = true
		c.JSON(202, gin.H{"jobId": "batch-job"})
	})
	v.GET("/cloud/import/batch/status", func(c *gin.Context) {
		mu.Lock()
		defer mu.Unlock()
		if !started || c.Query("jobId") != "batch-job" {
			c.JSON(400, gin.H{"error": "batch ID"})
			return
		}
		checks++
		job := cloud.BatchImportJob{ID: "batch-job", Total: 2, InProgress: checks == 1}
		if !job.InProgress {
			names = append(names, "north", "south")
			job.Completed = 2
			job.Successful = 2
			started = false
		}
		c.JSON(200, job)
	})
	v.GET("/clusters", func(c *gin.Context) {
		mu.Lock()
		defer mu.Unlock()
		rows := []gin.H{}
		for _, n := range names {
			rows = append(rows, gin.H{"name": n})
		}
		c.JSON(200, gin.H{"clusters": rows})
	})
	v.GET("/cloud/auth", func(c *gin.Context) {
		mu.Lock()
		defer mu.Unlock()
		sessions := []cloud.SSOSessionStatus{}
		if saved {
			sessions = append(sessions, cloud.SSOSessionStatus{StartURL: portal, Region: "us-east-1", Managed: true, IsValid: valid, Label: label})
		}
		on := gin.H{"signedIn": true, "state": "active"}
		c.JSON(200, gin.H{"aws": gin.H{"sessions": sessions}, "azure": on, "gcp": on})
	})
	v.GET("/cloud/imported", func(c *gin.Context) { mu.Lock(); defer mu.Unlock(); c.JSON(200, gin.H{"clusters": names}) })
	v.GET("/cloud/aws/profiles", func(c *gin.Context) {
		c.JSON(200, gin.H{"profiles": []gin.H{{"name": "test-eks", "source": "config"}}})
	})
	v.GET("/cloud/gcp/projects", func(c *gin.Context) { c.JSON(200, gin.H{"projects": []gin.H{{"name": "GKE", "id": "test-gke"}}}) })
	v.GET("/cloud/azure/subscriptions", func(c *gin.Context) { c.JSON(200, gin.H{"subscriptions": []gin.H{{"name": "AKS", "id": "test-aks"}}}) })
	v.POST("/cloud/import", func(c *gin.Context) {
		var req cloud.ImportRequest
		if c.ShouldBindJSON(&req) != nil || req.ClusterID != "sample-"+string(req.Provider) || req.Name != req.ClusterID || req.Region != "region-1" ||
			(req.Provider == cloud.ProviderAWS && req.Profile != "test-eks") || (req.Provider == cloud.ProviderGCP && req.ProjectID != "test-gke") || (req.Provider == cloud.ProviderAzure && (req.AccountID != "test-aks" || req.ResourceGroup != "test-rg")) {
			c.JSON(400, gin.H{"error": "incorrect import request"})
			return
		}
		mu.Lock()
		names = append(names, req.Name)
		mu.Unlock()
		c.JSON(200, gin.H{"success": true})
	})
}
