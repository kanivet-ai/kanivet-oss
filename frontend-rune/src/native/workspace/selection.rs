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
pub struct Comparison {
    pub pane: Id,
    reopen: bool,
    pub queries: [TextEdit; 2],
    pub menu: Option<CompareMenu>,
    pub highlight: usize,
    pub namespace_filters: [String; 2],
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
            f.comparison.indexed = Default::default();
            f.comparison.search_error = Default::default();
            f.comparison.menu = None;
            f.comparison.highlight = 0;
            f.comparison.searched = Default::default();
            self.grid.comparison = Some(Box::new(f));
        }
    }
    pub fn resume_comparison(&mut self, pane: Id) {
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
            choices.extend(self.desk.clusters.iter().cloned());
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
            c.searched[n].clear();
        } else {
            c.sides[n][field] = json!(choice);
            c.namespace_filters[n].clear();
            self.compare_load()
        }
    }
    pub fn compare_query(&mut self) {
        if self.panel.page != Page::Compare || self.demo || !self.desk.ready {
            return;
        }
        let c = &mut self.panel.comparison;
        for n in 0..2 {
            let query = c.queries[n].text.trim();
            if query == c.searched[n] {
                continue;
            }
            c.indexed[n].clear();
            c.searching[n] = None;
            c.searched[n] = query.into();
            c.search_error[n].clear();
            if query.chars().count() < 2 {
                continue;
            }
            let ctx = val(&c.sides[n], "cluster");
            if ctx.is_empty() {
                continue;
            }
            let mut path = format!(
                "search?q={}&clusters={}&limit=20",
                engine::enc(query),
                engine::enc(ctx)
            );
            let ns = c.namespace(n);
            if !ns.is_empty() {
                path.push_str(&format!("&namespaces={}", engine::enc(ns)))
            }
            self.operation_id += 1;
            c.searching[n] = Some(self.operation_id);
            self.desk
                .send(engine::Request::Operation(self.operation_id, path, None));
        }
    }
    pub fn compare_search_result(&mut self, id: u64, res: &engine::Response) -> bool {
        let c = &mut self.panel.comparison;
        let Some(n) = c.searching.iter().position(|v| *v == Some(id)) else {
            return false;
        };
        c.searching[n] = None;
        if c.searched[n] != c.queries[n].text.trim() {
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

    pub fn compare_inspected(&mut self) {
        let d = self.inspected();
        let Some(row) = d.item() else { return };
        let left = reference(&d.current().cluster, d.current().kind, row);
        let mut right = left.clone();
        right["source"] = json!("last-applied");
        self.open_comparison([left, right])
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
        f.comparison.indexed = Default::default();
        f.comparison.search_error = Default::default();
        f.comparison.changed_lines = Default::default();
        f.comparison.menu = None;
        f.comparison.highlight = 0;
        f.comparison.searched = Default::default();
        f.comparison.diff = Default::default();
        f.data = Value::Null;
        let [a, b] = &f.comparison.sides;
        if val(a, "name").is_empty() || val(b, "name").is_empty() {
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
        let mut draft = format!(
            "{} the differences between {} and {}.\n",
            if reconcile {
                "Suggest how to reconcile"
            } else {
                "Explain"
            },
            val(&v["a"], "label"),
            val(&v["b"], "label")
        );
        for change in list(v, "changes").iter().take(80) {
            draft.push_str(&format!(
                "{}  {}  →  {}\n",
                val(change, "path"),
                val(change, "a"),
                val(change, "b")
            ));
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
