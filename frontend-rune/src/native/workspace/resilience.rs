// Fixed seeds make every stress failure repeatable. Check model ownership
// after every transition and compare semantic pane contents across restores.
use super::*;
use panes::Node;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn validate(s: &Workspace) {
    assert!(s.desk.active < s.desk.tabs.len());
    assert_eq!(s.saved.len() + 1, s.desk.tabs.len());
    assert!(!s.saved.contains_key(&s.desk.current().cluster));
    let g = &s.grid;
    let mut bounds = vec![];
    g.root.bounds(
        Bounds {
            x: 0.,
            y: 0.,
            w: 960.,
            h: 760.,
        },
        &mut bounds,
    );
    assert_eq!(bounds.len(), g.leaves.len());
    assert!(g.leaves.contains_key(&g.focus));
    let mut owners = BTreeSet::new();
    for (pane, rect) in bounds {
        assert!(rect.w.is_finite() && rect.h.is_finite());
        let leaf = &g.leaves[&pane];
        assert_eq!(leaf.tabs.is_empty(), leaf.active.is_none());
        if let Some(active) = leaf.active {
            assert!(leaf.tabs.contains(&active));
        }
        for &id in &leaf.tabs {
            assert!(owners.insert(id));
            assert_eq!(s.list(id).scope(), id);
            assert_eq!(s.list(id).current().cluster, s.desk.current().cluster);
        }
    }
    assert!(g.pinned.is_subset(&owners));
    assert!(g.pins.iter().all(|b| owners.contains(&b.id)));
    assert_eq!(g.logs == 0, g.streams.is_empty());
    for tab in &g.streams {
        assert!(owners.insert(tab.id));
        assert_eq!(s.list(tab.id).scope(), tab.id);
        assert_eq!(s.list(tab.id).item().unwrap().uid, tab.uid);
    }
    owners.remove(&0);
    assert_eq!(owners, g.lists.keys().copied().collect());
    if g.logs != 0 {
        assert!(g.streams.iter().any(|t| t.id == g.logs));
    }
    if let Some(pane) = g.centered {
        assert!(g.leaves.contains_key(&pane) && g.logs != 0);
    }
}
fn describe(s: &Workspace, n: &Node) -> Value {
    let g = &s.grid;
    match n {
        Node::Leaf(id) => {
            let leaf = &g.leaves[id];
            let tabs: Vec<_> = leaf
                .tabs
                .iter()
                .map(|&id| {
                    let d = s.list(id);
                    json!([
                        d.current().kind.1,
                        d.current().ns,
                        d.selected,
                        g.pinned.contains(&id),
                        s.filter(id).map(|f| f.query.text.as_str()).unwrap_or(""),
                        leaf.active == Some(id)
                    ])
                })
                .collect();
            json!([
                g.focus == *id,
                g.centered == Some(*id),
                g.shows_close(*id),
                tabs
            ])
        }
        Node::Split {
            horizontal,
            ratio,
            a,
            b,
            ..
        } => json!([horizontal, ratio, describe(s, a), describe(s, b)]),
    }
}
#[test]
fn ten_thousand_workspace_transitions() {
    let mut restored = 0;
    for seed in 1..=10 {
        let mut rng = seed;
        let mut next = |n: usize| {
            rng = (rng as u64)
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1);
            (rng >> 32) as usize % n
        };
        let mut s = Workspace::default();
        fixture::open(&mut s, "logs", true);
        for step in 0..1000 {
            let pane = s.grid.focus;
            let ids: Vec<_> = s.grid.leaves.keys().copied().collect();
            let target = ids[next(ids.len())];
            let current = s.grid.active();
            match next(20) {
                0 if ids.len() < 5 => s.split(pane, next(2) == 0),
                1 if s.grid.shows_close(target) => s.close_pane(target),
                2 if current.is_some() => s.close_list(current.unwrap()),
                3 => {
                    s.grid.focus = target;
                }
                4 if current.is_some() => s.grid.move_list(current.unwrap(), target),
                5 if current.is_some() => {
                    s.grid.pinned.insert(current.unwrap());
                }
                6 | 7 => s.category(KINDS[next(KINDS.len())]),
                8 if current.is_some() => {
                    s.filter_mut(current.unwrap()).query =
                        TextEdit::new(["checkout", "node:01", ""][next(3)]);
                }
                9 => {
                    let id = s.open_list(POD);
                    let key = s.list(id).inventory.visible[next(13)].clone();
                    s.select_from(id, &key);
                    s.show_logs();
                }
                10 if s.logging() => s.grid.move_logs(Some(target)),
                11 if s.logging() => s.close_logs(),
                12 if s.logging() => s.grid.move_logs(None),
                13 => {
                    s.pick(Picker::Cluster);
                    s.choose(["demo-east", "demo-local", "demo-west"][next(3)]);
                }
                14 if s.desk.tabs.len() > 1 => s.close(next(s.desk.tabs.len())),
                15 => s.reorder_cluster(next(s.desk.tabs.len()), next(s.desk.tabs.len())),
                16 => s.switch(next(s.desk.tabs.len())),
                17 => s.pin_detail(),
                18 => {
                    let snap = session::snapshot(&s);
                    let shape = describe(&s, &s.grid.root);
                    let empty_selection = s.grid.empty_selection;
                    let mut r = Workspace::default();
                    fixture::open(&mut r, "picker", true);
                    r.previous_session =
                        Some(serde_json::from_slice(&serde_json::to_vec(&snap).unwrap()).unwrap());
                    r.receive(vec![]);
                    assert_eq!(
                        r.desk.current().cluster,
                        s.desk.current().cluster,
                        "seed {seed}, step {step}"
                    );
                    assert_eq!(
                        describe(&r, &r.grid.root),
                        shape,
                        "seed {seed}, step {step}"
                    );
                    assert_eq!(r.grid.streams.len(), s.grid.streams.len());
                    assert_eq!(
                        r.grid.empty_selection, empty_selection,
                        "seed {seed}, step {step}"
                    );
                    s = r;
                    restored += 1;
                }
                _ => s.collapsed = !s.collapsed,
            }
            validate(&s);
        }
    }
    assert!(restored > 400);
    println!("Passed 10000 transitions with {restored} decoded restores");
}
