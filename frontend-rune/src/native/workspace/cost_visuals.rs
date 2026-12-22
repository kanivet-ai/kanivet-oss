//! FinOps amount visuals. An allocation estimate is never a measured bill.
use super::*;

fn sparkline(points: &[Value], id: &str, p: P) -> Option<El> {
    if points.len() < 2 {
        return None;
    }
    let values = points
        .iter()
        .map(Value::as_f64)
        .collect::<Option<Vec<_>>>()?;
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if max == min { 1. } else { max - min };
    let line = values
        .iter()
        .enumerate()
        .map(|(i, n)| {
            [
                60. * i as f32 / (values.len() - 1) as f32,
                20. - 20. * ((n - min) / span) as f32,
            ]
        })
        .collect::<Vec<_>>();
    let last = *values.last()?;
    let tint = if last > values[0] { p.red } else { p.green };
    let summary = format!("Cost trend · {} to {}", money(values[0]), money(last));
    Some(
        rune::canvas(rune::Shape::new().stroke(line, 1.5, tint))
            .size(60., 20.)
            .key(format!("cost-sparkline-{id}"))
            .label(summary.clone())
            .help(summary),
    )
}

pub(super) fn breakdown(v: &Value, id: &str, p: P) -> Option<El> {
    if v["priceMissing"] == true || (val(v, "podName").is_empty() && val(v, "kind").is_empty()) {
        return None;
    }
    let amount = v["monthlyCost"].as_f64().filter(|n| *n > 0.)?;
    let mut heading = row().w_full().h(22.).center_y().gap(10.).child(label(
        "Cost Breakdown (Estimated)",
        12.5,
        600.,
        p.fg,
    ));
    // The standard FinOps response has no history. Only plot explicitly supplied samples.
    if let Some(trend) = sparkline(list(v, "datapoints"), id, p) {
        heading = heading.child(trend)
    }
    let mut rects = row().size(200., 12.).radius(4.);
    let mut labels = row().center_y().gap(10.);
    for (name, part, color) in [
        ("CPU", 0.7, p.blue),
        ("Memory", 0.3, rgb(if p.dark { 0xbf5af2 } else { 0xaf52de })),
    ] {
        let text = format!("{name} ~{}", money(amount * part));
        rects = rects.child(
            el().size(200. * part as f32, 12.)
                .fill(color)
                .label(text.clone())
                .help(text.clone()),
        );
        labels = labels.child(label(text, 12., 500., p.sub))
    }
    Some(
        col()
            .w_full()
            .key(format!("cost-breakdown-{id}"))
            .gap(5.)
            .child(heading)
            .child(row().center_y().gap(12.).child(rects).child(labels)),
    )
}
