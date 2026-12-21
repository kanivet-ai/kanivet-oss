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
    let screen = t.parser.screen();
    let (rows, cols) = screen.size();
    let (cr, cc) = screen.cursor_position();
    let mut surface = el()
        .key("terminal-screen")
        .role("terminal")
        .focusable(true)
        .w_full()
        .grow(1.)
        .min_h(0.)
        .fill(rgb(0x171719))
        .clip_rounded(7.)
        .on_layout(|s: &mut Workspace, [_x, _y, w, h]| {
            if let Some(t) = s.panel.console.as_mut() {
                t.resize(w, h)
            }
        })
        .on_press(|_: &mut Workspace, tx: &mut rune::Tx| tx.focus("terminal-screen", false))
        .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
            s.panel.console.as_mut().is_some_and(|t| t.key(e))
        });
    for y in 0..rows {
        let mut x = 0;
        while x < cols {
            let Some(first) = screen.cell(y, x) else {
                break;
            };
            let mut fg = ink(first.fgcolor(), 0xe6e6e9);
            let mut bg = ink(first.bgcolor(), 0x171719);
            let cursor =
                |c| !screen.hide_cursor() && screen.scrollback() == 0 && y == cr && c == cc;
            if first.inverse() ^ cursor(x) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let start = x;
            let mut run = String::new();
            while x < cols {
                let Some(cell) = screen.cell(y, x) else { break };
                if cell.fgcolor() != first.fgcolor()
                    || cell.bgcolor() != first.bgcolor()
                    || cell.inverse() != first.inverse()
                    || cell.bold() != first.bold()
                    || cursor(start) != cursor(x)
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
            if bg != 0x171719 || !run.trim().is_empty() {
                surface = surface.child(
                    row()
                        .absolute(9. + start as f32 * 8., 6. + y as f32 * 17.)
                        .size((x - start) as f32 * 8., 17.)
                        .fill(rgb(bg))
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
    if !t.ready {
        controls = controls.child(
            button("reconnect", "Reconnect", p)
                .on_press(move |s: &mut Workspace| s.begin_terminal(container.clone())),
        )
    }
    fill().gap(8.).child(surface).child(controls)
}
