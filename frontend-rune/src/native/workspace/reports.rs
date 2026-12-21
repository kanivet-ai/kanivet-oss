//! Native views of the reports served by Kanivet's shared Go services.
use super::*;

fn first<'a>(item: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .map(|k| val(item, k))
        .find(|v| !v.is_empty())
        .unwrap_or_default()
}
fn status(value: &str, p: P) -> Color {
    match value {
        "deployed" | "ready" | "ok" | "valid" | "healthy" => p.green,
        "error" | "expired" | "critical" | "failed" | "blocker" => p.red,
        "warning" | "expiring" | "warn" => p.orange,
        _ => p.sub,
    }
}
fn section(name: &str, key: &'static str, selected: &str, p: P) -> El {
    button(&format!("report-{key}"), name, p)
        .fill(if key == selected {
            p.blue.alpha(0.28)
        } else {
            p.ctrl
        })
        .on_press(move |s: &mut Workspace| {
            s.panel.section = key.into();
            s.panel.filter = TextEdit::default();
            s.panel.second = TextEdit::default();
            if s.panel.page == Helm {
                s.panel.data = Value::Null;
                s.panel_load()
            }
        })
}
fn choose(f: &Panel, p: P, options: &[(&str, &'static str)]) -> El {
    let key = if f.section.is_empty() {
        options[0].1
    } else {
        &f.section
    };
    let mut tabs = bar();
    for (name, value) in options {
        tabs = tabs.child(section(name, value, key, p))
    }
    tabs
}
fn description(v: &Value, p: P) -> El {
    let mut details = col().w_full().gap(4.).padding(10.).fill(p.ctrl).radius(6.);
    for (field, title) in [
        ("time", "Time"),
        ("lastTimestamp", "Last seen"),
        ("since", "Since"),
        ("updated", "Updated"),
        ("category", "Category"),
        ("rule", "Rule"),
        ("checkId", "Check"),
        ("container", "Container"),
        ("actor", "Actor"),
        ("source", "Source"),
        ("reason", "Reason"),
        ("issuer", "Issuer"),
        ("subject", "Subject"),
        ("notBefore", "Valid from"),
        ("notAfter", "Valid until"),
        ("fingerprintSha256", "Fingerprint"),
        ("keyAlgorithm", "Key"),
        ("signatureAlgorithm", "Signature"),
        ("appVersion", "App version"),
        ("removedIn", "Removed in"),
        ("replacement", "Replacement"),
        ("kubeletVersion", "Kubelet"),
    ] {
        let value = val(v, field);
        if !value.is_empty() {
            details = details.child(line(title, value, p))
        }
    }
    for (key, title) in [
        ("sans", "DNS names"),
        ("fields", "Fields"),
        ("categories", "Categories"),
    ] {
        let values = list(v, key)
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if !values.is_empty() {
            details = details.child(line(title, values, p))
        }
    }
    for r in list(v, "usedBy").iter().chain(list(v, "affected")) {
        details = details.child(line("Resource", resource(r), p))
    }
    for key in [
        "explanation",
        "summary",
        "message",
        "hint",
        "parseError",
        "description",
        "detail",
        "fix",
    ] {
        let body = val(v, key);
        if !body.is_empty() {
            details = details.child(
                text(body.to_owned())
                    .wrap()
                    .w_full()
                    .font(TextStyle::new(13., 400.))
                    .color(p.fg),
            )
        }
    }
    details
}
fn resource(r: &Value) -> String {
    ["kind", "namespace", "name"]
        .iter()
        .map(|key| val(r, key))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}
pub(super) fn render(f: &Panel, p: P) -> El {
    let data = if f.page == Certificates {
        &f.data["data"]
    } else {
        &f.data
    };
    let mut body = fill().gap(8.);
    let default = match f.page {
        Issues => "issues",
        Audit => {
            body = body
                .child(label(
                    format!(
                        "Score {} / 100     ·     {} resources",
                        inventory::num(data, "score"),
                        inventory::num(data, "resources")
                    ),
                    14.,
                    600.,
                    p.fg,
                ))
                .child(choose(
                    f,
                    p,
                    &[
                        ("Findings", "findings"),
                        ("Checks", "checks"),
                        ("Namespaces", "namespaces"),
                    ],
                ));
            "findings"
        }
        Upgrade => {
            let mut select = bar().child(label(
                format!(
                    "Kubernetes {}     →    {}",
                    val(data, "currentVersion"),
                    val(data, "targetVersion")
                ),
                13.,
                600.,
                p.fg,
            ));
            for target in list(data, "availableTargets")
                .iter()
                .filter_map(Value::as_str)
                .take(6)
            {
                let value = target.to_owned();
                select = select.child(button(&format!("target-{target}"), target, p).on_press(
                    move |s: &mut Workspace| {
                        s.panel.namespace = value.clone();
                        s.panel.data = Value::Null;
                        s.panel.second = TextEdit::default();
                        s.panel_load()
                    },
                ))
            }
            body = body.child(select).child(choose(
                f,
                p,
                &[
                    ("Checks", "checks"),
                    ("APIs", "apis"),
                    ("Nodes", "nodes"),
                    ("CRDs", "crds"),
                ],
            ));
            "checks"
        }
        Certificates => "certificates",
        Helm if f.focus.is_empty() => "",
        Helm => {
            body = body
                .child(
                    bar()
                        .child(
                            button("all-releases", "All releases", p)
                                .on_press(|s: &mut Workspace| s.open_panel(Helm)),
                        )
                        .child(label(
                            format!("{}/{}", f.namespace, f.focus),
                            13.,
                            600.,
                            p.fg,
                        )),
                )
                .child(choose(
                    f,
                    p,
                    &[
                        ("History", "history"),
                        ("Values", "values"),
                        ("Manifest", "manifest"),
                    ],
                ));
            if f.section != "history" {
                let contents = if f.section == "manifest" {
                    val(data, "manifest").to_owned()
                } else {
                    serde_json::to_string_pretty(data).unwrap_or_default()
                };
                return body
                    .child(label(
                        "Release configuration may contain sensitive values.",
                        12.,
                        500.,
                        p.orange,
                    ))
                    .child(
                        fill()
                            .scroll(ScrollSpec {
                                stick_bottom: false,
                            })
                            .child(
                                text(contents)
                                    .wrap()
                                    .w_full()
                                    .font(TextStyle::new(12.5, 400.).mono())
                                    .color(p.fg),
                            ),
                    );
            }
            "entries"
        }
        Incidents => {
            body = body.child(label(
                "Opening this timeline starts local event history for the selected cluster.",
                12.,
                500.,
                p.sub,
            ));
            "entries"
        }
        _ => "entries",
    };
    let section = if f.section.is_empty() || f.page == Helm {
        default
    } else {
        &f.section
    };
    let mut warnings = list(data, "unavailable")
        .iter()
        .chain(list(data, "warnings"))
        .chain(list(data, "notes"))
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    if data["truncated"] == true || data["hasMore"] == true {
        warnings.push("Partial results")
    }
    if let Some(msg) = data["warning"].as_str().filter(|v| !v.is_empty()) {
        warnings.push(msg)
    }
    if !warnings.is_empty() {
        let msg = warnings.join("   ·   ");
        body = body.child(label(format!("Coverage    {msg}"), 12., 500., p.orange).help(msg))
    }
    let entries = if section.is_empty() {
        data.as_array().map(Vec::as_slice).unwrap_or_default()
    } else {
        list(data, section)
    };
    let q = f.filter.text.trim().to_lowercase();
    let mut results = col().w_full().gap(4.);
    let mut count = 0;
    for (n, v) in entries.iter().enumerate() {
        let obj = match f.page {
            Issues | Audit if v["resource"].is_object() => &v["resource"],
            Certificates => &v["owner"],
            Changes => &v["subject"],
            _ => v,
        };
        let severity = first(v, &["status", "severity", "source"]);
        let mut title = first(
            v,
            &[
                "title",
                "label",
                "checkId",
                "commonName",
                "kind",
                "node",
                "name",
                "namespace",
                "reason",
            ],
        )
        .to_owned();
        let mut subtitle = resource(obj);
        let mut side = first(
            v,
            &[
                "lastTimestamp",
                "time",
                "since",
                "updated",
                "category",
                "apiVersion",
            ],
        )
        .to_owned();
        match f.page {
            Helm => {
                let rev = inventory::num(v, "revision");
                if !f.focus.is_empty() {
                    title = format!("Revision {rev}")
                }
                subtitle = format!(
                    "{}    {} {}    ·    revision {rev}",
                    val(v, "namespace"),
                    val(v, "chart"),
                    val(v, "chartVersion")
                );
            }
            Audit if section == "checks" => {
                side = format!(
                    "{} failed    {} passed",
                    inventory::num(v, "failed"),
                    inventory::num(v, "passed")
                )
            }
            Audit if section == "namespaces" => {
                side = format!(
                    "Score {}    ·    {} resources",
                    inventory::num(v, "score"),
                    inventory::num(v, "resources")
                )
            }
            Certificates => {
                if title.is_empty() {
                    title = val(obj, "name").to_owned()
                }
                if v["notAfter"].is_string() || v["daysLeft"].is_number() {
                    side = format!("{} days left", v["daysLeft"])
                }
            }
            Incidents => title = val(v, "reason").to_owned(),
            _ => {}
        }
        if !q.is_empty()
            && !format!(
                "{title} {subtitle} {side} {severity} {} {} {} {} {}",
                val(v, "message"),
                val(v, "issuer"),
                val(v, "source"),
                val(v, "actor"),
                val(v, "summary")
            )
            .to_lowercase()
            .contains(&q)
        {
            continue;
        }
        count += 1;
        let token = format!("{section}-{n}");
        let open = f.second.text == token;
        let mut item = area(format!("report-row-{n}"), &title, p)
            .w_full()
            .h(51.)
            .gap(10.)
            .px(10.)
            .child(dot(7., status(severity, p)))
            .child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .gap(3.)
                    .child(label(&title, 13., 550., p.fg).help(title.clone()))
                    .child(label(&subtitle, 12., 400., p.sub).help(subtitle.clone())),
            )
            .child(label(side, 12., 400., p.sub))
            .child(label(severity, 12., 500., status(severity, p)).w(88.))
            .child(label(if open { "⌄" } else { "›" }, 14., 500., p.sub));
        if f.page == Helm && f.focus.is_empty() {
            let ns = val(v, "namespace").to_owned();
            let name = val(v, "name").to_owned();
            item = item.on_press(move |s: &mut Workspace| {
                s.panel.focus = name.clone();
                s.panel.namespace = ns.clone();
                s.panel.section = "history".into();
                s.panel.filter = TextEdit::default();
                s.panel.data = Value::Null;
                s.panel_load()
            })
        } else {
            item = item.on_press(move |s: &mut Workspace| {
                s.panel.second = if open {
                    TextEdit::default()
                } else {
                    TextEdit::new(&token)
                }
            })
        }
        results = results.child(item);
        if open {
            results = results.child(description(v, p))
        }
    }
    body.child(searchbar(f, p))
        .child(label(
            format!("{count} of {} results", entries.len()),
            12.,
            500.,
            p.sub,
        ))
        .child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(results),
        )
}
