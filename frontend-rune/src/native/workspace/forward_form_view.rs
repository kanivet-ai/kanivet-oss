//! PortForwards' inline editor and destination combobox.
use super::*;
use actions::network::forward_form::Form;
use std::rc::Rc;

fn current(s: &Workspace, token: &Rc<()>) -> bool {
    let f = &s.panel;
    f.page == Network
        && f.network.tab == Tab::Forwards
        && f.pending.is_none()
        && f.cluster == s.desk.current().cluster
        && f.network
            .forwards
            .form
            .as_ref()
            .is_some_and(|form| Rc::ptr_eq(&form.token, token))
}

fn port_field(form: &Form, remote: bool, p: P) -> El {
    let (value, key, caption, hint) = if remote {
        (&form.remote, "pf-remote", "Remote port", "")
    } else {
        (&form.local, "pf-local", "Local port", "Auto")
    };
    let token = form.token.clone();
    let mut input = field(value, key, hint, p, 28.)
        .font(TextStyle::new(13., 400.).mono())
        .label(caption)
        .w_full()
        .px(8.)
        .radius(7.)
        .fill(p.ctrl)
        .on_edit(move |s: &mut Workspace| {
            let state = &mut s.panel.network.forwards;
            match &mut state.form {
                Some(f) if Rc::ptr_eq(&f.token, &token) => {
                    if remote {
                        &mut f.remote
                    } else {
                        &mut f.local
                    }
                }
                _ => &mut state.detached,
            }
        });
    if !remote && !form.editing.is_empty() {
        input = input.on_mount_any(|tx| tx.focus("pf-local", false))
    }
    col()
        .w(108.)
        .gap(4.)
        .child(label(caption, 12., 400., p.sub).h(18.))
        .child(row().w_full().h(28.).child(input))
}

fn search(form: &Form, p: P) -> El {
    let edit = form.token.clone();
    let key = edit.clone();
    let change = key.clone();
    let focus = key.clone();
    let pointer = key.clone();
    let layout = key.clone();
    field(&form.query, "pf-query", "Service or pod…", p, 28.)
        .role("combobox")
        .label("Destination")
        .px(8.)
        .fill(p.ctrl)
        .radius(7.)
        .on_mount_any(|tx| tx.focus("pf-query", false))
        .on_layout(move |s: &mut Workspace, [_, _, width, _]| {
            if current(s, &layout)
                && let Some(form) = &mut s.panel.network.forwards.form
            {
                form.query_width = width;
            }
        })
        .on_pressing_change(move |s: &mut Workspace, down, _| {
            if down
                && current(s, &pointer)
                && let Some(form) = &mut s.panel.network.forwards.form
            {
                form.picker = true;
            }
        })
        .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
            if current(s, &focus)
                && let Some(form) = &mut s.panel.network.forwards.form
            {
                if focused {
                    form.picker = true;
                } else if !tx.focused().is_some_and(|k| k.starts_with("pf-target-")) {
                    form.picker = false;
                }
            }
        })
        .on_input_change(move |s: &mut Workspace, _| {
            if current(s, &change)
                && let Some(form) = &mut s.panel.network.forwards.form
            {
                form.choice = 0;
                form.picker = true;
            }
        })
        .on_key_preview(
            move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                if !current(s, &key) {
                    return false;
                }
                let n = &mut s.panel.network;
                let Some(form) = &mut n.forwards.form else {
                    return false;
                };
                let handled = form.key(e, &n.targets);
                if handled && form.picker {
                    tx.scroll_into_view(format!("pf-target-{}", form.choice));
                }
                handled
            },
        )
        .on_edit(move |s: &mut Workspace| {
            let state = &mut s.panel.network.forwards;
            match &mut state.form {
                Some(f) if Rc::ptr_eq(&f.token, &edit) => &mut f.query,
                _ => &mut state.detached,
            }
        })
}

fn destination(form: &Form, p: P) -> El {
    let mut line = row().w_full().h(28.).radius(7.).fill(p.ctrl).center_y();
    if form.target.is_null() || form.picker {
        line = line.child(search(form, p));
    } else {
        let open = form.token.clone();
        let clear = open.clone();
        line = line
            .child(
                area("pf-destination", &title(&form.target), p)
                    .h(28.)
                    .min_w(0.)
                    .grow(1.)
                    .pl(8.)
                    .child(target_text(&form.target, false, p))
                    .on_press(move |s: &mut Workspace| {
                        if current(s, &open)
                            && let Some(form) = &mut s.panel.network.forwards.form
                        {
                            form.picker = true;
                            form.choice = 0;
                        }
                    }),
            )
            .child(
                tool("pf-clear", "Clear destination", &i::X, p)
                    .size(24., 24.)
                    .on_press(move |s: &mut Workspace| {
                        if current(s, &clear)
                            && let Some(form) = &mut s.panel.network.forwards.form
                        {
                            form.clear()
                        }
                    }),
            );
    }
    col()
        .grow(1.)
        .min_w(0.)
        .gap(4.)
        .child(label("Destination", 11.5, 600., p.sub).h(18.))
        .child(line)
}

// Mount after the table so the menu paints above rows and receives their pointer hits.
pub(super) fn with_menu(body: El, f: &Panel, p: P, width: f32) -> El {
    let Some(form) = f
        .network
        .forwards
        .form
        .as_ref()
        .filter(|form| form.editing.is_empty() && form.picker)
    else {
        return body;
    };
    let choices = form.choices(&f.network.targets);
    if choices.is_empty() {
        return body;
    }
    let count = choices.len();
    let mut rows = col().w_full().padding(5.);
    for (index, item) in choices.into_iter().enumerate() {
        let active = form.choice == index;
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
        let mut option = area(format!("pf-target-{index}"), &title(&item["ref"]), p)
            .role("option")
            .h(28.2)
            .px(10.)
            .gap(6.)
            .w_full()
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
            option = option.child(label(shown, 11., 400., tint))
        }
        let token = form.token.clone();
        let hover = token.clone();
        rows = rows.child(
            option
                .on_hover_change(move |s: &mut Workspace, on, _| {
                    if on
                        && current(s, &hover)
                        && let Some(form) = &mut s.panel.network.forwards.form
                    {
                        form.choice = index;
                    }
                })
                .on_press(move |s: &mut Workspace| {
                    if !current(s, &token) {
                        return;
                    }
                    let n = &mut s.panel.network;
                    if let Some(form) = &mut n.forwards.form
                        && form.picker
                        && form.choices(&n.targets).get(index) == Some(&item)
                    {
                        form.pick(&item);
                    }
                }),
        );
    }
    body.child(
        col()
            .key("pf-targets")
            .anchored_fit("pf-query", rune::Side::Bottom, rune::Align::Start, 4.)
            .anchored_in("workspace-panel")
            .role("listbox")
            .label("Destination")
            .w(form.query_width.max(280.).min(width))
            .h((10. + 28.2 * count as f32).min(280.))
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
            .scroll(ScrollSpec::default())
            .child(rows),
    )
}

pub(super) fn render(f: &Panel, p: P, width: f32) -> El {
    let Some(form) = &f.network.forwards.form else {
        return el().h(0.);
    };
    let new = form.editing.is_empty();
    let narrow = width < 660.;
    let mut body = col()
        .key("pf-form")
        .w_full()
        .gap(8.)
        .padding(14.)
        .radius(10.)
        .fill(p.card)
        .box_shadow(tab_shadow(true, p));
    let mut fields = row().w_full().gap(8.).center_y();
    let destination = if new {
        destination(form, p)
    } else {
        let r = &form.target;
        let name = format!(
            "{} · {}/{}:{}",
            val(r, "kind"),
            val(r, "namespace"),
            val(r, "name"),
            form.remote.text
        );
        text(name)
            .key("pf-current")
            .font(TextStyle::new(13., 600.).lh(18.))
            .color(p.fg)
            .grow(1.)
            .min_w(0.)
            .wrap()
    };
    if narrow {
        body = body.child(row().w_full().child(destination));
    } else {
        fields = fields.child(destination);
    }
    if new {
        fields = fields.child(port_field(form, true, p));
    }
    fields = fields.child(port_field(form, false, p));
    let cancel = form.token.clone();
    let submit = cancel.clone();
    let result = form.ports();
    let disabled = f.pending.is_some() || form.target.is_null() || result.is_err();
    let caption = if form.active { "Restart" } else { "Start" };
    let mut actions = row()
        .gap(8.)
        .center_y()
        .child(
            button("pf-cancel", "Cancel", p)
                .disabled(f.pending.is_some())
                .on_press(move |s: &mut Workspace| {
                    if current(s, &cancel) {
                        s.cancel_forward_form()
                    }
                }),
        )
        .child(
            primary("pf-submit", caption, p, false)
                .disabled(disabled)
                .opacity(if disabled { 0.45 } else { 1. })
                .on_press(move |s: &mut Workspace| {
                    if current(s, &submit) {
                        s.submit_forward_form()
                    }
                }),
        );
    if width < 420. {
        body = body.child(fields).child(actions)
    } else {
        actions = actions.pt(21.);
        body = body.child(fields.child(actions));
    }
    if let Err(message) = result
        && (!form.remote.text.is_empty() || !form.local.text.is_empty())
    {
        body = body.child(text_line(message, p).key("pf-validation").color(p.red));
    }
    body
}
