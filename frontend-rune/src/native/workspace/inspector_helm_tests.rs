use super::*;
use crate::{
    engine::{Request, Response},
    tests::{click, settle, setup},
};
use serde_json::json;
use std::sync::mpsc::{Receiver, channel};
type Rt = rune::Runtime<Workspace>;
fn release() -> (Rt, Receiver<Request>) {
    let mut rt = setup("pods");
    rt.update(|s, _| s.open_panel(Helm));
    settle(&mut rt);
    let (tx, rx) = channel();
    rt.update(|s, _| {
        s.desk.tx = Some(tx.clone());
        s.demo = false;
    });
    click(&mut rt, "report-row-0");
    (rt, rx)
}
fn request(rx: &Receiver<Request>, section: &str, all: bool) -> u64 {
    let Request::Operation(id, path, None) = rx.try_recv().unwrap() else {
        panic!("only Helm GETs allowed")
    };
    assert_eq!(
        path,
        format!("helm/releases/shop/checkout/{section}?cluster=demo%2Dwest&limit=10&all={all}")
    );
    id
}
fn answer(rt: &mut Rt, id: u64, res: Response) {
    rt.update(|s, _| s.panel_response(id, res.clone()));
    settle(rt)
}
fn visible(rt: &Rt, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some(label))
}

#[test]
fn release_history_values_and_manifest_loading() {
    let (mut rt, rx) = release();
    for n in 0..3 {
        assert!(rt.find(&format!("helm-history-skeleton-{n}")).is_some())
    }
    assert!(visible(&rt, "Release History") && visible(&rt, "shop-chart"));
    let history = request(&rx, "history", false);
    answer(
        &mut rt,
        history,
        Ok(json!({"entries":[{"revision":2,"chart":"shop-chart","status":"deployed"}]})),
    );
    assert!(rt.find("helm-history-skeleton").is_none() && visible(&rt, "Current"));
    click(&mut rt, "report-values");
    for n in 0..6 {
        assert!(rt.find(&format!("helm-code-skeleton-{n}")).is_some())
    }
    assert!(rt.find("helm-copy").is_none());
    answer(
        &mut rt,
        request(&rx, "values", false),
        Ok(json!({"replicas":2})),
    );
    assert!(rt.find("helm-code-skeleton").is_none() && visible(&rt, "values.yaml"));
    click(&mut rt, "helm-computed");
    assert!(rt.find("helm-code-skeleton").is_none() && visible(&rt, "values.yaml"));
    answer(
        &mut rt,
        request(&rx, "values", true),
        Ok(json!({"replicas":3})),
    );
    click(&mut rt, "report-manifest");
    assert!(rt.find("helm-code-skeleton").is_some());
    answer(
        &mut rt,
        request(&rx, "manifest", true),
        Ok(json!({"manifest":"kind: Service"})),
    );
    assert!(
        rt.find("helm-code-skeleton").is_none()
            && visible(&rt, "manifest.yaml")
            && rx.try_recv().is_err()
    );
}

#[test]
fn release_empty_and_failed_reads() {
    let (mut rt, rx) = release();
    answer(
        &mut rt,
        request(&rx, "history", false),
        Ok(json!({"entries":[]})),
    );
    assert!(visible(&rt, "No history available"));
    click(&mut rt, "report-values");
    answer(&mut rt, request(&rx, "values", false), Ok(Value::Null));
    assert!(visible(&rt, "No values configured") && rt.find("helm-copy").is_none());
    click(&mut rt, "report-manifest");
    answer(
        &mut rt,
        request(&rx, "manifest", false),
        Ok(json!({"manifest":""})),
    );
    assert!(visible(&rt, "No manifest available"));
    click(&mut rt, "report-history");
    answer(
        &mut rt,
        request(&rx, "history", false),
        Err("History read failed".into()),
    );
    assert!(!visible(&rt, "No history available") && rt.find("helm-history-skeleton").is_none());
    assert!(rt.state.panel.error.contains("History read failed") && rx.try_recv().is_err());
}
