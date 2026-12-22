use super::*;
use crate::tests::{click, settle, setup};
use crate::view::colors;
use rune::Runtime;

fn chat(answer: &str, events: Value, running: bool) -> Runtime<Workspace> {
    let mut rt = setup("pods");
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt.update(|s,_|{
        let f=&mut s.panel;
        f.page=Chat;
        f.cluster="demo-west".to_owned();
        f.focus="chat-fixture".to_owned();
        f.agent="offline".to_owned();
        let status=if running{"running"}else{"done"};
        f.data=json!({"chat":{"id":f.focus,"cluster":f.cluster,"agent":"Offline","title":"Transcript fixture",
           "mode":"ask","noMcp":true,"running":running,"messages":[
                {"id":"q1","role":"user","text":"Can you explain?"},
                {"id":"a1","role":"assistant","time":"2026-01-01T10:00:00Z","status":status,
                 "text":answer,"events":events,"costUsd":0.012}]}})
    });
    settle(&mut rt);
    rt
}

fn visible(rt: &Runtime<Workspace>) -> String {
    rt.elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .flat_map(|e| [e.text, e.label])
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn inline_bytes_scopes_and_markdown() {
    let rt = chat("Report", json!([]), false);
    let p = colors(true);
    let sample = parse(
        &rt.state.panel,
        "🚢 **résumé** \x60kind\x60 \x60Pod/shop/web\x60 [docs](https://example.invalid)",
        p,
    );
    assert_eq!(sample.plain, "🚢 résumé kind Pod shop/web docs");
    let range = |n: usize| {
        let span = &sample.spans[n];
        &sample.plain[span.start as usize..span.end as usize]
    };
    assert_eq!(range(0), "résumé");
    assert_eq!(sample.spans[0].weight, Some(600.));
    assert_eq!(range(1), "kind");
    assert!(sample.spans[1].mono);
    assert_eq!(sample.refs.len(), 1);
    let (range, l) = &sample.refs[0];
    assert_eq!(&sample.plain[range.clone()], "Pod shop/web");
    assert_eq!(
        (&l.namespace, &l.name),
        (&"shop".to_owned(), &"web".to_owned())
    );
    for candidate in [
        "Pod/web",
        "Pod/shop/../web",
        "Pod/shop/Web",
        "Secret/shop/key",
        "https://example.invalid",
        "pod/shop/a",
        "Deployment/web",
        "Node/../../a",
    ] {
        assert!(resource(candidate, "demo-west").is_none(), "{candidate}");
    }
    assert!(resource("Node/worker-1", "demo-west").is_some());
    for sample in [
        "kind: Secret\nstringData:\n  custom: withheld-marker",
        "{\"kind\":\"Secret\",\"data\":{\"custom\":\"withheld-marker\"}}",
        "Authorization: Bearer withheld-marker",
        "-----BEGIN PRIVATE KEY-----\nwithheld-marker",
        "<analysis>withheld-marker",
    ] {
        assert!(!display(sample).contains("withheld-marker"));
    }
    assert!(resource("Deployment/shop/checkout", "demo-west").is_some());
}

#[test]
fn inline_navigation_and_draft_guards() {
    let mut rt = chat("\x60Pod/shop/web\x60", json!([]), false);
    let key = "chat-answer-1-0-0";
    let el = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap();
    let x = el.rect[0] + 12.;
    let y = el.rect[1] + el.rect[3] * 0.5;
    let l = inspection::Link::core("Pod", "web", "shop");
    rt.update(|s, _| {
        open(s, "foreign", "chat-fixture", l.clone());
        open(s, "demo-west", "stale", l.clone());
        s.panel.first = TextEdit::new("Unsent");
        open(s, "demo-west", "chat-fixture", l.clone());
        assert_eq!(s.panel.first.text, "Unsent");
        s.panel.first = TextEdit::default();
        assert_eq!(s.panel.page, Chat);
        assert!(s.grid.inspection.active.is_none());
    });
    settle(&mut rt);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.panel.page, Closed);
    assert_eq!(
        rt.state.grid.inspection.active.as_ref().unwrap().name,
        "web"
    );
    assert!(rt.state.desk.tx.is_none());
}

#[test]
fn private_events_and_safe_activity() {
    let events = json!([
        {"type":"thinking","text":"withheld-marker"},
        {"type":"tool","tool":"mcp__kanivet__get_logs","input":"withheld-marker","time":100},
        {"type":"tool","tool":"withheld-marker","input":"withheld-marker","time":125},
        {"type":"tool_result","ok":true,"time":176,"text":"withheld-marker"},
        {"type":"tool_result","ok":false,"time":1500,"text":"withheld-marker"},
        {"type":"error","text":"withheld-marker"},{"type":"status","text":"withheld-marker"},
        {"type":"text","text":"withheld-marker"}]);
    let mut rt = chat(
        "Visible answer.\npassword=withheld-marker\n<think>withheld-marker</think>",
        events,
        true,
    );
    let id = rt.state.operation_id;
    assert!(rt.find("chat-working").is_some());
    assert!(!visible(&rt).contains("withheld-marker"));
    for key in [
        "chat-thinking-1-0",
        "chat-activity-1-0",
        "chat-step-1-0",
        "chat-step-1-1",
    ] {
        click(&mut rt, key);
        assert!(!visible(&rt).contains("withheld-marker"));
    }
    assert!(rt.find("chat-thinking-1-0-detail").is_some());
    assert!(rt.find("chat-step-1-1-detail").is_some());
    let displayed = visible(&rt);
    for value in [
        "Reading logs",
        "1 failed",
        "76ms",
        "1.4s",
        "Visible answer.",
        "Working ·",
    ] {
        assert!(displayed.contains(value), "{value}");
    }
    assert!(rt.state.panel.pending.is_none());
    assert_eq!(rt.state.operation_id, id);
    click(&mut rt, "open-diagnosis");
    assert!(!visible(&rt).contains("withheld-marker"));
}

#[test]
fn elapsed_and_stream_continuity() {
    for (n, result) in [
        (-5, "0s"),
        (59, "59s"),
        (60, "1m 00s"),
        (3599, "59m 59s"),
        (3600, "1h 0m"),
        (3660, "1h 1m"),
    ] {
        assert_eq!(steps::elapsed(n), result)
    }
    let mut rt = chat(
        "Starting",
        json!([{"type":"thinking","text":"hidden"}]),
        true,
    );
    click(&mut rt, "chat-thinking-1-0");
    rt.update(|s, _| {
        let mut next = s.panel.data.clone();
        let c = &mut next["chat"];
        c["messages"][1]["text"] = json!("Reply");
        c["messages"][1]["status"] = json!("done");
        c["running"] = json!(false);
        s.panel.pending = Some((11, actions::Stage::Read));
        s.panel_response(11, Ok(next));
    });
    settle(&mut rt);
    assert!(rt.find("chat-thinking-1-0-detail").is_some());
    assert!(rt.find("chat-working").is_none());
    assert!(rt.find("chat-foot-1").is_some());
    rt.update(|s, _| {
        let mut next = s.panel.data.clone();
        next["chat"]["messages"][1]["id"] = json!("replacement");
        s.panel.pending = Some((12, actions::Stage::Read));
        s.panel_response(12, Ok(next));
    });
    settle(&mut rt);
    assert!(rt.find("chat-thinking-1-0-detail").is_none());
}

#[test]
fn transcript_order_tables_and_more() {
    let body = "First\n\nLast";
    let mut rt = chat(
        body,
        json!([
        {"type":"text","text":"First"},
        {"type":"tool","tool":"Read","time":100},{"type":"tool_result","time":120},
        {"type":"tool","tool":"Edit","time":130},{"type":"tool_result","time":151},
        {"type":"text","text":"Last"}]),
        false,
    );
    let y = |k: &str| rt.find(k).unwrap().1;
    assert!(
        y("chat-answer-1-0-0") < y("chat-step-1-0")
            && y("chat-step-1-0") < y("chat-step-1-1")
            && y("chat-step-1-1") < y("chat-answer-1-3-0")
    );
    rt.update(|s,_|{
        let m=&mut s.panel.data["chat"]["messages"];
        m[0]["text"]=json!(format!("{} end-marker","x".repeat(300)));
        m[1]["text"]=json!("| A | B |\n| --- | ---: |\n| Café | **1** |\n| one |\n\n\x60\x60\x60txt\n**verbatim**\n\x60\x60\x60");
        m[1]["events"]=json!([]);
    });
    settle(&mut rt);
    assert!(!visible(&rt).contains("end-marker"));
    click(&mut rt, "chat-expand-0");
    let out = visible(&rt);
    assert!(out.contains("end-marker") && out.contains("Café") && out.contains("**verbatim**"));
    click(&mut rt, "chat-expand-0");
    assert!(!visible(&rt).contains("end-marker"));
}
