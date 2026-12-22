use super::*;

fn heading(t: impl Into<String>, p: P) -> El {
    label(t, 12., 600., p.sub).h(18.)
}
fn wrap(t: impl Into<String>, c: Color) -> El {
    text(t.into())
        .wrap()
        .w_full()
        .font(TextStyle::new(12.5, 400.).lh(18.))
        .color(c)
}
fn minimise(s: &mut Workspace) {
    s.panel.diagnosis = false;
}

fn action_bar(s: &Workspace, l: Option<Link>, p: P) -> El {
    let mut bar = row().w_full().gap(7.).center_y();
    if let Some(l) = l {
        for (key, t, a) in [
            ("diagnosis-logs", "Open logs", Action::Logs),
            ("diagnosis-topology", "Show topology", Action::Topology),
            ("diagnosis-fix", "Fix with AI", Action::Fix),
        ] {
            if matches!(a, Action::Logs) && log_kind(&l).is_none() {
                continue;
            }
            bar = bar.child(
                button(key, t, p)
                    .disabled(!ready(s))
                    .on_press(move |s: &mut Workspace| handoff(s, a)),
            );
        }
    }
    bar.child(space())
        .child(button("diagnosis-continue", "Continue in chat   ⌘J", p).on_press(minimise))
}

fn tool_label(t: &str, e: &Value) -> String {
    let input = args(e);
    let name = val(&input, "name");
    let ns = val(&input, "namespace");
    let target = if !name.is_empty() {
        format!(
            " {} {}{}{}",
            val(&input, "kind"),
            ns,
            if ns.is_empty() { "" } else { "/" },
            name
        )
    } else if !ns.is_empty() {
        format!(" in {ns}")
    } else {
        String::new()
    };
    let title = match t.trim_start_matches("mcp__kanivet__") {
        "get_incidents" => "Checking incidents",
        "get_issues" => "Checking issues",
        "diagnose" => "Diagnosing",
        "get_logs" | "get_workload_logs" => "Reading logs of",
        "get_events" => "Reading events",
        "get_resource" => "Reading",
        "list_resources" => "Listing resources",
        "search" => "Searching",
        "get_node_load" => "Checking node load",
        "query_prometheus" => "Querying Prometheus",
        "get_argo_app" => "Checking Argo CD",
        "get_metrics" | "top_resources" => "Checking usage",
        "audit" => "Running the audit",
        "get_changes" => "Looking at recent changes",
        "get_topology" | "get_related" => "Mapping dependencies",
        "check_network_path" => "Checking the network path",
        "who_can" | "subject_permissions" => "Checking permissions",
        "list_certificates" => "Checking certificates",
        "Read" => "Reading a file",
        "Edit" | "MultiEdit" => "Editing a file",
        "Write" => "Writing a file",
        "Glob" => "Finding files",
        "Grep" => "Searching code",
        other => return other.replace('_', " "),
    };
    format!("{title}{target}")
}

fn timeline(f: &Panel, m: &Value, refs: &[Value], running: bool, p: P) -> El {
    let start = inventory::timestamp(val(m, "time"));
    let now = time::OffsetDateTime::now_utc();
    let end = if running {
        now.unix_timestamp()
    } else {
        inventory::timestamp(val(&f.data["chat"], "updated"))
    };
    let elapsed = if start > 0 {
        end.saturating_sub(start).max(0)
    } else {
        0
    };
    let title = if running { "Working" } else { "Steps" };
    let mut left = col()
        .min_w(0.)
        .gap(7.)
        .child(heading(format!("{title} · {elapsed}s"), p));
    let calls = evidence::activity(m);
    let mut timeline = col()
        .key("diagnosis-timeline")
        .label("What the agent did")
        .role("list")
        .w_full()
        .gap(6.);
    if calls.is_empty() && running {
        timeline = timeline.child(label("Thinking…", 12., 500., p.blue));
    }
    let events = list(m, "events")
        .iter()
        .filter(|x| matches!(val(x, "type"), "tool" | "error"));
    for (i, ((tool, state, ms), e)) in calls.into_iter().zip(events).enumerate() {
        let ink = match state {
            "Failed" => p.red,
            "Running" => p.blue,
            "Done" => p.green,
            _ => p.dim,
        };
        let running = state == "Running";
        let duration = ms.or_else(|| {
            if running {
                e["time"]
                    .as_i64()
                    .map(|t| (now.unix_timestamp() * 1000).saturating_sub(t))
            } else {
                None
            }
        });
        let dur = match duration {
            Some(n) if n >= 1000 => format!("{:.1}s", n as f64 / 1000.),
            Some(n) if n > 0 => format!("{n}ms"),
            _ => String::new(),
        };
        let mut title = if e["type"] == "error" {
            tool.to_owned()
        } else {
            tool_label(tool, e)
        };
        if running {
            title.push('…')
        }
        timeline = timeline.child(
            row()
                .w_full()
                .gap(8.)
                .center_y()
                .key(format!("diagnosis-step-{i}"))
                .label(format!("{title} · {state} {dur}"))
                .child(dot(9., ink))
                .child(label(&title, 12., 400., p.fg).grow(1.).help(title))
                .child(label(dur, 11., 400., p.sub)),
        );
    }
    left = left.child(timeline);
    if !refs.is_empty() {
        left = left.child(heading("Resources", p));
    }
    for (i, r) in refs.iter().enumerate() {
        left = left.child(
            evidence::reference(f, &format!("diagnosis-ref-{i}"), r, p)
                .w_full()
                .h(30.)
                .px(9.)
                .radius(8.)
                .fill(p.card),
        );
    }
    left
}

fn answer(s: &Workspace, m: &Value, idx: usize, running: bool, p: P) -> El {
    let f = &s.panel;
    let mut node = col().min_w(0.).gap(7.);
    let chunks = list(m, "events")
        .iter()
        .filter(|e| e["type"] == "text")
        .map(|e| val(e, "text"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let body = if chunks.is_empty() {
        evidence::clean(m)
    } else {
        evidence::clean_body(m, chunks)
    };
    let mut show = true;
    if m["findings"].is_object() && !running {
        node = node.child(evidence::finding(f, idx, &m["findings"], p));
        let id = format!("diagnosis-report-{}", val(m, "id"));
        show = f.chat_expanded.contains(&id);
        node = node.child(
            area("diagnosis-full", "Full answer", p)
                .w_full()
                .h(24.)
                .gap(5.)
                .child(pic(if show { &i::DOWN } else { &i::RIGHT }, 11., p.sub))
                .child(label("Full answer", 12., 500., p.sub))
                .on_press(move |s: &mut Workspace| {
                    let set = &mut s.panel.chat_expanded;
                    if !set.remove(&id) {
                        set.insert(id.clone());
                    }
                }),
        );
    }
    if show && !body.trim().is_empty() {
        node = node.child(markdown::markdown(&body, p).key("diagnosis-answer"))
    } else if running {
        for width in [245., 190., 225.] {
            node = node.child(el().size(width, 12.).radius(4.).fill(p.ctrl))
        }
    } else if m["status"] == "done" && m["findings"]["summary"].is_null() && body.is_empty() {
        node = node.child(label("No answer.", 12., 400., p.sub))
    }
    for (i, v) in list(m, "proposals").iter().enumerate() {
        node = node.child(evidence::proposal(s, idx, i, v, p))
    }
    if !val(m, "error").is_empty() {
        node = node.child(wrap(val(m, "error"), p.red))
    }
    node
}

pub(in crate::view::panels) fn render(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let width = (w - 32.).min(860.);
    let height = h * 0.78;
    let f = &s.panel;
    let c = &f.data["chat"];
    let Some((idx, q, m)) = current(c) else {
        return super::super::body(s, p);
    };
    let running = c["running"] == true || m.is_some_and(|m| m["status"] == "running");
    let question = val(q, "text");
    let mut head = col().grow(1.).min_w(0.).gap(6.).child(
        label(
            if question.is_empty() {
                "Starting…"
            } else {
                question
            },
            16.,
            600.,
            p.fg,
        )
        .help(question.to_owned()),
    );
    if !list(q, "context").is_empty() {
        let mut chips = row().w_full().gap(5.);
        for chip in list(q, "context") {
            let name = val(chip, "label");
            chips = chips.child(
                label(name, 11.5, 500., p.sub)
                    .h(19.)
                    .px(6.)
                    .radius(5.)
                    .fill(p.ctrl)
                    .help(name.to_owned()),
            );
        }
        head = head.child(chips);
    }
    let header = row()
        .w_full()
        .center_y()
        .pl(16.)
        .pr(14.)
        .pt(14.)
        .pb(6.)
        .gap(12.)
        .child(tile(28., p))
        .child(head)
        .child(
            tool("diagnosis-minimise", "Minimise to chat panel", &i::X, p)
                .help("Minimise to chat (Esc)")
                .on_press(minimise),
        );
    let mut body = col().w_full().px(16.).py(12.).gap(10.);
    if f.chat_preview {
        let mut info = col()
            .key("diagnosis-access-info")
            .w_full()
            .gap(4.)
            .child(wrap(
                "External MCP write and pod exec settings do not apply to this chat.",
                p.sub,
            ));
        for rule in list(c, "permissions").iter().filter_map(Value::as_str) {
            info = info.child(wrap(format!("•  {rule}"), p.sub));
        }
        body = body.child(info);
    }
    if !val(c, "mcpNote").is_empty() {
        body = body.child(wrap(val(c, "mcpNote"), p.orange));
    }
    if idx > 1 {
        let text = format!(
            "{} earlier exchange{} · show in chat",
            idx / 2,
            if idx > 3 { "s" } else { "" }
        );
        body = body.child(
            area("diagnosis-earlier", &text, p)
                .h(22.)
                .child(label(text, 12., 400., p.blue))
                .on_press(minimise),
        );
    }
    if !f.error.is_empty() {
        body = body.child(wrap(&f.error, p.red));
    }
    if let Some(m) = m {
        let refs = references(m, &f.cluster);
        let left = timeline(f, m, &refs, running, p);
        let right = answer(s, m, idx + 1, running, p);
        body = body.child(if width <= 720. {
            col()
                .w_full()
                .gap(16.)
                .child(left.w_full())
                .child(right.w_full())
        } else {
            row()
                .w_full()
                .gap(16.)
                .child(left.w(300.))
                .child(right.grow(1.))
        });
        if !running {
            body = body
                .child(hline(p))
                .child(action_bar(s, primary_ref(c, m, &refs), p));
        }
    } else if f.pending.is_some() {
        body = body.child(label("Starting the agent…", 13., 400., p.sub))
    }
    let sheet = col()
        .key("diagnosis-sheet")
        .role("dialog")
        .label("AI diagnosis")
        .absolute((w - width) / 2., h * 0.1)
        .size(width, height)
        .radius(14.)
        .clip_rounded(14.)
        .fill(p.win)
        .border(1., p.line)
        .box_shadow(tab_shadow(true, p))
        .modal(true, minimise)
        .on_mount_any(|tx| tx.focus("question", false))
        .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
            if e.key == Key::Escape || e.is_command('j') {
                minimise(s);
                return true;
            }
            false
        })
        .child(header)
        .child(
            area("diagnosis-access", "Access", p)
                .w_full()
                .h(28.)
                .px(16.)
                .gap(8.)
                .child(label(val(c, "agent"), 12., 600., p.fg))
                .child(label("Read-only chat", 11.5, 400., p.sub))
                .child(
                    label(
                        if c["mcp"] == "blocked" {
                            "MCP blocked"
                        } else {
                            "MCP off"
                        },
                        11.5,
                        500.,
                        p.sub,
                    )
                    .px(6.)
                    .radius(4.)
                    .fill(p.ctrl),
                )
                .child(label(&f.cluster, 11.5, 400., p.sub).help(f.cluster.clone()))
                .child(space())
                .child(label("Access", 11.5, 500., p.sub))
                .child(pic(
                    if f.chat_preview { &i::DOWN } else { &i::RIGHT },
                    11.,
                    p.sub,
                ))
                .on_press(|s: &mut Workspace| s.panel.chat_preview = !s.panel.chat_preview),
        )
        .child(if running {
            gradient(el().w_full().h(2.), p)
        } else {
            hline(p)
        })
        .child(
            fill()
                .key("diagnosis-body")
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
        .child(hline(p))
        .child(composer(f, p))
        .child(
            row()
                .w_full()
                .px(14.)
                .pb(10.)
                .center_y()
                .child(space())
                .child(label(
                    "Esc   minimise      ⌘J   continue in chat   →",
                    11.,
                    400.,
                    p.sub,
                )),
        );
    el().absolute(0., 0.)
        .size(w, h)
        .fill(rgb(0x000000).alpha(0.35))
        .child(sheet)
}
