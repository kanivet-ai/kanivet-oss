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
    let picker_done = |rt: &mut Runtime<Workspace>| {
        let start = Instant::now();
        while !rt.state.manager.pending.is_empty() {
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "picker {:?}",
                rt.state.manager.pending
            );
            if let Ok(msg) = events.recv_timeout(Duration::from_millis(100)) {
                rt.update(|s, _| s.receive(vec![msg]));
            }
        }
        settle(rt);
        assert!(
            rt.state.manager.error.is_empty(),
            "{}",
            rt.state.manager.error
        );
    };
    click(&mut rt, "picker-tab-1");
    picker_done(&mut rt);
    for title in ["Engineering", "Canary"] {
        click(&mut rt, "new-group");
        input(&mut rt, "group-name", title);
        click(&mut rt, "save-group");
        picker_done(&mut rt);
    }
    let id = rt
        .state
        .manager
        .groups
        .iter()
        .find(|r| r["name"] == "Canary")
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let pos = rt
        .state
        .manager
        .groups
        .iter()
        .position(|g| g["id"] == id)
        .unwrap()
        - 1;
    click(&mut rt, &format!("up-{id}"));
    picker_done(&mut rt);
    assert_eq!(rt.state.manager.groups[pos]["id"], id);
    click(&mut rt, &format!("rename-{id}"));
    rt.update(|s, _| s.manager.name = TextEdit::new("Staging"));
    click(&mut rt, "save-group");
    picker_done(&mut rt);
    assert_eq!(rt.state.manager.groups[pos]["name"], "Staging");
    click(&mut rt, "assign-kanivet-test");
    click(&mut rt, &format!("move-to-{id}"));
    picker_done(&mut rt);
    assert_eq!(rt.state.manager.group("kanivet-test"), id);
    click(&mut rt, "alias-kanivet-test");
    rt.key(rune::KeyEvent::from(rune::Key::Text("Kube lab".into())));
    settle(&mut rt);
    click(&mut rt, "save-alias");
    picker_done(&mut rt);
    assert_eq!(rt.state.manager.caption("kanivet-test"), "Kube lab");
    click(&mut rt, "unassign-kanivet-test");
    picker_done(&mut rt);
    assert_eq!(rt.state.manager.group("kanivet-test"), 0);
    click(&mut rt, &format!("delete-{id}"));
    click(&mut rt, "confirm-delete-group");
    picker_done(&mut rt);
    assert!(!rt.state.manager.groups.iter().any(|r| r["id"] == id));
    click(&mut rt, "picker-tab-0");
    input(&mut rt, "picker-search", "kube lab");
    assert_eq!(rt.state.options(), ["kanivet-test"]);
    println!(
        "Passed group creation, ordering, rename, assign, alias, unassign, delete and Quick Find by alias"
    );
    click(&mut rt, "choice-kanivet-test");
    wait(&mut rt, "initial list", |s| {
        s.inventory.live
            && s.inventory.rows.contains_key("shop/checkout-api")
            && s.namespaces.contains(&"shop".to_owned())
    });
    let total = rt.state.desk.inventory.rows.len() as u64;
    let started = Instant::now();
    loop {
        if ["deployments", "statefulsets", "daemonsets"]
            .into_iter()
            .all(|n| rt.state.count("apps", n) == Some(1))
            && ["jobs", "cronjobs"]
                .into_iter()
                .all(|n| rt.state.count("batch", n) == Some(1))
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(14),
            "missing inactive workload counts"
        );
        let batch = events
            .recv_timeout(Duration::from_millis(250))
            .into_iter()
            .collect();
        rt.update(|s, _| s.receive(batch));
    }
    settle(&mut rt);
    for kind in [
        "pods",
        "deployments",
        "statefulsets",
        "daemonsets",
        "jobs",
        "cronjobs",
    ] {
        assert!(
            rt.find(&format!("sidebar-count-{kind}")).is_some(),
            "missing {kind} badge"
        );
    }
    println!("Passed all six live sidebar counts before opening any inactive row");
    click(&mut rt, "namespace");
    click(&mut rt, "choice-shop");
    wait(&mut rt, "namespaced list", |s| {
        s.inventory.live && s.inventory.rows.len() == 1
    });
    assert_eq!(rt.state.count("", "pods"), Some(total));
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
        while rt.state.panel.pending.is_some()
            || rt.state.grid.inspection.pending.is_some()
            || rt.state.grid.inspection.matrix_pending.is_some()
        {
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
    let pod_uid = rt.state.inspected().selected_uid.clone();
    for (key, kind, name) in [
        ("inspect-namespace", "Namespace", "shop"),
        ("inspect-node", "Node", "local-node"),
    ] {
        click(&mut rt, key);
        complete(&mut rt);
        let data = rt
            .state
            .grid
            .inspection
            .data
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        assert_eq!(data["kind"], kind);
        assert_eq!(data["metadata"]["name"], name);
        assert!(
            data["metadata"]["uid"]
                .as_str()
                .is_some_and(|x| !x.is_empty())
        );
        assert_eq!(rt.state.inspected().selected_uid, pod_uid);
        click(&mut rt, "close-detail");
        assert!(rt.state.grid.inspection.active.is_none());
    }
    click(&mut rt, "inspect-group-permissions");
    complete(&mut rt);
    let matrix = rt
        .state
        .grid
        .inspection
        .matrix
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(matrix["subject"]["kind"], "ServiceAccount");
    assert_eq!(matrix["subject"]["name"], "default");
    assert_eq!(matrix["subject"]["namespace"], "shop");
    click(&mut rt, "inspect-group-permissions");
    eprintln!("Passed linked namespace, node, selection preservation and scoped RBAC");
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
    assert!(std::path::Path::new("fake-agents/hc").is_file());
    click(&mut rt, "spaces");
    success(&mut rt);
    input(&mut rt, "space-name", "Persistent fixture");
    click(&mut rt, "new-space");
    success(&mut rt);
    assert_eq!(
        rt.state.panel.data["terminals"][0]["space"],
        "Persistent fixture"
    );
    assert_eq!(rt.state.panel.data["terminals"][0]["cwd"], "/fixture");
    assert_eq!(rt.state.panel.data["terminals"][0]["title"], "zsh");
    for _ in 0..2 {
        click(&mut rt, "attach-t1");
        console_wait(&mut rt, "Space ready");
        type_in(&mut rt, "fixture-input");
        console_wait(&mut rt, "Echo fixture-input");
        click(&mut rt, "panel-close");
        click(&mut rt, "spaces");
        success(&mut rt);
    }
    click(&mut rt, "space-pin-t1");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["terminals"][0]["pinned"], true);
    click(&mut rt, "space-keep-t1");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["terminals"][0]["keep"], false);
    click(&mut rt, "space-rename-t1");
    rt.update(|s, _| s.panel.space.title = TextEdit::default());
    input(&mut rt, "space-title", "My session");
    click(&mut rt, "space-save-title");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["terminals"][0]["title"], "My session");
    click(&mut rt, "space-add-t1");
    assert_eq!(rt.state.panel.doc.text, "/fixture");
    click(&mut rt, "space-agents");
    success(&mut rt);
    assert!(rt.find("space-agent-claude").is_none());
    click(&mut rt, "space-agent-codex");
    click(&mut rt, "space-recovery");
    click(&mut rt, "new-space");
    success(&mut rt);
    let rows = inventory::list(&rt.state.panel.data, "terminals");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["spaceId"], rows[1]["spaceId"]);
    assert_eq!(rows[1]["program"], "codex");
    assert_eq!(rows[1]["keep"], false);
    assert_eq!(rows[1]["pinned"], false);
    input(&mut rt, "panel-filter", "WORKING");
    assert!(rt.find("attach-t1").is_none() && rt.find("attach-t2").is_some());
    click(&mut rt, "space-agents");
    success(&mut rt);
    assert!(rt.find("space-agent-cursor").is_some());
    assert!(rt.find("space-agent-claude").is_none());
    click(&mut rt, "space-shell");
    input(&mut rt, "space-name", "Remote fixture");
    input(&mut rt, "space-cwd", "/local-only");
    click(&mut rt, "space-machine");
    click(&mut rt, "space-host-fixture-remote");
    assert!(rt.state.panel.doc.text.is_empty());
    assert!(rt.state.panel.space.programs.is_null());
    click(&mut rt, "new-space");
    success(&mut rt);
    assert_eq!(
        rt.state.panel.data["terminals"][2]["machine"],
        "fixture-remote"
    );
    assert_eq!(rt.state.panel.data["terminals"][2]["cwd"], "/remote");
    click(&mut rt, "panel-close");
    println!(
        "Passed Spaces local and remote home, PATH and fallback, grouped agent tab, rename, recovery, pin, filter, framed attach, early data, resize, credit, input, detach and reattach with a local peer"
    );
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
    rt.update(|s, _| s.open_panel(Page::Chat));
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
    rt.update(|_, tx| tx.scroll_into_view("inspect-metrics"));
    settle(&mut rt);
    click(&mut rt, "inspect-metrics");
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
    let start = Instant::now();
    while rt.state.grid.inspection.reads.history.pending.is_some() {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "inspector history"
        );
        if let Ok(msg) = events.recv_timeout(Duration::from_millis(100)) {
            rt.update(|s, _| s.receive(vec![msg]));
        }
    }
    settle(&mut rt);
    let history = &rt.state.grid.inspection.reads.history;
    assert!(history.error.is_empty(), "{}", history.error);
    assert_eq!(history.data["subject"]["name"], "checkout-api");
    click(&mut rt, "overview-mode");
    println!("Passed resource-specific change history");
    click(&mut rt, "topology");
    success(&mut rt);
    assert!(
        inventory::list(&rt.state.panel.data, "nodes")
            .iter()
            .any(|v| v["name"] == "checkout-api")
    );
    click(&mut rt, "expand-neighbors");
    success(&mut rt);
    assert!(rt.state.panel.expand_neighbors);
    click(&mut rt, "expand-neighbors");
    success(&mut rt);
    assert!(!rt.state.panel.expand_neighbors);
    click(&mut rt, "panel-close");
    println!("Passed focused pod topology and expansion");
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
    for (button, page) in [("review-spaces", Page::Spaces), ("review", Page::Chat)] {
        settle(&mut rt);
        let mut lines: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.key.as_deref().is_some_and(|k| k.starts_with("log-text-"))
                    && e.rect[1] > 600.
                    && e.rect[1] < 845.
            })
            .collect();
        lines.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
        assert!(lines.len() >= 2, "need two visible log rows");
        let a = lines[0].rect;
        let b = lines[1].rect;
        rt.pointer_down(a[0] + 1., a[1] + a[3] / 2.);
        rt.pointer_move(b[0] + b[2] - 1., b[1] + b[3] / 2.);
        rt.pointer_up(b[0] + b[2] - 1., b[1] + b[3] / 2.);
        settle(&mut rt);
        assert!(
            rt.selected_text()
                .unwrap()
                .contains("synthetic-fixture-only")
        );
        click(&mut rt, button);
        let start = Instant::now();
        while rt.state.panel.page == Page::Closed {
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "review {:?}",
                rt.state.log_review_status()
            );
            if let Ok(msg) = events.recv_timeout(Duration::from_millis(100)) {
                rt.update(|s, _| s.receive(vec![msg]));
            }
        }
        success(&mut rt);
        assert_eq!(rt.state.panel.page, page);
        let text = if page == Page::Chat {
            assert!(rt.state.panel.focus.is_empty());
            assert!(rt.state.panel.data["chat"].is_null());
            click(&mut rt, "review-context");
            rt.state.panel.log_attachment["text"].as_str().unwrap()
        } else {
            &rt.state.panel.first.text
        };
        assert_eq!(text.matches("token=<redacted>").count(), 2);
        assert!(!text.contains("synthetic-fixture-only"));
        if page == Page::Chat {
            click(&mut rt, "agent-codex");
            click(&mut rt, "send-chat");
            finish_chat(&mut rt);
            let attached = &rt.state.panel.data["chat"]["messages"][0]["context"];
            assert_eq!(attached[1]["type"], "text");
            assert!(
                attached[1]["text"]
                    .as_str()
                    .unwrap()
                    .contains("token=<redacted>")
            );
            assert!(!attached.to_string().contains("synthetic-fixture-only"));
            assert!(rt.state.panel.log_attachment.is_null());
        }
        click(&mut rt, "panel-close");
    }
    println!(
        "Passed explicit two-line selection, local redaction, Spaces, Ask and fixture-only submit"
    );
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
    for kind in resources::SEEDED.into_iter().skip(1) {
        if kind.1 == "services" {
            click(&mut rt, "networking");
        }
        match kind.1 {
            "configmaps" => {
                click(&mut rt, "networking");
                click(&mut rt, "config");
            }
            "persistentvolumeclaims" => {
                click(&mut rt, "config");
                click(&mut rt, "storage");
            }
            "ingresses" => {
                click(&mut rt, "storage");
                click(&mut rt, "networking");
            }
            _ => {}
        }
        if kind.1 == "replicasets" {
            rt.update(|s, _| s.category(kind));
        } else {
            click(&mut rt, kind.1);
        }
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
    click(&mut rt, "networking");
    let report = |rt: &mut Runtime<Workspace>, name: &str| {
        rt.update(|s, _| s.query = TextEdit::new(name));
        settle(rt);
        click(rt, name);
        success(rt);
        rt.update(|s, _| s.query = TextEdit::default());
        settle(rt)
    };
    report(&mut rt, "Access");
    assert!(rt.state.panel.data["subjects"].is_array());
    click(&mut rt, "report-risks");
    success(&mut rt);
    assert!(rt.state.panel.data["risks"].is_array() || rt.state.panel.data["risks"].is_null());
    click(&mut rt, "panel-close");
    report(&mut rt, "Cluster settings");
    input(&mut rt, "tenant", "local-test");
    click(&mut rt, "save-settings");
    success(&mut rt);
    click(&mut rt, "reload-settings");
    success(&mut rt);
    assert_eq!(rt.state.panel.first.text, "local-test");
    click(&mut rt, "panel-close");
    println!("Passed access summary, risks, metrics settings save and reload");

    report(&mut rt, "Apps Overview");
    assert_eq!(inventory::list(&rt.state.panel.data, "items").len(), 2);
    click(&mut rt, "argo-filter-OutOfSync");
    assert!(rt.find("argo-open-shop/metrics-app").is_none());
    input(&mut rt, "argo-search", "STORE-APP.GIT");
    click(&mut rt, "argo-open-shop/store-app");
    success(&mut rt);
    assert_eq!(rt.state.panel.target["health"], "Degraded");
    assert_eq!(rt.state.panel.target["syncStatus"], "OutOfSync");
    click(&mut rt, "argo-tab-Resources");
    assert_eq!(rt.state.panel.target["resources"][0]["kind"], "ConfigMap");
    input(&mut rt, "argo-resource-search", "fixture");
    click(&mut rt, "panel-refresh");
    success(&mut rt);
    assert_eq!(rt.state.panel.target["resources"][0]["name"], "fixture");
    click(&mut rt, "argo-sync");
    click(&mut rt, "argo-option-dry-run");
    click(&mut rt, "argo-scope-0");
    let payload = rt.state.panel.argo_commit_payload().unwrap();
    assert_eq!(payload["target"]["name"], "store-app");
    assert_eq!(payload["options"]["resources"][0]["name"], "fixture");
    assert_eq!(payload["options"]["dryRun"], true);
    click(&mut rt, "argo-cancel");
    click(&mut rt, "argo-tab-History");
    click(&mut rt, "argo-rollback-1");
    click(&mut rt, "argo-cancel");
    click(&mut rt, "argo-tab-Diff");
    complete(&mut rt);
    assert!(
        rt.state
            .panel
            .error
            .contains("Could not verify an Argo CD API server")
    );
    click(&mut rt, "argo-back");
    success(&mut rt);
    assert_eq!(rt.state.panel.filter.text, "STORE-APP.GIT");
    click(&mut rt, "panel-close");
    println!(
        "Passed Argo CD Apps Overview, filters, inspector, resources, reload, sync and rollback cancellation and missing server handling"
    );

    report(&mut rt, "GitOps");
    assert_eq!(rt.state.panel.cluster, "kanivet-test");
    assert_eq!(inventory::list(&rt.state.panel.data, "items").len(), 4);
    click(&mut rt, "gitops-tab-flux");
    success(&mut rt);
    click(&mut rt, "gitops-health-Failing");
    assert!(rt.find("gitops-open-GitRepository/shop/repo").is_none());
    input(&mut rt, "gitops-search", "CHECKOUT");
    click(&mut rt, "gitops-open-Kustomization/shop/checkout");
    success(&mut rt);
    assert_eq!(
        rt.state.panel.data["object"]["inventory"][0]["name"],
        "fixture"
    );
    let target_version = rt.state.panel.target["resourceVersion"].clone();
    let source_version = rt.state.panel.data["sourceIdentity"]["resourceVersion"].clone();
    click(&mut rt, "gitops-reconcile-Kustomization/shop/checkout");
    assert_eq!(
        rt.state.panel.gitops.review.as_ref().unwrap()["source"]["name"],
        "repo"
    );
    click(&mut rt, "gitops-cancel");
    assert!(rt.state.panel.pending.is_none());
    click(&mut rt, "gitops-reconcile-Kustomization/shop/checkout");
    click(&mut rt, "gitops-confirm");
    success(&mut rt);
    assert_ne!(rt.state.panel.target["resourceVersion"], target_version);
    assert_ne!(
        rt.state.panel.data["sourceIdentity"]["resourceVersion"],
        source_version
    );
    click(&mut rt, "gitops-suspend-Kustomization/shop/checkout");
    click(&mut rt, "gitops-confirm");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["object"]["suspended"], true);
    assert!(
        rt.find("gitops-reconcile-Kustomization/shop/checkout")
            .is_none()
    );
    click(&mut rt, "gitops-resume-Kustomization/shop/checkout");
    click(&mut rt, "gitops-confirm");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["object"]["suspended"], false);
    click(&mut rt, "gitops-source");
    success(&mut rt);
    assert_eq!(rt.state.panel.target["kind"], "GitRepository");
    click(&mut rt, "gitops-back");
    success(&mut rt);
    assert_eq!(rt.state.panel.gitops.query.text, "CHECKOUT");
    click(&mut rt, "panel-close");
    println!(
        "Passed GitOps unified status, filters, Flux inventory, cancellation, source and dependent reconcile, suspend and resume"
    );

    report(&mut rt, "PostgreSQL clusters");
    assert_eq!(rt.state.panel.cluster, "kanivet-test");
    assert_eq!(inventory::list(&rt.state.panel.data, "items").len(), 2);
    assert!(rt.find("pg-backup-shop/ledger").is_none());
    click(&mut rt, "pg-filter-Healthy");
    assert!(rt.find("pg-open-shop/ledger").is_none());
    input(&mut rt, "pg-search", "SHOP/ORD");
    click(&mut rt, "pg-backup-shop/orders");
    click(&mut rt, "pg-cancel");
    click(&mut rt, "pg-open-shop/orders");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["cluster"]["timeline"], 3);
    assert_eq!(rt.state.panel.data["instances"][0]["role"], "primary");
    assert_eq!(rt.state.panel.data["poolers"][0]["poolMode"], "transaction");
    assert_eq!(
        rt.state.panel.data["scheduledBackups"][0]["name"],
        "nightly"
    );
    assert!(inventory::list(&rt.state.panel.data, "backups").is_empty());
    click(&mut rt, "pg-restart");
    click(&mut rt, "pg-cancel");
    click(&mut rt, "pg-backup-shop/orders");
    let mut stale = rt.state.panel.pg_payload().unwrap();
    stale["target"]["resourceVersion"] = serde_json::json!("old");
    rt.update(|s, _| {
        let path = format!("workspace/cnpg?cluster={}", engine::enc(&s.panel.cluster));
        s.dispatch(actions::Stage::Commit, path, Some(stale));
    });
    complete(&mut rt);
    assert!(rt.state.panel.error.contains("changed"));
    click(&mut rt, "pg-backup-shop/orders");
    click(&mut rt, "pg-confirm");
    success(&mut rt);
    let backups = inventory::list(&rt.state.panel.data, "backups");
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0]["method"], "volumeSnapshot");
    let name = inventory::val(&backups[0], "name").to_owned();
    click(&mut rt, &format!("pg-backups-{name}"));
    assert_eq!(rt.state.panel.cnpg.selected.as_ref().unwrap().1, name);
    click(&mut rt, "pg-back");
    success(&mut rt);
    assert_eq!(rt.state.panel.filter.text, "SHOP/ORD");
    click(&mut rt, "panel-close");
    println!(
        "Passed CloudNativePG filters, status, schedules, poolers, cancellation, stale review rejection, local Backup creation and drilldown"
    );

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
    assert!(rt.state.panel.data["defaultColor"].is_null());
    click(&mut rt, "helm-computed");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["defaultColor"], "blue");
    click(&mut rt, "report-manifest");
    success(&mut rt);
    assert!(inventory::val(&rt.state.panel.data, "manifest").contains("ConfigMap"));
    click(&mut rt, "report-detail");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["chartMetadata"]["name"], "shop-chart");
    assert_eq!(rt.state.panel.data["resources"][0]["kind"], "ConfigMap");
    click(&mut rt, "all-releases");
    success(&mut rt);
    click(&mut rt, "report-row-0");
    success(&mut rt);
    println!(
        "Passed Helm discovery, two revisions, user and computed values, manifest and managed resources"
    );
    click(&mut rt, "helm-edit");
    success(&mut rt);
    assert_eq!(rt.state.panel.doc.text.trim(), "replicas: 2");
    for invalid in ["replicas: 3\nreplicas: 4\n", "a: 1\n---\nb: 2", "[1,2]"] {
        rt.update(|s, _| s.panel.doc = TextEdit::new(invalid));
        settle(&mut rt);
        click(&mut rt, "helm-preview");
        complete(&mut rt);
        assert!(
            rt.state.panel.error.contains("YAML"),
            "{}",
            rt.state.panel.error
        );
        assert!(rt.state.panel.helm.preview.is_null());
    }
    rt.update(|s, _| s.panel.doc = TextEdit::new("replicas: 3\n"));
    settle(&mut rt);
    click(&mut rt, "helm-preview");
    success(&mut rt);
    assert!(inventory::val(&rt.state.panel.helm.preview, "manifest").contains("replicas: \"3\""));
    click(&mut rt, "helm-cancel");
    assert!(rt.state.panel.dirty());
    assert_eq!(rt.state.panel.doc.text.trim(), "replicas: 3");
    let source = rt.state.panel.helm.source.clone();
    rt.update(|s, _| s.panel.helm.source = "another-release".into());
    click(&mut rt, "helm-preview");
    complete(&mut rt);
    assert!(rt.state.panel.error.contains("changed"));
    rt.update(|s, _| s.panel.helm.source = source);
    click(&mut rt, "helm-preview");
    success(&mut rt);
    let mut stale = rt.state.panel.helm_request("upgrade");
    stale["ticket"] = rt.state.panel.helm.preview["ticket"].clone();
    stale["yaml"] = serde_json::json!("replicas: 8");
    rt.update(|s, _| {
        s.helm_cancel();
        s.dispatch(actions::Stage::Commit, "workspace/helm".into(), Some(stale));
    });
    complete(&mut rt);
    assert!(rt.state.panel.error.contains("request changed"));
    println!(
        "Passed Helm invalid YAML, dry run, cancellation, stale editor and changed payload rejection"
    );
    click(&mut rt, "helm-preview");
    success(&mut rt);
    click(&mut rt, "helm-confirm");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["entries"][0]["revision"], 3);
    click(&mut rt, "report-values");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["replicas"], 3);
    click(&mut rt, "report-history");
    success(&mut rt);
    click(&mut rt, "helm-rollback-2");
    success(&mut rt);
    click(&mut rt, "helm-cancel");
    assert_eq!(rt.state.panel.helm.revision, 3);
    click(&mut rt, "helm-rollback-2");
    success(&mut rt);
    click(&mut rt, "helm-confirm");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["entries"][0]["revision"], 4);
    click(&mut rt, "report-values");
    success(&mut rt);
    assert_eq!(rt.state.panel.data["replicas"], 2);
    println!("Passed Helm upgrade to revision 3 and rollback to revision 2 as revision 4");
    click(&mut rt, "helm-uninstall");
    success(&mut rt);
    click(&mut rt, "helm-cancel");
    assert_eq!(rt.state.panel.helm.revision, 4);
    click(&mut rt, "helm-uninstall");
    success(&mut rt);
    click(&mut rt, "helm-confirm");
    success(&mut rt);
    assert!(rt.state.panel.focus.is_empty());
    assert!(
        rt.state
            .panel
            .data
            .as_array()
            .is_none_or(|rows| rows.is_empty())
    );
    click(&mut rt, "panel-close");
    println!("Passed Helm uninstall cancellation, confirmation and release removal");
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
    click(&mut rt, "config");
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
    // Operate on only the two disposable ConfigMaps, even if the server
    // creates its own namespace metadata in the background.
    for name in ["shop/fixture", "shop/from-rune"] {
        let n = rt.state.visible().iter().position(|&k| k == name).unwrap();
        click(&mut rt, &format!("check-{n}"));
    }
    click(&mut rt, "bulk-actions");
    click(&mut rt, "option-3");
    success(&mut rt);
    assert_eq!(rt.state.panel.page, Page::Compare);
    let response = &rt.state.panel.data;
    assert_eq!(response["identical"], false);
    assert!(inventory::val(&response["a"], "yaml").contains("concurrent-write"));
    assert!(inventory::val(&response["b"], "yaml").contains("from-rune"));
    click(&mut rt, "swap");
    success(&mut rt);
    click(&mut rt, "includeMetadata");
    success(&mut rt);
    assert!(inventory::val(&rt.state.panel.data["b"], "yaml").contains("concurrent-write"));
    click(&mut rt, "panel-close");
    println!("Passed live Compare, swap, and metadata normalization");
    for pass in 0..3 {
        click(&mut rt, "bulk-actions");
        click(&mut rt, "option-2");
        success(&mut rt);
        assert_eq!(rt.state.panel.section, "ready", "{:?}", rt.state.panel.data);
        assert_eq!(inventory::list(&rt.state.panel.target, "targets").len(), 2);
        if pass == 0 {
            click(&mut rt, "bulk-cancel");
            continue;
        }
        if pass == 1 {
            std::fs::write("change-bulk", "go").unwrap();
            let start = Instant::now();
            while !std::path::Path::new("changed-bulk").exists() {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        click(&mut rt, "bulk-confirm");
        success(&mut rt);
        let v = &rt.state.panel.data;
        assert_eq!(v["committed"], pass == 2, "{v:?}");
        assert_eq!(v["failed"], if pass == 1 { 1 } else { 0 }, "{v:?}");
        assert!(
            inventory::list(v, "results")
                .iter()
                .all(|r| r["applied"] == (pass == 2))
        );
        click(&mut rt, "bulk-cancel");
        if pass == 1 {
            std::fs::write("verify-bulk", "go").unwrap();
            let start = Instant::now();
            while !std::path::Path::new("verified-bulk").exists() {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(25));
            }
            rt.update(|s, _| s.refresh_list(s.grid.active().unwrap()));
        }
        wait(&mut rt, "bulk refresh", |s| {
            s.inventory.live && s.inventory.rows.contains_key("shop/from-rune")
        });
    }
    assert!(rt.find("bulk-actions").is_none());
    println!(
        "Passed bulk cancel, stale batch rejection before writes and confirmed two-resource refresh"
    );
    click(&mut rt, "res-shop/from-rune");
    click(&mut rt, "more");
    click(&mut rt, "delete");
    click(&mut rt, "review-action");
    commit(&mut rt);
    wait(&mut rt, "deleted ConfigMap watch", |s| {
        !s.inventory.rows.contains_key("shop/from-rune")
    });
    std::fs::write("seed-bulk", "go").unwrap();
    wait(&mut rt, "two objects with finalizers", |s| {
        ["one", "two"]
            .iter()
            .all(|n| s.inventory.rows.contains_key(&format!("shop/bulk-{n}")))
    });
    for action in ["option-1", "option-0"] {
        for name in ["shop/bulk-one", "shop/bulk-two"] {
            let n = rt.state.visible().iter().position(|&k| k == name).unwrap();
            click(&mut rt, &format!("check-{n}"));
        }
        click(&mut rt, "bulk-actions");
        click(&mut rt, action);
        success(&mut rt);
        assert_eq!(rt.state.panel.section, "ready", "{:?}", rt.state.panel.data);
        click(&mut rt, "bulk-confirm");
        success(&mut rt);
        let v = &rt.state.panel.data;
        assert!(
            v["committed"] == true && v["failed"] == 0 && inventory::list(v, "results").len() == 2,
            "{v:?}"
        );
        click(&mut rt, "bulk-cancel");
        wait(&mut rt, "refreshed after batch action", |s| {
            s.inventory.live && s.inventory.rows.contains_key("shop/fixture")
        });
    }
    wait(&mut rt, "bulk deletion after finalizer removal", |s| {
        !s.inventory.rows.keys().any(|k| k.starts_with("shop/bulk-"))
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
        if kind == "services" {
            click(&mut rt, "networking");
        }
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
        let forward = if kind == "pods" {
            "open-forward"
        } else {
            "service-forward"
        };
        rt.update(|_, tx| tx.scroll_into_view(forward));
        settle(&mut rt);
        click(&mut rt, forward);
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

#[test]
#[ignore = "uses the separate test-only provider service in parity/providers.sh"]
fn providers() {
    assert_eq!(std::env::var("KANIVET_PROVIDER_TEST").as_deref(), Ok("1"));
    let (sender, events, worker) = engine::start();
    let mut s = Workspace::default();
    s.desk.tx = Some(sender.clone());
    let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
    rt.frame(0.);
    let done = |rt: &mut Runtime<Workspace>| {
        let start = Instant::now();
        while !rt.state.desk.ready
            || !rt.state.manager.pending.is_empty()
            || rt.state.manager.discovering()
        {
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "{} {:?} {}",
                rt.state.desk.backend,
                rt.state.manager.pending,
                rt.state.manager.error
            );
            let batch = events
                .recv_timeout(Duration::from_millis(250))
                .into_iter()
                .collect();
            rt.update(|s, _| s.receive(batch));
        }
        settle(rt);
        assert!(
            rt.state.manager.error.is_empty(),
            "{}",
            rt.state.manager.error
        );
    };
    done(&mut rt);
    assert!(rt.state.desk.clusters.is_empty());
    for (provider, scope) in [
        ("aws", "test-eks"),
        ("gcp", "test-gke"),
        ("azure", "test-aks"),
    ] {
        click(&mut rt, "picker-tab-2");
        done(&mut rt);
        click(&mut rt, provider);
        done(&mut rt);
        let source_key = format!("source-{provider}-{scope}");
        let index = rt.state.manager.provider;
        if provider != "aws" {
            assert!(rt.state.manager.selected[index].contains(scope));
            click(&mut rt, &source_key);
            assert!(rt.state.manager.selected[index].is_empty());
        }
        click(&mut rt, &source_key);
        click(&mut rt, "discover");
        done(&mut rt);
        let results = &rt.state.manager.results;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0]["accessChecked"], true);
        assert_eq!(results[0]["hasAccess"], true);
        click(&mut rt, "import-0");
        click(&mut rt, "cancel-import");
        assert_eq!(rt.state.picker_page, 2);
        click(&mut rt, "import-0");
        click(&mut rt, "confirm-import");
        done(&mut rt);
        assert_eq!(rt.state.picker_page, 1);
        assert!(rt.find(&format!("open-sample-{provider}")).is_some());
        click(&mut rt, "picker-tab-0");
        assert!(rt.find(&format!("choice-sample-{provider}")).is_some());
        println!(
            "Passed {provider} scope, streamed discovery, access update, cancel, fixture import, groups and Quick Find"
        );
    }
    click(&mut rt, "picker-tab-2");
    done(&mut rt);
    click(&mut rt, "aws");
    click(&mut rt, "add-portal");
    click(&mut rt, "portal-region");
    click(&mut rt, "region-us-east-2");
    assert_eq!(rt.state.manager.region.text, "us-east-2");
    click(&mut rt, "portal-region");
    click(&mut rt, "region-us-east-1");
    input(&mut rt, "portal-url", "  example.invalid/start/#fragment  ");
    click(&mut rt, "login-portal");
    done(&mut rt);
    assert!(rt.find("open-login").is_some());
    click(&mut rt, "cancel-login");
    done(&mut rt);
    assert!(rt.state.manager.job.is_none());
    click(&mut rt, "login-portal");
    done(&mut rt);
    let poll = |rt: &mut Runtime<Workspace>| {
        rt.update(|s, _| s.poll_manager());
        done(rt);
    };
    poll(&mut rt);
    click(&mut rt, "manage-sso-0");
    input(&mut rt, "portal-label", "Fixture portal");
    click(&mut rt, "save-portal-label");
    done(&mut rt);
    assert_eq!(
        rt.state.manager.auth["aws"]["sessions"][0]["label"],
        "Fixture portal"
    );
    click(&mut rt, "manage-sso-0");
    click(&mut rt, "refresh-portal");
    done(&mut rt);
    click(&mut rt, "accounts-0");
    done(&mut rt);
    let selected = |s: &Workspace| s.manager.chosen.values().any(|ids| ids.contains("123"));
    assert!(selected(&rt.state));
    click(&mut rt, "account-0-123");
    assert!(!selected(&rt.state));
    click(&mut rt, "account-0-123");
    assert!(selected(&rt.state));
    click(&mut rt, "discover");
    done(&mut rt);
    assert_eq!(rt.state.manager.results.len(), 2);
    click(&mut rt, "role-select-0");
    click(&mut rt, "role-0-operator");
    click(&mut rt, "import-all");
    click(&mut rt, "confirm-import");
    done(&mut rt);
    poll(&mut rt);
    assert_eq!(rt.state.manager.batch, "batch-job");
    poll(&mut rt);
    assert_eq!(rt.state.picker_page, 1);
    for id in ["north", "south"] {
        assert!(rt.find(&format!("open-{id}")).is_some());
    }
    click(&mut rt, "picker-tab-2");
    done(&mut rt);
    click(&mut rt, "manage-sso-0");
    click(&mut rt, "signout-portal");
    click(&mut rt, "confirm-sso-action");
    done(&mut rt);
    assert_eq!(
        rt.state.manager.auth["aws"]["sessions"][0]["isValid"],
        false
    );
    click(&mut rt, "manage-sso-0");
    click(&mut rt, "remove-portal");
    click(&mut rt, "confirm-sso-action");
    done(&mut rt);
    assert!(rt.find("manage-sso-0").is_none());
    println!(
        "Passed SSO cancellation, authorization, portal label and refresh, role selection, batch progress, import, sign-out and removal"
    );
    sender.send(engine::Request::Quit).unwrap();
    drop(events);
    worker.join().unwrap()
}
