use super::*;
use crate::tests::{click, input, settle};
use rune::{Env, KeyEvent, Pick, Runtime};
use serde_json::json;

fn open(width: f32, height: f32) -> Runtime<Workspace> {
    let mut s = Workspace::default();
    crate::fixture::open(&mut s, "detail", true);
    assert!(s.demo && s.desk.tx.is_none());
    s.resource_topology();
    let mut rt = Runtime::new(s, crate::view::render, (width, height), Env::new(true, 1.));
    rt.frame(0.);
    settle(&mut rt);
    rt
}
fn press(rt: &mut Runtime<Workspace>, key: Key) {
    rt.key(KeyEvent::from(key));
    settle(rt);
}
fn pointer(rt: &mut Runtime<Workspace>, key: &str) {
    rt.update(|_, tx| tx.scroll_into_view(key));
    settle(rt);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    let hit = rt
        .element_at_with(x, y, Pick::new().interactive(true))
        .and_then(|e| e.key.as_deref().map(str::to_owned));
    assert_eq!(hit.as_deref(), Some(key), "at {x},{y}");
    click(rt, key);
}

#[test]
fn local_selection_preserves_graph_and_clears_search() {
    for (width, height) in [(1440., 900.), (900., 560.)] {
        let mut rt = open(width, height);
        let id = rt.state.panel.focus.clone();
        let hidden = rt.state.panel.graph.hidden.clone();
        input(&mut rt, "topo-search", "service");
        assert!(rt.find("topo-results").is_some());
        assert_eq!(rt.state.panel.filter.text, "service");
        assert!(rt.find("node-2").is_some());
        pointer(&mut rt, "topo-pick-0");
        assert_eq!(rt.state.panel.graph.selected, "Service/shop/checkout");
        assert_eq!(rt.state.panel.focus, id);
        assert!(rt.state.panel.graph.past.is_empty());
        assert_eq!(rt.state.panel.graph.hidden, hidden);
        assert!(rt.state.panel.filter.text.is_empty());
        assert!(rt.find("topo-results").is_none());
        assert!(rt.find("close-summary").is_some());
        assert_eq!(rt.state.operation_id, 0);
    }
}
#[test]
fn namespace_keyboard_navigation_and_escape() {
    let mut rt = open(1440., 900.);
    click(&mut rt, "all-namespaces");
    click(&mut rt, "topo-search");
    assert_eq!(rt.state.panel.graph.picker.namespaces.len(), 5);
    press(&mut rt, Key::Up);
    assert_eq!(rt.state.panel.graph.picker.active, 0);
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.panel.graph.picker.active, 1);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.panel.namespace, "kube-system");
    assert!(rt.state.panel.target.is_null());
    click(&mut rt, "topo-back");
    assert!(rt.state.panel.namespace.is_empty());
    input(&mut rt, "topo-search", "shop");
    assert_eq!(rt.state.panel.filter.text, "shop");
    assert!(rt.find("topo-results").is_some());
    press(&mut rt, Key::Escape);
    assert!(rt.state.panel.filter.text.is_empty());
    assert!(
        rt.find("topo-results").is_some(),
        "open={} namespaces={} menu={} focused={:?}",
        rt.state.panel.graph.picker.open,
        rt.state.panel.graph.picker.namespaces.len(),
        rt.state.panel.graph.menu,
        rt.elements()
            .iter()
            .filter(|e| e.focused)
            .map(|e| e.key.clone())
            .collect::<Vec<_>>()
    );
    press(&mut rt, Key::Escape);
    assert!(rt.find("topo-results").is_none());
    assert_eq!(rt.state.panel.page, Topology);
    input(&mut rt, "topo-search", "shop");
    pointer(&mut rt, "topo-pick-0");
    assert_eq!(rt.state.panel.namespace, "shop");
    assert!(rt.state.panel.target.is_null());
    assert_eq!(rt.state.operation_id, 0);
}
#[test]
fn compact_no_match_and_filter_recovery() {
    for (w, h) in [(1440., 900.), (900., 560.)] {
        let mut rt = open(w, h);
        input(&mut rt, "topo-search", "zzzzz");
        assert!(rt.find("topo-empty").is_some());
        pointer(&mut rt, "reset-graph-filter");
        assert!(rt.find("reset-graph-filter").is_none());
        assert!(rt.state.panel.filter.text.is_empty());
        input(&mut rt, "topo-search", "search");
        pointer(&mut rt, "clear-graph-filter");
        assert!(rt.find("clear-graph-filter").is_none());
        if w < 1000. {
            pointer(&mut rt, "graph-filter");
            pointer(&mut rt, "topo-fit-view");
            assert!(rt.state.panel.graph.fit);
            assert!(!rt.state.panel.graph.menu);
        }
        assert_eq!(rt.state.operation_id, 0);
    }
}
#[test]
fn grouped_member_and_replaced_local_identity() {
    let mut rt = open(1440., 900.);
    click(&mut rt, "full-graph");
    rt.update(|s,_|{
        s.panel.data=json!({"nodes":[
            {"id":"Deployment/shop/web","kind":"Deployment","group":"apps","name":"web","namespace":"shop","uid":"owner"},
            {"id":"Pod/shop/web-1","kind":"Pod","name":"web-1","namespace":"shop","owner":"Deployment/shop/web","uid":"one"},
            {"id":"Pod/shop/web-2","kind":"Pod","name":"web-2","namespace":"shop","owner":"Deployment/shop/web","uid":"two"}
        ],"edges":[]});
    });
    settle(&mut rt);
    input(&mut rt, "topo-search", "web-2");
    let row = rows(&rt.state.panel, 720., 500.).remove(0);
    assert_eq!(row.label, "2 pods");
    rt.update(|s, tx| {
        s.panel.data["nodes"][2]["uid"] = json!("replacement");
        pick(s, tx, 0, &row.target, 720., 500.);
        assert!(s.panel.graph.selected.is_empty());
        assert!(s.panel.graph.picker.open);
    });
    settle(&mut rt);
    pointer(&mut rt, "topo-pick-0");
    assert_eq!(rt.state.panel.graph.selected, "group:Deployment/shop/web");
    assert!(rt.state.panel.target.is_null());
    assert_eq!(rt.state.operation_id, 0);
}

#[test]
fn indexed_scope_deduplication_and_navigation() {
    let mut rt = open(1440., 900.);
    input(&mut rt, "topo-search", "redis");
    let r = json!({"cluster":"demo-west","kind":"Pod","namespace":"shop","name":"redis-0","version":"v1","annotations":{"note":"exclude-me"}});
    rt.update(|s,tx|{
        s.poll_topology_picker(tx.clock(),tx);
        assert!(!s.panel.graph.picker.searching());
        let reply=json!({"results":[{"resource":r},{"resource":r},
            {"resource":{"kind":"Pod","namespace":"shop","name":"redis-7","cluster":"demo-east"}},
            {"resource":{"kind":"Pod","namespace":"../shop","name":"redis-8","cluster":"demo-west"}},
            {"resource":{"kind":"Pod","namespace":"shop","name":"redis-9","cluster":"demo-west","group":"other.example"}},
            {"resource":{"kind":"Node","name":"redis-10","cluster":"demo-west"}}
        ]});
        let pane=s.panel.graph.pane;
        for (i,p,c) in [(41,pane+1,"demo-west"),(42,pane,"demo-east"),(43,pane,"demo-west")]{
            s.panel.graph.picker.waiting=Some((i,p,c.into()));
            s.panel_response(i,Ok(reply.clone()));
            assert_eq!(s.panel.graph.picker.remote.len(),usize::from(i==43));
        }
        assert!(!s.panel.graph.picker.remote[0].to_string().contains("exclude-me"));
    });
    settle(&mut rt);
    pointer(&mut rt, "topo-pick-0");
    assert_eq!(rt.state.panel.focus, "Pod/shop/redis-0");
    assert_eq!(rt.state.panel.graph.past.len(), 1);
    assert!(rt.state.panel.graph.picker.remote.is_empty());
    assert_eq!(rt.state.operation_id, 0);
}
#[test]
fn changed_query_and_park_discard_results() {
    let mut rt = open(1440., 900.);
    input(&mut rt, "topo-search", "redis");
    rt.update(|s, tx| {
        s.poll_topology_picker(tx.clock(), tx);
        let pane = s.panel.graph.pane;
        s.panel.graph.picker.waiting = Some((12, pane, s.panel.cluster.clone()));
        s.panel.filter = TextEdit::new("frontend");
        s.panel_response(12, Err("stale".into()));
        assert!(!s.panel.graph.picker.failed);
        s.poll_topology_picker(tx.clock(), tx);
        s.panel.graph.picker.waiting = Some((13, pane, s.panel.cluster.clone()));
        s.park_topology();
        s.panel_response(13, Err("stale".into()));
        s.resume_topology(pane);
        assert!(s.panel.filter.text.is_empty());
        assert!(!s.panel.graph.picker.open);
        assert!(s.panel.graph.picker.waiting.is_none());
        assert_eq!(s.operation_id, 0);
    });
}

#[test]
fn compact_mode_switch_and_filtered_selection() {
    let mut rt = open(900., 560.);
    pointer(&mut rt, "graph-filter");
    pointer(&mut rt, "goto-ns");
    assert_eq!(rt.state.panel.namespace, "shop");
    assert!(rt.state.panel.target.is_null());
    pointer(&mut rt, "graph-filter");
    pointer(&mut rt, "goto-resource");
    assert_eq!(rt.state.panel.kind(), "Pod");
    input(&mut rt, "topo-search", "service");
    pointer(&mut rt, "topo-pick-0");
    assert_eq!(rt.state.panel.graph.selected, "Service/shop/checkout");
    pointer(&mut rt, "graph-filter");
    pointer(&mut rt, "graph-check-Network");
    assert_eq!(filter_count(&rt.state.panel), 1);
    assert!(rt.state.panel.graph.selected.is_empty());
    pointer(&mut rt, "graph-filter");
    input(&mut rt, "topo-search", "service");
    assert!(rt.find("topo-empty").is_some());
    pointer(&mut rt, "clear-graph-filter");
    assert_eq!(filter_count(&rt.state.panel), 1);
    assert_eq!(rt.state.operation_id, 0);
}
