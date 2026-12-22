//! Split only normal local terminals. The panel's console is always the
//! focused stream so existing keyboard, paste, reconnect and search handling
//! can never broadcast input to the other leaves.
use super::*;
use actions::Panel;
use panes::Node;
use std::collections::BTreeMap;

pub struct Layout {
    pub root: Node,
    pub focus: Id,
    pub bounds: Bounds,
    next: Id,
    others: BTreeMap<Id, Terminal>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            root: Node::Leaf(0),
            focus: 0,
            bounds: Default::default(),
            next: 0,
            others: BTreeMap::new(),
        }
    }
}
impl Layout {
    pub fn multiple(&self) -> bool {
        !self.others.is_empty()
    }
    pub fn count(&self) -> usize {
        self.others.len() + 1
    }
}

fn sibling(node: &Node, target: Id) -> Option<Id> {
    fn first(node: &Node) -> Id {
        match node {
            Node::Leaf(id) => *id,
            Node::Split { a, .. } => first(a),
        }
    }
    let Node::Split { a, b, .. } = node else {
        return None;
    };
    if matches!(**a,Node::Leaf(id) if id==target) {
        Some(first(b))
    } else if matches!(**b,Node::Leaf(id) if id==target) {
        Some(first(a))
    } else {
        sibling(a, target).or_else(|| sibling(b, target))
    }
}

impl Panel {
    pub fn terminal(&self, pane: Id) -> Option<&Terminal> {
        if self.terminals.focus == pane {
            self.console.as_ref()
        } else {
            self.terminals.others.get(&pane)
        }
    }
    pub fn terminal_mut(&mut self, pane: Id) -> Option<&mut Terminal> {
        if self.terminals.focus == pane {
            self.console.as_mut()
        } else {
            self.terminals.others.get_mut(&pane)
        }
    }
    pub fn terminal_output(&mut self, stream: u64, event: Output) {
        if let Some(t) = self
            .console
            .iter_mut()
            .chain(self.terminals.others.values_mut())
            .find(|t| t.id == stream)
        {
            t.update(stream, event)
        }
    }
    pub fn focus_terminal(&mut self, pane: Id) {
        if self.page != Page::Terminal || self.terminals.focus == pane {
            return;
        }
        let Some(active) = self.console.as_mut() else {
            return;
        };
        let Some(mut next) = self.terminals.others.remove(&pane) else {
            return;
        };
        std::mem::swap(active, &mut next);
        self.terminals.others.insert(self.terminals.focus, next);
        self.terminals.focus = pane;
        if active.find.is_some() {
            active.refresh_find(false)
        }
    }
    fn attach_split(&mut self, pane: Id, horizontal: bool, term: Terminal) {
        if self.page != Page::Terminal || self.terminal(pane).is_none() {
            return;
        }
        let layout = &mut self.terminals;
        let Some(new_id) = layout.next.checked_add(1) else {
            return;
        };
        if !layout.root.split(pane, new_id, horizontal, false) {
            return;
        }
        layout.next = new_id;
        layout.others.insert(new_id, term);
        self.focus_terminal(new_id)
    }
    pub fn close_terminal(&mut self, pane: Id) -> bool {
        if self.page != Page::Terminal || !self.terminals.multiple() {
            return false;
        }
        let Some(other) = sibling(&self.terminals.root, pane) else {
            return false;
        };
        if self.terminals.focus == pane {
            self.focus_terminal(other)
        }
        // Dropping just this sender makes transport close its own socket.
        if self.terminals.others.remove(&pane).is_none() {
            return false;
        }
        self.terminals.root.remove(pane);
        true
    }
}

impl Workspace {
    pub fn split_terminal(&mut self, pane: Id, horizontal: bool) {
        if self.panel.page != Page::Terminal
            || self.panel.terminal(pane).is_none()
            || self.panel.confirm.is_some()
            || self.panel.pending.is_some()
        {
            return;
        }
        if let Some(t) = self.new_console(String::new()) {
            self.panel.attach_split(pane, horizontal, t)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle};
    use rune::{Env, Runtime};
    use std::sync::mpsc::{Receiver, TryRecvError};
    type Rt = Runtime<Workspace>;
    fn stream(id: u64) -> (Terminal, Receiver<Input>) {
        let (input, rx) = sync_channel(256);
        (
            Terminal {
                id,
                parser: Terminal::buffer(Page::Terminal),
                status: "Synthetic".into(),
                ready: true,
                container: String::new(),
                input,
                find: None,
            },
            rx,
        )
    }
    fn scene() -> (Rt, Vec<Receiver<Input>>) {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        assert!(s.demo && s.desk.tx.is_none());
        s.panel.page = Page::Terminal;
        let (term, rx) = stream(50);
        s.panel.console = Some(term);
        let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        let mut receivers = vec![rx];
        for (i, pane, horizontal) in [(51, 0, false), (52, 1, true)] {
            let (t, channel) = stream(i);
            receivers.push(channel);
            rt.update(move |s, _| s.panel.attach_split(pane, horizontal, t));
            settle(&mut rt);
        }
        rt.update(|s, _| {
            for (id, text) in [(50, "apple apple"), (51, "berry"), (52, "citrus")] {
                s.panel
                    .terminal_output(id, Output::Bytes(text.as_bytes().to_vec()));
            }
        });
        settle(&mut rt);
        (rt, receivers)
    }
    fn geometry(rt: &Rt, key: &str) -> [f32; 4] {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .rect
    }
    fn drag(rt: &mut Rt, key: &str, dx: f32, dy: f32) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_move(x + dx, y + dy);
        rt.pointer_up(x + dx, y + dy);
        settle(rt);
    }
    fn only_geometry(channels: &[Receiver<Input>]) {
        for rx in channels {
            for message in rx.try_iter() {
                assert!(matches!(message, Input::Size(..)))
            }
        }
    }
    #[test]
    fn nested_and_independent_streams_keep_their_own_buffers() {
        let (mut rt, channels) = scene();
        let [x, y, w, h] = geometry(&rt, "terminal-screen");
        let [x1, y1, w1, h1] = geometry(&rt, "terminal-screen-1");
        let [x2, y2, w2, h2] = geometry(&rt, "terminal-screen-2");
        assert!(x1 > x && x2 == x1 && y == y1 && y2 > y1 && w > 350. && h > 200.);
        assert!((w1 - w).abs() < 2. && (w1 - w2).abs() < 2. && (h1 - h2).abs() < 2.);
        assert_eq!(rt.state.panel.terminals.focus, 2);
        for (pane, text) in [(0, "apple apple"), (1, "berry"), (2, "citrus")] {
            assert_eq!(
                rt.state
                    .panel
                    .terminal(pane)
                    .unwrap()
                    .parser
                    .screen()
                    .contents(),
                text
            )
        }
        rt.update(|s, _| {
            s.panel
                .terminal_output(51, Output::Closed("Detached".into()));
            s.panel
                .terminal_output(53, Output::Bytes(b"stale".to_vec()));
        });
        assert!(!rt.state.panel.terminal(1).unwrap().ready);
        assert!(rt.state.panel.terminal(0).unwrap().ready);
        assert_eq!(
            rt.state
                .panel
                .console
                .as_ref()
                .unwrap()
                .parser
                .screen()
                .contents(),
            "citrus"
        );
        only_geometry(&channels);
    }
    #[test]
    fn drag_resizes_nested_panes_with_twenty_percent_minimum() {
        let (mut rt, channels) = scene();
        let w = geometry(&rt, "terminal-screen")[2];
        let h = geometry(&rt, "terminal-screen-1")[3];
        drag(&mut rt, "terminal-divider-1", 145., 0.);
        assert!(geometry(&rt, "terminal-screen")[2] > w + 120.);
        drag(&mut rt, "terminal-divider-2", 0., -100.);
        assert!(geometry(&rt, "terminal-screen-1")[3] < h - 75.);
        rt.update(|s, _| {
            s.panel.terminals.root.resize(1, 1.);
            s.panel.terminals.root.resize(2, 0.);
        });
        settle(&mut rt);
        let Node::Split { ratio, b, .. } = &rt.state.panel.terminals.root else {
            panic!("missing root split")
        };
        assert_eq!(*ratio, 0.8);
        assert!(matches!(**b, Node::Split { ratio: 0.2, .. }));
        only_geometry(&channels);
    }
    #[test]
    fn search_is_local_and_survives_focus_switches() {
        let (mut rt, channels) = scene();
        click(&mut rt, "terminal-screen");
        assert_eq!(rt.state.panel.terminals.focus, 0);
        click(&mut rt, "terminal-search");
        rt.update(|s, _| {
            let t = s.panel.console.as_mut().unwrap();
            t.find.as_mut().unwrap().query = TextEdit::new("apple");
            t.refresh_find(true);
        });
        settle(&mut rt);
        assert_eq!(
            rt.state
                .panel
                .console
                .as_ref()
                .unwrap()
                .find
                .as_ref()
                .unwrap()
                .status(),
            "1/2"
        );
        click(&mut rt, "find-next");
        click(&mut rt, "terminal-screen-1");
        assert_eq!(rt.state.panel.terminals.focus, 1);
        assert!(rt.find("terminal-find-bar").is_none());
        click(&mut rt, "terminal-search");
        rt.update(|s, _| {
            let t = s.panel.console.as_mut().unwrap();
            t.find.as_mut().unwrap().query = TextEdit::new("berry");
            t.refresh_find(true);
        });
        settle(&mut rt);
        click(&mut rt, "terminal-screen");
        let t = rt.state.panel.console.as_ref().unwrap();
        assert_eq!(t.find.as_ref().unwrap().status(), "2/2");
        assert_eq!(t.find.as_ref().unwrap().query.text, "apple");
        click(&mut rt, "find-close");
        assert!(rt.state.panel.console.as_ref().unwrap().find.is_none());
        assert_eq!(
            rt.state
                .panel
                .terminal(1)
                .unwrap()
                .find
                .as_ref()
                .unwrap()
                .query
                .text,
            "berry"
        );
        only_geometry(&channels);
    }
    #[test]
    fn close_collapses_one_branch_and_rejects_late_output() {
        let (mut rt, channels) = scene();
        assert!(rt.find("terminal-split-horizontal-1").is_some());
        assert!(rt.find("terminal-split-vertical-0").is_some());
        click(&mut rt, "terminal-close-2");
        assert_eq!(rt.state.panel.terminals.focus, 1);
        assert!(rt.find("terminal-divider-2").is_none());
        assert!(rt.find("terminal-divider-1").is_some());
        rt.update(|s, _| s.panel.terminal_output(52, Output::Bytes(b"late".to_vec())));
        assert_eq!(
            rt.state
                .panel
                .console
                .as_ref()
                .unwrap()
                .parser
                .screen()
                .contents(),
            "berry"
        );
        only_geometry(&channels);
        assert!(matches!(
            channels[2].try_recv(),
            Err(TryRecvError::Disconnected)
        ));
        assert!(matches!(channels[0].try_recv(), Err(TryRecvError::Empty)));
        click(&mut rt, "terminal-close-0");
        assert_eq!(rt.state.panel.terminals.focus, 1);
        assert!(!rt.state.panel.terminals.multiple());
        assert!(rt.find("terminal-close-1").is_none());
        assert!(rt.find("terminal-screen-1").is_some());
        only_geometry(&channels);
        assert!(matches!(
            channels[0].try_recv(),
            Err(TryRecvError::Disconnected)
        ));
        assert!(matches!(channels[1].try_recv(), Err(TryRecvError::Empty)));
    }
    #[test]
    fn split_buttons_deliver_only_local_requests_to_a_fake_receiver() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        assert!(s.desk.worker.is_none() && s.desk.tx.is_none());
        // This receiver stays on this thread. No command handler, worker,
        // service or transport is ever created. Only inspect the envelopes.
        let (mock, rx) = std::sync::mpsc::channel();
        s.desk.tx = Some(mock);
        s.desk.ready = true;
        s.demo = false;
        s.panel.page = Page::Terminal;
        s.operation_id = 100;
        let (root, root_rx) = stream(50);
        s.panel.console = Some(root);
        let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        let mut channels = vec![root_rx];
        for (pane, button) in [
            (1, "terminal-split-vertical-0"),
            (2, "terminal-split-horizontal-1"),
        ] {
            let (x, y) = rt.find(button).expect("split control");
            rt.pointer_move(x, y);
            settle(&mut rt);
            click(&mut rt, button);
            let Request::Console(stream, None, geometry) = rx.try_recv().expect("local envelope")
            else {
                panic!("unexpected remote request")
            };
            assert_eq!(stream, 100 + u64::from(pane));
            assert_eq!(rt.state.panel.terminals.focus, pane);
            assert_eq!(rt.state.panel.console.as_ref().unwrap().id, stream);
            assert_eq!(rt.state.panel.terminal(0).unwrap().id, 50);
            assert!(rt.find(&format!("terminal-divider-{pane}")).is_some());
            assert!(rt.find(&format!("terminal-screen-{pane}")).is_some());
            assert!(rx.try_recv().is_err());
            channels.push(geometry)
        }
        let first = geometry(&rt, "terminal-screen");
        let second = geometry(&rt, "terminal-screen-1");
        let third = geometry(&rt, "terminal-screen-2");
        assert!(first[0] < second[0] && second[1] < third[1]);
        assert_eq!(second[0], third[0]);
        assert!(rt.state.desk.worker.is_none());
        only_geometry(&channels);
    }

    #[test]
    fn local_split_controls_never_appear_for_shell_or_space_attachment() {
        for page in [Page::Shell, Page::Spaces] {
            let mut s = Workspace::default();
            fixture::open(&mut s, "pods", true);
            s.panel.page = page;
            let (t, rx) = stream(54);
            s.panel.console = Some(t);
            let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
            rt.frame(0.);
            settle(&mut rt);
            assert!(rt.find("terminal-screen").is_some());
            assert!(rt.find("terminal-split-horizontal-0").is_none());
            assert!(rt.find("terminal-split-vertical-0").is_none());
            only_geometry(&[rx]);
        }
    }
}
