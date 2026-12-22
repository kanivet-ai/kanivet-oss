//! UID-bound, read-only application trees. Requests are retired on a tab or
//! context change. A Trace never replaces the parent resource tree.
use super::*;
use crate::inspection::Link;
use std::time::Instant;

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Value>,
    pub folded: BTreeSet<String>,
    pub trace: Option<Trace>,
    pub error: Option<String>,
    pub loaded: bool,
    last: Option<Instant>,
    pending: Option<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct Trace {
    group: String,
    version: String,
    kind: String,
    ns: String,
    name: String,
    nodes: Vec<Value>,
    pub folded: BTreeSet<String>,
}
impl Trace {
    pub fn from_catalog(f: &Panel, item: &Value) -> Option<Self> {
        if f.page != Catalog || val(item, "uid").is_empty() || item["uid"] != f.focus {
            return None;
        }
        Self::from_node(
            &json!({"group":f.target["group"],"version":f.target["version"],"kind":f.target["kind"],"namespace":item["namespace"],"name":item["name"]}),
        )
    }
    pub fn from_node(v: &Value) -> Option<Self> {
        let group = val(v, "group");
        let version = val(v, "version");
        let kind = val(v, "kind");
        let ns = val(v, "namespace");
        let name = val(v, "name");
        // Crossplane claims and XRs may use custom API groups.
        let dns = |x: &str| Link::core("Pod", x, "default").valid();
        if v["exists"] == false
            || !dns(group)
            || !group.contains('.')
            || group.ends_with(".k8s.io")
            || !dns(version)
            || kind.is_empty()
            || kind.len() > 128
            || !kind.bytes().all(|b| b.is_ascii_alphanumeric())
            || !dns(name)
            || (!ns.is_empty() && !dns(ns))
        {
            return None;
        }
        Some(Self {
            group: group.into(),
            version: version.into(),
            kind: kind.into(),
            ns: ns.into(),
            name: name.into(),
            nodes: Vec::new(),
            folded: BTreeSet::new(),
        })
    }
    fn path(&self, cluster: &str) -> String {
        let ns = if self.ns.is_empty() { "_" } else { &self.ns };
        format!(
            "cluster/crossplane/trace/{}/{}/{}/{}/{}?cluster={}",
            enc(&self.group),
            enc(&self.version),
            enc(&self.kind),
            enc(ns),
            enc(&self.name),
            enc(cluster)
        )
    }
    fn matches(&self, v: &Value) -> bool {
        v["kind"] == self.kind
            && v["name"] == self.name
            && val(v, "namespace") == self.ns
            && v["apiVersion"] == format!("{}/{}", self.group, self.version)
    }
}
impl Graph {
    pub fn pending_request(&self) -> bool {
        self.pending.is_some()
    }
    pub fn nodes(&self) -> &[Value] {
        self.trace
            .as_ref()
            .map_or_else(|| self.nodes.as_slice(), |t| t.nodes.as_slice())
    }
    pub fn closed(&self, id: &str, depth: usize) -> bool {
        self.trace.as_ref().map_or_else(
            || self.folded.contains(id),
            |t| (depth >= 2) ^ t.folded.contains(id),
        )
    }
    pub fn toggle(&mut self, id: &str) {
        if let Some(t) = &mut self.trace {
            toggle(&mut t.folded, id)
        } else {
            toggle(&mut self.folded, id)
        }
    }
}
pub fn resource_link(v: &Value) -> Option<Link> {
    if v["exists"] == false {
        return None;
    }
    let mut link = Link::core(val(v, "kind"), val(v, "name"), val(v, "namespace"));
    let group = val(v, "group");
    link.api = if !val(v, "apiVersion").is_empty() {
        val(v, "apiVersion").into()
    } else if group.is_empty() {
        val(v, "version").into()
    } else {
        format!("{group}/{}", val(v, "version"))
    };
    link.uid = val(v, "uid").into();
    link.valid().then_some(link)
}

impl Panel {
    fn relationship_uid(&self) -> &str {
        if self.page == Catalog {
            &self.focus
        } else {
            val(&self.target, "uid")
        }
    }
    fn relationship_path(&self) -> Option<String> {
        if self.page == Catalog && self.pending.is_none() {
            let row = list(&self.data, "items")
                .iter()
                .find(|r| r["uid"] == self.focus)?;
            let refreshed = Trace::from_catalog(self, row)?.path(&self.cluster);
            let requested = self.argo.graph.trace.as_ref()?.path(&self.cluster);
            return (requested == refreshed).then_some(requested);
        }
        if self.page != Argo
            || self.section != "topology"
            || self.target.is_null()
            || self.argo.review.is_some()
            || self.pending.is_some()
        {
            return None;
        }
        if let Some(t) = &self.argo.graph.trace {
            return Some(t.path(&self.cluster));
        }
        let app = Link::core("Pod", self.name(), self.ns());
        if !app.valid() || val(&self.target, "uid").is_empty() {
            return None;
        }
        Some(format!(
            "cluster/argo/applications/{}/{}/topology?cluster={}&uid={}",
            enc(self.ns()),
            enc(self.name()),
            enc(&self.cluster),
            enc(val(&self.target, "uid"))
        ))
    }
}
impl Workspace {
    pub fn show_trace(&mut self, trace: Option<Trace>) {
        let f = &mut self.panel;
        if f.page == Catalog {
            f.argo.poll = None;
            f.argo.graph = Default::default();
            f.argo.graph.trace = trace;
            if f.argo.graph.trace.is_some() {
                if f.relationship_path().is_none() {
                    f.argo.graph.trace = None;
                    return;
                }
                self.poll_application_tree(true)
            }
            return;
        }
        if f.page != Argo || f.section != "topology" || f.argo.review.is_some() {
            return;
        }
        f.argo.poll = None;
        let g = &mut f.argo.graph;
        g.trace = trace;
        g.pending = None;
        g.error = None;
        g.loaded = g.trace.is_none() && !g.nodes.is_empty();
        self.poll_application_tree(true)
    }
    pub fn poll_application_tree(&mut self, force: bool) {
        let f = &mut self.panel;
        if f.argo.poll.is_some() || self.desk.current().cluster != f.cluster || !self.desk.ready {
            return;
        }
        let Some(path) = f.relationship_path() else {
            return;
        };
        let uid = f.relationship_uid().to_owned();
        let g = &mut f.argo.graph;
        let interval = if g.trace.is_some() { 10 } else { 15 };
        if !force && g.last.is_some_and(|t| t.elapsed().as_secs() < interval) {
            return;
        }
        g.last = Some(Instant::now());
        g.pending = Some((path.clone(), uid));
        if self.demo {
            let reply = if let Some(t) = &g.trace {
                json!({"trace":{"kind":t.kind,"name":t.name,"namespace":t.ns,"apiVersion":format!("{}/{}",t.group,t.version),"synced":true,"ready":true,"children":[{"kind":"Deployment","apiVersion":"apps/v1","name":"checkout","namespace":"shop","ready":false,"synced":true}]}})
            } else {
                let mut roots = Vec::new();
                for r in list(&f.target, "resources") {
                    let mut row = json!({"name":r["name"],"namespace":r["namespace"],"kind":r["kind"],"group":r["group"],"version":"v1","syncStatus":r["status"],"health":r["health.status"],"exists":true});
                    if row["kind"] == "Deployment" {
                        row["children"] = json!([{"name":"checkout-0","namespace":"shop","kind":"Pod","version":"v1","phase":"Running","ready":"1/1","exists":true}]);
                    }
                    roots.push(row);
                }
                json!({"uid":f.target["uid"],"name":f.target["name"],"namespace":f.target["namespace"],"topology":roots})
            };
            self.receive_application_tree(Ok(reply));
            return;
        }
        self.operation_id += 1;
        f.argo.poll = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
    }
    pub fn receive_application_tree(&mut self, res: Response) {
        let f = &mut self.panel;
        f.argo.poll = None;
        let Some((path, uid)) = f.argo.graph.pending.take() else {
            return;
        };
        if self.desk.current().cluster != f.cluster
            || f.relationship_path().as_ref() != Some(&path)
            || f.relationship_uid() != uid
        {
            return;
        }
        let g = &mut f.argo.graph;
        g.error = None;
        g.loaded = true;
        match res {
            Err(e) => g.error = Some(e),
            Ok(v) => {
                if let Some(t) = &mut g.trace {
                    if t.matches(&v["trace"]) {
                        t.nodes = vec![v["trace"].clone()]
                    } else {
                        g.error = Some("The trace target changed. Reopen this resource.".into())
                    }
                } else if v["uid"] == uid && key(&v) == key(&f.target) && v["topology"].is_array() {
                    g.nodes = list(&v, "topology").to_vec();
                } else {
                    g.error = Some("Application changed. Reopen it from Apps Overview.".into())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use std::sync::mpsc::{Receiver, channel};
    type Rt = rune::Runtime<Workspace>;
    fn application() -> Rt {
        let mut rt = setup("pods");
        input(&mut rt, "tree-search", "Apps Overview");
        click(&mut rt, "Apps Overview");
        click(&mut rt, "argo-open-argocd/checkout");
        rt
    }
    fn request(rx: &Receiver<Request>, path: &str) -> u64 {
        let Request::Operation(id, actual, None) = rx.try_recv().expect("expected one GET") else {
            panic!("only GET requests allowed")
        };
        assert_eq!(actual, path);
        id
    }
    #[test]
    fn application_tree_disclosure_and_navigation() {
        let mut rt = application();
        click(&mut rt, "argo-tab-Topology");
        assert_eq!(rt.state.panel.argo.graph.nodes().len(), 1);
        assert!(rt.find("argo-node-0-0").is_some());
        click(&mut rt, "argo-fold-0");
        assert!(rt.find("argo-node-0-0").is_none());
        click(&mut rt, "argo-topology-reload");
        assert!(rt.find("argo-node-0-0").is_none());
        click(&mut rt, "argo-fold-0");
        click(&mut rt, "argo-node-0-0");
        assert_eq!(rt.state.panel.page, Page::Closed);
        let link = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(
            (&*link.kind, &*link.name, &*link.namespace),
            ("Pod", "checkout-0", "shop")
        );
    }
    #[test]
    fn crossplane_trace_scope_and_stale_tree() {
        let mut rt = application();
        let (tx, rx) = channel();
        rt.update(|s, _| {
            s.demo = false;
            s.desk.tx = Some(tx.clone());
        });
        settle(&mut rt);
        click(&mut rt, "argo-tab-Topology");
        let path = "cluster/argo/applications/argocd/checkout/topology?cluster=demo%2Dwest&uid=checkout%2Did";
        let id = request(&rx, path);
        rt.update(|s,_|{
            s.poll_argo();
            assert!(rx.try_recv().is_err());
            s.panel_response(id,Ok(json!({"uid":"stale","name":"checkout","namespace":"argocd","topology":[{"kind":"Deployment"}]})));
            assert!(s.panel.argo.graph.nodes().is_empty());
            assert!(s.panel.argo.graph.error.is_some());
        });
        settle(&mut rt);
        click(&mut rt, "argo-topology-reload");
        let id = request(&rx, path);
        rt.update(|s,_|{
            s.panel_response(id,Ok(json!({"uid":"checkout-id","name":"checkout","namespace":"argocd","topology":[{"kind":"Database","group":"example.io","version":"v1","name":"db","namespace":"shop","exists":true}]})));
        });
        settle(&mut rt);
        click(&mut rt, "argo-trace-0");
        let trace = "cluster/crossplane/trace/example%2Eio/v1/Database/shop/db?cluster=demo%2Dwest";
        let id = request(&rx, trace);
        rt.update(|s,_|{
            s.panel_response(id,Ok(json!({"trace":{"kind":"Database","name":"db","namespace":"shop","apiVersion":"example.io/v1","synced":true,"ready":true,"children":[{"kind":"Deployment","apiVersion":"apps/v1","name":"checkout","namespace":"shop","ready":false,"synced":true}]}})));
        });
        settle(&mut rt);
        assert!(rt.find("argo-node-0-0").is_some());
        click(&mut rt, "argo-fold-0");
        assert!(rt.find("argo-node-0-0").is_none());
        click(&mut rt, "argo-trace-back");
        let stale = request(&rx, path);
        click(&mut rt, "argo-tab-Resources");
        rt.update(|s,_|{
            s.panel_response(stale,Ok(json!({"uid":"checkout-id","name":"checkout","namespace":"argocd","topology":[{"name":"old"}]})));
            assert!(s.panel.argo.graph.nodes().is_empty());
            assert!(rx.try_recv().is_err());
        });
    }

    #[test]
    fn catalog_trace_preserves_listing_and_ignores_late_reads() {
        let mut rt = setup("pods");
        rt.update(|s,_|{
            s.open_target(Catalog,json!({"name":"buckets","kind":"Bucket","group":"storage.example.io","version":"v1"}));
            s.panel.data=json!({"items":[{"name":"bucket-a","uid":"uid-1","resourceVersion":"14"}]});
        });
        settle(&mut rt);
        click(&mut rt, "object-0");
        click(&mut rt, "catalog-trace-0");
        assert!(rt.find("argo-node-0-0").is_some());
        click(&mut rt, "argo-trace-back");
        assert!(rt.find("catalog-trace-0").is_some());
        let (tx, rx) = channel();
        rt.update(|s, _| {
            s.demo = false;
            s.desk.tx = Some(tx.clone());
        });
        settle(&mut rt);
        click(&mut rt, "catalog-trace-0");
        let path = "cluster/crossplane/trace/storage%2Eexample%2Eio/v1/Bucket/%5F/bucket%2Da?cluster=demo%2Dwest";
        let stale = request(&rx, path);
        rt.update(|s, _| {
            s.poll_argo();
            assert!(rx.try_recv().is_err());
        });
        click(&mut rt, "argo-trace-back");
        rt.update(|s,_|{
            s.panel_response(stale, Ok(json!({"trace":{"kind":"Bucket","apiVersion":"storage.example.io/v1","name":"bucket-a","ready":true}})));
            assert!(s.panel.argo.graph.trace.is_none());
            assert_eq!(s.panel.focus,"uid-1");
            assert_eq!(s.panel.data["items"][0]["name"],"bucket-a");
        });
        click(&mut rt, "catalog-trace-0");
        rt.update(|s,_|{
            let id=request(&rx,path);
            s.panel_response(id, Ok(json!({"trace":{"kind":"Bucket","apiVersion":"storage.example.io/v1","name":"other","ready":true}})));
            assert!(s.panel.argo.graph.nodes().is_empty());
            assert!(s.panel.argo.graph.error.is_some());
        });
    }
}
