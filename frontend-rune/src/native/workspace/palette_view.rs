use super::*;

pub(super) fn shadow(p: P) -> rune::Shadow {
    rune::Shadow {
        y: 24.,
        blur: 60.,
        spread: -10.,
        color: Color::BLACK.alpha(if p.dark { 0.7 } else { 0.35 }),
        ..Default::default()
    }
}
fn divider(p: P) -> Color {
    if p.dark { rgb(0x404043) } else { p.line }
}
fn toolbar(p: P) -> Color {
    if p.dark { rgb(0x303338) } else { rgb(0xf6f6f7) }
}
fn chip(category: &'static str, count: usize, active: bool, p: P) -> El {
    let ink = if active {
        WHITE
    } else if p.dark {
        rgb(0xaaaab1)
    } else {
        p.sub
    };
    area(format!("command-filter-{category}"), category, p)
        .role("tab")
        .h(22.)
        .center_y()
        .gap(6.)
        .px(9.)
        .radius(11.)
        .fill(if active { p.blue } else { p.ctrl })
        .hover(if active { p.blue } else { p.hover })
        .child(label(category, 11.75, 500., ink))
        .child(
            label(count.to_string(), 10.5, 500., ink.alpha(0.85))
                .px(5.)
                .radius(8.)
                .fill(WHITE.alpha(0.2)),
        )
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            s.palette.category = category;
            s.palette.actions = None;
            s.command_index = 0;
            tx.focus("command-input", false);
            tx.scroll_into_view("command-0");
        })
}

fn filters(s: &Workspace, model: &Results, p: P) -> El {
    let mut group = row().gap(4.).flex_wrap().grow(1.).min_w(0.).child(chip(
        "All",
        model.count,
        !model.groups.iter().any(|(n, _)| *n == s.palette.category),
        p,
    ));
    for &(name, count) in &model.groups {
        group = group.child(chip(name, count, s.palette.category == name, p))
    }
    let text = match s.palette.clusters.as_slice() {
        [] => "All clusters".to_owned(),
        [one] => s.manager.caption(one).to_owned(),
        names => format!("{} clusters", names.len()),
    };
    let open = s.palette.context_open;
    let context = area("command-context", &text, p)
        .min_w(140.)
        .max_w(490.)
        .h(25.)
        .gap(8.)
        .px(9.)
        .radius(6.)
        .fill(if open { p.line } else { p.card })
        .hover(if open { p.line } else { p.card })
        .border(0.5, if p.dark { rgb(0x4c4c4f) } else { p.line })
        .box_shadow(rune::Shadow {
            spread: if open { 3. } else { 0.5 },
            color: if open { p.blue.alpha(0.35) } else { hair(p) },
            ..Default::default()
        })
        .child(label(text, 11.5, 500., p.fg))
        .child(space())
        .child(label(if open { "▲" } else { "▼" }, 11.5, 500., p.fg))
        .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
            s.palette.context_open = !s.palette.context_open;
            s.palette.actions = None;
            tx.focus("command-input", false);
        });
    col()
        .w_full()
        .py(10.)
        .px(18.)
        .gap(9.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.)
                .child(label("Type", 11., 600., p.dim).w(52.))
                .child(group),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.)
                .child(label("Context", 11., 600., p.dim).w(52.))
                .child(context),
        )
}
fn context_menu(s: &Workspace, p: P) -> El {
    let mut rows = col().w_full().padding(5.);
    let mut contexts: Vec<_> = s.desk.clusters.iter().enumerate().collect();
    contexts.sort_by_key(|(_, name)| **name != s.desk.current().cluster);
    for item in std::iter::once(None).chain(contexts.into_iter().map(Some)) {
        let (key, title, checked, disabled, context) = match item {
            Some((index, name)) => (
                format!("command-context-{index}"),
                s.manager.caption(name),
                s.palette.clusters.contains(name),
                s.manager.context_disabled(name),
                Some(name.clone()),
            ),
            None => (
                "command-context-all".into(),
                "All clusters",
                s.palette.clusters.is_empty(),
                false,
                None,
            ),
        };
        let mut check = el()
            .size(13., 13.)
            .radius(3.)
            .center()
            .border(1., if checked { p.blue } else { p.dim })
            .fill(if checked { p.blue } else { p.ctrl });
        if checked {
            check = check.child(pic(
                &i::TABLE_CHECK,
                14.,
                if p.dark { p.ctrl } else { WHITE },
            ))
        }
        rows = rows.child(
            area(key, title, p)
                .role("checkbox")
                .h(29.)
                .px(10.)
                .gap(8.)
                .w_full()
                .disabled(disabled)
                .opacity(if disabled { 0.5 } else { 1. })
                .child(check)
                .child(
                    label(title, 12.5, 400., p.fg)
                        .help(context.clone().unwrap_or_else(|| title.to_owned())),
                )
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if s.palette.context_open {
                        s.palette_context(context.as_deref());
                    }
                    tx.focus("command-input", false);
                }),
        );
        if item.is_none() {
            rows = rows.child(col().w_full().px(8.).py(5.).child(hline(p)))
        }
    }
    col()
        .key("command-context-dropdown")
        .role("menu")
        .anchored_fit(
            "command-context",
            rune::Side::Bottom,
            rune::Align::Start,
            4.,
        )
        .w(240.)
        .h((50. + s.desk.clusters.len() as f32 * 29.).min(300.))
        .radius(10.)
        .fill(toolbar(p))
        .border(0.5, if p.dark { rgb(0x464649) } else { p.line })
        .box_shadow(shadow(p))
        .scroll(ScrollSpec::default())
        .child(rows)
}
fn action_menu(s: &Workspace, p: P, rows: &[Command]) -> Option<El> {
    let cmd = s.palette.actions.as_ref()?;
    let index = rows.iter().position(|v| v == cmd)?;
    let choices = cmd.quick_actions();
    if choices.is_empty() {
        return None;
    }
    let mut list = col()
        .padding(5.)
        .w(170.)
        .fill(toolbar(p))
        .radius(10.)
        .box_shadow(shadow(p))
        .key("command-actions-menu")
        .role("menu")
        .anchored_fit(
            format!("command-actions-{index}"),
            rune::Side::Bottom,
            rune::Align::End,
            3.,
        );
    for &name in choices {
        let action = cmd.clone();
        list = list.child(
            area(format!("command-action-{name}"), name, p)
                .w_full()
                .h(28.)
                .px(10.)
                .child(label(
                    name,
                    13.,
                    400.,
                    if name == "Delete" { p.red } else { p.fg },
                ))
                .on_press(move |s: &mut Workspace| {
                    if s.palette.actions.as_ref() == Some(&action) {
                        action.run(s, Some(name));
                    }
                }),
        );
    }
    Some(list)
}
fn result(s: &Workspace, p: P, index: usize, cmd: &Command) -> El {
    let enabled = cmd.enabled(s);
    let active = index == s.command_index;
    let fg = if active { WHITE } else { p.fg };
    let sub = if active { WHITE.alpha(0.75) } else { p.sub };
    let dim = if active { sub } else { p.dim };
    let (name, meta) = match cmd.dest {
        Destination::Ask => ("Review AI context".to_string(), format!("“{}”", cmd.label)),
        _ => {
            let mut fields = vec![cmd.kind_name()];
            if !cmd.namespace.is_empty() {
                fields.push(&cmd.namespace)
            }
            fields.push(match cmd.dest {
                Destination::Page(_)
                | Destination::History
                | Destination::Compare
                | Destination::Flux
                | Destination::RefreshIssues
                | Destination::Settings
                | Destination::Cis
                | Destination::Forwards
                | Destination::Coverage
                | Destination::Prime(_)
                | Destination::Investigate
                | Destination::Access(_)
                | Destination::ChatHistory
                | Destination::Reach(_) => "",
                _ => s.manager.caption(&cmd.cluster),
            });
            let mut meta = fields.join("  •  ");
            if cmd.stale {
                meta.push_str("  •  ");
                if cmd.indexed_at == 0 {
                    meta.push_str("not refreshed")
                } else {
                    meta.push_str(&format!("indexed {} ago", inventory::age(cmd.indexed_at)))
                }
            }
            (cmd.label.clone(), meta)
        }
    };
    let icon = match cmd.dest {
        Destination::Object(k, _) | Destination::Kind(k) => center::kind_icon(k),
        Destination::Ask => &i::AI,
        Destination::Cluster => &i::CLUSTER,
        _ => &kube_icons::RESOURCE,
    };
    let mut details = col()
        .grow(1.)
        .min_w(0.)
        .gap(1.)
        .child(label(&name, 13.5, 400., fg).h(17.5));
    if !matches!(cmd.dest, Destination::Kind(_)) {
        details = details.child(label(meta, 11.5, 400., sub).h(15.))
    }
    let selected = cmd.clone();
    let mut item = area(format!("command-{index}"), &name, p)
        .role("option")
        .w_full()
        .h(48.)
        .px(12.)
        .gap(12.)
        .radius(8.)
        .disabled(!enabled)
        .opacity(if enabled { 1. } else { 0.5 })
        .hover(if active { p.blue } else { CLEAR })
        .fill(if active { p.blue } else { CLEAR })
        .child(
            el().size(30., 30.)
                .radius(8.)
                .center()
                .fill(if active { WHITE.alpha(0.22) } else { p.ctrl })
                .child(pic(icon, 16., if active { WHITE } else { p.blue })),
        )
        .child(details)
        .on_pointer_move(move |s: &mut Workspace, point| {
            if s.palette.move_pointer(point.x, point.y) {
                s.command_index = index
            }
        })
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            selected.run(s, None);
            if s.commands.is_some() {
                tx.focus("command-input", false);
            }
        });
    if let Destination::Ask = cmd.dest {
        let context = s.manager.caption(&cmd.cluster);
        item = item.child(
            label(context, 11., 500., sub)
                .max_w(130.)
                .px(6.)
                .h(19.)
                .radius(6.)
                .fill(WHITE.alpha(0.13)),
        );
        if let Some(target) = s.palette_suggestion() {
            let mentioned = query::refers_to(&cmd.label, &target);
            let attached = s.palette.suggested.as_ref() == Some(&target);
            let text = format!("{} {}", target.kind, target.name);
            let title = if mentioned {
                text
            } else if attached {
                format!("{text} ×")
            } else {
                format!("+ {text}")
            };
            let chip = area("command-ask-resource", &title, p)
                .px(6.)
                .h(20.)
                .max_w(155.)
                .radius(6.)
                .fill(WHITE.alpha(0.18))
                .child(label(&title, 11., 500., fg));
            item = item.child(if mentioned {
                chip.disabled(true)
            } else {
                chip.on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if s.commands.is_some() && s.palette_suggestion().as_ref() == Some(&target) {
                        s.palette.suggested = (!attached).then(|| target.clone());
                        tx.focus("command-input", false);
                    }
                })
            });
        }
        item = item.child(label("⇥  ⌘↵", 11., 500., sub));
    }
    if let Destination::Kind(k) = cmd.dest {
        item = item.child(
            col()
                .gap(3.)
                .child(
                    label(k.api_version(), 11., 500., sub)
                        .h(18.)
                        .radius(5.)
                        .px(7.)
                        .fill(if active { WHITE.alpha(0.2) } else { p.ctrl }),
                )
                .child(label(s.manager.caption(&cmd.cluster), 11., 400., dim)),
        );
    }
    if !cmd.quick_actions().is_empty() {
        let target = cmd.clone();
        item = item.child(
            area(format!("command-actions-{index}"), "Actions", p)
                .size(26., 26.)
                .center()
                .child(pic(&i::MORE, 16., fg))
                .on_press(move |s: &mut Workspace| {
                    s.palette.context_open = false;
                    s.palette.actions = if s.palette.actions.as_ref() == Some(&target) {
                        None
                    } else {
                        Some(target.clone())
                    };
                }),
        );
    }
    item
}

pub(super) fn render(s: &Workspace, p: P, mut card: El, h: f32) -> El {
    let model = Results::from(s);
    if model.filters {
        card = card
            .child(row().w_full().px(12.).child(thin_line(divider(p))))
            .child(filters(s, &model, p))
            .child(thin_line(divider(p)));
    }
    let mut height: f32 = 19.;
    let mut list = col().w_full().pt(9.).pb(10.).px(8.);
    let mut offset = 0;
    for chunk in model.items.chunk_by(|a, b| a.group == b.group) {
        let section = chunk[0].group;
        let mut body = col().w_full().py(4.);
        height += 8.;
        if !section.is_empty() {
            height += 25.;
            body = body.child(label(section, 11., 600., p.dim).h(25.).px(12.).pt(6.));
        }
        for item in chunk {
            body = body.child(result(s, p, offset, item));
            height += 48.;
            offset += 1;
        }
        list = list.child(body);
    }
    if !model.items.is_empty() {
        let reserved = if model.groups.len() >= 6 {
            194.
        } else if model.filters {
            166.
        } else {
            90.
        };
        card = card.child(
            col()
                .key("command-results")
                .w_full()
                .h(height.min((h * 0.72 - reserved).max(44.)))
                .scroll(ScrollSpec::default())
                .child(list),
        );
    } else if let Some(input) = &s.commands
        && input.text.trim().chars().count() >= 2
        && !s.palette.search.searching()
    {
        card = card.child(
            label(
                format!("No results found for \"{}\"", input.text),
                13.,
                400.,
                p.sub,
            )
            .key("command-empty")
            .h(130.)
            .w_full()
            .center(),
        );
    }
    if s.palette.search.searching() {
        card = card.child(
            label("Searching...", 12., 400., p.sub)
                .key("command-loading")
                .absolute(555., 19.),
        );
    }
    let mut footer = row().h(32.5).w_full().center_y().px(18.).gap(18.);
    for hint in ["↑↓ Navigate", "↵ Select", "⇥ Ask AI", "esc Close"] {
        footer = footer.child(label(hint, 11., 400., p.dim))
    }
    card = card.child(thin_line(divider(p))).child(footer);
    if model.filters && s.palette.context_open {
        card = card.child(context_menu(s, p));
    }
    if let Some(actions) = action_menu(s, p, &model.items) {
        card = card.child(actions);
    }
    card
}
