//! Server-side feed query and the matching in-memory fixture. Polling is
//! measured from completion so slow reads cannot starve the next refresh.
use super::*;
use std::time::{Duration, Instant};

pub const WINDOWS: [(&str, i64); 5] = [
    ("1h", 3600),
    ("6h", 6 * 3600),
    ("24h", 86400),
    ("7d", 7 * 86400),
    ("14d", 14 * 86400),
];
const CATEGORIES: [&str; 8] = [
    "rollout",
    "image",
    "env",
    "config",
    "resources",
    "restart",
    "sync",
    "created",
];
const SOURCES: [&str; 5] = ["replicaset", "controllerrevision", "helm", "argocd", "flux"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedFilter {
    Namespace,
    Kind,
    Category,
    Source,
}
use FeedFilter::{Category, Kind as FilterKind, Namespace, Source};

pub struct Feed {
    pub range: usize,
    pub namespace: String,
    pub kind: String,
    pub category: String,
    pub source: String,
    pub frozen: Option<i64>,
    pub menu: Option<FeedFilter>,
    pub(super) completed: Option<Instant>,
}

impl Default for Feed {
    fn default() -> Self {
        Self {
            range: 2,
            namespace: String::new(),
            kind: String::new(),
            category: String::new(),
            source: String::new(),
            frozen: None,
            menu: None,
            completed: None,
        }
    }
}

impl FeedFilter {
    pub fn key(self) -> &'static str {
        match self {
            Namespace => "namespace",
            FilterKind => "kind",
            Category => "category",
            Source => "source",
        }
    }
    pub fn label(self, value: &str) -> &str {
        match (self, value) {
            (Namespace, "") => "All namespaces",
            (FilterKind, "") => "All kinds",
            (Category, "") => "All change types",
            (Source, "") => "All sources",
            (Category, "rollout") => "Rollout",
            (Category, "image") => "Image",
            (Category, "env") => "Env",
            (Category, "config") => "Config",
            (Category, "resources") => "Resources",
            (Category, "restart") => "Restart",
            (Category, "sync") => "Sync",
            (Category, "created") => "Created",
            (Source, _) => source(value),
            _ => value,
        }
    }
    pub fn value(self, f: &Feed) -> &str {
        match self {
            Namespace => &f.namespace,
            FilterKind => &f.kind,
            Category => &f.category,
            Source => &f.source,
        }
    }
    pub fn set(self, f: &mut Feed, value: String) {
        match self {
            Namespace => f.namespace = value,
            FilterKind => f.kind = value,
            Category => f.category = value,
            Source => f.source = value,
        }
    }
    pub fn options(self, s: &Workspace) -> Vec<&str> {
        let p = &s.panel;
        let active = self.value(&p.changes.feed);
        let mut options = vec![""];
        match self {
            Namespace | FilterKind => {
                let mut known = BTreeSet::from([active]);
                if self == Namespace {
                    known.extend(s.desk.namespaces.iter().map(String::as_str));
                    known.extend(
                        list(&p.data, "entries")
                            .iter()
                            .map(|e| val(&e["subject"], "namespace")),
                    );
                } else {
                    known.extend(list(&p.data, "kinds").iter().filter_map(Value::as_str));
                }
                options.extend(known.into_iter().filter(|v| !v.is_empty()));
            }
            Category => options.extend(CATEGORIES),
            Source => options.extend(SOURCES),
        }
        options
    }
}

impl Feed {
    pub(super) fn due(&self, now: Instant) -> bool {
        self.frozen.is_none()
            && self
                .completed
                .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_secs(60))
    }
    fn since(&self, now: i64) -> i64 {
        self.frozen
            .unwrap_or(now)
            .saturating_sub(WINDOWS[self.range].1)
    }
    pub(super) fn path(&self, cluster: &str, now: i64) -> String {
        let mut path = format!(
            "changes/feed?cluster={}&since={}&limit=1000",
            enc(cluster),
            enc(&health_state::stamp(self.since(now)))
        );
        if let Some(end) = self.frozen {
            path.push_str(&format!("&until={}", enc(&health_state::stamp(end))));
        }
        for (key, value) in [
            ("namespaces", &self.namespace),
            ("kinds", &self.kind),
            ("categories", &self.category),
            ("sources", &self.source),
        ] {
            if !value.is_empty() {
                path.push_str(&format!("&{key}={}", enc(value)));
            }
        }
        path
    }

    pub(super) fn demo(&self, cluster: &str, now: i64) -> Value {
        let subject = json!({"cluster":cluster,"group":"apps","version":"v1","kind":"Deployment","namespace":"shop","name":"checkout-api"});
        let mut kinds = BTreeSet::new();
        let mut entries = vec![];
        for (age, row) in [
            (
                1800,
                json!({"id":"rs-2","subject":subject,"source":"replicaset","revision":"2","current":true,"title":"Revision 2","summary":"Updated checkout image","actor":"controller","categories":["rollout","image"],"fields":["spec.template.spec.containers"],"origin":{"cluster":cluster,"group":"apps","version":"v1","kind":"ReplicaSet","namespace":"shop","name":"checkout-api-756bc8fc45"}}),
            ),
            (
                4 * 3600,
                json!({"id":"helm-1","subject":{"cluster":cluster,"kind":"HelmRelease","namespace":"platform","name":"gateway"},"title":"Gateway release","source":"helm","revision":"1","categories":["created"]}),
            ),
            (
                2 * 86400,
                json!({"id":"rs-1","subject":subject,"source":"replicaset","revision":"1","title":"Revision 1","categories":["rollout","created"]}),
            ),
        ] {
            let at = now - age;
            if at < self.since(now) || self.frozen.is_some_and(|until| at > until) {
                continue;
            }
            kinds.insert(val(&row["subject"], "kind").to_owned());
            if (!self.namespace.is_empty() && row["subject"]["namespace"] != self.namespace)
                || (!self.kind.is_empty() && row["subject"]["kind"] != self.kind)
                || (!self.source.is_empty() && row["source"] != self.source)
                || (!self.category.is_empty()
                    && !list(&row, "categories").iter().any(|c| c == &self.category))
            {
                continue;
            }
            let mut row = row;
            row["time"] = json!(health_state::stamp(at));
            entries.push(row);
        }
        json!({"cluster":cluster,"collected":health_state::stamp(now),"kinds":kinds,"entries":entries})
    }
}

pub(super) fn validate(data: Value, cluster: &str) -> Response {
    if data["cluster"] != cluster
        || !data["entries"].is_array()
        || list(&data, "entries")
            .iter()
            .any(|e| e["subject"]["cluster"] != cluster || e["subject"]["kind"] == "Secret")
    {
        return Err("The returned changes do not match this cluster's feed.".into());
    }
    Ok(data)
}

impl Workspace {
    pub fn filter_changes(&mut self, update: impl FnOnce(&mut Feed)) {
        let f = &mut self.panel;
        if f.page != Changes
            || !f.target.is_null()
            || f.cluster != self.desk.current().cluster
            || f.pending.is_some_and(|(_, stage)| stage != Stage::Read)
        {
            return;
        }
        // Invalidate only the superseded GET. panel_response checks each token.
        f.pending = None;
        f.data = Value::Null;
        f.changes.extra = 0;
        f.changes.feed.menu = None;
        update(&mut f.changes.feed);
        self.load_changes()
    }
    pub fn freeze_changes(&mut self) {
        let now = crate::fixture::clock(self);
        self.filter_changes(|feed| feed.frozen = feed.frozen.is_none().then_some(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feed_paths_bound_all_filters_and_wait_for_completion() {
        let now = 1767312000;
        let mut f = Feed::default();
        for (index, (_, seconds)) in WINDOWS.iter().enumerate() {
            f.range = index;
            assert_eq!(
                f.path("lab&west", now),
                format!(
                    "changes/feed?cluster=lab%26west&since={}&limit=1000",
                    enc(&health_state::stamp(now - seconds))
                )
            );
        }
        f.frozen = Some(now);
        f.namespace = "shop&until=0".into();
        f.kind = "Deployment".into();
        f.source = "replicaset".into();
        f.category = "image".into();
        let path = f.path("lab", now + 86400);
        assert!(path.contains(&format!("&until={}", enc(&health_state::stamp(now)))));
        assert!(path.ends_with(
            "&namespaces=shop%26until%3D0&kinds=Deployment&categories=image&sources=replicaset"
        ));
        assert_eq!(path, f.path("lab", now + 5));
        let tick = Instant::now();
        f.completed = Some(tick);
        assert!(!f.due(tick + Duration::from_secs(90)));
        f.frozen = None;
        assert!(!f.due(tick + Duration::from_secs(59)));
        assert!(f.due(tick + Duration::from_secs(60)));
        f.completed = None;
        assert!(!f.due(tick + Duration::from_secs(120)));
    }
}
