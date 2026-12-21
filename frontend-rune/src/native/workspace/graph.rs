use super::*;
use std::collections::{BTreeMap, HashMap};

fn layer(k: &str) -> usize {
    match k {
        "Ingress" | "Gateway" | "HTTPRoute" | "CronJob" => 0,
        "Service" | "Deployment" | "StatefulSet" | "DaemonSet" | "Job" => 1,
        "ReplicaSet" => 2,
        "Pod" => 3,
        _ => 4,
    }
}
fn total(x: &Value) -> u64 {
    x.as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter_map(Value::as_u64)
        .sum()
}
fn namespace(s: &mut Workspace, name: &str) {
    s.panel.target = Value::Null;
    s.panel.namespace = name.to_owned();
    s.panel.focus.clear();
    s.panel.filter = TextEdit::default();
    s.panel.data = Value::Null;
    s.panel_load()
}
pub(super) fn jump(s: &mut Workspace, k: Kind, ns: &str, name: &str, uid: &str) {
    s.panel_close();
    s.record();
    let id = s.open_list(k);
    if !s.list(id).current().ns.is_empty() && s.list(id).current().ns != ns {
        s.list_mut(id).tab().ns = ns.into();
        s.refresh_list(id);
    }
    s.grid.inspector = id;
    s.collapsed = false;
    let key = format!("{ns}/{name}");
    if s.list(id)
        .inventory
        .rows
        .get(&key)
        .is_some_and(|v| v.uid == uid)
    {
        s.select_from(id, &key)
    } else if !s.list(id).inventory.live {
        s.list_mut(id).restore_after_load(key, uid.into())
    } else {
        s.notice = Some("The original resource is no longer available.".into())
    }
}
pub(super) fn graph(f: &Panel, p: P, w: f32, h: f32) -> El {
    let q = f.filter.text.trim().to_lowercase();
    let mut body = fill().gap(8.).child(searchbar(f, p));
    let warnings = list(&f.data, "warnings");
    if !warnings.is_empty() || f.data["truncated"] == true {
        let full = warnings
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        body = body.child(
            label(format!("Partial graph    {full}"), 12., 500., p.orange).help(full.clone()),
        )
    }
    if f.namespace.is_empty() && f.target.is_null() {
        let mut inner = col().w_full().gap(6.);
        for entry in list(&f.data, "namespaces").iter().filter(|v| fits(v, &q)) {
            let name = val(entry, "namespace").to_owned();
            inner = inner.child(
                area(&format!("namespace-{name}"), &name, p)
                    .w_full()
                    .h(51.)
                    .fill(p.ctrl)
                    .px(14.)
                    .gap(10.)
                    .child(dot(8., health(entry, p)))
                    .child(label(&name, 14., 600., p.fg).grow(1.))
                    .child(label(
                        format!(
                            "{} workloads     {} pods",
                            total(&entry["workloads"]),
                            total(&entry["pods"])
                        ),
                        12.,
                        500.,
                        p.sub,
                    ))
                    .child(pic(&i::RIGHT, 14., p.sub))
                    .on_press(move |s: &mut Workspace| namespace(s, &name)),
            );
        }
        return body.child(label("Namespaces", 13., 600., p.fg)).child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(inner),
        );
    }
    let edges = list(&f.data, "edges");
    let mut nodes: Vec<_> = list(&f.data, "nodes")
        .iter()
        .filter(|v| fits(v, &q))
        .collect();
    nodes.sort_by_key(|v| (layer(val(v, "kind")), val(v, "kind"), val(v, "name")));
    let n = nodes.len();
    let mut bar = bar().child(
        button("all-namespaces", "All namespaces", p)
            .on_press(|s: &mut Workspace| namespace(s, "")),
    );
    if !f.target.is_null() {
        let name = f.namespace.clone();
        bar = bar.child(
            button(
                "expand-neighbors",
                if f.expand_neighbors {
                    "Collapse"
                } else {
                    "Expand all"
                },
                p,
            )
            .on_press(|s: &mut Workspace| {
                if s.panel.pending.is_none() {
                    s.panel.expand_neighbors = !s.panel.expand_neighbors;
                    s.panel.focus =
                        format!("{}/{}/{}", s.panel.kind(), s.panel.ns(), s.panel.name());
                    s.panel_load()
                }
            }),
        );
        bar = bar.child(
            button("full-graph", &name, p).on_press(move |s: &mut Workspace| namespace(s, &name)),
        )
    }
    bar = bar
        .child(label(
            format!("{n} resources   ·   {} relationships", edges.len()),
            12.,
            500.,
            p.sub,
        ))
        .child(space())
        .child(
            button("zoom-out", "−", p)
                .on_press(|s: &mut Workspace| s.panel.zoom = (s.panel.zoom - 0.1).max(0.6)),
        )
        .child(
            button("zoom-fit", &format!("{:.0}%", f.zoom * 100.), p)
                .on_press(|s: &mut Workspace| s.panel.zoom = 1.),
        )
        .child(
            button("zoom-in", "+", p)
                .on_press(|s: &mut Workspace| s.panel.zoom = (s.panel.zoom + 0.1).min(1.6)),
        );
    body = body.child(bar);
    if n == 0 {
        return body.child(label("No matching resources", 13., 400., p.sub));
    }
    let selected = list(&f.data, "nodes").iter().find(|v| v["id"] == f.focus);
    if n > 300 {
        body = body.child(label(
            "Showing the first 300 resources. Filter to narrow the graph.",
            12.,
            500.,
            p.orange,
        ));
        nodes.truncate(300)
    }
    let z = f.zoom;
    let (cw, ch) = (177. * z, 61. * z);
    let mut columns = BTreeMap::new();
    let mut places = HashMap::new();
    let mut max_height = 0.0f32;
    for node in &nodes {
        let layer = layer(val(node, "kind"));
        let x = columns.len() as f32 * (cw + 64. * z) + 16.;
        let (x, y) = columns.entry(layer).or_insert((x, 16.));
        places.insert(val(node, "id"), (*x, *y));
        *y += ch + 20. * z;
        max_height = max_height.max(*y);
    }
    let mut graph = el().size(
        ((columns.len() as f32) * (cw + 64. * z) + 20.).max(w - 305.),
        max_height.max(h - 245.),
    );
    for e in edges {
        let a = val(e, "source");
        let b = val(e, "target");
        let (Some(&(x, y)), Some(&(u, v))) = (places.get(a), places.get(b)) else {
            continue;
        };
        let (dx, dy) = (u - x, v - y);
        let len = dx.hypot(dy);
        let c = if a == f.focus || b == f.focus {
            p.blue
        } else {
            p.dim.alpha(0.55)
        };
        graph = graph.child(
            el().absolute((x + u + cw - len) / 2., (y + v + ch) / 2.)
                .size(len, 1.5)
                .fill(c)
                .rotate(dy.atan2(dx))
                .help(format!("{a} → {b} · {}", val(e, "relation"))),
        );
    }
    for (n, node) in nodes.iter().enumerate() {
        let id = val(node, "id").to_owned();
        let (x, y) = places[id.as_str()];
        let sel = id == f.focus;
        let name = val(node, "name");
        graph = graph.child(
            area(format!("node-{n}"), name, p)
                .absolute(x, y)
                .size(cw, ch)
                .radius(9.)
                .px(10. * z)
                .gap(7. * z)
                .fill(if sel { p.ctrl } else { p.card })
                .border(if sel { 2. } else { 1. }, if sel { p.blue } else { p.line })
                .child(dot(7. * z, health(node, p)))
                .child(
                    col()
                        .min_w(0.)
                        .grow(1.)
                        .gap(4.)
                        .child(label(val(node, "kind"), 11. * z, 500., p.sub))
                        .child(label(name, 12. * z, 600., p.fg).help(id.clone())),
                )
                .on_press(move |s: &mut Workspace| s.panel.focus = id.clone()),
        )
    }
    let mut view = row().w_full().grow(1.).min_h(0.).gap(12.).child(
        el().key("graph-viewport")
            .w(0.)
            .grow(1.)
            .min_w(0.)
            .h_full()
            .fill(p.bg)
            .radius(9.)
            .scroll_xy()
            .child(graph),
    );
    if let Some(node) = selected {
        let mut card = col().w(219.).h_full().gap(8.).scroll(ScrollSpec {
            stick_bottom: false,
        });
        let (name, ns, uid) = (
            val(node, "name").to_owned(),
            val(node, "namespace").to_owned(),
            val(node, "uid").to_owned(),
        );
        card = card
            .child(label(val(node, "kind"), 12., 500., p.sub))
            .child(label(&name, 14., 600., p.fg).help(name.clone()))
            .child(label(val(node, "status"), 12., 500., health(node, p)));
        if let Some(kind) = KINDS
            .into_iter()
            .find(|k| k.3 == val(node, "kind") && k.2 == val(node, "group"))
            && !uid.is_empty()
        {
            card = card.child(
                button("open-node", "Open resource", p)
                    .on_press(move |s: &mut Workspace| jump(s, kind, &ns, &name, &uid)),
            )
        }
        card = card.child(hline(p));
        for (n, edge) in edges.iter().enumerate() {
            let (direction, other) = if edge["source"] == f.focus {
                ("→", val(edge, "target"))
            } else if edge["target"] == f.focus {
                ("←", val(edge, "source"))
            } else {
                continue;
            };
            let other = other.to_owned();
            let text = format!(
                "{direction} {}   {}",
                val(edge, "relation"),
                other.split('/').next_back().unwrap_or("")
            );
            card = card.child(
                area(format!("relation-{n}"), &text, p)
                    .h(27.)
                    .w_full()
                    .child(label(&text, 12., 500., p.blue).help(other.clone()))
                    .on_press(move |s: &mut Workspace| s.panel.focus = other.clone()),
            )
        }
        view = view.child(card)
    }
    body.child(view)
}
