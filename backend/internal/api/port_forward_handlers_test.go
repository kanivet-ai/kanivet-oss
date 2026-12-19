package api

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/k8s"
	v1 "k8s.io/api/core/v1"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/util/intstr"
	"k8s.io/client-go/kubernetes/fake"
)

func forwardAPI(h *Handler) *gin.Engine {
	r := gin.New()
	r.POST("/pods/:namespace/:pod", h.CreatePortForward)
	r.POST("/services/:namespace/:service", h.CreateServicePortForward)
	r.GET("/list", h.ListPortForwards)
	r.POST("/start", h.StartPortForward)
	r.POST("/stop", h.StopPortForwardByID)
	r.DELETE("/forward/*id", h.StopPortForward)
	return r
}

func forwardRequest(t *testing.T, r *gin.Engine, method, path, body string, status int) forwardInfo {
	t.Helper()
	w := httptest.NewRecorder()
	r.ServeHTTP(w, httptest.NewRequest(method, path, strings.NewReader(body)))
	if w.Code != status {
		t.Fatalf("%s %s: got %d, want %d: %s", method, path, w.Code, status, w.Body)
	}
	var item forwardInfo
	if err := json.Unmarshal(w.Body.Bytes(), &item); err != nil {
		t.Fatal(err)
	}
	return item
}

func listedForwards(t *testing.T, r *gin.Engine, cluster string) []forwardInfo {
	t.Helper()
	w := httptest.NewRecorder()
	r.ServeHTTP(w, httptest.NewRequest("GET", "/list?cluster="+cluster, nil))
	var list struct{ PortForwards []forwardInfo }
	if err := json.Unmarshal(w.Body.Bytes(), &list); err != nil || list.PortForwards == nil {
		t.Fatalf("invalid list: %s", w.Body)
	}
	return list.PortForwards
}

func testTunnel(local int) *k8s.LocalTunnel {
	done := make(chan struct{})
	return &k8s.LocalTunnel{Port: local, Stop: func() { close(done) }, Done: done}
}

func TestUserForwardServiceRollout(t *testing.T) {
	svc := &v1.Service{ObjectMeta: metav1.ObjectMeta{Namespace: "web", Name: "app"}, Spec: v1.ServiceSpec{
		Selector: map[string]string{"app": "shop"}, Ports: []v1.ServicePort{{Port: 80, TargetPort: intstr.FromString("http")}},
	}}
	pod := func(name string, port int32, ready v1.ConditionStatus) *v1.Pod {
		return &v1.Pod{ObjectMeta: metav1.ObjectMeta{Name: name, Namespace: "web", Labels: svc.Spec.Selector},
			Spec:   v1.PodSpec{Containers: []v1.Container{{Ports: []v1.ContainerPort{{Name: "http", ContainerPort: port}}}}},
			Status: v1.PodStatus{Phase: v1.PodRunning, Conditions: []v1.PodCondition{{Type: v1.PodReady, Status: ready}}}}
	}
	client := fake.NewSimpleClientset(svc, pod("a", 81, v1.ConditionFalse), pod("b", 8080, v1.ConditionTrue))
	h := &Handler{k8s: &k8s.MockClient{TypedClient: client}}
	var listener *k8s.LocalTunnel
	h.forwards.open = func(_ context.Context, _ k8s.Interface, _, _, _ string, local, _ int) (*k8s.LocalTunnel, error) {
		if local == 9999 {
			return nil, fmt.Errorf("address in use")
		}
		if local == 0 {
			local = 33001
		}
		listener = testTunnel(local)
		return listener, nil
	}
	r := forwardAPI(h)
	post := func(path, body string, status int) forwardInfo {
		return forwardRequest(t, r, "POST", path+"?cluster=one", body, status)
	}
	a := post("/services/web/app", `{"port":80}`, 200)
	if a.ID == "" || !a.Active || a.PodName != "b" || a.RemotePort != 8080 || a.Port != 80 || a.Kind != "Service" {
		t.Fatal(a)
	}
	if dup := post("/services/web/app", `{"port":80}`, 200); dup != a {
		t.Fatal(dup)
	}
	body := `{"id":"` + a.ID + `"}`
	post("/start", `{"id":"`+a.ID+`","localPort":9999}`, 502)
	select {
	case <-listener.Done:
		t.Fatal("failed edit closed existing listener")
	default:
	}
	listener.Stop()
	deadline := time.Now().Add(time.Second)
	for listedForwards(t, r, "one")[0].Active {
		if time.Now().After(deadline) {
			t.Fatal("unexpected exit never observed")
		}
		time.Sleep(time.Millisecond)
	}
	pods := client.CoreV1().Pods("web")
	if err := pods.Delete(context.Background(), "b", metav1.DeleteOptions{}); err != nil {
		t.Fatal(err)
	}
	post("/start", body, 502)
	if _, err := pods.Create(context.Background(), pod("c", 8081, v1.ConditionTrue), metav1.CreateOptions{}); err != nil {
		t.Fatal(err)
	}
	b := post("/start", body, 200)
	if b.ID != a.ID || b.LocalPort != a.LocalPort || b.PodName != "c" || b.RemotePort != 8081 || !b.Active {
		t.Fatal(b)
	}
	post("/stop", body, 200)
	if got := listedForwards(t, r, "one"); len(got) != 1 || got[0].Active {
		t.Fatal(got)
	}
	post("/stop", `{"id":"`+a.ID+`","remove":true}`, 200)
	if got := listedForwards(t, r, ""); len(got) != 0 {
		t.Fatal(got)
	}
}

func TestUserForwardIsolationAndRestart(t *testing.T) {
	h := &Handler{}
	h.forwards.open = func(_ context.Context, _ k8s.Interface, _, _, _ string, local, _ int) (*k8s.LocalTunnel, error) {
		if local == 0 {
			local = 31000
		}
		return testTunnel(local), nil
	}
	r := forwardAPI(h)
	for _, bad := range []string{`{"remotePort":0}`, `{"remotePort":65536}`, `{"remotePort":80,"localPort":-1}`} {
		forwardRequest(t, r, "POST", "/pods/_/worker?cluster=test", bad, 400)
	}
	forwardRequest(t, r, "POST", "/start", `{"id":"private#1"}`, 404)
	for _, cluster := range []string{"one", "two"} {
		a := forwardRequest(t, r, "POST", "/pods/_/worker?cluster="+cluster, `{"remotePort":80}`, 200)
		if a.Namespace != "default" || a.Kind != "Pod" || a.PodName != "worker" {
			t.Fatal(a)
		}
		forwardRequest(t, r, "POST", "/start?cluster=wrong", `{"id":"`+a.ID+`"}`, 404)
		forwardRequest(t, r, "POST", "/start", `{"id":"`+a.ID+`","localPort":32001}`, 200)
		if got := listedForwards(t, r, cluster); len(got) != 1 || !got[0].Active || got[0].LocalPort != 32001 {
			t.Fatal(got)
		}
	}
	all := listedForwards(t, r, "")
	if len(all) != 2 {
		t.Fatal(all)
	}
	for _, a := range all {
		forwardRequest(t, r, "DELETE", "/forward/"+a.ID, "", 200)
	}
	if got := listedForwards(t, r, ""); len(got) != 0 {
		t.Fatal(got)
	}
}
