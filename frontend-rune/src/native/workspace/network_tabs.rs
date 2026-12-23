//! A promoted Network page belongs to its pane in the active cluster.
//! Persist navigation only. Never restore an action, draft, endpoint, query,
//! result, pending token, form or probe confirmation.
use super::*;

pub fn snapshot(current: Option<&Panel>, grid: &Grid, cluster: &str) -> Option<Value> {
    let active = current.filter(|f| f.page == Network && f.network.pane.is_some());
    let f = active.or(grid.network.as_deref())?;
    let pane = f.network.pane?;
    if f.cluster != cluster || !grid.leaves.contains_key(&pane) {
        return None;
    }
    let view = match f.network.tab {
        Tab::Path => "path",
        Tab::Coverage => "coverage",
        Tab::Traffic => "traffic",
        Tab::Forwards => "forwards",
    };
    Some(json!({
        "pane":pane,"view":view,"namespace":f.namespace,
        "window": WINDOWS.get(f.network.window)?,
        "front":active.is_some() || f.network.reopen, "preview":f.network.preview,
    }))
}
pub fn unpack(cluster: &str, pane: Id, v: &Value) -> Option<Box<Panel>> {
    let tab = match val(v, "view") {
        "path" => Tab::Path,
        "coverage" => Tab::Coverage,
        "traffic" => Tab::Traffic,
        "forwards" => Tab::Forwards,
        _ => return None,
    };
    let ns = v["namespace"].as_str()?;
    if cluster.is_empty() || (!ns.is_empty() && !crate::state::valid_namespace(ns)) {
        return None;
    }
    let minutes = v["window"].as_u64()?;
    let mut f = Panel::default();
    f.page = Network;
    f.cluster = cluster.into();
    f.namespace = ns.into();
    f.network.tab = tab;
    f.network.pane = Some(pane);
    f.network.reopen = v["front"] == true;
    f.network.preview = v["preview"] == true;
    f.network.window = WINDOWS.iter().position(|&n| u64::from(n) == minutes)?;
    Some(Box::new(f))
}
impl Workspace {
    pub fn network_sidebar_selected(&self) -> bool {
        match self.panel.page {
            Network => {
                self.panel.network.pane.is_none()
                    || self.network_on(self.grid.focus)
                    || self.grid.active().is_none()
            }
            Page::Chat => self.panel.network_origin.is_some(),
            Page::Closed => self.grid.empty_network_selection && self.grid.active().is_none(),
            _ => false,
        }
    }
    // Both an explicit pin and a split attach the page to a pane. A split
    // initially retains the preview affordance until the user pins it.
    pub fn network_pinned(&self) -> bool {
        self.panel.page == Network && self.panel.network.pane.is_some()
    }
    pub fn network_on(&self, pane: Id) -> bool {
        self.panel.page == Network && self.panel.network.pane == Some(pane)
    }
    pub fn network_pane(&self) -> Option<Id> {
        let pane = if self.network_pinned() {
            self.panel.network.pane
        } else {
            self.grid.network.as_ref()?.network.pane
        }?;
        self.grid.leaves.contains_key(&pane).then_some(pane)
    }
    pub fn network_locked(&self) -> bool {
        let f = &self.panel;
        f.page == Network
            && (f.pending.is_some()
                || f.network.review.is_some()
                || f.network.forwards.form.is_some()
                || f.network.forwards.confirm
                || f.network.namespace_menu
                || f.network.protocol_menu
                || f.network.port_menu.open
                || f.network.picker.is_some())
    }
    pub fn pin_network(&mut self, split: Option<bool>) {
        if !self.network_current() || self.network_locked() {
            return;
        }
        if let Some(pane) = self.panel.network.pane {
            if split.is_none() && self.panel.network.preview && self.grid.leaves.contains_key(&pane)
            {
                self.grid.focus = pane;
                self.panel.network.preview = false;
            }
            return;
        }
        let pane = self.grid.focus;
        let Some(leaf) = self.grid.leaves.get(&pane) else {
            return;
        };
        // A preview occupies the list's single unpinned slot. A list backing
        // a retained detail or stream must stay alive with its own watch.
        let preview = leaf.tabs.iter().copied().find(|id| {
            !self.grid.pinned.contains(id)
                && !self.grid.pins.iter().any(|b| b.id == *id)
                && !self.grid.detail_tab.as_ref().is_some_and(|b| b.id == *id)
                && !self.grid.streams.iter().any(|t| t.id == *id)
                && !(self.grid.logs == *id && self.logging())
        });
        self.panel.network.pane = Some(pane);
        self.panel.network.preview = split.is_some();
        self.grid.network = None;
        if let Some(id) = preview {
            self.close_list(id);
            self.grid.empty_selection = None;
        }
        self.grid.park_images(pane);
        self.grid.detail_front = false;
        if self.grid.centered == Some(pane) {
            self.grid.log_front = false
        }
        if let Some(horizontal) = split {
            self.split(pane, horizontal);
        }
    }
    pub fn park_network_in(&mut self, pane: Id) -> bool {
        !self.network_on(pane) || self.park_network()
    }
    pub fn park_network(&mut self) -> bool {
        if !self.network_pinned() {
            return true;
        }
        if self.network_locked() {
            return false;
        }
        let mut f = std::mem::take(&mut self.panel);
        f.network.targets_read = None;
        f.network.protocol_menu = false;
        f.network.forwards.menu = false;
        self.grid.network = Some(Box::new(f));
        true
    }
    pub fn resume_network(&mut self, pane: Id) {
        self.resume_network_tab(pane, false);
    }
    pub fn resume_network_after_draft(&mut self, pane: Id) {
        self.resume_network_tab(pane, true);
    }
    fn resume_network_tab(&mut self, pane: Id, from_draft: bool) {
        if self.network_pane() != Some(pane) || self.network_locked() {
            return;
        }
        if self.network_on(pane) {
            self.grid.focus = pane;
            return;
        }
        if !self.grid.network.as_ref().is_some_and(|f| {
            f.cluster == self.desk.current().cluster && !self.manager.context_disabled(&f.cluster)
        }) {
            return;
        }
        self.park_topology();
        self.park_comparison();
        if self.panel.page != Page::Closed {
            return;
        }
        let Some(mut f) = self.grid.network.take() else {
            return;
        };
        self.grid.focus = pane;
        f.network.reopen = false;
        self.panel = *f;
        // Reviewing a draft does not change endpoints. Returning from the drawer
        // must not issue another read or erase the evidence the user just saw.
        let n = &self.panel.network;
        if !from_draft || n.tab != Tab::Path || n.result.is_null() || n.review.is_some() {
            self.network_load();
        }
    }
    pub fn close_network(&mut self, pane: Id) {
        if self.network_pane() != Some(pane) || self.network_locked() {
            return;
        }
        if self.network_on(pane) {
            self.panel = Panel::default()
        } else {
            self.grid.network = None
        }
        self.grid.close_empty(pane);
        if self.grid.leaves.values().all(|l| l.tabs.is_empty()) {
            self.grid.empty_selection = None;
            self.grid.empty_network_selection = true;
        }
    }
    pub fn freeze_network(&mut self) {
        let active = self.network_pinned();
        if !self.park_network() {
            return;
        }
        if let Some(f) = &mut self.grid.network {
            f.network.reopen = active;
            f.network.clear_result();
            f.network.targets = Value::Null;
            f.network.policy = None;
            f.data = Value::Null;
        }
    }
    pub fn thaw_network(&mut self) {
        if self.desk.ready
            && self.desk.picker.is_none()
            && self.panel.page == Page::Closed
            && let Some(f) = self.grid.network.as_ref().filter(|f| f.network.reopen)
            && let Some(pane) = f.network.pane
        {
            let focus = self.grid.focus;
            self.resume_network(pane);
            self.grid.focus = focus;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        session,
        tests::{click, setup},
    };

    #[test]
    fn pin_and_split_keep_network_state() {
        let mut rt = setup("pods");
        for key in [
            "pin-list",
            "Network",
            "net-coverage",
            "net-namespace",
            "net-namespace-shop",
            "net-traffic",
            "net-1h",
            "net-pin",
        ] {
            click(&mut rt, key);
        }
        assert!(rt.state.network_on(0));
        assert!(rt.find("network-tab").is_some());
        assert_eq!(rt.state.panel.namespace, "shop");
        assert_eq!(rt.state.panel.network.window, 2);
        click(&mut rt, "active-list");
        assert_eq!(rt.state.panel.page, Page::Closed);
        assert!(rt.state.grid.network.is_some());
        click(&mut rt, "network-tab");
        assert!(rt.state.network_on(0));
        assert_eq!(rt.state.panel.network.tab, Tab::Traffic);
        assert_eq!(rt.state.panel.namespace, "shop");
        assert_eq!(rt.state.panel.network.window, 2);
        click(&mut rt, "net-coverage");
        assert!(rt.state.network_on(0));
        click(&mut rt, "close-network");
        assert!(rt.state.network_pane().is_none());
        assert_eq!(rt.state.grid.active(), Some(0));
        assert!(rt.state.grid.pinned.contains(&0));
        assert!(rt.find("active-list").is_some());
        assert!(!rt.state.network_sidebar_selected());

        let mut rt = setup("pods");
        for key in ["Network", "net-coverage", "net-pin"] {
            click(&mut rt, key);
        }
        assert!(rt.find("active-list").is_none());
        assert!(rt.state.network_sidebar_selected());
        assert_eq!(rt.state.panel.network.tab, Tab::Coverage);
        click(&mut rt, "close-network");
        assert!(rt.state.grid.leaves[&0].tabs.is_empty());
        assert!(rt.state.network_sidebar_selected());
        assert!(rt.find("active-list").is_none());
        click(&mut rt, "pods");
        assert_eq!(rt.state.grid.active(), Some(0));
        assert!(!rt.state.network_sidebar_selected());
        assert!(rt.find("active-list").is_some());
        for (split, horizontal) in [("net-split-v", false), ("net-split-h", true)] {
            let mut rt = setup("pods");
            click(&mut rt, "Network");
            click(&mut rt, "net-traffic");
            click(&mut rt, split);
            assert!(rt.find("active-list").is_none());
            assert!(rt.find("net-pin").is_some());
            assert!(rt.state.network_sidebar_selected());
            assert!(rt.state.panel.network.preview);
            let s = &mut rt.state;
            assert!(s.network_on(0));
            assert_ne!(s.grid.focus, 0);
            assert_eq!(s.grid.leaves.len(), 2);
            assert!(
                matches!(&s.grid.root,crate::panes::Node::Split{horizontal:h,..} if *h==horizontal)
            );
            assert!(s.desk.tx.is_none());
            s.open_list(s.desk.current().kind);
            assert!(s.network_on(0));
            assert!(!s.network_sidebar_selected());
            s.close_pane(s.grid.focus);
            assert_eq!(s.grid.leaves.len(), 1);
            assert!(s.network_on(0));
            assert!(s.network_sidebar_selected());
            crate::tests::settle(&mut rt);
            click(&mut rt, "net-pin");
            assert!(rt.state.network_on(0));
            assert!(!rt.state.panel.network.preview);
            assert_eq!(rt.state.panel.network.tab, Tab::Traffic);
            assert!(rt.find("net-pin").is_none());
        }
    }

    #[test]
    fn network_split_shortcuts_follow_user_bindings() {
        for horizontal in [false, true] {
            let mut rt = setup("pods");
            // Runtime::new creates a view-only fixture. Install the same global
            // handler used by the desktop app without starting its services.
            rt.on_key = crate::workspace_spec().on_key;
            click(&mut rt, "Network");
            click(&mut rt, "net-coverage");
            let mut key = rune::KeyEvent::from(Key::Command('\\'));
            key.mods.shift = horizontal;
            rt.key(key);
            crate::tests::settle(&mut rt);
            assert!(rt.state.network_on(0));
            assert!(
                matches!(&rt.state.grid.root,crate::panes::Node::Split{horizontal:h,..} if *h==horizontal)
            );
            assert_eq!(rt.state.panel.network.tab, Tab::Coverage);
            assert!(rt.state.desk.tx.is_none());
        }
        let mut rt = setup("pods");
        click(&mut rt, "Network");
        let s = &mut rt.state;
        s.bindings.restore(&json!({"app.stack":"cmd+g"}));
        let g = rune::KeyEvent::from(Key::Command('g'));
        let mut previous = rune::KeyEvent::from(Key::Command('\\'));
        previous.mods.shift = true;
        assert!(!s.panel_key(&previous));
        s.panel.pending = Some((99, Stage::Commit));
        assert!(s.panel_key(&g));
        assert!(!s.network_pinned());
        assert_eq!(s.grid.leaves.len(), 1);
        s.panel.pending = None;
        s.pin_network(None);
        assert!(s.panel_key(&g));
        assert!(matches!(
            &s.grid.root,
            crate::panes::Node::Split {
                horizontal: true,
                ..
            }
        ));
        s.resume_network(0);
        assert!(s.panel_key(&rune::KeyEvent::from(Key::Command('w'))));
        assert!(s.network_pane().is_none());
        assert!(s.desk.tx.is_none());
    }

    #[test]
    fn busy_network_never_parks_or_splits() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.open_panel(Network);
        s.panel.pending = Some((88, Stage::Read));
        s.pin_network(Some(true));
        assert!(!s.network_pinned());
        s.panel.pending = None;
        s.pin_network(None);
        assert!(s.network_on(0));
        for stage in [Stage::Read, Stage::Commit, Stage::Port] {
            s.panel.pending = Some((99, stage));
            assert!(!s.park_network());
            s.split(0, false);
            s.close_network(0);
            s.open_panel(Page::Overview);
            assert!(s.network_on(0));
            assert_eq!(s.panel.pending, Some((99, stage)));
            assert_eq!(s.grid.leaves.len(), 1);
        }
        s.panel.pending = None;
        s.panel.network.review = Some(("demo-west".to_owned(), json!({})));
        assert!(!s.park_network());
        s.split(0, true);
        assert_eq!(s.grid.leaves.len(), 1);
        assert!(s.network_on(0) && s.desk.tx.is_none());
    }
    #[test]
    fn restore_only_network_navigation() {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        s.split(0, false);
        s.open_panel(Network);
        s.pin_network(None);
        s.network_switch(Tab::Traffic);
        s.network_window(1);
        s.network_namespace_menu();
        s.network_namespace("shop");
        s.panel.network.source = json!({"name":"discard-this"});
        s.panel.network.result = json!({"summary":"discard-this"});
        s.panel.network.port = TextEdit::new("discard-this");
        s.panel.data["flows"] = json!(["discard-this"]);
        s.panel.network.review = Some(("demo-west".to_owned(), json!({"note":"discard-this"})));
        let v = session::snapshot(&s);
        assert!(!v.to_string().contains("discard-this"));
        let mut restored = Workspace::default();
        fixture::open(&mut restored, "picker", true);
        restored.previous_session = Some(v.clone());
        session::restore(&mut restored);
        assert!(restored.network_on(restored.grid.focus));
        assert_ne!(restored.grid.focus, 0);
        assert_eq!(restored.panel.network.tab, Tab::Traffic);
        assert_eq!(restored.panel.namespace, "shop");
        assert_eq!(restored.panel.network.window, 1);
        assert!(restored.panel.network.review.is_none());
        assert!(restored.panel.network.port.text.is_empty());
        assert!(restored.panel.network.source.is_null());
        assert!(restored.desk.tx.is_none());
        let mut bad = v["tabs"][0]["network"].clone();
        bad["namespace"] = json!("../another");
        assert!(unpack("demo-west", 0, &bad).is_none());
        bad["namespace"] = json!("shop");
        bad["window"] = json!(1000);
        assert!(unpack("demo-west", 0, &bad).is_none());
    }
}
