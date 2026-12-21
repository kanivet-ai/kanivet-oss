use super::*;
use engine::Method;
use manager::{PROVIDERS, Task};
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
        _ => return None,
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
    if !s.manager.error.is_empty() {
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
    body.child(if s.picker_page == 1 {
        groups(s, p, width, height)
    } else {
        cloud(s, p, width, height)
    })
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
            .child(pic(&i::SEARCH, 15., p.dim))
            .child(input.no_focus_ring()),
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
        _ => pic(
            if group { &i::GROUP_ITEM } else { &i::KUBE },
            16.,
            if active { WHITE } else { p.blue },
        ),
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
        .child(label(value, 10.5, 400., fg))
}

pub(super) fn choice(s: &Workspace, name: &str, n: usize, selected: usize, p: P) -> El {
    let m = &s.manager;
    let active = n == selected;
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
    if let Some(ms) = m.status(name)["responseTimeMs"].as_u64() {
        item = item.child(label(
            format!("{ms}ms"),
            11.,
            400.,
            if active { WHITE.alpha(0.8) } else { p.dim },
        ));
    }
    if s.connected(name) == Some(false) {
        item = item.opacity(0.65);
    }
    let context = name.to_owned();
    item.child(connection(s, name, p))
        .on_pointer_move(move |s: &mut Workspace, point| {
            if s.manager.accepts_pointer(point.x, point.y) {
                s.highlight = n;
            }
        })
        .on_press(move |s: &mut Workspace| s.choose(&context))
}

fn groups(s: &Workspace, p: P, width: f32, height: f32) -> El {
    let m = &s.manager;
    let rw = 420f32.min((width - 20.) * 0.49);
    let opened = |name: &str| s.desk.tabs.iter().any(|t| t.cluster == name);
    let mut left = col().w_full().gap(6.);
    if m.edit.is_some() {
        left = left.child(
            col()
                .w_full()
                .h(82.)
                .px(12.)
                .py(10.)
                .gap(10.)
                .fill(p.card)
                .radius(9.)
                .child(
                    field(&m.name, "group-name", "Group name", p, 28.)
                        .w_full()
                        .px(9.)
                        .fill(rgb(0x787880).alpha(0.26))
                        .radius(6.)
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
                            area("save-group", "Save", p)
                                .size(31., 24.)
                                .center()
                                .fill(p.blue.alpha(if m.name.text.trim().is_empty() {
                                    0.5
                                } else {
                                    1.
                                }))
                                .child(label("✓", 14., 600., WHITE))
                                .on_press(Workspace::save_group),
                        )
                        .child(
                            glyph("cancel-group", "Cancel", &i::X, p)
                                .size(31., 24.)
                                .border(1., p.line)
                                .on_press(|s: &mut Workspace| s.manager.edit = None),
                        ),
                ),
        );
    }
    if let Some(name) = &m.assign {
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
        let mut members = s
            .desk
            .clusters
            .iter()
            .filter(|n| m.group(n) == id)
            .collect::<Vec<_>>();
        members.sort_by_key(|name| !opened(name));
        let open = !m.collapsed.contains(&id);
        let mut header = row()
            .w_full()
            .h(34.)
            .center_y()
            .gap(4.)
            .px(6.)
            .fill(p.card)
            .radius(6.)
            .child(
                area(format!("group-{id}"), &name, p)
                    .grow(1.)
                    .h(30.)
                    .gap(6.)
                    .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 10., p.sub))
                    .child(label(&name, 13., 500., p.fg))
                    .child(label(members.len().to_string(), 12., 400., p.sub))
                    .on_press(move |s: &mut Workspace| {
                        if !s.manager.collapsed.remove(&id) {
                            s.manager.collapsed.insert(id);
                        }
                    }),
            );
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
        } else {
            if index > 0 {
                header = header.child(
                    btn(format!("up-{id}"), "↑", p)
                        .on_press(move |s: &mut Workspace| s.move_group(index, index - 1)),
                )
            }
            if index + 1 < m.groups.len() {
                header = header.child(
                    btn(format!("down-{id}"), "↓", p)
                        .on_press(move |s: &mut Workspace| s.move_group(index, index + 1)),
                )
            }
            header = header
                .child(
                    glyph(format!("rename-{id}"), "Rename group", &i::GROUP_EDIT, p).on_press(
                        move |s: &mut Workspace| {
                            s.manager.name = TextEdit::new(name.clone());
                            s.manager.edit = Some(id)
                        },
                    ),
                )
                .child(
                    glyph(format!("delete-{id}"), "Delete group", &i::X, p)
                        .on_press(move |s: &mut Workspace| s.manager.remove = Some(id)),
                );
        }
        let mut group = col()
            .key(format!("drop-group-{id}"))
            .w_full()
            .gap(1.)
            .child(header);
        if open {
            if members.is_empty() {
                group = group.child(row().h(42.).w_full().center().child(label(
                    "Drag clusters here",
                    12.,
                    400.,
                    p.dim,
                )));
            }
            for n in members {
                group = group.child(member(s, n, true, p));
            }
        }
        left = left.child(group);
    }
    let mut free = col().w_full().gap(1.).px(6.).py(8.);
    let query = m.search.text.to_lowercase();
    let mut available = s
        .desk
        .clusters
        .iter()
        .filter(|n| {
            m.group(n) == 0
                && (query.is_empty()
                    || n.to_lowercase().contains(&query)
                    || val(&m.aliases, n).to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    available.sort_by_cached_key(|n| (!opened(n), m.sort_name(n).to_lowercase()));
    let count = available.len();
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
                .h(66.)
                .w_full()
                .center()
                .child(label(msg, 13., 400., p.sub)),
        );
    }
    for n in available {
        free = free.child(member(s, n, false, p));
    }
    row()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .gap(20.)
        .child(
            col()
                .w(width - rw - 20.)
                .h_full()
                .gap(8.)
                .child(
                    row()
                        .w_full()
                        .h(30.)
                        .px(4.)
                        .child(label("Cluster groups", 11.5, 600., p.sub).pt(2.))
                        .child(space())
                        .child(
                            glyph("new-group", "Create new group", &i::NEW_GROUP, p).on_press(
                                |s: &mut Workspace| {
                                    s.manager.edit = Some(0);
                                    s.manager.name = TextEdit::default()
                                },
                            ),
                        ),
                )
                .child(scroll("group-list", left)),
        )
        .child(
            col()
                .key("drop-group-0")
                .w(rw)
                .h_full()
                .fill(p.card)
                .radius(10.)
                .child(
                    row()
                        .h(42.)
                        .w_full()
                        .center_y()
                        .pl(14.)
                        .pr(12.)
                        .gap(6.)
                        .child(label("Available clusters", 11.5, 600., p.sub))
                        .child(
                            el().center()
                                .radius(5.)
                                .h(18.)
                                .px(5.)
                                .fill(p.ctrl)
                                .child(label(count.to_string(), 11., 500., p.sub)),
                        )
                        .child(space())
                        .child(
                            glyph("reload-groups", "Refresh kubeconfigs", &i::RELOAD, p).on_press(
                                |s: &mut Workspace| {
                                    s.manage(
                                        Task::Contexts,
                                        Method::Post,
                                        "clusters/refresh",
                                        json!({}),
                                    )
                                },
                            ),
                        ),
                )
                .child(hline(p))
                .child(
                    col().w_full().px(12.).pt(10.).child(
                        field(&m.search, "group-search", "Search clusters...", p, 28.)
                            .w_full()
                            .px(9.)
                            .fill(rgb(0x787880).alpha(0.26))
                            .radius(6.)
                            .on_edit(|s: &mut Workspace| &mut s.manager.search),
                    ),
                )
                .child(scroll("available", free).max_h(height - 81.)),
        )
}
fn member(s: &Workspace, name: &str, grouped: bool, p: P) -> El {
    let m = &s.manager;
    let n = name.to_owned();
    if m.alias.as_deref() == Some(name) {
        return row()
            .w_full()
            .h(48.)
            .px(8.)
            .gap(4.)
            .center_y()
            .child(
                field(&m.alias_text, "alias", "Cluster alias", p, 28.)
                    .grow(1.)
                    .on_edit(|s: &mut Workspace| &mut s.manager.alias_text)
                    .on_mount_any(|tx| tx.focus("alias", false))
                    .on_submit(|s: &mut Workspace, _| s.save_alias()),
            )
            .child(btn("save-alias", "Save", p).on_press(Workspace::save_alias))
            .child(
                btn("cancel-alias", "Cancel", p)
                    .on_press(|s: &mut Workspace| s.manager.alias = None),
            );
    }
    let parsed = m.parse(name);
    let active = s.desk.current().cluster == name;
    let opened = s.desk.tabs.iter().any(|t| t.cluster == name);
    let mut meta = row().gap(6.).center_y().h(16.).w_full().clip_x();
    if let Some(path) = m.kubeconfigs.get(name).filter(|v| !v.is_empty()) {
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let short = file
            .strip_prefix("config.")
            .or_else(|| file.strip_prefix("config"))
            .filter(|v| !v.is_empty())
            .unwrap_or(file);
        meta = meta.child(
            label(
                short,
                10.5,
                400.,
                if active { WHITE.alpha(0.8) } else { p.dim },
            )
            .help(path.clone())
            .min_w(0.)
            .shrink()
            .truncate(),
        );
    }
    let badge = match parsed.provider {
        "aws" => name
            .strip_prefix("arn:aws:eks:")
            .and_then(|v| v.split(':').nth(1))
            .unwrap_or("AWS"),
        "azure" => "Azure",
        "gcp" => "GCP",
        _ => "",
    };
    for value in [badge, parsed.region].into_iter().filter(|v| !v.is_empty()) {
        meta = meta.child(chip(
            value,
            if active { WHITE } else { p.sub },
            if active { WHITE.alpha(0.2) } else { p.ctrl },
        ));
    }
    let desc = col()
        .grow(1.)
        .min_w(0.)
        .h(36.)
        .gap(2.)
        .child(
            text(m.caption(name).to_owned())
                .font(TextStyle::new(13., if opened { 500. } else { 400. }).lh(16.9))
                .w_full()
                .truncate()
                .color(if active { WHITE } else { p.fg }),
        )
        .child(meta);
    let edit = n.clone();
    let mov = n.clone();
    let drag = n.clone();
    let mut r = row()
        .h(48.)
        .w_full()
        .center_y()
        .radius(6.)
        .hover_group()
        .fill(if active { p.blue } else { CLEAR })
        .hover(if active { p.blue } else { p.hover })
        .opacity(if s.connected(name) == Some(false) {
            0.65
        } else {
            1.
        })
        .child(
            area(format!("open-{name}"), name, p)
                .h(48.)
                .grow(1.)
                .min_w(0.)
                .pl(10.)
                .gap(8.)
                .hover(CLEAR)
                .help(name.to_owned())
                .child(col().w(20.).h(36.).child(
                    el().size(20., 20.).center().child(provider_icon(
                        parsed.provider,
                        active,
                        true,
                        p,
                    )),
                ))
                .child(desc)
                .on_press(move |s: &mut Workspace| {
                    s.picker_page = 0;
                    s.choose(&n)
                }),
        )
        .child(
            glyph(
                format!("alias-{name}"),
                "Edit cluster alias",
                &i::GROUP_EDIT,
                p,
            )
            .size(18., 18.)
            .group_opacity(0., 1.)
            .on_press(move |s: &mut Workspace| {
                s.manager.alias = Some(edit.clone());
                s.manager.alias_text = TextEdit::new(val(&s.manager.aliases, &edit))
            }),
        );
    if !val(&m.aliases, name).is_empty() {
        let reset = name.to_owned();
        r = r.child(
            glyph(
                format!("reset-alias-{name}"),
                "Reset to original name",
                &i::RELOAD,
                p,
            )
            .size(18., 18.)
            .group_opacity(0., 1.)
            .on_press(move |s: &mut Workspace| {
                s.group_change(
                    Method::Delete,
                    &format!("cluster-aliases/{}", engine::enc(&reset)),
                    Value::Null,
                );
            }),
        );
    }
    let mut status = row().center_y().px(8.).gap(5.);
    if opened && !active {
        status = status.child(dot(6., p.blue).help("Cluster is open in a tab"));
    }
    status = status.child(connection(s, name, p));
    if let Some(ms) = m.status(name)["responseTimeMs"].as_u64() {
        status = status.child(label(
            format!("{ms}ms"),
            11.,
            400.,
            if active { WHITE.alpha(0.8) } else { p.dim },
        ));
    }
    r = r.child(status);
    if grouped {
        let n = name.to_owned();
        r = r.child(
            glyph(format!("unassign-{name}"), "Remove from group", &i::X, p)
                .group_opacity(0., 1.)
                .on_press(move |s: &mut Workspace| s.assign_group(&n, 0)),
        )
    }
    r.child(
        glyph(format!("assign-{name}"), "Move to group", &i::GROUP_DRAG, p)
            .h(48.)
            .group_opacity(0., 1.)
            .on_press(move |s: &mut Workspace| s.manager.assign = Some(mov.clone()))
            .on_drag(move |s: &mut Workspace, g, tx| {
                if g.phase != Phase::Up || g.cancelled() {
                    return;
                }
                if g.dx.abs() + g.dy.abs() < 5. {
                    s.manager.assign = Some(drag.clone());
                    return;
                }
                let [x, y] = g.window_point();
                for id in s
                    .manager
                    .groups
                    .iter()
                    .filter_map(|row| row["id"].as_u64())
                    .chain(grouped.then_some(0))
                {
                    let name = drag.clone();
                    tx.read_layout(
                        format!("drop-group-{id}"),
                        move |s: &mut Workspace, rect, _| {
                            if let Some([l, t, w, h]) = rect
                                && x >= l
                                && x < l + w
                                && y >= t
                                && y < t + h
                                && s.picker_page == 1
                            {
                                s.assign_group(&name, id)
                            }
                        },
                    );
                }
            }),
    )
}

fn title(name: &str, svg: &'static Icon, p: P) -> El {
    row()
        .w_full()
        .h(24.)
        .center_y()
        .gap(6.)
        .child(pic(svg, 13., p.sub))
        .child(label(name, 11.5, 600., p.sub))
}
fn check(on: bool, p: P) -> El {
    el().size(14., 14.)
        .radius(3.)
        .border(1., if on { p.blue } else { p.dim })
        .fill(if on { p.blue } else { CLEAR })
        .center()
        .child(label(if on { "✓" } else { "" }, 11., 600., WHITE))
}
fn cloud(s: &Workspace, p: P, width: f32, _height: f32) -> El {
    let m = &s.manager;
    let active = m.provider;
    let mut tabs = row().w_full().h(39.).px(12.).gap(4.).center_y().fill(p.win);
    for (n, (name, svg, w)) in [
        ("AWS", &i::AWS, 68.),
        ("GCP", &i::GCP, 66.),
        ("Azure", &i::AZURE, 75.),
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
            let mut form = col()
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
                        .radius(6.)
                        .fill(p.ctrl)
                        .center_y()
                        .child(
                            field(
                                &m.portal,
                                "portal-url",
                                "https://my-org.awsapps.com/start",
                                p,
                                28.,
                            )
                            .px(10.)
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
                        .border(1., p.line)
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
                login.opacity(0.5).focusable(false)
            }))
        }
        let sessions = list(&m.auth["aws"], "sessions");
        if sessions.is_empty() {
            left=left.child(el().h(if m.add_sso {10.}else{8.})).child(text("No AWS access portals yet. Add one with +, or run aws configure sso in a terminal. Portals in ~/.aws/config appear here automatically.").wrap().font(TextStyle::new(12.5,400.).lh(18.75)).color(p.dim).w_full().h(66.).px(8.).py(14.))
        }
        for (index, session) in sessions.iter().enumerate() {
            let url = val(session, "startUrl").to_owned();
            let region = val(session, "region").to_owned();
            let u = url.clone();
            let menu = url.clone();
            let current_label = val(session, "label").to_owned();
            let connect = url.clone();
            let title = if val(session, "label").is_empty() {
                &url
            } else {
                val(session, "label")
            };
            left = left.child(
                row()
                    .w_full()
                    .center_y()
                    .h(38.)
                    .gap(6.)
                    .child(
                        btn(format!("accounts-{index}"), title, p)
                            .grow(1.)
                            .on_press(move |s: &mut Workspace| s.accounts(&u)),
                    )
                    .child(
                        btn(
                            format!("sso-{index}"),
                            if session["isValid"] == true {
                                "Reconnect"
                            } else {
                                "Sign in"
                            },
                            p,
                        )
                        .on_press(move |s: &mut Workspace| {
                            s.manager.add_sso = false;
                            s.sso(&connect, &region)
                        }),
                    )
                    .child(
                        glyph(format!("manage-sso-{index}"), "Manage portal", &i::MORE, p)
                            .on_press(move |s: &mut Workspace| {
                                s.manager.portal_confirm = None;
                                s.manager.portal_label = TextEdit::new(current_label.clone());
                                s.manager.portal_menu =
                                    if s.manager.portal_menu.as_ref() == Some(&menu) {
                                        None
                                    } else {
                                        Some(menu.clone())
                                    }
                            }),
                    ),
            );
            if m.portal_menu.as_ref() == Some(&url) {
                if let Some(remove) = m.portal_confirm {
                    left = left.child(
                        row()
                            .w_full()
                            .h(38.)
                            .center_y()
                            .gap(6.)
                            .child(
                                label(
                                    if remove {
                                        "Remove this portal?"
                                    } else {
                                        "Sign out of this AWS portal?"
                                    },
                                    12.,
                                    500.,
                                    p.fg,
                                )
                                .grow(1.),
                            )
                            .child(
                                btn("cancel-sso-action", "Cancel", p)
                                    .on_press(|s: &mut Workspace| s.manager.portal_confirm = None),
                            )
                            .child(
                                btn("confirm-sso-action", "Confirm", p)
                                    .on_press(|s: &mut Workspace| s.portal_action("confirm")),
                            ),
                    );
                } else {
                    left = left.child(
                        row()
                            .w_full()
                            .h(36.)
                            .gap(6.)
                            .center_y()
                            .child(
                                field(&m.portal_label, "portal-label", "Portal label", p, 28.)
                                    .grow(1.)
                                    .on_edit(|s: &mut Workspace| &mut s.manager.portal_label),
                            )
                            .child(
                                btn("save-portal-label", "Save", p)
                                    .on_press(|s: &mut Workspace| s.portal_action("save")),
                            ),
                    );
                    let mut bar =
                        row()
                            .h(32.)
                            .gap(6.)
                            .center_y()
                            .child(
                                btn("refresh-portal", "Refresh", p)
                                    .on_press(|s: &mut Workspace| s.portal_action("refresh")),
                            )
                            .child(btn("signout-portal", "Sign out", p).on_press(
                                |s: &mut Workspace| s.manager.portal_confirm = Some(false),
                            ));
                    if session["managed"] == true {
                        bar =
                            bar.child(btn("remove-portal", "Remove", p).on_press(
                                |s: &mut Workspace| s.manager.portal_confirm = Some(true),
                            ))
                    }
                    left = left.child(bar);
                }
            }
            if let Some(accounts) = m.accounts.get(&url) {
                for a in accounts {
                    let account = val(a, "accountId").to_owned();
                    let src = url.clone();
                    let selected = m.chosen.get(&url).is_some_and(|ids| ids.contains(&account));
                    left = left.child(
                        area(format!("account-{index}-{account}"), "Choose account", p)
                            .w_full()
                            .h(28.)
                            .gap(6.)
                            .child(check(selected, p))
                            .child(label(
                                format!("{}  {account}", val(a, "accountName")),
                                12.,
                                400.,
                                p.fg,
                            ))
                            .on_press(move |s: &mut Workspace| {
                                let set = s.manager.chosen.entry(src.clone()).or_default();
                                if !set.remove(&account) {
                                    set.insert(account.clone());
                                }
                            }),
                    )
                }
            }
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
        let state = match val(auth, "state") {
            "active" => "Signed in",
            "expired" => "Sign-in expired",
            "signed_out" => "Not signed in",
            "unavailable" => "CLI not installed",
            _ => "Checking sign-in…",
        };
        let mut status = row()
            .w_full()
            .h(37.)
            .center_y()
            .gap(9.)
            .px(10.)
            .fill(p.card)
            .radius(6.)
            .child(dot(8., if signed { p.green } else { p.orange }))
            .child(label(state, 12.5, 500., p.fg))
            .child(space());
        if signed && !val(auth, "identity").is_empty() {
            status = status.child(label(val(auth, "identity"), 12., 400., p.sub));
        }
        if !signed {
            status = status.child(
                btn("provider-login", "Sign in", p).on_press(|s: &mut Workspace| s.sign_in(None)),
            )
        }
        left = left
            .child(title(
                if active == 1 { "Google Cloud" } else { "Azure" },
                svg,
                p,
            ))
            .child(el().h(8.))
            .child(status)
            .child(el().h(12.))
            .child(hline(p))
            .child(el().h(12.));
        if !signed && !val(auth, "cliInstallHint").is_empty() {
            left = left.child(label(val(auth, "cliInstallHint"), 12., 400., p.sub));
        }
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
    if let Some((_, job)) = &m.job {
        let link = if val(job, "url").is_empty() {
            val(job, "verificationUrl")
        } else {
            val(job, "url")
        };
        if link.starts_with("https://") {
            let link = link.to_string();
            left = left.child(
                btn("open-login", "Open sign-in page", p)
                    .help(link.clone())
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                        if tx.open_url(&link).is_err() {
                            s.manager.error = "Could not open sign-in page.".into()
                        }
                    }),
            );
        }
        left = left.child(
            row()
                .h(34.)
                .center_y()
                .w_full()
                .child(
                    label(
                        format!(
                            "Waiting for approval… {} {}",
                            val(job, "userCode"),
                            val(job, "code")
                        ),
                        12.,
                        500.,
                        p.fg,
                    )
                    .grow(1.),
                )
                .child(
                    btn("cancel-login", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.poll_login(true)),
                ),
        )
    }
    let sources = &m.sources[active];
    if active == 0 && sources.is_empty() {
        left = left.child(label("No AWS profiles found", 12., 400., p.sub))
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
            group = group.child(
                row()
                    .w_full()
                    .center_y()
                    .h(32.)
                    .px(6.)
                    .gap(4.)
                    .fill(p.card)
                    .radius(7.)
                    .child(
                        area(format!("select-{origin}"), "Select all profiles", p)
                            .size(22., 22.)
                            .center()
                            .child(if chosen > 0 && !all {
                                el().size(14., 14.)
                                    .radius(3.)
                                    .fill(p.dim)
                                    .center()
                                    .child(el().size(8., 2.).fill(p.card))
                            } else {
                                check(all, p)
                            })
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
                            .grow(1.)
                            .h(32.)
                            .gap(8.)
                            .pr(4.)
                            .child(el().size(22., 22.).center().child(pic(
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
                    ),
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
            let mut item = area(format!("source-{}-{id}", PROVIDERS[active]), name, p)
                .w_full()
                .h(if active == 0 { 48. } else { 32. })
                .gap(10.)
                .pl(10.)
                .pr(8.)
                .radius(7.)
                .fill(if on { p.blue.alpha(0.18) } else { p.card })
                .hover(if on { p.blue.alpha(0.18) } else { p.card })
                .child(check(on, p));
            if active == 0 {
                let profile = id.clone();
                item = item.child(
                    col()
                        .grow(1.)
                        .child(label(name, 12.5, 500., p.fg))
                        .child(label(val(src, "region"), 11., 400., p.sub)),
                );
                if src["isSso"] == true || src["ssoStartUrl"].is_string() {
                    item = item.child(
                        btn(format!("login-{id}"), "Sign in", p)
                            .on_press(move |s: &mut Workspace| s.sign_in(Some(&profile))),
                    )
                }
            } else {
                item = item.child(label(name, 12.5, 500., p.fg)).child(label(
                    if active == 1 {
                        val(src, "id")
                    } else {
                        val(src, "state")
                    },
                    11.,
                    400.,
                    if active == 1 { p.sub } else { p.green },
                ))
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
    let ready = !m.selected[active].is_empty()
        || (active == 0 && m.chosen.values().any(|ids| !ids.is_empty()));
    let mut discover = area("discover", "Discover Clusters", p)
        .w(150.)
        .h(28.)
        .gap(6.)
        .center()
        .fill(p.blue.alpha(if ready { 1. } else { 0.45 }))
        .child(pic(&i::CLOUD_SEARCH, 14., WHITE))
        .child(label("Discover Clusters", 12.5, 500., WHITE));
    if ready {
        discover = discover.on_press(Workspace::discover)
    }
    let mut buttons = row().w_full().h(48.).center_y().px(16.).gap(7.);
    if m.discovering() {
        buttons = buttons
            .child(btn("stop-discovery", "Stop discovery", p).on_press(Workspace::stop_discovery))
    } else {
        buttons = buttons.child(discover)
    }
    if m.results.iter().any(|v| m.importable(v)) && !m.discovering() {
        buttons = buttons.child(
            btn(
                "import-all",
                &format!(
                    "Import All ({})",
                    m.results.iter().filter(|v| m.importable(v)).count()
                ),
                p,
            )
            .on_press(|s: &mut Workspace| s.review_import(None)),
        )
    }
    let mut right = fill()
        .min_w(0.)
        .child(
            row()
                .w_full()
                .h(43.)
                .px(16.)
                .gap(7.)
                .center_y()
                .child(pic(&i::CLOUD_EMPTY, 16., p.blue))
                .child(label("Discovered Clusters", 15., 600., p.fg))
                .child(space())
                .child(label(&m.message, 11.5, 400., p.sub)),
        )
        .child(hline(p));
    if let Some(last) = m.last_discovered() {
        right = right.child(
            row()
                .h(28.)
                .w_full()
                .center_y()
                .px(16.)
                .child(label(format!("Last discovered {last}"), 11.5, 400., p.sub))
                .child(space())
                .child(label(m.results.len().to_string(), 11.5, 500., p.sub)),
        );
    }
    right = right.child(buttons).child(hline(p));
    if let Some(rows) = &m.importing {
        let mut review = col().w_full().gap(8.).padding(14.).child(label(
            "Import into your kubeconfig?",
            14.,
            600.,
            p.fg,
        ));
        for req in rows {
            review = review.child(label(
                format!(
                    "{} · {} · {}",
                    val(req, "provider"),
                    val(req, "name"),
                    val(req, "region")
                ),
                12.,
                400.,
                p.fg,
            ))
        }
        right = right.child(scroll("review-import", review)).child(
            row()
                .h(44.)
                .gap(8.)
                .child(
                    btn("cancel-import", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.manager.importing = None),
                )
                .child(btn("confirm-import", "Import", p).on_press(Workspace::confirm_import)),
        )
    } else if m.results.is_empty() {
        right = right.child(
            fill()
                .center()
                .child(pic(&i::CLOUD_EMPTY, 40., p.dim.alpha(0.5)))
                .child(el().h(12.))
                .child(label(
                    if m.discovering() {
                        "Discovering clusters…"
                    } else {
                        "No clusters discovered yet"
                    },
                    13.,
                    500.,
                    p.sub,
                ))
                .child(el().h(4.))
                .child(label(
                    "Select accounts and click Discover",
                    12.,
                    400.,
                    p.dim,
                )),
        )
    } else {
        let mut rows = col().w_full().padding(10.).gap(7.);
        for (index, r) in m.results.iter().enumerate() {
            let mut heading = row()
                .w_full()
                .h(34.)
                .center_y()
                .gap(6.)
                .child(label(val(r, "name"), 13., 600., p.fg).grow(1.));
            if m.importable(r) {
                heading = heading.child(
                    btn(format!("import-{index}"), "Import", p)
                        .on_press(move |s: &mut Workspace| s.review_import(Some(index))),
                )
            } else {
                heading = heading.child(label(
                    if m.imported(r) {
                        "Imported"
                    } else {
                        "Access denied"
                    },
                    12.,
                    500.,
                    p.sub,
                ))
            }
            let mut card = col()
                .w_full()
                .fill(p.card)
                .padding(10.)
                .radius(8.)
                .child(heading)
                .child(label(
                    [
                        "provider",
                        "region",
                        "projectId",
                        "accountId",
                        "resourceGroup",
                        "version",
                        "status",
                        "accessError",
                    ]
                    .into_iter()
                    .map(|k| val(r, k))
                    .filter(|v| !v.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                    11.5,
                    400.,
                    p.sub,
                ));
            for role in list(r, "availableRoles").iter().filter_map(Value::as_str) {
                let id = val(r, "id").to_owned();
                let role = role.to_owned();
                let selected = m
                    .roles
                    .get(&id)
                    .map(String::as_str)
                    .or_else(|| r["availableRoles"][0].as_str())
                    == Some(&role);
                card = card.child(
                    area(format!("role-{index}-{role}"), &role, p)
                        .h(26.)
                        .gap(6.)
                        .child(check(selected, p))
                        .child(label(&role, 12., 400., p.fg))
                        .on_press(move |s: &mut Workspace| {
                            s.manager.roles.insert(id.clone(), role.clone());
                        }),
                )
            }
            rows = rows.child(card)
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
            .child(el().w(1.).h_full().fill(p.line))
            .child(right),
    )
}
