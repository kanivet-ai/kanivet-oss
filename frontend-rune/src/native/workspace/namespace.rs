//! Namespace selector for the currently focused resource list.
use super::*;

const ALL: &str = "All namespaces";
// ResourceList.css overrides the common selector. Each row has a 13-point
// label at 1.5 line height and five points of vertical padding per side.
const ROW: f32 = 13. * 1.5 + 10.;
static CARET: Icon = Icon {
    name: "namespace-caret",
    view: 24.,
    body: r#"<path d="M7 9l5-5 5 5M7 15l5 5 5-5" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

fn display(name: &str) -> &str {
    if name.is_empty() { ALL } else { name }
}

fn choice_key(name: &str) -> String {
    if name == ALL {
        "ns-choice-all".into()
    } else {
        format!("choice-{name}")
    }
}

fn current(s: &Workspace, id: Id, watch: u64) -> bool {
    s.desk.picker == Some(Picker::Namespace)
        && s.ns_owner == Some((id, watch))
        && s.namespace_target() == s.ns_owner
}

fn dismiss(s: &mut Workspace) {
    if s.desk.picker == Some(Picker::Namespace) {
        s.desk.picker = None;
        s.desk.filter = TextEdit::default();
        s.ns_cursor = None;
        s.ns_owner = None;
    }
}

impl Workspace {
    // A selector belongs to exactly one tab and one subscription, even if a
    // newly focused list also happens to contain the highlighted namespace.
    pub(crate) fn namespace_target(&self) -> Option<(Id, u64)> {
        let id = self.grid.active()?;
        let d = self.list(id);
        (!self.list_blocked(id)
            && d.current().kind.namespaced()
            && d.current().cluster == self.desk.current().cluster)
            .then_some((id, d.watch_id))
    }

    pub(crate) fn invalidate_namespace(&mut self) {
        if self.desk.picker == Some(Picker::Namespace)
            && (self.ns_owner.is_none() || self.namespace_target() != self.ns_owner)
        {
            dismiss(self);
        }
    }

    // Keep the highlighted namespace by name so a refreshed list cannot redirect Enter.
    pub(crate) fn namespace_key(&mut self, e: &rune::KeyEvent, tx: Option<&mut rune::Tx>) -> bool {
        if self.desk.picker != Some(Picker::Namespace) {
            return false;
        }
        self.invalidate_namespace();
        let Some((id, _)) = self.ns_owner else {
            return true;
        };
        match e.key {
            Key::Escape => dismiss(self),
            Key::Enter => {
                if let Some(name) = self
                    .ns_cursor
                    .take()
                    .filter(|name| self.options().contains(name))
                {
                    self.choose(&name);
                } else {
                    dismiss(self);
                }
            }
            Key::Up | Key::Down => {
                let names = self.options();
                let n = names.len(); // All namespaces is always present.
                let selected = display(&self.list(id).current().ns);
                let skip = names.iter().position(|v| v == selected).unwrap_or(0);
                let cursor = self
                    .ns_cursor
                    .as_ref()
                    .and_then(|v| names.iter().position(|item| item == v));
                let down = e.key == Key::Down;
                let mut index = cursor.unwrap_or(if down { n - 1 } else { 0 });
                for _ in 0..n {
                    index = if down {
                        (index + 1) % n
                    } else {
                        (index + n - 1) % n
                    };
                    if index != skip {
                        self.ns_cursor = Some(names[index].clone());
                        if let Some(tx) = tx {
                            // Rune also resolves keys for offscreen virtual rows.
                            tx.scroll_into_view(choice_key(&names[index]));
                        }
                        break;
                    }
                }
            }
            _ => return false,
        }
        true
    }
}

pub(super) fn width(w: f32) -> f32 {
    (186. - 0.85 * (588. - w).max(0.)).max(160.)
}

fn trigger_hover(p: P) -> Color {
    rgb(if p.dark { 0x383839 } else { 0xf4f4f4 })
}

fn caret(p: P) -> El {
    el().size(18., 18.)
        .center()
        .radius(5.)
        .fill(p.blue)
        .group_fill(rgb(if p.dark { 0x3395ff } else { 0x0071e3 }))
        .shadow(1., 1., Color::BLACK.alpha(0.12))
        .child(pic(&CARET, 10., WHITE))
}

pub(super) fn trigger(s: &Workspace, id: Id, p: P, width: f32) -> El {
    let list = s.list(id);
    if list.namespaces.is_empty() && list.current().ns.is_empty() {
        return el().w(150.);
    }
    let watch = list.watch_id;
    let open = move |s: &mut Workspace, tx: &mut rune::Tx| {
        if s.desk.picker.is_none() && s.grid.pane_of(id).is_some() && s.list(id).watch_id == watch {
            // The input replaces this tab stop. Dismissal must not focus the
            // trigger a second time and immediately reopen its list.
            let resume = s.ns_resume.take();
            tx.blur();
            s.grid.focus_list(id);
            s.pick(Picker::Namespace);
            if let Some((owner, subscription, name)) = resume
                && !tx.focus_visible()
                && owner == id
                && subscription == watch
                && s.options().contains(&name)
            {
                s.ns_cursor = Some(name);
            }
        }
    };
    row()
        .center_y()
        .gap(8.)
        .child(
            text("Namespaces:")
                .font(TextStyle::new(12., 400.).lh(18.))
                .color(p.sub)
                .w(76.46875),
        )
        .child(
            area(key_in(id, "namespace"), "Namespaces", p)
                .h(28.)
                .w(width)
                .pl(11.)
                .pr(5.)
                .radius(7.)
                .fill(p.card)
                .hover(CLEAR)
                .hover_fill(trigger_hover(p))
                .hover_group()
                .box_shadow(rune::Shadow {
                    spread: 0.5,
                    color: if p.dark {
                        WHITE.alpha(0.14)
                    } else {
                        Color::BLACK.alpha(0.13)
                    },
                    ..Default::default()
                })
                .shadow(1., 2., Color::BLACK.alpha(0.08))
                .child(label(display(&list.current().ns), 12.5, 500., p.fg).grow(1.))
                .child(caret(p))
                .on_focus_change(move |s: &mut Workspace, focused, tx: &mut rune::Tx| {
                    if focused && tx.focus_visible() {
                        open(s, tx);
                    } else if !focused
                        && s.ns_resume
                            .as_ref()
                            .is_some_and(|(owner, _, _)| *owner == id)
                    {
                        s.ns_resume = None;
                    }
                })
                .on_press(open),
        )
}

fn option(s: &Workspace, id: Id, watch: u64, name: String, p: P) -> El {
    let checked = name == display(&s.list(id).current().ns);
    let highlighted = !checked && s.ns_cursor.as_ref() == Some(&name);
    let ink = if highlighted { WHITE } else { p.fg };
    let hover = name.clone();
    let mut row = area(choice_key(&name), &name, p)
        .role("option")
        .checked(checked)
        .w_full()
        .h(ROW)
        .px(10.)
        .fill(if highlighted { p.blue } else { CLEAR })
        .hover_group()
        .hover(p.blue)
        .child(
            label(&name, 13., if checked { 500. } else { 400. }, ink)
                .group_color(WHITE)
                .grow(1.),
        );
    if checked {
        row = row.child(label("✓", 13., 500., ink).pl(8.).group_color(WHITE));
    }
    row.on_hover_change(move |s: &mut Workspace, on, _| {
        if on && current(s, id, watch) {
            s.ns_cursor = Some(hover.clone());
        }
    })
    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
        if current(s, id, watch)
            && let Some(index) = s.options().iter().position(|v| v == &name)
        {
            // Electron keeps focus after a pointer choice and clears the query
            // without clearing the numeric highlight. Resolve that position
            // immediately so later index updates cannot redirect Enter.
            let resume = if index == 0 {
                Some(ALL.to_owned())
            } else {
                s.list(id).namespaces.get(index - 1).cloned()
            };
            s.choose(&name);
            s.ns_resume = resume.map(|v| (id, s.list(id).watch_id, v));
            tx.focus(key_in(id, "namespace"), false);
        }
    })
}

pub(super) fn ns_menu(s: &Workspace, p: P, w: f32, h: f32, list_width: f32) -> El {
    let Some(id) = s.grid.active() else {
        return el();
    };
    let d = s.list(id);
    let watch = d.watch_id;
    let names = Rc::new(s.options());
    let count = names.len() - 1;
    let width = width(list_width);
    let key = key_in(id, "namespace");
    let input = field(
        &s.desk.filter,
        "picker-search",
        display(&d.current().ns),
        p,
        28.,
    )
    .font(TextStyle::new(12.5, 500.))
    .placeholder(display(&d.current().ns).to_owned(), p.fg)
    .label("Filter namespaces")
    .no_focus_ring()
    .on_mount_any(|tx| tx.focus("picker-search", tx.focus_visible()))
    .on_input_change(|s: &mut Workspace, _| s.ns_cursor = None)
    .on_edit(|s: &mut Workspace| &mut s.desk.filter);
    let trigger = row()
        .anchored(key.clone(), rune::Side::Bottom, rune::Align::Start, -28.)
        .anchored_flip(false)
        .size(width, 28.)
        .hover_group()
        .center_y()
        .pl(11.)
        .pr(5.)
        .radius(7.)
        .fill(p.card)
        .hover_fill(trigger_hover(p))
        .focus_ring_for("picker-search", 3., 0., p.blue.alpha(0.35))
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.14)
            } else {
                Color::BLACK.alpha(0.13)
            },
            ..Default::default()
        })
        .child(input)
        .child(caret(p));
    let ids = names.clone();
    let rows = col()
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            count,
            ROW,
            move |_: &Workspace, n| choice_key(&ids[n + 1]).into(),
            move |s: &Workspace, n| option(s, id, watch, names[n + 1].clone(), p),
        );
    let menu = col()
        .key("ns-options")
        .role("listbox")
        .label("Namespaces")
        .anchored_fit(key, rune::Side::Bottom, rune::Align::Start, 4.)
        .w(240.)
        .h((ROW + 23. + ROW * count as f32).min(300.))
        .padding(5.)
        .radius(10.)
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
        .child(option(s, id, watch, ALL.into(), p))
        .child(
            col()
                .w_full()
                .py(5.)
                .px(8.)
                .child(el().w_full().h(1.).fill(if p.dark {
                    WHITE.alpha(0.08)
                } else {
                    Color::BLACK.alpha(0.08)
                })),
        )
        .child(
            fill()
                .key(format!("ns-choices-{}", s.desk.filter.text))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(rows),
        );
    el().absolute(0., 0.)
        .size(w, h)
        .key("namespaces")
        .role("dialog")
        .modal(true, dismiss)
        .on_background_press(dismiss)
        .on_key_preview(move |s: &mut Workspace, e, tx| {
            if current(s, id, watch) {
                s.namespace_key(e, Some(tx))
            } else {
                false
            }
        })
        .child(trigger)
        .child(menu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle};
    use rune::{Env, KeyEvent, Runtime};

    fn setup(compact: bool) -> Runtime<Workspace> {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", !compact);
        let bounds = if compact { (900., 560.) } else { (1440., 900.) };
        let mut rt = Runtime::new(s, crate::view::render, bounds, Env::new(!compact, 1.));
        rt.frame(0.);
        settle(&mut rt);
        assert!(rt.state.demo && rt.state.desk.tx.is_none());
        rt
    }

    fn key(rt: &mut Runtime<Workspace>, key: Key) {
        rt.key(KeyEvent::from(key));
        settle(rt);
    }

    #[test]
    fn namespace_keyboard_hover_and_dismissal() {
        for compact in [false, true] {
            let mut rt = setup(compact);
            let start = rt.state.desk.watch_id;
            rt.update(|_, tx| tx.focus("namespace", true));
            settle(&mut rt);
            assert_eq!(rt.state.desk.picker, Some(Picker::Namespace));
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.focused && e.key.as_deref() == Some("picker-search"))
            );
            assert!(rt.state.ns_cursor.is_none());
            key(&mut rt, Key::Down);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("default"));
            key(&mut rt, Key::Up);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("shop"));
            key(&mut rt, Key::Text("pLat".into()));
            assert_eq!(rt.state.options(), [ALL, "platform"]);
            assert!(rt.state.ns_cursor.is_none());
            key(&mut rt, Key::Enter);
            assert!(rt.state.desk.picker.is_none());
            assert_eq!(rt.state.desk.watch_id, start);

            click(&mut rt, "namespace");
            let (x, y) = rt.find("choice-platform").unwrap();
            rt.pointer_move(x, y);
            settle(&mut rt);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("platform"));
            key(&mut rt, Key::Enter);
            assert_eq!(rt.state.desk.current().ns, "platform");
            assert_eq!(rt.state.visible().len(), 2);
            let current = rt.state.desk.watch_id;
            click(&mut rt, "namespace");
            click(&mut rt, "choice-platform");
            assert_eq!(rt.state.desk.watch_id, current);

            click(&mut rt, "namespace");
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("platform"));
            key(&mut rt, Key::Down);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("shop"));
            key(&mut rt, Key::Down);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some(ALL));
            key(&mut rt, Key::Up);
            key(&mut rt, Key::Up);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("monitoring"));
            key(&mut rt, Key::Escape);
            assert!(rt.state.desk.picker.is_none());
            assert_eq!(rt.state.desk.watch_id, current);
            click(&mut rt, "namespace");
            input(&mut rt, "picker-search", "nothing-matches");
            key(&mut rt, Key::Down);
            assert!(rt.state.ns_cursor.is_none());
            key(&mut rt, Key::Enter);
            assert_eq!(rt.state.desk.current().ns, "platform");
            assert!(rt.state.desk.filter.text.is_empty());
            click(&mut rt, "namespace");
            click(&mut rt, "ns-choice-all");
            assert_eq!(rt.state.visible().len(), 13);
        }
    }

    #[test]
    fn namespace_reopen_retains_pointer_index() {
        for compact in [false, true] {
            for next in ["default", "platform", "blur", "refresh"] {
                let mut rt = setup(compact);
                click(&mut rt, "namespace");
                input(&mut rt, "picker-search", "shop");
                click(&mut rt, "choice-shop");
                assert_eq!(rt.state.visible().len(), 9);
                match next {
                    "blur" => click(&mut rt, "resource-search"),
                    "refresh" => {
                        rt.update(|s, _| s.refresh_list(0));
                        settle(&mut rt);
                    }
                    _ => {}
                }
                click(&mut rt, "namespace");
                if matches!(next, "blur" | "refresh") {
                    assert!(rt.state.ns_cursor.is_none(), "after {next}");
                    key(&mut rt, Key::Enter);
                    assert_eq!(rt.state.desk.current().ns, "shop");
                    continue;
                }
                assert_eq!(rt.state.ns_cursor.as_deref(), Some("default"));
                if next == "platform" {
                    let (x, y) = rt.find("choice-platform").unwrap();
                    rt.pointer_move(x, y);
                    settle(&mut rt);
                }
                key(&mut rt, Key::Enter);
                assert_eq!(rt.state.desk.current().ns, next);
                assert_eq!(
                    rt.state.visible().len(),
                    if next == "default" { 0 } else { 2 }
                );
            }
        }
    }

    #[test]
    fn namespace_selection_is_scoped_to_the_surviving_list() {
        for compact in [false, true] {
            let mut rt = setup(compact);
            let previous = rt.state.desk.watch_id;
            click(&mut rt, "namespace");
            click(&mut rt, "choice-shop");
            assert_eq!(rt.state.visible().len(), 9);
            assert_eq!(rt.state.count("", "pods"), Some(13));
            let original = rt.state.desk.watch_id;
            rt.update(|s, _| {
                s.grid.pinned.insert(0);
            });
            settle(&mut rt);
            click(&mut rt, "deployments");
            let preview = rt.state.grid.active().unwrap();
            assert_ne!(preview, 0);
            let ns_key = key_in(preview, "namespace");
            click(&mut rt, &ns_key);
            click(&mut rt, "choice-platform");
            assert_eq!(rt.state.list(preview).current().ns, "platform");
            click(&mut rt, "statefulsets");
            assert_eq!(rt.state.grid.active(), Some(preview));
            assert_eq!(rt.state.list(preview).current().ns, "");
            assert_eq!(rt.state.visible_in(preview).len(), 2);
            click(&mut rt, "pods");
            assert_eq!(rt.state.grid.active(), Some(0));
            assert_eq!(rt.state.desk.current().ns, "shop");
            assert_eq!(rt.state.desk.watch_id, original);
            assert_eq!(rt.state.visible().len(), 9);
            click(&mut rt, "namespace");
            assert!(current(&rt.state, 0, original));
            assert!(!current(&rt.state, 0, previous));
            assert!(!current(
                &rt.state,
                preview,
                rt.state.list(preview).watch_id
            ));
            key(&mut rt, Key::Escape);
        }
    }

    #[test]
    fn namespace_options_anchor_and_scroll_independently() {
        for compact in [false, true] {
            let mut rt = setup(compact);
            rt.update(|s, _| {
                s.desk.namespaces = (0..100).map(|i| format!("space-{i:02}")).collect()
            });
            settle(&mut rt);
            let rect = |rt: &Runtime<Workspace>, key: &str| {
                rt.elements()
                    .into_iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("missing {key}"))
                    .rect
            };
            let trigger = rect(&rt, "namespace");
            click(&mut rt, "namespace");
            let menu = rect(&rt, "ns-options");
            assert!((menu[0] - trigger[0]).abs() < 1.);
            assert!((menu[1] - trigger[1] - trigger[3] - 4.).abs() < 1.);
            assert!((menu[2] - 240.).abs() < 1. && menu[3] <= 300.);
            let all = rect(&rt, "ns-choice-all");
            key(&mut rt, Key::Up);
            assert_eq!(rt.state.ns_cursor.as_deref(), Some("space-99"));
            let last = rect(&rt, "choice-space-99");
            assert!(last[1] >= all[1] + all[3] && last[1] + last[3] <= menu[1] + menu[3] + 1.);
            assert_eq!(rect(&rt, "ns-choice-all"), all);
            rt.update(|s, _| {
                s.desk.namespaces.pop();
            });
            settle(&mut rt);
            key(&mut rt, Key::Enter);
            assert!(rt.state.desk.current().ns.is_empty());
            assert!(rt.state.desk.picker.is_none());
        }
    }
    #[test]
    fn namespace_watch_context_and_restore() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.pick(Picker::Namespace);
        s.choose("shop");
        assert_eq!(s.visible().len(), 9);
        s.grid.pinned.insert(0);
        let id = s.open_list(KINDS[1]);
        assert_ne!(id, 0);
        s.pick(Picker::Namespace);
        s.choose("platform");
        s.pick(Picker::Namespace);
        s.ns_cursor = Some("default".into());
        s.grid.focus_list(0);
        assert!(s.namespace_key(&KeyEvent::from(Key::Enter), None));
        assert!(s.desk.picker.is_none());
        assert_eq!(s.desk.current().ns, "shop");
        s.pick(Picker::Namespace);
        s.ns_cursor = Some("default".into());
        s.refresh_list(0);
        assert!(s.desk.picker.is_none());
        assert_eq!(s.desk.current().ns, "shop");
        s.pick(Picker::Cluster);
        s.choose("demo-east");
        assert!(s.desk.current().ns.is_empty());
        assert_eq!(s.visible().len(), 13);
        s.switch(0);
        assert_eq!(s.desk.current().cluster, "demo-west");
        assert_eq!(s.desk.current().ns, "shop");
        assert_eq!(s.visible().len(), 9);
        assert_eq!(s.list(id).current().ns, "platform");
        let mut data = session::snapshot(&s);
        let mut restored = Workspace::default();
        fixture::open(&mut restored, "picker", true);
        restored.previous_session = Some(data.clone());
        session::restore(&mut restored);
        assert_eq!(restored.desk.current().ns, "shop");
        assert_eq!(restored.visible().len(), 9);
        let other = restored.open_list(KINDS[1]);
        assert_ne!(other, 0);
        assert_eq!(restored.list(other).current().ns, "platform");
        restored.pick(Picker::Namespace);
        restored.receive(vec![engine::Update::Reset("fixture".into())]);
        assert!(restored.desk.picker.is_none());
        assert!(restored.desk.namespaces.is_empty());
        assert!(restored.list(other).namespaces.is_empty());

        data["tabs"][0]["leaves"][0]["tabs"][0]["namespace"] = serde_json::json!("bad.name");
        fixture::open(&mut restored, "picker", true);
        restored.previous_session = Some(data);
        session::restore(&mut restored);
        assert!(restored.desk.current().cluster.is_empty());
    }

    #[test]
    fn namespace_updates_require_current_scope() {
        use engine::Update;
        use serde_json::json;
        let mut d = Desk::default();
        d.ready = true;
        d.tab().cluster = "lab:fixture:west".into();
        d.tab().kind = POD;
        d.tab().ns = "shop".into();
        d.watch();
        let id = d.watch_id;
        d.receive(Update::Namespace(
            id,
            Ok(json!({
                "namespaces": ["shop", "", null, "shop", "bad.name", "ns-2", "-bad",
                    "bad-", "a:B", "All namespaces", "x".repeat(64)]
            })),
        ));
        assert_eq!(d.namespaces, ["ns-2", "shop"]);
        d.receive(Update::Stream(
            id,
            Ok(json!({
                "type":"batch","events":[
                    {"type":"bulk_list","epoch":1,"items":[
                        {"name":"same","namespace":"shop","uid":"1"},
                        {"name":"same","namespace":"platform","uid":"2"},
                        {"name":"missing","uid":"3"}]},
                    {"type":"sync_complete","epoch":1,"itemCount":3},
                    {"action":"added","item":{"name":"later","namespace":"platform","uid":"4"}},
                    {"action":"modified","item":{"name":"later","namespace":"platform","uid":"5"}},
                    {"action":"deleted","item":{"name":"same","namespace":"platform","uid":"1"}}
                ]
            })),
        ));
        assert_eq!(d.inventory.rows.len(), 1);
        assert!(d.inventory.rows.contains_key("shop/same"));
        assert!(!d.inventory.live);
        assert!(d.inventory.note.contains("Incomplete"));
        d.tab().ns.clear();
        d.watch();
        assert_ne!(id, d.watch_id);
        d.receive(Update::Namespace(id, Ok(json!({"namespaces":["stale"]}))));
        d.receive(Update::Stream(
            id,
            Ok(json!({
                "action":"added","item":{"name":"stale","namespace":"shop"}
            })),
        ));
        assert_eq!(d.namespaces, ["ns-2", "shop"]);
        assert!(d.inventory.rows.is_empty());
        d.receive(Update::Stream(
            d.watch_id,
            Ok(json!({
                "type":"batch","events":[
                    {"type":"bulk_list","epoch":1,"items":[
                        {"name":"same","namespace":"shop","uid":"1"},
                        {"name":"same","namespace":"platform","uid":"2"}]},
                    {"type":"sync_complete","epoch":1,"itemCount":2},
                    {"topic":"items:other::v1:pods:","action":"added",
                        "item":{"name":"wrong","namespace":"other"}}
                ]
            })),
        ));
        assert_eq!(d.inventory.rows.len(), 2);
        assert!(d.inventory.live);
        d.tab().ns = "shop".into();
        let nodes = KINDS.into_iter().find(|k| k.1 == "nodes").unwrap();
        d.category(nodes);
        d.receive(Update::Stream(
            d.watch_id,
            Ok(json!({
                "action":"added","item":{"name":"node1","uid":"node"}
            })),
        ));
        assert_eq!(d.inventory.rows.len(), 1);
    }
}
