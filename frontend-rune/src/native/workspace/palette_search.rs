//! Search the authenticated sidecar only for ordinary, non-demo resource queries.
//! The rendered results never own raw metadata or an API request body.
use super::*;
use engine::{Request, Response, enc};
use inventory::{list, val};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Search {
    signature: Option<Signature>,
    pub(super) hits: Vec<Command>,
    due: Option<f64>,
    pending: Option<u64>,
    pub(super) failed: bool,
}
#[derive(Clone, Debug, PartialEq)]
struct Signature {
    term: String,
    current: String,
    clusters: Vec<String>,
    pane: Id,
}
fn signature(s: &Workspace) -> Option<Signature> {
    let input = s.commands.as_ref()?;
    let term = search_term(&input.text)?;
    let current = &s.desk.current().cluster;
    if s.demo
        || !s.desk.ready
        || s.desk.tx.is_none()
        || current.is_empty()
        || s.manager.context_disabled(current)
    {
        return None;
    }
    let clusters = s.palette.clusters.clone();
    if clusters.iter().any(|name| !available(s, name)) {
        return None;
    }
    Some(Signature {
        term: term.into(),
        current: current.clone(),
        clusters,
        pane: s.grid.focus,
    })
}
impl Search {
    pub(super) fn searching(&self) -> bool {
        self.pending.is_some() || self.due.is_some()
    }
    pub(super) fn matches(&self, s: &Workspace) -> bool {
        self.signature.is_some() && self.signature == signature(s)
    }
}
impl Workspace {
    pub(crate) fn poll_palette(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        if self.commands.is_none() {
            return self.poll_palette_pick(clock, tx);
        }
        let sig = signature(self);
        let search = &mut self.palette.search;
        let mut changed = false;
        if sig != search.signature {
            *search = Search {
                due: sig.as_ref().map(|_| clock + 0.100),
                signature: sig,
                ..Default::default()
            };
            changed = true;
        }
        let Some(due) = search.due else {
            return changed;
        };
        if clock < due {
            tx.wake_at_key(rune::WakeKey::new(0x50414c45), due);
            return changed;
        }
        self.issue_palette_search();
        true
    }
    fn issue_palette_search(&mut self) {
        let search = &mut self.palette.search;
        search.due = None;
        let Some(sig) = &search.signature else { return };
        let mut path = format!("search?q={}&limit=50", enc(&sig.term));
        for cluster in &sig.clusters {
            path.push_str("&clusters=");
            path.push_str(&enc(cluster));
        }
        self.operation_id += 1;
        search.pending = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
    }
    pub(crate) fn palette_response(&mut self, id: u64, res: &Response) -> bool {
        if self.pick_response(id, res) {
            return true;
        }
        if self.palette.search.pending != Some(id) {
            return false;
        }
        self.palette.search.pending = None;
        if !self.palette.search.matches(self) {
            return true;
        }
        self.palette.search.failed = res.is_err();
        let mut hits = res
            .as_ref()
            .map(|v| {
                list(v, "results")
                    .iter()
                    .take(50)
                    .filter_map(|hit| indexed(self, hit))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if self.palette.clusters.is_empty() {
            let current = &self.desk.current().cluster;
            hits.sort_by_key(|cmd| (cmd.cluster != *current, cmd.kind_name()));
        }
        self.palette.search.hits = hits;
        self.command_index = 0;
        self.palette.actions = None;
        true
    }
}

fn indexed(s: &Workspace, hit: &Value) -> Option<Command> {
    let r = &hit["resource"];
    let cluster = val(r, "cluster");
    if !available(s, cluster) || !s.palette.includes(cluster) {
        return None;
    }
    let name = val(r, "name");
    let ns = val(r, "namespace");
    let kind = val(r, "kind");
    let resource = val(r, "resource");
    let definition = kind == "KindDefinition";
    let key = if definition { name } else { kind };
    let k = KINDS.into_iter().find(|k| {
        (k.3.eq_ignore_ascii_case(key) || k.1.eq_ignore_ascii_case(key))
            && (resource.is_empty() || resource == k.1)
            && (val(r, "group").is_empty() || val(r, "group") == k.2)
            && (val(r, "apiVersion").is_empty()
                || val(r, "apiVersion") == k.api_version()
                || val(r, "apiVersion") == k.version())
            && (val(r, "version").is_empty() || val(r, "version") == k.version())
    })?;
    if definition {
        return Some(Command::kind(cluster, k));
    }
    if !object_name(name, k.2 == "rbac.authorization.k8s.io")
        || k.namespaced() != !ns.is_empty()
        || (!ns.is_empty() && (ns.len() > 63 || ns.contains('.') || !object_name(ns, false)))
    {
        return None;
    }
    let mut row = Command::resource(cluster, k, ns, name, None);
    row.stale = hit["stale"] == true;
    row.indexed_at = hit["indexedAt"].as_i64().unwrap_or_default().max(0) / 1000;
    row.group = category(k, val(r, "category"));
    Some(row)
}
fn object_name(name: &str, rbac: bool) -> bool {
    !name.is_empty()
        && name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|c| {
                    c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || c == b'-'
                        || rbac && (c.is_ascii_uppercase() || matches!(c, b'_' | b':'))
                })
        })
}

fn category(k: Kind, raw: &str) -> &'static str {
    const KNOWN: [&str; 9] = [
        "Workloads",
        "Networking",
        "Configuration",
        "Storage",
        "Security",
        "Autoscaling",
        "Policy",
        "Cluster",
        "Other",
    ];
    if let Some(name) = KNOWN.into_iter().find(|n| *n == raw) {
        return name;
    }
    match k.1 {
        "pods" | "deployments" | "statefulsets" | "daemonsets" | "jobs" | "cronjobs"
        | "replicasets" => "Workloads",
        "services" | "endpoints" | "ingresses" | "ingressclasses" | "gatewayclasses"
        | "gateways" | "httproutes" | "networkpolicies" => "Networking",
        "configmaps" | "secrets" | "resourcequotas" | "limitranges" => "Configuration",
        "persistentvolumes" | "persistentvolumeclaims" | "storageclasses" | "volumeattachments" => {
            "Storage"
        }
        "roles" | "rolebindings" | "clusterroles" | "clusterrolebindings" | "serviceaccounts" => {
            "Security"
        }
        "horizontalpodautoscalers" => "Autoscaling",
        "poddisruptionbudgets" => "Policy",
        "nodes" | "namespaces" | "priorityclasses" | "customresourcedefinitions" => "Cluster",
        _ => "Other",
    }
}
pub(super) fn default_category(k: Kind) -> &'static str {
    category(k, "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn remote_quick_action_matches_target_context_and_watch() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.search_commands();
        s.demo = false;
        s.desk.ready = true;
        let (sender, rx) = std::sync::mpsc::channel();
        s.desk.tx = Some(sender);
        s.palette_context(None);
        s.commands = Some(TextEdit::new("remote-api"));
        s.palette.search.signature = signature(&s);
        s.issue_palette_search();
        let Ok(Request::Operation(id, path, None)) = rx.try_recv() else {
            panic!("missing read")
        };
        assert_eq!(path, format!("search?q={}&limit=50", enc("remote-api")));
        let hit = json!({"resource":{"kind":"Pod","namespace":"shop","name":"remote-api","cluster":"demo-east"}});
        s.panel_response(id, Ok(json!({"results":[hit]})));
        let result = commands(&s)
            .into_iter()
            .find(|r| r.cluster == "demo-east")
            .unwrap();
        assert_eq!(s.desk.current().cluster, "demo-west");
        assert!(rx.try_recv().is_err());
        assert!(result.quick_actions().contains(&"Delete"));
        result.run(&mut s, Some("Delete"));
        assert_eq!(s.desk.current().cluster, "demo-east");
        let mut token = None;
        for req in rx.try_iter() {
            match req {
                Request::Operation(id, path, None) if path.starts_with("cluster/resource/") => {
                    assert!(path.ends_with(&format!(
                        "/Pod/shop/{}?cluster={}&fresh=1",
                        enc("remote-api"),
                        enc("demo-east")
                    )));
                    token = Some(id);
                }
                Request::Manage(_, engine::Method::Post, path, body) => {
                    assert_eq!(path, "clusters/status/batch");
                    assert_eq!(body["cachedOnly"], true);
                }
                Request::Operation(_, _, Some(_))
                | Request::Manage(_, engine::Method::Put | engine::Method::Delete, _, _)
                | Request::Console(..) => panic!("unexpected operation"),
                _ => (),
            }
        }
        let response = Ok(
            json!({"apiVersion":"v1","kind":"Pod","metadata":{"name":"remote-api","namespace":"shop","uid":"east-id"}}),
        );
        s.panel_response(token.expect("fresh read"), response);
        s.finish_palette_pick();
        assert_eq!(s.panel.page, Page::Closed);
        let watch = s.desk.watch_id;
        let row = json!({"name":"remote-api","namespace":"shop","kind":"Pod","uid":"east-id","resourceVersion":"1"});
        // An identity read alone cannot open a confirmation panel.
        s.receive(vec![
            engine::Update::Stream(
                watch,
                Ok(json!({"type":"bulk_list","epoch":1,"items":[row]})),
            ),
            engine::Update::Stream(
                watch,
                Ok(json!({"type":"sync_complete","epoch":1,"itemCount":1})),
            ),
        ]);
        assert_eq!(s.panel.page, Page::Delete);
        assert_eq!(s.panel.cluster, "demo-east");
        assert_eq!(s.panel.target["uid"], "east-id");
        assert!(s.panel.pending.is_none());
    }
    #[test]
    fn scoped_reads_discard_older_queries_and_unknown_clusters() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.search_commands();
        s.demo = false;
        s.desk.ready = true;
        let (sender, rx) = std::sync::mpsc::channel();
        s.desk.tx = Some(sender);
        s.commands = Some(TextEdit::new("web & api"));
        s.palette.search.signature = signature(&s);
        s.issue_palette_search();
        let Ok(Request::Operation(token, path, None)) = rx.try_recv() else {
            panic!("missing read")
        };
        assert_eq!(
            path,
            format!(
                "search?q={}&limit=50&clusters={}",
                enc("web & api"),
                enc("demo-west")
            )
        );
        let response = Ok(json!({"results":[
        {"resource":{"kind":"Pod","cluster":"demo-west","name":"web","namespace":"shop","annotations":{"sensitive":"discard"}},"stale":true,"indexedAt":135000},
        {"resource":{"kind":"Pod","cluster":"unknown","name":"web","namespace":"shop"}},
        {"resource":{"kind":"Pod","cluster":"demo-east","name":"web","namespace":"shop"}},
        {"resource":{"kind":"Pod","cluster":"demo-west","name":"../escape","namespace":"shop"}},
        {"resource":{"kind":"Pod","cluster":"demo-west","name":"web","group":"apps","namespace":"shop"}}]}));
        s.commands = Some(TextEdit::new("another"));
        assert!(s.palette_response(token, &response));
        assert!(s.palette.search.hits.is_empty());
        s.palette.search.signature = signature(&s);
        s.issue_palette_search();
        let Ok(Request::Operation(current, _, None)) = rx.try_recv() else {
            panic!("missing read")
        };
        assert!(!s.palette_response(token, &response));
        assert!(s.palette_response(current, &response));
        assert_eq!(s.palette.search.hits.len(), 1);
        let first = &s.palette.search.hits[0];
        assert!(first.stale);
        assert_eq!(first.indexed_at, 135);
        assert!(first.quick_actions().is_empty());
        s.commands = Some(TextEdit::new(">compare"));
        assert!(signature(&s).is_none());
        assert!(rx.try_recv().is_err());
    }
}
