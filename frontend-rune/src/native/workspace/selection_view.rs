use super::*;
use rune_kit::diff::{DiffMode, DiffView};
use selection::{FIELDS, SOURCES};

pub(super) fn review(f: &Panel, p: P) -> El {
    let targets = list(&f.target, "targets");
    let action = val(&f.target, "action");
    let kind = val(&f.target, "op");
    let results = list(&f.data, "results");
    let ready = f.section == "ready" && f.pending.is_none();
    let applied = results.iter().filter(|v| v["applied"] == true).count();
    let explanation = match kind {
        "clearFinalizers" => {
            "Removing finalizers can leave external resources behind and cause immediate deletion."
        }
        "forceRefresh" => "Writes a refresh timestamp to each resource’s annotations.",
        "restart" => "Updates each workload’s pod template to trigger a rolling restart.",
        _ => "Deletes each listed resource. This cannot be undone.",
    };
    let mut body = fill()
        .gap(8.)
        .child(label(
            format!("{action} · {} selected", targets.len()),
            15.,
            600.,
            p.fg,
        ))
        .child(
            text(explanation)
                .wrap()
                .font(TextStyle::new(12.5, 400.))
                .color(p.sub)
                .w_full(),
        );
    let mut items = col().w_full().gap(4.);
    for (n, item) in targets.iter().enumerate() {
        let res = results.get(n);
        let err = res.map(|r| val(r, "error")).unwrap_or_default();
        let name = format!(
            "{}  {}/{}",
            val(item, "kind"),
            val(item, "namespace"),
            val(item, "name")
        );
        items = items.child(
            row()
                .w_full()
                .h(28.)
                .center_y()
                .child(label(&name, 12.5, 500., p.fg).help(name.clone()).grow(1.))
                .child(label(
                    if !err.is_empty() {
                        "Failed"
                    } else if res.is_some_and(|r| r["applied"] == true) {
                        "Applied"
                    } else if ready {
                        "Validated"
                    } else {
                        "Not applied"
                    },
                    12.,
                    500.,
                    if err.is_empty() { p.sub } else { p.red },
                )),
        );
        if !err.is_empty() {
            items = items.child(label(err, 12., 400., p.red).help(err.to_owned()));
        }
    }
    body = body.child(
        fill()
            .key("bulk-review")
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(items),
    );
    let note = if f.loaded {
        format!("Applied {applied} of {}.", targets.len())
    } else if ready {
        "Dry run passed. Confirm this exact selection.".into()
    } else if f.pending.is_some() {
        "Waiting for Kubernetes…".into()
    } else if results.is_empty() && f.error.is_empty() {
        "Offline demo. Changes are disabled.".into()
    } else {
        "No changes confirmed. Refresh and retry.".into()
    };
    let mut footer = bar().child(label(note, 12., 500., p.sub).grow(1.));
    if f.pending.is_none() {
        footer = footer.child(
            button("bulk-cancel", if f.loaded { "Done" } else { "Cancel" }, p)
                .on_press(Workspace::panel_close),
        );
        if ready {
            footer = footer.child(
                primary(
                    "bulk-confirm",
                    action,
                    p,
                    matches!(kind, "clearFinalizers" | "delete"),
                )
                .on_press(|s: &mut Workspace| s.bulk_submit(false)),
            )
        }
    }
    body.child(footer)
}
fn toggle(key: &str, name: &str, on: bool, p: P) -> El {
    area(key, name, p)
        .px(8.)
        .h(26.)
        .center()
        .fill(if on { p.blue } else { p.ctrl })
        .child(label(name, 12., 500., if on { WHITE } else { p.fg }))
}
fn side_editor(s: &Workspace, n: usize, p: P) -> El {
    let c = &s.panel.comparison;
    let mut fields = col().w_full().gap(5.);
    for (i, key) in FIELDS.iter().enumerate() {
        fields = fields.child(
            bar()
                .child(
                    label(
                        [
                            "Cluster",
                            "API group",
                            "API version",
                            "Kind",
                            "Namespace",
                            "Name",
                        ][i],
                        12.,
                        500.,
                        p.sub,
                    )
                    .w(94.),
                )
                .child(
                    row()
                        .grow(1.)
                        .min_w(0.)
                        .px(8.)
                        .center_y()
                        .fill(p.ctrl)
                        .radius(6.)
                        .child(
                            field(
                                &c.fields[i],
                                &format!("compare-{key}"),
                                [
                                    "Context name",
                                    "Core (empty)",
                                    "v1",
                                    "Pod",
                                    "Cluster scoped (empty)",
                                    "Resource name",
                                ][i],
                                p,
                                28.,
                            )
                            .on_edit(move |s: &mut Workspace| &mut s.panel.comparison.fields[i]),
                        ),
                ),
        );
    }
    let mut sources = bar();
    for (i, source) in SOURCES.iter().enumerate() {
        sources = sources.child(
            toggle(
                &format!("source-{source}"),
                ["Live", "Last applied", "Helm manifest"][i],
                i == c.source,
                p,
            )
            .on_press(move |s: &mut Workspace| s.panel.comparison.source = i),
        )
    }
    let mut choices = col().w_full();
    let term = c.fields[0].text.to_lowercase();
    for cluster in s
        .desk
        .clusters
        .iter()
        .filter(|v| v.to_lowercase().contains(&term))
    {
        let name = cluster.clone();
        choices = choices.child(
            area(format!("compare-context-{name}"), cluster, p)
                .w_full()
                .h(25.)
                .child(label(cluster, 12., 400., p.fg))
                .on_press(move |s: &mut Workspace| {
                    s.panel.comparison.fields[0] = TextEdit::new(&name)
                }),
        );
    }
    let mut loaded = col().w_full().gap(2.);
    let mut ids = std::collections::BTreeSet::new();
    if c.fields[0].text == s.desk.current().cluster {
        let term = c.fields[5].text.to_lowercase();
        for id in s.grid.leaves.values().flat_map(|l| l.tabs.iter().copied()) {
            let d = s.list(id);
            let k = d.current().kind;
            for key in d
                .inventory
                .visible
                .iter()
                .filter(|key| key.to_lowercase().contains(&term))
            {
                let Some(item) = d.inventory.rows.get(key) else {
                    continue;
                };
                let title = format!("{} · {key}", k.3);
                if !ids.insert(title.clone()) {
                    continue;
                }
                let ns = item.ns.clone();
                let name = item.name.clone();
                loaded = loaded.child(
                    area(format!("compare-pick-{id}-{key}"), &title, p)
                        .h(27.)
                        .w_full()
                        .child(label(&title, 12., 400., p.fg))
                        .on_press(move |s: &mut Workspace| {
                            let fields = &mut s.panel.comparison.fields;
                            for (i, text) in [k.2, "v1", k.3, &ns, &name].iter().enumerate() {
                                fields[i + 1] = TextEdit::new(*text)
                            }
                        }),
                );
                if ids.len() >= 100 {
                    break;
                }
            }
        }
    }
    fill()
        .gap(7.)
        .child(label(
            if n == 0 { "Resource A" } else { "Resource B" },
            13.,
            600.,
            p.fg,
        ))
        .child(
            row()
                .w_full()
                .min_h(0.)
                .grow(1.)
                .gap(14.)
                .child(
                    fill()
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(fields.child(sources)),
                )
                .child(
                    fill()
                        .gap(6.)
                        .child(label("Matching contexts", 12., 600., p.sub))
                        .child(
                            fill()
                                .key("compare-contexts")
                                .scroll(ScrollSpec {
                                    stick_bottom: false,
                                })
                                .child(choices),
                        )
                        .child(label("Loaded resources", 12., 600., p.sub))
                        .child(
                            fill()
                                .key("compare-loaded")
                                .scroll(ScrollSpec {
                                    stick_bottom: false,
                                })
                                .child(loaded),
                        ),
                ),
        )
        .child(
            bar()
                .child(space())
                .child(
                    button("compare-cancel", "Cancel", p).on_press(|s: &mut Workspace| {
                        s.panel.comparison.edit = None;
                        s.panel.error.clear()
                    }),
                )
                .child(
                    primary("compare-apply", "Apply", p, false)
                        .on_press(Workspace::set_comparison_side),
                ),
        )
}
pub(in crate::view) fn tab(s: &Workspace, p: P, pane: Id) -> El {
    let active = s.comparison_on(pane);
    let close = move |s: &mut Workspace| {
        if s.comparison_on(pane) {
            s.panel_close()
        } else {
            s.grid.comparison = None
        }
    };
    area("compare-tab", "Compare", p)
        .h(26.)
        .w(104.)
        .pl(9.)
        .pr(5.)
        .fill(if active { p.card } else { CLEAR })
        .box_shadow(tab_shadow(active, p))
        .child(pic(
            &i::ROW_CONFIGMAPS,
            14.,
            if active { p.blue } else { p.dim },
        ))
        .child(el().w(7.))
        .child(label("Compare", 11.5, 400., if active { p.fg } else { p.sub }).grow(1.))
        .child(
            area(
                if active {
                    "panel-close"
                } else {
                    "close-comparison"
                },
                "Close comparison",
                p,
            )
            .size(16., 16.)
            .center()
            .child(pic(&i::X, 11., p.dim))
            .on_press(close),
        )
        .on_middle_press(close)
        .on_press(move |s: &mut Workspace| s.resume_comparison(pane))
}
fn letter(n: usize, p: P) -> El {
    let ink = if n == 0 { p.red } else { p.green };
    row()
        .size(18., 18.)
        .center()
        .radius(5.)
        .fill(ink.alpha(0.18))
        .child(label(if n == 0 { "A" } else { "B" }, 11.5, 600., ink))
}
fn segment(key: &str, text: &str, on: bool, p: P) -> El {
    area(key, text, p)
        .px(8.)
        .h(20.)
        .center()
        .radius(5.)
        .fill(if on { p.win } else { CLEAR })
        .child(label(text, 11.5, 500., if on { p.fg } else { p.sub }))
}
fn segment_bar(p: P) -> El {
    row().center_y().h(22.).px(2.).fill(p.ctrl).radius(6.)
}
fn card(s: &Workspace, n: usize, p: P, w: f32) -> El {
    let c = &s.panel.comparison;
    let v = &c.sides[n];
    let key = if n == 0 { "compare-A" } else { "compare-B" };
    let name = if val(v, "name").is_empty() {
        "Choose a resource…".to_string()
    } else if val(v, "namespace").is_empty() {
        val(v, "name").to_owned()
    } else {
        format!("{}/{}", val(v, "namespace"), val(v, "name"))
    };
    let mut controls = row().h(24.).w_full().center_y().gap(7.);
    let mut sources = segment_bar(p);
    for (i, source) in SOURCES.iter().enumerate() {
        sources = sources.child(
            segment(
                &format!("compare-{n}-{source}"),
                ["Live", "Last applied", "Helm"][i],
                v["source"] == *source,
                p,
            )
            .on_press(move |s: &mut Workspace| {
                s.panel.comparison.sides[n]["source"] = SOURCES[i].into();
                s.compare_load()
            }),
        );
    }
    if w >= 380. {
        for k in ["cluster", "namespace"] {
            let text = val(v, k);
            controls = controls.child(
                area(format!("compare-{n}-{k}"), k, p)
                    .h(23.)
                    .px(6.)
                    .gap(5.)
                    .min_w(0.)
                    .shrink()
                    .fill(p.ctrl)
                    .child(
                        label(
                            if text.is_empty() {
                                "All namespaces"
                            } else {
                                text
                            },
                            12.,
                            500.,
                            p.fg,
                        )
                        .min_w(0.)
                        .shrink(),
                    )
                    .child(
                        el().size(16., 16.)
                            .radius(4.)
                            .center()
                            .fill(p.blue)
                            .child(pic(&i::DOWN, 12., WHITE)),
                    )
                    .on_press(move |s: &mut Workspace| s.panel.comparison.edit_side(n)),
            );
        }
    }
    let field = field(
        &c.queries[n],
        &format!("compare-search-{n}"),
        "Search for another resource…",
        p,
        22.,
    )
    .on_edit(move |s: &mut Workspace| &mut s.panel.comparison.queries[n]);
    col()
        .grow(1.)
        .w(0.)
        .min_w(0.)
        .h(101.5)
        .fill(p.card)
        .border(1., p.line)
        .radius(12.)
        .px(12.)
        .py(10.)
        .gap(8.)
        .clip_rounded(12.)
        .child(
            area(key, &name, p)
                .w_full()
                .h(19.5)
                .gap(7.)
                .child(letter(n, p))
                .child(label(val(v, "kind"), 12., 400., p.sub))
                .child(
                    label(&name, 13., 500., p.fg)
                        .grow(1.)
                        .min_w(0.)
                        .help(name.clone()),
                )
                .on_press(move |s: &mut Workspace| s.panel.comparison.edit_side(n)),
        )
        .child(controls.child(sources))
        .child(search(field, p, 22.).w_full())
}
pub(in crate::view) fn compare(s: &Workspace, p: P, w: f32) -> El {
    let f = &s.panel;
    let c = &f.comparison;
    let mut body = fill();
    if let Some(n) = c.edit {
        if !f.error.is_empty() {
            body = body.child(label(&f.error, 12., 400., p.red));
        }
        return body.padding(14.).child(side_editor(s, n, p));
    }
    let v = &f.data;
    let stats = &v["stats"];
    let mut title = row()
        .center_y()
        .gap(10.)
        .child(label("Compare", 15., 600., p.fg));
    let detail = if f.pending.is_some() {
        "Comparing…".into()
    } else if v["identical"] == true {
        "No differences".into()
    } else {
        [
            ("changed", "changed"),
            ("added", "only in B"),
            ("removed", "only in A"),
        ]
        .into_iter()
        .filter_map(|(k, text)| {
            stats[k]
                .as_u64()
                .filter(|n| *n > 0)
                .map(|n| format!("{n} {text}"))
        })
        .collect::<Vec<_>>()
        .join(" · ")
    };
    title = title.child(label(detail, 12.5, 400., p.sub).min_w(0.).shrink());
    let mut options = segment_bar(p);
    for (key, name) in [
        ("includeStatus", "Status"),
        ("includeMetadata", "Metadata"),
        ("keepDefaults", "Defaults"),
        ("includeUndeclared", "Undeclared"),
    ] {
        if key == "includeUndeclared"
            && (c.sides[0]["source"] == "live") == (c.sides[1]["source"] == "live")
        {
            continue;
        }
        let active = c.options.get(key) == Some(&true);
        options = options.child(
            segment(key, name, active, p).on_press(move |s: &mut Workspace| {
                s.panel.comparison.options.insert(key, !active);
                s.compare_load();
            }),
        )
    }
    let mode = segment_bar(p)
        .child(
            segment("changes-only", "Changes only", !c.unchanged, p).on_press(
                |s: &mut Workspace| {
                    let c = &mut s.panel.comparison;
                    c.unchanged = !c.unchanged;
                    c.diff.set_gaps_expanded(c.unchanged)
                },
            ),
        )
        .child(
            segment("inline", "Inline", c.inline, p).on_press(|s: &mut Workspace| {
                let c = &mut s.panel.comparison;
                c.inline = !c.inline;
                c.diff.set_mode(if c.inline {
                    DiffMode::Unified
                } else {
                    DiffMode::Split
                })
            }),
        );
    let mut tools = row().center_y().gap(8.);
    if w > 900. {
        tools = tools.child(label("Include", 11.5, 400., p.dim));
    }
    tools = tools.child(options).child(mode).child(
        area("panel-refresh", "Refresh", p)
            .size(24., 24.)
            .center()
            .child(pic(&i::RELOAD, 14., p.sub))
            .on_press(Workspace::panel_refresh),
    );
    let mut ai = row().center_y().gap(8.);
    if v["identical"] == false && stats.is_object() {
        for (key, text, reconcile) in [
            ("explain-diff", "Explain differences", false),
            ("reconcile", "Reconcile", true),
        ] {
            let ink = rgb(if p.dark { 0xc26ee8 } else { 0x8835bc });
            ai = ai.child(
                area(key, text, p)
                    .h(24.)
                    .px(9.)
                    .fill(p.win)
                    .border(1., p.line)
                    .gap(5.)
                    .child(pic(&i::AI, 13., ink))
                    .child(label(text, 11.5, 500., ink))
                    .on_press(move |s: &mut Workspace| s.compare_draft(reconcile)),
            )
        }
    }
    let head = row()
        .h(43.)
        .w_full()
        .px(16.)
        .center_y()
        .gap(8.)
        .fill(p.bar)
        .child(title)
        .child(space());
    if w >= 940. {
        body = body.child(head.child(tools).child(ai))
    } else {
        body = body.child(head.child(ai)).child(
            row()
                .h(32.)
                .w_full()
                .px(12.)
                .fill(p.bar)
                .center_y()
                .child(tools),
        )
    }
    let pickers = row()
        .h(125.5)
        .w_full()
        .px(14.)
        .fill(p.win)
        .center_y()
        .gap(10.)
        .child(card(s, 0, p, (w - 76.) / 2.))
        .child(
            area("swap", "Swap A and B", p)
                .size(28., 28.)
                .center()
                .child(label("⇄", 18., 500., p.sub))
                .on_press(|s: &mut Workspace| {
                    let c = &mut s.panel.comparison;
                    c.sides.swap(0, 1);
                    c.queries = Default::default();
                    s.compare_load();
                }),
        )
        .child(card(s, 1, p, (w - 76.) / 2.));
    body = body.child(hline(p)).child(pickers).child(hline(p));
    if let Some(n) = c
        .queries
        .iter()
        .position(|q| q.text.trim().chars().count() >= 2)
    {
        let candidates = s.compare_candidates(n);
        let mut results = col().w_full().gap(2.);
        let text = if !c.search_error[n].is_empty() {
            c.search_error[n].clone()
        } else if c.searching[n].is_some() {
            "Searching…".into()
        } else if candidates.is_empty() {
            "No matches. Click the resource name to enter a reference manually.".into()
        } else {
            format!("{} matching resources", candidates.len())
        };
        results = results.child(bar().child(label(text, 12., 500., p.sub).grow(1.)).child(
            button("compare-clear", "Clear", p).on_press(move |s: &mut Workspace| {
                s.panel.comparison.queries[n] = TextEdit::default()
            }),
        ));
        for (i, v) in candidates.into_iter().enumerate() {
            let name = format!(
                "{} · {}/{}",
                val(&v, "kind"),
                val(&v, "namespace"),
                val(&v, "name")
            );
            results = results.child(
                area(format!("compare-match-{i}"), &name, p)
                    .h(29.)
                    .px(8.)
                    .w_full()
                    .child(label(name, 13., 400., p.fg))
                    .on_press(move |s: &mut Workspace| s.set_candidate(n, v.clone())),
            );
        }
        return body.child(
            fill()
                .padding(12.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(results),
        );
    }
    body = body.child(el().h(12.)).px(0.);
    if !f.error.is_empty() {
        return body.child(
            bar()
                .px(14.)
                .child(
                    label(&f.error, 12., 500., p.red)
                        .grow(1.)
                        .help(f.error.clone()),
                )
                .child(button("compare-retry", "Retry", p).on_press(Workspace::panel_refresh)),
        );
    }
    if v.is_null() {
        return body.child(fill().center().child(label(
            if f.pending.is_some() {
                "Comparing…"
            } else {
                "Pick two resources to compare"
            },
            15.,
            500.,
            p.sub,
        )));
    }
    for side in ["a", "b"] {
        let err = val(&v[side], "error");
        if !err.is_empty() {
            body = body.child(
                label(format!("{} · {err}", side.to_uppercase()), 12., 500., p.red)
                    .help(err.to_owned())
                    .px(14.),
            )
        }
    }
    for note in list(v, "notes").iter().filter_map(Value::as_str).take(2) {
        body = body.child(
            row()
                .w_full()
                .h(25.25)
                .center_y()
                .px(14.)
                .child(label(note, 11.5, 400., p.dim).help(note)),
        )
    }
    if !list(v, "summary").is_empty() {
        let mut insights = col().w_full().gap(3.);
        for (i, entry) in list(v, "summary").iter().enumerate() {
            let detail = format!(
                "{}   {}  →  {}",
                val(entry, "title"),
                val(entry, "a"),
                val(entry, "b")
            );
            let path = entry["paths"][0].as_str().unwrap_or("").to_owned();
            insights = insights.child(
                area(format!("insight-{i}"), &detail, p)
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                        use rune_kit::diff::{LineRef, Side};
                        let f = &mut s.panel;
                        for (key, side) in [("b", Side::New), ("a", Side::Old)] {
                            if let Some(line) =
                                selection::line_for(val(&f.data[key], "yaml"), &path)
                            {
                                f.comparison
                                    .diff
                                    .scroll_to_line(0, LineRef::new(side, line), tx);
                                break;
                            }
                        }
                    })
                    .px(14.)
                    .h(25.)
                    .gap(6.)
                    .w_full()
                    .center_y()
                    .child(label(val(entry, "category"), 11.5, 600., p.blue).w(98.))
                    .child(label(&detail, 12., 400., p.fg).help(detail.clone())),
            )
        }
        body = body.child(
            col()
                .w_full()
                .h(68.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(insights),
        )
    }
    let mut header = row().w_full().h(30.).center_y().gap(8.).px(10.).fill(p.win);
    for (n, key) in ["a", "b"].into_iter().enumerate() {
        if n == 1 && c.inline {
            break;
        }
        header = header.child(letter(n, p)).child(
            label(val(&v[key], "label"), 12., 400., p.sub)
                .w(0.)
                .grow(1.)
                .min_w(0.),
        )
    }
    let kit = Kit::neutral(p.dark);
    let add = if p.dark { rgb(0x1e2e25) } else { rgb(0xe4f6e5) };
    let del = if p.dark { rgb(0x302223) } else { rgb(0xffe8e8) };
    let look = rune_kit::diff::DiffLook::from_kit(&kit)
        .bg(p.bg)
        .header(p.win)
        .text(p.fg)
        .faint(p.dim)
        .border(p.line)
        .added(add, p.bg, p.green.alpha(0.22))
        .removed(del, p.bg, p.red.alpha(0.22))
        .added_number(p.dim)
        .removed_number(p.dim)
        .added_bar(CLEAR)
        .removed_bar(CLEAR);
    body.child(
        fill().px(14.).pb(14.).pt(12.).child(
            fill()
                .radius(10.)
                .border(1., p.line)
                .clip_rounded(10.)
                .child(header)
                .child(
                    fill().child(
                        DiffView::new(
                            |s: &Workspace| &s.panel.comparison.diff,
                            |s: &mut Workspace| &mut s.panel.comparison.diff,
                        )
                        .key("compare-diff")
                        .header_height(0.)
                        .sticky_headers(false)
                        .scroll_bar(true)
                        .look(look)
                        .code_font(TextStyle {
                            size: 12.,
                            line_height: 18.,
                            ..kit.ty.mono
                        })
                        .build(s, &kit),
                    ),
                ),
        ),
    )
}
