use super::super::inspector_resources::tests::{direct, get, hit, receiver, shown};
use super::*;
use crate::{
    engine::Request,
    inspection::history::supports_history,
    tests::{click, input, settle},
};
use serde_json::json;
use std::sync::mpsc::Receiver;

type Rt = rune::Runtime<Workspace>;
const PATH: &str = "changes/resource?cluster=demo%2Dwest&group=apps&version=v1&kind=Deployment&namespace=shop&name=example";
fn subject() -> Value {
    json!({"cluster":"demo-west","group":"apps","version":"v1","kind":"Deployment","namespace":"shop","name":"example"})
}
fn history() -> Value {
    let subject = subject();
    json!({"subject":subject,"sources":["replicaset","managedfields","event","creation"],"warnings":["Events incomplete"],"entries":[
        {"id":"current","subject":subject,"time":"2026-01-02T13:02:00Z","source":"replicaset","title":"Rollout 5","revision":"5","current":true,"categories":["image","rollout"],"actor":"controller","hasSnapshot":true,"snapshot":"image: v5\n","diff":[{"path":"image","old":"v3","new":"v5"}],
            "origin":{"kind":"ReplicaSet","group":"apps","version":"v1","namespace":"shop","name":"old"}},
        {"id":"helm:4","subject":subject,"time":"2026-01-02T12:00:00Z","title":"Helm 4","source":"helm","categories":["sync"],"hasSnapshot":true,"revision":"4","snapshot":"image: v4\n"},
        {"id":"edit","subject":subject,"time":"2026-01-02T11:50:00Z","title":"Edited labels","source":"managedfields","categories":["edit"],"fields":["metadata.labels"]},
        {"id":"old","subject":subject,"time":"2026-01-01T10:00:00Z","title":"Rollout 3","revision":"3","source":"replicaset","categories":["rollout"],"hasSnapshot":true,"snapshot":"image: v3\n"},
        {"id":"event","subject":subject,"time":"2026-01-01T09:00:00Z","title":"Health warning","warning":true,"source":"event","categories":["event"]},
        {"id":"new","subject":subject,"time":"2026-01-01T08:00:00Z","title":"First appearance","source":"creation","categories":["created"]}
    ]})
}
fn opening() -> (Rt, Receiver<Request>) {
    let mut rt = direct("deployments", json!({"metadata":{"generation":1}}));
    let rx = receiver(&mut rt);
    hit(&mut rt, "history");
    assert!(shown(&rt, "Reading history from the cluster…"));
    assert!(rt.state.panel.page == Page::Closed && rt.state.inspector_history_active());
    (rt, rx)
}
fn answer(rt: &mut Rt, id: u64, data: Value) {
    // Route synthetic replies directly to the inspector. The app-wide
    // batch loop would also enqueue unrelated sidebar and group refreshes.
    rt.update(|s, _| {
        assert!(s.inspection_response(id, &Ok(data.clone())));
        s.sync_inspection();
    });
    settle(rt);
}

#[test]
fn inspector_palette_visibility_and_overview() {
    for kind in [
        "",
        "Event",
        "events",
        "APIResourceDefinition",
        "CustomResourceDefinition",
    ] {
        assert!(!supports_history(kind));
    }
    let rt = direct("customresourcedefinitions", json!({}));
    assert!(rt.find("history").is_none() && rt.find("overview-mode").is_none());
    let mut rt = direct("pods", json!({}));
    hit(&mut rt, "metadata");
    assert!(!rt.state.section_open("metadata"));
    click(&mut rt, "find");
    input(&mut rt, "command-input", ">show resource history");
    click(&mut rt, "command-0");
    assert!(rt.state.commands.is_none() && rt.state.inspector_history_active());
    assert!(shown(&rt, "Reconciled") && shown(&rt, "Today") && rt.find("metadata").is_none());
    hit(&mut rt, "history-filter-revisions");
    assert!(shown(&rt, "Nothing of this kind in the history."));
    hit(&mut rt, "overview-mode");
    assert!(!rt.state.inspector_history_active() && !rt.state.section_open("metadata"));
    hit(&mut rt, "history");
    assert!(shown(&rt, "Reconciled"));
    hit(&mut rt, "history-ask-0");
    assert!(
        rt.state.panel.page == Page::Chat
            && rt.state.panel.first.text.contains("Updated by controller")
    );
    assert!(!rt.state.panel.first.text.contains("snapshot"));
}

#[test]
fn inspector_timeline_revision_baselines() {
    let (mut rt, rx) = opening();
    answer(&mut rt, get(&rx, PATH), history());
    assert!(shown(&rt, "Partial history: Events incomplete") && shown(&rt, "metadata.labels"));
    hit(&mut rt, "history-filter-edits");
    assert!(
        shown(&rt, "Edited labels") && shown(&rt, "First appearance") && !shown(&rt, "Rollout 5")
    );
    hit(&mut rt, "history-filter-events");
    assert!(
        shown(&rt, "Health warning")
            && !shown(&rt, "Edited labels")
            && rt.find("history-ask-4").is_none()
    );
    hit(&mut rt, "history-filter-revisions");
    assert!(shown(&rt, "Rollout 5") && !shown(&rt, "Health warning"));
    hit(&mut rt, "history-entry-0");
    let r = &rt.state.grid.inspection.reads.history.revision;
    assert_eq!((r.target, r.base), (Some(0), Some(3)));
    assert!(r.ready && !r.unified && rt.find("history-field-0").is_some());
    hit(&mut rt, "history-unified");
    assert!(rt.state.grid.inspection.reads.history.revision.unified);
    hit(&mut rt, "history-split");
    assert!(!rt.state.grid.inspection.reads.history.revision.unified);
    hit(&mut rt, "history-baseline");
    hit(&mut rt, "history-choose-1");
    assert_eq!(
        rt.state.grid.inspection.reads.history.revision.base,
        Some(1)
    );
    assert!(rt.find("history-field-0").is_none());
    hit(&mut rt, "history-baseline");
    hit(&mut rt, "history-none");
    assert_eq!(rt.state.grid.inspection.reads.history.revision.base, None);
    hit(&mut rt, "history-refresh");
    assert!(shown(&rt, "Refreshing…"));
    let mut newer = history();
    newer["entries"].as_array_mut().unwrap().swap(0, 1);
    answer(&mut rt, get(&rx, PATH), newer);
    let r = &rt.state.grid.inspection.reads.history.revision;
    assert_eq!((r.target, r.base), (Some(1), None));
    hit(&mut rt, "history-entry-1");
    assert!(rt.find("history-diff").is_none() && rx.try_recv().is_err());
}

#[test]
fn inspector_history_generation_and_late_reads() {
    let (mut rt, rx) = opening();
    let mut wrong = history();
    wrong["subject"]["cluster"] = json!("demo-east");
    answer(&mut rt, get(&rx, PATH), wrong);
    assert!(rt.find("history-retry").is_some() && !shown(&rt, "Rollout 5"));
    hit(&mut rt, "history-retry");
    answer(&mut rt, get(&rx, PATH), history());
    rt.update(|s, _| {
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["resourceVersion"] =
            json!("3");
        s.sync_inspection();
        assert!(rx.try_recv().is_err());
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["generation"] = json!(2);
        s.sync_inspection();
    });
    let old = get(&rx, PATH);
    rt.update(|s, _| {
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["generation"] = json!(3);
        s.sync_inspection();
        assert!(!s.inspection_response(old, &Err("stale".into())));
    });
    let next = get(&rx, PATH);
    hit(&mut rt, "overview-mode");
    rt.update(|s, _| assert!(!s.inspection_response(next, &Ok(history()))));
    hit(&mut rt, "history");
    let next = get(&rx, PATH);
    rt.update(|s, _| {
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["uid"] = json!("replaced");
        assert!(s.inspection_response(next, &Ok(history())));
        assert!(!s.inspector_history_active() && s.grid.inspection.reads.history.data.is_null());
    });
    assert!(rx.try_recv().is_err());
}

#[test]
fn inspector_snapshot_retry_and_stale_target() {
    let (mut rt, rx) = opening();
    let mut data = history();
    data["entries"][1]["snapshot"] = Value::Null;
    answer(&mut rt, get(&rx, PATH), data);
    let path = "changes/snapshot?cluster=demo%2Dwest&id=helm%3A4";
    hit(&mut rt, "history-entry-1");
    assert!(shown(&rt, "Loading revision…"));
    let old = get(&rx, path);
    hit(&mut rt, "history-entry-0");
    rt.update(|s, _| assert!(!s.inspection_response(old, &Err("late revision".into()))));
    hit(&mut rt, "history-entry-1");
    answer(
        &mut rt,
        get(&rx, path),
        json!({"id":"other","snapshot":"discard"}),
    );
    assert!(rt.find("history-revision-retry").is_some());
    hit(&mut rt, "history-revision-retry");
    answer(
        &mut rt,
        get(&rx, path),
        json!({"id":"helm:4","snapshot":"image: v4"}),
    );
    assert!(rt.state.grid.inspection.reads.history.revision.ready);
    assert!(
        !rt.state
            .grid
            .inspection
            .snapshot()
            .to_string()
            .contains("image: v4")
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn inspector_linked_origin_and_secret_projection() {
    let (mut rt, rx) = opening();
    answer(&mut rt, get(&rx, PATH), history());
    hit(&mut rt, "history-origin-0");
    let id = get(
        &rx,
        "cluster/resource/apps/v1/ReplicaSet/shop/old?cluster=demo%2Dwest&fresh=1",
    );
    answer(
        &mut rt,
        id,
        json!({"kind":"ReplicaSet","apiVersion":"apps/v1","metadata":{"name":"old","uid":"old-1","namespace":"shop"}}),
    );
    assert!(!rt.state.inspector_history_active() && rt.find("overview-mode").is_some());
    hit(&mut rt, "history");
    let mut subject = subject();
    subject["kind"] = json!("ReplicaSet");
    subject["name"] = json!("old");
    answer(
        &mut rt,
        get(
            &rx,
            "changes/resource?cluster=demo%2Dwest&group=apps&version=v1&kind=ReplicaSet&namespace=shop&name=old",
        ),
        json!({"subject":subject,"sources":[],"entries":[]}),
    );
    assert!(shown(
        &rt,
        "The cluster keeps no history for this resource."
    ));
    assert!(rx.try_recv().is_err());
    let mut rt = direct("secrets", json!({}));
    let rx = receiver(&mut rt);
    hit(&mut rt, "history");
    subject["name"] = json!("example");
    subject["kind"] = json!("Secret");
    subject["group"] = json!("");
    answer(
        &mut rt,
        get(
            &rx,
            "changes/resource?cluster=demo%2Dwest&group=&version=v1&kind=Secret&namespace=shop&name=example",
        ),
        json!({
            "subject":subject,"sources":["helm"],"entries":[{"subject":subject,"source":"helm","title":"Updated","id":"redacted-body","hasSnapshot":true,"snapshot":"redacted-body","diff":[{"old":"redacted-body"}],"categories":["secret"]}]
        }),
    );
    assert!(
        shown(&rt, "Updated"),
        "{}",
        rt.state.grid.inspection.reads.history.error
    );
    assert!(rt.find("history-entry-0").is_none());
    assert!(rt.find("history-ask-0").is_none());
    assert!(
        !rt.state
            .grid
            .inspection
            .reads
            .history
            .data
            .to_string()
            .contains("redacted-body")
            && rx.try_recv().is_err()
    );
}

#[test]
fn pod_forward_form_open_and_cancel() {
    let mut rt = direct(
        "pods",
        json!({"spec":{"containers":[{"name":"web","ports":[{"containerPort":8080}]}]}}),
    );
    let rx = receiver(&mut rt);
    hit(&mut rt, "inspect-group-ports");
    assert!(rt.find("open-forward").is_none());
    hit(&mut rt, "inspect-group-ports");
    hit(&mut rt, "open-forward");
    assert!(rt.state.panel.page == Page::Forward && rt.state.panel.first.text == "8080");
    input(&mut rt, "local-port", "19090");
    assert_eq!(rt.state.panel.second.text, "19090");
    click(&mut rt, "panel-close");
    assert!(rt.state.panel.page == Page::Closed && rx.try_recv().is_err());
}

#[test]
fn history_change_draft_uses_field_deltas_and_excludes_snapshot() {
    let mut rt = direct("deployments", json!({}));
    hit(&mut rt, "history");
    rt.update(|s, _| {
        let e = &mut s.grid.inspection.reads.history.data["entries"][0];
        e["diff"] = json!([{"path":"image","old":"previous","new":"next"}]);
        e["snapshot"] = json!("snapshot-must-not-be-included");
        s.history_draft(0);
    });
    let text = &rt.state.panel.first.text;
    assert!(
        text.contains("Deployment shop/example")
            && text.contains("changed image: previous -> next")
    );
    assert!(!text.contains("snapshot-must-not-be-included"));
    assert!(rt.state.panel.page == Page::Chat && rt.state.desk.tx.is_none());
}
