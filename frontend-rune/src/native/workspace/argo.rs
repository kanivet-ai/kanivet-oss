//! Per-panel Argo CD state. Never persist manifests, review targets or replies.
use super::*;
use rune_kit::diff::{DiffMode, DiffState, FileDiff};
use std::collections::{BTreeMap, BTreeSet};
#[path = "argo_stats.rs"]
pub mod stats;

// From frontend/src/components/icons/ArgoIcon.tsx.
pub static ICON: rune::Icon = rune::Icon {
    name: "kanivet-argo",
    view: 24.,
    body: r###"<path
      d="M12 2.2c-.32 0-.63.08-.9.24L3.43 6.92a1.8 1.8 0 0 0-.9 1.56v7.04c0 .64.34 1.24.9 1.56l7.67 4.48c.27.16.58.24.9.24s.63-.08.9-.24l7.67-4.48c.56-.32.9-.92.9-1.56V8.48c0-.64-.34-1.24-.9-1.56L12.9 2.44a1.8 1.8 0 0 0-.9-.24z"
      stroke="currentColor"
      stroke-width="1.6"
      fill="none"
    />
    <circle cx="12" cy="12" r="3.2" stroke="currentColor" stroke-width="1.6" fill="none" />
    <path d="M12 5.5v3.3M12 15.2v3.3M5.7 8.7l2.9 1.7M15.4 13.6l2.9 1.7M5.7 15.3l2.9-1.7M15.4 10.4l2.9-1.7" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
  "###,
};

#[path = "argo_topology.rs"]
pub mod topology;

#[derive(Default)]
pub struct State {
    pub stats: Option<stats::Stats>,
    pub pinned: Vec<Value>,
    pub focus_uid: String,
    pub preview: bool,
    pub row_menu: Option<(Value, f32, f32)>,
    pub poll: Option<u64>,
    pub refreshed: Option<std::time::Instant>,
    pub stale: bool,
    pub sync: BTreeSet<String>,
    pub health: BTreeSet<String>,
    pub projects: BTreeSet<String>,
    pub collapsed: BTreeSet<String>,
    pub selected: BTreeSet<String>,
    pub grouping: usize,
    pub sort: String,
    pub descending: bool,
    pub project_menu: bool,
    pub group_menu: bool,
    pub review: Option<Review>,
    pub feedback: String,
    pub differences: Value,
    pub diff: DiffState,
    pub file: usize,
    pub graph: topology::Graph,
}

#[derive(Default)]
pub struct Review {
    pub action: String,
    pub targets: Vec<Value>,
    pub completed: usize,
    pub prune: bool,
    pub force: bool,
    pub replace: bool,
    pub dry_run: bool,
    pub hooks: bool,
    pub revision: TextEdit,
    pub history: Option<i64>,
    pub resources: BTreeSet<usize>,
}

pub const GROUPS: [(&str, &str); 6] = [
    ("health", "Health"),
    ("syncStatus", "Sync"),
    ("project", "Project"),
    ("destNamespace", "Destination"),
    ("name", "Name"),
    ("", "None"),
];
pub fn key(t: &Value) -> String {
    format!("{}/{}", val(t, "namespace"), val(t, "name"))
}
pub fn toggle(set: &mut BTreeSet<String>, k: &str) {
    if !set.remove(k) {
        set.insert(k.to_owned());
    }
}
pub fn status<'a>(t: &'a Value, k: &str) -> &'a str {
    let v = val(t, k);
    if v.is_empty() { "Unknown" } else { v }
}
fn rank(k: &str, v: &str) -> usize {
    let values: &[&str] = match k {
        "health" => &[
            "Degraded",
            "Missing",
            "Progressing",
            "Suspended",
            "Healthy",
            "Unknown",
        ],
        "syncStatus" => &["OutOfSync", "Synced", "Unknown"],
        _ => &[],
    };
    values.iter().position(|x| *x == v).unwrap_or(values.len())
}
impl State {
    pub fn select_file(&mut self, idx: usize) {
        let Some(item) = list(&self.differences, "items").get(idx) else {
            return;
        };
        self.file = idx;
        self.diff = DiffState::new(vec![FileDiff::from_texts(
            "Application.yaml",
            val(item, "live"),
            val(item, "target"),
        )]);
        self.diff.set_mode(DiffMode::Split);
        self.diff.set_gaps_expanded(true);
    }
}
impl Panel {
    pub fn argo_groups(&self) -> Vec<(String, Vec<&Value>)> {
        let a = &self.argo;
        let q = self.filter.text.trim().to_lowercase();
        let k = GROUPS[a.grouping].0;
        let sort = if a.sort.is_empty() { "name" } else { &a.sort };
        let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
        for row in list(&self.data, "items") {
            if !q.is_empty()
                && ![
                    "name",
                    "namespace",
                    "project",
                    "destNamespace",
                    "repoUrl",
                    "destName",
                    "destServer",
                ]
                .iter()
                .any(|key| val(row, key).to_lowercase().contains(&q))
            {
                continue;
            }
            if (!a.sync.is_empty() && !a.sync.contains(status(row, "syncStatus")))
                || (!a.health.is_empty() && !a.health.contains(status(row, "health")))
                || (!a.projects.is_empty() && !a.projects.contains(val(row, "project")))
            {
                continue;
            }
            let group = if k.is_empty() { "" } else { status(row, k) };
            groups.entry(group.to_string()).or_default().push(row);
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(name, _)| rank(k, name));
        for (_, rows) in &mut groups {
            rows.sort_by(|x, y| {
                let cmp = val(x, sort)
                    .cmp(val(y, sort))
                    .then_with(|| val(x, "name").cmp(val(y, "name")))
                    .then_with(|| val(x, "namespace").cmp(val(y, "namespace")));
                if a.descending { cmp.reverse() } else { cmp }
            });
        }
        groups
    }
    pub fn argo_target(&self, row: &Value) -> Value {
        json!({"cluster":self.cluster,"namespace":row["namespace"],"name":row["name"],"uid":row["uid"],"resourceVersion":row["resourceVersion"]})
    }
    pub fn argo_request(&self) -> (String, Option<Value>) {
        let path = format!("workspace/argo?cluster={}", enc(&self.cluster));
        if self.target.is_null() {
            return (path, None);
        }
        if self.section == "diff" {
            return (
                path,
                Some(json!({"action":"diff","target":self.argo_target(&self.target)})),
            );
        }
        (
            format!(
                "{path}&namespace={}&name={}&uid={}",
                enc(self.ns()),
                enc(self.name()),
                enc(val(&self.target, "uid"))
            ),
            None,
        )
    }
    pub fn argo_commit_payload(&self) -> Option<Value> {
        let r = self.argo.review.as_ref()?;
        let t = r.targets.get(r.completed)?;
        if val(t, "cluster") != self.cluster
            || val(t, "uid").is_empty()
            || val(t, "resourceVersion").is_empty()
        {
            return None;
        }
        let current = if self.target.is_null() {
            list(&self.data, "items")
                .iter()
                .find(|row| row["uid"] == t["uid"])?
        } else {
            &self.target
        };
        if self.argo_target(current) != *t {
            return None;
        }
        let mut refs = vec![];
        for idx in &r.resources {
            let item = list(current, "resources").get(*idx)?;
            refs.push(json!({"group":item["group"],"kind":item["kind"],"namespace":item["namespace"],"name":item["name"]}));
        }
        Some(
            json!({"action":r.action,"target":t,"confirmed":true,"historyId":r.history,
            "options":{"prune":r.prune,"force":r.force,"dryRun":r.dry_run,"replace":r.replace,"strategy":if r.hooks{"hook"}else{"apply"},
                "revision":r.revision.text.trim(),"resources":refs}}),
        )
    }
}
impl Workspace {
    // Keep filters, selection and focus in place during the ten-second poll.
    // An inspect, review or explicit reload invalidates the background token.
    pub fn poll_argo(&mut self) {
        if (self.panel.page == Argo && self.panel.section == "topology")
            || (self.panel.page == Catalog && self.panel.argo.graph.trace.is_some())
        {
            self.poll_application_tree(false);
            return;
        }
        if self.panel.page == Overview {
            self.poll_argo_overview();
            return;
        }
        let f = &mut self.panel;
        if self.demo
            || f.page != Argo
            || !f.target.is_null()
            || f.pending.is_some()
            || f.argo.poll.is_some()
            || f.argo.review.is_some()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.current().cluster != f.cluster
            || f.argo
                .refreshed
                .is_some_and(|start| start.elapsed().as_secs() < 10)
        {
            return;
        }
        self.operation_id += 1;
        f.argo.poll = Some(self.operation_id);
        f.argo.refreshed = Some(std::time::Instant::now());
        self.desk.send(Request::Operation(
            self.operation_id,
            f.argo_request().0,
            None,
        ));
    }

    pub fn argo_background_result(&mut self, res: Response) {
        if self.panel.argo.graph.pending_request() {
            self.receive_application_tree(res);
            return;
        }
        let f = &mut self.panel;
        f.argo.poll = None;
        if f.pending.is_some()
            || f.argo.review.is_some()
            || !f.target.is_null()
            || self.desk.current().cluster != f.cluster
        {
            return;
        }
        if res.as_ref().is_err()
            || res
                .as_ref()
                .is_ok_and(|v| list(v, "items").is_empty() && !list(&f.data, "items").is_empty())
        {
            f.argo.stale = true;
            return;
        }
        self.argo_response(Stage::Read, res);
    }

    pub fn argo_open(&mut self, t: Value) {
        if self.panel.pending.is_some() || self.panel.argo.review.is_some() {
            return;
        }
        self.panel.target = t;
        self.panel.argo.preview = false;
        self.panel.argo.graph = Default::default();
        self.panel.section.clear();
        self.panel.second = TextEdit::default();
        self.panel.argo.differences = Value::Null;
        self.panel.argo.diff = DiffState::default();
        self.panel.argo.feedback.clear();
        self.panel_load();
    }
    pub fn argo_review(&mut self, action: &str, prune: bool, history: Option<i64>) {
        let f = &self.panel;
        if f.page != Argo || f.pending.is_some() || f.argo.review.is_some() {
            return;
        }
        let targets = if !f.target.is_null() {
            vec![f.argo_target(&f.target)]
        } else {
            f.argo_groups()
                .into_iter()
                .filter(|(k, _)| !f.argo.collapsed.contains(k))
                .flat_map(|(_, rows)| rows)
                .filter(|row| f.argo.selected.contains(val(row, "uid")))
                .map(|r| f.argo_target(r))
                .collect()
        };
        self.begin_argo_review(action, prune, history, targets);
    }
    pub(crate) fn begin_argo_review(
        &mut self,
        action: &str,
        prune: bool,
        history: Option<i64>,
        targets: Vec<Value>,
    ) {
        if targets.is_empty() {
            return;
        }
        self.panel.error.clear();
        self.panel.argo.poll = None;
        self.panel.argo.feedback.clear();
        self.panel.argo.review = Some(Review {
            action: action.into(),
            targets,
            prune,
            history,
            ..Default::default()
        });
    }
    pub fn argo_commit(&mut self) {
        if self.panel.page != Argo || self.panel.pending.is_some() {
            return;
        }
        let Some(payload) = self.panel.argo_commit_payload() else {
            self.panel.error =
                "Application changed. Refresh and review the selection again.".into();
            self.panel.argo.review = None;
            return;
        };
        self.dispatch(
            Stage::Commit,
            format!("workspace/argo?cluster={}", enc(&self.panel.cluster)),
            Some(payload),
        );
    }
    pub fn argo_response(&mut self, stage: Stage, res: Response) {
        let f = &mut self.panel;
        let result = match res {
            Err(message) => {
                if let Some(review) = f.argo.review.take() {
                    let current = &review.targets[review.completed];
                    f.error = format!(
                        "{} of {} requests accepted. {} · {message}",
                        review.completed,
                        review.targets.len(),
                        key(current)
                    );
                    f.argo.selected.clear();
                } else {
                    f.error = message;
                }
                return;
            }
            Ok(v) => v,
        };
        if stage == Stage::Commit {
            let Some(r) = f.argo.review.as_mut() else {
                return;
            };
            if result["accepted"] != true {
                f.error = "Argo CD did not confirm the request. Refresh before retrying.".into();
                f.argo.review = None;
                return;
            }
            r.completed += 1;
            if r.completed < r.targets.len() {
                self.argo_commit();
                return;
            }
            f.argo.feedback = format!(
                "Argo CD accepted {} {} request(s). Refresh to check progress.",
                r.completed, r.action
            );
            f.argo.review = None;
            f.argo.selected.clear();
            f.section.clear();
            self.panel_load();
        } else if f.target.is_null() {
            f.argo.stale = false;
            f.argo.pinned.retain(|pin| {
                pin["cluster"] == f.cluster
                    && list(&result, "items")
                        .iter()
                        .any(|t| t["uid"] == pin["uid"] && key(t) == key(pin))
            });
            f.argo
                .selected
                .retain(|uid| list(&result, "items").iter().any(|t| t["uid"] == *uid));
            f.data = result;
        } else if f.section == "diff" {
            f.argo.differences = result;
            f.argo.select_file(0);
        } else if result["uid"] == f.target["uid"] && key(&result) == key(&f.target) {
            f.target = result;
        } else {
            f.error = "The application changed. Reopen it from Apps Overview.".into()
        }
    }
}

pub(super) fn demo(f: &Panel) -> Value {
    if f.section == "diff" {
        return json!({"items":[{"kind":"Deployment","namespace":"shop","name":"checkout","live":"spec:\n  replicas: 1\n","target":"spec:\n  replicas: 2\n"}]});
    }
    let items = json!({"installed":true,"items":[
        {"name":"checkout","namespace":"argocd","kind":"Application","uid":"checkout-id","resourceVersion":"1","destNamespace":"shop","destName":"in-cluster","project":"store","repoUrl":"https://example.invalid/shop.git","path":"deploy","revision":"abcdef1234567","syncStatus":"OutOfSync","health":"Degraded","resources":[{"name":"checkout","kind":"Deployment","namespace":"shop","group":"apps","status":"OutOfSync","health.status":"Degraded"}],"history":[{"id":1,"revision":"abc100"},{"id":2,"revision":"abcdef1234567"}]},
        {"name":"metrics","namespace":"argocd","kind":"Application","uid":"metrics-id","resourceVersion":"2","destNamespace":"monitoring","project":"telemetry","syncStatus":"Synced","health":"Healthy"}
    ]});
    if f.target.is_null() {
        items
    } else {
        f.target.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    fn apps() -> rune::Runtime<Workspace> {
        let mut rt = setup("pods");
        input(&mut rt, "tree-search", "Apps Overview");
        click(&mut rt, "Apps Overview");
        assert_eq!(rt.state.panel.page, Argo);
        rt
    }
    #[test]
    fn polling_keeps_last_known_rows_and_ignores_late_results_after_drilldown() {
        let mut rt = apps();
        let s = &mut rt.state;
        let (sender, receiver) = std::sync::mpsc::channel();
        s.desk.tx = Some(sender);
        s.demo = false;
        s.panel.argo.refreshed = None;
        s.poll_argo();
        let Request::Operation(id, path, None) = receiver.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(path, "workspace/argo?cluster=demo%2Dwest");
        s.panel_response(id, Ok(json!({"items":[]})));
        assert!(s.panel.argo.stale);
        assert_eq!(list(&s.panel.data, "items").len(), 2);
        s.panel.argo.refreshed = None;
        s.poll_argo();
        let id = s.panel.argo.poll.unwrap();
        s.argo_open(s.panel.data["items"][0].clone());
        s.panel_response(id, Ok(json!({"items":[]})));
        assert_eq!(s.panel.name(), "checkout");
        assert!(s.panel.pending.is_some());
        assert_eq!(list(&s.panel.data, "items").len(), 2);
    }

    #[test]
    fn list_groups_filter_sort_and_limit_actions_to_visible_selection() {
        let mut rt = apps();
        let groups = rt.state.panel.argo_groups();
        assert_eq!(groups[0].0, "Degraded");
        click(&mut rt, "argo-all");
        click(&mut rt, "argo-filter-Degraded");
        assert!(rt.find("argo-open-argocd/metrics").is_none());
        click(&mut rt, "argo-bulk-prune");
        let review = rt.state.panel.argo.review.as_ref().unwrap();
        assert_eq!(review.targets.len(), 1);
        assert!(review.prune);
        assert_eq!(review.targets[0]["name"], "checkout");
        click(&mut rt, "argo-cancel");
        click(&mut rt, "argo-filter-Total");
        click(&mut rt, "argo-collapse-Healthy");
        click(&mut rt, "argo-bulk-refresh");
        assert_eq!(
            rt.state.panel.argo.review.as_ref().unwrap().targets.len(),
            1
        );
        click(&mut rt, "argo-cancel");
        click(&mut rt, "argo-clear");
        click(&mut rt, "argo-grouping");
        click(&mut rt, "argo-by-5");
        click(&mut rt, "argo-sort-name");
        assert_eq!(rt.state.panel.argo_groups()[0].1[0]["name"], "metrics");
        click(&mut rt, "argo-projects");
        click(&mut rt, "argo-project-store");
        assert!(rt.find("argo-open-argocd/metrics").is_none());
        click(&mut rt, "argo-clear-projects");
        input(&mut rt, "argo-search", "SHOP.GIT");
        assert_eq!(rt.state.panel.argo_groups()[0].1.len(), 1);
    }
    #[test]
    fn read_only_demo_drilldown_diff_rollback_and_sync_scope() {
        let mut rt = apps();
        click(&mut rt, "argo-open-argocd/checkout");
        click(&mut rt, "argo-tab-Resources");
        input(&mut rt, "argo-resource-search", "deploy");
        click(&mut rt, "argo-tab-Diff");
        assert!(rt.find("argo-live-target").is_some());
        click(&mut rt, "argo-tab-History");
        click(&mut rt, "argo-rollback-1");
        assert_eq!(
            rt.state.panel.argo_commit_payload().unwrap()["historyId"],
            1
        );
        click(&mut rt, "argo-cancel");
        click(&mut rt, "argo-sync");
        click(&mut rt, "argo-hooks");
        click(&mut rt, "argo-option-dry-run");
        click(&mut rt, "argo-scope-0");
        input(&mut rt, "argo-revision", "v2");
        let body = rt.state.panel.argo_commit_payload().unwrap();
        assert_eq!(body["target"]["cluster"], "demo-west");
        assert_eq!(body["target"]["namespace"], "argocd");
        assert_eq!(body["options"]["resources"][0]["kind"], "Deployment");
        assert_eq!(body["options"]["revision"], "v2");
        assert_eq!(body["options"]["strategy"], "hook");
        assert_eq!(body["options"]["dryRun"], true);
        click(&mut rt, "argo-confirm");
        assert!(rt.state.panel.error.contains("Offline demo"));
        assert!(rt.state.panel.pending.is_none());
        click(&mut rt, "argo-cancel");
        click(&mut rt, "argo-back");
        assert!(rt.state.panel.target.is_null());
    }
    #[test]
    fn a_replaced_or_changed_application_cannot_receive_a_confirmed_operation() {
        let mut rt = apps();
        click(&mut rt, "argo-open-argocd/checkout");
        click(&mut rt, "argo-hard-refresh");
        rt.update(|s, _| s.panel.target["resourceVersion"] = json!("newer"));
        settle(&mut rt);
        assert!(rt.state.panel.argo_commit_payload().is_none());
        click(&mut rt, "argo-confirm");
        assert!(rt.state.panel.error.contains("changed"));
        assert!(rt.state.panel.argo.review.is_none());
        rt.state.argo_response(
            Stage::Read,
            Ok(json!({"uid":"new","namespace":"argocd","name":"checkout"})),
        );
        assert!(rt.state.panel.error.contains("changed"));
        assert_eq!(rt.state.panel.target["uid"], "checkout-id");
    }
}
