//! Release changes are prepared against one revision. Only a separate
//! confirmation can submit a reviewed payload. Neither is in saved sessions.
use super::*;

#[derive(Default)]
pub struct State {
    pub release: Value,
    pub revision: u64,
    pub limit: usize,
    pub computed: bool,
    pub operation: String,
    pub target: u64,
    pub preview: Value,
    pub source: String,
    pub sort: String,
    pub descending: bool,
}

impl Panel {
    pub fn helm_request(&self, op: &str) -> Value {
        let mut req = json!({"name":self.focus,"namespace":self.namespace,"cluster":self.cluster,
            "revision":self.helm.revision,"operation":op,"target":self.helm.target});
        if op == "upgrade" {
            req["yaml"] = json!(self.doc.text);
            req["source"] = json!(self.helm.source);
        }
        req
    }
    pub(super) fn helm_load(&self) -> (String, Option<Value>) {
        if self.section == "edit" {
            return ("workspace/helm".into(), Some(self.helm_request("edit")));
        }
        let section = match self.section.as_str() {
            "detail" => "",
            "values" => "/values",
            "manifest" => "/manifest",
            _ => "/history",
        };
        (
            format!(
                "helm/releases/{}/{}{}?cluster={}&limit={}&all={}",
                enc(&self.namespace),
                enc(&self.focus),
                section,
                enc(&self.cluster),
                self.helm.limit.max(10),
                self.helm.computed
            ),
            None,
        )
    }
}

impl Workspace {
    pub fn helm_open(&mut self, release: &Value) {
        let f = &mut self.panel;
        f.focus = val(release, "name").into();
        f.namespace = val(release, "namespace").into();
        f.helm = State {
            release: release.clone(),
            revision: release["revision"].as_u64().unwrap_or_default(),
            limit: 10,
            ..Default::default()
        };
        self.helm_section("history");
    }
    pub fn helm_section(&mut self, section: &str) {
        let f = &mut self.panel;
        if f.pending.is_some() || f.dirty() || !f.helm.preview.is_null() {
            return;
        }
        f.section = section.to_string();
        f.data = Value::Null;
        f.loaded = false;
        f.doc = TextEdit::default();
        f.original.clear();
        f.helm.source.clear();
        self.panel_load()
    }
    pub fn helm_review(&mut self, op: &str, target: u64) {
        let f = &mut self.panel;
        if f.page != Page::Helm
            || f.pending.is_some()
            || !f.helm.preview.is_null()
            || f.confirm.is_some()
        {
            return;
        }
        if op == "upgrade" && (!f.loaded || !f.dirty()) {
            f.error = "There are no changes to save.".into();
            return;
        }
        f.helm.operation = op.to_owned();
        f.helm.target = target;
        let req = f.helm_request(op);
        f.validated = Some(req.clone());
        self.dispatch(Stage::Validate, "workspace/helm".into(), Some(req));
    }
    pub fn helm_cancel(&mut self) {
        self.panel.validated = None;
        self.panel.helm.preview = Value::Null;
    }
    pub fn helm_commit(&mut self) {
        let f = &mut self.panel;
        if f.page != Page::Helm || f.pending.is_some() || f.confirm.is_some() {
            return;
        }
        let mut req = f.helm_request(&f.helm.operation);
        if f.validated.take().as_ref() != Some(&req) || val(&f.helm.preview, "ticket").is_empty() {
            f.helm.preview = Value::Null;
            f.error = "Review these changes again before continuing.".into();
            return;
        }
        req["ticket"] = f.helm.preview["ticket"].take();
        f.helm.preview = Value::Null;
        self.dispatch(Stage::Commit, "workspace/helm".into(), Some(req));
    }
    pub(super) fn helm_result(&mut self, stage: Stage, v: Value) {
        let f = &mut self.panel;
        match stage {
            Stage::Read if f.section == "edit" => {
                f.original = val(&v, "yaml").to_owned();
                f.helm.source = val(&v, "identity").to_owned();
                f.doc = TextEdit::new(&f.original);
                f.doc.set_caret(0);
                f.loaded = true;
            }
            Stage::Read => {
                if f.section == "history" {
                    if let Some(rev) = v["entries"][0]["revision"].as_u64() {
                        f.helm.revision = rev;
                        for key in ["status", "updated", "description"] {
                            f.helm.release[key] = v["entries"][0][key].clone();
                        }
                    }
                } else if f.section == "detail" {
                    f.helm.revision = v["revision"].as_u64().unwrap_or(f.helm.revision);
                    f.helm.release = v.clone();
                }
                f.data = v;
            }
            Stage::Validate => f.helm.preview = v,
            Stage::Commit => {
                let removed = f.helm.operation == "uninstall";
                f.doc = TextEdit::default();
                f.original.clear();
                f.helm.limit = 10;
                if removed {
                    self.open_panel(Page::Helm);
                } else {
                    self.helm_section("history");
                }
                self.notice = Some(
                    if removed {
                        "Release uninstalled."
                    } else {
                        "Release updated."
                    }
                    .into(),
                );
            }
            _ => (),
        }
    }
}
