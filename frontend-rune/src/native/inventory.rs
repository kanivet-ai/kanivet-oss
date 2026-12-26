use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
);
#[path = "workspace/resources.rs"]
pub mod resources;
pub const POD: Kind = Kind("Pods", "pods", "", "Pod");
pub const KINDS: [Kind; 5] = [
    POD,
    Kind("Deployments", "deployments", "apps", "Deployment"),
    Kind("StatefulSets", "statefulsets", "apps", "StatefulSet"),
    Kind("DaemonSets", "daemonsets", "apps", "DaemonSet"),
    Kind("Services", "services", "", "Service"),
];

pub fn val<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
// The Inspector only needs names and sizes. Never cache Secret payloads,
// stringData, annotations (including last-applied YAML), or managed fields.
pub fn secret_summary(data: Value) -> Value {
    use serde_json::json;
    let m = &data["metadata"];
    let sizes = data["data"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, v)| {
            let encoded = v.as_str().unwrap_or("").trim_end_matches('=');
            json!({"key":key, "size":encoded.len().saturating_mul(3)/4})
        })
        .collect::<Vec<_>>();
    json!({"kind":val(&data,"kind"),"apiVersion":val(&data,"apiVersion"),"type":val(&data,"type"),
        "metadata":{"name":m["name"],"namespace":m["namespace"],"uid":m["uid"],
            "resourceVersion":m["resourceVersion"],"creationTimestamp":m["creationTimestamp"],
            "ownerReferences":m["ownerReferences"]},
        "secretKeys":sizes})
}
pub fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn num(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or_default()
}
pub fn message(v: &Value) -> &str {
    v["messageType"].as_str().unwrap_or_else(|| val(v, "type"))
}
pub fn timestamp(s: &str) -> i64 {
    OffsetDateTime::parse(s, &Rfc3339).map_or(0, |t| t.unix_timestamp())
}
pub fn age(created: i64) -> String {
    age_at(created, OffsetDateTime::now_utc().unix_timestamp())
}
pub fn age_at(created: i64, now: i64) -> String {
    if created == 0 {
        return "—".into();
    }
    let t = (now - created).max(0);
    if t < 60 {
        format!("{t}s")
    } else if t < 3600 {
        format!("{}m", t / 60)
    } else if t < 86400 {
        format!("{}h", t / 3600)
    } else {
        format!("{}d", t / 86400)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Health {
    Good,
    Waiting,
    Problem,
    Done,
}
#[derive(Clone, Debug)]
pub struct PrinterCell {
    pub name: String,
    pub value: String,
    pub date: bool,
}

// The list shows the first waiting reason, including init containers.
// Keep this independent of health, which also considers terminated states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Success,
    Warning,
    Danger,
}
impl BadgeTone {
    fn for_label(label: &str) -> Self {
        let lower = label.to_ascii_lowercase();
        let contains = |terms: &[&str]| terms.iter().any(|t| lower.contains(t));
        if contains(&[
            "pending",
            "not ready",
            "notready",
            "unknown",
            "terminating",
            "uninstalling",
            "cordoned",
            "pressure",
            "networkunavailable",
        ]) {
            Self::Warning
        } else if matches!(
            lower.as_str(),
            "true" | "active" | "bound" | "deployed" | "available" | "healthy" | "synced"
        ) || contains(&["running", "ready", "succeeded", "complete"])
        {
            Self::Success
        } else if contains(&["failed", "error", "crash"]) || lower == "uninstalled" {
            Self::Danger
        } else {
            Self::Neutral
        }
    }
}

fn table_status(v: &Value) -> (Box<str>, BadgeTone) {
    let mut phase = val(v, "phase");
    if phase.is_empty() {
        phase = match list(v, "conditions").iter().find(|c| c["type"] == "Ready") {
            Some(c) if c["status"] == "True" => "Ready",
            Some(_) => "Not Ready",
            None => "-",
        };
    }
    let waiting = list(v, "initContainerStatuses")
        .iter()
        .chain(list(v, "containerStatuses"))
        .filter_map(|c| c["state"]["waiting"]["reason"].as_str())
        .find(|r| !r.is_empty());
    match waiting {
        Some(reason) => (
            format!("{phase} · {reason}").into(),
            BadgeTone::for_label(reason),
        ),
        None => (phase.into(), BadgeTone::for_label(phase)),
    }
}

// ReadyBadge is independent of phase, deletion and the overall row status.
// Keep the raw ready count for sorting and the inspector. A completed
// container counts toward the badge even when its ready flag is false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyBadge {
    Containers(bool),
    Condition(bool),
    Replicas(u64, u64),
    Unknown,
}
impl ReadyBadge {
    fn from_row(v: &Value, kind: Kind) -> Self {
        match kind.1 {
            "pods" => {
                if let Some(statuses) = v["containerStatuses"].as_array() {
                    return Self::Containers(
                        !statuses.is_empty()
                            && statuses.iter().all(|c| {
                                c["ready"] == true
                                    || c["state"]["terminated"]["reason"] == "Completed"
                            }),
                    );
                }
            }
            "deployments" | "statefulsets"
                if ["readyReplicas", "statusReplicas", "replicas"]
                    .iter()
                    .any(|k| v[*k].is_number()) =>
            {
                return Self::Replicas(
                    num(v, "readyReplicas"),
                    v["statusReplicas"]
                        .as_u64()
                        .unwrap_or_else(|| num(v, "replicas")),
                );
            }
            "daemonsets"
                if v["numberReady"].is_number() && v["desiredNumberScheduled"].is_number() =>
            {
                return Self::Replicas(num(v, "numberReady"), num(v, "desiredNumberScheduled"));
            }
            _ => {}
        }
        if let Some(conditions) = v["conditions"].as_array() {
            return Self::Condition(
                conditions
                    .iter()
                    .find(|c| c["type"] == "Ready")
                    .is_some_and(|c| c["status"] == "True"),
            );
        }
        Self::Unknown
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub ns: String,
    pub uid: String,
    pub rv: String,
    pub status: String,
    pub health: Health,
    pub ready: String,
    pub ready_badge: ReadyBadge,
    pub status_badge: (Box<str>, BadgeTone),
    pub cells: Vec<String>,
    pub printer: Box<[PrinterCell]>,
    pub node_meters: Option<Box<resources::NodeMeters>>,
    pub restarts: u64,
    pub node: String,
    pub created: i64,
    pub containers: Vec<String>,
    pub phase: String,
    pub container_ready: Vec<bool>,
    search: String,
    search_status: String,
    search_node: String,
    reasons: Vec<String>,
    previous: Vec<String>,
}
impl Item {
    pub fn set_node_load(&mut self, load: Option<&Value>, error: &str) -> bool {
        let Some(m) = self.node_meters.as_mut() else {
            return false;
        };
        if !m.update(load, error) {
            return false;
        }
        self.refresh_node_cells();
        true
    }
    fn refresh_node_cells(&mut self) {
        if let Some(m) = &self.node_meters {
            for i in resources::LOAD_COLUMNS {
                self.cells[i] = m.text(i);
            }
        }
    }
    fn contains_text(&self, q: &str) -> bool {
        self.search.contains(q)
            || (self.node_meters.is_some()
                && self.cells[resources::LOAD_COLUMNS]
                    .iter()
                    .any(|text| text.contains(q)))
    }

    /// The caller normalizes the query once per list, not once per row.
    pub fn matches_search(&self, query: &str) -> bool {
        let Some((key, raw)) = query.split_once(':') else {
            return self.contains_text(query);
        };
        let value = raw.split(':').next().unwrap_or_default();
        match key {
            "reason" => !value.is_empty() && self.reasons.iter().any(|r| r == raw),
            "previous" => !value.is_empty() && self.previous.iter().any(|r| r == raw),
            "node" => !value.is_empty() && self.search_node.contains(value),
            "namespace" => !value.is_empty() && self.ns.to_lowercase() == value,
            "status" => !value.is_empty() && self.search_status == value,
            "restarts" => {
                value.bytes().all(|b| b.is_ascii_digit())
                    && value.parse::<u64>().is_ok_and(|min| self.restarts >= min)
            }
            _ => self.contains_text(query),
        }
    }

    pub fn from(v: &Value, kind: Kind) -> Self {
        let name = val(v, "name").to_owned();
        let ns = kind.namespace(val(v, "namespace")).to_owned();
        let key = format!("{ns}/{name}");
        let mut node = val(v, "nodeName").to_owned();
        if node.is_empty() {
            node = val(&v["spec"], "nodeName").to_owned();
        }
        let search_node = node.to_lowercase();
        let containers = list(v, "containers")
            .iter()
            .filter_map(|c| c["name"].as_str().or(c.as_str()))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let mut status = val(v, "phase").to_owned();
        let mut health = Health::Waiting;
        let ready;
        if kind == POD {
            let cs = list(v, "containerStatuses");
            let count = cs.iter().filter(|c| c["ready"] == true).count();
            let total = containers.len().max(cs.len());
            ready = if total > 0 {
                format!("{count}/{total}")
            } else {
                "—".into()
            };
            if v["deletionTimestamp"].is_string() {
                status = "Terminating".into()
            } else if status == "Succeeded" {
                health = Health::Done;
            } else if let Some(reason) =
                list(v, "initContainerStatuses")
                    .iter()
                    .chain(cs)
                    .find_map(|c| {
                        let s = &c["state"];
                        s["waiting"]["reason"].as_str().or_else(|| {
                            s["terminated"]["reason"]
                                .as_str()
                                .filter(|r| *r != "Completed")
                        })
                    })
            {
                status = reason.into();
                if !matches!(reason, "PodInitializing" | "ContainerCreating") {
                    health = Health::Problem;
                }
            } else if status == "Running" && total > 0 && count == total {
                health = Health::Good;
            } else if status == "Failed" || status == "Unknown" {
                health = Health::Problem;
            } else if status == "Running" {
                status = "Not ready".into();
            }
        } else if !matches!(
            kind.1,
            "services" | "deployments" | "statefulsets" | "daemonsets" | "replicasets"
        ) {
            (status, health) = resources::status(v, kind);
            ready = String::new();
        } else if kind.1 == "services" {
            status = val(v, "type").into();
            node = val(v, "clusterIP").into();
            ready = "—".into();
            health = Health::Done;
        } else {
            let daemon = kind.1 == "daemonsets";
            let desired = if daemon {
                "desiredNumberScheduled"
            } else {
                "replicas"
            };
            let n = num(
                v,
                if daemon {
                    "numberReady"
                } else {
                    "readyReplicas"
                },
            );
            let total = num(v, desired);
            ready = format!("{n}/{total}");
            if v[desired].is_null() {
                status = "Unknown".into();
            } else if total == 0 {
                status = "Scaled down".into();
                health = Health::Done;
            } else if n == total {
                status = "Ready".into();
                health = Health::Good
            } else {
                status = "Progressing".into();
                if n == 0 {
                    health = Health::Problem
                }
            }
        }
        if status.is_empty() {
            status = "Unknown".into();
        }
        // formatStatus uses phase or Ready. A displayed container reason
        // does not change the pod phase or the result of status:running.
        let search_status = if !val(v, "phase").is_empty() {
            val(v, "phase").to_lowercase()
        } else if v["chart"].is_string() && v["status"].is_string() {
            val(v, "status").to_lowercase()
        } else if let Some(c) = list(v, "conditions")
            .iter()
            .find(|c| val(c, "type") == "Ready")
        {
            let state = if val(c, "status") == "True" {
                "ready"
            } else {
                "not ready"
            };
            if v["unschedulable"] == true {
                format!("{state} (cordoned)")
            } else {
                state.into()
            }
        } else {
            "-".into()
        };
        let mut fields = vec![
            name.clone(),
            ns.clone(),
            search_node.clone(),
            search_status.clone(),
        ];
        for field in ["kind", "message", "reason"] {
            if let Some(text) = v[field].as_str() {
                fields.push(text.into())
            }
        }
        let mut reasons = Vec::new();
        let mut previous = Vec::new();
        for cs in list(v, "initContainerStatuses")
            .iter()
            .chain(list(v, "containerStatuses"))
        {
            if let Some(r) = cs["state"]["waiting"]["reason"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| cs["state"]["terminated"]["reason"].as_str())
            {
                reasons.push(r.to_lowercase());
                fields.push(r.into());
                fields.push(format!("reason:{r}"));
            }
            if let Some(r) = cs["previousReason"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| cs["lastState"]["terminated"]["reason"].as_str())
            {
                previous.push(r.to_lowercase());
                fields.push(format!("previous:{r}"));
            }
            if cs["ready"] == false {
                fields.push("not ready".into());
            }
        }
        for field in ["labels", "annotations"] {
            // Last-applied annotations may contain the entire Secret.
            if kind.1 == "secrets" && field == "annotations" {
                continue;
            }
            if let Some(map) = v[field].as_object() {
                for (key, value) in map {
                    fields.push(format!(
                        "{key}={}",
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string())
                    ));
                }
            }
        }
        let mut cells = resources::cells(v, kind);
        // Only these CRDs have typed watch routes. Metadata-only catalog rows,
        // Secret items and ConfigMaps never retain additional object fields.
        let printer = if kind.2 == "gateway.networking.k8s.io" {
            list(v, "printerColumns")
                .iter()
                .filter_map(|column| {
                    let name = val(column, "name");
                    let value = val(column, "value");
                    if name.is_empty() || name.len() > 128 || value.len() > 4096 {
                        return None;
                    }
                    if let Some(i) = resources::schema(kind)
                        .iter()
                        .position(|(title, _)| name.eq_ignore_ascii_case(title))
                        && let Some(s) = cells.get_mut(i)
                    {
                        *s = value.to_owned();
                    }
                    Some(PrinterCell {
                        name: name.into(),
                        value: value.into(),
                        date: val(column, "type").eq_ignore_ascii_case("date"),
                    })
                })
                .take(48)
                .collect()
        } else {
            Box::default()
        };
        let node_meters = (kind.1 == "nodes").then(|| Box::new(resources::NodeMeters::from(v)));
        fields.extend(
            cells
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    node_meters.is_none() || !resources::LOAD_COLUMNS.contains(index)
                })
                .map(|(_, text)| text.clone()),
        );
        let search = fields.join("\n").to_lowercase();
        Self {
            phase: val(v, "phase").to_owned(),
            container_ready: containers
                .iter()
                .map(|name| {
                    list(v, "containerStatuses")
                        .iter()
                        .find(|c| val(c, "name") == name)
                        .is_some_and(|c| c["ready"] == true)
                })
                .collect(),
            key,
            cells,
            printer,
            node_meters,
            name,
            ns,
            uid: val(v, "uid").into(),
            rv: val(v, "resourceVersion").into(),
            status,
            health,
            ready,
            ready_badge: ReadyBadge::from_row(v, kind),
            status_badge: if matches!(
                kind.1,
                "pods" | "deployments" | "statefulsets" | "daemonsets"
            ) {
                table_status(v)
            } else {
                (Box::default(), BadgeTone::Neutral)
            },
            restarts: num(v, "restarts"),
            node,
            created: timestamp(val(v, "creationTimestamp")),
            containers,
            search,
            search_status,
            search_node,
            reasons,
            previous,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Name,
    Namespace,
    Containers,
    Status,
    Ready,
    Restarts,
    Node,
    Age,
    Field(usize),
}
#[derive(Default)]
pub struct Inventory {
    // Request scope, independent of the optional topic on nested stream
    // messages. Empty for all namespaces and for cluster-scoped resources.
    pub(crate) namespace: String,
    pub rows: HashMap<String, Item>,
    pub visible: std::sync::Arc<Vec<String>>,
    pub live: bool,
    pub note: String,
    // Keep clocks scoped to the subscription, including split panes. A
    // partial batch cannot make an earlier complete snapshot fresh again.
    pub sync_started: Option<Instant>,
    pub last_sync: Option<Instant>,
    // Retry clears the current result count, but keeps the prior snapshot on
    // screen until the replacement subscription starts delivering its list.
    pub awaiting_replacement: bool,
    epoch: u64,
    seen: HashSet<String>,
    changed: HashSet<String>,
}
impl Inventory {
    pub fn arrange(&mut self, query: &str, problems: bool, sort: Sort, desc: bool) {
        let q = query.trim().to_ascii_lowercase();
        let mut matching: Vec<&Item> = self
            .rows
            .values()
            .filter(|item| {
                (!problems || matches!(item.health, Health::Problem | Health::Waiting))
                    && item.contains_text(&q)
            })
            .collect();
        matching.sort_unstable_by(|a, b| {
            let result = match sort {
                Sort::Name => a.name.cmp(&b.name),
                Sort::Namespace => a.ns.cmp(&b.ns),
                Sort::Containers => a.containers.cmp(&b.containers),
                Sort::Status => a.status.cmp(&b.status),
                Sort::Ready => a
                    .ready
                    .split('/')
                    .next()
                    .and_then(|n| n.parse::<u64>().ok())
                    .cmp(
                        &b.ready
                            .split('/')
                            .next()
                            .and_then(|n| n.parse::<u64>().ok()),
                    ),
                Sort::Restarts => a.restarts.cmp(&b.restarts),
                Sort::Node => a.node.cmp(&b.node),
                Sort::Field(index)
                    if resources::LOAD_COLUMNS.contains(&index)
                        && a.node_meters.is_some()
                        && b.node_meters.is_some() =>
                {
                    let usage = |item: &Item| {
                        item.node_meters
                            .as_ref()
                            .and_then(|m| m.percent(index))
                            .unwrap_or(-1.)
                    };
                    usage(a).total_cmp(&usage(b))
                }
                Sort::Field(index) => {
                    let x = a.cells.get(index);
                    let y = b.cells.get(index);
                    match (
                        x.and_then(|v| v.parse::<u64>().ok()),
                        y.and_then(|v| v.parse::<u64>().ok()),
                    ) {
                        (Some(n), Some(m)) => n.cmp(&m),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        _ => x.cmp(&y),
                    }
                }
                Sort::Age => b.created.cmp(&a.created),
            }
            .then(a.key.cmp(&b.key));
            if desc { result.reverse() } else { result }
        });
        self.visible =
            std::sync::Arc::new(matching.into_iter().map(|item| item.key.clone()).collect());
    }
    pub fn stale(&mut self, reason: &str) {
        self.live = false;
        self.awaiting_replacement = false;
        self.sync_started = None;
        self.note = reason.into();
        self.epoch = 0;
        self.seen.clear();
        self.changed.clear();
    }
    fn apply(&mut self, v: &Value, kind: Kind, action: &str, listing: bool) {
        if val(v, "name").is_empty()
            || (!self.namespace.is_empty() && val(v, "namespace") != self.namespace)
        {
            return;
        }
        let mut row = Item::from(v, kind);
        if listing {
            self.seen.insert(row.key.clone());
            if self.changed.contains(&row.key) {
                return;
            }
        } else if self.epoch > 0 {
            self.changed.insert(row.key.clone());
        }
        if let Some(prev) = self.rows.get(&row.key) {
            let same = prev.uid.is_empty() || row.uid.is_empty() || prev.uid == row.uid;
            if !same && action == "deleted" {
                return;
            }
            if same
                && let (Ok(old), Ok(new)) = (prev.rv.parse::<u128>(), row.rv.parse::<u128>())
                && new < old
            {
                return;
            }
            if !row.uid.is_empty()
                && row.uid == prev.uid
                && !v["load"].is_object()
                && let (Some(next), Some(old)) = (&mut row.node_meters, &prev.node_meters)
            {
                next.inherit(old);
                row.refresh_node_cells();
            }
        }
        if action == "deleted" {
            self.rows.remove(&row.key);
        } else {
            self.rows.insert(row.key.clone(), row);
        }
    }
    pub fn receive(&mut self, v: &Value, kind: Kind, topic: &str) {
        if let Some(actual) = v["topic"].as_str()
            && actual != topic
        {
            return;
        }
        let epoch = num(v, "epoch");
        match message(v) {
            "batch" => {
                for event in list(v, "events") {
                    self.receive(event, kind, topic)
                }
            }
            "bulk_list" => {
                self.awaiting_replacement = false;
                self.sync_started.get_or_insert_with(Instant::now);
                if epoch != self.epoch {
                    self.seen.clear();
                    self.changed.clear();
                    self.epoch = epoch;
                }
                for row in list(v, "items") {
                    self.apply(row, kind, "added", true)
                }
                self.live = false;
                self.note = format!("Loading {} rows…", self.seen.len());
            }
            "sync_complete" => {
                if v["failed"] == true || epoch == 0 {
                    self.stale(
                        v["error"]
                            .as_str()
                            .unwrap_or("List unavailable. Check cluster access."),
                    );
                } else if (epoch != self.epoch && self.epoch != 0)
                    || num(v, "itemCount") > self.seen.len() as u64
                {
                    self.stale("Incomplete list · refresh to retry");
                } else {
                    self.rows
                        .retain(|key, _| self.seen.contains(key) || self.changed.contains(key));
                    self.stale("");
                    self.live = true;
                    self.last_sync = Some(Instant::now());
                }
            }
            "topic_status" if v["state"] == "failing" => {
                self.stale(v["error"].as_str().unwrap_or("Watch interrupted"))
            }
            "error" | "cluster_error" => self.stale(
                v["message"]
                    .as_str()
                    .or(v["error"].as_str())
                    .unwrap_or("Connection failed"),
            ),
            _ => {
                let action = val(v, "action").to_ascii_lowercase();
                if matches!(action.as_str(), "added" | "modified" | "deleted") {
                    self.apply(&v["item"], kind, &action, false)
                }
            }
        }
    }
}
