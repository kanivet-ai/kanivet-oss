//! Explicit location management. The native Ask runner never receives a
//! checkout, a file attachment, or authority to run an agent in a folder.
use super::*;
use spaces_model::{Review, View};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Closed,
    Locations,
    Picker,
    Add,
    Remove,
    Review,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    Locations,
    Add,
    Remove,
    Picker,
    Locate,
    Changes,
    Preview,
}

#[derive(Default)]
pub struct State {
    pub screen: Screen,
    pub locations: Vec<Value>,
    pub suggestions: Vec<Value>,
    pub candidates: Vec<Value>,
    pub candidate: Value,
    pub chosen: String,
    pub remote: TextEdit,
    pub charts: TextEdit,
    pub error: String,
    pub note: String,
    pub review: Review,
    pub preexisting: BTreeSet<String>,
    // Optional manual comparison for projects with no agent chat attached.
    // Hold only paths and branch. Never copy file bodies into the baseline.
    pub baseline: Option<(String, BTreeSet<String>)>,
    pending: Option<(u64, Read)>,
    cluster: String,
    hints: Value,
    selected: Option<(String, String)>,
}

fn local(t: &Value) -> bool {
    let cwd = val(t, "cwd");
    val(t, "machine").is_empty()
        && val(t, "address").strip_prefix('t').is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
        && std::path::Path::new(cwd).is_absolute()
        && std::path::Path::new(cwd).file_name().is_some()
        && !cwd.contains(['\n', '\r', '\0'])
}

impl State {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn open(&self) -> bool {
        self.screen != Screen::Closed
    }
    pub fn toggle_baseline(&mut self) {
        if self.screen != Screen::Review || self.busy() || !self.error.is_empty() {
            return;
        }
        self.baseline = if self.baseline.is_some() {
            None
        } else {
            Some((
                self.review.branch.clone(),
                self.review.entries.iter().map(|e| e.path.clone()).collect(),
            ))
        };
    }
    pub fn selected(&self) -> Option<&Value> {
        self.locations
            .iter()
            .find(|l| l["path"] == self.chosen && !self.chosen.is_empty())
    }
    pub fn suggestion(&self, path: &str) -> Option<&Value> {
        self.suggestions
            .iter()
            .find(|s| s["location"]["path"] == path)
    }
    fn saved(&mut self, data: &Value, op: Read) {
        self.screen = Screen::Locations;
        self.locations = list(data, "locations").to_vec();
        self.suggestions = list(data, "suggestions").to_vec();
        let suggestions = &self.suggestions;
        self.locations.sort_by_key(|l| {
            suggestions
                .iter()
                .position(|s| s["location"]["path"] == l["path"])
                .unwrap_or(usize::MAX)
        });
        if op == Read::Add {
            self.chosen = val(&self.candidate, "cwd").into();
            self.note = "Saved location.".into()
        } else if op == Read::Remove {
            self.note = "Forgot the location. The project folder is unchanged.".into()
        }
        if self.selected().is_none() {
            self.chosen = self
                .locations
                .first()
                .filter(|l| self.locations.len() == 1 || self.suggestion(val(l, "path")).is_some())
                .map(|l| val(l, "path").to_owned())
                .unwrap_or_default();
        }
        self.candidate = Value::Null;
        self.candidates.clear();
        self.charts = TextEdit::default();
        self.remote = TextEdit::default();
    }
    pub fn back(&mut self) {
        if let Some((_, Read::Add | Read::Remove)) = self.pending {
            return;
        }
        self.pending = None;
        self.note.clear();
        self.error.clear();
        self.screen = match self.screen {
            Screen::Locations | Screen::Closed => Screen::Closed,
            Screen::Add => Screen::Picker,
            _ => Screen::Locations,
        };
        self.candidate = Value::Null;
        self.review = Review::default();
        self.preexisting.clear();
        self.baseline = None;
        self.selected = None;
        if self.screen != Screen::Picker {
            self.candidates.clear()
        }
    }
    pub fn choose_candidate(&mut self, n: usize) {
        if self.busy() || self.screen != Screen::Picker {
            return;
        }
        let Some(t) = self.candidates.get(n) else {
            return;
        };
        if !local(t) {
            return;
        }
        self.candidate = t.clone();
        let old = self.locations.iter().find(|v| v["path"] == t["cwd"]);
        self.remote = TextEdit::new(
            old.and_then(|v| v["remotes"][0].as_str())
                .unwrap_or_default(),
        );
        self.charts = TextEdit::new(
            old.map(|v| {
                list(v, "charts")
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        );
        self.screen = Screen::Add;
    }
    pub fn forget(&mut self, n: usize) {
        if self.busy() || self.screen != Screen::Locations {
            return;
        }
        let Some(location) = self.locations.get(n) else {
            return;
        };
        self.candidate = location.clone();
        self.screen = Screen::Remove;
    }
    fn request(&self, op: Read) -> Option<(&'static str, Option<Value>)> {
        let r = &self.review;
        let endpoint = "workspace/code";
        match op {
            Read::Locations => Some((endpoint, Some(json!({"op":"list","hints":self.hints})))),
            Read::Picker | Read::Locate => Some(("workspace/spaces", None)),
            Read::Add if self.screen == Screen::Add && local(&self.candidate) => Some((
                endpoint,
                Some(json!({
                    "op":"add","confirm":true,"hints":self.hints,"address":self.candidate["address"],
                    "path":self.candidate["cwd"],"remote":self.remote.text.trim(),"charts":self.charts.text.trim()
                })),
            )),
            Read::Remove
                if self.screen == Screen::Remove && self.locations.contains(&self.candidate) =>
            {
                Some((
                    endpoint,
                    Some(json!({
                        "op":"remove","confirm":true,"hints":self.hints,"path":self.candidate["path"]
                    })),
                ))
            }
            Read::Changes | Read::Preview
                if self.screen == Screen::Review
                    && self.selected().is_some()
                    && r.cwd == self.chosen
                    && r.root == self.chosen
                    && !r.address.is_empty() =>
            {
                let mut payload =
                    json!({"address":r.address,"cwd":r.cwd,"root":r.root,"view":"working"});
                if op == Read::Preview {
                    let entry = r.selected_entry()?;
                    payload["view"] = json!("diff");
                    payload["group"] = json!(entry.group);
                    payload["file"] = json!(entry.path);
                }
                Some(("workspace/spaces/review", Some(payload)))
            }
            _ => None,
        }
    }
}

fn hints(s: &Workspace) -> Value {
    let f = &s.panel;
    let mut hints = json!({"names":[f.name()]});
    let Some(Ok(detail)) = &s.inspected().detail else {
        return hints;
    };
    let meta = &detail["metadata"];
    if f.name().is_empty()
        || meta["name"] != f.name()
        || val(meta, "namespace") != f.ns()
        || detail["kind"] != f.kind()
        || s.inspected().current().cluster != f.cluster
    {
        return hints;
    }
    let labels = &meta["labels"];
    if let Some(chart) = labels["helm.sh/chart"].as_str() {
        let base = chart
            .match_indices('-')
            .find_map(|(i, _)| {
                chart[i + 1..]
                    .starts_with(|c: char| c.is_ascii_digit())
                    .then_some(&chart[..i])
            })
            .unwrap_or(chart);
        hints["charts"] = json!([base]);
    }
    if let Some(app) = labels["argocd.argoproj.io/instance"].as_str() {
        hints["names"] = json!([f.name(), app]);
    }
    // Never forward embedded URL credentials, headers, query strings, manifests or paths.
    if let Some(url) = detail["spec"]["source"]["repoURL"]
        .as_str()
        .filter(|v| v.starts_with("https://") && !v.contains(['@', '?', '#']))
    {
        hints["repoUrls"] = json!([url]);
        hints["manager"] = json!("Argo CD");
    }
    hints
}

impl Workspace {
    pub fn code_state(&self) -> &State {
        if self.mcp.open {
            &self.mcp.code
        } else {
            &self.panel.code
        }
    }
    pub fn code_mut(&mut self) -> &mut State {
        if self.mcp.open {
            &mut self.mcp.code
        } else {
            &mut self.panel.code
        }
    }
    pub fn code_open(&mut self) {
        if self.code_state().busy() || (!self.mcp.open && !matches!(self.panel.page, Chat | Spaces))
        {
            return;
        }
        let hints = if self.mcp.open {
            Value::Null
        } else {
            hints(self)
        };
        let cluster = self.desk.current().cluster.clone();
        let c = self.code_mut();
        c.screen = Screen::Locations;
        c.cluster = cluster;
        c.hints = hints;
        c.note.clear();
        self.code_send(Read::Locations)
    }
    pub fn code_picker(&mut self) {
        if self.code_state().screen != Screen::Locations || self.code_state().busy() {
            return;
        }
        let c = self.code_mut();
        c.screen = Screen::Picker;
        c.note.clear();
        c.candidates.clear();
        self.code_send(Read::Picker)
    }
    pub fn code_confirm(&mut self) {
        match self.code_state().screen {
            Screen::Add => self.code_send(Read::Add),
            Screen::Remove => self.code_send(Read::Remove),
            _ => {}
        }
    }
    pub fn code_review(&mut self, n: usize) {
        let c = self.code_mut();
        if c.busy() || c.screen != Screen::Locations {
            return;
        }
        let Some(location) = c.locations.get(n) else {
            return;
        };
        c.chosen = val(location, "path").to_owned();
        if c.chosen.is_empty() {
            return;
        }
        c.screen = Screen::Review;
        c.note.clear();
        self.code_refresh()
    }
    pub fn code_refresh(&mut self) {
        let c = self.code_mut();
        if c.busy() || c.screen != Screen::Review || c.selected().is_none() {
            return;
        }
        c.selected = c
            .review
            .selected_entry()
            .map(|e| (e.path.clone(), e.group.to_owned()));
        let unified = c.review.unified;
        c.review = Review::default();
        c.review.unified = unified;
        c.preexisting.clear();
        c.note.clear();
        self.code_send(Read::Locate)
    }
    pub fn code_preview(&mut self, n: usize) {
        let c = self.code_mut();
        if c.busy() || c.screen != Screen::Review || n >= c.review.entries.len() {
            return;
        }
        c.review.reset_selection();
        c.review.selected = Some(n);
        self.code_send(Read::Preview)
    }
    fn code_send(&mut self, op: Read) {
        let c = self.code_state();
        if c.busy() {
            return;
        }
        let Some((path, body)) = c.request(op) else {
            return;
        };
        if self.demo {
            let c = self.code_mut();
            if op == Read::Locations {
                c.saved(&Value::Null, op)
            }
            c.error =
                "Code locations and project files are unavailable in the offline demo.".into();
            return;
        }
        if !self.desk.ready || self.desk.tx.is_none() || self.desk.current().cluster != c.cluster {
            self.code_mut().error =
                "The workspace connection changed. Reopen code locations.".into();
            return;
        }
        self.operation_id += 1;
        let id = self.operation_id;
        let c = self.code_mut();
        c.pending = Some((id, op));
        c.error.clear();
        self.desk.send(Request::Operation(id, path.into(), body));
    }
    pub fn code_response(&mut self, id: u64, res: &Response) -> bool {
        let settings = self.mcp.code.pending.is_some_and(|(key, _)| key == id);
        let c = if settings {
            &mut self.mcp.code
        } else {
            &mut self.panel.code
        };
        let Some((token, op)) = c.pending else {
            return false;
        };
        if token != id {
            return false;
        }
        c.pending = None;
        if c.cluster != self.desk.current().cluster
            || (!settings
                && (!matches!(self.panel.page, Chat | Spaces) || self.panel.cluster != c.cluster))
        {
            *c = Default::default();
            return true;
        }
        let data = match res {
            Err(e) => {
                c.error = e.clone();
                return true;
            }
            Ok(v) => v,
        };
        let mut next = None;
        match op {
            Read::Locations | Read::Add | Read::Remove => {
                if !data["locations"].is_array() {
                    c.error = "Invalid location response.".into();
                    return true;
                }
                c.saved(data, op)
            }
            Read::Picker => {
                let mut seen = BTreeSet::new();
                c.candidates = list(data, "terminals")
                    .iter()
                    .filter(|v| local(v) && seen.insert(val(v, "cwd")))
                    .map(|t| json!({"address":t["address"],"cwd":t["cwd"],"machine":""}))
                    .collect()
            }
            Read::Locate => {
                let Some(t) = list(data, "terminals")
                    .iter()
                    .find(|t| local(t) && t["cwd"] == c.chosen)
                else {
                    c.error="No local Space is open at this location. Open the checkout in Spaces and refresh.".into();
                    return true;
                };
                c.review.address = val(t, "address").into();
                c.review.cwd = c.chosen.clone();
                c.review.root = c.chosen.clone();
                c.review.view = View::Working;
                next = Some(Read::Changes);
            }
            Read::Changes | Read::Preview => {
                let r = &mut c.review;
                if data["root"] != r.root || r.root != c.chosen {
                    c.error = "The checkout changed. Reopen the review.".into();
                    return true;
                }
                if op == Read::Changes {
                    if !data["status"].is_string() {
                        c.error = "Missing working tree status.".into();
                        return true;
                    }
                    r.list(data);
                    if c.baseline
                        .as_ref()
                        .is_some_and(|(branch, _)| branch != &r.branch)
                    {
                        c.baseline = None;
                        c.note = "The branch changed. Cleared the saved file list.".into();
                    }
                    if !r.entries.is_empty() {
                        let selected = c
                            .selected
                            .take()
                            .and_then(|(path, group)| {
                                r.entries
                                    .iter()
                                    .position(|e| e.path == path && group == e.group)
                            })
                            .unwrap_or(0);
                        r.selected = Some(selected);
                        next = Some(Read::Preview)
                    }
                    if !settings {
                        let work = &self.panel.data["chat"]["code"];
                        if work["repo"] == c.chosen {
                            c.preexisting = ["dirtyAtStart", "untrackedAtStart"]
                                .into_iter()
                                .flat_map(|key| list(work, key))
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        }
                    }
                } else if let Some(entry) = r.selected_entry() {
                    let path = entry.path.clone();
                    r.preview.load(View::Working, &path, data, r.unified);
                }
            }
        }
        if let Some(op) = next {
            if settings == self.mcp.open {
                self.code_send(op)
            } else {
                self.panel.code.error = "Return to the review and refresh.".into()
            }
        }
        true
    }
    pub fn code_prepare(&mut self) {
        let f = &mut self.panel;
        if f.page != Chat
            || f.fix_mode != Some(FixMode::Code)
            || f.pending.is_some()
            || f.cluster != self.desk.current().cluster
            || f.code.busy()
        {
            return;
        }
        let Some(folder) = f.code.selected() else {
            return;
        };
        let name = val(folder, "name");
        let question = format!(
            "{}\n\nSuggest a change for the {name} project. Explain which files I should review and provide a patch for me to inspect. You have no access to my checkout.",
            f.first.text.trim()
        );
        f.first = TextEdit::new(question);
        f.fix_mode = None;
        f.chat_preview = false;
        f.code = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_requires_confirmed_local_space_selection() {
        let mut c = State {
            screen: Screen::Picker,
            candidates: vec![
                json!({"address":"server/t2","machine":"server","cwd":"/sample/repo"}),
                json!({"address":"t3","machine":"","cwd":"/sample/repo"}),
            ],
            ..Default::default()
        };
        c.choose_candidate(0);
        assert!(c.request(Read::Add).is_none());
        c.choose_candidate(1);
        assert_eq!(c.screen, Screen::Add);
        c.charts = TextEdit::new("web, api");
        let (endpoint, Some(request)) = c.request(Read::Add).unwrap() else {
            panic!("missing mapping")
        };
        assert_eq!(endpoint, "workspace/code");
        assert_eq!(request["confirm"], true);
        assert_eq!(request["address"], "t3");
        assert_eq!(request["path"], "/sample/repo");
        assert_eq!(request["charts"], "web, api");
        c.back();
        assert!(c.request(Read::Add).is_none());
        assert!(c.request(Read::Remove).is_none());
    }
    #[test]
    fn suggestions_rank_without_losing_a_manual_choice() {
        let data = json!({"locations":[{"path":"/sample/a","name":"a"},{"path":"/sample/b","name":"b"}],
            "suggestions":[{"location":{"path":"/sample/b"},"score":100,"reason":"matched"}]});
        let mut c = State::default();
        c.saved(&data, Read::Locations);
        assert_eq!(c.locations[0]["name"], "b");
        assert_eq!(c.chosen, "/sample/b");
        c.chosen = "/sample/a".into();
        c.saved(&data, Read::Locations);
        assert_eq!(c.chosen, "/sample/a");
        c.forget(0);
        assert_eq!(
            c.request(Read::Remove).unwrap().1.unwrap()["path"],
            "/sample/b"
        );
        c.back();
        assert!(c.request(Read::Remove).is_none());
        assert_eq!(c.locations.len(), 2);
    }
}
