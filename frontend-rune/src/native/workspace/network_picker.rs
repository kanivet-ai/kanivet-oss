//! A Path check input owns keyboard focus while its listbox floats over the report.
use super::*;

pub(super) fn target_text(r: &Value, option: bool, p: P) -> El {
    let kind = val(r, "kind");
    let icon = inventory::resources::ALL
        .into_iter()
        .find(|k| k.3 == kind)
        .map(center::kind_icon)
        .unwrap_or(&i::NETWORK);
    let name = if kind == "IP" {
        format!("{}{}", val(r, "ip"), if option { " (address)" } else { "" })
    } else if val(r, "namespace").is_empty() {
        val(r, "name").to_owned()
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

fn on_path(s: &Workspace) -> bool {
    let f = &s.panel;
    f.page == Network
        && f.network.tab == Tab::Path
        && f.pending.is_none()
        && f.cluster == s.desk.current().cluster
}

fn current(s: &Workspace, dest: bool) -> bool {
    on_path(s) && s.panel.network.picker == Some(dest)
}

// Mount after the complete page so results never obscure the list and the
// input stays editable in the same modal focus scope.
pub(super) fn picker(panel: El, f: &Panel, p: P, width: f32) -> El {
    let n = &f.network;
    let Some(dest) = n.picker else { return panel };
    let choices = n.choices();
    let count = choices.len();
    if count == 0 {
        return panel;
    }
    let mut rows = col().w_full().padding(5.);
    for (index, item) in choices.into_iter().enumerate() {
        let active = index == n.choice.min(count - 1);
        let tint = if active { WHITE.alpha(0.75) } else { p.dim };
        let colors = if active {
            P {
                fg: WHITE,
                blue: tint,
                dim: tint,
                ..p
            }
        } else {
            p
        };
        let mut option = area(format!("net-target-{index}"), &title(&item["ref"]), p)
            .role("option")
            .focusable(false)
            .preserve_focus_on_press(true)
            .checked(active)
            .w_full()
            .px(10.)
            .gap(6.)
            .h(28.2)
            .hover(p.blue)
            .fill(if active { p.blue } else { CLEAR })
            .child(target_text(&item["ref"], true, colors));
        let ports = list(&item, "ports");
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
            option = option.child(
                label(shown, 11., 400., tint)
                    .pt(0.5)
                    .font(TextStyle::new(11., 400.).features("'tnum' 1")),
            );
        }
        rows = rows.child(
            option
                .on_hover_change(move |s: &mut Workspace, hover, _| {
                    if hover && current(s, dest) {
                        s.panel.network.choice = index;
                    }
                })
                .on_press(move |s: &mut Workspace| {
                    if current(s, dest) && s.panel.network.choices().get(index) == Some(&item) {
                        s.panel.network.pick(&item);
                    }
                }),
        );
    }
    let key = if dest {
        "net-picker-destination"
    } else {
        "net-picker-source"
    };
    panel.child(
        col()
            .key(key)
            .anchored_fit(
                "net-target-input",
                rune::Side::Bottom,
                rune::Align::Start,
                4.,
            )
            .anchored_in("workspace-panel")
            .role("listbox")
            .label(if dest { "To" } else { "From" })
            .w(n.query_width.max(280.).min(width))
            .h((10. + 28.2 * count as f32).min(320.))
            .radius(10.)
            .fill(if p.dark { p.card } else { p.win })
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
            .child(
                col()
                    .w_full()
                    .h_full()
                    .scroll(ScrollSpec::default())
                    .child(rows),
            ),
    )
}

// Measure the persistent cell before opening the menu. Both cells use the
// same flex width. A query-only measurement is one frame late on first open.
pub(super) fn target_row(pick: El, dest: bool) -> El {
    let line = row().w_full().child(pick);
    if dest {
        return line;
    }
    line.on_layout(|s: &mut Workspace, [_, _, w, _]| {
        if s.panel.page == Network && s.panel.network.tab == Tab::Path {
            s.panel.network.query_width = w;
        }
    })
}

pub(super) fn target_input(f: &Panel, hint: &str, head: &str, p: P) -> El {
    let dest = f.network.picker == Some(true);
    row()
        .key("net-target-input")
        .grow(1.)
        .min_w(0.)
        .h(28.)
        .pl(9.)
        .pr(4.)
        .radius(7.)
        .center_y()
        .fill(rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 }))
        .focus_visible_within_ring(3., 0., p.blue.alpha(0.35))
        .child(
            field(&f.network.query, "net-query", hint, p, 28.)
                .pt(6.)
                .role("combobox")
                .label(head.to_owned())
                .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
                    if !focused
                        && current(s, dest)
                        && !tx
                            .focused()
                            .is_some_and(|k| k.starts_with("net-target-") || k == "net-cancel")
                    {
                        s.panel.network.picker = None;
                    }
                })
                .on_key_preview(
                    move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                        if !current(s, dest) {
                            return false;
                        }
                        let n = &mut s.panel.network;
                        match e.key {
                            Key::Escape => n.picker = None,
                            Key::Enter => {
                                if let Some(row) = n.choices().get(n.choice) {
                                    n.pick(row);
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
                    },
                )
                .on_input_change(move |s: &mut Workspace, _| {
                    if current(s, dest) {
                        s.panel.network.choice = 0;
                    }
                })
                .on_edit(|s: &mut Workspace| &mut s.panel.network.query),
        )
        .child(
            area("net-cancel", "Cancel", p)
                .help("Cancel")
                .hover_group()
                .center()
                .size(18., 20.)
                .child(pic(&i::X, 15., p.sub).group_opacity(0., 1.))
                .on_press(move |s: &mut Workspace| {
                    if current(s, dest) {
                        s.panel.network.picker = None;
                    }
                }),
        )
}

// The trigger keeps keyboard focus, like the native <select>. The option
// cursor is shared with the target search because these menus are exclusive.
fn open_protocol(s: &mut Workspace) {
    let n = &mut s.panel.network;
    n.picker = None;
    n.port_menu = Default::default();
    n.choice = n.protocol;
    n.protocol_menu = true;
}
fn select_protocol(s: &mut Workspace, index: usize) {
    if !on_path(s) || !s.panel.network.protocol_menu || index >= PROTOCOLS.len() {
        return;
    }
    let n = &mut s.panel.network;
    if index != n.protocol {
        n.protocol = index;
        n.clear_result();
    }
    n.protocol_menu = false;
}

fn protocol_key(s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx) -> bool {
    if !on_path(s) {
        return false;
    }
    if !s.panel.network.protocol_menu {
        if matches!(e.key, Key::Enter | Key::Down | Key::Up)
            || matches!(&e.key, Key::Text(text) if text==" ")
        {
            open_protocol(s);
            return true;
        }
        return false;
    }
    let n = &mut s.panel.network;
    match &e.key {
        Key::Up => n.choice = n.choice.saturating_sub(1),
        Key::Down => n.choice = (n.choice + 1).min(PROTOCOLS.len() - 1),
        Key::Home => n.choice = 0,
        Key::End => n.choice = PROTOCOLS.len() - 1,
        Key::Text(text) if text == " " => {
            let selected = n.choice;
            select_protocol(s, selected);
        }
        Key::Text(text) if text.len() == 1 => {
            if let Some(i) = PROTOCOLS
                .iter()
                .position(|v| v.starts_with(&text.to_ascii_uppercase()))
            {
                n.choice = i;
            }
        }
        Key::Enter => {
            let selected = n.choice;
            select_protocol(s, selected);
        }
        Key::Escape => n.protocol_menu = false,
        Key::Tab => {
            n.protocol_menu = false;
            return false;
        }
        _ => return false,
    }
    true
}

pub(super) fn protocol_trigger(f: &Panel, p: P, caption: El) -> El {
    static CARET: Icon = Icon {
        name: "net-transport-caret",
        view: 16.,
        body: r#"<path d="M5 6.5l3-3 3 3M5 9.5l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    col().w(70.).gap(4.).child(caption).child(
        area("net-protocol", "Protocol", p)
            .role("combobox")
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
            .child(label(PROTOCOLS[f.network.protocol], 12.5, 500., p.fg).key("net-protocol-label"))
            .child(space())
            .child(
                row()
                    .size(16., 16.)
                    .center()
                    .radius(4.)
                    .fill(rgb(0x007aff))
                    .child(pic(&CARET, 16., WHITE)),
            )
            .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                if !on_path(s) {
                    return;
                }
                if s.panel.network.protocol_menu {
                    s.panel.network.protocol_menu = false;
                } else {
                    open_protocol(s);
                }
                tx.focus("net-protocol", false);
            })
            .on_key_preview(protocol_key)
            .on_focus_change(|s: &mut Workspace, on, tx: &mut rune::Tx| {
                if !on
                    && on_path(s)
                    && !matches!(tx.focused(), Some("net-TCP" | "net-UDP" | "net-SCTP"))
                {
                    s.panel.network.protocol_menu = false;
                }
            }),
    )
}

pub(super) fn with_protocol_menu(body: El, f: &Panel, p: P) -> El {
    let n = &f.network;
    if !n.protocol_menu || n.picker.is_some() || f.pending.is_some() {
        return body;
    }
    let mut options = col()
        .key("net-protocol-menu")
        .role("listbox")
        .label("Protocol")
        .anchored_fit("net-protocol", rune::Side::Bottom, rune::Align::Start, 4.)
        .anchored_in("workspace-panel")
        .w(112.)
        .padding(5.)
        .radius(10.)
        .fill(if p.dark { rgb(0x323235) } else { rgb(0xf6f6f7) })
        .shadow(
            12.,
            32.,
            Color::BLACK.alpha(if p.dark { 0.6 } else { 0.25 }),
        );
    for (index, protocol) in PROTOCOLS.into_iter().enumerate() {
        let selected = n.protocol == index;
        let active = n.choice == index;
        let fg = if active { WHITE } else { p.fg };
        options = options.child(
            area(format!("net-{protocol}"), protocol, p)
                .role("option")
                .focusable(false)
                .preserve_focus_on_press(true)
                .checked(selected)
                .w_full()
                .h(26.)
                .pl(4.)
                .gap(5.)
                .hover(p.blue)
                .fill(if active { p.blue } else { CLEAR })
                .child(if selected {
                    pic(&i::TABLE_CHECK, 14., fg)
                } else {
                    el().w(14.)
                })
                .child(label(protocol, 13., 400., fg))
                .on_hover_change(move |s: &mut Workspace, hover, _| {
                    if hover && on_path(s) && s.panel.network.protocol_menu {
                        s.panel.network.choice = index;
                    }
                })
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    select_protocol(s, index);
                    tx.focus("net-protocol", false);
                }),
        );
    }
    body.child(options)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::{KeyEvent, Runtime};

    fn path() -> Runtime<Workspace> {
        let mut rt = setup("pods");
        assert!(rt.state.demo && rt.state.desk.tx.is_none());
        rt.update(|s, _| s.open_panel(Page::Network));
        settle(&mut rt);
        rt
    }
    fn key(rt: &mut Runtime<Workspace>, key: Key) {
        rt.key(KeyEvent::from(key));
        settle(rt);
    }

    #[test]
    fn inline_search_keeps_form_visible_and_rejects_empty_matches() {
        let mut rt = path();
        let initial = rt.find("net-port").unwrap();
        click(&mut rt, "net-source");
        let rect = |key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap()
                .rect
        };
        let field = rect("net-target-input");
        let menu = rect("net-picker-source");
        assert!(
            (menu[0] - field[0]).abs() < 1.
                && (menu[1] - field[1] - field[3] - 4.).abs() < 1.
                && (menu[2] - field[2].max(280.)).abs() < 1.,
            "menu={menu:?} field={field:?} measured={}",
            rt.state.panel.network.query_width
        );
        assert_eq!(rt.find("net-port").unwrap(), initial);
        assert!(rt.find("net-check").is_some());
        key(&mut rt, Key::Text("missing-zzz".into()));
        assert!(rt.find("net-picker-source").is_none());
        assert!(rt.find("net-query").is_some());
        key(&mut rt, Key::Enter);
        assert!(rt.state.panel.network.source.is_null());
        click(&mut rt, "net-cancel");
        assert!(rt.find("net-query").is_none());
        click(&mut rt, "net-source");
        key(&mut rt, Key::Text("checkout".into()));
        click(&mut rt, "net-target-0");
        assert_eq!(rt.state.panel.network.source["name"], "checkout");
        click(&mut rt, "net-source");
        click(&mut rt, "net-protocol");
        assert!(rt.find("net-query").is_none());
        assert!(rt.find("net-protocol-menu").is_some());
        key(&mut rt, Key::End);
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.panel.network.protocol, 0);
        click(&mut rt, "net-protocol");
        click(&mut rt, "net-UDP");
        assert_eq!(rt.state.panel.network.protocol, 1);
        click(&mut rt, "net-protocol");
        key(&mut rt, Key::Up);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.panel.network.protocol, 0);
        click(&mut rt, "net-source");
        click(&mut rt, "net-port");
        assert!(rt.find("net-query").is_none());
        assert_eq!(rt.state.panel.network.source["name"], "checkout");
        assert!(rt.state.panel.network.result.is_null() && rt.state.desk.tx.is_none());
    }

    #[test]
    fn inline_destination_keyboard_selection_and_cancellation() {
        let mut rt = path();
        click(&mut rt, "net-destination");
        assert!(rt.find("net-picker-destination").is_some());
        for (k, i) in [(Key::Down, 1), (Key::Up, 0), (Key::Up, 0), (Key::Down, 1)] {
            key(&mut rt, k);
            assert_eq!(rt.state.panel.network.choice, i);
        }
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.panel.network.dest["name"], "cart");
        assert_eq!(rt.state.panel.network.port.text, "80");
        click(&mut rt, "net-destination");
        key(&mut rt, Key::Text("192.0.2.1:8080".into()));
        assert_eq!(rt.state.panel.network.choice, 0);
        key(&mut rt, Key::Escape);
        assert_eq!(rt.state.panel.network.dest["name"], "cart");
        assert_eq!(rt.state.panel.network.port.text, "80");
        click(&mut rt, "net-destination");
        key(&mut rt, Key::Text("192.0.2.1:8080".into()));
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.panel.network.dest["ip"], "192.0.2.1");
        assert!(rt.state.panel.network.port.text.is_empty());
        assert!(rt.state.panel.network.result.is_null() && rt.state.desk.tx.is_none());
    }
}
