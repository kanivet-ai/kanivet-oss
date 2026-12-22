//! Go-to data is scoped to the active graph. Never retain a search payload or
//! put a query, results or an unverified resource in the saved session.
use super::*;

#[derive(Default)]
pub struct PickerState {
    pub open: bool,
    pub active: usize,
    pub namespaces: Vec<String>,
    pub remote: Vec<Value>,
    pub failed: bool,
    pub term: String,
    pub due: Option<f64>,
    pub waiting: Option<(u64, Id, String)>,
}
impl PickerState {
    fn schedule(&mut self, term: &str, clock: f64, online: bool) -> bool {
        if term == self.term {
            return false;
        }
        self.reset();
        self.open = true;
        self.term = term.to_owned();
        if online && term.chars().count() >= 2 {
            self.due = Some(clock + 0.160)
        }
        true
    }
    pub fn searching(&self) -> bool {
        self.due.is_some() || self.waiting.is_some()
    }
    pub fn reset(&mut self) {
        *self = Self {
            namespaces: std::mem::take(&mut self.namespaces),
            ..Self::default()
        };
    }
}

fn indexed_resource(r: &Value, cluster: &str) -> Option<Value> {
    let ns = val(r, "namespace");
    let name = val(r, "name");
    let kind = val(r, "kind");
    let group = val(r, "group");
    let version = match val(r, "version") {
        "" => "v1",
        v => v,
    };
    let expected = match kind {
        "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" => "apps",
        "Job" | "CronJob" => "batch",
        "Pod" | "Service" | "ConfigMap" | "Secret" | "ServiceAccount" | "PersistentVolumeClaim" => {
            ""
        }
        "Ingress" | "NetworkPolicy" => "networking.k8s.io",
        "HTTPRoute" | "Gateway" => "gateway.networking.k8s.io",
        "HorizontalPodAutoscaler" => "autoscaling",
        "PodDisruptionBudget" => "policy",
        _ => return None,
    };
    if !r.is_object()
        || r["cluster"] != cluster
        || cluster.is_empty()
        || !dns(ns)
        || ns.len() > 63
        || ns.contains('.')
        || !dns(name)
        || group != expected
        || !version.starts_with('v')
        || version.len() > 32
        || !version.bytes().all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(
        json!({"cluster":cluster,"kind":kind,"name":name,"namespace":ns,"group":group,"version":version}),
    )
}

fn results(v: &Value, cluster: &str) -> Vec<Value> {
    let mut seen = BTreeSet::new();
    list(v, "results")
        .iter()
        .take(40)
        .filter_map(|hit| indexed_resource(&hit["resource"], cluster))
        .filter(|r| seen.insert(format!("{}/{}/{}", r["kind"], r["namespace"], r["name"])))
        .take(12)
        .collect()
}

impl Workspace {
    pub fn graph_search_begin(&mut self) {
        if !self.graph_search_scope() {
            return;
        }
        self.panel.graph.menu = false;
        let f = &mut self.panel;
        let picker = &mut f.graph.picker;
        picker.reset();
        picker.open = true;
        picker.namespaces = self.desk.namespaces.clone();
        if picker.namespaces.is_empty() {
            picker.namespaces.extend(
                list(&f.data, "namespaces")
                    .iter()
                    .map(|n| val(n, "namespace").to_owned()),
            );
        }
        if !f.namespace.is_empty() && !picker.namespaces.contains(&f.namespace) {
            picker.namespaces.push(f.namespace.clone());
        }
        picker
            .namespaces
            .retain(|n| dns(n) && n.len() <= 63 && !n.contains('.'));
    }
    pub fn graph_search_scope(&self) -> bool {
        self.panel.page == Page::Topology
            && !self.panel.cluster.is_empty()
            && self.panel.cluster == self.desk.current().cluster
            && self.desk.picker.is_none()
            && self.grid.leaves.contains_key(&self.panel.graph.pane)
    }

    pub fn poll_topology_picker(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        if !self.panel.graph.picker.open {
            return false;
        }
        if !self.graph_search_scope() {
            self.panel.graph.picker = Default::default();
            return true;
        }
        let f = &mut self.panel;
        let term = f.filter.text.trim();
        let picker = &mut f.graph.picker;
        let online = !self.demo && self.desk.ready && self.desk.tx.is_some();
        let changed = picker.schedule(term, clock, online);
        let Some(due) = picker.due else {
            return changed;
        };
        if clock < due {
            tx.wake_at_key(rune::WakeKey::new(0x544f504f), due);
            return changed;
        }
        picker.due = None;
        if !online || term.chars().count() < 2 {
            return true;
        }
        self.operation_id += 1;
        picker.waiting = Some((self.operation_id, f.graph.pane, f.cluster.clone()));
        let path = format!(
            "search?q={}&clusters={}&limit=40",
            enc(term),
            enc(&f.cluster)
        );
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
        true
    }

    pub fn topology_picker_response(&mut self, id: u64, res: &Response) -> bool {
        let in_scope = self.graph_search_scope();
        let f = &mut self.panel;
        let picker = &mut f.graph.picker;
        let Some((request, pane, cluster)) = &picker.waiting else {
            return false;
        };
        if *request != id {
            return false;
        }
        let current = in_scope
            && picker.open
            && *pane == f.graph.pane
            && *cluster == f.cluster
            && picker.term == f.filter.text.trim();
        picker.waiting = None;
        if current {
            picker.failed = res.is_err();
            picker.remote = res
                .as_ref()
                .map(|v| results(v, &f.cluster))
                .unwrap_or_default();
            if !picker.remote.is_empty() {
                picker.active = 0;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debounce_uses_latest_term_and_bounds_search() {
        let mut picker = PickerState::default();
        assert!(picker.schedule("s", 10., true));
        assert!(picker.due.is_none());
        assert!(picker.schedule("sh", 11., true));
        assert_eq!(picker.due, Some(11.16));
        assert!(!picker.schedule("sh", 11.12, true));
        assert_eq!(picker.due, Some(11.16));
        assert!(picker.schedule("sho", 11.13, true));
        assert!(picker.due.unwrap() > 11.28);
        assert!(picker.schedule("shop", 11.20, false));
        assert!(!picker.searching());
        let reply = json!({"results":(0..50).map(|i|json!({"resource":{"cluster":"sandbox","kind":"Deployment","group":"apps","name":format!("object-{i}"),"namespace":"shop","annotations":{"private":"must be discarded"}}})).collect::<Vec<_>>()});
        let rows = results(&reply, "sandbox");
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[0]["version"], "v1");
        assert!(rows[0]["annotations"].is_null());
        assert!(results(&reply, "elsewhere").is_empty());
    }
}
