// Session restore waits for discovery of available cluster contexts.
use super::Workspace;
use serde_json::{Value, json};
use std::path::PathBuf;
fn file() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(PathBuf::from(home).join(".kanivet-workspace-actions").join(
        if std::env::args().any(|a| a == "--picker") {
            "picker-layout-v4.json"
        } else {
            "layout-v1.json"
        },
    ))
}
fn apply(s: &mut Workspace, v: &Value) {
    s.star.dismissed = v["starProjectPromptDismissed"].as_bool().unwrap_or(false);
    s.tour.seen = super::inventory::list(v, "seenTours")
        .iter()
        .any(|id| id == super::feature_tour::ID);
    s.bindings.restore(&v["shortcuts"]);
    s.permissions_open = v["permissionsOpen"].as_bool().unwrap_or(false);
    s.hidden_metrics = super::inventory::list(v, "hiddenMetrics")
        .iter()
        .take(256)
        .filter_map(Value::as_str)
        .filter(|x| x.len() <= 1024)
        .map(str::to_owned)
        .collect();
    let dimension = |n: &Value| {
        n.as_f64()
            .filter(|x| (40.0..=8192.).contains(x))
            .map(|x| x as f32)
    };
    s.labels = v["labels"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, v)| {
            let text = v.as_str()?;
            super::ENVIRONMENTS[1..]
                .contains(&text)
                .then(|| (name.clone(), text.to_owned()))
        })
        .collect();
    s.manager.restore_results(&v["discovery"]);
    let names = |key: &str| {
        v[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| id.len() <= 64)
            .take(64)
            .map(str::to_owned)
            .collect()
    };
    s.closed_sections = names("closedSections");
    s.show_undetected = v["showUndetected"].as_bool().unwrap_or(false);
    s.sidebar_pins = names("sidebarPins");
    s.sidebar = dimension(&v["sidebar"]);
    s.inspector = dimension(&v["inspector"]);
    s.dock = dimension(&v["dock"]);
    s.wrap = v["wrap"].as_bool().unwrap_or(false);
    s.timestamps = v["timestamps"].as_bool().unwrap_or(false);
    s.dark = v["dark"].as_bool();
    s.controls_open = v["controls"].as_bool().unwrap_or(false);
    s.previous_session = v
        .get("session")
        .filter(|session| session["version"] == 1)
        .cloned();
    for (i, c) in s.resize.iter_mut().enumerate() {
        *c = dimension(&v["columns"][i]).unwrap_or_default()
    }
}
fn snapshot(s: &Workspace) -> Value {
    json!({"starProjectPromptDismissed":s.star.dismissed,"seenTours":if s.tour.seen {vec![super::feature_tour::ID]} else {vec![]},"shortcuts":s.bindings.custom,"permissionsOpen":s.permissions_open,"hiddenMetrics":s.hidden_metrics,"closedSections":s.closed_sections,"showUndetected":s.show_undetected,"sidebarPins":s.sidebar_pins,"discovery":s.manager.cache,"labels":s.labels,"controls":s.controls_open,"session":super::session::snapshot(s),"sidebar":s.sidebar,"inspector":s.inspector,"dock":s.dock,"wrap":s.wrap,"timestamps":s.timestamps,"dark":s.dark,"columns":s.resize})
}
pub fn restore(s: &mut Workspace) {
    // Seed the new picker profile from the older preview exactly once.
    // Writes always go to the new path, even if both previews are open.
    if let Some(path) = file().map(|path| {
        if path.ends_with("picker-layout-v4.json") && !path.exists() {
            [3, 2, 1]
                .into_iter()
                .map(|version| path.with_file_name(format!("picker-layout-v{version}.json")))
                .find(|file| file.exists())
                .unwrap_or(path)
        } else {
            path
        }
    }) && std::fs::metadata(&path).is_ok_and(|m| m.len() <= 4 * 1024 * 1024)
        && let Ok(bytes) = std::fs::read(path)
        && let Ok(value) = serde_json::from_slice(&bytes)
    {
        apply(s, &value)
    }
}
pub fn checkpoint(s: &Workspace) -> Option<String> {
    if s.demo || !s.desk.ready {
        None
    } else {
        Some(snapshot(s).to_string())
    }
}
pub fn save(s: &Workspace) -> std::io::Result<()> {
    if s.demo {
        return Ok(());
    }
    write(&snapshot(s).to_string(), true)
}
pub fn write(bytes: &str, final_save: bool) -> std::io::Result<()> {
    // A worker checkpoint may race with quit. The quit snapshot wins.
    static FINISHED: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
    let mut finished = FINISHED.lock().unwrap_or_else(|e| e.into_inner());
    if *finished && !final_save {
        return Ok(());
    }
    if bytes.len() > 4 * 1024 * 1024 {
        return Err(std::io::Error::other("Workspace exceeds 4 MiB"));
    }
    let Some(path) = file() else { return Ok(()) };
    std::fs::create_dir_all(path.parent().unwrap())?;
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = path.with_extension(format!("{}-{suffix}.tmp", std::process::id()));
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(&temporary)?;
    out.write_all(bytes.as_bytes())?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(temporary, path)?;
    if final_save {
        *finished = true;
    }
    Ok(())
}
#[test]
fn preferences_do_not_reconnect_or_save_log_queries() {
    let mut s = Workspace::default();
    super::fixture::open(&mut s, "logs", true);
    s.wrap = true;
    s.labels.insert("demo-west".into(), "Development".into());
    s.timestamps = true;
    s.sidebar = Some(305.);
    s.inspector = Some(422.);
    s.dock = Some(278.);
    s.resize[1] = 212.;
    s.desk.tail.query = rune::TextEdit::new("private");
    let stored = snapshot(&s);
    assert!(!stored.to_string().contains("private"));
    let mut fresh = Workspace::default();
    apply(&mut fresh, &stored);
    assert_eq!(snapshot(&fresh), stored);
    assert!(fresh.desk.current().cluster.is_empty());
    apply(
        &mut fresh,
        &json!({"sidebar":-4,"inspector":"NaN","columns":[1e90]}),
    );
    assert!(fresh.sidebar.is_none() && fresh.inspector.is_none() && fresh.resize[0] == 0.);
}

#[test]
fn discovery_reopens_without_credentials_actions_or_authentication() {
    let mut s = Workspace::default();
    s.manager.results = vec![
        json!({"provider":"aws","id":"cid","name":"sample","profile":"dev","availableRoles":["role-1"],"hasAccess":true,"accessChecked":true,"secret":"omit","endpoint":"omit","accessError":"omit","tags":{"id":"omit"}}),
    ];
    s.manager.auth = json!({"aws":{"token":"omit"}});
    s.manager.job = Some((true, json!({"code":"omit"})));
    s.manager.cache_results(123);
    let data = snapshot(&s);
    assert!(!data.to_string().contains("omit"));
    let mut other = Workspace::default();
    apply(&mut other, &data);
    assert_eq!(other.manager.results[0]["id"], "cid");
    assert_eq!(other.manager.results[0]["availableRoles"][0], "role-1");
    assert_eq!(other.manager.discovered_at, Some(123));
    assert!(
        !other.manager.busy() && !other.manager.discovering() && other.manager.importing.is_none()
    );
}

#[test]
fn restores_sidebar_folds_and_pins_without_mixing_them_with_tab_pins() {
    let mut s = Workspace::default();
    s.closed_sections.insert("resources".into());
    s.sidebar_pins.insert("workloads".into());
    let mut fresh = Workspace::default();
    apply(&mut fresh, &snapshot(&s));
    assert_eq!(fresh.closed_sections, s.closed_sections);
    assert_eq!(fresh.sidebar_pins, s.sidebar_pins);
    assert!(fresh.grid.pinned.is_empty());
    apply(&mut fresh, &Value::Null);
    assert!(fresh.closed_sections.is_empty() && fresh.sidebar_pins.is_empty());
}

#[test]
fn shortcut_preferences_round_trip_in_memory() {
    use super::bindings::{ALL, Confirmation};
    use rune::{Key, KeyEvent};
    let mut s = Workspace::default();
    let b = ALL.iter().find(|b| b.id == "app.search").unwrap();
    s.bindings.begin(b);
    assert!(s.bindings.capture(&KeyEvent::from(Key::Command('t'))));
    s.bindings.save();
    assert!(s.bindings.confirm == Some(Confirmation::Conflict));
    assert!(s.bindings.custom.is_empty());
    assert!(s.bindings.capture(&KeyEvent::from(Key::Escape)));
    assert!(s.bindings.capture(&KeyEvent::from(Key::Command('g'))));
    s.bindings.save();
    assert_eq!(s.bindings.keys(b), "cmd+g");
    let mut config = snapshot(&s);
    config["shortcuts"]["unknown"] = json!("ctrl+m");
    config["shortcuts"]["app.close"] = json!("untrusted chord");
    let mut loaded = Workspace::default();
    super::fixture::open(&mut loaded, "pods", true);
    apply(&mut loaded, &config);
    assert_eq!(loaded.bindings.custom, s.bindings.custom);
    assert!(!loaded.key(&KeyEvent::from(Key::Command('k'))));
    assert!(loaded.commands.is_none());
    assert!(loaded.key(&KeyEvent::from(Key::Command('g'))));
    assert!(loaded.commands.is_some());
    loaded.bindings.confirm = Some(Confirmation::Reset);
    loaded.bindings.accept();
    assert!(loaded.bindings.custom.is_empty());
    assert_eq!(loaded.bindings.keys(b), "meta+k");
}

#[cfg(test)]
#[path = "restore_review.rs"]
mod restore_review;

#[test]
fn remembered_star_dismissal_is_profile_only() {
    let mut s = Workspace::default();
    s.star.dismissed = true;
    s.star.open = true;
    let stored = snapshot(&s);
    let mut next = Workspace::default();
    apply(&mut next, &stored);
    assert!(next.star.dismissed && !next.star.open);
    apply(&mut next, &json!({"starProjectPromptDismissed":"true"}));
    assert!(!next.star.dismissed);
}
