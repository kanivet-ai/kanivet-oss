package main

import (
	"bufio"
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"io"
	"strings"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/kanivet/backend/internal/helm"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	yamlreader "k8s.io/apimachinery/pkg/util/yaml"
	"sigs.k8s.io/yaml"
)

type helmChange struct {
	Cluster, Namespace, Name        string
	Revision, Target                int
	Operation, YAML, Ticket, Source string
}

func helmValues(src string) (map[string]any, error) {
	r := yamlreader.NewYAMLReader(bufio.NewReader(strings.NewReader(src)))
	raw, err := r.Read()
	if err != nil {
		return nil, fmt.Errorf("enter one YAML mapping, or {} for an empty mapping")
	}
	if _, err = r.Read(); err != io.EOF {
		return nil, fmt.Errorf("expected a single YAML document")
	}
	var v map[string]any
	if err = yaml.UnmarshalStrict(raw, &v); err != nil || v == nil {
		return nil, fmt.Errorf("expected a YAML mapping with unique keys")
	}
	return v, nil
}

// Fingerprint both ends of a rollback. A reinstalled release can reuse the same
// name and revision. Never store the secret contents or rendered values here.
func releaseIdentity(ctx context.Context, s *helm.Service, q helmChange) (string, error) {
	rel, err := s.GetReleaseBasic(ctx, q.Cluster, q.Namespace, q.Name)
	if err != nil {
		return "", err
	}
	if rel.Revision != q.Revision || rel.Namespace != q.Namespace || rel.Name != q.Name {
		return "", fmt.Errorf("release changed. Refresh and review the current revision")
	}
	cl, _, err := s.GetK8sClient(q.Cluster)
	if err != nil {
		return "", err
	}
	versions := []int{q.Revision}
	if q.Operation == "rollback" {
		versions = append(versions, q.Target)
	}
	var identity string
	for _, rev := range versions {
		key := fmt.Sprintf("sh.helm.release.v1.%s.v%d", q.Name, rev)
		secret, err := cl.CoreV1().Secrets(q.Namespace).Get(ctx, key, metav1.GetOptions{})
		if err != nil {
			return "", err
		}
		if secret.Type != "helm.sh/release.v1" || secret.Labels["owner"] != "helm" || secret.Labels["name"] != q.Name || secret.DeletionTimestamp != nil {
			return "", fmt.Errorf("Helm release identity changed. Refresh before continuing")
		}
		identity += fmt.Sprintf("%s/%s;", secret.UID, secret.ResourceVersion)
	}
	return identity, nil
}

// One pending review per native window. A ticket is consumed exactly once,
// even on failure. No values, rendered manifests or credentials are persisted.
func helmActions(s *helm.Service) gin.HandlerFunc {
	var mu sync.Mutex
	var ticket, identity string
	var digest [32]byte
	var expires time.Time
	return func(c *gin.Context) {
		var q helmChange
		if c.ShouldBindJSON(&q) != nil || q.Cluster == "" || q.Name == "" || q.Namespace == "" || q.Revision <= 0 {
			c.JSON(400, gin.H{"error": "Select a release and current revision first."})
			return
		}
		ctx := c.Request.Context()
		var values map[string]any
		var err error
		switch q.Operation {
		case "upgrade":
			values, err = helmValues(q.YAML)
			if err != nil {
				c.JSON(400, gin.H{"error": err.Error()})
				return
			}
		case "rollback":
			if q.Target <= 0 || q.Target >= q.Revision {
				c.JSON(400, gin.H{"error": "Choose a previous revision."})
				return
			}
		case "uninstall", "edit":
		default:
			c.JSON(400, gin.H{"error": "Unknown release operation."})
			return
		}
		current, err := releaseIdentity(ctx, s, q)
		if err != nil {
			c.JSON(409, gin.H{"error": err.Error()})
			return
		}
		if q.Operation == "upgrade" && q.Source != current {
			c.JSON(409, gin.H{"error": "The release changed since you opened the editor. Reload the values before continuing."})
			return
		}
		if q.Operation == "edit" {
			obj, err := s.GetReleaseValues(ctx, q.Cluster, q.Namespace, q.Name, false)
			if err != nil {
				c.JSON(422, gin.H{"error": err.Error()})
				return
			}
			if obj == nil {
				obj = map[string]any{}
			}
			b, err := yaml.Marshal(obj)
			if err != nil {
				c.JSON(422, gin.H{"error": "Cannot encode release values."})
				return
			}
			c.JSON(200, gin.H{"yaml": string(b), "identity": current})
			return
		}
		supplied := q.Ticket
		q.Ticket = ""
		data, _ := json.Marshal(q)
		binding := sha256.Sum256(data)
		if supplied == "" {
			var manifest string
			if q.Operation == "upgrade" {
				_, manifest, err = s.UpgradeReleaseValues(ctx, q.Cluster, q.Namespace, q.Name, values, true)
				if err != nil {
					c.JSON(422, gin.H{"error": err.Error()})
					return
				}
			}
			id := rand.Text()
			mu.Lock()
			ticket, identity, digest, expires = id, current, binding, time.Now().Add(5*time.Minute)
			mu.Unlock()
			c.JSON(200, gin.H{"ticket": id, "manifest": manifest})
			return
		}
		mu.Lock()
		ok := supplied == ticket && time.Now().Before(expires) && binding == digest && identity == current
		if supplied == ticket {
			ticket = ""
		}
		mu.Unlock()
		if !ok {
			c.JSON(409, gin.H{"error": "Release or request changed, or review expired. Refresh and review again."})
			return
		}
		switch q.Operation {
		case "upgrade":
			_, _, err = s.UpgradeReleaseValues(ctx, q.Cluster, q.Namespace, q.Name, values, false)
		case "rollback":
			err = s.RollbackRelease(ctx, q.Cluster, q.Namespace, q.Name, q.Target)
		case "uninstall":
			err = s.UninstallRelease(ctx, q.Cluster, q.Namespace, q.Name, false)
		}
		if err != nil {
			c.JSON(422, gin.H{"error": err.Error()})
			return
		}
		c.JSON(200, gin.H{"ok": true})
	}
}
