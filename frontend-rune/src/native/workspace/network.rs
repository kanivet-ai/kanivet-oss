//! Snapshot checks evaluate objects in memory. Only the separately confirmed
//! live probe can reach the workload-creating operation.
use super::*;
#[path = "forward_form.rs"]
pub mod forward_form;
#[path = "forward_manager.rs"]
mod forward_manager;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Path,
    Coverage,
    Traffic,
    Forwards,
}

#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub forwards: forward_manager::Manager,
    pub targets: Value,
    pub reach: Option<crate::view::palette::Reach>,
    pub source: Value,
    pub dest: Value,
    pub port: TextEdit,
    pub protocol: usize,
    pub result: Value,
    pub review: Option<(String, Value)>,
    pub plain_probe: bool,
    pub probe: Value,
    pub hops: std::collections::BTreeSet<usize>,
    pub protocol_menu: bool,
    pub window: usize,
    pub policies: bool,
    pub expanded: Option<usize>,
    pub picker: Option<bool>,
    pub choice: usize,
    pub namespace_menu: bool,
    pub query: TextEdit,
    pub filter: TextEdit,
    pub policy: Option<Value>,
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
            if self.dest != item["ref"] {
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
    pub fn network_switch(&mut self, tab: Tab) {
        if self.panel.page != Network || self.panel.pending.is_some() {
            return;
        }
        let f = &mut self.panel;
        f.network.forwards = Default::default();
        f.network.tab = tab;
        f.network.picker = None;
        f.network.namespace_menu = false;
        f.network.protocol_menu = false;
        f.network.expanded = None;
        f.network.policy = None;
        f.network.filter = TextEdit::default();
        f.data = Value::Null;
        self.network_load();
    }
    pub fn network_load(&mut self) {
        let f = &mut self.panel;
        if f.page != Network || f.pending.is_some() {
            return;
        }
        f.network.policy = None;
        f.network.expanded = None;
        let path = f.network.request(&f.cluster, &f.namespace);
        self.network_read(path, None);
    }
    pub fn network_detail(&mut self, r: &Value) {
        if self.panel.page != Network
            || self.panel.network.tab != Tab::Coverage
            || self.panel.pending.is_some()
        {
            return;
        }
        let path = format!(
            "network/policy?cluster={}&namespace={}&name={}",
            enc(&self.panel.cluster),
            enc(val(r, "namespace")),
            enc(val(r, "name"))
        );
        self.network_read(path, None);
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
        self.panel.network.clear_result();
        self.network_read(
            format!("network/path?cluster={}", enc(&self.panel.cluster)),
            Some(payload),
        );
    }
    fn network_read(&mut self, path: String, body: Option<Value>) {
        if self.panel.cluster != self.desk.current().cluster {
            return;
        }
        self.panel.error.clear();
        // Keep the currently selected tab and request purpose separate. Late results
        // are rejected by the panel's operation token and cluster gate.
        self.panel.section = path.split('?').next().unwrap_or_default().into();
        if self.demo {
            let v = demo_read(&self.panel);
            self.panel.network_result(Ok(v));
        } else {
            self.dispatch(Stage::Read, path, body)
        }
    }
}
impl Panel {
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
            "network/policy" => self.network.policy = Some(payload),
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
        "network/coverage" if in_shop => data["coverage"].clone(),
        "network/coverage" => json!({"pods":0,"workloads":[],"policies":[]}),
        "network/policy" => data["policy"].clone(),
        "network/flows" if in_shop => data["flows"].clone(),
        "network/flows" => json!({"available":true,"source":"Istio","flows":[]}),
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
