use super::*;

pub(super) fn matches_query(v: &Value, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty()
        || format!(
            "{} {} {}",
            val(v, "apiVersion"),
            val(v, "kind"),
            val(v, "replacement")
        )
        .to_lowercase()
        .contains(&q)
        || list(v, "resources").iter().any(|r| {
            format!(
                "{}/{} {}",
                val(r, "namespace"),
                val(r, "name"),
                val(r, "helmRelease")
            )
            .to_lowercase()
            .contains(&q)
        })
}
fn readiness(v: &Value, p: P) -> El {
    let summary = &v["summary"];
    let target = val(v, "targetVersion");
    let (heading, ink) = match val(summary, "verdict") {
        "ready" if target.is_empty() => ("No newer release".into(), p.sub),
        "ready" => (format!("Ready for {target}"), p.green),
        "blocked" => (format!("Not ready for {target}"), p.red),
        "warnings" => (format!("Review before upgrading to {target}"), p.orange),
        _ => ("Readiness unavailable".into(), p.sub),
    };
    let mut body = card(p).child(label(heading, 15., 600., ink));
    let path = list(v, "path")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(" → ");
    if !path.is_empty() {
        body = body.child(note(path, p.sub))
    }
    for msg in list(v, "notes").iter().filter_map(Value::as_str) {
        body = body.child(note(msg, p.orange))
    }
    body
}
fn affected(r: &Value, index: usize, p: P) -> El {
    let name = val(r, "name");
    let ns = val(r, "namespace");
    let label_ = if ns.is_empty() {
        name.into()
    } else {
        format!("{ns}/{name}")
    };
    let helm = val(r, "helmRelease");
    let source = match val(r, "source") {
        "live" => "Live".into(),
        "helm" => format!("Helm release {helm}"),
        _ => "last-applied".into(),
    };
    let mut body = row()
        .w_full()
        .h(32.)
        .gap(7.)
        .center_y()
        .child(dot(6., status(val(r, "severity"), p)))
        .child(label(&label_, 12., 500., p.fg).grow(1.).help(label_))
        .child(label(source, 11., 450., p.sub));
    if !val(r, "liveApiVersion").is_empty() || r["source"] == "live" {
        let mut target = r.clone();
        if !val(r, "liveApiVersion").is_empty() {
            target["apiVersion"] = r["liveApiVersion"].clone()
        }
        if let Some(btn) = link(&target, &format!("upgrade-resource-{index}"), p) {
            body = body.child(btn)
        }
    }
    let release_ns = val(r, "helmNamespace");
    if !helm.is_empty() && !release_ns.is_empty() {
        let target = serde_json::json!({"name":helm,"namespace":release_ns});
        body = body.child(
            button(&format!("upgrade-helm-{index}"), "Open release", p).on_press(
                move |s: &mut Workspace| {
                    if s.panel.page != Upgrade || s.desk.current().cluster != s.panel.cluster {
                        return;
                    }
                    let cluster = s.panel.cluster.clone();
                    s.panel = Panel::default();
                    s.panel.cluster = cluster;
                    s.panel.page = Helm;
                    s.helm_open(&target)
                },
            ),
        )
    }
    body
}
fn finding(v: &Value, p: P) -> El {
    let mut body = card(p);
    for key in ["detail", "message", "hint"] {
        if !val(v, key).is_empty() {
            body = body.child(note(val(v, key), p.sub))
        }
    }
    let mut labels = Vec::new();
    for (field, title) in [
        ("deprecatedIn", "Deprecated in"),
        ("removedIn", "Removed in"),
        ("replacement", "Use"),
        ("kubeletVersion", "Kubelet"),
        ("version", "Version"),
    ] {
        if !val(v, field).is_empty() {
            labels.push(format!("{title} {}", val(v, field)))
        }
    }
    if v["liveRequests"] == true {
        labels.push("Requested live".into())
    }
    if v["alreadyRemoved"] == true {
        labels.push("Already removed".into())
    }
    if !labels.is_empty() {
        body = body.child(note(labels.join(" · "), p.fg))
    }
    let resources = list(v, "resources");
    if !resources.is_empty() {
        let counts = ["live", "last-applied", "helm"]
            .map(|source| resources.iter().filter(|r| r["source"] == source).count());
        body = body.child(subtitle(
            &format!(
                "{} live objects · {} in last-applied · {} in Helm releases",
                counts[0], counts[1], counts[2]
            ),
            p,
        ));
        for (index, r) in resources.iter().enumerate() {
            body = body.child(affected(r, index, p))
        }
        let selected = &resources[0];
        let to = val(v, "replacement");
        let text = format!(
            "Migrate {} {} off the deprecated API {}{}. Update the manifest (or chart/Kustomize source) and any field changes the new version needs.",
            val(v, "kind"),
            resource(selected),
            val(v, "apiVersion"),
            if to.is_empty() {
                String::new()
            } else {
                format!(" to {to}")
            }
        );
        body = body.child(fix("upgrade-migrate", "Migrate with AI", selected, text, p));
    }
    if !val(v, "node").is_empty() {
        let node = serde_json::json!({"kind":"Node","apiVersion":"v1","name":v["node"]});
        if let Some(btn) = link(&node, "upgrade-node", p) {
            body = body.child(btn)
        }
    }
    body
}

pub(super) fn render(f: &Panel, p: P) -> El {
    let d = &f.data;
    if d.is_null() {
        return failure(f, "Scanning APIs, annotations and Helm releases…", p);
    }
    let mut toolbar = strip().child(
        label(
            format!("Kubernetes {}  →", val(d, "currentVersion")),
            13.,
            600.,
            p.fg,
        )
        .help(val(d, "serverGitVersion").to_owned()),
    );
    for t in list(d, "availableTargets").iter().filter_map(Value::as_str) {
        let target = t.to_owned();
        toolbar = toolbar.child(
            pill(&format!("target-{t}"), t, t == val(d, "targetVersion"), p).on_press(
                move |s: &mut Workspace| {
                    if s.panel.pending.is_some() {
                        return;
                    }
                    s.panel.namespace = target.clone();
                    s.panel.second = TextEdit::default();
                    s.panel_load()
                },
            ),
        )
    }
    toolbar =
        toolbar.child(button("upgrade-recheck", "Recheck", p).on_press(Workspace::panel_refresh));
    let mut content = col().w_full().gap(8.).child(controls(toolbar));
    if !f.error.is_empty() {
        content = content.child(note(
            format!(
                "Scan failed · showing previous results for {}",
                val(d, "targetVersion")
            ),
            p.orange,
        ))
    }
    content = content.child(readiness(d, p));
    let mut filters = strip();
    for (key, name, field) in [
        ("", "All", ""),
        ("blocker", "Blockers", "blockers"),
        ("warning", "Warnings", "warnings"),
        ("info", "Info", "infos"),
    ] {
        let n = inventory::num(&d["summary"], field);
        let caption = if key.is_empty() {
            name.into()
        } else {
            format!("{name}  {n}")
        };
        let active = f.reports.status == key;
        let id = if key.is_empty() { "all" } else { key };
        filters = filters.child(
            pill(&format!("upgrade-{id}"), &caption, active, p).on_press(
                move |s: &mut Workspace| {
                    s.panel.reports.status = if active { "" } else { key };
                    s.panel.second = TextEdit::default();
                    if s.panel.section.is_empty() || s.panel.section == "checks" {
                        s.panel.section = "apis".into()
                    }
                },
            ),
        )
    }
    filters = filters.child(label(
        format!("{} unused APIs", inventory::num(&d["summary"], "ok")),
        12.,
        500.,
        p.sub,
    ));
    content = content
        .child(controls(filters))
        .child(searchbar(f, p))
        .child(choose(
            f,
            p,
            &[
                ("Checks", "checks"),
                ("APIs", "apis"),
                ("Nodes", "nodes"),
                ("CRDs", "crds"),
            ],
        ));
    let tab = if f.section.is_empty() {
        "checks"
    } else {
        &f.section
    };
    if tab == "nodes" {
        let n = &d["nodeSummary"];
        content = content.child(note(
            format!(
                "{} nodes · Kubelets {} – {} · Maximum skew {}",
                inventory::num(n, "total"),
                val(n, "minKubelet"),
                val(n, "maxKubelet"),
                inventory::num(n, "maxSkew")
            ),
            p.sub,
        ))
    }
    let mut count = 0;
    for (i, v) in list(d, tab).iter().enumerate() {
        if tab != "checks" && !f.reports.status.is_empty() && v["severity"] != f.reports.status {
            continue;
        }
        let title = match tab {
            "apis" => format!("{} · {}", val(v, "apiVersion"), val(v, "kind")),
            "nodes" => val(v, "node").to_owned(),
            "crds" => format!("{} · {}", val(v, "name"), val(v, "version")),
            _ => val(v, "label").to_owned(),
        };
        let q = f.filter.text.trim();
        if tab == "apis" && !matches_query(v, q) {
            continue;
        }
        if tab != "apis"
            && !format!("{title} {} {}", val(v, "message"), val(v, "detail"))
                .to_lowercase()
                .contains(&q.to_lowercase())
        {
            continue;
        }
        count += 1;
        let severity = first(v, &["severity", "status"]);
        let token = format!("{tab}/{title}");
        let open = f.second.text == token;
        content = content.child(
            area(format!("report-row-{i}"), &title, p)
                .h(38.)
                .w_full()
                .gap(8.)
                .px(8.)
                .child(label(if open { "⌄" } else { "›" }, 12., 500., p.sub))
                .child(dot(7., status(severity, p)))
                .child(label(title, 13., 550., p.fg).grow(1.))
                .child(label(severity, 12., 550., status(severity, p)))
                .on_press(move |s: &mut Workspace| {
                    s.panel.second = if open {
                        TextEdit::default()
                    } else {
                        TextEdit::new(&token)
                    }
                }),
        );
        if open {
            content = content.child(finding(v, p))
        }
    }
    if count == 0 {
        content = content
            .child(label("No findings match the filter.", 12., 500., p.sub).key("upgrade-empty"))
    }
    if !val(d, "catalogReviewed").is_empty() {
        content = content.child(note(
            format!(
                "Catalog reviewed {} · {}",
                val(d, "catalogReviewed"),
                val(d, "catalogSource")
            ),
            p.sub,
        ))
    }
    scroll(content)
}
