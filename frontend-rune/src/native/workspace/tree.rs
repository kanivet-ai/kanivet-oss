//! Build the keyboard path and rendered rows from the same visible tree.
//! Section headings and the undetected fold have their own button behavior.
use super::*;
use serde_json::Value;

#[derive(Clone)]
enum Action {
    Toggle(&'static str, bool),
    List(Kind),
    Panel(Page),
    Catalog(Value),
    Virtual(vclusters::Entry),
    Disabled,
}
struct Node {
    id: String,
    parent: Option<&'static str>,
    action: Action,
}
impl Node {
    fn new(id: &str, parent: Option<&'static str>, action: Action) -> Self {
        Self {
            id: id.into(),
            parent,
            action,
        }
    }
    fn open(&self, s: &mut Workspace, pin: bool, split: bool) {
        match &self.action {
            Action::Toggle(id, _) if !split => {
                if *id == "virtual-clusters" && !s.grid.sidebar.expanded.contains(id) {
                    s.refresh_vclusters();
                }
                s.toggle_category(id);
            }
            Action::List(kind) => {
                if split {
                    s.split(s.grid.focus, false)
                }
                s.category(*kind);
                if (pin || split)
                    && let Some(id) = s.grid.active()
                {
                    s.grid.pinned.insert(id);
                }
            }
            Action::Panel(page) if !split => s.open_panel(*page),
            Action::Catalog(resource) if !split => s.open_target(Page::Catalog, resource.clone()),
            Action::Virtual(entry) if !split => s.connect_vcluster(entry.clone()),
            _ => {}
        }
    }
}

fn navigate(s: &mut Workspace, nodes: &[Node], e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if nodes.is_empty()
        || s.desk.picker.is_some()
        || s.mcp.open
        || s.commands.is_some()
        || s.menu.is_some()
        || !matches!(s.panel.page, Page::Closed | Page::Compare | Page::Topology)
    {
        return false;
    }
    let Some(key) = tx.focused() else {
        return false;
    };
    let Some(at) = nodes.iter().position(|node| node.id == key) else {
        return false;
    };
    let current = &nodes[at];
    let last = nodes.len() - 1;
    let focus = |key: &str, tx: &mut rune::Tx| {
        tx.focus_when_shown(key.to_owned(), true);
        tx.scroll_into_view(key.to_owned());
        true
    };
    let Some(action) = s.bindings.resolve("tree.", e) else {
        return false;
    };
    match action {
        "tree.search" | "tree.find" => {
            tx.focus("tree-search", false);
            return true;
        }
        "tree.split" | "tree.open" => {
            current.open(s, true, action == "tree.split");
            return true;
        }
        _ => {}
    }
    let delta = match action {
        "tree.pageDown" => 10,
        "tree.pageUp" => -10,
        "tree.down" | "tree.j" => 1,
        "tree.up" | "tree.k" => -1,
        _ => 0,
    };
    if delta != 0 {
        let index = match (delta > 0, at) {
            (true, n) if n == last => 0,
            (false, 0) => last,
            _ => at.saturating_add_signed(delta).min(last),
        };
        return focus(&nodes[index].id, tx);
    }
    if matches!(action, "tree.left" | "tree.h") {
        if matches!(current.action, Action::Toggle(_, true)) {
            current.open(s, false, false);
        } else if let Some(parent) = current.parent {
            focus(parent, tx);
        }
        return true;
    }
    if matches!(action, "tree.right" | "tree.l") {
        if let Action::Toggle(id, true) = current.action {
            if let Some(next) = nodes.get(at + 1)
                && next.parent == Some(id)
            {
                focus(&next.id, tx);
            }
        } else {
            current.open(s, false, false)
        }
        return true;
    }
    false
}

type Members = Vec<(Node, El)>;
fn append(tree: El, (node, row): (Node, El), path: &mut Vec<Node>) -> El {
    // The focused row's own action and its keyboard path always refer to the
    // same snapshot. Mouse activation does not paint a keyboard focus ring.
    let action = Node::new(&node.id, node.parent, node.action.clone());
    let row = if matches!(action.action, Action::Disabled) {
        row.disabled(true)
            .opacity(0.45)
            .help("Not detected on this cluster")
    } else {
        row.on_press(move |s: &mut Workspace| action.open(s, false, false))
    };
    let row = if node.id == "Rightsizing" {
        row.chain_on_press(|s: &mut Workspace, tx: &mut rune::Tx| {
            if s.tour.step == Some(crate::feature_tour::Step::Sidebar) {
                s.tour_next(tx, false);
            }
        })
    } else {
        row
    };
    path.push(node);

    tree.child(row)
}

pub(super) fn sidebar(s: &Workspace, p: P, width: f32, center: Bounds) -> El {
    let d = &s.desk;
    let group = |id: &'static str, name: &str, closed: bool| {
        area(format!("section-{id}"), name, p)
            .w_full()
            .h(32.)
            .pt(10.)
            .pl(10.)
            .pr(6.)
            .hover(CLEAR)
            .press(CLEAR)
            .hover_group()
            .child(
                label(name, 11., 600., p.dim)
                    .font(TextStyle::new(11., 600.).lh(13.))
                    .grow(1.),
            )
            .child(
                pic(
                    if closed { &i::RIGHT } else { &i::DOWN },
                    15.,
                    if closed { p.dim } else { CLEAR },
                )
                .group_color(p.dim),
            )
            .on_press(move |s: &mut Workspace| {
                if !s.closed_sections.remove(id) {
                    s.closed_sections.insert(id.into());
                }
            })
    };
    let pinnable = |item: El, key: &'static str| chrome::pinnable(s, item, key, p);
    let mut path = Vec::new();
    let mut sections: [Members; 7] = Default::default();
    let dest = |key: &str, base: usize| {
        if base != 6 && s.sidebar_pins.contains(key) {
            0
        } else {
            base
        }
    };
    let leaf = |key: &str, title: &str, svg: &'static Icon, depth: usize, active: bool| {
        let fg = if active { WHITE } else { p.fg };
        let mut b = area(key, title, p)
            .w_full()
            .h(28.)
            .pr(8.)
            .hover(if active { CLEAR } else { chrome::hover(p) })
            .fill(if active { p.blue } else { CLEAR });
        b = if active {
            b.no_focus_ring()
        } else {
            b.focus_ring(2., -2., p.blue.alpha(0.45))
        };
        if depth == 1 || depth == 3 {
            b = b
                .child(el().w(8.))
                .child(pic(
                    if depth == 3 { &i::DOWN } else { &i::RIGHT },
                    10.,
                    p.dim,
                ))
                .child(el().w(7.))
        } else {
            b = b.child(el().w(if depth == 2 { 37. } else { 25. }))
        }
        b.child(pic(svg, 15., if active { WHITE } else { p.blue }))
            .child(el().w(10.))
            .child(
                label(
                    title,
                    13.,
                    if depth == 1 || depth == 3 { 500. } else { 400. },
                    fg,
                )
                .font(
                    TextStyle::new(13., if depth == 1 || depth == 3 { 500. } else { 400. })
                        .tracking(-0.1)
                        .lh(16.9),
                )
                .grow(1.),
            )
    };
    let mut tree = col().w_full().pl(8.).pr(9.);
    let rail = col().key("sidebar").w(width).h_full().fill(p.side).child(
        row().w_full().h(44.).pl(10.).pr(11.).center_y().child(
            search(
                field(&s.query, "tree-search", "Filter kinds (/ or ⌘F)", p, 28.)
                    .on_edit(|s: &mut Workspace| &mut s.query),
                p,
                28.,
            )
            .fill(if p.dark { rgb(0x3d3d42) } else { rgb(0xdfdfe2) })
            .grow(1.)
            .min_w(0.),
        ),
    );
    if d.current().cluster.is_empty() {
        return rail;
    }
    let q = s.query.text.trim().to_ascii_lowercase();
    let matches = |title: &str| title.to_ascii_lowercase().contains(&q);
    for (id, name, svg) in [
        ("overview", "Overview", &i::OVERVIEW),
        ("issues", "Issues", &i::ISSUES),
    ] {
        if !matches(name) {
            continue;
        }
        let mut b = leaf(id, name, svg, 0, false);
        if id == "issues" && s.demo {
            b = b.child(label("Stale", 16., 400., p.fg))
        }
        let page = if id == "overview" {
            Page::Overview
        } else {
            Page::Issues
        };
        tree = append(
            tree,
            (Node::new(id, None, Action::Panel(page)), b),
            &mut path,
        );
    }
    for ((cat, title), svg) in counts::CATEGORIES.into_iter().zip([
        &i::WORKLOADS,
        &i::NET,
        &i::CONFIG,
        &i::STORAGE,
        &i::ACCESS,
        &i::CLUSTER,
    ]) {
        let side = &s.grid.sidebar;
        let filtering = !q.is_empty();
        let show = |r: &serde_json::Value| matches(&format!("{title} {}", val(r, "name")));
        if filtering && !matches(title) && !side.entries(cat).any(show) {
            continue;
        }
        let open = side.expanded.contains(cat) || filtering;
        let members = &mut sections[dest(cat, 1)];
        members.push((
            Node::new(cat, None, Action::Toggle(cat, open)),
            pinnable(leaf(cat, title, svg, if open { 3 } else { 1 }, false), cat),
        ));
        if !open {
            continue;
        }
        for r in side.entries(cat).filter(|r| show(r)) {
            let name = val(r, "name");
            let group = val(r, "group");
            let kind = KINDS.into_iter().find(|k| k.1 == name && k.2 == group);
            let active = !matches!(
                s.panel.page,
                Page::Topology
                    | Page::Compare
                    | Page::Network
                    | Page::Audit
                    | Page::Issues
                    | Page::Rightsizing
                    | Page::FinOps
                    | Page::Certificates
                    | Page::Overview
                    | Page::Changes
                    | Page::Incidents
                    | Page::Upgrade
                    | Page::Access
            ) && s.grid.pane_of(s.grid.highlighted).is_some()
                && Some(s.list(s.grid.highlighted).current().kind) == kind;
            let number = s
                .count(group, name)
                .map_or_else(|| "-".into(), |n| n.to_string());
            let key = if cat == "cluster" && matches!(name, "persistentvolumes" | "storageclasses")
            {
                format!("cluster-{name}")
            } else {
                name.to_owned()
            };
            let b = leaf(
                &key,
                name,
                picker::resource_icon(name)
                    .unwrap_or_else(|| kind.map(center::kind_icon).unwrap_or(svg)),
                2,
                active,
            )
            .child(
                text(number)
                    .key(format!("sidebar-count-{key}"))
                    .font(TextStyle::new(11.5, 400.).features("'tnum' 1").lh(17.25))
                    .color(if active {
                        WHITE.alpha(0.75)
                    } else if p.dark {
                        rgb(0xebebf5).alpha(0.34)
                    } else {
                        rgb(0x3c3c43).alpha(0.36)
                    })
                    .pl(8.),
            );
            let Some(k) = kind else {
                members.push((Node::new(&key, Some(cat), Action::Catalog(r.clone())), b));
                continue;
            };
            members.push((
                Node::new(&key, Some(cat), Action::List(k)),
                b.on_double_press(move |s: &mut Workspace| {
                    let id = s.open_list(k);
                    s.grid.pinned.insert(id);
                })
                .on_drag(move |s: &mut Workspace, g, tx| {
                    tx.instant();
                    let moved = g.dx.abs() + g.dy.abs() >= 5.;
                    let target = s.target(center, g.window_point(), None);
                    s.drop_target = if moved && g.phase != Phase::Up && !g.cancelled() {
                        target
                    } else {
                        None
                    };
                    if g.phase != Phase::Up || g.cancelled() {
                        return;
                    }
                    if !moved {
                        s.category(k);
                        if g.clicks > 1 {
                            if let Some(id) = s.grid.active() {
                                s.grid.pinned.insert(id);
                            }
                        }
                    } else if let Some(to) = target {
                        s.record();
                        let pane = s.drop_pane(to);
                        s.grid.focus = pane;
                        if let Some(id) = s.grid.active() {
                            s.grid.pinned.insert(id);
                        }
                        let id = s.open_list(k);
                        s.grid.pinned.insert(id);
                    }
                }),
            ));
        }
    }
    let mut hidden = Members::new();
    if matches("Helm Releases") {
        let title = "Helm Releases";
        sections[dest(title, 5)].push((
            Node::new(title, None, Action::Panel(Page::Helm)),
            pinnable(leaf(title, title, &i::HELM, 0, false), title),
        ));
    }
    let side = &s.grid.sidebar;
    // Electron keeps absent Argo, Crossplane and virtual clusters under a
    // collapsed fold. Flux and CNPG only appear if discovery returned a category.
    let detected = |category: &str| {
        side.entries(category).any(|r| {
            s.count(val(r, "group"), val(r, "name"))
                .is_some_and(|n| n > 0)
        })
    };
    for (id, name, keywords, svg, installed, optional) in [
        (
            "argocd",
            "Argo CD",
            "Apps Overview applications",
            &actions::argo::ICON,
            detected("argocd"),
            false,
        ),
        (
            "flux",
            "Flux CD",
            "GitOps Kustomizations Helm releases Sources",
            &actions::gitops::ICON,
            side.entries("flux").next().is_some(),
            true,
        ),
        (
            "crossplane",
            "Crossplane",
            "",
            &CROSSPLANE,
            detected("crossplane"),
            false,
        ),
        (
            "virtual-clusters",
            "Virtual Clusters",
            "",
            &VIRTUAL,
            !s.vcluster_rows().is_empty(),
            false,
        ),
        (
            "cnpg",
            "CloudNativePG",
            "PostgreSQL clusters cnpg",
            &actions::cnpg::ICON,
            side.entries("cnpg").any(|r| r["name"] == "clusters"),
            true,
        ),
    ] {
        let searching = !q.is_empty();
        let demo_link = s.demo && searching && matches!(id, "argocd" | "flux" | "cnpg");
        let matches_root = matches(name);
        let matches_child = matches(keywords)
            || (id == "virtual-clusters" && s.vcluster_rows().iter().any(|e| matches(&e.name)))
            || side.entries(id).any(|r| matches(val(r, "name")));
        if !matches_root && !matches_child {
            continue;
        }
        if !installed && !demo_link {
            if !optional {
                let mut row = leaf(id, name, svg, 0, false);
                if id == "virtual-clusters"
                    && let Some(message) = s.vcluster_error()
                {
                    row = row.child(label("!", 12., 600., p.orange).help(message.to_string()));
                }
                hidden.push((Node::new(id, None, Action::Disabled), row));
            }
            continue;
        }
        let open = searching || side.expanded.contains(id);
        let members = &mut sections[dest(id, 5)];
        let branch = pinnable(leaf(id, name, svg, if open { 3 } else { 1 }, false), id);
        members.push((Node::new(id, None, Action::Toggle(id, open)), branch));
        if !open {
            continue;
        }
        let mut page = |key: &str, title: &str, page: Page, selected: bool| {
            if matches_root || matches(title) || matches(keywords) {
                members.push((
                    Node::new(key, Some(id), Action::Panel(page)),
                    leaf(key, title, svg, 2, selected),
                ))
            }
        };
        match id {
            "argocd" => {
                page(
                    "Apps Overview",
                    "Apps Overview",
                    Page::Argo,
                    s.panel.page == Page::Argo && !s.panel.gitops.embedded,
                );
                page(
                    "argo-gitops",
                    "GitOps",
                    Page::GitOps,
                    s.panel.page == Page::GitOps || s.panel.gitops.embedded,
                );
            }
            "cnpg" => page(
                "PostgreSQL clusters",
                "PostgreSQL clusters",
                Page::Postgres,
                s.panel.page == Page::Postgres,
            ),
            "flux" => page(
                "GitOps",
                "GitOps",
                Page::GitOps,
                s.panel.page == Page::GitOps || s.panel.gitops.embedded,
            ),
            "virtual-clusters" => {
                for entry in s
                    .vcluster_rows()
                    .iter()
                    .filter(|e| matches_root || matches(&e.name))
                {
                    let key = format!("vcluster-{}/{}", entry.namespace, entry.name);
                    let state = if s.vcluster_busy() {
                        "Connecting…"
                    } else if entry.ready {
                        "Ready"
                    } else {
                        entry.phase.as_str()
                    };
                    let row = leaf(&key, &entry.name, svg, 2, false)
                        .help(format!("{}/{} · {state}", entry.namespace, entry.name))
                        .child(el().size(6., 6.).radius(3.).fill(if entry.ready {
                            p.green
                        } else {
                            p.orange
                        }));
                    members.push((
                        Node::new(&key, Some(id), Action::Virtual(entry.clone())),
                        row,
                    ));
                }
            }
            "crossplane" => {
                for resource in side
                    .entries(id)
                    .filter(|r| matches_root || matches(val(r, "name")))
                {
                    let title = val(resource, "name");
                    let key = format!("crossplane-{}-{title}", val(resource, "group"));
                    let count = s
                        .count(val(resource, "group"), title)
                        .map_or_else(|| "-".into(), |n| n.to_string());
                    let row = leaf(&key, title, svg, 2, false)
                        .child(label(count, 11.5, 400., p.dim).key(format!("sidebar-count-{key}")));
                    members.push((
                        Node::new(&key, Some(id), Action::Catalog(resource.clone())),
                        row,
                    ));
                }
            }
            _ => unreachable!(),
        }
    }
    for (name, svg, page) in [
        ("Custom Resources", &i::CUSTOM, Page::Catalog),
        ("Events", &i::EVENTS, Page::Events),
    ] {
        if matches(name) {
            let item = pinnable(
                leaf(
                    name,
                    name,
                    svg,
                    if page == Page::Events { 0 } else { 1 },
                    false,
                ),
                name,
            );
            sections[dest(name, 1)].push((Node::new(name, None, Action::Panel(page)), item))
        }
    }
    for (base, name, icon, page) in [
        (2, "Changes", &i::CHANGES, Page::Changes),
        (2, "Incident Timeline", &i::INCIDENT, Page::Incidents),
        (2, "Topology", &i::TOPO, Page::Topology),
        (2, "Network", &i::NETWORK, Page::Network),
        (3, "Audit", &i::AUDIT, Page::Audit),
        (3, "Access", &i::PEOPLE, Page::Access),
        (3, "Certificates", &i::CERT, Page::Certificates),
        (3, "Upgrade readiness", &i::UPGRADE, Page::Upgrade),
        (4, "FinOps", &i::FINOPS, Page::FinOps),
        (4, "Rightsizing", &i::SIZE, Page::Rightsizing),
        (6, "Cluster settings", &i::SETTINGS, Page::Settings),
    ] {
        if matches(name) {
            let mut item = leaf(name, name, icon, 0, s.panel.page == page);
            if page == Page::Network {
                let active = s.forwards.count(&s.desk.current().cluster);
                if active > 0 {
                    item = item.child(
                        label(active.to_string(), 12., 500., p.blue).help("Active port forwards"),
                    )
                }
            }
            let item = if base == 6 {
                item
            } else {
                pinnable(item, name)
            };
            sections[dest(name, base)].push((Node::new(name, None, Action::Panel(page)), item))
        }
    }
    for ((id, name), entries) in [
        ("pinned", "Pinned"),
        ("resources", "Resources"),
        ("insights", "Investigate"),
        ("assurance", "Assurance"),
        ("cost", "Cost"),
        ("integrations", "Integrations"),
        ("bottom", ""),
    ]
    .into_iter()
    .zip(sections)
    {
        if entries.is_empty() && (id != "integrations" || hidden.is_empty()) {
            continue;
        }
        if id == "bottom" {
            tree = tree.child(el().h(10.));
        }
        if !name.is_empty() {
            let closed = q.is_empty() && s.closed_sections.contains(id);
            tree = tree.child(group(id, name, closed));
            if closed {
                continue;
            }
        }
        for item in entries {
            tree = append(tree, item, &mut path);
        }
        if id == "integrations" && !hidden.is_empty() {
            let open = !q.is_empty() || s.show_undetected;
            let title = format!("Not detected ({})", hidden.len());
            tree = tree.child(
                area("section-undetected", &title, p)
                    .h(24.)
                    .w_full()
                    .pl(10.)
                    .pr(8.)
                    .gap(2.)
                    .child(pic(if open { &i::DOWN } else { &i::RIGHT }, 15., p.dim))
                    .child(label(title, 12., 400., p.dim))
                    .on_press(|s: &mut Workspace| s.show_undetected = !s.show_undetected),
            );
            if open {
                for item in hidden.drain(..) {
                    tree = append(tree, item, &mut path);
                }
            }
        }
    }
    rail.child(
        fill()
            .key("tree")
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .on_key_preview(move |s: &mut Workspace, e, tx| navigate(s, &path, e, tx))
            .child(tree),
    )
}

// The two source glyphs are authored in frontend/src/components/icons.
static VIRTUAL: Icon = Icon {
    name: "kanivet-virtual",
    view: 16.,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M8 1.75L13.41 4.88L13.41 11.13L8 14.25L2.59 11.13L2.59 4.88Z"/><path d="M8 5L10.6 6.5L10.6 9.5L8 11L5.4 9.5L5.4 6.5Z"/></g>"#,
};
static CROSSPLANE: Icon = Icon {
    name: "kanivet-crossplane",
    view: 84.,
    body: r##"<g transform="translate(-8 -11)">    <defs>
      <clipPath id="cp-body">
        <path d="M30.68 32.17c-.03.63-.03 1.25 0 1.88-.01.16-.02.32-.02.48v31.62c0 6.05 4.94 10.99 10.97 10.99h16.5c6.03 0 10.97-4.94 10.97-10.99V34.53c0-.19-.02-.36-.03-.54.03-.6.03-1.21 0-1.82-.46-10.22-8.88-18.37-19.19-18.37s-18.73 8.15-19.2 18.37z" />
      </clipPath>
    </defs>
    <path d="M30.68 32.17c-.03.63-.03 1.25 0 1.88-.01.16-.02.32-.02.48v31.62c0 6.05 4.94 10.99 10.97 10.99h16.5c6.03 0 10.97-4.94 10.97-10.99V34.53c0-.19-.02-.36-.03-.54.03-.6.03-1.21 0-1.82-.46-10.22-8.88-18.37-19.19-18.37s-18.73 8.15-19.2 18.37z" stroke="currentColor" stroke-width="4" fill="none" />
    <rect x="46" y="75" width="8" height="18" rx="2" fill="currentColor" />
    <g clip-path="url(#cp-body)">
      <line x1="15" y1="55" x2="55" y2="15" stroke="currentColor" stroke-width="8" />
      <line x1="30" y1="70" x2="70" y2="30" stroke="currentColor" stroke-width="8" />
      <line x1="45" y1="85" x2="85" y2="45" stroke="currentColor" stroke-width="8" />
    </g>
</g>"##,
};

#[cfg(test)]
mod checks {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use rune::{KeyEvent, Runtime};
    fn focus(rt: &mut Runtime<Workspace>, id: &'static str) {
        rt.update(move |_, tx| tx.focus(id, true));
        settle(rt);
        assert!(focused(rt, id));
    }
    fn focused(rt: &Runtime<Workspace>, id: &str) -> bool {
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some(id) && e.focused)
    }
    fn key(rt: &mut Runtime<Workspace>, key: Key) {
        rt.key(KeyEvent::from(key));
        settle(rt);
    }
    #[test]
    fn tree_keys_follow_visible_order_wrap_and_pin_without_typing_in_search() {
        let mut rt = setup("pods");
        focus(&mut rt, "workloads");
        key(&mut rt, Key::Right);
        assert!(focused(&rt, "pods"));
        key(&mut rt, Key::Text("j".into()));
        assert!(focused(&rt, "deployments"));
        key(&mut rt, Key::Enter);
        let id = rt.state.grid.active().unwrap();
        assert_eq!(rt.state.list(id).current().kind.1, "deployments");
        assert!(rt.state.grid.pinned.contains(&id));
        key(&mut rt, Key::Text("h".into()));
        assert!(focused(&rt, "workloads"));
        key(&mut rt, Key::Left);
        assert!(!rt.state.grid.sidebar.expanded.contains("workloads"));
        key(&mut rt, Key::Down);
        assert!(focused(&rt, "networking"));
        click(&mut rt, "section-resources");
        focus(&mut rt, "issues");
        key(&mut rt, Key::Down);
        assert!(focused(&rt, "Changes"));
        focus(&mut rt, "overview");
        key(&mut rt, Key::Up);
        assert!(focused(&rt, "Cluster settings"));
        key(&mut rt, Key::Down);
        assert!(focused(&rt, "overview"));
        input(&mut rt, "tree-search", "jk");
        assert_eq!(rt.state.query.text, "jk");
    }

    #[test]
    fn undetected_group_stays_collapsed_unless_expanded_or_searching() {
        let mut rt = setup("pods");
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("section-undetected"))
        );
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("crossplane"))
        );
        rt.update(|_, tx| tx.scroll_into_view("section-undetected"));
        settle(&mut rt);
        click(&mut rt, "section-undetected");
        assert!(rt.state.show_undetected);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("crossplane"))
        );
        click(&mut rt, "section-undetected");
        assert!(!rt.state.show_undetected);
        input(&mut rt, "tree-search", "crossplane");
        assert!(rt.find("crossplane").is_some());
        click(&mut rt, "crossplane");
        assert_eq!(rt.state.panel.page, Page::Closed);
        assert!(!rt.state.grid.sidebar.expanded.contains("crossplane"));
        assert!(!rt.state.show_undetected);
    }
    #[test]
    fn tree_alt_enter_opens_only_the_focused_resource_in_another_pane() {
        let mut rt = setup("pods");
        focus(&mut rt, "deployments");
        let mut k = KeyEvent::from(Key::Enter);
        k.mods.alt = true;
        rt.key(k);
        settle(&mut rt);
        assert_eq!(rt.state.grid.leaves.len(), 2);
        let id = rt.state.grid.active().unwrap();
        assert_eq!(rt.state.list(id).current().kind.1, "deployments");
        assert_eq!(rt.state.desk.current().kind.1, "pods");
        assert!(rt.state.grid.pinned.contains(&id));
    }
}
