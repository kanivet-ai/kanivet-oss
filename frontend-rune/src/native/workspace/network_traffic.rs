//! Observed traffic in Network. Check path hands off a snapshot query only.
use super::network_coverage::{
    banner, card, check_path, empty, fixed_one, pct, section, table, table_head, table_row,
};
use super::*;

fn rate(rps: f64) -> String {
    if rps >= 100. {
        format!("{:.0}/s", rps.round())
    } else if rps >= 1. {
        format!("{}/s", fixed_one(rps))
    } else if rps > 0. {
        format!("{}/min", fixed_one(rps * 60.))
    } else {
        "0/s".into()
    }
}
fn latency(data: &Value) -> String {
    match data.as_f64() {
        Some(ms) if ms > 0. => format!("{:.0} ms", ms.round()),
        _ => "–".into(),
    }
}
fn tone(ratio: f64, p: P) -> Color {
    if ratio >= 0.05 {
        p.red
    } else if ratio > 0. {
        p.orange
    } else {
        p.green
    }
}

fn window(f: &Panel, p: P) -> El {
    let mut group = row()
        .key("net-window")
        .role("group")
        .label("Window")
        .gap(1.)
        .padding(2.)
        .radius(7.)
        .fill(rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 }));
    for (index, title) in ["5m", "15m", "1h"].into_iter().enumerate() {
        let selected = f.network.window == index;
        group = group.child(
            choice(&format!("net-{title}"), title, selected, p)
                .checked(selected)
                .h(22.)
                .radius(5.)
                .hover(CLEAR)
                .box_shadow(tab_shadow(selected, p))
                .on_press(move |s: &mut Workspace| s.network_window(index)),
        );
    }
    group
}

fn wrapped(value: &str, size: f32, height: f32, p: P) -> El {
    text(value.to_owned())
        .wrap()
        .w_full()
        .font(TextStyle::new(size, 400.).lh(height))
        .color(p.sub)
}

fn source_card(n: usize, data: &Value, width: f32, p: P) -> El {
    let (status, color) = match val(data, "status") {
        "available" => ("Available", p.green),
        "detected" => ("Installed, metrics missing", p.orange),
        _ => (
            "Not installed",
            rgb(if p.dark { 0x98989d } else { 0x8e8e93 }),
        ),
    };
    let mut src = col()
        .w_full()
        .px(14.)
        .py(12.)
        .gap(6.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.)
                .flex_wrap()
                .child(dot(7., color))
                .child(label(val(data, "name"), 13., 600., p.fg))
                .child(label(status, 12., 400., p.dim)),
        )
        .child(wrapped(val(data, "detail"), 12.5, 17.5, p));
    if !list(data, "hints").is_empty() {
        let mut hints = col().w_full();
        for hint in list(data, "hints").iter().filter_map(Value::as_str) {
            hints = hints.child(
                row()
                    .w_full()
                    .child(label("•", 12., 400., p.sub).w(16.))
                    .child(wrapped(hint, 12., 18., p).min_w(0.).shrink()),
            );
        }
        src = src.child(hints);
    }
    card(src, p).key(format!("net-source-{n}")).w(width)
}

fn no_telemetry(data: &Value, p: P, width: f32) -> El {
    let message = concat!(
        "Observed flows need a service mesh or an eBPF CNI that exports metrics to Prometheus. ",
        "The path checker and the policy coverage view work without them."
    );
    let mut body = col().w_full().key("net-no-telemetry").gap(12.).child(empty(
        "net-no-telemetry-title",
        "No traffic telemetry found",
        message,
        p,
    ));
    let sources = list(data, "sources");
    if !sources.is_empty() {
        let count = (((width + 10.) / 290.).floor() as usize)
            .max(1)
            .min(sources.len());
        let tile = ((width - (count - 1) as f32 * 10.) / count as f32).max(1.);
        let mut cards = row().w_full().gap(10.).flex_wrap();
        for (i, source) in sources.iter().enumerate() {
            cards = cards.child(source_card(i, source, tile, p));
        }
        body = body.child(cards);
    }
    if !val(data, "error").is_empty() {
        body = body.child(banner(val(data, "error"), p).key("net-traffic-warning"));
    }
    body
}

fn endpoint(data: &Value) -> String {
    format!("{}/{}", val(data, "namespace"), val(data, "workload"))
}
fn identity(data: &Value, destination: bool, width: f32, p: P) -> El {
    let muted = if p.dark {
        rgb(0xebebf5).alpha(0.34)
    } else {
        rgb(0x3c3c43).alpha(0.36)
    };
    let name = val(data, "workload");
    let service = val(data, "service");
    let mut target = endpoint(data);
    let mut cell = row()
        .role("cell")
        .w(width)
        .min_w(0.)
        .gap(4.)
        .center_y()
        .clip_rounded(0.)
        .child(mono(
            format!("{}/", val(data, "namespace")),
            11.5,
            400.,
            muted,
        ))
        .child(label(name, 13., 400., p.fg));
    if destination && !service.is_empty() && service != name {
        target.push_str(&format!(" via {service}"));
        cell = cell.child(label(format!("via {service}"), 12., 400., muted));
    }
    cell.help(target)
}
fn number(value: String, width: f32, p: P) -> El {
    label(value, 12.5, 400., p.sub)
        .w(width)
        .font(TextStyle::new(12.5, 400.).features("'tnum' 1"))
}

fn current(s: &Workspace, cluster: &str, index: usize, data: &Value) -> bool {
    s.panel.page == Page::Network
        && s.panel.network.tab == Tab::Traffic
        && s.panel.pending.is_none()
        && s.panel.error.is_empty()
        && s.panel.network.review.is_none()
        && !s.panel.network.namespace_menu
        && s.panel.cluster == cluster
        && s.desk.current().cluster == cluster
        && list(&s.panel.data, "flows").get(index) == Some(data)
}

fn flow_row(f: &Panel, flow: &Value, i: usize, widths: &[f32; 7], p: P) -> El {
    let src = &flow["source"];
    let dest = &flow["destination"];
    let ratio = flow["errorRate"].as_f64().unwrap_or_default();
    let data = std::rc::Rc::new(flow.clone());
    let mut action = row().role("cell").w(widths[6]).center_y();
    if [src, dest]
        .into_iter()
        .all(|v| !matches!(val(v, "workload"), "" | "unknown"))
    {
        let cluster = f.cluster.clone();
        let data = data.clone();
        action = action.child(check_path(format!("net-flow-check-{i}"), p).on_press(
            move |s: &mut Workspace| {
                if current(s, &cluster, i, &data) {
                    s.network_check_flow(&data)
                }
            },
        ));
    }
    let cluster = f.cluster.clone();
    table_row(i, p)
        .focusable(true)
        .key(format!("net-flow-{i}"))
        .label(format!("{} → {}", endpoint(src), endpoint(dest)))
        .child(identity(src, false, widths[0], p))
        .child(identity(dest, true, widths[1], p))
        .child(
            label(val(flow, "protocol"), 12.5, 400., p.sub)
                .key(format!("net-flow-protocol-{i}"))
                .w(widths[2])
                .role("cell"),
        )
        .child(
            number(rate(flow["rps"].as_f64().unwrap_or_default()), widths[3], p)
                .role("cell")
                .key(format!("net-flow-rate-{i}")),
        )
        .child(
            row()
                .w(widths[4])
                .role("cell")
                .center_y()
                .gap(3.5)
                // The inline status dot sits on the percentage baseline.
                .child(el().size(7., 9.).pt(2.).child(dot(7., tone(ratio, p))))
                .child(number(pct(ratio), widths[4] - 10.5, p).key(format!("net-flow-errors-{i}"))),
        )
        .child(
            number(latency(&flow["p95Ms"]), widths[5], p)
                .role("cell")
                .key(format!("net-flow-p95-{i}")),
        )
        .child(action)
        .on_press(move |s: &mut Workspace| {
            if current(s, &cluster, i, &data) {
                let open = &mut s.panel.network.expanded;
                *open = (*open != Some(i)).then_some(i);
            }
        })
}

pub(super) fn render(f: &Panel, p: P, width: f32) -> El {
    let data = &f.data;
    if data["available"] != true {
        return scroll(no_telemetry(data, p, width));
    }
    let flows = list(data, "flows");
    let hubble = val(data, "source").eq_ignore_ascii_case("hubble");
    let source = if hubble { "Hubble" } else { "Istio" };
    let heading = format!("{} flows · from {source}", flows.len());
    let mut body = col().w_full().gap(12.).child(
        section("net-flow-summary", &heading, p)
            .key("net-traffic-head")
            .child(window(f, p)),
    );
    if flows.is_empty() {
        return scroll(
            body.child(
                empty(
                    "net-traffic-empty-text",
                    "",
                    "No traffic in this window.",
                    p,
                )
                .key("net-empty"),
            ),
        );
    }

    // Seven CSS columns, six 10pt gaps, and 12pt padding on each side.
    // The full table scrolls horizontally in a narrow pane.
    let width = width.max(820.);
    let flexible = width - 480.;
    let first = (flexible * 1.5 / 3.2).max(160.).min(flexible - 180.);
    let widths = [first, flexible - first, 70., 80., 80., 70., 96.];
    let labels = [
        "Source",
        "Destination",
        "Protocol",
        "Rate",
        if hubble { "Drops" } else { "Errors" },
        "p95",
        "",
    ];
    let mut rows = col()
        .w_full()
        .child(table_head(&labels, &widths, p).key("net-traffic-columns"));
    for (i, flow) in flows.iter().enumerate() {
        rows = rows.child(flow_row(f, flow, i, &widths, p));
        // Retain the native optional service and error throughput disclosure.
        if f.network.expanded == Some(i) {
            let service = |r: &Value| {
                if val(r, "service").is_empty() {
                    val(r, "workload").to_owned()
                } else {
                    val(r, "service").to_owned()
                }
            };
            let unit = if hubble { "drops/s" } else { "errors/s" };
            rows = rows.child(
                text_line(
                    format!(
                        "{} → {}   ·   {:.3} {unit}",
                        service(&flow["source"]),
                        service(&flow["destination"]),
                        flow["errorRps"].as_f64().unwrap_or_default()
                    ),
                    p,
                )
                .key(format!("net-flow-details-{i}"))
                .px(12.)
                .py(6.),
            );
        }
    }
    body = body.child(table(width, rows, p).key("net-traffic-table"));
    scroll(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle};
    use rune::{Env, Runtime};
    use serde_json::json;
    type Rt = Runtime<Workspace>;
    fn setup(compact: bool) -> Rt {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", !compact);
        assert!(s.demo && s.desk.tx.is_none());
        s.open_panel(Page::Network);
        let bounds = if compact { (900., 560.) } else { (1440., 900.) };
        let mut rt = Runtime::new(s, crate::view::render, bounds, Env::new(!compact, 1.));
        rt.frame(0.);
        settle(&mut rt);
        click(&mut rt, "net-traffic");
        assert_eq!(rt.state.panel.network.tab, Tab::Traffic);
        rt
    }
    fn content(rt: &Rt) -> String {
        rt.elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .flat_map(|e| [e.text, e.label])
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn assert_text(rt: &Rt, key: &str, value: &str) {
        let e = rt
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(e.text.as_deref(), Some(value), "{key}");
    }
    #[test]
    fn traffic_formats_rates_and_thresholds() {
        for (rate_value, expected) in [
            (-0.5, "0/s"),
            (0., "0/s"),
            (0.05, "3.0/min"),
            (0.99, "59.4/min"),
            (1., "1.0/s"),
            (1.25, "1.3/s"),
            (2.345, "2.3/s"),
            (2.55, "2.5/s"),
            (99.5, "99.5/s"),
            (100., "100/s"),
            (100.5, "101/s"),
        ] {
            assert_eq!(rate(rate_value), expected)
        }
        assert_eq!(latency(&Value::Null), "–");
        assert_eq!(latency(&json!(0)), "–");
        assert_eq!(latency(&json!(18.5)), "19 ms");
        for dark in [false, true] {
            let p = colors(dark);
            assert_eq!(tone(0., p), p.green);
            assert_eq!(tone(0.0003, p), p.orange);
            assert_eq!(tone(0.0499, p), p.orange);
            assert_eq!(tone(0.05, p), p.red);
        }
    }

    #[test]
    fn traffic_windows_and_path_handoff() {
        for compact in [false, true] {
            let mut rt = setup(compact);
            for (key, value) in [
                ("net-flow-summary", "1 flows · from Istio"),
                ("net-flow-protocol-0", "HTTP"),
                ("net-flow-rate-0", "4.5/s"),
                ("net-flow-errors-0", "0.2%"),
                ("net-flow-p95-0", "19 ms"),
            ] {
                assert_text(&rt, key, value)
            }
            for (key, window) in [("net-15m", 1), ("net-1h", 2), ("net-5m", 0)] {
                click(&mut rt, key);
                assert_eq!(rt.state.panel.network.window, window);
                assert_eq!(rt.state.panel.section, "network/flows");
            }
            click(&mut rt, "net-flow-0");
            assert!(rt.find("net-flow-details-0").is_some());
            click(&mut rt, "net-flow-0");
            assert!(rt.find("net-flow-details-0").is_none());
            rt.update(|_, tx| tx.scroll_into_view("net-flow-check-0"));
            settle(&mut rt);
            click(&mut rt, "net-flow-check-0");
            let n = &rt.state.panel.network;
            assert_eq!(n.tab, Tab::Path);
            assert_eq!(n.source["name"], "checkout");
            assert_eq!(n.dest["name"], "cart");
            assert_eq!(n.dest["kind"], "Service");
            assert_eq!(n.port.text, "80");
            assert_eq!(n.result["verdict"], "allowed");
            assert_eq!(rt.state.panel.section, "network/path");
            assert!(n.review.is_none() && n.probe.is_null() && rt.state.desk.tx.is_none());
        }
    }

    #[test]
    fn traffic_sources_empty_and_unresolved_endpoints() {
        for compact in [false, true] {
            let mut rt = setup(compact);
            let original = rt.state.panel.data["flows"][0].clone();
            rt.update(|s, _| s.panel.error = "Could not read traffic metrics".into());
            settle(&mut rt);
            assert!(rt.find("net-error").is_some());
            assert!(content(&rt).contains("Could not read traffic metrics"));
            assert!(rt.find("net-flow-0").is_none());
            assert!(!current(&rt.state, "demo-west", 0, &original));
            rt.update(|s, _| {
                s.panel.error.clear();
                s.panel.data = Value::Null;
            });
            settle(&mut rt);
            assert!(rt.find("net-loading").is_some());
            assert!(content(&rt).contains("Looking for Istio and Hubble metrics…"));
            assert!(rt.find("net-5m").is_none());
            rt.update(|s,_|s.panel.data=json!({
                "available":false,"error":"Metrics not configured.",
                "sources":[
                    {"name":"Istio","status":"detected","detail":"No scraping target.","hints":["Check scrape settings."]},
                    {"name":"Hubble","status":"unavailable","detail":"No compatible agent."}
                ]
            }));
            settle(&mut rt);
            for value in [
                "No traffic telemetry found",
                "Installed, metrics missing",
                "Not installed",
                "No scraping target.",
                "Check scrape settings.",
                "Metrics not configured.",
            ] {
                assert!(content(&rt).contains(value), "missing {value}");
            }
            assert!(rt.find("net-5m").is_none());
            assert!(!current(&rt.state, "demo-west", 0, &original));
            rt.update(|s, _| s.panel.data = json!({"available":true,"source":"hubble","flows":[]}));
            settle(&mut rt);
            assert_text(&rt, "net-flow-summary", "0 flows · from Hubble");
            assert_text(&rt, "net-traffic-empty-text", "No traffic in this window.");
            assert!(rt.find("net-5m").is_some());
            assert!(rt.find("net-flow-check-0").is_none());
            rt.update(|s,_|s.panel.data=json!({
                "available":true,"source":"hubble","flows":[
                    {"source":{"namespace":"shop","workload":"unknown"},
                        "destination":{"namespace":"shop","workload":"cart"},
                        "protocol":"TCP","rps":0.05,"errorRate":0.0001},
                    {"source":{"namespace":"shop","workload":"checkout"},
                        "destination":{"namespace":"shop","workload":"cart-v2","service":"cart"},
                        "protocol":"TCP","rps":100.5,"errorRate":0.05}
                ]
            }));
            settle(&mut rt);
            assert!(content(&rt).contains("Drops") && content(&rt).contains("via cart"));
            assert_text(&rt, "net-flow-rate-0", "3.0/min");
            assert_text(&rt, "net-flow-errors-0", "<0.1%");
            assert_text(&rt, "net-flow-p95-0", "–");
            assert!(rt.find("net-flow-check-0").is_none());
            assert!(!current(&rt.state, "demo-west", 0, &original));
            rt.update(|_, tx| tx.scroll_into_view("net-flow-check-1"));
            settle(&mut rt);
            click(&mut rt, "net-flow-check-1");
            assert_eq!(rt.state.panel.network.dest["name"], "cart");
            assert_eq!(rt.state.panel.network.result["verdict"], "allowed");
            assert!(
                rt.state.panel.network.review.is_none() && rt.state.panel.network.probe.is_null()
            );
        }
    }
}
