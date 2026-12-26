//! Key registration, capture and resolution. Stored data consists only of known IDs and chords.
use super::*;
use rune::KeyEvent;
use std::collections::BTreeMap;

pub struct Binding {
    pub id: &'static str,
    pub group: &'static str,
    pub default: &'static str,
    pub label: &'static str,
}

macro_rules! registry {
    ($($group:literal => [$($id:literal, $key:literal, $name:literal;)*])*) => {
        pub const ALL: &[Binding] = &[$($(Binding{id:$id, group:$group, default:$key, label:$name},)*)*];
    }
}
registry! {
    "Tree" => [
        "tree.search", "/", "Focus tree search";
        "tree.find", "meta+f", "Focus tree search (alt)";
        "tree.split", "alt+enter", "Open in split pane";
        "tree.j", "j", "Navigate tree (j)";
        "tree.k", "k", "Navigate tree (k)";
        "tree.down", "down", "Navigate tree (down)";
        "tree.up", "up", "Navigate tree (up)";
        "tree.pageDown", "ctrl+d", "Navigate tree (ctrl+d)";
        "tree.pageUp", "ctrl+u", "Navigate tree (ctrl+u)";
        "tree.h", "h", "Collapse / go to parent";
        "tree.left", "left", "Collapse / go to parent (arrow)";
        "tree.l", "l", "Expand / go to first child";
        "tree.right", "right", "Expand / go to first child (arrow)";
        "tree.open", "enter", "Open resource";
    ]
    "Resource List" => [
        "list.j", "j", "Navigate list (j)";
        "list.k", "k", "Navigate list (k)";
        "list.down", "down", "Navigate list (down)";
        "list.up", "up", "Navigate list (up)";
        "list.pageDown", "ctrl+d", "Navigate list (ctrl+d)";
        "list.pageUp", "ctrl+u", "Navigate list (ctrl+u)";
        "list.enter", "enter", "Open resource details";
        "list.tree", "h", "Back to tree";
        "list.details", "l", "Open details";
        "list.clear", "escape", "Clear search / back to tree";
        "list.search", "/", "Focus search";
        "list.reload", "r", "Reload list";
    ]
    "Split Panes" => [
        "app.split", "meta+\\", "Split pane vertically";
        "app.stack", "meta+shift+\\", "Split pane horizontally";
    ]
    "Global" => [
        "app.search", "meta+k", "Command palette";
        "app.palette", "meta+shift+p", "Command palette (alt)";
        "app.compare", "meta+shift+d", "Compare resources";
        "app.switch", "s+c", "Switch cluster";
        "app.create", "meta+n", "Create new resource";
        "app.appearance", "meta+,", "Theme settings";
        "app.terminal", "ctrl+`", "Open terminal";
        "app.new", "meta+t", "Open cluster selector";
        "app.close", "meta+w", "Close current tab";
        "app.closeAll", "meta+shift+w", "Close all tabs";
        "app.ask", "meta+j", "Ask AI (chat with the current context)";
        "app.tab1", "meta+1", "Switch to tab 1";
        "app.tab2", "meta+2", "Switch to tab 2";
        "app.tab3", "meta+3", "Switch to tab 3";
        "app.tab4", "meta+4", "Switch to tab 4";
        "app.tab5", "meta+5", "Switch to tab 5";
        "app.tab6", "meta+6", "Switch to tab 6";
        "app.tab7", "meta+7", "Switch to tab 7";
        "app.tab8", "meta+8", "Switch to tab 8";
        "app.tab9", "meta+9", "Switch to tab 9";
    ]
    "Navigation" => [
        "app.back", "alt+left", "Navigate back";
        "app.forward", "alt+right", "Navigate forward";
        "app.macBack", "meta+[", "Navigate back (Mac)";
        "app.macForward", "meta+]", "Navigate forward (Mac)";
        "app.prev", "ctrl+o", "Navigate back (Vim)";
        "app.next", "ctrl+i", "Navigate forward (Vim)";
        "app.focusNext", "tab", "Focus navigation (Tab)";
        "app.focusPrev", "shift+tab", "Focus navigation (Shift+Tab)";
    ]
    "Logs and terminal" => [
        "logs.find", "meta+f", "Find";
        "logs.next", "enter", "Next match";
        "logs.prev", "shift+enter", "Previous match";
    ]
}

pub fn keycap(key: &str) -> String {
    let mac = cfg!(target_os = "macos");
    match key {
        "cmd" | "meta" if mac => "⌘",
        "cmd" if cfg!(windows) => "Win",
        "cmd" => "Super",
        "ctrl" if mac => "⌃",
        "meta" | "ctrl" => "Ctrl",
        "alt" if mac => "⌥",
        "alt" => "Alt",
        "shift" if mac => "⇧",
        "shift" => "Shift",
        "enter" if mac => "⏎",
        "enter" => "Enter",
        "space" => "Space",
        "tab" if mac => "⇥",
        "tab" => "Tab",
        "escape" => "Esc",
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "plus" => "+",
        _ => return key.to_uppercase(),
    }
    .to_owned()
}

fn chord(e: &KeyEvent) -> Option<String> {
    let key = match &e.key {
        Key::Text(s) if s.chars().count() == 1 => s.to_lowercase(),
        Key::Command(c) => c.to_lowercase().to_string(),
        Key::Function(n) => format!("f{n}"),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Enter => "enter".into(),
        Key::Tab => "tab".into(),
        Key::Escape => "escape".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        _ => return None,
    };
    let mut keys = String::new();
    if e.mods.ctrl {
        keys.push_str("ctrl+");
    }
    if e.mods.alt {
        keys.push_str("alt+");
    }
    if (e.mods.cmd || matches!(e.key, Key::Command(_)) || e.mods.logo)
        && (!e.mods.ctrl || e.mods.logo)
    {
        keys.push_str("cmd+");
    }
    if e.mods.shift {
        keys.push_str("shift+");
    }
    keys.push_str(match key.as_str() {
        " " => "space",
        "+" => "plus",
        _ => &key,
    });
    Some(keys)
}
fn matches_key(value: &str, input: &str) -> bool {
    if value == input {
        return true;
    }
    value.strip_prefix("meta+").is_some_and(|tail| {
        input.strip_prefix("cmd+") == Some(tail) || input.strip_prefix("ctrl+") == Some(tail)
    })
}
fn valid(value: &str) -> bool {
    if value.is_empty() || value.len() > 40 || value.chars().any(|c| c.is_control()) {
        return false;
    }
    let mut rest = value;
    for prefix in ["ctrl+", "alt+", "cmd+", "shift+"] {
        rest = rest.strip_prefix(prefix).unwrap_or(rest);
    }
    rest.chars().count() == 1
        || matches!(
            rest,
            "space"
                | "tab"
                | "left"
                | "right"
                | "down"
                | "up"
                | "pageup"
                | "pagedown"
                | "home"
                | "end"
                | "plus"
        )
        || rest
            .strip_prefix('f')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n))
}

#[derive(Default)]
pub struct Registry {
    pub custom: BTreeMap<String, String>,
    pub editing: Option<&'static str>,
    pub draft: String,
    captured: bool,
    pub confirm: Option<Confirmation>,
    last_s: Option<std::time::Instant>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Reset,
    Conflict,
}
impl Registry {
    pub fn restore(&mut self, data: &serde_json::Value) {
        self.custom.clear();
        for b in ALL {
            if let Some(keys) = data[b.id].as_str().filter(|v| valid(v) && *v != b.default) {
                self.custom.insert(b.id.into(), keys.into());
            }
        }
        self.cancel();
    }
    pub fn keys<'a>(&'a self, b: &Binding) -> &'a str {
        self.custom.get(b.id).map_or(b.default, String::as_str)
    }
    fn lookup(&self, scope: &str, keys: &str) -> Option<&'static str> {
        ALL.iter()
            .rev()
            .find(|b| b.id.starts_with(scope) && matches_key(self.keys(b), keys))
            .map(|b| b.id)
    }
    pub fn resolve(&self, scope: &str, e: &KeyEvent) -> Option<&'static str> {
        self.lookup(scope, &chord(e)?)
    }
    pub fn global(&mut self, e: &KeyEvent) -> Option<&'static str> {
        let prev = self.last_s.take();
        let k = chord(e)?;
        if k == "c"
            && prev.is_some_and(|t| t.elapsed().as_millis() < 700)
            && let Some(action) = self.lookup("app.", "s+c")
        {
            return Some(action);
        }
        if k == "s" {
            self.last_s = Some(std::time::Instant::now());
        }
        self.lookup("app.", &k)
    }
    pub fn begin(&mut self, b: &'static Binding) {
        self.draft = self.keys(b).to_owned();
        self.captured = false;
        self.editing = Some(b.id);
        self.confirm = None;
    }
    pub fn cancel(&mut self) {
        self.editing = None;
        self.captured = false;
        self.draft.clear();
        self.confirm = None;
        self.last_s = None;
    }
    pub fn conflicts(&self) -> Vec<&'static Binding> {
        if !self.captured || self.editing.is_none() || self.draft.is_empty() {
            return vec![];
        }
        ALL.iter()
            .filter(|b| {
                Some(b.id) != self.editing
                    && (matches_key(self.keys(b), &self.draft)
                        || matches_key(&self.draft, self.keys(b)))
            })
            .collect()
    }
    pub fn save(&mut self) {
        let Some(b) = ALL.iter().find(|b| Some(b.id) == self.editing) else {
            return;
        };
        if !valid(&self.draft) {
            return;
        }
        if self.confirm != Some(Confirmation::Conflict) && !self.conflicts().is_empty() {
            self.confirm = Some(Confirmation::Conflict);
            return;
        }
        if self.draft == self.keys(b) {
            self.cancel();
            return;
        }
        if self.draft == b.default {
            self.custom.remove(b.id);
        } else {
            self.custom.insert(b.id.into(), self.draft.clone());
        }
        self.cancel();
    }
    pub fn accept(&mut self) {
        match self.confirm {
            Some(Confirmation::Reset) => {
                self.custom.clear();
                self.cancel()
            }
            Some(Confirmation::Conflict) => self.save(),
            None => {}
        }
    }
    pub fn capture(&mut self, e: &KeyEvent) -> bool {
        if self.confirm.is_some() {
            match e.key {
                Key::Escape => self.confirm = None,
                Key::Enter => self.accept(),
                _ => {}
            }
            return true;
        }
        if self.editing.is_none() {
            return false;
        }
        match e.key {
            Key::Escape => self.cancel(),
            Key::Enter => self.save(),
            Key::Backspace | Key::Delete => self.draft.clear(),
            _ => {
                if let Some(value) = chord(e) {
                    self.captured = true;
                    self.draft = value
                }
            }
        }
        true
    }
}
