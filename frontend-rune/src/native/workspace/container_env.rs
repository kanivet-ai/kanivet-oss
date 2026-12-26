//! Render fields already present on a container spec. Never follow a
//! reference to its backing Secret or ConfigMap or persist literal values.
use super::*;

const LIMIT: usize = 10;

fn compact(key: &str) -> String {
    let n = key.chars().count();
    if n <= 36 {
        return key.to_owned();
    }
    format!(
        "{}…{}",
        key.chars().take(20).collect::<String>(),
        key.chars().skip(n - 15).collect::<String>()
    )
}

fn source(e: &Value) -> String {
    let direct = val(e, "value");
    if !direct.is_empty() {
        return direct.to_owned();
    }
    let v = &e["valueFrom"];
    if let Some(field) = v["fieldRef"]["fieldPath"].as_str() {
        return format!("$({field})");
    }
    for kind in ["secretKeyRef", "configMapKeyRef"] {
        if let (Some(name), Some(key)) = (v[kind]["name"].as_str(), v[kind]["key"].as_str()) {
            return format!("{name}[{key}]");
        }
    }
    v["resourceFieldRef"]["resource"]
        .as_str()
        .unwrap_or("-")
        .to_owned()
}

fn values(spec: &Value) -> impl Iterator<Item = (&str, String)> {
    list(spec, "envFrom")
        .iter()
        .map(|e| {
            (
                "[Source]",
                match (
                    e["configMapRef"]["name"].as_str(),
                    e["secretRef"]["name"].as_str(),
                ) {
                    (Some(name), _) => format!("CM:{name}"),
                    (_, Some(name)) => format!("Secret:{name}"),
                    _ => "Unknown".into(),
                },
            )
        })
        .chain(
            list(spec, "env")
                .iter()
                .map(|e| (val(e, "name"), source(e))),
        )
}

pub(super) fn disclosure(s: &Workspace, c: &Value, p: P) -> Option<El> {
    let total = list(c, "envFrom").len() + list(c, "env").len();
    if total == 0 {
        return None;
    }
    let id = val(c, "name");
    let state = s.grid.inspection.environments.get(id);
    let name = id.to_owned();
    let caption = format!("Env ({total})");
    let header = area(format!("container-env-{id}"), &caption, p)
        .h(32.)
        .w_full()
        .gap(6.)
        .px(14.)
        .child(pic(
            if state.is_some() { &i::DOWN } else { &i::RIGHT },
            11.,
            p.sub,
        ))
        .child(label(&caption, 12.5, 500., p.sub))
        .on_press(move |s: &mut Workspace| {
            let map = &mut s.grid.inspection.environments;
            if map.remove(&name).is_none() {
                map.insert(name.clone(), Default::default());
            }
        });
    let mut group = col().w_full().child(header);
    let Some(state) = state else {
        return Some(group);
    };
    let query = state.filter.text.trim().to_lowercase();
    let mut body = col().w_full().px(14.).gap(5.).pb(9.);
    if total > LIMIT || !query.is_empty() {
        let name = id.to_owned();
        let searchbox = field(
            &state.filter,
            &format!("env-filter-{id}"),
            &format!("Filter {total} variables…"),
            p,
            26.,
        )
        .on_edit_opt(move |s: &mut Workspace| {
            s.grid
                .inspection
                .environments
                .get_mut(&name)
                .map(|state| &mut state.filter)
        });
        let mut bar = row()
            .w_full()
            .gap(4.)
            .center_y()
            .child(search(searchbox, p, 26.).min_w(0.).grow(1.));
        if !state.filter.text.is_empty() {
            let name = id.to_owned();
            bar = bar.child(
                tool(&format!("env-clear-{id}"), "Clear filter", &i::X, p).on_press(
                    move |s: &mut Workspace| {
                        if let Some(e) = s.grid.inspection.environments.get_mut(&name) {
                            e.filter = Default::default()
                        }
                    },
                ),
            );
        }
        body = body.child(bar);
    }
    let limit = if state.expanded || !query.is_empty() {
        usize::MAX
    } else {
        LIMIT
    };
    let mut visible = 0;
    for (n, (key, value)) in values(c)
        .enumerate()
        .filter(|(_, (k, v))| {
            query.is_empty()
                || k.to_lowercase().contains(&query)
                || v.to_lowercase().contains(&query)
        })
        .take(limit)
    {
        visible += 1;
        let copy = format!("{key}={value}");
        let mut k = mono(compact(key), 11.5, 500., p.sub).w(0.).grow(1.);
        if key.chars().count() > 36 {
            k = k.help(key.to_owned());
        }
        let mut v = mono(&value, 11.5, 400., p.fg).w(0.).grow(1.);
        if value.chars().count() > 40 {
            v = v.help(value);
        }
        body = body.child(
            row()
                .w_full()
                .gap(7.)
                .center_y()
                .h(24.)
                .key(format!("env-entry-{id}-{n}"))
                .child(k)
                .child(v)
                .child(
                    tool(&format!("env-copy-{id}-{n}"), "Copy variable", &i::COPY, p)
                        .size(22., 22.)
                        .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| {
                            tx.copy(copy.clone())
                        }),
                ),
        );
    }
    if visible == 0 {
        body = body.child(
            label(
                format!("No variables match “{}”", state.filter.text),
                12.,
                400.,
                p.sub,
            )
            .key(format!("env-empty-{id}")),
        );
    } else if query.is_empty() && total > LIMIT {
        let title = if state.expanded {
            "Collapse".into()
        } else {
            format!("Show all {total} variables")
        };
        let name = id.to_owned();
        body = body.child(
            area(format!("env-more-{id}"), &title, p)
                .w_full()
                .h(25.)
                .center()
                .child(label(&title, 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| {
                    if let Some(e) = s.grid.inspection.environments.get_mut(&name) {
                        e.expanded = !e.expanded
                    }
                }),
        );
    }
    group = group.child(body);
    Some(group)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn references_are_descriptions_without_values() {
        let spec = json!({"envFrom":[{"configMapRef":{"name":"settings"}},{"secretRef":{"name":"keys"}}],
            "env":[{"name":"POD_NAME","valueFrom":{"fieldRef":{"fieldPath":"metadata.name"}}},
            {"name":"PASSWORD","valueFrom":{"secretKeyRef":{"name":"login","key":"password"}}},
            {"name":"CONFIG","valueFrom":{"configMapKeyRef":{"name":"svc","key":"port"}}},
            {"name":"CPUS","valueFrom":{"resourceFieldRef":{"resource":"requests.cpu"}}},
            {"name":"empty"},{"name":"PORT","value":"80"}]});
        assert_eq!(
            values(&spec).map(|(_, v)| v).collect::<Vec<_>>(),
            [
                "CM:settings",
                "Secret:keys",
                "$(metadata.name)",
                "login[password]",
                "svc[port]",
                "requests.cpu",
                "-",
                "80"
            ]
        );
        let key = "🔎0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ09876";
        let short = compact(key);
        assert!(short.starts_with('🔎') && short.ends_with("09876") && short.chars().count() == 36);
    }
}
