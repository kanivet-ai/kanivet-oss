//! External MCP is independent of the Ask drawer. Indicator polling never
//! retrieves the bearer token. Only an explicit reveal or manual setup does.
use super::*;
#[path = "client_install.rs"]
mod client_install;
#[path = "code_view.rs"]
pub(super) mod code_view;
use engine::{Method, Request};
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Poll(bool),
    Reveal,
    Manual,
    Set(&'static str, bool),
    Rotate,
}

#[derive(Default)]
pub struct State {
    clients: client_install::Clients,
    pub code: actions::code::State,
    pub open: bool,
    status: Value,
    last: Option<Instant>,
    pending: Option<(u64, Action)>,
    error: String,
    confirm: Option<Action>,
    reveal: bool,
    manual: bool,
    credentials: Value,
    tools: bool,
    recipe: usize,
    full: bool,
}

#[cfg(test)]
impl State {
    pub(crate) fn tools_visible(&self) -> bool {
        self.tools
    }
}

fn access(v: &Value) -> &'static str {
    if v["enabled"] != true {
        return "";
    }
    match (v["allowWrites"] == true, v["allowExec"] == true) {
        (true, true) => "writes + pod exec",
        (true, false) => "writes",
        (false, true) => "pod exec",
        _ => "",
    }
}

fn running(s: &Workspace) -> &str {
    if s.panel.page == Page::Chat
        && s.panel.cluster == s.desk.current().cluster
        && s.panel.data["chat"]["running"] == true
    {
        return val(&s.panel.data["chat"], "id");
    }
    let status = &s.mcp.status;
    if val(status, "activeCluster") != s.desk.current().cluster {
        return "";
    }
    let id = val(status, "running");
    if s.panel.page == Page::Chat
        && val(&s.panel.data["chat"], "id") == id
        && s.panel.data["chat"]["running"] == false
    {
        return "";
    }
    id
}

impl Workspace {
    fn mcp_send(&mut self, action: Action) {
        if let Some((_, pending)) = self.mcp.pending {
            if !matches!(pending, Action::Poll(_)) || matches!(action, Action::Poll(_)) {
                return;
            }
        }
        let cluster = self.desk.current().cluster.clone();
        let m = &mut self.mcp;
        m.last = Some(Instant::now());
        m.confirm = None;
        if self.demo {
            if matches!(action, Action::Poll(_)) {
                if m.status.is_null() {
                    m.status = json!({"enabled":false,"activeCluster":cluster,"readOnlyUrl":"http://127.0.0.1:53727/mcp-readonly","fullUrl":"http://127.0.0.1:53727/mcp","calls":[]})
                }
            } else {
                m.error = "Offline demo. MCP settings were not changed.".into();
            }
            return;
        }
        if !self.desk.ready || self.desk.tx.is_none() {
            m.error = "The native MCP service is disconnected.".into();
            return;
        }
        let (method, path, data) = match action {
            Action::Poll(detail) => (
                Method::Post,
                "workspace/mcp",
                json!({"cluster":cluster,"detail":detail,"agents":detail&&m.status["agents"].is_null()}),
            ),
            Action::Manual | Action::Reveal => (Method::Get, "mcp/status", Value::Null),
            Action::Set(key, value) => (Method::Put, "mcp/settings", json!({(key):value})),
            Action::Rotate => (Method::Post, "mcp/token/rotate", json!({})),
        };
        self.operation_id += 1;
        m.pending = Some((self.operation_id, action));
        self.desk.send(Request::Manage(
            self.operation_id,
            method,
            path.into(),
            data,
        ));
    }
    pub fn poll_mcp(&mut self) {
        if self.demo {
            return;
        }
        if !self.desk.ready {
            self.mcp.code = Default::default();
            self.panel.code = Default::default();
            self.mcp.clients = Default::default();
            self.mcp.status = Value::Null;
            self.mcp.pending = None;
            self.mcp.credentials = Value::Null;
            self.mcp.confirm = None;
            self.mcp.reveal = false;
            self.mcp.manual = false;
            self.mcp.last = None;
            if self.mcp.open {
                self.mcp.error = "The native MCP service is disconnected.".into()
            }
            return;
        }
        let m = &self.mcp;
        let interval = if m.open {
            2
        } else if m.status["live"] == true || !running(self).is_empty() {
            4
        } else {
            12
        };
        if m.last.is_none_or(|t| t.elapsed().as_secs() >= interval)
            || (!m.status.is_null()
                && val(&m.status, "activeCluster") != self.desk.current().cluster)
        {
            self.mcp_send(Action::Poll(m.open))
        }
    }
    pub(super) fn open_mcp(&mut self) {
        self.menu = None;
        self.mcp.open = true;
        self.mcp.error.clear();
        self.mcp_send(Action::Poll(true))
    }
    pub fn close_mcp(&mut self) {
        if self.mcp.clients.cancel() || self.mcp.confirm.take().is_some() {
            return;
        }
        let mut status = self.mcp.status.take();
        if let Some(obj) = status.as_object_mut() {
            obj.retain(|k, _| {
                matches!(
                    k.as_str(),
                    "enabled"
                        | "allowWrites"
                        | "allowExec"
                        | "activeCluster"
                        | "activeClients"
                        | "running"
                        | "live"
                )
            })
        }
        let pending = self
            .mcp
            .pending
            .filter(|(_, a)| matches!(a, Action::Set(_, _) | Action::Rotate));
        self.mcp = State {
            status,
            pending,
            ..Default::default()
        };
    }
    pub fn mcp_response(&mut self, id: u64, result: &engine::Response) -> bool {
        if self.client_response(id, result) || self.code_response(id, result) {
            return true;
        }
        let Some((token, action)) = self.mcp.pending else {
            return false;
        };
        if token != id {
            return false;
        }
        let m = &mut self.mcp;
        m.pending = None;
        match result {
            Err(e) => {
                m.error = e.clone();
                if matches!(action, Action::Poll(_)) {
                    m.clients = Default::default();
                    m.status = Value::Null
                }
            }
            Ok(data) => {
                m.error.clear();
                match action {
                    Action::Poll(detail) => {
                        if val(data, "activeCluster") != self.desk.current().cluster
                            || detail != m.open
                        {
                            m.last = None;
                            self.poll_mcp();
                            return true;
                        }
                        let agents = m
                            .status
                            .get_mut("agents")
                            .map(Value::take)
                            .unwrap_or_default();
                        if m.status["readOnlyUrl"] != data["readOnlyUrl"] || data["enabled"] != true
                        {
                            m.clients = Default::default();
                        }
                        m.status = data.clone();
                        if detail && !agents.is_null() && m.status["agents"].is_null() {
                            m.status["agents"] = agents
                        }
                    }
                    Action::Set(_, _) => {
                        m.clients = Default::default();
                        for k in ["enabled", "allowExec", "allowWrites", "tools"] {
                            m.status[k] = data[k].clone()
                        }
                        m.last = None;
                    }
                    Action::Manual | Action::Reveal | Action::Rotate => {
                        if action == Action::Rotate {
                            m.clients = Default::default();
                        }
                        if m.open {
                            m.credentials = json!({"token":data["token"],"setup":data["setup"]});
                            if action == Action::Manual {
                                m.manual = true
                            } else {
                                m.reveal = true
                            }
                        }
                    }
                }
            }
        }
        true
    }
    fn resume_investigation(&mut self) {
        let id = running(self).to_owned();
        if id.is_empty()
            || self.panel.pending.is_some()
            || self.panel.dirty()
            || self.panel.console.is_some()
        {
            return;
        }
        if self.panel.page == Page::Chat && self.panel.focus == id {
            self.panel.history = false;
            return;
        }
        if self.panel.page == Page::Chat && !self.panel.first.text.is_empty() {
            self.notice = Some("Finish the current draft before switching conversations.".into());
            return;
        }
        self.park_topology();
        self.park_comparison();
        let mut panel = actions::Panel::default();
        panel.page = Page::Chat;
        panel.cluster = self.desk.current().cluster.clone();
        panel.focus = id;
        self.panel = panel;
        self.panel_load()
    }
}

pub(super) fn indicator(s: &Workspace, p: P) -> El {
    let v = &s.mcp.status;
    let active = v["enabled"] == true;
    let live = active && v["live"] == true;
    let rights = access(v);
    let mut out = row().center_y().gap(4.);
    let accent = rgb(if p.dark { 0xbf5af2 } else { 0xaf52de });
    if !running(s).is_empty() {
        out = out.child(
            area("investigating", "Investigation running", p)
                .h(20.)
                .px(7.)
                .gap(5.)
                .fill(accent.alpha(0.13))
                .child(dot(6., accent))
                .child(label("Investigating", 11.5, 500., accent))
                .on_press(Workspace::resume_investigation),
        );
    }
    let clients = list(v, "activeClients")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let help = if !rights.is_empty() {
        format!("External MCP clients using the full endpoint can use {rights}. Open MCP settings.")
    } else if live {
        format!(
            "{} is using Kanivet",
            if clients.is_empty() {
                "An agent"
            } else {
                &clients
            }
        )
    } else if active {
        "MCP server on (click for setup)".into()
    } else if v.is_null() {
        "MCP server status unknown".into()
    } else {
        "MCP server off".into()
    };
    let ink = if live {
        accent
    } else if v["enabled"] == false {
        p.dim
    } else {
        p.sub
    };
    let mut button = area("mcp", &help, p)
        .help(help.clone())
        .h(20.)
        .pl(7.)
        .gap(5.)
        .radius(5.)
        .fill(if live { accent.alpha(0.13) } else { CLEAR })
        .child(pic(&i::AI, 13., ink))
        .child(label("External MCP", 11.5, 500., ink));
    if rights.is_empty() {
        button = button.w(117.96094)
    } else {
        button = button.pr(7.).child(label(rights, 11.5, 600., p.orange))
    }
    out.child(
        button
            .child(dot(6., if active { p.green } else { p.dim }))
            .on_press(Workspace::open_mcp),
    )
}

fn button(key: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .center()
        .px(9.)
        .h(25.)
        .fill(p.ctrl)
        .child(label(title, 12., 500., p.fg))
}
fn note(value: impl Into<String>, ink: Color) -> El {
    text(value.into())
        .w_full()
        .wrap()
        .color(ink)
        .font(TextStyle::new(12., 400.).lh(17.))
}
fn heading(title: &str, p: P) -> El {
    label(title, 12., 600., p.sub).h(30.).pt(10.).pl(5.)
}
fn line(title: &str, p: P) -> El {
    row()
        .w_full()
        .h(42.)
        .center_y()
        .gap(10.)
        .px(14.)
        .fill(p.card)
        .child(label(title, 13., 500., p.fg))
}
fn toggle(m: &State, key: &'static str, title: &str, hint: &str, p: P) -> El {
    let enabled = m.status["enabled"] == true;
    let on = m.status[key] == true;
    let disabled = m.status.is_null()
        || (key != "enabled" && !enabled)
        || m.pending
            .is_some_and(|(_, a)| !matches!(a, Action::Poll(_)));
    let trigger = area(format!("mcp-{key}"), title, p)
        .role("switch")
        .size(34., 20.)
        .radius(10.)
        .fill(if on { p.green } else { p.dim.alpha(0.55) })
        .child(dot(16., WHITE).absolute(if on { 16. } else { 2. }, 2.));
    let trigger = if disabled {
        trigger.disabled(true).opacity(0.42)
    } else {
        trigger.on_press(move |s: &mut Workspace| {
            let action = Action::Set(key, !on);
            if !on && matches!(key, "allowExec" | "allowWrites") {
                s.mcp.confirm = Some(action)
            } else {
                s.mcp_send(action)
            }
        })
    };
    let mut out = row()
        .w_full()
        .h(52.)
        .center_y()
        .px(14.)
        .gap(10.)
        .fill(p.card);
    if key == "enabled" {
        out = out.child(dot(7., if on { p.green } else { p.red }))
    }
    let mut caption = col()
        .min_w(0.)
        .grow(1.)
        .gap(3.)
        .child(label(title, 13., 500., p.fg));
    if !hint.is_empty() {
        caption = caption.child(label(hint, 11.5, 400., p.sub))
    }
    out = out.child(caption);
    if key == "enabled" {
        let status = if !on {
            "Off".into()
        } else if m.status["live"] == true {
            format!(
                "Active · {}",
                list(&m.status, "activeClients")
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            "On".into()
        };
        out = out.child(label(status, 12., 400., p.sub).max_w(240.))
    }
    out.child(trigger)
}
fn copy(key: &str, title: &str, value: &str, p: P) -> El {
    let value = value.to_owned();
    tool(key, title, &i::COPY, p)
        .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(value.clone()))
}
pub(super) fn settings(s: &Workspace, p: P, w: f32, h: f32) -> El {
    let mw = (w - 48.).min(760.);
    let mh = (h - 80.).max(260.);
    let m = &s.mcp;
    let header=row().w_full().h(72.).px(18.).center_y().gap(12.).fill(p.win)
        .child(el().size(36.,36.).radius(10.).fill(rgb(0xaf52de)).center().child(pic(&i::AI,19.,WHITE)))
        .child(col().grow(1.).gap(3.)
            .child(label("AI & MCP",16.,600.,p.fg))
            .child(label("Let Claude Code, Codex, Cursor and other agents read your clusters through Kanivet.",12.5,400.,p.sub)))
        .child(tool("mcp-close","Close",&i::X,p).on_press(Workspace::close_mcp));
    let body = if let Some(review) = client_install::review(&m.clients, p) {
        review
    } else if m.code.open() {
        code_view::render(s, p)
    } else if let Some(action) = m.confirm {
        confirm(action, p)
    } else {
        fill()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(details(m, p))
    };
    let frame = col()
        .key("mcp-settings")
        .role("dialog")
        .label("AI & MCP")
        .modal(true, Workspace::close_mcp)
        .size(mw, mh)
        .fill(p.bg)
        .radius(13.)
        .clip_rounded(13.)
        .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
            if e.key == Key::Escape {
                s.close_mcp();
                true
            } else {
                false
            }
        })
        .child(header)
        .child(hline(p))
        .child(body);
    el().absolute(0., 0.)
        .size(w, h)
        .center()
        .fill(Color::BLACK.alpha(0.39))
        .child(frame)
}

fn details(m: &State, p: P) -> El {
    let v = &m.status;
    let mut body = col().w_full().padding(16.).gap(1.);
    if !m.error.is_empty() {
        body = body.child(
            row()
                .w_full()
                .gap(10.)
                .center_y()
                .child(
                    label(&m.error, 12.5, 500., p.red)
                        .grow(1.)
                        .help(m.error.clone()),
                )
                .child(
                    button("mcp-retry", "Try again", p)
                        .on_press(|s: &mut Workspace| s.mcp_send(Action::Poll(true))),
                ),
        );
    }
    if v.is_null() {
        return if m.pending.is_some() {
            body.child(heading("Loading…", p))
        } else {
            body
        };
    }
    body = body
        .child(toggle(m, "enabled", "MCP server", "", p))
        .child(toggle(
            m,
            "allowWrites",
            "Allow write tools",
            "On /mcp only · restart, scale, delete pod, apply, rollback, sync, cordon/drain",
            p,
        ))
        .child(toggle(
            m,
            "allowExec",
            "Allow agents to run commands in pods",
            "Adds exec_pod on /mcp only. Its output is raw and can contain secrets.",
            p,
        ));
    if v["allowExec"] == true {
        body=body.child(note("Agents on /mcp can run commands in any pod you can access when write tools are enabled.",p.orange))
    }
    body = body.child(heading("Endpoints", p));
    for (field, title) in [
        ("readOnlyUrl", "Read-only"),
        ("fullUrl", "Full (read + write)"),
    ] {
        let url = val(v, field);
        if url.is_empty() {
            continue;
        }
        let mut r = line(title, p);
        if field == "readOnlyUrl" {
            r = r.child(label("recommended", 11., 500., p.green))
        }
        body = body.child(
            r.child(space())
                .child(mono(url, 12., 400., p.fg).selectable(true))
                .child(copy(
                    &format!("mcp-copy-{field}"),
                    &format!("Copy {title} endpoint"),
                    url,
                    p,
                )),
        )
    }
    let token = val(&m.credentials, "token");
    let mut row_token = line("Bearer token", p)
        .child(space())
        .child(
            mono(
                if m.reveal {
                    token
                } else {
                    "••••••••••••••••"
                },
                12.,
                400.,
                p.fg,
            )
            .max_w(412.),
        )
        .child(
            button(
                "mcp-show-token",
                if m.reveal { "Hide token" } else { "Show token" },
                p,
            )
            .on_press(|s: &mut Workspace| {
                if s.mcp.reveal {
                    s.mcp.reveal = false;
                    if !s.mcp.manual {
                        s.mcp.credentials = Value::Null
                    }
                } else {
                    s.mcp_send(Action::Reveal)
                }
            }),
        );
    if m.reveal && !token.is_empty() {
        row_token = row_token.child(copy("mcp-copy-token", "Copy token", token, p))
    }
    body=body.child(row_token.child(tool("mcp-rotate","Rotate token",&i::RELOAD,p)
        .on_press(|s:&mut Workspace|s.mcp.confirm=Some(Action::Rotate))))
        .child(note(format!("Loopback only. Tools without a cluster use the one open in Kanivet ({}). This app has a separate MCP token. Check the endpoint port after restarting.",val(v,"activeCluster")),p.sub).pt(7.))
        .child(client_install::section(m,p))
        .child(row().w_full().center_y().h(42.).child(heading("Manual setup",p)).child(space())
            .child(button("mcp-manual",if m.manual{"Hide"}else{"Show"},p)
                .on_press(|s:&mut Workspace| {
                    if s.mcp.manual{
                        s.mcp.manual=false;
                        if !s.mcp.reveal{s.mcp.credentials=Value::Null}
                    }else{s.mcp_send(Action::Manual)}
                })));
    if m.manual {
        let variants = list(&m.credentials, "setup")
            .iter()
            .filter(|r| r["readOnly"] != m.full)
            .collect::<Vec<_>>();
        let mut choices = row().w_full().gap(4.).center_y().h(32.);
        for (index, r) in variants.iter().enumerate() {
            choices = choices.child(
                button(&format!("mcp-recipe-{index}"), val(r, "label"), p)
                    .fill(if m.recipe == index {
                        p.blue.alpha(0.25)
                    } else {
                        p.ctrl
                    })
                    .on_press(move |s: &mut Workspace| s.mcp.recipe = index),
            );
        }
        choices = choices.child(space());
        for (k, name, full) in [("read", "Read-only", false), ("write", "Full", true)] {
            choices = choices.child(
                button(&format!("mcp-setup-{k}"), name, p)
                    .fill(if m.full == full {
                        p.blue.alpha(0.25)
                    } else {
                        p.ctrl
                    })
                    .on_press(move |s: &mut Workspace| s.mcp.full = full),
            )
        }
        body = body.child(choices);
        if let Some(recipe) = variants.get(m.recipe) {
            let text = val(recipe, "snippet");
            let hint = if recipe["kind"] == "command" {
                "Run in a terminal".into()
            } else {
                format!("Add to {}", val(recipe, "where"))
            };
            body = body
                .child(line(&hint, p).child(space()).child(copy(
                    "mcp-copy-recipe",
                    "Copy setup snippet",
                    text,
                    p,
                )))
                .child(
                    note(text, p.fg)
                        .font(TextStyle::new(12., 400.).mono().lh(17.))
                        .selectable(true)
                        .padding(10.)
                        .fill(p.card),
                );
        }
    }
    body = body.child(code_view::section(p));
    body=body.child(heading("Investigations",p))
        .child(note("Ask AI runs a local CLI with external MCP tools off. Its chats are stored separately from other Kanivet installations.",p.sub));
    for agent in list(v, "agents") {
        let available = agent["available"] == true;
        let info = if available {
            val(agent, "path")
        } else {
            val(agent, "install")
        };
        let mut agent_row = line(val(agent, "name"), p)
            .child(dot(6., if available { p.green } else { p.orange }))
            .child(label(val(agent, "version"), 11., 400., p.sub))
            .child(space())
            .child(
                mono(info, 11., 400., p.sub)
                    .max_w(402.)
                    .help(info.to_owned()),
            );
        if !available && !info.is_empty() {
            agent_row = agent_row.child(copy(
                &format!("mcp-install-{}", val(agent, "id")),
                "Copy install command",
                info,
                p,
            ))
        }
        body = body.child(agent_row)
    }
    let calls = list(v, "calls");
    body = body.child(heading(
        &format!("Live agent activity    {} recent calls", calls.len()),
        p,
    ));
    if calls.is_empty() {
        body = body.child(note(
            "No tool calls yet. Connect an agent and ask it about your cluster.",
            p.sub,
        ))
    }
    for c in calls {
        let success = c["ok"] == true;
        let message = if success {
            val(c, "args")
        } else {
            val(c, "error")
        };
        let color = if !success {
            p.red
        } else if c["write"] == true {
            p.orange
        } else {
            p.green
        };
        body = body.child(
            line(val(c, "client"), p)
                .child(dot(7., color))
                .child(mono(val(c, "tool"), 12., 500., p.fg))
                .child(
                    label(message, 11., 400., p.sub)
                        .grow(1.)
                        .min_w(0.)
                        .help(message.to_owned()),
                )
                .child(label(
                    format!("{}ms  ·  ~{} tok", c["durationMs"], c["estTokens"]),
                    11.,
                    400.,
                    p.sub,
                )),
        );
    }
    let tools = list(v, "tools");
    body = body.child(
        row()
            .w_full()
            .h(40.)
            .center_y()
            .child(heading(&format!("Tools ({})", tools.len()), p))
            .child(space())
            .child(
                button("mcp-tools", if m.tools { "Hide" } else { "Show" }, p)
                    .on_press(|s: &mut Workspace| s.mcp.tools = !s.mcp.tools),
            ),
    );
    if m.tools {
        for tool in tools {
            let mut r = line(val(tool, "name"), p).child(
                label(val(tool, "description"), 11., 400., p.sub)
                    .min_w(0.)
                    .grow(1.)
                    .help(val(tool, "description").to_owned()),
            );
            if tool["destructive"] == true {
                r = r.child(label("destructive", 11., 500., p.red))
            } else if tool["write"] == true {
                r = r.child(label("write", 11., 500., p.orange))
            }
            body = body.child(r)
        }
    }
    body
}

fn confirm(action: Action, p: P) -> El {
    let (title, details, verb) = match action {
        Action::Rotate => (
            "Rotate the MCP token?",
            "Agents configured with the old token stop working until you update them.",
            "Rotate token",
        ),
        Action::Set("allowExec", true) => (
            "Let agents run commands inside containers?",
            "Commands run with your cluster credentials. Raw output may include secrets and goes directly to the agent.",
            "Allow commands",
        ),
        _ => (
            "Allow write tools?",
            "Agents with your bearer token can use the full endpoint to change cluster resources. Only continue if you trust every configured client.",
            "Allow writes",
        ),
    };
    fill().center().child(
        col()
            .w(420.)
            .gap(14.)
            .padding(22.)
            .radius(12.)
            .fill(p.card)
            .child(label(title, 15., 600., p.fg))
            .child(note(details, p.sub))
            .child(
                row()
                    .w_full()
                    .gap(8.)
                    .child(space())
                    .child(
                        button("mcp-cancel", "Cancel", p)
                            .on_press(|s: &mut Workspace| s.mcp.confirm = None),
                    )
                    .child(
                        button("mcp-confirm", verb, p)
                            .fill(p.red.alpha(0.35))
                            .on_press(move |s: &mut Workspace| s.mcp_send(action)),
                    ),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    #[test]
    fn external_mcp_opens_settings_and_preserves_chat_privacy() {
        let mut rt = setup("detail");
        click(&mut rt, "mcp");
        assert!(rt.state.mcp.open);
        assert!(rt.find("mcp-settings").is_some());
        assert_eq!(rt.state.panel.page, Page::Closed);
        click(&mut rt, "mcp-enabled");
        assert_eq!(rt.state.mcp.status["enabled"], false);
        assert!(rt.state.mcp.error.contains("Offline demo"));
        rt.update(|s, _| {
            s.mcp.status["enabled"] = json!(true);
            s.mcp.credentials = json!({"token":"synthetic"});
        });
        settle(&mut rt);
        click(&mut rt, "mcp-allowExec");
        assert!(rt.find("mcp-confirm").is_some());
        click(&mut rt, "mcp-cancel");
        assert!(rt.state.mcp.confirm.is_none());
        click(&mut rt, "mcp-close");
        assert!(!rt.state.mcp.open);
        assert!(rt.state.mcp.credentials.is_null());
        click(&mut rt, "ask");
        assert_eq!(rt.state.panel.page, Page::Chat);
    }
    #[test]
    fn external_mcp_access_and_running_chat_stay_in_scope() {
        let mut rt = setup("detail");
        let cluster = rt.state.desk.current().cluster.to_owned();
        let data = json!({"activeCluster":cluster,"running":"fixture","enabled":true,"allowExec":true,"allowWrites":true,"live":true,"activeClients":["demo"]});
        assert_eq!(access(&data), "writes + pod exec");
        assert_eq!(access(&json!({"enabled":false,"allowExec":true})), "");
        rt.update(move |s, _| {
            s.mcp.status = data;
            s.mcp.status["activeCluster"] = json!("another");
            assert!(running(s).is_empty());
            s.mcp.status["activeCluster"] = json!(cluster);
        });
        settle(&mut rt);
        click(&mut rt, "investigating");
        assert_eq!(rt.state.panel.page, Page::Chat);
        assert_eq!(rt.state.panel.focus, "fixture");
    }
    #[test]
    fn external_mcp_rejects_stale_details_and_late_secrets() {
        let mut rt = setup("pods");
        let (tx, rx) = std::sync::mpsc::channel();
        rt.update(move |s, _| {
            s.demo = false;
            s.desk.ready = true;
            s.desk.tx = Some(tx);
            s.poll_mcp();
        });
        let Some(Request::Manage(id, Method::Post, path, request)) = rx.try_iter().next() else {
            panic!("expected a status request")
        };
        assert_eq!(path, "workspace/mcp");
        assert_eq!(request["detail"], false);
        assert_eq!(request["agents"], false);
        rt.update(move |s, _| {
            s.open_mcp();
            assert!(s.mcp_response(
                id,
                &Ok(json!({"activeCluster":request["cluster"],"running":"old"}))
            ));
            assert_ne!(s.mcp.status["running"], "old");
        });
        let Some(Request::Manage(id, Method::Post, _, request)) = rx.try_iter().next() else {
            panic!("expected a detail request")
        };
        assert_eq!(request["detail"], true);
        rt.update(move |s, _| {
            assert!(s.mcp_response(
                id,
                &Ok(json!({"activeCluster":request["cluster"],"enabled":true}))
            ));
            s.mcp_send(Action::Reveal);
            s.close_mcp();
        });
        let Some(Request::Manage(id, Method::Get, path, _)) = rx.try_iter().next() else {
            panic!("expected explicit reveal")
        };
        assert_eq!(path, "mcp/status");
        rt.update(move |s, _| {
            assert!(!s.mcp_response(id, &Ok(json!({"token":"synthetic"}))));
            assert!(s.mcp.credentials.is_null());
            s.desk.tx = None;
        });
    }
}
