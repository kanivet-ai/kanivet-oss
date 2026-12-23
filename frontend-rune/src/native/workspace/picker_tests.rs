//! Isolated picker checks. No transport, platform services or cluster activation.
use super::*;
use crate::tests::{click, input, settle};
use rune::{Env, KeyEvent, Runtime};

fn picker(width: f32) -> Runtime<Workspace> {
    scene("picker", width)
}
fn scene(name: &str, width: f32) -> Runtime<Workspace> {
    let mut s = Workspace::default();
    let dark = width > 900.;
    fixture::open(&mut s, name, dark);
    let mut rt = Runtime::new(
        s,
        view::render,
        (width, if dark { 900. } else { 560. }),
        Env::new(dark, 1.),
    );
    rt.frame(0.);
    settle(&mut rt);
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt
}

#[test]
fn quick_find_and_groups_remount_only_after_leaving() {
    for width in [1440., 900.] {
        let mut rt = picker(width);
        input(&mut rt, "picker-search", "demo-west");
        assert_eq!(rt.state.options(), ["demo-west"]);
        click(&mut rt, "picker-tab-0");
        assert_eq!(rt.state.desk.filter.text, "demo-west");
        assert_eq!(rt.state.options(), ["demo-west"]);
        click(&mut rt, "picker-tab-1");
        input(&mut rt, "group-search", "east");
        assert!(rt.find("open-demo-east").is_some());
        assert!(rt.find("open-demo-west").is_none());
        click(&mut rt, "new-group");
        input(&mut rt, "group-name", "local");
        click(&mut rt, "new-group");
        click(&mut rt, "picker-tab-1");
        assert_eq!(rt.state.manager.name.text, "local");
        assert_eq!(rt.state.manager.search.text, "east");
        click(&mut rt, "picker-tab-2");
        click(&mut rt, "picker-tab-1");
        assert!(rt.state.manager.search.text.is_empty());
        assert!(rt.state.manager.name.text.is_empty());
        assert!(rt.find("group-name").is_none());
        assert!(rt.find("open-demo-west").is_some());
        click(&mut rt, "picker-tab-0");
        assert_eq!(rt.state.options().len(), 3);
        assert!(rt.state.desk.filter.text.is_empty());
        assert!(rt.state.manager.pending.is_empty() && rt.state.desk.current().cluster.is_empty());
    }
}

#[test]
fn group_cards_follow_assignments_and_viewport() {
    for width in [1440., 900.] {
        let mut rt = picker(width);
        rt.update(|s, _| {
            s.manager.groups = vec![
                json!({"id":7,"name":"West"}),
                json!({"id":8,"name":"Empty"}),
            ];
            s.manager.assigned = json!({"demo-west":7});
        });
        click(&mut rt, "picker-tab-1");
        let elements = rt.elements();
        let element = |key: &str| {
            elements
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        let [gx, gy, gw, gh] = element("drop-group-7").rect;
        let [ax, ay, aw, _] = element("drop-group-0").rect;
        if width <= 900. {
            assert!(
                ay >= gy + gh,
                "available clusters must follow assigned groups"
            );
            assert!(aw >= gw && (ax - gx).abs() < 1.);
        } else {
            assert!(ax >= gx + gw);
            assert!((aw - 420.).abs() < 1.);
        }
        let empty_height = element("drop-group-8").rect[3];
        assert!(empty_height < gh);
        assert!(element("up-7").disabled && element("down-8").disabled);
        assert!(!element("up-8").disabled && !element("down-7").disabled);
        assert!(rt.find("open-demo-west").is_some());
        click(&mut rt, "group-7");
        assert!(rt.find("open-demo-west").is_none());
        click(&mut rt, "group-8");
        let expanded = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("drop-group-8") && !e.exiting)
            .unwrap();
        assert!(expanded.rect[3] > empty_height);
        click(&mut rt, "picker-tab-0");
        click(&mut rt, "picker-tab-1");
        assert!(rt.find("open-demo-west").is_some());
        assert!(rt.state.manager.group_expansion.is_empty());
        assert!(rt.state.manager.pending.is_empty());
    }
}

#[test]
fn status_and_alias_labels_keep_context_identity() {
    let mut s = Workspace::default();
    fixture::open(&mut s, "picker", true);
    let host = "arn:aws:eks:eu-west-1:123:cluster/team";
    let guest = format!("vcluster:{host}:dev:app");
    let gke = "gke_lab_us-west1_team";
    s.desk.clusters = vec![guest.clone(), gke.into(), host.into()];
    assert_eq!(s.manager.caption(&guest), "app");
    assert_eq!(s.manager.member_name(&guest), "team › app");
    assert_eq!(s.manager.member_metadata(host), ("aws", "eu-west-1"));
    s.manager.aliases = json!({(&guest):"Developer", (host):"team", (gke):"Alias"});
    assert!(!s.manager.member_has_alias(host));
    assert!(s.manager.member_has_alias(&guest));
    assert_eq!(s.manager.member_name(&guest), "Developer");
    s.managed(Statuses,Ok(json!({"statuses":{(gke):{"healthy":true,"provider":"gcp","region":"us-west1-b","responseTimeMs":42},
        (host):{"healthy":false},(&guest):{"healthy":false}}})));
    assert_eq!(s.manager.member_metadata(gke), ("gcp", "us-west1-b"));
    assert_eq!(s.options()[0], gke);
    s.manager.groups = vec![json!({"id":42,"name":"Café"})];
    s.manager.assigned = json!({(gke):42});
    for q in ["ALIAS", "CAFÉ"] {
        s.desk.filter = TextEdit::new(q);
        assert_eq!(s.options(), [gke]);
    }
    assert!(s.manager.pending.is_empty() && s.desk.tx.is_none());
}

#[test]
fn quick_find_preserves_keyboard_selection_on_caret_motion() {
    for width in [1440., 900.] {
        let mut rt = picker(width);
        input(&mut rt, "picker-search", "demo");
        for key in [Key::Down, Key::Left, Key::Right] {
            rt.key(KeyEvent::from(key));
            settle(&mut rt);
            assert_eq!(rt.state.highlight, 1);
        }
        rt.key(KeyEvent::from(Key::Text("-west".into())));
        settle(&mut rt);
        assert_eq!(rt.state.options(), ["demo-west"]);
        assert_eq!(rt.state.highlight, 0);
        rt.key(KeyEvent::from(Key::Text("404".into())));
        settle(&mut rt);
        assert!(rt.state.options().is_empty());
        assert!(rt.state.manager.pending.is_empty());
    }
}

#[test]
fn disabled_contexts_are_searchable_but_never_keyboard_targets() {
    for width in [1440., 900.] {
        let mut rt = picker(width);
        rt.update(|s, _| {
            s.managed(
                Contexts,
                Ok(json!({"clusters":[
                    {"name":"demo-east","disabled":true},
                    {"name":"demo-local"},
                    {"name":"demo-west"}
                ]})),
            );
        });
        settle(&mut rt);
        let disabled = rt
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("choice-demo-east"))
            .unwrap();
        assert!(disabled.disabled);
        assert_eq!(rt.state.options(), ["demo-local", "demo-west"]);
        rt.key(KeyEvent::from(Key::Down));
        settle(&mut rt);
        assert_eq!(rt.state.options()[rt.state.highlight], "demo-west");
        input(&mut rt, "picker-search", "east");
        assert!(rt.state.options().is_empty());
        assert!(rt.find("choice-demo-east").is_some());
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(rt.state.desk.picker, Some(Picker::Cluster));
        click(&mut rt, "picker-tab-1");
        assert!(rt.find("context-toggle-demo-east").is_some());
        assert!(rt.state.desk.current().cluster.is_empty() && rt.state.manager.pending.is_empty());
    }
}

#[test]
fn fresh_contexts_discard_missing_drafts_and_stale_statuses() {
    let mut rt = picker(1440.);
    click(&mut rt, "picker-tab-1");
    click(&mut rt, "alias-demo-west");
    assert!(rt.find("context-toggle-demo-west").is_some());
    assert!(rt.find("assign-demo-west").is_none());
    rt.key(KeyEvent::from(Key::Text("draft".into())));
    rt.update(|s, _| {
        s.managed(
            Statuses,
            Ok(json!({"statuses":{
                "demo-east":{"healthy":false,"errorCode":"context_disabled"},
                "demo-west":{"healthy":true}
            }})),
        );
        s.managed(
            Metadata,
            Ok(json!({"clusters":[{"name":"demo-local","provider":"aws"}]})),
        );
        assert!(s.manager.context_disabled("demo-east"));
        assert!(s.desk.clusters.iter().any(|name| name == "demo-west"));
        s.managed(
            Contexts,
            Ok(json!({"clusters":[{"name":"demo-east"},{"name":"demo-new"}]})),
        );
    });
    settle(&mut rt);
    assert_eq!(rt.state.desk.clusters, ["demo-east", "demo-new"]);
    assert!(!rt.state.manager.context_disabled("demo-east"));
    assert!(rt.state.manager.status("demo-west").is_null());
    assert!(rt.state.manager.alias.is_none() && rt.state.manager.alias_text.text.is_empty());
    assert!(rt.find("alias").is_none() && rt.find("open-demo-new").is_some());
    click(&mut rt, "picker-tab-0");
    rt.update(|s, _| {
        s.highlight = 1;
        s.managed(Contexts, Ok(json!({"clusters":[{"name":"demo-new"}]})));
        assert_eq!(s.highlight, 0);
        s.managed(Contexts, Ok(json!({"clusters":[{"invalid":true}]})));
        assert_eq!(s.options(), ["demo-new"]);
        s.managed(Contexts, Ok(json!({"clusters":[]})));
        assert!(s.options().is_empty());
    });
    assert!(rt.state.manager.pending.is_empty() && rt.state.manager.error.is_empty());
    assert!(rt.state.desk.current().cluster.is_empty());
}

#[test]
fn refreshed_groups_drop_orphaned_edits_without_hiding_members() {
    let mut rt = picker(1440.);
    rt.update(|s, _| {
        s.manager.groups = vec![json!({"id":7,"name":"West"})];
        s.manager.assigned = json!({"demo-west":7});
    });
    click(&mut rt, "picker-tab-1");
    click(&mut rt, "rename-7");
    assert_eq!(rt.state.manager.edit, Some(7));
    rt.update(|s, _| s.managed(Groups, Ok(json!({"groups":[]}))));
    settle(&mut rt);
    assert!(rt.state.manager.name.text.is_empty() && rt.state.manager.edit.is_none());
    assert!(rt.find("group-name").is_none());
    assert!(rt.find("open-demo-west").is_some());
    assert!(rt.state.manager.pending.is_empty() && rt.state.manager.error.is_empty());
}

#[test]
fn member_group_controls_and_disabled_status() {
    for width in [1440., 900.] {
        let mut rt = scene("members", width);
        click(&mut rt, "picker-tab-1");
        let elements = rt.elements();
        let element = |key: &str| {
            elements
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        for (key, value) in [
            ("group-count-7", "2"),
            ("group-count-8", "0"),
            ("available-count", "1"),
            ("context-config-demo-east", "lab"),
            ("context-provider-demo-east", "AWS"),
            ("context-status-demo-east", "8ms"),
            ("context-status-demo-west", "Disabled"),
            ("context-status-demo-local", "Sign in"),
        ] {
            assert_eq!(element(key).text.as_deref(), Some(value), "{key}");
        }
        assert!(element("open-demo-west").disabled);
        assert_eq!(
            element("context-toggle-demo-west").label.as_deref(),
            Some("Enable context")
        );
        assert!(!element("context-toggle-demo-west").disabled);
        assert!(element("up-7").disabled && element("down-8").disabled);
        assert!(!element("open-demo-east").disabled);
        assert!(rt.find("reset-alias-demo-east").is_some());
        assert!(rt.find("reset-alias-demo-west").is_none());
        assert!(rt.find("unassign-demo-west").is_some());
        assert!(rt.find("unassign-demo-local").is_none());
        let [_, name_y, _, _] = element("cluster-name-demo-east").rect;
        let [_, edit_y, _, edit_h] = element("alias-demo-east").rect;
        assert!(edit_h == 18. && (edit_y - name_y).abs() <= 1.);
        click(&mut rt, "group-7");
        assert!(rt.find("open-demo-east").is_none() && rt.find("open-demo-west").is_none());
        click(&mut rt, "group-8");
        assert!(rt.find("group-drop-hint-8").is_some());
        click(&mut rt, "group-8");
        assert!(rt.find("group-drop-hint-8").is_none());
        click(&mut rt, "group-7");
        assert!(rt.find("open-demo-east").is_some() && rt.find("open-demo-west").is_some());
        assert!(rt.state.manager.pending.is_empty() && rt.state.manager.error.is_empty());
        assert!(rt.state.desk.current().cluster.is_empty() && rt.state.desk.tx.is_none());
    }
}

#[test]
fn member_editors_cancel_without_submitting() {
    for width in [1440., 900.] {
        let mut rt = scene("members", width);
        click(&mut rt, "picker-tab-1");
        let before = rt.find("open-demo-west").unwrap().1;
        click(&mut rt, "alias-demo-east");
        assert_eq!(rt.state.manager.alias_text.selected(), "East lab");
        assert!(rt.find("unassign-demo-east").is_none());
        assert!(rt.find("assign-demo-east").is_none());
        assert!(rt.find("context-status-demo-east").is_some());
        assert!((before - rt.find("open-demo-west").unwrap().1 - 16.).abs() <= 1.);
        rt.key(KeyEvent::from(Key::Text("Temporary".into())));
        settle(&mut rt);
        assert_eq!(rt.state.manager.alias_text.text, "Temporary");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("alias").is_none());
        assert_eq!(rt.state.manager.member_name("demo-east"), "East lab");
        assert!(rt.state.manager.alias_text.text.is_empty());
        click(&mut rt, "rename-7");
        assert_eq!(rt.state.manager.name.text, "Engineering");
        assert!(rt.find("group-count-7").is_some() && rt.find("open-demo-west").is_some());
        rt.key(KeyEvent::from(Key::End));
        rt.key(KeyEvent::from(Key::Text(" lab".into())));
        settle(&mut rt);
        assert_eq!(rt.state.manager.name.text, "Engineering lab");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("group-name").is_none());
        assert!(rt.state.manager.name.text.is_empty());
        assert_eq!(rt.state.manager.group_name("demo-east"), "Engineering");
        assert!(rt.state.manager.pending.is_empty() && rt.state.manager.error.is_empty());
        assert_eq!(rt.state.desk.picker, Some(Picker::Cluster));
        assert!(rt.state.desk.current().cluster.is_empty() && rt.state.desk.tx.is_none());
    }
}
