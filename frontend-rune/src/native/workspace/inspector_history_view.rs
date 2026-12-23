//! In-place resource timeline. The cluster feed keeps its own selection.
use super::*;
use crate::{
    actions::changes_state::{CHUNK as PAGE, Clock, link, snapshot, source},
    inspection::history::{Filter, History},
};
use rune_kit::{Kit, diff::DiffView};

fn note(value: impl Into<String>, ink: Color) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .color(ink)
        .font(TextStyle::new(12., 400.).lh(17.))
}
fn choice(id: &str, title: &str, selected: bool, p: P) -> El {
    choice_with_size(id, title, selected, p, 11.5)
}
fn choice_with_size(id: &str, title: &str, selected: bool, p: P, size: f32) -> El {
    let mut button = area(id, title, p).px(7.).center().h(24.).radius(5.);
    if selected {
        button = button.fill(p.card).box_shadow(tab_shadow(true, p))
    }
    button.child(label(
        title,
        size,
        500.,
        if selected { p.fg } else { p.sub },
    ))
}
fn diff(s: &Workspace, h: &History, p: P) -> El {
    let clock = Clock::new(s);
    let rev = &h.revision;
    let entries = h.entries();
    let Some(target) = rev.target.and_then(|n| entries.get(n)) else {
        return el();
    };
    let base = rev.base.and_then(|n| entries.get(n));
    let caption = base
        .map(|e| clock.caption(e))
        .unwrap_or_else(|| "Nothing (show revision)".into());
    let with = if val(target, "revision").is_empty() {
        "with this entry".into()
    } else {
        format!("with rev {}", val(target, "revision"))
    };
    let mut card = col()
        .w_full()
        .key("history-diff")
        .radius(9.)
        .border(1., p.line)
        .fill(p.card)
        .padding(8.)
        .gap(6.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.)
                .child(label("Compare", 11.5, 400., p.sub))
                .child(
                    area("history-baseline", &caption, p)
                        .h(25.)
                        .grow(1.)
                        .min_w(0.)
                        .px(6.)
                        .gap(3.)
                        .radius(5.)
                        .fill(p.ctrl)
                        .child(
                            label(&caption, 11.5, 500., p.fg)
                                .grow(1.)
                                .min_w(0.)
                                .help(caption.clone()),
                        )
                        .child(pic(&i::DOWN, 11., p.sub))
                        .on_press(|s: &mut Workspace| {
                            let r = &mut s.grid.inspection.reads.history.revision;
                            r.choosing = !r.choosing;
                        }),
                )
                .child(label(with, 11.5, 400., p.sub)),
        );
    if rev.choosing {
        let mut menu = col().w_full().gap(3.).child(
            choice("history-none", "Nothing (show revision)", base.is_none(), p)
                .w_full()
                .on_press(|s: &mut Workspace| s.history_baseline(None)),
        );
        let mut count = 1;
        for (n, item) in entries
            .iter()
            .enumerate()
            .filter(|(i, e)| rev.target != Some(*i) && snapshot(e))
        {
            count += 1;
            menu = menu.child(
                choice(
                    &format!("history-choose-{n}"),
                    &clock.caption(item),
                    rev.base == Some(n),
                    p,
                )
                .w_full()
                .on_press(move |s: &mut Workspace| s.history_baseline(Some(n))),
            );
        }
        card = card.child(
            col()
                .w_full()
                .h((count as f32 * 27.).min(192.))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(menu),
        );
    }
    let mut layouts = row().gap(2.).padding(2.).radius(6.).fill(p.ctrl);
    for (unified, key, title) in [
        (false, "history-split", "Side by side"),
        (true, "history-unified", "Unified"),
    ] {
        layouts = layouts.child(choice(key, title, unified == rev.unified, p).on_press(
            move |s: &mut Workspace| s.grid.inspection.reads.history.revision.mode(unified),
        ));
    }
    card = card.child(layouts);
    if base.is_some_and(|b| b["source"] == target["source"]) {
        let fields = list(target, "diff");
        for (n, field) in fields.iter().take(12).enumerate() {
            let value = |k: &str, ink| {
                let v = field[k].as_str().unwrap_or("—");
                label(v, 11.5, 400., ink).grow(1.).w(0.).help(v.to_owned())
            };
            let path = val(field, "path");
            card = card.child(
                row()
                    .w_full()
                    .key(format!("history-field-{n}"))
                    .center_y()
                    .gap(4.)
                    .child(
                        mono(path, 11.5, 500., p.fg)
                            .grow(1.3)
                            .w(0.)
                            .help(path.to_owned()),
                    )
                    .child(value("old", p.red))
                    .child(label("→", 11.5, 500., p.dim))
                    .child(value("new", p.green)),
            );
        }
        if fields.len() > 12 {
            card = card.child(note(
                format!("{} more fields in the diff below", fields.len() - 12),
                p.sub,
            ))
        }
    }
    if !rev.error.is_empty() {
        return card.child(note(&rev.error, p.red)).child(
            choice("history-revision-retry", "Try again", false, p)
                .on_press(Workspace::load_history_revision),
        );
    }
    if !rev.ready {
        return card.child(note("Loading revision…", p.sub));
    }
    let view = DiffView::new(
        |s: &Workspace| &s.grid.inspection.reads.history.revision.diff,
        |s: &mut Workspace| &mut s.grid.inspection.reads.history.revision.diff,
    )
    .key("history-yaml")
    .scroll_bar(true)
    .header_height(0.)
    .sticky_headers(false)
    .build(s, &Kit::neutral(p.dark));
    card.child(col().w_full().h(360.).fill(p.bg).child(view))
}

fn tone(category: &str, p: P) -> Color {
    match category {
        "created" => p.green,
        "env" | "config" | "secret" => p.orange,
        "image" | "rollout" => p.blue,
        "sync" | "replicas" => rgb(0x9c70cc),
        "deleted" => p.red,
        _ => p.sub,
    }
}
fn category(value: &str) -> String {
    match value {
        "replicas" => "Scaled".into(),
        other => {
            let mut chars = other.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        }
    }
}
pub(in crate::view) fn timeline_entry(
    s: &Workspace,
    clock: Clock,
    h: Option<&History>,
    n: usize,
    e: &Value,
    p: P,
) -> El {
    let panel = h.is_none();
    let feed = panel && s.panel.target.is_null();
    let rev = h.map_or(&s.panel.changes.revision, |h| &h.revision);
    let cluster = &s.desk.current().cluster;
    let subject = &e["subject"];
    let key = if panel { "changes" } else { "history" };
    let cats = list(e, "categories");
    let primary = [
        "deleted",
        "created",
        "image",
        "env",
        "config",
        "secret",
        "resources",
        "replicas",
        "restart",
        "sync",
        "rollout",
        "edit",
        "event",
    ]
    .into_iter()
    .find(|c| cats.iter().any(|v| v == *c))
    .unwrap_or("other");
    let ink = if e["warning"] == true {
        p.red
    } else {
        match primary {
            "event" | "edit" | "other" => rgb(if p.dark { 0x525255 } else { 0xaaaab0 }),
            "created" | "env" | "config" | "secret" | "sync" | "replicas" => tone(primary, p),
            _ => p.blue,
        }
    };
    let title = val(e, "title");
    let stamp = val(e, "time");
    let when = clock.when(stamp);
    let mut heading = row().w_full().center_y().gap(6.).child(
        label(title, 13., 500., p.fg)
            .min_w(0.)
            .grow(1.)
            .help(title.to_owned()),
    );
    if e["current"] == true {
        heading = heading.child(token("current", p.green))
    }
    if rev.base == Some(n) {
        heading = heading.child(token("baseline", p.sub))
    }
    heading = heading.child(label(when, 11.5, 400., p.dim).help(clock.date_time(stamp)));
    let can_ask = h.map_or_else(
        || subject["cluster"] == *cluster && subject["kind"] != "Secret",
        |h| h.data["subject"]["kind"] != "Secret",
    );
    if can_ask && cats.iter().any(|v| v != "event") {
        heading = heading.child(
            area(
                format!("{key}-ask-{n}"),
                "What did this change, and did it cause an incident?",
                p,
            )
            .size(24., 24.)
            .center()
            .child(pic(
                &i::AI,
                14.,
                rgb(if p.dark { 0xbf5af2 } else { 0x9b3ebb }),
            ))
            .on_press(move |s: &mut Workspace| {
                if panel {
                    s.feed_draft(n)
                } else {
                    s.history_draft(n)
                }
            }),
        );
    }
    let mut content = col().grow(1.).w(0.).gap(3.).child(heading);
    if feed {
        let ns = val(subject, "namespace");
        let name = val(subject, "name");
        let name = if ns.is_empty() {
            name.to_string()
        } else {
            format!("{ns}/{name}")
        };
        let resource = if let Some(target) = link(subject, cluster) {
            let from = cluster.clone();
            area(format!("changes-resource-{n}"), &name, p)
                .min_w(0.)
                .child(label(&name, 12.5, 500., p.blue).help(name.clone()))
                .on_press(move |s: &mut Workspace| s.change_link(&from, &target))
        } else {
            mono(&name, 11.5, 400., p.fg).help(name.clone())
        };
        content = content.child(
            row()
                .w_full()
                .center_y()
                .gap(6.)
                .child(label(val(subject, "kind"), 12.5, 400., p.sub))
                .child(resource),
        );
    }
    if !val(e, "summary").is_empty() {
        content = content.child(note(val(e, "summary"), p.sub))
    }
    let fields = list(e, "fields");
    if !fields.is_empty() {
        let mut chips = row().w_full().flex_wrap().gap(4.);
        for field in fields.iter().filter_map(Value::as_str).take(8) {
            chips = chips.child(
                mono(field, 11., 400., p.sub)
                    .h(18.5)
                    .px(5.)
                    .fill(p.bg)
                    .radius(5.)
                    .help(field.to_owned()),
            );
        }
        if fields.len() > 8 {
            chips = chips.child(label(format!("+{}", fields.len() - 8), 11., 400., p.dim));
        }
        content = content.child(chips);
    }
    let mut badges = row().w_full().flex_wrap().center_y().gap(6.).pt(1.);
    for cat in cats
        .iter()
        .filter_map(Value::as_str)
        .filter(|c| cats.len() == 1 || *c != "rollout")
    {
        badges = badges.child(token(&category(cat), tone(cat, p)));
    }
    for (field, prefix) in [("source", "from"), ("revision", "rev"), ("actor", "by")] {
        let item = val(e, field);
        if !item.is_empty() {
            let value = if field == "source" {
                source(item)
            } else {
                item
            };
            let text = format!("{prefix} {value}");
            badges = badges.child(label(&text, 11.5, 400., p.dim).help(text.clone()));
        }
    }
    if let Some(origin) =
        link(&e["origin"], cluster).filter(|origin| subject["name"] != origin.name)
    {
        let from = cluster.clone();
        let name = format!("{} {}", origin.kind, origin.name);
        badges = badges.child(
            area(format!("{key}-origin-{n}"), &name, p)
                .min_w(0.)
                .child(label(&name, 11.5, 500., p.blue).help(name.clone()))
                .on_press(move |s: &mut Workspace| {
                    if panel {
                        s.change_link(&from, &origin)
                    } else if s.desk.current().cluster == from {
                        s.follow_link(origin.clone(), true)
                    }
                }),
        );
    }
    content = content.child(badges);
    let mut body = if feed {
        // Keep the native drill-down for workloads. The subject link above
        // opens a pinned inspector and never selects a revision in the feed.
        if link(subject, cluster).is_some() {
            let id = format!("entries-{n}");
            area(format!("report-row-{n}"), title, p).on_press(move |s: &mut Workspace| {
                s.panel.second = if s.panel.second.text == id {
                    TextEdit::default()
                } else {
                    TextEdit::new(&id)
                };
            })
        } else {
            row()
        }
    } else if snapshot(e) {
        if panel {
            area(format!("report-row-{n}"), title, p)
                .on_press(move |s: &mut Workspace| s.revision_select(n))
        } else {
            area(format!("history-entry-{n}"), title, p)
                .on_press(move |s: &mut Workspace| s.select_history_revision(n))
        }
    } else if panel {
        row().key(format!("report-row-{n}"))
    } else {
        row()
    };
    if rev.target == Some(n) {
        body = body.fill(p.blue.alpha(0.13))
    } else if rev.base == Some(n) {
        body = body.fill(p.ctrl)
    }
    body.w_full()
        .gap(10.)
        .pl(12.)
        .pr(14.)
        .py(8.)
        .child(col().w(12.).pt(5.).pl(2.5).child(dot(7., ink)))
        .child(content)
}
pub(in crate::view) fn day_card(day: &str, p: P) -> El {
    group_for(p).border(0.5, p.line).child(
        label(day, 11.5, 600., p.sub)
            .px(14.)
            .pt(8.)
            .pb(4.)
            .font(TextStyle::new(11.5, 600.).lh(16.)),
    )
}

pub(super) fn timeline(s: &Workspace, p: P) -> El {
    let h = &s.grid.inspection.reads.history;
    let mut out = col().key("inspector-history").w_full().gap(10.).pb(14.);
    if !h.error.is_empty() {
        return out.child(note(&h.error, p.red)).child(
            choice("history-retry", "Try again", false, p)
                .on_press(Workspace::refresh_inspector_history),
        );
    }
    if h.data.is_null() {
        return out.child(note("Reading history from the cluster…", p.sub).py(28.));
    }
    let mut filters = row().gap(2.).padding(2.).radius(7.).fill(p.ctrl);
    for (mode, key, title) in [
        (Filter::All, "all", "All"),
        (Filter::Revisions, "revisions", "Revisions"),
        (Filter::Edits, "edits", "Edits"),
        (Filter::Events, "events", "Events"),
    ] {
        filters = filters.child(
            choice_with_size(
                &format!("history-filter-{key}"),
                title,
                h.filter == mode,
                p,
                10.5,
            )
            .px(8.)
            .h(18.)
            .on_press(move |s: &mut Workspace| {
                let h = &mut s.grid.inspection.reads.history;
                h.filter = mode;
                h.extra = 0;
            }),
        );
    }
    let names = list(&h.data, "sources")
        .iter()
        .filter_map(Value::as_str)
        .map(source)
        .collect::<Vec<_>>()
        .join(" · ");
    let refresh = if h.pending.is_some() {
        label("Refreshing…", 11.5, 400., p.dim).h(24.)
    } else {
        choice("history-refresh", "Refresh", false, p)
            .on_press(Workspace::refresh_inspector_history)
    };
    out = out.child(
        col()
            .w_full()
            .gap(8.)
            .child(row().w_full().child(filters))
            .child(
                row()
                    .w_full()
                    .gap(8.)
                    .center_y()
                    .child(
                        label(&names, 11.5, 400., p.dim)
                            .min_w(0.)
                            .grow(1.)
                            .help(names.clone()),
                    )
                    .child(refresh),
            ),
    );
    let warnings = list(&h.data, "warnings")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("; ");
    if !warnings.is_empty() {
        out = out.child(
            note(format!("Partial history: {warnings}"), p.orange)
                .px(10.)
                .py(6.)
                .radius(7.)
                .fill(p.orange.alpha(0.11)),
        )
    }
    if h.revision.target.is_some() {
        out = out.child(diff(s, h, p))
    }
    let clock = Clock::new(s);
    let mut current = String::new();
    let mut card = col();
    let mut count = 0;
    for (n, e) in h
        .entries()
        .iter()
        .enumerate()
        .filter(|(_, e)| h.filter.matches(e))
    {
        count += 1;
        if count > PAGE + h.extra {
            break;
        }
        let bucket = clock.day(e);
        if bucket != current {
            if !current.is_empty() {
                out = out.child(card)
            }
            current = bucket;
            card = day_card(&current, p);
        } else {
            card = card.child(line(p))
        }
        card = card.child(timeline_entry(s, clock, Some(h), n, e, p));
    }
    if count == 0 {
        let message = if h.filter == Filter::All {
            "The cluster keeps no history for this resource."
        } else {
            "Nothing of this kind in the history."
        };
        out = out.child(
            row()
                .w_full()
                .px(16.)
                .py(28.)
                .center()
                .child(label(message, 13., 400., p.sub).help(message)),
        )
    } else {
        out = out.child(card)
    }
    if count > PAGE + h.extra {
        out = out.child(
            el().key(format!("history-tail-{}", h.extra))
                .h(1.)
                .w_full()
                .on_visible(|s: &mut Workspace, visible, _| {
                    if visible && s.inspector_history_active() {
                        s.grid.inspection.reads.history.extra += PAGE;
                    }
                }),
        );
    }
    if h.revision.target.is_none() && h.entries().iter().any(snapshot) {
        out = out.child(note(
            "Select a revision to diff it against the one before, or pick any two.",
            p.dim,
        ));
    }
    out
}

#[cfg(test)]
#[path = "inspector_history_tests.rs"]
mod tests;
