//! Network policy coverage. Filtering the report never changes the resource
//! identity, the aggregate counts or the independently visible policies.
use super::*;

// Rust's fixed precision uses ties-to-even. Of the exactly representable
// halfway tenths, .25 must instead round up to match JS Number.toFixed(1).
pub(super) fn fixed_one(value: f64) -> String {
    if value.abs().fract() == 0.25 {
        format!("{:.0}.3", value.trunc())
    } else {
        format!("{value:.1}")
    }
}
pub(super) fn pct(ratio: f64) -> String {
    if ratio <= 0. || !ratio.is_finite() {
        "0%".into()
    } else if ratio < 0.001 {
        "<0.1%".into()
    } else if ratio < 0.1 {
        format!("{}%", fixed_one(ratio * 100.))
    } else {
        format!("{:.0}%", (ratio * 100.).round())
    }
}

fn hover_color(p: P) -> Color {
    if p.dark {
        WHITE.alpha(0.055)
    } else {
        Color::BLACK.alpha(0.045)
    }
}
fn control_color(p: P) -> Color {
    rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 })
}

// The Traffic and Coverage tables share Network.css and primitives.css.
pub(super) fn banner(message: &str, p: P) -> El {
    col()
        .w_full()
        .radius(8.)
        .px(12.)
        .py(8.)
        .fill(p.orange.alpha(if p.dark { 0.16 } else { 0.14 }))
        .child(text_line(message, p).color(p.fg))
}
pub(super) fn empty(key: &str, title: &str, description: &str, p: P) -> El {
    let mut body = col().w_full().center().gap(6.).py(40.).px(16.);
    let mut message = text(description.to_owned())
        .align(rune::Align::Center)
        .wrap()
        .max_w(520.)
        .font(TextStyle::new(13., 400.).lh(19.5))
        .color(p.sub);
    if title.is_empty() {
        message = message.key(key.to_owned());
    } else {
        body = body.child(
            label(title, 13., 600., p.fg)
                .key(key.to_owned())
                .font(TextStyle::new(13., 600.).lh(19.5))
                .h(19.5),
        );
    }
    body.child(message)
}
pub(super) fn section(key: &str, title: &str, p: P) -> El {
    row()
        .w_full()
        .pt(4.)
        .gap(12.)
        .center_y()
        .child(
            label(title, 11.5, 600., p.sub)
                .key(key.to_owned())
                .font(TextStyle::new(11.5, 600.).tracking(0.115).lh(17.25)),
        )
        .child(space())
}
pub(super) fn card(content: El, p: P) -> El {
    content
        .fill(p.card)
        .radius(10.)
        .shadow(1., 3., Color::BLACK.alpha(if p.dark { 0.30 } else { 0.05 }))
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.14)
            } else {
                Color::BLACK.alpha(0.13)
            },
            ..Default::default()
        })
}
pub(super) fn table(width: f32, content: El, p: P) -> El {
    // Scroll the entire grid together so each header stays above its column.
    card(
        col().role("table").w_full().min_w(0.).child(
            row()
                .w_full()
                .min_w(0.)
                .clip_rounded(10.)
                .scroll_x()
                .child(content.w(width).min_w(width)),
        ),
        p,
    )
}
pub(super) fn table_head(labels: &[&str], widths: &[f32], p: P) -> El {
    let mut head = row()
        .role("row")
        .h(26.)
        .w_full()
        .px(12.)
        .gap(10.)
        .center_y();
    for (&name, &width) in labels.iter().zip(widths) {
        let cell = if name.is_empty() {
            el().label("Actions")
        } else {
            label(name, 11.5, 500., p.sub)
        };
        head = head.child(cell.role("columnheader").w(width));
    }
    head
}
pub(super) fn table_row(index: usize, p: P) -> El {
    let stripe = if p.dark {
        WHITE.alpha(0.028)
    } else {
        Color::BLACK.alpha(0.022)
    };
    let hair = if p.dark {
        WHITE.alpha(0.075)
    } else {
        Color::BLACK.alpha(0.07)
    };
    row()
        .role("row")
        .w_full()
        .h(30.)
        .pt(1.)
        .px(12.)
        .gap(10.)
        .center_y()
        .border_sides([1., 0., 0., 0.], hair)
        .fill(if index % 2 == 1 { stripe } else { CLEAR })
        .hover(hover_color(p))
}
pub(super) fn check_path(key: String, p: P) -> El {
    area(key, "Check path", p)
        .h(24.)
        .pt(0.5)
        .px(9.)
        .center()
        .hover_group()
        .hover(hover_color(p))
        .child(label("Check path", 11.5, 500., p.sub).group_color(p.fg))
}

fn metric(value: impl Into<String>, p: P) -> El {
    label(value, 12.5, 400., p.sub).font(TextStyle::new(12.5, 400.).features("'tnum' 1"))
}
fn tiles(report: &Value, width: f32, p: P) -> El {
    let pods = num(report, "pods");
    let ingress = num(report, "ingressIsolated");
    let egress = num(report, "egressIsolated");
    let fraction = |count| {
        if pods == 0 {
            0.
        } else {
            count as f64 / pods as f64
        }
    };
    let mut policies = "NetworkPolicies".to_string();
    let engine = val(report, "enforcer");
    if !engine.is_empty() {
        policies.push_str(" · ");
        policies.push_str(engine);
    }
    let columns = ((width + 10.) / 180.).floor().clamp(1., 4.);
    let tile_w = (width + 10.) / columns - 10.;
    let mut tiles = row().w_full().flex_wrap().gap(10.);
    for (key, value, caption, meter) in [
        ("net-total-pods", pods.to_string(), "Pods".to_owned(), None),
        (
            "net-ingress-pct",
            pct(fraction(ingress)),
            format!("Ingress isolated · {ingress} pods"),
            Some(fraction(ingress)),
        ),
        (
            "net-egress-pct",
            pct(fraction(egress)),
            format!("Egress isolated · {egress} pods"),
            Some(fraction(egress)),
        ),
        (
            "net-total-policies",
            list(report, "policies").len().to_string(),
            policies,
            None,
        ),
    ] {
        let mut tile = col()
            .w(tile_w)
            .min_h(84.)
            .py(12.)
            .px(14.)
            .gap(4.)
            .child(
                label(value, 20., 600., p.fg)
                    .key(key)
                    .font(TextStyle::new(20., 600.).features("'tnum' 1").lh(30.))
                    .h(30.),
            )
            .child(
                text(caption)
                    .key(format!("{key}-label"))
                    .w_full()
                    .wrap()
                    .font(TextStyle::new(12., 400.).lh(18.))
                    .color(p.sub),
            );
        if let Some(fraction) = meter {
            // CoverageView sets CSS width from the formatted percentage.
            let fraction = if fraction >= 0.1 {
                (fraction * 100.).round() / 100.
            } else {
                (fraction * 1000.).round() / 1000.
            };
            let fill_width = (tile_w - 28.).max(0.) * fraction.clamp(0., 1.) as f32;
            tile = tile.child(
                row()
                    .h(4.)
                    .w_full()
                    .radius(2.)
                    .clip_rounded(2.)
                    .fill(control_color(p))
                    .child(
                        el().key(format!("{key}-meter"))
                            .h(4.)
                            .w(fill_width)
                            .fill(p.green),
                    ),
            );
        }
        tiles = tiles.child(card(tile, p));
    }
    tiles
}

fn status(name: &str, p: P) -> (&'static str, Color) {
    match name {
        "isolated" => ("Isolated", p.green),
        "partial" => ("Partly isolated", p.orange),
        "open" => ("Open", p.red),
        _ => ("Unknown", p.dim),
    }
}
fn filters(f: &Panel, p: P) -> El {
    let workloads = list(&f.data, "workloads");
    let mut filters = row()
        .role("group")
        .label("Filter by isolation")
        .gap(1.)
        .padding(2.)
        .radius(7.)
        .fill(control_color(p));
    for name in ["", "open", "partial", "isolated"] {
        let (key, title) = if name.is_empty() {
            ("net-workloads".into(), format!("All {}", workloads.len()))
        } else {
            let count = workloads
                .iter()
                .filter(|w| val(w, "status") == name)
                .count();
            (
                format!("net-isolation-{name}"),
                format!("{} {count}", status(name, p).0),
            )
        };
        let active = f.network.isolation == name;
        filters = filters.child(
            choice(&key, &title, active, p)
                .h(22.)
                .radius(5.)
                .checked(active)
                .hover(CLEAR)
                .box_shadow(tab_shadow(active, p))
                .on_press(move |s: &mut Workspace| {
                    if s.panel.page == Network && s.panel.network.tab == Tab::Coverage {
                        s.panel.network.isolation = name;
                    }
                }),
        );
    }
    filters
}

fn resource(key: String, obj: &Value, font: f32, p: P) -> El {
    let name = val(obj, "name");
    let ns = val(obj, "namespace");
    let kind = val(obj, "kind");
    let mut hint = format!("View {kind}: {name}");
    if !ns.is_empty() {
        hint.push_str(&format!(" in {ns}"));
    }
    let object = obj.clone();
    area(&key, name, p)
        .role("link")
        .help(hint)
        .min_w(0.)
        .shrink()
        .h(21.)
        .hover_group()
        .hover(CLEAR)
        .press(CLEAR)
        .child(
            label(name, font, 400., p.fg)
                .key(format!("{key}-name"))
                .group_color(p.blue)
                .text_decoration(
                    rune::TextDecoration::underline(0..name.len())
                        .dotted()
                        .thickness(1.5)
                        .color(p.fg.alpha(0.20)),
                ),
        )
        .on_press(move |s: &mut Workspace| s.network_resource(&object))
}
fn object_cell(key: String, obj: &Value, all_ns: bool, kind: bool, width: f32, p: P) -> El {
    let mut cell = row().w(width).gap(4.).role("cell").center_y().clip_x();
    if kind {
        cell = cell.child(label(val(obj, "kind"), 11., 400., p.dim).pr(6.).pt(0.5));
    }
    if all_ns {
        cell = cell.child(
            mono(format!("{}/", val(obj, "namespace")), 11.5, 400., p.dim)
                .key(format!("{key}-namespace")),
        );
    }
    cell.child(resource(key, obj, 13., p))
}
fn direction(w: &Value, index: usize, ingress: bool, width: f32, p: P) -> El {
    let (key, isolated, policies) = if ingress {
        ("ingress", "ingressIsolated", "ingressPolicies")
    } else {
        ("egress", "egressIsolated", "egressPolicies")
    };
    let mut cell = row().role("cell").w(width).center_y().clip_x();
    if w[isolated] != true {
        return cell.child(label("open", 12., 400., p.dim).key(format!("net-{key}-{index}-open")));
    }
    for (j, policy) in list(w, policies).iter().enumerate() {
        if j > 0 {
            cell = cell.child(label(", ", 12.5, 400., p.sub));
        }
        cell = cell.child(resource(format!("net-{key}-{index}-{j}"), policy, 12.5, p));
    }
    cell
}

fn workload_table(f: &Panel, width: f32, p: P) -> El {
    // Network.css uses two fractional tracks in addition to the name. Preserve
    // the minimum widths and redistribute when the name reaches its minimum.
    let width = width.max(816.);
    let flexible = width - 24. - 5. * 10. - 56. - 130. - 96.;
    let first = (flexible * 2. / 4.8).max(220.);
    let dir = (flexible - first) * 0.5;
    let widths = [first, 56., 130., dir, dir, 96.];
    let mut rows = col().w_full().child(table_head(
        &["Workload", "Pods", "Status", "Ingress", "Egress", ""],
        &widths,
        p,
    ));
    let active = f.network.isolation;
    let all_ns = val(&f.data, "namespace").is_empty();
    let mut visible = 0;
    for (index, w) in list(&f.data, "workloads").iter().enumerate() {
        let state = val(w, "status");
        if !active.is_empty() && active != state {
            continue;
        }
        let obj = &w["workload"];
        let source = obj.clone();
        let (caption, color) = status(state, p);
        rows = rows.child(
            table_row(visible, p)
                .key(format!("net-workload-row-{index}"))
                .child(object_cell(
                    format!("net-entry-{index}"),
                    obj,
                    all_ns,
                    true,
                    first,
                    p,
                ))
                .child(metric(num(w, "pods").to_string(), p).w(56.).role("cell"))
                .child(
                    row()
                        .role("cell")
                        .w(130.)
                        .center_y()
                        .gap(3.5)
                        .child(dot(7., color))
                        .child(
                            label(caption, 12.5, 400., p.sub).key(format!("net-status-{index}")),
                        ),
                )
                .child(direction(w, index, true, dir, p))
                .child(direction(w, index, false, dir, p))
                .child(
                    row().role("cell").w(96.).child(
                        check_path(format!("net-check-from-{index}"), p)
                            .on_press(move |s: &mut Workspace| s.network_check_from(&source)),
                    ),
                ),
        );
        visible += 1;
    }
    if visible == 0 {
        empty("net-empty", "", "No workloads match.", p)
    } else {
        table(width, rows, p).key("net-workload-table")
    }
}

fn policy_table(report: &Value, width: f32, p: P) -> El {
    let policies = list(report, "policies");
    if policies.is_empty() {
        return empty(
            "net-policies-empty",
            "No NetworkPolicies",
            "Every pod here accepts traffic from anywhere and can connect anywhere. A default-deny policy is the usual first step.",
            p,
        );
    }
    let width = width.max(730.);
    let flexible = width - 24. - 4. * 10. - 56. - 120. - 110.;
    let first = (flexible * 2. / 3.4).max(240.);
    let selector_width = flexible - first;
    let widths = [first, selector_width, 56., 120., 110.];
    let all_ns = val(report, "namespace").is_empty();
    let mut rows = col().w_full().child(table_head(
        &["Policy", "Selects", "Pods", "Types", "Rules"],
        &widths,
        p,
    ));
    for (index, policy) in policies.iter().enumerate() {
        let obj = &policy["policy"];
        let mut name = object_cell(format!("net-policy-{index}"), obj, all_ns, false, first, p);
        for (flag, dir) in [
            ("defaultDenyIngress", "ingress"),
            ("defaultDenyEgress", "egress"),
        ] {
            if policy[flag] == true {
                name = name.child(
                    row().pl(4.).child(
                        row()
                            .px(6.)
                            .h(16.)
                            .center_y()
                            .radius(5.)
                            .fill(p.red.alpha(if p.dark { 0.16 } else { 0.12 }))
                            .child(
                                label(
                                    format!("default-deny {dir}"),
                                    10.,
                                    500.,
                                    if p.dark { p.red } else { rgb(0xd70015) },
                                )
                                .key(format!("net-deny-{dir}-{index}")),
                            ),
                    ),
                );
            }
        }
        let selector = val(policy, "selector");
        let kinds = list(policy, "policyTypes")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let rules = format!(
            "{} in · {} out",
            num(policy, "ingressRules"),
            num(policy, "egressRules")
        );
        // Keep the native rule summary one click away, separate from the
        // policy name link that opens the real resource in the inspector.
        let detail = obj.clone();
        rows = rows.child(
            table_row(index, p)
                .key(format!("net-policy-row-{index}"))
                .child(name)
                .child(
                    mono(selector, 11., 400., p.sub)
                        .role("cell")
                        .w(selector_width)
                        .key(format!("net-selector-{index}"))
                        .help(selector.to_owned()),
                )
                .child(
                    metric(num(policy, "selectedPods").to_string(), p)
                        .role("cell")
                        .w(56.),
                )
                .child(label(kinds, 12.5, 400., p.sub).role("cell").w(120.))
                .child(
                    row().role("cell").w(110.).child(
                        area(format!("net-policy-detail-{index}"), "View policy rules", p)
                            .h(24.)
                            .hover(CLEAR)
                            .hover_group()
                            .child(
                                metric(rules, p)
                                    .key(format!("net-rules-{index}"))
                                    .group_color(p.blue),
                            )
                            .on_press(move |s: &mut Workspace| s.network_detail(&detail)),
                    ),
                ),
        );
    }
    table(width, rows, p).key("net-policy-table")
}

fn policy_detail(v: &Value, p: P, width: f32) -> El {
    let mut body = col()
        .w_full()
        .gap(8.)
        .child(
            button("net-policy-back", "Back to policies", p)
                .on_press(|s: &mut Workspace| s.panel.network.policy = None),
        )
        .child(label(title(&v["policy"]), 14., 600., p.fg))
        .child(text_line(format!("Selector  {}", val(v, "selector")), p));
    for (i, w) in list(v, "selectedWorkloads").iter().enumerate() {
        body = body.child(object_cell(
            format!("net-selected-{i}"),
            w,
            true,
            true,
            width,
            p,
        ));
    }
    for direction in ["ingress", "egress"] {
        for rule in list(v, direction) {
            let names = |field| {
                list(rule, field)
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            body = body.child(text_line(
                format!(
                    "{direction}  {} · {} · {} matches",
                    names("peers"),
                    names("ports"),
                    num(rule, "matches")
                ),
                p,
            ));
        }
    }
    scroll(warnings(body, v, p))
}

pub(super) fn render(f: &Panel, p: P, width: f32) -> El {
    if let Some(policy) = &f.network.policy {
        return policy_detail(policy, p, width);
    }
    let report = &f.data;
    let mut body = col().w_full().gap(12.);
    for (i, message) in list(report, "warnings")
        .iter()
        .filter_map(Value::as_str)
        .enumerate()
    {
        body = body.child(banner(message, p).key(format!("net-warning-{i}")));
    }
    body = body
        .child(tiles(report, width, p))
        .child(section("net-workload-heading", "Workloads", p).child(filters(f, p)))
        .child(workload_table(f, width, p))
        .child(section("net-policies", "Policies", p))
        .child(policy_table(report, width, p));
    scroll(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle};
    use rune::{Env, Runtime};
    use serde_json::json;

    type Rt = Runtime<Workspace>;
    fn report(compact: bool) -> Rt {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", !compact);
        assert!(s.demo && s.desk.tx.is_none());
        s.open_panel(Page::Network);
        let mut rt = Runtime::new(
            s,
            crate::view::render,
            if compact { (900., 560.) } else { (1440., 900.) },
            Env::new(!compact, 1.),
        );
        rt.frame(0.);
        settle(&mut rt);
        click(&mut rt, "net-coverage");
        assert_eq!(rt.state.panel.network.tab, Tab::Coverage);
        rt
    }
    fn text_at(rt: &Rt, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
            .unwrap_or_else(|| panic!("missing {key}"))
    }

    #[test]
    fn percentages_match_network_utils() {
        for (r, expected) in [
            (-0.1, "0%"),
            (0., "0%"),
            (0.0007, "<0.1%"),
            (0.001, "0.1%"),
            (0.0125, "1.3%"),
            (0.0175, "1.8%"),
            (0.099, "9.9%"),
            (0.1, "10%"),
            (0.125, "13%"),
            (1. / 3., "33%"),
            (1., "100%"),
        ] {
            assert_eq!(pct(r), expected);
        }
    }

    #[test]
    fn isolation_keeps_policy_links_and_original_row_identity() {
        for compact in [true, false] {
            let mut rt = report(compact);
            for (key, expected) in [
                ("net-total-pods", "3"),
                ("net-ingress-pct", "100%"),
                ("net-egress-pct", "0%"),
                ("net-total-policies", "1"),
                ("net-entry-0-name", "checkout"),
                ("net-status-0", "Partly isolated"),
                ("net-ingress-0-0-name", "allow-checkout"),
                ("net-egress-0-open", "open"),
                ("net-policy-0-name", "allow-checkout"),
                ("net-selector-0", "app=checkout"),
                ("net-rules-0", "1 in · 0 out"),
            ] {
                assert_eq!(text_at(&rt, key), expected, "{key}");
            }
            assert!(
                rt.find("net-workload-table").is_some() && rt.find("net-policy-table").is_some()
            );
            click(&mut rt, "net-isolation-open");
            assert_eq!(text_at(&rt, "net-empty"), "No workloads match.");
            assert!(rt.find("net-entry-0").is_none());
            assert!(rt.find("net-policy-0").is_some());
            // A filtered-out first row must not rebind the UI key for the second object.
            rt.update(|s, _| {
                let data = &mut s.panel.data;
                data["namespace"] = json!("shop");
                data["workloads"].as_array_mut().unwrap().push(json!({
                    "workload":{"kind":"Deployment","namespace":"shop","name":"worker"},
                    "status":"open","pods":1,"ingressIsolated":false,"egressIsolated":false
                }));
                data["policies"][0]["defaultDenyIngress"] = json!(true);
                data["policies"][0]["defaultDenyEgress"] = json!(true);
            });
            settle(&mut rt);
            assert_eq!(text_at(&rt, "net-entry-1-name"), "worker");
            assert!(rt.find("net-entry-1-namespace").is_none());
            assert_eq!(text_at(&rt, "net-deny-ingress-0"), "default-deny ingress");
            assert_eq!(text_at(&rt, "net-deny-egress-0"), "default-deny egress");
            click(&mut rt, "net-isolation-partial");
            assert!(rt.find("net-entry-1").is_none() && rt.find("net-entry-0").is_some());
            click(&mut rt, "net-isolation-isolated");
            assert!(rt.find("net-policy-0").is_some() && rt.find("net-empty").is_some());
            click(&mut rt, "net-workloads");
            assert!(rt.find("net-entry-1").is_some() && rt.find("net-entry-0").is_some());
            assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
        }
    }

    #[test]
    fn empty_coverage_preserves_tiles_and_notices() {
        let mut rt = report(false);
        rt.update(|s, _| {
            s.panel.data = json!({
                "pods":0,"ingressIsolated":0,"egressIsolated":0,
                "policies":[],"workloads":[],"enforcer":"Lab",
                "warnings":["Scope limited.","Sample only."]
            })
        });
        settle(&mut rt);
        assert!(rt.find("net-warning-0").is_some() && rt.find("net-warning-1").is_some());
        assert_eq!(
            text_at(&rt, "net-total-policies-label"),
            "NetworkPolicies · Lab"
        );
        assert_eq!(text_at(&rt, "net-ingress-pct"), "0%");
        assert_eq!(text_at(&rt, "net-egress-pct"), "0%");
        assert_eq!(text_at(&rt, "net-empty"), "No workloads match.");
        assert_eq!(text_at(&rt, "net-policies-empty"), "No NetworkPolicies");
        assert!(rt.find("net-workload-table").is_none() && rt.find("net-policy-table").is_none());
        assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
    }

    #[test]
    fn coverage_links_open_scoped_inspector_resources() {
        for (key, kind, name) in [
            ("net-entry-0", "Deployment", "checkout"),
            ("net-ingress-0-0", "NetworkPolicy", "allow-checkout"),
            ("net-egress-0-0", "NetworkPolicy", "limit-dns"),
            ("net-policy-0", "NetworkPolicy", "allow-checkout"),
        ] {
            let mut rt = report(false);
            rt.update(|s,_| {
                let w=&mut s.panel.data["workloads"][0];
                w["egressIsolated"]=json!(true);
                w["egressPolicies"]=json!([{"kind":"NetworkPolicy","namespace":"shop","name":"limit-dns","apiVersion":"networking.k8s.io/v1"}]);
                w["status"]=json!("isolated");
            });
            settle(&mut rt);
            click(&mut rt, "net-isolation-isolated");
            assert_eq!(text_at(&rt, "net-status-0"), "Isolated");
            click(&mut rt, key);
            let state = &rt.state;
            assert_eq!(state.panel.page, Page::Closed, "{key}");
            let obj = state.grid.inspection.active.as_ref().unwrap();
            assert_eq!(
                (obj.kind.as_str(), obj.namespace.as_str(), obj.name.as_str()),
                (kind, "shop", name)
            );
            assert!(state.demo && state.desk.tx.is_none() && state.panel.pending.is_none());
        }
    }

    #[test]
    fn check_from_coverage_only_prefills_a_source() {
        let mut rt = report(false);
        click(&mut rt, "net-policy-detail-0");
        assert!(rt.find("net-policy-back").is_some());
        click(&mut rt, "net-policy-back");
        click(&mut rt, "net-check-from-0");
        let s = &rt.state;
        let n = &s.panel.network;
        assert_eq!(n.tab, Tab::Path);
        assert_eq!(
            n.source,
            json!({"kind":"Deployment","namespace":"shop","name":"checkout"})
        );
        assert!(n.dest.is_null() && n.port.text.is_empty() && n.result.is_null());
        assert!(n.review.is_none() && n.probe.is_null() && s.panel.pending.is_none());
        assert!(s.demo && s.desk.tx.is_none());
    }
}
