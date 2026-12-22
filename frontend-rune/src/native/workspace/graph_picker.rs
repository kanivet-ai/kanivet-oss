//! The topology field navigates without mutating graph visibility.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, PartialEq)]
enum Target {
    Local {
        id: String,
        uid: String,
        members: Vec<(String, String)>,
    },
    Namespace(String),
    Resource(Value),
}
struct Row {
    group: &'static str,
    label: String,
    hint: String,
    kind: String,
    target: Target,
    pan: (f32, f32),
}

fn rows(f: &Panel, w: f32, h: f32) -> Vec<Row> {
    choices(f, w, h, None)
}

fn choices(f: &Panel, w: f32, h: f32, drawn: Option<&layout::Layout>) -> Vec<Row> {
    let mut rows = Vec::new();
    let q = f.filter.text.trim().to_ascii_lowercase();
    let mut local = BTreeSet::new();
    if !q.is_empty() && (!f.namespace.is_empty() || !f.target.is_null()) {
        let height = (h
            - 24.
            - if !list(&f.data, "warnings").is_empty()
                || !f.error.is_empty()
                || f.data["truncated"] == true
            {
                24.
            } else {
                0.
            })
        .max(1.);
        // Rendering can reuse the graph layout. An input event recomputes from
        // current state so a refresh cannot redirect an earlier pointer click.
        let current;
        let model = if let Some(model) = drawn {
            model
        } else {
            current = layout::layout(f, &visible_nodes(f), w, height);
            &current
        };
        let (z, x0, y0) = projection(f, model, w, height);
        for host in &model.hosts {
            let node = host.node.as_ref();
            let id = val(node, "id");
            let name = val(node, "name");
            let kind = val(node, "kind");
            let grouped = !host.pods.is_empty();
            let hit = if grouped {
                host.pods
                    .iter()
                    .any(|m| val(m, "name").to_ascii_lowercase().contains(&q))
            } else {
                name.to_ascii_lowercase().contains(&q) || kind.eq_ignore_ascii_case(&q)
            };
            if !hit
                || id.is_empty()
                || node["cluster"]
                    .as_str()
                    .is_some_and(|c| !c.is_empty() && c != f.cluster)
            {
                continue;
            }
            if !grouped && id != format!("{kind}/{}/{}", val(node, "namespace"), name) {
                continue;
            }
            local.insert(id.to_owned());
            if rows.len() == 6 {
                continue;
            }
            let pan = (
                w / 2. - (x0 + (host.pos.0 + 118.) * z),
                height / 2. - (y0 + (host.pos.1 + 30.) * z),
            );
            let members = host
                .pods
                .iter()
                .map(|m| (val(m, "id").to_owned(), val(m, "uid").to_owned()))
                .collect();
            rows.push(Row {
                group: "In this view",
                label: name.to_owned(),
                kind: kind.to_owned(),
                hint: kind.to_owned(),
                target: Target::Local {
                    id: id.to_owned(),
                    uid: val(node, "uid").to_owned(),
                    members,
                },
                pan,
            })
        }
    }
    let picker = &f.graph.picker;
    for ns in picker
        .namespaces
        .iter()
        .filter(|n| n.contains(&q))
        .take(if q.is_empty() { 8 } else { 5 })
    {
        rows.push(Row {
            group: "Namespaces",
            label: ns.clone(),
            hint: "Applications".into(),
            kind: "Namespace".into(),
            target: Target::Namespace(ns.clone()),
            pan: (0., 0.),
        });
    }
    if picker.term == f.filter.text.trim() && q.chars().count() >= 2 {
        for r in &picker.remote {
            let kind = val(r, "kind");
            let ns = val(r, "namespace");
            let name = val(r, "name");
            if r["cluster"] != f.cluster || local.contains(&format!("{kind}/{ns}/{name}")) {
                continue;
            }
            rows.push(Row {
                group: "Resources",
                label: name.into(),
                kind: kind.into(),
                hint: format!("{kind} · {ns}"),
                target: Target::Resource(r.clone()),
                pan: (0., 0.),
            })
        }
    }
    rows
}

fn dismiss(s: &mut Workspace, tx: &mut rune::Tx) {
    s.panel.graph.picker.reset();
    tx.blur();
}

fn pick(s: &mut Workspace, tx: &mut rune::Tx, index: usize, expected: &Target, w: f32, h: f32) {
    let f = &s.panel;
    if !s.graph_search_scope() || !f.graph.picker.open {
        return;
    }
    let choices = rows(f, w, h);
    let Some(choice) = choices.get(index).filter(|r| &r.target == expected) else {
        return;
    };
    if f.pending.is_some() && !matches!(choice.target, Target::Local { .. }) {
        return;
    }
    s.panel.filter = TextEdit::default();
    dismiss(s, tx);
    match &choice.target {
        Target::Local { id, .. } => {
            if s.panel.target.is_null() {
                s.panel.focus = id.clone()
            }
            s.panel.graph.selected = id.clone();
            s.panel.graph.pan = choice.pan;
        }
        Target::Namespace(ns) => s.navigate_graph(Location::namespace(ns)),
        Target::Resource(v) => s.navigate_graph(Location::from_node(v)),
    }
}

fn key(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx, w: f32, h: f32) -> bool {
    if !s.graph_search_scope() {
        return false;
    }
    if e.key == Key::Escape {
        if !s.panel.filter.text.is_empty() {
            s.panel.filter = TextEdit::default();
            s.graph_search_begin();
            tx.focus("topo-search", false);
        } else {
            dismiss(s, tx)
        }
        return true;
    }
    if !matches!(e.key, Key::Up | Key::Down | Key::Enter) {
        return false;
    }
    if !s.panel.graph.picker.open {
        s.graph_search_begin()
    }
    let choices = rows(&s.panel, w, h);
    if choices.is_empty() {
        return true;
    }
    let current = s.panel.graph.picker.active.min(choices.len() - 1);
    let next = match e.key {
        Key::Up => current.saturating_sub(1),
        Key::Down => (current + 1).min(choices.len() - 1),
        Key::Enter => {
            pick(s, tx, current, &choices[current].target, w, h);
            return true;
        }
        _ => return false,
    };
    s.panel.graph.picker.active = next;
    tx.scroll_into_view(format!("topo-pick-{next}"));
    true
}

pub(super) fn input(f: &Panel, p: P, w: f32, h: f32) -> El {
    field(
        &f.filter,
        "topo-search",
        "Go to resource or namespace",
        p,
        22.,
    )
    .role("combobox")
    .on_focus_change(|s: &mut Workspace, focused, tx: &mut rune::Tx| {
        if s.panel.page != Topology {
            return;
        }
        if focused {
            s.graph_search_begin()
        } else if !tx.focused().is_some_and(|k| {
            k.starts_with("topo-pick-") || matches!(k, "clear-graph-filter" | "reset-graph-filter")
        }) {
            s.panel.graph.picker.reset();
        }
    })
    .on_input_change(|s: &mut Workspace, _| {
        if !s.panel.graph.picker.open {
            s.graph_search_begin()
        }
        s.panel.graph.picker.active = 0;
    })
    .on_key_preview(
        move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| key(s, e, tx, w, h),
    )
    .on_edit(|s: &mut Workspace| &mut s.panel.filter)
}

pub(super) fn clear(s: &mut Workspace, tx: &mut rune::Tx) {
    s.panel.filter = TextEdit::default();
    dismiss(s, tx);
}

pub(super) fn popover(
    f: &Panel,
    p: P,
    w: f32,
    h: f32,
    drawn: Option<&layout::Layout>,
) -> Option<El> {
    let picker = &f.graph.picker;
    if !picker.open || f.graph.menu {
        return None;
    }
    let choices = choices(f, w, h, drawn);
    let mut entries = col().w_full().gap(1.).padding(5.);
    let mut last = "";
    let mut height = 10.;
    for (index, choice) in choices.into_iter().enumerate() {
        if last != choice.group {
            last = choice.group;
            height += 23.;
            entries = entries.child(label(last, 11., 600., p.sub).h(22.).px(8.).pt(4.));
        }
        height += 30.;
        let caption = format!("{} · {}", choice.label, choice.hint);
        let target = choice.target;
        let cluster = f.cluster.clone();
        let pane = f.graph.pane;
        let query = f.filter.text.clone();
        entries = entries.child(
            area(format!("topo-pick-{index}"), &caption, p)
                .role("option")
                .w_full()
                .h(29.)
                .px(8.)
                .gap(7.)
                .fill(if picker.active == index {
                    p.hover
                } else {
                    CLEAR
                })
                .help(caption)
                .child(pic(kind_icon(&choice.kind), 15., p.sub))
                .child(label(choice.label, 12.5, 500., p.fg).grow(1.).min_w(0.))
                .child(label(choice.hint, 11.5, 400., p.sub).max_w((w * 0.36).min(144.)))
                .on_hover_change(move |s: &mut Workspace, on, _| {
                    if on {
                        s.panel.graph.picker.active = index
                    }
                })
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if s.panel.cluster == cluster
                        && s.panel.graph.pane == pane
                        && s.panel.filter.text == query
                    {
                        pick(s, tx, index, &target, w, h)
                    }
                })
                .on_key_preview(
                    move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                        key(s, e, tx, w, h)
                    },
                ),
        );
    }
    if picker.searching() {
        height += 28.;
        entries = entries.child(
            label("Searching…", 12., 400., p.sub)
                .key("topo-searching")
                .h(27.)
                .px(8.),
        );
    } else if picker.failed {
        height += 28.;
        entries = entries.child(
            label("Search unavailable", 12., 400., p.orange)
                .key("topo-search-error")
                .h(27.)
                .px(8.),
        );
    }
    if last.is_empty() && !picker.searching() {
        if f.filter.text.is_empty() {
            return None;
        }
        height += 65.;
        entries = entries
            .child(
                label("No matching resources", 12.5, 500., p.sub)
                    .key("topo-empty")
                    .h(29.)
                    .px(8.),
            )
            .child(button("reset-graph-filter", "Clear search", p).on_press(clear));
    }
    let width = (w - 16.).clamp(128., 340.).min(w);
    let left = if w < 590. {
        match (f.target.is_null(), f.namespace.is_empty()) {
            (true, true) => 77.,
            (true, false) => 106.,
            _ => 88.,
        }
    } else {
        223.
    };
    let x = (w - width - 8.).min(left).max(0.);
    Some(
        col()
            .absolute(x, 0.)
            .key("topo-results")
            .role("listbox")
            .label("Go to")
            .size(width, (h - 8.).min(height + 2.).clamp(32., 380.))
            .radius(8.)
            .border(1., p.line)
            .fill(p.card)
            .box_shadow(tab_shadow(true, p))
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(entries),
    )
}

#[cfg(test)]
#[path = "graph_picker_tests.rs"]
mod tests;
