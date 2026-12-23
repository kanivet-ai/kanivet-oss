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
#[path = "editor.rs"]
mod editor;
#[path = "node_actions_view.rs"]
mod node_actions_view;
fn actions_menu(s: &Workspace, p: P, w: f32, h: f32) -> El {
    use actions::ResourcePrompt;
    let f = &s.panel;
    if f.comparison.baselines.open {
        return selection_view::launch_menu(s, p, w, h);
    }
    let kind = f.kind();
    let workload = matches!(
        kind,
        "Deployment"
            | "StatefulSet"
            | "DaemonSet"
            | "ReplicaSet"
            | "Job"
            | "CronJob"
            | "Pod"
            | "Rollout"
    );
    let entry = |key: &'static str, title: &'static str, icon: &'static Icon, danger| {
        area(key, title, p)
            .role("menuitem")
            .w_full()
            .h(27.)
            .hover_fill(if p.dark { rgb(0x38383a) } else { rgb(0xf4f4f4) })
            .border(0.5, if p.dark { rgb(0x4a4a4c) } else { p.line })
            .px(8.)
            .gap(6.)
            .child(pic(icon, 13., if danger { p.red } else { p.blue }))
            .child(label(title, 12., 500., if danger { p.red } else { p.fg }))
    };
    let mut list = col()
        .w_full()
        .gap(1.)
        .child(
            entry("delete", "Delete", &i::BULK_DELETE, true)
                .on_press(|s: &mut Workspace| s.open_panel(Delete)),
        )
        .child(
            entry("compare-resource", "Compare", &i::BULK_COMPARE, false)
                .on_layout(|s: &mut Workspace, rect| s.panel.comparison.baselines.anchor = rect)
                .on_press(|s: &mut Workspace| s.compare_inspected()),
        );
    let mut count = 2;
    if kind == "Node" {
        use actions::node_actions::{Command, MENU};
        if let Some(anchor) = f.node.anchor {
            return node_actions_view::context_menu(s, p, w, h, anchor);
        }
        list = list.child(
            entry("node-shell", "Node shell", &i::MONITOR, false)
                .disabled(!s.node_target_matches())
                .on_press(Workspace::review_node_shell),
        );
        count += 1;
        for (key, title, command) in MENU {
            list = list.child(
                entry(key, title, &i::ROW_NODES, command == Command::Drain)
                    .disabled(!s.node_target_matches())
                    .on_press(move |s: &mut Workspace| s.open_node_action(command)),
            );
            count += 1;
        }
    }
    if !f.name().is_empty() && !kind.is_empty() {
        for (key, title, prompt, show) in [
            (
                "draft-explain",
                "Explain this YAML",
                ResourcePrompt::Explain,
                true,
            ),
            (
                "draft-optimize",
                "Optimize resources",
                ResourcePrompt::Optimize,
                workload,
            ),
            ("draft-fix", "Fix with AI", ResourcePrompt::Fix, true),
        ] {
            if show {
                list = list.child(
                    entry(key, title, &i::AI, false)
                        .on_press(move |s: &mut Workspace| s.resource_prompt(prompt)),
                );
                count += 1;
            }
        }
    }
    // Scale and restart still use the secondary menu on workloads.
    // Edit and Topology already have primary actions. Metrics and Forward
    // are available within the appropriate resource sections.
    for (page, key, icon, visible) in [
        (
            Scale,
            "scale",
            &i::SIZE,
            matches!(kind, "Deployment" | "StatefulSet" | "ReplicaSet"),
        ),
        (
            Restart,
            "restart",
            &i::WORKLOADS,
            matches!(kind, "Deployment" | "StatefulSet" | "DaemonSet"),
        ),
    ] {
        if visible {
            list = list.child(
                entry(key, page.title(), icon, false)
                    .on_press(move |s: &mut Workspace| s.open_panel(page)),
            );
            count += 1;
        }
    }
    let [x, y, bw, bh] = s.more_bounds;
    let width = 160_f32.min((w - 8.).max(1.));
    let left = (x + bw - width).clamp(4., (w - width - 4.).max(4.));
    let full = count as f32 * 28. + 8.;
    let below = h - y - bh - 8.;
    let above = y - 8.;
    let up = below < full && above > below;
    let height = full.min(if up { above } else { below }).max(1.);
    let top = if up { y - height - 4. } else { y + bh + 4. };
    let menu = col()
        .key("workspace-panel")
        .role("menu")
        .label("More actions")
        .absolute(0., 0.)
        .size(width, height)
        .padding(4.)
        .radius(8.)
        .fill(p.card)
        .border(1., if p.dark { rgb(0x424244) } else { p.line })
        .box_shadow(rune::Shadow {
            y: 8.,
            blur: 24.,
            color: Color::BLACK.alpha(0.18),
            ..Default::default()
        })
        .child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        );
    // Keep the trigger clickable inside the modal. Outside clicks and Escape dismiss it too.
    let hover = if p.dark { rgb(0x38383a) } else { rgb(0xf4f4f4) };
    let close = area("panel-close", "More actions", p)
        .size(bw, bh)
        .px(8.)
        .gap(6.)
        .fill(hover)
        .hover(hover)
        .border(0.5, if p.dark { rgb(0x424244) } else { p.line })
        .child(pic(&i::MORE, 13., p.blue))
        .child(label("More", 12., 500., p.fg))
        .on_press(|s: &mut Workspace| {
            s.panel_close();
            // The modal trigger and the header button share a location.
            // Suppress a fresh tooltip until the pointer leaves the button.
            s.more_dismissed = true;
        });
    el().absolute(0., 0.).size(w, h).child(
        el().absolute(left, top)
            .size(width, height)
            .modal(true, |s: &mut Workspace| s.panel_close())
            .child(close.absolute(x - left, y - top))
            .child(menu),
    )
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
    if c == Confirm::DeleteChat {
        let id = if f.history { &f.chat_delete } else { &f.focus };
        if let Some(entry) = list(&f.data, "chats").iter().find(|e| e["id"] == *id) {
            body = body.child(line("Chat", val(entry, "title"), p));
        }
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
#[path = "network_view.rs"]
mod network_view;
fn forwards(f: &Panel, p: P) -> El {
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
#[path = "argo_widget.rs"]
mod argo_widget;
#[path = "cluster_prompt.rs"]
mod cluster_prompt;
#[path = "markdown.rs"]
mod markdown;
fn overview(s: &Workspace, p: P, width: f32) -> El {
    let f = &s.panel;
    let data = &f.data;
    let parsed = s.manager.parse(&f.cluster);
    let (glyph, size, tint) = match parsed.provider {
        "aws" => (&i::AWS, 22., rgb(0xff9900)),
        "gcp" => (&i::GCP, 20., WHITE),
        "azure" => (&i::AZURE, 20., rgb(0x0078d4)),
        _ => (&i::CLUSTER, 20., p.blue),
    };
    let info = &data["clusterInfo"];
    let mut caption = parsed.name.to_owned();
    for field in ["provider", "architecture"] {
        let value = val(info, field);
        if !value.is_empty() && value != "Unknown" {
            caption.push_str(" • ");
            caption.push_str(value);
        }
    }
    let mut out = col().w_full().gap(6.).child(
        row()
            .w_full()
            .h(42.)
            .center_y()
            .gap(10.)
            .child(pic(glyph, size, tint).key(format!("overview-provider-{}", parsed.provider)))
            .child(
                col()
                    .min_w(0.)
                    .grow(1.)
                    .gap(2.)
                    .child(label("Cluster Overview", 14., 600., p.fg))
                    .child(label(caption, 12., 400., p.sub).help(f.cluster.clone())),
            ),
    );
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
        .child(cluster_prompt::card(f, p))
        .child(cards)
        .child(reports::health::summary(s, p))
        .child(line("Kubernetes", val(&data["clusterInfo"], "version"), p));
    if let Some(capacity) = kube_icons::capacity(data, p) {
        out = out.child(capacity);
    }
    if let Some(widget) = argo_widget::widget(s, width, p) {
        out = out.child(widget);
    }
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
            metric_icons::segment(v, title, f.metric == v, p)
                .px(7.)
                .h(29.)
                .center()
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
    let mut ranges = bar().child(pic(&metric_icons::CLOCK, 12., p.sub).key("metrics-range-icon"));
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
#[path = "argo_view.rs"]
mod argo_view;
#[path = "cnpg_view.rs"]
mod cnpg_view;
#[path = "gitops_view.rs"]
mod gitops_view;
#[path = "graph.rs"]
pub(super) mod graph;
#[path = "helm_view.rs"]
mod helm_view;
#[path = "reports.rs"]
mod reports;
pub(super) fn resource_reports(s: &Workspace, data: &Value, p: P) -> El {
    reports::security::resource_reports(s, data, p)
}
#[path = "selection_view.rs"]
pub(super) mod selection_view;
#[path = "terminal_view.rs"]
mod terminal_view;
pub(super) fn render(s: &Workspace, p: P, w: f32, h: f32, center: Bounds, docked: bool) -> El {
    let f = &s.panel;
    let wide = matches!(
        f.page,
        Edit | Create
            | Compare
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
            | Argo
            | Postgres
            | GitOps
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
                | Argo
                | Postgres
                | GitOps
                | Helm
                | Events
                | Network
                | Catalog
                | Access
                | Rightsizing
                | FinOps
        );
    if f.page == Actions && f.node.active() {
        return node_actions_view::dialog(s, p, w, h);
    }
    if f.page == Actions && f.confirm.is_none() {
        return actions_menu(s, p, w, h);
    }
    if f.diagnosis && chat_view::diagnosis::available(f) && f.confirm.is_none() {
        return chat_view::diagnosis::render(s, p, w, h);
    }
    if f.page == Network && f.confirm.is_none() {
        let (x, y, width, height) = if in_center {
            (center.x, 44., center.w, h - 44.)
        } else {
            ((w - width) * 0.5, (h - height) * 0.5, width, height)
        };
        return network_view::page(s, p, x, y, width, height, (w, h));
    }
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
    } else {
        ((w - width) / 2., (h - height) / 2., width, height)
    };
    let heading = if f.page == Shell && f.kind() == "Node" {
        "Node shell"
    } else {
        f.page.title()
    };
    let mut title = bar().child(label(heading, 16., 600., p.fg)).child(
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
    if docked && f.page.editor() {
        title = editor::title(f, p);
    } else if docked {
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
        title = chat_view::header(f, p);
    } else if s.demo {
        title = title.child(label("Offline demo", 11.5, 500., p.orange))
    }
    if wide
        && f.console.is_none()
        && !docked
        && !chat_drawer
        && !matches!(f.page, Edit | Create | Terminal | Shell)
        && !(f.page == Argo && f.argo.review.is_some())
        && !(f.page == GitOps && f.gitops.review.is_some())
        && !(f.page == Postgres && f.cnpg.review.is_some())
        && f.pending.is_none()
    {
        title = title.child(
            button("panel-refresh", "Refresh", p).on_press(|s: &mut Workspace| s.panel_refresh()),
        )
    }
    title = title.child(
        tool("panel-close", "Close", &i::X, p)
            .w(if chat_drawer { 28. } else { 30. })
            .on_press(|s: &mut Workspace| s.panel_close()),
    );
    let mut panel = col()
        .key("workspace-panel")
        .absolute(x, y)
        .size(width, height)
        .role("dialog");
    // The feature tour sits above the panel and keeps its spotlight interactive.
    if !(f.page == Rightsizing && s.tour.step.is_some() && !s.tour.paused) {
        panel = panel.modal(true, |s: &mut Workspace| s.panel_close());
    }
    let mut panel = panel
        .padding(if docked || chat_drawer { 0. } else { 12. })
        .gap(if docked || chat_drawer { 0. } else { 10. })
        .fill(if docked || in_center {
            p.bg
        } else if chat_drawer {
            p.win
        } else {
            p.card
        })
        .border(
            if docked || in_center || chat_drawer {
                0.
            } else {
                1.
            },
            p.line,
        )
        .radius(if docked || in_center { 0. } else { 14. })
        .child(title)
        .child(hline(p));
    panel = if chat_drawer {
        panel.radius(12.).clip_rounded(12.)
    } else {
        panel.box_shadow(tab_shadow(true, p))
    };
    if f.console.is_some() {
        panel = panel.on_paste(|s: &mut Workspace, text: &str, _: &mut rune::Tx| {
            if let Some(term) = s.panel.console.as_mut() {
                term.paste(text)
            }
        })
    }
    if !f.error.is_empty() && (!f.page.editor() || !f.loaded || f.confirm.is_some()) {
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
        chat_view::body(s, p)
    } else if matches!(
        f.page,
        FinOps | Rightsizing | Upgrade | Certificates | Changes
    ) || (f.page == Incidents && !f.data.is_null())
    {
        reports::render(s, p)
    } else if f.page == Argo && f.argo.preview && f.argo.review.is_none() {
        argo_view::render(s, p, width)
    } else if f.page == Helm
        && !f.focus.is_empty()
        && matches!(f.section.as_str(), "history" | "values" | "manifest")
        && matches!(f.pending, Some((_, actions::Stage::Read)))
    {
        helm_view::render(f, p, width, height)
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
            GitOps => gitops_view::render(s, p, width),
            Argo if f.gitops.embedded && f.argo.review.is_none() => {
                gitops_view::render(s, p, width)
            }
            Argo => argo_view::render(s, p, width),
            Postgres => cnpg_view::render(s, p, width),
            Edit | Create => editor::render(s, p, width, height, docked),
            Actions => unreachable!("actions use the anchored menu"),
            Bulk => selection_view::review(f, p),
            Compare => selection_view::compare(s, p, width),
            Forward | Delete | Scale | Restart => operation(f, p),
            Network => unreachable!("network renders its own tab and toolbar"),
            Overview => overview(s, p, width),
            Topology => unreachable!("Topology renders inside its center pane"),
            Metrics => metrics(f, p),
            Events => events(f, p),
            Catalog if f.argo.graph.trace.is_some() => argo_view::argo_topology_view::render(s, p),
            Catalog => catalog(f, p),
            Chat => chat_view::body(s, p),
            Settings | Appearance | Spaces => settings(s, p),
            Helm => helm_view::render(f, p, width, height),
            Certificates | Issues | Audit | Changes | Incidents | Upgrade | Access
            | Rightsizing | FinOps => reports::render(s, p),
            Terminal | Shell => terminal_view::render(s, p),
            Closed => el(),
        }
    };
    let layer = el().absolute(0., 0.).size(w, h).fill(rgb(0x000000).alpha(
        if docked || in_center || chat_drawer {
            0.
        } else {
            0.32
        },
    ));
    // A clipped scroll container also clips its shadow in Rune.
    let layer = if chat_drawer {
        layer.child(chat_view::surface(
            el().absolute(x, y).size(width, height),
            p,
        ))
    } else {
        layer
    };
    let layer = layer.child(panel.child(body));
    if let Some(menu) = argo_view::app_row::context(s, p, w, h) {
        layer.child(menu)
    } else {
        layer
    }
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
                .child(
                    pic(
                        kube_icons::catalog(kind, name),
                        14.,
                        if can_list { p.sub } else { p.dim },
                    )
                    .key(format!("api-icon-{gv}-{name}")),
                )
                .child(label(kind, 13., 500., if can_list { p.fg } else { p.dim }).w(172.))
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
                if let Some(trace) = actions::argo::topology::Trace::from_catalog(f, item) {
                    out = out.child(
                        button(&format!("catalog-trace-{n}"), "Crossplane Trace", p)
                            .on_press(move |s: &mut Workspace| s.show_trace(Some(trace.clone()))),
                    );
                }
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

#[path = "chat_view.rs"]
mod chat_view;
pub(super) fn diagnosis_return(s: &Workspace, p: P, w: f32, h: f32) -> Option<El> {
    chat_view::diagnosis::resume_button(s, p, w, h)
}

fn release_banner(s: &Workspace, p: P) -> El {
    use actions::updates::State;
    let state = &s.panel.updates.state;
    let checking = matches!(state, State::Checking(_));
    let mut content = col().w_full().gap(6.).child(
        bar()
            .child(label(
                format!("Kanivet Workspace {}", actions::updates::VERSION),
                13.,
                500.,
                p.fg,
            ))
            .child(space())
            .child(
                button(
                    "release-check",
                    if checking {
                        "Checking…"
                    } else {
                        "Check for updates"
                    },
                    p,
                )
                .disabled(s.demo || checking)
                .help(if s.demo {
                    "Offline demo"
                } else {
                    "Check the project’s latest GitHub releases"
                })
                .on_press(Workspace::check_releases),
            ),
    );
    let (message, ink) = match state {
        State::Idle | State::Checking(_) => return content,
        State::Available(v) => (format!("Workspace {v} is available"), p.blue),
        State::Current => ("You're up to date".into(), p.green),
        State::Unpublished => (
            "No native Apple silicon package found in recent releases".into(),
            p.sub,
        ),
        State::Error => ("Check failed. Try again.".into(), p.orange),
        State::Stuck => (
            "Repeated checks failed. Check releases manually.".into(),
            p.orange,
        ),
    };
    let mut result = bar().child(
        label(&message, 12., 500., ink)
            .min_w(0.)
            .grow(1.)
            .help(message),
    );
    if matches!(
        state,
        State::Available(_) | State::Stuck | State::Unpublished
    ) {
        result = result.child(
            button("release-page", "Releases", p)
                .disabled(s.demo)
                .on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
                    if !s.demo
                        && let Err(e) =
                            tx.open_url("https://github.com/kanivet-ai/kanivet-oss/releases")
                    {
                        s.notice = Some(e.to_string())
                    }
                }),
        );
    }
    content = content.child(
        result.child(
            tool("release-dismiss", "Dismiss update status", &i::X, p)
                .on_press(|s: &mut Workspace| s.panel.updates.state = State::Idle),
        ),
    );
    content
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
        return body.child(release_banner(s, p)).child(
            button("reset-layout", "Reset panel sizes", p).on_press(|s: &mut Workspace| {
                s.sidebar = None;
                s.inspector = None;
                s.dock = None;
                s.resize.fill(0.)
            }),
        );
    }
    if f.page == Spaces {
        return spaces::render(s, p, body);
    }
    body.scroll(ScrollSpec {
        stick_bottom: false,
    })
    .child(label("Metrics", 15., 600., p.fg))
    .child(
        row()
            .gap(6.)
            .center_y()
            .child(pic(&metric_icons::KEY, 22., p.sub).key("metrics-tenant-icon"))
            .child(label("Mimir tenant", 12., 500., p.sub)),
    )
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
            .child(primary("save-settings", "Save", p, false).on_press(Workspace::save_metrics)),
    )
    .child(reports::security::settings(s, p))
}

#[path = "spaces.rs"]
mod spaces;
