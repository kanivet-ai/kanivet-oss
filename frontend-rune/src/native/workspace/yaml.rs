//! Ephemeral state for a single editor. Cluster-side validation remains authoritative.
use super::*;
use rune_kit::diff::{DiffState, FileDiff};
use std::collections::{BTreeSet, HashSet};
use std::ops::Range;
use yaml_rust2::parser::{Event, Parser};

#[derive(Default)]
pub struct State {
    pub query: TextEdit,
    pub replacement: TextEdit,
    pub find: bool,
    pub diagnostic: Option<(usize, String)>,
    pub collapsed: BTreeSet<usize>,
    pub diff: DiffState,
    pub preview: bool,
    pub dismissed: bool,
    pub choosing: bool,
    pub catalog: Vec<Template>,
    pub selected: String,
    requested: Option<Template>,
}

// Check the token stream without expanding aliases or constructing a second copy
// of the object tree. Duplicate mapping keys must not silently overwrite values.
fn check(src: &str) -> Result<(), (usize, String)> {
    let mut parser = Parser::new_from_str(src);
    let mut stack: Vec<Option<(bool, HashSet<String>)>> = Vec::new();
    loop {
        let (ev, mark) = parser
            .next_token()
            .map_err(|e| (e.marker().line(), e.info().to_owned()))?;
        match ev {
            Event::StreamEnd => return Ok(()),
            Event::MappingEnd | Event::SequenceEnd => {
                stack.pop();
            }
            Event::Scalar(..)
            | Event::Alias(..)
            | Event::MappingStart(..)
            | Event::SequenceStart(..) => {
                if let Some(Some((key, seen))) = stack.last_mut() {
                    if *key
                        && let Event::Scalar(k, ..) = &ev
                        && !seen.insert(k.clone())
                    {
                        return Err((mark.line(), "Duplicate mapping key".into()));
                    }
                    *key = !*key;
                }
                match ev {
                    Event::MappingStart(..) => stack.push(Some((true, HashSet::new()))),
                    Event::SequenceStart(..) => stack.push(None),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn pattern(q: &str) -> Option<regex::Regex> {
    if q.is_empty() {
        return None;
    }
    regex::RegexBuilder::new(&regex::escape(q))
        .case_insensitive(true)
        .build()
        .ok()
}

impl Panel {
    pub fn yaml_matches(&self) -> Vec<Range<usize>> {
        if self.yaml.find
            && let Some(re) = pattern(&self.yaml.query.text)
        {
            return re
                .find_iter(&self.doc.text)
                .take(512)
                .map(|m| m.range())
                .collect();
        }
        Vec::new()
    }
    pub fn yaml_status(&self) -> String {
        if let Some((line, msg)) = &self.yaml.diagnostic {
            format!("Line {line} · {msg}")
        } else {
            "✓  Valid YAML".into()
        }
    }
}

impl Workspace {
    pub fn yaml_changed(&mut self) {
        let f = &mut self.panel;
        f.error.clear();
        f.yaml.diagnostic = check(&f.doc.text).err();
        f.validated = None;
    }
    pub fn toggle_yaml_diff(&mut self) {
        let f = &mut self.panel;
        f.yaml.find = false;
        f.yaml.choosing = false;
        f.yaml.preview = !f.yaml.preview;
        f.yaml.diff = if f.yaml.preview {
            DiffState::new(vec![FileDiff::from_texts(
                "manifest.yaml",
                if f.page == Create { "" } else { &f.original },
                &f.doc.text,
            )])
        } else {
            DiffState::default()
        };
    }
    pub fn open_yaml_find(&mut self) {
        if self.panel.yaml.preview {
            self.toggle_yaml_diff();
        }
        let f = &mut self.panel;
        if !f.doc.selected().is_empty() && !f.doc.selected().contains('\n') {
            f.yaml.query = TextEdit::new(f.doc.selected());
        }
        f.yaml.find = true;
        f.yaml.choosing = false;
    }
    pub fn yaml_find(&mut self, back: bool) {
        let f = &mut self.panel;
        let Some(re) = pattern(&f.yaml.query.text) else {
            return;
        };
        let m = if back {
            let from = f.doc.focus.min(f.doc.anchor);
            re.find_iter(&f.doc.text[..from])
                .last()
                .or_else(|| re.find_iter(&f.doc.text).last())
        } else {
            re.find_at(&f.doc.text, f.doc.focus.max(f.doc.anchor))
                .or_else(|| re.find(&f.doc.text))
        };
        if let Some(m) = m {
            f.yaml.collapsed.clear();
            f.doc.set_selection(m.start(), m.end());
            f.doc.focused = true;
        }
    }
    pub fn yaml_replace(&mut self, all: bool) {
        let f = &mut self.panel;
        let Some(re) = pattern(&f.yaml.query.text) else {
            return;
        };
        let replacement = &f.yaml.replacement.text;
        if all {
            // The workspace handler limits the entire request to 8 MiB. Check
            // expansion before allocating, including case folds of different lengths.
            let mut size = f.doc.text.len();
            for m in re.find_iter(&f.doc.text) {
                size = size
                    .saturating_sub(m.len())
                    .saturating_add(replacement.len());
                if size > 8 << 20 && size > f.doc.text.len() {
                    f.error = "Replace all would exceed the 8 MiB workspace request limit.".into();
                    return;
                }
            }
            let new = re.replace_all(&f.doc.text, regex::NoExpand(replacement));
            if new == f.doc.text {
                return;
            }
            let text = new.into_owned();
            f.doc.set_selection(0, f.doc.text.len());
            f.doc.insert(&text);
            f.yaml.collapsed.clear();
            self.yaml_changed()
        } else {
            if re
                .find(f.doc.selected())
                .is_some_and(|m| m.as_str() == f.doc.selected())
            {
                f.doc.insert(replacement);
                self.yaml_changed();
            }
            self.yaml_find(false)
        }
    }
    pub fn yaml_jump_error(&mut self) {
        if let Some((line, _)) = self.panel.yaml.diagnostic.as_ref() {
            let line = line.saturating_sub(1);
            let f = &mut self.panel;
            f.yaml.collapsed.clear();
            f.doc.set_caret(f.doc.line_range(line).start);
            f.doc.focused = true;
        }
    }
    pub(super) fn yaml_key(&mut self, e: &rune::KeyEvent) -> bool {
        if e.key == Key::Escape && self.panel.yaml.choosing {
            self.panel.yaml.choosing = false;
        } else if e.is_command('f') {
            self.open_yaml_find();
        } else if e.is_command('g') && self.panel.yaml.find {
            self.yaml_find(e.mods.shift);
        } else if e.is_command('w') {
            self.panel_close();
        } else if e.key == Key::Escape && self.panel.yaml.find {
            self.panel.yaml.find = false;
        } else if e.key == Key::Escape && self.panel.yaml.preview {
            self.toggle_yaml_diff();
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn yaml_syntax_and_nested_duplicate_diagnostics() {
        check("metadata:\n  name: a\nspec:\n  - name: b\n    args: [a, b]\n  - name: c\n").unwrap();
        assert_eq!(check("spec:\n  port: 80\n  port: 81\n").unwrap_err().0, 3);
        assert!(check("mapping: [unfinished").is_err());
    }
    #[test]
    fn yaml_replace_all_rejects_excessive_expansion() {
        let mut s = Workspace::default();
        s.panel.page = Edit;
        s.panel.doc = TextEdit::new("x".repeat(8193));
        s.panel.yaml.query = TextEdit::new("x");
        s.panel.yaml.replacement = TextEdit::new("y".repeat(1024));
        s.yaml_replace(true);
        assert!(s.panel.error.contains("8 MiB"));
        assert_eq!(s.panel.doc.text.len(), 8193);
    }
    #[test]
    fn yaml_find_replace_utf8_wrap_and_undo() {
        let mut s = Workspace::default();
        s.panel.page = Edit;
        s.panel.doc = TextEdit::new("x: été.foo ÉTÉ.foo étéXfoo");
        s.panel.yaml.query = TextEdit::new("été.foo");
        s.panel.yaml.replacement = TextEdit::new("$1");
        s.yaml_find(true);
        assert_eq!(s.panel.doc.selected(), "ÉTÉ.foo");
        s.yaml_find(false);
        assert_eq!(s.panel.doc.selected(), "été.foo");
        s.yaml_replace(true);
        assert_eq!(s.panel.doc.text, "x: $1 $1 étéXfoo");
        s.panel.doc.undo();
        assert_eq!(s.panel.doc.text, "x: été.foo ÉTÉ.foo étéXfoo");
    }
}

// The reference editor initially shows the cached list object. Mirror its field
// order and values for offline pods only. Live manifests always come from Go.
pub(super) fn demo_manifest(detail: &Value) -> String {
    let name = val(&detail["metadata"], "name");
    let ns = val(&detail["metadata"], "namespace");
    let Some((index, pod)) = fixture::DATA["pods"].as_array().and_then(|pods| {
        pods.iter()
            .enumerate()
            .find(|(_, row)| detail["kind"] == "Pod" && row[0] == name && row[1] == ns)
    }) else {
        return fixture::demo_yaml(detail);
    };
    let now = inventory::timestamp(val(&fixture::DATA, "now"));
    let Ok(stamp) =
        time::OffsetDateTime::from_unix_timestamp(now - pod[3].as_i64().unwrap_or_default())
    else {
        return fixture::demo_yaml(detail);
    };
    let time = format!(
        "{}T{:02}:{:02}:{:02}.000Z",
        stamp.date(),
        stamp.hour(),
        stamp.minute(),
        stamp.second()
    );
    let restarts = &pod[2];
    let node = val(&detail["spec"], "nodeName");
    let containers = "  - name: api\n    image: shop/checkout:2.8.0\n  - name: proxy\n    image: shop/proxy:1.6.1";
    let running = format!("      running:\n        startedAt: '{time}'");
    let ready = index != 2;
    let state = if ready {
        &running
    } else {
        "      waiting:\n        reason: CrashLoopBackOff\n        message: Back-off restarting failed container"
    };
    let statuses = format!(
        "  - name: api
    image: shop/checkout:2.8.0
    restartCount: {restarts}
    ready: {ready}
    state:
{state}
  - name: proxy
    image: shop/proxy:1.6.1
    restartCount: 0
    ready: true
    state:
{running}"
    );
    let indent = |s: &str| s.replace('\n', "\n  ");
    format!(
        "name: {name}
namespace: {ns}
creationTimestamp: '{time}'
restarts: {restarts}
containers:
{containers}
containerStatuses:
{statuses}
kind: Pod
apiVersion: v1
phase: Running
nodeName: {node}
uid: {name}
metadata:
  name: {name}
  namespace: {ns}
  creationTimestamp: '{time}'
  resourceVersion: '10'
  uid: {name}
  labels:
    app: checkout-api
    version: 2.8.0
spec:
  containers:
  {}
  nodeName: {node}
  serviceAccountName: checkout
status:
  phase: Running
  containerStatuses:
  {}
  podIP: 10.42.2.21",
        indent(containers),
        indent(&statuses)
    )
}

pub(super) fn new_resource(ns: &str) -> String {
    format!(
        "# You can create any Kubernetes resource here
# Common examples:
# - ConfigMap, Secret, Service, Deployment, StatefulSet, DaemonSet
# - Ingress, NetworkPolicy, PersistentVolumeClaim
# - ServiceAccount, Role, RoleBinding
#
# Tip: Delete these comments and start with your resource definition
# Press Cmd+S (or Ctrl+S) to create the resource

apiVersion: v1
kind: ConfigMap
metadata:
  name: my-config
  namespace: {ns}
data:
  key: value

---
# You can also create multiple resources at once by separating with ---
# apiVersion: v1
# kind: Service
# metadata:
#   name: my-service
#   namespace: {ns}
# spec:
#   selector:
#     app: my-app
#   ports:
#   - port: 80
#     targetPort: 8080"
    )
}

#[derive(Clone, Debug)]
pub struct Template {
    pub kind: String,
    pub api: String,
    namespaced: bool,
}
impl Template {
    fn from_resource(r: &Value) -> Option<Self> {
        if !list(r, "verbs").iter().any(|v| v == "create") || val(r, "name").contains('/') {
            return None;
        }
        let kind = val(r, "kind");
        let (g, v) = val(r, "apiVersion")
            .split_once('/')
            .unwrap_or(("", val(r, "apiVersion")));
        let group = r["group"].as_str().filter(|s| !s.is_empty()).unwrap_or(g);
        let version = r["version"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(if v.is_empty() { "v1" } else { v });
        if kind.is_empty()
            || [kind, group, version].iter().any(|part| {
                !part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                    || *part == ".."
                    || *part == "."
            })
        {
            return None;
        }
        Some(Self {
            kind: kind.into(),
            api: if group.is_empty() {
                version.into()
            } else {
                format!("{group}/{version}")
            },
            namespaced: r["namespaced"] != false,
        })
    }
    fn basic(&self) -> String {
        let ns = if self.namespaced {
            "  namespace: default\n"
        } else {
            ""
        };
        format!(
            "apiVersion: {}\nkind: {}\nmetadata:\n  name: <Fill here>\n{ns}spec:\n  # Fill in the resource fields here\n",
            self.api, self.kind
        )
    }
}
impl Workspace {
    pub fn yaml_resources(&mut self) {
        if self.panel.page != Create || self.panel.pending.is_some() {
            return;
        }
        let f = &mut self.panel;
        f.yaml.choosing = !f.yaml.choosing;
        f.yaml.find = false;
        f.yaml.preview = false;
        f.yaml.diff = DiffState::default();
        if !f.yaml.choosing || !f.yaml.catalog.is_empty() {
            return;
        }
        if self.demo {
            f.yaml.catalog = resources::ALL
                .iter()
                .map(|k| Template {
                    kind: k.3.into(),
                    api: if k.2.is_empty() {
                        "v1".into()
                    } else {
                        format!("{}/v1", k.2)
                    },
                    namespaced: k.3 != "Node",
                })
                .collect();
            f.yaml.catalog.sort_by(|a, b| a.kind.cmp(&b.kind));
            return;
        }
        let path = format!("cluster/api-resources?cluster={}", enc(&f.cluster));
        self.dispatch(Stage::Read, path, None);
    }
    pub fn yaml_template(&mut self, i: usize) {
        let f = &mut self.panel;
        if f.page != Create || !f.yaml.choosing || f.pending.is_some() {
            return;
        }
        let Some(t) = f.yaml.catalog.get(i).cloned() else {
            return;
        };
        let (group, version) = t.api.split_once('/').unwrap_or(("_", &t.api));
        let path = format!(
            "cluster/resource-schema/{}/{}/{}?cluster={}",
            enc(group),
            enc(version),
            enc(&t.kind),
            enc(&f.cluster)
        );
        if self.demo {
            let basic = t.basic();
            f.yaml.requested = Some(t);
            self.yaml_resource_response(Ok(json!({"template":basic})));
        } else {
            self.dispatch(Stage::Read, path, None);
            if self.panel.pending.is_some() {
                self.panel.yaml.requested = Some(t);
            }
        }
    }
    pub(super) fn yaml_resource_response(&mut self, res: Response) {
        let f = &mut self.panel;
        if let Some(t) = f.yaml.requested.take() {
            let template = res
                .as_ref()
                .ok()
                .and_then(|v| v["template"].as_str())
                .filter(|s| !s.trim().is_empty());
            let fallback = t.basic();
            // Make replacing a draft a single undo step, as with a paste.
            f.doc.set_selection(0, f.doc.text.len());
            f.doc.insert(template.unwrap_or(&fallback));
            f.doc.set_caret(0);
            f.yaml.collapsed.clear();
            f.yaml.choosing = false;
            f.yaml.selected = format!("{}  {}", t.kind, t.api);
            self.yaml_changed();
            if template.is_none() {
                self.panel.error = "Schema unavailable. Using a basic template.".into();
            }
            return;
        }
        match res {
            Ok(v) => {
                f.yaml.catalog = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Template::from_resource)
                    .collect();
                f.yaml
                    .catalog
                    .sort_by(|a, b| (&a.kind, &a.api).cmp(&(&b.kind, &b.api)));
                f.yaml
                    .catalog
                    .dedup_by(|a, b| a.kind == b.kind && a.api == b.api);
            }
            Err(msg) => {
                f.error = msg;
                f.yaml.choosing = false;
            }
        }
    }
}

#[cfg(test)]
mod workflow_tests {
    use super::*;
    use crate::tests::{click, input, settle};
    use rune::{Env, Runtime};

    fn setup(page: Page) -> Runtime<Workspace> {
        let mut s = Workspace::default();
        fixture::open(&mut s, "detail", true);
        s.open_panel(page);
        let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        rt
    }

    #[test]
    fn yaml_dock_search_preview_discard_refresh() {
        let mut rt = setup(Edit);
        let original = rt.state.panel.original.clone();
        assert_eq!(rt.state.panel.doc.focus, 0);
        assert!(original.starts_with("name: checkout-api"));
        assert!(original.contains("creationTimestamp: '2026-12-19T13:08:30.000Z'"));
        assert_eq!(original.split('\n').count(), 66);
        click(&mut rt, "yaml-open-find");
        input(&mut rt, "yaml-find", "checkout:2.8");
        input(&mut rt, "yaml-replacement", "checkout:2.9");
        click(&mut rt, "yaml-next");
        assert_eq!(rt.state.panel.doc.selected(), "checkout:2.8");
        click(&mut rt, "yaml-replace-all");
        let draft = rt.state.panel.doc.text.clone();
        assert!(draft.contains("checkout:2.9"));
        assert!(!draft.contains("checkout:2.8"));
        click(&mut rt, "yaml-diff");
        assert!(rt.state.panel.yaml.preview);
        click(&mut rt, "yaml-diff");
        assert_eq!(rt.state.panel.doc.text, draft);
        click(&mut rt, "panel-refresh");
        assert_eq!(rt.state.panel.confirm, Some(Confirm::Reload));
        click(&mut rt, "confirm");
        assert_eq!(rt.state.panel.doc.text, original);
        assert_eq!(rt.state.operation_id, 0);
    }

    #[test]
    fn yaml_catalog_filters_templates_and_preserves_undo() {
        let mut rt = setup(Create);
        let original = rt.state.panel.doc.text.clone();
        check(&original).unwrap();
        click(&mut rt, "yaml-resources");
        input(&mut rt, "yaml-kind-filter", "Deployment");
        let i = rt
            .state
            .panel
            .yaml
            .catalog
            .iter()
            .position(|t| t.kind == "Deployment")
            .unwrap();
        click(&mut rt, &format!("yaml-template-{i}"));
        assert!(rt.state.panel.doc.text.contains("kind: Deployment"));
        assert!(rt.state.panel.dirty());
        rt.update(|s, _| {
            s.panel.doc.undo();
        });
        assert_eq!(rt.state.panel.doc.text, original);
        assert_eq!(rt.state.operation_id, 0);
    }

    #[test]
    fn yaml_resource_schemas_filter_subresources_and_readonly_verbs() {
        let mut s = Workspace::default();
        s.panel.page = Create;
        s.yaml_resource_response(Ok(json!([
            {"kind":"Node","verbs":["list"]},
            {"kind":"Scale","name":"deployments/scale","verbs":["create"]},
            {"kind":"Service","name":"services","apiVersion":"v1","verbs":["list","create"]},
            {"kind":"Foo","name":"foos","apiVersion":"sample.net/v1alpha1","namespaced":false,"verbs":["create"]}
        ])));
        let choices = &s.panel.yaml.catalog;
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].api, "sample.net/v1alpha1");
        assert!(!choices[0].basic().contains("namespace:"));
        assert_eq!(choices[1].api, "v1");
        s.panel.yaml.requested = Some(choices[0].clone());
        s.yaml_resource_response(Ok(json!({"template":"kind: Foo\nspec:\n  replicas: 3\n"})));
        assert!(s.panel.doc.text.contains("replicas: 3"));
        assert!(s.panel.yaml.diagnostic.is_none());
    }
}
