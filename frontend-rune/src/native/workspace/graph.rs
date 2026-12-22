use super::*;
use actions::topology::Location;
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
pub(super) fn jump(s: &mut Workspace, k: Kind, ns: &str, name: &str, uid: &str) {
    if s.panel.page == Topology {
        s.park_topology();
    } else {
        s.panel_close();
    }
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

pub(in crate::view) fn tab(s: &Workspace, p: P, pane: Id) -> El {
    let active = s.topology_on(pane);
    let close = move |s: &mut Workspace| {
        if s.topology_on(pane) {
            s.panel_close()
        } else {
            s.grid.topology = None
        }
    };
    area("topology-tab", "Topology", p)
        .h(26.)
        .w(104.)
        .pl(9.)
        .pr(5.)
        .fill(if active { p.card } else { CLEAR })
        .box_shadow(tab_shadow(active, p))
        .child(pic(&i::TOPO, 14., if active { p.blue } else { p.dim }))
        .child(el().w(7.))
        .child(label("Topology", 11.5, 400., if active { p.fg } else { p.sub }).grow(1.))
        .child(
            area(
                if active {
                    "panel-close"
                } else {
                    "close-topology"
                },
                "Close topology",
                p,
            )
            .size(16., 16.)
            .center()
            .child(pic(&i::X, 11., p.dim))
            .on_press(close),
        )
        .on_middle_press(close)
        .on_press(move |s: &mut Workspace| s.resume_topology(pane))
}
fn kind_icon(kind: &str) -> &'static Icon {
    crate::inventory::resources::ALL
        .into_iter()
        .find(|k| k.3 == kind)
        .map(center::kind_icon)
        .unwrap_or(match kind {
            "Node" => &i::ROW_NODES,
            "Secret" => &i::ROW_SECRETS,
            "Gateway" => &i::GATEWAY,
            "ServiceAccount" => &i::ROW_SERVICEACCOUNTS,
            "NetworkPolicy" => &i::NET_POLICY,
            "StorageClass" => &i::ROW_STORAGECLASSES,
            _ => &i::CUSTOM,
        })
}
fn nav(f: &Panel, p: P, w: f32) -> El {
    let mut line = row().w_full().h(33.).px(12.).gap(2.).center_y().fill(p.win);
    for (prev, title, key, icon, enabled) in [
        (
            true,
            "Back (⌘[)",
            "topo-back",
            &i::BACK,
            !f.graph.past.is_empty(),
        ),
        (
            false,
            "Forward (⌘])",
            "topo-forward",
            &i::NEXT,
            !f.graph.future.is_empty(),
        ),
    ] {
        line = line.child(
            area(key, title, p)
                .size(22., 22.)
                .center()
                .child(pic(icon, 13., if enabled { p.sub } else { p.dim }))
                .help(title.to_string())
                .on_press(move |s: &mut Workspace| s.graph_history(prev)),
        )
    }
    let cluster = f.target.is_null() && f.namespace.is_empty();
    line = line.child(el().w(4.)).child(
        area("all-namespaces", "Cluster overview", p)
            .h(22.)
            .px(6.)
            .child(
                label(
                    &f.cluster,
                    12.5,
                    if cluster { 600. } else { 400. },
                    if cluster { p.fg } else { p.sub },
                )
                .max_w((w * 0.2).max(46.)),
            )
            .on_press(|s: &mut Workspace| s.navigate_graph(Location::namespace(""))),
    );
    if !f.namespace.is_empty() {
        let ns = f.namespace.clone();
        let current = f.target.is_null();
        line = line.child(label("›", 12.5, 400., p.dim)).child(
            area("full-graph", &f.namespace, p)
                .h(22.)
                .px(6.)
                .child(
                    label(
                        &ns,
                        12.5,
                        if current { 600. } else { 400. },
                        if current { p.fg } else { p.sub },
                    )
                    .max_w((w * 0.16).max(40.)),
                )
                .on_press(move |s: &mut Workspace| s.navigate_graph(Location::namespace(&ns))),
        )
    }
    if !f.target.is_null() {
        line = line.child(label("›", 12.5, 400., p.dim)).child(
            row()
                .pl(6.)
                .gap(5.)
                .grow(1.)
                .min_w(0.)
                .center_y()
                .child(pic(kind_icon(f.kind()), 13., p.blue))
                .child(label(f.kind(), 12.5, 500., p.dim))
                .child(label(f.name(), 12.5, 600., p.fg).help(f.key()).grow(1.)),
        )
    }
    line
}
fn action(key: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .h(26.)
        .px(8.)
        .center()
        .child(label(title, 12.5, 500., p.sub))
}
fn toolbar(f: &Panel, p: P, w: f32) -> El {
    let mut bar = row().w_full().h(41.).center_y().px(12.).gap(8.).fill(p.bar);
    let compact = w < 590.;
    let narrow = w < 720.;
    let mode = if !f.target.is_null() {
        2
    } else if f.namespace.is_empty() {
        0
    } else {
        1
    };
    let mut tabs = row()
        .h(22.)
        .padding(2.)
        .fill(if p.dark { rgb(0x444447) } else { p.ctrl })
        .radius(6.);
    for (n, title, width) in [
        (0, "Cluster", 53.),
        (1, "Applications", 82.),
        (2, "Resource", 64.),
    ] {
        let selected = mode == n;
        if compact && !selected {
            continue;
        }
        let key = ["scope-cluster", "scope-apps", "scope-resource"][n];
        tabs = tabs.child(
            area(key, title, p)
                .w(width)
                .h(18.)
                .center()
                .radius(4.)
                .fill(if selected { p.card } else { CLEAR })
                .box_shadow(tab_shadow(selected, p))
                .child(label(title, 11., 500., if selected { p.fg } else { p.sub }))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if compact {
                        s.panel.graph.menu = !s.panel.graph.menu;
                        return;
                    }
                    let f = &s.panel;
                    let next = match n {
                        0 => Some(Location::namespace("")),
                        1 if !f.namespace.is_empty() => Some(Location::namespace(&f.namespace)),
                        1 => f
                            .graph
                            .past
                            .iter()
                            .rev()
                            .find(|x| !x.ns.is_empty())
                            .map(|x| Location::namespace(&x.ns)),
                        _ => f
                            .graph
                            .past
                            .iter()
                            .rev()
                            .find(|x| !x.target.is_null())
                            .cloned(),
                    };
                    if !selected {
                        if let Some(next) = next {
                            s.navigate_graph(next)
                        } else {
                            tx.focus("topo-search", false)
                        }
                    }
                }),
        )
    }
    bar = bar.child(tabs).child(
        row()
            .grow(1.)
            .min_w(0.)
            .max_w(300.)
            .h(22.)
            .center_y()
            .px(8.)
            .gap(6.)
            .fill(if p.dark { rgb(0x444447) } else { p.ctrl })
            .radius(6.)
            .child(pic(&i::SEARCH, 13., p.dim))
            .child(
                field(
                    &f.filter,
                    "topo-search",
                    "Go to resource or namespace",
                    p,
                    22.,
                )
                .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                    if e.key != Key::Escape {
                        return false;
                    }
                    s.panel.filter = TextEdit::default();
                    tx.blur();
                    true
                })
                .on_edit(|s: &mut Workspace| &mut s.panel.filter)
                .on_submit(|s: &mut Workspace, _| {
                    let query = s.panel.filter.text.trim().to_lowercase();
                    if query.is_empty() {
                        return;
                    }
                    if let Some(node) = list(&s.panel.data, "nodes")
                        .iter()
                        .find(|v| fits(v, &query))
                    {
                        let dest = Location::from_node(node);
                        s.navigate_graph(dest)
                    } else if let Some(n) = list(&s.panel.data, "namespaces")
                        .iter()
                        .map(|v| val(v, "namespace"))
                        .find(|ns| ns.to_lowercase().contains(&query))
                    {
                        let dest = Location::namespace(n);
                        s.navigate_graph(dest)
                    }
                }),
            )
            .child(if f.filter.text.is_empty() {
                el().size(16., 16.)
                    .radius(4.)
                    .center()
                    .border(1., p.dim.alpha(0.25))
                    .child(label("/", 10.5, 500., p.dim))
            } else {
                area("clear-graph-filter", "Clear search", p)
                    .size(16., 16.)
                    .center()
                    .child(pic(&i::X, 11., p.dim))
                    .on_press(|s: &mut Workspace| s.panel.filter = TextEdit::default())
            }),
    );
    if w >= 760. {
        bar = bar.child(space())
    }
    if !narrow {
        bar = bar.child(
            area("graph-filter", "Filter", p)
                .h(26.)
                .px(6.)
                .gap(6.)
                .child(
                    col()
                        .gap(2.)
                        .center()
                        .child(el().size(12., 1.5).fill(p.sub))
                        .child(el().size(8., 1.5).fill(p.sub))
                        .child(el().size(4., 1.5).fill(p.sub)),
                )
                .child(label("Filter", 12.5, 500., p.sub))
                .on_press(|s: &mut Workspace| s.panel.graph.menu = !s.panel.graph.menu),
        );
        if mode == 2 {
            bar = bar.child(
                action(
                    "expand-neighbors",
                    if f.expand_neighbors {
                        "Collapse"
                    } else {
                        "Expand all"
                    },
                    p,
                )
                .on_press(Workspace::expand_graph),
            )
        }
        if mode != 0 {
            bar = bar
                .child(
                    action("zoom-fit", "Fit", p)
                        .on_press(|s: &mut Workspace| s.panel.reset_viewport(true)),
                )
                .child(
                    area("minimap", "Minimap", p)
                        .size(22., 22.)
                        .center()
                        .child(
                            el().size(10., 8.)
                                .border(1., if f.graph.minimap { p.blue } else { p.sub })
                                .radius(2.)
                                .child(el().absolute(5., 4.).size(3., 2.).fill(p.sub)),
                        )
                        .on_press(|s: &mut Workspace| {
                            s.panel.graph.minimap = !s.panel.graph.minimap
                        }),
                )
        }
    } else {
        bar = bar.child(
            tool("graph-filter", "Filter and view controls", &i::MORE, p)
                .size(22., 22.)
                .on_press(|s: &mut Workspace| s.panel.graph.menu = !s.panel.graph.menu),
        )
    }
    bar
}
fn family(k: &str) -> &'static str {
    match k {
        "Gateway" | "HTTPRoute" | "Ingress" | "Service" => "Network",
        "Pod" => "Pods",
        "ConfigMap" | "Secret" | "ServiceAccount" => "Config",
        "PersistentVolumeClaim" | "PersistentVolume" | "StorageClass" => "Storage",
        "HorizontalPodAutoscaler" | "PodDisruptionBudget" | "NetworkPolicy" => "Policy",
        "Node" => "Nodes",
        _ => "Workloads",
    }
}
fn check(title: &str, enabled: bool, p: P) -> El {
    area(format!("graph-check-{title}"), title, p)
        .h(26.)
        .w_full()
        .px(6.)
        .gap(7.)
        .child(
            el().size(13., 13.)
                .radius(3.)
                .fill(if enabled { p.blue } else { CLEAR })
                .border(1., if enabled { p.blue } else { p.dim })
                .center()
                .child(label(if enabled { "✓" } else { "" }, 11., 600., WHITE)),
        )
        .child(label(title, 12.5, 400., p.fg))
}

pub(in crate::view) fn graph(f: &Panel, p: P, w: f32, h: f32) -> El {
    fill()
        .clip_rounded(0.)
        .child(nav(f, p, w))
        .child(hline(p))
        .child(toolbar(f, p, w))
        .child(hline(p))
        .child(scene(f, p, w, h))
}

fn popover(f: &Panel, p: P, w: f32, h: f32) -> El {
    let mut list = col().w_full().gap(2.).padding(8.);
    if w < 590. {
        list = list.child(
            action("goto-overview", "Cluster", p)
                .on_press(|s: &mut Workspace| s.navigate_graph(Location::namespace(""))),
        );
        if !f.namespace.is_empty() {
            let ns = f.namespace.clone();
            list = list.child(
                action("goto-ns", "Applications", p)
                    .on_press(move |s: &mut Workspace| s.navigate_graph(Location::namespace(&ns))),
            )
        }
    }
    if !f.target.is_null() || !f.namespace.is_empty() {
        list = list.child(label("Show", 11.5, 600., p.sub).pl(6.));
        for category in [
            "Network",
            "Workloads",
            "Pods",
            "Config",
            "Storage",
            "Policy",
            "Nodes",
        ] {
            list = list.child(
                check(category, !f.graph.hidden.contains(category), p).on_press(
                    move |s: &mut Workspace| {
                        let hidden = &mut s.panel.graph.hidden;
                        if !hidden.remove(category) {
                            hidden.insert(category);
                        }
                        s.panel.reset_viewport(false);
                    },
                ),
            )
        }
        list = list.child(hline(p));
        if f.target.is_null() {
            list = list.child(
                check("Unused config", f.graph.unused, p)
                    .on_press(|s: &mut Workspace| s.panel.graph.unused = !s.panel.graph.unused),
            )
        }
        list = list.child(
            check("Old revisions", f.graph.idle, p).on_press(|s: &mut Workspace| {
                if s.panel.pending.is_none() {
                    s.panel.graph.idle = !s.panel.graph.idle;
                    s.panel_load()
                }
            }),
        );
        if w < 720. {
            if !f.target.is_null() {
                list = list.child(
                    action(
                        "expand-neighbors",
                        if f.expand_neighbors {
                            "Collapse"
                        } else {
                            "Expand all"
                        },
                        p,
                    )
                    .on_press(Workspace::expand_graph),
                )
            }
            list = list.child(
                check("Minimap", f.graph.minimap, p)
                    .on_press(|s: &mut Workspace| s.panel.graph.minimap = !s.panel.graph.minimap),
            );
        }
    } else {
        list =
            list.child(check("System namespaces", f.graph.show_system, p).on_press(
                |s: &mut Workspace| s.panel.graph.show_system = !s.panel.graph.show_system,
            ))
    }
    list = list
        .child(hline(p))
        .child(
            action("panel-refresh", "Refresh", p).on_press(|s: &mut Workspace| {
                s.panel.graph.menu = false;
                s.panel_refresh()
            }),
        );
    let height = (h - 90.).clamp(72., 438.);
    el().absolute(0., 0.)
        .size(w, h)
        .key("graph-dismiss-filter")
        .label("Close topology filters")
        .on_press(|s: &mut Workspace| s.panel.graph.menu = false)
        .child(
            col()
                .absolute((w - 224.).max(0.), 8.)
                .size(w.min(211.), height)
                .radius(9.)
                .fill(p.card)
                .border(1., p.line)
                .box_shadow(tab_shadow(true, p))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        )
}
fn overview(f: &Panel, p: P, w: f32) -> El {
    let query = f.filter.text.trim().to_ascii_lowercase();
    let all = list(&f.data, "namespaces");
    let mut shown: Vec<_> = all
        .iter()
        .filter(|n| {
            let ns = val(n, "namespace");
            (f.graph.show_system || !ns.starts_with("kube-"))
                && (ns.to_ascii_lowercase().contains(&query)
                    || list(n, "apps").iter().any(|name| {
                        name.as_str()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(&query)
                    }))
        })
        .collect();
    let order = ["error", "warning", "unknown", "healthy"];
    shown.sort_by_key(|n| {
        (
            order.iter().position(|v| *v == val(n, "health")),
            val(n, "namespace"),
        )
    });
    let pods = shown.iter().map(|n| total(&n["pods"])).sum::<u64>();
    let cols = (w / 258.).floor().max(1.) as usize;
    let card_width = ((w - 32. - 12. * (cols - 1) as f32) / cols as f32).max(155.);
    let mut heading = row()
        .w_full()
        .gap(9.)
        .center_y()
        .child(label("Namespaces", 15., 600., p.fg))
        .child(
            label(
                format!("{} namespaces · {pods} pods", shown.len()),
                12.,
                400.,
                p.sub,
            )
            .grow(1.),
        );
    if all.iter().any(|n| val(n, "namespace").starts_with("kube-")) && w > 535. {
        heading = heading.child(
            check("System namespaces", f.graph.show_system, p)
                .w(165.)
                .on_press(|s: &mut Workspace| {
                    s.panel.graph.show_system = !s.panel.graph.show_system
                }),
        );
    }
    let mut grid = col().w_full().padding(16.).gap(12.).child(heading);
    if shown.is_empty() {
        grid = grid.child(label(
            "No workloads in the visible results. Check exclusions and collection status.",
            12.5,
            400.,
            p.sub,
        ))
    }
    for group in shown.chunks(cols) {
        let mut line = row().w_full().gap(12.);
        for n in group {
            let ns = val(n, "namespace").to_owned();
            let count = total(&n["pods"]);
            let mut healthbar = row().h(5.).w_full().clip_rounded(2.).fill(p.ctrl);
            for (key, col) in [
                ("error", p.red),
                ("warning", p.orange),
                ("unknown", p.dim),
                ("healthy", p.green),
            ] {
                let units = n["pods"][key].as_u64().unwrap_or_default();
                if units > 0 {
                    healthbar = healthbar.child(el().h(5.).grow(units as f32).fill(col))
                }
            }
            let mut apps = row().w_full().clip_rounded(0.).gap(5.);
            for app in list(n, "apps").iter().filter_map(Value::as_str).take(4) {
                apps = apps.child(
                    label(app, 11., 500., p.sub)
                        .px(6.)
                        .py(2.)
                        .fill(p.ctrl)
                        .radius(4.),
                )
            }
            line = line.child(
                area(format!("namespace-{ns}"), &ns, p)
                    .w(card_width)
                    .h(119.)
                    .px(13.)
                    .radius(10.)
                    .fill(p.card)
                    .child(
                        col()
                            .w_full()
                            .gap(11.)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .gap(8.)
                                    .child(dot(8., health(n, p)))
                                    .child(label(&ns, 14., 600., p.fg).grow(1.))
                                    .child(pic(&i::RIGHT, 13., p.sub)),
                            )
                            .child(healthbar)
                            .child(
                                row()
                                    .w_full()
                                    .child(label(format!("{count} pods"), 12., 400., p.sub))
                                    .child(space())
                                    .child(label(
                                        format!("{} workloads", total(&n["workloads"])),
                                        12.,
                                        400.,
                                        p.sub,
                                    )),
                            )
                            .child(apps),
                    )
                    .on_press(move |s: &mut Workspace| s.navigate_graph(Location::namespace(&ns))),
            );
        }
        grid = grid.child(line)
    }
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(grid)
}
fn visible_nodes(f: &Panel) -> Vec<&Value> {
    let query = f.filter.text.trim().to_lowercase();
    let edges = list(&f.data, "edges");
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in edges {
        let a = val(edge, "source");
        let b = val(edge, "target");
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
    }
    let mut visible = std::collections::BTreeSet::new();
    if !f.target.is_null() {
        let mut stack = vec![f.focus.as_str()];
        while let Some(node) = stack.pop() {
            if !visible.insert(node) || f.graph.collapsed {
                continue;
            }
            if node == f.focus || f.expand_neighbors || f.graph.expanded.contains(node) {
                if let Some(neighbors) = adj.get(node) {
                    stack.extend(neighbors.iter().copied())
                }
            }
        }
    }
    let mut nodes: Vec<_> = list(&f.data, "nodes")
        .iter()
        .filter(|v| {
            let id = val(v, "id");
            let kind = family(val(v, "kind"));
            (f.target.is_null() || visible.contains(id))
                && ((!f.target.is_null() && id == f.focus) || !f.graph.hidden.contains(kind))
                && (!f.target.is_null()
                    || f.graph.unused
                    || kind != "Config"
                    || adj.contains_key(id))
                && fits(v, &query)
        })
        .collect();
    nodes.sort_by_key(|n| (layer(val(n, "kind")), val(n, "kind"), val(n, "name")));
    nodes
}

fn inspect(n: &Value, s: &mut Workspace) {
    let kind = val(n, "kind");
    let Some(k) = crate::inventory::resources::ALL
        .into_iter()
        .find(|k| k.3 == kind && k.2 == val(n, "group"))
    else {
        s.notice = Some("This kind is available in Custom Resources.".into());
        return;
    };
    let uid = val(n, "uid");
    if uid.is_empty() || n["missing"] == true {
        s.notice = Some("Cannot verify the original object. Refresh the graph.".into());
        return;
    }
    jump(s, k, val(n, "namespace"), val(n, "name"), uid)
}
fn card(f: &Panel, p: P, node: &Value, n: usize, x: f32, y: f32, z: f32) -> El {
    let id = val(node, "id").to_owned();
    let name = val(node, "name");
    let kind = val(node, "kind");
    let focus = !f.target.is_null() && id == f.focus;
    let selected = id == f.graph.selected;
    let expanded = if focus {
        !f.graph.collapsed
    } else {
        f.expand_neighbors || f.graph.expanded.contains(&id)
    };
    let title = format!("{kind} · {name}");
    let target = node.clone();
    let choice = id.clone();
    let mut meta = row()
        .gap(5. * z)
        .min_w(0.)
        .center_y()
        .child(label(kind, 11. * z, 400., p.sub));
    if !val(node, "status").is_empty() {
        meta = meta.child(label(
            format!("·  {}", val(node, "status")),
            11. * z,
            400.,
            p.dim,
        ))
    }
    let mut result = area(format!("node-{n}"), &title, p)
        .absolute(x, y)
        .size(236. * z, 60. * z)
        .radius(10. * z)
        .clip_rounded(10. * z)
        .pl(14. * z)
        .pr(10. * z)
        .gap(10. * z)
        .fill(p.card)
        .border(
            if selected {
                2.
            } else if focus {
                1.
            } else if p.dark {
                0.
            } else {
                1.
            },
            if focus || selected {
                p.blue.alpha(if selected { 1. } else { 0.68 })
            } else {
                p.line
            },
        )
        .box_shadow(tab_shadow(true, p))
        .help(title)
        .child(
            el().absolute(0., 0.)
                .size(3. * z, 60. * z)
                .fill(health(node, p)),
        )
        .child(
            el().size(28. * z, 28. * z)
                .radius(7. * z)
                .center()
                .fill(p.blue.alpha(0.18))
                .child(pic(kind_icon(kind), 15. * z, p.blue)),
        )
        .child(
            col()
                .min_w(0.)
                .grow(1.)
                .gap(3. * z)
                .child(label(name, 12.5 * z, 600., p.fg).w_full().h(15. * z))
                .child(meta.h(13.2 * z)),
        )
        .on_press(move |s: &mut Workspace| {
            s.panel.graph.menu = false;
            if s.panel.target.is_null() {
                s.panel.focus = choice.clone();
            }
            s.panel.graph.selected = choice.clone();
        })
        .on_double_press(move |s: &mut Workspace| inspect(&target, s));
    if !f.target.is_null() {
        result = result.child(
            area(
                format!("neighbors-{n}"),
                if expanded {
                    "Collapse neighbors"
                } else {
                    "Expand neighbors"
                },
                p,
            )
            .size(26. * z, 20. * z)
            .center()
            .radius(5. * z)
            .fill(if p.dark { rgb(0x404044) } else { p.ctrl })
            .child(label(
                if expanded { "−" } else { "+" },
                if expanded { 13. * z } else { 11. * z },
                600.,
                p.sub,
            ))
            .on_press(move |s: &mut Workspace| s.toggle_neighbor(&id)),
        )
    }
    result
}
fn summary(f: &Panel, p: P, n: &Value, w: f32, h: f32) -> El {
    let key = val(n, "id");
    let name = val(n, "name");
    let selected = n.clone();
    let dest = Location::from_node(n);
    let mut lines = col()
        .w_full()
        .gap(8.)
        .padding(12.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.)
                .child(dot(8., health(n, p)))
                .child(label(val(n, "kind"), 12.5, 500., p.sub).grow(1.))
                .child(
                    tool("close-summary", "Close summary", &i::X, p)
                        .size(22., 22.)
                        .on_press(|s: &mut Workspace| s.panel.graph.selected.clear()),
                ),
        )
        .child(label(name, 14., 600., p.fg).help(name.to_owned()))
        .child(label(
            format!("{}  ·  {}", val(n, "namespace"), val(n, "status")),
            12.,
            400.,
            p.sub,
        ))
        .child(
            row()
                .gap(6.)
                .child(
                    button("open-node", "Inspect", p)
                        .on_press(move |s: &mut Workspace| inspect(&selected, s)),
                )
                .child(
                    button("focus-node", "Focus", p)
                        .on_press(move |s: &mut Workspace| s.navigate_graph(dest.clone())),
                ),
        )
        .child(hline(p));
    for (i, e) in list(&f.data, "edges").iter().enumerate() {
        let (direction, other) = if e["source"] == key {
            ("→", val(e, "target"))
        } else if e["target"] == key {
            ("←", val(e, "source"))
        } else {
            continue;
        };
        let other = other.to_owned();
        let text = format!(
            "{direction} {}  {}",
            val(e, "relation"),
            other.split('/').next_back().unwrap_or("")
        );
        lines = lines.child(
            area(format!("relation-{i}"), &text, p)
                .w_full()
                .h(25.)
                .child(label(&text, 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| s.panel.graph.selected = other.clone()),
        )
    }
    let width = (w - 20.).clamp(170., 250.);
    col()
        .absolute((w - width - 10.).max(0.), 10.)
        .size(width, (h - 20.).clamp(100., 300.))
        .fill(p.card)
        .border(1., p.line)
        .radius(10.)
        .box_shadow(tab_shadow(true, p))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(lines)
}
fn scene(f: &Panel, p: P, w: f32, h: f32) -> El {
    let mut root = fill().clip_rounded(0.);
    let height = (h - 76.).max(0.);
    let empty = f.data.is_null();
    if empty && !f.error.is_empty() {
        root = root.child(
            fill()
                .gap(9.)
                .center()
                .child(
                    label(
                        format!("Could not load the topology. {}", f.error),
                        13.,
                        400.,
                        p.sub,
                    )
                    .max_w((w - 30.).max(50.)),
                )
                .child(button("panel-refresh", "Try again", p).on_press(Workspace::panel_refresh)),
        );
    } else if empty && f.pending.is_some() {
        root = root.child(
            fill()
                .center()
                .child(label("Loading topology…", 13., 400., p.sub)),
        );
    } else {
        let warnings = list(&f.data, "warnings")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let mut available = height;
        if !warnings.is_empty() || !f.error.is_empty() || f.data["truncated"] == true {
            let note = if !f.error.is_empty() {
                format!("{} · Showing the last graph", f.error)
            } else if !warnings.is_empty() {
                format!("Partial graph ({warnings})")
            } else {
                "Large namespace · Showing the first resources by importance".into()
            };
            root = root.child(
                label(&note, 12., 500., p.orange)
                    .help(note)
                    .h(24.)
                    .w_full()
                    .pl(12.),
            );
            available -= 24.;
        }
        root = root.child(if f.target.is_null() && f.namespace.is_empty() {
            overview(f, p, w)
        } else {
            canvas(f, p, w, available)
        });
    }
    if f.graph.menu {
        root = root.child(popover(f, p, w, height))
    }
    root
}
fn canvas(f: &Panel, p: P, w: f32, h: f32) -> El {
    let nodes = visible_nodes(f);
    let edges = list(&f.data, "edges");
    let height = (h - 24.).max(1.);
    let mut ranks = BTreeMap::new();
    for n in &nodes {
        *ranks.entry(layer(val(n, "kind"))).or_insert(0usize) += 1;
    }
    let max_rows = *ranks.values().max().unwrap_or(&1);
    let gw = (ranks.len().max(1) as f32) * 312. - 76.;
    let gh = (max_rows as f32) * 80. - 20.;
    let fit = (w / (gw * 1.12))
        .min(height / (gh * 1.12))
        .min(1.)
        .max(0.08);
    let z = f.zoom * if f.graph.fit { fit } else { fit.max(0.56) };
    let (px, py) = f.graph.pan;
    let x0 = if gw * z < w { (w - gw * z) / 2. } else { 12. } + px;
    let y0 = if gh * z < height {
        (height - gh * z) / 2.
    } else {
        12.
    } + py;
    let mut places = HashMap::new();
    let mut next = BTreeMap::new();
    for (i, (level, rows)) in ranks.iter().enumerate() {
        next.insert(
            *level,
            (
                x0 + i as f32 * 312. * z,
                y0 + (max_rows - rows) as f32 * 40. * z,
            ),
        );
    }
    for node in &nodes {
        let (x, y) = next.get_mut(&layer(val(node, "kind"))).unwrap();
        places.insert(val(node, "id"), (*x, *y));
        *y += 80. * z;
    }
    let mut graph = el()
        .key("graph-viewport")
        .size(w, height)
        .clip_rounded(0.)
        .fill(p.bg);
    if nodes.is_empty() {
        graph = graph.child(
            fill()
                .center()
                .gap(8.)
                .child(label("No matching resources", 13., 400., p.sub))
                .child(button("reset-graph-filter", "Reset filters", p).on_press(
                    |s: &mut Workspace| {
                        s.panel.graph.hidden.clear();
                        s.panel.filter = TextEdit::default();
                    },
                )),
        )
    }
    let mut links = 0;
    for e in edges {
        let a = val(e, "source");
        let b = val(e, "target");
        let (Some(&(x, y)), Some(&(u, v))) = (places.get(a), places.get(b)) else {
            continue;
        };
        links += 1;
        if (x.max(u) + 236. * z < 0.)
            || x.min(u) > w
            || y.max(v) + 60. * z < 0.
            || y.min(v) > height
        {
            continue;
        }
        let c = if !f.graph.selected.is_empty() && (a == f.graph.selected || b == f.graph.selected)
        {
            p.blue
        } else {
            p.dim.alpha(0.48)
        };
        let (a, b) = (y + 30. * z, v + 30. * z);
        let (sx, ex, sign) = if u > x {
            (x + 236. * z, u, 1.)
        } else if u < x {
            (x, u + 236. * z, -1.)
        } else {
            (x + 236. * z, u + 236. * z + 30. * z, -1.)
        };
        let mid = if x == u { ex } else { (sx + ex) / 2. };
        let rx = if x == u { sx } else { ex };
        graph = graph
            .child(
                el().absolute(sx.min(mid), a)
                    .size((sx - mid).abs(), 1.3 * z)
                    .fill(c),
            )
            .child(
                el().absolute(mid, a.min(b))
                    .size(1.3 * z, (a - b).abs())
                    .fill(c),
            )
            .child(
                el().absolute(mid.min(rx), b)
                    .size((mid - rx).abs(), 1.3 * z)
                    .fill(c),
            );
        for turn in [-1., 1.] {
            graph = graph.child(
                el().absolute(rx - 3. * z * (1. + sign), b + turn * 1.5 * z)
                    .size(6. * z, 1.3 * z)
                    .fill(c)
                    .rotate(sign * turn * 0.52),
            )
        }
    }
    // The full-size gesture layer would swallow Reset filters in the empty state.
    if !nodes.is_empty() {
        graph = graph.child(el().absolute(0., 0.).size(w, height).on_drag(
            move |s: &mut Workspace, g, tx| {
                tx.instant();
                let graph = &mut s.panel.graph;
                if g.phase == Phase::Down {
                    graph.moving_from = graph.pan;
                }
                graph.pan = (
                    (graph.moving_from.0 + g.dx).clamp(-gw * z, (w - 30.).max(0.)),
                    (graph.moving_from.1 + g.dy).clamp(-gh * z, height),
                );
                if g.phase == Phase::Up && g.dx.abs() + g.dy.abs() < 4. {
                    graph.selected.clear();
                    graph.menu = false;
                }
            },
        ));
    }
    for (n, node) in nodes.iter().enumerate() {
        let (x, y) = places[val(node, "id")];
        if x + 236. * z >= 0. && y + 60. * z >= 0. && x <= w && y <= height {
            graph = graph.child(card(f, p, node, n, x, y, z));
        }
    }
    if f.graph.minimap && w > 210. && height > 130. {
        let scale = (148. / gw).min(88. / gh);
        let mut map = el()
            .absolute(w - 166., height - 106.)
            .size(156., 96.)
            .fill(p.win)
            .radius(6.)
            .border(1., p.line)
            .clip_rounded(6.);
        for node in &nodes {
            let (x, y) = places[val(node, "id")];
            let tx = (x - x0) / z;
            let ty = (y - y0) / z;
            map = map.child(
                el().absolute(4. + tx * scale, 4. + ty * scale)
                    .size(236. * scale, 60. * scale)
                    .fill(health(node, p))
                    .radius(2.)
                    .on_press(move |s: &mut Workspace| {
                        s.panel.graph.pan = (
                            w / 2. - (x - px + 118. * z),
                            height / 2. - (y - py + 30. * z),
                        )
                    }),
            )
        }
        graph = graph.child(map)
    }
    if let Some(node) = nodes.iter().find(|n| n["id"] == f.graph.selected) {
        graph = graph.child(summary(f, p, node, w, height))
    }
    let status = if w < 520. {
        format!("{} resources · {links} links", nodes.len())
    } else {
        format!(
            "{} resources · {links} links · click to select, double-click to inspect · live",
            nodes.len()
        )
    };
    let mut footer = row()
        .w_full()
        .h(23.)
        .center()
        .fill(p.win)
        .child(label(status, 11., 400., p.sub).max_w((w - 135.).max(48.)));
    let mut controls = row().h(22.).center_y();
    for (key, t, mul) in [("zoom-out", "−", 0.85), ("zoom-in", "+", 1.18)] {
        controls = controls.child(
            area(key, t, p)
                .size(22., 21.)
                .center()
                .child(label(t, 13., 500., p.dim))
                .on_press(move |s: &mut Workspace| {
                    s.panel.zoom = (s.panel.zoom * mul).clamp(0.25, 2.0)
                }),
        );
    }
    if w < 720. {
        controls = controls.child(
            action("zoom-fit", "Fit", p).on_press(|s: &mut Workspace| s.panel.reset_viewport(true)),
        );
    }
    footer = footer.child(controls.absolute((w - if w < 720. { 84. } else { 48. }).max(0.), 0.));
    col()
        .w_full()
        .h(h.max(0.))
        .child(graph)
        .child(hline(p))
        .child(footer)
}
