// Inputs shared with the pinned React components. No captured pixels enter the client.
use super::*;
use engine::Update;
use serde_json::{Value, json};
use std::sync::LazyLock;
pub static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../parity/fixture.json")).unwrap());
static NOW: LazyLock<i64> = LazyLock::new(|| inventory::timestamp(DATA["now"].as_str().unwrap()));
pub fn clock(s: &Workspace) -> i64 {
    if s.demo {
        *NOW
    } else {
        time::OffsetDateTime::now_utc().unix_timestamp()
    }
}
pub fn relative_age(s: &Workspace, created: i64) -> String {
    if s.demo {
        inventory::age_at(created, *NOW)
    } else {
        inventory::age(created)
    }
}
pub fn open(s: &mut Workspace, view: &str, dark: bool) {
    *s = Workspace::default();
    s.desk.tail_lines = 1000;
    s.dark = Some(dark);
    s.demo = true;
    let mut contexts: Vec<String> = serde_json::from_value(DATA["clusters"].clone()).unwrap();
    contexts.sort();
    s.desk.receive(Update::Ready(contexts));
    if view == "members" {
        let data = &DATA["members"];
        s.manager.groups = data["groups"].as_array().unwrap().clone();
        s.manager.assigned = data["assignments"].clone();
        s.manager.aliases = data["aliases"].clone();
        s.manager.kubeconfigs = serde_json::from_value(data["kubeconfigs"].clone()).unwrap();
        s.manager
            .initial_disabled(serde_json::from_value(data["disabled"].clone()).unwrap());
        s.managed(manager::Task::Statuses, Ok(data.clone()));
        return;
    }
    if view == "picker" {
        return;
    }
    s.choose("demo-west");
    if matches!(view, "split" | "stack") {
        s.split(0, view == "stack");
        return;
    }
    if matches!(view, "offline" | "dropped" | "stale" | "syncing") {
        let id = s.desk.watch_id;
        match view {
            "offline" => s.receive(vec![Update::Reset("Local service exited".into())]),
            "dropped" => s.receive(vec![Update::Stream(
                id,
                Err("Disconnected · retrying".into()),
            )]),
            _ => {
                let inv = &mut s.desk.inventory;
                let now = std::time::Instant::now();
                inv.stale("Watch failed.");
                inv.last_sync = Some(now - Duration::from_secs(305));
                if view == "syncing" {
                    inv.sync_started = Some(now - Duration::from_secs(2));
                }
            }
        }
        return;
    }
    if view == "pods" {
        return;
    }
    s.select("shop/checkout-api-756bc8fc45-qw6vz");
    if view == "logs" {
        s.show_logs()
    }
}
pub fn populate(s: &mut Workspace) {
    populate_list(&mut s.desk)
}
pub fn count(name: &str) -> Option<u64> {
    if name == "pods" {
        Some(DATA["pods"].as_array()?.len() as u64)
    } else {
        DATA["counts"][name].as_u64()
    }
}
pub fn populate_list(d: &mut Desk) {
    d.namespaces = serde_json::from_value(DATA["namespaces"].clone()).unwrap();
    let t = d.current();
    let mut rows = Vec::new();
    let now = *NOW;
    let mut ages = Vec::new();
    for (i, p) in DATA["pods"].as_array().unwrap().iter().enumerate() {
        if t.kind.namespaced() && !t.ns.is_empty() && p[1] != t.ns {
            continue;
        }
        let name = p[0].as_str().unwrap();
        let name = if t.kind == POD {
            name.to_owned()
        } else {
            if i >= count(t.kind.1).unwrap_or_default() as usize {
                continue;
            }
            format!("{}-{i}", name.split('-').next().unwrap())
        };
        let ns = t.kind.namespace(p[1].as_str().unwrap());
        let key = format!("{ns}/{name}");
        ages.push((key, now - p[3].as_i64().unwrap()));
        let mut row = json!({"kind":t.kind.3,"name":name,"namespace":p[1],"uid":name,"resourceVersion":"10","nodeName":format!("worker-0{}",1+i%4),"containers":["api","proxy"],"phase":"Running","restarts":p[2],"containerStatuses":[{"name":"api","ready":i!=2},{"name":"proxy","ready":true}],"replicas":2,"readyReplicas":2,"desiredNumberScheduled":1,"numberReady":1,"type":"ClusterIP","clusterIP":format!("10.0.1.{}",i+1)});
        if i == 2 {
            row["containerStatuses"][0]["state"] = json!({"waiting":{"reason":"CrashLoopBackOff"}})
        }
        if t.kind != POD {
            let extra = match t.kind.1 {
                "services" => {
                    json!({"type":"ClusterIP","clusterIP":format!("10.0.1.{}",i+1),"ports":[{"port":80,"protocol":"TCP"}]})
                }
                "jobs" => {
                    json!({"completions":1,"succeeded":1,"completionTime":"2026-01-03T10:00:28Z","startTime":"2026-01-03T10:00:00Z"})
                }
                "cronjobs" => json!({"schedule":"*/5 * * * *","suspend":i==2,"active":[]}),
                "persistentvolumeclaims" => {
                    json!({"phase":"Bound","accessModes":["ReadWriteOnce"],"volumeName":format!("volume-{i}"),"capacity":{"storage":"8Gi"},"storageClassName":"standard"})
                }
                "ingresses" => {
                    json!({"ingressClassName":"nginx","rules":[{"host":format!("{name}.example.invalid")}],"tls":[]})
                }
                "configmaps" => json!({}),
                _ => {
                    json!({"replicas":2,"statusReplicas":2,"readyReplicas":2,"desiredNumberScheduled":1,"numberReady":1})
                }
            };
            row = json!({"kind":t.kind.3,"name":name,"namespace":p[1],"uid":name,"resourceVersion":"10"});
            row.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
        }
        if !t.kind.namespaced() {
            row.as_object_mut().unwrap().remove("namespace");
        }
        rows.push(row);
    }
    d.receive(Update::Stream(
        d.watch_id,
        Ok(json!({"type":"bulk_list","epoch":1,"items":rows})),
    ));
    d.receive(Update::Stream(
        d.watch_id,
        Ok(json!({"type":"sync_complete","epoch":1,"itemCount":rows.len()})),
    ));
    for (k, created) in ages {
        d.inventory.rows.get_mut(&k).unwrap().created = created;
    }
    d.arrange();
    detail(d);
    if d.pane == Pane::Logs {
        logs(d)
    }
}
pub fn detail(d: &mut Desk) {
    let Some(i) = d.item() else { return };
    let problem = i.status == "CrashLoopBackOff";
    let name = i.name.split('-').next().unwrap();
    let app = if name == "checkout" {
        "checkout-api"
    } else {
        name
    };
    let detail = json!({"apiVersion":"v1","kind":d.current().kind.3,"metadata":{"name":i.name,"uid":i.uid,"namespace":i.ns,"labels":{"app":app,"version":"2.8.0"}},"spec":{"containers":[{"name":"api","image":format!("shop/{name}:2.8.0")},{"name":"proxy","image":"shop/proxy:1.6.1"}],"nodeName":i.node,"serviceAccountName":name},"status":{"phase":"Running","podIP":"10.42.2.21","containerStatuses":[{"name":"api","restartCount":i.restarts,"state":if problem{json!({"waiting":{"reason":"CrashLoopBackOff"}})}else{json!({"running":{}})}},{"name":"proxy","restartCount":0,"state":{"running":{}}}]}});
    let detail = if d.current().kind == POD {
        detail
    } else {
        let mut v = json!({"apiVersion":d.current().kind.api_version(),"kind":d.current().kind.3,"metadata":detail["metadata"]});
        if d.current().kind.1 == "configmaps" {
            v["data"] = json!({"app.conf":"mode=demo"});
        }
        v
    };
    d.detail = Some(Ok(detail));
    d.events = Some(Ok(if problem {
        json!([{"type":"Warning","reason":"BackOff","count":7,"message":"Back-off restarting failed container api"}])
    } else {
        json!([])
    }));
}
pub fn logs(d: &mut Desk) {
    let Some(i) = d.item() else { return };
    let lines=DATA["lines"].as_array().unwrap().iter().enumerate().map(|(n,v)|
        json!({"timestamp":format!("13:31:{:02}",10+n),"data":v,"podName":i.name,"container":d.tail.container})).collect::<Vec<_>>();
    d.tail.receive(Ok(json!({"type":"logs","payload":{"key":format!("tail-{}",d.tail.id),"type":"batch","lines":lines,"sequence":1}})));
}

// Both benchmark clients extend the same 13 pods and repeat the same eight
// messages. Only an explicit offline scene uses these larger fixtures.
pub fn stress(s: &mut Workspace) {
    open(s, "logs", true);
    let sample = s.desk.inventory.rows.get("shop/redis-0").unwrap().clone();
    for i in 13..10_000 {
        let name = format!("worker-{i:05}");
        let mut row = inventory::Item::from(
            &json!({"kind":"Pod","name":name,"namespace":"shop","uid":name,"phase":"Running","containers":["api","proxy"],"containerStatuses":[{"ready":true,"name":"api"},{"ready":true,"name":"proxy"}],"nodeName":format!("worker-0{}",1+i%4),"restarts":0}),
            POD,
        );
        row.created = sample.created;
        s.desk.inventory.rows.insert(row.key.clone(), row);
    }
    s.desk.arrange();
    let t = &mut s.log_mut().tail;
    let entries: Vec<_> = (0..8)
        .map(|i| kanivet_rune::Event {
            stamp: format!("13:31:{:02}", 10 + i),
            pod: "checkout-api-756bc8fc45-qw6vz".into(),
            container: "api".into(),
            data: DATA["lines"][i].as_str().unwrap().into(),
        })
        .collect();
    for _ in 1..6250 {
        t.feed.append(&entries)
    }
    assert_eq!(t.feed.log.line_count(), 50_000);
}

// Render the known synthetic fields only. Live manifests always come from Go.
pub fn demo_yaml(v: &Value) -> String {
    fn emit(out: &mut String, v: &Value, indent: usize) {
        let pad = " ".repeat(indent);
        let mut field = |key: &str, val: &Value| {
            out.push_str(&pad);
            out.push_str(key);
            if val.is_object() || val.is_array() {
                out.push('\n');
                emit(out, val, indent + 2);
            } else {
                out.push(' ');
                out.push_str(&val.to_string());
                out.push('\n');
            }
        };
        match v {
            Value::Object(map) => {
                for (key, value) in map {
                    field(&format!("{key}:"), value)
                }
            }
            Value::Array(values) => {
                for value in values {
                    field("-", value)
                }
            }
            _ => {}
        }
    }
    let mut out = String::new();
    emit(&mut out, v, 0);
    out
}
