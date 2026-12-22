//! Desktop title bar and sidebar controls.
use super::*;

// Radix icons used by TabBar and TreeNode. See parity/LICENSE-Radix.
pub(super) static PIN_FILLED: Icon = Icon {
    name: "kanivet-chrome-PIN_FILLED",
    view: 15.0,
    body: r###"<g fill="none"><path d="M9.62129 1.13607C9.81656 0.940808 10.1331 0.940809 10.3284 1.13607L11.3891 2.19673L12.8033 3.61094L13.8639 4.6716C14.0592 4.86687 14.0592 5.18345 13.8639 5.37871C13.6687 5.57397 13.3521 5.57397 13.1568 5.37871L12.5038 4.7257L8.86727 9.57443L9.97485 10.682C10.1701 10.8773 10.1701 11.1939 9.97485 11.3891C9.77959 11.5844 9.463 11.5844 9.26774 11.3891L7.85353 9.97491L6.79287 8.91425L3.5225 12.1846C3.32724 12.3799 3.01065 12.3799 2.81539 12.1846C2.62013 11.9894 2.62013 11.6728 2.81539 11.4775L6.08576 8.20714L5.0251 7.14648L3.61089 5.73226C3.41563 5.537 3.41562 5.22042 3.61089 5.02516C3.80615 4.8299 4.12273 4.8299 4.31799 5.02516L5.42557 6.13274L10.2743 2.49619L9.62129 1.84318C9.42603 1.64792 9.42603 1.33133 9.62129 1.13607Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path><path d="M9.62129 1.13607C9.81656 0.940808 10.1331 0.940809 10.3284 1.13607L11.3891 2.19673L12.8033 3.61094L13.8639 4.6716C14.0592 4.86687 14.0592 5.18345 13.8639 5.37871C13.6687 5.57397 13.3521 5.57397 13.1568 5.37871L12.5038 4.7257L8.86727 9.57443L9.97485 10.682C10.1701 10.8773 10.1701 11.1939 9.97485 11.3891C9.77959 11.5844 9.463 11.5844 9.26774 11.3891L7.85353 9.97491L6.79287 8.91425L3.5225 12.1846C3.32724 12.3799 3.01065 12.3799 2.81539 12.1846C2.62013 11.9894 2.62013 11.6728 2.81539 11.4775L6.08576 8.20714L5.0251 7.14648L3.61089 5.73226C3.41563 5.537 3.41562 5.22042 3.61089 5.02516C3.80615 4.8299 4.12273 4.8299 4.31799 5.02516L5.42557 6.13274L10.2743 2.49619L9.62129 1.84318C9.42603 1.64792 9.42603 1.33133 9.62129 1.13607Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
pub(super) static SUN: Icon = Icon {
    name: "kanivet-chrome-SUN",
    view: 15.0,
    body: r###"<g fill="none"><path d="M7.5 0C7.77614 0 8 0.223858 8 0.5V2.5C8 2.77614 7.77614 3 7.5 3C7.22386 3 7 2.77614 7 2.5V0.5C7 0.223858 7.22386 0 7.5 0ZM2.1967 2.1967C2.39196 2.00144 2.70854 2.00144 2.90381 2.1967L4.31802 3.61091C4.51328 3.80617 4.51328 4.12276 4.31802 4.31802C4.12276 4.51328 3.80617 4.51328 3.61091 4.31802L2.1967 2.90381C2.00144 2.70854 2.00144 2.39196 2.1967 2.1967ZM0.5 7C0.223858 7 0 7.22386 0 7.5C0 7.77614 0.223858 8 0.5 8H2.5C2.77614 8 3 7.77614 3 7.5C3 7.22386 2.77614 7 2.5 7H0.5ZM2.1967 12.8033C2.00144 12.608 2.00144 12.2915 2.1967 12.0962L3.61091 10.682C3.80617 10.4867 4.12276 10.4867 4.31802 10.682C4.51328 10.8772 4.51328 11.1938 4.31802 11.3891L2.90381 12.8033C2.70854 12.9986 2.39196 12.9986 2.1967 12.8033ZM12.5 7C12.2239 7 12 7.22386 12 7.5C12 7.77614 12.2239 8 12.5 8H14.5C14.7761 8 15 7.77614 15 7.5C15 7.22386 14.7761 7 14.5 7H12.5ZM10.682 4.31802C10.4867 4.12276 10.4867 3.80617 10.682 3.61091L12.0962 2.1967C12.2915 2.00144 12.608 2.00144 12.8033 2.1967C12.9986 2.39196 12.9986 2.70854 12.8033 2.90381L11.3891 4.31802C11.1938 4.51328 10.8772 4.51328 10.682 4.31802ZM8 12.5C8 12.2239 7.77614 12 7.5 12C7.22386 12 7 12.2239 7 12.5V14.5C7 14.7761 7.22386 15 7.5 15C7.77614 15 8 14.7761 8 14.5V12.5ZM10.682 10.682C10.8772 10.4867 11.1938 10.4867 11.3891 10.682L12.8033 12.0962C12.9986 12.2915 12.9986 12.608 12.8033 12.8033C12.608 12.9986 12.2915 12.9986 12.0962 12.8033L10.682 11.3891C10.4867 11.1938 10.4867 10.8772 10.682 10.682ZM5.5 7.5C5.5 6.39543 6.39543 5.5 7.5 5.5C8.60457 5.5 9.5 6.39543 9.5 7.5C9.5 8.60457 8.60457 9.5 7.5 9.5C6.39543 9.5 5.5 8.60457 5.5 7.5ZM7.5 4.5C5.84315 4.5 4.5 5.84315 4.5 7.5C4.5 9.15685 5.84315 10.5 7.5 10.5C9.15685 10.5 10.5 9.15685 10.5 7.5C10.5 5.84315 9.15685 4.5 7.5 4.5Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
pub(super) static AUTO: Icon = Icon {
    name: "kanivet-chrome-AUTO",
    view: 15.0,
    body: r###"<g fill="none"><path d="M7.49991 0.876892C3.84222 0.876892 0.877075 3.84204 0.877075 7.49972C0.877075 11.1574 3.84222 14.1226 7.49991 14.1226C11.1576 14.1226 14.1227 11.1574 14.1227 7.49972C14.1227 3.84204 11.1576 0.876892 7.49991 0.876892ZM7.49988 1.82689C4.36688 1.8269 1.82707 4.36672 1.82707 7.49972C1.82707 10.6327 4.36688 13.1725 7.49988 13.1726V1.82689Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
pub(super) static LAYERS: Icon = Icon {
    name: "kanivet-chrome-LAYERS",
    view: 15.0,
    body: r###"<g fill="none"><path d="M7.75432 0.819537C7.59742 0.726821 7.4025 0.726821 7.24559 0.819537L1.74559 4.06954C1.59336 4.15949 1.49996 4.32317 1.49996 4.5C1.49996 4.67683 1.59336 4.84051 1.74559 4.93046L7.24559 8.18046C7.4025 8.27318 7.59742 8.27318 7.75432 8.18046L13.2543 4.93046C13.4066 4.84051 13.5 4.67683 13.5 4.5C13.5 4.32317 13.4066 4.15949 13.2543 4.06954L7.75432 0.819537ZM7.49996 7.16923L2.9828 4.5L7.49996 1.83077L12.0171 4.5L7.49996 7.16923ZM1.5695 7.49564C1.70998 7.2579 2.01659 7.17906 2.25432 7.31954L7.49996 10.4192L12.7456 7.31954C12.9833 7.17906 13.2899 7.2579 13.4304 7.49564C13.5709 7.73337 13.4921 8.03998 13.2543 8.18046L7.75432 11.4305C7.59742 11.5232 7.4025 11.5232 7.24559 11.4305L1.74559 8.18046C1.50786 8.03998 1.42901 7.73337 1.5695 7.49564ZM1.56949 10.4956C1.70998 10.2579 2.01658 10.1791 2.25432 10.3195L7.49996 13.4192L12.7456 10.3195C12.9833 10.1791 13.2899 10.2579 13.4304 10.4956C13.5709 10.7334 13.4921 11.04 13.2543 11.1805L7.75432 14.4305C7.59742 14.5232 7.4025 14.5232 7.24559 14.4305L1.74559 11.1805C1.50785 11.04 1.42901 10.7334 1.56949 10.4956Z" fill="currentColor" fill-rule="evenodd" clip-rule="evenodd"></path></g>"###,
};
pub(super) fn hover(p: P) -> Color {
    if p.dark {
        WHITE.alpha(0.055)
    } else {
        Color::BLACK.alpha(0.045)
    }
}

pub(super) fn sidebar_title(key: &str) -> &str {
    match key {
        "argocd" => "Argo CD",
        "cnpg" => "CloudNativePG",
        "flux" => "Flux CD",
        "crossplane" => "Crossplane",
        "virtual-clusters" => "Virtual Clusters",
        _ => counts::CATEGORIES
            .iter()
            .find(|(id, _)| *id == key)
            .map(|(_, title)| *title)
            .unwrap_or(key),
    }
}

pub(super) fn toggle_pin(s: &mut Workspace, key: &str) {
    if !s.sidebar_pins.remove(key) {
        s.sidebar_pins.insert(key.into());
        s.closed_sections.remove("pinned");
    }
}

pub(super) fn pinnable(s: &Workspace, item: El, key: &'static str, p: P) -> El {
    let pinned = s.sidebar_pins.contains(key);
    let name = sidebar_title(key);
    let title = if pinned {
        format!("Unpin {name}")
    } else {
        format!("Pin {name} to top")
    };
    let mark = if pinned { &PIN_FILLED } else { &i::PIN };
    let pin = area(format!("pin-{key}"), &title, p)
        .size(22., 22.)
        .center()
        .radius(5.)
        .help(title)
        .hover(p.fg.alpha(0.12))
        .focus_fill(p.fg.alpha(0.12))
        .focus_ring(1., 0., p.fg)
        .group_opacity(0., 1.)
        .hover_group()
        .child(pic(mark, 15., p.fg.alpha(0.7)).group_color(p.fg))
        .on_press(move |s: &mut Workspace| toggle_pin(s, key));
    item.hover_group()
        .child(el().w(4.))
        .child(pin)
        .on_secondary_press(move |s: &mut Workspace, pos, _| {
            s.menu = Some((Menu::Sidebar(key), pos.x, pos.y))
        })
}

pub(super) fn logo(p: P) -> El {
    // TabBar.tsx deliberately has no navigation handler. The button receives
    // focus, shows the title and excludes the logo from the drag region.
    area("kanivet-logo", "Kanivet", p)
        .no_window_drag()
        .help("Kanivet")
        .w(89.703125)
        .h(30.)
        .pl(8.)
        .gap(8.)
        .radius(7.)
        .hover(hover(p))
        .press(hover(p))
        .child(pic(&i::MARK, 20., p.fg))
        .child(
            text("Kanivet")
                .font(TextStyle::new(13., 600.).tracking(-0.2).lh(15.))
                .color(p.fg),
        )
        .on_press(|_: &mut Workspace, tx: &mut rune::Tx| tx.focus("kanivet-logo", false))
}

pub(super) fn control(key: &str, title: &str, svg: &'static Icon, p: P, enabled: bool) -> El {
    let b = area(key, title, p)
        .size(30., 28.)
        .center()
        .help(title.to_string())
        .hover_group_pointer()
        .child(pic(svg, 16., p.sub).group_color(if enabled { p.fg } else { p.sub }));
    if enabled {
        b.hover(hover(p))
    } else {
        b.focusable(false).hover(CLEAR).press(CLEAR).opacity(0.35)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::{Env, Runtime};

    #[test]
    fn sidebar_pin_button_moves_the_group_without_toggling_it() {
        let mut rt = setup("pods");
        assert!(rt.find("pin-overview").is_none());
        assert!(rt.find("pin-issues").is_none());
        assert!(rt.find("pin-pods").is_none());
        assert!(rt.find("pin-Cluster settings").is_none());
        let before = rt.state.grid.sidebar.expanded.clone();
        let pos = rt.find("pin-workloads").unwrap();
        assert_eq!(pos, (260., 190.));
        rt.pointer_move(pos.0, pos.1);
        click(&mut rt, "pin-workloads");
        assert!(rt.state.sidebar_pins.contains("workloads"));
        assert!(rt.find("section-pinned").is_some());
        assert_eq!(rt.state.grid.sidebar.expanded, before);
        click(&mut rt, "section-pinned");
        assert!(rt.find("pin-workloads").is_none());
        click(&mut rt, "pin-networking");
        assert!(rt.find("pin-workloads").is_some());
        click(&mut rt, "pin-workloads");
        assert!(!rt.state.sidebar_pins.contains("workloads"));
        assert!(rt.state.sidebar_pins.contains("networking"));
        assert_eq!(rt.state.grid.sidebar.expanded, before);
    }

    #[test]
    fn desktop_title_and_wide_controls_match_their_activation_rules() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        let mut rt = Runtime::new(s, render, (1820., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        let current = rt.state.desk.current().cluster.clone();
        assert!(rt.find("appearance").is_some());
        click(&mut rt, "kanivet-logo");
        assert_eq!(rt.state.desk.current().cluster, current);
        assert!(rt.state.menu.is_none() && rt.state.desk.picker.is_none());
        click(&mut rt, "toggle-controls");
        assert!(rt.find("appearance").is_none());
        click(&mut rt, "toggle-controls");
        assert!(rt.find("appearance").is_some());
    }
}

// Manual kubeconfig logins have one entry point. Drawing a banner, restoring
// the workspace or receiving a watch error must never run a credential plugin.
fn local_issue<'a>(s: &'a Workspace, cluster: &str) -> Option<(&'static str, &'a str)> {
    let m = &s.manager;
    let status = m.status(cluster);
    if m.context_disabled(cluster) {
        return Some((
            "Context Disabled",
            "Context disabled in Kanivet. Enable it in the cluster selector.",
        ));
    }
    let title = match inventory::val(status, "errorCode") {
        "login_required" => "Sign-in Required",
        "login_failed" => "Authentication Failed",
        _ => return None,
    };
    Some((
        title,
        status["error"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("Sign-in required. Click Reconnect to run the credential plugin."),
    ))
}

pub(super) fn login_banner(s: &Workspace, p: P, w: f32) -> Option<El> {
    let name = &s.desk.current().cluster;
    let (title, reason) = local_issue(s, name)?;
    let mut card = col()
        .key("context-alert")
        .w((w - 32.).clamp(170., 480.))
        .padding(20.)
        .gap(14.)
        .radius(12.)
        .fill(p.card)
        .border(1., p.line)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.)
                .child(pic(&i::LOCK, 26., p.orange))
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .gap(3.)
                        .child(label(title, 16., 600., p.fg))
                        .child(label(name, 12.5, 500., p.sub).help(name.clone())),
                ),
        )
        .child(
            text(reason.to_owned())
                .wrap()
                .w_full()
                .font(TextStyle::new(13., 400.).lh(19.))
                .color(p.sub),
        );
    if s.manager.needs_login(name) {
        let cluster = name.clone();
        let busy = s.manager.context_busy(name);
        let caption = if busy { "Retrying…" } else { "Reconnect" };
        let button = area("context-reconnect", caption, p)
            .h(30.)
            .px(14.)
            .fill(p.blue)
            .gap(7.)
            .child(pic(&i::RELOAD, 14., WHITE))
            .child(label(caption, 13., 500., WHITE));
        let button = if busy || !s.desk.ready {
            button.disabled(true).opacity(0.55)
        } else {
            button.on_press(move |s: &mut Workspace| s.manual_login(&cluster))
        };
        card = card.child(row().w_full().child(space()).child(button));
    }
    Some(col().w(w).h_full().center().child(card))
}

pub(super) fn cluster_error<'a>(s: &'a Workspace, cluster: &str) -> Option<&'a str> {
    if let Some((_, message)) = local_issue(s, cluster) {
        return Some(message);
    }
    let grid = if s.desk.current().cluster == cluster {
        &s.grid
    } else {
        s.saved.get(cluster)?
    };
    grid.watch_errors
        .iter()
        .find_map(|(&id, reason)| grid.pane_of(id).is_some().then_some(reason.as_str()))
}

// A failed watch on a healthy local service can recover independently of
// the backend process. Permission errors stay local to the cluster tab.
pub(super) fn connection(s: &Workspace, p: P) -> Option<El> {
    let d = &s.desk;
    if s.demo {
        return None;
    }
    let (title, ink, reason) =
        if !d.ready {
            if d.backend == "Starting local backend…" {
                ("Connecting", p.blue, d.backend.as_str())
            } else {
                ("Backend offline", p.red, d.backend.as_str())
            }
        } else if s.grid.watch_errors.iter().any(|(&id, reason)| {
            s.grid.pane_of(id).is_some() && reason == "Disconnected · retrying"
        }) {
            (
                "Reconnecting",
                p.orange,
                "Backend connected, resource stream reconnecting",
            )
        } else {
            return None;
        };
    Some(
        row()
            .key("connection-status")
            .h(20.)
            .center_y()
            .px(8.)
            .gap(6.)
            .radius(5.)
            .fill(ink.alpha(0.13))
            .help(reason.to_owned())
            .child(el().size(7., 7.).radius(4.).fill(ink))
            .child(label(title, 11.5, 500., ink)),
    )
}

#[cfg(test)]
mod health_checks {
    use super::*;
    use crate::tests::{settle, setup};
    use engine::Update;
    #[test]
    fn tab_watch_error_is_scoped_survives_parking_and_clears_on_recovery() {
        let mut rt = setup("pods");
        let cluster = rt.state.desk.current().cluster.clone();
        let id = rt.state.desk.watch_id;
        rt.update(move |s, _| s.receive(vec![Update::Stream(id, Err("Access failed".into()))]));
        settle(&mut rt);
        assert!(rt.find("tab-error-0").is_some());
        rt.update(|s, _| {
            s.pick(Picker::Cluster);
            s.choose("demo-east")
        });
        settle(&mut rt);
        assert!(rt.find("tab-error-0").is_some());
        assert!(rt.find("tab-error-1").is_none());
        assert_eq!(cluster_error(&rt.state, &cluster), Some("Access failed"));
        rt.update(|s, _| s.switch(0));
        let next = rt.state.desk.watch_id;
        rt.update(move |s, _| {
            s.receive(vec![Update::Stream(
                next,
                Ok(serde_json::json!({"type":"sync_complete","epoch":93,"itemCount":0})),
            )])
        });
        settle(&mut rt);
        assert!(rt.find("tab-error-0").is_none());
    }
    #[test]
    fn connection_indicates_service_failure_separately_from_failed_watches() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.demo = false;
            s.receive(vec![Update::Reset("Local service exited".into())])
        });
        settle(&mut rt);
        assert!(rt.find("connection-status").is_some());
        rt.update(|s, _| s.receive(vec![Update::Ready(vec!["demo-west".to_owned()])]));
        settle(&mut rt);
        assert!(rt.find("connection-status").is_none());
        let id = rt.state.desk.watch_id;
        rt.update(move |s, _| {
            s.receive(vec![Update::Stream(
                id,
                Err("Disconnected · retrying".into()),
            )])
        });
        settle(&mut rt);
        assert!(rt.find("connection-status").is_some());
    }
}
