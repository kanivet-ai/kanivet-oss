package main

import (
	"context"
	"encoding/json"
	"errors"
	"github.com/kanivet/backend/internal/gitops"
	"k8s.io/apimachinery/pkg/apis/meta/v1/unstructured"
	"k8s.io/apimachinery/pkg/runtime"
	"k8s.io/apimachinery/pkg/runtime/schema"
	fake "k8s.io/client-go/dynamic/fake"
	ktesting "k8s.io/client-go/testing"
	"strings"
	"testing"
)

func gitFixture(t *testing.T) (*fake.FakeDynamicClient, *gitops.FluxDetection, fluxRequest) {
	t.Helper()
	det := &gitops.FluxDetection{Installed: true}
	lists := map[schema.GroupVersionResource]string{applicationGVR: "ApplicationList"}
	for _, k := range gitops.KnownFluxKinds {
		if k.Kind != "Kustomization" && k.Kind != "GitRepository" {
			continue
		}
		k.Version = "v1"
		det.Kinds = append(det.Kinds, k)
		lists[k.GVR()] = k.Kind + "List"
	}
	obj := func(kind, api, ns, name string) *unstructured.Unstructured {
		return &unstructured.Unstructured{Object: map[string]any{
			"apiVersion": api, "kind": kind,
			"metadata": map[string]any{"namespace": ns, "name": name, "uid": "fixture-" + name, "resourceVersion": "14"},
		}}
	}
	source := obj("GitRepository", "source.toolkit.fluxcd.io/v1", "sources", "repo")
	dep := obj("Kustomization", "kustomize.toolkit.fluxcd.io/v1", "shop", "checkout")
	dep.Object["spec"] = map[string]any{"sourceRef": map[string]any{"name": "repo", "kind": "GitRepository", "namespace": "sources"}}
	dep.Object["status"] = map[string]any{"conditions": []any{map[string]any{"type": "Ready", "status": "False", "reason": "ReconciliationFailed"}}}
	app := obj("Application", "argoproj.io/v1alpha1", "argocd", "store")
	app.Object["status"] = map[string]any{"sync": map[string]any{"status": "Synced"}, "health": map[string]any{"status": "Healthy"}}
	client := fake.NewSimpleDynamicClientWithCustomListKinds(runtime.NewScheme(), lists, source, dep, app)
	ref := fluxIdentity(source.GetKind(), source)
	return client, det, fluxRequest{Action: "reconcile", Cluster: "local", Confirmed: true, Target: fluxIdentity(dep.GetKind(), dep), Source: &ref}
}

func TestGitOpsUnifiedStatusAndNoCRDs(t *testing.T) {
	ctx := context.Background()
	dyn, det, q := gitFixture(t)
	empty, err := gitops.DetectFlux(ctx, dyn)
	if err != nil || empty.Installed {
		t.Fatalf("detection without CRDs: %v %v", empty, err)
	}
	zero, err := newGitOpsReads(dyn).report(ctx, false, "", empty)
	if err != nil || len(zero["items"].([]gitops.Item)) != 0 || zero["fluxInstalled"] != false || zero["argoInstalled"] != false {
		t.Fatal("empty report")
	}
	reads := newGitOpsReads(dyn)
	report, err := reads.report(ctx, true, "argo", det)
	if err != nil {
		t.Fatal(err)
	}
	rows := report["items"].([]gitops.Item)
	if len(rows) != 3 || rows[0].Health != "Failing" || rows[2].Tool != "argocd" || len(reads.ids) != 3 || reads.ids[q.Target.key()] != q.Target {
		t.Fatalf("wrong status %v, %v", rows, reads.ids)
	}
	if reads.sources[q.Target.key()].Namespace != "sources" {
		t.Fatal("lost cross-namespace source")
	}
	dyn.PrependReactor("list", "gitrepositories", func(ktesting.Action) (bool, runtime.Object, error) { return true, nil, errors.New("mock RBAC denial") })
	partial, err := newGitOpsReads(dyn).report(ctx, true, "", det)
	if err != nil || len(partial["errors"].([]string)) != 1 || len(partial["items"].([]gitops.Item)) != 2 {
		t.Fatal("missing partial status")
	}
}
func TestGitOpsSourceFirstGuardedActions(t *testing.T) {
	ctx := context.Background()
	dyn, det, q := gitFixture(t)
	if err := q.apply(ctx, dyn, det); err != nil {
		t.Fatal(err)
	}
	var stamps []string
	for _, action := range dyn.Actions() {
		if patch, ok := action.(ktesting.PatchAction); ok {
			want := []string{"repo", "checkout"}[len(stamps)]
			if patch.GetName() != want {
				t.Fatal("source must be first")
			}
			var payload struct {
				Metadata struct {
					UID, ResourceVersion string
					Annotations          map[string]string
				}
			}
			if err := json.Unmarshal(patch.GetPatch(), &payload); err != nil {
				t.Fatal(err)
			}
			if payload.Metadata.UID != "fixture-"+want || payload.Metadata.ResourceVersion != "14" {
				t.Fatal("missing precondition")
			}
			stamps = append(stamps, payload.Metadata.Annotations[gitops.ReconcileAnnotation])
		}
	}
	if len(stamps) != 2 || stamps[0] == "" || stamps[0] != stamps[1] {
		t.Fatal("mismatched requests")
	}
	q.Action = "suspend"
	q.Source = nil
	if err := q.apply(ctx, dyn, det); err != nil {
		t.Fatal(err)
	}
	q.Action = "reconcile"
	if err := q.apply(ctx, dyn, det); err == nil {
		t.Fatal("suspended target accepted")
	}
	q.Action = "resume"
	if err := q.apply(ctx, dyn, det); err != nil {
		t.Fatal(err)
	}
}
func TestGitOpsRejectsChangedSourceOrTarget(t *testing.T) {
	for _, change := range []func(*fluxRequest){
		func(q *fluxRequest) { q.Confirmed = false },
		func(q *fluxRequest) { q.Action = "unsupported" },
		func(q *fluxRequest) { q.Target.Version = "old" },
		func(q *fluxRequest) { q.Target.UID = "replaced" },
		func(q *fluxRequest) { q.Source = nil },
		func(q *fluxRequest) { q.Source.Name = "different" },
		func(q *fluxRequest) { q.Source.UID = "different" },
		func(q *fluxRequest) { q.Source.Version = "old" },
	} {
		dyn, det, q := gitFixture(t)
		change(&q)
		if err := q.apply(context.Background(), dyn, det); err == nil {
			t.Fatalf("unexpected success %v", q)
		}
		for _, act := range dyn.Actions() {
			if act.GetVerb() == "patch" {
				t.Fatal("unexpected write")
			}
		}
	}
	dyn, det, q := gitFixture(t)
	dyn.PrependReactor("patch", "kustomizations", func(ktesting.Action) (bool, runtime.Object, error) { return true, nil, errors.New("conflict") })
	if err := q.apply(context.Background(), dyn, det); err == nil || !strings.Contains(err.Error(), "source reconcile requested") {
		t.Fatalf("lost partial result: %v", err)
	}
}
