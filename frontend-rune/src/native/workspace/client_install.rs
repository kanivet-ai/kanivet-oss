//! Explicit client discovery and review. Automatic MCP status polling never
//! scans the user's client configuration or issues an installation request.
use super::*;

#[derive(Default)]
pub(super) struct Clients {
    rows: Option<Vec<Value>>,
    full: bool,
    pending: Option<(u64, &'static str)>,
    review: Value,
    message: String,
    error: String,
}
impl Clients {
    pub(super) fn cancel(&mut self) -> bool {
        if self.review.is_null()
            && self
                .pending
                .is_none_or(|(_, op)| matches!(op, "confirm" | "list"))
        {
            return false;
        }
        self.review = Value::Null;
        self.pending = None;
        true
    }
    fn accept(&mut self, id: u64, res: &engine::Response) -> bool {
        let Some((token, action)) = self.pending else {
            return false;
        };
        if token != id {
            return false;
        }
        self.pending = None;
        self.review = Value::Null;
        match res {
            Err(err) => self.error = err.clone(),
            Ok(data) if action == "list" || action == "confirm" => {
                let Some(rows) = data["clients"].as_array() else {
                    self.error = "Could not read agent configurations.".into();
                    return true;
                };
                self.rows = Some(rows.clone());
                if action == "confirm" {
                    let done = data["completed"].as_u64().unwrap_or(0);
                    let count = data["requested"].as_u64().unwrap_or(0);
                    if done != count || done == 0 {
                        self.error = format!(
                            "{done} of {count} changes completed. Refresh and review the remaining clients."
                        );
                    } else {
                        self.message =
                            "Configuration updated. Restart affected clients to load the change."
                                .into();
                    }
                }
            }
            Ok(data) if !val(data, "ticket").is_empty() && !list(data, "changes").is_empty() => {
                self.review = data.clone()
            }
            _ => self.error = "No changes available for review.".into(),
        }
        true
    }
}
impl Workspace {
    fn client_request(&mut self, action: &'static str, id: &str, mode: &str) {
        if !self.mcp.open
            || self.mcp.status["enabled"] != true
            || self.mcp.clients.pending.is_some()
        {
            return;
        }
        let c = &mut self.mcp.clients;
        let request = if action == "confirm" {
            let ticket = val(&c.review, "ticket");
            if ticket.is_empty() || list(&c.review, "changes").is_empty() {
                return;
            }
            json!({"action":"confirm","ticket":ticket})
        } else {
            json!({"action":action,"id":id,"mode":mode})
        };
        c.review = Value::Null;
        c.error.clear();
        c.message.clear();
        if self.demo || !self.desk.ready || self.desk.tx.is_none() {
            c.error = "Client setup requires a connected native service.".into();
            return;
        }
        self.operation_id += 1;
        c.pending = Some((self.operation_id, action));
        self.desk.send(Request::Manage(
            self.operation_id,
            Method::Post,
            "workspace/mcp/clients".into(),
            request,
        ));
    }
    pub(super) fn client_response(&mut self, id: u64, res: &engine::Response) -> bool {
        self.mcp.open && self.mcp.clients.accept(id, res)
    }
}
fn state_label(state: &str, full: bool) -> &'static str {
    match state {
        "not_detected" => "Not detected",
        "not_installed" => "Not connected",
        "installed" if full => "Installed · full",
        "installed" => "Installed · read-only",
        "outdated" => "Outdated",
        "blocked" => "Blocked",
        _ => "Unknown",
    }
}

pub(super) fn section(m: &State, p: P) -> El {
    let c = &m.clients;
    let busy = c.pending.is_some() || !c.review.is_null();
    let mut body = col().w_full().gap(4.).child(
        row()
            .w_full()
            .h(42.)
            .center_y()
            .child(heading("Connect an agent", p))
            .child(space())
            .child(
                button(
                    "clients-detect",
                    if c.rows.is_some() {
                        "Refresh"
                    } else {
                        "Detect clients"
                    },
                    p,
                )
                .disabled(busy || m.status["enabled"] != true)
                .on_press(|s: &mut Workspace| s.client_request("list", "", "readonly")),
            ),
    );
    if !c.error.is_empty() {
        body = body.child(note(&c.error, p.red))
    }
    if !c.message.is_empty() {
        body = body.child(note(&c.message, p.green))
    }
    if c.pending.is_some() {
        body = body.child(note("Checking…", p.sub))
    }
    let Some(rows) = &c.rows else { return body };
    let mut modes =
        row()
            .w_full()
            .h(33.)
            .gap(5.)
            .center_y()
            .child(label("Install with", 12., 400., p.sub));
    for (key, name, full) in [
        ("clients-readonly", "Read-only", false),
        ("clients-full", "Full", true),
    ] {
        modes = modes.child(
            button(key, name, p)
                .disabled(busy)
                .fill(if full == c.full {
                    p.blue.alpha(0.25)
                } else {
                    p.ctrl
                })
                .on_press(move |s: &mut Workspace| s.mcp.clients.full = full),
        );
    }
    let outdated = rows
        .iter()
        .filter(|v| {
            v["state"] == "outdated"
                && v["canInstall"] == true
                && matches!(val(v, "mode"), "full" | "readonly")
        })
        .count();
    if outdated > 0 {
        modes = modes.child(space()).child(
            button("clients-update-all", &format!("Update all ({outdated})"), p)
                .disabled(busy)
                .on_press(|s: &mut Workspace| s.client_request("update-all", "", "readonly")),
        );
    }
    body = body.child(modes);
    for v in rows {
        let id = val(v, "id");
        let name = val(v, "label");
        let state = val(v, "state");
        let full = val(v, "mode") == "full";
        let mode = if c.full { "full" } else { "readonly" };
        let current = if full { "full" } else { "readonly" };
        let mut r = row()
            .w_full()
            .gap(6.)
            .h(34.)
            .center_y()
            .child(label(name, 13., 500., p.fg))
            .child(label(
                state_label(state, full),
                12.,
                400.,
                match state {
                    "installed" => p.green,
                    "outdated" | "blocked" => p.orange,
                    _ => p.sub,
                },
            ))
            .child(space());
        let action = |op: &'static str, title: &str, mode: &'static str| {
            let k = id.to_owned();
            button(&format!("clients-{op}-{id}"), title, p)
                .disabled(busy)
                .on_press(move |s: &mut Workspace| s.client_request(op, &k, mode))
        };
        if v["canInstall"] == true {
            match state {
                "outdated" => r = r.child(action("install", "Update", current)),
                "not_installed" => r = r.child(action("install", &format!("Add to {name}"), mode)),
                "installed" if c.full != full => {
                    r = r.child(action(
                        "install",
                        if c.full {
                            "Switch to full"
                        } else {
                            "Switch to read-only"
                        },
                        mode,
                    ))
                }
                _ => {}
            }
            if matches!(state, "installed" | "outdated") {
                r = r.child(action("uninstall", "Remove", current))
            }
        }
        body = body.child(r);
        if !val(v, "detail").is_empty() {
            body = body.child(note(val(v, "detail"), p.sub))
        }
        if state == "blocked" {
            body = body.child(note(
                "Your organization’s policy decides which MCP servers this client may use.",
                p.orange,
            ))
        }
    }
    body
}

pub(super) fn review(c: &Clients, p: P) -> Option<El> {
    let changes = list(&c.review, "changes");
    if changes.is_empty() {
        return None;
    }
    let mut body=col().w_full().gap(10.).padding(18.)
        .child(label("Review client changes",16.,600.,p.fg))
        .child(note("Existing kanivet entries may belong to another installation. Check the target before continuing.",p.orange));
    for ch in changes {
        let client = &ch["client"];
        let plan = &ch["plan"];
        let title = if plan["action"] == "uninstall" {
            "Remove the kanivet server"
        } else if ch["mode"] == "full" {
            "Use the full endpoint"
        } else {
            "Use the read-only endpoint"
        };
        body = body.child(label(
            format!("{} · {title}", val(client, "label")),
            14.,
            600.,
            p.fg,
        ));
        if ch["mode"] == "full" && plan["action"] != "uninstall" {
            body=body.child(note("The full endpoint may allow changes and pod commands depending on server settings.",p.orange));
        }
        for f in list(plan, "files").iter().filter_map(Value::as_str) {
            body = body.child(note(
                format!(
                    "Edits {f}{}",
                    if plan["backup"] == true {
                        " (backed up first)"
                    } else {
                        ""
                    }
                ),
                p.fg,
            ))
        }
        for cmd in list(plan, "commands").iter().filter_map(Value::as_str) {
            body = body.child(note(cmd, p.fg))
        }
        if !val(plan, "note").is_empty() {
            body = body.child(note(val(plan, "note"), p.sub))
        }
    }
    let remove = changes.iter().all(|v| v["plan"]["action"] == "uninstall");
    Some(
        fill()
            .child(
                fill()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(body),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.)
                    .padding(14.)
                    .child(space())
                    .child(
                        button("clients-cancel", "Cancel", p).on_press(|s: &mut Workspace| {
                            s.mcp.clients.cancel();
                        }),
                    )
                    .child(
                        button(
                            "clients-confirm",
                            if remove { "Remove" } else { "Confirm" },
                            p,
                        )
                        .on_press(|s: &mut Workspace| s.client_request("confirm", "", "")),
                    ),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::KeyEvent;
    fn press(rt: &mut rune::Runtime<Workspace>, id: &str) {
        rt.update(|_, tx| tx.scroll_into_view(id.to_owned()));
        settle(rt);
        let (x, y) = rt.find(id).expect("missing client control");
        assert_eq!(
            rt.element_at_with(x, y, rune::Pick::new().interactive(true))
                .and_then(|n| n.key.as_deref().map(str::to_owned))
                .as_deref(),
            Some(id)
        );
        click(rt, id)
    }
    fn rows() -> Value {
        json!({"clients":[
          {"id":"codex","label":"Codex","state":"installed","canInstall":true,"mode":"readonly"},
          {"id":"gemini","label":"Gemini CLI","state":"outdated","canInstall":true,"mode":"readonly"},
          {"id":"claude-code","label":"Claude Code","state":"blocked","canInstall":true},
          {"id":"cursor","label":"Cursor","state":"not_installed","canInstall":true}
        ]})
    }
    #[test]
    fn client_mode_policy_and_cancel() {
        let mut rt = setup("pods");
        click(&mut rt, "mcp");
        rt.update(|s, _| {
            s.mcp.status["enabled"] = true.into();
            s.mcp.clients.pending = Some((101, "list"));
            assert!(s.client_response(101, &Ok(rows())));
        });
        settle(&mut rt);
        assert!(rt.find("clients-install-claude-code").is_none());
        assert!(rt.find("clients-install-codex").is_none());
        assert!(rt.find("clients-install-cursor").is_some());
        assert!(rt.find("clients-update-all").is_some());
        press(&mut rt, "clients-full");
        assert!(rt.find("clients-install-codex").is_some());
        press(&mut rt, "clients-readonly");
        assert!(!rt.state.mcp.clients.full);
        for op in ["install", "uninstall"] {
            rt.update(|s,_|{
                s.mcp.clients.pending=Some((102,op));
                assert!(s.client_response(102,&Ok(json!({"ticket":"fake","changes":[{"client":{"label":"Codex"},"mode":"readonly","plan":{"action":op,"files":["lab/config.toml"],"backup":true}}]}))));
            });
            settle(&mut rt);
            assert!(rt.find("clients-confirm").is_some());
            if op == "install" {
                press(&mut rt, "clients-cancel")
            } else {
                rt.key(KeyEvent::from(Key::Escape));
                settle(&mut rt);
            }
            assert!(rt.state.mcp.open && rt.state.mcp.clients.review.is_null());
            assert!(rt.find("clients-confirm").is_none());
        }
    }
    #[test]
    fn client_review_ignores_stale_or_closed_responses() {
        let mut s = Workspace::default();
        s.mcp.open = true;
        s.mcp.clients.pending = Some((3, "list"));
        assert!(!s.client_response(2, &Ok(rows())));
        s.close_mcp();
        assert!(!s.client_response(3, &Ok(rows())));
        assert!(s.mcp.clients.rows.is_none());
        s.mcp.open = true;
        s.mcp.clients.pending = Some((5, "install"));
        s.close_mcp();
        assert!(s.mcp.open && s.mcp.clients.pending.is_none());
        assert!(!s.client_response(5, &Ok(rows())));
        s.mcp.clients.pending = Some((6, "uninstall"));
        assert!(s.client_response(6, &Ok(json!({"changes":[{}]}))));
        assert!(s.mcp.clients.review.is_null() && !s.mcp.clients.error.is_empty());
    }
}
