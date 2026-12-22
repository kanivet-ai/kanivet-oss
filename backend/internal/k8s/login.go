package k8s

import (
	"context"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/serializer"
	auth "k8s.io/client-go/pkg/apis/clientauthentication"
	"k8s.io/client-go/pkg/apis/clientauthentication/install"
	"k8s.io/client-go/rest"
	api "k8s.io/client-go/tools/clientcmd/api"
)

// interactiveMode controls stdin only. Even Never plugins can open a browser.
// Only known unattended commands can be delegated to client-go for auto-refresh.
func manualLogin(e *api.ExecConfig) bool {
	if e == nil {
		return false
	}
	if e.InteractiveMode == api.AlwaysExecInteractiveMode {
		return true
	}
	switch strings.TrimSuffix(filepath.Base(e.Command), ".exe") {
	case "aws":
		for i, a := range e.Args {
			if a == "eks" && i+1 < len(e.Args) && e.Args[i+1] == "get-token" {
				return false
			}
		}
	case "aws-iam-authenticator", "gke-gcloud-auth-plugin":
		return false
	case "kubelogin":
		for i, a := range e.Args {
			if (a == "--login" || a == "-l") && i+1 < len(e.Args) && e.Args[i+1] == "azurecli" {
				return false
			}
		}
	}
	return true
}

var (
	errTerminal = errors.New("Authentication failed. This plugin requires terminal input.")
	errDisabled = errors.New("Context disabled in Kanivet. Enable it in the cluster selector.")
	errLogin    = errors.New("Sign-in required. Click Reconnect to run the credential plugin.")
	errDenied   = errors.New("Authentication failed (access_denied). Check your application assignment before reconnecting.")
	errFailed   = errors.New("Authentication failed. Check your credential plugin and click Reconnect to try again.")
)

// Kept outside the client caches so reloading kubeconfigs cannot authorize a
// new attempt. Credentials are bound to the exact config that requested them.
type contextLogin struct {
	mu         sync.Mutex
	disabled   bool
	running    chan struct{}
	cancel     context.CancelFunc
	identity   [sha256.Size]byte
	credential *auth.ExecCredentialStatus
	failure    error
}

func (c *Client) loginState(name string) *contextLogin {
	if v, ok := c.logins.Load(name); ok {
		return v.(*contextLogin)
	}
	v, _ := c.logins.LoadOrStore(name, &contextLogin{})
	return v.(*contextLogin)
}

func (s *contextLogin) isDisabled() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.disabled
}

func (c *Client) SetContextDisabled(name string, disabled bool) {
	s := c.loginState(name)
	s.mu.Lock()
	s.disabled = disabled
	if disabled {
		if s.cancel != nil {
			s.cancel()
		}
		s.credential = nil
	}
	s.mu.Unlock()
	c.RefreshClusterCache(name)
}

func loginIdentity(cfg *rest.Config) [sha256.Size]byte {
	// ExecConfig's JSON representation omits its cluster extension.
	b, _ := json.Marshal([]any{cfg.Host, cfg.TLSClientConfig, cfg.ExecProvider, cfg.ExecProvider.Config})
	return sha256.Sum256(b)
}

// Login is called only by the explicit UI action. No probe, watch or cache
// refresh can reach the executable through the returned REST config.
func (c *Client) Login(ctx context.Context, name string) error {
	_, err, _ := c.loginFlights.Do(name, func() (any, error) {
		s := c.loginState(name)
		if s.isDisabled() {
			return nil, errDisabled
		}
		c.RefreshClusterCache(name)
		cfg, err := c.rawConfig(name)
		if err != nil || !manualLogin(cfg.ExecProvider) {
			return nil, err
		}
		ctx, cancel := context.WithTimeout(ctx, 3*time.Minute)
		defer cancel()
		s.mu.Lock()
		if s.disabled {
			s.mu.Unlock()
			return nil, errDisabled
		}
		s.running = make(chan struct{})
		s.cancel = cancel
		s.credential = nil
		s.identity = loginIdentity(cfg)
		s.mu.Unlock()

		cred, err := executeLogin(ctx, cfg)
		s.mu.Lock()
		if ctx.Err() != nil || s.disabled {
			cred, err = nil, errFailed
		}
		s.credential, s.failure = cred, err
		close(s.running)
		s.running = nil
		s.cancel = nil
		s.mu.Unlock()
		c.RefreshClusterCache(name)
		return nil, err
	})
	return err
}

func executeLogin(ctx context.Context, cfg *rest.Config) (*auth.ExecCredentialStatus, error) {
	e := cfg.ExecProvider
	if e.InteractiveMode == api.AlwaysExecInteractiveMode {
		return nil, errTerminal
	}
	scheme := runtime.NewScheme()
	install.Install(scheme)
	codecs := serializer.NewCodecFactory(scheme)
	gv := auth.SchemeGroupVersion
	switch e.APIVersion {
	case "client.authentication.k8s.io/v1beta1":
		gv.Version = "v1beta1"
	case "client.authentication.k8s.io/v1":
		gv.Version = "v1"
	default:
		return nil, errFailed
	}
	input := &auth.ExecCredential{}
	if e.ProvideClusterInfo {
		cluster, err := rest.ConfigToExecCluster(cfg)
		if err != nil {
			return nil, errFailed
		}
		input.Spec.Cluster = cluster
	}
	data, err := runtime.Encode(codecs.LegacyCodec(gv), input)
	if err != nil {
		return nil, errFailed
	}
	cmd := exec.CommandContext(ctx, e.Command, e.Args...)
	cmd.Env = os.Environ()
	for _, v := range e.Env {
		cmd.Env = append(cmd.Env, v.Name+"="+v.Value)
	}
	cmd.Env = append(cmd.Env, "KUBERNETES_EXEC_INFO="+string(data))
	cmd.WaitDelay = 2 * time.Second
	// Output captures bounded stderr on exit failure. Never forward provider
	// diagnostics verbatim: they may include account IDs or credentials.
	out, err := cmd.Output()
	if err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) && strings.Contains(strings.ToLower(string(exit.Stderr)), "access_denied") {
			return nil, errDenied
		}
		return nil, errFailed
	}
	result := &auth.ExecCredential{}
	_, kind, err := codecs.UniversalDecoder(gv).Decode(out, nil, result)
	st := result.Status
	if err != nil || kind == nil || *kind != gv.WithKind("ExecCredential") || st == nil {
		return nil, errFailed
	}
	hasCert := st.ClientCertificateData != ""
	if (!hasCert && st.Token == "") || hasCert != (st.ClientKeyData != "") {
		return nil, errFailed
	}
	return st, nil
}

type guardedTransport struct {
	http.RoundTripper
	state *contextLogin
	cred  *auth.ExecCredentialStatus
}

func (t guardedTransport) WrappedRoundTripper() http.RoundTripper { return t.RoundTripper }

func (t guardedTransport) RoundTrip(r *http.Request) (*http.Response, error) {
	s := t.state
	s.mu.Lock()
	err := s.check(t.cred)
	s.mu.Unlock()
	if err != nil {
		return nil, err
	}
	resp, err := t.RoundTripper.RoundTrip(r)
	if t.cred != nil && resp != nil && resp.StatusCode == http.StatusUnauthorized {
		s.mu.Lock()
		if s.credential == t.cred {
			s.credential = nil
			s.failure = errFailed
		}
		s.mu.Unlock()
	}
	return resp, err
}

// Called with mu held. Old transports must also stop after disable or expiry.
func (s *contextLogin) check(cred *auth.ExecCredentialStatus) error {
	if s.disabled {
		return errDisabled
	}
	if cred != nil && (cred != s.credential || cred.ExpirationTimestamp != nil && !time.Now().Before(cred.ExpirationTimestamp.Time)) {
		return errLogin
	}
	return nil
}

func (c *Client) getConfigForCluster(name string) (*rest.Config, error) {
	raw, err := c.rawConfig(name)
	if err != nil || IsVClusterID(name) {
		return raw, err
	}
	local := *raw
	cfg := &local
	s := c.loginState(name)
	s.mu.Lock()
	defer s.mu.Unlock()
	var cred *auth.ExecCredentialStatus
	if manualLogin(cfg.ExecProvider) {
		for s.running != nil {
			done := s.running
			s.mu.Unlock()
			<-done
			s.mu.Lock()
		}
		if s.disabled {
			return nil, errDisabled
		}
		if s.identity != loginIdentity(cfg) {
			return nil, errLogin
		}
		if s.failure != nil {
			return nil, s.failure
		}
		cred = s.credential
		if cred == nil {
			return nil, errLogin
		}
		cfg.ExecProvider = nil
		cfg.BearerTokenFile = ""
		cfg.BearerToken = cred.Token
		if cred.ClientCertificateData != "" {
			cfg.CertFile, cfg.KeyFile = "", ""
			cfg.CertData = []byte(cred.ClientCertificateData)
			cfg.KeyData = []byte(cred.ClientKeyData)
		}
	}
	if err := s.check(cred); err != nil {
		return nil, err
	}
	cfg.Wrap(func(rt http.RoundTripper) http.RoundTripper { return guardedTransport{rt, s, cred} })
	return cfg, nil
}
