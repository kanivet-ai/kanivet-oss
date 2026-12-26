//! Snapshot checks evaluate objects in memory. Only the separately confirmed
//! live probe can reach the workload-creating operation.
use super::*;
#[path = "forward_form.rs"]
pub mod forward_form;
#[path = "forward_manager.rs"]
mod forward_manager;
#[path = "network_tabs.rs"]
pub mod tabs;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Path,
    Coverage,
    Traffic,
    Forwards,
}

#[derive(Default)]
pub struct PortMenu {
    pub open: bool,
    pub typed: bool,
    pub active: Option<usize>,
}

#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub pane: Option<Id>,
    pub preview: bool,
    reopen: bool,
    pub forwards: forward_manager::Manager,
    pub targets: Value,
    pub reach: Option<crate::view::palette::Reach>,
    pub source: Value,
    pub dest: Value,
    pub port: TextEdit,
    pub port_menu: PortMenu,
    pub protocol: usize,
    pub result: Value,
    pub review: Option<(String, Value)>,
    pub plain_probe: bool,
    pub probe: Value,
    pub hops: std::collections::BTreeSet<usize>,
    pub protocol_menu: bool,
    pub window: usize,
    pub isolation: &'static str,
    pub namespace_cursor: String,
    pub intent_note: String,
    read: Option<ReadScope>,
    targets_read: Option<u64>,
    flow_intent: Option<Value>,
    policy_ref: Option<Value>,
    pub expanded: Option<usize>,
    pub picker: Option<bool>,
    pub choice: usize,
    pub namespace_menu: bool,
    pub query: TextEdit,
    pub query_width: f32,
    pub policy: Option<Value>,
}

#[derive(PartialEq)]
struct ReadScope {
    cluster: String,
    tab: Tab,
    namespace: String,
    window: usize,
    section: String,
    path: Option<Value>,
}

impl ReadScope {
    fn current(f: &Panel) -> Self {
        Self {
            cluster: f.cluster.clone(),
            tab: f.network.tab,
            namespace: f.namespace.clone(),
            window: f.network.window,
            section: f.section.clone(),
            path: (f.section == "network/path")
                .then(|| f.network.path_request().ok())
                .flatten(),
        }
    }
}

pub const OFFLINE_PROBE: &str = "Offline demo. Pod creation is disabled.";
pub const PROTOCOLS: [&str; 3] = ["TCP", "UDP", "SCTP"];
pub const WINDOWS: [u32; 3] = [5, 15, 60];
pub fn title(r: &Value) -> String {
    if r["kind"] == "IP" {
        return val(r, "ip").to_owned();
    }
    format!(
        "{}  {}/{}",
        val(r, "kind"),
        val(r, "namespace"),
        val(r, "name")
    )
}

impl State {
    pub fn namespaces(&self) -> Vec<&str> {
        let mut seen = std::collections::BTreeSet::new();
        std::iter::once("")
            .chain(
                list(&self.targets, "namespaces")
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|name| crate::state::valid_namespace(name) && seen.insert(*name)),
            )
            .collect()
    }
    pub fn choices(&self) -> Vec<Value> {
        let q = self.query.text.trim().to_lowercase();
        let mut rows = Vec::new();
        if self.picker == Some(true) {
            // An optional IPv4 port is only a search hint. As in TargetPicker,
            // the hint must never set the separate TCP port.
            let value = q.trim_end_matches(['?', '.', ',']);
            let address = match value.rsplit_once(':') {
                Some((host, port))
                    if !port.is_empty()
                        && port.len() <= 5
                        && port.bytes().all(|b| b.is_ascii_digit())
                        && host.parse::<std::net::Ipv4Addr>().is_ok() =>
                {
                    host
                }
                _ => value,
            };
            if address.parse::<std::net::IpAddr>().is_ok() {
                rows.push(json!({"ref":{"kind":"IP","ip":address}}));
            }
        }
        let limit = rows.len() + 60;
        for item in list(&self.targets, "targets") {
            if self.picker == Some(false) && item["ref"]["kind"] == "Service" {
                continue;
            }
            let name = title(&item["ref"]).to_lowercase();
            if q.split_whitespace().all(|word| name.contains(word)) {
                rows.push(item.clone());
                if rows.len() >= limit {
                    break;
                }
            }
        }
        rows
    }
    pub fn clear_result(&mut self) {
        self.port_menu = PortMenu::default();
        self.intent_note.clear();
        self.review = None;
        self.probe = Value::Null;
        self.result = Value::Null;
        self.hops.clear();
    }
    pub fn pick(&mut self, item: &Value) {
        let Some(dest) = self.picker.take() else {
            return;
        };
        if dest {
            if self.dest["kind"] != item["ref"]["kind"] || self.dest["name"] != item["ref"]["name"]
            {
                self.port = TextEdit::default();
            }
            self.dest = item["ref"].clone();
            if let [v] = list(item, "ports")
                && let Some(n) = v.as_u64()
            {
                self.port = TextEdit::new(n.to_string());
            }
        } else {
            self.source = item["ref"].clone();
        }
        self.clear_result();
        self.query = TextEdit::default();
    }
    pub fn path_request(&self) -> Result<Value, String> {
        if self.source.is_null() || self.dest.is_null() {
            return Err("Choose a source and a destination.".into());
        }
        let port = match self.port.text.trim() {
            "" => 0,
            value => value
                .parse::<u16>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Enter a port between 1 and 65535, or leave it empty.")?,
        };
        Ok(
            json!({"source":self.source,"destination":self.dest,"port":port,"protocol":PROTOCOLS[self.protocol]}),
        )
    }
    fn request(&self, cluster: &str, ns: &str) -> String {
        let cl = enc(cluster);
        let scope = format!("cluster={cl}&namespace={}", enc(ns));
        match self.tab {
            Tab::Path => format!("network/targets?cluster={cl}"),
            Tab::Coverage => format!("network/coverage?{scope}"),
            Tab::Traffic => format!(
                "network/flows?{scope}&windowMinutes={}",
                WINDOWS[self.window]
            ),
            Tab::Forwards => format!("cluster/portforwards?cluster={cl}"),
        }
    }
}

impl Workspace {
    fn network_current(&self) -> bool {
        let f = &self.panel;
        f.page == Network
            && !f.cluster.is_empty()
            && f.cluster == self.desk.current().cluster
            && !self.manager.context_disabled(&f.cluster)
    }

    // Only replace ordinary reads. A pending probe, forward or forward
    // destination check still owns the panel until the existing handler ends.
    fn replace_network_read(&mut self) -> bool {
        let f = &self.panel;
        if !self.network_current()
            || f.network.review.is_some()
            || f.pending.is_some_and(|(_, stage)| {
                stage != Stage::Read
                    || f.network.tab == Tab::Forwards
                        && (f.section != "cluster/portforwards"
                            || f.network.forwards.form.is_some())
            })
        {
            return false;
        }
        self.panel.pending = None;
        self.panel.network.read = None;
        true
    }

    pub fn network_switch(&mut self, tab: Tab) {
        if self.panel.network.tab == tab || !self.replace_network_read() {
            return;
        }
        let f = &mut self.panel;
        // React unmounts each view on a tab change. The namespace, targets
        // and traffic window belong to the page and outlive those views.
        let old = std::mem::take(&mut f.network);
        f.network = State {
            tab,
            targets: old.targets,
            window: old.window,
            pane: old.pane,
            preview: old.preview,
            ..Default::default()
        };
        f.error.clear();
        f.data = Value::Null;
        f.section.clear();
        if tab != Tab::Path || f.network.targets.is_null() {
            self.network_load();
        }
    }
    pub fn network_namespace_menu(&mut self) {
        if !self.network_current()
            || !matches!(self.panel.network.tab, Tab::Coverage | Tab::Traffic)
        {
            return;
        }
        let f = &mut self.panel;
        f.network.namespace_menu = !f.network.namespace_menu;
        f.network.namespace_cursor = f.namespace.clone();
    }
    pub fn network_namespace(&mut self, name: &str) {
        let f = &self.panel;
        if !self.network_current()
            || !matches!(f.network.tab, Tab::Coverage | Tab::Traffic)
            || !f.network.namespace_menu
            || !f.network.namespaces().contains(&name)
        {
            return;
        }
        self.panel.network.namespace_menu = false;
        if self.panel.namespace != name && self.replace_network_read() {
            self.panel.namespace = name.into();
            self.network_load()
        }
    }
    pub fn network_namespace_key(&mut self, key: &Key, tx: Option<&mut rune::Tx>) -> bool {
        if self.panel.page != Network || !self.panel.network.namespace_menu {
            return false;
        }
        let n = &mut self.panel.network;
        match key {
            Key::Escape | Key::Tab => n.namespace_menu = false,
            Key::Enter => {
                let name = n.namespace_cursor.clone();
                self.network_namespace(&name);
            }
            Key::Up | Key::Down | Key::Home | Key::End => {
                let names = n.namespaces();
                let index = names
                    .iter()
                    .position(|v| *v == n.namespace_cursor)
                    .unwrap_or_default();
                let last = names.len() - 1;
                let next = match key {
                    Key::Home => 0,
                    Key::End => last,
                    Key::Up => index.saturating_sub(1),
                    _ => (index + 1).min(last),
                };
                n.namespace_cursor = names[next].to_owned();
                if let Some(tx) = tx {
                    tx.scroll_into_view(format!("net-namespace-{}", n.namespace_cursor));
                }
            }
            _ => return false,
        }
        true
    }
    pub fn network_window(&mut self, index: usize) {
        if self.panel.network.tab != Tab::Traffic
            || index >= WINDOWS.len()
            || self.panel.network.window == index
            || !self.replace_network_read()
        {
            return;
        }
        self.panel.network.window = index;
        self.network_load();
    }
    pub fn network_refresh(&mut self) {
        if !self.replace_network_read() {
            return;
        }
        if self.panel.network.tab != Tab::Path {
            self.reload_network_targets();
        }
        self.network_load();
    }
    fn reload_network_targets(&mut self) {
        let n = &mut self.panel.network;
        n.targets_read = None;
        // A failed refresh must not leave the old target list eligible for
        // flow resolution, even if the report itself finishes successfully.
        n.targets = Value::Null;
        if self.demo {
            n.targets = fixture::DATA["network"]["targets"].clone();
        } else if self.desk.ready && self.desk.tx.is_some() {
            self.operation_id += 1;
            n.targets_read = Some(self.operation_id);
            let path = format!("network/targets?cluster={}", enc(&self.panel.cluster));
            self.desk
                .send(Request::Operation(self.operation_id, path, None));
        }
    }
    pub fn network_targets_response(&mut self, id: u64, res: &Response) -> bool {
        if self.panel.network.targets_read != Some(id) {
            return false;
        }
        self.panel.network.targets_read = None;
        if self.network_current()
            && self.desk.ready
            && let Ok(v) = res
            && let Some(data) = v.get("data").filter(|d| d.is_object())
        {
            self.panel.network.targets = data.clone();
        }
        true
    }
    pub fn network_load(&mut self) {
        let f = &mut self.panel;
        if f.page != Network || f.pending.is_some() || f.network.review.is_some() {
            return;
        }
        f.network.namespace_menu = false;
        f.network.policy = None;
        f.network.policy_ref = None;
        f.network.expanded = None;
        let path = f.network.request(&f.cluster, &f.namespace);
        self.network_read(path, None);
    }
    fn current_report(&self, tab: Tab) -> bool {
        let f = &self.panel;
        self.network_current()
            && f.network.tab == tab
            && f.pending.is_none()
            && f.error.is_empty()
            && f.network.review.is_none()
    }
    pub fn network_detail(&mut self, r: &Value) {
        if !self.current_report(Tab::Coverage)
            || r["kind"] != "NetworkPolicy"
            || !self.panel.coverage_ref(r)
        {
            return;
        }
        let path = format!(
            "network/policy?cluster={}&namespace={}&name={}",
            enc(&self.panel.cluster),
            enc(val(r, "namespace")),
            enc(val(r, "name"))
        );
        self.panel.network.policy_ref = Some(r.clone());
        self.network_read(path, None);
    }
    pub fn network_resource(&mut self, r: &Value) {
        if !self.current_report(Tab::Coverage) || !self.panel.coverage_ref(r) {
            return;
        }
        if let Some(link) = crate::inspection::network::reference(r) {
            if self.network_pinned() {
                self.park_network();
            } else {
                self.panel_close();
            }
            if self.panel.page == Page::Closed {
                self.follow_link(link, false)
            }
        }
    }
    pub fn network_check_from(&mut self, r: &Value) {
        if !self.current_report(Tab::Coverage)
            || !list(&self.panel.data, "workloads")
                .iter()
                .any(|w| w["workload"] == *r)
            || !self.panel.coverage_ref(r)
            || matches!(val(r, "kind"), "Service" | "NetworkPolicy")
        {
            return;
        }
        self.network_switch(Tab::Path);
        self.panel.network.source =
            json!({"kind":r["kind"],"namespace":r["namespace"],"name":r["name"]});
    }
    pub fn network_check_flow(&mut self, flow: &Value) {
        if !self.current_report(Tab::Traffic)
            || self.panel.data["available"] != true
            || !list(&self.panel.data, "flows").contains(flow)
            || ["source", "destination"].iter().any(|side| {
                let ep = &flow[*side];
                matches!(val(ep, "workload"), "" | "unknown")
                    || !crate::state::valid_namespace(val(ep, "namespace"))
            })
        {
            return;
        }
        self.network_switch(Tab::Path);
        self.panel.network.flow_intent = Some(flow.clone());
        self.resolve_network_flow();
    }
    fn resolve_network_flow(&mut self) {
        let n = &mut self.panel.network;
        if n.tab != Tab::Path || n.targets.is_null() {
            return;
        }
        let Some(flow) = n.flow_intent.take() else {
            return;
        };
        let source = &flow["source"];
        let dest = &flow["destination"];
        let from = val(source, "workload");
        let to = if val(dest, "service").is_empty() {
            val(dest, "workload")
        } else {
            val(dest, "service")
        };
        let resolve = |ep: &Value, name: &str, kinds: &[&str]| {
            list(&n.targets, "targets")
                .iter()
                .map(|t| &t["ref"])
                .filter(|r| {
                    r["name"] == name
                        && r["namespace"] == ep["namespace"]
                        && kinds.contains(&val(r, "kind"))
                        && crate::inspection::network::reference(r).is_some()
                })
                .min_by_key(|r| kinds.iter().position(|k| *k == val(r, "kind")))
                .cloned()
                .unwrap_or_default()
        };
        let src = resolve(
            source,
            from,
            &[
                "Deployment",
                "StatefulSet",
                "DaemonSet",
                "Job",
                "ReplicaSet",
                "Pod",
            ],
        );
        let dst = resolve(
            dest,
            to,
            &[
                "Service",
                "Deployment",
                "StatefulSet",
                "DaemonSet",
                "Pod",
                "Job",
                "ReplicaSet",
            ],
        );
        let mut missing = Vec::new();
        if src.is_null() {
            missing.push(from)
        }
        if dst.is_null() {
            missing.push(to)
        }
        n.source = src;
        n.dest = dst;
        if missing.is_empty() {
            // The user explicitly clicked Check path. This evaluates the
            // object snapshot only. It never authorizes or invokes a probe.
            self.network_check();
        } else {
            n.intent_note = format!("Could not find {}; pick it below.", missing.join(" or "));
        }
    }
    pub fn review_probe(&mut self) {
        let f = &mut self.panel;
        if f.page != Network
            || f.network.tab != Tab::Path
            || f.pending.is_some()
            || f.cluster != self.desk.current().cluster
            || f.network.result.is_null()
        {
            return;
        }
        if let Ok(request) = f.network.path_request() {
            f.network.review = Some((f.cluster.clone(), request));
            f.error.clear();
        }
    }
    pub fn probe_unavailable(&self) -> Option<&'static str> {
        let f = &self.panel;
        let n = &f.network;
        if f.page != Network
            || n.tab != Tab::Path
            || f.cluster != self.desk.current().cluster
            || f.cluster.is_empty()
            || n.result.is_null()
            || !n.review.as_ref().is_some_and(|(cluster, request)| {
                cluster == &f.cluster && n.path_request().as_ref().ok() == Some(request)
            })
        {
            return Some("The path changed. Check it again.");
        }
        if n.protocol != 0
            || n.dest["kind"] == "IP"
            || n.port.text.trim().parse::<u16>().unwrap_or_default() == 0
        {
            return Some("Choose a named cluster destination and a TCP port to run a live probe.");
        }
        if self.demo {
            return Some(OFFLINE_PROBE);
        }
        if self.manager.context_disabled(&f.cluster) || !self.desk.ready || self.desk.tx.is_none() {
            return Some("Reconnect to an enabled cluster to run a probe.");
        }
        None
    }
    pub fn confirm_probe(&mut self) {
        if self.panel.pending.is_some() || self.probe_unavailable().is_some() {
            return;
        }
        let n = &mut self.panel.network;
        let Some((cluster, r)) = &n.review else {
            return;
        };
        let path = format!("network/probe?cluster={}", enc(cluster));
        let body = json!({"source":r["source"],"destination":r["destination"],"port":r["port"],"mimicLabels":!n.plain_probe,"confirm":true});
        n.probe = Value::Null;
        self.panel.section = "network/probe".into();
        self.dispatch(Stage::Commit, path, Some(body));
    }
    pub fn network_check(&mut self) {
        if self.panel.page != Network
            || self.panel.network.tab != Tab::Path
            || self.panel.pending.is_some()
        {
            return;
        }
        let payload = match self.panel.network.path_request() {
            Ok(payload) => payload,
            Err(e) => {
                self.panel.error = e;
                return;
            }
        };
        // Preserve the last matching report while repeating a path read. Editing
        // either endpoint, the port or protocol already invalidates it.
        self.panel.network.review = None;
        self.panel.network.probe = Value::Null;
        self.network_read(
            format!("network/path?cluster={}", enc(&self.panel.cluster)),
            Some(payload),
        );
    }
    fn network_read(&mut self, path: String, body: Option<Value>) {
        if !self.network_current() {
            self.panel.error = "The active cluster changed. Reopen Network.".into();
            return;
        }
        self.panel.error.clear();
        // Keep the currently selected tab and request purpose separate. Late results
        // are rejected by the panel's operation token and cluster gate.
        self.panel.section = path.split('?').next().unwrap_or_default().into();
        self.panel.network.read = Some(ReadScope::current(&self.panel));
        if self.panel.section == "network/targets" {
            self.panel.network.targets_read = None;
        }
        if self.demo {
            let v = demo_read(&self.panel);
            self.network_response(Ok(v));
        } else {
            self.dispatch(Stage::Read, path, body);
            if self.panel.pending.is_none() {
                self.panel.network.read = None;
            }
        }
    }
    pub fn network_response(&mut self, response: Response) {
        if !self.network_current() || (!self.demo && !self.desk.ready) {
            self.panel.network.read = None;
            self.panel.error = "Reconnect to the active cluster and refresh Network.".into();
            return;
        }
        if self.panel.section == "network/probe" {
            if !self
                .panel
                .network
                .review
                .as_ref()
                .is_some_and(|(cluster, request)| {
                    cluster == &self.panel.cluster
                        && self.panel.network.path_request().as_ref().ok() == Some(request)
                })
            {
                self.panel.network.review = None;
                return;
            }
        } else if self.panel.network.read.take().as_ref() != Some(&ReadScope::current(&self.panel))
        {
            return;
        }
        self.panel.network_result(response);
        // Direct inspector/palette navigation can open a report before Path
        // has been mounted. Obtain the namespace choices independently so a
        // failed target list never replaces a successful report.
        if matches!(self.panel.network.tab, Tab::Coverage | Tab::Traffic)
            && self.panel.network.targets.is_null()
            && self.panel.network.targets_read.is_none()
        {
            self.reload_network_targets();
        }
        if self.panel.section == "network/targets" && self.panel.error.is_empty() {
            self.resolve_network_flow();
        }
    }
}
impl Panel {
    fn coverage_ref(&self, r: &Value) -> bool {
        if crate::inspection::network::reference(r).is_none()
            || !self.namespace.is_empty() && r["namespace"] != self.namespace
        {
            return false;
        }
        let mut roots = vec![&self.data];
        if let Some(policy) = &self.network.policy {
            roots.push(policy)
        }
        while let Some(node) = roots.pop() {
            match node {
                Value::Array(values) => roots.extend(values),
                Value::Object(object) => {
                    if node == r {
                        return true;
                    }
                    roots.extend(object.values());
                }
                _ => (),
            }
        }
        false
    }
    pub fn network_result(&mut self, response: Response) {
        let mut v = match response {
            Ok(v) => v,
            Err(e) => {
                self.error = e;
                return;
            }
        };
        let payload = v["data"].take();
        match self.section.as_str() {
            "cluster/portforwards" => {
                self.replace_forward_rows(v);
                if std::mem::take(&mut self.network.forwards.failed) {
                    self.error =
                        "Some forwards could not be stopped. Check the active rows and retry."
                            .into();
                }
            }
            _ if payload.is_null() => self.error = "No network data was returned.".into(),
            "network/targets" => {
                let n = &mut self.network;
                for r in [&mut n.source, &mut n.dest] {
                    if !r.is_null()
                        && r["kind"] != "IP"
                        && !list(&payload, "targets").iter().any(|t| t["ref"] == *r)
                    {
                        *r = Value::Null;
                    }
                }
                n.targets = payload;
                n.clear_result();
                if let Some(reach) = n.reach.take() {
                    reach.apply(n);
                }
            }
            "network/probe" if self.network.review.is_some() => {
                self.network.review = None;
                self.network.probe = payload;
            }
            "network/path" => {
                if self.network.port.text.is_empty()
                    && let Some(port) = payload["port"].as_u64().filter(|x| *x > 0)
                {
                    self.network.port = TextEdit::new(port.to_string());
                }
                self.network.result = payload;
                self.network.hops = list(&self.network.result, "hops")
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| matches!(val(r, "status"), "warn" | "fail"))
                    .map(|(i, _)| i)
                    .collect();
            }
            "network/policy" => {
                let expected = self.network.policy_ref.take();
                if expected.as_ref().is_some_and(|r| {
                    crate::inspection::network::reference(r)
                        == crate::inspection::network::reference(&payload["policy"])
                }) {
                    self.network.policy = Some(payload)
                } else {
                    self.error = "The selected NetworkPolicy changed. Refresh coverage.".into()
                }
            }
            "network/coverage"
                if payload.get("namespace").is_some() && payload["namespace"] != self.namespace =>
            {
                self.error = "The report belongs to a different namespace. Refresh coverage.".into()
            }
            "network/coverage" | "network/flows" => self.data = payload,
            _ => self.error = "Network request expired.".into(),
        }
    }
}

fn demo_read(f: &Panel) -> Value {
    let data = &fixture::DATA["network"];
    let targets = &data["targets"]["targets"];
    let in_shop = f.namespace.is_empty() || f.namespace == "shop";
    let payload = match f.section.as_str() {
        "network/targets" => data["targets"].clone(),
        "network/coverage" => {
            let mut coverage = if in_shop {
                data["coverage"].clone()
            } else {
                json!({"pods":0,"workloads":[],"policies":[]})
            };
            coverage["namespace"] = json!(f.namespace);
            coverage
        }
        "network/policy" => data["policy"].clone(),
        "network/flows" => {
            let mut flows = if in_shop {
                data["flows"].clone()
            } else {
                json!({"available":true,"source":"istio","flows":[]})
            };
            flows["window"] = json!(format!("{}m", WINDOWS[f.network.window]));
            flows
        }
        "network/path"
            if f.network.source == targets[0]["ref"]
                && f.network.dest == targets[1]["ref"]
                && f.network.protocol == 0
                && matches!(f.network.port.text.as_str(), "" | "80") =>
        {
            data["path"].clone()
        }
        "network/path" => {
            json!({"summary":"This fixture only models checkout to cart on TCP port 80.","verdict":"partial","hops":[]})
        }
        _ => return json!({"portForwards":[]}),
    };
    json!({"data":payload})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::KeyEvent;

    #[test]
    fn namespace_navigation_and_view_resets() {
        let mut rt = setup("pods");
        click(&mut rt, "Network");
        assert!(rt.find("net-namespace").is_none());
        click(&mut rt, "net-coverage");
        click(&mut rt, "net-namespace");
        assert!(rt.find("net-namespace-menu").is_some());
        rt.key(KeyEvent::from(Key::End));
        settle(&mut rt);
        assert_eq!(rt.state.panel.network.namespace_cursor, "shop");
        assert!(rt.state.panel.namespace.is_empty());
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(rt.state.panel.namespace, "shop");
        assert_eq!(rt.state.panel.data["namespace"], "shop");
        assert!(rt.find("net-namespace-menu").is_none());
        click(&mut rt, "net-namespace");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert_eq!(rt.state.panel.page, Network);
        assert!(!rt.state.panel.network.namespace_menu);
        click(&mut rt, "net-namespace");
        click(&mut rt, "net-namespace-platform");
        assert_eq!(rt.state.panel.data["namespace"], "platform");
        assert!(list(&rt.state.panel.data, "workloads").is_empty());
        click(&mut rt, "net-namespace");
        click(&mut rt, "net-namespace-");
        assert!(rt.state.panel.namespace.is_empty());
        rt.update(|s, _| s.panel.network.isolation = "partial");
        click(&mut rt, "panel-refresh");
        assert_eq!(rt.state.panel.network.isolation, "partial");
        click(&mut rt, "net-traffic");
        click(&mut rt, "net-15m");
        click(&mut rt, "net-coverage");
        assert_eq!(rt.state.panel.network.isolation, "");
        click(&mut rt, "net-traffic");
        assert_eq!(rt.state.panel.network.window, 1);
        click(&mut rt, "net-path");
        assert!(rt.find("net-namespace").is_none());
        assert!(rt.state.desk.tx.is_none());
    }

    #[test]
    fn stale_reports_and_target_refresh_are_scoped() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        let (sender, rx) = std::sync::mpsc::channel();
        s.demo = false;
        s.desk.ready = true;
        s.desk.tx = Some(sender);
        let get = |expected: &str| {
            let Ok(Request::Operation(id, path, None)) = rx.try_recv() else {
                panic!("only a read expected")
            };
            assert_eq!(path, expected);
            id
        };
        s.open_panel(Network);
        let targets = "network/targets?cluster=demo%2Dwest";
        let target_id = get(targets);
        let scope = json!({"data":{"namespaces":["shop","../wrong","shop","platform"]}});
        s.panel_response(target_id, Ok(scope.clone()));
        assert_eq!(s.panel.network.namespaces(), ["", "shop", "platform"]);
        s.network_switch(Tab::Coverage);
        let first = get("network/coverage?cluster=demo%2Dwest&namespace=");
        s.network_namespace_menu();
        s.network_namespace("other");
        assert!(s.panel.namespace.is_empty() && s.panel.network.namespace_menu);
        s.network_namespace("shop");
        let current = get("network/coverage?cluster=demo%2Dwest&namespace=shop");
        s.panel_response(first, Err("stale".into()));
        assert!(s.panel.error.is_empty() && s.panel.pending == Some((current, Stage::Read)));
        s.panel_response(current, Ok(json!({"data":{"namespace":"other","pods":12}})));
        assert!(s.panel.data.is_null() && !s.panel.error.is_empty());
        s.network_switch(Tab::Traffic);
        let short = get("network/flows?cluster=demo%2Dwest&namespace=shop&windowMinutes=5");
        s.network_window(2);
        let long = get("network/flows?cluster=demo%2Dwest&namespace=shop&windowMinutes=60");
        s.panel_response(short, Ok(json!({"data":{"available":false}})));
        assert!(s.panel.data.is_null());
        let report = json!({"data":{"available":true,"flows":[]}});
        s.panel_response(long, Ok(report.clone()));
        assert_eq!(s.panel.data["available"], true);
        s.panel_refresh();
        let old_targets = get(targets);
        let old = get("network/flows?cluster=demo%2Dwest&namespace=shop&windowMinutes=60");
        s.panel_refresh();
        let current_targets = get(targets);
        let current = get("network/flows?cluster=demo%2Dwest&namespace=shop&windowMinutes=60");
        s.panel_response(old_targets, Ok(json!({"data":{"namespaces":["ignored"]}})));
        s.panel_response(old, Err("late".into()));
        assert_eq!(s.panel.data, report["data"]);
        assert!(s.panel.error.is_empty());
        s.panel_response(current_targets, Ok(scope));
        assert_eq!(s.panel.network.namespaces(), ["", "shop", "platform"]);
        s.panel_close();
        s.panel_response(current, Ok(report));
        assert_eq!(s.panel.page, Page::Closed);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn path_handoffs_bind_current_rows_without_requests() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.open_target(Network, json!({"view":"coverage","namespace":"shop"}));
        assert_eq!(s.panel.network.namespaces(), ["", "platform", "shop"]);
        let workload = s.panel.data["workloads"][0]["workload"].clone();
        let mut forged = workload.clone();
        forged["name"] = json!("not-listed");
        s.network_check_from(&forged);
        assert_eq!(s.panel.network.tab, Tab::Coverage);
        s.network_check_from(&workload);
        let n = &s.panel.network;
        assert_eq!(n.tab, Tab::Path);
        assert_eq!(n.source["name"], "checkout");
        assert!(n.dest.is_null() && n.result.is_null() && n.review.is_none());
        s.network_switch(Tab::Traffic);
        let report = s.panel.data.clone();
        let flow = report["flows"][0].clone();
        s.network_check_flow(&forged);
        assert_eq!(s.panel.network.tab, Tab::Traffic);
        s.network_check_flow(&flow);
        let n = &s.panel.network;
        assert_eq!(n.result["verdict"], "allowed");
        assert!(n.review.is_none() && n.probe.is_null());
        s.network_switch(Tab::Traffic);
        s.panel.data["flows"][0]["destination"]["service"] = json!("missing");
        let flow = s.panel.data["flows"][0].clone();
        s.network_check_flow(&flow);
        let n = &s.panel.network;
        assert_eq!(n.tab, Tab::Path);
        assert!(n.source.is_object() && n.dest.is_null() && n.result.is_null());
        assert!(n.intent_note.contains("missing"));
        assert!(s.desk.tx.is_none() && s.panel.pending.is_none());
    }
}
