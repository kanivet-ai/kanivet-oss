use super::*;
#[path = "forward_form_view.rs"]
mod forward_form_view;
#[path = "forward_list_view.rs"]
mod forward_list_view;
#[path = "network_coverage.rs"]
mod network_coverage;
#[path = "network_picker.rs"]
mod network_picker;
#[path = "network_ports.rs"]
mod network_ports;
use actions::network::{PROTOCOLS, Tab, title};
use inventory::num;
use network_picker::{picker, target_input, target_text};

fn choice(key: &str, name: &str, active: bool, p: P) -> El {
    area(key, name, p)
        .h(27.)
        .px(10.)
        .center()
        .fill(if active { p.card } else { CLEAR })
        .child(label(name, 12., 500., if active { p.fg } else { p.sub }))
}
fn text_line(msg: impl Into<String>, p: P) -> El {
    text(msg.into())
        .wrap()
        .w_full()
        .font(TextStyle::new(12.5, 400.).lh(18.))
        .color(p.sub)
}
fn scroll(content: El) -> El {
    fill().scroll(ScrollSpec::default()).child(content)
}
fn warnings(mut body: El, v: &Value, p: P) -> El {
    if let Some(message) = v["enforcer"].as_str().filter(|v| !v.is_empty()) {
        body = body.child(text_line(message, p));
    }
    for message in list(v, "warnings").iter().filter_map(Value::as_str) {
        body = body.child(text_line(message, p).color(p.orange));
    }
    body
}

pub(super) fn page(
    s: &Workspace,
    p: P,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    window: (f32, f32),
) -> El {
    let f = &s.panel;
    let strip = preview_strip(s, p);
    let panel = col()
        .key("workspace-panel")
        .role("dialog")
        .label("Network")
        .modal(true, |s: &mut Workspace| s.panel_close())
        .absolute(x, y)
        .size(width, height)
        .fill(p.bg)
        .child(strip)
        .child(hline(p))
        .child(render(f, p, width, forward_count(s)));
    if let Some(menu) = overlay(s, p, window) {
        el().size(window.0, window.1)
            .absolute(0., 0.)
            .child(panel)
            .child(menu)
    } else {
        attach_picker(panel, f, p, width, window)
    }
}
fn preview_strip(s: &Workspace, p: P) -> El {
    let split = |key: &str, title: &str, icon: &'static Icon, horizontal: bool| {
        area(key, title, p)
            .help(title.to_owned())
            .size(26., 26.)
            .center()
            .child(pic(icon, 15., p.sub))
            .disabled(s.network_locked())
            .on_press(move |s: &mut Workspace| s.pin_network(Some(horizontal)))
    };
    row()
        .w_full()
        .h(35.)
        .pl(8.)
        .pr(6.)
        .center_y()
        .fill(p.win)
        .child(
            row()
                .key("net-preview")
                .role("tab")
                .label("Network")
                .checked(true)
                .on_double_press(|s: &mut Workspace| s.pin_network(None))
                .center_y()
                .size(124., 27.)
                .pl(9.5)
                .pr(5.)
                .radius(7.)
                .fill(p.card)
                .box_shadow(tab_shadow(true, p))
                .child(pic(&i::NETWORK, 13., p.blue))
                .child(el().w(7.))
                .child(row().pt(1.).child(
                    label("Network", 12., 400., p.fg).font(TextStyle::new(12., 400.).italic()),
                ))
                .child(space())
                .child(
                    area("net-pin", "Pin preview Network", p)
                        .help("Pin this tab to keep it open when you select another resource")
                        .size(20., 20.)
                        .center()
                        .child(pic(&i::PIN, 15., p.sub))
                        .disabled(s.network_locked())
                        .on_press(|s: &mut Workspace| s.pin_network(None)),
                )
                .child(el().w(3.))
                .child(
                    area(
                        if s.panel.page == Chat {
                            "net-background-close"
                        } else {
                            "panel-close"
                        },
                        "Close",
                        p,
                    )
                    .size(16., 20.)
                    .center()
                    .child(pic(&i::X, 12., p.dim))
                    .on_press(|s: &mut Workspace| s.panel_close()),
                ),
        )
        .child(space())
        .child(vert(p, 26.))
        .child(el().w(6.))
        .child(split(
            "net-split-v",
            "Split Vertical (⌘\\)",
            &i::SPLIT,
            false,
        ))
        .child(el().w(2.))
        .child(split(
            "net-split-h",
            "Split Horizontal (⌘⇧\\)",
            &i::HSPLIT,
            true,
        ))
}

pub(super) fn path_backdrop(s: &Workspace, f: &Panel, p: P, center: Bounds, w: f32, h: f32) -> El {
    let (x, y, width, height) = if center.w >= 610. {
        (center.x, 44., center.w, h - 44.)
    } else {
        let width = (w - 64.).min(1180.);
        let height = (h - 80.).min(890.);
        ((w - width) / 2., (h - height) / 2., width, height)
    };
    col()
        .absolute(x, y)
        .size(width, height)
        .key("net-draft-backdrop")
        .fill(p.bg)
        .inert()
        .a11y_hidden()
        .child(preview_strip(s, p))
        .child(hline(p))
        .child(render(f, p, width, s.forwards.count(&f.cluster)))
}

fn forward_count(s: &Workspace) -> usize {
    let f = &s.panel;
    if f.network.tab == Tab::Forwards && f.data["portForwards"].is_array() {
        f.live_forwards().len()
    } else {
        s.forwards.count(&f.cluster)
    }
}
fn attach_picker(panel: El, f: &Panel, p: P, width: f32, window: (f32, f32)) -> El {
    if f.network.tab == Tab::Path && f.network.picker.is_some() && f.pending.is_none() {
        picker(panel, f, p, width)
    } else if let Some(menu) = network_ports::popup(f, p, window) {
        panel.child(menu)
    } else {
        panel
    }
}
pub(in crate::view) fn overlay(s: &Workspace, p: P, window: (f32, f32)) -> Option<El> {
    if s.panel.network.review.is_some() {
        Some(probe_review(s, p, window))
    } else if s.panel.network.namespace_menu {
        Some(namespace_popup(&s.panel, p, window))
    } else {
        None
    }
}
pub(in crate::view) fn embedded(s: &Workspace, p: P, width: f32, height: f32, head: El) -> El {
    let locked = s.network_locked();
    let mut panel = col()
        .key("workspace-panel")
        .size(width, height)
        .fill(p.bg)
        .child(if locked { head.inert() } else { head })
        .child(hline(p))
        .child(render(&s.panel, p, width, forward_count(s)));
    if locked {
        panel = panel.modal(true, |_: &mut Workspace| {});
    }
    attach_picker(panel, &s.panel, p, width, (width, height))
}
pub(in crate::view) fn tab(s: &Workspace, p: P, pane: Id) -> El {
    let active = s.network_on(pane);
    let preview = if active {
        s.panel.network.preview
    } else {
        s.grid.network.as_ref().is_some_and(|f| f.network.preview)
    };
    let close = move |s: &mut Workspace| s.close_network(pane);
    let font = TextStyle::new(12., if active && !preview { 550. } else { 400. });
    let mut tab = area("network-tab", "Network", p)
        .h(27.)
        .w(if preview && active { 124. } else { 99. })
        .pl(9.5)
        .pr(5.)
        .center_y()
        .fill(if active { p.card } else { CLEAR })
        .box_shadow(tab_shadow(active, p))
        .child(pic(&i::NETWORK, 13., if active { p.blue } else { p.dim }))
        .child(el().w(7.))
        .child(
            row().grow(1.).pt(1.).child(
                text("Network")
                    .font(if preview { font.italic() } else { font })
                    .color(if active { p.fg } else { p.sub }),
            ),
        );
    if preview && active {
        tab = tab
            .child(
                area("net-pin", "Pin preview Network", p)
                    .help("Pin this tab to keep it open when you select another resource")
                    .size(20., 20.)
                    .center()
                    .child(pic(&i::PIN, 15., p.sub))
                    .on_press(|s: &mut Workspace| s.pin_network(None)),
            )
            .child(el().w(3.))
            .on_double_press(|s: &mut Workspace| s.pin_network(None));
    }
    tab.child(
        area("close-network", "Close Network", p)
            .size(16., 20.)
            .center()
            .child(pic(&i::X, 12., p.dim))
            .on_press(close),
    )
    .on_middle_press(close)
    .on_press(move |s: &mut Workspace| s.resume_network(pane))
}

fn namespace_label(name: &str) -> &str {
    if name.is_empty() {
        "All namespaces"
    } else {
        name
    }
}

fn namespace_trigger(f: &Panel, p: P) -> El {
    static CARET: Icon = Icon {
        name: "net-namespace-caret",
        view: 16.,
        body: r#"<path d="M5 6.5l3-3 3 3M5 9.5l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    let name = namespace_label(&f.namespace);
    let chars = f
        .network
        .namespaces()
        .into_iter()
        .map(|n| n.len())
        .max()
        .unwrap_or_default();
    let w = (38. + chars as f32 * 7.).clamp(131.5, 220.);
    area("net-namespace", "Namespace", p)
        .role("combobox")
        .help(name.to_owned())
        .size(w, 28.)
        .pl(11.)
        .pr(5.)
        .gap(5.)
        .radius(7.)
        .fill(p.card)
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.14)
            } else {
                Color::BLACK.alpha(0.13)
            },
            ..Default::default()
        })
        .child(label(name, 12.5, 500., p.fg).grow(1.))
        .child(
            el().size(16., 16.)
                .radius(4.)
                .center()
                .fill(rgb(0x007aff))
                .child(pic(&CARET, 16., WHITE)),
        )
        .on_press(|s: &mut Workspace| s.network_namespace_menu())
}

fn close_namespace(s: &mut Workspace) {
    s.panel.network.namespace_menu = false;
}

fn namespace_popup(f: &Panel, p: P, window: (f32, f32)) -> El {
    let names = f.network.namespaces();
    let selected_key = format!("net-namespace-{}", f.namespace);
    let height = (10. + names.len() as f32 * 26.).min(300.);
    let mut rows = col().w_full().padding(5.);
    for ns in names {
        let title = namespace_label(ns);
        let selected = ns == f.namespace;
        let active = ns == f.network.namespace_cursor;
        let name = ns.to_owned();
        let fg = if active { WHITE } else { p.fg };
        rows = rows.child(
            area(format!("net-namespace-{name}"), title, p)
                .role("option")
                .h(26.)
                .w_full()
                .pl(4.)
                .pr(10.)
                .gap(5.)
                .hover(p.blue)
                .fill(if active { p.blue } else { CLEAR })
                .child(if selected {
                    pic(&i::TABLE_CHECK, 14., fg)
                } else {
                    el().w(14.)
                })
                .child(label(title, 13., 400., fg))
                .on_press(move |s: &mut Workspace| s.network_namespace(&name)),
        );
    }
    let menu = col()
        .key("net-namespace-menu")
        .role("listbox")
        .label("Namespace")
        .anchored_fit("net-namespace", rune::Side::Bottom, rune::Align::End, 4.)
        .w(220.)
        .h(height)
        .radius(10.)
        .fill(if p.dark { rgb(0x323235) } else { rgb(0xf6f6f7) })
        .box_shadow(rune::Shadow {
            y: 12.,
            blur: 36.,
            spread: -5.,
            color: Color::BLACK.alpha(if p.dark { 0.65 } else { 0.3 }),
            ..Default::default()
        })
        .scroll(ScrollSpec::default())
        .child(rows);
    el().size(window.0, window.1)
        .absolute(0., 0.)
        .key("net-namespace-popup")
        .role("dialog")
        .modal(true, close_namespace)
        .on_mount_any(move |tx| {
            tx.focus(selected_key.clone(), false);
            tx.scroll_into_view(selected_key.clone());
        })
        .on_background_press(close_namespace)
        .on_key_preview(|s: &mut Workspace, e, tx| s.network_namespace_key(&e.key, Some(tx)))
        .child(menu)
}

fn banner(message: &str, p: P) -> El {
    col()
        .w_full()
        .px(12.)
        .py(8.)
        .radius(8.)
        .fill(p.red.alpha(if p.dark { 0.14 } else { 0.09 }))
        .key("net-error")
        .role("alert")
        .child(text_line(message, p).color(p.fg))
}

fn render(f: &Panel, p: P, width: f32, count: usize) -> El {
    let n = &f.network;
    let reports = matches!(n.tab, Tab::Coverage | Tab::Traffic);
    let available_width = (width - 32.).max(1.);
    let compact = width < if reports { 690. } else { 536. };
    let mut segment = p;
    if p.dark {
        segment.ctrl = rgb(0x434347);
        segment.sub = rgb(0xaaaab1);
    }
    let mut tabs = row()
        .key("net-views")
        .role("tablist")
        .label("Network views")
        .gap(1.)
        .padding(2.)
        .radius(7.)
        .fill(segment.ctrl);
    for (id, name, tab) in [
        ("path", "Path check", Tab::Path),
        ("coverage", "Policy coverage", Tab::Coverage),
        ("traffic", "Traffic", Tab::Traffic),
        ("forwards", "Port forwards", Tab::Forwards),
    ] {
        let mut item = choice(&format!("net-{id}"), name, n.tab == tab, segment)
            .h(22.)
            .radius(5.)
            .hover(CLEAR)
            .box_shadow(tab_shadow(n.tab == tab, p));
        if width < 404. {
            item = item.px(5.).shrink()
        }
        if tab == Tab::Forwards && count > 0 {
            let description = format!(
                "{count} active port forward{}",
                if count == 1 { "" } else { "s" }
            );
            item = item
                .label(format!("Port forwards, {description}"))
                .gap(5.)
                .child(label(count.to_string(), 11., 600., p.blue).help(description));
        }
        tabs = tabs.child(
            item.role("tab")
                .on_press(move |s: &mut Workspace| s.network_switch(tab)),
        );
    }
    let mut header = row()
        .w_full()
        .center_y()
        .gap(8.)
        .child(row().pt(1.).child(label("Network", 14.6, 600., p.fg)));
    let mut toolbar =
        col()
            .w_full()
            .gap(6.)
            .px(16.)
            .py(8.)
            .fill(if p.dark { rgb(0x303033) } else { p.bar });
    if !compact {
        header = header.child(el().w(4.)).child(tabs);
        tabs = row();
    }
    header = header.child(space());
    if reports {
        header = header.child(namespace_trigger(f, p));
    }
    header = header.child(
        tool("panel-refresh", "Refresh", &i::BULK_REFRESH, p)
            .size(28., 28.)
            .on_press(|s: &mut Workspace| s.panel_refresh()),
    );
    toolbar = toolbar.child(header);
    if compact {
        toolbar = toolbar.child(tabs)
    }
    let divider = if p.dark { rgb(0x3f3f42) } else { p.line };
    let body = fill().min_w(0.).child(toolbar).child(thin_line(divider));
    let mut content = fill().gap(12.).padding(16.);
    if n.tab != Tab::Path && !f.error.is_empty() && f.network.review.is_none() {
        content = content.child(banner(&f.error, p));
        if reports {
            return body.child(content);
        }
    }
    let view = if reports && f.data.is_null() {
        let title = if n.tab == Tab::Traffic {
            "Looking for Istio and Hubble metrics…"
        } else {
            "Reading NetworkPolicies…"
        };
        col()
            .key("net-loading")
            .w_full()
            .py(40.)
            .center()
            .gap(6.)
            .child(pic(&i::BULK_REFRESH, 14., p.sub))
            .child(label(title, 13., 400., p.sub))
    } else if n.tab == Tab::Forwards && f.pending.is_some() {
        fill()
            .key("net-loading")
            .center()
            .child(label("Loading…", 13., 400., p.sub))
    } else {
        match n.tab {
            Tab::Path => checker(f, p, width),
            Tab::Coverage => network_coverage::render(f, p, available_width),
            Tab::Traffic => traffic(f, p, available_width),
            Tab::Forwards => forward_list_view::render(f, p, available_width),
        }
        .opacity(if reports && f.pending.is_some() {
            0.6
        } else {
            1.
        })
    };
    body.child(content.child(view))
}

static SWAP: Icon = Icon {
    name: "network-swap",
    view: 15.,
    body: r#"<path d="M7.5 1.5a6 6 0 0 1 4.25 10.25M11.5 8.5V12h3M7.5 13.5A6 6 0 0 1 3.25 3.25M3.5 6.5V3H.5" stroke="currentColor" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
fn checker(f: &Panel, p: P, width: f32) -> El {
    let n = &f.network;
    let checking = f.pending.is_some() && f.section == "network/path";
    let mut fields = Vec::new();
    let caption = |s: &'static str| {
        label(s, 11.5, 600., p.sub)
            .h(17.5)
            .font(TextStyle::new(11.5, 600.).lh(17.5))
    };
    for (dest, r, key, head, hint) in [
        (false, &n.source, "net-source", "From", "Pod or workload…"),
        (
            true,
            &n.dest,
            "net-destination",
            "To",
            "Service, pod, workload or IP…",
        ),
    ] {
        if dest {
            let swap = !n.source.is_null()
                && !n.dest.is_null()
                && !matches!(val(&n.dest, "kind"), "Service" | "IP");
            fields.push((
                28.,
                col().pt(21.5).child(
                    tool("net-swap", "Swap source and destination", &SWAP, p)
                        .size(28., 28.)
                        .on_press(|s: &mut Workspace| {
                            let n = &mut s.panel.network;
                            if n.source.is_null()
                                || n.dest.is_null()
                                || matches!(val(&n.dest, "kind"), "Service" | "IP")
                            {
                                return;
                            }
                            std::mem::swap(&mut n.dest, &mut n.source);
                            // PathChecker keeps the typed port and protocol when reversing endpoints.
                            n.protocol_menu = false;
                            n.picker = None;
                            n.clear_result();
                        })
                        .disabled(!swap)
                        .opacity(if swap { 1. } else { 0.42 }),
                ),
            ));
        }
        let name = if r.is_null() {
            hint.to_string()
        } else {
            title(r)
        };
        let mut pick = area(key, &name, p)
            .grow(1.)
            .min_w(0.)
            .h(28.)
            .px(9.)
            .radius(7.)
            .fill(rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 }))
            .help(name.clone());
        pick = if r.is_null() {
            pick.child(label(hint, 13., 400., p.dim))
        } else {
            pick.pl(8.)
                .pr(6.)
                .radius(7.)
                .gap(6.)
                .child(target_text(r, false, p))
        }
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            let n = &mut s.panel.network;
            n.picker = Some(dest);
            n.query = TextEdit::default();
            n.choice = 0;
            n.protocol_menu = false;
            tx.focus_when_shown("net-query", false);
        });
        if !r.is_null() {
            pick = pick.child(
                tool(
                    if dest {
                        "net-clear-to"
                    } else {
                        "net-clear-from"
                    },
                    "Clear",
                    &i::X,
                    p,
                )
                .size(16., 20.)
                .on_press(move |s: &mut Workspace| {
                    let n = &mut s.panel.network;
                    if dest {
                        n.dest = Value::Null;
                        n.port = TextEdit::default()
                    } else {
                        n.source = Value::Null
                    }
                    n.clear_result();
                }),
            );
        }
        if n.picker == Some(dest) {
            pick = target_input(f, hint, head, p);
        }
        fields.push((
            240.,
            col()
                .w(0.)
                .grow(1.)
                .gap(4.)
                .child(caption(head))
                .child(network_picker::target_row(pick, dest)),
        ));
    }
    let missing = n.source.is_null() || n.dest.is_null() || f.pending.is_some();
    let action = if checking {
        "Checking…"
    } else {
        "Check path"
    };
    fields.push((84., network_ports::input(f, p, caption("Port"))));
    fields.push((
        70.,
        network_picker::protocol_trigger(f, p, caption("Protocol")),
    ));
    let check = area("net-check", action, p)
        .size(92.5, 28.)
        .radius(7.)
        .center()
        .fill(p.blue)
        .shadow(1., 2., Color::BLACK.alpha(0.14))
        .child(label(action, 12.5, 500., WHITE))
        .on_press(|s: &mut Workspace| s.network_check())
        .disabled(missing)
        .opacity(if missing { 0.45 } else { 1. });
    // Match flex-wrap using the two 240pt picker bases. The form has
    // 14pt side padding inside a view with 16pt side padding.
    let room = (width - 60.).max(1.);
    let mut form = col().w_full().px(14.).py(12.).gap(10.);
    let line = || row().w_full().gap(10.).center_y();
    let mut current = line();
    let mut used = 0.;
    let mut flexible = false;
    for (basis, field) in fields {
        if used > 0. && used + 10. + basis > room {
            form = form.child(current);
            current = line();
            used = 0.;
            flexible = false;
        }
        flexible |= basis == 240.;
        used += basis + if used == 0. { 0. } else { 10. };
        current = current.child(field);
    }
    let form = if used + 10. + 92.5 > room {
        form.child(current)
            .child(line().child(space()).child(check))
    } else {
        if !flexible {
            current = current.child(space());
        }
        form.child(current.child(col().pt(21.5).child(check)))
    };
    let mut body = fill().gap(12.).child(network_coverage::card(form, p));
    if let Some(chips) = network_ports::chips(f, p) {
        body = body.child(chips);
    }
    if !n.intent_note.is_empty() {
        body = body.child(
            row()
                .w_full()
                .py(9.)
                .px(12.)
                .radius(8.)
                .fill(p.orange.alpha(0.16))
                .child(
                    text_line(&n.intent_note, p)
                        .color(p.fg)
                        .key("net-intent-note"),
                ),
        );
    }
    if !f.error.is_empty() && n.review.is_none() {
        body = body.child(banner(&f.error, p));
    }
    let body = if !n.result.is_null() {
        body.child(diagram(f, p).opacity(if checking { 0.6 } else { 1. }))
    } else if !checking && f.error.is_empty() {
        body.child(scroll(network_coverage::empty(
            "net-path-empty",
            "Can one workload reach another?",
            "Pick a source and a destination. Kanivet follows the Service to its endpoints and target port and checks every NetworkPolicy on the way, both egress and ingress. Each step is explained.",
            p,
        )))
    } else {
        body
    };
    network_picker::with_protocol_menu(body, f, p)
}

static BOLT: Icon = Icon {
    name: "network-probe",
    view: 15.,
    body: r#"<path d="M8 1 3 8h4l-1 6 6-8H8z" fill="none" stroke="currentColor" stroke-linejoin="round"/>"#,
};

fn probe_review(s: &Workspace, p: P, (w, h): (f32, f32)) -> El {
    let f = &s.panel;
    let n = &f.network;
    let blocked = s.probe_unavailable();
    let pending = f.pending.is_some();
    let context = format!(
        "{} · {} → {} · TCP/{}",
        f.cluster,
        title(&n.source),
        title(&n.dest),
        n.port.text
    );
    let prefix = "This creates a pod in ";
    let namespace = val(&n.source, "namespace");
    let intro =
        format!("{prefix}{namespace}. The pod tries one TCP connection to the destination with ");
    let explanation = text(format!("{intro}nc and is deleted as soon as it has an answer. It runs as non-root with no service account token and a 60 second deadline."))
        .wrap().w_full().font(TextStyle::new(13., 400.).lh(19.5)).color(p.sub)
        .spans(vec![
            rune::Span::new("This ".len(), "This creates a pod".len()).bold(),
            rune::Span::new(prefix.len(), prefix.len()+namespace.len()).mono().size(12.),
            rune::Span::new(intro.len(), intro.len()+2).mono().size(12.),
        ]);
    let mut card=col().w(480.).px(22.).pt(16.).pb(18.).radius(13.).fill(p.win)
        .box_shadow(rune::Shadow{y:30.,blur:80.,spread:-20.,color:Color::BLACK.alpha(if p.dark {0.8}else{0.45}),..Default::default()})
        .key("probe-dialog").role("dialog").label("Run a live probe?")
        .on_mount_any(|tx|tx.focus("probe-cancel",true))
        .child(label("Run a live probe?",18.,500.,p.fg).h(24.).help(context.clone()))
        .child(el().h(8.))
        .child(explanation)
        .child(el().h(10.))
        .child(area("probe-labels","Use the source pod’s labels",p).w_full().gap(8.)
            .disabled(pending)
            .child(col().h(76.).pt(1.).child(el().size(14.,14.).radius(4.).center().fill(if n.plain_probe {p.ctrl}else{p.blue})
                .child(if n.plain_probe{el()}else{pic(&i::TABLE_CHECK,12.,WHITE)})))
            .child(text("Use the source pod's labels, so label-based policies apply to the probe as they do to the source. The probe is owned by the source pod and never becomes ready, so no controller adopts it and no Service routes to it.").wrap().font(TextStyle::new(12.5,400.).lh(18.75)).color(p.sub).w(414.))
            .on_press(|s:&mut Workspace|s.panel.network.plain_probe=!s.panel.network.plain_probe));
    // Keep short availability warnings beside the actions. Longer context and
    // reconnect errors must have room to wrap above the controls.
    let mut notice = space();
    if let Some(reason) = blocked {
        if reason == actions::network::OFFLINE_PROBE {
            notice = text(reason)
                .wrap()
                .font(TextStyle::new(11., 400.).lh(13.))
                .color(p.orange)
                .w(0.)
                .grow(1.);
        } else {
            card = card.child(text_line(reason, p).color(p.orange));
        }
    } else {
        card = card.child(text_line(context, p).color(p.fg));
    }
    if !f.error.is_empty() {
        card = card.child(text_line(&f.error, p).color(p.red));
    }
    let actions = row()
        .w_full()
        .gap(12.)
        .center_y()
        .child(notice)
        .child(
            button("probe-cancel", "Cancel", p)
                .h(28.)
                .fill(p.card)
                .border(1., p.line)
                .disabled(pending)
                .on_press(Workspace::panel_close),
        )
        .child(
            primary(
                "probe-create",
                if pending {
                    "Probing…"
                } else {
                    "Create probe pod"
                },
                p,
                true,
            )
            .h(28.)
            .px(11.)
            .fill(p.orange)
            .disabled(pending || blocked.is_some())
            .help(blocked.unwrap_or("Create probe pod"))
            .on_press(Workspace::confirm_probe),
        );
    col()
        .absolute(0., 0.)
        .size(w, h)
        .center()
        .modal(true, Workspace::panel_close)
        .child(
            el().absolute(0., 0.)
                .key("probe-backdrop")
                .label("Dismiss probe review")
                .size(w, h)
                .fill(Color::BLACK.alpha(0.35))
                .on_press(Workspace::panel_close),
        )
        .child(card.child(el().h(16.)).child(actions))
        .child(el().h(22.))
}
fn probe_card(v: &Value, p: P) -> El {
    let (result, ink) = match val(v, "status") {
        "reached" => ("connected", p.green),
        "failed" => ("could not connect", p.red),
        other => (other, p.orange),
    };
    let ms = num(v, "durationMs");
    let mut card = col()
        .w_full()
        .padding(12.)
        .radius(12.)
        .fill(p.card)
        .gap(6.)
        .child(
            row()
                .w_full()
                .gap(9.)
                .child(label(format!("Live probe: {result}"), 13., 600., ink))
                .child(label(
                    format!(
                        "{}{}",
                        val(v, "target"),
                        if ms > 0 {
                            format!(" · {:.1}s", ms as f64 / 1000.)
                        } else {
                            String::new()
                        }
                    ),
                    12.,
                    400.,
                    p.sub,
                )),
        )
        .child(text_line(val(v, "detail"), p).color(p.fg));
    if !val(v, "podName").is_empty() {
        let cleaned = v["cleaned"] == true;
        card = card.child(
            text_line(
                format!(
                    "Pod {}/{} {}",
                    val(v, "namespace"),
                    val(v, "podName"),
                    if cleaned {
                        "was deleted."
                    } else {
                        "could not be deleted. Remove it by hand (label kanivet.io/network-probe)."
                    }
                ),
                p,
            )
            .color(if cleaned { p.sub } else { p.red }),
        );
    }
    if v["status"] != "reached" && !val(v, "command").is_empty() {
        let cmd = val(v, "command").to_owned();
        card = card.child(
            row()
                .w_full()
                .center_y()
                .child(mono(&cmd, 12., 400., p.fg).grow(1.))
                .child(
                    tool("probe-copy", "Copy command", &i::COPY, p)
                        .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(cmd.clone())),
                ),
        );
    }
    card
}

#[path = "network_draft.rs"]
mod network_draft;

fn path_prompt(policy: bool, p: P, allowed: bool) -> El {
    let count = if policy {
        "Write a NetworkPolicy"
    } else if allowed {
        "Explain with AI"
    } else {
        "Explain why blocked"
    };
    area(
        if policy {
            "net-policy-draft"
        } else {
            "net-explain"
        },
        count,
        p,
    )
    .h(26.)
    .px(9.)
    .gap(7.)
    .fill(p.card)
    .box_shadow(hairline(p, 0.12))
    .child(pic(&i::AI, 13., rgb(0xbf5af2)))
    .child(label(
        count,
        12.,
        500.,
        rgb(if p.dark { 0xbf5af2 } else { 0x9b3ebb }),
    ))
    .on_press(move |s: &mut Workspace| network_draft::open(s, policy))
}
fn path_meta(v: &Value) -> String {
    let mut meta = val(v, "protocol").to_owned();
    if num(v, "port") > 0 {
        meta.push_str(&format!("/{}", num(v, "port")))
    } else {
        meta.push_str(" any port")
    }
    if num(v, "pairs") > 1 {
        meta.push_str(&format!(
            " · {} of {} pod pairs allowed",
            num(v, "pairsAllowed"),
            num(v, "pairs")
        ))
    }
    if !val(v, "enforcer").is_empty() {
        meta.push_str(&format!(" · enforced by {}", val(v, "enforcer")))
    }
    meta
}
fn path_object(key: String, v: &Value, name: &str, p: P) -> El {
    let Some(link) = inspection::Link::owner(v, val(v, "namespace")) else {
        return label(name, 13., 400., p.fg);
    };
    area(key, name, p)
        .h(20.)
        .child(label(name, 13., 400., p.blue))
        .on_press(move |s: &mut Workspace| {
            if s.panel.page == Network
                && s.panel.network.tab == Tab::Path
                && !s.panel.network.result.is_null()
                && s.panel.cluster == s.desk.current().cluster
                && s.panel.pending.is_none()
            {
                s.panel_close();
                s.follow_link(link.clone(), false)
            }
        })
}
fn toggle_hop(s: &mut Workspace, i: usize) {
    let hops = &mut s.panel.network.hops;
    if !hops.remove(&i) {
        hops.insert(i);
    }
}
static HOP_WARNING: Icon = Icon {
    name: "network-hop-warning",
    view: 14.,
    body: r#"<path d="M7 1.2 13 12H1ZM7 5v3m0 1.5v.3" stroke="currentColor" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static HOP_SKIP: Icon = Icon {
    name: "network-hop-skip",
    view: 14.,
    body: r#"<path d="M2.5 7h9" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};
fn diagram(f: &Panel, p: P) -> El {
    let n = &f.network;
    let v = &n.result;
    let tint = |state: &str| match state {
        "pass" | "allowed" => p.green,
        "fail" | "blocked" => p.red,
        "warn" | "partial" => p.orange,
        _ => p.dim,
    };
    let verdict = val(v, "verdict");
    let allowed = verdict == "allowed";
    let caption = match verdict {
        "allowed" => "Reachable",
        "blocked" => "Blocked",
        _ => "Reachable with caveats",
    };
    let head = row()
        .w_full()
        .center_y()
        .gap(10.)
        .child(
            label(caption, 15., 600., tint(verdict))
                .h(22.5)
                .key("net-verdict"),
        )
        .child(label(path_meta(v), 12., 400., p.sub).pt(3.));
    let mut actions = row()
        .center_y()
        .gap(0.)
        .child(
            area("net-probe", "Live probe", p)
                .h(26.)
                .px(9.)
                .gap(8.)
                .fill(p.card)
                .box_shadow(hairline(p, 0.12))
                .child(pic(&BOLT, 14., p.fg))
                .child(label("Live probe", 12., 500., p.fg))
                .on_press(Workspace::review_probe),
        )
        .child(path_prompt(false, p, allowed));
    if !allowed {
        actions = actions.child(path_prompt(true, p, allowed))
    }
    let alpha = if p.dark {
        0.16
    } else if verdict == "blocked" {
        0.12
    } else {
        0.14
    };
    let mut body = col().w_full().gap(12.).child(
        network_coverage::card(row(), p)
            .w_full()
            .gap(8.)
            .px(14.)
            .py(12.)
            .radius(10.)
            .fill(tint(verdict).alpha(alpha))
            .center_y()
            .child(
                col().grow(1.).min_w(0.).gap(4.).child(head).child(
                    text_line(val(v, "summary"), p)
                        .font(TextStyle::new(12.5, 400.).lh(19.))
                        .color(p.fg)
                        .key("net-verdict-summary"),
                ),
            )
            .child(actions),
    );
    for warning in list(v, "warnings").iter().filter_map(Value::as_str) {
        body = body.child(
            row()
                .w_full()
                .px(12.)
                .py(9.)
                .radius(8.)
                .fill(p.orange.alpha(alpha))
                .child(text_line(warning, p).color(p.fg)),
        )
    }
    if !n.probe.is_null() {
        body = body.child(probe_card(&n.probe, p));
    }
    let hops = list(v, "hops");
    if hops.is_empty() {
        return scroll(body);
    }
    let mut strip = row().w_full().min_w(0.).h(51.25).py(4.).scroll_x();
    let mut rows = network_coverage::card(col().w_full().px(14.).py(4.), p);
    let mut reached = true;
    for (i, h) in hops.iter().enumerate() {
        let status = val(h, "status");
        let glyph = match status {
            "pass" => &i::TABLE_CHECK,
            "fail" => &i::X,
            "warn" => &HOP_WARNING,
            _ => &HOP_SKIP,
        };
        let mark = |size: f32| {
            row()
                .size(size, size)
                .center()
                .radius(size / 2.)
                .fill(tint(status))
                .child(pic(glyph, size * 0.70, WHITE))
        };
        let kind = val(h, "kind");
        let mut name = kind.to_owned();
        if let Some(first) = name.get_mut(0..1) {
            first.make_ascii_uppercase()
        }
        let opacity = if reached { 1. } else { 0.45 };
        // First node uses its intrinsic width with a 72 pt minimum. Each
        // following item shares the remaining width, connector included.
        let mut segment = row().min_w(72.).opacity(opacity);
        if i > 0 {
            segment = segment.w(0.).grow(1.).child(col().grow(1.).pt(11.).child(
                el().h(2.).radius(1.).w_full().fill(if status == "skip" {
                    p.line
                } else {
                    tint(status)
                }),
            ));
        }
        strip = strip.child(
            segment.child(
                area(format!("net-hop-{i}"), &name, p)
                    .px(4.)
                    .h_full()
                    .hover(CLEAR)
                    .center()
                    .help(val(h, "detail").to_owned())
                    .child(
                        col()
                            .center()
                            .gap(4.)
                            .child(mark(22.))
                            .child(label(&name, 11.5, 400., p.sub).h(17.)),
                    )
                    .on_press(move |s: &mut Workspace| toggle_hop(s, i)),
            ),
        );
        let opened = n.hops.contains(&i);
        let mut title_row = row().w_full().center_y().gap(6.);
        let heading = val(h, "title");
        let item = if !matches!(kind, "ingress" | "egress") && !list(h, "objects").is_empty() {
            path_object(format!("net-object-{i}"), &h["objects"][0], heading, p)
        } else {
            label(heading, 13., 400., p.fg).h(19.5)
        };
        title_row = title_row.child(item);
        let more = !list(h, "reasons").is_empty() || !list(h, "policies").is_empty();
        if more {
            title_row = title_row.child(space()).child(
                tool(
                    &format!("net-detail-{i}"),
                    if opened {
                        "Hide details"
                    } else {
                        "Show details"
                    },
                    if opened { &i::DOWN } else { &i::RIGHT },
                    p,
                )
                .size(18., 18.)
                .on_press(move |s: &mut Workspace| toggle_hop(s, i)),
            );
        }
        let mut detail = col().min_w(0.).grow(1.).gap(2.).child(title_row).child(
            text_line(val(h, "detail"), p)
                .font(TextStyle::new(12.5, 400.).lh(18.125))
                .color(if status == "fail" { p.fg } else { p.sub }),
        );
        for (j, grant) in list(h, "allowedBy").iter().take(4).enumerate() {
            let rule = format!(
                "{}  rule {}",
                val(&grant["policy"], "name"),
                num(grant, "index")
            );
            detail = detail.child(
                row().child(
                    path_object(format!("net-grant-{i}-{j}"), &grant["policy"], &rule, p)
                        .px(6.)
                        .radius(8.)
                        .fill(p.green.alpha(alpha)),
                ),
            );
        }
        if opened && more {
            let mut explanation = col()
                .w_full()
                .px(10.)
                .py(8.)
                .gap(4.)
                .radius(7.)
                .fill(p.ctrl)
                .key(format!("net-hop-details-{i}"));
            if !list(h, "policies").is_empty() {
                explanation = explanation.child(text_line("Policies selecting these pods:", p));
                for (j, r) in list(h, "policies").iter().enumerate() {
                    explanation = explanation.child(row().child(path_object(
                        format!("net-ref-{i}-{j}"),
                        r,
                        val(r, "name"),
                        p,
                    )));
                }
            }
            for reason in list(h, "reasons").iter().filter_map(Value::as_str) {
                explanation = explanation.child(text_line(format!("•  {reason}"), p));
            }
            detail = detail.child(col().w_full().pt(4.).child(explanation));
        }
        let mut rail = col().w(16.).pt(10.).gap(4.).child(mark(16.));
        let mut hop_body = col().grow(1.).min_w(0.).child(
            row()
                .w_full()
                .pt(8.)
                .pb(10.)
                .gap(8.)
                .child(label(name, 11.5, 600., p.sub).w(76.).h(19.5))
                .child(detail),
        );
        if i + 1 < hops.len() {
            rail = rail.child(
                row()
                    .w_full()
                    .px(7.)
                    .grow(1.)
                    .child(el().w(2.).radius(1.).fill(p.line)),
            );
            hop_body = hop_body.child(hline(p));
        }
        rows = rows.child(
            row()
                .w_full()
                .gap(10.)
                .opacity(if reached { 1. } else { 0.5 })
                .child(rail)
                .child(hop_body),
        );
        if status == "fail" {
            reached = false
        }
    }
    scroll(body.child(strip).child(rows))
}
#[path = "network_traffic.rs"]
mod network_traffic;

fn traffic(f: &Panel, p: P, width: f32) -> El {
    network_traffic::render(f, p, width)
}
