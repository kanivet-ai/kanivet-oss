package install

import (
	"os"
	"path/filepath"
	"testing"
)

func TestCodexPort(t *testing.T) {
	e := Env{Home: t.TempDir()}
	path := codexPath(e)
	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		t.Fatal(err)
	}
	for host, want := range map[string]int{"127.0.0.1:54321": 54321, "example.org:54321": 0, "127.0.0.1:80": 0} {
		if err := os.WriteFile(path, []byte(`[mcp_servers.kanivet]
url="http://`+host+`/mcp-readonly"
http_headers={Authorization="Bearer abc"}
`), 0600); err != nil {
			t.Fatal(err)
		}
		if CodexPort(e, "abc") != want || CodexPort(e, "other") != 0 {
			t.Fatal(host)
		}
	}
}
