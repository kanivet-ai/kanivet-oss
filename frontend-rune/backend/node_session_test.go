package main

import (
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/gin-gonic/gin"
)

// Invalid requests must stop before any discovery, handler or websocket call.
func TestNodeSessionRejectsIncompleteReview(t *testing.T) {
	for _, raw := range []string{"cluster=demo&node=x&uid=abc", "reviewed=true&node=x&uid=abc", "reviewed=true&cluster=demo&node=x", "reviewed=true&cluster=demo&pod=x&node=x&uid=abc", "reviewed=true&cluster=demo&node=x&uid=abc&namespace=any", "reviewed=true&cluster=demo&uid=abc"} {
		w := httptest.NewRecorder()
		c, _ := gin.CreateTestContext(w)
		c.Request = httptest.NewRequest(http.MethodGet, "/?"+raw, nil)
		verifyTarget(nil, "Node")(c)
		if w.Code != http.StatusBadRequest || !c.IsAborted() {
			t.Fatal("did not reject incomplete review")
		}
	}
}
