//! Render structured chat responses from the existing Ask engine. All response
//! fields are untrusted text. A proposal preview never runs a patch.
use super::*;
use actions::chat_proposals as proposals;
use rune_kit::diff::DiffView;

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
    resource_chip(f, key, v, p, None)
}

fn resource_chip(
    f: &Panel,
    key: &str,
    v: &Value,
    p: P,
    review: Option<((usize, usize), Rc<()>)>,
) -> El {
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
    let Some(mut link) = resource else {
        return paragraph(inline::display(&title), p.sub);
    };
    if review.is_some() && !val(v, "reviewedUid").is_empty() {
        link.uid = val(v, "reviewedUid").into();
        if !link.valid() {
            return paragraph(inline::display(&title), p.sub);
        }
    }
    let cluster = f.cluster.clone();
    let focus = f.focus.clone();
    area(key, &title, p)
        .h(23.)
        .px(6.)
        .fill(p.ctrl)
        .child(label(&title, 12., 500., p.blue).help(title.clone()))
        .on_press(move |s: &mut Workspace| {
            if let Some((pos, token)) = &review
                && !proposals::current(s, *pos, token)
            {
                return;
            }
            inline::open(s, &cluster, &focus, link.clone());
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
            body = body.child(inline::finding(f, value, p.fg, p));
        }
    }
    for (i, v) in list(report, "findings").iter().enumerate() {
        body = body.child(hline(p)).child(inline::finding(
            f,
            val(v, "title"),
            color(val(v, "severity"), p),
            p,
        ));
        if !val(v, "detail").is_empty() {
            body = body.child(inline::finding(f, val(v, "detail"), p.fg, p))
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
            body = body.child(inline::finding(f, &format!("•  {step}"), p.fg, p))
        }
    }
    body
}

// Results are paired with calls in dispatch order, matching groupEvents on main.
pub(super) fn activity(m: &Value) -> Vec<(&str, &'static str, Option<i64>)> {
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
            "error" => calls.push(("Agent error", "Failed", None)),
            _ => {}
        }
    }
    calls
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
fn proposal_message(key: &str, message: &str, p: P) -> El {
    paragraph(message, p.red)
        .key(format!("{key}-error"))
        .radius(8.)
        .px(10.)
        .py(8.)
        .fill(p.red.alpha(0.10))
}

pub(super) fn proposal(s: &Workspace, idx: usize, i: usize, v: &Value, p: P) -> El {
    let f = &s.panel;
    let pos = (idx, i);
    let key = format!("chat-proposal-{idx}-{i}");
    let Some(card) = proposals::card(s, pos) else {
        return proposal_message(
            &key,
            "Review unavailable for this conversation or cluster.",
            p,
        );
    };
    if let Some(error) = card.identity_error(s) {
        return proposal_message(&key, error, p);
    }
    let state = val(v, "status");
    let (caption, ink) = status(state, p);
    let accent = if state == "applied" {
        p.green
    } else {
        rgb(if p.dark { 0xbf5af2 } else { 0xaf52de })
    };
    let badge = row()
        .key(format!("{key}-status"))
        .h(18.)
        .px(7.)
        .center()
        .radius(5.)
        .fill(
            if matches!(
                state,
                "proposed" | "dry-run-ok" | "dry-run-failed" | "apply-failed" | "applied"
            ) {
                ink.alpha(if p.dark { 0.16 } else { 0.12 })
            } else {
                p.ctrl
            },
        )
        .child(label(caption, 11., 600., ink));

    let mut body = col()
        .min_w(0.)
        .grow(1.)
        .gap(8.)
        .pl(9.)
        .pr(12.)
        .py(10.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.)
                .child(
                    label("Change to the live cluster", 12.5, 600., p.fg).help(f.cluster.clone()),
                )
                .child(space())
                .child(badge),
        );
    let hidden = proposals::secret(v);
    let mut target = row().w_full().center_y().gap(6.).child(resource_chip(
        f,
        &format!("{key}-target"),
        v,
        p,
        Some((pos, card.token.clone())),
    ));
    if !hidden && !val(v, "summary").is_empty() {
        target = target.child(
            text(inline::display(val(v, "summary")))
                .wrap()
                .min_w(0.)
                .grow(1.)
                .font(TextStyle::new(12., 400.).lh(18.))
                .color(p.sub),
        );
    }
    body = body.child(target);
    if !val(v, "reviewedUid").is_empty() {
        let open = card.expanded;
        let token = card.token.clone();
        let caption = format!(
            "Reviewed identity · version {}",
            inline::display(val(v, "reviewedVersion"))
        );
        body = body.child(
            area(format!("{key}-identity"), &caption, p)
                .w_full()
                .h(17.25)
                .gap(4.)
                .child(pic(if open { &EXPANDED } else { &DISCLOSURE }, 10., p.fg))
                .child(label(caption, 11.5, 400., p.fg))
                .on_press(move |s: &mut Workspace| proposals::toggle(s, pos, &token, true)),
        );
        if open {
            body = body.child(
                paragraph(
                    format!(
                        "{} · UID {}",
                        f.cluster,
                        inline::display(val(v, "reviewedUid"))
                    ),
                    p.sub,
                )
                .key(format!("{key}-uid")),
            );
        }
    }

    if hidden {
        body = body.child(paragraph("Secret values are hidden.", p.sub));
    } else {
        if card.has_diff() && !card.show_patch {
            let read = card.token.clone();
            let edit = card.token.clone();
            let diff = DiffView::new(
                move |s: &Workspace| s.panel.proposals.diff(pos, &read),
                move |s: &mut Workspace| s.panel.proposals.diff_mut(pos, &edit),
            )
            .key(format!("{key}-yaml"))
            .scroll_bar(true)
            .code_font(TextStyle::new(11.5, 400.).mono().lh(17.))
            .header_height(0.)
            .sticky_headers(false)
            .build(s, &Kit::neutral(p.dark));
            body = body.child(
                col()
                    .w_full()
                    .h(220.)
                    .fill(p.bg)
                    .clip_rounded(8.)
                    .box_shadow(hairline(p, 0.12))
                    .child(diff),
            );
        } else {
            let kind = v["patchType"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("merge");
            let patch = serde_json::to_string_pretty(&v["patch"]).unwrap_or_default();
            let code = inline::display(&format!("{kind} patch:\n{patch}"));
            body = body.child(
                col()
                    .w_full()
                    .max_h(180.)
                    .scroll(ScrollSpec::default())
                    .fill(p.ctrl)
                    .radius(8.)
                    .px(10.)
                    .py(8.)
                    .child(
                        text(code)
                            .key(format!("{key}-patch"))
                            .w_full()
                            .wrap()
                            .selectable(true)
                            .font(TextStyle::new(11., 400.).mono().lh(17.6))
                            .color(p.fg),
                    ),
            );
        }
        if card.has_diff() {
            let name = if card.show_patch {
                "Show YAML diff"
            } else {
                "Show patch"
            };
            let token = card.token.clone();
            body = body.child(
                area(format!("{key}-diff"), name, p)
                    .center()
                    .px(9.)
                    .h(24.)
                    .fill(p.ctrl)
                    .child(label(name, 11.5, 500., p.fg))
                    .on_press(move |s: &mut Workspace| proposals::toggle(s, pos, &token, false)),
            );
        }
    }
    if !val(v, "error").is_empty() || matches!(state, "dry-run-failed" | "apply-failed") {
        let message = if state == "apply-failed" {
            "The cluster change could not be applied."
        } else {
            "The proposed change could not be validated."
        };
        body = body.child(proposal_message(&key, message, p));
    }
    if !matches!(state, "applied" | "rejected") {
        body = body.child(paragraph(
            "Review only. This preview cannot run or apply a patch.",
            p.dim,
        ));
    }
    row()
        .key(key)
        .w_full()
        .radius(10.)
        .fill(p.card)
        .box_shadow(tab_shadow(true, p))
        .clip_rounded(10.)
        .opacity(if state == "rejected" { 0.6 } else { 1. })
        .child(el().w(3.).fill(accent))
        .child(body)
}

pub(super) fn render(s: &Workspace, mut turn: El, m: &Value, idx: usize, p: P) -> El {
    if m["role"] != "assistant" {
        return turn;
    }
    let f = &s.panel;
    if m["findings"].is_object() && m["status"] != "running" {
        turn = turn.child(finding(f, idx, &m["findings"], p));
    }
    for (i, v) in list(m, "proposals").iter().enumerate() {
        turn = turn.child(proposal(s, idx, i, v, p))
    }
    if !val(m, "error").is_empty() {
        turn = turn.child(paragraph(
            "The agent could not complete this request.",
            p.red,
        ));
    }
    if m["status"] != "running" {
        let status = match val(m, "status") {
            "cancelled" => "Stopped",
            "failed" => "Failed",
            _ => "Done",
        };
        let mut footer = status.to_owned();
        if let Some(cost) = m["costUsd"].as_f64().filter(|v| *v > 0.0) {
            footer.push_str(&format!(" · ${cost:.2}"));
        }
        turn = turn.child(label(footer, 11., 400., p.sub).key(format!("chat-foot-{idx}")));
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
    fn reviewed() -> Value {
        json!({"id":"one","kind":"Deployment","name":"api","namespace":"shop",
            "status":"dry-run-ok","reviewedCluster":"demo-west","reviewedUid":"uid-01",
            "reviewedVersion":"4","before":"replicas: 2","after":"replicas: 3",
            "patch":{"spec":{"replicas":3}}})
    }

    fn load(rt: &mut rune::Runtime<Workspace>, proposals: Value) {
        rt.update(|s, _| {
            assert!(s.demo && s.desk.tx.is_none() && s.panel.pending.is_none());
            s.panel.focus = "thread".into();
            s.panel.first = TextEdit::default();
            s.panel.pending = Some((11, actions::Stage::Read));
            s.panel_response(
                11,
                Ok(json!({"chat":{"id":"thread","cluster":"demo-west",
                "mode":"ask","noMcp":true,"messages":[{"role":"assistant","id":"a1",
                "status":"done","proposals":proposals}]}})),
            );
        });
        settle(rt);
    }

    #[test]
    fn review_identity_and_diff_without_dispatch() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        load(&mut rt, json!([reviewed()]));
        let id = rt.state.operation_id;
        assert!(rt.find("chat-proposal-0-0-yaml").is_some());
        assert!(rt.find("chat-proposal-0-0-target").is_some());
        assert!(rt.find("chat-proposal-0-0-patch").is_none());
        click(&mut rt, "chat-proposal-0-0-identity");
        assert!(rt.find("chat-proposal-0-0-uid").is_some());
        click(&mut rt, "chat-proposal-0-0-diff");
        assert!(rt.find("chat-proposal-0-0-patch").is_some());
        assert!(rt.find("chat-proposal-0-0-yaml").is_none());
        click(&mut rt, "chat-proposal-0-0-diff");
        assert!(rt.find("chat-proposal-0-0-yaml").is_some());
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

    #[test]
    fn independent_cards_drop_stale_callbacks_after_refresh() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        let id = rt.state.operation_id;
        let mut second = reviewed();
        second["id"] = json!("two");
        second["name"] = json!("other");
        load(&mut rt, json!([reviewed(), second]));
        let old = proposals::card(&rt.state, (0, 1)).unwrap().token.clone();
        rt.update(|s, _| {
            proposals::toggle(s, (0, 1), &old, true);
            proposals::toggle(s, (0, 1), &old, false);
        });
        assert!(!proposals::card(&rt.state, (0, 0)).unwrap().expanded);
        assert!(!proposals::card(&rt.state, (0, 0)).unwrap().show_patch);
        load(&mut rt, json!([reviewed(), second]));
        assert!(proposals::card(&rt.state, (0, 1)).unwrap().expanded);
        assert!(proposals::card(&rt.state, (0, 1)).unwrap().show_patch);
        second["reviewedVersion"] = json!("5");
        second["after"] = json!("replicas: 9");
        load(&mut rt, json!([reviewed(), second]));
        rt.update(|s, _| {
            proposals::toggle(s, (0, 1), &old, true);
            proposals::toggle(s, (0, 1), &old, false);
        });
        let card = proposals::card(&rt.state, (0, 1)).unwrap();
        assert!(!card.expanded && !card.show_patch && card.has_diff());
        rt.update(|s, _| s.panel.data["chat"]["messages"][0]["id"] = json!("new"));
        settle(&mut rt);
        assert!(rt.find("chat-proposal-0-1-yaml").is_none());
        assert!(rt.find("chat-proposal-0-1-error").is_some());
        assert!(rt.state.panel.pending.is_none());
        assert_eq!(rt.state.operation_id, id);
    }

    #[test]
    fn failed_foreign_secret_and_replaced_reviews_stay_inert() {
        let mut rt = setup("detail");
        click(&mut rt, "ask");
        let id = rt.state.operation_id;
        let mut p = reviewed();
        p["status"] = json!("dry-run-failed");
        p["error"] = json!("untrusted withheld-marker");
        p["patch"]["metadata"] = json!({"token":"withheld-marker"});
        load(&mut rt, json!([p]));
        assert!(rt.find("chat-proposal-0-0-error").is_some());
        assert!(rt.find("chat-proposal-0-0-patch").is_some());
        assert!(rt.find("chat-proposal-0-0-yaml").is_none());
        assert!(
            rt.elements().iter().all(|e| !e
                .text
                .as_deref()
                .unwrap_or("")
                .contains("withheld-marker"))
        );
        p["status"] = json!("dry-run-ok");
        p["kind"] = json!("seCREt");
        p["error"] = json!("");
        load(&mut rt, json!([p]));
        assert!(rt.find("chat-proposal-0-0-patch").is_none());
        assert!(rt.find("chat-proposal-0-0-yaml").is_none());
        p = reviewed();
        p["reviewedCluster"] = json!("foreign");
        load(&mut rt, json!([p]));
        assert!(rt.find("chat-proposal-0-0-target").is_none());
        assert!(rt.find("chat-proposal-0-0-yaml").is_none());
        p = reviewed();
        p["reviewedVersion"] = json!("");
        load(&mut rt, json!([p]));
        assert!(rt.find("chat-proposal-0-0-error").is_some());
        assert!(rt.find("chat-proposal-0-0-yaml").is_none());
        p = reviewed();
        let item = rt.state.inspected().item().unwrap();
        p["kind"] = json!("Pod");
        p["namespace"] = json!(item.ns);
        p["name"] = json!(item.name);
        p["reviewedUid"] = json!("replaced");
        load(&mut rt, json!([p]));
        assert!(rt.find("chat-proposal-0-0-error").is_some());
        assert!(rt.find("chat-proposal-0-0-yaml").is_none());
        assert!(rt.state.panel.pending.is_none());
        assert_eq!(rt.state.operation_id, id);
    }
}
