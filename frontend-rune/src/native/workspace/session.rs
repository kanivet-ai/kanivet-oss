// Persist references and controls only. Never serialize a Desk, a watch, a
// kubeconfig, a resource body, a log message or a log query.
use super::*;
use inventory::{Sort, list, val};
use panes::{Choices, Leaf, LogTab, Node};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn tree(n: &Node) -> Value {
    match n {
        Node::Leaf(id) => json!(id),
        Node::Split {
            horizontal,
            ratio,
            a,
            b,
            ..
        } => json!({"horizontal":horizontal,"ratio":ratio,"a":tree(a),"b":tree(b)}),
    }
}
fn selection(t: &Tab, d: Option<&Desk>) -> Value {
    if let Some(item) = d.and_then(Desk::item) {
        json!([item.key, item.uid])
    } else if let Some((key, uid, _)) = t.parked() {
        json!([key, uid])
    } else {
        Value::Null
    }
}
fn cluster(tab: &Tab, desk: Option<&Desk>, g: &Grid, active: Option<&actions::Panel>) -> Value {
    let mut leaves = vec![];
    for (pane, leaf) in &g.leaves {
        let mut tabs = vec![];
        for id in &leaf.tabs {
            let d = if *id == 0 { desk } else { g.lists.get(id) };
            let t = if *id == 0 { tab } else { d.unwrap().current() };
            let filter = g
                .filters
                .get(&(*id, t.kind.1))
                .map(|f| f.query.text.as_str())
                .unwrap_or_default();
            tabs.push(json!({"id":id,"kind":t.kind.1,"namespace":t.ns,"query":filter,"sort":format!("{:?}",t.sort),
                "desc":t.desc,"pinned":g.pinned.contains(id),"selected":selection(t,d)}));
        }
        leaves.push(json!({"id":pane,"active":leaf.active,"tabs":tabs}));
    }
    let streams: Vec<_> = g
        .streams
        .iter()
        .map(|tab| {
            let d = &g.lists[&tab.id];
            let container = d
                .current()
                .parked()
                .map(|(_, _, c)| c)
                .unwrap_or(&d.tail.container);
            json!({"active":g.logs==tab.id,"key":tab.key,"uid":tab.uid,"kind":d.current().kind.1,"container":container})
        })
        .collect();
    let pins: Vec<_> = g
        .pins
        .iter()
        .map(|p| json!({"id":p.id,"key":p.key,"uid":p.uid}))
        .collect();
    let mut snapshot = json!({"cluster":tab.cluster,"expanded":g.sidebar.expanded,"tree":tree(&g.root),"leaves":leaves,"focus":g.focus,"inspector":g.inspector,
        "centered":g.centered,"front":g.log_front,"collapsed":g.inspector_collapsed,"pins":pins,"streams":streams});
    snapshot["linked"] = g.inspection.snapshot();
    if g.original_promoted {
        snapshot["originalPromoted"] = json!(true);
    }
    if let Some(kind) = g.empty_selection {
        snapshot["sidebarResource"] = json!([kind.2, kind.1]);
    }
    if let Some(tab) = selection::snapshot(active, g, &tab.cluster) {
        snapshot["comparison"] = tab;
    }
    if let Some(tab) = actions::topology::snapshot(active, g, &tab.cluster) {
        snapshot["topology"] = tab;
    }
    if let Some(tab) = actions::network::tabs::snapshot(active, g, &tab.cluster) {
        snapshot["network"] = tab;
    }
    snapshot
}
pub(super) fn snapshot(s: &Workspace) -> Value {
    if s.desk.current().cluster.is_empty() {
        return s.previous_session.clone().unwrap_or_default();
    }
    let mut tabs = vec![];
    for (i, t) in s.desk.tabs.iter().enumerate() {
        if i == s.desk.active {
            tabs.push(cluster(t, Some(&s.desk), &s.grid, Some(&s.panel)))
        } else if let Some(g) = s.saved.get(&t.cluster) {
            tabs.push(cluster(t, None, g, None))
        }
    }
    for row in &mut tabs {
        if s.saved_vcluster_overview(val(row, "cluster")) {
            row["vclusterOverview"] = json!(true);
        }
    }
    json!({"version":1,"reopen":true,"active":s.desk.current().cluster,"tabs":tabs,"collapsed":s.collapsed})
}
fn id(v: &Value) -> Option<Id> {
    Id::try_from(v.as_u64()?).ok()
}
fn new_tree(
    s: &mut Workspace,
    v: &Value,
    panes: &mut BTreeMap<Id, Id>,
    depth: usize,
) -> Option<Node> {
    if depth > 20 || panes.len() > 64 {
        return None;
    }
    if let Some(old) = id(v) {
        let key = if old == 0 { 0 } else { s.new_id() };
        if panes.insert(old, key).is_some() {
            return None;
        }
        return Some(Node::Leaf(key));
    }
    Some(Node::Split {
        key: s.new_id(),
        horizontal: v["horizontal"].as_bool()?,
        ratio: (v["ratio"].as_f64()? as f32).clamp(0.05, 0.95),
        a: Box::new(new_tree(s, &v["a"], panes, depth + 1)?),
        b: Box::new(new_tree(s, &v["b"], panes, depth + 1)?),
    })
}
fn dns(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-')
}
fn unpack(s: &mut Workspace, v: &Value) -> Option<(Tab, Grid)> {
    let name = val(v, "cluster");
    let mut tab = Tab::default();
    tab.cluster = name.into();
    let mut panes = BTreeMap::new();
    let mut ids = BTreeMap::new();
    let mut g = Grid::default();
    g.inspection.restore(&v["linked"]);
    if let Some(groups) = v["expanded"].as_array() {
        g.sidebar.expanded = counts::CATEGORIES
            .into_iter()
            .map(|(cat, _)| cat)
            .filter(|cat| groups.iter().any(|name| name == *cat))
            .collect();
    }
    g.leaves.clear();
    g.inspector_collapsed = v["collapsed"] == true;
    g.root = new_tree(s, &v["tree"], &mut panes, 0)?;
    for item in list(v, "leaves") {
        let pane = *panes.get(&id(&item["id"])?)?;
        let mut leaf = Leaf::default();
        for r in list(item, "tabs") {
            if ids.len() >= 128 {
                return None;
            }
            let old = id(&r["id"])?;
            let n = if old == 0 { 0 } else { s.new_id() };
            if ids.insert(old, n).is_some() {
                return None;
            }
            let kind = KINDS.into_iter().find(|k| k.1 == val(r, "kind"))?;
            let mut other = s.desk.secondary(n, kind);
            let t = if n == 0 { &mut tab } else { other.tab() };
            t.cluster = name.into();
            t.kind = kind;
            let ns = val(r, "namespace");
            if !ns.is_empty() && !state::valid_namespace(ns) {
                return None;
            }
            t.ns = ns.into();
            t.sort = match val(r, "sort") {
                "Namespace" => Sort::Namespace,
                "Containers" if kind == inventory::POD => Sort::Containers,
                "Status" => Sort::Status,
                "Ready" => Sort::Ready,
                "Restarts" => Sort::Restarts,
                "Node" => Sort::Node,
                "Age" => Sort::Age,
                field if field.starts_with("Field(") => field
                    .trim_start_matches("Field(")
                    .trim_end_matches(')')
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n < inventory::resources::schema(kind).len())
                    .map_or(Sort::Name, Sort::Field),
                _ => Sort::Name,
            };
            t.desc = r["desc"] == true;
            if let (Some(key), Some(uid)) = (r["selected"][0].as_str(), r["selected"][1].as_str())
                && !uid.is_empty()
            {
                t.restore_reference(key.into(), uid.into(), None)
            }
            if n != 0 {
                g.lists.insert(n, other);
            }
            if r["pinned"] == true {
                g.pinned.insert(n);
            }
            let query = val(r, "query");
            if !query.is_empty() {
                g.filters.insert(
                    (n, kind.1),
                    Choices {
                        query: TextEdit::new(query),
                        ..Default::default()
                    },
                );
            }
            leaf.tabs.push(n);
            if id(&item["active"]) == Some(old) {
                leaf.active = Some(n)
            }
        }
        if leaf.active.is_none() {
            leaf.active = leaf.tabs.first().copied()
        }
        if g.leaves.insert(pane, leaf).is_some() {
            return None;
        }
    }
    g.original_promoted = v["originalPromoted"] == true;
    if g.leaves.len() != panes.len() || (!g.original_promoted && !g.leaves.contains_key(&0)) {
        return None;
    }
    g.focus = *panes.get(&id(&v["focus"])?)?;
    if ids.is_empty() {
        let resource = &v["sidebarResource"];
        g.empty_selection = KINDS
            .into_iter()
            .find(|k| resource[0] == k.2 && resource[1] == k.1);
    }
    g.highlighted = g
        .active()
        .or_else(|| g.leaves.values().find_map(|l| l.active))
        .unwrap_or(0);
    g.inspector = id(&v["inspector"])
        .and_then(|i| ids.get(&i).copied())
        .unwrap_or(g.highlighted);
    for pin in list(v, "pins").iter().take(128) {
        if let Some(&n) = id(&pin["id"]).and_then(|i| ids.get(&i)) {
            g.pins.push(panes::Bookmark {
                id: n,
                key: val(pin, "key").into(),
                uid: val(pin, "uid").into(),
            });
        }
    }
    for stream in list(v, "streams").iter().take(64) {
        let key = val(stream, "key");
        let uid = val(stream, "uid");
        let container = val(stream, "container");
        if uid.is_empty()
            || !key.split_once('/').is_some_and(|(ns, n)| dns(ns) && dns(n))
            || (!container.is_empty() && !dns(container))
        {
            continue;
        }
        // Snapshots from before workload tabs contained Pods only.
        let kind = stream
            .get("kind")
            .map_or("pods", |v| v.as_str().unwrap_or_default());
        let Some(kind) = resources::ALL
            .into_iter()
            .find(|k| k.1 == kind && Desk::log_resource(*k).is_some())
        else {
            continue;
        };
        let n = s.new_id();
        let mut d = s.desk.secondary(n, kind);
        d.tab().cluster = name.into();
        d.parked_stream(key.into(), uid.into(), container.into());
        g.lists.insert(n, d);
        g.streams.push(LogTab {
            id: n,
            key: key.into(),
            uid: uid.into(),
            options: Default::default(),
        });
        if g.logs == 0 || stream["active"] == true {
            g.logs = n;
        }
    }
    if g.logs != 0 {
        g.centered = id(&v["centered"]).and_then(|i| panes.get(&i).copied());
        g.log_front = g.centered.is_some() && v["front"] == true;
    }
    if let Some(&pane) = id(&v["comparison"]["pane"]).and_then(|i| panes.get(&i)) {
        g.comparison = selection::unpack(name, pane, &v["comparison"]);
    }
    if let Some(&pane) = id(&v["topology"]["pane"]).and_then(|i| panes.get(&i)) {
        g.topology = actions::topology::unpack(name, pane, &v["topology"]);
    }
    if let Some(&pane) = id(&v["network"]["pane"]).and_then(|i| panes.get(&i)) {
        g.network = actions::network::tabs::unpack(name, pane, &v["network"]);
    }
    Some((tab, g))
}
pub(super) fn restore(s: &mut Workspace) {
    if !s.desk.ready || !s.desk.current().cluster.is_empty() {
        return;
    }
    let Some(session) = s.previous_session.take() else {
        return;
    };
    let mut tabs = vec![];
    let mut grids = BTreeMap::new();
    for data in list(&session, "tabs").iter().take(64) {
        let name = val(data, "cluster");
        if grids.contains_key(name) || !s.can_restore_cluster(name) {
            continue;
        }
        if let Some((tab, grid)) = unpack(s, data) {
            grids.insert(name.to_owned(), grid);
            tabs.push(tab)
        }
    }
    let Some(active) = tabs
        .iter()
        .position(|t| t.cluster == val(&session, "active"))
    else {
        s.notice = Some("The last workspace could not be restored. Choose a cluster.".into());
        return;
    };
    for data in list(&session, "tabs").iter().take(64) {
        let name = val(data, "cluster");
        if grids.contains_key(name) {
            s.restore_vcluster(name, data["vclusterOverview"] == true)
        }
    }
    s.saved = grids;
    s.desk.tabs = tabs;
    s.desk.active = active;
    s.desk.picker = None;
    if s.saved
        .get(&s.desk.current().cluster)
        .is_some_and(|grid| grid.pane_of(0).is_some())
    {
        s.desk.watch();
    }
    s.thaw_grid();
    s.collapsed = session["collapsed"] == true;
}
