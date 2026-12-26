use super::*;
#[path = "cost_visuals.rs"]
mod visuals;

pub(super) fn explainer(p: P) -> El {
    let mut body = col().w_full().gap(9.);
    for (heading, copy) in [
        (
            "Monthly estimate",
            "Kanivet estimates spend from node prices and managed control plane fees. Discounts and spot prices can change. A missing price is unknown.",
        ),
        (
            "Node allocation",
            "CPU and memory requested by pods are compared with allocatable capacity. More than 85% leaves little room for new pods.",
        ),
        (
            "Usage efficiency",
            "Metrics show the proportion of requested CPU and memory actually used. Check the workload history before reducing requests. A workload can use more than 100%.",
        ),
        (
            "Idle capacity",
            "The unrequested part of each node still contributes to the bill. To save money, release or resize the billed capacity.",
        ),
        (
            "Horizontal scaling",
            "HPA bounds show the monthly cost at minimum and maximum replica counts. Changing requests can also change the autoscaler’s target.",
        ),
        (
            "Virtual clusters",
            "The host owns the nodes. A virtual cluster is charged its share of allocated resources plus its control plane pods.",
        ),
    ] {
        body = body
            .child(label(heading, 13., 600., p.fg))
            .child(note(copy, p.sub))
    }
    body
}

fn usage(v: &Value) -> (&'static str, &'static str) {
    let x = number(v, "overallEfficiency");
    if number(v, "cpuRequest") == 0. && number(v, "memoryRequest") == 0. {
        ("No requests", "none")
    } else if v["hasUsage"] != true {
        ("No usage data", "none")
    } else if x > 100. {
        ("Under-requested", "critical")
    } else if x >= 70. {
        ("Right-sized", "healthy")
    } else if x >= 50. {
        ("Good", "healthy")
    } else if x >= 30. {
        ("Over-provisioned", "warning")
    } else {
        ("Idle", "critical")
    }
}
fn allocation(x: f64) -> (&'static str, &'static str) {
    if x >= 85. {
        ("Tight", "warning")
    } else if x >= 70. {
        ("Excellent", "healthy")
    } else if x >= 50. {
        ("Good", "healthy")
    } else if x >= 30. {
        ("Fair", "warning")
    } else {
        ("Low", "critical")
    }
}
fn source(info: &Value, p: P) -> El {
    let title = match val(info, "source") {
        "cur" => "AWS CUR",
        "aws-api" => "AWS price list",
        "azure-api" => "Azure retail prices",
        _ => "No price source",
    };
    let missing = inventory::num(info, "nodesMissingPrice");
    let ready = inventory::num(info, "nodesWithPricing");
    let ink = if missing > 0 || info["supported"] == false {
        p.orange
    } else {
        p.sub
    };
    badge(title, ink).help(format!(
        "{ready} nodes priced · {missing} missing prices. {}",
        val(info, "error")
    ))
}
fn updated(v: &Value, p: P) -> El {
    let stamp = val(v, "lastUpdated");
    let time = inventory::timestamp(stamp);
    let elapsed = time::OffsetDateTime::now_utc().unix_timestamp() - time;
    let (title, ink) = if v["podsStale"] == true {
        ("Stale pods".into(), p.orange)
    } else if time <= 0 {
        ("No timestamp".into(), p.sub)
    } else if elapsed < 60 {
        ("Just now".into(), p.green)
    } else {
        (format!("{} ago", inventory::age(time)), p.sub)
    };
    badge(&title, ink).help(format!("Last calculated {stamp}"))
}
fn allocation_meter(s: &Value, p: P) -> El {
    let value = number(s, "overallEfficiency");
    let (caption, tone) = allocation(value);
    let color = status(tone, p);
    col()
        .w(0.)
        .grow(1.)
        .gap(5.)
        .child(label(
            format!("Allocation   {value:.0}% · {caption}"),
            12.,
            550.,
            color,
        ))
        .child(meter(value, color, p))
        .child(label(
            format!(
                "CPU {:.0}% · Memory {:.0}% requested",
                number(s, "cpuEfficiency"),
                number(s, "memoryEfficiency")
            ),
            11.,
            400.,
            p.sub,
        ))
}
fn idle(s: &Value, p: P) -> El {
    let x = number(s, "idlePercentage");
    let ink = if x >= 40. {
        p.red
    } else if x >= 25. {
        p.orange
    } else if x >= 15. {
        p.blue
    } else {
        p.green
    };
    col()
        .w(0.)
        .grow(1.)
        .gap(5.)
        .child(label(
            format!("Idle Capacity    {}/mo", money(number(s, "idleCost"))),
            12.,
            550.,
            ink,
        ))
        .child(meter(x, ink, p))
        .child(label(format!("{x:.0}% of spend"), 11., 400., p.sub))
        .help("Unrequested node capacity. Savings require reducing billed capacity.")
}
fn distribution(ns: &[&Value], s: &Value, filtered: bool, p: P) -> El {
    let mut segments: Vec<_> = ns
        .iter()
        .take(5)
        .map(|v| (val(v, "namespace").to_owned(), number(v, "monthlyCost")))
        .collect();
    if ns.len() > 5 {
        segments.push((
            format!("{} other", ns.len() - 5),
            ns[5..].iter().map(|x| number(x, "monthlyCost")).sum(),
        ));
    }
    if !filtered {
        if s["scope"] != "vcluster" {
            segments.push(("Idle capacity".into(), number(s, "idleCost")));
        }
        segments.push((
            "Control plane".into(),
            number(&s["breakdown"], "controlPlaneCost"),
        ));
    }
    let mut bands = row().w_full().h(9.).gap(2.);
    let mut keys = strip();
    let palette = [
        p.blue,
        p.green,
        p.orange,
        rgb(0x9c7ade),
        rgb(0x42c8cf),
        p.sub,
        p.dim,
        p.red,
    ];
    let total: f64 = segments.iter().map(|(_, x)| x).sum();
    if total <= 0. {
        return el().h(0.);
    }
    for (i, (name, cost)) in segments
        .into_iter()
        .enumerate()
        .filter(|(_, (_, n))| *n > 0.)
    {
        let ink = palette[i];
        let tip = format!("{name} · {}/mo · {:.1}%", money(cost), cost / total * 100.);
        bands = bands.child(
            el().w(0.)
                .grow((cost / total * 100.) as f32)
                .h_full()
                .radius(2.)
                .fill(ink)
                .help(tip.clone()),
        );
        keys = keys
            .child(dot(6., ink))
            .child(label(name, 11., 500., p.sub).help(tip));
    }
    col()
        .w_full()
        .gap(4.)
        .child(label("Where the money goes", 12., 550., p.fg))
        .child(bands)
        .child(controls(keys))
}
fn matches_workload(v: &Value, q: &str) -> bool {
    q.is_empty()
        || ["name", "kind", "vclusterNamespace", "podName"]
            .iter()
            .any(|k| val(v, k).to_lowercase().contains(q))
        || list(v, "pods")
            .iter()
            .any(|x| val(x, "podName").to_lowercase().contains(q))
}
fn flags(v: &Value, s: &State) -> bool {
    let usage = v["hasUsage"] == true;
    let pct = number(v, "overallEfficiency");
    (!s.has("flags", "unset")
        || (number(v, "cpuRequest") == 0. && number(v, "memoryRequest") == 0.))
        && (!s.has("flags", "over") || (usage && pct < 30.))
        && (!s.has("flags", "under") || (usage && pct > 100.))
        && (!usage
            || (s.bounds(2) == 0. && s.bounds(3) == 200.)
            || (s.bounds(2)..=s.bounds(3)).contains(&pct))
}
fn namespace_matches(v: &Value, q: &str) -> bool {
    q.is_empty()
        || ["namespace", "vcluster"]
            .iter()
            .any(|k| val(v, k).to_lowercase().contains(q))
}
pub(super) fn accepts(v: &Value, tab: &str, q: &str, s: &State) -> bool {
    let cost = if tab == "recommendations" {
        "currentCost"
    } else {
        "monthlyCost"
    };
    if !(s.bounds(0)..=s.bounds(1)).contains(&number(v, cost)) {
        return false;
    }
    if tab == "nodes" {
        return ["nodeName", "instanceType"]
            .iter()
            .any(|k| val(v, k).to_lowercase().contains(q));
    }
    if !s.accepts("namespace", val(v, "namespace")) {
        return false;
    }
    let hit = namespace_matches(v, q);
    match tab {
        "namespaces" => {
            let active = !s.accepts("flags", "") || s.bounds(2) > 0. || s.bounds(3) < 200.;
            (hit && !active)
                || list(v, "topWorkloads")
                    .iter()
                    .any(|w| (hit || matches_workload(w, q)) && flags(w, s))
        }
        "recommendations" => {
            hit || ["recommendation", "resource", "type"]
                .iter()
                .any(|k| val(v, k).to_lowercase().contains(q))
        }
        _ => (hit || matches_workload(v, q)) && flags(v, s),
    }
}
fn filters(f: &Panel, data: &[Value], tab: &str, p: P) -> El {
    let c = &f.cost;
    let mut box_ = block(p);
    let mut toolbar = strip();
    if tab != "nodes" {
        toolbar = toolbar.child(facet_button(f, "namespace", "Namespaces", p))
    }
    for (key, name) in [
        ("unset", "No requests"),
        ("over", "Over-provisioned"),
        ("under", "Under-requested"),
    ] {
        if matches!(tab, "nodes" | "recommendations") {
            break;
        }
        toolbar = toolbar.child(
            toggle(&format!("cost-{key}"), name, c.has("flags", key), p)
                .on_press(move |s: &mut Workspace| s.panel.cost.toggle("flags", key.to_owned())),
        );
    }
    box_ = box_.child(controls(toolbar));
    if c.facet == "namespace" {
        box_ = box_.child(facet(f, data.iter().map(|v| val(v, "namespace").into()), p))
    }
    let mut numbers = strip();
    for (index, title) in ["Min $", "Max $", "Min %", "Max %"].into_iter().enumerate() {
        if index >= 2 && matches!(tab, "nodes" | "recommendations") {
            break;
        }
        numbers = numbers.child(label(title, 11., 500., p.sub)).child(
            field(
                &c.bounds[index],
                &format!("cost-bound-{index}"),
                ["0", "999999", "0", "200"][index],
                p,
                26.,
            )
            .w(64.)
            .on_edit(move |s: &mut Workspace| &mut s.panel.cost.bounds[index]),
        );
    }
    box_.child(controls(numbers))
}
// FinOps reports millicores. Rightsizing history reports whole cores.
pub(super) fn milli_cores(value: f64) -> String {
    if value == 0. {
        "none".into()
    } else if value < 1000. {
        format!("{value}m")
    } else if value % 1000. == 0. {
        format!("{} cores", value / 1000.)
    } else {
        format!("{:.1} cores", value / 1000.)
    }
}
fn health(v: &Value, p: P) -> El {
    let (title, tone) = usage(v);
    let tooltip = if tone == "none" {
        title.to_owned()
    } else {
        format!(
            "{:.1}% used · CPU {} of {} · Memory {} of {}",
            number(v, "overallEfficiency"),
            milli_cores(number(v, "cpuUsed")),
            milli_cores(number(v, "cpuRequest")),
            quantity("memory", number(v, "memoryUsed")),
            quantity("memory", number(v, "memoryRequest"))
        )
    };
    badge(title, status(tone, p)).help(tooltip)
}
fn cost_badge(v: &Value, p: P) -> El {
    if v["priceMissing"] == true || !v["monthlyCost"].is_number() {
        badge("No price", p.orange)
    } else {
        label(
            format!("{}/mo", money(number(v, "monthlyCost"))),
            12.,
            600.,
            p.fg,
        )
        .help(format!(
            "{} hourly · {} daily",
            money(number(v, "hourlyCost")),
            money(number(v, "dailyCost"))
        ))
    }
}
fn hpa(v: &Value, p: P) -> El {
    let h = &v["hpa"];
    badge(
        &format!("HPA {}–{}", h["minReplicas"], h["maxReplicas"]),
        p.blue,
    )
    .help(format!(
        "{} current replicas · {} to {}/mo",
        h["currentReplicas"],
        money(number(h, "minMonthlyCost")),
        money(number(h, "maxMonthlyCost"))
    ))
}
fn details(v: &Value, id: &str, p: P) -> El {
    let mut body = col().w_full().gap(5.).px(10.);
    let mut row_ = row().w_full().center_y().gap(8.).h(30.).child(
        label(
            format!(
                "CPU {} · Memory {} requested",
                milli_cores(number(v, "cpuRequest")),
                quantity("memory", number(v, "memoryRequest"))
            ),
            12.,
            500.,
            p.sub,
        )
        .grow(1.),
    );
    if let Some(link) = reference(v, &format!("cost-open-{id}"), p) {
        row_ = row_.child(link)
    }
    body = body.child(row_);
    if let Some(split) = visuals::breakdown(v, id, p) {
        body = body.child(split);
    }
    for (index, pod) in list(v, "pods").iter().enumerate() {
        let mut item = row()
            .w_full()
            .h(30.)
            .center_y()
            .gap(6.)
            .child(label(val(pod, "podName"), 12., 500., p.fg).grow(1.))
            .child(health(pod, p))
            .child(cost_badge(pod, p));
        if val(v, "vclusterNamespace").is_empty() {
            if let Some(link) = reference(pod, &format!("cost-pod-{id}-{index}"), p) {
                item = item.child(link)
            }
        }
        body = body.child(item)
    }
    body
}
fn breakdown(f: &Panel, v: &Value, id: &str, q: &str, p: P) -> El {
    let mut rows = block(p);
    for (index, w) in list(v, "topWorkloads").iter().enumerate() {
        if (!namespace_matches(v, q) && !matches_workload(w, q)) || !flags(w, &f.cost) {
            continue;
        }
        let uid = format!("{id}-{index}");
        let token = format!("{}:{}", val(v, "namespace"), identity(w));
        let opened = f.cost.expanded.contains(&token);
        let name = val(w, "name");
        let mut button_ = area(format!("cost-workload-{uid}"), name, p)
            .w_full()
            .h(33.)
            .gap(7.)
            .child(label(if opened { "⌄" } else { "›" }, 12., 500., p.sub))
            .child(label(format!("{}  {name}", val(w, "kind")), 12., 500., p.fg).grow(1.))
            .child(health(w, p));
        if w["hpa"].is_object() {
            button_ = button_.child(hpa(w, p))
        }
        rows = rows.child(
            button_
                .child(cost_badge(w, p))
                .on_press(move |s: &mut Workspace| toggle_set(&mut s.panel.cost.expanded, &token)),
        );
        if opened {
            rows = rows.child(details(w, &uid, p))
        }
    }
    if list(v, "topWorkloads").is_empty() {
        rows = rows.child(details(v, id, p))
    }
    rows
}
fn ratio(top: f64, bottom: f64) -> f64 {
    if bottom > 0. { top / bottom * 100. } else { 0. }
}

#[derive(Default)]
pub(super) struct NodeGroup<'a> {
    pub name: &'a str,
    nodes: Vec<(usize, &'a Value)>,
    pub total: f64,
    pub allocated: f64,
    pub cpu: f64,
    pub memory: f64,
    pub spot: usize,
    pub missing: bool,
    pub upper_bound: bool,
}

fn node_allocation(v: &Value) -> (f64, f64) {
    (
        ratio(number(v, "cpuRequested"), number(v, "cpuAllocatable")),
        ratio(number(v, "memoryRequested"), number(v, "memoryAllocatable")),
    )
}

pub(super) fn by_instance(rows: Vec<(usize, &Value)>) -> Vec<NodeGroup<'_>> {
    let mut groups = BTreeMap::new();
    for (index, v) in rows {
        let name = match val(v, "instanceType") {
            "" => "unknown",
            name => name,
        };
        let group = groups.entry(name).or_insert_with(|| NodeGroup {
            name,
            ..Default::default()
        });
        group.nodes.push((index, v));
        group.total += number(v, "monthlyCost");
        group.allocated += number(v, "allocatedMonthlyCost");
        group.spot += usize::from(v["isSpot"] == true);
        group.missing |= v["priceMissing"] == true;
        group.upper_bound |= v["spotAtOnDemand"] == true;
        let (cpu, mem) = node_allocation(v);
        group.cpu += cpu;
        group.memory += mem;
    }
    let mut out: Vec<_> = groups.into_values().collect();
    for g in &mut out {
        g.cpu /= g.nodes.len() as f64;
        g.memory /= g.nodes.len() as f64;
    }
    out.sort_by(|a, b| b.total.total_cmp(&a.total).then_with(|| a.name.cmp(b.name)));
    out
}
fn node_price(cost: f64, missing: bool, upper: bool, p: P) -> El {
    if missing {
        return label("unpriced", 12., 500., p.sub)
            .w(86.)
            .help("No price found for this instance type yet");
    }
    if upper {
        return label(format!("≤ {}", money(cost)), 12., 550., p.fg)
            .w(86.)
            .help("Spot node priced at the on-demand list price. The real rate is usually lower.");
    }
    label(money(cost), 12., 550., p.fg).w(86.)
}
fn node_table(f: &Panel, rows: Vec<(usize, &Value)>, shared: bool, p: P) -> El {
    let heads = if shared {
        [
            "Host Node",
            "vcluster Pods",
            "Share of Node",
            "Node Cost/mo",
            "vcluster Cost/mo",
        ]
    } else {
        [
            "Instance Type / Node",
            "Nodes / Pods",
            "Requested",
            "Idle/mo",
            "Cost/mo",
        ]
    };
    let mut header = row().w_full().h(28.).gap(8.).px(8.).center_y();
    for (name, width) in heads.into_iter().zip([0., 86., 104., 86., 86.]) {
        let col = label(name, 11., 550., p.sub).w(width);
        header = header.child(if width == 0. { col.grow(1.) } else { col });
    }
    let mut body = col().w_full().gap(4.).child(header);
    if shared {
        for (index, v) in rows {
            body = body.child(node_row(index, v, true, p));
        }
        return body;
    }
    for (index, g) in by_instance(rows).into_iter().enumerate() {
        let token = format!("instance:{}", g.name);
        let opened = f.cost.expanded.contains(&token);
        let mut line = area(format!("cost-instance-{index}"), g.name, p)
            .w_full()
            .h(36.)
            .gap(8.)
            .px(8.)
            .child(
                label(
                    format!("{}  {}", if opened { "⌄" } else { "›" }, g.name),
                    13.,
                    550.,
                    p.fg,
                )
                .grow(1.),
            );
        if g.spot > 0 {
            line = line.child(badge(&format!("{} spot", g.spot), p.blue).help(format!(
                "{} spot, {} on-demand",
                g.spot,
                g.nodes.len() - g.spot
            )));
        }
        let ink = status(allocation((g.cpu + g.memory) / 2.).1, p);
        body = body.child(
            line.child(label(g.nodes.len().to_string(), 12., 500., p.sub).w(86.))
                .child(
                    label(format!("{:.0}% / {:.0}%", g.cpu, g.memory), 12., 500., ink)
                        .w(104.)
                        .help("Average requested CPU and memory as a share of allocatable"),
                )
                .child(
                    label(
                        if g.missing {
                            String::new()
                        } else {
                            money((g.total - g.allocated).max(0.))
                        },
                        12.,
                        500.,
                        p.sub,
                    )
                    .w(86.),
                )
                .child(node_price(
                    g.total,
                    g.missing && g.total == 0.,
                    g.upper_bound,
                    p,
                ))
                .on_press(move |s: &mut Workspace| toggle_set(&mut s.panel.cost.expanded, &token)),
        );
        if opened {
            for (idx, v) in g.nodes {
                body = body.child(node_row(idx, v, false, p));
            }
        }
    }
    body
}

fn node_row(index: usize, v: &Value, shared: bool, p: P) -> El {
    let missing = v["priceMissing"] == true;
    let upper = v["spotAtOnDemand"] == true;
    let total = number(v, "monthlyCost");
    let allocated = number(v, "allocatedMonthlyCost");
    let name = val(v, "nodeName");
    let mut item = row()
        .key(format!("cost-node-{index}"))
        .w_full()
        .center_y()
        .h(40.)
        .gap(8.)
        .px(8.)
        .child(
            label(name.split('.').next().unwrap_or(name), 12., 500., p.fg)
                .help(name.to_owned())
                .grow(1.),
        );
    if v["isSpot"] == true {
        item = item.child(badge("Spot", p.blue));
    }
    if shared {
        item = item.child(badge(val(v, "instanceType"), p.sub));
    } else if let Some(open) = reference(v, &format!("cost-open-node-{index}"), p) {
        item = item.child(open);
    }
    item = item.child(
        label(
            format!("{} pods", inventory::num(v, "podCount")),
            12.,
            500.,
            p.sub,
        )
        .w(86.),
    );
    if shared {
        let share = ratio(allocated, total);
        let mut col = col().w(104.).gap(4.);
        if !missing {
            col = col
                .child(label(format!("{share:.1}%"), 12., 500., p.sub))
                .child(meter(share, p.blue, p));
        }
        item.child(col)
            .child(node_price(total, missing, upper, p))
            .child(node_price(allocated, missing, upper, p))
    } else {
        let (cpu, mem) = node_allocation(v);
        item.child(
            col()
                .w(104.)
                .gap(3.)
                .child(label(format!("{cpu:.0}% / {mem:.0}%"), 11., 500., p.sub))
                .child(meter(cpu, p.blue, p))
                .child(meter(mem, p.green, p)),
        )
        .child(
            label(
                if missing {
                    String::new()
                } else {
                    money((total - allocated).max(0.))
                },
                12.,
                500.,
                p.sub,
            )
            .w(86.),
        )
        .child(node_price(total, missing, upper, p))
    }
}
fn each_row(f: &Panel, index: usize, v: &Value, tab: &str, q: &str, p: P) -> El {
    let id = first(v, &["podName", "name", "resource", "nodeName", "namespace"]);
    let token = format!("{tab}:{}:{id}:{}", identity(v), val(v, "type"));
    let opened = f.cost.expanded.contains(&token);
    let mut row_ = area(format!("report-row-{index}"), id, p)
        .h(39.)
        .w_full()
        .gap(9.)
        .px(9.)
        .child(label(if opened { "⌄" } else { "›" }, 13., 550., p.sub))
        .child(label(id, 13., 550., p.fg).help(id.to_owned()).grow(1.));
    match tab {
        "recommendations" => {
            row_ = row_.child(badge(val(v, "priority"), p.orange)).child(label(
                format!("Save {}/mo", money(number(v, "projectedSavings"))),
                12.,
                500.,
                p.green,
            ))
        }
        _ => {
            if v["hpa"].is_object() {
                row_ = row_.child(hpa(v, p))
            }
            if let Some(n) = v["podCount"].as_u64() {
                row_ = row_.child(label(format!("{n} pods"), 12., 400., p.sub))
            }
            row_ = row_.child(health(v, p));
        }
    }
    if tab != "recommendations" {
        row_ = row_.child(cost_badge(v, p))
    }
    let mut result = col()
        .w_full()
        .gap(3.)
        .child(row_.on_press(move |s: &mut Workspace| {
            toggle_set(&mut s.panel.cost.expanded, &token);
            s.panel.second = if opened {
                TextEdit::default()
            } else {
                TextEdit::new(&token)
            };
        }));
    if opened {
        result = result.child(match tab {
            "namespaces" => breakdown(f, v, &index.to_string(), q, p),
            "recommendations" => note(val(v, "recommendation"), p.sub),
            _ => details(v, &index.to_string(), p),
        });
    }
    result
}
pub(super) fn entries<'a>(data: &'a Value, tab: &str) -> &'a [Value] {
    if matches!(tab, "pods" | "workloads") && data.is_array() {
        data.as_array().unwrap().as_slice()
    } else {
        list(data, tab)
    }
}
pub(super) fn dashboard(mut body: El, f: &Panel, p: P) -> El {
    let data = &f.data["data"];
    let tab = if f.section.is_empty() {
        "namespaces"
    } else {
        &f.section
    };
    let rows = entries(data, tab);
    let q = f.filter.text.trim().to_lowercase();
    let matched: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, v)| accepts(v, tab, &q, &f.cost))
        .collect();
    let summary = &data["summary"];
    let mut tabs = strip();
    for (key, name) in [
        ("namespaces", "Namespaces"),
        ("nodes", "Nodes"),
        ("pods", "Pods"),
        ("workloads", "Workloads"),
        ("recommendations", "Recommendations"),
    ] {
        tabs = tabs.child(
            toggle(&format!("report-{key}"), name, tab == key, p).on_press(
                move |s: &mut Workspace| {
                    let f = &mut s.panel;
                    if f.section == key {
                        return;
                    }
                    f.pending = None;
                    f.section = key.into();
                    f.second = TextEdit::default();
                    f.cost.facet = "";
                    f.cost.filters_open = false;
                    f.data = Value::Null;
                    s.load_cost(false)
                },
            ),
        )
    }
    body = body.child(controls(tabs)).child(filter_bar(f, p));
    if f.cost.filters_open {
        body = body.child(filters(f, rows, tab, p))
    }
    if summary.is_object() {
        let filtered = !q.is_empty()
            || f.cost.values.values().any(|s| !s.is_empty())
            || f.cost.bounds.iter().any(|e| !e.text.is_empty());
        let ns: Vec<_> = list(data, "namespaces")
            .iter()
            .filter(|v| accepts(v, "namespaces", &q, &f.cost))
            .collect();
        let monthly = if filtered {
            ns.iter().map(|v| number(v, "monthlyCost")).sum()
        } else {
            number(summary, "monthlyCost")
        };
        let savings: f64 = list(data, "recommendations")
            .iter()
            .map(|v| number(v, "projectedSavings"))
            .sum();
        let mut header = block(p)
            .child(
                row()
                    .w_full()
                    .gap(6.)
                    .center_y()
                    .child(label(
                        if filtered {
                            "Monthly cost (filtered)"
                        } else {
                            "Monthly cost"
                        },
                        12.,
                        500.,
                        p.sub,
                    ))
                    .child(space())
                    .child(updated(summary, p))
                    .child(source(&summary["pricingInfo"], p)),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.)
                    .child(title(
                        "Estimated spend",
                        format!("{}/mo", money(monthly)),
                        p.fg,
                        p,
                    ))
                    .child(title(
                        "Resources",
                        format!(
                            "{} nodes · {} pods",
                            inventory::num(summary, "nodeCount"),
                            inventory::num(summary, "podCount")
                        ),
                        p.fg,
                        p,
                    ))
                    .child(title(
                        "Potential savings",
                        format!("{}/mo", money(savings)),
                        p.green,
                        p,
                    )),
            );
        if summary["scope"] == "vcluster" {
            let host = &summary["vcluster"];
            header = header.child(note(
                format!(
                    "{} · {:.1}% of {} · {}/mo host cost",
                    val(host, "name"),
                    number(host, "sharePercent"),
                    val(host, "host"),
                    money(number(host, "hostMonthlyCost"))
                ),
                p.sub,
            ));
        } else {
            header = header.child(
                row()
                    .w_full()
                    .gap(10.)
                    .child(allocation_meter(summary, p))
                    .child(idle(summary, p)),
            )
        }
        header = header.child(distribution(&ns, summary, filtered, p));
        if summary["podsStale"] == true {
            header = header.child(note(
                format!(
                    "Pod watch interrupted {}. Costs reflect previously observed workloads.",
                    val(summary, "podsStaleSince")
                ),
                p.orange,
            ))
        }
        let pricing = &summary["pricingInfo"];
        if pricing["supported"] == false || inventory::num(pricing, "nodesMissingPrice") > 0 {
            header = header.child(note(
                "Some nodes have no price. Cost estimates may be incomplete.",
                p.orange,
            ))
        }
        body = body.child(header)
    }
    body = body.child(label(
        format!("{} of {} results", matched.len(), rows.len()),
        12.,
        500.,
        p.sub,
    ));
    if matched.is_empty() {
        return body.child(label("No matching costs", 13., 500., p.sub).key("cost-empty"));
    }
    if tab == "nodes" {
        return body.child(node_table(f, matched, summary["scope"] == "vcluster", p));
    }
    for (index, v) in matched {
        body = body.child(each_row(f, index, v, tab, &q, p))
    }
    body
}
