use super::super::inspector_resources::tests::{direct, hit, receiver, shown};
use super::*;
use serde_json::json;

#[test]
fn expand_nested_selectors_and_named_items() {
    let mut rt = direct(
        "deployments",
        json!({"spec":{
            "replicas":3,"automountServiceAccountToken":false,
            "selector":{"matchLabels":{"app":"sample-web","tier":"frontend"},"matchExpressions":[{"key":"zone","operator":"In","values":["west","east"]}]},
            "template":{"spec":{"containers":[{"name":"skip","env":[{"name":"never-render","value":"private-placeholder"}]}]}}
        }}),
    );
    let rx = receiver(&mut rt);
    assert!(shown(&rt, "Specification") && shown(&rt, "2 fields") && shown(&rt, "app, tier"));
    assert!(!shown(&rt, "sample-web") && !shown(&rt, "private-placeholder"));
    assert!(shown(&rt, "automountServiceAccountToken") && shown(&rt, "false"));
    let key = "spec/k-selector/k-matchLabels";
    hit(&mut rt, key);
    assert!(shown(&rt, "sample-web") && shown(&rt, "frontend"));
    hit(&mut rt, key);
    assert!(!shown(&rt, "sample-web"));
    hit(&mut rt, "spec/k-selector/k-matchExpressions");
    hit(&mut rt, "spec/k-selector/k-matchExpressions/i-0");
    assert!(shown(&rt, "3 fields") && shown(&rt, "west, east"));
    hit(&mut rt, "spec/k-selector/k-matchExpressions/i-0/k-values");
    assert!(shown(&rt, "west") && shown(&rt, "east"));
    hit(&mut rt, "inspect-group-spec");
    assert!(rt.find(key).is_none());
    hit(&mut rt, "inspect-group-spec");
    assert!(shown(&rt, "east") && rx.try_recv().is_err());
}

#[test]
fn bounded_spec_rows_hidden_fields_and_previews() {
    let addresses = (0..51).map(|i| format!("192.0.2.{i}")).collect::<Vec<_>>();
    let mut rt = direct(
        "services",
        json!({"spec":{"externalIPs":addresses,"ports":[{"port":80}],"empty":[],"nested":{"clientSecret":"private-placeholder","password":"do-not-render"}}}),
    );
    let rx = receiver(&mut rt);
    assert!(shown(&rt, "[]") && shown(&rt, "Hidden"));
    assert!(!shown(&rt, "private-placeholder") && !shown(&rt, "do-not-render"));
    assert!(shown(&rt, "192.0.2.47") && !shown(&rt, "192.0.2.48"));
    hit(&mut rt, "spec/k-externalIPs/more-48");
    assert!(shown(&rt, "192.0.2.50") && rx.try_recv().is_err());
    assert_eq!(
        preview(&json!([{"name":"web"},{"type":"Ready"},{"kind":"Pod"},1,2])),
        "web, Ready, Pod +2"
    );
    assert_eq!(
        preview(&json!(["αβγδεζηθικλμνξοπρστυ"])),
        "αβγδεζηθικλμνξοπρσ…"
    );
    assert_eq!(preview(&json!({"template":{},"z":2})), "z");
}
