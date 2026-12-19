package api

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/google/uuid"
	"github.com/kanivet/backend/internal/k8s"
	v1 "k8s.io/api/core/v1"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/labels"
)

// Only explicit user requests enter this registry. Metrics, probes and
// vCluster connections have a separate owner and cannot be addressed here.
type userForwards struct {
	mu      sync.Mutex
	entries map[string]*userForward
	open    func(context.Context, k8s.Interface, string, string, string, int, int) (*k8s.LocalTunnel, error)
}

type forwardTarget struct {
	Cluster   string `json:"cluster"`
	Namespace string `json:"namespace"`
	Kind      string `json:"kind"`
	Name      string `json:"name"`
	Port      int    `json:"port"`
}

type forwardInfo struct {
	forwardTarget
	ID         string    `json:"id"`
	PodName    string    `json:"podName"`
	LocalPort  int       `json:"localPort"`
	RemotePort int       `json:"remotePort"`
	Active     bool      `json:"active"`
	Busy       bool      `json:"busy"`
	CreatedAt  time.Time `json:"createdAt"`
}

type userForward struct {
	forwardInfo
	tunnel *k8s.LocalTunnel
}

func (h *Handler) forwardsChanged() {
	h.BroadcastJSON(gin.H{"type": "port_forwards_changed"})
}

func (h *Handler) ListPortForwards(c *gin.Context) {
	cluster := c.Query("cluster")
	items := []forwardInfo{}
	h.forwards.mu.Lock()
	for _, entry := range h.forwards.entries {
		if cluster == "" || entry.Cluster == cluster {
			items = append(items, entry.forwardInfo)
		}
	}
	h.forwards.mu.Unlock()
	sort.Slice(items, func(i, j int) bool { return items[i].CreatedAt.After(items[j].CreatedAt) })
	c.Header("Cache-Control", "no-store")
	h.respond(c, http.StatusOK, gin.H{"portForwards": items}, nil)
}

func (h *Handler) CreatePortForward(c *gin.Context) { h.createForward(c, "Pod", c.Param("pod")) }

func (h *Handler) CreateServicePortForward(c *gin.Context) {
	h.createForward(c, "Service", c.Param("service"))
}

func (h *Handler) createForward(c *gin.Context, kind, name string) {
	cluster, ok := h.requireCluster(c)
	if !ok {
		return
	}
	namespace := c.Param("namespace")
	if namespace == "_" {
		namespace = "default"
	}
	var req struct {
		RemotePort int `json:"remotePort"`
		Port       int `json:"port"`
		LocalPort  int `json:"localPort"`
	}
	if err := c.ShouldBindJSON(&req); err != nil {
		h.respond(c, http.StatusBadRequest, nil, err)
		return
	}
	port := req.RemotePort
	if kind == "Service" {
		port = req.Port
	}
	if port < 1 || port > 65535 || req.LocalPort < 0 || req.LocalPort > 65535 {
		h.respond(c, http.StatusBadRequest, nil, errors.New("invalid port number"))
		return
	}
	target := forwardTarget{cluster, namespace, kind, name, port}
	h.startForward(c, "", target, &req.LocalPort)
}

func (h *Handler) StartPortForward(c *gin.Context) {
	var req struct {
		ID        string `json:"id" binding:"required"`
		LocalPort *int   `json:"localPort"`
	}
	if err := c.ShouldBindJSON(&req); err != nil || (req.LocalPort != nil && (*req.LocalPort < 0 || *req.LocalPort > 65535)) {
		h.respond(c, http.StatusBadRequest, nil, errors.New("invalid forward ID or local port"))
		return
	}
	h.startForward(c, req.ID, forwardTarget{}, req.LocalPort)
}

// Reserve one logical target under the lock. Never block unrelated forwards
// while resolving a Service, opening a connection or closing a listener.
func (h *Handler) startForward(c *gin.Context, id string, target forwardTarget, local *int) {
	f := &h.forwards
	f.mu.Lock()
	entry := f.entries[id]
	if id == "" {
		for _, e := range f.entries {
			if e.forwardTarget == target {
				entry = e
				break
			}
		}
	} else if entry == nil || (c.Query("cluster") != "" && c.Query("cluster") != entry.Cluster) {
		f.mu.Unlock()
		h.respond(c, http.StatusNotFound, nil, errors.New("forward no longer exists"))
		return
	}
	fresh := entry == nil
	if fresh {
		if f.entries == nil {
			f.entries = make(map[string]*userForward)
		}
		entry = &userForward{forwardInfo: forwardInfo{forwardTarget: target, ID: uuid.NewString(), CreatedAt: time.Now()}}
		f.entries[entry.ID] = entry
	}
	if entry.Busy {
		f.mu.Unlock()
		h.respond(c, http.StatusConflict, nil, errors.New("forward is changing state"))
		return
	}
	if entry.Active && id == "" {
		snapshot := entry.forwardInfo
		f.mu.Unlock()
		if *local != 0 && *local != snapshot.LocalPort {
			h.respond(c, http.StatusConflict, nil, fmt.Errorf("already forwarding on port %d", snapshot.LocalPort))
			return
		}
		h.respond(c, http.StatusOK, snapshot, nil)
		return
	}
	entry.Busy = true
	snapshot := entry.forwardInfo
	if local != nil && (id != "" || *local != 0) {
		snapshot.LocalPort = *local
	}
	prior := entry.tunnel
	f.mu.Unlock()
	h.forwardsChanged()
	ctx, cancel := context.WithTimeout(c.Request.Context(), 20*time.Second)
	defer cancel()
	pod, remote, err := h.resolveForward(ctx, snapshot.forwardTarget)
	var tunnel *k8s.LocalTunnel
	if err == nil {
		// Keep the working tunnel if binding a different local port fails.
		reusePort := prior != nil && prior.Port == snapshot.LocalPort
		if reusePort {
			prior.Stop()
			<-prior.Done
		}
		open := f.open
		if open == nil {
			open = k8s.OpenLocalTunnel
		}
		tunnel, err = open(ctx, h.k8s, snapshot.Cluster, snapshot.Namespace, pod, snapshot.LocalPort, remote)
		if err == nil && prior != nil && !reusePort {
			prior.Stop()
			<-prior.Done
		}
	}
	f.mu.Lock()
	entry.Busy = false
	if err != nil {
		if fresh {
			delete(f.entries, entry.ID)
		}
		f.mu.Unlock()
		h.forwardsChanged()
		h.respond(c, http.StatusBadGateway, nil, fmt.Errorf("could not forward %s/%s: %w", snapshot.Kind, snapshot.Name, err))
		return
	}
	entry.tunnel = tunnel
	entry.Active = true
	entry.PodName, entry.RemotePort, entry.LocalPort = pod, remote, tunnel.Port
	result := entry.forwardInfo
	f.mu.Unlock()
	go func() {
		<-tunnel.Done
		f.mu.Lock()
		// A late exit from the previous listener must not mark its replacement stopped.
		if entry.tunnel != tunnel {
			f.mu.Unlock()
			return
		}
		entry.Active = false
		entry.tunnel = nil
		f.mu.Unlock()
		h.forwardsChanged()
	}()
	h.forwardsChanged()
	h.respond(c, http.StatusOK, result, nil)
}

func (h *Handler) StopPortForward(c *gin.Context) {
	h.stopForward(c, strings.TrimPrefix(c.Param("id"), "/"), true)
}

func (h *Handler) StopPortForwardByID(c *gin.Context) {
	var req struct {
		ID     string `json:"id" binding:"required"`
		Remove bool   `json:"remove"`
	}
	if err := c.ShouldBindJSON(&req); err != nil {
		h.respond(c, http.StatusBadRequest, nil, err)
		return
	}
	h.stopForward(c, req.ID, req.Remove)
}

func (h *Handler) stopForward(c *gin.Context, id string, remove bool) {
	f := &h.forwards
	f.mu.Lock()
	e := f.entries[id]
	if e != nil && (c.Query("cluster") == "" || c.Query("cluster") == e.Cluster) {
		if e.Busy {
			f.mu.Unlock()
			h.respond(c, http.StatusConflict, nil, errors.New("forward is changing state"))
			return
		}
		e.Busy = true
		tunnel := e.tunnel
		e.tunnel = nil
		f.mu.Unlock()
		if tunnel != nil {
			tunnel.Stop()
			<-tunnel.Done
		}
		f.mu.Lock()
		e.Active = false
		e.Busy = false
		if remove {
			delete(f.entries, id)
		}
	}
	f.mu.Unlock()
	h.forwardsChanged()
	h.respond(c, http.StatusOK, gin.H{"success": true}, nil)
}

// A Service forward follows the Service, including after a rollout or a
// change to its named targetPort. A Pod forward always targets that name.
func (h *Handler) resolveForward(ctx context.Context, target forwardTarget) (string, int, error) {
	if target.Kind == "Pod" {
		return target.Name, target.Port, nil
	}
	client, err := h.k8s.GetClientForCluster(target.Cluster)
	if err != nil {
		return "", 0, err
	}
	svc, err := client.CoreV1().Services(target.Namespace).Get(ctx, target.Name, metav1.GetOptions{})
	if err != nil {
		return "", 0, err
	}
	if len(svc.Spec.Selector) == 0 {
		return "", 0, errors.New("service has no selector")
	}
	var port *v1.ServicePort
	for i, p := range svc.Spec.Ports {
		if int(p.Port) == target.Port && (p.Protocol == "" || p.Protocol == v1.ProtocolTCP) {
			port = &svc.Spec.Ports[i]
			break
		}
	}
	if port == nil {
		return "", 0, fmt.Errorf("service has no TCP port %d", target.Port)
	}
	pods, err := client.CoreV1().Pods(target.Namespace).List(ctx, metav1.ListOptions{LabelSelector: labels.SelectorFromSet(svc.Spec.Selector).String()})
	if err != nil {
		return "", 0, err
	}
	sort.Slice(pods.Items, func(i, j int) bool { return pods.Items[i].Name < pods.Items[j].Name })
	for _, pod := range pods.Items {
		if pod.DeletionTimestamp != nil || pod.Status.Phase != v1.PodRunning {
			continue
		}
		for _, cond := range pod.Status.Conditions {
			if cond.Type != v1.PodReady || cond.Status != v1.ConditionTrue {
				continue
			}
			if port.TargetPort.StrVal == "" {
				if port.TargetPort.IntVal != 0 {
					return pod.Name, int(port.TargetPort.IntVal), nil
				}
				return pod.Name, target.Port, nil
			}
			for _, container := range pod.Spec.Containers {
				for _, p := range container.Ports {
					if p.Name == port.TargetPort.StrVal && (p.Protocol == "" || p.Protocol == v1.ProtocolTCP) {
						return pod.Name, int(p.ContainerPort), nil
					}
				}
			}
		}
	}
	return "", 0, fmt.Errorf("no ready pod serves TCP port %d", target.Port)
}
