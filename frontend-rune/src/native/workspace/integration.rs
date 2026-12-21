use super::*;
use rune::{Env, Runtime};
use std::time::{Duration, Instant};
use tests::{click, input, settle};

#[test]
#[ignore = "run in tests/control_plane.py only"]
fn live() {
    assert_eq!(std::env::var("KANIVET_INTEGRATION").as_deref(), Ok("1"));
    engine::verify_routes();
    println!("Passed session and route checks");
    let (sender, events, worker) = engine::start();
    let mut desk = Desk::default();
    desk.tx = Some(sender.clone());
    let mut rt = Runtime::new(
        Workspace {
            desk,
            ..Default::default()
        },
        view::render,
        (1440., 900.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    let poll = |rt: &mut Runtime<Workspace>, label: &str, log: bool, check: fn(&Desk) -> bool| {
        let start = Instant::now();
        let id = if log {
            rt.state.grid.logs
        } else {
            rt.state.grid.active().unwrap_or(0)
        };
        while !check(rt.state.list(id)) {
            let desk = rt.state.list(id);
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "{label}: backend {} list {} logs {} rows {} detail {:?} events {:?}",
                desk.backend,
                desk.inventory.note,
                desk.tail.status,
                desk.inventory.rows.len(),
                desk.detail.as_ref().and_then(|d| d.as_ref().err()),
                desk.events
            );
            if let Ok(msg) = events.recv_timeout(Duration::from_millis(500)) {
                rt.update(|d, tx| {
                    tx.instant();
                    d.receive(vec![msg])
                });
            }
        }
        settle(rt);
        println!("Passed {label}");
    };
    let wait = |rt: &mut Runtime<Workspace>, label: &str, check: fn(&Desk) -> bool| {
        poll(rt, label, false, check)
    };
    let watch_log = |rt: &mut Runtime<Workspace>, label: &str, check: fn(&Desk) -> bool| {
        poll(rt, label, true, check)
    };
    wait(&mut rt, "discovery", |s| s.ready);
    assert_eq!(rt.state.desk.clusters, ["kanivet-test"]);
    click(&mut rt, "choice-kanivet-test");
    wait(&mut rt, "initial list", |s| {
        s.inventory.live
            && s.inventory.rows.contains_key("shop/checkout-api")
            && s.namespaces.contains(&"shop".to_owned())
    });
    click(&mut rt, "namespace");
    click(&mut rt, "choice-shop");
    wait(&mut rt, "namespaced list", |s| {
        s.inventory.live && s.inventory.rows.len() == 1
    });
    std::fs::write("watching", "ready").unwrap();
    wait(&mut rt, "watch added", |s| {
        s.inventory.rows.contains_key("shop/new-canary")
    });
    click(&mut rt, "res-shop/checkout-api");
    wait(&mut rt, "details + events", |s| {
        s.detail.as_ref().is_some_and(|d| {
            d.as_ref()
                .is_ok_and(|v| v["status"]["podIP"] == "10.0.0.22")
        }) && s
            .events
            .as_ref()
            .is_some_and(|d| d.as_ref().is_ok_and(|v| v[0]["reason"] == "Started"))
    });

    let complete = |rt: &mut Runtime<Workspace>| {
        let start = Instant::now();
        while rt.state.panel.pending.is_some() {
            assert!(
                start.elapsed() < Duration::from_secs(36),
                "pending {:?}",
                rt.state.panel.pending
            );
            if let Ok(msg) = events.recv_timeout(Duration::from_millis(250)) {
                rt.update(|s, _| s.receive(vec![msg]));
            }
        }
        settle(rt);
    };
    let success = |rt: &mut Runtime<Workspace>| {
        complete(rt);
        assert!(
            rt.state.panel.error.is_empty(),
            "{:?}: {}",
            rt.state.panel.page,
            rt.state.panel.error
        )
    };
    let commit = |rt: &mut Runtime<Workspace>| {
        success(rt);
        assert_eq!(rt.state.panel.confirm, Some(actions::Confirm::Apply));
        click(rt, "confirm");
        success(rt);
        assert_eq!(rt.state.panel.page, Page::Closed);
        click(rt, "dismiss");
    };
    let console_wait = |rt: &mut Runtime<Workspace>, needle: &str| {
        let start = Instant::now();
        loop {
            let t = rt.state.panel.console.as_ref().unwrap();
            let content = t.parser.screen().contents();
            if t.ready && content.contains(needle) {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "terminal {} {:?}",
                t.status,
                content.chars().take(225).collect::<String>()
            );
            if let Ok(msg) = events.recv_timeout(Duration::from_millis(100)) {
                rt.update(|s, _| s.receive(vec![msg]));
            }
        }
        settle(rt);
    };
    let type_in = |rt: &mut Runtime<Workspace>, v: &str| {
        click(rt, "terminal-screen");
        rt.key(rune::KeyEvent::from(rune::Key::Text(v.to_string())));
        rt.key(rune::KeyEvent::from(rune::Key::Enter));
        settle(rt);
    };
    click(&mut rt, "terminal");
    console_wait(&mut rt, "");
    let (rows, cols) = rt
        .state
        .panel
        .console
        .as_ref()
        .unwrap()
        .parser
        .screen()
        .size();
    type_in(
        &mut rt,
        "test -z \"$KANIVET_SESSION_SECRET\" && printf '\\033[32mRune-%s\\033[0m\\n' terminal && stty size",
    );
    console_wait(&mut rt, "Rune-terminal");
    console_wait(&mut rt, &format!("{rows} {cols}"));
    click(&mut rt, "panel-close");
    println!("Passed local PTY input, ANSI, session isolation and size");
    click(&mut rt, "ask");
    success(&mut rt);
    assert_eq!(rt.state.panel.name(), "checkout-api");
    assert!(
        inventory::list(&rt.state.panel.data, "agents")
            .iter()
            .any(|a| a["id"] == "codex" && a["version"] == "kanivet-fixture-agent")
    );
    click(&mut rt, "agent-codex");
    input(&mut rt, "question", "Local fixture question");
    click(&mut rt, "send-chat");
    let finish_chat = |rt: &mut Runtime<Workspace>| {
        success(rt);
        let start = Instant::now();
        while rt.state.panel.data["chat"]["running"] == true {
            assert!(start.elapsed() < Duration::from_secs(8));
            std::thread::sleep(Duration::from_millis(100));
            rt.update(|s, _| s.poll_chat());
            success(rt)
        }
    };
    finish_chat(&mut rt);
    let chat = &rt.state.panel.data["chat"];
    assert_eq!(chat["messages"][0]["context"][0]["name"], "checkout-api");
    assert_eq!(chat["noMcp"], true);
    assert_eq!(
        chat["messages"][1]["text"], "Local fixture response",
        "{chat}"
    );
    let id = rt.state.panel.focus.clone();
    click(&mut rt, "panel-close");
    click(&mut rt, "mcp");
    success(&mut rt);
    click(&mut rt, "history-chats");
    click(&mut rt, &format!("history-{id}"));
    success(&mut rt);
    input(&mut rt, "question", "wait-for-cancel");
    click(&mut rt, "send-chat");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["chat"]["running"], true);
    click(&mut rt, "cancel-chat");
    finish_chat(&mut rt);
    assert_eq!(
        rt.state.panel.data["chat"]["messages"][3]["status"],
        "cancelled"
    );
    click(&mut rt, "delete-chat");
    click(&mut rt, "confirm");
    success(&mut rt);
    assert!(inventory::list(&rt.state.panel.data, "chats").is_empty());
    click(&mut rt, "panel-close");
    println!(
        "Passed Ask AI context, reply, history, resume, cancellation and deletion with a local CLI fixture"
    );
    click(&mut rt, "more");
    click(&mut rt, "metrics");
    complete(&mut rt);
    assert!(
        !rt.state.panel.error.is_empty()
            || inventory::list(&rt.state.panel.data, "values").is_empty()
    );
    println!(
        "Passed missing metrics provider handling ({})",
        rt.state.panel.error
    );
    click(&mut rt, "panel-close");
    click(&mut rt, "history");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["subject"]["name"], "checkout-api");
    click(&mut rt, "panel-close");
    println!("Passed resource-specific change history");
    click(&mut rt, "topology");
    success(&mut rt);
    assert!(
        inventory::list(&rt.state.panel.data, "nodes")
            .iter()
            .any(|v| v["name"] == "checkout-api")
    );
    click(&mut rt, "panel-close");
    println!("Passed focused pod topology");
    click(&mut rt, "overview");
    success(&mut rt);
    assert!(rt.state.panel.data["resourceCounts"].is_object());
    click(&mut rt, "panel-close");
    println!("Passed cluster overview");
    click(&mut rt, "logs");
    watch_log(&mut rt, "streamed logs", |s| {
        s.tail.feed.log.line_count() >= 6
    });
    let stream = rt.state.log_desk().tail.id;
    click(&mut rt, "split-v");
    click(&mut rt, "deployments");
    assert_eq!(rt.state.grid.active(), Some(3));
    wait(
        &mut rt,
        "independent deployment watch alongside pod logs",
        |s| s.inventory.live && s.inventory.rows.contains_key("shop/fixture"),
    );
    assert_eq!(rt.state.log_desk().tail.id, stream);
    assert_eq!(rt.state.desk.inventory.rows.len(), 2);
    click(&mut rt, "list-2-close-pane");
    assert_eq!(rt.state.grid.active(), Some(0));
    assert_eq!(rt.state.log_desk().tail.id, stream);
    input(&mut rt, "log-search", "CHECKOUT");
    assert_eq!(
        view::log_rows(&rt.state).hits,
        rt.state.log_desk().tail.feed.log.line_count()
    );
    let first = rt.state.grid.logs;
    click(&mut rt, "res-shop/new-canary");
    click(&mut rt, "logs");
    watch_log(&mut rt, "second pod stream", |s| {
        s.tail.feed.log.line_count() >= 4
    });
    let second = rt.state.grid.logs;
    assert_ne!(first, second);
    assert!(
        rt.state
            .log_desk()
            .tail
            .feed
            .log
            .lines()
            .all(|l| l.text().contains("canary"))
    );
    input(&mut rt, "log-search", "CANARY");
    click(&mut rt, &format!("stream-{first}"));
    assert_eq!(rt.state.log_desk().tail.query.text, "CHECKOUT");
    assert_eq!(rt.state.log_desk().tail.id, stream);
    assert!(
        rt.state
            .log_desk()
            .tail
            .feed
            .log
            .lines()
            .all(|l| l.text().contains("checkout"))
    );
    assert_eq!(rt.state.list(second).tail.query.text, "CANARY");
    click(&mut rt, &format!("close-stream-{second}"));
    assert_eq!(rt.state.grid.streams.len(), 1);
    click(&mut rt, "res-shop/checkout-api");
    println!("Passed independent streams, filter isolation and close");
    click(&mut rt, "pause");
    watch_log(&mut rt, "pause and buffer", |s| s.tail.buffered() > 0);
    click(&mut rt, "pause");
    let uid = rt.state.desk.item().unwrap().uid.clone();
    rt.state.desk.refresh();
    wait(&mut rt, "tab resubscription", |s| {
        s.inventory.live && s.inventory.rows.len() == 2
    });
    // Refreshing a list should leave the existing stream uninterrupted.
    assert_eq!(stream, rt.state.log_desk().tail.id);
    assert_eq!(rt.state.log_desk().tail.query.text, "CHECKOUT");
    assert_eq!(
        view::log_rows(&rt.state).hits,
        rt.state.log_desk().tail.feed.log.line_count()
    );
    assert!(view::log_rows(&rt.state).hits > 0);
    println!("Passed search and stream continuity across list refresh");
    std::fs::write("enable-metrics", "ready").unwrap();
    let start = Instant::now();
    while !std::path::Path::new("metrics-ready").exists() {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(100))
    }
    rt.state.desk.send(engine::Request::Clusters);
    wait(&mut rt, "disconnect", |s| !s.ready);
    wait(&mut rt, "restart and resync", |s| {
        s.ready && s.inventory.live && s.inventory.rows.len() == 2
    });
    watch_log(&mut rt, "resume logs after restart", |s| {
        s.tail.feed.hit_count() > 0
    });
    assert_ne!(stream, rt.state.log_desk().tail.id);
    assert_eq!(rt.state.log_desk().tail.query.text, "CHECKOUT");
    assert!(view::log_rows(&rt.state).hits > 0);
    rt.update(|s, _| s.open_panel(Page::Metrics));
    success(&mut rt);
    assert_eq!(rt.state.panel.name(), "checkout-api");
    assert_eq!(rt.state.panel.data["unit"], "millicores");
    assert_eq!(rt.state.panel.data["values"][0].as_f64(), Some(123.));
    click(&mut rt, "memory");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["values"][0].as_f64(), Some(67108864.));
    click(&mut rt, "5m");
    success(&mut rt);
    assert_eq!(rt.state.panel.range, "5m");
    click(&mut rt, "panel-close");
    println!("Passed live metrics.k8s.io fixture with 123 millicores, 64 MiB and range change");
    // Exercise the on-disk round trip against the disposable cluster only.
    layout::save(&rt.state).unwrap();
    let mut fresh = Workspace::default();
    layout::restore(&mut fresh);
    assert!(fresh.desk.current().cluster.is_empty());
    assert!(
        !fresh
            .previous_session
            .as_ref()
            .unwrap()
            .to_string()
            .contains("CHECKOUT")
    );
    click(&mut rt, "close-0");
    rt.update(|s, _| s.previous_session = fresh.previous_session.take());
    settle(&mut rt);
    click(&mut rt, "restore-session");
    wait(&mut rt, "disk restore and selection revalidation", |s| {
        s.inventory.live && s.item().is_some()
    });
    watch_log(&mut rt, "restored stream reads fresh log lines", |s| {
        s.tail.feed.log.line_count() >= 3
    });
    assert!(rt.state.log_desk().tail.query.text.is_empty());
    assert_eq!(rt.state.log_desk().item().unwrap().uid, uid);
    click(&mut rt, "previous");
    watch_log(&mut rt, "previous container", |s| {
        s.tail.previous && s.tail.feed.log.line_count() == 3
    });
    std::fs::write("replace-selected", "ready").unwrap();
    wait(
        &mut rt,
        "replacement invalidates selection and stream",
        |s| {
            s.inventory.rows.contains_key("shop/checkout-api")
                && s.selected.is_none()
                && s.tail.id == 0
        },
    );
    let start = Instant::now();
    while !rt.state.grid.streams.is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "old log tab survived replacement"
        );
        if let Ok(msg) = events.recv_timeout(Duration::from_millis(250)) {
            rt.update(|s, _| s.receive(vec![msg]));
        }
    }
    assert_ne!(rt.state.desk.inventory.rows["shop/checkout-api"].uid, uid);
    for kind in KINDS.into_iter().skip(1) {
        if kind.1 == "services" {
            click(&mut rt, "networking");
        }
        match kind.1 {
            "configmaps" => click(&mut rt, "config"),
            "persistentvolumeclaims" => click(&mut rt, "storage"),
            _ => {}
        }
        click(&mut rt, kind.1);
        wait(&mut rt, kind.0, |s| {
            s.inventory.live && s.inventory.rows.contains_key("shop/fixture")
        });
        let item = &rt.state.desk.inventory.rows["shop/fixture"];
        assert_eq!(item.cells.len(), resources::schema(kind).len());
        match kind.1 {
            "services" => {
                assert_eq!(item.status, "ClusterIP");
                assert!(!item.node.is_empty());
                assert_eq!(item.cells[3], "80/TCP");
            }
            "replicasets" => assert_eq!(item.cells, ["1", "1", "1"]),
            "jobs" => assert_eq!(item.cells[0], "0/1"),
            "cronjobs" => assert_eq!(&item.cells[..3], ["*/5 * * * *", "True", "0"]),
            "configmaps" => assert!(!item.matches_search("demo-value")),
            "persistentvolumeclaims" => assert_eq!(&item.cells[3..], ["RWO", "standard"]),
            "ingresses" => assert_eq!(&item.cells[..2], ["nginx", "shop.example.invalid"]),
            _ => assert_eq!(item.ready, "1/1", "{item:?}"),
        }
        println!("Passed {} live list", kind.0);
        click(&mut rt, "res-shop/fixture");
        wait(&mut rt, "details", |s| {
            s.detail
                .as_ref()
                .is_some_and(|d| d.as_ref().is_ok_and(|v| v["kind"] == s.current().kind.3))
        });
    }
    let report = |rt: &mut Runtime<Workspace>, name: &str| {
        rt.update(|s, _| s.query = TextEdit::new(name));
        settle(rt);
        click(rt, name);
        success(rt);
        rt.update(|s, _| s.query = TextEdit::default());
        settle(rt)
    };
    report(&mut rt, "Certificates");
    let certs = inventory::list(&rt.state.panel.data["data"], "certificates");
    assert!(
        certs
            .iter()
            .any(|c| c["owner"]["name"] == "test-certificate" && c["notAfter"].is_string())
    );
    click(&mut rt, "report-row-0");
    assert!(!rt.state.panel.second.text.is_empty());
    click(&mut rt, "panel-close");
    println!("Passed certificate inventory, expiry date and drilldown");
    report(&mut rt, "Helm Releases");
    assert_eq!(rt.state.panel.data[0]["name"], "demo");
    click(&mut rt, "report-row-0");
    success(&mut rt);
    assert_eq!(inventory::list(&rt.state.panel.data, "entries").len(), 2);
    click(&mut rt, "report-values");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["replicas"], 2);
    click(&mut rt, "report-manifest");
    success(&mut rt);
    assert!(inventory::val(&rt.state.panel.data, "manifest").contains("ConfigMap"));
    click(&mut rt, "all-releases");
    success(&mut rt);
    click(&mut rt, "panel-close");
    println!("Passed Helm discovery, two revisions, values, manifest and back");
    report(&mut rt, "Changes");
    assert!(rt.state.panel.data["collected"].is_string());
    click(&mut rt, "panel-close");
    report(&mut rt, "Incident Timeline");
    assert!(rt.state.panel.data["matched"].is_number());
    click(&mut rt, "panel-close");
    println!("Passed changes feed and incident timeline queries");
    report(&mut rt, "issues");
    assert!(rt.state.panel.data["summary"].is_object());
    click(&mut rt, "panel-close");
    report(&mut rt, "Audit");
    assert!(rt.state.panel.data["score"].is_number());
    click(&mut rt, "report-checks");
    assert!(!inventory::list(&rt.state.panel.data, "checks").is_empty());
    click(&mut rt, "report-row-0");
    click(&mut rt, "panel-close");
    println!("Passed cluster health, audit checks and drilldown");
    report(&mut rt, "Upgrade readiness");
    assert!(rt.state.panel.data["currentVersion"].is_string());
    if let Some(target) = inventory::list(&rt.state.panel.data, "availableTargets")
        .last()
        .and_then(|v| v.as_str())
        .map(str::to_owned)
    {
        click(&mut rt, &format!("target-{target}"));
        success(&mut rt);
        assert_eq!(rt.state.panel.data["targetVersion"], target);
    }
    click(&mut rt, "panel-close");
    println!("Passed Kubernetes upgrade report");
    click(&mut rt, "Custom Resources");
    success(&mut rt);
    assert!(rt.state.panel.data.as_array().is_some_and(|r| r.len() > 20));
    input(&mut rt, "panel-filter", "PreviewPolicy");
    click(&mut rt, "api-preview.example.org/v1alpha1-policies");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["items"][0]["name"], "preview-rule");
    click(&mut rt, "all-resources");
    success(&mut rt);
    println!("Passed custom resource discovery by group, irregular plural and alpha version");
    input(&mut rt, "panel-filter", "nodes");
    click(&mut rt, "api-core/v1-nodes");
    success(&mut rt);
    assert!(
        inventory::list(&rt.state.panel.data, "items")
            .iter()
            .any(|v| v["name"] == "local-node" && v.get("annotations").is_none())
    );
    click(&mut rt, "object-0");
    assert!(!rt.state.panel.focus.is_empty());
    click(&mut rt, "all-resources");
    success(&mut rt);
    input(&mut rt, "panel-filter", "pods");
    click(&mut rt, "api-core/v1-pods");
    success(&mut rt);
    input(&mut rt, "namespace-scope", "ports");
    click(&mut rt, "apply-namespace");
    success(&mut rt);
    let found = inventory::list(&rt.state.panel.data, "items");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["name"], "echo");
    click(&mut rt, "panel-close");
    println!(
        "Passed API discovery, cluster-scoped Nodes, Pod namespace filter and metadata inspection"
    );
    click(&mut rt, "Events");
    success(&mut rt);
    assert!(
        inventory::list(&rt.state.panel.data, "events")
            .iter()
            .any(|v| v["reason"] == "Started")
    );
    click(&mut rt, "panel-close");
    println!("Passed cluster events");
    click(&mut rt, "Topology");
    success(&mut rt);
    click(&mut rt, "namespace-ports");
    success(&mut rt);
    assert!(!inventory::list(&rt.state.panel.data, "edges").is_empty());
    click(&mut rt, "zoom-in");
    assert!(rt.state.panel.zoom > 1.);
    click(&mut rt, "node-0");
    assert!(!rt.state.panel.focus.is_empty());
    click(&mut rt, "panel-close");
    println!("Passed namespace topology with a Service to Pod relationship");
    click(&mut rt, "configmaps");
    wait(&mut rt, "configmaps", |s| {
        s.inventory.live && s.inventory.rows.contains_key("shop/fixture")
    });
    click(&mut rt, "res-shop/fixture");
    click(&mut rt, "edit");
    success(&mut rt);
    assert!(rt.state.panel.doc.text.contains("demo-value"));
    let original = rt.state.panel.doc.text.clone();
    let set_doc = |rt: &mut Runtime<Workspace>, v: String| {
        rt.update(move |s, _| s.panel.doc = TextEdit::new(&v));
        settle(rt)
    };
    set_doc(&mut rt, format!("{original}\nkind: Deployment\n"));
    click(&mut rt, "yaml-save");
    complete(&mut rt);
    assert!(!rt.state.panel.error.is_empty());
    assert!(rt.state.panel.confirm.is_none());
    set_doc(&mut rt, original.replace("name: fixture", "name: other"));
    click(&mut rt, "yaml-save");
    complete(&mut rt);
    assert!(rt.state.panel.error.contains("original"));
    set_doc(&mut rt, original.replace("demo-value", "updated-value"));
    click(&mut rt, "yaml-save");
    success(&mut rt);
    click(&mut rt, "cancel-confirm");
    assert!(rt.state.panel.dirty());
    click(&mut rt, "yaml-save");
    commit(&mut rt);
    wait(&mut rt, "confirmed ConfigMap edit", |s| {
        s.detail.as_ref().is_some_and(|v| {
            v.as_ref()
                .is_ok_and(|v| v["data"]["app.conf"] == "updated-value")
        })
    });
    println!("Passed strict YAML, identity checks and cancel");
    click(&mut rt, "edit");
    success(&mut rt);
    let stale = rt
        .state
        .panel
        .doc
        .text
        .replace("updated-value", "stale-write");
    set_doc(&mut rt, stale);
    click(&mut rt, "yaml-save");
    success(&mut rt);
    std::fs::write("change-cm", "go").unwrap();
    let t = Instant::now();
    while !std::path::Path::new("changed-cm").exists() {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(25));
    }
    click(&mut rt, "confirm");
    complete(&mut rt);
    assert!(
        rt.state.panel.error.contains("changed"),
        "{}",
        rt.state.panel.error
    );
    assert!(rt.state.panel.dirty());
    click(&mut rt, "panel-refresh");
    click(&mut rt, "confirm");
    success(&mut rt);
    assert!(rt.state.panel.doc.text.contains("concurrent-write"));
    click(&mut rt, "panel-close");
    println!("Passed stale apply rejection and confirmed reload");
    if !rt.state.controls_open {
        click(&mut rt, "toggle-controls")
    }
    click(&mut rt, "create-resource");
    set_doc(&mut rt,"apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: from-rune\n  namespace: shop\ndata:\n  key: value\n".into());
    click(&mut rt, "yaml-save");
    commit(&mut rt);
    wait(&mut rt, "created ConfigMap watch", |s| {
        s.inventory.rows.contains_key("shop/from-rune")
    });
    click(&mut rt, "res-shop/from-rune");
    click(&mut rt, "more");
    click(&mut rt, "delete");
    click(&mut rt, "review-action");
    commit(&mut rt);
    wait(&mut rt, "deleted ConfigMap watch", |s| {
        !s.inventory.rows.contains_key("shop/from-rune")
    });
    click(&mut rt, "deployments");
    wait(&mut rt, "workload watch", |s| {
        s.inventory.live && s.inventory.rows.contains_key("shop/fixture")
    });
    click(&mut rt, "res-shop/fixture");
    click(&mut rt, "more");
    click(&mut rt, "scale");
    rt.update(|s, _| s.panel.first = TextEdit::new("2"));
    settle(&mut rt);
    click(&mut rt, "review-action");
    commit(&mut rt);
    wait(&mut rt, "scaled Deployment", |s| {
        s.inventory.rows["shop/fixture"].ready == "1/2"
    });
    click(&mut rt, "more");
    click(&mut rt, "restart");
    click(&mut rt, "review-action");
    commit(&mut rt);
    wait(&mut rt, "Deployment restart", |s| {
        s.detail.as_ref().is_some_and(|v|v.as_ref().is_ok_and(|v|v["spec"]["template"]["metadata"]["annotations"]["kubectl.kubernetes.io/restartedAt"].is_string()))
    });
    click(&mut rt, "namespace");
    click(&mut rt, "choice-ports");
    let echo = |rt: &Runtime<Workspace>| {
        use std::io::{Read, Write};
        for entry in inventory::list(&rt.state.panel.data, "portForwards") {
            if entry["active"] != true {
                continue;
            }
            let port = inventory::num(entry, "localPort") as u16;
            let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            socket.write_all(b"from-rune").unwrap();
            let mut data = [0u8; 9];
            socket.read_exact(&mut data).unwrap();
            assert_eq!(data, *b"from-rune");
            assert_eq!(entry["remotePort"], 8080);
        }
    };
    for (kind, remote, count) in [("pods", "8080", 1), ("services", "80", 2)] {
        click(&mut rt, kind);
        wait(&mut rt, "echo target", |s| {
            s.inventory.live && s.inventory.rows.contains_key("ports/echo")
        });
        click(&mut rt, "res-ports/echo");
        if kind == "pods" {
            click(&mut rt, "shell");
            console_wait(&mut rt, "echo-fixture ready");
            type_in(&mut rt, "rune-pod-echo");
            console_wait(&mut rt, "rune-pod-echo");
            click(&mut rt, "panel-close");
            println!("Passed pod exec transport and native input against a simulated kubelet");
        }
        click(&mut rt, "more");
        click(&mut rt, "open-forward");
        rt.update(|s, _| s.panel.first = TextEdit::new(remote));
        settle(&mut rt);
        click(&mut rt, "start-forward");
        success(&mut rt);
        assert_eq!(rt.state.panel.live_forwards().len(), count);
        echo(&rt);
        println!("Passed {kind} loopback forwarding with byte round trip");
        if count == 1 {
            click(&mut rt, "panel-close")
        }
    }
    click(&mut rt, "switch-forward-0");
    success(&mut rt);
    assert_eq!(rt.state.panel.live_forwards().len(), 1);
    click(&mut rt, "switch-forward-0");
    success(&mut rt);
    assert_eq!(rt.state.panel.live_forwards().len(), 2);
    echo(&rt);
    click(&mut rt, "stop-all");
    click(&mut rt, "cancel-confirm");
    assert_eq!(rt.state.panel.live_forwards().len(), 2);
    click(&mut rt, "stop-all");
    click(&mut rt, "confirm");
    success(&mut rt);
    assert!(rt.state.panel.live_forwards().is_empty());
    click(&mut rt, "remove-forward-0");
    success(&mut rt);
    assert_eq!(
        inventory::list(&rt.state.panel.data, "portForwards").len(),
        1
    );
    println!("Passed forward stop, restart, cancel, stop all and removal");
    sender.send(engine::Request::Quit).unwrap();
    drop(events);
    worker.join().unwrap();
}
