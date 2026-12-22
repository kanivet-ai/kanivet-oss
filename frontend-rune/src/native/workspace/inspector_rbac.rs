//! Compact, read-only RBAC matrix and linked role and binding inspectors.
//! A verb in the grid selects a grant explanation. It never issues that verb.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn strings<'a>(v: &'a Value, key: &str) -> Vec<&'a str> {
    list(v, key).iter().filter_map(Value::as_str).collect()
}

fn purple(p: P) -> Color {
    rgb(if p.dark { 0xbf5af2 } else { 0xaf52de })
}

fn matrix_filter(s: &Workspace, p: P) -> El {
    search(
        field(
            &s.grid.inspection.permission_query,
            "permission-search",
            "Filter resources",
            p,
            26.,
        )
        .on_edit(|s: &mut Workspace| &mut s.grid.inspection.permission_query),
        p,
        26.,
    )
    .w_full()
}

fn ref_link(key: &str, title: &str, link: Option<Link>, p: P) -> El {
    let Some(link) = link.filter(Link::valid) else {
        return label(title, 12., 400., p.fg).help(title.to_owned());
    };
    let entry = link.clone();
    area(key, title, p)
        .h(26.)
        .shrink()
        .min_w(0.)
        .child(label(title, 12., 400., p.blue).help(title.to_owned()))
        .on_press(move |s: &mut Workspace| s.follow_link(entry.clone(), false))
        .on_double_press(move |s: &mut Workspace| s.follow_link(link.clone(), true))
}

fn ref_name(r: &Value, qualified: bool) -> String {
    let name = val(r, "name");
    let ns = val(r, "namespace");
    if qualified && !ns.is_empty() {
        format!("{ns}/{name}")
    } else {
        name.into()
    }
}

fn scope(path: &Value) -> String {
    match val(path, "scope") {
        "" => "cluster-wide".into(),
        ns => format!("in {ns}"),
    }
}

fn path_text(path: &Value) -> String {
    let binding = &path["binding"];
    let role = &path["role"];
    let rule = &path["rule"];
    let mut detail = String::new();
    if !val(binding, "kind").is_empty() {
        detail.push_str(&format!(
            "{} {} → ",
            val(binding, "kind"),
            ref_name(binding, true)
        ));
    }
    detail.push_str(&format!("{} {}", val(role, "kind"), ref_name(role, false)));
    let source = val(rule, "source");
    if !source.is_empty() {
        detail.push_str(&format!(" via {source}"));
    }
    let names = strings(rule, "resourceNames");
    if !names.is_empty() {
        detail.push_str(&format!(" [{}]", names.join(", ")));
    }
    detail.push_str(&format!(" ({})", scope(path)));
    let via = val(path, "via");
    if !via.is_empty() {
        detail.push_str(&format!(" as {via}"));
    }
    detail
}

fn rule_summary(rule: &Value) -> String {
    let mut resources = strings(rule, "resources");
    if resources.is_empty() {
        resources = strings(rule, "nonResourceURLs");
    }
    let mut summary = format!(
        "{} {}",
        strings(rule, "verbs").join(", "),
        resources.join(", ")
    );
    let groups = strings(rule, "apiGroups")
        .into_iter()
        .map(|g| if g.is_empty() { "core" } else { g })
        .collect::<Vec<_>>();
    if !groups.is_empty() {
        summary.push_str(&format!(" ({})", groups.join(", ")));
    }
    let names = strings(rule, "resourceNames");
    if !names.is_empty() {
        summary.push_str(&format!(" only {}", names.join(", ")));
    }
    summary
}

// A chain can use two or more long, fully qualified names. Give each
// reference its own line so the link stays reachable in narrow inspectors.
fn grant_path(key: &str, path: &Value, p: P) -> El {
    let mut card = col().w_full().px(10.).py(4.);
    for (field, qualified) in [("binding", true), ("role", false)] {
        let r = &path[field];
        let kind = val(r, "kind");
        if kind.is_empty() {
            continue;
        }
        let missing = !qualified && path["roleMissing"] == true;
        let target = Link::rbac(kind, val(r, "name"), val(r, "namespace"));
        let mut item = row().w_full().center_y().gap(5.);
        if !qualified && !val(&path["binding"], "kind").is_empty() {
            item = item.child(label("→", 12., 400., p.dim));
        }
        item = item.child(label(kind, 11.5, 500., p.sub)).child(ref_link(
            &format!("{key}-{field}"),
            &ref_name(r, qualified),
            target,
            p,
        ));
        if missing {
            item = item.child(token("role missing", p.orange));
        }
        card = card.child(item);
    }
    let rule = &path["rule"];
    let source = val(rule, "source");
    if !source.is_empty() {
        card = card.child(
            row()
                .w_full()
                .center_y()
                .gap(4.)
                .child(label("aggregated from", 11.5, 400., p.sub))
                .child(ref_link(
                    &format!("{key}-source"),
                    source,
                    Link::rbac("ClusterRole", source, ""),
                    p,
                )),
        );
    }
    let mut context = row().w_full().center_y().gap(6.).child(token(
        &scope(path),
        if val(path, "scope").is_empty() {
            purple(p)
        } else {
            p.sub
        },
    ));
    let via = val(path, "via");
    if !via.is_empty() {
        context = context.child(label(format!("as {via}"), 11.5, 400., p.sub).help(via.to_owned()));
    }
    card = card.child(context);
    if rule.is_object() {
        card = card.child(
            text(rule_summary(rule))
                .font(TextStyle::new(11.5, 400.).mono())
                .color(p.fg)
                .py(4.)
                .w_full()
                .wrap(),
        );
    }
    card
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Denied,
    Allowed,
    Wildcard,
    Limited,
}
impl Tone {
    fn for_cell(r: &Value, cell: &Value) -> Self {
        if cell["allowed"] != true {
            Self::Denied
        } else if cell["limited"] == true {
            Self::Limited
        } else if val(r, "resource") == "*"
            || list(cell, "paths")
                .iter()
                .all(|path| list(&path["rule"], "verbs").iter().any(|v| v == "*"))
        {
            Self::Wildcard
        } else {
            Self::Allowed
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Denied => "not allowed",
            Self::Allowed => "Allowed",
            Self::Wildcard => "Allowed through a wildcard",
            Self::Limited => "Allowed for named objects only",
        }
    }
    fn tile(self, p: P) -> El {
        let tile = el().size(14., 14.).radius(4.);
        match self {
            Self::Denied => tile.fill(p.ctrl.alpha(0.35)),
            Self::Allowed => tile.fill(p.green),
            Self::Wildcard => tile.fill(purple(p)),
            Self::Limited => tile.fill(p.orange.alpha(0.15)).border(1.5, p.orange),
        }
    }
}

fn resource_label(r: &Value) -> String {
    match (val(r, "resource"), val(r, "group")) {
        ("*", "*") => "*".into(),
        (resource, "") => resource.into(),
        (resource, group) => format!("{resource}.{group}"),
    }
}

fn row_key(r: &Value) -> String {
    format!("{}|{}", val(r, "group"), val(r, "resource"))
}

fn permission_cell(s: &Workspace, index: usize, r: &Value, verb: &str, p: P) -> El {
    let cell = &r["cells"][verb];
    let tone = Tone::for_cell(r, cell);
    let name = resource_label(r);
    let key = format!("permission-{index}-{verb}");
    let description = format!("{verb} {name}: {}", tone.title());
    let control = area(key, &description, p)
        .size(20., 20.)
        .center()
        .child(tone.tile(p));
    if tone == Tone::Denied {
        return control
            .disabled(true)
            .help(format!("Not allowed: {verb} {name}"));
    }
    let target = (row_key(r), verb.to_owned());
    let selected = s.grid.inspection.grant.as_ref() == Some(&target);
    let mut tooltip = tone.title().to_string();
    for path in list(cell, "paths") {
        tooltip.push('\n');
        tooltip.push_str(&path_text(path));
    }
    let button = if selected {
        control.border(1.5, p.blue)
    } else {
        control
    };
    button.help(tooltip).on_press(move |s: &mut Workspace| {
        let grant = &mut s.grid.inspection.grant;
        *grant = (grant.as_ref() != Some(&target)).then(|| target.clone());
    })
}

fn compact_verbs(v: &Value) -> Vec<&str> {
    let mut verbs = vec![
        "get", "list", "watch", "create", "update", "patch", "delete",
    ];
    for verb in strings(v, "verbs") {
        if !verbs.contains(&verb)
            && verb != "deletecollection"
            && list(v, "rows")
                .iter()
                .any(|r| r["cells"][verb]["allowed"] == true)
        {
            verbs.push(verb);
        }
    }
    verbs
}

fn grid(s: &Workspace, v: &Value, p: P) -> El {
    let rows = list(v, "rows");
    let query = if rows.len() > 8 {
        s.grid.inspection.permission_query.text.trim()
    } else {
        ""
    };
    let needle = query.to_lowercase();
    let verbs = compact_verbs(v);
    let verb_width = |verb: &str| (verb.len() as f32 * 6. + 12.).max(32.);
    let resource_width = rows
        .iter()
        .map(|r| resource_label(r).len())
        .max()
        .unwrap_or_default();
    let resource_width = (20. + resource_width as f32 * 7.).clamp(86., 260.);
    let width = resource_width + verbs.iter().map(|v| verb_width(v)).sum::<f32>();
    let title = |content: &str| label(content, 11.5, 500., p.sub);
    let mut header = row()
        .w(width)
        .h(26.)
        .center_y()
        .child(row().w(resource_width).px(10.).child(title("Resource")));
    for verb in &verbs {
        header = header.child(row().w(verb_width(verb)).center().child(title(verb)));
    }
    let mut table = col().w(width);
    let mut count = 0;
    for (idx, r) in rows.iter().enumerate() {
        let name = resource_label(r);
        if !name.to_lowercase().contains(&needle) {
            continue;
        }
        let mut cells = row()
            .w(width)
            .h(26.)
            .center_y()
            .hover(p.hover)
            .fill(if count % 2 == 0 { p.stripe } else { CLEAR })
            .child(
                row()
                    .w(resource_width)
                    .px(10.)
                    .child(mono(&name, 11.5, 400., p.fg).help(name.clone())),
            );
        for verb in &verbs {
            cells = cells.child(
                row()
                    .w(verb_width(verb))
                    .h(26.)
                    .center()
                    .child(permission_cell(s, idx, r, verb, p)),
            );
        }
        count += 1;
        table = table.child(cells);
    }
    if count == 0 {
        table = table.child(paragraph(&format!("No resource matches “{query}”."), p.sub));
    }
    let height = (26. * count.max(1) as f32).min(333.);
    let rows = col()
        .w(width)
        .h(height)
        .key("permission-rows")
        .scroll(ScrollSpec::default())
        .child(table);
    row()
        .w_full()
        .h(height + 27.)
        .key("permission-grid")
        .scroll_x()
        .child(col().w(width).child(header).child(line(p)).child(rows))
}

pub(super) fn matrix_view(s: &Workspace, v: &Value, p: P) -> El {
    let rows = list(v, "rows");
    let urls = list(v, "nonResourceURLs");
    let mut body = col().w_full().gap(6.);
    if rows.is_empty() && urls.is_empty() {
        let linked_rbac = s
            .grid
            .inspection
            .active
            .as_ref()
            .is_some_and(|link| link.kind != "ServiceAccount");
        body = body.child(paragraph(
            if linked_rbac {
                "This role has no rules."
            } else {
                "No binding grants this service account anything."
            },
            p.sub,
        ));
    }
    if rows.len() > 8 {
        body = body.child(matrix_filter(s, p));
    }
    if !rows.is_empty() {
        let mut legend = row().w_full().center_y().px(10.).gap(6.);
        for (tone, title) in [
            (Tone::Allowed, "allowed"),
            (Tone::Wildcard, "wildcard"),
            (Tone::Limited, "named objects"),
        ] {
            legend = legend
                .child(tone.tile(p))
                .child(label(title, 11.5, 400., p.sub));
        }
        body = body
            .child(grid(s, v, p))
            .child(legend)
            .child(label("Click a cell to see why", 11.5, 400., p.dim).px(10.));
    }
    if let Some((key, verb)) = &s.grid.inspection.grant
        && let Some(r) = rows.iter().find(|r| row_key(r) == *key)
        && r["cells"][verb]["allowed"] == true
    {
        let subject = if v["subject"].is_object() {
            "this subject"
        } else {
            "this role"
        };
        body = body.child(line(p)).child(paragraph(
            &format!("Why {subject} can {verb} {}", resource_label(r)),
            p.fg,
        ));
        for (i, path) in list(&r["cells"][verb], "paths").iter().enumerate() {
            body = body
                .child(grant_path(&format!("grant-{i}"), path, p))
                .child(line(p));
        }
    }
    if !urls.is_empty() {
        body = body.child(paragraph("Non-resource URLs", p.sub));
        for url in urls {
            body = body.child(prop(
                val(url, "url"),
                &strings(url, "verbs").join(", "),
                p.fg,
                p,
            ));
        }
    }
    if !list(v, "bindings").is_empty() {
        body = body.child(paragraph("Granted by", p.sub));
        for (i, path) in list(v, "bindings").iter().enumerate() {
            body = body
                .child(line(p))
                .child(grant_path(&format!("binding-{i}"), path, p));
        }
    }
    body
}

pub(super) fn probe(s: &Workspace, binding: bool, p: P) -> El {
    let title = if binding {
        "Permissions"
    } else {
        "Permission matrix"
    };
    let mut body = col()
        .w_full()
        .child(section(s, "rbac-matrix", title, &i::LOCK, p));
    if s.section_open("rbac-matrix") {
        let mut card = group_for(p);
        match &s.grid.inspection.matrix {
            None => card = card.child(paragraph("Loading…", p.sub)),
            Some(Err(message)) => card = card.child(paragraph(message, p.sub)),
            Some(Ok(response)) => {
                let value = if binding {
                    let mut subjects = row()
                        .w_full()
                        .px(10.)
                        .py(5.)
                        .center_y()
                        .gap(5.)
                        .flex_wrap()
                        .child(label("Subjects", 11.5, 500., p.sub));
                    if list(response, "subjects").is_empty() {
                        subjects = subjects.child(label("none", 11.5, 400., p.sub));
                    }
                    for (i, subject) in list(response, "subjects").iter().enumerate() {
                        let kind = val(subject, "kind");
                        let sa = kind == "ServiceAccount";
                        let link = sa.then(|| {
                            Link::core(
                                "ServiceAccount",
                                val(subject, "name"),
                                val(subject, "namespace"),
                            )
                        });
                        subjects = subjects.child(
                            row()
                                .gap(4.)
                                .center_y()
                                .px(6.)
                                .radius(6.)
                                .fill(p.ctrl)
                                .child(label(if sa { "SA" } else { kind }, 11., 500., p.sub))
                                .child(ref_link(
                                    &format!("permission-subject-{i}"),
                                    &ref_name(subject, true),
                                    link,
                                    p,
                                )),
                        );
                    }
                    card = card.child(subjects);
                    &response["matrix"]
                } else {
                    response
                };
                card = card.child(matrix(s, value, p));
            }
        }
        body = body.child(card);
    }
    body.child(el().h(14.)).child(hline(p))
}

fn scope_row(cluster: bool, p: P) -> El {
    prop(
        "Scope",
        if cluster { "Cluster" } else { "Namespace" },
        p.sub,
        p,
    )
}

fn binding_role(v: &Value) -> Option<Link> {
    let role = &v["roleRef"];
    if !matches!(val(role, "apiGroup"), "" | "rbac.authorization.k8s.io") {
        return None;
    }
    let kind = val(role, "kind");
    let ns = match kind {
        "Role" if val(v, "kind") == "RoleBinding" => val(&v["metadata"], "namespace"),
        "ClusterRole" => "",
        _ => return None,
    };
    Link::rbac(kind, val(role, "name"), ns)
}

pub(super) fn binding(s: &Workspace, v: &Value, p: P) -> El {
    let cluster = val(v, "kind") == "ClusterRoleBinding";
    let mut body = col()
        .w_full()
        .child(section(s, "binding", "Binding", &i::ROW_ROLEBINDINGS, p));
    if s.section_open("binding") {
        let role = &v["roleRef"];
        let kind = val(role, "kind");
        let name = val(role, "name");
        body = body.child(
            group_for(p)
                .child(scope_row(cluster, p))
                .child(line(p))
                .child(
                    row()
                        .w_full()
                        .h(32.8)
                        .px(14.)
                        .gap(5.)
                        .center_y()
                        .hover_group()
                        .child(label("Role", 12.5, 400., p.sub))
                        .child(space())
                        .child(token(kind, p.sub))
                        .child(ref_link("binding-role", name, binding_role(v), p))
                        .child(copy(
                            "binding-role-copy".into(),
                            "Copy Role",
                            &format!("{kind}/{name}"),
                            p,
                        )),
                ),
        );
    }
    body = body
        .child(el().h(14.))
        .child(hline(p))
        .child(metadata(s, v, None, p));
    let subjects = list(v, "subjects");
    if subjects.is_empty() {
        return body;
    }
    body = body.child(
        section(s, "subjects", "Subjects", &i::PEOPLE, p)
            .child(token(&subjects.len().to_string(), p.sub)),
    );
    if s.section_open("subjects") {
        let mut card = group_for(p);
        for (index, subject) in subjects.iter().enumerate() {
            if index > 0 {
                card = card.child(line(p));
            }
            let kind = val(subject, "kind");
            let name = val(subject, "name");
            let ns = val(subject, "namespace");
            let title = if !cluster && !ns.is_empty() {
                format!("{name} ({ns})")
            } else {
                name.to_string()
            };
            let link =
                (kind == "ServiceAccount" && val(subject, "apiGroup").is_empty()).then(|| {
                    Link::core(
                        "ServiceAccount",
                        name,
                        if ns.is_empty() {
                            val(&v["metadata"], "namespace")
                        } else {
                            ns
                        },
                    )
                });
            let ink = match kind {
                "ServiceAccount" => p.green,
                "User" => p.blue,
                "Group" => purple(p),
                _ => p.sub,
            };
            card = card.child(
                row()
                    .w_full()
                    .h(32.)
                    .center_y()
                    .px(14.)
                    .gap(8.)
                    .child(token(kind, ink))
                    .child(ref_link(
                        &format!("binding-subject-{index}"),
                        &title,
                        link,
                        p,
                    )),
            );
        }
        body = body.child(card);
    }
    body.child(el().h(14.)).child(hline(p))
}

fn grouped_permissions<'a>(rules: &'a [Value], query: &str) -> BTreeMap<String, BTreeSet<&'a str>> {
    let mut grouped: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for rule in rules {
        let verbs = strings(rule, "verbs");
        let mut add = |name: String| {
            if name.to_lowercase().contains(query) {
                grouped
                    .entry(name)
                    .or_default()
                    .extend(verbs.iter().copied());
            }
        };
        let mut groups = strings(rule, "apiGroups");
        if groups.is_empty() {
            groups.push("");
        }
        for resource in strings(rule, "resources") {
            for group in &groups {
                add(if group.is_empty() {
                    resource.into()
                } else {
                    format!("{resource}.{group}")
                });
            }
        }
        for url in strings(rule, "nonResourceURLs") {
            add(format!("URL: {url}"));
        }
    }
    grouped
}

fn permission_row<'a>(
    number: Option<usize>,
    name: &str,
    verbs: impl IntoIterator<Item = &'a str>,
    p: P,
) -> El {
    let mut item = row()
        .w_full()
        .center_y()
        .px(14.)
        .py(7.)
        .gap(8.)
        .hover(p.hover);
    if let Some(number) = number {
        item = item.child(label(number.to_string(), 11.5, 600., p.dim).min_w(16.));
    }
    item = item.child(mono(name, 12., 500., p.fg).grow(1.).help(name.to_owned()));
    let mut chips = row().flex_wrap().gap(4.).max_w(185.);
    for verb in verbs {
        let ink = match verb {
            "get" | "list" | "watch" => p.blue,
            "create" | "update" | "patch" => p.green,
            "delete" | "deletecollection" => p.red,
            "*" => purple(p),
            _ => p.sub,
        };
        chips = chips.child(token(if verb == "*" { "all" } else { verb }, ink));
    }
    item.child(chips)
}

fn role_permissions(s: &Workspace, rules: &[Value], p: P) -> El {
    let state = &s.grid.inspection;
    let query = state.role_query.text.to_lowercase();
    let grouped = grouped_permissions(rules, &query);
    let (title, icon) = if state.role_rules {
        ("Group by resource", &i::DOWN)
    } else {
        ("Show as rules", &i::SPACES)
    };
    let head = section(s, "role-permissions", "Permissions", &i::LOCK, p)
        .child(token(&grouped.len().to_string(), p.sub))
        .child(space())
        .child(
            tool("role-view-toggle", title, icon, p)
                .size(24., 24.)
                .on_press(|s: &mut Workspace| {
                    s.grid.inspection.role_rules = !s.grid.inspection.role_rules
                }),
        );
    let body = col().w_full().child(head);
    if !s.section_open("role-permissions") {
        return body;
    }
    let mut card = group_for(p).child(
        row().w_full().px(14.).py(7.).child(
            search(
                field(
                    &state.role_query,
                    "role-search",
                    "Filter permissions...",
                    p,
                    24.,
                )
                .on_edit(|s: &mut Workspace| &mut s.grid.inspection.role_query),
                p,
                24.,
            )
            .w_full(),
        ),
    );
    if state.role_rules {
        for (index, rule) in rules.iter().enumerate() {
            let resources = strings(rule, "resources");
            let verbs = strings(rule, "verbs");
            if !query.is_empty()
                && !resources
                    .iter()
                    .chain(&verbs)
                    .any(|s| s.to_lowercase().contains(&query))
            {
                continue;
            }
            let title = if resources.is_empty() {
                "URLs".into()
            } else {
                resources.join(", ")
            };
            card = card
                .child(line(p))
                .child(permission_row(Some(index + 1), &title, verbs, p));
            let groups = strings(rule, "apiGroups");
            if groups.first().is_some_and(|group| !group.is_empty()) {
                card = card.child(
                    label(format!("API: {}", groups.join(", ")), 11.5, 400., p.dim)
                        .pl(38.)
                        .pb(7.),
                );
            }
        }
    } else if grouped.is_empty() && !query.is_empty() {
        card = card.child(paragraph("No matching permissions", p.sub));
    } else {
        for (name, verbs) in grouped {
            card = card
                .child(line(p))
                .child(permission_row(None, &name, verbs, p));
        }
    }
    body.child(card)
}

pub(super) fn role(s: &Workspace, v: &Value, p: P) -> El {
    let rules = list(v, "rules");
    let aggregation = &v["aggregationRule"];
    let selectors = list(aggregation, "clusterRoleSelectors");
    let mut body = col()
        .w_full()
        .child(section(s, "role-info", "Role Info", &i::LOCK, p));
    if s.section_open("role-info") {
        let mut card = group_for(p)
            .child(scope_row(val(v, "kind") == "ClusterRole", p))
            .child(line(p))
            .child(prop("Rules", &rules.len().to_string(), p.sub, p));
        if aggregation.is_object() {
            card = card
                .child(line(p))
                .child(prop("Type", "Aggregated", purple(p), p))
                .child(line(p))
                .child(prop("Selectors", &selectors.len().to_string(), p.sub, p));
        }
        body = body.child(card);
    }
    body = body
        .child(el().h(14.))
        .child(hline(p))
        .child(metadata(s, v, None, p));
    if aggregation["clusterRoleSelectors"].is_array() {
        body = body.child(section(s, "role-aggregation", "Aggregation", &i::SPACES, p));
        if s.section_open("role-aggregation") {
            let mut card = group_for(p);
            for selector in selectors {
                if let Some(labels) = selector["matchLabels"].as_object() {
                    for (key, value) in labels {
                        if let Some(value) = value.as_str() {
                            card = card.child(paragraph(&format!("{key}={value}"), p.blue));
                        }
                    }
                }
            }
            body = body.child(card);
        }
        body = body.child(el().h(14.)).child(hline(p));
    }
    if !rules.is_empty() {
        body = body
            .child(role_permissions(s, rules, p))
            .child(el().h(14.))
            .child(hline(p));
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use serde_json::json;

    fn grants() -> Value {
        let path = json!({
            "binding":{"kind":"RoleBinding","name":"read-workloads","namespace":"shop"},
            "role":{"kind":"ClusterRole","name":"system:reader"},
            "scope":"shop","via":"system:serviceaccounts",
            "rule":{"source":"aggregate:read","verbs":["get"],"resources":["pods"],
            "apiGroups":[""],"resourceNames":["checkout-1"]}
        });
        json!({"subject":{"kind":"ServiceAccount","name":"checkout","namespace":"shop"},
            "rows":[{"group":"","resource":"pods","cells":{
                "get":{"allowed":true,"limited":true,"paths":[path]},
                "list":{"allowed":false}
            }}],"bindings":[path]})
    }

    #[test]
    fn permission_cell_opens_grant_chain() {
        let mut rt = setup("detail");
        click(&mut rt, "metadata");
        click(&mut rt, "inspect-group-metrics");
        click(&mut rt, "inspect-group-permissions");
        rt.update(|s, _| s.grid.inspection.matrix = Some(Ok(grants())));
        settle(&mut rt);
        assert!(rt.find("grant-0-binding").is_none());
        click(&mut rt, "permission-0-get");
        assert!(rt.find("grant-0-binding").is_some());
        assert!(rt.find("grant-0-role").is_some());
        assert!(rt.find("grant-0-source").is_some());
        click(&mut rt, "permission-0-get");
        assert!(rt.find("grant-0-binding").is_none());
    }
    use crate::{engine::Request, tests::input};
    use std::sync::mpsc::{Receiver, channel};
    type Rt = rune::Runtime<Workspace>;
    // Rune retains exiting nodes for animations. Ignore them just as find() does.
    fn shown(rt: &Rt, content: &str) -> bool {
        rt.elements()
            .iter()
            .any(|e| !e.exiting && e.opacity > 0. && e.text.as_deref() == Some(content))
    }
    fn expose(rt: &mut Rt, key: &str) {
        rt.update(|_, tx| tx.scroll_into_view(key.to_owned()));
        settle(rt);
    }
    fn hit(rt: &mut Rt, key: &str) {
        expose(rt, key);
        click(rt, key);
    }
    fn request(rx: &Receiver<Request>, expected: &str) -> u64 {
        for req in rx.try_iter() {
            match req {
                Request::Operation(id, path, None) => {
                    assert_eq!(path, expected);
                    return id;
                }
                Request::Details(..) | Request::Watch(..) | Request::Counts(..) => (),
                _ => panic!("only expected reads from the inspector"),
            }
        }
        panic!("no request for {expected}")
    }
    fn respond(rt: &mut Rt, id: u64, body: Value) {
        rt.update(|s, _| assert!(s.inspection_response(id, &Ok(body.clone()))));
        settle(rt);
    }
    fn role_fixture() -> Value {
        json!({"kind":"ClusterRole","apiVersion":"rbac.authorization.k8s.io/v1",
          "metadata":{"name":"system:reader","uid":"role-1"},
          "aggregationRule":{"clusterRoleSelectors":[{"matchLabels":{"include-in-role":"yes"}}]},
          "rules":[{"verbs":["get","watch"],"resources":["deployments"],"apiGroups":["apps"]},
                   {"verbs":["watch","list"],"resources":["deployments"],"apiGroups":["apps"]},
                   {"verbs":["*"],"resources":["pods"]},
                   {"verbs":["get"],"nonResourceURLs":["/healthz"]}]})
    }
    fn binding_fixture() -> Value {
        json!({"kind":"RoleBinding","apiVersion":"rbac.authorization.k8s.io/v1",
               "metadata":{"name":"read-workloads","uid":"binding-1","namespace":"shop"},
               "roleRef":{"kind":"ClusterRole","apiGroup":"rbac.authorization.k8s.io","name":"system:reader"},
               "subjects":[{"kind":"User","name":"alice"},{"kind":"Group","name":"developers"},
                    {"kind":"ServiceAccount","name":"ci","namespace":"tools"}]})
    }
    const BINDING_PERMS: &str =
        "rbac/binding?cluster=demo%2Dwest&kind=RoleBinding&name=read%2Dworkloads&namespace=shop";
    const ROLE_PERMS: &str =
        "rbac/role?cluster=demo%2Dwest&kind=ClusterRole&name=system%3Areader&namespace=";
    const SOURCE_PERMS: &str =
        "rbac/role?cluster=demo%2Dwest&kind=ClusterRole&name=aggregate%3Aread&namespace=";
    const MATRIX: &str = "rbac/subject?cluster=demo%2Dwest&kind=ServiceAccount&name=checkout&subjectNamespace=shop&namespace=shop";
    const BINDING: &str = "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/RoleBinding/shop/read%2Dworkloads?cluster=demo%2Dwest&fresh=1";
    const ROLE: &str = "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/ClusterRole/%5F/system%3Areader?cluster=demo%2Dwest&fresh=1";

    fn open_matrix(matrix: Value, size: (f32, f32)) -> (Rt, Receiver<Request>) {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        let mut rt = rune::Runtime::new(s, crate::view::render, size, rune::Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        hit(&mut rt, "metadata");
        hit(&mut rt, "inspect-group-metrics");
        let (tx, rx) = channel();
        // Install a disconnected, in-memory transport before enabling request dispatch.
        rt.update(|s, _| {
            s.desk.tx = Some(tx.clone());
            s.demo = false;
        });
        settle(&mut rt);
        hit(&mut rt, "inspect-group-permissions");
        respond(&mut rt, request(&rx, MATRIX), matrix);
        (rt, rx)
    }

    #[test]
    fn drill_down_role_history_and_subject_with_read_requests() {
        let (mut rt, rx) = open_matrix(grants(), (1440., 900.));
        let uid = rt.state.inspected().selected_uid.clone();
        let denied = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("permission-0-list"))
            .unwrap();
        assert!(denied.disabled);
        let [x, y, w, h] = denied.rect;
        rt.pointer_down(x + w / 2., y + h / 2.);
        rt.pointer_up(x + w / 2., y + h / 2.);
        settle(&mut rt);
        assert!(rt.state.grid.inspection.grant.is_none());
        hit(&mut rt, "permission-0-get");
        assert!(shown(&rt, "Why this subject can get pods"));
        assert!(shown(&rt, "get pods (core) only checkout-1"));
        assert!(shown(&rt, "as system:serviceaccounts"));
        assert!(rx.try_recv().is_err());
        hit(&mut rt, "grant-0-binding");
        respond(&mut rt, request(&rx, BINDING), binding_fixture());
        let binding_access = request(&rx, BINDING_PERMS);
        hit(&mut rt, "inspect-group-rbac-matrix");
        rt.update(|s, _| assert!(!s.inspection_response(binding_access, &Ok(grants()))));
        hit(&mut rt, "inspect-group-rbac-matrix");
        respond(
            &mut rt,
            request(&rx, BINDING_PERMS),
            json!({"matrix":grants(),"subjects":binding_fixture()["subjects"]}),
        );
        assert!(rt.find("permission-subject-0").is_none());
        assert!(rt.find("permission-subject-1").is_none());
        assert!(rt.find("permission-subject-2").is_some());
        assert!(rt.find("binding-subject-0").is_none());
        assert!(rt.find("binding-subject-1").is_none());
        assert!(shown(&rt, "alice"));
        assert!(shown(&rt, "developers"));
        assert!(shown(&rt, "ci (tools)"));
        hit(&mut rt, "inspect-group-subjects");
        assert!(rt.find("binding-subject-2").is_none());
        hit(&mut rt, "inspect-group-subjects");
        hit(&mut rt, "inspect-group-binding");
        assert!(rt.find("binding-role").is_none());
        hit(&mut rt, "inspect-group-binding");
        hit(&mut rt, "binding-role");
        respond(&mut rt, request(&rx, ROLE), role_fixture());
        respond(&mut rt, request(&rx, ROLE_PERMS), json!({"rows":[]}));
        assert!(shown(&rt, "This role has no rules."));
        assert!(shown(&rt, "Cluster"));
        assert!(shown(&rt, "Aggregated"));
        assert!(shown(&rt, "deployments.apps"));
        assert!(shown(&rt, "all"));
        assert!(shown(&rt, "URL: /healthz"));
        assert!(!shown(&rt, "include-in-role=yes"));
        hit(&mut rt, "inspect-group-role-aggregation");
        assert!(shown(&rt, "include-in-role=yes"));
        hit(&mut rt, "inspect-group-role-info");
        assert!(!rt.state.section_open("role-info"));
        assert!(!shown(&rt, "Aggregated"));
        hit(&mut rt, "inspect-group-role-permissions");
        assert!(rt.find("role-search").is_none());
        hit(&mut rt, "inspect-group-role-permissions");
        expose(&mut rt, "role-search");
        input(&mut rt, "role-search", "WATCH");
        assert!(shown(&rt, "No matching permissions"));
        hit(&mut rt, "role-view-toggle");
        assert!(shown(&rt, "API: apps"));
        assert!(shown(&rt, "deployments"));
        assert!(!shown(&rt, "URLs"));
        hit(&mut rt, "role-view-toggle");
        assert!(shown(&rt, "No matching permissions"));
        hit(&mut rt, "inspect-back");
        // Navigation briefly reselects the underlying Pod. It must not be
        // possible for its permission response to replace the linked binding.
        let stale = request(&rx, MATRIX);
        respond(&mut rt, request(&rx, BINDING), binding_fixture());
        rt.update(|s, _| assert!(!s.inspection_response(stale, &Ok(grants()))));
        respond(
            &mut rt,
            request(&rx, BINDING_PERMS),
            json!({"matrix":grants(),"subjects":binding_fixture()["subjects"]}),
        );
        assert!(rt.state.grid.inspection.role_query.text.is_empty());
        hit(&mut rt, "binding-subject-2");
        let id = request(
            &rx,
            "cluster/resource/%5F/v1/ServiceAccount/tools/ci?cluster=demo%2Dwest&fresh=1",
        );
        let access = request(
            &rx,
            "rbac/subject?cluster=demo%2Dwest&kind=ServiceAccount&name=ci&subjectNamespace=tools&namespace=tools",
        );
        respond(
            &mut rt,
            id,
            json!({"kind":"ServiceAccount","apiVersion":"v1","metadata":{"name":"ci","namespace":"tools","uid":"account-1"}}),
        );
        respond(&mut rt, access, json!({"rows":[]}));
        assert!(shown(
            &rt,
            "No binding grants this service account anything."
        ));
        assert_eq!(rt.state.inspected().selected_uid, uid);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn compact_filter_provenance_reload_and_replacement() {
        let mut matrix = grants();
        let mut rows = vec![];
        for i in 0..15 {
            rows.push(json!({"resource":format!("widgets-{i}"),"group":"apps","cells":{}}));
        }
        rows.push(matrix["rows"][0].clone());
        matrix["rows"] = json!(rows);
        matrix["bindings"][0]["roleMissing"] = json!(true);
        matrix["nonResourceURLs"] = json!([{"url":"/healthz","verbs":["get"]}]);
        let (mut rt, rx) = open_matrix(matrix, (1024., 720.));
        assert!(rt.find("binding-0-role").is_some());
        assert!(shown(&rt, "role missing"));
        expose(&mut rt, "permission-search");
        input(&mut rt, "permission-search", "PODS");
        assert!(rt.find("permission-0-get").is_none());
        hit(&mut rt, "permission-15-get");
        assert!(shown(&rt, "/healthz"));
        hit(&mut rt, "grant-0-source");
        let id = request(
            &rx,
            "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/ClusterRole/%5F/aggregate%3Aread?cluster=demo%2Dwest&fresh=1",
        );
        hit(&mut rt, "reload-link");
        let latest = request(
            &rx,
            "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/ClusterRole/%5F/aggregate%3Aread?cluster=demo%2Dwest&fresh=1",
        );
        let mut role = role_fixture();
        role["metadata"]["name"] = json!("aggregate:read");
        rt.update(|s, _| assert!(!s.inspection_response(id, &Ok(role.clone()))));
        respond(&mut rt, latest, role.clone());
        let access = request(&rx, SOURCE_PERMS);
        rt.update(|s, _| {
            assert!(s.inspection_response(access, &Err("Role view unavailable".into())))
        });
        settle(&mut rt);
        assert!(shown(&rt, "Role view unavailable"));
        assert!(shown(&rt, "deployments.apps"));
        expose(&mut rt, "role-search");
        input(&mut rt, "role-search", "APPs");
        assert!(shown(&rt, "deployments.apps"));
        assert!(!shown(&rt, "URL: /healthz"));
        let snapshot = rt.state.grid.inspection.snapshot();
        assert_eq!(snapshot["selected"]["uid"], "role-1");
        assert!(snapshot.get("rules").is_none());
        hit(&mut rt, "reload-link");
        role["metadata"]["uid"] = json!("role-2");
        respond(
            &mut rt,
            request(
                &rx,
                "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/ClusterRole/%5F/aggregate%3Aread?cluster=demo%2Dwest&fresh=1",
            ),
            role,
        );
        assert!(rt.state.grid.inspection.data.as_ref().unwrap().is_err());
        assert!(!shown(&rt, "deployments.apps"));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn wildcard_cluster_binding_to_subject_chip() {
        let path = json!({
            "binding":{"kind":"ClusterRoleBinding","name":"read-cluster"},
            "role":{"kind":"ClusterRole","name":"system:reader"},
            "scope":"","rule":{"resources":["*"],"apiGroups":["*"],"verbs":["*"]}
        });
        let matrix = json!({"rows":[{"group":"*","resource":"*","cells":{
            "get":{"allowed":true,"paths":[path]}
        }}],"bindings":[path]});
        let (mut rt, rx) = open_matrix(matrix.clone(), (1440., 900.));
        hit(&mut rt, "permission-0-get");
        assert!(shown(&rt, "cluster-wide"));
        assert!(shown(&rt, "* * (*)"));
        hit(&mut rt, "binding-0-binding");
        let mut binding = binding_fixture();
        binding["kind"] = json!("ClusterRoleBinding");
        binding["metadata"] = json!({"uid":"binding-3","name":"read-cluster"});
        respond(
            &mut rt,
            request(
                &rx,
                "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/ClusterRoleBinding/%5F/read%2Dcluster?cluster=demo%2Dwest&fresh=1",
            ),
            binding.clone(),
        );
        let access = request(
            &rx,
            "rbac/binding?cluster=demo%2Dwest&kind=ClusterRoleBinding&name=read%2Dcluster&namespace=",
        );
        respond(
            &mut rt,
            access,
            json!({"matrix":matrix,"subjects":binding["subjects"]}),
        );
        assert!(shown(&rt, "tools/ci"));
        hit(&mut rt, "permission-subject-2");
        let account = request(
            &rx,
            "cluster/resource/%5F/v1/ServiceAccount/tools/ci?cluster=demo%2Dwest&fresh=1",
        );
        let access = request(
            &rx,
            "rbac/subject?cluster=demo%2Dwest&kind=ServiceAccount&name=ci&subjectNamespace=tools&namespace=tools",
        );
        respond(
            &mut rt,
            account,
            json!({"kind":"ServiceAccount","apiVersion":"v1","metadata":{"name":"ci","namespace":"tools","uid":"account-1"}}),
        );
        respond(&mut rt, access, json!({"rows":[]}));
        assert!(shown(
            &rt,
            "No binding grants this service account anything."
        ));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn scoped_role_empty_rules_and_missing_binding_role() {
        let (mut rt, rx) = open_matrix(grants(), (1440., 900.));
        hit(&mut rt, "binding-0-binding");
        let mut binding = binding_fixture();
        binding["roleRef"] = json!({"kind":"Role","name":"reader"});
        respond(&mut rt, request(&rx, BINDING), binding);
        respond(
            &mut rt,
            request(&rx, BINDING_PERMS),
            json!({"matrix":{"rows":[],"warnings":["Role reader missing"]}}),
        );
        assert!(shown(&rt, "Role reader missing"));
        hit(&mut rt, "binding-role");
        let id = request(
            &rx,
            "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/Role/shop/reader?cluster=demo%2Dwest&fresh=1",
        );
        rt.update(|s, _| assert!(s.inspection_response(id, &Err("Role not found".into()))));
        settle(&mut rt);
        assert!(shown(&rt, "Role not found"));
        assert!(rx.try_recv().is_err());
        hit(&mut rt, "reload-link");
        let id = request(
            &rx,
            "cluster/resource/rbac%2Eauthorization%2Ek8s%2Eio/v1/Role/shop/reader?cluster=demo%2Dwest&fresh=1",
        );
        respond(
            &mut rt,
            id,
            json!({"kind":"Role","apiVersion":"rbac.authorization.k8s.io/v1",
            "metadata":{"name":"reader","namespace":"shop","uid":"role-3"},"rules":[]}),
        );
        respond(
            &mut rt,
            request(
                &rx,
                "rbac/role?cluster=demo%2Dwest&kind=Role&name=reader&namespace=shop",
            ),
            json!({"rows":[]}),
        );
        assert!(shown(&rt, "This role has no rules."));
        assert!(rt.find("role-view-toggle").is_none());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn direct_role_matrix_and_rules_use_independent_filters() {
        let (mut rt, rx) = open_matrix(grants(), (1440., 900.));
        hit(&mut rt, "permission-0-get");
        hit(&mut rt, "grant-0-role");
        respond(&mut rt, request(&rx, ROLE), role_fixture());
        let mut matrix = grants();
        let mut rows = vec![matrix["rows"][0].clone()];
        for i in 0..8 {
            rows.push(json!({"resource":format!("widgets-{i}"),"group":"apps","cells":{}}));
        }
        matrix["rows"] = json!(rows);
        matrix["subject"] = Value::Null;
        respond(&mut rt, request(&rx, ROLE_PERMS), matrix);
        expose(&mut rt, "role-search");
        input(&mut rt, "role-search", "apps");
        assert!(shown(&rt, "deployments.apps"));
        expose(&mut rt, "permission-search");
        input(&mut rt, "permission-search", "pods");
        assert!(rt.find("permission-1-get").is_none());
        assert_eq!(rt.state.grid.inspection.role_query.text, "apps");
        assert_eq!(rt.state.grid.inspection.permission_query.text, "pods");
        hit(&mut rt, "permission-0-get");
        assert!(shown(&rt, "Why this role can get pods"));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn role_scope_validation_grouping_and_tones() {
        for (kind, ns) in [
            ("Role", "shop"),
            ("RoleBinding", "shop"),
            ("ClusterRole", ""),
            ("ClusterRoleBinding", ""),
        ] {
            assert!(Link::rbac(kind, "system:Test_read.only", ns).is_some());
            assert!(
                Link::rbac(
                    kind,
                    "system:Test_read.only",
                    if ns.is_empty() { "shop" } else { "" }
                )
                .is_none()
            );
        }
        for name in ["", "..", ".", "a/b", "a%2fb", "?x", "bad name"] {
            assert!(Link::rbac("Role", name, "shop").is_none());
        }
        assert!(Link::rbac("Secret", "no", "shop").is_none());
        assert!(!Link::core("ServiceAccount", "system:reader", "shop").valid());
        let mut v = binding_fixture();
        v["roleRef"]["kind"] = json!("Role");
        assert_eq!(binding_role(&v).unwrap().namespace, "shop");
        v["kind"] = json!("ClusterRoleBinding");
        assert!(binding_role(&v).is_none());
        let role = role_fixture();
        let grouped = grouped_permissions(list(&role, "rules"), "");
        assert_eq!(
            grouped["deployments.apps"],
            BTreeSet::from(["get", "watch", "list"])
        );
        assert_eq!(grouped["URL: /healthz"], BTreeSet::from(["get"]));
        let mut matrix = grants();
        matrix["verbs"] = json!(["get", "deletecollection", "use", "bind"]);
        matrix["rows"][0]["cells"]["use"] = matrix["rows"][0]["cells"]["get"].clone();
        assert_eq!(
            compact_verbs(&matrix),
            [
                "get", "list", "watch", "create", "update", "patch", "delete", "use"
            ]
        );
        let row = &matrix["rows"][0];
        let mut cell = row["cells"]["get"].clone();
        assert_eq!(Tone::for_cell(row, &cell), Tone::Limited);
        cell["limited"] = json!(false);
        assert_eq!(Tone::for_cell(row, &cell), Tone::Allowed);
        cell["paths"][0]["rule"]["verbs"] = json!(["*"]);
        assert_eq!(Tone::for_cell(row, &cell), Tone::Wildcard);
        assert_eq!(Tone::for_cell(row, &row["cells"]["list"]), Tone::Denied);
    }
}
