use super::*;
use crate::inspection::Link;
use serde_json::Value;

#[path = "container_env.rs"]
mod container_env;
#[path = "inspector_charts.rs"]
mod inspector_charts;
#[path = "inspector_history_view.rs"]
pub(super) mod inspector_history_view;
#[path = "inspector_images.rs"]
mod inspector_images;
#[path = "inspector_network_view.rs"]
mod inspector_network_view;
#[path = "inspector_smart.rs"]
mod inspector_smart;

#[path = "inspector_resources.rs"]
mod inspector_resources;

#[path = "health_resource.rs"]
mod health_resource;

#[path = "inspector_rbac.rs"]
mod inspector_rbac;

pub(super) fn history_switch(s: &Workspace, p: P) -> El {
    if !s.supports_inspector_history() {
        return el();
    }
    let history = s.inspector_history_active();
    let mut seg = row().h(26.).w_full().padding(2.).radius(7.).fill(p.ctrl);
    for (key, title, mode) in [
        ("overview-mode", "Overview", false),
        ("history", "History", true),
    ] {
        let active = mode == history;
        let mut tab = area(key, title, p)
            .grow(1.)
            .w(0.)
            .h_full()
            .center()
            .radius(5.);
        if active {
            tab = tab.fill(p.card).box_shadow(tab_shadow(true, p));
        }
        seg = seg.child(
            tab.child(label(title, 12., 500., if active { p.fg } else { p.sub }))
                .on_press(move |s: &mut Workspace| {
                    if mode {
                        s.resource_history()
                    } else {
                        s.inspector_overview()
                    }
                }),
        );
    }
    col()
        .w_full()
        .px(14.)
        .pb(if history { 10. } else { 6. })
        .child(seg)
}

fn section(s: &Workspace, key: &'static str, name: &str, svg: &'static Icon, p: P) -> El {
    let id = if key == "metadata" {
        key.into()
    } else {
        format!("inspect-group-{key}")
    };
    area(id, name, p)
        .w_full()
        .h(26.)
        .gap(6.)
        .child(pic(
            if s.section_open(key) {
                &i::DOWN
            } else {
                &i::RIGHT
            },
            12.,
            p.dim,
        ))
        .child(pic(svg, 12., p.dim))
        .child(label(name, 11.5, 600., p.sub).font(TextStyle::new(11.5, 600.).tracking(0.115)))
        .on_press(move |s: &mut Workspace| s.toggle_section(key))
}
fn group_for(p: P) -> El {
    col().w_full().radius(10.).fill(p.card)
}
fn line(p: P) -> El {
    thin_line(rgb(if p.dark { 0x3c3c3e } else { 0xededed }))
}
pub(super) fn properties(s: &Workspace, item: &Item, p: P) -> El {
    let d = s.inspected();
    let mut body = col().w_full().px(14.);
    let data = match &d.detail {
        Some(Ok(v)) => v,
        Some(Err(e)) => return body.child(label(e, 12., 500., p.red)),
        None => return body.child(inspector_resources::skeleton(s, &item.ns, &item.uid, p)),
    };
    if s.inspector_history_active() {
        return body.child(inspector_history_view::timeline(s, p));
    }
    let group = || group_for(p);
    let divider = || line(p);
    let kind = d.current().kind;
    let specialized = matches!(
        kind.1,
        "endpoints" | "secrets" | "customresourcedefinitions" | "nodes" | "configmaps"
    );
    if specialized {
        let m = &data["metadata"];
        if item.uid.is_empty()
            || val(m, "uid") != item.uid
            || val(m, "name") != item.name
            || val(m, "namespace") != item.ns
            || val(data, "kind") != kind.3
            || val(data, "apiVersion") != kind.api_version()
        {
            return body.child(paragraph("Resource changed. Refresh the list.", p.red));
        }
        body = body.child(inspector_resources::details(s, data, Some(item), p));
    } else {
        body = body.child(metadata(s, data, Some(item), p));
    }
    if !matches!(kind.3, "Node" | "Pod") && crate::inspection::series::supports(kind.3) {
        body = body.child(inspector_charts::card(s, data, p));
    }
    if let Some(images) = inspector_images::workload_images(s, kind.3, p) {
        body = body.child(images)
    }
    if let Some(health) = health_resource::resource_section(s, p) {
        body = body.child(health);
    }
    let rbac = kind.2 == "rbac.authorization.k8s.io";
    if rbac {
        if s.selected_rbac().is_none() {
            return body.child(label(
                "Resource changed. Refresh the list.",
                12.,
                500.,
                p.red,
            ));
        }
        let binding = matches!(kind.3, "RoleBinding" | "ClusterRoleBinding");
        let detail = if binding {
            inspector_rbac::binding(s, data, p)
        } else {
            inspector_rbac::role(s, data, p)
        };
        body = body
            .child(detail)
            .child(inspector_rbac::probe(s, binding, p));
    } else if kind != POD && !specialized {
        body = body.child(section(s, "resource", kind.3, center::kind_icon(kind), p));
    }
    if kind != POD && !rbac && !specialized && s.section_open("resource") {
        let mut card = group();
        if resources::schema(kind).is_empty() {
            card = card
                .child(prop("Ready", &item.ready, p.sub, p))
                .child(divider())
                .child(prop("Status", &item.status, p.sub, p));
        }
        for (index, &(name, _)) in resources::schema(kind).iter().enumerate() {
            if index > 0 {
                card = card.child(divider());
            }
            let value = if kind.1 == "ingresses" && name == "Ports" {
                if list(&data["spec"], "tls").is_empty() {
                    "80".to_owned()
                } else {
                    "80, 443".to_owned()
                }
            } else {
                resources::display(item, index, name, fixture::clock(s))
            };
            card = card.child(prop(name, &value, p.sub, p).help(value.clone()));
        }
        body = body.child(card).child(el().h(14.)).child(hline(p));
    }
    if !s.demo && kind == POD {
        body = body.child(inspector_charts::card(s, data, p));
    }
    if s.demo && kind == POD {
        body = body.child(section(s, "metrics", "Metrics", &i::CHART, p));
        if !s.section_open("metrics") {
            body = body.child(el().h(14.)).child(hline(p));
        }
    }
    if !s.demo && kind == POD && s.section_open("metrics") {
        body = body
            .child(
                area("inspect-metrics", "Open charts", p)
                    .h(34.)
                    .px(10.)
                    .w_full()
                    .fill(p.ctrl)
                    .child(label("CPU, memory, network and disk", 12., 500., p.fg))
                    .child(space())
                    .child(pic(&i::RIGHT, 13., p.sub))
                    .on_press(|s: &mut Workspace| s.open_panel(Page::Metrics)),
            )
            .child(el().h(12.))
            .child(hline(p));
    }
    if s.demo && kind == POD && s.section_open("metrics") {
        body = body
            .child(
                group()
                    .h(252.)
                    .center()
                    .gap(9.)
                    .child(
                        el().size(38., 38.)
                            .radius(20.)
                            .fill(rgb(if p.dark { 0x4e3030 } else { 0xffe7e6 }))
                            .center()
                            .child(pic(&i::PLUG, 20., p.red)),
                    )
                    .child(label("Metrics provider unreachable", 13., 600., p.fg))
                    .child(label(
                        "Kanivet could not reach its backend to look for a",
                        12.,
                        400.,
                        p.sub,
                    ))
                    .child(label("metrics provider", 12., 400., p.sub))
                    .child(
                        row()
                            .gap(12.)
                            .child(
                                area("retry-metrics", "Try again", p)
                                    .px(10.)
                                    .h(24.)
                                    .fill(p.blue)
                                    .child(label("Try again", 11.5, 500., WHITE))
                                    .on_press(|s: &mut Workspace| s.open_panel(Page::Metrics)),
                            )
                            .child(
                                area("metric-settings", "Settings", p)
                                    .child(label("Settings…", 12., 500., p.sub))
                                    .on_press(|s: &mut Workspace| s.open_panel(Page::Settings)),
                            ),
                    ),
            )
            .child(el().h(14.))
            .child(hline(p));
    }
    if kind.3 == "Service" && !list(&data["spec"], "ports").is_empty() {
        body = body.child(section(s, "ports", "Ports", &i::NETWORK, p));
        if s.section_open("ports") {
            let mut rows = group_for(p);
            for (index, port) in list(&data["spec"], "ports").iter().enumerate() {
                rows = rows.child(port_row(s, data, port, format!("service-{index}"), p));
            }
            body = body.child(rows).child(el().h(14.)).child(divider());
        }
    }
    if kind == POD {
        body = body
            .child(permissions(s, p))
            .child(containers(s, data, p))
            .child(pod_ports(s, data, p))
            .child(inspector_resources::pod_maps(s, data, p))
            .child(pod_network(s, data, p));
    } else if crate::inspection::network::supported(kind.3) {
        body = body.child(inspector_network_view::card(s, kind.3, p));
    }
    if !specialized
        && !rbac
        && let Some(spec) = inspector_smart::specification(s, data, p)
    {
        body = body.child(spec)
    }
    body = body.child(panels::resource_reports(s, data, p));
    if kind.1 != "customresourcedefinitions" {
        body = body.child(conditions(s, data, p));
    }
    if matches!(&d.events,Some(Ok(v)) if v.as_array().is_none_or(|a|a.is_empty())) {
        return body;
    }
    body = body.child(section(s, "events", "Events", &i::EVENTS, p));
    if !s.section_open("events") {
        return body;
    }
    let mut ev = group();
    match &d.events {
        Some(Ok(v)) => {
            if let Some(events) = v.as_array().filter(|v| !v.is_empty()) {
                for e in events.iter().take(200) {
                    ev = ev
                        .child(
                            label(
                                val(e, "reason"),
                                12.,
                                600.,
                                if e["type"] == "Warning" {
                                    p.orange
                                } else {
                                    p.fg
                                },
                            )
                            .px(10.)
                            .py(5.),
                        )
                        .child(
                            text(val(e, "message").to_string())
                                .font(TextStyle::new(12., 400.))
                                .color(p.sub)
                                .w_full()
                                .px(10.)
                                .wrap(),
                        )
                        .child(hline(p))
                }
            } else {
                ev = ev.child(label("No events", 12., 400., p.sub).padding(10.))
            }
        }
        Some(Err(e)) => ev = ev.child(label(e, 12., 400., p.red)),
        None => ev = ev.child(label("Loading…", 12., 400., p.sub)),
    }
    body.child(ev).child(el().h(22.))
}

fn copy(key: String, title: &str, value: &str, p: P) -> El {
    let value = value.to_owned();
    area(key, title, p)
        .size(18., 22.)
        .center()
        .help(title.to_owned())
        .child(pic(&i::COPY, 11., CLEAR).group_color(p.sub))
        .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(value.clone()))
}

fn follow(key: &str, link: Link, p: P) -> El {
    let entry = link.clone();
    area(key, &link.name, p)
        .h(27.)
        .max_w(205.)
        .child(label(&link.name, 12.5, 400., p.blue).help(link.name.clone()))
        .on_press(move |s: &mut Workspace| s.follow_link(entry.clone(), false))
        .on_double_press(move |s: &mut Workspace| s.follow_link(link.clone(), true))
}
fn reference(title: &str, key: &str, link: Link, p: P) -> El {
    let button = copy(
        format!("{key}-copy"),
        &format!("Copy {title}"),
        &link.name,
        p,
    );
    row()
        .w_full()
        .h(32.8)
        .center_y()
        .pl(14.)
        .pr(13.)
        .gap(4.)
        .hover_group()
        .child(label(title, 12.5, 400., p.sub))
        .child(space())
        .child(follow(key, link, p))
        .child(button)
}
fn tags(s: &Workspace, key: &'static str, title: &str, meta: &Value, p: P) -> Option<El> {
    let tags: Vec<_> = meta[key]
        .as_object()?
        .iter()
        .filter(|(k, _)| k.as_str() != "kubectl.kubernetes.io/last-applied-configuration")
        .collect();
    if tags.is_empty() {
        return None;
    }
    let open = s.section_open(key);
    let mut group = col().w_full().child(
        area(key, title, p)
            .h(34.)
            .px(14.)
            .gap(6.)
            .w_full()
            .child(label(title, 12.5, 500., p.fg))
            .child(space())
            .child(label(tags.len().to_string(), 12., 400., p.sub))
            .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 11., p.dim))
            .on_press(move |s: &mut Workspace| s.toggle_section(key)),
    );
    if open {
        let mut chips = row().gap(5.).center_y();
        let mut width = 0.;
        let mut rows =
            col()
                .py(8.)
                .px(14.)
                .w_full()
                .gap(5.)
                .fill(if p.dark { rgb(0x1c1c1e) } else { p.bg });
        for (n, (k, v)) in tags.into_iter().enumerate() {
            let v = v.as_str().unwrap_or_default();
            let size = ((k.len() + v.len()) as f32 * 6.7 + 32.).min(280.);
            if width > 0. && width + size > s.inspector.unwrap_or(390.) - 60. {
                rows = rows.child(chips);
                chips = row().gap(5.).center_y();
                width = 0.;
            }
            width += size + 5.;
            let text = format!("{k}={v}");
            chips = chips.child(
                area(format!("{key}-{n}"), k, p)
                    .h(21.)
                    .max_w(280.)
                    .fill(p.ctrl)
                    .child(mono(k, 11., 400., p.sub).px(7.).max_w(120.))
                    .child(
                        row()
                            .h(20.)
                            .center_y()
                            .radius(5.)
                            .fill(p.blue.alpha(0.17))
                            .child(mono(v, 11., 500., p.blue).px(7.).max_w(150.)),
                    )
                    .help(text.clone())
                    .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(text.clone())),
            );
        }
        group = group.child(rows.child(chips));
    }
    Some(group)
}
fn metadata(s: &Workspace, data: &Value, item: Option<&Item>, p: P) -> El {
    let mut block = col()
        .w_full()
        .child(section(s, "metadata", "Metadata", &i::INFO, p));
    if s.section_open("metadata") {
        let meta = &data["metadata"];
        let ns = val(meta, "namespace");
        let uid = val(meta, "uid");
        let created = item
            .map(|i| i.created)
            .unwrap_or_else(|| inventory::timestamp(val(meta, "creationTimestamp")));
        let mut rows = Vec::new();
        if let Some(owner) = actions::gitops::owner(data) {
            let name = format!("{} / {}", val(&owner, "kind"), val(&owner, "name"));
            rows.push(
                area("gitops-owner", "Open GitOps owner", p)
                    .w_full()
                    .child(prop("Managed by", &name, p.blue, p))
                    .on_press(move |s: &mut Workspace| s.gitops_owner(owner.clone())),
            );
        }
        if !ns.is_empty() {
            rows.push(reference(
                "Namespace",
                "inspect-namespace",
                Link::core("Namespace", ns, ""),
                p,
            ));
        }
        if created > 0 {
            rows.push(
                prop(
                    "Created",
                    &format!("{} ago", fixture::relative_age(s, created)),
                    p.sub,
                    p,
                )
                .help(val(meta, "creationTimestamp").to_owned()),
            );
        }
        if !uid.is_empty() {
            rows.push(
                area("copy-uid", "Copy UID", p)
                    .w_full()
                    .child(prop(
                        "UID",
                        &format!("{}...", uid.chars().take(8).collect::<String>()),
                        p.sub,
                        p,
                    ))
                    .help(uid.to_string())
                    .on_press({
                        let uid = uid.to_owned();
                        move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(uid.clone())
                    }),
            );
        }
        if let Some(item) = item {
            for (n, c) in item.printer.iter().enumerate() {
                rows.push(
                    row()
                        .key(format!("printer-{n}"))
                        .w_full()
                        .h(32.)
                        .px(14.)
                        .center_y()
                        .gap(8.)
                        .child(
                            label(&c.name, 12., 400., p.sub)
                                .max_w(148.)
                                .help(c.name.clone()),
                        )
                        .child(space())
                        .child(
                            table_view::printer_value(&c.value, c.date, fixture::clock(s), p, p.fg)
                                .min_w(0.)
                                .shrink(),
                        ),
                );
            }
        }
        for (key, title) in [("labels", "Labels"), ("annotations", "Annotations")] {
            if let Some(tags) = tags(s, key, title, meta, p) {
                rows.push(tags)
            }
        }
        for (n, owner) in list(meta, "ownerReferences").iter().enumerate() {
            if let Some(link) = Link::owner(owner, ns) {
                rows.push(reference(
                    &link.kind.clone(),
                    &format!("inspect-owner-{n}"),
                    link,
                    p,
                ));
            } else {
                rows.push(prop(val(owner, "kind"), val(owner, "name"), p.sub, p));
            }
        }
        if data["kind"] == "Pod" {
            let node = val(&data["spec"], "nodeName");
            if !node.is_empty() {
                rows.push(reference(
                    "Node",
                    "inspect-node",
                    Link::core("Node", node, ""),
                    p,
                ));
            }
            rows.extend(inspector_resources::host_rows(s, p));
            let ip = val(&data["status"], "podIP");
            if !ip.is_empty() {
                rows.push(prop("Pod IP", ip, p.sub, p));
            }
        }
        let mut card = group_for(p);
        for (n, entry) in rows.into_iter().enumerate() {
            if n > 0 {
                card = card.child(line(p))
            }
            card = card.child(entry)
        }
        block = block.child(card);
    }
    block.child(el().h(14.)).child(hline(p))
}
fn paragraph(content: &str, ink: Color) -> El {
    text(content.to_owned())
        .font(TextStyle::new(12., 400.))
        .color(ink)
        .w_full()
        .px(14.)
        .py(5.)
        .wrap()
}
fn matrix(s: &Workspace, v: &Value, p: P) -> El {
    let mut body = col().w_full().gap(4.).py(8.);
    for risk in list(v, "risks") {
        body = body.child(paragraph(
            &format!("{} · {}", val(risk, "title"), val(risk, "detail")),
            p.orange,
        ));
    }
    body = body.child(inspector_rbac::matrix_view(s, v, p));
    for warning in list(v, "warnings") {
        body = body.child(paragraph(warning.as_str().unwrap_or_default(), p.orange));
    }
    body
}

fn permissions(s: &Workspace, p: P) -> El {
    let Some(sa) = s.service_account() else {
        return el();
    };
    let target =
        serde_json::json!({"kind":"ServiceAccount","name":sa.name,"namespace":sa.namespace});
    let head = section(s, "permissions", "Permissions", &i::LOCK, p)
        .child(space())
        .child(
            area("open-access", "Open in Access", p)
                .h(24.)
                .px(8.)
                .child(label("Open in Access", 11.5, 500., p.sub))
                .on_press(move |s: &mut Workspace| s.open_target(Page::Access, target.clone())),
        );
    let mut body = col().w_full().child(head);
    if s.permissions_open {
        let mut card = group_for(p);
        if s.grid.inspection.active.is_none() {
            card = card.child(
                row()
                    .h(32.)
                    .px(14.)
                    .center_y()
                    .gap(4.)
                    .child(label("Runs as service account", 12., 400., p.sub))
                    .child(follow("service-account-link", sa, p)),
            );
        }
        let content = match &s.grid.inspection.matrix {
            Some(Ok(v)) => matrix(s, v, p),
            Some(Err(e)) => col()
                .w_full()
                .h(60.)
                .center()
                .child(label(e, 12., 400., p.sub).help(e.clone())),
            None => paragraph("Loading…", p.sub),
        };
        body = body.child(card.child(content)).child(el().h(14.))
    } else {
        body = body.child(el().h(20.))
    }
    body.child(hline(p))
}
fn token(title: &str, ink: Color) -> El {
    row()
        .h(18.)
        .center_y()
        .px(7.)
        .radius(5.)
        .fill(ink.alpha(0.16))
        .child(label(title, 11., 500., ink))
}
fn port_row(s: &Workspace, detail: &Value, port: &Value, key: String, p: P) -> El {
    use actions::inline_forwards::Target;
    let protocol = port["protocol"].as_str().unwrap_or("TCP");
    let mut name = if detail["kind"] == "Service" {
        let mut title = format!("{}", port["port"]);
        if !port["targetPort"].is_null() {
            title.push_str(&format!(
                " → {}",
                port["targetPort"].to_string().trim_matches('"')
            ))
        }
        title
    } else {
        format!("{}", port["containerPort"])
    };
    name.push_str(&format!(" / {protocol}"));
    if !val(port, "name").is_empty() {
        name.push_str(&format!(" · {}", val(port, "name")))
    }
    let mut item = row()
        .w_full()
        .h(35.)
        .center_y()
        .px(14.)
        .gap(8.)
        .child(label("Port", 12., 400., p.sub))
        .child(space())
        .child(label(name, 12., 400., p.fg));
    if let Some(target) = Target::from_detail(&s.desk.current().cluster, detail, port) {
        let current = s.forwards.find(&target);
        let expected = current.map(|r| (val(r, "id").to_owned(), r["active"] == true));
        let active = current.is_some_and(|r| r["active"] == true);
        let disabled =
            s.demo || !s.forwards.ready(&target) || current.is_some_and(|r| r["busy"] == true);
        let text = if current.is_some_and(|r| r["busy"] == true) {
            "…".to_owned()
        } else if active {
            current.unwrap()["localPort"].to_string()
        } else {
            "Forward".to_owned()
        };
        let hint = if active {
            format!("Stop forwarding 127.0.0.1:{text}")
        } else {
            "Forward port and manage it in Network → Port forwards".into()
        };
        item = item.child(
            area(format!("inline-forward-{key}"), &hint, p)
                .help(hint)
                .h(24.)
                .px(8.)
                .fill(p.ctrl)
                .disabled(disabled)
                .child(label(
                    text,
                    12.,
                    500.,
                    if disabled {
                        p.dim
                    } else if active {
                        p.green
                    } else {
                        p.blue
                    },
                ))
                .on_press(move |s: &mut Workspace| {
                    s.inline_forward(
                        &target,
                        expected.as_ref().map(|(id, active)| (id.as_str(), *active)),
                    )
                }),
        );
    }
    item
}
fn containers(s: &Workspace, data: &Value, p: P) -> El {
    let entries = [
        ("containers", "containerStatuses", ""),
        ("initContainers", "initContainerStatuses", "Init"),
        (
            "ephemeralContainers",
            "ephemeralContainerStatuses",
            "Ephemeral",
        ),
    ];
    let count: usize = entries
        .iter()
        .map(|(key, _, _)| list(&data["spec"], key).len())
        .sum();
    let mut body = col().w_full().child(
        section(s, "containers", "Containers", &i::POD, p).child(label(
            count.to_string(),
            11.,
            500.,
            p.dim,
        )),
    );
    if s.section_open("containers") {
        let mut card = group_for(p);
        for (key, statuses, kind) in entries {
            for c in list(&data["spec"], key) {
                let name = val(c, "name").to_owned();
                let status = list(&data["status"], statuses)
                    .iter()
                    .find(|r| r["name"] == name)
                    .unwrap_or(&Value::Null);
                let state = &status["state"];
                let running = state["running"].is_object();
                let (title, ink) = if running {
                    ("Running", p.green)
                } else if state["waiting"].is_object() {
                    ("Waiting", p.red)
                } else if state["terminated"].is_object() {
                    ("Terminated", p.orange)
                } else {
                    ("Unknown", p.dim)
                };
                let restarts = status["restartCount"].as_u64().unwrap_or(0);
                let open = running != s.grid.inspection.containers.contains(&name);
                let entry = name.clone();
                let mut head = area(format!("container-{name}"), &name, p)
                    .w_full()
                    .h(39.)
                    .gap(8.)
                    .px(14.)
                    .child(el().size(8., 8.).radius(4.).fill(ink))
                    .child(label(&name, 13., 500., p.fg).max_w(144.).help(name.clone()))
                    .child(space());
                if !kind.is_empty() {
                    head = head.child(token(kind, p.dim))
                }
                head = head.child(token(title, ink));
                if restarts > 0 {
                    head = head.child(token(
                        &format!("{restarts} restart{}", if restarts == 1 { "" } else { "s" }),
                        p.orange,
                    ))
                }
                card = card
                    .child(
                        head.child(pic(if open { &i::DOWN } else { &i::RIGHT }, 11., p.dim))
                            .on_press(move |s: &mut Workspace| {
                                s.grid.inspection.environments.remove(&entry);
                                let set = &mut s.grid.inspection.containers;
                                if !set.remove(&entry) {
                                    set.insert(entry.clone());
                                }
                            }),
                    )
                    .child(line(p));
                if !open {
                    continue;
                }
                let image = val(c, "image").to_owned();
                let display = images::short_reference(&image);
                let mut sub = col()
                    .w_full()
                    .fill(if p.dark { rgb(0x1c1c1e) } else { p.bg });
                if !image.is_empty() {
                    let full = image.clone();
                    sub = sub.child(
                        area(format!("container-image-{name}"), "Copy image", p)
                            .h(34.)
                            .px(14.)
                            .w_full()
                            .child(label("Image", 12.5, 400., p.sub))
                            .child(space())
                            .child(
                                mono(display, 11.5, 400., p.fg)
                                    .px(7.)
                                    .py(3.)
                                    .radius(5.)
                                    .fill(p.ctrl)
                                    .max_w(224.)
                                    .help(full.clone()),
                            )
                            .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| {
                                tx.copy(full.clone())
                            }),
                    );
                }
                let image_id = val(status, "imageID");
                if !image_id.is_empty() {
                    let display: String = image_id
                        .trim_start_matches("docker-pullable://")
                        .chars()
                        .take(20)
                        .collect();
                    sub = sub.child(
                        row()
                            .w_full()
                            .h(32.)
                            .px(14.)
                            .center_y()
                            .child(label("Image ID", 12.5, 400., p.sub))
                            .child(space())
                            .child(
                                mono(format!("{display}..."), 11.5, 400., p.sub)
                                    .help(image_id.to_owned()),
                            )
                            .child(copy(
                                format!("copy-image-id-{name}"),
                                "Copy image ID",
                                image_id,
                                p,
                            )),
                    );
                }
                for state in [
                    &state["waiting"],
                    &state["terminated"],
                    &status["lastState"]["terminated"],
                ] {
                    if let Some(reason) = state["reason"].as_str() {
                        sub = sub.child(prop("Reason", reason, p.orange, p));
                        if let Some(code) = state["exitCode"].as_i64() {
                            sub = sub.child(prop("Exit code", &code.to_string(), p.sub, p))
                        }
                        if let Some(message) = state["message"].as_str() {
                            sub = sub.child(paragraph(message, p.sub))
                        }
                    }
                }
                for key in ["requests", "limits"] {
                    if let Some(set) = c["resources"][key].as_object() {
                        for (resource, value) in set {
                            sub = sub.child(prop(
                                &format!("{resource} {key}"),
                                value.as_str().unwrap_or_default(),
                                p.fg,
                                p,
                            ));
                        }
                    }
                }
                if let Some(env) = container_env::disclosure(s, c, p) {
                    sub = sub.child(env);
                }
                for (index, port) in list(c, "ports").iter().enumerate() {
                    sub = sub.child(port_row(s, data, port, format!("{name}-{index}"), p))
                }
                for (key, title) in [("command", "Command"), ("args", "Arguments")] {
                    if !list(c, key).is_empty() {
                        sub = sub.child(prop(
                            title,
                            &list(c, key)
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(" "),
                            p.fg,
                            p,
                        ));
                    }
                }
                let mut actions = row().gap(6.).w_full().h(30.).center_y();
                if !image.is_empty() {
                    let container = name.clone();
                    actions = actions.child(
                        inspector_images::inspect_image_button(
                            format!("inspect-image-{name}"),
                            &image,
                            "Inspect image",
                            p,
                        )
                        .grow(1.)
                        .on_press(move |s: &mut Workspace| {
                            s.inspect_image(image.clone(), &container)
                        }),
                    );
                }
                actions = actions.child(
                    tool(&format!("container-logs-{name}"), "Logs", &i::LOG, p).on_press(
                        move |s: &mut Workspace| {
                            s.show_logs();
                            if s.logging() && s.log_desk().tail.container != name {
                                s.log_mut().tail.container = name.clone();
                                s.restart_logs();
                            }
                        },
                    ),
                );
                card = card.child(sub.child(actions));
            }
        }
        body = body.child(card);
    }
    body.child(el().h(14.)).child(hline(p))
}
fn pod_ports(s: &Workspace, data: &Value, p: P) -> El {
    let mut group = col()
        .w_full()
        .child(section(s, "ports", "Ports", &i::NETWORK, p));
    if s.section_open("ports") {
        let uid = val(&data["metadata"], "uid").to_owned();
        group = group.child(
            group_for(p).child(
                area("open-forward", "Port Forward", p)
                    .w_full()
                    .h(32.)
                    .px(14.)
                    .gap(5.)
                    .child(label("Port Forward", 12.5, 500., p.blue))
                    .child(space())
                    .child(label("Remote and local ports", 11.5, 400., p.sub))
                    .child(pic(&i::RIGHT, 12., p.sub))
                    .on_press(move |s: &mut Workspace| {
                        let d = s.inspected();
                        if !uid.is_empty()
                            && s.grid.inspection.active.is_none()
                            && d.current().kind == POD
                            && d.current().cluster == s.desk.current().cluster
                            && d.item().is_some_and(|item| item.uid == uid)
                            && matches!(&d.detail,Some(Ok(v)) if v["metadata"]["uid"]==uid)
                        {
                            s.open_panel(Page::Forward)
                        }
                    }),
            ),
        );
    }
    group.child(el().h(14.)).child(hline(p))
}

fn pod_network(s: &Workspace, data: &Value, p: P) -> El {
    let mut body = col()
        .w_full()
        .child(section(s, "network", "Network", &i::NETWORK, p));
    if s.section_open("network") {
        let mut card = group_for(p);
        for (src, key, title) in [
            ("status", "podIP", "Pod IP"),
            ("status", "hostIP", "Host IP"),
            ("spec", "dnsPolicy", "DNS policy"),
            ("spec", "hostname", "Hostname"),
        ] {
            let value = val(&data[src], key);
            if !value.is_empty() {
                card = card.child(prop(title, value, p.sub, p)).child(line(p))
            }
        }
        card = card.child(
            area("inspect-forwards", "Port forwards", p)
                .w_full()
                .px(14.)
                .h(34.)
                .child(label("Port forwards", 12., 500., p.blue))
                .child(space())
                .child(pic(&i::RIGHT, 13., p.sub))
                .on_press(|s: &mut Workspace| s.open_forwards()),
        );
        body = body
            .child(card)
            .child(inspector_network_view::content(s, "Pod", p))
    }
    body.child(el().h(14.)).child(hline(p))
}
fn conditions(s: &Workspace, data: &Value, p: P) -> El {
    let entries = list(&data["status"], "conditions");
    if entries.is_empty() {
        return el();
    }
    let mut body = col()
        .w_full()
        .child(section(s, "conditions", "Conditions", &i::INFO, p));
    if s.section_open("conditions") {
        let mut card = group_for(p);
        for condition in entries {
            let value = val(condition, "status");
            let message = val(condition, "message");
            card = card.child(prop(
                val(condition, "type"),
                value,
                if value == "True" { p.green } else { p.orange },
                p,
            ));
            if !message.is_empty() {
                card = card.child(paragraph(message, p.sub));
            }
        }
        body = body.child(card);
    }
    body.child(el().h(14.)).child(hline(p))
}
pub(super) fn linked(s: &Workspace, link: &Link, p: P, w: f32) -> El {
    let header = row()
        .w_full()
        .px(14.)
        .h(66.)
        .center_y()
        .gap(10.)
        .child(
            el().size(36., 36.)
                .radius(9.)
                .center()
                .fill(p.blue)
                .child(pic(&i::INFO, 18., WHITE)),
        )
        .child(
            col()
                .shrink()
                .gap(4.)
                .child(label(&link.name, 14., 600., p.fg).help(link.name.clone()))
                .child(label(&link.kind, 12., 400., p.sub)),
        )
        .child(space())
        .child(
            area("inspect-back", "Back", p)
                .h(27.)
                .px(8.)
                .child(label("Back", 12., 500., p.blue))
                .on_press(|s: &mut Workspace| {
                    if s.grid.back.is_empty() {
                        s.grid.inspection.leave();
                        s.sync_inspection()
                    } else {
                        s.navigate(false)
                    }
                }),
        )
        .child(
            tool("reload-link", "Refresh", &i::BULK_REFRESH, p)
                .on_press(|s: &mut Workspace| s.refresh_link()),
        );
    let mut body = col().w_full().px(14.).gap(6.);
    match &s.grid.inspection.data {
        Some(Ok(_)) if s.inspector_history_active() => {
            body = body.child(inspector_history_view::timeline(s, p));
        }
        Some(Ok(v)) if matches!(link.kind.as_str(), "Role" | "ClusterRole") => {
            body = body
                .child(inspector_rbac::role(s, v, p))
                .child(inspector_rbac::probe(s, false, p));
        }
        Some(Ok(v)) if matches!(link.kind.as_str(), "RoleBinding" | "ClusterRoleBinding") => {
            body = body
                .child(inspector_rbac::binding(s, v, p))
                .child(inspector_rbac::probe(s, true, p));
        }
        Some(Ok(v)) if matches!(link.kind.as_str(), "ConfigMap" | "Node") => {
            body = body
                .child(inspector_resources::details(s, v, None, p))
                .child(conditions(s, v, p));
        }
        Some(Ok(v)) => {
            body = body.child(metadata(s, v, None, p));
            if crate::inspection::series::supports(&link.kind) {
                body = body.child(inspector_charts::card(s, v, p));
            }
            if link.kind == "Pod" {
                body = body.child(inspector_resources::pod_maps(s, v, p));
            }
            if let Some(images) = inspector_images::workload_images(s, &link.kind, p) {
                body = body.child(images)
            }
            if crate::inspection::network::supported(&link.kind) {
                body = body.child(inspector_network_view::card(s, &link.kind, p));
            }
            if link.kind == "ServiceAccount" {
                body = body.child(permissions(s, p))
            }
            let status = &v["status"];
            for (key, title, fields) in [
                ("status", "Status", status),
                ("info", "System info", &status["nodeInfo"]),
                ("capacity", "Capacity", &status["capacity"]),
                ("allocatable", "Allocatable", &status["allocatable"]),
            ] {
                let Some(values) = fields.as_object() else {
                    continue;
                };
                let mut card = group_for(p);
                let mut empty = true;
                for (k, v) in values {
                    if !v.is_boolean() && !v.is_number() && !v.is_string() {
                        continue;
                    }
                    let value = v
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| v.to_string());
                    if !empty {
                        card = card.child(line(p))
                    }
                    card = card.child(prop(k, &value, p.sub, p));
                    empty = false;
                }
                if !empty {
                    body = body.child(section(s, key, title, &i::INFO, p));
                    if s.section_open(key) {
                        body = body.child(card)
                    }
                }
            }
            if let Some(spec) = inspector_smart::specification(s, v, p) {
                body = body.child(spec)
            }
            for address in list(status, "addresses") {
                body = body.child(prop(
                    val(address, "type"),
                    val(address, "address"),
                    p.sub,
                    p,
                ))
            }
            for finalizer in list(&v["spec"], "finalizers")
                .iter()
                .filter_map(Value::as_str)
            {
                body = body.child(prop("Finalizer", finalizer, p.sub, p));
            }
            body = body.child(conditions(s, v, p));
        }
        Some(Err(e)) => body = body.child(paragraph(e, p.red)),
        None => {
            body = body.child(inspector_resources::skeleton(
                s,
                &link.namespace,
                &link.uid,
                p,
            ))
        }
    }
    col()
        .w(w)
        .h_full()
        .fill(p.win)
        .child(center::detail_header(s, p, w))
        .child(hline(p))
        .child(header)
        .child(history_switch(s, p))
        .child(
            fill()
                .key(format!(
                    "linked-{}-{}-{}-{}",
                    link.kind,
                    link.namespace,
                    link.name,
                    s.inspector_history_active()
                ))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
}
