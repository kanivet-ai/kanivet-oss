//! PathChecker's destination ports. Suggestions never initiate a path check.
use super::*;
use actions::network::State;

#[derive(Clone, PartialEq, Debug)]
struct Port {
    value: String,
    hint: String,
}

impl Port {
    fn title(&self) -> String {
        if self.hint.is_empty() {
            self.value.clone()
        } else {
            format!("{} {}", self.value, self.hint)
        }
    }
}

// Use the current target list, including when a swap, refresh or intent changed
// the destination without going through the picker.
fn ports(n: &State, suggestions: bool) -> Vec<Port> {
    if n.dest.is_null() || n.dest["kind"] == "IP" {
        return Vec::new();
    }
    let Some(target) = list(&n.targets, "targets").iter().find(|t| {
        ["kind", "namespace", "name"]
            .iter()
            .all(|&key| t["ref"][key] == n.dest[key])
    }) else {
        return Vec::new();
    };
    let query = if suggestions && n.port_menu.typed {
        n.port.text.trim()
    } else {
        ""
    };
    list(target, "ports")
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            let value = v.as_u64()?.to_string();
            let hint = target["portNames"][i].as_str().unwrap_or_default();
            (value.contains(query) || hint.contains(query)).then(|| Port {
                value,
                hint: hint.into(),
            })
        })
        .collect()
}

fn current(s: &Workspace) -> bool {
    let f = &s.panel;
    f.page == Network
        && f.network.tab == Tab::Path
        && f.network.review.is_none()
        && !f.cluster.is_empty()
        && f.cluster == s.desk.current().cluster
}

fn pick(n: &mut State, value: &str) {
    n.port.replace_text(value);
    n.clear_result();
}

fn activate(
    f: &Panel,
    port: Port,
    index: usize,
    suggestion: bool,
) -> impl Fn(&mut Workspace) + 'static {
    let cluster = f.cluster.clone();
    let dest = f.network.dest.clone();
    move |s: &mut Workspace| {
        if !current(s) || s.panel.cluster != cluster {
            return;
        }
        let n = &mut s.panel.network;
        if n.dest == dest
            && (!suggestion || n.port_menu.open)
            && ports(n, suggestion).get(index) == Some(&port)
        {
            pick(n, &port.value);
        }
    }
}

fn key(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if !current(s) {
        return false;
    }
    let n = &mut s.panel.network;
    match e.key {
        Key::Down | Key::Up => {
            let down = e.key == Key::Down;
            if down {
                n.port_menu.open = true;
            }
            if let Some(last) = ports(n, true).len().checked_sub(1) {
                let index = match n.port_menu.active.filter(|i| *i <= last) {
                    None if down => 0,
                    None => last,
                    Some(i) if down => (i + 1).min(last),
                    Some(i) => i.saturating_sub(1),
                };
                n.port_menu.active = Some(index);
                if n.port_menu.open {
                    tx.scroll_into_view(format!("net-port-option-{index}"));
                }
            }
        }
        Key::Enter => {
            if n.port_menu.open
                && let Some(index) = n.port_menu.active
                && let Some(port) = ports(n, true).get(index)
            {
                pick(n, &port.value);
            } else {
                n.port_menu.open = false;
                if !n.source.is_null() && !n.dest.is_null() && s.panel.pending.is_none() {
                    s.network_check();
                }
            }
        }
        Key::Escape if n.port_menu.open => n.port_menu.open = false,
        _ => return false,
    }
    true
}

fn control(p: P) -> Color {
    rgb(0x787880).alpha(if p.dark { 0.26 } else { 0.12 })
}

pub(super) fn input(f: &Panel, p: P, caption: El) -> El {
    let n = &f.network;
    let field = field(&n.port, "net-port", "any", p, 28.)
        .role("combobox")
        .label("Port")
        .font(TextStyle::new(13., 400.).features("'tnum' 1"))
        .px(9.)
        .pt(6.)
        .w_full()
        .radius(7.)
        .fill(control(p))
        .focus_visible_within_ring(3., 0., p.blue.alpha(0.35))
        .on_focus_change(|s: &mut Workspace, focused, _| {
            if current(s) {
                let n = &mut s.panel.network;
                n.port_menu.open = focused;
                if focused {
                    n.protocol_menu = false;
                    n.picker = None;
                }
            }
        })
        .on_pressing_change(|s: &mut Workspace, down, _| {
            if down && current(s) {
                s.panel.network.port_menu.open = true;
            }
        })
        .on_input_change(|s: &mut Workspace, _| {
            if !current(s) {
                return;
            }
            let n = &mut s.panel.network;
            let digits: String = n
                .port
                .text
                .chars()
                .filter(char::is_ascii_digit)
                .take(5)
                .collect();
            n.port.amend_text(digits);
            n.clear_result();
            n.port_menu.typed = true;
            n.port_menu.open = true;
        })
        .on_key_preview(key)
        .on_edit(|s: &mut Workspace| &mut s.panel.network.port);
    col()
        .w(84.)
        .gap(4.)
        .child(caption)
        .child(row().w_full().h(28.).child(field))
}

pub(super) fn chips(f: &Panel, p: P) -> Option<El> {
    let n = &f.network;
    let options = ports(n, false);
    if options.len() <= 1 {
        return None;
    }
    let hover = rgb(0x787880).alpha(if p.dark { 0.36 } else { 0.2 });
    let text = rgb(if p.dark { 0xebebf5 } else { 0x3c3c43 }).alpha(0.62);
    let mut group = row()
        .w_full()
        .flex_wrap()
        .gap(6.)
        .key("net-port-chips")
        .role("group")
        .label("Destination ports");
    for (index, port) in options.into_iter().enumerate() {
        let title = port.title();
        let selected = port.value == n.port.text;
        group = group.child(
            area(format!("net-port-chip-{index}"), &title, p)
                .h(22.)
                .px(10.)
                .center()
                .radius(12.)
                .checked(selected)
                .fill(if selected { p.blue } else { control(p) })
                .hover(if selected { p.blue } else { hover })
                .child(
                    label(&title, 12., 400., if selected { WHITE } else { text })
                        .font(TextStyle::new(12., 400.).features("'tnum' 1")),
                )
                .on_press(activate(f, port, index, false)),
        );
    }
    Some(group)
}

pub(super) fn popup(f: &Panel, p: P, window: (f32, f32)) -> Option<El> {
    let n = &f.network;
    if n.tab != Tab::Path || !n.port_menu.open || n.review.is_some() || n.picker.is_some() {
        return None;
    }
    let options = ports(n, true);
    if options.is_empty() {
        return None;
    }
    let height = (10. + options.len() as f32 * 28.2)
        .min(320.)
        .min((window.1 - 16.).max(80.));
    let hint = if p.dark {
        rgb(0xebebf5).alpha(0.34)
    } else {
        rgb(0x3c3c43).alpha(0.36)
    };
    let mut rows = col().w_full().padding(5.);
    for (index, port) in options.into_iter().enumerate() {
        let active = n.port_menu.active == Some(index);
        let mut option = area(format!("net-port-option-{index}"), &port.title(), p)
            .role("option")
            .checked(active)
            .focusable(false)
            .preserve_focus_on_press(true)
            .w_full()
            .h(28.2)
            .px(10.)
            .gap(8.)
            .hover(p.blue)
            .fill(if active { p.blue } else { CLEAR })
            .child(label(&port.value, 13., 400., if active { WHITE } else { p.fg }).grow(1.));
        if !port.hint.is_empty() {
            option = option.child(label(
                &port.hint,
                11.5,
                400.,
                if active { WHITE.alpha(0.75) } else { hint },
            ));
        }
        rows = rows.child(
            option
                .on_hover_change(move |s: &mut Workspace, hover, _| {
                    if hover && current(s) && s.panel.network.port_menu.open {
                        s.panel.network.port_menu.active = Some(index);
                    }
                })
                .on_press(activate(f, port, index, true)),
        );
    }
    // PathChecker sets 140px on the popover. The shared .ap-menu rule sets
    // a larger minimum of 180px.
    Some(
        col()
            .key("net-port-options")
            .role("listbox")
            .label("Port")
            .anchored_fit("net-port", rune::Side::Bottom, rune::Align::Start, 4.)
            .anchored_in("workspace-panel")
            .w(180.)
            .h(height)
            .radius(12.)
            .fill(p.card)
            .preserve_focus_on_press(true)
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
                col()
                    .w_full()
                    .h_full()
                    .min_h(0.)
                    .shrink()
                    .scroll(ScrollSpec::default())
                    .child(rows),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle};
    use rune::{Env, KeyEvent, Runtime};
    use serde_json::json;

    type Rt = Runtime<Workspace>;

    fn setup(compact: bool) -> Rt {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", !compact);
        assert!(s.demo && s.desk.tx.is_none());
        s.open_panel(Page::Network);
        let n = &mut s.panel.network;
        let targets = &n.targets["targets"];
        let dest = targets[0].clone();
        n.source = targets[2]["ref"].clone();
        n.picker = Some(true);
        n.pick(&dest);
        assert_eq!(n.dest["name"], "checkout");
        let bounds = if compact { (900., 560.) } else { (1440., 900.) };
        let mut rt = Runtime::new(s, crate::view::render, bounds, Env::new(!compact, 1.));
        rt.frame(0.);
        settle(&mut rt);
        rt
    }

    fn send(rt: &mut Rt, key: Key) {
        rt.key(KeyEvent::from(key));
        settle(rt);
    }

    fn assert_label(rt: &Rt, key: &str, value: &str) {
        let e = rt
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(e.label.as_deref(), Some(value), "{key}");
    }

    fn long_port_list(compact: bool) {
        let mut rt = setup(compact);
        rt.update(|s, _| {
            let item = &mut s.panel.network.targets["targets"][0];
            item["ports"] = json!((10001..=10024).collect::<Vec<_>>());
            item["portNames"] = json!(["api-987"]);
        });
        settle(&mut rt);
        click(&mut rt, "net-port");
        send(&mut rt, Key::Up);
        assert_eq!(rt.state.panel.network.port_menu.active, Some(23));
        // This press also verifies the last option was scrolled into view.
        click(&mut rt, "net-port-option-23");
        assert_eq!(rt.state.panel.network.port.text, "10024");
        for _ in 0..5 {
            send(&mut rt, Key::Backspace);
        }
        send(&mut rt, Key::Text("987".into()));
        assert_label(&rt, "net-port-option-0", "10001 api-987");
        assert!(rt.find("net-port-option-1").is_none());
        assert!(rt.state.panel.network.result.is_null() && rt.state.desk.tx.is_none());
    }

    #[test]
    fn port_combobox_keyboard_and_filter() {
        for compact in [false, true] {
            long_port_list(compact);
            let mut rt = setup(compact);
            click(&mut rt, "net-port");
            assert!(rt.find("net-port-options").is_some());
            assert_label(&rt, "net-port-option-0", "8080 http");
            assert_label(&rt, "net-port-option-1", "9090 metrics");
            assert!(rt.state.panel.network.port_menu.active.is_none());
            for (key, index) in [
                (Key::Up, 1),
                (Key::Down, 1),
                (Key::Up, 0),
                (Key::Up, 0),
                (Key::Down, 1),
            ] {
                send(&mut rt, key);
                assert_eq!(rt.state.panel.network.port_menu.active, Some(index));
            }
            send(&mut rt, Key::Escape);
            assert!(rt.find("net-port-options").is_none());
            assert!(rt.find("net-port").is_some());
            send(&mut rt, Key::Text("x8 /٠8-0".into()));
            assert_eq!(rt.state.panel.network.port.text, "880");
            assert!(rt.find("net-port-options").is_none());
            send(&mut rt, Key::Backspace);
            send(&mut rt, Key::Backspace);
            assert_eq!(rt.state.panel.network.port.text, "8");
            assert_label(&rt, "net-port-option-0", "8080 http");
            assert!(rt.find("net-port-option-1").is_none());
            send(&mut rt, Key::Down);
            send(&mut rt, Key::Enter);
            assert_eq!(rt.state.panel.network.port.text, "8080");
            assert!(rt.find("net-port-options").is_none());
            assert!(rt.state.panel.network.result.is_null());
            send(&mut rt, Key::Down);
            assert!(rt.find("net-port-option-1").is_some());
            send(&mut rt, Key::Escape);
            send(&mut rt, Key::Enter);
            assert_eq!(rt.state.panel.section, "network/path");
            assert!(!rt.state.panel.network.result.is_null());
            send(&mut rt, Key::Text("97abc".into()));
            assert_eq!(rt.state.panel.network.port.text, "80809");
            assert!(rt.state.panel.network.result.is_null());
            assert!(
                rt.state.panel.network.review.is_none()
                    && rt.state.panel.network.probe.is_null()
                    && rt.state.desk.tx.is_none()
            );
        }
    }

    #[test]
    fn port_chips_and_endpoint_changes() {
        for compact in [false, true] {
            let mut rt = setup(compact);
            assert_label(&rt, "net-port-chip-0", "8080 http");
            assert_label(&rt, "net-port-chip-1", "9090 metrics");
            click(&mut rt, "net-port-chip-1");
            assert_eq!(rt.state.panel.network.port.text, "9090");
            click(&mut rt, "net-port");
            assert!(rt.find("net-port-options").is_some());
            click(&mut rt, "net-port-option-0");
            assert_eq!(rt.state.panel.network.port.text, "8080");
            assert!(rt.find("net-port-options").is_none());
            assert!(rt.state.panel.network.result.is_null());
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.focused && e.key.as_deref() == Some("net-port"))
            );
            click(&mut rt, "net-port");
            assert!(rt.find("net-port-options").is_some());
            click(&mut rt, "net-swap");
            assert_eq!(rt.state.panel.network.dest["name"], "auth");
            assert_eq!(rt.state.panel.network.port.text, "8080");
            assert!(rt.find("net-port-chips").is_none() && rt.find("net-port-options").is_none());
            click(&mut rt, "net-swap");
            let previous = activate(
                &rt.state.panel,
                ports(&rt.state.panel.network, false).remove(1),
                1,
                false,
            );
            rt.update(|s, _| {
                let n = &mut s.panel.network;
                n.review = Some((s.panel.cluster.clone(), n.path_request().unwrap()));
                n.result = json!({"verdict":"allowed"});
                n.probe = json!({"stale":true});
                n.picker = Some(true);
                n.pick(&n.targets["targets"][1].clone());
            });
            settle(&mut rt);
            previous(&mut rt.state);
            let n = &rt.state.panel.network;
            assert_eq!(n.port.text, "80");
            assert!(n.result.is_null() && n.probe.is_null() && n.review.is_none());
            assert!(rt.find("net-port-chips").is_none());
            click(&mut rt, "net-port");
            assert_label(&rt, "net-port-option-0", "80");
            click(&mut rt, "net-clear-to");
            assert!(
                rt.find("net-port-options").is_none()
                    && rt.state.panel.network.port.text.is_empty()
            );
            rt.update(|s, _| {
                let n = &mut s.panel.network;
                n.picker = Some(true);
                n.pick(&json!({"ref":{"kind":"IP","ip":"192.0.2.1"}}));
            });
            settle(&mut rt);
            click(&mut rt, "net-port");
            assert!(rt.find("net-port-options").is_none() && rt.state.desk.tx.is_none());
        }
    }
}
