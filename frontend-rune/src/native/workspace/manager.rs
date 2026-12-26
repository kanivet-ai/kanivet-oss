//! Cluster picker. Cloud jobs and aliases live in memory, outside workspace checkpoints.
use super::*;
use engine::{Method, Request, Response, enc};
use inventory::{list, val};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[path = "reconnect.rs"]
mod reconnect;

#[cfg(test)]
#[path = "picker_tests.rs"]
mod picker_tests;

#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    Groups,
    Assignments,
    Aliases,
    Contexts,
    Metadata,
    Statuses,
    CurrentStatus(String),
    ManualLogin(String),
    SetDisabled(String, bool),
    Change,
    Auth,
    ClusterDetails(String),
    SessionRoles(String, String),
    SetBinding(String),
    Profiles,
    Projects,
    Subscriptions,
    Imported,
    Accounts(String),
    Login(bool),
    Cancel,
    SavePortal,
    Import,
    Batch,
    Progress,
}
use Task::*;

// Retain the original request in memory so a retry always targets the
// same provider and portal, even if the user has since changed tabs.
enum LoginTarget {
    Cli {
        provider: usize,
        profile: String,
    },
    Portal {
        url: String,
        region: String,
        register: bool,
    },
}

#[derive(Default)]
pub struct GroupDrag {
    pub session: std::sync::Arc<()>,
    pub source: Option<String>,
    pub target: Option<u64>,
}

#[derive(Default)]
pub struct Manager {
    pub pending: BTreeMap<u64, Task>,
    loaded: bool,
    pub groups: Vec<Value>,
    pub assigned: Value,
    pub aliases: Value,
    providers: BTreeMap<String, String>,
    pub kubeconfigs: BTreeMap<String, String>,
    statuses: Value,
    disabled_contexts: BTreeSet<String>,
    last_current_status: Option<(String, std::time::Instant)>,
    last_status: Option<std::time::Instant>,
    pub keyboard_nav: bool,
    pointer_anchor: Option<(f32, f32)>,
    pub edit: Option<u64>,
    pub name: TextEdit,
    pub search: TextEdit,
    pub remove: Option<u64>,
    pub group_expansion: BTreeMap<u64, bool>,
    pub group_drag: GroupDrag,
    pub assign: Option<String>,
    pub alias: Option<String>,
    pub alias_text: TextEdit,
    cluster_click: Option<(String, f64)>,
    pub provider: usize,
    pub auth: Value,
    pub cluster_identity: Value,
    pub cluster_context: String,
    pub cluster_roles: BTreeMap<String, Vec<String>>,
    pub cluster_selection: Option<(String, String)>,
    pub cluster_role_menu: bool,
    pub sources: [Vec<Value>; 3],
    pub selected: [BTreeSet<String>; 3],
    pub folded_profiles: BTreeSet<String>,
    pub expanded_sessions: BTreeSet<String>,
    pub accounts: BTreeMap<String, Vec<Value>>,
    pub chosen: BTreeMap<String, BTreeSet<String>>,
    pub add_sso: bool,
    pub portal: TextEdit,
    pub portal_menu: Option<String>,
    pub portal_label: TextEdit,
    pub portal_confirm: Option<bool>,
    pub region: TextEdit,
    pub region_choice: Option<usize>,
    pub job: Option<(bool, Value)>,
    login_target: Option<LoginTarget>,
    pub login_failure: String,
    pub copied_until: Option<f64>,
    pub results: Vec<Value>,
    pub discovered_at: Option<u64>,
    pub cache: Value,
    pub roles: BTreeMap<String, String>,
    pub role_choice: Option<(usize, usize)>,
    pub imported: BTreeSet<String>,
    pub importing: Option<Vec<Value>>,
    pub batch: String,
    pub import_ids: BTreeSet<String>,
    pub batch_completed: usize,
    pub message: String,
    pub error: String,
    running: BTreeMap<u64, Value>,
    queue: VecDeque<Value>,
}
// Keep order and optgroup names in sync with CloudDiscovery's AWSRegionSelect.
pub const REGIONS: &[(&str, &str, &str)] = &[
    ("US", "us-east-1", "N. Virginia"),
    ("US", "us-east-2", "Ohio"),
    ("US", "us-west-1", "N. California"),
    ("US", "us-west-2", "Oregon"),
    ("Canada", "ca-central-1", "Central"),
    ("Canada", "ca-west-1", "Calgary"),
    ("South America", "sa-east-1", "São Paulo"),
    ("Europe", "eu-west-1", "Ireland"),
    ("Europe", "eu-west-2", "London"),
    ("Europe", "eu-west-3", "Paris"),
    ("Europe", "eu-central-1", "Frankfurt"),
    ("Europe", "eu-central-2", "Zurich"),
    ("Europe", "eu-north-1", "Stockholm"),
    ("Europe", "eu-south-1", "Milan"),
    ("Europe", "eu-south-2", "Spain"),
    ("Asia Pacific", "ap-northeast-1", "Tokyo"),
    ("Asia Pacific", "ap-northeast-2", "Seoul"),
    ("Asia Pacific", "ap-northeast-3", "Osaka"),
    ("Asia Pacific", "ap-southeast-1", "Singapore"),
    ("Asia Pacific", "ap-southeast-2", "Sydney"),
    ("Asia Pacific", "ap-southeast-3", "Jakarta"),
    ("Asia Pacific", "ap-southeast-4", "Melbourne"),
    ("Asia Pacific", "ap-southeast-5", "Malaysia"),
    ("Asia Pacific", "ap-southeast-6", "New Zealand"),
    ("Asia Pacific", "ap-southeast-7", "Thailand"),
    ("Asia Pacific", "ap-south-1", "Mumbai"),
    ("Asia Pacific", "ap-south-2", "Hyderabad"),
    ("Asia Pacific", "ap-east-1", "Hong Kong"),
    ("Asia Pacific", "ap-east-2", "Taipei"),
    ("Middle East", "me-south-1", "Bahrain"),
    ("Middle East", "me-central-1", "UAE"),
    ("Africa", "af-south-1", "Cape Town"),
    ("Israel", "il-central-1", "Tel Aviv"),
    ("Mexico", "mx-central-1", "Central"),
];
pub const PROVIDERS: [&str; 3] = ["aws", "gcp", "azure"];

#[derive(Debug, PartialEq)]
pub struct ContextName<'a> {
    pub provider: &'a str,
    pub name: &'a str,
    pub region: &'a str,
}
fn virtual_context(context: &str) -> Option<(&str, &str)> {
    let (parent, name) = context.strip_prefix("vcluster:")?.rsplit_once(':')?;
    let (host, ns) = parent.rsplit_once(':')?;
    (!host.is_empty() && !ns.is_empty() && !name.is_empty()).then_some((host, name))
}
impl Manager {
    // Match parseClusterName in the Electron renderer. Display names must never
    // be used as kubeconfig identities (two accounts may share the same name).
    pub fn parse<'a>(&'a self, context: &'a str) -> ContextName<'a> {
        if let Some((_, name)) = virtual_context(context) {
            return ContextName {
                provider: "vcluster",
                name,
                region: "",
            };
        }
        if let Some(raw) = context.strip_prefix("arn:aws:eks:")
            && let Some((region, rest)) = raw.split_once(':')
            && let Some((account, name)) = rest.split_once(":cluster/")
            && !region.is_empty()
            && !account.is_empty()
            && !account.contains(':')
            && !name.is_empty()
        {
            return ContextName {
                provider: "aws",
                name,
                region,
            };
        }
        if let Some(raw) = context.strip_prefix("gke_")
            && let Some((project, rest)) = raw.split_once('_')
            && let Some((region, name)) = rest.split_once('_')
            && !region.is_empty()
            && !project.is_empty()
            && !name.is_empty()
        {
            return ContextName {
                provider: "gcp",
                name,
                region,
            };
        }
        let provider = self
            .providers
            .get(context)
            .map(String::as_str)
            .filter(|v| PROVIDERS.contains(v))
            .unwrap_or_else(|| {
                if context.to_ascii_lowercase().contains("aks") || context.contains("azure") {
                    "azure"
                } else {
                    "other"
                }
            });
        ContextName {
            provider,
            name: context,
            region: "",
        }
    }
    pub fn group_name(&self, context: &str) -> &str {
        let id = self.group(context);
        if id == 0 {
            return "";
        }
        self.groups
            .iter()
            .find(|r| r["id"] == id)
            .map_or("", |r| val(r, "name"))
    }
    // Quick Find intentionally shows the short name. Manage Groups expands
    // a virtual context to its host and guest unless the user supplied an alias.
    pub fn member_name(&self, context: &str) -> String {
        if let Some(alias) = self.aliases[context].as_str().filter(|v| !v.is_empty()) {
            return alias.to_owned();
        }
        if let Some((host, name)) = virtual_context(context) {
            return format!("{} › {name}", self.parse(host).name);
        }
        self.parse(context).name.to_owned()
    }
    pub fn member_metadata<'a>(&'a self, context: &'a str) -> (&'a str, &'a str) {
        let parsed = self.parse(context);
        let status = self.status(context);
        let provider = val(status, "provider");
        let region = val(status, "region");
        (
            if PROVIDERS.contains(&provider) {
                provider
            } else {
                parsed.provider
            },
            if region.is_empty() {
                parsed.region
            } else {
                region
            },
        )
    }
    pub fn member_has_alias(&self, context: &str) -> bool {
        self.aliases[context].as_str().is_some_and(|alias| {
            !alias.is_empty() && alias != context && alias != self.parse(context).name
        })
    }
    fn clear_group_view(&mut self) {
        self.cluster_click = None;
        self.group_drag = GroupDrag::default();
        self.search = TextEdit::default();
        self.edit = None;
        self.name = TextEdit::default();
        self.alias = None;
        self.alias_text = TextEdit::default();
        self.remove = None;
        self.assign = None;
        self.group_expansion.clear();
    }
    pub fn status(&self, context: &str) -> &Value {
        &self.statuses[context]
    }
    pub fn keyboard(&mut self, active: bool) {
        self.keyboard_nav = active;
        self.pointer_anchor = None;
    }
    pub fn accepts_pointer(&mut self, x: f32, y: f32) -> bool {
        if self.keyboard_nav {
            let (ax, ay) = *self.pointer_anchor.get_or_insert((x, y));
            if (ax - x).abs() <= 5. && (ay - y).abs() <= 5. {
                return false;
            }
            self.keyboard(false);
        }
        true
    }
    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
    pub fn last_discovered(&self) -> Option<String> {
        let elapsed = Self::now().saturating_sub(self.discovered_at?);
        Some(match elapsed {
            0..60 => "just now".into(),
            60..3600 => format!("{}m ago", elapsed / 60),
            3600..86400 => format!("{}h ago", elapsed / 3600),
            _ => format!("{}d ago", elapsed / 86400),
        })
    }
    // Persist only fields needed to identify, display and explicitly import a result.
    // Auth jobs, account tokens, endpoints, tags and raw provider errors stay out.
    fn cached_row(r: &Value) -> Option<Value> {
        if !PROVIDERS.contains(&val(r, "provider"))
            || val(r, "id").is_empty()
            || val(r, "name").is_empty()
        {
            return None;
        }
        let mut row = json!({});
        for k in [
            "provider",
            "id",
            "name",
            "region",
            "projectId",
            "accountId",
            "resourceGroup",
            "profile",
            "status",
            "version",
        ] {
            if let Some(text) = r[k].as_str() {
                row[k] = json!(text)
            }
        }
        let url = val(r, "ssoStartUrl");
        if !url.is_empty() {
            if !url.starts_with("https://") || url.contains(['?', '#', '@']) {
                return None;
            }
            row["ssoStartUrl"] = json!(url);
        }
        for k in ["accessChecked", "hasAccess"] {
            if let Some(flag) = r[k].as_bool() {
                row[k] = json!(flag)
            }
        }
        row["availableRoles"] = json!(
            list(r, "availableRoles")
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
        );
        Some(row)
    }
    pub fn cache_results(&mut self, time: u64) {
        self.discovered_at = Some(time);
        let rows: Vec<_> = self.results.iter().filter_map(Self::cached_row).collect();
        let data = json!({"at":time,"rows":rows});
        self.cache = if data.to_string().len() <= 1024 * 1024 {
            data
        } else {
            Value::Null
        };
    }
    pub fn restore_results(&mut self, cache: &Value) {
        let Some(at) = cache["at"].as_u64() else {
            return;
        };
        self.results = list(cache, "rows")
            .iter()
            .filter_map(Self::cached_row)
            .collect();
        self.cache_results(at);
    }

    pub fn session_usable(session: &Value) -> bool {
        match val(session, "state") {
            "active" | "refreshable" => true,
            "expired" | "signed_out" => false,
            _ => session["isValid"] == true,
        }
    }

    pub fn session_status(session: &Value) -> String {
        match val(session, "state") {
            "refreshable" => "Renewing…".into(),
            "expired" => "Expired · sign in".into(),
            _ if !Self::session_usable(session) => "Not signed in".into(),
            _ if session["refreshable"] == true => "renews automatically".into(),
            _ => {
                let Some(exp) = session["expiresAt"].as_u64() else {
                    return "Signed in".into();
                };
                let seconds = (exp / 1000).saturating_sub(Self::now());
                let hours = seconds / 3600;
                let minutes = seconds / 60 % 60;
                match seconds {
                    0 => "expired".into(),
                    1..3600 => format!("{}m left", minutes.max(1)),
                    3600..86400 => format!("{hours}h {minutes}m left"),
                    _ => format!("{}d {}h left", hours / 24, hours % 24),
                }
            }
        }
    }

    fn valid_portal(auth: &Value, url: &str) -> bool {
        list(&auth["aws"], "sessions")
            .iter()
            .any(|r| r["startUrl"] == url && Self::session_usable(r))
    }

    pub fn toggle_accounts(&mut self, url: &str) {
        let Some(accounts) = self.accounts.get(url) else {
            return;
        };
        let selected = self.chosen.entry(url.into()).or_default();
        if selected.len() == accounts.len() {
            selected.clear()
        } else {
            *selected = accounts
                .iter()
                .map(|r| val(r, "accountId").to_owned())
                .collect();
        }
    }

    fn profiles(&mut self, source: &Value) {
        self.sources[0] = list(source, "profiles").to_vec();
        self.sources[0].sort_by_cached_key(|r| val(r, "name").to_lowercase());
        self.refresh_scopes(0)
    }

    fn refresh_scopes(&mut self, provider: usize) {
        let key = if provider == 0 { "name" } else { "id" };
        let rows = &self.sources[provider];
        let selected = &mut self.selected[provider];
        selected.retain(|scope| rows.iter().any(|r| val(r, key) == scope));
        if provider != 0 && selected.is_empty() {
            if let Some(first) = rows
                .first()
                .map(|r| val(r, key))
                .filter(|id| !id.is_empty())
            {
                selected.insert(first.into());
            }
        }
    }

    pub fn login_title(&self) -> &'static str {
        match self.login_target {
            Some(LoginTarget::Cli { provider: 1, .. }) => "Finish signing in with gcloud",
            Some(LoginTarget::Cli { provider: 2, .. }) => "Finish signing in with Azure CLI",
            Some(LoginTarget::Cli { .. }) => "Finish signing in with AWS CLI",
            _ => "Approve the sign-in in your browser",
        }
    }

    pub fn dismiss_login(&mut self) {
        self.login_failure.clear();
        self.login_target = None;
        self.copied_until = None;
    }

    pub fn reset(&mut self) {
        self.clear_group_view();
        if self.busy() {
            self.error = "Backend restarted. Refresh to check the operation.".into();
        }
        self.pending.clear();
        self.running.clear();
        self.queue.clear();
        self.loaded = false;
        self.statuses = Value::Null;
        self.last_current_status = None;
        self.last_status = None;
        self.providers.clear();
        self.kubeconfigs.clear();
        self.job = None;
        self.dismiss_login();
        self.batch.clear();
        self.import_ids.clear();
        self.role_choice = None;
        self.importing = None;
    }
    pub fn busy(&self) -> bool {
        self.pending.values().any(|a| {
            matches!(
                a,
                Change | Import | Batch | Login(_) | Cancel | SavePortal | SetBinding(_)
            )
        }) || !self.batch.is_empty()
            || self.job.is_some()
    }
    pub fn discovering(&self) -> bool {
        !self.running.is_empty() || !self.queue.is_empty()
    }
    pub fn caption<'a>(&'a self, context: &'a str) -> &'a str {
        self.aliases[context]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| self.parse(context).name)
    }
    pub fn sort_name<'a>(&'a self, context: &'a str) -> &'a str {
        self.aliases[context]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or(context)
    }
    pub fn group(&self, context: &str) -> u64 {
        self.assigned[context].as_u64().unwrap_or_default()
    }
    pub fn imported(&self, r: &Value) -> bool {
        r["isImported"] == true
            || self.imported.contains(val(r, "id"))
            || self.imported.contains(val(r, "name"))
            || self.imported.contains(&format!("eks-{}", val(r, "name")))
    }
    pub fn importable(&self, r: &Value) -> bool {
        !self.imported(r) && !(r["accessChecked"] == true && r["hasAccess"] == false)
    }
    pub fn role<'a>(&'a self, row: &'a Value) -> Option<&'a str> {
        let options = list(row, "availableRoles");
        self.roles
            .get(val(row, "id"))
            .map(String::as_str)
            .filter(|role| options.iter().any(|r| r.as_str() == Some(role)))
            .or_else(|| options.first()?.as_str())
    }

    pub fn choose_role(&mut self, index: usize, choice: usize) {
        self.role_choice = None;
        let Some(row) = self.results.get(index) else {
            return;
        };
        if self.imported(row) || self.busy() {
            return;
        }
        if let Some(role) = row["availableRoles"][choice].as_str() {
            self.roles.insert(val(row, "id").into(), role.into());
        }
    }

    fn import_progress(&mut self, job: &Value) {
        self.batch_completed = job["completed"].as_u64().unwrap_or_default() as usize;
        if job["inProgress"] == true {
            return;
        }
        let mut successful = BTreeSet::new();
        let mut errors = Vec::new();
        for r in list(job, "results") {
            if r["success"] == true {
                successful.insert(val(r, "clusterId"));
            } else {
                errors.push(format!("{} · {}", val(r, "name"), val(r, "error")));
            }
        }
        let failed = job["failed"].as_u64().unwrap_or_default();
        let count = job["successful"]
            .as_u64()
            .unwrap_or(successful.len() as u64);
        for row in &mut self.results {
            let id = val(row, "id");
            if self.import_ids.contains(id) && (failed == 0 || successful.contains(id)) {
                row["isImported"] = json!(true);
            }
        }
        self.batch.clear();
        self.import_ids.clear();
        self.message = format!("Successfully imported {count} cluster(s)");
        if failed > 0 {
            self.error = if errors.is_empty() {
                format!("{failed} cluster(s) failed")
            } else {
                errors.join("\n")
            };
        }
    }

    fn import_request(&self, r: &Value) -> Value {
        let mut req = json!({"clusterId":r["id"]});
        for k in [
            "provider",
            "name",
            "region",
            "accountId",
            "projectId",
            "resourceGroup",
            "profile",
            "ssoStartUrl",
        ] {
            if let Some(v) = r[k].as_str() {
                req[k] = json!(v)
            }
        }
        if let Some(role) = self.role(r) {
            req["ssoRoleName"] = json!(role)
        }
        req
    }
}
pub struct QuickRow {
    pub context: String,
    // Render disabled results in their normal position while skipping them
    // during keyboard navigation and never treating one as the active row.
    pub choice: Option<usize>,
}
impl Workspace {
    pub fn quick_rows(&self) -> Vec<QuickRow> {
        let q = self.desk.filter.text.to_lowercase();
        let m = &self.manager;
        let mut choices: Vec<_> = self
            .desk
            .clusters
            .iter()
            .filter(|name| {
                q.is_empty()
                    || name.to_lowercase().contains(&q)
                    || m.caption(name).to_lowercase().contains(&q)
                    || m.group_name(name).to_lowercase().contains(&q)
            })
            .collect();
        choices.sort_by_cached_key(|name| {
            let opened = self.desk.tabs.iter().any(|tab| &tab.cluster == *name);
            let healthy = self.connected(name) == Some(true);
            (!opened, !healthy, m.sort_name(name).to_lowercase())
        });
        let mut next = 0;
        choices
            .into_iter()
            .map(|name| {
                let choice = (!m.context_disabled(name)).then(|| {
                    let index = next;
                    next += 1;
                    index
                });
                QuickRow {
                    context: name.clone(),
                    choice,
                }
            })
            .collect()
    }
    pub fn quick_choices(&self) -> Vec<String> {
        self.quick_rows()
            .into_iter()
            .filter_map(|row| row.choice.map(|_| row.context))
            .collect()
    }
    pub fn connected(&self, name: &str) -> Option<bool> {
        if self.manager.context_disabled(name) {
            return Some(false);
        }
        self.manager.status(name)["healthy"].as_bool().or_else(|| {
            if self.demo
                || (self.desk.current().cluster == name
                    && self.desk.ready
                    && self.desk.inventory.live)
            {
                Some(true)
            } else {
                None
            }
        })
    }
    fn cached_statuses(&mut self) {
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.picker != Some(Picker::Cluster)
            || self.picker_page == 2
            || self.desk.clusters.is_empty()
            || self
                .manager
                .last_status
                .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
        {
            return;
        }
        self.manager.last_status = Some(std::time::Instant::now());
        // The picker must never initiate authentication or probe inactive clusters.
        self.manage(
            Statuses,
            Method::Post,
            "clusters/status/batch",
            json!({"clusters":self.desk.clusters,"cachedOnly":true}),
        );
    }
    // A name can be opened or renamed. Wait for the OS double-click interval
    // only on that text, so the first press cannot dismiss the entire picker.
    pub fn cluster_name_press(&mut self, context: &str, tx: &mut rune::Tx) {
        if tx.press_clicks() == 0 {
            self.open_member(context);
        } else if tx.press_clicks() == 2
            && self
                .manager
                .cluster_click
                .as_ref()
                .is_some_and(|(key, _)| key == context)
        {
            self.edit_alias(context);
        } else {
            let due = tx.clock() + tx.double_click_interval();
            self.manager.cluster_click = Some((context.to_owned(), due));
            tx.wake_at(due);
        }
    }

    pub fn poll_cluster_click(&mut self, clock: f64, _: &mut rune::Tx) -> bool {
        let clear_copy = self.manager.copied_until.is_some_and(|due| clock >= due);
        if clear_copy {
            self.manager.copied_until = None;
        }
        let Some((_, due)) = self.manager.cluster_click.as_ref() else {
            return clear_copy;
        };
        if clock < *due {
            return clear_copy;
        }
        let (context, _) = self.manager.cluster_click.take().unwrap();
        if self.picker_page != 1
            || self.desk.picker != Some(Picker::Cluster)
            || !self.desk.clusters.contains(&context)
            || self.manager.alias.is_some()
            || self.manager.edit.is_some()
        {
            return clear_copy;
        }
        self.open_member(&context);
        true
    }

    pub fn cancel_cluster_click(&mut self) {
        self.manager.cluster_click = None;
    }

    pub fn open_member(&mut self, context: &str) {
        self.cancel_cluster_click();
        if self.desk.picker != Some(Picker::Cluster)
            || self.picker_page != 1
            || self.manager.context_disabled(context)
            || !self.desk.clusters.iter().any(|name| name == context)
        {
            return;
        }
        self.picker_page = 0;
        self.choose(context);
    }

    pub fn edit_alias(&mut self, context: &str) {
        self.cancel_cluster_click();
        let m = &mut self.manager;
        if m.busy() {
            return;
        }
        m.edit = None;
        m.alias = Some(context.to_owned());
        m.alias_text = TextEdit::new(m.member_name(context));
        m.alias_text.set_selection(0, m.alias_text.text.len());
    }

    pub fn edit_group(&mut self, id: u64) {
        self.cancel_cluster_click();
        let m = &mut self.manager;
        if m.busy() {
            return;
        }
        m.alias = None;
        m.name = if id == 0 {
            TextEdit::default()
        } else {
            let Some(group) = m.groups.iter().find(|row| row["id"] == id) else {
                return;
            };
            TextEdit::new(val(group, "name"))
        };
        m.edit = Some(id);
    }

    pub fn reopen_find(&mut self) {
        self.cancel_cluster_click();
        self.manager.clear_group_view();
        self.highlight = 0;
        self.manager.keyboard(false);
        self.desk.filter = TextEdit::default();
        self.manager.last_status = None;
        self.load_picker_data();
    }
    fn load_picker_data(&mut self) {
        if !self.demo && self.desk.ready && self.desk.tx.is_some() {
            self.load_groups();
            // The mounted tab needs a full list, including any contexts added
            // or removed since the service announced its initial inventory.
            self.manager
                .pending
                .retain(|_, task| !matches!(task, Metadata));
            self.read_picker(Contexts, "clusters");
            self.cached_statuses();
        }
    }
    pub fn cancel_alias(&mut self) {
        self.manager.alias = None;
        self.manager.alias_text = TextEdit::default();
    }
    pub fn cancel_group_name(&mut self) {
        self.manager.edit = None;
        self.manager.name = TextEdit::default();
    }
    pub fn cancel_group_edit(&mut self) -> bool {
        if self.manager.alias.is_some() {
            self.cancel_alias();
            return true;
        }
        if self.manager.edit.is_some() {
            self.cancel_group_name();
            return true;
        }
        self.manager.assign.take().is_some() || self.manager.remove.take().is_some()
    }
    pub fn close_picker(&mut self) {
        self.cancel_cluster_click();
        self.manager.region_choice = None;
        self.stop_discovery();
        self.desk.picker = None;
        self.picker_page = 0;
        self.manager.importing = None;
        self.manager.role_choice = None;
        self.manager.portal_confirm = None;
        self.manager.portal_menu = None;
    }
    pub fn picker_tab(&mut self, page: usize) {
        // React preserves the mounted tab on repeated activation. In particular,
        // re-clicking the cloud tab must not cause another provider refresh.
        if page == self.picker_page || page > 2 {
            return;
        }
        self.cancel_cluster_click();
        self.manager.region_choice = None;
        self.manager.role_choice = None;
        self.stop_discovery();
        if self.picker_page == 1 || page == 1 {
            self.manager.clear_group_view();
        }
        if page == 2 {
            // CloudDiscovery remounts on tab entry. Preserve cached results and
            // pending browser logins, never carry scope choices across visits.
            let m = &mut self.manager;
            m.provider = 0;
            m.selected = Default::default();
            m.folded_profiles.clear();
            m.accounts.clear();
            m.expanded_sessions.clear();
            m.chosen.clear();
            m.roles.clear();
            if !m.busy() {
                m.message.clear()
            }
            m.pending
                .retain(|_, t| !matches!(t, Accounts(_) | Projects | Subscriptions));
            if !m.busy() {
                m.add_sso = false;
                m.portal = TextEdit::default();
                m.region = TextEdit::new(REGIONS[0].1);
                m.portal_menu = None;
                m.portal_confirm = None;
            }
        }
        self.picker_page = page;
        self.manager.error.clear();
        self.manager.importing = None;
        match page {
            1 => self.load_picker_data(),
            2 => self.cloud_load(),
            _ => self.reopen_find(),
        }
    }
    pub fn sync_groups(&mut self) {
        if !self.demo && self.desk.tx.is_some() && self.desk.ready && !self.manager.loaded {
            self.load_groups();
            let task = if self.desk.picker == Some(Picker::Cluster) {
                Contexts
            } else {
                Metadata
            };
            self.read_picker(task, "clusters");
            self.cached_statuses();
        }
    }
    fn load_groups(&mut self) {
        self.manager.loaded = true;
        if self.demo {
            return;
        }
        self.read_picker(Groups, "cluster-groups");
        self.read_picker(Assignments, "cluster-groups/assignments");
        self.read_picker(Aliases, "cluster-aliases");
    }
    fn read_picker(&mut self, t: Task, path: &str) {
        self.manage(t, Method::Get, path, Value::Null)
    }
    pub fn manage(&mut self, t: Task, method: Method, path: &str, body: Value) {
        if self.demo || !self.desk.ready || self.desk.tx.is_none() {
            self.manager.error = if self.demo {
                "Offline demo. Open the live app to use this action."
            } else {
                "Reconnect before retrying."
            }
            .into();
            return;
        }
        if self.manager.pending.values().any(|x| *x == t) {
            return;
        }
        self.operation_id += 1;
        self.manager.pending.insert(self.operation_id, t);
        self.desk.send(Request::Manage(
            self.operation_id,
            method,
            path.into(),
            body,
        ))
    }
    pub fn group_change(&mut self, method: Method, path: &str, body: Value) {
        if self.manager.busy() {
            return;
        }
        self.manager.error.clear();
        self.manage(Change, method, path, body)
    }
    pub fn save_group(&mut self) {
        let Some(id) = self.manager.edit else { return };
        let name = self.manager.name.text.trim();
        if name.is_empty() {
            return;
        }
        let existing = self.manager.groups.iter().find(|r| r["id"] == id);
        if id != 0 && existing.is_none_or(|g| val(g, "name") == name) {
            self.manager.edit = None;
            return;
        }
        let desc = existing.map_or("", |r| val(r, "description"));
        let body = json!({"name":name,"description":desc});
        if id == 0 {
            self.group_change(Method::Post, "cluster-groups", body)
        } else {
            self.group_change(Method::Put, &format!("cluster-groups/{id}"), body)
        }
    }
    pub fn move_group(&mut self, index: usize, to: usize) {
        let mut order = self
            .manager
            .groups
            .iter()
            .map(|g| g["id"].clone())
            .collect::<Vec<_>>();
        if index >= order.len() || to >= order.len() {
            return;
        }
        order.swap(index, to);
        self.group_change(
            Method::Put,
            "cluster-groups/order",
            Value::Array(
                order
                    .into_iter()
                    .enumerate()
                    .map(|(i, id)| json!({"id":id,"order":i+1}))
                    .collect(),
            ),
        )
    }
    pub fn assign_group(&mut self, cluster: &str, id: u64) {
        if !self.desk.clusters.iter().any(|c| c == cluster)
            || (id != 0 && !self.manager.groups.iter().any(|g| g["id"] == id))
        {
            return;
        }
        if self.manager.group(cluster) == id {
            self.manager.assign = None;
            return;
        }
        if id == 0 {
            self.group_change(
                Method::Delete,
                &format!("cluster-groups/assign/{}", enc(cluster)),
                Value::Null,
            )
        } else {
            self.group_change(
                Method::Post,
                "cluster-groups/assign",
                json!({"clusterName":cluster,"groupId":id}),
            )
        }
    }
    pub fn save_alias(&mut self) {
        let Some(name) = self.manager.alias.clone() else {
            return;
        };
        let alias = self.manager.alias_text.text.trim();
        // Empty edits are cancelled. Reset is explicit or performed by restoring
        // the original display name, with the full context retained as the key.
        if alias.is_empty()
            || !self.desk.clusters.contains(&name)
            || alias == self.manager.member_name(&name)
        {
            self.manager.alias = None;
            return;
        }
        if alias == name || alias == self.manager.parse(&name).name {
            self.group_change(
                Method::Delete,
                &format!("cluster-aliases/{}", enc(&name)),
                Value::Null,
            )
        } else {
            self.group_change(
                Method::Post,
                "cluster-aliases",
                json!({"clusterName":name,"alias":alias}),
            )
        }
    }
    fn cloud_load(&mut self) {
        if self.demo {
            let f = &fixture::DATA["cloud"];
            self.manager.auth = f["auth"].clone();
            self.manager.profiles(f);
            self.manager.sources[1] = list(f, "projects").to_vec();
            self.manager.sources[2] = list(f, "subscriptions").to_vec();
            return;
        }
        self.read_picker(Auth, "cloud/auth?force=1");
        self.read_picker(Profiles, "cloud/aws/profiles");
        self.read_picker(Imported, "cloud/imported");
    }
    pub fn accounts_menu(&mut self) {
        self.menu = Some((Menu::Accounts, 0., 0.));
        let m = &mut self.manager;
        m.provider = 0;
        m.error.clear();
        m.portal_menu = None;
        m.portal_confirm = None;
        m.region_choice = None;
        m.cluster_identity = Value::Null;
        m.cluster_context = self.desk.current().cluster.clone();
        m.cluster_roles.clear();
        m.cluster_selection = None;
        m.cluster_role_menu = false;
        m.pending
            .retain(|_, t| !matches!(t, ClusterDetails(_) | SessionRoles(_, _)));
        if m.region.text.is_empty() {
            m.region = TextEdit::new(REGIONS[0].1)
        }
        if self.demo {
            m.auth = fixture::DATA["cloud"]["auth"].clone();
            return;
        }
        let context = m.cluster_context.clone();
        self.read_picker(Auth, "cloud/auth?force=1");
        if !context.is_empty() {
            self.read_picker(
                ClusterDetails(context.clone()),
                &format!("cloud/cluster-auth?cluster={}", enc(&context)),
            );
        }
    }

    fn account_roles(&mut self) {
        let m = &self.manager;
        let info = &m.cluster_identity;
        let id = val(info, "accountId").to_owned();
        if self.demo
            || !matches!(self.menu, Some((Menu::Accounts, _, _)))
            || m.cluster_context != self.desk.current().cluster
            || info["provider"] != "aws"
            || id.is_empty()
            || (info["signIn"] == "aws-sso" && info["ssoBinding"].is_null())
            || m.pending.values().any(|t| *t == Auth)
        {
            return;
        }
        let context = m.cluster_context.clone();
        let mut tasks = Vec::new();
        for session in list(&m.auth["aws"], "sessions")
            .iter()
            .filter(|v| Manager::session_usable(v))
        {
            let url = val(session, "startUrl");
            if url.is_empty() || m.cluster_roles.contains_key(url) {
                continue;
            }
            if let Some(accounts) = m.accounts.get(url) {
                if accounts.iter().any(|a| a["accountId"] == id) {
                    tasks.push((
                        SessionRoles(context.clone(), url.into()),
                        format!(
                            "cloud/aws/sso/roles?startUrl={}&accountId={}",
                            enc(url),
                            enc(&id)
                        ),
                    ));
                }
            } else {
                tasks.push((
                    Accounts(url.into()),
                    format!("cloud/aws/sso/accounts?startUrl={}", enc(url)),
                ));
            }
        }
        for (task, path) in tasks {
            self.read_picker(task, &path);
        }
    }

    pub fn bind_portal(&mut self, choice: Option<(String, String)>) {
        let m = &self.manager;
        let context = m.cluster_context.clone();
        let info = &m.cluster_identity;
        if m.busy()
            || context.is_empty()
            || context != self.desk.current().cluster
            || info["provider"] != "aws"
            || val(info, "accountId").is_empty()
        {
            return;
        }
        if let Some((url, role)) = choice {
            if !Manager::valid_portal(&m.auth, &url)
                || !m
                    .cluster_roles
                    .get(&url)
                    .is_some_and(|roles| roles.contains(&role))
            {
                return;
            }
            self.manage(
                SetBinding(context.clone()),
                Method::Put,
                "cloud/cluster-auth/sso",
                json!({
                    "cluster":context,"startUrl":url,"accountId":info["accountId"],"roleName":role
                }),
            );
        } else if info["ssoBinding"].is_object() {
            self.manage(
                SetBinding(context.clone()),
                Method::Delete,
                &format!("cloud/cluster-auth/sso?cluster={}", enc(&context)),
                Value::Null,
            );
        }
    }

    pub fn provider(&mut self, i: usize) {
        self.manager.region_choice = None;
        self.manager.role_choice = None;
        if self.manager.provider != i {
            self.stop_discovery();
            self.manager.importing = None;
        }
        self.manager.provider = i;
        self.manager.error.clear();
        if self.demo {
            self.manager.refresh_scopes(i);
            return;
        }
        if self.manager.auth[PROVIDERS[i]]["signedIn"] == true {
            match i {
                1 => self.read_picker(Projects, "cloud/gcp/projects"),
                2 => self.read_picker(Subscriptions, "cloud/azure/subscriptions"),
                _ => {}
            }
        }
    }
    pub fn sign_in(&mut self, profile: Option<&str>) {
        self.start_login(LoginTarget::Cli {
            provider: self.manager.provider,
            profile: profile.unwrap_or_default().into(),
        });
    }
    pub fn retry_login(&mut self) {
        if self.manager.busy() || self.manager.login_failure.is_empty() {
            return;
        }
        if let Some(target) = self.manager.login_target.take() {
            self.start_login(target)
        }
    }
    fn start_login(&mut self, target: LoginTarget) {
        if self.manager.busy() {
            return;
        }
        self.manager.error.clear();
        self.manager.dismiss_login();
        match &target {
            LoginTarget::Cli { provider, profile } => self.manage(
                Login(false),
                Method::Post,
                &format!("cloud/{}/login", PROVIDERS[*provider]),
                json!({"profile":profile}),
            ),
            LoginTarget::Portal { url, region, .. } => self.manage(
                Login(true),
                Method::Post,
                "cloud/aws/sso/login",
                json!({"startUrl":url,"region":region,"openBrowser":true}),
            ),
        }
        self.manager.login_target = Some(target);
    }
    pub fn choose_region(&mut self, idx: usize) {
        self.manager.region = TextEdit::new(REGIONS[idx].1);
        self.manager.region_choice = None;
    }
    pub fn login_new_portal(&mut self) {
        if !self.manager.add_sso
            || self.manager.provider != 0
            || self.manager.portal.text.trim().is_empty()
        {
            return;
        }
        let (url, region) = (
            self.manager.portal.text.clone(),
            self.manager.region.text.clone(),
        );
        self.manager.region_choice = None;
        self.portal_login(&url, &region, true);
    }
    pub fn sso(&mut self, url: &str, region: &str) {
        self.portal_login(url, region, false);
    }
    fn portal_login(&mut self, url: &str, region: &str, register: bool) {
        let url = url
            .trim()
            .split('#')
            .next()
            .unwrap_or("")
            .trim_end_matches('/');
        if self.manager.busy() {
            return;
        }
        let start = if url.contains("://") {
            url.to_string()
        } else {
            format!("https://{url}")
        };
        if !start.starts_with("https://") || url.trim().is_empty() || region.trim().is_empty() {
            self.manager.error = "Enter an HTTPS portal URL and region.".into();
            return;
        }
        self.start_login(LoginTarget::Portal {
            url: start,
            region: region.to_owned(),
            register,
        });
    }
    pub fn portal_action(&mut self, kind: &str) {
        let Some(url) = self.manager.portal_menu.clone() else {
            return;
        };
        if self.manager.busy() {
            return;
        }
        let (method, path, body) = match kind {
            "save" => (
                Method::Put,
                "cloud/aws/sso/session/label".to_owned(),
                json!({"startUrl":url,"label":match self.manager.portal_label.text.trim() {
                    ""=>url.trim_start_matches("https://").split(['.',':','/']).next().unwrap_or_default(),
                    label=>label
                }}),
            ),
            "refresh" => (
                Method::Post,
                "cloud/aws/sso/refresh".into(),
                json!({"startUrl":url}),
            ),
            "confirm" => match self.manager.portal_confirm {
                Some(true) => (
                    Method::Delete,
                    format!("cloud/aws/sso/session?startUrl={}", enc(&url)),
                    Value::Null,
                ),
                Some(false) => (
                    Method::Post,
                    "cloud/aws/sso/signout".into(),
                    json!({"startUrl":url}),
                ),
                None => return,
            },
            _ => return,
        };
        self.manager.error.clear();
        self.manage(SavePortal, method, &path, body)
    }
    pub fn accounts(&mut self, url: &str) {
        let m = &mut self.manager;
        if !Manager::valid_portal(&m.auth, url) || m.expanded_sessions.remove(url) {
            return;
        }
        m.expanded_sessions.insert(url.into());
        if !m.accounts.contains_key(url) {
            self.read_picker(
                Accounts(url.into()),
                &format!("cloud/aws/sso/accounts?startUrl={}", enc(url)),
            );
        }
    }
    pub fn poll_manager(&mut self) {
        self.cached_statuses();
        self.refresh_context_status();
        if !self.manager.batch.is_empty() {
            self.read_picker(
                Progress,
                &format!(
                    "cloud/import/batch/status?jobId={}",
                    enc(&self.manager.batch)
                ),
            )
        }
        if self.manager.job.is_some() {
            self.poll_login(false)
        }
    }
    pub fn poll_login(&mut self, cancel: bool) {
        let Some((sso, job)) = &self.manager.job else {
            return;
        };
        let base = if *sso { "aws/sso/login" } else { "login-jobs" };
        let path = format!("cloud/{base}/{}", enc(val(job, "id")));
        if cancel {
            self.manager.pending.retain(|_, t| !matches!(t, Login(_)));
            self.manage(Cancel, Method::Delete, &path, Value::Null)
        } else if !self.manager.pending.values().any(|v| *v == Cancel) {
            self.read_picker(Login(*sso), &path)
        }
    }
    pub fn review_import(&mut self, one: Option<usize>) {
        if self.manager.busy() || self.manager.discovering() {
            return;
        }
        let rows: Vec<_> = self
            .manager
            .results
            .iter()
            .enumerate()
            .filter(|(i, r)| one.is_none_or(|n| n == *i) && self.manager.importable(r))
            .map(|(_, r)| self.manager.import_request(r))
            .collect();
        if !rows.is_empty() {
            self.manager.role_choice = None;
            self.manager.importing = Some(rows)
        }
    }
    pub fn confirm_import(&mut self) {
        if self.manager.busy() {
            return;
        }
        let Some(rows) = self.manager.importing.take() else {
            return;
        };
        self.manager.error.clear();
        self.manager.message.clear();
        self.manager.import_ids = rows
            .iter()
            .map(|r| val(r, "clusterId").to_owned())
            .collect();
        self.manager.batch_completed = 0;
        if rows.len() == 1 {
            self.manage(Import, Method::Post, "cloud/import", rows[0].clone())
        } else {
            self.manage(
                Batch,
                Method::Post,
                "cloud/import/batch",
                json!({"clusters":rows}),
            )
        }
        if !self.manager.busy() {
            self.manager.import_ids.clear();
        }
    }
    fn imported(&mut self) {
        self.read_picker(Contexts, "clusters");
        self.read_picker(Imported, "cloud/imported");
        if self.desk.picker == Some(Picker::Cluster) && self.picker_page == 2 {
            self.picker_tab(1)
        }
    }
    fn picker_inventory(&mut self, value: &Value, full: bool) {
        let Some(rows) = value["clusters"].as_array() else {
            return;
        };
        // A malformed list must not wipe existing identities or lift a
        // disabled-context preference. Empty lists, however, are valid.
        let mut names = Vec::with_capacity(rows.len());
        for row in rows {
            let Some(name) = row["name"].as_str().filter(|n| !n.is_empty()) else {
                return;
            };
            names.push(name.to_owned());
        }
        let m = &mut self.manager;
        let mut changed = false;
        if full {
            m.pending.retain(|_, task| !matches!(task, Metadata));
            m.kubeconfigs.clear();
            m.providers.clear();
        }
        for (row, name) in rows.iter().zip(&names) {
            let disabled = row["disabled"] == true;
            if m.context_disabled(name) != disabled {
                changed = true;
                if let Some(statuses) = m.statuses.as_object_mut() {
                    statuses.remove(name);
                }
            }
            if disabled {
                m.disabled_contexts.insert(name.clone());
            } else {
                m.disabled_contexts.remove(name);
            }
            if let Some(path) = row["kubeconfig"].as_str() {
                m.kubeconfigs.insert(name.clone(), path.to_owned());
            }
            if let Some(provider) = row["provider"].as_str() {
                m.providers.insert(name.clone(), provider.to_owned());
            }
        }
        if full {
            names.sort();
            names.dedup();
            changed |= self.desk.clusters != names;
            self.desk.clusters = names;
            let present = |name: &String| self.desk.clusters.binary_search(name).is_ok();
            m.disabled_contexts.retain(present);
            if let Some(statuses) = m.statuses.as_object_mut() {
                statuses.retain(|name, _| present(name));
            }
            if m.alias.as_ref().is_some_and(|name| !present(name)) {
                m.alias = None;
                m.alias_text = TextEdit::default();
            }
            if m.assign.as_ref().is_some_and(|name| !present(name)) {
                m.assign = None;
            }
        }
        if changed {
            m.cluster_click = None;
            m.group_drag = GroupDrag::default();
            m.pending
                .retain(|_, t| !matches!(t, Statuses | CurrentStatus(_)));
            m.last_status = None;
            m.last_current_status = None;
            self.cached_statuses();
        }
    }

    pub fn managed(&mut self, t: Task, res: Response) {
        let m = &mut self.manager;
        let v = match res {
            Ok(v) => v,
            Err(e) => {
                if let ManualLogin(name) = t {
                    return self.context_result(&name, None, Err(e));
                }
                if let SetDisabled(name, off) = t {
                    return self.context_result(&name, Some(off), Err(e));
                }
                if matches!(
                    t,
                    Statuses | CurrentStatus(_) | Metadata | ClusterDetails(_)
                ) {
                    return;
                }
                if matches!(t, Login(_)) {
                    m.job = None;
                    m.login_failure = e;
                    return;
                }
                if matches!(t, Import | Batch | Progress) {
                    m.batch.clear();
                    m.import_ids.clear();
                }
                m.error = e;
                return;
            }
        };
        if matches!(t, Groups | Assignments | Contexts | Change) {
            m.group_drag = GroupDrag::default();
        }
        let picker_data = matches!(
            t,
            Groups
                | Assignments
                | Aliases
                | Statuses
                | CurrentStatus(_)
                | SetDisabled(_, _)
                | Contexts
                | Metadata
        );
        match t {
            Groups => {
                m.groups = list(&v, "groups").to_vec();
                let present = |id| m.groups.iter().any(|g| g["id"] == id);
                m.group_expansion.retain(|id, _| present(*id));
                if m.edit.is_some_and(|id| id != 0 && !present(id)) {
                    m.edit = None;
                    m.name = TextEdit::default();
                }
                if m.remove.is_some_and(|id| !present(id)) {
                    m.remove = None;
                }
            }
            Assignments => m.assigned = v["assignments"].clone(),
            Aliases => m.aliases = v["aliases"].clone(),
            Statuses => m.cached_response(&v, None),
            CurrentStatus(name) => m.cached_response(&v, Some(&name)),
            ManualLogin(name) => self.context_result(&name, None, Ok(v)),
            SetDisabled(name, off) => self.context_result(&name, Some(off), Ok(v)),
            Contexts | Metadata => self.picker_inventory(&v, t == Contexts),
            Change => {
                m.group_expansion.clear();
                m.alias = None;
                m.remove = None;
                m.edit = None;
                m.assign = None;
                m.error.clear();
                m.pending
                    .retain(|_, a| !matches!(a, Groups | Assignments | Aliases));
                self.load_groups();
            }
            Profiles => m.profiles(&v),
            Projects => {
                m.sources[1] = list(&v, "projects").to_vec();
                m.refresh_scopes(1)
            }
            Subscriptions => {
                m.sources[2] = list(&v, "subscriptions").to_vec();
                m.refresh_scopes(2)
            }
            Accounts(url) => {
                // A response may race sign-out or removal of its portal.
                if !Manager::valid_portal(&m.auth, &url) {
                    return;
                }
                let mut accounts = list(&v, "accounts").to_vec();
                accounts.retain(|a| !val(a, "accountId").is_empty());
                accounts.sort_by_cached_key(|a| val(a, "accountName").to_lowercase());
                let ids: BTreeSet<_> = accounts
                    .iter()
                    .map(|r| val(r, "accountId").to_owned())
                    .collect();
                m.chosen
                    .entry(url.clone())
                    .and_modify(|chosen| chosen.retain(|id| ids.contains(id)))
                    .or_insert(ids);
                m.accounts.insert(url, accounts);
                self.account_roles();
            }
            ClusterDetails(context) => {
                if context == m.cluster_context && context == self.desk.current().cluster {
                    m.cluster_identity = v;
                    self.account_roles();
                }
            }
            SessionRoles(context, url) => {
                if context == m.cluster_context
                    && context == self.desk.current().cluster
                    && Manager::valid_portal(&m.auth, &url)
                {
                    m.cluster_roles.insert(
                        url,
                        list(&v, "roles")
                            .iter()
                            .filter_map(|role| {
                                role.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
                            })
                            .collect(),
                    );
                }
            }
            SetBinding(context) => {
                if context == self.desk.current().cluster {
                    self.grid.sidebar.refresh();
                    self.desk.refresh();
                    self.read_picker(
                        ClusterDetails(context.clone()),
                        &format!("cloud/cluster-auth?cluster={}", enc(&context)),
                    );
                }
            }
            Imported => {
                m.imported = list(&v, "clusters")
                    .iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            }
            Auth => {
                for (idx, provider) in PROVIDERS.iter().enumerate().skip(1) {
                    if v[*provider]["signedIn"] != true
                        || v[*provider]["identity"] != m.auth[*provider]["identity"]
                    {
                        m.sources[idx].clear();
                        m.selected[idx].clear();
                    }
                }
                let valid = |url: &String| Manager::valid_portal(&v, url);
                m.expanded_sessions.retain(valid);
                m.accounts.retain(|url, _| valid(url));
                m.chosen.retain(|url, _| valid(url));
                // Drop pending responses for previous identities before starting a new lookup.
                m.pending.retain(|_, task| match task {
                    Accounts(url) => valid(url),
                    Projects | Subscriptions => {
                        let key = if *task == Projects { "gcp" } else { "azure" };
                        v[key]["signedIn"] == true && v[key]["identity"] == m.auth[key]["identity"]
                    }
                    _ => true,
                });
                m.cluster_roles.retain(|url, _| valid(url));
                m.auth = v;
                let i = m.provider;
                if matches!(self.menu, Some((Menu::Accounts, _, _))) {
                    self.account_roles()
                } else {
                    self.provider(i)
                }
            }
            Login(sso) => match val(&v, "state") {
                "pending" | "running" => m.job = Some((sso, v)),
                "succeeded" | "authorized" => {
                    let register = matches!(
                        m.login_target,
                        Some(LoginTarget::Portal { register: true, .. })
                    );
                    m.dismiss_login();
                    m.job = None;
                    m.error.clear();
                    if sso {
                        let url = val(&v, "startUrl");
                        m.expanded_sessions.remove(url);
                        m.accounts.remove(url);
                        m.chosen.remove(url);
                        m.pending
                            .retain(|_, task| !matches!(task,Accounts(u) if u==url));
                    }
                    self.grid.sidebar.refresh();
                    if sso && register {
                        m.add_sso = false;
                        m.portal = TextEdit::default();
                        self.manage(
                            SavePortal,
                            Method::Post,
                            "cloud/aws/sso/session",
                            json!({"startUrl":v["startUrl"],"region":v["region"],"label":""}),
                        )
                    } else {
                        self.cloud_load()
                    }
                }
                _ => {
                    m.job = None;
                    m.login_failure = match (val(&v, "error"), val(&v, "state")) {
                        ("", "expired") => "The sign-in request expired before it was approved.",
                        ("", "cancelled") => "Sign-in cancelled.",
                        ("", _) => "Sign-in failed.",
                        (msg, _) => msg,
                    }
                    .into();
                }
            },
            SavePortal | Cancel => {
                if t == Cancel {
                    m.dismiss_login();
                }
                if m.portal_menu.take().is_some() {
                    // Preserve selections on rename. Auth removes invalidated sessions.
                    m.portal_confirm = None;
                }
                m.job = None;
                self.cloud_load()
            }
            Import => {
                for row in &mut m.results {
                    if m.import_ids.contains(val(row, "id")) {
                        row["isImported"] = json!(true)
                    }
                }
                m.import_ids.clear();
                m.message = "Cluster imported".into();
                self.imported()
            }
            Batch => {
                m.batch = val(&v, "jobId").to_owned();
                if m.batch.is_empty() {
                    m.import_ids.clear();
                    m.error = "Missing batch import job ID".into();
                }
            }
            Progress => {
                m.import_progress(&v);
                if v["inProgress"] != true {
                    if v["failed"].as_u64().unwrap_or_default() > 0 {
                        self.read_picker(Contexts, "clusters");
                        self.read_picker(Imported, "cloud/imported");
                    } else {
                        self.imported()
                    }
                }
            }
        }
        if picker_data
            && self.desk.picker == Some(Picker::Cluster)
            && self.picker_page == 0
            && self.highlight != 0
        {
            self.highlight = self
                .highlight
                .min(self.quick_choices().len().saturating_sub(1));
        }
    }
}

impl Workspace {
    pub fn stop_discovery(&mut self) {
        self.manager.queue.clear();
        for (id, _) in std::mem::take(&mut self.manager.running) {
            self.desk.send(Request::Discover(id, None))
        }
    }
    pub fn discover(&mut self) {
        if self.manager.busy() || self.manager.discovering() {
            return;
        }
        let m = &mut self.manager;
        let i = m.provider;
        m.message.clear();
        m.roles.clear();
        m.role_choice = None;
        m.error.clear();
        m.importing = None;
        for id in &m.selected[i] {
            m.queue.push_back(match i {
                0 => json!({"provider":"aws","profile":id,"allRegions":true}),
                1 => json!({"provider":"gcp","projectId":id}),
                _ => json!({"provider":"azure","subscription":id}),
            });
        }
        if i == 0 {
            for (url, ids) in &m.chosen {
                if !ids.is_empty() && Manager::valid_portal(&m.auth, url) {
                    m.queue.push_back(json!({"provider":"aws","ssoStartUrl":url,"accountIds":ids,"allRegions":true}));
                }
            }
        }
        if m.queue.is_empty() {
            m.error = "No sources selected for discovery".into();
            return;
        }
        m.results.clear();
        m.discovered_at = None;
        if self.demo {
            for (n, req) in m.queue.drain(..).enumerate() {
                let name = format!("demo-{}-{n}", PROVIDERS[i]);
                let mut row = req;
                row["id"] = json!(name);
                row["name"] = json!(name);
                row["region"] = json!("demo");
                row["status"] = json!("ACTIVE");
                // Offline samples have no stream that could finish an access check.
                row["accessChecked"] = json!(true);
                row["hasAccess"] = json!(true);
                m.results.push(row)
            }
            return;
        }
        if !self.desk.ready {
            m.error = "Reconnect before retrying.".into();
            m.queue.clear();
            return;
        }
        self.start_sources()
    }
    fn start_sources(&mut self) {
        while self.manager.running.len() < 4 {
            let Some(mut req) = self.manager.queue.pop_front() else {
                break;
            };
            self.operation_id += 1;
            let id = self.operation_id;
            req["action"] = json!("start");
            req["key"] = json!(format!("source-{id}"));
            self.manager.running.insert(id, req.clone());
            self.desk.send(Request::Discover(id, Some(req)));
        }
    }
    pub fn discovery_event(&mut self, id: u64, res: Response) {
        let m = &mut self.manager;
        let Some(source) = m.running.get(&id) else {
            return;
        };
        match res {
            Err(e) => m.error = e,
            Ok(frame) => {
                if frame["type"] != "cloud.discover" {
                    return;
                }
                let event = &frame["payload"];
                if event["key"] != source["key"] {
                    return;
                }
                match val(event, "type") {
                    "cluster" | "status_update" => {
                        let mut r = event["cluster"].clone();
                        if val(&r, "id").is_empty() {
                            return;
                        }
                        for k in ["profile", "ssoStartUrl", "provider", "projectId"] {
                            if val(&r, k).is_empty() && source[k].is_string() {
                                r[k] = source[k].clone()
                            }
                        }
                        if let Some(prev) = m.results.iter_mut().find(|prev| prev["id"] == r["id"])
                        {
                            if event["type"] == "status_update" {
                                for key in ["hasAccess", "accessChecked", "accessError"] {
                                    prev[key] = r[key].clone()
                                }
                            }
                        } else if event["type"] == "cluster" {
                            m.results.push(r)
                        }
                        return;
                    }
                    "error" => m.error = val(event, "error").to_string(),
                    "complete" => {}
                    "progress" => {
                        let progress = &event["progress"];
                        m.message = if progress["regionsScanned"].as_u64().unwrap_or_default() > 0 {
                            format!(
                                "Scanning regions ({}/{}) · {} clusters found",
                                progress["regionsScanned"],
                                progress["totalRegions"],
                                progress["clustersFound"]
                            )
                        } else {
                            val(progress, "status").into()
                        };
                        return;
                    }
                    _ => return,
                }
            }
        }
        m.running.remove(&id);
        self.desk.send(Request::Discover(id, None));
        if !m.discovering() {
            m.message.clear();
            if !self.demo && m.error.is_empty() {
                m.cache_results(Manager::now());
            }
        }
        self.start_sources();
    }
}

#[cfg(test)]
mod quick_tests {
    use super::*;
    use crate::tests::{click, input, settle};
    use rune::{Env, KeyEvent, Runtime};

    #[test]
    fn cloud_result_roles_and_review_use_the_selected_cluster_and_scope() {
        for (size, dark) in [((1440., 900.), true), ((900., 560.), false)] {
            let mut s = Workspace::default();
            fixture::open(&mut s, "picker", true);
            s.picker_tab(2);
            s.manager.results = vec![
                json!({"provider":"aws","name":"north","id":"n","region":"eu-west-1","version":"1.33",
                    "accountId":"123456789012","accessChecked":true,"hasAccess":true,"status":"ACTIVE",
                    "availableRoles":["viewer","operator"]}),
                json!({"provider":"aws","name":"south","id":"s","region":"us-east-1",
                    "accessChecked":true,"hasAccess":true,"status":"ACTIVE","availableRoles":["viewer"]}),
            ];
            let mut rt = Runtime::new(s, view::render, size, Env::new(dark, 1.));
            rt.frame(0.);
            settle(&mut rt);
            assert!(rt.find("discovery-count").is_some());
            assert!(rt.find("role-0-operator").is_none());
            click(&mut rt, "role-select-1");
            assert!(rt.state.manager.role_choice.is_none());
            click(&mut rt, "role-select-0");
            assert!(rt.find("role-0-operator").is_some());
            rt.key(KeyEvent::from(Key::Down));
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.state.manager.roles.is_empty());
            assert_eq!(rt.state.picker_page, 2);
            click(&mut rt, "role-select-0");
            click(&mut rt, "role-0-operator");
            assert_eq!(rt.state.manager.roles["n"], "operator");
            click(&mut rt, "import-all");
            let requests = rt.state.manager.importing.as_ref().unwrap();
            assert_eq!(requests.len(), 2);
            assert_eq!(requests[0]["ssoRoleName"], "operator");
            assert_eq!(requests[0]["accountId"], "123456789012");
            assert_eq!(requests[1]["ssoRoleName"], "viewer");
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.state.manager.importing.is_none());
            click(&mut rt, "role-select-0");
            rt.key(KeyEvent::from(Key::Home));
            rt.key(KeyEvent::from(Key::Enter));
            settle(&mut rt);
            assert_eq!(rt.state.manager.roles["n"], "viewer");
            click(&mut rt, "import-0");
            click(&mut rt, "cancel-import");
            assert_eq!(rt.state.operation_id, 0);
        }
    }

    #[test]
    fn cloud_batch_progress_marks_only_successes_and_keeps_failures_retryable() {
        let mut m = Manager::default();
        m.batch = "job".into();
        m.results = vec![
            json!({"id":"one","name":"alpha"}),
            json!({"id":"two","name":"beta"}),
        ];
        m.import_ids = BTreeSet::from(["one".into(), "two".into()]);
        m.import_progress(&json!({"inProgress":true,"completed":1,"total":2}));
        assert_eq!(m.batch_completed, 1);
        assert!(m.busy());
        m.import_progress(&json!({"inProgress":false,"completed":2,"total":2,"failed":1,"successful":1,
            "results":[{"clusterId":"one","success":true},{"clusterId":"two","name":"beta","success":false,"error":"denied"}]}));
        assert!(m.imported(&m.results[0]));
        assert!(m.importable(&m.results[1]));
        assert!(m.error.contains("beta") && m.error.contains("denied"));
        assert!(!m.busy() && m.import_ids.is_empty());
    }

    #[test]
    fn cloud_portal_rename_keyboard_and_direct_remove_are_scoped() {
        let mut rt = crate::tests::setup("picker");
        click(&mut rt, "picker-tab-2");
        let url = "https://test.invalid/start";
        rt.update(|s,_|{
            s.manager.auth["aws"]["sessions"]=json!([
                {"startUrl":url,"label":"A","state":"active","managed":true},
                {"startUrl":"https://other.invalid/start","label":"Z","state":"active","source":"config"}
            ]);
        });
        settle(&mut rt);
        assert!(rt.find("remove-sso-1").is_none());
        click(&mut rt, "remove-sso-0");
        assert_eq!(rt.state.manager.portal_menu.as_deref(), Some(url));
        assert_eq!(rt.state.manager.portal_confirm, Some(true));
        click(&mut rt, "cancel-sso-action");
        assert!(rt.state.manager.portal_menu.is_none());
        click(&mut rt, "manage-sso-0");
        assert!(rt.find("portal-label").is_some());
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.state.manager.portal_menu.is_none());
        assert!(rt.state.manager.error.is_empty());
        click(&mut rt, "manage-sso-0");
        click(&mut rt, "portal-label");
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert!(rt.state.manager.error.contains("Offline"));
        assert_eq!(rt.state.operation_id, 0);
    }

    #[test]
    fn cloud_sso_selection_is_scoped_and_survives_collapsing() {
        let mut rt = crate::tests::setup("picker");
        click(&mut rt, "picker-tab-2");
        let url = "https://example.invalid/start";
        rt.update(|s, _| {
            s.manager.auth["aws"]["sessions"] =
                json!([{"startUrl":url,"state":"refreshable","isValid":false}]);
            s.managed(
                Accounts(url.into()),
                Ok(json!({"accounts":[
                    {"accountName":"Zulu","accountId":"456"},
                    {"accountName":"alpha","accountId":"123"}
                ]})),
            );
        });
        settle(&mut rt);
        assert_eq!(rt.state.manager.accounts[url][0]["accountId"], "123");
        assert_eq!(rt.state.manager.chosen[url].len(), 2);
        click(&mut rt, "accounts-0");
        click(&mut rt, "account-0-123");
        click(&mut rt, "accounts-0");
        assert!(rt.find("account-0-123").is_none());
        click(&mut rt, "discover");
        assert_eq!(rt.state.manager.results[0]["accountIds"], json!(["456"]));
        click(&mut rt, "accounts-0");
        assert_eq!(rt.state.manager.chosen[url].len(), 1);
        click(&mut rt, "select-accounts-0");
        assert_eq!(rt.state.manager.chosen[url].len(), 2);
        click(&mut rt, "select-accounts-0");
        assert!(rt.state.manager.chosen[url].is_empty());
        click(&mut rt, "discover");
        assert!(rt.state.manager.error.is_empty());
        assert_eq!(rt.state.manager.results[0]["accountIds"], json!(["456"]));
        click(&mut rt, "manage-sso-0");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert_eq!(rt.state.picker_page, 2);
        assert!(rt.state.manager.portal_menu.is_none());
        rt.update(|s, _| {
            s.managed(
                Auth,
                Ok(json!({"aws":{"sessions":[{"startUrl":url,"state":"expired","isValid":true}]}})),
            );
            s.managed(
                Accounts(url.into()),
                Ok(json!({"accounts":[{"accountId":"late"}]})),
            );
        });
        settle(&mut rt);
        assert!(rt.state.manager.accounts.is_empty());
        assert!(rt.state.manager.chosen.is_empty());
        assert!(rt.find("account-0-123").is_none());
        assert!(rt.find("sso-0").is_some());
    }

    #[test]
    fn cloud_cli_sign_in_and_switch_account_invalidate_old_scope_requests() {
        for (index, provider, task) in [(1, "gcp", Projects), (2, "azure", Subscriptions)] {
            let mut rt = crate::tests::setup("picker");
            click(&mut rt, "picker-tab-2");
            click(&mut rt, provider);
            rt.update(|s, _| {
                s.manager.auth[provider] = json!({
                    "state":"active","identity":"previous","signedIn":true,"cliInstalled":true
                });
            });
            settle(&mut rt);
            click(&mut rt, "provider-login");
            assert!(rt.state.manager.error.contains("Offline"));
            rt.update(|s, _| {
                s.manager.pending.insert(47, task.clone());
                let state = json!({"state":"unavailable","signedIn":false,
                        "cliInstalled":false,"cliInstallHint":"Install the CLI"});
                s.managed(Auth, Ok(json!({(provider):state})));
            });
            settle(&mut rt);
            assert!(rt.find("provider-login").is_none());
            assert!(rt.state.manager.sources[index].is_empty());
            assert!(rt.state.manager.selected[index].is_empty());
            assert!(!rt.state.manager.pending.contains_key(&47));
            rt.update(|s, _| {
                s.manager.auth[provider] =
                    json!({"state":"signed_out","signedIn":false,"cliInstalled":true});
            });
            settle(&mut rt);
            assert!(rt.find("provider-login").is_some());
            assert_eq!(rt.state.operation_id, 0);
        }
    }

    #[test]
    fn cloud_login_copies_only_the_device_code_and_clears_feedback() {
        let mut rt = crate::tests::setup("picker");
        rt.poll = Some(Workspace::poll_cluster_click);
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        click(&mut rt, "picker-tab-2");
        click(&mut rt, "azure");
        rt.update(|s, _| {
            s.managed(Login(false), Ok(json!({
                "id":"fake", "state":"running", "code":"FAKE-1234", "url":"http://test.invalid/auth"
            })));
        });
        settle(&mut rt);
        assert!(rt.find("open-login").is_none());
        click(&mut rt, "copy-login-code");
        assert_eq!(
            clipboard.text().as_deref().map(String::as_str),
            Some("FAKE-1234")
        );
        assert!(rt.find("login-copied").is_some());
        for _ in 0..7 {
            settle(&mut rt);
        }
        assert!(rt.find("login-copied").is_none());
        assert!(rt.find("cancel-login").is_some());
    }

    #[test]
    fn cloud_login_retry_keeps_original_provider_and_dismiss_starts_no_job() {
        let mut rt = crate::tests::setup("picker");
        click(&mut rt, "picker-tab-2");
        click(&mut rt, "gcp");
        let (tx, rx) = mpsc::channel();
        rt.update(|s, _| {
            s.desk.tx = Some(tx);
            s.desk.ready = true;
            s.manager.loaded = true;
            s.demo = false;
            s.sign_in(None);
        });
        let login = || {
            let Request::Manage(token, Method::Post, path, body) = rx
                .try_iter()
                .find(|r| matches!(r, Request::Manage(_, Method::Post, _, _)))
                .expect("missing login request")
            else {
                panic!()
            };
            assert_eq!(path, "cloud/gcp/login");
            assert_eq!(body, json!({"profile":""}));
            token
        };
        let token = login();
        rt.update(|s, _| {
            s.receive(vec![engine::Update::Operation(
                token,
                Ok(json!({"state":"expired"})),
            )]);
            s.manager.provider = 2;
        });
        settle(&mut rt);
        assert!(rt.state.manager.login_failure.contains("expired"));
        click(&mut rt, "retry-login");
        let retry = login();
        assert_ne!(token, retry);
        assert!(rt.find("retry-login").is_none());
        rt.update(|s, _| {
            s.receive(vec![engine::Update::Operation(
                retry,
                Err("gcloud unavailable".into()),
            )]);
        });
        settle(&mut rt);
        assert_eq!(rt.state.manager.login_failure, "gcloud unavailable");
        click(&mut rt, "dismiss-login");
        assert!(rt.state.manager.login_target.is_none());
        assert!(rt.find("retry-login").is_none());
        assert!(
            !rx.try_iter()
                .any(|r| matches!(r, Request::Manage(_, Method::Post, _, _)))
        );
    }

    #[test]
    fn cloud_portal_retry_does_not_register_an_existing_portal_if_add_form_opens() {
        let mut s = Workspace::default();
        let (tx, rx) = mpsc::channel();
        s.desk.tx = Some(tx);
        s.desk.ready = true;
        s.manager.loaded = true;
        s.sso("https://test.invalid/start", "us-west-2");
        let login = || {
            let Request::Manage(token, Method::Post, path, body) = rx
                .try_iter()
                .find(|r| matches!(r, Request::Manage(_, Method::Post, _, _)))
                .expect("missing login request")
            else {
                panic!()
            };
            assert_eq!(path, "cloud/aws/sso/login");
            assert_eq!(
                body,
                json!({"startUrl":"https://test.invalid/start","region":"us-west-2","openBrowser":true})
            );
            token
        };
        s.receive(vec![engine::Update::Operation(
            login(),
            Err("expired".into()),
        )]);
        s.manager.add_sso = true;
        s.manager.portal = TextEdit::new("other.invalid/start");
        s.retry_login();
        s.receive(vec![engine::Update::Operation(
            login(),
            Ok(json!({
                "state":"authorized","startUrl":"https://test.invalid/start","region":"us-west-2"
            })),
        )]);
        assert!(s.manager.login_target.is_none());
        assert_eq!(s.manager.portal.text, "other.invalid/start");
        assert!(
            !rx.try_iter()
                .any(|r| matches!(r, Request::Manage(_, Method::Post, _, _)))
        );
    }

    #[test]
    fn cloud_account_switch_dispatches_and_cancels_the_right_cli_job() {
        for (index, provider) in [(1, "gcp"), (2, "azure")] {
            let mut s = Workspace::default();
            let (tx, rx) = std::sync::mpsc::channel();
            s.desk.tx = Some(tx);
            s.desk.ready = true;
            s.manager.loaded = true;
            s.manager.provider = index;
            s.sign_in(None);
            let Request::Manage(token, Method::Post, path, _) = rx.try_recv().unwrap() else {
                panic!()
            };
            assert_eq!(path, format!("cloud/{provider}/login"));
            s.receive(vec![engine::Update::Operation(
                token,
                Ok(json!({"state":"running","id":"login-42"})),
            )]);
            s.poll_login(false);
            let Request::Manage(stale, Method::Get, path, _) = rx.try_iter()
                .find(|r| matches!(r,Request::Manage(_,Method::Get,path,_) if path.starts_with("cloud/"))).unwrap() else {
                panic!()
            };
            assert_eq!(path, "cloud/login-jobs/login%2D42");
            s.poll_login(true);
            let Request::Manage(_, Method::Delete, cancel, _) = rx.try_recv().unwrap() else {
                panic!()
            };
            assert_eq!(cancel, path);
            assert!(!s.manager.pending.contains_key(&stale));
            s.receive(vec![engine::Update::Operation(
                stale,
                Ok(json!({"state":"succeeded"})),
            )]);
            assert!(
                !rx.try_iter()
                    .any(|r| matches!(r,Request::Manage(_,_,path,_) if path.starts_with("cloud/")))
            );
            assert!(s.manager.job.is_some());
        }
    }

    #[test]
    fn cloud_tab_remount_preserves_results_and_resets_discovery_scope() {
        let mut rt = crate::tests::setup("picker");
        click(&mut rt, "picker-tab-2");
        click(&mut rt, "select-config");
        click(&mut rt, "source-config");
        click(&mut rt, "gcp");
        click(&mut rt, "discover");
        click(&mut rt, "picker-tab-1");
        click(&mut rt, "picker-tab-2");
        assert_eq!(rt.state.manager.provider, 0);
        assert!(rt.state.manager.selected.iter().all(|ids| ids.is_empty()));
        assert!(rt.find("source-aws-demo-east").is_some());
        assert_eq!(rt.state.manager.results[0]["provider"], "gcp");
    }

    #[test]
    fn choose_sso_region_and_cancel_with_keyboard() {
        let mut rt = crate::tests::setup("picker");
        click(&mut rt, "picker-tab-2");
        click(&mut rt, "add-portal");
        click(&mut rt, "login-portal");
        assert!(rt.state.manager.error.is_empty() && rt.state.manager.job.is_none());
        click(&mut rt, "portal-region");
        rt.key(KeyEvent::from(Key::Down));
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(rt.state.manager.region.text, "us-east-2");
        click(&mut rt, "portal-region");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.state.manager.region_choice.is_none());
        assert_eq!(rt.state.picker_page, 2);
        click(&mut rt, "portal-region");
        click(&mut rt, "region-us-west-1");
        assert_eq!(rt.state.manager.region.text, "us-west-1");
    }
    #[test]
    fn short_names_aliases_and_groups_keep_exact_context_identity() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "picker", true);
        let eks = "arn:aws:eks:eu-west-1:123:cluster/example";
        let gke = "gke_project_us-west1_example";
        s.desk.clusters = vec![eks.into(), gke.into(), "aks-stage".into()];
        s.manager.groups = vec![json!({"id":7,"name":"Équipe"})];
        s.manager.assigned = json!({(eks):7});
        assert_eq!(s.manager.caption(eks), "example");
        assert_eq!(s.manager.caption(gke), "example");
        assert_eq!(s.manager.parse(eks).region, "eu-west-1");
        assert_eq!(s.manager.parse(gke).region, "us-west1");
        assert_eq!(s.manager.parse("vcluster:parent:ns:test").name, "test");
        assert_eq!(s.manager.parse("aks-stage").provider, "azure");
        s.manager.aliases = json!({(eks):"Production"});
        for q in ["équi", "prod", "EU-west"] {
            s.desk.filter = TextEdit::new(q);
            assert_eq!(s.options(), [eks]);
        }
        s.desk.filter = TextEdit::new("us-west");
        assert_eq!(s.options(), [gke]);
    }

    #[test]
    fn online_first_uses_only_cached_health_and_keeps_contexts_on_metadata_refresh() {
        let mut s = Workspace::default();
        s.desk.receive(engine::Update::Ready(vec![
            "offline".into(),
            "online".into(),
            "unknown".into(),
        ]));
        let (sender, rx) = mpsc::channel();
        s.desk.tx = Some(sender);
        s.pick(Picker::Cluster);
        s.poll_manager();
        let calls: Vec<_> = rx
            .try_iter()
            .filter_map(|req| {
                if let Request::Manage(_, Method::Post, path, body) = req {
                    Some((path, body))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            calls,
            [(
                "clusters/status/batch".into(),
                json!({"clusters":s.desk.clusters,"cachedOnly":true})
            )]
        );
        s.managed(
            Metadata,
            Ok(json!({"clusters":[{"name":"online","provider":"aws","kubeconfig":"config.dev"}]})),
        );
        assert_eq!(s.manager.parse("online").provider, "aws");
        assert_eq!(s.manager.kubeconfigs["online"], "config.dev");
        s.managed(Statuses, Ok(json!({"statuses":{"online":{"healthy":true,"responseTimeMs":9},"offline":{"healthy":false}}})));
        assert_eq!(s.connected("unknown"), None);
        assert_eq!(s.options(), ["online", "offline", "unknown"]);
        s.manager.keyboard(true);
        assert!(!s.manager.accepts_pointer(120., 60.));
        assert!(!s.manager.accepts_pointer(123., 60.));
        assert!(s.manager.accepts_pointer(126., 60.));
    }

    #[test]
    fn search_arrows_enter_and_double_escape_go_through_the_modal() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "picker", true);
        let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        input(&mut rt, "picker-search", "demo");
        rt.key(KeyEvent::from(Key::Down));
        settle(&mut rt);
        assert_eq!(rt.state.highlight, 1);
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert_eq!(rt.state.desk.picker, Some(Picker::Cluster));
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.state.desk.picker.is_none());
        click(&mut rt, "open-cluster");
        input(&mut rt, "picker-search", "demo");
        rt.key(KeyEvent::from(Key::Down));
        settle(&mut rt);
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(rt.state.desk.current().cluster, "demo-local");
    }

    // An in-memory command queue is the only backend for these mutation tests.
    fn groups_runtime() -> (Runtime<Workspace>, std::sync::mpsc::Receiver<Request>) {
        let mut s = Workspace::default();
        fixture::open(&mut s, "picker", true);
        s.picker_tab(1);
        s.manager.groups = vec![
            json!({"id":7,"name":"Production","description":"maintain this"}),
            json!({"id":15,"name":"Staging"}),
        ];
        s.manager.assigned = json!({"demo-west":7});
        s.manager.aliases = json!({"demo-east":"East coast"});
        s.manager.loaded = true;
        let (tx, rx) = std::sync::mpsc::channel();
        s.desk.ready = true;
        s.desk.tx = Some(tx);
        s.demo = false;
        let mut rt = Runtime::new(s, view::render, (900., 560.), Env::new(false, 1.));
        rt.poll = Some(Workspace::poll_cluster_click);
        rt.frame(0.);
        settle(&mut rt);
        (rt, rx)
    }

    #[test]
    fn double_press_group_edits_in_place_and_blur_saves_once() {
        let (mut rt, rx) = groups_runtime();
        click(&mut rt, "up-7");
        click(&mut rt, "down-15");
        assert!(rx.try_recv().is_err());
        let y = rt.find("group-7").unwrap().1;
        click(&mut rt, "group-7");
        click(&mut rt, "group-7");
        assert_eq!(rt.state.manager.edit, Some(7));
        assert_eq!(rt.find("group-name").unwrap().1, y);
        assert!(rt.find("open-demo-west").is_some());
        rt.update(|s, _| s.manager.name = TextEdit::new("  Primary "));
        click(&mut rt, "group-search");
        let Request::Manage(token, Method::Put, path, body) = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(path, "cluster-groups/7");
        assert_eq!(
            body,
            json!({"name":"Primary","description":"maintain this"})
        );
        assert!(rx.try_recv().is_err());
        rt.update(|s, _| {
            s.receive(vec![engine::Update::Operation(
                token,
                Err("group name in use".into()),
            )])
        });
        settle(&mut rt);
        assert!(rt.find("group-name").is_some());
        assert_eq!(rt.state.manager.error, "group name in use");
        click(&mut rt, "cancel-group");
        assert!(rt.state.manager.edit.is_none());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn unchanged_group_and_cancelled_renames_do_not_submit() {
        let (mut rt, rx) = groups_runtime();
        click(&mut rt, "rename-7");
        click(&mut rt, "group-search");
        assert!(rt.state.manager.edit.is_none());
        assert!(rx.try_recv().is_err());
        for cancel in [false, true] {
            click(&mut rt, "rename-7");
            rt.key(KeyEvent::from(Key::End));
            rt.key(KeyEvent::from(Key::Text(" copy".into())));
            settle(&mut rt);
            assert_eq!(rt.state.manager.name.text, "Production copy");
            assert!(rx.try_recv().is_err(), "typing must not save a draft");
            if cancel {
                click(&mut rt, "cancel-group");
            } else {
                rt.key(KeyEvent::from(Key::Escape));
                settle(&mut rt);
            }
            assert!(rt.state.manager.edit.is_none());
            assert!(rt.find("group-7").is_some());
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn alias_double_press_selects_caption_and_commits_on_blur_with_original_key() {
        let (mut rt, rx) = groups_runtime();
        click(&mut rt, "cluster-name-demo-east");
        click(&mut rt, "cluster-name-demo-east");
        assert_eq!(rt.state.manager.alias.as_deref(), Some("demo-east"));
        assert_eq!(rt.state.manager.alias_text.selected(), "East coast");
        rt.key(KeyEvent::from(Key::Text("  East lab  ".into())));
        settle(&mut rt);
        assert!(
            rx.try_recv().is_err(),
            "alias must remain a draft while focused"
        );
        click(&mut rt, "group-search");
        let Request::Manage(_, Method::Post, path, body) = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(path, "cluster-aliases");
        assert_eq!(body, json!({"clusterName":"demo-east","alias":"East lab"}));
        assert!(rx.try_recv().is_err());
        assert!(rt.state.desk.current().cluster.is_empty());
    }

    #[test]
    fn alias_cancel_escape_and_empty_edit_never_remove_an_existing_alias() {
        let (mut rt, rx) = groups_runtime();
        for action in ["cancel-alias", "escape", "empty"] {
            click(&mut rt, "alias-demo-east");
            assert_eq!(rt.state.manager.alias_text.selected(), "East coast");
            let draft = if action == "empty" { "  " } else { "Draft" };
            rt.key(KeyEvent::from(Key::Text(draft.into())));
            settle(&mut rt);
            assert_eq!(rt.state.manager.alias_text.text, draft);
            assert_eq!(rt.state.operation_id, 0, "before action {action}");
            match action {
                "cancel-alias" => click(&mut rt, action),
                "escape" => {
                    rt.key(KeyEvent::from(Key::Escape));
                    settle(&mut rt);
                }
                _ => click(&mut rt, "group-search"),
            }
            assert!(rt.state.manager.alias.is_none(), "{action}");
            assert!(rx.try_recv().is_err(), "unexpected write on {action}");
            assert_eq!(rt.state.manager.caption("demo-east"), "East coast");
        }
        click(&mut rt, "alias-demo-east");
        rt.key(KeyEvent::from(Key::Text("demo-east".into())));
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        let Request::Manage(_, Method::Delete, path, _) = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(path, "cluster-aliases/demo%2Deast");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn explicit_save_buttons_do_not_duplicate_blur_writes() {
        let (mut rt, rx) = groups_runtime();
        click(&mut rt, "rename-7");
        rt.update(|s, _| s.manager.name = TextEdit::new("New name"));
        click(&mut rt, "save-group");
        assert_eq!(rx.try_iter().count(), 1);
        let (mut rt, rx) = groups_runtime();
        click(&mut rt, "alias-demo-local");
        assert_eq!(rt.state.manager.alias_text.selected(), "demo-local");
        rt.key(KeyEvent::from(Key::Text("Kube lab".into())));
        settle(&mut rt);
        click(&mut rt, "save-alias");
        let Request::Manage(_, Method::Post, _, body) = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(body["alias"], "Kube lab");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn single_press_name_opens_once_and_delayed_open_is_cancelled_on_tab_change() {
        let mut rt = crate::tests::setup("picker");
        rt.poll = Some(Workspace::poll_cluster_click);
        click(&mut rt, "picker-tab-1");
        click(&mut rt, "cluster-name-demo-west");
        click(&mut rt, "picker-tab-0");
        for _ in 0..3 {
            settle(&mut rt);
        }
        assert!(rt.state.desk.current().cluster.is_empty());
        click(&mut rt, "picker-tab-1");
        click(&mut rt, "cluster-name-demo-east");
        for _ in 0..3 {
            settle(&mut rt);
        }
        assert_eq!(rt.state.desk.current().cluster, "demo-east");
        assert!(rt.state.desk.picker.is_none());
    }

    #[test]
    fn spaces_shortcut_exits_all_picker_tabs_without_selecting_a_cluster() {
        for page in 0..3 {
            let mut rt = crate::tests::setup("picker");
            if page != 0 {
                click(&mut rt, &format!("picker-tab-{page}"));
            }
            click(&mut rt, "picker-spaces");
            assert!(rt.state.desk.picker.is_none());
            assert!(rt.state.desk.current().cluster.is_empty());
            assert!(rt.find("new-space").is_some());
            assert_eq!(rt.state.operation_id, 0);
        }
    }

    #[test]
    fn quick_find_reset_group_search_and_cancel_edit() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "picker", true);
        s.manager.groups = vec![json!({"id":7,"name":"Production"})];
        s.manager.assigned = json!({"demo-west":7});
        let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        input(&mut rt, "picker-search", "prod");
        assert_eq!(rt.state.options(), ["demo-west"]);
        click(&mut rt, "picker-tab-1");
        input(&mut rt, "group-search", "east");
        assert!(rt.find("open-demo-east").is_some());
        assert!(rt.find("open-demo-local").is_none());
        click(&mut rt, "alias-demo-east");
        assert!(rt.find("alias").is_some());
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("alias").is_none());
        click(&mut rt, "picker-tab-0");
        assert_eq!(rt.state.options().len(), 3);
        click(&mut rt, "choice-demo-west");
        assert_eq!(rt.state.desk.current().cluster, "demo-west");
    }
}
