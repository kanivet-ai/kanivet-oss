package storage

import (
	"slices"
	"testing"
)

func TestTokenOrderAndPrefixes(t *testing.T) {
	for _, tc := range []struct {
		input            string
		tokens, prefixes []string
	}{
		{"", nil, nil},
		{"a", []string{"a"}, nil},
		{"nginx", []string{"nginx"}, []string{"ng", "ngi", "ngin", "nginx"}},
		{"web----web/01", []string{"web----web/01", "web", "01"}, []string{"we", "web", "01"}},
		{"APIService", []string{"apiservice", "api", "service"}, []string{"ap", "api", "apis", "apise", "apiser"}},
	} {
		if got := tokenize(tc.input); !slices.Equal(got, tc.tokens) {
			t.Errorf("tokens for %q = %v", tc.input, got)
		}
		if got := prefixTokens(tc.input); !slices.Equal(got, tc.prefixes) {
			t.Errorf("prefixes for %q = %v", tc.input, got)
		}
	}
}

func BenchmarkPreparePod(b *testing.B) {
	r := SearchableResource{Name: "payments-api-59db67b9ff-7zgq8", Namespace: "sandbox-dev", Kind: "Pod", Version: "v1", Labels: map[string]string{"app.kubernetes.io/name": "payments", "tier": "api"}}
	b.ReportAllocs()
	for b.Loop() {
		prepareResource(r)
	}
}
