//! The compact dashboard entry to Apps Overview and application details.
use super::*;
use std::collections::BTreeMap;

fn segment(label: &str, p: P) -> Color {
    match label {
        "Synced" | "Healthy" => p.green,
        "OutOfSync" | "Missing" => p.orange,
        "Progressing" => p.blue,
        "Degraded" => p.red,
        _ => p.sub,
    }
}
fn bands(name: &str, values: &BTreeMap<String, usize>, keys: &[&str], width: f32, p: P) -> El {
    let mut track = row().w_full().h(6.).gap(1.).radius(3.).fill(p.ctrl);
    let mut legends = col().w_full().gap(4.);
    let mut legend = row().w_full().center_y().gap(12.);
    let mut used = 0.;
    for &key in keys {
        let n = values.get(key).copied().unwrap_or_default();
        if n == 0 {
            continue;
        }
        let caption = if key == "OutOfSync" {
            "Out of sync"
        } else {
            key
        };
        let tone = segment(key, p);
        let item_width = 24. + (caption.len() + n.to_string().len()) as f32 * 6.;
        if used > 0. && used + item_width > width {
            legends = legends.child(legend);
            legend = row().w_full().center_y().gap(12.);
            used = 0.;
        }
        used += item_width;
        track = track.child(
            el().w(0.)
                .grow(n as f32)
                .h_full()
                .fill(tone)
                .help(format!("{caption} · {n}")),
        );
        legend = legend.child(
            row()
                .gap(5.)
                .center_y()
                .child(el().size(7., 7.).radius(4.).fill(tone))
                .child(label(caption, 11.5, 400., p.sub))
                .child(label(n.to_string(), 11.5, 600., p.fg)),
        );
    }
    col()
        .w_full()
        .gap(5.)
        .child(label(name, 11.5, 600., p.sub))
        .child(track)
        .child(legends.child(legend))
}

pub(super) fn widget(s: &Workspace, width: f32, p: P) -> Option<El> {
    let f = &s.panel;
    let stats = f.argo.stats.as_ref()?;
    if f.cluster != stats.cluster || s.desk.current().cluster != stats.cluster {
        return None;
    }
    let stacked = width <= 900.;
    let left_width = if stacked {
        width - 32.
    } else {
        (width - 50.) / 2.4
    };
    let mut header = row()
        .w_full()
        .center_y()
        .gap(10.)
        .child(label("Argo CD", 15., 600., p.fg));
    if f.argo.stale {
        header = header.child(
            label("Stale", 11., 500., p.orange)
                .help("Showing the last successful application summary."),
        );
    }
    header = header.child(space()).child(
        area("dashboard-argo-list", "Open apps overview", p)
            .h(22.)
            .child(label("Open apps overview", 12.5, 500., p.blue))
            .on_press(|s: &mut Workspace| s.open_argo_widget(None)),
    );
    let mut tiles = row().w_full().gap(8.);
    for (name, value, color) in [
        ("Applications", stats.total, p.fg),
        ("Syncing", stats.syncing, p.blue),
        ("Synced in 24h", stats.recent, p.fg),
    ] {
        tiles = tiles.child(
            col()
                .w(0.)
                .grow(1.)
                .min_w(0.)
                .gap(4.)
                .px(12.)
                .py(10.)
                .radius(8.)
                .fill(p.ctrl)
                .child(label(value.to_string(), 22., 600., color))
                .child(label(name, 12., 400., p.sub).help(name)),
        );
    }
    let left = if stacked {
        col().w_full()
    } else {
        col().w(0.).min_w(260.).grow(1.)
    };
    let left = left.gap(12.).child(header).child(tiles).child(
        col()
            .w_full()
            .gap(10.)
            .child(bands(
                "Sync",
                &stats.sync,
                &["Synced", "OutOfSync", "Unknown"],
                left_width,
                p,
            ))
            .child(bands(
                "Health",
                &stats.health,
                &["Healthy", "Progressing", "Degraded", "Missing", "Suspended"],
                left_width,
                p,
            )),
    );
    let mut right = if stacked {
        col().w_full()
    } else {
        col().w(0.).min_w(0.).grow(1.4)
    };
    if stats.attention.is_empty() {
        right = right
            .gap(6.)
            .child(label("Status", 11.5, 600., p.sub))
            .child(
                row()
                    .key("dashboard-argo-healthy")
                    .w_full()
                    .center()
                    .gap(8.)
                    .px(12.)
                    .py(14.)
                    .radius(8.)
                    .fill(p.green.alpha(0.13))
                    .child(el().size(7., 7.).radius(4.).fill(p.green))
                    .child(label("All applications healthy", 13., 500., p.green)),
            );
    } else {
        right = right
            .gap(6.)
            .child(label("Needs attention", 11.5, 600., p.sub));
        let mut entries = col().w_full().gap(1.);
        for app in &stats.attention {
            let id = actions::argo::key(app);
            let name = val(app, "name");
            let health = val(app, "health");
            let tone = segment(health, p);
            let target = app.clone();
            entries = entries.child(
                area(format!("dashboard-argo-app-{id}"), &id, p)
                    .h(28.)
                    .w_full()
                    .px(9.)
                    .radius(6.)
                    .gap(8.)
                    .child(
                        label(name, 11.5, 400., p.fg)
                            .grow(1.)
                            .min_w(0.)
                            .help(id.clone()),
                    )
                    .child(
                        row()
                            .h(18.)
                            .center()
                            .px(7.)
                            .radius(5.)
                            .fill(p.ctrl)
                            .child(label(val(app, "namespace"), 11., 400., p.sub)),
                    )
                    .child(
                        row()
                            .h(18.)
                            .center()
                            .px(7.)
                            .radius(5.)
                            .fill(tone.alpha(0.13))
                            .child(label(health, 11., 600., tone)),
                    )
                    .on_press(move |s: &mut Workspace| s.open_argo_widget(Some(&target))),
            );
        }
        right = right.child(entries);
    }
    let layout = if stacked { col() } else { row() };
    Some(
        layout
            .key("dashboard-argo")
            .w_full()
            .gap(18.)
            .px(16.)
            .py(14.)
            .fill(p.card)
            .radius(10.)
            .child(left)
            .child(right),
    )
}
