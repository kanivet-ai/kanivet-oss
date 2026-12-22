//! Inspector time series. Only the active, visible inspector owns an in-flight
//! request. A changed target, range or series set invalidates the response id.
use super::*;
use std::time::{Duration, Instant};
pub const METRICS: [(&str, &str); 6] = [
    ("cpu", "CPU"),
    ("memory", "Memory"),
    ("network_rx", "Net in"),
    ("network_tx", "Net out"),
    ("disk_read", "Disk read"),
    ("disk_write", "Disk write"),
];
pub const RANGES: [&str; 5] = ["5m", "15m", "1h", "6h", "24h"];
pub const LIMIT: usize = 8;
pub const LEGEND: usize = 20;
pub fn supports(kind: &str) -> bool {
    matches!(
        kind,
        "Node" | "Pod" | "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet"
    )
}

#[derive(Default)]
pub struct Series {
    identity: String,
    pub metric: usize,
    pub range: Option<usize>,
    pub pods: Option<Vec<Value>>,
    pub visible: BTreeSet<String>,
    pub data: Option<Value>,
    pub error: Option<String>,
    pub width: f32,
    pub zoom: bool,
    pending: Option<(u64, bool)>,
    last: Option<Instant>,
}
impl Series {
    pub fn range_name(&self) -> &'static str {
        RANGES[self.range.unwrap_or(1)]
    }
    pub fn selected(&self) -> impl Iterator<Item = &Value> {
        self.pods
            .iter()
            .flatten()
            .filter(|v| self.visible.contains(val(v, "name")))
            .take(LIMIT)
    }
    fn invalidate(&mut self) {
        self.pending = None;
        self.data = None;
        self.error = None;
        self.zoom = false;
        self.last = None;
    }
}

impl Workspace {
    fn metric_identity(&self) -> Option<(String, String, String, String)> {
        let kind = self
            .grid
            .inspection
            .active
            .as_ref()
            .map_or_else(|| self.inspected().current().kind.3, |x| x.kind.as_str());
        if !supports(kind) {
            return None;
        }
        let (data, key) = self.detail_identity(kind)?;
        let name = val(&data["metadata"], "name");
        let ns = val(&data["metadata"], "namespace");
        let mut link = Link::core(kind, name, ns);
        link.api = val(data, "apiVersion").into();
        if !link.valid() || (kind != "Node" && ns.is_empty()) {
            return None;
        }
        Some((key, kind.into(), name.into(), ns.into()))
    }

    pub fn poll_inspector_metrics(&mut self) {
        if self.collapsed || !self.desk.ready || !self.section_open("metrics") {
            return;
        }
        let Some((identity, kind, name, ns)) = self.metric_identity() else {
            return;
        };
        let node = kind == "Node";
        let f = &mut self.grid.inspection.series;
        // The user can switch controls before the first polling tick.
        if f.identity.is_empty() {
            f.identity = identity;
        } else if f.identity != identity {
            *f = Series {
                identity,
                ..Default::default()
            };
        }
        if f.pending.is_some()
            || f.last.is_some_and(|t| {
                t.elapsed()
                    < Duration::from_secs(if f.error.is_some() {
                        30
                    } else if node {
                        5
                    } else {
                        2
                    })
            })
        {
            return;
        }
        let cluster = enc(&self.desk.current().cluster);
        let discovery = !node && kind != "Pod" && f.pods.is_none();
        let path = if discovery {
            format!(
                "cluster/workloads/{}/{}/{}/pods?cluster={cluster}",
                enc(&kind),
                enc(&ns),
                enc(&name)
            )
        } else {
            let mut path = format!(
                "workspace/inspector-metrics?cluster={cluster}&metric={}&range={}",
                METRICS[f.metric].0,
                f.range_name()
            );
            if node {
                path.push_str(&format!("&node={}", enc(&name)));
            } else if kind == "Pod" {
                path.push_str(&format!("&namespace={}&pod={}", enc(&ns), enc(&name)));
            } else {
                if f.visible.is_empty() {
                    return;
                }
                path.push_str(&format!("&namespace={}", enc(&ns)));
                for pod in f.selected() {
                    path.push_str(&format!("&pod={}", enc(val(pod, "name"))));
                }
            }
            path
        };
        f.last = Some(Instant::now());
        if self.demo {
            f.error = Some("Metrics provider unreachable".into());
            return;
        }
        self.operation_id += 1;
        f.pending = Some((self.operation_id, discovery));
        self.desk
            .send(Request::Operation(self.operation_id, path, None));
    }

    pub(super) fn receive_inspector_metrics(&mut self, id: u64, res: &Response) -> bool {
        let Some((expected, discovery)) = self.grid.inspection.series.pending else {
            return false;
        };
        if expected != id {
            return false;
        }
        let target = self.metric_identity();
        let f = &mut self.grid.inspection.series;
        f.pending = None;
        if !target.is_some_and(|(key, _, _, _)| key == f.identity) {
            *f = Series::default();
            return true;
        }
        match res {
            Err(e) => f.error = Some(e.clone()),
            Ok(v) if discovery => {
                let Some(rows) = v["pods"].as_array() else {
                    f.error = Some("Invalid workload pod response.".into());
                    return true;
                };
                let mut seen = BTreeSet::new();
                let pods = rows
                    .iter()
                    .filter(|row| {
                        let name = val(row, "name");
                        Link::core("Pod", name, "default").valid() && seen.insert(name)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                f.visible = pods
                    .iter()
                    .take(LIMIT)
                    .map(|p| val(p, "name").to_owned())
                    .collect();
                f.pods = Some(pods);
                f.invalidate();
                self.poll_inspector_metrics();
            }
            Ok(v) => {
                f.error = None;
                f.data = Some(v.clone());
            }
        }
        true
    }
    pub fn metric_choice(&mut self, metric: Option<usize>, range: Option<usize>) {
        let f = &mut self.grid.inspection.series;
        if let Some(i) = metric.filter(|&n| n < METRICS.len()) {
            f.metric = i;
        }
        if let Some(i) = range.filter(|&n| n < RANGES.len()) {
            f.range = Some(i);
        }
        if metric.is_none() && range.is_none() && f.pods.as_ref().is_some_and(Vec::is_empty) {
            f.pods = None;
        }
        f.invalidate();
        self.poll_inspector_metrics();
    }
    pub fn select_chart_pod(&mut self, name: &str) {
        let f = &mut self.grid.inspection.series;
        if !f.pods.iter().flatten().any(|v| v["name"] == name) {
            return;
        }
        if !f.visible.remove(name) {
            if f.visible.len() >= LIMIT {
                return;
            }
            f.visible.insert(name.to_owned());
        }
        f.invalidate();
        self.poll_inspector_metrics();
    }
}
