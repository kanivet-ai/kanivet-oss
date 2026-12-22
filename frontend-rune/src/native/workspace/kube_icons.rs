//! Kanivet dd6e982 · components/icons/kube.tsx and utils/resourceIcons.tsx. See parity/NOTICE.md.
use super::*;
pub(super) static VERTICAL_POD_AUTOSCALER: Icon = Icon {
    name: "kanivet-kube-VerticalPodAutoscaler",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4.25L11.25 6.13L11.25 9.88L8 11.75L4.75 9.88L4.75 6.13Z" /><path d="M8 3.5V1.5M6.9 2.6 8 1.5l1.1 1.1M8 12.5v2M6.9 13.4 8 14.5l1.1-1.1" /></g>"#,
};
pub(super) static POD_DISRUPTION_BUDGET: Icon = Icon {
    name: "kanivet-kube-PodDisruptionBudget",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M2 8.75a6 6 0 0 1 12 0Z" /><path d="M8 2.75V1.75M8 8.75v3.5a1.5 1.5 0 0 0 3 0" /></g>"#,
};
pub(super) static MUTATING_WEBHOOK: Icon = Icon {
    name: "kanivet-kube-MutatingWebhook",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 5.5h11M11 3l2.5 2.5L11 8M13.5 10.5h-11M5 8l-2.5 2.5L5 13" /></g>"#,
};
pub(super) static VALIDATING_WEBHOOK: Icon = Icon {
    name: "kanivet-kube-ValidatingWebhook",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="2.5" width="11" height="11" rx="2.5" /><path d="M5.25 8.25l2 2 3.5-4.25" /></g>"#,
};
pub(super) static CERTIFICATE: Icon = Icon {
    name: "kanivet-kube-Certificate",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="6" r="4.25" /><path d="M5.5 9.9 4.25 14.25 8 12.5l3.75 1.75L10.5 9.9" /></g>"#,
};
pub(super) static ISSUER: Icon = Icon {
    name: "kanivet-kube-Issuer",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="6.5" y="1.75" width="3" height="3" rx="1.5" /><path d="M8 4.75V7M2.5 11V9a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v2ZM4.5 13.75h7" /></g>"#,
};
pub(super) static CLUSTER_ISSUER: Icon = Icon {
    name: "kanivet-kube-ClusterIssuer",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="5.75" y="2.25" width="3" height="3" rx="1.5" /><path d="M7.25 5.25V7.5M2.5 11.5V9.5a2 2 0 0 1 2-2h5.5a2 2 0 0 1 2 2v2ZM4 14.25h6.5" /><circle cx="13.25" cy="2.75" r="1.75" /></g>"#,
};
pub(super) static RBAC: Icon = Icon {
    name: "kanivet-kube-Rbac",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M5 7V5a3 3 0 0 1 6 0v2" /><rect x="3" y="7" width="10" height="7" rx="1.5" /><circle cx="8" cy="10.5" r="1" fill="currentColor" stroke="none" /></g>"#,
};
pub(super) static PACKAGE: Icon = Icon {
    name: "kanivet-kube-Package",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M8 1.75 14 4.75v6.5l-6 3-6-3v-6.5Z" /><path d="M2 4.75l6 3 6-3M8 7.75v6.5" /></g>"#,
};
pub(super) static FOLDER: Icon = Icon {
    name: "kanivet-kube-Folder",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M2 4.5A1 1 0 0 1 3 3.5h3.5L8 5h5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1Z" /></g>"#,
};
pub(super) static MONITOR: Icon = Icon {
    name: "kanivet-kube-Monitor",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M1.75 8.5h2.75l1.75-4 2.5 7.5 1.75-4.5 1 1h2.75" /></g>"#,
};
pub(super) static CPU: Icon = Icon {
    name: "kanivet-kube-Cpu",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="8" height="8" rx="1.25" /><rect x="6.5" y="6.5" width="3" height="3" rx="0.5" /><path d="M6.5 1.75V4M9.5 1.75V4M6.5 12v2.25M9.5 12v2.25M1.75 6.5H4M1.75 9.5H4M12 6.5h2.25M12 9.5h2.25" /></g>"#,
};
pub(super) static MEMORY: Icon = Icon {
    name: "kanivet-kube-Memory",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="1.75" y="4.5" width="12.5" height="6" rx="1" /><path d="M4.75 7h1.5M9.75 7h1.5M4 10.5v1.75M6.67 10.5v1.75M9.33 10.5v1.75M12 10.5v1.75" /></g>"#,
};
pub(super) static ARCHIVE: Icon = Icon {
    name: "kanivet-kube-Archive",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="2.75" width="12" height="3" rx="1" /><path d="M3 5.75v6.5a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-6.5M6.5 9h3" /></g>"#,
};
pub(super) static PIPELINE: Icon = Icon {
    name: "kanivet-kube-Pipeline",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="1.5" y="5.5" width="4" height="5" rx="1" /><rect x="10.5" y="5.5" width="4" height="5" rx="1" /><path d="M5.5 8h4.5M8.5 6.5 10 8l-1.5 1.5" /></g>"#,
};
pub(super) static PERSON: Icon = Icon {
    name: "kanivet-kube-Person",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="5.25" r="2.5" /><path d="M2.75 14a5.25 5.25 0 0 1 10.5 0" /></g>"#,
};
pub(super) static CLOCK: Icon = Icon {
    name: "kanivet-kube-Clock",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="5.75" /><path d="M8 4.75V8l2.25 1.5" /></g>"#,
};
pub(super) static VIRTUAL_CLUSTER: Icon = Icon {
    name: "kanivet-virtual",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M8 1.75L13.41 4.88L13.41 11.13L8 14.25L2.59 11.13L2.59 4.88Z"/><path d="M8 5L10.6 6.5L10.6 9.5L8 11L5.4 9.5L5.4 6.5Z"/></g>"#,
};
pub(super) static RESOURCE: Icon = Icon {
    name: "kanivet-kube-Resource",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M4 2.5h5.5L13 6v6.5a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1Z" /><path d="M9.5 2.5V6H13" /></g>"#,
};
pub(super) fn registered(name: &str) -> Option<&'static Icon> {
    Some(match name.to_ascii_lowercase().as_str() {
        "verticalpodautoscaler" | "verticalpodautoscalers" | "vpa" | "vpas" => {
            &VERTICAL_POD_AUTOSCALER
        }
        "pdb" | "pdbs" | "poddisruptionbudget" | "poddisruptionbudgets" => &POD_DISRUPTION_BUDGET,
        "envoyfilter"
        | "envoyfilters"
        | "middleware"
        | "middlewares"
        | "mutatingwebhookconfiguration"
        | "mutatingwebhookconfigurations" => &MUTATING_WEBHOOK,
        "challenge"
        | "challenges"
        | "clusterpolicyreport"
        | "clusterpolicyreports"
        | "policyreport"
        | "policyreports"
        | "validatingadmissionpolicies"
        | "validatingadmissionpolicy"
        | "validatingwebhookconfiguration"
        | "validatingwebhookconfigurations" => &VALIDATING_WEBHOOK,
        "certificate"
        | "certificaterequest"
        | "certificaterequests"
        | "certificates"
        | "certificatesigningrequest"
        | "certificatesigningrequests"
        | "clustertrustbundle"
        | "clustertrustbundles"
        | "managedcertificate"
        | "managedcertificates"
        | "tlsoption"
        | "tlsoptions"
        | "tlsstore"
        | "tlsstores" => &CERTIFICATE,
        "issuer" | "issuers" => &ISSUER,
        "clusterissuer" | "clusterissuers" => &CLUSTER_ISSUER,
        "clustersecretstore"
        | "clustersecretstores"
        | "rbac"
        | "rbacs"
        | "secretstore"
        | "secretstores" => &RBAC,
        "apiservice"
        | "apiservices"
        | "application"
        | "applications"
        | "applicationset"
        | "applicationsets"
        | "bucket"
        | "buckets"
        | "gitrepositories"
        | "gitrepository"
        | "imagepolicies"
        | "imagepolicy"
        | "imagerepositories"
        | "imagerepository"
        | "imagestream"
        | "imagestreams"
        | "imageupdateautomation"
        | "imageupdateautomations"
        | "ocirepositories"
        | "ocirepository"
        | "package"
        | "packages" => &PACKAGE,
        "appproject" | "appprojects" | "folder" | "folders" => &FOLDER,
        "alertmanager"
        | "alertmanagerconfig"
        | "alertmanagerconfigs"
        | "alertmanagers"
        | "analysisrun"
        | "analysisruns"
        | "analysistemplate"
        | "analysistemplates"
        | "componentstatus"
        | "componentstatuses"
        | "experiment"
        | "experiments"
        | "nodemetrics"
        | "podmetrics"
        | "podmonitor"
        | "podmonitors"
        | "probe"
        | "probes"
        | "prometheus"
        | "prometheusagent"
        | "prometheusagents"
        | "prometheusrule"
        | "prometheusrules"
        | "scrapeconfig"
        | "scrapeconfigs"
        | "servicemonitor"
        | "servicemonitors"
        | "thanosruler"
        | "thanosrulers" => &MONITOR,
        "backup"
        | "backuprepositories"
        | "backuprepository"
        | "backups"
        | "backupstoragelocation"
        | "backupstoragelocations"
        | "restore"
        | "restores"
        | "volumesnapshot"
        | "volumesnapshotcontent"
        | "volumesnapshotcontents"
        | "volumesnapshotlocation"
        | "volumesnapshotlocations"
        | "volumesnapshots" => &ARCHIVE,
        "build"
        | "buildconfig"
        | "buildconfigs"
        | "builds"
        | "clustertask"
        | "clustertasks"
        | "clusterworkflowtemplate"
        | "clusterworkflowtemplates"
        | "pipeline"
        | "pipelinerun"
        | "pipelineruns"
        | "pipelines"
        | "task"
        | "taskrun"
        | "taskruns"
        | "tasks"
        | "workflow"
        | "workflows"
        | "workflowtemplate"
        | "workflowtemplates" => &PIPELINE,
        "ciliumidentities" | "ciliumidentity" | "group" | "groups" | "identities" | "identity"
        | "user" | "users" => &PERSON,
        "controllerrevision"
        | "controllerrevisions"
        | "lease"
        | "leases"
        | "order"
        | "orders"
        | "revision"
        | "revisions"
        | "schedule"
        | "schedules" => &CLOCK,
        "vcluster" | "vclusters" | "virtual clusters" => &VIRTUAL_CLUSTER,
        _ => return None,
    })
}

/// Keep explicit kind and API resource names ahead of inference. CRDs often have
/// irregular plurals, so prefer the kind supplied by discovery.
pub(super) fn catalog(kind: &str, plural: &str) -> &'static Icon {
    if let Some(icon) = registered(kind).or_else(|| picker::resource_icon(plural)) {
        return icon;
    }
    let lower = kind.to_ascii_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| lower.contains(part));
    match lower.as_str() {
        "pod" | "podtemplate" => &i::POD,
        "deployment" | "deploymentconfig" | "rollout" => &i::DEPLOY,
        "replicaset" | "replicationcontroller" => &i::REPLICA,
        "daemonset" => &i::DAEMON,
        "statefulset" => &i::STATEFUL,
        "job" => &i::JOB,
        "cronjob" | "cronworkflow" => &i::CRONJOB,
        "event" | "receiver" | "provider" | "alert" => &i::EVENTS,
        "customresourcedefinition" => &i::CUSTOM,
        "virtualcluster" => &VIRTUAL_CLUSTER,
        "validatingadmissionpolicybinding" => &i::ROW_ROLEBINDINGS,
        "podidentityassociation" => &i::ROW_SERVICEACCOUNTS,
        _ if lower.ends_with("class") => &i::ROW_STORAGECLASSES,
        _ if has(&["route"]) => &i::HTTP_ROUTE,
        _ if has(&["gateway"]) => &i::GATEWAY,
        _ if has(&["ingress"]) => &i::INGRESS,
        _ if has(&["policy", "constraint"]) => &i::NET_POLICY,
        _ if has(&["secret", "credential", "token", "password"]) => &i::ROW_SECRETS,
        _ if has(&["cert", "issuer", "trust", "tls"]) => &CERTIFICATE,
        _ if has(&[
            "monitor",
            "alert",
            "prometheus",
            "probe",
            "metric",
            "analysis",
            "telemetry",
            "trace",
            "log",
        ]) =>
        {
            &MONITOR
        }
        _ if has(&["backup", "restore", "snapshot", "archive"]) => &ARCHIVE,
        _ if has(&["schedule", "cron", "lease", "timer"]) => &CLOCK,
        _ if has(&["workflow", "pipeline", "task", "build"]) || lower.ends_with("run") => &PIPELINE,
        _ if has(&["scal"]) => &i::ROW_HORIZONTALPODAUTOSCALERS,
        _ if has(&["job"]) => &i::JOB,
        _ if has(&["node", "machine", "host", "instance"]) => &i::ROW_NODES,
        _ if has(&["volume", "storage", "disk", "bucket"]) => &i::ROW_PERSISTENTVOLUMES,
        _ if has(&["binding", "attachment", "grant", "association", "link"]) => {
            &i::ROW_ROLEBINDINGS
        }
        _ if has(&["role"]) => &i::ROW_ROLES,
        _ if has(&["account"]) => &i::ROW_SERVICEACCOUNTS,
        _ if has(&["user", "identity", "group", "member"]) => &PERSON,
        _ if has(&[
            "webhook",
            "mutat",
            "transform",
            "middleware",
            "filter",
            "patch",
        ]) =>
        {
            &MUTATING_WEBHOOK
        }
        _ if has(&["valid", "report", "review", "audit", "check"]) => &VALIDATING_WEBHOOK,
        _ if has(&[
            "config", "setting", "option", "param", "kustomiz", "profile",
        ]) =>
        {
            &i::CONFIG
        }
        _ if has(&[
            "template",
            "revision",
            "manifest",
            "blueprint",
            "definition",
        ]) =>
        {
            &RESOURCE
        }
        _ if has(&[
            "app",
            "package",
            "chart",
            "repositor",
            "image",
            "bundle",
            "release",
            "module",
        ]) =>
        {
            &PACKAGE
        }
        _ if has(&["namespace", "project", "tenant", "space", "environment"]) => &i::ROW_NAMESPACES,
        _ if has(&["service", "endpoint", "entry", "backend", "upstream"]) => &i::SVC,
        _ if has(&["deploy", "rollout"]) => &i::DEPLOY,
        _ if has(&["replica"]) => &i::REPLICA,
        _ if has(&["daemon"]) => &i::DAEMON,
        _ if has(&["stateful"]) => &i::STATEFUL,
        _ if has(&["pod", "container", "sidecar"]) => &i::POD,
        _ if has(&["event", "notification", "receiver", "provider", "hook"]) => &i::EVENTS,
        _ if has(&[
            "dns", "domain", "zone", "network", "cidr", "address", "subnet", "mesh",
        ]) =>
        {
            &i::CLUSTER
        }
        _ if has(&["quota", "limit", "budget", "claim", "capacity"]) => &i::ROW_RESOURCEQUOTAS,
        _ if has(&["priority", "flow"]) => &i::ROW_PRIORITYCLASSES,
        _ if has(&["cluster"]) => &i::CLUSTER,
        _ => &RESOURCE,
    }
}

/// Dashboard percentages are computed by the service before truncating the
/// displayed values to whole cores and GiB. Never divide the rounded values.
pub(super) fn capacity(data: &serde_json::Value, p: P) -> Option<El> {
    let mut group = row().center_y().w_full().gap(9.);
    let mut any = false;
    for (name, title, glyph) in [("cpu", "CPU", &CPU), ("memory", "Memory", &MEMORY)] {
        let v = &data["resourceCapacity"][name];
        let (Some(used), Some(total), Some(percent)) = (
            v["requested"].as_u64(),
            v["allocatable"].as_u64(),
            v["percentage"].as_f64(),
        ) else {
            continue;
        };
        let tone = if percent > 85. {
            p.red
        } else if percent > 75. {
            p.orange
        } else {
            p.blue
        };
        group = group.child(
            row()
                .w(0.)
                .grow(1.)
                .center_y()
                .gap(6.)
                .padding(10.)
                .fill(p.ctrl)
                .radius(9.)
                .child(pic(glyph, 15., tone).key(format!("capacity-{name}")))
                .child(label(title, 12., 600., p.fg))
                .child(
                    label(
                        format!("{used} / {total} {} reserved", val(v, "unit")),
                        12.,
                        400.,
                        p.sub,
                    )
                    .min_w(0.)
                    .grow(1.),
                )
                .child(label(format!("{percent:.1}%"), 12., 600., tone)),
        );
        any = true;
    }
    any.then_some(group)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actions::Page,
        tests::{click, settle, setup},
    };
    use serde_json::json;

    #[test]
    fn native_resources_match_registered_kinds_before_inference() {
        let mut rt = setup("pods");
        rt.update(|s, _| s.open_panel(Page::Catalog));
        for (kind, plural, glyph) in [
            ("VerticalPodAutoscaler", "vpa", &VERTICAL_POD_AUTOSCALER),
            ("PodDisruptionBudget", "pdb", &POD_DISRUPTION_BUDGET),
            (
                "MutatingWebhookConfiguration",
                "middlewares",
                &MUTATING_WEBHOOK,
            ),
            (
                "ValidatingWebhookConfiguration",
                "validatingadmissionpolicies",
                &VALIDATING_WEBHOOK,
            ),
            ("Certificate", "certificaterequests", &CERTIFICATE),
            ("Issuer", "issuers", &ISSUER),
            ("ClusterIssuer", "clusterissuers", &CLUSTER_ISSUER),
            ("SecretStore", "clustersecretstores", &RBAC),
            ("Application", "apiservices", &PACKAGE),
            ("AppProject", "appprojects", &FOLDER),
            ("ServiceMonitor", "analysistemplates", &MONITOR),
            ("VolumeSnapshot", "backups", &ARCHIVE),
            ("ClusterWorkflowTemplate", "taskruns", &PIPELINE),
            ("CiliumIdentity", "identities", &PERSON),
            ("ControllerRevision", "leases", &CLOCK),
            ("VCluster", "vclusters", &VIRTUAL_CLUSTER),
        ] {
            assert_eq!(catalog(kind, "").name, glyph.name);
            assert_eq!(picker::resource_icon(plural).unwrap().name, glyph.name);
            let name = match kind {
                "CiliumIdentity" => "ciliumidentities".into(),
                _ => kind.to_ascii_lowercase() + "s",
            };
            rt.update(|s, _| {
                s.panel.data = json!([{
                    "name": name, "kind": kind, "version": "v1", "verbs": ["list"]
                }]);
            });
            settle(&mut rt);
            assert!(
                rt.find(&format!("api-icon-core/v1-{name}")).is_some(),
                "unreachable icon for {kind}"
            );
            assert!(
                rt.find(&format!("api-core/v1-{name}")).is_some(),
                "unreachable row for {kind}"
            );
        }
        assert_eq!(
            catalog("ObjectSnapshotTracker", "objects").name,
            ARCHIVE.name
        );
        assert_eq!(
            catalog("VaultTokenPolicy", "custom").name,
            i::NET_POLICY.name
        );
        assert_eq!(catalog("CustomWidget", "widgets").name, RESOURCE.name);
        assert_eq!(catalog("Pod", "pods").name, i::POD.name);
        assert!(CLUSTER_ISSUER.body.contains(r#"cx="13.25""#));
        assert!(!ISSUER.body.contains(r#"cx="13.25""#));
    }

    #[test]
    fn discovery_row_keeps_api_target_after_icon_insertion() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.open_panel(Page::Catalog);
            s.panel.data = json!([{
                "name":"clusterissuers","kind":"ClusterIssuer","group":"cert-manager.io",
                "version":"v1","verbs":["list"]
            }]);
        });
        settle(&mut rt);
        assert!(
            rt.find("api-icon-cert-manager.io/v1-clusterissuers")
                .is_some()
        );
        click(&mut rt, "api-cert-manager.io/v1-clusterissuers");
        assert_eq!(rt.state.panel.target["kind"], "ClusterIssuer");
    }

    #[test]
    fn dashboard_capacity_only_renders_supplied_records() {
        let mut rt = setup("pods");
        rt.update(|s, _| s.open_panel(Page::Overview));
        settle(&mut rt);
        assert!(rt.find("capacity-memory").is_none());
        rt.update(|s, _| {
            s.panel.data["resourceCapacity"] = json!({
                "cpu":{"requested":0,"allocatable":0,"percentage":12.5,"unit":"cores"},
                "memory":{"requested":12,"allocatable":10,"percentage":120.0,"unit":"GiB"}
            });
        });
        settle(&mut rt);
        for key in ["capacity-cpu", "capacity-memory"] {
            assert!(rt.find(key).is_some());
        }
        for pct in ["12.5%", "120.0%"] {
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some(pct))
            );
        }
    }
}
