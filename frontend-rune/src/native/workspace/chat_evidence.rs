//! Render structured chat responses from the existing Ask engine. All response
//! fields are untrusted text. A proposal preview never runs a patch.
use super::*;
use rune_kit::diff::{DiffMode, DiffState, DiffView, FileDiff};

fn paragraph(value: impl Into<String>, ink: Color) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .color(ink)
        .font(TextStyle::new(12., 400.).lh(17.))
}
fn color(severity: &str, p: P) -> Color {
    match severity {
        "critical" | "danger" | "error" | "high" => p.red,
        "warning" | "medium" => p.orange,
        "healthy" | "ok" | "low" => p.green,
        _ => p.sub,
    }
}
pub(super) fn reference(f: &Panel, key: &str, v: &Value, p: P) -> El {
    let ns = val(v, "namespace");
    let title = format!(
        "{} {}{}{}",
        val(v, "kind"),
        ns,
        if ns.is_empty() { "" } else { "/" },
        val(v, "name")
    );
    if !v.is_object() {
        return paragraph(title, p.sub);
    }
    let same = val(v, "cluster").is_empty() || v["cluster"] == f.cluster;
    let resource = if f.diagnosis {
        diagnosis::link(v, &f.cluster)
    } else {
        actions::health_state::resource_link(v).filter(|_| same)
    };
    let Some(link) = resource else {
        return paragraph(title, p.sub);
    };
    let cluster = f.cluster.clone();
    area(key, &title, p)
        .h(23.)
        .px(6.)
        .fill(p.ctrl)
        .child(label(&title, 12., 500., p.blue).help(title.clone()))
        .on_press(move |s: &mut Workspace| {
            if s.panel.diagnosis {
                if s.panel.cluster == cluster {
                    diagnosis::open_resource(s, link.clone());
                }
                return;
            }
            if s.panel.page != Chat
                || s.panel.cluster != cluster
                || s.desk.current().cluster != cluster
                || s.panel.pending.is_some()
                || !s.panel.first.text.is_empty()
                || s.panel.data["chat"]["running"] == true
            {
                return;
            }
            s.panel_close();
            if s.panel.page == Closed {
                s.follow_link(link.clone(), false)
            }
        })
        .disabled(
            f.pending.is_some()
                || (!f.diagnosis && !f.first.text.is_empty())
                || f.data["chat"]["running"] == true,
        )
}
pub(super) fn clean(message: &Value) -> String {
    clean_body(message, val(message, "text").to_owned())
}
pub(super) fn clean_body(message: &Value, mut value: String) -> String {
    if message["role"] != "assistant" || message["status"] == "running" {
        return value;
    }
    // A malformed block with no corresponding structured result must remain visible.
    if !list(message, "proposals").is_empty() {
        let mut from = 0;
        while let Some(i) = value[from..].find("```kanivet-patch") {
            let start = from + i;
            let at = start + "```kanivet-patch".len();
            let Some(end) = value[at..].find("```") else {
                break;
            };
            if serde_json::from_str::<Value>(value[at..at + end].trim()).is_ok_and(|parsed| {
                list(message, "proposals").iter().any(|r| {
                    r["name"] == parsed["name"]
                        && r["kind"] == parsed["kind"]
                        && r["patch"] == parsed["patch"]
                })
            }) {
                value.replace_range(start..at + end + 3, "");
                from = start;
            } else {
                from = at + end + 3
            }
        }
    }
    if message["findings"].is_object()
        && let Some((before, raw)) = value
            .trim_end()
            .strip_suffix("```")
            .and_then(|v| v.rsplit_once("```json"))
        && serde_json::from_str::<Value>(raw.trim()).is_ok_and(|v| {
            v["summary"].is_string() && v["summary"] == message["findings"]["summary"]
        })
    {
        value = before.trim_end().to_owned();
    }
    value
}
pub(super) fn finding(f: &Panel, idx: usize, report: &Value, p: P) -> El {
    let mut body = col()
        .key(format!("chat-findings-{idx}"))
        .w_full()
        .padding(10.)
        .gap(6.)
        .radius(10.)
        .fill(p.ctrl)
        .child(
            row()
                .w_full()
                .gap(8.)
                .child(label("Findings", 13., 600., p.fg))
                .child(space())
                .child(label(
                    val(report, "severity"),
                    12.,
                    500.,
                    color(val(report, "severity"), p),
                ))
                .child(label(val(report, "confidence"), 12., 400., p.sub)),
        );
    for (field, title) in [("summary", ""), ("rootCause", "Root cause")] {
        let value = val(report, field);
        if !value.is_empty() {
            if !title.is_empty() {
                body = body.child(label(title, 12., 600., p.fg));
            }
            body = body.child(paragraph(value, p.fg));
        }
    }
    for (i, v) in list(report, "findings").iter().enumerate() {
        body = body
            .child(hline(p))
            .child(paragraph(val(v, "title"), color(val(v, "severity"), p)));
        if !val(v, "detail").is_empty() {
            body = body.child(paragraph(val(v, "detail"), p.fg))
        }
        for (j, r) in list(v, "resources").iter().enumerate() {
            body = body.child(reference(f, &format!("chat-evidence-{idx}-{i}-{j}"), r, p))
        }
    }
    if f.diagnosis && !list(report, "resources").is_empty() {
        body = body.child(label("Evidence", 12., 600., p.sub));
    }
    for (i, r) in list(report, "resources").iter().enumerate() {
        body = body.child(reference(f, &format!("chat-ref-{idx}-{i}"), r, p))
    }
    if !list(report, "nextSteps").is_empty() {
        body = body.child(label("Next steps", 12., 600., p.fg));
        for step in list(report, "nextSteps").iter().filter_map(Value::as_str) {
            body = body.child(paragraph(format!("•  {step}"), p.fg))
        }
    }
    body
}

// Results are paired with calls in dispatch order, matching groupEvents on main.
pub(super) fn activity(m: &Value) -> Vec<(&str, &str, Option<i64>)> {
    let mut calls = Vec::new();
    let mut pending = std::collections::VecDeque::new();
    for e in list(m, "events") {
        let time = e["time"].as_i64();
        match val(e, "type") {
            "tool" => {
                pending.push_back((calls.len(), time));
                calls.push((
                    val(e, "tool"),
                    if m["status"] == "running" {
                        "Running"
                    } else {
                        "Stopped"
                    },
                    None,
                ));
            }
            "tool_result" => {
                if let Some((idx, start)) = pending.pop_front() {
                    calls[idx].1 = if e["ok"] == false { "Failed" } else { "Done" };
                    calls[idx].2 = time
                        .zip(start)
                        .map(|(end, start)| end.saturating_sub(start))
                        .filter(|n| *n > 0);
                }
            }
            "error" => calls.push((val(e, "text"), "Failed", None)),
            _ => {}
        }
    }
    calls
}
fn steps(f: &Panel, m: &Value, idx: usize, p: P) -> Option<El> {
    let calls = activity(m);
    if calls.is_empty() {
        return None;
    }
    let id = format!("chat-activity-{}", val(m, "id"));
    let expanded = f.chat_expanded.contains(&id);
    let failed = calls.iter().filter(|v| v.1 == "Failed").count();
    let mut summary = format!("What the agent did · {}", calls.len());
    if failed > 0 {
        summary.push_str(&format!(" · {failed} failed"))
    }
    let mut body = col().w_full().gap(4.).child(
        area(format!("chat-activity-{idx}"), &summary, p)
            .w_full()
            .h(25.)
            .gap(5.)
            .child(pic(if expanded { &i::DOWN } else { &i::RIGHT }, 11., p.sub))
            .child(label(
                summary,
                12.,
                500.,
                if failed > 0 { p.orange } else { p.sub },
            ))
            .on_press(move |s: &mut Workspace| {
                let set = &mut s.panel.chat_expanded;
                if !set.remove(&id) {
                    set.insert(id.clone());
                }
            }),
    );
    if expanded {
        for (i, (tool, result, duration)) in calls.into_iter().enumerate() {
            let name = if tool.is_empty() { "Tool" } else { tool };
            let ink = match result {
                "Failed" => p.red,
                "Running" => p.blue,
                "Done" => p.green,
                _ => p.dim,
            };
            let duration = match duration {
                Some(n) if n >= 1000 => format!(" · {:.1}s", n as f64 / 1000.),
                Some(n) => format!(" · {n}ms"),
                None => String::new(),
            };
            body = body.child(
                row()
                    .w_full()
                    .h(21.)
                    .center_y()
                    .gap(5.)
                    .key(format!("chat-step-{idx}-{i}"))
                    .child(dot(6., ink))
                    .child(
                        label(name, 12., 400., p.fg)
                            .grow(1.)
                            .min_w(0.)
                            .help(name.to_owned()),
                    )
                    .child(label(format!("{result}{duration}"), 11., 400., p.sub)),
            );
        }
    }
    Some(body)
}
fn status(state: &str, p: P) -> (&'static str, Color) {
    match state {
        "applied" => ("Applied", p.green),
        "dry-run-ok" => ("Dry-run passed", p.green),
        "dry-run-failed" => ("Dry-run failed", p.red),
        "apply-failed" => ("Apply failed", p.red),
        "rejected" => ("Rejected", p.dim),
        "proposed" => ("Proposed", p.blue),
        _ => ("Unknown", p.dim),
    }
}
pub(super) fn proposal(s: &Workspace, idx: usize, i: usize, v: &Value, p: P) -> El {
    let f = &s.panel;
    let key = format!("chat-proposal-{idx}-{i}");
    let (caption, ink) = status(val(v, "status"), p);
    let mut body = col()
        .key(key.clone())
        .w_full()
        .gap(7.)
        .padding(10.)
        .radius(9.)
        .border(1., p.line)
        .fill(p.card)
        .child(
            row()
                .w_full()
                .gap(6.)
                .child(label("Change to the live cluster", 12., 600., p.fg))
                .child(space())
                .child(label(caption, 12., 600., ink)),
        )
        .child(paragraph(&f.cluster, p.sub));
    if !val(v, "reviewedCluster").is_empty() && v["reviewedCluster"] != f.cluster {
        return body.child(paragraph("The reviewed cluster has changed.", p.red));
    }
    body = body.child(reference(f, &format!("{key}-target"), v, p));
    if !val(v, "summary").is_empty() {
        body = body.child(paragraph(val(v, "summary"), p.fg))
    }
    if !val(v, "reviewedUid").is_empty() {
        let id = format!("{key}-identity");
        let open = f.chat_expanded.contains(&id);
        let caption = format!("Reviewed identity · version {}", val(v, "reviewedVersion"));
        body = body.child(
            area(id.clone(), &caption, p)
                .h(23.)
                .gap(4.)
                .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 12., p.sub))
                .child(label(caption, 11.5, 500., p.sub))
                .on_press(move |s: &mut Workspace| {
                    let set = &mut s.panel.chat_expanded;
                    if !set.remove(&id) {
                        set.insert(id.clone());
                    }
                }),
        );
        if open {
            body = body.child(
                paragraph(
                    format!("{} · UID {}", f.cluster, val(v, "reviewedUid")),
                    p.sub,
                )
                .key(format!("{key}-uid")),
            )
        }
    }
    if v["kind"] == "Secret" {
        body = body.child(paragraph("Secret values are hidden.", p.sub))
    } else {
        let patch = serde_json::to_string_pretty(&v["patch"]).unwrap_or_default();
        let kind = v["patchType"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("merge");
        let before = val(v, "before");
        let after = val(v, "after");
        if !after.is_empty() && v["before"].is_string() {
            let identity = (f.focus.clone(), idx, i, val(v, "id").to_owned());
            let opened = f.chat_diff_key.as_ref() == Some(&identity);
            let name = if opened {
                "Show patch"
            } else {
                "Show YAML diff"
            };
            let original = before.to_owned();
            let modified = after.to_owned();
            body = body.child(button(&format!("{key}-diff"), name, p).on_press(
                move |s: &mut Workspace| {
                    let f = &mut s.panel;
                    f.chat_diff_key = None;
                    f.chat_diff = DiffState::default();
                    if !opened && f.focus == identity.0 {
                        f.chat_diff = DiffState::new(vec![FileDiff::from_texts(
                            "proposal.yaml",
                            &original,
                            &modified,
                        )]);
                        f.chat_diff.set_mode(DiffMode::Unified);
                        f.chat_diff_key = Some(identity.clone());
                    }
                },
            ));
            if opened {
                let diff = DiffView::new(
                    |s: &Workspace| &s.panel.chat_diff,
                    |s: &mut Workspace| &mut s.panel.chat_diff,
                )
                .key("chat-proposal-yaml")
                .scroll_bar(true)
                .header_height(0.)
                .sticky_headers(false)
                .build(s, &Kit::neutral(p.dark));
                body = body.child(col().w_full().h(210.).fill(p.bg).child(diff));
            }
        }
        if !f.chat_diff_key.as_ref().is_some_and(|(focus, a, b, id)| {
            focus == &f.focus && *a == idx && *b == i && id == val(v, "id")
        }) {
            body = body.child(
                col()
                    .w_full()
                    .max_h(190.)
                    .scroll(ScrollSpec::default())
                    .child(paragraph(format!("{kind} patch\n{patch}"), p.sub)),
            );
        }
    }
    if !val(v, "error").is_empty() {
        body = body.child(paragraph(val(v, "error"), p.red))
    }
    body.child(paragraph(
        "Review only. This preview cannot run or apply a patch.",
        p.dim,
    ))
}
pub(super) fn render(s: &Workspace, mut turn: El, m: &Value, idx: usize, p: P) -> El {
    if m["role"] != "assistant" {
        return turn;
    }
    let f = &s.panel;
    if let Some(timeline) = steps(f, m, idx, p) {
        turn = turn.child(timeline)
    }
    if m["findings"].is_object() && m["status"] != "running" {
        turn = turn.child(finding(f, idx, &m["findings"], p));
    }
    for (i, v) in list(m, "proposals").iter().enumerate() {
        turn = turn.child(proposal(s, idx, i, v, p))
    }
    if let Some(cost) = m["costUsd"].as_f64().filter(|v| *v > 0.0) {
        turn = turn.child(label(format!("${cost:.4}"), 11., 400., p.dim))
    }
    turn
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use serde_json::json;
    #[test]
    fn ordered_results_and_failed_calls_are_distinct() {
        let mut m = json!({"status":"running","events":[{"type":"tool","time":100,"tool":"list"},{"type":"tool","time":140,"tool":"describe"},{"type":"tool_result","time":152,"ok":true},{"type":"tool_result","time":218,"ok":false},{"type":"tool","time":300,"tool":"watch"}]});
        assert_eq!(
            activity(&m),
            [
                ("list", "Done", Some(52)),
                ("describe", "Failed", Some(78)),
                ("watch", "Running", None)
            ]
        );
        m["status"] = json!("cancelled");
        assert_eq!(activity(&m)[2].1, "Stopped");
    }
    #[test]
    fn strip_only_matched_structured_output() {
        let patch = json!({"name":"api","kind":"Deployment","patch":{"spec":{"replicas":3}}});
        let text = format!(
            "Consider resizing.\n```kanivet-patch\n{patch}\n```\n```json\n{{\"summary\":\"ready\"}}\n```"
        );
        let mut m = json!({"text":text,"role":"assistant","status":"done","proposals":[patch],"findings":{"summary":"ready"}});
        assert_eq!(clean(&m), "Consider resizing.");
        m["proposals"] = json!([]);
        assert!(clean(&m).contains("kanivet-patch"));
        m["role"] = json!("user");
        assert_eq!(clean(&m), text);
    }
    #[test]
    fn review_identity_and_diff_without_dispatch() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        rt.update(|s,_|{
            let f=&mut s.panel;
            f.focus="thread".into();f.first=TextEdit::default();
            f.data["chat"]=json!({"id":"thread","messages":[{"role":"assistant","status":"done","proposals":[{"id":"one","kind":"Deployment","name":"api","namespace":"shop","status":"dry-run-ok","reviewedUid":"uid-01","reviewedVersion":"4","before":"replicas: 2","after":"replicas: 3","patch":{"spec":{"replicas":3}}}]}]});
        });
        settle(&mut rt);
        let id = rt.state.operation_id;
        click(&mut rt, "chat-proposal-0-0-identity");
        assert!(rt.find("chat-proposal-0-0-uid").is_some());
        click(&mut rt, "chat-proposal-0-0-diff");
        assert!(rt.find("chat-proposal-yaml").is_some());
        click(&mut rt, "chat-proposal-0-0-diff");
        assert!(rt.state.panel.chat_diff_key.is_none());
        rt.update(|s,_|{
            let m=&mut s.panel.data["chat"]["messages"][0];
            m["findings"]=json!({"summary":"Observe","resources":[{"cluster":"elsewhere","kind":"Pod","name":"cart","namespace":"shop"},{"kind":"Pod","name":"web","namespace":"shop"}]});
        });
        settle(&mut rt);
        assert!(
            rt.find("chat-findings-0").is_some()
                && rt.find("chat-ref-0-0").is_none()
                && rt.find("chat-ref-0-1").is_some()
        );
        assert_eq!(rt.state.operation_id, id);
        assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
    }
}
