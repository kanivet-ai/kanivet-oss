use super::*;
use Page::*;
use actions::{Confirm, Page, Panel};
use rune_kit::{CodeEditor, Kit};
use serde_json::Value;

fn button(key: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .px(12.)
        .h(29.)
        .center()
        .fill(p.ctrl)
        .child(label(title, 12.5, 500., p.fg))
}
fn primary(key: &str, title: &str, p: P, warning: bool) -> El {
    area(key, title, p)
        .px(13.)
        .h(29.)
        .center()
        .fill(if warning { p.red } else { p.blue })
        .child(label(title, 12.5, 600., WHITE))
}
fn line(title: &str, value: impl Into<String>, p: P) -> El {
    let value = value.into();
    row()
        .w_full()
        .h(35.)
        .center_y()
        .gap(8.)
        .px(10.)
        .child(label(title, 12.5, 500., p.sub).w(148.))
        .child(
            label(&value, 13., 500., p.fg)
                .help(value.clone())
                .min_w(0.)
                .grow(1.),
        )
}
fn bar() -> El {
    row().w_full().h(36.).gap(7.).center_y()
}
fn input(s: &TextEdit, name: &str, hint: &str, p: P) -> El {
    row()
        .grow(1.)
        .min_w(0.)
        .fill(p.ctrl)
        .radius(7.)
        .px(9.)
        .center_y()
        .h(31.)
        .child(if name == "local-port" {
            field(s, name, hint, p, 30.).on_edit(|s: &mut Workspace| &mut s.panel.second)
        } else {
            field(s, name, hint, p, 30.).on_edit(|s: &mut Workspace| &mut s.panel.first)
        })
}
fn searchbar(f: &Panel, p: P) -> El {
    search(
        field(&f.filter, "panel-filter", "Filter results", p, 29.)
            .on_edit(|s: &mut Workspace| &mut s.panel.filter),
        p,
        29.,
    )
    .w_full()
}
fn fits(v: &Value, q: &str) -> bool {
    q.is_empty()
        || [
            "namespace",
            "kind",
            "name",
            "group",
            "version",
            "reason",
            "message",
            "type",
            "app",
            "status",
            "health",
        ]
        .iter()
        .any(|key| val(v, key).to_lowercase().contains(q))
}
fn health(v: &Value, p: P) -> Color {
    match v["health"]
        .as_str()
        .unwrap_or_else(|| val(v, "status"))
        .to_lowercase()
        .as_str()
    {
        "healthy" => p.green,
        "warning" => p.orange,
        "error" => p.red,
        _ => p.dim,
    }
}
fn editor(s: &Workspace, p: P, height: f32, docked: bool) -> El {
    let f = &s.panel;
    let mut body = fill().gap(7.);
    if !f.loaded {
        return body.child(label("Resource manifest unavailable", 13., 400., p.sub));
    }
    let feedback = if s.demo || !f.error.is_empty() {
        34.
    } else {
        0.
    };
    let edit = CodeEditor::new(&f.doc)
        .language("yaml")
        .line_numbers(true)
        .height(if docked {
            (height - 102. - feedback).max(95.)
        } else {
            (height - 130. - feedback).max(125.)
        })
        .on_edit(|s: &mut Workspace| &mut s.panel.doc)
        .build(&Kit::neutral(p.dark))
        .key("yaml-editor");
    body = body.child(fill().clip_rounded(8.).child(edit));
    let dirty = if f.dirty() { "Unsaved changes" } else { "YAML" };
    let apply = if f.page == Create { "Create" } else { "Apply" };
    if docked {
        let mut top = bar()
            .px(10.)
            .fill(p.side)
            .child(label(
                if f.page == Edit { f.kind() } else { "YAML" },
                11.,
                600.,
                p.blue,
            ))
            .child(
                mono(
                    if f.page == Edit {
                        f.name()
                    } else {
                        "New Resource"
                    },
                    12.,
                    500.,
                    p.fg,
                )
                .grow(1.),
            )
            .child(label(f.ns(), 11.5, 400., p.sub));
        if f.page == Edit {
            top = top.child(
                button("panel-refresh", "Refresh  ⌘R", p)
                    .on_press(|s: &mut Workspace| s.panel_refresh()),
            )
        }
        let mut result = fill().child(
            top.child(
                primary("yaml-save", &format!("{apply}  ⌘S"), p, false)
                    .fill(if f.page == Edit && !f.dirty() {
                        p.blue.alpha(0.45)
                    } else {
                        p.blue
                    })
                    .on_press(|s: &mut Workspace| s.validate_action()),
            ),
        );
        if s.demo {
            result = result.child(
                row()
                    .h(34.)
                    .w_full()
                    .px(12.)
                    .center_y()
                    .fill(p.orange.alpha(0.13))
                    .child(label(
                        "Offline demo    ·    Changes stay in this editor",
                        12.,
                        500.,
                        p.orange,
                    )),
            )
        }
        return result.child(body).child(
            row()
                .w_full()
                .h(24.)
                .px(10.)
                .center_y()
                .gap(12.)
                .fill(p.side)
                .child(label(
                    dirty,
                    11.,
                    500.,
                    if f.dirty() { p.orange } else { p.sub },
                ))
                .child(label(
                    format!("{} lines", f.doc.text.lines().count()),
                    11.,
                    400.,
                    p.sub,
                ))
                .child(space())
                .child(
                    area("yaml-copy", "Copy", p)
                        .h(22.)
                        .child(label("Copy", 11., 500., p.sub))
                        .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                            tx.copy(s.panel.doc.text.clone())
                        }),
                ),
        );
    }
    body.child(
        bar()
            .child(label(
                format!("{dirty}   ·   {} lines", f.doc.text.lines().count()),
                12.,
                500.,
                if f.dirty() { p.orange } else { p.sub },
            ))
            .child(space())
            .child(
                button("yaml-copy", "Copy", p).on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                    tx.copy(s.panel.doc.text.clone())
                }),
            )
            .child(
                primary("yaml-save", apply, p, false)
                    .on_press(|s: &mut Workspace| s.validate_action()),
            ),
    )
}
fn actions_menu(f: &Panel, p: P) -> El {
    let mut body = fill().gap(1.);
    for (page, key, visible) in [
        (Edit, "edit-yaml", true),
        (
            Scale,
            "scale",
            matches!(f.kind(), "Deployment" | "StatefulSet" | "ReplicaSet"),
        ),
        (
            Restart,
            "restart",
            matches!(f.kind(), "Deployment" | "StatefulSet" | "DaemonSet"),
        ),
        (
            Forward,
            "open-forward",
            matches!(f.kind(), "Pod" | "Service"),
        ),
        (Metrics, "metrics", f.kind() == "Pod"),
        (Topology, "neighbors", true),
        (Delete, "delete", true),
    ] {
        if !visible {
            continue;
        }
        body = body.child(
            area(key, page.title(), p)
                .h(28.)
                .w_full()
                .px(10.)
                .fill(p.card)
                .child(label(
                    page.title(),
                    13.,
                    500.,
                    if page == Delete { p.red } else { p.fg },
                ))
                .child(space())
                .on_press(move |s: &mut Workspace| {
                    if page == Topology {
                        s.resource_topology()
                    } else {
                        s.open_panel(page)
                    }
                }),
        )
    }
    body.scroll(ScrollSpec {
        stick_bottom: false,
    })
}
fn operation(f: &Panel, p: P) -> El {
    let mut body = fill()
        .gap(9.)
        .child(line("Kind", f.kind(), p))
        .child(line("Namespace", f.ns(), p))
        .child(line("Name", f.name(), p));
    if f.page == Forward {
        return body
            .child(
                bar()
                    .child(label("Remote port", 13., 500., p.sub).w(125.))
                    .child(input(&f.first, "remote-port", "1–65535", p)),
            )
            .child(
                bar()
                    .child(label("Local port", 13., 500., p.sub).w(125.))
                    .child(input(&f.second, "local-port", "Auto", p)),
            )
            .child(label(
                "The local listener binds to loopback.",
                12.,
                400.,
                p.sub,
            ))
            .child(space())
            .child(
                bar().child(space()).child(
                    primary("start-forward", "Start Forward", p, false)
                        .on_press(|s: &mut Workspace| s.forward()),
                ),
            );
    }
    if f.page == Scale {
        body = body.child(
            bar()
                .child(label("Replicas", 13., 500., p.sub).w(130.))
                .child(input(&f.first, "replicas", "Number of replicas", p)),
        );
    }
    body.child(line(
        "Resource version",
        val(&f.target, "resourceVersion"),
        p,
    ))
    .child(space())
    .child(
        bar().child(space()).child(
            primary("review-action", "Review", p, f.page == Delete)
                .on_press(|s: &mut Workspace| s.validate_action()),
        ),
    )
}
fn confirmation(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let c = f.confirm.unwrap();
    let (title, action) = match c {
        Confirm::Apply => (
            "Review changes",
            match f.page {
                Create => "Create",
                Scale => "Scale",
                Delete => "Delete",
                Restart => "Restart",
                _ => "Apply",
            },
        ),
        Confirm::DeleteChat => ("Delete this conversation from local history?", "Delete"),
        Confirm::StopAll => (
            "Stop all active port forwards for this cluster?",
            "Stop All",
        ),
        Confirm::Discard => ("Discard unsaved changes?", "Discard"),
        Confirm::Reload => (
            "Discard unsaved changes and reload from the cluster?",
            "Refresh",
        ),
    };
    let mut body = fill()
        .gap(10.)
        .child(label(title, 17., 600., p.fg))
        .child(line("Cluster", &f.cluster, p));
    if let Some(tag) = s.labels.get(&f.cluster) {
        body = body.child(line("Environment", tag, p))
    }
    if c == Confirm::Apply {
        let mut items = col().w_full().gap(4.);
        for item in &f.review {
            items = items.child(label(item, 14., 500., p.fg).help(item.clone()).h(24.))
        }
        if f.page == Scale {
            items = items.child(line("Replicas", &f.first.text, p))
        }
        if f.page == Delete {
            items = items.child(label("Deletion cannot be undone.", 13., 600., p.red))
        }
        if f.review.len() > 1 {
            items=items.child(label("Resources are created individually. A later failure can leave earlier creates in place.",12.,400.,p.orange))
        }
        body = body
            .child(label("Kubernetes dry run passed", 12., 500., p.green))
            .child(
                fill()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(items),
            );
    } else if c == Confirm::StopAll {
        body = body.child(line(
            "Active forwards",
            f.live_forwards().len().to_string(),
            p,
        ));
    }
    body.child(space()).child(
        bar()
            .child(space())
            .child(
                button("cancel-confirm", "Cancel", p).on_press(|s: &mut Workspace| s.panel_close()),
            )
            .child(
                primary(
                    "confirm",
                    action,
                    p,
                    f.page == Delete || c != Confirm::Apply,
                )
                .on_press(|s: &mut Workspace| s.confirm_action()),
            ),
    )
}
fn network(f: &Panel, p: P) -> El {
    let mut content = col().w_full().gap(8.);
    let items = list(&f.data, "portForwards");
    if items.is_empty() {
        content = content.child(
            label(
                "No port forwards. Choose a Pod or Service, then More → Port Forward.",
                13.,
                400.,
                p.sub,
            )
            .h(48.),
        )
    }
    for (n, item) in items.iter().enumerate() {
        let id = val(item, "id").to_string();
        let other = id.clone();
        let active = item["active"] == true;
        let local = format!("127.0.0.1:{}", inventory::num(item, "localPort"));
        let mut card = bar()
            .child(dot(8., if active { p.green } else { p.dim }))
            .child(
                label(
                    format!(
                        "{}   {}/{}   →   {}",
                        val(item, "kind"),
                        val(item, "namespace"),
                        val(item, "name"),
                        inventory::num(item, "port")
                    ),
                    13.,
                    500.,
                    p.fg,
                )
                .grow(1.),
            )
            .child(mono(&local, 12., 400., p.sub));
        if item["busy"] == true {
            card = card.child(label("Connecting…", 12., 400., p.sub))
        } else {
            if active {
                card =
                    card.child(button(&format!("copy-forward-{n}"), "Copy", p).on_press(
                        move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(local.clone()),
                    ))
            }
            card = card
                .child(
                    button(
                        &format!("switch-forward-{n}"),
                        if active { "Stop" } else { "Start" },
                        p,
                    )
                    .on_press(move |s: &mut Workspace| s.manage_port(&id, !active, false)),
                )
                .child(
                    button(&format!("remove-forward-{n}"), "Remove", p)
                        .on_press(move |s: &mut Workspace| s.manage_port(&other, false, true)),
                );
        }
        content = content.child(card).child(hline(p));
    }
    let mut body = fill().child(
        fill()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(content),
    );
    if !f.live_forwards().is_empty() {
        body = body.child(
            bar().child(space()).child(
                button("stop-all", "Stop All", p)
                    .on_press(|s: &mut Workspace| s.panel.confirm = Some(Confirm::StopAll)),
            ),
        )
    }
    body
}
fn overview(f: &Panel, p: P) -> El {
    let data = &f.data;
    let mut out = col().w_full().gap(6.);
    let mut cards = row().w_full().h(84.).gap(9.);
    for (title, v) in [
        ("Nodes", &data["clusterInfo"]["nodeCount"]),
        ("Ready nodes", &data["nodeStatus"]["ready"]),
        ("Running pods", &data["podStatus"]["running"]),
        ("Pending pods", &data["podStatus"]["pending"]),
        ("Failed pods", &data["podStatus"]["failed"]),
    ] {
        cards = cards.child(
            col()
                .w(0.)
                .grow(1.)
                .h_full()
                .padding(13.)
                .radius(10.)
                .fill(p.ctrl)
                .gap(6.)
                .child(label(title, 12., 500., p.sub))
                .child(label(
                    v.as_u64().map(|n| n.to_string()).unwrap_or("—".into()),
                    24.,
                    600.,
                    p.fg,
                )),
        )
    }
    out = out
        .child(cards)
        .child(line("Kubernetes", val(&data["clusterInfo"], "version"), p));
    if let Some(counts) = data["resourceCounts"].as_object() {
        for (key, n) in counts {
            let kind = KINDS
                .iter()
                .copied()
                .find(|k| key.split(':').next_back() == Some(k.1));
            let mut r = bar()
                .child(label(kind.map_or(key.as_str(), |k| k.0), 13., 500., p.fg))
                .child(space())
                .child(label(n.to_string(), 13., 600., p.sub));
            if let Some(k) = kind {
                r = r.child(button(&format!("go-{}", k.1), "Open", p).on_press(
                    move |s: &mut Workspace| {
                        s.panel_close();
                        s.category(k)
                    },
                ))
            }
            out = out.child(r).child(hline(p))
        }
    }
    for alert in list(data, "criticalAlerts") {
        out = out.child(label(val(alert, "message"), 13., 500., p.orange))
    }
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(out)
}
fn events(f: &Panel, p: P) -> El {
    let q = f.filter.text.to_lowercase();
    let mut out = col().w_full().gap(7.);
    let mut total = 0;
    for event in list(&f.data, "events").iter().filter(|v| fits(v, &q)) {
        total += 1;
        let c = if event["type"] == "Warning" {
            p.orange
        } else {
            p.blue
        };
        out = out.child(
            col()
                .w_full()
                .gap(4.)
                .radius(9.)
                .fill(p.ctrl)
                .padding(10.)
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .center_y()
                        .child(dot(7., c))
                        .child(label(val(event, "reason"), 13., 600., p.fg))
                        .child(label(
                            format!(
                                "{} · {}/{}",
                                val(event, "kind"),
                                val(event, "namespace"),
                                val(event, "name")
                            ),
                            12.,
                            400.,
                            p.sub,
                        ))
                        .child(space())
                        .child(label(
                            format!(
                                "×{}    {}",
                                inventory::num(event, "count"),
                                inventory::age(inventory::num(event, "last") as i64)
                            ),
                            12.,
                            500.,
                            p.sub,
                        )),
                )
                .child(
                    text(val(event, "message").to_owned())
                        .wrap()
                        .font(TextStyle::new(12.5, 400.))
                        .color(p.fg)
                        .w_full(),
                ),
        )
    }
    fill()
        .gap(9.)
        .child(searchbar(f, p))
        .child(label(
            format!(
                "{total} events{}",
                if f.data["truncated"] == true {
                    " · partial list"
                } else {
                    ""
                }
            ),
            12.,
            500.,
            p.sub,
        ))
        .child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(out),
        )
}
fn metrics(f: &Panel, p: P) -> El {
    let mut choices = bar();
    for (v, title) in [
        ("cpu", "CPU"),
        ("memory", "Memory"),
        ("network_rx", "Receive"),
        ("network_tx", "Transmit"),
        ("disk_read", "Read"),
        ("disk_write", "Write"),
    ] {
        choices = choices.child(
            button(v, title, p)
                .fill(if f.metric == v {
                    p.blue.alpha(0.35)
                } else {
                    p.ctrl
                })
                .on_press(move |s: &mut Workspace| {
                    s.panel.metric = v.into();
                    s.panel.data = Value::Null;
                    s.panel_load()
                }),
        )
    }
    let mut ranges = bar();
    for v in ["5m", "15m", "1h", "6h", "24h"] {
        ranges = ranges.child(
            button(v, v, p)
                .fill(if f.range == v {
                    p.blue.alpha(0.35)
                } else {
                    p.ctrl
                })
                .on_press(move |s: &mut Workspace| {
                    s.panel.range = v.into();
                    s.panel.data = Value::Null;
                    s.panel_load()
                }),
        )
    }
    let values = list(&f.data, "values");
    let max = values.iter().filter_map(Value::as_f64).fold(0., f64::max);
    let mut chart = row().w_full().h(204.).gap(1.);
    let step = values.len().div_ceil(150).max(1);
    for (n, window) in values.chunks(step).enumerate() {
        let peak = window
            .iter()
            .enumerate()
            .filter_map(|(i, v)| Some((i, v.as_f64()?)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let mut b = col().w(0.).grow(1.).h_full().child(space());
        if let Some((i, v)) = peak {
            let idx = n * step + i;
            let stamp = val_index(&f.data, idx);
            b = b
                .child(
                    el().w_full()
                        .h((195. * v / max.max(f64::EPSILON)).max(1.) as f32)
                        .radius(2.)
                        .fill(p.blue),
                )
                .help(format!("{stamp}   {v:.3} {}", val(&f.data, "unit")));
        }
        chart = chart.child(b)
    }
    let title = if values.iter().any(Value::is_number) {
        format!(
            "Peak    {max:.3} {}     ·     {} samples",
            val(&f.data, "unit"),
            values.len()
        )
    } else {
        "No samples available".into()
    };
    fill()
        .gap(9.)
        .child(choices)
        .child(ranges)
        .child(chart)
        .child(hline(p))
        .child(label(title, 12., 500., p.sub))
}
fn val_index(data: &Value, i: usize) -> String {
    data["labels"][i]
        .as_str()
        .map(str::to_owned)
        .or_else(|| data["timestamps"][i].as_i64().map(|v| v.to_string()))
        .unwrap_or_default()
}
#[path = "graph.rs"]
mod graph;
#[path = "reports.rs"]
mod reports;
#[path = "terminal_view.rs"]
mod terminal_view;
pub(super) fn render(s: &Workspace, p: P, w: f32, h: f32, center: Bounds, docked: bool) -> El {
    let f = &s.panel;
    let wide = matches!(
        f.page,
        Edit | Create
            | Overview
            | Topology
            | Network
            | Metrics
            | Events
            | Terminal
            | Shell
            | Catalog
            | Chat
            | Certificates
            | Helm
            | Issues
            | Audit
            | Changes
            | Incidents
            | Upgrade
            | Access
            | Rightsizing
            | FinOps
            | Spaces
    ) && f.confirm.is_none();
    let width = if wide {
        (w - 64.).min(1180.)
    } else {
        (w - 48.).min(552.)
    };
    let height = if wide {
        (h - 80.).min(890.)
    } else {
        (h - 76.).min(448.)
    };
    let chat_drawer = wide && f.page == Chat;
    let in_center = wide
        && center.w >= 610.
        && matches!(
            f.page,
            Topology
                | Overview
                | Issues
                | Changes
                | Audit
                | Incidents
                | Upgrade
                | Certificates
                | Helm
                | Events
                | Network
                | Catalog
                | Access
                | Rightsizing
                | FinOps
        );
    let menu = f.page == Actions && f.confirm.is_none();
    let (x, y, width, height) = if docked {
        (
            center.x,
            center.y + center.h,
            center.w,
            h - center.y - center.h,
        )
    } else if chat_drawer {
        (w - 492., 60., 480., h - 96.)
    } else if in_center {
        (center.x, 80., center.w, h - 80.)
    } else if menu {
        let mh = if matches!(f.kind(), "Deployment" | "StatefulSet") {
            218.
        } else if matches!(f.kind(), "Pod") {
            190.
        } else {
            172.
        };
        (w - 198., 237., 182., mh)
    } else {
        ((w - width) / 2., (h - height) / 2., width, height)
    };
    let mut title = bar().child(label(f.page.title(), 16., 600., p.fg)).child(
        label(
            if f.name().is_empty() || f.page == Catalog {
                f.cluster.clone()
            } else {
                format!("{}  /  {}", f.cluster, f.key())
            },
            12.,
            500.,
            p.sub,
        )
        .grow(1.)
        .min_w(0.),
    );
    if docked {
        title = bar()
            .px(8.)
            .fill(p.side)
            .child(label(&f.cluster, 11., 600., p.fg))
            .child(
                row()
                    .h(26.)
                    .px(9.)
                    .gap(7.)
                    .center_y()
                    .min_w(0.)
                    .radius(6.)
                    .fill(p.ctrl)
                    .child(pic(
                        if f.page.editor() {
                            &i::EDIT
                        } else {
                            &i::MONITOR
                        },
                        14.,
                        p.blue,
                    ))
                    .child(label(
                        if f.name().is_empty() {
                            f.page.title()
                        } else {
                            f.name()
                        },
                        12.,
                        500.,
                        p.fg,
                    )),
            )
            .child(space());
    } else if chat_drawer {
        title = bar()
            .child(
                el().size(28., 28.)
                    .center()
                    .radius(8.)
                    .fill(p.blue)
                    .child(pic(&i::AI, 16., WHITE)),
            )
            .child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .gap(2.)
                    .child(label("Ask AI", 13., 600., p.fg))
                    .child(label(&f.cluster, 12., 400., p.sub)),
            )
            .child(
                tool("history-chats", "Chat history", &i::CLOCK, p)
                    .on_press(|s: &mut Workspace| s.panel.history = !s.panel.history),
            )
            .child(
                tool("new-chat", "New chat", &i::CREATE, p).on_press(|s: &mut Workspace| {
                    if s.panel.pending.is_none() {
                        s.panel.focus.clear();
                        s.panel.first = TextEdit::default();
                        s.panel.error.clear();
                        s.panel.data["chat"] = Value::Null;
                        s.panel.target = Value::Null;
                        s.panel.history = false
                    }
                }),
            );
    } else if menu {
        title = bar()
            .px(6.)
            .h(28.)
            .child(label("More actions", 11.5, 600., p.sub))
            .child(space())
    } else if s.demo {
        title = title.child(label("Offline demo", 11.5, 500., p.orange))
    }
    if wide
        && f.console.is_none()
        && !docked
        && !chat_drawer
        && !matches!(f.page, Create | Terminal | Shell)
        && f.pending.is_none()
    {
        title = title.child(
            button("panel-refresh", "Refresh", p).on_press(|s: &mut Workspace| s.panel_refresh()),
        )
    }
    title = title.child(
        tool("panel-close", "Close", &i::X, p).on_press(|s: &mut Workspace| s.panel_close()),
    );
    let mut panel = col()
        .key("workspace-panel")
        .absolute(x, y)
        .size(width, height)
        .role("dialog")
        .modal(true, |s: &mut Workspace| s.panel_close())
        .padding(if docked {
            0.
        } else if menu {
            4.
        } else {
            12.
        })
        .gap(if docked {
            0.
        } else if menu {
            3.
        } else {
            10.
        })
        .fill(if docked || in_center {
            p.bg
        } else if chat_drawer {
            p.win
        } else {
            p.card
        })
        .border(if docked || in_center { 0. } else { 1. }, p.line)
        .radius(if docked || in_center {
            0.
        } else if menu {
            8.
        } else {
            14.
        })
        .box_shadow(tab_shadow(true, p))
        .child(title)
        .child(hline(p));
    if f.console.is_some() {
        panel = panel.on_paste(|s: &mut Workspace, text: &str, _: &mut rune::Tx| {
            if let Some(term) = s.panel.console.as_mut() {
                term.paste(text)
            }
        })
    }
    if !f.error.is_empty() {
        panel = panel.child(
            label(&f.error, 12.5, 500., p.red)
                .h(21.)
                .help(f.error.clone()),
        )
    }
    let body = if f.confirm.is_some() {
        confirmation(s, p)
    } else if f.page == Chat
        && f.data["chat"]["running"] == true
        && f.pending
            .is_some_and(|(_, stage)| stage == actions::Stage::Read)
    {
        chat(f, p)
    } else if let Some((_, stage)) = f.pending {
        fill().center().child(label(
            match stage {
                actions::Stage::Conversation => "Updating chat…",
                actions::Stage::Validate => "Checking with Kubernetes…",
                actions::Stage::Commit => "Applying…",
                actions::Stage::Port => "Updating port forwards…",
                actions::Stage::Read => "Loading…",
            },
            14.,
            500.,
            p.sub,
        ))
    } else {
        match f.page {
            Edit | Create => editor(s, p, height, docked),
            Actions => actions_menu(f, p),
            Forward | Delete | Scale | Restart => operation(f, p),
            Network => network(f, p),
            Overview => overview(f, p),
            Topology => graph::graph(f, p, width, height),
            Metrics => metrics(f, p),
            Events => events(f, p),
            Catalog => catalog(f, p),
            Chat => chat(f, p),
            Settings | Appearance | Spaces => settings(s, p),
            Certificates | Helm | Issues | Audit | Changes | Incidents | Upgrade | Access
            | Rightsizing | FinOps => reports::render(f, p),
            Terminal | Shell => terminal_view::render(s, p),
            Closed => el(),
        }
    };
    el().absolute(0., 0.)
        .size(w, h)
        .fill(
            rgb(0x000000).alpha(if docked || in_center || menu || chat_drawer {
                0.
            } else {
                0.32
            }),
        )
        .child(panel.child(body))
}

fn catalog(f: &Panel, p: P) -> El {
    let q = f.filter.text.trim().to_lowercase();
    let mut body = fill().gap(8.);
    let mut out = col().w_full().gap(3.);
    let mut total = 0;
    if f.target.is_null() {
        let mut resources: Vec<_> = f.data.as_array().into_iter().flatten().collect();
        resources.sort_by_key(|r| (val(r, "kind"), val(r, "group"), val(r, "version")));
        for r in resources {
            let scope = if r["namespaced"] == true {
                "Namespaced"
            } else {
                "Cluster-scoped"
            };
            let kind = val(r, "kind");
            let group = val(r, "group");
            let version = val(r, "version");
            let name = val(r, "name");
            let gv = format!(
                "{}/{version}",
                if group.is_empty() { "core" } else { group }
            );
            if !fits(r, &q) && !scope.to_lowercase().contains(&q) && !gv.contains(&q) {
                continue;
            }
            let can_list = list(r, "verbs").iter().any(|v| v == "list");
            total += 1;
            let mut item = area(format!("api-{gv}-{name}"), kind, p)
                .w_full()
                .h(36.)
                .px(10.)
                .gap(10.)
                .child(label(kind, 13., 500., if can_list { p.fg } else { p.dim }).w(196.))
                .child(
                    label(&gv, 12., 400., p.sub)
                        .min_w(0.)
                        .grow(1.)
                        .help(gv.clone()),
                )
                .child(label(scope, 12., 400., p.sub).w(116.));
            if can_list {
                let target = r.clone();
                item =
                    item.child(label("›", 16., 500., p.sub))
                        .on_press(move |s: &mut Workspace| {
                            s.panel.target = target.clone();
                            s.panel.data = Value::Null;
                            s.panel.filter = TextEdit::default();
                            s.panel_load()
                        });
            } else {
                item = item.child(label("No list API", 11., 500., p.dim))
            }
            out = out.child(item)
        }
        body = body.child(label(
            format!("{total} API resources available for discovery"),
            12.,
            500.,
            p.sub,
        ))
    } else {
        let mut header = bar()
            .child(
                button("all-resources", "All kinds", p)
                    .on_press(|s: &mut Workspace| s.open_panel(Catalog)),
            )
            .child(label(
                format!("{}   ·   {}", f.kind(), val(&f.target, "version")),
                13.,
                600.,
                p.fg,
            ));
        if f.target["namespaced"] == true {
            header = header
                .child(input(&f.first, "namespace-scope", "All namespaces", p))
                .child(
                    button("apply-namespace", "Apply", p).on_press(|s: &mut Workspace| {
                        s.panel.namespace = s.panel.first.text.trim().to_owned();
                        s.panel.pages.clear();
                        s.panel.data = Value::Null;
                        s.panel.focus.clear();
                        s.panel_load()
                    }),
                )
        }
        body = body.child(header);
        for (n, item) in list(&f.data, "items")
            .iter()
            .enumerate()
            .filter(|(_, r)| fits(r, &q))
        {
            total += 1;
            let uid = val(item, "uid").to_owned();
            let open = f.focus == uid;
            let name = val(item, "name");
            let row = area(format!("object-{n}"), name, p)
                .w_full()
                .h(36.)
                .px(10.)
                .gap(10.)
                .child(label(if open { "⌄" } else { "›" }, 14., 500., p.sub))
                .child(
                    label(name, 13., 500., p.fg)
                        .grow(1.)
                        .min_w(0.)
                        .help(name.to_owned()),
                )
                .child(label(val(item, "namespace"), 12., 400., p.sub).w(160.))
                .child(label(val(item, "created"), 12., 400., p.sub).w(180.))
                .on_press(move |s: &mut Workspace| {
                    s.panel.focus = if open { String::new() } else { uid.clone() }
                });
            out = out.child(row);
            if open {
                out = out.child(line("UID", val(item, "uid"), p)).child(line(
                    "Resource version",
                    val(item, "resourceVersion"),
                    p,
                ));
                for owner in list(item, "owners") {
                    out = out.child(line(
                        "Owner",
                        format!("{}/{}", val(owner, "kind"), val(owner, "name")),
                        p,
                    ))
                }
                if let Some(labels) = item["labels"].as_object() {
                    for (k, v) in labels {
                        out = out.child(line(
                            "Label",
                            format!("{k} = {}", v.as_str().unwrap_or_default()),
                            p,
                        ))
                    }
                }
            }
        }
        let mut footer = bar()
            .child(label(
                format!("{total} on page {}   ·   Metadata only", f.pages.len() + 1),
                12.,
                500.,
                p.sub,
            ))
            .child(space());
        if !f.pages.is_empty() {
            footer = footer.child(button("previous-page", "Previous", p).on_press(
                |s: &mut Workspace| {
                    s.panel.pages.pop();
                    s.panel.data = Value::Null;
                    s.panel_load()
                },
            ))
        }
        let cursor = val(&f.data, "continue").to_owned();
        if !cursor.is_empty() {
            footer = footer.child(button("next-page", "Next", p).on_press(
                move |s: &mut Workspace| {
                    s.panel.pages.push(cursor.clone());
                    s.panel.data = Value::Null;
                    s.panel_load()
                },
            ))
        }
        body = body.child(footer)
    }
    body.child(searchbar(f, p)).child(
        fill()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(out),
    )
}

fn chat(f: &Panel, p: P) -> El {
    let conversation = &f.data["chat"];
    let running = conversation["running"] == true;
    let mut history = col().w_full().gap(5.);
    for entry in list(&f.data, "chats") {
        let id = val(entry, "id").to_owned();
        let title = val(entry, "title");
        history = history.child(
            area(format!("history-{id}"), title, p)
                .h(33.)
                .w_full()
                .px(7.)
                .fill(if id == f.focus { p.ctrl } else { p.card })
                .child(
                    label(title, 12., 500., p.fg)
                        .grow(1.)
                        .min_w(0.)
                        .help(title.to_owned()),
                )
                .on_press(move |s: &mut Workspace| {
                    if s.panel.pending.is_none() {
                        s.panel.focus = id.clone();
                        s.panel.history = false;
                        s.panel.first = TextEdit::default();
                        s.panel.data["chat"] = Value::Null;
                        s.panel.target = Value::Null;
                        s.panel_load()
                    }
                }),
        )
    }
    if f.history {
        return fill()
            .gap(8.)
            .child(label("Chat history", 14., 600., p.fg))
            .child(
                fill()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(history),
            );
    }
    let mut toolbar = bar();
    if f.focus.is_empty() {
        toolbar = toolbar.child(label("Choose an agent", 13., 500., p.sub));
        for a in list(&f.data, "agents")
            .iter()
            .filter(|v| v["available"] == true)
        {
            let id = val(a, "id").to_owned();
            toolbar = toolbar.child(
                button(&format!("agent-{id}"), val(a, "name"), p)
                    .help(format!("{}    {}", val(a, "path"), val(a, "version")))
                    .fill(if f.agent == id {
                        p.blue.alpha(0.35)
                    } else {
                        p.ctrl
                    })
                    .on_press(move |s: &mut Workspace| s.panel.agent = id.clone()),
            )
        }
    } else {
        toolbar = toolbar
            .child(label(val(conversation, "agent"), 13., 600., p.fg))
            .child(space());
        toolbar = if running {
            toolbar.child(
                button("cancel-chat", "Stop", p)
                    .on_press(|s: &mut Workspace| s.chat_request("cancel")),
            )
        } else {
            toolbar.child(
                button("delete-chat", "Delete chat", p)
                    .on_press(|s: &mut Workspace| s.panel.confirm = Some(Confirm::DeleteChat)),
            )
        }
    }
    let mut transcript = col().w_full().gap(9.);
    if f.focus.is_empty() {
        let notice = if !list(&f.data, "agents")
            .iter()
            .any(|a| a["available"] == true)
        {
            "An installed, signed-in Codex or Claude Code CLI is required to send a question."
        } else {
            "Ask about Kubernetes. The selected CLI uses your account. Chats are stored locally."
        };
        transcript = transcript
            .child(
                row().w_full().center().child(
                    el().size(44., 44.)
                        .radius(14.)
                        .center()
                        .fill(p.blue)
                        .child(pic(&i::AI, 23., WHITE)),
                ),
            )
            .child(
                row()
                    .w_full()
                    .center()
                    .child(label("Ask about this cluster", 15., 600., p.fg)),
            )
            .child(
                text(notice)
                    .wrap()
                    .font(TextStyle::new(13., 400.))
                    .color(p.sub)
                    .w_full(),
            )
    }
    for message in list(conversation, "messages") {
        let user = message["role"] == "user";
        let mut turn = col()
            .w_full()
            .gap(5.)
            .padding(10.)
            .radius(8.)
            .fill(if user { p.ctrl } else { p.win })
            .child(label(
                if user {
                    "You"
                } else {
                    val(conversation, "agent")
                },
                12.,
                600.,
                p.sub,
            ));
        for chip in list(message, "context") {
            turn = turn.child(label(val(chip, "label"), 12., 500., p.sub))
        }
        for field in ["text", "error", "status"] {
            let value = val(message, field);
            if value.is_empty() || (field == "status" && value == "done") {
                continue;
            }
            turn = turn.child(
                text(value.to_owned())
                    .wrap()
                    .w_full()
                    .font(TextStyle::new(13., 400.))
                    .color(match field {
                        "error" => p.red,
                        "status" => p.sub,
                        _ => p.fg,
                    }),
            )
        }
        transcript = transcript.child(turn)
    }
    let thread = if f.focus.is_empty() && list(conversation, "messages").is_empty() {
        fill().center().child(transcript.w(320.))
    } else {
        fill()
            .scroll(ScrollSpec { stick_bottom: true })
            .child(transcript)
    };
    let mut right = fill().min_w(0.).gap(7.).child(toolbar).child(thread);
    if !f.target.is_null() {
        right = right.child(
            bar()
                .child(label(
                    format!("{}   {}", f.kind(), f.key()),
                    12.,
                    500.,
                    p.fg,
                ))
                .child(
                    button("detach", "Remove", p)
                        .on_press(|s: &mut Workspace| s.panel.target = Value::Null),
                ),
        )
    }
    right=right.child(text(format!("Send shares your text, context name ({}) and any attached identifiers with the agent. Kanivet MCP is off.",f.cluster)).wrap()
        .w_full().font(TextStyle::new(11.5,400.)).color(p.sub));
    if !running {
        right = right.child(
            bar()
                .child(input(&f.first, "question", "Ask a question", p))
                .child(
                    primary("send-chat", "Send", p, false)
                        .on_press(|s: &mut Workspace| s.chat_request("send")),
                ),
        )
    }
    row()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .gap(14.)
        .child(right)
}

fn settings(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let mut body = fill().gap(9.);
    if f.page == Appearance {
        for (key, name, mode) in [
            ("system", "System", None),
            ("light", "Light", Some(false)),
            ("dark", "Dark", Some(true)),
        ] {
            body = body.child(
                button(key, name, p)
                    .w_full()
                    .fill(if mode == s.dark {
                        p.blue.alpha(0.28)
                    } else {
                        p.ctrl
                    })
                    .on_press(move |s: &mut Workspace| s.dark = mode),
            )
        }
        return body.child(button("reset-layout", "Reset panel sizes", p).on_press(
            |s: &mut Workspace| {
                s.sidebar = None;
                s.inspector = None;
                s.dock = None;
                s.resize = [0.; 12]
            },
        ));
    }
    if f.page == Spaces {
        if f.console.is_some() {
            return body
                .child(
                    button("detach-space", "Detach", p).on_press(|s: &mut Workspace| {
                        s.panel.console = None;
                        s.panel_load()
                    }),
                )
                .child(terminal_view::render(s, p));
        }
        if !f.first.text.is_empty() {
            body = body.child(
                bar()
                    .child(label("Log review", 13., 600., p.fg))
                    .child(label(&f.first.text, 12., 400., p.sub).grow(1.))
                    .child(button("copy-review", "Copy prompt", p).on_press(
                        |s: &mut Workspace, tx: &mut rune::Tx| tx.copy(s.panel.first.text.clone()),
                    )),
            )
        }
        body = body.child(
            bar()
                .child(
                    field(&f.second, "space-name", "Space name", p, 30.)
                        .grow(1.)
                        .on_edit(|s: &mut Workspace| &mut s.panel.second),
                )
                .child(
                    primary("new-space", "New space", p, false).on_press(Workspace::create_space),
                ),
        );
        let mut rows = col().w_full().gap(6.);
        for t in list(&f.data, "terminals") {
            let addr = val(t, "address").to_string();
            rows = rows.child(
                area(format!("attach-{addr}"), "Attach to terminal", p)
                    .w_full()
                    .h(42.)
                    .px(8.)
                    .gap(12.)
                    .child(label(val(t, "space"), 13., 600., p.fg))
                    .child(label(val(t, "title"), 13., 500., p.fg))
                    .child(label(val(t, "cwd"), 12., 400., p.sub).grow(1.))
                    .child(label(&addr, 12., 500., p.blue))
                    .on_press(move |s: &mut Workspace| s.begin_terminal(addr.clone())),
            )
        }
        if list(&f.data, "terminals").is_empty() && f.error.is_empty() {
            rows = rows.child(label("No terminals", 13., 400., p.sub))
        }
        return body.child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(rows),
        );
    }
    body.child(label("Metrics", 15., 600., p.fg))
        .child(label("Mimir tenant", 12., 500., p.sub))
        .child(
            field(&f.first, "tenant", "Use provider default", p, 30.)
                .on_edit(|s: &mut Workspace| &mut s.panel.first),
        )
        .child(label("Mimir namespace", 12., 500., p.sub))
        .child(
            field(
                &f.second,
                "mimir-namespace",
                "Auto-detect namespace",
                p,
                30.,
            )
            .on_edit(|s: &mut Workspace| &mut s.panel.second),
        )
        .child(label("Mimir service", 12., 500., p.sub))
        .child(
            field(&f.doc, "mimir-service", "Auto-detect service", p, 30.)
                .on_edit(|s: &mut Workspace| &mut s.panel.doc),
        )
        .child(
            bar()
                .child(button("reload-settings", "Reload", p).on_press(Workspace::panel_load))
                .child(
                    primary("save-settings", "Save", p, false).on_press(Workspace::save_metrics),
                ),
        )
}
