//! Test-only pointer traversal. The compiled cases are the entire allowlist.
//! No application startup, transport, clipboard adapter, OS window or service.
use super::*;
use rune::{Env, KeyEvent, Pick, Runtime};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[path = "journeys.rs"]
mod journeys;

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
        "picker"
            | "members"
            | "pods"
            | "detail"
            | "logs"
            | "split"
            | "stack"
            | "offline"
            | "dropped"
            | "syncing"
            | "stale"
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
    // Fixture preparation is separate from the click and its postcondition.
    if step == "@forwards" {
        assert!(
            rt.state.demo
                && rt.state.panel.page == actions::Page::Network
                && rt.state.panel.network.tab == actions::network::Tab::Forwards
        );
        rt.update(|s,_| s.panel.replace_forward_rows(json!({"portForwards":[
            {"id":"cart","cluster":"demo-west","kind":"Service","namespace":"shop","name":"cart","podName":"cart-5","localPort":18100,"port":80,"remotePort":8080,"active":true,"createdAt":"2026-01-02T00:00:00Z"},
            {"id":"auth","cluster":"demo-west","kind":"Pod","namespace":"platform","name":"auth","localPort":0,"port":443,"remotePort":443,"active":false,"createdAt":"2026-01-02T00:00:00Z"}
        ]})));
        frame(rt);
        return Ok(());
    }
    if step == "@repository" {
        assert!(rt.state.demo && rt.state.panel.page == actions::Page::Spaces);
        assert!(rt.state.desk.tx.is_none());
        rt.update(|s, _| s.panel.data = actions::spaces_model::review_fixture());
        frame(rt);
        return Ok(());
    }
    if step == "@stale-feed" {
        assert!(rt.state.demo && rt.state.panel.page == actions::Page::Changes);
        assert!(rt.state.panel.target.is_null() && rt.state.desk.tx.is_none());
        rt.update(|s, _| s.panel.error = "Temporary read failure".into());
        frame(rt);
        return Ok(());
    }
    if step == "@empty-history" {
        assert!(rt.state.demo && rt.state.inspector_history_active());
        rt.update(|s, _| s.grid.inspection.reads.history.data["entries"] = json!([]));
        frame(rt);
        return Ok(());
    }
    if step == "@stale-history" {
        assert!(rt.state.inspector_history_active());
        rt.update(|s, _| s.grid.inspection.reads.history.error = "Timed out".into());
        frame(rt);
        return Ok(());
    }
    if step == "@compare-summary" {
        assert_eq!(rt.state.panel.page, actions::Page::Compare);
        rt.update(|s,_| {
            let mut data = s.panel.data.clone();
            data["summary"]=json!([{"category":"identity","title":"Namespace","a":"platform","b":"shop","paths":["metadata.namespace"]}]);
            s.compare_response(data);
        });
        frame(rt);
        return Ok(());
    }
    if step == "@focus-source" {
        assert!(rt.state.grid.leaves.contains_key(&0) && rt.state.grid.leaves.len() == 2);
        rt.update(|s, _| s.grid.focus = 0);
        frame(rt);
        return Ok(());
    }
    if step == "@stale-report" {
        assert_eq!(rt.state.panel.page, actions::Page::Upgrade);
        rt.update(|s, _| s.panel.error = "Temporary read failure".into());
        frame(rt);
        return Ok(());
    }
    if step == "@long-comparison" {
        use rune_kit::diff::{LineRef, Side};
        assert_eq!(rt.state.panel.page, Page::Compare);
        rt.update(|s, _| {
            let side = |prefix: &str| {
                let mut yaml = String::from("kind: ConfigMap\ndata:\n");
                for i in 0..180 {
                    yaml.push_str(&format!("  item-{i}: {prefix}-{i}\n"));
                }
                json!({"yaml":yaml})
            };
            s.compare_response(json!({"a":side("a"),"b":side("b"),"stats":{"changed":180}}));
        });
        frame(rt);
        rt.update(|s, tx| {
            s.panel
                .comparison
                .diff
                .scroll_to_line(0, LineRef::new(Side::Old, 150), tx)
        });
        frame(rt);
        if rt.state.panel.comparison.diff.visible_rows().start < 40 {
            return Err("long comparison did not scroll".into());
        }
        return Ok(());
    }
    if matches!(step, "@partial-cluster" | "@partial-name") {
        let i = if step == "@partial-cluster" { 0 } else { 5 };
        if rt.state.panel.comparison.edit.is_none() {
            return Err("comparison side editor missing".into());
        }
        rt.update(move |s, _| {
            let text = s.panel.comparison.fields[i]
                .text
                .chars()
                .take(3)
                .collect::<String>();
            s.panel.comparison.fields[i] = TextEdit::new(text);
        });
        frame(rt);
        return Ok(());
    }
    if step == "secondary+active-list" {
        let (x, y) = target(rt, "active-list")?;
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        frame(rt);
        return Ok(());
    }
    if let Some(key) = step.strip_prefix("shift+") {
        assert!(matches!(key, "check-0" | "check-2" | "check-4" | "check-6"));
        let pos = target(rt, key)?;
        rt.physical_input(rune::PhysicalInput::Modifiers(rune::Mods {
            shift: true,
            ..Default::default()
        }));
        press(rt, pos);
        rt.physical_input(rune::PhysicalInput::Modifiers(rune::Mods::default()));
        return Ok(());
    }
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
                | "group-search"
                | "yaml-find"
                | "topo-search"
                | "shortcut-search"
                | "command-input"
                | "panel-filter"
                | "repository-filter"
                | "pf-filter"
                | "pf-query"
                | "net-query"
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
    let net = &f.network;
    let sheet = f.cost.evidence.as_ref();
    let review = &f.space.review;
    let mut m = Map::new();
    macro_rules! fields { ($($k:literal:$v:expr),*$(,)?) => {$(m.insert($k.into(),($v).to_string());)*} }
    fields! {
        "review-space":f.space.group,
        "review-mode":review.view.key(),"review-file":format!("{:?}",review.selected),
        "review-viewed":format!("{:?}",review.viewed),"review-hidden":review.hidden,
        "review-unified":review.unified,"review-hunk":format!("{:?}",review.preview.position),
        "review-login":review.github.login,"review-github":review.github.repo,
        "inline-history":s.inspector_history_active(),
        "timeline-filter":format!("{:?}",s.grid.inspection.reads.history.filter),
        "timeline-entries":s.grid.inspection.reads.history.entries().len(),
        "feed-range":f.changes.feed.range, "feed-frozen":f.changes.feed.frozen.is_some(),
        "feed-menu":format!("{:?}",f.changes.feed.menu),
        "feed-namespace":f.changes.feed.namespace,"feed-kind":f.changes.feed.kind,
        "feed-category":f.changes.feed.category,"feed-source":f.changes.feed.source,
        "feed-subject":s.grid.inspection.active.as_ref().map_or("",|l|l.name.as_str()),
        "feed-unified":f.changes.revision.unified,"feed-base":format!("{:?}",f.changes.revision.base),
        "feed-target":format!("{:?}",f.changes.revision.target),
        "timeline-error":s.grid.inspection.reads.history.error,
        "diff-line":format!("{:?}",f.comparison.diff.cursor().map(|pos|pos.at.line)),
        "clusterPrompt":if f.page==actions::Page::Overview { f.first.text.as_str() } else {""},
        "incSeverities":format!("{:?}",f.changes.timeline.severities),"incRoutine":f.changes.timeline.routine,
        "incRange":f.changes.timeline.range,"incFrozen":f.changes.timeline.frozen.is_some(),
        "incMenu":f.changes.timeline.menu.unwrap_or(""),"incSearch":f.changes.timeline.search,
        "certStatus":f.reports.status,"certSource":f.reports.source,"certSort":f.reports.sort,
        "certBin":format!("{:?}",f.reports.bin),"facet":f.cost.facet,
        "savings":f.cost.savings,"sizingSort":f.cost.sort,"sizingGroup":f.cost.group,
        "sizingCollapsed":f.cost.collapsed.len(),"sizingSelected":f.cost.selected.len(),"dismissed":f.cost.dismissed,
        "scenario":format!("{:?}",sheet.and_then(|x|x.candidate)),
        "scenarioChoice":sheet.map_or("",|x|x.container.as_str()),"evidenceWhy":sheet.is_some_and(|x|x.details),
        "sizingFilters":format!("{:?}",f.cost.values),
        "upgradeTarget":inventory::val(&f.data,"targetVersion"),
        "netTab":format!("{:?}",net.tab),"netWindow":net.window,"netIsolation":net.isolation,"netPort":net.port.text,"netChoices":if net.picker.is_some(){net.choices().len()}else{0},
        "netProtocol":net.protocol,"netPicker":format!("{:?}",net.picker),
        "netSrc":inventory::val(&net.source,"name"),"netDst":inventory::val(&net.dest,"name"),
        "probePlain":net.plain_probe,"netResult":inventory::val(&net.result,"verdict"),"netHop":format!("{:?}",net.hops),
        "netNs":f.namespace,"netOpen":format!("{:?}",net.expanded),
        "page":format!("{:?}",f.page),"kind":t.kind.1,"cluster":s.desk.current().cluster,
        "ns":t.ns,"sort":format!("{:?}",t.sort),"desc":t.desc,"selection":d.selected.as_deref().unwrap_or(""),
        "checked":s.filter(id).map_or(0,|x|x.checked.len()),"pinned":s.grid.pinned.contains(&id),
        "panes":s.grid.leaves.len(),"collapsed":s.collapsed,"closed":format!("{:?}",s.closed_sections),
        "picker":format!("{:?}",s.desk.picker),"tab":s.picker_page,"provider":s.manager.provider,
        "sources":format!("{:?}",s.manager.selected),"profiles":format!("{:?}",s.manager.folded_profiles),
        "menu":format!("{:?}",s.menu.map(|m|m.0)),"controls":s.controls_open,
        "logs":s.logging(),"timestamps":s.timestamps,"wrap":s.wrap,"section":f.section,"focus":f.focus,
        "metric":f.metric,"range":f.range,"zoom":f.zoom,"history":f.history,"review":f.chat_preview,"chatExpanded":f.chat_expanded.contains("attachments"),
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
        "focusedPane":s.grid.focus,
        "eachPod":f.graph.each_pod,"graphSelection":f.graph.selected, "graphMenu":f.graph.menu,"minimap":f.graph.minimap,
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
        "paletteCategory":s.palette.category,"paletteScope":s.palette.clusters.join(","),
        "paletteResults": if s.commands.is_some() {view::commands(s).len()} else {0},
        "groupDraft":s.manager.name.text,"aliasDraft":s.manager.alias_text.text,
        "draft":if f.page == actions::Page::Chat {f.first.text.as_str()} else {""},
        "fixMode":format!("{:?}",f.fix_mode),
    }
    fields! {
        "graphHidden":format!("{:?}",f.graph.hidden),"graphIdle":f.graph.idle,
        "graphNs":f.namespace,"computed":f.helm.computed,"yamlMatch":format!("{}:{}",f.doc.anchor,f.doc.focus),
        "compareSource":f.comparison.source,"sourceA":inventory::val(&f.comparison.sides[0],"source"),
        "sourceB":inventory::val(&f.comparison.sides[1],"source"),
        "contextB":inventory::val(&f.comparison.sides[1],"cluster"),
        "inspected-name":s.inspected().item().map(|item|item.name.clone()).unwrap_or_default(),
        "has-proposal":f.proposal_draft.is_some(),
        "shortcutQuery":s.shortcut_query.text,"expanded":format!("{:?}",s.grid.sidebar.expanded),
        "compareCluster":f.comparison.fields[0].text,"firstChangeVisible":f.comparison.diff.visible_rows().contains(&3),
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
    if f.network.tab == actions::network::Tab::Forwards {
        let pf = &f.network.forwards;
        m.insert("pfRows".into(), f.forward_rows().len().to_string());
        m.insert("pfNs".into(), pf.namespace.clone());
        m.insert(
            "pfDetails".into(),
            pf.expanded.iter().cloned().collect::<Vec<_>>().join(","),
        );
        if let Some(form) = &pf.form {
            m.insert(
                "pfChoices".into(),
                form.choices(&f.network.targets).len().to_string(),
            );
            m.insert(
                "pfTarget".into(),
                format!(
                    "{}:{}",
                    inventory::val(&form.target, "name"),
                    form.remote.text
                ),
            );
            m.insert("pfEdit".into(), form.editing.clone());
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
    let gesture = match key {
        "net-preview" => {
            assert_eq!(rule, "+network-tab");
            let Ok(pos) = target(rt, key) else {
                return json!({"status":"blocked","reason":"preview changed before double click"});
            };
            press(rt, pos);
            "double click"
        }
        "net-query" => {
            assert_eq!(rule, "netChoices=1");
            if !rt
                .elements()
                .iter()
                .any(|e| e.focused && e.key.as_deref() == Some(key))
            {
                return json!({"status":"blocked","reason":"query did not receive focus"});
            }
            rt.key(KeyEvent::from(Key::Text("checkout".into())));
            frame(rt);
            "click and type checkout"
        }
        _ => "click",
    };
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
    } else if rule == "focus-only" {
        if matches!(key, "kanivet-logo" | "detail-tab")
            && after.facts.get("focused").map(String::as_str) == Some(key)
            && changed.len() == 1
            && changed.keys().any(|key| key.as_str() == "focused")
            && before.keys == after.keys
        {
            "preserved"
        } else {
            "failed"
        }
    } else if rule == "?" {
        "observed"
    } else if key.starts_with("cluster-prompt-")
        && after.facts.get("focused").map(String::as_str) != Some("cluster-question")
    {
        "failed"
    } else if !matches(&after, rule) {
        "failed"
    } else if matches(&before, rule) {
        "preexisting"
    } else {
        "passed"
    };
    json!({"status":status,"gesture":gesture,"point":[x,y],"changed":changed,"added":added,"removed":removed})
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
                                "button"
                                    | "menuitem"
                                    | "tab"
                                    | "checkbox"
                                    | "switch"
                                    | "link"
                                    | "combobox"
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
    let catalog_only = KINDS
        .iter()
        .map(|k| k.1)
        .filter(|name| !names.contains(name))
        .collect::<BTreeSet<_>>();
    assert_eq!(
        catalog_only,
        BTreeSet::from(["replicasets", "customresourcedefinitions"])
    );
    assert_eq!(names.len() + catalog_only.len(), KINDS.len());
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

#[test]
fn no_cluster_hint_tracks_binding_and_more_dismissal_waits_for_exit() {
    for compact in [false, true] {
        let mut rt = open("picker", compact);
        enter(&mut rt, "cancel").unwrap();
        assert!(rt.find("no-cluster-tile").is_some());
        rt.update(|s, _| s.bindings.restore(&json!({"app.new":"ctrl+g"})));
        frame(&mut rt);
        let hint = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("no-cluster-hint"))
            .unwrap();
        assert!(hint.text.unwrap().contains(if cfg!(target_os = "macos") {
            "⌃G"
        } else {
            "Ctrl+G"
        }));
        enter(&mut rt, "open-cluster").unwrap();
        assert_eq!(rt.state.desk.picker, Some(Picker::Cluster));
        let mut rt = open("detail", compact);
        enter(&mut rt, "more").unwrap();
        enter(&mut rt, "panel-close").unwrap();
        assert!(rt.state.more_dismissed);
        rt.pointer_move(10., 10.);
        frame(&mut rt);
        assert!(!rt.state.more_dismissed);
    }
}

#[test]
fn shift_checks_only_extend_between_visible_current_identities() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        let keys = rt
            .state
            .visible()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let count = |rt: &Rt| rt.state.filter(0).unwrap().checked.len();
        for key in [
            "check-0",
            "check-0",
            "shift+check-4",
            "check-6",
            "shift+check-2",
        ] {
            enter(&mut rt, key).unwrap();
        }
        let checked = &rt.state.filter(0).unwrap().checked;
        assert_eq!(checked.len(), 7);
        for k in &keys[..7] {
            assert_eq!(checked.get(k), Some(&rt.state.desk.inventory.rows[k].uid));
        }
        // A hidden anchor adds only the clicked row. A new range must not
        // include unrelated rows between the two matching names.
        enter(&mut rt, "clear-selection").unwrap();
        enter(&mut rt, "check-0").unwrap();
        enter(&mut rt, "resource-search=checkout").unwrap();
        assert_eq!(rt.state.visible().len(), 2);
        enter(&mut rt, "shift+check-0").unwrap();
        assert_eq!(count(&rt), 2);
        assert!(rt.state.filter(0).unwrap().checked.contains_key(&keys[2]));
        enter(&mut rt, "clear-selection").unwrap();
        assert!(rt.state.grid.range_anchor.is_none());
        let mut rt = open("pods", compact);
        enter(&mut rt, "check-0").unwrap();
        enter(&mut rt, "check-0").unwrap();
        let k = keys[0].clone();
        rt.update(move |s, _| {
            s.desk.inventory.rows.get_mut(&k).unwrap().uid = "replacement".into();
        });
        frame(&mut rt);
        enter(&mut rt, "shift+check-4").unwrap();
        assert_eq!(count(&rt), 1);
        assert!(rt.state.filter(0).unwrap().checked.contains_key(&keys[4]));
        enter(&mut rt, "sort-1").unwrap();
        assert!(rt.state.grid.range_anchor.is_none());
        enter(&mut rt, "check-0").unwrap();
        enter(&mut rt, "deployments").unwrap();
        assert!(rt.state.grid.range_anchor.is_none());
    }
}

#[test]
fn shortcut_capture_conflict_cancel_and_tree_dispatch() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        for key in ["toggle-controls", "shortcuts", "edit-shortcut-tree.search"] {
            enter(&mut rt, key).unwrap();
        }
        // The default slash is reused by other contexts. Merely opening the
        // editor must not flag conflicts until a chord has been captured.
        assert!(rt.state.bindings.conflicts().is_empty());
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("Conflicts detected!"))
        );
        rt.key(KeyEvent::from(Key::Text("j".into())));
        frame(&mut rt);
        assert!(rt.state.bindings.conflicts().len() >= 2);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("Conflicts detected!"))
        );
        rt.key(KeyEvent::from(Key::Escape));
        frame(&mut rt);
        assert!(rt.state.shortcuts_open && rt.state.bindings.editing.is_none());
        assert!(rt.state.bindings.custom.is_empty());
        // Also reach the lower groups in a scrolled dialog and cancel in place.
        let key = "edit-shortcut-app.appearance";
        enter(&mut rt, key).unwrap_or_else(|e| {
            panic!(
                "{e} on {key} at {:?}, viewport {:?}",
                rt.find(key),
                rt.find("shortcut-list")
            )
        });
        enter(&mut rt, "cancel-shortcut").unwrap();
        assert!(rt.state.bindings.editing.is_none() && rt.state.bindings.custom.is_empty());
        enter(&mut rt, "close-shortcuts").unwrap();
        rt.update(|s, _| s.bindings.restore(&json!({"tree.search":"x"})));
        enter(&mut rt, "deployments").unwrap();
        rt.key(KeyEvent::from(Key::Text("/".into())));
        frame(&mut rt);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.focused && e.key.as_deref() == Some("tree-search"))
        );
        rt.key(KeyEvent::from(Key::Text("x".into())));
        frame(&mut rt);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.focused && e.key.as_deref() == Some("tree-search"))
        );
    }
}

#[test]
fn inspector_overflow_only_contains_the_secondary_pod_actions() {
    for compact in [false, true] {
        let mut rt = open("detail", compact);
        enter(&mut rt, "more").unwrap();
        let mut actual = rt
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && !e.inert && e.role == "menuitem")
            .map(|e| (e.rect[1], e.label.unwrap_or_default()))
            .collect::<Vec<_>>();
        actual.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(
            actual.iter().map(|e| e.1.as_str()).collect::<Vec<_>>(),
            [
                "Delete",
                "Compare",
                "Explain this YAML",
                "Optimize resources",
                "Fix with AI"
            ]
        );
        rt.key(KeyEvent::from(Key::Escape));
        frame(&mut rt);
        assert_eq!(rt.state.panel.page, actions::Page::Closed);
        for key in ["more", "edit", "topology", "open-forward", "retry-metrics"] {
            target(&mut rt, key).unwrap();
        }
    }
}

#[test]
fn comparison_errors_and_equality_do_not_expose_false_differences() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        for key in ["check-0", "check-1", "bulk-actions", "option-3"] {
            enter(&mut rt, key).unwrap();
        }
        let initial = rt.state.panel.data.clone();
        assert!(rt.find("compare-diff").is_some());
        for (a, b) in [
            ("Forbidden", ""),
            ("", "Not found"),
            ("Forbidden", "Timeout"),
        ] {
            let mut data = initial.clone();
            data["a"]["error"] = json!(a);
            data["b"]["error"] = json!(b);
            rt.update(move |s, _| s.compare_response(data));
            frame(&mut rt);
            assert_eq!(rt.find("compare-error-0").is_some(), !a.is_empty());
            assert_eq!(rt.find("compare-error-1").is_some(), !b.is_empty());
            assert!(rt.find("compare-diff").is_none());
            assert!(rt.find("explain-diff").is_none());
            assert!(rt.find("reconcile").is_none());
        }
        rt.update(|s, _| s.compare_load());
        frame(&mut rt);
        enter(&mut rt, "@compare-summary").unwrap();
        enter(&mut rt, "insight-0").unwrap();
        let at = rt.state.panel.comparison.diff.cursor().unwrap().at;
        assert_eq!(at.line, 4);
        assert_eq!(at.side, rune_kit::diff::Side::New);
        assert!(
            rt.elements()
                .into_iter()
                .any(|e| e.focused && e.key.as_deref() == Some("compare-diff"))
        );
        let mut equal = initial.clone();
        equal["b"] = equal["a"].clone();
        equal["identical"] = json!(true);
        equal["notes"] = json!(["One", "two", "three."]);
        rt.update(move |s, _| s.compare_response(equal));
        frame(&mut rt);
        assert!(rt.find("compare-identical").is_some());
        assert!(rt.find("compare-diff").is_some());
        assert!(rt.find("explain-diff").is_none());
        assert_eq!(snapshot(&rt).facts["text:compare-notes"], "One two three.");
        rt.update(|s, _| {
            s.panel.data = Value::Null;
            s.panel.pending = Some((999, actions::Stage::Read));
        });
        frame(&mut rt);
        assert!(rt.find("compare-loading").is_some());
        assert_eq!(target(&mut rt, "panel-refresh"), Err("disabled".to_owned()));
    }
}

#[test]
fn endpoint_search_accepts_hover_then_enter_and_escape_keeps_the_selection() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        enter(&mut rt, "Network").unwrap();
        let original = rt.find("net-destination").unwrap();
        enter(&mut rt, "net-destination").unwrap();
        let query = rt.find("net-query").unwrap();
        assert!((original.1 - query.1).abs() <= 2.);
        assert!((original.0 - query.0).abs() <= 20.);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.focused && e.key.as_deref() == Some("net-query"))
        );
        target(&mut rt, "net-target-1").unwrap();
        assert_eq!(rt.state.panel.network.choice, 1);
        rt.key(KeyEvent::from(Key::Enter));
        frame(&mut rt);
        assert_eq!(rt.state.panel.network.dest["name"], "cart");
        assert_eq!(rt.state.panel.network.port.text, "80");
        assert!(rt.find("net-query").is_none());
        enter(&mut rt, "net-destination").unwrap();
        rt.key(KeyEvent::from(Key::Text("another".into())));
        frame(&mut rt);
        rt.key(KeyEvent::from(Key::Escape));
        frame(&mut rt);
        assert_eq!(rt.state.panel.page, actions::Page::Network);
        assert_eq!(rt.state.panel.network.dest["name"], "cart");
        assert!(rt.find("net-query").is_none());
    }
}

#[test]
fn endpoint_search_keeps_addresses_out_of_source_and_does_not_infer_ports() {
    let mut n = actions::network::State::default();
    for (input, address) in [
        ("192.0.2.12:8080", "192.0.2.12"),
        ("192.0.2.12,", "192.0.2.12"),
        ("2001:db8::1", "2001:db8::1"),
    ] {
        n.query = TextEdit::new(input.to_owned());
        n.picker = Some(false);
        assert!(n.choices().is_empty());
        n.picker = Some(true);
        let rows = n.choices();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["ref"]["ip"], address);
        n.pick(&rows[0]);
        assert_eq!(n.dest["ip"], address);
        assert!(n.port.text.is_empty());
    }
    n.picker = Some(true);
    for invalid in ["host:8080", "999.0.2.12", "192.0.2.12:abc"] {
        n.query = TextEdit::new(invalid.to_owned());
        assert!(n.choices().is_empty());
    }
}

#[test]
fn network_uses_snapshot_reads_and_rejects_late_replies() {
    use actions::network::Tab;
    use engine::Request;
    let mut s = Workspace::default();
    fixture::open(&mut s, "pods", true);
    let (tx, rx) = std::sync::mpsc::channel();
    s.demo = false;
    s.desk.ready = true;
    s.desk.tx = Some(tx);
    let next = || match rx.try_recv().expect("expected one read") {
        Request::Operation(id, path, body) => (id, path, body),
        _ => panic!("only snapshot requests expected"),
    };
    s.open_panel(Page::Network);
    let (id, path, body) = next();
    assert_eq!(path, "network/targets?cluster=demo%2Dwest");
    assert!(body.is_none());
    s.panel_response(id, Ok(json!({"data":{"namespaces":["shop"]}})));
    let n = &mut s.panel.network;
    n.source = json!({"kind":"Pod","namespace":"shop","name":"front"});
    n.dest = json!({"kind":"Service","namespace":"shop","name":"api"});
    n.port = TextEdit::new("99999");
    s.network_check();
    assert!(!s.panel.error.is_empty() && rx.try_recv().is_err());
    s.panel.network.port = TextEdit::new("443");
    s.network_check();
    let (path_id, path, body) = next();
    assert_eq!(path, "network/path?cluster=demo%2Dwest");
    let payload = body.unwrap();
    assert_eq!(payload["port"], 443);
    assert_eq!(payload["protocol"], "TCP");
    assert_eq!(payload["source"]["name"], "front");
    assert_eq!(payload["destination"]["name"], "api");
    s.panel_response(path_id, Ok(json!({"data":{"verdict":"partial","hops":[]}})));
    s.panel.namespace = "shop".into();
    s.network_switch(Tab::Coverage);
    let (cov, path, body) = next();
    assert!(body.is_none());
    assert_eq!(path, "network/coverage?cluster=demo%2Dwest&namespace=shop");
    s.panel_response(path_id, Ok(json!({"data":{"pods":123}})));
    assert!(s.panel.pending.is_some() && s.panel.data.is_null());
    s.panel_response(cov, Err("denied".into()));
    assert_eq!(s.panel.error, "denied");
    s.network_switch(Tab::Traffic);
    let (flow, path, body) = next();
    assert_eq!(
        path,
        "network/flows?cluster=demo%2Dwest&namespace=shop&windowMinutes=5"
    );
    assert!(body.is_none());
    s.panel_response(flow, Ok(json!({"data":{"available":false,"sources":[]}})));
    assert!(s.panel.error.is_empty());
    s.panel_close();
    s.open_forwards();
    let (_, path, body) = next();
    assert_eq!(path, "cluster/portforwards?cluster=demo%2Dwest");
    assert!(body.is_none() && rx.try_recv().is_err());
}

#[test]
fn path_recheck_retains_only_the_matching_result() {
    use engine::Request;
    let mut s = Workspace::default();
    fixture::open(&mut s, "pods", true);
    s.open_panel(Page::Network);
    s.network_switch(actions::network::Tab::Traffic);
    let flow = s.panel.data["flows"][0].clone();
    s.network_check_flow(&flow);
    assert_eq!(s.panel.network.result["verdict"], "allowed");
    // Intercept the request at the channel, with no transport running.
    let (tx, rx) = std::sync::mpsc::channel();
    s.desk.tx = Some(tx);
    s.demo = false;
    s.desk.ready = true;
    s.network_check();
    let Request::Operation(id, path, Some(body)) = rx.try_recv().unwrap() else {
        panic!("expected snapshot read")
    };
    assert_eq!(path, "network/path?cluster=demo%2Dwest");
    assert_eq!(body["port"], 80);
    assert_eq!(s.panel.network.result["verdict"], "allowed");
    assert!(s.panel.network.review.is_none());
    s.network_check();
    assert!(rx.try_recv().is_err());
    let n = &mut s.panel.network;
    n.clear_result();
    n.port = TextEdit::new("443");
    s.panel_response(id, Ok(json!({"data":{"verdict":"allowed","port":80}})));
    assert_eq!(s.panel.network.port.text, "443");
    assert!(s.panel.pending.is_none() && s.panel.network.result.is_null());
}

#[test]
fn warning_hops_and_multi_object_links_follow_the_selected_resource() {
    for (key, kind, name) in [
        ("net-object-0", "Pod", "first"),
        ("net-ref-1-0", "NetworkPolicy", "deny-external"),
        ("net-grant-1-0", "NetworkPolicy", "allow-web"),
    ] {
        let mut rt = open("pods", false);
        for k in ["Network", "net-traffic", "net-flow-check-0"] {
            enter(&mut rt, k).unwrap();
        }
        let pod =
            |name: &str| json!({"kind":"Pod","namespace":"shop","name":name,"apiVersion":"v1"});
        let policy = |name: &str| json!({"kind":"NetworkPolicy","namespace":"shop","name":name,"apiVersion":"networking.k8s.io/v1"});
        rt.update(|s,_| {
            s.panel.section="network/path".into();
            s.panel.network_result(Ok(json!({"data":{"protocol":"TCP","port":80,"verdict":"partial","summary":"One pair is blocked.","hops":[
                {"id":"src","kind":"source","status":"pass","title":"Pods","detail":"Two pods","objects":[pod("first"),pod("second")]},
                {"id":"eg","kind":"egress","status":"warn","title":"Egress","detail":"Selected pods","objects":[pod("first")],
                 "policies":[policy("deny-external")],"allowedBy":[{"policy":policy("allow-web"),"index":2}],"reasons":["Not every pair is allowed."]},
                {"id":"in","kind":"ingress","status":"fail","title":"Ingress","detail":"Denied","reasons":["No matching rule"]},
                {"id":"dst","kind":"destination","status":"skip","title":"Unreached","detail":"No route"}
            ]}})));
        });
        frame(&mut rt);
        assert!(rt.find("net-object-1").is_none());
        assert!(rt.find("net-hop-details-1").is_some() && rt.find("net-hop-details-2").is_some());
        enter(&mut rt, "net-detail-1").unwrap();
        assert!(rt.find("net-ref-1-0").is_none());
        enter(&mut rt, "net-hop-1").unwrap();
        enter(&mut rt, key).unwrap();
        let link = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(
            (
                link.kind.as_str(),
                link.namespace.as_str(),
                link.name.as_str()
            ),
            (kind, "shop", name)
        );
        assert!(rt.state.panel.pending.is_none());
    }
}

#[test]
fn path_draft_evidence_can_be_reviewed_and_removed_without_sending() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        for id in [
            "Network",
            "net-traffic",
            "net-flow-check-0",
            "net-explain",
            "review-context",
        ] {
            enter(&mut rt, id).unwrap();
        }
        let f = &rt.state.panel;
        assert_eq!(f.page, actions::Page::Chat);
        let draft = f.first.text.clone();
        let chip = f.network_attachment.clone();
        assert_eq!(
            chip["label"],
            "Path check: Deployment shop/checkout → Service shop/cart"
        );
        assert_eq!(chip["cluster"], f.cluster);
        assert!(chip["text"].as_str().unwrap().starts_with(
            "Verdict: allowed (TCP/80); Checkout can reach cart over TCP port 80.\n- Source [pass]"
        ));
        assert!(!draft.contains("Verdict:"));
        assert!(rt.find("network-path-preview").is_some());
        enter(&mut rt, "detach-cluster").unwrap();
        assert_eq!(rt.state.panel.network_attachment, chip);
        enter(&mut rt, "detach-path").unwrap();
        let f = &rt.state.panel;
        assert_eq!(f.first.text, draft);
        assert!(
            f.network_attachment.is_null() && f.log_attachment.is_null() && f.chat_hide_cluster
        );
        assert!(
            f.focus.is_empty() && f.pending.is_none() && rt.find("network-path-preview").is_none()
        );
        assert!(rt.find("net-draft-backdrop").is_some());
        enter(&mut rt, "panel-close").unwrap();
        assert_eq!(rt.state.panel.page, actions::Page::Network);
        assert!(rt.find("net-verdict").is_some());
        assert_eq!(rt.state.panel.network.port.text, "80");
        enter(&mut rt, "net-pin").unwrap();
        enter(&mut rt, "net-explain").unwrap();
        assert!(rt.state.panel.network_resume.is_some());
        enter(&mut rt, "panel-close").unwrap();
        assert!(rt.state.network_pinned());
        assert_eq!(rt.state.panel.network.result["verdict"], "allowed");
    }
}

#[test]
fn probe_is_separate_from_snapshot_and_follows_identity() {
    let mut rt = open("pods", false);
    for id in [
        "Network",
        "net-source",
        "net-target-0",
        "net-destination",
        "net-target-1",
        "net-check",
        "net-probe",
    ] {
        let at = target(&mut rt, id).expect("expected probe control");
        press(&mut rt, at);
    }
    let s = &mut rt.state;
    assert!(s.panel.network.review.is_some() && s.panel.pending.is_none());
    assert!(s.probe_unavailable().unwrap().contains("Offline demo"));
    s.panel.network.port = TextEdit::new("81");
    assert!(s.probe_unavailable().unwrap().contains("changed"));
    s.panel_close();
    assert!(s.panel.network.review.is_none());
    s.panel.network.clear_result();
    s.review_probe();
    assert!(s.panel.network.review.is_none());
    assert!(s.desk.tx.is_none() && s.panel.pending.is_none());
}

#[test]
fn probe_result_keeps_cleanup_failure_visible() {
    let mut rt = open("pods", false);
    for id in [
        "Network",
        "net-source",
        "net-target-0",
        "net-destination",
        "net-target-1",
        "net-check",
        "net-probe",
    ] {
        let at = target(&mut rt, id).expect("expected probe control");
        press(&mut rt, at);
    }
    for (status, cleaned) in [("failed", false), ("reached", true)] {
        rt.update(|s,_|{
            s.review_probe();
            s.panel.section="network/probe".to_string();
            s.panel.pending=Some((90,actions::Stage::Commit));
            let res=Ok(json!({"data":{"status":status,"detail":"test","namespace":"shop","podName":"fixture-only","cleaned":cleaned,"command":"example only"}}));
            s.panel_response(89,res.clone());
            assert!(s.panel.network.probe["status"]!=status);
            s.panel_response(90,res);
            assert!(s.panel.network.review.is_none());
            assert_eq!(s.panel.network.probe["status"],status);
        });
        frame(&mut rt);
        assert_eq!(rt.find("probe-copy").is_some(), !cleaned);
        assert!(
            rt.elements()
                .iter()
                .any(
                    |e| e.text.as_deref().is_some_and(|t| t.contains(if cleaned {
                        "was deleted."
                    } else {
                        "could not be deleted."
                    }))
                )
        );
    }
    assert!(rt.state.desk.tx.is_none());
}

#[test]
fn environment_filter_is_local_and_tracks_container_identity() {
    for compact in [false, true] {
        let mut rt = open("detail", compact);
        rt.update(|s, _| {
            let d = s.inspected_mut().detail.as_mut().unwrap().as_mut().unwrap();
            let rows = (0..12)
                .map(|i| json!({"name":format!("VAR_{i}"),"value":format!("custom-{i}")}))
                .collect::<Vec<_>>();
            d["spec"]["containers"][0]["env"] = json!(rows);
            d["spec"]["containers"][1]["envFrom"] = json!([{"configMapRef":{"name":"fixture"}}]);
        });
        frame(&mut rt);
        let hit = |rt: &mut Rt, key: &str| {
            let xy = target(rt, key).unwrap_or_else(|e| panic!("{key} at compact={compact}: {e}"));
            press(rt, xy);
        };
        if rt.find("container-api").is_none() {
            hit(&mut rt, "inspect-group-containers");
        }
        if rt.find("container-env-api").is_none() {
            hit(&mut rt, "container-api");
        }
        hit(&mut rt, "container-env-api");
        assert!(rt.find("env-entry-api-9").is_some() && rt.find("env-entry-api-10").is_none());
        hit(&mut rt, "env-more-api");
        assert!(rt.find("env-entry-api-11").is_some());
        hit(&mut rt, "env-more-api");
        assert!(rt.find("env-entry-api-10").is_none());
        hit(&mut rt, "env-filter-api");
        rt.key(KeyEvent::from(Key::Text("CuSTOM-11".into())));
        frame(&mut rt);
        assert!(rt.find("env-entry-api-11").is_some() && rt.find("env-entry-api-0").is_none());
        rt.key(KeyEvent::from(Key::Text("x".into())));
        frame(&mut rt);
        assert!(rt.find("env-empty-api").is_some());
        hit(&mut rt, "env-clear-api");
        assert!(rt.find("env-entry-api-0").is_some());
        hit(&mut rt, "container-env-proxy");
        assert!(rt.find("env-entry-proxy-0").is_some());
        assert!(rt.find("env-filter-proxy").is_none());
        hit(&mut rt, "container-api");
        assert!(!rt.state.grid.inspection.environments.contains_key("api"));
        assert!(rt.state.grid.inspection.environments.contains_key("proxy"));
        rt.update(|s, _| {
            s.inspected_mut().selected_uid = "different-uid".into();
            s.sync_inspection();
        });
        frame(&mut rt);
        assert!(rt.state.grid.inspection.environments.is_empty());
    }
}

#[test]
fn replacement_is_explicit_and_scoped_to_the_current_watch() {
    for compact in [false, true] {
        let mut rt = open("detail", compact);
        let item = rt.state.desk.item().unwrap().clone();
        let watch = rt.state.desk.watch_id;
        let send = |rt: &mut Rt, id: u64, action: &str, uid: &str, rv: &str| {
            rt.update(|s,_|s.desk.receive(engine::Update::Stream(id,Ok(json!({"action":action,"item":{"name":item.name,"namespace":item.ns,"uid":uid,"resourceVersion":rv}})))));
            frame(rt);
        };
        send(&mut rt, watch + 1, "deleted", &item.uid, "10");
        assert!(rt.state.desk.item().is_some() && rt.find("lost-selection").is_none());
        send(&mut rt, watch, "deleted", &item.uid, "11");
        assert!(
            rt.state.desk.item().is_none()
                && rt.state.desk.detail.is_none()
                && rt.state.desk.tail.id == 0
        );
        assert!(rt.find("lost-selection").is_some() && rt.find("view-replacement").is_none());
        send(&mut rt, watch, "added", "other", "12");
        assert!(rt.state.desk.item().is_none());
        let pos = target(&mut rt, "view-replacement").unwrap();
        press(&mut rt, pos);
        assert_eq!(rt.state.desk.item().unwrap().uid, "other");
        assert!(rt.find("lost-selection").is_none());
        send(&mut rt, watch, "deleted", "other", "13");
        let pos = target(&mut rt, "dismiss-lost").unwrap();
        press(&mut rt, pos);
        assert!(rt.state.desk.lost_selection.is_none() && rt.find("lost-selection").is_none());
    }
}

#[test]
fn center_identity_is_not_transferred_to_a_replacement() {
    for compact in [false, true] {
        let mut rt = open("detail", compact);
        let pos = target(&mut rt, "move-detail").unwrap();
        press(&mut rt, pos);
        let b = rt.state.current_bookmark().unwrap();
        assert_eq!(rt.state.grid.detail_tab.as_ref(), Some(&b));
        assert!(rt.find("center-inspector").is_some() && rt.find("inspector").is_none());
        rt.update(|s,_|{
            let d=&mut s.desk;
            let old=d.item().unwrap().clone();
            d.receive(engine::Update::Stream(d.watch_id,Ok(json!({"action":"modified","item":{"name":old.name,"namespace":old.ns,"uid":"second","resourceVersion":"14"}}))));
            s.open_center_detail(&b);
        });
        frame(&mut rt);
        assert!(rt.state.desk.selected.is_none());
        assert!(rt.find("center-inspector").is_none() && rt.find("center-detail").is_none());
        let pos = target(&mut rt, "view-replacement").unwrap();
        press(&mut rt, pos);
        assert!(rt.find("inspector").is_some() && rt.find("center-detail").is_none());
        assert_eq!(rt.state.desk.selected_uid, "second");
    }
}

#[test]
fn forward_filters_and_destination_keyboard_are_local() {
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        for step in ["Network", "net-forwards", "@forwards", "pf-filter=8080"] {
            enter(&mut rt, step).unwrap();
        }
        assert_eq!(rt.state.panel.forward_rows().len(), 1);
        assert_eq!(rt.state.panel.forward_rows()[0].1["id"], "cart");
        assert!(rt.find("pf-details-1").is_none());
        for step in ["pf-namespace", "pf-ns-platform"] {
            enter(&mut rt, step).unwrap();
        }
        assert!(rt.state.panel.forward_rows().is_empty());
        assert_eq!(rt.state.panel.forward_total(), 2);
        assert_eq!(rt.state.panel.live_forwards().len(), 1);
        enter(&mut rt, "pf-new").unwrap();
        enter(&mut rt, "pf-query").unwrap();
        rt.key(KeyEvent::from(Key::Down));
        frame(&mut rt);
        rt.key(KeyEvent::from(Key::Enter));
        frame(&mut rt);
        let form = rt.state.panel.network.forwards.form.as_ref().unwrap();
        assert_eq!(form.target["name"], "auth");
        assert!(form.remote.text.is_empty());
        assert!(rt.state.panel.pending.is_none());
        enter(&mut rt, "pf-cancel").unwrap();
        assert!(rt.state.panel.network.forwards.form.is_none());
        assert_eq!(rt.state.panel.network.forwards.query.text, "8080");
        assert_eq!(rt.state.panel.network.forwards.namespace, "platform");
        assert_eq!(rt.state.panel.forward_total(), 2);
        enter(&mut rt, "net-path").unwrap();
        enter(&mut rt, "net-forwards").unwrap();
        assert!(rt.state.panel.network.forwards.query.text.is_empty());
    }
}

#[test]
fn forward_destination_menu_follows_input_without_moving_the_form() {
    fn rect(rt: &Rt, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .rect
    }
    for compact in [false, true] {
        let mut rt = open("pods", compact);
        for step in [
            "Network",
            "net-forwards",
            "pf-new",
            "pf-query=cart",
            "pf-target-0",
        ] {
            enter(&mut rt, step).unwrap();
        }
        let closed = rect(&rt, "pf-form");
        for pick in [false, true] {
            enter(&mut rt, "pf-destination").unwrap();
            let input = rect(&rt, "pf-query");
            let menu = rect(&rt, "pf-targets");
            assert_eq!(rect(&rt, "pf-form"), closed);
            assert!((menu[0] - input[0]).abs() < 1.);
            assert!((menu[1] - input[1] - input[3] - 4.).abs() < 1.);
            assert!((menu[2] - input[2]).abs() < 1.);
            for key in ["pf-target-0", "pf-target-1"] {
                target(&mut rt, key).unwrap();
            }
            if pick {
                enter(&mut rt, "pf-target-1").unwrap();
            } else {
                rt.key(KeyEvent::from(Key::Escape));
                frame(&mut rt);
            }
            assert!(rt.find("pf-targets").is_none());
            assert_eq!(rect(&rt, "pf-form"), closed);
            let f = rt.state.panel.network.forwards.form.as_ref().unwrap();
            assert_eq!(f.target["name"], if pick { "auth" } else { "cart" });
        }
        enter(&mut rt, "pf-cancel").unwrap();
        assert!(rt.state.panel.pending.is_none());
    }
}
