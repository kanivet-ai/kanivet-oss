//! Resource history and read-only revision comparisons.
use super::*;
use actions::changes_state::{
    CHUNK, Clock, RANGES, SEVERITIES, api_version,
    feed::{FeedFilter, WINDOWS},
    link, snapshot, source,
};
use std::collections::{BTreeMap, BTreeSet};

#[path = "changes_incidents.rs"]
mod incidents;

use crate::view::inspector_view::inspector_history_view::{day_card, timeline_entry};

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
    let clock = Clock::new(s);
    let name = base
        .map(|e| clock.caption(e))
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
                    &clock.caption(v),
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

fn feed_controls(s: &Workspace, mut body: El, clock: Clock, p: P) -> El {
    let f = &s.panel;
    let feed = &f.changes.feed;
    if f.data["truncated"] == true {
        body = body.child(label(
            "Newest 1,000 changes · narrow the time range for more detail",
            12.,
            500.,
            p.sub,
        ));
    }
    let subtitle = "Rollouts, Helm upgrades and GitOps syncs, read from the cluster";
    let mut ranges = row().gap(2.).padding(2.).radius(7.).fill(p.ctrl);
    for (index, (name, _)) in WINDOWS.iter().enumerate() {
        let active = feed.range == index;
        ranges = ranges.child(
            area(format!("changes-range-{name}"), name, p)
                .h(24.)
                .px(8.)
                .fill(if active { p.card } else { p.ctrl })
                .child(label(*name, 12., 500., if active { p.fg } else { p.sub }))
                .on_press(move |s: &mut Workspace| {
                    if s.panel.changes.feed.range != index {
                        s.filter_changes(|f| f.range = index);
                    }
                }),
        );
    }
    let freeze = feed.frozen.map_or_else(
        || "Freeze".into(),
        |at| format!("Resume · through {}", clock.seconds(at)),
    );
    body = body.child(
        bar()
            .child(
                label(subtitle, 12.5, 400., p.sub)
                    .min_w(0.)
                    .grow(1.)
                    .help(subtitle),
            )
            .child(ranges)
            .child(button("changes-freeze", &freeze, p).on_press(Workspace::freeze_changes)),
    );
    let mut selectors = row().w_full().gap(8.).center_y().flex_wrap();
    for field in [
        FeedFilter::Namespace,
        FeedFilter::Kind,
        FeedFilter::Category,
        FeedFilter::Source,
    ] {
        let name = field.label(field.value(feed));
        selectors = selectors.child(
            area(format!("changes-{}", field.key()), name, p)
                .grow(1.)
                .min_w(90.)
                .px(8.)
                .h(28.)
                .gap(5.)
                .fill(p.ctrl)
                .child(
                    label(name, 12., 500., p.fg)
                        .grow(1.)
                        .min_w(0.)
                        .help(name.to_owned()),
                )
                .child(pic(&i::DOWN, 11., p.sub))
                .on_press(move |s: &mut Workspace| {
                    let menu = &mut s.panel.changes.feed.menu;
                    *menu = (*menu != Some(field)).then_some(field);
                }),
        );
    }
    body = body.child(selectors);
    if let Some(field) = feed.menu {
        let values = field.options(s);
        let mut menu = col().w_full().gap(2.);
        let height = (values.len() as f32 * 31.).min(155.);
        for (index, value) in values.iter().enumerate() {
            let selected = *value == field.value(feed);
            let name = field.label(value);
            let option = value.to_string();
            menu = menu.child(
                pick(
                    &format!("changes-{}-option-{index}", field.key()),
                    name,
                    selected,
                    p,
                )
                .w_full()
                .on_press(move |s: &mut Workspace| {
                    if selected {
                        s.panel.changes.feed.menu = None;
                    } else {
                        s.filter_changes(|feed| field.set(feed, option.clone()));
                    }
                }),
            );
        }
        body = body.child(
            col()
                .w_full()
                .key("changes-options")
                .h(height)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(menu),
        );
    }
    body
}

fn statusbar(s: &Workspace, clock: Clock, p: P) -> El {
    let f = &s.panel;
    let count = list(&f.data, "entries").len();
    let at = inventory::timestamp(val(&f.data, "collected"));
    let mut status = if at > 0 {
        format!("Collected {} · ", clock.seconds(at))
    } else {
        String::new()
    };
    status.push_str(&format!(
        "{count} change{}",
        if count == 1 { "" } else { "s" }
    ));
    if f.pending.is_some() {
        status.push_str(" · refreshing");
    }
    row()
        .w_full()
        .h(24.)
        .px(12.)
        .fill(p.side)
        .center_y()
        .child(label(status, 11.5, 400., p.sub))
}

fn open_history(f: &Panel, e: &Value, n: usize, p: P) -> El {
    let mut target = e["subject"].clone();
    target["apiVersion"] = Value::String(api_version(&target));
    let cluster = f.cluster.clone();
    row().w_full().pl(34.).pb(8.).child(
        button(&format!("changes-history-{n}"), "View history", p).on_press(
            move |s: &mut Workspace| {
                if s.desk.current().cluster == cluster && link(&target, &cluster).is_some() {
                    s.panel_close();
                    s.open_target(Changes, target.clone())
                }
            },
        ),
    )
}

pub(super) fn render(s: &Workspace, p: P, mut body: El) -> El {
    let f = &s.panel;
    if f.page == Incidents {
        return incidents::render(s, p, body);
    }
    let entries = list(&f.data, "entries");
    let feed = f.target.is_null();
    let clock = Clock::new(s);
    if feed {
        body = feed_controls(s, body, clock, p);
    } else {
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
    if !feed {
        body = body.child(searchbar(f, p));
    }
    let warnings = list(&f.data, "warnings")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    if !warnings.is_empty() {
        let label_text = if feed {
            "Some sources could not be read"
        } else {
            "Partial history"
        };
        let msg = format!("{label_text}: {}", warnings.join("; "));
        body = body.child(
            text(msg)
                .w_full()
                .wrap()
                .px(10.)
                .py(6.)
                .radius(7.)
                .fill(p.orange.alpha(0.11))
                .color(p.orange)
                .font(TextStyle::new(12., 400.).lh(17.)),
        )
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
    let mut results = col().w_full().gap(12.);
    let mut card = col();
    let mut count = 0;
    let limit = CHUNK + f.changes.extra;
    if !f.error.is_empty() {
        results = results
            .child(button("changes-retry", "Try again", p).on_press(Workspace::panel_refresh));
    } else if f.data.is_null() && f.pending.is_some() {
        let name = if feed {
            "Reading rollouts and releases…"
        } else {
            "Reading history from the cluster…"
        };
        results = results.child(label(name, 13., 400., p.sub).py(28.));
    } else {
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
            if count > limit {
                break;
            }
            let current = clock.day(v);
            if current != group {
                if !group.is_empty() {
                    results = results.child(card);
                }
                group = current;
                card = day_card(&group, p);
            } else {
                card = card.child(thin_line(hair(p)));
            }
            card = card.child(timeline_entry(s, clock, None, n, v, p));
            if feed && f.second.text == format!("entries-{n}") {
                card = card.child(open_history(f, v, n, p));
            }
        }
        if count == 0 {
            results = results.child(
                label(
                    if feed && !warnings.is_empty() {
                        "No matches in available sources. Coverage incomplete."
                    } else if feed {
                        "No changes reported for these filters."
                    } else if entries.is_empty() && matches!(f.section.as_str(), "" | "all") {
                        "The cluster keeps no history for this resource."
                    } else {
                        "Nothing of this kind in the history."
                    },
                    13.,
                    400.,
                    p.sub,
                )
                .key("changes-empty")
                .py(28.),
            );
        } else {
            results = results.child(card);
            if count > limit {
                results = results.child(
                    el().key(format!("changes-tail-{limit}"))
                        .w_full()
                        .h(1.)
                        .on_visible(|s: &mut Workspace, visible, _| {
                            if visible && s.panel.page == Changes {
                                s.panel.changes.extra += CHUNK;
                            }
                        }),
                );
            }
        }
    }
    body = body.child(scroll_list(results));
    if feed {
        body = body.child(statusbar(s, clock, p));
    }
    body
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
    fn feed_supersedes_stale_filters_and_rejects_mismatched_results() {
        use crate::engine::Request;
        let mut rt = setup("pods");
        let (tx, rx) = std::sync::mpsc::channel();
        let read = || match rx.try_recv().expect("expected feed read") {
            Request::Operation(id, path, None) => {
                assert!(path.starts_with("changes/feed?cluster=demo%2Dwest&since="));
                assert!(path.contains("&limit=1000"));
                (id, path)
            }
            _ => panic!("expected GET"),
        };
        rt.update(|s, _| {
            s.demo = false;
            s.desk.tx = Some(tx.clone());
            s.open_panel(Changes);
            let (old, _) = read();
            s.filter_changes(|feed| feed.source = "helm".into());
            let (new, path) = read();
            assert!(new != old && path.ends_with("&sources=helm"));
            s.panel_response(old, Err("stale".into()));
            assert!(s.panel.error.is_empty() && s.panel.data.is_null());
            s.panel_response(
                new,
                Ok(json!({"cluster":"demo-west","entries":[],"warnings":["partial"]})),
            );
            assert_eq!(s.panel.data["warnings"][0], "partial");
            s.panel_refresh();
            let (refresh, _) = read();
            assert_eq!(s.panel.data["warnings"][0], "partial");
            s.panel_response(
                refresh,
                Ok(json!({"cluster":"demo-west","entries":[{"subject":{"cluster":"demo-east"}}]})),
            );
            assert!(!s.panel.error.is_empty() && list(&s.panel.data, "entries").is_empty());
            s.freeze_changes();
            let (frozen, path) = read();
            assert!(path.contains("&until="));
            s.panel_close();
            s.panel_response(frozen, Ok(json!({"cluster":"demo-west","entries":[]})));
            assert!(s.panel.page == Closed && s.panel.data.is_null());
            assert!(rx.try_recv().is_err());
        });
    }

    #[test]
    fn feed_combines_filters_and_preserves_partial_coverage() {
        let mut rt = setup("pods");
        rt.update(|s, _| s.open_panel(Changes));
        settle(&mut rt);
        click(&mut rt, "changes-freeze");
        let frozen = rt.state.panel.changes.feed.frozen;
        assert!(frozen.is_some());
        click(&mut rt, "changes-range-7d");
        assert_eq!(list(&rt.state.panel.data, "entries").len(), 3);
        for (field, n) in [
            ("kind", 1),
            ("category", 2),
            ("source", 1),
            ("namespace", 5),
        ] {
            click(&mut rt, &format!("changes-{field}"));
            let option = format!("changes-{field}-option-{n}");
            rt.update(|_, tx| tx.scroll_into_view(option.clone()));
            settle(&mut rt);
            click(&mut rt, &option);
        }
        let f = &rt.state.panel.changes.feed;
        assert!(
            f.frozen == frozen
                && f.kind == "Deployment"
                && f.category == "image"
                && f.source == "replicaset"
                && f.namespace == "shop"
        );
        assert_eq!(list(&rt.state.panel.data, "entries").len(), 1);
        click(&mut rt, "changes-source");
        click(&mut rt, "changes-source-option-3");
        assert!(rt.find("changes-empty").is_some());
        rt.update(|s, _| {
            s.panel.data["warnings"] = json!(["Events unavailable"]);
            s.panel.data["truncated"] = json!(true);
        });
        settle(&mut rt);
        for expected in [
            "Some sources could not be read: Events unavailable",
            "Newest 1,000 changes · narrow the time range for more detail",
            "No matches in available sources. Coverage incomplete.",
        ] {
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some(expected)),
                "{expected}"
            );
        }
        click(&mut rt, "changes-freeze");
        assert!(rt.state.panel.changes.feed.frozen.is_none());
        assert_eq!(rt.state.panel.changes.feed.source, "helm");
        assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
    }

    #[test]
    fn feed_scroll_reveals_remaining_rows() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.open_panel(Changes);
            let e = &s.panel.data["entries"][0];
            s.panel.data["entries"] = Value::Array(
                (0..CHUNK + 2)
                    .map(|i| {
                        let mut row = e.clone();
                        row["id"] = json!(i.to_string());
                        row
                    })
                    .collect(),
            );
        });
        settle(&mut rt);
        let tail = format!("changes-tail-{CHUNK}");
        let last = format!("report-row-{}", CHUNK + 1);
        assert!(rt.find(&last).is_none());
        rt.update(|_, tx| tx.scroll_into_view(tail.clone()));
        settle(&mut rt);
        assert_eq!(rt.state.panel.changes.extra, CHUNK);
        assert!(rt.find(&last).is_some());
        assert!(rt.state.desk.tx.is_none());
    }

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
