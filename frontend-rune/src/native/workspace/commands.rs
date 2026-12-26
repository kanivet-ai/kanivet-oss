use super::*;
#[path = "palette_model.rs"]
mod model;
#[path = "palette_query.rs"]
mod query;
#[path = "palette_view.rs"]
mod results;
#[path = "palette_search.rs"]
mod search;

pub(crate) use model::State;
#[cfg(test)]
pub(crate) use model::commands;
use model::{Command, Destination, Results, available, search_term};
pub(crate) use query::Reach;
use query::{ask_position, reach};

static LENS: Icon = Icon {
    name: "command-palette-lens",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M21 21l-4.5-4.5"/></g>"#,
};

fn dismiss(s: &mut Workspace) {
    s.commands = None;
    s.reset_palette();
    s.bindings.cancel();
    s.shortcuts_open = false
}
pub(super) fn modal(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let width = if s.shortcuts_open {
        (w * 0.9).min(700.)
    } else {
        (w * 0.92).clamp(120., 660.)
    };
    let mut content = col()
        .key(if s.shortcuts_open {
            "shortcut-panel"
        } else {
            "command-palette"
        })
        .absolute((w - width) * 0.5, h * 0.15)
        .role("dialog")
        .modal(true, dismiss)
        .w(width)
        .radius(13.)
        .clip_rounded(13.)
        .fill(if s.shortcuts_open {
            p.win
        } else if p.dark {
            rgb(0x303033)
        } else {
            rgb(0xfafafa)
        })
        .box_shadow(if s.shortcuts_open {
            rune::Shadow {
                y: 30.,
                blur: 80.,
                spread: -20.,
                color: Color::BLACK.alpha(if p.dark { 0.8 } else { 0.45 }),
                ..Default::default()
            }
        } else {
            results::shadow(p)
        });
    if let Some(input) = &s.commands {
        content = content
            .radius(14.)
            .clip_rounded(14.)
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
                row()
                    .w_full()
                    .h(56.5)
                    .center_y()
                    .gap(12.)
                    .px(18.)
                    .child(pic(&LENS, 22., rgb(0x8e8e93).alpha(0.9)))
                    .child(
                        text_input(input, TextStyle::new(22., 400.).tracking(-0.3))
                            .key("command-input")
                            .on_key_preview(
                                |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                                    if !matches!(
                                        e.key,
                                        Key::Up
                                            | Key::Down
                                            | Key::Escape
                                            | Key::Enter
                                            | Key::Tab
                                            | Key::Home
                                            | Key::End
                                    ) {
                                        return false;
                                    }
                                    let used = s.key(e);
                                    if matches!(e.key, Key::Up | Key::Down | Key::Home | Key::End) {
                                        tx.scroll_into_view(format!("command-{}", s.command_index));
                                    }
                                    used
                                },
                            )
                            .single_line()
                            .grow(1.)
                            .min_w(0.)
                            .h(42.)
                            .pt(7.5)
                            .px(0.)
                            .color(p.fg)
                            .placeholder("Find anything by name, kind or label…", p.dim)
                            .label("Search")
                            .on_mount_any(|tx| tx.focus("command-input", false))
                            .on_input_change(|s: &mut Workspace, _| s.palette_changed())
                            .on_edit_opt(|s: &mut Workspace| s.commands.as_mut()),
                    ),
            );
        content = results::render(s, p, content, h);
    } else {
        content = content.child(
            row()
                .h(51.)
                .center_y()
                .w_full()
                .pl(20.)
                .pr(14.)
                .child(label("Keyboard Shortcuts", 15., 600., p.fg))
                .child(space())
                .child(
                    area("reset-shortcuts", "Reset all to defaults", p)
                        .fill(p.card)
                        .border(0.5, p.line)
                        .gap(5.)
                        .h(24.)
                        .px(9.)
                        .child(pic(&i::BULK_REFRESH, 14., p.sub))
                        .child(label("Reset All", 12., 500., p.fg))
                        .on_press(|s: &mut Workspace| {
                            s.bindings.confirm = Some(bindings::Confirmation::Reset)
                        }),
                )
                .child(el().w(8.))
                .child(tool("close-shortcuts", "Close", &i::X, p).on_press(dismiss)),
        );
        let query = s.shortcut_query.text.to_lowercase();
        let mut input = search(
            field(
                &s.shortcut_query,
                "shortcut-search",
                "Search shortcuts... (⌘+F)",
                p,
                28.,
            )
            .on_edit(|s: &mut Workspace| &mut s.shortcut_query),
            p,
            28.,
        )
        .grow(1.);
        if !query.is_empty() {
            input = input.child(
                tool("clear-shortcut-search", "Clear search", &i::X, p).on_press(
                    |s: &mut Workspace, tx: &mut rune::Tx| {
                        s.shortcut_query = TextEdit::default();
                        tx.focus("shortcut-search", false);
                    },
                ),
            );
        }
        content = content
            .child(hline(p))
            .child(row().h(48.).w_full().center_y().px(20.).child(input))
            .child(hline(p));
        let shortcuts = &s.bindings;
        let editing = shortcuts.editing;
        content =
            content.on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                if s.bindings.capture(e) {
                    return true;
                }
                if e.is_command('f') {
                    tx.focus("shortcut-search", false);
                    return true;
                }
                false
            });
        if let Some(confirm) = shortcuts.confirm {
            let reset = confirm == bindings::Confirmation::Reset;
            let mut box_ = col().padding(20.).w_full().gap(10.).child(label(
                if reset {
                    "Reset all shortcuts to defaults?"
                } else {
                    "This shortcut conflicts with"
                },
                15.,
                600.,
                p.fg,
            ));
            if !reset {
                for b in shortcuts.conflicts() {
                    box_ = box_.child(label(
                        format!("{} ({})", b.label, b.group),
                        13.,
                        400.,
                        p.sub,
                    ));
                }
            }
            content = content.child(
                box_.child(
                    row()
                        .w_full()
                        .gap(8.)
                        .child(space())
                        .child(
                            area("cancel-shortcut-confirm", "Cancel", p)
                                .h(28.)
                                .px(10.)
                                .fill(p.ctrl)
                                .child(label("Cancel", 12., 500., p.fg))
                                .on_press(|s: &mut Workspace| s.bindings.confirm = None),
                        )
                        .child(
                            area("accept-shortcut-confirm", "Confirm", p)
                                .h(28.)
                                .px(10.)
                                .fill(p.blue)
                                .child(label(
                                    if reset { "Reset All" } else { "Proceed anyway" },
                                    12.,
                                    500.,
                                    WHITE,
                                ))
                                .on_press(|s: &mut Workspace| s.bindings.accept()),
                        ),
                ),
            );
            return el()
                .absolute(0., 0.)
                .size(w, h)
                .fill(rgb(0x000000).alpha(0.38))
                .child(content);
        }
        let mut choices = col().w_full().pl(20.).pr(28.).pt(16.).pb(20.).gap(16.);
        let mut height = 36.;
        let mut groups = 0;
        for chunk in bindings::ALL.chunk_by(|a, b| a.group == b.group) {
            let name = chunk[0].group;
            let mut list = col()
                .w_full()
                .radius(10.)
                .fill(p.card)
                .border(0.5, p.line)
                .child(
                    row()
                        .h(32.)
                        .px(14.)
                        .center_y()
                        .child(label(name, 11.5, 600., p.sub)),
                );
            let mut count = 0;
            for b in chunk {
                let current = shortcuts.keys(b);
                let keys = current.split('+').map(bindings::keycap).collect::<Vec<_>>();
                if ![b.label, b.default, current, name, &keys.join("")]
                    .iter()
                    .any(|part| part.to_lowercase().contains(&query))
                {
                    continue;
                }
                count += 1;
                let mut item = row()
                    .hover_group()
                    .w_full()
                    .h(36.)
                    .pl(14.)
                    .pr(14.)
                    .gap(3.)
                    .center_y()
                    .child(label(b.label, 12.5, 400., p.fg))
                    .child(space());
                if editing == Some(b.id) {
                    let conflicts = !shortcuts.conflicts().is_empty();
                    let draft = shortcuts
                        .draft
                        .split('+')
                        .map(bindings::keycap)
                        .collect::<Vec<_>>()
                        .join(" + ");
                    let ink = if conflicts { p.red } else { p.fg };
                    item = item.child(
                        area("shortcut-capture", "Press keys", p)
                            .role("textbox")
                            .px(8.)
                            .h(22.)
                            .min_w(120.)
                            .grow(0.)
                            .shrink()
                            .border(if conflicts { 1.5 } else { 0. }, ink)
                            .fill(p.ctrl)
                            .child(label(
                                if draft.is_empty() {
                                    "Press keys..."
                                } else {
                                    &draft
                                },
                                11.5,
                                400.,
                                ink,
                            )),
                    );
                    if conflicts {
                        item = item.child(label("Conflicts detected!", 10.5, 500., ink));
                    }
                    item = item
                        .child(el().w(2.))
                        .child(
                            area("save-shortcut", "Save (Enter)", p)
                                .size(22., 22.)
                                .center()
                                .radius(5.)
                                .fill(p.blue)
                                .child(pic(&i::TABLE_CHECK, 12., WHITE))
                                .disabled(shortcuts.draft.is_empty())
                                .on_press(|s: &mut Workspace| s.bindings.save()),
                        )
                        .child(
                            area("cancel-shortcut", "Cancel (Esc)", p)
                                .size(22., 22.)
                                .center()
                                .radius(5.)
                                .fill(p.card)
                                .border(0.5, p.line)
                                .child(pic(&i::X, 12., p.fg))
                                .on_press(|s: &mut Workspace| s.bindings.cancel()),
                        );
                } else {
                    for cap in keys {
                        item = item.child(
                            el().min_w(18.)
                                .px(5.)
                                .h(16.)
                                .center()
                                .radius(4.)
                                .fill(p.ctrl)
                                .child(label(cap, 10.5, 400., p.sub)),
                        );
                    }
                    item = item.child(el().w(2.)).child(
                        area(format!("edit-shortcut-{}", b.id), "Edit shortcut", p)
                            .size(22., 22.)
                            .center()
                            .child(pic(&picker::PENCIL, 12., p.sub))
                            .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                                s.bindings.begin(b);
                                tx.focus_when_shown("shortcut-capture", false);
                            }),
                    );
                    if current != b.default {
                        item = item.child(
                            area(format!("reset-shortcut-{}", b.id), "Reset to default", p)
                                .size(22., 24.)
                                .center()
                                .child(pic(&i::BULK_REFRESH, 13., p.sub))
                                .on_press(move |s: &mut Workspace| {
                                    s.bindings.custom.remove(b.id);
                                }),
                        );
                    }
                }
                list = list.child(hline(p)).child(item);
            }
            if count > 0 {
                height += 32. + count as f32 * 37. + if groups > 0 { 16. } else { 0. };
                groups += 1;
                choices = choices.child(list);
            }
        }
        if groups == 0 {
            choices = choices.child(
                label(
                    format!("No shortcuts found matching \"{}\"", s.shortcut_query.text),
                    13.,
                    400.,
                    p.sub,
                )
                .key("shortcut-empty")
                .h(32.)
                .px(18.),
            );
            height += 32.;
        }
        let height = height.min((h * 0.85 - 101.).max(40.));
        content = content
            .absolute((w - width) * 0.5, (h - height - 101.) * 0.5)
            .child(
                col()
                    .w_full()
                    .h(height)
                    .key("shortcut-list")
                    .scroll(ScrollSpec::default())
                    .scroll_margin(18.)
                    // Rune wraps the finished viewport when attaching a scrollbar.
                    .child(choices)
                    .scroll_bar_styled(
                        ScrollBarStyle::neutral(p.dark)
                            .inside()
                            .webkit_parts(8., 2., 0.)
                            .always_visible()
                            .track(p.win)
                            .thumb(if p.dark { rgb(0x47474b) } else { rgb(0xccccce) }),
                    ),
            );
    }
    el().absolute(0., 0.)
        .size(w, h)
        .fill(rgb(0x000000).alpha(if s.shortcuts_open {
            0.35
        } else if p.dark {
            0.38
        } else {
            0.18
        }))
        .on_background_press(dismiss)
        .child(content)
}
