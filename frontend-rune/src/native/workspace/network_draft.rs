//! Seed an editable draft with independently removable path evidence.
//! Opening or reviewing this form never starts a chat turn.
use super::*;

fn reference(r: &Value) -> String {
    let name = val(r, "name");
    match val(r, "namespace") {
        "" => name.into(),
        ns => format!("{ns}/{name}"),
    }
}

fn endpoint(r: &Value) -> String {
    let ip = val(r, "ip");
    if !ip.is_empty() {
        return ip.into();
    }
    format!("{} {}", val(r, "kind"), reference(r))
}

fn evidence(v: &Value) -> String {
    let port = if num(v, "port") > 0 {
        format!("/{}", num(v, "port"))
    } else {
        " any port".into()
    };
    let mut lines = vec![format!(
        "Verdict: {} ({}{port}); {}",
        val(v, "verdict"),
        val(v, "protocol"),
        val(v, "summary")
    )];
    if let Some(enforcer) = v["enforcer"].as_str().filter(|s| !s.is_empty()) {
        lines.push(format!("Enforced by {enforcer}"));
    }
    for hop in list(v, "hops") {
        let mut line = format!(
            "- {} [{}]: {}",
            val(hop, "title"),
            val(hop, "status"),
            val(hop, "detail")
        );
        let reasons = list(hop, "reasons")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        if !reasons.is_empty() {
            line.push_str(" — ");
            line.push_str(&reasons.join("; "));
        }
        let policies = list(hop, "policies")
            .iter()
            .map(reference)
            .collect::<Vec<_>>();
        if !policies.is_empty() {
            line.push_str(" policies: ");
            line.push_str(&policies.join(", "));
        }
        lines.push(line);
    }
    lines.extend(
        list(v, "warnings")
            .iter()
            .filter_map(Value::as_str)
            .map(|w| format!("Warning: {w}")),
    );
    lines.join("\n")
}

pub(super) fn open(s: &mut Workspace, policy: bool) {
    let f = &s.panel;
    let n = &f.network;
    if f.page != Network
        || n.tab != Tab::Path
        || f.pending.is_some()
        || n.review.is_some()
        || f.cluster != s.desk.current().cluster
        || n.result.is_null()
        || n.source.is_null()
        || n.dest.is_null()
    {
        return;
    }
    let from = endpoint(&n.source);
    let to = endpoint(&n.dest);
    let verdict = val(&n.result, "verdict");
    if policy && verdict == "allowed" {
        return;
    }
    let question = if policy {
        format!(
            "Write the least-privilege NetworkPolicy that allows {from} to reach {to} (and nothing more), consistent with the policies already in the namespace."
        )
    } else {
        format!(
            "Explain why traffic from {from} to {to} is {verdict}: which policies decide it and what would change it."
        )
    };
    let chip = serde_json::json!({"type":"text","cluster":f.cluster,
        "label":format!("Path check: {from} → {to}"),"text":evidence(&n.result)});
    if s.network_locked() {
        return;
    }
    // A standalone Network preview has no grid slot. Keep it as a non-interactive
    // backdrop while Ask owns focus. A promoted page uses the normal parked tab.
    let resume = n.pane;
    let origin = resume
        .is_none()
        .then(|| Box::new(std::mem::take(&mut s.panel)));
    s.open_target(Chat, Value::Null);
    if s.panel.page == Chat && chip["cluster"] == s.panel.cluster && s.panel.focus.is_empty() {
        s.panel.network_origin = origin;
        s.panel.network_resume = resume;
        s.panel.first = TextEdit::new(question);
        s.panel.network_attachment = chip;
    } else if let Some(saved) = origin {
        s.panel = *saved;
    }
}
