//! ResourceList's center tabs share one menu, scoped by pane and tab family.
use super::*;

// TabContextMenu is portalled to body and inherits a line height of 1.4.
const ROW: f32 = 13. * 1.4 + 10.;
const ITEMS: [(&str, &str, &str); 8] = [
    ("tab-close", "Close", "⌘W"),
    ("tab-close-others", "Close Others", "⌥⌘T"),
    ("tab-close-right", "Close to the Right", ""),
    ("tab-close-all", "Close All", "⌘⇧W"),
    ("tab-split-up", "Split Up", "⌘R ⌘\\"),
    ("tab-split-down", "Split Down", ""),
    ("tab-split-left", "Split Left", ""),
    ("tab-split-right", "Split Right", ""),
];

pub(super) fn page_trigger(el: El, tab: Menu, active: bool) -> El {
    el.role("tab")
        .checked(active)
        .tab_index(if active { 0 } else { -1 })
        .tab_always(true)
        .on_secondary_press(move |s: &mut Workspace, pos, _| {
            if pane_of(s, tab).is_some() {
                s.menu = Some((tab, pos.x, pos.y))
            }
        })
}

fn pane_of(s: &Workspace, tab: Menu) -> Option<Id> {
    match tab {
        Menu::List(id) => s.grid.pane_of(id),
        Menu::CenterTopology(id)
            if s.topology_on(id)
                || s.grid.topology.as_ref().is_some_and(|t| t.graph.pane == id) =>
        {
            Some(id)
        }
        Menu::CenterComparison(id)
            if s.comparison_on(id)
                || s.grid
                    .comparison
                    .as_ref()
                    .is_some_and(|t| t.comparison.pane == id) =>
        {
            Some(id)
        }
        Menu::CenterNetwork(id) if s.network_pane() == Some(id) => Some(id),
        Menu::CenterImage(id) => s.grid.images.get(&id).map(|t| t.pane),
        Menu::CenterDetail(id) if s.grid.detail_tab.as_ref().is_some_and(|b| b.id == id) => {
            s.detail_pane()
        }
        Menu::CenterStream(id) if s.logging() && s.grid.streams.iter().any(|t| t.id == id) => {
            s.grid.centered
        }
        _ => None,
    }
}

fn tabs(s: &Workspace, pane: Id) -> Vec<Menu> {
    let Some(leaf) = s.grid.leaves.get(&pane) else {
        return vec![];
    };
    let mut entries: Vec<_> = leaf.tabs.iter().copied().map(Menu::List).collect();
    for tab in [
        Menu::CenterTopology(pane),
        Menu::CenterComparison(pane),
        Menu::CenterNetwork(pane),
    ] {
        if pane_of(s, tab) == Some(pane) {
            entries.push(tab)
        }
    }
    entries.extend(
        s.grid
            .images
            .values()
            .filter(|t| t.pane == pane)
            .map(|t| Menu::CenterImage(t.id)),
    );
    if let Some(b) = &s.grid.detail_tab
        && s.detail_pane() == Some(pane)
    {
        entries.push(Menu::CenterDetail(b.id));
    }
    if s.logging() && s.grid.centered == Some(pane) {
        entries.extend(s.grid.streams.iter().map(|t| Menu::CenterStream(t.id)));
    }
    entries
}

fn key(s: &Workspace, target: Menu) -> String {
    match target {
        Menu::List(id) => key_in(id, "active-list"),
        Menu::CenterTopology(_) => "topology-tab".into(),
        Menu::CenterComparison(_) => "compare-tab".into(),
        Menu::CenterNetwork(_) => "network-tab".into(),
        Menu::CenterImage(id) => format!("image-tab-{id}"),
        Menu::CenterDetail(_) => "center-detail".into(),
        Menu::CenterStream(id) if s.grid.logs == id => "center-log".into(),
        Menu::CenterStream(id) => format!("stream-{id}"),
        _ => unreachable!(),
    }
}

fn activate(s: &mut Workspace, target: Menu) {
    let Some(pane) = pane_of(s, target) else {
        return;
    };
    match target {
        Menu::List(id) => {
            if !s.park_network_in(pane) {
                return;
            }
            s.park_comparison();
            s.park_topology();
            s.grid.focus_list(id);
        }
        Menu::CenterTopology(_) => s.resume_topology(pane),
        Menu::CenterComparison(_) => s.resume_comparison(pane),
        Menu::CenterNetwork(_) => s.resume_network(pane),
        Menu::CenterImage(id) => s.focus_image(id),
        Menu::CenterDetail(_) => {
            if let Some(b) = s.grid.detail_tab.clone() {
                s.open_center_detail(&b)
            }
        }
        Menu::CenterStream(id) => {
            if !s.park_network_in(pane) {
                return;
            }
            s.park_comparison();
            s.park_topology();
            s.grid.focus = pane;
            s.activate_stream(id);
        }
        _ => {}
    }
}

// Radix Tabs uses horizontal automatic activation and loops within the strip.
// Pin, close, search and split controls keep their own keyboard behavior.
pub(super) fn navigate(s: &mut Workspace, pane: Id, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if s.menu.is_some()
        || s.desk.picker.is_some()
        || s.commands.is_some()
        || e.mods.ctrl
        || e.mods.alt
        || e.mods.cmd
        || e.mods.logo
        || e.mods.shift
    {
        return false;
    }
    let Some(focused) = tx.focused() else {
        return false;
    };
    let entries = tabs(s, pane);
    let Some(at) = entries.iter().position(|&entry| key(s, entry) == focused) else {
        return false;
    };
    let n = entries.len();
    let next = match &e.key {
        Key::Left => (at + n - 1) % n,
        Key::Right => (at + 1) % n,
        Key::Home | Key::PageUp => 0,
        Key::End | Key::PageDown => n - 1,
        Key::Enter => at,
        Key::Text(s) if s == " " => at,
        _ => return false,
    };
    let target = entries[next];
    activate(s, target);
    let key = key(s, target);
    tx.focus_when_shown(key.clone(), true);
    tx.scroll_into_view(key);
    true
}

fn run(s: &mut Workspace, pane: Id, tab: Menu, action: usize) {
    if s.menu.take().map(|m| m.0) != Some(tab) || pane_of(s, tab) != Some(pane) {
        return;
    }
    if action >= 4 {
        // useTabManagement dispatches only direction, without a before flag.
        s.split(pane, action == 4 || action == 5);
        return;
    }
    // Comparison, topology and image pages are resource list tabs in Electron.
    let same_family = |candidate: &Menu| match tab {
        Menu::CenterDetail(_) => matches!(candidate, Menu::CenterDetail(_)),
        Menu::CenterStream(_) => matches!(candidate, Menu::CenterStream(_)),
        _ => matches!(
            candidate,
            Menu::List(_)
                | Menu::CenterTopology(_)
                | Menu::CenterComparison(_)
                | Menu::CenterNetwork(_)
                | Menu::CenterImage(_)
        ),
    };
    let peers: Vec<_> = tabs(s, pane).into_iter().filter(same_family).collect();
    let Some(at) = peers.iter().position(|&t| t == tab) else {
        return;
    };
    for (index, target) in peers.into_iter().enumerate() {
        let close = match action {
            0 => index == at,
            1 => index != at,
            2 => index > at,
            3 => true,
            _ => false,
        };
        if !close {
            continue;
        }
        match target {
            Menu::List(id) => s.close_list(id),
            Menu::CenterTopology(_) if s.topology_on(pane) => s.panel_close(),
            Menu::CenterTopology(_) => s.grid.topology = None,
            Menu::CenterComparison(_) if s.comparison_on(pane) => s.panel_close(),
            Menu::CenterComparison(_) => s.grid.comparison = None,
            Menu::CenterNetwork(_) => s.close_network(pane),
            Menu::CenterImage(id) => {
                s.grid.images.remove(&id);
            }
            Menu::CenterDetail(_) => {
                if let Some(b) = s.grid.detail_tab.clone() {
                    s.close_detail(&b)
                }
            }
            Menu::CenterStream(id) => s.close_stream(id),
            _ => {}
        }
    }
    // A parked page may be the only remaining tab in a split.
    if s.grid
        .leaves
        .get(&pane)
        .is_some_and(|leaf| leaf.active.is_none())
        && !s.topology_on(pane)
        && !s.comparison_on(pane)
        && !s.network_on(pane)
        && s.grid.image_on(pane).is_none()
        && s.grid.centered != Some(pane)
    {
        if let Some(remaining) = tabs(s, pane).first() {
            activate(s, *remaining);
        } else {
            s.grid.close_empty(pane)
        }
    }
}

pub(super) fn popup(s: &Workspace, p: P, tab: Menu, x: f32, y: f32, w: f32, h: f32) -> El {
    let Some(pane) = pane_of(s, tab) else {
        return el();
    };
    let mw = 200.;
    let mh = (ROW * ITEMS.len() as f32 + 21.).min((h - 10.).max(1.));
    let mut rows = col().w_full();
    for (index, (id, name, hint)) in ITEMS.into_iter().enumerate() {
        if index == 4 {
            rows = rows.child(col().w_full().py(5.).px(8.).child(el().w_full().h(1.).fill(
                if p.dark {
                    WHITE.alpha(0.08)
                } else {
                    Color::BLACK.alpha(0.08)
                },
            )));
        }
        let mut item = area(id, name, p)
            .role("menuitem")
            .w_full()
            .h(ROW)
            .px(10.)
            .hover_group()
            .hover(p.blue)
            .child(label(name, 13., 400., p.fg).group_color(WHITE).grow(1.));
        if !hint.is_empty() {
            item = item.child(label(hint, 12., 400., p.dim).group_color(WHITE.alpha(0.76)));
        }
        rows = rows.child(item.on_press(move |s: &mut Workspace| run(s, pane, tab, index)));
    }
    let close = |s: &mut Workspace| s.menu = None;
    let popup = col()
        .key("popup")
        .role("menu")
        .absolute(
            x.clamp(5., (w - mw - 5.).max(5.)),
            y.clamp(5., (h - mh - 5.).max(5.)),
        )
        .modal(true, close)
        .on_key_preview(|s: &mut Workspace, e, _| {
            if e.key == Key::Escape {
                s.menu = None;
                true
            } else {
                false
            }
        })
        .size(mw, mh)
        .radius(10.)
        .padding(5.)
        .backdrop_blur(30.)
        .fill(rgb(if p.dark { 0x323235 } else { 0xf6f6f7 }).alpha(0.92))
        .box_shadow(rune::Shadow {
            y: 24.,
            blur: 60.,
            spread: -10.,
            color: Color::BLACK.alpha(if p.dark { 0.7 } else { 0.35 }),
            ..Default::default()
        })
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.12)
            } else {
                Color::BLACK.alpha(0.15)
            },
            ..Default::default()
        })
        .child(
            fill()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(rows),
        );
    el().absolute(0., 0.)
        .size(w, h)
        .on_background_press(close)
        .child(popup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::{Env, KeyEvent, Runtime};
    type Rt = Runtime<Workspace>;
    fn rt(compact: bool) -> Rt {
        if !compact {
            return setup("pods");
        }
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", false);
        let mut rt = Runtime::new(s, crate::view::render, (900., 560.), Env::new(false, 1.));
        rt.frame(0.);
        settle(&mut rt);
        rt
    }
    fn right_click(rt: &mut Rt, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        settle(rt);
    }
    fn open(rt: &mut Rt, name: &str, menu: Menu) {
        right_click(rt, name);
        assert_eq!(rt.state.menu.map(|m| m.0), Some(menu), "{name}");
        for (key, _, _) in ITEMS {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
    }
    fn three_tabs(rt: &mut Rt) {
        click(rt, "pin-list");
        click(rt, "deployments");
        click(rt, "list-1-pin-list");
        click(rt, "statefulsets");
        assert_eq!(rt.state.grid.leaves[&0].tabs, [2, 1, 0]);
    }

    #[test]
    fn tab_context_actions_are_pane_scoped() {
        for (entry, expected) in [
            ("tab-close", vec![2, 0]),
            ("tab-close-others", vec![1]),
            ("tab-close-right", vec![2, 1]),
            ("tab-close-all", vec![]),
        ] {
            let mut rt = setup("pods");
            three_tabs(&mut rt);
            rt.update(|s, _| {
                s.split(0, true);
                s.open_list(POD);
                s.grid.focus_list(2);
            });
            settle(&mut rt);
            let other = rt.state.grid.leaves[&3].active.unwrap();
            let subscription = rt.state.list(other).watch_id;
            open(&mut rt, "list-1-active-list", Menu::List(1));
            assert_eq!(rt.state.grid.active(), Some(2));
            click(&mut rt, entry);
            assert!(rt.state.menu.is_none());
            assert_eq!(rt.state.grid.leaves[&0].tabs, expected, "{entry}");
            assert_eq!(rt.state.grid.leaves[&3].active, Some(other));
            assert_eq!(rt.state.list(other).watch_id, subscription);
            assert!(rt.state.desk.tx.is_none());
        }
    }

    #[test]
    fn tab_split_entries_and_dismissal() {
        for compact in [false, true] {
            let mut rt = rt(compact);
            let watch = rt.state.desk.watch_id;
            open(&mut rt, "active-list", Menu::List(0));
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.state.menu.is_none());
            open(&mut rt, "active-list", Menu::List(0));
            rt.pointer_down(35., 160.);
            rt.pointer_up(35., 160.);
            settle(&mut rt);
            assert!(rt.state.menu.is_none());
            for (index, (action, _, _)) in ITEMS.into_iter().enumerate().skip(4) {
                open(&mut rt, "active-list", Menu::List(0));
                click(&mut rt, action);
                assert!(
                    matches!(&rt.state.grid.root,Node::Split{horizontal,..} if *horizontal==(index<6))
                );
                assert_eq!(rt.state.grid.leaves.len(), 2);
                assert!(rt.state.menu.is_none());
                let close = key_in(rt.state.grid.focus, "close-pane");
                click(&mut rt, &close);
                assert_eq!(rt.state.grid.leaves.len(), 1);
                assert_eq!(rt.state.desk.watch_id, watch);
            }
        }
    }

    #[test]
    fn tab_keyboard_and_hit_targets() {
        for compact in [false, true] {
            let mut rt = rt(compact);
            for name in ["pin-list", "close-list"] {
                right_click(&mut rt, name);
                assert!(rt.state.menu.is_none(), "unexpected menu on {name}");
                assert!(rt.state.grid.pinned.is_empty());
            }
            three_tabs(&mut rt);
            rt.update(|_, tx| tx.focus("list-2-active-list", true));
            settle(&mut rt);
            for (k, expected) in [
                (Key::Left, 0),
                (Key::Right, 2),
                (Key::Right, 1),
                (Key::End, 0),
                (Key::Home, 2),
                (Key::PageDown, 0),
                (Key::PageUp, 2),
                (Key::Enter, 2),
            ] {
                rt.key(KeyEvent::from(k.clone()));
                settle(&mut rt);
                assert_eq!(rt.state.grid.active(), Some(expected), "{k:?}");
                let expected_key = key_in(expected, "active-list");
                assert!(
                    rt.elements()
                        .iter()
                        .any(|e| e.focused && e.key.as_deref() == Some(&expected_key)),
                    "lost focus on {expected_key}"
                );
            }
            let mut modified = KeyEvent::from(Key::Right);
            modified.mods.alt = true;
            rt.key(modified);
            settle(&mut rt);
            assert_eq!(rt.state.grid.active(), Some(2));
            click(&mut rt, "close-list");
            assert_eq!(rt.state.grid.leaves[&0].tabs, [2, 1]);
            assert_eq!(rt.state.grid.active(), Some(2));
        }
    }

    #[test]
    fn center_detail_and_log_context_actions() {
        let mut rt = setup("detail");
        rt.update(|s, _| {
            let item = s.current_bookmark().unwrap();
            s.open_center_detail(&item);
        });
        settle(&mut rt);
        open(&mut rt, "center-detail", Menu::CenterDetail(0));
        click(&mut rt, "tab-close-others");
        assert!(rt.state.grid.detail_tab.is_some());
        assert_eq!(rt.state.grid.active(), Some(0));
        open(&mut rt, "center-detail", Menu::CenterDetail(0));
        click(&mut rt, "tab-close");
        assert!(rt.state.grid.detail_tab.is_none());
        assert_eq!(rt.state.grid.active(), Some(0));

        let mut rt = setup("logs");
        let first = rt.state.grid.logs;
        rt.update(|s, _| {
            let other = s
                .desk
                .inventory
                .rows
                .values()
                .find(|r| r.uid != s.log_desk().selected_uid)
                .unwrap()
                .clone();
            s.stream_item(POD, other);
            s.grid.move_logs(Some(0));
        });
        settle(&mut rt);
        let active = rt.state.grid.logs;
        assert_ne!(first, active);
        open(
            &mut rt,
            &format!("stream-{first}"),
            Menu::CenterStream(first),
        );
        assert_eq!(rt.state.grid.logs, active);
        click(&mut rt, "tab-close-right");
        assert_eq!(rt.state.grid.streams.len(), 1);
        assert_eq!(rt.state.grid.logs, first);
        open(&mut rt, "center-log", Menu::CenterStream(first));
        click(&mut rt, "tab-close-all");
        assert!(rt.state.grid.streams.is_empty());
        assert_eq!(rt.state.grid.active(), Some(0));
    }
    #[test]
    fn resource_page_tabs_keep_family_and_order() {
        let mut rt = setup("detail");
        click(&mut rt, "topology");
        click(&mut rt, "active-list");
        rt.update(|s, _| {
            assert!(s.demo && s.desk.tx.is_none());
            s.compare_empty();
            s.inspect_image_reference("demo.invalid/view:fixture");
        });
        settle(&mut rt);
        let id = *rt.state.grid.images.keys().next().unwrap();
        let image = format!("image-tab-{id}");
        let expected = [
            Menu::List(0),
            Menu::CenterTopology(0),
            Menu::CenterComparison(0),
            Menu::CenterImage(id),
        ];
        assert_eq!(tabs(&rt.state, 0), expected);
        open(&mut rt, "compare-tab", Menu::CenterComparison(0));
        click(&mut rt, "tab-close-right");
        assert!(rt.state.grid.images.is_empty());
        assert_eq!(tabs(&rt.state, 0), expected[..3]);
        rt.update(|s, _| s.inspect_image_reference("demo.invalid/view:fixture"));
        settle(&mut rt);
        assert!(rt.find(&image).is_none());
        let next = *rt.state.grid.images.keys().next().unwrap();
        open(
            &mut rt,
            &format!("image-tab-{next}"),
            Menu::CenterImage(next),
        );
        click(&mut rt, "tab-close");
        assert!(rt.state.grid.images.is_empty());
        rt.update(|_, tx| tx.focus("active-list", true));
        settle(&mut rt);
        rt.key(KeyEvent::from(Key::Right));
        settle(&mut rt);
        assert!(rt.state.topology_on(0));
        rt.key(KeyEvent::from(Key::Right));
        settle(&mut rt);
        assert!(rt.state.comparison_on(0));
        open(&mut rt, "topology-tab", Menu::CenterTopology(0));
        click(&mut rt, "tab-close-others");
        assert!(rt.state.topology_on(0));
        assert_eq!(tabs(&rt.state, 0), [Menu::CenterTopology(0)]);
        assert!(rt.state.desk.tx.is_none());

        // A non-root pane with a parked page must survive removing its last
        // list and become closable when that last remaining page closes.
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.split(0, true);
            s.open_list(POD);
            s.compare_empty();
            s.park_comparison();
        });
        settle(&mut rt);
        let pane = rt.state.grid.focus;
        open(&mut rt, "compare-tab", Menu::CenterComparison(pane));
        click(&mut rt, "tab-close-others");
        assert_eq!(rt.state.grid.leaves.len(), 2);
        assert!(rt.state.comparison_on(pane));
        assert_eq!(tabs(&rt.state, pane), [Menu::CenterComparison(pane)]);
        open(&mut rt, "compare-tab", Menu::CenterComparison(pane));
        click(&mut rt, "tab-close");
        assert_eq!(rt.state.grid.leaves.len(), 1);
        assert_eq!(rt.state.grid.active(), Some(0));
    }
}
