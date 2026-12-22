use super::*;
use crate::tests::{click, input, settle, setup};
use serde_json::json;

fn sample(page: Page) -> rune::Runtime<Workspace> {
    let mut rt = setup("pods");
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt.update(move |s, _| s.open_panel(page));
    settle(&mut rt);
    rt
}

#[test]
fn expiry_groups_and_stable_order() {
    let rows = json!([
        {"status":"ok","daysLeft":91,"notAfter":"2027-06-05T00:00:00Z","id":"z","issuer":"Shared"},
        {"status":"expired","daysLeft":-1,"notAfter":"2026-03-05T00:00:00Z","id":"b","issuer":"Shared"},
        {"status":"invalid","id":"d","certManager":{"secretMissing":true}},
        {"status":"warning","daysLeft":18,"notAfter":"2027-01-05T00:00:00Z","id":"c","sans":["edge.example.test"]},
        {"status":"critical","daysLeft":0,"notAfter":"2026-12-22T00:00:00Z","id":"e","issuer":"Other"},
        {"status":"ok","daysLeft":90,"notAfter":"2027-06-04T00:00:00Z","id":"a","issuer":"Shared"}]);
    let rows = rows.as_array().unwrap();
    assert_eq!(
        rows.iter().map(certificate::bin).collect::<Vec<_>>(),
        [Some(14), Some(0), None, Some(3), Some(1), Some(13)]
    );
    let mut f = Panel::default();
    let sorted = |f: &Panel| {
        certificate::visible(rows, f)
            .iter()
            .map(|(i, _)| *i)
            .collect::<Vec<_>>()
    };
    assert_eq!(sorted(&f), [1, 4, 3, 5, 0, 2]);
    f.section = "issuer".into();
    assert_eq!(sorted(&f), [1, 5, 0, 4, 3, 2]);
    f.filter = TextEdit::new("EdGe");
    assert_eq!(sorted(&f), [3]);
    f.reports.status = "critical";
    assert!(sorted(&f).is_empty());
}
#[test]
fn certificate_filters_and_details() {
    let mut rt = sample(Certificates);
    click(&mut rt, "cert-bin-3");
    assert!(rt.find("certificate-card-0").is_some());
    click(&mut rt, "certificate-close");
    assert!(rt.find("certificate-card-0").is_none());
    click(&mut rt, "cert-issuer");
    click(&mut rt, "cert-source-webhook");
    assert!(rt.find("cert-empty").is_some());
    click(&mut rt, "cert-clear");
    click(&mut rt, "cert-sort-expires");
    click(&mut rt, "cert-sort-expires");
    assert!(rt.state.panel.reports.descending);
    click(&mut rt, "report-row-0");
    assert!(rt.find("certificate-card-0").is_some());
    assert_eq!(rt.state.panel.second.text, "shop/checkout-tls");
}

#[test]
fn catalog_and_resource_scope() {
    let catalog = json!({"apis":[{"kind":"Deployment","group":"apps","version":"v1beta1","replacement":"apps/v1"}]});
    let key = "kubectl.kubernetes.io/last-applied-configuration";
    let mut deployment =
        json!({"kind":"Deployment","apiVersion":"apps/v1","metadata":{"annotations":{}}});
    deployment["metadata"]["annotations"][key] = json!("{\"apiVersion\":\"apps/v1beta1\"}");
    assert!(report_links::deprecated(&catalog, &deployment).unwrap().1);
    deployment["apiVersion"] = json!("apps/v1beta1");
    assert!(!report_links::deprecated(&catalog, &deployment).unwrap().1);
    deployment["apiVersion"] = json!("apps/v1");
    deployment["metadata"]["annotations"][key] = json!("invalid");
    assert!(report_links::deprecated(&catalog, &deployment).is_none());
    let mut secret = json!({"kind":"Secret","apiVersion":"v1","metadata":{"namespace":"shop","name":"orders","uid":"one"},"type":"Opaque"});
    assert!(Scope::from_resource("demo-west", &secret).is_none());
    secret["type"] = json!("kubernetes.io/tls");
    let old = Scope::from_resource("demo-west", &secret).unwrap();
    assert!(old.path().contains("resourceNamespace=shop&name=orders"));
    secret["metadata"]["uid"] = json!("two");
    assert_ne!(Scope::from_resource("demo-west", &secret), Some(old));
    let mut s = Workspace::default();
    s.demo = true;
    s.poll_report_links();
    assert_eq!(s.operation_id, 0);
}
#[test]
fn upgrade_search_and_recovery() {
    let mut rt = sample(Upgrade);
    click(&mut rt, "target-1.34");
    assert_eq!(rt.state.panel.data["targetVersion"], "1.34");
    click(&mut rt, "upgrade-blocker");
    input(&mut rt, "panel-filter", "SHOP/check");
    click(&mut rt, "report-row-0");
    assert!(rt.find("upgrade-resource-0").is_some());
    assert!(rt.find("upgrade-migrate").is_some());
    click(&mut rt, "upgrade-warning");
    assert!(rt.find("upgrade-empty").is_some());
    rt.update(|s, _| {
        s.panel.pending = Some((44, actions::Stage::Read));
        s.panel_response(44, Err("Offline".into()));
    });
    settle(&mut rt);
    assert_eq!(rt.state.panel.data["targetVersion"], "1.34");
    assert_eq!(rt.state.panel.error, "Offline");
    click(&mut rt, "upgrade-recheck");
    assert!(rt.state.panel.error.is_empty());
    assert!(certificate::bin(&Value::Null).is_none());
}

#[test]
fn scoped_history_and_inline_cards() {
    let v = json!({"kind":"Deployment","metadata":{"uid":"u","name":"web","namespace":"shop"}});
    let Some(scope) = Scope::from_resource("demo-west", &v) else {
        panic!("missing scope")
    };
    let d = json!({"workloads":[
        {"kind":"Deployment","name":"web","namespace":"host","vclusterNamespace":"shop"},
        {"kind":"Deployment","name":"web","namespace":"shop","vclusterNamespace":"inner"},
        {"kind":"Deployment","name":"web","namespace":"shop"}
    ]});
    assert_eq!(scope.row(&d), Some(&d["workloads"][2]));
    let mut rt = sample(Settings);
    rt.update(|s, _| {
        s.panel.reports.version = Some(Ok(
            json!({"currentVersion":"1.31","targetVersion":"1.32","summary":{"verdict":"ready"}}),
        ));
    });
    settle(&mut rt);
    click(&mut rt, "settings-upgrade");
    assert_eq!(rt.state.panel.page, Upgrade);
    assert!(rt.find("upgrade-recheck").is_some());
}
