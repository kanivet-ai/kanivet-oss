package k8s

import (
	"context"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"

	"k8s.io/client-go/tools/portforward"
	"k8s.io/client-go/transport/spdy"
)

// LocalTunnel owns a single listener. Stop closes it, Done signals that its
// port is free again, including when a pod disappears during a rollout.
type LocalTunnel struct {
	Port int
	Stop func()
	Done <-chan struct{}
}

// OpenLocalTunnel uses the request context only until the listener is ready.
// Let client-go bind port zero directly so another process cannot claim the
// assigned port between discovery and the actual bind.
func OpenLocalTunnel(ctx context.Context, client Interface, cluster, namespace, pod string, local, remote int) (*LocalTunnel, error) {
	cs, config, err := client.GetClientAndConfig(cluster)
	if err != nil {
		return nil, err
	}
	endpoint := cs.CoreV1().RESTClient().Post().Namespace(namespace).Resource("pods").Name(pod).SubResource("portforward").URL()
	transport, upgrader, err := spdy.RoundTripperFor(config)
	if err != nil {
		return nil, err
	}
	dialer := spdy.NewDialer(upgrader, &http.Client{Transport: transport, Timeout: 15 * time.Second}, http.MethodPost, endpoint)
	stop, ready, done := make(chan struct{}), make(chan struct{}), make(chan struct{})
	fw, err := portforward.NewOnAddresses(dialer, []string{"127.0.0.1"}, []string{fmt.Sprintf("%d:%d", local, remote)}, stop, ready, io.Discard, io.Discard)
	if err != nil {
		return nil, err
	}
	var failure error
	go func() {
		defer close(done)
		failure = fw.ForwardPorts()
	}()
	select {
	case <-ready:
		ports, err := fw.GetPorts()
		if err != nil || len(ports) != 1 {
			close(stop)
			return nil, fmt.Errorf("could not determine the local port")
		}
		return &LocalTunnel{Port: int(ports[0].Local), Stop: func() { close(stop) }, Done: done}, nil
	case <-done:
		if failure != nil {
			if local != 0 && strings.HasPrefix(failure.Error(), "unable to listen on any of the requested ports") {
				return nil, fmt.Errorf("cannot listen on 127.0.0.1:%d, choose another local port or leave it blank", local)
			}
			return nil, failure
		}
		return nil, fmt.Errorf("tunnel closed before it was ready")
	case <-ctx.Done():
		close(stop)
		return nil, ctx.Err()
	}
}
