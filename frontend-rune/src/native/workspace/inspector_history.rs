//! This timeline belongs to a single mounted resource inspector. Navigating
//! away discards pending tokens, snapshots and selected comparison.
use super::*;
use crate::actions::changes_state::{Revision, api_version, baseline, snapshot};
use inventory::list;

pub fn supports_history(kind: &str) -> bool {
    !matches!(
        kind,
        "" | "Event" | "events" | "CustomResourceDefinition" | "APIResourceDefinition"
    )
}

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub enum Filter {
    #[default]
    All,
    Revisions,
    Edits,
    Events,
}
impl Filter {
    pub fn matches(self, e: &Value) -> bool {
        match self {
            Self::All => true,
            Self::Revisions => snapshot(e),
            Self::Edits => matches!(val(e, "source"), "managedfields" | "creation"),
            Self::Events => e["source"] == "event",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Subject {
    cluster: String,
    link: Link,
    demo: bool,
}
impl Subject {
    fn path(&self) -> String {
        let l = &self.link;
        let (group, version) = l.api.split_once('/').unwrap_or(("", l.api.as_str()));
        format!(
            "changes/resource?cluster={}&group={}&version={}&kind={}&namespace={}&name={}",
            enc(&self.cluster),
            enc(group),
            enc(version),
            enc(&l.kind),
            enc(&l.namespace),
            enc(&l.name)
        )
    }
    fn matches(&self, v: &Value) -> bool {
        v["kind"] == self.link.kind
            && v["name"] == self.link.name
            && val(v, "namespace") == self.link.namespace
            && api_version(v) == self.link.api
            && v["cluster"] == self.cluster
    }
    fn validate(&self, data: &Value) -> Response {
        if !self.matches(&data["subject"])
            || !data["entries"].is_array()
            || !data["sources"].is_array()
            || list(data, "entries")
                .iter()
                .any(|e| !self.matches(&e["subject"]))
        {
            return Err("The returned history does not match this resource.".into());
        }
        if self.link.kind == "Secret" {
            // Keep only timeline metadata. Never retain a Helm revision body,
            // field values or a deferred snapshot token for a Secret.
            let entries=list(data,"entries").iter().map(|e|json!({
                "time":e["time"],"source":e["source"],"title":e["title"],"categories":e["categories"],"revision":e["revision"],
                "current":e["current"],"warning":e["warning"],"actor":e["actor"],"hasSnapshot":false
            })).collect::<Vec<_>>();
            return Ok(
                json!({"subject":data["subject"],"entries":entries,"sources":data["sources"],"warnings":data["warnings"]}),
            );
        }
        Ok(data.clone())
    }
    fn demo_data(&self) -> Value {
        let mut subject = self.link.identity();
        subject["cluster"] = json!(self.cluster);
        let stamp = &fixture::DATA["now"];
        let mut entries = vec![
            json!({"id":"edit","subject":subject,"source":"managedfields","time":stamp,"title":"Updated by controller","actor":"controller","categories":["edit"],"fields":["metadata.labels"]}),
            json!({"id":"event","subject":subject,"source":"event","time":stamp,"title":"Reconciled","categories":["event"]}),
            json!({"id":"created","subject":subject,"source":"creation","time":stamp,"title":"Created","categories":["created"]}),
        ];
        let mut sources = vec!["managedfields", "event", "creation"];
        if matches!(
            self.link.kind.as_str(),
            "Deployment" | "StatefulSet" | "DaemonSet"
        ) {
            let source = if self.link.kind == "Deployment" {
                "replicaset"
            } else {
                "controllerrevision"
            };
            sources.insert(0, source);
            for n in 1..=2 {
                entries.insert(0,json!({"id":format!("demo-{n}"),"subject":subject,"source":source,"time":stamp,"title":format!("Revision {n}"),"revision":n.to_string(),"current":n==2,"categories":["rollout","image"],"hasSnapshot":true,"snapshot":format!("image: example.invalid/web:v{n}\n")}));
            }
        }
        json!({"subject":subject,"sources":sources,"entries":entries})
    }
}

pub(crate) fn demo_history(cluster: &str, target: &Value) -> Value {
    let Some(link) = crate::actions::changes_state::link(target, cluster) else {
        return Value::Null;
    };
    Subject {
        link,
        cluster: cluster.into(),
        demo: true,
    }
    .demo_data()
}

#[derive(Default)]
pub struct History {
    subject: Option<Subject>,
    generation: u64,
    pub data: Value,
    pub pending: Option<u64>,
    revision_pending: Option<u64>,
    pub error: String,
    pub revision: Revision,
    pub filter: Filter,
    pub extra: usize,
    custom_base: bool,
}

impl History {
    pub fn entries(&self) -> &[Value] {
        list(&self.data, "entries")
    }
    fn replace(&mut self, data: Value) {
        // A refresh may insert a newer entry. Track selected IDs, not indices.
        let find = |index: Option<usize>| {
            let old = self.entries().get(index?)?;
            list(&data, "entries")
                .iter()
                .position(|v| snapshot(v) && v["id"] == old["id"])
        };
        let target = find(self.revision.target);
        let base = target.and_then(|n| {
            if self.custom_base {
                find(self.revision.base)
            } else {
                baseline(list(&data, "entries"), n)
            }
        });
        let unified = self.revision.unified;
        self.data = data;
        self.revision = Revision::default();
        self.revision.target = target;
        self.revision.base = base;
        self.revision.unified = unified;
        self.revision_pending = None;
    }
}

impl Workspace {
    fn history_subject(&self) -> Option<(Subject, u64)> {
        if self.collapsed {
            return None;
        }
        let kind = self
            .grid
            .inspection
            .active
            .as_ref()
            .map_or_else(|| self.inspected().current().kind.3, |l| l.kind.as_str());
        if !supports_history(kind) {
            return None;
        }
        let (data, _) = self.detail_identity(kind)?;
        if self.inspected().current().cluster != self.desk.current().cluster {
            return None;
        }
        let meta = &data["metadata"];
        let link = Link {
            kind: kind.into(),
            api: val(data, "apiVersion").into(),
            name: val(meta, "name").into(),
            namespace: val(meta, "namespace").into(),
            uid: val(meta, "uid").into(),
        };
        if link.api.is_empty() || link.name.is_empty() || link.uid.is_empty() {
            return None;
        }
        Some((
            Subject {
                cluster: self.desk.current().cluster.clone(),
                link,
                demo: self.demo,
            },
            inventory::num(meta, "generation"),
        ))
    }
    pub fn supports_inspector_history(&self) -> bool {
        self.history_subject().is_some()
    }
    pub fn inspector_history_active(&self) -> bool {
        self.grid
            .inspection
            .reads
            .history
            .subject
            .as_ref()
            .is_some_and(|subject| {
                self.history_subject()
                    .is_some_and(|(current, _)| &current == subject)
            })
    }
    pub fn inspector_overview(&mut self) {
        self.grid.inspection.reads.history = History::default();
    }
    pub(super) fn sync_inspector_history(&mut self) {
        let h = &self.grid.inspection.reads.history;
        let Some(old) = &h.subject else { return };
        if let Some((current, generation)) = self.history_subject() {
            if &current != old {
                self.inspector_overview()
            } else if generation != h.generation {
                self.load_inspector_history(current, generation)
            }
        }
    }
    pub fn resource_history(&mut self) {
        if self.inspector_history_active() || self.panel.page != Page::Closed {
            return;
        }
        let Some((subject, generation)) = self.history_subject() else {
            return;
        };
        self.inspector_overview();
        self.load_inspector_history(subject, generation)
    }
    pub fn refresh_inspector_history(&mut self) {
        if !self.inspector_history_active() || self.grid.inspection.reads.history.pending.is_some()
        {
            return;
        }
        if let Some((subject, generation)) = self.history_subject() {
            self.load_inspector_history(subject, generation)
        }
    }
    fn load_inspector_history(&mut self, subject: Subject, generation: u64) {
        let h = &mut self.grid.inspection.reads.history;
        h.subject = Some(subject.clone());
        h.generation = generation;
        h.error.clear();
        h.pending = None;
        h.revision_pending = None;
        if self.demo {
            h.replace(subject.demo_data());
            self.load_history_revision();
        } else if !self.desk.ready || self.desk.tx.is_none() {
            h.error = "Disconnected. Reconnect and try again.".into();
        } else {
            self.operation_id += 1;
            h.pending = Some(self.operation_id);
            self.desk
                .send(Request::Operation(self.operation_id, subject.path(), None));
        }
    }
    pub(super) fn receive_inspector_history(&mut self, id: u64, res: &Response) -> bool {
        let h = &self.grid.inspection.reads.history;
        if h.pending != Some(id) && h.revision_pending != Some(id) {
            return false;
        }
        if !self.inspector_history_active() {
            self.inspector_overview();
            return true;
        }
        let h = &mut self.grid.inspection.reads.history;
        if h.pending == Some(id) {
            h.pending = None;
            let Some(subject) = &h.subject else {
                return true;
            };
            match res
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|v| subject.validate(v))
            {
                Err(error) => h.error = error,
                Ok(data) => {
                    h.replace(data);
                    self.load_history_revision()
                }
            }
        } else {
            h.revision_pending = None;
            if h.revision.accept(&mut h.data, res.clone()) {
                self.load_history_revision()
            }
        }
        true
    }
    pub fn select_history_revision(&mut self, n: usize) {
        if !self.inspector_history_active() {
            return;
        }
        let h = &mut self.grid.inspection.reads.history;
        if !h.entries().get(n).is_some_and(snapshot) {
            return;
        }
        let target = (h.revision.target != Some(n)).then_some(n);
        h.revision.target = target;
        h.custom_base = false;
        h.revision.base = target.and_then(|i| baseline(h.entries(), i));
        self.load_history_revision()
    }
    pub fn history_baseline(&mut self, n: Option<usize>) {
        if !self.inspector_history_active() {
            return;
        }
        let h = &mut self.grid.inspection.reads.history;
        if h.revision.target.is_none()
            || h.revision.target == n
            || n.is_some_and(|i| !h.entries().get(i).is_some_and(snapshot))
        {
            return;
        }
        h.custom_base = true;
        h.revision.base = n;
        self.load_history_revision()
    }
    pub fn load_history_revision(&mut self) {
        if !self.inspector_history_active() {
            return;
        }
        let h = &mut self.grid.inspection.reads.history;
        h.revision_pending = None;
        let Some(path) = h
            .revision
            .prepare(list(&h.data, "entries"), &self.desk.current().cluster)
        else {
            return;
        };
        if self.demo || !self.desk.ready || self.desk.tx.is_none() {
            h.revision.error = "Revision unavailable. Reconnect and try again.".into();
            h.revision.loading = None;
            return;
        }
        self.operation_id += 1;
        h.revision_pending = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, path, None))
    }
    pub fn history_draft(&mut self, n: usize) {
        if !self.inspector_history_active() || self.panel.page != Page::Closed {
            return;
        }
        let h = &self.grid.inspection.reads.history;
        let Some(subject) = &h.subject else { return };
        let Some(e) = h.entries().get(n) else { return };
        if subject.link.kind == "Secret" || !list(e, "categories").iter().any(|v| v != "event") {
            return;
        }
        let target = subject.link.identity();
        let draft = change_draft(&target, e);
        self.open_target(Page::Chat, target);
        if self.panel.page == Page::Chat {
            self.panel.first = TextEdit::new(draft)
        }
    }
}

// Draft only. Keep the resource and change summary, never a revision body.
fn change_draft(target: &Value, entry: &Value) -> String {
    let namespace = val(target, "namespace");
    let prefix = if namespace.is_empty() {
        String::new()
    } else {
        format!("{namespace}/")
    };
    let title = val(entry, "title");
    let mut draft = format!(
        "What did this change to {} {prefix}{} ({title}) actually change, and could it have caused any current incident or errors?\n{title} at {} (source {}",
        val(target, "kind"),
        val(target, "name"),
        val(entry, "time"),
        val(entry, "source")
    );
    for (field, prefix) in [("revision", "revision"), ("actor", "by")] {
        if !val(entry, field).is_empty() {
            draft.push_str(&format!(", {prefix} {}", val(entry, field)));
        }
    }
    draft.push(')');
    if !val(entry, "summary").is_empty() {
        draft.push('\n');
        draft.push_str(val(entry, "summary"));
    }
    let fields = list(entry, "fields")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    if !fields.is_empty() {
        draft.push_str("\nFields: ");
        draft.push_str(&fields.join(", "));
    }
    if !list(entry, "categories").iter().any(|c| c == "secret") {
        for d in list(entry, "diff").iter().take(60) {
            let from = d["from"].as_str().unwrap_or(val(d, "old"));
            let to = d["to"].as_str().unwrap_or(val(d, "new"));
            let change = d["type"].as_str().unwrap_or("changed");
            draft.push_str(&format!("\n{change} {}: {from} -> {to}", val(d, "path")));
        }
    }
    draft
}

impl Workspace {
    pub fn feed_draft(&mut self, n: usize) {
        let f = &self.panel;
        if f.page != Page::Changes || f.cluster != self.desk.current().cluster {
            return;
        }
        let Some(e) = list(&f.data, "entries").get(n) else {
            return;
        };
        let subject = &e["subject"];
        if subject["cluster"] != f.cluster
            || matches!(val(subject, "kind"), "" | "Secret")
            || (!f.target.is_null()
                && (subject["name"] != f.name()
                    || subject["kind"] != f.kind()
                    || val(subject, "namespace") != f.ns()))
            || val(subject, "name").is_empty()
            || !list(e, "categories").iter().any(|v| v != "event")
        {
            return;
        }
        let target = json!({"kind":subject["kind"], "name":subject["name"], "namespace":subject["namespace"], "apiVersion":api_version(subject)});
        let draft = change_draft(&target, e);
        self.panel_close();
        self.open_target(Page::Chat, target);
        if self.panel.page == Page::Chat {
            self.panel.first = TextEdit::new(draft)
        }
    }
}
