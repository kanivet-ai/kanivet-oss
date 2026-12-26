use super::*;
use rune_kit::diff::{DiffMode, DiffView};
use selection::{CompareMenu, FIELDS, SOURCES};

static SWAP: Icon = Icon {
    name: "compare-swap",
    view: 15.,
    body: r#"<path d="M.5 3.5C7 3.5 7 11.5 12 11.5H14M12 9.5l2 2-2 2M.5 11.5C7 11.5 7 3.5 12 3.5H14M12 1.5l2 2-2 2" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static SELECT: Icon = Icon {
    name: "compare-select",
    view: 16.,
    body: r#"<path d="M5 6l3-3 3 3M5 10l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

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
                            for (i, text) in [k.2, k.version(), k.3, &ns, &name].iter().enumerate()
                            {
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
        .hover_group()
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
            .group_opacity(if active { 1. } else { 0. }, 1.)
            .center()
            .child(pic(&i::X, 11., p.dim))
            .on_press(close),
        )
        .on_middle_press(close)
        .on_press(move |s: &mut Workspace| s.resume_comparison(pane))
}
pub(super) fn launch_menu(s: &Workspace, p: P, w: f32, h: f32) -> El {
    use selection::Launch;
    let b = &s.panel.comparison.baselines;
    let busy = b.loading.is_some();
    let applied = busy || b.last_applied;
    let helm = b.helm_hint || !b.release.is_empty();
    let [x, y, _, bh] = b.anchor;
    let width = (if helm {
        292.0_f32
    } else if applied {
        226.
    } else {
        180.
    })
    .min((w - 8.).max(1.));
    let height = 78. + (applied as u32 + helm as u32) as f32 * 27.;
    let left = x.clamp(4., (w - width - 4.).max(4.));
    let top = if y + bh + 6. + height <= h - 4. {
        y + bh + 6.
    } else {
        (y - height - 6.).max(4.)
    };
    let entry = |key: &str, title: &str, choice: Launch, enabled: bool, note: &str| {
        let mut item = area(key, title, p)
            .role("menuitem")
            .w_full()
            .h(27.)
            .gap(10.)
            .px(10.)
            .disabled(!enabled)
            .child(label(title, 12.5, 400., if enabled { p.fg } else { p.dim }))
            .on_press(move |s: &mut Workspace| s.launch_comparison(choice));
        if !note.is_empty() {
            item = item.child(space()).child(
                label(note, 11.5, 400., p.sub)
                    .min_w(0.)
                    .help(note.to_owned()),
            );
        }
        item
    };
    let other = s.comparison_context().is_some();
    let mut list = col()
        .key("compare-launch")
        .role("menu")
        .label("Compare")
        .w_full()
        .child(entry(
            "compare-with",
            "Compare with…",
            Launch::Other,
            true,
            "",
        ))
        .child(
            entry(
                "compare-across",
                "Compare across clusters",
                Launch::Across,
                other,
                "",
            )
            .help(if other {
                "Same kind and name in another context. Change the cluster on side B."
            } else {
                "Only one cluster is configured"
            }),
        )
        .child(col().py(5.).w_full().child(hline(p)));
    if applied {
        list = list.child(entry(
            "compare-applied",
            "Show drift from last applied",
            Launch::Applied,
            !busy && b.last_applied,
            if busy { "…" } else { "" },
        ));
    }
    if helm {
        list = list.child(entry(
            "compare-release",
            "Show drift from Helm release",
            Launch::Helm,
            !busy && !b.release.is_empty(),
            &b.release,
        ));
    }
    el().absolute(0., 0.).size(w, h).child(
        col()
            .absolute(left, top)
            .key("workspace-panel")
            .size(width, height.min((h - top - 4.).max(1.)))
            .padding(6.)
            .radius(10.)
            .border(0.5, p.line)
            .fill(p.bar)
            .box_shadow(rune::Shadow {
                y: 8.,
                blur: 24.,
                color: Color::BLACK.alpha(0.22),
                ..Default::default()
            })
            .modal(true, |s: &mut Workspace| s.panel_close())
            .child(
                fill()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(list),
            ),
    )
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
fn segment(
    c: &selection::Comparison,
    key: &str,
    text: &str,
    on: bool,
    p: P,
    hint: &'static str,
) -> El {
    let owner = key.to_owned();
    let hover = owner.clone();
    let mut button = area(key, text, p)
        .on_pressing_change(move |s: &mut Workspace, down, _| {
            if down {
                s.star.touched();
                s.panel.comparison.dismissed_hint = owner.clone();
            }
        })
        .on_hover_change(move |s: &mut Workspace, inside, _| {
            if !inside && s.panel.comparison.dismissed_hint == hover {
                s.panel.comparison.dismissed_hint.clear();
            }
        });
    if c.dismissed_hint != key {
        button = button.help(hint);
    }
    button
        .hover_fill(if on { p.win } else { p.hover })
        .px(8.)
        .h(18.)
        .center()
        .radius(5.)
        .fill(if on { p.win } else { CLEAR })
        .child(label(text, 10.5, 500., if on { p.fg } else { p.sub }))
}
fn segment_bar(p: P) -> El {
    row()
        .center_y()
        .h(22.)
        .px(2.)
        .gap(1.)
        .fill(p.ctrl)
        .radius(6.)
}
fn side_label(n: usize) -> &'static str {
    if n == 0 { "A" } else { "B" }
}
fn scope_width(kind: &str, w: f32) -> f32 {
    if w < 250. {
        ((w - 30.) / 2.).max(40.)
    } else if kind == "cluster" {
        103.
    } else {
        113.
    }
}

fn picker_width(w: f32) -> f32 {
    if w < 520. {
        (w - 28.).max(1.)
    } else {
        (w - 76.) / 2.
    }
}
fn separate_toolbar(s: &Workspace, w: f32) -> bool {
    let f = &s.panel;
    let with_ai = f.data["identical"] == false && f.data["stats"].is_object();
    w < if !with_ai {
        620.
    } else if f.comparison.drift() {
        1020.
    } else {
        940.
    }
}
fn wrap_sources(w: f32) -> bool {
    w >= 200. && w < 420.
}

fn picker_key(s: &mut Workspace, menu: CompareMenu, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let c = &s.panel.comparison;
    if c.menu != Some(menu) {
        return false;
    }
    if !matches!(e.key, Key::Up | Key::Down | Key::Escape | Key::Enter) {
        return false;
    }
    if e.key == Key::Escape {
        s.panel.comparison.menu = None;
        return true;
    }
    let count = match menu {
        CompareMenu::Scope(n, k) => {
            let v = s.compare_scope_options(n, k);
            if e.key == Key::Enter {
                if let Some(value) = v.get(c.highlight) {
                    s.compare_scope(n, k, value)
                }
                return true;
            }
            v.len()
        }
        CompareMenu::Search(n) => {
            let v = s.compare_candidates(n);
            if e.key == Key::Enter {
                if let Some(value) = v.get(c.highlight) {
                    s.set_candidate(n, value.clone())
                }
                return true;
            }
            v.len()
        }
    };
    let i = &mut s.panel.comparison.highlight;
    *i = if e.key == Key::Down {
        (*i + 1).min(count.saturating_sub(1))
    } else {
        i.saturating_sub(1)
    };
    tx.scroll_into_view(format!("compare-match-{i}"));
    true
}

fn dropdown(s: &Workspace, p: P, w: f32, menu: CompareMenu) -> Option<El> {
    let c = &s.panel.comparison;
    let card_width = picker_width(w);
    let (n, dx, y, width, choices) = match menu {
        CompareMenu::Scope(n, k) => {
            let x = if k == "namespace" {
                scope_width("cluster", card_width) + 6.
            } else {
                0.
            };
            let choices = s
                .compare_scope_options(n, k)
                .into_iter()
                .map(|value| {
                    let title = if value.is_empty() {
                        "All namespaces".into()
                    } else {
                        value.clone()
                    };
                    (title, String::new(), Value::String(value))
                })
                .collect::<Vec<_>>();
            (n, x, 122., 182_f32.min(card_width - 22.), choices)
        }
        CompareMenu::Search(n) => {
            if c.queries[n].text.trim().chars().count() < 2 {
                return None;
            }
            let choices = s
                .compare_candidates(n)
                .into_iter()
                .map(|v| {
                    let ns = val(&v, "namespace");
                    let info = if ns.is_empty() {
                        val(&v, "kind").to_owned()
                    } else {
                        format!("{} · {ns}", val(&v, "kind"))
                    };
                    (val(&v, "name").to_owned(), info, v)
                })
                .collect::<Vec<_>>();
            (n, 0., 150., card_width - 24., choices)
        }
    };
    let stacked = w < 520.;
    let dx = if stacked {
        dx
    } else {
        dx + n as f32 * (card_width + 48.)
    };
    let x = (26. + dx).min(w - width - 10.).max(4.);
    let y = if stacked && n == 1 {
        let first_error = !val(&s.panel.data["a"], "error").is_empty();
        let top = y + picker_height(card_width, first_error) + 48.;
        // In the lower card the viewport often ends just below the field.
        // Show choices above it so the keyboard highlight remains reachable.
        top - 205. - 32.
    } else {
        y
    };
    let y = y + if wrap_sources(card_width) && matches!(menu, CompareMenu::Search(_)) {
        28.
    } else {
        0.
    };
    let mut popup = col()
        .key("compare-choices")
        .absolute(x, y + if separate_toolbar(s, w) { 32. } else { 0. })
        .w(width)
        .max_h(205.)
        .padding(5.)
        .fill(p.card)
        .border(1., p.line)
        .radius(9.)
        .box_shadow(rune::Shadow {
            y: 5.,
            blur: 16.,
            color: Color::BLACK.alpha(0.3),
            ..Default::default()
        });
    let mut rows = col().w_full();
    if choices.is_empty() {
        let text = if !c.search_error[n].is_empty() {
            c.search_error[n].clone()
        } else if c.searching(n) {
            "Searching…".into()
        } else {
            format!("No matches in {}", val(&c.sides[n], "cluster"))
        };
        rows = rows.child(label(&text, 12., 400., p.sub).h(28.).px(8.).help(text))
    }
    for (i, (name, info, v)) in choices.into_iter().enumerate() {
        let mut item = area(format!("compare-match-{i}"), &name, p)
            .w_full()
            .h(29.)
            .px(8.)
            .gap(7.)
            .fill(if i == c.highlight { p.hover } else { CLEAR });
        if !info.is_empty() {
            let glyph = crate::inventory::resources::ALL
                .into_iter()
                .find(|kind| kind.3 == val(&v, "kind"))
                .map(center::kind_icon)
                .unwrap_or(&i::ROW_CONFIGMAPS);
            item = item.child(pic(glyph, 14., p.sub));
        }
        rows = rows.child(
            item.child(label(&name, 13., 400., p.fg).grow(1.).help(name))
                .child(label(info, 11.5, 400., p.sub))
                .on_hover_change(move |s: &mut Workspace, hover, _| {
                    if hover {
                        s.panel.comparison.highlight = i;
                    }
                })
                .on_press(move |s: &mut Workspace| match menu {
                    CompareMenu::Search(side) => s.set_candidate(side, v.clone()),
                    CompareMenu::Scope(side, k) => {
                        s.compare_scope(side, k, v.as_str().unwrap_or_default())
                    }
                }),
        );
    }
    popup = popup.child(
        col()
            .w_full()
            .min_h(0.)
            .shrink()
            .max_h(195.)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(rows),
    );
    Some(popup)
}

fn card(s: &Workspace, n: usize, p: P, w: f32) -> El {
    let c = &s.panel.comparison;
    let v = &c.sides[n];
    let key = if n == 0 { "compare-A" } else { "compare-B" };
    let name = if val(v, "name").is_empty() {
        "Choose a resource".to_string()
    } else if val(v, "namespace").is_empty() {
        val(v, "name").to_owned()
    } else {
        format!("{}/{}", val(v, "namespace"), val(v, "name"))
    };
    let mut controls = row().h(24.).w_full().center_y().gap(6.);
    let mut sources = segment_bar(p);
    for (i, source) in SOURCES.iter().enumerate() {
        sources = sources.child(
            segment(
                c,
                &format!("compare-{n}-{source}"),
                ["Live", "Last applied", "Helm"][i],
                v["source"] == *source || (i == 0 && val(v, "source").is_empty()),
                p,
                [
                    "The object as it is now",
                    "What kubectl apply last declared",
                    "What the Helm release rendered",
                ][i],
            )
            .disabled(!selection::Comparison::complete(v))
            .on_press(move |s: &mut Workspace| {
                s.panel.comparison.sides[n]["source"] = SOURCES[i].into();
                s.compare_load()
            }),
        );
    }
    if w >= 200. {
        for k in ["cluster", "namespace"] {
            let menu = CompareMenu::Scope(n, k);
            let current = if k == "cluster" {
                val(v, k)
            } else {
                c.namespace(n)
            };
            let title = format!(
                "{} for {}",
                if k == "cluster" {
                    "Cluster"
                } else {
                    "Namespace"
                },
                side_label(n)
            );
            let placeholder = if val(v, "name").is_empty() {
                "All namespaces"
            } else {
                "Cluster-scoped"
            };
            controls = controls.child(
                area(format!("compare-{n}-{k}"), &title, p)
                    .role("combobox")
                    .h(24.)
                    .w(if k == "namespace" && current.is_empty() && w > 265. {
                        135.
                    } else {
                        scope_width(k, w)
                    })
                    .pl(11.)
                    .pr(5.)
                    .gap(4.)
                    .min_w(0.)
                    .shrink()
                    .fill(p.card)
                    .border(1., p.ctrl)
                    .child(
                        label(
                            if current.is_empty() {
                                placeholder
                            } else {
                                current
                            },
                            12.,
                            400.,
                            p.fg,
                        )
                        .grow(1.)
                        .min_w(0.)
                        .help(current.to_owned()),
                    )
                    .child(
                        el().size(16., 16.)
                            .radius(4.)
                            .center()
                            .fill(p.blue)
                            .child(pic(&SELECT, 14., WHITE)),
                    )
                    .on_press(move |s: &mut Workspace| {
                        let c = &s.panel.comparison;
                        let current = if k == "cluster" {
                            val(&c.sides[n], k)
                        } else {
                            c.namespace(n)
                        };
                        let index = s
                            .compare_scope_options(n, k)
                            .iter()
                            .position(|v| v == current)
                            .unwrap_or_default();
                        let c = &mut s.panel.comparison;
                        c.highlight = index;
                        c.menu = if c.menu == Some(menu) {
                            None
                        } else {
                            Some(menu)
                        };
                    })
                    .on_key_preview(
                        move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                            picker_key(s, menu, e, tx)
                        },
                    )
                    .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
                        if !focused
                            && s.panel.comparison.menu == Some(menu)
                            && !tx
                                .focused()
                                .is_some_and(|x| x.starts_with("compare-match-"))
                        {
                            s.panel.comparison.menu = None
                        }
                    }),
            );
        }
    }
    let menu = CompareMenu::Search(n);
    let placeholder = if val(v, "name").is_empty() {
        "Search by name, kind or label…"
    } else {
        "Search for another resource…"
    };
    let field = field(
        &c.queries[n],
        &format!("compare-search-{n}"),
        placeholder,
        p,
        22.,
    )
    .font(TextStyle::new(12., 400.))
    .label(format!("Search resource {}", side_label(n)))
    .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
        let c = &mut s.panel.comparison;
        if focused {
            c.menu = Some(menu);
            c.highlight = 0;
        } else if c.menu == Some(menu)
            && !tx
                .focused()
                .is_some_and(|x| x.starts_with("compare-match-"))
        {
            c.menu = None
        }
    })
    .on_key_preview(
        move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| picker_key(s, menu, e, tx),
    )
    .on_input_change(move |s: &mut Workspace, _| {
        let c = &mut s.panel.comparison;
        c.menu = Some(menu);
        c.highlight = 0;
    })
    .on_edit(move |s: &mut Workspace| &mut s.panel.comparison.queries[n]);
    let controls = if wrap_sources(w) {
        col()
            .w_full()
            .gap(6.)
            .child(controls)
            .child(row().w_full().child(sources))
    } else {
        controls.child(sources)
    };
    let error = val(&s.panel.data[if n == 0 { "a" } else { "b" }], "error");
    let mut panel = col()
        .grow(1.)
        .w(0.)
        .min_w(0.)
        .h(picker_height(w, !error.is_empty()))
        .fill(p.card)
        .border(1., if error.is_empty() { p.line } else { p.red })
        .radius(10.)
        .px(12.)
        .py(10.)
        .gap(8.)
        .clip_rounded(10.)
        .child(
            row()
                .w_full()
                .h(19.5)
                .center_y()
                .gap(8.)
                .child(
                    area(key, &format!("Edit reference {}", side_label(n)), p)
                        .help(format!("Edit reference {}", side_label(n)))
                        .child(letter(n, p))
                        .on_press(move |s: &mut Workspace| s.panel.comparison.edit_side(n)),
                )
                .child(if selection::Comparison::complete(v) {
                    row()
                        .min_w(0.)
                        .shrink()
                        .gap(6.)
                        .center_y()
                        .child(label(val(v, "kind"), 12., 400., p.sub))
                        .child(
                            area(format!("compare-inspect-{n}"), &name, p)
                                .role("link")
                                .min_w(0.)
                                .shrink()
                                .h(19.5)
                                .help(name.clone())
                                .child(label(&name, 13., 600., p.fg))
                                .on_press(move |s: &mut Workspace| s.inspect_comparison_side(n)),
                        )
                } else {
                    label(&name, 13., 400., p.dim)
                }),
        )
        .child(controls)
        .child(search(field, p, 22.).w_full());
    if !error.is_empty() {
        panel = panel.child(
            label(error, 12., 500., p.red)
                .key(format!("compare-error-{n}"))
                .role("alert")
                .w_full()
                .h(18.)
                .help(error.to_owned()),
        );
    }
    panel
}

fn picker_height(w: f32, error: bool) -> f32 {
    let base = if wrap_sources(w) { 129.5 } else { 101.5 };
    base + if error { 26. } else { 0. }
}

fn insight(entry: &Value, index: usize, p: P) -> El {
    let category = val(entry, "category");
    let caption = match category {
        "other" => "Metadata".into(),
        "env" => "Env".into(),
        key => {
            let mut chars = key.chars();
            chars
                .next()
                .map(|ch| ch.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        }
    };
    let tint = match category {
        "image" | "replicas" | "kind" => p.blue,
        "env" | "data" => p.orange,
        "resources" | "scheduling" => p.green,
        _ => p.sub,
    };
    let title = val(entry, "title");
    let paths = list(entry, "paths")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let mut content = col().w_full().gap(6.).child(
        row()
            .w_full()
            .gap(8.)
            .center_y()
            .child(
                label(caption, 11., 500., tint)
                    .px(6.)
                    .h(18.)
                    .radius(6.)
                    .fill(tint.alpha(0.13)),
            )
            .child(label(title, 12.5, 500., p.fg).grow(1.)),
    );
    let (a, b) = (val(entry, "a"), val(entry, "b"));
    let value = |text: &str, ink| {
        let shown = if text.is_empty() { "not set" } else { text };
        mono(shown, 11., 400., ink)
            .w(0.)
            .grow(1.)
            .help(shown.to_owned())
    };
    if !a.is_empty() || !b.is_empty() {
        content = content.child(
            row()
                .w_full()
                .gap(6.)
                .center_y()
                .child(value(a, p.red))
                .child(pic(&i::RIGHT, 12., p.dim))
                .child(value(b, p.green)),
        );
    }
    area(format!("insight-{index}"), title, p)
        .help(paths)
        .grow(1.)
        .w(0.)
        .min_w(0.)
        .h(58.)
        .radius(10.)
        .px(12.)
        .fill(p.card)
        .child(content)
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| s.reveal_comparison(index, tx))
}

fn insights(entries: &[Value], w: f32, p: P) -> El {
    let columns = (((w - 28. + 8.) / 268.) as usize).max(1);
    let mut grid = col().w_full().gap(8.);
    for (r, chunk) in entries.chunks(columns).enumerate() {
        let mut cells = row().w_full().gap(8.);
        for (i, entry) in chunk.iter().enumerate() {
            cells = cells.child(insight(entry, r * columns + i, p));
        }
        for _ in chunk.len()..columns {
            cells = cells.child(el().grow(1.).w(0.).px(12.));
        }
        grid = grid.child(cells);
    }
    let rows = entries
        .len()
        .div_ceil(columns)
        .min(if w < 850. { 1 } else { 3 });
    col()
        .key("compare-summary")
        .label("Summary of differences")
        .role("group")
        .w_full()
        .px(14.)
        .h(66. * rows as f32 - 8.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(grid)
}
// Use the same row indices as Rune's virtual diff. Gaps and inline mode
// change the correspondence between source lines and displayed rows.
fn change_blocks(c: &selection::Comparison, n: usize, height: f32) -> Vec<(u32, f32, f32)> {
    let rows = c.diff.row_count().saturating_sub(1);
    let step = (height / rows.max(1) as f32).min(18.);
    let mut blocks: Vec<(u32, f32, f32)> = vec![];
    for idx in 1..=rows {
        let Some(meta) = c.diff.row_meta(idx) else {
            continue;
        };
        let Some(line) = (if n == 0 { meta.old_line } else { meta.new_line }) else {
            continue;
        };
        if !c.changed_lines[n].contains(&line) {
            continue;
        }
        let top = (idx - 1) as f32 * step;
        let bottom = (top + step.max(3.)).min(height);
        if let Some(last) = blocks.last_mut()
            && top <= last.2 + 0.5
        {
            last.2 = bottom;
        } else {
            blocks.push((line, top, bottom))
        }
    }
    blocks
}

fn overview(c: &selection::Comparison, p: P) -> El {
    use rune_kit::diff::{LineRef, Side};
    let mut strip = row()
        .key("compare-overview")
        .w(30.)
        .self_stretch()
        .fill(p.line)
        .on_layout(|s: &mut Workspace, [_, _, _, h]| s.panel.comparison.ruler_height = h);
    for (n, side) in [Side::Old, Side::New].into_iter().enumerate() {
        let mut lane = col().w(15.).self_stretch();
        let ink = if n == 0 { p.red } else { p.green };
        for (line, top, bottom) in change_blocks(c, n, c.ruler_height.max(1.)) {
            let name = format!("Jump to {} line {line}", side_label(n));
            lane = lane.child(
                area(format!("compare-jump-{n}-{line}"), &name, p)
                    .absolute(0., top)
                    .size(15., (bottom - top).max(1.))
                    .radius(0.)
                    .fill(ink.alpha(0.30))
                    .hover(ink.alpha(0.55))
                    .help(name)
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                        s.panel
                            .comparison
                            .diff
                            .scroll_to_line(0, LineRef::new(side, line), tx)
                    }),
            );
        }
        strip = strip.child(lane)
    }
    strip
}

fn gutter(
    c: &selection::Comparison,
    meta: rune_kit::diff::DiffRowMeta,
    line: El,
    left: f32,
    width: f32,
    p: P,
) -> El {
    if meta.kind != rune_kit::diff::DiffRowKind::Line {
        return line;
    }
    // Give the decorated row and Rune's memoized line distinct paint identities.
    let mut row = row()
        .w_full()
        .child(el().key("content").w_full().child(line));
    // Monaco starts with the first line active in each editor. Let the
    // native cursor take over once the user selects or reveals a line.
    if meta.old_line == Some(1) && meta.new_line == Some(1) && c.diff.cursor().is_none() {
        let wash = if p.dark {
            WHITE.alpha(0.055)
        } else {
            Color::BLACK.alpha(0.035)
        };
        row = row.child(
            el().absolute(0., 0.)
                .h(18.)
                .w_full()
                .fill(wash)
                .a11y_hidden(),
        );
    }
    // Horizontal layout reserves the two 14 pt margins, split inset,
    // scrollbar and overview. Compute the sign position from the actual
    // rendered gutter so four-digit line numbers cannot cover it.
    let half = (width - 28. - 10.5 - 24.5 - 30.) / 2.;
    for (n, at) in [meta.old_line, meta.new_line].into_iter().enumerate() {
        let Some(number) = at else { continue };
        if !c.changed_lines[n].contains(&number) {
            continue;
        }
        let x = if c.inline || n == 0 || c.diff.single_column(0).is_some() {
            left
        } else {
            half + left
        };
        row = row.child(
            el().absolute(x, 0.)
                .size(12., 18.)
                .center()
                .fill(p.bg)
                .child(mono(if n == 0 { "─" } else { "┼" }, 12., 400., p.sub))
                .a11y_hidden(),
        );
    }
    row
}

pub(in crate::view) fn compare(s: &Workspace, p: P, w: f32) -> El {
    // Electron uses separate material colors on the comparison toolbar,
    // input fields and overview gutter.
    let p = if p.dark {
        P {
            bar: rgb(0x303033),
            ctrl: rgb(0x404043),
            line: rgb(0x353539),
            ..p
        }
    } else {
        p
    };
    let body = compare_page(s, p, w);
    if let Some(menu) = s.panel.comparison.menu.and_then(|m| dropdown(s, p, w, m)) {
        body.child(menu)
    } else {
        body
    }
}
fn compare_page(s: &Workspace, p: P, w: f32) -> El {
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
    let side_error = ["a", "b"]
        .into_iter()
        .any(|key| !val(&v[key], "error").is_empty());
    let ready = c.sides.iter().all(selection::Comparison::complete);
    let mut title = row()
        .center_y()
        .gap(10.)
        .child(label("Compare", 15., 600., p.fg).font(TextStyle::new(15., 600.).tracking(-0.2)));
    let detail = if f.pending.is_some() {
        "Comparing…".into()
    } else if side_error {
        String::new()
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
        if key == "includeUndeclared" && !c.drift() {
            continue;
        }
        let active = c.options.get(key) == Some(&true);
        options = options.child(
            segment(
                c,
                key,
                name,
                active,
                p,
                match key {
                    "includeStatus" => "Include .status",
                    "includeMetadata" => {
                        "Include server-managed metadata (uid, resourceVersion, managedFields, …)"
                    }
                    "keepDefaults" => "Include server defaults and cluster-assigned fields",
                    _ => "Include live fields the declared version never set",
                },
            )
            .on_press(move |s: &mut Workspace| {
                s.panel.comparison.options.insert(key, !active);
                s.compare_load();
            }),
        )
    }
    let mode = segment_bar(p)
        .child(
            segment(
                c,
                "changes-only",
                "Changes only",
                !c.unchanged,
                p,
                "Collapse unchanged regions",
            )
            .on_press(|s: &mut Workspace| {
                let c = &mut s.panel.comparison;
                c.unchanged = !c.unchanged;
                c.diff.set_gaps_expanded(c.unchanged)
            }),
        )
        .child(
            segment(c, "inline", "Inline", c.inline, p, "Inline diff").on_press(
                |s: &mut Workspace| {
                    let c = &mut s.panel.comparison;
                    c.inline = !c.inline;
                    c.diff.set_mode(if c.inline {
                        DiffMode::Unified
                    } else {
                        DiffMode::Split
                    })
                },
            ),
        );
    let mut tools = row().center_y().gap(8.);
    if w > 700. {
        tools = tools.child(label("Include", 11.5, 400., p.dim));
    }
    tools = tools.child(options).child(mode).child(
        area("panel-refresh", "Refresh", p)
            .disabled(!ready || f.pending.is_some())
            .size(22., 22.)
            .center()
            .child(pic(&i::RELOAD, 14., p.sub))
            .on_press(Workspace::panel_refresh),
    );
    let mut ai = row().center_y().gap(8.);
    if !side_error && v["identical"] == false && stats.is_object() {
        for (key, text, reconcile) in [
            ("explain-diff", "Explain differences", false),
            (
                "reconcile",
                if c.drift() {
                    "Reconcile drift"
                } else {
                    "Reconcile"
                },
                true,
            ),
        ] {
            let ink = rgb(if p.dark { 0xc26ee8 } else { 0x8835bc });
            ai = ai.child(
                area(key, text, p)
                    .h(24.)
                    .px(10.)
                    .fill(p.card)
                    .border(1., p.ctrl)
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
    if !separate_toolbar(s, w) {
        body = body.child(head.child(tools).child(ai))
    } else {
        body = body.child(head.child(ai)).child(
            row()
                .h(32.)
                .w_full()
                .px(12.)
                .fill(p.bar)
                .center_y()
                .child(row().scroll_x().min_w(0.).w_full().child(tools)),
        )
    }
    let card_width = picker_width(w);
    let swap = area("swap", "Swap A and B", p)
        .disabled(!c.sides.iter().any(selection::Comparison::complete))
        .size(28., 28.)
        .center()
        .child(pic(&SWAP, 15., p.sub))
        .on_press(|s: &mut Workspace| {
            let c = &mut s.panel.comparison;
            c.sides.swap(0, 1);
            c.queries = Default::default();
            c.namespace_filters.swap(0, 1);
            s.compare_load();
        });
    let pickers = if w < 520. {
        let slot = |i, key: &str| {
            row()
                .w_full()
                .h(picker_height(card_width, !val(&v[key], "error").is_empty()))
                .child(card(s, i, p, card_width))
        };
        col()
            .w_full()
            .px(14.)
            .py(12.)
            .gap(10.)
            .fill(p.win)
            .child(slot(0, "a"))
            .child(row().w_full().h(28.).center().child(swap))
            .child(slot(1, "b"))
    } else {
        row()
            .h(picker_height(card_width, side_error) + 24.)
            .w_full()
            .px(14.)
            .fill(p.win)
            .center_y()
            .gap(10.)
            .child(card(s, 0, p, card_width))
            .child(swap)
            .child(card(s, 1, p, card_width))
    };
    body = body.child(hline(p)).child(pickers).child(hline(p));
    if v.is_null() && f.pending.is_none() && f.error.is_empty() {
        let title = "Pick two resources to compare";
        let explanation = "Any two objects, the same object in another cluster or namespace, or an object against its last-applied configuration or Helm manifest. Start from an inspector with Compare, or select two rows in a list.";
        let copy = |t: &str| {
            text(t.to_owned())
                .wrap()
                .align(rune::Align::Center)
                .font(TextStyle::new(16., 400.).lh(24.))
                .color(p.fg)
                .w((w - 28.).clamp(1., 560.))
        };
        return body.child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .center()
                        .child(copy(title).key("compare-empty"))
                        .child(copy(explanation)),
                ),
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
        return body.child(
            row()
                .w_full()
                .pt(12.)
                .center()
                .child(label("Comparing…", 13., 400., p.sub).key("compare-loading")),
        );
    }
    if side_error {
        return body;
    }
    if v["identical"] == true {
        body = body.child(
            row().w_full().px(14.).child(
                row()
                    .key("compare-identical")
                    .role("status")
                    .w_full()
                    .center_y()
                    .gap(8.)
                    .h(34.)
                    .radius(8.)
                    .px(12.)
                    .fill(p.green.alpha(0.12))
                    .child(pic(&i::TABLE_CHECK, 15., p.green))
                    .child(label("Identical after normalization.", 13., 500., p.green)),
            ),
        );
    } else if !list(v, "summary").is_empty() {
        body = body.child(insights(list(v, "summary"), w, p));
    }
    let notes = list(v, "notes")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    if !notes.is_empty() {
        body = body.child(
            col()
                .w_full()
                .pt(8.)
                .px(14.)
                .max_h(60.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    text(notes.clone())
                        .key("compare-notes")
                        .w_full()
                        .wrap()
                        .font(TextStyle::new(11.5, 400.).lh(17.25))
                        .color(p.dim)
                        .help(notes),
                ),
        );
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
    use rune_kit::syntax::{Syntax, SyntaxTheme};
    let syntax = SyntaxTheme::from_kit(&kit)
        .with(
            Syntax::Property,
            rgb(if p.dark { 0xd9c97c } else { 0x795e26 }),
        )
        .with(
            Syntax::String,
            rgb(if p.dark { 0xfc6a5d } else { 0xa31515 }),
        )
        .with(Syntax::Punctuation, p.sub)
        .with(
            Syntax::Number,
            rgb(if p.dark { 0xb5cea8 } else { 0x098658 }),
        );
    let add = if p.dark { rgb(0x1f2d25) } else { rgb(0xe4f6e5) };
    let del = if p.dark { rgb(0x302122) } else { rgb(0xffe8e8) };
    let look = rune_kit::diff::DiffLook::from_kit(&kit)
        .bg(p.bg)
        .header(p.win)
        .text(p.fg)
        .faint(if p.dark { rgb(0x646468) } else { p.dim })
        .border(p.bg)
        .added(
            add,
            p.bg,
            if p.dark {
                rgb(0x214b2e)
            } else {
                p.green.alpha(0.18)
            },
        )
        .removed(
            del,
            p.bg,
            if p.dark {
                rgb(0x552726)
            } else {
                p.red.alpha(0.18)
            },
        )
        .added_number(p.dim)
        .removed_number(p.dim)
        .added_bar(p.bg)
        .removed_bar(p.bg);
    let diff = DiffView::new(
        |s: &Workspace| &s.panel.comparison.diff,
        |s: &mut Workspace| &mut s.panel.comparison.diff,
    )
    .key("compare-diff")
    .focusable(true)
    .caret_browsing(true)
    .syntax_theme(syntax)
    .code_font(TextStyle {
        size: 12.,
        line_height: 18.,
        ..kit.ty.mono
    });
    let gutter_width = if c.diff.files().is_empty() {
        0.
    } else {
        diff.annotation_gutter_w(&c.diff, 0)
    };
    body.child(
        fill().px(14.).pb(14.).pt(12.).child(
            fill()
                .radius(10.)
                .border(0.5, p.line)
                .clip_rounded(10.)
                .child(header)
                .child(
                    row()
                        .w_full()
                        .grow(1.)
                        .min_h(0.)
                        .pl(if c.inline { 0. } else { 10.5 })
                        .items_stretch()
                        .child(
                            fill().min_w(0.).pr(if c.inline { 0. } else { 24.5 }).child(
                                diff.decorate_row(move |s: &Workspace, meta, line| {
                                    gutter(&s.panel.comparison, meta, line, gutter_width, w, p)
                                })
                                .header_height(0.)
                                .sticky_headers(false)
                                .scroll_bar(true)
                                .look(look)
                                .build(s, &kit),
                            ),
                        )
                        .child(overview(c, p)),
                ),
        ),
    )
}
