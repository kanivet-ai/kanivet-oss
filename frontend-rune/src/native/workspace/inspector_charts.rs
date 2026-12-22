//! Inline Node and workload charts. Sample positions share the time grid of
//! the metrics service. A missing sample is a gap, never an implied zero.
use super::*;
use crate::inspection::series::{LEGEND, LIMIT, METRICS, RANGES, Series};

fn quantity(value: &str, cpu: bool) -> f64 {
    let suffixes: &[(&str, f64)] = if cpu {
        &[("n", 1e-6), ("u", 1e-3), ("m", 1.), ("", 1000.)]
    } else {
        &[
            ("Ki", 1024.),
            ("Mi", 1_048_576.),
            ("Gi", 1_073_741_824.),
            ("Ti", 1_099_511_627_776.),
            ("K", 1e3),
            ("M", 1e6),
            ("G", 1e9),
            ("T", 1e12),
            ("", 1.),
        ]
    };
    suffixes
        .iter()
        .find_map(|&(suffix, factor)| {
            let number = value.strip_suffix(suffix)?.parse::<f64>().ok()? * factor;
            (number.is_finite() && number >= 0.).then_some(number)
        })
        .unwrap_or_default()
}

fn fmt(metric: usize, v: f64) -> String {
    let trim = |n: f64| (n * 100.).round() / 100.;
    match metric {
        0 if v == 1000. => "1 core".into(),
        0 if v >= 1000. => format!("{} cores", trim(v / 1000.)),
        0 => format!("{}m", v.round()),
        1 if v >= (1u64 << 40) as f64 => format!("{} TiB", trim(v / (1u64 << 40) as f64)),
        1 if v >= (1u64 << 30) as f64 => format!("{} GiB", trim(v / (1u64 << 30) as f64)),
        1 if v >= (1u64 << 20) as f64 => format!("{} MiB", trim(v / (1u64 << 20) as f64)),
        1 if v >= 1024. => format!("{} KiB", trim(v / 1024.)),
        1 => format!("{} B", v.round()),
        _ if v >= 1e6 => format!("{} GB/s", trim(v / 1e6)),
        _ if v >= 1000. => format!("{} MB/s", trim(v / 1000.)),
        _ if v >= 1. => format!("{} KB/s", trim(v)),
        _ => format!("{} B/s", (v * 1000.).round()),
    }
}

fn color(ix: usize, p: P) -> Color {
    [
        p.blue,
        p.green,
        p.orange,
        p.red,
        rgb(0xbf5af2),
        rgb(0xff375f),
        rgb(0x64d2ff),
        rgb(0xffd60a),
        rgb(0x5e5ce6),
        p.dim,
    ][ix % 10]
}

#[derive(Default)]
struct Chart<'a> {
    lines: Vec<(usize, &'a str, &'a [Value])>,
    totals: Vec<Option<f64>>,
    reference: [f64; 2],
    requested: f64,
}
fn collect<'a>(f: &'a Series, resource: &'a Value, data: &'a Value) -> Chart<'a> {
    let mut chart = Chart::default();
    let metric = METRICS[f.metric].0;
    let node = resource["kind"] == "Node";
    if node {
        chart
            .lines
            .push((0, val(&resource["metadata"], "name"), list(data, "values")));
        if f.metric < 2 {
            chart.reference = ["capacity", "allocatable"]
                .map(|field| quantity(val(&resource["status"][field], metric), f.metric == 0));
            chart.requested = chart.reference[1];
        }
    } else if resource["kind"] == "Pod" {
        let name = val(&resource["metadata"], "name");
        chart
            .lines
            .push((0, name, list(&data["pods"][name], "values")));
        if f.metric < 2 {
            chart.reference = ["limits", "requests"].map(|field| {
                list(&resource["spec"], "containers")
                    .iter()
                    .map(|c| quantity(val(&c["resources"][field], metric), f.metric == 0))
                    .sum()
            });
            chart.requested = chart.reference[1];
        }
    } else {
        for (ix, pod) in f.pods.iter().flatten().enumerate() {
            let name = val(pod, "name");
            if !f.visible.contains(name) {
                continue;
            }
            let values = list(&data["pods"][name], "values");
            chart.lines.push((ix, name, values));
            if f.metric < 2 {
                let request = pod["resourceRequests"][metric].as_f64().unwrap_or_default();
                let limit = pod["resourceLimits"][metric].as_f64().unwrap_or_default();
                chart.reference[0] = chart.reference[0].max(limit);
                chart.reference[1] = chart.reference[1].max(request);
                if values.iter().any(Value::is_number) {
                    chart.requested += request;
                }
            }
        }
    }
    for (_, _, values) in &chart.lines {
        if values.len() > chart.totals.len() {
            chart.totals.resize(values.len(), None);
        }
        for (sum, sample) in chart.totals.iter_mut().zip(values.iter()) {
            if let Some(value) = sample.as_f64() {
                *sum = Some(sum.unwrap_or_default() + value);
            }
        }
    }
    chart
}

fn horizontal(mut graph: El, width: f32, y: f32, color: Color) -> El {
    for x in (0..width as usize).step_by(9) {
        graph = graph.child(el().absolute(x as f32, y).size(5., 1.).fill(color));
    }
    graph
}

fn plot(f: &Series, chart: &Chart, p: P) -> El {
    let w = f.width.max(8.);
    let height = 126.;
    let mut graph = el()
        .key("inline-metric-plot")
        .h(height + 12.)
        .w_full()
        .on_layout(|s: &mut Workspace, [_, _, w, _]| s.grid.inspection.series.width = w);
    let len = chart.totals.len();
    let start = if f.zoom { len / 2 } else { 0 };
    let limit = chart
        .lines
        .iter()
        .flat_map(|(_, _, values)| values.iter().skip(start))
        .filter_map(Value::as_f64)
        .chain(chart.reference)
        .fold(1., f64::max);
    let y = |v: f64| 6. + height * (1. - (v / limit).clamp(0., 1.) as f32);
    let x =
        |i: usize| 4. + (i - start) as f32 * (w - 8.) / len.saturating_sub(start + 1).max(1) as f32;
    for n in 0..=4 {
        graph = graph.child(
            el().absolute(0., 6. + height * n as f32 / 4.)
                .size(w, 1.)
                .fill(p.line),
        );
    }
    for (n, v) in chart.reference.iter().enumerate() {
        if *v > 0. {
            graph = horizontal(graph, w, y(*v), if n == 0 { p.orange } else { p.dim });
        }
    }
    let stride = (len - start).div_ceil(96).max(1);
    for &(ix, name, series) in &chart.lines {
        let ink = color(ix, p);
        let mut prev: Option<(f32, f32)> = None;
        // Bound visible segments per pod while preserving peaks in wide ranges.
        for (bucket, window) in series
            .get(start..)
            .unwrap_or_default()
            .chunks(stride)
            .enumerate()
        {
            let best = window
                .iter()
                .enumerate()
                .filter_map(|(i, v)| Some((i, v.as_f64()?)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let Some((offset, value)) = best else {
                prev = None;
                continue;
            };
            let index = start + bucket * stride + offset;
            let (px, py) = (x(index), y(value));
            if let Some((prev_x, prev_y)) = prev
                && window[..offset].iter().all(Value::is_number)
            {
                let dx = px - prev_x;
                let dy = py - prev_y;
                let length = dx.hypot(dy);
                graph = graph.child(
                    el().absolute((px + prev_x - length) / 2., (py + prev_y) / 2. - 1.)
                        .size(length + 0.5, 2.)
                        .radius(1.)
                        .fill(ink)
                        .rotate(dy.atan2(dx)),
                );
            }
            graph = graph.child(
                el().absolute(px - 2., py - 2.)
                    .size(4., 4.)
                    .radius(2.)
                    .fill(ink)
                    .help(format!("{name} · {}", fmt(f.metric, value))),
            );
            prev = window[offset + 1..]
                .iter()
                .all(Value::is_number)
                .then_some((px, py));
        }
    }
    graph
}

fn controls(f: &Series, p: P) -> El {
    let tab = |key: String, title: &str, active: bool| {
        area(key, title, p)
            .h(24.)
            .px(8.)
            .radius(5.)
            .fill(if active { p.card } else { CLEAR })
            .child(label(title, 11.5, 500., if active { p.fg } else { p.sub }))
    };
    let mut choices = col().w_full().gap(5.);
    for (j, chunk) in METRICS.chunks(3).enumerate() {
        let mut r = row().gap(1.).padding(2.).radius(7.).fill(p.ctrl);
        for (i, &(key, title)) in chunk.iter().enumerate() {
            let idx = j * 3 + i;
            r = r.child(
                metric_icons::selector(&format!("inline-{key}"), key, title, f.metric == idx, p)
                    .h(24.)
                    .radius(5.)
                    .fill(if f.metric == idx { p.card } else { CLEAR })
                    .w(0.)
                    .grow(1.)
                    .center()
                    .on_press(move |s: &mut Workspace| s.metric_choice(Some(idx), None)),
            );
        }
        choices = choices.child(r.w_full());
    }
    let mut times = row().padding(2.).radius(7.).fill(p.ctrl).w_full();
    for (i, range) in RANGES.iter().enumerate() {
        times = times.child(
            tab(
                format!("inline-range-{range}"),
                range,
                f.range_name() == *range,
            )
            .w(0.)
            .grow(1.)
            .center()
            .on_press(move |s: &mut Workspace| s.metric_choice(None, Some(i))),
        );
    }
    choices.child(times)
}

pub(super) fn card(s: &Workspace, resource: &Value, p: P) -> El {
    let mut body = col()
        .w_full()
        .child(section(s, "metrics", "Metrics", &i::CHART, p));
    if !s.section_open("metrics") {
        return body.child(el().h(14.)).child(hline(p));
    }
    let f = &s.grid.inspection.series;
    let mut inner = group_for(p).padding(10.).gap(7.);
    let node = resource["kind"] == "Node";
    if s.demo && f.data.is_none() {
        return body
            .child(inner.child(metric_icons::state(
                &metric_icons::UNPLUGGED,
                "Metrics provider unreachable",
                p.sub,
            )))
            .child(el().h(14.))
            .child(hline(p));
    }
    let mut actions = row()
        .w_full()
        .h(27.)
        .center_y()
        .gap(2.)
        .child(label(METRICS[f.metric].1, 12., 600., p.fg))
        .child(space());
    if f.data.is_some() {
        let mut zoom = area("inline-zoom", if f.zoom { "Reset zoom" } else { "Zoom" }, p)
            .h(25.)
            .px(5.)
            .gap(4.);
        if f.zoom {
            zoom = zoom.child(pic(&metric_icons::RESET_ZOOM, 12., p.blue).key("inline-reset-icon"));
        }
        actions = actions.child(
            zoom.child(label(
                if f.zoom { "Reset zoom" } else { "Zoom" },
                11.,
                500.,
                p.blue,
            ))
            .on_press(|s: &mut Workspace| {
                s.grid.inspection.series.zoom = !s.grid.inspection.series.zoom
            }),
        );
    }
    actions = actions
        .child(
            metric_icons::tool_button("inline-refresh", "Refresh", &metric_icons::REFRESH, p)
                .on_press(|s: &mut Workspace| s.metric_choice(None, None)),
        )
        .child(
            metric_icons::tool_button(
                "inline-settings",
                "Monitoring settings",
                &metric_icons::GEAR,
                p,
            )
            .on_press(|s: &mut Workspace| s.open_panel(Page::Settings)),
        );
    inner = inner.child(controls(f, p)).child(actions);
    if let Some(error) = &f.error {
        inner = inner.child(metric_icons::state(
            &metric_icons::UNPLUGGED,
            error,
            p.orange,
        ));
    }
    if let Some(data) = &f.data {
        let chart = collect(f, resource, data);
        if let Some(latest) = chart.totals.iter().rev().flatten().next() {
            let mut top = row().w_full().h(28.).gap(7.).center_y().child(label(
                fmt(f.metric, *latest),
                19.,
                600.,
                p.fg,
            ));
            if chart.requested > 0. {
                let relative = if node { "allocatable" } else { "requested" };
                top = top.child(label(
                    format!("{:.0}% of {relative}", latest / chart.requested * 100.),
                    11.,
                    400.,
                    p.sub,
                ));
            }
            inner = inner.child(top).child(plot(f, &chart, p));
            let refs = if node {
                ["Capacity", "Allocatable"]
            } else if resource["kind"] == "Pod" {
                ["Limit", "Request"]
            } else {
                ["Limit per pod", "Request per pod"]
            };
            for (i, title) in refs.into_iter().enumerate() {
                if chart.reference[i] > 0. {
                    inner = inner.child(label(
                        format!("{title} · {}", fmt(f.metric, chart.reference[i])),
                        11.,
                        500.,
                        if i == 0 { p.orange } else { p.sub },
                    ));
                }
            }
        } else {
            inner = inner.child(metric_icons::state(
                &metric_icons::WAVEFORM,
                &format!("No samples in the last {}", f.range_name()),
                p.sub,
            ));
        }
    } else if f.error.is_none() {
        let (status, glyph) = if !node && f.pods.as_ref().is_some_and(Vec::is_empty) {
            ("No pods found", &metric_icons::WAVEFORM)
        } else if !node && f.pods.is_some() && f.visible.is_empty() {
            ("Select a pod to display metrics", &metric_icons::WAVEFORM)
        } else {
            ("Loading metrics…", &metric_icons::SEARCH)
        };
        inner = inner.child(metric_icons::state(glyph, status, p.sub));
    }
    if let Some(pods) = &f.pods {
        for (i, pod) in pods.iter().take(LEGEND).enumerate() {
            let name = val(pod, "name").to_owned();
            let active = f.visible.contains(&name);
            let link = Link::core("Pod", &name, val(&resource["metadata"], "namespace"));
            let mut chip = area(format!("inline-pod-{i}"), &name, p)
                .w(0.)
                .grow(1.)
                .h(23.)
                .gap(6.)
                .px(7.)
                .child(
                    el().size(8., 8.)
                        .radius(4.)
                        .fill(if active { color(i, p) } else { p.dim }),
                )
                .child(
                    label(&name, 11.5, 400., if active { p.fg } else { p.sub }).help(name.clone()),
                );
            if !active && f.visible.len() >= LIMIT {
                chip = chip
                    .disabled(true)
                    .help("Up to 8 pods can be shown at once");
            } else {
                chip = chip.on_press(move |s: &mut Workspace| s.select_chart_pod(&name));
            }
            inner = inner.child(
                row().w_full().gap(4.).center_y().child(chip).child(
                    tool(&format!("inline-open-pod-{i}"), "Inspect pod", &i::RIGHT, p)
                        .on_press(move |s: &mut Workspace| s.follow_link(link.clone(), false)),
                ),
            );
        }
        if pods.len() > LEGEND {
            inner = inner.child(label(
                format!("+{} more", pods.len() - LEGEND),
                11.,
                400.,
                p.dim,
            ));
        }
    }
    body = body.child(inner);
    body.child(el().h(14.)).child(hline(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle};
    use serde_json::json;

    #[test]
    fn inline_metric_icons_track_real_chart_states_and_controls() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.demo = false;
        let mut rt = rune::Runtime::new(
            s,
            |s, _| card(s, &json!({"kind":"Node"}), colors(true)),
            (362., 900.),
            rune::Env::new(true, 1.),
        );
        rt.frame(0.);
        settle(&mut rt);
        for id in [
            "inline-state-kanivet-metric-Search",
            "inline-refresh-icon",
            "inline-settings-icon",
            "metrics-icon-inline-network_rx",
        ] {
            assert!(rt.find(id).is_some(), "missing {id}");
        }
        rt.update(|s, _| {
            s.grid.inspection.series.error = Some("Metrics provider unavailable".into())
        });
        settle(&mut rt);
        assert!(rt.find("inline-state-kanivet-metric-Unplugged").is_some());
        rt.update(|s, _| {
            s.grid.inspection.series.error = None;
            s.grid.inspection.series.data = Some(json!({"values":[null]}));
        });
        settle(&mut rt);
        assert!(rt.find("inline-state-kanivet-metric-Waveform").is_some());
        rt.update(|s, _| s.grid.inspection.series.data = Some(json!({"values":[100,200]})));
        settle(&mut rt);
        click(&mut rt, "inline-zoom");
        assert!(rt.find("inline-reset-icon").is_some());
        click(&mut rt, "inline-zoom");
        assert!(!rt.state.grid.inspection.series.zoom);
    }
}
