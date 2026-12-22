//! Text previews only. No shell, agent or Kubernetes transport.
use super::*;

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
fn unit(index: usize, n: f64) -> String {
    let (n, d, small, large) = if index == 0 {
        ((n * 1000.).round() as u64, 1000, "m", "")
    } else {
        ((n / MIB).round() as u64, 1024, "Mi", "Gi")
    };
    if n % d == 0 {
        format!("{}{large}", n / d)
    } else {
        format!("{n}{small}")
    }
}
fn requests(sheet: &Sheet, c: &Value) -> [f64; 2] {
    sheet.choices.get(val(c, "container")).copied().unwrap_or([
        number(&c["cpu"], "recommended"),
        number(&c["memory"], "recommended"),
    ])
}
fn paired(sheet: &Sheet, w: &Value, h: &Value) -> Option<String> {
    let resource = val(h, "resource");
    let i = match resource {
        "cpu" => 0,
        "memory" => 1,
        _ => return None,
    };
    let (mut now, mut next) = (0., 0.);
    for c in list(w, "containers") {
        let req = number(&c[resource], "request");
        if if h["pod"] == true {
            req > 0.
        } else {
            h["name"].is_string() && c["hpa"]["name"] == h["name"]
        } {
            now += req;
            next += requests(sheet, c)[i];
        }
    }
    let old = number(h, "targetUtilization");
    let new = if now > 0. && next > 0. && old > 0. {
        (old * now / next).round().max(1.)
    } else {
        number(h, "suggestedTarget")
    };
    (new>0.).then(||format!("# spec.metrics, the {resource} entry (now {old}%)\ntarget:\n  type: Utilization\n  averageUtilization: {new}"))
}
struct Preview {
    yaml: String,
    commands: Option<String>,
    prompt: String,
}
fn preview(sheet: &Sheet, w: &Value, cluster: &str) -> Option<Preview> {
    let (kind, name) = (val(w, "kind"), val(w, "name"));
    let ns = if val(w, "vclusterNamespace").is_empty() {
        val(w, "namespace")
    } else {
        val(w, "vclusterNamespace")
    };
    if !identifier(ns)
        || !identifier(name)
        || !kind.bytes().all(|b| b.is_ascii_alphanumeric())
        || kind.is_empty()
    {
        return None;
    }
    let prefix = format!("kubectl -n {ns}");
    let target = format!("{}/{name}", kind.to_ascii_lowercase());
    let mut commands = Vec::new();
    let mut annotations = BTreeMap::new();
    let mut yaml = if kind == "CronJob" {
        "spec:\n  jobTemplate:\n    spec:\n      template:".to_owned()
    } else {
        "spec:\n  template:".to_owned()
    };
    let indent = if kind == "CronJob" {
        "        "
    } else {
        "    "
    };
    let mut rows = Vec::new();
    let mut names = BTreeSet::new();
    let mut advisory = String::new();
    for c in list(w, "containers") {
        let id = val(c, "container");
        if !identifier(id) || !names.insert(id) {
            return None;
        }
        let [cpu, mem] = requests(sheet, c);
        if cpu <= 0. && mem <= 0. {
            continue;
        }
        let cpu_limit = number(&c["cpu"], "recommendedLimit");
        let cpu_limit = match val(&c["cpu"], "limitAction") {
            "raise" => cpu_limit.max(cpu),
            "keep" if cpu_limit > 0. => cpu_limit.max(cpu),
            _ => 0.,
        };
        let mem_limit = if c["memory"]["limitAction"] == "keep"
            && (mem - number(&c["memory"], "recommended")).abs() < 1.
        {
            number(&c["memory"], "recommendedLimit")
        } else {
            mem
        };
        let keys = match id {
            "istio-proxy" => Some([
                "sidecar.istio.io/proxyCPU",
                "sidecar.istio.io/proxyMemory",
                "sidecar.istio.io/proxyCPULimit",
                "sidecar.istio.io/proxyMemoryLimit",
            ]),
            "linkerd-proxy" => Some([
                "config.linkerd.io/proxy-cpu-request",
                "config.linkerd.io/proxy-memory-request",
                "config.linkerd.io/proxy-cpu-limit",
                "config.linkerd.io/proxy-memory-limit",
            ]),
            _ => None,
        };
        if c["vpa"].is_object() {
            advisory.push_str(&format!(
                "\nCheck the VerticalPodAutoscaler controlling {id} before changing its requests."
            ));
        }
        let mut lines = vec![format!("  - name: {id}"), "    resources:".to_string()];
        let mut cmd = format!("{prefix} set resources {target} -c {id}");
        for (idx, (section, values)) in
            [("requests", [cpu, mem]), ("limits", [cpu_limit, mem_limit])]
                .into_iter()
                .enumerate()
        {
            let mut pairs = Vec::new();
            for (i, n) in values.into_iter().enumerate().filter(|(_, n)| *n > 0.) {
                let field = ["cpu", "memory"][i];
                let value = unit(i, n);
                if matches!(value.as_str(), "0" | "0Gi") {
                    return None;
                }
                if let Some(keys) = keys {
                    annotations.insert(keys[2 * idx + i], value);
                    continue;
                }
                if pairs.is_empty() {
                    lines.push(format!("      {section}:"))
                }
                lines.push(format!("        {field}: {value}"));
                pairs.push(format!("{field}={value}"));
            }
            if !pairs.is_empty() {
                cmd.push_str(&format!(" \\\n  --{section}={}", pairs.join(",")));
            }
        }
        if keys.is_none() {
            commands.push(cmd);
            rows.extend(lines);
        }
    }
    if rows.is_empty() && annotations.is_empty() {
        return None;
    }
    if !annotations.is_empty() {
        yaml.push_str(&format!("\n{indent}metadata:\n{indent}  annotations:"));
        for (k, v) in &annotations {
            yaml.push_str(&format!("\n{indent}    {k}: \"{v}\""));
        }
        let patch =
            serde_json::json!({"spec":{"template":{"metadata":{"annotations":annotations}}}});
        commands.push(format!(
            "{prefix} patch {target} --type merge \\\n  -p '{patch}'"
        ));
    }
    if !rows.is_empty() {
        yaml.push_str(&format!("\n{indent}spec:\n{indent}  containers:"));
        for line in rows {
            yaml.push_str(&format!("\n{indent}  {line}"))
        }
    }
    let commands = matches!(
        kind,
        "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" | "Job" | "ReplicationController"
    )
    .then(|| commands.join("\n"));
    if !val(w, "vclusterNamespace").is_empty() {
        advisory.push_str("\nTarget the workload inside the virtual cluster.");
    }
    if w["hpa"].is_object() || list(w, "containers").iter().any(|c| c["hpa"].is_object()) {
        advisory.push_str("\nVerify the paired autoscaler target with these requests to preserve scaling behavior.");
    }
    let prompt = format!(
        "Update this repository for {kind} {name} in namespace {ns} on cluster {cluster}. Locate the source configuration, preserve other environments and unrelated settings, and ask before editing if the target is ambiguous. Follow the existing deployment conventions. Do not apply changes to the cluster.{advisory}\n\n{yaml}"
    );
    Some(Preview {
        yaml,
        commands,
        prompt,
    })
}
fn copy_block(key: &'static str, title: &'static str, value: String, p: P) -> El {
    let display = note(value.clone(), p.fg).key(format!("output-body-{key}"));
    block(p)
        .child(
            row()
                .w_full()
                .center_y()
                .child(label(title, 12., 550., p.fg))
                .child(space())
                .child(
                    button(&format!("output-copy-{key}"), "Copy", p)
                        .label(format!("Copy {title}"))
                        .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| {
                            tx.copy(value.clone())
                        }),
                ),
        )
        .child(display)
}
pub(super) fn render(f: &Panel, sheet: &Sheet, w: &Value, c: &Value, p: P) -> El {
    let Some(preview) = preview(sheet, w, &f.cluster) else {
        return note("No usable requests for this workload.", p.sub);
    };
    let active = match sheet.output {
        "kubectl" if preview.commands.is_some() => "kubectl",
        "yaml" => "yaml",
        _ => "ai",
    };
    let mut tabs = strip();
    for (id, name) in [
        ("ai", "AI prompt"),
        ("yaml", "Patch YAML"),
        ("kubectl", "kubectl"),
    ] {
        tabs = tabs.child(
            toggle(&format!("output-{id}"), name, active == id, p)
                .disabled(id == "kubectl" && preview.commands.is_none())
                .on_press(move |s: &mut Workspace| {
                    if let Some(x) = &mut s.panel.cost.evidence {
                        x.output = id
                    }
                }),
        );
    }
    let mut out = col().w_full().gap(7.).child(controls(tabs));
    let (title, body) = match active {
        "yaml" => ("Patch YAML", preview.yaml),
        "kubectl" => ("kubectl", preview.commands.unwrap_or_default()),
        _ => ("AI prompt", preview.prompt),
    };
    out = out.child(copy_block(active, title, body, p));
    let h = if w["hpa"].is_object() {
        &w["hpa"]
    } else {
        &c["hpa"]
    };
    if let Some(body) = paired(sheet, w, h) {
        out = out.child(copy_block("hpa", "HPA target", body, p));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn preview_tracks_requests_sidecars_and_hpa() {
        let mut sheet = Sheet::default();
        let mut w = json!({"name":"shop","kind":"Deployment","namespace":"host","vclusterNamespace":"orders","containers":[
        {"container":"api","cpu":{"request":0.5,"recommended":0.25,"limitAction":"raise","recommendedLimit":0.3},"memory":{"recommended":1073741824}},
        {"container":"istio-proxy","cpu":{"request":0.1,"recommended":0.05}}]});
        let h = json!({"resource":"cpu","pod":true,"targetUtilization":60});
        let view = preview(&sheet, &w, "fixture").unwrap();
        let cmd = view.commands.unwrap();
        assert!(
            cmd.contains("-n orders set resources deployment/shop -c api")
                && cmd.contains("--requests=cpu=250m,memory=1Gi")
        );
        assert!(
            cmd.contains("--limits=cpu=300m,memory=1Gi")
                && cmd.contains("patch deployment/shop")
                && !cmd.contains("-c istio")
        );
        assert!(
            view.yaml.contains("proxyCPU: \"50m\"") && view.prompt.contains("inside the virtual")
        );
        assert!(paired(&sheet, &w, &h).unwrap().ends_with("120"));
        sheet.choices.insert("api".into(), [0.55, 0.]);
        assert!(paired(&sheet, &w, &h).unwrap().ends_with("60"));
        w["kind"] = json!("CronJob");
        let view = preview(&sheet, &w, "fixture").unwrap();
        assert!(
            view.commands.is_none()
                && view.yaml.contains("jobTemplate:")
                && view.yaml.contains("cpu: 550m")
        );
        w["name"] = json!("a bad name");
        assert!(preview(&sheet, &w, "fixture").is_none());
    }
}
