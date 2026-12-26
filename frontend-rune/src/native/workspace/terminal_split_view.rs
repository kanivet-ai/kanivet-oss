//! Render the same two-way tree as the resource workspace, with one active
//! terminal toolbar and independent parser geometry for every visible leaf.
use super::*;
use panes::Node;

pub(super) fn screen_key(id: Id) -> String {
    if id == 0 {
        "terminal-screen".into()
    } else {
        format!("terminal-screen-{id}")
    }
}
pub(super) fn focus(s: &mut Workspace, tx: &mut rune::Tx) {
    let pane = s.panel.terminals.focus;
    if s.panel.console.as_ref().is_some_and(|t| t.find.is_some()) {
        tx.focus_when_shown(FIELD, true)
    } else {
        tx.focus_when_shown(screen_key(pane), false)
    }
}
pub(super) fn actions(pane: Id, multiple: bool, p: P) -> El {
    let mut buttons = row()
        .gap(2.)
        .padding(2.)
        .fill(p.card)
        .radius(7.)
        .box_shadow(tab_shadow(true, p))
        .group_opacity(0., 1.);
    for (horizontal, name, caption, icon) in [
        (true, "horizontal", "Split Horizontally (Top/Bottom)", "⊟"),
        (false, "vertical", "Split Vertically (Left/Right)", "⊞"),
    ] {
        buttons = buttons.child(
            area(format!("terminal-split-{name}-{pane}"), caption, p)
                .help(caption)
                .size(22., 22.)
                .center()
                .child(label(icon, 16., 500., p.sub))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    s.split_terminal(pane, horizontal);
                    focus(s, tx)
                }),
        );
    }
    if multiple {
        buttons = buttons.child(
            area(format!("terminal-close-{pane}"), "Close Terminal", p)
                .help("Close Terminal")
                .size(22., 22.)
                .center()
                .child(pic(&i::X, 13., p.sub))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if s.panel.close_terminal(pane) {
                        focus(s, tx)
                    }
                }),
        )
    }
    row()
        .absolute(0., 44.)
        .w_full()
        .px(12.)
        .child(space())
        .child(buttons)
}

fn branch(s: &Workspace, p: P, tree: &Node, b: Bounds) -> El {
    match tree {
        Node::Leaf(pane) => {
            let Some(t) = s.panel.terminal(*pane) else {
                return el();
            };
            let focused = *pane == s.panel.terminals.focus;
            let surface = super::surface(s, t, *pane, p);
            if !s.panel.terminals.multiple() {
                return surface;
            }
            col()
                .size(b.w, b.h)
                .clip_rounded(0.)
                .fill(rgb(0x171719))
                .border(1., if focused { p.blue.alpha(0.55) } else { CLEAR })
                .child(surface)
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
                .child(branch(s, p, a, first))
                .child(branch(s, p, other, second))
                .child(if hor {
                    hline(p).absolute(0., first.h - 1.)
                } else {
                    vert(p, b.h).absolute(first.w - 1., 0.)
                })
                .child(
                    grip(&format!("terminal-divider-{id}"), w, h, p)
                        .absolute(x, y)
                        .on_drag(move |s: &mut Workspace, g, tx| {
                            tx.instant();
                            if g.phase == Phase::Down {
                                g.data = f
                            }
                            let delta = if hor { g.dy } else { g.dx };
                            s.panel
                                .terminals
                                .root
                                .resize(id, g.data + delta / length.max(1.));
                        }),
                )
        }
    }
}

pub(super) fn tree(s: &Workspace, p: P) -> El {
    let layout = &s.panel.terminals;
    let mut body = fill()
        .key("terminal-layout")
        .clip_rounded(7.)
        .on_layout(|s: &mut Workspace, [_, _, w, h]| {
            s.panel.terminals.bounds = Bounds {
                x: 0.,
                y: 0.,
                w: w.max(0.),
                h: h.max(0.),
            };
        })
        .child(branch(s, p, &layout.root, layout.bounds));
    if let Some(find) = s.panel.console.as_ref().and_then(|t| t.find.as_ref()) {
        // The narrowest leaves can be smaller than the search toolbar. Let
        // it extend over its neighbor without hiding the next/close controls.
        if layout.multiple() {
            let mut leaves = Vec::new();
            layout.root.bounds(layout.bounds, &mut leaves);
            if let Some((_, b)) = leaves.into_iter().find(|(pane, _)| *pane == layout.focus) {
                let width = b.w.max(460.).min(layout.bounds.w);
                let x = (b.x + b.w - width).max(0.);
                body = body.child(
                    col()
                        .absolute(x, b.y)
                        .size(width, 44.)
                        .child(search_popover(find, p)),
                );
            }
        } else {
            body = body.child(search_popover(find, p))
        }
    }
    body
}
