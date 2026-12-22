//! Passive network analysis. Linked resources share the inspector history.
//! Path shortcuts never run a check or an active probe automatically.
use super::*;
use crate::inspection::network::{Shortcut, reference as network_ref};
use inventory::num;

fn note(content: &str, ink: Color) -> El {
    text(content.to_owned())
        .font(TextStyle::new(12., 400.).lh(18.))
        .color(ink)
        .w_full()
        .wrap()
}
fn strings(v: &Value, key: &str, sep: &str) -> String {
    list(v, key)
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(sep)
}
fn object_link(id: String, obj: &Value, p: P) -> El {
    match network_ref(obj) {
        Some(link) => follow(&id, link, p),
        None => label(val(obj, "name"), 12., 400., p.dim),
    }
}
fn shortcut(id: &str, title: &str, to: Shortcut, p: P) -> El {
    area(id, title, p)
        .h(28.)
        .px(10.)
        .fill(p.ctrl)
        .radius(6.)
        .child(label(title, 12., 500., p.blue))
        .on_press(move |s: &mut Workspace| s.network_shortcut(to))
}
fn rules(rows: &[Value], dir: &str, show_policy: bool, p: P) -> El {
    let mut body = col().w_full().gap(2.).radius(7.).fill(p.ctrl).px(8.).py(6.);
    for (n, item) in rows.iter().enumerate() {
        let rule = &item["rule"];
        let mut title = row().center_y().gap(5.);
        if show_policy {
            title = title.child(object_link(
                format!("net-rule-{dir}-{n}"),
                &rule["policy"],
                p,
            ));
        }
        let prefix = if dir == "ingress" { "from" } else { "to" };
        let mut message = format!(
            "{prefix} {} on {}",
            strings(item, "peers", " or "),
            strings(item, "ports", ", ")
        );
        if let Some(matches) = item["matches"].as_u64() {
            let unit = if matches == 1 {
                "workload"
            } else {
                "workloads"
            };
            message.push_str(&format!(" · {matches} {unit} match"));
        }
        body = body.child(
            col()
                .w_full()
                .gap(2.)
                .child(title.child(label(
                    format!("rule {}", num(rule, "index")),
                    12.,
                    500.,
                    p.sub,
                )))
                .child(note(&message, p.sub)),
        );
    }
    body
}

fn direction(view: &Value, title: &str, dir: &str, p: P) -> El {
    let rows = list(view, "rules");
    let isolated = view["isolated"] == true;
    let color = if !isolated {
        p.green
    } else if rows.is_empty() {
        p.red
    } else {
        p.orange
    };
    let mut content = col()
        .w_full()
        .gap(4.)
        .child(
            row()
                .center_y()
                .gap(6.)
                .child(dot(7., color))
                .child(label(title, 12.5, 600., p.fg)),
        )
        .child(note(val(view, "summary"), p.sub));
    if !rows.is_empty() {
        content = content.child(rules(rows, dir, true, p))
    }
    let peers = list(view, "peers");
    if isolated && !peers.is_empty() {
        for (n, peer) in peers.iter().take(30).enumerate() {
            let w = &peer["workload"];
            content = content.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(3.)
                    .child(label(format!("{}/", val(w, "namespace")), 11., 400., p.dim).max_w(100.))
                    .child(object_link(format!("net-peer-{dir}-{n}"), w, p))
                    .child(label(strings(peer, "ports", ", "), 11., 400., p.sub)),
            );
        }
        if peers.len() > 30 || view["peersTruncated"] == true {
            content = content.child(note("and more", p.dim))
        }
    }
    let addresses = strings(view, "externalCidrs", "; ");
    if !addresses.is_empty() {
        content = content.child(note(&format!("Addresses: {addresses}"), p.sub))
    }
    content
}

fn resource_body(mut body: El, data: &Value, kind: &str, p: P) -> El {
    for (n, svc) in list(data, "services").iter().enumerate() {
        let mut group = col().w_full().gap(2.);
        if kind != "Service" {
            group = group.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(4.)
                    .child(label("Exposed by", 12.5, 600., p.fg))
                    .child(object_link(format!("net-service-{n}"), &svc["service"], p))
                    .child(label(val(svc, "type"), 11., 400., p.dim)),
            );
        }
        for port in list(svc, "ports") {
            let name = val(port, "name");
            let mut mapping = format!("{}/{}", num(port, "port"), val(port, "protocol"));
            if !name.is_empty() {
                mapping.push_str(&format!(" ({name})"))
            }
            let target = val(port, "targetPort");
            mapping.push_str(&format!(" → {target}"));
            let resolved = num(port, "resolvedPort");
            if resolved > 0 && resolved.to_string() != target {
                mapping.push_str(&format!(" = {resolved}"))
            }
            let color = if port["exposed"] == true {
                p.green
            } else if resolved > 0 {
                p.orange
            } else {
                p.red
            };
            let ready = format!(
                "{}/{} ready",
                num(port, "readyEndpoints"),
                num(port, "totalEndpoints")
            );
            group = group
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.)
                        .child(dot(7., color))
                        .child(mono(&mapping, 11.5, 400., p.fg).help(mapping.clone()))
                        .child(label(ready, 12., 400., p.sub)),
                )
                .child(note(val(port, "detail"), p.sub));
        }
        body = body.child(group);
    }
    body = body
        .child(direction(
            &data["ingress"],
            "What can reach it",
            "ingress",
            p,
        ))
        .child(direction(&data["egress"], "What it can reach", "egress", p));
    if kind != "Service" {
        body = body.child(shortcut(
            "net-path-from",
            "Check a path from here",
            Shortcut::Source,
            p,
        ))
    }
    body.child(shortcut(
        "net-path-to",
        "Check a path to here",
        Shortcut::Destination,
        p,
    ))
}

fn policy_body(mut body: El, data: &Value, p: P) -> El {
    for (n, message) in list(data, "summary")
        .iter()
        .filter_map(Value::as_str)
        .enumerate()
    {
        body = body.child(note(message, if n == 0 { p.fg } else { p.sub }));
    }
    let selected = list(data, "selectedWorkloads");
    let mut workloads = col().w_full().gap(3.).child(label(
        format!("Selected workloads ({})", selected.len()),
        12.,
        500.,
        p.fg,
    ));
    if selected.is_empty() {
        workloads = workloads.child(note(
            &format!(
                "No running pods match the selector {}.",
                val(data, "selector")
            ),
            p.dim,
        ))
    }
    for (n, obj) in selected.iter().take(40).enumerate() {
        workloads = workloads.child(
            row()
                .w_full()
                .center_y()
                .gap(5.)
                .child(label(val(obj, "kind"), 11., 400., p.dim))
                .child(object_link(format!("net-selected-{n}"), obj, p)),
        );
    }
    body = body.child(workloads);
    for (kind, dir) in [("Ingress", "ingress"), ("Egress", "egress")] {
        if list(data, "policyTypes").iter().any(|t| t == kind) {
            let rows = list(data, dir);
            let block = if rows.is_empty() {
                note(&format!("Nothing: denies all {dir}."), p.dim)
            } else {
                rules(rows, dir, false, p)
            };
            body = body.child(
                col()
                    .w_full()
                    .gap(4.)
                    .child(label(format!("{kind} allowed"), 12., 500., p.fg))
                    .child(block),
            );
        }
    }
    body.child(shortcut(
        "net-coverage",
        "Namespace coverage",
        Shortcut::Coverage,
        p,
    ))
}

pub(super) fn content(s: &Workspace, kind: &str, p: P) -> El {
    let mut body = col().w_full().gap(10.).py(4.);
    match s.network_inspector_data() {
        Some(Ok(data)) => {
            for message in list(data, "warnings").iter().filter_map(Value::as_str) {
                body = body.child(note(message, p.orange));
            }
            if kind == "NetworkPolicy" {
                policy_body(body, data, p)
            } else {
                resource_body(body, data, kind, p)
            }
        }
        Some(Err(message)) => body.child(note(message, p.red)).child(
            area("net-inspect-retry", "Retry", p)
                .h(28.)
                .px(8.)
                .child(label("Retry", 12., 500., p.blue))
                .on_press(|s: &mut Workspace| s.refresh_network_inspector()),
        ),
        None => body.child(note("Analysing policies…", p.dim)),
    }
}

pub(super) fn card(s: &Workspace, kind: &str, p: P) -> El {
    let mut out = col()
        .w_full()
        .child(section(s, "network", "Network", &i::NETWORK, p));
    if s.section_open("network") {
        out = out.child(content(s, kind, p))
    }
    out.child(el().h(14.)).child(hline(p))
}

#[cfg(test)]
#[path = "inspector_network_tests.rs"]
mod tests;
