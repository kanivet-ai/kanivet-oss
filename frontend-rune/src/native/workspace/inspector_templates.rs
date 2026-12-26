//! Resolve template images from a verified live inspector identity. A workload
//! has no running Pod and cannot supply a running image digest.
use super::*;
use inventory::list;
use std::sync::Arc;

#[derive(Clone, PartialEq, Eq)]
pub struct Source {
    pub owner: Link,
    pub cluster: String,
    pub account: String,
    pub pull_names: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct TemplateImage {
    pub source: Arc<Source>,
    pub init: bool,
    pub container: String,
    pub reference: String,
}

impl Workspace {
    pub fn template_images(&self, kind: &str) -> Vec<TemplateImage> {
        if !matches!(
            kind,
            "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" | "Job" | "CronJob"
        ) || self.inspected().current().cluster != self.desk.current().cluster
        {
            return vec![];
        }
        let Some((data, _)) = self.detail_identity(kind) else {
            return vec![];
        };
        let m = &data["metadata"];
        let ns = val(m, "namespace");
        let Some(owner) = Link::owner(
            &json!({"apiVersion":data["apiVersion"],"kind":kind,"name":m["name"],"uid":m["uid"]}),
            ns,
        ) else {
            return vec![];
        };
        if ns.is_empty() {
            return vec![];
        }
        let spec = if kind == "CronJob" {
            &data["spec"]["jobTemplate"]["spec"]["template"]["spec"]
        } else {
            &data["spec"]["template"]["spec"]
        };
        let account = val(spec, "serviceAccountName");
        let pull_names: Vec<String> = list(spec, "imagePullSecrets")
            .iter()
            .map(|s| val(s, "name"))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        // pullSecrets uses comma separated DNS names. Reject malformed names
        // before joining, so one reference cannot smuggle a second entry.
        if (!account.is_empty() && !Link::dns(account))
            || pull_names.iter().any(|name| !Link::dns(name))
        {
            return vec![];
        }
        let source = Arc::new(Source {
            owner,
            cluster: self.desk.current().cluster.clone(),
            account: account.into(),
            pull_names,
        });
        let mut out = vec![];
        for (field, init) in [("initContainers", true), ("containers", false)] {
            for c in list(spec, field) {
                let container = val(c, "name");
                let reference = val(c, "image").trim();
                if reference.is_empty() || container.is_empty() {
                    continue;
                }
                out.push(TemplateImage {
                    source: source.clone(),
                    init,
                    container: container.into(),
                    reference: reference.into(),
                });
            }
        }
        out
    }
}
