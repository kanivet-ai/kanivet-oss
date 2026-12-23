use super::*;
use engine::Method;
use manager::{PROVIDERS, Task};
#[path = "picker_drag.rs"]
mod drag;
use serde_json::{Value, json};

pub(super) fn resource_icon(name: &str) -> Option<&'static Icon> {
    Some(match name {
        "clusterrolebindings" => &i::ROW_CLUSTERROLEBINDINGS,
        "clusterroles" => &i::ROW_CLUSTERROLES,
        "configmaps" => &i::ROW_CONFIGMAPS,
        "horizontalpodautoscalers" => &i::ROW_HORIZONTALPODAUTOSCALERS,
        "limitranges" => &i::ROW_LIMITRANGES,
        "namespaces" => &i::ROW_NAMESPACES,
        "nodes" => &i::ROW_NODES,
        "persistentvolumeclaims" => &i::ROW_PERSISTENTVOLUMECLAIMS,
        "persistentvolumes" => &i::ROW_PERSISTENTVOLUMES,
        "priorityclasses" => &i::ROW_PRIORITYCLASSES,
        "resourcequotas" => &i::ROW_RESOURCEQUOTAS,
        "rolebindings" => &i::ROW_ROLEBINDINGS,
        "roles" => &i::ROW_ROLES,
        "secrets" => &i::ROW_SECRETS,
        "serviceaccounts" => &i::ROW_SERVICEACCOUNTS,
        "storageclasses" => &i::ROW_STORAGECLASSES,
        "volumeattachments" => &i::ROW_VOLUMEATTACHMENTS,
        "services" => &i::SVC,
        "endpoints" => &i::ENDPOINT,
        "ingresses" => &i::INGRESS,
        "ingressclasses" => &i::INGRESS_CLASS,
        "gatewayclasses" => &i::GATEWAY_CLASS,
        "gateways" => &i::GATEWAY,
        "httproutes" => &i::HTTP_ROUTE,
        "grpcroutes" => &i::GRPC_ROUTE,
        "networkpolicies" => &i::NET_POLICY,
        "endpointslices" => &i::ENDPOINT_SLICE,
        _ => return kube_icons::registered(name),
    })
}
// Picker vectors from components/icons/index.tsx in the reference frontend.
static GROUP_SAVE: Icon = Icon {
    name: "kanivet-picker-GROUP_SAVE",
    view: 24.,
    body: r#"<g fill="none"><path d="M20 6L9 17l-5-5" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static GROUP_CLOSE: Icon = Icon {
    name: "kanivet-picker-GROUP_CLOSE",
    view: 24.,
    body: r#"<g fill="none"><path d="M18 6L6 18M6 6l12 12" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static GROUP_DELETE: Icon = Icon {
    name: "kanivet-picker-GROUP_DELETE",
    view: 24.,
    body: r#"<g fill="none"><path d="M3 6h18M19 6v14a2 2 0 01-2 2H7a2 2 0 01-2-2V6M8 6V4a2 2 0 012-2h4a2 2 0 012 2v2" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static GROUP_ARROW: Icon = Icon {
    name: "kanivet-picker-GROUP_ARROW",
    view: 24.,
    body: r#"<g fill="none"><path d="M9 18l6-6-6-6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static MOVE_UP: Icon = Icon {
    name: "kanivet-picker-MOVE_UP",
    view: 24.,
    body: r#"<g fill="none"><path d="M12 19V5M12 5l-7 7M12 5l7 7" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static MOVE_DOWN: Icon = Icon {
    name: "kanivet-picker-MOVE_DOWN",
    view: 24.,
    body: r#"<g fill="none"><path d="M12 5v14M12 19l7-7M12 19l-7-7" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static GROUP_FOLDER: Icon = Icon {
    name: "kanivet-picker-GROUP_FOLDER",
    view: 24.,
    body: r#"<g fill="none"><path d="M3 3h7a2 2 0 012 2v14a2 2 0 01-2 2H3a2 2 0 01-2-2V5a2 2 0 012-2zM14 3h7a2 2 0 012 2v14a2 2 0 01-2 2h-7" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></g>"#,
};
static PICKER_SEARCH: Icon = Icon {
    name: "kanivet-picker-PICKER_SEARCH",
    view: 24.,
    body: r#"<g fill="none"><circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="2" /> <path d="M21 21l-4.35-4.35" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></g>"#,
};
pub(super) fn spaces_button(p: P) -> El {
    cloud_card(
        area("picker-spaces", "Spaces", p)
            .h(24.)
            .px(9.)
            .center()
            .child(label("Spaces", 11.5, 500., p.fg)),
        false,
        p,
    )
    .radius(6.)
    .on_press(|s: &mut Workspace| {
        if !s.panel.dirty() && s.panel.pending.is_none() {
            s.close_picker();
            s.open_panel(Page::Spaces);
        }
    })
}
fn btn(key: impl Into<String>, name: &str, p: P) -> El {
    area(key, name, p)
        .h(26.)
        .px(8.)
        .center()
        .fill(p.ctrl)
        .child(label(name, 12., 500., p.fg))
}
fn glyph(key: impl Into<String>, title: &str, svg: &'static Icon, p: P) -> El {
    area(key, title, p)
        .size(22., 22.)
        .center()
        .child(pic(svg, 13., p.sub))
}
fn scroll(key: &str, body: El) -> El {
    fill()
        .key(key.to_string())
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}
pub(super) fn body(s: &Workspace, p: P, w: f32, h: f32, compact: bool) -> El {
    let (x, t, b) = if compact {
        (16., 16., 16.)
    } else {
        (20., 18., 20.)
    };
    let (width, height) = (w - x * 2., h - 52. - t - b);
    let mut body = fill().fill(p.bg).px(x).pt(t).pb(b);
    if s.picker_page == 1 && !s.manager.error.is_empty() {
        body = body.child(
            row()
                .h(32.)
                .w_full()
                .gap(6.)
                .center_y()
                .child(label(&s.manager.error, 12., 500., p.red).grow(1.))
                .child(
                    glyph("dismiss-picker-error", "Dismiss", &i::X, p)
                        .on_press(|s: &mut Workspace| s.manager.error.clear()),
                ),
        )
    }
    if s.picker_page == 1 {
        let content = groups(s, p, width, height, compact.then_some(h));
        return if compact {
            body.child(scroll("group-sections", content))
        } else {
            body.child(content)
        };
    }
    body = body.child(cloud(s, p, width, height));
    if let Some((index, highlight)) = s.manager.role_choice
        && let Some(cluster) = s.manager.results.get(index)
    {
        body = body.child(role_menu(&s.manager, cluster, index, highlight, p));
    }
    body
}

pub(super) fn search_header(input: El, p: P, width: f32) -> El {
    let mut bar = row().w_full().h(56.).center_y().px(18.).gap(12.).child(
        row()
            .h(32.)
            .grow(1.)
            .min_w(0.)
            .pl(11.)
            .pr(10.)
            .gap(8.)
            .center_y()
            .fill(p.ctrl)
            .radius(8.)
            .focus_ring_for("picker-search", 3., 0., p.blue.alpha(0.35))
            .focus_ring_always()
            .child(pic(&PICKER_SEARCH, 15., p.dim))
            .child(input.pt(7.5).no_focus_ring()),
    );
    if width > 600. {
        let mut hints = row().w(208.75).h(16.5).gap(6.).center_y();
        for (key, w, hint) in [
            ("↑↓", 26.59375, "navigate"),
            ("↵", 20.5, "select"),
            ("esc", 27.6484375, "close"),
        ] {
            hints = hints
                .child(
                    el().size(w, 16.)
                        .center()
                        .radius(4.)
                        .fill(p.ctrl)
                        .child(label(key, 10.5, 400., p.sub)),
                )
                .child(label(hint, 11., 400., p.dim));
        }
        bar = bar.child(hints);
    }
    bar
}

pub(super) fn empty(d: &Desk, p: P) -> El {
    let message = if !d.ready {
        if d.backend.is_empty() || d.backend.contains("Starting") {
            "Loading clusters..."
        } else {
            &d.backend
        }
    } else if d.filter.text.is_empty() {
        "No clusters available"
    } else {
        "No matching clusters"
    };
    let mut body = fill().pt(56.).child(
        row()
            .w_full()
            .center()
            .h(19.5)
            .child(label(message, 13., 400., p.sub)),
    );
    if (!d.ready || d.clusters.is_empty()) && message != "Loading clusters..." {
        body = body.child(
            row().w_full().center().child(
                area("reload", "Reload contexts", p)
                    .padding(10.)
                    .child(label("Reload contexts", 13., 500., p.blue))
                    .on_press(|s: &mut Workspace| {
                        if s.desk.ready {
                            s.manage(Task::Contexts, Method::Post, "clusters/refresh", json!({}));
                        } else {
                            s.desk.send(engine::Request::Clusters)
                        }
                    }),
            ),
        );
    }
    body
}

fn provider_icon(provider: &str, active: bool, group: bool, p: P) -> El {
    match provider {
        "aws" => pic(&i::AWS, 16., rgb(0xff9900)),
        "azure" => pic(&i::AZURE, 16., if active { WHITE } else { rgb(0x0078d4) }),
        "gcp" => pic(&i::GCP, 16., WHITE),
        // The shared Kubernetes SVG inherits ClusterSelector's cluster-icon
        // class. It aligns to the top with an eight-point trailing margin.
        _ => el()
            .w_full()
            .h_full()
            .pl(if group { 0. } else { 2. })
            .child(pic(
                if group { &i::GROUP_ITEM } else { &i::KUBE },
                16.,
                p.blue,
            )),
    }
}
fn connection(s: &Workspace, name: &str, p: P) -> El {
    let (color, hint) = match s.connected(name) {
        Some(true) => (p.green, "Connected"),
        Some(false) => {
            let reason = val(s.manager.status(name), "error");
            (
                p.red,
                if reason.is_empty() {
                    "Disconnected"
                } else {
                    reason
                },
            )
        }
        None => (rgb(0x8e8e93), "Status unknown"),
    };
    dot(7., color).help(hint.to_owned())
}
fn chip(value: &str, fg: Color, bg: Color) -> El {
    row()
        .h(16.)
        .px(5.)
        .center_y()
        .fill(bg)
        .radius(4.)
        .child(label(value, 10.5, 400., fg).font(TextStyle::new(10.5, 400.).features("'tnum' 1")))
}

pub(super) fn choice(s: &Workspace, result: &manager::QuickRow, selected: usize, p: P) -> El {
    let name = result.context.as_str();
    let m = &s.manager;
    let active = result.choice == Some(selected);
    let opened = s.desk.tabs.iter().any(|t| t.cluster == name);
    let parsed = m.parse(name);
    let group = m.group_name(name);
    let title = m.caption(name);
    let mut info = col().min_w(0.).grow(1.).gap(2.).child(
        text(title.to_owned())
            .font(TextStyle::new(13., if active { 500. } else { 400. }).lh(16.9))
            .color(if active { WHITE } else { p.fg })
            .w_full()
            .truncate(),
    );
    let mut meta = row().gap(6.).center_y();
    if !group.is_empty() {
        meta = meta.child(label(
            group,
            11.5,
            500.,
            if active { WHITE.alpha(0.8) } else { p.blue },
        ));
    }
    if !parsed.region.is_empty() {
        meta = meta.child(chip(
            parsed.region,
            if active { WHITE } else { p.sub },
            if active { WHITE.alpha(0.2) } else { p.ctrl },
        ));
    }
    info = info.child(meta);
    let mut item = area("choice", name, p)
        .w_full()
        .h(44.)
        .px(10.)
        .gap(10.)
        .radius(8.)
        .hover(CLEAR)
        .fill(if active { p.blue } else { CLEAR })
        .child(
            el().size(28., 28.)
                .center()
                .radius(7.)
                .fill(if active { WHITE.alpha(0.22) } else { p.ctrl })
                .child(provider_icon(parsed.provider, active, false, p)),
        )
        .child(info);
    if title != name {
        item = item.help(name.to_owned());
    }
    if opened {
        item = item.child(
            row()
                .h(16.)
                .px(6.)
                .center_y()
                .radius(5.)
                .fill(if active {
                    WHITE.alpha(0.2)
                } else {
                    p.blue.alpha(0.14)
                })
                .child(label(
                    "opened",
                    10.5,
                    600.,
                    if active { WHITE } else { p.blue },
                )),
        );
    }
    let mut health = row().gap(8.).center_y();
    let Some(n) = result.choice else {
        return item
            .disabled(true)
            .focusable(false)
            .help("Enable this context in Manage Groups")
            .opacity(0.65)
            .child(
                health
                    .child(label("Disabled", 11., 400., p.dim))
                    .child(connection(s, name, p)),
            );
    };
    if let Some(ms) = m.status(name)["responseTimeMs"].as_u64() {
        health = health.child(row().min_w(42.).center_y().child(space()).child(label(
            format!("{ms}ms"),
            11.,
            400.,
            if active { WHITE.alpha(0.75) } else { p.dim },
        )));
    }
    if s.connected(name) == Some(false) {
        item = item.opacity(0.65);
    }
    let context = name.to_owned();
    item.child(health.child(connection(s, name, p)))
        .on_pointer_move(move |s: &mut Workspace, point| {
            if s.manager.accepts_pointer(point.x, point.y) {
                s.highlight = n;
            }
        })
        .on_press(move |s: &mut Workspace| {
            if s.desk.picker == Some(Picker::Cluster)
                && s.picker_page == 0
                && s.desk.clusters.contains(&context)
            {
                s.choose(&context);
            }
        })
}

fn new_group_form(m: &manager::Manager, p: P) -> El {
    cloud_card(col().w_full().h(82.).px(12.).py(10.).gap(10.), false, p)
        .radius(10.)
        .child(
            field(&m.name, "group-name", "Group name", p, 28.)
                .pt(6.)
                .focus_ring_for("group-name", 3., 0., p.blue.alpha(0.35))
                .focus_ring_always()
                .w_full()
                .px(9.)
                .fill(p.ctrl)
                .radius(7.)
                .on_edit(|s: &mut Workspace| &mut s.manager.name)
                .on_mount_any(|tx| tx.focus("group-name", false))
                .on_submit(|s: &mut Workspace, _| s.save_group()),
        )
        .child(
            row()
                .w_full()
                .h(24.)
                .gap(8.)
                .child(
                    area("save-group", "Save group", p)
                        .help("Save group")
                        .size(31., 24.)
                        .center()
                        .fill(p.blue)
                        .child(pic(&GROUP_SAVE, 13., WHITE))
                        .on_press(Workspace::save_group),
                )
                .child(
                    area("cancel-group", "Cancel", p)
                        .help("Cancel")
                        .size(31., 24.)
                        .center()
                        .box_shadow(rune::Shadow {
                            spread: 0.5,
                            color: if p.dark {
                                WHITE.alpha(0.14)
                            } else {
                                Color::BLACK.alpha(0.13)
                            },
                            ..Default::default()
                        })
                        .child(pic(&GROUP_CLOSE, 13., p.fg))
                        .on_press(Workspace::cancel_group_name),
                ),
        )
}

fn groups(s: &Workspace, p: P, width: f32, height: f32, compact_viewport: Option<f32>) -> El {
    // The cards use translucent theme colors on multiple backgrounds,
    // including the hovered row and the text field under its focus ring.
    let p = P {
        hover: if p.dark {
            WHITE.alpha(0.055)
        } else {
            Color::BLACK.alpha(0.045)
        },
        line: if p.dark {
            WHITE.alpha(0.075)
        } else {
            Color::BLACK.alpha(0.07)
        },
        ctrl: rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 }),
        sub: (if p.dark { rgb(0xebebf5) } else { rgb(0x3c3c43) }).alpha(0.62),
        dim: if p.dark {
            rgb(0xebebf5).alpha(0.34)
        } else {
            rgb(0x3c3c43).alpha(0.36)
        },
        ..p
    };
    let m = &s.manager;
    let opened = |name: &str| s.desk.tabs.iter().any(|t| t.cluster == name);
    let mut left = col().w_full().gap(8.).pr(4.);
    let mut group_list_height = 0.;
    let rows_height = |names: &[&str]| {
        // The metadata line disappears while ClusterItem is showing the editor.
        let editing = m
            .alias
            .as_deref()
            .is_some_and(|alias| names.contains(&alias));
        49. * names.len() as f32 - 1. - if editing { 16. } else { 0. }
    };
    let mut assigned = std::collections::BTreeMap::<u64, Vec<&str>>::new();
    for context in &s.desk.clusters {
        assigned.entry(m.group(context)).or_default().push(context);
    }
    if let Some(name) = &m.assign {
        group_list_height += 38.;
        left = left.child(
            row()
                .w_full()
                .h(30.)
                .center_y()
                .child(
                    label(
                        format!("Move {} to a group", m.caption(name)),
                        12.,
                        500.,
                        p.blue,
                    )
                    .grow(1.),
                )
                .child(
                    btn("cancel-move", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.manager.assign = None),
                ),
        );
    }
    for (index, g) in m.groups.iter().enumerate() {
        let id = g["id"].as_u64().unwrap_or_default();
        let name = val(g, "name").to_owned();
        let mut members = assigned.remove(&id).unwrap_or_default();
        members.sort_by_key(|name| !opened(name));
        let open = m
            .group_expansion
            .get(&id)
            .copied()
            .unwrap_or(!members.is_empty());
        group_list_height += 36. + 8.;
        if open {
            group_list_height += 11.
                + if members.is_empty() {
                    52.
                } else {
                    rows_height(&members)
                };
        }
        let order = |up: bool| {
            let (action, title, svg, target) = if up {
                ("up", "Move up", &MOVE_UP, index.checked_sub(1))
            } else {
                (
                    "down",
                    "Move down",
                    &MOVE_DOWN,
                    (index + 1 < m.groups.len()).then_some(index + 1),
                )
            };
            let button = area(format!("{action}-{id}"), title, p)
                .help(title)
                .size(20., 20.)
                .center()
                .child(pic(svg, 10., p.dim));
            if let Some(to) = target {
                button.on_press(move |s: &mut Workspace| s.move_group(index, to))
            } else {
                button
                    .disabled(true)
                    .opacity(0.3)
                    .focusable(false)
                    .hover(CLEAR)
                    .press(CLEAR)
            }
        };
        let action = |button: El| row().pl(2.).child(button);
        let mut header = row()
            .w_full()
            .h(36.)
            .px(8.)
            .gap(6.)
            .center_y()
            .hover_group()
            .hover(p.hover)
            .child(row().pr(2.).child(order(true)).child(order(false)));
        let chevron =
            el().w(18.)
                .center()
                .child(pic(if open { &i::DOWN } else { &GROUP_ARROW }, 12., p.dim));
        let count = el()
            .min_w(18.)
            .h(18.)
            .px(6.)
            .radius(5.)
            .fill(p.ctrl)
            .center()
            .child(
                label(members.len().to_string(), 11., 600., p.sub).key(format!("group-count-{id}")),
            );
        if m.edit == Some(id) {
            // Save when focus leaves the editor, except on its own action buttons.
            header = header.child(
                row()
                    .grow(1.)
                    .min_w(0.)
                    .gap(6.)
                    .center_y()
                    .key(format!("editing-group-{id}"))
                    .child(chevron)
                    .child(row().pr(12.).child(pic(&GROUP_FOLDER, 15., p.blue)))
                    .child(
                        field(&m.name, "group-name", "Group name", p, 24.)
                            .font(TextStyle::new(12.5, 500.))
                            .focus_ring_for("group-name", 3., 0., p.blue.alpha(0.35))
                            .focus_ring_always()
                            .w(200.)
                            .min_w(0.)
                            .max_w(200.)
                            .px(8.)
                            .fill(p.ctrl)
                            .radius(6.)
                            .on_focus_change(
                                move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
                                    if !focused
                                        && !matches!(
                                            tx.focused(),
                                            Some("save-group" | "cancel-group")
                                        )
                                        && s.manager.edit == Some(id)
                                    {
                                        s.save_group()
                                    }
                                },
                            )
                            .on_mount_any(|tx| tx.focus("group-name", false))
                            .on_key_preview(|s: &mut Workspace, e, _| {
                                if e.key == Key::Escape {
                                    s.cancel_group_name();
                                    true
                                } else {
                                    false
                                }
                            })
                            .on_edit(|s: &mut Workspace| &mut s.manager.name)
                            .on_submit(|s: &mut Workspace, _| s.save_group()),
                    )
                    .child(space())
                    .child(count)
                    .child(action(
                        glyph("save-group", "Save group", &GROUP_SAVE, p)
                            .on_press(Workspace::save_group),
                    ))
                    .child(action(
                        glyph("cancel-group", "Cancel", &GROUP_CLOSE, p)
                            .on_press(Workspace::cancel_group_name),
                    )),
            )
        } else {
            header = header.child(
                area(format!("group-{id}"), &name, p)
                    .grow(1.)
                    .min_w(0.)
                    .h(30.)
                    .gap(6.)
                    .hover(CLEAR)
                    .expanded(open)
                    .child(chevron)
                    .child(pic(&GROUP_FOLDER, 15., p.blue))
                    .child(
                        row()
                            .pl(12.)
                            .min_w(0.)
                            .grow(1.)
                            .child(label(&name, 13., 500., p.fg).help("Double-click to edit")),
                    )
                    .child(count)
                    .on_press(move |s: &mut Workspace| {
                        s.manager.group_expansion.insert(id, !open);
                    })
                    .on_double_press(move |s: &mut Workspace| s.edit_group(id)),
            )
        }
        if let Some(n) = &m.assign {
            let n = n.clone();
            header = header.child(
                btn(format!("move-to-{id}"), "Move here", p)
                    .on_press(move |s: &mut Workspace| s.assign_group(&n, id)),
            );
        } else if m.remove == Some(id) {
            header = header
                .child(btn("confirm-delete-group", "Delete group", p).on_press(
                    move |s: &mut Workspace| {
                        s.group_change(Method::Delete, &format!("cluster-groups/{id}"), Value::Null)
                    },
                ))
                .child(
                    btn("keep-group", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.manager.remove = None),
                );
        } else if m.edit != Some(id) {
            header = header
                .child(action(
                    glyph(format!("rename-{id}"), "Edit group name", &i::GROUP_EDIT, p)
                        .group_opacity(0., 1.)
                        .on_press(move |s: &mut Workspace| s.edit_group(id)),
                ))
                .child(action(
                    glyph(format!("delete-{id}"), "Delete group", &GROUP_DELETE, p)
                        .group_opacity(0., 1.)
                        .on_press(move |s: &mut Workspace| s.manager.remove = Some(id)),
                ));
        }
        let mut group = cloud_card(
            col()
                .key(format!("drop-group-{id}"))
                .w_full()
                .clip_rounded(10.)
                .child(header),
            false,
            p,
        )
        .radius(10.);
        if open {
            group = group.child(hline(p));
            let mut rows = col().w_full().pt(4.).pb(6.).px(6.).gap(1.);
            if members.is_empty() {
                rows = rows.child(
                    col().w_full().padding(2.).child(
                        row()
                            .key(format!("group-placeholder-{id}"))
                            .h(48.)
                            .w_full()
                            .center()
                            .radius(8.)
                            .border(
                                1.,
                                if p.dark {
                                    WHITE.alpha(0.14)
                                } else {
                                    Color::BLACK.alpha(0.13)
                                },
                            )
                            .border_dash(3., 2.)
                            .child(
                                label("Drag clusters here", 12., 400., p.dim)
                                    .key(format!("group-drop-hint-{id}")),
                            ),
                    ),
                );
            }
            for n in members {
                rows = rows.child(member(s, n, true, p));
            }
            group = group.child(rows);
        }
        left = left.child(drag::target(group, m, id, p));
    }
    let mut free = col().w_full().gap(1.).px(6.).pt(8.).pb(6.);
    let query = m.search.text.to_lowercase();
    // Unassigned contexts and any assignment still pointing at a deleted
    // group remain visible while the two list requests finish independently.
    let mut available = assigned
        .into_values()
        .flatten()
        .filter(|n| {
            query.is_empty()
                || n.to_lowercase().contains(&query)
                || val(&m.aliases, n).to_lowercase().contains(&query)
        })
        .collect::<Vec<_>>();
    available.sort_by_cached_key(|n| (!opened(n), m.sort_name(n).to_lowercase()));
    let count = available.len();
    let available_height = if count == 0 {
        99.5
    } else {
        rows_height(&available)
    };
    if count == 0 {
        let msg = if m
            .pending
            .values()
            .any(|v| matches!(v, Task::Metadata | Task::Contexts))
        {
            "Discovering clusters..."
        } else if query.is_empty() {
            "All clusters are assigned"
        } else {
            "No matching clusters"
        };
        free = free.child(
            row()
                .h(99.5)
                .w_full()
                .center()
                .child(label(msg, 13., 400., p.sub).key("group-empty")),
        );
    }
    for n in available {
        free = free.child(member(s, n, false, p));
    }
    // ClusterSelector.css stacks the two sections at 900px. Keep the
    // creation form and search field fixed above their own scrolling lists.
    let creating = m.edit == Some(0);
    let header_height = 38. + if creating { 92. } else { 0. };
    let (container, assigned_width, assigned_height, free_width, free_height) =
        if let Some(viewport) = compact_viewport {
            let group_list = group_list_height.min(viewport * 0.4);
            let section = (header_height + group_list)
                .min(viewport * 0.5)
                .max(header_height);
            let available = (81. + 14. + available_height).min(viewport * 0.5).max(250.);
            (col().w_full(), width, section, width, available)
        } else {
            (
                row().w_full().grow(1.).min_h(0.).shrink(),
                width - 440.,
                height,
                420.,
                height,
            )
        };
    let mut assigned_panel = col().w(assigned_width).h(assigned_height).child(
        row()
            .w_full()
            .h(38.)
            .pb(16.)
            .px(4.)
            .center_y()
            .child(
                label("Cluster groups", 11.5, 600., p.sub)
                    .font(TextStyle::new(11.5, 600.).tracking(0.115)),
            )
            .child(space())
            .child(
                glyph("new-group", "Create new group", &i::NEW_GROUP, p).on_press(
                    |s: &mut Workspace| {
                        if s.manager.edit != Some(0) {
                            s.edit_group(0)
                        }
                    },
                ),
            ),
    );
    if creating {
        assigned_panel = assigned_panel
            .child(new_group_form(m, p))
            .child(el().h(10.));
    }
    let refreshing = m
        .pending
        .values()
        .any(|v| matches!(v, Task::Metadata | Task::Contexts));
    let available_panel = cloud_card(
        col().key("drop-group-0").w(free_width).h(free_height),
        false,
        p,
    )
    .radius(10.)
    .child(
        row()
            .h(42.)
            .w_full()
            .center_y()
            .pl(14.)
            .pr(12.)
            .gap(8.)
            .child(
                label("Available clusters", 11.5, 600., p.sub)
                    .font(TextStyle::new(11.5, 600.).tracking(0.115)),
            )
            .child(
                el().center()
                    .radius(5.)
                    .h(18.)
                    .min_w(18.)
                    .px(6.)
                    .fill(p.ctrl)
                    .child(label(count.to_string(), 11., 600., p.sub).key("available-count")),
            )
            .child(space())
            .child(
                glyph("reload-groups", "Refresh kubeconfigs", &i::RELOAD, p)
                    .disabled(refreshing)
                    .on_press(|s: &mut Workspace| {
                        s.manage(Task::Contexts, Method::Post, "clusters/refresh", json!({}))
                    }),
            ),
    )
    .child(hline(p))
    .child(
        col().w_full().px(12.).pt(10.).child(
            field(&m.search, "group-search", "Search clusters...", p, 28.)
                .pt(6.)
                .w_full()
                .px(9.)
                .fill(p.ctrl)
                .radius(7.)
                .focus_ring_for("group-search", 3., 0., p.blue.alpha(0.35))
                .focus_ring_always()
                .on_edit(|s: &mut Workspace| &mut s.manager.search),
        ),
    )
    .child(scroll("available", free).max_h((free_height - 81.).max(0.)));
    container
        .gap(20.)
        .child(assigned_panel.child(scroll("group-list", left)))
        .child(drag::target(available_panel, m, 0, p))
}

fn member_status(s: &Workspace, name: &str, opened: bool, p: P) -> El {
    let m = &s.manager;
    let disabled = m.context_disabled(name);
    let status = m.status(name);
    let (title, action) = if disabled {
        ("Enable context", "Enable")
    } else {
        ("Disable context and close its tab", "Disable")
    };
    let context = name.to_owned();
    let toggle = area(format!("context-toggle-{name}"), title, p)
        .help(title.to_owned())
        .h(22.)
        .hover(CLEAR)
        .hover_group()
        .disabled(m.context_busy(name))
        .child(label(action, 11., 400., p.fg).group_opacity(0.75, 1.))
        .on_press(move |s: &mut Workspace| s.set_context_disabled(&context, !disabled));
    let mut group = row().center_y().gap(8.).pr(10.).child(toggle);
    if opened {
        group = group.child(dot(6., p.blue).help("Cluster is open in a tab"));
    }
    group = group.child(connection(s, name, p));
    let message = match (disabled, val(status, "errorCode")) {
        (true, _) => Some("Disabled".to_string()),
        (_, "login_required") => Some("Sign in".to_string()),
        (_, "login_failed") => Some("Auth failed".to_string()),
        _ => status["responseTimeMs"]
            .as_u64()
            .map(|ms| format!("{ms}ms")),
    };
    if let Some(message) = message {
        let mut caption = label(message, 11., 400., p.dim).key(format!("context-status-{name}"));
        let error = val(status, "error");
        if !error.is_empty() && !disabled {
            caption = caption.help(error.to_owned());
        }
        group = group.child(row().min_w(42.).center_y().child(space()).child(caption));
    }
    group
}

fn member(s: &Workspace, name: &str, grouped: bool, p: P) -> El {
    let m = &s.manager;
    let n = name.to_owned();
    let (provider, region) = m.member_metadata(name);
    // ClusterSelectorModal does not pass activeCluster. Open tabs have a
    // separate indicator, including the tab behind the picker.
    let opened = s.desk.tabs.iter().any(|t| t.cluster == name);
    let cloud_icon = PROVIDERS.contains(&provider);
    let icon_pad = if cloud_icon { 10. } else { 8. };
    let icon_gap = if cloud_icon { 8. } else { 10. };
    let editing = m.alias.as_deref() == Some(name);
    let provider_tile = col().w(20.).h(if editing { 20. } else { 36. }).child(
        el().size(20., 20.)
            .center()
            .child(provider_icon(provider, false, true, p)),
    );
    if editing {
        return row()
            .key(format!("editing-alias-{name}"))
            .w_full()
            .hover_group()
            .opacity(if s.connected(name) == Some(false) {
                0.65
            } else {
                1.
            })
            .h(32.)
            .radius(6.)
            .hover(p.hover)
            .pl(icon_pad)
            .gap(4.)
            .center_y()
            .child(row().pr(icon_gap - 4.).child(provider_tile))
            .child(
                field(&m.alias_text, "alias", "Cluster alias", p, 15.)
                    .font(TextStyle::new(12.5, 400.))
                    .focus_ring_for("alias", 3., 0., p.blue.alpha(0.35))
                    .focus_ring_always()
                    .w(200.)
                    .min_w(0.)
                    .max_w(200.)
                    .px(7.)
                    .fill(p.ctrl)
                    .radius(6.)
                    .on_key_preview(|s: &mut Workspace, e, _| {
                        if e.key == Key::Escape {
                            s.cancel_alias();
                            true
                        } else {
                            false
                        }
                    })
                    .on_edit(|s: &mut Workspace| &mut s.manager.alias_text)
                    .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
                        if !focused
                            && !matches!(tx.focused(), Some("save-alias" | "cancel-alias"))
                            && s.manager.alias.as_ref() == Some(&n)
                        {
                            s.save_alias()
                        }
                    })
                    .on_mount_any(|tx| tx.focus("alias", false))
                    .on_submit(|s: &mut Workspace, _| s.save_alias()),
            )
            .child(
                glyph("save-alias", "Save alias", &GROUP_SAVE, p).on_press(Workspace::save_alias),
            )
            .child(
                glyph("cancel-alias", "Cancel", &GROUP_CLOSE, p).on_press(Workspace::cancel_alias),
            )
            .child(space())
            .child(member_status(s, name, opened, p));
    }
    let mut meta = row().gap(6.).center_y().h(16.).w_full().clip_x();
    if let Some(path) = m.kubeconfigs.get(name).filter(|v| !v.is_empty()) {
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let short = file
            .strip_prefix("config.")
            .or_else(|| file.strip_prefix("config"))
            .filter(|v| !v.is_empty())
            .unwrap_or(file);
        meta = meta.child(
            label(short, 10.5, 400., p.dim)
                .key(format!("context-config-{name}"))
                .help(path.clone())
                .font(TextStyle::new(10.5, 400.).mono())
                .max_w(120.)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    }
    let badge = match provider {
        "aws" => name
            .strip_prefix("arn:aws:eks:")
            .and_then(|v| v.split(':').nth(1))
            .unwrap_or("AWS"),
        "azure" => "Azure",
        "gcp" => "GCP",
        _ => "",
    };
    if !badge.is_empty() {
        meta = meta.child(
            row()
                .h(16.)
                .px(5.)
                .center_y()
                .fill(p.ctrl)
                .radius(4.)
                .child(label(badge, 10.5, 500., p.sub).key(format!("context-provider-{name}"))),
        );
    }
    if !region.is_empty() {
        meta = meta.child(chip(region, p.sub, p.ctrl).key(format!("context-region-{name}")));
    }
    let title_context = n.clone();
    let display = m.member_name(name);
    let hint = if m.member_has_alias(name) {
        format!("{name}\nAlias: {display}")
    } else {
        name.to_owned()
    };
    let desc = col()
        .grow(1.)
        .min_w(0.)
        .h(36.)
        .gap(2.)
        .child(
            drag::source(text(display.clone()), m, name)
                .key(format!("cluster-name-{name}"))
                .label(display)
                .help(hint)
                .focusable(true)
                .on_focus_change(|s: &mut Workspace, focused, _| {
                    if !focused {
                        s.cancel_cluster_click()
                    }
                })
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    s.cluster_name_press(&title_context, tx)
                })
                .font(TextStyle::new(13., if opened { 500. } else { 400. }).lh(18.))
                .w_full()
                .truncate()
                .color(p.fg),
        )
        .child(meta);
    let edit = n.clone();
    let mov = n.clone();
    let alias_control = |key: String, title: &str, icon: &'static Icon| {
        // Alias buttons share the top line with the name, leaving the full
        // height of the right-hand status column available for its controls.
        area(key, title, p)
            .help(title.to_owned())
            .size(18., 18.)
            .center()
            .radius(4.)
            .group_opacity(0., 1.)
            .child(pic(icon, 11., p.dim))
    };
    let mut r = row()
        .h(48.)
        .w_full()
        .center_y()
        .radius(6.)
        .hover_group()
        .hover(p.hover)
        .opacity(if m.group_drag.source.as_deref() == Some(name) {
            0.5
        } else if s.connected(name) == Some(false) {
            0.65
        } else {
            1.
        })
        .child(
            drag::source(area(format!("open-{name}"), name, p), m, name)
                .disabled(m.context_disabled(name))
                .h(48.)
                .grow(1.)
                .min_w(0.)
                .pl(icon_pad)
                .gap(icon_gap)
                .hover(CLEAR)
                .help(name.to_owned())
                .child(provider_tile)
                .child(desc)
                .on_press(move |s: &mut Workspace| s.open_member(&n)),
        )
        .child(
            col().h(36.).pl(2.).child(
                alias_control(
                    format!("alias-{name}"),
                    "Edit cluster alias",
                    &i::GROUP_EDIT,
                )
                .on_press(move |s: &mut Workspace| s.edit_alias(&edit)),
            ),
        );
    if m.member_has_alias(name) {
        let reset = name.to_owned();
        r = r.child(
            col().h(36.).pl(2.).child(
                alias_control(
                    format!("reset-alias-{name}"),
                    "Reset to original name",
                    &i::RELOAD,
                )
                .on_press(move |s: &mut Workspace| {
                    s.group_change(
                        Method::Delete,
                        &format!("cluster-aliases/{}", engine::enc(&reset)),
                        Value::Null,
                    );
                }),
            ),
        );
    }
    r = r.child(member_status(s, name, opened, p));
    if grouped {
        let n = name.to_owned();
        r = r.child(
            row().pr(4.).child(
                area(format!("unassign-{name}"), "Remove from group", p)
                    .size(22., 22.)
                    .center()
                    .help("Remove from group")
                    .child(pic(&GROUP_CLOSE, 13., p.dim))
                    .on_press(move |s: &mut Workspace| s.assign_group(&n, 0)),
            ),
        )
    }
    r.child(drag::source(
        area(format!("assign-{name}"), "Move to group", p)
            .help("Move to group")
            .size(22., 48.)
            .pl(2.)
            .pr(4.)
            .center()
            .child(pic(&i::GROUP_DRAG, 12., p.dim))
            .group_opacity(0., 0.8)
            .on_press(move |s: &mut Workspace| s.manager.assign = Some(mov.clone())),
        m,
        name,
    ))
}

fn title(name: &str, svg: &'static Icon, p: P) -> El {
    row()
        .w_full()
        .h(24.)
        .center_y()
        .gap(6.)
        .pl(2.)
        .child(pic(svg, 13., p.dim))
        .child(label(name, 11.5, 600., p.sub))
}
fn check(on: bool, p: P) -> El {
    cloud_check(on, false, p)
}
fn cloud_check(on: bool, partial: bool, p: P) -> El {
    let ink = if p.dark { p.win } else { WHITE };
    let mark = if partial {
        el().size(8., 2.).fill(ink)
    } else {
        label(if on { "✓" } else { "" }, 12., 700., ink)
    };
    el().size(14., 14.)
        .radius(3.)
        .border(1., if on || partial { p.blue } else { p.dim })
        .fill(if on || partial { p.blue } else { CLEAR })
        .center()
        .child(mark)
}
pub(super) fn cloud_card(item: El, selected: bool, p: P) -> El {
    let edge = if selected {
        p.blue.alpha(0.5)
    } else if p.dark {
        WHITE.alpha(0.14)
    } else {
        Color::BLACK.alpha(0.13)
    };
    let item = if selected {
        let selection = p.blue.alpha(if p.dark { 0.18 } else { 0.12 });
        // Hover is an overlay in Rune. Reapplying the translucent fill
        // would darken only the most recently clicked selection.
        item.fill(selection).hover(CLEAR)
    } else {
        item.fill(p.card)
            .shadow(1., 3., Color::BLACK.alpha(if p.dark { 0.30 } else { 0.05 }))
    };
    item.radius(7.).box_shadow(rune::Shadow {
        spread: 0.5,
        color: edge,
        ..Default::default()
    })
}
// Radix icons used by CloudDiscovery.tsx, covered by parity/LICENSE-Radix.
static BOOKMARK: Icon = Icon {
    name: "kanivet-cloud-BOOKMARK",
    view: 15.0,
    body: r###"<g fill="none"><path d="M3 2.5C3 2.22386 3.22386 2 3.5 2H11.5C11.7761 2 12 2.22386 12 2.5V13.5C12 13.6818 11.9014 13.8492 11.7424 13.9373C11.5834 14.0254 11.3891 14.0203 11.235 13.924L7.5 11.5896L3.765 13.924C3.61087 14.0203 3.41659 14.0254 3.25762 13.9373C3.09864 13.8492 3 13.6818 3 13.5V2.5ZM4 3V12.5979L6.97 10.7416C7.29427 10.539 7.70573 10.539 8.03 10.7416L11 12.5979V3H4Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
pub(super) static PENCIL: Icon = Icon {
    name: "kanivet-cloud-PENCIL",
    view: 15.0,
    body: r###"<g fill="none"><path d="M11.8536 1.14645C11.6583 0.951184 11.3417 0.951184 11.1465 1.14645L3.71455 8.57836C3.62459 8.66832 3.55263 8.77461 3.50251 8.89155L2.04044 12.303C1.9599 12.491 2.00189 12.709 2.14646 12.8536C2.29103 12.9981 2.50905 13.0401 2.69697 12.9596L6.10847 11.4975C6.2254 11.4474 6.3317 11.3754 6.42166 11.2855L13.8536 3.85355C14.0488 3.65829 14.0488 3.34171 13.8536 3.14645L11.8536 1.14645ZM4.42166 9.28547L11.5 2.20711L12.7929 3.5L5.71455 10.5784L4.21924 11.2192L3.78081 10.7808L4.42166 9.28547Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
static CHECK: Icon = Icon {
    name: "kanivet-cloud-CHECK",
    view: 15.0,
    body: r###"<g fill="none"><path d="M11.4669 3.72684C11.7558 3.91574 11.8369 4.30308 11.648 4.59198L7.39799 11.092C7.29783 11.2452 7.13556 11.3467 6.95402 11.3699C6.77247 11.3931 6.58989 11.3355 6.45446 11.2124L3.70446 8.71241C3.44905 8.48022 3.43023 8.08494 3.66242 7.82953C3.89461 7.57412 4.28989 7.55529 4.5453 7.78749L6.75292 9.79441L10.6018 3.90792C10.7907 3.61902 11.178 3.53795 11.4669 3.72684Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
static CHECK_CIRCLED: Icon = Icon {
    name: "kanivet-cloud-CHECK_CIRCLED",
    view: 15.0,
    body: r###"<g fill="none"><path d="M7.49991 0.877045C3.84222 0.877045 0.877075 3.84219 0.877075 7.49988C0.877075 11.1575 3.84222 14.1227 7.49991 14.1227C11.1576 14.1227 14.1227 11.1575 14.1227 7.49988C14.1227 3.84219 11.1576 0.877045 7.49991 0.877045ZM1.82708 7.49988C1.82708 4.36686 4.36689 1.82704 7.49991 1.82704C10.6329 1.82704 13.1727 4.36686 13.1727 7.49988C13.1727 10.6329 10.6329 13.1727 7.49991 13.1727C4.36689 13.1727 1.82708 10.6329 1.82708 7.49988ZM10.1589 5.53774C10.3178 5.31191 10.2636 5.00001 10.0378 4.84109C9.81194 4.68217 9.50004 4.73642 9.34112 4.96225L6.51977 8.97154L5.35681 7.78706C5.16334 7.59002 4.84677 7.58711 4.64973 7.78058C4.45268 7.97404 4.44978 8.29061 4.64325 8.48765L6.22658 10.1003C6.33054 10.2062 6.47617 10.2604 6.62407 10.2483C6.77197 10.2363 6.90686 10.1591 6.99226 10.0377L10.1589 5.53774Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};

fn cloud_badge(name: &str, success: bool, p: P) -> El {
    let (fg, bg) = match (success, p.dark) {
        (true, true) => (p.green, p.green.alpha(0.16)),
        (true, false) => (rgb(0x248a3d), p.green.alpha(0.14)),
        (false, _) => (p.blue, p.blue.alpha(if p.dark { 0.18 } else { 0.12 })),
    };
    row()
        .h(16.)
        .px(6.)
        .radius(5.)
        .center()
        .fill(bg)
        .child(label(name, 10., 600., fg))
}
fn cloud_hint(message: &str, p: P) -> El {
    let hint = text(message.to_owned())
        .wrap()
        .align(rune::Align::Center)
        .font(TextStyle::new(12.5, 400.).lh(18.75))
        .color(p.dim)
        .w_full()
        .padding(14.);
    if let Some(start) = message.find("aws configure sso") {
        hint.spans(vec![
            rune::Span::new(start, start + "aws configure sso".len()).mono(),
        ])
    } else {
        hint
    }
}
fn aws_profile(name: &str, region: &str, sso: bool, p: P) -> El {
    let mut profile = col()
        .min_w(0.)
        .grow(1.)
        .gap(3.)
        .child(label(name, 12.5, 500., p.fg).font(TextStyle::new(12.5, 500.).lh(18.75)));
    if sso || !region.is_empty() {
        let mut meta = row().w_full().h(16.5).center_y().gap(6.);
        if sso {
            meta = meta.child(cloud_badge("SSO", false, p))
        }
        if !region.is_empty() {
            meta = meta.child(mono(region, 11., 400., p.dim))
        }
        profile = profile.child(meta);
    }
    profile
}
fn provider_identity(m: &manager::Manager, p: P) -> El {
    let auth = &m.auth[PROVIDERS[m.provider]];
    let cli = if m.provider == 1 {
        "gcloud"
    } else {
        "Azure CLI"
    };
    let name = auth["cliName"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(cli);
    let signed = auth["signedIn"] == true;
    let installed = auth["cliInstalled"] == true;
    let (state, tint) = match val(auth, "state") {
        "active" => ("Signed in".into(), p.green),
        "expired" => ("Sign-in expired".into(), p.orange),
        "signed_out" => ("Not signed in".into(), p.orange),
        "unavailable" => (format!("{name} not installed"), p.dim),
        _ => ("Checking sign-in…".into(), p.dim),
    };
    let identity = val(auth, "identity");
    let detail = val(auth, "detail");
    let (headline, subtitle) = if identity.is_empty() {
        (
            state,
            if detail.is_empty() {
                val(auth, "error")
            } else {
                detail
            }
            .to_owned(),
        )
    } else {
        (
            identity.to_owned(),
            if detail.is_empty() {
                state
            } else {
                format!("{state} · {detail}")
            },
        )
    };
    let mut lines = col()
        .min_w(0.)
        .grow(1.)
        .gap(2.)
        .child(label(&headline, 12.5, 600., p.fg).font(TextStyle::new(12.5, 600.).lh(18.75)));
    if subtitle.is_empty() {
        lines = lines.child(el().h(0.))
    } else {
        lines = lines.child(label(&subtitle, 11.5, 400., p.sub).h(17.25).help(subtitle))
    }
    let mut status = row()
        .w_full()
        .center_y()
        .gap(9.)
        .px(10.)
        .py(8.)
        .fill(p.card)
        .radius(6.)
        .child(dot(8., tint))
        .child(lines);
    if installed {
        let caption = if m.job.is_some() {
            "Waiting…".to_owned()
        } else if signed {
            "Switch account".to_owned()
        } else {
            format!("Sign in with {cli}")
        };
        let action = area("provider-login", &caption, p)
            .h(24.)
            .px(9.)
            .center()
            .fill(if signed { p.ctrl } else { p.blue })
            .child(label(
                &caption,
                11.5,
                500.,
                if signed { p.fg } else { WHITE },
            ));
        status = status.child(if m.busy() {
            action.opacity(0.5).focusable(false)
        } else {
            action.on_press(|s: &mut Workspace| s.sign_in(None))
        });
    }
    let mut identity = col().w_full().gap(8.).child(status);
    let hint = |message: String| {
        text(message)
            .wrap()
            .w_full()
            .font(TextStyle::new(12., 400.).lh(18.))
            .color(p.sub)
    };
    if !installed && !val(auth, "cliInstallHint").is_empty() {
        identity = identity.child(hint(val(auth, "cliInstallHint").to_owned()));
    }
    if installed && auth["pluginInstalled"] != true && !val(auth, "pluginInstallHint").is_empty() {
        identity = identity.child(hint(format!(
            "Imported clusters authenticate through {}. {}",
            val(auth, "pluginName"),
            val(auth, "pluginInstallHint")
        )));
    }
    if auth["state"] == "expired" && !val(auth, "error").is_empty() {
        identity = identity.child(hint(val(auth, "error").to_owned()));
    }
    identity
}
fn portal_accounts(m: &manager::Manager, url: &str, index: usize, p: P) -> El {
    let mut rows = col().w_full().pl(32.).pr(2.).py(4.).gap(4.);
    if m.pending
        .values()
        .any(|t| matches!(t,Task::Accounts(u) if u==url))
    {
        return rows.child(cloud_hint("Loading accounts...", p));
    }
    let Some(accounts) = m.accounts.get(url).filter(|a| !a.is_empty()) else {
        return rows.child(cloud_hint("No accounts found", p));
    };
    for a in accounts {
        let account = val(a, "accountId").to_owned();
        let src = url.to_owned();
        let on = m.chosen.get(url).is_some_and(|ids| ids.contains(&account));
        let item = area(
            format!("account-{index}-{account}"),
            val(a, "accountName"),
            p,
        )
        .w_full()
        .h(48.25)
        .gap(10.)
        .px(10.)
        .child(check(on, p))
        .child(aws_profile(val(a, "accountName"), &account, true, p))
        .on_press(move |s: &mut Workspace| {
            let set = s.manager.chosen.entry(src.clone()).or_default();
            if !set.remove(&account) {
                set.insert(account.clone());
            }
        });
        rows = rows.child(cloud_card(item, on, p))
    }
    rows
}
pub(super) fn portal_session(m: &manager::Manager, session: &Value, index: usize, p: P) -> El {
    let url = val(session, "startUrl");
    let title = val(session, "label");
    let usable = manager::Manager::session_usable(session);
    let managed = session["managed"] == true;
    let expanded = m.expanded_sessions.contains(url);
    let managing = m.portal_menu.as_deref() == Some(url);
    let editing = managing && m.portal_confirm.is_none();
    let mut bar = row()
        .w_full()
        .min_h(36.)
        .py(5.)
        .center_y()
        .pl(6.)
        .pr(8.)
        .gap(4.);
    let mut count = None;
    if usable && let Some(accounts) = m.accounts.get(url).filter(|a| !a.is_empty()) {
        let n = m.chosen.get(url).map_or(0, |ids| ids.len());
        let all = n == accounts.len();
        let key = url.to_owned();
        let label = if all {
            "Deselect all accounts"
        } else {
            "Select all accounts"
        };
        bar = bar.child(
            area(format!("select-accounts-{index}"), label, p)
                .size(22., 22.)
                .center()
                .child(cloud_check(all, n > 0 && !all, p))
                .on_press(move |s: &mut Workspace| s.manager.toggle_accounts(&key)),
        );
        count = Some(format!("{n}/{} accounts", accounts.len()));
    }
    let display = if title.is_empty() { "AWS SSO" } else { title };
    let mut fold = area(format!("accounts-{index}"), display, p)
        .min_w(0.)
        .grow(1.)
        .gap(8.)
        .min_h(24.)
        .hover(CLEAR)
        .child(el().size(20., 20.).center().child(pic(
            if expanded { &i::DOWN } else { &i::RIGHT },
            12.,
            p.dim,
        )));
    let mut info = row().grow(1.).min_w(0.).center_y().flex_wrap().gap(6.);
    if editing {
        let original = title.to_owned();
        let key = url.to_owned();
        let input = field(&m.portal_label, "portal-label", "Session alias", p, 22.)
            .px(8.)
            .no_focus_ring()
            .font(TextStyle::new(12., 500.))
            .on_edit(|s: &mut Workspace| &mut s.manager.portal_label)
            .on_mount_any(|tx| tx.focus("portal-label", false))
            .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
                if !focused
                    && s.manager.portal_menu.as_ref() == Some(&key)
                    && s.manager.portal_confirm.is_none()
                    && s.manager.portal_label.text != original
                    && !matches!(
                        tx.focused(),
                        Some(
                            "refresh-portal"
                                | "signout-portal"
                                | "remove-portal"
                                | "save-portal-label"
                        )
                    )
                {
                    s.portal_action("save")
                }
            });
        info = info.child(
            row()
                .size(140., 22.)
                .radius(6.)
                .fill(p.ctrl)
                .focus_ring_for("portal-label", 3., 0., p.blue.alpha(0.35))
                .focus_ring_always()
                .child(input),
        );
    } else {
        info = info.child(label(display, 12.5, 500., p.fg).help(url.to_owned()));
    }
    let color = if usable { p.sub } else { p.orange };
    info = info.child(
        row()
            .center_y()
            .gap(5.)
            .child(pic(&i::CLOCK, 11., color))
            .child(label(
                manager::Manager::session_status(session),
                11.5,
                400.,
                color,
            )),
    );
    if session["source"] == "config" {
        info = info.child(cloud_badge("~/.aws/config", false, p))
    }
    if let Some(count) = count {
        info = info.child(label(count, 11.5, 400., p.dim))
    }
    fold = fold.child(info);
    let key = url.to_owned();
    bar = bar.child(if usable && !editing {
        fold.on_press(move |s: &mut Workspace| s.accounts(&key))
    } else {
        fold.focusable(false)
    });

    let login = if usable {
        glyph(format!("sso-{index}"), "Sign in again", &i::BULK_REFRESH, p)
            .size(26., 26.)
            .help("Sign in again")
    } else {
        area(format!("sso-{index}"), "Sign in", p)
            .h(24.)
            .px(9.)
            .center()
            .fill(p.blue)
            .child(label("Sign in", 11.5, 500., WHITE))
    };
    let connect = url.to_owned();
    let region = val(session, "region").to_owned();
    let login = if m.busy() {
        login.focusable(false).opacity(0.45)
    } else {
        login.on_press(move |s: &mut Workspace| {
            s.manager.add_sso = false;
            s.sso(&connect, &region)
        })
    };
    let mut actions = row().center_y().gap(2.);
    let key = url.to_owned();
    let original = title.to_owned();
    actions = actions.child(if editing {
        glyph("save-portal-label", "Save", &CHECK, p)
            .size(26., 26.)
            .help("Save")
            .on_press(|s: &mut Workspace| s.portal_action("save"))
    } else {
        glyph(format!("manage-sso-{index}"), "Rename", &PENCIL, p)
            .size(26., 26.)
            .help("Rename")
            .on_press(move |s: &mut Workspace| {
                s.manager.portal_confirm = None;
                s.manager.portal_label = TextEdit::new(original.clone());
                s.manager.portal_menu = Some(key.clone());
            })
    });
    actions = if usable {
        actions.child(login)
    } else {
        row().center_y().gap(2.).child(login).child(actions)
    };
    if managed {
        let key = url.to_owned();
        actions = actions.child(
            glyph(
                format!("remove-sso-{index}"),
                "Remove from Kanivet",
                &i::BULK_DELETE,
                p,
            )
            .size(26., 26.)
            .help("Remove from Kanivet")
            .on_press(move |s: &mut Workspace| {
                s.manager.portal_menu = Some(key.clone());
                s.manager.portal_confirm = Some(true)
            }),
        );
    }
    let mut card = cloud_card(bar.child(actions), false, p).radius(8.);
    if !usable {
        card = card.fill(p.red.alpha(0.16)).opacity(0.6)
    }
    let mut section = col().w_full().pr(2.).gap(6.).child(card);
    if managing {
        if let Some(remove) = m.portal_confirm {
            let prompt = if remove {
                "Remove this portal?"
            } else {
                "Sign out of this AWS portal?"
            };
            section = section.child(
                row()
                    .w_full()
                    .h(32.)
                    .center_y()
                    .gap(6.)
                    .child(label(prompt, 12., 500., p.fg).grow(1.))
                    .child(
                        btn("cancel-sso-action", "Cancel", p).on_press(|s: &mut Workspace| {
                            s.manager.portal_confirm = None;
                            s.manager.portal_menu = None;
                        }),
                    )
                    .child(
                        btn("confirm-sso-action", "Confirm", p)
                            .on_press(|s: &mut Workspace| s.portal_action("confirm")),
                    ),
            );
        } else {
            let mut tools = row()
                .h(32.)
                .gap(6.)
                .center_y()
                .child(
                    btn("refresh-portal", "Refresh", p)
                        .on_press(|s: &mut Workspace| s.portal_action("refresh")),
                )
                .child(
                    btn("signout-portal", "Sign out", p)
                        .on_press(|s: &mut Workspace| s.manager.portal_confirm = Some(false)),
                );
            if managed {
                tools = tools.child(
                    btn("remove-portal", "Remove", p)
                        .on_press(|s: &mut Workspace| s.manager.portal_confirm = Some(true)),
                )
            }
            section = section.child(tools);
        }
    }
    if expanded && usable {
        section = section.child(portal_accounts(m, url, index, p))
    }
    section
}

pub(super) fn role_key(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let m = &mut s.manager;
    let Some((index, highlight)) = m.role_choice else {
        return false;
    };
    let Some(row) = m.results.get(index) else {
        m.role_choice = None;
        return false;
    };
    let options = list(row, "availableRoles");
    let last = options.len().saturating_sub(1);
    let next = match e.key {
        Key::Up => highlight.saturating_sub(1),
        Key::Down => (highlight + 1).min(last),
        Key::Home => 0,
        Key::End => last,
        Key::Enter | Key::Escape => {
            if e.key == Key::Enter {
                m.choose_role(index, highlight)
            } else {
                m.role_choice = None
            }
            tx.focus(format!("role-select-{index}"), false);
            return true;
        }
        Key::Tab => {
            m.role_choice = None;
            return false;
        }
        _ => return false,
    };
    m.role_choice = Some((index, next));
    if let Some(name) = options.get(next).and_then(Value::as_str) {
        tx.scroll_into_view(format!("role-{index}-{name}"));
    }
    true
}

fn role_menu(m: &manager::Manager, cluster: &Value, index: usize, highlight: usize, p: P) -> El {
    let options = list(cluster, "availableRoles");
    let mut list_box = col().w_full().padding(4.);
    for (n, name) in options.iter().filter_map(Value::as_str).enumerate() {
        let active = highlight == n;
        let fg = if active { WHITE } else { p.fg };
        let mark = if m.role(cluster) == Some(name) {
            pic(&CHECK, 13., fg)
        } else {
            el().w(13.)
        };
        list_box = list_box.child(
            area(format!("role-{index}-{name}"), name, p)
                .role("option")
                .h(25.)
                .w_full()
                .px(7.)
                .gap(5.)
                .fill(if active { p.blue } else { CLEAR })
                .hover(if active { p.blue } else { p.hover })
                .child(mark)
                .child(label(name, 12.5, 400., fg))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    s.manager.choose_role(index, n);
                    tx.focus(format!("role-select-{index}"), false);
                }),
        );
    }
    el().absolute(0., 0.)
        .w_full()
        .h_full()
        .on_background_press(|s: &mut Workspace| s.manager.role_choice = None)
        .child(
            col()
                .key("role-menu")
                .role("listbox")
                .label("SSO role")
                .anchored_fit(
                    format!("role-select-{index}"),
                    rune::Side::Bottom,
                    rune::Align::Start,
                    3.,
                )
                .anchored_in("picker")
                .w(220.)
                .h((options.len() as f32 * 25. + 8.).min(208.))
                .fill(p.card)
                .border(1., p.line)
                .radius(9.)
                .shadow(4., 12., Color::BLACK.alpha(0.25))
                .child(scroll("role-options", list_box)),
        )
}

fn role_select(m: &manager::Manager, r: &Value, index: usize, role: &str, p: P) -> El {
    let choices = list(r, "availableRoles");
    let current = choices
        .iter()
        .position(|v| v.as_str() == Some(role))
        .unwrap_or_default();
    let select = area(format!("role-select-{index}"), "SSO role", p)
        .role("combobox")
        .help(role.to_owned())
        .w(120.)
        .h(26.)
        .pl(9.)
        .pr(5.)
        .gap(5.)
        .fill(p.card)
        .shadow(1., 2., Color::BLACK.alpha(0.08))
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.14)
            } else {
                Color::BLACK.alpha(0.13)
            },
            ..Default::default()
        })
        .child(label(role, 11.5, 500., p.fg).grow(1.))
        .child(
            el().size(16., 16.)
                .radius(4.)
                .center()
                .fill(p.blue)
                .child(pic(&i::DOWN, 12., WHITE)),
        );
    if choices.len() <= 1 || m.busy() {
        return select.focusable(false).opacity(0.45);
    }
    let key = format!("role-{index}-{role}");
    select.on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
        s.manager.region_choice = None;
        s.manager.role_choice = Some((index, current));
        tx.scroll_into_view(key.clone());
    })
}

fn provider_tile(provider: &str, p: P) -> El {
    let (svg, tint) = match provider {
        "aws" => (&i::AWS, rgb(0xff9900)),
        "gcp" => (&i::GCP, rgb(0x4285f4)),
        "azure" => (&i::AZURE, rgb(0x0078d4)),
        _ => (&i::CLOUD_EMPTY, p.sub),
    };
    el().size(36., 36.)
        .radius(8.)
        .center()
        .fill(tint.alpha(0.1))
        .child(pic(svg, 20., tint))
}

fn cluster_meta(r: &Value, p: P) -> El {
    let region = val(r, "region");
    let version = val(r, "version");
    let account = val(r, "accountId");
    let mut chips = row().w_full().flex_wrap().gap(6.).center_y();
    let chip = || {
        row()
            .h(18.)
            .center_y()
            .gap(4.)
            .px(6.)
            .radius(5.)
            .fill(rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 }))
    };
    if !region.is_empty() {
        chips = chips.child(
            chip()
                .child(pic(&i::PIN, 11., p.dim))
                .child(label(region, 11.5, 400., p.sub)),
        );
    }
    if !version.is_empty() {
        chips = chips.child(chip().child(pic(&BOOKMARK, 11., p.dim)).child(label(
            format!("v{version}"),
            11.5,
            400.,
            p.sub,
        )));
    }
    if !account.is_empty() {
        chips = chips.child(chip().child(mono(account, 10.5, 400., p.sub)));
    }
    chips
}

fn import_button(m: &manager::Manager, r: &Value, index: usize, p: P) -> El {
    let imported = m.imported(r);
    let busy = m.import_ids.contains(val(r, "id"));
    let enabled = m.importable(r) && !m.busy() && !m.discovering();
    let caption = if imported {
        "Imported"
    } else if busy {
        "Importing..."
    } else {
        "Import"
    };
    let fg = if imported {
        if p.dark { p.green } else { rgb(0x248a3d) }
    } else {
        WHITE
    };
    let mut action = area(format!("import-{index}"), caption, p)
        .h(24.)
        .center()
        .gap(5.)
        .px(9.)
        .fill(if imported {
            p.green.alpha(if p.dark { 0.16 } else { 0.14 })
        } else {
            p.blue
        });
    if !busy {
        action = action.child(pic(if imported { &CHECK } else { &i::SAVE }, 13., fg))
    }
    action = action.child(label(caption, 11.5, 500., fg));
    if enabled {
        action
            .shadow(1., 2., Color::BLACK.alpha(0.14))
            .hover(if p.dark { rgb(0x3395ff) } else { rgb(0x006be0) })
            .on_press(move |s: &mut Workspace| s.review_import(Some(index)))
    } else {
        action
            .focusable(false)
            .hover(CLEAR)
            .opacity(if imported { 1. } else { 0.45 })
    }
}

fn result_card(m: &manager::Manager, r: &Value, index: usize, width: f32, p: P) -> El {
    let name = val(r, "name");
    let status = val(r, "status");
    let denied = r["accessChecked"] == true && r["hasAccess"] == false;
    let warning = p.orange.alpha(if p.dark { 0.16 } else { 0.14 });
    let mut title = row()
        .w_full()
        .center_y()
        .gap(8.)
        .h(19.5)
        .child(label(name, 13., 600., p.fg).help(name.to_owned()));
    if denied {
        let ink = if p.dark { p.orange } else { rgb(0xc93400) };
        let error = val(r, "accessError");
        title = title.child(
            row()
                .key(format!("no-access-{index}"))
                .center_y()
                .h(18.)
                .gap(4.)
                .px(7.)
                .radius(5.)
                .fill(warning)
                .help(if error.is_empty() { "No access" } else { error }.to_owned())
                .child(pic(&i::BUG, 12., ink))
                .child(label("No access", 11., 600., ink)),
        );
    } else if r["accessChecked"] != true {
        title = title.child(
            row()
                .key(format!("checking-access-{index}"))
                .h(18.)
                .px(7.)
                .gap(5.)
                .fill(p.ctrl)
                .radius(5.)
                .center_y()
                .child(pic(&i::BULK_REFRESH, 10., p.sub))
                .child(label("Checking...", 11., 500., p.sub)),
        );
    }
    let tint = match status.to_ascii_lowercase().as_str() {
        "active" | "running" | "succeeded" => {
            if p.dark {
                p.green
            } else {
                rgb(0x248a3d)
            }
        }
        "creating" | "updating" | "provisioning" => p.blue,
        "error" | "failed" => {
            if p.dark {
                p.red
            } else {
                rgb(0xd70015)
            }
        }
        _ => p.sub,
    };
    let status = row()
        .gap(6.)
        .center_y()
        .child(dot(7., tint))
        .child(label(status, 12., 500., tint));
    let role = m.role(r).filter(|_| !m.imported(r));
    let stacked = width < 420. || (role.is_some() && width < 495.);
    let mut header = row()
        .w_full()
        .gap(12.)
        .center_y()
        .child(provider_tile(val(r, "provider"), p))
        .child(
            col()
                .min_w(0.)
                .grow(1.)
                .gap(4.)
                .child(title)
                .child(cluster_meta(r, p)),
        );
    let mut actions = row().center_y().gap(12.);
    if stacked {
        actions = actions.w_full().child(space())
    }
    if let Some(value) = role {
        actions = actions.child(role_select(m, r, index, value, p))
    }
    actions = actions.child(status).child(import_button(m, r, index, p));
    let card = col()
        .key(format!("cloud-cluster-{index}"))
        .w_full()
        .gap(8.)
        .px(12.)
        .py(10.)
        .group_fill(if p.dark { rgb(0x383839) } else { rgb(0xf4f4f4) });
    let mut card = cloud_card(card, false, p).radius(10.);
    if denied {
        card = card.fill(warning).group_fill(warning)
    }
    if stacked {
        card = card.child(header).child(actions)
    } else {
        if role.is_none() {
            header = header.pr(12.)
        }
        card = card.child(header.child(actions))
    }
    col().w_full().hover_group_pointer().child(card)
}

fn import_review(rows: &[Value], demo: bool, p: P) -> El {
    let mut review = col().w_full().gap(8.).px(16.).py(12.).child(label(
        if demo {
            "Offline sample clusters"
        } else {
            "Import into your kubeconfig?"
        },
        14.,
        600.,
        p.fg,
    ));
    for r in rows {
        let scope = [
            "region",
            "accountId",
            "projectId",
            "resourceGroup",
            "profile",
            "ssoRoleName",
        ]
        .into_iter()
        .map(|k| val(r, k))
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        let info = col()
            .min_w(0.)
            .grow(1.)
            .gap(4.)
            .child(label(val(r, "name"), 13., 600., p.fg))
            .child(
                text(scope)
                    .w_full()
                    .wrap()
                    .font(TextStyle::new(11.5, 400.).lh(17.25))
                    .color(p.sub),
            );
        let card = row()
            .w_full()
            .center_y()
            .gap(12.)
            .px(12.)
            .py(10.)
            .child(provider_tile(val(r, "provider"), p))
            .child(info);
        review = review.child(cloud_card(card, false, p).radius(10.));
    }
    review
}

fn cloud_message(m: &manager::Manager, p: P) -> El {
    let error = !m.error.is_empty();
    let (color, bg, icon, copy) = if error {
        (
            if p.dark { p.red } else { rgb(0xd70015) },
            p.red.alpha(if p.dark { 0.16 } else { 0.12 }),
            &i::BUG,
            &m.error,
        )
    } else {
        (
            if p.dark { p.green } else { rgb(0x248a3d) },
            p.green.alpha(if p.dark { 0.16 } else { 0.14 }),
            &CHECK_CIRCLED,
            &m.message,
        )
    };
    let mut message = row()
        .w_full()
        .gap(8.)
        .center_y()
        .px(10.)
        .py(8.)
        .radius(8.)
        .fill(bg)
        .child(pic(icon, 15., color))
        .child(if error {
            label(copy, 12.5, 400., color).grow(1.).help(copy.clone())
        } else {
            label(copy, 12.5, 400., color).grow(1.)
        });
    if error {
        message = message.child(
            glyph("dismiss-picker-error", "Dismiss", &i::X, p)
                .on_press(|s: &mut Workspace| s.manager.error.clear()),
        )
    }
    col().w_full().pt(12.).px(16.).child(message)
}

pub(super) fn region_options(mut form: El, m: &manager::Manager, index: usize, p: P) -> El {
    if let Some(highlight) = m.region_choice {
        let mut options = col().w_full().padding(4.);
        let mut group = "";
        for (idx, &(section, id, name)) in manager::REGIONS.iter().enumerate() {
            if section != group {
                group = section;
                options = options.child(
                    row()
                        .h(22.)
                        .center_y()
                        .px(7.)
                        .child(label(group, 11.5, 600., p.sub)),
                );
            }
            options = options.child(
                area(format!("region-{id}"), name, p)
                    .w_full()
                    .h(24.)
                    .gap(6.)
                    .px(8.)
                    .fill(if idx == highlight { p.blue } else { CLEAR })
                    .child(
                        label(
                            if idx == index { "✓" } else { "" },
                            12.,
                            500.,
                            if idx == highlight { WHITE } else { p.blue },
                        )
                        .w(14.),
                    )
                    .child(label(
                        format!("{id} ({name})"),
                        12.5,
                        400.,
                        if idx == highlight { WHITE } else { p.fg },
                    ))
                    .on_press(move |s: &mut Workspace| s.choose_region(idx)),
            );
        }
        form = form.child(
            col()
                .w_full()
                .h(165.)
                .radius(7.)
                .fill(p.win)
                .key("portal-regions")
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(options),
        )
    }
    form
}

pub(super) fn login_progress(left: El, m: &manager::Manager, p: P) -> El {
    if !m.login_failure.is_empty() {
        let message = m.login_failure.clone();
        let card = row()
            .key("login-failure")
            .role("alert")
            .w_full()
            .gap(8.)
            .px(10.)
            .py(8.)
            .center_y()
            .radius(8.)
            .fill(p.red.alpha(0.14))
            .child(
                label(&message, 12.5, 400., p.fg)
                    .grow(1.)
                    .min_w(0.)
                    .wrap()
                    .help(message),
            )
            .child(btn("retry-login", "Try again", p).on_press(Workspace::retry_login))
            .child(
                glyph("dismiss-login", "Dismiss", &i::X, p)
                    .on_press(|s: &mut Workspace| s.manager.dismiss_login()),
            );
        return left.child(card);
    }
    let Some((sso, job)) = &m.job else {
        return left;
    };
    let waiting = if *sso {
        "Waiting for approval…"
    } else {
        "Waiting for the browser sign-in to complete…"
    };
    let mut card = col()
        .key("login-pending")
        .role("status")
        .w_full()
        .gap(6.)
        .px(10.)
        .py(8.)
        .radius(8.)
        .fill(p.ctrl)
        .child(
            row()
                .w_full()
                .gap(10.)
                .center_y()
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .gap(2.)
                        .child(label(m.login_title(), 12.5, 600., p.fg).wrap())
                        .child(label(waiting, 11.5, 400., p.sub).wrap()),
                )
                .child(
                    glyph("cancel-login", "Cancel sign-in", &i::X, p)
                        .on_press(|s: &mut Workspace| s.poll_login(true)),
                ),
        );
    let code = ["userCode", "code"]
        .iter()
        .map(|k| val(job, k))
        .find(|c| !c.is_empty());
    let link = ["verificationUrlComplete", "url", "verificationUrl"]
        .iter()
        .map(|k| val(job, k))
        .find(|url| url.starts_with("https://"));
    let mut actions = row().w_full().gap(8.).center_y().flex_wrap();
    if let Some(code) = code {
        let code = code.to_owned();
        let mut copy = area("copy-login-code", "Copy code", p)
            .help("Copy code")
            .h(28.)
            .px(10.)
            .radius(6.)
            .gap(8.)
            .center_y()
            .fill(p.card)
            .child(label(&code, 13., 500., p.fg))
            .child(pic(&i::COPY, 14., p.sub));
        if m.copied_until.is_some() {
            copy = copy.child(label("Copied", 11., 500., p.green).key("login-copied"));
        }
        actions = actions.child(copy.on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            tx.copy(code.clone());
            let due = tx.clock() + 1.5;
            s.manager.copied_until = Some(due);
            tx.wake_at(due);
        }));
    }
    if let Some(link) = link {
        let link = link.to_owned();
        actions = actions.child(btn("open-login", "Open browser", p).on_press(
            move |s: &mut Workspace, tx: &mut rune::Tx| {
                if tx.open_url(&link).is_err() {
                    s.manager.error = "Could not open sign-in page.".into()
                }
            },
        ));
    }
    if code.is_some() || link.is_some() {
        card = card.child(actions);
    }
    left.child(card)
}

fn cloud(s: &Workspace, p: P, width: f32, _height: f32) -> El {
    let m = &s.manager;
    let active = m.provider;
    let mut tabs = row().w_full().h(39.).px(12.).gap(4.).center_y().fill(p.win);
    for (n, (name, svg, w)) in [
        ("AWS", &i::AWS, 68.289),
        ("GCP", &i::GCP, 66.469),
        ("Azure", &i::AZURE, 74.867),
    ]
    .into_iter()
    .enumerate()
    {
        let fg = if n == active { p.fg } else { p.sub };
        tabs = tabs.child(
            area(PROVIDERS[n], name, p)
                .w(w)
                .h(26.)
                .gap(6.)
                .center()
                .fill(if n == active { p.card } else { CLEAR })
                .hover(if n == active { p.card } else { p.hover })
                .child(pic(svg, 14., fg))
                .child(label(name, 12.5, 500., fg))
                .on_press(move |s: &mut Workspace| s.provider(n)),
        )
    }
    let mut left = col().w_full().px(14.).py(12.);
    if active == 0 {
        left = left.child(
            title("IAM Identity Center", &i::CLOUD_LOCK, p)
                .h(26.)
                .child(space())
                .child(
                    glyph("add-portal", "Add an AWS access portal", &i::PLUS, p)
                        .size(26., 26.)
                        .on_press(|s: &mut Workspace| {
                            s.manager.add_sso = !s.manager.add_sso;
                            s.manager.region_choice = None;
                            if s.manager.region.text.is_empty() {
                                s.choose_region(0)
                            }
                        }),
                ),
        );
        if m.add_sso {
            let code = &m.region.text;
            let index = manager::REGIONS
                .iter()
                .position(|v| v.1 == code)
                .unwrap_or_default();
            let caption = format!("{} ({})", code, manager::REGIONS[index].2);
            let mut form = cloud_card(col(), false, p)
                .key("add-sso-form")
                .w_full()
                .radius(10.)
                .fill(p.card)
                .padding(10.)
                .gap(8.)
                .child(
                    row()
                        .w_full()
                        .h(28.)
                        .radius(7.)
                        .fill(rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 }))
                        .center_y()
                        .child(
                            field(
                                &m.portal,
                                "portal-url",
                                "https://my-org.awsapps.com/start",
                                p,
                                28.,
                            )
                            .px(9.)
                            .on_edit(|s: &mut Workspace| {
                                s.manager.region_choice = None;
                                &mut s.manager.portal
                            }),
                        ),
                )
                .child(
                    area("portal-region", "Identity Center region", p)
                        .w_full()
                        .h(28.)
                        .pl(11.)
                        .pr(5.)
                        .radius(7.)
                        .fill(p.card)
                        .shadow(1., 2., Color::BLACK.alpha(0.08))
                        .box_shadow(rune::Shadow {
                            spread: 0.5,
                            color: if p.dark {
                                WHITE.alpha(0.14)
                            } else {
                                Color::BLACK.alpha(0.13)
                            },
                            ..Default::default()
                        })
                        .child(label(caption, 12.5, 500., p.fg).grow(1.))
                        .child(
                            el().size(18., 18.)
                                .radius(5.)
                                .fill(p.blue)
                                .center()
                                .child(pic(&i::DOWN, 12., WHITE)),
                        )
                        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                            if s.manager.region_choice.take().is_none() {
                                s.manager.region_choice = Some(index);
                                tx.scroll_into_view(format!("region-{}", manager::REGIONS[index].1))
                            }
                        }),
                );
            form = region_options(form, m, index, p);
            let waiting = m.job.is_some();
            let enabled = !m.busy() && !m.portal.text.trim().is_empty();
            let login = area("login-portal", "Sign in", p)
                .w_full()
                .h(24.)
                .center()
                .fill(p.blue)
                .child(label(
                    if waiting {
                        "Waiting for approval…"
                    } else {
                        "Sign in"
                    },
                    11.5,
                    500.,
                    WHITE,
                ));
            left = left.child(el().h(8.)).child(form.child(if enabled {
                login.on_press(Workspace::login_new_portal)
            } else {
                login.opacity(0.45).focusable(false).hover(CLEAR)
            }))
        }
        let sessions = list(&m.auth["aws"], "sessions");
        if sessions.is_empty() {
            let hint = "No AWS access portals yet. Add one with +, or run aws configure sso in a terminal; portals in ~/.aws/config appear here automatically.";
            left = left
                .child(el().h(if m.add_sso { 10. } else { 8. }))
                .child(el().w_full().pr(2.).child(cloud_hint(hint, p)));
        }
        let mut portals = sessions.iter().collect::<Vec<_>>();
        portals.sort_by_cached_key(|r| val(r, "label").to_lowercase());
        for (index, session) in portals.into_iter().enumerate() {
            left = left
                .child(el().h(if index == 0 {
                    if m.add_sso { 10. } else { 8. }
                } else {
                    6.
                }))
                .child(portal_session(m, session, index, p));
        }
        left = left
            .child(el().h(12.))
            .child(hline(p))
            .child(el().h(12.))
            .child(title("Profiles", &i::AWS, p))
            .child(el().h(8.));
    } else {
        let auth = &m.auth[PROVIDERS[active]];
        let signed = auth["signedIn"] == true;
        let svg = if active == 1 { &i::GCP } else { &i::AZURE };
        left = left
            .child(title(
                if active == 1 { "Google Cloud" } else { "Azure" },
                svg,
                p,
            ))
            .child(el().h(8.))
            .child(provider_identity(m, p))
            .child(el().h(12.))
            .child(hline(p))
            .child(el().h(12.));
        if signed {
            left = left
                .child(title(
                    if active == 1 {
                        "Projects"
                    } else {
                        "Subscriptions"
                    },
                    svg,
                    p,
                ))
                .child(el().h(8.))
        }
    }
    left = login_progress(left, m, p);
    let sources = &m.sources[active];
    if sources.is_empty() {
        if active == 0 {
            left = left.child(cloud_hint(
                if m.pending.values().any(|t| *t == Task::Profiles) {
                    "Loading profiles..."
                } else {
                    "No AWS profiles found"
                },
                p,
            ))
        } else if m.auth[PROVIDERS[active]]["signedIn"] == true {
            left = left.child(cloud_hint(
                if active == 1 {
                    "No projects visible to this account."
                } else {
                    "No subscriptions visible to this account."
                },
                p,
            ))
        }
    }
    let mut origins = Vec::new();
    for r in sources {
        let key = if active == 0 { val(r, "source") } else { "" };
        if !origins.contains(&key) {
            origins.push(key)
        }
    }
    origins.sort();
    for origin in origins {
        let rows = sources
            .iter()
            .filter(|r| active != 0 || val(r, "source") == origin)
            .collect::<Vec<_>>();
        let mut group = col().w_full().gap(4.).pr(2.).pb(4.);
        if active == 0 {
            let ids = rows
                .iter()
                .map(|r| val(r, "name").to_owned())
                .collect::<Vec<_>>();
            let chosen = ids.iter().filter(|id| m.selected[0].contains(*id)).count();
            let all = chosen == ids.len();
            let folder = origin.to_owned();
            let folded = m.folded_profiles.contains(origin);
            let hover = if p.dark { rgb(0x383839) } else { rgb(0xf4f4f4) };
            let header = row()
                .w_full()
                .center_y()
                .h(32.)
                .px(6.)
                .gap(4.)
                .group_fill(hover)
                .child(
                    area(
                        format!("select-{origin}"),
                        if all {
                            "Deselect all profiles"
                        } else {
                            "Select all profiles"
                        },
                        p,
                    )
                    .size(22., 22.)
                    .center()
                    .hover(CLEAR)
                    .child(cloud_check(all, chosen > 0 && !all, p))
                    .on_press(move |s: &mut Workspace| {
                        for id in &ids {
                            if all {
                                s.manager.selected[0].remove(id);
                            } else {
                                s.manager.selected[0].insert(id.clone());
                            }
                        }
                    }),
                )
                .child(
                    area(format!("source-{origin}"), "Toggle profile group", p)
                        .hover(CLEAR)
                        .grow(1.)
                        .h(32.)
                        .gap(8.)
                        .pr(4.)
                        .child(el().size(20., 20.).center().child(pic(
                            if folded { &i::RIGHT } else { &i::DOWN },
                            12.,
                            p.sub,
                        )))
                        .child(mono(format!("~/.aws/{origin}"), 11.5, 500., p.fg).grow(1.))
                        .child(label(format!("{chosen}/{}", rows.len()), 11.5, 400., p.dim))
                        .on_press(move |s: &mut Workspace| {
                            if !s.manager.folded_profiles.remove(&folder) {
                                s.manager.folded_profiles.insert(folder.clone());
                            }
                        }),
                );
            group = group.child(
                row()
                    .w_full()
                    .hover_group_pointer()
                    .child(cloud_card(header, false, p)),
            );
            if folded {
                left = left.child(group);
                continue;
            }
        }
        let mut items = col().w_full().gap(4.);
        if active == 0 {
            items = items.pl(32.).pt(2.);
        }
        for src in rows {
            let name = val(src, "name");
            let id = if active == 0 { name } else { val(src, "id") }.to_owned();
            let on = m.selected[active].contains(&id);
            let region = val(src, "region");
            let sso = src["isSso"] == true || !val(src, "ssoStartUrl").is_empty();
            let item = area(format!("source-{}-{id}", PROVIDERS[active]), name, p)
                .w_full()
                .h(if active == 0 && (sso || !region.is_empty()) {
                    48.25
                } else {
                    32.
                })
                .gap(10.)
                .px(10.)
                .hover(if p.dark { rgb(0x383839) } else { rgb(0xf4f4f4) })
                .child(check(on, p));
            let mut item = cloud_card(item, on, p);
            if active == 0 {
                let profile = id.clone();
                item = item.child(aws_profile(name, region, sso, p));
                if sso {
                    item = item.child(
                        btn(format!("login-{id}"), "Sign in", p)
                            .on_press(move |s: &mut Workspace| s.sign_in(Some(&profile))),
                    )
                }
            } else {
                item = item
                    .child(label(name, 12.5, 500., p.fg))
                    .child(if active == 1 {
                        mono(val(src, "id"), 11., 400., p.dim)
                    } else {
                        cloud_badge(val(src, "state"), src["state"] == "Enabled", p)
                    })
            }
            items = items.child(item.on_press(move |s: &mut Workspace| {
                let set = &mut s.manager.selected[active];
                if !set.remove(&id) {
                    set.insert(id.clone());
                }
            }))
        }
        left = left.child(group.child(items))
    }
    let ready = (!m.selected[active].is_empty()
        || (active == 0 && m.chosen.values().any(|ids| !ids.is_empty())))
        && !m.busy()
        && !m.discovering()
        && m.importing.is_none();
    let button_ink = if ready || !p.dark {
        WHITE
    } else {
        rgb(0x838385)
    };
    let caption = if m.discovering() {
        "Discovering..."
    } else {
        "Discover Clusters"
    };
    let mut discover = area("discover", caption, p)
        .w(149.546875)
        .h(28.)
        .gap(6.)
        .center()
        .focusable(ready)
        .hover(if ready { p.blue } else { CLEAR })
        .fill(p.blue.alpha(if ready { 1. } else { 0.45 }))
        .child(pic(&i::CLOUD_SEARCH, 14., button_ink))
        .child(label(caption, 12.5, 500., button_ink));
    if ready {
        discover = discover.on_press(Workspace::discover)
    }
    let mut buttons = row()
        .w_full()
        .h(48.)
        .center_y()
        .px(16.)
        .gap(8.)
        .child(discover);
    let batch = m.import_ids.len() > 1;
    if !m.results.is_empty() {
        let count = m.results.iter().filter(|v| m.importable(v)).count();
        let caption = if batch {
            format!("Importing ({}/{})", m.batch_completed, m.import_ids.len())
        } else {
            format!("Import All ({count})")
        };
        let import = cloud_card(
            area("import-all", &caption, p)
                .h(28.)
                .gap(6.)
                .px(12.)
                .center()
                .child(pic(&i::SAVE, 14., p.blue))
                .child(label(&caption, 12.5, 500., p.blue)),
            false,
            p,
        );
        buttons = buttons.child(
            if count > 0 && !m.discovering() && !m.busy() && m.importing.is_none() {
                import.on_press(|s: &mut Workspace| s.review_import(None))
            } else {
                import.focusable(false).hover(CLEAR).opacity(0.45)
            },
        );
    }
    let mut heading = row()
        .w_full()
        .h(43.)
        .px(16.)
        .gap(8.)
        .center_y()
        .child(pic(&i::CLOUD_EMPTY, 16., p.blue))
        .child(label("Discovered Clusters", 15., 600., p.fg))
        .child(space());
    if !m.results.is_empty() {
        heading = heading.child(
            row()
                .key("discovery-count")
                .help(if s.demo {
                    "Offline sample clusters"
                } else {
                    "Discovered clusters"
                })
                .min_w(18.)
                .h(18.)
                .px(7.)
                .center()
                .fill(p.blue)
                .radius(5.)
                .child(label(m.results.len().to_string(), 11., 600., WHITE)),
        );
    }
    let mut right = fill().min_w(0.).child(heading).child(thin_line(hair(p)));
    if let Some(last) = m.last_discovered() {
        right = right
            .child(
                row()
                    .h(29.25)
                    .w_full()
                    .gap(6.)
                    .px(16.)
                    .center_y()
                    .fill(p.win)
                    .child(pic(&i::CLOCK, 12., p.dim))
                    .child(label(format!("Last discovered {last}"), 11.5, 400., p.dim)),
            )
            .child(hline(p));
    }
    if !m.error.is_empty() || !m.message.is_empty() && !m.discovering() && !batch {
        right = right.child(cloud_message(m, p));
    }
    right = right.child(buttons).child(thin_line(hair(p)));
    if m.discovering() || batch {
        let message = if batch {
            "Importing clusters..."
        } else if m.message.is_empty() {
            "Starting discovery..."
        } else {
            &m.message
        };
        let mut progress = row()
            .w_full()
            .px(16.)
            .h(58.75)
            .center()
            .gap(10.)
            .child(pic(&i::BULK_REFRESH, 16., p.blue))
            .child(label(message, 12.5, 400., p.sub));
        if m.discovering() {
            progress = progress.child(
                glyph("stop-discovery", "Stop discovery", &i::X, p)
                    .on_press(Workspace::stop_discovery),
            )
        }
        right = right.child(progress);
    }
    if let Some(rows) = &m.importing {
        right = right
            .child(scroll("review-import", import_review(rows, s.demo, p)))
            .child(
                row()
                    .h(48.)
                    .w_full()
                    .center_y()
                    .gap(8.)
                    .px(16.)
                    .child(space())
                    .child(
                        btn("cancel-import", "Cancel", p)
                            .on_press(|s: &mut Workspace| s.manager.importing = None),
                    )
                    .child(
                        area("confirm-import", "Import", p)
                            .h(26.)
                            .gap(6.)
                            .px(10.)
                            .center()
                            .fill(p.blue)
                            .child(pic(&i::SAVE, 13., WHITE))
                            .child(label("Import", 12., 500., WHITE))
                            .on_press(Workspace::confirm_import),
                    ),
            );
    } else if m.results.is_empty() && !m.discovering() {
        right = right.child(
            fill()
                .center()
                .child(pic(
                    &i::CLOUD_EMPTY,
                    40.,
                    if p.dark {
                        rgb(0xebebf5).alpha(0.20)
                    } else {
                        rgb(0x3c3c43).alpha(0.22)
                    },
                ))
                .child(el().h(14.))
                .child(
                    label("No clusters discovered yet", 13., 500., p.sub)
                        .font(TextStyle::new(13., 500.).lh(19.5)),
                )
                .child(el().h(4.))
                .child(
                    label("Select accounts and click Discover", 12., 400., p.dim)
                        .font(TextStyle::new(12., 400.).lh(18.)),
                ),
        )
    } else {
        let mut rows = col().w_full().px(16.).py(12.).gap(8.);
        for (index, r) in m.results.iter().enumerate() {
            rows = rows.child(result_card(m, r, index, width / 2., p));
        }
        right = right.child(scroll("discovered", rows))
    }
    fill().child(tabs).child(hline(p)).child(
        row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .shrink()
            .child(
                col()
                    .w(width / 2. - 1.)
                    .h_full()
                    .fill(p.win)
                    .child(scroll("cloud-sources", left)),
            )
            .child(
                el().w(1.)
                    .h_full()
                    .fill(if p.dark { rgb(0x464649) } else { rgb(0xd5d5d7) }),
            )
            .child(right),
    )
}
