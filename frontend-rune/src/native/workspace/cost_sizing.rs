use super::*;

const VERDICTS: [(&str, &str); 6] = [
    ("under-provisioned", "Under-provisioned"),
    ("no-requests", "No requests"),
    ("over-provisioned", "Over-provisioned"),
    ("hpa-coupled", "Scaled by HPA"),
    ("right-sized", "Right-sized"),
    ("insufficient-data", "Not enough data"),
];
pub(super) fn verdict(v: &Value, p: P) -> El {
    let code = val(v, "verdict");
    let caption = VERDICTS
        .iter()
        .find(|(k, _)| *k == code)
        .map_or(code, |(_, title)| *title);
    let ink = match code {
        "under-provisioned" => p.red,
        "over-provisioned" | "hpa-coupled" => p.blue,
        "no-requests" => p.orange,
        "right-sized" => p.green,
        _ => p.sub,
    };
    badge(caption, ink)
}
pub(super) fn methodology(f: &Panel, p: P) -> El {
    let data = &f.data["data"];
    let mut body=col().w_full().gap(9.)
        .child(note("The engine reads container usage history, separates warm-up from steady use where possible, and evaluates CPU demand and peak memory. Profiles choose a starting percentile and a memory safety margin.",p.sub));
    for (profile, cpu, pct, floor) in [
        ("Conservative", 99, 30, 64),
        ("Balanced", 95, 15, 32),
        ("Aggressive", 90, 10, 16),
    ] {
        body = body.child(line(
            profile,
            format!("CPU P{cpu} · peak memory + {pct}% or {floor}Mi, whichever is larger"),
            p,
        ));
    }
    body=body.child(label("What changes the estimate",13.,600.,p.fg))
        .child(note("OOM kills, CPU throttling, traffic shifts and uneven replicas can raise the recommendation. Sparse observations reduce confidence. Check the per-container findings before changing any requests.",p.sub))
        .child(label("Autoscaling",13.,600.,p.fg))
        .child(note("Changing the request changes an HPA utilization target. Use its paired target when available. Check which resources are already managed by a VPA.",p.sub))
        .child(label("Cost and validation",13.,600.,p.fg))
        .child(note("Projected savings value reserved CPU and memory at the observed replica count. A bill falls only when capacity is released. Backtests compare estimates with later demand.",p.sub));
    let c = &data["calibration"];
    if c.is_object() {
        body = body.child(line(
            "Backtest",
            format!(
                "{} calibrated · {} containers · {} memory breaches",
                c["calibrated"], c["containers"], c["memBreaches"]
            ),
            p,
        ));
    }
    body
}

pub(super) fn primary_container(w: &Value) -> Option<&Value> {
    let containers = list(w, "containers");
    let volume = |c: &Value| number(&c["cpu"], "request") + number(&c["memory"], "request") / GIB;
    let rank = |c: &Value| {
        (
            c["verdict"] != w["verdict"],
            matches!(val(c, "container"), "istio-proxy" | "linkerd-proxy"),
        )
    };
    containers.iter().min_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| volume(b).total_cmp(&volume(a)))
    })
}
fn dim(w: &Value, key: &str) -> String {
    match key {
        "namespace" if !val(w, "vclusterNamespace").is_empty() => {
            format!("{} › {}", val(w, "namespace"), val(w, "vclusterNamespace"))
        }
        "release" => val(&w["labels"], "app.kubernetes.io/instance").to_owned(),
        "team" => first(
            &w["labels"],
            &["team", "owner", "app.kubernetes.io/part-of"],
        )
        .to_owned(),
        _ => val(w, key).to_owned(),
    }
}
fn dismissed(w: &Value) -> bool {
    let d = list(w, "dismissed");
    let containers = list(w, "containers");
    d.iter().any(|x| val(x, "container").is_empty())
        || (!containers.is_empty()
            && containers
                .iter()
                .all(|c| d.iter().any(|x| x["container"] == c["container"])))
}
fn accepts(w: &Value, s: &State, q: &str) -> bool {
    if (!s.dismissed && dismissed(w))
        || (s.savings > 0 && number(w, "monthlySavings") < (s.savings as f64))
        || ["verdict", "namespace", "release", "team", "kind"]
            .iter()
            .any(|key| !s.accepts(key, &dim(w, key)))
    {
        return false;
    }
    q.is_empty()
        || ["name", "namespace", "vclusterNamespace", "kind"]
            .iter()
            .any(|k| val(w, k).to_lowercase().contains(q))
        || w["labels"].as_object().is_some_and(|m| {
            m.values()
                .filter_map(Value::as_str)
                .any(|x| x.to_lowercase().contains(q))
        })
        || list(w, "containers")
            .iter()
            .any(|c| val(c, "container").to_lowercase().contains(q))
}
pub(super) fn matching<'a>(rows: &'a [Value], s: &State, q: &str) -> Vec<(usize, &'a Value)> {
    let mut matched: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, w)| accepts(w, s, q))
        .collect();
    let key = |v: &Value| match s.sort {
        "savings" => -number(v, "monthlySavings"),
        "cpu" | "memory" => primary_container(v).map_or(0., |c| {
            let x = &c[s.sort];
            let from = number(x, "request");
            if from > 0. {
                number(x, "recommended") / from - 1.
            } else {
                0.
            }
        }),
        _ => -number(v, "riskScore"),
    };
    matched.sort_by(|(_, a), (_, b)| {
        if s.sort == "name" {
            val(a, "name").cmp(val(b, "name"))
        } else {
            key(a).total_cmp(&key(b))
        }
    });
    matched
}
fn settings(f: &Panel, p: P) -> El {
    let mut profiles = strip();
    for (key, name) in [
        ("conservative", "Conservative"),
        ("balanced", "Balanced"),
        ("aggressive", "Aggressive"),
        ("7d", "7 days"),
        ("14d", "14 days"),
        ("28d", "28 days"),
    ] {
        let selected = f.metric == key || f.range == key;
        profiles = profiles.child(
            toggle(&format!("sizing-{key}"), name, selected, p).on_press(
                move |s: &mut Workspace| {
                    s.tour.dismiss_target();
                    if selected {
                        return;
                    }
                    let f = &mut s.panel;
                    if key.as_bytes()[0].is_ascii_digit() {
                        f.range = key.into()
                    } else {
                        f.metric = key.into()
                    }
                    f.second = TextEdit::default();
                    f.cost.selected.clear();
                    f.pending = None;
                    f.data = Value::Null;
                    s.load_cost(false)
                },
            ),
        )
    }
    controls(profiles)
}
fn filters(mut body: El, f: &Panel, rows: &[Value], p: P) -> El {
    let c = &f.cost;
    let mut tabs = strip();
    for (key, title) in [
        ("namespace", "Namespace"),
        ("release", "Release"),
        ("team", "Team"),
        ("kind", "Kind"),
    ] {
        tabs = tabs.child(facet_button(f, key, title, p));
    }
    tabs = tabs.child(
        toggle("sizing-dismissed", "Show dismissed", c.dismissed, p)
            .on_press(|s: &mut Workspace| s.panel.cost.dismissed = !s.panel.cost.dismissed),
    );
    body = body.child(controls(tabs).key("sizing-filters"));
    if !c.facet.is_empty() {
        body = body.child(facet(f, rows.iter().map(|w| dim(w, c.facet)), p))
    }
    let mut actions = strip();
    for (value, title) in [(0, "Any savings"), (5, "$5+"), (20, "$20+"), (100, "$100+")] {
        actions = actions.child(
            toggle(&format!("sizing-min-{value}"), title, c.savings == value, p)
                .on_press(move |s: &mut Workspace| s.panel.cost.savings = value),
        )
    }
    actions = actions.child(label("Group by", 11., 500., p.sub));
    for (key, title) in [
        ("namespace", "Namespace"),
        ("release", "Release"),
        ("none", "None"),
    ] {
        actions = actions.child(
            toggle(
                &format!("sizing-group-{key}"),
                title,
                c.group == key || (c.group.is_empty() && key == "namespace"),
                p,
            )
            .on_press(move |s: &mut Workspace| s.panel.cost.group = key),
        )
    }
    let mut sorts = strip();
    for (key, title) in [
        ("risk", "Most urgent"),
        ("savings", "Biggest savings"),
        ("cpu", "Largest CPU cut"),
        ("memory", "Largest memory cut"),
        ("name", "Name"),
    ] {
        sorts = sorts.child(
            toggle(
                &format!("sizing-sort-{key}"),
                title,
                c.sort == key || (c.sort.is_empty() && key == "risk"),
                p,
            )
            .on_press(move |s: &mut Workspace| s.panel.cost.sort = key),
        )
    }
    let mut filters = strip();
    for (code, title) in VERDICTS {
        let n = rows.iter().filter(|w| w["verdict"] == code).count();
        filters = filters.child(
            toggle(
                &format!("sizing-verdict-{code}"),
                &format!("{title}  {n}"),
                c.has("verdict", code),
                p,
            )
            .on_press(move |s: &mut Workspace| s.panel.cost.toggle("verdict", code.into())),
        )
    }
    body.child(controls(actions))
        .child(controls(sorts))
        .child(controls(filters))
}
fn controls_for_group(
    f: &Panel,
    group: &str,
    rows: &[(usize, &Value)],
    p: P,
    first: &mut bool,
) -> El {
    let c = &f.cost;
    let mut out = col().w_full().gap(1.);
    if !group.is_empty() {
        let id = group.to_string();
        let hidden = c.collapsed.contains(group);
        let at_risk = rows
            .iter()
            .filter(|(_, w)| w["verdict"] == "under-provisioned")
            .count();
        let savings: f64 = rows
            .iter()
            .map(|(_, w)| number(w, "monthlySavings").max(0.))
            .sum();
        out = out.child(
            area(format!("sizing-collapse-{group}"), group, p)
                .w_full()
                .h(28.)
                .px(8.)
                .gap(6.)
                .fill(p.ctrl)
                .child(label(if hidden { "›" } else { "⌄" }, 13., 600., p.sub))
                .child(label(group, 12., 600., p.fg).grow(1.))
                .child(label(
                    format!(
                        "{} workloads · {at_risk} at risk · {}/mo",
                        rows.len(),
                        money(savings)
                    ),
                    11.5,
                    500.,
                    p.sub,
                ))
                .on_press(move |s: &mut Workspace| toggle_set(&mut s.panel.cost.collapsed, &id)),
        );
        if hidden {
            return out;
        }
    }
    for &(index, w) in rows {
        let id = identity(w);
        let name = val(w, "name");
        let selected = c.selected.contains(&id);
        let secondary = format!(
            "{} · {} · {} replicas · {} confidence",
            val(w, "kind"),
            dim(w, "namespace"),
            inventory::num(w, "replicas"),
            val(w, "confidence")
        );
        let mut description = col()
            .w(0.)
            .grow(1.)
            .gap(3.)
            .child(label(name, 13., 550., p.fg).help(name.to_owned()))
            .child(label(&secondary, 11.5, 400., p.sub).help(secondary));
        if let Some(item) = primary_container(w) {
            let cpu = &item["cpu"];
            let mem = &item["memory"];
            description = description.child(label(
                format!(
                    "CPU {} → {}    Memory {} → {}",
                    quantity("cpu", number(cpu, "request")),
                    quantity("cpu", number(cpu, "recommended")),
                    quantity("memory", number(mem, "request")),
                    quantity("memory", number(mem, "recommended"))
                ),
                11.5,
                400.,
                p.sub,
            ))
        }
        let mut open = area(format!("report-row-{index}"), name, p)
            .grow(1.)
            .min_w(0.)
            .h(65.)
            .gap(8.)
            .child(description)
            .child(verdict(w, p));
        if w["carried"] == true {
            open = open.child(
                badge("Stale", p.orange).help(format!("Report from {}", val(w, "computedAt"))),
            )
        }
        if dismissed(w) {
            open = open.child(badge("Dismissed", p.sub))
        }
        if w["priced"] == true {
            open = open.child(label(
                format!("{}/mo", money(number(w, "monthlySavings"))),
                12.,
                550.,
                p.fg,
            ))
        }
        let row_ = if *first {
            *first = false;
            row().key("sizing-first-row")
        } else {
            row()
        };
        out = out.child(
            row_.w_full()
                .h(65.)
                .gap(6.)
                .center_y()
                .child(
                    toggle(
                        &format!("sizing-select-{index}"),
                        if selected { "☑" } else { "☐" },
                        selected,
                        p,
                    )
                    .help(format!("Select {name}"))
                    .on_press(move |s: &mut Workspace| toggle_set(&mut s.panel.cost.selected, &id)),
                )
                .child(open.child(label("›", 15., 500., p.sub)).on_press(
                    move |s: &mut Workspace| {
                        s.tour.dismiss_target();
                        s.cost_evidence(index)
                    },
                )),
        )
    }
    out
}
pub(super) fn dashboard(mut body: El, f: &Panel, p: P) -> El {
    let d = &f.data["data"];
    let c = &f.cost;
    let rows = list(d, "workloads");
    body = body
        .child(settings(f, p).key("sizing-profile"))
        .child(filter_bar(f, p));
    for key in ["refreshError", "error", "message"] {
        if !val(d, key).is_empty() {
            body = body.child(note(val(d, key), p.orange))
        }
    }
    if d["podsStale"] == true || d["stale"] == true {
        body = body.child(note(
            format!(
                "Showing the previous report from {}. Some workloads may have changed.",
                val(d, "computedAt")
            ),
            p.orange,
        ));
    }
    let progress = &d["progress"];
    if progress.is_object() || d["status"] == "computing" {
        let done = inventory::num(progress, "done");
        let total = inventory::num(progress, "total");
        let color = if progress["paused"] == true {
            p.orange
        } else {
            p.blue
        };
        body = body.child(
            block(p)
                .key("sizing-progress")
                .child(label("Analysing usage history", 14., 600., p.fg))
                .child(note(
                    format!("{} · {done} of {total} namespaces", val(progress, "stage")),
                    p.sub,
                ))
                .child(meter(100. * done as f64 / total.max(1) as f64, color, p)),
        );
        if rows.is_empty() {
            return body;
        }
    }
    let unavailable = match val(d, "status") {
        "no-history-source" => "No metrics history source",
        "needs-tenant" => "A tenant is required",
        "no-container-data" => "No container metrics",
        "error" => "Unable to read metrics history",
        _ => "",
    };
    if !unavailable.is_empty() {
        return body.child(block(p).key("sizing-unavailable")
            .child(label(unavailable,14.,600.,p.fg))
            .child(note(val(&d["source"],"reason"),p.sub))
            .child(note("Check the cluster metrics configuration. Metrics Server alone does not provide historical container usage.",p.sub))
            .child(bar().child(button("sizing-retry","Retry",p).on_press(|s:&mut Workspace|{s.tour.dismiss_target();s.load_cost(true)}))
                .child(button("sizing-settings","Metrics settings",p).on_press(|s:&mut Workspace|{s.tour.dismiss_target();s.open_panel(Settings)}))));
    }
    let summary = &d["summary"];
    let mut summary_bar = block(p).child(
        row()
            .w_full()
            .gap(8.)
            .child(title(
                "Potential savings",
                format!("{}/mo", money(number(summary, "monthlySavings"))),
                p.green,
                p,
            ))
            .child(title(
                "At risk",
                inventory::num(summary, "under").to_string(),
                p.orange,
                p,
            ))
            .child(title(
                "Can shrink",
                inventory::num(summary, "over").to_string(),
                p.blue,
                p,
            ))
            .child(title(
                "Added cost",
                format!("{}/mo", money(number(summary, "addedCost"))),
                p.fg,
                p,
            )),
    );
    if d["signals"].is_object() {
        let mut signals = strip();
        for (key, name) in [
            ("oomKills", "OOM kills, restarts"),
            ("startupExclusion", "Startup exclusion"),
            ("throttling", "CPU throttling"),
        ] {
            signals = signals.child(badge(
                name,
                if d["signals"][key] == true {
                    p.green
                } else {
                    p.dim
                },
            ));
        }
        summary_bar = summary_bar.child(controls(signals));
    }
    body = filters(body.child(summary_bar.key("sizing-stats")), f, rows, p);
    let matched = matching(rows, c, &f.filter.text.trim().to_lowercase());
    if matched.is_empty() {
        return body.child(label("No matching workloads", 13., 500., p.sub).key("sizing-empty"));
    }
    let ids: Vec<_> = matched.iter().map(|(_, v)| identity(v)).collect();
    let all = ids.iter().all(|id| c.selected.contains(id));
    let mut selection = strip()
        .child(
            toggle(
                "sizing-all",
                if all { "Deselect all" } else { "Select all" },
                all,
                p,
            )
            .on_press(move |s: &mut Workspace| {
                for id in &ids {
                    if all {
                        s.panel.cost.selected.remove(id);
                    } else {
                        s.panel.cost.selected.insert(id.clone());
                    }
                }
            }),
        )
        .child(label(
            format!("{} of {} workloads", matched.len(), rows.len()),
            12.,
            500.,
            p.sub,
        ));
    if !c.selected.is_empty() {
        let amount: f64 = rows
            .iter()
            .filter(|v| c.selected.contains(&identity(v)))
            .map(|v| number(v, "monthlySavings"))
            .sum();
        selection = selection
            .child(label(
                format!("{} selected · {}/mo", c.selected.len(), money(amount)),
                12.,
                500.,
                p.fg,
            ))
            .child(
                button("sizing-deselect", "Clear", p)
                    .on_press(|s: &mut Workspace| s.panel.cost.selected.clear()),
            );
    }
    body = body.child(controls(selection));
    let mut groups = Vec::<(String, Vec<(usize, &Value)>)>::new();
    let mut indexes = BTreeMap::<String, usize>::new();
    for (i, w) in matched {
        let key = match c.group {
            "none" => String::new(),
            "release" => {
                let release = dim(w, "release");
                if release.is_empty() {
                    "No release label".into()
                } else {
                    release
                }
            }
            _ => dim(w, "namespace"),
        };
        let idx = *indexes.entry(key.clone()).or_insert_with(|| {
            groups.push((key, Vec::new()));
            groups.len() - 1
        });
        groups[idx].1.push((i, w));
    }
    let mut first = true;
    for (name, members) in groups {
        body = body.child(controls_for_group(f, &name, &members, p, &mut first))
    }
    body
}
