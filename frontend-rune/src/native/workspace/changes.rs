//! Resource history and read-only revision comparisons.
use super::*;
use actions::changes_state::{CHUNK, RANGES, SEVERITIES, api_version, link, snapshot};
use std::collections::{BTreeMap, BTreeSet};

#[path = "changes_incidents.rs"]
mod incidents;

fn source(value: &str) -> &str {
    match value {
        "replicaset" => "ReplicaSet",
        "controllerrevision" => "ControllerRevision",
        "helm" => "Helm",
        "argocd" => "Argo CD",
        "flux" => "Flux",
        "managedfields" => "managedFields",
        "event" => "Event",
        "creation" => "Metadata",
        other => other,
    }
}

fn caption(v: &Value) -> String {
    let title = if !val(v, "revision").is_empty() {
        format!("rev {}", val(v, "revision"))
    } else {
        val(v, "title").to_owned()
    };
    format!("{title} · {}", val(v, "time"))
}

fn pick(key: &str, title: &str, selected: bool, p: P) -> El {
    button(key, title, p)
        .px(8.)
        .fill(if selected { p.blue.alpha(0.23) } else { p.ctrl })
}

fn resource_link(key: &str, name: &str, v: &Value, f: &Panel, p: P) -> El {
    let Some(target) = link(v, &f.cluster) else {
        return label(name, 12., 500., p.fg).help(name.to_owned()).min_w(0.);
    };
    let cluster = f.cluster.clone();
    area(key, name, p)
        .px(4.)
        .h(23.)
        .min_w(0.)
        .child(label(name, 12., 500., p.blue).help(name.to_owned()))
        .on_press(move |s: &mut Workspace| s.change_link(&cluster, &target))
}

fn scroll_list(body: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}

fn revision_diff(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let r = &f.changes.revision;
    let entries = list(&f.data, "entries");
    let Some(target) = r.target.and_then(|n| entries.get(n)) else {
        return el();
    };
    let base = r.base.and_then(|n| entries.get(n));
    let name = base
        .map(caption)
        .unwrap_or_else(|| "Nothing (show revision)".into());
    let with = if val(target, "revision").is_empty() {
        "with this entry".to_string()
    } else {
        format!("with rev {}", val(target, "revision"))
    };
    let mut body = col()
        .key("revision-diff")
        .w_full()
        .gap(4.)
        .padding(5.)
        .fill(p.card)
        .border(1., p.line)
        .radius(9.);
    if r.loading.is_some() {
        return body.child(label("Loading revision…", 12., 500., p.sub).h(32.));
    }
    let mut controls = bar()
        .child(label("Compare", 12., 500., p.sub))
        .child(
            area("revision-baseline", &name, p)
                .grow(1.)
                .min_w(0.)
                .h(28.)
                .px(8.)
                .fill(p.ctrl)
                .child(
                    label(&name, 12., 500., p.fg)
                        .help(name.clone())
                        .grow(1.)
                        .min_w(0.),
                )
                .child(label("⌄", 13., 500., p.sub))
                .on_press(|s: &mut Workspace| {
                    let r = &mut s.panel.changes.revision;
                    r.choosing = !r.choosing
                }),
        )
        .child(label(with, 12., 500., p.sub));
    for (mode, key, title) in [
        (false, "revision-split", "Side by side"),
        (true, "revision-unified", "Unified"),
    ] {
        controls = controls.child(
            pick(key, title, r.unified == mode, p)
                .on_press(move |s: &mut Workspace| s.panel.changes.revision.mode(mode)),
        )
    }
    controls = controls.child(
        tool("revision-close", "Close comparison", &i::X, p).on_press(|s: &mut Workspace| {
            if let Some(n) = s.panel.changes.revision.target {
                s.revision_select(n)
            }
        }),
    );
    body = body.child(controls);
    if r.choosing {
        let mut menu = col().w_full().gap(3.).child(
            pick(
                "revision-none",
                "Nothing (show revision)",
                r.base.is_none(),
                p,
            )
            .w_full()
            .on_press(|s: &mut Workspace| s.revision_base(None)),
        );
        let mut count = 1;
        for (i, v) in entries
            .iter()
            .enumerate()
            .filter(|(i, v)| Some(*i) != r.target && snapshot(v))
        {
            count += 1;
            menu = menu.child(
                pick(
                    &format!("revision-choose-{i}"),
                    &caption(v),
                    Some(i) == r.base,
                    p,
                )
                .w_full()
                .on_press(move |s: &mut Workspace| s.revision_base(Some(i))),
            )
        }
        return body.child(
            col()
                .w_full()
                .h((count as f32 * 32.).min(218.))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(menu),
        );
    }
    if !r.error.is_empty() {
        return body.child(
            bar()
                .child(
                    label(&r.error, 12., 500., p.red)
                        .grow(1.)
                        .min_w(0.)
                        .help(r.error.clone()),
                )
                .child(button("revision-retry", "Try again", p).on_press(Workspace::revision_load)),
        );
    }
    if base.is_some_and(|b| b["source"] == target["source"]) {
        let diff = list(target, "diff");
        if !diff.is_empty() {
            let mut rows = col().w_full();
            for (i, d) in diff.iter().take(12).enumerate() {
                let old = d["old"].as_str().unwrap_or("—");
                let new = d["new"].as_str().unwrap_or("—");
                let path = val(d, "path");
                rows = rows.child(
                    row()
                        .w_full()
                        .key(format!("revision-field-{i}"))
                        .h(22.)
                        .center_y()
                        .gap(6.)
                        .child(
                            mono(path, 11.5, 500., p.fg)
                                .help(path.to_owned())
                                .grow(1.)
                                .min_w(0.),
                        )
                        .child(
                            label(old, 11.5, 400., p.red)
                                .help(old.to_owned())
                                .min_w(0.)
                                .grow(1.),
                        )
                        .child(label("→", 12., 400., p.sub))
                        .child(
                            label(new, 11.5, 400., p.green)
                                .help(new.to_owned())
                                .min_w(0.)
                                .grow(1.),
                        ),
                )
            }
            if diff.len() > 12 {
                rows = rows.child(
                    label(
                        format!("{} more fields in the diff below", diff.len() - 12),
                        12.,
                        400.,
                        p.sub,
                    )
                    .key("revision-fields-more"),
                )
            }
            body = body.child(
                col()
                    .w_full()
                    .h((diff.len() as f32 * 22.).min(88.))
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(rows),
            )
        }
    }
    if r.ready {
        let view = rune_kit::diff::DiffView::new(
            |s: &Workspace| &s.panel.changes.revision.diff,
            |s: &mut Workspace| &mut s.panel.changes.revision.diff,
        )
        .key("revision-yaml")
        .scroll_bar(true)
        .header_height(0.)
        .sticky_headers(false)
        .build(s, &Kit::neutral(p.dark));
        body = body.child(col().w_full().h(210.).fill(p.bg).child(view))
    }
    body
}

fn day(v: &Value, now: i64) -> String {
    let time = inventory::timestamp(val(v, "time"));
    if time <= 0 {
        return "Unknown time".into();
    }
    match now / 86400 - time / 86400 {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => val(v, "time").chars().take(10).collect(),
    }
}

fn history_row(f: &Panel, n: usize, v: &Value, p: P) -> El {
    let subject = &v["subject"];
    let detail = !f.target.is_null();
    let revision = detail && snapshot(v);
    let r = &f.changes.revision;
    let token = format!("entries-{n}");
    let open = f.second.text == token;
    let title = if !val(v, "revision").is_empty() {
        format!("rev {}   {}", val(v, "revision"), val(v, "title"))
    } else {
        val(v, "title").to_owned()
    };
    let mut subtitle = [
        resource(subject),
        val(v, "summary").to_owned(),
        val(v, "actor").to_owned(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    if subtitle.is_empty() {
        subtitle = val(v, "time").to_owned()
    }
    let mut item = area(format!("report-row-{n}"), &title, p)
        .w_full()
        .h(53.)
        .gap(8.)
        .px(9.)
        .child(dot(
            7.,
            if v["warning"] == true {
                p.orange
            } else {
                p.blue
            },
        ))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(4.)
                .child(label(&title, 13., 550., p.fg).help(title.clone()))
                .child(label(&subtitle, 12., 400., p.sub).help(subtitle.clone())),
        );
    for (on, label_text) in [
        (v["current"] == true, "Current"),
        (r.base == Some(n), "Baseline"),
        (r.target == Some(n), "Selected"),
    ] {
        if on {
            item = item.child(label(label_text, 11., 600., p.blue))
        }
    }
    item = item
        .child(label(source(val(v, "source")), 12., 500., p.sub))
        .child(
            label(
                val(v, "time").get(11..16).unwrap_or_default(),
                12.,
                400.,
                p.sub,
            )
            .help(val(v, "time").to_owned()),
        );
    if revision {
        return item
            .child(label("Diff", 12., 600., p.blue))
            .on_press(move |s: &mut Workspace| s.revision_select(n));
    }
    item = item
        .child(label(if open { "⌄" } else { "›" }, 12., 500., p.sub))
        .on_press(move |s: &mut Workspace| {
            s.panel.second = if open {
                TextEdit::default()
            } else {
                TextEdit::new(&token)
            };
        });
    let mut row = col().w_full().child(item);
    if open {
        let mut actions = bar();
        if !detail
            && !val(subject, "name").is_empty()
            && !val(subject, "kind").is_empty()
            && (val(subject, "cluster").is_empty() || subject["cluster"] == f.cluster)
        {
            let mut target = subject.clone();
            target["apiVersion"] = Value::String(api_version(subject));
            let cluster = f.cluster.clone();
            actions = actions.child(
                button(&format!("changes-history-{n}"), "View history", p).on_press(
                    move |s: &mut Workspace| {
                        if s.desk.current().cluster == cluster {
                            s.open_target(Changes, target.clone())
                        }
                    },
                ),
            )
        }
        for (field, key) in [("subject", "resource"), ("origin", "origin")] {
            if v[field].is_object() {
                actions = actions.child(resource_link(
                    &format!("changes-{key}-{n}"),
                    &resource(&v[field]),
                    &v[field],
                    f,
                    p,
                ))
            }
        }
        row = row.child(actions).child(description(v, p));
        for field in list(v, "fields").iter().filter_map(Value::as_str) {
            row = row.child(mono(field, 11.5, 400., p.sub).help(field.to_owned()))
        }
    }
    row
}

pub(super) fn render(s: &Workspace, p: P, mut body: El) -> El {
    let f = &s.panel;
    if f.page == Incidents {
        return incidents::render(s, p, body);
    }
    let entries = list(&f.data, "entries");
    if !f.target.is_null() {
        let names = list(&f.data, "sources")
            .iter()
            .filter_map(Value::as_str)
            .map(source)
            .collect::<Vec<_>>()
            .join(" · ");
        body = body.child(
            choose(
                f,
                p,
                &[
                    ("All", "all"),
                    ("Revisions", "revisions"),
                    ("Edits", "edits"),
                    ("Events", "events"),
                ],
            )
            .child(
                label(&names, 12., 500., p.sub)
                    .help(names.clone())
                    .grow(1.)
                    .min_w(0.),
            )
            .child(
                button("changes-feed", "Changes feed", p)
                    .on_press(|s: &mut Workspace| s.open_panel(Changes)),
            ),
        );
    }
    body = body.child(searchbar(f, p));
    let mut warnings = list(&f.data, "warnings")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    if f.data["truncated"] == true {
        warnings.push("Partial results")
    }
    if !warnings.is_empty() {
        let msg = warnings.join(" · ");
        body = body.child(label(&msg, 12., 500., p.orange).help(msg.clone()))
    }
    if f.changes.revision.target.is_some() {
        body = body.child(revision_diff(s, p))
    } else if !f.target.is_null() && entries.iter().any(snapshot) {
        body = body.child(label(
            "Select a revision to diff it against the one before, or pick any two.",
            12.,
            400.,
            p.sub,
        ))
    }
    let query = f.filter.text.trim().to_lowercase();
    let mut group = String::new();
    let mut results = col().w_full().gap(3.);
    let mut count = 0;
    let now = crate::fixture::clock(s);
    for (n, v) in entries.iter().enumerate() {
        let matches = match f.section.as_str() {
            "revisions" => snapshot(v),
            "edits" => matches!(val(v, "source"), "managedfields" | "creation"),
            "events" => v["source"] == "event",
            _ => true,
        };
        if !matches
            || (!query.is_empty()
                && ![
                    resource(&v["subject"]),
                    val(v, "title").into(),
                    val(v, "summary").into(),
                    val(v, "source").into(),
                    val(v, "actor").into(),
                    val(v, "time").into(),
                    val(v, "revision").into(),
                ]
                .join(" ")
                .to_lowercase()
                .contains(&query))
        {
            continue;
        }
        count += 1;
        if count > CHUNK + f.changes.extra {
            results = results.child(more(p));
            break;
        }
        let current = day(v, now);
        if current != group {
            group = current;
            results = results.child(label(&group, 12., 600., p.sub).h(23.))
        }
        results = results.child(history_row(f, n, v, p))
    }
    if !f.error.is_empty() {
        results = results
            .child(button("changes-retry", "Try again", p).on_press(Workspace::panel_refresh))
    } else if count == 0 {
        results = results.child(
            label(
                if f.target.is_null() {
                    "No changes match the current filters."
                } else if entries.is_empty() {
                    "The cluster keeps no history for this resource."
                } else {
                    "Nothing of this kind in the history."
                },
                13.,
                500.,
                p.sub,
            )
            .key("changes-empty"),
        )
    }
    body.child(scroll_list(results))
}

fn more(p: P) -> El {
    button("changes-more", "Show more", p)
        .on_press(|s: &mut Workspace| s.panel.changes.extra += CHUNK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use serde_json::json;
    #[test]
    fn revision_controls_choose_base_layout_and_history_filters() {
        let mut rt = setup("pods");
        rt.update(|s,_|{
            s.open_target(Changes,json!({"name":"api","kind":"Deployment","namespace":"shop","apiVersion":"apps/v1"}));
            s.panel.data=json!({"sources":["replicaset","flux"],"entries":[
                {"id":"now","title":"Current","revision":"3","source":"replicaset","hasSnapshot":true,"snapshot":"image: v3","diff":[{"path":"image","old":"v2","new":"v3"}]},
                {"id":"flux","title":"Synced","source":"flux","hasSnapshot":true,"snapshot":"image: v1"},
                {"id":"old","revision":"2","source":"replicaset","hasSnapshot":true,"snapshot":"image: v2"},
                {"id":"event","source":"event","title":"Created"}
            ]});
        });
        settle(&mut rt);
        click(&mut rt, "report-revisions");
        assert!(rt.find("report-row-3").is_none());
        click(&mut rt, "report-row-0");
        assert_eq!(rt.state.panel.changes.revision.base, Some(2));
        assert!(rt.find("revision-field-0").is_some() && rt.find("revision-yaml").is_some());
        click(&mut rt, "revision-unified");
        assert!(rt.state.panel.changes.revision.unified);
        click(&mut rt, "revision-split");
        assert!(!rt.state.panel.changes.revision.unified);
        click(&mut rt, "revision-baseline");
        assert!(rt.find("revision-choose-0").is_none());
        click(&mut rt, "revision-choose-1");
        assert_eq!(rt.state.panel.changes.revision.base, Some(1));
        assert!(rt.find("revision-field-0").is_none());
        click(&mut rt, "revision-baseline");
        click(&mut rt, "revision-none");
        assert!(rt.state.panel.changes.revision.base.is_none());
        click(&mut rt, "revision-close");
        assert!(rt.find("revision-diff").is_none());
        click(&mut rt, "report-events");
        assert!(rt.find("report-row-0").is_none() && rt.find("report-row-3").is_some());
    }

    #[test]
    fn feed_drills_into_subject_without_comparing_unrelated_entries() {
        let mut rt = setup("pods");
        rt.update(|s,_|{
            s.open_panel(Changes);
            s.panel.data=json!({"entries":[{"id":"change","hasSnapshot":true,"subject":{"kind":"Deployment","group":"apps","version":"v1","name":"api","namespace":"shop"}}]});
        });
        settle(&mut rt);
        click(&mut rt, "report-row-0");
        assert!(rt.find("revision-diff").is_none());
        click(&mut rt, "changes-history-0");
        assert_eq!(rt.state.panel.target["apiVersion"], "apps/v1");
        assert_eq!(rt.state.panel.target["name"], "api");
        click(&mut rt, "changes-feed");
        assert!(rt.state.panel.target.is_null());
    }
}
