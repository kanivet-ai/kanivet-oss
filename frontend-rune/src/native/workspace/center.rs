use super::*;
use panes::Node;
#[path = "image_view.rs"]
mod image_view;
#[path = "tab_menu.rs"]
mod tab_menu;
pub(crate) fn key_in(id: Id, key: &str) -> String {
    if id == 0 {
        key.to_string()
    } else {
        format!("list-{id}-{key}")
    }
}
pub(super) fn kind_icon(k: Kind) -> &'static Icon {
    if let Some(icon) = picker::resource_icon(k.1) {
        return icon;
    }
    match k.1 {
        "pods" => &i::POD,
        "deployments" => &i::DEPLOY,
        "statefulsets" => &i::STATEFUL,
        "services" | "ingresses" => &i::NET,
        "replicasets" => &i::REPLICA,
        "jobs" => &i::JOB,
        "cronjobs" => &i::CRONJOB,
        "configmaps" => &i::CONFIG,
        "persistentvolumeclaims" => &i::STORAGE,
        _ => &i::DAEMON,
    }
}
fn detail_visible(s: &Workspace, pane: Id) -> bool {
    s.grid.detail_front
        && s.detail_pane() == Some(pane)
        && s.selected_in_center()
        && s.grid.image_on(pane).is_none()
        && !s.topology_on(pane)
        && !s.comparison_on(pane)
        && !s.network_on(pane)
        && !(s.logging() && s.grid.centered == Some(pane) && s.grid.log_front)
}

fn tabs(s: &Workspace, p: P, pane: Id, w: f32, center: Bounds) -> El {
    let leaf = &s.grid.leaves[&pane];
    let empty = leaf.tabs.is_empty()
        && s.network_pane() != Some(pane)
        && !s.logging()
        && !s.grid.images.values().any(|t| t.pane == pane);
    let has_log = s.logging() && s.grid.centered == Some(pane);
    let log_front = has_log && s.grid.log_front;
    let showing_detail = detail_visible(s, pane);
    let mut strip = row()
        .role("tablist")
        .h(35.)
        .center_y()
        .gap(4.)
        .on_key_preview(move |s: &mut Workspace, e, tx| tab_menu::navigate(s, pane, e, tx));
    for &id in &leaf.tabs {
        let k = s.list(id).current().kind;
        let selected = leaf.active == Some(id)
            && !log_front
            && !showing_detail
            && s.grid.image_on(pane).is_none()
            && !s.topology_on(pane)
            && !s.comparison_on(pane)
            && !s.network_on(pane);
        let pinned = s.grid.pinned.contains(&id);
        let font = TextStyle::new(
            12.5,
            if selected && pane == s.grid.focus {
                550.
            } else {
                400.
            },
        );
        let mut b = area(key_in(id, "active-list"), k.0, p)
            .role("tab")
            .checked(selected)
            .tab_index(if selected { 0 } else { -1 })
            .tab_always(true)
            .hover_group()
            .h(26.)
            .pl(9.)
            .pr(5.)
            .fill(if selected { p.card } else { CLEAR })
            .box_shadow(tab_shadow(selected, p))
            .child(el().size(14., 14.).center().child(pic(
                kind_icon(k),
                13.,
                if selected { p.blue } else { p.dim },
            )))
            .child(el().w(7.))
            .child(
                text(k.0)
                    .font(if pinned { font } else { font.italic() })
                    .color(if selected { p.fg } else { p.sub }),
            )
            .on_press(move |s: &mut Workspace| {
                if !s.park_network_in(pane) {
                    return;
                }
                s.park_comparison();
                s.park_topology();
                s.grid.focus_list(id)
            })
            .on_double_press(move |s: &mut Workspace| {
                s.grid.pinned.insert(id);
            })
            .on_secondary_press(move |s: &mut Workspace, pos, _| {
                s.menu = Some((Menu::List(id), pos.x, pos.y))
            })
            .on_middle_press(move |s: &mut Workspace| s.close_list(id))
            .on_drag(move |s: &mut Workspace, g, tx| {
                tx.instant();
                let pt = g.window_point();
                let target = s.target(center, pt, Some(pane));
                let moved = g.dx.abs() + g.dy.abs() >= 5.;
                s.drop_target = if moved && g.phase != Phase::Up && !g.cancelled() {
                    target
                } else {
                    None
                };
                if g.phase != Phase::Up || g.cancelled() {
                    return;
                }
                if !moved {
                    if !s.park_network_in(pane) {
                        return;
                    }
                    s.park_comparison();
                    s.park_topology();
                    s.grid.focus_list(id);
                    if g.clicks > 1 {
                        s.grid.pinned.insert(id);
                    }
                    return;
                }
                if let Some(to) = target {
                    let target = s.drop_pane(to);
                    if pane != target {
                        s.grid.move_list(id, target)
                    } else if pt[1] < to.b.y + 40. {
                        let leaf = s.grid.leaves.get_mut(&pane).unwrap();
                        if let Some(at) = leaf.tabs.iter().position(|v| *v == id) {
                            let index =
                                (((pt[0] - to.b.x) / 110.) as usize).min(leaf.tabs.len() - 1);
                            leaf.tabs.remove(at);
                            leaf.tabs.insert(index, id);
                        }
                    }
                }
            });
        if !pinned && selected {
            b = b.child(el().w(4.)).child(
                area(key_in(id, "pin-list"), &format!("Pin preview {}", k.0), p)
                    .help("Pin this tab to keep it open when you select another resource")
                    .size(20., 20.)
                    .radius(4.)
                    .center()
                    .on_secondary_press(|_: &mut Workspace, _, _| {})
                    .child(pic(&i::PIN, 15., p.sub))
                    .on_press(move |s: &mut Workspace| {
                        s.grid.pinned.insert(id);
                    }),
            )
        }
        strip = strip.child(
            b.child(el().w(3.)).child(
                area(key_in(id, "close-list"), &format!("Close {}", k.0), p)
                    .help("Close tab")
                    .size(16., 16.)
                    .radius(4.)
                    .on_secondary_press(|_: &mut Workspace, _, _| {})
                    .group_opacity(if selected { 1. } else { 0. }, 1.)
                    .center()
                    .child(pic(&i::X, 11., p.dim))
                    .on_press(move |s: &mut Workspace| s.close_list(id)),
            ),
        );
    }
    if s.topology_on(pane)
        || s.grid
            .topology
            .as_ref()
            .is_some_and(|t| t.graph.pane == pane)
    {
        strip = strip.child(tab_menu::page_trigger(
            panels::graph::tab(s, p, pane),
            Menu::CenterTopology(pane),
            s.topology_on(pane),
        ));
    }
    if s.comparison_on(pane)
        || s.grid
            .comparison
            .as_ref()
            .is_some_and(|f| f.comparison.pane == pane)
    {
        strip = strip.child(tab_menu::page_trigger(
            panels::selection_view::tab(s, p, pane),
            Menu::CenterComparison(pane),
            s.comparison_on(pane),
        ));
    }
    if s.network_pane() == Some(pane) {
        strip = strip.child(tab_menu::page_trigger(
            panels::network_view::tab(s, p, pane),
            Menu::CenterNetwork(pane),
            s.network_on(pane),
        ));
    }
    for image in s.grid.images.values().filter(|t| t.pane == pane) {
        strip = strip.child(tab_menu::page_trigger(
            image_view::tab(s, p, image),
            Menu::CenterImage(image.id),
            image.active
                && !s.comparison_on(pane)
                && !s.topology_on(pane)
                && s.grid.image_on(pane).is_some(),
        ));
    }
    if s.detail_pane() == Some(pane)
        && let Some(b) = s.grid.detail_tab.clone()
        && let Some(item) = s.list(b.id).inventory.rows.get(&b.key)
    {
        let close = b.clone();
        let detail_id = b.id;
        let sidebar = b.clone();
        strip = strip.child(
            area("center-detail", &item.name, p)
                .role("tab")
                .checked(showing_detail)
                .tab_index(if showing_detail { 0 } else { -1 })
                .on_secondary_press(move |s: &mut Workspace, pos, _| {
                    s.menu = Some((Menu::CenterDetail(detail_id), pos.x, pos.y))
                })
                .h(27.)
                .gap(6.)
                .px(8.)
                .fill(if showing_detail { p.card } else { CLEAR })
                .child(pic(kind_icon(s.list(b.id).current().kind), 13., p.blue))
                .child(
                    label(
                        &item.name,
                        12.,
                        500.,
                        if showing_detail { p.fg } else { p.sub },
                    )
                    .max_w(138.)
                    .help(item.name.clone()),
                )
                .child(
                    tool("side-detail", "Move to right sidebar", &i::SPLIT, p)
                        .size(20., 20.)
                        .on_press(move |s: &mut Workspace| {
                            if s.grid.detail_tab.as_ref() != Some(&sidebar)
                                || s.detail_pane().is_none()
                            {
                                return;
                            }
                            s.open_center_detail(&sidebar);
                            s.grid.detail_tab = None;
                            s.grid.detail_front = false;
                        }),
                )
                .child(
                    tool("center-detail-close", "Close detail", &i::X, p)
                        .size(18., 20.)
                        .on_press(move |s: &mut Workspace| s.close_detail(&close)),
                )
                .on_press(move |s: &mut Workspace| s.open_center_detail(&b)),
        );
    }
    if has_log {
        let item = s.log_desk().item().unwrap();
        strip = stream_tabs(
            s,
            p,
            strip,
            area("center-log", "Logs", p)
                .role("tab")
                .checked(log_front)
                .tab_index(if log_front { 0 } else { -1 })
                .h(27.)
                .w(188.)
                .px(8.)
                .gap(6.)
                .fill(if log_front { p.card } else { CLEAR })
                .child(pic(&i::LOG, 13., p.blue))
                .child(label(&item.name, 11.5, 400., p.fg).grow(1.))
                .child(
                    area("center-log-close", "Close logs", p)
                        .size(16., 22.)
                        .center()
                        .child(pic(&i::X, 11., p.dim))
                        .on_press(|s: &mut Workspace| s.close_logs()),
                )
                .on_press(move |s: &mut Workspace| s.grid.move_logs(Some(pane)))
                .on_secondary_press(|s: &mut Workspace, pos, _| {
                    s.menu = Some((Menu::CenterStream(s.grid.logs), pos.x, pos.y))
                })
                .on_drag(move |s: &mut Workspace, g, _| {
                    let pt = g.window_point();
                    let target = s.target(center, pt, Some(pane));
                    s.drop_target = if g.phase != Phase::Up
                        && !g.cancelled()
                        && g.dx.abs() + g.dy.abs() >= 5.
                    {
                        target
                    } else {
                        None
                    };
                    if g.phase != Phase::Up || g.cancelled() {
                        return;
                    }
                    if pt[1] > center.y + center.h - 55. || g.clicks > 1 {
                        s.grid.move_logs(None)
                    } else if let Some(to) = target {
                        let target = s.drop_pane(to);
                        s.grid.move_logs(Some(target))
                    }
                }),
        )
    }
    // Match ResourceList.css container breakpoints per pane, including
    // narrow children of an otherwise wide window.
    let compact = w <= 300.;
    let size = if compact { 22. } else { 26. };
    let glyph = if compact { 13. } else { 15. };
    let pad = if compact {
        2.
    } else if w <= 400. {
        4.
    } else {
        6.
    };
    let action = |key: &str, name: &str, title: &str, svg: &'static Icon, danger: bool| {
        area(key_in(pane, key), name, p)
            .help(title.to_owned())
            .size(size, size)
            .center()
            .hover_group()
            .hover(if danger {
                p.red.alpha(if p.dark { 0.16 } else { 0.12 })
            } else {
                chrome::hover(p)
            })
            .child(pic(svg, glyph, p.sub).group_color(if danger { p.red } else { p.fg }))
    };
    let mut actions = row()
        .center_y()
        .pl(pad)
        .gap(if compact { 0. } else { 2. })
        .child(
            action(
                "split-v",
                "Open beside in a vertical split",
                "Split Vertical (⌘\\)",
                &i::SPLIT,
                false,
            )
            .on_press(move |s: &mut Workspace| s.split(pane, false)),
        )
        .child(
            action(
                "split-h",
                "Split pane horizontally",
                "Split Horizontal (⌘⇧\\)",
                &i::HSPLIT,
                false,
            )
            .on_press(move |s: &mut Workspace| s.split(pane, true)),
        );
    if s.grid.shows_close(pane) {
        actions = actions.child(
            action("close-pane", "Close pane", "Close Pane", &i::X, true)
                .on_press(move |s: &mut Workspace| s.close_pane(pane)),
        );
    }
    row()
        .key(key_in(pane, "list-tabs"))
        .size(w, 35.)
        .pl(8.)
        .pr(6.)
        .center_y()
        .fill(p.win)
        .on_background_press(move |s: &mut Workspace| s.grid.focus = pane)
        .child(
            row()
                .scroll_x()
                .grow(1.)
                .min_w(0.)
                .shrink()
                .h_full()
                .child(strip),
        )
        .child(if empty {
            el()
        } else {
            el().size(1., size).fill(hair(p))
        })
        .child(actions)
}
pub(super) fn group(s: &Workspace, p: P, node: &Node, b: Bounds, center: Bounds) -> El {
    match node {
        Node::Leaf(pane) => {
            application::guard(s, application::Slot::Pane(*pane), p, b.w, b.h, || {
                let pane = *pane;
                let leaf = &s.grid.leaves[&pane];
                let head = tabs(s, p, pane, b.w, center);
                if s.network_on(pane) {
                    return panels::network_view::embedded(s, p, b.w, b.h, head);
                }
                if detail_visible(s, pane)
                    && let Some(item) = s.inspected().item()
                {
                    return col()
                        .size(b.w, b.h)
                        .clip_rounded(0.)
                        .fill(p.bg)
                        .child(head)
                        .child(
                            fill()
                                .key("center-inspector")
                                .child(detail(s, item, p, b.w)),
                        );
                }
                if s.comparison_on(pane) {
                    return col()
                        .key("workspace-panel")
                        .size(b.w, b.h)
                        .clip_rounded(0.)
                        .fill(p.bg)
                        .child(head)
                        .child(hline(p))
                        .child(panels::selection_view::compare(s, p, b.w));
                }
                if s.topology_on(pane) {
                    return col()
                        .key("workspace-panel")
                        .size(b.w, b.h)
                        .clip_rounded(0.)
                        .fill(p.bg)
                        .child(head)
                        .child(hline(p))
                        .child(panels::graph::graph(&s.panel, p, b.w, (b.h - 36.).max(0.)));
                }
                if let Some(image) = s.grid.image_on(pane) {
                    return col()
                        .key(format!("image-panel-{}", image.id))
                        .size(b.w, b.h)
                        .clip_rounded(0.)
                        .fill(p.bg)
                        .child(head)
                        .child(hline(p))
                        .child(image_view::render(image, p, b.w));
                }
                if s.grid.centered == Some(pane) && s.grid.log_front && s.logging() {
                    return col()
                        .size(b.w, b.h)
                        .clip_rounded(0.)
                        .child(head)
                        .child(dock(
                            s,
                            s.log_desk().item().unwrap(),
                            p,
                            b.w,
                            (b.h - 35.).max(0.),
                            center,
                            true,
                        ));
                }
                if let Some(id) = leaf.active {
                    return table(s, p, b.w, b.h, id, head);
                }
                col()
                    .key(key_in(pane, "empty"))
                    .size(b.w, b.h)
                    .clip_rounded(0.)
                    .fill(p.bg)
                    .child(head)
                    .child(hline(p))
                    .child(
                        fill()
                            .center()
                            .gap(4.)
                            .key(key_in(pane, "focus-empty"))
                            .label("Focus empty pane")
                            .child(label("No tabs open in this pane", 16., 400., p.sub))
                            .child(el().h(4.))
                            .child(label(
                                "Select a resource from the sidebar to open a tab",
                                12.,
                                400.,
                                p.sub,
                            ))
                            .child(label(
                                "Or drag tabs here from other panes",
                                12.,
                                400.,
                                p.dim,
                            ))
                            .on_press(move |s: &mut Workspace| s.grid.focus = pane),
                    )
            })
        }
        Node::Split {
            key,
            horizontal,
            ratio,
            a,
            b: other,
        } => {
            let (id, hor, f) = (*key, *horizontal, *ratio);
            let (first, second) = b.divide(hor, f);
            let length = if hor { b.h } else { b.w };
            let (x, y, w, h) = if hor {
                (0., first.h - 3., b.w, 6.)
            } else {
                (first.w - 3., 0., 6., b.h)
            };
            (if hor { col() } else { row() })
                .size(b.w, b.h)
                .clip_rounded(0.)
                .child(group(s, p, a, first, center))
                .child(group(s, p, other, second, center))
                .child(if hor {
                    hline(p).absolute(0., first.h - 1.)
                } else {
                    vert(p, b.h).absolute(first.w - 1., 0.)
                })
                .child(
                    grip(&format!("divider-{id}"), w, h, p)
                        .absolute(x, y)
                        .on_drag(move |s: &mut Workspace, g, tx| {
                            tx.instant();
                            if g.phase == Phase::Down {
                                g.data = f
                            }
                            let delta = if hor { g.dy } else { g.dx };
                            s.grid.root.resize(id, g.data + delta / length.max(1.));
                        }),
                )
        }
    }
}
pub(super) fn detail_header(s: &Workspace, p: P, w: f32) -> El {
    let active = s.current_bookmark();
    let mut entries = s.grid.pins.clone();
    if let Some(active) = active.as_ref()
        && !entries.contains(active)
    {
        entries.insert(0, active.clone())
    }
    let mut strip = row().gap(4.).h(35.).center_y();
    let state = &s.grid.inspection;
    let mut links = state.pins.clone();
    if let Some(active) = &state.active
        && !links.contains(active)
    {
        links.insert(0, active.clone());
    }
    for (n, link) in links.into_iter().enumerate() {
        let selected = state.active.as_ref() == Some(&link);
        let key = if selected {
            "detail-tab".into()
        } else {
            format!("linked-{n}")
        };
        let close = if selected {
            "close-detail".into()
        } else {
            format!("close-linked-{n}")
        };
        let entry = link.clone();
        strip = strip.child(
            area(key, &link.name, p)
                .h(26.)
                .max_w(161.)
                .px(9.)
                .gap(7.)
                .fill(if selected { p.card } else { CLEAR })
                .box_shadow(tab_shadow(selected, p))
                .child(pic(&i::INFO, 13., p.blue))
                .child(
                    label(&link.name, 12., 500., if selected { p.fg } else { p.sub })
                        .max_w(109.)
                        .help(format!("{} · {}", link.kind, link.name)),
                )
                .child(
                    area(close, "Close detail", p)
                        .size(16., 20.)
                        .center()
                        .child(pic(&i::X, 11., p.dim))
                        .on_press(move |s: &mut Workspace| s.close_link(&entry)),
                )
                .on_press(move |s: &mut Workspace| s.follow_link(link.clone(), false))
                .on_double_press(|s: &mut Workspace| s.grid.inspection.pin()),
        );
    }
    for (n, b) in entries.into_iter().enumerate() {
        let Some(item) = s
            .list(b.id)
            .inventory
            .rows
            .get(&b.key)
            .filter(|i| i.uid == b.uid)
        else {
            continue;
        };
        let selected = active.as_ref() == Some(&b) && s.grid.inspection.active.is_none();
        let key = if selected {
            "detail-tab".into()
        } else {
            format!("pinned-{n}")
        };
        let close = if selected {
            "close-detail".into()
        } else {
            format!("close-pinned-{n}")
        };
        let entry = b.clone();
        strip = strip.child(
            area(key, &item.name, p)
                .h(26.)
                .max_w(161.)
                .px(9.)
                .gap(7.)
                .fill(if selected { p.card } else { CLEAR })
                .box_shadow(tab_shadow(selected, p))
                .child(pic(kind_icon(s.list(b.id).current().kind), 13., p.blue))
                .child(
                    label(&item.name, 12., 500., if selected { p.fg } else { p.sub })
                        .max_w(109.)
                        .help(item.name.clone()),
                )
                .child(
                    area(close, "Close detail", p)
                        .size(16., 20.)
                        .center()
                        .child(pic(&i::X, 11., p.dim))
                        .on_press(move |s: &mut Workspace| s.close_detail(&b)),
                )
                .on_press(move |s: &mut Workspace| {
                    if !selected {
                        s.recall(&entry)
                    }
                })
                .on_double_press(|s: &mut Workspace| s.pin_detail()),
        )
    }
    row()
        .hover_group()
        .w(w)
        .h(35.)
        .center_y()
        .px(8.)
        .child(
            row()
                .h_full()
                .scroll_x()
                .grow(1.)
                .min_w(0.)
                .shrink()
                .child(strip),
        )
        .child(
            if s.grid.inspection.active.is_none()
                && let Some(b) = s.current_bookmark()
            {
                tool("move-detail", "Move to center", &i::SPLIT, p)
                    .group_opacity(0., 1.)
                    .on_press(move |s: &mut Workspace| s.open_center_detail(&b))
            } else {
                el()
            },
        )
        .child(
            tool("collapse", "Collapse inspector", &i::COLLAPSE, p)
                .on_press(|s: &mut Workspace| s.collapsed = true),
        )
}
pub(super) const TAIL: [usize; 6] = [100, 500, 1000, 2000, 5000, 10000];
pub(super) fn limit(n: usize) -> String {
    if n >= 1000 {
        format!("Last {},000", n / 1000)
    } else {
        format!("Last {n}")
    }
}
pub(super) fn menu(s: &Workspace, p: P, kind: Menu, x: f32, y: f32, w: f32, h: f32) -> El {
    let mut entries: Vec<(String, bool)> = vec![];
    match kind {
        Menu::Accounts => return accounts::popup(s, p, w, h),
        Menu::Sidebar(key) => {
            let name = if s.sidebar_pins.contains(key) {
                "Unpin from sidebar"
            } else {
                "Pin to sidebar"
            };
            entries.push((name.into(), false));
        }
        Menu::Bulk(id) => {
            entries = s
                .bulk_menu(id)
                .into_iter()
                .map(|name| (name.into(), false))
                .collect()
        }
        Menu::Cluster(idx) => {
            let current = s
                .desk
                .tabs
                .get(idx)
                .and_then(|t| s.labels.get(&t.cluster))
                .map(String::as_str)
                .unwrap_or("Unassigned");
            entries = vec![
                (format!("Environment · {current}"), false),
                ("Close".into(), false),
                ("Close Others".into(), false),
            ];
            if idx + 1 < s.desk.tabs.len() {
                entries.push(("Close to the Right".into(), false))
            }
            entries.push(("Close All".into(), false));
        }
        Menu::Environment(idx) => {
            let current = s
                .desk
                .tabs
                .get(idx)
                .and_then(|t| s.labels.get(&t.cluster))
                .map(String::as_str)
                .unwrap_or("Unassigned");
            entries = ENVIRONMENTS
                .iter()
                .map(|&name| (name.into(), name == current))
                .collect();
        }
        Menu::Container => {
            for name in s.log_desk().containers() {
                entries.push((name.clone(), name == s.log_desk().tail.container))
            }
        }
        Menu::Limit => {
            for n in TAIL {
                entries.push((limit(n), s.log_desk().tail_lines == n))
            }
        }
        Menu::LogTab => {
            entries = vec![
                (
                    if s.grid.centered.is_some() {
                        "Move to bottom dock"
                    } else {
                        "Move to center"
                    }
                    .into(),
                    false,
                ),
                ("Close".into(), false),
            ]
        }
        Menu::List(_)
        | Menu::CenterDetail(_)
        | Menu::CenterStream(_)
        | Menu::CenterTopology(_)
        | Menu::CenterComparison(_)
        | Menu::CenterNetwork(_)
        | Menu::CenterImage(_) => {
            return tab_menu::popup(s, p, kind, x, y, w, h);
        }
    }
    let bulk = matches!(kind, Menu::Bulk(_));
    let mw = match kind {
        Menu::Bulk(_) => 170.,
        Menu::Container | Menu::Cluster(_) => 225.,
        _ => 176.,
    };
    let x = if bulk { x - mw } else { x };
    let item_height = if bulk { 29.5 } else { 28. };
    let mh = (entries.len() as f32 * item_height + 10.).min(h * 0.7);
    let mut rows = col().w_full();
    for (n, (name, selected)) in entries.into_iter().enumerate() {
        let item = area(format!("option-{n}"), &name, p)
            .w_full()
            .h(item_height);
        let item = if bulk {
            let svg = match name.as_str() {
                "Delete" => &i::BULK_DELETE,
                "Remove Finalizers" => &i::BULK_FINALIZERS,
                "Force Refresh" => &i::BULK_REFRESH,
                "Compare" => &i::BULK_COMPARE,
                _ => &i::RELOAD,
            };
            item.px(10.)
                .gap(8.)
                .hover(p.blue)
                .hover_group()
                .child(
                    el().size(16., 14.)
                        .center()
                        .child(pic(svg, 14., p.sub.alpha(0.8)).group_color(WHITE)),
                )
                .child(label(&name, 13., 400., p.fg).group_color(WHITE))
        } else {
            item.px(9.)
                .gap(7.)
                .child(label(if selected { "✓" } else { "" }, 12., 500., p.blue).w(12.))
                .child(label(&name, 12.5, 400., p.fg))
        };
        rows = rows.child(item.on_press(move |s: &mut Workspace| {
            s.menu = None;
            match kind {
                Menu::Accounts => unreachable!("Cloud accounts has its own menu"),
                Menu::Sidebar(key) => chrome::toggle_pin(s, key),
                Menu::Bulk(id) => s.open_selection(id, &name),
                Menu::Cluster(idx) => {
                    if idx >= s.desk.tabs.len() {
                        return;
                    }
                    match n {
                        0 => s.menu = Some((Menu::Environment(idx), x, y)),
                        1 => s.close(idx),
                        2 => s.close_others(idx),
                        3 if idx + 1 < s.desk.tabs.len() => s.close_right(idx),
                        _ => s.close_all(),
                    }
                }
                Menu::Environment(idx) => {
                    if let Some(t) = s.desk.tabs.get(idx) {
                        if n == 0 {
                            s.labels.remove(&t.cluster);
                        } else {
                            s.labels.insert(t.cluster.clone(), name.clone());
                        }
                    }
                }
                Menu::Container => {
                    if !selected {
                        s.log_mut().tail.container = name.clone();
                        s.restart_logs()
                    }
                }
                Menu::Limit => {
                    if !selected {
                        s.log_mut().tail_lines = TAIL[n];
                        s.restart_logs()
                    }
                }
                Menu::LogTab => {
                    if n == 0 {
                        s.grid.move_logs(if s.grid.centered.is_some() {
                            None
                        } else {
                            Some(s.grid.focus)
                        })
                    } else {
                        s.close_logs()
                    }
                }
                Menu::List(_)
                | Menu::CenterDetail(_)
                | Menu::CenterStream(_)
                | Menu::CenterTopology(_)
                | Menu::CenterComparison(_)
                | Menu::CenterNetwork(_)
                | Menu::CenterImage(_) => unreachable!(),
            }
        }))
    }
    let popup = col()
        .key("popup")
        .role("menu")
        .absolute(x.clamp(5., w - mw - 5.), y.clamp(5., h - mh - 5.))
        .modal(true, |s: &mut Workspace| s.menu = None)
        .size(mw, mh);
    let popup = if bulk {
        popup
            .radius(10.)
            .backdrop_blur(30.)
            .fill(rgb(if p.dark { 0x323235 } else { 0xf6f6f7 }).alpha(0.92))
            .box_shadow(rune::Shadow {
                y: 24.,
                blur: 60.,
                spread: -10.,
                color: Color::BLACK.alpha(if p.dark { 0.7 } else { 0.35 }),
                ..Default::default()
            })
            .box_shadow(rune::Shadow {
                spread: 0.5,
                color: if p.dark {
                    WHITE.alpha(0.12)
                } else {
                    Color::BLACK.alpha(0.15)
                },
                ..Default::default()
            })
    } else {
        popup
            .fill(p.win)
            .border(1., p.line)
            .radius(9.)
            .shadow(6., 22., Color::BLACK.alpha(0.35))
    };
    el().absolute(0., 0.)
        .size(w, h)
        .on_background_press(|s: &mut Workspace| s.menu = None)
        .child(
            popup.padding(5.).child(
                fill()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(rows),
            ),
        )
}

pub(super) fn drop_overlay(to: DropTarget, p: P) -> El {
    let b = to.b;
    let mut overlay = el().absolute(b.x, b.y).size(b.w, b.h);
    for zone in [
        Zone::Top,
        Zone::Bottom,
        Zone::Left,
        Zone::Right,
        Zone::Center,
    ] {
        if to.same && matches!(zone, Zone::Center | Zone::Top) {
            continue;
        }
        let (x, y, w, h) = match zone {
            Zone::Top => (4., 4., b.w - 8., b.h * 0.25 - 6.),
            Zone::Bottom => (4., b.h * 0.75 + 2., b.w - 8., b.h * 0.25 - 6.),
            Zone::Left => (4., 4., b.w * 0.25 - 6., b.h - 8.),
            Zone::Right => (b.w * 0.75 + 2., 4., b.w * 0.25 - 6., b.h - 8.),
            Zone::Center => (4., 4., b.w - 8., b.h - 8.),
        };
        let active = to.zone == zone;
        overlay = overlay.child(
            el().absolute(x, y)
                .size(w.max(0.), h.max(0.))
                .radius(8.)
                .fill(if active {
                    p.blue.alpha(0.16)
                } else {
                    p.fg.alpha(0.05)
                })
                .border(2., if active { p.blue } else { CLEAR }),
        );
    }
    overlay
}
