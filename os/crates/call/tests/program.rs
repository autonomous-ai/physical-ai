//! `pai-call` itself, on a bus: a line with no name, said to the lamp's face,
//! is called once the stream's step says it is for the lamp; the same line
//! from someone looking away is not. Off Linux only: there the program takes
//! `thought/step` from `pai-thought`'s own unit, which no test is.
#![cfg(not(target_os = "linux"))]
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{CallVerdict, CalledWhy, Faces, HearingTurn, ThoughtStep};
use serde_json::json;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn verdict(verdicts: &mut Subscriber, within: Duration) -> Option<CallVerdict> {
    let message = verdicts.recv(within).unwrap()?;
    Some(message.parse().unwrap())
}

/// Says a 0.6 s line, its speaker seen every 0.1 s, then the stream's step.
/// The verdict, and how long after the step it came.
fn said(facing: bool) -> (CallVerdict, Duration) {
    let root = std::path::PathBuf::from(format!("/tmp/pcall-{}-{facing}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut verdicts = bus.subscribe(CallVerdict::TOPIC, "test").unwrap();
    let mut turns = bus
        .publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")
        .unwrap();
    let mut eyes = bus
        .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
        .unwrap();
    let mut steps = bus
        .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), "thought")
        .unwrap();
    let _running = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-call"))
            .args(["--bus-root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let up_by = Instant::now() + Duration::from_secs(10);
    // The last topic it subscribes to.
    while bus.subscribers(ThoughtStep::TOPIC).unwrap().is_empty() {
        assert!(Instant::now() < up_by, "pai-call never listened");
        sleep(Duration::from_millis(10));
    }
    let start_us = monotonic_us();
    let mut turn = |state: &str, since_us: u64| {
        let turn = json!({"line": "l-1", "state": state, "since_us": since_us});
        turns.publish_json(monotonic_us(), &turn).unwrap();
    };
    for _ in 0..6 {
        turn("speaking", start_us);
        let face = json!({"faces": [{
            "id": "f1", "xmin": 0.4, "ymin": 0.3, "xmax": 0.5, "ymax": 0.45, "confidence": 1.0,
            "facing": facing, "speaking": {"state": "yes", "score": 0.1, "from": "heard"},
        }]});
        eyes.publish_json(monotonic_us(), &face).unwrap();
        sleep(Duration::from_millis(100));
    }
    turn("ended", monotonic_us());
    sleep(Duration::from_millis(100));
    let step = json!({
        "id": "s-1", "at_us": monotonic_us(), "cause": "clock",
        "answers": {"seeing": "", "listening": "for me: he asks the time", "people": "",
                    "mood": "", "awareness": "", "thought": "", "habits": "", "selection": "",
                    "learning": ""},
        "actions": [{"kind": "talk", "what": "tell him the time", "answers": "l-1"}],
    });
    let asked = Instant::now();
    steps.publish_json(monotonic_us(), &step).unwrap();
    let verdict = verdict(&mut verdicts, Duration::from_secs(5)).expect("a verdict");
    let took = asked.elapsed();
    let _ = std::fs::remove_dir_all(&root);
    (verdict, took)
}

#[test]
fn the_program_calls_a_line_said_to_its_face_and_not_one_said_looking_away() {
    let (faced, took) = said(true);
    assert_eq!(faced.line, "l-1");
    assert_eq!(faced.called.why, Some(CalledWhy::Faced));
    // `pai-choice` waits 150 ms for it.
    assert!(took < Duration::from_millis(150), "{took:?}");
    let (away, _) = said(false);
    assert!(!away.called.open, "{away:?}");
}
