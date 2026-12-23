//! Read-only Ask proposals. Only the original question can enter the existing
//! composer. Stored patch data and review results never enter the send path.
use super::*;
use regex::Regex;
use rune_kit::diff::{DiffMode, DiffState, FileDiff};
use std::{collections::BTreeMap, rc::Rc, sync::LazyLock};

// Shared with inline replies, summaries and diff lines.
static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:\bbearer\s+\S+|(?:password|passwd|authorization|client[_-]?secret|secret[_-]?key|token|api[_-]?key)["']?\s*[:=]\s*.+|(?:sk-|ghp_|github_pat_)[a-z0-9_-]{16,})"#).unwrap()
});
static PRIVATE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)-----BEGIN [^-]*PRIVATE KEY-----.*?(?:-----END [^-]*PRIVATE KEY-----|\z)|<(?:think|thinking|analysis)>.*?(?:</(?:think|thinking|analysis)>|\z)").unwrap()
});

static SECRET_MANIFEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?im)(?:^|[\s,{])["']?kind["']?\s*:\s*["']?secret\b"#).unwrap());

pub fn display(value: &str) -> String {
    if SECRET_MANIFEST.is_match(value) {
        return "Secret manifest withheld.".into();
    }
    let v = PRIVATE_BLOCK.replace_all(value, "[withheld]");
    CREDENTIAL.replace_all(&v, "[redacted]").into_owned()
}

const INSTRUCTION: &str = "Propose the change for the live cluster as a kanivet-patch block so I can review a dry-run diff and approve it.";

#[derive(Clone)]
pub struct Draft {
    pub cluster: String,
    pub target: Value,
    pub seed: String,
    pub detached: bool,
}
impl Draft {
    pub fn from_seed(f: &Panel) -> Self {
        Self {
            cluster: f.cluster.clone(),
            target: f.target.clone(),
            seed: f.first.text.to_string(),
            detached: false,
        }
    }
    pub fn question(&self) -> String {
        format!("{}\n\n{INSTRUCTION}", self.seed)
    }
    pub fn same_target(&self, s: &Workspace) -> bool {
        let f = &s.panel;
        f.page == Chat
            && !f.history
            && f.focus.is_empty()
            && !self.cluster.is_empty()
            && f.cluster == self.cluster
            && s.desk.current().cluster == self.cluster
            && if self.detached {
                f.target.is_null()
            } else {
                f.target == self.target
            }
            && !val(&self.target, "kind").is_empty()
            && !val(&self.target, "name").is_empty()
            && !replaced(s, &self.target, "uid", "resourceVersion")
    }
}

// Compare only against an already loaded object of the same kind and scope.
// Absence of a row is never evidence that a patch is safe to apply.
fn replaced(s: &Workspace, target: &Value, uid: &str, version: &str) -> bool {
    let d = s.inspected();
    let tab = d.current();
    if tab.cluster != s.panel.cluster
        || tab.kind.3 != val(target, "kind")
        || (!val(target, "apiVersion").is_empty()
            && tab.kind.api_version() != val(target, "apiVersion"))
    {
        return false;
    }
    let key = format!("{}/{}", val(target, "namespace"), val(target, "name"));
    let id = val(target, uid);
    let rv = val(target, version);
    let replaced_row = d.inventory.rows.get(&key).is_some_and(|row| {
        !id.is_empty() && row.uid != id
            || !rv.is_empty() && row.rv != rv && target["status"] != "applied"
    });
    replaced_row
        || d.lost_selection
            .as_ref()
            .is_some_and(|(k, previous)| k == &key && !id.is_empty() && previous == id)
}

pub fn draft_error(s: &Workspace) -> Option<&'static str> {
    let draft = s.panel.proposal_draft.as_ref()?;
    let text = s.panel.first.text.trim();
    if !draft.same_target(s) {
        Some("The target has changed. Reopen the fix from the resource.")
    } else if text.is_empty() {
        Some("Enter a question.")
    } else if text.len() > 32768 {
        Some("Shorten the question to 32 KiB or less.")
    } else {
        None
    }
}

type Position = (usize, usize);

#[derive(Default)]
pub struct Cards {
    by_position: BTreeMap<Position, Card>,
    // A deferred Rune event may outlive the card that supplied its handlers.
    empty: DiffState,
}
pub struct Card {
    pub token: Rc<()>,
    message_id: String,
    chat_id: String,
    cluster: String,
    agent: String,
    proposal: Value,
    pub expanded: bool,
    pub show_patch: bool,
    diff: Option<DiffState>,
}

fn in_scope(f: &Panel, pos: Position) -> bool {
    let chat = &f.data["chat"];
    let msg = &chat["messages"][pos.0];
    let proposal = &msg["proposals"][pos.1];
    !f.focus.is_empty()
        && f.focus == val(chat, "id")
        && !f.cluster.is_empty()
        && chat["cluster"] == f.cluster
        && chat["mode"] == "ask"
        && chat["noMcp"] == true
        && msg["role"] == "assistant"
        && msg["status"] == "done"
        && !val(msg, "id").is_empty()
        && !val(proposal, "id").is_empty()
        && !val(proposal, "name").is_empty()
        && !val(proposal, "kind").is_empty()
        && ["cluster", "reviewedCluster"].into_iter().all(|field| {
            proposal[field].is_null() || proposal[field] == "" || proposal[field] == f.cluster
        })
}

pub fn secret(v: &Value) -> bool {
    matches!(
        val(v, "kind").trim().to_ascii_lowercase().as_str(),
        "secret" | "secrets" | "secretlist"
    )
}

fn has_identity(v: &Value) -> bool {
    ["reviewedCluster", "reviewedUid", "reviewedVersion"]
        .iter()
        .all(|field| !val(v, field).trim().is_empty())
}

fn reviewed(v: &Value) -> bool {
    matches!(
        val(v, "status"),
        "dry-run-ok" | "applied" | "apply-failed" | "rejected"
    ) && has_identity(v)
        && v["before"].is_string()
        && !val(v, "after").is_empty()
}

impl Card {
    fn new(f: &Panel, pos: Position) -> Self {
        let chat = &f.data["chat"];
        let msg = &chat["messages"][pos.0];
        let v = &msg["proposals"][pos.1];
        let diff = (reviewed(v) && !secret(v)).then(|| {
            let mut view = DiffState::new(vec![FileDiff::from_texts(
                "proposal.yaml",
                &display(val(v, "before")),
                &display(val(v, "after")),
            )]);
            view.set_mode(DiffMode::Unified);
            view
        });
        Self {
            token: Rc::new(()),
            message_id: val(msg, "id").to_owned(),
            chat_id: f.focus.clone(),
            cluster: f.cluster.clone(),
            agent: val(chat, "agentId").to_owned(),
            proposal: v.clone(),
            expanded: false,
            show_patch: false,
            diff,
        }
    }
    fn matches(&self, f: &Panel, pos: Position) -> bool {
        let chat = &f.data["chat"];
        let msg = &chat["messages"][pos.0];
        self.chat_id == f.focus
            && self.cluster == f.cluster
            && self.agent == val(chat, "agentId")
            && self.message_id == val(msg, "id")
            && self.proposal == msg["proposals"][pos.1]
    }
    pub fn has_diff(&self) -> bool {
        self.diff.is_some()
    }
    pub fn identity_error(&self, s: &Workspace) -> Option<&'static str> {
        let v = &self.proposal;
        if matches!(val(v, "status"), "dry-run-ok" | "applied" | "apply-failed") && !has_identity(v)
        {
            Some("The reviewed cluster, UID or version is missing.")
        } else if replaced(s, v, "reviewedUid", "reviewedVersion") {
            Some("The loaded object has changed since review.")
        } else {
            None
        }
    }
}

impl Panel {
    // Reconcile an entire reply at once. Polling a different message should
    // neither collapse existing cards nor re-run a potentially large diff.
    pub fn sync_proposals(&mut self) {
        let mut old = std::mem::take(&mut self.proposals.by_position);
        for (i, m) in list(&self.data["chat"], "messages").iter().enumerate() {
            for j in 0..list(m, "proposals").len() {
                let pos = (i, j);
                if in_scope(self, pos) {
                    let card = old
                        .remove(&pos)
                        .filter(|c| c.matches(self, pos))
                        .unwrap_or_else(|| Card::new(self, pos));
                    self.proposals.by_position.insert(pos, card);
                }
            }
        }
    }
}

pub fn card(s: &Workspace, pos: Position) -> Option<&Card> {
    let f = &s.panel;
    let card = f.proposals.by_position.get(&pos)?;
    (s.desk.current().cluster == f.cluster && in_scope(f, pos) && card.matches(f, pos))
        .then_some(card)
}

pub fn current(s: &Workspace, pos: Position, token: &Rc<()>) -> bool {
    card(s, pos).is_some_and(|c| Rc::ptr_eq(&c.token, token) && c.identity_error(s).is_none())
}

pub fn toggle(s: &mut Workspace, pos: Position, token: &Rc<()>, identity: bool) {
    if current(s, pos, token)
        && let Some(c) = s.panel.proposals.by_position.get_mut(&pos)
    {
        if identity {
            c.expanded = !c.expanded;
        } else if c.diff.is_some() {
            c.show_patch = !c.show_patch;
        }
    }
}

impl Cards {
    pub fn diff(&self, pos: Position, token: &Rc<()>) -> &DiffState {
        self.by_position
            .get(&pos)
            .filter(|c| Rc::ptr_eq(&c.token, token))
            .and_then(|c| c.diff.as_ref())
            .unwrap_or(&self.empty)
    }
    pub fn diff_mut(&mut self, pos: Position, token: &Rc<()>) -> &mut DiffState {
        self.by_position
            .get_mut(&pos)
            .filter(|c| Rc::ptr_eq(&c.token, token))
            .and_then(|c| c.diff.as_mut())
            .unwrap_or(&mut self.empty)
    }
}
