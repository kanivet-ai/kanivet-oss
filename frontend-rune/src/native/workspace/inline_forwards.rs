//! Inline forward controls share the existing authenticated tunnel registry.
//! Only a user press can dispatch a change. Refreshes only read the registry.
use super::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Registry {
    cluster: String,
    read: Option<u64>,
    action: Option<u64>,
    last: Option<Instant>,
    data: Value,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    cluster: String,
    kind: String,
    namespace: String,
    name: String,
    uid: String,
    port: u16,
}
impl Target {
    pub fn from_detail(cluster: &str, detail: &Value, port: &Value) -> Option<Self> {
        if cluster.is_empty() || !matches!(val(port, "protocol"), "" | "TCP") {
            return None;
        }
        let key = match val(detail, "kind") {
            "Service" => "port",
            "Pod" => "containerPort",
            _ => return None,
        };
        let m = &detail["metadata"];
        let port = u16::try_from(port[key].as_u64()?).ok()?;
        if port == 0
            || ["namespace", "uid", "name"]
                .iter()
                .any(|k| val(m, k).is_empty())
        {
            return None;
        }
        Some(Self {
            cluster: cluster.into(),
            kind: val(detail, "kind").into(),
            uid: val(m, "uid").into(),
            name: val(m, "name").into(),
            namespace: val(m, "namespace").into(),
            port,
        })
    }
    fn matches(&self, v: &Value) -> bool {
        v["cluster"] == self.cluster
            && v["namespace"] == self.namespace
            && v["name"] == self.name
            && v["kind"] == self.kind
            && v["port"].as_u64() == Some(u64::from(self.port))
    }
    fn command(&self, existing: Option<&Value>) -> Option<(String, Value)> {
        if let Some(row) = existing {
            if !self.matches(row) || row["busy"] == true || val(row, "id").is_empty() {
                return None;
            }
            let verb = if row["active"] == true {
                "stop"
            } else {
                "start"
            };
            return Some((
                format!("cluster/portforward/{verb}?cluster={}", enc(&self.cluster)),
                json!({"id":row["id"],"remove":false}),
            ));
        }
        let (resource, body) = if self.kind == "Service" {
            ("services", json!({"port":self.port,"localPort":0}))
        } else {
            ("pods", json!({"remotePort":self.port,"localPort":0}))
        };
        Some((
            format!(
                "cluster/{}/{}/{}/portforward?cluster={}&uid={}",
                resource,
                enc(&self.namespace),
                enc(&self.name),
                enc(&self.cluster),
                enc(&self.uid)
            ),
            body,
        ))
    }
}
impl Registry {
    pub fn ready(&self, target: &Target) -> bool {
        self.cluster == target.cluster
            && self.data["portForwards"].is_array()
            && self.action.is_none()
    }
    pub fn find(&self, target: &Target) -> Option<&Value> {
        if self.cluster != target.cluster {
            return None;
        }
        list(&self.data, "portForwards")
            .iter()
            .find(|r| target.matches(r))
    }
    pub fn count(&self, cluster: &str) -> usize {
        if self.cluster != cluster {
            return 0;
        }
        list(&self.data, "portForwards")
            .iter()
            .filter(|v| v["cluster"] == cluster && v["active"] == true)
            .count()
    }
    pub fn invalidate(&mut self) {
        self.read = None;
        self.last = None;
        self.data = Value::Null;
    }
}
impl Workspace {
    pub fn poll_forwards(&mut self) {
        let cluster = &self.desk.current().cluster;
        let r = &mut self.forwards;
        if r.cluster != *cluster || !self.desk.ready {
            *r = Registry {
                cluster: cluster.clone(),
                ..Default::default()
            };
        }
        if self.demo
            || cluster.is_empty()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || r.read.is_some()
            || r.action.is_some()
            || r.last
                .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
        {
            return;
        }
        self.operation_id += 1;
        r.read = Some(self.operation_id);
        r.last = Some(Instant::now());
        self.desk.send(Request::Operation(
            self.operation_id,
            format!("cluster/portforwards?cluster={}", enc(cluster)),
            None,
        ));
    }
    pub fn inline_forward_result(&mut self, id: u64, res: &Response) -> bool {
        let r = &mut self.forwards;
        if r.action == Some(id) {
            r.action = None;
            r.invalidate();
            if r.cluster == self.desk.current().cluster
                && let Err(e) = res
            {
                self.notice = Some(e.clone());
            }
            return true;
        }
        if r.read != Some(id) {
            return false;
        }
        r.read = None;
        if r.cluster == self.desk.current().cluster
            && let Ok(v) = res
        {
            r.data = v.clone();
            // A background read that began before the last foreground
            // refresh cannot roll back the list the user is looking at.
            if self.panel.page == Network
                && self.panel.network.tab == network::Tab::Forwards
                && self.panel.cluster == r.cluster
                && self.panel.pending.is_none()
                && !self.panel.network.forwards.confirm
                && self.panel.network.forwards.registry_token < id
            {
                self.panel.network.forwards.registry_token = id;
                self.panel.replace_forward_rows(v.clone());
            }
        }
        true
    }
    pub fn inline_forward(&mut self, target: &Target, expected: Option<(&str, bool)>) {
        let d = self.inspected();
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.current().cluster != target.cluster
            || d.current().cluster != target.cluster
            || d.current().kind.3 != target.kind
            || !self.forwards.ready(target)
            || !d.item().is_some_and(|i| {
                i.uid == target.uid && i.name == target.name && i.ns == target.namespace
            })
        {
            return;
        }
        let Some(Ok(detail)) = &d.detail else { return };
        let spec = &detail["spec"];
        let declared = list(spec, "ports")
            .iter()
            .chain(
                list(spec, "containers")
                    .iter()
                    .flat_map(|c| list(c, "ports")),
            )
            .any(|p| Target::from_detail(&target.cluster, detail, p).as_ref() == Some(target));
        if !declared {
            return;
        }
        let row = self.forwards.find(target);
        if expected != row.map(|r| (val(r, "id"), r["active"] == true)) {
            return;
        }
        let Some((path, body)) = target.command(row) else {
            return;
        };
        self.operation_id += 1;
        self.forwards.read = None;
        self.forwards.action = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, path, Some(body)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_ports_match_identity_protocol_and_busy_state() {
        let mut detail =
            json!({"kind":"Pod","metadata":{"name":"cart","namespace":"shop","uid":"uid-1"}});
        assert!(
            Target::from_detail(
                "lab",
                &detail,
                &json!({"containerPort":80,"protocol":"UDP"})
            )
            .is_none()
        );
        assert!(Target::from_detail("lab", &detail, &json!({"containerPort":65536})).is_none());
        let target = Target::from_detail("lab", &detail, &json!({"containerPort":80})).unwrap();
        let (path, body) = target.command(None).unwrap();
        assert_eq!(
            path,
            "cluster/pods/shop/cart/portforward?cluster=lab&uid=uid%2D1"
        );
        assert_eq!(body["remotePort"], 80);
        let mut r = Registry {
            cluster: "lab".into(),
            data: json!({"portForwards":[
            {"cluster":"elsewhere","namespace":"shop","kind":"Pod","name":"cart","port":80,"id":"other","active":true},
            {"cluster":"lab","namespace":"shop","kind":"Pod","name":"cart","port":80,"id":"right","active":true}]}),
            ..Default::default()
        };
        assert_eq!(r.count("lab"), 1);
        assert_eq!(r.count("elsewhere"), 0);
        let (path, body) = target.command(r.find(&target)).unwrap();
        assert!(path.contains("/stop?"));
        assert_eq!(body["id"], "right");
        r.data["portForwards"][1]["busy"] = json!(true);
        assert!(target.command(r.find(&target)).is_none());
        detail["kind"] = json!("Service");
        let service =
            Target::from_detail("lab", &detail, &json!({"port":80,"protocol":"TCP"})).unwrap();
        assert!(r.find(&service).is_none());
        assert_eq!(service.command(None).unwrap().1["port"], 80);
    }
    #[test]
    fn refresh_is_read_only_and_drops_stale_data() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        let (tx, rx) = std::sync::mpsc::channel();
        s.desk.tx = Some(tx);
        s.demo = false;
        s.desk.ready = true;
        s.poll_forwards();
        s.poll_forwards();
        let Request::Operation(id, path, None) = rx.try_recv().unwrap() else {
            panic!("expected a registry read")
        };
        assert_eq!(path, "cluster/portforwards?cluster=demo%2Dwest");
        assert!(rx.try_recv().is_err());
        s.forwards.invalidate();
        assert!(!s.inline_forward_result(id, &Ok(json!({"portForwards":[]}))));
        assert!(s.forwards.data.is_null());
    }
}
