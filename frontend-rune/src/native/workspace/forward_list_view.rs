//! Port-forwards list in Network. Row IDs identify commands and disclosures.
//! The ordinal in each UI key is the index in the original response.
use super::*;

static PLAY: Icon = Icon {
    name: "pf-play",
    view: 15.,
    body: r#"<path d="M4.5 2.5 12 7.5 4.5 12.5Z" fill="none" stroke="currentColor" stroke-linejoin="round"/>"#,
};
static STOP: Icon = Icon {
    name: "pf-stop",
    view: 15.,
    body: r#"<rect x="3.5" y="3.5" width="8" height="8" rx=".5" stroke="currentColor" fill="none"/>"#,
};
static EXTERNAL: Icon = Icon {
    name: "pf-external",
    view: 15.,
    body: r#"<path d="M6.5 3.5h-3a1 1 0 0 0-1 1v7a1 1 0 0 0 1 1h7a1 1 0 0 0 1-1v-3m-3-6h4v4m0-4-6 6" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

fn small(key: &str, title: &str, busy: bool, p: P) -> El {
    area(key, title, p)
        .center()
        .px(9.)
        .h(24.)
        .fill(p.ctrl)
        .disabled(busy)
        .opacity(if busy { 0.4 } else { 1. })
        .child(label(title, 11.5, 500., p.fg))
}

fn toolbar(f: &Panel, p: P, active: usize, total: usize, selected: &str) -> El {
    let q = &f.network.forwards.query;
    let busy = f.pending.is_some();
    let name = if selected.is_empty() {
        "All namespaces"
    } else {
        selected
    };
    let mut tools = row()
        .w_full()
        .center_y()
        .flex_wrap()
        .gap(8.)
        .child(
            row()
                .w(155.)
                .grow(1.)
                .max_w(245.)
                .h(28.)
                .px(9.)
                .fill(p.ctrl)
                .radius(7.)
                .child(
                    field(q, "pf-filter", "Filter by name or port", p, 28.)
                        .label("Filter forwards")
                        .on_edit(|s: &mut Workspace| &mut s.panel.network.forwards.query),
                ),
        )
        .child(
            area("pf-namespace", "Filter by namespace", p)
                .h(28.)
                .max_w(210.)
                .px(9.)
                .gap(8.)
                .radius(7.)
                .fill(p.ctrl)
                .child(label(name, 12.5, 400., p.fg).help(name.to_owned()))
                .child(pic(&i::DOWN, 12., p.sub))
                .on_press(|s: &mut Workspace| {
                    let pf = &mut s.panel.network.forwards;
                    pf.menu = !pf.menu;
                }),
        )
        .child(label(format!("{active} active · {total} total"), 12., 400., p.sub).grow(1.));
    if active > 0 {
        tools = tools.child(small("stop-all", "Stop all", busy, p).on_press(
            |s: &mut Workspace| {
                let pf = &mut s.panel.network.forwards;
                pf.menu = false;
                pf.form = None;
                pf.confirm = true;
            },
        ));
    }
    tools.child(
        area("pf-new", "New forward", p)
            .h(24.)
            .px(9.)
            .gap(6.)
            .fill(p.blue)
            .hover(p.blue)
            .disabled(busy)
            .opacity(if busy { 0.4 } else { 1. })
            .child(pic(&i::PLUS, 14., WHITE))
            .child(label("New forward", 11.5, 500., WHITE))
            .on_press(|s: &mut Workspace| s.configure_forward(None)),
    )
}

fn namespace_menu(values: &[String], selected: &str, p: P) -> El {
    let mut items = col().w_full().gap(2.);
    for value in std::iter::once("").chain(values.iter().map(String::as_str)) {
        let title = if value.is_empty() {
            "All namespaces"
        } else {
            value
        };
        let ns = value.to_owned();
        items = items.child(
            area(format!("pf-ns-{value}"), title, p)
                .h(27.)
                .w_full()
                .px(9.)
                .gap(6.)
                .fill(if selected == value {
                    p.blue.alpha(0.13)
                } else {
                    CLEAR
                })
                .child(
                    label(title, 12.5, 400., p.fg)
                        .grow(1.)
                        .help(title.to_owned()),
                )
                .on_press(move |s: &mut Workspace| {
                    let pf = &mut s.panel.network.forwards;
                    pf.namespace = ns.clone();
                    pf.menu = false;
                }),
        );
    }
    col()
        .key("pf-namespace-options")
        .w_full()
        .h(((values.len() + 1) as f32 * 29. + 8.).min(156.))
        .padding(4.)
        .radius(8.)
        .fill(p.card)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(items)
}

fn confirm(f: &Panel, active: usize, p: P) -> El {
    let busy = f.pending.is_some();
    row()
        .w_full()
        .gap(8.)
        .center_y()
        .flex_wrap()
        .padding(14.)
        .radius(10.)
        .fill(p.card)
        .child(
            text(format!(
                "Stop all {active} active forwards in this cluster, across all namespaces?"
            ))
            .font(TextStyle::new(13., 400.).lh(18.))
            .color(p.fg)
            .wrap()
            .w(270.)
            .grow(1.),
        )
        .child(
            small("cancel-confirm", "Cancel", busy, p)
                .on_press(|s: &mut Workspace| s.panel.network.forwards.confirm = false),
        )
        .child(
            small("confirm", "Stop all forwards", busy || active == 0, p)
                .on_press(Workspace::stop_visible_cluster_forwards),
        )
}

fn empty(loaded: bool, total: usize, p: P) -> El {
    let title = if !loaded {
        "Loading forwards…"
    } else if total > 0 {
        "No matching forwards"
    } else {
        "No port forwards"
    };
    let mut content = col()
        .w_full()
        .py(58.)
        .px(12.)
        .gap(6.)
        .center()
        .child(label(title, 14., 650., p.fg));
    if loaded && total == 0 {
        content = content.child(label(
            "Choose New forward or select Forward on a pod or Service port.",
            13.,
            400.,
            p.sub,
        ));
    }
    scroll(content)
}

fn created(stamp: &str) -> String {
    let Ok(t) = time::OffsetDateTime::parse(stamp, &time::format_description::well_known::Rfc3339)
    else {
        return stamp.to_owned();
    };
    let t = time::UtcOffset::local_offset_at(t)
        .ok()
        .and_then(|offset| t.checked_to_offset(offset))
        .unwrap_or(t);
    format!(
        "{:02}/{:02}/{}, {:02}:{:02}:{:02}",
        t.day(),
        t.month() as u8,
        t.year(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

fn property(name: &str, value: &str, p: P) -> El {
    row()
        .w_full()
        .gap(12.)
        .child(label(name, 12., 400., p.sub).w(55.))
        .child(
            text(value.to_owned())
                .wrap()
                .font(TextStyle::new(12., 400.).lh(16.))
                .color(p.fg)
                .w(0.)
                .grow(1.),
        )
}

fn destination(f: &Panel, n: usize, r: &Value, p: P) -> El {
    let id = val(r, "id").to_owned();
    let expanded = f.network.forwards.expanded.contains(&id);
    let name = val(r, "name");
    let pod = val(r, "podName");
    let active = r["active"] == true;
    let mut dest = col().w(0.).min_w(0.).grow(1.).px(12.).child(
        area(format!("pf-details-{n}"), "Forward details", p)
            .gap(4.)
            .h(18.)
            .w_full()
            .help("Forward details")
            .child(pic(if expanded { &i::DOWN } else { &i::RIGHT }, 10., p.dim))
            .child(label(name, 13., 600., p.fg).help(name.to_owned()))
            .on_press(move |s: &mut Workspace| {
                let open = &mut s.panel.network.forwards.expanded;
                if !open.remove(&id) {
                    open.insert(id.clone());
                }
            }),
    );
    if expanded {
        let mut details = col()
            .w_full()
            .max_w(340.)
            .py(10.)
            .gap(5.)
            .child(property("Cluster", val(r, "cluster"), p))
            .child(property("Created", &created(val(r, "createdAt")), p));
        if !pod.is_empty() {
            details = details.child(property(
                if active { "Pod" } else { "Last pod" },
                &format!("{pod}:{}", num(r, "remotePort")),
                p,
            ));
        }
        dest = dest.child(details);
    } else {
        let kind = val(r, "kind");
        let caption = if kind == "Service" && active && !pod.is_empty() {
            format!("{kind} · {pod}")
        } else {
            kind.to_owned()
        };
        dest = dest.child(
            label(&caption, 11.5, 400., p.sub)
                .pt(3.)
                .help(caption.clone()),
        );
    }
    dest
}

fn address(n: usize, r: &Value, p: P) -> El {
    let port = num(r, "localPort");
    let addr = format!("127.0.0.1:{port}");
    let cell = row().w(194.).px(12.).center_y().gap(5.);
    if r["active"] != true || !(1..=65535).contains(&port) {
        return cell.child(mono(
            if port == 0 { "Auto" } else { &addr },
            12.,
            400.,
            p.fg,
        ));
    }
    let id = val(r, "id").to_owned();
    let tip = if matches!(num(r, "port"), 443 | 8443) {
        "Open HTTPS in browser"
    } else {
        "Open HTTP in browser"
    };
    cell.child(
        area(format!("open-forward-{n}"), tip, p)
            .gap(5.)
            .h(24.)
            .help(tip)
            .child(mono(&addr, 12., 400., p.blue))
            .child(pic(&EXTERNAL, 14., p.blue))
            .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                if let Some(url) = s.forward_url(&id) {
                    if let Err(e) = tx.open_url(&url) {
                        s.panel.error = e.to_string()
                    }
                }
            }),
    )
    .child(
        tool(&format!("copy-forward-{n}"), "Copy address", &i::COPY, p)
            .size(22., 22.)
            .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(addr.clone())),
    )
}

fn ports(r: &Value, p: P) -> El {
    let port = num(r, "port");
    let remote = num(r, "remotePort");
    let mut cell =
        row()
            .w(137.)
            .px(12.)
            .center_y()
            .gap(5.)
            .child(mono(port.to_string(), 12., 400., p.fg));
    if remote > 0 && remote != port {
        cell =
            cell.child(pic(&i::NEXT, 15., p.fg))
                .child(mono(remote.to_string(), 12., 400., p.fg));
    }
    cell
}

fn actions(f: &Panel, n: usize, r: &Value, p: P) -> El {
    let busy = f.pending.is_some() || r["busy"] == true;
    let active = r["active"] == true;
    let control = |key: &str, title: &str, icon: &'static Icon| {
        area(
            format!("{key}-{n}"),
            &format!("{title} {}", val(r, "name")),
            p,
        )
        .help(title.to_owned())
        .size(28., 28.)
        .center()
        .child(pic(icon, 15., p.sub))
        .disabled(busy)
        .opacity(if busy { 0.4 } else { 1. })
    };
    let manage = |key: &str, title: &str, icon: &'static Icon, action: &'static str| {
        let id = val(r, "id").to_owned();
        control(key, title, icon).on_press(move |s: &mut Workspace| s.update_forward(&id, action))
    };
    let mut group = row().center_y().w(142.).px(12.).gap(2.).child(space());
    if active {
        group = group.child(manage(
            "restart-forward",
            "Restart",
            &i::BULK_REFRESH,
            "restart",
        ));
    }
    let id = val(r, "id").to_owned();
    group
        .child(if active {
            manage("switch-forward", "Stop", &STOP, "stop")
        } else {
            manage("switch-forward", "Start", &PLAY, "start")
        })
        .child(
            control("pf-edit", "Change local port", &i::EDIT)
                .on_press(move |s: &mut Workspace| s.configure_forward(Some(&id))),
        )
        .child(manage(
            "remove-forward",
            "Remove forward",
            &i::BULK_DELETE,
            "remove",
        ))
}

fn table(f: &Panel, p: P, width: f32, items: Vec<(usize, &Value)>) -> El {
    let mut header = row().w_full().h(36.).center_y().fill(p.bar).child(
        label("Destination", 12., 500., p.sub)
            .w(0.)
            .min_w(0.)
            .grow(1.)
            .px(12.),
    );
    for (name, size) in [
        ("Namespace", 123.),
        ("Local address", 194.),
        ("Target port", 137.),
        ("Status", 111.),
        ("", 142.),
    ] {
        header = header.child(label(name, 12., 500., p.sub).w(size).px(12.));
    }
    let mut rows = col().w_full();
    for (n, r) in items {
        let active = r["active"] == true;
        let status = if r["busy"] == true {
            "Updating…"
        } else if active {
            "Active"
        } else {
            "Stopped"
        };
        let ns = val(r, "namespace");
        let item = row()
            .key(format!("pf-row-{n}"))
            .w_full()
            .py(10.)
            .center_y()
            .hover(p.hover)
            .child(destination(f, n, r, p))
            .child(
                label(ns, 13., 400., p.fg)
                    .w(123.)
                    .px(12.)
                    .help(ns.to_owned()),
            )
            .child(address(n, r, p))
            .child(ports(r, p))
            .child(
                row()
                    .w(111.)
                    .px(12.)
                    .center_y()
                    .gap(6.)
                    .child(dot(7., if active { p.green } else { p.dim }))
                    .child(label(status, 12., 400., p.fg)),
            )
            .child(actions(f, n, r, p));
        rows = rows.child(thin_line(hair(p))).child(item);
    }
    // Keep headings aligned while narrow panes scroll the whole table horizontally.
    row()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll_x()
        .radius(10.)
        .clip_rounded(10.)
        .child(
            col()
                .w(width.max(893.))
                .h_full()
                .fill(p.card)
                .child(header)
                .child(
                    fill()
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(rows),
                ),
        )
}

pub(super) fn render(f: &Panel, p: P, width: f32) -> El {
    let pf = &f.network.forwards;
    let namespaces = f.forward_namespaces();
    let selected = if namespaces.contains(&pf.namespace) {
        pf.namespace.as_str()
    } else {
        ""
    };
    let active = f.live_forwards().len();
    let total = f.forward_total();
    let mut panel = fill()
        .gap(12.)
        .child(toolbar(f, p, active, total, selected));
    if pf.menu {
        panel = panel.child(namespace_menu(&namespaces, selected, p));
    }
    if pf.confirm {
        panel = panel.child(confirm(f, active, p));
    }
    if pf.form.is_some() {
        panel = panel.child(forward_form_view::render(f, p, width));
    }
    let items = f.forward_rows();
    let body = panel.child(if items.is_empty() {
        empty(
            f.data["portForwards"].is_array() || !f.error.is_empty(),
            total,
            p,
        )
    } else {
        table(f, p, width, items)
    });
    forward_form_view::with_menu(body, f, p, width)
}
