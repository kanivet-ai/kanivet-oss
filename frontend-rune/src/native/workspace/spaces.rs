//! Persistent terminal sessions. Opening a session attaches a viewer only.
//! Starting an agent requires an explicit selection followed by a launch.
use super::*;
use serde_json::json;
#[path = "spaces_review.rs"]
mod review;
use actions::spaces_model::View;

fn choose_machine(s: &mut Workspace, machine: &str) {
    if s.panel.pending.is_some() {
        return;
    }
    let form = &mut s.panel.space;
    form.select_machine = false;
    if form.machine != machine {
        form.machine = machine.to_owned();
        form.program.clear();
        form.programs = Value::Null;
        s.panel.doc = TextEdit::default();
    }
}

pub(super) fn render(s: &Workspace, p: P, mut body: El) -> El {
    let f = &s.panel;
    if !s.mcp.open && f.code.open() {
        return crate::view::external_mcp::code_view::render(s, p);
    }
    if f.space.review.is_open() {
        return review::repository(s, p, body);
    }
    if f.console.is_some() {
        return body
            .child(
                button("detach-space", "Detach", p).on_press(|s: &mut Workspace| {
                    s.panel.console = None;
                    s.panel_load()
                }),
            )
            .child(terminal_view::render(s, p));
    }
    if !f.first.text.is_empty() {
        let title = if f.kind().is_empty() {
            "Log review"
        } else {
            "Resource review"
        };
        body = body
            .child(
                bar()
                    .child(label(title, 13., 600., p.fg).grow(1.))
                    .child(
                        button("dismiss-review", "Dismiss", p)
                            .on_press(|s: &mut Workspace| s.panel.first = TextEdit::default()),
                    )
                    .child(button("copy-review", "Copy prompt", p).on_press(
                        |s: &mut Workspace, tx: &mut rune::Tx| tx.copy(s.panel.first.text.clone()),
                    )),
            )
            .child(
                col()
                    .w_full()
                    .max_h(112.)
                    .scroll(ScrollSpec::default())
                    .child(
                        mono(&f.first.text, 11., 400., p.fg)
                            .key("space-review-preview")
                            .wrap()
                            .selectable(true),
                    ),
            );
    }
    let form = &f.space;
    let new_group = form.group.is_empty();
    let mut launch = bar();
    if new_group {
        launch = launch.child(
            field(&f.second, "space-name", "Space name", p, 30.)
                .min_w(0.)
                .grow(1.)
                .on_edit(|s: &mut Workspace| &mut s.panel.second),
        );
        if !list(&f.data, "machines").is_empty() || !form.machine.is_empty() {
            let current = if form.machine.is_empty() {
                "This computer"
            } else {
                &form.machine
            };
            launch = launch.child(button("space-machine", current, p).on_press(
                |s: &mut Workspace| {
                    s.panel.space.select_machine = !s.panel.space.select_machine;
                    s.panel.space.chooser = false;
                },
            ));
        }
    } else {
        launch = launch.child(label(&f.second.text, 13., 600., p.fg).min_w(0.).grow(1.));
        if !form.machine.is_empty() {
            launch = launch.child(label(&form.machine, 12., 500., p.sub));
        }
        launch = launch.child(button("cancel-space-tab", "Cancel", p).on_press(
            |s: &mut Workspace| {
                if s.panel.pending.is_none() {
                    s.panel.space = Default::default();
                    s.panel.second = TextEdit::default();
                    s.panel.doc = TextEdit::default();
                }
            },
        ));
    }
    let program = if form.program.is_empty() {
        "Shell"
    } else {
        list(&form.programs, "programs")
            .iter()
            .find(|a| val(a, "id") == form.program)
            .map(|a| val(a, "name"))
            .unwrap_or("Shell")
    };
    body = body
        .child(
            launch.child(
                primary(
                    "new-space",
                    if new_group { "New space" } else { "Add tab" },
                    p,
                    false,
                )
                .on_press(Workspace::create_space),
            ),
        )
        .child(
            bar()
                .child(
                    field(&f.doc, "space-cwd", "Default working directory", p, 30.)
                        .min_w(0.)
                        .grow(1.)
                        .on_edit(|s: &mut Workspace| &mut s.panel.doc),
                )
                .child(
                    button("space-program", program, p).on_press(|s: &mut Workspace| {
                        s.panel.space.select_machine = false;
                        if s.panel.space.programs["programs"].is_array() {
                            s.panel.space.chooser = !s.panel.space.chooser;
                        } else {
                            s.space_programs()
                        }
                    }),
                )
                .child(button("space-agents", "Find agents", p).on_press(Workspace::space_programs))
                .child(
                    button(
                        "space-recovery",
                        if form.recovery_off {
                            "Recovery off"
                        } else {
                            "Recovery on"
                        },
                        p,
                    )
                    .on_press(|s: &mut Workspace| {
                        s.panel.space.recovery_off = !s.panel.space.recovery_off
                    }),
                ),
        );
    if form.select_machine {
        let mut options = col().w_full().gap(4.).child(
            button("space-local", "This computer", p)
                .w_full()
                .on_press(|s: &mut Workspace| choose_machine(s, "")),
        );
        for machine in list(&f.data, "machines") {
            let name = val(machine, "name").to_owned();
            let title = format!("{name} · {}", val(machine, "state"));
            options = options.child(
                button(&format!("space-host-{name}"), &title, p)
                    .w_full()
                    .on_press(move |s: &mut Workspace| choose_machine(s, &name)),
            );
        }
        return body.child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(options),
        );
    }
    if form.chooser {
        let agents = list(&form.programs, "programs");
        let mut options =
            col()
                .w_full()
                .gap(4.)
                .child(
                    button("space-shell", "Shell", p)
                        .w_full()
                        .on_press(|s: &mut Workspace| {
                            s.panel.space.program.clear();
                            s.panel.space.chooser = false;
                        }),
                );
        for a in agents {
            let id = val(a, "id").to_owned();
            options = options.child(
                button(&format!("space-agent-{id}"), val(a, "name"), p)
                    .w_full()
                    .on_press(move |s: &mut Workspace| {
                        s.panel.space.program = id.clone();
                        s.panel.space.chooser = false;
                    }),
            );
        }
        if agents.is_empty() {
            options = options.child(label("No installed agents found", 13., 400., p.sub))
        }
        return body.child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(options),
        );
    }
    body = body.child(
        bar()
            .child(searchbar(f, p).w(0.).grow(1.))
            .child(
                button("space-code-locations", "Code locations", p).on_press(Workspace::code_open),
            )
            .child(
                button("space-suggestions", "Resource suggestions", p)
                    .on_press(|s: &mut Workspace| s.space_repository("", "", View::Suggestions)),
            ),
    );
    let query = f.filter.text.trim().to_lowercase();
    let mut items: Vec<_> = list(&f.data, "terminals")
        .iter()
        .filter(|t| matches_query(t, &query))
        .collect();
    items.sort_by_key(|t| {
        (
            val(t, "space").to_lowercase(),
            val(t, "spaceId").to_string(),
            val(t, "machine").to_string(),
            t["pinned"] != true,
        )
    });
    let mut rows = col().w_full().gap(4.);
    if items.is_empty() && f.error.is_empty() && f.pending.is_none() {
        rows = rows.child(label(
            if query.is_empty() {
                "Start a workspace"
            } else {
                "No matching sessions"
            },
            14.,
            600.,
            p.fg,
        ));
        if query.is_empty() {
            rows = rows.child(label(
                "Choose a project folder for your shells and agents.",
                13.,
                400.,
                p.sub,
            ))
        }
    }
    let mut prior = None;
    for t in items {
        let group = (val(t, "spaceId"), val(t, "machine"));
        let addr = val(t, "address").to_owned();
        if prior != Some(group) {
            prior = Some(group);
            let session = t.clone();
            let open = |view: View, title: &str| {
                let (addr, cwd) = (addr.clone(), val(t, "cwd").to_owned());
                button(&format!("space-{}-{addr}", view.key()), title, p)
                    .disabled(cwd.is_empty())
                    .on_press(move |s: &mut Workspace| s.space_repository(&addr, &cwd, view))
            };
            rows = rows.child(
                bar()
                    .child(label(val(t, "space"), 13., 600., p.fg).min_w(0.).grow(1.))
                    .child(label(group.1, 12., 500., p.sub))
                    .child(open(View::Files, "Files"))
                    .child(open(View::Working, "Changes"))
                    .child(button(&format!("space-add-{addr}"), "New tab", p).on_press(
                        move |s: &mut Workspace| {
                            if s.panel.pending.is_some() {
                                return;
                            }
                            s.panel.space = actions::SpaceForm {
                                group: val(&session, "spaceId").to_owned(),
                                machine: val(&session, "machine").to_owned(),
                                ..Default::default()
                            };
                            s.panel.second = TextEdit::new(val(&session, "space"));
                            s.panel.doc = TextEdit::new(val(&session, "cwd"));
                        },
                    )),
            );
        }
        if form.rename.as_deref() == Some(&addr) {
            let title = field(&form.title, "space-title", "Session title", p, 30.)
                .min_w(0.)
                .grow(1.)
                .on_edit(|s: &mut Workspace| &mut s.panel.space.title);
            let cancel = button("space-cancel-title", "Cancel", p)
                .on_press(|s: &mut Workspace| s.panel.space.rename = None);
            let save =
                primary("space-save-title", "Save", p, false).on_press(move |s: &mut Workspace| {
                    s.change_space(json!({
                        "action":"rename", "address":addr, "title":s.panel.space.title.text.trim()
                    }))
                });
            rows = rows.child(bar().child(title).child(cancel).child(save));
            continue;
        }
        let (attach, pin, keep) = (addr.clone(), addr.clone(), addr.clone());
        let pinned = t["pinned"] == true;
        let recovery = t["keep"] == true;
        let title = val(t, "title").to_owned();
        rows = rows.child(
            row()
                .w_full()
                .h(48.)
                .center_y()
                .gap(5.)
                .child(
                    area(format!("attach-{addr}"), "Attach to terminal", p)
                        .min_w(0.)
                        .grow(1.)
                        .h(46.)
                        .px(8.)
                        .gap(10.)
                        .child(
                            col()
                                .min_w(0.)
                                .grow(1.)
                                .child(label(&title, 13., 500., p.fg).help(title.clone()))
                                .child(
                                    label(val(t, "cwd"), 12., 400., p.sub)
                                        .help(val(t, "cwd").to_owned()),
                                ),
                        )
                        .child(label(val(t, "program"), 12., 500., p.sub))
                        .child(label(val(t, "status"), 12., 500., p.sub))
                        .child(label(&addr, 12., 500., p.blue))
                        .on_press(move |s: &mut Workspace| s.begin_terminal(attach.clone())),
                )
                .child(
                    button(
                        &format!("space-pin-{addr}"),
                        if pinned { "Unpin" } else { "Pin session" },
                        p,
                    )
                    .on_press(move |s: &mut Workspace| {
                        s.change_space(json!({"action":"pin","address":pin,"pinned":!pinned}))
                    }),
                )
                .child(
                    button(
                        &format!("space-keep-{addr}"),
                        if recovery {
                            "Recovery on"
                        } else {
                            "Recovery off"
                        },
                        p,
                    )
                    .on_press(move |s: &mut Workspace| {
                        s.change_space(json!({"action":"keep","address":keep,"keep":!recovery}))
                    }),
                )
                .child(
                    button(&format!("space-rename-{addr}"), "Rename", p).on_press(
                        move |s: &mut Workspace| {
                            s.panel.space.rename = Some(addr.clone());
                            s.panel.space.title = TextEdit::new(&title);
                        },
                    ),
                ),
        );
    }
    body.child(
        fill()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(rows),
    )
}

fn matches_query(t: &Value, query: &str) -> bool {
    query.is_empty()
        || [
            "space", "title", "program", "machine", "cwd", "address", "status",
        ]
        .iter()
        .any(|k| val(t, k).to_lowercase().contains(query))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    #[test]
    fn inspector_draft_only_contains_the_scoped_reference_and_is_dismissible() {
        let mut rt = setup("detail");
        click(&mut rt, "ask-spaces");
        assert_eq!(rt.state.panel.page, Page::Spaces);
        assert!(rt.state.panel.console.is_none());
        assert_eq!(rt.state.operation_id, 0);
        let text = &rt.state.panel.first.text;
        assert_eq!(text.lines().count(), 3);
        assert!(text.starts_with("Use Kanivet MCP read-only."));
        assert!(
            text.ends_with(
                "\nCluster: demo-west\nResource: Pod/shop/checkout-api-756bc8fc45-qw6vz"
            ),
            "{text}"
        );
        assert!(rt.find("space-review-preview").is_some());
        click(&mut rt, "dismiss-review");
        assert!(rt.state.panel.first.text.is_empty());
        assert!(rt.find("copy-review").is_none());
        assert_eq!(rt.state.operation_id, 0);
    }
    #[test]
    fn tab_creation_uses_selected_space_and_machine_and_keeps_agents_local_to_that_choice() {
        let mut rt = setup("pods");
        click(&mut rt, "spaces");
        rt.update(|s, _| {
            s.panel.data = json!({"machines":[{"name":"server","state":"online"}],"terminals":[
                {"space":"Fixture", "spaceId":"local-group", "address":"t1", "title":"Main", "cwd":"/work"},
                {"space":"Fixture", "spaceId":"remote-group", "machine":"server", "address":"server/t2", "title":"Build", "cwd":"/remote", "status":"working"}
            ]});
        });
        settle(&mut rt);
        input(&mut rt, "space-cwd", "/local");
        click(&mut rt, "space-machine");
        click(&mut rt, "space-host-server");
        assert_eq!(rt.state.panel.space.machine, "server");
        assert!(rt.state.panel.doc.text.is_empty());
        click(&mut rt, "space-machine");
        click(&mut rt, "space-local");
        assert!(rt.state.panel.space.machine.is_empty());
        input(&mut rt, "panel-filter", "WORKING");
        assert!(rt.find("attach-t1").is_none());
        assert!(rt.find("attach-server/t2").is_some());
        click(&mut rt, "space-add-server/t2");
        assert_eq!(rt.state.panel.space.group, "remote-group");
        assert_eq!(rt.state.panel.space.machine, "server");
        assert_eq!(rt.state.panel.doc.text, "/remote");
        rt.update(|s, _| {
            s.panel.space.programs = json!({"programs":[{"id":"codex","name":"Codex"}]});
            s.panel.space.chooser = true;
        });
        settle(&mut rt);
        click(&mut rt, "space-agent-codex");
        assert_eq!(rt.state.panel.space.program, "codex");
        click(&mut rt, "space-recovery");
        assert!(rt.state.panel.space.recovery_off);
        click(&mut rt, "cancel-space-tab");
        assert!(rt.state.panel.space.machine.is_empty() && rt.state.panel.doc.text.is_empty());
        assert!(rt.state.panel.space.program.is_empty() && rt.state.panel.space.programs.is_null());
        click(&mut rt, "space-rename-server/t2");
        assert_eq!(rt.state.panel.space.title.text, "Build");
        click(&mut rt, "space-cancel-title");
        assert!(rt.state.panel.space.rename.is_none());
        input(&mut rt, "space-name", "Example");
        click(&mut rt, "new-space");
        assert!(rt.state.panel.error.contains("Offline demo"));
        assert!(rt.state.panel.console.is_none());
    }
}
