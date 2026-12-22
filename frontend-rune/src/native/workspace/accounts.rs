//! Cloud accounts menu, sharing portal actions and cloud jobs with Discovery.
use super::*;
use manager::{Manager, PROVIDERS, REGIONS};

pub(super) fn trigger(s: &Workspace, p: P) -> El {
    let m = &s.manager;
    let auth = if s.demo && m.auth.is_null() {
        &fixture::DATA["cloud"]["auth"]
    } else {
        &m.auth
    };
    let sessions = list(&auth["aws"], "sessions");
    let signed = sessions.iter().any(Manager::session_usable)
        || ["azure", "gcp"]
            .iter()
            .any(|key| auth[*key]["signedIn"] == true);
    let attention = sessions
        .iter()
        .filter(|v| !Manager::session_usable(v))
        .count()
        + ["azure", "gcp"]
            .iter()
            .filter(|key| auth[**key]["state"] == "expired")
            .count();
    let mut button = chrome::control(
        "accounts",
        "Cloud accounts",
        &i::PANE,
        if signed { P { sub: p.blue, ..p } } else { p },
        true,
    );
    if attention > 0 {
        let title = if attention == 1 {
            "1 cloud account needs sign-in".into()
        } else {
            format!("{attention} cloud accounts need sign-in")
        };
        button = button
            .help(title)
            .child(dot(7., p.orange).absolute(19., 4.));
    }
    button.on_press(Workspace::accounts_menu)
}

fn heading(title: &str, first: bool, p: P) -> El {
    row()
        .w_full()
        .h(if first { 26.09375 } else { 30.09375 })
        .pl(6.)
        .pt(if first { 2. } else { 6. })
        .center_y()
        .child(label(title, 11.5, 600., p.sub))
}
fn muted(copy: impl Into<String>, p: P) -> El {
    text(copy.into())
        .font(TextStyle::new(11.5, 400.).lh(16.675))
        .wrap()
        .color(p.sub)
        .w_full()
}
fn action(key: impl Into<String>, title: &str, primary: bool, p: P) -> El {
    let a = area(key, title, p).h(24.).center().px(9.).child(label(
        title,
        11.5,
        500.,
        if primary { WHITE } else { p.fg },
    ));
    if primary {
        a.fill(p.blue)
            .hover(if p.dark { rgb(0x3395ff) } else { rgb(0x006be0) })
    } else {
        picker::cloud_card(a, false, p).radius(6.)
    }
}
fn identity(m: &Manager, index: usize, p: P) -> El {
    let auth = &m.auth[PROVIDERS[index]];
    let (name, cli, svg) = if index == 1 {
        ("Google Cloud", "gcloud", &i::GCP)
    } else {
        ("Azure", "Azure CLI", &i::AZURE)
    };
    let title = auth["identity"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or(name);
    let status = val(auth, "state");
    let (copy, ink) = match status {
        "active" if !val(auth, "detail").is_empty() => {
            (format!("Signed in · {}", val(auth, "detail")), p.green)
        }
        "active" => ("Signed in".into(), p.green),
        "expired" => ("Sign-in expired".into(), p.orange),
        "signed_out" => ("Not signed in".into(), p.orange),
        "unavailable" => (format!("{} not installed", val(auth, "cliName")), p.dim),
        _ => ("Checking…".into(), p.dim),
    };
    let mut line = row()
        .w_full()
        .h(46.2890625)
        .pl(28.)
        .pr(6.)
        .gap(8.)
        .radius(7.)
        .center_y()
        .hover(chrome::hover(p))
        .child(el().size(22., 22.).center().child(pic(svg, 16., p.sub)))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(title, 13., 500., p.fg).font(TextStyle::new(13., 500.).lh(18.2)))
                .child(
                    row()
                        .w_full()
                        .h(16.09375)
                        .gap(6.)
                        .center_y()
                        .child(dot(8., ink))
                        .child(label(copy, 11.5, 400., p.sub)),
                ),
        );
    let installed = auth["cliInstalled"] == true;
    if installed {
        let signed = auth["signedIn"] == true;
        let caption = if m.job.is_some() && m.provider == index {
            "Waiting…".into()
        } else if signed {
            "Switch".into()
        } else {
            format!("Sign in with {cli}")
        };
        let login = action(
            format!("account-login-{}", PROVIDERS[index]),
            &caption,
            !signed,
            p,
        );
        line = line.child(if m.busy() {
            login.opacity(0.45).focusable(false)
        } else {
            login.on_press(move |s: &mut Workspace| {
                s.manager.provider = index;
                s.sign_in(None)
            })
        })
    }
    let mut body = col().w_full().child(heading(name, false, p)).child(line);
    let hint = |copy: String| muted(copy, p).pl(48.).pr(6.).pb(8.);
    if !installed && !val(auth, "cliInstallHint").is_empty() {
        body = body.child(hint(val(auth, "cliInstallHint").to_owned()))
    }
    if installed && auth["pluginInstalled"] != true && !val(auth, "pluginInstallHint").is_empty() {
        body = body.child(hint(format!(
            "Clusters need {}. {}",
            val(auth, "pluginName"),
            val(auth, "pluginInstallHint")
        )))
    }
    if status == "expired" && !val(auth, "error").is_empty() {
        body = body.child(hint(val(auth, "error").to_owned()))
    }
    body
}

fn toggle_add(s: &mut Workspace) {
    if s.manager.job.is_some() {
        return;
    }
    s.manager.provider = 0;
    s.manager.add_sso = !s.manager.add_sso;
    s.manager.region_choice = None;
    s.manager.error.clear();
}
static SELECT_ARROWS: Icon = Icon {
    name: "kanivet-region-select",
    view: 12.,
    body: r#"<path d="M3 4L6 1L9 4 M3 8L6 11L9 8" stroke="currentColor" stroke-width="1.7" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
fn add_form(m: &Manager, p: P) -> El {
    let index = REGIONS
        .iter()
        .position(|v| v.1 == m.region.text)
        .unwrap_or_default();
    let (_, code, name) = REGIONS[index];
    let input = field(
        &m.portal,
        "portal-url",
        "https://my-org.awsapps.com/start",
        p,
        22.,
    )
    .px(8.)
    .on_mount_any(|tx| tx.focus("portal-url", false))
    .on_edit(|s: &mut Workspace| {
        s.manager.region_choice = None;
        &mut s.manager.portal
    })
    .no_focus_ring();
    let field_name =
        |copy: &str| label(copy, 11.5, 400., p.sub).font(TextStyle::new(11.5, 400.).lh(16.09375));
    let region = area("portal-region", "Identity Center region", p)
        .w_full()
        .h(28.)
        .pl(11.)
        .pr(5.)
        .gap(8.)
        .child(label(format!("{code} ({name})"), 12.5, 500., p.fg).grow(1.))
        .child(
            el().size(16., 16.)
                .radius(5.)
                .fill(p.blue)
                .center()
                .child(pic(&SELECT_ARROWS, 12., WHITE)),
        )
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
            if s.manager.region_choice.take().is_none() {
                s.manager.region_choice = Some(index);
                tx.scroll_into_view(format!("region-{code}"))
            }
        });
    let form = col()
        .w_full()
        .padding(10.)
        .gap(8.)
        .child(
            col()
                .w_full()
                .gap(4.)
                .child(field_name("Access portal URL"))
                .child(
                    row()
                        .w_full()
                        .h(22.)
                        .radius(6.)
                        .fill(p.ctrl)
                        .focus_ring_for("portal-url", 3., 0., p.blue.alpha(0.35))
                        .child(input),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.)
                .child(field_name("Region"))
                .child(picker::cloud_card(region, false, p)),
        );
    let form = picker::region_options(form, m, index, p);
    let login = action(
        "login-portal",
        if m.job.is_some() {
            "Waiting for approval…"
        } else {
            "Sign in"
        },
        true,
        p,
    );
    let actions = row()
        .gap(6.)
        .center_y()
        .child(if !m.busy() && !m.portal.text.trim().is_empty() {
            login.on_press(Workspace::login_new_portal)
        } else {
            login.opacity(0.45).focusable(false)
        })
        .child(action("cancel-portal", "Cancel", false, p).on_press(toggle_add));
    col()
        .w_full()
        .pt(2.)
        .pb(8.)
        .child(picker::cloud_card(form.child(actions), false, p).radius(8.))
}

fn preferred_role<'a>(roles: &'a [String], current: &str) -> Option<&'a str> {
    let find = |needles: &[&str]| {
        roles.iter().find(|r| {
            needles
                .iter()
                .any(|needle| r.to_ascii_lowercase().contains(needle))
        })
    };
    roles
        .iter()
        .find(|r| *r == current)
        .or_else(|| find(&["readonly", "read-only", "viewer"]))
        .or_else(|| find(&["admin"]))
        .or_else(|| roles.first())
        .map(String::as_str)
}

fn current_cluster(m: &Manager, p: P) -> Option<El> {
    let info = &m.cluster_identity;
    let account = val(info, "accountId");
    let binding = &info["ssoBinding"];
    if account.is_empty()
        || info["provider"] != "aws"
        || (binding.is_null() && info["signIn"] == "aws-sso")
    {
        return None;
    }
    let current_url = val(binding, "startUrl").trim_end_matches('/');
    let current_role = val(binding, "roleName");
    let mut panel = col().w_full().child(heading("Current cluster", true, p));
    let choices = m
        .cluster_roles
        .iter()
        .filter(|(_, r)| !r.is_empty())
        .collect::<Vec<_>>();
    let bound = choices
        .iter()
        .find(|(url, _)| url.trim_end_matches('/') == current_url);
    let explicit = m.cluster_selection.as_ref().and_then(|(url, role)| {
        choices
            .iter()
            .find(|(u, roles)| *u == url && roles.contains(role))
    });
    let mut actions = col().w_full().gap(6.).padding(6.);
    if let Some((url, roles)) = explicit.or(bound).or_else(|| choices.first()) {
        let preferred = if explicit.is_some() {
            m.cluster_selection
                .as_ref()
                .map(|(_, role)| role.as_str())
                .unwrap_or_default()
        } else if bound.is_some() {
            current_role
        } else {
            ""
        };
        let role = preferred_role(roles, preferred)?;
        let name = m
            .accounts
            .get(*url)
            .and_then(|accounts| accounts.iter().find(|r| r["accountId"] == account))
            .map(|r| val(r, "accountName"))
            .filter(|v| !v.is_empty())
            .unwrap_or(account);
        let text = if binding.is_object() {
            format!("Kanivet reaches this cluster as {current_role} through IAM Identity Center.")
        } else {
            format!(
                "Your AWS access portal grants {name} ({account}). Kanivet can use it for this cluster instead of the active profile."
            )
        };
        actions = actions.child(muted(
            format!("{text} Your kubeconfig and terminal are not changed."),
            p,
        ));
        let mut line = row().w_full().gap(6.).center_y();
        let selection = area("cluster-role", "Role", p)
            .grow(1.)
            .min_w(0.)
            .h(26.)
            .gap(6.)
            .px(8.)
            .fill(p.card)
            .child(label(role, 11.5, 500., p.fg).grow(1.))
            .child(pic(&i::DOWN, 12., p.sub))
            .on_press(|s: &mut Workspace| {
                s.manager.cluster_role_menu = !s.manager.cluster_role_menu
            });
        let caption = if binding.is_object() {
            "Switch role"
        } else {
            "Connect with AWS SSO"
        };
        let button = action("bind-cluster", caption, true, p);
        let chosen = ((*url).clone(), role.to_owned());
        let enabled =
            !m.busy() && (current_url != url.trim_end_matches('/') || current_role != role);
        line = line.child(selection).child(if enabled {
            button.on_press(move |s: &mut Workspace| s.bind_portal(Some(chosen.clone())))
        } else {
            button.opacity(0.45).focusable(false)
        });
        actions = actions.child(line);
        if m.cluster_role_menu {
            let mut options = col().w_full().padding(4.).radius(6.).fill(p.card);
            for (n, (portal, roles)) in choices.iter().enumerate() {
                if choices.len() > 1 {
                    let label_name = list(&m.auth["aws"], "sessions")
                        .iter()
                        .find(|r| r["startUrl"] == **portal)
                        .map(|r| val(r, "label"))
                        .filter(|v| !v.is_empty())
                        .unwrap_or(portal);
                    options = options.child(heading(label_name, n == 0, p));
                }
                for (i, candidate) in roles.iter().enumerate() {
                    let pick = ((*portal).clone(), candidate.clone());
                    let selected = url == portal && role == candidate;
                    options = options.child(
                        area(format!("cluster-role-{n}-{i}"), candidate, p)
                            .w_full()
                            .h(24.)
                            .gap(6.)
                            .px(8.)
                            .child(label(if selected { "✓" } else { "" }, 12., 500., p.blue).w(12.))
                            .child(label(candidate, 12., 400., p.fg))
                            .on_press(move |s: &mut Workspace| {
                                s.manager.cluster_selection = Some(pick.clone());
                                s.manager.cluster_role_menu = false;
                            }),
                    );
                }
            }
            actions = actions.child(options);
        }
    } else {
        let text = if binding.is_object() {
            format!(
                "Kanivet reaches this cluster as {current_role} through IAM Identity Center. Its access portal is unavailable."
            )
        } else if m.pending.values().any(|t| {
            matches!(
                t,
                manager::Task::SessionRoles(_, _) | manager::Task::Accounts(_)
            )
        }) {
            format!("Checking which roles you have in {account}…")
        } else if list(&m.auth["aws"], "sessions")
            .iter()
            .any(Manager::session_usable)
        {
            format!("None of your signed-in AWS access portals grants account {account}.")
        } else {
            format!(
                "Sign in to an AWS access portal from Cloud accounts to reach account {account} without another tool."
            )
        };
        actions = actions.child(muted(text, p));
    }
    if binding.is_object() {
        actions = actions.child(
            action("unbind-cluster", "Use kubeconfig credentials", false, p)
                .on_press(|s: &mut Workspace| s.bind_portal(None)),
        );
    }
    panel = panel.child(actions);
    Some(panel)
}

fn popup_key(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if s.manager.cluster_role_menu && e.key == Key::Escape {
        s.manager.cluster_role_menu = false;
        return true;
    }
    if let Some(idx) = s.manager.region_choice {
        let last = REGIONS.len() - 1;
        let next = match e.key {
            Key::Up => idx.saturating_sub(1),
            Key::Down => (idx + 1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Enter | Key::Escape => {
                if e.key == Key::Enter {
                    s.choose_region(idx)
                } else {
                    s.manager.region_choice = None
                }
                tx.focus("portal-region", false);
                return true;
            }
            _ => return false,
        };
        s.manager.region_choice = Some(next);
        tx.scroll_into_view(format!("region-{}", REGIONS[next].1));
        return true;
    }
    if s.manager.portal_menu.is_some() && e.key == Key::Escape {
        s.manager.portal_menu = None;
        s.manager.portal_confirm = None;
        return true;
    }
    if tx.focused() == Some("portal-label") && e.key == Key::Enter {
        s.portal_action("save");
        return true;
    }
    if s.manager.add_sso && tx.focused() == Some("portal-url") {
        if e.key == Key::Escape {
            toggle_add(s);
            return true;
        }
        if e.key == Key::Enter {
            s.login_new_portal();
            return true;
        }
    }
    false
}

pub(super) fn popup(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let m = &s.manager;
    let width = (w - 24.).min(420.);
    let header = row()
        .w_full()
        .h(40.)
        .center_y()
        .pl(14.)
        .pr(10.)
        .pt(2.)
        .child(label("Cloud accounts", 13., 600., p.fg))
        .child(space())
        .child(
            area("add-portal", "Add an AWS access portal", p)
                .size(22., 22.)
                .center()
                .child(pic(if m.add_sso { &i::X } else { &i::PLUS }, 13., p.sub))
                .on_press(toggle_add),
        );
    let mut body = col().w_full().px(8.).pt(6.).pb(8.);
    let cluster = current_cluster(m, p);
    let first = cluster.is_none();
    if let Some(cluster) = cluster {
        body = body.child(cluster)
    }
    body = body.child(heading("AWS IAM Identity Center", first, p));
    if m.add_sso {
        body = body.child(add_form(m, p))
    }
    let sessions = list(&m.auth["aws"], "sessions");
    if sessions.is_empty() {
        let message = if m.auth.is_null() {
            "Loading…"
        } else {
            "No AWS access portals yet. Add one with +, or run aws configure sso in a terminal — portals in ~/.aws/config show up here automatically."
        };
        body = body.child(muted(message, p).px(8.).pt(6.).pb(10.))
    }
    for (index, session) in sessions.iter().enumerate() {
        body = body.child(picker::portal_session(m, session, index, p));
    }
    body = picker::login_progress(body, m, p);
    if !m.error.is_empty() {
        body = body.child(muted(&m.error, p).color(p.red).padding(8.))
    }
    body = body.child(identity(m, 1, p)).child(identity(m, 2, p));
    let footer=text("Kanivet shares sign-ins with the AWS CLI, gcloud and az: signing in here signs your terminal in too, and terminal sign-ins (or Leapp sessions) appear here.")
        .wrap().font(TextStyle::new(11.,400.).lh(15.95)).color(p.dim).w_full().px(14.).pt(8.).pb(10.);
    let menu = col()
        .key("cloud-accounts-popup")
        .role("menu")
        .label("Cloud accounts")
        .modal(true, |s: &mut Workspace| s.menu = None)
        .on_key_preview(popup_key)
        .anchored("accounts", rune::Side::Bottom, rune::Align::End, 11.)
        .w(width)
        .max_h((h * 0.78).min(640.))
        .radius(10.)
        .backdrop_blur(30.)
        .fill(rgb(if p.dark { 0x323234 } else { 0xf6f6f7 }).alpha(0.92))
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
        .child(header)
        .child(hline(p))
        .child(
            col()
                .w_full()
                .shrink()
                .min_h(0.)
                .key("account-rows")
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
        .child(hline(p))
        .child(footer);
    el().absolute(0., 0.)
        .size(w, h)
        .on_background_press(|s: &mut Workspace| s.menu = None)
        .child(menu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Method, Request};
    use crate::tests::{click, input, settle, setup};
    use rune::{Env, KeyEvent, Runtime};
    use serde_json::json;

    #[test]
    fn account_popover_opens_above_the_workspace_and_respects_nested_escape() {
        for (size, dark) in [((1440., 900.), true), ((900., 560.), false)] {
            let mut s = Workspace::default();
            fixture::open(&mut s, "pods", dark);
            let mut rt = Runtime::new(s, render, size, Env::new(dark, 1.));
            rt.frame(0.);
            settle(&mut rt);
            let original = rt.state.desk.current().cluster.clone();
            click(&mut rt, "accounts");
            assert!(rt.find("cloud-accounts-popup").is_some());
            assert!(rt.state.desk.picker.is_none());
            click(&mut rt, "add-portal");
            input(&mut rt, "portal-url", "example.invalid/start");
            click(&mut rt, "portal-region");
            rt.key(KeyEvent::from(Key::Down));
            rt.key(KeyEvent::from(Key::Enter));
            settle(&mut rt);
            assert_eq!(rt.state.manager.region.text, "us-east-2");
            click(&mut rt, "cancel-portal");
            assert!(rt.find("portal-url").is_none());
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.find("cloud-accounts-popup").is_none());
            assert_eq!(rt.state.desk.current().cluster, original);
            assert_eq!(rt.state.operation_id, 0);
        }
    }

    #[test]
    fn cluster_role_defaults_to_read_only_and_remains_scoped_to_its_context() {
        let mut rt = setup("pods");
        click(&mut rt, "accounts");
        let context = rt.state.desk.current().cluster.clone();
        let portal = "https://test.invalid/start";
        rt.update(|s, _| {
            let m = &mut s.manager;
            m.auth["aws"]["sessions"] = json!([{"startUrl":portal,"state":"active"}]);
            m.cluster_identity = json!({"provider":"aws","accountId":"123"});
            m.cluster_roles
                .insert(portal.into(), vec!["Admin".into(), "Viewer".into()]);
        });
        settle(&mut rt);
        assert_eq!(
            preferred_role(&rt.state.manager.cluster_roles[portal], ""),
            Some("Viewer")
        );
        click(&mut rt, "cluster-role");
        click(&mut rt, "cluster-role-0-0");
        let (tx, rx) = std::sync::mpsc::channel();
        rt.update(|s, _| {
            s.demo = false;
            s.desk.ready = true;
            s.desk.tx = Some(tx);
        });
        click(&mut rt, "bind-cluster");
        let request = rx
            .try_iter()
            .find(|r| matches!(r, Request::Manage(_, Method::Put, _, _)))
            .unwrap();
        let Request::Manage(_, _, path, body) = request else {
            panic!()
        };
        assert_eq!(path, "cloud/cluster-auth/sso");
        assert_eq!(
            body,
            json!({"cluster":context,"startUrl":portal,"accountId":"123","roleName":"Admin"})
        );
    }

    #[test]
    fn account_portal_login_validates_then_registers_only_after_authorization() {
        let mut rt = setup("pods");
        click(&mut rt, "accounts");
        click(&mut rt, "add-portal");
        let (tx, rx) = std::sync::mpsc::channel();
        rt.update(|s, _| {
            s.demo = false;
            s.desk.ready = true;

            s.desk.tx = Some(tx);
        });
        input(&mut rt, "portal-url", "http://test.invalid/start");
        click(&mut rt, "login-portal");
        assert!(rt.state.manager.error.contains("HTTPS"));
        assert!(
            !rx.try_iter()
                .any(|r| matches!(r, Request::Manage(_, Method::Post, _, _)))
        );
        rt.update(|s, _| {
            s.manager.portal = TextEdit::new("test.invalid/start/#");
        });
        settle(&mut rt);
        click(&mut rt, "portal-url");
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        let post = || {
            let Request::Manage(token,_,path,body) = rx.try_iter().find(|r|matches!(r, Request::Manage(_,Method::Post,path,_) if path.starts_with("cloud/"))).unwrap() else { panic!() };
            (token, path, body)
        };
        let (login, path, body) = post();
        assert_eq!(path, "cloud/aws/sso/login");
        assert_eq!(
            body,
            json!({"startUrl":"https://test.invalid/start", "region":"us-east-1", "openBrowser":true})
        );
        rt.update(|s,_| {
            s.receive(vec![engine::Update::Operation(login,Ok(json!({"state":"pending","id":"abc","verificationUrl":"https://test.invalid/code","userCode":"ABCD"})))]);
            s.poll_login(false);
        });
        settle(&mut rt);
        assert!(rt.find("cancel-login").is_some());
        assert!(rt.find("open-login").is_some());
        let Request::Manage(check,_,_,_)=rx.try_iter().find(|r| matches!(r,Request::Manage(_,Method::Get,path,_) if path=="cloud/aws/sso/login/abc")).unwrap() else {panic!()};
        rt.update(|s,_| {s.receive(vec![engine::Update::Operation(check, Ok(json!({"state":"authorized","startUrl":"https://test.invalid/start","region":"us-east-1"})))]);});
        settle(&mut rt);
        let (_, path, body) = post();
        assert_eq!(path, "cloud/aws/sso/session");
        assert_eq!(
            body,
            json!({"startUrl":"https://test.invalid/start","region":"us-east-1","label":""})
        );
        assert!(rt.find("portal-url").is_none());
        assert!(rt.state.manager.portal.text.is_empty());
        assert!(rt.find("cloud-accounts-popup").is_some());
    }
}
