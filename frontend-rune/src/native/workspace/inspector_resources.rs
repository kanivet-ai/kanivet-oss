//! Read-only resource detail sections. Data for each view stays bound to
//! a verified inspector identity. Nested links reuse inspection history.
use super::*;
use crate::inspection::reads::{ConfigRef, config_refs};
use inventory::num;

fn end(body: El, p: P) -> El {
    body.child(el().h(14.)).child(hline(p))
}

fn dynamic_header(s: &Workspace, id: String, title: &str, initial: bool, p: P) -> (El, bool) {
    let open = initial ^ s.grid.inspection.reads.toggled.contains(&id);
    let button = area(id.clone(), title, p)
        .h(28.)
        .w_full()
        .gap(6.)
        .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 12., p.dim))
        .child(label(title, 12., 500., p.fg).help(title.to_owned()))
        .on_press(move |s: &mut Workspace| {
            s.grid.inspection.reads.toggle(&id);
        });
    (button, open)
}

pub(super) fn skeleton(s: &Workspace, ns: &str, uid: &str, p: P) -> El {
    let mut body = col().key("detail-skeleton").w_full();
    for (key, title, fields) in [
        (
            "metadata",
            "Metadata",
            &[
                ("Namespace", ns, 70.),
                ("Created", "", 90.),
                ("UID", uid, 200.),
            ][..],
        ),
        ("status", "Status", &[("Phase", "", 60.)][..]),
        (
            "conditions",
            "Conditions",
            &[("", "", 80.), ("", "", 100.), ("", "", 70.)][..],
        ),
    ] {
        body = body.child(section(s, key, title, &i::INFO, p));
        if s.section_open(key) {
            let mut card = group_for(p);
            for (ix, &(name, value, width)) in fields.iter().enumerate() {
                if ix > 0 {
                    card = card.child(line(p));
                }
                if !value.is_empty() {
                    card = card.child(prop(name, value, p.sub, p));
                    continue;
                }
                let bar = |w| el().w(w).h(10.).radius(4.).fill(p.ctrl);
                card = card.child(
                    row()
                        .h(33.)
                        .w_full()
                        .px(14.)
                        .center_y()
                        .gap(12.)
                        .child(if name.is_empty() {
                            bar(width)
                        } else {
                            label(name, 12.5, 400., p.sub)
                        })
                        .child(space())
                        .child(bar(if name.is_empty() { 50. } else { width })),
                );
            }
            body = body.child(card);
        }
        body = end(body, p);
    }
    body
}

fn target_link(target: &Value, ns: &str) -> Option<Link> {
    let mut reference = target.clone();
    if val(&reference, "apiVersion").is_empty() {
        reference["apiVersion"] = "v1".into();
    }
    let kind = val(&reference, "kind");
    let namespace = if kind == "Node" || kind == "Namespace" {
        ""
    } else {
        reference["namespace"]
            .as_str()
            .filter(|x| !x.is_empty())
            .unwrap_or(ns)
    };
    Link::owner(&reference, namespace)
}

fn endpoints(s: &Workspace, v: &Value, item: Option<&Item>, p: P) -> El {
    let m = &v["metadata"];
    let ns = val(m, "namespace");
    let subsets = list(v, "subsets");
    let mut body = col()
        .w_full()
        .child(section(s, "endpoint-summary", "Summary", &i::ENDPOINT, p));
    if s.section_open("endpoint-summary") {
        let count = |field| {
            subsets
                .iter()
                .map(|subset| list(subset, field).len())
                .sum::<usize>()
        };
        let service = Link::core("Service", val(m, "name"), ns);
        let mut card = group_for(p)
            .child(if service.valid() {
                reference("Service", "endpoint-service", service, p)
            } else {
                prop("Service", val(m, "name"), p.sub, p)
            })
            .child(line(p))
            .child(prop("Ready", &count("addresses").to_string(), p.green, p));
        let waiting = count("notReadyAddresses");
        if waiting > 0 {
            card = card
                .child(line(p))
                .child(prop("Not Ready", &waiting.to_string(), p.orange, p));
        }
        body = body.child(card.child(line(p)).child(prop(
            "Subsets",
            &subsets.len().to_string(),
            p.sub,
            p,
        )));
    }
    body = end(body, p).child(metadata(s, v, item, p));
    for (i, subset) in subsets.iter().enumerate() {
        let total = list(subset, "addresses").len() + list(subset, "notReadyAddresses").len();
        let (header, open) = dynamic_header(
            s,
            format!("endpoint-subset-{i}"),
            &format!("Subset {}", i + 1),
            i == 0,
            p,
        );
        body = body.child(header.child(label(total.to_string(), 11., 500., p.dim)));
        if !open {
            continue;
        }
        let mut card = group_for(p).py(7.);
        for port in list(subset, "ports") {
            let name = format!(
                "{} {} {}",
                val(port, "name"),
                num(port, "port"),
                val(port, "protocol")
            );
            card = card.child(
                row()
                    .w_full()
                    .h(25.)
                    .px(10.)
                    .center_y()
                    .child(token(name.trim(), p.blue)),
            );
        }
        for (src, title, ink) in [
            ("addresses", "Ready", p.green),
            ("notReadyAddresses", "Not Ready", p.orange),
        ] {
            let entries = list(subset, src);
            if entries.is_empty() {
                continue;
            }
            card = card.child(
                label(format!("{title} ({})", entries.len()), 11., 600., ink)
                    .px(12.)
                    .py(5.),
            );
            for (j, a) in entries.iter().enumerate() {
                let t = &a["targetRef"];
                let mut r = row()
                    .w_full()
                    .px(12.)
                    .gap(6.)
                    .h(27.)
                    .center_y()
                    .child(mono(val(a, "ip"), 12., 400., p.fg).help(val(a, "ip").to_owned()))
                    .child(space());
                if src == "addresses"
                    && t.is_object()
                    && let Some(link) = target_link(t, ns)
                {
                    r = r.child(follow(&format!("endpoint-target-{i}-{j}"), link, p));
                } else {
                    r = r.child(label(val(t, "name"), 12., 400., p.sub));
                }
                card = card.child(r);
            }
        }
        body = body.child(card);
    }
    if subsets.is_empty() {
        body
    } else {
        end(body, p)
    }
}

fn bytes(n: u64) -> String {
    let mut v = n as f64;
    let mut units = ["Bytes", "KB", "MB", "GB", "TB"].into_iter();
    let mut unit = units.next().unwrap();
    while v >= 1024. {
        let Some(next) = units.next() else {
            break;
        };
        unit = next;
        v /= 1024.;
    }
    format!("{} {unit}", (v * 100.).round() / 100.)
}

fn filter(s: &Workspace, key: &str, hint: &str, p: P) -> El {
    search(
        field(&s.grid.inspection.reads.query, key, hint, p, 26.)
            .on_edit(|s: &mut Workspace| &mut s.grid.inspection.reads.query),
        p,
        26.,
    )
    .w_full()
}

fn secret(s: &Workspace, v: &Value, item: Option<&Item>, p: P) -> El {
    let (kind, desc) = match val(v, "type") {
        "" | "Opaque" => ("Opaque", "Arbitrary data"),
        "kubernetes.io/service-account-token" => ("SA Token", "Service account token"),
        "kubernetes.io/dockercfg" => ("Docker", "Docker config"),
        "kubernetes.io/dockerconfigjson" => ("Docker JSON", "Docker config.json"),
        "kubernetes.io/basic-auth" => ("Basic Auth", "Basic auth credentials"),
        "kubernetes.io/ssh-auth" => ("SSH Auth", "SSH credentials"),
        "kubernetes.io/tls" => ("TLS", "TLS certificate/key"),
        "bootstrap.kubernetes.io/token" => ("Bootstrap", "Bootstrap token"),
        custom => (custom.rsplit('/').next().unwrap_or(custom), "Custom type"),
    };
    let keys = list(v, "secretKeys");
    let mut body = col()
        .w_full()
        .child(section(s, "secret-info", "Secret Info", &i::LOCK, p));
    if s.section_open("secret-info") {
        let total = keys.iter().map(|x| num(x, "size")).sum();
        body = body.child(
            group_for(p)
                .child(prop("Type", &format!("{kind} · {desc}"), p.sub, p))
                .child(line(p))
                .child(prop("Keys", &keys.len().to_string(), p.sub, p))
                .child(line(p))
                .child(prop("Total Size", &bytes(total), p.sub, p)),
        );
    }
    body = end(body, p).child(metadata(s, v, item, p));
    if keys.is_empty() {
        return body;
    }
    body = body.child(section(s, "secret-data", "Data", &i::LOCK, p).child(label(
        keys.len().to_string(),
        11.,
        500.,
        p.dim,
    )));
    if s.section_open("secret-data") {
        body = body
            .child(filter(s, "secret-search", "Filter secrets...", p))
            .child(el().h(7.));
        let q = s.grid.inspection.reads.query.text.to_lowercase();
        let mut found = false;
        for entry in keys
            .iter()
            .filter(|x| val(x, "key").to_lowercase().contains(&q))
        {
            found = true;
            body = body
                .child(
                    group_for(p)
                        .child(prop(
                            val(entry, "key"),
                            &bytes(num(entry, "size")),
                            p.sub,
                            p,
                        ))
                        .child(line(p))
                        .child(mono("••••••••", 12., 400., p.dim).px(14.).py(8.)),
                )
                .child(el().h(7.));
        }
        if !found {
            body = body.child(paragraph("No matching secrets", p.sub));
        }
    }
    end(body, p)
}

fn schema_property(s: &Workspace, parent: &Value, name: &str, id: &str, depth: usize, p: P) -> El {
    let property = &parent["properties"][name];
    let (mut heading, expanded) = dynamic_header(
        s,
        format!("crd-property-{id}"),
        name,
        depth == 0 && name == "spec",
        p,
    );
    let typ = property["type"]
        .as_str()
        .unwrap_or(if property["properties"].is_object() {
            "object"
        } else {
            ""
        });
    heading = heading.child(space()).child(label(typ, 11., 500., p.sub));
    if list(parent, "required").iter().any(|k| k == name) {
        heading = heading.child(token("required", p.orange));
    }
    let mut body = col()
        .w_full()
        .pl((depth.min(5) as f32) * 8. + 8.)
        .pr(8.)
        .child(heading);
    if !expanded {
        return body;
    }
    if let Some(desc) = property["description"].as_str() {
        body = body.child(paragraph(desc, p.sub));
    }
    let choices = list(property, "enum");
    if !choices.is_empty() {
        let text = choices
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| x.to_string())
            })
            .collect::<Vec<_>>()
            .join(", ");
        body = body.child(paragraph(&format!("enum: {text}"), p.sub));
    }
    let mut result = col().w_full().child(body);
    for (group, mark) in [(property, ""), (&property["items"], "[]")] {
        if mark == "[]" && (group["properties"].is_object() || group["type"].is_string()) {
            result = result.child(paragraph("items", p.sub));
            if !group["properties"].is_object() {
                result = result.child(paragraph(val(group, "type"), p.fg));
            }
        }
        if let Some(props) = group["properties"].as_object() {
            for field in props.keys() {
                let escaped = field
                    .replace('~', "~0")
                    .replace('/', "~1")
                    .replace('[', "~2")
                    .replace(']', "~3");
                result = result.child(schema_property(
                    s,
                    group,
                    field,
                    &format!("{id}{mark}/{escaped}"),
                    depth + 1,
                    p,
                ));
            }
        }
    }
    result
}

fn crd(s: &Workspace, v: &Value, p: P) -> El {
    let spec = &v["spec"];
    let names = &spec["names"];
    let versions = list(spec, "versions");
    let storage = versions
        .iter()
        .find(|ver| ver["storage"] == true)
        .or(versions.first())
        .unwrap_or(&Value::Null);
    let mut definition = group_for(p)
        .child(prop("Kind", val(names, "kind"), p.fg, p))
        .child(line(p))
        .child(prop("Group", val(spec, "group"), p.fg, p))
        .child(line(p))
        .child(prop("Scope", val(spec, "scope"), p.fg, p));
    let short = list(names, "shortNames")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if !short.is_empty() {
        definition = definition
            .child(line(p))
            .child(prop("Short names", &short, p.fg, p));
    }
    if !versions.is_empty() {
        let summary = versions
            .iter()
            .map(|v| {
                format!(
                    "{}{}",
                    val(v, "name"),
                    if v["storage"] == true {
                        " (storage)"
                    } else {
                        ""
                    }
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        definition = definition
            .child(line(p))
            .child(prop("Versions", &summary, p.fg, p));
    }
    let title = storage["name"]
        .as_str()
        .map(|name| format!("Schema ({name})"))
        .unwrap_or_else(|| "Schema".into());
    let schema = &storage["schema"]["openAPIV3Schema"];
    let mut props = group_for(p);
    if schema["properties"].is_object() {
        for name in ["spec", "status"] {
            if schema["properties"][name].is_object() {
                props = props.child(schema_property(s, schema, name, name, 0, p));
            }
        }
    } else {
        props = props.child(paragraph("No schema available", p.sub));
    }
    col()
        .w_full()
        .gap(7.)
        .child(label("Definition", 12., 600., p.sub))
        .child(definition)
        .child(el().h(5.))
        .child(label(title, 12., 600., p.sub))
        .child(props)
}

fn config_language(key: &str, content: &str) -> &'static str {
    match key
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "xml" => "xml",
        "html" => "html",
        "js" => "javascript",
        "ts" => "typescript",
        "sh" | "bash" => "shell",
        "py" => "python",
        "sql" => "sql",
        "ini" | "conf" | "config" => "ini",
        "properties" => "properties",
        _ if serde_json::from_str::<Value>(content).is_ok() => "json",
        _ if content.lines().any(|line| {
            line.split_once(": ").is_some_and(|(key, _)| {
                !key.is_empty() && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            })
        }) =>
        {
            "yaml"
        }
        _ => "plaintext",
    }
}

fn config_detail(s: &Workspace, v: &Value, item: Option<&Item>, p: P) -> El {
    use base64::prelude::*;
    let data = v["data"].as_object();
    let binary = v["binaryData"].as_object();
    let total = data.map_or(0, |x| x.len()) + binary.map_or(0, |x| x.len());
    let mut body = col().w_full().child(section(
        s,
        "config-summary",
        "Summary",
        &i::ROW_CONFIGMAPS,
        p,
    ));
    if s.section_open("config-summary") {
        let mut card = group_for(p).child(prop("Keys", &total.to_string(), p.sub, p));
        let mut size = 0;
        for (src, title, is_binary) in [(data, "Data Keys", false), (binary, "Binary Keys", true)] {
            let Some(values) = src.filter(|x| !x.is_empty()) else {
                continue;
            };
            card = card
                .child(line(p))
                .child(prop(title, &values.len().to_string(), p.sub, p));
            for value in values.values().filter_map(Value::as_str) {
                size += if is_binary {
                    value.trim_end_matches('=').len() * 3 / 4
                } else {
                    value.len()
                };
            }
        }
        card = card
            .child(line(p))
            .child(prop("Total Size", &bytes(size as u64), p.sub, p));
        if v["immutable"] == true {
            card = card
                .child(line(p))
                .child(prop("Immutable", "Yes", p.orange, p));
        }
        body = body.child(card);
    }
    body = end(body, p).child(metadata(s, v, item, p));
    if total == 0 {
        return body;
    }
    body = body.child(
        section(s, "config-data", "Data", &i::ROW_CONFIGMAPS, p).child(label(
            total.to_string(),
            11.,
            500.,
            p.dim,
        )),
    );
    if !s.section_open("config-data") {
        return end(body, p);
    }
    body = body
        .child(filter(s, "config-search", "Filter by key or value...", p))
        .child(el().h(7.));
    let r = &s.grid.inspection.reads;
    let q = r.query.text.to_lowercase();
    let mut found = false;
    for (is_binary, entries) in [(false, data), (true, binary)] {
        for (key, raw) in entries.into_iter().flatten() {
            let Some(raw) = raw.as_str() else {
                continue;
            };
            let decoded: String;
            let value = if is_binary {
                decoded = BASE64_STANDARD
                    .decode(raw)
                    .map(|v| v.into_iter().map(char::from).collect())
                    .unwrap_or_else(|_| "<Invalid Base64>".into());
                decoded.as_str()
            } else {
                raw
            };
            if !q.is_empty()
                && !key.to_lowercase().contains(&q)
                && !value.to_lowercase().contains(&q)
            {
                continue;
            }
            found = true;
            let lines = value.split('\n').count();
            let id = format!("config-expand-{key}");
            let expanded = r.toggled.contains(&id);
            let mut title = row()
                .w_full()
                .gap(5.)
                .px(10.)
                .center_y()
                .h(28.)
                .child(mono(key, 12., 600., p.fg).help(key.clone()))
                .child(token(
                    if is_binary {
                        "binary"
                    } else {
                        config_language(key, value)
                    },
                    p.sub,
                ))
                .child(space());
            if lines > 5 {
                let text = if expanded { "Collapse" } else { "Expand" };
                title = title.child(
                    area(id.clone(), text, p)
                        .h(25.)
                        .child(label(text, 11., 500., p.blue))
                        .on_press(move |s: &mut Workspace| {
                            s.grid.inspection.reads.toggle(&id);
                        }),
                );
            }
            title = title.child(copy(format!("config-copy-{key}"), "Copy value", value, p));
            let preview = col()
                .key(format!("config-preview-{key}"))
                .w_full()
                .fill(p.bg)
                .h(if lines > 5 && !expanded {
                    150.
                } else {
                    (lines as f32 * 19. + 20.).min(600.)
                })
                .scroll(ScrollSpec::default())
                .child(
                    text(value.to_owned())
                        .w_full()
                        .padding(10.)
                        .wrap()
                        .font(TextStyle::new(12., 400.).mono().lh(19.))
                        .color(p.fg),
                );
            body = body
                .child(
                    group_for(p)
                        .child(title)
                        .child(
                            label(
                                format!("{} · {lines} lines", bytes(value.len() as u64)),
                                11.,
                                400.,
                                p.sub,
                            )
                            .px(10.)
                            .h(19.),
                        )
                        .child(line(p))
                        .child(preview),
                )
                .child(el().h(7.));
        }
    }
    if !found {
        body = body.child(paragraph("No matching keys found", p.sub));
    }
    end(body, p)
}

fn config_content(v: &Value, name: &str, referenced: &ConfigRef, p: P) -> El {
    let mut card = group_for(p);
    let mut found = false;
    let text = v["data"].as_object();
    let binary = list(v, "binaryKeys")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    for (j, (key, value)) in text.into_iter().flatten().enumerate() {
        let Some(value) = value.as_str() else {
            continue;
        };
        if found {
            card = card.child(line(p));
        }
        found = true;
        let mut header = row()
            .w_full()
            .gap(5.)
            .h(26.)
            .px(12.)
            .center_y()
            .child(mono(key, 12., 500., p.fg).help(key.clone()));
        if referenced.keys.contains(key) {
            header = header.child(token("referenced", p.blue));
        }
        {
            header = header.child(space()).child(copy(
                format!("config-copy-{name}-{j}"),
                "Copy value",
                value,
                p,
            ));
        }
        card = card.child(header).child(paragraph(value, p.fg));
    }
    for key in &binary {
        if found {
            card = card.child(line(p));
        }
        found = true;
        card = card.child(prop(key, "binary", p.sub, p));
    }
    {
        for key in &referenced.keys {
            if text.is_some_and(|m| m.contains_key(key)) || binary.contains(&key.as_str()) {
                continue;
            }
            if found {
                card = card.child(line(p));
            }
            found = true;
            card = card.child(prop(key, "missing key", p.red, p));
        }
    }
    if !found {
        card = card.child(paragraph("No data", p.sub));
    }
    card
}

pub(super) fn pod_maps(s: &Workspace, v: &Value, p: P) -> El {
    let refs = config_refs(&v["spec"]);
    if refs.is_empty() {
        return el();
    }
    let mut body = col().w_full().child(
        section(s, "pod-configmaps", "ConfigMaps", &i::ROW_CONFIGMAPS, p).child(label(
            refs.len().to_string(),
            11.,
            500.,
            p.dim,
        )),
    );
    if s.section_open("pod-configmaps") {
        let r = &s.grid.inspection.reads;
        for (name, reference) in refs {
            let mut card = group_for(p).py(6.);
            let id = format!("config:{name}");
            let open = r.toggled.contains(&id);
            let mut head = row().w_full().px(10.).center_y().gap(6.);
            let link = Link::core("ConfigMap", &name, val(&v["metadata"], "namespace"));
            let target = name.clone();
            let mut toggle = area(format!("inspect-config-{name}"), &name, p)
                .w(0.)
                .grow(1.)
                .h(28.)
                .gap(5.)
                .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 12., p.dim))
                .child(label(&name, 12.5, 500., p.fg).help(name.clone()));
            if reference.optional {
                toggle = toggle.child(token("optional", p.sub));
            }
            if link.valid() {
                head = head
                    .child(toggle.on_press(move |s: &mut Workspace| s.toggle_config_ref(&target)))
                    .child(
                        tool(
                            &format!("open-config-{name}"),
                            &format!("Open ConfigMap {name}"),
                            &i::RIGHT,
                            p,
                        )
                        .on_press(move |s: &mut Workspace| s.follow_link(link.clone(), false)),
                    );
            } else {
                head = head.child(toggle.disabled(true));
            }
            card = card.child(head);
            for (container, usage) in &reference.usages {
                let label = if container.is_empty() {
                    usage.clone()
                } else {
                    format!("{container}  {usage}")
                };
                card = card.child(paragraph(&label, p.sub));
            }
            if open {
                card = card.child(line(p)).child(match r.config.get(&name) {
                    None => paragraph("Loading…", p.sub),
                    Some(Err(e)) if e.to_lowercase().contains("not found") || e.contains("404") => {
                        if reference.optional {
                            paragraph("ConfigMap not found (optional)", p.sub)
                        } else {
                            paragraph(
                                "ConfigMap not found — the pod cannot start until it exists",
                                p.red,
                            )
                        }
                    }
                    Some(Err(e)) => paragraph(&format!("Failed to load: {e}"), p.red),
                    Some(Ok(v)) => config_content(v, &name, &reference, p),
                });
            }
            body = body.child(card).child(el().h(6.));
        }
    }
    end(body, p)
}

const SORTS: [&str; 6] = ["Name", "Status", "CPU", "Memory", "Restarts", "Newest"];
fn healthy(pod: &Value) -> bool {
    matches!(val(pod, "status"), "Running" | "Succeeded" | "Completed")
        && pod["terminating"] != true
        && (pod["finished"] == true || num(pod, "ready") == num(pod, "containers"))
}
fn filtered<'a>(
    pods: &'a [Value],
    query: &str,
    sort: usize,
    hide_finished: bool,
) -> Vec<&'a Value> {
    let query = query.to_lowercase();
    let mut out = pods
        .iter()
        .filter(|x| {
            if hide_finished && x["finished"] == true {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            let hay = ["namespace", "name", "ownerKind", "ownerName", "status"]
                .map(|k| val(x, k))
                .join(" ")
                .to_lowercase();
            query.split_whitespace().all(|word| hay.contains(word))
        })
        .collect::<Vec<_>>();
    let usage = |v: &Value, key: &str, requested: &str| {
        v[key].as_u64().unwrap_or_else(|| num(v, requested))
    };
    out.sort_by(|a, b| {
        let by_name = || {
            val(a, "namespace")
                .cmp(val(b, "namespace"))
                .then_with(|| val(a, "name").cmp(val(b, "name")))
        };
        match sort {
            1 => healthy(a)
                .cmp(&healthy(b))
                .then_with(|| val(a, "status").cmp(val(b, "status"))),
            2 => usage(b, "cpuUsage", "cpuRequests").cmp(&usage(a, "cpuUsage", "cpuRequests")),
            3 => usage(b, "memoryUsage", "memoryRequests").cmp(&usage(
                a,
                "memoryUsage",
                "memoryRequests",
            )),
            4 => num(b, "restarts").cmp(&num(a, "restarts")),
            5 => inventory::timestamp(val(b, "createdAt"))
                .cmp(&inventory::timestamp(val(a, "createdAt"))),
            _ => std::cmp::Ordering::Equal,
        }
        .then_with(by_name)
    });
    out
}

fn usage_text(n: u64, cpu: bool) -> String {
    if n == 0 {
        return String::from("0");
    }
    if cpu {
        if n < 1000 {
            return format!("{n}m");
        }
        return ((n as f64 / 10.).round() / 100.).to_string();
    }
    let mib = n as f64 / 1_048_576.;
    if mib >= 1024. {
        return format!("{}Gi", (mib * 10. / 1024.).round() / 10.);
    }
    let precision = if mib < 10. { 10. } else { 1. };
    format!("{}Mi", (mib * precision).round() / precision)
}

fn pod_usage(v: &Value, cpu: bool, p: P) -> El {
    let (name, used, wanted, limit) = if cpu {
        ("CPU", "cpuUsage", "cpuRequests", "cpuLimits")
    } else {
        ("Mem", "memoryUsage", "memoryRequests", "memoryLimits")
    };
    let usage = v[used].as_u64();
    let request = usage_text(num(v, wanted), cpu);
    let limit = num(v, limit);
    let hot = limit > 0 && usage.is_some_and(|u| u as f64 >= limit as f64 * 0.9);
    let actual = usage
        .map(|u| usage_text(u, cpu))
        .unwrap_or_else(|| "–".into());
    let bound = if limit == 0 {
        "no limit".to_owned()
    } else {
        format!("limits {}", usage_text(limit, cpu))
    };
    label(
        format!("{name}  {actual} / {request}"),
        11.,
        500.,
        if hot { p.orange } else { p.sub },
    )
    .help(format!("using {actual} · requests {request} · {bound}"))
}

fn pod_row(s: &Workspace, v: &Value, n: usize, p: P) -> El {
    let ns = val(v, "namespace");
    let name = val(v, "name");
    let pod = Link::core("Pod", name, ns);
    let mut title = row().w_full().h(25.).gap(5.).center_y();
    if pod.valid() {
        title = title.child(follow(&format!("node-pod-{n}"), pod, p));
    } else {
        title = title.child(label(name, 12., 500., p.fg));
    }
    title = title.child(space()).child(label(
        val(v, "status"),
        11.5,
        500.,
        if healthy(v) { p.green } else { p.orange },
    ));
    let mut context = row()
        .w_full()
        .h(24.)
        .gap(5.)
        .center_y()
        .child(label(ns, 11.5, 400., p.sub));
    let owner = val(v, "ownerName");
    let kind = val(v, "ownerKind");
    if !owner.is_empty() && !kind.is_empty() {
        context = context.child(label("·", 11., 400., p.dim));
        let api = v["ownerApiVersion"]
            .as_str()
            .filter(|x| !x.is_empty())
            .unwrap_or(match kind {
                "Job" | "CronJob" => "batch/v1",
                "ReplicaSet" | "Deployment" | "StatefulSet" | "DaemonSet" => "apps/v1",
                _ => "v1",
            });
        let link = Link {
            api: api.into(),
            ..Link::core(kind, owner, if kind == "Node" { "" } else { ns })
        };
        let title = format!("{kind}/{owner}");
        if link.valid() {
            context = context.child(
                area(format!("node-owner-{n}"), &title, p)
                    .h(24.)
                    .shrink()
                    .child(label(&title, 11.5, 400., p.blue).help(title.clone()))
                    .on_press(move |s: &mut Workspace| s.follow_link(link.clone(), false)),
            );
        } else {
            context = context.child(label(title, 11.5, 400., p.sub));
        }
    }
    let created = val(v, "createdAt");
    let ready = num(v, "ready");
    let containers = num(v, "containers");
    let restarts = num(v, "restarts");
    group_for(p)
        .px(10.)
        .py(5.)
        .child(title)
        .child(context)
        .child(
            row()
                .w_full()
                .gap(10.)
                .h(22.)
                .center_y()
                .child(
                    label(
                        format!("{ready}/{containers}"),
                        11.,
                        500.,
                        if v["finished"] != true && ready < containers {
                            p.orange
                        } else {
                            p.sub
                        },
                    )
                    .help("Ready containers"),
                )
                .child(
                    label(
                        format!("↻ {restarts}"),
                        11.,
                        500.,
                        if restarts > 0 { p.orange } else { p.sub },
                    )
                    .help("Restarts"),
                )
                .child(
                    label(
                        fixture::relative_age(s, inventory::timestamp(created)),
                        11.,
                        400.,
                        p.sub,
                    )
                    .help(created.to_owned()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.)
                .h(22.)
                .center_y()
                .child(pod_usage(v, true, p))
                .child(space())
                .child(pod_usage(v, false, p)),
        )
}

fn node_pods(s: &Workspace, p: P) -> El {
    let r = &s.grid.inspection.reads;
    let report = r.pods.as_ref().and_then(|res| res.as_ref().ok());
    let pods = report.map(|v| list(v, "pods")).unwrap_or_default();
    let finished = pods.iter().filter(|v| v["finished"] == true).count();
    let active = pods.len() - finished;
    let mut header = section(s, "node-pods", "Pods", &i::POD, p);
    if report.is_some() {
        header = header.child(label(active.to_string(), 11., 500., p.sub));
    }
    let mut body = col().w_full().gap(5.).child(header);
    if !s.section_open("node-pods") {
        return end(body, p);
    }
    if let Some(error) = &r.pods_error {
        body = body.child(paragraph(error, p.red)).child(
            area("node-retry", "Try again", p)
                .h(25.)
                .px(10.)
                .child(label("Try again", 12., 500., p.blue))
                .on_press(|s: &mut Workspace| s.refresh_node_pods()),
        );
    }
    let Some(report) = report else {
        if r.pods_error.is_none() {
            body = body.child(paragraph("Loading pods…", p.sub));
        }
        return end(body, p);
    };
    if report["stale"] == true {
        let at = val(report, "lastSyncAt");
        let mut msg = String::from("Not live: the cluster's pod watch is failing");
        if !at.is_empty() {
            msg.push_str(&format!(" · pods as of {at}"));
        }
        body = body.child(paragraph(&msg, p.orange));
    }
    let mut counts = vec![format!("{active} running here")];
    let unhealthy = pods
        .iter()
        .filter(|v| v["finished"] != true && !healthy(v))
        .count();
    let terminating = pods.iter().filter(|v| v["terminating"] == true).count();
    for (count, label) in [
        (unhealthy, "not healthy"),
        (terminating, "terminating"),
        (finished, "finished"),
    ] {
        if count > 0 {
            counts.push(format!("{count} {label}"));
        }
    }
    body = body.child(paragraph(
        &counts.join(" · "),
        if unhealthy > 0 { p.orange } else { p.sub },
    ));
    let error = val(report, "usageError");
    if !error.is_empty() {
        body = body.child(label("Usage unavailable", 11.5, 500., p.sub).help(error.to_owned()));
    }
    if pods.is_empty() {
        return end(
            body.child(paragraph("No pods are bound to this node.", p.sub)),
            p,
        );
    }
    let visible = filtered(pods, &r.query.text, r.sort, r.hide_finished);
    body = body.child(filter(
        s,
        "node-pods-search",
        "Filter pods, namespaces, owners…",
        p,
    ));
    let mut bar = row()
        .w_full()
        .h(28.)
        .gap(7.)
        .center_y()
        .child(label(
            format!("{} / {}", visible.len(), pods.len()),
            11.,
            400.,
            p.sub,
        ))
        .child(space())
        .child(
            area("node-sort", "Sort pods", p)
                .h(25.)
                .px(8.)
                .gap(5.)
                .fill(p.ctrl)
                .child(label(SORTS[r.sort], 11.5, 500., p.fg))
                .child(pic(&i::DOWN, 12., p.sub))
                .on_press(|s: &mut Workspace| {
                    s.grid.inspection.reads.sort_open = !s.grid.inspection.reads.sort_open
                }),
        );
    if finished > 0 {
        bar = bar.child(
            area("node-finished", "Finished", p)
                .h(25.)
                .gap(5.)
                .child(
                    el().size(13., 13.)
                        .radius(3.)
                        .center()
                        .fill(if r.hide_finished { p.ctrl } else { p.blue })
                        .child(label(
                            if r.hide_finished { "" } else { "✓" },
                            10.,
                            500.,
                            WHITE,
                        )),
                )
                .child(label("Finished", 11.5, 400., p.sub))
                .on_press(|s: &mut Workspace| {
                    s.grid.inspection.reads.hide_finished = !s.grid.inspection.reads.hide_finished
                }),
        );
    }
    body = body.child(bar);
    if r.sort_open {
        let mut choices = group_for(p);
        for (i, title) in SORTS.iter().enumerate() {
            choices = choices.child(
                area(format!("node-sort-{i}"), title, p)
                    .px(10.)
                    .h(24.)
                    .w_full()
                    .child(label(
                        *title,
                        12.,
                        500.,
                        if i == r.sort { p.blue } else { p.fg },
                    ))
                    .on_press(move |s: &mut Workspace| {
                        let r = &mut s.grid.inspection.reads;
                        r.sort = i;
                        r.sort_open = false;
                    }),
            );
        }
        body = body.child(choices);
    }
    if visible.is_empty() {
        body = body.child(paragraph("No pods match.", p.sub));
    }
    for (i, pod) in visible.iter().enumerate() {
        body = body.child(pod_row(s, pod, i, p));
    }
    end(body, p)
}

fn node(s: &Workspace, v: &Value, item: Option<&Item>, p: P) -> El {
    let status = &v["status"];
    let mut body = col()
        .w_full()
        .child(inspector_charts::card(s, v, p))
        .child(metadata(s, v, item, p))
        .child(node_pods(s, p));
    for (key, title, fields) in [
        ("status", "Status", status),
        ("info", "System info", &status["nodeInfo"]),
        ("capacity", "Capacity", &status["capacity"]),
        ("allocatable", "Allocatable", &status["allocatable"]),
        ("spec", "Specification", &v["spec"]),
    ] {
        let Some(values) = fields.as_object() else {
            continue;
        };
        let mut card = group_for(p);
        let mut empty = true;
        for (name, value) in values {
            if !(value.is_boolean() || value.is_number() || value.is_string()) {
                continue;
            }
            if !empty {
                card = card.child(line(p));
            }
            let text = value
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string());
            card = card.child(prop(name, &text, p.sub, p));
            empty = false;
        }
        if !empty {
            body = body.child(section(s, key, title, &i::INFO, p));
            if s.section_open(key) {
                body = body.child(card);
            }
            body = end(body, p);
        }
    }
    for addr in list(status, "addresses") {
        body = body.child(prop(val(addr, "type"), val(addr, "address"), p.sub, p));
    }
    body
}

pub(super) fn details(s: &Workspace, v: &Value, item: Option<&Item>, p: P) -> El {
    match val(v, "kind") {
        "Endpoints" => endpoints(s, v, item, p),
        "Secret" => secret(s, v, item, p),
        "CustomResourceDefinition" => crd(s, v, p),
        "Node" => node(s, v, item, p),
        "ConfigMap" => config_detail(s, v, item, p),
        _ => metadata(s, v, item, p),
    }
}
pub(super) fn host_rows(s: &Workspace, p: P) -> Vec<El> {
    let Some((entry, host)) = s.host_rows() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    let mut append = |node: bool, link: Option<&Link>, status: &str| {
        let title = if node { "Node" } else { "Pod" };
        let mut r = row()
            .w_full()
            .h(32.8)
            .px(14.)
            .gap(5.)
            .center_y()
            .hover_group()
            .child(label(title, 12.5, 400., p.sub))
            .child(
                el().px(5.)
                    .h(18.)
                    .center()
                    .radius(5.)
                    .fill(p.green.alpha(0.13))
                    .child(label("host", 11., 500., p.green)),
            )
            .child(space());
        if let Some(link) = link {
            let key = if node { "host-node" } else { "host-pod" };
            let text = if node {
                link.name.clone()
            } else {
                format!("{}/{}", link.namespace, link.name)
            };
            let can = s.can_restore_cluster(&entry.host)
                && s.panel.page == Page::Closed
                && s.panel.confirm.is_none();
            let button = area(key, &text, p)
                .h(25.)
                .child(label(&text, 12.5, 400., if can { p.blue } else { p.sub }))
                .help(format!("Open {title} {text} in {}", entry.host))
                .disabled(!can)
                .on_press(move |s: &mut Workspace| s.visit_host(node));
            r = r.child(button).child(copy(
                format!("{key}-copy"),
                &format!("Copy {title}"),
                &text,
                p,
            ));
        } else {
            r = r.child(label(status, 12.5, 400., p.sub))
        }
        rows.push(r)
    };
    let status = host.and_then(|h| h.error).unwrap_or_else(|| {
        if host.is_some_and(|h| h.pod.is_some()) {
            "Not scheduled"
        } else {
            "Resolving…"
        }
    });
    append(true, host.and_then(|h| h.node.as_ref()), status);
    if let Some(pod) = host.and_then(|h| h.pod.as_ref()) {
        append(false, Some(pod), "");
    }
    rows
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        engine::{Request, Update},
        tests::{click, input, settle, setup},
    };
    use serde_json::json;
    use std::sync::mpsc::{Receiver, channel};
    type Rt = rune::Runtime<Workspace>;
    pub(in crate::view::inspector_view) fn shown(rt: &Rt, name: &str) -> bool {
        rt.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some(name))
    }
    fn expose(rt: &mut Rt, key: &str) {
        rt.update(|_, tx| tx.scroll_into_view(key.to_owned()));
        settle(rt);
    }
    pub(in crate::view::inspector_view) fn hit(rt: &mut Rt, key: &str) {
        expose(rt, key);
        click(rt, key);
    }
    pub(in crate::view::inspector_view) fn direct(name: &str, mut data: Value) -> Rt {
        let mut rt = setup("pods");
        let kind = resources::ALL.into_iter().find(|k| k.1 == name).unwrap();
        let ns = kind.namespace("shop");
        data["kind"] = json!(kind.3);
        data["apiVersion"] = json!(kind.api_version());
        data["metadata"]["namespace"] = json!(ns);
        data["metadata"]["name"] = json!("example");
        data["metadata"]["uid"] = json!("uid-1");
        rt.update(|s,_|{
            s.category(kind);
            let d=&mut s.desk;
            let item=json!({"name":"example","uid":"uid-1","namespace":ns,"resourceVersion":"1","kind":kind.3});
            d.receive(Update::Stream(d.watch_id,Ok(json!({"type":"bulk_list","epoch":2,"items":[item]}))));
            d.receive(Update::Stream(d.watch_id,Ok(json!({"type":"sync_complete","epoch":2,"itemCount":1}))));
            s.select(&format!("{ns}/example"));
            let d=&mut s.desk;
            let (tx,rx)=channel();
            d.tx=Some(tx);
            d.reload();
            d.tx=None;
            let Request::Details(id,..)=rx.try_recv().unwrap() else {panic!("expected detail request");};
            d.receive(Update::Details(id,Ok(data.clone())));
            s.sync_inspection();
        });
        settle(&mut rt);
        rt
    }
    pub(in crate::view::inspector_view) fn receiver(rt: &mut Rt) -> Receiver<Request> {
        let (tx, rx) = channel();
        rt.update(|s, _| {
            s.desk.tx = Some(tx.clone());
            s.demo = false;
        });
        settle(rt);
        rx
    }
    pub(in crate::view::inspector_view) fn get(rx: &Receiver<Request>, expected: &str) -> u64 {
        match rx.try_recv().expect("a scoped read with no body") {
            Request::Operation(id, path, None) => {
                assert_eq!(path, expected);
                id
            }
            _ => panic!("expected a scoped read only"),
        }
    }

    #[test]
    fn loading_skeleton_and_endpoint_links() {
        let mut rt = direct(
            "endpoints",
            json!({"subsets":[
                {"addresses":[{"ip":"10.0.0.1","targetRef":{"kind":"Pod","name":"pod-a","uid":"pod-1"}}],
                 "notReadyAddresses":[{"ip":"10.0.0.2","targetRef":{"kind":"Pod","name":"pod-b"}}],
                 "ports":[{"name":"web","port":8080,"protocol":"TCP"}]},
                {"addresses":[{"ip":"10.0.0.3","targetRef":{"kind":"Pod","name":"pod-c"}}]}
            ]}),
        );
        assert!(shown(&rt, "web 8080 TCP"));
        assert!(shown(&rt, "Not Ready (1)"));
        assert!(rt.find("endpoint-target-0-0").is_some());
        assert!(rt.find("endpoint-target-1-0").is_none());
        hit(&mut rt, "endpoint-subset-1");
        assert!(rt.find("endpoint-target-1-0").is_some());
        hit(&mut rt, "endpoint-target-0-0");
        let link = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(
            (&*link.kind, &*link.name, &*link.namespace, &*link.uid),
            ("Pod", "pod-a", "shop", "pod-1")
        );
        hit(&mut rt, "inspect-back");
        hit(&mut rt, "endpoint-service");
        assert_eq!(
            rt.state.grid.inspection.active.as_ref().unwrap().kind,
            "Service"
        );
        rt.update(|s, _| s.grid.inspection.data = None);
        settle(&mut rt);
        assert!(rt.find("detail-skeleton").is_some());
        assert!(shown(&rt, "Phase"));
        hit(&mut rt, "inspect-group-status");
        assert!(!shown(&rt, "Phase"));
        assert!(rt.find("endpoint-target-0-0").is_none());
    }

    #[test]
    fn secret_detail_is_key_only() {
        let mut rt = direct(
            "secrets",
            json!({"metadata":{"annotations":{"last-applied":"hidden-marker"}},
            "data":{"tls.key":"YWFhYQ==","tls.crt":"YmJi"},"stringData":{"password":"secret-marker"},
            "type":"kubernetes.io/tls"}),
        );
        let body = rt.state.desk.detail.as_ref().unwrap().as_ref().unwrap();
        for marker in [
            "hidden-marker",
            "YWFhYQ==",
            "YmJi",
            "secret-marker",
            "stringData",
            "annotations",
        ] {
            assert!(!body.to_string().contains(marker));
        }
        assert!(shown(&rt, "7 Bytes"));
        assert!(shown(&rt, "tls.crt") && shown(&rt, "tls.key"));
        expose(&mut rt, "secret-search");
        input(&mut rt, "secret-search", "CRT");
        assert!(shown(&rt, "tls.crt") && !shown(&rt, "tls.key"));
        hit(&mut rt, "inspect-group-secret-data");
        assert!(rt.find("secret-search").is_none());
    }

    #[test]
    fn storage_schema_and_nested_array_disclosures() {
        let mut rt = direct(
            "customresourcedefinitions",
            json!({"spec":{
                "names":{"kind":"Widget","shortNames":["wdg","wi"]},"scope":"Namespaced","group":"example.org",
                "versions":[{"name":"v1beta1"},{"name":"v1","storage":true,"schema":{"openAPIV3Schema":{
                    "required":["spec"],"properties":{"spec":{"properties":{"modes":{"type":"array","items":{
                        "required":["mode"],"properties":{"mode":{"type":"string","enum":["fast","slow"]}}
                    }}}},"status":{"type":"object","properties":{"ready":{"type":"boolean"}}}}
                }}}]
            }}),
        );
        assert!(shown(&rt, "Schema (v1)") && shown(&rt, "wdg, wi"));
        assert!(rt.find("crd-property-spec/modes").is_some());
        assert!(rt.find("crd-property-status/ready").is_none());
        hit(&mut rt, "crd-property-status");
        assert!(rt.find("crd-property-status/ready").is_some());
        hit(&mut rt, "crd-property-spec/modes");
        hit(&mut rt, "crd-property-spec/modes[]/mode");
        assert!(shown(&rt, "enum: fast, slow") && shown(&rt, "required"));
        hit(&mut rt, "crd-property-spec");
        assert!(rt.find("crd-property-spec/modes").is_none());
        let rt = direct(
            "customresourcedefinitions",
            json!({"spec":{"versions":[{"name":"v1alpha1"}]}}),
        );
        assert!(shown(&rt, "Schema (v1alpha1)") && shown(&rt, "No schema available"));
    }

    #[test]
    fn configmap_filter_and_expand() {
        let mut rt = direct(
            "configmaps",
            json!({"data":{"alpha.yaml":"a: north\nb: south\nc: east\nd: west\ne: top\nf: bottom\ng: lower\nh: origin"},
            "immutable":true,"binaryData":{"note.bin":"aGVsbG8="}}),
        );
        assert!(shown(&rt, "hello"));
        assert!(shown(&rt, "yaml") && shown(&rt, "Binary Keys"));
        hit(&mut rt, "config-expand-alpha.yaml");
        assert!(shown(&rt, "Collapse"));
        hit(&mut rt, "config-expand-alpha.yaml");
        assert!(shown(&rt, "Expand"));
        expose(&mut rt, "config-search");
        input(&mut rt, "config-search", "HeLLo");
        assert!(shown(&rt, "note.bin") && !shown(&rt, "alpha.yaml"));
        input(&mut rt, "config-search", "-no-match");
        assert!(shown(&rt, "No matching keys found"));
    }
    #[test]
    fn config_sources_and_scoped_reads() {
        let spec = json!({
            "volumes":[{"name":"shared","projected":{"sources":[{"configMap":{"name":"settings","optional":true,"items":[{"key":"file"}]}},
                {"secret":{"name":"private"}}]}},{"name":"free","configMap":{"name":"unused","optional":true}}],
            "initContainers":[{"name":"init","volumeMounts":[{"name":"shared","mountPath":"/etc/app","subPath":"config"}]}],
            "ephemeralContainers":[{"name":"shell","envFrom":[{"configMapRef":{"name":"settings","optional":true},"prefix":"LOCAL_"}]}],
            "containers":[{"name":"web","env":[{"name":"COLOR","valueFrom":{"configMapKeyRef":{"name":"settings","key":"color"}}},
                {"name":"MISSING","valueFrom":{"configMapKeyRef":{"name":"settings","key":"missing"}}}]}]
        });
        let refs = config_refs(&spec);
        assert_eq!(refs.len(), 2);
        let settings = &refs["settings"];
        assert!(!settings.optional && refs["unused"].optional);
        assert_eq!(settings.keys.len(), 3);
        assert_eq!(settings.usages.len(), 4);
        assert!(settings.usages[0].1.contains("subPath config"));
        assert_eq!(settings.usages[1].1, "$COLOR ← color");
        assert_eq!(settings.usages[3].1, "all keys as env (prefix LOCAL_)");
        let mut rt = direct("pods", json!({"spec":spec}));
        let rx = receiver(&mut rt);
        hit(&mut rt, "inspect-config-settings");
        let id = get(
            &rx,
            "cluster/resource/%5F/v1/ConfigMap/shop/settings?cluster=demo%2Dwest&fresh=1",
        );
        let response = Ok(
            json!({"apiVersion":"v1","kind":"ConfigMap","metadata":{"name":"settings","namespace":"shop","uid":"cm-1"},
            "data":{"color":"blue"},"binaryData":{"file":"discard-binary"}}),
        );
        rt.update(|s, _| assert!(s.inspection_response(id, &response)));
        settle(&mut rt);
        assert!(shown(&rt, "missing key") && shown(&rt, "binary") && shown(&rt, "blue"));
        assert!(
            !rt.state.grid.inspection.reads.config["settings"]
                .as_ref()
                .unwrap()
                .to_string()
                .contains("discard-binary")
        );
        hit(&mut rt, "inspect-config-settings");
        hit(&mut rt, "inspect-config-settings");
        assert!(rx.try_recv().is_err());
        hit(&mut rt, "inspect-config-unused");
        let stale = get(
            &rx,
            "cluster/resource/%5F/v1/ConfigMap/shop/unused?cluster=demo%2Dwest&fresh=1",
        );
        hit(&mut rt, "open-config-settings");
        let _ = get(
            &rx,
            "cluster/resource/%5F/v1/ConfigMap/shop/settings?cluster=demo%2Dwest&fresh=1",
        );
        assert_eq!(
            rt.state.grid.inspection.active.as_ref().unwrap().name,
            "settings"
        );
        rt.update(|s, _| {
            assert!(!s.inspection_response(stale, &response));
            assert!(s.grid.inspection.reads.config.is_empty());
        });
    }

    fn pods() -> Value {
        json!({"node":"example","stale":true,"pods":[
            {"name":"api","namespace":"shop","status":"Running","containers":1,"ready":1,
             "ownerKind":"Deployment","ownerName":"orders","cpuUsage":50,"cpuRequests":250,"memoryUsage":1048576,
             "createdAt":"2026-01-03T10:00:28Z"},
            {"name":"db","namespace":"tools","status":"Pending","containers":1,"ready":0,"cpuRequests":1200,"restarts":3,
             "createdAt":"2026-01-02T10:00:28Z"},
            {"name":"done","namespace":"shop","status":"Completed","finished":true,"createdAt":"2026-01-01T10:00:28Z"}
        ]})
    }
    #[test]
    fn node_report_filters_and_navigation() {
        let report = pods();
        let rows = list(&report, "pods");
        for (sort, first) in ["api", "db", "db", "api", "db", "api"].iter().enumerate() {
            assert_eq!(filtered(rows, "", sort, false)[0]["name"], *first);
        }
        assert_eq!(filtered(rows, "Shop ORDERS", 0, false).len(), 1);
        assert_eq!(filtered(rows, "", 0, true).len(), 2);
        assert_eq!(usage_text(1230, true), "1.23");
        assert_eq!(usage_text(1 << 30, false), "1Gi");
        let mut rt = direct("nodes", json!({}));
        rt.update(|s, _| s.grid.inspection.reads.pods = Some(Ok(report.clone())));
        settle(&mut rt);
        hit(&mut rt, "node-sort");
        hit(&mut rt, "node-sort-2");
        assert_eq!(rt.state.grid.inspection.reads.sort, 2);
        hit(&mut rt, "node-finished");
        assert!(rt.find("node-pod-2").is_none());
        expose(&mut rt, "node-pods-search");
        input(&mut rt, "node-pods-search", "Shop orders");
        assert!(rt.find("node-pod-1").is_none());
        hit(&mut rt, "node-owner-0");
        let target = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(
            (&*target.name, &*target.api, &*target.namespace),
            ("orders", "apps/v1", "shop")
        );
    }

    #[test]
    fn node_refresh_rejects_stale_results() {
        let mut rt = direct("nodes", json!({}));
        let rx = receiver(&mut rt);
        let expected = "cluster/nodes/example/pods?cluster=demo%2Dwest";
        rt.update(|s, _| s.refresh_node_pods());
        let request = get(&rx, expected);
        rt.update(|s, _| {
            assert!(s.inspection_response(request, &Ok(pods())));
            s.poll_node_pods();
            assert!(rx.try_recv().is_err());
            s.refresh_node_pods();
            assert!(s.inspection_response(get(&rx, expected), &Err("Temporary failure".into())));
            assert!(s.grid.inspection.reads.pods.as_ref().unwrap().is_ok());
            s.toggle_section("node-pods");
            s.refresh_node_pods();
            assert!(rx.try_recv().is_err());
            s.toggle_section("node-pods");
            let id = get(&rx, expected);
            s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["uid"] =
                json!("replaced");
            assert!(s.inspection_response(id, &Ok(json!({"node":"example","pods":[]}))));
            assert_eq!(
                s.grid
                    .inspection
                    .reads
                    .pods
                    .as_ref()
                    .unwrap()
                    .as_ref()
                    .unwrap()["pods"]
                    .as_array()
                    .unwrap()
                    .len(),
                3
            );
        });
    }

    #[test]
    fn workload_logs_restore_and_request_scope() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.category(
                resources::ALL
                    .into_iter()
                    .find(|k| k.1 == "deployments")
                    .unwrap(),
            );
            let key = s.desk.inventory.rows.keys().next().unwrap().clone();
            s.select(&key);
        });
        settle(&mut rt);
        hit(&mut rt, "logs");
        let (tx, rx) = channel();
        rt.update(|s,_|{
            let d=s.log_mut();
            assert_eq!(d.current().kind.1,"deployments");
            d.tx=Some(tx.clone());
            d.start_logs();
            d.tx=None;
            let Request::Logs(id,body)=rx.try_recv().unwrap() else {panic!("expected a logs subscription")};
            assert_eq!(body["payload"]["resourceType"],"deployment");
            assert_eq!(body["payload"]["name"],d.item().unwrap().name);
            assert_eq!(body["payload"]["namespace"],d.item().unwrap().ns);
            assert!(rx.try_recv().is_err());
            d.tail.receive(Ok(json!({"type":"logs","payload":{"type":"containers","key":format!("tail-{id}"),"containers":[{"name":"web"},{"name":"proxy"}]}})));
            assert_eq!(d.containers(),["web","proxy"]);
        });
        let saved = crate::session::snapshot(&rt.state);
        assert_eq!(saved["tabs"][0]["streams"][0]["kind"], "deployments");
        let mut fresh = setup("picker");
        fresh.state.previous_session = Some(saved);
        crate::session::restore(&mut fresh.state);
        let d = fresh.state.log_desk();
        assert_eq!(d.current().kind.1, "deployments");
        assert_eq!(
            d.item().unwrap().uid,
            rt.state.log_desk().item().unwrap().uid
        );
    }

    #[test]
    fn node_chart_ranges_and_recovery() {
        let mut rt = direct(
            "nodes",
            json!({"status":{"capacity":{"cpu":"4"},"allocatable":{"cpu":"2"}}}),
        );
        let rx = receiver(&mut rt);
        rt.update(|s, _| s.poll_inspector_metrics());
        let id = get(
            &rx,
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=cpu&range=15m&node=example",
        );
        rt.update(|s, _| assert!(s.inspection_response(id, &Ok(json!({"values":[null,10,1000]})))));
        settle(&mut rt);
        assert!(rt.find("inline-metric-plot").is_some());
        assert!(shown(&rt, "1 core") && shown(&rt, "50% of allocatable"));
        hit(&mut rt, "inline-zoom");
        assert!(shown(&rt, "Reset zoom"));
        hit(&mut rt, "inline-range-1h");
        let old = get(
            &rx,
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=cpu&range=1h&node=example",
        );
        hit(&mut rt, "inline-memory");
        let expected =
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=memory&range=1h&node=example";
        let request = get(&rx, expected);
        rt.update(|s, _| {
            assert!(!s.inspection_response(old, &Ok(json!({"values":[9999]}))));
            assert!(s.inspection_response(request, &Err("Provider unavailable".into())));
        });
        settle(&mut rt);
        assert!(shown(&rt, "Provider unavailable"));
        hit(&mut rt, "inline-refresh");
        rt.update(|s, _| {
            assert!(
                s.inspection_response(get(&rx, expected), &Ok(json!({"values":[null,2097152]})))
            )
        });
        settle(&mut rt);
        assert!(shown(&rt, "2 MiB"));
        assert!(!shown(&rt, "Provider unavailable"));
    }

    #[test]
    fn workload_chart_selection_and_stale_response() {
        let mut rt = direct("deployments", json!({}));
        let rx = receiver(&mut rt);
        rt.update(|s, _| s.poll_inspector_metrics());
        let request = get(
            &rx,
            "cluster/workloads/Deployment/shop/example/pods?cluster=demo%2Dwest",
        );
        rt.update(|s,_|assert!(s.inspection_response(request,&Ok(json!({"pods":[{"name":"a","resourceRequests":{"cpu":50}},{"name":"b","resourceRequests":{"cpu":100}},{"name":"a"},{"name":"../bad"}]})))));
        let request = get(
            &rx,
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=cpu&range=15m&namespace=shop&pod=a&pod=b",
        );
        rt.update(|s, _| {
            assert!(s.inspection_response(
                request,
                &Ok(json!({"pods":{"a":{"values":[null,100]},"b":{"values":[null,50]}}}))
            ))
        });
        settle(&mut rt);
        assert!(shown(&rt, "150m") && shown(&rt, "100% of requested"));
        hit(&mut rt, "inline-pod-0");
        let request = get(
            &rx,
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=cpu&range=15m&namespace=shop&pod=b",
        );
        rt.update(|s, _| {
            s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["uid"] =
                json!("replacement");
            assert!(s.inspection_response(request, &Ok(json!({"pods":{"b":{"values":[2000]}}}))));
            assert!(s.grid.inspection.series.data.is_none());
            s.poll_inspector_metrics();
            assert!(rx.try_recv().is_err());
        });
    }

    #[test]
    fn workload_pod_navigation_and_inline_totals() {
        let mut rt = direct("statefulsets", json!({}));
        let rx = receiver(&mut rt);
        hit(&mut rt, "inline-memory");
        let request = get(
            &rx,
            "cluster/workloads/StatefulSet/shop/example/pods?cluster=demo%2Dwest",
        );
        rt.update(|s, _| {
            assert!(s.inspection_response(request, &Ok(json!({"pods":[{"name":"web"}]}))))
        });
        let old = get(
            &rx,
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=memory&range=15m&namespace=shop&pod=web",
        );
        settle(&mut rt);
        hit(&mut rt, "inline-open-pod-0");
        let request = get(
            &rx,
            "cluster/resource/%5F/v1/Pod/shop/web?cluster=demo%2Dwest&fresh=1",
        );
        rt.update(|s,_|{
            assert!(!s.inspection_response(old,&Ok(json!({"pods":{"web":{"values":[9999]}}}))));
            assert!(s.inspection_response(request,&Ok(json!({"kind":"Pod","apiVersion":"v1","metadata":{"name":"web","namespace":"shop","uid":"web-1"},"spec":{"containers":[{"name":"app","resources":{"requests":{"cpu":"500m"}}},{"name":"proxy","resources":{"requests":{"cpu":"0.25"}}}]}}))));
            s.poll_inspector_metrics();
        });
        let request = get(
            &rx,
            "workspace/inspector-metrics?cluster=demo%2Dwest&metric=cpu&range=15m&namespace=shop&pod=web",
        );
        rt.update(|s, _| {
            assert!(s.inspection_response(
                request,
                &Ok(json!({"pods":{"web":{"values":[100,null,375]}}}))
            ))
        });
        settle(&mut rt);
        assert!(shown(&rt, "375m") && shown(&rt, "50% of requested"));
        assert!(rt.find("inline-pod-0").is_none());
    }

    #[test]
    fn host_mapping_refreshes_and_rejects_mismatches() {
        let mut rt = direct("pods", json!({"status":{"phase":"Pending"}}));
        let rx = receiver(&mut rt);
        let path = "cluster/vclusters/host-pod?cluster=vcluster%3Ademo%2Dwest%3Atenant%3Ared&namespace=shop&name=example";
        rt.update(|s, _| {
            assert!(s.host_rows().is_none());
            s.desk.tab().cluster = "vcluster:demo-west:tenant:red".into();
            s.poll_node_pods();
            let id = get(&rx, path);
            assert!(s.inspection_response(id, &Err("host pod not found: example".into())));
            s.poll_node_pods();
            assert!(rx.try_recv().is_err());
        });
        settle(&mut rt);
        assert!(shown(&rt, "Not synced to host"));
        rt.update(|s,_|{
            s.desk.detail.as_mut().unwrap().as_mut().unwrap()["status"]["phase"]=json!("Running");
            s.poll_node_pods();
            let id=get(&rx,path);
            assert!(s.inspection_response(id,&Ok(json!({"host":"demo-east","namespace":"tenant","name":"wrong","nodeName":"wrong-node"}))));
            assert!(s.grid.inspection.reads.host.pod.is_none());
            s.desk.detail.as_mut().unwrap().as_mut().unwrap()["spec"]["nodeName"]=json!("vc-node-a");
            s.poll_node_pods();
            let old=get(&rx,path);
            s.desk.detail.as_mut().unwrap().as_mut().unwrap()["spec"]["nodeName"]=json!("vc-node-b");
            s.poll_node_pods();
            assert!(!s.inspection_response(old,&Ok(json!({"host":"demo-west","namespace":"tenant","name":"wrong","nodeName":"wrong-node"}))));
            let id=get(&rx,path);
            assert!(s.inspection_response(id,&Ok(json!({"host":"demo-west","namespace":"tenant","name":"web"}))));
        });
        settle(&mut rt);
        assert!(shown(&rt, "Not scheduled"));
        assert!(rt.find("host-pod").is_some() && rt.find("host-node").is_none());
        rt.update(|s,_|{
            s.desk.detail.as_mut().unwrap().as_mut().unwrap()["spec"]["nodeName"]=json!("vc-node-c");
            s.poll_node_pods();
            assert!(s.inspection_response(get(&rx,path),&Ok(json!({"host":"demo-west","namespace":"tenant","name":"web","nodeName":"worker-a"}))));
            s.desk.tx=None;
            s.demo=true;
        });
        settle(&mut rt);
        hit(&mut rt, "host-node");
        assert_eq!(rt.state.desk.current().cluster, "demo-west");
        let target = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!((&*target.kind, &*target.name), ("Node", "worker-a"));
    }
}
