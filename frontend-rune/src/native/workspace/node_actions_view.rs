//! Rune versions of the Node dialogs and the drain result list.
use super::*;
use actions::node_actions::{Command, EFFECTS, Form, Step};

pub(super) fn context_menu(s: &Workspace, p: P, w: f32, h: f32, [x, y]: [f32; 2]) -> El {
    let width = 160_f32.min((w - 8.).max(1.));
    let height = 176_f32.min((h - 8.).max(1.));
    let mut menu = col()
        .key("node-context-menu")
        .role("menu")
        .label("Node actions")
        .modal(true, |s: &mut Workspace| s.panel_close())
        .absolute(
            x.clamp(4., (w - width - 4.).max(4.)),
            y.clamp(4., (h - height - 4.).max(4.)),
        )
        .size(width, height)
        .padding(4.)
        .radius(8.)
        .fill(p.card)
        .border(1., p.line)
        .box_shadow(tab_shadow(true, p));
    let item = |key: &str, title: &str, ink: Color| {
        area(key, title, p)
            .role("menuitem")
            .w_full()
            .h(28.)
            .px(8.)
            .disabled(!s.node_target_matches())
            .child(label(title, 12.5, 500., ink))
    };
    menu =
        menu.child(item("node-shell", "Node shell", p.fg).on_press(Workspace::review_node_shell));
    for (key, title, cmd) in actions::node_actions::MENU {
        menu = menu.child(
            item(key, title, if cmd == Command::Drain { p.red } else { p.fg })
                .on_press(move |s: &mut Workspace| s.open_node_action(cmd)),
        );
    }
    menu = menu.child(
        item("node-edit", "Edit", p.fg).on_press(|s: &mut Workspace| {
            if s.node_target_matches() {
                s.open_panel(Edit)
            }
        }),
    );
    el().size(w, h).absolute(0., 0.).child(menu)
}

fn message(value: impl Into<String>, ink: Color) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .font(TextStyle::new(12.5, 400.).lh(18.))
        .color(ink)
}
fn warning(value: &str, p: P) -> El {
    col()
        .w_full()
        .px(12.)
        .py(10.)
        .radius(8.)
        .fill(p.orange.alpha(0.12))
        .child(message(value, p.orange))
}
fn checkbox(key: &str, title: &str, active: bool, disabled: bool, p: P) -> El {
    area(key, title, p)
        .role("checkbox")
        .disabled(disabled)
        .w_full()
        .h(35.)
        .px(12.)
        .gap(10.)
        .fill(p.card)
        .child(tick(active, false, p))
        .child(label(title, 13., 400., if disabled { p.dim } else { p.fg }))
}
fn group(title: &str, control: El, p: P) -> El {
    col()
        .w_full()
        .gap(6.)
        .child(label(title, 12., 500., p.fg))
        .child(control)
}
fn box_input(control: El, p: P) -> El {
    row()
        .w_full()
        .h(28.)
        .px(9.)
        .center_y()
        .radius(7.)
        .fill(p.ctrl)
        .child(control)
}
fn edit(f: &Form, command: Command, busy: bool, p: P) -> El {
    let mut body = col().w_full().gap(14.);
    match command {
        Command::Drain => {
            let checks = col()
                .w_full()
                .radius(10.)
                .clip_rounded(10.)
                .child(
                    checkbox(
                        "node-ignore-daemonsets",
                        "Ignore DaemonSets",
                        f.ignore_daemonsets,
                        busy,
                        p,
                    )
                    .on_press(|s: &mut Workspace| {
                        let a = &mut s.panel.node;
                        a.ignore_daemonsets = !a.ignore_daemonsets
                    }),
                )
                .child(hline(p))
                .child(
                    checkbox(
                        "node-emptydir",
                        "Delete pods with emptyDir volumes",
                        f.empty_dir,
                        busy,
                        p,
                    )
                    .on_press(|s: &mut Workspace| {
                        let a = &mut s.panel.node;
                        a.empty_dir = !a.empty_dir
                    }),
                )
                .child(hline(p))
                .child(
                    checkbox("node-force", "Force deletion of pods", false, true, p).help(
                        "Force deletion is unavailable. Evictions respect disruption budgets.",
                    ),
                );
            let grace = field(&f.grace, "node-grace", "30", p, 28.)
                .disabled(busy)
                .on_edit(|s: &mut Workspace| &mut s.panel.node.grace);
            body = body
                .child(warning(
                    "This will evict eligible pods from the node and mark it as unschedulable.",
                    p,
                ))
                .child(checks)
                .child(group("Grace period (seconds)", box_input(grace, p), p));
            if f.empty_dir {
                body = body.child(message(
                    "Evicting these pods removes the data in their emptyDir volumes.",
                    p.red,
                ))
            }
        }
        Command::Taint => {
            let key = field(&f.key, "node-taint-key", "e.g., dedicated", p, 28.)
                .disabled(busy)
                .on_edit(|s: &mut Workspace| &mut s.panel.node.key);
            let value = field(&f.value, "node-taint-value", "e.g., gpu", p, 28.)
                .disabled(busy)
                .on_edit(|s: &mut Workspace| &mut s.panel.node.value);
            let effect = area("node-taint-effect", "Effect", p)
                .w_full()
                .h(28.)
                .px(9.)
                .fill(p.ctrl)
                .disabled(busy)
                .child(label(
                    EFFECTS.get(f.effect).copied().unwrap_or("Choose effect"),
                    13.,
                    400.,
                    p.fg,
                ))
                .child(space())
                .child(pic(&i::DOWN, 12., p.sub))
                .on_press(|s: &mut Workspace| {
                    let a = &mut s.panel.node;
                    a.effects_open = !a.effects_open
                });
            body = body
                .child(group("Key", box_input(key, p), p))
                .child(group("Value (optional)", box_input(value, p), p))
                .child(group("Effect", effect, p));
            if f.effects_open {
                let mut options = col().w_full().padding(4.).radius(7.).fill(p.card);
                for (n, item) in EFFECTS.iter().enumerate() {
                    options = options.child(
                        area(format!("node-effect-{n}"), item, p)
                            .w_full()
                            .h(25.)
                            .px(6.)
                            .fill(if n == f.effect {
                                p.blue.alpha(0.15)
                            } else {
                                CLEAR
                            })
                            .child(label(*item, 12.5, 400., p.fg))
                            .on_press(move |s: &mut Workspace| {
                                s.panel.node.effect = n;
                                s.panel.node.effects_open = false
                            }),
                    )
                }
                body = body.child(options)
            }
            if f.effect == 2 {
                body = body.child(warning(
                    "NoExecute can evict running pods without a matching toleration.",
                    p,
                ))
            }
        }
        Command::Cordon => {
            body = body.child(message(
                "Mark this node unschedulable. Existing pods will keep running.",
                p.sub,
            ))
        }
        Command::Uncordon => {
            body = body.child(message(
                "Allow the scheduler to place new pods on this node.",
                p.sub,
            ))
        }
    }
    if let Err(e) = f.valid()
        && !(command == Command::Taint && f.key.text.is_empty())
    {
        body = body.child(message(e, p.red))
    }
    body
}

fn outcomes(f: &Form, p: P) -> El {
    let mut body = col().w_full().gap(8.);
    let review = f.step == Step::Review;
    if !review && !list(&f.outcome, "deletedPods").is_empty() {
        body = body.child(message(
            "Accepted evictions can take time. Check Pod status before retrying.",
            p.sub,
        ));
    }
    let mut total = 0;
    for (key, title, ink) in [
        if review {
            ("eligiblePods", "Pods to evict", p.blue)
        } else {
            ("deletedPods", "Deleted Pods", p.green)
        },
        ("skippedPods", "Skipped Pods", p.orange),
        ("failedPods", "Failed to Delete", p.red),
    ] {
        let rows = list(&f.outcome, key);
        if rows.is_empty() {
            continue;
        }
        total += rows.len();
        let mut group = col()
            .w_full()
            .gap(6.)
            .padding(10.)
            .radius(8.)
            .fill(p.card)
            .child(label(format!("{title} ({})", rows.len()), 13., 600., ink));
        for pod in rows {
            let path = format!("{}/{}", val(pod, "namespace"), val(pod, "name"));
            group = group.child(message(path, p.fg));
            let reason = val(pod, "reason");
            if !reason.is_empty() {
                group = group.child(message(
                    reason,
                    if key == "failedPods" { p.red } else { p.sub },
                ))
            }
        }
        body = body.child(group)
    }
    if total == 0 {
        body = body.child(message("No pods were found on the node.", p.sub))
    }
    body
}
fn review(f: &Form, command: Command, p: P) -> El {
    let mut body = col().w_full().gap(8.);
    match command {
        Command::Drain => {
            let warning_text = format!(
                "Mark the node unschedulable and request Pod evictions with a {} second grace period.",
                f.grace.text
            );
            body = body
                .child(message(warning_text, p.fg))
                .child(line(
                    "Ignore DaemonSets",
                    if f.ignore_daemonsets { "Yes" } else { "No" },
                    p,
                ))
                .child(line(
                    "Delete emptyDir data",
                    if f.empty_dir { "Yes" } else { "No" },
                    p,
                ));
            if f.empty_dir {
                body = body.child(warning("Local emptyDir data will be lost.", p))
            }
            if f.grace.text.parse::<u16>() == Ok(0) {
                body = body.child(warning(
                    "A zero-second grace period can stop containers immediately.",
                    p,
                ));
            }
            body = body.child(outcomes(f, p));
        }
        Command::Taint => {
            body = body
                .child(line("Key", &f.key.text, p))
                .child(line("Value", &f.value.text, p))
                .child(line("Effect", EFFECTS[f.effect], p));
            if f.effect == 2 {
                body = body.child(warning("NoExecute can evict pods immediately.", p))
            }
        }
        _ => body = body.child(edit(f, command, true, p)),
    }
    body
}
pub(super) fn dialog(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let panel = &s.panel;
    let f = &panel.node;
    let command = f.command.unwrap();
    let results = f.step == Step::Results;
    let confirm = f.step == Step::Review;
    let busy = panel.pending.is_some();
    let width: f32 = if results { 500. } else { 480. };
    let width = width.min((w - 24.).max(1.));
    let height: f32 = if results || confirm {
        464.
    } else {
        match command {
            Command::Drain => 416. + if f.empty_dir { 48. } else { 0. },
            Command::Taint => {
                379. + if f.effects_open { 86. } else { 0. } + if f.effect == 2 { 52. } else { 0. }
            }
            _ => 238.,
        }
    };
    let height = height.min((h - 24.).max(1.));
    let title = if results {
        "Drain Results".into()
    } else if confirm {
        format!("Review {}", command.title())
    } else {
        format!("{}: {}", command.title(), panel.name())
    };
    let mut body = col().w_full().px(22.).pb(14.).gap(10.);
    if results || confirm {
        body = body.child(line("Node", panel.name(), p))
    }
    body = body.child(line("Cluster", &panel.cluster, p));
    if let Some(tag) = s.labels.get(&panel.cluster) {
        body = body.child(line("Environment", tag, p))
    }
    if !panel.error.is_empty() {
        body = body.child(message(&panel.error, p.red))
    }
    if !results && let Some(reason) = s.node_blocked() {
        body = body.child(message(reason, p.sub))
    }
    body = body.child(match f.step {
        Step::Edit => edit(f, command, busy, p),
        Step::Review => review(f, command, p),
        Step::Results => outcomes(f, p),
    });
    let mut footer = row().w_full().h(52.).center_y().gap(8.).px(18.);
    if confirm {
        footer = footer.child(
            button("node-back", "Back", p)
                .disabled(busy)
                .on_press(|s: &mut Workspace| s.node_back()),
        )
    }
    footer = footer.child(space());
    if results {
        footer = footer
            .child(primary("node-ok", "OK", p, false).on_press(|s: &mut Workspace| s.panel_close()))
    } else {
        let disabled =
            busy || s.node_blocked().is_some() || f.valid().is_err() || (confirm && !f.ready());
        let title = if busy {
            if confirm && command == Command::Drain {
                "Draining…"
            } else if confirm {
                "Applying…"
            } else {
                "Checking…"
            }
        } else if confirm {
            command.confirm()
        } else {
            "Review"
        };
        footer = footer
            .child(
                button("node-cancel", "Cancel", p)
                    .disabled(busy)
                    .on_press(|s: &mut Workspace| s.panel_close()),
            )
            .child(
                primary(
                    if confirm {
                        "node-confirm"
                    } else {
                        "node-review"
                    },
                    title,
                    p,
                    confirm && command != Command::Uncordon,
                )
                .fill(if confirm && command == Command::Taint {
                    p.orange
                } else if confirm && command != Command::Uncordon {
                    p.red
                } else {
                    p.blue
                })
                .opacity(if disabled { 0.5 } else { 1. })
                .disabled(disabled)
                .on_press(move |s: &mut Workspace| s.node_submit(confirm)),
            )
    }
    let modal = col()
        .key("workspace-panel")
        .role("dialog")
        .label(title.clone())
        .modal(true, |s: &mut Workspace| s.panel_close())
        .absolute((w - width) * 0.5, (h - height) * 0.5)
        .size(width, height)
        .radius(12.)
        .fill(p.win)
        .box_shadow(tab_shadow(true, p))
        .child(
            row()
                .w_full()
                .h(48.)
                .px(22.)
                .pt(18.)
                .child(label(&title, 15., 600., p.fg).help(title)),
        )
        .child(fill().scroll(ScrollSpec::default()).child(body))
        .child(hline(p))
        .child(footer);
    el().size(w, h)
        .absolute(0., 0.)
        .fill(Color::BLACK.alpha(0.30))
        .child(modal)
}
