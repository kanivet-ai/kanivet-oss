//! CloudNativePG cluster state. Keep all reviewed identities and operator
//! responses local to the panel, including during silent ten-second refreshes.
use super::*;
use std::collections::BTreeSet;
use std::time::Instant;

// frontend/src/components/icons/PostgresIcon.tsx.
pub static ICON: rune::Icon = rune::Icon {
    name: "kanivet-postgres",
    view: 24.,
    body: r###"<g fill="none"><ellipse cx="11" cy="5.5" rx="6.5" ry="2.5" stroke="currentColor" stroke-width="1.6" />
    <path d="M4.5 5.5v12c0 1.4 2.9 2.5 6.5 2.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    <path d="M17.5 5.5V11" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    <path d="M4.5 11.5c0 1.4 2.9 2.5 6.5 2.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    <circle cx="17.5" cy="17" r="3.5" stroke="currentColor" stroke-width="1.6" />
    <path d="M16 17l1.1 1.1 2-2.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
  </g>"###,
};

pub const HEALTHS: [&str; 4] = ["Healthy", "Degraded", "Progressing", "Failing"];
pub fn key(t: &Value) -> String {
    format!("{}/{}", val(t, "namespace"), val(t, "name"))
}
pub fn method(t: &Value) -> String {
    match val(t, "backupMethod") {
        "barmanObjectStore" => "Barman object store".to_owned(),
        "volumeSnapshot" => "Volume snapshot".to_owned(),
        "plugin" => format!("Plugin {}", val(t, "backupPlugin"))
            .trim()
            .to_owned(),
        _ => "Not configured".to_owned(),
    }
}
pub fn lag(seconds: Option<f64>) -> String {
    match seconds.filter(|s| s.is_finite()) {
        None => "unknown".to_owned(),
        Some(s) if s < 1. => "in sync".to_owned(),
        Some(s) if s < 10. => format!("{s:.1} s"),
        Some(s) if s < 60. => format!("{} s", s.round()),
        Some(s) if s < 3600. => format!("{} min", (s / 60.).round()),
        Some(s) => format!("{:.1} h", s / 3600.),
    }
}
pub fn overdue(t: &Value, now: i64) -> bool {
    !val(t, "backupMethod").is_empty()
        && (val(t, "lastSuccessfulBackup").is_empty()
            || now.saturating_sub(inventory::timestamp(val(t, "lastSuccessfulBackup"))) > 86400)
}
pub fn switching(t: &Value) -> bool {
    !val(t, "targetPrimary").is_empty() && t["targetPrimary"] != t["currentPrimary"]
}
pub fn promotable(data: &Value, i: &Value) -> bool {
    !switching(&data["cluster"])
        && i["role"] == "replica"
        && i["ready"] == true
        && i["status"] != "failed"
        && !val(&data["podUids"], val(i, "name")).is_empty()
}
#[derive(Default)]
pub struct State {
    pub health: String,
    pub stale_only: bool,
    pub folded: BTreeSet<&'static str>,
    pub storage: bool,
    pub expand_backups: bool,
    pub selected: Option<(&'static str, String)>,
    pub review: Option<Review>,
    pub feedback: String,
    pub stale: String,
    pub refreshed: Option<Instant>,
    pub poll: Option<u64>,
}
pub struct Review {
    pub action: &'static str,
    pub cluster: String,
    pub summary: Value,
    pub instance: String,
    pub pod_uid: String,
}
impl State {
    pub fn matches(&self, t: &Value, q: &str, now: i64) -> bool {
        (self.health.is_empty() || t["health"] == self.health)
            && (!self.stale_only || overdue(t, now))
            && key(t).to_lowercase().contains(q)
    }
}
impl Panel {
    pub fn pg_path(&self) -> String {
        let mut path = format!("workspace/cnpg?cluster={}", enc(&self.cluster));
        if !self.target.is_null() {
            path.push_str(&format!(
                "&namespace={}&name={}&uid={}",
                enc(self.ns()),
                enc(self.name()),
                enc(val(&self.target, "uid"))
            ));
        }
        path
    }
    fn pg_current(&self, summary: &Value) -> Option<&Value> {
        if self.target.is_null() {
            list(&self.data, "items")
                .iter()
                .find(|row| row["uid"] == summary["uid"])
        } else if self.target["uid"] == summary["uid"] {
            self.data.get("cluster")
        } else {
            None
        }
    }
    pub fn pg_payload(&self) -> Option<Value> {
        let r = self.cnpg.review.as_ref()?;
        let t = self.pg_current(&r.summary)?;
        if r.cluster != self.cluster
            || r.summary != *t
            || val(t, "uid").is_empty()
            || val(t, "resourceVersion").is_empty()
        {
            return None;
        }
        match r.action {
            "backup" if t["backupAvailable"] == true => (),
            "restart" if !self.target.is_null() && !switching(t) => (),
            "promote"
                if !self.target.is_null()
                    && r.pod_uid == val(&self.data["podUids"], &r.instance)
                    && list(&self.data, "instances")
                        .iter()
                        .any(|i| i["name"] == r.instance && promotable(&self.data, i)) =>
            {
                ()
            }
            _ => return None,
        }
        Some(
            json!({"action":r.action,"confirmed":true,"instance":r.instance,"podUID":r.pod_uid,
            "target":{"cluster":r.cluster,"name":t["name"],"namespace":t["namespace"],"uid":t["uid"],"resourceVersion":t["resourceVersion"]}}),
        )
    }
}
impl Workspace {
    pub fn pg_open(&mut self, summary: Value) {
        let f = &mut self.panel;
        if f.page != Postgres || f.pending.is_some() || f.cnpg.review.is_some() {
            return;
        }
        f.target = summary;
        f.data = Value::Null;
        f.cnpg.feedback.clear();
        f.cnpg.stale.clear();
        f.cnpg.selected = None;
        f.cnpg.expand_backups = false;
        f.cnpg.folded.clear();
        f.cnpg.storage = false;
        self.panel_load()
    }
    pub fn pg_review(&mut self, action: &'static str, summary: &Value, instance: &str) {
        let f = &mut self.panel;
        if f.page != Postgres || f.pending.is_some() || f.cnpg.review.is_some() {
            return;
        }
        f.cnpg.poll = None;
        f.error.clear();
        f.cnpg.feedback.clear();
        f.cnpg.review = Some(Review {
            action,
            summary: summary.clone(),
            cluster: f.cluster.clone(),
            instance: instance.into(),
            pod_uid: val(&f.data["podUids"], instance).into(),
        });
        if f.pg_payload().is_none() {
            f.cnpg.review = None;
            f.error =
                "This operation is unavailable for the selected cluster. Refresh its status.".into()
        }
    }
    pub fn pg_commit(&mut self) {
        if self.panel.page != Postgres || self.panel.pending.is_some() {
            return;
        }
        let Some(payload) = self.panel.pg_payload() else {
            self.panel.cnpg.review = None;
            self.panel.error =
                "The selection changed. Refresh and review the cluster again.".into();
            return;
        };
        self.dispatch(
            Stage::Commit,
            format!("workspace/cnpg?cluster={}", enc(&self.panel.cluster)),
            Some(payload),
        );
    }
    pub fn pg_result(&mut self, stage: Stage, res: Response, background: bool) {
        let f = &mut self.panel;
        if self.desk.current().cluster != f.cluster
            || (background && (f.pending.is_some() || f.cnpg.review.is_some()))
        {
            return;
        }
        if stage == Stage::Commit {
            let Some(r) = f.cnpg.review.take() else {
                return;
            };
            match res {
                Err(msg) => {
                    f.error = msg;
                    return;
                }
                Ok(v) if v["accepted"] == true => {
                    f.cnpg.feedback = match r.action {
                        "backup" => format!(
                            "Backup {} requested for {}.",
                            val(&v, "backup"),
                            key(&r.summary)
                        ),
                        "promote" => format!("Switchover to {} requested.", r.instance),
                        _ => format!("Rolling restart of {} requested.", key(&r.summary)),
                    };
                    self.panel_load();
                }
                _ => f.error = "No confirmation was received. Refresh before retrying.".into(),
            }
            return;
        }
        let v = match res {
            Err(msg) => {
                if background && !f.data.is_null() {
                    f.cnpg.stale = msg;
                } else {
                    f.error = msg;
                }
                return;
            }
            Ok(v) => v,
        };
        if !f.target.is_null() {
            let row = &v["cluster"];
            if row["uid"] != f.target["uid"] || key(row) != key(&f.target) {
                f.error = "The PostgreSQL cluster changed. Reopen it from the list.".into();
                return;
            }
            f.target = row.clone();
        }
        if !f.cnpg.stale.is_empty() || f.data.is_null() {
            f.error.clear()
        }
        f.cnpg.stale.clear();
        f.data = v;
    }
    pub fn poll_cnpg(&mut self) {
        let f = &mut self.panel;
        if self.demo
            || f.page != Postgres
            || f.pending.is_some()
            || f.cnpg.review.is_some()
            || f.cnpg.poll.is_some()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || f.cluster != self.desk.current().cluster
            || f.cnpg.refreshed.is_some_and(|t| t.elapsed().as_secs() < 10)
        {
            return;
        }
        self.operation_id += 1;
        f.cnpg.poll = Some(self.operation_id);
        f.cnpg.refreshed = Some(Instant::now());
        self.desk
            .send(Request::Operation(self.operation_id, f.pg_path(), None))
    }
}
pub(super) fn demo(f: &Panel) -> Value {
    let primary = json!({"name":"orders","namespace":"shop","uid":"orders-id","resourceVersion":"41",
        "health":"Healthy","phase":"Cluster in healthy state","instances":2,"readyInstances":2,
        "currentPrimary":"orders-1","targetPrimary":"orders-1","timeline":3,"storageSize":"12Gi","image":"postgres:17",
        "backupMethod":"volumeSnapshot","backupAvailable":true,"lastSuccessfulBackup":"2025-01-03T00:00:00Z"});
    let other = json!({"name":"ledger","namespace":"finance","uid":"ledger-id","resourceVersion":"42",
        "health":"Degraded","phase":"Waiting for a replica","instances":2,"readyInstances":1,"currentPrimary":"ledger-1","backupAvailable":false});
    if f.target.is_null() {
        return json!({"items":[primary,other]});
    }
    if f.name() == "ledger" {
        return json!({"cluster":other,"instances":[{"name":"ledger-1","role":"primary","status":"healthy","ready":true}],"backups":[]});
    }
    json!({"cluster":primary,"instances":[
        {"name":"orders-1","role":"primary","status":"healthy","ready":true,"node":"worker-01","restarts":0},
        {"name":"orders-2","role":"replica","status":"replicating","ready":true,"node":"worker-02","restarts":1,"lagSeconds":4.2}],
        "podUids":{"orders-1":"pod-one","orders-2":"pod-two"},
        "backups":[{"name":"orders-nightly","phase":"completed","method":"volumeSnapshot","startedAt":"2025-01-03T00:00:00Z","stoppedAt":"2025-01-03T00:05:00Z"}],
        "scheduledBackups":[{"name":"nightly","schedule":"0 0 2 * * *","suspended":false}],
        "poolers":[{"name":"orders-pool","type":"rw","instances":2,"poolMode":"transaction"}],
        "conditions":[{"type":"Ready","status":"True","reason":"ClusterIsReady"}]})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    fn overview() -> rune::Runtime<Workspace> {
        let mut rt = setup("pods");
        input(&mut rt, "tree-search", "PostgreSQL clusters");
        click(&mut rt, "PostgreSQL clusters");
        assert_eq!(rt.state.panel.page, Postgres);
        rt
    }
    #[test]
    fn search_health_and_backup_age_scope_the_list_and_survive_drilldown() {
        let mut rt = overview();
        assert!(rt.find("pg-backup-finance/ledger").is_none());
        click(&mut rt, "pg-filter-Degraded");
        assert!(rt.find("pg-open-shop/orders").is_none());
        click(&mut rt, "pg-filter-Healthy");
        assert!(rt.find("pg-open-finance/ledger").is_none());
        input(&mut rt, "pg-search", "SHOP/ORD");
        click(&mut rt, "pg-backup-shop/orders");
        let body = rt.state.panel.pg_payload().unwrap();
        assert_eq!(body["target"]["cluster"], "demo-west");
        assert_eq!(body["target"]["uid"], "orders-id");
        click(&mut rt, "pg-cancel");
        click(&mut rt, "pg-open-shop/orders");
        click(&mut rt, "pg-instances-orders-2");
        assert_eq!(rt.state.panel.cnpg.selected.as_ref().unwrap().1, "orders-2");
        click(&mut rt, "pg-instances-orders-2");
        click(&mut rt, "pg-backups-orders-nightly");
        assert_eq!(
            rt.state.panel.cnpg.selected.as_ref().unwrap().1,
            "orders-nightly"
        );
        click(&mut rt, "pg-section-backups");
        assert!(rt.find("pg-backups-orders-nightly").is_none());
        click(&mut rt, "pg-back");
        assert_eq!(rt.state.panel.filter.text, "SHOP/ORD");
        assert_eq!(rt.state.panel.cnpg.health, "Healthy");
        assert!(rt.find("pg-open-shop/orders").is_some());
    }
    #[test]
    fn promotion_requires_reviewed_ready_replica_and_pauses_polling() {
        let mut rt = overview();
        click(&mut rt, "pg-open-shop/orders");
        assert!(rt.find("pg-promote-orders-1").is_none());
        click(&mut rt, "pg-promote-orders-2");
        let body = rt.state.panel.pg_payload().unwrap();
        assert_eq!(body["instance"], "orders-2");
        assert_eq!(body["podUID"], "pod-two");
        assert_eq!(body["target"]["resourceVersion"], "41");
        rt.update(|s, _| s.panel.data["podUids"]["orders-2"] = json!("new-pod"));
        settle(&mut rt);
        click(&mut rt, "pg-confirm");
        assert!(rt.state.panel.error.contains("changed"));
        assert!(rt.state.panel.cnpg.review.is_none());
        click(&mut rt, "pg-restart");
        click(&mut rt, "pg-confirm");
        assert!(rt.state.panel.error.contains("Offline demo"));
        assert!(rt.state.panel.pending.is_none());
        click(&mut rt, "pg-cancel");
        rt.update(|s, _| s.panel.data["cluster"]["targetPrimary"] = json!("orders-2"));
        settle(&mut rt);
        assert!(rt.find("pg-promote-orders-2").is_none());
        assert!(rt.find("pg-restart").is_none());
    }
    #[test]
    fn background_updates_preserve_data_on_error_and_cannot_retarget_a_review() {
        let mut rt = overview();
        let s = &mut rt.state;
        let (sender, receiver) = std::sync::mpsc::channel();
        s.desk.tx = Some(sender);
        s.demo = false;
        s.panel.cnpg.refreshed = None;
        s.poll_cnpg();
        let Request::Operation(token, path, None) = receiver.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(path, "workspace/cnpg?cluster=demo%2Dwest");
        s.panel_response(token, Err("API offline".into()));
        assert_eq!(list(&s.panel.data, "items").len(), 2);
        assert_eq!(s.panel.cnpg.stale, "API offline");
        s.panel.cnpg.refreshed = None;
        s.poll_cnpg();
        let Request::Operation(id, _, None) = receiver.try_recv().unwrap() else {
            panic!()
        };
        let target = s.panel.data["items"][0].clone();
        s.pg_review("backup", &target, "");
        s.panel_response(id, Ok(json!({"items":[]})));
        s.panel.cnpg.refreshed = None;
        s.poll_cnpg();
        assert!(receiver.try_recv().is_err());
        assert_eq!(s.panel.pg_payload().unwrap()["target"]["uid"], "orders-id");
        s.panel.data["items"][0]["resourceVersion"] = json!("new");
        s.pg_commit();
        assert!(receiver.try_recv().is_err());
        assert!(s.panel.error.contains("changed"));
    }
    #[test]
    fn formats_operator_health_inputs_lag_and_backup_age() {
        for (n, result) in [
            (0.8, "in sync"),
            (4.2, "4.2 s"),
            (32.4, "32 s"),
            (180., "3 min"),
            (5400., "1.5 h"),
        ] {
            assert_eq!(lag(Some(n)), result);
        }
        assert_eq!(lag(None), "unknown");
        assert_eq!(lag(Some(f64::NAN)), "unknown");
        let backup = json!({"backupMethod":"plugin","backupPlugin":"example","lastSuccessfulBackup":"2025-01-03T00:00:00Z"});
        let start = inventory::timestamp(val(&backup, "lastSuccessfulBackup"));
        assert!(!overdue(&backup, start + 86400));
        assert!(overdue(&backup, start + 86401));
        assert!(overdue(&json!({"backupMethod":"volumeSnapshot"}), start));
        assert!(!overdue(&json!({}), start));
        assert_eq!(method(&backup), "Plugin example");
    }
}
