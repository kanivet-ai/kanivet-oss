//! The registry belongs to one cluster. Filters only affect the rows displayed.
//! A new forward must first resolve its exact Pod or Service via a fresh GET.
use super::forward_form::Form;
use super::*;
use crate::inspection::Link;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Manager {
    pub registry_token: u64,
    pub query: TextEdit,
    pub namespace: String,
    pub menu: bool,
    pub expanded: BTreeSet<String>,
    pub form: Option<Form>,
    pub confirm: bool,
    pub detached: TextEdit,
    resolving: Option<Destination>,
    editing: Value,
    stopping: bool,
    pub(super) failed: bool,
    creating: bool,
}

#[derive(PartialEq, Eq)]
struct Destination {
    link: Link,
    remote: u16,
    local: u16,
}

impl Destination {
    fn from_form(f: &Panel) -> Option<Self> {
        let form = f.network.forwards.form.as_ref()?;
        let r = &form.target;
        let (remote, local) = form.ports().ok()?;
        if !form.editing.is_empty()
            || !matches!(val(r, "kind"), "Service" | "Pod")
            || !list(&f.network.targets, "targets")
                .iter()
                .any(|t| t["ref"] == *r)
        {
            return None;
        }
        let mut link = Link::core(val(r, "kind"), val(r, "name"), val(r, "namespace"));
        link.uid = val(r, "uid").to_owned();
        link.valid().then_some(Self {
            link,
            remote,
            local,
        })
    }
    fn resolved(mut self, data: &Value, cluster: &str) -> Result<(String, Value), String> {
        if !self.link.identifies(data) || !data["metadata"]["deletionTimestamp"].is_null() {
            return Err("The destination changed. Choose it again.".into());
        }
        self.link.uid = val(&data["metadata"], "uid").into();
        if !self.link.valid() {
            return Err("Invalid resource identity.".into());
        }
        let (plural, body) = match self.link.kind.as_str() {
            "Pod" => (
                "pods",
                json!({"remotePort":self.remote,"localPort":self.local}),
            ),
            "Service" => {
                if !list(&data["spec"], "ports")
                    .iter()
                    .any(|p| p["port"] == self.remote && matches!(val(p, "protocol"), "" | "TCP"))
                {
                    return Err("Choose an exposed TCP port on the Service.".into());
                }
                (
                    "services",
                    json!({"port":self.remote,"localPort":self.local}),
                )
            }
            _ => return Err("Choose a Pod or Service.".into()),
        };
        let path = format!(
            "cluster/{}/{}/{}/portforward?cluster={}&uid={}",
            plural,
            enc(&self.link.namespace),
            enc(&self.link.name),
            enc(cluster),
            enc(&self.link.uid)
        );
        Ok((path, body))
    }
}
impl Panel {
    fn cluster_rows(&self) -> impl Iterator<Item = (usize, &Value)> {
        list(&self.data, "portForwards")
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                !self.cluster.is_empty() && r["cluster"] == self.cluster && !val(r, "id").is_empty()
            })
    }
    pub fn forward_total(&self) -> usize {
        self.cluster_rows().count()
    }
    pub fn forward_namespaces(&self) -> Vec<String> {
        self.cluster_rows()
            .map(|(_, r)| val(r, "namespace"))
            .filter(|ns| !ns.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }
    pub fn forward_rows(&self) -> Vec<(usize, &Value)> {
        let state = &self.network.forwards;
        let q = state.query.text.trim().to_lowercase();
        let ns = &state.namespace;
        let select = !ns.is_empty() && self.cluster_rows().any(|(_, r)| r["namespace"] == *ns);
        self.cluster_rows()
            .filter(|(_, r)| {
                if select && r["namespace"] != *ns {
                    return false;
                }
                q.is_empty()
                    || [
                        "name",
                        "namespace",
                        "kind",
                        "podName",
                        "localPort",
                        "remotePort",
                        "port",
                    ]
                    .map(|k| match &r[k] {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        _ => String::new(),
                    })
                    .join(" ")
                    .to_lowercase()
                    .contains(&q)
            })
            .collect()
    }
    fn registry_entry(&self, id: &str) -> Option<&Value> {
        let mut rows = self.cluster_rows().filter(|(_, r)| r["id"] == id);
        let (_, v) = rows.next()?;
        (rows.next().is_none() && v["busy"] != true).then_some(v)
    }
    pub fn replace_forward_rows(&mut self, data: Value) {
        self.data = data;
        let ids = self
            .cluster_rows()
            .map(|(_, r)| val(r, "id").to_owned())
            .collect::<BTreeSet<_>>();
        let editor_present = self.network.forwards.form.as_ref().is_none_or(|form| {
            form.editing.is_empty()
                || self.registry_entry(&form.editing) == Some(&self.network.forwards.editing)
        });
        let state = &mut self.network.forwards;
        state.expanded.retain(|id| ids.contains(id));
        if !editor_present {
            state.form = None;
            state.editing = Value::Null;
            self.error = "The saved forward changed. Open the row again.".into();
        }
    }
}

impl Workspace {
    fn on_forwards(&self) -> bool {
        self.panel.page == Network
            && self.panel.network.tab == Tab::Forwards
            && self.panel.pending.is_none()
            && self.panel.cluster == self.desk.current().cluster
            && !self.panel.cluster.is_empty()
    }
    pub fn configure_forward(&mut self, id: Option<&str>) {
        if !self.on_forwards() {
            return;
        }
        let (form, original) = if let Some(id) = id {
            let Some(row) = self.panel.registry_entry(id) else {
                return;
            };
            (Form::edit(row), row.clone())
        } else {
            (Form::new(), Value::Null)
        };
        let f = &mut self.panel;
        f.error.clear();
        let state = &mut f.network.forwards;
        state.form = Some(form);
        state.editing = original;
        state.confirm = false;
        state.menu = false;
        if id.is_none() {
            f.network.targets = Value::Null;
            let path = format!("network/targets?cluster={}", enc(&f.cluster));
            self.network_read(path, None);
        }
    }
    pub fn cancel_forward_form(&mut self) {
        if !self.on_forwards() {
            return;
        }
        let state = &mut self.panel.network.forwards;
        state.form = None;
        state.editing = Value::Null;
        state.resolving = None;
        self.panel.error.clear();
    }
    pub fn submit_forward_form(&mut self) {
        if !self.on_forwards() {
            return;
        }
        let f = &mut self.panel;
        let Some(form) = f.network.forwards.form.as_ref() else {
            return;
        };
        let (remote, local) = match form.ports() {
            Ok(ports) => ports,
            Err(e) => {
                f.error = e;
                return;
            }
        };
        if self.demo {
            f.error = "Offline demo. Port forwarding is disabled.".into();
            return;
        }
        if !form.editing.is_empty() {
            let Some(row) = f.registry_entry(&form.editing).filter(|r| {
                **r == f.network.forwards.editing
                    && r["port"] == remote
                    && ["kind", "namespace", "name"]
                        .iter()
                        .all(|k| r[*k] == form.target[*k])
            }) else {
                f.error = "The saved forward changed. Open the row again.".into();
                return;
            };
            let body = json!({"id":row["id"],"localPort":local});
            let path = format!("cluster/portforward/start?cluster={}", enc(&f.cluster));
            self.dispatch(Stage::Port, path, Some(body));
            return;
        }
        let Some(dest) = Destination::from_form(f) else {
            f.error = "Choose a current Pod or Service.".into();
            return;
        };
        let path = dest.link.path(&f.cluster);
        f.network.forwards.resolving = Some(dest);
        self.dispatch(Stage::Read, path, None);
        if self.panel.pending.is_none() {
            self.panel.network.forwards.resolving = None;
        }
    }
    pub fn resolving_forward(&mut self, res: &Response) -> bool {
        let Some(dest) = self.panel.network.forwards.resolving.take() else {
            return false;
        };
        if !self.on_forwards()
            || self.demo
            || Destination::from_form(&self.panel).as_ref() != Some(&dest)
        {
            self.panel.error = "The destination changed. Review the form again.".into();
            return true;
        }
        match res
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|v| dest.resolved(v, &self.panel.cluster))
        {
            Ok((path, body)) => {
                self.dispatch(Stage::Port, path, Some(body));
                self.panel.network.forwards.creating = self.panel.pending.is_some();
            }
            Err(e) => self.panel.error = e,
        }
        true
    }
    pub fn forward_url(&self, id: &str) -> Option<String> {
        if !self.on_forwards() || self.demo {
            return None;
        }
        let r = self.panel.registry_entry(id)?;
        let port = u16::try_from(r["localPort"].as_u64()?).ok()?;
        let scheme = if matches!(r["port"].as_u64(), Some(443 | 8443)) {
            "https"
        } else {
            "http"
        };
        (r["active"] == true && port != 0).then(|| format!("{scheme}://127.0.0.1:{port}"))
    }
    pub fn update_forward(&mut self, id: &str, action: &str) {
        if !self.on_forwards() || self.demo {
            return;
        }
        let Some(r) = self.panel.registry_entry(id) else {
            return;
        };
        let active = r["active"] == true;
        let (op, body) = match action {
            "start" if !active => ("start", json!({"id":id})),
            "restart" if active => ("start", json!({"id":id})),
            "stop" if active => ("stop", json!({"id":id,"remove":false})),
            "remove" => ("stop", json!({"id":id,"remove":true})),
            _ => return,
        };
        self.dispatch(
            Stage::Port,
            format!(
                "cluster/portforward/{op}?cluster={}",
                enc(&self.panel.cluster)
            ),
            Some(body),
        )
    }
    pub fn stop_visible_cluster_forwards(&mut self) {
        if !self.on_forwards() || self.demo || !self.panel.network.forwards.confirm {
            return;
        }
        self.panel.port_queue = self.panel.live_forwards();
        self.panel.network.forwards.stopping = true;
        self.panel.network.forwards.failed = false;
        self.next_forward_stop();
    }
    fn next_forward_stop(&mut self) {
        while let Some(id) = self.panel.port_queue.pop_front() {
            self.update_forward(&id, "stop");
            if self.panel.pending.is_some() {
                return;
            }
            self.panel.network.forwards.failed = true;
        }
        self.panel.network.forwards.stopping = false;
        self.panel.network.forwards.confirm = false;
        self.network_load();
    }
    pub fn forward_updated(&mut self, res: Response) {
        self.forwards.invalidate();
        if self.panel.network.forwards.stopping {
            self.panel.network.forwards.failed |= res.is_err();
            self.next_forward_stop();
            return;
        }
        let state = &mut self.panel.network.forwards;
        let created = std::mem::take(&mut state.creating);
        if let Err(e) = res {
            self.panel.error = e;
            return;
        }
        state.form = None;
        state.editing = Value::Null;
        state.confirm = false;
        if created {
            state.namespace.clear();
            state.query = TextEdit::default();
        }
        self.network_load();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn roster() -> Value {
        json!({"portForwards":[
            {"id":"a","cluster":"demo-west","kind":"Service","namespace":"shop","name":"cart","podName":"cart-red","port":443,"remotePort":8443,"localPort":32001,"active":true},
            {"id":"b","cluster":"demo-west","kind":"Pod","namespace":"ops","name":"edge","port":80,"localPort":0,"active":false},
            {"id":"c","cluster":"demo-west","kind":"Pod","namespace":"ops","name":"api","port":8080,"busy":true},
            {"id":"d","cluster":"elsewhere","kind":"Pod","namespace":"ops","name":"other","port":80,"active":true}
        ]})
    }
    fn workspace() -> Workspace {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.open_forwards();
        s.panel.replace_forward_rows(roster());
        s
    }
    #[test]
    fn search_counts_and_disclosures_stay_with_their_registry() {
        let mut s = workspace();
        let f = &mut s.panel;
        assert_eq!(f.forward_total(), 3);
        assert_eq!(f.live_forwards().len(), 1);
        assert_eq!(f.forward_namespaces(), ["ops", "shop"]);
        for term in ["  CART-RED ", "8443", "32001", "443", "shop service"] {
            f.network.forwards.query = TextEdit::new(term);
            assert_eq!(
                f.forward_rows().iter().map(|(i, _)| *i).collect::<Vec<_>>(),
                [0]
            );
        }
        f.network.forwards.namespace = "ops".into();
        assert!(f.forward_rows().is_empty());
        assert_eq!(f.live_forwards().len(), 1);
        f.network.forwards.query = TextEdit::default();
        assert_eq!(f.forward_rows().len(), 2);
        f.network.forwards.namespace = "vanished".into();
        assert_eq!(f.forward_rows().len(), 3);
        s.configure_forward(Some("d"));
        s.configure_forward(Some("c"));
        assert!(s.panel.network.forwards.form.is_none());
        s.configure_forward(Some("a"));
        let form = s.panel.network.forwards.form.as_ref().unwrap();
        assert_eq!(form.ports().unwrap(), (443, 32001));
        s.panel.network.forwards.expanded.insert("b".into());
        let mut changed = roster();
        changed["portForwards"][0]["name"] = json!("replacement");
        changed["portForwards"].as_array_mut().unwrap().remove(1);
        s.panel.replace_forward_rows(changed);
        assert!(
            s.panel.network.forwards.form.is_none() && s.panel.network.forwards.expanded.is_empty()
        );
        assert!(!s.panel.error.is_empty());
    }
    #[test]
    fn destination_choices_port_bounds_and_typed_identity() {
        let mut s = workspace();
        s.configure_forward(None);
        let n = &mut s.panel.network;
        let form = n.forwards.form.as_mut().unwrap();
        let options = form.choices(&n.targets);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0]["ref"]["name"], "cart");
        form.query = TextEdit::new("10.0.0.1");
        assert!(form.choices(&n.targets).is_empty());
        form.query = TextEdit::new("CART shop");
        assert_eq!(form.choices(&n.targets).len(), 1);
        form.pick(&options[0]);
        assert_eq!(form.ports().unwrap(), (80, 0));
        for local in ["0", "-1", "12.5", "65536", "1e4"] {
            form.local = TextEdit::new(local);
            assert!(form.ports().is_err());
        }
        form.local = TextEdit::new("65535");
        assert_eq!(form.ports().unwrap(), (80, 65535));
        let mut data = json!({"kind":"Service","apiVersion":"v1","metadata":{"name":"cart","namespace":"shop","uid":"uid-1"},"spec":{"ports":[{"port":80,"protocol":"UDP"}]}});
        let selected = || Destination::from_form(&s.panel).unwrap();
        assert_eq!(
            selected().link.path("demo-west"),
            "cluster/resource/%5F/v1/Service/shop/cart?cluster=demo%2Dwest&fresh=1"
        );
        assert!(selected().resolved(&data, "demo-west").is_err());
        data["spec"]["ports"][0]["protocol"] = json!("TCP");
        let (path, body) = selected().resolved(&data, "demo-west").unwrap();
        assert_eq!(
            path,
            "cluster/services/shop/cart/portforward?cluster=demo%2Dwest&uid=uid%2D1"
        );
        assert_eq!(body, json!({"port":80,"localPort":65535}));
        data["metadata"]["uid"] = json!("");
        assert!(selected().resolved(&data, "demo-west").is_err());
        let form = s.panel.network.forwards.form.as_mut().unwrap();
        form.pick(&options[1]);
        assert!(form.remote.text.is_empty());
        form.remote = TextEdit::new("9000");
        let pod = json!({"kind":"Pod","apiVersion":"v1","metadata":{"name":"auth","namespace":"platform","uid":"pod-1"}});
        assert_eq!(
            Destination::from_form(&s.panel)
                .unwrap()
                .resolved(&pod, "demo-west")
                .unwrap()
                .1,
            json!({"remotePort":9000,"localPort":65535})
        );
        s.panel.network.targets = Value::Null;
        assert!(Destination::from_form(&s.panel).is_none());
    }
    #[test]
    fn loading_destinations_is_read_only_and_late_results_expire() {
        let mut s = workspace();
        let (tx, rx) = std::sync::mpsc::channel();
        s.desk.tx = Some(tx);
        s.demo = false;
        s.configure_forward(None);
        let Request::Operation(id, path, None) = rx.try_recv().unwrap() else {
            panic!("only a read expected")
        };
        assert_eq!(path, "network/targets?cluster=demo%2Dwest");
        s.panel_response(id + 1, Ok(json!({"data":{"targets":[]}})));
        assert!(s.panel.network.targets.is_null());
        s.panel_response(id, Err("denied".into()));
        assert_eq!(s.panel.error, "denied");
        assert_eq!(s.panel.forward_total(), 3);
        s.cancel_forward_form();
        s.configure_forward(None);
        let Request::Operation(id, _, None) = rx.try_recv().unwrap() else {
            panic!("only a read expected")
        };
        s.panel_close();
        s.panel_response(id, Ok(json!({"data":{"targets":[]}})));
        assert!(s.panel.page == Page::Closed && rx.try_recv().is_err());
    }
}
