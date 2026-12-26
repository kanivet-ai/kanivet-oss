//! Application previews and pinned tabs live only for this panel and cluster.
use super::*;

fn matches_pin(f: &Panel, pin: &Value, row: &Value) -> bool {
    pin["cluster"] == f.cluster && pin["uid"] == row["uid"] && key(pin) == key(row)
}

pub(super) fn select(s: &mut Workspace, item: &Value, pin: bool) {
    let f = &mut s.panel;
    if f.page != Argo
        || f.cluster != s.desk.current().cluster
        || f.argo.review.is_some()
        || val(item, "uid").is_empty()
    {
        return;
    }
    let current = list(&f.data, "items")
        .iter()
        .find(|r| r["uid"] == item["uid"] && key(r) == key(item));
    let Some(current) = current else {
        return;
    };
    let same = f.target["uid"] == current["uid"] && key(&f.target) == key(current);
    if f.pending.is_some() && !same {
        return;
    }
    let target = f.argo_target(current);
    let known = f.argo.pinned.iter().any(|v| matches_pin(f, v, current));
    let current = current.clone();
    if pin && !known {
        f.argo.pinned.push(target);
    }
    f.argo.focus_uid = val(&current, "uid").into();
    if !same {
        s.argo_open(current);
    }
    s.panel.argo.preview = !pin && !known;
}

pub(super) fn review(s: &mut Workspace, action: &str, prune: bool, targets: Vec<Value>) {
    let f = &mut s.panel;
    if f.page != Argo
        || f.pending.is_some()
        || f.argo.review.is_some()
        || f.cluster != s.desk.current().cluster
        || targets.is_empty()
    {
        return;
    }
    if !f.target.is_null() && !f.argo.preview {
        return;
    }
    if f.argo.preview {
        // List actions must use the chosen rows, even when a different preview is visible.
        f.target = Value::Null;
        f.argo.preview = false;
        f.section.clear();
    }
    s.begin_argo_review(action, prune, None, targets)
}
fn visible(f: &Panel) -> Vec<&Value> {
    f.argo_groups()
        .into_iter()
        .filter(|(k, _)| !f.argo.collapsed.contains(k))
        .flat_map(|(_, rows)| rows)
        .collect()
}
pub(super) fn review_visible(s: &mut Workspace, action: &str, prune: bool, fallback: bool) {
    let f = &s.panel;
    let rows = visible(f);
    let mut targets: Vec<_> = rows
        .iter()
        .filter(|v| f.argo.selected.contains(val(v, "uid")))
        .map(|v| f.argo_target(v))
        .collect();
    if targets.is_empty() && fallback && !f.argo.focus_uid.is_empty() {
        if let Some(item) = rows.iter().find(|v| v["uid"] == f.argo.focus_uid) {
            targets.push(f.argo_target(item));
        }
    }
    review(s, action, prune, targets)
}

fn navigate(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let f = &mut s.panel;
    if f.page != Argo
        || f.pending.is_some()
        || f.argo.review.is_some()
        || f.argo.row_menu.is_some()
        || s.desk.picker.is_some()
        || s.mcp.open
        || s.commands.is_some()
        || e.mods.cmd
        || e.mods.ctrl
        || e.mods.alt
        || e.mods.logo
    {
        return false;
    }
    if tx.focused() == Some("argo-search") {
        if e.key == Key::Escape {
            tx.focus("argo-grid", true);
            return true;
        }
        return false;
    }
    let ch = match &e.key {
        Key::Text(t) => t.as_str(),
        Key::Up => "k",
        Key::Down => "j",
        Key::Enter => "enter",
        _ => return false,
    };
    if ch == "/" {
        tx.focus("argo-search", false);
        return true;
    }
    if matches!(ch, "s" | "S" | "r" | "R") {
        review_visible(
            s,
            if ch.eq_ignore_ascii_case("s") {
                "sync"
            } else {
                "refresh"
            },
            false,
            true,
        );
        return true;
    }
    let rows = visible(f);
    if rows.is_empty() {
        return false;
    }
    let at = rows.iter().position(|v| v["uid"] == f.argo.focus_uid);
    if matches!(ch, "j" | "k") {
        let last = rows.len() - 1;
        let next = if ch == "j" {
            at.map_or(0, |i| (i + 1).min(last))
        } else {
            at.map_or(last, |i| i.saturating_sub(1))
        };
        let row = rows[next];
        let id = format!("argo-open-{}", key(row));
        f.argo.focus_uid = val(row, "uid").into();
        tx.scroll_into_view(id);
        return true;
    }
    let Some(at) = at else {
        return false;
    };
    let current = rows[at].clone();
    match ch {
        " " => toggle(&mut f.argo.selected, val(&current, "uid")),
        "enter" => select(s, &current, true),
        _ => return false,
    }
    true
}

fn pinned(f: &Panel, p: P) -> El {
    let mut tabs = row().h(29.).center_y().gap(5.);
    for (index, pin) in f.argo.pinned.iter().enumerate() {
        let id = key(pin);
        let target = pin.clone();
        let active = matches_pin(f, pin, &f.target);
        tabs = tabs.child(
            row()
                .h(28.)
                .radius(6.)
                .fill(if active { p.blue.alpha(0.15) } else { p.ctrl })
                .child(
                    area(format!("argo-pinned-{index}"), &id, p)
                        .h(28.)
                        .px(8.)
                        .child(label(&id, 12., 500., if active { p.blue } else { p.fg }))
                        .on_press(move |s: &mut Workspace| {
                            if s.panel.argo.pinned.get(index) == Some(&target)
                                && target["cluster"] == s.panel.cluster
                            {
                                select(s, &target, true)
                            }
                        }),
                )
                .child(
                    area(format!("argo-unpin-{index}"), "Close pinned application", p)
                        .size(24., 24.)
                        .center()
                        .child(label("×", 15., 400., p.sub))
                        .on_press(move |s: &mut Workspace| {
                            let f = &mut s.panel;
                            if f.page != Argo || f.pending.is_some() || index >= f.argo.pinned.len()
                            {
                                return;
                            }
                            let removed = f.argo.pinned.remove(index);
                            if matches_pin(f, &removed, &f.target) {
                                s.argo_open(Value::Null);
                            }
                        }),
                ),
        );
    }
    row().w_full().h(31.).scroll_x().child(tabs)
}
pub(super) fn layout(s: &Workspace, mut body: El, p: P, width: f32) -> El {
    let f = &s.panel;
    if !f.argo.pinned.is_empty() {
        body = body.child(pinned(f, p));
    }
    if !f.target.is_null() && !f.argo.preview {
        return body.child(detail(s, p));
    }
    // Keep the list, including its event path, mounted as the first press loads the preview.
    let horizontal = width >= 950.;
    let mut layout = if horizontal { row() } else { col() };
    let grid = applications(s, p, width)
        .key("argo-grid")
        .focusable(true)
        .on_mount_any(|tx| tx.focus("argo-grid", true))
        .on_key_preview(navigate);
    layout = layout
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .child(if horizontal {
            grid.w(0.).min_w(0.).h_full()
        } else {
            grid.h(0.)
        });
    if f.argo.preview {
        let detail = if f.pending.is_some() {
            fill().center().child(label("Loading…", 13., 500., p.sub))
        } else {
            detail(s, p)
        };
        layout = layout.child(if horizontal {
            detail.w(444.).min_w(444.).grow(0.).h_full()
        } else {
            detail.h(0.)
        });
    }
    body.child(layout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::{KeyEvent, Runtime};
    fn apps() -> Runtime<Workspace> {
        let mut rt = setup("pods");
        assert!(rt.state.demo && rt.state.desk.tx.is_none());
        rt.update(|s, _| s.open_panel(Argo));
        settle(&mut rt);
        rt
    }
    fn press(rt: &mut Runtime<Workspace>, key: Key) {
        rt.key(KeyEvent::from(key));
        settle(rt);
    }
    fn text(rt: &mut Runtime<Workspace>, ch: &str) {
        press(rt, Key::Text(ch.into()));
    }
    #[test]
    fn preview_and_full_width_tabs_accept_pointer() {
        use rune::{Env, Pick};
        let mut errors = Vec::new();
        for (width, height) in [(1440., 900.), (900., 560.)] {
            let mut s = Workspace::default();
            crate::fixture::open(&mut s, "pods", true);
            let mut rt = Runtime::new(s, crate::view::render, (width, height), Env::new(true, 1.));
            rt.frame(0.);
            settle(&mut rt);
            assert!(rt.state.demo && rt.state.desk.tx.is_none());
            rt.update(|s, _| s.open_panel(Argo));
            settle(&mut rt);
            click(&mut rt, "argo-open-argocd/checkout");
            for preview in [true, false] {
                if !preview {
                    rt.update(|s, _| s.panel.argo.preview = false);
                    settle(&mut rt);
                }
                for key in [
                    "argo-back",
                    "argo-sync",
                    "argo-refresh",
                    "argo-hard-refresh",
                    "argo-tab-Overview",
                    "argo-tab-Resources",
                    "argo-tab-Topology",
                    "argo-tab-Diff",
                    "argo-tab-History",
                ] {
                    let (x, y) = rt
                        .find(key)
                        .unwrap_or_else(|| panic!("missing {key} at {width}"));
                    let hit = rt
                        .element_at_with(x, y, Pick::new().interactive(true))
                        .and_then(|e| e.key.as_deref().map(str::to_owned));
                    if hit.as_deref() != Some(key) {
                        errors.push(format!(
                            "{width} preview={preview} {key} at {x},{y} is {hit:?}"
                        ));
                    }
                }
                if preview {
                    click(&mut rt, "argo-tab-Topology");
                    if rt.state.panel.section != "topology" {
                        errors.push(format!(
                            "topology at {width} got section {}",
                            rt.state.panel.section
                        ));
                    }
                }
            }
        }
        assert!(errors.is_empty(), "{errors:#?}");
    }
    #[test]
    fn double_click_preserves_pinned_application() {
        let mut rt = apps();
        let (x, y) = rt.find("argo-open-argocd/checkout").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.03);
        assert!(rt.state.panel.argo.preview);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!(rt.state.panel.argo.pinned.len(), 1);
        assert!(!rt.state.panel.argo.preview);
        click(&mut rt, "argo-back");
        click(&mut rt, "argo-open-argocd/metrics");
        assert_eq!(rt.state.panel.target["uid"], "metrics-id");
        click(&mut rt, "argo-pinned-0");
        assert_eq!(rt.state.panel.target["uid"], "checkout-id");
        click(&mut rt, "argo-unpin-0");
        assert!(rt.state.panel.target.is_null());
        assert!(rt.state.panel.argo.pinned.is_empty());
    }
    #[test]
    fn keyboard_selection_search_and_review_scope() {
        let mut rt = apps();
        text(&mut rt, "j");
        assert_eq!(rt.state.panel.argo.focus_uid, "checkout-id");
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.panel.argo.focus_uid, "metrics-id");
        text(&mut rt, " ");
        text(&mut rt, "k");
        text(&mut rt, "s");
        let review = rt.state.panel.argo.review.as_ref().unwrap();
        assert_eq!(review.targets[0]["uid"], "metrics-id");
        click(&mut rt, "argo-cancel");
        click(&mut rt, "argo-clear");
        click(&mut rt, "argo-collapse-Healthy");
        press(&mut rt, Key::Up);
        text(&mut rt, "r");
        let review = rt.state.panel.argo.review.as_ref().unwrap();
        assert_eq!(review.targets[0]["uid"], "checkout-id");
        assert_eq!(review.action, "refresh");
        click(&mut rt, "argo-cancel");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.panel.argo.pinned.len(), 1);
        click(&mut rt, "argo-back");
        text(&mut rt, "/");
        text(&mut rt, "j");
        text(&mut rt, "s");
        assert_eq!(rt.state.panel.filter.text, "js");
        assert!(rt.state.panel.argo.review.is_none());
    }
}
