//! Context preferences and manual sign-in are separate from discovery logins.
//! Only the cached-only batch endpoint may run from a refresh or a tab change.
use super::*;

impl Manager {
    pub fn initial_disabled(&mut self, names: Vec<String>) {
        self.disabled_contexts = names.into_iter().collect();
    }

    pub fn context_disabled(&self, name: &str) -> bool {
        self.disabled_contexts.contains(name)
            || self.status(name)["errorCode"] == "context_disabled"
    }

    pub fn context_busy(&self, name: &str) -> bool {
        self.pending
            .values()
            .any(|task| matches!(task, ManualLogin(n) | SetDisabled(n, _) if n==name))
    }

    pub fn needs_login(&self, name: &str) -> bool {
        !self.context_disabled(name)
            && matches!(
                val(self.status(name), "errorCode"),
                "login_required" | "login_failed"
            )
    }

    fn set_status(&mut self, name: &str, status: Value) {
        if !self.statuses.is_object() {
            self.statuses = json!({});
        }
        self.statuses[name] = status;
    }

    pub(super) fn cached_response(&mut self, value: &Value, only: Option<&str>) {
        if let Some(rows) = value["statuses"].as_object() {
            for (name, status) in rows {
                if only.is_some_and(|target| target != name) || self.context_busy(name) {
                    continue;
                }
                if status["healthy"].is_boolean() {
                    self.set_status(name, status.clone());
                }
            }
        }
    }

    fn discard_cached_reads(&mut self, name: &str) {
        // A batch started before an explicit action may contain old state.
        self.pending.retain(|_, task| {
            !matches!(task, Statuses) && !matches!(task,CurrentStatus(n) if n==name)
        });
    }
}

impl Workspace {
    pub fn refresh_context_status(&mut self) {
        if self.demo || !self.desk.ready || self.desk.tx.is_none() {
            return;
        }
        let current = &self.desk.current().cluster;
        if current.is_empty() {
            self.manager.last_current_status = None;
            return;
        }
        if self.manager.context_busy(current)
            || self
                .manager
                .last_current_status
                .as_ref()
                .is_some_and(|(name, when)| {
                    name == current && when.elapsed() < Duration::from_secs(10)
                })
        {
            return;
        }
        let name = current.clone();
        self.manager.last_current_status = Some((name.clone(), std::time::Instant::now()));
        if self
            .manager
            .pending
            .values()
            .any(|task| matches!(task, Statuses))
            && self.desk.clusters.contains(&name)
        {
            return;
        }
        self.manage(
            CurrentStatus(name.clone()),
            Method::Post,
            "clusters/status/batch",
            json!({"clusters":[name],"cachedOnly":true}),
        );
    }

    pub fn manual_login(&mut self, name: &str) {
        if name.is_empty()
            || self.desk.current().cluster != name
            || self.manager.context_busy(name)
            || !self.manager.needs_login(name)
        {
            return;
        }
        self.manage(
            ManualLogin(name.into()),
            Method::Post,
            &format!("cluster/login?cluster={}", enc(name)),
            Value::Null,
        );
    }

    pub fn set_context_disabled(&mut self, name: &str, disabled: bool) {
        if name.is_empty()
            || !self.desk.clusters.iter().any(|n| n == name)
            || self.manager.context_busy(name)
            || self.manager.context_disabled(name) == disabled
        {
            return;
        }
        self.cancel_cluster_click();
        self.manage(
            SetDisabled(name.into(), disabled),
            Method::Put,
            &format!("cluster/disabled?cluster={}", enc(name)),
            json!({"disabled":disabled}),
        );
    }

    pub(super) fn context_result(&mut self, name: &str, disabled: Option<bool>, result: Response) {
        let m = &mut self.manager;
        m.discard_cached_reads(name);
        let mut status = match result {
            Ok(status)
                if status["healthy"].is_boolean()
                    && (val(&status, "name").is_empty() || val(&status, "name") == name) =>
            {
                status
            }
            _ if disabled.is_some() => {
                m.error = "Could not update context".into();
                return;
            }
            _ => json!({"name":name,"healthy":false,"errorCode":"login_failed",
                "error":"Could not complete sign-in.","responseTimeMs":0}),
        };
        let healthy = status["healthy"] == true;
        if !healthy {
            if val(&status, "errorCode").is_empty() {
                status["errorCode"] = json!("connection_failed");
            }
            if val(&status, "error").is_empty() {
                status["error"] = json!("Connection failed");
            }
        }
        m.set_status(name, status);
        match disabled {
            Some(off) => {
                // Older list snapshots must not roll back an accepted preference.
                m.pending
                    .retain(|_, task| !matches!(task, Metadata | Contexts));
                if m.error == "Could not update context" {
                    m.error.clear();
                }
                if off {
                    m.disabled_contexts.insert(name.into());
                    self.context_off(name);
                } else {
                    m.disabled_contexts.remove(name);
                }
            }
            None if healthy => self.login_ready(name),
            None => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    // Render synthetic states only. No UI events, transport, login or preference writes.
    fn profiles(compact: bool) -> Runtime<Workspace> {
        let mut s = Workspace::default();
        fixture::open(&mut s, "picker", true);
        s.desk.clusters = ["lab-denied", "lab-disabled", "lab-login", "lab-ready"]
            .into_iter()
            .map(String::from)
            .collect();
        s.picker_page = 1;
        s.manager.initial_disabled(vec!["lab-disabled".into()]);
        s.manager.cached_response(&json!({"statuses":{
            "lab-ready":{"healthy":true,"responseTimeMs":6},
            "lab-denied":{"healthy":false,"errorCode":"login_failed","error":"Access denied","responseTimeMs":0},
            "lab-login":{"healthy":false,"errorCode":"login_required","error":"Sign in to continue","responseTimeMs":0},
            "lab-disabled":{"healthy":false,"errorCode":"context_disabled","responseTimeMs":0}
        }}),None);
        let mut rt = Runtime::new(
            s,
            view::render,
            if compact { (900., 560.) } else { (1440., 900.) },
            Env::new(!compact, 1.),
        );
        rt.frame(0.);
        crate::tests::settle(&mut rt);
        rt
    }

    #[test]
    fn disabled_profile_is_visible_only_in_manage_groups() {
        for compact in [true, false] {
            let rt = profiles(compact);
            let elements = rt.elements();
            let get = |key: &str| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("missing {key}"))
            };
            assert!(get("open-lab-disabled").disabled);
            let enable = get("context-toggle-lab-disabled");
            assert!(!enable.disabled);
            assert_eq!(enable.label.as_deref(), Some("Enable context"));
            assert!(enable.rect[2] > 0. && enable.rect[3] > 0.);
            let status = get("context-status-lab-disabled");
            assert_eq!(status.text.as_deref(), Some("Disabled"));
            assert!(enable.rect[0] + enable.rect[2] <= status.rect[0]);
            assert!(
                !rt.state
                    .quick_choices()
                    .iter()
                    .any(|name| name == "lab-disabled")
            );
            assert!(!rt.state.manager.needs_login("lab-disabled"));
            assert!(rt.state.manager.pending.is_empty());
            assert!(rt.state.desk.tx.is_none());
        }
    }

    #[test]
    fn login_required_and_failed_profiles_replace_latency() {
        for compact in [true, false] {
            let rt = profiles(compact);
            let elements = rt.elements();
            for (name, expected) in [
                ("lab-denied", "Auth failed"),
                ("lab-login", "Sign in"),
                ("lab-ready", "6ms"),
            ] {
                let key = format!("context-status-{name}");
                let title = elements
                    .iter()
                    .find(|e| e.key.as_ref() == Some(&key))
                    .unwrap_or_else(|| panic!("missing {key}"));
                assert_eq!(title.text.as_deref(), Some(expected));
                assert_eq!(rt.state.manager.needs_login(name), name != "lab-ready");
                assert!(rt.state.quick_choices().iter().any(|n| n == name));
                let key = format!("context-toggle-{name}");
                let toggle = elements
                    .iter()
                    .find(|e| e.key.as_ref() == Some(&key))
                    .unwrap();
                assert_eq!(
                    toggle.label.as_deref(),
                    Some("Disable context and close its tab")
                );
                assert!(toggle.rect[0] + toggle.rect[2] <= title.rect[0]);
            }
            assert!(!elements.iter().any(|e| e.text.as_deref() == Some("0ms")));
            assert!(rt.state.manager.pending.is_empty());
            assert!(rt.state.desk.tx.is_none());
        }
    }
}
