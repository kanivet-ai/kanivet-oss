//! Native resource editor, shared between the dock and smaller modal layout.
use super::*;
use rune_kit::{
    FoldRange,
    diff::DiffView,
    syntax::{Syntax, SyntaxTheme},
};

pub(super) fn title(f: &Panel, p: P) -> El {
    bar()
        .pt(1.)
        .child(thin_line(if p.dark { rgb(0x3e3e40) } else { p.line }).absolute(0., 0.))
        .pl(20.)
        .pr(8.)
        .gap(15.)
        .fill(p.win)
        .child(label(&f.cluster, 11.5, 600., p.fg))
        .child(
            row()
                .w(244.)
                .h(26.)
                .padding(2.)
                .radius(7.)
                .fill(p.ctrl)
                .child(
                    row()
                        .w_full()
                        .h(22.)
                        .center_y()
                        .pl(9.)
                        .pr(3.)
                        .gap(7.)
                        .radius(5.)
                        .fill(p.card)
                        .child(pic(&i::EDIT, 13., p.blue))
                        .child(
                            label(
                                if f.page == Edit {
                                    f.name()
                                } else {
                                    "New Resource"
                                },
                                12.,
                                500.,
                                p.fg,
                            )
                            .grow(1.),
                        )
                        .child(
                            area("yaml-tab-close", "Close editor", p)
                                .size(18., 18.)
                                .center()
                                .child(pic(&i::X, 11., p.dim))
                                .on_press(|s: &mut Workspace| s.panel_close()),
                        ),
                ),
        )
        .child(space())
}

fn toolbar(f: &Panel, p: P, width: f32) -> El {
    let save = if f.page == Edit { "Apply" } else { "Create" };
    let active = (f.dirty() || f.page == Create) && f.yaml.diagnostic.is_none();
    let mut top = bar().fill(p.win).px(10.).gap(8.);
    if f.page == Create {
        let title = if f.yaml.selected.is_empty() {
            "Select resource type"
        } else {
            f.yaml.selected.as_str()
        };
        top = top.child(
            area("yaml-resources", "Select resource type", p)
                .h(26.)
                .px(10.)
                .gap(8.)
                .min_w(0.)
                .shrink()
                .fill(p.card)
                .border(1., p.line)
                .child(label(title, 12., 500., p.fg))
                .child(pic(&i::DOWN_MATCH, 13., p.sub))
                .on_press(|s: &mut Workspace| s.yaml_resources()),
        )
    } else if width > 400. {
        top = top.child(
            row()
                .h(18.)
                .center_y()
                .px(7.)
                .radius(4.)
                .fill(p.blue.alpha(0.18))
                .child(mono(f.kind(), 11., 600., p.blue)),
        );
    }
    if f.page == Edit {
        top = top.child(mono(f.name(), 12., 500., p.fg).help(f.name().to_owned()));
    }
    if !f.ns().is_empty() && width > 610. {
        top = top.child(label(format!("in {}", f.ns()), 11.5, 400., p.sub))
    }
    top = top.child(space());
    if f.dirty() {
        top = top.child(
            area("yaml-diff", "Review changes", p)
                .h(26.)
                .px(6.)
                .child(label(
                    if f.yaml.preview {
                        "Edit YAML"
                    } else if width > 700. {
                        "Unsaved changes · Diff"
                    } else {
                        "Diff"
                    },
                    11.5,
                    500.,
                    p.orange,
                ))
                .on_press(|s: &mut Workspace| s.toggle_yaml_diff()),
        )
    }
    if f.page == Edit {
        let mut refresh = area("panel-refresh", "Refresh", p)
            .px(9.)
            .gap(6.)
            .h(26.)
            .fill(p.card)
            .border(1., p.line)
            .child(pic(&i::RELOAD, 13., p.fg));
        if width > 480. {
            refresh = refresh.child(label("Refresh", 12., 500., p.fg)).child(
                row()
                    .h(16.)
                    .px(4.)
                    .center_y()
                    .radius(4.)
                    .fill(p.ctrl)
                    .child(label("⌘R", 10., 500., p.sub)),
            );
        }
        top = top.child(refresh.on_press(|s: &mut Workspace| s.panel_refresh()))
    }
    let mut apply = area("yaml-save", save, p)
        .h(26.)
        .px(10.)
        .gap(6.)
        .fill(if active { p.blue } else { p.blue.alpha(0.45) })
        .child(label(
            format!("✓  {save}"),
            12.,
            600.,
            if active { WHITE } else { p.sub },
        ));
    if width > 480. {
        apply = apply.child(
            row()
                .h(16.)
                .px(4.)
                .center_y()
                .radius(4.)
                .fill(WHITE.alpha(0.12))
                .child(label("⌘S", 10., 500., if active { WHITE } else { p.sub })),
        );
    }
    top.child(apply.on_press(|s: &mut Workspace| s.validate_action()))
}

fn find(f: &Panel, p: P, width: f32, count: usize) -> El {
    let mut b = bar()
        .px(8.)
        .fill(p.win)
        .gap(4.)
        .child(
            search(
                field(&f.yaml.query, "yaml-find", "Find", p, 25.)
                    .on_edit(|s: &mut Workspace| &mut s.panel.yaml.query)
                    .on_mount_any(|tx| tx.focus("yaml-find", false))
                    .on_submit(|s: &mut Workspace, _| s.yaml_find(false)),
                p,
                25.,
            )
            .grow(1.)
            .min_w(0.),
        )
        .child(label(
            if count == 512 {
                "512+".to_owned()
            } else {
                count.to_string()
            },
            11.,
            500.,
            p.sub,
        ))
        .child(
            tool("yaml-prev", "Previous match", &i::UP_MATCH, p)
                .on_press(|s: &mut Workspace| s.yaml_find(true)),
        )
        .child(
            tool("yaml-next", "Next match", &i::DOWN_MATCH, p)
                .on_press(|s: &mut Workspace| s.yaml_find(false)),
        );
    if width > 480. {
        b = b
            .child(
                row()
                    .grow(1.)
                    .min_w(0.)
                    .radius(6.)
                    .fill(p.ctrl)
                    .px(8.)
                    .child(
                        field(&f.yaml.replacement, "yaml-replacement", "Replace", p, 25.)
                            .on_edit(|s: &mut Workspace| &mut s.panel.yaml.replacement)
                            .on_submit(|s: &mut Workspace, _| s.yaml_replace(false)),
                    ),
            )
            .child(
                button("yaml-replace", "Replace", p)
                    .h(25.)
                    .on_press(|s: &mut Workspace| s.yaml_replace(false)),
            )
            .child(
                button("yaml-replace-all", "All", p)
                    .h(25.)
                    .on_press(|s: &mut Workspace| s.yaml_replace(true)),
            )
    }
    b.child(
        tool("yaml-find-close", "Close find", &i::X, p)
            .on_press(|s: &mut Workspace| s.panel.yaml.find = false),
    )
}

fn status(f: &Panel, p: P, width: f32) -> El {
    let doc = &f.doc;
    let line = doc.line_of_byte(doc.focus);
    let col = doc.text[doc.line_range(line).start..doc.focus]
        .encode_utf16()
        .count()
        + 1;
    let mut b = bar()
        .h(23.)
        .px(12.)
        .gap(14.)
        .fill(p.win)
        .child(label("YAML", 11., 500., p.sub))
        .child(label(
            format!("Ln {}, Col {col}", line + 1),
            11.,
            400.,
            p.sub,
        ));
    if width > 470. {
        b = b.child(label(
            format!("{} lines", doc.text.split('\n').count()),
            11.,
            400.,
            p.sub,
        ))
    }
    let invalid = f.yaml.diagnostic.is_some();
    b = b.child(space()).child(
        tool("yaml-open-find", "Find (⌘F)", &i::SEARCH, p)
            .size(20., 20.)
            .on_press(|s: &mut Workspace| s.open_yaml_find()),
    );
    if invalid {
        b.child(
            area("yaml-jump-error", "Go to YAML error", p)
                .min_w(0.)
                .shrink()
                .h(20.)
                .child(label(f.yaml_status(), 11., 500., p.red))
                .help(f.yaml_status())
                .on_press(|s: &mut Workspace| s.yaml_jump_error()),
        )
    } else {
        b.child(label(f.yaml_status(), 11., 500., p.green))
    }
}

// One pass over indentation. Blank lines don't open or close blocks.
fn folds(f: &Panel) -> Vec<FoldRange> {
    let mut ranges = Vec::new();
    let mut stack = Vec::new();
    let mut prev = None;
    let mut end = 0;
    for (line, text) in f.doc.text.lines().enumerate() {
        let stripped = text.trim_start();
        if stripped.is_empty() {
            continue;
        }
        let indent = text.len() - stripped.len();
        while let Some(&(start, base)) = stack.last() {
            if indent > base {
                break;
            }
            stack.pop();
            ranges.push(FoldRange::new(
                start,
                end,
                f.yaml.collapsed.contains(&start),
            ));
        }
        if let Some((start, base)) = prev
            && indent > base
        {
            stack.push((start, base));
        }
        prev = Some((line, indent));
        end = line;
    }
    for (start, _) in stack {
        ranges.push(FoldRange::new(
            start,
            end,
            f.yaml.collapsed.contains(&start),
        ));
    }
    ranges
}

pub(super) fn render(s: &Workspace, p: P, width: f32, height: f32, docked: bool) -> El {
    let f = &s.panel;
    if !f.loaded {
        return fill()
            .center()
            .child(label("Resource manifest unavailable", 13., 400., p.sub));
    }
    let mut body = fill().child(toolbar(f, p, width).h(35.)).child(hline(p));
    let mut available = height - if docked { 37. } else { 81. } - 36. - 24.;
    let show_demo = s.demo && !f.yaml.dismissed;
    if show_demo || !f.error.is_empty() {
        let (msg, color) = if f.error.is_empty() {
            (
                "Showing an offline copy. Changes stay in this editor.",
                p.orange,
            )
        } else {
            (f.error.as_str(), p.red)
        };
        body = body.child(
            bar()
                .h(33.)
                .px(12.)
                .gap(10.)
                .fill(if p.dark && f.error.is_empty() {
                    rgb(0x42331c)
                } else {
                    color.alpha(0.16)
                })
                .child(label("⚠", 14., 500., color))
                .child(label(msg, 12.5, 400., color).grow(1.).help(msg.to_owned()))
                .child(
                    area("yaml-dismiss", "Dismiss", p)
                        .size(20., 20.)
                        .center()
                        .child(pic(&i::X, 13., color))
                        .on_press(|s: &mut Workspace| {
                            s.panel.error.clear();
                            s.panel.yaml.dismissed = true;
                        }),
                ),
        );
        body = body.child(thin_line(if p.dark && f.error.is_empty() {
            rgb(0x50422d)
        } else {
            p.line
        }));
        available -= 34.;
    }
    if f.yaml.choosing {
        return body.child(resource_list(f, p));
    }
    let matches = f.yaml_matches();
    if f.yaml.find {
        body = body.child(find(f, p, width, matches.len()));
        available -= 36.;
    }
    let mut kit = Kit::neutral(p.dark);
    kit.c.text_faint = if p.dark { rgb(0x646468) } else { p.dim };
    kit.c.layer_01 = p.bg;
    kit.c.text_base = p.fg;
    kit.c.border_muted = p.bg;
    let pane = if f.yaml.preview {
        DiffView::new(
            |s: &Workspace| &s.panel.yaml.diff,
            |s: &mut Workspace| &mut s.panel.yaml.diff,
        )
        .key("yaml-diff-view")
        .build(s, &kit)
    } else {
        let syntax = SyntaxTheme::neutral(p.dark)
            .with(
                Syntax::Property,
                if p.dark { rgb(0xd9c97c) } else { rgb(0x795e26) },
            )
            .with(
                Syntax::String,
                if p.dark { rgb(0xfc6a5d) } else { rgb(0xa31515) },
            );
        let mut editor = CodeEditor::new(&f.doc)
            .language("yaml")
            .syntax_theme(syntax)
            .style(TextStyle::new(12., 400.).mono().lh(20.))
            .line_numbers(true)
            .gutter_width(56.)
            .padding(1., 12.)
            .tab_width(2)
            .wrap(true)
            .plain()
            .auto_close_pairs(true)
            .highlight_active_line(f.doc.focused)
            .height(available.max(30.))
            .on_edit(|s: &mut Workspace| &mut s.panel.doc)
            .on_change(|s: &mut Workspace, _| s.yaml_changed())
            .reveal_caret_on_focus(true)
            .folds(&folds(f))
            .on_fold_toggle(|s: &mut Workspace, line, _| {
                let set = &mut s.panel.yaml.collapsed;
                if !set.remove(&line) {
                    set.insert(line);
                }
            });
        if let Some((line, _)) = &f.yaml.diagnostic {
            let range = f.doc.line_range(line.saturating_sub(1));
            if !range.is_empty() {
                editor = editor
                    .text_decoration(rune::TextDecoration::underline(range).wavy().color(p.red));
            }
        }
        for r in matches {
            editor = editor.text_highlight(rune::TextHighlight::new(r, p.orange.alpha(0.35)));
        }
        editor.build(&kit).key("yaml-editor")
    };
    body.child(fill().clip_rounded(0.).child(pane))
        .child(hline(p))
        .child(status(f, p, width))
}

fn resource_list(f: &Panel, p: P) -> El {
    let q = f.filter.text.to_lowercase();
    let mut list = fill().key("yaml-kinds");
    let mut found = false;
    for (i, t) in f.yaml.catalog.iter().enumerate() {
        if !q.is_empty()
            && !t.kind.to_lowercase().contains(&q)
            && !t.api.to_lowercase().contains(&q)
        {
            continue;
        }
        found = true;
        list = list.child(
            area(format!("yaml-template-{}", i), &t.kind, p)
                .w_full()
                .h(28.)
                .gap(8.)
                .px(12.)
                .child(label(&t.kind, 12.5, 500., p.fg))
                .child(space())
                .child(mono(&t.api, 11., 400., p.sub))
                .on_press(move |s: &mut Workspace| s.yaml_template(i)),
        );
    }
    if !found {
        list = list.child(label("No matching resources", 12.5, 400., p.sub).h(32.));
    }
    fill()
        .padding(8.)
        .gap(6.)
        .child(search(
            field(&f.filter, "yaml-kind-filter", "Search resources…", p, 28.)
                .on_edit(|s: &mut Workspace| &mut s.panel.filter)
                .on_mount_any(|tx| tx.focus("yaml-kind-filter", false)),
            p,
            28.,
        ))
        .child(list.scroll(ScrollSpec {
            stick_bottom: false,
        }))
}
