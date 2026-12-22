//! Application-row navigation. A context action is independent of bulk selection.
use super::*;

pub(super) fn destination(app: &Value, single_ns: bool) -> String {
    let source = val(app, "namespace");
    let dest = if single_ns {
        source.into()
    } else {
        format!("{source} → {}", pretty(val(app, "destNamespace")))
    };
    let name = val(app, "destName");
    let server = val(app, "destServer");
    let host = if !name.is_empty() && name != "in-cluster" {
        name
    } else if server.contains("kubernetes.default.svc") {
        ""
    } else {
        server
            .strip_prefix("https://")
            .or_else(|| server.strip_prefix("http://"))
            .unwrap_or(server)
    };
    if host.is_empty() {
        dest
    } else {
        format!("{dest}  ·  {host}")
    }
}

pub(super) fn name(app: &Value, id: &str, p: P) -> El {
    let mut name = row().w(0.).grow(1.).center_y().min_w(0.).gap(5.).child(
        label(val(app, "name"), 13., 500., p.fg)
            .grow(1.)
            .help(id.to_owned()),
    );
    if matches!(val(app, "operationPhase"), "Running" | "Terminating") {
        name = name.child(
            label("↻ Syncing…", 11., 500., p.blue).help(val(app, "operationPhase").to_owned()),
        );
    }
    name
}

fn choose(s: &mut Workspace, choice: &str) {
    let f = &mut s.panel;
    let Some((target, _, _)) = f.argo.row_menu.take() else {
        return;
    };
    if f.page != Argo
        || f.pending.is_some()
        || (!f.target.is_null() && !f.argo.preview)
        || f.argo.review.is_some()
        || f.cluster != s.desk.current().cluster
        || val(&target, "uid").is_empty()
        || val(&target, "resourceVersion").is_empty()
    {
        return;
    }
    let Some(current) = list(&f.data, "items")
        .iter()
        .find(|r| f.argo_target(r) == target)
    else {
        f.error = "Application changed. Reopen the menu on the current row.".into();
        return;
    };
    match choice {
        "open" => {
            let item = current.clone();
            navigation::select(s, &item, true);
        }
        "sync" | "prune" | "refresh" => navigation::review(
            s,
            if choice == "refresh" {
                "refresh"
            } else {
                "sync"
            },
            choice == "prune",
            vec![target],
        ),
        _ => (),
    }
}
pub(crate) fn context(s: &Workspace, p: P, w: f32, h: f32) -> Option<El> {
    let f = &s.panel;
    if f.page != Argo
        || (!f.target.is_null() && !f.argo.preview)
        || f.pending.is_some()
        || f.argo.review.is_some()
    {
        return None;
    }
    let (_, x, y) = f.argo.row_menu.as_ref()?;
    let mut menu = col()
        .role("menu")
        .key("argo-row-menu")
        .absolute(
            x.clamp(5., (w - 175.).max(5.)),
            y.clamp(5., (h - 139.).max(5.)),
        )
        .modal(true, |s: &mut Workspace| s.panel.argo.row_menu = None)
        .w(170.)
        .padding(5.)
        .radius(8.)
        .fill(p.card)
        .border(1., p.line);
    for (choice, title) in [
        ("open", "Open"),
        ("sync", "Sync"),
        ("prune", "Sync and prune"),
        ("refresh", "Refresh"),
    ] {
        menu = menu.child(
            area(format!("argo-row-{choice}"), title, p)
                .role("menuitem")
                .w_full()
                .h(30.)
                .px(8.)
                .radius(5.)
                .child(label(title, 12.5, 500., p.fg))
                .on_press(move |s: &mut Workspace| choose(s, choice)),
        );
    }
    Some(menu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use serde_json::json;
    fn secondary(rt: &mut rune::Runtime<Workspace>) {
        let (x, y) = rt.find("argo-open-argocd/checkout").unwrap();
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        settle(rt);
        assert!(rt.find("argo-row-menu").is_some());
    }
    #[test]
    fn context_preserves_selection_and_rejects_replaced_rows() {
        let mut rt = setup("pods");
        assert!(rt.state.demo && rt.state.desk.tx.is_none());
        rt.update(|s, _| s.open_panel(Argo));
        settle(&mut rt);
        click(&mut rt, "argo-select-argocd/metrics");
        for (menu, action, prune) in [
            ("sync", "sync", false),
            ("prune", "sync", true),
            ("refresh", "refresh", false),
        ] {
            secondary(&mut rt);
            click(&mut rt, &format!("argo-row-{menu}"));
            let a = &rt.state.panel.argo;
            let r = a.review.as_ref().unwrap();
            assert_eq!(r.targets.len(), 1);
            assert_eq!(r.targets[0]["uid"], "checkout-id");
            assert_eq!((r.action.as_str(), r.prune), (action, prune));
            assert!(a.selected.contains("metrics-id"));
            click(&mut rt, "argo-cancel");
        }
        secondary(&mut rt);
        rt.update(|s, _| s.panel.data["items"][0]["resourceVersion"] = json!("2"));
        settle(&mut rt);
        click(&mut rt, "argo-row-prune");
        assert!(rt.state.panel.argo.review.is_none());
        assert!(rt.state.panel.error.contains("changed"));
        secondary(&mut rt);
        click(&mut rt, "argo-row-open");
        assert_eq!(rt.state.panel.target["uid"], "checkout-id");
        assert!(rt.state.panel.argo.row_menu.is_none());
        assert_eq!(
            destination(
                &json!({"namespace":"apps","destNamespace":"dev","destName":"west"}),
                false
            ),
            "apps → dev  ·  west"
        );
        assert_eq!(
            destination(
                &json!({"namespace":"apps","destServer":"https://kubernetes.default.svc"}),
                true
            ),
            "apps"
        );
    }
}
