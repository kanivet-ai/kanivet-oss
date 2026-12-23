//! Selection state belongs to one list and one kind. A bulk review is a
//! snapshot. Never derive write targets from the current row on confirmation.
use super::*;
use actions::Stage;
use inventory::{Item, list, val};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn reference(cluster: &str, k: Kind, item: &Item) -> Value {
    json!({"cluster":cluster,"group":k.2,"version":k.version(),"kind":k.3,"namespace":item.ns,"name":item.name,"source":"live"})
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompareMenu {
    Search(usize),
    Scope(usize, &'static str),
}

#[derive(Default)]
pub struct Baselines {
    pub anchor: [f32; 4],
    pub open: bool,
    pub loading: Option<u64>,
    pub last_applied: bool,
    pub helm_hint: bool,
    pub release: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Other,
    Across,
    Applied,
    Helm,
}

#[derive(Default)]
struct RemoteNamespaces {
    pending: Option<u64>,
    names: Vec<String>,
}

#[derive(Default)]
pub struct Comparison {
    remote: BTreeMap<String, RemoteNamespaces>,
    due: [Option<f64>; 2],
    pub baselines: Baselines,
    pub pane: Id,
    reopen: bool,
    pub queries: [TextEdit; 2],
    pub menu: Option<CompareMenu>,
    pub highlight: usize,
    pub namespace_filters: [String; 2],
    pub dismissed_hint: String,
    pub ruler_height: f32,
    pub changed_lines: [std::collections::BTreeSet<u32>; 2],
    pub indexed: [Vec<Value>; 2],
    pub searched: [String; 2],
    pub searching: [Option<u64>; 2],
    pub search_error: [String; 2],
    pub sides: [Value; 2],
    pub options: BTreeMap<&'static str, bool>,
    pub inline: bool,
    pub unchanged: bool,
    pub edit: Option<usize>,
    pub fields: [TextEdit; 6],
    pub source: usize,
    pub diff: rune_kit::diff::DiffState,
}
pub const SOURCES: [&str; 3] = ["live", "last-applied", "helm"];
pub const FIELDS: [&str; 6] = ["cluster", "group", "version", "kind", "namespace", "name"];
impl Comparison {
    pub fn namespace(&self, n: usize) -> &str {
        let ns = val(&self.sides[n], "namespace");
        if ns.is_empty() {
            &self.namespace_filters[n]
        } else {
            ns
        }
    }
    fn schedule_search(&mut self, n: usize, clock: f64) -> bool {
        let term = self.queries[n].text.trim();
        if self.searched[n] == term {
            return false;
        }
        self.indexed[n].clear();
        self.searching[n] = None;
        self.search_error[n].clear();
        self.searched[n] = term.into();
        self.due[n] = (term.chars().count() >= 2).then_some(clock + 0.150);
        true
    }
    pub fn searching(&self, n: usize) -> bool {
        self.due[n].is_some() || self.searching[n].is_some()
    }
    pub fn complete(side: &Value) -> bool {
        ["cluster", "kind", "version", "name"]
            .iter()
            .all(|k| !val(side, k).is_empty())
    }
    pub fn drift(&self) -> bool {
        let live = |side: &Value| matches!(val(side, "source"), "" | "live");
        self.sides.iter().all(Self::complete) && live(&self.sides[0]) != live(&self.sides[1])
    }
    pub fn edit_side(&mut self, n: usize) {
        self.menu = None;
        let v = &self.sides[n];
        self.fields = FIELDS.map(|k| TextEdit::new(val(v, k)));
        self.source = SOURCES
            .iter()
            .position(|&s| s == val(v, "source"))
            .unwrap_or_default();
        self.edit = Some(n)
    }
}
// Summary paths are dotted field names with selectors for map keys,
// array indices and named list members. Stop at the enclosing YAML block.
pub fn line_for(yaml: &str, path: &str) -> Option<u32> {
    let rows: Vec<_> = yaml.lines().collect();
    let mut start = 0;
    let mut floor = 0;
    let mut rest = path.trim_start_matches('.');
    while !rest.is_empty() {
        let bracket = rest.starts_with('[');
        let token = if bracket {
            let end = rest.find(']')?;
            let key = &rest[1..end];
            rest = &rest[end + 1..];
            key
        } else {
            let end = rest.find(['.', '[']).unwrap_or(rest.len());
            let key = &rest[..end];
            rest = &rest[end..];
            key
        };
        rest = rest.trim_start_matches('.');
        let is_item = bracket && !token.starts_with('"');
        let name = token.trim_matches('"');
        let mut matched = None;
        let mut index = 0;
        for (i, line) in rows.iter().enumerate().skip(start) {
            let t = line.trim_start();
            if t.is_empty() {
                continue;
            }
            let indent = line.len() - t.len();
            if indent < floor {
                break;
            }
            if is_item {
                if !t.starts_with("- ") {
                    continue;
                }
                let direct = name.parse::<usize>().ok() == Some(index);
                index += 1;
                let named = rows[i..]
                    .iter()
                    .take(1)
                    .chain(
                        rows[i + 1..]
                            .iter()
                            .take_while(|r| r.len() - r.trim_start().len() > indent),
                    )
                    .any(|l| {
                        let Some((k, v)) = l.trim().trim_start_matches("- ").split_once(':') else {
                            return false;
                        };
                        matches!(k, "name" | "key" | "mountPath" | "containerPort")
                            && v.trim().trim_matches(['"', '\'']) == name
                    });
                if direct || named {
                    matched = Some((i, indent));
                    break;
                }
            } else if t
                .trim_start_matches("- ")
                .split_once(':')
                .is_some_and(|(k, _)| k.trim_matches(['"', '\'']) == name)
            {
                matched = Some((i, indent));
                break;
            }
        }
        let (i, indent) = matched?;
        if rest.is_empty() {
            return Some(i as u32 + 1);
        }
        start = if is_item { i } else { i + 1 };
        floor = if is_item || rest.starts_with('[') {
            indent
        } else {
            indent + 1
        };
    }
    None
}
// Persist addresses only. Never serialize live manifests, search results,
// unsaved reference fields or the contents of the diff.
pub fn snapshot(active: Option<&actions::Panel>, g: &Grid, cluster: &str) -> Option<Value> {
    let current = active.filter(|p| p.page == Page::Compare);
    let f = current.or(g.comparison.as_deref())?;
    if f.cluster != cluster || !g.leaves.contains_key(&f.comparison.pane) {
        return None;
    }
    let c = &f.comparison;
    let sides: Vec<_> = c
        .sides
        .iter()
        .map(|side| {
            let mut out = json!({"source":val(side,"source")});
            for k in FIELDS {
                out[k] = json!(val(side, k))
            }
            out
        })
        .collect();
    Some(
        json!({"pane":c.pane,"active":current.is_some() || active.is_none()&&c.reopen,"sides":sides,"options":c.options,"inline":c.inline,"unchanged":c.unchanged}),
    )
}
pub fn unpack(cluster: &str, pane: Id, v: &Value) -> Option<Box<actions::Panel>> {
    let mut f = actions::Panel::default();
    f.page = Page::Compare;
    f.cluster = cluster.into();
    let c = &mut f.comparison;
    c.pane = pane;
    c.reopen = v["active"] == true;
    c.unchanged = v["unchanged"] == true;
    c.inline = v["inline"] == true;
    for key in [
        "includeStatus",
        "includeMetadata",
        "keepDefaults",
        "includeUndeclared",
    ] {
        if v["options"][key] == true {
            c.options.insert(key, true);
        }
    }
    for (n, item) in c.sides.iter_mut().enumerate() {
        let side = &v["sides"][n];
        if !SOURCES.contains(&val(side, "source")) {
            return None;
        }
        *item = json!({"source":side["source"]});
        for k in FIELDS {
            let text = side[k].as_str()?;
            if text.len() > 1024 || text.chars().any(char::is_control) {
                return None;
            }
            item[k] = json!(text)
        }
        // Never reconnect a different cluster automatically.
        if side["cluster"] != cluster {
            c.reopen = false
        }
    }
    Some(Box::new(f))
}
impl Workspace {
    pub fn freeze_comparison(&mut self) {
        let front = self.panel.page == Page::Compare;
        self.park_comparison();
        if let Some(f) = &mut self.grid.comparison {
            f.comparison.reopen = front
        }
    }
    pub fn thaw_comparison(&mut self) {
        if self.desk.ready
            && self.desk.picker.is_none()
            && self.panel.page == Page::Closed
            && let Some(f) = &self.grid.comparison
            && f.comparison.reopen
        {
            let focus = self.grid.focus;
            self.resume_comparison(f.comparison.pane);
            self.grid.focus = focus
        }
    }

    pub fn comparison_on(&self, pane: Id) -> bool {
        self.panel.page == Page::Compare
            && (self.panel.comparison.pane == pane
                || (!self.grid.leaves.contains_key(&self.panel.comparison.pane)
                    && self.grid.focus == pane))
    }
    pub fn park_comparison(&mut self) {
        if self.panel.page == Page::Compare {
            let mut f = std::mem::take(&mut self.panel);
            f.pending = None;
            f.comparison.searching = [None; 2];
            f.comparison.due = [None; 2];
            f.comparison.remote.clear();
            f.comparison.indexed = Default::default();
            f.comparison.search_error = Default::default();
            f.comparison.menu = None;
            f.comparison.highlight = 0;
            f.comparison.searched = Default::default();
            self.grid.comparison = Some(Box::new(f));
        }
    }
    pub fn resume_comparison(&mut self, pane: Id) {
        if !self.park_network() {
            return;
        }
        self.park_topology();
        if self.panel.page != Page::Closed {
            return;
        }
        if let Some(f) = self.grid.comparison.take()
            && f.cluster == self.desk.current().cluster
        {
            self.grid.focus = pane;
            self.panel = *f;
            self.panel.comparison.pane = pane;
            if self.panel.data.is_null() {
                self.compare_load();
            }
        }
    }
    pub fn compare_scope_options(&self, n: usize, field: &str) -> Vec<String> {
        let c = &self.panel.comparison;
        let side = &c.sides[n];
        let mut choices = std::collections::BTreeSet::new();
        if field == "cluster" {
            choices.extend(
                self.desk
                    .clusters
                    .iter()
                    .filter(|ctx| !self.manager.context_disabled(ctx))
                    .cloned(),
            );
        } else {
            if val(side, "namespace").is_empty() {
                choices.insert(String::new());
            }
            if side["cluster"] == self.desk.current().cluster {
                choices.extend(
                    self.desk
                        .namespaces
                        .iter()
                        .filter(|v| !v.is_empty())
                        .cloned(),
                );
                for id in self
                    .grid
                    .leaves
                    .values()
                    .flat_map(|l| l.tabs.iter().copied())
                {
                    let d = self.list(id);
                    choices.extend(
                        d.inventory
                            .rows
                            .values()
                            .filter(|v| !v.ns.is_empty())
                            .map(|v| v.ns.clone()),
                    );
                }
            }
            if let Some(remote) = c.remote.get(val(side, "cluster")) {
                choices.extend(remote.names.iter().cloned());
            }
            choices.extend(
                c.sides
                    .iter()
                    .filter(|v| v["cluster"] == side["cluster"] && !val(v, "namespace").is_empty())
                    .map(|v| val(v, "namespace").to_owned()),
            );
        }
        let current = val(side, field);
        if !current.is_empty() {
            choices.insert(current.to_owned());
        }
        choices.into_iter().collect()
    }
    pub fn compare_scope(&mut self, n: usize, field: &str, choice: &str) {
        if !matches!(field, "cluster" | "namespace")
            || !self
                .compare_scope_options(n, field)
                .iter()
                .any(|v| v == choice)
        {
            return;
        }
        let c = &mut self.panel.comparison;
        c.menu = None;
        c.highlight = 0;
        if field == "namespace" && val(&c.sides[n], "namespace").is_empty() {
            c.namespace_filters[n] = choice.into();
            c.indexed[n].clear();
            c.searching[n] = None;
            c.due[n] = None;
            c.searched[n].clear();
        } else {
            c.sides[n][field] = json!(choice);
            c.namespace_filters[n].clear();
            self.compare_load()
        }
    }
    pub fn poll_comparison(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        if self.panel.page != Page::Compare
            || self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.picker.is_some()
            || self.panel.cluster != self.desk.current().cluster
        {
            return false;
        }
        let c = &mut self.panel.comparison;
        // The current watch supplies local namespaces. Other contexts are
        // fetched once per mounted pair, even when both sides share one.
        let allowed = |ctx: &str| {
            !ctx.is_empty()
                && !self.manager.context_disabled(ctx)
                && (ctx == self.desk.current().cluster
                    || self.desk.clusters.iter().any(|name| name == ctx))
        };
        c.remote
            .retain(|ctx, _| allowed(ctx) && c.sides.iter().any(|side| side["cluster"] == *ctx));
        let mut changed = false;
        for n in 0..2 {
            let ctx = val(&c.sides[n], "cluster");
            if allowed(ctx) && ctx != self.desk.current().cluster && !c.remote.contains_key(ctx) {
                self.operation_id += 1;
                c.remote.insert(
                    ctx.into(),
                    RemoteNamespaces {
                        pending: Some(self.operation_id),
                        names: vec![],
                    },
                );
                let path = format!("cluster/namespaces?cluster={}", engine::enc(ctx));
                self.desk
                    .send(engine::Request::Operation(self.operation_id, path, None));
            }
            if c.menu != Some(CompareMenu::Search(n)) || !allowed(ctx) {
                if c.due[n].take().is_some() || c.searching[n].take().is_some() {
                    c.searched[n].clear();
                    changed = true;
                }
                continue;
            }
            changed |= c.schedule_search(n, clock);
            let Some(due) = c.due[n] else { continue };
            if clock < due {
                tx.wake_at_key(rune::WakeKey::new(0x434d5000 + n as u64), due);
                continue;
            }
            c.due[n] = None;
            let mut path = format!(
                "search?q={}&clusters={}&limit=20",
                engine::enc(&c.searched[n]),
                engine::enc(val(&c.sides[n], "cluster"))
            );
            let ns = c.namespace(n);
            if !ns.is_empty() {
                path.push_str(&format!("&namespaces={}", engine::enc(ns)))
            }
            self.operation_id += 1;
            c.searching[n] = Some(self.operation_id);
            self.desk
                .send(engine::Request::Operation(self.operation_id, path, None));
            changed = true;
        }
        changed
    }
    pub fn compare_search_result(&mut self, id: u64, res: &engine::Response) -> bool {
        if self.comparison_baselines(id, res) {
            return true;
        }
        let c = &mut self.panel.comparison;
        if let Some((ctx, remote)) = c.remote.iter_mut().find(|(_, r)| r.pending == Some(id)) {
            remote.pending = None;
            if self.panel.cluster == self.desk.current().cluster
                && c.sides.iter().any(|v| v["cluster"] == *ctx)
                && !self.manager.context_disabled(ctx)
                && let Ok(v) = res
            {
                remote.names = list(v, "namespaces")
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() <= 63
                            && s.bytes()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                    })
                    .map(str::to_owned)
                    .collect();
            }
            return true;
        }
        let Some(n) = c.searching.iter().position(|v| *v == Some(id)) else {
            return false;
        };
        c.searching[n] = None;
        if c.menu != Some(CompareMenu::Search(n))
            || c.searched[n] != c.queries[n].text.trim()
            || self.panel.cluster != self.desk.current().cluster
        {
            return true;
        }
        match res{
            Err(e)=>c.search_error[n]=e.clone(),
            Ok(v)=>c.indexed[n]=list(v,"results").iter().map(|r|&r["resource"])
                .filter(|r|r["cluster"]==c.sides[n]["cluster"]&&!val(r,"name").is_empty()&&!val(r,"kind").is_empty())
                .map(|r| json!({"cluster":r["cluster"],"group":val(r,"group"),"version":val(r,"version"),"kind":r["kind"],"namespace":val(r,"namespace"),"name":r["name"]})).collect(),
        }
        true
    }
    pub fn compare_candidates(&self, n: usize) -> Vec<Value> {
        let c = &self.panel.comparison;
        let term = c.queries[n].text.trim().to_lowercase();
        if term.chars().count() < 2 {
            return vec![];
        }
        let side = &c.sides[n];
        let ns = c.namespace(n);
        let mut results = vec![];
        if side["cluster"] == self.desk.current().cluster {
            for id in self
                .grid
                .leaves
                .values()
                .flat_map(|l| l.tabs.iter().copied())
            {
                let d = self.list(id);
                for key in &*d.inventory.visible {
                    let Some(item) = d.inventory.rows.get(key) else {
                        continue;
                    };
                    if !ns.is_empty() && item.ns != ns || !item.name.to_lowercase().contains(&term)
                    {
                        continue;
                    }
                    results.push(reference(&d.current().cluster, d.current().kind, item));
                    if results.len() >= 20 {
                        break;
                    }
                }
            }
        }
        if c.searched[n] == c.queries[n].text.trim() {
            results.extend(c.indexed[n].iter().cloned())
        }
        let mut seen = std::collections::BTreeSet::new();
        results.retain(|v| {
            seen.insert(format!(
                "{}/{}/{}/{}",
                v["group"], v["kind"], v["namespace"], v["name"]
            ))
        });
        results.truncate(20);
        results
    }
    pub fn set_candidate(&mut self, n: usize, mut v: Value) {
        let c = &mut self.panel.comparison;
        if v["cluster"] != c.sides[n]["cluster"]
            || val(&v, "name").is_empty()
            || (!c.namespace(n).is_empty() && val(&v, "namespace") != c.namespace(n))
        {
            return;
        }
        if val(&v, "version").is_empty() {
            v["version"] = json!("v1")
        }
        c.menu = None;
        c.highlight = 0;
        c.namespace_filters[n].clear();
        v["source"] = c.sides[n]["source"].clone();
        c.sides[n] = v;
        c.queries[n] = TextEdit::default();
        self.compare_load()
    }

    pub fn clear_checks(&mut self, id: Id) {
        self.filter_mut(id).checked.clear();
        self.grid.range_anchor = None;
    }

    pub fn toggle_check(&mut self, id: Id, key: &str, uid: &str, shift: bool) {
        let d = self.list(id);
        if !d.inventory.rows.get(key).is_some_and(|row| row.uid == uid) {
            return;
        }
        let watch = d.watch_id;
        // The last click is the anchor even if it unchecked the row. Preserve
        // earlier selections and only extend across the current visible order.
        if let Some(anchor) = self
            .grid
            .range_anchor
            .as_ref()
            .filter(|a| shift && a.id == id && a.watch == watch)
        {
            let keys = self.visible_in(id);
            let Some(end) = keys.iter().position(|k| *k == key) else {
                return;
            };
            let start = keys
                .iter()
                .position(|k| *k == anchor.key && d.inventory.rows[*k].uid == anchor.uid)
                .unwrap_or(end);
            let range = keys[start.min(end)..=start.max(end)]
                .iter()
                .map(|&k| (k.to_string(), d.inventory.rows[k].uid.clone()))
                .collect::<Vec<_>>();
            self.filter_mut(id).checked.extend(range);
        } else {
            let checked = &mut self.filter_mut(id).checked;
            if checked.get(key).is_some_and(|u| u == uid) {
                checked.remove(key);
            } else {
                checked.insert(key.into(), uid.into());
            }
        }
        self.grid.range_anchor = Some(panes::RangeAnchor {
            id,
            watch,
            key: key.into(),
            uid: uid.into(),
        });
    }
    pub fn toggle_all(&mut self, id: Id) {
        let rows: Vec<_> = self
            .visible_in(id)
            .into_iter()
            .map(|key| {
                (
                    key.to_owned(),
                    self.list(id).inventory.rows[key].uid.clone(),
                )
            })
            .collect();
        let checked = &mut self.filter_mut(id).checked;
        if rows.iter().all(|(k, uid)| checked.get(k) == Some(uid)) {
            for (key, _) in rows {
                checked.remove(&key);
            }
        } else {
            checked.extend(rows)
        }
    }
    pub fn bulk_menu(&self, id: Id) -> Vec<&'static str> {
        let mut menu = vec!["Delete", "Remove Finalizers", "Force Refresh"];
        if self.filter(id).is_some_and(|f| f.checked.len() == 2) {
            menu.push("Compare")
        }
        if matches!(
            self.list(id).current().kind.3,
            "Deployment" | "StatefulSet" | "DaemonSet"
        ) {
            menu.push("Restart All")
        }
        menu
    }
    pub fn open_selection(&mut self, id: Id, action: &str) {
        if self.grid.pane_of(id).is_none() || self.panel.page != Page::Closed {
            return;
        }
        let Some(choices) = self.filter(id) else {
            return;
        };
        let d = self.list(id);
        let kind = d.current().kind;
        let cluster = &d.current().cluster;
        let rows: Vec<_> = d
            .inventory
            .visible
            .iter()
            .filter_map(|k| {
                let item = d.inventory.rows.get(k)?;
                (choices.checked.get(k) == Some(&item.uid) && !item.uid.is_empty()).then_some(item)
            })
            .collect();
        if rows.len() != choices.checked.len()
            || rows.is_empty()
            || cluster != &self.desk.current().cluster
        {
            self.notice = Some(
                "The selection changed. Clear the selection and reselect the resources.".into(),
            );
            return;
        }
        let op = match action {
            "Compare" if rows.len() == 2 => {
                self.open_comparison([
                    reference(cluster, kind, rows[0]),
                    reference(cluster, kind, rows[1]),
                ]);
                return;
            }
            "Delete" => "delete",
            "Force Refresh" => "forceRefresh",
            "Remove Finalizers" => "clearFinalizers",
            "Restart All" => "restart",
            _ => return,
        };
        let api = kind.api_version();
        let targets:Vec<_>=rows.iter().map(|item|json!({"apiVersion":api,"kind":kind.3,"namespace":item.ns,"name":item.name,"uid":item.uid,"resourceVersion":item.rv})).collect();
        let snapshot =
            json!({"list":id,"action":action,"op":op,"cluster":cluster,"targets":targets});
        self.open_target(Page::Bulk, snapshot);
        if self.panel.page == Page::Bulk && !self.demo {
            self.bulk_submit(true)
        }
    }
    pub fn bulk_submit(&mut self, dry: bool) {
        let f = &self.panel;
        if f.page != Page::Bulk
            || f.pending.is_some()
            || self.demo
            || f.loaded
            || (!dry && f.section != "ready")
        {
            return;
        }
        let mut body = f.target.clone();
        if body["cluster"] != self.desk.current().cluster {
            return;
        }
        body["dryRun"] = json!(dry);
        self.panel.section.clear();
        self.dispatch(
            if dry { Stage::Validate } else { Stage::Commit },
            "workspace/bulk".into(),
            Some(body),
        )
    }
    pub fn bulk_response(&mut self, stage: Stage, v: Value) {
        let f = &mut self.panel;
        let results = list(&v, "results");
        let targets = f.target["targets"].as_array_mut().unwrap();
        if results.len() != targets.len()
            || results
                .iter()
                .zip(targets.iter())
                .any(|(r, t)| r["uid"] != t["uid"])
        {
            f.error = "Unexpected resource identities. Refresh the list before continuing.".into();
            return;
        }
        for (t, r) in targets.iter_mut().zip(results) {
            t["resourceVersion"] = r["version"].clone()
        }
        if stage == Stage::Validate && v["failed"] == 0 {
            f.section = "ready".into()
        } else if stage == Stage::Commit {
            f.loaded = true;
            let id = f.target["list"].as_u64().unwrap() as Id;
            if v["committed"] == true && self.grid.pane_of(id).is_some() {
                let checked = &mut self.filter_mut(id).checked;
                for r in results.iter().filter(|r| r["applied"] == true) {
                    checked.remove(&format!("{}/{}", val(r, "namespace"), val(r, "name")));
                }
                self.refresh_list(id);
            }
        }
        self.panel.data = v;
    }

    fn comparison_subject(&self) -> Option<Value> {
        let f = &self.panel;
        let d = self.inspected();
        let row = d.item()?;
        let t = d.current();
        (f.page == Page::Actions
            && f.cluster == self.desk.current().cluster
            && f.cluster == t.cluster
            && f.kind() == t.kind.3
            && f.target["apiVersion"] == t.kind.api_version()
            && f.name() == row.name
            && f.ns() == row.ns
            && !row.uid.is_empty()
            && f.target["uid"] == row.uid
            && f.target["resourceVersion"] == row.rv)
            .then(|| reference(&f.cluster, t.kind, row))
    }

    pub fn comparison_context(&self) -> Option<&str> {
        self.desk
            .clusters
            .iter()
            .find(|k| {
                !k.is_empty() && **k != self.panel.cluster && !self.manager.context_disabled(k)
            })
            .map(String::as_str)
    }

    /// The inspector menu needs the availability flags, never the manifests.
    /// Keep this request independent of the panel so closing the popup can never
    /// be delayed by a blocked network request.
    pub fn compare_inspected(&mut self) {
        let Some(subject) = self.comparison_subject() else {
            self.notice = Some("The inspected resource changed. Reopen More.".into());
            return;
        };
        let hint = self
            .inspected()
            .detail
            .as_ref()
            .and_then(|d| d.as_ref().ok())
            .filter(|d| d["metadata"]["uid"] == self.panel.target["uid"])
            .is_some_and(|d| {
                !val(&d["metadata"]["annotations"], "meta.helm.sh/release-name").is_empty()
            });
        let b = &mut self.panel.comparison.baselines;
        b.open = true;
        b.helm_hint = hint;
        if self.demo || !self.desk.ready {
            return;
        }
        let params = FIELDS
            .map(|k| format!("{k}={}", engine::enc(val(&subject, k))))
            .join("&");
        self.operation_id += 1;
        b.loading = Some(self.operation_id);
        self.desk.send(engine::Request::Operation(
            self.operation_id,
            format!("compare/baselines?{params}"),
            None,
        ));
    }

    fn comparison_baselines(&mut self, id: u64, res: &engine::Response) -> bool {
        if self.panel.comparison.baselines.loading != Some(id) {
            return false;
        }
        let valid = self.comparison_subject().is_some();
        let b = &mut self.panel.comparison.baselines;
        b.loading = None;
        if !valid || !b.open {
            return true;
        }
        if let Ok(v) = res {
            b.last_applied = v["lastApplied"] == true;
            b.release = val(v, "helmRelease")
                .chars()
                .filter(|ch| !ch.is_control())
                .take(253)
                .collect();
        }
        true
    }

    pub fn launch_comparison(&mut self, choice: Launch) {
        let b = &self.panel.comparison.baselines;
        if !b.open {
            return;
        }
        let Some(live) = self.comparison_subject() else {
            self.panel_close();
            self.notice = Some("The inspected resource changed. Reopen More.".into());
            return;
        };
        let mut a = live.clone();
        let mut other = live;
        match choice {
            Launch::Other => other = json!({"cluster":self.panel.cluster,"source":"live"}),
            Launch::Across => {
                let Some(cluster) = self.comparison_context() else {
                    return;
                };
                other["cluster"] = json!(cluster);
            }
            Launch::Applied if b.loading.is_none() && b.last_applied => {
                a["source"] = json!("last-applied")
            }
            Launch::Helm if b.loading.is_none() && !b.release.is_empty() => {
                a["source"] = json!("helm")
            }
            _ => return,
        }
        self.open_comparison([a, other]);
    }
    pub fn compare_empty(&mut self) {
        let cluster = &self.desk.current().cluster;
        let seed = json!({"cluster":cluster,"kind":"Pod","version":"v1","source":"live"});
        self.open_comparison([seed.clone(), seed])
    }
    fn open_comparison(&mut self, sides: [Value; 2]) {
        self.open_panel(Page::Compare);
        if self.panel.page != Page::Compare {
            return;
        }
        self.grid.comparison = None;
        self.panel.comparison.pane = self.grid.focus;
        self.panel.comparison.sides = sides;
        self.compare_load()
    }
    /// Resource labels are links. The A/B badge separately exposes manual reference editing.
    pub fn inspect_comparison_side(&mut self, n: usize) {
        let Some(side) = self.panel.comparison.sides.get(n) else {
            return;
        };
        if self.panel.page != Page::Compare
            || self.panel.cluster != self.desk.current().cluster
            || !Comparison::complete(side)
        {
            return;
        }
        let cluster = val(side, "cluster").to_owned();
        let group = val(side, "group");
        let version = val(side, "version");
        let link = inspection::Link {
            api: if group.is_empty() {
                version.into()
            } else {
                format!("{group}/{version}")
            },
            kind: val(side, "kind").into(),
            name: val(side, "name").into(),
            namespace: val(side, "namespace").into(),
            uid: String::new(),
        };
        if !link.valid() {
            self.notice = Some("The linked resource is not supported.".into());
            return;
        }
        let switching = cluster != self.desk.current().cluster;
        if self.manager.context_disabled(&cluster)
            || switching && !self.desk.clusters.contains(&cluster)
        {
            self.notice = Some("The comparison context is unavailable.".into());
            return;
        }
        self.park_comparison();
        if switching {
            self.desk.picker = Some(Picker::Cluster);
            self.choose(&cluster);
            if cluster != self.desk.current().cluster {
                return;
            }
            self.park_topology();
            self.park_comparison();
        }
        // Prefer the normal selected-row inspector when a matching watch is mounted.
        // Never reuse a namespace/name match from another API group or context.
        let key = format!("{}/{}", link.namespace, link.name);
        let hit = self
            .grid
            .leaves
            .values()
            .flat_map(|l| l.tabs.iter().copied())
            .find(|&id| {
                let d = self.list(id);
                let k = d.current().kind;
                d.current().cluster == cluster
                    && k.3 == link.kind
                    && k.api_version() == link.api
                    && d.inventory
                        .rows
                        .get(&key)
                        .is_some_and(|row| row.name == link.name && row.ns == link.namespace)
            });
        if let Some(id) = hit {
            self.record();
            self.select_from(id, &key)
        } else {
            self.follow_link(link, false);
            self.collapsed = false;
        }
    }

    pub fn set_comparison_side(&mut self) {
        let c = &mut self.panel.comparison;
        let Some(n) = c.edit else { return };
        let mut side = json!({"source":SOURCES[c.source]});
        for (i, key) in FIELDS.iter().enumerate() {
            side[*key] = json!(c.fields[i].text.trim())
        }
        if ["cluster", "version", "kind", "name"]
            .iter()
            .any(|k| val(&side, k).is_empty())
            || !self.desk.clusters.iter().any(|k| side["cluster"] == *k)
        {
            self.panel.error =
                "Choose a known context, API version, kind and resource name.".into();
            return;
        }
        c.sides[n] = side;
        c.namespace_filters[n].clear();
        c.queries[n] = TextEdit::default();
        c.edit = None;
        self.panel.error.clear();
        self.compare_load()
    }
    pub fn compare_load(&mut self) {
        let f = &mut self.panel;
        if f.page != Page::Compare || f.comparison.edit.is_some() {
            return;
        }
        // Abandon an old read when controls change before the response.
        // panel_response validates the operation token before applying data.
        f.pending = None;
        f.error.clear();
        f.comparison.searching = [None; 2];
        f.comparison.due = [None; 2];
        f.comparison.indexed = Default::default();
        f.comparison.search_error = Default::default();
        f.comparison.changed_lines = Default::default();
        f.comparison.menu = None;
        f.comparison.highlight = 0;
        f.comparison.searched = Default::default();
        f.comparison.diff = Default::default();
        f.data = Value::Null;
        let [a, b] = &f.comparison.sides;
        if !Comparison::complete(a) || !Comparison::complete(b) {
            return;
        }
        if f.comparison.sides.iter().any(|side| {
            let ctx = val(side, "cluster");
            self.manager.context_disabled(ctx)
                || (ctx != self.desk.current().cluster
                    && !self.desk.clusters.iter().any(|k| k == ctx))
        }) {
            f.error = "The comparison context is unavailable.".into();
            return;
        }
        if self.demo {
            let side = |v: &Value| json!({"ref":v,"label":format!("{}/{}",val(v,"namespace"),val(v,"name")),"yaml":format!("kind: {}\nmetadata:\n  name: {}\n  namespace: {}",val(v,"kind"),val(v,"name"),val(v,"namespace"))});
            let mut changes = vec![];
            for key in ["name", "namespace", "kind"] {
                if a[key] != b[key] {
                    changes.push(json!({"path":if key=="kind" {key.into()}else{format!("metadata.{key}")},"type":"changed","a":a[key],"b":b[key]}))
                }
            }
            let data = json!({"a":side(a),"b":side(b),"stats":{"changed":changes.len(),"added":0,"removed":0},"changes":changes,"identical":changes.is_empty(),"notes":["Offline sample compares identifying fields only."]});
            self.compare_response(data);
            return;
        }
        let payload = json!({"a":a,"b":b,"options":f.comparison.options});
        self.dispatch(Stage::Read, "compare".into(), Some(payload));
    }
    pub fn compare_response(&mut self, v: Value) {
        use rune_kit::diff::{DiffMode, DiffState, FileDiff};
        let c = &mut self.panel.comparison;
        // A final line break is a serialization detail of the YAML writer.
        let normalized = |key: &str| {
            let text = val(&v[key], "yaml");
            if text.is_empty() || text.ends_with('\n') {
                text.to_owned()
            } else {
                format!("{text}\n")
            }
        };
        c.diff = DiffState::new(vec![FileDiff::from_texts(
            "Comparison.yaml",
            &normalized("a"),
            &normalized("b"),
        )]);
        c.changed_lines = Default::default();
        for line in c
            .diff
            .files()
            .iter()
            .flat_map(|f| &f.hunks)
            .flat_map(|h| &h.lines)
        {
            use rune_kit::diff::LineKind;
            match (line.kind, line.old, line.new) {
                (LineKind::Removed, Some(n), _) => {
                    c.changed_lines[0].insert(n);
                }
                (LineKind::Added, _, Some(n)) => {
                    c.changed_lines[1].insert(n);
                }
                _ => (),
            }
        }
        c.diff.set_mode(if c.inline {
            DiffMode::Unified
        } else {
            DiffMode::Split
        });
        c.diff.set_gaps_expanded(c.unchanged);
        self.panel.data = v;
    }
    pub fn reveal_comparison(&mut self, index: usize, tx: &mut rune::Tx) {
        use rune_kit::diff::{DiffLine, LineRef, Side};
        let f = &mut self.panel;
        if f.page != Page::Compare || f.pending.is_some() {
            return;
        }
        let Some(path) = f.data["summary"][index]["paths"][0]
            .as_str()
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        for (key, side) in [("b", Side::New), ("a", Side::Old)] {
            if let Some(line) = line_for(val(&f.data[key], "yaml"), path) {
                let at = LineRef::new(side, line);
                let diff = &mut f.comparison.diff;
                diff.scroll_to_line(0, at, tx);
                diff.set_cursor(Some(DiffLine { file: 0, at }));
                tx.focus("compare-diff", true);
                break;
            }
        }
    }
    pub fn compare_draft(&mut self, reconcile: bool) {
        let v = &self.panel.data;
        if self.panel.page != Page::Compare
            || self.panel.pending.is_some()
            || self.panel.cluster != self.desk.current().cluster
            || v["identical"] != false
            || ["a", "b"].iter().any(|k| !val(&v[k], "error").is_empty())
        {
            return;
        }
        let left = val(&v["a"], "label");
        let right = val(&v["b"], "label");
        let mut draft = if reconcile {
            format!(
                "Reconcile the drift between {left} and {right}: decide which side is intended and make the other match."
            )
        } else {
            format!(
                "Explain the meaningful differences between {left} and {right} and which of them matter."
            )
        };
        let count = |key: &str| v["stats"][key].as_u64().unwrap_or_default();
        draft.push_str(&format!(
            "\n\nA: {left}\nB: {right}\n{} added, {} removed, {} changed",
            count("added"),
            count("removed"),
            count("changed")
        ));
        for item in list(v, "summary") {
            draft.push_str(&format!("\n* {}", val(item, "title")));
        }
        let changes = list(v, "changes");
        for change in changes.iter().take(80) {
            draft.push_str(&format!(
                "\n{} {}: {} -> {}",
                val(change, "type"),
                val(change, "path"),
                val(change, "a"),
                val(change, "b")
            ));
        }
        if changes.len() > 80 {
            draft.push_str(&format!("\n…{} more", changes.len() - 80));
        }
        self.open_panel(Page::Chat);
        if self.panel.page == Page::Chat {
            self.panel.first = TextEdit::new(draft.chars().take(16384).collect::<String>());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    #[test]
    fn comparison_snapshot_and_summary_jump() {
        let yaml = "metadata:\n  labels:\n    app.io/name: prod\nspec:\n  containers:\n  - image: alpine\n    name: one\n  - image: busybox\n    name: two";
        assert_eq!(line_for(yaml, r#"metadata.labels["app.io/name"]"#), Some(3));
        assert_eq!(line_for(yaml, "spec.containers[two].image"), Some(8));
        assert_eq!(line_for(yaml, "spec.containers[0].name"), Some(7));
        assert_eq!(line_for(yaml, "spec.absent"), None);
        let mut rt = setup("pods");
        for key in ["check-0", "check-1", "bulk-actions", "option-3", "inline"] {
            click(&mut rt, key)
        }
        let s = &rt.state;
        let mut saved = snapshot(Some(&s.panel), &s.grid, &s.panel.cluster).unwrap();
        assert!(!saved.to_string().contains("yaml"));
        let f = unpack(&s.panel.cluster, 42, &saved).unwrap();
        assert!(f.comparison.inline && f.comparison.reopen && f.data.is_null());
        assert_eq!(f.comparison.pane, 42);
        saved["sides"][1]["cluster"] = json!("another");
        assert!(
            !unpack(&s.panel.cluster, 42, &saved)
                .unwrap()
                .comparison
                .reopen
        );
    }
    #[test]
    fn compare_selected_rows_and_edit_sources() {
        let mut rt = setup("pods");
        let id = rt.state.grid.active().unwrap();
        click(&mut rt, "check-0");
        assert!(!rt.state.bulk_menu(id).contains(&"Compare"));
        click(&mut rt, "check-1");
        assert!(rt.state.bulk_menu(id).contains(&"Compare"));
        click(&mut rt, "bulk-actions");
        click(&mut rt, "option-3");
        assert_eq!(rt.state.panel.page, Page::Compare, "{:?}", rt.state.notice);
        assert!(rt.state.panel.data["stats"]["changed"].as_u64().unwrap() >= 1);
        let first = rt.state.panel.comparison.sides[0].clone();
        for key in [
            "includeStatus",
            "inline",
            "changes-only",
            "swap",
            "compare-A",
        ] {
            click(&mut rt, key)
        }
        let c = &rt.state.panel.comparison;
        assert!(c.options["includeStatus"] && c.inline && c.unchanged);
        assert_eq!(c.sides[1], first);
        assert_eq!(c.edit, Some(0));
        click(&mut rt, "compare-cancel");
        click(&mut rt, "compare-B");
        click(&mut rt, "compare-apply");
        assert!(
            rt.state.panel.comparison.edit.is_none(),
            "{}",
            rt.state.panel.error
        );
        click(&mut rt, "panel-close");
        click(&mut rt, "clear-selection");
        assert!(rt.state.filter(id).unwrap().checked.is_empty());
    }
    #[test]
    fn compare_switch_back_search_and_manual_reference() {
        let mut rt = setup("pods");
        for key in [
            "check-0",
            "check-1",
            "bulk-actions",
            "option-3",
            "inline",
            "active-list",
        ] {
            click(&mut rt, key)
        }
        assert_eq!(rt.state.panel.page, Page::Closed);
        click(&mut rt, "compare-tab");
        assert!(rt.state.panel.comparison.inline);
        crate::tests::input(&mut rt, "compare-search-1", "checkout");
        click(&mut rt, "compare-match-0");
        assert!(val(&rt.state.panel.comparison.sides[1], "name").starts_with("checkout"));
        click(&mut rt, "compare-1-last-applied");
        assert_eq!(rt.state.panel.comparison.sides[1]["source"], "last-applied");
        click(&mut rt, "compare-B");
        crate::tests::input(&mut rt, "compare-name", "extra");
        click(&mut rt, "compare-apply");
        assert!(val(&rt.state.panel.comparison.sides[1], "name").contains("extra"));
        click(&mut rt, "explain-diff");
        assert_eq!(rt.state.panel.page, Page::Chat);
        assert!(rt.state.panel.first.text.contains("Explain"));
        assert!(rt.state.panel.pending.is_none());
    }
    fn opened_compare() -> rune::Runtime<Workspace> {
        let mut rt = setup("pods");
        for key in ["check-0", "check-1", "bulk-actions", "option-3"] {
            click(&mut rt, key)
        }
        rt
    }

    #[test]
    fn comparison_resource_links_select_the_exact_object_and_restore_the_diff() {
        let mut rt = opened_compare();
        click(&mut rt, "inline");
        click(&mut rt, "compare-1-helm");
        for (i, key) in ["compare-inspect-0", "compare-inspect-1"]
            .into_iter()
            .enumerate()
        {
            let side = rt.state.panel.comparison.sides[i].clone();
            click(&mut rt, key);
            assert_eq!(rt.state.panel.page, Page::Closed);
            let item = rt.state.inspected().item().unwrap();
            assert_eq!(item.name, side["name"]);
            assert_eq!(item.ns, side["namespace"]);
            assert_eq!(rt.state.inspected().current().cluster, side["cluster"]);
            assert!(!rt.state.collapsed && rt.state.grid.comparison.is_some());
            click(&mut rt, "compare-tab");
            assert!(rt.state.panel.comparison.inline);
            assert_eq!(rt.state.panel.comparison.sides[1]["source"], "helm");
        }
        let cluster = rt.state.desk.current().cluster.clone();
        rt.update(|s, _| {
            s.panel.comparison.sides[1]["cluster"] = json!("missing");
            s.inspect_comparison_side(1);
        });
        assert_eq!(rt.state.panel.page, Page::Compare);
        assert!(rt.state.notice.is_some());
        assert_eq!(rt.state.desk.current().cluster, cluster);
        assert!(rt.state.desk.tx.is_none());
    }

    #[test]
    fn comparison_sources_require_complete_references_and_match_live_defaults() {
        let mut rt = setup("pods");
        rt.update(|s, _| s.compare_empty());
        settle(&mut rt);
        for n in 0..2 {
            for source in SOURCES {
                let key = format!("compare-{n}-{source}");
                assert!(
                    rt.elements()
                        .iter()
                        .any(|e| e.key.as_deref() == Some(&key) && e.disabled)
                );
            }
        }
        let mut rt = opened_compare();
        rt.update(|s, _| {
            let c = &mut s.panel.comparison;
            c.sides[0].as_object_mut().unwrap().remove("source");
            assert!(!c.drift());
            c.sides[1]["source"] = json!("helm");
            assert!(c.drift());
            c.sides[0]["version"] = json!("");
            assert!(!c.drift());
            s.compare_load();
        });
        settle(&mut rt);
        assert!(rt.find("compare-empty").is_some());
        assert!(rt.find("compare-diff").is_none());
    }

    #[test]
    fn comparison_drift_review_includes_summary_and_limited_changes_without_dispatch() {
        let mut rt = opened_compare();
        click(&mut rt, "compare-0-helm");
        click(&mut rt, "includeUndeclared");
        assert!(rt.state.panel.comparison.drift());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("Reconcile drift"))
        );
        rt.update(|s,_|{
            let v=&mut s.panel.data;
            v["summary"]=json!([{"title":"Container image"}]);
            v["changes"]=Value::Array((0..83).map(|i|json!({"path":format!("spec.{i}"),"type":"changed","a":"one","b":"two"})).collect());
        });
        click(&mut rt, "reconcile");
        assert_eq!(rt.state.panel.page, Page::Chat);
        let text = &rt.state.panel.first.text;
        assert!(text.contains("* Container image") && text.contains("changed spec.79: one -> two"));
        assert!(!text.contains("spec.80") && text.ends_with("…3 more"));
        assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
    }
    #[test]
    fn inspector_baselines_defer_reads_until_a_declared_source_exists() {
        for (key, source) in [
            ("compare-applied", "last-applied"),
            ("compare-release", "helm"),
        ] {
            let mut rt = setup("detail");
            click(&mut rt, "more");
            click(&mut rt, "compare-resource");
            assert!(rt.find("compare-with").is_some());
            assert!(rt.find(key).is_none());
            rt.update(|s, _| {
                let b = &mut s.panel.comparison.baselines;
                b.loading = Some(91);
                b.helm_hint = true;
            });
            settle(&mut rt);
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some(key) && e.disabled)
            );
            rt.update(|s, _| {
                let result = Ok(json!({"lastApplied":true,"helmRelease":"store"}));
                assert!(!s.compare_search_result(88, &result));
                assert_eq!(s.panel.comparison.baselines.loading, Some(91));
                assert!(s.compare_search_result(91, &result));
            });
            settle(&mut rt);
            click(&mut rt, key);
            let f = &rt.state.panel;
            assert_eq!(f.page, Page::Compare);
            assert_eq!(f.comparison.sides[0]["source"], source);
            assert_eq!(f.comparison.sides[1]["source"], "live");
            assert_eq!(f.comparison.sides[0]["name"], f.comparison.sides[1]["name"]);
            assert!(f.comparison.drift() && f.pending.is_none() && rt.state.desk.tx.is_none());
        }
    }

    #[test]
    fn inspector_compare_rejects_replacements_and_ignores_dismissed_reads() {
        let mut rt = setup("detail");
        click(&mut rt, "more");
        click(&mut rt, "compare-resource");
        rt.update(|s, _| {
            let key = s.panel.key();
            s.panel.comparison.baselines.loading = Some(77);
            s.inspected_mut().inventory.rows.get_mut(&key).unwrap().uid = "replacement".into();
            assert!(s.compare_search_result(77, &Ok(json!({"lastApplied":true}))));
            assert!(!s.panel.comparison.baselines.last_applied);
            s.launch_comparison(Launch::Other);
            assert_eq!(s.panel.page, Page::Closed);
        });
        let mut rt = setup("detail");
        click(&mut rt, "more");
        click(&mut rt, "compare-resource");
        rt.update(|s, _| s.panel.comparison.baselines.loading = Some(82));
        rt.key(rune::KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("compare-with").is_none());
        rt.update(|s, _| {
            assert!(!s.compare_search_result(82, &Ok(json!({"helmRelease":"late"}))));
            assert_eq!(s.panel.page, Page::Closed);
            assert!(s.desk.tx.is_none());
        });
    }

    #[test]
    fn inspector_compare_with_and_across_preserve_subject_and_context() {
        let mut rt = setup("detail");
        for key in ["more", "compare-resource", "compare-across"] {
            click(&mut rt, key)
        }
        let sides = &rt.state.panel.comparison.sides;
        assert_eq!(sides[0]["cluster"], "demo-west");
        assert_eq!(sides[1]["cluster"], "demo-east");
        assert_eq!(sides[0]["name"], sides[1]["name"]);
        assert_eq!(sides[0]["namespace"], sides[1]["namespace"]);
        assert_eq!(rt.state.desk.current().cluster, "demo-west");
        let mut rt = setup("detail");
        rt.update(|s, _| s.desk.clusters.retain(|name| name == "demo-west"));
        for key in ["more", "compare-resource"] {
            click(&mut rt, key)
        }
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("compare-across") && e.disabled)
        );
        click(&mut rt, "compare-with");
        assert!(rt.find("compare-empty").is_some());
        assert_eq!(rt.state.panel.comparison.sides[0]["namespace"], "shop");
        assert!(!Comparison::complete(&rt.state.panel.comparison.sides[1]));
        crate::tests::input(&mut rt, "compare-search-1", "cart");
        click(&mut rt, "compare-match-0");
        assert!(rt.find("compare-diff").is_some());
        assert!(rt.state.desk.tx.is_none());
    }

    #[test]
    fn comparison_remote_namespaces_search_and_invalidation_use_one_read_per_context() {
        let mut rt = opened_compare();
        rt.update(|s, tx| {
            // A disconnected in-memory receiver stands in for the service worker.
            let (sender, receiver) = std::sync::mpsc::channel();
            assert!(s.desk.worker.is_none() && s.desk.tx.is_none());
            s.desk.tx = Some(sender);
            s.desk.ready = true;
            s.demo = false;
            for side in &mut s.panel.comparison.sides {
                side["cluster"] = json!("demo-east");
            }
            s.panel.comparison.menu = Some(CompareMenu::Search(1));
            s.panel.comparison.queries[1] = TextEdit::new("an");
            assert!(s.poll_comparison(0., tx));
            let engine::Request::Operation(id, url, None) = receiver.try_recv().unwrap() else {
                panic!("expected a namespace read")
            };
            assert_eq!(url, "cluster/namespaces?cluster=demo%2Deast");
            assert!(receiver.try_recv().is_err());
            let reply = Ok(json!({"namespaces":["example","example",null,"invalid/namespace",""]}));
            assert!(s.compare_search_result(id, &reply));
            assert_eq!(
                s.compare_scope_options(0, "namespace"),
                vec!["example", "platform", "shop"]
            );
            s.panel.comparison.queries[1] = TextEdit::new("an app");
            assert!(s.poll_comparison(0.1, tx));
            assert!(!s.poll_comparison(0.21, tx));
            assert!(receiver.try_recv().is_err());
            assert!(s.poll_comparison(0.26, tx));
            let engine::Request::Operation(search, path, None) = receiver.try_recv().unwrap()
            else {
                panic!("expected a search read")
            };
            assert_eq!(
                path,
                "search?q=an%20app&clusters=demo%2Deast&limit=20&namespaces=shop"
            );
            s.panel.comparison.menu = None;
            let resource =
                json!({"cluster":"demo-east","name":"wrong","kind":"Pod","namespace":"shop"});
            let late = Ok(json!({"results":[{"resource":resource}]}));
            assert!(s.compare_search_result(search, &late));
            assert!(s.panel.comparison.indexed[1].is_empty());
            for side in &mut s.panel.comparison.sides {
                side["cluster"] = json!("demo-west");
            }
            s.poll_comparison(1., tx);
            assert!(s.panel.comparison.remote.is_empty());
            assert!(
                !s.compare_scope_options(1, "namespace")
                    .contains(&"example".to_string())
            );
            assert!(receiver.try_recv().is_err());
            s.desk.tx = None;
            s.demo = true;
        });
    }
    #[test]
    fn comparison_overview_tracks_hunks_across_layouts_and_tab_switches() {
        let mut rt = opened_compare();
        assert!(rt.find("compare-overview").is_some());
        assert_eq!(rt.state.panel.comparison.changed_lines[0].len(), 2);
        for key in [
            "compare-jump-0-3",
            "compare-jump-1-3",
            "inline",
            "active-list",
            "compare-tab",
        ] {
            click(&mut rt, key);
        }
        assert!(rt.find("compare-jump-0-3").is_some());
        assert!(rt.find("compare-jump-1-3").is_some());
        assert!(rt.state.panel.comparison.inline);
    }

    #[test]
    fn comparison_search_arrow_enter_escape_and_source_retention() {
        use rune::KeyEvent;
        let mut rt = opened_compare();
        click(&mut rt, "compare-1-last-applied");
        crate::tests::input(&mut rt, "compare-search-1", "checkout");
        let choices = rt.state.compare_candidates(1);
        assert!(choices.len() > 1);
        assert!(rt.find("compare-diff").is_some());
        rt.key(KeyEvent::from(Key::Down));
        settle(&mut rt);
        assert_eq!(rt.state.panel.comparison.highlight, 1);
        rt.key(KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(
            rt.state.panel.comparison.sides[1]["name"],
            choices[1]["name"]
        );
        assert_eq!(rt.state.panel.comparison.sides[1]["source"], "last-applied");
        assert!(rt.state.panel.comparison.queries[1].text.is_empty());
        crate::tests::input(&mut rt, "compare-search-1", "checkout");
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("compare-match-0").is_none());
        assert!(rt.find("compare-diff").is_some());
    }

    #[test]
    fn comparison_scope_retargets_without_changing_resource_name_or_accepting_stale_results() {
        let mut rt = opened_compare();
        let original = rt.state.panel.comparison.sides[0].clone();
        click(&mut rt, "compare-0-namespace");
        let choices = rt.state.compare_scope_options(0, "namespace");
        let idx = choices.iter().position(|v| v == "shop").unwrap();
        click(&mut rt, &format!("compare-match-{idx}"));
        let side = &rt.state.panel.comparison.sides[0];
        assert_eq!(side["namespace"], "shop");
        assert_eq!(side["name"], original["name"]);
        let selected = side.clone();
        rt.update(|s, _| {
            s.set_candidate(0, original);
            s.compare_scope(0, "cluster", "not-a-known-context");
        });
        assert_eq!(rt.state.panel.comparison.sides[0], selected);
        assert!(rt.state.panel.pending.is_none());
    }

    #[test]
    fn selection_is_bound_to_original_uid_and_demo_is_read_only() {
        let mut rt = setup("pods");
        let id = rt.state.grid.active().unwrap();
        click(&mut rt, "select-all");
        assert_eq!(rt.state.filter(id).unwrap().checked.len(), 13);
        click(&mut rt, "bulk-actions");
        click(&mut rt, "option-0");
        assert_eq!(rt.state.panel.page, Page::Bulk, "{:?}", rt.state.notice);
        assert!(rt.find("bulk-confirm").is_none());
        click(&mut rt, "bulk-cancel");
        let key = rt.state.visible()[0].to_owned();
        rt.update(move |s, _| {
            s.desk.inventory.rows.get_mut(&key).unwrap().uid = "replacement".to_string()
        });
        settle(&mut rt);
        click(&mut rt, "bulk-actions");
        click(&mut rt, "option-2");
        assert_eq!(rt.state.panel.page, Page::Closed);
        assert!(
            rt.state
                .notice
                .as_ref()
                .is_some_and(|s| s.contains("selection changed"))
        );
        assert!(rt.state.panel.pending.is_none());
    }
}
