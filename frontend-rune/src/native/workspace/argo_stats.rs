//! Dashboard projection of the native Argo inventory. Mirrors argo.ComputeStats.
use super::*;
use std::time::Instant;

#[derive(Default)]
pub struct Stats {
    pub cluster: String,
    pub total: usize,
    pub syncing: usize,
    pub recent: usize,
    pub sync: BTreeMap<String, usize>,
    pub health: BTreeMap<String, usize>,
    pub attention: Vec<Value>,
}

impl Stats {
    fn summarize(cluster: &str, entries: &[Value], now: i64) -> Self {
        let mut stats = Self {
            cluster: cluster.into(),
            total: entries.len(),
            ..Default::default()
        };
        let mut unhealthy = Vec::new();
        for app in entries {
            let health = status(app, "health");
            *stats.health.entry(health.into()).or_default() += 1;
            *stats
                .sync
                .entry(status(app, "syncStatus").into())
                .or_default() += 1;
            if matches!(val(app, "operationPhase"), "Running" | "Terminating") {
                stats.syncing += 1;
            }
            let last = inventory::timestamp(val(app, "lastSyncedAt"));
            if last != 0 && now - last < 86400 {
                stats.recent += 1;
            }
            if matches!(health, "Degraded" | "Missing") {
                unhealthy.push(app);
            }
        }
        unhealthy.sort_by(|a, b| {
            rank("health", val(a, "health"))
                .cmp(&rank("health", val(b, "health")))
                .then_with(|| val(a, "name").cmp(val(b, "name")))
        });
        // Only retain identity and presentation fields on the dashboard.
        stats.attention = unhealthy
            .into_iter()
            .take(5)
            .map(|app| {
                json!({"kind":"Application","name":app["name"],"namespace":app["namespace"],
                "uid":app["uid"],"health":app["health"],"syncStatus":app["syncStatus"]})
            })
            .collect();
        stats
    }
}

impl Workspace {
    pub(super) fn poll_argo_overview(&mut self) {
        let f = &mut self.panel;
        if self.demo
            || f.page != Overview
            || f.cluster.is_empty()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.current().cluster != f.cluster
            || f.pending.is_some()
            || f.argo.poll.is_some()
            || f.argo.refreshed.is_some_and(|t| t.elapsed().as_secs() < 15)
        {
            return;
        }
        self.operation_id += 1;
        f.argo.poll = Some(self.operation_id);
        f.argo.refreshed = Some(Instant::now());
        self.desk.send(Request::Operation(
            self.operation_id,
            format!("workspace/argo?cluster={}", enc(&f.cluster)),
            None,
        ));
    }
    pub(crate) fn argo_overview_result(&mut self, result: Response) {
        let f = &mut self.panel;
        f.argo.poll = None;
        if f.page != Overview || f.cluster.is_empty() || self.desk.current().cluster != f.cluster {
            return;
        }
        if f.argo
            .stats
            .as_ref()
            .is_some_and(|st| st.cluster != f.cluster)
        {
            f.argo.stats = None;
        }
        let Ok(data) = result else {
            f.argo.stale = true;
            return;
        };
        if data["installed"] == false {
            f.argo.stats = None;
            f.argo.stale = false;
            return;
        }
        let Some(items) = data["items"].as_array() else {
            f.argo.stale = true;
            return;
        };
        if data["installed"] != true
            || (items.is_empty() && f.argo.stats.as_ref().is_some_and(|s| s.total > 0))
        {
            f.argo.stale = true;
            return;
        }
        f.argo.stale = false;
        f.argo.stats = Some(Stats::summarize(
            &f.cluster,
            items,
            time::OffsetDateTime::now_utc().unix_timestamp(),
        ));
    }
    pub(crate) fn open_argo_widget(&mut self, app: Option<&Value>) {
        let f = &self.panel;
        let Some(stats) = f.argo.stats.as_ref() else {
            return;
        };
        if f.page != Overview
            || stats.cluster != f.cluster
            || self.desk.current().cluster != f.cluster
        {
            return;
        }
        let Some(app) = app else {
            self.open_panel(Argo);
            return;
        };
        if ["uid", "namespace", "name"]
            .iter()
            .any(|k| val(app, k).is_empty())
            || !stats.attention.iter().any(|v| v == app)
        {
            return;
        }
        let mut target = app.clone();
        if self.demo {
            let fixture = demo(&Panel::default());
            let Some(entry) = list(&fixture, "items")
                .iter()
                .find(|r| r["uid"] == app["uid"] && key(r) == key(app))
            else {
                return;
            };
            target = entry.clone();
        }
        self.open_target(Argo, target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    fn overview() -> rune::Runtime<Workspace> {
        let mut rt = setup("pods");
        assert!(rt.state.demo && rt.state.desk.tx.is_none());
        rt.update(|s, _| s.open_panel(Overview));
        settle(&mut rt);
        rt
    }
    #[test]
    fn totals_and_attention_match_service() {
        let now = inventory::timestamp("2026-02-02T10:00:00Z");
        let entries = json!([
            {"name":"d","health":"Missing","lastSyncedAt":"2026-02-01T10:00:00Z"},
            {"name":"a","health":"Degraded","operationPhase":"Terminating","lastSyncedAt":"2026-02-01T10:00:01Z"},
            {"name":"e","health":"Missing","syncStatus":"Synced","operationPhase":"Running"},
            {"name":"z","health":"Degraded","repoUrl":"example.invalid","lastSyncedAt":"unknown"},
            {"name":"b","health":"Missing"},{"name":"c","health":"Missing"},{"name":"x"}
        ]);
        let st = Stats::summarize("demo-west", entries.as_array().unwrap(), now);
        assert_eq!((st.total, st.syncing, st.recent), (7, 2, 1));
        assert_eq!(
            (
                st.sync["Unknown"],
                st.health["Missing"],
                st.health["Unknown"]
            ),
            (6, 4, 1)
        );
        assert_eq!(
            st.attention
                .iter()
                .map(|r| val(r, "name"))
                .collect::<Vec<_>>(),
            ["a", "z", "b", "c", "d"]
        );
        assert!(st.attention[1].get("repoUrl").is_none());
    }
    #[test]
    fn dashboard_links_and_empty_installation() {
        let mut rt = overview();
        click(&mut rt, "dashboard-argo-app-argocd/checkout");
        assert_eq!(rt.state.panel.page, Argo);
        assert_eq!(rt.state.panel.target["uid"], "checkout-id");
        assert_eq!(rt.state.panel.target["destNamespace"], "shop");
        click(&mut rt, "argo-back");
        assert!(rt.find("argo-open-argocd/metrics").is_some());
        rt.update(|s, _| s.open_panel(Overview));
        settle(&mut rt);
        click(&mut rt, "dashboard-argo-list");
        assert_eq!(rt.state.panel.page, Argo);
        assert!(rt.state.panel.target.is_null());
        rt.update(|s, _| {
            s.open_panel(Overview);
            s.argo_overview_result(Ok(json!({"installed":true,"items":[{"health":"Healthy"}]})));
        });
        settle(&mut rt);
        assert!(rt.find("dashboard-argo-healthy").is_some());
        rt.update(|s, _| s.argo_overview_result(Ok(json!({"installed":false,"items":[]}))));
        settle(&mut rt);
        assert!(rt.find("dashboard-argo-list").is_none());
    }
    #[test]
    fn overview_reads_are_scoped_and_late_results_dropped() {
        let mut rt = overview();
        let s = &mut rt.state;
        let (sender, receiver) = std::sync::mpsc::channel();
        s.desk.tx = Some(sender);
        s.demo = false;
        s.poll_argo();
        let Request::Operation(id, path, None) = receiver.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(path, "workspace/argo?cluster=demo%2Dwest");
        s.panel_response(id, Ok(json!({"installed":true,"items":[]})));
        assert!(s.panel.argo.stale);
        assert_eq!(s.panel.argo.stats.as_ref().unwrap().total, 2);
        s.poll_argo();
        assert!(receiver.try_recv().is_err());
        let target = s.panel.argo.stats.as_ref().unwrap().attention[0].clone();
        let mut wrong = target.clone();
        wrong["uid"] = json!("replaced");
        s.open_argo_widget(Some(&wrong));
        assert_eq!(s.panel.page, Overview);
        s.panel.argo.refreshed = None;
        s.poll_argo();
        let Request::Operation(id, _, None) = receiver.try_recv().unwrap() else {
            panic!()
        };
        s.open_argo_widget(Some(&target));
        let Request::Operation(detail, path, None) = receiver.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(
            path,
            "workspace/argo?cluster=demo%2Dwest&namespace=argocd&name=checkout&uid=checkout%2Did"
        );
        s.panel_response(id, Ok(json!({"installed":false})));
        assert_eq!(s.panel.pending.map(|pair| pair.0), Some(detail));
        assert!(s.panel.argo.stats.is_none());
    }
}
