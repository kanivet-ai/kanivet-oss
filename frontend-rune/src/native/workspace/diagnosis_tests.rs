use super::*;
use crate::tests::{click, input, settle, setup};
use rune::{KeyEvent, Runtime};

const POD_NAME: &str = "checkout-api-756bc8fc45-qw6vz";

fn fixture_chat() -> Runtime<Workspace> {
    let mut rt = setup("pods");
    assert!(rt.state.demo && rt.state.desk.tx.is_none());
    rt.update(|s, _| {
        let f = &mut s.panel;
        f.page = Chat;
        f.cluster = "demo-west".to_owned();
        f.focus = "fixture-session".to_owned();
        f.agent = "offline".to_owned();
        let target=json!({"name":POD_NAME,"kind":"Pod","namespace":"shop","cluster":"demo-west","type":"resource","label":"Checkout"});
        f.data=json!({"chat":{"id":f.focus,"cluster":f.cluster,"agent":"Offline","title":"Sample issue","mode":"ask","noMcp":true,
           "updated":"2026-01-01T10:00:04Z","messages":[
                {"role":"user","text":"Earlier question","context":[target]},
                {"role":"assistant","text":"Earlier reply","status":"done"},
                {"role":"user","text":"What went wrong?","context":[target]},
                {"role":"assistant","id":"turn-4","time":"2026-01-01T10:00:00Z","status":"done",
                 "text":"**Full report**","events":[
                    {"type":"tool","tool":"mcp__kanivet__get_logs","time":100,"input":target.to_string()},
                    {"type":"tool_result","ok":true,"time":367},
                    {"type":"thinking","text":"private data"},
                    {"type":"text","text":"Full report"}],
                 "findings":{"summary":"Service is down","rootCause":"A dependency timed out","resources":[target]}}
            ]}});
    });
    settle(&mut rt);
    click(&mut rt, "open-diagnosis");
    assert!(rt.find("diagnosis-sheet").is_some());
    rt
}

fn reveal(rt: &mut Runtime<Workspace>, id: &'static str) {
    rt.update(|_, tx| tx.scroll_into_view(id));
    settle(rt);
    click(rt, id)
}

#[test]
fn sheet_open_minimise_and_followup() {
    let mut rt = fixture_chat();
    for key in [
        "diagnosis-step-0",
        "diagnosis-ref-0",
        "chat-findings-3",
        "question",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    click(&mut rt, "diagnosis-access");
    assert!(rt.find("diagnosis-access-info").is_some());
    click(&mut rt, "diagnosis-access");
    assert!(rt.find("diagnosis-access-info").is_none());
    assert!(rt.find("diagnosis-answer").is_none());
    click(&mut rt, "diagnosis-full");
    assert!(rt.find("diagnosis-answer").is_some());
    input(&mut rt, "question", "Please explain");
    click(&mut rt, "diagnosis-earlier");
    assert!(!rt.state.panel.diagnosis);
    for key in [Key::Escape, Key::Command('j')] {
        click(&mut rt, "open-diagnosis");
        rt.key(KeyEvent::from(key));
        settle(&mut rt);
        assert!(rt.find("open-diagnosis").is_some());
    }
    click(&mut rt, "open-diagnosis");
    rt.pointer_down(22., 105.);
    rt.pointer_up(22., 105.);
    settle(&mut rt);
    assert!(!rt.state.panel.diagnosis);
    click(&mut rt, "open-diagnosis");
    click(&mut rt, "diagnosis-minimise");
    assert!(!rt.state.panel.diagnosis);
    click(&mut rt, "open-diagnosis");
    click(&mut rt, "diagnosis-continue");
    assert!(!rt.state.panel.diagnosis);
    assert_eq!(rt.state.panel.first.text, "Please explain");
    assert_eq!(rt.state.panel.focus, "fixture-session");
    assert!(rt.state.panel.pending.is_none());
}
#[test]
fn sheet_resource_topology_logs_and_return() {
    let mut rt = fixture_chat();
    input(&mut rt, "question", "Keep this draft");
    click(&mut rt, "diagnosis-ref-0");
    assert_eq!(
        rt.state.grid.inspection.active.as_ref().unwrap().name,
        POD_NAME
    );
    click(&mut rt, "diagnosis-return");
    click(&mut rt, "diagnosis-topology");
    assert_eq!(rt.state.panel.page, Topology);
    assert_eq!(rt.state.panel.focus, format!("Pod/shop/{POD_NAME}"));
    click(&mut rt, "diagnosis-return");
    click(&mut rt, "diagnosis-logs");
    assert_eq!(rt.state.grid.streams.len(), 1);
    assert_eq!(rt.state.grid.streams[0].key, format!("shop/{POD_NAME}"));
    click(&mut rt, "diagnosis-return");
    assert!(rt.state.panel.diagnosis);
    assert_eq!(rt.state.panel.first.text, "Keep this draft");
    assert!(rt.state.panel.pending.is_none());
    click(&mut rt, "chat-ref-3-0");
    assert!(rt.state.grid.diagnosis.is_some());
    click(&mut rt, "diagnosis-discard");
    assert!(rt.state.grid.diagnosis.is_none());
}
#[test]
fn sheet_fix_review_and_compact_return() {
    let mut rt = fixture_chat();
    rt.set_viewport((900., 560.), 1.);
    settle(&mut rt);
    input(&mut rt, "question", "Unsent reply");
    reveal(&mut rt, "diagnosis-fix");
    let f = &rt.state.panel;
    assert_eq!(f.fix_mode, Some(actions::FixMode::Code));
    assert_ne!(f.focus, "fixture-session");
    assert_eq!(f.name(), POD_NAME);
    assert!(f.first.text.contains("A dependency timed out"));
    assert!(!f.first.text.contains("private data"));
    assert!(f.pending.is_none());
    click(&mut rt, "fix-proposal");
    reveal(&mut rt, "fix-cancel");
    assert!(rt.state.panel.diagnosis);
    assert_eq!(rt.state.panel.first.text, "Unsent reply");
    assert!(rt.state.panel.pending.is_none());
}

#[test]
fn sheet_cancel_edited_proposal_recovers_unsent_reply() {
    let mut rt = fixture_chat();
    rt.set_viewport((900., 560.), 1.);
    settle(&mut rt);
    input(&mut rt, "question", "Keep this reply");
    let id = rt.state.operation_id;
    reveal(&mut rt, "diagnosis-fix");
    click(&mut rt, "fix-proposal");
    reveal(&mut rt, "fix-draft");
    assert!(rt.state.panel.proposal_draft.is_some());
    click(&mut rt, "detach");
    assert!(rt.state.panel.target.is_null() && draft_error(&rt.state).is_none());
    input(&mut rt, "question", " More detail");
    click(&mut rt, "proposal-cancel");
    assert!(rt.state.panel.diagnosis);
    assert_eq!(rt.state.panel.first.text, "Keep this reply");
    assert!(rt.state.panel.pending.is_none() && rt.state.desk.tx.is_none());
    assert_eq!(rt.state.operation_id, id);
}

#[test]
fn sheet_running_and_stale_links() {
    let mut rt = fixture_chat();
    rt.update(|s, _| {
        let f = &mut s.panel;
        f.data["chat"]["running"] = json!(true);
        f.data["chat"]["messages"][3]["status"] = json!("running");
        f.pending = Some((41, actions::Stage::Read));
        handoff(s, Action::Logs);
        assert!(s.grid.streams.is_empty());
    });
    settle(&mut rt);
    assert!(rt.find("cancel-chat").is_some());
    assert!(rt.find("diagnosis-fix").is_none());
    click(&mut rt, "diagnosis-minimise");
    assert_eq!(rt.state.panel.pending.unwrap().0, 41);
    rt.update(|s, _| {
        let f = &mut s.panel;
        f.pending = None;
        f.data["chat"]["running"] = json!(false);
        f.data["chat"]["messages"][3]["status"] = json!("done");
        f.data["chat"]["messages"][3]["findings"]["resources"][0]["cluster"] = json!("foreign");
    });
    settle(&mut rt);
    click(&mut rt, "open-diagnosis");
    assert!(rt.find("diagnosis-logs").is_none());
    rt.update(|s,_|{
        let mut l=Link::core("Pod",POD_NAME,"shop");
        l.uid="first".into();
        s.panel.pending=Some((48,actions::Stage::Read));
        s.panel.diagnosis_log=Some(l);
        let wrong=json!({"kind":"Pod","apiVersion":"v1","metadata":{"name":POD_NAME,"namespace":"shop","uid":"replacement"}});
        s.panel_response(47,Ok(wrong.clone()));
        assert!(s.panel.diagnosis_log.is_some());
        s.panel_response(48,Ok(wrong));
        assert!(s.panel.error.contains("replaced"));
        assert!(s.grid.streams.is_empty());
        s.panel.data["chat"]["id"]=json!("stale");
        assert!(!available(&s.panel));
    });
}
#[test]
fn sheet_reference_scope_and_limit() {
    let mut m = json!({"events":[{"type":"tool","input":{"kind":"pod","name":"a","namespace":"ns"}}],"text":"\x60Pod/ns/a\x60 \x60Node/worker\x60 \x60Pod/ns/../fake\x60"});
    m["findings"] = json!({"resources":(0..20).map(|i|json!({"kind":"Pod","name":format!("pod-{i}"),"namespace":"ns"})).collect::<Vec<_>>()});
    let refs = references(&m, "demo-west");
    assert_eq!(refs.len(), 8);
    assert_eq!(refs[0]["kind"], "Pod");
    assert_eq!(refs[1]["kind"], "Node");
    assert_eq!(refs[2]["name"], "pod-0");
    for r in [
        json!({"kind":"Pod","name":"a","namespace":"ns","cluster":"other"}),
        json!({"kind":"Deployment","name":"a"}),
        json!({"kind":"Pod","namespace":"ns","name":"a","cluster":{}}),
        json!({"kind":"Pod","namespace":"ns","name":"a","uid":123}),
        json!({"kind":"Secret","namespace":"ns","name":"a"}),
    ] {
        assert!(link(&r, "demo-west").is_none());
    }
}
