//! Unified GitOps report. Pin reviewed Flux sources and dependents independently.
use super::*;
use std::time::Instant;

// frontend/src/components/icons/FluxIcon.tsx.
pub static ICON: rune::Icon = rune::Icon {
    name: "kanivet-flux",
    view: 24.,
    body: r###"<g fill="none">
<path d="M4.5 12a7.5 7.5 0 0 1 12.8-5.3" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
<path d="M17.6 3.6v3.4h-3.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
<path d="M19.5 12a7.5 7.5 0 0 1-12.8 5.3" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
<path d="M6.4 20.4V17h3.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
<circle cx="12" cy="12" r="1.8" fill="currentColor" /></g>"###,
};

pub fn key(t: &Value) -> String {
    format!(
        "{}/{}/{}",
        val(t, "kind"),
        val(t, "namespace"),
        val(t, "name")
    )
}
pub fn source(kind: &str) -> bool {
    matches!(
        kind,
        "GitRepository" | "OCIRepository" | "HelmRepository" | "Bucket"
    )
}
fn valid(t: &Value) -> bool {
    [
        "kind",
        "namespace",
        "name",
        "uid",
        "apiVersion",
        "resourceVersion",
    ]
    .into_iter()
    .all(|k| !val(t, k).is_empty())
}
pub fn owner(data: &Value) -> Option<Value> {
    let m = &data["metadata"];
    let l = &m["labels"];
    let a = &m["annotations"];
    for (kind, group) in [
        ("HelmRelease", "helm.toolkit.fluxcd.io"),
        ("Kustomization", "kustomize.toolkit.fluxcd.io"),
    ] {
        let name = val(l, &format!("{group}/name"));
        if !name.is_empty() {
            let ns = val(l, &format!("{group}/namespace"));
            if data["kind"] == kind && m["name"] == name && m["namespace"] == ns {
                return None;
            }
            return Some(json!({"kind":kind,"name":name,"namespace":ns}));
        }
    }
    let tracking = val(a, "argocd.argoproj.io/tracking-id")
        .split(':')
        .next()?
        .trim();
    let instance = if tracking.is_empty() {
        val(a, "argocd.argoproj.io/instance").trim()
    } else {
        tracking
    };
    let (ns, name) = instance.split_once('_').unwrap_or(("", instance));
    if name.is_empty()
        || (data["kind"] == "Application"
            && m["name"] == name
            && (ns.is_empty() || m["namespace"] == ns))
    {
        return None;
    }
    Some(json!({"kind":"Application","namespace":ns,"name":name}))
}
#[derive(Default)]
pub struct State {
    pub tool: String,
    pub kind: String,
    pub health: String,
    pub query: TextEdit,
    pub review: Option<Value>,
    pub feedback: String,
    pub embedded: bool,
    pub show_all: bool,
    pub poll: Option<u64>,
    pub refreshed: Option<Instant>,
    pending_owner: Option<Value>,
}
impl State {
    pub fn matches(&self, t: &Value, q: &str) -> bool {
        (self.tool.is_empty() || t["tool"] == self.tool)
            && (self.kind.is_empty()
                || t["kind"] == self.kind
                || (self.kind == "sources" && source(val(t, "kind"))))
            && (q.is_empty()
                || ["name", "namespace", "kind", "source", "revision", "detail"]
                    .into_iter()
                    .any(|k| val(t, k).to_lowercase().contains(q)))
    }
}
impl Panel {
    pub fn gitops_path(&self) -> String {
        let mut path = format!("workspace/gitops?cluster={}", enc(&self.cluster));
        if !self.target.is_null() {
            for k in ["kind", "namespace", "name", "uid"] {
                path.push_str(&format!("&{k}={}", enc(val(&self.target, k))))
            }
        }
        path
    }
    fn gitops_request(&self, action: &str, id: &Value) -> Option<Value> {
        if self.page != GitOps
            || !valid(id)
            || !matches!(action, "resume" | "suspend" | "reconcile")
            || id["kind"] == "Application"
        {
            return None;
        }
        let k = key(id);
        let (obj, sr, src, suspended) = if self.target.is_null() {
            if self.data["identities"][&k] != *id {
                return None;
            }
            let obj = list(&self.data, "items")
                .iter()
                .find(|t| key(t) == k && t["tool"] == "flux")?;
            let sr = &self.data["sources"][&k];
            let si = &self.data["identities"][key(sr)];
            (
                obj,
                sr,
                si,
                list(&self.data, "items")
                    .iter()
                    .any(|t| key(t) == key(sr) && t["suspended"] == true),
            )
        } else {
            if self.target != *id || self.data["identity"] != *id {
                return None;
            }
            (
                &self.data["object"],
                &self.data["object"]["sourceRef"],
                &self.data["sourceIdentity"],
                self.data["sourceSuspended"] == true,
            )
        };
        if (obj["suspended"] == true) != (action == "resume") {
            return None;
        }
        let mut req = json!({"action":action,"target":id,"cluster":self.cluster,"confirmed":true});
        if action == "reconcile" && source(val(sr, "kind")) {
            if suspended || !valid(src) || key(sr) != key(src) {
                return None;
            }
            req["source"] = src.clone()
        }
        Some(req)
    }
}
impl Workspace {
    pub fn gitops_owner(&mut self, owner: Value) {
        self.open_panel(GitOps);
        if self.panel.page != GitOps {
            return;
        }
        self.panel.gitops.pending_owner = Some(owner);
        if self.demo {
            self.gitops_resolve_owner()
        }
    }
    fn gitops_resolve_owner(&mut self) {
        let f = &mut self.panel;
        let Some(mut item) = f.gitops.pending_owner.take() else {
            return;
        };
        if item["namespace"] == "" && item["kind"] == "Application" {
            item["namespace"] = f.data["argoNamespace"].clone()
        }
        let id = f.data["identities"][key(&item)].clone();
        if !valid(&id) {
            f.error = format!(
                "Could not find {} in this context. Check the owner and list permissions.",
                key(&item)
            );
            return;
        }
        self.gitops_open(id)
    }
    pub fn gitops_open(&mut self, id: Value) {
        let f = &mut self.panel;
        if !(f.page == GitOps || (f.page == Argo && f.gitops.embedded))
            || f.pending.is_some()
            || f.gitops.review.is_some()
            || f.argo.review.is_some()
        {
            return;
        }
        if !id.is_null() && !valid(&id) {
            f.error = "Missing resource identity. Refresh GitOps.".into();
            return;
        }
        f.gitops.poll = None;
        f.argo = Default::default();
        f.section.clear();
        f.gitops.feedback.clear();
        f.gitops.show_all = false;
        f.gitops.embedded = id["kind"] == "Application";
        f.page = if f.gitops.embedded { Argo } else { GitOps };
        f.target = id;
        f.data = Value::Null;
        self.panel_load()
    }
    pub fn gitops_tool(&mut self, tool: &str) {
        if self.panel.pending.is_some() {
            return;
        }
        self.gitops_open(Value::Null);
        let f = &mut self.panel;
        if f.page != GitOps {
            return;
        }
        f.gitops.kind.clear();
        f.gitops.health.clear();
        f.gitops.tool = tool.to_owned();
    }
    pub fn gitops_argo(&mut self) {
        let f = &mut self.panel;
        if f.page != GitOps || f.pending.is_some() || f.gitops.review.is_some() {
            return;
        }
        f.page = Argo;
        f.argo = Default::default();
        f.gitops.poll = None;
        f.gitops.embedded = true;
        f.target = Value::Null;
        f.data = Value::Null;
        f.section.clear();
        self.panel_load()
    }
    pub fn gitops_review(&mut self, action: &str, id: &Value) {
        let f = &mut self.panel;
        if f.pending.is_some() || f.page != GitOps || f.gitops.review.is_some() {
            return;
        }
        f.error.clear();
        f.gitops.feedback.clear();
        f.gitops.poll = None;
        f.gitops.review = f.gitops_request(action, id);
        if f.gitops.review.is_none() {
            f.error="Refresh this object and verify its source is accessible and active before proceeding.".into()
        }
    }
    pub fn gitops_commit(&mut self) {
        let f = &mut self.panel;
        if f.pending.is_some() || f.page != GitOps {
            return;
        }
        let Some(q) = f.gitops.review.clone() else {
            return;
        };
        if f.gitops_request(val(&q, "action"), &q["target"]).as_ref() != Some(&q)
            || self.desk.current().cluster != f.cluster
        {
            f.gitops.review = None;
            f.error = "Selection changed. Reopen GitOps and review again.".into();
            return;
        }
        let path = format!("workspace/gitops?cluster={}", enc(&f.cluster));
        self.dispatch(Stage::Commit, path, Some(q))
    }
    pub fn gitops_result(&mut self, stage: Stage, res: Response, background: bool) {
        let f = &mut self.panel;
        if f.page != GitOps
            || f.cluster != self.desk.current().cluster
            || (background && (f.pending.is_some() || f.gitops.review.is_some()))
        {
            return;
        }
        if stage == Stage::Commit {
            let Some(q) = f.gitops.review.take() else {
                return;
            };
            match res {
                Ok(v) if v["accepted"] == true => {
                    f.gitops.feedback =
                        format!("Requested {} for {}.", val(&q, "action"), key(&q["target"]));
                    self.panel_load();
                }
                Ok(_) => f.error = "No confirmation received. Refresh before retrying.".into(),
                Err(e) => f.error = e,
            }
            return;
        }
        match res {
            Err(e) => {
                f.error = if background {
                    format!("Last refresh failed. {e}")
                } else {
                    e
                }
            }
            Ok(v) => {
                if !f.target.is_null() {
                    let id = &v["identity"];
                    if !valid(id)
                        || id["uid"] != f.target["uid"]
                        || key(id) != key(&f.target)
                        || key(&v["object"]) != key(id)
                    {
                        f.error = "The Flux object changed. Reopen it from GitOps.".into();
                        return;
                    }
                    f.target = id.clone()
                }
                if !background || f.error.starts_with("Last refresh failed.") {
                    f.error.clear()
                }
                f.data = v;
                if f.target.is_null() {
                    self.gitops_resolve_owner()
                }
            }
        }
    }
    pub fn poll_gitops(&mut self) {
        let f = &mut self.panel;
        if self.demo
            || f.page != GitOps
            || f.pending.is_some()
            || f.gitops.review.is_some()
            || f.gitops.poll.is_some()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || f.cluster != self.desk.current().cluster
            || f.gitops
                .refreshed
                .is_some_and(|t| t.elapsed().as_secs() < 8)
        {
            return;
        }
        self.operation_id += 1;
        f.gitops.poll = Some(self.operation_id);
        f.gitops.refreshed = Some(Instant::now());
        self.desk
            .send(Request::Operation(self.operation_id, f.gitops_path(), None))
    }
}
pub(super) fn demo(f: &Panel) -> Value {
    let src = json!({"apiVersion":"source.toolkit.fluxcd.io/v1","kind":"GitRepository","name":"repo","namespace":"shop","uid":"repo-id","resourceVersion":"23"});
    let id = json!({"apiVersion":"kustomize.toolkit.fluxcd.io/v1","kind":"Kustomization","name":"checkout","namespace":"shop","uid":"checkout-id","resourceVersion":"24"});
    if f.target.is_null() {
        return json!({"fluxInstalled":true,"items":[
 {"kind":"Kustomization","name":"checkout","namespace":"shop","tool":"flux","health":"Failing","detail":"BuildFailed","source":"GitRepository/repo","suspended":false},
 {"kind":"GitRepository","name":"repo","namespace":"shop","tool":"flux","health":"Healthy","detail":"Succeeded","revision":"main@sha1:fixture","suspended":false}],
 "identities":{(key(&src)):src,(key(&id)):id},"sources":{(key(&id)):src}});
    }
    let mut obj = f.target.clone();
    obj["suspended"] = json!(false);
    if obj["kind"] == "Kustomization" {
        obj["sourceRef"] = src.clone();
        obj["status"] = json!("Failed");
        obj["message"] = json!("Build failed");
        return json!({"identity":id,"sourceIdentity":src,"object":obj});
    }
    obj["status"] = json!("Ready");
    json!({"identity":src,"object":obj})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    fn report() -> rune::Runtime<Workspace> {
        let mut rt = setup("pods");
        input(&mut rt, "tree-search", "GitOps");
        click(&mut rt, "GitOps");
        assert_eq!(rt.state.panel.page, GitOps);
        rt
    }
    #[test]
    fn flux_status_filters_and_source_drilldown_preserve_selection() {
        let mut rt = report();
        click(&mut rt, "gitops-tab-flux");
        click(&mut rt, "gitops-kind-sources");
        assert!(rt.find("gitops-open-GitRepository/shop/repo").is_some());
        assert!(rt.find("gitops-open-Kustomization/shop/checkout").is_none());
        click(&mut rt, "gitops-kind-");
        click(&mut rt, "gitops-health-Failing");
        assert!(rt.find("gitops-open-GitRepository/shop/repo").is_none());
        input(&mut rt, "gitops-search", "REPO");
        click(&mut rt, "gitops-open-Kustomization/shop/checkout");
        click(&mut rt, "gitops-source");
        assert_eq!(rt.state.panel.target["kind"], "GitRepository");
        click(&mut rt, "gitops-back");
        assert_eq!(rt.state.panel.gitops.query.text, "REPO");
        assert_eq!(rt.state.panel.gitops.health, "Failing");
        click(&mut rt, "gitops-tab-argocd");
        assert_eq!(rt.state.panel.page, Argo);
        click(&mut rt, "gitops-tab-");
        assert_eq!(rt.state.panel.page, GitOps);
    }
    #[test]
    fn review_binds_both_targets_and_rejects_replaced_source() {
        let mut rt = report();
        click(&mut rt, "gitops-open-Kustomization/shop/checkout");
        click(&mut rt, "gitops-reconcile-Kustomization/shop/checkout");
        let req = rt.state.panel.gitops.review.as_ref().unwrap();
        assert_eq!(req["target"]["uid"], "checkout-id");
        assert_eq!(req["source"]["uid"], "repo-id");
        assert_eq!(req["cluster"], "demo-west");
        click(&mut rt, "gitops-cancel");
        assert!(rt.state.panel.gitops.review.is_none());
        click(&mut rt, "gitops-reconcile-Kustomization/shop/checkout");
        rt.update(|s, _| s.panel.data["sourceIdentity"]["uid"] = json!("new-repo"));
        settle(&mut rt);
        click(&mut rt, "gitops-confirm");
        assert!(rt.state.panel.error.contains("changed"));
        assert!(rt.state.panel.pending.is_none());
    }
    #[test]
    fn owner_uses_flux_then_argo_tracking_and_never_helm_instance_labels() {
        let mut d = json!({"metadata":{"labels":{"app.kubernetes.io/instance":"ignore-me"}}});
        assert!(owner(&d).is_none());
        d["metadata"]["annotations"] =
            json!({"argocd.argoproj.io/tracking-id":"shop_checkout:apps/Deployment:shop/api"});
        assert_eq!(key(&owner(&d).unwrap()), "Application/shop/checkout");
        d["metadata"]["labels"] = json!({"kustomize.toolkit.fluxcd.io/name":"checkout","kustomize.toolkit.fluxcd.io/namespace":"shop"});
        let target = owner(&d).unwrap();
        assert_eq!(key(&target), "Kustomization/shop/checkout");
        let mut rt = setup("pods");
        rt.update(|s, _| s.gitops_owner(target.clone()));
        settle(&mut rt);
        assert_eq!(rt.state.panel.target["uid"], "checkout-id");
        d["metadata"]["labels"]["helm.toolkit.fluxcd.io/name"] = json!("chart");
        assert_eq!(owner(&d).unwrap()["kind"], "HelmRelease");
    }
    #[test]
    fn list_review_and_disabled_source_actions() {
        let mut rt = report();
        click(&mut rt, "gitops-reconcile-Kustomization/shop/checkout");
        assert_eq!(
            rt.state.panel.gitops.review.as_ref().unwrap()["source"]["resourceVersion"],
            "23"
        );
        click(&mut rt, "gitops-cancel");
        rt.update(|s, _| s.panel.data["items"][1]["suspended"] = json!(true));
        settle(&mut rt);
        assert!(
            rt.find("gitops-reconcile-GitRepository/shop/repo")
                .is_none()
        );
        click(&mut rt, "gitops-reconcile-Kustomization/shop/checkout");
        assert!(rt.state.panel.gitops.review.is_none());
        click(&mut rt, "gitops-resume-GitRepository/shop/repo");
        assert!(rt.state.panel.gitops.review.as_ref().unwrap()["source"].is_null());
    }
}
