//! State for the native editor, workload actions and cluster pages.
//! Never persist these buffers or infer a target from the active tab at submit time.
use super::*;
use engine::{Request, Response, enc};
use inventory::{list, val};
use serde_json::{Value, json};
use std::collections::VecDeque;
#[path = "argo.rs"]
pub mod argo;
#[path = "changes_state.rs"]
pub mod changes_state;
#[path = "chat_proposals.rs"]
pub mod chat_proposals;
#[path = "cnpg.rs"]
pub mod cnpg;
#[path = "code.rs"]
pub mod code;
#[path = "cost_state.rs"]
pub mod cost_state;
#[path = "gitops.rs"]
pub mod gitops;
#[path = "health_state.rs"]
pub mod health_state;
#[path = "helm.rs"]
pub mod helm;
#[path = "inline_forwards.rs"]
pub mod inline_forwards;
#[path = "network.rs"]
pub mod network;
#[path = "node_actions.rs"]
pub mod node_actions;
#[path = "report_links.rs"]
pub mod report_links;
#[path = "spaces_model.rs"]
pub mod spaces_model;
#[path = "topology.rs"]
pub mod topology;
#[path = "updates.rs"]
pub mod updates;
#[path = "yaml.rs"]
pub mod yaml;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixMode {
    Code,
    Proposal,
}

#[derive(Clone, Copy)]
pub enum ResourcePrompt {
    Ask,
    Explain,
    Optimize,
    Fix,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Page {
    #[default]
    Closed,
    Actions,
    Bulk,
    Compare,
    Edit,
    Create,
    Scale,
    Restart,
    Delete,
    Forward,
    Network,
    Overview,
    Topology,
    Metrics,
    Events,
    Terminal,
    Shell,
    Catalog,
    Chat,
    Certificates,
    Argo,
    Postgres,
    GitOps,
    Helm,
    Issues,
    Audit,
    Changes,
    Incidents,
    Upgrade,
    Access,
    FinOps,
    Rightsizing,
    Settings,
    Appearance,
    Spaces,
}
use Page::*;
impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Closed => "",
            Actions => "More actions",
            Bulk => "Selected resources",
            Compare => "Compare",
            Edit => "Edit YAML",
            Create => "Create New Resource",
            Scale => "Scale",
            Restart => "Restart rollout",
            Delete => "Delete",
            Forward => "Port Forward",
            Network => "Network",
            Overview => "Cluster overview",
            Topology => "Topology",
            Metrics => "Pod metrics",
            Events => "Events",
            Terminal => "Local terminal",
            Shell => "Pod shell",
            Catalog => "API resources",
            Chat => "Ask AI",
            Certificates => "Certificates",
            Argo => "Apps Overview",
            GitOps => "GitOps",
            Postgres => "PostgreSQL clusters",
            Helm => "Helm Releases",
            Issues => "Issues",
            Audit => "Audit",
            Changes => "Changes",
            Incidents => "Incident Timeline",
            Upgrade => "Upgrade readiness",
            Access => "Access",
            FinOps => "FinOps",
            Rightsizing => "Rightsizing",
            Settings => "Cluster settings",
            Appearance => "Appearance",
            Spaces => "Spaces",
        }
    }
    pub fn editor(self) -> bool {
        matches!(self, Edit | Create)
    }
    pub fn writes(self) -> bool {
        matches!(self, Edit | Create | Scale | Restart | Delete)
    }
    fn op(self) -> &'static str {
        match self {
            Edit => "edit",
            Create => "create",
            Scale => "scale",
            Restart => "restart",
            Delete => "delete",
            _ => "",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Read,
    Validate,
    Commit,
    Port,
    Conversation,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Confirm {
    Discard,
    Reload,
    Apply,
    DeleteChat,
}
#[derive(Default)]
pub struct SpaceForm {
    pub review: spaces_model::Review,
    pub session: spaces_model::SessionState,
    pub group: String,
    pub machine: String,
    pub select_machine: bool,
    pub program: String,
    pub programs: Value,
    pub chooser: bool,
    pub recovery_off: bool,
    pub rename: Option<String>,
    pub title: TextEdit,
}
#[derive(Default)]
pub struct Panel {
    pub node: node_actions::Form,
    pub changes: changes_state::State,
    pub network: network::State,
    pub cost: cost_state::State,
    pub reports: report_links::Filters,
    pub argo: argo::State,
    pub cnpg: cnpg::State,
    pub gitops: gitops::State,
    pub helm: helm::State,
    pub space: SpaceForm,
    pub updates: updates::Banner,
    pub comparison: selection::Comparison,
    pub console: Option<console::Terminal>,
    pub terminals: console::split::Layout,
    pub page: Page,
    pub cluster: String,
    pub target: Value,
    pub data: Value,
    pub doc: TextEdit,
    pub yaml: yaml::State,
    pub original: String,
    pub loaded: bool,
    pub first: TextEdit,
    pub second: TextEdit,
    pub filter: TextEdit,
    pub error: String,
    pub pending: Option<(u64, Stage)>,
    pub confirm: Option<Confirm>,
    pub review: Vec<String>,
    validated: Option<Value>,
    pub namespace: String,
    pub issue_namespace_menu: Option<usize>,
    pub issue_hidden: std::collections::BTreeSet<&'static str>,
    pub focus: String,
    pub section: String,
    pub history: bool,
    pub agent: String,
    pub chat_preview: bool,
    pub diagnosis: bool,
    pub diagnosis_fix: bool,
    pub diagnosis_log: Option<inspection::Link>,
    pub fix_mode: Option<FixMode>,
    pub code: code::State,
    pub cluster_question: Option<(u64, String)>,
    pub log_attachment: Value,
    pub network_attachment: Value,
    pub network_origin: Option<Box<Panel>>,
    pub network_resume: Option<crate::panes::Id>,
    pub chat_expanded: std::collections::BTreeSet<String>,
    pub proposals: chat_proposals::Cards,
    pub proposal_draft: Option<chat_proposals::Draft>,
    pub chat_rename: String,
    pub chat_delete: String,
    pub chat_hide_cluster: bool,
    pub pages: Vec<String>,
    pub zoom: f32,
    pub expand_neighbors: bool,
    pub graph: topology::GraphState,
    pub metric: String,
    pub range: String,
    port_queue: VecDeque<String>,
}
impl Panel {
    pub fn dirty(&self) -> bool {
        (self.page.editor() || (self.page == Helm && self.section == "edit"))
            && self.doc.text != self.original
    }
    pub fn kind(&self) -> &str {
        val(&self.target, "kind")
    }
    pub fn name(&self) -> &str {
        val(&self.target, "name")
    }
    pub fn ns(&self) -> &str {
        val(&self.target, "namespace")
    }
    pub fn key(&self) -> String {
        format!("{}/{}", self.ns(), self.name())
    }
    pub fn chat_resource(&self) -> String {
        if self.ns().is_empty() {
            format!("{} {}", self.kind(), self.name())
        } else {
            format!("{} {}", self.kind(), self.key())
        }
    }
    pub fn live_forwards(&self) -> VecDeque<String> {
        list(&self.data, "portForwards")
            .iter()
            .filter(|v| v["active"] == true && v["cluster"] == self.cluster)
            .filter_map(|v| v["id"].as_str().map(str::to_owned))
            .collect()
    }
    fn payload(&self) -> Result<Value, String> {
        let mut v = json!({"op":self.page.op(),"cluster":self.cluster,"target":self.target});
        if self.page.editor() {
            if !self.loaded || self.doc.text.trim().is_empty() {
                return Err("Enter a YAML document.".into());
            }
            v["manifest"] = json!(self.doc.text);
        }
        if self.page == Scale {
            let n = self
                .first
                .text
                .trim()
                .parse::<i32>()
                .ok()
                .filter(|v| *v >= 0)
                .ok_or("Enter a nonnegative replica count.")?;
            v["replicas"] = json!(n);
        }
        Ok(v)
    }
}

impl Workspace {
    pub fn open_panel(&mut self, page: Page) {
        self.open_target(page, Value::Null)
    }
    pub fn open_target(&mut self, page: Page, target: Value) {
        let network_pane = self.network_pane();
        if page == Network
            && target.is_null()
            && let Some(pane) = network_pane
        {
            self.resume_network(pane);
            return;
        }
        if !self.park_network() {
            return;
        }
        if self.panel.page == Compare && page != Compare {
            self.park_comparison();
        }
        if self.panel.page == Topology && page != Topology {
            self.park_topology();
        }
        let t = self.desk.current();
        if t.cluster.is_empty() && !matches!(page, Terminal | Appearance | Spaces) {
            self.pick(Picker::Cluster);
            return;
        }
        if self.panel.pending.is_some() || self.panel.dirty() {
            return;
        }
        let mut panel = Panel {
            page,
            target,
            cluster: t.cluster.clone(),
            zoom: 1.,
            metric: "cpu".into(),
            range: "1h".into(),
            ..Default::default()
        };
        if matches!(
            page,
            Actions | Edit | Scale | Restart | Delete | Forward | Metrics | Shell
        ) {
            let d = self.inspected();
            let Some(item) = d.item() else {
                self.notice = Some("Select a resource first.".into());
                return;
            };
            let k = d.current().kind;
            let api = k.api_version();
            panel.target = json!({"apiVersion":api,"kind":k.3,"name":item.name,"namespace":item.ns,"uid":item.uid,"resourceVersion":item.rv});
            if let Some(Ok(detail)) = &d.detail {
                let spec = &detail["spec"];
                if page == Scale {
                    panel.first = TextEdit::new(spec["replicas"].as_u64().unwrap_or(1).to_string());
                }
                if page == Forward {
                    let port = spec["ports"][0]["port"]
                        .as_u64()
                        .or_else(|| spec["containers"][0]["ports"][0]["containerPort"].as_u64());
                    if let Some(n) = port {
                        panel.first = TextEdit::new(n.to_string())
                    }
                }
                if page == Edit && self.demo {
                    panel.doc = TextEdit::new(yaml::demo_manifest(detail));
                    panel.original = panel.doc.text.clone();
                    panel.loaded = true;
                }
            }
        }
        if page == Topology {
            self.grid.topology = None;
            panel.graph.pane = self.grid.focus;
        }
        if page == Create {
            let id = self.grid.active().unwrap_or(0);
            let ns = &self.list(id).current().ns;
            let ns = if ns.is_empty() {
                "default"
            } else {
                ns.as_str()
            };
            panel.original = yaml::new_resource(ns);
            panel.doc = TextEdit::new(&panel.original);
            panel.doc.set_caret(0);
            panel.loaded = true;
        }
        if page == Audit && panel.target["cis"] == true {
            panel.section = "cis".into();
            panel.target = Value::Null;
        }
        if page == Access && !panel.target.is_null() {
            match val(&panel.target, "paletteSection") {
                section @ ("who-can" | "self" | "subjects" | "risks") => {
                    panel.section = section.to_owned();
                    panel.target = Value::Null;
                }
                _ => panel.section = "subject".into(),
            }
        }
        if page == Network {
            self.grid.network = None;
            panel.network.pane = network_pane;
            crate::inspection::network::prefill(&mut panel);
        }
        if page == Network && panel.target["view"] == "forwards" {
            panel.network.tab = network::Tab::Forwards;
            panel.target = Value::Null;
        }
        if page == Rightsizing {
            panel.metric = "balanced".into();
            panel.range = "14d".into();
        }
        self.menu = None;
        self.notice = None;
        self.panel = panel;
        if page == Terminal {
            self.panel.cluster.clear();
            self.begin_terminal(String::new())
        }
        if page == Shell && self.panel.kind() == "Pod" {
            let names = self.inspected().containers();
            if names.len() == 1 {
                self.begin_terminal(names[0].clone())
            }
        }
        if matches!(
            page,
            Edit | Network
                | Topology
                | Overview
                | Metrics
                | Events
                | Catalog
                | Chat
                | Certificates
                | Argo
                | GitOps
                | Postgres
                | Helm
                | Issues
                | Audit
                | Changes
                | Incidents
                | Upgrade
                | Access
                | FinOps
                | Rightsizing
                | Settings
                | Spaces
        ) {
            self.panel_load()
        }
    }
    pub fn resource_spaces(&mut self) {
        if self.panel.pending.is_some() || self.panel.dirty() {
            return;
        }
        let d = self.inspected();
        let Some(item) = d.item() else { return };
        let cluster = &d.current().cluster;
        let kind = d.current().kind.3;
        if cluster.is_empty()
            || cluster != &self.desk.current().cluster
            || kind.is_empty()
            || item.name.is_empty()
        {
            return;
        }
        // Match spaces/bridge.ts resourceDraft. Include identifiers only.
        let reference = [kind, item.ns.as_str(), item.name.as_str()]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        let draft = format!(
            "Use Kanivet MCP read-only. Verify the exact cluster with list_clusters, then call get_resource for the reference below. Summarize health and evidence. Ask before making changes.\nCluster: {cluster}\nResource: {reference}"
        );
        self.open_target(
            Spaces,
            json!({"kind": kind, "namespace": item.ns, "name": item.name}),
        );
        if self.panel.page == Spaces {
            self.panel.first = TextEdit::new(draft);
        }
    }
    pub fn resource_chat(&mut self) {
        self.open_panel(Actions);
        self.resource_prompt(ResourcePrompt::Ask);
    }

    // Use the target captured at menu open, even if a watch updated the selected list.
    pub fn resource_prompt(&mut self, prompt: ResourcePrompt) {
        use ResourcePrompt::*;
        let f = &mut self.panel;
        if f.page != Actions || f.pending.is_some() || f.name().is_empty() {
            return;
        }
        let resource = f.chat_resource();
        f.page = Chat;
        f.first = TextEdit::new(match prompt {
            Ask => format!(
                "Tell me about {resource}: is it healthy, and is anything worth my attention?"
            ),
            Explain => format!(
                "Explain the YAML of {resource} section by section, in plain language, and point out anything unusual or risky."
            ),
            Optimize => format!(
                "Review the CPU and memory requests/limits of {resource} against its actual usage and recommend better values."
            ),
            Fix => {
                f.fix_mode = Some(FixMode::Code);
                format!("Fix what is wrong with {resource}.")
            }
        });
        self.panel_load();
    }
    pub fn chat_request(&mut self, op: &str) {
        let f = &self.panel;
        if f.page != Chat || f.pending.is_some() {
            return;
        }
        if op == "send"
            && let Some(error) = chat_proposals::draft_error(self)
        {
            self.panel.error = error.into();
            return;
        }
        if op == "send"
            && (f.first.text.trim().is_empty() || f.agent.is_empty() || f.fix_mode.is_some())
        {
            self.panel.error = "Select an agent and enter your question.".into();
            return;
        }
        let id = match op {
            "rename" => {
                if f.chat_rename.is_empty() || f.second.text.trim().is_empty() {
                    self.panel.error = "Enter a chat title.".into();
                    return;
                }
                &f.chat_rename
            }
            "delete" if f.history => &f.chat_delete,
            _ => &f.focus,
        };
        let mut body = json!({"op":op,"cluster":f.cluster,"id":id});
        if op == "rename" {
            body["title"] = json!(f.second.text.trim());
        }
        if op == "send" {
            body["agent"] = json!(f.agent);
            body["text"] = json!(f.first.text);
            body["target"] = f.target.clone();
            if f.focus.is_empty() && !f.log_attachment.is_null() {
                body["logAttachment"] = f.log_attachment.clone();
            }
            if f.focus.is_empty() && !f.network_attachment.is_null() {
                if f.network_attachment["cluster"] != f.cluster
                    || f.cluster != self.desk.current().cluster
                    || !f.target.is_null()
                    || !f.log_attachment.is_null()
                {
                    self.panel.error =
                        "Review the path attachment for the selected cluster.".into();
                    return;
                }
                body["networkAttachment"] = f.network_attachment.clone();
            }
            body["includeCluster"] = json!(f.focus.is_empty() && !f.chat_hide_cluster);
        }
        self.dispatch(
            if op == "read" {
                Stage::Read
            } else {
                Stage::Conversation
            },
            "workspace/chat".into(),
            Some(body),
        )
    }
    pub fn poll_chat(&mut self) {
        if self.panel.page == Chat
            && self.panel.error.is_empty()
            && self.panel.data["chat"]["running"] == true
        {
            self.chat_request("read")
        }
    }
    pub fn resource_topology(&mut self) {
        self.open_panel(Actions);
        if self.panel.page != Actions {
            return;
        }
        self.grid.topology = None;
        self.panel.page = Topology;
        self.panel.graph.pane = self.grid.focus;
        self.panel.namespace = self.panel.ns().into();
        self.panel.focus = format!(
            "{}/{}/{}",
            self.panel.kind(),
            self.panel.ns(),
            self.panel.name()
        );
        self.panel_load()
    }
    pub(super) fn dispatch(&mut self, stage: Stage, path: String, body: Option<Value>) {
        if self.panel.pending.is_some() {
            return;
        }
        if self.panel.cluster != self.desk.current().cluster
            || (self.panel.cluster.is_empty() && self.panel.page != Spaces)
        {
            self.panel.error = "The active cluster changed. Reopen this action.".into();
            return;
        }
        self.panel.error.clear();
        if self.demo {
            if stage == Stage::Read {
                if self.panel.page == GitOps {
                    let result = gitops::demo(&self.panel);
                    self.gitops_result(stage, Ok(result), false);
                    return;
                }
                if self.panel.page == Postgres {
                    let result = cnpg::demo(&self.panel);
                    self.pg_result(stage, Ok(result), false);
                    return;
                }
                if self.panel.page == Overview {
                    self.argo_overview_result(Ok(argo::demo(&Panel::default())));
                }
                if self.panel.page == Argo {
                    let result = argo::demo(&self.panel);
                    self.argo_response(stage, Ok(result));
                    return;
                }
                if matches!(self.panel.page, FinOps | Rightsizing) {
                    self.panel.cost_result(Ok(cost_state::demo(&self.panel)));
                    return;
                }
                self.panel.data = demo(self);
                if self.panel.page == Helm && !self.panel.focus.is_empty() {
                    let data = self.panel.data.take();
                    self.helm_result(Stage::Read, data);
                } else if self.panel.page == Edit && self.panel.loaded {
                    self.panel.doc = TextEdit::new(&self.panel.original);
                    self.panel.doc.set_caret(0);
                    self.panel.yaml = yaml::State::default();
                    self.yaml_changed();
                } else if self.panel.page == Edit {
                    self.panel.error = "No manifest available in this demo.".into();
                }
            } else {
                self.panel.error = "Offline demo. Open the live app to run this action.".into();
            }
            return;
        }
        if !self.desk.ready || self.desk.tx.is_none() {
            self.panel.error = "Disconnected. Reconnect before retrying.".into();
            return;
        }
        self.operation_id += 1;
        self.panel.pending = Some((self.operation_id, stage));
        self.desk
            .send(Request::Operation(self.operation_id, path, body));
    }
    pub fn open_forwards(&mut self) {
        self.open_target(Network, json!({"view":"forwards"}))
    }
    pub fn panel_load(&mut self) {
        if self.panel.page == Network {
            return self.network_load();
        }
        if self.panel.page == GitOps {
            self.panel.gitops.poll = None;
            self.panel.gitops.refreshed = Some(std::time::Instant::now());
        }
        if self.panel.page == Postgres {
            self.panel.cnpg.poll = None;
            self.panel.cnpg.refreshed = Some(std::time::Instant::now());
        }
        if self.panel.page == Argo {
            self.panel.argo.poll = None;
            self.panel.argo.refreshed = Some(std::time::Instant::now());
        }
        if self.panel.page == Topology {
            self.panel.graph.refreshed = std::time::Instant::now();
        }
        let f = &self.panel;
        if f.pending.is_some() {
            return;
        }
        let suffix = format!("?cluster={}", enc(&f.cluster));
        let (path, body) = match f.page {
            Compare => {
                self.compare_load();
                return;
            }
            Bulk => return,
            Edit => (
                "workspace".into(),
                Some(json!({"op":"read","cluster":f.cluster,"target":f.target})),
            ),
            Chat => return self.chat_request("read"),
            Certificates => (format!("certs{suffix}&refresh=1"), None),
            Argo => f.argo_request(),
            GitOps => (f.gitops_path(), None),
            Postgres => (f.pg_path(), None),
            Helm if f.focus.is_empty() => {
                (format!("helm/releases{suffix}&allNamespaces=true"), None)
            }
            Helm => f.helm_load(),
            Issues => (format!("cluster-health/issues{suffix}&refresh=1"), None),
            Settings => (format!("metrics/settings{suffix}"), None),
            Spaces => ("workspace/spaces".into(), None),
            Access => {
                let name = match f.section.as_str() {
                    "risks" => "risks".to_string(),
                    "self" => "self".into(),
                    "who-can" | "can-i" => {
                        let verb = enc(&f.first.text);
                        let resource = enc(&f.doc.text);
                        if verb.is_empty() || resource.is_empty() {
                            return;
                        }
                        return self.dispatch(
                            Stage::Read,
                            format!(
                                "rbac/{}{suffix}&verb={verb}&resource={resource}&namespace={}",
                                f.section,
                                enc(&f.namespace)
                            ),
                            None,
                        );
                    }
                    "subject" => {
                        return self.dispatch(
                            Stage::Read,
                            format!(
                                "rbac/subject{suffix}&name={}&kind={}&subjectNamespace={}",
                                enc(f.name()),
                                enc(f.kind()),
                                enc(f.ns())
                            ),
                            None,
                        );
                    }
                    _ => "summary".into(),
                };
                (format!("rbac/{name}{suffix}"), None)
            }
            FinOps | Rightsizing => (f.cost_request(false), None),
            Audit if f.section == "cis" => return self.health_cis(true),
            Audit => (format!("cluster-health/audit{suffix}&refresh=1"), None),
            Changes | Incidents => return self.load_changes(),
            Upgrade => (
                format!("upgrade/report{suffix}&target={}", enc(&f.namespace)),
                None,
            ),
            Catalog if f.target.is_null() => (format!("cluster/api-resources{suffix}"), None),
            Catalog => (
                format!(
                    "workspace/objects{suffix}&group={}&version={}&resource={}&namespace={}&continue={}",
                    enc(val(&f.target, "group")),
                    enc(val(&f.target, "version")),
                    enc(val(&f.target, "name")),
                    enc(&f.namespace),
                    enc(f.pages.last().map(String::as_str).unwrap_or_default())
                ),
                None,
            ),
            Overview => (format!("cluster/dashboard{suffix}"), None),
            Network => unreachable!("network reads use network_load"),
            Events => (format!("cluster/events{suffix}"), None),
            Topology if !f.target.is_null() => {
                let api = val(&f.target, "apiVersion");
                let (group, version) = api
                    .split_once('/')
                    .unwrap_or(("_", if api.is_empty() { "v1" } else { api }));
                let depth = if f.expand_neighbors || !f.graph.expanded.is_empty() {
                    2
                } else {
                    1
                };
                let idle = f.graph.idle;
                (
                    format!(
                        "cluster/topology/neighbors/{}/{}/{}/{}/{}{suffix}&depth={depth}&context={}&includeIdle={idle}",
                        enc(group),
                        enc(version),
                        enc(f.kind()),
                        enc(if f.ns().is_empty() { "_" } else { f.ns() }),
                        enc(f.name()),
                        enc(f.ns())
                    ),
                    None,
                )
            }
            Topology if !f.namespace.is_empty() => (
                format!(
                    "cluster/topology/namespace/{}{suffix}&includeIdle={}",
                    enc(&f.namespace),
                    f.graph.idle
                ),
                None,
            ),
            Topology => (format!("cluster/topology/overview{suffix}"), None),
            Metrics => (
                format!("metrics/pods/{}/{}{suffix}", enc(f.ns()), enc(f.name())),
                Some(json!({"metricType":f.metric,"timeRange":f.range})),
            ),
            _ => return,
        };
        self.dispatch(Stage::Read, path, body)
    }
    pub fn create_space(&mut self) {
        let f = &self.panel;
        if f.page != Spaces || f.pending.is_some() {
            return;
        }
        let name = f.second.text.trim();
        if name.is_empty() {
            self.panel.error = "Enter a space name.".into();
            return;
        }
        let form = &f.space;
        self.change_space(json!({
            "action":"run", "name":name, "spaceId":form.group, "machine":form.machine,
            "program":form.program, "keep":!form.recovery_off, "cwd":f.doc.text.trim()
        }));
    }
    pub fn change_space(&mut self, body: Value) {
        if self.panel.page == Spaces && self.panel.pending.is_none() {
            self.dispatch(Stage::Commit, "workspace/spaces".into(), Some(body));
        }
    }
    pub fn space_programs(&mut self) {
        if self.panel.page != Spaces || self.panel.pending.is_some() {
            return;
        }
        if self.demo {
            self.panel.error = "Offline demo. Open the live app to find installed agents.".into();
            return;
        }
        let machine = enc(&self.panel.space.machine);
        self.dispatch(
            Stage::Read,
            format!("workspace/spaces/programs?machine={machine}"),
            None,
        );
    }
    pub fn save_metrics(&mut self) {
        let f = &self.panel;
        if f.page != Settings
            || f.pending.is_some()
            || !f.loaded
            || f.cluster != self.desk.current().cluster
        {
            return;
        }
        if self.demo || !self.desk.ready {
            self.panel.error = "Open the live workspace to update settings.".into();
            return;
        }
        let body = json!({"mimirTenant":f.first.text.trim(),"mimirNamespace":f.second.text.trim(),"mimirService":f.doc.text.trim()});
        let path = format!("metrics/settings?cluster={}", enc(&f.cluster));
        self.operation_id += 1;
        self.panel.pending = Some((self.operation_id, Stage::Read));
        self.panel.error.clear();
        self.desk.send(Request::Manage(
            self.operation_id,
            engine::Method::Put,
            path,
            body,
        ))
    }
    pub fn panel_close(&mut self) {
        if self.panel.page == Network && self.panel.network.review.is_some() {
            if self.panel.pending.is_none() {
                self.panel.network.review = None;
                self.panel.error.clear();
            }
            return;
        }
        if self.panel.page == Chat && self.panel.diagnosis {
            self.panel.diagnosis = false;
            return;
        }
        if self.panel.node.active() && self.panel.pending.is_some() {
            return;
        }
        if matches!(self.panel.page, FinOps | Rightsizing) && self.panel.cost_dismiss() {
            return;
        }
        if self.panel.pending.is_some_and(|(_, stage)| {
            matches!(stage, Stage::Commit | Stage::Port | Stage::Conversation)
        }) {
            return;
        }
        if self.panel.page == GitOps && self.panel.gitops.review.take().is_some() {
            self.panel.error.clear();
            return;
        }
        if self.panel.page == Postgres && self.panel.cnpg.review.take().is_some() {
            self.panel.error.clear();
            return;
        }
        if self.panel.page == Argo && self.panel.argo.row_menu.take().is_some() {
            return;
        }
        if self.panel.page == Argo && self.panel.argo.review.take().is_some() {
            return;
        }
        if self.panel.page == Helm && !self.panel.helm.preview.is_null() {
            self.helm_cancel();
            return;
        }
        if self.panel.confirm.take().is_some() {
            self.panel.validated = None;
            return;
        }
        if self.panel.dirty() {
            self.panel.confirm = Some(Confirm::Discard)
        } else if self.panel.page == Chat {
            let origin = self.panel.network_origin.take();
            let resume = self.panel.network_resume;
            self.panel = Panel::default();
            if let Some(saved) = origin.filter(|f| {
                f.page == Network
                    && f.cluster == self.desk.current().cluster
                    && f.pending.is_none()
                    && !self.manager.context_disabled(&f.cluster)
            }) {
                self.panel = *saved;
            } else if let Some(pane) = resume {
                self.resume_network_after_draft(pane);
            }
        } else {
            self.panel = Panel::default()
        }
    }
    pub fn panel_refresh(&mut self) {
        if self.panel.page == Network {
            return self.network_refresh();
        }
        if self.panel.page == Upgrade {
            self.dispatch(
                Stage::Read,
                format!(
                    "upgrade/report?cluster={}&target={}&refresh=1",
                    enc(&self.panel.cluster),
                    enc(&self.panel.namespace)
                ),
                None,
            );
            return;
        }
        if self.panel.page == Spaces && self.panel.space.review.is_open() {
            self.space_review_refresh();
            return;
        }
        if matches!(self.panel.page, FinOps | Rightsizing) {
            self.load_cost(true);
            return;
        }
        if self.panel.page == GitOps && self.panel.gitops.review.is_some() {
            return;
        }
        if self.panel.page == Postgres && self.panel.cnpg.review.is_some() {
            return;
        }
        if self.panel.page == Argo && self.panel.argo.review.is_some() {
            return;
        }
        if self.panel.page == Helm && !self.panel.helm.preview.is_null() {
            return;
        }
        if self.panel.pending.is_some() {
            return;
        }
        if self.panel.dirty() {
            self.panel.confirm = Some(Confirm::Reload)
        } else {
            self.panel_load()
        }
    }
    pub fn validate_action(&mut self) {
        if self.panel.pending.is_some() || !self.panel.page.writes() || self.panel.confirm.is_some()
        {
            return;
        }
        if self.panel.page == Edit && !self.panel.dirty() {
            self.panel.error = "There are no changes to save.".into();
            return;
        }
        if self.panel.page.editor() {
            self.yaml_changed();
            if self.panel.yaml.diagnostic.is_some() {
                self.panel.error = if self.demo {
                    format!("Offline demo. {}", self.panel.yaml_status())
                } else {
                    self.panel.yaml_status()
                };
                self.yaml_jump_error();
                return;
            }
        }
        let mut v = match self.panel.payload() {
            Ok(v) => v,
            Err(e) => {
                self.panel.error = e;
                return;
            }
        };
        self.panel.validated = Some(v.clone());
        v["dryRun"] = json!(true);
        self.dispatch(Stage::Validate, "workspace".into(), Some(v))
    }
    pub fn confirm_action(&mut self) {
        if self.panel.pending.is_some() {
            return;
        }
        match self.panel.confirm.take() {
            Some(Confirm::Discard) => self.panel = Panel::default(),
            Some(Confirm::Reload) => self.panel_load(),
            Some(Confirm::DeleteChat) => self.chat_request("delete"),
            Some(Confirm::Apply) => {
                let Some(v) = self.panel.validated.take() else {
                    return;
                };
                if self.panel.payload().ok().as_ref() != Some(&v) {
                    self.panel.error = "Input changed. Validate again.".into();
                    return;
                }
                if self.panel.page != Create {
                    let t = &self.panel.target;
                    if !self.inspected().item().is_some_and(|item| {
                        item.uid == t["uid"]
                            && item.key == self.panel.key()
                            && self.inspected().current().kind.3 == self.panel.kind()
                    }) {
                        self.panel.error = "Selection changed. Reopen the resource.".into();
                        return;
                    }
                }
                self.dispatch(Stage::Commit, "workspace".into(), Some(v))
            }
            None => {}
        }
    }
    pub fn forward(&mut self) {
        let f = &self.panel;
        if f.page != Forward {
            return;
        }
        let remote = f.first.text.trim().parse::<u16>().ok().filter(|&x| x > 0);
        let local = if f.second.text.trim().is_empty() {
            Some(0)
        } else {
            f.second.text.trim().parse::<u16>().ok()
        };
        let (Some(remote), Some(local)) = (remote, local) else {
            self.panel.error =
                "Use ports 1–65535. Leave the local port blank for automatic assignment.".into();
            return;
        };
        if !self
            .inspected()
            .item()
            .is_some_and(|i| i.uid == f.target["uid"] && i.key == f.key())
        {
            self.panel.error = "The selected resource changed.".into();
            return;
        }
        let (group, body) = match f.kind() {
            "Service" => ("services", json!({"port":remote,"localPort":local})),
            "Pod" => ("pods", json!({"remotePort":remote,"localPort":local})),
            _ => return,
        };
        let path = format!(
            "cluster/{}/{}/{}/portforward?cluster={}&uid={}",
            group,
            enc(f.ns()),
            enc(f.name()),
            enc(&f.cluster),
            enc(val(&f.target, "uid"))
        );
        self.dispatch(Stage::Port, path, Some(body))
    }
    pub fn panel_response(&mut self, id: u64, res: Response) {
        if self.palette_response(id, &res) || self.topology_picker_response(id, &res) {
            return;
        }
        if self.panel.page == Appearance && self.panel.updates.state == updates::State::Checking(id)
        {
            self.panel.updates.receive(id, res);
            return;
        }
        if self.inline_forward_result(id, &res) || self.health_response(id, &res) {
            return;
        }
        if self.report_link_result(id, &res) {
            return;
        }
        if self.panel.page == GitOps && self.panel.gitops.poll == Some(id) {
            self.panel.gitops.poll = None;
            self.gitops_result(Stage::Read, res, true);
            return;
        }
        if self.panel.page == Postgres && self.panel.cnpg.poll == Some(id) {
            self.panel.cnpg.poll = None;
            self.pg_result(Stage::Read, res, true);
            return;
        }
        if self.panel.page == Overview && self.panel.argo.poll == Some(id) {
            self.argo_overview_result(res);
            return;
        }
        if self.panel.page == Catalog && self.panel.argo.poll == Some(id) {
            self.receive_application_tree(res);
            return;
        }
        if self.panel.page == Argo && self.panel.argo.poll == Some(id) {
            self.argo_background_result(res);
            return;
        }
        if self.panel.page == Network && self.network_targets_response(id, &res) {
            return;
        }
        let Some((token, stage)) = self.panel.pending else {
            return;
        };
        if token != id {
            return;
        }
        self.panel.pending = None;
        if self.desk.current().cluster != self.panel.cluster {
            self.panel = Panel::default();
            return;
        }
        if self.panel.page == Actions && self.panel.node.active() {
            self.node_result(stage, res);
            return;
        }
        if self.panel.page == Chat
            && stage == Stage::Read
            && let Some(link) = self.panel.diagnosis_log.take()
        {
            self.diagnosis_log_result(link, res);
            return;
        }
        let question = self.panel.cluster_question.take();
        if matches!(self.panel.page, Changes | Incidents) && stage == Stage::Read {
            return self.changes_result(res);
        }
        if self.panel.page == Network {
            if stage == Stage::Port {
                self.forward_updated(res);
                return;
            }
            if stage == Stage::Read && self.resolving_forward(&res) {
                return;
            }
            if stage == Stage::Read && self.panel.section == "cluster/portforwards" {
                self.panel.network.forwards.registry_token = id;
            }
        }
        if self.panel.page == Network
            && (stage == Stage::Read
                || (stage == Stage::Commit
                    && self.panel.section == "network/probe"
                    && self.panel.network.review.is_some()))
        {
            self.network_response(res);
            return;
        }
        if matches!(self.panel.page, FinOps | Rightsizing) && stage == Stage::Read {
            self.panel.cost_result(res);
            return;
        }
        if self.panel.page == GitOps {
            self.gitops_result(stage, res, false);
            return;
        }
        if self.panel.page == Postgres {
            self.pg_result(stage, res, false);
            return;
        }
        if self.panel.page == Argo {
            self.argo_response(stage, res);
            return;
        }
        if self.panel.page == Spaces
            && stage == Stage::Read
            && self.panel.space.review.accepts_result()
        {
            self.space_review_result(res);
            return;
        }
        if self.panel.page == Create && stage == Stage::Read {
            self.yaml_resource_response(res);
            return;
        }
        let v = match res {
            Err(msg) => {
                self.panel.error = msg;
                self.panel.port_queue.clear();
                return;
            }
            Ok(v) => v,
        };
        match stage {
            _ if self.panel.page == Helm => self.helm_result(stage, v),
            _ if self.panel.page == Bulk => self.bulk_response(stage, v),
            _ if self.panel.page == Compare => self.compare_response(v),
            Stage::Read if self.panel.page == Spaces && v["programs"].is_array() => {
                self.panel.space.programs = v;
                self.panel.space.chooser = true;
                self.panel.space.select_machine = false;
                self.panel.space.program.clear();
            }
            Stage::Read if self.panel.page == Settings => {
                self.panel.first = TextEdit::new(val(&v, "mimirTenant"));
                self.panel.second = TextEdit::new(val(&v, "mimirNamespace"));
                self.panel.doc = TextEdit::new(val(&v, "mimirService"));
                self.panel.loaded = true;
                self.panel.data = v
            }
            Stage::Read if self.panel.page == Edit => {
                if v["uid"] != self.panel.target["uid"] || !v["yaml"].is_string() {
                    self.panel.error = "The resource was replaced. Reopen it from the list.".into();
                    return;
                }
                self.panel.target["resourceVersion"] = v["version"].clone();
                self.panel.original = val(&v, "yaml").to_owned();
                self.panel.doc = TextEdit::new(&self.panel.original);
                self.panel.doc.set_caret(0);
                self.panel.yaml = yaml::State::default();
                self.yaml_changed();
                self.panel.loaded = true
            }
            Stage::Read | Stage::Conversation if self.panel.page == Chat => {
                let f = &mut self.panel;
                if stage == Stage::Conversation && f.history {
                    // A change to another history entry must leave the open draft intact.
                    f.data["chats"] = v["chats"].clone();
                    let id = if v["chat"].is_null() {
                        &f.chat_delete
                    } else {
                        &f.chat_rename
                    };
                    if !id.is_empty() && *id == f.focus {
                        f.data["chat"] = v["chat"].clone();
                        f.sync_proposals();
                        if v["chat"].is_null() {
                            f.focus.clear();
                            f.first = TextEdit::default();
                        }
                    }
                    f.chat_delete.clear();
                    f.chat_rename.clear();
                    f.error.clear();
                    return;
                }
                let previous = &f.data["chat"];
                let next = &v["chat"];
                let same_exchange = !f.focus.is_empty()
                    && f.focus == val(previous, "id")
                    && f.focus == val(next, "id")
                    && previous["cluster"] == f.cluster
                    && next["cluster"] == f.cluster
                    && previous["mode"] == next["mode"]
                    && previous["noMcp"] == next["noMcp"]
                    && previous["agentId"] == next["agentId"]
                    && list(previous, "messages").len() == list(next, "messages").len()
                    && list(previous, "messages")
                        .iter()
                        .zip(list(next, "messages"))
                        .all(|(a, b)| {
                            !val(a, "id").is_empty() && a["id"] == b["id"] && a["role"] == b["role"]
                        });
                // A stream update changes text, events and timing within an existing turn.
                // Keep its activity disclosures open, but revoke stale proposal previews.
                if !same_exchange {
                    f.chat_expanded.clear();
                }
                if stage == Stage::Conversation {
                    f.proposal_draft = None;
                    f.first = TextEdit::default();
                    f.focus = val(&v["chat"], "id").into();
                    f.target = Value::Null;
                    f.chat_preview = false;
                    f.chat_hide_cluster = false;
                    f.log_attachment = Value::Null;
                    f.network_attachment = Value::Null;
                }
                if let Some(agent) = v["chat"]["agentId"].as_str() {
                    f.agent = agent.into();
                } else if !list(&v, "agents")
                    .iter()
                    .any(|a| a["available"] == true && a["id"] == f.agent)
                {
                    f.agent = list(&v, "agents")
                        .iter()
                        .find(|a| a["available"] == true)
                        .map(|a| val(a, "id").to_owned())
                        .unwrap_or_default();
                }
                f.data = v;
                f.sync_proposals();
                if !self.demo
                    && stage == Stage::Read
                    && f.focus.is_empty()
                    && f.target.is_null()
                    && f.data["chat"].is_null()
                    && !f.agent.is_empty()
                    && !f.history
                    && question.is_some_and(|(token, text)| token == id && text == f.first.text)
                {
                    self.chat_request("send")
                }
            }
            Stage::Conversation => (),
            Stage::Read
                if self.panel.page == Metrics
                    && !matches!(self.panel.metric.as_str(), "cpu" | "memory")
                    && val(&v, "unit").is_empty() =>
            {
                self.panel.data = Value::Null;
                self.panel.error =
                    "This provider has no network or disk samples. Select CPU or memory.".into()
            }
            Stage::Read => self.panel.data = v,
            Stage::Validate => {
                self.panel.review = list(&v, "items")
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect();
                self.panel.confirm = Some(Confirm::Apply)
            }
            Stage::Commit if self.panel.page == Spaces => {
                if v["created"] == true {
                    self.panel.second = TextEdit::default();
                    self.panel.doc = TextEdit::default();
                    self.panel.filter = TextEdit::default();
                    self.panel.space = SpaceForm::default();
                }
                self.panel.space.rename = None;
                self.panel.space.title = TextEdit::default();
                self.panel_load();
            }
            Stage::Commit => {
                let name = self.panel.page.title();
                let page = self.panel.page;
                self.panel = Panel::default();
                if page != Create && page != Delete && self.inspected().item().is_some() {
                    self.inspected_mut().reload()
                }
                self.grid.sidebar.refresh();
                self.notice = Some(format!("{name} succeeded."));
            }
            Stage::Port => {
                self.forwards.invalidate();
                self.open_forwards()
            }
        }
    }
    pub fn panel_key(&mut self, e: &rune::KeyEvent) -> bool {
        if self.network_namespace_key(&e.key, None) {
            return true;
        }
        if self.panel.page == Network
            && let Some(action @ ("app.split" | "app.stack" | "app.close")) =
                self.bindings.resolve("app.", e)
        {
            if self.network_locked() {
                return true;
            }
            let pane = self.panel.network.pane;
            match (action, pane) {
                ("app.close", Some(id)) => self.close_network(id),
                ("app.close", None) => self.panel_close(),
                (_, Some(id)) => self.split(id, action == "app.stack"),
                (_, None) => self.pin_network(Some(action == "app.stack")),
            }
            return true;
        }
        if self.panel.page == Network
            && self.panel.network.tab == network::Tab::Forwards
            && e.key == Key::Escape
        {
            let n = &mut self.panel.network;
            if n.forwards.menu {
                n.forwards.menu = false;
                return true;
            }
            if n.forwards.confirm {
                n.forwards.confirm = false;
                return true;
            }
            if let Some(form) = n.forwards.form.as_mut() {
                if !form.key(e, &n.targets) {
                    self.cancel_forward_form();
                }
                return true;
            }
        }
        if self.panel.page == Network && self.panel.network.review.is_some() {
            if e.key == Key::Escape {
                self.panel_close();
                return true;
            }
            return e.is_command('r') || e.is_command('s');
        }
        if self.panel.page == Chat && self.panel.diagnosis && e.is_command('j') {
            self.panel.diagnosis = false;
            return true;
        }
        if self.panel.node.active() {
            if e.key == Key::Escape {
                if self.panel.node.effects_open {
                    self.panel.node.effects_open = false;
                } else {
                    self.panel_close();
                }
                return true;
            }
            return e.is_command('r') || e.is_command('s');
        }
        if self.panel.page.editor()
            && self.panel.confirm.is_none()
            && self.panel.pending.is_none()
            && self.yaml_key(e)
        {
            return true;
        }
        if self.panel.console.is_some() && e.is_command('w') {
            if !self.panel.close_terminal(self.panel.terminals.focus) {
                self.panel_close();
            }
            return true;
        }
        // The Spaces pane handles terminal keys only while the screen owns
        // focus. Its menu, search field and toolbar must never send input.
        if self.panel.page == Spaces && self.panel.console.is_some() {
            return false;
        }
        if let Some(t) = self.panel.console.as_mut() {
            if t.key(e) {
                return true;
            }
        }
        if e.key == Key::Escape {
            self.panel_close();
            return true;
        }
        if self.panel.confirm.is_some() {
            return true;
        }
        if e.is_command('s') && self.panel.page == Helm && self.panel.section == "edit" {
            self.helm_review("upgrade", 0);
            return true;
        }
        if e.is_command('s') && self.panel.page.editor() {
            self.validate_action();
            return true;
        }
        if e.is_command('r') && self.panel.page != Create {
            self.panel_refresh();
            return true;
        }
        false
    }
}
fn demo(s: &Workspace) -> Value {
    match s.panel.page {
        Access => {
            json!({"subjects":[{"subject":{"kind":"ServiceAccount","namespace":"shop","name":"checkout"},"bindings":2,"exists":true}]})
        }
        Spaces => json!({"terminals":[]}),
        Settings => json!({}),
        Overview => {
            json!({"resourceCounts":{"core:pods":13,"apps:deployments":7,"apps:statefulsets":2,"apps:daemonsets":1,"core:services":4},"clusterInfo":{"nodeCount":4},"podStatus":{"running":13},"nodeStatus":{"ready":4}})
        }
        Catalog if s.panel.target.is_null() => {
            json!([{"name":"pods","kind":"Pod","namespaced":true,"version":"v1","verbs":["list"]},{"name":"nodes","kind":"Node","version":"v1","namespaced":false,"verbs":["list"]}])
        }
        Catalog if s.panel.kind() == "Pod" => {
            let mut items: Vec<_> = s
                .desk
                .inventory
                .rows
                .values()
                .filter(|v| s.panel.namespace.is_empty() || v.ns == s.panel.namespace)
                .map(|v| json!({"name":v.name,"namespace":v.ns,"uid":v.uid,"resourceVersion":v.rv}))
                .collect();
            items.sort_by_key(|v| val(v, "name").to_owned());
            json!({"items":items})
        }
        Catalog => json!({"items":[{"name":"demo-node","uid":"demo","resourceVersion":"42"}]}),
        Metrics => {
            let samples: Vec<_> = (0..60)
                .map(|n| ((n * 17) % 19 + 12) as f64 / 100.)
                .collect();
            let labels: Vec<_> = (1..=60).map(|n| format!("Demo sample {n}")).collect();
            json!({"values":samples,"labels":labels,"unit":"demo units"})
        }
        Events => {
            json!({"events":[{"namespace":"shop","name":"checkout-api-756bc8fc45-qw6vz","type":"Warning","reason":"BackOff","message":"Back-off restarting failed container api","count":7}]})
        }
        Network => Value::Null,
        Issues => {
            json!({"issues":[{"severity":"warning","title":"Container restarted","resource":{"kind":"Pod","namespace":"shop","name":"checkout-api"},"message":"Back-off restarting failed container api","hint":"Check the previous container log."}]})
        }
        Upgrade => {
            let target = if s.panel.namespace.is_empty() {
                "1.32"
            } else {
                &s.panel.namespace
            };
            json!({"currentVersion":"1.31","targetVersion":target,"availableTargets":["1.32","1.33","1.34"],"path":["1.31",target],
                "summary":{"blockers":1,"warnings":0,"ok":2,"verdict":"blocked"},"checks":[{"id":"api","label":"API discovery","status":"ok","detail":"Built-in APIs examined"}],
                "apis":[{"kind":"Deployment","apiVersion":"extensions/v1beta1","replacement":"apps/v1","severity":"blocker","removedIn":"1.16","alreadyRemoved":true,
                "message":"The saved manifest references a removed API.","hint":"Update the source manifest.","resources":[{"name":"checkout","namespace":"shop","kind":"Deployment","apiVersion":"extensions/v1beta1","liveApiVersion":"apps/v1","source":"last-applied"}]}]})
        }
        Certificates => {
            json!({"data":{"certificates":[{"id":"shop/checkout-tls","notAfter":"2027-01-09T12:00:00Z","notBefore":"2026-10-10T12:00:00Z","sans":["checkout.example.org"],"status":"warning","daysLeft":18,"commonName":"checkout.example.org","owner":{"name":"checkout-tls","namespace":"shop","kind":"Secret"},"issuer":"Demo CA","source":"secret"}]}})
        }
        Helm if s.panel.focus.is_empty() => {
            json!([{"name":"checkout","namespace":"shop","chart":"shop-chart","chartVersion":"1.0.0","revision":2,"status":"deployed"}])
        }
        Helm if s.panel.section == "edit" => json!({"yaml":"replicas: 2\n"}),
        Helm if s.panel.section == "detail" => s.panel.helm.release.clone(),
        Helm if s.panel.section == "values" => json!({"replicas":2}),
        Helm => {
            json!({"entries":[{"revision":2,"status":"deployed","chart":"shop-chart"},{"revision":1,"status":"superseded","chart":"shop-chart"}],"manifest":"# Offline demo","replicas":2})
        }
        Topology if s.panel.namespace.is_empty() && s.panel.target.is_null() => {
            json!({"namespaces":[{"namespace":"shop","health":"warning","pods":{"healthy":8,"warning":1}},{"namespace":"platform","health":"healthy","pods":{"healthy":3}},{"namespace":"monitoring","health":"healthy","pods":{"healthy":1}}]})
        }
        Topology => {
            let ns = &s.panel.namespace;
            if ns == "shop" {
                let mut graph = fixture::DATA["topology"].clone();
                if !s.panel.target.is_null()
                    && !s.panel.expand_neighbors
                    && s.panel.graph.expanded.is_empty()
                {
                    let focus = format!("{}/{}/{}", s.panel.kind(), s.panel.ns(), s.panel.name());
                    let mut visible = std::collections::BTreeSet::from([focus.clone()]);
                    graph["edges"].as_array_mut().unwrap().retain(|edge| {
                        let a = val(edge, "source");
                        let b = val(edge, "target");
                        if a != focus && b != focus {
                            return false;
                        }
                        visible.insert(a.to_owned());
                        visible.insert(b.to_owned());
                        true
                    });
                    graph["nodes"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|node| visible.contains(val(node, "id")));
                    graph["focus"] = json!(focus);
                }
                graph
            } else {
                let nodes:Vec<_>=s.desk.inventory.rows.values().filter(|i|i.ns==*ns).map(|item|json!({"id":format!("{}/{ns}/{}",s.desk.current().kind.3,item.name),"kind":s.desk.current().kind.3,"name":item.name,"namespace":ns,"status":item.status,"uid":item.uid})).collect();
                json!({"nodes":nodes,"edges":[]})
            }
        }
        _ => Value::Null,
    }
}
