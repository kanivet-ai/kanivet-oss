//! Short-lived reads owned by one inspector. Late responses never populate a
//! different cluster, resource, or incarnation of the same name.
use super::*;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Reads {
    pub history: history::History,
    pub network: network::Read,
    pub host: host::Host,
    pub toggled: BTreeSet<String>,
    pub query: TextEdit,
    pub config: BTreeMap<String, Response>,
    pending: BTreeMap<u64, (String, Link)>,
    pub pods: Option<Response>,
    pub pods_error: Option<String>,
    pub sort: usize,
    pub sort_open: bool,
    pub hide_finished: bool,
    node: String,
    request: Option<u64>,
    last_fetch: Option<Instant>,
}
impl Reads {
    pub fn clear(&mut self) {
        *self = Self {
            sort: self.sort,
            ..Self::default()
        };
    }
    pub fn toggle(&mut self, key: &str) -> bool {
        if self.toggled.remove(key) {
            false
        } else {
            self.toggled.insert(key.to_owned())
        }
    }
}
#[derive(Default, Debug)]
pub struct ConfigRef {
    pub optional: bool,
    pub keys: BTreeSet<String>,
    pub usages: Vec<(String, String)>,
}

pub fn config_refs(spec: &Value) -> BTreeMap<String, ConfigRef> {
    use inventory::list;
    fn add<'a>(
        all: &'a mut BTreeMap<String, ConfigRef>,
        source: &Value,
    ) -> Option<&'a mut ConfigRef> {
        let name = val(source, "name");
        if name.is_empty() {
            return None;
        }
        let entry = all.entry(name.to_string()).or_insert_with(|| ConfigRef {
            optional: true,
            ..Default::default()
        });
        entry.optional &= source["optional"] == true;
        Some(entry)
    }
    let mut refs = BTreeMap::new();
    let containers = ["initContainers", "containers", "ephemeralContainers"]
        .into_iter()
        .flat_map(|key| list(spec, key))
        .collect::<Vec<_>>();
    for v in list(spec, "volumes") {
        let projected = list(&v["projected"], "sources")
            .iter()
            .map(|s| &s["configMap"]);
        for source in std::iter::once(&v["configMap"]).chain(projected) {
            let Some(r) = add(&mut refs, source) else {
                continue;
            };
            for item in list(source, "items") {
                if let Some(key) = item["key"].as_str() {
                    r.keys.insert(key.into());
                }
            }
            let start = r.usages.len();
            for c in &containers {
                for mount in list(c, "volumeMounts")
                    .iter()
                    .filter(|m| m["name"] == v["name"])
                {
                    let mut path = format!("mounted at {}", val(mount, "mountPath"));
                    if let Some(sub) = mount["subPath"].as_str().filter(|x| !x.is_empty()) {
                        path.push_str(&format!(" (subPath {sub})"));
                    }
                    r.usages.push((val(c, "name").into(), path));
                }
            }
            if r.usages.len() == start {
                r.usages.push((
                    String::new(),
                    format!("volume {} (not mounted)", val(v, "name")),
                ));
            }
        }
    }
    for c in containers {
        for source in list(c, "envFrom") {
            let Some(r) = add(&mut refs, &source["configMapRef"]) else {
                continue;
            };
            let mut usage = String::from("all keys as env");
            if let Some(prefix) = source["prefix"].as_str().filter(|x| !x.is_empty()) {
                usage.push_str(&format!(" (prefix {prefix})"));
            }
            r.usages.push((val(c, "name").into(), usage));
        }
        for var in list(c, "env") {
            let source = &var["valueFrom"]["configMapKeyRef"];
            let Some(r) = add(&mut refs, source) else {
                continue;
            };
            let key = val(source, "key");
            if !key.is_empty() {
                r.keys.insert(key.into());
            }
            r.usages.push((
                val(c, "name").into(),
                format!("${} ← {}", val(var, "name"), key),
            ));
        }
    }
    refs
}

impl Workspace {
    pub(super) fn detail_identity(&self, kind: &str) -> Option<(&Value, String)> {
        let state = &self.grid.inspection;
        let v = if let Some(link) = &state.active {
            let data = state.data.as_ref()?.as_ref().ok()?;
            if link.kind != kind || !link.identifies(data) {
                return None;
            }
            data
        } else {
            let desk = self.inspected();
            if desk.current().kind.3 != kind {
                return None;
            }
            let item = desk.item()?;
            let data = desk.detail.as_ref()?.as_ref().ok()?;
            let mut expected = Link::core(kind, &item.name, &item.ns);
            expected.api = desk.current().kind.api_version();
            expected.uid = item.uid.clone();
            if expected.uid.is_empty() || !expected.identifies(data) {
                return None;
            }
            data
        };
        let m = &v["metadata"];
        let cluster = &self.desk.current().cluster;
        if cluster.is_empty() {
            return None;
        }
        let key = format!(
            "{cluster}/{kind}/{}/{}/{}",
            val(m, "namespace"),
            val(m, "name"),
            val(m, "uid")
        );
        Some((v, key))
    }

    pub fn toggle_config_ref(&mut self, name: &str) {
        let Some((pod, identity)) = self.detail_identity("Pod") else {
            return;
        };
        let link = Link::core("ConfigMap", name, val(&pod["metadata"], "namespace"));
        if !link.valid() || !config_refs(&pod["spec"]).contains_key(name) {
            return;
        }
        let r = &mut self.grid.inspection.reads;
        if !r.toggle(&format!("config:{name}"))
            || matches!(r.config.get(name), Some(Ok(_)))
            || r.pending.values().any(|(_, x)| x.name == name)
        {
            return;
        }
        r.config.remove(name);
        if self.demo {
            r.config
                .insert(name.into(), Ok(json!({"data":{"app.conf":"mode=demo"}})));
        } else if self.desk.ready {
            self.operation_id += 1;
            let path = link.path(&self.desk.current().cluster);
            r.pending.insert(self.operation_id, (identity, link));
            self.desk
                .send(Request::Operation(self.operation_id, path, None));
        } else {
            r.config.insert(
                name.into(),
                Err("Disconnected. Reconnect and reopen this entry.".into()),
            );
        }
    }

    pub fn poll_node_pods(&mut self) {
        self.poll_host_pod();
        if self.collapsed || !self.section_open("node-pods") {
            return;
        }
        let Some((data, identity)) = self.detail_identity("Node") else {
            return;
        };
        let name = val(&data["metadata"], "name").to_owned();
        if !Link::core("Node", &name, "").valid() {
            return;
        }
        let r = &mut self.grid.inspection.reads;
        if r.node != identity {
            r.clear();
            r.node = identity;
        }
        if r.request.is_some()
            || r.last_fetch
                .is_some_and(|at| at.elapsed() < Duration::from_secs(10))
        {
            return;
        }
        if self.demo {
            r.last_fetch = Some(Instant::now());
            r.pods = Some(Ok(json!({"node":name,"pods":[]})));
        } else if self.desk.ready {
            r.last_fetch = Some(Instant::now());
            self.operation_id += 1;
            r.request = Some(self.operation_id);
            let path = format!(
                "cluster/nodes/{}/pods?cluster={}",
                enc(&name),
                enc(&self.desk.current().cluster)
            );
            self.desk
                .send(Request::Operation(self.operation_id, path, None));
        }
    }
    pub fn refresh_node_pods(&mut self) {
        self.grid.inspection.reads.last_fetch = None;
        self.poll_node_pods();
    }

    pub(super) fn receive_inspector_read(&mut self, id: u64, res: &Response) -> bool {
        if self.receive_host_pod(id, res) {
            return true;
        }
        if let Some((identity, link)) = self.grid.inspection.reads.pending.remove(&id) {
            if self
                .detail_identity("Pod")
                .is_some_and(|(_, key)| key == identity)
            {
                let response = res.as_ref().map_err(Clone::clone).and_then(|v| {
                    if !link.identifies(v) {
                        return Err("ConfigMap changed. Reopen this entry.".into());
                    }
                    // Keep text only for the open inspector. Never cache binary contents.
                    let binary_keys = v["binaryData"]
                        .as_object()
                        .into_iter()
                        .flat_map(|m| m.keys())
                        .collect::<Vec<_>>();
                    Ok(json!({"data":v["data"],"binaryKeys":binary_keys}))
                });
                self.grid
                    .inspection
                    .reads
                    .config
                    .insert(link.name, response);
            }
            return true;
        }
        if self.grid.inspection.reads.request == Some(id) {
            self.grid.inspection.reads.request = None;
            let Some((node, identity)) = self.detail_identity("Node") else {
                return true;
            };
            if self.grid.inspection.reads.node != identity {
                return true;
            }
            let response = res.as_ref().map_err(Clone::clone).and_then(|v| {
                if v["node"] != node["metadata"]["name"] || !v["pods"].is_array() {
                    return Err("Unexpected Node pod report.".into());
                }
                Ok(v.clone())
            });
            let r = &mut self.grid.inspection.reads;
            r.pods_error = response.as_ref().err().cloned();
            if response.is_ok() || !matches!(r.pods, Some(Ok(_))) {
                r.pods = Some(response);
            }
            return true;
        }
        false
    }
}
