package main

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	"github.com/kanivet/backend/internal/cnpg"
	corev1 "k8s.io/api/core/v1"
	metav1 "k8s.io/apimachinery/pkg/apis/meta/v1"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/schema"
	dynfake "k8s.io/client-go/dynamic/fake"
	kubefake "k8s.io/client-go/kubernetes/fake"
	ktesting "k8s.io/client-go/testing"
)

func pgFake(t *testing.T) (*dynfake.FakeDynamicClient, *cnpg.Detection, pgAction) {
	t.Helper()
	det := &cnpg.Detection{Installed: true}
	gvrs := map[schema.GroupVersionResource]string{}
	for _, k := range cnpg.KnownKinds {
		k.Version = "v1"
		det.Kinds = append(det.Kinds, k)
		gvrs[k.GVR()] = k.Kind + "List"
	}
	pg := &unstructured.Unstructured{Object: map[string]any{
		"apiVersion": "postgresql.cnpg.io/v1", "kind": "Cluster",
		"metadata": map[string]any{"name": "orders", "namespace": "shop", "uid": "original", "resourceVersion": "42"},
		"spec":     map[string]any{"instances": int64(2), "backup": map[string]any{"volumeSnapshot": map[string]any{}}},
		"status": map[string]any{"phase": "Cluster in healthy state", "readyInstances": int64(2),
			"currentPrimary": "orders-1", "instanceNames": []any{"orders-1", "orders-2"}},
	}}
	q := pgAction{Target: pgTarget{Cluster: "fake", Namespace: "shop", Name: "orders", UID: "original", ResourceVersion: "42"}, Confirmed: true, Action: "backup"}
	return dynfake.NewSimpleDynamicClientWithCustomListKinds(runtime.NewScheme(), gvrs, pg), det, q
}

func TestCNPGBackupAndStatus(t *testing.T) {
	dyn, det, q := pgFake(t)
	ctx := context.Background()
	result, err := q.apply(ctx, dyn, det, nil)
	if err != nil || !strings.HasPrefix(result["backup"].(string), "orders-") {
		t.Fatalf("backup: %v %v", result, err)
	}
	st, err := q.Target.status(ctx, dyn, det, nil)
	if err != nil {
		t.Fatal(err)
	}
	summary := st["cluster"].(pgSummary)
	backups := st["backups"].([]cnpg.Backup)
	if !summary.BackupAvailable || summary.Version != "42" || summary.Health != "Healthy" || len(backups) != 1 || backups[0].Method != "volumeSnapshot" {
		t.Fatalf("status: %v", st)
	}
	if st["warnings"].(map[string]string)["instances"] == "" {
		t.Fatal("missing pod access was hidden")
	}
}

func TestCNPGDeclinesUnreviewedAndStaleOperations(t *testing.T) {
	for _, change := range []func(*pgAction){
		func(q *pgAction) { q.Confirmed = false },
		func(q *pgAction) { q.Target.Namespace = "other" },
		func(q *pgAction) { q.Target.UID = "replaced" },
		func(q *pgAction) { q.Target.ResourceVersion = "old"; q.Action = "restart" },
		func(q *pgAction) { q.Action = "promote"; q.Instance = "orders-1" },
		func(q *pgAction) { q.Action = "promote"; q.Instance = "orders-2"; q.PodUID = "replaced" },
		func(q *pgAction) { q.Action = "unknown" },
	} {
		dyn, det, q := pgFake(t)
		change(&q)
		if _, err := q.apply(context.Background(), dyn, det, pgKube()); err == nil {
			t.Fatalf("accepted %v", q)
		}
		for _, act := range dyn.Actions() {
			if act.GetVerb() != "get" {
				t.Fatalf("unexpected %s", act.GetVerb())
			}
		}
	}
	dyn, det, q := pgFake(t)
	k, _ := det.Kind("Cluster")
	ctx := context.Background()
	pg, err := q.Target.get(ctx, dyn, det)
	if err != nil {
		t.Fatal(err)
	}
	unstructured.RemoveNestedField(pg.Object, "spec", "backup")
	if _, err = dyn.Resource(k.GVR()).Namespace("shop").Update(ctx, pg, metav1.UpdateOptions{}); err != nil {
		t.Fatal(err)
	}
	if _, err = q.apply(ctx, dyn, det, nil); err == nil || !strings.Contains(err.Error(), "no backup configuration") {
		t.Fatalf("unconfigured backup was not blocked: %v", err)
	}
}

func pgKube() *kubefake.Clientset {
	return kubefake.NewSimpleClientset(&corev1.Pod{
		ObjectMeta: metav1.ObjectMeta{Name: "orders-2", UID: "replica", Namespace: "shop",
			Labels: map[string]string{"cnpg.io/cluster": "orders", "cnpg.io/podRole": "instance"}},
		Status: corev1.PodStatus{Conditions: []corev1.PodCondition{{Type: corev1.PodReady, Status: corev1.ConditionTrue}}},
	})
}
func TestCNPGOperatorPatchPreconditions(t *testing.T) {
	for _, op := range []string{"restart", "promote"} {
		dyn, det, q := pgFake(t)
		q.Action = op
		q.Instance = "orders-2"
		q.PodUID = "replica"
		if _, err := q.apply(context.Background(), dyn, det, pgKube()); err != nil {
			t.Fatal(err)
		}
		acts := dyn.Actions()
		patch := acts[len(acts)-1].(ktesting.PatchAction)
		var object map[string]map[string]any
		if err := json.Unmarshal(patch.GetPatch(), &object); err != nil {
			t.Fatal(err)
		}
		if object["metadata"]["uid"] != "original" || object["metadata"]["resourceVersion"] != "42" {
			t.Fatal("missing identity precondition")
		}
		if op == "promote" && (patch.GetSubresource() != "status" || object["status"]["targetPrimary"] != "orders-2") {
			t.Fatal("wrong switchover target")
		}
		if op == "restart" && (patch.GetSubresource() != "" || object["metadata"]["annotations"].(map[string]any)[cnpg.RestartAnnotation] == nil) {
			t.Fatal("incorrect restart")
		}
	}
}
