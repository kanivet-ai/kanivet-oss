//! Scope the empty state, retry and namespace shortcuts to the displayed
//! resource table. The focused list may be in a different split.
use super::*;
use std::time::Instant;

const QUIET: Duration = Duration::from_millis(500);
pub(super) const BANNER_HEIGHT: f32 = 28.;

// ResourceTable.tsx error state glyph.
static ALERT: Icon = Icon {
    name: "kanivet-list-error",
    view: 24.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M10.3 3.9 1.8 18.1a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><path d="M12 9v4m0 4h.01"/></g>"#,
};

fn printer_text(value: &str, date: bool, now: i64) -> (String, Option<Health>) {
    if value.is_empty() {
        return ("-".into(), None);
    }
    if date {
        return (inventory::age_at(inventory::timestamp(value), now), None);
    }
    let tint = match value.to_ascii_lowercase().as_str() {
        "true" => Some(Health::Good),
        "false" => Some(Health::Problem),
        "unknown" => Some(Health::Waiting),
        _ => None,
    };
    (value.to_string(), tint)
}
pub(super) fn printer_value(value: &str, date: bool, now: i64, p: P, fg: Color) -> El {
    let (text, tone) = printer_text(value, date, now);
    if let Some(health) = tone {
        let ink = match health {
            Health::Good => p.green,
            Health::Problem => p.red,
            _ => p.orange,
        };
        row()
            .h(20.)
            .center_y()
            .px(7.)
            .radius(6.)
            .fill(ink.alpha(0.13))
            .child(label(&text, 12., 500., ink))
            .help(value.to_string())
    } else {
        label(text, 12.5, 400., fg).help(value.to_string())
    }
}

// Transport loss masks the affected resource table only. Errors such as denied
// reads still use the list banner, so their Retry control stays reachable.
static RECONNECT: Icon = Icon {
    name: "resource-reconnect",
    view: 24.,
    body: r#"<path d="M20 5v6h-6m6 0a8 8 0 1 0-2 7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(super) fn connection_overlay(s: &Workspace, id: Id, p: P, w: f32, h: f32) -> Option<El> {
    let d = s.list(id);
    if !s.list_blocked(id) {
        return None;
    }
    let (title, message, symbol) = if !d.ready {
        (
            "Backend Offline",
            "Unable to connect to Kanivet backend. Displayed data may be stale.",
            pic(&ALERT, 20., p.orange),
        )
    } else {
        let (title, message) = if d.inventory.sync_started.is_some() {
            ("Reconnecting", "Restoring connection to server...")
        } else {
            (
                "Connection Lost",
                "Real-time updates paused. Reconnecting...",
            )
        };
        let phase = if s.demo {
            0.
        } else {
            time::OffsetDateTime::now_utc().nanosecond() as f32 * 1.0e-9
        };
        (
            title,
            message,
            pic(&RECONNECT, 21., p.blue).rotate(phase * std::f32::consts::TAU),
        )
    };
    let width = (w - 24.).clamp(
        1.,
        match title {
            "Backend Offline" => 380.,
            "Connection Lost" => 317.,
            _ => 266.,
        },
    );
    let content = col()
        .w(width)
        .px(28.)
        .pt(22.)
        .pb(24.)
        .items_center()
        .radius(12.)
        .fill(p.win)
        .box_shadow(rune::Shadow {
            y: 30.,
            blur: 86.,
            spread: -20.,
            color: Color::BLACK.alpha(if p.dark { 0.8 } else { 0.45 }),
            ..Default::default()
        })
        .box_shadow(rune::Shadow {
            spread: 0.5,
            color: if p.dark {
                WHITE.alpha(0.12)
            } else {
                Color::BLACK.alpha(0.18)
            },
            ..Default::default()
        })
        .child(el().h(24.).w_full().center().child(symbol))
        .child(el().h(14.))
        .child(
            label(title, 15., 600., p.fg)
                .font(TextStyle::new(15., 600.).tracking(-0.2).lh(22.5))
                .key(key_in(id, "connection-title"))
                .h(22.5),
        )
        .child(el().h(4.))
        .child(
            text(message.to_owned())
                .key(key_in(id, "connection-description"))
                .w_full()
                .wrap()
                .font(TextStyle::new(13., 400.).lh(18.85))
                .align(rune::Align::Center)
                .color(p.sub),
        )
        .child(el().h(10.));
    Some(
        col()
            .key(key_in(id, "connection-overlay"))
            .role("status")
            .label(format!("{title}. {message}"))
            .absolute(0., 36.)
            .size(w, (h - 36.).max(0.))
            .center()
            .fill(Color::BLACK.alpha(if p.dark { 0.38 } else { 0.18 }))
            .child(content),
    )
}

fn current(s: &Workspace, id: Id, watch: u64) -> bool {
    s.grid.pane_of(id).is_some()
        && s.list(id).watch_id == watch
        && s.list(id).current().cluster == s.desk.current().cluster
}
fn namespace(s: &mut Workspace, id: Id, watch: u64, ns: &str) {
    if !current(s, id, watch) || s.list(id).current().ns == ns {
        return;
    }
    s.grid.focus_list(id);
    // Reuse the picker transition, including checked UIDs and detached details.
    s.pick(Picker::Namespace);
    s.choose(ns);
}
pub(super) fn namespace_cell(id: Id, watch: u64, item: &Item, ink: Color) -> El {
    if item.ns.is_empty() {
        return label("-", 12.5, 400., ink);
    }
    let name = item.ns.clone();
    let title = format!("Filter by namespace: {name}");
    row()
        .key(key_in(id, &format!("namespace-{}", item.key)))
        .role("button")
        .focusable(true)
        .label(title.clone())
        .help(title)
        .min_w(0.)
        .shrink()
        .h(26.)
        .center_y()
        .child(label(&name, 12.5, 400., ink))
        .on_press(move |s: &mut Workspace| namespace(s, id, watch, &name))
}

fn issue_query(q: &str) -> &str {
    // healthActions.searchIssues strips only the leading reason qualifier.
    if q.get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("reason:"))
    {
        &q[7..]
    } else {
        q
    }
}
fn search_issues(s: &mut Workspace, id: Id, watch: u64) {
    if !current(s, id, watch) || !s.list(id).inventory.live {
        return;
    }
    let Some(filter) = s.filter(id) else { return };
    let raw = filter.query.text.trim();
    if raw.is_empty() || s.desk.current().cluster.is_empty() {
        return;
    }
    let query = TextEdit::new(issue_query(raw));
    s.grid.focus_list(id);
    s.open_panel(Page::Issues);
    if s.panel.page == Page::Issues {
        s.panel.filter = query;
    }
}

fn retry_button(id: Id, watch: u64, compact: bool, p: P) -> El {
    let (key, title) = if compact {
        ("retry-list-now", "Retry now")
    } else {
        ("retry-list", "Retry")
    };
    let b = area(key_in(id, key), title, p)
        .center()
        .px(if compact { 8. } else { 12. })
        .h(if compact { 23. } else { 28. })
        .radius(7.)
        .child(label(
            title,
            if compact { 12. } else { 12.5 },
            500.,
            if compact { p.blue } else { WHITE },
        ))
        .on_press(move |s: &mut Workspace| {
            if current(s, id, watch) {
                // A disconnected replay has no producer for a fresh snapshot.
                // Keep the previous rows while it waits, exactly as a live retry does.
                if s.demo && !s.list(id).inventory.live {
                    s.list_mut(id).retry_list()
                } else {
                    s.refresh_list(id)
                }
            }
        });
    if compact {
        b
    } else {
        b.fill(p.blue)
            .hover(p.blue.alpha(0.85))
            .box_shadow(tab_shadow(true, p))
    }
}
fn age(last: Instant) -> String {
    let secs = last.elapsed().as_secs();
    match secs {
        0..60 => "less than a minute ago".into(),
        60..3600 => format!("{}m ago", secs / 60),
        3600..86400 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86400),
    }
}
fn banner_message(inv: &inventory::Inventory) -> Option<String> {
    if inv.live {
        return None;
    }
    let ago = inv.last_sync.map(age);
    if let Some(start) = inv.sync_started {
        if ago.is_none() && start.elapsed() < QUIET {
            return None;
        }
        let time = ago.unwrap_or_else(|| "an earlier session".into());
        return Some(format!(
            "Syncing — showing data from {time} until the live list arrives."
        ));
    }
    let reason = inv.note.trim().trim_end_matches(['.', ' ']);
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(" — {reason}")
    };
    let data = match ago {
        Some(time) => format!("Showing data from {time}."),
        None => "Showing data from an earlier session.".into(),
    };
    Some(format!("Not updating{reason}. {data} Retrying…"))
}

pub(super) fn lost(s: &Workspace, id: Id, p: P) -> Option<El> {
    let d = s.list(id);
    let watch = d.watch_id;
    if !d.inventory.live || d.selected.is_some() {
        return None;
    }
    let identity = d.lost_selection.clone()?;
    let replacement = d
        .inventory
        .rows
        .get(&identity.0)
        .filter(|item| !item.uid.is_empty() && item.uid != identity.1);
    let title = if replacement.is_some() {
        "This resource was deleted and created again."
    } else {
        "This resource no longer exists"
    };
    let message = format!("{title} · {}", identity.0.trim_start_matches('/'));
    let mut bar = row()
        .w_full()
        .h(BANNER_HEIGHT)
        .center_y()
        .px(9.)
        .gap(6.)
        .key(key_in(id, "lost-selection"))
        .role("status")
        .label(message.clone())
        .fill(p.orange.alpha(0.10))
        .child(pic(&ALERT, 15., p.orange))
        .child(
            label(&message, 12., 400., p.fg)
                .w(0.)
                .grow(1.)
                .help(message),
        );
    if let Some(item) = replacement {
        let key = item.key.clone();
        let uid = item.uid.clone();
        let lost = identity.clone();
        bar = bar.child(
            area(key_in(id, "view-replacement"), "Show new resource", p)
                .h(23.)
                .px(6.)
                .child(label("Show new resource", 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| {
                    if !current(s, id, watch) {
                        return;
                    }
                    let d = s.list(id);
                    if d.inventory.live
                        && d.lost_selection.as_ref() == Some(&lost)
                        && d.inventory.rows.get(&key).is_some_and(|row| row.uid == uid)
                    {
                        s.record();
                        s.select_from(id, &key);
                    }
                }),
        );
    }
    Some(
        bar.child(
            tool(
                &key_in(id, "dismiss-lost"),
                "Dismiss resource status",
                &i::X,
                p,
            )
            .size(22., 22.)
            .on_press(move |s: &mut Workspace| {
                if current(s, id, watch) && s.list(id).lost_selection.as_ref() == Some(&identity) {
                    s.list_mut(id).lost_selection = None;
                }
            }),
        ),
    )
}

pub(super) fn banner(d: &Desk, id: Id, p: P) -> Option<El> {
    let message = banner_message(&d.inventory)?;
    let stale = d.inventory.sync_started.is_none();
    let color = if stale { p.orange } else { p.blue };
    let mut bar = row()
        .key(key_in(id, "list-freshness"))
        .role("status")
        .label(message.clone())
        .w_full()
        .h(BANNER_HEIGHT)
        .pl(12.)
        .pr(8.)
        .center_y()
        .gap(8.)
        .fill(color.alpha(match (stale, p.dark) {
            (true, true) => 0.16,
            (false, true) => 0.18,
            _ => 0.12,
        }))
        .child(dot(7., color))
        .child(
            label(&message, 12., 400., if stale { p.fg } else { p.sub })
                .key(key_in(id, "freshness-description"))
                .w(0.)
                .grow(1.)
                .help_when_truncated(message),
        );
    if stale && d.ready {
        bar = bar.child(retry_button(id, d.watch_id, true, p))
    }
    if !stale {
        // The layout reserves the strip immediately. Avoid flashing a notice
        // during fast refreshes and preserve the table's scroll position.
        return Some(
            col()
                .key(key_in(id, &format!("list-sync-{}", d.watch_id)))
                .w_full()
                .h(BANNER_HEIGHT)
                .transition(rune::Transition::asymmetric(
                    rune::Transition::opacity(),
                    rune::Transition::identity(),
                ))
                .enter_delay(QUIET.as_secs_f32())
                .child(bar),
        );
    }
    Some(bar)
}

pub(super) fn empty(s: &Workspace, id: Id, width: f32, p: P) -> El {
    let d = s.list(id);
    let watch = d.watch_id;
    let t = d.current();
    let inv = &d.inventory;
    let q = s
        .filter(id)
        .map(|f| f.query.text.trim())
        .unwrap_or_default();
    let box_width = width.max(0.);
    let centered = |child| row().w_full().center().child(child);
    let message = |key: &str, v: &str, c: Color| {
        centered(
            text(v.to_owned())
                .key(key_in(id, key))
                .font(TextStyle::new(13., if c == p.red { 500. } else { 400. }))
                .color(c)
                .wrap()
                .max_w((box_width - 40.).max(40.)),
        )
    };
    let body = col().w(box_width).px(20.).pt(48.).gap(10.);
    let content = if t.cluster.is_empty() {
        body.child(message(
            "select-resource",
            "Select a resource from the tree to view items",
            p.sub,
        ))
    } else if let Some(start) = inv.sync_started {
        if start.elapsed() < QUIET {
            return el();
        }
        body.child(message("loading-resources", "Loading resources...", p.sub))
    } else if !inv.live {
        let error = if inv.note.is_empty() {
            &d.backend
        } else {
            &inv.note
        };
        let body = body
            .child(centered(pic(&ALERT, 22., p.dim)).pb(4.))
            .child(message("list-error", error, p.red));
        if d.ready {
            body.child(centered(retry_button(id, watch, false, p)).pt(4.))
        } else {
            body
        }
    } else if !q.is_empty() {
        body.child(message(
            "no-matching-rows",
            &format!("No rows match “{q}” in this scope."),
            p.sub,
        ))
        .child(centered(
            area(key_in(id, "search-issues"), "Search Issues", p)
                .center()
                .h(28.)
                .px(12.)
                .radius(7.)
                .fill(p.card)
                .border(0.5, p.line)
                .box_shadow(tab_shadow(true, p))
                .child(label("Search Issues", 12.5, 500., p.fg))
                .on_press(move |s: &mut Workspace| search_issues(s, id, watch)),
        ))
    } else if !t.kind.namespace(&t.ns).is_empty()
        && !d.ns_error
        && inv.rows.is_empty()
        && s.count(t.kind.2, t.kind.1).is_some_and(|total| total > 0)
    {
        body.child(message(
            "namespace-empty",
            "No resources in selected namespace",
            p.sub,
        ))
        .child(centered(
            area(key_in(id, "show-all-namespaces"), "Show all namespaces", p)
                .center()
                .h(26.)
                .px(11.)
                .radius(7.)
                .fill(p.card)
                .border(0.5, p.line)
                .box_shadow(tab_shadow(true, p))
                .child(label("Show all namespaces", 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| namespace(s, id, watch, "")),
        ))
    } else {
        body.child(message("resources-empty", "No resources found", p.sub))
    };
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Request, Update};
    use crate::tests::{click, input, settle, setup};
    use serde_json::json;
    use std::sync::mpsc;

    #[test]
    fn search_issues_uses_the_source_pane_and_preserves_a_returning_query() {
        let mut rt = setup("pods");
        click(&mut rt, "split-v");
        click(&mut rt, "deployments");
        let id = rt.state.grid.active().unwrap();
        input(&mut rt, &key_in(id, "resource-search"), "ReAsOn:restarted");
        rt.update(|s, _| s.grid.focus_list(0));
        settle(&mut rt);
        assert!(rt.find(&key_in(id, "no-matching-rows")).is_some());
        click(&mut rt, &key_in(id, "search-issues"));
        assert_eq!(rt.state.grid.active(), Some(id));
        assert_eq!(rt.state.panel.page, Page::Issues);
        assert_eq!(rt.state.panel.filter.text, "restarted");
        assert!(rt.find("report-row-0").is_some());
        click(&mut rt, "issues-clear");
        assert!(rt.state.panel.filter.text.is_empty());
        click(&mut rt, "panel-close");
        assert_eq!(rt.state.filter(id).unwrap().query.text, "ReAsOn:restarted");
        assert_eq!(rt.state.visible_in(0).len(), 13);
        assert_eq!(issue_query("pod reason:oom"), "pod reason:oom");
        assert_eq!(issue_query("测试测试"), "测试测试");
    }

    #[test]
    fn issues_retry_preserves_filter_and_matches_group_members() {
        let mut rt = setup("pods");
        let (tx, rx) = mpsc::channel();
        rt.update(|s, _| {
            s.demo = false;
            s.desk.tx = Some(tx);
        });
        let request = || {
            rx.try_iter()
                .find_map(|r| match r {
                    Request::Operation(n, path, None)
                        if path == "cluster-health/issues?cluster=demo%2Dwest&refresh=1" =>
                    {
                        Some(n)
                    }
                    _ => None,
                })
                .expect("scoped issues request")
        };
        input(&mut rt, "resource-search", "reason:needle");
        click(&mut rt, "search-issues");
        let first = request();
        rt.update(|s, _| s.panel_response(first, Err("Permission denied".into())));
        settle(&mut rt);
        assert!(rt.find("issues-load-error").is_some());
        assert!(rt.find("issues-empty").is_none());
        click(&mut rt, "issues-retry");
        let next = request();
        assert_ne!(next, first);
        rt.update(|s, _| {
            s.panel_response(
                next,
                Ok(json!({"issues":[
                    {"title":"Event", "reason":"Needle"},
                    {"title":"Group", "virtualOwner":"needle-02"},
                    {"title":"Pods", "affected":[{"name":"NEEDLE-03"}]},
                    {"title":"Obj", "resource":{"namespace":"dev-needle"}},
                    {"title":"Different", "severity":"needle"}
                ]})),
            )
        });
        settle(&mut rt);
        assert_eq!(rt.state.panel.filter.text, "needle");
        for i in 0..4 {
            assert!(rt.find(&format!("report-row-{i}")).is_some());
        }
        assert!(rt.find("report-row-4").is_none());
        click(&mut rt, "issues-clear");
        assert!(rt.find("report-row-4").is_some());
        input(&mut rt, "panel-filter", "impossible");
        assert!(rt.find("issues-no-matches").is_some());
        assert!(rt.find("issues-empty").is_none());
    }

    #[test]
    fn printer_cells_are_typed_and_scoped() {
        let row = serde_json::json!({"name":"example","printerColumns":[{"name":"Programmed","value":"Unknown","type":"string"},{"name":"Accepted at","type":"date","value":"2026-01-01T00:00:00Z"}]});
        let gateway = Kind(
            "Gateways",
            "gateways",
            "gateway.networking.k8s.io",
            "Gateway",
        );
        let object = Item::from(&row, gateway);
        assert_eq!(object.cells[2], "Unknown");
        assert_eq!(
            printer_text(&object.cells[2], false, 0).1,
            Some(Health::Waiting)
        );
        assert_eq!(printer_text("TRUE", false, 0).1, Some(Health::Good));
        assert_eq!(printer_text("false", false, 0).1, Some(Health::Problem));
        assert_eq!(printer_text("", true, 0).0, "-");
        let date = &object.printer[1];
        assert_eq!(
            printer_text(
                &date.value,
                date.date,
                inventory::timestamp(&date.value) + 121
            )
            .0,
            "2m"
        );
        assert!(
            Item::from(&row, Kind("Secrets", "secrets", "", "Secret"))
                .printer
                .is_empty()
        );
    }
    #[test]
    fn namespace_empty_recovery_and_cell_filter_go_through_picker_transition() {
        let mut rt = setup("pods");
        click(&mut rt, "namespace");
        click(&mut rt, "choice-default");
        assert!(rt.find("namespace-empty").is_some());
        assert!(rt.state.visible().is_empty());
        click(&mut rt, "show-all-namespaces");
        assert_eq!(rt.state.desk.current().ns, "");
        assert_eq!(rt.state.visible().len(), 13);
        click(&mut rt, "check-0");
        assert_eq!(rt.state.filter(0).unwrap().checked.len(), 1);
        click(&mut rt, "namespace-shop/cart-747d9755-rfrvk");
        assert_eq!(rt.state.desk.current().ns, "shop");
        assert!(rt.state.filter(0).unwrap().checked.is_empty());
        assert!(rt.state.desk.item().is_none());
        assert_eq!(rt.state.visible().len(), 9);
        let old = rt.state.desk.watch_id;
        rt.update(|s, _| {
            s.desk.refresh();
            namespace(s, 0, old, "default");
        });
        assert_eq!(rt.state.desk.current().ns, "shop");
    }

    #[test]
    fn unknown_and_inaccessible_namespace_totals_do_not_offer_recovery() {
        let mut rt = setup("pods");
        click(&mut rt, "namespace");
        click(&mut rt, "choice-default");
        rt.update(|s, _| s.desk.ns_error = true);
        settle(&mut rt);
        assert!(rt.find("show-all-namespaces").is_none());
        assert!(rt.find("resources-empty").is_some());
        rt.update(|s, _| {
            s.demo = false;
            s.desk.ns_error = false;
        });
        settle(&mut rt);
        assert_eq!(rt.state.count("", "pods"), None);
        assert!(rt.find("show-all-namespaces").is_none());
        rt.update(|s, _| s.demo = true);
        input(&mut rt, "resource-search", "absent");
        assert!(rt.find("search-issues").is_some());
        assert!(rt.find("show-all-namespaces").is_none());
    }

    #[test]
    fn connection_blocker_is_scoped_and_recovers_on_a_complete_snapshot() {
        let mut rt = setup("pods");
        click(&mut rt, "split-v");
        click(&mut rt, "deployments");
        let id = rt.state.grid.active().unwrap();
        let watch = rt.state.list(id).watch_id;
        rt.update(move |s, _| {
            assert!(s.demo && s.desk.tx.is_none());
            s.receive(vec![Update::Stream(
                watch,
                Err("Disconnected · retrying".into()),
            )]);
        });
        settle(&mut rt);
        let inert = |rt: &rune::Runtime<Workspace>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .unwrap()
                .inert
        };
        assert!(rt.find(&key_in(id, "connection-overlay")).is_some());
        assert!(rt.find("connection-overlay").is_none());
        assert!(inert(&rt, &key_in(id, "resource-search")));
        assert!(!inert(&rt, "resource-search"));
        assert!(!inert(&rt, "workloads"));
        assert!(rt.find(&key_in(id, "retry-list-now")).is_none());
        rt.update(move |s,_| s.receive(vec![Update::Stream(watch,
            Ok(json!({"type":"bulk_list","epoch":92,"items":[{"kind":"Deployment","namespace":"shop","name":"only","uid":"one"}]}))
        )]));
        settle(&mut rt);
        assert!(rt.find(&key_in(id, "connection-overlay")).is_some());
        rt.update(move |s, _| {
            s.receive(vec![Update::Stream(
                watch,
                Ok(json!({"type":"sync_complete","epoch":92,"itemCount":1})),
            )])
        });
        settle(&mut rt);
        assert!(rt.find(&key_in(id, "connection-overlay")).is_none());
        assert!(!inert(&rt, &key_in(id, "resource-search")));
        assert_eq!(rt.state.visible_in(id).len(), 1);
        assert_eq!(rt.state.visible_in(0).len(), 13);
    }

    #[test]
    fn lost_watch_dismisses_namespace_and_cannot_block_a_replacement() {
        let mut rt = setup("pods");
        let old = rt.state.desk.watch_id;
        click(&mut rt, "namespace");
        assert!(rt.find("choice-shop").is_some());
        rt.update(move |s, _| {
            assert!(s.demo && s.desk.tx.is_none());
            s.receive(vec![Update::Stream(
                old,
                Err("Disconnected · retrying".into()),
            )]);
        });
        settle(&mut rt);
        assert!(rt.state.list_blocked(0));
        assert!(rt.find("choice-shop").is_none());
        assert!(rt.state.namespace_target().is_none());
        rt.update(move |s, _| {
            s.desk.retry_list();
            assert_ne!(s.desk.watch_id, old);
            s.receive(vec![Update::Stream(
                old,
                Err("Disconnected · retrying".into()),
            )]);
        });
        settle(&mut rt);
        assert!(rt.state.watch_error(0).is_none());
        assert!(rt.find("connection-overlay").is_none());
        assert!(rt.find("tab-error-0").is_none());
        assert_eq!(rt.state.visible().len(), 13);
        click(&mut rt, "namespace");
        assert!(rt.find("choice-shop").is_some());
    }

    #[test]
    fn interrupted_focused_retry_rejects_late_results_and_permission_errors_stay_local() {
        let mut rt = setup("stale");
        let watch = rt.state.desk.watch_id;
        assert!(rt.find("connection-overlay").is_none());
        assert!(rt.find("retry-list-now").is_some());
        click(&mut rt, "retry-list-now");
        let next = rt.state.desk.watch_id;
        assert_ne!(next, watch);
        assert_eq!(rt.state.visible().len(), 13);
        assert!(rt.state.desk.inventory.awaiting_replacement);
        let opacity = |rt: &rune::Runtime<Workspace>| {
            let item = rt
                .elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some("freshness-description"))
                .expect("reserved banner");
            item.opacity * item.layer_opacity
        };
        assert_eq!(opacity(&rt), 0.);
        for _ in 0..4 {
            settle(&mut rt);
        }
        assert!(opacity(&rt) > 0.99);
        assert!(rt.find("retry-list-now").is_none());
        rt.update(move |s, _| {
            s.receive(vec![Update::Stream(
                watch,
                Ok(json!({"type":"sync_complete","epoch":92,"itemCount":0})),
            )])
        });
        assert_eq!(rt.state.visible().len(), 13);
        assert!(!rt.state.desk.inventory.live);
        rt.update(move |s, _| s.receive(vec![Update::Stream(next, Err("Forbidden".into()))]));
        settle(&mut rt);
        assert!(!rt.state.desk.inventory.awaiting_replacement);
        assert!(rt.find("connection-overlay").is_none());
        assert!(rt.find("retry-list-now").is_some());
        rt.update(move |s, _| {
            s.receive(vec![Update::Stream(
                next,
                Ok(json!({"type":"sync_complete","epoch":93,"itemCount":0})),
            )])
        });
        settle(&mut rt);
        assert!(rt.state.desk.inventory.live);
        assert!(rt.state.visible().is_empty());
        assert!(rt.find("list-freshness").is_none());
        assert!(rt.find("retry-list-now").is_none());
    }

    #[test]
    fn retry_keeps_stale_rows_only_until_the_next_matching_snapshot() {
        let mut rt = setup("pods");
        click(&mut rt, "split-v");
        click(&mut rt, "deployments");
        let id = rt.state.grid.active().unwrap();
        let other_watch = rt.state.desk.watch_id;
        let old = rt.state.list(id).watch_id;
        let (tx, rx) = mpsc::channel();
        rt.update(|s, _| {
            s.grid.focus_list(0);
            s.demo = false;
            let d = s.list_mut(id);
            d.tx = Some(tx);
            d.receive(Update::Stream(old, Err("Watch failed.".into())));
            d.inventory.last_sync = Some(Instant::now() - Duration::from_secs(305));
            assert_eq!(
                banner_message(&d.inventory).unwrap(),
                "Not updating — Watch failed. Showing data from 5m ago. Retrying…"
            );
        });
        settle(&mut rt);
        click(&mut rt, &key_in(id, "retry-list-now"));
        let next = rt.state.list(id).watch_id;
        assert_ne!(next, old);
        assert_eq!(other_watch, rt.state.desk.watch_id);
        assert_eq!(rt.state.visible_in(id).len(), 7);
        assert!(!rt.state.list(id).inventory.live);
        assert!(rt.find(&key_in(id, "list-freshness")).is_some());
        assert!(rt.find(&key_in(id, "retry-list-now")).is_none());
        assert!(
            rx.try_iter()
                .any(|r| matches!(r, Request::Watch(n,c,g,_,k,ns)
            if n==next && c=="demo-west" && g=="apps" && k=="deployments" && ns.is_empty()))
        );
        rt.update(|s, _| {
            let d = s.list_mut(id);
            d.receive(Update::Stream(old, Err("Late error".into())));
            assert!(d.inventory.sync_started.is_some());
            d.inventory.sync_started = Some(Instant::now() - Duration::from_secs(2));
        });
        settle(&mut rt);
        assert!(rt.find(&key_in(id, "list-freshness")).is_some());
        assert!(rt.find(&key_in(id, "retry-list-now")).is_none());
        rt.update(|s, _| {
            s.list_mut(id).receive(Update::Stream(
                next,
                Ok(json!({"type":"sync_complete","epoch":93,"itemCount":0})),
            ))
        });
        settle(&mut rt);
        assert!(rt.state.list(id).inventory.live);
        assert!(rt.state.visible_in(id).is_empty());
        assert!(rt.find(&key_in(id, "resources-empty")).is_some());
        assert!(rt.find(&key_in(id, "list-freshness")).is_none());
    }

    #[test]
    fn empty_error_takes_priority_over_search_and_quiet_period_resets_on_retry() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.demo = false;
            s.desk.tab().ns = "other".into();
            s.desk.retry_list();
            assert!(s.desk.inventory.rows.is_empty());
            assert!(s.desk.inventory.last_sync.is_none());
            s.filter_mut(0).query = TextEdit::new("unknown");
            s.desk.inventory.stale("forbidden");
        });
        settle(&mut rt);
        assert!(rt.find("list-error").is_some());
        assert!(rt.find("search-issues").is_none());
        click(&mut rt, "retry-list");
        assert!(rt.find("list-error").is_none());
        assert!(rt.find("loading-resources").is_none());
        assert!(rt.find("search-issues").is_none());
        rt.update(|s, _| {
            s.desk.inventory.sync_started = Some(Instant::now() - Duration::from_secs(2))
        });
        settle(&mut rt);
        assert!(rt.find("loading-resources").is_some());
    }
}

// Electron NodeLoadMeter uses pressure colors for usage alone. A fully
// requested node can still be healthy and requests can exceed allocatable.
pub(super) fn node_meter(
    meters: &resources::NodeMeters,
    column: usize,
    value: &str,
    p: P,
    ink: Color,
    selected: bool,
) -> El {
    let Some(percent) = meters.percent(column) else {
        return label("-", 12.5, 400., if selected { ink } else { p.sub })
            .help(meters.help(column));
    };
    let usage = matches!(column, 6 | 8);
    let color = if !usage {
        p.blue
    } else if percent >= 90. {
        p.red
    } else if percent >= 75. {
        p.orange
    } else {
        p.green
    };
    let mut bar =
        row()
            .w(24.)
            .h(4.)
            .radius(2.)
            .fill(if selected { WHITE.alpha(0.26) } else { p.ctrl });
    if percent > 0. {
        bar = bar.child(
            el().w((percent.min(100.) * 0.24) as f32)
                .h(4.)
                .radius(2.)
                .fill(if selected && !usage { WHITE } else { color }),
        );
    }
    row()
        .min_w(0.)
        .center_y()
        .gap(5.)
        .help(meters.help(column))
        .child(bar)
        .child(
            label(
                value,
                12.5,
                400.,
                if usage && percent >= 90. && !selected {
                    p.red
                } else {
                    ink
                },
            )
            .font(TextStyle::new(12.5, 400.).features("'tnum' 1")),
        )
}
