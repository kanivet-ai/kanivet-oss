// Resource tabs own subscriptions. The pane tree only determines where those
// tabs are drawn, so moving a tab does not replace its watch or log stream.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
#[path = "node_load.rs"]
mod node_load;
pub type Id = u32;
#[derive(Clone, Debug)]
pub enum Node {
    Leaf(Id),
    Split {
        key: Id,
        horizontal: bool,
        ratio: f32,
        a: Box<Node>,
        b: Box<Node>,
    },
}
impl Node {
    pub(super) fn first_leaf(&self) -> Id {
        match self {
            Self::Leaf(id) => *id,
            Self::Split { a, .. } => a.first_leaf(),
        }
    }

    pub(super) fn sibling(&self, target: Id) -> Option<&Self> {
        let Self::Split { a, b, .. } = self else {
            return None;
        };
        if matches!(**a, Self::Leaf(id) if id == target) {
            Some(b)
        } else if matches!(**b, Self::Leaf(id) if id == target) {
            Some(a)
        } else {
            a.sibling(target).or_else(|| b.sibling(target))
        }
    }

    pub(super) fn split(&mut self, source: Id, new_id: Id, horizontal: bool, before: bool) -> bool {
        match self {
            Self::Leaf(id) if *id == source => {
                *self = Self::Split {
                    key: new_id,
                    horizontal,
                    ratio: 0.5,
                    a: Box::new(Self::Leaf(if before { new_id } else { source })),
                    b: Box::new(Self::Leaf(if before { source } else { new_id })),
                };
                true
            }
            Self::Leaf(_) => false,
            Self::Split { a, b, .. } => {
                a.split(source, new_id, horizontal, before)
                    || b.split(source, new_id, horizontal, before)
            }
        }
    }
    pub(super) fn remove(&mut self, target: Id) {
        if let Self::Split { a, b, .. } = self {
            if matches!(**a,Self::Leaf(id) if id==target) {
                *self = (**b).clone()
            } else if matches!(**b,Self::Leaf(id) if id==target) {
                *self = (**a).clone()
            } else {
                a.remove(target);
                b.remove(target)
            }
        }
    }
    pub fn resize(&mut self, id: Id, split: f32) {
        if let Self::Split {
            key, ratio, a, b, ..
        } = self
        {
            if *key == id {
                *ratio = split.clamp(0.2, 0.8)
            } else {
                a.resize(id, split);
                b.resize(id, split)
            }
        }
    }
    pub fn bounds(&self, area: Bounds, leaves: &mut Vec<(Id, Bounds)>) {
        match self {
            Self::Leaf(n) => leaves.push((*n, area)),
            Self::Split {
                horizontal,
                ratio,
                a,
                b,
                ..
            } => {
                let (left, right) = area.divide(*horizontal, *ratio);
                a.bounds(left, leaves);
                b.bounds(right, leaves)
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Bounds {
    pub fn divide(self, horizontal: bool, ratio: f32) -> (Self, Self) {
        if horizontal {
            let d = (self.h * ratio).round().clamp(0., self.h);
            (
                Self { h: d, ..self },
                Self {
                    y: self.y + d,
                    h: self.h - d,
                    ..self
                },
            )
        } else {
            let d = (self.w * ratio).round().clamp(0., self.w);
            (
                Self { w: d, ..self },
                Self {
                    x: self.x + d,
                    w: self.w - d,
                    ..self
                },
            )
        }
    }
    pub fn hit(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Top,
    Bottom,
    Left,
    Right,
    Center,
}
#[derive(Clone, Copy)]
pub struct DropTarget {
    pub pane: Id,
    pub b: Bounds,
    pub zone: Zone,
    pub same: bool,
}
#[derive(Default, Clone)]
pub struct Leaf {
    pub tabs: Vec<Id>,
    pub active: Option<Id>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub id: Id,
    pub key: String,
    pub uid: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub link: Option<inspection::Link>,
    pub pane: Id,
    pub kind: Kind,
    pub selected: Option<(String, String)>,
}
#[derive(Default)]
pub struct Choices {
    // Bind checkboxes to UIDs so name reuse cannot retarget an action.
    pub checked: BTreeMap<String, String>,
    pub query: TextEdit,
}
#[derive(Default)]
pub struct LogOptions {
    pub regex: bool,
    pub log_filter: bool,
    pub match_case: bool,
    pub levels: BTreeSet<usize>,
    pub active_match: Option<u64>,
    pub detached: bool,
    pub cache: std::cell::RefCell<view::LogIndex>,
}
pub struct LogTab {
    pub id: Id,
    pub key: String,
    pub uid: String,
    pub options: LogOptions,
}
pub struct RangeAnchor {
    pub id: Id,
    pub watch: u64,
    pub key: String,
    pub uid: String,
}
pub struct Grid {
    pub range_anchor: Option<RangeAnchor>,
    node_load: node_load::State,
    pub images: BTreeMap<u64, images::ImageTab>,
    pub inspection: inspection::State,
    pub comparison: Option<Box<actions::Panel>>,
    pub topology: Option<Box<actions::Panel>>,
    pub network: Option<Box<actions::Panel>>,
    pub diagnosis: Option<Box<actions::Panel>>,
    pub sidebar: counts::Sidebar,
    // Preserve watch failures while this cluster is parked. Never persist them.
    pub watch_errors: BTreeMap<Id, (u64, String)>,
    pub root: Node,
    // Electron gives a promoted leaf its split parent's identity. Keep
    // stable Rune keys and watch owners even when leaf zero stops being root.
    pub original_promoted: bool,
    pub leaves: BTreeMap<Id, Leaf>,
    pub focus: Id,
    pub highlighted: Id,
    // Tree selection can outlive the last list. Store the resource kind
    // separately so it never keeps a tab or subscription alive.
    pub empty_selection: Option<Kind>,
    pub empty_network_selection: bool,
    pub lists: BTreeMap<Id, Desk>,
    pub pinned: BTreeSet<Id>,
    pub filters: BTreeMap<(Id, &'static str), Choices>,
    pub streams: Vec<LogTab>,
    pub inspector: Id,
    pub pins: Vec<Bookmark>,
    pub logs: Id,
    pub detail_tab: Option<Bookmark>,
    pub detail_front: bool,
    pub centered: Option<Id>,
    pub log_front: bool,
    pub inspector_collapsed: bool,
    pub back: Vec<Location>,
    pub forward: Vec<Location>,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            range_anchor: None,
            node_load: Default::default(),
            inspection: Default::default(),
            images: Default::default(),
            comparison: None,
            topology: None,
            network: None,
            diagnosis: None,
            sidebar: Default::default(),
            watch_errors: Default::default(),
            root: Node::Leaf(0),
            original_promoted: false,
            leaves: BTreeMap::from([(
                0,
                Leaf {
                    tabs: vec![0],
                    active: Some(0),
                },
            )]),
            focus: 0,
            highlighted: 0,
            empty_selection: None,
            empty_network_selection: false,
            lists: BTreeMap::new(),
            filters: BTreeMap::new(),
            pinned: BTreeSet::new(),
            streams: vec![],
            inspector: 0,
            pins: Vec::new(),
            logs: 0,
            detail_tab: None,
            detail_front: false,
            centered: None,
            log_front: false,
            inspector_collapsed: false,
            back: vec![],
            forward: vec![],
        }
    }
}
impl Grid {
    pub fn pane_of(&self, id: Id) -> Option<Id> {
        self.leaves
            .iter()
            .find(|(_, l)| l.tabs.contains(&id))
            .map(|(i, _)| *i)
    }
    pub fn active(&self) -> Option<Id> {
        self.leaves.get(&self.focus)?.active
    }
    pub fn focus_list(&mut self, id: Id) {
        if let Some(pane) = self.pane_of(id) {
            if self.active() != Some(id) {
                self.range_anchor = None;
            }
            self.park_images(pane);
            if self.detail_tab.as_ref().and_then(|b| self.pane_of(b.id)) == Some(pane) {
                self.detail_front = false;
            }
            self.focus = pane;
            self.highlighted = id;
            self.empty_selection = None;
            self.empty_network_selection = false;
            self.leaves.get_mut(&pane).unwrap().active = Some(id);
            if self.centered == Some(pane) {
                self.log_front = false
            }
        }
    }
    pub fn shows_close(&self, pane: Id) -> bool {
        pane != 0 || self.original_promoted
    }
    fn can_close(&self, pane: Id) -> bool {
        self.shows_close(pane) && self.leaves.len() > 1 && self.leaves.contains_key(&pane)
    }
    pub fn close_empty(&mut self, pane: Id) {
        if self.can_close(pane)
            && self.centered != Some(pane)
            && !self.topology.as_ref().is_some_and(|t| t.graph.pane == pane)
            && !self
                .network
                .as_ref()
                .is_some_and(|t| t.network.pane == Some(pane))
            && !self
                .comparison
                .as_ref()
                .is_some_and(|t| t.comparison.pane == pane)
            && !self.images.values().any(|t| t.pane == pane)
            && self.leaves.get(&pane).is_some_and(|l| l.tabs.is_empty())
            && let Some(sibling) = self.root.sibling(pane)
        {
            self.original_promoted |= matches!(sibling, Node::Leaf(0));
            let adjacent = sibling.first_leaf();
            self.root.remove(pane);
            self.leaves.remove(&pane);
            if self.focus == pane {
                self.focus = adjacent
            }
        }
    }
    pub fn remove(&mut self, id: Id) -> Option<Id> {
        let pane = self.pane_of(id)?;
        let leaf = self.leaves.get_mut(&pane).unwrap();
        let index = leaf.tabs.iter().position(|v| *v == id)?;
        leaf.tabs.remove(index);
        if leaf.active == Some(id) {
            leaf.active = leaf.tabs.get(index).or_else(|| leaf.tabs.last()).copied()
        }
        if leaf.tabs.is_empty() && self.centered == Some(pane) {
            self.log_front = true
        }
        Some(pane)
    }
    pub fn move_list(&mut self, id: Id, pane: Id) {
        if !self.leaves.contains_key(&pane) {
            return;
        }
        if let Some(old) = self.remove(id) {
            self.leaves.get_mut(&pane).unwrap().tabs.insert(0, id);
            self.pinned.insert(id);
            self.focus_list(id);
            self.close_empty(old)
        }
    }
    pub fn move_logs(&mut self, pane: Option<Id>) {
        let old = self.centered;
        self.centered = pane.filter(|id| self.leaves.contains_key(id));
        self.log_front = self.centered.is_some();
        if let Some(id) = self.centered {
            self.focus = id
        }
        if let Some(id) = old {
            self.close_empty(id)
        }
    }
}
impl Workspace {
    pub(crate) fn new_id(&mut self) -> Id {
        self.next_scope = self.next_scope.checked_add(1).expect("exhausted scope ids");
        self.next_scope
    }
    pub fn split(&mut self, pane: Id, horizontal: bool) {
        if self.network_locked() {
            return;
        }
        self.split_at(
            pane,
            if horizontal {
                Zone::Bottom
            } else {
                Zone::Right
            },
        );
    }
    fn split_at(&mut self, pane: Id, zone: Zone) -> Id {
        if zone == Zone::Center {
            return pane;
        }
        let new = self.new_id();
        let horizontal = matches!(zone, Zone::Top | Zone::Bottom);
        let before = matches!(zone, Zone::Top | Zone::Left);
        if self.grid.root.split(pane, new, horizontal, before) {
            self.grid.leaves.insert(new, Leaf::default());
            self.grid.focus = new;
            new
        } else {
            pane
        }
    }
    pub fn target(&self, center: Bounds, pt: [f32; 2], from: Option<Id>) -> Option<DropTarget> {
        let mut leaves = vec![];
        self.grid.root.bounds(center, &mut leaves);
        let (pane, b) = leaves.into_iter().find(|(_, b)| b.hit(pt))?;
        let x = pt[0] - b.x;
        let y = pt[1] - b.y;
        let same = from == Some(pane);
        let zone = if y < 40. {
            Zone::Center
        } else if y < b.h * 0.2 {
            Zone::Top
        } else if y > b.h * 0.8 {
            Zone::Bottom
        } else if x < b.w * 0.2 {
            Zone::Left
        } else if x > b.w * 0.8 {
            Zone::Right
        } else {
            Zone::Center
        };
        if same && zone == Zone::Top {
            return None;
        }
        Some(DropTarget {
            pane,
            b,
            zone,
            same,
        })
    }
    pub fn drop_pane(&mut self, to: DropTarget) -> Id {
        self.split_at(to.pane, to.zone)
    }
    pub fn list(&self, id: Id) -> &Desk {
        if id == 0 {
            &self.desk
        } else {
            &self.grid.lists[&id]
        }
    }
    /// Only the subscription that failed may block the current list. An old
    /// error remains useful on a parked cluster until its watch is replaced.
    pub fn watch_error(&self, id: Id) -> Option<&str> {
        let (watch, reason) = self.grid.watch_errors.get(&id)?;
        self.grid.pane_of(id)?;
        (*watch == self.list(id).watch_id).then_some(reason.as_str())
    }
    pub fn list_blocked(&self, id: Id) -> bool {
        let d = self.list(id);
        !d.current().cluster.is_empty()
            && if d.ready {
                !d.inventory.live && self.watch_error(id) == Some("Disconnected · retrying")
            } else {
                d.backend != "Starting local backend…"
            }
    }
    pub fn list_mut(&mut self, id: Id) -> &mut Desk {
        if id == 0 {
            &mut self.desk
        } else {
            self.grid.lists.get_mut(&id).unwrap()
        }
    }
    pub fn inspected(&self) -> &Desk {
        self.list(self.grid.inspector)
    }
    pub fn inspected_mut(&mut self) -> &mut Desk {
        self.list_mut(self.grid.inspector)
    }
    pub fn log_desk(&self) -> &Desk {
        self.list(self.grid.logs)
    }
    pub fn log_mut(&mut self) -> &mut Desk {
        self.list_mut(self.grid.logs)
    }
    pub fn logging(&self) -> bool {
        self.grid.logs != 0
            && self.log_desk().pane == Pane::Logs
            && self.log_desk().item().is_some()
    }
    pub fn filter(&self, id: Id) -> Option<&Choices> {
        self.grid.filters.get(&(id, self.list(id).current().kind.1))
    }
    pub fn filter_mut(&mut self, id: Id) -> &mut Choices {
        let k = self.list(id).current().kind.1;
        self.grid.filters.entry((id, k)).or_default()
    }
    pub fn freeze_grid(&mut self) {
        self.grid.range_anchor = None;
        self.grid.node_load = Default::default();
        self.freeze_vcluster();
        for tab in self.grid.images.values_mut() {
            tab.suspend()
        }
        self.grid.inspection.suspend();
        self.freeze_comparison();
        self.freeze_topology();
        self.freeze_network();
        let name = self.desk.current().cluster.clone();
        if name.is_empty() {
            return;
        }
        for d in self.grid.lists.values_mut() {
            d.suspend()
        }
        for stream in &self.grid.streams {
            stream.options.cache.take();
        }
        self.grid.sidebar.suspend();
        if !self.demo {
            self.desk.send(engine::Request::Counts(None));
        }
        self.grid.inspector_collapsed = self.collapsed;
        self.saved.insert(name, std::mem::take(&mut self.grid));
        self.menu = None;
    }
    pub fn thaw_grid(&mut self) {
        self.grid = self
            .saved
            .remove(&self.desk.current().cluster)
            .unwrap_or_default();
        for d in self.grid.lists.values_mut() {
            d.ready = self.desk.ready;
            d.watch();
            if self.demo {
                fixture::populate_list(d)
            }
        }
        if self.grid.pane_of(0).is_none() {
            self.desk.suspend()
        } else if self.demo {
            fixture::populate(&mut *self)
        }
        self.collapsed = self.grid.inspector_collapsed;
        self.refresh_context_status();
        self.sync_counts();
        self.thaw_topology();
        self.thaw_comparison();
        self.thaw_network();
        self.refresh_link();
        self.sync_inspection();
        self.thaw_vcluster();
    }
    pub fn receive(&mut self, batch: Vec<engine::Update>) {
        let mut groups = BTreeMap::<Id, Vec<engine::Update>>::new();
        for msg in batch {
            if let engine::Update::Console(id, event) = msg {
                self.panel.terminal_output(id, event);
                continue;
            }
            if let engine::Update::Discovery(id, res) = msg {
                self.discovery_event(id, res);
                continue;
            }
            if let engine::Update::Operation(id, res) = msg {
                if self.node_load_result(id, &res) {
                    continue;
                }
                if self.mcp_response(id, &res) || self.log_review_response(id, &res) {
                    continue;
                }
                if self.vcluster_response(id, &res) {
                    continue;
                }
                if self.image_response(id, &res) {
                    continue;
                }
                if self.inspection_response(id, &res) {
                    continue;
                }
                if let Some(action) = self.manager.pending.remove(&id) {
                    self.managed(action, res);
                    continue;
                }
                if !self.compare_search_result(id, &res) && !self.grid.sidebar.result(id, &res) {
                    self.panel_response(id, res);
                }
                continue;
            }
            if let engine::Update::Counts(epoch, res) = msg {
                self.grid
                    .sidebar
                    .event(epoch, &self.desk.current().cluster, res);
                continue;
            }
            let (msg, disabled) = match msg {
                engine::Update::ContextIndex(names, disabled) => {
                    (engine::Update::Ready(names), Some(disabled))
                }
                msg => (msg, None),
            };
            if matches!(msg, engine::Update::Reset(_) | engine::Update::Ready(_)) {
                self.grid.node_load = Default::default();
                self.grid.sidebar.suspend();
                self.grid.inspection.suspend();
                self.reset_vcluster_requests();
                self.cancel_palette_pick();
                self.manager.reset();
                if let Some(disabled) = disabled {
                    self.manager.initial_disabled(disabled);
                }
                self.log_review = Default::default();
            }
            if matches!(msg, engine::Update::Reset(_)) && self.panel.pending.take().is_some() {
                self.panel.error = "Disconnected. Refresh to check the result.".into();
                self.panel.confirm = None;
            }
            if let Some(id) = msg.owner() {
                groups.entry(id).or_default().push(msg)
            } else {
                for &id in self.grid.lists.keys() {
                    let event = match &msg {
                        engine::Update::Ready(c) => engine::Update::Ready(c.clone()),
                        engine::Update::Reset(e) => engine::Update::Reset(e.clone()),
                        _ => unreachable!(),
                    };
                    groups.entry(id).or_default().push(event);
                }
                groups.entry(0).or_default().push(msg);
            }
        }
        for (id, messages) in groups {
            let watch = self.grid.pane_of(id).is_some() && messages.iter().any(|message| {
                matches!(message, engine::Update::Stream(key, _) if *key > 0 && *key == self.list(id).watch_id)
            });
            if id == 0 {
                let closed =
                    self.grid.pane_of(0).is_none() && !self.desk.current().cluster.is_empty();
                let ready = messages
                    .iter()
                    .any(|e| matches!(e, engine::Update::Ready(_)));
                self.desk.receive_batch(messages);
                if closed && ready {
                    self.desk.suspend()
                }
            } else if let Some(d) = self.grid.lists.get_mut(&id) {
                d.receive_batch(messages)
            }
            if watch {
                let inv = &self.list(id).inventory;
                if inv.live {
                    self.grid.watch_errors.remove(&id);
                } else if inv.sync_started.is_none() && !inv.note.is_empty() {
                    let note = inv.note.clone();
                    self.grid
                        .watch_errors
                        .insert(id, (self.list(id).watch_id, note));
                }
            }
        }
        self.invalidate_namespace();
        self.finish_palette_pick();
        // Old preview settings still require an explicit first restore. Newly
        // saved sessions reopen only after their context is discovered.
        if self.desk.ready
            && self.desk.current().cluster.is_empty()
            && self.previous_session.as_ref().is_some_and(|v| {
                v["reopen"] == true && self.can_restore_cluster(inventory::val(v, "active"))
            })
        {
            session::restore(self)
        }
        self.sync_counts();
        self.sync_groups();
        self.desk.pulse();
        for d in self.grid.lists.values_mut() {
            d.pulse()
        }
        let lists = &self.grid.lists;
        self.grid.pins.retain(|b| {
            let d = if b.id == 0 {
                &self.desk
            } else if let Some(d) = lists.get(&b.id) {
                d
            } else {
                return false;
            };
            !d.inventory.live || d.inventory.rows.get(&b.key).is_some_and(|i| i.uid == b.uid)
        });
        if self.grid.detail_tab.as_ref().is_some_and(|b| {
            self.grid.pane_of(b.id).is_none() || {
                let d = self.list(b.id);
                d.inventory.live && d.inventory.rows.get(&b.key).is_none_or(|i| i.uid != b.uid)
            }
        }) {
            self.grid.detail_tab = None;
            self.grid.detail_front = false;
        }
        // Removing a resource or replacing it under the same name must not
        // silently transfer an open log tab to the other pod.
        let expired: Vec<_> = self
            .grid
            .streams
            .iter()
            .filter(|tab| {
                let d = self.list(tab.id);
                d.inventory.live && d.item().is_none_or(|i| i.uid != tab.uid)
            })
            .map(|tab| tab.id)
            .collect();
        for id in expired {
            self.close_stream(id)
        }
        let state = &self.grid.inspection;
        if self.desk.ready
            && state.active.is_some()
            && state.pending.is_none()
            && state.data.is_none()
        {
            self.refresh_link();
        }
        self.sync_inspection();
    }
    pub fn sidebar_kind(&self) -> Option<Kind> {
        let id = self.grid.highlighted;
        self.grid
            .pane_of(id)
            .map(|_| self.list(id).current().kind)
            .or(self.grid.empty_selection)
    }
    pub fn close_list(&mut self, id: Id) {
        let Some(pane) = self.grid.remove(id) else {
            return;
        };
        let kind = self.list(id).current().kind;
        self.list_mut(id).suspend();
        self.grid.lists.remove(&id);
        self.grid.filters.retain(|(n, _), _| *n != id);
        self.grid.pinned.remove(&id);
        self.grid.pins.retain(|b| b.id != id);
        if !self.topology_on(pane) && !self.comparison_on(pane) && !self.network_on(pane) {
            self.grid.close_empty(pane);
        }
        if self.grid.highlighted == id {
            let next = self
                .grid
                .active()
                .or_else(|| self.grid.leaves.values().find_map(|leaf| leaf.active));
            self.grid.highlighted = next.unwrap_or(0);
            self.grid.empty_selection = next.is_none().then_some(kind);
        }
        if self.grid.inspector == id {
            self.grid.inspector = self.grid.active().unwrap_or(0)
        }
    }
    pub fn close_pane(&mut self, pane: Id) {
        // Check before touching any tab, dock, watch or comparison. A
        // promoted last pane still has its close affordance in ResourceList.
        if !self.grid.can_close(pane) || self.network_locked() {
            return;
        }
        if self.network_pane() == Some(pane) {
            if self.network_on(pane) {
                self.panel = actions::Panel::default();
            }
            self.grid.network = None;
        }
        self.grid.focus = pane;
        self.grid.images.retain(|_, t| t.pane != pane);
        if self
            .grid
            .comparison
            .as_ref()
            .is_some_and(|p| p.comparison.pane == pane)
        {
            self.grid.comparison = None;
        }
        if self.comparison_on(pane) || self.topology_on(pane) {
            self.panel_close();
        }
        if self
            .grid
            .topology
            .as_ref()
            .is_some_and(|p| p.graph.pane == pane)
        {
            self.grid.topology = None;
        }
        if self.grid.centered == Some(pane) {
            self.grid.move_logs(None)
        }
        if let Some(leaf) = self.grid.leaves.get(&pane).cloned() {
            for id in leaf.tabs {
                self.close_list(id)
            }
            self.grid.close_empty(pane)
        }
    }
    pub fn open_list(&mut self, k: Kind) -> Id {
        self.park_network_in(self.grid.focus);
        self.grid.park_images(self.grid.focus);
        self.grid.inspection.leave();
        self.park_comparison();
        self.park_topology();
        let pane = self.grid.focus;
        let tabs = self.grid.leaves[&pane].tabs.clone();
        if let Some(&id) = tabs.iter().find(|id| self.list(**id).current().kind == k) {
            self.grid.focus_list(id);
            return id;
        }
        let id = if let Some(&id) = tabs.iter().find(|id| !self.grid.pinned.contains(id)) {
            self.grid.pins.retain(|b| b.id != id);

            id
        } else {
            let id = if self.grid.pane_of(0).is_none() {
                0
            } else {
                self.new_id()
            };
            if id != 0 {
                self.grid.lists.insert(id, self.desk.secondary(id, k));
            }
            self.grid.leaves.get_mut(&pane).unwrap().tabs.insert(0, id);
            id
        };
        self.grid.focus_list(id);
        self.grid.range_anchor = None;
        // An existing list returned above with its own selection. Reusing the
        // preview slot creates a new list, initially showing every namespace.
        self.list_mut(id).tab().ns.clear();
        self.list_mut(id).category(k);
        if self.demo {
            fixture::populate_list(self.list_mut(id))
        }
        id
    }
    pub fn current_bookmark(&self) -> Option<Bookmark> {
        let d = self.inspected();
        Some(Bookmark {
            id: self.grid.inspector,
            key: d.selected.clone()?,
            uid: d.selected_uid.clone(),
        })
    }
    pub fn detail_pane(&self) -> Option<Id> {
        let b = self.grid.detail_tab.as_ref()?;
        let pane = self.grid.pane_of(b.id)?;
        self.list(b.id)
            .inventory
            .rows
            .get(&b.key)
            .filter(|i| i.uid == b.uid)
            .map(|_| pane)
    }
    pub fn selected_in_center(&self) -> bool {
        self.detail_pane().is_some()
            && self.grid.inspection.active.is_none()
            && self.grid.detail_tab == self.current_bookmark()
    }
    pub fn open_center_detail(&mut self, b: &Bookmark) {
        if self.grid.pane_of(b.id).is_none()
            || self
                .list(b.id)
                .inventory
                .rows
                .get(&b.key)
                .is_none_or(|i| i.uid != b.uid)
        {
            return;
        }
        if !self.park_network() {
            return;
        }
        self.park_comparison();
        self.park_topology();
        if self.current_bookmark().as_ref() != Some(b) || self.grid.inspection.active.is_some() {
            self.recall(b)
        } else {
            self.grid.focus_list(b.id)
        }
        self.grid.pinned.insert(b.id);
        self.grid.detail_tab = Some(b.clone());
        self.grid.detail_front = true;
        self.collapsed = false;
    }
    pub fn pin_detail(&mut self) {
        if let Some(b) = self.current_bookmark() {
            self.grid.pinned.insert(b.id);
            if !self.grid.pins.contains(&b) {
                self.grid.pins.insert(0, b)
            }
        }
    }
    pub fn close_detail(&mut self, b: &Bookmark) {
        if self.grid.detail_tab.as_ref() == Some(b) {
            self.grid.detail_tab = None;
            self.grid.detail_front = false;
        }
        self.grid.pins.retain(|x| x != b);
        if self.current_bookmark().as_ref() == Some(b) {
            if self.grid.inspection.active.is_some() {
                self.inspected_mut().deselect()
            } else if let Some(other) = self.grid.pins.first().cloned() {
                self.recall(&other)
            } else {
                self.inspected_mut().deselect()
            }
        }
    }
    pub fn recall(&mut self, b: &Bookmark) {
        if self.grid.pane_of(b.id).is_some()
            && self
                .list(b.id)
                .inventory
                .rows
                .get(&b.key)
                .is_some_and(|r| r.uid == b.uid)
        {
            self.record();
            self.select_from(b.id, &b.key)
        } else {
            self.notice = Some("The original resource is no longer available.".into())
        }
    }
    pub fn select_from(&mut self, id: Id, key: &str) {
        self.grid.inspection.leave();
        if self.list(id).item().is_some_and(|i| i.key == key) {
            self.grid.focus_list(id);
            self.grid.inspector = id;
            if self.selected_in_center() {
                self.grid.detail_front = true;
            }
            self.collapsed = false;
            self.sync_inspection();
            return;
        }
        self.grid.focus_list(id);
        self.grid.inspector = id;
        self.collapsed = false;

        self.list_mut(id).select(key);
        if self.selected_in_center() {
            self.grid.detail_front = true;
        }
        if self.demo {
            fixture::detail(self.list_mut(id))
        }
        self.sync_inspection();
    }
    fn location(&self) -> Option<Location> {
        let d = self.list(self.grid.active()?);
        Some(Location {
            link: self.grid.inspection.active.clone(),
            pane: self.grid.focus,
            kind: d.current().kind,
            selected: d.item().map(|i| (i.key.clone(), i.uid.clone())),
        })
    }
    pub fn record(&mut self) {
        if let Some(loc) = self.location() {
            if Some(&loc) != self.grid.back.last() {
                self.grid.back.push(loc)
            }
            if self.grid.back.len() > 100 {
                self.grid.back.remove(0);
            }
            self.grid.forward.clear()
        }
    }
    pub fn navigate(&mut self, forward: bool) {
        let to = if forward {
            self.grid.forward.pop()
        } else {
            self.grid.back.pop()
        };
        let Some(loc) = to else { return };
        if let Some(from) = self.location() {
            if forward {
                self.grid.back.push(from)
            } else {
                self.grid.forward.push(from)
            }
        }
        if self.grid.leaves.contains_key(&loc.pane) {
            self.grid.focus = loc.pane
        }
        let id = self.open_list(loc.kind);
        self.grid.inspector = id;
        if let Some((key, uid)) = loc.selected {
            if self
                .list(id)
                .inventory
                .rows
                .get(&key)
                .is_some_and(|i| i.uid == uid)
            {
                self.select_from(id, &key)
            } else if !self.list(id).inventory.live {
                self.list_mut(id).restore_after_load(key, uid)
            } else {
                self.notice = Some("The original resource is no longer available.".into())
            }
        } else {
            self.list_mut(id).deselect()
        }
        if let Some(link) = loc.link {
            self.inspect_link(link, false)
        }
    }
    pub fn show_logs(&mut self) {
        let kind = self.inspected().current().kind;
        if Desk::log_resource(kind).is_none() {
            return;
        }
        let Some(item) = self.inspected().item().cloned() else {
            return;
        };
        self.stream_item(kind, item)
    }
    pub(super) fn stream_item(&mut self, kind: Kind, item: inventory::Item) {
        if let Some(tab) = self
            .grid
            .streams
            .iter()
            .find(|t| t.uid == item.uid && t.key == item.key)
        {
            self.activate_stream(tab.id);
            return;
        }
        let id = self.new_id();
        let mut d = self.desk.secondary(id, kind);
        d.follow_pod(&item);
        if self.demo {
            fixture::populate_list(&mut d)
        }
        self.grid.lists.insert(id, d);
        self.grid.streams.push(LogTab {
            id,
            key: item.key,
            uid: item.uid,
            options: LogOptions::default(),
        });
        self.activate_stream(id);
    }
    pub fn activate_stream(&mut self, id: Id) {
        if self.grid.streams.iter().any(|tab| tab.id == id) {
            self.grid.logs = id;
            self.grid.log_front = self.grid.centered.is_some();
            self.menu = None;
        }
    }
    pub fn log_options(&self) -> &LogOptions {
        &self
            .grid
            .streams
            .iter()
            .find(|tab| tab.id == self.grid.logs)
            .expect("active log tab")
            .options
    }
    pub fn log_options_mut(&mut self) -> &mut LogOptions {
        &mut self
            .grid
            .streams
            .iter_mut()
            .find(|tab| tab.id == self.grid.logs)
            .expect("active log tab")
            .options
    }
    pub fn close_stream(&mut self, id: Id) {
        let Some(pos) = self.grid.streams.iter().position(|tab| tab.id == id) else {
            return;
        };
        self.grid.streams.remove(pos);
        if let Some(mut d) = self.grid.lists.remove(&id) {
            d.suspend()
        }
        if self.grid.logs == id {
            self.grid.logs = self
                .grid
                .streams
                .get(pos)
                .or_else(|| self.grid.streams.last())
                .map_or(0, |t| t.id);
            if self.grid.logs == 0 {
                self.grid.move_logs(None)
            }
        }
        self.menu = None
    }
    pub fn close_logs(&mut self) {
        self.close_stream(self.grid.logs)
    }
    pub fn close_dock(&mut self) {
        while let Some(t) = self.grid.streams.last() {
            self.close_stream(t.id)
        }
    }
}
