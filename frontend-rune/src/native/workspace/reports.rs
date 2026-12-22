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
            if matches!(s.panel.page, Access | FinOps) {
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
// Match healthView.matchIssue, including group members whose names don't
// appear in the summary row. Search Issues supplies the unqualified reason.
fn matches_issue(v: &Value, query: &str, namespace: &str) -> bool {
    if !namespace.is_empty() && val(&v["resource"], "namespace") != namespace {
        return false;
    }
    let contains = |s: &str| s.to_lowercase().contains(query);
    query.is_empty()
        || ["title", "reason", "message", "virtualOwner"]
            .iter()
            .any(|k| contains(val(v, k)))
        || ["kind", "namespace", "name"]
            .iter()
            .any(|k| contains(val(&v["resource"], k)))
        || list(v, "affected").iter().any(|r| contains(val(r, "name")))
}

fn issue_namespaces(f: &Panel) -> Vec<&str> {
    let mut names = vec![""];
    names.extend(
        list(&f.data, "issues")
            .iter()
            .map(|v| val(&v["resource"], "namespace"))
            .filter(|v| !v.is_empty()),
    );
    names.sort_unstable();
    names.dedup();
    names
}

fn set_issue_namespace(f: &mut Panel, value: &str) {
    f.namespace = value.into();
    f.issue_namespace_menu = None;
    f.second = TextEdit::default();
}

fn issue_namespace_key(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let f = &mut s.panel;
    let Some(index) = f.issue_namespace_menu else {
        return false;
    };
    let names = issue_namespaces(f);
    let next = match e.key {
        Key::Up => index.saturating_sub(1),
        Key::Down => index + 1,
        Key::Enter => {
            let selected = names.get(index).copied().unwrap_or_default().to_owned();
            set_issue_namespace(f, &selected);
            return true;
        }
        Key::Escape => {
            f.issue_namespace_menu = None;
            return true;
        }
        _ => return false,
    }
    .min(names.len() - 1);
    f.issue_namespace_menu = Some(next);
    tx.scroll_into_view(format!("issue-option-{next}"));
    true
}

fn issue_namespace_button(f: &Panel, p: P) -> El {
    let name = if f.namespace.is_empty() {
        "All namespaces"
    } else {
        &f.namespace
    };
    area("issues-namespace", "Namespace", p)
        .h(29.)
        .w(162.)
        .px(10.)
        .gap(6.)
        .fill(p.ctrl)
        .child(
            label(name, 12.5, 500., p.fg)
                .grow(1.)
                .min_w(0.)
                .help(name.to_owned()),
        )
        .child(pic(&i::DOWN, 12., p.sub))
        .on_press(|s: &mut Workspace| {
            let f = &mut s.panel;
            f.issue_namespace_menu = if f.issue_namespace_menu.is_some() {
                None
            } else {
                Some(
                    issue_namespaces(f)
                        .iter()
                        .position(|v| *v == f.namespace)
                        .unwrap_or_default(),
                )
            };
        })
        .on_key_preview(issue_namespace_key)
        .on_focus_change(|s: &mut Workspace, focused, tx: &mut rune::Tx| {
            if !focused && !tx.focused().is_some_and(|k| k.starts_with("issue-option-")) {
                s.panel.issue_namespace_menu = None;
            }
        })
}

fn issue_namespace_options(f: &Panel, index: usize, p: P) -> El {
    let mut options = col().w_full();
    for (n, ns) in issue_namespaces(f).into_iter().enumerate() {
        let value = ns.to_owned();
        let name = if ns.is_empty() { "All namespaces" } else { ns };
        options = options.child(
            area(format!("issue-option-{n}"), name, p)
                .w_full()
                .h(28.)
                .px(8.)
                .fill(if n == index { p.hover } else { CLEAR })
                .child(
                    label(
                        name,
                        12.5,
                        500.,
                        if ns == f.namespace { p.blue } else { p.fg },
                    )
                    .help(name.to_owned()),
                )
                .on_press(move |s: &mut Workspace| set_issue_namespace(&mut s.panel, &value))
                .on_key_preview(issue_namespace_key),
        );
    }
    col()
        .key("issues-namespaces")
        .absolute(207., 35.)
        .w(196.)
        .padding(5.)
        .max_h(206.)
        .fill(p.card)
        .border(1., p.line)
        .radius(9.)
        .box_shadow(tab_shadow(true, p))
        .child(
            col()
                .w_full()
                .min_h(0.)
                .shrink()
                .max_h(196.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(options),
        )
}

fn issue_toolbar(f: &Panel, p: P) -> El {
    let mut toolbar = bar()
        .child(
            search(
                field(&f.filter, "panel-filter", "Filter issues", p, 29.)
                    .label("Filter issues")
                    .on_edit(|s: &mut Workspace| &mut s.panel.filter),
                p,
                29.,
            )
            .w(200.)
            .min_w(0.)
            .shrink(),
        )
        .child(issue_namespace_button(f, p));
    if !f.filter.text.is_empty() || !f.namespace.is_empty() {
        toolbar = toolbar.child(button("issues-clear", "Clear filters", p).on_press(
            |s: &mut Workspace| {
                s.panel.filter = TextEdit::default();
                set_issue_namespace(&mut s.panel, "");
            },
        ));
    }
    toolbar
        .child(button("issues-audit", "Audit", p).on_press(|s: &mut Workspace| s.open_panel(Audit)))
}

const ISSUE_GROUPS: [(&str, &str); 4] = [
    ("critical", "Critical"),
    ("warning", "Warning"),
    ("info", "Info"),
    ("other", "Other"),
];

fn issue_group_header(key: &'static str, title: &str, count: usize, hidden: bool, p: P) -> El {
    area(format!("issues-group-{key}"), &format!("{title} {count}"), p)
        .w_full()
        .h(30.)
        .gap(7.)
        .px(8.)
        .child(pic(if hidden { &i::RIGHT } else { &i::DOWN }, 12., p.sub))
        .child(dot(
            7.,
            if key == "info" {
                p.blue
            } else {
                status(key, p)
            },
        ))
        .child(label(title, 13., 600., p.fg))
        .child(label(count.to_string(), 12., 500., p.dim))
        .on_press(move |s: &mut Workspace| {
            let hidden = &mut s.panel.issue_hidden;
            if !hidden.remove(key) {
                hidden.insert(key);
            }
        })
}

fn issue_row(n: usize, v: &Value, f: &Panel, p: P) -> El {
    // IDs survive refreshes which insert more severe issues before this one.
    let token = if val(v, "id").is_empty() {
        format!("row-{n}")
    } else {
        format!("id-{}", val(v, "id"))
    };
    let open = f.second.text == token;
    let title = first(v, &["title", "reason", "message"]);
    let subtitle = resource(&v["resource"]);
    let severity = val(v, "severity");
    let mut main = row()
        .w_full()
        .gap(8.)
        .center_y()
        .child(label(title, 13., 550., p.fg).help(title.to_owned()));
    for key in ["trend", "virtualOwner", "reason", "source"] {
        let v = val(v, key);
        if !v.is_empty() && (key != "source" || v == "event") {
            main = main.child(label(v, 12., 400., p.sub).help(v.to_owned()));
        }
    }
    let mut item = area(format!("report-row-{n}"), title, p)
        .w_full()
        .h(51.)
        .gap(9.)
        .px(10.)
        .child(dot(
            7.,
            if severity == "info" {
                p.blue
            } else {
                status(severity, p)
            },
        ))
        .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 12., p.sub))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(3.)
                .child(main)
                .child(label(&subtitle, 12., 400., p.sub).help(subtitle)),
        );
    let since = val(v, "since");
    if inventory::timestamp(since) >= 315532800 {
        item = item.child(
            label(
                inventory::age(inventory::timestamp(since)),
                12.,
                400.,
                p.sub,
            )
            .help(since.to_owned()),
        );
    }
    let mut block = col()
        .w_full()
        .child(item.on_press(move |s: &mut Workspace| {
            s.panel.second = if open {
                TextEdit::default()
            } else {
                TextEdit::new(&token)
            };
        }));
    if open {
        block = block.child(description(v, p).key(format!("issue-details-{n}")));
    }
    block
}

fn issues(f: &Panel, p: P) -> El {
    let entries = list(&f.data, "issues");
    let q = f.filter.text.to_lowercase();
    let mut grouped: [Vec<(usize, &Value)>; 4] = Default::default();
    let mut matched = 0;
    for (n, v) in entries.iter().enumerate() {
        if matches_issue(v, &q, &f.namespace) {
            let group = ISSUE_GROUPS
                .iter()
                .position(|(key, _)| *key == val(v, "severity"))
                .unwrap_or(3);
            grouped[group].push((n, v));
            matched += 1;
        }
    }
    let mut body = fill().gap(8.).child(issue_toolbar(f, p));
    let summary = &f.data["summary"];
    let mut caption = if summary.is_object() {
        format!(
            "{} open · {} critical · {} warning",
            inventory::num(summary, "total"),
            inventory::num(summary, "critical"),
            inventory::num(summary, "warning")
        )
    } else {
        f.cluster.clone()
    };
    if !q.is_empty() || !f.namespace.is_empty() {
        caption.push_str(&format!(" · {matched} matching"));
    }
    body = body.child(label(caption, 12.5, 400., p.sub));
    if !f.error.is_empty() {
        let mut alert = bar().key("issues-error").role("alert");
        let title = if f.data.is_null() {
            "Try again"
        } else {
            alert = alert.child(label(
                "Update failed · showing the last successful check.",
                12.5,
                500.,
                p.orange,
            ));
            "Retry"
        };
        body = body.child(
            alert.child(button("issues-retry", title, p).on_press(Workspace::panel_refresh)),
        );
    }
    let unavailable = list(&f.data, "unavailable")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if !unavailable.is_empty() {
        body = body.child(
            label(format!("Not checked · {unavailable}"), 12., 500., p.orange)
                .help(unavailable.clone()),
        );
    }
    let mut results = col().w_full().gap(4.);
    if matched == 0 {
        let (key, title) = if f.data.is_null() && !f.error.is_empty() {
            ("issues-load-error", "Could not load issues")
        } else if entries.is_empty() {
            ("issues-empty", "No issues in checked resources")
        } else {
            ("issues-no-matches", "No issue matches the filter")
        };
        results = results.child(label(title, 13., 500., p.sub).key(key).h(32.));
        if key == "issues-empty" {
            let detail = if !f.error.is_empty() || !unavailable.is_empty() {
                "Coverage is incomplete."
            } else {
                "No rule matched at the last successful check."
            };
            results = results.child(label(detail, 12., 400., p.sub));
        }
    }
    for ((key, title), items) in ISSUE_GROUPS.into_iter().zip(grouped) {
        if items.is_empty() {
            continue;
        }
        let hidden = f.issue_hidden.contains(key);
        results = results.child(issue_group_header(key, title, items.len(), hidden, p));
        if !hidden {
            for (n, v) in items {
                results = results.child(issue_row(n, v, f, p));
            }
        }
    }
    body = body.child(
        fill()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(results),
    );
    if let Some(i) = f.issue_namespace_menu {
        body = body.child(issue_namespace_options(f, i, p));
    }
    body
}

pub(super) fn render(f: &Panel, p: P) -> El {
    let data = if matches!(f.page, Certificates | FinOps | Rightsizing) {
        &f.data["data"]
    } else {
        &f.data
    };
    let mut body = fill().gap(8.);
    let default = match f.page {
        Access => {
            body = body.child(choose(
                f,
                p,
                &[
                    ("Subjects", "subjects"),
                    ("Risks", "risks"),
                    ("My access", "self"),
                    ("Who can", "who-can"),
                    ("Can I", "can-i"),
                ],
            ));
            if matches!(f.section.as_str(), "who-can" | "can-i") {
                body = body.child(
                    bar()
                        .child(input(&f.first, "access-verb", "Verb, e.g. get", p))
                        .child(
                            field(&f.doc, "access-resource", "Resource, e.g. pods", p, 29.)
                                .grow(1.)
                                .on_edit(|s: &mut Workspace| &mut s.panel.doc),
                        )
                        .child(
                            field(&f.filter, "access-namespace", "Namespace", p, 29.)
                                .grow(1.)
                                .on_edit(|s: &mut Workspace| &mut s.panel.filter),
                        )
                        .child(primary("access-query", "Check", p, false).on_press(
                            |s: &mut Workspace| {
                                s.panel.namespace = s.panel.filter.text.trim().to_owned();
                                s.panel_load()
                            },
                        )),
                );
            }
            if matches!(f.section.as_str(), "who-can" | "can-i" | "self" | "subject") {
                return body.child(inspect(data, p));
            }
            "subjects"
        }
        FinOps => {
            let summary = &data["summary"];
            if let Some(cost) = summary["monthlyCost"].as_f64() {
                body = body.child(label(
                    format!(
                        "Estimated monthly cost   $ {cost:.2}     ·     {} nodes     ·     {} pods",
                        inventory::num(summary, "nodeCount"),
                        inventory::num(summary, "podCount")
                    ),
                    15.,
                    600.,
                    p.fg,
                ));
            }
            body = body.child(choose(
                f,
                p,
                &[
                    ("Namespaces", "namespaces"),
                    ("Nodes", "nodes"),
                    ("Pods", "pods"),
                    ("Workloads", "workloads"),
                    ("Recommendations", "recommendations"),
                ],
            ));
            "namespaces"
        }
        Rightsizing => {
            let mut profiles = bar();
            for choice in ["conservative", "balanced", "aggressive", "7d", "14d", "28d"] {
                let selected = f.metric == choice || f.range == choice;
                profiles = profiles.child(
                    button(&format!("sizing-{choice}"), choice, p)
                        .fill(if selected { p.blue.alpha(0.28) } else { p.ctrl })
                        .on_press(move |s: &mut Workspace| {
                            if choice.ends_with('d') && choice.as_bytes()[0].is_ascii_digit() {
                                s.panel.range = choice.into()
                            } else {
                                s.panel.metric = choice.into()
                            }
                            s.panel.second = TextEdit::default();
                            s.panel_load()
                        }),
                );
            }
            body = body.child(profiles);
            if let Some(reason) = data["message"].as_str() {
                body = body.child(label(reason, 12., 500., p.sub))
            }
            "workloads"
        }
        Issues => return issues(f, p),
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
    let section = if f.section.is_empty() {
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
    let entries = if section.is_empty() || data.is_array() {
        data.as_array().map(Vec::as_slice).unwrap_or_default()
    } else {
        list(data, section)
    };
    let q = f.filter.text.trim().to_lowercase();
    let mut results = col().w_full().gap(4.);
    let mut count = 0;
    for (n, v) in entries.iter().enumerate() {
        let obj = match f.page {
            Access if v["subject"].is_object() => &v["subject"],
            Audit if v["resource"].is_object() => &v["resource"],
            Certificates => &v["owner"],
            Changes => &v["subject"],
            _ => v,
        };
        let severity = first(v, &["status", "severity", "source", "verdict"]);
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
            Access => {
                title = first(obj, &["name", "title", "reason", "kind", "id", "rule"]).to_owned();
                if let Some(n) = v["bindings"].as_u64() {
                    side = format!("{n} bindings")
                }
                if title.is_empty() {
                    title = first(v, &["message", "description", "risk"]).to_owned()
                }
            }
            Rightsizing => {
                title = val(v, "name").to_owned();
                side = val(v, "confidence").into()
            }
            FinOps => {
                title = first(
                    v,
                    &[
                        "nodeName",
                        "podName",
                        "workloadName",
                        "resource",
                        "name",
                        "namespace",
                        "type",
                    ],
                )
                .to_owned();
                subtitle = first(v, &["description", "instanceType", "kind", "namespace"]).into();
                if let Some(cost) = v["monthlyCost"].as_f64() {
                    side = format!("$ {cost:.2} / mo");
                }
                if v["priceMissing"] == true {
                    side = "Price unavailable".into()
                }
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
        if f.page == Access && section == "subjects" {
            let target = v["subject"].clone();
            item = item.on_press(move |s: &mut Workspace| {
                s.panel.section = "subject".into();
                s.panel.target = target.clone();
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
            results = results.child(if matches!(f.page, FinOps | Rightsizing | Access) {
                inspect(v, p).h(212.)
            } else {
                description(v, p)
            })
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

fn inspect(data: &Value, p: P) -> El {
    let mut list = col().w_full().gap(4.);
    if !data.is_null() {
        for value in serde_json::to_string_pretty(data)
            .unwrap_or_default()
            .lines()
        {
            list = list.child(mono(value, 12., 400., p.fg).help(value.to_string()))
        }
    }
    fill()
        .fill(p.bg)
        .padding(10.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(list)
}

#[cfg(test)]
mod issue_tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use rune::KeyEvent;
    use serde_json::json;

    fn sample() -> rune::Runtime<Workspace> {
        let mut rt = setup("pods");
        rt.update(|s,_| {
            s.open_panel(Issues);
            s.panel.data=json!({
                "summary":{"total":4,"critical":1,"warning":2,"info":1},
                "issues":[
                    {"id":"event","title":"Node warning","severity":"warning","resource":{"kind":"Node","name":"worker"}},
                    {"id":"rollout","title":"Rollout","severity":"info","resource":{"kind":"Deployment","name":"api","namespace":"shop"}},
                    {"id":"alert","title":"Crash","reason":"CrashLoopBackOff","severity":"critical","resource":{"kind":"Pod","name":"api","namespace":"alpha"}},
                    {"id":"probe","title":"Failed probe","severity":"warning","resource":{"kind":"Pod","name":"api","namespace":"shop"}}
                ]
            });
        });
        settle(&mut rt);
        rt
    }

    #[test]
    fn namespace_choices_match_primary_resource_and_combine_with_query() {
        let mut rt = sample();
        assert_eq!(issue_namespaces(&rt.state.panel), ["", "alpha", "shop"]);
        input(&mut rt, "panel-filter", "crash");
        click(&mut rt, "issues-namespace");
        click(&mut rt, "issue-option-2");
        assert_eq!(rt.state.panel.namespace, "shop");
        assert!(rt.find("issues-namespaces").is_none());
        assert!(rt.find("issues-no-matches").is_some());
        assert!(rt.find("issues-group-critical").is_none());
        click(&mut rt, "issues-clear");
        assert!(rt.state.panel.namespace.is_empty());
        assert!(rt.state.panel.filter.text.is_empty());
        assert!(rt.find("report-row-0").is_some());
        click(&mut rt, "issues-namespace");
        rt.key(KeyEvent::from(Key::Down));
        settle(&mut rt);
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(rt.state.panel.namespace, "alpha");
        assert!(rt.find("report-row-2").is_some());
        assert!(rt.find("report-row-0").is_none());
        click(&mut rt, "issues-namespace");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("issues-namespaces").is_none());
        assert_eq!(rt.state.panel.page, Issues);
        assert_eq!(rt.state.panel.namespace, "alpha");
    }

    #[test]
    fn severity_groups_collapse_independently_and_refresh_keeps_identity() {
        let mut rt = sample();
        let critical = rt.find("issues-group-critical").unwrap().1;
        let warning = rt.find("issues-group-warning").unwrap().1;
        let info = rt.find("issues-group-info").unwrap().1;
        assert!(critical < warning && warning < info);
        click(&mut rt, "issues-group-warning");
        click(&mut rt, "issues-group-info");
        assert!(rt.find("report-row-0").is_none());
        assert!(rt.find("report-row-1").is_none());
        assert!(rt.find("report-row-3").is_none());
        assert!(rt.find("issues-no-matches").is_none());
        click(&mut rt, "issues-group-warning");
        assert!(rt.find("report-row-3").is_some());
        assert!(rt.find("report-row-1").is_none());
        click(&mut rt, "report-row-2");
        assert!(rt.find("issue-details-2").is_some());
        rt.update(|s, _| {
            s.panel.data["issues"].as_array_mut().unwrap().swap(0, 2);
            s.panel.error = "Refresh failed".into();
        });
        settle(&mut rt);
        assert!(rt.find("issue-details-0").is_some());
        assert!(rt.find("issue-details-2").is_none());
        assert!(rt.find("issues-retry").is_some());
        assert!(rt.find("issues-load-error").is_none());
        click(&mut rt, "issues-audit");
        assert_eq!(rt.state.panel.page, Audit);
        assert_eq!(rt.state.panel.cluster, "demo-west");
    }
}
