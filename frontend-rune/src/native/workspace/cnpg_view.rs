//! Native CloudNativePG overview and operator inspector.
use super::*;
use actions::cnpg::{self, key, lag, method, overdue, promotable, switching};

fn tone(v: &str, p: P) -> Color {
    match v.to_ascii_lowercase().as_str() {
        "healthy" | "completed" | "active" | "true" => p.green,
        "degraded" | "suspended" => p.orange,
        "failing" | "failed" | "walarchivingfailing" | "false" => p.red,
        "primary" | "progressing" | "running" | "started" | "pending" => p.blue,
        _ => p.sub,
    }
}
fn pill(v: &str, p: P) -> El {
    let t = tone(v, p);
    row()
        .w(95.)
        .h(22.)
        .center()
        .radius(7.)
        .fill(t.alpha(0.13))
        .child(label(v, 11.5, 500., t).help(v.to_owned()))
}
fn cell(v: &str, w: f32, color: Color) -> El {
    let text = if v.is_empty() { "–" } else { v };
    let el = label(text, 12.5, 400., color).help(text.to_owned()).w(w);
    if w == 0. { el.min_w(0.).grow(1.) } else { el }
}
fn age(s: &Workspace, v: &str) -> String {
    if v.is_empty() {
        "–".into()
    } else {
        fixture::relative_age(s, inventory::timestamp(v))
    }
}
fn last(s: &Workspace, t: &Value) -> String {
    let v = val(t, "lastSuccessfulBackup");
    if v.is_empty() {
        "never".into()
    } else {
        age(s, v)
    }
}
fn primary_name(t: &Value) -> String {
    if switching(t) {
        format!("{} → {}", val(t, "currentPrimary"), val(t, "targetPrimary"))
    } else {
        val(t, "currentPrimary").to_owned()
    }
}
fn ready(t: &Value) -> String {
    format!(
        "{}/{}",
        inventory::num(t, "readyInstances"),
        inventory::num(t, "instances")
    )
}
fn timeline(t: &Value) -> String {
    t["timeline"]
        .as_i64()
        .map(|n| n.to_string())
        .unwrap_or("–".into())
}
fn scroll(rows: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(rows)
}
fn note(body: impl Into<String>, color: Color) -> El {
    text(body.into())
        .wrap()
        .font(TextStyle::new(12.5, 400.))
        .color(color)
        .w_full()
}
fn header(cols: &[(&str, f32)], p: P) -> El {
    cols.iter().fold(
        row().h(25.).w_full().gap(8.).px(8.).fill(p.win).center_y(),
        |row, (name, w)| {
            let col = label(*name, 11.5, 500., p.sub).w(*w);
            row.child(if *w == 0. {
                col.min_w(0.).grow(1.)
            } else {
                col
            })
        },
    )
}

fn backup_btn(t: &Value, p: P) -> El {
    if t["backupAvailable"] != true {
        return row()
            .w(78.)
            .h(28.)
            .center()
            .key(format!("pg-backup-disabled-{}", key(t)))
            .help(if val(t, "backupMethod").is_empty() {
                "No backup method configured"
            } else {
                "Backup CRD missing or inaccessible"
            })
            .child(label("Back up", 12.5, 500., p.dim));
    }
    let summary = t.clone();
    button(&format!("pg-backup-{}", key(t)), "Back up", p)
        .w(78.)
        .on_press(move |s: &mut Workspace| s.pg_review("backup", &summary, ""))
}
fn overview(s: &Workspace, p: P, w: f32) -> El {
    let f = &s.panel;
    let a = &f.cnpg;
    let items = list(&f.data, "items");
    let now = fixture::clock(s);
    let mut body = fill().gap(8.).child(label(
        format!(
            "CloudNativePG · {} cluster{}",
            items.len(),
            if items.len() == 1 { "" } else { "s" }
        ),
        12.5,
        400.,
        p.sub,
    ));
    let names = [
        "Total",
        cnpg::HEALTHS[0],
        cnpg::HEALTHS[1],
        cnpg::HEALTHS[2],
        cnpg::HEALTHS[3],
        "No backup in 24h",
    ];
    for group in names.chunks(if w < 765. { 3 } else { 6 }) {
        let mut tiles = bar().h(57.);
        for &name in group {
            let backup = name == "No backup in 24h";
            let active = if backup {
                a.stale_only
            } else if name == "Total" {
                a.health.is_empty() && !a.stale_only
            } else {
                a.health == name
            };
            let count = items
                .iter()
                .filter(|t| {
                    if backup {
                        overdue(t, now)
                    } else {
                        name == "Total" || t["health"] == name
                    }
                })
                .count();
            let color = if count == 0 {
                p.dim
            } else if backup {
                p.orange
            } else if name == "Total" {
                p.fg
            } else {
                tone(name, p)
            };
            let tile = col()
                .key(format!("pg-filter-{name}"))
                .role("button")
                .label(name)
                .focusable(true)
                .w(0.)
                .grow(if backup { 1.4 } else { 1. })
                .h(57.)
                .radius(8.)
                .px(10.)
                .gap(4.)
                .center_y()
                .fill(if active { p.blue.alpha(0.10) } else { p.card })
                .border(0.7, if active { p.blue } else { p.line })
                .hover(p.hover)
                .child(label(count.to_string(), 18., 600., color))
                .child(label(name, 11.5, 500., if active { p.blue } else { p.sub }))
                .on_press(move |s: &mut Workspace| {
                    let a = &mut s.panel.cnpg;
                    if name == "Total" {
                        a.health.clear();
                        a.stale_only = false
                    } else if backup {
                        a.stale_only = !a.stale_only
                    } else if a.health == name {
                        a.health.clear()
                    } else {
                        a.health = name.to_owned()
                    }
                });
            tiles = tiles.child(tile)
        }
        body = body.child(tiles);
    }
    body = body.child(
        search(
            field(&f.filter, "pg-search", "Search clusters", p, 29.)
                .on_edit(|s: &mut Workspace| &mut s.panel.filter),
            p,
            29.,
        )
        .w_full(),
    );
    let mut cols = vec![
        ("Cluster", 0.),
        ("Health", 95.),
        ("Instances", 63.),
        ("Primary", 0.),
    ];
    if w >= 805. {
        cols.push(("Timeline", 60.))
    }
    if w >= 915. {
        cols.push(("Backup", 136.))
    }
    cols.extend([("Last backup", 80.), ("", 78.)]);
    body = body.child(header(&cols, p));
    let q = f.filter.text.trim().to_lowercase();
    let mut rows = col().w_full().gap(2.);
    let mut shown = 0;
    for t in items.iter().filter(|t| a.matches(t, &q, now)) {
        shown += 1;
        let name = val(t, "name");
        let mut cells = area(format!("pg-open-{}", key(t)), name, p)
            .grow(1.)
            .min_w(0.)
            .h(42.)
            .gap(8.)
            .child(
                col()
                    .w(0.)
                    .min_w(0.)
                    .grow(1.)
                    .gap(1.)
                    .child(label(name, 13., 500., p.blue).help(key(t)))
                    .child(label(val(t, "namespace"), 11.5, 400., p.sub)),
            )
            .child(pill(val(t, "health"), p).help(val(t, "phase").to_owned()))
            .child(cell(&ready(t), 63., p.fg))
            .child(cell(&primary_name(t), 0., p.fg));
        if w >= 805. {
            cells = cells.child(cell(&timeline(t), 60., p.sub))
        }
        if w >= 915. {
            cells = cells.child(cell(&method(t), 136., p.sub))
        }
        let selected = t.clone();
        cells = cells
            .child(
                cell(
                    &last(s, t),
                    80.,
                    if overdue(t, now) { p.orange } else { p.sub },
                )
                .help(val(t, "lastSuccessfulBackup").to_owned()),
            )
            .on_press(move |s: &mut Workspace| s.pg_open(selected.clone()));
        rows = rows
            .child(
                bar()
                    .h(44.)
                    .gap(8.)
                    .px(8.)
                    .child(cells)
                    .child(backup_btn(t, p)),
            )
            .child(hline(p));
    }
    if shown == 0 && f.error.is_empty() {
        rows = rows.child(
            label(
                if items.is_empty() {
                    "No CloudNativePG clusters on this cluster."
                } else {
                    "Nothing matches the current filters."
                },
                13.,
                400.,
                p.sub,
            )
            .h(36.),
        )
    }
    body.child(scroll(rows))
}

fn heading(f: &Panel, id: &'static str, title: &str, p: P) -> El {
    let open = if id == "storage" {
        f.cnpg.storage
    } else {
        !f.cnpg.folded.contains(id)
    };
    let title = if id == "storage" {
        title.to_owned()
    } else {
        format!("{title}  {}", list(&f.data, id).len())
    };
    area(format!("pg-section-{id}"), &title, p)
        .h(32.)
        .w_full()
        .gap(8.)
        .px(8.)
        .fill(p.ctrl)
        .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 12., p.sub))
        .child(label(&title, 13., 600., p.fg))
        .on_press(move |s: &mut Workspace| {
            let a = &mut s.panel.cnpg;
            if id == "storage" {
                a.storage = !a.storage
            } else if !a.folded.remove(id) {
                a.folded.insert(id);
            }
        })
}

fn inspect(f: &Panel, section: &'static str, name: &str, p: P) -> El {
    let selected = expanded(f, section, name);
    let name = name.to_owned();
    area(format!("pg-{section}-{name}"), &name, p)
        .grow(1.)
        .min_w(0.)
        .h(30.)
        .gap(8.)
        .fill(if selected { p.blue.alpha(0.10) } else { CLEAR })
        .child(cell(&name, 0., p.blue))
        .on_press(move |s: &mut Workspace| {
            s.panel.cnpg.selected = if selected {
                None
            } else {
                Some((section, name.clone()))
            }
        })
}
fn expanded(f: &Panel, section: &str, name: &str) -> bool {
    f.cnpg
        .selected
        .as_ref()
        .is_some_and(|(k, n)| *k == section && n == name)
}
fn fields(t: &Value, details: &[(&str, &str)], p: P) -> El {
    let mut body = col().w_full().gap(2.).px(8.).fill(p.card);
    for &(k, title) in details {
        let text = match &t[k] {
            Value::Null => continue,
            Value::String(v) if v.is_empty() => continue,
            Value::String(v) => v.to_string(),
            other => other.to_string(),
        };
        if matches!(k, "message" | "error") {
            body = body.child(note(text, if k == "error" { p.red } else { p.sub }))
        } else {
            body = body.child(line(title, text, p))
        }
    }
    body
}

fn instances(f: &Panel, p: P, w: f32) -> El {
    let data = &f.data;
    let c = &data["cluster"];
    let mut cols = vec![
        ("Instance", 0.),
        ("Role", 74.),
        ("Status", 95.),
        ("Lag", 68.),
    ];
    if w >= 790. {
        cols.push(("Node", 0.))
    }
    cols.extend([("Restarts", 57.), ("", 80.)]);
    let mut body = col().w_full().gap(3.).child(header(&cols, p));
    let warning = val(&data["warnings"], "instances");
    if !warning.is_empty() {
        body = body.child(note(warning, p.orange))
    }
    for instance in list(data, "instances") {
        let name = val(instance, "name");
        let primary = instance["role"] == "primary";
        let ready = instance["ready"] == true;
        let status = if !warning.is_empty() || ready || instance["status"] == "failed" {
            val(instance, "status")
        } else if val(instance, "podPhase").is_empty() {
            "not ready"
        } else {
            val(instance, "podPhase")
        };
        let lag_seconds = instance["lagSeconds"].as_f64();
        let lag_color = match lag_seconds {
            Some(n) if n >= 60. => p.red,
            Some(n) if n >= 5. => p.orange,
            Some(_) => p.green,
            _ => p.sub,
        };
        let status_color = if status == "failed" {
            p.red
        } else if ready {
            p.green
        } else {
            p.orange
        };
        let mut item = inspect(f, "instances", name, p)
            .child(cell(
                if primary { "Primary" } else { "Replica" },
                74.,
                if primary { p.blue } else { p.sub },
            ))
            .child(cell(status, 95., status_color))
            .child(
                cell(
                    &if primary {
                        "–".to_owned()
                    } else {
                        lag(lag_seconds)
                    },
                    68.,
                    lag_color,
                )
                .help(if !primary && lag_seconds.is_none() {
                    "Needs pods/proxy access to the instance metrics endpoint."
                } else {
                    "Replica lag"
                }),
            );
        if w >= 790. {
            item = item.child(cell(val(instance, "node"), 0., p.sub))
        }
        item = item.child(cell(
            &inventory::num(instance, "restarts").to_string(),
            57.,
            p.sub,
        ));
        let mut row = bar().gap(8.).px(8.).child(item);
        if promotable(data, instance) {
            let t = c.clone();
            let id = name.to_owned();
            row = row.child(
                button(&format!("pg-promote-{name}"), "Promote", p)
                    .w(80.)
                    .on_press(move |s: &mut Workspace| s.pg_review("promote", &t, &id)),
            );
        } else {
            row = row.child(el().w(80.))
        }
        body = body.child(row);
        if expanded(f, "instances", name) {
            body = body.child(fields(
                instance,
                &[
                    ("name", "Pod"),
                    ("role", "Role"),
                    ("node", "Node"),
                    ("ready", "Ready"),
                    ("podPhase", "Pod phase"),
                    ("status", "Operator status"),
                    ("lagSeconds", "Lag in seconds"),
                    ("restarts", "Restarts"),
                ],
                p,
            ))
        }
    }
    if list(data, "instances").is_empty() {
        body = body.child(note("No instances reported.", p.sub))
    }
    body
}

fn backups(s: &Workspace, p: P, w: f32) -> El {
    let f = &s.panel;
    let t = &f.data["cluster"];
    let rows = list(&f.data, "backups");
    let mut body = col().w_full().gap(3.).child(line("Method", method(t), p));
    for (k, name) in [
        ("firstRecoverabilityPoint", "Recoverable from"),
        ("lastFailedBackup", "Last failure"),
    ] {
        if !val(t, k).is_empty() {
            body = body.child(line(
                name,
                format!("{}  ·  {}", age(s, val(t, k)), val(t, k)),
                p,
            ))
        }
    }
    let warning = val(&f.data["warnings"], "backups");
    if !warning.is_empty() {
        return body.child(note(warning, p.orange));
    }
    if rows.is_empty() {
        return body.child(note(
            if t["backupAvailable"] == true {
                "No backups yet."
            } else {
                "Backups are not configured for this cluster."
            },
            p.sub,
        ));
    }
    let mut cols = vec![("Backup", 0.), ("Phase", 95.)];
    if w >= 790. {
        cols.push(("Method", 140.))
    }
    cols.extend([("Started", 75.), ("Finished", 75.)]);
    body = body.child(header(&cols, p));
    for b in rows
        .iter()
        .take(if f.cnpg.expand_backups { rows.len() } else { 8 })
    {
        let name = val(b, "name");
        let phase = if val(b, "phase").is_empty() {
            "pending"
        } else {
            val(b, "phase")
        };
        let mut item = inspect(f, "backups", name, p)
            .help(val(b, "error").to_owned())
            .child(pill(phase, p));
        if w >= 790. {
            item = item.child(cell(val(b, "method"), 140., p.sub))
        }
        for k in ["startedAt", "stoppedAt"] {
            item = item.child(cell(&age(s, val(b, k)), 75., p.sub).help(val(b, k).to_owned()))
        }
        body = body.child(bar().px(8.).child(item));
        if expanded(f, "backups", name) {
            body = body.child(fields(
                b,
                &[
                    ("name", "Backup"),
                    ("method", "Method"),
                    ("target", "Target"),
                    ("phase", "Phase"),
                    ("createdAt", "Created"),
                    ("startedAt", "Started"),
                    ("stoppedAt", "Finished"),
                    ("error", "Error"),
                ],
                p,
            ))
        }
    }
    if rows.len() > 8 {
        body = body.child(
            button(
                "pg-show-backups",
                if f.cnpg.expand_backups {
                    "Show recent backups"
                } else {
                    "Show all backups"
                },
                p,
            )
            .on_press(|s: &mut Workspace| {
                s.panel.cnpg.expand_backups = !s.panel.cnpg.expand_backups
            }),
        );
    }
    body
}

fn extras(s: &Workspace, section: &'static str, p: P, w: f32) -> El {
    let f = &s.panel;
    let mut body = col().w_full().gap(3.);
    let warning = val(&f.data["warnings"], section);
    if !warning.is_empty() {
        return body.child(note(warning, p.orange));
    }
    if section == "scheduledBackups" {
        let mut cols = vec![
            ("Schedule", 0.),
            ("Cron", 120.),
            ("State", 95.),
            ("Last run", 73.),
        ];
        if w >= 775. {
            cols.push(("Next run", 160.))
        }
        body = body.child(header(&cols, p));
    }
    for r in list(&f.data, section) {
        let name = val(r, "name");
        match section {
            "scheduledBackups" => {
                let mut row = inspect(f, section, name, p)
                    .child(cell(val(r, "schedule"), 120., p.fg))
                    .child(pill(
                        if r["suspended"] == true {
                            "Suspended"
                        } else {
                            "Active"
                        },
                        p,
                    ))
                    .child(cell(&age(s, val(r, "lastScheduleTime")), 73., p.sub));
                if w >= 775. {
                    row = row.child(cell(val(r, "nextScheduleTime"), 160., p.sub))
                }
                body = body.child(bar().px(8.).child(row));
                if expanded(f, section, name) {
                    body = body.child(fields(
                        r,
                        &[
                            ("name", "Scheduled backup"),
                            ("schedule", "Cron"),
                            ("method", "Method"),
                            ("suspended", "Suspended"),
                            ("immediate", "Immediate"),
                            ("lastScheduleTime", "Last run"),
                            ("nextScheduleTime", "Next run"),
                        ],
                        p,
                    ))
                }
            }
            "poolers" => {
                let access = match val(r, "type") {
                    "ro" => "Read-only",
                    "r" => "Read",
                    _ => "Read-write",
                };
                let n = inventory::num(r, "instances");
                let info = format!(
                    "{access} · {n} instance{}{}",
                    if n == 1 { "" } else { "s" },
                    if val(r, "poolMode").is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", val(r, "poolMode"))
                    }
                );
                body = body.child(
                    bar()
                        .px(8.)
                        .child(inspect(f, section, name, p).child(cell(&info, 0., p.sub))),
                );
                if expanded(f, section, name) {
                    body = body.child(fields(
                        r,
                        &[
                            ("name", "Pooler"),
                            ("type", "Type"),
                            ("instances", "Instances"),
                            ("poolMode", "Pool mode"),
                        ],
                        p,
                    ))
                }
            }
            _ => {
                body = body.child(
                    bar()
                        .px(8.)
                        .child(cell(val(r, "type"), 0., p.fg))
                        .child(pill(val(r, "status"), p))
                        .child(cell(val(r, "reason"), 0., p.sub))
                        .child(cell(&age(s, val(r, "lastTransitionTime")), 70., p.sub)),
                );
                if !val(r, "message").is_empty() {
                    body = body.child(note(val(r, "message"), p.sub))
                }
            }
        }
    }
    body
}

fn detail(s: &Workspace, p: P, w: f32) -> El {
    let f = &s.panel;
    let data = &f.data;
    let c = &data["cluster"];
    let mut controls = bar()
        .child(
            button("pg-back", "PostgreSQL clusters", p)
                .on_press(|s: &mut Workspace| s.pg_open(Value::Null)),
        )
        .child(space());
    if c.is_null() {
        return fill().child(controls);
    }
    controls = controls.child(backup_btn(c, p));
    if !switching(c) {
        let summary = c.clone();
        controls = controls.child(
            button("pg-restart", "Restart", p)
                .on_press(move |s: &mut Workspace| s.pg_review("restart", &summary, "")),
        );
    }
    let mut tiles = bar().h(57.);
    for (name, value) in [
        ("Health", val(c, "health").to_string()),
        ("Instances", ready(c)),
        ("Primary", primary_name(c)),
        ("Timeline", timeline(c)),
        ("Last backup", last(s, c)),
    ] {
        let color = if name == "Health" {
            tone(&value, p)
        } else {
            p.fg
        };
        tiles = tiles.child(
            col()
                .w(0.)
                .grow(if name == "Primary" { 1.5 } else { 1. })
                .min_w(0.)
                .h(57.)
                .radius(10.)
                .fill(p.card)
                .px(10.)
                .gap(4.)
                .center_y()
                .child(label(name, 11.5, 600., p.sub))
                .child(label(&value, 14., 600., color).help(value.clone())),
        )
    }
    let mut rows = col().w_full().gap(6.);
    let mut phase = val(c, "phase").to_owned();
    if !val(c, "phaseReason").is_empty() {
        phase.push_str(&format!(" — {}", val(c, "phaseReason")))
    }
    if switching(c) {
        phase.push_str(&format!(" (switching to {})", val(c, "targetPrimary")))
    }
    if !phase.is_empty() {
        rows = rows.child(note(
            phase,
            if c["health"] == "Failing" {
                p.red
            } else {
                p.sub
            },
        ))
    }
    for (id, title) in [
        ("instances", "Instances"),
        ("backups", "Backups"),
        ("scheduledBackups", "Scheduled backups"),
        ("poolers", "Poolers"),
        ("conditions", "Conditions"),
    ] {
        if !matches!(id, "instances" | "backups")
            && list(data, id).is_empty()
            && val(&data["warnings"], id).is_empty()
        {
            continue;
        }
        rows = rows.child(heading(f, id, title, p));
        if f.cnpg.folded.contains(id) {
            continue;
        }
        rows = rows.child(match id {
            "instances" => instances(f, p, w),
            "backups" => backups(s, p, w),
            _ => extras(s, id, p, w),
        })
    }
    rows = rows.child(heading(f, "storage", "Storage", p));
    if f.cnpg.storage {
        rows = rows.child(fields(
            c,
            &[("storageSize", "Volume size"), ("image", "Image")],
            p,
        ));
        let image = val(c, "image").to_string();
        if !image.is_empty() {
            rows = rows.child(
                button("pg-copy-image", "Copy image", p)
                    .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(image.clone())),
            )
        }
    }
    fill()
        .gap(8.)
        .child(controls)
        .child(tiles)
        .child(scroll(rows))
}

fn review(r: &cnpg::Review, p: P) -> El {
    let t = &r.summary;
    let (title, action, description) = match r.action {
        "backup" => (
            "Back up now?".to_owned(),
            "Back up",
            format!(
                "Create a Backup for {} using {}. The operator uses the configured backup target.",
                key(t),
                method(t)
            ),
        ),
        "promote" => (
            format!("Promote {}?", r.instance),
            "Promote",
            format!(
                "Switch the primary of {} from {} to {}. The current primary restarts as a replica. Clients on the read-write service reconnect.",
                key(t),
                val(t, "currentPrimary"),
                r.instance
            ),
        ),
        _ => (
            "Restart the cluster?".to_owned(),
            "Restart",
            format!(
                "Restart all {} instances of {}. The replicas restart first, then the primary switches over or restarts in place. Expect a brief write interruption.",
                inventory::num(t, "instances"),
                key(t)
            ),
        ),
    };
    fill()
        .gap(10.)
        .child(label(title, 17., 600., p.fg))
        .child(line("Kubernetes context", &r.cluster, p))
        .child(line("PostgreSQL cluster", key(t), p))
        .child(note(description, p.sub))
        .child(space())
        .child(
            bar()
                .child(space())
                .child(button("pg-cancel", "Cancel", p).on_press(Workspace::panel_close))
                .child(
                    primary("pg-confirm", action, p, r.action != "backup")
                        .on_press(Workspace::pg_commit),
                ),
        )
}
pub(super) fn render(s: &Workspace, p: P, width: f32) -> El {
    let f = &s.panel;
    if let Some(r) = &f.cnpg.review {
        return review(r, p);
    }
    let mut body = fill().gap(6.);
    if !f.error.is_empty() || !f.cnpg.stale.is_empty() {
        let text = if f.data.is_null() {
            "Could not load PostgreSQL status.".to_string()
        } else if !f.cnpg.stale.is_empty() {
            format!("Showing last known status. {}", f.cnpg.stale)
        } else {
            "Refresh to check the latest operator status.".to_owned()
        };
        body = body.child(
            bar()
                .child(cell(&text, 0., p.orange))
                .child(button("pg-retry", "Retry", p).on_press(Workspace::panel_refresh)),
        );
    }
    if !f.cnpg.feedback.is_empty() {
        body = body.child(note(&f.cnpg.feedback, p.green))
    }
    body.child(if f.target.is_null() {
        overview(s, p, width)
    } else {
        detail(s, p, width)
    })
}
