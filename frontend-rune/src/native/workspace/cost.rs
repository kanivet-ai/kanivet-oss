//! Cost and evidence views share reusable controls, never cached cluster data.
use super::*;
use actions::cost_state::{Sheet, State, identity};
use std::collections::{BTreeMap, BTreeSet};

#[path = "cost_evidence.rs"]
mod evidence;
#[path = "cost_finops.rs"]
mod finops;
#[path = "cost_sizing.rs"]
mod sizing;
#[cfg(test)]
#[path = "cost_tests.rs"]
mod tests;

const MIB: f64 = 1048576.;
const GIB: f64 = 1024. * MIB;
fn number(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or_default()
}
fn money(cost: f64) -> String {
    let n = cost.abs();
    let prefix = if cost < 0. { "−" } else { "" };
    let text = if n >= 1000. {
        let mut s = format!("{:.0}", n.round());
        for pos in (1..s.len()).rev().skip(2).step_by(3) {
            s.insert(pos, ',')
        }
        s
    } else if n >= 1. {
        format!("{n:.2}")
    } else if n == 0. {
        "0".into()
    } else if n >= 0.01 {
        format!("{n:.3}")
    } else {
        format!("{n:.4}")
    };
    format!("{prefix}${text}")
}
fn quantity(key: &str, n: f64) -> String {
    if n <= 0. {
        return "—".into();
    }
    if key == "cpu" {
        if n >= 1. {
            let v = (n * 100.).round() / 100.;
            return format!("{v} core{}", if v == 1. { "" } else { "s" });
        }
        let m = n * 1000.;
        if m < 10. {
            format!("{m:.1}m")
        } else {
            format!("{}m", m.round())
        }
    } else if n >= 10. * GIB {
        format!("{:.1}Gi", n / GIB)
    } else if n >= GIB {
        format!("{}Gi", (n / GIB * 100.).round() / 100.)
    } else if n >= MIB {
        format!("{}Mi", (n / MIB).round())
    } else {
        format!("{}Ki", (n / 1024.).round())
    }
}
fn note(body: impl Into<String>, color: Color) -> El {
    text(body.into())
        .wrap()
        .w_full()
        .font(TextStyle::new(12., 400.).lh(17.))
        .color(color)
}
fn controls(buttons: El) -> El {
    row().w_full().h(31.).scroll_x().child(buttons)
}
fn strip() -> El {
    row().h(30.).gap(5.).center_y()
}
fn toggle(key: &str, title: &str, active: bool, p: P) -> El {
    area(key, title, p)
        .h(27.)
        .px(8.)
        .radius(6.)
        .fill(if active { p.blue.alpha(0.19) } else { p.ctrl })
        .child(label(title, 12., 500., if active { p.blue } else { p.fg }))
}
fn block(p: P) -> El {
    col()
        .w_full()
        .padding(11.)
        .gap(7.)
        .fill(p.card)
        .border(1., p.line)
        .radius(9.)
}
fn badge(title: &str, ink: Color) -> El {
    row()
        .h(20.)
        .px(6.)
        .radius(5.)
        .center()
        .fill(ink.alpha(0.12))
        .child(label(title, 11., 550., ink))
}
fn meter(score: f64, ink: Color, p: P) -> El {
    let fraction = score.clamp(0., 100.) as f32;
    row()
        .h(5.)
        .radius(3.)
        .w_full()
        .fill(p.ctrl)
        .child(el().w(0.).grow(fraction).h_full().radius(3.).fill(ink))
        .child(el().w(0.).grow(100. - fraction))
}
fn scroll(content: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content)
}
fn title(name: &str, value: String, ink: Color, p: P) -> El {
    col()
        .min_w(0.)
        .w(0.)
        .grow(1.)
        .gap(3.)
        .child(label(name, 11.5, 500., p.sub))
        .child(label(&value, 16., 600., ink).help(value))
}
fn reference(v: &Value, key: &str, p: P) -> Option<El> {
    if !val(v, "vclusterNamespace").is_empty() {
        return None;
    }
    let (kind, name, ns) = if !val(v, "nodeName").is_empty() && val(v, "podName").is_empty() {
        ("Node", val(v, "nodeName"), "")
    } else if !val(v, "podName").is_empty() {
        ("Pod", val(v, "podName"), val(v, "namespace"))
    } else {
        (val(v, "kind"), val(v, "name"), val(v, "namespace"))
    };
    let mut link = inspection::Link::core(kind, name, ns);
    match kind {
        "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" => link.api = "apps/v1".into(),
        "Job" | "CronJob" => link.api = "batch/v1".into(),
        "Node" | "Pod" => (),
        _ => return None,
    }
    if !link.valid() || (kind != "Node" && ns.is_empty()) {
        return None;
    }
    Some(
        button(key, &format!("Open {kind}"), p).on_press(move |s: &mut Workspace| {
            if s.panel.cluster == s.desk.current().cluster {
                s.panel = Panel::default();
                s.follow_link(link.clone(), false)
            }
        }),
    )
}
fn filter_bar(f: &Panel, p: P) -> El {
    let mut b = bar().child(el().grow(1.).min_w(0.).child(searchbar(f, p)));
    let count = f.cost.values.values().map(BTreeSet::len).sum::<usize>()
        + f.cost.bounds.iter().filter(|x| !x.text.is_empty()).count()
        + usize::from(f.cost.savings > 0)
        + usize::from(f.cost.dismissed);
    if f.page == FinOps {
        b = b.child(
            toggle(
                "cost-filters",
                &if count > 0 {
                    format!("Filters ({count})")
                } else {
                    "Filters".into()
                },
                f.cost.filters_open,
                p,
            )
            .on_press(|s: &mut Workspace| {
                s.panel.cost.filters_open = !s.panel.cost.filters_open;
                s.panel.cost.facet = "";
            }),
        )
    }
    if count > 0 || !f.filter.text.is_empty() {
        b = b.child(
            button("cost-clear", "Clear all", p).on_press(|s: &mut Workspace| {
                s.panel.filter = TextEdit::default();
                s.panel.cost.reset();
            }),
        );
    }
    let hint = if f.page == FinOps {
        "How costs work"
    } else {
        "Methodology"
    };
    b.child(button("cost-help", hint, p).on_press(|s: &mut Workspace| s.panel.cost.help = true))
}
fn facet_button(f: &Panel, key: &'static str, name: &str, p: P) -> El {
    let n = f.cost.values.get(key).map_or(0, BTreeSet::len);
    let active = f.cost.facet == key;
    let title = if n > 0 {
        format!("{name} ({n}) ⌄")
    } else {
        format!("{name} ⌄")
    };
    toggle(&format!("cost-facet-{key}"), &title, active || n > 0, p).on_press(
        move |s: &mut Workspace| {
            s.tour.dismiss_target();
            s.panel.cost.facet = if active { "" } else { key };
            s.panel.cost.facet_search = TextEdit::default();
        },
    )
}
fn facet(f: &Panel, values: impl Iterator<Item = String>, p: P) -> El {
    let field_name = f.cost.facet;
    let mut counts = BTreeMap::<String, usize>::new();
    for x in values.filter(|s| !s.is_empty()) {
        *counts.entry(x).or_default() += 1;
    }
    let mut items: Vec<_> = counts.into_iter().collect();
    items.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| a.cmp(b)));
    let mut body = block(p).key("cost-facet-menu").child(
        bar()
            .child(
                field(
                    &f.cost.facet_search,
                    "cost-facet-search",
                    "Filter values",
                    p,
                    28.,
                )
                .grow(1.)
                .on_edit(|s: &mut Workspace| &mut s.panel.cost.facet_search),
            )
            .child(
                button("cost-facet-clear", "Clear", p).on_press(move |s: &mut Workspace| {
                    s.panel.cost.values.remove(field_name);
                }),
            )
            .child(
                button("cost-facet-close", "Done", p).on_press(|s: &mut Workspace| {
                    s.panel.cost_dismiss();
                }),
            ),
    );
    let q = f.cost.facet_search.text.trim().to_lowercase();
    let mut matches = 0;
    for (key, n) in items {
        if !key.to_lowercase().contains(&q) {
            continue;
        }
        let active = f.cost.has(field_name, &key);
        let id = format!("cost-choice-{field_name}-{key}");
        body = body.child(
            area(id, &key, p)
                .w_full()
                .h(25.)
                .gap(7.)
                .px(7.)
                .child(label(
                    if active { "☑" } else { "☐" },
                    14.,
                    500.,
                    if active { p.blue } else { p.sub },
                ))
                .child(label(&key, 12., 500., p.fg).grow(1.))
                .child(label(n.to_string(), 11., 500., p.sub))
                .on_press(move |s: &mut Workspace| s.panel.cost.toggle(field_name, key.clone())),
        );
        matches += 1;
    }
    if matches == 0 {
        body = body.child(label("No matches", 12., 400., p.sub))
    }
    body
}
fn toggle_set(set: &mut BTreeSet<String>, value: &str) {
    if !set.remove(value) {
        set.insert(value.to_owned());
    }
}
fn loading(f: &Panel, p: P) -> El {
    let mut skeleton = col()
        .key("cost-loading")
        .w_full()
        .gap(10.)
        .padding(10.)
        .child(label(
            if f.page == FinOps {
                "Loading cost data…"
            } else {
                "Analysing usage history"
            },
            15.,
            600.,
            p.fg,
        ));
    for n in 0..6 {
        let mut cards = row().w_full().gap(9.);
        for _ in 0..if n == 0 { 3 } else { 1 } {
            cards = cards.child(
                el().grow(1.)
                    .h(if n == 0 { 92. } else { 32. })
                    .radius(7.)
                    .fill(p.ctrl),
            );
        }
        skeleton = skeleton.child(cards)
    }
    scroll(skeleton)
}

pub(super) fn render(f: &Panel, p: P) -> El {
    if f.cost.help {
        return scroll(
            block(p)
                .key("cost-help-sheet")
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(label(
                            if f.page == FinOps {
                                "How costs work"
                            } else {
                                "How recommendations are made"
                            },
                            16.,
                            600.,
                            p.fg,
                        ))
                        .child(space())
                        .child(
                            button("cost-help-close", "Done", p)
                                .on_press(|s: &mut Workspace| s.panel.cost.help = false),
                        ),
                )
                .child(if f.page == FinOps {
                    finops::explainer(p)
                } else {
                    sizing::methodology(f, p)
                }),
        );
    }
    if let Some(sheet) = &f.cost.evidence {
        return evidence::render(f, sheet, p);
    }
    if f.data.is_null() {
        if f.pending.is_some() {
            return loading(f, p);
        }
        return fill()
            .center()
            .child(
                button("cost-retry", "Try again", p).on_press(|s: &mut Workspace| {
                    s.tour.dismiss_target();
                    s.load_cost(true)
                }),
            );
    }
    let mut body = col().w_full().gap(7.);
    if f.pending.is_some() {
        body = body.child(label("Refreshing…", 11., 500., p.sub))
    }
    if f.page == FinOps {
        scroll(finops::dashboard(body, f, p))
    } else {
        scroll(sizing::dashboard(body, f, p))
    }
}
