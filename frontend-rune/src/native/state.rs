use crate::{
    engine::{Request, Response, Update},
    inventory::*,
};
use kanivet_rune::{Event, Feed};
use rune::TextEdit;
use serde_json::json;
use std::sync::mpsc::Sender;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pane {
    Overview,
    Events,
    Logs,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Picker {
    Cluster,
    Namespace,
}
// Namespace metadata uses a single DNS label. Check both the namespace
// index and restored filters before using them in the watch topic.
pub(crate) fn valid_namespace(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 63
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
// Keep the identity and view controls, never a second live watch or log buffer.
struct Selection {
    key: String,
    uid: String,
    pane: Pane,
    container: String,
    previous: bool,
    query: String,
}
pub struct Tab {
    pub cluster: String,
    pub ns: String,
    pub kind: Kind,
    pub search: TextEdit,
    pub problems: bool,
    pub sort: Sort,
    pub desc: bool,
    resume: Option<Selection>,
}
impl Tab {
    pub fn parked(&self) -> Option<(&str, &str, &str)> {
        self.resume
            .as_ref()
            .map(|r| (r.key.as_str(), r.uid.as_str(), r.container.as_str()))
    }
    pub fn restore_reference(&mut self, key: String, uid: String, container: Option<String>) {
        self.resume = Some(Selection {
            key,
            uid,
            pane: if container.is_some() {
                Pane::Logs
            } else {
                Pane::Overview
            },
            container: container.unwrap_or_default(),
            previous: false,
            query: String::new(),
        });
    }
}
impl Default for Tab {
    fn default() -> Self {
        Self {
            cluster: String::new(),
            ns: String::new(),
            kind: POD,
            search: TextEdit::new(""),
            problems: false,
            sort: Sort::Name,
            desc: false,
            resume: None,
        }
    }
}
#[derive(Default)]
pub struct Tail {
    pub stream_containers: Vec<String>,
    pub id: u64,
    pub feed: Feed,
    pub query: TextEdit,
    pub container: String,
    pub status: String,
    pub previous: bool,
    seq: u64,
    pub revision: u64,
    pub paused: bool,
    // Workspace streams retain the same 50k ring while paused as Electron.
    // The earlier single-view prototype still uses its separate pending queue.
    live_ring: bool,
    pause_end: u64,
    pending: Vec<Event>,
    pub skipped: usize,
}
impl Tail {
    pub fn clean() -> Self {
        let mut tail = Self::default();
        tail.feed.set_query("");
        tail
    }
    pub fn pause(&mut self) {
        self.paused = !self.paused;
        if self.live_ring {
            self.pause_end = self.feed.log.evicted_lines() + self.feed.log.line_count() as u64;
            return;
        }
        if !self.paused {
            for chunk in self.pending.chunks(200) {
                self.feed.append(chunk)
            }
            self.pending.clear();
        }
    }
    pub fn visible_end(&self) -> usize {
        let log = &self.feed.log;
        if self.paused && self.live_ring {
            (self.pause_end.saturating_sub(log.evicted_lines()) as usize).min(log.line_count())
        } else {
            log.line_count()
        }
    }
    pub fn buffered(&self) -> usize {
        if self.live_ring {
            self.feed.log.line_count() - self.visible_end()
        } else {
            self.pending.len()
        }
    }
    pub fn receive(&mut self, v: Response) {
        let msg = match v {
            Ok(v) => v,
            Err(err) => {
                self.status = err;
                return;
            }
        };
        let p = &msg["payload"];
        if message(&msg) != "logs" || val(p, "key") != format!("tail-{}", self.id) {
            return;
        }
        match message(p) {
            "connected" => {
                self.seq = 0;
                self.status = "Connected".into();
            }
            "containers" => {
                self.stream_containers = list(p, "containers")
                    .iter()
                    .map(|c| val(c, "name"))
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect();
                if self.container.is_empty() {
                    self.container = self.stream_containers.first().cloned().unwrap_or_default();
                }
            }
            "batch" => {
                let seq = num(p, "sequence");
                if seq <= self.seq {
                    return;
                }
                if self.seq == 0 {
                    self.feed = Feed::default();
                    self.feed.set_query(&self.query.text);
                    self.revision += 1;
                    self.pause_end = 0;
                    self.pending.clear();
                    self.skipped = 0;
                }
                self.seq = seq;
                self.status = if self.previous {
                    "Previous"
                } else {
                    "Following"
                }
                .into();
                let mut entries = Vec::new();
                for line in list(p, "lines") {
                    let mut data = val(line, "data").replace(['\r', '\n'], " ");
                    // Limit allocations if a container emits unusually long records.
                    if !self.live_ring && data.len() > 4096 {
                        data.truncate(data.floor_char_boundary(4096));
                        data.push_str(" …");
                    }
                    entries.push(Event {
                        stamp: val(line, "timestamp").into(),
                        pod: val(line, "podName").into(),
                        container: val(line, "container").into(),
                        data,
                    });
                }
                if self.paused && !self.live_ring {
                    self.pending.extend(entries);
                    if self.pending.len() > 2000 {
                        let n = self.pending.len() - 2000;
                        self.pending.drain(..n);
                        self.skipped += n;
                    }
                } else {
                    self.feed.append(&entries)
                }
            }
            "error" => self.status = p["error"].as_str().unwrap_or("Log stream failed").into(),
            "end" => self.status = p["message"].as_str().unwrap_or("Stream ended").into(),
            _ => {}
        }
    }
}

pub struct Desk {
    pub worker: Option<std::thread::JoinHandle<()>>,
    pub tx: Option<Sender<Request>>,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub clusters: Vec<String>,
    pub namespaces: Vec<String>,
    pub ns_error: bool,
    pub backend: String,
    pub ready: bool,
    pub picker: Option<Picker>,
    pub filter: TextEdit,
    pub inventory: Inventory,
    pub selected: Option<String>,
    pub pane: Pane,
    pub detail: Option<Response>,
    pub events: Option<Response>,
    pub tail: Tail,
    pub tail_lines: usize,
    pub watch_id: u64,
    stream_only: bool,
    detail_id: u64,
    next: u64,
    topic: String,
    pub selected_uid: String,
    // Lost selection identity only. Never retain the deleted object or its logs.
    pub lost_selection: Option<(String, String)>,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            worker: None,
            tx: None,
            tabs: vec![Tab::default()],
            active: 0,
            clusters: vec![],
            namespaces: vec![],
            ns_error: false,
            backend: "Starting local backend…".into(),
            ready: false,
            picker: Some(Picker::Cluster),
            filter: TextEdit::new(""),
            inventory: Inventory::default(),
            selected: None,
            pane: Pane::Overview,
            detail: None,
            events: None,
            tail: Tail::clean(),
            tail_lines: 500,
            watch_id: 0,
            stream_only: false,
            detail_id: 0,
            next: 0,
            topic: String::new(),
            selected_uid: String::new(),
            lost_selection: None,
        }
    }
}
impl Desk {
    pub fn current(&self) -> &Tab {
        &self.tabs[self.active]
    }
    pub fn tab(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    pub fn item(&self) -> Option<&Item> {
        self.selected
            .as_ref()
            .and_then(|k| self.inventory.rows.get(k))
    }
    pub fn scope(&self) -> u32 {
        crate::engine::owner(self.next)
    }
    pub fn secondary(&self, id: u32, kind: Kind) -> Self {
        let mut d = Self::default();
        d.next = u64::from(id) << 32;
        d.tx = self.tx.clone();
        d.ready = self.ready;
        d.backend = self.backend.clone();
        d.picker = None;
        d.tail_lines = self.tail_lines;
        d.tab().cluster = self.current().cluster.clone();
        d.tab().kind = kind;
        d
    }
    // A dock tab follows one resource independently of resource selection. Revalidate
    // its UID on each fresh namespace snapshot, including after reconnects.
    pub fn parked_stream(&mut self, key: String, uid: String, container: String) {
        self.stream_only = true;
        self.tab().ns = key.split_once('/').unwrap().0.to_string();
        self.tab().restore_reference(key, uid, Some(container));
    }
    pub fn follow_pod(&mut self, item: &Item) {
        self.stream_only = true;
        self.tab().ns = item.ns.clone();
        self.tab().resume = Some(Selection {
            key: item.key.clone(),
            uid: item.uid.clone(),
            pane: Pane::Logs,
            container: String::new(),
            previous: false,
            query: String::new(),
        });
        self.watch();
    }
    pub fn suspend(&mut self) {
        self.remember();
        self.deselect();
        self.watch_id = self.issue();
        self.inventory = Inventory::default();
        self.send(Request::Clear(self.scope()));
    }
    fn issue(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
    pub fn send(&self, r: Request) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(r);
        }
    }
    pub fn open(&mut self, p: Picker) {
        self.filter = TextEdit::new("");
        self.picker = Some(p);
    }
    pub fn choices(&self) -> Vec<String> {
        let q = self.filter.text.trim().to_ascii_lowercase();
        let data = if self.picker == Some(Picker::Cluster) {
            &self.clusters
        } else {
            &self.namespaces
        };
        data.iter()
            .filter(|s| s.to_ascii_lowercase().contains(&q))
            .cloned()
            .collect()
    }
    pub fn choose(&mut self, choice: &str) {
        match self.picker {
            Some(Picker::Cluster) => {
                let kind = self.current().kind;
                *self.tab() = Tab {
                    kind,
                    cluster: choice.into(),
                    ..Tab::default()
                };
                self.namespaces.clear();
            }
            Some(Picker::Namespace) => {
                self.tab().resume = None;
                self.tab().ns = choice.into()
            }
            None => return,
        }
        self.picker = None;
        self.watch();
    }
    fn remember(&mut self) {
        if let Some(item) = self.item()
            && !item.uid.is_empty()
        {
            self.tab().resume = Some(Selection {
                key: item.key.clone(),
                uid: item.uid.clone(),
                pane: self.pane,
                container: self.tail.container.clone(),
                previous: self.tail.previous,
                query: self.tail.query.text.clone(),
            });
        }
    }
    pub fn restore_after_load(&mut self, key: String, uid: String) {
        self.tab().resume = Some(Selection {
            key,
            uid,
            pane: Pane::Overview,
            container: String::new(),
            previous: false,
            query: String::new(),
        });
    }
    fn restore(&mut self) {
        let Some(saved) = self.tab().resume.take() else {
            return;
        };
        if self
            .inventory
            .rows
            .get(&saved.key)
            .is_some_and(|i| i.uid == saved.uid)
        {
            if self.stream_only {
                self.selected = Some(saved.key);
                self.selected_uid = saved.uid;
            } else {
                self.select(&saved.key);
            }
            self.tail.query = TextEdit::new(saved.query);
            self.tail.container = saved.container;
            self.tail.previous = saved.previous;
            self.show(saved.pane);
        } else if !saved.key.is_empty() && !saved.uid.is_empty() && !self.stream_only {
            self.lost_selection = Some((saved.key, saved.uid));
        }
    }
    pub fn refresh(&mut self) {
        self.remember();
        self.watch()
    }
    // Only an explicit retry can reuse visible rows. Changes to credentials,
    // namespace, resource kind or cluster must still start with an empty list.
    pub fn retry_list(&mut self) {
        if !self.ready {
            return;
        }
        self.remember();
        let topic = std::mem::take(&mut self.topic);
        let previous = std::mem::take(&mut self.inventory);
        self.watch();
        if !topic.is_empty() && topic == self.topic && !self.stream_only {
            self.inventory.awaiting_replacement = !previous.rows.is_empty();
            self.inventory.rows = previous.rows;
            self.inventory.visible = previous.visible;
            self.inventory.last_sync = previous.last_sync;
        }
    }
    pub fn switch(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.remember();
        self.active = i;
        self.namespaces.clear();
        self.picker = None;
        self.watch();
        if self.current().cluster.is_empty() {
            self.open(Picker::Cluster)
        }
    }
    pub fn add(&mut self) {
        if self.tabs.len() >= 6 {
            return;
        }
        self.tabs.push(Tab::default());
        self.switch(self.tabs.len() - 1)
    }
    pub fn close(&mut self, i: usize) {
        if self.tabs.len() == 1 || i >= self.tabs.len() {
            return;
        }
        if i == self.active {
            self.deselect();
        }
        self.tabs.remove(i);
        if i == self.active {
            // The tab taking the same index is a different context.
            self.active = i.min(self.tabs.len() - 1);
            self.namespaces.clear();
            self.picker = None;
            self.watch()
        } else if i < self.active {
            self.active -= 1;
        }
    }
    pub fn category(&mut self, k: Kind) {
        let tab = self.tab();
        tab.resume = None;
        tab.kind = k;
        tab.search = TextEdit::new("");
        tab.problems = false;
        tab.sort = Sort::Name;
        tab.desc = false;
        self.watch()
    }
    pub fn watch(&mut self) {
        self.deselect();
        self.watch_id = self.issue();
        self.inventory = Inventory::default();
        self.ns_error = false;
        let t = self.current();
        if t.cluster.is_empty() || !self.ready {
            self.send(Request::Clear(self.scope()));
            return;
        }
        let (c, k, ns) = (
            t.cluster.clone(),
            t.kind,
            t.kind.namespace(&t.ns).to_owned(),
        );
        self.topic = format!("items:{c}:{}:{}:{}:{ns}", k.2, k.version(), k.1);
        self.inventory.namespace = ns.clone();
        self.inventory.note = format!("Loading {}…", k.0.to_lowercase());
        self.inventory.sync_started = Some(Instant::now());
        self.send(Request::Watch(
            self.watch_id,
            c,
            k.2.into(),
            k.version().into(),
            k.1.into(),
            ns,
        ))
    }
    pub fn sort(&mut self, by: Sort) {
        let t = self.tab();
        t.desc = t.sort == by && !t.desc;
        t.sort = by;
        self.arrange()
    }
    pub fn arrange(&mut self) {
        let t = &self.tabs[self.active];
        self.inventory
            .arrange(&t.search.text, t.problems, t.sort, t.desc);
    }
    pub fn deselect(&mut self) {
        if self.tail.id != 0 {
            self.send(Request::StopLogs(self.scope()))
        }
        self.lost_selection = None;
        self.selected = None;
        self.selected_uid.clear();
        self.detail_id = 0;
        self.detail = None;
        self.events = None;
        self.pane = Pane::Overview;
        self.tail = Tail::clean();
    }
    pub fn select(&mut self, key: &str) {
        let Some(item) = self.inventory.rows.get(key).cloned() else {
            return;
        };
        self.tab().resume = None;
        self.deselect();
        self.selected = Some(item.key);
        self.selected_uid = item.uid;
        self.reload();
    }
    pub fn reload(&mut self) {
        let Some(item) = self.item().cloned() else {
            return;
        };
        self.detail_id = self.issue();
        self.events = None;
        self.detail = None;
        let t = self.current();
        self.send(Request::Details(
            self.detail_id,
            t.cluster.clone(),
            t.kind.2.into(),
            t.kind.version().into(),
            t.kind.3.into(),
            t.kind.namespace(&item.ns).into(),
            item.name,
            item.uid,
        ));
    }
    pub fn containers(&self) -> Vec<String> {
        if self.stream_only && !self.tail.stream_containers.is_empty() {
            return self.tail.stream_containers.clone();
        }
        if let Some(Ok(v)) = &self.detail {
            let spec = &v["spec"];
            let cs = list(spec, "containers")
                .iter()
                .chain(list(spec, "initContainers"))
                .map(|c| val(c, "name").to_owned())
                .collect::<Vec<_>>();
            if !cs.is_empty() {
                return cs;
            }
        }
        self.item()
            .map(|r| r.containers.clone())
            .unwrap_or_default()
    }
    pub fn show(&mut self, p: Pane) {
        if self.pane == p {
            return;
        }
        if self.pane == Pane::Logs {
            self.send(Request::StopLogs(self.scope()));
            self.tail.id = 0;
        }
        self.pane = p;
        if p == Pane::Logs {
            self.start_logs();
        }
    }
    pub fn log_resource(kind: Kind) -> Option<&'static str> {
        match kind.1 {
            "pods" => Some("pod"),
            "deployments" => Some("deployment"),
            "statefulsets" => Some("statefulset"),
            "daemonsets" => Some("daemonset"),
            "replicasets" => Some("replicaset"),
            "jobs" => Some("job"),
            _ => None,
        }
    }
    pub fn start_logs(&mut self) {
        let Some(resource_type) = Self::log_resource(self.current().kind) else {
            return;
        };
        if self.item().is_none() {
            return;
        }
        let id = self.issue();
        let mut next = Tail::clean();
        next.id = id;
        next.live_ring = self.stream_only;
        next.stream_containers = self.tail.stream_containers.clone();
        next.query = TextEdit::new(self.tail.query.text.clone());
        next.container = if self.tail.container.is_empty() {
            self.containers().into_iter().next().unwrap_or_default()
        } else {
            self.tail.container.clone()
        };
        next.previous = self.tail.previous;
        next.status = "Connecting…".into();
        self.tail = next;
        let row = self.item().unwrap();
        let container = &self.tail.container;
        let body = json!({"type":"logs","payload":{"action":"start","key":format!("tail-{id}"),"cluster":self.current().cluster,"name":row.name,"namespace":row.ns,"resourceType":resource_type,"container":container,"tailLines":self.tail_lines,"follow":!self.tail.previous,"previous":self.tail.previous}});
        self.send(Request::Logs(id, body))
    }
    pub fn pulse(&mut self) {
        if self
            .inventory
            .sync_started
            .is_some_and(|t| t.elapsed().as_secs() > 30)
        {
            self.inventory
                .stale("No snapshot received · refresh to retry");
        }
    }
    pub fn receive(&mut self, u: Update) {
        self.receive_batch([u])
    }
    pub fn receive_batch(&mut self, batch: impl IntoIterator<Item = Update>) {
        // A snapshot can span many WebSocket frames. Sort once per UI update.
        let mut dirty = false;
        for u in batch {
            match u {
                Update::Reset(reason) => {
                    self.remember();
                    self.backend = reason;
                    self.ready = false;
                    self.namespaces.clear();
                    self.inventory.stale("Disconnected");
                    self.watch_id = self.issue();
                    self.deselect();
                }
                Update::Ready(names) | Update::ContextIndex(names, _) => {
                    self.clusters = names;
                    self.namespaces.clear();
                    self.backend = "Backend connected".into();
                    self.ready = true;
                    if !self.current().cluster.is_empty() {
                        self.watch()
                    }
                }
                Update::Namespace(id, data) if self.ready && id > 0 && id == self.watch_id => {
                    self.ns_error = data.is_err();
                    self.namespaces = data
                        .ok()
                        .map(|v| {
                            list(&v, "namespaces")
                                .iter()
                                .filter_map(|s| s.as_str())
                                .filter(|name| valid_namespace(name))
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default();
                    self.namespaces.sort();
                    self.namespaces.dedup();
                }
                Update::Stream(id, data) if id == self.watch_id && id > 0 => {
                    let kind = self.current().kind;
                    match data {
                        Err(reason) => self.inventory.stale(&reason),
                        Ok(v) => self.inventory.receive(&v, kind, &self.topic),
                    }
                    if self.inventory.live {
                        self.restore();
                    }
                    if let Some(key) = self.selected.as_ref()
                        && self.item().is_none_or(|item| item.uid != self.selected_uid)
                    {
                        let lost = (key.clone(), self.selected_uid.clone());
                        self.deselect();
                        if !self.stream_only && !lost.1.is_empty() {
                            self.lost_selection = Some(lost);
                        }
                    }
                    if self.inventory.live
                        && self.lost_selection.as_ref().is_some_and(|(key, uid)| {
                            self.inventory
                                .rows
                                .get(key)
                                .is_some_and(|row| &row.uid == uid)
                        })
                    {
                        self.lost_selection = None;
                    }
                    dirty = true;
                }
                Update::Stream(id, data) if id > 0 && self.tail.id == id => self.tail.receive(data),
                Update::Details(id, data) if id > 0 && id == self.detail_id => {
                    if let Ok(v) = &data
                        && !self.selected_uid.is_empty()
                        && val(&v["metadata"], "uid") != self.selected_uid
                    {
                        self.detail = Some(Err("Resource was replaced. Select it again.".into()));
                        continue;
                    }
                    self.detail = Some(if self.current().kind.1 == "secrets" {
                        data.map(secret_summary)
                    } else {
                        data
                    })
                }
                Update::Events(id, data) if id > 0 && id == self.detail_id => {
                    self.events = Some(data)
                }
                _ => {}
            }
        }
        if dirty {
            self.arrange()
        }
    }
}
