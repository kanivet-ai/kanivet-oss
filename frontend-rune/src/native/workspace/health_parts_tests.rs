use super::*;
use crate::tests::{click, input, settle, setup};
const POD: &str = "checkout-api-756bc8fc45-qw6vz";

fn sample() -> rune::Runtime<Workspace> {
    let mut rt = setup("pods");
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt.update(|s,_|{
        s.open_panel(Issues);
        let target=json!({"name":POD,"kind":"Pod","namespace":"shop"});
        s.panel.data=json!({"issues":[
            {"id":"group","severity":"warning","count":2,"title":"Pods unready","reason":"CrashLoopBackOff","message":"not for the model",
            "resource":{"kind":"Service","name":"orders","namespace":"shop"},
            "affected":[target,{"name":"other","kind":"Pod","namespace":"shop"}],
            "members":[{"name":POD,"restarts":4,"containers":["api","proxy"],"readyPeer":{"name":"checkout-2","restarts":1}}]},
            {"id":"single","severity":"info","count":1,"title":"Probe timeout","resource":target}]});
    });
    settle(&mut rt);
    rt
}

#[test]
fn choose_compare_and_remember() {
    let mut rt = sample();
    click(&mut rt, "report-row-0");
    assert!(rt.find("issue-group-review-0").is_some());
    assert!(rt.find("issue-logs-0").is_none());
    click(&mut rt, "issue-affected-0");
    click(&mut rt, "issue-affected-0-0");
    click(&mut rt, "issue-restarts-0");
    assert!(rt.find("issue-peer-0").is_some());
    click(&mut rt, "issue-container-0");
    click(&mut rt, "issue-container-0-1");
    assert!(rt.find("issue-fix-0").is_none());
    click(&mut rt, "investigate-0-1");
    let case = rt.state.health.active().unwrap();
    assert_eq!(case.target["name"], POD);
    assert_eq!(case.container, "proxy");
    assert_eq!(rt.state.operation_id, 0);
}

#[test]
fn references_and_drafts() {
    let mut rt = sample();
    click(&mut rt, "issue-ref-1");
    assert_eq!(rt.state.grid.inspection.active.as_ref().unwrap().name, POD);
    let mut rt = sample();
    click(&mut rt, "report-row-0");
    click(&mut rt, "issue-affected-0");
    click(&mut rt, "issue-affected-0-0");
    click(&mut rt, "issue-review-0");
    assert_eq!(rt.state.panel.page, Chat);
    assert!(rt.state.panel.first.text.contains("Unready container: api"));
    assert!(!rt.state.panel.first.text.contains("not for the model"));
    assert_eq!(rt.state.panel.name(), POD);
    let mut rt = sample();
    click(&mut rt, "report-row-1");
    click(&mut rt, "issue-fix-1");
    assert_eq!(rt.state.panel.page, Chat);
    assert!(rt.state.panel.fix_mode.is_some());
    assert_eq!(rt.state.operation_id, 0);
}

#[test]
fn logs_preserve_target_and_reject_stale_identity() {
    let mut rt = sample();
    click(&mut rt, "report-row-0");
    click(&mut rt, "issue-affected-0");
    click(&mut rt, "issue-affected-0-0");
    click(&mut rt, "issue-container-0");
    click(&mut rt, "issue-container-0-1");
    click(&mut rt, "issue-logs-0");
    assert_eq!(rt.state.grid.streams[0].key, format!("shop/{POD}"));
    assert_eq!(rt.state.log_desk().tail.container, "proxy");
    assert_eq!(rt.state.operation_id, 0);
    let mut rt = sample();
    click(&mut rt, "report-row-1");
    rt.update(|s,_|{
        s.health.cluster=s.panel.cluster.clone();
        let mut l=Link::core("Pod",POD,"shop");
        l.uid="old".into();
        s.panel.data["issues"][1]["resource"]["uid"]=json!("old");
        s.health.choice.logs=Some((23,l,String::new()));
        assert!(s.health_response(23,&Ok(json!({"apiVersion":"v1","kind":"Pod","metadata":{"name":POD,"namespace":"shop","uid":"new"}}))));
        assert!(s.grid.streams.is_empty());
        assert_eq!(s.panel.page,Issues);
        assert!(s.notice.as_ref().unwrap().contains("replaced"));
        assert!(valid_link(&json!({"kind":"Pod","name":"api","namespace":"shop","cluster":"demo-east"}),"demo-west").is_none());
    });
}

#[test]
fn score_ring_and_empty_recovery() {
    let mut rt = sample();
    input(&mut rt, "panel-filter", "never-matches");
    click(&mut rt, "issues-clear-filters");
    assert!(rt.find("issue-ref-1").is_some());
    click(&mut rt, "issues-audit");
    rt.update(|s, _| {
        s.panel.data = json!({"score":85,"resources":0,"categories":{"security":60},"findings":[]})
    });
    settle(&mut rt);
    assert!(rt.find("audit-score").is_some());
    assert!(rt.find("audit-category-security").is_some());
    assert!(rt.find("audit-empty").is_some());
    assert_eq!(rt.state.operation_id, 0);
}

#[test]
fn group_draft_peer_and_inspection() {
    let mut rt = sample();
    click(&mut rt, "report-row-0");
    click(&mut rt, "issue-group-review-0");
    assert_eq!(rt.state.panel.page, Chat);
    assert_eq!(rt.state.panel.name(), "orders");
    assert!(rt.state.panel.first.text.contains(POD));
    assert!(rt.state.panel.first.text.contains("Do not make changes."));
    assert!(!rt.state.panel.first.text.contains("not for the model"));
    for (button, target) in [("issue-target-0-1", POD), ("issue-peer-0", "checkout-2")] {
        let mut rt = sample();
        click(&mut rt, "report-row-0");
        click(&mut rt, "issue-affected-0");
        click(&mut rt, "issue-affected-0-0");
        click(&mut rt, "issue-restarts-0");
        click(&mut rt, button);
        let link = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(link.name, target);
        assert_eq!(link.namespace, "shop");
        assert!(rt.state.desk.tx.is_none());
    }
}
