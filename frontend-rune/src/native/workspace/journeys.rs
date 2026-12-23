//! Match each Electron route with a continuous Rune session. This fixed
//! manifest is reviewed source. Never execute steps read from runtime reports.
use super::*;

fn state(rt: &Rt) -> Snapshot {
    let mut snap = snapshot(rt);
    let s = &rt.state;
    let d = s.list(s.grid.active().unwrap_or(0));
    let t = d.current();
    snap.facts.insert(
        "sorted".into(),
        format!("{:?}-{}", t.sort, if t.desc { "desc" } else { "asc" }),
    );
    snap.facts
        .insert("visible".into(), s.visible().len().to_string());
    if s.desk.picker.is_some() {
        let options = s.options();
        snap.facts.insert("choices".into(), options.join(","));
        snap.facts
            .insert("choiceCount".into(), options.len().to_string());
        if s.picker_page == 1 {
            let names = snap
                .keys
                .iter()
                .filter_map(|k| k.strip_prefix("open-demo-"))
                .map(|k| format!("demo-{k}"))
                .collect::<Vec<_>>();
            snap.facts.insert("available".into(), names.join(","));
        }
    }
    for name in [
        "labels",
        "metadata",
        "permissions",
        "metrics",
        "network",
        "containers",
        "spec",
    ] {
        snap.facts
            .insert(format!("fold-{name}"), s.section_open(name).to_string());
    }
    for option in [
        "includeStatus",
        "includeMetadata",
        "keepDefaults",
        "includeUndeclared",
    ] {
        let enabled = s
            .panel
            .comparison
            .options
            .get(option)
            .copied()
            .unwrap_or(false);
        snap.facts
            .insert(format!("option-{option}"), enabled.to_string());
    }
    if s.logging() {
        snap.facts.insert(
            "lines".into(),
            view::log_rows(s).rendered_count().to_string(),
        );
        snap.facts.insert(
            "following".into(),
            (!s.log_options().detached && !s.log_desk().tail.paused).to_string(),
        );
        if let Some(text) = snap.facts.get("text:match-position").cloned() {
            snap.facts.insert("counter".into(), text);
        }
    }
    snap
}
fn outcome(s: &Snapshot, rule: &str) -> String {
    if rule.starts_with(['-', '+']) {
        s.keys.contains(&rule[1..]).to_string()
    } else {
        s.facts
            .get(rule.split_once('=').unwrap().0)
            .cloned()
            .unwrap_or_default()
    }
}

#[test]
#[ignore = "Run inside parity/readonly/run.py only"]
fn continuous() {
    let specs: Value =
        serde_json::from_str(include_str!("../../../parity/readonly/journeys.json")).unwrap();
    let mut rows = vec![];
    for compact in [false, true] {
        let mut seen = BTreeSet::new();
        for spec in specs.as_array().unwrap() {
            let scope = spec["name"].as_str().unwrap();
            let scene = spec["scene"].as_str().unwrap();
            let mut rt = open(scene, compact);
            let mut stopped = false;
            for step in spec["steps"].as_array().unwrap() {
                let id = step[0].as_str().unwrap();
                let key = step[1].as_str().unwrap();
                let rule = step[2].as_str().unwrap();
                assert!(seen.insert(id) && id.split_once('.').unwrap().0 == scope);
                let before = state(&rt);
                let protected = matches!(id, "pane-vertical.guard" | "pane-horizontal.guard");
                let prior_tab = protected.then(|| {
                    assert_eq!(key, "close-pane");
                    assert_eq!(rt.state.grid.leaves.len(), 1);
                    assert_eq!(rt.state.grid.active(), Some(0));
                    (session::snapshot(&rt.state), rt.state.desk.watch_id)
                });
                // At a pane width below 720 both clients move Minimap
                // into Filters. Restore the closed menu before the next task.
                let mut actions = match (compact, id) {
                    (true, "topology.map") => vec!["graph-filter", "graph-check-Minimap"],
                    (true, "topology.hide-map") => {
                        vec!["graph-check-Minimap", "graph-dismiss-filter"]
                    }
                    _ => vec![key],
                };
                if let Some(search) = step[3].as_str() {
                    assert!(matches!(
                        (id, search),
                        ("path.from", "net-query=checkout")
                            | ("path.to", "net-query=cart")
                            | ("ports.from", "net-query=auth")
                            | ("ports.to", "net-query=checkout")
                            | ("net-scope.platform", "net-namespace-platform")
                            | ("net-scope.shop", "net-namespace-shop")
                            | ("net-scope.reset", "net-namespace-")
                    ));
                    actions.push(search);
                }
                let error = if stopped {
                    Some("Previous step unavailable".to_owned())
                } else {
                    actions.iter().try_for_each(|a| enter(&mut rt, a)).err()
                };
                if matches!(id, "stale.retry" | "syncing.collapse") {
                    for _ in 0..60 {
                        rt.frame(1. / 60.);
                    }
                }
                let mut after = state(&rt);
                if let Some((saved, watch)) = prior_tab {
                    let kept = rt.state.grid.active() == Some(0)
                        && watch == rt.state.desk.watch_id
                        && saved == session::snapshot(&rt.state)
                        && after.keys.contains("active-list")
                        && after.keys.contains(key);
                    after.facts.insert("preservedTab".into(), kept.to_string());
                }
                let status = if stopped {
                    "skipped"
                } else if error.is_some() {
                    stopped = true;
                    "blocked"
                } else if !matches(&after, rule) {
                    "failed"
                } else if matches(&before, rule) {
                    "preexisting"
                } else {
                    "passed"
                };
                let mut row = json!({"id":id,"actions":actions,"width":if compact{900}else{1440},"scene":scene,"key":key,"status":status,"before":outcome(&before,rule),"observed":outcome(&after,rule),"expected":rule,"error":error});
                if (matches!(scope, "isolation" | "rates" | "net-scope") && !id.ends_with(".open"))
                    || (scope == "ports" && !matches!(id, "ports.open" | "ports.from" | "ports.to"))
                {
                    use actions::network::{PROTOCOLS, Tab};
                    let text = |key: &str| {
                        after
                            .facts
                            .get(&format!("text:{key}"))
                            .cloned()
                            .unwrap_or_default()
                    };
                    let f = &rt.state.panel;
                    let n = &f.network;
                    row["network"] = match n.tab {
                        Tab::Coverage => json!({
                            "view":"coverage", "ns":f.namespace,
                            "tiles":[text("net-total-pods"), text("net-ingress-pct"), text("net-egress-pct"), text("net-total-policies")],
                            "workload":text("net-entry-0-name"), "status":text("net-status-0"),
                            "ingress":text("net-ingress-0-0-name"), "policy":text("net-policy-0-name"),
                            "rules":text("net-rules-0"), "empty":text("net-empty"), "noPolicies":text("net-policies-empty"),
                        }),
                        Tab::Traffic => json!({
                            "view":"traffic","ns":f.namespace,"summary":text("net-flow-summary"),
                            "window":(["5m","15m","1h"][n.window]),"protocol":text("net-flow-protocol-0"),
                            "rate":text("net-flow-rate-0"),"errors":text("net-flow-errors-0"),
                            "p95":text("net-flow-p95-0"),"empty":text("net-traffic-empty-text"),
                        }),
                        Tab::Path => {
                            let targets = [&n.source, &n.dest]
                                .into_iter()
                                .filter(|r| !r.is_null())
                                .map(|r| {
                                    format!(
                                        "{}/{}",
                                        inventory::val(r, "namespace"),
                                        inventory::val(r, "name")
                                    )
                                })
                                .collect::<Vec<_>>();
                            json!({"view":"path", "targets":targets, "protocol":PROTOCOLS[n.protocol], "port":n.port.text,
                                "summary":text("net-verdict-summary"), "review":n.review.is_some()})
                        }
                        Tab::Forwards => Value::Null,
                    };
                }
                if matches!(scope, "offline" | "dropped" | "syncing" | "stale") {
                    let text = |key| {
                        after
                            .facts
                            .get(&format!("text:{key}"))
                            .cloned()
                            .unwrap_or_default()
                    };
                    row["interruption"] = json!({
                        "header":text("list-item-count"),
                        "title":text("connection-title"),
                        "description":text("connection-description"),
                        "freshness":text("freshness-description"),
                        "rows":rt.state.visible().len(),
                    });
                }
                if matches!(scope, "namespace" | "tree") {
                    let badges = after
                        .facts
                        .iter()
                        .filter_map(|(k, v)| {
                            let name = k.strip_prefix("text:sidebar-count-")?;
                            let name = name.strip_prefix("cluster-").unwrap_or(name);
                            Some(json!({"name": name, "count": v}))
                        })
                        .collect::<Vec<_>>();
                    row["sidebar"] = json!(badges);
                    if scope == "namespace" {
                        row["visibleRows"] = json!(rt.state.visible().len());
                    }
                }
                if status != "passed" {
                    println!("Mismatch {row}")
                }
                rows.push(row);
            }
        }
    }
    std::fs::create_dir_all("target/readonly").unwrap();
    std::fs::write(
        "target/readonly/journeys.json",
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
}
