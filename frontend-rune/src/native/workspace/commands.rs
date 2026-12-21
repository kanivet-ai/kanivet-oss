use super::*;

// Results refer to the open watch and its UID. A name can be reused between
// rendering the palette and selecting a row.
pub(crate) enum Command {
    Kind(Kind),
    Resource(Id, String, String),
    Switch,
    Compare,
    Cluster(String),
}
impl Command {
    pub(crate) fn run(&self, s: &mut Workspace) {
        s.commands = None;
        match self {
            Self::Compare => s.compare_empty(),
            Self::Switch => s.pick(Picker::Cluster),
            Self::Cluster(name) => {
                s.pick(Picker::Cluster);
                s.choose(name)
            }
            Self::Kind(kind) => s.category(*kind),
            Self::Resource(id, key, uid) => {
                if s.grid.pane_of(*id).is_some()
                    && s.list(*id)
                        .inventory
                        .rows
                        .get(key)
                        .is_some_and(|row| &row.uid == uid)
                {
                    s.record();
                    s.select_from(*id, key);
                } else {
                    s.notice = Some("The original resource is no longer available.".into())
                }
            }
        }
    }
}
pub(crate) fn commands(s: &Workspace) -> Vec<Command> {
    let Some(input) = &s.commands else {
        return vec![];
    };
    let q = input.text.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    if let Some(cmd) = q.strip_prefix('>') {
        let term = cmd.trim();
        if let Some(sub) = term.strip_prefix("switch cluster ") {
            return s
                .desk
                .clusters
                .iter()
                .filter(|n| n.to_lowercase().contains(sub))
                .cloned()
                .map(Command::Cluster)
                .collect();
        }
        let mut result = Vec::new();
        if "switch cluster".contains(term) {
            result.push(Command::Switch);
        }
        if "compare resources".contains(term) {
            result.push(Command::Compare);
        }
        return result;
    }
    let mut results: Vec<_> = KINDS
        .into_iter()
        .filter(|k| k.1.contains(&q))
        .map(Command::Kind)
        .collect();
    if "compare resources".starts_with(&q) {
        results.push(Command::Compare);
    }
    let mut lists = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    for id in s
        .grid
        .active()
        .into_iter()
        .chain(s.grid.leaves.values().flat_map(|l| l.tabs.iter().copied()))
    {
        let d = s.list(id);
        if !lists.insert(id) {
            continue;
        }
        for key in d.inventory.visible.iter() {
            let item = &d.inventory.rows[key];
            if item.matches_search(&q) && seen.insert((d.current().kind.1, key.as_str())) {
                results.push(Command::Resource(id, key.clone(), item.uid.clone()));
                if results.len() >= 100 {
                    return results;
                }
            }
        }
    }
    results
}
fn dismiss(s: &mut Workspace) {
    s.commands = None;
    s.shortcuts_open = false
}
pub(super) fn modal(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let width = (w - 32.).clamp(120., 660.);
    let mut content = col()
        .key(if s.shortcuts_open {
            "shortcut-panel"
        } else {
            "command-palette"
        })
        .absolute((w - width) * 0.5, h * 0.15)
        .role("dialog")
        .modal(true, dismiss)
        .w(width)
        .radius(13.)
        .clip_rounded(13.)
        .fill(if p.dark { rgb(0x323235) } else { rgb(0xfafafa) })
        .box_shadow(tab_shadow(true, p));
    if let Some(input) = &s.commands {
        content = content.child(
            row()
                .w_full()
                .h(56.5)
                .center_y()
                .gap(12.)
                .px(18.)
                .child(pic(&i::SEARCH, 22., p.sub))
                .child(
                    text_input(input, TextStyle::new(22., 400.))
                        .key("command-input")
                        .on_key_preview(
                            |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                                if !matches!(
                                    e.key,
                                    Key::Up | Key::Down | Key::Escape | Key::Enter | Key::Tab
                                ) {
                                    return false;
                                }
                                let used = s.key(e);
                                if matches!(e.key, Key::Up | Key::Down) {
                                    tx.scroll_into_view(format!("command-{}", s.command_index));
                                }
                                used
                            },
                        )
                        .single_line()
                        .grow(1.)
                        .min_w(0.)
                        .h(42.)
                        .pt(8.)
                        .px(0.)
                        .color(p.fg)
                        .placeholder("Find anything by name, kind or label…", p.dim)
                        .label("Search")
                        .on_mount_any(|tx| tx.focus("command-input", false))
                        .on_input_change(|s: &mut Workspace, _| s.command_index = 0)
                        .on_edit_opt(|s: &mut Workspace| s.commands.as_mut()),
                ),
        );
        let commands = commands(s);
        if !commands.is_empty() {
            let mut list = col()
                .w_full()
                .h((commands.len() as f32 * 38.).min((h * 0.58).max(38.)))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                });
            for (ix, action) in commands.into_iter().enumerate() {
                let (title, context) = match &action {
                    Command::Kind(k) => (k.0.into(), "Resources".to_string()),
                    Command::Compare => (
                        "Compare resources".into(),
                        "Compare two resources or check for drift".into(),
                    ),
                    Command::Switch => (
                        "switch cluster".into(),
                        "Quickly change the active cluster".into(),
                    ),
                    Command::Cluster(name) => (name.clone(), "Cluster".into()),
                    Command::Resource(id, key, _) => {
                        let d = s.list(*id);
                        let row = &d.inventory.rows[key];
                        (
                            row.name.clone(),
                            format!("{} · {}", d.current().kind.3, row.ns),
                        )
                    }
                };
                list = list.child(
                    area(format!("command-{ix}"), &title, p)
                        .w_full()
                        .h(38.)
                        .px(18.)
                        .center_y()
                        .fill(if ix == s.command_index {
                            p.blue.alpha(0.25)
                        } else {
                            CLEAR
                        })
                        .child(label(title, 14., 500., p.fg))
                        .child(space())
                        .child(label(context, 12., 400., p.sub))
                        .on_press(move |s: &mut Workspace| action.run(s)),
                );
            }
            content = content.child(hline(p)).child(list)
        } else if !input.text.trim().is_empty() {
            content = content.child(
                label("No matches in the open resource lists", 13., 400., p.sub)
                    .h(36.)
                    .px(18.),
            )
        }
        let mut footer = row().h(32.5).w_full().center_y().px(18.).gap(18.);
        for hint in ["↑↓ Navigate", "↵ Select", "⇥ Ask AI", "esc Close"] {
            footer = footer.child(label(hint, 11., 400., p.sub))
        }
        content = content.child(hline(p)).child(footer)
    } else {
        content = content.child(
            row()
                .h(46.)
                .center_y()
                .w_full()
                .px(18.)
                .child(label("Keyboard shortcuts", 16., 600., p.fg))
                .child(space())
                .child(tool("close-shortcuts", "Close", &i::X, p).on_press(dismiss)),
        );
        for (keys, description) in [
            ("⌘K", "Search"),
            ("⌘T", "New tab"),
            ("⌘W", "Close tab"),
            ("⌘R", "Refresh"),
            ("⌘F", "Find"),
            ("⌘[ / ⌘]", "Back / Forward"),
            ("↵ / ⇧↵", "Next / Previous match"),
            ("esc", "Close"),
        ] {
            content = content.child(
                row()
                    .w_full()
                    .px(18.)
                    .h(32.)
                    .center_y()
                    .child(label(description, 13., 400., p.fg))
                    .child(space())
                    .child(label(keys, 13., 500., p.sub)),
            )
        }
    }
    el().absolute(0., 0.)
        .size(w, h)
        .fill(rgb(0x000000).alpha(0.38))
        .on_background_press(dismiss)
        .child(content)
}
