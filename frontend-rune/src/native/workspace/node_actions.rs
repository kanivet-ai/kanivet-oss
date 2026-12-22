//! Node commands are bound to the exact selected object from More actions.
//! The second click consumes a server review of the identical draft.
use super::*;

pub const EFFECTS: [&str; 3] = ["NoSchedule", "PreferNoSchedule", "NoExecute"];
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Drain,
    Taint,
    Cordon,
    Uncordon,
}
pub const MENU: [(&str, &str, Command); 4] = [
    ("node-drain", "Drain", Command::Drain),
    ("node-cordon", "Cordon", Command::Cordon),
    ("node-uncordon", "Uncordon", Command::Uncordon),
    ("node-taint", "Taint", Command::Taint),
];
impl Command {
    pub fn id(self) -> &'static str {
        match self {
            Self::Drain => "drain",
            Self::Taint => "taint",
            Self::Cordon => "cordon",
            Self::Uncordon => "uncordon",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Drain => "Drain Node",
            Self::Taint => "Taint Node",
            Self::Cordon => "Cordon Node",
            Self::Uncordon => "Uncordon Node",
        }
    }
    pub fn confirm(self) -> &'static str {
        if self == Self::Taint {
            "Apply Taint"
        } else {
            self.title()
        }
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    #[default]
    Edit,
    Review,
    Results,
}
#[derive(Default)]
pub struct Form {
    pub anchor: Option<[f32; 2]>,
    pub command: Option<Command>,
    pub step: Step,
    pub ignore_daemonsets: bool,
    pub empty_dir: bool,
    pub grace: TextEdit,
    pub key: TextEdit,
    pub value: TextEdit,
    pub effect: usize,
    pub effects_open: bool,
    pub outcome: Value,
    reviewed: Option<Value>,
    ticket: String,
}
impl Form {
    pub fn active(&self) -> bool {
        self.command.is_some()
    }
    fn new(command: Command) -> Self {
        Self {
            command: Some(command),
            ignore_daemonsets: true,
            grace: TextEdit::new("30"),
            ..Default::default()
        }
    }
    pub fn valid(&self) -> Result<(), &'static str> {
        match self.command {
            Some(Command::Drain) => {
                let text = &self.grace.text;
                if !text.bytes().all(|b| b.is_ascii_digit())
                    || !text.parse::<u16>().is_ok_and(|s| s <= 3600)
                {
                    return Err("Enter a whole number from 0 to 3600 seconds.");
                }
            }
            Some(Command::Taint) => {
                let raw = self.key.text.as_str();
                let (prefix, key) = raw
                    .split_once('/')
                    .map_or((None, raw), |(p, k)| (Some(p), k));
                let valid = |s: &str, dns: bool| {
                    !s.is_empty()
                        && s.len() <= 63
                        && s.as_bytes()[0].is_ascii_alphanumeric()
                        && s.as_bytes()[s.len() - 1].is_ascii_alphanumeric()
                        && s.bytes().all(|c| {
                            c.is_ascii_digit()
                                || c.is_ascii_lowercase()
                                || c == b'-'
                                || (!dns && (c.is_ascii_uppercase() || matches!(c, b'.' | b'_')))
                        })
                };
                if !valid(key, false)
                    || prefix
                        .is_some_and(|p| p.len() > 253 || !p.split('.').all(|l| valid(l, true)))
                {
                    return Err(
                        "Enter a Kubernetes taint key, for example dedicated or example.com/dedicated.",
                    );
                }
                if !self.value.text.is_empty() && !valid(&self.value.text, false) {
                    return Err("Use a valid label value of up to 63 characters.");
                }
                if self.effect >= EFFECTS.len() {
                    return Err("Choose a taint effect.");
                }
            }
            Some(_) => {}
            None => return Err("Select a Node action."),
        }
        Ok(())
    }
    pub fn ready(&self) -> bool {
        self.step == Step::Review && !self.ticket.is_empty() && self.reviewed.is_some()
    }
    fn draft(&self, f: &Panel) -> Option<Value> {
        self.valid().ok()?;
        let command = self.command?;
        let mut v = json!({"action":command.id(),"cluster":f.cluster,"target":f.target});
        match command {
            Command::Drain => {
                v["ignoreDaemonsets"] = json!(self.ignore_daemonsets);
                v["deleteEmptyDir"] = json!(self.empty_dir);
                v["gracePeriod"] = json!(self.grace.text.parse::<u16>().ok()?);
            }
            Command::Taint => {
                v["key"] = json!(self.key.text);
                v["value"] = json!(self.value.text);
                v["effect"] = json!(EFFECTS[self.effect]);
            }
            _ => {}
        }
        Some(v)
    }
    fn reset_review(&mut self) {
        self.ticket.clear();
        self.reviewed = None;
        self.outcome = Value::Null;
        self.step = Step::Edit;
    }
}

impl Workspace {
    pub fn node_target_matches(&self) -> bool {
        self.panel.page == Actions && self.node_identity_matches()
    }
    pub fn node_identity_matches(&self) -> bool {
        let f = &self.panel;
        if !matches!(f.page, Actions | Shell)
            || f.kind() != "Node"
            || f.target["apiVersion"] != "v1"
            || f.target["namespace"] != ""
            || f.cluster.is_empty()
            || self.desk.current().cluster != f.cluster
            || self.grid.inspection.active.is_some()
        {
            return false;
        }
        let d = self.inspected();
        if d.current().cluster != f.cluster || d.current().kind.1 != "nodes" || !d.inventory.live {
            return false;
        }
        d.item().is_some_and(|row| {
            row.ns.is_empty()
                && !row.name.is_empty()
                && f.name() == row.name
                && !row.uid.is_empty()
                && f.target["uid"] == row.uid
                && !row.rv.is_empty()
                && f.target["resourceVersion"] == row.rv
        })
    }
    pub fn node_blocked(&self) -> Option<&'static str> {
        if !self.node_target_matches() {
            return Some("Node changed or was replaced. Reopen it from the list.");
        }
        if self.manager.context_disabled(&self.panel.cluster) {
            return Some("This cluster is disabled.");
        }
        if self.demo {
            return Some("Offline demo. Changes are disabled.");
        }
        if !self.desk.ready || self.desk.tx.is_none() {
            return Some("Disconnected. Reconnect before retrying.");
        }
        None
    }
    pub fn open_node_action(&mut self, command: Command) {
        if self.node_target_matches() && self.panel.pending.is_none() && !self.panel.node.active() {
            self.panel.error.clear();
            self.panel.node = Form::new(command);
        }
    }
    pub fn node_back(&mut self) {
        if self.panel.node.step == Step::Review && self.panel.pending.is_none() {
            self.panel.node.reset_review();
            self.panel.error.clear()
        }
    }
    pub fn node_submit(&mut self, confirm: bool) {
        if self.panel.pending.is_some() || self.node_blocked().is_some() {
            return;
        }
        let f = &mut self.panel;
        let Some(mut body) = f.node.draft(f) else {
            return;
        };
        let stage = if confirm {
            if !f.node.ready() || f.node.reviewed.as_ref() != Some(&body) {
                return;
            }
            body["review"] = json!(std::mem::take(&mut f.node.ticket));
            Stage::Commit
        } else {
            if f.node.step != Step::Edit {
                return;
            }
            f.node.reviewed = Some(body.clone());
            f.node.effects_open = false;
            Stage::Validate
        };
        body["dryRun"] = json!(!confirm);
        body["confirmed"] = json!(confirm);
        self.dispatch(stage, "workspace/nodes".into(), Some(body))
    }
    pub fn node_result(&mut self, stage: Stage, res: Response) {
        let same = self.node_target_matches();
        let f = &mut self.panel;
        let validation = stage == Stage::Validate;
        if validation && (!same || f.node.draft(f) != f.node.reviewed) {
            f.node.reset_review();
            f.error = "Node or options changed. Review the current selection.".into();
            return;
        }
        let v = match res {
            Ok(v) if v["dryRun"] == validation && v["result"].is_object() => v,
            other => {
                f.node.reset_review();
                f.error = other.err().unwrap_or_else(|| {
                    "Unexpected response. Check the Node before retrying.".into()
                });
                return;
            }
        };
        f.error.clear();
        f.node.outcome = v["result"].clone();
        if validation {
            f.node.step = Step::Review;
            if v["success"] == true
                && list(&f.node.outcome, "failedPods").is_empty()
                && !val(&v, "review").is_empty()
            {
                f.node.ticket = val(&v, "review").to_owned();
            } else {
                f.node.ticket.clear();
                f.error = "Validation failed. No changes were made.".into()
            }
            return;
        }
        f.node.reviewed = None;
        f.node.ticket.clear();
        if f.node.command == Some(Command::Drain) {
            f.node.step = Step::Results;
        } else if v["success"] == true {
            let title = f.node.command.map_or("Node operation", Command::title);
            self.notice = Some(format!("{title} succeeded."));
            self.panel = Panel::default()
        } else {
            f.node.reset_review();
            f.error = "The Node update failed. Refresh before retrying.".into();
            return;
        }
        if !self.demo && same {
            self.inspected_mut().reload();
            self.grid.sidebar.refresh();
        }
    }
}

#[cfg(test)]
#[path = "node_actions_tests.rs"]
mod tests;
