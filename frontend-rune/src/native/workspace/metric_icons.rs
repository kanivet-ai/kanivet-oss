//! Kanivet dd6e982 · components/metrics/metricsIcons.tsx. See parity/NOTICE.md.
use super::*;
pub(super) static CPU: Icon = Icon {
    name: "kanivet-metric-cpu",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="8" height="8" rx="1.5" /><rect x="6.5" y="6.5" width="3" height="3" rx="0.5" /><path d="M6 1.5V4M10 1.5V4M6 12v2.5M10 12v2.5M1.5 6H4M1.5 10H4M12 6h2.5M12 10h2.5" /></g>"#,
};
pub(super) static MEMORY: Icon = Icon {
    name: "kanivet-metric-memory",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="1.5" y="4.5" width="13" height="7" rx="1.5" /><path d="M4.5 7v2M7 7v2M9.5 7v2M12 7v2M3.5 11.5v1.5M8 11.5v1.5M12.5 11.5v1.5" /></g>"#,
};
pub(super) static NETWORK_RX: Icon = Icon {
    name: "kanivet-metric-network_rx",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 2v8.5" /><path d="M4.8 7.3 8 10.5l3.2-3.2" /><path d="M2.5 13.5h11" /></g>"#,
};
pub(super) static NETWORK_TX: Icon = Icon {
    name: "kanivet-metric-network_tx",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 13V4.5" /><path d="M4.8 7.7 8 4.5l3.2 3.2" /><path d="M2.5 2.5h11" /></g>"#,
};
pub(super) static DISK_READ: Icon = Icon {
    name: "kanivet-metric-disk_read",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2 11.5A1.5 1.5 0 0 1 3.5 10h9a1.5 1.5 0 0 1 1.5 1.5v1A1.5 1.5 0 0 1 12.5 14h-9A1.5 1.5 0 0 1 2 12.5Z" /><path d="M11.5 12h.01" /><path d="M8 1.5v6" /><path d="M5.8 5.3 8 7.5l2.2-2.2" /></g>"#,
};
pub(super) static DISK_WRITE: Icon = Icon {
    name: "kanivet-metric-disk_write",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2 11.5A1.5 1.5 0 0 1 3.5 10h9a1.5 1.5 0 0 1 1.5 1.5v1A1.5 1.5 0 0 1 12.5 14h-9A1.5 1.5 0 0 1 2 12.5Z" /><path d="M11.5 12h.01" /><path d="M8 7.5v-6" /><path d="M5.8 3.7 8 1.5l2.2 2.2" /></g>"#,
};
pub(super) static CLOCK: Icon = Icon {
    name: "kanivet-metric-Clock",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="6" /><path d="M8 4.5V8l2.5 1.5" /></g>"#,
};
pub(super) static REFRESH: Icon = Icon {
    name: "kanivet-metric-Refresh",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" /><path d="M13.5 2.5v3h-3" /></g>"#,
};
pub(super) static RESET_ZOOM: Icon = Icon {
    name: "kanivet-metric-ResetZoom",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="7" cy="7" r="4.5" /><path d="M13.5 13.5 10.2 10.2" /><path d="M5 7h4" /></g>"#,
};
pub(super) static GEAR: Icon = Icon {
    name: "kanivet-metric-Gear",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="2.2" /><path d="M8 1.8v1.7M8 12.5v1.7M1.8 8h1.7M12.5 8h1.7M3.6 3.6l1.2 1.2M11.2 11.2l1.2 1.2M3.6 12.4l1.2-1.2M11.2 4.8l1.2-1.2" /></g>"#,
};
pub(super) static WAVEFORM: Icon = Icon {
    name: "kanivet-metric-Waveform",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12h3l2.5-6 3 12 3-9 2 3H21" /></g>"#,
};
pub(super) static UNPLUGGED: Icon = Icon {
    name: "kanivet-metric-Unplugged",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3v4M15 3v4" /><path d="M6 7h12v3a6 6 0 0 1-12 0V7Z" /><path d="M12 16v5" /><path d="M4 20 20 4" /></g>"#,
};
pub(super) static KEY: Icon = Icon {
    name: "kanivet-metric-Key",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="14" r="4" /><path d="M10.8 11.2 20 2M15 7l3 3M17.5 4.5l2 2" /></g>"#,
};
pub(super) static SEARCH: Icon = Icon {
    name: "kanivet-metric-Search",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="6.5" /><path d="M20.5 20.5 16 16" /></g>"#,
};
pub(super) fn series(name: &str) -> Option<&'static Icon> {
    Some(match name {
        "cpu" => &CPU,
        "memory" => &MEMORY,
        "network_rx" => &NETWORK_RX,
        "network_tx" => &NETWORK_TX,
        "disk_read" => &DISK_READ,
        "disk_write" => &DISK_WRITE,
        _ => return None,
    })
}

/// Keep button identifiers stable in both the panel and narrower inspector.
pub(super) fn segment(key: &'static str, title: &str, active: bool, p: P) -> El {
    selector(key, key, title, active, p)
}

pub(super) fn selector(control: &str, key: &str, title: &str, active: bool, p: P) -> El {
    let color = if active { p.fg } else { p.sub };
    let mut button = area(control, title, p).gap(4.);
    if let Some(glyph) = series(key) {
        button = button.child(pic(glyph, 12., color).key(format!("metrics-icon-{control}")));
    }
    button.child(label(title, 11.5, 500., color))
}

pub(super) fn tool_button(key: &str, title: &str, glyph: &'static Icon, p: P) -> El {
    area(key, title, p)
        .size(30., 28.)
        .center()
        .child(pic(glyph, 12., p.sub).key(format!("{key}-icon")))
        .help(title.to_owned())
}

pub(super) fn state(glyph: &'static Icon, content: &str, ink: Color) -> El {
    row()
        .w_full()
        .gap(8.)
        .px(8.)
        .center_y()
        .child(pic(glyph, 22., ink).key(format!("inline-state-{}", glyph.name)))
        .child(
            text(content.to_owned())
                .font(TextStyle::new(12., 400.))
                .color(ink)
                .min_w(0.)
                .grow(1.),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actions::Page,
        inspection::series::METRICS,
        tests::{click, settle, setup},
    };

    #[test]
    fn metric_panel_buttons_match_series_and_keep_range_action() {
        let mut rt = setup("pods");
        click(&mut rt, "res-shop/checkout-api-756bc8fc45-qw6vz");
        rt.update(|s, _| s.open_panel(Page::Metrics));
        settle(&mut rt);
        for ((key, _), glyph) in METRICS.into_iter().zip([
            &CPU,
            &MEMORY,
            &NETWORK_RX,
            &NETWORK_TX,
            &DISK_READ,
            &DISK_WRITE,
        ]) {
            assert_eq!(series(key).unwrap().name, glyph.name);
            assert!(
                rt.find(&format!("metrics-icon-{key}")).is_some(),
                "missing {key}"
            );
            click(&mut rt, key);
            assert_eq!(rt.state.panel.metric, key);
        }
        assert!(rt.find("metrics-range-icon").is_some());
        click(&mut rt, "6h");
        assert_eq!(rt.state.panel.range, "6h");
        assert!(series("unavailable").is_none());
    }

    #[test]
    fn provider_keys_and_artwork_use_distinct_scales() {
        let mut rt = setup("pods");
        rt.update(|s, _| s.open_panel(Page::Settings));
        settle(&mut rt);
        assert!(rt.find("metrics-tenant-icon").is_some());
        for glyph in [&KEY, &WAVEFORM, &SEARCH, &UNPLUGGED] {
            assert_eq!(glyph.view, 24.);
        }
        for glyph in [&CLOCK, &REFRESH, &RESET_ZOOM, &GEAR] {
            assert_eq!(glyph.view, 16.);
        }
    }
}
