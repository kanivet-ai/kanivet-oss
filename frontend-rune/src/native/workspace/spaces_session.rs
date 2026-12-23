//! Spaces has a smaller, submit-only finder than the general Terminal panel.
//! It shares that panel's VT100 buffer, selection marks and transport.
use super::*;
use rune::{KeyEvent, Tx};
use std::sync::LazyLock;

const SCREEN: &str = "terminal-screen";
const FIELD: &str = "terminal-find";

fn logo(name: &'static str, svg: &'static str) -> Icon {
    // Use Electron's own SVG path/gradient data. Rune supplies the outer svg.
    let (_, body) = svg.split_once("</title>").expect("Spaces SVG title");
    Icon {
        name,
        view: 24.,
        body: body
            .trim_end()
            .strip_suffix("</svg>")
            .expect("Spaces SVG root"),
    }
}
static CODEX: LazyLock<Icon> = LazyLock::new(|| {
    logo(
        "kanivet-spaces-codex",
        include_str!("../../../../frontend/src/components/spaces/codex.svg"),
    )
});
static CLAUDE: LazyLock<Icon> = LazyLock::new(|| {
    logo(
        "kanivet-spaces-claude",
        include_str!("../../../../frontend/src/components/spaces/claude.svg"),
    )
});
static SHELL: Icon = Icon {
    name: "kanivet-spaces-shell",
    view: 16.,
    body: r#"<path d="M2 3l5 5-5 5m6 0h6" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CODE: Icon = Icon {
    name: "kanivet-spaces-code",
    view: 15.,
    body: r#"<path d="M3.5 5.5l-2 2 2 2m8-4 2 2-2 2m-2-7-4 10" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(super) fn program_icon(id: &str, p: P) -> El {
    let (id, icon) = match id {
        "codex" => (id, &*CODEX),
        "claude" => (id, &*CLAUDE),
        "" | "shell" => ("shell", &SHELL),
        _ => (id, &CODE),
    };
    pic(icon, 14., p.sub).help(id.to_owned())
}

pub(super) fn program_button(key: &str, id: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .h(29.)
        .px(12.)
        .gap(7.)
        .fill(p.ctrl)
        .child(program_icon(id, p))
        .child(label(title, 12.5, 500., p.fg))
}

pub(super) fn short_path(path: &str) -> String {
    if path.is_empty() {
        return "~".into();
    }
    if let Some(home) = path
        .strip_prefix("/Users/")
        .or_else(|| path.strip_prefix("/home/"))
    {
        let user = home.split('/').next().unwrap_or_default();
        if !user.is_empty() {
            return format!("~{}", &home[user.len()..]);
        }
    }
    path.to_owned()
}

fn program_title<'a>(session: &'a Value, fallback: &'a str) -> &'a str {
    match val(session, "program") {
        "" | "shell" => match val(session, "title") {
            "" => fallback,
            s => s,
        },
        "codex" => "Codex",
        "claude" => "Claude Code",
        other => other,
    }
}

fn set_find(s: &mut Workspace, tx: &mut Tx, open: bool) {
    let f = &mut s.panel;
    let Some(t) = f.console.as_mut() else { return };
    f.space.session.menu = false;
    if t.find.is_some() != open {
        f.space.session.draft = TextEdit::default();
        t.toggle_find();
        if let Some(find) = t.find.as_mut() {
            find.spaces = true;
        }
    }
    tx.focus_when_shown(if open { FIELD } else { SCREEN }, false);
}

fn submit(s: &mut Workspace, previous: bool) {
    let f = &mut s.panel;
    let Some(t) = f.console.as_mut() else { return };
    let Some(find) = t.find.as_mut() else { return };
    let query = &f.space.session.draft.text;
    if &find.query.text == query {
        t.move_find(previous);
    } else {
        find.query = TextEdit::new(query);
        // A new search selects its first result. Shift+Enter should select the last.
        t.refresh_find(true);
        if previous {
            t.move_find(true);
        }
    }
}

fn route(s: &mut Workspace, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.panel.space.session.menu {
        return false;
    }
    let Some(t) = s.panel.console.as_mut() else {
        return false;
    };
    let command = e.is_command('f') && (!e.mods.ctrl || e.mods.shift)
        || (e.mods.cmd && !e.mods.ctrl || e.mods.ctrl && e.mods.shift)
            && matches!(&e.key, Key::Text(s) if s.eq_ignore_ascii_case("f"));
    if command {
        set_find(s, tx, true);
        return true;
    }
    if t.find.is_some() {
        if e.key == Key::Escape {
            set_find(s, tx, false);
            return true;
        }
        if tx.focused() == Some(FIELD) && e.key == Key::Enter {
            submit(s, e.mods.shift);
            return true;
        }
        return false;
    }
    tx.focused() == Some(SCREEN) && t.screen_key(e)
}

fn finder(s: &Workspace, find: &console::search::Find, p: P) -> El {
    let input = field(
        &s.panel.space.session.draft,
        FIELD,
        "Find in terminal",
        p,
        34.,
    )
    .on_mount_any(|tx| tx.focus(FIELD, false))
    .on_edit(|s: &mut Workspace| &mut s.panel.space.session.draft);
    let mut popup = row()
        .key("terminal-find-bar")
        .w(250.)
        .h(46.)
        .min_w(0.)
        .shrink()
        .center_y()
        .gap(7.)
        .padding(5.)
        .fill(p.card)
        .radius(9.)
        .child(
            row()
                .grow(1.)
                .min_w(0.)
                .h(36.)
                .px(10.)
                .center_y()
                .fill(p.hover)
                .radius(8.)
                .border(1., p.line)
                .child(input),
        )
        .child(
            area("find-close", "Close search", p)
                .size(31., 27.)
                .center()
                .child(pic(&i::X, 15., p.fg))
                .on_press(|s: &mut Workspace, tx: &mut Tx| set_find(s, tx, false)),
        );
    if let Some(key) = find.refresh_key() {
        popup = popup.child(
            el().absolute(0., 0.)
                .key(key)
                .on_mount(|s: &mut Workspace, _| {
                    if let Some(t) = s.panel.console.as_mut() {
                        t.refresh_find(false);
                    }
                }),
        );
    }
    row()
        .absolute(0., 38.)
        .w_full()
        .px(10.)
        .child(space())
        .child(popup)
}

fn menu(s: &Workspace, t: &console::Terminal, session: &Value, p: P) -> El {
    let addr = t.container.clone();
    let pinned = session["pinned"] == true;
    let mut items = col()
        .key("space-session-menu")
        .w(196.)
        .padding(5.)
        .fill(p.card)
        .border(1., p.line)
        .radius(9.)
        .role("dialog")
        .label("Session actions")
        .modal(true, |s: &mut Workspace| s.panel.space.session.menu = false)
        .on_key_preview(|s: &mut Workspace, e: &KeyEvent, tx: &mut Tx| {
            let keys = [
                "session-pin",
                "detach-space",
                "scroll-up",
                "scroll-down",
                "copy-screen",
            ];
            if matches!(e.key, Key::Up | Key::Down) {
                let i = keys
                    .iter()
                    .position(|k| Some(*k) == tx.focused())
                    .unwrap_or_default();
                let step = if e.key == Key::Up { keys.len() - 1 } else { 1 };
                tx.focus(keys[(i + step) % keys.len()], false);
                return true;
            }
            if e.key == Key::Escape {
                s.panel.space.session.menu = false;
                tx.focus_when_shown(SCREEN, false);
                return true;
            }
            false
        });
    let item = |key: &str, title: &str, icon| {
        area(key, title, p)
            .h(30.)
            .w_full()
            .px(8.)
            .gap(7.)
            .child(pic(icon, 14., p.sub))
            .child(label(title, 12.5, 400., p.fg))
    };
    items = items
        .child(
            item(
                "session-pin",
                if pinned { "Unpin" } else { "Pin session" },
                &i::PIN,
            )
            .disabled(s.panel.pending.is_some() || session.is_null())
            .on_press(move |s: &mut Workspace| {
                s.panel.space.session.menu = false;
                s.change_space(json!({"action":"pin", "address":addr, "pinned":!pinned}));
            }),
        )
        .child(
            item("detach-space", "Park tab", &i::HIDE)
                .help("Detach and keep running")
                .on_press(|s: &mut Workspace| {
                    s.panel.console = None;
                    s.panel.space.session = Default::default();
                    s.panel_load();
                }),
        );
    for (key, title, icon, delta) in [
        ("scroll-up", "Page up", &i::UP_MATCH, 15),
        ("scroll-down", "Page down", &i::DOWN_MATCH, -15),
    ] {
        items = items.child(item(key, title, icon).on_press(move |s: &mut Workspace| {
            s.panel.space.session.menu = false;
            if let Some(t) = s.panel.console.as_mut() {
                t.scroll(delta);
            }
        }));
    }
    items = items.child(item("copy-screen", "Copy screen", &i::COPY).on_press(
        |s: &mut Workspace, tx: &mut Tx| {
            s.panel.space.session.menu = false;
            if let Some(t) = &s.panel.console {
                tx.copy(t.parser.screen().contents());
            }
        },
    ));
    row()
        .absolute(0., 32.)
        .w_full()
        .pr(41.)
        .child(space())
        .child(items)
}

pub(super) fn pane(s: &Workspace, t: &console::Terminal, p: P) -> El {
    let f = &s.panel;
    let session = list(&f.data, "terminals")
        .iter()
        .find(|it| val(it, "address") == t.container)
        .unwrap_or(&Value::Null);
    let cwd = val(session, "cwd");
    let machine = val(session, "machine");
    let mut header = row()
        .key("space-session-path")
        .w_full()
        .h(32.)
        .px(12.)
        .gap(7.)
        .center_y()
        .fill(p.bg)
        .child(program_icon(val(session, "program"), p).key("space-session-icon"))
        .child(
            label(program_title(session, &t.container), 12., 550., p.fg)
                .key("space-session-program"),
        )
        .child(
            label(short_path(cwd), 12., 400., p.sub)
                .help(cwd.to_owned())
                .grow(1.)
                .key("space-session-cwd"),
        );
    if !machine.is_empty() {
        header = header.child(label(machine, 12., 400., p.sub).key("space-session-machine"));
    }
    header = header
        .child(
            area("space-session-actions", "Session actions", p)
                .help("Session actions")
                .size(22., 22.)
                .center()
                .child(pic(&i::MORE, 14., p.sub))
                .on_press(|s: &mut Workspace, tx: &mut Tx| {
                    s.panel.space.session.menu = true;
                    tx.focus_when_shown("session-pin", false);
                }),
        )
        .child(
            area("terminal-search", "Find in terminal", p)
                .help("Find in terminal")
                .size(22., 22.)
                .center()
                .child(pic(&i::SEARCH, 14., p.sub))
                .on_press(|s: &mut Workspace, tx: &mut Tx| {
                    let open = s.panel.console.as_ref().is_some_and(|t| t.find.is_none());
                    set_find(s, tx, open);
                }),
        );
    let surface = terminal_view::surface(s, t, f.terminals.focus, p)
        .on_mount_any(|tx| tx.focus(SCREEN, false));
    let mut host = fill()
        .key("space-session-pane")
        .gap(0.)
        .on_key_preview(route)
        .child(header)
        .child(surface);
    if !t.ready {
        let connecting = t.status == "Connecting…";
        let mut status = bar().px(12.).child(
            label(
                if connecting {
                    "Connecting to session…"
                } else {
                    &t.status
                },
                12.5,
                400.,
                p.orange,
            )
            .grow(1.),
        );
        if !connecting {
            let addr = t.container.clone();
            status = status.child(button("reconnect", "Reconnect", p).on_press(
                move |s: &mut Workspace| {
                    s.panel.space.session = Default::default();
                    s.begin_terminal(addr.clone())
                },
            ));
        }
        host = host.child(status);
    }
    if let Some(find) = &t.find {
        host = host.child(finder(s, find, p));
    }
    if f.space.session.menu {
        host = host.child(menu(s, t, session, p));
    }
    host
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::transport::{Input, Output};
    use crate::tests::{click, settle, setup};
    use std::sync::mpsc::Receiver;
    type Rt = rune::Runtime<Workspace>;

    fn fixture() -> (Rt, Receiver<Input>) {
        let mut rt = setup("pods");
        click(&mut rt, "spaces");
        let (term, rx) = console::Terminal::space_fixture("node/t2");
        rt.update(move |s, _| {
            s.panel.data = json!({"terminals":[
                {"address":"t1","program":"shell","title":"Wrong session"},
                {"address":"node/t2","machine":"node","cwd":"/home/user/dir","program":"claude","title":"Task"}
            ]});
            s.panel.console = Some(term);
        });
        settle(&mut rt);
        rt.update(|s, _| {
            s.panel.terminal_output(
                7,
                Output::Bytes(
                    format!(
                        "\x1b[32mHELLO\x1b[0m\r\n{}hello hello",
                        "line\r\n".repeat(90)
                    )
                    .into_bytes(),
                ),
            )
        });
        settle(&mut rt);
        for m in rx.try_iter() {
            assert!(matches!(m, Input::Size(..)));
        }
        (rt, rx)
    }

    fn key(rt: &mut Rt, key: impl Into<KeyEvent>) {
        rt.key(key.into());
        settle(rt);
    }
    fn focused(rt: &Rt, key: &str) -> bool {
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some(key) && e.focused)
    }
    fn status(rt: &Rt) -> String {
        rt.state
            .panel
            .console
            .as_ref()
            .unwrap()
            .find
            .as_ref()
            .unwrap()
            .status()
    }

    #[test]
    fn session_header_matches_program_path_and_find_geometry() {
        let (mut rt, rx) = fixture();
        let data = rt.elements();
        let entry = |key| data.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        assert_eq!(
            entry("space-session-program").text.as_deref(),
            Some("Claude Code")
        );
        assert_eq!(entry("space-session-cwd").text.as_deref(), Some("~/dir"));
        assert_eq!(entry("space-session-machine").text.as_deref(), Some("node"));
        assert_eq!(&entry("space-session-icon").rect[2..], &[14., 14.]);
        let [x, y, w, h] = entry("space-session-path").rect;
        assert_eq!(h, 32.);
        click(&mut rt, "terminal-search");
        assert!(focused(&rt, FIELD));
        assert!(rt.find("find-regex").is_none());
        let [left, top, width, _] = rt
            .elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("terminal-find-bar"))
            .unwrap()
            .rect;
        assert!((top - y - 38.).abs() < 1. && (x + w - left - width - 10.).abs() < 1.);
        click(&mut rt, "find-close");
        assert!(focused(&rt, SCREEN));
        click(&mut rt, "space-session-actions");
        assert!(rt.find("detach-space").is_some());
        rt.update(|s, _| {
            assert!(!s.panel_key(&KeyEvent::from(Key::Text("ignored".into()))));
        });
        key(&mut rt, Key::Escape);
        assert!(rt.find("space-session-menu").is_none());
        assert_eq!(rt.state.operation_id, 0);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn session_search_navigation_is_submit_only_and_local() {
        let (mut rt, rx) = fixture();
        click(&mut rt, SCREEN);
        let mut shortcut = KeyEvent::from(Key::Text("F".into()));
        shortcut.mods.shift = true;
        shortcut.mods.ctrl = true;
        key(&mut rt, shortcut);
        assert!(focused(&rt, FIELD));
        key(&mut rt, Key::Text("hello".into()));
        assert_eq!(status(&rt), "");
        assert_eq!(
            rt.state
                .panel
                .console
                .as_ref()
                .unwrap()
                .parser
                .screen()
                .scrollback(),
            0
        );
        let mut prev = KeyEvent::from(Key::Enter);
        prev.mods.shift = true;
        key(&mut rt, prev.clone());
        assert_eq!(status(&rt), "3/3");
        key(&mut rt, Key::Enter);
        assert_eq!(status(&rt), "1/3");
        assert!(
            rt.state
                .panel
                .console
                .as_ref()
                .unwrap()
                .parser
                .screen()
                .scrollback()
                > 0
        );
        key(&mut rt, prev);
        assert_eq!(status(&rt), "3/3");
        rt.update(|s, _| {
            s.panel
                .terminal_output(7, Output::Bytes(b" hello".to_vec()))
        });
        settle(&mut rt);
        assert_eq!(status(&rt), "3/4");
        key(&mut rt, Key::Text(".+".into()));
        key(&mut rt, Key::Enter);
        assert_eq!(status(&rt), "No results");
        key(&mut rt, Key::Escape);
        assert!(focused(&rt, SCREEN));
        assert!(rt.state.panel.console.as_ref().unwrap().find.is_none());
        key(&mut rt, Key::Command('f'));
        assert!(focused(&rt, FIELD));
        assert!(rt.state.panel.space.session.draft.text.is_empty());
        click(&mut rt, "terminal-search");
        assert!(rt.find(FIELD).is_none());
        assert!(rx.try_recv().is_err());
        assert_eq!(rt.state.operation_id, 0);
    }

    #[test]
    fn session_program_assets_and_home_prefixes() {
        assert!(CODEX.body.contains("linearGradient"));
        assert!(CLAUDE.body.contains("#D97757"));
        assert_ne!(SHELL.body, CODE.body);
        for (program, title) in [
            ("shell", "Task"),
            ("codex", "Codex"),
            ("claude", "Claude Code"),
            ("tool", "tool"),
        ] {
            assert_eq!(
                program_title(&json!({"program":program,"title":"Task"}), "t1"),
                title
            );
        }
        for (path, expected) in [
            ("", "~"),
            ("/Users/alex", "~"),
            ("/home/alex/project", "~/project"),
            ("/Users//x", "/Users//x"),
            ("/root/a", "/root/a"),
        ] {
            assert_eq!(short_path(path), expected);
        }
    }
}
