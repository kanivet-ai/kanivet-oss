//! Transcript events contribute progress metadata. Never bind provider strings,
//! tool inputs, results, errors, or reasoning payloads to views or accessibility.
use super::*;

static TOOL: Icon = Icon {
    name: "ask-tool",
    view: 24.,
    body: r#"<path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.4-.6-.6-2.4z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static SPINNER: Icon = Icon {
    name: "ask-working",
    view: 16.,
    body: r#"<path d="M8 1.5a6.5 6.5 0 1 1-6.5 6.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

fn spinner(p: P) -> El {
    let phase = time::OffsetDateTime::now_utc()
        .unix_timestamp_nanos()
        .rem_euclid(1_200_000_000) as f32
        / 1_200_000_000.;
    pic(&SPINNER, 12., p.blue).rotate(phase * std::f32::consts::TAU)
}

pub(super) fn elapsed(seconds: i64) -> String {
    let secs = seconds.max(0);
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m {:02}s", secs / 60, secs % 60),
        _ => format!("{}h {}m", secs / 3600, (secs / 60) % 60),
    }
}

pub(super) fn running_line(chat: &Value, p: P) -> Option<El> {
    if chat["running"] != true {
        return None;
    }
    let m = list(chat, "messages").last()?;
    let t = inventory::timestamp(val(m, "time"));
    if t <= 0 || m["role"] != "assistant" {
        return None;
    }
    let secs = time::OffsetDateTime::now_utc()
        .unix_timestamp()
        .saturating_sub(t);
    let status = format!("Working · {}", elapsed(secs));
    Some(
        row()
            .w_full()
            .h(17.25)
            .center_y()
            .gap(6.)
            .key("chat-working")
            .role("status")
            .label(&status)
            .child(spinner(p))
            .child(label(status, 11.5, 400., p.sub)),
    )
}

pub(super) fn tool_label(tool: &str) -> &'static str {
    match tool.trim_start_matches("mcp__kanivet__") {
        "get_incidents" => "Checking incidents",
        "get_issues" => "Checking issues",
        "diagnose" => "Diagnosing",
        "get_logs" | "get_workload_logs" => "Reading logs",
        "get_events" => "Reading events",
        "get_resource" => "Reading a resource",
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
        _ => "Tool call",
    }
}

fn toggle(key: String, title: &str, p: P) -> El {
    area(key.clone(), title, p).on_press(move |s: &mut Workspace| {
        let set = &mut s.panel.chat_expanded;
        if !set.remove(&key) {
            set.insert(key.clone());
        }
    })
}
fn chevron(expanded: bool, p: P) -> El {
    pic(if expanded { &i::DOWN } else { &i::RIGHT }, 11., p.sub)
}
fn detail(key: &str, t: &str, p: P) -> El {
    text(t.to_owned())
        .wrap()
        .key(key.to_owned())
        .w_full()
        .px(10.)
        .py(6.)
        .font(TextStyle::new(11.5, 400.).lh(17.))
        .color(p.sub)
}

fn thinking(f: &Panel, idx: usize, n: usize, running: bool, p: P) -> El {
    let key = format!("chat-thinking-{idx}-{n}");
    let expanded = f.chat_expanded.contains(&key);
    let mut view = col().w_full().child(
        toggle(key.clone(), "Thinking", p)
            .w_full()
            .h(27.)
            .gap(8.)
            .px(10.)
            .child(chevron(expanded, p))
            .child(label("Thinking", 12., 400., p.sub)),
    );
    if expanded {
        let t = if running {
            "The agent is working. Private reasoning stays hidden."
        } else {
            "The agent finished this step. Private reasoning stays hidden."
        };
        view = view.child(detail(&format!("{key}-detail"), t, p));
    }
    view
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Call {
    number: usize,
    title: &'static str,
    state: &'static str,
    ms: Option<i64>,
}
impl Call {
    fn render(self, f: &Panel, idx: usize, p: P) -> El {
        let key = format!("chat-step-{idx}-{}", self.number);
        let expanded = f.chat_expanded.contains(&key);
        let ink = match self.state {
            "Failed" => p.red,
            "Done" => p.green,
            _ => p.dim,
        };
        let duration = match self.ms {
            Some(n) if n >= 1000 => format!("{:.1}s", n as f64 / 1000.),
            Some(n) if n > 0 => format!("{n}ms"),
            _ => String::new(),
        };
        let tile = if self.state == "Running" {
            spinner(p)
        } else {
            pic(&TOOL, 12., ink)
        };
        let title = format!("{} · {} {duration}", self.title, self.state);
        let mut header = toggle(key.clone(), &title, p)
            .w_full()
            .h(30.)
            .gap(8.)
            .px(10.)
            .child(el().size(16., 16.).center().child(tile))
            .child(label(self.title, 12.5, 500., p.fg).grow(1.));
        if self.state == "Failed" || self.state == "Stopped" {
            header = header.child(label(self.state, 11., 500., ink));
        }
        let mut view = col()
            .w_full()
            .radius(8.)
            .fill(p.card)
            .box_shadow(tab_shadow(true, p))
            .child(
                header
                    .child(label(&duration, 11., 400., p.sub))
                    .child(chevron(expanded, p)),
            );
        if expanded {
            let text = format!(
                "Call {} · {} {duration}\nTool inputs and output stay hidden.",
                self.number + 1,
                self.state
            );
            view = view
                .child(hline(p))
                .child(detail(&format!("{key}-detail"), &text, p));
        }
        view
    }
}

fn group(f: &Panel, idx: usize, calls: &[Call], p: P) -> El {
    if let [call] = calls {
        return call.render(f, idx, p);
    }
    let key = format!("chat-activity-{idx}-{}", calls[0].number);
    let expanded = f.chat_expanded.contains(&key);
    let active = calls.iter().rev().find(|c| c.state == "Running");
    let title = active.map_or("Tool activity", |c| c.title);
    let mut summary = toggle(key, title, p)
        .w_full()
        .h(25.)
        .gap(7.)
        .child(chevron(expanded, p));
    if active.is_some() {
        summary = summary.child(spinner(p));
    }
    summary = summary.child(label(title, 12., 500., p.sub)).child(label(
        format!("{} calls", calls.len()),
        12.,
        400.,
        p.sub,
    ));
    for (state, suffix, ink) in [
        ("Failed", "failed", p.red),
        ("Stopped", "incomplete", p.sub),
    ] {
        let count = calls.iter().filter(|c| c.state == state).count();
        if count > 0 {
            summary = summary.child(label(format!("{count} {suffix}"), 12., 500., ink));
        }
    }
    let mut view = col().w_full().gap(4.).child(summary);
    if expanded {
        for call in calls {
            view = view.child(call.render(f, idx, p));
        }
    }
    view
}

#[derive(Debug, PartialEq, Eq)]
enum Step<'a> {
    Text(&'a str),
    Thinking(usize),
    Calls(Vec<Call>),
    Error,
    Status,
}

fn steps<'a>(m: &Value, body: &'a str, now_ms: i64) -> Vec<Step<'a>> {
    // Use event boundaries for ordering only if the concatenation is the
    // complete, visible answer. Never surface event text as an alternate answer.
    let events = list(m, "events");
    let matches = events
        .iter()
        .filter(|e| e["type"] == "text")
        .map(|e| val(e, "text"))
        .collect::<Vec<_>>()
        .join("\n\n")
        == body;
    let mut start = 0;
    let mut out = vec![];
    let mut calls = evidence::activity(m).into_iter();
    let mut n = 0;
    let mut split = true;
    for (pos, e) in list(m, "events").iter().enumerate() {
        match val(e, "type") {
            "tool_result" => continue,
            "tool" => {
                let Some((name, state, ms)) = calls.next() else {
                    continue;
                };
                let ms = ms.or_else(|| {
                    let start = e["time"].as_i64()?;
                    (state == "Running" && start > 0 && start <= now_ms)
                        .then(|| now_ms.saturating_sub(start))
                });
                let call = Call {
                    number: n,
                    title: tool_label(name),
                    state,
                    ms,
                };
                n += 1;
                let separate = matches!(name, "Edit" | "MultiEdit" | "Write");
                if !split
                    && !separate
                    && let Some(Step::Calls(group)) = out.last_mut()
                {
                    group.push(call);
                } else {
                    out.push(Step::Calls(vec![call]));
                }
                split = separate;
            }
            "thinking" => out.push(Step::Thinking(pos)),
            "status" => out.push(Step::Status),
            "error" => {
                calls.next();
                out.push(Step::Error);
            }
            "text" if matches => {
                let end = start + val(e, "text").len();
                if start < end {
                    out.push(Step::Text(&body[start..end]));
                }
                start = end + 2;
            }
            _ => {}
        }
    }
    if !matches && !body.is_empty() {
        out.push(Step::Text(body));
    }
    out
}

pub(super) fn render(f: &Panel, m: &Value, idx: usize, p: P) -> El {
    let mut view = col().key(format!("chat-response-{idx}")).w_full().gap(6.);
    let body = inline::display(&evidence::clean(m));
    let running = m["status"] == "running";
    let sequence = steps(
        m,
        &body,
        (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64,
    );
    for (n, step) in sequence.into_iter().enumerate() {
        view = view.child(match step {
            Step::Text(answer) => inline::markdown(f, answer, &format!("chat-answer-{idx}-{n}"), p),
            Step::Thinking(n) => thinking(f, idx, n, running, p),
            Step::Calls(grouped) => group(f, idx, &grouped, p),
            Step::Error => label("The agent reported an error.", 11.5, 400., p.red),
            Step::Status => label(
                if running {
                    "Agent active"
                } else {
                    "Agent status updated"
                },
                11.5,
                400.,
                p.sub,
            ),
        });
    }
    if running && list(m, "events").is_empty() && body.is_empty() {
        view = view.child(
            row()
                .key("chat-typing")
                .h(16.)
                .center_y()
                .gap(4.)
                .child(dot(5., p.sub))
                .child(dot(5., p.sub))
                .child(dot(5., p.sub)),
        );
    }
    view
}

pub(super) fn user(f: &Panel, m: &Value, idx: usize, p: P) -> El {
    let key = format!("chat-expand-{idx}");
    let open = f.chat_expanded.contains(&key);
    let mut bubble = col()
        .max_w(416.)
        .padding(10.)
        .gap(6.)
        .radius(12.)
        .fill(p.blue.alpha(0.13));
    let source = val(&f.data["chat"], "source");
    if idx == 0 && !matches!(source, "" | "chat" | "cluster-overview" | "native") {
        bubble = bubble.child(label("Context from Kanivet", 11., 600., p.sub));
    }
    let original = inline::display(val(m, "text"));
    let long = original.chars().count() > 280;
    let body = if long && !open {
        format!("{}…", original.chars().take(280).collect::<String>())
    } else {
        original
    };
    bubble = bubble.child(
        text(body)
            .wrap()
            .w_full()
            .selectable(true)
            .font(TextStyle::new(13., 400.).lh(18.85))
            .color(p.fg),
    );
    if long {
        let caption = if open { "Less" } else { "More" };
        bubble = bubble.child(
            toggle(key, caption, p)
                .h(20.)
                .child(label(caption, 12., 500., p.blue)),
        );
    }
    for chip in list(m, "context") {
        let t = inline::display(val(chip, "label"));
        if !t.is_empty() {
            bubble = bubble.child(attachment(&t, 260., chip["type"] == "resource", p));
        }
    }
    row().w_full().child(space()).child(bubble)
}
