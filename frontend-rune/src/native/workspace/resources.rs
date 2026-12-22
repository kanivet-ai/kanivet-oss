// Table data comes from the existing compact watcher. Keep values from
// ConfigMaps out of search, checkpoints and the cached list.
use super::*;

#[path = "resource_columns.rs"]
mod extra;
pub use extra::{LOAD_COLUMNS, NodeMeters};

// The integration control plane seeds only these eleven kinds.
pub const SEEDED: [Kind; 11] = [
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

pub const ALL: [Kind; 35] = [
    SEEDED[0],
    SEEDED[1],
    SEEDED[2],
    SEEDED[3],
    SEEDED[4],
    SEEDED[5],
    SEEDED[6],
    SEEDED[7],
    SEEDED[8],
    SEEDED[9],
    SEEDED[10],
    Kind("Endpoints", "endpoints", "", "Endpoints"),
    Kind(
        "IngressClasses",
        "ingressclasses",
        "networking.k8s.io",
        "IngressClass",
    ),
    Kind(
        "GatewayClasses",
        "gatewayclasses",
        "gateway.networking.k8s.io",
        "GatewayClass",
    ),
    Kind(
        "Gateways",
        "gateways",
        "gateway.networking.k8s.io",
        "Gateway",
    ),
    Kind(
        "HTTPRoutes",
        "httproutes",
        "gateway.networking.k8s.io",
        "HTTPRoute",
    ),
    Kind(
        "GRPCRoutes",
        "grpcroutes",
        "gateway.networking.k8s.io",
        "GRPCRoute",
    ),
    Kind(
        "NetworkPolicies",
        "networkpolicies",
        "networking.k8s.io",
        "NetworkPolicy",
    ),
    Kind(
        "EndpointSlices",
        "endpointslices",
        "discovery.k8s.io",
        "EndpointSlice",
    ),
    Kind("Secrets", "secrets", "", "Secret"),
    Kind("ServiceAccounts", "serviceaccounts", "", "ServiceAccount"),
    Kind("LimitRanges", "limitranges", "", "LimitRange"),
    Kind("ResourceQuotas", "resourcequotas", "", "ResourceQuota"),
    Kind(
        "HorizontalPodAutoscalers",
        "horizontalpodautoscalers",
        "autoscaling",
        "HorizontalPodAutoscaler",
    ),
    Kind(
        "PersistentVolumes",
        "persistentvolumes",
        "",
        "PersistentVolume",
    ),
    Kind(
        "StorageClasses",
        "storageclasses",
        "storage.k8s.io",
        "StorageClass",
    ),
    Kind(
        "VolumeAttachments",
        "volumeattachments",
        "storage.k8s.io",
        "VolumeAttachment",
    ),
    Kind("Roles", "roles", "rbac.authorization.k8s.io", "Role"),
    Kind(
        "RoleBindings",
        "rolebindings",
        "rbac.authorization.k8s.io",
        "RoleBinding",
    ),
    Kind(
        "ClusterRoles",
        "clusterroles",
        "rbac.authorization.k8s.io",
        "ClusterRole",
    ),
    Kind(
        "ClusterRoleBindings",
        "clusterrolebindings",
        "rbac.authorization.k8s.io",
        "ClusterRoleBinding",
    ),
    Kind(
        "CustomResourceDefinitions",
        "customresourcedefinitions",
        "apiextensions.k8s.io",
        "CustomResourceDefinition",
    ),
    Kind("Nodes", "nodes", "", "Node"),
    Kind("Namespaces", "namespaces", "", "Namespace"),
    Kind(
        "PriorityClasses",
        "priorityclasses",
        "scheduling.k8s.io",
        "PriorityClass",
    ),
];

impl Kind {
    pub fn version(self) -> &'static str {
        if self.1 == "horizontalpodautoscalers" {
            "v2"
        } else {
            "v1"
        }
    }
    pub fn api_version(self) -> String {
        if self.2.is_empty() {
            self.version().into()
        } else {
            format!("{}/{}", self.2, self.version())
        }
    }
    pub fn namespaced(self) -> bool {
        !matches!(
            self.1,
            "ingressclasses"
                | "gatewayclasses"
                | "persistentvolumes"
                | "storageclasses"
                | "volumeattachments"
                | "customresourcedefinitions"
                | "clusterroles"
                | "clusterrolebindings"
                | "nodes"
                | "namespaces"
                | "priorityclasses"
        )
    }
    // A namespace selection still applies when returning to the previous
    // namespaced list. Never send that filter to a cluster-scoped endpoint.
    pub fn namespace<'a>(self, selection: &'a str) -> &'a str {
        if self.namespaced() { selection } else { "" }
    }
}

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
        _ => extra::schema(kind),
    }
}
pub fn status(v: &Value, k: Kind) -> (String, Health) {
    use Health::*;
    if k.1 != "persistentvolumes" && extra::schema(k).iter().any(|(name, _)| *name == "Status") {
        let state = extra::status_text(v, k);
        let health = match state.as_str() {
            "Ready" | "Active" => Good,
            "Not Ready" | "Failed" => Problem,
            "-" => Done,
            _ if state.starts_with("Not Ready") => Problem,
            _ => Waiting,
        };
        return (state, health);
    }
    let (state, h) = match k.1 {
        "persistentvolumeclaims" | "persistentvolumes" => match val(v, "phase") {
            "Bound" => ("Bound", Good),
            "Available" => ("Available", Good),
            "Released" => ("Released", Waiting),
            "Failed" => ("Failed", Problem),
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
        _ => extra::cells(v, k),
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
