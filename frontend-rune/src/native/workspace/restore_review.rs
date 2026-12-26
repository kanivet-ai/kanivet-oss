//! Replay the desktop workspace with a memory-only layout snapshot. The
//! fixture runtime has no worker, connection, persistence or user contexts.
use super::{apply, snapshot};
use crate::{
    Workspace, fixture,
    panes::Node,
    tests::{click, input, settle},
    view,
};
use rune::{Env, Runtime};
use serde_json::Value;

type Rt = Runtime<Workspace>;
fn open(name: &str) -> Rt {
    let mut s = Workspace::default();
    fixture::open(&mut s, name, true);
    assert!(s.demo && s.desk.tx.is_none());
    let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
    rt.frame(0.);
    settle(&mut rt);
    rt
}
fn drag(rt: &mut Rt, key: &str, dx: f32, dy: f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_move(x + dx, y + dy);
    rt.pointer_up(x + dx, y + dy);
    settle(rt);
}
fn reopen(value: Value) -> Rt {
    let bytes = serde_json::to_vec(&value).unwrap();
    let config = serde_json::from_slice(&bytes).unwrap();
    let mut rt = open("picker");
    rt.update(|s, _| apply(s, &config));
    settle(&mut rt);
    assert!(rt.state.desk.current().cluster.is_empty());
    assert!(rt.state.grid.streams.is_empty());
    click(&mut rt, "restore-session");
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    assert!(rt.state.grid.lists.values().all(|d| d.tx.is_none()));
    assert!(rt.state.previous_session.is_none());
    rt
}
fn assert_nested(rt: &Rt) {
    let s = &rt.state;
    assert_eq!(s.grid.leaves.len(), 3);
    let Node::Split {
        horizontal: false,
        ratio,
        a,
        b,
        ..
    } = &s.grid.root
    else {
        panic!("missing left-right split")
    };
    assert!(*ratio > 0.52 && matches!(**a, Node::Leaf(0)));
    let Node::Split {
        horizontal: true,
        ratio,
        a,
        b,
        ..
    } = &**b
    else {
        panic!("missing upper-lower split")
    };
    assert!(*ratio > 0.52);
    let (Node::Leaf(upper), Node::Leaf(lower)) = (&**a, &**b) else {
        panic!("expected two nested panes")
    };
    assert_eq!(s.grid.focus, *lower);
    assert!(s.grid.pinned.contains(&0));
    assert_eq!(s.visible_in(0).len(), 2);
    let top = s.grid.leaves[upper].active.unwrap();
    let bottom = s.grid.leaves[lower].active.unwrap();
    assert_ne!(top, bottom);
    assert!(s.grid.pinned.contains(&top));
    assert_eq!(s.list(top).current().kind.1, "deployments");
    assert_eq!(s.list(top).current().ns, "shop");
    assert_eq!(s.list(bottom).current().kind.1, "pods");
    assert_eq!(s.filter(bottom).unwrap().query.text, "api");
    assert_eq!(s.filter(0).unwrap().query.text, "checkout");
    assert_eq!(s.grid.active(), Some(bottom));
}
#[test]
fn nested_splits_restore_list_focus_filters_and_pins() {
    let mut rt = open("pods");
    input(&mut rt, "resource-search", "checkout");
    click(&mut rt, "pin-list");
    click(&mut rt, "split-v");
    click(&mut rt, "deployments");
    click(&mut rt, "list-2-namespace");
    click(&mut rt, "choice-shop");
    click(&mut rt, "list-2-pin-list");
    drag(&mut rt, "divider-1", 49., 0.);
    click(&mut rt, "list-1-split-h");
    click(&mut rt, "pods");
    let id = rt.state.grid.active().unwrap();
    input(&mut rt, &format!("list-{id}-resource-search"), "api");
    let pane = rt.state.grid.focus;
    drag(&mut rt, &format!("divider-{pane}"), 0., 54.);
    assert_nested(&rt);
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-east");
    let mut fresh = reopen(snapshot(&rt.state));
    assert_eq!(fresh.state.desk.current().cluster, "demo-east");
    assert_eq!(fresh.state.grid.leaves.len(), 1);
    click(&mut fresh, "tab-0");
    assert_nested(&fresh);
    let mut second = reopen(snapshot(&fresh.state));
    assert_nested(&second);
    let pane = second.state.grid.focus;
    let key = format!("list-{pane}-close-pane");
    settle(&mut second);
    let (x, y) = second.find(&key).expect("restored pane close button");
    second.pointer_move(x, y);
    settle(&mut second);
    click(&mut second, &key);
    assert_eq!(
        second.state.grid.leaves.len(),
        2,
        "failed to close pane {pane} at {x},{y}"
    );
    assert_eq!(second.state.visible_in(0).len(), 2);
    assert_eq!(
        second
            .state
            .list(second.state.grid.active().unwrap())
            .current()
            .kind
            .1,
        "deployments"
    );
    click(&mut second, "tab-1");
    assert_eq!(second.state.grid.leaves.len(), 1);
}
#[test]
fn surviving_pane_keeps_tabs_and_close_semantics_across_reopen() {
    let mut rt = open("pods");
    let initial = snapshot(&rt.state);
    assert!(initial["session"]["tabs"][0]["originalPromoted"].is_null());
    assert!(rt.find("close-pane").is_none());
    click(&mut rt, "split-v");
    // Neither a request for the original root nor a stale key may drop tabs.
    let two = snapshot(&rt.state);
    rt.update(|s, _| {
        s.close_pane(0);
        s.close_pane(999);
    });
    assert_eq!(snapshot(&rt.state), two);
    click(&mut rt, "list-1-close-pane");
    let saved = snapshot(&rt.state);
    assert_eq!(saved["session"]["tabs"][0]["originalPromoted"], true);
    let mut fresh = reopen(saved);
    let protected = snapshot(&fresh.state);
    click(&mut fresh, "close-pane");
    assert_eq!(snapshot(&fresh.state), protected);
    assert_eq!(fresh.state.grid.active(), Some(0));
    click(&mut fresh, "split-h");
    let new_pane = fresh.state.grid.focus;
    click(&mut fresh, "deployments");
    let secondary = fresh.state.grid.active().unwrap();
    let watch = fresh.state.list(secondary).watch_id;
    click(&mut fresh, "close-pane");
    assert_eq!(fresh.state.grid.focus, new_pane);
    assert_eq!(fresh.state.grid.active(), Some(secondary));
    assert_eq!(fresh.state.list(secondary).watch_id, watch);
    assert!(!fresh.state.grid.leaves.contains_key(&0));
    let saved = snapshot(&fresh.state);
    let mut missing_root = saved.clone();
    missing_root["session"]["tabs"][0]
        .as_object_mut()
        .unwrap()
        .remove("originalPromoted");
    assert!(reopen(missing_root).state.desk.current().cluster.is_empty());
    let mut restored = reopen(saved);
    let id = restored.state.grid.focus;
    let before = snapshot(&restored.state);
    assert_eq!(
        restored
            .state
            .list(restored.state.grid.active().unwrap())
            .current()
            .kind
            .1,
        "deployments"
    );
    click(&mut restored, &format!("list-{id}-close-pane"));
    assert_eq!(snapshot(&restored.state), before);
    click(&mut restored, &format!("list-{id}-split-v"));
    assert_eq!(restored.state.grid.leaves.len(), 2);
}
#[test]
fn closing_last_list_retains_only_sidebar_selection() {
    fn restored_watches(config: &Value) -> Vec<String> {
        let mut rt = open("picker");
        apply(&mut rt.state, config);
        let (tx, rx) = std::sync::mpsc::channel();
        rt.state.desk.tx = Some(tx);
        crate::session::restore(&mut rt.state);
        assert_eq!(rt.state.desk.current().cluster, "demo-west");
        rx.try_iter()
            .filter_map(|msg| match msg {
                crate::engine::Request::Watch(_, _, _, _, kind, _) => Some(kind),
                _ => None,
            })
            .collect()
    }
    let mut rt = open("pods");
    assert_eq!(restored_watches(&snapshot(&rt.state)), ["pods"]);
    click(&mut rt, "split-v");
    click(&mut rt, "list-1-close-pane");
    click(&mut rt, "split-h");
    click(&mut rt, "close-pane");
    let s = &rt.state;
    assert_eq!(s.grid.active(), None);
    assert_eq!(s.sidebar_kind(), Some(crate::inventory::POD));
    assert_eq!(s.count("", "pods"), Some(13));
    assert!(s.grid.lists.is_empty() && s.desk.inventory.rows.is_empty());
    assert!(restored_watches(&snapshot(s)).is_empty());
    let mut fresh = reopen(snapshot(s));
    assert_eq!(fresh.state.sidebar_kind(), Some(crate::inventory::POD));
    assert!(fresh.state.grid.active().is_none());
    assert!(fresh.state.desk.inventory.rows.is_empty());
    click(&mut fresh, "deployments");
    assert_eq!(fresh.state.sidebar_kind().unwrap().1, "deployments");
    assert!(fresh.state.grid.empty_selection.is_none());
    assert_eq!(fresh.state.visible().len(), 7);
    click(&mut fresh, "close-list");
    assert_eq!(fresh.state.sidebar_kind().unwrap().1, "deployments");
    click(&mut fresh, "pods");
    assert_eq!(fresh.state.visible().len(), 13);
}
#[test]
fn centered_dock_roundtrip_omits_log_content_and_search() {
    let mut rt = open("logs");
    input(&mut rt, "log-search", "synthetic-query-never-save");
    drag(&mut rt, "dock-log-tab", 0., -220.);
    assert_eq!(rt.state.grid.centered, Some(0));
    let config = snapshot(&rt.state);
    let bytes = config.to_string();
    for forbidden in [
        "synthetic-query-never-save",
        "connection timeout",
        "retrying",
        "containerStatuses",
        "resourceVersion",
    ] {
        assert!(!bytes.contains(forbidden), "saved {forbidden}");
    }
    let mut fresh = reopen(config);
    assert_eq!(fresh.state.grid.centered, Some(0));
    assert!(fresh.state.grid.log_front && fresh.state.logging());
    assert!(fresh.state.log_desk().tail.query.text.is_empty());
    assert!(fresh.find("dock-log-tab").is_none());
    let id = fresh.state.log_desk().tail.id;
    drag(&mut fresh, "center-log", 0., 815.);
    assert!(fresh.find("dock-log-tab").is_some());
    assert_eq!(fresh.state.log_desk().tail.id, id);
    let again = reopen(snapshot(&fresh.state));
    assert_eq!(again.state.grid.centered, None);
    assert_eq!(again.state.grid.streams.len(), 1);
    assert!(again.find("dock-log-tab").is_some());
}
#[test]
fn duplicate_and_unavailable_contexts_do_not_duplicate_tabs() {
    let mut rt = open("pods");
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-east");
    click(&mut rt, "deployments");
    let mut config = snapshot(&rt.state);
    let tabs = config["session"]["tabs"].as_array_mut().unwrap();
    let mut unavailable = tabs[0].clone();
    unavailable["cluster"] = "synthetic-gone".into();
    tabs.insert(0, unavailable);
    tabs.push(tabs.last().unwrap().clone());
    let mut fresh = reopen(config);
    assert_eq!(fresh.state.desk.tabs.len(), 2);
    assert_eq!(fresh.state.desk.current().cluster, "demo-east");
    assert_eq!(fresh.state.desk.current().kind.1, "deployments");
    click(&mut fresh, "tab-0");
    assert_eq!(fresh.state.desk.current().cluster, "demo-west");
    assert_eq!(fresh.state.desk.current().kind.1, "pods");
    click(&mut fresh, "close-1");
    let clean = snapshot(&fresh.state);
    assert_eq!(clean["session"]["tabs"].as_array().unwrap().len(), 1);
    assert!(!clean["session"].to_string().contains("synthetic-gone"));
    let again = reopen(clean);
    assert_eq!(again.state.desk.tabs.len(), 1);
    assert_eq!(again.state.desk.current().cluster, "demo-west");
}
