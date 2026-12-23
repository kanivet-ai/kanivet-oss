//! The panel owns its read-only snapshots and cursor. Closing it invalidates pending reads.
use super::*;
use crate::inspection::Link;
use rune_kit::diff::{DiffMode, DiffState, FileDiff};
use std::collections::BTreeSet;

#[path = "changes_clock.rs"]
mod clock;
pub use clock::Clock;
#[path = "changes_feed.rs"]
pub mod feed;

pub const SEVERITIES: [&str; 3] = ["critical", "warning", "info"];
pub const RANGES: [(&str, i64); 5] = [
    ("15m", 900),
    ("1h", 3600),
    ("6h", 21600),
    ("24h", 86400),
    ("All", 0),
];
pub const CHUNK: usize = 60;

#[derive(Default)]
pub struct State {
    pub revision: Revision,
    pub timeline: Timeline,
    pub feed: feed::Feed,
    pub extra: usize,
}

#[derive(Default)]
pub struct Revision {
    pub target: Option<usize>,
    pub base: Option<usize>,
    pub choosing: bool,
    pub unified: bool,
    pub diff: DiffState,
    pub error: String,
    pub ready: bool,
    pub loading: Option<String>,
    fetched: BTreeSet<String>,
}

pub struct Timeline {
    pub severities: [bool; 3],
    pub routine: bool,
    pub range: usize,
    pub frozen: Option<i64>,
    pub end: i64,
    pub all: bool,
    pub cursors: Vec<String>,
    pub namespace: String,
    pub kind: String,
    pub menu: Option<&'static str>,
    pub search: String,
    pub enriching: bool,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            severities: [true, true, false],
            routine: false,
            range: 1,
            frozen: None,
            end: 0,
            all: false,
            cursors: Vec::new(),
            namespace: String::new(),
            kind: String::new(),
            menu: None,
            search: String::new(),
            enriching: false,
        }
    }
}

impl Timeline {
    fn due(&self, now: i64) -> bool {
        self.end > 0
            && now.saturating_sub(self.end) >= 30
            && self.frozen.is_none()
            && self.cursors.is_empty()
            && !self.enriching
            && self.menu.is_none()
    }
    pub fn first(&mut self) {
        self.cursors.clear();
        self.menu = None;
    }
    pub fn older(&mut self, next: &str) {
        if next.is_empty() || self.cursors.iter().any(|c| c == next) {
            return;
        }
        self.frozen.get_or_insert(self.end);
        self.cursors.push(next.to_owned());
    }
    fn path(&self, cluster: &str) -> String {
        let until = health_state::stamp(self.end);
        let mut path = format!(
            "incidents/timeline?cluster={}&until={}&limit={}",
            enc(cluster),
            enc(&until),
            if self.all { 5000 } else { 500 }
        );
        let seconds = RANGES[self.range].1;
        if seconds != 0 {
            path.push_str(&format!(
                "&since={}",
                enc(&health_state::stamp(self.end - seconds))
            ))
        }
        let severities = SEVERITIES
            .into_iter()
            .zip(self.severities)
            .filter_map(|(name, on)| on.then_some(name))
            .collect::<Vec<_>>()
            .join(",");
        for (key, value) in [
            ("severities", severities.as_str()),
            ("namespaces", &self.namespace),
            ("kinds", &self.kind),
            ("search", &self.search),
            (
                "cursor",
                self.cursors.last().map(String::as_str).unwrap_or_default(),
            ),
        ] {
            if !value.is_empty() {
                path.push_str(&format!("&{key}={}", enc(value)))
            }
        }
        if self.routine {
            path.push_str("&includeRoutine=true")
        }
        if !self.enriching {
            path.push_str("&eventsOnly=true")
        }
        path
    }
}

pub fn source(value: &str) -> &str {
    match value {
        "replicaset" => "ReplicaSet",
        "controllerrevision" => "ControllerRevision",
        "helm" => "Helm",
        "argocd" => "Argo CD",
        "flux" => "Flux",
        "managedfields" => "managedFields",
        "event" => "Event",
        "creation" => "Metadata",
        other => other,
    }
}

pub fn api_version(v: &Value) -> String {
    if !val(v, "apiVersion").is_empty() {
        return val(v, "apiVersion").to_owned();
    }
    let version = v["version"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("v1");
    let group = val(v, "group");
    if group.is_empty() {
        version.to_owned()
    } else {
        format!("{group}/{version}")
    }
}

pub fn link(v: &Value, cluster: &str) -> Option<Link> {
    if v["kind"] == "HelmRelease" || (!val(v, "cluster").is_empty() && val(v, "cluster") != cluster)
    {
        return None;
    }
    let target = json!({"name":val(v,"name"),"kind":val(v,"kind"),"apiVersion":api_version(v),"uid":val(v,"uid")});
    Link::owner(&target, val(v, "namespace"))
}

fn history_path(f: &Panel) -> String {
    let cluster = enc(&f.cluster);
    let api = api_version(&f.target);
    let (group, version) = api.split_once('/').unwrap_or(("", api.as_str()));
    format!(
        "changes/resource?cluster={cluster}&group={}&version={}&kind={}&namespace={}&name={}",
        enc(group),
        enc(version),
        enc(f.kind()),
        enc(f.ns()),
        enc(f.name())
    )
}

pub fn snapshot(v: &Value) -> bool {
    v["hasSnapshot"] == true && !val(v, "id").is_empty()
}

pub(crate) fn baseline(entries: &[Value], n: usize) -> Option<usize> {
    let target = entries.get(n)?;
    entries.iter().enumerate().skip(n + 1).find_map(|(idx, v)| {
        (snapshot(v) && v["source"] == target["source"] && v["id"] != target["id"]).then_some(idx)
    })
}

impl Revision {
    pub fn mode(&mut self, unified: bool) {
        self.unified = unified;
        self.diff.set_mode(if unified {
            DiffMode::Unified
        } else {
            DiffMode::Split
        });
    }
    pub(crate) fn prepare(&mut self, entries: &[Value], cluster: &str) -> Option<String> {
        self.ready = false;
        self.error.clear();
        self.choosing = false;
        self.loading = None;
        self.diff = DiffState::default();
        let target = entries.get(self.target?)?;
        let base = self.base.and_then(|n| entries.get(n));
        for v in std::iter::once(target).chain(base) {
            let id = val(v, "id");
            if !snapshot(v)
                || (!val(&v["subject"], "cluster").is_empty() && v["subject"]["cluster"] != cluster)
            {
                self.error = "This revision no longer matches the selected resource.".into();
                return None;
            }
            if val(v, "snapshot").is_empty() && !self.fetched.contains(id) {
                self.loading = Some(id.to_owned());
                return Some(format!(
                    "changes/snapshot?cluster={}&id={}",
                    enc(cluster),
                    enc(id)
                ));
            }
        }
        let original = base.map(|v| val(v, "snapshot")).unwrap_or_default();
        self.diff = DiffState::new(vec![FileDiff::from_texts(
            "revision.yaml",
            original,
            val(target, "snapshot"),
        )]);
        self.mode(self.unified);
        self.diff.set_gaps_expanded(base.is_none());
        self.ready = true;
        None
    }
    pub(crate) fn accept(&mut self, data: &mut Value, res: Response) -> bool {
        let Some(id) = self.loading.take() else {
            return false;
        };
        match res {
            Err(e) => self.error = e,
            Ok(v) if v["id"] == id && v["snapshot"].is_string() => {
                if let Some(n) = [self.target, self.base]
                    .into_iter()
                    .flatten()
                    .find(|&n| data["entries"][n]["id"] == id)
                {
                    data["entries"][n]["snapshot"] = v["snapshot"].clone();
                    self.fetched.insert(id);
                    return true;
                }
                self.error = "The selected revision changed.".into();
            }
            _ => self.error = "The service returned a different or incomplete revision.".into(),
        }
        false
    }
}

impl Workspace {
    pub fn poll_timelines(&mut self) {
        let f = &self.panel;
        if self.demo
            || !matches!(f.page, Incidents | Changes)
            || f.pending.is_some()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || f.cluster.is_empty()
            || f.cluster != self.desk.current().cluster
        {
            return;
        }
        let now = crate::fixture::clock(self);
        if f.page == Changes {
            if f.target.is_null() && f.changes.feed.due(std::time::Instant::now()) {
                self.load_changes();
            }
            return;
        }
        if f.changes.timeline.due(now) {
            // Leave the last successful timeline visible until the event pass returns.
            let t = &mut self.panel.changes.timeline;
            t.end = now;
            let path = t.path(&self.panel.cluster);
            self.dispatch(Stage::Read, path, None);
        }
    }

    pub(super) fn load_changes(&mut self) {
        let now = crate::fixture::clock(self);
        let f = &mut self.panel;
        if f.pending.is_some() {
            return;
        }
        if f.page == Changes && f.target.is_null() {
            f.changes.feed.completed = None;
            if self.demo {
                let demo = f.changes.feed.demo(&f.cluster, now);
                f.error.clear();
                self.changes_result(Ok(demo));
                return;
            }
            // Refreshes keep the last matching response in view until replaced.
            let path = f.changes.feed.path(&f.cluster, now);
            self.dispatch(Stage::Read, path, None);
            return;
        }
        f.changes.extra = 0;
        f.data = Value::Null;
        f.second = TextEdit::default();
        let path = if f.page == Incidents {
            let t = &mut f.changes.timeline;
            t.end = t.frozen.unwrap_or(now);
            t.enriching = false;
            t.path(&f.cluster)
        } else {
            f.changes.revision = Revision::default();
            if self.demo {
                f.error.clear();
                f.data = crate::inspection::history::demo_history(&f.cluster, &f.target);
                return;
            }
            history_path(f)
        };
        self.dispatch(Stage::Read, path, None)
    }
    pub fn revision_select(&mut self, n: usize) {
        let f = &mut self.panel;
        if f.page != Changes || f.target.is_null() || f.pending.is_some() {
            return;
        }
        let entries = list(&f.data, "entries");
        let r = &mut f.changes.revision;
        if !entries.get(n).is_some_and(snapshot) {
            return;
        }
        r.target = (r.target != Some(n)).then_some(n);
        r.base = r.target.and_then(|i| baseline(entries, i));
        self.revision_load()
    }
    pub fn revision_base(&mut self, n: Option<usize>) {
        let f = &mut self.panel;
        let r = &mut f.changes.revision;
        if f.pending.is_some()
            || r.target.is_none()
            || r.target == n
            || n.is_some_and(|i| !list(&f.data, "entries").get(i).is_some_and(snapshot))
        {
            return;
        }
        r.base = n;
        self.revision_load()
    }
    pub fn revision_load(&mut self) {
        let f = &mut self.panel;
        if f.pending.is_some()
            || f.page != Changes
            || f.target.is_null()
            || f.cluster != self.desk.current().cluster
        {
            return;
        }
        let r = &mut f.changes.revision;
        if let Some(path) = r.prepare(list(&f.data, "entries"), &f.cluster) {
            if self.demo {
                r.loading = None;
                r.error = "This revision is unavailable in the offline demo.".into();
                return;
            }
            self.dispatch(Stage::Read, path, None);
            if self.panel.pending.is_none() {
                let r = &mut self.panel.changes.revision;
                r.loading = None;
                r.error = std::mem::take(&mut self.panel.error);
            }
        }
    }
    pub(super) fn changes_result(&mut self, res: Response) {
        let f = &mut self.panel;
        if f.page == Changes && f.target.is_null() {
            f.changes.feed.completed = Some(std::time::Instant::now());
            match res.and_then(|data| feed::validate(data, &f.cluster)) {
                Ok(data) => {
                    f.data = data;
                    f.second = TextEdit::default();
                }
                Err(error) => f.error = error,
            }
            return;
        }
        if f.page == Changes && f.changes.revision.loading.is_some() {
            if f.changes.revision.accept(&mut f.data, res) {
                self.revision_load()
            }
            return;
        }
        let t = &mut f.changes.timeline;
        match res {
            Err(_) if f.page == Incidents && t.enriching => {
                let warning = val(&f.data, "warning");
                f.data["warning"] = json!(
                    [warning, "Change history unavailable"]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
            }
            Err(e) => f.error = e,
            Ok(v) => {
                f.data = v;
                if f.page == Incidents && !t.enriching && !list(&f.data, "entries").is_empty() {
                    t.enriching = true;
                    let path = t.path(&f.cluster);
                    self.dispatch(Stage::Read, path, None);
                    if self.panel.pending.is_none() {
                        self.panel.changes.timeline.enriching = false;
                    }
                    return;
                }
            }
        }
        t.enriching = false;
    }
    pub fn timeline_filter(&mut self, change: impl FnOnce(&mut Timeline)) {
        if self.panel.page != Incidents || self.panel.pending.is_some() {
            return;
        }
        let t = &mut self.panel.changes.timeline;
        t.first();
        change(t);
        self.panel_load()
    }
    pub fn change_link(&mut self, cluster: &str, link: &Link) {
        if cluster == self.desk.current().cluster
            && cluster == self.panel.cluster
            && matches!(self.panel.page, Changes | Incidents)
        {
            self.panel_close();
            self.follow_link(link.clone(), true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn change_origins_only_open_namespaced_reads_on_the_active_cluster() {
        for (group, version, kind) in [
            ("apps", "v1", "ControllerRevision"),
            ("argoproj.io", "v1alpha1", "Application"),
            ("kustomize.toolkit.fluxcd.io", "v1", "Kustomization"),
        ] {
            let mut rt = crate::tests::setup("pods");
            let (tx, rx) = std::sync::mpsc::channel();
            let cluster = "demo-west";
            let origin = json!({"cluster":cluster,"group":group,"version":version,"kind":kind,"name":"checkout","namespace":"shop"});
            for (key, bad) in [
                ("cluster", "demo-east"),
                ("version", "v3"),
                ("namespace", ""),
                ("name", "bad/name"),
            ] {
                let mut other = origin.clone();
                other[key] = json!(bad);
                assert!(link(&other, cluster).is_none());
            }
            rt.update(|s, _| {
                s.open_panel(Changes);
                s.demo = false;
                s.desk.tx = Some(tx.clone());
                let target = link(&origin, cluster).expect("supported feed link");
                s.change_link(cluster, &target);
                assert!(s.panel.page == Closed);
                assert_eq!(s.grid.inspection.active.as_ref(), Some(&target));
            });
            let Request::Operation(_, path, None) = rx.try_recv().expect("expected linked GET")
            else {
                panic!("unexpected operation");
            };
            assert_eq!(
                path,
                format!(
                    "cluster/resource/{}/{version}/{kind}/shop/checkout?cluster=demo%2Dwest&fresh=1",
                    enc(group)
                )
            );
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn history_uses_actual_version_and_next_older_same_source() {
        let f = Panel {
            cluster: "demo-west".into(),
            target: json!({"apiVersion":"example.test/v1beta2","kind":"Widget","namespace":"test","name":"x"}),
            ..Default::default()
        };
        let path = history_path(&f);
        assert!(path.contains("group=example%2Etest&version=v1beta2&kind=Widget"));
        let entries = json!([
            {"id":"a","source":"helm","hasSnapshot":true},
            {"id":"b","source":"helm","hasSnapshot":false},
            {"id":"c","source":"flux","hasSnapshot":true},
            {"id":"d","source":"helm","hasSnapshot":true}
        ]);
        assert_eq!(baseline(entries.as_array().unwrap(), 0), Some(3));
        assert_eq!(baseline(entries.as_array().unwrap(), 2), None);
    }

    #[test]
    fn snapshots_reject_wrong_identity_and_reuse_loaded_values() {
        let mut data = json!({"entries":[{"id":"helm:ns/chart:2","hasSnapshot":true},{"id":"helm:ns/chart:1","hasSnapshot":true}]});
        let mut r = Revision {
            target: Some(0),
            base: Some(1),
            ..Default::default()
        };
        let path = r.prepare(list(&data, "entries"), "test").unwrap();
        assert_eq!(
            path,
            format!(
                "changes/snapshot?cluster=test&id={}",
                enc("helm:ns/chart:2")
            )
        );
        assert!(!r.accept(&mut data, Ok(json!({"id":"other","snapshot":"invalid"}))));
        assert!(data["entries"][0]["snapshot"].is_null() && !r.error.is_empty());
        for id in ["helm:ns/chart:2", "helm:ns/chart:1"] {
            r.prepare(list(&data, "entries"), "test").unwrap();
            assert!(r.accept(
                &mut data,
                Ok(json!({"id":id,"snapshot":format!("name: {id}")}))
            ));
        }
        assert!(r.prepare(list(&data, "entries"), "test").is_none());
        assert!(r.ready);
        r.base = None;
        assert!(r.prepare(list(&data, "entries"), "test").is_none());
        data["entries"][0]["subject"] = json!({"cluster":"demo-east"});
        assert!(r.prepare(list(&data, "entries"), "test").is_none());
        assert!(!r.ready && !r.error.is_empty());
    }
    #[test]
    fn rolling_window_pauses_for_frozen_windows_and_open_controls() {
        let mut t = Timeline {
            end: 1000,
            ..Default::default()
        };
        assert!(!t.due(1029));
        assert!(t.due(1030));
        t.menu = Some("kind");
        assert!(!t.due(1040));
        t.menu = None;
        t.enriching = true;
        assert!(!t.due(1040));
        t.enriching = false;
        t.older("123:45");
        assert!(!t.due(2000));
        t.first();
        assert!(!t.due(2000));
        t.frozen = None;
        assert!(t.due(2000));
        let mut rt = crate::tests::setup("pods");
        rt.update(|s, _| {
            s.open_panel(Incidents);
            s.panel.changes.timeline.end = 1000;
            s.poll_timelines();
            assert_eq!(s.panel.changes.timeline.end, 1000);
            assert!(s.panel.pending.is_none());
        });
    }

    #[test]
    fn timeline_freezes_cursor_and_preserves_partial_results() {
        let mut t = Timeline {
            end: 1690000000,
            search: "x&includeRoutine=true".into(),
            ..Default::default()
        };
        let path = t.path("demo-west");
        assert!(path.contains("&since=") && path.contains("&eventsOnly=true"));
        assert!(path.contains(&enc("critical,warning")) && !path.contains("&includeRoutine=true"));
        t.older("123:45");
        assert_eq!(t.frozen, Some(1690000000));
        assert!(
            t.path("demo-west")
                .contains(&format!("cursor={}", enc("123:45")))
        );
        t.first();
        assert!(t.cursors.is_empty());
        t.enriching = true;
        assert!(!t.path("demo-west").contains("&eventsOnly=true"));
        let mut rt = crate::tests::setup("pods");
        rt.update(|s, _| {
            s.open_panel(Incidents);
            s.panel.changes.timeline.enriching = true;
            s.panel.data = json!({"entries":[{"id":"event"}],"warning":"Partial"});
            s.panel.pending = Some((93, Stage::Read));
            s.panel_response(92, Ok(json!({"entries":[]})));
            assert_eq!(s.panel.pending, Some((93, Stage::Read)));
            s.panel_response(93, Err("unavailable".into()));
            assert_eq!(s.panel.data["entries"][0]["id"], "event");
            assert_eq!(
                s.panel.data["warning"],
                "Partial · Change history unavailable"
            );
        });
    }
}
