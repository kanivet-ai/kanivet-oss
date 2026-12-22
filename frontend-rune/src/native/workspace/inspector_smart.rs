//! Specification values are expanded in-place. The inspector stores only
//! expansion keys, and clears them when the selected resource changes.
use super::*;

const PAGE: usize = 48;

fn included(key: &str) -> bool {
    !matches!(
        key,
        "containers" | "initContainers" | "ephemeralContainers" | "volumes" | "template"
    )
}
fn sensitive(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "password",
        "credential",
        "privatekey",
        "token",
        "clientsecret",
        "secretdata",
        "secretkey",
        "apikey",
    ]
    .iter()
    .any(|needle| key.contains(needle))
        || matches!(key.as_str(), "secret" | "stringdata" | "env" | "envfrom")
}
fn name(value: &Value) -> Option<&str> {
    ["name", "key", "type", "kind", "operator"]
        .into_iter()
        .map(|key| val(value, key))
        .find(|text| !text.is_empty())
}
fn count(v: &Value) -> usize {
    if let Some(fields) = v.as_object() {
        fields.keys().filter(|k| included(k)).count()
    } else {
        v.as_array().map_or(0, Vec::len)
    }
}
fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(_) => "[]".to_owned(),
        Value::Object(_) => "{}".to_owned(),
        _ => v.to_string(),
    }
}
fn truncate(s: &str, n: usize) -> String {
    let mut chars = s.chars();
    let mut out: String = chars.by_ref().take(n).collect();
    if chars.next().is_some() {
        out.push('…')
    }
    out
}
fn preview(v: &Value) -> String {
    let size = count(v);
    if size == 0 {
        return scalar(v);
    }
    let mut text = if let Some(values) = v.as_array() {
        values
            .iter()
            .take(3)
            .map(|child| {
                if child.is_object() || child.is_array() {
                    name(child).unwrap_or("{…}").to_string()
                } else {
                    truncate(&scalar(child), 18)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    } else if let Some(map) = v.as_object() {
        map.keys()
            .filter(|key| included(key))
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        return scalar(v);
    };
    if size > 3 {
        text.push_str(&format!(" +{}", size - 3))
    }
    if text.chars().count() > 60 {
        truncate(&text, 59)
    } else {
        text
    }
}
fn entry(s: &Workspace, path: String, key: &str, v: &Value, root: bool, p: P) -> El {
    // Fields such as automountServiceAccountToken describe a boolean
    // policy setting, not token material.
    let hidden = !v.is_boolean() && sensitive(key);
    if hidden || (!v.is_array() && !v.is_object()) || count(v) == 0 {
        let text = if hidden {
            "Hidden".to_owned()
        } else {
            scalar(v)
        };
        return prop(key, &text, p.sub, p).help(text);
    }
    expandable_complex_value(s, path, key, v, root, p)
}
fn expandable_complex_value(
    s: &Workspace,
    path: String,
    key: &str,
    v: &Value,
    forced: bool,
    p: P,
) -> El {
    let open = forced || key.is_empty() || s.grid.inspection.reads.toggled.contains(&path);
    let mut block = col().w_full();
    if !key.is_empty() {
        let meta = if open {
            let size = count(v);
            format!(
                "{size} {}{}",
                if v.is_array() { "item" } else { "field" },
                if size == 1 { "" } else { "s" }
            )
        } else {
            preview(v)
        };
        let mut header = if forced {
            row().center_y()
        } else {
            let toggle = path.clone();
            area(path.clone(), key, p).on_press(move |s: &mut Workspace| {
                s.grid.inspection.reads.toggle(&toggle);
            })
        };
        if !forced {
            header = header.child(pic(if open { &i::DOWN } else { &i::RIGHT }, 11., p.dim))
        }
        block = block.child(
            header
                .w_full()
                .h(31.)
                .px(12.)
                .gap(6.)
                .child(
                    label(key, 12.5, 500., p.fg)
                        .max_w(175.)
                        .help(key.to_owned()),
                )
                .child(
                    label(&meta, 11.5, 400., p.sub)
                        .w(0.)
                        .grow(1.)
                        .help(meta.clone()),
                ),
        );
    }
    if open {
        block = block.child(
            col()
                .w_full()
                .pl(10.)
                .child(children(s, &path, v, false, p)),
        );
    }
    block
}

fn children(s: &Workspace, path: &str, v: &Value, root: bool, p: P) -> El {
    let mut body = col().w_full();
    let mut shown = PAGE;
    let size = count(v);
    while shown < size
        && s.grid
            .inspection
            .reads
            .toggled
            .contains(&format!("{path}/more-{shown}"))
    {
        shown += PAGE;
    }
    if let Some(map) = v.as_object() {
        for (idx, (key, child)) in map
            .iter()
            .filter(|(k, _)| included(k))
            .take(shown)
            .enumerate()
        {
            if idx > 0 {
                body = body.child(line(p))
            }
            let id = format!("{path}/k-{}", key.replace('~', "~0").replace('/', "~1"));
            body = body.child(entry(s, id, key, child, root, p));
        }
    } else if let Some(array) = v.as_array() {
        for (idx, child) in array.iter().take(shown).enumerate() {
            if idx > 0 {
                body = body.child(line(p))
            }
            let key = name(child).unwrap_or_default();
            body = body.child(entry(s, format!("{path}/i-{idx}"), key, child, false, p));
        }
    }
    if shown < size {
        let id = format!("{path}/more-{shown}");
        body = body.child(
            area(id.clone(), "Show more", p)
                .w_full()
                .h(28.)
                .px(12.)
                .child(label(
                    format!("Show {} more", (size - shown).min(PAGE)),
                    12.,
                    500.,
                    p.blue,
                ))
                .on_press(move |s: &mut Workspace| {
                    s.grid.inspection.reads.toggle(&id);
                }),
        );
    }
    body
}

pub(super) fn specification(s: &Workspace, data: &Value, p: P) -> Option<El> {
    if matches!(val(data, "kind"), "Secret" | "ConfigMap") {
        return None;
    }
    let spec = &data["spec"];
    let size = count(spec);
    if size == 0 || !spec.is_object() {
        return None;
    }
    let mut body = col().w_full().child(
        section(s, "spec", "Specification", &i::SETTINGS, p).child(label(
            size.to_string(),
            11.,
            500.,
            p.dim,
        )),
    );
    if s.section_open("spec") {
        body = body.child(group_for(p).child(children(s, "spec", spec, true, p)));
    }
    Some(body.child(el().h(14.)).child(hline(p)))
}

#[cfg(test)]
#[path = "inspector_smart_tests.rs"]
mod tests;
