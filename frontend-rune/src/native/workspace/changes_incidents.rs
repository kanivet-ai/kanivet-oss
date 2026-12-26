//! Timeline cards keep pre-filter record counts separate from matching groups.
use super::*;
use inventory::num;

fn incident_summary(summary: &Value, p: P) -> El {
    let mut stats = row().key("incident-summary").w_full().gap(10.);
    for (field, title, color) in [
        ("critical", "Critical", p.red),
        ("warning", "Warning", p.orange),
        ("info", "Info", p.blue),
        ("routine", "Routine", p.sub),
        ("total", "Records before severity and routine filters", p.fg),
    ] {
        stats = stats.child(
            col()
                .key(format!("incident-stat-{field}"))
                .grow(if field == "total" { 2.5 } else { 1. })
                .min_w(0.)
                .gap(4.)
                .padding(10.)
                .fill(p.card)
                .radius(10.)
                .child(label(title, 12., 600., p.sub).help(title.to_owned()))
                .child(label(num(summary, field).to_string(), 22., 600., color)),
        )
    }
    stats
}

fn related<'a>(v: &Value, markers: &BTreeMap<&str, &'a Value>) -> Vec<&'a Value> {
    list(v, "relatedChanges")
        .iter()
        .filter_map(|id| markers.get(id.as_str()?).copied())
        .collect()
}
fn related_changes(s: &Workspace, n: usize, markers: &[&Value], p: P) -> El {
    let mut body = col()
        .key(format!("incident-changes-{n}"))
        .w_full()
        .gap(3.)
        .child(hline(p))
        .child(label(
            "Earlier in this namespace · name match, causality unconfirmed",
            11.5,
            500.,
            p.sub,
        ));
    for (i, v) in markers.iter().take(4).enumerate() {
        let title = if v["kind"] == "HelmRelease" {
            val(v, "title").to_owned()
        } else {
            format!(
                "{} {}: {}",
                val(v, "kind"),
                val(v, "name"),
                first(v, &["summary", "title"])
            )
        };
        let age = fixture::relative_age(s, inventory::timestamp(val(v, "time")));
        let stamp = format!("{} · {age}", source(val(v, "source")));
        body = body.child(
            row()
                .w_full()
                .h(24.)
                .gap(5.)
                .center_y()
                .child(dot(6., p.blue))
                .child(
                    resource_link(&format!("incident-related-{n}-{i}"), &title, v, &s.panel, p)
                        .grow(1.),
                )
                .child(label(stamp, 11.5, 400., p.sub).help(val(v, "time").to_owned())),
        )
    }
    if markers.len() > 4 {
        body = body.child(
            label(format!("and {} more", markers.len() - 4), 11.5, 500., p.sub)
                .key(format!("incident-more-{n}")),
        )
    }
    body
}

fn card(s: &Workspace, n: usize, v: &Value, markers: &BTreeMap<&str, &Value>, p: P) -> El {
    let severity = val(v, "severity");
    let tone = match severity {
        "critical" => p.red,
        "warning" => p.orange,
        _ => p.blue,
    };
    let reason = val(v, "reason");
    let count = num(v, "count");
    let mut heading = row()
        .w_full()
        .center_y()
        .h(23.)
        .gap(7.)
        .child(
            label(severity, 11.5, 600., tone)
                .px(6.)
                .py(3.)
                .fill(tone.alpha(0.13))
                .radius(6.),
        )
        .child(
            label(reason, 13., 600., p.fg)
                .help(reason.to_owned())
                .grow(1.)
                .min_w(0.),
        );
    if count > 1 {
        heading = heading.child(
            label(format!("{count} occurrences"), 11.5, 500., p.sub)
                .help("Reported occurrences can include repeats before this window"),
        )
    }
    let last = val(v, "lastTimestamp");
    heading = heading.child(
        label(
            fixture::relative_age(s, inventory::timestamp(last)),
            12.,
            400.,
            p.sub,
        )
        .help(last.to_owned()),
    );
    let name = resource(v);
    let mut target = col()
        .w_full()
        .gap(5.)
        .child(heading)
        .child(label(&name, 12., 500., p.blue).help(name.clone()))
        .child(
            text(val(v, "message").to_owned())
                .wrap()
                .w_full()
                .font(TextStyle::new(13., 400.))
                .color(p.fg),
        );
    if let Some(link) = link(v, &s.panel.cluster) {
        let cluster = s.panel.cluster.clone();
        target = area(format!("incident-open-{n}"), &name, p)
            .w_full()
            .child(target)
            .on_press(move |s: &mut Workspace| s.change_link(&cluster, &link))
    }
    let mut card = col()
        .key(format!("incident-card-{n}"))
        .w_full()
        .padding(11.)
        .gap(7.)
        .fill(p.card)
        .radius(9.)
        .border(1., p.line)
        .child(target);
    let earlier = related(v, markers);
    if !earlier.is_empty() {
        card = card.child(related_changes(s, n, &earlier, p))
    }
    card
}

fn selector(f: &Panel, field: &'static str, empty: &'static str, value: &str, p: P) -> El {
    let active = f.changes.timeline.menu == Some(field);
    pick(
        &format!("incident-{field}"),
        if value.is_empty() { empty } else { value },
        active,
        p,
    )
    .min_w(0.)
    .on_press(move |s: &mut Workspace| {
        s.panel.changes.timeline.menu = if active { None } else { Some(field) }
    })
}

fn options(f: &Panel, field: &'static str, p: P) -> El {
    let t = &f.changes.timeline;
    let (active, empty) = if field == "kind" {
        (&t.kind, "All kinds")
    } else {
        (&t.namespace, "All namespaces")
    };
    let options = list(&f.data, "entries")
        .iter()
        .map(|v| val(v, field))
        .chain([active.as_str(), ""])
        .collect::<BTreeSet<_>>();
    let height = (options.len() as f32 * 32.).min(140.);
    let mut menu = col().w_full().gap(3.);
    for (i, option) in options.iter().enumerate() {
        let value = option.to_string();
        menu = menu.child(
            pick(
                &format!("incident-option-{i}"),
                if value.is_empty() { empty } else { &value },
                active == &value,
                p,
            )
            .w_full()
            .on_press(move |s: &mut Workspace| {
                s.timeline_filter(|t| {
                    if field == "kind" {
                        t.kind = value.clone()
                    } else {
                        t.namespace = value.clone()
                    }
                })
            }),
        )
    }
    col()
        .key("incident-options")
        .w_full()
        .h(height)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(menu)
}

fn toolbar(f: &Panel, mut body: El, p: P) -> El {
    let t = &f.changes.timeline;
    let mut tabs = bar();
    for (i, name) in SEVERITIES.into_iter().enumerate() {
        tabs = tabs.child(
            pick(&format!("incident-{name}"), name, t.severities[i], p).on_press(
                move |s: &mut Workspace| s.timeline_filter(|t| t.severities[i] = !t.severities[i]),
            ),
        )
    }
    tabs = tabs.child(space());
    for (i, (name, _)) in RANGES.into_iter().enumerate() {
        tabs = tabs.child(
            pick(&format!("incident-range-{i}"), name, t.range == i, p)
                .on_press(move |s: &mut Workspace| s.timeline_filter(|t| t.range = i)),
        )
    }
    body = body.child(tabs).child(
        bar()
            .child(selector(f, "namespace", "All namespaces", &t.namespace, p))
            .child(selector(f, "kind", "All kinds", &t.kind, p))
            .child(
                search(
                    field(&f.filter, "panel-filter", "Filter events…", p, 29.)
                        .on_edit(|s: &mut Workspace| &mut s.panel.filter),
                    p,
                    29.,
                )
                .min_w(0.)
                .grow(1.),
            )
            .child(
                button("incident-apply", "Search", p).on_press(|s: &mut Workspace| {
                    let q = s.panel.filter.text.trim().to_owned();
                    s.timeline_filter(|t| t.search = q)
                }),
            )
            .child(
                pick("incident-routine", "Include routine", t.routine, p)
                    .on_press(|s: &mut Workspace| s.timeline_filter(|t| t.routine = !t.routine)),
            ),
    );
    if let Some(field) = t.menu {
        body = body.child(options(f, field, p))
    }
    let next = val(&f.data, "next").to_owned();
    let mut page = bar().child(
        button(
            "incident-freeze",
            if t.frozen.is_some() {
                "Resume rolling window"
            } else {
                "Freeze window"
            },
            p,
        )
        .on_press(|s: &mut Workspace| {
            let now = fixture::clock(s);
            s.timeline_filter(|t| t.frozen = t.frozen.is_none().then_some(now))
        }),
    );
    if let Some(end) = t.frozen
        && let Ok(time) = time::OffsetDateTime::from_unix_timestamp(end)
    {
        page = page.child(
            label(
                format!(
                    "Through {} {:02}:{:02} UTC",
                    time.date(),
                    time.hour(),
                    time.minute()
                ),
                11.5,
                500.,
                p.sub,
            )
            .min_w(0.),
        )
    }
    let count = list(&f.data, "entries").len();
    let groups = num(&f.data, "groups");
    let totals = format!(
        "{} matching records · {count} of {groups} groups",
        num(&f.data, "matched")
    );
    page = page.child(
        label(&totals, 12., 500., p.sub)
            .min_w(0.)
            .grow(1.)
            .help(totals.clone()),
    );
    if !t.cursors.is_empty() {
        page = page.child(button("incident-newer", "Newer records", p).on_press(
            |s: &mut Workspace| {
                if s.panel.pending.is_none() {
                    s.panel.changes.timeline.cursors.pop();
                    s.panel_load()
                }
            },
        ))
    }
    if !next.is_empty() {
        page = page.child(button("incident-older", "Older records", p).on_press(
            move |s: &mut Workspace| {
                if s.panel.pending.is_none() {
                    s.panel.changes.timeline.older(&next);
                    s.panel_load()
                }
            },
        ))
    }
    body = body.child(page);
    if groups > count as u64 && !t.all {
        body = body.child(
            button("incident-groups", "Show all groups in this page", p).on_press(
                |s: &mut Workspace| {
                    if s.panel.pending.is_none() {
                        s.panel.changes.timeline.all = true;
                        s.panel_load()
                    }
                },
            ),
        )
    }
    if f.data["truncated"] == true {
        body = body.child(label(
            format!("Partial · 5,000 records since {}", val(&f.data, "oldest")),
            12.,
            500.,
            p.orange,
        ))
    }
    if t.enriching {
        body = body.child(label("Checking preceding changes…", 12., 500., p.sub))
    }
    if let Some(msg) = f.data["warning"].as_str().filter(|v| !v.is_empty()) {
        body = body.child(
            label(msg, 12., 500., p.orange)
                .key("incident-report-warning")
                .help(msg.to_owned()),
        )
    }
    if !t.search.is_empty() {
        body = body.child(
            button("incident-clear", &format!("Clear search   {}", t.search), p).on_press(
                |s: &mut Workspace| {
                    s.panel.filter = TextEdit::default();
                    s.timeline_filter(|t| t.search.clear())
                },
            ),
        )
    }
    body
}

pub(super) fn render(s: &Workspace, p: P, body: El) -> El {
    let f = &s.panel;
    let mut body = body.child(label(
        "Opening this timeline starts local event history for the selected cluster.",
        12.,
        500.,
        p.sub,
    ));
    body = toolbar(f, body, p);
    if f.data["summary"].is_object() {
        body = body.child(incident_summary(&f.data["summary"], p))
    }
    if !f.error.is_empty() {
        return body
            .child(button("incident-retry", "Try again", p).on_press(Workspace::panel_refresh));
    }
    let markers = list(&f.data, "changes")
        .iter()
        .filter_map(|v| Some((v["id"].as_str()?, v)))
        .collect::<BTreeMap<_, _>>();
    let mut rows = col().w_full().gap(9.);
    let entries = list(&f.data, "entries");
    for (n, v) in entries.iter().enumerate() {
        if n >= CHUNK + f.changes.extra {
            rows = rows.child(more(p));
            break;
        }
        rows = rows.child(card(s, n, v, &markers, p));
    }
    if entries.is_empty() {
        rows = rows.child(
            label("No incidents match the current filters.", 13., 500., p.sub)
                .key("incidents-empty"),
        )
    }
    body.child(scroll_list(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use serde_json::json;
    #[test]
    fn incident_summary_and_related_links_preserve_marker_order() {
        let mut rt = setup("pods");
        rt.update(|s,_|{
            s.open_panel(Incidents);
            s.panel.data=json!({
                "summary":{"critical":3,"warning":2,"info":9,"routine":4,"total":14},
                "entries":[{"reason":"Unhealthy","severity":"critical","count":3,"message":"Probe failed","kind":"Pod","namespace":"shop","name":"api","relatedChanges":["helm","missing","deployment","a","b","c"]}],
                "changes":[{"id":"deployment","kind":"Deployment","group":"apps","version":"v1","namespace":"shop","name":"api","source":"replicaset"},
                    {"id":"helm","kind":"HelmRelease","title":"Upgrade"},
                    {"id":"a"},{"id":"b"},{"id":"c","kind":"Service","namespace":"shop","name":"api"}]
            });
        });
        settle(&mut rt);
        for stat in ["critical", "warning", "info", "routine", "total"] {
            assert!(rt.find(&format!("incident-stat-{stat}")).is_some())
        }
        assert!(rt.find("incident-more-0").is_some());
        assert!(rt.find("incident-related-0-0").is_none());
        assert!(rt.find("incident-related-0-4").is_none());
        click(&mut rt, "incident-related-0-1");
        let target = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(target.name, "api");
        assert_eq!(target.kind, "Deployment");
        assert_eq!(target.api, "apps/v1");
        assert_eq!(target.namespace, "shop");
    }
    #[test]
    fn timeline_controls_preserve_window_when_paging() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.open_panel(Incidents);
            s.panel.data = json!({"entries":[{"namespace":"shop","kind":"Pod"}],"next":"123:4"});
        });
        settle(&mut rt);
        click(&mut rt, "incident-older");
        assert!(rt.state.panel.changes.timeline.frozen.is_some());
        assert_eq!(rt.state.panel.changes.timeline.cursors, ["123:4"]);
        click(&mut rt, "incident-newer");
        assert!(rt.state.panel.changes.timeline.cursors.is_empty());
        click(&mut rt, "incident-freeze");
        assert!(rt.state.panel.changes.timeline.frozen.is_none());
        click(&mut rt, "incident-info");
        click(&mut rt, "incident-range-4");
        click(&mut rt, "incident-routine");
        let t = &rt.state.panel.changes.timeline;
        assert!(t.routine && t.severities[2]);
        assert_eq!(t.range, 4);
    }
}
