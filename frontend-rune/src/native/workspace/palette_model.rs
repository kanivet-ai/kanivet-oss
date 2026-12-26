//! Single ordering for painted sections, pointer activation and keyboard navigation.
use super::*;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct State {
    pub category: &'static str,
    pub context_open: bool,
    pub clusters: Vec<String>,
    pub(super) search: search::Search,
    pub(super) actions: Option<Command>,
    pub(super) suggested: Option<inspection::Link>,
    recent: Vec<Command>,
    pick: Option<IndexedPick>,
    keyboard: bool,
    rest: Option<(f32, f32)>,
}
impl State {
    pub(super) fn includes(&self, cluster: &str) -> bool {
        self.clusters.is_empty() || self.clusters.iter().any(|c| c == cluster)
    }
    pub(super) fn move_pointer(&mut self, x: f32, y: f32) -> bool {
        if !self.keyboard {
            return true;
        }
        let (px, py) = *self.rest.get_or_insert((x, y));
        if (x - px).abs() < 4. && (y - py).abs() < 4. {
            return false;
        }
        self.keyboard = false;
        self.rest = None;
        true
    }
    fn remember(&mut self, row: &Command) {
        let mut row = row.clone();
        if let Destination::Object(_, binding) = &mut row.dest {
            // A previous grid and its numeric pane keys can be recycled.
            *binding = None;
            row.stale = true;
            row.indexed_at = 0;
            self.recent.retain(|entry| !entry.identical(&row));
            self.recent.insert(0, row);
            self.recent.truncate(5);
        }
    }
}

pub(super) fn available(s: &Workspace, name: &str) -> bool {
    !name.is_empty()
        && !s.manager.context_disabled(name)
        && s.desk.clusters.iter().any(|v| v == name)
}
impl Workspace {
    pub(crate) fn reset_palette(&mut self) {
        self.command_index = 0;
        self.palette = State {
            category: "All",
            clusters: (!self.desk.current().cluster.is_empty())
                .then(|| self.desk.current().cluster.clone())
                .into_iter()
                .collect(),
            recent: std::mem::take(&mut self.palette.recent),
            ..Default::default()
        };
    }
    pub(crate) fn palette_changed(&mut self) {
        self.command_index = 0;
        self.palette.actions = None;
        self.palette.search = Default::default();
        self.palette.context_open = false;
        self.palette.category = "All";
    }
    pub(super) fn palette_context(&mut self, name: Option<&str>) {
        if let Some(name) = name {
            if !available(self, name) {
                return;
            }
            let clusters = &mut self.palette.clusters;
            if let Some(i) = clusters.iter().position(|c| c == name) {
                clusters.remove(i);
            } else {
                clusters.push(name.to_owned());
            }
        } else {
            self.palette.clusters.clear();
        }
        self.palette.search = Default::default();
        self.palette.actions = None;
        self.palette.category = "All";
        self.command_index = 0;
    }
    pub(super) fn palette_suggestion(&self) -> Option<inspection::Link> {
        let target = self.health_target()?;
        let d = self.inspected();
        (d.current().cluster == self.desk.current().cluster
            && (self.demo || d.inventory.live)
            && !target.uid.is_empty())
        .then_some(target)
    }
    fn ask_palette(&mut self, query: &str) {
        let q = query.trim();
        if q.is_empty()
            || self.panel.pending.is_some()
            || self.panel.dirty()
            || !available(self, &self.desk.current().cluster)
        {
            return;
        }
        let target=self.palette_suggestion()
            .filter(|t| self.palette.suggested.as_ref()==Some(t) || query::refers_to(q,t))
            .map(|t|json!({"apiVersion": t.api, "kind":t.kind, "name":t.name, "namespace":t.namespace, "uid":t.uid}))
            .unwrap_or_default();
        self.commands = None;
        self.open_target(Page::Chat, target);
        if self.panel.page == Page::Chat {
            self.panel.first = TextEdit::new(q)
        }
    }
    pub(crate) fn palette_key(&mut self, e: &rune::KeyEvent) -> bool {
        let Some(input) = self.commands.as_ref() else {
            return false;
        };
        match e.key {
            Key::Escape => {
                self.commands = None;
                self.reset_palette();
            }
            Key::Home | Key::End | Key::Up | Key::Down => {
                let len = commands(self).len();
                if len == 0 && matches!(e.key, Key::Home | Key::End) {
                    return false;
                }
                let last = len.saturating_sub(1);
                self.command_index = match e.key {
                    Key::Home => 0,
                    Key::End => last,
                    Key::Down => (self.command_index + 1).min(last),
                    _ => self.command_index.saturating_sub(1).min(last),
                };
                self.palette.actions = None;
                self.palette.keyboard = true;
                self.palette.rest = None;
            }
            Key::Enter
                if (e.mods.cmd || e.mods.ctrl || e.mods.logo) && !input.text.trim().is_empty() =>
            {
                let q = input.text.trim().trim_start_matches('>').trim().to_owned();
                self.ask_palette(&q);
            }
            Key::Enter => {
                if let Some(action) = commands(self).get(self.command_index) {
                    action.run(self, None);
                }
            }
            Key::Tab => {
                let q = input.text.trim().to_owned();
                if q.is_empty() || q.starts_with('>') {
                    return false;
                }
                self.ask_palette(&q);
            }
            _ => return false,
        }
        true
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Local {
    id: Id,
    watch: u64,
    key: String,
    uid: String,
}
#[derive(Clone, PartialEq)]
pub(super) enum Destination {
    Page(Page),
    Access(&'static str),
    Prime(&'static str),
    History,
    Compare,
    Flux,
    RefreshIssues,
    Cluster,
    Kind(Kind),
    Object(Kind, Option<Local>),
    Ask,
    Image,
    ChatHistory,
    Investigate,
    Settings,
    Forwards,
    Coverage,
    Cis,
    Reach(Reach),
}
#[derive(Clone, PartialEq)]
pub(crate) struct Command {
    pub(super) label: String,
    pub(super) group: &'static str,
    pub(super) cluster: String,
    pub(super) namespace: String,
    pub(super) dest: Destination,
    pub(super) stale: bool,
    pub(super) indexed_at: i64,
}
impl Command {
    fn new(label: &str, group: &'static str, cluster: &str, dest: Destination) -> Self {
        Self {
            label: label.into(),
            group,
            cluster: cluster.into(),
            namespace: String::new(),
            dest,
            stale: false,
            indexed_at: 0,
        }
    }
    pub(super) fn kind(cluster: &str, k: Kind) -> Self {
        Self::new(k.0, "Resource Kinds", cluster, Destination::Kind(k))
    }
    pub(super) fn resource(
        cluster: &str,
        k: Kind,
        ns: &str,
        name: &str,
        local: Option<Local>,
    ) -> Self {
        let mut row = Self::new(
            name,
            search::default_category(k),
            cluster,
            Destination::Object(k, local),
        );
        row.namespace = ns.into();
        row
    }
    pub(super) fn kind_name(&self) -> &'static str {
        match self.dest {
            Destination::Object(k, _) => k.3,
            Destination::Kind(_) => "KindDefinition",
            Destination::Image => "ImageRef",
            Destination::Cluster => "Cluster",
            _ => "Command",
        }
    }
    fn identical(&self, other: &Self) -> bool {
        self.label == other.label
            && self.namespace == other.namespace
            && self.cluster == other.cluster
            && self.kind_name() == other.kind_name()
    }
    fn local(&self, s: &Workspace) -> Option<Id> {
        let Destination::Object(k, Some(ref binding)) = self.dest else {
            return None;
        };
        s.grid.pane_of(binding.id)?;
        let d = s.list(binding.id);
        let item = d.inventory.rows.get(&binding.key)?;
        (d.watch_id == binding.watch
            && d.current().kind == k
            && d.current().cluster == self.cluster
            && s.desk.current().cluster == self.cluster
            && item.uid == binding.uid
            && !binding.uid.is_empty()
            && item.name == self.label
            && item.ns == self.namespace)
            .then_some(binding.id)
    }
    fn linked(&self, k: Kind) -> inspection::Link {
        inspection::Link {
            api: k.api_version(),
            kind: k.3.into(),
            namespace: self.namespace.clone(),
            name: self.label.clone(),
            uid: String::new(),
        }
    }
    pub(super) fn enabled(&self, s: &Workspace) -> bool {
        if !self.cluster.is_empty() && !available(s, &self.cluster) {
            return false;
        }
        match self.dest {
            Destination::History => s.supports_inspector_history(),
            Destination::Object(_, Some(_)) => self.local(s).is_some(),
            Destination::Object(k, None) => {
                self.linked(k).valid() || topology_input(s) || !self.stale
            }
            Destination::Prime(_)
            | Destination::Page(Page::Spaces)
            | Destination::Settings
            | Destination::Compare => true,
            _ => !self.cluster.is_empty(),
        }
    }
    pub(super) fn quick_actions(&self) -> &'static [&'static str] {
        if self.stale {
            return &[];
        }
        match self.dest {
            Destination::Object(k, None) if !self.linked(k).valid() => &[],
            Destination::Object(k, _) => match k.1 {
                "pods" => &["Topology", "Logs", "Exec", "Delete"],
                "deployments" | "statefulsets" | "replicasets" | "daemonsets" => {
                    &["Topology", "Restart", "Scale", "Edit", "Delete"]
                }
                "services" | "configmaps" | "secrets" | "jobs" => &["Topology", "Delete"],
                _ => &[],
            },
            _ => &[],
        }
    }
    pub(super) fn run(&self, s: &mut Workspace, quick: Option<&'static str>) {
        use Destination as D;
        if s.commands.is_none()
            || !self.enabled(s)
            || !commands(s).contains(self)
            || quick.is_some_and(|q| !self.quick_actions().contains(&q))
        {
            return;
        }
        if let D::Prime(term) = self.dest {
            s.commands = Some(TextEdit::new(term));
            s.palette_changed();
            return;
        }
        let topology = topology_input(s) || quick == Some("Topology");
        s.commands = None;
        s.palette.actions = None;
        s.palette.search = Default::default();
        if self.cluster != s.desk.current().cluster && !self.cluster.is_empty() {
            if s.panel.pending.is_some() || s.panel.dirty() {
                return;
            }
            // The context is already selected. Do not mount Quick Find and
            // refresh unrelated providers when following a palette result.
            s.desk.open(Picker::Cluster);
            s.choose(&self.cluster);
            if self.cluster != s.desk.current().cluster {
                return;
            }
        }
        match &self.dest {
            D::Page(page) => s.open_panel(*page),
            D::Access(section) => s.open_target(Page::Access, json!({"paletteSection":section})),
            D::Cluster => (),
            D::Kind(k) => s.category(*k),
            D::History => s.resource_history(),
            D::Compare => s.compare_empty(),
            D::RefreshIssues => s.refresh_issues(),
            D::Flux => {
                if !s.panel.dirty() && s.panel.pending.is_none() {
                    s.open_panel(Page::GitOps);
                    if s.panel.page == Page::GitOps {
                        s.panel.gitops.tool = "flux".into();
                    }
                }
            }
            D::Ask => s.ask_palette(&self.label),
            D::Image => s.inspect_image_reference(&self.label),
            D::Investigate => s.ask_palette("What is failing in this cluster?"),
            D::ChatHistory => {
                s.open_panel(Page::Chat);
                if s.panel.page == Page::Chat {
                    s.panel.history = true;
                }
            }
            D::Settings => s.open_mcp(),
            D::Forwards => s.open_forwards(),
            D::Coverage => s.open_target(Page::Network, json!({"view":"coverage"})),
            D::Cis => s.health_open_cis(),
            D::Reach(path) => path.open(s),
            D::Prime(_) => unreachable!(),
            D::Object(k, binding) => {
                if topology {
                    s.open_target(Page::Topology,json!({"namespace":self.namespace,"kind":k.3,"name":self.label,"apiVersion":k.api_version()}));
                    return;
                }
                if let Some(local) = binding {
                    s.record();
                    s.select_from(local.id, &local.key);
                    if s.inspected().selected_uid != local.uid {
                        return;
                    }
                    s.palette_action(quick);
                } else if quick.is_some() || !self.linked(*k).valid() {
                    s.pick_indexed_object(self, *k, quick);
                } else {
                    s.follow_link(self.linked(*k), false);
                }
                s.palette.remember(self);
            }
        }
    }
}

// Index entries carry names, not object UIDs. An explicit quick action must
// converge on the same live identity in a fresh read and in the destination
// list. Keep the read body out of the palette and wait for the full batch of
// watch events before dispatching (including replacements or a disconnect).
struct IndexedPick {
    id: Id,
    watch: u64,
    selected: Option<String>,
    selected_uid: String,
    pane: Id,
    kind: Kind,
    cluster: String,
    link: inspection::Link,
    request: Option<u64>,
    action: Option<&'static str>,
    started: std::time::Instant,
}
impl Workspace {
    fn palette_action(&mut self, quick: Option<&'static str>) {
        match quick {
            Some("Logs") => self.show_logs(),
            Some("Exec") => self.open_panel(Page::Shell),
            Some("Delete") => self.open_panel(Page::Delete),
            Some("Restart") => self.open_panel(Page::Restart),
            Some("Scale") => self.open_panel(Page::Scale),
            Some("Edit") => self.open_panel(Page::Edit),
            _ => (),
        }
    }
    fn pick_indexed_object(&mut self, cmd: &Command, k: Kind, action: Option<&'static str>) {
        let link = cmd.linked(k);
        if self.demo
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.current().cluster != cmd.cluster
            || !available(self, &cmd.cluster)
            || self.panel.pending.is_some()
            || self.panel.dirty()
            || cmd.stale
            || action.is_some() && !link.valid()
        {
            return;
        }
        self.record();
        let id = self.open_list(k);
        let scope = &self.list(id).current().ns;
        if k.namespaced() && !scope.is_empty() && *scope != cmd.namespace {
            self.list_mut(id).open(Picker::Namespace);
            self.list_mut(id).choose(&cmd.namespace);
            self.clear_checks(id);
        }
        let request = action.map(|_| {
            self.operation_id += 1;
            self.desk.send(engine::Request::Operation(
                self.operation_id,
                link.path(&cmd.cluster),
                None,
            ));
            self.operation_id
        });
        let d = self.list(id);
        self.palette.pick = Some(IndexedPick {
            id,
            watch: d.watch_id,
            selected: d.selected.clone(),
            selected_uid: d.selected_uid.clone(),
            pane: self.grid.focus,
            kind: k,
            cluster: cmd.cluster.clone(),
            link,
            request,
            action,
            started: std::time::Instant::now(),
        });
        self.finish_palette_pick();
    }
    pub(super) fn pick_response(&mut self, id: u64, res: &engine::Response) -> bool {
        let Some(pick) = self
            .palette
            .pick
            .as_mut()
            .filter(|pick| pick.request == Some(id))
        else {
            return false;
        };
        if let Ok(v) = res
            && pick.link.identifies(v)
        {
            pick.link.uid = val(&v["metadata"], "uid").to_owned();
            pick.request = None;
        } else {
            self.palette.pick = None;
            self.notice = Some("Could not verify this resource. Search again.".into());
        }
        true
    }
    pub(crate) fn cancel_palette_pick(&mut self) {
        self.palette.pick = None;
    }
    pub(super) fn poll_palette_pick(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        let Some(pick) = &self.palette.pick else {
            return false;
        };
        let wait = 10. - pick.started.elapsed().as_secs_f64();
        if wait > 0. {
            tx.wake_at_key(rune::WakeKey::new(0x50414c50), clock + wait);
            return false;
        }
        self.palette.pick = None;
        self.notice = Some("Timed out waiting for the resource. Search again.".into());
        true
    }
    pub(crate) fn finish_palette_pick(&mut self) {
        let Some(pick) = self.palette.pick.take() else {
            return;
        };
        if self.commands.is_some()
            || self.desk.picker.is_some()
            || !self.desk.ready
            || self.panel.page != Page::Closed
            || self.panel.pending.is_some()
            || self.panel.dirty()
            || !available(self, &pick.cluster)
            || self.desk.current().cluster != pick.cluster
            || self.grid.focus != pick.pane
            || self.grid.active() != Some(pick.id)
            || pick.started.elapsed().as_secs() >= 10
        {
            return;
        }
        let d = self.list(pick.id);
        if d.watch_id != pick.watch
            || d.selected != pick.selected
            || d.selected_uid != pick.selected_uid
            || d.current().kind != pick.kind
            || d.current().cluster != pick.cluster
        {
            return;
        }
        if d.inventory.sync_started.is_some() || pick.request.is_some() {
            self.palette.pick = Some(pick);
            return;
        }
        let key = format!("{}/{}", pick.link.namespace, pick.link.name);
        let Some(item) = d.inventory.rows.get(&key).filter(|row| {
            d.inventory.live
                && !row.uid.is_empty()
                && row.name == pick.link.name
                && row.ns == pick.link.namespace
                && (pick.action.is_none() || pick.link.uid == row.uid)
        }) else {
            self.notice =
                Some("The resource changed or is no longer available. Search again.".into());
            return;
        };
        let uid = item.uid.clone();
        self.select_from(pick.id, &key);
        if self.inspected().selected_uid == uid {
            self.palette_action(pick.action);
        }
    }
}
fn topology_input(s: &Workspace) -> bool {
    s.commands.as_ref().is_some_and(|v| {
        v.text
            .trim_start()
            .strip_prefix('>')
            .is_some_and(|q| prefix(q, "show topology for").is_some())
    })
}

fn prefix<'a>(mut text: &'a str, words: &str) -> Option<&'a str> {
    for word in words.split_whitespace() {
        let mut chunks = text.split_whitespace();
        let token = chunks.next()?;
        if !token.eq_ignore_ascii_case(word)
            && !token.trim_end_matches('…').eq_ignore_ascii_case(word)
        {
            return None;
        }
        text = text.trim_start().strip_prefix(token)?;
    }
    Some(text.trim())
}
pub(super) fn search_term(text: &str) -> Option<&str> {
    let value = text.trim();
    let term = if let Some(cmd) = value.strip_prefix('>') {
        prefix(cmd, "show topology for")?
    } else {
        value
    };
    (term.chars().count() >= 2 && reach(term).is_none()).then_some(term)
}

const REGISTRY: &[(&str, Destination)] = &[
    ("switch cluster", Destination::Prime("> switch cluster ")),
    ("certificates", Destination::Page(Page::Certificates)),
    ("compare resources", Destination::Compare),
    ("upgrade readiness", Destination::Page(Page::Upgrade)),
    ("who can…", Destination::Access("who-can")),
    ("my permissions", Destination::Access("self")),
    ("subject permissions", Destination::Access("subjects")),
    ("risky grants", Destination::Access("risks")),
    (
        "show topology for…",
        Destination::Prime("> show topology for "),
    ),
    ("topology", Destination::Page(Page::Topology)),
    ("show issues", Destination::Page(Page::Issues)),
    ("run audit", Destination::Page(Page::Audit)),
    ("cis benchmark", Destination::Cis),
    ("refresh issues", Destination::RefreshIssues),
    ("can X reach Y?", Destination::Prime("can ")),
    ("open network", Destination::Page(Page::Network)),
    ("port forwarding", Destination::Forwards),
    ("network policy coverage", Destination::Coverage),
    ("open changes feed", Destination::Page(Page::Changes)),
    ("show resource history", Destination::History),
    (
        "open gitops (argo cd + flux)",
        Destination::Page(Page::GitOps),
    ),
    ("open flux reconciliation status", Destination::Flux),
    (
        "open postgres clusters (cloudnativepg)",
        Destination::Page(Page::Postgres),
    ),
    ("inspect image…", Destination::Prime("> inspect image ")),
    ("Open Spaces", Destination::Page(Page::Spaces)),
    ("Ask AI (⌘J)", Destination::Page(Page::Chat)),
    ("investigate cluster with AI", Destination::Investigate),
    ("show AI chats", Destination::ChatHistory),
    ("AI & MCP settings", Destination::Settings),
];

fn entries(s: &Workspace, input: &str) -> Vec<Command> {
    let cluster = &s.desk.current().cluster;
    if input.chars().count() < 2 && !input.starts_with('>') {
        return s
            .palette
            .recent
            .iter()
            .filter(|r| available(s, &r.cluster))
            .cloned()
            .map(|mut row| {
                row.group = "Recent";
                row
            })
            .collect();
    }
    if let Some(path) = reach(input) {
        return vec![Command::new(
            &path.title(),
            "Network",
            cluster,
            Destination::Reach(path),
        )];
    }
    if let Some(cmd) = input.strip_prefix('>') {
        if let Some(sub) = prefix(cmd, "switch cluster") {
            let sub = sub.to_lowercase();
            return s
                .desk
                .clusters
                .iter()
                .filter(|n| {
                    n.to_lowercase().contains(&sub)
                        || s.manager.caption(n).to_lowercase().contains(&sub)
                })
                .map(|n| Command::new(n, "Other", n, Destination::Cluster))
                .collect();
        }
        if let Some(image) = prefix(cmd, "inspect image") {
            let mut rows = vec![];
            if !image.is_empty() && !image.chars().any(char::is_whitespace) && image.len() <= 1024 {
                rows.push(Command::new(
                    image,
                    "Inspect image",
                    cluster,
                    Destination::Image,
                ));
            }
            let mut seen = BTreeSet::new();
            if let Some(Ok(detail)) = &s.inspected().detail {
                for field in ["containers", "initContainers"] {
                    for c in inventory::list(&detail["spec"], field) {
                        let name = inventory::val(c, "image");
                        if !name.is_empty()
                            && name != image
                            && name.to_lowercase().contains(&image.to_lowercase())
                            && seen.insert(name)
                        {
                            rows.push(Command::new(
                                name,
                                "Images in use",
                                cluster,
                                Destination::Image,
                            ));
                        }
                    }
                }
            }
            return rows;
        }
        if prefix(cmd, "show topology for").is_none() {
            let q = cmd.trim().to_lowercase();
            return REGISTRY
                .iter()
                .filter(|(label, _)| label.to_lowercase().contains(&q))
                .map(|(name, dest)| {
                    Command::new(
                        name,
                        if matches!(
                            dest,
                            Destination::Prime("can ")
                                | Destination::Forwards
                                | Destination::Coverage
                                | Destination::Page(Page::Network)
                        ) {
                            "Network"
                        } else {
                            "Commands"
                        },
                        cluster,
                        dest.clone(),
                    )
                })
                .collect();
        }
    }
    let Some(term) = search_term(input) else {
        return vec![];
    };
    let q = term.to_lowercase();
    let mut rows = vec![];
    if s.palette.includes(cluster) && available(s, cluster) {
        if !topology_input(s) {
            rows.extend(
                KINDS
                    .into_iter()
                    .filter(|k| k.1.contains(&q) || k.3.to_lowercase().contains(&q))
                    .map(|k| Command::kind(cluster, k)),
            );
        }
        let mut lists = BTreeSet::new();
        for id in s
            .grid
            .active()
            .into_iter()
            .chain(s.grid.leaves.values().flat_map(|l| l.tabs.iter().copied()))
        {
            if !lists.insert(id) {
                continue;
            }
            let d = s.list(id);
            if &d.current().cluster != cluster {
                continue;
            }
            for key in d.inventory.visible.iter() {
                let Some(item) = d.inventory.rows.get(key) else {
                    continue;
                };
                if !item.matches_search(&q) {
                    continue;
                }
                let mut row = Command::resource(
                    cluster,
                    d.current().kind,
                    &item.ns,
                    &item.name,
                    Some(Local {
                        id,
                        watch: d.watch_id,
                        key: key.clone(),
                        uid: item.uid.clone(),
                    }),
                );
                row.stale = !d.inventory.live && !s.demo;
                if !rows.iter().any(|other| row.identical(other)) {
                    rows.push(row)
                }
                if rows.len() >= 50 {
                    break;
                }
            }
            if rows.len() >= 50 {
                break;
            }
        }
    }
    if s.palette.search.matches(s) {
        for hit in &s.palette.search.hits {
            if available(s, &hit.cluster)
                && (!topology_input(s) || matches!(hit.dest, Destination::Object(..)))
                && !rows.iter().any(|v| v.identical(hit))
            {
                rows.push(hit.clone())
            }
        }
    }
    if s.palette.clusters.is_empty() {
        rows.sort_by_key(|cmd| (cmd.cluster != *cluster, cmd.kind_name()))
    }
    rows.truncate(50);
    rows
}
pub(super) struct Results {
    pub items: Vec<Command>,
    pub groups: Vec<(&'static str, usize)>,
    pub count: usize,
    pub filters: bool,
}
impl Results {
    pub fn from(s: &Workspace) -> Self {
        let input = s.commands.as_ref().map_or("", |t| t.text.trim());
        let mut items = entries(s, input);
        const ORDER: [&str; 10] = [
            "Resource Kinds",
            "Workloads",
            "Networking",
            "Configuration",
            "Storage",
            "Security",
            "Autoscaling",
            "Policy",
            "Cluster",
            "Other",
        ];
        // A category outside CATEGORY_ORDER follows known categories in first
        // appearance order. Merge distant occurrences into one section before
        // assigning indices, just as the reference groups Commands and Network.
        let mut order = ORDER.to_vec();
        for row in &items {
            if !order.contains(&row.group) {
                order.push(row.group);
            }
        }
        items.sort_by_key(|v| order.iter().position(|name| name == &v.group));
        let filters = items.iter().any(|row| row.group != "Recent");
        let count = items.iter().filter(|r| r.group != "Resource Kinds").count();
        let mut groups = Vec::<(&'static str, usize)>::new();
        for item in &items {
            if item.group == "Resource Kinds" || item.group == "Recent" {
                continue;
            }
            if let Some((_, n)) = groups.iter_mut().find(|(k, _)| *k == item.group) {
                *n += 1;
            } else {
                groups.push((item.group, 1));
            }
        }
        groups.sort_by_key(|(name, _)| ORDER.iter().position(|k| k == name).map_or(0, |i| i + 1));
        if groups.iter().any(|(group, _)| *group == s.palette.category) {
            items.retain(|v| v.group == s.palette.category || v.group == "Resource Kinds");
        }
        if let Some(index) = ask_position(input, &items) {
            items.insert(
                index,
                Command::new(input, "", &s.desk.current().cluster, Destination::Ask),
            )
        }
        Self {
            items,
            groups,
            count,
            filters,
        }
    }
}
pub(crate) fn commands(s: &Workspace) -> Vec<Command> {
    Results::from(s).items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use rune::KeyEvent;
    fn open(query: &str) -> Workspace {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.search_commands();
        s.commands = Some(TextEdit::new(query));
        s
    }
    #[test]
    fn chips_context_and_keys_follow_painted_order() {
        let mut rt = setup("pods");
        click(&mut rt, "find");
        input(&mut rt, "command-input", ">");
        let all = commands(&rt.state);
        assert_eq!(all.len(), REGISTRY.len());
        assert_eq!(all.first().unwrap().label, "switch cluster");
        assert_eq!(all.last().unwrap().label, "network policy coverage");
        click(&mut rt, "command-filter-Network");
        let network = commands(&rt.state);
        assert_eq!(network.len(), 4);
        assert_eq!(rt.state.palette.category, "Network");
        for (key, index) in [
            (Key::End, 3),
            (Key::Down, 3),
            (Key::Home, 0),
            (Key::Up, 0),
            (Key::Down, 1),
        ] {
            rt.key(KeyEvent::from(key));
            settle(&mut rt);
            assert_eq!(rt.state.command_index, index);
        }
        click(&mut rt, "command-filter-All");
        assert_eq!(rt.state.command_index, 0);
        assert_eq!(commands(&rt.state).len(), REGISTRY.len());
        click(&mut rt, "command-context");
        assert!(rt.state.palette.context_open);
        assert_eq!(rt.state.palette.clusters, ["demo-west"]);
        click(&mut rt, "command-context-all");
        assert!(rt.state.palette.clusters.is_empty());
        click(&mut rt, "command-context-0");
        assert_eq!(
            rt.state.palette.clusters,
            [rt.state.desk.clusters[0].clone()]
        );
        click(&mut rt, "command-context");
        assert!(rt.find("command-context-dropdown").is_none());
        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.state.commands.is_none());
        assert!(rt.state.desk.tx.is_none());
        assert_eq!(rt.state.desk.current().cluster, "demo-west");
    }
    #[test]
    fn discarded_watch_and_disabled_cluster_never_open() {
        let mut s = open("checkout-worker");
        let results = commands(&s);
        assert_eq!(results.len(), 1);
        let row = results[0].clone();
        assert!(row.quick_actions().contains(&"Logs"));
        let Destination::Object(_, Some(binding)) = &row.dest else {
            panic!()
        };
        s.list_mut(binding.id)
            .inventory
            .rows
            .get_mut(&binding.key)
            .unwrap()
            .uid = "replacement".into();
        row.run(&mut s, None);
        assert!(s.desk.item().is_none());
        assert!(s.commands.is_some());
        assert!(!row.enabled(&s));
        s.commands = Some(TextEdit::new("> SWitch   cluster   EAST"));
        let options = commands(&s);
        assert_eq!(options.len(), 1);
        s.manager.initial_disabled(vec!["demo-east".into()]);
        assert!(!options[0].enabled(&s));
        s.palette_context(Some("demo-east"));
        assert_eq!(s.palette.clusters, ["demo-west"]);
        options[0].run(&mut s, None);
        assert_eq!(s.desk.current().cluster, "demo-west");
    }
    #[test]
    fn indexed_actions_require_fresh_matching_watch() {
        for case in [
            "matching",
            "replacement",
            "disabled",
            "changed watch",
            "cancelled",
        ] {
            let mut s = open("");
            s.commands = None;
            let (sender, rx) = std::sync::mpsc::channel();
            s.desk.tx = Some(sender);
            s.demo = false;
            s.desk.ready = true;
            let item = s.desk.inventory.rows.values().next().unwrap();
            let k = s.desk.current().kind;
            let cmd = Command::resource("demo-west", k, &item.ns, &item.name, None);
            let uid = item.uid.clone();
            assert!(cmd.quick_actions().contains(&"Delete"));
            assert!(rx.try_recv().is_err());
            // Only exercise the confirmation page, never its submit handler.
            s.pick_indexed_object(&cmd, k, Some("Delete"));
            let Ok(engine::Request::Operation(token, path, None)) = rx.try_recv() else {
                panic!("missing read")
            };
            assert_eq!(path, cmd.linked(k).path("demo-west"));
            assert_eq!(s.panel.page, Page::Closed);
            let fresh = if case == "replacement" {
                "new-uid"
            } else {
                uid.as_str()
            };
            let response = Ok(
                json!({"apiVersion":"v1","kind":"Pod","metadata":{"name":cmd.label,"namespace":cmd.namespace,"uid":fresh}}),
            );
            match case {
                "disabled" => s.manager.initial_disabled(vec!["demo-west".into()]),
                "changed watch" => s.desk.watch_id += 1,
                "cancelled" => s.search_commands(),
                _ => (),
            }
            // Isolate the action receiver from Workspace::receive's initial
            // unrelated cluster/group discovery and cached status requests.
            s.panel_response(token, response);
            s.finish_palette_pick();
            if case == "matching" {
                assert_eq!(s.panel.page, Page::Delete);
                assert_eq!(s.panel.target["uid"], uid);
            } else {
                assert_eq!(s.panel.page, Page::Closed);
                assert!(s.desk.item().is_none());
            }
            assert!(s.palette.pick.is_none());
            assert!(rx.try_iter().all(|req| !matches!(
                req,
                engine::Request::Operation(_, _, Some(_))
                    | engine::Request::Manage(..)
                    | engine::Request::Console(..)
            )));
        }
    }
    #[test]
    fn flux_issue_refresh_and_resource_suggestions() {
        let mut s = open(">open flux");
        commands(&s)[0].run(&mut s, None);
        assert_eq!(s.panel.page, Page::GitOps);
        assert_eq!(s.panel.gitops.tool, "flux");

        let mut s = open(">refresh issues");
        s.demo = false;
        s.desk.ready = true;
        let (sender, rx) = std::sync::mpsc::channel();
        s.desk.tx = Some(sender);
        commands(&s)[0].run(&mut s, None);
        let Ok(engine::Request::Operation(token, path, None)) = rx.try_recv() else {
            panic!("missing read")
        };
        assert_eq!(
            path,
            format!(
                "cluster-health/issues?cluster={}&refresh=1",
                engine::enc("demo-west")
            )
        );
        s.panel_response(token, Ok(json!({"issues":[]})));
        assert_eq!(s.panel.page, Page::Closed);
        assert_eq!(s.notice.as_deref(), Some("Issues refreshed"));
        assert!(rx.try_recv().is_err());

        for (q, added, expected) in [
            ("why is this pod failing?", false, true),
            ("why are nodes slow?", false, false),
            ("why are nodes slow?", true, true),
        ] {
            let mut s = open(q);
            s.select("shop/checkout-api-756bc8fc45-qw6vz");
            let suggestion = s.palette_suggestion().expect("inspected object");
            if added {
                s.palette.suggested = Some(suggestion)
            }
            s.palette_key(&KeyEvent::from(Key::Tab));
            assert_eq!(s.panel.page, Page::Chat);
            assert_eq!(!s.panel.target.is_null(), expected);
            if expected {
                assert_eq!(s.panel.target["uid"], s.inspected().selected_uid);
                assert!(s.panel.target.get("spec").is_none());
            }
            assert!(s.panel.pending.is_none());
            assert!(s.desk.tx.is_none());
        }
    }
    #[test]
    fn draft_question_navigation_and_pointer_threshold() {
        let mut s = open("");
        assert!(!s.palette_key(&KeyEvent::from(Key::Tab)));
        s.commands = Some(TextEdit::new(">compare"));
        assert!(!s.palette_key(&KeyEvent::from(Key::Tab)));
        assert_eq!(s.panel.page, Page::Closed);
        s.commands = Some(TextEdit::new("why are the pods restarting?"));
        assert!(matches!(commands(&s)[0].dest, Destination::Ask));
        s.palette_key(&KeyEvent::from(Key::Home));
        assert!(!s.palette.move_pointer(15., 20.));
        assert!(!s.palette.move_pointer(18., 23.));
        assert!(s.palette.move_pointer(19., 23.));
        s.palette_key(&KeyEvent::from(Key::Enter));
        assert_eq!(s.panel.page, Page::Chat);
        assert_eq!(s.panel.first.text, "why are the pods restarting?");
        assert!(s.panel.pending.is_none());
        assert!(s.desk.tx.is_none());
    }
    #[test]
    fn typed_endpoints_resolve_against_fixture_without_checking_a_path() {
        let mut s = open("can deploy/shop/cart reach svc/shop/api on port 80?");
        let listed = commands(&s);
        assert_eq!(listed.len(), 2);
        let Destination::Reach(path) = &listed[0].dest else {
            panic!()
        };
        let mut n = actions::network::State::default();
        n.targets = json!({"targets":[
            {"ref":{"kind":"Deployment","namespace":"shop","name":"cart"}},
            {"ref":{"kind":"Service","namespace":"other","name":"api"}},
            {"ref":{"kind":"Service","namespace":"shop","name":"api"}}
        ]});
        path.apply(&mut n);
        assert_eq!(n.source["name"], "cart");
        assert_eq!(n.dest["namespace"], "shop");
        assert_eq!(n.port.text, "80");
        assert!(n.result.is_null() && n.review.is_none());
        s.commands = Some(TextEdit::new(
            "> inspect image example.invalid/team/service:v1",
        ));
        let picks = commands(&s);
        assert_eq!(picks.len(), 1);
        assert!(matches!(picks[0].dest, Destination::Image));
        assert!(s.grid.images.is_empty());
        assert!(s.desk.tx.is_none());
    }
}
