//! ApplicationTopology and CrossplaneTrace share a tree, while retaining
//! independent expansion state and resource status semantics.
use super::*;
use actions::argo::topology::{Graph, Trace, resource_link};

fn abbreviated(kind: &str) -> &str {
    match kind {
        "Deployment" => "deploy",
        "StatefulSet" => "sts",
        "DaemonSet" => "ds",
        "ReplicaSet" => "rs",
        "Pod" => "pod",
        "Service" => "svc",
        "ConfigMap" => "cm",
        "Secret" => "sec",
        "Job" => "job",
        "CronJob" => "cj",
        "Endpoints" => "ep",
        "Ingress" => "ing",
        "ServiceAccount" => "sa",
        "HorizontalPodAutoscaler" => "hpa",
        "PersistentVolumeClaim" => "pvc",
        _ => kind,
    }
}
fn count(nodes: &[Value]) -> usize {
    nodes.iter().map(|n| 1 + count(list(n, "children"))).sum()
}
fn tree(g: &Graph, nodes: &[Value], p: P, path: &str, depth: usize) -> El {
    let tracing = g.trace.is_some();
    let mut group = col().w_full().gap(4.);
    for (n, v) in nodes.iter().enumerate() {
        let id = format!("{path}-{n}");
        let record = format!(
            "{}/{}/{}/{}",
            val(v, "apiVersion"),
            val(v, "kind"),
            val(v, "namespace"),
            val(v, "name")
        );
        let children = list(v, "children");
        let closed = g.closed(&record, depth);
        let mut line = row().w_full().center_y().gap(5.);
        if !children.is_empty() {
            line = line.child(
                tool(
                    &format!("argo-fold{id}"),
                    if closed { "Expand" } else { "Collapse" },
                    if closed { &i::RIGHT } else { &i::DOWN },
                    p,
                )
                .on_press(move |s: &mut Workspace| s.panel.argo.graph.toggle(&record)),
            );
        } else {
            line = line.child(el().w(21.))
        }
        let kind = val(v, "kind");
        let name = val(v, "name");
        let link = resource_link(v);
        line = line
            .child(label(abbreviated(kind), 11.5, 600., p.sub).help(kind.to_owned()))
            .child(
                area(format!("argo-node{id}"), name, p)
                    .grow(1.)
                    .w(0.)
                    .h(23.)
                    .child(
                        label(name, 12.5, 500., if link.is_some() { p.blue } else { p.fg })
                            .help(name.to_owned()),
                    )
                    .disabled(link.is_none())
                    .on_press(move |s: &mut Workspace| {
                        if let Some(link) = &link {
                            if s.panel.argo.review.is_some()
                                || s.panel.pending.is_some()
                                || s.desk.current().cluster != s.panel.cluster
                            {
                                return;
                            }
                            s.panel_close();
                            if s.panel.page == Page::Closed {
                                s.follow_link(link.clone(), false)
                            }
                        }
                    }),
            );
        if !tracing && let Some(trace) = Trace::from_node(v) {
            line = line.child(
                button(&format!("argo-trace{id}"), "Trace", p)
                    .help("Trace Crossplane resources")
                    .on_press(move |s: &mut Workspace| s.show_trace(Some(trace.clone()))),
            )
        }
        let mut tags = row().w_full().center_y().gap(5.).pl(24.);
        if tracing {
            for (key, title) in [("synced", "Synced"), ("ready", "Ready")] {
                if let Some(ok) = v[key].as_bool() {
                    let ink = if ok { p.green } else { p.red };
                    tags = tags.child(
                        row()
                            .h(20.)
                            .px(6.)
                            .radius(5.)
                            .center()
                            .fill(ink.alpha(0.13))
                            .child(label(title, 11., 500., ink))
                            .help(format!("{title} · {ok}")),
                    )
                }
            }
        } else {
            for key in ["health", "syncStatus", "phase"] {
                let t = val(v, key);
                if !t.is_empty() {
                    tags = tags.child(label(pretty(t), 11., 500., tone(t, p)))
                }
            }
            if v["exists"] == false && v["health"] != "Missing" {
                tags = tags.child(label("Missing", 11., 500., p.orange))
            }
            if let Some(ready) = v["ready"].as_str() {
                tags = tags.child(label(ready, 11., 500., p.sub))
            }
        }
        let ns = val(v, "namespace");
        tags = tags.child(label(ns, 11., 400., p.sub).help(ns.to_owned()));
        let mut card = col()
            .w_full()
            .gap(3.)
            .padding(6.)
            .radius(8.)
            .fill(p.card)
            .child(line)
            .child(tags);
        let message = val(v, "message");
        if !message.is_empty() {
            card = card.child(label(message, 11., 400., p.sub).help(message.to_owned()))
        }
        group = group.child(card);
        if !children.is_empty() && !closed {
            group = group.child(
                row()
                    .w_full()
                    .pl(if depth < 6 { 10. } else { 0. })
                    .gap(5.)
                    .child(el().w(1.).h_full().fill(p.line))
                    .child(
                        col()
                            .w(0.)
                            .grow(1.)
                            .child(tree(g, children, p, &id, depth + 1)),
                    ),
            )
        }
    }
    group
}
pub(crate) fn render(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let g = &f.argo.graph;
    let mut header = bar();
    if g.trace.is_some() {
        header = header.child(
            button(
                "argo-trace-back",
                if f.page == Catalog {
                    "Back to resources"
                } else {
                    "Topology"
                },
                p,
            )
            .on_press(|s: &mut Workspace| s.show_trace(None)),
        );
    }
    header = header
        .child(label(
            format!("{} resources", count(g.nodes())),
            12.,
            500.,
            p.sub,
        ))
        .child(space())
        .child(
            button("argo-topology-reload", "Refresh", p)
                .disabled(f.argo.poll.is_some())
                .on_press(|s: &mut Workspace| s.poll_application_tree(true)),
        );
    let mut body = fill().gap(6.).child(header);
    if let Some(e) = &g.error {
        body = body.child(label(e, 12., 500., p.orange).help(e.clone()))
    }
    if g.nodes().is_empty() {
        let msg = if !g.loaded {
            if g.trace.is_some() {
                "Loading trace…"
            } else {
                "Building topology…"
            }
        } else if g.error.is_some() {
            "Refresh to retry"
        } else {
            "No resources found"
        };
        return body.child(label(msg, 13., 400., p.sub));
    }
    body.child(scroll(tree(g, g.nodes(), p, "", 0)))
}
