#![forbid(unsafe_code)]
#[path = "workspace/actions.rs"]
mod actions;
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
    Container,
    Limit,
    LogTab,
}

#[cfg(test)]
#[path = "workspace/benchmark.rs"]
mod benchmark;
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
    panel: actions::Panel,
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
    shortcut_query: TextEdit,
    commands: Option<TextEdit>,
    command_index: usize,
    wrap: bool,
    highlight: usize,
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
        self.desk.open(which);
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
        let v = if self.desk.picker == Some(Picker::Namespace) && v == "All namespaces" {
            ""
        } else {
            v
        };
        if self.desk.picker == Some(Picker::Namespace) {
            self.desk.picker = None;
            let Some(id) = self.grid.active() else { return };
            self.grid.inspection.leave();
            self.list_mut(id).open(Picker::Namespace);
            self.list_mut(id).choose(v);
            self.filter_mut(id).checked.clear();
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
        if i >= self.desk.tabs.len() || self.desk.active == i {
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
        let id = self.grid.active()?;
        let keys = self.visible();
        if keys.is_empty() {
            return None;
        }
        let current = keys
            .iter()
            .position(|k| self.list(id).selected.as_deref() == Some(*k));
        let next = if down {
            current.map_or(0, |i| (i + 1).min(keys.len() - 1))
        } else {
            current.map_or(keys.len() - 1, |i| i.saturating_sub(1))
        };
        let name = keys[next].to_owned();
        self.select(&name);
        Some(view::key_in(id, &format!("res-{name}")))
    }
    fn search_commands(&mut self) {
        self.menu = None;
        self.notice = None;
        self.command_index = 0;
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
            if e.key == Key::Escape {
                self.shortcuts_open = false;
                return true;
            }
            return false;
        }
        if self.commands.is_some() {
            match e.key {
                Key::Escape => self.commands = None,
                Key::Down => {
                    self.command_index =
                        (self.command_index + 1).min(view::commands(self).len().saturating_sub(1))
                }
                Key::Up => self.command_index = self.command_index.saturating_sub(1),
                Key::Enter => {
                    if let Some(action) = view::commands(self).get(self.command_index) {
                        action.run(self)
                    }
                }
                Key::Tab => {
                    let query = self.commands.take().unwrap_or_default();
                    self.open_panel(Page::Chat);
                    if self.panel.page == Page::Chat {
                        self.panel.first = query
                    }
                }
                _ => return false,
            }
            return true;
        }
        if e.is_command('k') && self.desk.picker.is_none() {
            self.search_commands();
            return true;
        }
        if e.key == Key::Escape && self.menu.take().is_some() {
            return true;
        }
        if self.notice.is_some() && e.key == Key::Escape {
            self.notice = None;
            return true;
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
        } else if e.is_command('j') {
            if self.grid.inspection.active.is_none() && self.inspected().item().is_some() {
                self.resource_chat()
            } else {
                self.open_panel(Page::Chat)
            }
        } else if e.is_command('t') && e.mods.alt {
            self.close_others(self.desk.active)
        } else if e.is_command('t') {
            self.pick(Picker::Cluster)
        } else if e.is_command('\\') && !self.desk.current().cluster.is_empty() {
            self.split(self.grid.focus, e.mods.shift)
        } else if e.is_command('[') || e.is_command(']') {
            self.navigate(e.is_command(']'))
        } else if e.is_command('w') {
            if e.mods.shift {
                self.close_all()
            } else {
                self.close(self.desk.active)
            }
        } else if e.is_command('r') {
            if self.grid.inspection.active.is_some() {
                self.refresh_link()
            } else if let Some(id) = self.grid.active() {
                self.refresh_list(id)
            }
        } else if e.key == Key::Escape {
            if let Some(link) = self.grid.inspection.active.clone() {
                self.close_link(&link)
            } else if self.logging() {
                self.close_logs()
            } else {
                self.inspected_mut().deselect()
            }
        } else if let Some(i) =
            (0..self.desk.tabs.len().min(9)).find(|i| e.is_command((b'1' + *i as u8) as char))
        {
            self.switch(i)
        } else {
            return false;
        }
        true
    }
}
fn main() {
    let app = App::new(AppSpec::<Workspace> {
        min_size: Some((900., 560.)),
        scenes: &[
            ("stress", fixture::stress),
            ("picker-dark", |w| fixture::open(w, "picker", true)),
            ("picker-light", |w| fixture::open(w, "picker", false)),
            ("split-dark", |w| fixture::open(w, "split", true)),
            ("split-light", |w| fixture::open(w, "split", false)),
            ("stack-dark", |w| fixture::open(w, "stack", true)),
            ("stack-light", |w| fixture::open(w, "stack", false)),
            ("pods-dark", |w| fixture::open(w, "pods", true)),
            ("pods-light", |w| fixture::open(w, "pods", false)),
            ("detail-dark", |w| fixture::open(w, "detail", true)),
            ("detail-light", |w| fixture::open(w, "detail", false)),
            ("logs-dark", |w| fixture::open(w, "logs", true)),
            ("logs-light", |w| fixture::open(w, "logs", false)),
        ],
        #[cfg(target_os = "macos")]
        families: ("System Font", "Menlo"),
        poll: Some(Workspace::poll_cluster_click),
        on_key: Some(|s, e, tx| {
            if s.mcp.open {
                return s.key(e);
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
            } else if s.panel.page != Page::Closed && s.panel.page != Page::Topology {
                return s.panel_key(e);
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
            if e.is_command('f') || e.is_command('F') {
                tx.focus(
                    if s.desk.picker == Some(Picker::Cluster) && s.picker_page == 1 {
                        "group-search"
                    } else if s.desk.picker.is_some() {
                        "picker-search"
                    } else if s.logging() {
                        "log-search"
                    } else {
                        "tree-search"
                    },
                    false,
                );
                return true;
            }
            if s.desk.picker.is_none()
                && matches!(e.key, Key::Up | Key::Down)
                && tx.focused().is_some_and(|k| k.contains("res-"))
            {
                if let Some(key) = s.move_row(e.key == Key::Down) {
                    tx.focus_when_shown(key.clone(), true);
                    tx.scroll_into_view(key)
                }
                return true;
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
    });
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
                        w.compare_query();
                        w.poll_chat();
                        w.poll_mcp();
                        w.poll_vclusters();
                        w.poll_images();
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
