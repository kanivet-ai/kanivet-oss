//! Certificates, deprecation warnings and resource-scoped report entry points.
use super::*;
use actions::report_links::{self, Scope};

fn pill(key: &str, title: &str, active: bool, p: P) -> El {
    area(key, title, p)
        .h(27.)
        .px(8.)
        .radius(6.)
        .fill(if active { p.blue.alpha(0.18) } else { p.ctrl })
        .child(label(title, 12., 500., if active { p.blue } else { p.fg }))
}
fn strip() -> El {
    row().h(29.).gap(5.).center_y()
}
fn controls(items: El) -> El {
    row().w_full().h(30.).scroll_x().child(items)
}
fn card(p: P) -> El {
    col()
        .w_full()
        .padding(10.)
        .gap(6.)
        .fill(p.card)
        .border(1., p.line)
        .radius(9.)
}
fn note(value: impl Into<String>, ink: Color) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .font(TextStyle::new(12., 400.).lh(17.))
        .color(ink)
}
fn scroll(content: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content)
}
fn subtitle(value: &str, p: P) -> El {
    label(value, 12., 600., p.sub)
}
fn link(r: &Value, key: &str, p: P) -> Option<El> {
    let namespace = val(r, "namespace");
    let item = inspection::Link::owner(r, namespace)?;
    let title = format!("Open {}", val(r, "kind"));
    Some(button(key, &title, p).on_press(move |s: &mut Workspace| {
        if s.panel.cluster == s.desk.current().cluster || s.panel.page == Closed {
            s.panel = Panel::default();
            s.follow_link(item.clone(), false)
        }
    }))
}

pub(crate) fn settings(s: &Workspace, p: P) -> El {
    let (version, release, readiness) = match s.panel.reports.version.as_ref() {
        Some(Ok(r)) => {
            let summary = &r["summary"];
            let readiness = if summary["verdict"] == "ready" {
                "Ready".into()
            } else {
                format!(
                    "{} blockers, {} warnings",
                    summary["blockers"], summary["warnings"]
                )
            };
            (val(r, "currentVersion"), val(r, "targetVersion"), readiness)
        }
        Some(Err(e)) => ("Unknown", "", e.clone()),
        None if s.demo => ("Offline", "", "Demo data".into()),
        None => ("…", "", "Checking…".into()),
    };
    let next = if release.is_empty() {
        "Next release".into()
    } else {
        format!("Next release ({release})")
    };
    card(p)
        .child(line("Kubernetes version", version, p))
        .child(line(&next, readiness, p))
        .child(
            button("settings-upgrade", "Open upgrade readiness", p)
                .on_press(|s: &mut Workspace| s.open_panel(Upgrade)),
        )
}
pub(crate) fn resource_reports(s: &Workspace, v: &Value, p: P) -> El {
    let state = &s.report_links;
    let mut body = col().w_full().gap(7.);
    if let Some((info, prior)) = report_links::deprecated(&state.catalog, v) {
        let where_ = if prior {
            "Its last-applied manifest uses"
        } else {
            "Served as"
        };
        let version = format!("{}/{}", val(info, "group"), val(info, "version"));
        let tip = format!(
            "{where_} {} · {} · Open Upgrade readiness",
            version.trim_start_matches('/'),
            val(info, "hint")
        );
        body = body.child(
            area("inspect-deprecated", "Deprecated API", p)
                .w_full()
                .h(25.)
                .px(8.)
                .fill(p.orange.alpha(0.12))
                .child(label("Deprecated API", 12., 550., p.orange))
                .help(tip)
                .on_press(|s: &mut Workspace| s.open_panel(Upgrade)),
        )
    }
    let Some(scope) = Scope::from_resource(&s.desk.current().cluster, v) else {
        return body;
    };
    if state.scope.as_ref() != Some(&scope) {
        return body;
    }
    let group = if scope.sizing {
        "sizing-report"
    } else {
        "certificates"
    };
    let title = if scope.sizing {
        "Rightsizing"
    } else {
        "Certificate"
    };
    body = body.child(
        area(format!("inspect-group-{group}"), title, p)
            .w_full()
            .h(30.)
            .gap(7.)
            .child(label(
                if s.section_open(group) { "⌄" } else { "›" },
                12.,
                500.,
                p.sub,
            ))
            .child(label(title, 12., 600., p.fg))
            .on_press(move |s: &mut Workspace| s.toggle_section(group)),
    );
    if !s.section_open(group) {
        return body;
    }
    match state.answer.as_ref() {
        None => body.child(note("Loading…", p.sub)),
        Some(Err(e)) => body.child(note(e, p.red)).child(
            button("inspect-report-retry", "Retry", p).on_press(Workspace::retry_report_link),
        ),
        Some(Ok(data)) if scope.sizing => {
            if let Some(w) = scope.row(data) {
                let mut summary = card(p)
                    .child(label(val(w, "verdict"), 13., 600., p.fg))
                    .child(note(
                        format!(
                            "{} confidence · {} replicas",
                            val(w, "confidence"),
                            w["replicas"]
                        ),
                        p.sub,
                    ));
                for c in list(w, "containers") {
                    let cpu = &c["cpu"];
                    let mem = &c["memory"];
                    summary = summary.child(note(
                        format!(
                            "{} · CPU {:.0}m → {:.0}m · Memory {:.0}Mi → {:.0}Mi",
                            val(c, "container"),
                            cpu["request"].as_f64().unwrap_or_default() * 1000.,
                            cpu["recommended"].as_f64().unwrap_or_default() * 1000.,
                            mem["request"].as_f64().unwrap_or_default() / 1048576.,
                            mem["recommended"].as_f64().unwrap_or_default() / 1048576.
                        ),
                        p.sub,
                    ));
                }
                body = body.child(summary.child(
                    button("inspect-sizing-evidence", "View evidence", p).on_press(
                        move |s: &mut Workspace| {
                            if s.report_links.scope.as_ref() != Some(&scope)
                                || s.panel.page != Closed
                            {
                                return;
                            }
                            let Some(Ok(d)) = &s.report_links.answer else {
                                return;
                            };
                            let Some(current) = scope.row(d) else { return };
                            let Some(index) = list(d, "workloads")
                                .iter()
                                .position(|x| std::ptr::eq(x, current))
                            else {
                                return;
                            };
                            let mut panel = Panel::default();
                            panel.page = Rightsizing;
                            panel.cluster = scope.cluster.clone();
                            panel.metric = "balanced".into();
                            panel.range = "14d".into();
                            panel.data = serde_json::json!({"data":d});
                            s.panel = panel;
                            s.cost_evidence(index)
                        },
                    ),
                ));
            } else {
                body = body
                    .child(note(
                        match val(data, "status") {
                            "computing" => "Analysing 14 days of usage history…",
                            "ready" => "No running pods for this workload in the latest report.",
                            _ => "Usage history unavailable.",
                        },
                        p.sub,
                    ))
                    .child(
                        button("inspect-sizing-open", "Open Rightsizing", p)
                            .on_press(|s: &mut Workspace| s.open_panel(Rightsizing)),
                    )
            }
            body
        }
        Some(Ok(data)) => {
            if list(data, "certificates").is_empty() {
                body = body.child(note("No certificates for this resource.", p.sub))
            }
            for (index, cert) in list(data, "certificates").iter().enumerate() {
                body = body.child(certificate::detail(cert, data, index, true, p))
            }
            for issue in list(data, "issues")
                .iter()
                .filter(|x| val(x, "certificateId").is_empty())
            {
                body = body.child(note(val(issue, "message"), p.orange))
            }
            body.child(
                button("inspect-certificates", "Open certificates", p).on_press(
                    move |s: &mut Workspace| {
                        s.open_panel(Certificates);
                        if s.panel.page == Certificates {
                            s.panel.filter = TextEdit::new(&scope.name)
                        }
                    },
                ),
            )
        }
    }
}
#[path = "certificate.rs"]
mod certificate;
#[cfg(test)]
#[path = "reports_security_tests.rs"]
mod tests;
#[path = "upgrade.rs"]
mod upgrade;

pub(super) fn render(f: &Panel, p: P) -> El {
    if f.page == Certificates {
        certificate::render(f, p)
    } else {
        upgrade::render(f, p)
    }
}

fn failure(f: &Panel, loading: &str, p: P) -> El {
    if f.pending.is_some() {
        return fill().center().child(label(loading, 13., 500., p.sub));
    }
    fill()
        .center()
        .child(button("report-retry", "Try again", p).on_press(Workspace::panel_refresh))
}

fn fix(key: &str, title: &str, r: &Value, text: String, p: P) -> El {
    // Attach resource identity only, never Secret data, PEM material or manifests.
    let target = serde_json::json!({"name":r["name"],"namespace":r["namespace"],"kind":r["kind"],"apiVersion":r["apiVersion"]});
    button(key, title, p).on_press(move |s: &mut Workspace| {
        if !matches!(s.panel.page, Upgrade | Certificates)
            || s.panel.pending.is_some()
            || s.panel.cluster != s.desk.current().cluster
        {
            return;
        }
        s.open_target(Chat, target.clone());
        if s.panel.page == Chat {
            s.panel.fix_mode = Some(actions::FixMode::Code);
            s.panel.first = TextEdit::new(&text)
        }
    })
}
