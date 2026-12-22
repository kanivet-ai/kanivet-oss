//! The sheet shares an Ask session. Park only completed conversations, in memory.
use super::*;
use inspection::Link;
use serde_json::json;

pub(in crate::view::panels) fn available(f: &Panel) -> bool {
    let c = &f.data["chat"];
    f.page == Chat
        && !f.focus.is_empty()
        && c["id"] == f.focus
        && !f.cluster.is_empty()
        && c["cluster"] == f.cluster
        && c["mode"] == "ask"
        && c["noMcp"] == true
        && !f.history
        && f.fix_mode.is_none()
        && list(c, "messages").iter().any(|m| m["role"] == "user")
}

pub(super) fn open(s: &mut Workspace) {
    if available(&s.panel) && s.panel.cluster == s.desk.current().cluster {
        s.panel.diagnosis = true;
    }
}

fn current(c: &Value) -> Option<(usize, &Value, Option<&Value>)> {
    let messages = list(c, "messages");
    let i = messages.iter().rposition(|m| m["role"] == "user")?;
    Some((
        i,
        &messages[i],
        messages.get(i + 1).filter(|m| m["role"] == "assistant"),
    ))
}

fn ready(s: &Workspace) -> bool {
    let f = &s.panel;
    let c = &f.data["chat"];
    f.diagnosis
        && available(f)
        && f.cluster == s.desk.current().cluster
        && f.pending.is_none()
        && c["running"] != true
        && current(c)
            .and_then(|x| x.2)
            .is_some_and(|m| m["status"] != "running")
        && s.grid.diagnosis.is_none()
}
fn park(s: &mut Workspace) {
    s.grid.diagnosis = Some(Box::new(std::mem::take(&mut s.panel)));
}

pub(super) fn resume(s: &mut Workspace) -> bool {
    if !matches!(s.panel.page, Closed | Topology)
        && !(s.panel.page == Chat && s.panel.diagnosis_fix && s.panel.pending.is_none())
    {
        return false;
    }
    if !s
        .grid
        .diagnosis
        .as_ref()
        .is_some_and(|f| f.cluster == s.desk.current().cluster && available(f))
    {
        return false;
    }
    s.park_topology();
    s.panel = *s.grid.diagnosis.take().unwrap();
    true
}

pub(in crate::view::panels) fn resume_button(s: &Workspace, p: P, w: f32, h: f32) -> Option<El> {
    let f = s.grid.diagnosis.as_ref()?;
    if !matches!(s.panel.page, Closed | Topology)
        || s.menu.is_some()
        || s.commands.is_some()
        || s.shortcuts_open
        || s.desk.picker.is_some()
        || s.notice.is_some()
        || f.cluster != s.desk.current().cluster
    {
        return None;
    }
    Some(
        row()
            .absolute((w - 178.) / 2., h - 52.)
            .size(178., 37.)
            .padding(4.)
            .radius(9.)
            .fill(p.card)
            .child(
                button("diagnosis-return", "Back to diagnosis", p)
                    .grow(1.)
                    .on_press(|s: &mut Workspace| {
                        resume(s);
                    }),
            )
            .child(
                tool(
                    "diagnosis-discard",
                    "Dismiss and discard follow-up draft",
                    &i::X,
                    p,
                )
                .on_press(|s: &mut Workspace| {
                    s.grid.diagnosis = None;
                }),
            ),
    )
}

pub(super) fn open_resource(s: &mut Workspace, target: Link) {
    if ready(s) && target.valid() {
        park(s);
        s.follow_link(target, false);
    }
}

fn log_kind(l: &Link) -> Option<Kind> {
    KINDS
        .iter()
        .copied()
        .find(|k| k.3 == l.kind && k.api_version() == l.api && Desk::log_resource(*k).is_some())
}

impl Workspace {
    pub(crate) fn diagnosis_log_result(&mut self, l: Link, res: engine::Response) {
        if !ready(self) {
            return;
        }
        let Some(k) = log_kind(&l) else {
            return;
        };
        let v = match res {
            Ok(v) if l.identifies(&v) => v,
            Ok(_) => {
                self.panel.error = "Resource changed or was replaced. Open the link again.".into();
                return;
            }
            Err(err) => {
                self.panel.error = err;
                return;
            }
        };
        let item = Item::from(&v["metadata"], k);
        park(self);
        self.stream_item(k, item);
    }
}

#[path = "diagnosis_view.rs"]
mod presentation;
pub(in crate::view::panels) use presentation::render;

pub(super) fn link(v: &Value, cluster: &str) -> Option<Link> {
    if !v.is_object()
        || !matches!(v.get("cluster"), None | Some(Value::Null))
            && v["cluster"] != ""
            && v["cluster"] != cluster
        || ["kind", "name", "uid", "namespace", "apiVersion"]
            .iter()
            .any(|key| {
                v.get(key)
                    .is_some_and(|field| !field.is_null() && !field.is_string())
            })
    {
        return None;
    }
    let link = actions::health_state::resource_link(v)?;
    if link.namespace.is_empty()
        && !matches!(
            link.kind.as_str(),
            "Node" | "Namespace" | "ClusterRole" | "ClusterRoleBinding"
        )
    {
        return None;
    }
    Some(link)
}

fn args(e: &Value) -> Value {
    if e["input"].is_object() {
        e["input"].clone()
    } else {
        serde_json::from_str(val(e, "input")).unwrap_or_default()
    }
}

fn references(m: &Value, cluster: &str) -> Vec<Value> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    let mut add = |r: Value| {
        if out.len() >= 8 {
            return;
        }
        if let Some(l) = link(&r, cluster)
            && seen.insert((l.kind, l.namespace, l.name))
        {
            // Project the allowlisted identity only. Tool arguments and extra fields
            // must not be forwarded to the renderer or the follow-up draft.
            out.push(
                json!({"kind":r["kind"],"apiVersion":l.api,"namespace":r["namespace"],
                "name":r["name"],"uid":l.uid,"cluster":cluster}),
            );
        }
    };
    for e in list(m, "events").iter().filter(|e| e["type"] == "tool") {
        let mut a = args(e);
        if let Some(mut kind) = a["kind"].as_str().map(str::to_owned) {
            if let Some(head) = kind.get_mut(0..1) {
                head.make_ascii_uppercase();
            }
            a["kind"] = json!(kind);
            add(a);
        }
    }
    let answer = inline::display(&evidence::clean(m));
    for code in answer.split('\x60').skip(1).step_by(2) {
        let v: Vec<_> = code.split('/').collect();
        match v.as_slice() {
            [kind, ns, name] => add(json!({"kind":kind,"namespace":ns,"name":name})),
            [kind, name] => add(json!({"kind":kind,"name":name})),
            _ => {}
        }
    }
    let report = &m["findings"];
    for r in list(report, "resources").iter().chain(
        list(report, "findings")
            .iter()
            .flat_map(|x| list(x, "resources")),
    ) {
        add(r.clone())
    }
    out
}

fn primary_ref(c: &Value, m: &Value, refs: &[Value]) -> Option<Link> {
    let r = list(&m["findings"], "resources")
        .first()
        .or_else(|| {
            list(&c["messages"][0], "context")
                .iter()
                .find(|r| r["type"] == "resource" && !val(r, "name").is_empty())
        })
        .or_else(|| refs.first())?;
    link(r, val(c, "cluster"))
}

fn open_logs(s: &mut Workspace, l: Link) {
    let Some(k) = log_kind(&l) else {
        return;
    };
    if s.demo {
        let mut list = s.desk.secondary(0, k);
        list.tx = None;
        list.watch();
        fixture::populate_list(&mut list);
        let key = format!("{}/{}", l.namespace, l.name);
        if let Some(item) = list
            .inventory
            .rows
            .get(&key)
            .filter(|i| l.uid.is_empty() || i.uid == l.uid)
        {
            park(s);
            s.stream_item(k, item.clone());
        } else {
            s.panel.error = "This resource has no logs in the offline demo.".into();
        }
    } else {
        let path = l.path(&s.panel.cluster);
        s.dispatch(actions::Stage::Read, path, None);
        if s.panel.pending.is_some() {
            s.panel.diagnosis_log = Some(l);
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Logs,
    Topology,
    Fix,
}
fn handoff(s: &mut Workspace, action: Action) {
    if !ready(s) {
        return;
    }
    let c = &s.panel.data["chat"];
    let Some((_, _, Some(m))) = current(c) else {
        return;
    };
    let Some(l) = primary_ref(c, m, &references(m, &s.panel.cluster)) else {
        return;
    };
    let target = json!({"name":l.name,"kind":l.kind,"namespace":l.namespace,"apiVersion":l.api});
    match action {
        Action::Logs => open_logs(s, l),
        Action::Topology => {
            park(s);
            s.grid.topology = None;
            let f = &mut s.panel;
            f.page = Topology;
            f.cluster = s.desk.current().cluster.clone();
            f.target = target;
            f.graph.pane = s.grid.focus;
            f.namespace = l.namespace;
            f.focus = format!("{}/{}/{}", l.kind, f.namespace, l.name);
            f.zoom = 1.;
            s.panel_load();
        }
        Action::Fix => {
            let report = &m["findings"];
            let mut description = [val(report, "summary"), val(report, "rootCause")]
                .into_iter()
                .chain(list(report, "nextSteps").iter().filter_map(Value::as_str))
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            if description.is_empty() {
                description = evidence::clean(m);
            }
            let mut f = Panel::default();
            f.page = Chat;
            f.cluster = s.panel.cluster.clone();
            f.target = target;
            f.agent = s.panel.agent.clone();
            f.data = json!({"agents":s.panel.data["agents"],"chats":s.panel.data["chats"]});
            f.fix_mode = Some(actions::FixMode::Code);
            f.diagnosis_fix = true;
            f.first = TextEdit::new(format!(
                "Fix the problem diagnosed on {}.\n\nDiagnosis\n{}",
                f.chat_resource(),
                inline::display(&description)
                    .chars()
                    .take(3000)
                    .collect::<String>()
            ));
            park(s);
            s.panel = f;
        }
    }
}
#[cfg(test)]
#[path = "diagnosis_tests.rs"]
mod tests;
