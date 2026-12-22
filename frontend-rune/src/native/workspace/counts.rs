//! Sidebar state belongs to the cluster tab, not a list, namespace or split.
use super::*;
use engine::{Request, Response, enc};
use inventory::{list, val};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
    time::Instant,
};

static DEFAULTS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("sidebar.json")).unwrap());
pub const CATEGORIES: [(&str, &str); 6] = [
    ("workloads", "Workloads"),
    ("networking", "Networking"),
    ("config", "Config"),
    ("storage", "Storage"),
    ("rbac", "Access Control"),
    ("cluster", "Cluster"),
];

#[derive(Default)]
struct Fetch {
    pending: Option<(u64, u64)>,
    retry: Option<Instant>,
    attempts: usize,
}
pub struct Sidebar {
    pub expanded: BTreeSet<&'static str>,
    epoch: Option<u64>,
    revision: u64,
    requests: BTreeMap<&'static str, Fetch>,
    values: BTreeMap<(String, String), (u64, Option<u64>)>,
    extra: BTreeMap<&'static str, Vec<Value>>,
}
impl Default for Sidebar {
    fn default() -> Self {
        Self {
            expanded: BTreeSet::from(["workloads"]),
            epoch: None,
            revision: 0,
            requests: BTreeMap::new(),
            values: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }
}
impl Sidebar {
    pub fn entries(&self, cat: &str) -> impl Iterator<Item = &Value> {
        list(&DEFAULTS, cat)
            .iter()
            .chain(self.extra.get(cat).into_iter().flatten())
    }
    pub fn suspend(&mut self) {
        self.epoch = None;
        self.requests.clear();
    }
    pub fn refresh(&mut self) {
        self.requests.clear();
    }
    pub fn result(&mut self, id: u64, res: &Response) -> bool {
        let Some((&cat, req)) = self
            .requests
            .iter_mut()
            .find(|(_, r)| r.pending.is_some_and(|(key, _)| key == id))
        else {
            return false;
        };
        let (_, started) = req.pending.take().unwrap();
        let data = res.as_ref().ok().and_then(|v| v["resources"].as_array());
        if data.is_none_or(|rows| rows.iter().any(|r| r["countPending"] == true)) {
            const RETRY: [u64; 6] = [2, 5, 10, 20, 30, 60];
            req.retry = Some(Instant::now() + Duration::from_secs(RETRY[req.attempts.min(5)]));
            req.attempts += 1;
        }
        if let Some(rows) = data {
            let mut extra = Vec::new();
            for r in rows {
                let name = val(r, "name");
                if name.is_empty() {
                    continue;
                }
                if !list(&DEFAULTS, cat).iter().any(|d| d["name"] == name) {
                    extra.push(r.clone())
                }
                let key = (val(r, "group").to_owned(), name.to_owned());
                // A later stream event wins even if a slow HTTP response arrives last.
                if self.values.get(&key).is_some_and(|(seq, _)| *seq > started) {
                    continue;
                }
                let n = r["count"].as_u64();
                if n.is_some() || r["countPending"] != true {
                    self.values.insert(key, (started, n));
                }
            }
            self.extra.insert(cat, extra);
        }
        true
    }
    pub fn event(&mut self, epoch: u64, cluster: &str, res: Response) {
        if self.epoch != Some(epoch) {
            return;
        }
        let Ok(payload) = res else {
            self.refresh();
            return;
        };
        let topic = format!("counts:{cluster}");
        let correct = |v: &Value| v["topic"].as_str().is_none_or(|s| s == topic);
        if !correct(&payload) {
            return;
        }
        for e in payload["events"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&payload))
        {
            if e["channel"] != "counts" || !correct(e) {
                continue;
            }
            if let Some(n) = e["count"].as_u64() {
                self.revision += 1;
                self.values.insert(
                    (val(e, "group").into(), val(e, "resource").into()),
                    (self.revision, Some(n)),
                );
            }
        }
    }
}
impl Workspace {
    pub fn toggle_category(&mut self, cat: &'static str) {
        let groups = &mut self.grid.sidebar.expanded;
        if !groups.remove(cat) {
            groups.insert(cat);
        }
        self.sync_counts()
    }
    pub fn sync_counts(&mut self) {
        if self.demo || self.desk.tx.is_none() || !self.desk.ready {
            return;
        }
        let cluster = &self.desk.current().cluster;
        let side = &mut self.grid.sidebar;
        if cluster.is_empty() {
            return;
        }
        if side.epoch.is_none() {
            self.operation_id += 1;
            side.epoch = Some(self.operation_id);
            self.desk
                .send(Request::Counts(Some((self.operation_id, cluster.clone()))));
        }
        let query = self.query.text.trim().to_ascii_lowercase();
        let now = Instant::now();
        let integrations = [
            ("argocd", "Argo CD"),
            ("cnpg", "CloudNativePG"),
            ("flux", "Flux CD"),
            ("crossplane", "Crossplane"),
        ];
        for (cat, title) in CATEGORIES.into_iter().chain(integrations) {
            if !matches!(cat, "argocd" | "cnpg" | "flux" | "crossplane")
                && !side.expanded.contains(cat)
                && (query.is_empty()
                    || !side.entries(cat).any(|r| {
                        format!("{title} {}", val(r, "name"))
                            .to_ascii_lowercase()
                            .contains(&query)
                    }))
            {
                side.requests.remove(cat);
                continue;
            }
            if let Some(req) = side.requests.get(cat)
                && req.retry.is_none_or(|at| at > now)
            {
                continue;
            }
            let req = side.requests.entry(cat).or_default();
            self.operation_id += 1;
            req.pending = Some((self.operation_id, side.revision));
            req.retry = None;
            self.desk.send(Request::Operation(
                self.operation_id,
                format!("resources/list?cluster={}&category={cat}", enc(cluster)),
                None,
            ));
        }
    }
    pub fn count(&self, group: &str, name: &str) -> Option<u64> {
        if self.demo {
            return fixture::count(name);
        }
        // A namespaced list never describes the total for this cluster.
        for d in std::iter::once(&self.desk).chain(self.grid.lists.values()) {
            let t = d.current();
            if d.inventory.live
                && t.kind.namespace(&t.ns).is_empty()
                && t.kind.1 == name
                && t.kind.2 == group
                && t.cluster == self.desk.current().cluster
            {
                return Some(d.inventory.rows.len() as u64);
            }
        }
        self.grid
            .sidebar
            .values
            .get(&(group.into(), name.into()))
            .and_then(|(_, n)| *n)
    }
}
