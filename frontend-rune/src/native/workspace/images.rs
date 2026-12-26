//! Image tabs belong to the owning cluster's Grid. Template pull context uses
//! references only. No credentials or file contents are persisted.
use super::*;
use engine::{Request, Response, enc};
use inspection::templates::{Source, TemplateImage};
use inventory::{list, val};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum View {
    #[default]
    Overview,
    Layers,
    Files,
}
#[derive(Clone, Default)]
pub enum Read {
    #[default]
    Info,
    Directory(String),
    File(String),
    Search(String),
    Layer(u64),
    Status,
}

#[derive(Default)]
pub struct ImageTab {
    pub id: u64,
    pub pane: Id,
    pub active: bool,
    pub reference: String,
    pub cluster: String,
    pub pod: String,
    pub pod_uid: String,
    pub image_id: String,
    pub template: Option<Arc<Source>>,
    pub namespace: String,
    pub container: String,
    pub platform: String,
    pub info: Value,
    pub view: View,
    pub files: Value,
    pub file: Value,
    pub progress: Value,
    pub query: TextEdit,
    pub pending: Option<u64>,
    pub read: Read,
    status: Option<u64>,
    pub error: String,
}

pub fn short_reference(reference: &str) -> String {
    let clean = reference.trim();
    let (path, digest) = clean.split_once('@').unwrap_or((clean, ""));
    let name = path.rsplit('/').next().unwrap_or(path);
    if name.contains(':') || digest.is_empty() {
        return name.to_owned();
    }
    let hex = digest.split_once(':').map_or(digest, |(_, v)| v);
    format!("{name}@{}", hex.chars().take(12).collect::<String>())
}

impl ImageTab {
    fn path(&self, read: &Read) -> String {
        let (endpoint, extra) = match read {
            Read::Info => ("info", String::new()),
            Read::Directory(path) => ("files", format!("&path={}", enc(path))),
            Read::File(path) => ("file", format!("&path={}", enc(path))),
            Read::Layer(index) => ("layer-changes", format!("&layer={index}")),
            Read::Search(q) => ("search", format!("&q={}", enc(q))),
            Read::Status => ("status", String::new()),
        };
        if let Some(source) = &self.template {
            return format!(
                "images/{endpoint}?ref={}&cluster={}&namespace={}&serviceAccount={}&pullSecrets={}&platform={}{}",
                enc(&self.reference),
                enc(&self.cluster),
                enc(&self.namespace),
                enc(&source.account),
                enc(&source.pull_names.join(",")),
                enc(&self.platform),
                extra
            );
        }
        let running = if self.image_id.is_empty() {
            String::new()
        } else {
            format!("&imageID={}", enc(&self.image_id))
        };
        format!(
            "images/{endpoint}?ref={}&cluster={}&namespace={}&pod={}&container={}{running}&platform={}{}",
            enc(&self.reference),
            enc(&self.cluster),
            enc(&self.namespace),
            enc(&self.pod),
            enc(&self.container),
            enc(&self.platform),
            extra
        )
    }
    pub fn suspend(&mut self) {
        if self.pending.take().is_some() {
            self.error = "The active cluster changed. Retry to resume this request.".into()
        }
        self.status = None;
    }
    fn receive(&mut self, result: Response) {
        self.pending = None;
        self.status = None;
        match result {
            Err(message) => self.error = message,
            Ok(data) => match &self.read {
                Read::Info => self.info = data,
                Read::File(_) => self.file = data,
                Read::Status => (),
                _ => self.files = data,
            },
        }
    }
}

impl Grid {
    pub fn image_on(&self, pane: Id) -> Option<&ImageTab> {
        if self.log_front && self.centered == Some(pane) {
            return None;
        }
        self.images.values().find(|t| t.pane == pane && t.active)
    }
    pub fn park_images(&mut self, pane: Id) {
        for t in self.images.values_mut().filter(|t| t.pane == pane) {
            t.active = false
        }
    }
}
impl Workspace {
    pub fn inspect_template_image(&mut self, image: &TemplateImage) {
        if !self
            .template_images(&image.source.owner.kind)
            .contains(image)
        {
            return;
        }
        let source = &image.source;
        if let Some(id) = self
            .grid
            .images
            .values()
            .find(|t| {
                t.reference == image.reference
                    && t.cluster == source.cluster
                    && t.template.as_ref() == Some(source)
            })
            .map(|t| t.id)
        {
            self.focus_image(id);
            return;
        }
        let tab = ImageTab {
            pane: self.grid.focus,
            reference: image.reference.clone(),
            cluster: source.cluster.clone(),
            namespace: source.owner.namespace.clone(),
            template: Some(source.clone()),
            ..Default::default()
        };
        self.add_image_tab(tab)
    }
    pub fn inspect_image(&mut self, reference: String, container: &str) {
        let d = self.inspected();
        let Some(item) = d.item() else { return };
        let Some(Ok(v)) = &d.detail else { return };
        if d.current().kind != POD
            || self.grid.inspection.active.is_some()
            || item.uid.is_empty()
            || val(&v["metadata"], "uid") != item.uid
            || val(v, "kind") != "Pod"
            || val(v, "apiVersion") != "v1"
            || item.name != val(&v["metadata"], "name")
            || item.ns != val(&v["metadata"], "namespace")
            || reference.trim().is_empty()
            || container.trim().is_empty()
            || d.current().cluster.is_empty()
            || d.current().cluster != self.desk.current().cluster
        {
            return;
        }
        let Some(container) = ["containers", "initContainers", "ephemeralContainers"]
            .into_iter()
            .flat_map(|name| list(&v["spec"], name))
            .find(|c| c["image"] == reference && c["name"] == container)
            .map(|c| val(c, "name").to_owned())
        else {
            return;
        };
        let image_id = [
            "containerStatuses",
            "initContainerStatuses",
            "ephemeralContainerStatuses",
        ]
        .into_iter()
        .flat_map(|key| list(&v["status"], key))
        .find(|c| c["name"] == container)
        .map(|c| val(c, "imageID"))
        .unwrap_or_default();
        if let Some(id) = self
            .grid
            .images
            .values()
            .find(|t| {
                t.reference == reference
                    && t.pod_uid == item.uid
                    && t.image_id == image_id
                    && t.pod == item.name
                    && t.namespace == item.ns
                    && t.container == container
                    && t.cluster == d.current().cluster
            })
            .map(|t| t.id)
        {
            self.focus_image(id);
            return;
        }
        let tab = ImageTab {
            pane: self.grid.focus,
            reference,
            cluster: d.current().cluster.clone(),
            pod: item.name.clone(),
            pod_uid: item.uid.clone(),
            image_id: image_id.to_owned(),
            namespace: item.ns.clone(),
            container,
            ..Default::default()
        };
        self.add_image_tab(tab)
    }
    // A reference typed into the palette has no Pod or template pull context.
    // Called only on explicit selection, never while filtering suggestions.
    pub fn inspect_image_reference(&mut self, reference: &str) {
        let cluster = &self.desk.current().cluster;
        if cluster.is_empty()
            || reference.is_empty()
            || reference.len() > 1024
            || reference
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return;
        }
        if let Some(id) = self
            .grid
            .images
            .values()
            .find(|t| {
                t.reference == reference
                    && t.cluster == *cluster
                    && t.pod.is_empty()
                    && t.template.is_none()
            })
            .map(|t| t.id)
        {
            self.focus_image(id);
            return;
        }
        self.add_image_tab(ImageTab {
            pane: self.grid.focus,
            reference: reference.to_owned(),
            cluster: cluster.clone(),
            ..Default::default()
        });
    }
    fn add_image_tab(&mut self, mut tab: ImageTab) {
        self.operation_id += 1;
        let id = self.operation_id;
        tab.id = id;
        self.grid.images.insert(id, tab);
        self.focus_image(id);
        self.image_read(id, Read::Info);
    }
    pub fn focus_image(&mut self, id: u64) {
        let Some(pane) = self.grid.images.get(&id).map(|t| t.pane) else {
            return;
        };
        if !self.park_network_in(pane) {
            return;
        }
        self.park_comparison();
        self.park_topology();
        self.grid.park_images(pane);
        self.grid.focus = pane;
        if self.grid.centered == Some(pane) {
            self.grid.log_front = false
        }
        self.grid.images.get_mut(&id).unwrap().active = true;
    }
    pub fn image_view(&mut self, id: u64, view: View) {
        let Some(t) = self.grid.images.get_mut(&id) else {
            return;
        };
        if t.info.is_null() {
            return;
        }
        t.view = view;
        if view == View::Files && t.files.is_null() && t.pending.is_none() && t.error.is_empty() {
            self.image_read(id, Read::Directory("/".into()))
        }
    }
    pub fn image_read(&mut self, id: u64, read: Read) {
        let Some(t) = self.grid.images.get_mut(&id) else {
            return;
        };
        if t.cluster != self.desk.current().cluster {
            return;
        }
        let path = t.path(&read);
        self.operation_id += 1;
        let token = self.operation_id;
        if matches!(read, Read::Status) {
            if t.status.is_some() || t.pending.is_none() || self.demo {
                return;
            }
            t.status = Some(token);
        } else {
            t.status = None;
            t.pending = Some(token);
            t.file = Value::Null;
            t.progress = Value::Null;
            t.error.clear();
            if matches!(read, Read::Info) {
                t.info = Value::Null;
                t.files = Value::Null;
                t.query = TextEdit::default();
                t.view = View::Overview;
            } else if matches!(read, Read::Directory(_) | Read::Layer(_)) {
                t.query = TextEdit::default();
            }
            t.read = read;
            if self.demo {
                t.receive(Ok(demo(t)));
                return;
            }
        }
        if !self.desk.ready || self.desk.tx.is_none() {
            t.receive(Err("Disconnected. Reconnect and try again.".into()));
            return;
        }
        self.desk.send(Request::Operation(token, path, None))
    }
    pub fn poll_images(&mut self) {
        let pending = self
            .grid
            .images
            .values()
            .filter(|t| {
                t.active
                    && t.pending.is_some()
                    && t.status.is_none()
                    && matches!(
                        t.read,
                        Read::Directory(_) | Read::Search(_) | Read::Layer(_)
                    )
            })
            .map(|t| t.id)
            .collect::<Vec<_>>();
        for id in pending {
            self.image_read(id, Read::Status)
        }
    }
    pub fn image_response(&mut self, token: u64, value: &Response) -> bool {
        for t in self.grid.images.values_mut() {
            if t.status == Some(token) {
                t.status = None;
                if let Ok(v) = value {
                    t.progress = v.clone()
                }
                return true;
            }
            if t.pending == Some(token) {
                t.receive(value.clone());
                return true;
            }
        }
        false
    }
}

// Offline examples mirror the registry API shape. Never contact an image host.
fn demo(t: &ImageTab) -> Value {
    let file = json!({"name":"release","path":"/etc/release","type":"file","layer":0,"size":21,"mode":"0644"});
    match &t.read {
        Read::Info => {
            json!({"ref":t.reference,"digest":"sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "platform":if t.platform.is_empty(){"linux/amd64"}else{t.platform.as_str()},"platforms":["linux/amd64","linux/arm64"],
            "size":4096,"authMethod":"offline","indexed":true,"layers":[{"index":0,"size":4096,"createdBy":"COPY release /etc/release"}],
            "config":{"entrypoint":["/app"],"cmd":["serve"],"env":[{"name":"APP_MODE","value":"demo"}],"workingDir":"/app","user":"1000"}})
        }
        Read::Directory(path) if path == "/" => {
            json!({"path":"/","totalFiles":1,"entries":[{"name":"etc","type":"dir","path":"/etc","layer":0}]})
        }
        Read::Directory(path) => json!({"path":path,"entries":[file]}),
        Read::Search(q) => {
            json!({"query":q,"entries":if "/etc/release".contains(&q.to_lowercase()){vec![file]}else{vec![]}})
        }
        Read::File(path) => {
            json!({"path":path,"content":"Kanivet demo image\n","layer":0,"size":19})
        }
        Read::Layer(index) => {
            json!({"layer":index,"added":1,"modified":0,"deleted":0,"changes":[{"op":"added","type":"file","path":"/etc/release","size":21}]})
        }
        Read::Status => json!({"ready":true}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};

    #[test]
    fn inspect_image_from_pod_browse_files_search_and_return_to_list() {
        let mut rt = setup("detail");
        let reference = "shop/proxy:1.6.1";
        rt.update(|s, _| {
            s.inspect_image("unrelated/image".to_owned(), "proxy");
            s.inspect_image(reference.into(), "api");
            assert!(s.grid.images.is_empty());
        });
        rt.wheel(1240., 680., -350.);
        settle(&mut rt);
        click(&mut rt, "inspect-image-proxy");
        click(&mut rt, "inspect-image-proxy");
        assert_eq!(rt.state.grid.images.len(), 1);
        let id = *rt.state.grid.images.keys().next().unwrap();
        let image = &rt.state.grid.images[&id];
        let path = image.path(&Read::File("/etc/release".into()));
        assert!(
            path.contains(&format!("ref={}&", enc(reference)))
                && path.contains("container=proxy&")
                && path.ends_with("path=%2Fetc%2Frelease"),
            "{path}"
        );
        assert!(rt.find("image-overview").is_some());
        click(&mut rt, "image-platform");
        assert_eq!(rt.state.grid.images[&id].info["platform"], "linux/arm64");
        click(&mut rt, "image-layers");
        click(&mut rt, "image-layer-0");
        click(&mut rt, "image-entry-0");
        assert_eq!(
            rt.state.grid.images[&id].file["content"],
            "Kanivet demo image\n"
        );
        click(&mut rt, "image-clear");
        click(&mut rt, "image-entry-0");
        assert_eq!(rt.state.grid.images[&id].files["path"], "/etc");
        click(&mut rt, "image-entry-0");
        assert!(rt.find("copy-image-file").is_some());
        input(&mut rt, "image-query", "release");
        rt.key(rune::KeyEvent::from(Key::Enter));
        settle(&mut rt);
        assert_eq!(rt.state.grid.images[&id].files["query"], "release");
        click(&mut rt, "active-list");
        assert!(!rt.state.grid.images[&id].active);
        click(&mut rt, &format!("image-tab-{id}"));
        assert_eq!(rt.state.grid.images[&id].files["query"], "release");
        click(&mut rt, &format!("close-image-{id}"));
        assert!(rt.state.grid.images.is_empty());
    }
    #[test]
    fn image_identity_includes_cluster_pod_and_container() {
        let mut rt = setup("detail");
        rt.update(|s, _| {
            let reference = "shop/proxy:1.6.1";
            let d = &mut s.desk;
            let info = d.detail.as_mut().unwrap().as_mut().unwrap();
            info["spec"]["containers"][0]["image"] = json!(reference);
            s.inspect_image(reference.into(), "api");
            s.inspect_image(reference.into(), "proxy");
            assert_eq!(s.grid.images.len(), 2);
            let mut tabs = s.grid.images.values_mut();
            let api = tabs.next().unwrap();
            let proxy = tabs.next().unwrap();
            assert_eq!(api.container, "api");
            assert_eq!(proxy.container, "proxy");
            api.pod = "different-pod".into();
            proxy.cluster = "other-cluster".into();
            s.inspect_image(reference.into(), "api");
            s.inspect_image(reference.into(), "proxy");
            assert_eq!(s.grid.images.len(), 4);
        });
    }
    #[test]
    fn image_errors_are_retryable_and_late_responses_ignored() {
        let mut rt = setup("detail");
        rt.update(|s, _| {
            s.inspect_image("shop/proxy:1.6.1".into(), "proxy");
            let t = s.grid.images.values_mut().next().unwrap();
            t.pending = Some(999);
            t.info = Value::Null;
            assert!(!s.image_response(998, &Ok(json!({"digest":"stale"}))));
            assert!(s.image_response(999, &Err("auth|Test denial".into())));
        });
        settle(&mut rt);
        click(&mut rt, "image-retry");
        rt.update(|s, _| {
            let t = s.grid.images.values_mut().next().unwrap();
            assert!(t.error.is_empty());
            assert_eq!(t.info["authMethod"], "offline");
            t.pending = Some(1000);
            t.status = Some(1001);
            t.suspend();
            assert!(!s.image_response(1000, &Ok(json!({"digest":"wrong cluster"}))));
            assert!(!s.image_response(1001, &Ok(json!({"ready":true}))));
        });
    }
}
