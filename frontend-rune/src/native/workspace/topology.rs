//! Topology navigation and controls belong to the owning cluster and center pane.
use super::*;
use std::collections::BTreeSet;
use std::time::Instant;

#[derive(Clone, PartialEq)]
pub struct Location {
    pub ns: String,
    pub target: Value,
}
impl Location {
    pub fn from_node(n: &Value) -> Self {
        let version = val(n, "version");
        let version = if version.is_empty() { "v1" } else { version };
        let group = val(n, "group");
        let api = if group.is_empty() {
            version.to_string()
        } else {
            format!("{group}/{version}")
        };
        let mut target = n.clone();
        target["apiVersion"] = json!(api);
        Self {
            ns: val(n, "namespace").into(),
            target,
        }
    }
    pub fn namespace(ns: &str) -> Self {
        Self {
            ns: ns.into(),
            target: Value::Null,
        }
    }
}
#[path = "topology_picker.rs"]
mod picker;
fn dns(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 253
        && text.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

pub struct GraphState {
    pub picker: picker::PickerState,
    pub pane: Id,
    reopen: bool,
    pub past: Vec<Location>,
    pub future: Vec<Location>,
    pub selected: String,
    pub each_pod: bool,
    pub ungrouped: BTreeSet<String>,
    pub hidden: BTreeSet<&'static str>,
    pub expanded: BTreeSet<String>,
    pub menu: bool,
    pub idle: bool,
    pub minimap: bool,
    pub unused: bool,
    pub show_system: bool,
    pub collapsed: bool,
    pub fit: bool,
    pub pan: (f32, f32),
    pub moving_from: (f32, f32),
    pub refreshed: Instant,
}
impl Default for GraphState {
    fn default() -> Self {
        Self {
            pane: 0,
            picker: Default::default(),
            reopen: false,
            past: vec![],
            future: vec![],
            selected: String::new(),
            each_pod: false,
            ungrouped: BTreeSet::new(),
            hidden: BTreeSet::from(["Nodes"]),
            expanded: BTreeSet::new(),
            menu: false,
            idle: false,
            minimap: false,
            unused: false,
            show_system: false,
            collapsed: false,
            fit: false,
            pan: (0., 0.),
            moving_from: (0., 0.),
            refreshed: Instant::now(),
        }
    }
}
// Only save the resource address and explicit view controls. A graph target
// can contain an entire node, including status and arbitrary server fields.
pub(crate) fn snapshot(active: Option<&Panel>, grid: &Grid, cluster: &str) -> Option<Value> {
    let current = active.filter(|panel| panel.page == Page::Topology);
    let panel = current.or(grid.topology.as_deref())?;
    let graph = &panel.graph;
    if panel.cluster != cluster || !grid.leaves.contains_key(&graph.pane) {
        return None;
    }
    let resource = (!panel.target.is_null()).then(|| {
        json!({
            "kind":panel.kind(), "name":panel.name(), "apiVersion":val(&panel.target,"apiVersion")
        })
    });
    Some(json!({
        "pane":graph.pane, "active":current.is_some() || graph.reopen,
        "namespace":panel.namespace, "resource":resource,
        "zoom":panel.zoom, "fit":graph.fit, "pan":graph.pan,
        "expand":panel.expand_neighbors, "collapsed":graph.collapsed,
        "minimap":graph.minimap, "unused":graph.unused, "system":graph.show_system,
        "idle":graph.idle, "hidden":graph.hidden,"eachPod":graph.each_pod
    }))
}

// A malformed saved graph must not invalidate an otherwise usable cluster.
pub(crate) fn unpack(cluster: &str, pane: Id, saved: &Value) -> Option<Box<Panel>> {
    let ns = saved["namespace"].as_str()?;
    if !ns.is_empty() && !dns(ns) {
        return None;
    }
    let mut panel = Box::new(Panel {
        page: Page::Topology,
        cluster: cluster.into(),
        namespace: ns.into(),
        zoom: (saved["zoom"].as_f64().unwrap_or(1.) as f32).clamp(0.25, 2.),
        ..Default::default()
    });
    let resource = saved.get("resource")?;
    if !resource.is_null() {
        let kind = val(resource, "kind");
        let name = val(resource, "name");
        let api = val(resource, "apiVersion");
        let (group, version) = api.split_once('/').unwrap_or(("", api));
        if !dns(name)
            || kind.is_empty()
            || kind.len() > 128
            || !kind.bytes().all(|b| b.is_ascii_alphanumeric())
            || (!group.is_empty() && !dns(group))
            || !dns(version)
            || api.starts_with('/')
        {
            return None;
        }
        panel.target = json!({"namespace":ns,"kind":kind,"name":name,"apiVersion":api});
        panel.focus = format!("{kind}/{ns}/{name}");
        panel.expand_neighbors = saved["expand"] == true;
        panel.graph.collapsed = saved["collapsed"] == true;
    }
    let graph = &mut panel.graph;
    graph.pane = pane;
    graph.reopen = saved["active"] == true;
    graph.fit = saved["fit"] == true;
    graph.minimap = saved["minimap"] == true;
    graph.unused = saved["unused"] == true;
    graph.show_system = saved["system"] == true;
    graph.idle = saved["idle"] == true;
    graph.each_pod = saved["eachPod"] == true;
    let offset = |v: &Value| v.as_f64().filter(|x| x.abs() <= 500000.).unwrap_or(0.) as f32;
    graph.pan = (offset(&saved["pan"][0]), offset(&saved["pan"][1]));
    if let Some(hidden) = saved["hidden"].as_array() {
        graph.hidden = [
            "Network",
            "Workloads",
            "Pods",
            "Config",
            "Storage",
            "Policy",
            "Nodes",
        ]
        .into_iter()
        .filter(|category| hidden.iter().any(|entry| entry == *category))
        .collect();
    }
    Some(panel)
}

impl Panel {
    pub fn location(&self) -> Location {
        Location {
            ns: self.namespace.clone(),
            target: self.target.clone(),
        }
    }
    pub fn reset_viewport(&mut self, fit: bool) {
        self.graph.pan = (0., 0.);
        self.graph.fit = fit;
        self.zoom = 1.;
    }
}
impl Workspace {
    pub fn topology_on(&self, pane: Id) -> bool {
        self.panel.page == Page::Topology
            && (self.panel.graph.pane == pane
                || (!self.grid.leaves.contains_key(&self.panel.graph.pane)
                    && self.grid.focus == pane))
    }
    pub fn freeze_topology(&mut self) {
        let active = self.panel.page == Page::Topology;
        self.park_topology();
        if let Some(panel) = &mut self.grid.topology {
            panel.graph.reopen = active;
        }
    }
    // Only thaw_grid calls this after switching to a known context. Merely
    // unpacking saved sessions, including in --picker, starts no requests.
    pub fn thaw_topology(&mut self) {
        if self.desk.ready
            && self.desk.picker.is_none()
            && let Some(panel) = &self.grid.topology
            && panel.graph.reopen
            && panel.cluster == self.desk.current().cluster
        {
            let focus = self.grid.focus;
            self.resume_topology(panel.graph.pane);
            self.grid.focus = focus;
        }
    }
    pub fn park_topology(&mut self) {
        if self.panel.page == Page::Topology {
            let mut panel = std::mem::take(&mut self.panel);
            panel.pending = None;
            panel.graph.menu = false;
            panel.graph.picker = Default::default();
            panel.filter = TextEdit::default();
            self.grid.topology = Some(Box::new(panel));
        }
    }
    pub fn resume_topology(&mut self, pane: Id) {
        if !self.park_network() {
            return;
        }
        self.park_comparison();
        if self.panel.page != Page::Closed {
            return;
        }
        if let Some(panel) = self.grid.topology.take() {
            if panel.cluster == self.desk.current().cluster {
                self.grid.focus = pane;
                self.panel = *panel;
                self.panel.graph.pane = pane;
                self.panel.graph.reopen = false;
                if self.panel.data.is_null() {
                    self.panel_load();
                }
            }
        }
    }
    pub fn poll_topology(&mut self) {
        let f = &self.panel;
        if !self.demo
            && f.page == Page::Topology
            && f.pending.is_none()
            && self.desk.ready
            && f.graph.refreshed.elapsed()
                >= Duration::from_secs(if f.namespace.is_empty() { 10 } else { 5 })
        {
            self.panel_load()
        }
    }
    fn show_topology(&mut self, next: Location) {
        let f = &mut self.panel;
        f.namespace = next.ns;
        f.target = next.target;
        f.focus = if f.target.is_null() {
            String::new()
        } else {
            format!("{}/{}/{}", f.kind(), f.ns(), f.name())
        };
        f.filter = TextEdit::default();
        f.graph.selected.clear();
        f.graph.picker = Default::default();
        f.graph.collapsed = false;
        f.graph.expanded.clear();
        f.graph.ungrouped.clear();
        f.graph.menu = false;
        f.expand_neighbors = false;
        f.data = Value::Null;
        f.reset_viewport(false);
        self.panel_load();
    }
    pub fn navigate_graph(&mut self, dest: Location) {
        let current = self.panel.location();
        if self.panel.page != Page::Topology || self.panel.pending.is_some() || dest == current {
            return;
        }
        self.panel.graph.future.clear();
        self.panel.graph.past.push(current);
        if self.panel.graph.past.len() > 64 {
            self.panel.graph.past.remove(0);
        }
        self.show_topology(dest);
    }
    pub fn graph_history(&mut self, back: bool) {
        if self.panel.page != Page::Topology || self.panel.pending.is_some() {
            return;
        }
        let current = self.panel.location();
        let g = &mut self.panel.graph;
        let (from, to) = if back {
            (&mut g.past, &mut g.future)
        } else {
            (&mut g.future, &mut g.past)
        };
        if let Some(next) = from.pop() {
            to.push(current);
            self.show_topology(next)
        }
    }
    pub fn expand_graph(&mut self) {
        if self.panel.pending.is_some() {
            return;
        }
        self.panel.graph.menu = false;
        self.panel.graph.collapsed = false;
        self.panel.graph.expanded.clear();
        self.panel.expand_neighbors = !self.panel.expand_neighbors;
        self.panel.reset_viewport(false);
        self.panel_load();
    }
    pub fn toggle_neighbor(&mut self, id: &str) {
        let f = &mut self.panel;
        if f.pending.is_some() {
            return;
        }
        f.graph.selected.clear();
        if f.focus == id {
            f.graph.collapsed = !f.graph.collapsed;
            return;
        }
        if f.expand_neighbors {
            f.expand_neighbors = false;
            f.graph.expanded = list(&f.data, "nodes")
                .iter()
                .filter_map(|v| v["id"].as_str())
                .filter(|&key| key != id && key != f.focus)
                .map(str::to_owned)
                .collect();
        } else if !f.graph.expanded.remove(id) {
            f.graph.expanded.insert(id.into());
            if f.graph.expanded.len() == 1 {
                self.panel_load();
            }
        }
    }
    pub fn topology_key(&mut self, e: &rune::KeyEvent) -> bool {
        if e.is_command('[') || e.is_command(']') {
            self.graph_history(e.is_command('['));
            return true;
        }
        if e.is_command('w') {
            self.panel_close();
            return true;
        }
        if e.key == Key::Escape {
            let f = &mut self.panel;
            if f.graph.menu {
                f.graph.menu = false;
            } else if !f.filter.text.is_empty() {
                f.filter = TextEdit::default();
            } else if !f.graph.selected.is_empty() {
                f.graph.selected.clear();
            } else {
                self.panel_close()
            }
            return true;
        }
        self.panel_key(e)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Workspace, fixture,
        tests::{click, input, settle},
        view,
    };
    use rune::{Env, Key, KeyEvent, Runtime};

    fn setup() -> Runtime<Workspace> {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        click(&mut rt, "topology");
        rt
    }

    fn picker(mut session: serde_json::Value) -> Workspace {
        let mut s = Workspace::default();
        fixture::open(&mut s, "picker", true);
        session["reopen"] = false.into();
        s.previous_session = Some(session);
        s.receive(vec![]);
        s.poll_topology();
        assert!(s.desk.current().cluster.is_empty());
        assert!(s.grid.topology.is_none());
        assert!(s.panel.pending.is_none());
        assert_eq!(s.panel.page, crate::Page::Closed);
        s
    }

    #[test]
    fn topology_session_only_restores_references_and_controls() {
        let mut rt = setup();
        click(&mut rt, "zoom-in");
        click(&mut rt, "minimap");
        click(&mut rt, "expand-neighbors");
        let s = &mut rt.state;
        s.panel.graph.pan = (14., -32.);
        s.panel.graph.hidden.insert("Policy");
        s.panel.filter = rune::TextEdit::new("not-on-disk");
        s.panel.data["secret"] = "not-on-disk".into();
        s.panel.target["status"] = "not-on-disk".into();
        s.panel.graph.selected = "not-on-disk".into();
        let data = crate::session::snapshot(s);
        let text = data.to_string();
        assert!(!text.contains("not-on-disk"));
        assert!(!text.contains("checkout-worker"));
        let mut restored = picker(serde_json::from_str(&text).unwrap());
        crate::session::restore(&mut restored);
        assert!(restored.topology_on(0));
        assert_eq!(s.panel.focus, restored.panel.focus);
        assert_eq!(s.panel.zoom, restored.panel.zoom);
        assert_eq!(s.panel.graph.pan, restored.panel.graph.pan);
        assert!(restored.panel.graph.minimap);
        assert!(restored.panel.graph.hidden.contains("Policy"));
        assert!(restored.panel.expand_neighbors);
        assert!(restored.panel.data["secret"].is_null());
        assert!(restored.panel.data["nodes"].as_array().unwrap().len() > 3);
        assert!(restored.panel.filter.text.is_empty());
    }

    #[test]
    fn topology_session_remaps_split_pane_and_preserves_focus() {
        let mut rt = setup();
        let s = &mut rt.state;
        s.panel_close();
        s.split(0, false);
        s.resource_topology();
        let old_pane = s.panel.graph.pane;
        assert_ne!(old_pane, 0);
        s.grid.focus = 0;
        let mut fresh = picker(crate::session::snapshot(s));
        fresh.new_id();
        crate::session::restore(&mut fresh);
        let pane = fresh.panel.graph.pane;
        assert!(fresh.grid.leaves.contains_key(&pane));
        assert_ne!(pane, old_pane);
        assert!(fresh.topology_on(pane));
        assert!(!fresh.topology_on(0));
        assert_eq!(fresh.grid.focus, 0);
    }

    #[test]
    fn topology_session_parked_until_requested_and_invalid_scope_ignored() {
        let mut rt = setup();
        click(&mut rt, "scope-apps");
        click(&mut rt, "active-list");
        let mut data = crate::session::snapshot(&rt.state);
        let mut s = picker(data.clone());
        crate::session::restore(&mut s);
        assert!(!s.topology_on(0));
        assert!(s.grid.topology.as_ref().unwrap().data.is_null());
        s.resume_topology(0);
        assert_eq!(s.panel.namespace, "shop");
        assert!(s.panel.target.is_null());
        assert!(!s.panel.data.is_null());
        data["tabs"][0]["topology"]["namespace"] = "../invalid".into();
        let mut s = picker(data);
        crate::session::restore(&mut s);
        assert_eq!(s.desk.current().cluster, "demo-west");
        assert!(s.grid.topology.is_none());
    }

    #[test]
    fn topology_session_inactive_cluster_defers_loading_until_selected() {
        let mut rt = setup();
        click(&mut rt, "scope-cluster");
        click(&mut rt, "new-tab");
        click(&mut rt, "choice-demo-east");
        let mut s = picker(crate::session::snapshot(&rt.state));
        crate::session::restore(&mut s);
        assert_eq!(s.desk.current().cluster, "demo-east");
        assert!(!s.topology_on(0));
        assert!(
            s.saved["demo-west"]
                .topology
                .as_ref()
                .unwrap()
                .data
                .is_null()
        );
        s.switch(0);
        assert!(s.topology_on(0));
        assert_eq!(s.panel.cluster, "demo-west");
        assert!(s.panel.namespace.is_empty());
        assert!(s.panel.data["namespaces"].is_array());
    }

    #[test]
    fn topology_zoom_filters_and_neighbors() {
        let mut rt = setup();
        assert!(rt.state.topology_on(rt.state.grid.focus));
        assert!(rt.find("node-2").is_some());
        assert!(rt.find("node-3").is_none());
        click(&mut rt, "zoom-in");
        assert!(rt.state.panel.zoom > 1.);
        click(&mut rt, "zoom-fit");
        assert!(rt.state.panel.graph.fit);
        click(&mut rt, "minimap");
        assert!(rt.state.panel.graph.minimap);
        click(&mut rt, "neighbors-0");
        assert!(rt.find("node-3").is_some());
        click(&mut rt, "neighbors-0");
        assert!(rt.find("node-3").is_none());
        click(&mut rt, "graph-filter");
        click(&mut rt, "graph-check-Network");
        assert!(rt.state.panel.graph.hidden.contains("Network"));
        assert!(rt.find("node-2").is_none());
        click(&mut rt, "graph-check-Network");
        click(&mut rt, "graph-filter");
        assert!(rt.find("node-2").is_some());
        input(&mut rt, "topo-search", "pod");
        assert!(rt.find("topo-pick-0").is_some());
        assert!(rt.find("node-1").is_some());
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("node-2").is_some());
    }

    #[test]
    fn topology_inspect_preserves_graph_and_checks_identity() {
        let mut rt = setup();
        click(&mut rt, "node-2");
        click(&mut rt, "open-node");
        assert!(rt.state.grid.topology.is_some());
        assert_eq!(
            rt.state.desk.item().unwrap().name,
            "checkout-api-756bc8fc45-qw6vz"
        );
        click(&mut rt, "topology-tab");
        assert!(rt.find("node-2").is_some());
        click(&mut rt, "expand-neighbors");
        assert!(rt.find("node-3").is_some());
        click(&mut rt, "expand-neighbors");
        assert!(rt.find("node-3").is_none());
    }

    #[test]
    fn topology_history_and_tab_switching() {
        let mut rt = setup();
        click(&mut rt, "scope-cluster");
        assert!(rt.state.panel.namespace.is_empty());
        click(&mut rt, "namespace-shop");
        assert!(rt.state.panel.target.is_null());
        click(&mut rt, "node-0");
        assert!(!rt.state.panel.graph.selected.is_empty());
        click(&mut rt, "topo-back");
        assert!(rt.state.panel.namespace.is_empty());
        click(&mut rt, "topo-forward");
        assert_eq!(rt.state.panel.namespace, "shop");
        click(&mut rt, "scope-resource");
        assert!(!rt.state.panel.target.is_null());
        click(&mut rt, "active-list");
        assert!(!rt.state.topology_on(rt.state.grid.focus));
        click(&mut rt, "topology-tab");
        assert!(rt.state.topology_on(rt.state.grid.focus));
        assert!(rt.find("node-2").is_some());
        click(&mut rt, "panel-close");
        assert!(rt.find("topology-tab").is_none());
    }
}
