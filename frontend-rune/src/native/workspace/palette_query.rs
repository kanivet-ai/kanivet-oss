//! Classify text locally. A reach query prepares a draft path only after activation.
use super::*;
use inventory::{list, val};
use serde_json::{Value, json};
use std::sync::LazyLock;

pub(super) fn ask_position(raw: &str, items: &[Command]) -> Option<usize> {
    let s = raw.trim();
    if s.chars().count() < 2 || s.starts_with(['>', '/', ':']) {
        return None;
    }
    let lower = s.to_lowercase().replace('?', " ");
    let words = lower.split_whitespace().collect::<Vec<_>>();
    if words.len() < 2 && s.contains([':', '=', '/']) {
        return None;
    }
    let lead = match words.as_slice() {
        ["show" | "tell", "me", ..] => 2,
        [
            "why" | "what" | "what's" | "whats" | "how" | "is" | "are" | "can" | "could" | "does"
            | "do" | "did" | "which" | "where" | "when" | "who" | "should" | "explain" | "find"
            | "help" | "diagnose" | "investigate" | "summarize" | "summarise" | "compare",
            ..,
        ] => 1,
        _ => 0,
    };
    let plain = words
        .iter()
        .filter(|w| {
            w.bytes().all(|c| c.is_ascii_lowercase() || c == b'\'')
                && !matches!(
                    **w,
                    "po" | "deploy"
                        | "deploys"
                        | "svc"
                        | "no"
                        | "ns"
                        | "rs"
                        | "sts"
                        | "ds"
                        | "cj"
                        | "ing"
                        | "cm"
                        | "pvc"
                        | "pvcs"
                        | "pv"
                        | "pvs"
                        | "sa"
                        | "hpa"
                        | "hpas"
                        | "ev"
                        | "crd"
                        | "crds"
                )
                && !KINDS
                    .iter()
                    .any(|k| k.1 == **w || k.3.eq_ignore_ascii_case(w))
        })
        .count();
    if words.len() > 2
        && ((lead > 0 && words.len() >= lead + 2)
            || s.contains('?')
            || words.len() >= 4 && plain >= 3)
    {
        return Some(
            if items
                .iter()
                .any(|r| matches!(r.dest, Destination::Reach(_)))
            {
                items.len()
            } else {
                0
            },
        );
    }
    if s.contains('?') || lead > 0 && words.len() > lead {
        return Some(items.first().map_or(0, |first| {
            items.iter().take_while(|r| r.group == first.group).count()
        }));
    }
    None
}

// Mirror the inspector suggestion in currentContext.askContext. Only the
// visible, validated identity can be attached. A draft never carries a manifest.
pub(super) fn refers_to(query: &str, resource: &inspection::Link) -> bool {
    let q = query.to_lowercase();
    let name = resource.name.to_lowercase();
    if !name.is_empty() && q.contains(&name) {
        return true;
    }
    let kind = resource.kind.to_lowercase();
    let short = match kind.as_str() {
        "deployment" => "deploy",
        "service" => "svc",
        "statefulset" => "sts",
        "daemonset" => "ds",
        "configmap" => "cm",
        _ => "",
    };
    let words = q
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '.' | '\''))
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    words.iter().enumerate().any(|(i, &word)| {
        if matches!(word, "it" | "its" | "it's")
            || word.len() >= 6
                && word
                    .bytes()
                    .any(|b| b.is_ascii_digit() || matches!(b, b'-' | b'.'))
                && name.starts_with(word)
        {
            return true;
        }
        let noun = matches!(word, "resource" | "one" | "workload")
            || word == kind
            || word.strip_suffix('s') == Some(kind.as_str())
            || word == short;
        noun && (i > 0 && matches!(words[i - 1], "this" | "that")
            || i > 1 && words[i - 2] == "the" && matches!(words[i - 1], "selected" | "open"))
    })
}

#[derive(Clone, PartialEq)]
pub(crate) struct Reach {
    source: Value,
    destination: Value,
    port: Option<u16>,
    prefer: String,
}
impl Reach {
    pub(super) fn title(&self) -> String {
        let port = self.port.map_or(String::new(), |n| format!(":{n}"));
        format!(
            "Can {} reach {}{port}?",
            val(&self.source, "name"),
            val(&self.destination, "name")
        )
    }
    pub(super) fn open(&self, s: &mut Workspace) {
        let mut path = self.clone();
        path.prefer = s.desk.current().ns.clone();
        s.open_panel(Page::Network);
        if s.panel.page != Page::Network {
            return;
        }
        let n = &mut s.panel.network;
        if n.targets.is_null() {
            n.reach = Some(path)
        } else {
            path.apply(n)
        }
    }
    pub(crate) fn apply(&self, n: &mut actions::network::State) {
        let pick = |ep: &Value, source: bool| {
            if ep["kind"] == "IP" {
                return json!({"kind":"IP","ip":ep["name"]});
            }
            let kinds = if source {
                &[
                    "Deployment",
                    "StatefulSet",
                    "DaemonSet",
                    "Job",
                    "ReplicaSet",
                    "Pod",
                ][..]
            } else {
                &[
                    "Service",
                    "Deployment",
                    "StatefulSet",
                    "DaemonSet",
                    "Pod",
                    "Job",
                    "ReplicaSet",
                ][..]
            };
            list(&n.targets, "targets")
                .iter()
                .map(|t| &t["ref"])
                .filter(|r| {
                    r["name"] == ep["name"]
                        && (!source || r["kind"] != "Service")
                        && (val(ep, "kind").is_empty() || r["kind"] == ep["kind"])
                        && (val(ep, "namespace").is_empty() || r["namespace"] == ep["namespace"])
                })
                .min_by_key(|r| {
                    (
                        r["namespace"] != self.prefer,
                        kinds
                            .iter()
                            .position(|k| *k == val(r, "kind"))
                            .unwrap_or(99),
                    )
                })
                .cloned()
                .unwrap_or_default()
        };
        let source = pick(&self.source, true);
        let dest = pick(&self.destination, false);
        n.source = source;
        n.dest = dest;
        n.port = TextEdit::new(self.port.map_or(String::new(), |port| port.to_string()));
    }
}
fn kind(alias: &str) -> Option<&'static str> {
    match alias.to_ascii_lowercase().as_str() {
        "pod" | "pods" | "po" => Some("Pod"),
        "deploy" | "deployment" | "deployments" => Some("Deployment"),
        "sts" | "statefulset" | "statefulsets" => Some("StatefulSet"),
        "ds" | "daemonset" | "daemonsets" => Some("DaemonSet"),
        "rs" | "replicaset" | "replicasets" => Some("ReplicaSet"),
        "job" | "jobs" => Some("Job"),
        "svc" | "service" | "services" => Some("Service"),
        "ip" => Some("IP"),
        _ => None,
    }
}
fn endpoint(raw: &str) -> Option<(Value, Option<u16>)> {
    let clean = raw.trim_end_matches(['?', ',', '.']);
    let (ep, port) = match clean.rsplit_once(':') {
        Some((host, port)) if clean.parse::<std::net::IpAddr>().is_err() => {
            (host, Some(port.parse::<u16>().ok().filter(|n| *n != 0)?))
        }
        _ => (clean, None),
    };
    if ep.parse::<std::net::IpAddr>().is_ok() {
        return Some((json!({"kind":"IP","name":ep}), port));
    }
    let pieces = ep.split('/').filter(|s| !s.is_empty()).collect::<Vec<_>>();
    let (k, ns, name) = match pieces.as_slice() {
        [k, ns, name] => (kind(k)?, *ns, *name),
        [k, name] if kind(k).is_some() => (kind(k)?, "", *name),
        [ns, name] => ("", *ns, *name),
        [name] => {
            let dns = name
                .strip_suffix(".svc.cluster.local")
                .or_else(|| name.strip_suffix(".svc"))
                .unwrap_or(name);
            if let Some((name, ns)) = dns.split_once('.')
                && !ns.contains('.')
            {
                ("Service", ns, name)
            } else {
                ("", "", *name)
            }
        }
        _ => return None,
    };
    if k == "IP" && name.parse::<std::net::IpAddr>().is_err() {
        return None;
    }
    Some((json!({"kind":k,"namespace":ns,"name":name}), port))
}
pub(super) fn reach(q: &str) -> Option<Reach> {
    static PATTERN: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)^can\s+(\S+)\s+(?:reach|talk to|connect to|access)\s+(\S+)(?:\s+(?:on\s+)?(?:port\s+)?(\d{1,5}))?\s*\??$").unwrap()
    });
    let q = q.trim().trim_start_matches('>').trim_start();
    if !q.get(..3).is_some_and(|c| c.eq_ignore_ascii_case("can")) {
        return None;
    }
    let captures = PATTERN.captures(q)?;
    let (source, _) = endpoint(&captures[1])?;
    let (destination, inferred) = endpoint(&captures[2])?;
    let port = if let Some(value) = captures.get(3) {
        Some(value.as_str().parse::<u16>().ok().filter(|n| *n != 0)?)
    } else {
        inferred
    };
    Some(Reach {
        source,
        destination,
        port,
        prefer: String::new(),
    })
}
