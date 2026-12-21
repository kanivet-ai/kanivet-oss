// Table data comes from the existing compact watcher. Keep values from
// ConfigMaps out of search, checkpoints and the cached list.
use super::*;

pub const ALL: [Kind; 11] = [
    POD,
    KINDS[1],
    KINDS[2],
    KINDS[3],
    KINDS[4],
    Kind("ReplicaSets", "replicasets", "apps", "ReplicaSet"),
    Kind("Jobs", "jobs", "batch", "Job"),
    Kind("CronJobs", "cronjobs", "batch", "CronJob"),
    Kind("ConfigMaps", "configmaps", "", "ConfigMap"),
    Kind(
        "PersistentVolumeClaims",
        "persistentvolumeclaims",
        "",
        "PersistentVolumeClaim",
    ),
    Kind("Ingresses", "ingresses", "networking.k8s.io", "Ingress"),
];

pub fn schema(kind: Kind) -> &'static [(&'static str, f32)] {
    match kind.1 {
        "services" => &[
            ("Type", 115.),
            ("Cluster IP", 110.),
            ("External IP", 120.),
            ("Port(s)", 130.),
        ],
        "replicasets" => &[("Desired", 90.), ("Current", 90.), ("Ready", 90.)],
        "jobs" => &[("Completions", 125.), ("Duration", 100.)],
        "cronjobs" => &[
            ("Schedule", 145.),
            ("Suspend", 80.),
            ("Active", 75.),
            ("Last Schedule", 135.),
        ],
        "persistentvolumeclaims" => &[
            ("Status", 95.),
            ("Volume", 135.),
            ("Capacity", 85.),
            ("Access Modes", 120.),
            ("Storage Class", 125.),
        ],
        "ingresses" => &[
            ("Class", 95.),
            ("Hosts", 165.),
            ("Address", 160.),
            ("Ports", 80.),
        ],
        _ => &[],
    }
}
pub fn status(v: &Value, k: Kind) -> (String, Health) {
    use Health::*;
    let (state, h) = match k.1 {
        "persistentvolumeclaims" => match val(v, "phase") {
            "Bound" => ("Bound", Good),
            "Lost" => ("Lost", Problem),
            "Pending" => ("Pending", Waiting),
            _ => ("Unknown", Waiting),
        },
        "jobs" => {
            let yes = |key| {
                list(v, "conditions")
                    .iter()
                    .any(|c| val(c, "type") == key && val(c, "status") == "True")
            };
            if yes("Failed") {
                ("Failed", Problem)
            } else if yes("Complete") || v["completionTime"].is_string() {
                ("Complete", Done)
            } else if num(v, "active") > 0 {
                ("Running", Good)
            } else {
                ("Pending", Waiting)
            }
        }
        "cronjobs" if v["suspend"] == true => ("Suspended", Done),
        "cronjobs" => ("Active", Good),
        _ => ("Available", Done),
    };
    (state.into(), h)
}
pub fn cells(v: &Value, k: Kind) -> Vec<String> {
    let or_dash = |s: &str| {
        if s.is_empty() {
            "—".to_string()
        } else {
            s.to_string()
        }
    };
    let join = |values: Vec<String>| or_dash(&values.join(", "));
    let address = || {
        join(
            list(&v["loadBalancer"], "ingress")
                .iter()
                .filter_map(|i| {
                    i["ip"]
                        .as_str()
                        .or(i["hostname"].as_str())
                        .map(str::to_string)
                })
                .collect(),
        )
    };
    match k.1 {
        "services" => vec![
            or_dash(val(v, "type")),
            or_dash(val(v, "clusterIP")),
            address(),
            join(
                list(v, "ports")
                    .iter()
                    .map(|p| {
                        let node = p["nodePort"]
                            .as_u64()
                            .map(|n| format!(":{n}"))
                            .unwrap_or_default();
                        format!(
                            "{}{node}/{}",
                            num(p, "port"),
                            p["protocol"].as_str().unwrap_or("TCP")
                        )
                    })
                    .collect(),
            ),
        ],
        "replicasets" => ["replicas", "statusReplicas", "readyReplicas"]
            .iter()
            .map(|key| num(v, key).to_string())
            .collect(),
        "jobs" => vec![
            format!(
                "{}/{}",
                num(v, "succeeded"),
                v["completions"].as_u64().unwrap_or(1)
            ),
            format!(
                "{}:{}",
                timestamp(val(v, "startTime")),
                timestamp(val(v, "completionTime"))
            ),
        ],
        "cronjobs" => vec![
            or_dash(val(v, "schedule")),
            if v["suspend"] == true {
                "True"
            } else {
                "False"
            }
            .into(),
            list(v, "active").len().to_string(),
            timestamp(val(v, "lastScheduleTime")).to_string(),
        ],
        "persistentvolumeclaims" => vec![
            or_dash(val(v, "phase")),
            or_dash(val(v, "volumeName")),
            or_dash(val(&v["capacity"], "storage")),
            join(
                list(v, "accessModes")
                    .iter()
                    .filter_map(|mode| {
                        Some(
                            match mode.as_str()? {
                                "ReadWriteOnce" => "RWO",
                                "ReadOnlyMany" => "ROX",
                                "ReadWriteMany" => "RWX",
                                "ReadWriteOncePod" => "RWOP",
                                other => other,
                            }
                            .to_string(),
                        )
                    })
                    .collect(),
            ),
            or_dash(val(v, "storageClassName")),
        ],
        "ingresses" => vec![
            or_dash(val(v, "ingressClassName")),
            join(
                list(v, "rules")
                    .iter()
                    .map(|r| r["host"].as_str().unwrap_or("*").to_owned())
                    .collect(),
            ),
            address(),
            if v["tls"].is_array() {
                if list(v, "tls").is_empty() {
                    "80"
                } else {
                    "80, 443"
                }
            } else {
                "—"
            }
            .into(),
        ],
        _ => Vec::new(),
    }
}
pub fn display(item: &Item, index: usize, name: &str, now: i64) -> String {
    let Some(value) = item.cells.get(index) else {
        return "—".into();
    };
    match name {
        "Duration" => value
            .split_once(':')
            .map(|(start, end)| {
                age_at(
                    start.parse().unwrap_or_default(),
                    end.parse().ok().filter(|t| *t > 0).unwrap_or(now),
                )
            })
            .unwrap_or_default(),
        "Last Schedule" => age_at(value.parse().unwrap_or_default(), now),
        _ => value.clone(),
    }
}
