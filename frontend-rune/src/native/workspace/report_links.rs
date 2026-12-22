//! Optional inspector reads are scoped to one resource and invalidated on replacement.
use super::*;
use std::time::Instant;

#[derive(Default)]
pub struct State {
    pub catalog: Value,
    catalog_id: Option<u64>,
    catalog_attempted: bool,
    pub scope: Option<Scope>,
    pending: Option<u64>,
    pub answer: Option<Response>,
    updated: Option<Instant>,
}

#[derive(Default)]
pub struct Filters {
    pub source: &'static str,
    pub status: &'static str,
    pub sort: &'static str,
    pub descending: bool,
    pub bin: Option<usize>,
    pub version: Option<Response>,
    version_id: Option<u64>,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Scope {
    pub cluster: String,
    pub name: String,
    pub namespace: String,
    pub kind: String,
    pub uid: String,
    pub sizing: bool,
}
impl Scope {
    pub fn from_resource(cluster: &str, v: &Value) -> Option<Self> {
        let kind = val(v, "kind");
        let meta = &v["metadata"];
        let name = val(meta, "name");
        let uid = val(meta, "uid");
        if cluster.is_empty() || name.is_empty() || uid.is_empty() {
            return None;
        }
        let api = val(v, "apiVersion");
        let sizing = match kind {
            "Deployment" | "StatefulSet" | "DaemonSet" | "Job" | "CronJob" => true,
            "Secret" if v["type"] == "kubernetes.io/tls" => false,
            "Ingress" if !list(&v["spec"], "tls").is_empty() => false,
            "Gateway" if api.starts_with("gateway.networking.k8s.io/") => false,
            "Certificate" if api.starts_with("cert-manager.io/") => false,
            "MutatingWebhookConfiguration" | "ValidatingWebhookConfiguration" => false,
            _ => return None,
        };
        let namespace = val(meta, "namespace");
        if namespace.is_empty() && !kind.ends_with("WebhookConfiguration") {
            return None;
        }
        Some(Self {
            cluster: cluster.into(),
            name: name.into(),
            namespace: namespace.into(),
            kind: kind.into(),
            uid: uid.into(),
            sizing,
        })
    }
    pub fn path(&self) -> String {
        let cluster = enc(&self.cluster);
        if self.sizing {
            format!("rightsizing/report?cluster={cluster}&profile=balanced&window=14d")
        } else {
            format!(
                "certs?cluster={cluster}&kind={}&resourceNamespace={}&name={}",
                enc(&self.kind),
                enc(&self.namespace),
                enc(&self.name)
            )
        }
    }
    pub fn row<'a>(&self, data: &'a Value) -> Option<&'a Value> {
        let rows = list(data, "workloads");
        let matches = |v: &&Value| v["kind"] == self.kind && v["name"] == self.name;
        rows.iter()
            .filter(matches)
            .find(|v| v["namespace"] == self.namespace && val(v, "vclusterNamespace").is_empty())
            .or_else(|| {
                rows.iter()
                    .filter(matches)
                    .find(|v| v["namespace"] == self.namespace)
            })
            .or_else(|| {
                rows.iter()
                    .filter(matches)
                    .find(|v| v["vclusterNamespace"] == self.namespace)
            })
    }
}

pub fn deprecated<'a>(catalog: &'a Value, v: &Value) -> Option<(&'a Value, bool)> {
    let kind = val(v, "kind");
    let lookup = |version: &str| {
        list(catalog, "apis").iter().find(|d| {
            let group = val(d, "group");
            let api = val(d, "version");
            d["kind"] == kind
                && if group.is_empty() {
                    version == api
                } else {
                    version
                        .strip_prefix(group)
                        .and_then(|v| v.strip_prefix('/'))
                        == Some(api)
                }
        })
    };
    if let Some(item) = lookup(val(v, "apiVersion")) {
        return Some((item, false));
    }
    // The Secret inspector deliberately does not retain last-applied data.
    if kind == "Secret" {
        return None;
    }
    let raw = val(
        &v["metadata"]["annotations"],
        "kubectl.kubernetes.io/last-applied-configuration",
    );
    let old: Value = serde_json::from_str(raw).ok()?;
    lookup(val(&old, "apiVersion")).map(|d| (d, true))
}

impl Workspace {
    fn report_detail(&self) -> Option<&Value> {
        if self.collapsed || self.grid.inspection.active.is_some() {
            return None;
        }
        let d = self.inspected();
        if d.current().cluster != self.desk.current().cluster {
            return None;
        }
        let item = d.item()?;
        let v = d.detail.as_ref()?.as_ref().ok()?;
        let m = &v["metadata"];
        (v["kind"] == d.current().kind.3
            && m["uid"] == item.uid
            && !item.uid.is_empty()
            && m["name"] == item.name
            && val(m, "namespace") == item.ns)
            .then_some(v)
    }
    fn active_report_scope(&self) -> Option<Scope> {
        Scope::from_resource(&self.desk.current().cluster, self.report_detail()?)
    }
    pub fn poll_report_links(&mut self) {
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.current().cluster.is_empty()
        {
            return;
        }
        if self.panel.page == Settings
            && self.panel.cluster == self.desk.current().cluster
            && self.panel.reports.version.is_none()
            && self.panel.reports.version_id.is_none()
        {
            self.operation_id += 1;
            self.panel.reports.version_id = Some(self.operation_id);
            self.desk.send(Request::Operation(
                self.operation_id,
                format!("upgrade/report?cluster={}", enc(&self.panel.cluster)),
                None,
            ));
        }
        let current = self.active_report_scope();
        if current != self.report_links.scope {
            self.report_links.scope = current;
            self.report_links.pending = None;
            self.report_links.answer = None;
            self.report_links.updated = None;
        }
        if self.panel.page != Closed {
            return;
        }
        if self.report_detail().is_some() && !self.report_links.catalog_attempted {
            self.report_links.catalog_attempted = true;
            self.operation_id += 1;
            self.report_links.catalog_id = Some(self.operation_id);
            self.desk.send(Request::Operation(
                self.operation_id,
                "upgrade/catalog".into(),
                None,
            ));
        }
        let state = &mut self.report_links;
        let Some(scope) = state.scope.as_ref() else {
            return;
        };
        if state.pending.is_some() {
            return;
        }
        if let Some(then) = state.updated {
            let computing = matches!(state.answer.as_ref(),Some(Ok(d)) if d["status"]=="computing"||d["progress"].is_object());
            if !scope.sizing || then.elapsed().as_secs() < if computing { 2 } else { 60 } {
                return;
            }
        }
        self.operation_id += 1;
        state.pending = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, scope.path(), None));
    }
    pub fn retry_report_link(&mut self) {
        self.report_links.answer = None;
        self.report_links.updated = None;
        self.poll_report_links();
    }
    pub fn report_link_result(&mut self, id: u64, res: &Response) -> bool {
        if self.report_links.catalog_id == Some(id) {
            self.report_links.catalog_id = None;
            if let Ok(catalog) = res {
                self.report_links.catalog = catalog.clone()
            }
            return true;
        }
        if self.panel.reports.version_id == Some(id) {
            self.panel.reports.version_id = None;
            if self.panel.page == Settings && self.panel.cluster == self.desk.current().cluster {
                self.panel.reports.version = Some(res.clone());
            }
            return true;
        }
        if self.report_links.pending != Some(id) {
            return false;
        }
        self.report_links.pending = None;
        if self.active_report_scope() != self.report_links.scope {
            return true;
        }
        self.report_links.answer = Some(match res {
            Ok(v)
                if v["data"]["cluster"]
                    .as_str()
                    .is_some_and(|x| !x.is_empty() && x != self.desk.current().cluster) =>
            {
                Err("Report cluster changed. Try again.".into())
            }
            Ok(v) => Ok(v["data"].clone()),
            Err(e) => Err(e.clone()),
        });
        self.report_links.updated = Some(Instant::now());
        true
    }
}
