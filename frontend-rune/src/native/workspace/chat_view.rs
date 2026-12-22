//! Native Ask drawer. The CLI runner receives only explicitly submitted text and
//! identifiers, never resource YAML or a live Kanivet MCP session.
use super::*;

static SEND: Icon = Icon {
    name: "ask-send",
    view: 16.,
    body: r#"<path d="M8 14V2M3 7l5-5 5 5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static HISTORY: Icon = Icon {
    name: "ask-history",
    view: 16.,
    body: r#"<path d="M2 3v4h4M2 7a6 6 0 1 1 1 5M8 5v3l2 2" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

fn gradient(node: El, p: P) -> El {
    let purple = rgb(if p.dark { 0xbf5af2 } else { 0xaf52de });
    node.linear_gradient(std::f32::consts::PI * 0.75, [(0., purple), (1., p.blue)])
}
fn tile(size: f32, p: P) -> El {
    gradient(
        el().size(size, size)
            .center()
            .radius(if size > 30. { 12. } else { 8. }),
        p,
    )
    .child(pic(&i::AI, if size > 30. { 22. } else { 16. }, WHITE))
}

fn fresh(f: &mut Panel) {
    f.fix_mode = None;
    f.chat_expanded.clear();
    f.chat_diff_key = None;
    f.chat_diff = Default::default();
    f.focus.clear();
    f.chat_rename.clear();
    f.chat_delete.clear();
    f.chat_preview = false;
    f.chat_hide_cluster = false;
    f.log_attachment = Value::Null;
    f.first = TextEdit::default();
    f.error.clear();
    f.data["chat"] = Value::Null;
    f.target = Value::Null;
    f.history = false;
}

pub(super) fn header(f: &Panel, p: P) -> El {
    let title = if f.history {
        "Chats"
    } else if f.fix_mode.is_some() {
        "Fix with AI"
    } else if f.focus.is_empty() {
        "Ask AI"
    } else {
        val(&f.data["chat"], "title")
    };
    let mut titles = col().min_w(0.).grow(1.).child(
        label(title, 13.5, 600., p.fg)
            .h(20.25)
            .help(title.to_owned()),
    );
    if !f.history {
        titles = titles.child(
            label(&f.cluster, 12., 400., p.sub)
                .h(18.)
                .help(f.cluster.clone()),
        );
    }
    row()
        .w_full()
        .h(if f.history { 50. } else { 60.25 })
        .px(14.)
        .gap(10.)
        .pt(2.)
        .center_y()
        .fill(p.bar)
        .child(tile(28., p))
        .child(titles)
        .child(
            tool("history-chats", "Past chats", &HISTORY, p)
                .fill(if f.history { p.ctrl } else { CLEAR })
                .on_press(|s: &mut Workspace| {
                    if s.panel.pending.is_none() {
                        s.panel.history = !s.panel.history;
                        s.panel.error.clear();
                        s.panel.chat_rename.clear();
                        s.panel.chat_delete.clear();
                    }
                }),
        )
        .child(
            tool("new-chat", "New chat", &i::PLUS, p).on_press(|s: &mut Workspace| {
                if s.panel.pending.is_none() {
                    fresh(&mut s.panel)
                }
            }),
        )
}

fn history(f: &Panel, p: P) -> El {
    let entries = list(&f.data, "chats");
    let mut rows = col().w_full().px(14.).py(12.);
    if entries.is_empty() {
        rows = rows.child(row().w_full().h(56.).center().child(label(
            "No chats yet.",
            13.,
            400.,
            p.sub,
        )));
    }
    for entry in entries {
        let id = val(entry, "id").to_owned();
        let rename = id.clone();
        let delete = id.clone();
        let title = val(entry, "title").to_owned();
        let mut item = row().w_full().h(52.).center_y().gap(4.);
        if f.chat_rename == id {
            item = item
                .child(
                    field(&f.second, "chat-title", "Chat title", p, 29.)
                        .fill(p.card)
                        .px(6.)
                        .on_edit(|s: &mut Workspace| &mut s.panel.second)
                        .on_key_preview(
                            |s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
                                match e.key {
                                    Key::Enter => s.chat_request("rename"),
                                    Key::Escape => s.panel.chat_rename.clear(),
                                    _ => return false,
                                }
                                true
                            },
                        ),
                )
                .child(
                    button("save-chat-title", "Save", p)
                        .on_press(|s: &mut Workspace| s.chat_request("rename")),
                )
                .child(
                    tool("cancel-chat-title", "Cancel", &i::X, p)
                        .on_press(|s: &mut Workspace| s.panel.chat_rename.clear()),
                );
        } else {
            let info = format!(
                "{} · {} · {}",
                val(entry, "agent"),
                val(entry, "source"),
                f.cluster
            );
            item = item
                .child(
                    area(format!("history-{id}"), &title, p)
                        .grow(1.)
                        .min_w(0.)
                        .px(8.)
                        .h(46.)
                        .fill(if id == f.focus { p.ctrl } else { CLEAR })
                        .child(
                            col()
                                .w_full()
                                .gap(4.)
                                .child(label(&title, 13., 500., p.fg).help(title.clone()))
                                .child(label(info, 11.5, 400., p.sub)),
                        )
                        .on_press(move |s: &mut Workspace| {
                            if s.panel.pending.is_none() {
                                fresh(&mut s.panel);
                                s.panel.focus = id.clone();
                                s.panel_load()
                            }
                        }),
                )
                .child(
                    tool(&format!("rename-{rename}"), "Rename", &i::GROUP_EDIT, p).on_press(
                        move |s: &mut Workspace| {
                            s.panel.chat_rename = rename.clone();
                            s.panel.second = TextEdit::new(&title);
                        },
                    ),
                );
            if entry["running"] != true {
                item = item.child(
                    tool(&format!("delete-{delete}"), "Delete", &i::BULK_DELETE, p).on_press(
                        move |s: &mut Workspace| {
                            s.panel.chat_delete = delete.clone();
                            s.panel.confirm = Some(Confirm::DeleteChat)
                        },
                    ),
                );
            }
        }
        rows = rows.child(item).child(hline(p));
    }
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(rows)
}

fn meta(f: &Panel, p: P) -> El {
    let mut bar = row().w_full().h(36.).px(12.).gap(4.).center_y().fill(p.bar);
    let chat = &f.data["chat"];
    if !f.focus.is_empty() {
        bar = bar
            .child(
                area("chat-access", "Review permissions", p)
                    .px(6.)
                    .gap(5.)
                    .h(22.)
                    .child(pic(
                        if f.chat_preview { &i::DOWN } else { &i::RIGHT },
                        11.,
                        p.sub,
                    ))
                    .child(label(val(chat, "agent"), 12., 600., p.fg))
                    .child(label("MCP off", 11.5, 400., p.sub))
                    .on_press(|s: &mut Workspace| s.panel.chat_preview = !s.panel.chat_preview),
            )
            .child(space());
        if chat["running"] != true {
            bar = bar.child(
                tool("delete-chat", "Delete chat", &i::BULK_DELETE, p)
                    .on_press(|s: &mut Workspace| s.panel.confirm = Some(Confirm::DeleteChat)),
            );
        }
        return bar;
    }
    let mut any = false;
    for a in list(&f.data, "agents")
        .iter()
        .filter(|a| a["available"] == true)
    {
        any = true;
        let id = val(a, "id").to_owned();
        let name = val(a, "name");
        let selected = id == f.agent;
        bar = bar.child(
            area(format!("agent-{id}"), name, p)
                .px(7.)
                .h(22.)
                .fill(if selected { p.blue } else { p.card })
                .child(label(name, 11.5, 500., if selected { WHITE } else { p.fg }))
                .on_press(move |s: &mut Workspace| {
                    s.panel.agent = id.clone();
                    s.panel.error.clear()
                }),
        );
    }
    if !any {
        let help =
            "An installed, signed-in Codex or Claude Code CLI is required to send a question.";
        bar = bar.child(
            area("chat-agent", "Agent", p)
                .size(37., 22.)
                .px(4.)
                .fill(p.card)
                .help(help)
                .child(space())
                .child(
                    el().size(16., 16.)
                        .radius(4.)
                        .fill(p.blue)
                        .center()
                        .child(pic(&i::DOWN, 12., WHITE)),
                )
                .on_press(move |s: &mut Workspace| s.panel.error = help.into()),
        );
    }
    bar.child(
        row()
            .h(20.)
            .center_y()
            .px(7.)
            .gap(4.)
            .radius(6.)
            .fill(p.ctrl)
            .help("Built-in chat has no live cluster tools. Review the attachments before sending.")
            .child(el().size(13., 13.).radius(3.).border(1., p.dim))
            .child(label(
                "Live cluster tools (read-only MCP)",
                11.5,
                400.,
                p.sub,
            )),
    )
}

fn center_line(t: &str, size: f32, weight: f32, h: f32, c: Color) -> El {
    row()
        .w_full()
        .center()
        .h(h)
        .child(label(t, size, weight, c))
}

#[path = "chat_evidence.rs"]
mod evidence;
fn thread(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let chat = &f.data["chat"];
    if f.focus.is_empty() {
        let mut note = col().w_full();
        for line in [
            "The local CLI may send context to your provider. Cluster",
            "tools are off. Your message, cluster and attachments",
            "can be shared. Chats are stored locally.",
        ] {
            note = note.child(center_line(line, 11.5, 400., 17.25, p.sub));
        }
        return fill().clip_rounded(0.).pt(4.).center().child(
            col()
                .w(340.)
                .gap(8.)
                .child(row().w_full().center().child(tile(44., p)))
                .child(center_line("Ask about this cluster", 15., 600., 22.5, p.fg))
                .child(note),
        );
    }
    let mut transcript = col().w_full().gap(12.).padding(14.);
    for (idx, message) in list(chat, "messages").iter().enumerate() {
        let user = message["role"] == "user";
        let mut turn = col()
            .w_full()
            .gap(5.)
            .padding(10.)
            .radius(10.)
            .fill(if user { p.card } else { p.win })
            .child(label(
                if user { "You" } else { val(chat, "agent") },
                12.,
                600.,
                p.sub,
            ));
        for chip in list(message, "context") {
            turn = turn.child(label(val(chip, "label"), 11.5, 500., p.sub))
        }
        let clean = evidence::clean(message);
        for field in ["text", "error", "status"] {
            let value = if field == "text" {
                &clean
            } else {
                val(message, field)
            };
            if value.is_empty() || (field == "status" && value == "done") {
                continue;
            }
            if !user && field == "text" {
                turn = turn.child(markdown::markdown(value, p));
                continue;
            }
            turn = turn.child(
                text(value.to_owned())
                    .wrap()
                    .w_full()
                    .font(TextStyle::new(13., 400.).lh(19.5))
                    .color(match field {
                        "error" => p.red,
                        "status" => p.sub,
                        _ => p.fg,
                    }),
            );
        }
        transcript = transcript.child(evidence::render(s, turn, message, idx, p))
    }
    fill()
        .scroll(ScrollSpec { stick_bottom: true })
        .child(transcript)
}

fn chip(key: &str, title: &str, width: f32, p: P) -> El {
    let cluster = key == "detach-cluster";
    let log = key == "detach-log";
    row()
        .h(20.)
        .max_w(width)
        .center_y()
        .gap(4.)
        .px(6.)
        .radius(6.)
        .fill(p.card)
        .box_shadow(tab_shadow(true, p))
        .child(label(title, 11.5, 400., p.fg).help(title.to_owned()))
        .child(
            area(key, &format!("Remove {title}"), p)
                .size(14., 14.)
                .center()
                .child(pic(&i::X, 10., p.dim))
                .on_press(move |s: &mut Workspace| {
                    if cluster {
                        s.panel.chat_hide_cluster = true
                    } else if log {
                        s.panel.log_attachment = Value::Null
                    } else {
                        s.panel.target = Value::Null
                    }
                    if s.panel.chat_hide_cluster
                        && s.panel.target.is_null()
                        && s.panel.log_attachment.is_null()
                    {
                        s.panel.chat_preview = false
                    }
                }),
        )
}

fn composer(f: &Panel, p: P) -> El {
    let new = f.focus.is_empty();
    let running = f.data["chat"]["running"] == true;
    let mut composer = col().w_full().px(10.).pt(8.).pb(10.).gap(6.);
    if new && (!f.chat_hide_cluster || !f.target.is_null() || !f.log_attachment.is_null()) {
        let mut chips = row().w_full().center_y().h(20.).gap(5.).px(17.);
        if !f.chat_hide_cluster {
            chips = chips.child(chip("detach-cluster", &f.cluster, 134., p))
        }
        if !f.target.is_null() {
            chips = chips.child(chip("detach", &f.chat_resource(), 260., p))
        }
        if let Some(title) = f.log_attachment["label"].as_str() {
            chips = chips.child(chip("detach-log", title, 240., p))
        }
        composer = composer.child(el().h(0.)).child(chips).child(
            area("review-context", "Review context before sending", p)
                .w_full()
                .h(17.25)
                .gap(2.)
                .child(pic(
                    if f.chat_preview { &i::DOWN } else { &i::RIGHT },
                    10.,
                    p.sub,
                ))
                .child(label("Review context before sending", 11.5, 400., p.sub))
                .on_press(|s: &mut Workspace| s.panel.chat_preview = !s.panel.chat_preview),
        );
        if f.chat_preview {
            let mut context = col().w_full().gap(4.).child(
                label(format!("Pinned cluster • {}", f.cluster), 11.5, 500., p.sub)
                    .help(f.cluster.clone()),
            );
            if !f.target.is_null() {
                context = context
                    .child(label(f.chat_resource(), 11.5, 500., p.fg).help(f.chat_resource()))
            }
            if let Some(text) = f.log_attachment["text"].as_str() {
                context = context.child(
                    col()
                        .w_full()
                        .max_h(112.)
                        .scroll(ScrollSpec::default())
                        .child(
                            mono(text, 11., 400., p.fg)
                                .key("redacted-log-preview")
                                .wrap()
                                .selectable(true),
                        ),
                );
            }
            composer = composer.child(context.child(label(
                "Resource YAML is excluded. Removing chips leaves the draft unchanged.",
                11.5,
                400.,
                p.sub,
            )))
        }
    }
    let hint = if new {
        "Ask about this cluster…"
    } else {
        "Reply, ask a follow-up or steer the agent…"
    };
    let field = text_input(&f.first, TextStyle::new(13., 400.).lh(19.))
        .key("question")
        .label("Message the agent")
        .placeholder(hint, p.dim)
        .w_full()
        .return_inserts_newline(true)
        .color(p.fg)
        .on_edit(|s: &mut Workspace| &mut s.panel.first)
        .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
            if e.key == Key::Enter && !e.mods.shift {
                if s.panel.data["chat"]["running"] != true {
                    s.chat_request("send")
                }
                return true;
            }
            false
        });
    let send = if running {
        area("cancel-chat", "Stop the agent", p)
            .size(26., 26.)
            .center()
            .radius(13.)
            .fill(p.red)
            .child(el().size(10., 10.).radius(2.).fill(WHITE))
            .on_press(|s: &mut Workspace| s.chat_request("cancel"))
    } else {
        gradient(
            area("send-chat", "Send", p)
                .size(26., 26.)
                .center()
                .radius(13.),
            p,
        )
        .child(pic(&SEND, 16., WHITE))
        .on_press(|s: &mut Workspace| s.chat_request("send"))
    };
    composer.child(
        row()
            .w_full()
            .min_h(38.)
            .radius(10.)
            .fill(p.card)
            .box_shadow(tab_shadow(true, p))
            .pl(10.)
            .pr(6.)
            .py(6.)
            .gap(6.)
            .child(rune::auto_grow(field, 1, 8).min_w(0.).grow(1.))
            .child(col().w(26.).child(space()).child(send)),
    )
}

fn fix_chooser(f: &Panel, p: P, mode: actions::FixMode) -> El {
    use actions::FixMode::{Code, Proposal};
    let small = |value: String| {
        text(value)
            .wrap()
            .w_full()
            .font(TextStyle::new(12., 400.).lh(17.))
            .color(p.sub)
    };
    let chip = |title: String| {
        label(title.clone(), 11., 500., p.fg)
            .h(22.)
            .px(7.)
            .fill(p.ctrl)
            .radius(6.)
            .help(title)
    };
    let mut body = col()
        .key("fix-chooser")
        .w_full()
        .padding(14.)
        .gap(11.)
        .child(label(format!("Fix: {}", f.name()), 13., 600., p.fg))
        .child(small(f.first.text.clone()))
        .child(
            row()
                .w_full()
                .gap(6.)
                .child(chip(f.cluster.clone()))
                .child(chip(f.chat_resource())),
        )
        .child(
            area("fix-review", "Review attachments", p)
                .w_full()
                .h(20.)
                .gap(5.)
                .child(pic(
                    if f.chat_preview { &i::DOWN } else { &i::RIGHT },
                    10.,
                    p.sub,
                ))
                .child(label(
                    format!("Review attachments · {}", f.cluster),
                    11.5,
                    500.,
                    p.sub,
                ))
                .on_press(|s: &mut Workspace| s.panel.chat_preview = !s.panel.chat_preview),
        );
    if f.chat_preview {
        body = body.child(small(format!(
            "Cluster  {}\nResource  {}\nOnly identifiers are attached. Resource YAML is excluded.",
            f.cluster,
            f.chat_resource()
        )));
    }
    let mut tabs = row().w(310.).fill(p.ctrl).padding(2.).radius(7.).gap(2.);
    for (key, title, choice) in [
        ("fix-code", "Prepare code change", Code),
        ("fix-proposal", "Propose cluster change", Proposal),
    ] {
        tabs = tabs.child(
            area(key, title, p)
                .role("tab")
                .px(10.)
                .h(26.)
                .fill(if mode == choice { p.card } else { CLEAR })
                .child(label(
                    title,
                    12.,
                    500.,
                    if mode == choice { p.fg } else { p.sub },
                ))
                .on_press(move |s: &mut Workspace| s.panel.fix_mode = Some(choice)),
        );
    }
    body = body.child(tabs);
    let submit = match mode {
        Code => {
            let info = "Recommended for GitOps. Changes belong in the repository that defines this resource.";
            let warning = "This build cannot open a repository or start a code fix. You can prepare a cluster proposal for review instead.";
            body = body
                .child(small(info.into()))
                .child(label("Code location", 12., 600., p.sub))
                .child(small(warning.into()));
            primary("fix-start", "Start code fix", p, false)
                .disabled(true)
                .opacity(0.45)
        }
        Proposal => {
            let warning = "Prepare a question for the agent to review. This opens an unsent draft. This build cannot dry-run or apply an agent's patch.";
            body = body.child(small(warning.into()));
            primary("fix-draft", "Review proposal draft", p, false).on_press(|s: &mut Workspace| {
                let f = &mut s.panel;
                if f.fix_mode == Some(Proposal) {
                    f.fix_mode = None;
                    f.chat_preview = false;
                    let proposal = "Propose the change for the live cluster as a kanivet-patch block so I can review a dry-run diff and approve it.";
                    f.first = TextEdit::new(format!("{}\n\n{proposal}", f.first.text));
                }
            })
        }
    };
    body = body.child(
        row()
            .w_full()
            .gap(6.)
            .center_y()
            .child(space())
            .child(
                button("fix-cancel", "Cancel", p).on_press(|s: &mut Workspace| fresh(&mut s.panel)),
            )
            .child(submit),
    );
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}

pub(super) fn body(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    if f.history {
        return history(f, p).fill(p.bg);
    }
    let mut out = fill().min_w(0.).child(meta(f, p)).child(hline(p));
    if !f.focus.is_empty() && f.chat_preview {
        for permission in list(&f.data["chat"], "permissions")
            .iter()
            .filter_map(Value::as_str)
        {
            out = out.child(
                label(permission, 11.5, 400., p.sub)
                    .px(12.)
                    .h(18.)
                    .help(permission.to_owned()),
            );
        }
    }
    if let Some(mode) = f.fix_mode {
        return out.child(fix_chooser(f, p, mode).fill(p.bg));
    }
    out.child(thread(s, p))
        .child(hline(p))
        .child(composer(f, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::KeyEvent;
    use serde_json::json;

    #[test]
    fn ask_prepares_a_reviewable_draft_and_detaches_identifiers_individually() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        let question = rt.state.panel.first.text.to_string();
        assert_eq!(
            question,
            "Tell me about Pod shop/checkout-api-756bc8fc45-qw6vz: is it healthy, and is anything worth my attention?"
        );
        assert!(rt.state.panel.pending.is_none());
        click(&mut rt, "review-context");
        assert!(rt.state.panel.chat_preview);
        click(&mut rt, "detach");
        assert!(rt.state.panel.target.is_null());
        assert_eq!(rt.state.panel.first.text, question);
        click(&mut rt, "detach-cluster");
        assert!(rt.state.panel.chat_hide_cluster);
        assert!(rt.find("review-context").is_none());
        assert_eq!(rt.state.panel.cluster, "demo-west");
        click(&mut rt, "history-chats");
        assert!(rt.state.panel.history && rt.find("question").is_none());
        click(&mut rt, "history-chats");
        assert_eq!(rt.state.panel.first.text, question);
        click(&mut rt, "new-chat");
        assert!(rt.state.panel.first.text.is_empty());
        assert!(rt.find("detach-cluster").is_some());
    }

    #[test]
    fn shift_enter_adds_a_line_and_enter_validates_before_sending() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        click(&mut rt, "question");
        let mut shifted = KeyEvent::from(Key::Enter);
        shifted.mods.shift = true;
        rt.key(shifted);
        settle(&mut rt);
        assert!(rt.state.panel.first.text.contains('\n'));
        assert!(rt.state.panel.error.is_empty());
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert!(rt.state.panel.error.contains("agent"));
        assert!(rt.state.panel.pending.is_none());
    }

    #[test]
    fn history_rename_and_delete_keep_the_current_draft() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        let question = rt.state.panel.first.text.to_string();
        rt.update(|s, _| {
            s.panel.pending = Some((1, actions::Stage::Read));
            s.panel_response(
                1,
                Ok(
                    json!({"agents":[{"id":"codex","name":"Codex","available":true}],
                "chats":[{"id":"first","title":"Old title"}],"chat":null}),
                ),
            );
        });
        settle(&mut rt);
        click(&mut rt, "agent-codex");
        click(&mut rt, "history-chats");
        click(&mut rt, "rename-first");
        assert_eq!(rt.state.panel.second.text, "Old title");
        rt.update(|s,_|{
            s.panel.pending=Some((2,actions::Stage::Conversation));
            s.panel_response(2,Ok(json!({"chats":[{"id":"first","title":"Renamed"}],"chat":{"id":"first","title":"Renamed"}})));
        });
        settle(&mut rt);
        assert_eq!(rt.state.panel.data["chats"][0]["title"], "Renamed");
        assert!(rt.state.panel.focus.is_empty());
        click(&mut rt, "delete-first");
        assert!(rt.state.panel.confirm == Some(Confirm::DeleteChat));
        rt.update(|s, _| {
            s.panel.confirm = None;
            s.panel.pending = Some((3, actions::Stage::Conversation));
            s.panel_response(3, Ok(json!({"chats":[],"chat":null})));
        });
        settle(&mut rt);
        click(&mut rt, "history-chats");
        assert_eq!(rt.state.panel.first.text, question);
        assert_eq!(rt.state.panel.agent, "codex");
        assert!(rt.find("detach").is_some());
    }
}
