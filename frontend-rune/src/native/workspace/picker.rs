use super::*;
use engine::Method;
use manager::{PROVIDERS, Task};
use serde_json::{Value, json};

pub(super) fn resource_icon(name: &str) -> Option<&'static Icon> {
    Some(match name {
        "clusterrolebindings" => &i::ROW_CLUSTERROLEBINDINGS,
        "clusterroles" => &i::ROW_CLUSTERROLES,
        "configmaps" => &i::ROW_CONFIGMAPS,
        "horizontalpodautoscalers" => &i::ROW_HORIZONTALPODAUTOSCALERS,
        "limitranges" => &i::ROW_LIMITRANGES,
        "namespaces" => &i::ROW_NAMESPACES,
        "nodes" => &i::ROW_NODES,
        "persistentvolumeclaims" => &i::ROW_PERSISTENTVOLUMECLAIMS,
        "persistentvolumes" => &i::ROW_PERSISTENTVOLUMES,
        "priorityclasses" => &i::ROW_PRIORITYCLASSES,
        "resourcequotas" => &i::ROW_RESOURCEQUOTAS,
        "rolebindings" => &i::ROW_ROLEBINDINGS,
        "roles" => &i::ROW_ROLES,
        "secrets" => &i::ROW_SECRETS,
        "serviceaccounts" => &i::ROW_SERVICEACCOUNTS,
        "storageclasses" => &i::ROW_STORAGECLASSES,
        "volumeattachments" => &i::ROW_VOLUMEATTACHMENTS,
        "services" => &i::SVC,
        "endpoints" => &i::ENDPOINT,
        "ingresses" => &i::INGRESS,
        "ingressclasses" => &i::INGRESS_CLASS,
        "gatewayclasses" => &i::GATEWAY_CLASS,
        "gateways" => &i::GATEWAY,
        "httproutes" => &i::HTTP_ROUTE,
        "grpcroutes" => &i::GRPC_ROUTE,
        "networkpolicies" => &i::NET_POLICY,
        "endpointslices" => &i::ENDPOINT_SLICE,
        _ => return None,
    })
}
fn btn(key: impl Into<String>, name: &str, p: P) -> El {
    area(key, name, p)
        .h(26.)
        .px(8.)
        .center()
        .fill(p.ctrl)
        .child(label(name, 12., 500., p.fg))
}
fn glyph(key: impl Into<String>, title: &str, svg: &'static Icon, p: P) -> El {
    area(key, title, p)
        .size(22., 22.)
        .center()
        .child(pic(svg, 13., p.sub))
}
fn scroll(key: &str, body: El) -> El {
    fill()
        .key(key.to_string())
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}
pub(super) fn body(s: &Workspace, p: P, w: f32, h: f32, compact: bool) -> El {
    let (x, t, b) = if compact {
        (16., 16., 16.)
    } else {
        (20., 18., 20.)
    };
    let (width, height) = (w - x * 2., h - 52. - t - b);
    let mut body = fill().fill(p.bg).px(x).pt(t).pb(b);
    if !s.manager.error.is_empty() {
        body = body.child(
            row()
                .h(32.)
                .w_full()
                .gap(6.)
                .center_y()
                .child(label(&s.manager.error, 12., 500., p.red).grow(1.))
                .child(
                    glyph("dismiss-picker-error", "Dismiss", &i::X, p)
                        .on_press(|s: &mut Workspace| s.manager.error.clear()),
                ),
        )
    }
    body.child(if s.picker_page == 1 {
        groups(s, p, width, height)
    } else {
        cloud(s, p, width, height)
    })
}

fn groups(s: &Workspace, p: P, width: f32, height: f32) -> El {
    let m = &s.manager;
    let rw = 420f32.min((width - 20.) * 0.49);
    let mut left = col().w_full().gap(6.);
    if m.edit.is_some() {
        left = left.child(
            col()
                .w_full()
                .h(82.)
                .px(12.)
                .py(10.)
                .gap(10.)
                .fill(p.card)
                .radius(9.)
                .child(
                    field(&m.name, "group-name", "Group name", p, 28.)
                        .w_full()
                        .px(9.)
                        .fill(rgb(0x787880).alpha(0.26))
                        .radius(6.)
                        .on_edit(|s: &mut Workspace| &mut s.manager.name)
                        .on_mount_any(|tx| tx.focus("group-name", false))
                        .on_submit(|s: &mut Workspace, _| s.save_group()),
                )
                .child(
                    row()
                        .w_full()
                        .h(24.)
                        .gap(8.)
                        .child(
                            area("save-group", "Save", p)
                                .size(31., 24.)
                                .center()
                                .fill(p.blue.alpha(if m.name.text.trim().is_empty() {
                                    0.5
                                } else {
                                    1.
                                }))
                                .child(label("✓", 14., 600., WHITE))
                                .on_press(Workspace::save_group),
                        )
                        .child(
                            glyph("cancel-group", "Cancel", &i::X, p)
                                .size(31., 24.)
                                .border(1., p.line)
                                .on_press(|s: &mut Workspace| s.manager.edit = None),
                        ),
                ),
        );
    }
    if let Some(name) = &m.assign {
        left = left.child(
            row()
                .w_full()
                .h(30.)
                .center_y()
                .child(
                    label(
                        format!("Move {} to a group", m.caption(name)),
                        12.,
                        500.,
                        p.blue,
                    )
                    .grow(1.),
                )
                .child(
                    btn("cancel-move", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.manager.assign = None),
                ),
        );
    }
    for (index, g) in m.groups.iter().enumerate() {
        let id = g["id"].as_u64().unwrap_or_default();
        let name = val(g, "name").to_owned();
        let members = s
            .desk
            .clusters
            .iter()
            .filter(|n| m.group(n) == id)
            .collect::<Vec<_>>();
        let open = !m.collapsed.contains(&id);
        let mut header = row()
            .key(format!("drop-group-{id}"))
            .w_full()
            .h(34.)
            .center_y()
            .gap(4.)
            .px(6.)
            .fill(p.card)
            .radius(6.)
            .child(
                area(format!("group-{id}"), &name, p)
                    .grow(1.)
                    .h(30.)
                    .gap(6.)
                    .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 10., p.sub))
                    .child(label(&name, 13., 500., p.fg))
                    .child(label(members.len().to_string(), 12., 400., p.sub))
                    .on_press(move |s: &mut Workspace| {
                        if !s.manager.collapsed.remove(&id) {
                            s.manager.collapsed.insert(id);
                        }
                    }),
            );
        if let Some(n) = &m.assign {
            let n = n.clone();
            header = header.child(
                btn(format!("move-to-{id}"), "Move here", p)
                    .on_press(move |s: &mut Workspace| s.assign_group(&n, id)),
            );
        } else if m.remove == Some(id) {
            header = header
                .child(btn("confirm-delete-group", "Delete group", p).on_press(
                    move |s: &mut Workspace| {
                        s.group_change(Method::Delete, &format!("cluster-groups/{id}"), Value::Null)
                    },
                ))
                .child(
                    btn("keep-group", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.manager.remove = None),
                );
        } else {
            if index > 0 {
                header = header.child(
                    btn(format!("up-{id}"), "↑", p)
                        .on_press(move |s: &mut Workspace| s.move_group(index, index - 1)),
                )
            }
            if index + 1 < m.groups.len() {
                header = header.child(
                    btn(format!("down-{id}"), "↓", p)
                        .on_press(move |s: &mut Workspace| s.move_group(index, index + 1)),
                )
            }
            header = header
                .child(
                    glyph(format!("rename-{id}"), "Rename group", &i::GROUP_EDIT, p).on_press(
                        move |s: &mut Workspace| {
                            s.manager.name = TextEdit::new(name.clone());
                            s.manager.edit = Some(id)
                        },
                    ),
                )
                .child(
                    glyph(format!("delete-{id}"), "Delete group", &i::X, p)
                        .on_press(move |s: &mut Workspace| s.manager.remove = Some(id)),
                );
        }
        left = left.child(header);
        if open {
            for n in members {
                left = left.child(member(s, n, true, p))
            }
        }
    }
    let mut free = col().w_full().gap(1.).px(6.).py(8.);
    let query = m.search.text.trim().to_ascii_lowercase();
    let mut count = 0;
    for n in &s.desk.clusters {
        if m.group(n) != 0 {
            continue;
        }
        count += 1;
        if format!("{n} {}", m.caption(n))
            .to_ascii_lowercase()
            .contains(&query)
        {
            free = free.child(member(s, n, false, p))
        }
    }
    row()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .gap(20.)
        .child(
            col()
                .w(width - rw - 20.)
                .h_full()
                .gap(8.)
                .child(
                    row()
                        .w_full()
                        .h(30.)
                        .px(4.)
                        .child(label("Cluster groups", 11.5, 600., p.sub).pt(2.))
                        .child(space())
                        .child(
                            glyph("new-group", "Create new group", &i::NEW_GROUP, p).on_press(
                                |s: &mut Workspace| {
                                    s.manager.edit = Some(0);
                                    s.manager.name = TextEdit::default()
                                },
                            ),
                        ),
                )
                .child(scroll("group-list", left)),
        )
        .child(
            col()
                .w(rw)
                .h_full()
                .fill(p.card)
                .radius(10.)
                .child(
                    row()
                        .h(42.)
                        .w_full()
                        .center_y()
                        .pl(14.)
                        .pr(12.)
                        .gap(6.)
                        .child(label("Available clusters", 11.5, 600., p.sub))
                        .child(
                            el().center()
                                .radius(5.)
                                .h(18.)
                                .px(5.)
                                .fill(p.ctrl)
                                .child(label(count.to_string(), 11., 500., p.sub)),
                        )
                        .child(space())
                        .child(
                            glyph("reload-groups", "Refresh kubeconfigs", &i::RELOAD, p).on_press(
                                |s: &mut Workspace| {
                                    s.manage(
                                        Task::Contexts,
                                        Method::Post,
                                        "clusters/refresh",
                                        json!({}),
                                    )
                                },
                            ),
                        ),
                )
                .child(hline(p))
                .child(
                    col().w_full().px(12.).pt(10.).child(
                        field(&m.search, "group-search", "Search clusters...", p, 28.)
                            .w_full()
                            .px(9.)
                            .fill(rgb(0x787880).alpha(0.26))
                            .radius(6.)
                            .on_edit(|s: &mut Workspace| &mut s.manager.search),
                    ),
                )
                .child(scroll("available", free).max_h(height - 81.)),
        )
}
fn member(s: &Workspace, name: &str, grouped: bool, p: P) -> El {
    let m = &s.manager;
    let n = name.to_owned();
    if m.alias.as_deref() == Some(name) {
        return row()
            .w_full()
            .h(48.)
            .px(8.)
            .gap(4.)
            .center_y()
            .child(
                field(&m.alias_text, "alias", "Cluster alias", p, 28.)
                    .grow(1.)
                    .on_edit(|s: &mut Workspace| &mut s.manager.alias_text)
                    .on_submit(|s: &mut Workspace, _| s.save_alias()),
            )
            .child(btn("save-alias", "Save", p).on_press(Workspace::save_alias))
            .child(
                btn("cancel-alias", "Cancel", p)
                    .on_press(|s: &mut Workspace| s.manager.alias = None),
            );
    }
    let mut desc = col()
        .grow(1.)
        .min_w(0.)
        .child(label(m.caption(name), 13., 500., p.fg));
    if m.caption(name) != name {
        desc = desc.child(label(name, 11., 400., p.sub))
    }
    let edit = n.clone();
    let mov = n.clone();
    let drag = n.clone();
    let mut r = row()
        .h(48.)
        .w_full()
        .center_y()
        .px(8.)
        .gap(3.)
        .child(
            area(format!("open-{name}"), name, p)
                .h(45.)
                .grow(1.)
                .min_w(0.)
                .pt(5.)
                .child(col().w(30.).h(35.).child(pic(&i::GROUP_ITEM, 16., p.blue)))
                .child(desc.h(35.))
                .on_press(move |s: &mut Workspace| {
                    s.picker_page = 0;
                    s.choose(&n)
                }),
        )
        .child(
            glyph(format!("alias-{name}"), "Edit alias", &i::GROUP_EDIT, p).on_press(
                move |s: &mut Workspace| {
                    s.manager.alias = Some(edit.clone());
                    s.manager.alias_text = TextEdit::new(val(&s.manager.aliases, &edit))
                },
            ),
        )
        .child(
            glyph(format!("assign-{name}"), "Move to group", &i::GROUP_DRAG, p)
                .on_press(move |s: &mut Workspace| s.manager.assign = Some(mov.clone()))
                .on_drag(move |s: &mut Workspace, g, tx| {
                    if g.phase != Phase::Up || g.cancelled() {
                        return;
                    }
                    if g.dx.abs() + g.dy.abs() < 5. {
                        s.manager.assign = Some(drag.clone());
                        return;
                    }
                    let [x, y] = g.window_point();
                    for row in &s.manager.groups {
                        let Some(id) = row["id"].as_u64() else {
                            continue;
                        };
                        let name = drag.clone();
                        tx.read_layout(
                            format!("drop-group-{id}"),
                            move |s: &mut Workspace, rect, _| {
                                if let Some([l, t, w, h]) = rect
                                    && x >= l
                                    && x < l + w
                                    && y >= t
                                    && y < t + h
                                    && s.picker_page == 1
                                {
                                    s.assign_group(&name, id)
                                }
                            },
                        );
                    }
                }),
        );
    if grouped {
        let n = name.to_owned();
        r = r.child(
            glyph(format!("unassign-{name}"), "Remove from group", &i::X, p)
                .on_press(move |s: &mut Workspace| s.assign_group(&n, 0)),
        )
    }
    r
}

fn title(name: &str, svg: &'static Icon, p: P) -> El {
    row()
        .w_full()
        .h(24.)
        .center_y()
        .gap(6.)
        .child(pic(svg, 13., p.sub))
        .child(label(name, 11.5, 600., p.sub))
}
fn check(on: bool, p: P) -> El {
    el().size(14., 14.)
        .radius(3.)
        .border(1., if on { p.blue } else { p.dim })
        .fill(if on { p.blue } else { CLEAR })
        .center()
        .child(label(if on { "✓" } else { "" }, 11., 600., WHITE))
}
fn cloud(s: &Workspace, p: P, width: f32, _height: f32) -> El {
    let m = &s.manager;
    let active = m.provider;
    let mut tabs = row().w_full().h(39.).px(12.).gap(4.).center_y().fill(p.win);
    for (n, (name, svg, w)) in [
        ("AWS", &i::AWS, 68.),
        ("GCP", &i::GCP, 66.),
        ("Azure", &i::AZURE, 75.),
    ]
    .into_iter()
    .enumerate()
    {
        let fg = if n == active { p.fg } else { p.sub };
        tabs = tabs.child(
            area(PROVIDERS[n], name, p)
                .w(w)
                .h(26.)
                .gap(6.)
                .center()
                .fill(if n == active { p.card } else { CLEAR })
                .hover(if n == active { p.card } else { p.hover })
                .child(pic(svg, 14., fg))
                .child(label(name, 12.5, 500., fg))
                .on_press(move |s: &mut Workspace| s.provider(n)),
        )
    }
    let mut left = col().w_full().px(14.).py(12.);
    if active == 0 {
        left = left.child(
            title("IAM Identity Center", &i::CLOUD_LOCK, p)
                .child(space())
                .child(
                    glyph("add-portal", "Add an AWS access portal", &i::PLUS, p).on_press(
                        |s: &mut Workspace| {
                            s.manager.add_sso = !s.manager.add_sso;
                            s.manager.region = TextEdit::new("us-east-1")
                        },
                    ),
                ),
        );
        if m.add_sso {
            left = left.child(
                row()
                    .h(40.)
                    .center_y()
                    .w_full()
                    .gap(5.)
                    .child(
                        field(
                            &m.portal,
                            "portal-url",
                            "https://my-org.awsapps.com/start",
                            p,
                            28.,
                        )
                        .grow(1.)
                        .on_edit(|s: &mut Workspace| &mut s.manager.portal),
                    )
                    .child(
                        field(&m.region, "portal-region", "Region", p, 28.)
                            .w(90.)
                            .on_edit(|s: &mut Workspace| &mut s.manager.region),
                    )
                    .child(
                        btn("login-portal", "Sign in", p).on_press(|s: &mut Workspace| {
                            let (url, region) =
                                (s.manager.portal.text.clone(), s.manager.region.text.clone());
                            s.sso(&url, &region)
                        }),
                    ),
            )
        }
        let sessions = list(&m.auth["aws"], "sessions");
        if sessions.is_empty() && !m.add_sso {
            left=left.child(el().h(10.)).child(text("No AWS access portals yet. Add one with +, or run aws configure sso in a terminal. Portals in ~/.aws/config appear here automatically.").wrap().font(TextStyle::new(12.5,400.).lh(18.75)).color(p.dim).w_full().h(66.).px(38.).py(14.))
        }
        for (index, session) in sessions.iter().enumerate() {
            let url = val(session, "startUrl").to_owned();
            let region = val(session, "region").to_owned();
            let u = url.clone();
            let menu = url.clone();
            let current_label = val(session, "label").to_owned();
            let connect = url.clone();
            let title = if val(session, "label").is_empty() {
                &url
            } else {
                val(session, "label")
            };
            left = left.child(
                row()
                    .w_full()
                    .center_y()
                    .h(38.)
                    .gap(6.)
                    .child(
                        btn(format!("accounts-{index}"), title, p)
                            .grow(1.)
                            .on_press(move |s: &mut Workspace| s.accounts(&u)),
                    )
                    .child(
                        btn(
                            format!("sso-{index}"),
                            if session["isValid"] == true {
                                "Reconnect"
                            } else {
                                "Sign in"
                            },
                            p,
                        )
                        .on_press(move |s: &mut Workspace| {
                            s.manager.add_sso = false;
                            s.sso(&connect, &region)
                        }),
                    )
                    .child(
                        glyph(format!("manage-sso-{index}"), "Manage portal", &i::MORE, p)
                            .on_press(move |s: &mut Workspace| {
                                s.manager.portal_confirm = None;
                                s.manager.portal_label = TextEdit::new(current_label.clone());
                                s.manager.portal_menu =
                                    if s.manager.portal_menu.as_ref() == Some(&menu) {
                                        None
                                    } else {
                                        Some(menu.clone())
                                    }
                            }),
                    ),
            );
            if m.portal_menu.as_ref() == Some(&url) {
                if let Some(remove) = m.portal_confirm {
                    left = left.child(
                        row()
                            .w_full()
                            .h(38.)
                            .center_y()
                            .gap(6.)
                            .child(
                                label(
                                    if remove {
                                        "Remove this portal?"
                                    } else {
                                        "Sign out of this AWS portal?"
                                    },
                                    12.,
                                    500.,
                                    p.fg,
                                )
                                .grow(1.),
                            )
                            .child(
                                btn("cancel-sso-action", "Cancel", p)
                                    .on_press(|s: &mut Workspace| s.manager.portal_confirm = None),
                            )
                            .child(
                                btn("confirm-sso-action", "Confirm", p)
                                    .on_press(|s: &mut Workspace| s.portal_action("confirm")),
                            ),
                    );
                } else {
                    left = left.child(
                        row()
                            .w_full()
                            .h(36.)
                            .gap(6.)
                            .center_y()
                            .child(
                                field(&m.portal_label, "portal-label", "Portal label", p, 28.)
                                    .grow(1.)
                                    .on_edit(|s: &mut Workspace| &mut s.manager.portal_label),
                            )
                            .child(
                                btn("save-portal-label", "Save", p)
                                    .on_press(|s: &mut Workspace| s.portal_action("save")),
                            ),
                    );
                    let mut bar =
                        row()
                            .h(32.)
                            .gap(6.)
                            .center_y()
                            .child(
                                btn("refresh-portal", "Refresh", p)
                                    .on_press(|s: &mut Workspace| s.portal_action("refresh")),
                            )
                            .child(btn("signout-portal", "Sign out", p).on_press(
                                |s: &mut Workspace| s.manager.portal_confirm = Some(false),
                            ));
                    if session["managed"] == true {
                        bar =
                            bar.child(btn("remove-portal", "Remove", p).on_press(
                                |s: &mut Workspace| s.manager.portal_confirm = Some(true),
                            ))
                    }
                    left = left.child(bar);
                }
            }
            if let Some(accounts) = m.accounts.get(&url) {
                for a in accounts {
                    let account = val(a, "accountId").to_owned();
                    let src = url.clone();
                    let selected = m.chosen.get(&url).is_some_and(|ids| ids.contains(&account));
                    left = left.child(
                        area(format!("account-{index}-{account}"), "Choose account", p)
                            .w_full()
                            .h(28.)
                            .gap(6.)
                            .child(check(selected, p))
                            .child(label(
                                format!("{}  {account}", val(a, "accountName")),
                                12.,
                                400.,
                                p.fg,
                            ))
                            .on_press(move |s: &mut Workspace| {
                                let set = s.manager.chosen.entry(src.clone()).or_default();
                                if !set.remove(&account) {
                                    set.insert(account.clone());
                                }
                            }),
                    )
                }
            }
        }
        left = left
            .child(el().h(12.))
            .child(hline(p))
            .child(el().h(12.))
            .child(title("Profiles", &i::AWS, p))
            .child(el().h(8.));
    } else {
        let auth = &m.auth[PROVIDERS[active]];
        let signed = auth["signedIn"] == true;
        let svg = if active == 1 { &i::GCP } else { &i::AZURE };
        let state = match val(auth, "state") {
            "active" => "Signed in",
            "expired" => "Sign-in expired",
            "signed_out" => "Not signed in",
            "unavailable" => "CLI not installed",
            _ => "Checking sign-in…",
        };
        let mut status = row()
            .w_full()
            .h(37.)
            .center_y()
            .gap(9.)
            .px(10.)
            .fill(p.card)
            .radius(6.)
            .child(dot(8., if signed { p.green } else { p.orange }))
            .child(label(state, 12.5, 500., p.fg))
            .child(space());
        if signed && !val(auth, "identity").is_empty() {
            status = status.child(label(val(auth, "identity"), 12., 400., p.sub));
        }
        if !signed {
            status = status.child(
                btn("provider-login", "Sign in", p).on_press(|s: &mut Workspace| s.sign_in(None)),
            )
        }
        left = left
            .child(title(
                if active == 1 { "Google Cloud" } else { "Azure" },
                svg,
                p,
            ))
            .child(el().h(8.))
            .child(status)
            .child(el().h(12.))
            .child(hline(p))
            .child(el().h(12.));
        if !signed && !val(auth, "cliInstallHint").is_empty() {
            left = left.child(label(val(auth, "cliInstallHint"), 12., 400., p.sub));
        }
        if signed {
            left = left
                .child(title(
                    if active == 1 {
                        "Projects"
                    } else {
                        "Subscriptions"
                    },
                    svg,
                    p,
                ))
                .child(el().h(8.))
        }
    }
    if let Some((_, job)) = &m.job {
        let link = if val(job, "url").is_empty() {
            val(job, "verificationUrl")
        } else {
            val(job, "url")
        };
        if link.starts_with("https://") {
            let link = link.to_string();
            left = left.child(
                btn("open-login", "Open sign-in page", p)
                    .help(link.clone())
                    .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                        if tx.open_url(&link).is_err() {
                            s.manager.error = "Could not open sign-in page.".into()
                        }
                    }),
            );
        }
        left = left.child(
            row()
                .h(34.)
                .center_y()
                .w_full()
                .child(
                    label(
                        format!(
                            "Waiting for approval… {} {}",
                            val(job, "userCode"),
                            val(job, "code")
                        ),
                        12.,
                        500.,
                        p.fg,
                    )
                    .grow(1.),
                )
                .child(
                    btn("cancel-login", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.poll_login(true)),
                ),
        )
    }
    let sources = &m.sources[active];
    if active == 0 && sources.is_empty() {
        left = left.child(label("No AWS profiles found", 12., 400., p.sub))
    }
    let mut origins = Vec::new();
    for r in sources {
        let key = if active == 0 { val(r, "source") } else { "" };
        if !origins.contains(&key) {
            origins.push(key)
        }
    }
    origins.sort();
    for origin in origins {
        let rows = sources
            .iter()
            .filter(|r| active != 0 || val(r, "source") == origin)
            .collect::<Vec<_>>();
        let mut group = col().w_full().gap(4.).pr(2.).pb(4.);
        if active == 0 {
            let ids = rows
                .iter()
                .map(|r| val(r, "name").to_owned())
                .collect::<Vec<_>>();
            let chosen = ids.iter().filter(|id| m.selected[0].contains(*id)).count();
            let all = chosen == ids.len();
            let folder = origin.to_owned();
            let folded = m.folded_profiles.contains(origin);
            group = group.child(
                row()
                    .w_full()
                    .center_y()
                    .h(32.)
                    .px(6.)
                    .gap(4.)
                    .fill(p.card)
                    .radius(7.)
                    .child(
                        area(format!("select-{origin}"), "Select all profiles", p)
                            .size(22., 22.)
                            .center()
                            .child(if chosen > 0 && !all {
                                el().size(14., 14.)
                                    .radius(3.)
                                    .fill(p.dim)
                                    .center()
                                    .child(el().size(8., 2.).fill(p.card))
                            } else {
                                check(all, p)
                            })
                            .on_press(move |s: &mut Workspace| {
                                for id in &ids {
                                    if all {
                                        s.manager.selected[0].remove(id);
                                    } else {
                                        s.manager.selected[0].insert(id.clone());
                                    }
                                }
                            }),
                    )
                    .child(
                        area(format!("source-{origin}"), "Toggle profile group", p)
                            .grow(1.)
                            .h(32.)
                            .gap(8.)
                            .pr(4.)
                            .child(el().size(22., 22.).center().child(pic(
                                if folded { &i::RIGHT } else { &i::DOWN },
                                12.,
                                p.sub,
                            )))
                            .child(mono(format!("~/.aws/{origin}"), 11.5, 500., p.fg).grow(1.))
                            .child(label(format!("{chosen}/{}", rows.len()), 11.5, 400., p.dim))
                            .on_press(move |s: &mut Workspace| {
                                if !s.manager.folded_profiles.remove(&folder) {
                                    s.manager.folded_profiles.insert(folder.clone());
                                }
                            }),
                    ),
            );
            if folded {
                left = left.child(group);
                continue;
            }
        }
        let mut items = col().w_full().gap(4.);
        if active == 0 {
            items = items.pl(32.).pt(2.);
        }
        for src in rows {
            let name = val(src, "name");
            let id = if active == 0 { name } else { val(src, "id") }.to_owned();
            let on = m.selected[active].contains(&id);
            let mut item = area(format!("source-{}-{id}", PROVIDERS[active]), name, p)
                .w_full()
                .h(if active == 0 { 48. } else { 32. })
                .gap(10.)
                .pl(10.)
                .pr(8.)
                .radius(7.)
                .fill(if on { p.blue.alpha(0.18) } else { p.card })
                .hover(if on { p.blue.alpha(0.18) } else { p.card })
                .child(check(on, p));
            if active == 0 {
                let profile = id.clone();
                item = item.child(
                    col()
                        .grow(1.)
                        .child(label(name, 12.5, 500., p.fg))
                        .child(label(val(src, "region"), 11., 400., p.sub)),
                );
                if src["isSso"] == true || src["ssoStartUrl"].is_string() {
                    item = item.child(
                        btn(format!("login-{id}"), "Sign in", p)
                            .on_press(move |s: &mut Workspace| s.sign_in(Some(&profile))),
                    )
                }
            } else {
                item = item.child(label(name, 12.5, 500., p.fg)).child(label(
                    if active == 1 {
                        val(src, "id")
                    } else {
                        val(src, "state")
                    },
                    11.,
                    400.,
                    if active == 1 { p.sub } else { p.green },
                ))
            }
            items = items.child(item.on_press(move |s: &mut Workspace| {
                let set = &mut s.manager.selected[active];
                if !set.remove(&id) {
                    set.insert(id.clone());
                }
            }))
        }
        left = left.child(group.child(items))
    }
    let ready = !m.selected[active].is_empty()
        || (active == 0 && m.chosen.values().any(|ids| !ids.is_empty()));
    let mut discover = area("discover", "Discover Clusters", p)
        .w(150.)
        .h(28.)
        .gap(6.)
        .center()
        .fill(p.blue.alpha(if ready { 1. } else { 0.45 }))
        .child(pic(&i::CLOUD_SEARCH, 14., WHITE))
        .child(label("Discover Clusters", 12.5, 500., WHITE));
    if ready {
        discover = discover.on_press(Workspace::discover)
    }
    let mut buttons = row().w_full().h(48.).center_y().px(16.).gap(7.);
    if m.discovering() {
        buttons = buttons
            .child(btn("stop-discovery", "Stop discovery", p).on_press(Workspace::stop_discovery))
    } else {
        buttons = buttons.child(discover)
    }
    if m.results.iter().any(|v| m.importable(v)) && !m.discovering() {
        buttons = buttons.child(
            btn(
                "import-all",
                &format!(
                    "Import All ({})",
                    m.results.iter().filter(|v| m.importable(v)).count()
                ),
                p,
            )
            .on_press(|s: &mut Workspace| s.review_import(None)),
        )
    }
    let mut right = fill()
        .min_w(0.)
        .child(
            row()
                .w_full()
                .h(43.)
                .px(16.)
                .gap(7.)
                .center_y()
                .child(pic(&i::CLOUD_EMPTY, 16., p.blue))
                .child(label("Discovered Clusters", 15., 600., p.fg))
                .child(space())
                .child(label(&m.message, 11.5, 400., p.sub)),
        )
        .child(hline(p));
    if let Some(last) = m.last_discovered() {
        right = right.child(
            row()
                .h(28.)
                .w_full()
                .center_y()
                .px(16.)
                .child(label(format!("Last discovered {last}"), 11.5, 400., p.sub))
                .child(space())
                .child(label(m.results.len().to_string(), 11.5, 500., p.sub)),
        );
    }
    right = right.child(buttons).child(hline(p));
    if let Some(rows) = &m.importing {
        let mut review = col().w_full().gap(8.).padding(14.).child(label(
            "Import into your kubeconfig?",
            14.,
            600.,
            p.fg,
        ));
        for req in rows {
            review = review.child(label(
                format!(
                    "{} · {} · {}",
                    val(req, "provider"),
                    val(req, "name"),
                    val(req, "region")
                ),
                12.,
                400.,
                p.fg,
            ))
        }
        right = right.child(scroll("review-import", review)).child(
            row()
                .h(44.)
                .gap(8.)
                .child(
                    btn("cancel-import", "Cancel", p)
                        .on_press(|s: &mut Workspace| s.manager.importing = None),
                )
                .child(btn("confirm-import", "Import", p).on_press(Workspace::confirm_import)),
        )
    } else if m.results.is_empty() {
        right = right.child(
            fill()
                .center()
                .child(pic(&i::CLOUD_EMPTY, 40., p.dim.alpha(0.5)))
                .child(el().h(12.))
                .child(label(
                    if m.discovering() {
                        "Discovering clusters…"
                    } else {
                        "No clusters discovered yet"
                    },
                    13.,
                    500.,
                    p.sub,
                ))
                .child(el().h(4.))
                .child(label(
                    "Select accounts and click Discover",
                    12.,
                    400.,
                    p.dim,
                )),
        )
    } else {
        let mut rows = col().w_full().padding(10.).gap(7.);
        for (index, r) in m.results.iter().enumerate() {
            let mut heading = row()
                .w_full()
                .h(34.)
                .center_y()
                .gap(6.)
                .child(label(val(r, "name"), 13., 600., p.fg).grow(1.));
            if m.importable(r) {
                heading = heading.child(
                    btn(format!("import-{index}"), "Import", p)
                        .on_press(move |s: &mut Workspace| s.review_import(Some(index))),
                )
            } else {
                heading = heading.child(label(
                    if m.imported(r) {
                        "Imported"
                    } else {
                        "Access denied"
                    },
                    12.,
                    500.,
                    p.sub,
                ))
            }
            let mut card = col()
                .w_full()
                .fill(p.card)
                .padding(10.)
                .radius(8.)
                .child(heading)
                .child(label(
                    [
                        "provider",
                        "region",
                        "projectId",
                        "accountId",
                        "resourceGroup",
                        "version",
                        "status",
                        "accessError",
                    ]
                    .into_iter()
                    .map(|k| val(r, k))
                    .filter(|v| !v.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                    11.5,
                    400.,
                    p.sub,
                ));
            for role in list(r, "availableRoles").iter().filter_map(Value::as_str) {
                let id = val(r, "id").to_owned();
                let role = role.to_owned();
                let selected = m
                    .roles
                    .get(&id)
                    .map(String::as_str)
                    .or_else(|| r["availableRoles"][0].as_str())
                    == Some(&role);
                card = card.child(
                    area(format!("role-{index}-{role}"), &role, p)
                        .h(26.)
                        .gap(6.)
                        .child(check(selected, p))
                        .child(label(&role, 12., 400., p.fg))
                        .on_press(move |s: &mut Workspace| {
                            s.manager.roles.insert(id.clone(), role.clone());
                        }),
                )
            }
            rows = rows.child(card)
        }
        right = right.child(scroll("discovered", rows))
    }
    fill().child(tabs).child(hline(p)).child(
        row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .shrink()
            .child(
                col()
                    .w(width / 2. - 1.)
                    .h_full()
                    .fill(p.win)
                    .child(scroll("cloud-sources", left)),
            )
            .child(el().w(1.).h_full().fill(p.line))
            .child(right),
    )
}
