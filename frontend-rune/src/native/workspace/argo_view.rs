//! Native counterpart of ArgoApplicationsPage and ApplicationDetailView.
use super::*;
use actions::argo::{GROUPS, Review, key, status, toggle};
use std::collections::BTreeSet;

fn tone(value: &str, p: P) -> Color {
    match value {
        "Healthy" | "Synced" | "Succeeded" => p.green,
        "Degraded" | "Failed" | "Error" => p.red,
        "OutOfSync" | "Missing" => p.orange,
        "Progressing" | "Syncing" | "Running" => p.blue,
        _ => p.sub,
    }
}
fn pretty(v: &str) -> &str {
    match v {
        "OutOfSync" => "Out of sync",
        "" => "–",
        _ => v,
    }
}
fn badge(v: &str, p: P) -> El {
    let color = tone(v, p);
    row()
        .w(92.)
        .h(22.)
        .radius(6.)
        .fill(color.alpha(0.13))
        .center()
        .child(label(pretty(v), 11.5, 500., color))
}
fn scroll(contents: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(contents)
}
fn pivots(f: &Panel, p: P, width: f32) -> El {
    let items = list(&f.data, "items");
    let names = [
        "Total",
        "Synced",
        "OutOfSync",
        "Healthy",
        "Degraded",
        "Progressing",
        "Missing",
        "Syncing",
    ];
    let mut group = col().w_full().gap(6.);
    for chunk in names.chunks(if width < 860. { 4 } else { 8 }) {
        let mut tiles = bar().h(57.);
        for &name in chunk {
            let sync = matches!(name, "Synced" | "OutOfSync");
            let active = match name {
                "Total" => f.argo.sync.is_empty() && f.argo.health.is_empty(),
                _ if sync => f.argo.sync.contains(name),
                _ => f.argo.health.contains(name),
            };
            let n = items
                .iter()
                .filter(|t| match name {
                    "Total" => true,
                    "Syncing" => matches!(val(t, "operationPhase"), "Running" | "Terminating"),
                    _ if sync => t["syncStatus"] == name,
                    _ => t["health"] == name,
                })
                .count();
            let tile = col()
                .w(0.)
                .grow(1.)
                .h(57.)
                .radius(8.)
                .px(10.)
                .gap(4.)
                .center_y()
                .fill(if active { p.blue.alpha(0.1) } else { p.card })
                .border(0.7, if active { p.blue } else { p.line })
                .child(label(
                    n.to_string(),
                    18.,
                    600.,
                    if n == 0 {
                        p.dim
                    } else if name == "Total" {
                        p.fg
                    } else {
                        tone(name, p)
                    },
                ))
                .child(label(
                    pretty(name),
                    11.5,
                    500.,
                    if active { p.blue } else { p.sub },
                ));
            tiles = tiles.child(if name == "Syncing" {
                tile
            } else {
                tile.key(format!("argo-filter-{name}"))
                    .role("button")
                    .label(pretty(name))
                    .focusable(true)
                    .hover(p.hover)
                    .on_press(move |s: &mut Workspace| {
                        let a = &mut s.panel.argo;
                        if name == "Total" {
                            a.sync.clear();
                            a.health.clear()
                        } else if sync {
                            toggle(&mut a.sync, name)
                        } else {
                            toggle(&mut a.health, name)
                        }
                    })
            })
        }
        group = group.child(tiles)
    }
    group
}
fn control(id: &str, title: &str, active: bool, p: P) -> El {
    button(id, title, p).fill(if active { p.blue.alpha(0.18) } else { p.ctrl })
}
#[path = "argo_row.rs"]
pub(super) mod app_row;
#[path = "argo_navigation.rs"]
mod navigation;
fn applications(s: &Workspace, p: P, w: f32) -> El {
    let f = &s.panel;
    let a = &f.argo;
    let items = list(&f.data, "items");
    let projects: BTreeSet<_> = items
        .iter()
        .map(|t| val(t, "project"))
        .filter(|v| !v.is_empty())
        .collect();
    let mut body = fill().gap(8.).child(pivots(f, p, w));
    if a.stale {
        body = body.child(
            bar()
                .child(
                    label(
                        "Live updates paused. Showing the last known state.",
                        12.,
                        500.,
                        p.orange,
                    )
                    .grow(1.),
                )
                .child(button("argo-retry-list", "Retry now", p).on_press(Workspace::panel_load)),
        );
    }
    let mut controls = bar().child(
        search(
            field(
                &f.filter,
                "argo-search",
                "Search by name, namespace, project or repo",
                p,
                29.,
            )
            .on_edit(|s: &mut Workspace| &mut s.panel.filter),
            p,
            29.,
        )
        .min_w(0.)
        .grow(1.),
    );
    if projects.len() > 1 || !a.projects.is_empty() {
        let title = if a.projects.is_empty() {
            "Project".to_string()
        } else {
            format!("Project ({})", a.projects.len())
        };
        controls = controls.child(
            control("argo-projects", &title, a.project_menu, p).on_press(|s: &mut Workspace| {
                s.panel.argo.project_menu = !s.panel.argo.project_menu
            }),
        );
    }
    controls = controls.child(label("Group", 12., 500., p.sub)).child(
        control("argo-grouping", GROUPS[a.grouping].1, a.group_menu, p)
            .on_press(|s: &mut Workspace| s.panel.argo.group_menu = !s.panel.argo.group_menu),
    );
    body = body.child(controls);
    if a.group_menu {
        let mut menu = bar();
        for (index, (_, title)) in GROUPS.iter().enumerate() {
            menu = menu.child(
                control(&format!("argo-by-{index}"), title, index == a.grouping, p).on_press(
                    move |s: &mut Workspace| {
                        s.panel.argo.grouping = index;
                        s.panel.argo.group_menu = false;
                        s.panel.argo.collapsed.clear();
                    },
                ),
            );
        }
        body = body.child(menu);
    }
    if a.project_menu {
        let mut menu = col().w_full().gap(3.);
        let projects: Vec<_> = projects.iter().copied().collect();
        for values in projects.chunks(4) {
            let mut line = bar();
            for name in values {
                let name = name.to_string();
                line = line.child(
                    control(
                        &format!("argo-project-{name}"),
                        &name,
                        a.projects.contains(&name),
                        p,
                    )
                    .w(0.)
                    .grow(1.)
                    .help(name.clone())
                    .on_press(move |s: &mut Workspace| toggle(&mut s.panel.argo.projects, &name)),
                );
            }
            menu = menu.child(line)
        }
        body = body.child(row().h(76.).w_full().child(scroll(menu))).child(
            button("argo-clear-projects", "All projects", p)
                .on_press(|s: &mut Workspace| s.panel.argo.projects.clear()),
        );
    }
    let groups = f.argo_groups();
    let visible: Vec<_> = groups
        .iter()
        .filter(|(k, _)| !a.collapsed.contains(k))
        .flat_map(|(_, rows)| rows)
        .map(|t| val(t, "uid").to_owned())
        .collect();
    let n = visible.iter().filter(|id| a.selected.contains(*id)).count();
    let all = n > 0 && n == visible.len();
    if !a.selected.is_empty() {
        let mut actions = bar()
            .child(label(format!("{n} selected"), 12., 500., p.blue))
            .child(space());
        if n > 0 {
            for (id, caption, op, prune) in [
                ("sync", "Sync", "sync", false),
                ("prune", "Sync and prune", "sync", true),
                ("refresh", "Refresh", "refresh", false),
            ] {
                actions = actions.child(button(&format!("argo-bulk-{id}"), caption, p).on_press(
                    move |s: &mut Workspace| navigation::review_visible(s, op, prune, false),
                ));
            }
        }
        body = body.child(
            actions.child(
                button("argo-clear", "Clear", p)
                    .on_press(|s: &mut Workspace| s.panel.argo.selected.clear()),
            ),
        );
    }
    let show_project = projects.len() > 1;
    let single_dest = items
        .iter()
        .map(|r| val(r, "destNamespace"))
        .filter(|v| !v.is_empty())
        .collect::<BTreeSet<_>>()
        .len()
        == 1;
    let table_width = w.max(if show_project { 928. } else { 837. });
    let mut headers = bar()
        .fill(p.win)
        .gap(4.)
        .child(
            check("argo-all", all, p).on_press(move |s: &mut Workspace| {
                let selection = &mut s.panel.argo.selected;
                for uid in &visible {
                    if all {
                        selection.remove(uid);
                    } else {
                        selection.insert(uid.clone());
                    }
                }
            }),
        );
    let mut cols = vec![("name", "Name", 0.), ("destNamespace", "Destination", 0.)];
    if show_project {
        cols.push(("project", "Project", 91.))
    }
    cols.extend([("syncStatus", "Sync", 92.), ("health", "Health", 92.)]);
    cols.extend([
        ("revision", "Revision", 76.),
        ("lastSyncedAt", "Last sync", 76.),
        ("createdAt", "Age", 56.),
    ]);
    for (col, name, width) in cols {
        let current = if a.sort.is_empty() {
            "name"
        } else {
            a.sort.as_str()
        };
        let title = if col == current {
            format!("{name} {}", if a.descending { "▼" } else { "▲" })
        } else {
            name.to_string()
        };
        let head = area(format!("argo-sort-{col}"), name, p)
            .w(width)
            .h(28.)
            .min_w(0.)
            .child(label(title, 11.5, 600., p.sub))
            .on_press(move |s: &mut Workspace| {
                let a = &mut s.panel.argo;
                a.descending =
                    (a.sort == col || (a.sort.is_empty() && col == "name")) && !a.descending;
                a.sort = col.into();
            });
        headers = headers.child(if width == 0. { head.grow(1.) } else { head });
    }
    let table = col().w(table_width).h_full().child(headers);
    let mut rows = col().w_full().gap(2.);
    if groups.is_empty() {
        let message = if f.data["installed"] == false {
            "Argo CD Applications are not installed on this cluster."
        } else if items.is_empty() {
            "No applications found."
        } else {
            "Nothing matches the current filters."
        };
        rows = rows.child(label(message, 13., 400., p.sub).h(38.));
    }
    for (group, entries) in groups {
        if !group.is_empty() {
            let collapsed = a.collapsed.contains(&group);
            let name = group.clone();
            rows = rows.child(
                area(format!("argo-collapse-{group}"), &group, p)
                    .w_full()
                    .h(29.)
                    .px(7.)
                    .gap(7.)
                    .fill(p.ctrl)
                    .child(pic(
                        if collapsed { &i::RIGHT } else { &i::DOWN },
                        12.,
                        p.sub,
                    ))
                    .child(label(pretty(&group), 12., 600., tone(&group, p)))
                    .child(label(entries.len().to_string(), 12., 500., p.sub))
                    .on_press(move |s: &mut Workspace| toggle(&mut s.panel.argo.collapsed, &name)),
            );
            if collapsed {
                continue;
            }
        }
        for item in entries {
            let uid = val(item, "uid").to_owned();
            let selected = a.selected.contains(&uid);
            let focused = a.focus_uid == uid;
            let id = key(item);
            let age = |k: &str| {
                if val(item, k).is_empty() {
                    "–".to_string()
                } else {
                    fixture::relative_age(s, inventory::timestamp(val(item, k)))
                }
            };
            let dest = app_row::destination(item, single_dest);
            let title = format!(
                "{}  {}  {}",
                dest,
                val(item, "destName"),
                val(item, "destServer")
            );
            let mut cells = area(format!("argo-open-{id}"), &id, p)
                .min_w(0.)
                .grow(1.)
                .gap(4.)
                .h(35.)
                .child(app_row::name(item, &id, p))
                .child(
                    label(dest, 12., 400., p.sub)
                        .w(0.)
                        .grow(1.)
                        .min_w(0.)
                        .help(title),
                );
            if show_project {
                cells = cells.child(label(pretty(val(item, "project")), 12., 400., p.sub).w(91.))
            }
            let sync = status(item, "syncStatus");
            cells = cells
                .child(badge(sync, p))
                .child(badge(status(item, "health"), p));
            cells = cells
                .child(
                    label(
                        pretty(val(item, "revision"))
                            .chars()
                            .take(8)
                            .collect::<String>(),
                        12.,
                        400.,
                        p.sub,
                    )
                    .w(76.)
                    .help(val(item, "revision").to_owned()),
                )
                .child(label(age("lastSyncedAt"), 12., 400., p.sub).w(76.))
                .child(label(age("createdAt"), 12., 400., p.sub).w(56.));
            let entry = item.clone();
            let pin = entry.clone();
            let target = f.argo_target(item);
            let cells = cells.on_secondary_press(move |s: &mut Workspace, pos, _| {
                s.panel.argo.row_menu = Some((target.clone(), pos.x, pos.y))
            });
            rows = rows
                .child(
                    bar()
                        .gap(4.)
                        .fill(if focused {
                            p.blue.alpha(0.19)
                        } else if selected {
                            p.blue.alpha(0.11)
                        } else {
                            CLEAR
                        })
                        .child(check(&format!("argo-select-{id}"), selected, p).on_press(
                            move |s: &mut Workspace| toggle(&mut s.panel.argo.selected, &uid),
                        ))
                        .child(
                            cells
                                .on_press(move |s: &mut Workspace| {
                                    navigation::select(s, &entry, false)
                                })
                                .on_double_press(move |s: &mut Workspace| {
                                    navigation::select(s, &pin, true)
                                }),
                        ),
                )
                .child(hline(p));
        }
    }
    body.child(
        row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll_x()
            .child(table.child(scroll(rows))),
    )
}

fn check(id: &str, active: bool, p: P) -> El {
    area(id, "Select", p).size(28., 28.).center().child(
        row()
            .size(15., 15.)
            .center()
            .radius(4.)
            .border(1., if active { p.blue } else { p.dim })
            .fill(if active { p.blue } else { CLEAR })
            .child(label(if active { "✓" } else { "" }, 11., 600., WHITE)),
    )
}

#[path = "argo_topology_view.rs"]
pub(super) mod argo_topology_view;

fn detail(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let t = &f.target;
    let mut body = fill().gap(8.).child(
        bar()
            .child(
                button("argo-back", "Apps Overview", p)
                    .on_press(|s: &mut Workspace| s.argo_open(Value::Null)),
            )
            .child(space())
            .child(badge(status(t, "syncStatus"), p))
            .child(badge(status(t, "health"), p)),
    );
    let mut actions = bar();
    for (op, title) in [
        ("sync", "Sync Options…"),
        ("refresh", "Refresh"),
        ("hard-refresh", "Hard Refresh"),
    ] {
        actions = actions.child(
            button(&format!("argo-{op}"), title, p)
                .on_press(move |s: &mut Workspace| s.argo_review(op, false, None)),
        );
    }
    body = body.child(actions);
    let mut tabs = bar();
    for (section, title) in [
        ("", "Overview"),
        ("resources", "Resources"),
        ("topology", "Topology"),
        ("diff", "Diff"),
        ("history", "History"),
    ] {
        tabs = tabs.child(
            control(&format!("argo-tab-{title}"), title, f.section == section, p).on_press(
                move |s: &mut Workspace| {
                    if s.panel.pending.is_some() {
                        return;
                    }
                    s.panel.argo.poll = None;
                    s.panel.argo.graph = Default::default();
                    s.panel.argo.preview = false;
                    s.panel.section = section.into();
                    s.panel.error.clear();
                    if section == "topology" {
                        s.poll_application_tree(true);
                    } else if section == "diff" {
                        s.panel.argo.differences = Value::Null;
                        s.panel_load()
                    }
                },
            ),
        );
    }
    body = body.child(tabs);
    let mut content = col().w_full().gap(4.);
    match f.section.as_str() {
        "topology" => return body.child(argo_topology_view::render(s, p)),
        "diff" => return body.child(differences(s, p)),
        "resources" => {
            body = body.child(
                search(
                    field(
                        &f.second,
                        "argo-resource-search",
                        "Search resources",
                        p,
                        29.,
                    )
                    .on_edit(|s: &mut Workspace| &mut s.panel.second),
                    p,
                    29.,
                )
                .w_full(),
            );
            let q = f.second.text.trim().to_lowercase();
            let mut n = 0;
            for r in list(t, "resources") {
                let name = format!(
                    "{}  {}/{}",
                    val(r, "kind"),
                    val(r, "namespace"),
                    val(r, "name")
                );
                if !name.to_lowercase().contains(&q) {
                    continue;
                }
                n += 1;
                content = content.child(
                    bar()
                        .child(
                            label(&name, 13., 500., p.fg)
                                .grow(1.)
                                .min_w(0.)
                                .help(name.clone()),
                        )
                        .child(badge(status(r, "status"), p))
                        .child(badge(status(r, "health.status"), p)),
                );
                if !val(r, "health.message").is_empty() {
                    content = content.child(label(val(r, "health.message"), 12., 400., p.sub))
                }
            }
            if n == 0 {
                content = content.child(label("No matching resources.", 13., 400., p.sub))
            }
        }
        "history" => {
            let mut rows: Vec<_> = list(t, "history").iter().collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r["id"].as_i64()));
            if rows.is_empty() {
                content = content.child(label("No deployment history.", 13., 400., p.sub))
            }
            for (i, r) in rows.iter().enumerate() {
                let Some(id) = r["id"].as_i64() else { continue };
                let mut line = bar()
                    .child(label(format!("#{id}"), 12., 600., p.dim))
                    .child(
                        label(val(r, "revision"), 12.5, 500., p.fg)
                            .grow(1.)
                            .min_w(0.)
                            .help(val(r, "revision").to_owned()),
                    )
                    .child(label(val(r, "deployedAt"), 12., 400., p.sub));
                line = line.child(if i == 0 {
                    label("Current", 12., 600., p.blue)
                } else {
                    button(&format!("argo-rollback-{id}"), "Rollback", p).on_press(
                        move |s: &mut Workspace| s.argo_review("rollback", false, Some(id)),
                    )
                });
                content = content.child(line)
            }
        }
        _ => {
            for (key, name) in [
                ("project", "Project"),
                ("repoUrl", "Repository"),
                ("path", "Path"),
                ("targetRevision", "Target revision"),
                ("revision", "Synced Revision"),
                ("destName", "Destination"),
                ("destServer", "Server"),
                ("destNamespace", "Namespace"),
                ("reconciledAt", "Reconciled"),
                ("lastSyncedAt", "Last sync"),
                ("operationPhase", "Operation"),
                ("healthMessage", "Health"),
                ("message", "Message"),
            ] {
                if !val(t, key).is_empty() {
                    content = content.child(line(name, val(t, key), p))
                }
            }
            for source in list(t, "sources") {
                content = content.child(line(
                    "Source",
                    format!(
                        "{}  {}  {}  {}",
                        val(source, "repoURL"),
                        val(source, "path"),
                        val(source, "chart"),
                        val(source, "targetRevision")
                    ),
                    p,
                ))
            }
            for condition in list(t, "conditions") {
                content = content.child(line(val(condition, "type"), val(condition, "message"), p))
            }
        }
    }
    body.child(scroll(content))
}
fn differences(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let a = &f.argo;
    let rows = list(&a.differences, "items");
    let hidden = a.differences["hidden"].as_u64().unwrap_or_default();
    let mut body = fill().gap(7.);
    if hidden > 0 {
        body = body.child(label(
            format!("{hidden} Secret resource(s) hidden."),
            12.,
            500.,
            p.orange,
        ))
    }
    if !f.error.is_empty() || a.differences.is_null() {
        return body.child(button("argo-retry", "Retry", p).on_press(Workspace::panel_load));
    }
    if rows.is_empty() {
        return body.child(label("No visible differences.", 13., 400., p.sub));
    }
    let mut files = col().w_full().gap(4.);
    for (idx, r) in rows.iter().enumerate() {
        let text = format!("{} · {}", val(r, "kind"), key(r));
        files = files.child(
            area(format!("argo-diff-{idx}"), &text, p)
                .w_full()
                .h(37.)
                .px(7.)
                .fill(if idx == a.file {
                    p.blue.alpha(0.14)
                } else {
                    p.ctrl
                })
                .child(label(&text, 12., 500., p.fg).help(text.clone()))
                .on_press(move |s: &mut Workspace| s.panel.argo.select_file(idx)),
        );
    }
    let kit = Kit::neutral(p.dark);
    let view = rune_kit::diff::DiffView::new(
        |s: &Workspace| &s.panel.argo.diff,
        |s: &mut Workspace| &mut s.panel.argo.diff,
    )
    .key("argo-live-target")
    .header_height(0.)
    .sticky_headers(false)
    .scroll_bar(true)
    .build(s, &kit);
    body.child(
        row()
            .w_full()
            .h(0.)
            .grow(1.)
            .gap(8.)
            .child(col().w(185.).h_full().child(scroll(files)))
            .child(
                fill()
                    .child(
                        bar()
                            .child(label("Live", 13., 600., p.sub).w(0.).grow(1.))
                            .child(label("Target", 13., 600., p.sub).w(0.).grow(1.)),
                    )
                    .child(view),
            ),
    )
}
fn review(f: &Panel, r: &Review, p: P) -> El {
    let title = match r.action.as_str() {
        "sync" if r.dry_run => "Run Dry-Run",
        "sync" if r.prune => "Sync and prune",
        "sync" => "Sync",
        "rollback" => "Rollback",
        "hard-refresh" => "Hard Refresh",
        _ => "Refresh",
    };
    let mut body =
        fill()
            .gap(10.)
            .child(label(format!("{title} · {}", f.cluster), 16., 600., p.fg));
    let mut items = col().w_full().gap(6.);
    for target in &r.targets {
        items = items.child(line("Application", key(target), p));
    }
    if let Some(id) = r.history {
        let revision = list(&f.target, "history")
            .iter()
            .find(|t| t["id"] == id)
            .map(|t| val(t, "revision"))
            .unwrap_or_default();
        items = items.child(line("Deploy revision", format!("#{id}  {revision}"), p))
    }
    if r.action == "sync" {
        items = items.child(
            bar()
                .child(label("Strategy", 12., 500., p.sub))
                .child(
                    control("argo-apply", "Apply", !r.hooks, p).on_press(|s: &mut Workspace| {
                        if let Some(r) = &mut s.panel.argo.review {
                            r.hooks = false
                        }
                    }),
                )
                .child(
                    control("argo-hooks", "Hook", r.hooks, p).on_press(|s: &mut Workspace| {
                        if let Some(r) = &mut s.panel.argo.review {
                            r.hooks = true
                        }
                    }),
                ),
        );
        items = items.child(
            field(
                &r.revision,
                "argo-revision",
                "Revision (defaults to the configured target)",
                p,
                30.,
            )
            .on_edit(|s: &mut Workspace| &mut s.panel.argo.review.as_mut().unwrap().revision),
        );
    }
    if matches!(r.action.as_str(), "sync" | "rollback") {
        for (id, name, on) in [
            ("prune", "Prune resources absent from Git", r.prune),
            ("dry-run", "Dry run", r.dry_run),
            ("force", "Force", r.force),
            ("replace", "Replace", r.replace),
        ] {
            if r.action == "rollback" && id != "prune" {
                continue;
            }
            items = items.child(
                control(
                    &format!("argo-option-{id}"),
                    &format!("{}  {name}", if on { "✓" } else { "○" }),
                    on,
                    p,
                )
                .w_full()
                .on_press(move |s: &mut Workspace| {
                    if let Some(r) = &mut s.panel.argo.review {
                        match id {
                            "prune" => r.prune = !r.prune,
                            "force" => r.force = !r.force,
                            "replace" => r.replace = !r.replace,
                            _ => r.dry_run = !r.dry_run,
                        }
                    }
                }),
            );
        }
        if r.prune || r.force || r.replace {
            items = items.child(label(
                "These options can remove or recreate resources.",
                12.,
                600.,
                p.red,
            ))
        }
    }
    if r.action == "sync" && !f.target.is_null() && !list(&f.target, "resources").is_empty() {
        let text = if r.resources.is_empty() {
            "All resources".into()
        } else {
            format!("Only {} selected resources", r.resources.len())
        };
        items = items.child(label(text, 13., 600., p.sub));
        for (idx, item) in list(&f.target, "resources").iter().enumerate() {
            items = items.child(
                bar()
                    .child(
                        check(&format!("argo-scope-{idx}"), r.resources.contains(&idx), p)
                            .on_press(move |s: &mut Workspace| {
                                if let Some(r) = &mut s.panel.argo.review {
                                    if !r.resources.remove(&idx) {
                                        r.resources.insert(idx);
                                    }
                                }
                            }),
                    )
                    .child(label(
                        format!("{}  {}", val(item, "kind"), key(item)),
                        12.5,
                        500.,
                        p.fg,
                    )),
            );
        }
    }
    body = body.child(scroll(items));
    body.child(
        bar()
            .child(space())
            .child(button("argo-cancel", "Cancel", p).on_press(Workspace::panel_close))
            .child(
                primary(
                    "argo-confirm",
                    title,
                    p,
                    r.prune || r.force || r.replace || r.action == "rollback",
                )
                .on_press(Workspace::argo_commit),
            ),
    )
}

pub(super) fn render(s: &Workspace, p: P, width: f32) -> El {
    let f = &s.panel;
    if let Some(r) = &f.argo.review {
        return review(f, r, p);
    }
    let mut body = fill().gap(6.);
    if !f.argo.feedback.is_empty() {
        body = body.child(label(&f.argo.feedback, 12., 500., p.green))
    }
    navigation::layout(s, body, p, width)
}
