//! Spotlight an existing Rune control and keep the modal card within the window.
use super::*;
use crate::feature_tour::{Report, Step, report};
type Rect = [f32; 4];

fn place(target: Option<Rect>, w: f32, h: f32, cw: f32, ch: f32) -> (f32, f32) {
    let cx = ((w - cw) / 2.).max(16.);
    let cy = ((h - ch) / 2.).max(16.);
    let Some([x, y, a, b]) = target else {
        return (cx, cy);
    };
    let left = (x + (a - cw) / 2.).clamp(16., (w - cw - 16.).max(16.));
    let top = (y + (b - ch) / 2.).clamp(16., (h - ch - 16.).max(16.));
    if x + a + 14. + cw + 16. <= w {
        (x + a + 14., top)
    } else if y + b + 14. + ch + 16. <= h {
        (left, y + b + 14.)
    } else if x - 14. - cw >= 16. {
        (x - 14. - cw, top)
    } else if y - 14. - ch >= 16. {
        (left, y - 14. - ch)
    } else {
        (cx, cy)
    }
}

fn copy(step: Step, r: Report) -> (&'static str, &'static str, &'static str) {
    match step {
        Step::Welcome => (
            "New: Rightsizing",
            "See which workloads ask for too much or too little CPU and memory, and what fixing it is worth, with the evidence behind every number.",
            "",
        ),
        Step::Sidebar => (
            "Every cluster has it",
            "Rightsizing sits in each cluster’s sidebar, next to FinOps.",
            "Rightsizing",
        ),
        Step::Report => match r {
            Report::Setup => (
                "First, connect your metrics",
                "Recommendations come from at least 3 days of CPU and memory history in Prometheus, Thanos, VictoriaMetrics or Mimir. Kanivet couldn’t find usable history in this cluster. The card shows what it found. Open Metrics settings to connect a source.",
                "sizing-unavailable",
            ),
            Report::Error => (
                "Rightsizing can’t read this cluster yet",
                "The message says what went wrong, often expired credentials or a metrics store that didn’t answer. Once it’s fixed, Retry brings the recommendations in.",
                "sizing-unavailable",
            ),
            Report::Computing => (
                "Your first report is on its way",
                "Kanivet is reading up to two weeks of usage history. On a large cluster the first run takes a minute or two. After that, refreshes only fetch the latest day. When it’s done, this view shows what you could save, what’s at risk, and the evidence for every workload.",
                "sizing-progress",
            ),
            Report::Loading => (
                "Rightsizing is still loading",
                "Kanivet is checking which metrics this cluster has. It will show what you could save, what’s at risk and the evidence for every workload, or what to connect if it finds no usage history.",
                "cost-loading",
            ),
            Report::Ready => (
                "Start with the big picture",
                "See what you could save, which workloads risk running out of memory or being throttled, and how the estimates hold up against observed usage.",
                "sizing-stats",
            ),
        },
        Step::Filters => (
            "Find what needs doing",
            "Filter by what to fix, or find your own workloads by namespace, release or team. Press / to search.",
            "sizing-filters",
        ),
        Step::Profile => (
            "Choose your headroom",
            "Balanced suits most services. Conservative leaves more room for critical ones. Aggressive trims harder.",
            "sizing-profile",
        ),
        Step::Workload => (
            "Open any workload",
            "See a typical day of CPU usage, the trade-off behind each request and the evidence for changing your Helm, GitOps or Kubernetes configuration.",
            "sizing-first-row",
        ),
    }
}

fn shade(x: f32, y: f32, w: f32, h: f32) -> El {
    el().absolute(x, y)
        .size(w.max(0.), h.max(0.))
        .fill(rgb(0x000000).alpha(0.62))
        .on_background_press(|_: &mut Workspace| {})
}
fn wrap(body: &str, size: f32, color: Color) -> El {
    text(body.to_owned())
        .w_full()
        .wrap()
        .font(TextStyle::new(size, 400.).lh(size * 1.5))
        .color(color)
}

pub(super) fn overlay(s: &Workspace, cx: &mut Cx<Workspace>, p: P) -> Option<El> {
    let t = &s.tour;
    if t.seen
        || (s.demo && t.step.is_none())
        || !s.desk.ready
        || s.desk.current().cluster.is_empty()
        || !cx.window_focused()
        || s.desk.picker.is_some()
        || s.commands.is_some()
        || s.shortcuts_open
        || s.mcp.open
        || s.menu.is_some()
        || s.notice.is_some()
        || s.panel.confirm.is_some()
        || !matches!(s.panel.page, Page::Closed | Page::Rightsizing)
        || s.panel.cost.help
        || s.panel.cost.evidence.is_some()
        || cx.window_layout("context-alert").is_some()
        || (t.step.is_none() && cx.window_layout("Rightsizing").is_none())
    {
        return None;
    }
    let mut layer = el()
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .key("tour-layer")
        .on_mount(|s: &mut Workspace, tx| s.tour.ready_since = Some(tx.clock()))
        .on_unmount(|s: &mut Workspace, _| {
            s.tour.ready_since = None;
            if s.tour.step.is_some() {
                s.tour.paused = true;
            }
        });
    let Some(step) = t.step else {
        return Some(layer);
    };
    if t.paused {
        return Some(layer);
    }
    let (w, h) = cx.window_size();
    let r = report(&s.panel);
    let opening = t.opening.is_some();
    let (title, description, mut key) = if opening {
        (
            "Opening Rightsizing…",
            "Checking which metrics this cluster has.",
            "",
        )
    } else {
        copy(step, r)
    };
    if key == "sizing-unavailable" && cx.window_layout(key).is_none() {
        key = "cost-retry";
    }
    let has_row = cx.window_layout("sizing-first-row").is_some();
    let target = if key.is_empty() {
        None
    } else {
        cx.window_layout(key)
    };
    let target = target.and_then(|[x, y, a, b]| {
        let left = (x - 6.).max(0.);
        let top = (y - 6.).max(0.);
        let width = (x + a + 6.).min(w) - left;
        let height = (y + b + 6.).min(h) - top;
        (width > 0. && height > 0.).then_some([left, top, width, height])
    });
    if let Some([x, y, a, b]) = target {
        layer = layer
            .child(shade(0., 0., w, y))
            .child(shade(0., y + b, w, h - y - b))
            .child(shade(0., y, x, b))
            .child(shade(x + a, y, w - x - a, b))
            .child(
                el().key("tour-spot")
                    .absolute(x, y)
                    .size(a, b)
                    .radius(10.)
                    .border(2., p.blue),
            );
    } else {
        layer = layer.child(shade(0., 0., w, h));
    }
    let first = step == Step::Welcome;
    let last = step == Step::Workload
        || (step == Step::Report && r != Report::Ready)
        || (step == Step::Profile && !has_row);
    let back = t.history.len() > 1;
    let second = if first {
        "Not now"
    } else if back {
        "Back"
    } else {
        "Skip"
    };
    let main = if first {
        "Show me around"
    } else if last {
        "Done"
    } else {
        "Next"
    };
    let cw = if first { 380. } else { 340. };
    let card_id = format!("tour-{step:?}-{r:?}-{opening}");
    let ch = cx.window_layout(&card_id).map_or(198., |a| a[3]);
    let (x, y) = place(target, w, h, cw, ch);
    let mut card = col()
        .key(card_id)
        .role("dialog")
        .label(title)
        .absolute(x, y)
        .w(cw)
        .padding(16.)
        .gap(7.)
        .fill(p.card)
        .border(1., p.line)
        .radius(12.)
        .on_mount_any(move |tx| {
            if !key.is_empty() {
                tx.scroll_into_view(key);
            }
            tx.focus(if opening { "tour-close" } else { "tour-next" }, true);
        })
        .on_key_preview(
            move |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                match e.key {
                    Key::Escape => s.tour.finish(),
                    Key::Left => s.tour_previous(),
                    Key::Right => s.tour_next(tx, has_row),
                    Key::Tab => {
                        let dest = match (tx.focused(), e.mods.shift) {
                            (Some("tour-close"), false) | (Some("tour-next"), true) => "tour-back",
                            (Some("tour-back"), false) | (Some("tour-close"), true) if !opening => {
                                "tour-next"
                            }
                            _ => "tour-close",
                        };
                        tx.focus(dest, true);
                    }
                    _ => return false,
                }
                true
            },
        );
    if !first {
        card = card.child(label(format!("Step {}", t.history.len()), 11., 500., p.dim));
    }
    card = card
        .child(
            row()
                .w_full()
                .center_y()
                .gap(4.)
                .child(
                    text(title)
                        .w(0.)
                        .grow(1.)
                        .wrap()
                        .font(TextStyle::new(if first { 17. } else { 15. }, 600.))
                        .color(p.fg),
                )
                .child(
                    area("tour-close", "Close the tour", p)
                        .size(23., 23.)
                        .center()
                        .child(pic(&i::X, 14., p.sub))
                        .on_press(|s: &mut Workspace| s.tour.finish()),
                ),
        )
        .child(
            wrap(description, 13., p.sub)
                .role("status")
                .label(description),
        );
    if first {
        card = card.child(wrap(
            "Recommendations only. Kanivet never changes your cluster.",
            12.,
            p.dim,
        ));
    }
    let buttons = row()
        .w_full()
        .h(32.)
        .center_y()
        .child(
            area("tour-back", second, p)
                .h(30.)
                .px(5.)
                .child(label(second, 12.5, 500., p.sub))
                .on_press(move |s: &mut Workspace| {
                    if back {
                        s.tour_previous()
                    } else {
                        s.tour.finish()
                    }
                }),
        )
        .child(space())
        .child(
            area("tour-next", main, p)
                .h(30.)
                .px(12.)
                .fill(p.blue)
                .radius(7.)
                .disabled(opening)
                .child(label(main, 12.5, 600., WHITE))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| s.tour_next(tx, has_row)),
        );
    Some(layer.child(card.child(buttons)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        feature_tour::Tour,
        tests::{click, settle, setup},
    };
    use serde_json::json;
    #[test]
    fn tour_timing_placement_and_report_branches() {
        let mut t = Tour::default();
        t.ready_since = Some(0.);
        assert!(!t.ready(1.49, "lab"));
        assert!(t.ready(1.5, "lab"));
        t.finish();
        assert!(!t.ready(8., "lab"));
        let mut f = actions::Panel::default();
        assert_eq!(report(&f), Report::Loading);
        for (status, branch) in [
            ("no-history-source", Report::Setup),
            ("needs-tenant", Report::Setup),
            ("no-container-data", Report::Setup),
            ("error", Report::Error),
            ("computing", Report::Computing),
            ("ready", Report::Ready),
        ] {
            f.data = json!({"data":{"status":status}});
            assert_eq!(report(&f), branch);
        }
        assert_eq!(place(None, 900., 560., 340., 180.), (280., 190.));
        assert_eq!(
            place(Some([0., 400., 150., 25.]), 900., 560., 340., 180.),
            (164., 322.5)
        );
    }
    fn press(rt: &mut rune::Runtime<Workspace>, id: &str) {
        rt.settle_all();
        rt.frame(1. / 60.);
        let (x, y) = rt
            .find(id)
            .unwrap_or_else(|| panic!("missing {id} at {:?}", rt.state.tour.step));
        let hit = rt
            .element_at_with(x, y, rune::Pick::new().interactive(true))
            .and_then(|n| n.key.as_deref().map(str::to_owned));
        assert_eq!(
            hit.as_deref(),
            Some(id),
            "at {x} {y} step {:?} next {:?}",
            rt.state.tour.step,
            rt.find("tour-next")
        );
        click(rt, id);
    }
    #[test]
    fn tour_keyboard_history_and_workload() {
        let mut rt = setup("pods");
        rt.window_focus(true);
        assert!(rt.state.demo && rt.state.desk.tx.is_none() && rt.find("tour-next").is_none());
        rt.update(|s, _| {
            s.desk.ready = true;
            s.tour.start(&s.desk.current().cluster)
        });
        settle(&mut rt);
        press(&mut rt, "tour-next");
        assert_eq!(rt.state.tour.step, Some(Step::Sidebar));
        rt.key(rune::KeyEvent::from(Key::Right));
        settle(&mut rt);
        assert_eq!(rt.state.panel.page, Page::Rightsizing);
        rt.update(|s, tx| {
            s.poll_tour(tx.clock() + 1., tx);
        });
        settle(&mut rt);
        assert_eq!(rt.state.tour.step, Some(Step::Report));
        press(&mut rt, "tour-next");
        assert_eq!(rt.state.tour.step, Some(Step::Filters));
        press(&mut rt, "tour-back");
        assert_eq!(rt.state.tour.step, Some(Step::Report));
        for expected in [Step::Filters, Step::Profile, Step::Workload] {
            press(&mut rt, "tour-next");
            assert_eq!(rt.state.tour.step, Some(expected));
        }
        press(&mut rt, "report-row-0");
        assert!(rt.state.tour.seen && rt.state.panel.cost.evidence.is_some());
    }
    #[test]
    fn tour_skipping_pause_and_timeout() {
        let mut rt = setup("pods");
        rt.window_focus(true);
        rt.update(|s, _| {
            s.desk.ready = true;
            s.tour.start(&s.desk.current().cluster)
        });
        settle(&mut rt);
        rt.update(|s, _| s.shortcuts_open = true);
        settle(&mut rt);
        assert!(rt.find("tour-next").is_none());
        rt.update(|s, _| s.shortcuts_open = false);
        settle(&mut rt);
        rt.update(|s, tx| {
            s.poll_tour(tx.clock() + 1., tx);
        });
        settle(&mut rt);
        press(&mut rt, "tour-back");
        assert!(rt.state.tour.seen);
        rt.update(|s, tx| {
            s.tour = Tour::default();
            s.tour.start(&s.desk.current().cluster);
            s.tour.ready_since = Some(0.);
            s.tour.forward(Step::Sidebar);
            s.tour_next(tx, false);
            s.panel.data = serde_json::Value::Null;
            assert!(!s.poll_tour(tx.clock() + 19., tx));
            assert!(s.poll_tour(tx.clock() + 20., tx));
            assert_eq!(report(&s.panel), Report::Loading);
        });
    }
}
