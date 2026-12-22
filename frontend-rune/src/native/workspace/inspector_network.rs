//! Network policy analysis is a passive inspector read. No paths or probes
//! are executed here. The path shortcuts only preselect an endpoint.
use super::*;
use crate::actions::{Panel, network::Tab};

pub fn supported(kind: &str) -> bool {
    matches!(
        kind,
        "Pod"
            | "Deployment"
            | "StatefulSet"
            | "DaemonSet"
            | "ReplicaSet"
            | "Job"
            | "Service"
            | "NetworkPolicy"
    )
}
pub fn reference(v: &Value) -> Option<Link> {
    let mut link = Link::core(val(v, "kind"), val(v, "name"), val(v, "namespace"));
    if link.namespace.is_empty() {
        return None;
    }
    link.api = match link.kind.as_str() {
        "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" => "apps/v1",
        "Job" | "CronJob" => "batch/v1",
        "Pod" | "Service" => "v1",
        "NetworkPolicy" => "networking.k8s.io/v1",
        _ => return None,
    }
    .into();
    if v.get("apiVersion").is_some() && v["apiVersion"] != link.api {
        return None;
    }
    link.valid().then_some(link)
}

#[derive(Clone, PartialEq, Eq)]
struct Subject {
    cluster: String,
    link: Link,
    version: String,
    demo: bool,
}
impl Subject {
    fn path(&self) -> String {
        let l = &self.link;
        let cluster = enc(&self.cluster);
        let scope = format!("namespace={}&name={}", enc(&l.namespace), enc(&l.name));
        if l.kind == "NetworkPolicy" {
            format!("network/policy?cluster={cluster}&{scope}")
        } else {
            format!(
                "network/resource?cluster={cluster}&kind={}&{scope}",
                enc(&l.kind)
            )
        }
    }
    fn endpoint(&self) -> Value {
        json!({"kind":self.link.kind,"namespace":self.link.namespace,"name":self.link.name})
    }
    fn validate(&self, v: &Value) -> Response {
        let policy = self.link.kind == "NetworkPolicy";
        let data = &v["data"];
        let key = if policy { "policy" } else { "subject" };
        let matches = reference(&data[key]).is_some_and(|r| r.same(&self.link));
        let well_formed = if policy {
            [
                "policyTypes",
                "ingress",
                "egress",
                "selectedWorkloads",
                "summary",
            ]
            .iter()
            .all(|&key| data[key].is_array())
        } else {
            data["services"].is_array()
                && ["ingress", "egress"].iter().all(|&key| {
                    let view = &data[key];
                    view["isolated"].is_boolean()
                        && view["summary"].is_string()
                        && view["rules"].is_array()
                })
        };
        if !matches || !well_formed {
            return Err(
                "The network analysis did not match this resource. Refresh to retry.".into(),
            );
        }
        Ok(data.clone())
    }
    fn preview(&self) -> Response {
        let fixture = &fixture::DATA["network"];
        if self.link.kind == "NetworkPolicy" {
            if fixture["policy"]["policy"] != self.endpoint() {
                return Err("No policy snapshot is available for this demo resource.".into());
            }
            return Ok(fixture["policy"].clone());
        }
        // The disconnected sample is deliberately labelled. No backend
        // access is attempted from the preview.
        if self.link.namespace != "shop" {
            return Err("No network snapshot is available for this demo namespace.".into());
        }
        let mut service = fixture["targets"]["targets"][1]["ref"].clone();
        if self.link.kind == "Service" {
            service = self.endpoint()
        }
        Ok(json!({
            "subject":self.endpoint(),"warnings":["Demo network snapshot"],
            "services":[{"service":service,"type":"ClusterIP","ports":[{"name":"http","port":80,"protocol":"TCP","targetPort":"web","resolvedPort":8080,"readyEndpoints":2,"totalEndpoints":2,"exposed":true,"detail":"Ready endpoints expose the target port."}]}],
            "ingress":{"isolated":true,"summary":"One policy allows ingress.","rules":fixture["policy"]["ingress"],"peers":[{"workload":fixture["targets"]["targets"][0]["ref"],"ports":["TCP/8080"]}]},
            "egress":{"isolated":false,"summary":"No policy restricts egress.","rules":[],"peers":[]}
        }))
    }
}

#[derive(Default)]
pub struct Read {
    subject: Option<Subject>,
    pending: Option<u64>,
    response: Option<Response>,
}

#[derive(Copy, Clone)]
pub enum Shortcut {
    Source,
    Destination,
    Coverage,
}

impl Workspace {
    pub fn network_inspector_kind(&self) -> &str {
        self.grid.inspection.active.as_ref().map_or_else(
            || self.inspected().current().kind.3,
            |link| link.kind.as_str(),
        )
    }
    fn network_subject(&self) -> Option<Subject> {
        if self.collapsed || !self.section_open("network") || !self.desk.ready {
            return None;
        }
        let kind = self.network_inspector_kind();
        if !supported(kind) {
            return None;
        }
        let (data, _) = self.detail_identity(kind)?;
        let m = &data["metadata"];
        let link = Link::owner(
            &json!({"apiVersion":data["apiVersion"],"kind":kind,"name":m["name"],"uid":m["uid"]}),
            val(m, "namespace"),
        )?;
        if link.namespace.is_empty() {
            return None;
        }
        let mut version = val(m, "resourceVersion").to_owned();
        if self.grid.inspection.active.is_none() {
            let desk = self.inspected();
            if desk.current().cluster != self.desk.current().cluster {
                return None;
            }
            let row = desk.item()?;
            version.push('/');
            version.push_str(&row.rv);
        }
        Some(Subject {
            cluster: self.desk.current().cluster.clone(),
            link,
            version,
            demo: self.demo,
        })
    }
    pub fn sync_network_inspector(&mut self) {
        let Some(subject) = self.network_subject() else {
            self.grid.inspection.reads.network = Read::default();
            return;
        };
        let read = &mut self.grid.inspection.reads.network;
        if read.subject.as_ref() == Some(&subject) {
            return;
        }
        let path = subject.path();
        let demo = subject.demo;
        *read = Read {
            response: demo.then(|| subject.preview()),
            subject: Some(subject),
            pending: None,
        };
        if !demo {
            if self.desk.tx.is_none() {
                read.response = Some(Err("Disconnected. Reconnect and refresh.".into()));
                return;
            }
            self.operation_id += 1;
            read.pending = Some(self.operation_id);
            self.desk
                .send(Request::Operation(self.operation_id, path, None));
        }
    }
    pub fn refresh_network_inspector(&mut self) {
        self.grid.inspection.reads.network = Read::default();
        self.sync_network_inspector();
    }
    pub fn network_inspector_data(&self) -> Option<&Response> {
        let read = &self.grid.inspection.reads.network;
        if read.subject.as_ref() != self.network_subject().as_ref() {
            return None;
        }
        read.response.as_ref()
    }
    pub(super) fn receive_network_inspector(&mut self, id: u64, res: &Response) -> bool {
        if self.grid.inspection.reads.network.pending != Some(id) {
            return false;
        }
        let current = self.network_subject();
        let read = &mut self.grid.inspection.reads.network;
        read.pending = None;
        let Some(target) = current.filter(|v| Some(v) == read.subject.as_ref()) else {
            *read = Read::default();
            return true;
        };
        read.response = Some(match res {
            Ok(v) => target.validate(v),
            Err(e) => Err(e.clone()),
        });
        true
    }
    pub fn network_shortcut(&mut self, to: Shortcut) {
        if !matches!(self.network_inspector_data(), Some(Ok(_))) || self.panel.page != Page::Closed
        {
            return;
        }
        let Some(target) = self.network_subject() else {
            return;
        };
        let policy = target.link.kind == "NetworkPolicy";
        let route = match to {
            Shortcut::Coverage if policy => {
                json!({"view":"coverage","namespace":target.link.namespace})
            }
            Shortcut::Source if !policy && target.link.kind != "Service" => {
                json!({"view":"path","source":target.endpoint()})
            }
            Shortcut::Destination if !policy => {
                json!({"view":"path","destination":target.endpoint()})
            }
            _ => return,
        };
        self.open_target(Page::Network, route)
    }
}

pub fn prefill(f: &mut Panel) {
    match val(&f.target, "view") {
        "coverage" => {
            f.network.tab = Tab::Coverage;
            f.namespace = val(&f.target, "namespace").to_owned()
        }
        "path" => {
            f.network.tab = Tab::Path;
            f.network.source = f.target["source"].clone();
            f.network.dest = f.target["destination"].clone()
        }
        _ => return,
    }
    f.target = Value::Null;
}
