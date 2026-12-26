//! Per-cluster inspector links. Keep the underlying list, stream and selection
//! independent. Persist only validated references, never responses.
use super::*;
use engine::{Request, Response, enc};
use inventory::val;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub kind: String,
    pub api: String,
    pub name: String,
    pub namespace: String,
    pub uid: String,
}

#[path = "inspector_history.rs"]
pub(super) mod history;
#[path = "inspector_host.rs"]
pub(super) mod host;
#[path = "inspector_network.rs"]
pub(super) mod network;
#[path = "inspector_reads.rs"]
pub(super) mod reads;
#[path = "inspector_series.rs"]
pub(super) mod series;
#[path = "inspector_templates.rs"]
pub(super) mod templates;

const RBAC_API: &str = "rbac.authorization.k8s.io/v1";

impl Link {
    pub fn core(kind: &str, name: &str, ns: &str) -> Self {
        Self {
            kind: kind.into(),
            api: "v1".into(),
            name: name.into(),
            namespace: ns.into(),
            uid: String::new(),
        }
    }
    pub fn owner(v: &Value, ns: &str) -> Option<Self> {
        let link = Self {
            kind: val(v, "kind").into(),
            name: val(v, "name").into(),
            api: val(v, "apiVersion").into(),
            uid: val(v, "uid").into(),
            namespace: ns.into(),
        };
        link.valid().then_some(link)
    }
    pub fn rbac(kind: &str, name: &str, ns: &str) -> Option<Self> {
        let link = Self {
            api: RBAC_API.into(),
            ..Self::core(kind, name, ns)
        };
        link.valid().then_some(link)
    }
    fn dns(x: &str) -> bool {
        !x.is_empty()
            && x.len() <= 253
            && x.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            })
    }
    pub(super) fn valid(&self) -> bool {
        let kind_ok = match self.api.as_str() {
            "v1" if self.namespace.is_empty() => matches!(self.kind.as_str(), "Namespace" | "Node"),
            "v1" => matches!(
                self.kind.as_str(),
                "ServiceAccount" | "Pod" | "Service" | "ConfigMap" | "PersistentVolumeClaim"
            ),
            // Changes can link a controller revision or the GitOps source of
            // a rollout. These use the read-only, linked resource inspector.
            "apps/v1" if self.kind == "ControllerRevision" => !self.namespace.is_empty(),
            "apps/v1" => matches!(
                self.kind.as_str(),
                "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet"
            ),
            "argoproj.io/v1alpha1" => self.kind == "Application" && !self.namespace.is_empty(),
            "kustomize.toolkit.fluxcd.io/v1" => {
                self.kind == "Kustomization" && !self.namespace.is_empty()
            }
            RBAC_API if self.namespace.is_empty() => {
                matches!(self.kind.as_str(), "ClusterRole" | "ClusterRoleBinding")
            }
            RBAC_API => matches!(self.kind.as_str(), "Role" | "RoleBinding"),
            "batch/v1" => matches!(self.kind.as_str(), "Job" | "CronJob"),
            "networking.k8s.io/v1" => self.kind == "NetworkPolicy" && !self.namespace.is_empty(),
            _ => false,
        };
        // Built-in RBAC objects often use "system:..." names. Keep the
        // relaxed character set out of the namespace, UID and core paths.
        let name_ok = if self.api == RBAC_API {
            !matches!(self.name.as_str(), "" | "." | "..")
                && self.name.len() <= 253
                && self
                    .name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_' | b':'))
        } else {
            Self::dns(&self.name)
        };
        kind_ok
            && name_ok
            && (self.namespace.is_empty() || Self::dns(&self.namespace))
            && (self.uid.is_empty() || Self::dns(&self.uid))
    }
    fn same(&self, other: &Self) -> bool {
        self.name == other.name
            && self.namespace == other.namespace
            && self.api == other.api
            && self.kind == other.kind
    }
    fn identity(&self) -> Value {
        json!({"kind":self.kind,"name":self.name,"namespace":self.namespace,"apiVersion":self.api,"uid":self.uid})
    }
    fn load(v: &Value) -> Option<Self> {
        let x = Self::owner(v, val(v, "namespace"))?;
        (!x.uid.is_empty()).then_some(x)
    }
    pub(super) fn path(&self, cluster: &str) -> String {
        let (group, version) = self.api.split_once('/').unwrap_or(("_", self.api.as_str()));
        let ns = if self.namespace.is_empty() {
            "_"
        } else {
            &self.namespace
        };
        format!(
            "cluster/resource/{}/{}/{}/{}/{}?cluster={}&fresh=1",
            enc(group),
            enc(version),
            enc(&self.kind),
            enc(ns),
            enc(&self.name),
            enc(cluster)
        )
    }
    pub(super) fn identifies(&self, data: &Value) -> bool {
        let m = &data["metadata"];
        let uid = val(m, "uid");
        val(m, "name") == self.name
            && val(m, "namespace") == self.namespace
            && val(data, "kind") == self.kind
            && val(data, "apiVersion") == self.api
            && !uid.is_empty()
            && (self.uid.is_empty() || self.uid == uid)
    }
    fn accept(&mut self, data: Value) -> Response {
        if !self.identifies(&data) {
            return Err("Resource changed or was replaced. Open the link again.".into());
        }
        self.uid = val(&data["metadata"], "uid").into();
        Ok(data)
    }
}

#[derive(Default)]
pub struct Environment {
    pub filter: TextEdit,
    pub expanded: bool,
}
#[derive(Default)]
pub struct State {
    pub environments: std::collections::BTreeMap<String, Environment>,
    pub reads: reads::Reads,
    pub series: series::Series,
    pub active: Option<Link>,
    pub pins: Vec<Link>,
    pub data: Option<Response>,
    pub pending: Option<u64>,
    pub matrix: Option<Response>,
    pub matrix_pending: Option<u64>,
    pub folds: BTreeSet<String>,
    pub containers: BTreeSet<String>,
    pub permission_query: TextEdit,
    pub role_query: TextEdit,
    pub grant: Option<(String, String)>,
    pub role_rules: bool,
    matrix_key: String,
    subject: String,
    pin_after_load: bool,
}
impl State {
    pub fn snapshot(&self) -> Value {
        json!({"selected":self.active.as_ref().filter(|x|!x.uid.is_empty()).map(Link::identity),
            "pins":self.pins.iter().take(64).map(Link::identity).collect::<Vec<_>>()})
    }
    pub fn restore(&mut self, v: &Value) {
        self.active = Link::load(&v["selected"]);
        self.pins = inventory::list(v, "pins")
            .iter()
            .take(64)
            .filter_map(Link::load)
            .collect();
    }
    pub fn suspend(&mut self) {
        self.reads.clear();
        self.series = Default::default();
        self.pending = None;
        self.data = None;
        self.clear_matrix();
    }
    fn clear_matrix(&mut self) {
        self.matrix_key.clear();
        self.matrix_pending = None;
        self.matrix = None;
        self.grant = None;
    }
    pub fn leave(&mut self) {
        if self.active.take().is_some() {
            self.reads.clear();
            self.series = Default::default();
            self.pending = None;
            self.pin_after_load = false;
            self.data = None;
            self.folds.clear();
            self.subject.clear();
            self.grant = None;
            self.role_rules = false;
        }
    }
    pub fn pin(&mut self) {
        if let Some(active) = &self.active {
            if active.uid.is_empty() {
                self.pin_after_load = true;
                return;
            }
            self.pins.retain(|p| !p.same(active));
            self.pins.insert(0, active.clone());
            self.pins.truncate(64);
        }
    }
}

impl Workspace {
    pub fn follow_link(&mut self, link: Link, pin: bool) {
        if !link.valid() {
            self.notice = Some("The linked resource is not supported.".into());
            return;
        }
        let current = &self.grid.inspection.active;
        if current
            .as_ref()
            .is_some_and(|x| x.same(&link) && (link.uid.is_empty() || x.uid == link.uid))
        {
            if pin {
                self.grid.inspection.pin()
            }
            return;
        }
        self.record();
        self.inspect_link(link, pin);
    }
    pub fn inspect_link(&mut self, link: Link, pin: bool) {
        if !link.valid() {
            return;
        }
        let state = &mut self.grid.inspection;
        state.leave();
        state.active = Some(link);
        state.pin_after_load = pin;
        self.collapsed = false;
        self.refresh_link();
        self.sync_inspection();
    }
    pub fn close_link(&mut self, link: &Link) {
        let state = &mut self.grid.inspection;
        state.pins.retain(|p| p != link);
        if state.active.as_ref() == Some(link) {
            state.leave();
            if self.current_bookmark().is_none()
                && let Some(next) = self.grid.inspection.pins.first().cloned()
            {
                self.inspect_link(next, false)
            }
        }
        self.sync_inspection();
    }
    pub fn refresh_link(&mut self) {
        let Some(link) = self.grid.inspection.active.clone() else {
            return;
        };
        let cluster = self.desk.current().cluster.to_owned();
        if cluster.is_empty() || !link.valid() {
            return;
        }
        self.operation_id += 1;
        let id = self.operation_id;
        self.grid.inspection.data = None;
        self.grid.inspection.reads.clear();
        self.grid.inspection.series = Default::default();
        if link.api == RBAC_API {
            self.grid.inspection.clear_matrix();
        }
        self.grid.inspection.pending = Some(id);
        if self.demo {
            let uid = if link.uid.is_empty() {
                format!("demo-{}", link.name)
            } else {
                link.uid.clone()
            };
            let mut v = json!({"kind":link.kind,"apiVersion":link.api,"metadata":{"name":link.name,"namespace":link.namespace,"uid":uid,"labels":{"kubernetes.io/metadata.name":link.name}}});
            if link.kind == "Namespace" {
                v["status"] = json!({"phase":"Active"})
            }
            if link.kind == "Node" {
                v["status"] = json!({"nodeInfo":{"architecture":"arm64","operatingSystem":"linux","kubeletVersion":"v1.32.0"},"capacity":{"cpu":"4","memory":"16Gi"},"conditions":[{"type":"Ready","status":"True"}]})
            }
            self.inspection_response(id, &Ok(v));
        } else if self.desk.ready {
            self.desk
                .send(Request::Operation(id, link.path(&cluster), None))
        } else {
            self.grid.inspection.suspend()
        }
    }
    pub fn inspection_response(&mut self, id: u64, res: &Response) -> bool {
        if self.receive_inspector_history(id, res)
            || self.receive_network_inspector(id, res)
            || self.receive_inspector_read(id, res)
            || self.receive_inspector_metrics(id, res)
        {
            return true;
        }
        let state = &mut self.grid.inspection;
        if state.pending == Some(id) {
            state.pending = None;
            if let Some(link) = &mut state.active {
                let data = res.clone().and_then(|v| link.accept(v));
                if data.is_ok() && state.pin_after_load {
                    state.pin()
                }
                state.pin_after_load = false;
                state.data = Some(data);
                if state.active.as_ref().is_some_and(|link| {
                    link.api == RBAC_API || link.kind == "Node" || network::supported(&link.kind)
                }) {
                    self.sync_inspection();
                }
            }
            return true;
        }
        if state.matrix_pending == Some(id) {
            state.matrix_pending = None;
            state.matrix = Some(res.clone());
            return true;
        }
        false
    }
    // Route a direct list selection through the same validated identity as a
    // grant link. Never fall through to a background selection under a link.
    pub fn selected_rbac(&self) -> Option<Link> {
        if self.grid.inspection.active.is_some() {
            return None;
        }
        let d = self.inspected();
        let k = d.current().kind;
        if k.2 != "rbac.authorization.k8s.io" {
            return None;
        }
        let item = d.item()?;
        let mut link = Link::rbac(k.3, &item.name, &item.ns)?;
        link.uid = item.uid.clone();
        let v = d.detail.as_ref()?.as_ref().ok()?;
        (!link.uid.is_empty() && link.identifies(v)).then_some(link)
    }
    pub fn service_account(&self) -> Option<Link> {
        if let Some(link) = &self.grid.inspection.active {
            return (link.kind == "ServiceAccount").then(|| link.clone());
        }
        let d = self.inspected();
        if d.current().kind != POD {
            return None;
        }
        let v = d.detail.as_ref()?.as_ref().ok()?;
        let ns = val(&v["metadata"], "namespace");
        if ns.is_empty() {
            return None;
        }
        let acct = ["serviceAccountName", "serviceAccount"]
            .into_iter()
            .map(|k| val(&v["spec"], k))
            .find(|x| !x.is_empty())
            .unwrap_or("default");
        Some(Link::core("ServiceAccount", acct, ns))
    }
    pub fn section_open(&self, key: &str) -> bool {
        match key {
            "permissions" => self.permissions_open,
            "network" => {
                self.grid.inspection.folds.contains(key)
                    != (self.network_inspector_kind() == "NetworkPolicy")
            }
            "metrics" => !self.hidden_metrics.contains(&self.desk.current().cluster),
            _ => {
                self.grid.inspection.folds.contains(key)
                    == matches!(key, "labels" | "annotations" | "role-aggregation")
            }
        }
    }
    pub fn toggle_section(&mut self, key: &str) {
        self.sync_inspection();
        match key {
            "permissions" => self.permissions_open = !self.permissions_open,
            "metrics" => {
                let name = self.desk.current().cluster.clone();
                if !self.hidden_metrics.remove(&name) {
                    self.hidden_metrics.insert(name);
                }
            }
            _ => {
                let folds = &mut self.grid.inspection.folds;
                if !folds.remove(key) {
                    folds.insert(key.to_owned());
                }
                if key == "metadata" {
                    folds.remove("labels");
                    folds.remove("annotations");
                }
                if key == "containers" {
                    self.grid.inspection.containers.clear();
                    self.grid.inspection.environments.clear();
                }
            }
        }
        self.sync_inspection()
    }
    pub fn sync_inspection(&mut self) {
        let subject = if let Some(link) = &self.grid.inspection.active {
            format!("{}:{}:{}", link.kind, link.namespace, link.name)
        } else {
            self.inspected().selected_uid.clone()
        };
        let state = &mut self.grid.inspection;
        if subject != state.subject {
            state.subject = subject;
            state.reads.clear();
            state.series = Default::default();
            state.containers.clear();
            state.environments.clear();
            state.folds.clear();
            state.permission_query = TextEdit::default();
            state.role_query = TextEdit::default();
            state.grant = None;
            state.role_rules = false;
        }
        self.sync_inspector_history();
        self.poll_node_pods();
        self.sync_network_inspector();
        // Linked RBAC matrices load only after the object identity has been
        // checked. A failed or superseded read must not leave the old matrix.
        let target = self
            .service_account()
            .filter(|_| self.permissions_open)
            .or_else(|| {
                self.grid
                    .inspection
                    .active
                    .as_ref()
                    .filter(|link| {
                        link.api == RBAC_API
                            && self.section_open("rbac-matrix")
                            && matches!(self.grid.inspection.data, Some(Ok(_)))
                    })
                    .cloned()
            })
            .or_else(|| {
                self.selected_rbac()
                    .filter(|_| self.section_open("rbac-matrix"))
            });
        let Some(target) = target else {
            self.grid.inspection.clear_matrix();
            return;
        };
        let cluster = &self.desk.current().cluster;
        let key = format!(
            "{cluster}/{}/{}/{}/{}",
            target.kind, target.namespace, target.name, target.uid
        );
        let state = &mut self.grid.inspection;
        if state.matrix_key == key {
            return;
        }
        if !self.demo && !self.desk.ready {
            return;
        }
        state.grant = None;
        state.permission_query = TextEdit::default();
        state.matrix_key = key;
        state.matrix = None;
        state.matrix_pending = None;
        if self.demo {
            state.matrix = Some(Err("Network Error".into()));
            return;
        }
        let ns = enc(&target.namespace);
        let cluster = enc(cluster);
        let name = enc(&target.name);
        let kind = &target.kind;
        let path = match kind.as_str() {
            "ServiceAccount" => format!(
                "rbac/subject?cluster={cluster}&kind={kind}&name={name}&subjectNamespace={ns}&namespace={ns}"
            ),
            "Role" | "ClusterRole" => {
                format!("rbac/role?cluster={cluster}&kind={kind}&name={name}&namespace={ns}")
            }
            "RoleBinding" | "ClusterRoleBinding" => {
                format!("rbac/binding?cluster={cluster}&kind={kind}&name={name}&namespace={ns}")
            }
            _ => return,
        };
        self.operation_id += 1;
        state.matrix_pending = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    #[test]
    fn linked_inspector_preserves_list_history_identity_and_pin() {
        let mut rt = setup("detail");
        let uid = rt.state.inspected().selected_uid.clone();
        let kind = rt.state.inspected().current().kind;
        let pane = rt.state.grid.inspector;
        click(&mut rt, "inspect-namespace");
        let link = rt.state.grid.inspection.active.clone().unwrap();
        assert_eq!((&*link.kind, &*link.name), ("Namespace", "shop"));
        assert_eq!(rt.state.inspected().current().kind, kind);
        assert_eq!(rt.state.inspected().selected_uid, uid);
        assert_eq!(rt.state.grid.inspector, pane);
        rt.update(|s, _| s.grid.inspection.pin());
        click(&mut rt, "inspect-back");
        assert!(rt.state.grid.inspection.active.is_none());
        assert_eq!(rt.state.inspected().selected_uid, uid);
        rt.update(|s, _| s.navigate(true));
        settle(&mut rt);
        assert_eq!(rt.state.grid.inspection.active.as_ref(), Some(&link));
        let snapshot = rt.state.grid.inspection.snapshot();
        assert!(!snapshot.to_string().contains("labels"));
        let mut restored = State::default();
        restored.restore(&snapshot);
        assert_eq!(restored.pins, vec![link.clone()]);
        assert_eq!(restored.active.as_ref(), Some(&link));
        click(&mut rt, "close-detail");
        assert!(rt.state.grid.inspection.pins.is_empty());
        click(&mut rt, "inspect-node");
        assert_eq!(
            rt.state.grid.inspection.active.as_ref().unwrap().kind,
            "Node"
        );
        rt.update(|s, _| assert!(s.key(&rune::KeyEvent::from(Key::Escape))));
        settle(&mut rt);
        assert!(rt.state.grid.inspection.active.is_none());
        assert_eq!(rt.state.inspected().selected_uid, uid);
    }

    #[test]
    fn inspector_folds_permissions_and_container_actions() {
        let mut rt = setup("detail");
        click(&mut rt, "labels");
        assert!(rt.find("labels-0").is_some());
        click(&mut rt, "metadata");
        assert!(rt.find("labels-0").is_none());
        click(&mut rt, "inspect-group-metrics");
        assert!(rt.find("retry-metrics").is_none());
        click(&mut rt, "inspect-group-permissions");
        assert_eq!(rt.state.service_account().unwrap().name, "checkout");
        click(&mut rt, "service-account-link");
        assert_eq!(
            rt.state.grid.inspection.active.as_ref().unwrap().kind,
            "ServiceAccount"
        );
        click(&mut rt, "close-detail");
        if rt.state.section_open("metadata") {
            click(&mut rt, "metadata");
        }
        click(&mut rt, "inspect-group-permissions");
        assert!(rt.find("inspect-image-api").is_none());
        click(&mut rt, "container-api");
        assert!(rt.find("inspect-image-api").is_some());
        assert!(!rt.state.logging());
        click(&mut rt, "container-logs-api");
        assert!(rt.state.logging());
        assert_eq!(rt.state.log_desk().tail.container, "api");
    }

    #[test]
    fn inspector_state_follows_its_cluster_and_never_resumes_a_pending_request() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        s.toggle_section("metrics");
        s.follow_link(Link::core("Namespace", "shop", ""), true);
        let link = s.grid.inspection.active.clone().unwrap();
        s.grid.inspection.matrix_pending = Some(909);
        s.pick(Picker::Cluster);
        s.choose("demo-east");
        assert!(s.grid.inspection.active.is_none());
        assert!(s.grid.inspection.pins.is_empty());
        assert!(s.section_open("metrics"));
        assert!(!s.inspection_response(909, &Err("stale".into())));
        s.switch(0);
        assert_eq!(s.grid.inspection.active.as_ref(), Some(&link));
        assert_eq!(s.grid.inspection.pins, vec![link]);
        assert!(!s.section_open("metrics"));
        assert_eq!(
            s.grid.inspection.data.as_ref().unwrap().as_ref().unwrap()["metadata"]["name"],
            "shop"
        );
        assert!(!s.inspection_response(909, &Err("stale".into())));
    }

    #[test]
    fn inspector_changes_account_without_leaking_permissions() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        s.demo = false;
        s.toggle_section("permissions");
        let before = s.grid.inspection.matrix_pending.unwrap();
        s.inspected_mut().detail.as_mut().unwrap().as_mut().unwrap()["spec"]["serviceAccountName"] =
            json!("another");
        s.sync_inspection();
        let after = s.grid.inspection.matrix_pending.unwrap();
        assert_ne!(before, after);
        assert!(!s.inspection_response(before, &Ok(json!({"rows":["stale"]}))));
        assert!(s.inspection_response(after, &Err("forbidden".into())));
        s.toggle_section("permissions");
        assert!(s.grid.inspection.matrix.is_none());
        assert!(s.grid.inspection.matrix_pending.is_none());
        assert!(!s.inspection_response(after, &Err("stale".into())));
    }

    #[test]
    fn late_results_and_resource_replacement_do_not_retarget_the_inspector() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        s.demo = false;
        s.follow_link(Link::core("Namespace", "shop", ""), true);
        let old = s.grid.inspection.pending.unwrap();
        s.follow_link(Link::core("Node", "worker-03", ""), false);
        let pending = s.grid.inspection.pending.unwrap();
        assert!(!s.inspection_response(old, &Err("stale".into())));
        s.grid.inspection.active.as_mut().unwrap().uid = "uid-old".into();
        assert!(s.inspection_response(pending,&Ok(json!({"apiVersion":"v1","kind":"Node","metadata":{"name":"worker-03","uid":"uid-new"}}))));
        assert!(s.grid.inspection.data.as_ref().unwrap().is_err());
        assert!(s.grid.inspection.pins.is_empty());
        let mut invalid = s.grid.inspection.snapshot();
        invalid["selected"]["name"] = json!("../another");
        invalid["pins"] = json!([{"name":"bad","kind":"Secret","apiVersion":"v1","namespace":"default","uid":"invalid"}]);
        s.grid.inspection.restore(&invalid);
        assert!(s.grid.inspection.active.is_none() && s.grid.inspection.pins.is_empty());
        assert!(!Link::core("ServiceAccount", "../default", "shop").valid());
    }
}
