//! Resolve a virtual Pod to its actual host. The server reply cannot choose
//! another cluster or namespace. Those come from the original vCluster ID.
use super::*;
use crate::vclusters::Entry;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Host {
    identity: String,
    pending: Option<u64>,
    last: Option<Instant>,
    pub pod: Option<Link>,
    pub node: Option<Link>,
    pub error: Option<&'static str>,
}

impl Workspace {
    fn host_target(&self) -> Option<(Entry, String, Link)> {
        let entry = Entry::from_id(&self.desk.current().cluster)?;
        let (data, key) = self.detail_identity("Pod")?;
        let pod = Link::core(
            "Pod",
            val(&data["metadata"], "name"),
            val(&data["metadata"], "namespace"),
        );
        let id = format!(
            "{key}/{}/{}",
            val(&data["spec"], "nodeName"),
            val(&data["status"], "phase")
        );
        pod.valid().then_some((entry, id, pod))
    }
    pub fn host_rows(&self) -> Option<(Entry, Option<&Host>)> {
        let (entry, identity, _) = self.host_target()?;
        let host = &self.grid.inspection.reads.host;
        Some((entry, (host.identity == identity).then_some(host)))
    }
    pub(super) fn poll_host_pod(&mut self) {
        if self.collapsed || !self.desk.ready || !self.section_open("metadata") {
            return;
        }
        let Some((entry, identity, pod)) = self.host_target() else {
            return;
        };
        let host = &mut self.grid.inspection.reads.host;
        if host.identity != identity {
            *host = Host {
                identity,
                ..Default::default()
            }
        }
        if host.pending.is_some()
            || host.node.is_some()
            || host
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
        {
            return;
        }
        host.last = Some(Instant::now());
        if self.demo {
            host.error = Some("Unavailable");
            return;
        }
        let path = format!(
            "cluster/vclusters/host-pod?cluster={}&namespace={}&name={}",
            enc(&entry.id),
            enc(&pod.namespace),
            enc(&pod.name)
        );
        self.operation_id += 1;
        host.pending = Some(self.operation_id);
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
    }
    pub(super) fn receive_host_pod(&mut self, id: u64, res: &Response) -> bool {
        if self.grid.inspection.reads.host.pending != Some(id) {
            return false;
        }
        let target = self.host_target();
        let host = &mut self.grid.inspection.reads.host;
        host.pending = None;
        let Some((entry, _, _)) = target.filter(|(_, key, _)| host.identity == *key) else {
            *host = Host::default();
            return true;
        };
        host.pod = None;
        host.node = None;
        host.error = Some("Unavailable");
        match res {
            Err(e) if e.starts_with("host pod not found") || e.starts_with("404") => {
                host.error = Some("Not synced to host")
            }
            Ok(v) if v["host"] == entry.host && v["namespace"] == entry.namespace => {
                let pod = Link::core("Pod", val(v, "name"), &entry.namespace);
                let node = Link::core("Node", val(v, "nodeName"), "");
                if pod.valid() && (node.name.is_empty() || node.valid()) {
                    host.error = None;
                    host.pod = Some(pod);
                    host.node = node.valid().then_some(node);
                }
            }
            _ => {}
        }
        true
    }
    pub fn visit_host(&mut self, node: bool) {
        let Some((entry, Some(host))) = self.host_rows() else {
            return;
        };
        let Some(link) = (if node { &host.node } else { &host.pod }).clone() else {
            return;
        };
        if !self.can_restore_cluster(&entry.host)
            || self.panel.page != Page::Closed
            || self.panel.confirm.is_some()
        {
            return;
        }
        self.desk.picker = Some(Picker::Cluster);
        self.choose(&entry.host);
        if self.desk.current().cluster == entry.host {
            self.follow_link(link, false)
        }
    }
}
