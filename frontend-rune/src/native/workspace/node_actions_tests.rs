//! Offline pointer and pure response checks only. No submit buttons are clicked.
use super::*;
use crate::tests::{click, input, settle, setup};
type Rt = rune::Runtime<Workspace>;
fn node(action: &str) -> Rt {
    let mut rt = setup("pods");
    rt.update(|s, _| s.category(resources::ALL.into_iter().find(|k| k.1 == "nodes").unwrap()));
    settle(&mut rt);
    let id = format!("res-{}", rt.state.visible()[0]);
    click(&mut rt, &id);
    assert_eq!(rt.state.desk.current().kind.3, "Node");
    click(&mut rt, "more");
    assert!(rt.state.node_target_matches());
    click(&mut rt, action);
    assert!(rt.state.panel.node.active());
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt
}
fn disabled(rt: &Rt, key: &str) -> bool {
    let item = rt
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"));
    item.disabled || item.inert
}
fn text_visible(rt: &Rt, text: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some(text))
}
fn synthetic_review(s: &mut Workspace, outcome: Value) {
    assert!(s.demo && s.desk.tx.is_none());
    s.panel.node.reviewed = s.panel.node.draft(&s.panel);
    s.panel.pending = Some((101, Stage::Validate));
    s.panel_response(
        101,
        Ok(json!({"dryRun":true,"success":true,"review":"synthetic-ticket","result":outcome})),
    );
}
#[test]
fn drain_dialog_options_and_cancel() {
    let mut rt = node("node-drain");
    let a = &rt.state.panel.node;
    assert_eq!(a.command, Some(Command::Drain));
    assert!(a.ignore_daemonsets && !a.empty_dir);
    assert_eq!(a.grace.text, "30");
    assert!(disabled(&rt, "node-force") && disabled(&rt, "node-review"));
    click(&mut rt, "node-ignore-daemonsets");
    click(&mut rt, "node-emptydir");
    let f = &rt.state.panel;
    let draft = f.node.draft(f).unwrap();
    assert_eq!(draft["ignoreDaemonsets"], false);
    assert_eq!(draft["deleteEmptyDir"], true);
    assert!(draft.get("force").is_none());
    assert_eq!(draft["gracePeriod"], 30);
    assert_eq!(draft["target"]["namespace"], "");
    for invalid in ["", "-1", "1.5", "3601", "360000", " 1", "1a"] {
        rt.state.panel.node.grace = TextEdit::new(invalid);
        assert!(rt.state.panel.node.valid().is_err());
    }
    for valid in ["0", "3600"] {
        rt.state.panel.node.grace = TextEdit::new(valid);
        assert!(rt.state.panel.node.valid().is_ok());
    }
    settle(&mut rt);
    click(&mut rt, "node-cancel");
    assert_eq!(rt.state.panel.page, Closed);
    assert!(rt.state.panel.pending.is_none());
}
#[test]
fn taint_validation_and_effect_options() {
    let mut rt = node("node-taint");
    assert!(disabled(&rt, "node-review"));
    assert!(rt.state.panel.node.valid().is_err());
    input(&mut rt, "node-taint-key", "example.com/dedicated");
    assert!(rt.state.panel.node.valid().is_ok());
    input(&mut rt, "node-taint-value", "gpu");
    for n in [1, 2, 0] {
        click(&mut rt, "node-taint-effect");
        click(&mut rt, &format!("node-effect-{n}"));
        let f = &rt.state.panel;
        let draft = f.node.draft(f).unwrap();
        assert_eq!(draft["effect"], EFFECTS[n]);
        assert_eq!(draft["value"], "gpu");
        assert_eq!(draft["key"], "example.com/dedicated");
    }
    for key in [
        "bad/key/name",
        "invalid prefix/node",
        "Upper.Host/test",
        "/name",
        "trailing-",
        "foo./name",
    ] {
        rt.state.panel.node.key = TextEdit::new(key);
        assert!(rt.state.panel.node.valid().is_err());
    }
    rt.state.panel.node.key = TextEdit::new("foo");
    rt.state.panel.node.value = TextEdit::new("bad space");
    assert!(rt.state.panel.node.valid().is_err());
    settle(&mut rt);
    click(&mut rt, "node-cancel");
    assert_eq!(rt.state.panel.page, Closed);
}
#[test]
fn node_review_stale_identity_and_busy_guards() {
    let mut rt = node("node-drain");
    rt.update(|s, _| {
        synthetic_review(
            s,
            json!({"eligiblePods":[{"namespace":"shop","name":"api"}]}),
        )
    });
    settle(&mut rt);
    assert!(text_visible(&rt, "Pods to evict (1)"));
    assert!(rt.state.panel.node.ready() && disabled(&rt, "node-confirm"));
    assert!(
        !crate::session::snapshot(&rt.state)
            .to_string()
            .contains("synthetic-ticket")
    );
    click(&mut rt, "node-back");
    assert_eq!(rt.state.panel.node.step, Step::Edit);
    assert!(!rt.state.panel.node.ready());
    rt.update(|s, _| {
        s.panel.pending = Some((102, Stage::Validate));
        s.panel.node.reviewed = s.panel.node.draft(&s.panel);
    });
    settle(&mut rt);
    for key in ["node-cancel", "node-review", "node-emptydir", "node-grace"] {
        assert!(disabled(&rt, key), "enabled {key}");
    }
    rt.update(|s, _| {
        s.panel_close();
        assert!(s.panel.node.active());
        s.panel.target["uid"] = json!("replaced");
        s.panel_response(
            102,
            Ok(json!({"dryRun":true,"success":true,"review":"wrong","result":{}})),
        );
        assert!(!s.node_target_matches() && !s.panel.node.ready());
        assert!(s.panel.error.contains("changed"));
        assert!(s.desk.tx.is_none());
    });
    settle(&mut rt);
    click(&mut rt, "node-cancel");
    assert_eq!(rt.state.panel.page, Closed);
}
#[test]
fn drain_partial_and_empty_result_dialogs() {
    for empty in [true, false] {
        let mut rt = node("node-drain");
        let result = if empty {
            json!({})
        } else {
            json!({
                "deletedPods":[{"name":"web","namespace":"shop"}],
                "skippedPods":[{"name":"agent","namespace":"infra","reason":"DaemonSet pod"}],
                "failedPods":[{"name":"db","namespace":"shop","reason":"Budget exhausted"}]
            })
        };
        rt.update(|s, _| {
            assert!(s.demo && s.desk.tx.is_none());
            s.panel.pending = Some((103, Stage::Commit));
            s.panel_response(
                103,
                Ok(json!({"dryRun":false,"success":empty,"result":result})),
            );
        });
        settle(&mut rt);
        assert_eq!(rt.state.panel.node.step, Step::Results);
        assert!(text_visible(&rt, "Drain Results"));
        if empty {
            assert!(text_visible(&rt, "No pods were found on the node."));
        } else {
            for text in [
                "Deleted Pods (1)",
                "Skipped Pods (1)",
                "Failed to Delete (1)",
                "shop/web",
                "infra/agent",
                "shop/db",
                "DaemonSet pod",
                "Budget exhausted",
            ] {
                assert!(text_visible(&rt, text), "missing {text}");
            }
        }
        click(&mut rt, "node-ok");
        assert_eq!(rt.state.panel.page, Closed);
    }
}
#[test]
fn cordon_scope_and_disabled_states() {
    for (key, cmd) in [("node-cordon", "cordon"), ("node-uncordon", "uncordon")] {
        let mut rt = node(key);
        let f = &rt.state.panel;
        let draft = f.node.draft(f).unwrap();
        assert_eq!(draft["action"], cmd);
        assert!(draft.get("gracePeriod").is_none());
        assert_eq!(draft["target"]["kind"], "Node");
        assert_eq!(draft["cluster"], "demo-west");
        assert!(disabled(&rt, "node-review"));
        rt.update(|s, _| {
            let orig = s.panel.target.clone();
            for (field, val) in [
                ("namespace", "wrong"),
                ("apiVersion", "apps/v1"),
                ("kind", "Pod"),
                ("resourceVersion", "newer"),
                ("name", "other"),
            ] {
                s.panel.target[field] = json!(val);
                assert!(!s.node_target_matches());
                s.panel.target = orig.clone();
            }
            s.desk.inventory.live = false;
            assert!(!s.node_target_matches());
            s.desk.inventory.live = true;
            s.manager.initial_disabled(vec!["demo-west".into()]);
            assert_eq!(s.node_blocked(), Some("This cluster is disabled."));
            s.panel.cluster = "demo-east".into();
            assert!(!s.node_target_matches())
        });
        settle(&mut rt);
        click(&mut rt, "node-cancel");
    }
}

#[test]
fn node_context_menu_uses_clicked_target() {
    let mut rt = node("node-taint");
    click(&mut rt, "node-cancel");
    let key = rt.state.visible()[1].to_owned();
    let row = rt.state.desk.inventory.rows.get(&key).unwrap();
    let target_uid = row.uid.clone();
    assert_ne!(rt.state.desk.item().unwrap().uid, target_uid);
    let (x, y) = rt.find(&format!("res-{key}")).unwrap();
    rt.secondary_down(x.min(600.), y);
    rt.secondary_up(x.min(600.), y);
    settle(&mut rt);
    assert!(rt.find("node-context-menu").is_some());
    assert_eq!(rt.state.panel.target["uid"], target_uid);
    click(&mut rt, "node-drain");
    assert_eq!(rt.state.panel.node.command, Some(Command::Drain));
    assert_eq!(rt.state.panel.target["uid"], target_uid);
    assert!(disabled(&rt, "node-review"));
    click(&mut rt, "node-cancel");
    assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
}

#[test]
fn node_session_review_blocks_demo_and_replacements() {
    let mut rt = setup("pods");
    rt.update(|s, _| s.category(resources::ALL.into_iter().find(|k| k.1 == "nodes").unwrap()));
    settle(&mut rt);
    let id = format!("res-{}", rt.state.visible()[0]);
    click(&mut rt, &id);
    click(&mut rt, "more");
    click(&mut rt, "node-shell");
    assert_eq!(rt.state.panel.page, Shell);
    assert!(rt.find("node-session-review").is_some());
    assert!(rt.state.node_identity_matches() && disabled(&rt, "node-session-connect"));
    assert!(rt.state.panel.console.is_none() && rt.state.desk.tx.is_none());
    rt.update(|s, _| s.panel.target["uid"] = json!("changed"));
    settle(&mut rt);
    assert!(!rt.state.node_identity_matches() && disabled(&rt, "node-session-connect"));
    click(&mut rt, "node-session-cancel");
    assert_eq!(rt.state.panel.page, Closed);
    assert!(rt.state.panel.console.is_none() && rt.state.desk.tx.is_none());
}
