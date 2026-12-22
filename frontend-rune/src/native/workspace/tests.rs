use super::*;
use rune::{Env, KeyEvent, Runtime};
type Rt = Runtime<Workspace>;
pub(super) fn setup(name: &str) -> Rt {
    let mut s = Workspace::default();
    fixture::open(&mut s, name, true);
    let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
    rt.frame(0.);
    settle(&mut rt);
    rt
}
pub(super) fn settle(rt: &mut Rt) {
    for _ in 0..15 {
        rt.frame(1. / 60.);
    }
}
pub(super) fn click(rt: &mut Rt, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}
pub(super) fn input(rt: &mut Rt, key: &str, v: &str) {
    click(rt, key);
    rt.key(KeyEvent::from(Key::Text(v.into())));
    settle(rt);
}
fn drag(rt: &mut Rt, key: &str, dx: f32, dy: f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_move(x + dx, y + dy);
    rt.pointer_up(x + dx, y + dy);
    settle(rt);
}
#[test]
fn picker_table_inspector_dock() {
    let mut rt = setup("picker");
    input(&mut rt, "picker-search", "west");
    assert_eq!(rt.state.options(), ["demo-west"]);
    click(&mut rt, "choice-demo-west");
    assert_eq!(rt.state.visible().len(), 13);
    click(&mut rt, "pods");
    click(&mut rt, "namespace");
    click(&mut rt, "choice-shop");
    assert_eq!(rt.state.desk.current().ns, "shop");
    input(&mut rt, "resource-search", "checkout");
    assert_eq!(rt.state.visible().len(), 2);
    click(&mut rt, "sort-6");
    click(&mut rt, "sort-6");
    assert!(rt.state.desk.current().desc);
    click(&mut rt, "res-shop/checkout-api-756bc8fc45-qw6vz");
    assert_eq!(rt.state.desk.item().unwrap().status, "CrashLoopBackOff");
    click(&mut rt, "logs");
    assert_eq!(rt.state.log_desk().pane, Pane::Logs);
    input(&mut rt, "log-search", "connection");
    assert_eq!(rt.state.log_desk().tail.query.text, "connection");
    click(&mut rt, "only");
    assert!(rt.state.log_options().log_filter);
    click(&mut rt, "pause");
    assert!(rt.state.log_desk().tail.paused);
    click(&mut rt, "pause");
    assert!(!rt.state.log_desk().tail.paused);
    click(&mut rt, "log-container");
    click(&mut rt, "option-1");
    assert_eq!(rt.state.log_desk().tail.container, "proxy");
    click(&mut rt, "previous");
    assert!(rt.state.log_desk().tail.previous);
    click(&mut rt, "close-dock");
    assert_eq!(rt.state.log_desk().pane, Pane::Overview);
    assert!(rt.find("inspector").is_some());
}
#[test]
fn independent_resizing() {
    let mut rt = setup("logs");
    drag(&mut rt, "column-1", 20., 0.);
    assert_eq!(rt.state.resize[1], 256.);
    drag(&mut rt, "sidebar-grip", -30., 0.);
    assert_eq!(rt.state.sidebar, Some(258.));
    drag(&mut rt, "inspector-grip", 24., 0.);
    assert_eq!(rt.state.inspector, Some(370.));
    drag(&mut rt, "dock-grip", 0., 40.);
    assert_eq!(rt.state.dock, Some(360.));
    assert_eq!(rt.state.resize[1], 256.);
}
#[test]
fn cluster_switch_replays_selection() {
    let mut rt = setup("logs");
    input(&mut rt, "resource-search", "checkout");
    input(&mut rt, "log-search", "timeout");
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-east");
    assert_eq!(rt.state.desk.current().cluster, "demo-east");
    assert!(rt.state.desk.item().is_none());
    assert_eq!(rt.state.visible().len(), 13);
    click(&mut rt, "tab-0");
    assert_eq!(rt.state.desk.current().cluster, "demo-west");
    assert_eq!(rt.state.visible().len(), 2);
    assert_eq!(rt.state.log_desk().pane, Pane::Logs);
    assert_eq!(rt.state.log_desk().tail.query.text, "timeout");
    assert_eq!(rt.state.log_desk().tail.feed.log.line_count(), 8);
    click(&mut rt, "close-1");
    assert_eq!(rt.state.desk.tabs.len(), 1);
}
#[test]
fn picker_cancel_and_reopen() {
    let mut rt = setup("picker");
    click(&mut rt, "cancel");
    assert!(rt.state.desk.picker.is_none());
    click(&mut rt, "open-cluster");
    assert_eq!(rt.state.desk.picker, Some(Picker::Cluster));
    click(&mut rt, "choice-demo-west");
    click(&mut rt, "namespace");
    input(&mut rt, "picker-search", "sys");
    assert_eq!(rt.state.options(), ["All namespaces", "kube-system"]);
    click(&mut rt, "choice-kube-system");
    assert_eq!(rt.state.visible().len(), 1);
    click(&mut rt, "namespace");
    click(&mut rt, "choice-All namespaces");
    assert_eq!(rt.state.visible().len(), 13);
}

#[test]
fn log_matches_and_keys() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "logs", true);
    assert_eq!(
        fixture::relative_age(&s, s.desk.item().unwrap().created),
        "23m"
    );
    s.log_mut().tail.query = TextEdit::new("CONNECTION");
    assert_eq!(view::log_rows(&s).hits, 2);
    s.log_options_mut().match_case = true;
    assert_eq!(view::log_rows(&s).hits, 0);
    s.log_mut().tail.query = TextEdit::new("connection");
    s.log_options_mut().levels = [0].into();
    assert_eq!(view::log_rows(&s).hits, 0);
    s.log_options_mut().levels = [1].into();
    assert_eq!(view::log_rows(&s).hits, 2);
    assert!(s.key(&KeyEvent::from(Key::Escape)));
    assert!(!s.logging());
    let id = s.move_row(true).unwrap();
    assert!(id.starts_with("res-shop/checkout-worker"));
    s.pick(Picker::Cluster);
    assert_eq!(s.options(), ["demo-west", "demo-east", "demo-local"]);
    assert!(s.key(&KeyEvent::from(Key::Down)));
    assert_eq!(s.highlight, 1);
    assert!(s.key(&KeyEvent::from(Key::Enter)));
    assert_eq!(s.desk.current().cluster, "demo-east");
}

#[test]
fn split_lists_are_independent() {
    let mut rt = setup("pods");
    input(&mut rt, "resource-search", "checkout");
    click(&mut rt, "split-v");
    assert_eq!(rt.state.grid.active(), None);
    assert!(rt.find("list-1-empty").is_some());
    click(&mut rt, "deployments");
    assert_eq!(rt.state.grid.active(), Some(2));
    assert_ne!(rt.state.desk.watch_id, rt.state.list(2).watch_id);
    assert_eq!(rt.state.list(2).current().kind.1, "deployments");
    assert_eq!(rt.state.visible_in(0).len(), 2);
    assert_eq!(rt.state.list(2).current().search.text, "");
    click(&mut rt, "list-2-namespace");
    click(&mut rt, "choice-shop");
    assert_eq!(rt.state.list(2).current().ns, "shop");
    assert_eq!(rt.state.desk.current().ns, "");
    drag(&mut rt, "divider-1", 70., 0.);
    assert!(matches!(rt.state.grid.root,panes::Node::Split{ratio,..} if ratio>0.55));
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-east");
    assert_eq!(rt.state.grid.leaves.len(), 1);
    click(&mut rt, "tab-0");
    assert_eq!(rt.state.list(2).current().ns, "shop");
    assert_eq!(rt.state.visible_in(0).len(), 2);
    click(&mut rt, "list-1-close-pane");
    assert_eq!(rt.state.grid.active(), Some(0));
    assert!(rt.state.grid.lists.is_empty());
    assert!(rt.find("divider-1").is_none());
}
#[test]
fn pinned_preview_can_move_without_restarting() {
    let mut rt = setup("pods");
    click(&mut rt, "pin-list");
    click(&mut rt, "deployments");
    assert_eq!(rt.state.grid.leaves[&0].tabs.len(), 2);
    click(&mut rt, "active-list");
    assert_eq!(rt.state.grid.active(), Some(0));
    let watch = rt.state.desk.watch_id;
    click(&mut rt, "split-h");
    drag(&mut rt, "active-list", 300., 610.);
    assert_eq!(rt.state.grid.pane_of(0), Some(2));
    assert_eq!(rt.state.desk.watch_id, watch);
    click(&mut rt, "close-list");
    assert_eq!(rt.state.grid.active(), Some(1));
    click(&mut rt, "pods");
    assert_eq!(rt.state.grid.active(), Some(1));
    assert_eq!(rt.state.grid.lists.len(), 1);
}
#[test]
fn log_menu_search_and_wrap() {
    let mut rt = setup("logs");
    click(&mut rt, "log-count");
    click(&mut rt, "option-5");
    assert_eq!(rt.state.log_desk().tail_lines, 10000);
    input(&mut rt, "log-search", "co[n]{2}ection");
    assert_eq!(view::log_rows(&rt.state).hits, 0);
    click(&mut rt, "regex");
    assert_eq!(view::log_rows(&rt.state).hits, 2);
    click(&mut rt, "wrap");
    assert!(rt.state.wrap);
    let msg = "a🙂béx";
    assert_eq!(
        view::segments(msg, 2).map(|r| &msg[r]).collect::<Vec<_>>(),
        ["a🙂", "bé", "x"]
    );
    rt.update(|s, _| s.log_mut().tail.query = TextEdit::new("["));
    assert!(view::log_rows(&rt.state).invalid);
}
#[test]
fn move_log_stream_between_dock_and_center() {
    let mut rt = setup("logs");
    let stream = rt.state.log_desk().tail.id;
    drag(&mut rt, "dock-log-tab", 0., -220.);
    assert_eq!(rt.state.grid.centered, Some(0));
    assert!(rt.find("dock-log-tab").is_none());
    drag(&mut rt, "center-log", 0., 815.);
    assert_eq!(rt.state.grid.centered, None);
    assert!(rt.find("dock-log-tab").is_some());
    assert_eq!(rt.state.log_desk().tail.id, stream);
    assert_eq!(rt.state.log_desk().tail.feed.log.line_count(), 8);
}

#[test]
fn sidebar_drop_creates_a_split_and_keeps_the_original_list() {
    let mut rt = setup("pods");
    let (x, y) = rt.find("deployments").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(1300., 410.);
    settle(&mut rt);
    assert!(matches!(
        rt.state.drop_target,
        Some(DropTarget {
            zone: Zone::Right,
            ..
        })
    ));
    rt.pointer_up(1300., 410.);
    settle(&mut rt);
    assert!(rt.state.drop_target.is_none());
    assert_eq!(rt.state.grid.leaves.len(), 2);
    assert_eq!(rt.state.desk.current().kind, POD);
    let id = rt.state.grid.active().unwrap();
    assert!(rt.state.grid.pinned.contains(&id));
    assert_eq!(rt.state.list(id).current().kind.1, "deployments");
    let old = rt.state.list(id).watch_id;
    click(&mut rt, "list-1-close-pane");
    rt.update(|s, _| s.receive(vec![engine::Update::Stream(old, Err("stale frame".into()))]));
    assert!(rt.state.desk.inventory.live);
    assert_ne!(rt.state.desk.inventory.note, "stale frame");
    assert_eq!(rt.state.visible().len(), 13);
}
#[test]
fn inspector_history_and_pins() {
    let mut rt = setup("detail");
    let first = rt.state.current_bookmark().unwrap();
    rt.update(|s, _| s.pin_detail());
    click(&mut rt, "res-shop/checkout-worker-58bb68dd6f-qsxkj");
    let second = rt.state.current_bookmark().unwrap();
    assert_ne!(first, second);
    click(&mut rt, "back");
    assert_eq!(rt.state.current_bookmark(), Some(first.clone()));
    click(&mut rt, "forward");
    assert_eq!(rt.state.current_bookmark(), Some(second));
    click(&mut rt, "pinned-1");
    assert_eq!(rt.state.current_bookmark(), Some(first));
}

#[test]
fn log_streams_survive_selection_independently() {
    let mut rt = setup("logs");
    input(&mut rt, "log-search", "connection");
    click(&mut rt, "only");
    let stream = rt.state.log_desk().tail.id;
    let first = rt.state.grid.logs;
    click(&mut rt, "res-shop/checkout-worker-58bb68dd6f-qsxkj");
    assert_eq!(stream, rt.state.log_desk().tail.id);
    assert_ne!(
        rt.state.inspected().item().unwrap().uid,
        rt.state.log_desk().item().unwrap().uid
    );
    click(&mut rt, "logs");
    let second = rt.state.grid.logs;
    assert_ne!(first, second);
    assert_eq!(rt.state.grid.streams.len(), 2);
    assert_eq!(rt.state.log_desk().tail.query.text, "");
    assert!(!rt.state.log_options().log_filter);
    click(&mut rt, "logs");
    assert_eq!(rt.state.grid.streams.len(), 2);
    click(&mut rt, &format!("stream-{first}"));
    assert_eq!(view::log_rows(&rt.state).hits, 2);
    assert!(rt.state.log_options().log_filter);
    drag(&mut rt, "dock-log-tab", 0., -220.);
    assert_eq!(rt.state.grid.centered, Some(0));
    click(&mut rt, &format!("stream-{second}"));
    assert_eq!(rt.state.grid.logs, second);
    click(&mut rt, &format!("stream-{first}"));
    drag(&mut rt, "center-log", 0., 815.);
    click(&mut rt, "close-log-tab");
    assert_eq!(rt.state.grid.logs, second);
    assert_eq!(rt.state.grid.streams.len(), 1);
    click(&mut rt, "close-dock");
    assert!(rt.state.grid.streams.is_empty());
    assert!(rt.state.grid.lists.is_empty());
}

#[test]
fn structured_resource_queries_and_clear() {
    let mut rt = setup("pods");
    input(&mut rt, "resource-search", "reason:CrashLoopBackOff");
    assert_eq!(rt.state.visible(), ["shop/checkout-api-756bc8fc45-qw6vz"]);
    click(&mut rt, "clear-resource-search");
    assert_eq!(rt.state.visible().len(), 13);
    let row = inventory::Item::from(
        &serde_json::json!({"namespace":"abc","name":"test","phase":"Running","restarts":4,"labels":{"app":"Blue"},"annotations":{"owner":"Taylor"},"spec":{"nodeName":"host-05"},"initContainerStatuses":[{"lastState":{"terminated":{"reason":"OOMKilled"}}}],"containerStatuses":[{"ready":false,"state":{"waiting":{"reason":"CrashLoopBackOff"}}}]}),
        POD,
    );
    for q in [
        "namespace:abc",
        "reason:crashloopbackoff",
        "status:running",
        "node:05",
        "previous:oomkilled",
        "restarts:4",
        "restarts:0",
        "owner=taylor",
        "app=blue",
        "not ready",
    ] {
        assert!(row.matches_search(q), "{q}")
    }
    for q in [
        "reason:",
        "namespace:a",
        "status:crash",
        "status:crashloopbackoff",
        "reason:crash",
        "previous:oom",
        "node:",
        "restarts:5",
        "restarts:+1",
        "restarts:4.0",
        "previous:crashloopbackoff",
        "reason:oomkilled",
        "taylor\ntest",
    ] {
        assert!(!row.matches_search(q), "{q}")
    }
}
#[test]
fn matching_levels_and_visible_text() {
    let mut rt = setup("logs");
    click(&mut rt, "Warn");
    click(&mut rt, "Error");
    let out = view::log_text(&rt.state);
    assert_eq!(out.lines().count(), 3);
    assert!(!out.ends_with('\n'));
    assert!(out.contains("database unavailable"));
    assert!(!out.contains("INFO"));
    click(&mut rt, "Error");
    assert_eq!(view::log_text(&rt.state).lines().count(), 2);
    click(&mut rt, "Warn");
    assert_eq!(view::log_text(&rt.state).lines().count(), 8);
    for (msg, i) in [
        ("W1231 00:01:02", 1),
        ("F0001 failed", 0),
        ("2026 [crit]", 0),
        ("level=warning", 1),
        ("log: dbg", 3),
        ("does not match", 4),
        ("INFO error rate", 2),
        ("✈ warning", 1),
    ] {
        assert_eq!(view::level(msg), i, "{msg}");
    }
    assert_eq!(view::level(&format!("{} error", "a".repeat(300))), 4);
}
#[test]
fn lookahead_navigation_and_clear() {
    let mut rt = setup("logs");
    input(&mut rt, "log-search", "connection(?= timeout)");
    click(&mut rt, "regex");
    assert_eq!(view::log_rows(&rt.state).hits, 2);
    click(&mut rt, "next-match");
    let last = rt.state.log_options().active_match.unwrap();
    click(&mut rt, "next-match");
    assert!(rt.state.log_options().active_match.unwrap() < last);
    click(&mut rt, "previous-match");
    assert_eq!(rt.state.log_options().active_match, Some(last));
    click(&mut rt, "clear-log-search");
    assert_eq!(rt.state.log_desk().tail.query.text, "");
    assert!(rt.state.log_options().active_match.is_none());
}
#[test]
fn palette_opens_resource_and_controls_preserve_inspector() {
    let mut rt = setup("logs");
    click(&mut rt, "find");
    assert!(rt.state.desk.picker.is_none());
    input(&mut rt, "command-input", "checkout-worker");
    assert_eq!(view::commands(&rt.state).len(), 1);
    click(&mut rt, "command-0");
    assert!(
        rt.state
            .inspected()
            .item()
            .unwrap()
            .name
            .starts_with("checkout-worker")
    );
    assert!(rt.state.commands.is_none());
    click(&mut rt, "toggle-controls");
    assert!(!rt.state.collapsed && rt.state.logging());
    click(&mut rt, "shortcuts");
    assert!(rt.find("shortcut-panel").is_some());
    click(&mut rt, "close-shortcuts");
    for expected in [Some(false), None, Some(true)] {
        click(&mut rt, "toggle-theme");
        assert_eq!(rt.state.dark, expected);
    }
    click(&mut rt, "toggle-controls");
    assert!(rt.find("shortcuts").is_none());
    assert!(!rt.state.collapsed && rt.state.logging());
}
fn capture_export(rt: &mut Rt, name: &str) -> serde_json::Value {
    click(rt, "copy");
    let copied = rt
        .take_copy_request()
        .map(|w| w.content().text().to_string())
        .unwrap_or_default();
    click(rt, "save");
    let dir = std::env::temp_dir().join(format!("kanivet-test-{}-{name}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("saved.log");
    rt.resolve_file_dialog(Some(file.clone())).unwrap();
    settle(rt);
    let saved = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
    let desk = rt.state.log_desk();
    let filename = view::log_filename(&desk.item().unwrap().name, &desk.tail.container);
    assert_eq!(copied, saved, "{name}");
    serde_json::json!({"copied":copied,"download":{"filename":filename,"text":saved}})
}
#[test]
fn actual_clipboard_and_save_commands_use_the_filtered_rows() {
    let mut rt = setup("logs");
    input(&mut rt, "log-search", "connection");
    click(&mut rt, "only");
    let out = capture_export(&mut rt, "local");
    assert_eq!(
        out["copied"],
        "WARN  connection timeout after 3s\nWARN  connection timeout after 3s"
    );
    assert_eq!(
        out["download"]["filename"],
        "checkout-api-756bc8fc45-qw6vz-api.log"
    );
}
#[test]
#[ignore = "requires parity/actions.cjs output for the pinned Electron build"]
fn compare_electron_exports() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../../parity/action-set.json")).unwrap();
    let output = std::path::Path::new("target/actions");
    for (key, test) in cases.as_object().unwrap() {
        let reference: serde_json::Value = serde_json::from_slice(
            &std::fs::read(output.join(format!("reference/{key}.json"))).unwrap(),
        )
        .unwrap();
        if reference.get("copied").is_none() {
            continue;
        }
        let mut rt = setup("logs");
        for step in test["steps"].as_array().unwrap() {
            let control = step[0].as_str().unwrap();
            if let Some(text) = step[2].as_str() {
                input(&mut rt, control, text)
            } else {
                click(&mut rt, control)
            }
        }
        let out = capture_export(&mut rt, key);
        assert_eq!(out["copied"], reference["copied"], "{key} copy");
        assert_eq!(out["download"], reference["download"], "{key} download");
        std::fs::create_dir_all(output.join("native")).unwrap();
        std::fs::write(
            output.join(format!("native/{key}-export.json")),
            out.to_string(),
        )
        .unwrap();
    }
}

#[test]
fn explicit_restore_rebuilds_parked_tabs_splits_pins_and_watches() {
    let mut rt = setup("logs");
    input(&mut rt, "resource-search", "checkout");
    input(&mut rt, "log-search", "private-search");
    click(&mut rt, "pin-list");
    click(&mut rt, "split-v");
    click(&mut rt, "deployments");
    let id = rt.state.grid.active().unwrap();
    rt.state.list_mut(id).tab().sort = inventory::Sort::Age;
    rt.state.list_mut(id).tab().desc = true;
    rt.state.list_mut(id).tab().ns = "shop".into();
    drag(&mut rt, "divider-2", 50., 0.);
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-east");
    let session = session::snapshot(&rt.state);
    let bytes = session.to_string();
    assert!(
        !bytes.contains("private-search")
            && !bytes.contains("retrying")
            && !bytes.contains("connection timeout")
    );
    let mut restored = setup("picker");
    restored.update(|s, _| s.previous_session = Some(session));
    settle(&mut restored);
    assert!(restored.state.desk.current().cluster.is_empty());
    assert!(restored.state.grid.streams.is_empty());
    click(&mut restored, "restore-session");
    assert_eq!(restored.state.desk.tabs.len(), 2);
    assert_eq!(restored.state.desk.current().cluster, "demo-east");
    click(&mut restored, "tab-0");
    let s = &restored.state;
    assert_eq!(s.visible_in(0).len(), 2);
    assert!(s.grid.pinned.contains(&0));
    assert!(matches!(s.grid.root,panes::Node::Split{ratio,..} if ratio>0.54));
    let current = s.list(s.grid.active().unwrap()).current();
    assert_eq!(current.kind.1, "deployments");
    assert!(current.desc && current.sort == inventory::Sort::Age);
    assert_eq!(current.ns, "shop");
    assert_eq!(s.grid.streams.len(), 1);
    assert!(s.logging());
    assert_eq!(s.log_desk().tail.container, "api");
    assert!(s.log_desk().tail.query.text.is_empty());
    assert_eq!(s.log_desk().tail.feed.log.line_count(), 8);
    assert_eq!(
        s.inspected().item().unwrap().key,
        "shop/checkout-api-756bc8fc45-qw6vz"
    );
    click(&mut restored, "close-0");
    assert_eq!(restored.state.desk.current().cluster, "demo-east");
    assert_eq!(restored.state.visible().len(), 13);
    assert!(restored.state.grid.streams.is_empty());
}
#[test]
fn missing_context_bad_tree_and_replaced_uid_do_not_reconnect() {
    let src = setup("logs");
    let mut session = session::snapshot(&src.state);
    let mut rt = setup("picker");
    let mut unknown = session.clone();
    unknown["active"] = "old".into();
    unknown["tabs"][0]["cluster"] = "old".into();
    rt.state.previous_session = Some(unknown);
    session::restore(&mut rt.state);
    assert!(rt.state.desk.current().cluster.is_empty());
    let mut broken = session.clone();
    broken["tabs"][0]["tree"] = serde_json::json!({"horizontal":false,"ratio":1,"a":0,"b":0});
    rt.state.previous_session = Some(broken);
    session::restore(&mut rt.state);
    assert!(rt.state.desk.current().cluster.is_empty());
    session["tabs"][0]["streams"][0]["uid"] = "stale".into();
    session["tabs"][0]["leaves"][0]["tabs"][0]["selected"][1] = "stale".into();
    rt.state.previous_session = Some(session);
    session::restore(&mut rt.state);
    rt.state.receive(vec![]);
    assert!(rt.state.grid.streams.is_empty());
    assert!(rt.state.desk.item().is_none());
}

#[test]
fn titlebar_drag_preserves_active_context_stream_and_reopen_order() {
    let mut rt = setup("logs");
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-east");
    click(&mut rt, "tab-0");
    let stream = rt.state.log_desk().tail.id;
    drag(&mut rt, "tab-0", 145., 0.);
    assert_eq!(rt.state.desk.active, 1);
    assert_eq!(rt.state.desk.current().cluster, "demo-west");
    assert_eq!(rt.state.log_desk().tail.id, stream);
    let snap = session::snapshot(&rt.state);
    assert_eq!(snap["tabs"][0]["cluster"], "demo-east");
    let mut s = Workspace::default();
    fixture::open(&mut s, "picker", true);
    s.previous_session = Some(snap);
    s.receive(vec![engine::Update::Ready(vec![
        "demo-west".into(),
        "demo-east".into(),
    ])]);
    assert_eq!(s.desk.active, 1);
    assert!(s.logging());
    assert_eq!(s.desk.tabs[0].cluster, "demo-east");
    s.close(0);
    assert_eq!(s.desk.active, 0);
    assert!(s.logging());
}
#[test]
fn parked_inspector_state_and_missing_context() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "logs", true);
    s.collapsed = true;
    s.pick(Picker::Cluster);
    s.choose("demo-east");
    assert!(!s.collapsed);
    s.switch(0);
    assert!(s.collapsed);
    let mut r = Workspace::default();
    r.previous_session = Some(session::snapshot(&s));
    r.receive(vec![engine::Update::Ready(vec!["demo-east".into()])]);
    assert!(r.desk.current().cluster.is_empty() && r.grid.streams.is_empty());
    assert!(r.previous_session.is_some());
}
#[test]
fn paused_stream_retains_batches_and_long_utf8_records() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "logs", true);
    let before = view::log_text(&s);
    let t = &mut s.log_mut().tail;
    t.pause();
    let mut rows = vec![serde_json::json!({"data":"INFO  message"}); 3000];
    let long = format!("WARN  {} tail", "é".repeat(3000));
    rows.push(serde_json::json!({"data":long}));
    let batch = serde_json::json!({"type":"logs","payload":{"key":format!("tail-{}",t.id),"type":"batch","lines":rows,"sequence":2}});
    t.receive(Ok(batch.clone()));
    t.receive(Ok(batch));
    assert_eq!(t.buffered(), 3001);
    assert_eq!(view::log_text(&s), before);
    s.log_mut().tail.pause();
    let out = view::log_text(&s);
    assert!(out.ends_with(&long));
    assert_eq!(out.lines().count(), 3009);
    s.log_mut().tail.query = TextEdit::new("tail");
    assert_eq!(view::log_rows(&s).hits, 1);
    s.restart_logs();
    assert_eq!(view::log_rows(&s).hits, 0);
}
#[test]
fn cache_stays_correct_during_trim_and_follow() {
    let mut s = Workspace::default();
    fixture::stress(&mut s);
    s.log_mut().tail.query = TextEdit::new("connection");
    assert_eq!(view::log_rows(&s).hits, 12500);
    let t = &mut s.log_mut().tail;
    t.pause();
    t.receive(Ok(serde_json::json!({"type":"logs","payload":{"key":format!("tail-{}",t.id),"type":"batch","lines":vec![serde_json::json!({"data":"ERROR  connection failed"});1000],"sequence":2}})));
    assert_eq!(t.visible_end(), 44000);
    assert_eq!(t.buffered(), 1000);
    assert_eq!(view::log_rows(&s).hits, 11000);
    s.log_mut().tail.pause();
    assert_eq!(view::log_rows(&s).hits, 12000);
    s.log_options_mut().levels = [0].into();
    assert_eq!(view::log_rows(&s).hits, 1000);
    s.log_options_mut().log_filter = true;
    assert_eq!(view::log_text(&s).lines().count(), 1000);
}

#[test]
fn cluster_context_menu_labels_and_bulk_close_preserve_tab_identity() {
    let mut rt = setup("logs");
    for context in ["demo-east", "demo-local"] {
        click(&mut rt, "new-tab");
        click(&mut rt, &format!("choice-{context}"));
    }
    let menu = |rt: &mut Rt, idx: usize| {
        let (x, y) = rt.find(&format!("tab-{idx}")).unwrap();
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        settle(rt);
        assert!(
            matches!(rt.state.menu,Some((Menu::Cluster(n),_,_)) if n==idx),
            "{idx} {:?}",
            rt.state.menu
        );
    };
    menu(&mut rt, 0);
    click(&mut rt, "option-0");
    click(&mut rt, "option-1");
    assert_eq!(rt.state.labels["demo-west"], "Production");
    assert_eq!(rt.state.desk.current().cluster, "demo-local");
    menu(&mut rt, 1);
    click(&mut rt, "option-3");
    assert_eq!(rt.state.desk.tabs.len(), 2);
    assert_eq!(rt.state.desk.current().cluster, "demo-east");
    menu(&mut rt, 0);
    click(&mut rt, "option-2");
    assert_eq!(rt.state.desk.tabs.len(), 1);
    assert!(rt.state.logging());
    assert_eq!(rt.state.desk.current().cluster, "demo-west");
    assert!(rt.state.saved.is_empty());
    click(&mut rt, "new-tab");
    click(&mut rt, "choice-demo-local");
    let mut key = KeyEvent::from(Key::Command('w'));
    key.mods.shift = true;
    assert!(rt.state.key(&key));
    assert!(rt.state.desk.current().cluster.is_empty());
    assert_eq!(rt.state.desk.picker, Some(Picker::Cluster));
    assert!(rt.state.saved.is_empty());
    assert!(!rt.state.logging());
    assert!(session::snapshot(&rt.state).is_null());
}

#[test]
fn extra_fields_sort_numerically_and_survive_restore() {
    let mut rt = setup("pods");
    rt.update(|s, _| s.category(KINDS[5]));
    settle(&mut rt);
    click(&mut rt, "sort-3");
    let t = rt.state.desk.current();
    assert_eq!(t.sort, inventory::Sort::Field(0));
    let saved = session::snapshot(&rt.state);
    let mut fresh = setup("picker");
    fresh.state.previous_session = Some(saved);
    fresh.state.receive(vec![]);
    let t = fresh.state.desk.current();
    assert_eq!(t.kind.1, "replicasets");
    assert_eq!(t.sort, inventory::Sort::Field(0));
    let mut inventory = inventory::Inventory::default();
    for count in [11, 3, 7] {
        let item = inventory::Item::from(
            &serde_json::json!({"name":count.to_string(),"replicas":count}),
            t.kind,
        );
        inventory.rows.insert(item.key.clone(), item);
    }
    inventory.arrange("", false, t.sort, false);
    assert_eq!(&inventory.visible[..], ["/3", "/7", "/11"]);
}

#[test]
fn editor_dirty_discard_and_offline_write_block() {
    let mut rt = setup("detail");
    click(&mut rt, "edit");
    let clean = rt.state.panel.doc.text.clone();
    click(&mut rt, "yaml-save");
    assert!(rt.state.panel.error.contains("no changes"));
    input(&mut rt, "yaml-editor", "# changed\n");
    assert_ne!(rt.state.panel.doc.text, clean);
    click(&mut rt, "yaml-save");
    assert!(rt.state.panel.error.contains("Offline demo"));
    click(&mut rt, "panel-close");
    assert_eq!(rt.state.panel.confirm, Some(actions::Confirm::Discard));
    click(&mut rt, "cancel-confirm");
    assert!(rt.state.panel.dirty());
    click(&mut rt, "panel-close");
    click(&mut rt, "confirm");
    assert_eq!(rt.state.panel.page, Page::Closed);
    assert_eq!(rt.state.operation_id, 0);
}
#[test]
fn pending_action_cannot_commit_a_changed_selection() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "detail", true);
    s.open_panel(Page::Delete);
    s.validate_action();
    s.panel.pending = Some((45, actions::Stage::Validate));
    s.panel_response(45, Ok(serde_json::json!({"items":["Pod shop/old"]})));
    assert_eq!(s.panel.confirm, Some(actions::Confirm::Apply));
    s.move_row(true).unwrap();
    s.confirm_action();
    assert!(s.panel.error.contains("Selection changed"));
    assert!(s.panel.pending.is_none());
}
#[test]
fn mismatched_and_late_reads_never_replace_the_editor() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "detail", true);
    s.open_panel(Page::Edit);
    let initial = s.panel.doc.text.clone();
    s.panel.pending = Some((56, actions::Stage::Read));
    let changed = serde_json::json!({"uid":"other","yaml":"test"});
    s.panel_response(55, Ok(changed.clone()));
    assert!(s.panel.pending.is_some());
    s.panel_response(56, Ok(changed));
    assert!(s.panel.error.contains("replaced"));
    assert_eq!(s.panel.doc.text, initial);
    s.panel.pending = Some((57, actions::Stage::Read));
    s.panel_close();
    s.panel_response(57, Err("late".into()));
    assert_eq!(s.panel.page, Page::Closed);
    assert!(s.panel.error.is_empty());
}
#[test]
fn palette_tab_transfers_a_draft_without_a_chat_turn() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "detail", true);
    s.commands = Some(TextEdit::new("What changed?"));
    s.key(&KeyEvent::from(Key::Tab));
    assert_eq!(s.panel.page, Page::Chat);
    assert_eq!(s.panel.first.text, "What changed?");
    assert!(s.panel.data["chat"].is_null());
    assert_eq!(s.operation_id, 0)
}
#[test]
fn offline_sessions_never_start_a_terminal_or_forward() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "detail", true);
    s.open_panel(Page::Terminal);
    assert!(s.panel.console.is_none());
    s.open_panel(Page::Forward);
    s.panel.first = TextEdit::new("70000");
    s.forward();
    assert!(s.panel.error.contains("65535"));
    s.panel.first = TextEdit::new("8080");
    s.forward();
    assert!(s.panel.error.contains("Offline demo"));
    assert_eq!(s.operation_id, 0);
}

#[test]
fn cloud_discovery_source_selection_review_and_demo_isolation() {
    let mut rt = setup("picker");
    click(&mut rt, "picker-tab-2");
    click(&mut rt, "source-config");
    assert!(rt.find("source-aws-demo-west").is_none());
    click(&mut rt, "select-config");
    assert_eq!(rt.state.manager.selected[0].len(), 2);
    click(&mut rt, "select-config");
    assert!(rt.state.manager.selected[0].is_empty());
    click(&mut rt, "source-config");
    for (provider, source) in [
        ("aws", "demo-west"),
        ("gcp", "demo-project"),
        ("azure", "demo-subscription"),
    ] {
        click(&mut rt, provider);
        let source_key = format!("source-{provider}-{source}");
        let index = rt.state.manager.provider;
        if provider != "aws" {
            assert!(rt.state.manager.selected[index].contains(source));
            click(&mut rt, &source_key);
            assert!(rt.state.manager.selected[index].is_empty());
        }
        click(&mut rt, &source_key);
        click(&mut rt, "discover");
        assert_eq!(rt.state.manager.results.len(), 1);
        assert_eq!(rt.state.manager.results[0]["provider"], provider);
        click(&mut rt, "import-0");
        assert!(rt.state.manager.importing.is_some());
        click(&mut rt, "confirm-import");
        assert!(rt.state.manager.error.contains("Offline"));
        assert_eq!(rt.state.operation_id, 0);
        click(&mut rt, "dismiss-picker-error");
    }
    click(&mut rt, "picker-tab-1");
    assert!(rt.state.key(&KeyEvent::from(Key::Enter)) == false);
    assert!(rt.state.desk.current().cluster.is_empty());
    click(&mut rt, "picker-tab-0");
    assert!(rt.find("picker-search").is_some());
}

#[test]
fn cloud_streams_filter_stale_events_and_submit_the_reviewed_target() {
    use engine::{Method, Request, Update};
    use serde_json::json;
    for (index, provider, field) in [
        (0, "aws", "profile"),
        (1, "gcp", "projectId"),
        (2, "azure", "subscription"),
    ] {
        let mut s = Workspace::default();
        let (tx, rx) = mpsc::channel();
        s.desk.tx = Some(tx);
        s.desk.ready = true;
        s.picker_page = 2;
        s.desk.open(Picker::Cluster);
        s.manager.provider = index;
        s.manager.selected[index].insert("scope".into());
        s.discover();
        let Request::Discover(id, Some(body)) = rx.recv().unwrap() else {
            panic!()
        };
        assert_eq!(body["provider"], provider);
        assert_eq!(body[field], "scope");
        let event = |key: &str, t: &str, r: serde_json::Value| {
            Update::Discovery(
                id,
                Ok(json!({"type":"cloud.discover","payload":{"key":key,"type":t,"cluster":r}})),
            )
        };
        let key = body["key"].as_str().unwrap();
        s.discovery_event(id - 1, Err("stale".into()));
        let r = json!({"name":"alpha","id":"one","accountId":"account-1","region":"west","resourceGroup":"demo","availableRoles":["Viewer","Admin"]});
        s.receive(vec![
            event("wrong", "cluster", r.clone()),
            event(key, "cluster", r.clone()),
            event(key, "cluster", r),
            event(
                key,
                "status_update",
                json!({"id":"one","accessChecked":true,"hasAccess":true}),
            ),
            event(key, "complete", json!(null)),
        ]);
        assert_eq!(s.manager.results.len(), 1);
        assert!(matches!(rx.try_recv(),Ok(Request::Discover(n,None)) if n==id));
        assert_eq!(s.manager.results[0]["name"], "alpha");
        assert_eq!(s.manager.results[0]["hasAccess"], true);
        s.review_import(Some(0));
        s.manager.results[0]["name"] = json!("changed");
        s.confirm_import();
        let Request::Manage(token, Method::Post, path, request) = rx
            .try_iter()
            .find(|r| matches!(r, Request::Manage(_, Method::Post, _, _)))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(path, "cloud/import");
        assert_eq!(request["name"], "alpha");
        assert_eq!(request["clusterId"], "one");
        assert_eq!(request["provider"], provider);
        assert_eq!(request["resourceGroup"], "demo");
        assert_eq!(request["ssoRoleName"], "Viewer");
        s.receive(vec![Update::Operation(token, Ok(json!({"success":true})))]);
        assert_eq!(s.picker_page, 1);
        assert!(
            rx.try_iter()
                .any(|r| matches!(r,Request::Manage(_,Method::Get,path,_) if path=="clusters"))
        );
        s.receive(vec![event(key, "cluster", json!({"id":"late"}))]);
        assert_eq!(s.manager.results.len(), 1);
    }
}
#[test]
fn counts_keep_zero_retry_pending_and_reject_stale_contexts() {
    use engine::{Request, Update};
    use serde_json::json;
    let mut s = Workspace::default();
    let (tx, rx) = mpsc::channel();
    s.desk.tx = Some(tx);
    s.receive(vec![Update::Ready(vec!["team/a".into(), "team/b".into()])]);
    s.pick(Picker::Cluster);
    s.choose("team/a");
    let mut epoch = 0;
    let mut id = 0;
    let mut discovery = 0;
    let mut postgres = 0;
    let mut flux = 0;
    let mut crossplane = 0;
    for r in rx.try_iter() {
        match r {
            Request::Counts(Some((n, _))) => epoch = n,
            Request::Operation(n, path, _) => match path.as_str() {
                "resources/list?cluster=team%2Fa&category=argocd" => discovery = n,
                "resources/list?cluster=team%2Fa&category=cnpg" => postgres = n,
                "resources/list?cluster=team%2Fa&category=flux" => flux = n,
                "resources/list?cluster=team%2Fa&category=crossplane" => crossplane = n,
                "resources/list?cluster=team%2Fa&category=workloads" => id = n,
                _ => panic!("unexpected category request {path}"),
            },
            _ => {}
        }
    }
    assert!(epoch > 0 && id > 0 && discovery > 0);
    assert_ne!(id, discovery);
    assert!(crossplane > 0 && ![id, discovery, postgres, flux].contains(&crossplane));
    s.receive(vec![Update::Operation(
        crossplane,
        Ok(json!({"resources":[{"name":"compositions","group":"apiextensions.crossplane.io","count":1}]})),
    )]);
    assert_eq!(
        s.count("apiextensions.crossplane.io", "compositions"),
        Some(1)
    );
    assert!(flux > 0 && ![id, discovery, postgres].contains(&flux));
    s.receive(vec![Update::Operation(flux, Ok(json!({"resources":[]})))]);
    assert!(postgres > 0 && postgres != discovery && postgres != id);
    s.receive(vec![Update::Operation(
        postgres,
        Ok(json!({"resources":[{"name":"clusters","group":"postgresql.cnpg.io","count":2}]})),
    )]);
    assert_eq!(s.count("postgresql.cnpg.io", "clusters"), Some(2));
    s.receive(vec![Update::Operation(
        discovery,
        Ok(json!({"resources":[]})),
    )]);
    let stream = |n| {
        Update::Counts(
            epoch,
            Ok(
                json!({"topic":"counts:team/a","events":[{"channel":"counts","group":"apps","resource":"deployments","count":n}]}),
            ),
        )
    };
    s.receive(vec![stream(0),Update::Operation(id,Ok(json!({"resources":[{"name":"deployments","group":"apps","count":9},{"name":"jobs","group":"batch","count":2}]})))]);
    assert_eq!(s.count("apps", "deployments"), Some(0));
    assert_eq!(s.count("batch", "jobs"), Some(2));
    s.toggle_category("workloads");
    s.toggle_category("workloads");
    let Request::Operation(id, _, _) = rx.try_recv().unwrap() else {
        panic!()
    };
    s.receive(vec![Update::Operation(id,Ok(json!({"resources":[{"name":"deployments","group":"apps","countPending":true},{"name":"jobs","group":"batch"}]})))]);
    assert_eq!(s.count("apps", "deployments"), Some(0));
    assert_eq!(s.count("batch", "jobs"), None);
    s.pick(Picker::Cluster);
    s.choose("team/b");
    s.receive(vec![stream(17)]);
    assert_eq!(s.count("apps", "deployments"), None);
    s.switch(0);
    assert_eq!(s.count("apps", "deployments"), Some(0));
}

#[test]
fn sidebar_folds_search_and_pins_keep_category_counts() {
    let mut rt = setup("pods");
    click(&mut rt, "section-resources");
    assert!(rt.find("pods").is_none());
    assert!(rt.find("section-insights").is_some());
    input(&mut rt, "tree-search", "pods");
    assert!(rt.find("sidebar-count-pods").is_some());
    rt.update(|s, _| s.query = TextEdit::default());
    settle(&mut rt);
    assert!(rt.find("pods").is_none());
    click(&mut rt, "section-resources");
    let pin = |rt: &mut Rt| {
        let (x, y) = rt.find("workloads").expect("visible root");
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        settle(rt);
        click(rt, "option-0");
    };
    pin(&mut rt);
    assert!(rt.state.sidebar_pins.contains("workloads"));
    assert!(rt.find("section-pinned").is_some());
    click(&mut rt, "section-resources");
    assert!(rt.find("sidebar-count-pods").is_some());
    click(&mut rt, "section-pinned");
    assert!(rt.find("sidebar-count-pods").is_none());
    click(&mut rt, "section-pinned");
    pin(&mut rt);
    assert!(rt.find("section-pinned").is_none());
    assert!(rt.find("workloads").is_none());
    click(&mut rt, "section-resources");
    assert!(rt.find("sidebar-count-pods").is_some());
}
