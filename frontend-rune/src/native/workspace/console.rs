use super::*;
#[path = "terminal_search.rs"]
pub(super) mod search;
#[path = "terminal_split.rs"]
pub(super) mod split;
use engine::{
    Request, enc,
    transport::{Input, Output},
};
use std::sync::mpsc::{SyncSender, sync_channel};
pub struct Terminal {
    pub id: u64,
    pub parser: vt100::Parser,
    pub status: String,
    pub ready: bool,
    pub container: String,
    input: SyncSender<Input>,
    pub find: Option<search::Find>,
}
impl Terminal {
    #[cfg(test)]
    pub(super) fn space_fixture(address: &str) -> (Self, std::sync::mpsc::Receiver<Input>) {
        let (input, rx) = sync_channel(32);
        (
            Self {
                id: 7,
                parser: Self::buffer(Page::Spaces),
                status: "Connected".into(),
                ready: true,
                container: address.to_owned(),
                input,
                find: None,
            },
            rx,
        )
    }

    // Match the history searchable in TerminalManager and in Spaces' defaults.
    fn buffer(page: Page) -> vt100::Parser {
        let history = if page == Page::Spaces { 20_000 } else { 10_000 };
        vt100::Parser::new(26, 96, history)
    }

    pub fn update(&mut self, token: u64, msg: Output) {
        if token != self.id {
            return;
        }
        match msg {
            Output::Ready => {
                self.ready = true;
                self.status = "Connected".into();
            }
            Output::Closed(text) => {
                self.ready = false;
                self.status = text;
            }
            Output::Bytes(bytes) => {
                self.parser.process(&bytes);
                if let Some(find) = self.find.as_mut() {
                    find.invalidate();
                }
            }
        }
    }
    fn send(&mut self, input: Input) {
        if self.input.try_send(input).is_err() {
            self.status = "Terminal input unavailable. Check the connection.".into();
        }
    }
    pub fn resize(&mut self, width: f32, height: f32) {
        let size = (
            ((height - 12.) / 17.).floor().clamp(5., 120.) as u16,
            ((width - 18.) / 8.).floor().clamp(16., 280.) as u16,
        );
        if self.parser.screen().size() != size {
            self.parser.screen_mut().set_size(size.0, size.1);
            self.refresh_find(false);
            self.send(Input::Size(size.1, size.0))
        }
    }
    pub fn paste(&mut self, text: &str) {
        if !self.ready || self.find.is_some() {
            return;
        }
        let data = if self.parser.screen().bracketed_paste() {
            format!("\x1b[200~{text}\x1b[201~")
        } else {
            text.to_string()
        };
        self.send(Input::Data(data))
    }
    pub fn scroll(&mut self, delta: isize) {
        let screen = self.parser.screen_mut();
        screen.set_scrollback(screen.scrollback().saturating_add_signed(delta));
    }
    pub fn key(&mut self, e: &rune::KeyEvent) -> bool {
        // The panel's fallback key handler must never forward a find command
        // or a keystroke intended for the search field to the connected shell.
        if search::shortcut(e) {
            self.toggle_find();
            return true;
        }
        if self.find.is_some() {
            if e.key == Key::Escape {
                self.find = None;
            }
            return true;
        }
        self.screen_key(e)
    }

    // Spaces reserves Ctrl+Shift+F for search and leaves Ctrl+F to the program.
    pub(super) fn screen_key(&mut self, e: &rune::KeyEvent) -> bool {
        if !self.ready {
            return false;
        }
        let screen = self.parser.screen();
        let k = match &e.key {
            Key::Text(s) if e.mods.ctrl && s.len() == 1 => {
                ((s.as_bytes()[0] & 0x1f) as char).to_string()
            }
            Key::Command(c) if e.mods.ctrl && c.is_ascii() => {
                ((*c as u8 & 0x1f) as char).to_string()
            }
            Key::Text(s) if !e.mods.cmd => s.clone(),
            Key::Enter => "\r".into(),
            Key::Tab if e.mods.shift => "\x1b[Z".into(),
            Key::Tab => "\t".into(),
            Key::Backspace => "\x7f".into(),
            Key::Delete => "\x1b[3~".into(),
            Key::Escape => "\x1b".into(),
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End => {
                let letter = match e.key {
                    Key::Up => "A",
                    Key::Down => "B",
                    Key::Right => "C",
                    Key::Left => "D",
                    Key::Home => "H",
                    _ => "F",
                };
                format!(
                    "{}{}",
                    if screen.application_cursor() {
                        "\x1bO"
                    } else {
                        "\x1b["
                    },
                    letter
                )
            }
            Key::PageUp | Key::PageDown if e.mods.shift => {
                self.scroll(if e.key == Key::PageUp { 15 } else { -15 });
                return true;
            }
            Key::PageUp => "\x1b[5~".into(),
            Key::PageDown => "\x1b[6~".into(),
            Key::Function(n @ 1..=4) => format!("\x1bO{}", (b'P' + *n - 1) as char),
            Key::Function(n @ 5..=12) => format!(
                "\x1b[{}~",
                [15, 17, 18, 19, 20, 21, 23, 24][*n as usize - 5]
            ),
            _ => return false,
        };
        self.parser.screen_mut().set_scrollback(0);
        self.send(Input::Data(k));
        true
    }
}
impl Workspace {
    pub fn review_node_shell(&mut self) {
        if self.node_target_matches() {
            self.open_panel(Page::Shell);
        }
    }
    pub fn node_session_block(&self) -> Option<&'static str> {
        if self.panel.page != Page::Shell || !self.node_identity_matches() {
            return Some("Node changed or was replaced. Reopen it from the list.");
        }
        if self.demo {
            return Some("Offline demo. Node sessions are disabled.");
        }
        if self.manager.context_disabled(&self.panel.cluster) {
            return Some("This cluster is disabled.");
        }
        if self.desk.tx.is_none() || !self.desk.ready {
            return Some("Backend disconnected.");
        }
        None
    }
    pub fn confirm_node_shell(&mut self) {
        if self.panel.console.is_none() && self.node_session_block().is_none() {
            self.panel.console = self.console_session(self.panel.name().to_owned(), true);
        }
    }
    pub fn begin_terminal(&mut self, container: String) {
        if let Some(term) = self.new_console(container) {
            self.panel.console = Some(term)
        }
    }
    fn new_console(&mut self, container: String) -> Option<Terminal> {
        self.console_session(container, false)
    }
    fn console_session(&mut self, container: String, reviewed_node: bool) -> Option<Terminal> {
        if self.demo {
            self.panel.error = "Offline demo. Terminals require a live session.".into();
            return None;
        }
        if !self.desk.ready || self.desk.tx.is_none() {
            self.panel.error = "Backend disconnected.".into();
            return None;
        }
        let remote = if reviewed_node {
            if self.node_session_block().is_some() {
                return None;
            }
            let f = &self.panel;
            Some(format!(
                "/node-exec?cluster={}&node={}&uid={}&reviewed=true",
                enc(&f.cluster),
                enc(f.name()),
                enc(inventory::val(&f.target, "uid"))
            ))
        } else if self.panel.page == Page::Shell {
            let f = &self.panel;
            if f.kind() != "Pod" {
                return None;
            }
            if f.cluster != self.desk.current().cluster
                || !self
                    .inspected()
                    .item()
                    .is_some_and(|i| i.uid == f.target["uid"] && i.key == f.key())
            {
                self.panel.error = "The original pod is no longer selected.".into();
                return None;
            }
            Some(format!(
                "/exec?cluster={}&namespace={}&pod={}&container={}&uid={}",
                enc(&f.cluster),
                enc(f.ns()),
                enc(f.name()),
                enc(&container),
                enc(inventory::val(&f.target, "uid"))
            ))
        } else if self.panel.page == Page::Spaces && !container.is_empty() {
            Some(format!("/space?terminal={}", enc(&container)))
        } else if self.panel.page == Page::Terminal {
            None
        } else {
            return None;
        };
        self.operation_id += 1;
        let id = self.operation_id;
        let (input, rx) = sync_channel(1024);
        self.panel.error.clear();
        let term = Terminal {
            id,
            parser: Terminal::buffer(self.panel.page),
            container,
            input,
            find: None,
            status: "Connecting…".into(),
            ready: false,
        };
        self.desk.send(Request::Console(id, remote, rx));
        Some(term)
    }
}
