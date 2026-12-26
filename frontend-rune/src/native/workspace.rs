#![forbid(unsafe_code)]
#[path = "workspace/actions.rs"]
mod actions;
#[path = "workspace/bindings.rs"]
mod bindings;
#[path = "workspace/console.rs"]
mod console;
#[path = "workspace/log_review.rs"]
mod log_review;
#[path = "workspace/selection.rs"]
mod selection;
#[path = "workspace/vclusters.rs"]
mod vclusters;
use actions::Page;
#[path = "workspace/counts.rs"]
mod counts;
mod engine;
#[path = "workspace/images.rs"]
mod images;
#[path = "workspace/inspection.rs"]
mod inspection;
#[path = "workspace/manager.rs"]
mod manager;
#[path = "workspace/panes.rs"]
mod panes;
use panes::{Bounds, DropTarget, Grid, Id, Zone};
#[derive(Clone, Copy, Debug, PartialEq)]
enum Menu {
    Accounts,
    Sidebar(&'static str),
    Cluster(usize),
    Bulk(Id),
    Environment(usize),
    List(Id),
    CenterDetail(Id),
    CenterStream(Id),
    CenterTopology(Id),
    CenterComparison(Id),
    CenterNetwork(Id),
    CenterImage(u64),
    Container,
    Limit,
    LogTab,
}

#[cfg(test)]
#[path = "workspace/benchmark.rs"]
mod benchmark;
#[path = "workspace/feature_tour.rs"]
mod feature_tour;
#[path = "workspace/fixture.rs"]
mod fixture;
#[path = "workspace/icons.rs"]
mod icons;
#[cfg(test)]
#[path = "workspace/integration.rs"]
mod integration;
mod inventory;
#[path = "workspace/layout.rs"]
mod layout;
#[cfg(test)]
#[path = "workspace/readonly.rs"]
mod readonly;
#[cfg(test)]
#[path = "workspace/resilience.rs"]
mod resilience;
#[path = "workspace/session.rs"]
mod session;
mod state;
#[cfg(test)]
#[path = "workspace/tests.rs"]
mod tests;
#[path = "workspace/view.rs"]
mod view;
use inventory::{
    Kind, POD,
    resources::{self, ALL as KINDS},
};
use rune::{App, AppSpec, Key, TextEdit};
use state::{Desk, Pane, Picker, Tab};
use std::{sync::mpsc, thread, time::Duration};
const ENVIRONMENTS: [&str; 6] = [
    "Unassigned",
    "Production",
    "Staging",
    "Sandbox",
    "Development",
    "Test",
];
#[derive(Default)]
struct Workspace {
    star: view::application::Prompt,
    failures: view::application::Failures,
    tour: feature_tour::Tour,
    panel: actions::Panel,
    space_images: Option<rune::ImageCache>,
    mcp: view::external_mcp::State,
    log_review: log_review::State,
    vclusters: vclusters::State,
    show_undetected: bool,
    operation_id: u64,
    labels: std::collections::BTreeMap<String, String>,
    desk: Desk,
    demo: bool,
    dark: Option<bool>,
    sidebar: Option<f32>,
    closed_sections: std::collections::BTreeSet<String>,
    sidebar_pins: std::collections::BTreeSet<String>,
    inspector: Option<f32>,
    more_bounds: [f32; 4],
    more_dismissed: bool,
    dock: Option<f32>,
    query: TextEdit,
    grid: Grid,
    saved: std::collections::BTreeMap<String, Grid>,
    next_scope: Id,
    drop_target: Option<DropTarget>,
    menu: Option<(Menu, f32, f32)>,
    controls_open: bool,
    controls_manual: bool,
    previous_session: Option<serde_json::Value>,
    shortcuts_open: bool,
    bindings: bindings::Registry,
    health: actions::health_state::State,
    report_links: actions::report_links::State,
    forwards: actions::inline_forwards::Registry,
    shortcut_query: TextEdit,
    commands: Option<TextEdit>,
    command_index: usize,
    palette: view::palette::State,
    wrap: bool,
    highlight: usize,
    ns_cursor: Option<String>,
    ns_owner: Option<(Id, u64)>,
    ns_resume: Option<(Id, u64, String)>,
    collapsed: bool,
    permissions_open: bool,
    hidden_metrics: std::collections::BTreeSet<String>,
    resize: [f32; 16],

    notice: Option<String>,

    timestamps: bool,

    picker_page: usize,
    manager: manager::Manager,
}
impl Workspace {
    fn startup() -> Self {
        let mut s = Self::default();
        s.desk.tail_lines = 1000;
        if std::env::var("KANIVET_WORKSPACE_DEMO").as_deref() == Ok("1") {
            fixture::open(&mut s, "logs", true)
        } else if !std::env::args().any(|arg| arg == "--scene") {
            layout::restore(&mut s);
            if std::env::args().any(|a| a == "--picker") {
                if let Some(session) = s.previous_session.as_mut() {
                    session["reopen"] = false.into();
                }
            }
        }
        s
    }
    fn pick(&mut self, which: Picker) {
        self.ns_owner = if which == Picker::Namespace {
            let Some(target) = self.namespace_target() else {
                return;
            };
            Some(target)
        } else {
            None
        };
        self.desk.open(which);
        self.ns_resume = None;
        self.ns_cursor = None;
        if which == Picker::Cluster {
            self.reopen_find();
        }
        self.highlight = 0;
        self.picker_page = 0;
        self.notice = None;
    }
    fn options(&self) -> Vec<String> {
        let mut choices: Vec<String> = if self.desk.picker == Some(Picker::Namespace) {
            let q = self.desk.filter.text.to_lowercase();
            self.list(self.grid.active().unwrap_or(0))
                .namespaces
                .iter()
                .filter(|v| v.to_lowercase().contains(&q))
                .cloned()
                .collect()
        } else {
            self.quick_choices()
        };
        if self.desk.picker == Some(Picker::Namespace) {
            choices.insert(0, "All namespaces".into());
        }
        choices
    }
    fn choose(&mut self, v: &str) {
        if self.network_locked() {
            return;
        }
        let v = if self.desk.picker == Some(Picker::Namespace) && v == "All namespaces" {
            ""
        } else {
            v
        };
        if self.desk.picker == Some(Picker::Namespace) {
            self.invalidate_namespace();
            if self.desk.picker.is_none() {
                return;
            }
            self.desk.picker = None;
            self.ns_owner = None;
            self.ns_cursor = None;
            self.desk.filter = TextEdit::default();
            let Some(id) = self.grid.active() else { return };
            if !self.list(id).current().kind.namespaced() || self.list(id).current().ns == v {
                return;
            }
            self.grid.inspection.leave();
            self.list_mut(id).open(Picker::Namespace);
            self.list_mut(id).choose(v);
            self.clear_checks(id);
            if self.demo {
                fixture::populate_list(self.list_mut(id))
            }
            return;
        }
        if self.desk.picker != Some(Picker::Cluster) || self.manager.context_disabled(v) {
            return;
        }
        self.previous_session = None;
        if let Some(i) = self.desk.tabs.iter().position(|t| t.cluster == v) {
            self.desk.picker = None;
            if self.desk.active != i {
                self.switch(i)
            }
            return;
        }
        if !self.desk.current().cluster.is_empty() {
            self.freeze_grid();
            self.desk.tabs.push(Tab::default());
            self.desk.switch(self.desk.tabs.len() - 1);
        }
        self.desk.choose(v);
        self.thaw_grid()
    }
    fn reorder_cluster(&mut self, from: usize, to: usize) {
        if from == to || from >= self.desk.tabs.len() || to >= self.desk.tabs.len() {
            return;
        }
        let active = self.desk.current().cluster.clone();
        let tab = self.desk.tabs.remove(from);
        self.desk.tabs.insert(to, tab);
        self.desk.active = self
            .desk
            .tabs
            .iter()
            .position(|tab| tab.cluster == active)
            .unwrap();
    }
    fn switch(&mut self, i: usize) {
        if i >= self.desk.tabs.len() || self.desk.active == i || self.network_locked() {
            return;
        }
        self.freeze_grid();
        self.desk.switch(i);
        self.thaw_grid()
    }
    fn close_others(&mut self, keep: usize) {
        if keep >= self.desk.tabs.len() {
            return;
        }
        self.switch(keep);
        for i in (0..self.desk.tabs.len()).rev() {
            if i != keep {
                self.close(i)
            }
        }
    }
    fn close_all(&mut self) {
        // Closing parked tabs first avoids reconnecting every cluster in turn.
        self.close_others(self.desk.active);
        self.close(0);
    }
    fn close_right(&mut self, idx: usize) {
        if idx >= self.desk.tabs.len() {
            return;
        }
        if self.desk.active > idx {
            self.switch(idx);
        }
        for i in (idx + 1..self.desk.tabs.len()).rev() {
            self.close(i)
        }
    }
    fn close(&mut self, i: usize) {
        if i >= self.desk.tabs.len() {
            return;
        }
        let current = self.desk.active == i;
        let name = self.desk.tabs[i].cluster.clone();
        if current {
            self.freeze_grid()
        }
        self.saved.remove(&name);
        if self.desk.tabs.len() == 1 {
            *self.desk.tab() = Tab::default();
            self.desk.watch();
            self.pick(Picker::Cluster)
        } else {
            self.desk.close(i);
            if current {
                self.thaw_grid()
            }
        }
        self.close_vcluster(&name);
    }
    fn context_off(&mut self, cluster: &str) {
        if let Some(i) = self.desk.tabs.iter().position(|t| t.cluster == cluster) {
            self.close(i);
        }
    }
    fn login_ready(&mut self, cluster: &str) {
        // Never retarget the active pane after switching tabs during a login.
        // Inactive grids subscribe again when restored.
        if self.desk.current().cluster != cluster
            || !self.desk.ready
            || self.manager.context_disabled(cluster)
        {
            return;
        }
        self.grid.watch_errors.clear();
        if self.grid.pane_of(0).is_some() {
            self.desk.retry_list();
        }
        for d in self.grid.lists.values_mut() {
            d.retry_list();
        }
        self.grid.sidebar.suspend();
        self.grid.sidebar.refresh();
        self.sync_counts();
        self.refresh_link();
    }
    fn category(&mut self, k: Kind) {
        // A release can finish both a click and a zero-distance drag.
        // Re-selecting the active list must not consume a history entry.
        if self
            .grid
            .active()
            .is_none_or(|id| self.list(id).current().kind != k)
            || self.grid.inspection.active.is_some()
        {
            self.record();
        }
        self.open_list(k);
    }
    fn refresh_list(&mut self, id: Id) {
        self.list_mut(id).retry_list();
        self.invalidate_namespace();
        self.grid.sidebar.refresh();
        self.refresh_vclusters();
        self.sync_counts();
        if self.demo {
            fixture::populate_list(self.list_mut(id))
        }
    }
    fn select(&mut self, key: &str) {
        self.record();
        self.select_from(self.grid.active().unwrap_or(0), key)
    }
    fn restart_logs(&mut self) {
        self.log_mut().start_logs();
        if self.demo {
            fixture::logs(self.log_mut())
        }
    }
    fn visible(&self) -> Vec<&str> {
        self.visible_in(self.grid.active().unwrap_or(0))
    }
    fn visible_in(&self, id: Id) -> Vec<&str> {
        let q = self
            .filter(id)
            .map(|f| &f.query)
            .map(|edit| edit.text.trim().to_lowercase())
            .unwrap_or_default();
        self.list(id)
            .inventory
            .visible
            .iter()
            .filter(|k| self.list(id).inventory.rows[*k].matches_search(&q))
            .map(String::as_str)
            .collect()
    }
    fn move_row(&mut self, down: bool) -> Option<String> {
        self.move_by(if down { 1 } else { -1 })
    }
    fn move_by(&mut self, delta: isize) -> Option<String> {
        let id = self.grid.active()?;
        let keys = self.visible();
        if keys.is_empty() {
            return None;
        }
        let current = keys
            .iter()
            .position(|k| self.list(id).selected.as_deref() == Some(*k));
        let next = if delta > 0 {
            current.map_or(0, |i| i.saturating_add_signed(delta).min(keys.len() - 1))
        } else {
            current.map_or(keys.len() - 1, |i| i.saturating_add_signed(delta))
        };
        let name = keys[next].to_owned();
        self.select(&name);
        Some(view::key_in(id, &format!("res-{name}")))
    }
    fn search_commands(&mut self) {
        self.menu = None;
        self.notice = None;
        self.reset_palette();
        self.commands = Some(TextEdit::default());
    }
    fn key(&mut self, e: &rune::KeyEvent) -> bool {
        if self.mcp.open {
            if e.key == Key::Escape {
                self.close_mcp();
            }
            return true;
        }
        if self.shortcuts_open {
            if self.bindings.capture(e) {
                return true;
            }
            if e.key == Key::Escape {
                self.shortcuts_open = false;
                return true;
            }
            return false;
        }
        if self.commands.is_some() {
            return self.palette_key(e);
        }
        if e.key == Key::Escape && self.menu.take().is_some() {
            return true;
        }
        if self.notice.is_some() && e.key == Key::Escape {
            self.notice = None;
            return true;
        }
        if self.desk.picker == Some(Picker::Namespace) {
            return self.namespace_key(e, None);
        }
        if self.desk.picker.is_some() {
            if self.picker_page != 0 && self.desk.picker == Some(Picker::Cluster) {
                if e.key == Key::Escape {
                    if self.picker_page != 1 || !self.cancel_group_edit() {
                        self.close_picker();
                    }
                    return true;
                }
                return false;
            }
            if matches!(e.key, Key::Up | Key::Down) && self.desk.picker == Some(Picker::Cluster) {
                self.manager.keyboard(true);
            }
            let options = self.options();
            match e.key {
                Key::Escape => self.desk.picker = None,
                Key::Down => {
                    self.highlight = (self.highlight + 1).min(options.len().saturating_sub(1))
                }
                Key::Up => self.highlight = self.highlight.saturating_sub(1),
                Key::Enter => {
                    if let Some(option) =
                        options.get(self.highlight.min(options.len().saturating_sub(1)))
                    {
                        self.choose(option)
                    }
                }
                _ => return false,
            }
        } else {
            let action = self.bindings.global(e);
            match action {
                Some("app.search" | "app.palette") => self.search_commands(),
                Some("app.switch") => {
                    self.search_commands();
                    self.commands = Some(TextEdit::new("> switch cluster "));
                }
                Some("app.compare") => self.compare_empty(),
                Some("app.create") if !self.desk.current().cluster.is_empty() => {
                    self.open_panel(Page::Create)
                }
                Some("app.appearance") => self.open_panel(Page::Appearance),
                Some("app.terminal") => self.open_panel(Page::Terminal),
                Some("app.ask") => {
                    if self.grid.inspection.active.is_none() && self.inspected().item().is_some() {
                        self.resource_chat()
                    } else {
                        self.open_panel(Page::Chat)
                    }
                }
                Some("app.new") => self.pick(Picker::Cluster),
                Some("app.split" | "app.stack") if !self.desk.current().cluster.is_empty() => {
                    self.split(self.grid.focus, action == Some("app.stack"))
                }
                Some("app.back" | "app.macBack" | "app.prev") => self.navigate(false),
                Some("app.forward" | "app.macForward" | "app.next") => self.navigate(true),
                Some("app.closeAll") => self.close_all(),
                Some("app.close") => self.close(self.desk.active),
                Some(a) if a.starts_with("app.tab") => {
                    let index = (a.as_bytes()[7] - b'1') as usize;
                    if index < self.desk.tabs.len() {
                        self.switch(index)
                    }
                }
                _ if e.is_command('t') && e.mods.alt => self.close_others(self.desk.active),
                _ if e.is_command('r') => {
                    if self.grid.inspection.active.is_some() {
                        self.refresh_link()
                    } else if let Some(id) = self.grid.active() {
                        self.refresh_list(id)
                    }
                }
                _ if e.key == Key::Escape => {
                    if let Some(link) = self.grid.inspection.active.clone() {
                        self.close_link(&link)
                    } else if self.logging() {
                        self.close_logs()
                    } else {
                        self.inspected_mut().deselect()
                    }
                }
                _ => return false,
            }
        }
        true
    }

    fn list_shortcut(&mut self, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
        let Some(id) = self.grid.active() else {
            return false;
        };
        if self.list_blocked(id) {
            return false;
        }
        let key = tx.focused().unwrap_or_default();
        let in_search = key == view::key_in(id, "resource-search");
        let in_row = key.starts_with(&view::key_in(id, "res-"));
        if self.desk.picker.is_some() || self.menu.is_some() {
            return false;
        }
        let global = self.bindings.resolve("app.", e);
        let kind = self.list(id).current().kind;
        let to_tree = |tx: &mut rune::Tx| tx.focus_when_shown(kind.1, true);
        let to_detail = |tx: &mut rune::Tx| tx.focus_when_shown("detail-tab", true);
        let to_list = |tx: &mut rune::Tx| {
            if let Some(name) = self
                .list(id)
                .selected
                .as_deref()
                .or_else(|| self.visible().first().copied())
            {
                let key = view::key_in(id, &format!("res-{name}"));
                tx.focus_when_shown(key.clone(), true);
                tx.scroll_into_view(key);
            } else {
                tx.focus_when_shown(view::key_in(id, "resource-search"), true);
            }
        };
        let details = self.inspected().item().is_some() && !self.collapsed;
        if matches!(global, Some("app.focusNext" | "app.focusPrev"))
            && (in_row || key == kind.1 || key == "detail-tab")
        {
            match (global == Some("app.focusNext"), in_row, key == "detail-tab") {
                (true, true, _) if details => to_detail(tx),
                (true, false, false) | (false, _, true) => to_list(tx),
                (false, false, false) if details => to_detail(tx),
                (false, false, false) => to_list(tx),
                _ => to_tree(tx),
            }
            return true;
        }
        let Some(action) = self.bindings.resolve("list.", e) else {
            return false;
        };
        if !in_row && !(in_search && action == "list.clear") {
            return false;
        }
        match action {
            "list.search" => tx.focus(view::key_in(id, "resource-search"), false),
            "list.reload" => self.refresh_list(id),
            "list.clear" => {
                if !self.filter_mut(id).query.text.is_empty() {
                    self.filter_mut(id).query = TextEdit::default();
                } else {
                    to_tree(tx);
                }
            }
            "list.tree" => to_tree(tx),
            "list.enter" | "list.details" => {
                if let Some(name) = key.strip_prefix(&view::key_in(id, "res-"))
                    && self.list(id).inventory.rows.contains_key(name)
                {
                    self.select(name);
                    self.collapsed = false;
                    to_detail(tx);
                }
            }
            _ => {
                let delta = match action {
                    "list.up" | "list.k" => -1,
                    "list.down" | "list.j" => 1,
                    "list.pageUp" => -10,
                    "list.pageDown" => 10,
                    _ => return false,
                };
                if let Some(key) = self.move_by(delta) {
                    tx.focus_when_shown(key.clone(), true);
                    tx.scroll_into_view(key);
                }
            }
        }
        true
    }
}
fn workspace_spec() -> AppSpec<Workspace> {
    AppSpec::<Workspace> {
        min_size: Some((900., 560.)),
        setup: Some(|s, wake| s.space_images = Some(rune::ImageCache::new(wake))),
        scenes: &[
            ("stress", fixture::stress),
            ("members-dark", |w| fixture::open(w, "members", true)),
            ("picker-dark", |w| fixture::open(w, "picker", true)),
            ("picker-light", |w| fixture::open(w, "picker", false)),
            ("split-dark", |w| fixture::open(w, "split", true)),
            ("split-light", |w| fixture::open(w, "split", false)),
            ("stack-dark", |w| fixture::open(w, "stack", true)),
            ("stack-light", |w| fixture::open(w, "stack", false)),
            ("pods-dark", |w| fixture::open(w, "pods", true)),
            ("pods-light", |w| fixture::open(w, "pods", false)),
            ("offline-dark", |w| fixture::open(w, "offline", true)),
            ("dropped-dark", |w| fixture::open(w, "dropped", true)),
            ("syncing-dark", |w| fixture::open(w, "syncing", true)),
            ("stale-dark", |w| fixture::open(w, "stale", true)),
            ("detail-dark", |w| fixture::open(w, "detail", true)),
            ("detail-light", |w| fixture::open(w, "detail", false)),
            ("logs-dark", |w| fixture::open(w, "logs", true)),
            ("logs-light", |w| fixture::open(w, "logs", false)),
        ],
        #[cfg(target_os = "macos")]
        families: ("System Font", "Menlo"),
        poll: Some(|s, clock, tx| {
            let palette = s.poll_palette(clock, tx);
            let picker = s.poll_topology_picker(clock, tx);
            let comparison = s.poll_comparison(clock, tx);
            let changed = s.poll_cluster_click(clock, tx);
            let prompt = s.poll_star(clock, tx);
            prompt
                || (!s.star.open && s.poll_tour(clock, tx))
                || changed
                || picker
                || comparison
                || palette
        }),
        on_key: Some(|s, e, tx| {
            s.star.touched();
            if s.star.open {
                return false;
            }
            if s.mcp.open {
                return s.key(e);
            }
            if s.tour.step.is_some() && !s.tour.paused {
                if e.key == Key::Escape {
                    s.tour.finish();
                    return true;
                }
                return false;
            }
            if s.commands.is_some() {
                let used = s.palette_key(e);
                if used
                    && s.commands.is_some()
                    && matches!(e.key, Key::Up | Key::Down | Key::Home | Key::End)
                {
                    tx.scroll_into_view(format!("command-{}", s.command_index));
                }
                return used;
            }
            if s.panel.page == Page::Rightsizing
                && s.panel.cost.evidence.is_none()
                && !s.panel.cost.help
                && tx.focused() != Some("panel-filter")
                && matches!(&e.key, Key::Text(t) if t=="/")
            {
                tx.focus("panel-filter", false);
                return true;
            }
            if s.panel.page == Page::Topology && s.desk.picker.is_none() {
                if e.is_command('f')
                    || (tx.focused() != Some("topo-search")
                        && matches!(&e.key, Key::Text(t) if t=="/"))
                {
                    tx.focus("topo-search", false);
                    return true;
                }
                if s.topology_key(e) {
                    return true;
                }
            } else if s.panel.page == Page::Compare {
                if e.key == Key::Escape && s.desk.picker.is_none() && s.commands.is_none() {
                    let c = &mut s.panel.comparison;
                    if c.edit.take().is_none() {
                        if c.queries.iter().any(|q| !q.text.is_empty()) {
                            c.queries = Default::default();
                        } else {
                            s.panel_close()
                        }
                    }
                    return true;
                }
            } else if s.network_pinned() {
                if s.network_locked() {
                    return s.panel_key(e);
                }
                if s.desk.picker.is_none() && s.network_on(s.grid.focus) && s.panel_key(e) {
                    return true;
                }
            } else if s.panel.page != Page::Closed && s.panel.page != Page::Topology {
                return s.panel_key(e);
            }
            if s.shortcuts_open && s.bindings.capture(e) {
                return true;
            }
            if s.shortcuts_open && (e.is_command('f') || e.is_command('F')) {
                tx.focus("shortcut-search", false);
                return true;
            }
            if s.commands.is_some() || s.shortcuts_open {
                let used = s.key(e);
                if s.commands.is_some() && matches!(e.key, Key::Up | Key::Down) {
                    tx.scroll_into_view(format!("command-{}", s.command_index));
                }
                return used;
            }
            if s.desk.picker.is_some() && e.is_command('f') {
                tx.focus(
                    if s.picker_page == 1 {
                        "group-search"
                    } else {
                        "picker-search"
                    },
                    false,
                );
                return true;
            }
            if s.desk.picker.is_none() {
                if s.logging() && s.bindings.resolve("logs.", e) == Some("logs.find") {
                    tx.focus("log-search", false);
                    return true;
                }
                if s.list_shortcut(e, tx) {
                    return true;
                }
                if s.bindings.resolve("tree.", e) == Some("tree.find") {
                    tx.focus("tree-search", false);
                    return true;
                }
            }
            if s.desk.picker == Some(Picker::Namespace) {
                return s.namespace_key(e, Some(tx));
            }
            let used = s.key(e);
            if used && s.desk.picker.is_some() && matches!(e.key, Key::Up | Key::Down) {
                if let Some(v) = s.options().get(s.highlight) {
                    tx.scroll_into_view(format!("choice-{v}"))
                }
            }
            used
        }),
        ..AppSpec::new(
            "Kanivet Workspace",
            (1440., 900.),
            Workspace::startup,
            view::render,
        )
    }
}
fn main() {
    let app = App::new(workspace_spec());
    #[cfg(target_os = "macos")]
    let app = app.titlebar(rune::Titlebar::new(44.)).chrome(rune::Chrome {
        full_size_content: true,
        traffic_lights: Some((14., 13.)),
        drag_regions: true,
    });
    let app = app.font_smoothing(rune::FontSmoothing::Off);
    let handle = app.handle();
    app.on_ready(move |_| {
        if std::env::var("KANIVET_WORKSPACE_DEMO").as_deref() == Ok("1")
            || std::env::args().any(|s| s == "--scene")
        {
            return;
        }
        let (sender, events, worker) = engine::start();
        let handle = handle.clone();
        handle.update(move |w, _| {
            w.desk.tx = Some(sender);
            w.desk.worker = Some(worker)
        });
        thread::spawn(move || {
            let mut last_saved = None;
            let mut next_save = std::time::Instant::now() + Duration::from_secs(1);
            loop {
                let mut batch = Vec::new();
                match events
                    .recv_timeout(next_save.saturating_duration_since(std::time::Instant::now()))
                {
                    Ok(event) => batch.push(event),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                batch.extend(events.try_iter().take(15));
                let (ack, done) = mpsc::channel();
                let checkpoint = std::time::Instant::now() >= next_save;
                if checkpoint {
                    next_save = std::time::Instant::now() + Duration::from_secs(1);
                }
                handle.update(move |w, tx| {
                    tx.instant();
                    w.receive(batch);
                    if checkpoint {
                        w.poll_topology();
                        w.poll_argo();
                        w.poll_cnpg();
                        w.poll_gitops();
                        w.poll_chat();
                        w.poll_mcp();
                        w.poll_vclusters();
                        w.poll_images();
                        w.poll_node_pods();
                        w.poll_node_load();
                        w.poll_forwards();
                        w.poll_inspector_metrics();
                        w.poll_health();
                        w.poll_timelines();
                        w.poll_report_links();
                        if !w.demo && matches!(w.panel.page, Page::FinOps | Page::Rightsizing) {
                            w.poll_cost_reports();
                        }
                        w.poll_manager()
                    }
                    let _ = ack.send(if checkpoint {
                        layout::checkpoint(w)
                    } else {
                        None
                    });
                });
                let Ok(pending) = done.recv() else { break };
                if let Some(snapshot) = pending
                    && last_saved.as_ref() != Some(&snapshot)
                {
                    match layout::write(&snapshot, false) {
                        Ok(()) => last_saved = Some(snapshot),
                        Err(err) => eprintln!("Could not checkpoint workspace: {err}"),
                    }
                }
            }
        });
    })
    .on_quit_cleanup(Duration::from_secs(3), |w, cleanup, _| {
        if let Err(err) = layout::save(w) {
            eprintln!("Could not save workspace layout: {err}")
        }
        w.desk.send(engine::Request::Quit);
        let worker = w.desk.worker.take();
        thread::spawn(move || {
            if let Some(worker) = worker {
                let _ = worker.join();
            }
            cleanup.finish();
        });
    })
    .run()
}
