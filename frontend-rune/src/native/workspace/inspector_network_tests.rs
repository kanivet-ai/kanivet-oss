use super::super::inspector_resources::tests::{direct, get, hit, receiver, shown};
use super::*;
use crate::{actions::network::Tab, tests::settle};
use serde_json::json;

type Rt = rune::Runtime<Workspace>;
fn subject(kind: &str, name: &str) -> Value {
    json!({"kind":kind,"name":name,"namespace":"shop"})
}
fn analysis(kind: &str) -> Value {
    json!({
        "subject":subject(kind,"example"),
        "warnings":["Partial visibility"],
        "services":[{"service":subject("Service","api"),"type":"ClusterIP","ports":[
            {"port":80,"protocol":"TCP","targetPort":"web","resolvedPort":8080,"name":"http","exposed":true,"readyEndpoints":1,"totalEndpoints":2,"detail":"One ready endpoint"}
        ]}],
        "ingress":{"isolated":true,"summary":"Ingress restricted","rules":[
            {"rule":{"index":2,"policy":subject("NetworkPolicy","allow")},"peers":["app","team"],"ports":["TCP/80"],"matches":1}
        ]},
        "egress":{"isolated":false,"rules":[],"summary":"No restrictions","externalCidrs":["192.0.2.0/24","198.51.100.0/24"]}
    })
}
fn policy(name: &str) -> Value {
    json!({"policy":subject("NetworkPolicy",name),"policyTypes":["Ingress","Egress"],
        "summary":["Both directions isolated"],"selector":"app=ui","selectedWorkloads":[],
        "ingress":[],"egress":[{"rule":{"index":1},"peers":["any"],"ports":["all"],"matches":-1}]})
}
fn answer(rt: &mut Rt, id: u64, data: Value) {
    rt.update(|s, _| assert!(s.inspection_response(id, &Ok(json!({"data":data})))));
    settle(rt);
}
const POLICY: &str = "network/policy?cluster=demo%2Dwest&namespace=shop&name=example";
fn read(kind: &str) -> String {
    format!("network/resource?cluster=demo%2Dwest&kind={kind}&namespace=shop&name=example")
}

#[test]
fn workload_ports_rules_and_linked_policy() {
    let mut rt = direct("deployments", json!({}));
    let rx = receiver(&mut rt);
    assert!(!rt.state.section_open("network") && rx.try_recv().is_err());
    hit(&mut rt, "inspect-group-network");
    assert!(shown(&rt, "Analysing policies…"));
    answer(
        &mut rt,
        get(&rx, &read("Deployment")),
        analysis("Deployment"),
    );
    for title in [
        "Partial visibility",
        "Exposed by",
        "80/TCP (http) → web = 8080",
        "1/2 ready",
        "One ready endpoint",
        "What can reach it",
        "What it can reach",
        "rule 2",
        "from app or team on TCP/80 · 1 workload match",
        "Addresses: 192.0.2.0/24; 198.51.100.0/24",
    ] {
        assert!(shown(&rt, title), "{title}");
    }
    assert!(rt.find("net-service-0").is_some());
    hit(&mut rt, "net-rule-ingress-0");
    let id = get(
        &rx,
        "cluster/resource/networking%2Ek8s%2Eio/v1/NetworkPolicy/shop/allow?cluster=demo%2Dwest&fresh=1",
    );
    rt.update(|s,_|assert!(s.inspection_response(id,&Ok(json!({"apiVersion":"networking.k8s.io/v1","kind":"NetworkPolicy","metadata":{"name":"allow","namespace":"shop","uid":"policy-1"}})))));
    answer(
        &mut rt,
        get(
            &rx,
            "network/policy?cluster=demo%2Dwest&namespace=shop&name=allow",
        ),
        policy("allow"),
    );
    for title in [
        "Both directions isolated",
        "Selected workloads (0)",
        "No running pods match the selector app=ui.",
        "Nothing: denies all ingress.",
        "to any on all",
    ] {
        assert!(shown(&rt, title), "{title}");
    }
    hit(&mut rt, "net-coverage");
    get(&rx, "network/coverage?cluster=demo%2Dwest&namespace=shop");
    assert_eq!(rt.state.panel.network.tab, Tab::Coverage);
    assert!(rx.try_recv().is_err());
}

#[test]
fn service_destination_and_workload_path_prefills() {
    for (name, kind, from) in [
        ("services", "Service", false),
        ("pods", "Pod", true),
        ("jobs", "Job", false),
    ] {
        let mut rt = direct(name, json!({}));
        let rx = receiver(&mut rt);
        hit(&mut rt, "inspect-group-network");
        answer(&mut rt, get(&rx, &read(kind)), analysis(kind));
        assert_eq!(rt.find("net-path-from").is_some(), kind != "Service");
        assert_eq!(rt.find("net-service-0").is_some(), kind != "Service");
        if kind == "Pod" {
            assert!(rt.find("inspect-forwards").is_some())
        }
        hit(&mut rt, if from { "net-path-from" } else { "net-path-to" });
        let id = get(&rx, "network/targets?cluster=demo%2Dwest");
        let target = subject(kind, "example");
        rt.update(|s, _| s.panel_response(id, Ok(json!({"data":{"targets":[{"ref":target}]}}))));
        settle(&mut rt);
        let net = &rt.state.panel.network;
        assert_eq!(net.tab, Tab::Path);
        assert_eq!(if from { &net.source } else { &net.dest }, &target);
        assert!(net.review.is_none() && net.probe.is_null() && rx.try_recv().is_err());
    }
}

#[test]
fn policy_auto_open_and_invalidated_reads() {
    let mut rt = direct("networkpolicies", json!({}));
    let rx = receiver(&mut rt);
    assert!(rt.state.section_open("network"));
    rt.update(|s, _| s.sync_network_inspector());
    answer(&mut rt, get(&rx, POLICY), policy("another"));
    assert!(rt.find("net-coverage").is_none());
    hit(&mut rt, "net-inspect-retry");
    rt.update(|s, _| {
        assert!(s.inspection_response(get(&rx, POLICY), &Err("Request timed out".into())))
    });
    settle(&mut rt);
    assert!(shown(&rt, "Request timed out"));
    hit(&mut rt, "net-inspect-retry");
    let pending = get(&rx, POLICY);
    hit(&mut rt, "inspect-group-network");
    rt.update(|s, _| assert!(!s.inspection_response(pending, &Err("stale".into()))));
    hit(&mut rt, "inspect-group-network");
    let old = get(&rx, POLICY);
    rt.update(|s, _| {
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["resourceVersion"] =
            json!("2");
        s.sync_network_inspector();
        assert!(!s.inspection_response(old, &Err("stale".into())));
    });
    let updated = get(&rx, POLICY);
    rt.update(|s, _| {
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["uid"] = json!("replacement");
        assert!(s.inspection_response(updated, &Ok(json!({"data":policy("example")}))));
        assert!(s.network_inspector_data().is_none());
    });
    assert!(rx.try_recv().is_err());
}

#[test]
fn peer_limits_and_workload_navigation() {
    let mut rt = direct("replicasets", json!({}));
    let rx = receiver(&mut rt);
    hit(&mut rt, "inspect-group-network");
    let mut data = analysis("ReplicaSet");
    data["ingress"]["peers"] = json!(
        (0..31)
            .map(|i| json!({"workload":subject("Pod",&format!("pod-{i}")),"ports":["TCP/80"]}))
            .collect::<Vec<_>>()
    );
    data["ingress"]["peers"][0]["workload"]["name"] = json!("../invalid");
    answer(&mut rt, get(&rx, &read("ReplicaSet")), data);
    assert!(rt.find("net-peer-ingress-0").is_none());
    assert!(
        rt.find("net-peer-ingress-29").is_some()
            && rt.find("net-peer-ingress-30").is_none()
            && shown(&rt, "and more")
    );
    hit(&mut rt, "net-peer-ingress-1");
    get(
        &rx,
        "cluster/resource/%5F/v1/Pod/shop/pod%2D1?cluster=demo%2Dwest&fresh=1",
    );
    assert!(rx.try_recv().is_err());
    let mut rt = direct("networkpolicies", json!({}));
    let rx = receiver(&mut rt);
    rt.update(|s, _| s.sync_network_inspector());
    let mut data = policy("example");
    data["selectedWorkloads"] = json!(
        (0..41)
            .map(|i| subject("Deployment", &format!("app-{i}")))
            .collect::<Vec<_>>()
    );
    answer(&mut rt, get(&rx, POLICY), data);
    assert!(rt.find("net-selected-39").is_some() && rt.find("net-selected-40").is_none());
    hit(&mut rt, "net-selected-0");
    get(
        &rx,
        "cluster/resource/apps/v1/Deployment/shop/app%2D0?cluster=demo%2Dwest&fresh=1",
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn service_link_and_context_change_discard() {
    for (name, kind) in [("daemonsets", "DaemonSet"), ("statefulsets", "StatefulSet")] {
        let mut rt = direct(name, json!({}));
        let rx = receiver(&mut rt);
        hit(&mut rt, "inspect-group-network");
        let old = get(&rx, &read(kind));
        rt.update(|s, _| {
            s.desk.tab().cluster = "demo-east".into();
            assert!(s.inspection_response(old, &Ok(json!({"data":analysis(kind)}))));
            assert!(s.network_inspector_data().is_none());
            s.network_shortcut(Shortcut::Source);
            assert!(s.panel.page == Page::Closed);
            s.desk.tab().cluster = "demo-west".into();
            s.sync_network_inspector();
        });
        let mut malformed = analysis(kind);
        malformed["egress"] = json!({});
        answer(&mut rt, get(&rx, &read(kind)), malformed);
        assert!(rt.find("net-path-from").is_none());
        hit(&mut rt, "net-inspect-retry");
        answer(&mut rt, get(&rx, &read(kind)), analysis(kind));
        hit(&mut rt, "net-service-0");
        get(
            &rx,
            "cluster/resource/%5F/v1/Service/shop/api?cluster=demo%2Dwest&fresh=1",
        );
        assert!(rx.try_recv().is_err());
    }
    let rt = direct("cronjobs", json!({}));
    assert!(rt.find("inspect-group-network").is_none());
}
