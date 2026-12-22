//! Virtual clusters are child contexts, never aliases of the host.
use super::*;
use engine::{Method, Request, Response, enc};
use inventory::{list, val};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub host: String,
    pub name: String,
    pub namespace: String,
    pub phase: String,
    pub ready: bool,
}
impl Entry {
    fn new(host: &str, namespace: &str, name: &str) -> Option<Self> {
        let valid = |text: &str| {
            !text.is_empty()
                && text.len() <= 253
                && text.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                })
        };
        if host.is_empty()
            || host.starts_with("vcluster:")
            || host.chars().any(char::is_control)
            || !valid(namespace)
            || namespace.contains('.')
            || !valid(name)
        {
            return None;
        }
        Some(Self {
            id: format!("vcluster:{host}:{namespace}:{name}"),
            host: host.to_owned(),
            name: name.to_owned(),
            namespace: namespace.to_owned(),
            phase: String::new(),
            ready: false,
        })
    }
    pub(super) fn from_id(id: &str) -> Option<Self> {
        // Host names such as EKS ARNs contain both colons and slashes.
        let (prefix, name) = id.strip_prefix("vcluster:")?.rsplit_once(':')?;
        let (host, namespace) = prefix.rsplit_once(':')?;
        Self::new(host, namespace, name)
    }
    fn matches(&self, v: &Value) -> bool {
        v["id"] == self.id
            && v["host"] == self.host
            && v["namespace"] == self.namespace
            && v["name"] == self.name
    }
}
#[derive(Default)]
struct Host {
    rows: Vec<Entry>,
    error: Option<String>,
    last: Option<Instant>,
}
enum Job {
    List(String),
    Connect(Entry, bool),
    Disconnect(String),
}
#[derive(Default)]
pub struct State {
    hosts: BTreeMap<String, Host>,
    pending: BTreeMap<u64, Job>,
    owned: BTreeSet<String>,
    overview: BTreeSet<String>,
}
impl Workspace {
    pub fn can_restore_cluster(&self, id: &str) -> bool {
        if id.starts_with("vcluster:") {
            return Entry::from_id(id).is_some_and(|e| {
                self.desk.clusters.contains(&e.host) && !self.manager.context_disabled(&e.host)
            });
        }
        !self.manager.context_disabled(id) && self.desk.clusters.iter().any(|name| name == id)
    }
    pub fn restore_vcluster(&mut self, id: &str, overview: bool) {
        if Entry::from_id(id).is_some() && self.can_restore_cluster(id) {
            // The upstream ensureVClusterAlive gate reconnects once when this
            // context is watched. Inactive tabs do not start a port forward.
            self.vclusters.owned.insert(id.to_owned());
            if overview {
                self.vclusters.overview.insert(id.to_owned());
            }
        }
    }
    pub fn saved_vcluster_overview(&self, id: &str) -> bool {
        self.vclusters.owned.contains(id)
            && (self.vclusters.overview.contains(id)
                || (self.desk.current().cluster == id
                    && self.panel.page == Page::Overview
                    && self.panel.cluster == id))
    }
    pub fn freeze_vcluster(&mut self) {
        let host = &self.desk.current().cluster;
        for job in self.vclusters.pending.values_mut() {
            if let Job::Connect(e, foreground) = job
                && e.host == *host
            {
                *foreground = false
            }
        }
        if !self.vclusters.owned.is_empty()
            && self.panel.page == Page::Overview
            && self.panel.cluster == *host
        {
            self.vclusters.overview.insert(host.clone());
            self.panel = Default::default()
        }
    }
    pub fn thaw_vcluster(&mut self) {
        if self.panel.page == Page::Closed
            && self.vclusters.overview.remove(&self.desk.current().cluster)
        {
            self.open_panel(Page::Overview)
        }
    }
    pub fn close_vcluster(&mut self, id: &str) {
        self.vclusters.overview.remove(id);
        self.vclusters.hosts.remove(id);
        self.vclusters
            .pending
            .retain(|_, job| !matches!(job, Job::List(h) if h==id));
        if self.vclusters.owned.remove(id) {
            self.release_vcluster(id.into())
        }
    }
    pub fn reset_vcluster_requests(&mut self) {
        self.vclusters.pending.clear();
        self.vclusters.hosts.clear();
    }

    pub fn vcluster_rows(&self) -> &[Entry] {
        self.vclusters
            .hosts
            .get(&self.desk.current().cluster)
            .map(|h| h.rows.as_slice())
            .unwrap_or_default()
    }
    pub fn vcluster_error(&self) -> Option<&str> {
        self.vclusters
            .hosts
            .get(&self.desk.current().cluster)
            .and_then(|h| h.error.as_deref())
    }
    pub fn vcluster_busy(&self) -> bool {
        let host = &self.desk.current().cluster;
        self.vclusters.pending.values().any(|op| match op {
            Job::List(h) => h == host,
            Job::Connect(e, _) => &e.host == host,
            Job::Disconnect(_) => false,
        })
    }
    pub fn poll_vclusters(&mut self) {
        if !self.demo
            && self
                .vclusters
                .hosts
                .get(&self.desk.current().cluster)
                .and_then(|h| h.last)
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(60))
        {
            self.refresh_vclusters()
        }
    }
    pub fn refresh_vclusters(&mut self) {
        let host = self.desk.current().cluster.clone();
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || host.is_empty()
            || host.starts_with("vcluster:")
            || self.vcluster_busy()
        {
            return;
        }
        self.operation_id += 1;
        self.vclusters
            .pending
            .insert(self.operation_id, Job::List(host.clone()));
        self.desk.send(Request::Operation(
            self.operation_id,
            format!("cluster/vclusters?cluster={}", enc(&host)),
            None,
        ))
    }
    fn can_enter_vcluster(&self) -> bool {
        !self.panel.dirty()
            && self.panel.confirm.is_none()
            && self.panel.console.is_none()
            && (self.panel.pending.is_none() || self.panel.page == Page::Overview)
            && match self.panel.page {
                Page::Chat => self.panel.first.text.is_empty(),
                Page::GitOps => self.panel.gitops.review.is_none(),
                Page::Postgres => self.panel.cnpg.review.is_none(),
                Page::Argo => self.panel.argo.review.is_none(),
                Page::Helm => self.panel.helm.preview.is_null(),
                _ => true,
            }
    }
    fn enter_vcluster(&mut self, id: &str) {
        // freeze_grid parks the host's overview, comparison and topology.
        // Leave other read-only panels before changing the active context.
        if !matches!(
            self.panel.page,
            Page::Closed | Page::Overview | Page::Topology | Page::Compare
        ) {
            self.panel_close();
        }
        self.desk.picker = Some(Picker::Cluster);
        self.choose(id);
    }
    pub fn connect_vcluster(&mut self, e: Entry) {
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.vcluster_busy()
            || e.host != self.desk.current().cluster
            || !self.vcluster_rows().contains(&e)
        {
            return;
        }
        if !self.can_enter_vcluster() {
            self.notice = Some("Finish the current task before opening a virtual cluster.".into());
            return;
        }
        if self.desk.tabs.iter().any(|t| t.cluster == e.id) {
            self.enter_vcluster(&e.id);
            return;
        }
        if self
            .vclusters
            .pending
            .values()
            .any(|job| matches!(job,Job::Disconnect(id) if *id==e.id))
        {
            self.notice =
                Some("The previous virtual cluster session is closing. Try again.".into());
            return;
        }
        let body = json!({"host":e.host,"name":e.name,"namespace":e.namespace});
        self.operation_id += 1;
        self.vclusters
            .pending
            .insert(self.operation_id, Job::Connect(e, true));
        self.desk.send(Request::Operation(
            self.operation_id,
            "cluster/vclusters/connect".into(),
            Some(body),
        ))
    }
    fn release_vcluster(&mut self, id: String) {
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.tabs.iter().any(|t| t.cluster == id)
        {
            return;
        }
        self.operation_id += 1;
        self.desk.send(Request::Manage(
            self.operation_id,
            Method::Delete,
            format!("cluster/vclusters/{}", enc(&id)),
            Value::Null,
        ));
        self.vclusters
            .pending
            .insert(self.operation_id, Job::Disconnect(id));
    }
    pub fn vcluster_response(&mut self, id: u64, res: &Response) -> bool {
        let Some(job) = self.vclusters.pending.remove(&id) else {
            return false;
        };
        match job {
            Job::List(host) => {
                if !self.desk.tabs.iter().any(|t| t.cluster == host) {
                    return true;
                }
                let state = self.vclusters.hosts.entry(host.clone()).or_default();
                state.last = Some(Instant::now());
                state.rows.clear();
                state.error = res.as_ref().err().cloned();
                if let Ok(v) = res {
                    let mut seen = BTreeSet::new();
                    for item in list(v, "vclusters") {
                        if let Some(mut e) =
                            Entry::new(&host, val(item, "namespace"), val(item, "name"))
                            && seen.insert(e.id.clone())
                        {
                            e.phase = val(item, "phase").to_owned();
                            e.ready = item["ready"] == true;
                            state.rows.push(e);
                        }
                    }
                }
            }
            Job::Connect(e, foreground) => {
                let active = foreground
                    && self.desk.current().cluster == e.host
                    && self.desk.picker.is_none()
                    && self.can_enter_vcluster();
                if !active || !res.as_ref().is_ok_and(|v| e.matches(v)) {
                    if active {
                        self.notice = Some(res.as_ref().err().cloned().unwrap_or_else(|| {
                            "Virtual cluster identity changed. Refresh first.".into()
                        }))
                    }
                    self.release_vcluster(e.id);
                    return true;
                }
                self.vclusters.overview.insert(e.id.clone());
                self.vclusters.owned.insert(e.id.clone());
                self.enter_vcluster(&e.id);
            }
            Job::Disconnect(_) => {
                if let Err(message) = res {
                    self.notice = Some(format!(
                        "Could not disconnect the virtual cluster. {message}"
                    ))
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};
    const HOST: &str = "arn:aws:eks:demo:000000000000:cluster/team";
    const ID: &str = "vcluster:arn:aws:eks:demo:000000000000:cluster/team:team-1:dev";
    fn setup() -> (Workspace, Receiver<Request>, Entry) {
        let (tx, rx) = channel();
        let mut s = Workspace::default();
        s.desk.clusters = vec![HOST.into(), "another".into()];
        s.desk.ready = true;
        s.desk.tab().cluster = HOST.into();
        s.desk.picker = None;
        s.desk.tx = Some(tx);
        s.poll_vclusters();
        let Some(Request::Operation(id, path, None)) = rx.try_iter().next() else {
            panic!("expected a host listing")
        };
        assert_eq!(path, format!("cluster/vclusters?cluster={}", enc(HOST)));
        assert!(s.vcluster_busy());
        let v = json!({"name":"dev","namespace":"team-1","phase":"Ready","ready":true});
        assert!(s.vcluster_response(
            id,
            &Ok(json!({"vclusters":[v.clone(),v,{"name":"bad/name","namespace":"team-1"}]}))
        ));
        assert_eq!(s.vcluster_rows().len(), 1);
        let entry = s.vcluster_rows()[0].clone();
        assert_eq!(entry.id, ID);
        assert!(entry.ready);
        (s, rx, entry)
    }
    fn connect(s: &mut Workspace, rx: &Receiver<Request>, entry: &Entry) -> u64 {
        s.connect_vcluster(entry.clone());
        s.connect_vcluster(entry.clone());
        let Some(Request::Operation(id, path, Some(data))) = rx.try_iter().next() else {
            panic!("expected connect")
        };
        assert_eq!(path, "cluster/vclusters/connect");
        assert_eq!(data, json!({"name":"dev","namespace":"team-1","host":HOST}));
        assert_eq!(rx.try_iter().count(), 0);
        id
    }
    fn connected() -> Response {
        Ok(json!({"host":HOST,"namespace":"team-1","name":"dev","id":ID,"localPort":12345}))
    }
    fn released(rx: &Receiver<Request>) {
        let paths = rx
            .try_iter()
            .filter_map(|job| match job {
                Request::Manage(_, Method::Delete, path, _) => Some(path),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(paths, [format!("cluster/vclusters/{}", enc(ID))])
    }
    #[test]
    fn vcluster_scoped_dashboard_deduplication_close_and_restore() {
        let (mut s, rx, e) = setup();
        s.filter_mut(0).query = TextEdit::new("host-filter");
        let token = connect(&mut s, &rx, &e);
        assert_eq!(s.desk.current().cluster, HOST);
        s.vcluster_response(token, &connected());
        assert_eq!(s.desk.tabs.len(), 2);
        assert_eq!(s.desk.current().cluster, ID);
        assert_eq!(s.panel.page, Page::Overview);
        assert_eq!(s.panel.cluster, ID);
        assert!(s.vcluster_rows().is_empty());
        assert!(rx.try_iter().any(|op|matches!(op,Request::Operation(_,path,None) if path==format!("cluster/dashboard?cluster={}",enc(ID)))));
        let session = session::snapshot(&s);
        assert!(!session.to_string().contains("localPort"));
        s.switch(0);
        assert_eq!(s.panel.page, Page::Closed);
        assert_eq!(s.filter(0).unwrap().query.text, "host-filter");
        s.connect_vcluster(e);
        assert_eq!(s.desk.tabs.len(), 2);
        assert_eq!(s.panel.cluster, ID);
        s.close(1);
        assert_eq!(s.desk.current().cluster, HOST);
        assert_eq!(s.panel.page, Page::Closed);
        released(&rx);
        let mut restored = Workspace::default();
        restored.previous_session = Some(session);
        restored.receive(vec![engine::Update::Ready(vec![HOST.into()])]);
        assert_eq!(restored.desk.current().cluster, ID);
        assert_eq!(restored.panel.cluster, ID);
        assert!(restored.vclusters.owned.contains(ID));
        assert!(!restored.can_restore_cluster("vcluster:unknown:team-1:dev"));
        assert!(!restored.can_restore_cluster("vcluster:vcluster:west:ns:name:ns:nested"));
    }
    #[test]
    fn vcluster_late_and_swapped_targets_never_replace_the_host() {
        for changed in [true, false] {
            let (mut s, rx, e) = setup();
            let id = connect(&mut s, &rx, &e);
            let mut response = connected().unwrap();
            if changed {
                response["host"] = json!("another")
            } else {
                s.desk.picker = Some(Picker::Cluster);
                s.choose("another");
                s.switch(0);
            }
            s.vcluster_response(id, &Ok(response));
            assert_eq!(s.desk.current().cluster, HOST);
            assert!(!s.desk.tabs.iter().any(|t| t.cluster == ID));
            assert!(s.vclusters.owned.is_empty());
            released(&rx);
        }
    }
    #[test]
    fn vcluster_preserves_host_overview_and_protects_new_drafts() {
        let (mut s, rx, e) = setup();
        s.panel.page = Page::Overview;
        s.panel.cluster = HOST.into();
        let id = connect(&mut s, &rx, &e);
        s.vcluster_response(id, &connected());
        assert_eq!(s.panel.cluster, ID);
        s.switch(0);
        assert_eq!(s.panel.page, Page::Overview);
        assert_eq!(s.panel.cluster, HOST);
        s.panel = Default::default();
        s.panel.page = Page::Events;
        s.panel.cluster = HOST.into();
        s.connect_vcluster(e);
        assert_eq!(s.panel.page, Page::Overview);
        assert_eq!(s.panel.cluster, ID);

        let (mut s, rx, e) = setup();
        let id = connect(&mut s, &rx, &e);
        s.panel.page = Page::Chat;
        s.panel.first = TextEdit::new("unfinished");
        s.vcluster_response(id, &connected());
        assert_eq!(s.desk.current().cluster, HOST);
        assert_eq!(s.panel.first.text, "unfinished");
        released(&rx);
    }
    #[test]
    fn vcluster_offline_invalid_and_failed_requests_keep_host_usable() {
        let (mut s, rx, e) = setup();
        let mut bad = e.clone();
        bad.namespace = "other".into();
        s.connect_vcluster(bad);
        assert_eq!(rx.try_iter().count(), 0);
        let id = connect(&mut s, &rx, &e);
        s.vcluster_response(id, &Err("vcluster_not_ready".into()));
        assert_eq!(s.notice.as_deref(), Some("vcluster_not_ready"));
        assert_eq!(s.desk.current().cluster, HOST);
        released(&rx);
        s.demo = true;
        s.refresh_vclusters();
        s.connect_vcluster(e);
        assert_eq!(rx.try_iter().count(), 0);
    }
}
