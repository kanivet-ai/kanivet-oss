// Measure the Rune update + layout path independently of GPU / presentation.
// Each row in the output is a wall-clock duration, not a simulated frame time.
use super::*;
use rune::{Env, Runtime};
use serde_json::json;
use std::time::Instant;

#[test]
#[ignore = "run with parity/benchmark.sh"]
fn response() {
    let mut s = Workspace::default();
    fixture::stress(&mut s);
    assert_eq!(s.visible().len(), 10_000);
    let mut rt = Runtime::new(s, view::render, (1440., 900.), Env::new(true, 1.));
    rt.frame(0.);
    tests::settle(&mut rt);
    let mut results = json!({});
    for task in ["resize", "filter", "search", "append", "split", "restore"] {
        let mut values = vec![];
        for i in 0..55 {
            let start = Instant::now();
            let forward = i % 2 == 0;
            match task{
                "resize"=>rt.set_viewport((if forward{1300.}else{1440.},900.),1.),
                "filter"=>rt.update(|s,tx|{
                    tx.instant();
                    s.filter_mut(0).query=TextEdit::new(if forward{"reason:crashloopbackoff"}else{""});
                }),
                "search"=>rt.update(|s,tx|{
                    tx.instant();
                    s.log_mut().tail.query=TextEdit::new(if forward{"connection"}else{"database"});
                }),
                "append"=>rt.update(|s,tx|{
                    tx.instant();
                    let t=&mut s.log_mut().tail;
                    let lines:Vec<_>=(0..100).map(|_|json!({"timestamp":"13:31:59","podName":"checkout-api-756bc8fc45-qw6vz","container":"api","data":"WARN  connection timeout after 3s"})).collect();
                    t.receive(Ok(json!({"type":"logs","payload":{"key":format!("tail-{}",t.id),"type":"batch","lines":lines,"sequence":i+2}})));
                }),
                "split"=>rt.update(|s,tx|{
                    tx.instant();
                    if forward{s.split(0,false)}else{s.close_pane(s.grid.focus)}
                }),
                "restore"=>{
                    let bytes=serde_json::to_vec(&session::snapshot(&rt.state)).unwrap();
                    let mut w=Workspace::default();
                    fixture::open(&mut w,"picker",true);
                    w.previous_session=Some(serde_json::from_slice(&bytes).unwrap());
                    session::restore(&mut w);
                    assert_eq!(w.grid.leaves.len(),2);
                    assert!(w.logging());
                    std::hint::black_box(w);
                }
                _=>unreachable!()
            }
            if task != "restore" {
                rt.frame(1. / 60.);
            }
            let ms = start.elapsed().as_secs_f64() * 1000.;
            if i >= 5 {
                values.push(ms)
            }
            match task {
                "filter" => assert_eq!(rt.state.visible().len(), if forward { 1 } else { 10_000 }),
                "search" => assert_eq!(
                    view::log_rows(&rt.state).hits,
                    if forward { 12_500 } else { 6250 }
                ),
                "split" => assert_eq!(rt.state.grid.leaves.len(), if forward { 2 } else { 1 }),
                _ => {}
            }
        }
        results[task] = json!(values);
    }
    assert_eq!(rt.state.log_desk().tail.feed.log.line_count(), 45_300);
    println!("BENCHMARK {results}");
}
