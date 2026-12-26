use super::*;
fn ink(color: vt100::Color, fallback: u32) -> u32 {
    match color {
        vt100::Color::Default => fallback,
        vt100::Color::Rgb(r, g, b) => ((r as u32) << 16) | ((g as u32) << 8) | b as u32,
        vt100::Color::Idx(i @ 0..=15) => [
            0x18181b, 0xf87171, 0x70d69e, 0xecc979, 0x6da6fa, 0xc189f7, 0x5ed0db, 0xd4d4d8,
            0x71717a, 0xfda4af, 0x86efac, 0xfde68a, 0x93c5fd, 0xe9a8ff, 0xa5f3fc, 0xffffff,
        ][i as usize],
        vt100::Color::Idx(i @ 16..=231) => {
            let v = i - 16;
            let c = |x: u8| if x == 0 { 0u32 } else { 55 + 40 * x as u32 };
            (c(v / 36) << 16) | (c(v % 36 / 6) << 8) | c(v % 6)
        }
        vt100::Color::Idx(i) => 0x010101 * (8 + (i as u32 - 232) * 10),
    }
}
pub(super) fn render(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let Some(t) = &f.console else {
        let mut menu = fill().gap(9.);
        if f.page == Shell && f.kind() == "Node" {
            let blocked = s.node_session_block();
            let mut review=menu.key("node-session-review").child(label(format!("{} / {}",f.cluster,f.name()),14.,600.,p.fg))
                .child(text("Connecting may create or reuse a privileged debugger Pod on this node. Only continue if you have permission to administer this cluster.".to_string())
                .wrap().w_full().font(TextStyle::new(13.,400.).lh(19.)).color(p.orange));
            if let Some(message) = blocked {
                review = review.child(label(message, 12., 500., p.sub))
            }
            return review.child(
                bar()
                    .child(
                        button("node-session-cancel", "Cancel", p).on_press(Workspace::panel_close),
                    )
                    .child(
                        button("node-session-connect", "Connect to node", p)
                            .disabled(blocked.is_some())
                            .on_press(Workspace::confirm_node_shell),
                    ),
            );
        }
        if f.page == Shell {
            menu = menu.child(label("Choose a container", 14., 500., p.fg));
            for (n, name) in s.inspected().containers().into_iter().enumerate() {
                menu = menu.child(
                    button(&format!("shell-{n}"), &name, p)
                        .on_press(move |s: &mut Workspace| s.begin_terminal(name.clone())),
                )
            }
        }
        return menu;
    };
    let (rows, cols) = t.parser.screen().size();
    let surface = split::tree(s, p);
    let container = t.container.clone();
    let mut controls = bar()
        .child(dot(7., if t.ready { p.green } else { p.orange }))
        .child(
            label(&t.status, 12., 500., p.sub)
                .help(t.status.clone())
                .grow(1.),
        )
        .child(label(
            format!("{container}   {cols} × {rows}"),
            12.,
            500.,
            p.sub,
        ))
        .child(
            area("terminal-search", "Search in Terminal", p)
                .help("Search in Terminal (Ctrl+F)")
                .size(26., 26.)
                .center()
                .fill(if t.find.is_some() { p.ctrl } else { CLEAR })
                .child(pic(
                    &i::SEARCH,
                    15.,
                    if t.find.is_some() { p.blue } else { p.sub },
                ))
                .on_press(toggle),
        )
        .child(
            button("scroll-up", "Page up", p).on_press(|s: &mut Workspace| {
                if let Some(t) = s.panel.console.as_mut() {
                    t.scroll(15)
                }
            }),
        )
        .child(
            button("scroll-down", "Page down", p).on_press(|s: &mut Workspace| {
                if let Some(t) = s.panel.console.as_mut() {
                    t.scroll(-15)
                }
            }),
        )
        .child(button("copy-screen", "Copy screen", p).on_press(
            |s: &mut Workspace, tx: &mut rune::Tx| {
                if let Some(t) = &s.panel.console {
                    tx.copy(t.parser.screen().contents())
                }
            },
        ));
    if f.terminals.multiple() {
        controls = controls.child(label(
            format!("{} panes", f.terminals.count()),
            11.,
            500.,
            p.sub,
        ));
    }
    if !t.ready {
        controls = controls.child(button("reconnect", "Reconnect", p).on_press(
            move |s: &mut Workspace| {
                if s.panel.page == Shell && s.panel.kind() == "Node" {
                    s.panel.console = None;
                    s.panel.terminals = Default::default();
                } else {
                    s.begin_terminal(container.clone())
                }
            },
        ))
    }
    fill()
        .gap(8.)
        .on_key_preview(route)
        .child(surface)
        .child(controls)
}

#[path = "terminal_split_view.rs"]
mod split;

pub(super) fn surface(s: &Workspace, t: &console::Terminal, pane: Id, p: P) -> El {
    let focused = s.panel.terminals.focus == pane;
    let spaces = s.panel.page == Spaces;
    let (paper, text) = match (spaces, p.dark) {
        (true, true) => (0x21252b, 0xabb2bf),
        (true, false) => (0xffffff, 0x1d1d1f),
        _ => (0x171719, 0xe6e6e9),
    };
    let color = |c, fallback| match c {
        vt100::Color::Idx(i @ 0..=15) if spaces => {
            // Spaces terminalTheme.ts uses Atom One Dark and the light app tokens.
            let ansi = if p.dark {
                [
                    0x454c59, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
                    0x767676, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
                ]
            } else {
                [
                    0xf2f2f6, 0xff3b30, 0x34c759, 0xff9500, 0x007aff, 0xaf52de, 0x30b0c7, 0x1d1d1f,
                    0xb9b9bb, 0xff3b30, 0x34c759, 0xffcc00, 0x007aff, 0xaf52de, 0x30b0c7, 0x1d1d1f,
                ]
            };
            ansi[i as usize]
        }
        _ => ink(c, fallback),
    };
    let screen = t.parser.screen();
    let (rows, cols) = screen.size();
    let (cr, cc) = screen.cursor_position();
    let mut surface = el()
        .key(split::screen_key(pane))
        .role("terminal")
        .focusable(true)
        .w_full()
        .grow(1.)
        .min_h(0.)
        .fill(rgb(paper))
        .clip_rounded(if spaces || s.panel.terminals.multiple() {
            0.
        } else {
            7.
        })
        .hover_group()
        .on_layout(move |s: &mut Workspace, [_x, _y, w, h]| {
            if let Some(t) = s.panel.terminal_mut(pane) {
                t.resize(w, h)
            }
        })
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            s.panel.focus_terminal(pane);
            split::focus(s, tx);
        });
    let mut marks = vec![0; usize::from(cols)];
    for y in 0..rows {
        if focused && let Some(find) = &t.find {
            find.marks(screen, y, &mut marks)
        }
        let mut x = 0;
        while x < cols {
            let Some(first) = screen.cell(y, x) else {
                break;
            };
            let mut fg = color(first.fgcolor(), text);
            let mut bg = color(first.bgcolor(), paper);
            let cursor = |c| {
                focused && !screen.hide_cursor() && screen.scrollback() == 0 && y == cr && c == cc
            };
            if first.inverse() ^ cursor(x) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let mark = marks[usize::from(x)];
            let backdrop = match mark {
                2 if spaces => {
                    if p.dark {
                        rgb(0x323844)
                    } else {
                        p.blue.alpha(0.3)
                    }
                }
                2 => {
                    fg = 0x171719;
                    p.orange
                }
                1 => p.blue.alpha(0.35),
                _ => rgb(bg),
            };
            let start = x;
            let mut run = String::new();
            while x < cols {
                let Some(cell) = screen.cell(y, x) else { break };
                if cell.fgcolor() != first.fgcolor()
                    || cell.bgcolor() != first.bgcolor()
                    || cell.inverse() != first.inverse()
                    || cell.bold() != first.bold()
                    || cursor(start) != cursor(x)
                    || mark != marks[usize::from(x)]
                {
                    break;
                }
                if !cell.is_wide_continuation() {
                    if cell.contents().is_empty() {
                        run.push(' ')
                    } else {
                        run.push_str(cell.contents())
                    }
                }
                x += 1;
            }
            if mark != 0 || bg != paper || !run.trim().is_empty() {
                surface = surface.child(
                    row()
                        .absolute(9. + start as f32 * 8., 6. + y as f32 * 17.)
                        .size((x - start) as f32 * 8., 17.)
                        .fill(backdrop)
                        .center_y()
                        .child(mono(
                            &run,
                            13.25,
                            if first.bold() { 700. } else { 400. },
                            rgb(fg),
                        )),
                )
            }
        }
    }

    if s.panel.page == Terminal {
        surface = surface.child(split::actions(pane, s.panel.terminals.multiple(), p))
    }
    surface
}

use console::search::Find;

const FIELD: &str = "terminal-find";

fn toggle(s: &mut Workspace, tx: &mut rune::Tx) {
    if let Some(t) = s.panel.console.as_mut() {
        t.toggle_find();
        if t.find.is_none() {
            tx.focus_when_shown(split::screen_key(s.panel.terminals.focus), false);
        }
    }
}

fn route(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let Some(t) = s.panel.console.as_mut() else {
        return false;
    };
    let action = s.bindings.resolve("logs.", e);
    if action == Some("logs.find") || (t.find.is_some() && e.key == Key::Escape) {
        toggle(s, tx);
        return true;
    }
    if console::search::shortcut(e) {
        return true;
    }
    if tx.focused() == Some(FIELD)
        && matches!(action, Some("logs.next" | "logs.prev"))
        && t.find.is_some()
    {
        t.move_find(action == Some("logs.prev"));
        return true;
    }
    tx.focused() == Some(split::screen_key(s.panel.terminals.focus).as_str()) && t.key(e)
}

fn search_popover(find: &Find, p: P) -> El {
    let status = find.status();
    let info_width = (status.len() as f32 * 6.).max(44.);
    let input = field(&find.query, FIELD, "Find...", p, 22.)
        .on_mount_any(|tx| tx.focus(FIELD, false))
        .on_edit_opt(|s: &mut Workspace| Some(&mut s.panel.console.as_mut()?.find.as_mut()?.query))
        .on_input_change(|s: &mut Workspace, _| {
            if let Some(t) = s.panel.console.as_mut() {
                t.refresh_find(true)
            }
        });
    let mut options = row().padding(2.).gap(1.).fill(p.ctrl).radius(6.);
    for (key, title, help, svg, enabled) in [
        (
            "find-case",
            "Match Case",
            "Match Case - When enabled, 'main' will not match 'Main'",
            &CASE_ICON,
            find.case,
        ),
        (
            "find-word",
            "Match Whole Word",
            "Match Whole Word - When enabled, 'main' will not match 'mainly'",
            &WORD_ICON,
            find.word,
        ),
        (
            "find-regex",
            "Use Regular Expression",
            "Use Regular Expression - Enable regex patterns like 'ma.*' to match 'main', 'make', etc.",
            &REGEX_ICON,
            find.regex,
        ),
    ] {
        options = options.child(
            area(key, title, p)
                .help(help)
                .size(22., 18.)
                .center()
                .radius(4.)
                .fill(if enabled { p.card } else { CLEAR })
                .box_shadow(tab_shadow(enabled, p))
                .child(pic(svg, 12., if enabled { p.fg } else { p.sub }))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if let Some(t) = s.panel.console.as_mut()
                        && let Some(find) = t.find.as_mut()
                    {
                        match key {
                            "find-case" => find.case = !find.case,
                            "find-word" => find.word = !find.word,
                            _ => find.regex = !find.regex,
                        }
                        t.refresh_find(true);
                        tx.focus(FIELD, false)
                    }
                }),
        );
    }
    let mut actions = row().gap(2.);
    for (key, title, help, icon, prev) in [
        (
            "find-prev",
            "Previous match",
            "Previous match (Shift+Enter)",
            &i::UP_MATCH,
            true,
        ),
        (
            "find-next",
            "Next match",
            "Next match (Enter)",
            &i::DOWN_MATCH,
            false,
        ),
    ] {
        let button = area(key, title, p)
            .help(help)
            .size(22., 22.)
            .center()
            .radius(5.)
            .child(pic(icon, 13., p.sub))
            .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                if let Some(t) = s.panel.console.as_mut() {
                    t.move_find(prev);
                    tx.focus(FIELD, false);
                }
            });
        actions = actions.child(if find.has_results() {
            button
        } else {
            button.disabled(true).opacity(0.4)
        });
    }
    actions = actions.child(
        area("find-close", "Close search", p)
            .help("Close search (Escape)")
            .size(22., 22.)
            .center()
            .radius(5.)
            .child(pic(&i::X, 13., p.sub))
            .on_press(toggle),
    );
    let mut overlay = row()
        .key("terminal-find-bar")
        .h(34.)
        .w(352. + info_width)
        .min_w(0.)
        .shrink()
        .center_y()
        .gap(6.)
        .padding(6.)
        .radius(10.)
        .fill(p.card)
        .box_shadow(rune::Shadow {
            y: 5.,
            blur: 17.,
            color: Color::BLACK.alpha(if p.dark { 0.4 } else { 0.14 }),
            ..Default::default()
        })
        .child(
            row()
                .grow(1.)
                .min_w(0.)
                .h(22.)
                .center_y()
                .px(8.)
                .radius(6.)
                .fill(p.ctrl)
                .box_shadow(rune::Shadow {
                    spread: 3.,
                    color: p.blue.alpha(0.35),
                    ..Default::default()
                })
                .child(input),
        )
        .child(
            label(
                status,
                11.,
                400.,
                if find.has_results() { p.sub } else { p.dim },
            )
            .w(info_width)
            .key("terminal-find-count"),
        )
        .child(options)
        .child(actions);
    if let Some(key) = find.refresh_key() {
        // Coalesce all terminal packets received in one frame into one re-scan.
        overlay = overlay.child(
            el().absolute(0., 0.)
                .key(key)
                .on_mount(|s: &mut Workspace, _| {
                    if let Some(t) = s.panel.console.as_mut() {
                        t.refresh_find(false)
                    }
                }),
        );
    }
    row()
        .absolute(0., 8.)
        .w_full()
        .px(12.)
        .child(space())
        .child(overlay)
}
// Radix UI Icons 1.3.2, under the MIT license in parity/LICENSE-Radix.
static CASE_ICON: Icon = Icon {
    name: "kanivet-terminal-CASE",
    view: 15.,
    body: r###"<g fill="none"><path d="M3.68979 2.75C3.89667 2.74979 4.08232 2.87701 4.15679 3.07003L7.36662 11.39C7.46602 11.6477 7.33774 11.9371 7.0801 12.0365C6.82247 12.1359 6.53304 12.0076 6.43365 11.75L5.3825 9.02537H2.01133L0.966992 11.749C0.868128 12.0068 0.578964 12.1357 0.321126 12.0369C0.0632878 11.938 -0.0655864 11.6488 0.0332774 11.391L3.22344 3.07099C3.29751 2.87782 3.4829 2.75021 3.68979 2.75ZM3.69174 4.64284L5.05458 8.17537H2.33724L3.69174 4.64284ZM10.8989 5.20703C9.25818 5.20703 8.00915 6.68569 8.00915 8.60972C8.00915 10.6337 9.35818 12.0124 10.8989 12.0124C11.7214 12.0124 12.5744 11.6692 13.1543 11.0219V11.53C13.1543 11.7785 13.3557 11.98 13.6043 11.98C13.8528 11.98 14.0543 11.7785 14.0543 11.53V5.72C14.0543 5.47147 13.8528 5.27 13.6043 5.27C13.3557 5.27 13.1543 5.47147 13.1543 5.72V6.22317C12.6054 5.60095 11.7924 5.20703 10.8989 5.20703ZM13.1543 9.79823V7.30195C12.7639 6.58101 11.9414 6.05757 11.0868 6.05757C10.1088 6.05757 9.03503 6.96581 9.03503 8.60955C9.03503 10.1533 10.0088 11.1615 11.0868 11.1615C11.9701 11.1615 12.7719 10.4952 13.1543 9.79823Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
static WORD_ICON: Icon = Icon {
    name: "kanivet-terminal-WORD",
    view: 15.,
    body: r###"<g fill="none"><path d="M2 4.5C2 4.22386 2.22386 4 2.5 4H12.5C12.7761 4 13 4.22386 13 4.5C13 4.77614 12.7761 5 12.5 5H2.5C2.22386 5 2 4.77614 2 4.5ZM4 7.5C4 7.22386 4.22386 7 4.5 7H10.5C10.7761 7 11 7.22386 11 7.5C11 7.77614 10.7761 8 10.5 8H4.5C4.22386 8 4 7.77614 4 7.5ZM3 10.5C3 10.2239 3.22386 10 3.5 10H11.5C11.7761 10 12 10.2239 12 10.5C12 10.7761 11.7761 11 11.5 11H3.5C3.22386 11 3 10.7761 3 10.5Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
static REGEX_ICON: Icon = Icon {
    name: "kanivet-terminal-REGEX",
    view: 15.,
    body: r###"<g fill="none"><path d="M9.96424 2.68571C10.0668 2.42931 9.94209 2.13833 9.6857 2.03577C9.4293 1.93322 9.13832 2.05792 9.03576 2.31432L5.03576 12.3143C4.9332 12.5707 5.05791 12.8617 5.3143 12.9642C5.5707 13.0668 5.86168 12.9421 5.96424 12.6857L9.96424 2.68571ZM3.85355 5.14646C4.04882 5.34172 4.04882 5.6583 3.85355 5.85356L2.20711 7.50001L3.85355 9.14646C4.04882 9.34172 4.04882 9.6583 3.85355 9.85356C3.65829 10.0488 3.34171 10.0488 3.14645 9.85356L1.14645 7.85356C0.951184 7.6583 0.951184 7.34172 1.14645 7.14646L3.14645 5.14646C3.34171 4.9512 3.65829 4.9512 3.85355 5.14646ZM11.1464 5.14646C11.3417 4.9512 11.6583 4.9512 11.8536 5.14646L13.8536 7.14646C14.0488 7.34172 14.0488 7.6583 13.8536 7.85356L11.8536 9.85356C11.6583 10.0488 11.3417 10.0488 11.1464 9.85356C10.9512 9.6583 10.9512 9.34172 11.1464 9.14646L12.7929 7.50001L11.1464 5.85356C10.9512 5.6583 10.9512 5.34172 11.1464 5.14646Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
