use super::*;
const STATUSES: [(&str, &str); 6] = [
    ("automated-fail", "Fail"),
    ("automated-pass", "Pass"),
    ("manual", "Manual"),
    ("not-visible", "Not visible"),
    ("provider-responsibility", "Provider"),
    ("error", "Error"),
];
fn tone(status: &str, p: P) -> Color {
    match status {
        "automated-pass" => p.green,
        "automated-fail" => p.red,
        "manual" => p.blue,
        "error" => p.orange,
        _ => p.sub,
    }
}
fn control_matches(c: &Value, filter: &str, h: &actions::health_state::State) -> bool {
    (h.statuses.is_empty() || h.statuses.contains(val(c, "status")))
        && (h.section.is_empty() || h.section == val(c, "section"))
        && (!h.scored_only || c["scored"] == true)
        && ["id", "title", "description", "message"]
            .iter()
            .any(|key| val(c, key).to_lowercase().contains(filter))
}
fn reset(s: &mut Workspace) {
    s.panel.filter = TextEdit::default();
    s.health.statuses.clear();
    s.health.sections.clear();
    s.health.section.clear();
    s.health.scored_only = false;
    s.health.control = None;
}
fn detail(c: &Value, p: P) -> El {
    let mut body = col()
        .key("cis-detail")
        .w_full()
        .gap(6.)
        .padding(10.)
        .fill(p.ctrl)
        .radius(7.);
    for (key, name) in [
        ("description", ""),
        ("message", "Evidence"),
        ("manualCheck", "Check by hand"),
        ("remediation", "Remediation"),
    ] {
        if !val(c, key).is_empty() {
            if !name.is_empty() {
                body = body.child(label(name, 12., 600., p.fg))
            }
            body = body.child(para(val(c, key), p.sub));
        }
    }
    for value in list(c, "values") {
        body = body.child(para(
            format!(
                "{}  {}  ·  {}",
                val(value, "name"),
                val(value, "value"),
                val(value, "source")
            ),
            if value["ok"] == true {
                p.green
            } else {
                p.orange
            },
        ));
    }
    for value in list(c, "nodeGroups") {
        let nodes = list(value, "nodes")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        body = body.child(para(
            format!(
                "{} · {} · {} of {} nodes · {nodes}  {}",
                val(value, "pool"),
                val(value, "value"),
                list(value, "nodes").len(),
                value["totalNodes"],
                val(value, "error")
            ),
            p.sub,
        ));
    }
    for (n, item) in list(c, "resources").iter().enumerate() {
        body = body.child(bar().child(open_target(&format!("cis-resource-{n}"), item, p)))
    }
    if c["resourcesTotal"].as_u64().unwrap_or_default() > list(c, "resources").len() as u64 {
        body = body.child(para(
            format!(
                "Showing {} of {} resources",
                list(c, "resources").len(),
                c["resourcesTotal"]
            ),
            p.sub,
        ))
    }
    if c["disagreement"] == true {
        body = body.child(para(
            "Scanner results disagree with the built-in check.",
            p.orange,
        ))
    }
    for scan in list(c, "scanners") {
        body = body.child(para(
            format!(
                "{} · {} · {}  {}",
                val(scan, "source"),
                val(scan, "status"),
                val(scan, "report"),
                val(scan, "detail")
            ),
            p.sub,
        ));
    }
    if !val(c, "snippet").is_empty() {
        body = body.child(
            mono(val(c, "snippet"), 12., 400., p.fg)
                .wrap()
                .selectable(true)
                .w_full(),
        );
    }
    body
}

pub(in crate::view::panels::reports) fn cis(s: &Workspace, p: P) -> El {
    let h = &s.health;
    let data = if scope(s) {
        h.data("cis")
    } else {
        &Value::Null
    };
    let mut head = bar()
        .h(86.)
        .child(parts::score_ring(
            "cis-score",
            "CIS compliance",
            &data["score"],
            84.,
            p,
        ))
        .child(
            button("cis-back", "Back to Audit", p).on_press(|s: &mut Workspace| {
                reset(s);
                s.panel.section = "findings".into();
                if s.panel.data.is_null() {
                    s.panel_load()
                }
            }),
        )
        .child(label("CIS compliance", 14., 600., p.fg))
        .child(space());
    if !list(data, "profiles").is_empty() {
        head = head.child(
            button("cis-profile", val(&data["profile"], "title"), p)
                .on_press(|s: &mut Workspace| s.health.show_profiles = !s.health.show_profiles),
        );
    }
    let provider = &data["provider"];
    if provider.is_object() {
        let text = format!(
            "{} {}",
            val(provider, "distribution"),
            val(provider, "version")
        );
        head = head.child(
            button("cis-provider", text.trim(), p)
                .help("How the provider was detected")
                .on_press(|s: &mut Workspace| s.health.provider = !s.health.provider),
        );
    }
    let mut body = fill().key("cis-view").gap(5.).child(head);
    if h.show_profiles {
        let mut choices = col().w_full().gap(4.);
        for (n, profile) in list(data, "profiles").iter().enumerate() {
            let id = val(profile, "id").to_owned();
            let text = format!("{} · {}", val(profile, "title"), val(profile, "version"));
            choices = choices.child(
                button(&format!("cis-profile-{n}"), &text, p)
                    .help(val(profile, "description").to_owned())
                    .on_press(move |s: &mut Workspace| {
                        reset(s);
                        s.health.show_profiles = false;
                        s.health.profile = id.clone();
                        s.health_cis(true);
                    }),
            );
        }
        return body.child(fill().scroll(Default::default()).child(choices));
    }
    if h.provider {
        let mode = if provider["managedControlPlane"] == true {
            "managed control plane"
        } else if provider["controlPlaneVisible"] == true {
            "control plane visible"
        } else {
            "self-managed"
        };
        body = body.child(
            para(
                format!(
                    "Provider detection · {:.0}% confidence · {mode}",
                    provider["confidence"].as_f64().unwrap_or_default() * 100.
                ),
                p.sub,
            )
            .key("cis-provider-details"),
        );
        for item in list(provider, "evidence") {
            body = body.child(para(
                item.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| item.to_string()),
                p.sub,
            ))
        }
    }
    if let Some(info) = show_slot(s, "cis", p) {
        body = body.child(info)
    }
    if data.is_null() {
        return body.child(para(
            if s.demo {
                "No CIS report in the offline demo."
            } else {
                "No benchmark available. Refresh to retry."
            },
            p.sub,
        ));
    }
    let mut bar1 = bar();
    for (id, name) in STATUSES {
        let count = data["counts"][id].as_u64().unwrap_or_default();
        bar1 = bar1.child(
            button(&format!("cis-{id}"), &format!("{name}  {count}"), p)
                .fill(if h.statuses.contains(id) {
                    p.blue.alpha(0.35)
                } else {
                    p.ctrl
                })
                .on_press(move |s: &mut Workspace| {
                    if !s.health.statuses.remove(id) {
                        s.health.statuses.insert(id.into());
                    }
                }),
        );
    }
    body = body.child(bar1).child(
        bar()
            .child(
                field(&s.panel.filter, "cis-search", "Search controls", p, 29.)
                    .grow(1.)
                    .on_edit(|s: &mut Workspace| &mut s.panel.filter),
            )
            .child(
                button("cis-scored", "Scored only", p)
                    .fill(if h.scored_only {
                        p.blue.alpha(0.35)
                    } else {
                        p.ctrl
                    })
                    .on_press(|s: &mut Workspace| s.health.scored_only = !s.health.scored_only),
            )
            .child(button("cis-reset", "Clear filters", p).on_press(reset)),
    );
    let mut rows = col().w_full().gap(4.);
    for note in list(data, "notes") {
        rows = rows.child(para(val(note, "text"), p.orange))
    }
    let mut sections = bar().h(50.);
    for section in list(data, "sections") {
        let id = val(section, "id").to_owned();
        sections = sections.child(
            area(format!("cis-section-{id}"), &id, p)
                .gap(4.)
                .px(5.)
                .h(48.)
                .child(parts::score_ring(
                    &format!("cis-score-{id}"),
                    val(section, "title"),
                    &section["score"],
                    44.,
                    p,
                ))
                .child(label(&id, 12., 500., p.fg))
                .help(val(section, "title").to_owned())
                .fill(if h.section == id {
                    p.blue.alpha(0.35)
                } else {
                    p.ctrl
                })
                .on_press(move |s: &mut Workspace| {
                    if s.health.section == id {
                        s.health.section.clear()
                    } else {
                        s.health.section = id.clone()
                    }
                }),
        )
    }
    if !list(data, "sections").is_empty() {
        rows = rows.child(sections)
    }
    let search = s.panel.filter.text.trim().to_lowercase();
    let mut groups: Vec<(&str, Vec<&Value>)> = vec![];
    for c in list(data, "controls")
        .iter()
        .filter(|v| control_matches(v, &search, h))
    {
        let id = val(c, "subsection");
        if let Some((_, items)) = groups.iter_mut().find(|(k, _)| *k == id) {
            items.push(c)
        } else {
            groups.push((id, vec![c]))
        }
    }
    if groups.is_empty() {
        rows = rows.child(parts::empty(
            "cis-empty",
            "No controls match the filter.",
            "",
            Some(button("cis-empty-clear", "Clear filters", p).on_press(reset)),
            p,
        ))
    }
    for (group, items) in groups {
        let quiet = items
            .iter()
            .all(|c| matches!(val(c, "status"), "not-visible" | "provider-responsibility"));
        let collapsed = quiet != h.sections.contains(group);
        let caption = format!(
            "{}    {}   ·   {}",
            group,
            first(items[0], &["subsectionTitle", "sectionTitle"]),
            items.len()
        );
        let target = group.to_string();
        rows = rows.child(
            area(format!("cis-group-{group}"), &caption, p)
                .h(32.)
                .w_full()
                .gap(8.)
                .px(8.)
                .fill(p.ctrl)
                .child(pic(
                    if collapsed { &i::RIGHT } else { &i::DOWN },
                    13.,
                    p.sub,
                ))
                .child(label(&caption, 12., 600., p.fg))
                .on_press(move |s: &mut Workspace| {
                    if !s.health.sections.remove(&target) {
                        s.health.sections.insert(target.clone());
                    }
                }),
        );
        if collapsed {
            continue;
        }
        for c in items {
            let id = val(c, "id").to_owned();
            let open = h.control.as_ref() == Some(&id);
            let name = val(c, "title");
            let status = val(c, "status");
            let text = STATUSES
                .iter()
                .find(|(k, _)| *k == status)
                .map_or(status, |(_, n)| *n);
            rows = rows.child(
                area(format!("cis-control-{id}"), name, p)
                    .w_full()
                    .h(42.)
                    .px(10.)
                    .gap(9.)
                    .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 12., p.sub))
                    .child(mono(&id, 12., 500., p.sub).w(58.))
                    .child(
                        label(name, 12.5, 500., p.fg)
                            .grow(1.)
                            .min_w(0.)
                            .help(name.to_owned()),
                    )
                    .child(label(text, 12., 500., tone(status, p)))
                    .on_press(move |s: &mut Workspace| {
                        s.health.control = (!open).then(|| id.clone())
                    }),
            );
            if open {
                rows = rows.child(detail(c, p))
            }
        }
    }
    body.child(fill().scroll(Default::default()).child(rows))
}
