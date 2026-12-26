//! Helm release list, detail, revision history and reviewed changes.
use super::*;
#[path = "inspector_helm.rs"]
mod inspector_helm;

fn scroll() -> El {
    fill().scroll(ScrollSpec {
        stick_bottom: false,
    })
}
fn release_list(f: &Panel, p: P, width: f32) -> El {
    let query = f.filter.text.to_lowercase();
    let mut releases: Vec<_> = f
        .data
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| fits(v, &query) || val(v, "chart").to_lowercase().contains(&query))
        .collect();
    let sort = if f.helm.sort.is_empty() {
        "name"
    } else {
        &f.helm.sort
    };
    releases.sort_by(|a, b| {
        let order = if sort == "revision" {
            inventory::num(a, sort).cmp(&inventory::num(b, sort))
        } else {
            val(a, sort).cmp(val(b, sort))
        };
        if f.helm.descending {
            order.reverse()
        } else {
            order
        }
    });
    let mut header = bar();
    let fields = [
        ("name", "Name"),
        ("namespace", "Namespace"),
        ("status", "Status"),
        ("chart", "Chart"),
        ("revision", "Revision"),
        ("appVersion", "App Version"),
        ("updated", "Updated"),
    ];
    for &(k, name) in &fields {
        let marker = if k != sort {
            ""
        } else if f.helm.descending {
            " ↓"
        } else {
            " ↑"
        };
        header = header.child(
            area(format!("helm-sort-{k}"), name, p)
                .w(0.)
                .grow(1.)
                .h(30.)
                .child(label(format!("{name}{marker}"), 12., 600., p.sub))
                .on_press(move |s: &mut Workspace| {
                    let h = &mut s.panel.helm;
                    h.descending =
                        (h.sort == k || (h.sort.is_empty() && k == "name")) && !h.descending;
                    h.sort = k.into();
                }),
        );
    }
    let mut body = scroll();
    if releases.is_empty() {
        body = body.child(
            label(
                if query.is_empty() {
                    "No Helm releases found"
                } else {
                    "No matching releases"
                },
                13.,
                400.,
                p.sub,
            )
            .h(50.),
        );
    }
    for (i, v) in releases.into_iter().enumerate() {
        let mut item = area(format!("report-row-{i}"), val(v, "name"), p)
            .w_full()
            .h(36.)
            .gap(7.);
        for &(k, _) in &fields {
            let text = match k {
                "revision" => v[k].to_string(),
                "chart" => format!("{}-{}", val(v, k), val(v, "chartVersion")),
                _ => val(v, k).to_string(),
            };
            let c = if k == "status" && text == "deployed" {
                p.green
            } else if k == "status" && text == "failed" {
                p.red
            } else {
                p.fg
            };
            item = item.child(
                label(&text, 12.5, if k == "name" { 550. } else { 400. }, c)
                    .help(text.clone())
                    .w(0.)
                    .grow(1.),
            );
        }
        let release = v.clone();
        body = body
            .child(item.on_press(move |s: &mut Workspace| s.helm_open(&release)))
            .child(hline(p));
    }
    fill().gap(6.).child(searchbar(f, p)).child(
        row().w_full().grow(1.).min_h(0.).scroll_x().child(
            col()
                .w(width.max(880.))
                .h_full()
                .gap(6.)
                .child(header)
                .child(hline(p))
                .child(body),
        ),
    )
}

fn code(contents: String, p: P) -> El {
    scroll().child(
        text(contents)
            .wrap()
            .w_full()
            .font(TextStyle::new(12.5, 400.).mono().lh(19.))
            .color(p.fg),
    )
}

fn review(f: &Panel, p: P) -> El {
    let (action, consequence) = match f.helm.operation.as_str() {
        "upgrade" => (
            "Upgrade",
            "Helm dry run completed. The rendered manifest below can contain secrets.".to_string(),
        ),
        "rollback" => (
            "Rollback",
            format!(
                "Restore revision {} as a new release revision. This changes live resources.",
                f.helm.target
            ),
        ),
        _ => (
            "Uninstall",
            "Remove this release, its managed resources and its release history.".into(),
        ),
    };
    let mut body = fill()
        .gap(6.)
        .child(label(format!("Confirm {action}"), 16., 600., p.fg))
        .child(line("Cluster", &f.cluster, p))
        .child(line("Release", format!("{}/{}", f.namespace, f.focus), p))
        .child(line(
            "Chart",
            format!(
                "{} {}   ·   revision {}",
                val(&f.helm.release, "chart"),
                val(&f.helm.release, "chartVersion"),
                f.helm.revision
            ),
            p,
        ))
        .child(
            text(consequence)
                .wrap()
                .w_full()
                .font(TextStyle::new(13., 500.))
                .color(p.orange),
        );
    if action == "Upgrade" {
        body = body.child(code(val(&f.helm.preview, "manifest").into(), p))
    }
    body.child(
        bar()
            .child(el().grow(1.))
            .child(button("helm-cancel", "Cancel", p).on_press(|s: &mut Workspace| s.helm_cancel()))
            .child(
                primary("helm-confirm", action, p, action == "Uninstall")
                    .on_press(|s: &mut Workspace| s.helm_commit()),
            ),
    )
}

fn history(f: &Panel, p: P) -> El {
    let mut body = scroll()
        .gap(3.)
        .child(label("Chart Information", 13., 600., p.fg).h(30.));
    for (key, title) in [
        ("chart", "Chart"),
        ("chartVersion", "Chart Version"),
        ("appVersion", "App Version"),
        ("updated", "Updated"),
        ("description", "Description"),
    ] {
        let value = val(&f.helm.release, key);
        if !value.is_empty() {
            body = body.child(line(title, value, p))
        }
    }
    body = body
        .child(hline(p))
        .child(label("Release History", 13., 600., p.fg).h(30.));
    let entries = inventory::list(&f.data, "entries");
    if entries.is_empty() {
        if f.pending.is_some() {
            return body.child(inspector_helm::history_skeleton(p));
        }
        if f.error.is_empty() {
            return body.child(label("No history available", 12., 400., p.sub).h(34.));
        }
        return body;
    }
    for entry in entries {
        let rev = inventory::num(entry, "revision");
        let mut item = bar()
            .child(label(format!("#{rev}"), 13., 600., p.fg).w(48.))
            .child(
                label(
                    val(entry, "status"),
                    12.,
                    500.,
                    if val(entry, "status") == "deployed" {
                        p.green
                    } else {
                        p.sub
                    },
                )
                .w(98.),
            )
            .child(label(val(entry, "chart"), 12., 500., p.fg).grow(1.))
            .child(label(val(entry, "updated"), 12., 400., p.sub));
        if rev == f.helm.revision {
            item = item.child(label("Current", 12., 500., p.blue).w(85.));
        } else if rev > 0 && rev < f.helm.revision {
            item = item.child(
                button(&format!("helm-rollback-{rev}"), "Rollback", p)
                    .on_press(move |s: &mut Workspace| s.helm_review("rollback", rev)),
            );
        }
        body = body.child(item).child(hline(p));
    }
    if f.data["hasMore"] == true {
        body = body.child(button("helm-more", "Load 10 more revisions", p).on_press(
            |s: &mut Workspace| {
                if s.panel.pending.is_some() {
                    return;
                }
                s.panel.helm.limit += 10;
                s.panel_load()
            },
        ));
    }
    body
}

fn detail(f: &Panel, p: P) -> El {
    let mut body = scroll().gap(4.);
    if let Some(fields) = f.data["chartMetadata"].as_object() {
        body = body.child(label("Chart Metadata", 13., 600., p.fg).h(32.));
        for (k, v) in fields {
            let value = v
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string());
            if !value.is_empty() {
                body = body.child(line(k, value, p))
            }
        }
    }
    let notes = val(&f.data, "notes");
    if !notes.is_empty() {
        body = body
            .child(label("Release Notes", 13., 600., p.fg).h(32.))
            .child(
                text(notes.to_owned())
                    .wrap()
                    .w_full()
                    .font(TextStyle::new(12., 400.).mono())
                    .color(p.fg),
            );
    }
    for (k, title) in [("resources", "Managed Resources"), ("hooks", "Hooks")] {
        let rows = inventory::list(&f.data, k);
        if rows.is_empty() {
            continue;
        }
        body = body.child(label(format!("{title} ({})", rows.len()), 13., 600., p.fg).h(32.));
        for v in rows {
            body = body.child(line(
                val(v, "kind"),
                format!("{}    {}", val(v, "name"), val(v, "namespace")),
                p,
            ));
        }
    }
    body
}

pub(super) fn render(f: &Panel, p: P, width: f32, height: f32) -> El {
    if f.focus.is_empty() {
        return release_list(f, p, width);
    }
    if !f.helm.preview.is_null() {
        return review(f, p);
    }
    let editing = f.section == "edit";
    let mut top = bar();
    if !editing {
        top = top.child(
            button("all-releases", "All releases", p)
                .on_press(|s: &mut Workspace| s.open_panel(Helm)),
        );
    }
    top = top.child(
        label(
            format!("{}/{}  ·  #{}", f.namespace, f.focus, f.helm.revision),
            14.,
            600.,
            p.fg,
        )
        .grow(1.),
    );
    if editing {
        top = top.child(
            button("helm-back", "Cancel", p).on_press(|s: &mut Workspace| {
                if s.panel.dirty() {
                    s.panel_close()
                } else {
                    s.helm_section("history")
                }
            }),
        );
        if f.loaded {
            top = top.child(
                primary("helm-preview", "Review upgrade", p, false)
                    .on_press(|s: &mut Workspace| s.helm_review("upgrade", 0)),
            );
        }
        let mut body = fill().gap(8.).child(top).child(label(
            "values.yaml    ·    User-supplied values only",
            12.,
            500.,
            p.sub,
        ));
        if f.loaded {
            let mut kit = Kit::neutral(p.dark);
            kit.c.layer_01 = p.bg;
            kit.c.text_base = p.fg;
            let editor = CodeEditor::new(&f.doc)
                .language("yaml")
                .style(TextStyle::new(12., 400.).mono().lh(20.))
                .line_numbers(true)
                .gutter_width(50.)
                .tab_width(2)
                .wrap(true)
                .plain()
                .height((height - 164.).max(60.))
                .on_edit(|s: &mut Workspace| &mut s.panel.doc)
                .build(&kit)
                .key("helm-editor");
            body = body.child(fill().clip_rounded(0.).child(editor));
        }
        return body;
    }
    top = top
        .child(button("helm-edit", "Edit", p).on_press(|s: &mut Workspace| s.helm_section("edit")))
        .child(
            button("helm-uninstall", "Uninstall", p)
                .on_press(|s: &mut Workspace| s.helm_review("uninstall", 0)),
        );
    let mut tabs = bar();
    for (key, title) in [
        ("history", "History"),
        ("values", "Values"),
        ("manifest", "Manifest"),
        ("detail", "Details"),
    ] {
        tabs = tabs.child(
            button(&format!("report-{key}"), title, p)
                .fill(if key == f.section {
                    p.blue.alpha(0.18)
                } else {
                    p.ctrl
                })
                .on_press(move |s: &mut Workspace| s.helm_section(key)),
        );
    }
    let mut body = fill().gap(8.).child(top).child(tabs).child(hline(p));
    match f.section.as_str() {
        "history" => body.child(history(f, p)),
        "detail" => body.child(detail(f, p)),
        _ => {
            let values = f.section == "values";
            if f.data.is_null() || (!values && val(&f.data, "manifest").is_empty()) {
                if f.pending.is_some() {
                    return body.child(inspector_helm::code_block_skeleton(width, p));
                }
                if !f.error.is_empty() {
                    return body;
                }
                if values {
                    return body
                        .child(label("No values configured", 12., 400., p.sub).h(34.))
                        .child(
                            button("helm-configure", "Configure Values", p)
                                .on_press(|s: &mut Workspace| s.helm_section("edit")),
                        );
                }
                return body.child(label("No manifest available", 12., 400., p.sub).h(34.));
            }
            let mut title = bar();
            let contents = if values {
                title = title
                    .child(label("values.yaml", 12., 600., p.sub).grow(1.))
                    .child(
                        button(
                            "helm-computed",
                            if f.helm.computed {
                                "✓ Show computed"
                            } else {
                                "Show computed"
                            },
                            p,
                        )
                        .on_press(|s: &mut Workspace| {
                            if s.panel.pending.is_some() {
                                return;
                            }
                            s.panel.helm.computed = !s.panel.helm.computed;
                            s.panel_load()
                        }),
                    );
                let mut out = String::new();
                if let Ok(docs) = yaml_rust2::YamlLoader::load_from_str(&f.data.to_string())
                    && let Some(v) = docs.first()
                {
                    let _ = yaml_rust2::YamlEmitter::new(&mut out).dump(v);
                }
                out
            } else {
                title = title.child(label("manifest.yaml", 12., 600., p.sub).grow(1.));
                val(&f.data, "manifest").to_string()
            };
            let copy = contents.clone();
            title = title.child(
                button("helm-copy", "Copy", p)
                    .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(copy.clone())),
            );
            body = body.child(title).child(label(
                "Release configuration may contain sensitive values.",
                12.,
                500.,
                p.orange,
            ));
            body.child(code(contents, p))
        }
    }
}
