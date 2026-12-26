// Test-only kubelet on an isolated node. A port-forward data stream is
// echoed over the real SPDY protocol. No network target is dialled.
package main

import (
	"fmt"
	"io"
	"k8s.io/apimachinery/pkg/util/httpstream"
	"k8s.io/apimachinery/pkg/util/httpstream/spdy"
	"log"
	"net"
	"net/http"
	"os"
	"strings"
	"time"
)

// This fixture only speaks the stream protocol. It never executes a command.
func echoShell(w http.ResponseWriter, r *http.Request) {
	if _, err := httpstream.Handshake(r, w, []string{"v4.channel.k8s.io"}); err != nil {
		return
	}
	received := make(chan httpstream.Stream, 6)
	conn := spdy.NewResponseUpgrader().UpgradeResponse(w, r, func(s httpstream.Stream, sent <-chan struct{}) error {
		go func() { <-sent; received <- s }()
		return nil
	})
	if conn == nil {
		return
	}
	defer conn.Close()
	tty := r.URL.Query().Get("tty") == "true" || r.URL.Query().Get("tty") == "1"
	n := 3
	if tty {
		n = 4
	}
	parts := map[string]httpstream.Stream{}
	for len(parts) < n {
		select {
		case s := <-received:
			parts[s.Headers().Get("streamType")] = s
		case <-time.After(4 * time.Second):
			return
		case <-conn.CloseChan():
			return
		}
	}
	out := parts["stdout"]
	if out == nil || parts["error"] == nil {
		return
	}
	if tty {
		if parts["stdin"] == nil {
			return
		}
		_, _ = io.WriteString(out, "echo-fixture ready\r\n")
		_, _ = io.Copy(out, parts["stdin"])
	} else {
		_, _ = io.WriteString(out, "test\n")
	}
	_ = out.Close()
	if parts["stderr"] != nil {
		_ = parts["stderr"].Close()
	}
	_, _ = io.WriteString(parts["error"], "{\"status\":\"Success\"}")
	_ = parts["error"].Close()
	select {
	case <-conn.CloseChan():
	case <-time.After(500 * time.Millisecond):
	}
}
func forward(w http.ResponseWriter, r *http.Request) {
	if strings.HasPrefix(r.URL.Path, "/exec/ports/echo/") {
		echoShell(w, r)
		return
	}
	if !strings.HasPrefix(r.URL.Path, "/portForward/ports/echo") {
		http.NotFound(w, r)
		return
	}
	if _, err := httpstream.Handshake(r, w, []string{"portforward.k8s.io"}); err != nil {
		return
	}
	conn := spdy.NewResponseUpgrader().UpgradeResponse(w, r, func(s httpstream.Stream, sent <-chan struct{}) error {
		if s.Headers().Get("streamType") == "data" {
			go func() { <-sent; defer s.Close(); _, _ = io.Copy(s, s) }()
		}
		return nil
	})
	if conn == nil {
		return
	}
	defer conn.Close()
	select {
	case <-conn.CloseChan():
	case <-time.After(100 * time.Second):
	}
}
func main() {
	l, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		log.Fatal(err)
	}
	if err = os.WriteFile("kubelet-port", []byte(fmt.Sprint(l.Addr().(*net.TCPAddr).Port)), 0600); err != nil {
		log.Fatal(err)
	}
	srv := http.Server{Handler: http.HandlerFunc(forward), ReadHeaderTimeout: 5 * time.Second}
	log.Fatal(srv.ServeTLS(l, "server.pem", "server.key"))
}
