//! Issues, investigation evidence, and read-only CIS drill-downs.
use super::*;
use actions::health_state::{Case, resource_link};
#[path = "health_cis.rs"]
mod benchmark;
pub(super) use benchmark::cis;

fn title(value: &Value) -> String {
    let mut name = val(value, "name").to_owned();
    if !val(value, "namespace").is_empty() {
        name = format!("{}/{name}", val(value, "namespace"));
    }
    format!("{} {name}", val(value, "kind"))
}
fn para(value: impl Into<String>, color: Color) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .color(color)
        .font(TextStyle::new(12., 400.).lh(17.))
        .selectable(true)
}
fn scope(s: &Workspace) -> bool {
    !s.health.cluster.is_empty()
        && s.health.cluster == s.desk.current().cluster
        && s.health.cluster == s.panel.cluster
}
fn show_slot(s: &Workspace, key: &str, p: P) -> Option<El> {
    let slot = s.health.slots.get(key)?;
    if !slot.error.is_empty() {
        Some(para(format!("{} · {}", key, slot.error), p.orange))
    } else if slot.waiting.is_some() {
        Some(label("Checking…", 12., 500., p.sub))
    } else {
        None
    }
}

pub(in crate::view::panels) fn summary(s: &Workspace, p: P) -> El {
    let values = |key| {
        if scope(s) {
            s.health.data(key)
        } else {
            &Value::Null
        }
    };
    let recent = values("summary");
    let count = |key: &str| {
        recent["summary"][key]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or("–".into())
    };
    let score = |key| {
        values(key)["score"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or("–".into())
    };
    let mut summary = col()
        .key("health-summary")
        .w_full()
        .radius(10.)
        .padding(10.)
        .gap(5.)
        .fill(p.ctrl);
    let mut totals = area("health-summary-issues", "Open Issues", p)
        .grow(1.)
        .min_w(0.)
        .gap(8.)
        .on_press(|s: &mut Workspace| s.open_panel(Issues))
        .child(label("Issues", 14., 600., p.fg));
    for (key, tint) in [("critical", p.red), ("warning", p.orange), ("info", p.blue)] {
        totals = totals.child(dot(6., tint)).child(label(
            format!("{} {key}", count(key)),
            12.,
            500.,
            p.fg,
        ));
    }
    summary = summary.child(
        bar()
            .child(totals)
            .child(
                button(
                    "health-summary-audit",
                    &format!("Audit   {}", score("score")),
                    p,
                )
                .fill(p.card)
                .on_press(|s: &mut Workspace| s.open_panel(Audit)),
            )
            .child(
                button("health-summary-cis", &format!("CIS   {}%", score("cis")), p)
                    .fill(p.card)
                    .on_press(Workspace::health_open_cis),
            ),
    );
    if scope(s) {
        for key in ["summary", "score", "cis"] {
            if s.health.slots.get(key).is_some_and(|v| !v.error.is_empty())
                && let Some(warn) = show_slot(s, key, p)
            {
                summary = summary.child(warn)
            }
        }
        let unavailable = list(recent, "unavailable")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if !unavailable.is_empty() {
            summary = summary.child(para(
                format!("Partial check · {unavailable} unavailable"),
                p.orange,
            ))
        }
        for (n, item) in list(recent, "issues").iter().take(3).enumerate() {
            let id = val(item, "id").to_owned();
            let issue = val(item, "title").to_owned();
            summary = summary.child(
                area(format!("health-issue-{n}"), &issue, p)
                    .w_full()
                    .h(28.)
                    .gap(8.)
                    .child(dot(6., status(val(item, "severity"), p)))
                    .child(label(&issue, 12.5, 500., p.fg).min_w(0.).grow(1.))
                    .child(label(title(&item["resource"]), 12., 400., p.sub))
                    .on_press(move |s: &mut Workspace| {
                        s.open_panel(Issues);
                        if !id.is_empty() && s.panel.page == Issues {
                            s.panel.second = TextEdit::new(format!("id-{id}"));
                        }
                    }),
            )
        }
        if recent["issues"].is_array() && list(recent, "issues").is_empty() {
            summary = summary.child(label("No issues in checked resources.", 12., 400., p.sub));
        }
    }
    summary
}

fn open_target(key: &str, resource: &Value, p: P) -> El {
    let link = resource_link(resource);
    let name = title(resource);
    let title = label(
        &name,
        12.,
        500.,
        if link.is_some() { p.blue } else { p.sub },
    )
    .help(name.clone());
    if let Some(link) = link {
        area(key, &name, p)
            .px(6.)
            .h(26.)
            .min_w(0.)
            .child(title)
            .on_press(move |s: &mut Workspace| {
                s.panel_close();
                s.follow_link(link.clone(), false)
            })
    } else {
        title
    }
}

pub(super) fn case_actions(index: usize, item: &Value, p: P) -> El {
    let mut out = col().w_full().gap(3.);
    let owner = &item["resource"];
    if val(owner, "name").is_empty() {
        return out;
    }
    for (n, resource) in std::iter::once(owner)
        .chain(list(item, "affected"))
        .enumerate()
    {
        let issue = item.clone();
        let target = resource.clone();
        let key = if n == 0 {
            format!("investigate-{index}")
        } else {
            format!("investigate-{index}-{n}")
        };
        out = out.child(
            bar()
                .child(open_target(
                    &format!("issue-target-{index}-{n}"),
                    resource,
                    p,
                ))
                .child(space())
                .child(
                    button(&key, "Investigate", p)
                        .on_press(move |s: &mut Workspace| s.health_case(&issue, &target)),
                ),
        );
    }
    out
}
pub(super) fn case_link(s: &Workspace, p: P) -> Option<El> {
    if !scope(s) {
        return None;
    }
    let c = s.health.active()?;
    let ns = val(&c.target, "namespace").to_owned();
    let mut link = bar()
        .key("case-link")
        .child(
            button("case-return", "Return to investigation", p)
                .on_press(|s: &mut Workspace| s.open_panel(Issues)),
        )
        .child(
            label(
                format!("{} · host {}", title(&c.target), title(&c.owner)),
                12.,
                400.,
                p.sub,
            )
            .min_w(0.)
            .grow(1.),
        );
    if !ns.is_empty() {
        link = link.child(button("case-namespace", "Focus namespace", p).on_press(
            move |s: &mut Workspace| {
                if s.panel.page == Incidents {
                    s.timeline_filter(|t| t.namespace = ns.clone());
                } else {
                    s.panel.filter = TextEdit::new(&ns);
                }
            },
        ));
    }
    Some(link)
}
fn handoff(s: &Workspace, c: &Case) -> String {
    let current = list(&s.panel.data, "issues")
        .iter()
        .find(|r| r["id"] == c.id);
    let outcome = if c.outcome.is_empty() {
        "Unverified"
    } else {
        &c.outcome
    };
    let assessment = if !s.panel.error.is_empty()
        || !list(&s.panel.data, "unavailable").is_empty()
        || s.panel.data.is_null()
    {
        "Coverage incomplete".into()
    } else if let Some(v) = current {
        format!("{} affected now", v["count"].as_u64().unwrap_or(1))
    } else {
        "Rule no longer detected. Verify recovery separately.".into()
    };
    format!(
        "{}\nCluster · {}\n{}\nFirst observed · {}\nOutcome · {outcome}\nSaved {} · {} affected\n{assessment}",
        c.title,
        s.panel.cluster,
        title(&c.target),
        if c.first > 0 {
            inventory::age(c.first)
        } else {
            "unknown".into()
        },
        inventory::age(c.saved),
        c.count
    )
}
fn evidence(s: &Workspace, c: &Case, first: bool, p: P) -> El {
    let mut body = col().w_full().gap(5.).child(
        bar()
            .child(
                button("case-first", "First failure", p)
                    .fill(if first { p.ctrl } else { p.card })
                    .disabled(c.first <= 0)
                    .on_press(|s: &mut Workspace| s.health_evidence(true)),
            )
            .child(
                button("case-saved", "When saved", p)
                    .fill(if first { p.card } else { p.ctrl })
                    .on_press(|s: &mut Workspace| s.health_evidence(false)),
            ),
    );
    let pivot = if first && c.first > 0 {
        c.first
    } else {
        c.saved
    };
    body=body.child(para("Target events and nearby namespace changes · 60 minutes before to 15 minutes after. Timing alone does not establish cause.",p.sub));
    let mut entries = vec![];
    for key in ["events", "changes", "history"] {
        if let Some(info) = show_slot(s, key, p) {
            body = body.child(info)
        }
        let report = s.health.data(key);
        if report["truncated"] == true
            || !val(report, "warning").is_empty()
            || !list(report, "warnings").is_empty()
        {
            body = body.child(para(format!("Limited {key} coverage"), p.orange));
        }
        for item in list(report, "entries") {
            let (at, label) = if key == "events" {
                if item["name"] != c.target["name"]
                    || item["kind"] != c.target["kind"]
                    || val(item, "namespace") != val(&c.target, "namespace")
                {
                    continue;
                }
                (
                    inventory::timestamp(val(item, "lastTimestamp")),
                    format!("{} ×{}", val(item, "reason"), item["count"]),
                )
            } else {
                (
                    inventory::timestamp(val(item, "time")),
                    format!("{} · {}", val(item, "source"), val(item, "title")),
                )
            };
            if (pivot - 3600..=pivot + 900).contains(&at) {
                entries.push((at, label))
            }
        }
    }
    entries.sort();
    entries.dedup();
    if entries.is_empty() {
        body = body.child(para("No matching evidence in available history.", p.sub))
    }
    for (at, value) in entries {
        body = body.child(para(
            format!(
                "{} · {} · {value}",
                inventory::age(at),
                if at < pivot {
                    "Before"
                } else {
                    "During or after"
                }
            ),
            p.fg,
        ));
    }
    body
}

fn recovery(s: &Workspace, c: &Case, p: P) -> El {
    let watch = s.health.watch.is_some();
    let mut out = col().w_full().gap(4.).child(
        bar().child(
            button(
                "case-watch",
                if watch {
                    "Stop verification"
                } else {
                    "Watch recovery every 20s"
                },
                p,
            )
            .disabled(resource_link(&c.target).is_none())
            .on_press(Workspace::health_watch),
        ),
    );
    if watch {
        for key in ["recovery", "warnings"] {
            if let Some(info) = show_slot(s, key, p) {
                out = out.child(info)
            }
        }
        if let Some(msg) = s.health.data("recovery").as_str() {
            out = out.child(para(msg, p.fg))
        }
        let report = s.health.data("warnings");
        if report["entries"].is_array() {
            let warnings = list(report, "entries")
                .iter()
                .filter(|v| {
                    v["name"] == c.target["name"]
                        && val(v, "namespace") == val(&c.target, "namespace")
                })
                .count();
            let partial = report["truncated"] == true
                || !val(report, "warning").is_empty()
                || report["groups"]
                    .as_u64()
                    .is_some_and(|n| n > list(report, "entries").len() as u64);
            out = out.child(para(
                format!(
                    "{warnings} warning or critical groups since watch began{}",
                    if partial {
                        " · incomplete coverage"
                    } else {
                        ""
                    }
                ),
                p.sub,
            ));
        }
        out = out.child(para("Check the original symptom before closing.", p.sub));
    }
    out
}
pub(super) fn shelf(s: &Workspace, p: P) -> Option<El> {
    if !scope(s) {
        return None;
    }
    let shelf = s.health.shelves.get(&s.panel.cluster)?;
    if shelf.cases.is_empty() {
        return None;
    }
    let mut body = col()
        .key("case-shelf")
        .w_full()
        .padding(10.)
        .gap(5.)
        .radius(8.)
        .fill(p.card)
        .child(label("Investigations · this session", 13., 600., p.fg));
    for (n, c) in shelf.cases.iter().enumerate() {
        let name = format!("{} · {}", c.title, title(&c.target));
        body = body.child(
            area(format!("case-select-{n}"), &name, p)
                .w_full()
                .h(26.)
                .px(8.)
                .fill(if shelf.active == Some(n) {
                    p.ctrl
                } else {
                    CLEAR
                })
                .child(label(&name, 12., 500., p.fg))
                .on_press(move |s: &mut Workspace| s.health.select(Some(n))),
        );
    }
    let Some(c) = shelf.selected() else {
        return Some(body);
    };
    body = body.child(
        bar()
            .child(open_target("case-target", &c.target, p))
            .child(
                button("case-evidence", "Compare events and changes", p).on_press(
                    |s: &mut Workspace| {
                        if s.health.evidence.take().is_none() {
                            let first = s.health.active().is_some_and(|c| c.first > 0);
                            s.health_evidence(first)
                        }
                    },
                ),
            )
            .child(
                button("case-handoff", "Review handoff", p)
                    .on_press(|s: &mut Workspace| s.health.preview = !s.health.preview),
            )
            .child(
                button("case-collapse", "Collapse", p)
                    .on_press(|s: &mut Workspace| s.health.select(None)),
            ),
    );
    if let Some(first) = s.health.evidence {
        body = body.child(evidence(s, c, first, p))
    }
    let outcome = if c.outcome.is_empty() {
        "Unverified"
    } else {
        &c.outcome
    };
    body = body
        .child(
            bar()
                .child(label("Operator assessment", 12., 500., p.sub))
                .child(
                    button("case-outcome", outcome, p)
                        .help("Cycle operator assessment")
                        .on_press(|s: &mut Workspace| {
                            if let Some(c) = s.health.active_mut() {
                                c.outcome = match c.outcome.as_str() {
                                    "" => "Monitoring",
                                    "Monitoring" => "Verified by operator",
                                    "Verified by operator" => "Regressed",
                                    "Regressed" => "Inconclusive",
                                    _ => "",
                                }
                                .into();
                            }
                        }),
                ),
        )
        .child(recovery(s, c, p))
        .child(
            bar().child(label("Local note", 12., 500., p.sub)).child(
                field(
                    &c.note,
                    "case-note",
                    "Next check · avoid confidential data",
                    p,
                    28.,
                )
                .min_w(0.)
                .grow(1.)
                .on_edit(|s: &mut Workspace| s.health.note_edit()),
            ),
        )
        .child(
            bar()
                .child(
                    button("case-incidents", "Incident timeline", p)
                        .on_press(|s: &mut Workspace| s.open_panel(Incidents)),
                )
                .child(
                    button("case-changes", "Changes", p)
                        .on_press(|s: &mut Workspace| s.open_panel(Changes)),
                )
                .child(space())
                .child(button("case-remove", "Remove from session", p).on_press(
                    |s: &mut Workspace| {
                        let shelf = s.health.shelves.entry(s.panel.cluster.clone()).or_default();
                        if let Some(n) = shelf.active.take().filter(|&n| n < shelf.cases.len()) {
                            shelf.cases.remove(n);
                        }
                        s.health.clear_evidence();
                    },
                )),
        );
    if s.health.preview {
        let summary = handoff(s, c);
        body =
            body.child(para(summary.clone(), p.fg).key("case-summary"))
                .child(para(
                    "Includes cluster and resource names. Notes, logs and raw messages excluded.",
                    p.sub,
                ))
                .child(bar().child(button("case-copy", "Copy summary", p).on_press(
                    move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(summary.clone()),
                )));
    }
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use serde_json::json;
    #[test]
    fn overview_health_navigation() {
        for (key, page) in [
            ("health-summary-cis", Audit),
            ("health-summary-issues", Issues),
            ("health-summary-audit", Audit),
        ] {
            let mut rt = setup("pods");
            click(&mut rt, "overview");
            click(&mut rt, key);
            assert_eq!(rt.state.panel.page, page);
            if key == "health-summary-cis" {
                assert_eq!(rt.state.panel.section, "cis");
                click(&mut rt, "cis-back");
                assert_eq!(rt.state.panel.section, "findings");
            }
            assert!(rt.state.desk.tx.is_none());
            assert_eq!(rt.state.operation_id, 0);
        }
    }
    #[test]
    fn cis_groups_filters_and_evidence() {
        let mut rt = setup("pods");
        click(&mut rt, "Audit");
        click(&mut rt, "report-cis");
        rt.update(|s,_|{
            s.health.slots.entry("cis").or_default().data=json!({
                "cluster":"demo-west","profile":{"title":"Generic"},"profiles":[{"id":"generic","title":"Generic"}],
                "provider":{"distribution":"kubeadm","version":"1.36","confidence":0.92},
                "score":0,"counts":{"automated-fail":1,"manual":1,"not-visible":1},
                "sections":[{"id":"5","title":"Policies","score":0}],
                "controls":[
                    {"id":"5.1.1","title":"Fixture failure","section":"5","subsection":"5.1","status":"automated-fail","scored":true,"values":[{"name":"anonymous-auth","value":"true"}]},
                    {"id":"5.1.2","title":"Fixture guidance","section":"5","subsection":"5.1","status":"manual","manualCheck":"Ask the operator."},
                    {"id":"1.1.1","title":"Host files","section":"1","subsection":"1.1","status":"not-visible"}
                ]});
        });
        settle(&mut rt);
        assert!(rt.find("cis-control-1.1.1").is_none());
        click(&mut rt, "cis-group-1.1");
        assert!(rt.find("cis-control-1.1.1").is_some());
        click(&mut rt, "cis-automated-fail");
        assert!(rt.find("cis-control-5.1.2").is_none());
        click(&mut rt, "cis-control-5.1.1");
        assert!(rt.find("cis-detail").is_some());
        click(&mut rt, "cis-reset");
        input(&mut rt, "cis-search", "guidance");
        assert!(rt.find("cis-control-5.1.2").is_some());
        click(&mut rt, "cis-scored");
        assert!(rt.find("cis-empty").is_some());
        click(&mut rt, "cis-profile");
        click(&mut rt, "cis-profile-0");
        assert_eq!(rt.state.health.profile, "generic");
        assert_eq!(rt.state.operation_id, 0);
    }
    #[test]
    fn investigation_evidence_handoff_and_return() {
        let mut rt = setup("pods");
        click(&mut rt, "issues");
        click(&mut rt, "report-row-0");
        click(&mut rt, "investigate-0");
        assert!(rt.find("case-shelf").is_some());
        click(&mut rt, "case-watch");
        assert!(rt.state.health.watch.is_some());
        click(&mut rt, "case-watch");
        assert!(rt.state.health.watch.is_none());
        click(&mut rt, "case-evidence");
        assert_eq!(rt.state.health.evidence, Some(false));
        click(&mut rt, "case-evidence");
        click(&mut rt, "case-handoff");
        assert!(rt.find("case-summary").is_some());
        let summary = handoff(&rt.state, rt.state.health.active().unwrap());
        assert!(summary.contains("demo-west"));
        assert!(!summary.contains("Back-off"));
        click(&mut rt, "case-handoff");
        click(&mut rt, "case-incidents");
        assert!(rt.find("case-link").is_some());
        click(&mut rt, "case-return");
        assert!(rt.find("case-shelf").is_some());
        click(&mut rt, "case-collapse");
        assert!(rt.state.health.active().is_none());
        assert_eq!(rt.state.operation_id, 0);
    }
}
