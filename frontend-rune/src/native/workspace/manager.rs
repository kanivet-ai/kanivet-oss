//! Cluster picker. Cloud jobs and aliases live in memory, outside workspace checkpoints.
use super::*;
use engine::{Method, Request, Response, enc};
use inventory::{list, val};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    Groups,
    Assignments,
    Aliases,
    Contexts,
    Change,
    Auth,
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

#[derive(Default)]
pub struct Manager {
    pub pending: BTreeMap<u64, Task>,
    loaded: bool,
    pub groups: Vec<Value>,
    pub assigned: Value,
    pub aliases: Value,
    pub edit: Option<u64>,
    pub name: TextEdit,
    pub search: TextEdit,
    pub remove: Option<u64>,
    pub collapsed: BTreeSet<u64>,
    pub assign: Option<String>,
    pub alias: Option<String>,
    pub alias_text: TextEdit,
    pub provider: usize,
    pub auth: Value,
    pub sources: [Vec<Value>; 3],
    pub selected: [BTreeSet<String>; 3],
    pub folded_profiles: BTreeSet<String>,
    pub accounts: BTreeMap<String, Vec<Value>>,
    pub chosen: BTreeMap<String, BTreeSet<String>>,
    pub add_sso: bool,
    pub portal: TextEdit,
    pub portal_menu: Option<String>,
    pub portal_label: TextEdit,
    pub portal_confirm: Option<bool>,
    pub region: TextEdit,
    pub job: Option<(bool, Value)>,
    pub results: Vec<Value>,
    pub discovered_at: Option<u64>,
    pub cache: Value,
    pub roles: BTreeMap<String, String>,
    pub imported: BTreeSet<String>,
    pub importing: Option<Vec<Value>>,
    pub batch: String,
    pub message: String,
    pub error: String,
    running: BTreeMap<u64, Value>,
    queue: VecDeque<Value>,
}
pub const PROVIDERS: [&str; 3] = ["aws", "gcp", "azure"];
impl Manager {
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

    pub fn reset(&mut self) {
        if self.busy() {
            self.error = "Backend restarted. Refresh to check the operation.".into();
        }
        self.pending.clear();
        self.running.clear();
        self.queue.clear();
        self.loaded = false;
        self.job = None;
        self.batch.clear();
        self.importing = None;
    }
    pub fn busy(&self) -> bool {
        self.pending
            .values()
            .any(|a| matches!(a, Change | Import | Batch | Login(_) | Cancel | SavePortal))
            || !self.batch.is_empty()
            || self.job.is_some()
    }
    pub fn discovering(&self) -> bool {
        !self.running.is_empty() || !self.queue.is_empty()
    }
    pub fn caption<'a>(&'a self, context: &'a str) -> &'a str {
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
        if let Some(role) = self
            .roles
            .get(val(r, "id"))
            .map(String::as_str)
            .or_else(|| r["availableRoles"][0].as_str())
        {
            req["ssoRoleName"] = json!(role)
        }
        req
    }
}
impl Workspace {
    pub fn close_picker(&mut self) {
        self.stop_discovery();
        self.desk.picker = None;
        self.picker_page = 0;
        self.manager.importing = None;
        self.manager.portal_confirm = None;
        self.manager.portal_menu = None;
    }
    pub fn picker_tab(&mut self, page: usize) {
        if self.picker_page != page {
            self.stop_discovery();
        }
        self.picker_page = page;
        self.manager.error.clear();
        self.manager.importing = None;
        match page {
            1 => self.load_groups(),
            2 => self.cloud_load(),
            _ => self.highlight = 0,
        }
    }
    pub fn sync_groups(&mut self) {
        if !self.demo && self.desk.tx.is_some() && self.desk.ready && !self.manager.loaded {
            self.load_groups();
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
        let desc = self
            .manager
            .groups
            .iter()
            .find(|r| r["id"] == id)
            .map_or("", |r| val(r, "description"));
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
        if !self.desk.clusters.iter().any(|c| c == cluster) {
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
        if let Some(name) = self.manager.alias.clone() {
            if self.manager.alias_text.text.trim().is_empty() {
                self.group_change(
                    Method::Delete,
                    &format!("cluster-aliases/{}", enc(&name)),
                    Value::Null,
                )
            } else {
                self.group_change(
                    Method::Post,
                    "cluster-aliases",
                    json!({"clusterName":name,"alias":self.manager.alias_text.text.trim()}),
                )
            }
        }
    }
    fn cloud_load(&mut self) {
        if self.demo {
            let f = &fixture::DATA["cloud"];
            self.manager.auth = f["auth"].clone();
            self.manager.sources =
                ["profiles", "projects", "subscriptions"].map(|k| list(f, k).to_vec());
            self.manager.sources[0].sort_by(|a, b| val(a, "name").cmp(val(b, "name")));
            return;
        }
        self.read_picker(Auth, "cloud/auth?force=1");
        self.read_picker(Profiles, "cloud/aws/profiles");
        self.read_picker(Imported, "cloud/imported");
    }
    pub fn provider(&mut self, i: usize) {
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
        if self.manager.busy() {
            return;
        }
        self.manager.error.clear();
        let provider = PROVIDERS[self.manager.provider];
        self.manage(
            Login(false),
            Method::Post,
            &format!("cloud/{provider}/login"),
            json!({"profile":profile.unwrap_or_default()}),
        )
    }
    pub fn sso(&mut self, url: &str, region: &str) {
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
        self.manager.error.clear();
        self.manage(
            Login(true),
            Method::Post,
            "cloud/aws/sso/login",
            json!({"startUrl":start,"region":region,"openBrowser":true}),
        );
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
                json!({"startUrl":url,"label":self.manager.portal_label.text.trim()}),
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
        if self.manager.accounts.remove(url).is_none() {
            self.read_picker(
                Accounts(url.into()),
                &format!("cloud/aws/sso/accounts?startUrl={}", enc(url)),
            );
        } else {
            self.manager.chosen.remove(url);
        }
    }
    pub fn poll_manager(&mut self) {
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
    }
    fn imported(&mut self) {
        self.read_picker(Contexts, "clusters");
        self.read_picker(Imported, "cloud/imported");
        if self.desk.picker == Some(Picker::Cluster) && self.picker_page == 2 {
            self.picker_tab(1)
        }
    }
    pub fn managed(&mut self, t: Task, res: Response) {
        let m = &mut self.manager;
        let v = match res {
            Ok(v) => v,
            Err(e) => {
                if matches!(t, Login(_) | Cancel) {
                    m.job = None
                }
                if t == Progress {
                    m.batch.clear()
                }
                m.error = e;
                return;
            }
        };
        match t {
            Groups => m.groups = list(&v, "groups").to_vec(),
            Assignments => m.assigned = v["assignments"].clone(),
            Aliases => m.aliases = v["aliases"].clone(),
            Contexts => {
                self.desk.clusters = list(&v, "clusters")
                    .iter()
                    .filter_map(|r| r["name"].as_str().map(str::to_owned))
                    .collect();
                self.desk.clusters.sort();
                self.desk.clusters.dedup()
            }
            Change => {
                m.alias = None;
                m.remove = None;
                m.edit = None;
                m.assign = None;
                m.error.clear();
                m.pending
                    .retain(|_, a| !matches!(a, Groups | Assignments | Aliases));
                self.load_groups();
            }
            Profiles => {
                m.sources[0] = list(&v, "profiles").to_vec();
                m.sources[0].sort_by(|a, b| val(a, "name").cmp(val(b, "name")));
                m.refresh_scopes(0)
            }
            Projects => {
                m.sources[1] = list(&v, "projects").to_vec();
                m.refresh_scopes(1)
            }
            Subscriptions => {
                m.sources[2] = list(&v, "subscriptions").to_vec();
                m.refresh_scopes(2)
            }
            Accounts(url) => {
                m.accounts.insert(url, list(&v, "accounts").to_vec());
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
                let valid = |url: &String| {
                    list(&v["aws"], "sessions")
                        .iter()
                        .any(|r| r["startUrl"] == *url && r["isValid"] == true)
                };
                m.accounts.retain(|url, _| valid(url));
                m.chosen.retain(|url, _| valid(url));
                m.auth = v;
                let i = m.provider;
                self.provider(i)
            }
            Login(sso) => match val(&v, "state") {
                "pending" | "running" => m.job = Some((sso, v)),
                "succeeded" | "authorized" => {
                    m.job = None;
                    m.error.clear();
                    m.accounts.clear();
                    m.chosen.clear();
                    m.selected = Default::default();
                    self.grid.sidebar.refresh();
                    if sso && m.add_sso {
                        m.add_sso = false;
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
                    m.error = format!("Sign-in {}. {}", val(&v, "state"), val(&v, "error"))
                }
            },
            SavePortal | Cancel => {
                if let Some(url) = m.portal_menu.take() {
                    m.chosen.remove(&url);
                    m.accounts.remove(&url);
                    m.portal_confirm = None;
                }
                m.job = None;
                self.cloud_load()
            }
            Import => {
                m.message = "Cluster imported".into();
                self.imported()
            }
            Batch => m.batch = val(&v, "jobId").to_string(),
            Progress => {
                m.message = format!("Imported {} of {}", v["successful"], v["total"]);
                if v["inProgress"] != true {
                    m.batch.clear();
                    if v["failed"].as_u64().unwrap_or_default() > 0 {
                        m.error = list(&v, "results")
                            .iter()
                            .filter(|r| r["success"] == false)
                            .map(|r| format!("{} · {}", val(r, "name"), val(r, "error")))
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.read_picker(Contexts, "clusters");
                        self.read_picker(Imported, "cloud/imported");
                    } else {
                        self.imported()
                    }
                }
            }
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
                if !ids.is_empty() {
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
                m.results.push(row)
            }
            m.message = "Offline sample clusters".into();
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
            m.message = format!("{} clusters discovered", m.results.len());
            if !self.demo && m.error.is_empty() {
                m.cache_results(Manager::now());
            }
        }
        self.start_sources();
    }
}
