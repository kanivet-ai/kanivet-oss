//! App-level UI that survives individual view changes. Neither prompt state nor
//! transient render failures belong to the selected cluster or to a tab.
use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

const REPO: &str = "https://github.com/kanivet-ai/kanivet-oss";
pub(super) const BUG: &str =
    "https://github.com/kanivet-ai/kanivet-oss/issues/new?template=bug_report.md";

#[derive(Default)]
pub(crate) struct Prompt {
    pub dismissed: bool,
    pub open: bool,
    consumed: bool,
    due: Option<f64>,
}
impl Prompt {
    pub fn touched(&mut self) {
        self.consumed = true;
        self.due = None;
    }
    fn close(s: &mut Workspace) {
        s.star.open = false;
        s.star.touched();
    }
    fn idle(&mut self, clock: f64, busy: bool) -> bool {
        if self.consumed || self.dismissed || self.open {
            return false;
        }
        if busy {
            self.touched();
            return false;
        }
        let due = *self.due.get_or_insert(clock + 0.05);
        if clock < due {
            return false;
        }
        self.touched();
        self.open = true;
        true
    }
}
impl Workspace {
    pub(crate) fn poll_star(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        if self.demo || !self.desk.ready || self.star.consumed || self.star.dismissed {
            return false;
        }
        let busy = tx.focused().is_some()
            || tx.input_waiting()
            || self.tour.step.is_some()
            || self.desk.picker.is_some()
            || self.menu.is_some()
            || self.commands.is_some()
            || self.shortcuts_open
            || self.mcp.open
            || self.notice.is_some()
            || self.panel.page != Page::Closed;
        let opened = self.star.idle(clock, busy);
        if let Some(due) = self.star.due {
            tx.wake_at_key(rune::WakeKey::new(0x53544152), due);
        }
        opened
    }
}
fn button(k: &'static str, title: &'static str, primary: bool, p: P) -> El {
    area(k, title, p)
        .h(28.)
        .px(10.)
        .center()
        .fill(if primary { p.blue } else { p.ctrl })
        .child(label(title, 13., 500., if primary { WHITE } else { p.fg }))
}

pub(super) fn dialog(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let checked = s.star.dismissed;
    let mut check = el()
        .size(16., 16.)
        .center()
        .radius(4.)
        .fill(p.hover)
        .border(1., p.line);
    if checked {
        check = check.child(pic(&i::TABLE_CHECK, 12., p.fg));
    }
    let head = row()
        .center_y()
        .gap(12.)
        .child(
            el().size(32., 32.)
                .radius(8.)
                .fill(p.ctrl)
                .center()
                .child(pic(&i::MARK, 24., p.fg)),
        )
        .child(
            text("Enjoying Kanivet?")
                .font(TextStyle::new(18., 700.).tracking(-0.2).lh(24.))
                .color(p.fg),
        );
    let body = text(
        "If Kanivet helps you navigate Kubernetes, a GitHub star helps more people discover it.",
    )
    .font(TextStyle::new(16., 400.).lh(24.))
    .w_full()
    .wrap()
    .color(p.fg);
    let opt = area("star-dismiss", "Don’t show this again", p)
        .role("checkbox")
        .gap(8.)
        .h(20.)
        .child(check)
        .child(label("Don’t show this again", 13., 400., p.fg))
        .on_press(|s: &mut Workspace| s.star.dismissed = !s.star.dismissed);
    let buttons = row()
        .gap(8.)
        .center_y()
        .w_full()
        .child(button("star-bug", "Report a bug", false, p).on_press(
            |s: &mut Workspace, tx: &mut rune::Tx| {
                if let Err(e) = tx.open_url(BUG) {
                    s.notice = Some(format!("{e:?}"));
                }
            },
        ))
        .child(space())
        .child(button("star-later", "Maybe later", false, p).on_press(Prompt::close))
        .child(button("star-open", "Star on GitHub", true, p).on_press(
            |s: &mut Workspace, tx: &mut rune::Tx| {
                if let Err(e) = tx.open_url(REPO) {
                    s.notice = Some(format!("{e:?}"));
                }
                Prompt::close(s);
            },
        ));
    let card = col()
        .w(400.)
        .px(22.)
        .pt(20.)
        .pb(18.)
        .radius(14.)
        .fill(p.card)
        .key("star-project")
        .label("Enjoying Kanivet?")
        .role("dialog")
        .modal(true, Prompt::close)
        .on_mount_any(|tx| tx.focus("star-dismiss", true))
        .child(head)
        .child(el().h(12.))
        .child(body)
        .child(el().h(12.))
        .child(opt)
        .child(el().h(16.))
        .child(buttons);
    col()
        .absolute(0., 0.)
        .size(w, h)
        .center()
        .child(
            el().key("star-backdrop")
                .size(w, h)
                .absolute(0., 0.)
                .fill(Color::BLACK.alpha(0.35))
                .on_press(Prompt::close),
        )
        .child(card)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Slot {
    Pane(Id),
    Inspector,
}
// Only construct an owned reset key on failure or while checking a failed
// view. Normal renders retain neither API results nor resource contents.
#[derive(PartialEq)]
struct Identity {
    list: Option<Id>,
    cluster: String,
    namespace: String,
    kind: Kind,
    selected: Option<String>,
    uid: String,
    detail: Pane,
    link: Option<inspection::Link>,
    image: Option<u64>,
    special: (bool, bool, bool, bool),
}
impl Slot {
    fn identity(self, s: &Workspace) -> Identity {
        let pane = match self {
            Self::Pane(id) => Some(id),
            Self::Inspector => None,
        };
        let list = match pane {
            Some(id) => s.grid.leaves.get(&id).and_then(|leaf| leaf.active),
            None => Some(s.grid.inspector),
        };
        let d = list.and_then(|id| s.grid.lists.get(&id)).unwrap_or(&s.desk);
        let t = d.current();
        Identity {
            list,
            cluster: t.cluster.clone(),
            namespace: t.ns.clone(),
            kind: t.kind,
            selected: d.selected.clone(),
            uid: d.selected_uid.clone(),
            detail: d.pane,
            link: if pane.is_none() {
                s.grid.inspection.active.clone()
            } else {
                None
            },
            image: pane.and_then(|id| s.grid.image_on(id).map(|image| image.id)),
            special: pane.map_or((false, false, false, false), |id| {
                (
                    s.topology_on(id),
                    s.comparison_on(id),
                    s.network_on(id),
                    s.grid.centered == Some(id) && s.grid.log_front,
                )
            }),
        }
    }
}
#[derive(Default)]
pub(crate) struct Failures(RefCell<BTreeMap<Slot, Identity>>);
impl Failures {
    pub(super) fn retain_mounted(&self, s: &Workspace, inspector: bool) {
        if self.0.borrow().is_empty() {
            return;
        }
        self.0.borrow_mut().retain(|slot, _| match slot {
            Slot::Pane(id) => s.grid.leaves.contains_key(id),
            Slot::Inspector => inspector,
        });
    }
}
pub(super) fn guard(
    s: &Workspace,
    slot: Slot,
    p: P,
    w: f32,
    h: f32,
    render: impl FnOnce() -> El,
) -> El {
    let failed = s
        .failures
        .0
        .borrow()
        .get(&slot)
        .is_some_and(|id| *id == slot.identity(s));
    if !failed {
        // Only guard pure, immutable view construction. Never catch a command,
        // mutation, input event, provider operation or a worker failure here.
        match catch_unwind(AssertUnwindSafe(render)) {
            Ok(view) => {
                if !s.failures.0.borrow().is_empty() {
                    s.failures.0.borrow_mut().remove(&slot);
                }
                return view;
            }
            Err(_) => {
                eprintln!("View failed to render ({slot:?})");
                s.failures.0.borrow_mut().insert(slot, slot.identity(s));
            }
        }
    }
    let key = match slot {
        Slot::Pane(id) => key_in(id, "reload-view"),
        Slot::Inspector => "reload-inspector".into(),
    };
    col()
        .size(w, h)
        .center()
        .gap(10.)
        .fill(p.bg)
        .role("alert")
        .child(label("This view ran into an error.", 14., 400., p.sub))
        .child(
            area(key, "Reload view", p)
                .h(24.)
                .px(9.)
                .fill(p.ctrl)
                .child(label("Reload view", 12., 500., p.fg))
                .on_press(move |s: &mut Workspace| {
                    s.failures.0.get_mut().remove(&slot);
                }),
        )
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::KeyEvent;

    #[test]
    fn idle_an_untouched_launch_only_once() {
        let mut prompt = Prompt::default();
        assert!(!prompt.idle(8., false));
        assert!(prompt.idle(8.06, false) && prompt.open);
        prompt.open = false;
        assert!(!prompt.idle(12., false));
        let mut busy = Prompt::default();
        assert!(!busy.idle(1., false));
        assert!(!busy.idle(1.05, true));
        assert!(!busy.idle(4., false));
        let mut dismissed = Prompt {
            dismissed: true,
            ..Default::default()
        };
        assert!(!dismissed.idle(1., false));
        assert!(!dismissed.idle(8., false));
    }

    #[test]
    fn project_prompt_cancel_keeps_underlying_selection() {
        let mut rt = setup("pods");
        let before = rt.state.desk.selected.clone();
        rt.update(|s, _| s.star.open = true);
        settle(&mut rt);
        for id in ["star-open", "star-later", "star-dismiss", "star-bug"] {
            let (x, y) = rt.find(id).expect("dialog button");
            assert_eq!(
                rt.element_at_with(x, y, rune::Pick::new().interactive(true))
                    .and_then(|n| n.key.as_deref().map(str::to_owned))
                    .as_deref(),
                Some(id)
            );
        }
        click(&mut rt, "star-later");
        assert!(!rt.state.star.open && !rt.state.star.dismissed);
        rt.update(|s, _| s.star.open = true);
        settle(&mut rt);
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("star-project").is_none());
        assert_eq!(rt.state.desk.selected, before);
    }

    #[test]
    fn pane_failure_requires_retry_or_navigation() {
        let mut rt = setup("split");
        let id = *rt
            .state
            .grid
            .leaves
            .iter()
            .find(|(_, leaf)| leaf.active.is_some())
            .unwrap()
            .0;
        let slot = Slot::Pane(id);
        let other = *rt.state.grid.leaves.keys().find(|k| **k != id).unwrap();
        let trigger = |s: &Workspace| {
            let _ = guard(s, slot, colors(true), 320., 240., || {
                panic!("synthetic render failure")
            });
        };
        rt.update(|s, _| trigger(s));
        settle(&mut rt);
        assert!(rt.find(&key_in(other, "reload-view")).is_none());
        assert!(rt.state.failures.0.borrow().contains_key(&slot));
        let mut ran = false;
        let _ = guard(&rt.state, slot, colors(true), 320., 240., || {
            ran = true;
            el()
        });
        assert!(!ran);
        click(&mut rt, &key_in(id, "reload-view"));
        assert!(!rt.state.failures.0.borrow().contains_key(&slot));
        rt.update(|s, _| trigger(s));
        settle(&mut rt);
        assert!(rt.find(&key_in(id, "reload-view")).is_some());
        rt.update(|s, _| {
            let active = s.grid.leaves[&id].active.unwrap();
            s.list_mut(active).selected_uid = "new-object".into();
        });
        settle(&mut rt);
        assert!(rt.find(&key_in(id, "reload-view")).is_none());
        assert!(rt.state.failures.0.borrow().is_empty());
    }
    #[test]
    fn inspector_error_can_be_reloaded_independently() {
        let mut rt = setup("detail");
        let selected = rt.state.inspected().selected.clone();
        rt.update(|s, _| {
            let _ = guard(s, Slot::Inspector, colors(true), 300., 600., || {
                panic!("synthetic inspector failure")
            });
        });
        settle(&mut rt);
        click(&mut rt, "reload-inspector");
        assert!(rt.find("reload-inspector").is_none());
        assert_eq!(rt.state.inspected().selected, selected);
    }
}
