//! Unified GitOps status and Flux object inspector.
use super::*;
use actions::gitops::key;

fn tone(v: &str, p: P) -> Color {
    match v {
        "Healthy" | "Ready" | "True" => p.green,
        "Failing" | "Failed" | "False" => p.red,
        "Progressing" => p.blue,
        "Suspended" => p.orange,
        _ => p.sub,
    }
}
fn note(body: impl Into<String>, color: Color) -> El {
    text(body.into())
        .wrap()
        .font(TextStyle::new(12.5, 400.))
        .color(color)
        .w_full()
}
fn cell(v: &str, w: f32, color: Color) -> El {
    let text = if v.is_empty() { "–" } else { v };
    let e = label(text, 12.5, 400., color).help(text.to_owned()).w(w);
    if w == 0. { e.min_w(0.).grow(1.) } else { e }
}
fn scroll(rows: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(rows)
}
fn chip(id: &str, title: &str, active: bool, p: P) -> El {
    area(id, title, p)
        .px(9.)
        .h(26.)
        .center()
        .radius(7.)
        .fill(if active { p.blue.alpha(0.13) } else { p.ctrl })
        .child(label(title, 12., 500., if active { p.blue } else { p.fg }))
}
fn controls(obj: &Value, id: &Value, p: P) -> El {
    let suspended = obj["suspended"] == true;
    let k = key(id);
    let mut buttons = row().gap(5.).center_y();
    if !suspended {
        let id = id.clone();
        buttons = buttons.child(
            chip(&format!("gitops-reconcile-{k}"), "Reconcile", false, p)
                .on_press(move |s: &mut Workspace| s.gitops_review("reconcile", &id)),
        );
    }
    let (action, title) = if suspended {
        ("resume", "Resume")
    } else {
        ("suspend", "Suspend")
    };
    let id = id.clone();
    buttons.child(
        chip(&format!("gitops-{action}-{k}"), title, false, p)
            .on_press(move |s: &mut Workspace| s.gitops_review(action, &id)),
    )
}
fn review(q: &Value, p: P) -> El {
    let (title, details) = match val(q, "action") {
        "suspend" => (
            "Suspend",
            "The controller will stop reconciling this object until you resume it.",
        ),
        "resume" => (
            "Resume",
            "This enables reconciliation and immediately requests a refresh.",
        ),
        _ => (
            "Reconcile",
            "Flux may apply changes from the configured source to the cluster.",
        ),
    };
    let mut body = col()
        .w_full()
        .gap(10.)
        .child(label(
            format!("{title} {}?", val(&q["target"], "name")),
            16.,
            600.,
            p.fg,
        ))
        .child(note(details, p.sub))
        .child(line("Context", val(q, "cluster"), p));
    if !q["source"].is_null() {
        body=body.child(line("Source first",key(&q["source"]),p)).child(note("Flux receives two separate requests. The source refresh can succeed even if the second request fails.",p.orange))
    }
    body = body.child(line("Target", key(&q["target"]), p)).child(line(
        "Version",
        val(&q["target"], "resourceVersion"),
        p,
    ));
    scroll(
        body.child(
            bar()
                .child(button("gitops-cancel", "Cancel", p).on_press(Workspace::panel_close))
                .child(
                    primary("gitops-confirm", title, p, q["action"] == "suspend")
                        .on_press(Workspace::gitops_commit),
                ),
        ),
    )
}
fn overview(s: &Workspace, p: P, w: f32) -> El {
    let f = &s.panel;
    let a = &f.gitops;
    let v = &f.data;
    let mut body = fill().gap(7.);
    for err in list(v, "errors") {
        body = body.child(note(err.as_str().unwrap_or_default(), p.orange))
    }
    if v["fluxInstalled"] != true && v["argoInstalled"] != true {
        return body.child(note("No GitOps controllers detected. Check that Argo CD or Flux is installed and accessible.",p.sub));
    }
    let q = a.query.text.trim().to_lowercase();
    let rows = list(v, "items")
        .iter()
        .filter(|t| a.matches(t, &q))
        .collect::<Vec<_>>();
    let mut tiles = bar().h(56.);
    for health in ["Total", "Healthy", "Failing", "Progressing", "Suspended"] {
        let count = rows
            .iter()
            .filter(|t| health == "Total" || t["health"] == health)
            .count();
        let active = a.health == health || (a.health.is_empty() && health == "Total");
        tiles = tiles.child(
            col()
                .key(format!("gitops-health-{health}"))
                .role("button")
                .label(health)
                .focusable(true)
                .w(0.)
                .grow(1.)
                .h(56.)
                .radius(8.)
                .px(10.)
                .gap(4.)
                .center_y()
                .fill(if active { p.blue.alpha(0.10) } else { p.card })
                .border(0.7, if active { p.blue } else { p.line })
                .hover(p.hover)
                .child(label(
                    count.to_string(),
                    18.,
                    600.,
                    if count == 0 {
                        p.dim
                    } else if health == "Total" {
                        p.fg
                    } else {
                        tone(health, p)
                    },
                ))
                .child(label(
                    health,
                    11.5,
                    500.,
                    if active { p.blue } else { p.sub },
                ))
                .on_press(move |s: &mut Workspace| {
                    let h = &mut s.panel.gitops.health;
                    if health == "Total" || h == health {
                        h.clear()
                    } else {
                        *h = health.into()
                    }
                }),
        );
    }
    body = body.child(tiles);
    let mut kinds = bar();
    for (k, name) in [
        ("", "All kinds"),
        ("Application", "Applications"),
        ("Kustomization", "Kustomizations"),
        ("HelmRelease", "Helm releases"),
        ("sources", "Sources"),
    ] {
        if (k == "Application" && (a.tool == "flux" || v["argoInstalled"] != true))
            || (!matches!(k, "" | "Application") && v["fluxInstalled"] != true)
        {
            continue;
        }
        kinds = kinds.child(
            chip(&format!("gitops-kind-{k}"), name, a.kind == k, p)
                .on_press(move |s: &mut Workspace| s.panel.gitops.kind = k.into()),
        )
    }
    body = body.child(kinds).child(
        search(
            field(
                &a.query,
                "gitops-search",
                "Search name, namespace, kind, source, revision or status",
                p,
                29.,
            )
            .on_edit(|s: &mut Workspace| &mut s.panel.gitops.query),
            p,
            29.,
        )
        .w_full(),
    );
    let wide = w >= 750.;
    let status = w >= 670.;
    let actions = w >= 860.;
    let mut header = row()
        .w_full()
        .center_y()
        .px(8.)
        .gap(7.)
        .h(25.)
        .fill(p.win)
        .child(cell("Name", 0., p.sub))
        .child(cell("Kind", 116., p.sub))
        .child(cell("Health", 84., p.sub));
    if status {
        header = header.child(cell("Status", 0., p.sub))
    }
    if wide {
        header = header
            .child(cell("Revision", 0., p.sub))
            .child(cell("Source", 0., p.sub))
    }
    if w >= 1000. {
        header = header.child(cell("Updated", 64., p.sub))
    }
    if actions {
        header = header.child(cell("Actions", 173., p.sub))
    }
    body = body.child(header);
    let mut table = col().w_full();
    let mut count = 0;
    for t in rows
        .into_iter()
        .filter(|t| a.health.is_empty() || t["health"] == a.health)
    {
        count += 1;
        let k = key(t);
        let id = v["identities"][&k].clone();
        let health = val(t, "health");
        let color = tone(health, p);
        let mut target = area(format!("gitops-open-{k}"), &k, p)
            .w(0.)
            .grow(1.)
            .min_w(0.)
            .h(45.)
            .center_y()
            .gap(7.)
            .child(
                col()
                    .w(0.)
                    .min_w(0.)
                    .grow(1.)
                    .gap(3.)
                    .child(label(val(t, "name"), 12.5, 500., p.fg).help(k.clone()))
                    .child(label(val(t, "namespace"), 11., 400., p.sub)),
            )
            .child(cell(val(t, "kind"), 116., p.sub))
            .child(
                row()
                    .w(84.)
                    .h(21.)
                    .center()
                    .radius(7.)
                    .fill(color.alpha(0.12))
                    .child(label(health, 11.5, 500., color)),
            );
        if status {
            target =
                target.child(cell(val(t, "detail"), 0., p.fg).help(val(t, "message").to_owned()))
        }
        if wide {
            target = target
                .child(cell(val(t, "revision"), 0., p.sub))
                .child(cell(val(t, "source"), 0., p.sub))
        }
        if w >= 1000. {
            let at = val(t, "updatedAt");
            let age = if at.is_empty() {
                "–".to_owned()
            } else {
                fixture::relative_age(s, inventory::timestamp(at))
            };
            target = target.child(cell(&age, 64., p.sub).help(at.to_owned()))
        }
        let selected = id.clone();
        let mut r = row()
            .w_full()
            .px(8.)
            .center_y()
            .gap(7.)
            .h(46.)
            .child(target.on_press(move |s: &mut Workspace| s.gitops_open(selected.clone())));
        if actions {
            r = r.child(if t["tool"] == "flux" {
                controls(t, &id, p).w(173.)
            } else {
                row().w(173.)
            })
        }
        table = table.child(r).child(hline(p));
    }
    if count == 0 {
        table = table.child(note("No objects match these filters.", p.sub))
    }
    body.child(scroll(table))
}
fn detail(f: &Panel, p: P) -> El {
    let d = &f.data;
    let o = &d["object"];
    let mut body = fill().gap(7.).child(
        bar()
            .child(
                button("gitops-back", "Back to GitOps", p)
                    .on_press(|s: &mut Workspace| s.gitops_open(Value::Null)),
            )
            .child(space())
            .child(controls(o, &f.target, p)),
    );
    if o.is_null() {
        return body.child(note(
            "Could not load this Flux object. Refresh or return to GitOps.",
            p.sub,
        ));
    }
    let status = val(o, "status");
    let mut rows = col()
        .w_full()
        .gap(5.)
        .child(label(key(o), 15., 600., p.fg))
        .child(label(
            format!("{}  {}", status, val(o, "reason")),
            13.,
            500.,
            tone(status, p),
        ));
    if !val(o, "message").is_empty() {
        rows = rows.child(note(val(o, "message"), p.sub))
    }
    for (name, k) in [
        ("Revision", "revision"),
        ("Attempted revision", "attemptedRevision"),
        ("URL", "url"),
        ("Path", "path"),
        ("Chart", "chart"),
        ("Chart version", "chartVersion"),
        ("Target namespace", "targetNamespace"),
        ("Interval", "interval"),
        ("Last reconciled", "lastReconciledAt"),
        ("Last request handled", "lastHandledReconcileAt"),
    ] {
        if !val(o, k).is_empty() {
            rows = rows.child(line(name, val(o, k), p))
        }
    }
    if !o["sourceRef"].is_null() {
        let id = d["sourceIdentity"].clone();
        rows = rows.child(line("Source", key(&o["sourceRef"]), p));
        if !id.is_null() {
            rows = rows.child(
                button("gitops-source", "Open source", p)
                    .on_press(move |s: &mut Workspace| s.gitops_open(id.clone())),
            )
        }
        if !val(d, "sourceError").is_empty() {
            rows = rows.child(note(val(d, "sourceError"), p.orange))
        }
    }
    for (list_key, title) in [
        ("conditions", "Conditions"),
        ("history", "Helm history"),
        ("inventory", "Inventory"),
    ] {
        let items = list(o, list_key);
        if items.is_empty() {
            continue;
        }
        rows = rows.child(hline(p)).child(label(
            format!("{title} ({})", items.len()),
            13.,
            600.,
            p.fg,
        ));
        for (idx, item) in items.iter().enumerate() {
            if list_key == "inventory" && idx >= 50 && !f.gitops.show_all {
                rows = rows.child(
                    button("gitops-expand", "Show all resources", p)
                        .on_press(|s: &mut Workspace| s.panel.gitops.show_all = true),
                );
                break;
            }
            match list_key {
                "conditions" => {
                    rows = rows
                        .child(line(
                            val(item, "type"),
                            format!("{}  {}", val(item, "status"), val(item, "reason")),
                            p,
                        ))
                        .child(note(val(item, "message"), p.sub))
                }
                "history" => {
                    rows = rows.child(note(
                        format!(
                            "#{}   {} {}   {}   {}   {}",
                            item["version"],
                            val(item, "chartName"),
                            val(item, "chartVersion"),
                            val(item, "appVersion"),
                            val(item, "status"),
                            val(item, "lastDeployed")
                        ),
                        p.fg,
                    ))
                }
                _ => {
                    let k = key(item);
                    if let Some(link) = crate::inspection::Link::owner(item, val(item, "namespace"))
                    {
                        rows = rows.child(
                            area(format!("gitops-resource-{idx}"), &k, p)
                                .w_full()
                                .h(25.)
                                .child(cell(&k, 0., p.blue))
                                .on_press(move |s: &mut Workspace| {
                                    s.panel_close();
                                    s.inspect_link(link.clone(), true)
                                }),
                        )
                    } else {
                        rows = rows.child(note(k, p.sub))
                    }
                }
            }
        }
    }
    body = body.child(scroll(rows));
    body
}
pub(super) fn render(s: &Workspace, p: P, width: f32) -> El {
    let f = &s.panel;
    if let Some(q) = &f.gitops.review {
        return review(q, p);
    }
    let mut body = fill().gap(7.);
    if f.page == Argo || f.target.is_null() {
        let mut tabs = bar();
        for (tool, title) in [("", "All"), ("argocd", "Argo CD"), ("flux", "Flux")] {
            let active = if f.page == Argo {
                tool == "argocd"
            } else {
                f.gitops.tool == tool
            };
            tabs = tabs.child(
                chip(&format!("gitops-tab-{tool}"), title, active, p).on_press(
                    move |s: &mut Workspace| {
                        if tool == "argocd" {
                            s.gitops_argo()
                        } else {
                            s.gitops_tool(tool)
                        }
                    },
                ),
            )
        }
        body = body.child(tabs);
    }
    if f.page == Argo {
        return body.child(argo_view::render(s, p, width));
    }
    if !f.gitops.feedback.is_empty() {
        body = body.child(note(&f.gitops.feedback, p.green))
    }
    body.child(if f.target.is_null() {
        overview(s, p, width)
    } else {
        detail(f, p)
    })
}
