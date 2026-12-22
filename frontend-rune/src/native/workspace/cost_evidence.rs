//! An evidence sheet never changes requests. Candidates are local comparisons.
use super::*;
#[path = "cost_output.rs"]
mod output;

pub(super) fn exceedance(points: impl Iterator<Item = (f64, f64)>, request: f64) -> f64 {
    let mut previous = None;
    for (q, v) in points {
        if v > request {
            let percentile = if let Some((q0, x)) = previous {
                if x == v {
                    q
                } else {
                    q0 + (q - q0) * (request - x) / (v - x)
                }
            } else {
                q
            };
            return (1. - percentile).clamp(0., 1.);
        }
        previous = Some((q, v));
    }
    0.
}
fn fraction_above(c: &Value, dist: &Value, n: f64) -> f64 {
    if dist["q"].is_array() {
        exceedance(
            list(dist, "q")
                .iter()
                .zip(list(dist, "cpu"))
                .filter_map(|(q, v)| Some((q.as_f64()?, v.as_f64()?))),
            n,
        )
    } else {
        let cpu = &c["cpu"];
        exceedance(
            [0., 0.5, 0.9, 0.95, 0.99, 1.].into_iter().zip([
                0.,
                number(cpu, "p50"),
                number(cpu, "p90"),
                number(cpu, "p95"),
                number(cpu, "p99"),
                number(cpu, "peak"),
            ]),
            n,
        )
    }
}
pub(super) fn evaluate(c: &Value, dist: &Value, [cpu, mem]: [f64; 2]) -> (f64, f64, usize, f64) {
    let peak = number(&c["memory"], "peak");
    let above = fraction_above(c, dist, cpu);
    let margin = if peak > 0. { mem / peak - 1. } else { 0. };
    let days = list(dist, "dailyMemPeaks")
        .iter()
        .filter_map(Value::as_f64)
        .filter(|v| *v > mem)
        .count();
    let delta = (number(&c["cpu"], "request") - cpu) * number(c, "cpuMonthly")
        + (number(&c["memory"], "request") - mem) / GIB * number(c, "memMonthly");
    (above, margin, days, delta)
}
pub(super) fn buckets(values: &[Value]) -> Vec<Option<f64>> {
    values
        .chunks(values.len().div_ceil(112).max(1))
        .map(|s| s.iter().filter_map(Value::as_f64).reduce(f64::max))
        .collect()
}
fn chart(key: &str, values: &[Value], request: f64, candidate: f64, p: P) -> El {
    let bars = buckets(values);
    let ceiling = bars
        .iter()
        .flatten()
        .copied()
        .fold(request.max(candidate), f64::max);
    let top = if key == "cpu" {
        "CPU · hourly P95"
    } else {
        "Memory · hourly peak"
    };
    let body = col()
        .w_full()
        .gap(4.)
        .key(format!("evidence-chart-{key}"))
        .child(label(top, 12., 550., p.fg));
    if ceiling <= 0. || bars.iter().all(Option::is_none) {
        return body.child(label("No samples in this window", 11., 400., p.sub));
    }
    let mut plot = row().w_full().h(58.).gap(1.).fill(p.ctrl);
    for (index, n) in bars.iter().enumerate() {
        let mut bucket = col().w(0.).grow(1.).h_full().child(space());
        if let Some(value) = n {
            let ink = if *value > candidate { p.orange } else { p.blue };
            let height = (*value / ceiling * 56.).clamp(1., 56.) as f32;
            bucket = bucket
                .child(el().w_full().h(height).fill(ink))
                .help(format!(
                    "Hour {} · {}",
                    index * values.len().div_ceil(112) + 1,
                    quantity(key, *value)
                ));
        } else {
            bucket = bucket.help("No sample")
        }
        plot = plot.child(bucket)
    }
    body.child(plot).child(label(
        format!(
            "{} hours · peak per interval · orange exceeds candidate",
            values.len()
        ),
        11.,
        400.,
        p.sub,
    ))
}
fn step(index: usize, current: f64, up: bool) -> f64 {
    let scale = if index == 0 { 1000. } else { 1. / MIB };
    let n = current * scale;
    let increment = if index == 0 {
        if n < 10. {
            1.
        } else if n < 100. {
            5.
        } else if n < 1000. {
            10.
        } else {
            50.
        }
    } else if n < 128. {
        4.
    } else if n < 1024. {
        16.
    } else if n < 4096. {
        64.
    } else {
        256.
    };
    (if up {
        n + increment
    } else {
        (n - increment).max(0.)
    }) / scale
}
fn scenario(sheet: &Sheet, w: &Value, c: &Value, p: P) -> El {
    let name = val(c, "container");
    let dist = &sheet.data["distributions"][name];
    let series = &sheet.data["series"][name];
    let rec = [
        number(&c["cpu"], "recommended"),
        number(&c["memory"], "recommended"),
    ];
    let values = sheet.candidate.unwrap_or(rec);
    let reset_name = name.to_string();
    let mut body = block(p).child(
        row()
            .w_full()
            .center_y()
            .child(label("Try different requests", 13., 600., p.fg))
            .child(space())
            .child(
                button("evidence-reset", "Reset", p).on_press(move |s: &mut Workspace| {
                    if let Some(x) = &mut s.panel.cost.evidence {
                        x.choices.remove(&reset_name);
                        x.candidate = None
                    }
                }),
            ),
    );
    for (index, resource) in ["cpu", "memory"].into_iter().enumerate() {
        let current = number(&c[resource], "request");
        let mut buttons = strip()
            .child(label(
                if index == 0 { "CPU" } else { "Memory" },
                12.,
                600.,
                p.fg,
            ))
            .child(label(
                format!(
                    "{} now → {} recommended",
                    quantity(resource, current),
                    quantity(resource, rec[index])
                ),
                12.,
                400.,
                p.sub,
            ));
        for (dir, caption) in [("down", "−"), ("up", "+")] {
            if dir == "up" {
                buttons = buttons.child(label(quantity(resource, values[index]), 12., 600., p.blue))
            }
            let selected = name.to_string();
            buttons = buttons.child(
                toggle(&format!("evidence-{resource}-{dir}"), caption, false, p)
                    .help(format!(
                        "{} {resource}",
                        if dir == "up" { "Increase" } else { "Decrease" }
                    ))
                    .on_press(move |s: &mut Workspace| {
                        if let Some(x) = &mut s.panel.cost.evidence {
                            let mut updated = values;
                            updated[index] = step(index, values[index], dir == "up");
                            x.choices.insert(selected.clone(), updated);
                            x.candidate = Some(updated)
                        }
                    }),
            )
        }
        body = body.child(controls(buttons)).child(chart(
            resource,
            list(series, if index == 0 { "cpuP95" } else { "memMax" }),
            current,
            values[index],
            p,
        ))
    }
    let (above, margin, days, delta) = evaluate(c, dist, values);
    if dist.is_object() || c["cpu"]["p50"].is_number() {
        body = body.child(note(
            format!(
                "CPU above request {:.1}% of the time{}",
                above * 100.,
                if dist.is_object() {
                    ""
                } else {
                    " (approximate)"
                }
            ),
            p.sub,
        ));
    }
    if number(&c["memory"], "peak") > 0. {
        let detail = if dist["dailyMemPeaks"].is_array() {
            format!(" · {days} days over candidate")
        } else {
            String::new()
        };
        body = body.child(note(
            format!(
                "Memory headroom {:.1}% over observed peak{detail}",
                margin * 100.
            ),
            if margin < 0. { p.orange } else { p.sub },
        ))
    }
    if w["priced"] == true {
        body = body.child(note(
            format!(
                "{} {}/mo",
                if delta >= 0. {
                    "Estimated savings"
                } else {
                    "Added cost"
                },
                money(delta.abs())
            ),
            if delta >= 0. { p.green } else { p.orange },
        ))
    }
    body
}
fn why(c: &Value, data: &Value, p: P) -> El {
    let mut body = block(p)
        .key("evidence-details")
        .child(label("Data quality", 13., 600., p.fg));
    let samples = &c["data"];
    body = body.child(note(
        format!(
            "{} samples · {:.1}% coverage · {:.1} days · {} OOM kills · {} restarts",
            inventory::num(samples, "samples"),
            100. * number(samples, "coverage"),
            number(samples, "days"),
            inventory::num(c, "oomKills"),
            inventory::num(c, "restarts")
        ),
        p.sub,
    ));
    for name in ["cpu", "memory"] {
        let r = &c[name];
        body = body.child(label(
            if name == "cpu" { "CPU" } else { "Memory" },
            12.,
            600.,
            p.fg,
        ));
        for k in [
            "p50",
            "p90",
            "p95",
            "p99",
            "peak",
            "limit",
            "recommendedLimit",
            "low",
            "high",
        ] {
            if r[k].is_number() {
                body = body.child(line(k, quantity(name, number(r, k)), p))
            }
        }
        for detail in list(r, "explain").iter().filter_map(Value::as_str) {
            body = body.child(note(detail, p.sub))
        }
    }
    if let Some(bt) = c.get("backtest").filter(|v| v.is_object()) {
        body=body.child(note(format!("Backtest · {:.0} days training · {:.0} days test · {:.1}% CPU exceedance · {} memory breaches",
            number(bt,"trainDays"),number(bt,"testDays"),100.*number(bt,"cpuExceedance"),inventory::num(bt,"memBreaches")),p.sub))
    }
    for event in data["events"][val(c, "container")]
        .as_array()
        .into_iter()
        .flatten()
    {
        body = body.child(note(
            format!(
                "{} · {} · {}",
                val(event, "at"),
                val(event, "kind"),
                val(event, "text")
            ),
            p.sub,
        ))
    }
    body
}
pub(super) fn render(f: &Panel, sheet: &Sheet, p: P) -> El {
    let w = if sheet.data["workload"].is_object() {
        &sheet.data["workload"]
    } else {
        &sheet.row
    };
    let mut top = strip()
        .child(
            button("evidence-back", "‹ Back", p).on_press(|s: &mut Workspace| {
                s.panel.cost_dismiss();
            }),
        )
        .child(label(
            format!(
                "{}  {}/{}",
                val(w, "kind"),
                val(w, "namespace"),
                val(w, "name")
            ),
            13.,
            600.,
            p.fg,
        ))
        .child(sizing::verdict(w, p));
    if let Some(link) = reference(w, "evidence-resource", p) {
        top = top.child(link)
    }
    let mut body = col().w_full().gap(9.).key("sizing-evidence");
    if f.pending.is_some() {
        body = body.child(label("Loading usage history…", 12., 500., p.sub))
    }
    if !f.error.is_empty() {
        body = body.child(
            button("evidence-retry", "Retry", p).on_press(|s: &mut Workspace| s.load_cost(true)),
        )
    }
    if w["carried"] == true {
        body = body.child(note(
            "This namespace could not be refreshed. Showing previously calculated evidence.",
            p.orange,
        ))
    }
    let containers = list(w, "containers");
    let selected = containers
        .iter()
        .find(|c| val(c, "container") == sheet.container)
        .or_else(|| sizing::primary_container(w));
    if let Some(c) = selected {
        let mut tabs = strip();
        for (index, item) in containers.iter().enumerate() {
            let name = val(item, "container").to_owned();
            tabs = tabs.child(
                toggle(
                    &format!("evidence-container-{index}"),
                    &name,
                    item["container"] == c["container"],
                    p,
                )
                .on_press(move |s: &mut Workspace| {
                    if let Some(x) = &mut s.panel.cost.evidence {
                        x.container = name.clone();
                        x.candidate = x.choices.get(&name).copied();
                    }
                }),
            );
        }
        body = body.child(controls(tabs));
        for finding in list(c, "findings") {
            body = body.child(note(
                format!("{} · {}", val(finding, "title"), val(finding, "message")),
                status(val(finding, "severity"), p),
            ));
        }
        let hpa = if w["hpa"].is_object() {
            &w["hpa"]
        } else {
            &c["hpa"]
        };
        if hpa.is_object() {
            body = body.child(note(
                format!(
                    "HPA {} · {} target {}% → {}% · paired request {}",
                    val(hpa, "name"),
                    val(hpa, "resource"),
                    hpa["targetUtilization"],
                    hpa["suggestedTarget"],
                    quantity(val(hpa, "resource"), number(hpa, "pairedRequest"))
                ),
                p.orange,
            ))
        }
        if c["vpa"].is_object() {
            body = body.child(note(
                format!("VPA {} sets requests at admission", val(&c["vpa"], "name")),
                p.orange,
            ))
        }
        body = body.child(scenario(sheet, w, c, p)).child(
            toggle("evidence-why", "How we arrived here", sheet.details, p).on_press(
                |s: &mut Workspace| {
                    if let Some(x) = &mut s.panel.cost.evidence {
                        x.details = !x.details
                    }
                },
            ),
        );
        if sheet.details {
            body = body.child(why(c, &sheet.data, p))
        }
        if f.pending.is_none()
            && f.error.is_empty()
            && w["carried"] != true
            && sheet.data["workload"].is_object()
        {
            body = body.child(output::render(f, sheet, w, c, p));
        }
    } else {
        body = body.child(note("No container history for this workload.", p.sub))
    }
    fill().gap(7.).child(controls(top)).child(scroll(body))
}
