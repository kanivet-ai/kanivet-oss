//! Ephemeral health results are scoped to a cluster, logical query and request.
//! Only a summary of the recovery GET survives processing.
use crate::{
    Page, TextEdit, Workspace,
    engine::{Request, Response, enc},
    inspection::Link,
    inventory::{list, val},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use time::OffsetDateTime;

#[derive(Default)]
pub struct Slot {
    pub data: Value,
    pub error: String,
    pub waiting: Option<u64>,
    query: String,
    checked: Option<Instant>,
}
#[derive(Default)]
pub struct Case {
    pub id: String,
    pub title: String,
    pub target: Value,
    pub owner: Value,
    pub count: u64,
    pub container: String,
    pub first: i64,
    pub saved: i64,
    pub note: TextEdit,
    pub outcome: String,
    pub baseline: Option<(String, i64)>,
}
#[derive(Default)]
pub struct Shelf {
    pub cases: Vec<Case>,
    pub active: Option<usize>,
}
impl Shelf {
    pub fn selected(&self) -> Option<&Case> {
        self.active.and_then(|n| self.cases.get(n))
    }
}
#[derive(Default)]
pub struct IssueChoice {
    pub target: Value,
    pub container: String,
    pub choosing: bool,
    pub containers: bool,
    pub compare: bool,
    pub logs: Option<(u64, Link, String)>,
}

#[derive(Default)]
pub struct State {
    pub choice: IssueChoice,
    pub cluster: String,
    pub shelves: BTreeMap<String, Shelf>,
    pub slots: BTreeMap<&'static str, Slot>,
    pub profile: String,
    pub show_profiles: bool,
    pub provider: bool,
    pub statuses: BTreeSet<String>,
    pub sections: BTreeSet<String>,
    pub control: Option<String>,
    pub section: String,
    pub scored_only: bool,
    pub resource: Option<Link>,
    pub evidence: Option<bool>,
    pub preview: bool,
    pub watch: Option<i64>,
    detached_note: TextEdit,
    refresh_summary: Option<u64>,
}
impl State {
    pub fn data(&self, key: &str) -> &Value {
        self.slots.get(key).map(|s| &s.data).unwrap_or(&Value::Null)
    }
    pub fn active(&self) -> Option<&Case> {
        self.shelves.get(&self.cluster)?.selected()
    }
    pub fn active_mut(&mut self) -> Option<&mut Case> {
        let shelf = self.shelves.get_mut(&self.cluster)?;
        shelf.cases.get_mut(shelf.active?)
    }
    pub fn note_edit(&mut self) -> &mut TextEdit {
        // A pending editor event can arrive after the case was closed.
        let active = self
            .shelves
            .get_mut(&self.cluster)
            .and_then(|s| s.cases.get_mut(s.active?));
        active
            .map(|case| &mut case.note)
            .unwrap_or(&mut self.detached_note)
    }
    fn scope(&mut self, cluster: &str) {
        if self.cluster != cluster {
            *self = Self {
                cluster: cluster.into(),
                shelves: std::mem::take(&mut self.shelves),
                ..Default::default()
            };
        }
    }
    pub fn clear_evidence(&mut self) {
        self.preview = false;
        self.watch = None;
        self.evidence = None;
        for key in ["events", "changes", "history", "recovery", "warnings"] {
            self.slots.remove(key);
        }
    }
    pub fn select(&mut self, n: Option<usize>) {
        self.clear_evidence();
        let shelf = self.shelves.entry(self.cluster.clone()).or_default();
        shelf.active = n.filter(|&n| n < shelf.cases.len());
    }
    fn remember(&mut self, issue: &Value, target: &Value) {
        if val(target, "name").is_empty() || val(target, "kind").is_empty() {
            return;
        }
        let shelf = self.shelves.entry(self.cluster.clone()).or_default();
        let id = val(issue, "id");
        let index = shelf
            .cases
            .iter()
            .position(|c| c.id == id && c.target == *target)
            .unwrap_or_else(|| {
                let baseline = list(issue, "members")
                    .iter()
                    .find(|m| m["name"] == target["name"] && !val(m, "uid").is_empty())
                    .map(|m| {
                        (
                            val(m, "uid").into(),
                            m["restarts"].as_i64().unwrap_or_default(),
                        )
                    });
                shelf.cases.push(Case {
                    id: id.into(),
                    title: val(issue, "title").into(),
                    owner: issue["resource"].clone(),
                    target: target.clone(),
                    count: issue["count"].as_u64().unwrap_or(1),
                    first: crate::inventory::timestamp(val(issue, "since")),
                    saved: OffsetDateTime::now_utc().unix_timestamp(),
                    baseline,
                    ..Default::default()
                });
                shelf.cases.len() - 1
            });
        self.select(Some(index));
    }
}

pub(super) fn stamp(time: i64) -> String {
    let t = OffsetDateTime::from_unix_timestamp(time).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
fn restarts(obj: &Value) -> i64 {
    let status = &obj["status"];
    list(status, "containerStatuses")
        .iter()
        .chain(list(status, "initContainerStatuses"))
        .map(|c| c["restartCount"].as_i64().unwrap_or(0))
        .sum()
}
fn recovery_state(obj: &Value, c: &mut Case) -> String {
    let status = &obj["status"];
    let meta = &obj["metadata"];
    let uid = val(meta, "uid");
    if val(obj, "kind") != val(&c.target, "kind")
        || val(meta, "name") != val(&c.target, "name")
        || val(meta, "namespace") != val(&c.target, "namespace")
        || uid.is_empty()
        || (!val(&c.target, "uid").is_empty() && c.target["uid"] != uid)
        || c.baseline.as_ref().is_some_and(|(id, _)| id != uid)
    {
        return "Object replaced · establish a new baseline".into();
    }
    if !status.is_object() {
        return "Verification incomplete · no status".into();
    }
    if obj["kind"] == "Pod" {
        let ready = list(status, "conditions")
            .iter()
            .find(|x| x["type"] == "Ready")
            .and_then(|v| v["status"].as_str())
            .unwrap_or("unknown");
        let count = restarts(obj);
        let delta = if list(status, "containerStatuses").is_empty() {
            "No restart baseline".into()
        } else if let Some((_, prior)) = &c.baseline {
            if count < *prior {
                "Restart counter reset".into()
            } else {
                format!("{} additional restarts since baseline", count - prior)
            }
        } else {
            c.baseline = Some((uid.into(), count));
            "Restart baseline established".into()
        };
        return format!("Ready {ready} · {delta}");
    }
    let (Some(observed), Some(generation)) = (
        status["observedGeneration"].as_u64(),
        meta["generation"].as_u64(),
    ) else {
        return "Verification incomplete · no observed generation".into();
    };
    if observed < generation {
        return "Waiting for controller reconciliation".into();
    }
    let ready = status["readyReplicas"]
        .as_u64()
        .or_else(|| status["numberReady"].as_u64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "unknown".into());
    let readiness = obj["spec"]["replicas"]
        .as_u64()
        .or_else(|| status["desiredNumberScheduled"].as_u64())
        .map(|n| format!("{ready}/{n} ready"))
        .unwrap_or_else(|| "readiness unknown".into());
    format!("Controller observed generation {observed} · {readiness}")
}
pub fn resource_link(v: &Value) -> Option<Link> {
    let mut target = v.clone();
    if val(v, "apiVersion").is_empty() {
        target["apiVersion"] = json!(match val(v, "kind") {
            "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" => "apps/v1",
            "Job" | "CronJob" => "batch/v1",
            _ => "v1",
        });
    }
    Link::owner(&target, val(v, "namespace"))
}

impl Workspace {
    pub fn health_case(&mut self, issue: &Value, target: &Value) {
        self.health.scope(&self.desk.current().cluster);
        self.health.remember(issue, target);
    }
    pub fn health_open_cis(&mut self) {
        if self.panel.pending.is_some() {
            return;
        }
        if self.panel.page != Page::Audit {
            self.open_target(Page::Audit, json!({"cis":true}));
        } else {
            self.panel.section = "cis".into();
            self.panel.filter = Default::default();
            self.health_cis(false);
        }
    }
    fn health_fetch(&mut self, key: &'static str, query: String, force: bool, interval: u64) {
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.health.cluster.is_empty()
            || self.desk.current().cluster != self.health.cluster
            || self.manager.context_disabled(&self.health.cluster)
        {
            return;
        }
        let slot = self.health.slots.entry(key).or_default();
        if slot.query != query {
            *slot = Slot {
                query: query.clone(),
                ..Default::default()
            };
        }
        if slot.waiting.is_some()
            || (!force
                && slot
                    .checked
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(interval)))
        {
            return;
        }
        self.operation_id += 1;
        slot.waiting = Some(self.operation_id);
        slot.error.clear();
        let path = if force && matches!(key, "cis" | "summary") {
            format!("{query}&refresh=1")
        } else {
            query
        };
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
    }
    pub fn refresh_issues(&mut self) {
        self.health.scope(&self.desk.current().cluster);
        if self.demo {
            self.notice = Some("Issues refreshed".into());
            return;
        }
        let query = format!(
            "cluster-health/issues?cluster={}",
            enc(&self.health.cluster)
        );
        // Supersede an ordinary poll. Its late response cannot satisfy a force refresh.
        let slot = self.health.slots.entry("summary").or_default();
        if slot.waiting.is_some() && self.health.refresh_summary == slot.waiting {
            return;
        }
        slot.waiting = None;
        self.health_fetch("summary", query, true, 30);
        self.health.refresh_summary = self.health.slots["summary"].waiting;
    }
    pub fn health_cis(&mut self, force: bool) {
        self.health.scope(&self.desk.current().cluster);
        let query = format!(
            "cluster-health/cis?cluster={}&profile={}",
            enc(&self.health.cluster),
            enc(&self.health.profile)
        );
        self.health_fetch("cis", query, force, 120);
    }
    pub fn health_response(&mut self, id: u64, res: &Response) -> bool {
        if self.health.choice.logs.as_ref().is_some_and(|x| x.0 == id) {
            let (_, link, container) = self.health.choice.logs.take().unwrap();
            self.health_logs_result(link, &container, res);
            return true;
        }
        let Some(key) = self
            .health
            .slots
            .iter()
            .find_map(|(&k, v)| (v.waiting == Some(id)).then_some(k))
        else {
            return false;
        };
        if self.desk.current().cluster != self.health.cluster
            || (key == "resource" && self.health_target() != self.health.resource)
        {
            self.health.slots.remove(key);
            return true;
        }
        let mut result = match res {
            Err(e) => Err(e.clone()),
            Ok(obj) if key == "recovery" => self
                .health
                .active_mut()
                .map(|case| Value::String(recovery_state(obj, case)))
                .ok_or_else(|| "No active investigation".to_owned()),
            Ok(obj) if key == "cis" && obj["cluster"] != self.health.cluster => {
                Err("The report belongs to a different cluster.".into())
            }
            Ok(obj) => Ok(obj.clone()),
        };
        let slot = self.health.slots.get_mut(key).unwrap();
        slot.waiting = None;
        slot.checked = Some(Instant::now());
        match &mut result {
            Ok(data) => slot.data = data.take(),
            Err(msg) => slot.error = std::mem::take(msg),
        }
        if self.health.refresh_summary == Some(id) {
            self.health.refresh_summary = None;
            if result.is_ok() {
                if self.panel.page == Page::Issues
                    && self.panel.cluster == self.health.cluster
                    && self.panel.pending.is_none()
                {
                    self.panel.data = slot.data.clone();
                }
                self.notice = Some("Issues refreshed".into());
            } else {
                self.notice = Some("Could not refresh issues.".into());
            }
        }
        true
    }
    pub fn health_target(&self) -> Option<Link> {
        if self.collapsed || self.desk.picker.is_some() || self.grid.inspection.active.is_some() {
            return None;
        }
        let d = self.inspected();
        let item = d.item()?;
        let kind = d.current().kind;
        let metadata = &d.detail.as_ref()?.as_ref().ok()?["metadata"];
        if item.uid.is_empty()
            || metadata["uid"] != item.uid
            || metadata["name"] != item.name
            || val(metadata, "namespace") != item.ns
        {
            return None;
        }
        Some(Link {
            uid: item.uid.clone(),
            name: item.name.clone(),
            namespace: item.ns.clone(),
            api: kind.api_version(),
            kind: kind.3.into(),
        })
    }
    pub fn health_resource(&mut self, force: bool) {
        let Some(link) = self.health_target() else {
            return;
        };
        if self.health.resource.as_ref() != Some(&link) {
            self.health.slots.remove("resource");
            self.health.resource = Some(link.clone());
        }
        let query = format!(
            "cluster-health/resource?cluster={}&kind={}&apiVersion={}&namespace={}&name={}",
            enc(&self.health.cluster),
            enc(&link.kind),
            enc(&link.api),
            enc(&link.namespace),
            enc(&link.name)
        );
        self.health_fetch("resource", query, force, 60)
    }
    pub fn health_evidence(&mut self, first: bool) {
        let Some(c) = self.health.active() else {
            return;
        };
        let cluster = enc(&self.health.cluster);
        let pivot = if first && c.first > 0 {
            c.first
        } else {
            c.saved
        };
        let until = (pivot + 900).min(OffsetDateTime::now_utc().unix_timestamp());
        let window = format!(
            "cluster={cluster}&namespaces={}&since={}&until={}",
            enc(val(&c.target, "namespace")),
            enc(&stamp(pivot - 3600)),
            enc(&stamp(until))
        );
        let name = enc(val(&c.target, "name"));
        let group = val(&c.owner, "apiVersion")
            .split_once('/')
            .unwrap_or(("", "v1"));
        let history = format!(
            "changes/resource?cluster={cluster}&group={}&version={}&kind={}&namespace={}&name={}",
            enc(group.0),
            enc(group.1),
            enc(val(&c.owner, "kind")),
            enc(val(&c.owner, "namespace")),
            enc(val(&c.owner, "name"))
        );
        self.health.evidence = Some(first);
        self.health_fetch(
            "events",
            format!("incidents/timeline?{window}&eventsOnly=true&search={name}&limit=50"),
            true,
            90,
        );
        self.health_fetch(
            "changes",
            format!("changes/feed?{window}&limit=1000"),
            true,
            90,
        );
        self.health_fetch("history", history, true, 90);
    }
    pub fn health_watch(&mut self) {
        if self.health.watch.take().is_some() {
            self.health.slots.remove("recovery");
            self.health.slots.remove("warnings");
        } else {
            self.health.watch = Some(OffsetDateTime::now_utc().unix_timestamp());
            self.poll_health()
        }
    }
    pub fn poll_health(&mut self) {
        if self.demo {
            return;
        }
        let cluster = self.desk.current().cluster.clone();
        self.health.scope(&cluster);
        if self.panel.page != Page::Issues || self.panel.second.text.is_empty() {
            self.health.choice = Default::default();
        }
        if self.panel.page != Page::Issues && self.health.watch.is_some() {
            self.health.watch = None;
            self.health.slots.remove("recovery");
            self.health.slots.remove("warnings");
        }
        if cluster.is_empty()
            || self.desk.picker.is_some()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.manager.context_disabled(&cluster)
        {
            return;
        }
        let cluster = enc(&cluster);
        match self.panel.page {
            Page::Overview => {
                self.health_fetch(
                    "summary",
                    format!("cluster-health/issues?cluster={cluster}"),
                    false,
                    30,
                );
                self.health_fetch(
                    "score",
                    format!("cluster-health/audit?cluster={cluster}"),
                    false,
                    90,
                );
                self.health_cis(false);
            }
            Page::Closed => self.health_resource(false),
            Page::Issues => {
                let Some(start) = self.health.watch else {
                    return;
                };
                let Some(c) = self.health.active() else {
                    return;
                };
                let Some(link) = resource_link(&c.target) else {
                    return;
                };
                let (group, version) = link.api.split_once('/').unwrap_or(("_", &link.api));
                let ns = if link.namespace.is_empty() {
                    "_"
                } else {
                    &link.namespace
                };
                let url = format!(
                    "cluster/resource/{}/{}/{}/{}/{}?cluster={cluster}&fresh=1",
                    enc(group),
                    enc(version),
                    enc(&link.kind),
                    enc(ns),
                    enc(&link.name)
                );
                let alerts = format!(
                    "incidents/timeline?cluster={cluster}&namespaces={}&kinds={}&search={}&since={}&eventsOnly=true&severities=warning,critical&limit=500",
                    enc(&link.namespace),
                    enc(&link.kind),
                    enc(&link.name),
                    enc(&stamp(start))
                );
                self.health_fetch("recovery", url, false, 20);
                self.health_fetch("warnings", alerts, false, 20);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{settle, setup};
    #[test]
    fn recovery_tracks_restarts_uid_and_generation() {
        let mut c = Case {
            target: json!({"kind":"Pod","namespace":"shop","name":"api"}),
            baseline: Some(("abc".into(), 2)),
            ..Default::default()
        };
        let mut pod = json!({"kind":"Pod","metadata":{"uid":"abc","namespace":"shop","name":"api"},"status":{"conditions":[{"type":"Ready","status":"False"}],"containerStatuses":[{"restartCount":2}],"initContainerStatuses":[{"restartCount":3}]}});
        assert_eq!(
            recovery_state(&pod, &mut c),
            "Ready False · 3 additional restarts since baseline"
        );
        c.baseline = Some(("abc".into(), 6));
        assert!(recovery_state(&pod, &mut c).contains("counter reset"));
        pod["metadata"]["uid"] = json!("new");
        assert!(recovery_state(&pod, &mut c).starts_with("Object replaced"));
        c.target["kind"] = json!("Deployment");
        c.baseline = None;
        pod["kind"] = json!("Deployment");
        pod["metadata"]["generation"] = json!(7);
        pod["status"]["observedGeneration"] = json!(6);
        assert!(recovery_state(&pod, &mut c).starts_with("Waiting for controller"));
        pod["spec"] = json!({"replicas":3});
        pod["status"]["observedGeneration"] = json!(7);
        pod["status"]["readyReplicas"] = json!(2);
        assert!(recovery_state(&pod, &mut c).ends_with("2/3 ready"));
    }
    #[test]
    fn health_results_require_the_same_cluster_and_request() {
        let mut s = Workspace::default();
        crate::fixture::open(&mut s, "pods", true);
        s.health.scope("demo-west");
        s.health.slots.entry("cis").or_default().waiting = Some(20);
        assert!(!s.health_response(19, &Ok(json!({"cluster":"demo-west","score":32}))));
        assert!(s.health_response(20, &Ok(json!({"cluster":"demo-east","score":100}))));
        assert!(s.health.data("cis").is_null());
        assert!(!s.health.slots["cis"].error.is_empty());
        s.health.slots.entry("cis").or_default().waiting = Some(21);
        s.health.scope("demo-east");
        assert!(!s.health_response(21, &Ok(json!({"cluster":"demo-west","score":99}))));
        assert!(s.health.data("cis").is_null());
        assert_eq!(s.operation_id, 0);
    }
    #[test]
    fn resource_health_is_bound_to_the_inspected_uid() {
        let mut rt = setup("detail");
        rt.update(|s,_|{
            s.health.scope("demo-west");
            let item=s.inspected().item().unwrap().clone();
            let d=s.inspected_mut().detail.as_mut().unwrap().as_mut().unwrap();
            d["metadata"]["uid"]=json!(item.uid);
            d["metadata"]["name"]=json!(item.name);
            d["metadata"]["namespace"]=json!(item.ns);
            s.health_resource(false);
            assert!(s.health.resource.is_some());
            s.health.slots.entry("resource").or_default().waiting=Some(43);
            s.panel_response(43,Ok(json!({"issues":[{"title":"Container restarted","id":"issue"}],"findings":[{"checkId":"check","message":"Missing limits"}],"checks":[{"id":"check","title":"Limits"}]})));
        });
        settle(&mut rt);
        assert!(rt.find("inspect-group-health").is_some());
        rt.update(|s, _| {
            let d = s.inspected_mut().detail.as_mut().unwrap().as_mut().unwrap();
            d["metadata"]["uid"] = json!("replacement");
        });
        settle(&mut rt);
        assert!(rt.find("inspect-group-health").is_none());
    }
}
