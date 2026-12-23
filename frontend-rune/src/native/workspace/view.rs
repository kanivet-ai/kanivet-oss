use super::*;
#[path = "accounts.rs"]
mod accounts;
#[path = "application.rs"]
pub(crate) mod application;
#[path = "center.rs"]
mod center;
#[path = "chrome.rs"]
mod chrome;
#[path = "external_mcp.rs"]
pub(crate) mod external_mcp;
#[path = "kube_icons.rs"]
mod kube_icons;
#[path = "metric_icons.rs"]
mod metric_icons;
#[path = "panels.rs"]
mod panels;
#[path = "picker.rs"]
mod picker;
pub(super) use center::key_in;
use icons as i;
use inventory::{Health, Item, Sort, list, val};
use rune::{
    Color, Cx, El, Icon, Phase, ScrollSpec, TextStyle, col, el, icon, row, text, text_input,
};
use rune_kit::{ScrollBar, ScrollBarStyle};
use std::{rc::Rc, sync::Arc};
#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    bg: Color,
    win: Color,
    bar: Color,
    side: Color,
    card: Color,
    ctrl: Color,
    hover: Color,
    line: Color,
    fg: Color,
    sub: Color,
    dim: Color,
    blue: Color,
    red: Color,
    green: Color,
    orange: Color,
    stripe: Color,
}
use Palette as P;
const WHITE: Color = Color::WHITE;
const CLEAR: Color = Color::TRANSPARENT;
fn rgb(n: u32) -> Color {
    Color::srgb(n)
}
fn colors(dark: bool) -> P {
    let c = |a, b| rgb(if dark { a } else { b });
    P {
        dark,
        bg: c(0x1e1e20, 0xffffff),
        win: c(0x28282b, 0xf5f5f7),
        bar: c(0x313133, 0xf5f5f6),
        side: c(0x29292c, 0xededef),
        card: c(0x2c2c2e, 0xffffff),
        ctrl: c(0x3d3d41, 0xe6e6e9),
        hover: c(0x47474b, 0xdedee3),
        line: c(0x38383b, 0xe4e4e6),
        fg: c(0xf5f5f7, 0x1d1d1f),
        sub: c(0xa1a1aa, 0x808085),
        dim: c(0x74747b, 0xa0a0a5),
        blue: c(0x0a84ff, 0x007aff),
        green: c(0x30d158, 0x34c759),
        red: c(0xff453a, 0xff3b30),
        orange: c(0xff9f0a, 0xff9500),
        stripe: c(0x242426, 0xf9f9f9),
    }
}
fn label(t: impl Into<String>, size: f32, weight: f32, c: Color) -> El {
    text(t.into())
        .font(TextStyle::new(size, weight))
        .color(c)
        .min_w(0.)
        .shrink()
        .truncate()
}
fn mono(t: impl Into<String>, size: f32, weight: f32, c: Color) -> El {
    text(t.into())
        .font(TextStyle::new(size, weight).mono())
        .color(c)
        .min_w(0.)
        .shrink()
        .truncate()
}
fn pic(icon_ref: &'static Icon, size: f32, c: Color) -> El {
    icon(icon_ref, size).color(c).a11y_hidden()
}
fn dot(size: f32, c: Color) -> El {
    el().size(size, size).radius(size / 2.).fill(c)
}
fn space() -> El {
    el().grow(1.)
}
fn tab_shadow(active: bool, p: P) -> rune::Shadow {
    rune::Shadow {
        y: 1.,
        blur: 3.,
        color: Color::BLACK.alpha(if !active {
            0.
        } else if p.dark {
            0.32
        } else {
            0.12
        }),
        ..Default::default()
    }
}
fn hair(p: P) -> Color {
    rgb(if p.dark { 0x2f2f31 } else { 0xededed })
}
fn thin_line(ink: Color) -> El {
    el().w_full().h(1.).fill(ink)
}
fn hline(p: P) -> El {
    el().w_full().h(1.).fill(p.line)
}
fn vert(p: P, h: f32) -> El {
    el().w(1.).h(h).fill(p.line)
}
fn fill() -> El {
    col().grow(1.).shrink().min_h(0.).w_full()
}
fn area(key: impl Into<String>, title: &str, p: P) -> El {
    row()
        .key(key.into())
        .label(title.to_owned())
        .role("button")
        .focusable(true)
        .center_y()
        .radius(6.)
        .hover(p.hover)
        .press(p.ctrl)
        .on_pressing_change(|s: &mut Workspace, down, _| {
            if down {
                s.star.touched()
            }
        })
}
fn tool(key: &str, title: &str, svg: &'static Icon, p: P) -> El {
    area(key, title, p)
        .size(30., 28.)
        .center()
        .child(pic(svg, 16., p.sub))
        .help(title.to_owned())
}
fn field(v: &TextEdit, key: &str, placeholder: &str, p: P, h: f32) -> El {
    text_input(
        v,
        TextStyle::new(
            if h > 30. {
                14.
            } else if h >= 28. {
                13.
            } else {
                11.5
            },
            400.,
        ),
    )
    .key(key.to_string())
    .single_line()
    .h(h)
    .pt((h - 15.) / 2.)
    .grow(1.)
    .min_w(0.)
    .shrink()
    .px(0.)
    .color(p.fg)
    .placeholder(placeholder.to_owned(), p.dim)
    .label(placeholder.to_owned())
}
fn search(input: El, p: P, h: f32) -> El {
    row()
        .h(h)
        .center_y()
        .px(10.)
        .gap(if h > 30. { 8. } else { 5. })
        .fill(p.ctrl)
        .radius(7.)
        .child(pic(&i::SEARCH, if h > 30. { 16. } else { 13. }, p.sub))
        .child(input)
}
fn titlebar(s: &Workspace, p: P, w: f32) -> El {
    let d = &s.desk;
    let open = s.controls_open || (!s.controls_manual && w >= 1800.);
    let connected = !d.current().cluster.is_empty();
    let spaces = s.panel.page == Page::Spaces;
    let history = |forward: bool| {
        let (key, title, icon) = if forward {
            ("forward", "Navigate forward", &i::NEXT)
        } else {
            ("back", "Navigate back", &i::BACK)
        };
        let button = chrome::control(key, title, icon, p, connected);
        if connected {
            button.on_press(move |s: &mut Workspace| s.navigate(forward))
        } else {
            button
        }
    };
    let mut bar = row()
        .window_drag()
        .w_full()
        .h(43.)
        .fill(p.bar)
        .center_y()
        .pl(88.)
        .pr(if open { 16. } else { 12. })
        .child(chrome::logo(p))
        .child(
            area("spaces", "Toggle Spaces (⌘S)", p)
                .w(74.375)
                .h(22.)
                .radius(7.)
                .pl(7.)
                .gap(5.)
                .help("Toggle Spaces (⌘S)")
                .hover(chrome::hover(p))
                .fill(if spaces {
                    p.blue.alpha(if p.dark { 0.18 } else { 0.12 })
                } else {
                    CLEAR
                })
                .child(pic(&i::SPACES, 13., if spaces { p.blue } else { p.sub }))
                .child(label(
                    "Spaces",
                    12.,
                    500.,
                    if spaces { p.blue } else { p.sub },
                ))
                .on_press(|s: &mut Workspace| {
                    if s.panel.page == Page::Spaces {
                        s.panel_close()
                    } else {
                        s.open_panel(Page::Spaces)
                    }
                }),
        )
        .child(el().w(10.))
        .child(history(false))
        .child(el().w(2.))
        .child(history(true))
        .child(el().w(8.))
        .child(vert(p, 18.))
        .child(el().w(8.));
    let mut tabs = row().center_y().gap(4.);
    for (idx, t) in d.tabs.iter().enumerate() {
        if t.cluster.is_empty() {
            continue;
        }
        let active = idx == d.active;
        let parsed = s.manager.parse(&t.cluster);
        let name = s.manager.caption(&t.cluster);
        let virtual_id = vclusters::Entry::from_id(&t.cluster);
        let host = virtual_id.as_ref().map(|id| s.manager.parse(&id.host).name);
        let tip = if let (Some(id), Some(host)) = (&virtual_id, host) {
            format!("Virtual cluster {} in {host}/{}", id.name, id.namespace)
        } else {
            t.cluster.clone()
        };
        let purple = rgb(if p.dark { 0xbf5af2 } else { 0xaf52de });
        let tag = s.labels.get(&t.cluster);
        let mut area_tab = area(format!("tab-{idx}"), &t.cluster, p)
            .help(tip)
            .h_full()
            .min_w(0.)
            .shrink()
            .pl(10.)
            .pr(4.)
            .hover(if active {
                CLEAR
            } else if virtual_id.is_some() {
                purple.alpha(0.14)
            } else {
                chrome::hover(p)
            });
        if let Some(reason) = chrome::cluster_error(s, &t.cluster) {
            area_tab = area_tab.gap(7.).child(
                el().key(format!("tab-error-{idx}"))
                    .size(7., 7.)
                    .radius(4.)
                    .fill(p.red)
                    .help(reason.to_owned()),
            );
        }
        if let Some(tag) = tag {
            let ink = if tag == "Production" { p.orange } else { p.fg };
            area_tab = area_tab.gap(5.).child(
                row()
                    .px(5.)
                    .h(17.)
                    .center_y()
                    .border(1., ink)
                    .radius(4.)
                    .child(label(tag, 11., 600., ink)),
            );
        }
        let brand = match parsed.provider {
            "aws" => Some((&i::AWS, rgb(0xff9900))),
            "azure" => Some((&i::AZURE, rgb(0x0078d4))),
            "gcp" => Some((&i::GCP, p.fg)),
            "vcluster" => Some((&chrome::LAYERS, purple)),
            _ => None,
        };
        if let Some((svg, tint)) = brand {
            area_tab = area_tab.gap(7.).child(pic(svg, 14., tint));
        }
        let ink = if active { p.fg } else { p.sub };
        let caption = if let (Some(id), Some(host)) = (&virtual_id, host) {
            row()
                .center_y()
                .min_w(0.)
                .shrink()
                .child(label(host, 12.5, 500., ink.alpha(0.55)).shrink().min_w(0.))
                .child(label(" › ", 12.5, 500., ink.alpha(0.4)).px(1.))
                .child(label(&id.name, 12.5, 600., ink))
        } else {
            label(name, 12.5, 500., ink).font(TextStyle::new(12.5, 500.).tracking(-0.1).lh(18.75))
        };
        let mut tab = row()
            .key(format!("cluster-slot-{idx}"))
            .hover_group()
            .h(28.)
            .pr(6.)
            .max_w(260.)
            .center_y()
            .radius(7.)
            .fill(if active {
                p.card
            } else if virtual_id.is_some() {
                purple.alpha(0.08)
            } else {
                CLEAR
            })
            .box_shadow(tab_shadow(active, p));
        if active && virtual_id.is_some() {
            tab = tab.border(1., purple.alpha(0.35));
        }
        let tab = tab
            .child(
                area_tab
                    .on_secondary_press(move |s: &mut Workspace, pos, _| {
                        s.menu = Some((Menu::Cluster(idx), pos.x, pos.y))
                    })
                    .child(caption)
                    .on_middle_press(move |s: &mut Workspace| s.close(idx))
                    .on_drag(move |s: &mut Workspace, g, tx| {
                        if g.phase != Phase::Up || g.cancelled() {
                            return;
                        }
                        if g.dx.abs() + g.dy.abs() < 5. {
                            s.switch(idx);
                            return;
                        }
                        let [x, y] = g.window_point();
                        if !(0.0..44.).contains(&y) {
                            return;
                        }
                        for target in 0..s.desk.tabs.len() {
                            if idx == target {
                                continue;
                            }
                            tx.read_layout(
                                format!("cluster-slot-{target}"),
                                move |s: &mut Workspace, rect, _| {
                                    let Some([left, _, width, _]) = rect else {
                                        return;
                                    };
                                    if x < left || x >= left + width {
                                        return;
                                    }
                                    let insert = target + usize::from(x >= left + width / 2.);
                                    s.reorder_cluster(idx, insert - usize::from(idx < insert));
                                },
                            )
                        }
                    })
                    .on_press(move |s: &mut Workspace| {
                        if s.desk.active != idx {
                            s.switch(idx)
                        }
                    }),
            )
            .child(
                area(format!("close-{idx}"), "Close tab", p)
                    .size(16., 16.)
                    .center()
                    .radius(5.)
                    .group_opacity(if active { 1. } else { 0. }, 1.)
                    .child(label("×", 15., 400., p.dim))
                    .on_press(move |s: &mut Workspace| s.close(idx)),
            );
        tabs = tabs.child(tab)
    }
    bar = bar
        .child(
            tabs.child(
                row().pl(2.).child(
                    area("new-tab", "New Tab (⌘T)", p)
                        .size(26., 26.)
                        .help("New Tab (⌘T)")
                        .hover(chrome::hover(p))
                        .center()
                        .child(label("+", 17., 400., p.dim))
                        .on_press(|s: &mut Workspace| s.pick(Picker::Cluster)),
                ),
            )
            .min_w(0.)
            .shrink()
            .scroll_x(),
        )
        .child(space());
    bar = bar.child(external_mcp::indicator(s, p));
    if let Some(status) = chrome::connection(s, p) {
        bar = bar.child(status);
    }
    bar = bar
        .child(el().w(2.))
        .child(accounts::trigger(s, p))
        .child(el().w(2.))
        .child(
            tool("terminal", "Open Terminal", &i::MONITOR, p)
                .on_press(|s: &mut Workspace| s.open_panel(Page::Terminal)),
        )
        .child(el().w(2.))
        .child(tool("find", "Search (⌘K)", &i::SEARCH, p).on_press(Workspace::search_commands))
        .child(el().w(2.))
        .child(
            tool(
                "toggle-controls",
                if open {
                    "Hide controls"
                } else {
                    "Show controls"
                },
                if open { &i::HIDE_CONTROLS } else { &i::HIDE },
                p,
            )
            .hover(chrome::hover(p))
            .on_press(move |s: &mut Workspace| {
                s.controls_manual = true;
                s.controls_open = !open;
            }),
        );
    if open {
        let create = chrome::control(
            "create-resource",
            "Create New Resource",
            &i::CREATE,
            p,
            connected,
        );
        let (theme_title, theme_icon) = match s.dark {
            None => ("Auto theme (click for dark)", &chrome::AUTO),
            Some(true) => ("Dark theme (click for light)", &i::DARK),
            Some(false) => ("Light theme (click for auto)", &chrome::SUN),
        };
        bar = bar
            .child(el().w(2.))
            .child(if connected {
                create.on_press(|s: &mut Workspace| s.open_panel(Page::Create))
            } else {
                create
            })
            .child(el().w(2.))
            .child(
                tool("shortcuts", "Keyboard shortcuts", &i::SHORTCUTS, p).on_press(
                    |s: &mut Workspace| {
                        s.shortcut_query = TextEdit::default();
                        s.bindings.cancel();
                        s.shortcuts_open = true;
                    },
                ),
            )
            .child(el().w(2.))
            .child(tool("toggle-theme", theme_title, theme_icon, p).on_press(
                |s: &mut Workspace| {
                    s.dark = match s.dark {
                        Some(true) => Some(false),
                        Some(false) => None,
                        None => Some(true),
                    }
                },
            ))
            .child(el().w(2.))
            .child(tool("report-bug", "Report a bug", &i::BUG, p).on_press(
                |s: &mut Workspace, tx: &mut rune::Tx| {
                    if let Err(e) = tx.open_url(application::BUG) {
                        s.notice = Some(format!("{e:?}"))
                    }
                },
            ))
            .child(el().w(2.))
            .child(
                tool("appearance", "Appearance", &i::APPEARANCE, p)
                    .on_press(|s: &mut Workspace| s.open_panel(Page::Appearance)),
            )
            .child(el().w(8.))
            .child(vert(p, 18.));
    }
    bar
}
#[path = "commands.rs"]
mod palette;
pub(super) use palette::commands;
#[path = "tree.rs"]
mod tree;
use tree::sidebar;
fn ns_menu(s: &Workspace, p: P, w: f32, h: f32, x: f32, cw: f32, y: f32) -> El {
    let id = s.grid.active().unwrap_or(0);
    let d = s.list(id);
    let names = Rc::new(s.options());
    let n = names.len();
    let selected = s.highlight.min(n.saturating_sub(1));
    let width = if cw > 450. { 187. } else { 161. };
    let input = field(
        &s.desk.filter,
        "picker-search",
        if d.current().ns.is_empty() {
            "All namespaces"
        } else {
            &d.current().ns
        },
        p,
        28.,
    )
    .on_mount_any(|tx| tx.focus("picker-search", false))
    .on_edit(|s: &mut Workspace| {
        s.highlight = 1;
        &mut s.desk.filter
    })
    .on_submit(move |s: &mut Workspace, _| {
        if let Some(v) = s.options().get(selected) {
            s.choose(v)
        }
    });
    let ids = names.clone();
    let content = col()
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            n,
            30.,
            move |_: &Workspace, n| format!("choice-{}", ids[n]).into(),
            move |s: &Workspace, idx| {
                let v = names[idx].clone();
                let checked = if idx == 0 {
                    s.list(id).current().ns.is_empty()
                } else {
                    v == s.list(id).current().ns
                };
                let active = idx == selected && !checked;
                let fg = if active { WHITE } else { p.fg };
                let mut b = area("ns-option", &v, p)
                    .w_full()
                    .h(30.)
                    .px(10.)
                    .fill(if active { p.blue } else { CLEAR })
                    .child(label(&v, 13., if checked { 500. } else { 400. }, fg))
                    .child(space());
                if checked {
                    b = b.child(label("✓", 12., 500., fg))
                }
                b.on_press(move |s: &mut Workspace| s.choose(&v))
            },
        );
    el().absolute(0., 0.)
        .size(w, h)
        .on_background_press(|s: &mut Workspace| s.desk.picker = None)
        .child(
            col()
                .key("namespaces")
                .absolute(x.min(w - 184.), y.min(h - 100.))
                .gap(4.)
                .role("dialog")
                .modal(true, |s: &mut Workspace| s.desk.picker = None)
                .child(
                    row()
                        .w(width)
                        .h(28.)
                        .radius(7.)
                        .fill(p.card)
                        .border(2., p.blue)
                        .px(10.)
                        .child(input),
                )
                .child(
                    col()
                        .w(width.max(180.))
                        .h((n as f32 * 30. + 10.).min(300.))
                        .padding(5.)
                        .fill(p.win)
                        .shadow(8., 22., Color::BLACK.alpha(0.26))
                        .radius(10.)
                        .child(
                            fill()
                                .key(format!("ns-choices-{}", s.desk.filter.text))
                                .scroll(ScrollSpec {
                                    stick_bottom: false,
                                })
                                .child(content),
                        ),
                ),
        )
}
fn modal(s: &Workspace, p: P, width: f32, height: f32) -> El {
    let d = &s.desk;

    let choices = if s.picker_page == 0 {
        s.options()
    } else {
        Vec::new()
    };
    let selected = s.highlight.min(choices.len().saturating_sub(1));
    let compact = width <= 900.;
    let mw = if compact {
        width
    } else {
        (width - 80.).min(if width >= 1600. { 1200. } else { 1100. })
    };
    let mh = if compact {
        height
    } else {
        (height - 80.).min(if width >= 1600. { 800. } else { 720. })
    };
    let mut tabs = row().h(26.).gap(1.).padding(2.).radius(7.).fill(p.ctrl);
    for (idx, label_str) in ["Quick Find", "Manage Groups", "Cloud Discovery"]
        .into_iter()
        .enumerate()
    {
        let b = area(format!("picker-tab-{idx}"), label_str, p)
            .h(22.)
            .w([85.390625, 115.15625, 118.453125][idx])
            .center()
            .radius(5.)
            .fill(if idx == s.picker_page { p.card } else { CLEAR })
            .hover(CLEAR)
            .child(label(
                label_str,
                12.,
                500.,
                if idx == s.picker_page { p.fg } else { p.sub },
            ));
        tabs = tabs.child(b.on_press(move |s: &mut Workspace| s.picker_tab(idx)))
    }
    let input = field(&d.filter, "picker-search", "Search clusters...", p, 32.)
        .on_edit(|s: &mut Workspace| {
            s.highlight = 0;
            s.manager.keyboard(true);
            &mut s.desk.filter
        })
        .on_mount_any(|tx| tx.focus("picker-search", false))
        .on_submit(move |s: &mut Workspace, _| {
            let v = s.options();
            if let Some(choice) = v.get(selected.min(v.len().saturating_sub(1))) {
                s.choose(choice)
            }
        });
    // Keep the drop shadow outside the clip used for opaque tab content.
    let radius = if compact { 0. } else { 12. };
    let frame = col()
        .size(mw, mh)
        .radius(radius)
        .fill(p.win)
        .box_shadow(rune::Shadow {
            y: 30.,
            // Rune and Chromium use different Gaussian approximations.
            blur: if p.dark { 86. } else { 80. },
            spread: -20.,
            color: Color::BLACK.alpha(if p.dark { 0.8 } else { 0.45 }),
            ..Default::default()
        })
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.12)
            } else {
                Color::BLACK.alpha(0.18)
            },
            ..Default::default()
        });
    let mut sheet = col()
        .key("picker")
        .size(mw, mh)
        .clip_rounded(radius)
        .role("dialog")
        .label("Cluster selector")
        .modal(true, |s: &mut Workspace| s.close_picker())
        // Modal key previews run before Rune dismisses a dialog or edits its field.
        .on_key_preview(|s: &mut Workspace, e, tx| {
            if (e.is_command('f') || e.is_command('F')) && s.picker_page < 2 {
                tx.focus(
                    if s.picker_page == 1 {
                        "group-search"
                    } else {
                        "picker-search"
                    },
                    false,
                );
                return true;
            }
            if s.picker_page == 2 && s.manager.role_choice.is_some() {
                return picker::role_key(s, e, tx);
            }
            if s.picker_page == 2 && s.manager.importing.is_some() && e.key == Key::Escape {
                s.manager.importing = None;
                return true;
            }
            if s.picker_page == 2 && s.manager.provider == 0 && s.manager.portal_menu.is_some() {
                if e.key == Key::Escape {
                    s.manager.portal_menu = None;
                    s.manager.portal_confirm = None;
                    return true;
                }
                if tx.focused() == Some("portal-label") && e.key == Key::Enter {
                    s.portal_action("save");
                    return true;
                }
            }
            if s.picker_page == 2 && s.manager.add_sso && s.manager.provider == 0 {
                if let Some(idx) = s.manager.region_choice {
                    let last = manager::REGIONS.len() - 1;
                    let next = match e.key {
                        Key::Up => idx.saturating_sub(1),
                        Key::Down => (idx + 1).min(last),
                        Key::Home => 0,
                        Key::End => last,
                        Key::Enter => {
                            s.choose_region(idx);
                            tx.focus("portal-region", false);
                            return true;
                        }
                        Key::Escape => {
                            s.manager.region_choice = None;
                            tx.focus("portal-region", false);
                            return true;
                        }
                        _ => return false,
                    };
                    s.manager.region_choice = Some(next);
                    tx.scroll_into_view(format!("region-{}", manager::REGIONS[next].1));
                    return true;
                }
                if tx.focused() == Some("portal-url") && e.key == Key::Enter {
                    s.login_new_portal();
                    return true;
                }
            }
            if s.picker_page == 1 && e.key == Key::Escape {
                return s.cancel_group_edit();
            }
            if s.picker_page != 0 || tx.focused() != Some("picker-search") {
                return false;
            }
            match e.key {
                Key::Escape => tx.blur(),
                Key::Up | Key::Down => {
                    s.key(e);
                    if let Some(v) = s.options().get(s.highlight) {
                        tx.scroll_into_view(format!("choice-{v}"));
                    }
                }
                _ => return false,
            }
            true
        })
        .child(
            row()
                .w_full()
                .h(51.)
                .center_y()
                .pl(if compact { 14. } else { 18. })
                .pr(if compact { 10. } else { 14. })
                .child(tabs)
                .child(space())
                .child(picker::spaces_button(p))
                .child(space())
                .child(
                    area("cancel", "Close", p)
                        .size(28., 28.)
                        .center()
                        .child(pic(&i::X, 15., p.sub))
                        .on_press(|s: &mut Workspace| s.close_picker()),
                ),
        )
        .child(hline(p));
    if s.picker_page != 0 {
        sheet = sheet.child(picker::body(s, p, mw, mh, compact));
    } else {
        sheet = sheet
            .child(picker::search_header(input, p, mw))
            .child(hline(p));
        if d.ready
            && d.current().cluster.is_empty()
            && d.filter.text.is_empty()
            && let Some(previous) = &s.previous_session
        {
            let name = previous["active"].as_str().unwrap_or_default();
            if d.clusters.iter().any(|c| c == name) {
                sheet = sheet.child(
                    area("restore-session", "Restore previous workspace", p)
                        .w_full()
                        .h(42.)
                        .px(18.)
                        .gap(8.)
                        .child(pic(&i::TIME, 15., p.blue))
                        .child(label("Restore previous workspace", 13., 500., p.blue))
                        .child(space())
                        .child(label(name, 12., 400., p.sub))
                        .on_press(session::restore),
                );
            }
        }
        if !d.ready || choices.is_empty() {
            sheet = sheet.child(picker::empty(d, p));
        } else {
            let keys = Rc::new(choices);
            let vals = keys.clone();
            let items = col()
                .w_full()
                .growth(rune::GrowthSpec::default())
                .virtual_rows(
                    keys.len(),
                    44.,
                    move |_: &Workspace, n| format!("choice-{}", keys[n]).into(),
                    move |s: &Workspace, n| picker::choice(s, &vals[n], n, selected, p),
                );
            sheet = sheet.child(
                fill().px(10.).pt(8.).pb(10.).child(
                    fill()
                        .key(format!("choices-{}", d.filter.text))
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(items),
                ),
            );
        }
    }
    el().absolute(0., 0.)
        .size(width, height)
        .fill(Color::BLACK.alpha(if p.dark { 0.38 } else { 0.18 }))
        .center()
        .on_background_press(|s: &mut Workspace| s.close_picker())
        .child(frame.child(sheet))
}
fn grip(key: &str, w: f32, h: f32, p: P) -> El {
    el().key(key.to_string())
        .size(w, h)
        .hover(p.blue.alpha(0.36))
        .press(p.blue)
}
fn selection_tint(p: P) -> Color {
    p.blue.alpha(if p.dark { 0.18 } else { 0.12 })
}
fn selection_tools(count: usize, id: Id, p: P, open: bool) -> El {
    let count = row()
        .h(18.)
        .px(7.)
        .gap(4.)
        .center_y()
        .radius(5.)
        .fill(selection_tint(p))
        .child(
            label(format!("{count} selected"), 11., 600., p.blue)
                .font(TextStyle::new(11., 600.).features("'tnum' 1")),
        )
        .child(
            area(key_in(id, "clear-selection"), "Clear selection", p)
                .size(16., 16.)
                .center()
                .radius(4.)
                .hover_group()
                .child(pic(&i::X, 11., p.dim).group_color(p.fg))
                .on_press(move |s: &mut Workspace| s.clear_checks(id)),
        );
    let hovered = rgb(if p.dark { 0x383839 } else { 0xf4f4f4 });
    let button = area(key_in(id, "bulk-actions"), "Actions", p)
        .h(24.)
        .px(9.)
        .gap(5.)
        .fill(if open { hovered } else { p.card })
        .hover(CLEAR)
        .hover_fill(hovered)
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.14)
            } else {
                Color::BLACK.alpha(0.13)
            },
            ..Default::default()
        })
        .shadow(1., 2., Color::BLACK.alpha(0.08))
        .child(label("Actions", 11.5, 500., p.fg))
        .child(pic(&i::DOWN, 12., p.dim.alpha(0.6)))
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            s.grid.focus_list(id);
            // Anchor to the actual right edge, including split-pane and multi-digit counts.
            tx.read_layout(
                key_in(id, "bulk-actions"),
                move |s: &mut Workspace, rect, _| {
                    if let Some([x, y, w, h]) = rect {
                        s.menu = Some((Menu::Bulk(id), x + w, y + h + 4.));
                    }
                },
            );
        });
    row().h(24.).center_y().gap(10.).child(count).child(button)
}
fn controls(s: &Workspace, p: P, w: f32, n: usize, id: Id) -> El {
    let t = s.list(id).current();
    let shown = n;
    let n = s.list(id).inventory.visible.len();
    let filtered = s.filter(id).is_some_and(|f| !f.query.text.is_empty());
    let name = if t.ns.is_empty() {
        "All namespaces"
    } else {
        t.ns.as_str()
    };
    let query = field(
        s.filter(id)
            .map(|f| &f.query)
            .unwrap_or(&TextEdit::default()),
        &key_in(id, "resource-search"),
        &format!("Filter {} · reason: or res", t.kind.1),
        p,
        28.,
    )
    .on_edit(move |s: &mut Workspace| {
        s.grid.focus_list(id);
        &mut s.filter_mut(id).query
    });
    let selected = s.filter(id).map_or(0, |f| f.checked.len());
    let open = matches!(s.menu, Some((Menu::Bulk(list), _, _)) if list == id);
    if selected > 0 && w < 555. {
        let compact = row()
            .key(key_in(id, "controls"))
            .size(w, 39.)
            .px(8.)
            .gap(6.)
            .center_y()
            .clip_rounded(0.)
            .child(selection_tools(selected, id, p, open));
        if w < 270. {
            return compact;
        }
        return compact.child(search(query, p, 28.).grow(1.).min_w(0.));
    }
    let squeeze = (588. - w).max(0.);
    let ns_width = (186. - 0.85 * squeeze).max(160.);
    let mut r = row()
        .key(key_in(id, "controls"))
        .size(w, 39.)
        .px(10.)
        .center_y()
        .gap(10.)
        .clip_rounded(0.);
    if t.kind.namespaced() {
        r = r.child(
            row()
                .center_y()
                .gap(8.)
                .child(
                    text("Namespaces:")
                        .font(TextStyle::new(12., 400.).lh(18.))
                        .color(p.sub)
                        .w(76.46875),
                )
                .child(
                    area(key_in(id, "namespace"), "Namespaces", p)
                        .h(28.)
                        .w(ns_width)
                        .pl(11.)
                        .pr(5.)
                        .fill(p.card)
                        .border(1., p.line)
                        .child(label(name, 12.5, 500., p.fg).grow(1.))
                        .child(
                            el().size(18., 18.)
                                .center()
                                .radius(5.)
                                .fill(p.blue)
                                .child(pic(&i::DOWN, 12., WHITE)),
                        )
                        .on_press(move |s: &mut Workspace| {
                            s.grid.focus_list(id);
                            s.pick(Picker::Namespace)
                        }),
                ),
        );
    }
    r = r.child(if squeeze > 0. {
        col()
            .w((w - 364.5 - ns_width).clamp(30., 47.5))
            .gap(3.)
            .child(label(n.to_string(), 11.5, 400., p.sub))
            .child(label("items", 11.5, 400., p.sub))
    } else {
        label(format!("{n} items"), 11.5, 400., p.sub).min_w(47.53125)
    });
    if selected > 0 {
        r = r.child(selection_tools(selected, id, p, open));
    }
    if squeeze == 0. {
        r = r.child(space())
    }
    let mut control = search(query, p, 28.)
        .w(if selected > 0 {
            (w - 557.).clamp(0., 230.)
        } else {
            230.
        })
        .fill(if p.dark { rgb(0x353539) } else { rgb(0xefeff0) });
    if filtered {
        control = control
            .child(
                label(format!("{shown} of {n}"), 11., 400., p.sub)
                    .key(key_in(id, "resource-count")),
            )
            .child(
                area(key_in(id, "clear-resource-search"), "Clear search", p)
                    .size(16., 20.)
                    .center()
                    .child(pic(&i::X, 12., p.sub))
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                        s.filter_mut(id).query = TextEdit::default();
                        tx.focus(key_in(id, "resource-search"), false)
                    }),
            );
    }
    if selected > 0 && w < 663. {
        r
    } else {
        r.child(control)
    }
}
#[derive(Clone, Copy)]
struct Column(&'static str, Option<Sort>, f32);
fn columns(k: Kind, s: &Workspace, w: f32) -> Vec<Column> {
    use Sort::*;
    let mut v = vec![Column("", None, 26.), Column("Name", Some(Name), 236.)];
    if k.namespaced() {
        v.push(Column("Namespace", Some(Namespace), 101.));
    }
    if k == POD {
        v.push(Column("Containers", Some(Containers), 85.));
        v.push(Column("Status", Some(Status), 207.));
        v.push(Column("Ready", Some(Ready), 85.));
        v.push(Column("Restarts", Some(Restarts), 71.));
    } else if matches!(k.1, "deployments" | "statefulsets" | "daemonsets") {
        v.push(Column("Status", Some(Status), 207.));
        v.push(Column("Ready", Some(Ready), 85.));
    } else {
        for (index, &(name, width)) in resources::schema(k).iter().enumerate() {
            v.push(Column(name, Some(Field(index)), width))
        }
    }
    v.push(Column("Age", Some(Age), 51.));
    let total = v.iter().map(|c| c.2).sum::<f32>();
    for (idx, c) in v.iter_mut().enumerate() {
        c.2 = if s.resize[idx] > 0. {
            s.resize[idx]
        } else {
            c.2 * (w / total).max(1.)
        }
    }
    v
}
fn tick(checked: bool, selected: bool, p: P) -> El {
    let bg = match (checked, selected) {
        (true, true) => WHITE,
        (true, false) => p.blue,
        (false, true) => WHITE.alpha(0.25),
        (false, false) => p.card,
    };
    let b = el()
        .size(14., 14.)
        .radius(4.)
        .fill(bg)
        .group_fill(rgb(if p.dark { 0x383839 } else { 0xf4f4f4 }))
        .center();
    if checked {
        b.shadow(0.5, 1., Color::BLACK.alpha(0.12)).child(pic(
            &i::TABLE_CHECK,
            14.,
            if selected { p.blue } else { WHITE },
        ))
    } else {
        b.box_shadow(rune::Shadow {
            spread: 0.5,
            color: if selected {
                WHITE.alpha(0.4)
            } else if p.dark {
                WHITE.alpha(0.14)
            } else {
                Color::BLACK.alpha(0.13)
            },
            ..Default::default()
        })
    }
}
fn header(s: &Workspace, p: P, cols: &[Column], w: f32, id: Id, keys: &[String]) -> El {
    let d = s.list(id);
    let t = d.current();
    let all_checked = !keys.is_empty()
        && s.filter(id).is_some_and(|f| {
            f.checked.len() >= keys.len()
                && keys.iter().all(|key| {
                    d.inventory
                        .rows
                        .get(key)
                        .is_some_and(|item| f.checked.get(key) == Some(&item.uid))
                })
        });
    let mut head = row().size(w, 26.).center_y();
    for (idx, &Column(name, sort, width)) in cols.iter().enumerate() {
        if idx == 0 {
            head = head.child(
                area(key_in(id, "select-all"), "Select all rows", p)
                    .w(width)
                    .h_full()
                    .pl(6.)
                    .pt(1.65625)
                    .hover_group()
                    .hover(CLEAR)
                    .center()
                    .child(tick(all_checked, false, p))
                    .on_press(move |s: &mut Workspace| {
                        s.grid.focus_list(id);
                        s.toggle_all(id);
                    }),
            );
            continue;
        }
        let order = if sort == Some(t.sort) {
            if t.desc { " ↓" } else { " ↑" }
        } else {
            ""
        };
        let mut b = area(key_in(id, &format!("sort-{idx}")), name, p)
            .w(width)
            .h_full()
            .pl(if idx > 1 { 7. } else { 6. })
            .child(label(format!("{name}{order}"), 11.5, 500., p.sub));
        if let Some(sort) = sort {
            b = b.on_press(move |s: &mut Workspace| {
                s.grid.focus_list(id);
                s.grid.range_anchor = None;
                s.list_mut(id).sort(sort)
            })
        }
        b = b
            .child(el().absolute(width, 0.).size(1., 26.).fill(hair(p)))
            .child(
                grip(&key_in(id, &format!("column-{idx}")), 5., 26., p)
                    .absolute(width - 5., 0.)
                    .on_drag(move |s: &mut Workspace, g, tx| {
                        tx.instant();
                        if g.phase == Phase::Down {
                            g.data = width
                        }
                        s.resize[idx] = (g.data + g.dx).max(40.);
                    }),
            );
        head = head.child(b);
    }
    head
}
fn ready_badge(badge: inventory::ReadyBadge, p: P, selected: bool) -> El {
    use inventory::ReadyBadge::*;
    let (text, ink) = match badge {
        Containers(true) => ("Ready".into(), p.fg),
        Containers(false) => ("Not Ready".into(), p.red),
        Condition(true) => ("True".into(), p.fg),
        Condition(false) => ("False".into(), p.red),
        Replicas(n, total) => {
            let ink = if n == total && total > 0 {
                p.fg
            } else if n > 0 {
                p.orange
            } else {
                p.red
            };
            (format!("{n}/{total}"), ink)
        }
        Unknown => ("-".into(), p.fg),
    };
    label(text, 12.5, 400., if selected { WHITE } else { ink })
}
fn restart_style(count: u64, p: P, selected: bool) -> (f32, Color) {
    let (weight, ink) = match count {
        0..=2 => (400., p.dim),
        3..=5 => (500., p.orange),
        _ => (600., p.red),
    };
    (weight, if selected { WHITE } else { ink })
}
#[test]
fn status_shows_waiting_reason_in_init_order_without_replacing_phase() {
    use inventory::BadgeTone::*;
    use serde_json::json;
    let mut row = json!({"phase":"Running","initContainerStatuses":[
        {"state":{"terminated":{"reason":"Error"}}},
        {"state":{"waiting":{"reason":"PodInitializing"}}}],
        "containerStatuses":[{"state":{"waiting":{"reason":"CrashLoopBackOff"}}}]});
    let status = |v: &serde_json::Value| Item::from(v, POD).status_badge;
    assert_eq!(status(&row), ("Running · PodInitializing".into(), Neutral));
    row["initContainerStatuses"][1]["state"]["waiting"]["reason"] = json!("");
    assert_eq!(status(&row), ("Running · CrashLoopBackOff".into(), Danger));
    assert!(Item::from(&row, POD).matches_search("status:running"));
    row["containerStatuses"] = json!([]);
    assert_eq!(status(&row), ("Running".into(), Success));
    assert_eq!(
        status(&json!({"conditions":[{"type":"Ready","status":"False"}]})),
        ("Not Ready".into(), Warning)
    );
    assert_eq!(status(&json!({})), ("-".into(), Neutral));
}
#[test]
fn readiness_follows_reported_containers_and_replica_counts() {
    use inventory::{KINDS, ReadyBadge::*};
    use serde_json::json;
    let badge = |v, kind| Item::from(&v, kind).ready_badge;
    let completed = Item::from(
        &json!({"phase":"Succeeded","containerStatuses":[
        {"ready":false,"state":{"terminated":{"reason":"Completed"}}},
        {"ready":true}]}),
        POD,
    );
    assert_eq!(completed.ready_badge, Containers(true));
    assert_eq!(completed.ready, "1/2");
    assert_eq!(
        badge(json!({"phase":"Running","containerStatuses":[]}), POD),
        Containers(false)
    );
    assert_eq!(
        badge(
            json!({"phase":"Running","containerStatuses":[{"ready":false,
        "state":{"terminated":{"reason":"Error"}}}]}),
            POD
        ),
        Containers(false)
    );
    assert_eq!(
        badge(
            json!({"conditions":[{"type":"Ready","status":"True"}]}),
            POD
        ),
        Condition(true)
    );
    assert_eq!(badge(json!({}), POD), Unknown);
    assert_eq!(
        badge(
            json!({"replicas":4,"statusReplicas":2,"readyReplicas":2}),
            KINDS[1]
        ),
        Replicas(2, 2)
    );
    assert_eq!(
        badge(json!({"replicas":4,"statusReplicas":0}), KINDS[2]),
        Replicas(0, 0)
    );
    assert_eq!(
        badge(
            json!({"desiredNumberScheduled":4,"numberReady":3}),
            KINDS[3]
        ),
        Replicas(3, 4)
    );
}
#[test]
fn restart_tones_respect_thresholds_and_selection() {
    for dark in [false, true] {
        let p = colors(dark);
        for (n, w, c) in [
            (0, 400., p.dim),
            (2, 400., p.dim),
            (3, 500., p.orange),
            (5, 500., p.orange),
            (6, 600., p.red),
            (12, 600., p.red),
        ] {
            assert_eq!(restart_style(n, p, false), (w, c));
            assert_eq!(restart_style(n, p, true), (w, WHITE));
        }
    }
}
fn resource_row(s: &Workspace, p: P, item: &Item, cols: &[Column], w: f32, n: usize, id: Id) -> El {
    let d = s.list(id);
    let key = item.key.clone();

    let selected = d.selected.as_ref() == Some(&key);
    let checked = s
        .filter(id)
        .is_some_and(|f| f.checked.get(&key) == Some(&item.uid));
    let fg = if selected { WHITE } else { p.fg };
    let ns = if selected { WHITE } else { p.blue };
    let bg = if selected {
        p.blue
    } else if n % 2 == 1 {
        p.stripe
    } else {
        p.bg
    };
    let mut r = area("res", &key, p)
        .size(w, 30.)
        .radius(0.)
        .fill(bg)
        .hover_group()
        .hover(bg);
    for &Column(name, sort, width) in cols {
        let cell =
            if let Some(Sort::Field(index)) = sort {
                let value = resources::display(item, index, name, fixture::clock(s));
                if resources::LOAD_COLUMNS.contains(&index)
                    && let Some(meters) = &item.node_meters
                {
                    table_view::node_meter(meters, index, &value, p, fg, selected)
                        .key(key_in(id, &format!("node-load-{n}-{index}")))
                } else if let Some(column) = item
                    .printer
                    .iter()
                    .find(|c| c.name.eq_ignore_ascii_case(name))
                {
                    table_view::printer_value(&column.value, column.date, fixture::clock(s), p, fg)
                } else if matches!(name, "Programmed" | "Accepted") {
                    table_view::printer_value(&value, false, fixture::clock(s), p, fg)
                } else {
                    label(&value, 12.5, 400., fg).help(value.clone())
                }
            } else {
                match name {
                    "" => {
                        let check = key.clone();
                        let uid = item.uid.clone();
                        area(key_in(id, &format!("check-{n}")), "Select row", p)
                            .w((width - 6.).max(14.))
                            .h(26.)
                            .pt(2.421875)
                            .hover_group()
                            .center()
                            .hover(CLEAR)
                            .child(tick(checked, selected, p))
                            .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                                s.grid.focus_list(id);
                                s.toggle_check(id, &check, &uid, tx.mods().shift);
                            })
                    }
                    "Name" => label(&item.name, 12.5, 400., fg).help(item.name.clone()),
                    "Namespace" => table_view::namespace_cell(id, d.watch_id, item, ns),
                    "Containers" => {
                        let mut b = row().center_y().gap(4.);
                        for ready in &item.container_ready {
                            b = b.child(dot(8., if *ready { p.green } else { p.orange }))
                        }
                        b
                    }
                    "Status" => {
                        use inventory::BadgeTone::*;
                        let (status, tone) = &item.status_badge;
                        let ink = match tone {
                            Success => p.green,
                            Danger => p.red,
                            Warning => p.orange,
                            Neutral => p.sub,
                        };
                        let text = if !selected && *tone == Danger {
                            p.red
                        } else {
                            fg
                        };
                        row().center_y().gap(6.).child(dot(7., ink)).child(
                            label(status.as_ref(), 12.5, 400., text).help(status.to_string()),
                        )
                    }
                    "Ready" => ready_badge(item.ready_badge, p, selected),
                    "Restarts" => {
                        let (weight, ink) = restart_style(item.restarts, p, selected);
                        label(item.restarts.to_string(), 12.5, weight, ink)
                            .help(format!("{} restarts", item.restarts))
                    }
                    "Cluster IP" => label(&item.node, 12.5, 400., fg),
                    _ => label(fixture::relative_age(s, item.created), 12.5, 400., fg)
                        .font(TextStyle::new(12.5, 400.).features("'tnum' 1")),
                }
            };
        r = r.child(
            row()
                .h_full()
                .w(width)
                .pl(6.)
                .center_y()
                // As in the DOM, the stripe belongs to the row, while checked
                // and hover fills replace one another on its cells.
                .fill(if checked && !selected {
                    selection_tint(p)
                } else {
                    CLEAR
                })
                .group_fill(if selected {
                    CLEAR
                } else if p.dark {
                    WHITE.alpha(0.055)
                } else {
                    Color::BLACK.alpha(0.045)
                })
                .clip_rounded(0.)
                .child(cell),
        );
    }
    if d.current().kind.1 == "nodes" {
        let target = key.clone();
        let uid = item.uid.clone();
        let watch = d.watch_id;
        r = r.on_secondary_press(move |s: &mut Workspace, pos, _| {
            if s.panel.page != Page::Closed || s.grid.pane_of(id).is_none() {
                return;
            }
            let d = s.list(id);
            if d.watch_id != watch
                || d.inventory
                    .rows
                    .get(&target)
                    .is_none_or(|row| row.uid != uid)
            {
                return;
            }
            s.record();
            s.select_from(id, &target);
            s.open_panel(Page::Actions);
            if s.panel.page == Page::Actions {
                s.panel.node.anchor = Some([pos.x, pos.y]);
            }
        });
    }
    let pin_key = key.clone();
    r.on_press(move |s: &mut Workspace| {
        s.record();
        s.select_from(id, &key)
    })
    .on_double_press(move |s: &mut Workspace| {
        s.select_from(id, &pin_key);
        s.pin_detail()
    })
}
#[path = "table_view.rs"]
mod table_view;
fn table(s: &Workspace, p: P, w: f32, h: f32, id: Id, head: El) -> El {
    let d = s.list(id);
    // The watch publishes an immutable ordered snapshot. All unfiltered
    // renders can share its keys, including while a divider is being dragged.
    let keys = if s.filter(id).is_none_or(|f| f.query.text.trim().is_empty()) {
        d.inventory.visible.clone()
    } else {
        Arc::new(s.visible_in(id).into_iter().map(str::to_owned).collect())
    };
    let n = keys.len();
    let cols = columns(d.current().kind, s, w - 8.);
    let cw = cols.iter().map(|c| c.2).sum::<f32>();
    let mut table = col()
        .key(key_in(id, "resource-list"))
        .size(w, h)
        .clip_rounded(0.)
        .child(head)
        .child(hline(p))
        .child(controls(s, p, w, n, id))
        .child(thin_line(hair(p)));
    let mut banner_height = 0.;
    if let Some(status) = table_view::lost(s, id, p) {
        banner_height += table_view::BANNER_HEIGHT;
        table = table.child(status);
    }
    if n > 0
        && let Some(banner) = table_view::banner(d, id, p)
    {
        banner_height += table_view::BANNER_HEIGHT;
        table = table.child(banner);
    }
    let viewport = (w - 8.).max(1.);
    let overflow = cw > viewport + 0.1;
    let bottom = if overflow { 8. } else { 0. };
    let mut body = col()
        .w(cw)
        .pb(bottom)
        .h_full()
        .child(header(s, p, &cols, cw, id, &keys))
        .child(thin_line(hair(p)));
    let offset = rune::Live::new([0., 0.]);
    let track_h = (h - 76. - bottom - banner_height).max(0.);
    let content_h = n as f32 * 30.;
    let thumb_h = (track_h * track_h / (content_h + 27.).max(1.))
        .max(24.)
        .min(track_h);
    let travel = track_h - thumb_h;
    let max_scroll = (content_h + 27. - track_h).max(0.);
    let key = format!("rows-{}", d.watch_id);
    let sync = offset.clone();
    if n == 0 {
        body = body.child(table_view::empty(s, id, viewport.min(cw), p));
    } else {
        let ids = keys.clone();
        let rows = col()
            .w(cw)
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                n,
                30.,
                move |_: &Workspace, n| key_in(id, &format!("res-{}", ids[n])).into(),
                move |s: &Workspace, n| {
                    s.list(id)
                        .inventory
                        .rows
                        .get(&keys[n])
                        .map(|item| resource_row(s, p, item, &cols, cw, n, id))
                        .unwrap_or_else(el)
                },
            );
        body = body.child(
            fill()
                .key(key.clone())
                .on_scroll_offset(move |at| {
                    sync.set([
                        0.,
                        travel * (at.offset[1] / max_scroll.max(1.)).clamp(0., 1.),
                    ]);
                })
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(rows),
        )
    }
    let thumb = if p.dark { rgb(0x3e3e42) } else { rgb(0xe4e4e6) };
    let bar = ScrollBarStyle::native(thumb, p.dim)
        .horizontal()
        .inside()
        .webkit_parts(8., 2., 0.)
        .always_visible()
        .track(p.bg);
    let columns = row()
        .key(key_in(id, "columns"))
        .w(viewport)
        .h_full()
        .scroll_x()
        .child(body);
    let mut gutter = col().w(8.).h_full();
    if travel > 0. {
        gutter = gutter.child(
            el().key(key_in(id, "rows-thumb"))
                .w(8.)
                .h(thumb_h)
                .live_offset(&offset)
                .center()
                .child(el().w(4.).h((thumb_h - 4.).max(1.)).radius(2.).fill(thumb))
                .on_drag(move |_: &mut Workspace, g, tx| {
                    tx.instant();
                    if g.phase == Phase::Down {
                        g.data = offset.get()[1]
                    }
                    tx.scroll_to_y(
                        key.clone(),
                        ((g.data + g.dy) / travel).clamp(0., 1.) * max_scroll,
                    );
                }),
        );
    }
    table.child(
        row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .shrink()
            .clip_rounded(0.)
            .child(if overflow {
                columns.scroll_bar_styled(bar)
            } else {
                columns
            })
            .child(gutter),
    )
}
fn action(key: &str, name: &str, svg: Option<&'static Icon>, p: P) -> El {
    area(key, name, p)
        .fill(p.card)
        .border(0.5, p.line)
        .grow(1.)
        .w(0.)
        .h(28.)
        .gap(6.)
        .px(8.)
        .child(if let Some(icon) = svg {
            pic(icon, 13., p.blue)
        } else {
            mono("$", 12., 600., p.blue)
        })
        .child(label(name, 12., 500., p.fg))
}
fn prop(name: &str, value: &str, ink: Color, p: P) -> El {
    row()
        .w_full()
        .center_y()
        .h(if name == "Created" || name == "Labels" {
            34.
        } else {
            32.8
        })
        .pl(14.)
        .pr(
            if matches!(name, "Namespace" | "Created" | "Node" | "Pod IP") {
                35.
            } else {
                14.
            },
        )
        .gap(4.)
        .child(label(
            name,
            12.5,
            400.,
            if name == "Labels" { p.fg } else { p.sub },
        ))
        .child(space())
        .child(if name == "Created" {
            pic(&i::TIME, 11., p.dim)
        } else {
            el()
        })
        .child(
            if matches!(name, "UID" | "Pod IP") {
                mono(value, 12.5, 400., ink)
            } else {
                label(value, 12.5, 400., ink)
            }
            .help(value.to_string()),
        )
}
#[path = "inspector_view.rs"]
mod inspector_view;
use inspector_view::properties;
fn detail(s: &Workspace, item: &Item, p: P, w: f32) -> El {
    let d = s.inspected();
    let k = d.current().kind;
    let status = if item.phase.is_empty() {
        &item.status
    } else {
        &item.phase
    };
    let head = if s.selected_in_center() {
        el()
    } else {
        center::detail_header(s, p, w)
    };
    let tint = if status == "Running" || item.health == Health::Good {
        p.green
    } else {
        p.orange
    };
    let info = row()
        .h(62.)
        .px(16.)
        .pt(14.)
        .gap(12.)
        .child(
            el().size(36., 36.)
                .radius(9.)
                .linear_gradient(160_f32.to_radians(), tile_stops(tint, 0.32))
                .box_shadow(rune::Shadow {
                    y: 2.,
                    blur: 6.,
                    color: tint.alpha(0.35),
                    ..Default::default()
                })
                .border(0.5, WHITE.alpha(0.45))
                .center()
                .child(pic(center::kind_icon(k), 18., WHITE)),
        )
        .child(
            col()
                .shrink()
                .gap(3.)
                .child(
                    area("copy-resource-name", "Copy resource name", p)
                        .h(18.)
                        .child(
                            label(&item.name, 14., 600., p.fg)
                                .font(TextStyle::new(14., 600.).tracking(-0.2))
                                .help(item.name.clone()),
                        )
                        .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                            if let Some(item) = s.inspected().item() {
                                tx.copy(item.name.clone())
                            }
                        }),
                )
                .child(
                    row()
                        .h(18.)
                        .gap(7.)
                        .center_y()
                        .child(label(
                            format!("{}  ·  {}  ·", k.3, item.ns),
                            12.,
                            400.,
                            p.sub,
                        ))
                        .child(dot(7., tint))
                        .child(label(status, 12., 400., p.fg)),
                ),
        );
    let pair = |a, b| row().gap(6.).w_full().child(a).child(b);
    let buttons = col()
        .w_full()
        .px(15.)
        .gap(4.)
        .child(pair(
            if Desk::log_resource(k).is_some() {
                action("logs", "Logs", Some(&i::LOG), p).on_press(|s: &mut Workspace| s.show_logs())
            } else {
                action("refresh", "Refresh", Some(&i::LOG), p).on_press(|s: &mut Workspace| {
                    if s.demo {
                        fixture::detail(s.inspected_mut())
                    } else {
                        s.inspected_mut().reload()
                    }
                })
            },
            action("edit", "Edit", Some(&i::EDIT), p)
                .on_press(|s: &mut Workspace| s.open_panel(Page::Edit)),
        ))
        .child(pair(
            if k == POD {
                action("shell", "Shell", None, p)
                    .on_press(|s: &mut Workspace| s.open_panel(Page::Shell))
            } else if k.1 == "services" {
                action("service-forward", "Port Forward", None, p)
                    .on_press(|s: &mut Workspace| s.open_panel(Page::Forward))
            } else if matches!(k.1, "deployments" | "statefulsets" | "replicasets") {
                action("workload-scale", "Scale", None, p)
                    .on_press(|s: &mut Workspace| s.open_panel(Page::Scale))
            } else {
                action("resource-events", "Events", Some(&i::EVENTS), p)
                    .on_press(|s: &mut Workspace| s.open_panel(Page::Events))
            },
            action("topology", "Topology", Some(&i::NODES), p)
                .on_press(|s: &mut Workspace| s.resource_topology()),
        ));
    let buttons = if item.name.is_empty() || k.3.is_empty() {
        buttons
    } else {
        buttons.child(pair(
            action("ask-spaces", "Ask in Spaces", Some(&i::SPACES), p)
                .help("Review a resource reference before pasting it into a Herdr session")
                .on_press(Workspace::resource_spaces),
            action("ask", "Ask AI", Some(&i::AI), p)
                .help("Ask AI about this resource (⌘J)")
                .on_press(|s: &mut Workspace| s.resource_chat()),
        ))
    };
    let mut more = action("more", "More", Some(&i::MORE), p)
        .hover(if p.dark { rgb(0x38383a) } else { rgb(0xf4f4f4) })
        .label("More actions")
        .on_hover_change(|s: &mut Workspace, inside, _| {
            if !inside {
                s.more_dismissed = false;
            }
        });
    if !s.more_dismissed {
        more = more.help("More actions").help_side(rune::Side::Right);
    }
    let buttons = buttons.child(pair(
        more.on_layout(|s: &mut Workspace, bounds| s.more_bounds = bounds)
            .on_press(|s: &mut Workspace| s.open_panel(Page::Actions)),
        el().w(0.).grow(1.).px(8.),
    ));
    col()
        .w(w)
        .h_full()
        .fill(p.win)
        .child(head)
        .child(hline(p))
        .child(info)
        .child(buttons)
        .child(el().h(15.))
        .child(inspector_view::history_switch(s, p))
        .child(
            fill()
                .key(if s.inspector_history_active() {
                    format!("history-{}", item.uid)
                } else {
                    format!("detail-{}", item.uid)
                })
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(properties(s, item, p)),
        )
}
fn parts(line: &str) -> (&str, &str) {
    let mut fields = line.splitn(3, "  ");
    let stamp = fields.next().unwrap_or_default();
    (stamp, fields.nth(1).unwrap_or_default())
}
const LEVELS: [&str; 4] = ["Error", "Warn", "Info", "Debug"];
pub(super) fn level(msg: &str) -> usize {
    // Same first match and 300-character lookahead as logEngine.detectLevel.
    static KLOG: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[EWIF][0-9]{4}\s").unwrap());
    static LEVEL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i-u:\b(fatal|panic|crit(?:ical)?|error|err)\b|\b(warn(?:ing)?)\b|\b(info)\b|\b(debug|trace|dbg|trc)\b)").unwrap()
    });
    if KLOG.is_match(msg) {
        return match msg.as_bytes()[0] {
            b'W' => 1,
            b'I' => 2,
            _ => 0,
        };
    }
    let head = if msg.len() <= 300 {
        msg
    } else {
        &msg[..msg.char_indices().nth(300).map_or(msg.len(), |(i, _)| i)]
    };
    LEVEL
        .captures(head)
        .and_then(|c| (1..=4).find(|&n| c.get(n).is_some()))
        .map_or(4, |i| i - 1)
}
pub(super) fn log_text(s: &Workspace) -> String {
    let rows = log_rows(s);
    let log = &s.log_desk().tail.feed.log;
    let mut out = String::new();
    for (i, (n, _, _)) in rows.records.iter().enumerate() {
        let (stamp, msg) = parts(log.line(*n).unwrap().text());
        if i != 0 {
            out.push('\n');
        }
        if s.timestamps && !stamp.is_empty() {
            out.push_str(stamp);
            out.push(' ');
        }
        out.push_str(msg);
    }
    out
}
pub(super) fn log_filename(name: &str, container: &str) -> String {
    if container.is_empty() {
        format!("{name}.log")
    } else {
        format!("{name}-{container}.log")
    }
}
#[derive(Default, Clone)]
pub(super) struct LogRows {
    counts: [usize; 5],
    pub hits: usize,
    pub invalid: bool,
    records: Vec<(usize, usize, bool)>,
    max_width: f32,
    matches: Vec<(usize, u64)>,
}

#[cfg(test)]
impl LogRows {
    pub(crate) fn rendered_count(&self) -> usize {
        self.records.len()
    }
}

// The renderer can run on every log batch. Cache only the active expression.
fn pattern(query: &str, case: bool) -> Option<fancy_regex::Regex> {
    type Cached = (String, bool, Option<fancy_regex::Regex>);
    thread_local! { static LAST:std::cell::RefCell<Option<Cached>>=const{std::cell::RefCell::new(None)}; }
    LAST.with_borrow_mut(|last| {
        if let Some((q, c, compiled)) = last
            && q == query
            && *c == case
        {
            return compiled.clone();
        }
        let compiled = fancy_regex::RegexBuilder::new(query)
            .case_insensitive(!case)
            .backtrack_limit(20_000)
            .delegate_size_limit(2 << 20)
            .build()
            .ok();
        *last = Some((query.to_owned(), case, compiled.clone()));
        compiled
    })
}
fn log_columns(w: f32, l: usize, show_time: bool) -> usize {
    let size = if l == 0 { 12. } else { 11. };
    let prefix = if l == 0 { 70. } else { 62. } + if show_time { 94. } else { 0. };
    ((w - prefix - 12.) / (size * 0.603)).floor().max(1.) as usize
}
pub(super) fn segments(
    msg: &str,
    columns: usize,
) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    let mut start = 0;
    msg.char_indices()
        .skip(columns.max(1))
        .step_by(columns.max(1))
        .map(|(i, _)| i)
        .chain(std::iter::once(msg.len()))
        .map(move |end| {
            let r = start..end;
            start = end;
            r
        })
}
// Index by stream generation and the first retained row. A new tail, a
// reconnect or a ring trim must invalidate offsets, even at the same length.
#[derive(Default)]
pub(crate) struct LogIndex {
    source: (u64, u64, u64),
    metadata: Vec<(u8, usize, usize)>,
    filter: Option<(String, bool, bool, bool, u8)>,
    through: usize,
    rows: Arc<LogRows>,
}
pub(super) fn log_rows(s: &Workspace) -> Arc<LogRows> {
    let t = &s.log_desk().tail;
    let log = &t.feed.log;
    let query = &t.query.text;
    let o = s.log_options();
    let mut borrow = o.cache.borrow_mut();
    let state = &mut *borrow;
    let source = (t.id, t.revision, log.evicted_lines());
    let end = t.visible_end();
    if state.source != source || end < state.through || log.line_count() < state.metadata.len() {
        *state = LogIndex {
            source,
            ..Default::default()
        };
    }
    let mask = o.levels.iter().fold(0u8, |mask, l| mask | (1u8 << *l));
    let filter = (query.clone(), o.regex, o.match_case, o.log_filter, mask);
    if state.filter.as_ref() != Some(&filter) {
        state.filter = Some(filter);
        state.through = 0;
        state.rows = Arc::default();
    } else if state.through == end {
        return state.rows.clone();
    }
    for line in log.lines().skip(state.metadata.len()) {
        let (_, msg) = parts(line.text());
        state.metadata.push((
            level(msg) as u8,
            line.text().len() - msg.len(),
            msg.chars().count(),
        ));
    }
    let re = if query.is_empty() {
        None
    } else if o.regex {
        pattern(query, o.match_case)
    } else {
        pattern(&regex::escape(query), o.match_case)
    };
    let rows = Arc::make_mut(&mut state.rows);
    let mut invalid = rows.invalid || (!query.is_empty() && re.is_none());
    // If a valid expression exhausts the backtracking budget, rebuild once
    // without filtering. A failed search must never export a partial result.
    loop {
        let mut retry = false;
        for n in state.through..end {
            let (level, offset, columns) = state.metadata[n];
            let l = level as usize;
            rows.counts[l] += 1;
            if mask != 0 && mask & (1 << l) == 0 {
                continue;
            }
            let hit = if let Some(re) = &re
                && !invalid
            {
                let line = log.line(n).unwrap();
                match re.is_match(&line.text()[offset..]) {
                    Ok(ok) => ok,
                    Err(_) => {
                        retry = true;
                        break;
                    }
                }
            } else {
                false
            };
            if hit || !o.log_filter || re.is_none() || invalid {
                if hit {
                    rows.matches
                        .push((rows.records.len(), log.line(n).unwrap().seq()));
                }
                rows.records.push((n, l, hit));
                let (prefix, size) = if l == 0 { (70., 12.) } else { (62., 11.) };
                rows.max_width = rows
                    .max_width
                    .max(prefix + size * 0.603 * columns as f32 + 8.);
            }
        }
        if !retry {
            break;
        }
        invalid = true;
        state.through = 0;
        *rows = LogRows::default();
    }
    rows.hits = rows.matches.len();
    rows.invalid = invalid;
    state.through = end;
    state.rows.clone()
}
pub(super) fn goto_match(s: &mut Workspace, previous: bool, tx: &mut rune::Tx) {
    let rows = log_rows(s);
    let positions = &rows.matches;
    let len = positions.len();
    if len == 0 {
        return;
    }
    let current = s.log_options().active_match;
    let next = positions
        .iter()
        .position(|&(_, seq)| Some(seq) == current)
        .map_or(len - 1, |i| {
            if previous {
                (i + len - 1) % len
            } else {
                (i + 1) % len
            }
        });
    let (row, id) = positions[next];
    let opts = s.log_options_mut();
    opts.active_match = Some(id);
    opts.detached = true;
    let key = format!("output-{}", s.log_desk().tail.id);
    tx.scroll_to_y(key, (row as f32 * 20. - 100.).max(0.));
}
pub(super) fn clear_log_search(s: &mut Workspace) {
    s.log_options_mut().active_match = None;
    s.log_mut().tail.query = TextEdit::default();
}
fn stream_tabs(s: &Workspace, p: P, mut strip: El, active_tab: El) -> El {
    let mut current = Some(active_tab);

    for tab in &s.grid.streams {
        let id = tab.id;
        if id == s.grid.logs {
            strip = strip.child(current.take().unwrap());
            continue;
        }
        let title = tab
            .key
            .split_once('/')
            .map_or(tab.key.as_str(), |(_, name)| name);
        strip = strip.child(
            area(format!("stream-{id}"), &tab.key, p)
                .h(24.)
                .w(176.)
                .px(8.)
                .gap(6.)
                .child(pic(&i::LOG, 13., p.sub))
                .child(
                    label(title, 11.5, 500., p.sub)
                        .grow(1.)
                        .help(tab.key.clone()),
                )
                .child(
                    area(format!("close-stream-{id}"), "Close log tab", p)
                        .size(16., 20.)
                        .center()
                        .child(pic(&i::X, 11., p.dim))
                        .on_press(move |s: &mut Workspace| s.close_stream(id)),
                )
                .on_press(move |s: &mut Workspace| s.activate_stream(id))
                .on_middle_press(move |s: &mut Workspace| s.close_stream(id)),
        );
    }
    strip
}
fn grouped(n: usize) -> String {
    let mut digits = n.to_string();
    let mut pos = digits.len();
    while pos > 3 {
        pos -= 3;
        digits.insert(pos, ',')
    }
    digits
}
fn dock(s: &Workspace, item: &Item, p: P, w: f32, h: f32, center: Bounds, centered: bool) -> El {
    let d = s.log_desk();
    let t = &d.tail;
    let compact = w < 632.;
    let title = format!("{} ({})", item.name, item.ns);
    let active_tab = row()
        .key("dock-log-tab")
        .on_mount_any(|tx| tx.scroll_into_view("dock-log-tab"))
        .w(if w < 400. { (w - 130.).max(60.) } else { 244. })
        .clip_rounded(7.)
        .on_secondary_press(|s: &mut Workspace, pos, _| s.menu = Some((Menu::LogTab, pos.x, pos.y)))
        .on_drag(move |s: &mut Workspace, g, _| {
            let target = s.target(center, g.window_point(), None);
            s.drop_target = if g.phase != Phase::Up && !g.cancelled() {
                target
            } else {
                None
            };
            if g.phase != Phase::Up || g.cancelled() {
                return;
            }
            if let Some(to) = target {
                let pane = s.drop_pane(to);
                s.grid.move_logs(Some(pane))
            } else if g.clicks > 1 {
                s.grid.move_logs(Some(s.grid.focus))
            }
        })
        .h(26.)
        .center_y()
        .px(11.)
        .gap(6.)
        .fill(p.card)
        .border(2., p.ctrl)
        .radius(7.)
        .child(pic(&i::LOG, 13., p.blue))
        .child(
            label(title, 11.5, 500., p.fg)
                .grow(1.)
                .min_w(0.)
                .help(item.name.clone()),
        )
        .child(
            area("close-log-tab", "Close log tab", p)
                .size(12., 18.)
                .center()
                .child(pic(&i::X, 11., p.dim))
                .on_press(|s: &mut Workspace| s.close_logs()),
        );
    let tabs = if s.grid.streams.len() == 1 {
        active_tab
    } else {
        let strip = stream_tabs(s, p, row().h(28.).gap(3.).center_y(), active_tab);
        row()
            .w((w - 142.).max(40.))
            .h(30.)
            .center_y()
            .scroll_x()
            .child(strip)
    };
    let head = row()
        .h(35.)
        .w_full()
        .px(10.)
        .center_y()
        .gap(8.)
        .fill(p.win)
        .child(
            mono(&d.current().cluster, 11., 600., p.fg)
                .pl(10.)
                .w(if w < 400. { 69.8 } else { 81.6 }),
        )
        .child(tabs)
        .child(space())
        .child(
            area("close-dock", "Close dock", p)
                .size(20., 24.)
                .center()
                .child(pic(&i::X, 13., p.sub))
                .on_press(|s: &mut Workspace| s.close_dock()),
        );
    let rows = log_rows(s);
    let (counts, hits, invalid) = (rows.counts, rows.hits, rows.invalid);
    let drop = |key: &str, title: &str, width: f32| {
        area(key, title, p)
            .size(width, 24.)
            .px(9.)
            .fill(p.card)
            .border(1., p.line)
            .child(label(title, 11.5, 500., p.fg))
            .child(space())
            .child(pic(&i::DOWN, 12., p.sub))
    };
    let chip = |key: &str, title: &str, on: bool| {
        area(key, title, p)
            .h(22.)
            .px(9.)
            .radius(12.)
            .fill(if on { p.blue } else { p.ctrl })
            .child(label(title, 11., 500., if on { WHITE } else { p.sub }))
    };
    let length = center::limit(d.tail_lines);
    let anchor_y = if centered {
        center.y + 65.
    } else {
        center.y + center.h + 66.
    };
    let anchor_x = if centered {
        s.grid
            .centered
            .and_then(|id| {
                let mut rects = vec![];
                s.grid.root.bounds(center, &mut rects);
                rects.into_iter().find(|(n, _)| *n == id).map(|(_, b)| b.x)
            })
            .unwrap_or(center.x)
    } else {
        center.x
    };
    let container_width = if w > 440. {
        (t.container.chars().count() as f32 * 6.6 + 36.).min(136.)
    } else {
        56.
    };
    let opts = row()
        .gap(4.)
        .center_y()
        .child(
            drop("log-container", &t.container, container_width).on_press(
                move |s: &mut Workspace| s.menu = Some((Menu::Container, anchor_x + 10., anchor_y)),
            ),
        )
        .child(
            drop("log-count", &length, 97.).on_press(move |s: &mut Workspace| {
                s.menu = Some((Menu::Limit, anchor_x + 14. + container_width, anchor_y))
            }),
        )
        .child(
            chip("previous", "Previous", t.previous).on_press(|s: &mut Workspace| {
                s.log_mut().tail.previous = !s.log_desk().tail.previous;
                s.restart_logs()
            }),
        );
    let small = |key: &str, name: &str, glyph: &str, on: bool| {
        area(key, name, p)
            .size(19., 20.)
            .center()
            .fill(if on { p.blue } else { CLEAR })
            .child(label(glyph, 10., 600., if on { WHITE } else { p.sub }))
    };
    let mut find = search(
        field(&t.query, "log-search", "Find in logs…  (⌘F)", p, 24.)
            .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                match s.bindings.resolve("logs.", e) {
                    Some("logs.next") => goto_match(s, false, tx),
                    Some("logs.prev") => goto_match(s, true, tx),
                    _ if e.key == Key::Escape => clear_log_search(s),
                    _ => return false,
                }
                true
            })
            .on_input_change(|s: &mut Workspace, _| s.log_options_mut().active_match = None)
            .on_edit(|s: &mut Workspace| &mut s.log_mut().tail.query),
        p,
        24.,
    )
    .gap(4.)
    .child(
        small("case", "Match case", "Aa", s.log_options().match_case).on_press(
            |s: &mut Workspace| {
                s.log_options_mut().active_match = None;
                s.log_options_mut().match_case = !s.log_options().match_case
            },
        ),
    )
    .child(
        small("regex", "Regular expression", ".*", s.log_options().regex).on_press(
            |s: &mut Workspace| {
                s.log_options_mut().active_match = None;
                s.log_options_mut().regex = !s.log_options().regex
            },
        ),
    )
    .child(
        small("only", "Show matches only", "⊜", s.log_options().log_filter).on_press(
            |s: &mut Workspace| {
                s.log_options_mut().active_match = None;
                s.log_options_mut().log_filter = !s.log_options().log_filter
            },
        ),
    );
    if !t.query.text.is_empty() {
        let active = s
            .log_options()
            .active_match
            .and_then(|seq| rows.matches.binary_search_by_key(&seq, |&(_, n)| n).ok());
        let counter = active.map_or_else(|| grouped(hits), |i| format!("{}/{hits}", i + 1));
        find = find.child(label(counter, 11., 400., p.sub).key("match-position"));
        for (key, name, svg, prev) in [
            ("previous-match", "Previous match (⇧↵)", &i::UP_MATCH, true),
            ("next-match", "Next match (↵)", &i::DOWN_MATCH, false),
        ] {
            find = find.child(
                area(key, name, p)
                    .size(18., 18.)
                    .center()
                    .child(pic(svg, 14., if hits > 0 { p.sub } else { p.dim }))
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| goto_match(s, prev, tx)),
            );
        }
        find = find.child(
            area("clear-log-search", "Clear search", p)
                .size(18., 18.)
                .center()
                .child(pic(&i::X, 13., p.sub))
                .on_press(clear_log_search),
        )
    }
    let mut toolbar = col().w_full().gap(8.).px(10.).clip_rounded(0.).fill(p.win);
    if compact {
        toolbar = toolbar.h(88.).child(opts).child(find.w_full())
    } else {
        toolbar = toolbar.h(56.).child(
            row()
                .center_y()
                .w_full()
                .gap(8.)
                .child(opts)
                .child(find.grow(1.).min_w(0.).shrink().max_w(480.)),
        )
    }
    let mut filters = row().h(24.).gap(4.).center_y();
    for (idx, name) in LEVELS.into_iter().enumerate() {
        let title = if idx < 2 && counts[idx] > 0 {
            format!("{name}  {}", counts[idx])
        } else {
            name.to_string()
        };
        filters = filters.child(
            chip(name, &title, s.log_options().levels.contains(&idx)).on_press(
                move |s: &mut Workspace| {
                    let levels = &mut s.log_options_mut().levels;
                    if !levels.insert(idx) {
                        levels.remove(&idx);
                    }
                },
            ),
        )
    }
    let file_name = log_filename(&item.name, &t.container);
    let btn = |key: &str, name: &str, svg: &'static Icon, on: bool| {
        area(key, name, p)
            .size(24., 24.)
            .center()
            .fill(if on { p.card } else { CLEAR })
            .child(pic(svg, 15., if on { p.blue } else { p.sub }))
    };
    let review_status = s.log_review_status();
    let preparing = review_status == Some("Preparing…");
    let ai = |key: &str, title: &str| {
        let spaces = key == "review-spaces";
        let button = area(key, title, p)
            .h(25.)
            .px(9.)
            .fill(p.card)
            .border(1., p.line)
            .keeps_text_selection()
            .child(label(title, 11.5, 500., p.fg))
            .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                s.start_log_review(spaces, tx.text_selection())
            });
        let button = if spaces {
            button
        } else {
            button.help("Select up to 50 lines to redact locally and review before sending")
        };
        if preparing {
            button.disabled(true).opacity(0.5)
        } else {
            button
        }
    };
    filters = filters
        .child(el().w(1.))
        .child(vert(p, 17.))
        .child(
            btn("timestamps", "Timestamps", &i::CLOCK, s.timestamps)
                .on_press(|s: &mut Workspace| s.timestamps = !s.timestamps),
        )
        .child(
            btn("wrap", "Wrap lines", &i::WRAP, s.wrap)
                .on_press(|s: &mut Workspace| s.wrap = !s.wrap),
        )
        .child(
            btn(
                "pause",
                if t.paused {
                    "Resume"
                } else {
                    "Pause (keeps buffering)"
                },
                &i::PAUSE,
                t.paused,
            )
            .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                s.log_mut().tail.pause();
                s.log_options_mut().detached = s.log_desk().tail.paused;
                if !s.log_desk().tail.paused {
                    tx.scroll_to_bottom(format!("output-{}", s.log_desk().tail.id));
                }
            }),
        )
        .child(ai("review", "Review selection with AI"))
        .child(ai("review-spaces", "Review in Spaces"))
        .child(
            btn("copy", "Copy visible logs", &i::COPY, false)
                .on_press(|s: &mut Workspace, tx: &mut rune::Tx| tx.copy(log_text(s))),
        )
        .child(btn("save", "Download logs", &i::SAVE, false).on_press(
            move |s: &mut Workspace, tx: &mut rune::Tx| {
                let text = log_text(s);
                tx.save_file(
                    rune::FileDialogOptions {
                        title: "Save logs".into(),
                        file_name: Some(file_name.clone()),
                        ..Default::default()
                    },
                    move |s: &mut Workspace, result, _| match result {
                        Ok(Some(file)) => {
                            if let Err(err) = std::fs::write(file, text) {
                                s.notice = Some(err.to_string())
                            }
                        }
                        Err(err) => s.notice = Some(format!("{err:?}")),
                        _ => {}
                    },
                )
            },
        ))
        .child(
            btn("follow", "Follow logs", &i::FOLLOW, false)
                .fill(p.card)
                .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                    if s.log_desk().tail.paused {
                        s.log_mut().tail.pause()
                    }
                    s.log_options_mut().detached = false;
                    tx.scroll_to_bottom(format!("output-{}", s.log_desk().tail.id))
                }),
        );
    toolbar = toolbar.child(row().h(25.).w_full().scroll_x().child(filters));
    let show_time = s.timestamps;
    let source_width = if d.current().kind != POD {
        (w * 0.24).clamp(72., 140.)
    } else {
        0.
    };
    let count = rows.records.len();
    let content_width = if s.wrap {
        w
    } else {
        w.max(rows.max_width + source_width + if show_time { 94. } else { 0. })
    };
    // Unwrapped rows are already indexed. Only wrapping needs a mapping from a
    // visual row back to a byte range in the original UTF-8 message.
    let mut visual = Vec::new();
    if s.wrap {
        for (pos, &(n, l, _)) in rows.records.iter().enumerate() {
            let (_, msg) = parts(t.feed.log.line(n).unwrap().text());
            let columns = log_columns((w - source_width).max(0.), l, show_time);
            visual.extend(segments(msg, columns).map(|range| (pos, range)));
        }
    }
    let matcher = if t.query.text.is_empty() || invalid {
        None
    } else if s.log_options().regex {
        pattern(&t.query.text, s.log_options().match_case)
    } else {
        pattern(&regex::escape(&t.query.text), s.log_options().match_case)
    };
    let mut output = col()
        .key(format!("output-{}", t.id))
        .scroll(ScrollSpec {
            stick_bottom: !s.log_options().detached,
        })
        .w(content_width);
    if count > 0 {
        let wrapped = s.wrap;
        let length = if wrapped { visual.len() } else { count };
        let ids = Rc::new(visual);
        let a = ids.clone();
        let keys = rows.clone();
        output = output.child(
            col()
                .w_full()
                .growth(rune::GrowthSpec::default())
                .selection_group(true)
                .virtual_rows(
                    length,
                    20.,
                    move |_: &Workspace, n| {
                        let (pos, start) = if wrapped {
                            (a[n].0, a[n].1.start)
                        } else {
                            (n, 0)
                        };
                        format!("log-{}-{}", keys.records[pos].0, start).into()
                    },
                    move |s: &Workspace, n| {
                        let pos = if wrapped { ids[n].0 } else { n };
                        let (idx, l, hit) = rows.records[pos];
                        let Some(line) = s.log_desk().tail.feed.log.line(idx) else {
                            return el();
                        };
                        let (stamp, msg) = parts(line.text());
                        let range = if wrapped {
                            ids[n].1.clone()
                        } else {
                            0..msg.len()
                        };
                        if msg.get(range.clone()).is_none() {
                            return el();
                        }
                        let continued = range.start != 0;
                        let tint = [p.red, p.orange, p.blue, p.dim, p.dim][l];
                        let active = hit
                            && s.log_options().active_match
                                == Some(s.log_desk().tail.feed.log.line(idx).unwrap().seq());
                        let mut r = row().w_full().h(20.).pl(12.).center_y().fill(if l == 0 {
                            rgb(if p.dark { 0x2b2021 } else { 0xfff3f3 })
                        } else {
                            CLEAR
                        });
                        if active {
                            r = r.border(1.5, p.blue).radius(3.);
                        }
                        let mut spans = Vec::new();
                        if hit && let Some(re) = &matcher {
                            for found in re.find_iter(msg).take(1000) {
                                let Ok(m) = found else { break };
                                let start = m.start().max(range.start);
                                let end = m.end().min(range.end);
                                if start < end {
                                    spans.push(
                                        rune::Span::new(start - range.start, end - range.start)
                                            .bg(
                                                if active { p.blue } else { p.blue.alpha(0.30) },
                                                0.,
                                            )
                                            .color(if active { WHITE } else { p.fg }),
                                    );
                                }
                            }
                        }
                        if show_time {
                            r = r.child(
                                mono(if continued { "" } else { stamp }, 11., 400., p.dim).w(94.),
                            )
                        }
                        if source_width > 0. {
                            let source = line.text().splitn(3, "  ").nth(1).unwrap_or_default();
                            let pod = source.split('/').next().unwrap_or_default();
                            let short = pod
                                .rmatch_indices('-')
                                .nth(1)
                                .map_or(pod, |(pos, _)| &pod[pos + 1..]);
                            r = r.child(
                                mono(if continued { "" } else { short }, 11., 400., p.blue)
                                    .w(source_width)
                                    .help(source.to_owned()),
                            );
                        }
                        r.child(
                            mono(
                                if continued {
                                    String::new()
                                } else {
                                    LEVELS.get(l).unwrap_or(&"").to_lowercase()
                                },
                                if l == 0 { 12. } else { 11. },
                                700.,
                                tint,
                            )
                            .w(if l == 0 { 58. } else { 50. }),
                        )
                        .child(
                            mono(
                                &msg[range.clone()],
                                if l == 0 { 12. } else { 11. },
                                400.,
                                p.fg,
                            )
                            .key(format!(
                                "log-text-{}-{}-{}-{}-{}",
                                s.grid.logs,
                                s.log_desk().tail.id,
                                s.log_desk().tail.revision,
                                line.seq(),
                                range.start,
                            ))
                            .spans(spans)
                            .selectable(true)
                            .help(msg.to_string()),
                        )
                    },
                ),
        )
    }
    if count == 0 {
        output = output.child(
            label(
                if counts.iter().sum::<usize>() == 0 {
                    "No logs available"
                } else {
                    "No lines match the current filters"
                },
                12.,
                400.,
                p.sub,
            )
            .px(12.)
            .pt(12.),
        );
    }
    let status = if t.status == "Following" {
        "Live".to_string()
    } else {
        t.status.clone()
    };
    let output = row()
        .key("log-x")
        .grow(1.)
        .shrink()
        .min_h(0.)
        .w_full()
        .scroll_x()
        .child(output.h_full())
        .scroll_bar_styled(
            ScrollBarStyle::neutral(p.dark)
                .horizontal()
                .inside()
                .webkit_parts(8., 2., 0.)
                .always_visible()
                .track(p.bg)
                .thumb(if p.dark { rgb(0x3e3e42) } else { rgb(0xe4e4e6) }),
        );
    let mut footer = row()
        .w_full()
        .h(23.)
        .px(10.)
        .center_y()
        .gap(10.)
        .fill(p.win)
        .child(dot(7., if status == "Live" { p.green } else { p.orange }))
        .child(label(&status, 11., 400., p.sub).help(status.clone()))
        .child(
            label(
                if !s.log_options().levels.is_empty()
                    || (s.log_options().log_filter && !invalid && !t.query.text.is_empty())
                {
                    format!(
                        "{} of {} lines",
                        grouped(count),
                        grouped(counts.iter().sum::<usize>())
                    )
                } else {
                    format!("{} lines", grouped(count))
                },
                11.,
                400.,
                p.sub,
            )
            .key("log-row-count"),
        );
    if t.paused {
        let text = if t.buffered() > 0 {
            format!("Paused · {} new", grouped(t.buffered()))
        } else {
            "Paused".into()
        };
        footer = footer.child(label(text, 11., 400., p.orange).key("log-paused"));
    }
    if !t.query.text.is_empty() {
        footer = footer.child(
            label(
                if invalid {
                    "Invalid regex".to_string()
                } else {
                    format!("{} matches", grouped(hits))
                },
                11.,
                400.,
                if invalid { p.red } else { p.sub },
            )
            .key("log-hit-count"),
        );
    }
    let base = col()
        .key("dock")
        .size(w, h)
        .clip_rounded(0.)
        .child(thin_line(rgb(if p.dark { 0x3e3e40 } else { 0xdedede })));
    let base = if centered {
        base
    } else {
        base.child(head).child(hline(p))
    };
    let base = if let Some(message) = review_status.filter(|_| !preparing) {
        base.child(
            row()
                .key("log-review-alert")
                .role("alert")
                .w_full()
                .center_y()
                .px(10.)
                .py(4.)
                .gap(8.)
                .child(
                    text(message)
                        .key("log-review-status")
                        .font(TextStyle::new(12., 400.))
                        .color(p.fg)
                        .min_w(0.)
                        .shrink()
                        .wrap(),
                )
                .child(
                    area("dismiss-log-review", "Dismiss", p)
                        .px(6.)
                        .h(22.)
                        .child(label("Dismiss", 12., 400., p.fg))
                        .on_press(Workspace::dismiss_log_review),
                ),
        )
    } else {
        base
    };
    base.child(toolbar)
        .child(hline(p))
        .child(output)
        .child(hline(p))
        .child(footer)
}
#[path = "feature_tour_view.rs"]
mod feature_tour_view;
// Electron mixes the opaque tile tint with white in encoded sRGB. Rune
// interpolates in linear light, so sample the ramp at quarter intervals.
fn tile_stops(tint: Color, white: f32) -> [(f32, Color); 5] {
    let [r, g, b, _] = tint.premul_srgb(1.);
    [0., 0.25, 0.5, 0.75, 1.].map(|t| {
        let channel = |x: f32| ((x + (1. - x) * white * (1. - t)) * 255.).round() as u8;
        (t, Color::srgb_u8(channel(r), channel(g), channel(b)))
    })
}
fn empty_cluster(s: &Workspace, p: P, width: f32) -> El {
    let chord = bindings::ALL
        .iter()
        .find(|b| b.id == "app.new")
        .map(|b| s.bindings.keys(b))
        .unwrap_or("meta+t");
    let keys = chord
        .split('+')
        .map(bindings::keycap)
        .collect::<Vec<_>>()
        .join(if cfg!(target_os = "macos") { "" } else { "+" });
    let prefix = "Choose a cluster to browse its resources, or press ";
    let hint = format!("{prefix}{keys} to open the cluster picker.");
    col()
        .w(width)
        .h_full()
        .center()
        .gap(8.)
        .child(
            el().key("no-cluster-tile")
                .size(56., 56.)
                .radius(14.)
                .linear_gradient(160_f32.to_radians(), tile_stops(p.blue, 0.35))
                .shadow(1., 2., Color::BLACK.alpha(0.20))
                .border(0.5, WHITE.alpha(0.40))
                .center()
                .child(pic(&i::POD, 28., WHITE)),
        )
        .child(el().h(0.))
        .child(
            label("No cluster selected", 17., 600., p.fg)
                .font(TextStyle::new(17., 600.).tracking(-0.3).lh(25.5)),
        )
        .child(
            text(hint)
                .key("no-cluster-hint")
                .color(p.sub)
                .w((width - 80.).clamp(100., 360.))
                .wrap()
                .align(rune::Align::Center)
                .font(TextStyle::new(13., 400.).lh(18.85))
                .spans(vec![
                    rune::Span::new(prefix.len(), prefix.len() + keys.len()).color(p.fg),
                ]),
        )
        .child(el().h(4.))
        .child(
            area("open-cluster", "Open Cluster Selector", p)
                .px(12.)
                .h(28.)
                .radius(7.)
                .fill(p.blue)
                .hover(p.blue.mix(WHITE, 0.1))
                .child(label("Open Cluster Selector", 12.5, 500., WHITE))
                .on_press(|s: &mut Workspace| s.pick(Picker::Cluster)),
        )
}
pub fn render(s: &Workspace, cx: &mut Cx<Workspace>) -> El {
    let (w, h) = cx.window_size();
    let p = colors(s.dark.unwrap_or(cx.system_dark()));
    let h0 = h - 44.;
    let left = s.sidebar.unwrap_or((w * 0.2).floor()).clamp(160., w * 0.38);
    let d = &s.desk;
    let item = s.inspected().item();
    let max_right = (w - left - 230.).max(280.);
    let banner = chrome::login_banner(s, p, w - left);
    let right = if banner.is_none()
        && !s.selected_in_center()
        && !s.collapsed
        && (item.is_some() || s.grid.inspection.active.is_some())
    {
        s.inspector.unwrap_or(394.).clamp(280., max_right)
    } else {
        0.
    };
    s.failures.retain_mounted(s, right > 0.);
    let cw = w - left - right;
    let editor_dock = s.panel.confirm.is_none()
        && matches!(
            s.panel.page,
            Page::Edit | Page::Create | Page::Shell | Page::Terminal
        )
        && cw >= 485.
        && !d.current().cluster.is_empty();
    let dh = if editor_dock {
        s.dock.unwrap_or(400.).clamp(240., (h0 - 100.).max(240.))
    } else if s.logging() && s.grid.centered.is_none() {
        s.dock.unwrap_or(400.).clamp(155., (h0 - 100.).max(155.))
    } else {
        0.
    };
    let bounds = Bounds {
        x: left,
        y: 44.,
        w: cw,
        h: h0 - dh,
    };
    let mut body = row().w_full().h(h0).child(sidebar(s, p, left, bounds));
    if d.current().cluster.is_empty() {
        body = body.child(empty_cluster(s, p, cw));
    } else if let Some(banner) = banner {
        body = body.child(banner);
    } else {
        let mut center =
            col()
                .w(cw)
                .h_full()
                .child(center::group(s, p, &s.grid.root, bounds, bounds));
        if let Some(item) = s.log_desk().item()
            && dh > 0.
            && !editor_dock
        {
            center = center.child(dock(s, item, p, cw, dh, bounds, false))
        }
        body = body.child(center);
        if right > 0. {
            let inspector =
                application::guard(s, application::Slot::Inspector, p, right - 1., h0, || {
                    if let Some(link) = &s.grid.inspection.active {
                        inspector_view::linked(s, link, p, right - 1.)
                    } else if let Some(item) = item {
                        detail(s, item, p, right - 1.)
                    } else {
                        el()
                    }
                });
            body = body.child(
                row()
                    .key("inspector")
                    .size(right, h0)
                    .child(vert(p, h0))
                    .child(inspector),
            )
        }
    }
    let mut root = col()
        .size(w, h)
        .fill(p.bg)
        .child(
            col()
                .key("titlebar")
                .w_full()
                .h(44.)
                .child(titlebar(s, p, w))
                .child(thin_line(rgb(if p.dark { 0x404042 } else { 0xe4e4e5 }))),
        )
        .child(body)
        .child(
            el().w(1.)
                .h(h0)
                .fill(rgb(if p.dark { 0x39393c } else { 0xdcdcde }))
                .absolute(left - 1., 44.),
        )
        .child(
            grip("sidebar-grip", 5., h0, p)
                .absolute(left - 3., 44.)
                .on_drag(move |s: &mut Workspace, g, tx| {
                    tx.instant();
                    if g.phase == Phase::Down {
                        g.data = left
                    }
                    s.sidebar = Some((g.data + g.dx).clamp(160., w * 0.38))
                }),
        );
    if right > 0. {
        root = root.child(
            grip("inspector-grip", 5., h0, p)
                .absolute(w - right - 2., 44.)
                .on_drag(move |s: &mut Workspace, g, tx| {
                    tx.instant();
                    if g.phase == Phase::Down {
                        g.data = right
                    }
                    s.inspector = Some((g.data - g.dx).clamp(280., max_right))
                }),
        )
    }
    if dh > 0. {
        root = root.child(
            grip("dock-grip", cw, 5., p)
                .absolute(left, h - dh - 2.)
                .on_drag(move |s: &mut Workspace, g, tx| {
                    tx.instant();
                    if g.phase == Phase::Down {
                        g.data = dh
                    }
                    s.dock = Some((g.data - g.dy).clamp(155., (h0 - 100.).max(155.)))
                }),
        )
    }
    if s.grid.logs != 0 && !s.logging() {
        let d = s.log_desk();
        let status = if d.inventory.note.is_empty() {
            "Connecting to pod logs…"
        } else {
            &d.inventory.note
        };
        root = root.child(
            row()
                .absolute(left + 8., h - 40.)
                .size((cw - 16.).max(80.), 32.)
                .px(8.)
                .center_y()
                .radius(7.)
                .fill(p.card)
                .child(label(status, 12., 400., p.fg).grow(1.))
                .child(
                    tool("cancel-log", "Cancel logs", &i::X, p)
                        .on_press(|s: &mut Workspace| s.close_logs()),
                ),
        );
    }
    if let Some(to) = s.drop_target {
        root = root.child(center::drop_overlay(to, p))
    }
    if let Some((kind, x, y)) = s.menu {
        root = root.child(center::menu(s, p, kind, x, y, w, h))
    }
    if let Some(which) = d.picker {
        root = root.child(if which == Picker::Namespace {
            {
                let mut rects = vec![];
                s.grid.root.bounds(bounds, &mut rects);
                let b = rects
                    .into_iter()
                    .find(|(id, _)| *id == s.grid.focus)
                    .unwrap()
                    .1;
                ns_menu(s, p, w, h, b.x + 94., b.w, b.y + 42.)
            }
        } else {
            modal(s, p, w, h)
        })
    }
    if s.commands.is_some() || s.shortcuts_open {
        root = root.child(palette::modal(s, p, w, h))
    }
    if !matches!(s.panel.page, Page::Closed | Page::Topology | Page::Compare) {
        root = root.child(panels::render(s, p, w, h, bounds, editor_dock))
    }
    if let Some(back) = panels::diagnosis_return(s, p, w, h) {
        root = root.child(back)
    }
    if let Some(msg) = &s.notice {
        root = root.child(
            area("dismiss", "Dismiss", p)
                .absolute((w - 480.) / 2., h - 62.)
                .size(480., 40.)
                .px(12.)
                .center_y()
                .fill(p.card)
                .border(1., p.line)
                .child(label(msg, 13., 500., p.fg))
                .child(space())
                .child(pic(&i::X, 14., p.sub))
                .on_press(|s: &mut Workspace| s.notice = None),
        )
    }
    if s.mcp.open {
        root = root.child(external_mcp::settings(s, p, w, h));
    }
    if s.star.open {
        root = root.child(application::dialog(s, p, w, h));
    } else if let Some(tour) = feature_tour_view::overlay(s, cx, p) {
        root = root.child(tour);
    }
    root
}
