//! Observe a fresh synthetic Mac scene. No real audio or network lookup.
mod extra;
use pai_bus::{
    Bus,
    service::{Server, Writer},
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

fn clock(root: &Path, i: usize) -> u64 {
    std::fs::read_to_string(root.join("scene-clock"))
        .unwrap()
        .split_whitespace()
        .nth(i)
        .unwrap()
        .parse()
        .unwrap()
}

// A scene's ordinary say is final. Give the lamp two readings of the same
// pause and finish only if the real call judge tells the ears to finish.
fn pause(bus: &Bus, root: PathBuf) {
    use pai_msgs::{HearingLine, HearingTurn};
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let mut lines = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    let mut decisions = bus.subscribe("call/pause", "ear").unwrap();
    let start = clock(&root, 0) + 5_000_000;
    let end = start + 2_000_000;
    thread::spawn(move || {
        let mut sent = 0;
        loop {
            thread::sleep(Duration::from_millis(80));
            let now = clock(&root, 0);
            if now < start {
                continue;
            }
            let at = if now >= end { end } else { start };
            let state = if now >= end { "pausing" } else { "speaking" };
            turns
                .publish_json(
                    now,
                    &json!({"line":"monday","state":state,"since_us":at,"words":true}),
                )
                .unwrap();
            if let Some(m) = decisions.recv(Duration::ZERO).unwrap() {
                let v: serde_json::Value = serde_json::from_slice(&m.payload).unwrap();
                if v["line"] == "monday" && v["finished"] == "yes" {
                    lines.publish_json(now,&json!({"line":"monday","final":true,"start_us":start,
                        "called":{"open":true,"why":"name"},"words":"Hey Lamp, can you remind me to, um","opened":"person","sound":{"for_ms":2000}})).unwrap();
                    turns
                        .publish_json(
                            now,
                            &json!({"line":"monday","state":"ended","since_us":now,"words":true}),
                        )
                        .unwrap();
                    break;
                }
            }
            if now >= end + 300_000 && sent == 0 || now >= end + 1_500_000 && sent == 1 {
                let (words, again) = if sent == 0 {
                    ("Hey Lamp, can you remind me two", "coming")
                } else {
                    ("Hey Lamp, can you remind me to, um", "better")
                };
                lines.publish_json(now,&json!({"line":"monday","final":false,"start_us":start,"until_us":end,
                     "called":{"open":true,"why":"name"},"words":words,"again":if again=="coming"{None}else{Some(again)},"opened":"person","sound":{"for_ms":2000}})).unwrap();
                sent += 1;
            }
        }
    });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().unwrap());
    let (a, b) = (root.clone(), root.clone());
    let bus = Bus::new(root.join("bus"))
        .unwrap()
        .clocks(move || clock(&a, 1), move || clock(&b, 0))
        .boot_id(Some("pai-sim-scene"));
    let kind = args.next().unwrap();
    if kind == "box" {
        extra::camera(root.clone());
    }
    if kind == "phone" || kind == "knock" {
        extra::sound(&bus, root.clone(), kind == "phone");
    }
    if kind == "um" {
        pause(&bus, root.clone());
    }
    if kind == "find" {
        // RPC deadlines use the host clock even in a scene.
        let mut s = Server::bind_private(
            &Bus::new(root.join("bus")).unwrap(),
            "search/ask",
            "pai_msgs/SearchAsk",
            "search",
            &[Writer::new("pai-mind.service", "pai")],
        )
        .unwrap();
        let clock = root.join("scene-clock");
        thread::spawn(move || {
            if let Some(q) = s.recv(Duration::from_secs(120)).unwrap() {
                println!(
                    "search/asked\t{}",
                    std::fs::read_to_string(&clock).unwrap().trim()
                );
                thread::sleep(Duration::from_secs(6));
                let result = json!({"results":[{"title":"Harbour Museum","text":"The museum opens at nine.","url":"https://example.invalid/hours"}]});
                s.reply(q, Ok(result)).unwrap();
                println!(
                    "search/replied\t{}",
                    std::fs::read_to_string(&clock).unwrap().trim()
                );
            }
        });
    }
    let mut threads = vec![];
    for t in args {
        let mut sub = bus.subscribe(&t, "moments").unwrap();
        let clock = root.join("scene-clock");
        threads.push(thread::spawn(move || {
            loop {
                if let Some(m) = sub.recv(Duration::from_secs(1)).unwrap() {
                    let stamp = std::fs::read_to_string(&clock).unwrap();
                    println!(
                        "{}\t{}\t{}\t{}\t{}",
                        t,
                        stamp.trim(),
                        m.header.at_us,
                        m.gap,
                        String::from_utf8_lossy(&m.payload)
                    );
                }
            }
        }));
    }
    // First launch can be slow on a Mac. Keep the scene clock still until
    // the private service and all subscriptions are installed.
    std::fs::write(root.join("observer-ready"), b"ready").unwrap();
    for t in threads {
        t.join().unwrap();
    }
}
