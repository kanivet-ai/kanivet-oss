use super::*;
use crate::tests::{click, input, settle, setup};
use serde_json::json;

fn sample(page: Page) -> rune::Runtime<Workspace> {
    let mut rt = setup("pods");
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt.update(move |s, _| s.open_panel(page));
    settle(&mut rt);
    assert!(rt.state.panel.error.is_empty());
    rt
}

#[test]
fn dashboard_and_array_routes() {
    let mut rt = sample(FinOps);
    click(&mut rt, "report-row-0");
    assert!(rt.find("cost-workload-0-0").is_some());
    click(&mut rt, "cost-workload-0-0");
    assert!(rt.find("cost-pod-0-0-0").is_some());
    for key in ["pods", "workloads"] {
        click(&mut rt, &format!("report-{key}"));
        let f = &rt.state.panel;
        assert!(
            f.cost_request(false)
                .starts_with(&format!("finops/{key}?cluster="))
        );
        let data = &f.data["data"];
        assert!(data.is_array());
        assert_eq!(finops::entries(data, key).len(), 1);
        click(&mut rt, "report-row-0");
        assert!(rt.find("cost-open-0").is_some());
    }
    click(&mut rt, "report-nodes");
    click(&mut rt, "cost-instance-0");
    assert!(rt.find("cost-open-node-0").is_some());
    rt.update(|s, _| s.panel.data["data"]["summary"]["scope"] = json!("vcluster"));
    settle(&mut rt);
    assert!(rt.find("cost-node-0").is_some());
    assert!(rt.find("cost-open-node-0").is_none());
    click(&mut rt, "report-namespaces");
    click(&mut rt, "cost-help");
    assert!(rt.find("cost-help-sheet").is_some());
    click(&mut rt, "cost-help-close");
    assert!(rt.find("cost-help-sheet").is_none());
    click(&mut rt, "cost-filters");
    click(&mut rt, "cost-unset");
    assert!(rt.find("cost-empty").is_some());
    click(&mut rt, "cost-clear");
    assert!(rt.find("report-row-0").is_some());
}

#[test]
fn nested_usage_and_prices() {
    let mut c = State::default();
    let mut ns = json!({"namespace":"shop","monthlyCost":129.0,"topWorkloads":[
        {"name":"db","hasUsage":false,"cpuRequest":0.1},
        {"name":"web","hasUsage":true,"memoryRequest":24,"overallEfficiency":135.0,"pods":[{"podName":"front-f9"}]},
        {"name":"batch","cpuRequest":0,"memoryRequest":0}]});
    assert!(finops::accepts(&ns, "namespaces", "front-f9", &c));
    c.toggle("flags", "under".into());
    assert!(finops::accepts(&ns, "namespaces", "front-f9", &c));
    assert!(!finops::accepts(&ns, "namespaces", "db", &c));
    assert!(finops::accepts(&ns, "namespaces", "shop", &c));
    ns["topWorkloads"][1]["overallEfficiency"] = json!(100.);
    assert!(!finops::accepts(&ns, "namespaces", "shop", &c));
    c.reset();
    c.toggle("flags", "unset".into());
    assert!(finops::accepts(&ns, "namespaces", "batch", &c));
    c.bounds[1] = TextEdit::new("120");
    assert!(!finops::accepts(&ns, "namespaces", "", &c));
    let nodes = json!([
        {"instanceType":"z","cpuAllocatable":2000,"cpuRequested":1000,"memoryAllocatable":0,"monthlyCost":30,"allocatedMonthlyCost":15,"isSpot":true,"spotAtOnDemand":true},
        {"instanceType":"a","monthlyCost":24},
        {"instanceType":"z","priceMissing":true,"cpuAllocatable":4000,"cpuRequested":1000}
    ]);
    let groups = finops::by_instance(nodes.as_array().unwrap().iter().enumerate().collect());
    assert_eq!(groups.len(), 2);
    let g = &groups[0];
    assert_eq!(
        (g.name, g.cpu, g.memory, g.total, g.allocated, g.spot),
        ("z", 37.5, 0., 30., 15., 1)
    );
    assert!(g.missing && g.upper_bound);
    assert_eq!(finops::milli_cores(125.), "125m");
    assert_eq!(finops::milli_cores(2200.), "2.2 cores");
    assert_eq!(money(0.), "$0");
    assert_eq!(money(1299.), "$1,299");
    assert_eq!(money(-5.4), "−$5.40");
    assert_eq!(quantity("cpu", 0.125), "125m");
    assert_eq!(quantity("memory", 1.25 * GIB), "1.25Gi");
}

#[test]
fn sizing_compound_filters() {
    let rows = json!([
        {"name":"db","namespace":"prod-like-fixture","kind":"Deployment","riskScore":13,"monthlySavings":25.0,
        "vclusterNamespace":"orders","labels":{"owner":"commerce","app.kubernetes.io/instance":"orders"},
        "containers":[{"container":"primary","cpu":{"request":1.0,"recommended":0.1}},{"container":"mesh"}],"dismissed":[{"container":"mesh"}]},
        {"name":"api","namespace":"shop","kind":"Deployment","riskScore":24,"monthlySavings":5.0,"containers":[{"container":"api"}]},
        {"name":"silent","namespace":"shop","kind":"Job","riskScore":40,"dismissed":[{"reason":"reviewed"}]}
    ]);
    let rows = rows.as_array().unwrap();
    let mut c = State::default();
    assert_eq!(
        sizing::matching(rows, &c, "")
            .iter()
            .map(|(i, _)| *i)
            .collect::<Vec<_>>(),
        [1, 0]
    );
    c.sort = "savings";
    assert_eq!(sizing::matching(rows, &c, "")[0].0, 0);
    c.dismissed = true;
    assert_eq!(sizing::matching(rows, &c, "").len(), 3);
    c.toggle("namespace", "prod-like-fixture › orders".into());
    c.toggle("team", "commerce".into());
    c.toggle("kind", "Deployment".into());
    c.savings = 20;
    assert_eq!(sizing::matching(rows, &c, "primary").len(), 1);
    c.savings = 100;
    assert!(sizing::matching(rows, &c, "primary").is_empty());
}

#[test]
fn sizing_clicks_and_preserved_evidence() {
    let mut rt = sample(Rightsizing);
    assert_eq!(rt.state.panel.range, "14d");
    click(&mut rt, "sizing-conservative");
    click(&mut rt, "sizing-28d");
    click(&mut rt, "cost-facet-team");
    click(&mut rt, "cost-choice-team-platform");
    click(&mut rt, "cost-facet-close");
    click(&mut rt, "sizing-all");
    assert_eq!(rt.state.panel.cost.selected.len(), 1);
    click(&mut rt, "report-row-0");
    assert!(rt.find("sizing-evidence").is_some());
    assert!(rt.find("evidence-chart-cpu").is_some());
    click(&mut rt, "evidence-cpu-up");
    let ev = rt.state.panel.cost.evidence.as_ref().unwrap();
    assert!(ev.candidate.unwrap()[0] > 0.25);
    click(&mut rt, "evidence-reset");
    assert!(
        rt.state
            .panel
            .cost
            .evidence
            .as_ref()
            .unwrap()
            .candidate
            .is_none()
    );
    click(&mut rt, "evidence-back");
    assert!(rt.state.panel.cost.has("team", "platform"));
    assert_eq!(rt.state.panel.cost.selected.len(), 1);
    assert_eq!(rt.state.panel.range, "28d");
    assert_eq!(rt.state.panel.metric, "conservative");
    input(&mut rt, "panel-filter", "never-matches");
    assert!(rt.find("sizing-empty").is_some());
    click(&mut rt, "cost-clear");
    assert!(rt.find("report-row-0").is_some());
}
#[test]
fn evidence_scope_and_late_reply() {
    let mut rt = sample(Rightsizing);
    rt.update(|s, _| {
        s.panel.data["data"]["workloads"][0]["vclusterNamespace"] = json!("inside");
        let initial = s.panel.data.clone();
        s.cost_evidence(0);
        let path = s.panel.cost_request(false);
        for part in [
            "rightsizing/workload?cluster=",
            "&window=14d",
            "&profile=balanced",
            "&namespace=shop",
            "&vclusterNamespace=inside",
            "&kind=Deployment",
            "&name=checkout",
        ] {
            assert!(path.contains(part), "{path}");
        }
        let old = s.panel.cost.evidence.as_ref().unwrap().data.clone();
        let mut wrong = old.clone();
        wrong["workload"]["vclusterNamespace"] = json!("another");
        s.panel.cost_result(Ok(json!({"data":wrong})));
        assert!(!s.panel.error.is_empty());
        assert_eq!(s.panel.cost.evidence.as_ref().unwrap().data, old);
        s.panel.pending = Some((11, actions::Stage::Read));
        s.panel_close();
        s.panel_response(11, Ok(json!({"data":old})));
        assert_eq!(s.panel.data, initial);
        assert!(s.panel.cost.evidence.is_none() && s.panel.error.is_empty());
    })
}
#[test]
fn estimate_and_gaps() {
    let c = json!({"cpu":{"request":1.0},"memory":{"request":GIB,"peak":GIB},"cpuMonthly":20.,"memMonthly":4.});
    let dist = json!({"q":[0,0.5,0.75,1],"cpu":[0,0.25,null,0.75],"dailyMemPeaks":[GIB,0.5*GIB]});
    let (above, margin, days, delta) = evidence::evaluate(&c, &dist, [0.5, GIB / 2.]);
    assert_eq!((above, margin, days, delta), (0.25, -0.5, 1, 12.));
    assert_eq!(
        evidence::buckets(&[json!(1), Value::Null, json!(0)]),
        [Some(1.), None, Some(0.)]
    );
    assert_eq!(
        evidence::exceedance([(0., 1.), (1., 2.)].into_iter(), 2.),
        0.
    );
}
#[test]
fn loading_and_history_states() {
    let mut rt = sample(Rightsizing);
    rt.update(|s, _| {
        s.panel.data = Value::Null;
        s.panel.pending = Some((42, actions::Stage::Read));
    });
    settle(&mut rt);
    assert!(rt.find("cost-loading").is_some());
    rt.update(|s, _| {
        s.panel_response(
            42,
            Ok(json!({"data":{"status":"computing","progress":{"done":1,"total":4}}})),
        )
    });
    settle(&mut rt);
    assert!(rt.find("sizing-progress").is_some());
    rt.update(|s, _| {
        s.panel
            .cost_result(Ok(json!({"data":{"status":"no-history-source"}})))
    });
    settle(&mut rt);
    assert!(rt.find("sizing-unavailable").is_some());
    assert!(rt.find("sizing-settings").is_some());
    click(&mut rt, "cost-help");
    assert!(rt.find("cost-help-sheet").is_some());
}

#[test]
fn breakdown_and_trend_require_cost_data() {
    let mut rt = sample(FinOps);
    click(&mut rt, "report-pods");
    click(&mut rt, "report-row-0");
    assert!(rt.find("cost-breakdown-0").is_some());
    assert!(rt.find("cost-sparkline-0").is_none());
    rt.update(|s, _| s.panel.data["data"][0]["datapoints"] = json!([30., 20., 45.]));
    settle(&mut rt);
    assert!(rt.find("cost-sparkline-0").is_some());
    rt.update(|s, _| s.panel.data["data"][0]["datapoints"] = json!([null, 45.]));
    settle(&mut rt);
    assert!(rt.find("cost-sparkline-0").is_none());
    rt.update(|s, _| s.panel.data["data"][0]["priceMissing"] = json!(true));
    settle(&mut rt);
    assert!(rt.find("cost-breakdown-0").is_none());
}
