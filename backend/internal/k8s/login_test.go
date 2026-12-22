package k8s

import (
	"context"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"

	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	auth "k8s.io/client-go/pkg/apis/clientauthentication"
	"k8s.io/client-go/rest"
	api "k8s.io/client-go/tools/clientcmd/api"
)

func fakeLoginClient(t *testing.T) (*Client, string) {
	t.Helper()
	if runtime.GOOS == "windows" {
		t.Skip("uses shell fixture")
	}
	dir := t.TempDir()
	script := `#!/bin/sh
echo attempt >> "$DIR/count"
while [ ! -f "$DIR/release" ]; do sleep 0.01; done
if [ ! -f "$DIR/success" ]; then
 echo "access_denied private-provider-data" >&2
 exit 1
fi
echo '{"kind":"ExecCredential","apiVersion":"client.authentication.k8s.io/v1beta1","status":{"token":"fake-token"}}'
`
	if err := os.WriteFile(filepath.Join(dir, "kubectl"), []byte(script), 0700); err != nil {
		t.Fatal(err)
	}
	config := strings.ReplaceAll(`apiVersion: v1
kind: Config
current-context: working
clusters:
- name: shared
  cluster:
    server: https://example.invalid
contexts:
- name: working
  context: {cluster: shared, user: static}
- name: oidc
  context: {cluster: shared, user: manual}
users:
- name: static
  user: {token: static}
- name: manual
  user:
    exec:
      apiVersion: client.authentication.k8s.io/v1beta1
      command: DIRPATH/kubectl
      args: [oidc-login, get-token]
      interactiveMode: IfAvailable
      provideClusterInfo: true
      env:
      - name: DIR
        value: DIRPATH
`, "DIRPATH", dir)
	path := filepath.Join(dir, "config")
	if err := os.WriteFile(path, []byte(config), 0600); err != nil {
		t.Fatal(err)
	}
	c := newTestClient()
	c.kubeconfigs = []string{path}
	return c, dir
}

func TestManualLoginDenialAndReconnect(t *testing.T) {
	c, dir := fakeLoginClient(t)
	mark := func(file string) {
		t.Helper()
		if err := os.WriteFile(filepath.Join(dir, file), nil, 0600); err != nil {
			t.Fatal(err)
		}
	}
	attempts := func(want int) {
		t.Helper()
		b, _ := os.ReadFile(filepath.Join(dir, "count"))
		if strings.Count(string(b), "attempt") != want {
			t.Fatalf("expected %d attempts, got %q", want, b)
		}
	}
	mark("release")
	if status, _ := c.GetClusterStatus("oidc"); status.ErrorCode != "login_required" {
		t.Fatal(status)
	}
	if _, err := c.GetDynamicClient("oidc"); err != errLogin {
		t.Fatal(err)
	}
	if _, err := c.GetMetadataClient("oidc"); err != errLogin {
		t.Fatal(err)
	}
	attempts(0)
	if err := c.Login(context.Background(), "oidc"); err != errDenied {
		t.Fatal(err)
	}
	for i := 0; i < 3; i++ {
		c.RefreshClusterCache("oidc")
		status, _ := c.GetClusterStatus("oidc")
		if status.ErrorCode != "login_failed" || status.Error != errDenied.Error() {
			t.Fatal(status)
		}
	}
	attempts(1)
	mark("success")
	if err := c.Login(context.Background(), "oidc"); err != nil {
		t.Fatal(err)
	}
	cfg, err := c.getConfigForCluster("oidc")
	if err != nil || cfg.ExecProvider != nil || cfg.BearerToken != "fake-token" {
		t.Fatal("expected static login result", err)
	}
	c.SetContextDisabled("oidc", true)
	if err := c.Login(context.Background(), "oidc"); err != errDisabled {
		t.Fatal(err)
	}
	if _, err := c.GetClientForCluster("oidc"); err != errDisabled {
		t.Fatal(err)
	}
	if _, err := c.GetClientForCluster("working"); err != nil {
		t.Fatal(err)
	}
	c.SetContextDisabled("oidc", false)
	if _, err := c.GetClientForCluster("oidc"); err != errLogin {
		t.Fatal(err)
	}
	attempts(2)
}

func TestManualLoginShared(t *testing.T) {
	c, dir := fakeLoginClient(t)
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	var wg sync.WaitGroup
	login := func() {
		defer wg.Done()
		if err := c.Login(ctx, "oidc"); err != errDenied {
			t.Errorf("login: %v", err)
		}
	}
	wg.Add(1)
	go login()
	for {
		if _, err := os.Stat(filepath.Join(dir, "count")); err == nil {
			break
		}
		if ctx.Err() != nil {
			t.Fatal(ctx.Err())
		}
		time.Sleep(time.Millisecond)
	}
	for i := 0; i < 10; i++ {
		wg.Add(2)
		go login()
		go func() {
			defer wg.Done()
			if _, err := c.GetDynamicClient("oidc"); err != errDenied {
				t.Errorf("waiting request: %v", err)
			}
		}()
	}
	time.Sleep(50 * time.Millisecond)
	if err := os.WriteFile(filepath.Join(dir, "release"), nil, 0600); err != nil {
		t.Fatal(err)
	}
	wg.Wait()
	b, _ := os.ReadFile(filepath.Join(dir, "count"))
	if string(b) != "attempt\n" {
		t.Fatalf("launches: %s", b)
	}
}

func TestManualLoginPolicy(t *testing.T) {
	for _, tc := range []struct {
		command string
		args    []string
		manual  bool
	}{
		{"kubectl", []string{"oidc-login", "get-token"}, true},
		{"kubectl-oidc_login", nil, true},
		{"kubelogin", []string{"get-token"}, true},
		{"custom", nil, true},
		{"aws", []string{"--region", "test", "eks", "get-token"}, false},
	} {
		if manualLogin(&api.ExecConfig{Command: tc.command, Args: tc.args, InteractiveMode: api.NeverExecInteractiveMode}) != tc.manual {
			t.Error(tc.command)
		}
	}
}

func TestManualLoginTransport(t *testing.T) {
	var requests int
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		requests++
		if r.Header.Get("Authorization") != "Bearer test" {
			t.Error("missing login token")
		}
		w.WriteHeader(http.StatusUnauthorized)
	}))
	defer server.Close()
	c := newTestClient()
	raw := &rest.Config{Host: server.URL, ExecProvider: &api.ExecConfig{Command: "kubectl"}}
	c.configs["oidc"] = raw
	s := c.loginState("oidc")
	s.identity = loginIdentity(raw)
	expired := metav1.NewTime(time.Now().Add(-time.Minute))
	s.credential = &auth.ExecCredentialStatus{Token: "test", ExpirationTimestamp: &expired}
	if _, err := c.getConfigForCluster("oidc"); err != errLogin {
		t.Fatal(err)
	}
	s.credential = &auth.ExecCredentialStatus{Token: "test"}
	cfg, err := c.getConfigForCluster("oidc")
	if err != nil {
		t.Fatal(err)
	}
	client, err := rest.HTTPClientFor(cfg)
	if err != nil {
		t.Fatal(err)
	}
	resp, err := client.Get(server.URL)
	if err != nil {
		t.Fatal(err)
	}
	resp.Body.Close()
	if _, err := c.getConfigForCluster("oidc"); err != errFailed {
		t.Fatal(err)
	}
	if _, err := client.Get(server.URL); err == nil {
		t.Fatal("old client reused rejected credential")
	}
	c.SetContextDisabled("oidc", true)
	if _, err := client.Get(server.URL); err == nil {
		t.Fatal("old client contacted disabled context")
	}
	if requests != 1 {
		t.Fatalf("got %d requests", requests)
	}
}
