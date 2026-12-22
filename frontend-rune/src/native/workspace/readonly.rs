//! Test-only pointer traversal. The compiled cases are the entire allowlist.
//! No application startup, transport, clipboard adapter, OS window or service.
use super::*;
use rune::{Env, KeyEvent, Pick, Runtime};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Rt = Runtime<Workspace>;
type Map = BTreeMap<String, String>;

fn frame(rt: &mut Rt) {
    rt.frame(1. / 60.);
    rt.settle_all();
    rt.frame(1. / 60.);
    let s = &rt.state;
    assert!(s.demo && s.desk.tx.is_none() && s.grid.lists.values().all(|d| d.tx.is_none()));
    assert!(s.panel.console.is_none() && s.panel.confirm.is_none());
}

fn open(scene: &str, compact: bool) -> Rt {
    assert!(matches!(
        scene,
        "picker" | "pods" | "detail" | "logs" | "split" | "stack"
    ));
    let mut s = Workspace::default();
    fixture::open(&mut s, scene, !compact);
    let bounds = if compact { (900., 560.) } else { (1440., 900.) };
    let mut rt = Runtime::new(s, view::render, bounds, Env::new(!compact, 1.));
    frame(&mut rt);
    rt
}

// Scroll only the enclosing viewports. Refuse ambiguous, overlaid, hidden or
// disabled hits before pointer-down. Check again after hover changes the layout.
fn target(rt: &mut Rt, key: &str) -> Result<(f32, f32), String> {
    let point = |rt: &Rt| {
        let (x, y) = rt.find(key)?;
        let hits = |x| {
            rt.element_at_with(x, y, Pick::new().interactive(true))
                .is_some_and(|hit| hit.key.as_deref() == Some(key))
        };
        if hits(x) {
            return Some((x, y));
        }
        // A wide row's center may be outside the visible scrollport.
        let el = rt
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))?;
        [0.25, 0.75, 0.1, 0.9]
            .into_iter()
            .map(|p| el.rect[0] + el.rect[2] * p)
            .find(|&x| hits(x))
            .map(|x| (x, y))
    };
    let mut items = rt
        .elements()
        .into_iter()
        .filter(|e| !e.exiting && e.key.as_deref() == Some(key));
    let el = items.next().ok_or("absent")?;
    if key.starts_with("option-") {
        match rt.state.menu.map(|m| m.0) {
            Some(Menu::Bulk(_)) if el.label.as_deref() == Some("Compare") => (),
            Some(Menu::Container | Menu::Limit) => (),
            _ => return Err("unreviewed menu action".into()),
        }
    }
    if items.next().is_some() {
        return Err("ambiguous".into());
    }
    if el.inert || el.disabled {
        return Err("disabled".into());
    }
    if point(rt).is_none() {
        let key = key.to_owned();
        rt.update(move |_, tx| tx.scroll_into_view(key));
        frame(rt);
    }
    let (x, y) = point(rt).ok_or("clipped or covered")?;
    rt.pointer_move(x, y);
    frame(rt);
    let (x, y) = point(rt).ok_or("hover changed the hit")?;
    if !rt.elements().iter().any(|e| {
        e.key.as_deref() == Some(key) && !e.disabled && !e.inert && e.opacity * e.layer_opacity > 0.
    }) {
        return Err("unavailable after hover".into());
    }
    Ok((x, y))
}

fn press(rt: &mut Rt, (x, y): (f32, f32)) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frame(rt);
}

fn enter(rt: &mut Rt, step: &str) -> Result<(), String> {
    let (key, query) = step.split_once('=').unwrap_or((step, ""));
    let pos = target(rt, key)?;
    press(rt, pos);
    if !query.is_empty() {
        assert!(matches!(
            key,
            "resource-search"
                | "tree-search"
                | "log-search"
                | "picker-search"
                | "yaml-find"
                | "topo-search"
                | "shortcut-search"
        ));
        if !rt
            .elements()
            .iter()
            .any(|e| e.focused && e.key.as_deref() == Some(key))
        {
            return Err("input did not focus".into());
        }
        rt.key(KeyEvent::from(Key::Text(query.to_string())));
        frame(rt);
    }
    Ok(())
}

fn facts(rt: &Rt) -> Map {
    let s = &rt.state;
    let f = &s.panel;
    let id = s.grid.active().unwrap_or(0);
    let d = s.list(id);
    let t = d.current();
    let mut m = Map::new();
    macro_rules! fields { ($($k:literal:$v:expr),*$(,)?) => {$(m.insert($k.into(),($v).to_string());)*} }
    fields! {
        "page":format!("{:?}",f.page),"kind":t.kind.1,"cluster":s.desk.current().cluster,
        "ns":t.ns,"sort":format!("{:?}",t.sort),"desc":t.desc,"selection":d.selected.as_deref().unwrap_or(""),
        "checked":s.filter(id).map_or(0,|x|x.checked.len()),"pinned":s.grid.pinned.contains(&id),
        "panes":s.grid.leaves.len(),"collapsed":s.collapsed,"closed":format!("{:?}",s.closed_sections),
        "picker":format!("{:?}",s.desk.picker),"tab":s.picker_page,"provider":s.manager.provider,
        "sources":format!("{:?}",s.manager.selected),"profiles":format!("{:?}",s.manager.folded_profiles),
        "menu":format!("{:?}",s.menu.map(|m|m.0)),"controls":s.controls_open,
        "logs":s.logging(),"timestamps":s.timestamps,"wrap":s.wrap,"section":f.section,"focus":f.focus,
        "metric":f.metric,"range":f.range,"zoom":f.zoom,"history":f.history,"review":f.chat_preview,
        "context":!f.target.is_null(),"chatCluster":!f.chat_hide_cluster,
        "graph":f.expand_neighbors,"hidden":format!("{:?}",f.issue_hidden),
        "inline":f.comparison.inline,"diff":format!("{:?}",f.comparison.options),
        "sides":format!("{:?}",f.comparison.sides.iter().map(|x|x["name"].as_str()).collect::<Vec<_>>()),
        "argoSync":format!("{:?}",f.argo.sync),"argoHealth":format!("{:?}",f.argo.health),
        "argoSort":f.argo.sort,"argoSelected":format!("{:?}",f.argo.selected),
        "argoGroups":format!("{:?}",f.argo.collapsed),"argoDescending":f.argo.descending,
        "pgHealth":f.cnpg.health,"pgFold":format!("{:?}",f.cnpg.folded),"pgStorage":f.cnpg.storage,
        "pgSelected":format!("{:?}",f.cnpg.selected),"pgStale":f.cnpg.stale_only,
        "gitTool":f.gitops.tool,"gitKind":f.gitops.kind,"gitHealth":f.gitops.health,
        "error":f.error,"notice":s.notice.as_deref().unwrap_or(""),
    }
    fields! {
        "graphSelection":f.graph.selected, "graphMenu":f.graph.menu,"minimap":f.graph.minimap,
        "graphExpanded":format!("{:?}",f.graph.expanded),"graphSystem":f.graph.show_system,
        "graphUnused":f.graph.unused,"graphCollapse":f.graph.collapsed,
        "helmSort":f.helm.sort,"helmDescending":f.helm.descending,"revision":f.helm.revision,
        "folds":format!("{:?}",s.grid.inspection.folds),"containers":format!("{:?}",s.grid.inspection.containers),
        "link":s.grid.inspection.active.as_ref().map(|l|l.kind.as_str()).unwrap_or(""),
        "tabs":s.desk.tabs.len(),"inspector":s.grid.inspector,
        "images":s.grid.images.len(),"undetected":s.show_undetected,
        "pins":format!("{:?}",s.sidebar_pins),"groupEdit":format!("{:?}",s.manager.edit),
        "alias":s.manager.alias.as_deref().unwrap_or(""),"portal":s.manager.add_sso,
        "chooser":f.space.chooser,"selectionMode":s.manager.assign.as_deref().unwrap_or(""),
        "projects":f.argo.project_menu,"grouping":f.argo.group_menu,
        "shortcuts":s.shortcuts_open,"palette":s.commands.is_some(),
        "draft":if f.page == actions::Page::Chat {f.first.text.as_str()} else {""},
        "fixMode":format!("{:?}",f.fix_mode),
    }
    fields! {
        "graphHidden":format!("{:?}",f.graph.hidden),"graphIdle":f.graph.idle,
        "graphNs":f.namespace,"computed":f.helm.computed,"yamlMatch":format!("{}:{}",f.doc.anchor,f.doc.focus),
        "compareSource":f.comparison.source,"sourceA":inventory::val(&f.comparison.sides[0],"source"),
        "sourceB":inventory::val(&f.comparison.sides[1],"source"),
        "shortcutQuery":s.shortcut_query.text,"expanded":format!("{:?}",s.grid.sidebar.expanded),
        "operation":s.operation_id,"compareName":f.comparison.fields[5].text,
        "historyDepth":s.grid.back.len(),"futureDepth":s.grid.forward.len(),
        "reportOpen":f.second.text,"unchanged":f.comparison.unchanged,
        "argoCount":f.argo.selected.len(),"selectedSources":s.manager.selected[s.manager.provider].len(),
        "firstSide":inventory::val(&f.comparison.sides[0],"name"),
        "catalogKind":f.kind(),"nsVisible":t.kind.namespaced(),
        "toolsOpen":s.mcp.tools_visible(),
    }
    if s.logging() {
        let tail = &s.log_desk().tail;
        let o = s.log_options();
        fields! {
            "tail":s.log_desk().tail_lines,"container":tail.container,"pause":tail.paused,"previous":tail.previous,"regex":o.regex,
            "case":o.match_case,"only":o.log_filter,"levels":format!("{:?}",o.levels),"match":format!("{:?}",o.active_match),
            "warning":s.log_review_status().unwrap_or(""),
        }
    }
    m
}
struct Snapshot {
    keys: BTreeSet<String>,
    facts: Map,
}
fn snapshot(rt: &Rt) -> Snapshot {
    let mut snap = Snapshot {
        keys: BTreeSet::new(),
        facts: facts(rt),
    };
    for e in rt
        .elements()
        .into_iter()
        .filter(|e| !e.exiting && e.opacity * e.layer_opacity > 0.)
    {
        if let Some(key) = e.key {
            snap.keys.insert(key.clone());
            if let Some(text) = e.text {
                snap.facts.insert(format!("text:{key}"), text);
            }
            if e.focused {
                snap.facts.insert("focused".into(), key);
            }
        }
    }
    snap
}
fn matches(s: &Snapshot, rule: &str) -> bool {
    if let Some(key) = rule.strip_prefix('+') {
        return s.keys.contains(key);
    }
    if let Some(key) = rule.strip_prefix('-') {
        return !s.keys.contains(key);
    }
    let (k, v) = rule.split_once('=').expect("expected fact=value or +/-key");
    s.facts.get(k).is_some_and(|x| x == v)
}

fn observe(rt: &mut Rt, key: &str, rule: &str) -> Value {
    if rule == "disabled" {
        let els = rt
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && e.key.as_deref() == Some(key))
            .collect::<Vec<_>>();
        let ok = els.len() == 1
            && els[0].disabled
            && !els[0].inert
            && els[0].opacity * els[0].layer_opacity > 0.;
        return json!({"status":if ok {"disabled"}else{"failed"},"reason":"Check unavailable state without activation"});
    }
    let (x, y) = match target(rt, key) {
        Ok(pos) => pos,
        Err(reason) => return json!({"status":"blocked","reason":reason}),
    };
    let before = snapshot(rt);
    press(rt, (x, y));
    let after = snapshot(rt);
    let added: Vec<_> = after.keys.difference(&before.keys).take(16).collect();
    let removed: Vec<_> = before.keys.difference(&after.keys).take(16).collect();
    let changed: BTreeMap<_, _> = after
        .facts
        .iter()
        .filter(|(k, v)| before.facts.get(*k) != Some(*v))
        .map(|(k, v)| (k, [before.facts.get(k), Some(v)]))
        .collect();
    let status = if let Some(key) = rule.strip_prefix('~') {
        if before.facts.contains_key(key)
            && after.facts.contains_key(key)
            && changed.keys().any(|k| k.as_str() == key)
        {
            "passed"
        } else {
            "failed"
        }
    } else if rule == "?" {
        "observed"
    } else if !matches(&after, rule) {
        "failed"
    } else if matches(&before, rule) {
        "preexisting"
    } else {
        "passed"
    };
    json!({"status":status,"point":[x,y],"changed":changed,"added":added,"removed":removed})
}

#[test]
#[ignore = "Use parity/readonly/run.py to run the isolated click audit"]
fn buttons() {
    let cases: Value =
        serde_json::from_str(include_str!("../../../parity/readonly/native.json")).unwrap();
    let mut results = vec![];
    let mut inventory = vec![];
    let mut seen = BTreeSet::new();
    for case in cases.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        assert!(seen.insert(name), "duplicate route {name}");
        let scene = case["scene"].as_str().unwrap();
        let route = case["via"].as_array().unwrap();
        for compact in [false, true] {
            let width = if compact { 900 } else { 1440 };
            let mut first = true;
            for (key, expected) in case["checks"].as_object().unwrap() {
                let alt = &case["compact"][key];
                let alternate = compact && alt.is_object();
                let actual = if alternate {
                    alt["key"].as_str().unwrap()
                } else {
                    key
                };
                let expected = if alternate && alt["expect"].is_string() {
                    &alt["expect"]
                } else {
                    expected
                };
                let mut rt = open(scene, compact);
                let mut result = None;
                for action in route.iter().chain(
                    alt["via"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|_| alternate),
                ) {
                    let step = action.as_str().unwrap();
                    if let Err(reason) = enter(&mut rt, step) {
                        result = Some(
                            json!({"status":"blocked","reason":format!("via {step}: {reason}")}),
                        );
                        break;
                    }
                }
                if result.is_none() && first {
                    first = false;
                    for e in rt.elements().into_iter().filter(|e| {
                        !e.exiting
                            && matches!(
                                e.role,
                                "button" | "menuitem" | "tab" | "checkbox" | "switch"
                            )
                    }) {
                        inventory.push(json!({"scope":name,"width":width,"key":e.key,"label":e.label.or(e.accessible_name),"role":e.role,"disabled":e.disabled||e.inert,"visibleOpacity":e.opacity*e.layer_opacity>0.}));
                    }
                }
                let mut obs =
                    result.unwrap_or_else(|| observe(&mut rt, actual, expected.as_str().unwrap()));
                obs["scope"] = json!(name);
                obs["scene"] = json!(scene);
                obs["width"] = json!(width);
                obs["key"] = json!(key);
                if alternate {
                    obs["alternate"] = alt.clone();
                }
                obs["expected"] = expected.clone();
                results.push(obs);
            }
        }
    }
    let dir = "target/readonly";
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        format!("{dir}/native.json"),
        serde_json::to_vec(&json!({"results":results,"inventory":inventory})).unwrap(),
    )
    .unwrap();
}

/// Intercept messages before the transport. Every built-in category entry must
/// address the discovered resource, including aliases in Storage and Cluster.
#[test]
fn sidebar_watch_and_detail_contract() {
    use crate::engine::{Request, Update};
    use inventory::val;
    let manifest: Value = serde_json::from_str(include_str!("sidebar.json")).unwrap();
    let mut names = BTreeSet::new();
    for row in manifest
        .as_object()
        .unwrap()
        .values()
        .flat_map(|x| x.as_array().unwrap())
    {
        let name = val(row, "name");
        names.insert(name);
        let mut matches = KINDS
            .iter()
            .copied()
            .filter(|k| k.1 == name && k.2 == val(row, "group"));
        let kind = matches.next().unwrap_or_else(|| panic!("unmapped {name}"));
        assert!(matches.next().is_none(), "ambiguous {name}");
        let group = val(row, "group");
        let version = val(row, "version");
        assert_eq!(kind.3, val(row, "kind"));
        assert_eq!(
            kind.api_version(),
            if group.is_empty() {
                version.into()
            } else {
                format!("{group}/{version}")
            }
        );
        let ns = if row["namespaced"] == true {
            "shop"
        } else {
            ""
        };
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        let d = &mut s.desk;
        let (tx, rx) = mpsc::channel();
        d.tx = Some(tx);
        d.tab().ns = "shop".into();
        d.category(kind);
        let epoch = d.watch_id;
        let topic = format!("items:demo-west:{group}:{version}:{name}:{ns}");
        if name == "secrets" {
            let item = inventory::Item::from(
                &json!({"name":"example","namespace":"shop","data":{"key":"fixture-data"},"annotations":{"last-applied":"fixture-manifest"}}),
                kind,
            );
            assert!(!item.matches_search("fixture-"));
        }
        let item = json!({"name":"example","uid":"uid-1","namespace":ns,"resourceVersion":"1","kind":kind.3});
        d.receive(Update::Stream(
            epoch,
            Ok(json!({"topic":topic,"type":"bulk_list","epoch":1,"items":[item]})),
        ));
        d.receive(Update::Stream(
            epoch,
            Ok(json!({"topic":topic,"type":"sync_complete","epoch":1,"itemCount":1})),
        ));
        d.select(&format!("{ns}/example"));
        assert_eq!(
            d.item().unwrap().cells.len(),
            resources::schema(kind).len(),
            "{name}"
        );
        assert!(
            resources::schema(kind).len() + 3 + usize::from(kind.namespaced()) <= s.resize.len(),
            "{name}"
        );
        let mut seen = vec![];
        for msg in rx.try_iter() {
            match msg {
                Request::Watch(id, c, g, v, k, n) => {
                    assert_eq!(id, epoch);
                    assert_eq!(
                        (c.as_str(), g.as_str(), v.as_str(), k.as_str(), n.as_str()),
                        ("demo-west", group, version, name, ns)
                    );
                    seen.push("watch");
                }
                Request::Details(_, c, g, v, k, n, object, uid) => {
                    assert_eq!(
                        (
                            c.as_str(),
                            g.as_str(),
                            v.as_str(),
                            k.as_str(),
                            n.as_str(),
                            object.as_str(),
                            uid.as_str()
                        ),
                        ("demo-west", group, version, kind.3, ns, "example", "uid-1")
                    );
                    seen.push("details");
                }
                Request::StopLogs(_) => (),
                _ => panic!("unexpected request for {name}"),
            }
        }
        assert_eq!(seen, ["watch", "details"], "{name}");
        assert_eq!(d.current().ns, "shop");
    }
    assert_eq!(
        names.len() + 1,
        KINDS.len(),
        "ReplicaSets are not in the default sidebar"
    );
}

#[test]
fn container_sort_orders_distinct_names() {
    use inventory::{Inventory, Item, Sort};
    let mut list = Inventory::default();
    for (pod, container) in [("a", "worker"), ("z", "api")] {
        let item = Item::from(
            &json!({"name":pod,"namespace":"test","containers":[{"name":container}]}),
            POD,
        );
        list.rows.insert(item.key.clone(), item);
    }
    for (desc, expected) in [(false, "test/z"), (true, "test/a")] {
        list.arrange("", false, Sort::Containers, desc);
        assert_eq!(list.visible[0], expected);
    }
}

#[test]
fn direct_role_and_binding_inspectors_require_matching_identity() {
    use crate::engine::Update;
    for kind in KINDS
        .into_iter()
        .filter(|k| k.2 == "rbac.authorization.k8s.io")
    {
        let mut rt = open("pods", false);
        let ns = kind.namespace("shop");
        let key = format!("{ns}/example");
        rt.update(|s,_| {
            s.category(kind);
            let d=&mut s.desk;
            let item=json!({"name":"example","uid":"uid-1","namespace":ns,"resourceVersion":"1","kind":kind.3});
            d.receive(Update::Stream(d.watch_id,Ok(json!({"type":"bulk_list","epoch":2,"items":[item]}))));
            d.receive(Update::Stream(d.watch_id,Ok(json!({"type":"sync_complete","epoch":2,"itemCount":1}))));
        });
        frame(&mut rt);
        enter(&mut rt, &format!("res-{key}")).unwrap();
        assert_eq!(rt.state.selected_rbac().unwrap().kind, kind.3);
        let section = if kind.3.ends_with("Binding") {
            "binding"
        } else {
            "role-info"
        };
        enter(&mut rt, &format!("inspect-group-{section}")).unwrap();
        assert!(!rt.state.section_open(section));
        enter(&mut rt, "inspect-group-rbac-matrix").unwrap();
        assert!(!rt.state.section_open("rbac-matrix"));
        rt.update(|s, _| {
            let detail = s.desk.detail.as_mut().unwrap().as_mut().unwrap();
            detail["metadata"]["uid"] = json!("replacement");
            s.sync_inspection();
        });
        frame(&mut rt);
        assert!(rt.state.selected_rbac().is_none());
        assert!(rt.find("inspect-group-rbac-matrix").is_none());
    }
}

#[test]
fn inspector_drafts_preserve_identity_and_never_submit() {
    for compact in [false, true] {
        let mut rt = open("detail", compact);
        enter(&mut rt, "more").unwrap();
        rt.key(KeyEvent::from(Key::Escape));
        frame(&mut rt);
        assert_eq!(rt.state.panel.page, actions::Page::Closed);
        for action in ["draft-explain", "draft-optimize", "draft-fix"] {
            enter(&mut rt, "more").unwrap();
            let target = rt.state.panel.target.clone();
            let cluster = rt.state.panel.cluster.clone();
            enter(&mut rt, action).unwrap();
            let f = &rt.state.panel;
            assert_eq!(f.page, actions::Page::Chat);
            assert_eq!(f.target, target);
            assert_eq!(f.cluster, cluster);
            assert!(f.first.text.contains(&f.chat_resource()));
            assert!(f.pending.is_none() && f.focus.is_empty() && f.error.is_empty());
            if action == "draft-fix" {
                assert!(rt.find("send-chat").is_none());
                enter(&mut rt, "fix-proposal").unwrap();
                assert!(rt.find("send-chat").is_none());
                enter(&mut rt, "fix-draft").unwrap();
                let f = &rt.state.panel;
                assert!(f.first.text.contains("kanivet-patch"));
                assert_eq!(f.target, target);
                assert!(f.pending.is_none() && f.focus.is_empty() && f.error.is_empty());
            }
            enter(&mut rt, "panel-close").unwrap();
        }
        enter(&mut rt, "more").unwrap();
        enter(&mut rt, "draft-fix").unwrap();
        enter(&mut rt, "fix-cancel").unwrap();
        let f = &rt.state.panel;
        assert!(f.fix_mode.is_none() && f.target.is_null() && f.first.text.is_empty());
    }
}

#[test]
fn tree_slash_and_shortcut_filter_do_not_execute_commands() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        enter(&mut rt, "deployments").unwrap();
        rt.key(KeyEvent::from(Key::Text("/".into())));
        frame(&mut rt);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.focused && e.key.as_deref() == Some("tree-search"))
        );
        enter(&mut rt, "toggle-controls").unwrap();
        enter(&mut rt, "shortcuts").unwrap();
        enter(&mut rt, "shortcut-search=logs").unwrap();
        let labels = |rt: &Rt| {
            rt.elements()
                .into_iter()
                .filter(|e| !e.exiting)
                .filter_map(|e| e.text)
                .collect::<Vec<_>>()
        };
        let current = labels(&rt);
        assert!(current.iter().any(|x| x == "Logs and terminal"));
        assert!(!current.iter().any(|x| x == "Open in split pane"));
        enter(&mut rt, "clear-shortcut-search").unwrap();
        assert!(labels(&rt).iter().any(|x| x == "Open in split pane"));
        enter(&mut rt, "close-shortcuts").unwrap();
        assert!(!rt.state.shortcuts_open && !rt.state.logging());
        assert_eq!(rt.state.desk.current().kind.1, "deployments");
    }
}

#[test]
fn cached_login_status_and_disabled_restore_are_passive() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        for (code, title) in [
            ("login_required", "Sign-in Required"),
            ("login_failed", "Authentication Failed"),
            ("context_disabled", "Context Disabled"),
        ] {
            rt.update(|s, _| {
                s.managed(manager::Task::CurrentStatus("demo-west".into()),Ok(json!({
                "statuses":{"demo-west":{"errorCode":code,"healthy":false,"error":"Synthetic test"}}
            })))
            });
            frame(&mut rt);
            let elements = rt.elements();
            assert!(
                elements
                    .iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some(title))
            );
            assert_eq!(
                rt.find("context-reconnect").is_some(),
                code != "context_disabled"
            );
            assert!(rt.find("active-list").is_none());
        }
    }
    let s = open("pods", false);
    let mut resumed = Workspace::default();
    resumed.demo = true;
    let mut previous = session::snapshot(&s.state);
    previous["reopen"] = json!(true);
    resumed.previous_session = Some(previous);
    resumed.receive(vec![engine::Update::ContextIndex(
        vec!["demo-west".into(), "demo-east".into()],
        vec!["demo-west".into()],
    )]);
    assert!(resumed.desk.current().cluster.is_empty());
    assert!(!resumed.can_restore_cluster("demo-west"));
    assert!(resumed.can_restore_cluster("demo-east"));
    assert!(resumed.desk.tx.is_none());
}
