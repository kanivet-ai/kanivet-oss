use super::*;
#[path = "graph_picker.rs"]
mod go_to;
#[path = "topology_layout.rs"]
mod layout;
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
    if let Some(icon) = picker::resource_icon(kind) {
        return icon;
    }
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
fn go_scope(s: &mut Workspace, scope: usize, tx: &mut rune::Tx) {
    if !s.graph_search_scope() {
        return;
    }
    s.panel.graph.menu = false;
    let f = &s.panel;
    let next = match scope {
        0 => Some(Location::namespace("")),
        1 if !f.namespace.is_empty() => Some(Location::namespace(&f.namespace)),
        1 => {
            let selected = &s.desk.current().ns;
            if !selected.is_empty() && selected != "all" {
                Some(Location::namespace(selected))
            } else {
                s.desk.namespaces.first().map(|n| Location::namespace(n))
            }
        }
        _ if !f.target.is_null() => return,
        _ => f
            .graph
            .past
            .iter()
            .rev()
            .find(|x| !x.target.is_null())
            .cloned(),
    };
    if let Some(next) = next {
        s.navigate_graph(next)
    } else {
        tx.focus("topo-search", false)
    }
}

fn filter_count(f: &Panel) -> usize {
    let g = &f.graph;
    if f.namespace.is_empty() && f.target.is_null() {
        return 0;
    }
    g.hidden.len() - usize::from(g.hidden.contains("Nodes"))
        + usize::from(g.each_pod)
        + usize::from(g.idle)
        + usize::from(g.unused)
}
fn filter_badge(f: &Panel, p: P) -> El {
    let count = filter_count(f);
    if count == 0 {
        return el();
    }
    el().key("topo-filter-count")
        .size(14., 14.)
        .radius(7.)
        .center()
        .fill(p.blue)
        .child(label(count.to_string(), 10., 600., WHITE))
}
fn toolbar(f: &Panel, p: P, w: f32, h: f32) -> El {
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
                    if !selected {
                        go_scope(s, n, tx)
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
            .child(go_to::input(f, p, w, h))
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
                    .on_press(go_to::clear)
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
                .child(filter_badge(f, p))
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
            tool("graph-filter", "Filters and actions", &i::MORE, p)
                .size(22., 22.)
                .child(filter_badge(f, p).absolute(12., -4.))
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
        .child(toolbar(f, p, w, (h - 76.).max(0.)))
        .child(hline(p))
        .child(scene(f, p, w, h))
}

fn popover(f: &Panel, p: P, w: f32, h: f32) -> El {
    let mut list = col().w_full().gap(2.).padding(8.);
    if w < 590. {
        for (i, key, title) in [
            (0, "goto-overview", "Cluster"),
            (1, "goto-ns", "Applications"),
            (2, "goto-resource", "Resource"),
        ] {
            list = list.child(
                action(key, title, p)
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| go_scope(s, i, tx)),
            );
        }
        list = list.child(hline(p));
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
                        if !s.panel.graph.selected.is_empty()
                            && !visible_nodes(&s.panel)
                                .iter()
                                .any(|n| n["id"] == s.panel.graph.selected)
                        {
                            s.panel.graph.selected.clear();
                        }
                        s.panel.reset_viewport(false);
                    },
                ),
            )
        }
        list = list
            .child(hline(p))
            .child(
                check("Show each pod", f.graph.each_pod, p).on_press(|s: &mut Workspace| {
                    let graph = &mut s.panel.graph;
                    graph.each_pod = !graph.each_pod;
                    graph.ungrouped.clear();
                    graph.selected.clear();
                    s.panel.reset_viewport(false);
                }),
            );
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
            list = list
                .child(
                    action("topo-fit-view", "Fit to view", p).on_press(|s: &mut Workspace| {
                        s.panel.reset_viewport(true);
                        s.panel.graph.menu = false;
                    }),
                )
                .child(
                    check("Minimap", f.graph.minimap, p).on_press(|s: &mut Workspace| {
                        s.panel.graph.minimap = !s.panel.graph.minimap
                    }),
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
    let all = list(&f.data, "namespaces");
    let mut shown: Vec<_> = all
        .iter()
        .filter(|n| f.graph.show_system || !val(n, "namespace").starts_with("kube-"))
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
fn card(f: &Panel, p: P, host: &layout::Host, n: usize, x: f32, y: f32, z: f32) -> El {
    let node = host.node.as_ref();
    let grouped = !host.pods.is_empty();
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
    let mut meta = row().gap(5. * z).min_w(0.).center_y().child(if grouped {
        layout::health_bar(&host.pods, n, z, p)
    } else {
        label(kind, 11. * z, 400., p.sub)
    });
    if node["missing"] == true {
        meta = meta.child(label("not found", 11. * z, 400., p.orange));
    } else if !val(node, "status").is_empty() {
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
        .on_double_press(move |s: &mut Workspace| {
            if grouped {
                layout::split(s, val(&target, "owner"))
            } else if target["missing"] != true {
                inspect(&target, s)
            }
        });
    if !f.target.is_null() && !grouped && node["missing"] != true {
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
    } else {
        result = result.child(dot(7. * z, health(node, p)));
    }
    result
}
fn summary(f: &Panel, p: P, n: &Value, w: f32, h: f32, overflow: &[&Value]) -> El {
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
        ));
    if n["missing"] != true {
        lines = lines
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
    } else {
        lines = lines.child(label("Referenced resource not found", 12., 500., p.orange));
    }
    // Older graph payloads attach config to a Pod only. Still expose every
    // hidden chip in the selected owner's summary.
    for (index, resource) in overflow.iter().enumerate() {
        let id = val(resource, "id").to_owned();
        let name = val(resource, "name");
        lines = lines.child(
            area(format!("overflow-resource-{index}"), name, p)
                .w_full()
                .h(25.)
                .gap(6.)
                .child(pic(kind_icon(val(resource, "kind")), 12., p.sub))
                .child(label(name, 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| s.panel.graph.selected = id.clone()),
        );
    }
    for (i, e) in list(&f.data, "edges").iter().enumerate() {
        let (direction, other) = if e["source"] == key {
            ("→", val(e, "target"))
        } else if e["target"] == key {
            ("←", val(e, "source"))
        } else {
            continue;
        };
        if overflow.iter().any(|resource| resource["id"] == other) {
            continue;
        }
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
    let mut drawn = None;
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
            let visible = visible_nodes(f);
            let model = layout::layout(f, &visible, w, (available - 24.).max(1.));
            let view = canvas(f, p, w, available, &visible, &model);
            drawn = Some(model);
            view
        });
    }
    if f.graph.menu {
        root = root.child(popover(f, p, w, height))
    } else if let Some(picker) = go_to::popover(f, p, w, height, drawn.as_ref()) {
        root = root.child(picker)
    }
    root
}
fn projection(f: &Panel, model: &layout::Layout, w: f32, height: f32) -> (f32, f32, f32) {
    let gw = model.width.max(1.);
    let gh = model.height.max(1.);
    let fit = (w / (gw * 1.12))
        .min(height / (gh * 1.12))
        .min(1.)
        .max(0.08);
    let z = f.zoom * if f.graph.fit { fit } else { fit.max(0.6) };
    let x0 = if gw * z < w { (w - gw * z) / 2. } else { 12. };
    let y0 = if gh * z < height {
        (height - gh * z) / 2.
    } else {
        12.
    };
    (z, x0, y0)
}
fn canvas(f: &Panel, p: P, w: f32, h: f32, visible: &[&Value], model: &layout::Layout) -> El {
    let height = (h - 24.).max(1.);
    let nodes = &model.hosts;
    let gw = model.width.max(1.);
    let gh = model.height.max(1.);
    let (z, origin_x, origin_y) = projection(f, model, w, height);
    let (px, py) = f.graph.pan;
    let (x0, y0) = (origin_x + px, origin_y + py);
    let project = |(x, y): (f32, f32)| (x0 + x * z, y0 + y * z);
    let mut graph = el()
        .key("graph-viewport")
        .size(w, height)
        .clip_rounded(0.)
        .fill(p.bg);
    if nodes.is_empty() {
        let has_nodes = !list(&f.data, "nodes").is_empty();
        let caption = if has_nodes {
            "Every resource is hidden by the filters."
        } else if f.target.is_null() {
            "This namespace has no workloads yet."
        } else {
            "Nothing relates to this resource."
        };
        let mut empty = fill()
            .center()
            .gap(8.)
            .child(label(caption, 13., 400., p.sub));
        if has_nodes && !f.graph.picker.open {
            empty = empty.child(button("reset-graph-filter", "Reset filters", p).on_press(
                |s: &mut Workspace| {
                    s.panel.graph.hidden = std::collections::BTreeSet::from(["Nodes"]);
                    s.panel.graph.selected.clear();
                    s.panel.reset_viewport(false);
                },
            ));
        }
        graph = graph.child(empty);
    }
    for (idx, lane) in model.lanes.iter().enumerate() {
        let (x, y) = project((lane.bounds.0, lane.bounds.1));
        if x <= w && y <= height && x + lane.bounds.2 * z >= 0. && y + lane.bounds.3 * z >= 0. {
            graph = graph.child(layout::frame(lane, idx, x, y, z, p));
        }
    }
    let links = model.edges.len();
    for &(source, target) in &model.edges {
        let a = val(&nodes[source].node, "id");
        let b = val(&nodes[target].node, "id");
        let (x, y) = project(nodes[source].pos);
        let (u, v) = project(nodes[target].pos);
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
    for (n, host) in nodes.iter().enumerate() {
        let (x, y) = project(host.pos);
        if x + 236. * z >= 0. && y + 194. * z >= 0. && x <= w && y <= height {
            graph = graph.child(card(f, p, host, n, x, y, z));
            graph = layout::dependencies(graph, f, host, n, x, y, z, p);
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
        for host in nodes {
            let node = host.node.as_ref();
            let (x, y) = project(host.pos);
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
    if let Some(host) = nodes
        .iter()
        .find(|n| !n.pods.is_empty() && n.node["id"] == f.graph.selected)
    {
        graph = graph.child(layout::group_summary(f, host, w, height, p))
    } else if let Some(node) = visible.iter().find(|n| n["id"] == f.graph.selected) {
        let overflow = nodes
            .iter()
            .find(|host| host.node["id"] == f.graph.selected)
            .map(|host| &host.chips[host.shown()..])
            .unwrap_or_default();
        graph = graph.child(summary(f, p, node, w, height, overflow))
    }
    let status = if w < 520. {
        format!("{} resources · {links} links", visible.len())
    } else {
        format!(
            "{} resources · {links} links · click to select, double-click to inspect · live",
            visible.len()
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
