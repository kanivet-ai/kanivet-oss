use super::*;
#[path = "forward_form_view.rs"]
mod forward_form_view;
#[path = "forward_list_view.rs"]
mod forward_list_view;
use actions::network::{PROTOCOLS, Tab, WINDOWS, title};
use inventory::num;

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
    let strip = row().w_full().h(36.).px(8.).center_y().fill(p.win).child(
        row()
            .center_y()
            .gap(7.)
            .h(26.)
            .px(9.)
            .radius(7.)
            .fill(p.card)
            .child(pic(&i::NETWORK, 13., p.blue))
            .child(label("Network", 12., 500., p.fg))
            .child(
                tool("panel-close", "Close", &i::X, p)
                    .size(16., 20.)
                    .on_press(|s: &mut Workspace| s.panel_close()),
            ),
    );
    let mut panel = col()
        .key("workspace-panel")
        .role("dialog")
        .label("Network")
        .modal(true, |s: &mut Workspace| s.panel_close())
        .absolute(x, y)
        .size(width, height)
        .fill(p.bg)
        .child(strip)
        .child(hline(p));
    if f.network.review.is_none() && f.pending.is_some() {
        panel = panel.child(fill().center().child(label("Loading…", 13., 400., p.sub)));
    } else {
        let count = if f.network.tab == Tab::Forwards && f.data["portForwards"].is_array() {
            f.live_forwards().len()
        } else {
            s.forwards.count(&f.cluster)
        };
        panel = panel.child(render(f, p, width, count));
    }
    if f.network.review.is_some() {
        el().size(window.0, window.1)
            .absolute(0., 0.)
            .child(panel)
            .child(probe_review(s, p, window))
    } else {
        panel
    }
}

fn render(f: &Panel, p: P, width: f32, count: usize) -> El {
    let n = &f.network;
    let mut tabs = row().gap(1.).padding(2.).radius(7.).fill(p.ctrl);
    for (id, name, tab) in [
        ("path", "Path check", Tab::Path),
        ("coverage", "Policy coverage", Tab::Coverage),
        ("traffic", "Traffic", Tab::Traffic),
        ("forwards", "Port forwards", Tab::Forwards),
    ] {
        let mut item = choice(&format!("net-{id}"), name, n.tab == tab, p)
            .h(22.)
            .radius(5.)
            .hover(CLEAR)
            .box_shadow(tab_shadow(n.tab == tab, p));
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
        tabs = tabs.child(item.role("tab").on_press(move |s: &mut Workspace| {
            if s.panel.network.tab != tab {
                s.network_switch(tab);
            }
        }));
    }
    let mut body = fill()
        .min_w(0.)
        .child(
            row()
                .w_full()
                .h(43.)
                .px(16.)
                .center_y()
                .gap(20.)
                .fill(p.bar)
                .child(label("Network", 15., 600., p.fg))
                .child(tabs)
                .child(space())
                .child(
                    tool("panel-refresh", "Refresh", &i::BULK_REFRESH, p)
                        .on_press(|s: &mut Workspace| s.panel_refresh()),
                ),
        )
        .child(hline(p));
    if !f.error.is_empty() {
        body = body.child(text_line(&f.error, p).color(p.red).px(16.));
    }
    let mut content = fill().gap(10.).padding(16.);
    if matches!(n.tab, Tab::Coverage | Tab::Traffic) {
        let ns = if f.namespace.is_empty() {
            "All namespaces"
        } else {
            &f.namespace
        };
        let mut header = bar().child(button("net-namespace", ns, p).on_press(
            |s: &mut Workspace| {
                let n = &mut s.panel.network;
                n.namespace_menu = !n.namespace_menu;
            },
        ));
        if n.tab == Tab::Traffic {
            header = header.child(space());
            for (i, key) in ["5m", "15m", "1h"].into_iter().enumerate() {
                header = header.child(
                    choice(&format!("net-{key}"), key, i == n.window, p).on_press(
                        move |s: &mut Workspace| {
                            if s.panel.network.window != i {
                                s.panel.network.window = i;
                                s.network_load()
                            }
                        },
                    ),
                );
            }
        }
        content = content.child(header);
        if n.namespace_menu {
            let mut rows = col().w_full().gap(2.);
            for ns in std::iter::once("").chain(
                list(&n.targets, "namespaces")
                    .iter()
                    .filter_map(Value::as_str),
            ) {
                let name = ns.to_owned();
                rows = rows.child(
                    choice(
                        &format!("net-namespace-{ns}"),
                        if ns.is_empty() { "All namespaces" } else { ns },
                        ns == f.namespace,
                        p,
                    )
                    .on_press(move |s: &mut Workspace| {
                        s.panel.network.namespace_menu = false;
                        s.panel.namespace = name.clone();
                        s.network_load()
                    }),
                );
            }
            return body.child(content.child(scroll(rows)));
        }
    }
    body.child(content.child(match n.tab {
        Tab::Path => checker(f, p, width),
        Tab::Coverage => coverage(f, p),
        Tab::Traffic => traffic(f, p),
        Tab::Forwards => forward_list_view::render(f, p, (width - 32.).max(1.)),
    }))
}

fn target_text(r: &Value, option: bool, p: P) -> El {
    let kind = val(r, "kind");
    let icon = inventory::resources::ALL
        .into_iter()
        .find(|k| k.3 == kind)
        .map(center::kind_icon)
        .unwrap_or(&i::NETWORK);
    let name = if kind == "IP" {
        format!("{}{}", val(r, "ip"), if option { " (address)" } else { "" })
    } else {
        format!("{}/{}", val(r, "namespace"), val(r, "name"))
    };
    row()
        .grow(1.)
        .min_w(0.)
        .gap(6.)
        .center_y()
        .child(pic(icon, 15., p.blue))
        .child(label(kind, 11., 400., p.dim))
        .child(label(name, 13., 400., p.fg))
}

fn picker(f: &Panel, p: P) -> El {
    let n = &f.network;
    let mut rows = col().w_full().gap(3.);
    let choices = n.choices();
    if choices.is_empty() {
        rows = rows.child(text_line("No matching targets", p));
    }
    let selected = n.choice.min(choices.len().saturating_sub(1));
    for (index, item) in choices.into_iter().enumerate() {
        let name = title(&item["ref"]);
        let ports = list(&item, "ports");
        let mut option = area(format!("net-target-{index}"), &name, p)
            .w_full()
            .px(10.)
            .gap(6.)
            .h(34.)
            .fill(if index == selected { p.ctrl } else { CLEAR })
            .child(target_text(&item["ref"], true, p));
        if !ports.is_empty() {
            let mut shown = ports
                .iter()
                .take(3)
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            if ports.len() > 3 {
                shown.push('…');
            }
            option = option.child(label(shown, 11., 400., p.dim));
        }
        rows = rows.child(
            option
                .on_hover_change(move |s: &mut Workspace, hover, _| {
                    if hover {
                        s.panel.network.choice = index;
                    }
                })
                .on_press(move |s: &mut Workspace| s.panel.network.pick(&item)),
        );
    }
    if n.targets["truncated"] == true {
        rows = rows.child(text_line(
            "Only part of this cluster's inventory is available.",
            p,
        ));
    }
    fill().child(scroll(rows))
}

fn target_input(f: &Panel, hint: &str, head: &str, p: P) -> El {
    row()
        .grow(1.)
        .min_w(0.)
        .h(28.)
        .pl(8.)
        .pr(4.)
        .radius(7.)
        .center_y()
        .fill(p.ctrl)
        .child(
            field(&f.network.query, "net-query", hint, p, 28.)
                .label(head.to_owned())
                .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                    let n = &mut s.panel.network;
                    match e.key {
                        Key::Escape => n.picker = None,
                        Key::Enter => {
                            if let Some(row) = n.choices().get(n.choice) {
                                n.pick(row)
                            }
                        }
                        Key::Up | Key::Down => {
                            let max = n.choices().len().saturating_sub(1);
                            n.choice = if e.key == Key::Down {
                                (n.choice + 1).min(max)
                            } else {
                                n.choice.saturating_sub(1)
                            };
                            tx.scroll_into_view(format!("net-target-{}", n.choice));
                        }
                        _ => return false,
                    }
                    true
                })
                .on_input_change(|s: &mut Workspace, _| s.panel.network.choice = 0)
                .on_edit(|s: &mut Workspace| &mut s.panel.network.query),
        )
        .child(
            tool("net-cancel", "Cancel", &i::X, p)
                .size(18., 20.)
                .on_press(|s: &mut Workspace| s.panel.network.picker = None),
        )
}

fn checker(f: &Panel, p: P, width: f32) -> El {
    let n = &f.network;
    let mut targets = row().w_full().gap(10.).center_y();
    let caption = |s: &'static str| label(s, 11.5, 600., p.sub).h(17.);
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
            targets = targets.child(
                col().pt(21.).child(
                    tool(
                        "net-swap",
                        "Swap source and destination",
                        &i::BULK_REFRESH,
                        p,
                    )
                    .size(24., 28.)
                    .on_press(|s: &mut Workspace| {
                        let n = &mut s.panel.network;
                        std::mem::swap(&mut n.dest, &mut n.source);
                        n.port = TextEdit::default();
                        n.picker = None;
                        n.clear_result();
                    })
                    .disabled(!swap)
                    .opacity(if swap { 1. } else { 0.42 }),
                ),
            );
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
            .fill(p.ctrl)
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
        targets = targets.child(
            col()
                .w(0.)
                .grow(1.)
                .gap(4.)
                .child(caption(head))
                .child(row().w_full().child(pick)),
        );
    }
    let missing = n.source.is_null() || n.dest.is_null();
    let controls = row()
        .gap(10.)
        .center_y()
        .child(
            col().w(84.).gap(4.).child(caption("Port")).child(
                row()
                    .h(28.)
                    .w_full()
                    .center_y()
                    .px(9.)
                    .radius(6.)
                    .fill(p.ctrl)
                    .child(
                        field(&n.port, "net-port", "any", p, 28.)
                            .on_edit(|s: &mut Workspace| &mut s.panel.network.port)
                            .on_input_change(|s: &mut Workspace, _| s.panel.network.clear_result())
                            .on_key_preview(
                                |s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
                                    if e.key == Key::Enter
                                        && !s.panel.network.source.is_null()
                                        && !s.panel.network.dest.is_null()
                                    {
                                        s.network_check();
                                        true
                                    } else {
                                        false
                                    }
                                },
                            ),
                    ),
            ),
        )
        .child(
            col().w(70.).gap(4.).child(caption("Protocol")).child(
                area("net-protocol", "Protocol", p)
                    .w_full()
                    .h(28.)
                    .px(8.)
                    .fill(p.ctrl)
                    .child(label(PROTOCOLS[n.protocol], 12., 500., p.fg))
                    .child(space())
                    .child(pic(&i::DOWN, 12., p.blue))
                    .on_press(|s: &mut Workspace| {
                        let n = &mut s.panel.network;
                        n.protocol_menu = !n.protocol_menu;
                        n.picker = None;
                    }),
            ),
        )
        .child(
            col().pt(21.).child(
                primary("net-check", "Check path", p, false)
                    .h(28.)
                    .px(12.)
                    .on_press(|s: &mut Workspace| s.network_check())
                    .disabled(missing)
                    .opacity(if missing { 0.45 } else { 1. }),
            ),
        );
    let form = col()
        .w_full()
        .px(14.)
        .py(12.)
        .gap(10.)
        .radius(10.)
        .fill(p.card);
    let form = if width >= 815. {
        form.child(targets.child(controls))
    } else {
        form.child(targets).child(controls)
    };
    let mut body = fill().gap(12.).child(form);
    if n.picker.is_some() {
        return body.child(picker(f, p));
    }
    if n.protocol_menu {
        let mut menu = row().w_full().gap(4.).child(space());
        for (i, key) in PROTOCOLS.into_iter().enumerate() {
            menu = menu.child(
                choice(&format!("net-{key}"), key, n.protocol == i, p).on_press(
                    move |s: &mut Workspace| {
                        let n = &mut s.panel.network;
                        if n.protocol != i {
                            n.protocol = i;
                            n.clear_result();
                        }
                        n.protocol_menu = false;
                    },
                ),
            );
        }
        body = body.child(menu);
    }
    if n.result.is_null() {
        let mut empty = col()
            .w_full()
            .pt(40.)
            .gap(6.)
            .center()
            .child(label("Can one workload reach another?", 13., 600., p.fg).h(19.5));
        for line in [
            "Pick a source and a destination. Kanivet follows the Service to its endpoints and",
            "target port and checks every NetworkPolicy on the way, both egress and ingress.",
            "Each step is explained.",
        ] {
            empty = empty.child(label(line, 13., 400., p.sub).h(15.));
        }
        body.child(empty)
    } else {
        body.child(diagram(f, p))
    }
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

fn path_prompt(policy: bool, p: P, allowed: bool) -> El {
    let count = if policy {
        "Write a NetworkPolicy"
    } else if allowed {
        "Explain with AI"
    } else {
        "Explain why blocked"
    };
    area(if policy {"net-policy-draft"} else {"net-explain"},count,p)
        .h(26.).px(9.).gap(5.).fill(p.card)
        .child(pic(&i::AI,13.,rgb(0xbf5af2))).child(label(count,12.,500.,rgb(if p.dark {0xbf5af2}else{0x9b3ebb})))
        .on_press(move |s:&mut Workspace|{
            let f=&s.panel;
            if f.page!=Network || f.pending.is_some() || f.cluster!=s.desk.current().cluster || f.network.result.is_null(){return;}
            let n=&f.network;
            let v=&n.result;
            let from=title(&n.source).replace("  "," ");
            let to=title(&n.dest).replace("  "," ");
            let verdict=val(v,"verdict");
            let mut question=if policy {
                format!("Write the least-privilege NetworkPolicy that allows {from} to reach {to} (and nothing more), consistent with the existing policies.")
            }else{
                format!("Explain why traffic from {from} to {to} is {verdict}: which policies decide it and what would change it.")
            };
            question.push_str(&format!("\n\nPath check: {from} → {to}\nVerdict: {verdict} ({})\n{}",path_meta(v),val(v,"summary")));
            for h in list(v,"hops"){
                question.push_str(&format!("\n- {} [{}]: {}",val(h,"title"),val(h,"status"),val(h,"detail")));
                for r in list(h,"reasons").iter().filter_map(Value::as_str){question.push_str(&format!("\n  {r}"))}
                for r in list(h,"policies"){question.push_str(&format!("\n  {}",title(r)))}
            }
            for w in list(v,"warnings").iter().filter_map(Value::as_str){question.push_str(&format!("\nWarning: {w}"))}
            s.open_target(Chat,Value::Null);
            if s.panel.page==Chat {s.panel.first=TextEdit::new(question);}
        })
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
        return label(name, 12., 500., p.fg);
    };
    area(key, name, p)
        .h(20.)
        .child(label(name, 12., 500., p.blue))
        .on_press(move |s: &mut Workspace| {
            if s.panel.page == Network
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
        .child(label(path_meta(v), 12., 400., p.sub));
    let mut actions = row()
        .center_y()
        .gap(4.)
        .child(
            area("net-probe", "Live probe", p)
                .h(26.)
                .px(9.)
                .gap(5.)
                .fill(p.card)
                .child(pic(&BOLT, 14., p.fg))
                .child(label("Live probe", 12., 500., p.fg))
                .on_press(Workspace::review_probe),
        )
        .child(path_prompt(false, p, allowed));
    if !allowed {
        actions = actions.child(path_prompt(true, p, allowed))
    }
    let mut body = col().w_full().gap(12.).child(
        row()
            .w_full()
            .gap(8.)
            .px(14.)
            .py(12.)
            .radius(10.)
            .fill(tint(verdict).alpha(0.13))
            .center_y()
            .child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .gap(4.)
                    .child(head)
                    .child(text_line(val(v, "summary"), p).color(p.fg)),
            )
            .child(actions),
    );
    for warning in list(v, "warnings").iter().filter_map(Value::as_str) {
        body = body.child(text_line(warning, p).color(p.orange))
    }
    if !n.probe.is_null() {
        body = body.child(probe_card(&n.probe, p));
    }
    let hops = list(v, "hops");
    if hops.is_empty() {
        return scroll(body);
    }
    let mut strip = row().w_full().h(51.).py(4.);
    let mut rows = col().w_full().px(14.).py(4.).radius(12.).fill(p.card);
    let mut reached = true;
    for (i, h) in hops.iter().enumerate() {
        let status = val(h, "status");
        let glyph = match status {
            "pass" => "✓",
            "fail" => "×",
            "warn" => "!",
            _ => "−",
        };
        let mark = |size: f32| {
            row()
                .size(size, size)
                .center()
                .radius(size / 2.)
                .fill(tint(status))
                .child(label(glyph, size * 0.68, 600., WHITE))
        };
        let kind = val(h, "kind");
        let mut name = kind.to_owned();
        if let Some(first) = name.get_mut(0..1) {
            first.make_ascii_uppercase()
        }
        let opacity = if reached { 1. } else { 0.45 };
        if i > 0 {
            strip = strip.child(
                col()
                    .grow(1.)
                    .pt(11.)
                    .opacity(opacity)
                    .child(el().h(2.).w_full().fill(tint(status))),
            );
            rows = rows.child(hline(p));
        }
        strip = strip.child(
            area(format!("net-hop-{i}"), &name, p)
                .px(4.)
                .h_full()
                .opacity(opacity)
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
        );
        let opened = n.hops.contains(&i);
        let mut title_row = row().w_full().center_y().gap(6.);
        let heading = val(h, "title");
        let item = if !matches!(kind, "ingress" | "egress") && list(h, "objects").len() == 1 {
            path_object(format!("net-object-{i}"), &h["objects"][0], heading, p)
        } else {
            label(heading, 12., 500., p.fg)
        };
        title_row = title_row.child(item);
        let more = !list(h, "reasons").is_empty() || !list(h, "policies").is_empty();
        if more {
            title_row = title_row.child(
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
        let mut detail = col()
            .min_w(0.)
            .grow(1.)
            .gap(4.)
            .child(title_row)
            .child(text_line(val(h, "detail"), p));
        for (j, grant) in list(h, "allowedBy").iter().take(4).enumerate() {
            let rule = format!(
                "{}  rule {}",
                val(&grant["policy"], "name"),
                num(grant, "index")
            );
            detail = detail.child(path_object(
                format!("net-grant-{i}-{j}"),
                &grant["policy"],
                &rule,
                p,
            ));
        }
        if opened && more {
            for (j, r) in list(h, "policies").iter().enumerate() {
                detail = detail.child(path_object(format!("net-ref-{i}-{j}"), r, &title(r), p));
            }
            for reason in list(h, "reasons").iter().filter_map(Value::as_str) {
                detail = detail.child(text_line(reason, p));
            }
        }
        rows = rows.child(
            row()
                .w_full()
                .py(10.)
                .gap(10.)
                .opacity(opacity)
                .child(mark(16.))
                .child(label(name, 11., 500., p.sub).w(75.))
                .child(detail),
        );
        if status == "fail" {
            reached = false
        }
    }
    scroll(body.child(strip).child(rows))
}
fn coverage(f: &Panel, p: P) -> El {
    let n = &f.network;
    if let Some(v) = &n.policy {
        let mut body = col()
            .w_full()
            .gap(8.)
            .child(
                button("net-policy-back", "Back to policies", p)
                    .on_press(|s: &mut Workspace| s.panel.network.policy = None),
            )
            .child(label(title(&v["policy"]), 14., 600., p.fg))
            .child(text_line(format!("Selector  {}", val(v, "selector")), p));
        for w in list(v, "selectedWorkloads") {
            body = body.child(text_line(title(w), p));
        }
        for direction in ["ingress", "egress"] {
            for rule in list(v, direction) {
                let names = |field| {
                    list(rule, field)
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                body = body.child(text_line(
                    format!(
                        "{direction}  {} · {} · {} matches",
                        names("peers"),
                        names("ports"),
                        num(rule, "matches")
                    ),
                    p,
                ));
            }
        }
        return scroll(warnings(body, v, p));
    }
    let v = &f.data;
    let mut body = col().w_full().gap(6.).child(text_line(
        format!(
            "{} pods    ·    {} isolated for ingress    ·    {} isolated for egress",
            num(v, "pods"),
            num(v, "ingressIsolated"),
            num(v, "egressIsolated")
        ),
        p,
    ));
    let mut filters = bar();
    for (id, name, policies) in [
        ("net-workloads", "Workloads", false),
        ("net-policies", "Policies", true),
    ] {
        filters = filters.child(choice(id, name, n.policies == policies, p).on_press(
            move |s: &mut Workspace| {
                let n = &mut s.panel.network;
                n.policies = policies;
                n.expanded = None;
            },
        ));
    }
    body = body.child(
        filters.child(
            field(&n.filter, "net-filter", "Filter…", p, 26.)
                .grow(1.)
                .on_edit(|s: &mut Workspace| &mut s.panel.network.filter),
        ),
    );
    let mut count = 0;
    for (i, item) in list(v, if n.policies { "policies" } else { "workloads" })
        .iter()
        .enumerate()
    {
        let r = item[if n.policies { "policy" } else { "workload" }].clone();
        let name = title(&r);
        if !name.to_lowercase().contains(&n.filter.text.to_lowercase()) {
            continue;
        }
        count += 1;
        let info = if n.policies {
            format!(
                "{} pods · {} ingress · {} egress",
                num(item, "selectedPods"),
                num(item, "ingressRules"),
                num(item, "egressRules")
            )
        } else {
            format!("{} pods · {}", num(item, "pods"), val(item, "status"))
        };
        let policy = n.policies;
        let open = Some(i) == n.expanded;
        body = body.child(
            area(format!("net-entry-{i}"), &name, p)
                .h(32.)
                .w_full()
                .px(10.)
                .gap(8.)
                .fill(p.card)
                .child(label(name, 12.5, 500., p.fg))
                .child(space())
                .child(label(info, 12., 400., p.sub))
                .child(pic(&i::RIGHT, 12., p.sub))
                .on_press(move |s: &mut Workspace| {
                    if policy {
                        s.network_detail(&r)
                    } else {
                        s.panel.network.expanded = (!open).then_some(i)
                    }
                }),
        );
        if !policy && open {
            for (dir, field, flag) in [
                ("Ingress", "ingressPolicies", "ingressIsolated"),
                ("Egress", "egressPolicies", "egressIsolated"),
            ] {
                let names = list(item, field)
                    .iter()
                    .map(title)
                    .collect::<Vec<_>>()
                    .join(", ");
                let status = if item[flag] == true {
                    "Isolated"
                } else {
                    "Open"
                };
                body = body.child(text_line(format!("{dir}  {status}   {names}"), p));
            }
        }
    }
    if count == 0 {
        body = body.child(text_line("No matching resources", p).key("net-empty"));
    }
    scroll(warnings(body, v, p))
}

fn traffic(f: &Panel, p: P) -> El {
    let v = &f.data;
    let n = &f.network;
    let mut body = col().w_full().gap(8.);
    if v["available"] != true {
        body = body
            .child(label("No traffic telemetry found", 14., 600., p.fg))
            .child(text_line(val(v, "error"), p));
        for source in list(v, "sources") {
            body = body.child(text_line(
                format!(
                    "{} · {}   {}",
                    val(source, "name"),
                    val(source, "status"),
                    val(source, "detail")
                ),
                p,
            ));
            for hint in list(source, "hints").iter().filter_map(Value::as_str) {
                body = body.child(text_line(hint, p));
            }
        }
    } else {
        body = body.child(text_line(
            format!(
                "{}   ·   Last {} minutes",
                val(v, "source"),
                WINDOWS[n.window]
            ),
            p,
        ));
        let endpoint = |r: &Value| format!("{}/{}", val(r, "namespace"), val(r, "workload"));
        if list(v, "flows").is_empty() {
            body = body.child(text_line("No traffic in this window.", p).key("net-empty"));
        }
        for (i, flow) in list(v, "flows").iter().enumerate() {
            let name = format!(
                "{} → {}",
                endpoint(&flow["source"]),
                endpoint(&flow["destination"])
            );
            let open = Some(i) == n.expanded;
            body = body.child(
                area(format!("net-flow-{i}"), &name, p)
                    .h(34.)
                    .w_full()
                    .px(10.)
                    .fill(p.card)
                    .child(label(name, 12.5, 500., p.fg))
                    .child(space())
                    .child(label(
                        format!(
                            "{}  ·  {:.2} req/s  ·  {:.1}% errors",
                            val(flow, "protocol"),
                            flow["rps"].as_f64().unwrap_or_default(),
                            100. * flow["errorRate"].as_f64().unwrap_or_default()
                        ),
                        12.,
                        400.,
                        p.sub,
                    ))
                    .on_press(move |s: &mut Workspace| {
                        s.panel.network.expanded = (!open).then_some(i)
                    }),
            );
            if open {
                body = body.child(text_line(
                    format!(
                        "{} → {}   ·   {:.3} errors/s",
                        val(&flow["source"], "service"),
                        val(&flow["destination"], "service"),
                        flow["errorRps"].as_f64().unwrap_or_default()
                    ),
                    p,
                ));
            }
        }
    }
    scroll(body)
}
