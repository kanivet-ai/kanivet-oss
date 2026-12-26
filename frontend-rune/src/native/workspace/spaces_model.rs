//! Ephemeral repository review state. Never persist checkout or document data.
use super::{Page, Stage, TextEdit, Value, Workspace, json, val};
use rune_kit::diff::{DiffMode, DiffState, FileDiff, LineKind, LineRef, Side};
use std::collections::{BTreeMap, BTreeSet};
#[path = "spaces_preview.rs"]
pub mod files;

#[derive(Default)]
pub struct SessionState {
    // Editing the field must not move the selection before Enter.
    pub draft: TextEdit,
    pub menu: bool,
}

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub enum View {
    #[default]
    Closed,
    Files,
    Working,
    History,
    Commit,
    Github,
    Suggestions,
}
impl View {
    pub fn key(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Working => "working",
            Self::History => "history",
            Self::Commit => "commit",
            Self::Github => "github",
            Self::Suggestions => "suggestions",
            Self::Closed => "closed",
        }
    }
}

#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub path: String,
    pub status: String,
    pub group: &'static str,
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub enum GitHubRead {
    #[default]
    Origin,
    Account,
    Pulls,
    Files,
}

#[derive(Default)]
pub struct GitHub {
    pub read: GitHubRead,
    pub repo: String,
    pub login: String,
    pub pulls: Option<Vec<Value>>,
    pub selected: Option<usize>,
    pub files: Vec<Value>,
    pub total: usize,
    pub file: Option<usize>,
}

impl GitHub {
    pub fn pull(&self) -> Option<&Value> {
        self.selected.and_then(|idx| self.pulls.as_ref()?.get(idx))
    }
    fn receive(&mut self, data: &Value) -> Result<(), String> {
        let repo = val(data, "repository");
        let login = val(data, "login");
        if repo.is_empty() || (!self.repo.is_empty() && self.repo != repo) {
            return Err("The repository changed. Reopen GitHub.".into());
        }
        if self.read != GitHubRead::Origin
            && (login.is_empty() || (!self.login.is_empty() && self.login != login))
        {
            return Err("The active GitHub account changed. Reconnect before reviewing.".into());
        }
        match self.read {
            GitHubRead::Origin => self.repo = repo.to_owned(),
            GitHubRead::Account => self.login = login.to_owned(),
            GitHubRead::Pulls => {
                self.pulls = Some(
                    data["pulls"]
                        .as_array()
                        .ok_or("Missing pull request list.")?
                        .clone(),
                );
            }
            GitHubRead::Files => {
                let expected = self.pull().ok_or("No pull request selected.")?;
                if data["pull"] != expected["number"]
                    || data["sha"] != expected["sha"]
                    || val(data, "sha").is_empty()
                {
                    return Err("The pull request changed. Refresh the list.".into());
                }
                self.files = data["files"]
                    .as_array()
                    .ok_or("Missing changed files.")?
                    .clone();
                self.total = data["count"].as_u64().unwrap_or(0) as usize;
                self.file = (!self.files.is_empty()).then_some(0);
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Review {
    pub github: GitHub,
    pub view: View,
    pub address: String,
    pub cwd: String,
    pub root: String,
    pub branch: String,
    pub entries: Vec<Entry>,
    pub expanded: BTreeSet<String>,
    pub filter: TextEdit,
    pub selected: Option<usize>,
    /// Indices belong to one immutable comparison. A staged and unstaged
    /// change at the same path are separate entries. Never persist these.
    pub viewed: BTreeSet<usize>,
    pub preferred: Option<usize>,
    pub previous_filter: Option<TextEdit>,
    pub list_width: f32,
    pub comparison_width: f32,
    pub files_width: f32,
    pub manual_layout: bool,
    pub title: String,
    pub commit: String,
    pub hidden: bool,
    pub cursor: usize,
    pub revisions: Vec<[String; 4]>,
    pub preview: Preview,
    pub wrap_override: Option<bool>,
    pub unified: bool,
    pub suggestions: Vec<Value>,
    pub dismissed: BTreeSet<String>,
    waiting: bool,
}

#[derive(Default)]
pub struct Preview {
    pub image: Option<rune::Image>,
    pub size: Option<u64>,
    pub notice: String,
    pub partial_patch: bool,
    pub text: String,
    pub source: bool,
    pub wrap: bool,
    pub query: TextEdit,
    pub find: bool,
    pub line: usize,
    pub diff: DiffState,
    pub changes: Vec<LineRef>,
    pub position: Option<usize>,
    pub additions: usize,
    pub deletions: usize,
}

impl Preview {
    pub fn search(&self) -> Vec<usize> {
        let q = self.query.text.to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        self.text
            .lines()
            .enumerate()
            .filter_map(|(i, l)| l.to_lowercase().contains(&q).then_some(i))
            .collect()
    }
    pub fn markdown(&self, path: &str) -> bool {
        files::language(path) == "Markdown"
            && self.text.encode_utf16().take(200_000).count() < 200_000
    }
    pub fn mode(&mut self, unified: bool) {
        self.diff.set_mode(if unified {
            DiffMode::Unified
        } else {
            DiffMode::Split
        });
    }
    pub(super) fn load(&mut self, view: View, path: &str, v: &Value, unified: bool) {
        self.size = v["size"].as_u64();
        self.notice = val(v, "notice").to_owned();
        if !self.notice.is_empty() {
            return;
        }
        let (old, new) = if let Some(text) = v["text"].as_str() {
            (String::new(), text.to_owned())
        } else if let Some(patch) = v["patch"].as_str() {
            match sides(patch) {
                Ok(pair) => pair,
                Err(msg) => {
                    self.notice = msg;
                    return;
                }
            }
        } else {
            self.notice = "No file preview available".into();
            return;
        };
        if view == View::Files {
            self.wrap = matches!(files::language(path), "Markdown" | "Plain text");
            self.text = new;
            return;
        }
        self.display_diff(FileDiff::from_texts(path, &old, &new), unified);
    }

    /// The GitHub response is a sparse unified patch, not two complete files.
    /// Keep hunk offsets intact. Assign filenames *after* parsing, so even a
    /// path containing a newline cannot introduce a second file or hunk.
    fn pull_patch(&mut self, file: &Value, unified: bool) {
        let path = val(file, "filename");
        let patch = val(file, "patch");
        if patch.is_empty() {
            self.notice = "GitHub did not provide a text patch for this file.".into();
        } else if !patch.starts_with("@@ ") {
            self.notice = "Unsupported pull request patch.".into();
        } else {
            let mut parsed = rune_kit::diff::parse(&format!("--- a/source\n+++ b/source\n{patch}"));
            if parsed.len() != 1 || parsed[0].hunks.is_empty() {
                self.notice = "Unsupported pull request patch.".into();
            } else {
                let mut diff = parsed.remove(0);
                let before = val(file, "previous_filename");
                let previous = if before.is_empty() { path } else { before };
                diff.old_path = (file["status"] != "added").then(|| previous.to_owned());
                diff.new_path = (file["status"] != "removed").then(|| path.to_owned());
                self.display_diff(diff, unified);
            }
        }
        // GitHub may omit lines from a large patch. Display its authoritative
        // totals, not a count of the subset returned in this preview.
        let visible = (self.additions, self.deletions);
        if let Some(n) = file["additions"].as_u64() {
            self.additions = n as usize;
        }
        if let Some(n) = file["deletions"].as_u64() {
            self.deletions = n as usize;
        }
        self.partial_patch =
            !self.changes.is_empty() && visible != (self.additions, self.deletions);
    }

    fn display_diff(&mut self, diff: FileDiff, unified: bool) {
        for h in &diff.hunks {
            let mut in_change = false;
            for l in &h.lines {
                let target = match (l.kind, l.old, l.new) {
                    (LineKind::Added, _, Some(n)) => {
                        self.additions += 1;
                        Some(LineRef::new(Side::New, n))
                    }
                    (LineKind::Removed, Some(n), _) => {
                        self.deletions += 1;
                        Some(LineRef::new(Side::Old, n))
                    }
                    _ => None,
                };
                if !in_change && let Some(line) = target {
                    self.changes.push(line)
                }
                in_change = target.is_some();
            }
        }
        if self.changes.is_empty() {
            self.notice = "No text changes".into();
            return;
        }
        self.diff = DiffState::new(vec![diff]);
        self.mode(unified);
    }
}

// Git sends one whole-file hunk (-U1000000). A no-newline marker applies
// only to the side(s) of the preceding line, including an unchanged line.
fn sides(patch: &str) -> Result<(String, String), String> {
    let (mut original, mut modified) = (String::new(), String::new());
    let mut previous = b' ';
    let mut started = false;
    for line in patch.split_terminator('\n') {
        if line.starts_with("@@ ") {
            started = true;
            continue;
        }
        if !started {
            if line.starts_with("Binary files ") {
                return Err("Binary file".into());
            }
            if line.starts_with("new file mode 120") {
                return Err("Only regular project files can be previewed.".into());
            }
            continue;
        }
        let code = line.as_bytes().first().copied().unwrap_or_default();
        if code == b'\\' {
            if previous != b'+' {
                original.pop();
            }
            if previous != b'-' {
                modified.pop();
            }
            continue;
        }
        if matches!(code, b' ' | b'-') {
            original.push_str(&line[1..]);
            original.push('\n');
        }
        if matches!(code, b' ' | b'+') {
            modified.push_str(&line[1..]);
            modified.push('\n');
        }
        previous = code;
    }
    if !started && !patch.lines().any(|l| l.starts_with("new file mode 100")) {
        return Err("No text changes".into());
    }
    Ok((original, modified))
}

fn status_entries(status: &str) -> (String, Vec<Entry>) {
    let mut records = status.split('\0');
    let header = records.next().unwrap_or_default().trim_start_matches("## ");
    let branch = header
        .strip_prefix("No commits yet on ")
        .or_else(|| header.strip_prefix("Initial commit on "))
        .unwrap_or(header);
    let mut rows = Vec::new();
    for line in records {
        let Some(file) = line.get(3..).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(code) = line.get(..2).filter(|s| s.is_ascii()) else {
            continue;
        };
        let mut add = |c: &str, group| {
            rows.push(Entry {
                path: file.into(),
                status: c.into(),
                group,
            })
        };
        if matches!(code, "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU") {
            add("U", "conflict");
            continue;
        }
        let (index, work) = code.split_at(1);
        if index != " " && index != "?" {
            add(index, "staged");
        }
        if work != " " {
            add(work, if work == "?" { "untracked" } else { "working" });
        }
    }
    (branch.to_owned(), rows)
}

impl Review {
    pub fn reset_comparison(&mut self) {
        self.reset_selection();
        self.viewed.clear();
        self.entries.clear();
        self.preferred = None;
        self.hidden = false;
        self.cursor = 0;
        self.branch.clear();
    }

    pub fn return_to_list(&mut self) {
        self.reset_comparison();
        self.filter = self.previous_filter.take().unwrap_or_default();
        if self.view == View::Github {
            self.github.selected = None;
            self.github.files.clear();
            self.github.file = None;
            self.github.total = 0;
            self.github.read = GitHubRead::Pulls;
        } else if self.view == View::Commit {
            self.view = View::History;
            self.commit.clear();
            self.title.clear();
        }
    }

    pub fn active_match(&self, ids: &[usize]) -> Option<usize> {
        self.preferred
            .filter(|id| ids.contains(id))
            .or_else(|| ids.first().copied())
    }

    fn pull_entries(&mut self) {
        self.entries = self
            .github
            .files
            .iter()
            .map(|f| Entry {
                path: val(f, "filename").into(),
                group: "pull",
                status: match val(f, "status") {
                    "added" => "A",
                    "removed" => "D",
                    "renamed" => "R",
                    "copied" => "C",
                    "modified" | "changed" => "M",
                    _ => "?",
                }
                .into(),
            })
            .collect();
        if let Some(pr) = self.github.pull() {
            self.branch = format!("{} → {}", val(pr, "head"), val(pr, "base"));
        }
    }

    pub fn is_open(&self) -> bool {
        self.view != View::Closed
    }
    pub fn accepts_result(&self) -> bool {
        self.waiting
    }
    pub fn matches(&self) -> Vec<usize> {
        let q = self.filter.text.trim().to_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(n, f)| f.path.to_lowercase().contains(&q).then_some(n))
            .collect()
    }
    pub fn selected_entry(&self) -> Option<&Entry> {
        self.selected.and_then(|n| self.entries.get(n))
    }
    pub fn reset_selection(&mut self) {
        self.selected = None;
        self.preview = Default::default();
    }
    pub fn close(&mut self) {
        *self = Self {
            dismissed: std::mem::take(&mut self.dismissed),
            ..Default::default()
        };
    }
    pub(super) fn list(&mut self, value: &Value) {
        self.entries.clear();
        match self.view {
            View::Files | View::Working => {
                let (branch, mut changes) = status_entries(val(value, "status"));
                self.branch = branch;
                if self.view == View::Files {
                    let mut files: BTreeMap<_, _> = val(value, "tracked")
                        .split('\0')
                        .filter(|s| !s.is_empty())
                        .map(|s| (s.to_owned(), String::new()))
                        .collect();
                    for c in changes {
                        if c.status == "D" {
                            files.remove(&c.path);
                        } else {
                            files.insert(c.path, c.status);
                        }
                    }
                    self.entries = files
                        .into_iter()
                        .map(|(path, status)| Entry {
                            path,
                            status,
                            group: "file",
                        })
                        .collect();
                } else {
                    changes.sort_by_key(|r| match r.group {
                        "conflict" => 0,
                        "staged" => 1,
                        "working" => 2,
                        _ => 3,
                    });
                    self.entries = changes;
                }
            }
            View::History => {
                self.revisions = val(value, "history")
                    .split('\0')
                    .collect::<Vec<_>>()
                    .chunks_exact(4)
                    .map(|row| std::array::from_fn(|i| row[i].to_owned()))
                    .collect();
            }
            View::Commit => {
                self.entries = val(value, "commit")
                    .split('\0')
                    .collect::<Vec<_>>()
                    .chunks_exact(2)
                    .filter(|f| !f[1].is_empty())
                    .map(|f| Entry {
                        status: f[0].into(),
                        path: f[1].into(),
                        group: "commit",
                    })
                    .collect();
            }
            View::Suggestions => {
                self.suggestions = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| valid_offer(v) && !self.dismissed.contains(val(v, "id")))
                    .cloned()
                    .collect();
            }
            View::Closed | View::Github => {}
        }
    }
}

pub fn valid_offer(v: &Value) -> bool {
    !val(v, "id").is_empty()
        && time::OffsetDateTime::parse(
            val(v, "expires"),
            &time::format_description::well_known::Rfc3339,
        )
        .is_ok_and(|at| at > time::OffsetDateTime::now_utc())
}

impl Workspace {
    pub fn space_repository(&mut self, address: &str, cwd: &str, view: View) {
        if self.panel.page != Page::Spaces || self.panel.pending.is_some() {
            return;
        }
        let r = &mut self.panel.space.review;
        r.close();
        r.address = address.to_owned();
        r.cwd = cwd.to_owned();
        r.view = view;
        self.space_review_refresh();
    }
    pub fn space_revision(&mut self, id: &str, title: &str) {
        let r = &mut self.panel.space.review;
        r.view = View::Commit;
        r.previous_filter = Some(std::mem::take(&mut r.filter));
        r.commit = id.into();
        r.title = title.into();
        r.cursor = 0;
        self.space_review_refresh();
    }
    pub fn space_preview(&mut self, index: usize) {
        self.space_display_entry(index, true);
    }
    pub fn space_display_entry(&mut self, index: usize, explicit: bool) {
        let f = &mut self.panel;
        let r = &mut f.space.review;
        if f.page != Page::Spaces
            || f.pending.is_some()
            || r.waiting
            || r.entries.get(index).is_none()
        {
            return;
        }
        if explicit {
            r.preferred = Some(index);
        }
        r.reset_selection();
        r.selected = Some(index);
        if r.view == View::Github {
            // File navigation is local to the already approved PR response.
            // A PR path must never become a local file or Git request.
            if let Some(file) = r.github.files.get(index) {
                r.github.file = Some(index);
                r.preview.pull_patch(file, r.unified);
            }
            return;
        }
        self.request_review()
    }
    // External reads originate only in explicit account, list and PR button handlers.
    pub fn space_github(&mut self, read: GitHubRead, index: Option<usize>) {
        let f = &mut self.panel;
        if f.page != Page::Spaces || f.pending.is_some() {
            return;
        }
        let r = &mut f.space.review;
        if r.view != View::Github
            || r.waiting
            || r.address.contains('/')
            || r.root.is_empty()
            || r.github.repo.is_empty()
        {
            return;
        }
        let g = &mut r.github;
        match read {
            GitHubRead::Origin => return,
            GitHubRead::Account => {
                g.login.clear();
                g.pulls = None;
                g.selected = None;
            }
            GitHubRead::Pulls if !g.login.is_empty() => {
                g.selected = None;
                g.pulls = None;
            }
            GitHubRead::Files if !g.login.is_empty() => {
                let Some(i) = index.filter(|&i| g.pulls.as_ref().and_then(|v| v.get(i)).is_some())
                else {
                    return;
                };
                g.selected = Some(i);
            }
            _ => return,
        }
        g.files.clear();
        g.file = None;
        g.total = 0;
        g.read = read;
        if read == GitHubRead::Files {
            r.previous_filter = Some(std::mem::take(&mut r.filter));
        } else if let Some(previous) = r.previous_filter.take() {
            r.filter = previous;
        }
        r.reset_comparison();
        self.request_review();
    }
    pub fn space_review_refresh(&mut self) {
        if self.panel.pending.is_some() {
            return;
        }
        let r = &mut self.panel.space.review;
        r.reset_comparison();
        if r.view == View::Github
            && let Some(previous) = r.previous_filter.take()
        {
            r.filter = previous;
        }
        r.revisions.clear();
        r.suggestions.clear();
        // Generic refresh must never issue an external read.
        r.github = Default::default();
        self.request_review()
    }
    fn request_review(&mut self) {
        let f = &mut self.panel;
        if f.page != Page::Spaces || f.pending.is_some() || !f.space.review.is_open() {
            return;
        }
        f.error.clear();
        let r = &mut f.space.review;
        let selection = r.selected_entry();
        let file = selection
            .map(|entry| entry.path.clone())
            .unwrap_or_default();
        let group = selection.map(|e| e.group).unwrap_or_default();
        let key = if selection.is_some() {
            if r.view == View::Files {
                "file"
            } else {
                "diff"
            }
        } else {
            match r.github.read {
                GitHubRead::Origin => r.view.key(),
                GitHubRead::Account => "github-account",
                GitHubRead::Pulls => "github-pulls",
                GitHubRead::Files => "github-files",
            }
        };
        let payload = if r.view == View::Github {
            if r.address.contains('/') {
                f.error = "GitHub review requires a local workspace.".into();
                return;
            }
            let g = &r.github;
            let number = g
                .pull()
                .and_then(|p| p["number"].as_u64())
                .unwrap_or_default();
            let sha = g.pull().map(|p| val(p, "sha")).unwrap_or_default();
            json!({"address":r.address,"cwd":r.cwd,"root":r.root,"view":key,"repository":g.repo,"login":g.login,"pull":number,"commit":sha})
        } else {
            json!({"address":r.address,"cwd":r.cwd,"root":r.root,"view":key,"group":group,"file":file,"commit":r.commit})
        };
        let preview = selection.is_some();
        r.waiting = true;
        if self.demo {
            let v = &f.data["reviewFixture"][key];
            let empty = json!([]);
            let result = if preview {
                v.get(&file)
            } else if key == "suggestions" && v.is_null() {
                Some(&empty)
            } else {
                Some(v)
            };
            let response = result
                .filter(|x| !x.is_null())
                .cloned()
                .ok_or_else(|| "No offline data for this review.".to_owned());
            self.space_review_result(response);
        } else if key == "suggestions" {
            self.dispatch(Stage::Read, "mcp/suggestions".into(), None);
        } else {
            self.dispatch(Stage::Read, "workspace/spaces/review".into(), Some(payload));
        }
        if self.panel.pending.is_none() {
            self.panel.space.review.waiting = false;
        }
    }
    pub fn space_review_result(&mut self, res: crate::engine::Response) {
        let f = &mut self.panel;
        let r = &mut f.space.review;
        if !std::mem::take(&mut r.waiting) {
            return;
        }
        let value = match res {
            Err(error) => {
                f.error = error;
                return;
            }
            Ok(v) => v,
        };
        if r.view != View::Suggestions {
            let root = val(&value, "root");
            if root.is_empty() || (!r.root.is_empty() && root != r.root) {
                f.error = "The checkout changed. Reopen this review.".into();
                return;
            }
            r.root = root.into();
        }
        if r.view == View::Github {
            if let Err(message) = r.github.receive(&value) {
                f.error = message;
            } else if r.github.read == GitHubRead::Files {
                r.pull_entries();
                if let Some(&first) = r.matches().first() {
                    self.space_display_entry(first, false);
                }
            }
            return;
        }
        if value.get("image").is_some() {
            if r.view == View::Files
                && let Some(entry) = r.selected_entry()
            {
                let path = entry.path.clone();
                r.preview
                    .load_image(self.space_images.as_ref(), &r.address, &path, &value);
            }
            return;
        }
        if let Some(entry) = r.selected_entry() {
            let path = entry.path.clone();
            r.preview.load(r.view, &path, &value, r.unified);
            if r.view == View::Files
                && let Some(wrap) = r.wrap_override
            {
                r.preview.wrap = wrap;
            }
        } else {
            r.list(&value);
            if matches!(r.view, View::Working | View::Commit)
                && let Some(first) = r.matches().first()
            {
                self.space_display_entry(*first, false);
            }
        }
    }
}

/// Disconnected controls fixture. The workspace must already be in demo mode.
#[cfg(test)]
pub(crate) fn review_fixture() -> Value {
    let sha = "a".repeat(40);
    json!({
        "terminals":[{"space":"Synthetic","spaceId":"local-group","address":"t1","title":"Main","cwd":"/project"}],
        "reviewFixture":{
            "files":{"root":"/project","tracked":"src/widget.rs\0notes.md\0","status":"## feature\0MM src/widget.rs\0"},
            "file":{"src/widget.rs":{"root":"/project","text":"fn example() {}\n"},"notes.md":{"root":"/project","text":"# Notes\n\nSome notes\n"}},
            "working":{"root":"/project","status":"## feature...origin/feature\0MM src/widget.rs\0?? notes.md\0"},
            "history":{"root":"/project","history":format!("{sha}\0Review this\0Ada\02026-12-01\0")},
            "commit":{"root":"/project","commit":"M\0src/widget.rs\0"},
            "diff":{
                "src/widget.rs":{"root":"/project","patch":"@@ -1 +1 @@\n-old\n+new\n"},
                "notes.md":{"root":"/project","text":"# Notes\n"}
            },
            "github":{"root":"/project","repository":"org/demo"},
            "github-account":{"root":"/project","repository":"org/demo","login":"viewer"},
            "github-pulls":{"root":"/project","repository":"org/demo","login":"viewer","pulls":[
                {"number":7,"title":"Parser improvements","head":"feature","base":"trunk","sha":sha,"author":"writer"}
            ]},
            "github-files":{"root":"/project","repository":"org/demo","login":"viewer","sha":sha,"pull":7,"count":4,"files":[
                {"filename":"src/lib.rs","previous_filename":"old/lib.rs","status":"renamed","additions":17,"deletions":12,"patch":"@@ -4,2 +4,2 @@ fn a\n same\n-old\n+new\n@@ -80,2 +80,2 @@ fn b\n same\n-before\n+after\n"},
                {"filename":"notes.md","status":"modified","additions":2,"deletions":2,"patch":"@@ -2 +2 @@\n-Title\n+Heading\n@@ -12 +12 @@\n-before\n+after\n"},
                {"filename":"logo.bin","status":"added","additions":0,"deletions":0}
            ]}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status_keeps_index_and_worktree_changes_separate() {
        let (branch, items) = status_entries(
            "## Initial commit on trunk\0MM two\0UU conflict\0?? new\0 D removed\0M  staged\0",
        );
        assert_eq!(branch, "trunk");
        assert_eq!(
            items.iter().map(|f| f.group).collect::<Vec<_>>(),
            [
                "staged",
                "working",
                "conflict",
                "untracked",
                "working",
                "staged"
            ]
        );
        let mut r = Review {
            view: View::Files,
            ..Default::default()
        };
        r.list(&json!({"status":"## trunk\0AM staged\0 D removed\0?? untracked\0","tracked":"removed\0nested/name.md\0staged\0"}));
        assert_eq!(
            r.entries
                .iter()
                .map(|e| (e.path.as_str(), e.status.as_str()))
                .collect::<Vec<_>>(),
            [("nested/name.md", ""), ("staged", "M"), ("untracked", "?")]
        );
    }
    #[test]
    fn review_patch_preserves_final_newline_and_binary_notice() {
        let patch = "diff --git a/a b/a\n@@ -1,2 +1,2 @@\n ok\n-before\n\\ No newline at end of file\n+after\n";
        let (a, b) = sides(patch).unwrap();
        assert_eq!(a, "ok\nbefore");
        assert_eq!(b, "ok\nafter\n");
        assert_eq!(
            sides("Binary files a and b differ\n").unwrap_err(),
            "Binary file"
        );
        assert!(sides("new file mode 120000\n@@ -0,0 +1 @@\n+outside\n").is_err());
        assert_eq!(sides("new file mode 100644\n").unwrap().1, "");
    }
    #[test]
    fn late_checkout_reads_and_root_changes_are_rejected() {
        let mut s = Workspace::default();
        s.panel.page = Page::Spaces;
        let r = &mut s.panel.space.review;
        r.view = View::Files;
        r.root = "/project".into();
        r.waiting = true;
        s.panel.pending = Some((48, Stage::Read));
        s.panel_response(47, Ok(json!({"root":"/project","tracked":"late\0"})));
        assert!(s.panel.space.review.entries.is_empty() && s.panel.space.review.waiting);
        s.panel_response(48, Ok(json!({"root":"/other","tracked":"wrong\0"})));
        assert!(s.panel.space.review.entries.is_empty() && !s.panel.space.review.waiting);
        assert!(s.panel.error.contains("checkout changed"));
    }
}
