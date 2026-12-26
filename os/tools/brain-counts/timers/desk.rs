//! One disposable schedule per line. Only the talk's schedule functions can run here.
use pai_local_time::LocalTime;
use pai_mind::{time, timers};
use pai_schedule::{
    engine::Engine,
    store::Store,
    time::ClockSample,
    tools::{self, Ask},
};
use serde_json::{Value, json};
use std::{cell::RefCell, io, path::Path};

fn main() {
    let spec: Value = serde_json::from_reader(io::stdin()).unwrap();
    let path = std::env::args().nth(1).unwrap();
    let zone = spec["zone"].as_str().unwrap();
    let local = LocalTime::zone(zone).unwrap();
    let now = spec["now"].as_u64().unwrap();
    let start = spec["start"].as_u64().unwrap();
    let clock = |ms: u64| ClockSample {
        unix_ms: ms as _,
        boot_ms: ms - start + 1_000,
        boot_id: "timer-desk".into(),
        wall_trusted: true,
    };
    let store = Store::open(Path::new(&path)).unwrap();
    let engine = RefCell::new(Engine::open(store, zone, &clock(start), &"ab".repeat(16)).unwrap());
    engine.borrow_mut().allow_every(true);
    let run = |call: &Value, ms: u64| {
        let ask =
            json!({"op":"call","name":call[0],"args":call[1],"caller":{"asker":{"owner":true}}});
        Ask::of(&ask).expect("schedule function").answer(&|req| {
            engine
                .borrow_mut()
                .answer(req.clone(), &clock(ms))
                .unwrap_or_else(|e| pai_schedule::protocol::refusal(e.code, e.message))
        })
    };
    for call in spec["seed"].as_array().unwrap() {
        let done = run(call, start);
        assert_eq!(done["ok"], true, "seed {call}: {done}");
    }
    let list = || run(&json!(["list_reminders", {}]), now);
    let before = list();
    let timers = timers::told(&engine.borrow().next(), timers::To::Room, now);
    let mut replies = vec![];
    for call in spec["calls"].as_array().unwrap() {
        let mut reply = run(call, now);
        time::when_in_words(&mut reply, &local, now);
        replies.push(reply);
    }
    // begun::first has upcoming items, so it omits the fallback clock instruction.
    let clock = time::for_a_line(time::told(&local, now), false);
    println!(
        "{}",
        json!({"timers":timers,"time":clock,"before":before,"replies":replies,"after":list(),
        "tools":tools::catalog().into_iter().map(|f|json!({"type":"function","function":f})).collect::<Vec<_>>() })
    );
}
