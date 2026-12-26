//! The compact Node watch supplies allocatable capacity. Electron's
//! useNodeLoad joins a separate cluster report every 15 seconds. Keep that
//! report outside the watch stream, share the GET across visible splits,
//! and never carry a reading over to a replacement Node with the same name.
use super::*;
use engine::{Request, Response, enc};
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_secs(15);
type Watches = BTreeMap<Id, u64>;

struct Pending {
    id: u64,
    // Snapshot the names and UIDs before issuing the read. The service
    // returns only node names and cannot identify replacements for us.
    nodes: BTreeMap<Id, BTreeMap<String, String>>,
}

#[derive(Default)]
pub(super) struct State {
    cluster: String,
    watches: Watches,
    pending: Option<Pending>,
    last: Option<Instant>,
}

impl Workspace {
    fn visible_node_watches(&self) -> Watches {
        let d = &self.desk;
        if self.demo
            || !d.ready
            || d.current().cluster.is_empty()
            || d.tx.is_none()
            || self.panel.page != Page::Closed
        {
            return Watches::new();
        }
        self.grid
            .leaves
            .iter()
            .filter_map(|(&pane, leaf)| {
                if (self.grid.log_front && self.grid.centered == Some(pane))
                    || self.grid.image_on(pane).is_some()
                {
                    return None;
                }
                let id = leaf.active?;
                let desk = if id == 0 {
                    d
                } else {
                    self.grid.lists.get(&id)?
                };
                let tab = desk.current();
                (tab.kind.1 == "nodes"
                    && tab.cluster == d.current().cluster
                    && desk.ready
                    && desk.inventory.live
                    && desk.watch_id != 0
                    && !desk.inventory.rows.is_empty())
                .then_some((id, desk.watch_id))
            })
            .collect()
    }
    pub fn poll_node_load(&mut self) {
        let watches = self.visible_node_watches();
        let state = &mut self.grid.node_load;
        if watches.is_empty() {
            *state = State::default();
            return;
        }
        let cluster = &self.desk.current().cluster;
        if state.cluster == *cluster
            && state.watches == watches
            && (state.pending.is_some() || state.last.is_some_and(|last| last.elapsed() < INTERVAL))
        {
            return;
        }
        let nodes = watches
            .keys()
            .map(|&id| {
                let rows = &self.list(id).inventory.rows;
                let ids = rows
                    .iter()
                    .map(|(key, item)| (key.clone(), item.uid.clone()))
                    .collect();
                (id, ids)
            })
            .collect();
        self.operation_id += 1;
        let id = self.operation_id;
        self.grid.node_load = State {
            cluster: cluster.clone(),
            watches,
            pending: Some(Pending { id, nodes }),
            last: Some(Instant::now()),
        };
        self.desk.send(Request::Operation(
            id,
            format!("cluster/nodes/load?cluster={}", enc(cluster)),
            None,
        ))
    }
    pub(super) fn node_load_result(&mut self, id: u64, res: &Response) -> bool {
        let state = &mut self.grid.node_load;
        if state.pending.as_ref().map(|p| p.id) != Some(id) {
            return false;
        }
        let Some(pending) = state.pending.take() else {
            return false;
        };
        // Preserve the last successful readings on a failed or incomplete poll.
        let Ok(report) = res else { return true };
        let Some(nodes) = report["nodes"].as_object() else {
            return true;
        };
        if state.cluster != self.desk.current().cluster {
            return true;
        }
        let visible = self.visible_node_watches();
        let error = inventory::val(report, "usageError");
        for (list, uids) in pending.nodes {
            if !visible.contains_key(&list)
                || visible.get(&list) != self.grid.node_load.watches.get(&list)
            {
                continue;
            }
            let desk = self.list_mut(list);
            let mut changed = false;
            for (key, uid) in uids {
                let Some(item) = desk.inventory.rows.get_mut(&key) else {
                    continue;
                };
                if uid.is_empty() || item.uid != uid {
                    continue;
                }
                let load = nodes.get(&item.name);
                if load.is_some_and(|v| !v.is_object()) {
                    continue;
                }
                changed |= item.set_node_load(load, error);
            }
            if changed {
                desk.arrange()
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory::{Item, Kind, Sort};
    use serde_json::{Value, json};
    use std::sync::mpsc::{Receiver, channel};
    const NODES: Kind = Kind("Nodes", "nodes", "", "Node");
    fn node(name: &str, uid: &str, cpu: &str, pods: &str) -> Value {
        json!({"name":name,"uid":uid,"allocatable":{"cpu":cpu,"memory":"8Gi","pods":pods}})
    }
    fn populate(d: &mut Desk) {
        d.tab().cluster = "lab-a".into();
        d.tab().kind = NODES;
        d.ready = true;
        d.watch_id = 9;
        d.inventory = inventory::Inventory::default();
        for v in [
            node("a", "u-a", "2", "100"),
            node("b", "u-b", "4000m", "10"),
        ] {
            let row = Item::from(&v, NODES);
            d.inventory.rows.insert(row.key.clone(), row);
        }
        d.inventory.live = true;
        d.arrange()
    }
    fn setup() -> (Workspace, Receiver<Request>) {
        let mut s = Workspace::default();
        let (tx, rx) = channel();
        s.desk.tx = Some(tx);
        populate(&mut s.desk);
        (s, rx)
    }
    fn read(s: &mut Workspace, rx: &Receiver<Request>) -> u64 {
        s.poll_node_load();
        let Request::Operation(id, path, None) = rx.try_recv().unwrap() else {
            panic!("expected a GET")
        };
        assert_eq!(path, format!("cluster/nodes/load?cluster={}", enc("lab-a")));
        id
    }
    fn sample() -> Response {
        Ok(json!({"nodes":{
            "a":{"cpuUsage":1900,"cpuRequests":2500,"memoryUsage":6442450944u64,"memoryRequests":0,"pods":20},
            "b":{"cpuUsage":200,"cpuRequests":3600,"memoryRequests":0,"pods":7}
        }}))
    }
    #[test]
    fn one_read_for_visible_splits_and_no_reads_for_hidden_nodes() {
        let (mut s, rx) = setup();
        s.demo = true;
        s.poll_node_load();
        s.demo = false;
        s.desk.tab().kind = inventory::POD;
        s.poll_node_load();
        assert!(rx.try_recv().is_err());
        s.desk.tab().kind = NODES;
        let mut d = Desk::default();
        populate(&mut d);
        d.watch_id = 19;
        s.grid.lists.insert(2, d);
        s.grid.leaves.insert(
            2,
            Leaf {
                active: Some(2),
                tabs: vec![2],
            },
        );
        let id = read(&mut s, &rx);
        s.poll_node_load();
        assert!(rx.try_recv().is_err());
        assert!(s.node_load_result(id, &sample()));
        for d in [&s.desk, s.list(2)] {
            assert_eq!(
                &d.inventory.rows["/a"].cells[6..11],
                ["95%", "125%", "75%", "0%", "20/100"]
            );
        }
        s.poll_node_load();
        assert!(rx.try_recv().is_err());
        s.grid.node_load.last = Some(Instant::now() - INTERVAL);
        let id = read(&mut s, &rx);
        assert!(s.node_load_result(id, &Err("temporary".into())));
        assert_eq!(s.list(2).inventory.rows["/a"].cells[6], "95%");
    }
    #[test]
    fn late_node_read_cannot_cross_cluster_watch_or_uid() {
        let (mut s, rx) = setup();
        let id = read(&mut s, &rx);
        s.desk.tab().cluster = "lab-b".into();
        s.node_load_result(id, &sample());
        assert_eq!(s.desk.inventory.rows["/a"].cells[6], "-");
        s.desk.tab().cluster = "lab-a".into();
        s.desk.watch_id += 1;
        let id = read(&mut s, &rx);
        s.desk.watch_id += 1;
        s.node_load_result(id, &sample());
        assert_eq!(s.desk.inventory.rows["/a"].cells[6], "-");
        let id = read(&mut s, &rx);
        s.desk.inventory.rows.get_mut("/a").unwrap().uid = "replacement".into();
        assert!(!s.node_load_result(id + 1, &sample()));
        assert!(s.node_load_result(id, &sample()));
        assert_eq!(s.desk.inventory.rows["/a"].cells[6], "-");
        assert_eq!(s.desk.inventory.rows["/b"].cells[6], "5%");
    }
    #[test]
    fn node_usage_sorting_follows_percent_and_recomputes_on_watch_update() {
        let (mut s, rx) = setup();
        let id = read(&mut s, &rx);
        s.node_load_result(id, &sample());
        s.desk.sort(Sort::Field(7));
        assert_eq!(s.desk.inventory.visible[0], "/b");
        s.desk.sort(Sort::Field(10));
        assert_eq!(s.desk.inventory.visible[0], "/a");
        let inv = &mut s.desk.inventory;
        inv.receive(
            &json!({"action":"modified","item":node("a","u-a","4","50")}),
            NODES,
            "",
        );
        let row = &inv.rows["/a"];
        assert_eq!(&row.cells[6..11], ["48%", "63%", "75%", "0%", "20/50"]);
        assert!(row.matches_search("48%") && !row.matches_search("95%"));
        inv.receive(
            &json!({"action":"modified","item":node("a","new-a","4","50")}),
            NODES,
            "",
        );
        assert_eq!(inv.rows["/a"].cells[6], "-");
    }
    #[test]
    fn missing_metrics_preserve_requests_without_inventing_usage() {
        let (mut s, rx) = setup();
        let id = read(&mut s, &rx);
        s.node_load_result(id,&Ok(json!({"nodes":{"a":{"cpuRequests":500,"memoryRequests":0,"pods":2}},"usageError":"not available"})));
        let a = &s.desk.inventory.rows["/a"];
        assert_eq!(&a.cells[6..11], ["-", "25%", "-", "0%", "2/100"]);
        assert!(
            a.node_meters
                .as_ref()
                .unwrap()
                .help(8)
                .contains("not available")
        );
        assert_eq!(
            &s.desk.inventory.rows["/b"].cells[6..11],
            ["-", "0%", "-", "0%", "0/10"]
        );
    }
    #[test]
    fn node_table_renders_load_columns() {
        let mut rt = crate::tests::setup("pods");
        rt.update(|s, _| {
            populate(&mut s.desk);
            let report = sample().unwrap();
            let a = s.desk.inventory.rows.get_mut("/a").unwrap();
            a.set_node_load(Some(&report["nodes"]["a"]), "");
        });
        crate::tests::settle(&mut rt);
        for col in 6..11 {
            assert!(
                rt.find(&format!("node-load-0-{col}")).is_some(),
                "column {col}"
            );
        }
    }
}
