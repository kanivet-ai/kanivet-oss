//! Extra built-in kinds in the Electron sidebar. Identity, namespace and age
//! are provided by the surrounding table. Widths follow useResizableColumns.
use super::*;

pub(super) fn schema(kind: Kind) -> &'static [(&'static str, f32)] {
    match kind.1 {
        "endpoints" => &[("Endpoints", 80.)],
        "endpointslices" => &[("AddressType", 80.), ("Ports", 120.), ("Endpoints", 80.)],
        "ingressclasses" => &[("Controller", 80.), ("Parameters", 80.)],
        "gatewayclasses" => &[("Controller", 80.), ("Accepted", 80.)],
        "gateways" => &[("Class", 100.), ("Address", 150.), ("Programmed", 80.)],
        "httproutes" | "grpcroutes" => &[("Hostnames", 80.)],
        "secrets" => &[("Type", 100.)],
        "serviceaccounts" => &[("Secrets", 80.)],
        "persistentvolumes" => &[
            ("Capacity", 100.),
            ("Access Modes", 120.),
            ("Reclaim Policy", 120.),
            ("Status", 100.),
            ("Storage Class", 120.),
        ],
        "rolebindings" | "clusterrolebindings" => &[("Role", 80.)],
        "nodes" => &[
            ("Status", 100.),
            ("Roles", 100.),
            ("Nodepool", 130.),
            ("Instance Type", 120.),
            ("Capacity Type", 100.),
            ("Zone", 110.),
            ("CPU", 90.),
            ("CPU Req", 90.),
            ("Memory", 90.),
            ("Mem Req", 90.),
            ("Pods", 90.),
            ("Taints", 150.),
            ("Version", 100.),
        ],
        "namespaces"
        | "networkpolicies"
        | "limitranges"
        | "resourcequotas"
        | "horizontalpodautoscalers"
        | "storageclasses"
        | "volumeattachments"
        | "priorityclasses" => &[("Status", 100.)],
        // Roles and ClusterRoles have only the common columns.
        _ => &[],
    }
}

fn first<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .map(|k| val(v, k))
        .find(|x| !x.is_empty())
        .unwrap_or("-")
}

fn condition<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    list(v, "conditions")
        .iter()
        .find(|c| val(c, "type") == name)
}

fn flag(v: &Value, name: &str) -> String {
    match condition(v, name) {
        Some(c) if c["status"] == "True" => "True",
        Some(_) => "False",
        None => "-",
    }
    .into()
}

// Mirror formatStatus for the table and for inventory status searches.
pub(super) fn status_text(v: &Value, k: Kind) -> String {
    let phase = val(v, "phase");
    if !phase.is_empty() {
        return phase.to_owned();
    }
    let Some(ready) = condition(v, "Ready") else {
        return "-".into();
    };
    let state = if ready["status"] == "True" {
        "Ready"
    } else {
        "Not Ready"
    };
    let mut flags = Vec::new();
    if v["unschedulable"] == true {
        flags.push("Cordoned");
    }
    if k.1 == "nodes" {
        for c in list(v, "conditions") {
            let name = val(c, "type");
            if c["status"] == "True"
                && matches!(
                    name,
                    "MemoryPressure" | "DiskPressure" | "PIDPressure" | "NetworkUnavailable"
                )
            {
                flags.push(name);
            }
        }
        if !val(v, "deletionTimestamp").is_empty() {
            flags.push("Terminating");
        }
    }
    if flags.is_empty() {
        state.into()
    } else {
        format!("{state} ({})", flags.join(", "))
    }
}

fn endpoints(v: &Value) -> String {
    let mut addresses = Vec::new();
    for subset in list(v, "subsets") {
        let port = subset["ports"][0]["port"].as_u64();
        for ip in list(subset, "addresses")
            .iter()
            .filter_map(|a| a["ip"].as_str())
        {
            addresses.push(match port {
                Some(port) => format!("{ip}:{port}"),
                None => ip.to_owned(),
            });
        }
    }
    if addresses.is_empty() {
        addresses.extend(
            list(v, "endpoints")
                .iter()
                .flat_map(|ep| list(ep, "addresses"))
                .filter_map(Value::as_str)
                .take(3)
                .map(str::to_owned),
        );
    }
    if addresses.is_empty() {
        "none".into()
    } else {
        addresses.join(", ")
    }
}

fn ports(v: &Value) -> String {
    let ports = list(v, "ports")
        .iter()
        .filter_map(|p| {
            let mut text = p["port"].as_u64()?.to_string();
            if let Some(node) = p["nodePort"].as_u64().filter(|n| *n != 0) {
                text.push_str(&format!(":{node}"));
            }
            let protocol = val(p, "protocol");
            if !matches!(protocol, "" | "TCP") {
                text.push('/');
                text.push_str(protocol);
            }
            Some(text)
        })
        .collect::<Vec<_>>();
    if ports.is_empty() {
        "-".into()
    } else {
        ports.join(", ")
    }
}

// Only the projected type participates in Secret rows. Never traverse the
// manifest, data, annotations or token references, even if a fixture has them.
fn secret_type(v: &Value) -> String {
    match first(v, &["type", "secretType"]) {
        "kubernetes.io/service-account-token" => "ServiceAccountToken",
        "kubernetes.io/dockerconfigjson" => "DockerConfig",
        "kubernetes.io/dockercfg" => "DockerCfg",
        "kubernetes.io/basic-auth" => "BasicAuth",
        "kubernetes.io/ssh-auth" => "SSHAuth",
        "kubernetes.io/tls" => "TLS",
        "bootstrap.kubernetes.io/token" => "BootstrapToken",
        "helm.sh/release.v1" => "HelmRelease",
        "connection.crossplane.io/v1alpha1" => "CrossplaneConn",
        other => other,
    }
    .into()
}

fn node_roles(labels: &Value) -> String {
    let mut roles = Vec::new();
    if labels
        .get("node-role.kubernetes.io/control-plane")
        .is_some()
        || labels.get("node-role.kubernetes.io/master").is_some()
    {
        roles.push("master");
    }
    if labels.get("node-role.kubernetes.io/worker").is_some() {
        roles.push("worker");
    }
    if let Some(map) = labels.as_object() {
        roles.extend(
            map.keys()
                .filter_map(|k| k.strip_prefix("node-role.kubernetes.io/"))
                .filter(|s| !matches!(*s, "control-plane" | "master" | "worker")),
        );
    }
    if roles.is_empty() {
        "<none>".into()
    } else {
        roles.join(",")
    }
}

fn capacity_type(labels: &Value) -> String {
    let karpenter = val(labels, "karpenter.sh/capacity-type");
    if !karpenter.is_empty() {
        return karpenter.into();
    }
    let eks = val(labels, "eks.amazonaws.com/capacityType");
    if !eks.is_empty() {
        return eks.to_ascii_lowercase().replace('_', "-");
    }
    match val(labels, "kubernetes.azure.com/scalesetpriority") {
        "regular" => "on-demand",
        "" if first(
            labels,
            &[
                "cloud.google.com/gke-spot",
                "cloud.google.com/gke-preemptible",
            ],
        ) == "true" =>
        {
            "spot"
        }
        "" => "-",
        aks => aks,
    }
    .into()
}

fn taints(v: &Value) -> String {
    let taints = list(v, "taints");
    if taints.is_empty() {
        return "None".into();
    }
    let mut text = taints
        .iter()
        .take(2)
        .map(|t| format!("{}:{}", val(t, "key"), val(t, "effect")))
        .collect::<Vec<_>>()
        .join(", ");
    if taints.len() > 2 {
        text.push_str(&format!(" +{} more", taints.len() - 2));
    }
    text
}

// The compact watcher has allocatable capacities, but only a separate node
// load report has observations. Do not equate missing samples with zero.
fn node_cells(v: &Value, k: Kind) -> Vec<String> {
    let labels = &v["labels"];
    let alloc = &v["allocatable"];
    let cpu = val(alloc, "cpu");
    let cpu = match cpu.strip_suffix('m') {
        Some(m) => m.parse::<f64>().unwrap_or_default(),
        None => cpu.parse::<f64>().unwrap_or_default() * 1000.,
    };
    let memory = val(alloc, "memory");
    let bytes = ["Ki", "Mi", "Gi", "Ti"]
        .iter()
        .enumerate()
        .find_map(|(i, suffix)| memory.strip_suffix(suffix).map(|s| (s, i + 1)))
        .unwrap_or((memory, 0));
    let bytes = bytes.0.parse::<f64>().unwrap_or_default() * 1024_f64.powi(bytes.1 as i32);
    let load = &v["load"];
    let percent = |key: &str, total: f64| match load[key].as_f64() {
        Some(used) if total.is_finite() && total > 0. => {
            format!("{}%", ((used / total) * 100.).round())
        }
        _ => "-".into(),
    };
    let pods = match (load["pods"].as_u64(), val(alloc, "pods").parse::<u64>()) {
        (Some(used), Ok(total)) if total > 0 => format!("{used}/{total}"),
        _ => "-".into(),
    };
    let version = match val(v, "version") {
        "" => first(&v["nodeInfo"], &["kubeletVersion"]),
        version => version,
    };
    vec![
        status_text(v, k),
        node_roles(labels),
        first(
            labels,
            &[
                "karpenter.sh/nodepool",
                "karpenter.sh/provisioner-name",
                "eks.amazonaws.com/nodegroup",
                "kubernetes.azure.com/agentpool",
                "cloud.google.com/gke-nodepool",
            ],
        )
        .into(),
        first(
            labels,
            &[
                "node.kubernetes.io/instance-type",
                "beta.kubernetes.io/instance-type",
            ],
        )
        .into(),
        capacity_type(labels),
        first(
            labels,
            &[
                "topology.kubernetes.io/zone",
                "failure-domain.beta.kubernetes.io/zone",
            ],
        )
        .into(),
        percent("cpuUsage", cpu),
        percent("cpuRequests", cpu),
        percent("memoryUsage", bytes),
        percent("memoryRequests", bytes),
        pods,
        taints(v),
        version.into(),
    ]
}

pub(super) fn cells(v: &Value, k: Kind) -> Vec<String> {
    let field = |key: &str| first(v, &[key]).to_owned();
    match k.1 {
        "endpoints" => vec![endpoints(v)],
        "endpointslices" => vec![field("addressType"), ports(v), endpoints(v)],
        "ingressclasses" => {
            let p = &v["parameters"];
            let params = match (val(p, "kind"), val(p, "name")) {
                ("", _) | (_, "") => "-".into(),
                (kind, name) => format!("{kind}/{name}"),
            };
            vec![field("controller"), params]
        }
        "gatewayclasses" => vec![
            first(v, &["controller", "controllerName"]).into(),
            flag(v, "Accepted"),
        ],
        "gateways" => {
            let addresses = list(v, "addresses")
                .iter()
                .filter_map(|a| a["value"].as_str().or_else(|| a.as_str()))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            vec![
                field("gatewayClassName"),
                if addresses.is_empty() {
                    "-".into()
                } else {
                    addresses.join(", ")
                },
                flag(v, "Programmed"),
            ]
        }
        "httproutes" | "grpcroutes" => vec![
            v["hostnames"]
                .as_array()
                .map(|names| {
                    names
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_else(|| "-".into()),
        ],
        "secrets" => vec![secret_type(v)],
        "serviceaccounts" => vec![num(v, "secretsCount").to_string()],
        "persistentvolumes" => {
            let modes = v["accessModes"]
                .as_array()
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|mode| match mode {
                            "ReadWriteOnce" => "RWO",
                            "ReadOnlyMany" => "ROX",
                            "ReadWriteMany" => "RWX",
                            "ReadWriteOncePod" => "RWOP",
                            other => other,
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_else(|| "-".into());
            vec![
                first(&v["capacity"], &["storage"]).into(),
                modes,
                field("persistentVolumeReclaimPolicy"),
                status_text(v, k),
                field("storageClassName"),
            ]
        }
        "rolebindings" | "clusterrolebindings" => {
            let r = &v["roleRef"];
            let role = match (val(r, "kind"), val(r, "name")) {
                (_, "") if r.is_null() => field("roleName"),
                (_, "") => "-".into(),
                ("", name) => name.to_owned(),
                (kind, name) => format!("{kind}/{name}"),
            };
            vec![role]
        }
        "nodes" => node_cells(v, k),
        _ if !schema(k).is_empty() => vec![status_text(v, k)],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn kind(name: &str) -> Kind {
        ALL.into_iter()
            .find(|k| k.1 == name)
            .expect("builtin sidebar kind")
    }

    #[test]
    fn sidebar_headers_and_sparse_rows_match() {
        let cases = [
            ("endpoints", "Endpoints"),
            ("endpointslices", "AddressType|Ports|Endpoints"),
            ("ingressclasses", "Controller|Parameters"),
            ("gatewayclasses", "Controller|Accepted"),
            ("gateways", "Class|Address|Programmed"),
            ("httproutes", "Hostnames"),
            ("grpcroutes", "Hostnames"),
            ("networkpolicies", "Status"),
            ("secrets", "Type"),
            ("serviceaccounts", "Secrets"),
            ("limitranges", "Status"),
            ("resourcequotas", "Status"),
            ("horizontalpodautoscalers", "Status"),
            (
                "persistentvolumes",
                "Capacity|Access Modes|Reclaim Policy|Status|Storage Class",
            ),
            ("storageclasses", "Status"),
            ("volumeattachments", "Status"),
            ("roles", ""),
            ("rolebindings", "Role"),
            ("clusterroles", ""),
            ("clusterrolebindings", "Role"),
            (
                "nodes",
                "Status|Roles|Nodepool|Instance Type|Capacity Type|Zone|CPU|CPU Req|Memory|Mem Req|Pods|Taints|Version",
            ),
            ("namespaces", "Status"),
            ("priorityclasses", "Status"),
        ];
        for (name, names) in cases {
            let k = kind(name);
            let labels = schema(k)
                .iter()
                .map(|(label, _)| *label)
                .collect::<Vec<_>>();
            assert_eq!(labels.join("|"), names, "{name}");
            assert_eq!(cells(&json!({}), k).len(), labels.len(), "{name}");
            assert!(schema(k).iter().all(|(_, width)| *width >= 40.));
        }
    }

    #[test]
    fn endpoint_subsets_and_slice_limits_differ() {
        let v = json!({"subsets":[
            {"addresses":[{"ip":"10.0.0.1"},{"ip":"10.0.0.2"}],"ports":[{"port":8080},{"port":8443}]},
            {"addresses":[{"ip":"10.0.0.3"}]}
        ]});
        assert_eq!(
            cells(&v, kind("endpoints")),
            ["10.0.0.1:8080, 10.0.0.2:8080, 10.0.0.3"]
        );
        let v = json!({"addressType":"IPv4","ports":[{"port":80,"protocol":"TCP"},{"port":53,"protocol":"UDP"}],
            "endpoints":[{"addresses":["10.0.0.1","10.0.0.2"]},{"addresses":["10.0.0.3","10.0.0.4"]}]});
        assert_eq!(
            cells(&v, kind("endpointslices")),
            ["IPv4", "80, 53/UDP", "10.0.0.1, 10.0.0.2, 10.0.0.3"]
        );
        assert_eq!(cells(&json!({}), kind("endpoints")), ["none"]);
    }

    #[test]
    fn classes_routes_and_conditions() {
        let v = json!({"controllerName":"test.example","gatewayClassName":"edge",
            "parameters":{"kind":"ConfigMap","name":"defaults"},
            "addresses":[{"value":"10.0.0.4"},"test.example"],
            "hostnames":["a.example","b.example"],
            "conditions":[{"type":"Programmed","status":"False"},{"type":"Accepted","status":"True"}]});
        assert_eq!(
            cells(&v, kind("ingressclasses")),
            ["-", "ConfigMap/defaults"]
        );
        assert_eq!(cells(&v, kind("gatewayclasses")), ["test.example", "True"]);
        assert_eq!(
            cells(&v, kind("gateways")),
            ["edge", "10.0.0.4, test.example", "False"]
        );
        for name in ["httproutes", "grpcroutes"] {
            assert_eq!(cells(&v, kind(name)), ["a.example, b.example"]);
        }
    }

    #[test]
    fn secret_projection_and_role_references() {
        let v = json!({"type":"kubernetes.io/tls", "data":{"private":"must not appear"},
            "annotations":{"example":"must not appear"},"secrets":[{"name":"must not appear"}],
            "roleRef":{"kind":"ClusterRole","name":"reader"}});
        assert_eq!(cells(&v, kind("secrets")), ["TLS"]);
        assert_eq!(cells(&v, kind("serviceaccounts")), ["0"]);
        assert_eq!(
            cells(&json!({"secretsCount":3}), kind("serviceaccounts")),
            ["3"]
        );
        for name in ["rolebindings", "clusterrolebindings"] {
            assert_eq!(cells(&v, kind(name)), ["ClusterRole/reader"]);
        }
    }

    #[test]
    fn volumes_and_generic_status() {
        let v = json!({"capacity":{"storage":"2Ti"},"accessModes":["ReadWriteOncePod","ReadOnlyMany"],
            "persistentVolumeReclaimPolicy":"Retain","phase":"Bound","storageClassName":"fast"});
        assert_eq!(
            cells(&v, kind("persistentvolumes")),
            ["2Ti", "RWOP,ROX", "Retain", "Bound", "fast"]
        );
        let hpa = kind("horizontalpodautoscalers");
        assert_eq!(
            cells(
                &json!({"conditions":[{"type":"ScalingActive","status":"True"}]}),
                hpa
            ),
            ["-"]
        );
        assert_eq!(
            cells(
                &json!({"conditions":[{"type":"Ready","status":"False"}]}),
                hpa
            ),
            ["Not Ready"]
        );
        assert_eq!(
            cells(&json!({"phase":"Active"}), kind("namespaces")),
            ["Active"]
        );
    }

    #[test]
    fn nodes_report_flags_provider_labels_and_load() {
        let v = json!({"conditions":[{"type":"DiskPressure","status":"True"},{"type":"Ready","status":"True"},
            {"type":"MemoryPressure","status":"False"}],"unschedulable":true,"deletionTimestamp":"2026-01-02T03:04:05Z",
            "labels":{"node-role.kubernetes.io/control-plane":"","node-role.kubernetes.io/worker":"",
                "karpenter.sh/nodepool":"fast","eks.amazonaws.com/nodegroup":"other",
                "eks.amazonaws.com/capacityType":"ON_DEMAND","node.kubernetes.io/instance-type":"large",
                "failure-domain.beta.kubernetes.io/zone":"lab-a"},
            "taints":[{"key":"a","effect":"NoSchedule"},{"key":"b","effect":"NoExecute"},{"key":"c","effect":"NoExecute"}],
            "nodeInfo":{"kubeletVersion":"v1.32.0"},"allocatable":{"cpu":"2000m","memory":"8Gi","pods":"100"},
            "load":{"cpuUsage":500,"cpuRequests":2500,"memoryUsage":4294967296u64,"memoryRequests":0,"pods":12}});
        assert_eq!(
            cells(&v, kind("nodes")),
            [
                "Ready (Cordoned, DiskPressure, Terminating)",
                "master,worker",
                "fast",
                "large",
                "on-demand",
                "lab-a",
                "25%",
                "125%",
                "50%",
                "0%",
                "12/100",
                "a:NoSchedule, b:NoExecute +1 more",
                "v1.32.0"
            ]
        );
        let sparse = cells(&json!({"allocatable":{"cpu":"4"}}), kind("nodes"));
        assert_eq!(&sparse[6..11], ["-", "-", "-", "-", "-"]);
        assert_eq!(
            capacity_type(&json!({"kubernetes.azure.com/scalesetpriority":"regular"})),
            "on-demand"
        );
        assert_eq!(
            capacity_type(&json!({"cloud.google.com/gke-spot":"true"})),
            "spot"
        );
    }
}
