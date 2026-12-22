//! Native settings, code chooser and read-only working tree review.
use super::*;
use actions::code::{Screen, State as Code};
use rune_kit::{Kit, diff::DiffView};

pub(super) fn section(p: P) -> El {
    col()
        .w_full()
        .gap(4.)
        .child(
            row()
                .w_full()
                .h(42.)
                .center_y()
                .child(heading("Code locations", p))
                .child(space())
                .child(
                    button("mcp-code-locations", "Manage folders", p)
                        .on_press(Workspace::code_open),
                ),
        )
        .child(note(
            "Match resources to saved GitOps, Helm and Terraform projects in local Spaces.",
            p.sub,
        ))
}
fn toolbar() -> El {
    row().w_full().h(32.).gap(6.).center_y()
}
fn primary(key: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .center()
        .px(10.)
        .h(26.)
        .fill(p.blue)
        .child(label(title, 12., 600., WHITE))
}
fn scrolling(body: El) -> El {
    fill()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}

fn locations(s: &Workspace, c: &Code, p: P) -> El {
    let mut body = col().w_full().gap(9.);
    if c.locations.is_empty() && !c.busy() && c.error.is_empty() {
        body=body.child(note("No folders yet. Add a checkout that is open in a local Space. You can enter a Git remote or Helm chart name to help match it to resources.",p.sub).key("code-empty"))
    }
    for (n, loc) in c.locations.iter().enumerate() {
        let path = val(loc, "path").to_owned();
        let name = val(loc, "name");
        let selected = c.chosen == path;
        let mut card = col()
            .w_full()
            .gap(4.)
            .radius(10.)
            .padding(10.)
            .fill(p.card)
            .border(1., if selected { p.blue } else { p.line })
            .child(
                toolbar()
                    .child(
                        label(name, 13., 600., p.fg)
                            .help(path.clone())
                            .grow(1.)
                            .min_w(0.),
                    )
                    .child(
                        button(&format!("code-review-{n}"), "Review changes", p)
                            .on_press(move |s: &mut Workspace| s.code_review(n)),
                    )
                    .child(
                        tool(
                            &format!("code-remove-{n}"),
                            &format!("Remove {name}"),
                            &i::BULK_DELETE,
                            p,
                        )
                        .on_press(move |s: &mut Workspace| s.code_mut().forget(n)),
                    ),
            )
            .child(label(&path, 11.5, 400., p.sub).help(path.clone()));
        if let Some(remote) = loc["remotes"][0].as_str() {
            card = card.child(label(remote, 11.5, 400., p.sub).help(remote.to_owned()));
        }
        let charts = list(loc, "charts");
        if !charts.is_empty() {
            let names = charts
                .iter()
                .take(3)
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            card = card.child(label(
                format!(
                    "Charts   {names}{}",
                    if charts.len() > 3 { "…" } else { "" }
                ),
                11.5,
                500.,
                p.sub,
            ))
        }
        if let Some(match_) = c.suggestion(&path) {
            card = card.child(note(val(match_, "reason"), p.green).key(format!("code-match-{n}")))
        }
        if !s.mcp.open && s.panel.page == Page::Chat {
            card = card.child(
                button(&format!("code-select-{n}"), "Use this location", p).on_press(
                    move |s: &mut Workspace| {
                        let c = s.code_mut();
                        if c.busy() {
                            return;
                        }
                        c.chosen = path.clone();
                        c.back()
                    },
                ),
            )
        }
        body = body.child(card)
    }
    body=body.child(note("Only the location metadata is saved. Review reads changes through the selected Space. Ask AI cannot edit files or commit changes.",p.sub));
    scrolling(body)
}

fn picker(c: &Code, p: P) -> El {
    let mut body=col().w_full().gap(6.).child(note("Choose a local Space at the root of your checkout. The folder must stay open in Spaces while reviewing changes.",p.sub));
    for (n, t) in c.candidates.iter().enumerate() {
        let cwd = val(t, "cwd");
        body = body.child(
            area(format!("code-folder-{n}"), cwd, p)
                .w_full()
                .h(36.)
                .px(10.)
                .gap(7.)
                .fill(p.card)
                .child(
                    label(cwd, 12., 500., p.fg)
                        .help(cwd.to_owned())
                        .grow(1.)
                        .min_w(0.),
                )
                .child(label("›", 16., 500., p.sub))
                .on_press(move |s: &mut Workspace| s.code_mut().choose_candidate(n)),
        );
    }
    if c.candidates.is_empty() && !c.busy() && c.error.is_empty() {
        body = body.child(note("No local project folders are open in Spaces.", p.sub))
    }
    scrolling(body)
}
fn confirm(c: &Code, p: P) -> El {
    let add = c.screen == Screen::Add;
    let path = val(&c.candidate, if add { "cwd" } else { "path" });
    let mut body = col()
        .w_full()
        .padding(11.)
        .gap(8.)
        .radius(10.)
        .fill(p.card)
        .child(note(path, p.fg));
    if add {
        body=body.child(note("Save this folder as a code location on this computer. The optional fields help match projects without scanning files.",p.sub))
            .child(heading("Git remote",p))
            .child(field(&c.remote,"code-remote","HTTPS repository URL without credentials",p,30.).w_full()
                .on_edit(|s:&mut Workspace|&mut s.code_mut().remote))
            .child(heading("Helm charts",p))
            .child(field(&c.charts,"code-charts","Comma-separated chart names",p,30.).w_full()
                .on_edit(|s:&mut Workspace|&mut s.code_mut().charts));
    } else {
        body = body.child(note(
            "Forget this code location? The folder and its files will stay on disk.",
            p.sub,
        ))
    }
    body = body.child(
        toolbar()
            .child(space())
            .child(
                button("code-cancel", "Cancel", p)
                    .on_press(|s: &mut Workspace| s.code_mut().back()),
            )
            .child(
                primary(
                    "code-confirm",
                    if add {
                        "Save location"
                    } else {
                        "Remove location"
                    },
                    p,
                )
                .disabled(c.busy())
                .on_press(Workspace::code_confirm),
            ),
    );
    scrolling(body)
}
fn change_status(status: &str) -> &str {
    match status {
        "A" | "?" => "A",
        "D" => "D",
        "U" => "U",
        _ => "M",
    }
}

fn code_review(s: &Workspace, c: &Code, p: P) -> El {
    let r = &c.review;
    let folder = c.selected().map(|v| val(v, "name")).unwrap_or_default();
    let branch = if r.branch.is_empty() {
        "Working tree"
    } else {
        &r.branch
    };
    let mut body = fill()
        .gap(7.)
        .child(label(format!("{folder} · {branch}"), 12., 500., p.sub).help(c.chosen.clone()))
        .child(note(
            "Changes may include work by other people or tools.",
            p.sub,
        ));
    if !c.busy() && c.error.is_empty() {
        let current = r
            .entries
            .iter()
            .map(|entry| entry.path.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let mut summary = format!("{} changed files", current.len());
        let mark = if let Some((_, baseline)) = &c.baseline {
            let recent = current
                .iter()
                .filter(|path| !baseline.contains(**path))
                .count();
            summary = format!("{recent} new paths since marking");
            "Clear markers"
        } else {
            "Mark current files"
        };
        body=body.child(toolbar().child(label(summary,11.5,500.,p.sub).min_w(0.).grow(1.))
            .child(button("code-mark",mark,p)
              .help("Remember these paths in this review. Refresh to see newly changed files.")
              .on_press(|s:&mut Workspace|s.code_mut().toggle_baseline())));
    }
    if r.entries.is_empty() {
        if !c.busy() && c.error.is_empty() {
            body = body.child(note("No changes in the working tree.", p.sub).key("code-no-changes"))
        }
        return body;
    }
    let mut files = col()
        .w_full()
        .gap(2.)
        .role("listbox")
        .label("Changed files");
    for (n, e) in r.entries.iter().enumerate() {
        let status = change_status(&e.status);
        let color = match status {
            "A" => p.green,
            "D" => p.red,
            "U" => p.orange,
            _ => p.blue,
        };
        let mut file = area(format!("code-file-{n}"), &e.path, p)
            .role("option")
            .h(29.)
            .px(8.)
            .gap(7.)
            .w_full()
            .fill(if r.selected == Some(n) {
                p.blue.alpha(0.21)
            } else {
                p.card
            })
            .child(mono(status, 12., 600., color).w(14.))
            .child(
                label(&e.path, 12., 500., p.fg)
                    .help(e.path.clone())
                    .grow(1.)
                    .min_w(0.),
            )
            .child(label(e.group, 11., 500., p.sub));
        if c.preexisting.contains(&e.path) {
            file = file.child(
                label("yours", 11., 600., p.orange)
                    .key(format!("code-preexisting-{n}"))
                    .help("Already changed when work began"),
            )
        } else if let Some((_, baseline)) = &c.baseline {
            let before = baseline.contains(&e.path);
            file = file.child(
                label(
                    if before { "Earlier" } else { "New" },
                    11.,
                    600.,
                    if before { p.sub } else { p.green },
                )
                .key(format!(
                    "code-{}-{n}",
                    if before { "earlier" } else { "new" }
                ))
                .help(if before {
                    "Already changed when marked"
                } else {
                    "This path changed after you marked the list"
                }),
            );
        }
        files = files.child(
            file.disabled(c.busy())
                .on_press(move |s: &mut Workspace| s.code_preview(n)),
        )
    }
    body = body.child(
        col()
            .w_full()
            .h((r.entries.len() as f32 * 31.).min(147.))
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(files),
    );
    let Some(file) = r.selected_entry() else {
        return body;
    };
    let mut tools = toolbar().child(
        mono(&file.path, 11.5, 500., p.fg)
            .help(file.path.clone())
            .min_w(0.)
            .grow(1.),
    );
    if r.preview.notice.is_empty() && !c.busy() && c.error.is_empty() {
        tools = tools
            .child(label(
                format!("+{}", r.preview.additions),
                11.,
                600.,
                p.green,
            ))
            .child(label(format!("−{}", r.preview.deletions), 11., 600., p.red));
        for (unified, key, name) in [
            (false, "code-split", "Split"),
            (true, "code-unified", "Unified"),
        ] {
            tools = tools.child(
                button(key, name, p)
                    .fill(if r.unified == unified {
                        p.blue.alpha(0.24)
                    } else {
                        p.ctrl
                    })
                    .on_press(move |s: &mut Workspace| {
                        let review = &mut s.code_mut().review;
                        review.preview.mode(unified);
                        review.unified = unified;
                    }),
            )
        }
    }
    body = body.child(tools);
    if !r.preview.notice.is_empty() {
        body = body.child(note(&r.preview.notice, p.sub).key("code-notice"))
    } else if c.error.is_empty() && !c.busy() {
        let viewer = DiffView::new(
            |s: &Workspace| &s.code_state().review.preview.diff,
            |s: &mut Workspace| &mut s.code_mut().review.preview.diff,
        )
        .key("code-review-diff")
        .header_height(0.)
        .sticky_headers(false)
        .scroll_bar(true)
        .build(s, &Kit::neutral(p.dark));
        body = body.child(fill().fill(p.card).child(viewer));
    }
    if !c.busy() && c.error.is_empty() {
        body = body.child(
            toolbar()
                .child(
                    primary("code-keep", "Keep", p).on_press(|s: &mut Workspace| {
                        s.code_mut().note =
                            "Kept in your working tree. Nothing was committed.".into()
                    }),
                )
                .child(label("Read-only review", 11.5, 500., p.sub)),
        );
    }
    body
}

pub(in crate::view) fn render(s: &Workspace, p: P) -> El {
    let c = s.code_state();
    let title = match c.screen {
        Screen::Add => "Save code location",
        Screen::Picker => "Choose a folder",
        Screen::Remove => "Remove code location",
        Screen::Review => "Review changes",
        _ => "Code locations",
    };
    let mut head = toolbar()
        .child(button("code-back", "‹ Back", p).on_press(|s: &mut Workspace| s.code_mut().back()))
        .child(label(title, 13., 600., p.fg).grow(1.).min_w(0.));
    match c.screen {
        Screen::Locations => {
            head = head
                .child(
                    button("code-add", "Add folder…", p)
                        .disabled(c.busy())
                        .on_press(Workspace::code_picker),
                )
                .child(
                    button("code-refresh", "Refresh", p)
                        .disabled(c.busy())
                        .on_press(Workspace::code_open),
                )
        }
        Screen::Review => {
            head = head.child(
                button("code-reload", "Refresh diff", p)
                    .disabled(c.busy())
                    .on_press(Workspace::code_refresh),
            )
        }
        _ => {}
    }
    let mut body = fill()
        .key("code-locations")
        .padding(13.)
        .gap(9.)
        .fill(p.bg)
        .child(head)
        .child(hline(p));
    if !c.error.is_empty() {
        body = body.child(note(&c.error, p.red).key("code-error"))
    }
    if !c.note.is_empty() {
        body = body.child(note(&c.note, p.green).key("code-note"))
    }
    if c.busy() {
        body = body.child(note(
            if c.screen == Screen::Review {
                "Reading changes…"
            } else {
                "Loading…"
            },
            p.sub,
        ))
    }
    body.child(match c.screen {
        Screen::Review => code_review(s, c, p),
        Screen::Picker => picker(c, p),
        Screen::Add | Screen::Remove => confirm(c, p),
        _ => locations(s, c, p),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use std::sync::mpsc::{Receiver, channel};
    type Rt = rune::Runtime<Workspace>;
    fn attach(rt: &mut Rt) -> Receiver<Request> {
        let (tx, rx) = channel();
        rt.update(|s, _| {
            s.desk.tx = Some(tx);
            s.desk.ready = true;
            s.demo = false;
        });
        settle(rt);
        rx
    }
    fn operation(rx: &Receiver<Request>, endpoint: &str) -> (u64, Option<Value>) {
        let Request::Operation(id, path, body) = rx.try_recv().expect("expected isolated request")
        else {
            panic!("unrelated request")
        };
        assert_eq!(path, endpoint);
        (id, body)
    }
    fn reply(rt: &mut Rt, id: u64, data: Value) {
        rt.update(|s, _| assert!(s.mcp_response(id, &Ok(data.clone()))));
        settle(rt)
    }
    fn locations(rt: &mut Rt, rx: &Receiver<Request>) {
        let (id, body) = operation(rx, "workspace/code");
        assert_eq!(body.unwrap()["op"], "list");
        reply(
            rt,
            id,
            json!({"locations":[{"name":"web","path":"/sample/web","charts":["front"],"remotes":["https://example.invalid/project/web"]}],
            "suggestions":[{"location":{"path":"/sample/web"},"reason":"folder name resembles web","score":20}]}),
        );
    }
    fn folders() -> Value {
        json!({"terminals":[{"address":"t001","machine":"","cwd":"/sample/web"},
            {"address":"t002","machine":"","cwd":"/sample/web"},{"address":"remote/t1","machine":"remote","cwd":"/sample/cloud"}]})
    }
    fn fix() -> (Rt, Receiver<Request>) {
        let mut rt = setup("detail");
        click(&mut rt, "more");
        click(&mut rt, "draft-fix");
        let rx = attach(&mut rt);
        click(&mut rt, "fix-locations");
        locations(&mut rt, &rx);
        (rt, rx)
    }
    #[test]
    fn fix_selects_a_location_and_only_prepares_an_unsent_draft() {
        let (mut rt, rx) = fix();
        assert!(rt.find("code-match-0").is_some());
        click(&mut rt, "code-select-0");
        click(&mut rt, "fix-start");
        assert!(rt.find("question").is_some());
        let draft = &rt.state.panel.first.text;
        assert!(draft.contains("web project") && !draft.contains("/sample/web"));
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn settings_picker_and_remove_cancel_without_sending_changes() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.mcp.open = true;
            s.mcp.status = json!({"enabled":false})
        });
        let rx = attach(&mut rt);
        rt.update(|s, _| s.code_open());
        locations(&mut rt, &rx);
        click(&mut rt, "code-remove-0");
        assert!(rt.find("code-confirm").is_some());
        click(&mut rt, "code-cancel");
        click(&mut rt, "code-add");
        let (id, body) = operation(&rx, "workspace/spaces");
        assert!(body.is_none());
        reply(&mut rt, id, folders());
        assert!(rt.find("code-folder-1").is_none());
        click(&mut rt, "code-folder-0");
        assert!(rt.find("code-remote").is_some());
        click(&mut rt, "code-cancel");
        click(&mut rt, "code-back");
        assert_eq!(rt.state.mcp.code.locations.len(), 1);
        assert!(rx.try_recv().is_err())
    }
    #[test]
    fn changes_review_file_switch_binary_and_keep_are_read_only() {
        let (mut rt, rx) = fix();
        rt.update(|s, _| {
            s.panel.data["chat"] =
                json!({"code":{"repo":"/sample/web","dirtyAtStart":["web.yaml"]}})
        });
        click(&mut rt, "code-review-0");
        let (id, _) = operation(&rx, "workspace/spaces");
        reply(&mut rt, id, folders());
        let (id, body) = operation(&rx, "workspace/spaces/review");
        let body = body.unwrap();
        assert_eq!(body["address"], "t001");
        assert_eq!(body["view"], "working");
        assert_eq!(body["root"], "/sample/web");
        reply(
            &mut rt,
            id,
            json!({"root":"/sample/web","status":"## lab\0 M web.yaml\0?? icon.png\0"}),
        );
        let (id, body) = operation(&rx, "workspace/spaces/review");
        assert_eq!(body.unwrap()["file"], "web.yaml");
        reply(
            &mut rt,
            id,
            json!({"root":"/sample/web","patch":"@@ -1 +1 @@\n-version: 1\n+version: 2\n"}),
        );
        assert!(rt.find("code-preexisting-0").is_some());
        assert!(rt.find("code-review-diff").is_some());
        click(&mut rt, "code-unified");
        assert!(rt.state.panel.code.review.unified);
        click(&mut rt, "code-split");
        assert!(!rt.state.panel.code.review.unified);
        click(&mut rt, "code-file-1");
        let (id, body) = operation(&rx, "workspace/spaces/review");
        assert_eq!(body.unwrap()["group"], "untracked");
        reply(
            &mut rt,
            id,
            json!({"root":"/sample/web","notice":"Binary file"}),
        );
        assert!(rt.find("code-notice").is_some());
        click(&mut rt, "code-keep");
        assert!(rt.find("code-note").is_some());
        click(&mut rt, "code-back");
        assert_eq!(rt.state.panel.code.screen, Screen::Locations);
        assert!(rx.try_recv().is_err())
    }
    #[test]
    fn review_marker_tracks_new_paths_only_on_the_same_branch() {
        let (mut rt, rx) = fix();
        click(&mut rt, "code-review-0");
        for (i, branch) in ["main", "main", "other"].into_iter().enumerate() {
            if i > 0 {
                click(&mut rt, "code-reload")
            }
            let (id, _) = operation(&rx, "workspace/spaces");
            reply(&mut rt, id, folders());
            let (id, _) = operation(&rx, "workspace/spaces/review");
            let extra = if i == 0 { "" } else { "?? after.txt\0" };
            let status = format!("## {branch}\0 M before.txt\0{extra}");
            reply(&mut rt, id, json!({"root":"/sample/web","status":status}));
            let (id, _) = operation(&rx, "workspace/spaces/review");
            reply(
                &mut rt,
                id,
                json!({"root":"/sample/web","patch":"@@ -1 +1 @@\n-old\n+new\n"}),
            );
            match i {
                0 => click(&mut rt, "code-mark"),
                1 => {
                    assert!(rt.find("code-earlier-0").is_some());
                    assert!(rt.find("code-new-1").is_some());
                }
                _ => {
                    assert!(rt.state.panel.code.baseline.is_none());
                    assert!(rt.find("code-new-1").is_none());
                }
            }
        }
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn reject_changed_checkout_and_late_location_replies() {
        let (mut rt, rx) = fix();
        click(&mut rt, "code-review-0");
        let (id, _) = operation(&rx, "workspace/spaces");
        reply(&mut rt, id, folders());
        let (id, _) = operation(&rx, "workspace/spaces/review");
        reply(
            &mut rt,
            id,
            json!({"root":"/sample/different","status":"## branch\0 M hidden\0"}),
        );
        assert!(rt.find("code-error").is_some());
        assert!(rt.state.panel.code.review.entries.is_empty());
        click(&mut rt, "code-reload");
        let (id, _) = operation(&rx, "workspace/spaces");
        click(&mut rt, "code-back");
        rt.update(|s, _| assert!(!s.code_response(id, &Ok(folders()))));
        assert!(rx.try_recv().is_err());
        click(&mut rt, "code-refresh");
        let (id, _) = operation(&rx, "workspace/code");
        rt.update(|s, _| s.desk.tab().cluster = "other-lab".into());
        reply(&mut rt, id, json!({"locations":[{"path":"stale"}]}));
        assert!(rt.state.panel.code.locations.is_empty());
    }
    #[test]
    fn spaces_navigation_preserves_the_original_session() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.open_panel(Page::Spaces);
            s.panel.data = folders()
        });
        let rx = attach(&mut rt);
        click(&mut rt, "space-code-locations");
        locations(&mut rt, &rx);
        click(&mut rt, "code-back");
        assert_eq!(rt.state.panel.data, folders());
        assert_eq!(rt.state.panel.page, Page::Spaces);
        assert!(rx.try_recv().is_err())
    }
}
