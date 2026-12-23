//! Native Ask drawer. The CLI runner receives only explicitly submitted text and
//! identifiers, never resource YAML or a live Kanivet MCP session.
use super::*;
use actions::chat_proposals::{Draft, draft_error};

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

static SELECT: Icon = Icon {
    name: "ask-select",
    view: 16.,
    body: r#"<path d="M4.6 6.1 8 2.7l3.4 3.4M4.6 9.9 8 13.3l3.4-3.4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static DISCLOSURE: Icon = Icon {
    name: "ask-disclosure",
    view: 10.,
    body: r#"<path d="M0 1 7 5 0 9Z" fill="currentColor"/>"#,
};
static EXPANDED: Icon = Icon {
    name: "ask-expanded",
    view: 10.,
    body: r#"<path d="M0 2 8 2 4 9Z" fill="currentColor"/>"#,
};

pub(super) fn surface(node: El, p: P) -> El {
    node.radius(12.)
        .fill(p.win)
        .box_shadow(rune::Shadow {
            y: 30.,
            blur: 80.,
            spread: -20.,
            color: Color::BLACK.alpha(if p.dark { 0.8 } else { 0.45 }),
            ..Default::default()
        })
        .box_shadow(hairline(p, if p.dark { 0.12 } else { 0.18 }))
}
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
    .box_shadow(tab_shadow(true, p))
    .child(pic(&i::AI, if size > 30. { 22. } else { 16. }, WHITE))
}

fn fresh(f: &mut Panel) {
    f.code = Default::default();
    f.diagnosis = false;
    f.diagnosis_fix = false;
    f.fix_mode = None;
    f.chat_expanded.clear();
    f.proposal_draft = None;
    f.proposals = Default::default();
    f.focus.clear();
    f.chat_rename.clear();
    f.chat_delete.clear();
    f.chat_preview = false;
    f.chat_hide_cluster = false;
    f.log_attachment = Value::Null;
    f.network_attachment = Value::Null;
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
    let show_cluster = !f.history
        && (f.fix_mode.is_some()
            || !f.focus.is_empty()
            || !f.chat_hide_cluster
            || !f.target.is_null()
            || !f.log_attachment.is_null()
            || !f.network_attachment.is_null());
    if show_cluster {
        titles = titles.child(
            label(&f.cluster, 12., 400., p.sub)
                .h(18.)
                .help(f.cluster.clone()),
        );
    }
    let mut header = row()
        .w_full()
        .h(if show_cluster { 60.25 } else { 50. })
        .pl(14.)
        .pr(12.)
        .gap(10.)
        .pt(2.)
        .center_y()
        .fill(p.bar)
        .child(tile(28., p))
        .child(titles);
    if diagnosis::available(f) {
        header = header
            .child(tool("open-diagnosis", "Open diagnosis", &i::AI, p).on_press(diagnosis::open));
    }
    header
        .child(
            tool("history-chats", "Past chats", &HISTORY, p)
                .w(28.)
                .fill(if f.history { p.ctrl } else { CLEAR })
                .on_press(|s: &mut Workspace| {
                    if s.panel.pending.is_none() {
                        s.panel.code = Default::default();
                        s.panel.history = !s.panel.history;
                        s.panel.error.clear();
                        s.panel.chat_rename.clear();
                        s.panel.chat_delete.clear();
                    }
                }),
        )
        .child(
            tool("new-chat", "New chat", &i::PLUS, p)
                .w(28.)
                .on_press(|s: &mut Workspace| {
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
    let mut bar = row()
        .w_full()
        .h(36.)
        .px(12.)
        .pb(2.)
        .gap(4.)
        .center_y()
        .fill(p.bar);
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
                .box_shadow(hairline(p, 0.14))
                .px(5.)
                .fill(p.card)
                .help(help)
                .child(space())
                .child(
                    el().size(16., 16.)
                        .radius(4.)
                        .fill(p.blue)
                        .center()
                        .child(pic(&SELECT, 14., WHITE)),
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
            .role("checkbox")
            .key("chat-mcp-unavailable")
            .label("Live cluster tools (read-only MCP) unavailable")
            .disabled(true)
            .help("Built-in chat has no live cluster tools. Review the attachments before sending.")
            .child(el().size(13., 13.).radius(3.).border(1., p.dim))
            .child(label(
                "Live cluster tools (read-only MCP)",
                11.,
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

#[path = "diagnosis.rs"]
pub(super) mod diagnosis;
#[path = "chat_evidence.rs"]
mod evidence;
#[path = "chat_inline.rs"]
mod inline;
#[path = "chat_steps.rs"]
mod steps;
fn thread(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let chat = &f.data["chat"];
    if f.focus.is_empty() {
        let mut note = col().w_full();
        for line in [
            "The local CLI may send context to your provider. Cluster",
            "tools are off. Selected evidence is included in the",
            "prompt when you send. Chats are stored locally.",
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
        let content = match val(message, "role") {
            "user" => steps::user(f, message, idx, p),
            "assistant" => {
                let turn = col()
                    .w_full()
                    .gap(6.)
                    .child(steps::render(f, message, idx, p));
                evidence::render(s, turn, message, idx, p)
            }
            _ => continue,
        };
        transcript = transcript.child(content);
    }
    fill()
        .scroll(ScrollSpec { stick_bottom: true })
        .child(transcript)
}

fn attachment(title: &str, width: f32, resource: bool, p: P) -> El {
    let mut node = row()
        .h(20.)
        .max_w(width)
        .center_y()
        .gap(4.)
        .pl(7.)
        .pr(4.)
        .radius(6.)
        .fill(p.card)
        .box_shadow(rune::Shadow {
            y: 1.,
            blur: 2.,
            color: Color::BLACK.alpha(if p.dark { 0.4 } else { 0.12 }),
            ..Default::default()
        })
        .box_shadow(hairline(p, 0.08));
    let name = if resource && let Some((kind, name)) = title.split_once(' ') {
        node = node.child(label(kind, 11., 600., p.sub).max_w(width * 0.46));
        name
    } else {
        title
    };
    node.child(label(name, 11., 400., p.fg).help(title.to_owned()))
}

fn chip(key: &str, title: &str, width: f32, p: P) -> El {
    let cluster = key == "detach-cluster";
    let log = key == "detach-log";
    let network = key == "detach-path";
    attachment(title, width, !cluster && !log && !network, p).child(
        area(key, &format!("Remove {title}"), p)
            .size(14., 14.)
            .center()
            .child(pic(&i::X, 10., p.dim))
            .on_press(move |s: &mut Workspace| {
                if cluster {
                    s.panel.chat_hide_cluster = true
                } else if log {
                    s.panel.log_attachment = Value::Null
                } else if network {
                    s.panel.network_attachment = Value::Null
                } else {
                    if let Some(draft) = &mut s.panel.proposal_draft {
                        draft.detached = true;
                    }
                    s.panel.target = Value::Null
                }
                if s.panel.chat_hide_cluster
                    && s.panel.target.is_null()
                    && s.panel.log_attachment.is_null()
                    && s.panel.network_attachment.is_null()
                {
                    s.panel.chat_preview = false
                }
            }),
    )
}

fn attachment_review(f: &Panel, p: P, fix: bool) -> El {
    let title = if fix {
        format!("Review attachments · {}", f.cluster)
    } else {
        "Review context before sending".to_owned()
    };
    let ink = if fix { p.fg } else { p.sub };
    let key = if fix { "fix-review" } else { "review-context" };
    let mut detail = col().w_full().child(
        area(key, &title, p)
            .w_full()
            .h(17.25)
            .child(pic(
                if f.chat_preview {
                    &EXPANDED
                } else {
                    &DISCLOSURE
                },
                10.,
                ink,
            ))
            .child(label(title, 11.5, 400., ink))
            .on_press(|s: &mut Workspace| s.panel.chat_preview = !s.panel.chat_preview),
    );
    if !f.chat_preview {
        return detail;
    }
    let expanded = f.chat_expanded.contains("attachments");
    let caption = if expanded {
        "Hide attachment preview"
    } else if !f.network_attachment.is_null() {
        "Preview path attachment"
    } else {
        "Preview redacted attachments"
    };
    detail = detail.child(
        row().w_full().h(24.).child(
            area("preview-attachments", caption, p)
                .center()
                .h(24.)
                .px(9.)
                .fill(p.card)
                .box_shadow(hairline(p, 0.14))
                .child(label(caption, 11.5, 500., p.fg))
                .on_press(|s: &mut Workspace| {
                    let set = &mut s.panel.chat_expanded;
                    if !set.remove("attachments") {
                        set.insert("attachments".into());
                    }
                }),
        ),
    );
    let line = |t: String| {
        text(t)
            .wrap()
            .w_full()
            .font(TextStyle::new(11.5, 400.).lh(17.25))
            .color(p.sub)
    };
    detail = detail.child(line("Preview shows the attachments in this draft without contacting a model. Removing a chip leaves your message unchanged.".into()));
    let mut contents = Vec::new();
    if !f.chat_hide_cluster {
        detail = detail.child(line(f.cluster.clone()));
        contents.push(format!("Cluster  {}", f.cluster));
    }
    if !f.target.is_null() {
        detail = detail.child(line(format!(
            "{} · only the resource identifiers are included. Resource YAML is excluded.",
            f.chat_resource()
        )));
        contents.push(format!("Resource  {}", f.chat_resource()));
        let api = val(&f.target, "apiVersion");
        if !api.is_empty() {
            contents.push(format!("API version  {api}"));
        }
    }
    let evidence = if f.network_attachment.is_null() {
        &f.log_attachment
    } else {
        &f.network_attachment
    };
    if let Some(body) = evidence["text"].as_str() {
        detail = detail.child(line(val(evidence, "label").to_owned()));
        contents.push(body.to_owned());
    }
    if expanded || !f.log_attachment.is_null() || !f.network_attachment.is_null() {
        let preview = if expanded {
            contents.join("\n")
        } else {
            val(evidence, "text").to_owned()
        };
        let mut block = col()
            .w_full()
            .max_h(112.)
            .scroll(ScrollSpec::default())
            .child(mono(preview, 11., 400., p.fg).wrap().selectable(true));
        block = block.key(if !f.network_attachment.is_null() {
            "network-path-preview"
        } else if f.log_attachment.is_null() {
            "attachment-preview"
        } else {
            "redacted-log-preview"
        });
        detail = detail.child(block)
    }
    detail
}

fn cancel_fix(s: &mut Workspace) {
    if s.panel.pending.is_none() && (!s.panel.diagnosis_fix || !diagnosis::resume(s)) {
        fresh(&mut s.panel);
        // Cancelling the resource-specific Fix returns to an unseeded
        // composer. Only an explicit New chat starts with current context.
        s.panel.chat_hide_cluster = true;
    }
}

fn composer(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let new = f.focus.is_empty();
    let running = f.data["chat"]["running"] == true;
    let mut composer = col().w_full().px(10.).pt(8.).pb(10.).gap(6.);
    let invalid = draft_error(s);
    if let Some(draft) = &f.proposal_draft {
        let busy = f.pending.is_some();
        let reset = area("proposal-reset", "Reset question", p)
            .h(24.)
            .px(8.)
            .center()
            .child(label("Reset question", 11.5, 500., p.sub))
            .disabled(busy || !draft.same_target(s) || f.first.text == draft.question())
            .on_press(|s: &mut Workspace| {
                if s.panel.pending.is_none()
                    && let Some(draft) = &s.panel.proposal_draft
                    && draft.same_target(s)
                {
                    s.panel.first = TextEdit::new(draft.question());
                    s.panel.error.clear();
                }
            });
        let cancel = area("proposal-cancel", "Cancel proposal draft", p)
            .h(24.)
            .px(8.)
            .center()
            .child(label("Cancel", 11.5, 500., p.sub))
            .disabled(busy)
            .on_press(|s: &mut Workspace| {
                if s.panel.proposal_draft.is_some() {
                    cancel_fix(s);
                }
            });
        composer = composer.child(
            row()
                .w_full()
                .center_y()
                .gap(6.)
                .child(label("Propose cluster change", 12.5, 600., p.fg))
                .child(space())
                .child(reset)
                .child(cancel),
        );
        if let Some(error) = invalid {
            composer = composer.child(
                text(error)
                    .key("proposal-invalid")
                    .wrap()
                    .w_full()
                    .font(TextStyle::new(11.5, 400.).lh(17.))
                    .color(p.red),
            );
        }
    }
    if new
        && (!f.chat_hide_cluster
            || !f.target.is_null()
            || !f.log_attachment.is_null()
            || !f.network_attachment.is_null())
    {
        let mut chips = row().w_full().center_y().h(20.).gap(5.).px(17.);
        if !f.chat_hide_cluster {
            chips = chips.child(chip("detach-cluster", &f.cluster, 134., p))
        }
        if !f.target.is_null() {
            chips = chips.child(chip(
                "detach",
                &f.chat_resource(),
                if f.log_attachment.is_null() {
                    260.
                } else {
                    165.
                },
                p,
            ))
        }
        if let Some(title) = f.network_attachment["label"].as_str() {
            chips = chips.child(chip("detach-path", title, 240., p))
        }
        if let Some(title) = f.log_attachment["label"].as_str() {
            chips = chips.child(chip(
                "detach-log",
                title,
                if f.target.is_null() { 240. } else { 110. },
                p,
            ))
        }
        composer = composer
            .child(el().h(0.))
            .child(chips)
            .child(attachment_review(f, p, false));
    }
    let hint = if f.diagnosis {
        "Ask a follow-up…"
    } else if new {
        "Ask about this cluster…"
    } else {
        "Reply, ask a follow-up or steer the agent…"
    };
    let field = text_input(&f.first, TextStyle::new(13., 400.).lh(19.))
        .key("question")
        .label("Message the agent")
        .on_mount_any(|tx| tx.focus("question", false))
        .on_focus_change(|s: &mut Workspace, focused, _: &mut rune::Tx| {
            if s.panel.page == Chat {
                if focused {
                    s.panel.chat_expanded.insert("composer-focus".into());
                } else {
                    s.panel.chat_expanded.remove("composer-focus");
                }
            }
        })
        .placeholder(hint, p.dim)
        .w_full()
        .return_inserts_newline(true)
        .color(p.fg)
        .on_edit(|s: &mut Workspace| &mut s.panel.first)
        .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
            if e.key == Key::Enter && !e.mods.shift {
                if s.panel.data["chat"]["running"] != true && draft_error(s).is_none() {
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
        .disabled(invalid.is_some() || f.first.text.trim().is_empty())
        .opacity(if invalid.is_some() || f.first.text.trim().is_empty() {
            0.45
        } else {
            1.
        })
        .on_press(|s: &mut Workspace| s.chat_request("send"))
    };
    let mut composer = composer.child(
        row()
            .w_full()
            .min_h(38.)
            .radius(10.)
            .fill(p.card)
            .box_shadow(tab_shadow(true, p))
            .box_shadow(hairline(p, 0.14))
            .box_shadow(rune::Shadow {
                spread: 3.,
                color: if f.chat_expanded.contains("composer-focus") {
                    rgb(if p.dark { 0xbf5af2 } else { 0xaf52de }).alpha(0.16)
                } else {
                    CLEAR
                },
                ..Default::default()
            })
            .pl(10.)
            .pr(6.)
            .py(6.)
            .gap(6.)
            .child(rune::auto_grow(field, 1, 8).min_w(0.).grow(1.))
            .child(col().w(26.).child(space()).child(send)),
    );
    if !f.diagnosis
        && let Some(status) = steps::running_line(&f.data["chat"], p)
    {
        composer = composer.child(status);
    }
    composer
}

fn fix_chooser(f: &Panel, p: P, mode: actions::FixMode) -> El {
    use actions::FixMode::{Code, Proposal};
    let small = |value: &str| {
        text(value.to_owned())
            .wrap()
            .w_full()
            .font(TextStyle::new(11.5, 400.).lh(16.675))
            .color(p.sub)
    };
    let mut body = col()
        .key("fix-chooser")
        .w_full()
        .padding(14.)
        .gap(10.)
        .child(
            label(format!("Fix: {}", f.name()), 14., 600., p.fg)
                .h(21.)
                .help(f.name().to_owned()),
        )
        .child(
            text(f.first.text.clone())
                .wrap()
                .w_full()
                .font(TextStyle::new(12.5, 400.).lh(18.125))
                .color(p.sub),
        )
        .child(
            row()
                .w_full()
                .pt(4.)
                .pl(15.)
                .gap(5.)
                .child(attachment(&f.cluster, 155., false, p))
                .child(attachment(&f.chat_resource(), 260., true, p)),
        )
        .child(attachment_review(f, p, true));

    let ctrl = if p.dark { rgb(0x353538) } else { p.ctrl };
    let mut tabs = row()
        .w(305.)
        .fill(ctrl)
        .padding(2.)
        .radius(7.)
        .gap(1.)
        .role("tablist");
    for (key, title, choice) in [
        ("fix-code", "Prepare code change", Code),
        ("fix-proposal", "Propose cluster change", Proposal),
    ] {
        let active = mode == choice;
        tabs = tabs.child(
            area(key, title, p)
                .role("tab")
                .px(10.)
                .h(22.)
                .center()
                .grow(1.)
                .box_shadow(tab_shadow(active, p))
                .fill(if active { p.card } else { CLEAR })
                .child(label(title, 12., 500., if active { p.fg } else { p.sub }))
                .on_press(move |s: &mut Workspace| s.panel.fix_mode = Some(choice)),
        );
    }
    body = body.child(tabs);
    let primary = |key: &str, title: &str| {
        area(key, title, p)
            .center()
            .px(9.)
            .h(24.)
            .fill(p.blue)
            .child(label(title, 11.5, 500., WHITE))
    };
    let submit = match mode {
        Code => {
            let selected = f.code.selected();
            let title = if f.code.locations.is_empty() {
                "Add folder…"
            } else {
                "Code locations"
            };
            let instructions = "Recommended for GitOps. Choose the folder that defines this resource in a manifest, Helm values, Kustomize or Terraform. Prepare a question for the agent, then review the draft before sending it.";
            let picker = area("fix-locations", "Code locations", p)
                .h(24.)
                .px(10.)
                .gap(5.)
                .child(pic(&i::PLUS, 15., p.sub))
                .child(label(title, 11.5, 500., p.sub))
                .help("Choose a saved code location or add a folder from a local Space")
                .on_press(Workspace::code_open);
            let mut locations = col().w_full().gap(8.).child(small(instructions)).child(
                row()
                    .w_full()
                    .center_y()
                    .pl(2.)
                    .h(26.)
                    .child(label("Code location", 11.5, 600., p.sub))
                    .child(space())
                    .child(picker),
            );
            if let Some(location) = selected {
                locations = locations.child(
                    col()
                        .w_full()
                        .gap(2.)
                        .padding(10.)
                        .radius(8.)
                        .fill(p.card)
                        .child(label(val(location, "name"), 13., 500., p.fg))
                        .child(
                            label(val(location, "path"), 11.5, 400., p.sub)
                                .help(val(location, "path").to_owned()),
                        ),
                );
            } else {
                locations = locations.child(
                    col()
                        .w_full()
                        .py(22.)
                        .child(center_line(
                            "No code location selected. Choose the local folder of the repo",
                            12.5,
                            400.,
                            18.75,
                            p.sub,
                        ))
                        .child(center_line(
                            "that deploys this resource.",
                            12.5,
                            400.,
                            18.75,
                            p.sub,
                        )),
                );
            }
            body = body.child(
                locations.child(
                    row()
                        .w_full()
                        .center_y()
                        .h(18.125)
                        .gap(6.)
                        .child(pic(&i::LOCK, 13., p.sub))
                        .child(label(
                            "Ask AI cannot edit files or create a branch.",
                            12.5,
                            400.,
                            p.fg,
                        )),
                ),
            );
            primary("fix-start", "Prepare draft")
                .disabled(selected.is_none())
                .opacity(if selected.is_some() { 1. } else { 0.45 })
                .help("Prepare an unsent code question")
                .on_press(Workspace::code_prepare)
        }
        Proposal => {
            let instructions = "Prefer the source repository for GitOps-managed objects. Direct changes may be reverted. The agent stays read-only. It proposes a patch for you to review in chat. You can edit the question before sending it. Dry-run and apply are unavailable in this build.";
            body = body.child(small(instructions));
            let draft = Draft::from_seed(f);
            primary("fix-draft", "Review proposal draft")
                .disabled(f.pending.is_some())
                .on_press(move |s: &mut Workspace| {
                    if s.panel.pending.is_some()
                        || s.panel.fix_mode != Some(Proposal)
                        || s.panel.first.text != draft.seed
                    {
                        return;
                    }
                    if !draft.same_target(s) {
                        s.panel.error =
                            "The target has changed. Reopen the fix from the resource.".into();
                        return;
                    }
                    let f = &mut s.panel;
                    f.fix_mode = None;
                    f.chat_preview = false;
                    f.first = TextEdit::new(draft.question());
                    f.proposal_draft = Some(draft.clone());
                    f.error.clear();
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
                area("fix-cancel", "Cancel", p)
                    .h(24.)
                    .px(9.)
                    .center()
                    .child(label("Cancel", 11.5, 500., p.sub))
                    .on_press(cancel_fix),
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
    if !s.mcp.open && s.panel.code.open() {
        return crate::view::external_mcp::code_view::render(s, p);
    }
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
        .child(composer(s, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::KeyEvent;
    use serde_json::json;

    #[test]
    fn cancelled_fix_has_no_cluster_attachment_and_ignores_blank_questions() {
        let mut rt = setup("detail");
        for key in [
            "more",
            "draft-fix",
            "fix-proposal",
            "fix-code",
            "fix-cancel",
        ] {
            click(&mut rt, key)
        }
        for key in ["detach-cluster", "detach", "review-context", "fix-chooser"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        assert!(rt.state.panel.chat_hide_cluster && rt.state.panel.target.is_null());
        let disabled = |rt: &rune::Runtime<Workspace>| {
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("send-chat") && e.disabled)
        };
        assert!(disabled(&rt));
        crate::tests::input(&mut rt, "question", "  ");
        assert!(disabled(&rt));
        crate::tests::input(&mut rt, "question", "example");
        assert!(!disabled(&rt));
        assert!(
            rt.state.panel.chat_hide_cluster
                && rt.state.panel.pending.is_none()
                && rt.state.desk.tx.is_none()
        );
        click(&mut rt, "new-chat");
        assert!(rt.find("detach-cluster").is_some() && disabled(&rt));
    }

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
        click(&mut rt, "preview-attachments");
        assert!(rt.find("attachment-preview").is_some());
        assert_eq!(rt.state.panel.first.text, question);
        assert!(rt.state.panel.pending.is_none());
        click(&mut rt, "preview-attachments");
        assert!(rt.find("attachment-preview").is_none());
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
    fn proposal_composer_reset_cancel_validation_and_stale_target() {
        let mut rt = setup("detail");
        click(&mut rt, "more");
        click(&mut rt, "draft-fix");
        click(&mut rt, "fix-proposal");
        let id = rt.state.operation_id;
        let original = rt.state.panel.target.clone();
        click(&mut rt, "fix-draft");
        let question = rt.state.panel.first.text.to_string();
        assert_eq!(question.matches("kanivet-patch").count(), 1);
        assert!(draft_error(&rt.state).is_none());
        crate::tests::input(&mut rt, "question", " Revise.");
        assert_ne!(rt.state.panel.first.text, question);
        click(&mut rt, "proposal-reset");
        assert_eq!(rt.state.panel.first.text, question);
        assert_eq!(rt.state.panel.target, original);
        rt.update(|s, _| {
            s.panel.first = TextEdit::new("é".repeat(16384));
            assert!(draft_error(s).is_none());
            s.panel.first = TextEdit::new("é".repeat(16385));
            assert!(draft_error(s).unwrap().contains("32 KiB"));
            s.panel.first = TextEdit::new("   ");
            assert!(draft_error(s).is_some());
            s.panel.first = TextEdit::new(&question);
            s.panel.target["uid"] = json!("replacement");
        });
        settle(&mut rt);
        assert!(rt.find("proposal-invalid").is_some());
        assert!(draft_error(&rt.state).unwrap().contains("target"));
        click(&mut rt, "proposal-cancel");
        assert!(rt.state.panel.proposal_draft.is_none());
        assert!(rt.state.panel.target.is_null() && rt.state.panel.first.text.is_empty());
        assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
        assert_eq!(rt.state.operation_id, id);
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
