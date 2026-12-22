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
    click(&mut second, "tab-1");
    assert_eq!(second.state.grid.leaves.len(), 1);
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
