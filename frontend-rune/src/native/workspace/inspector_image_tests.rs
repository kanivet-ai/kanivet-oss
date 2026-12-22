use super::super::inspector_resources::tests::{direct, get, hit, receiver, shown};
use super::*;
use crate::tests::settle;
use serde_json::json;

fn template() -> Value {
    json!({"spec":{"serviceAccountName":"shop-reader","imagePullSecrets":[{"name":"main"},{"name":"fallback"}],
        "initContainers":[{"name":"prep","image":"lab.invalid/prep:v1@sha256:0123456789abcdef"}],
        "containers":[{"name":"web","image":"lab.invalid:5000/org/web@sha256:0123456789abcdef"},{"name":"no-image"},{"name":"worker","image":"lab.invalid:5000/org/web@sha256:0123456789abcdef"}]}})
}
fn image_read(reference: &str) -> String {
    format!(
        "images/info?ref={}&cluster=demo%2Dwest&namespace=shop&serviceAccount=shop%2Dreader&pullSecrets=main%2Cfallback&platform=",
        crate::engine::enc(reference)
    )
}

#[test]
fn template_image_context_and_return_link() {
    let mut rt = direct("deployments", json!({"spec":{"template":template()}}));
    let rx = receiver(&mut rt);
    assert!(shown(&rt, "prep:v1") && shown(&rt, "init") && shown(&rt, "web@0123456789ab"));
    assert!(rt.find("inspect-template-3").is_none());
    hit(&mut rt, "inspect-group-workload-images");
    assert!(rt.find("inspect-template-0").is_none() && rx.try_recv().is_err());
    hit(&mut rt, "inspect-group-workload-images");
    hit(&mut rt, "inspect-template-1");
    let id = get(
        &rx,
        &image_read("lab.invalid:5000/org/web@sha256:0123456789abcdef"),
    );
    let tab = rt.state.grid.images.values().next().unwrap();
    assert!(tab.pod.is_empty() && tab.container.is_empty());
    assert_eq!(tab.template.as_ref().unwrap().owner.uid, "uid-1");
    rt.update(|s, _| {
        assert!(s.image_response(
            id,
            &Ok(json!({"digest":"sha256:1234","authMethod":"fixture"}))
        ))
    });
    settle(&mut rt);
    hit(&mut rt, "inspect-template-2");
    assert_eq!(rt.state.grid.images.len(), 1);
    assert!(rx.try_recv().is_err() && rt.find("image-pod").is_none());
    hit(&mut rt, "image-workload");
    let id = get(
        &rx,
        "cluster/resource/apps/v1/Deployment/shop/example?cluster=demo%2Dwest&fresh=1",
    );
    rt.update(|s,_|assert!(s.inspection_response(id,&Ok(json!({"kind":"Deployment","apiVersion":"apps/v1","metadata":{"name":"example","namespace":"shop","uid":"uid-1"},"spec":{"template":template()}})))));
    settle(&mut rt);
    hit(&mut rt, "inspect-template-0");
    get(
        &rx,
        &image_read("lab.invalid/prep:v1@sha256:0123456789abcdef"),
    );
    assert_eq!(rt.state.grid.images.len(), 2);
    assert!(rx.try_recv().is_err());
}

#[test]
fn cronjob_image_context_and_stale_template() {
    let mut rt = direct(
        "cronjobs",
        json!({"spec":{"jobTemplate":{"spec":{"template":template()}}}}),
    );
    let rx = receiver(&mut rt);
    let stale = rt.state.template_images("CronJob")[0].clone();
    rt.update(|s, _| {
        s.desk.tab().cluster = "demo-east".into();
        s.inspect_template_image(&stale);
        s.desk.tab().cluster = "demo-west".into();
        let data = s.desk.detail.as_mut().unwrap().as_mut().unwrap();
        data["metadata"]["uid"] = json!("new");
        s.inspect_template_image(&stale);
        let data = s.desk.detail.as_mut().unwrap().as_mut().unwrap();
        data["metadata"]["uid"] = json!("uid-1");
        data["spec"]["jobTemplate"]["spec"]["template"]["spec"]["imagePullSecrets"][0]["name"] =
            json!("bad,extra");
        s.inspect_template_image(&stale);
        assert!(s.template_images("CronJob").is_empty());
        let data = s.desk.detail.as_mut().unwrap().as_mut().unwrap();
        data["spec"]["jobTemplate"]["spec"]["template"]["spec"]["imagePullSecrets"][0]["name"] =
            json!("changed");
        s.inspect_template_image(&stale);
    });
    settle(&mut rt);
    assert!(rt.state.grid.images.is_empty() && rx.try_recv().is_err());
    hit(&mut rt, "inspect-template-0");
    get(
        &rx,
        &image_read("lab.invalid/prep:v1@sha256:0123456789abcdef").replace("main%2C", "changed%2C"),
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn template_kinds_and_empty_groups() {
    for name in ["daemonsets", "statefulsets", "replicasets", "jobs"] {
        let mut rt = direct(name, json!({"spec":{"template":template()}}));
        hit(&mut rt, "inspect-template-0");
        assert_eq!(rt.state.grid.images.len(), 1, "{name}");
        let image = rt.state.grid.images.values().next().unwrap();
        assert_eq!(image.info["authMethod"], "offline");
    }
    let rt = direct(
        "jobs",
        json!({"spec":{"template":{"spec":{"containers":[{"name":"empty","image":" "}]}}}}),
    );
    assert!(rt.find("inspect-group-workload-images").is_none());
    let rt = direct("services", json!({"spec":{"template":template()}}));
    assert!(rt.find("inspect-group-workload-images").is_none());
}

#[test]
fn pod_status_image_id_and_replaced_uid() {
    let digest = "docker-pullable://lab.invalid/app@sha256:0123456789abcdef";
    let mut rt = direct(
        "pods",
        json!({
            "spec":{"containers":[{"name":"web","image":"lab.invalid/app:1"}]},
            "status":{"containerStatuses":[{"name":"web","imageID":digest,"state":{"running":{}}}]}
        }),
    );
    let rx = receiver(&mut rt);
    assert!(shown(&rt, "Image ID") && rt.find("copy-image-id-web").is_some());
    hit(&mut rt, "inspect-image-web");
    let path = format!(
        "images/info?ref=lab%2Einvalid%2Fapp%3A1&cluster=demo%2Dwest&namespace=shop&pod=example&container=web&imageID={}&platform=",
        crate::engine::enc(digest)
    );
    get(&rx, &path);
    let id = *rt.state.grid.images.keys().next().unwrap();
    hit(&mut rt, &format!("close-image-{id}"));
    rt.update(|s, _| {
        s.desk.detail.as_mut().unwrap().as_mut().unwrap()["metadata"]["uid"] = json!("replaced");
        s.inspect_image("lab.invalid/app:1".into(), "web");
    });
    assert!(rt.state.grid.images.is_empty() && rx.try_recv().is_err());
}
