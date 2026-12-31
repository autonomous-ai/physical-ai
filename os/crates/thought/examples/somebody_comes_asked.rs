//! For a count (`tools/brain-counts/thing-or-somebody/a_thought_sees_it.py`): what the thought is asked that begins as somebody comes, written by the real stream. The
//! desk was empty a minute before. No model is asked: the first answer is given, and the second question is printed, with a small stand-in for its picture.
use pai_mind::model::{Ask, Model, Piece};
use pai_thought::stream::{DEFAULT_OPENING, Frame, Fresh, Stream, view};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Half a day after the lamp's own start.
const NOW: u64 = 50_000_000_000;
const WALL_MS: u64 = 1_798_000_000_000;

#[derive(Default)]
struct Given {
    asked: Mutex<Vec<Value>>,
}

impl Model for Given {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        let (to, from) = mpsc::channel(2);
        if ask.what != "a thought" {
            return from;
        }
        self.asked.lock().unwrap().push(json!(ask.messages));
        let said = "seeing: a desk with a cup and a closed laptop, nobody there\nlistening: nothing\nthe people: nobody\nthe mood: still\n\
            awareness: quiet\nthought: all is quiet\nattending: nothing\nhabits: nothing\naction selection: no action\nlearning: nothing\n\
            my notes: nothing\nactions: none";
        let _ = to.try_send(Piece::Text(said.to_owned()));
        let _ = to.try_send(Piece::Done);
        from
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let model = Arc::new(Given::default());
    let mut stream =
        Stream::new(model.clone(), DEFAULT_OPENING.into()).only_for_what_it_waits_for();
    for (ago, there) in [(60_u64, false), (0, true)] {
        let now_us = NOW - ago * 1_000_000;
        let came = NOW - 2_000_000;
        let people = match there {
            true => {
                json!([{"track": "f1", "here_s": 2, "near": true, "facing": true, "turned": "to", "speaking": false, "known": false,
                "visit": {"id": "visit-1-f1"}}])
            }
            false => json!([]),
        };
        let world = json!({
            "at_ms": now_us / 1_000, "muted": false, "quiet_hours": false, "privacy": "open", "hold": [], "people": people,
            "people_in_view": u8::from(there), "facing_lamp": u8::from(there), "known_in_view": 0, "conversation_open": false,
            "someone_talking": false, "here": {"someone": there, "since_us": came},
            "self": {"posture": {"stand": "standing", "share": 70, "since_us": 1_000_000}}, "signals": {"camera": true},
        });
        let mut seen = view(Some(&world), Some(true));
        seen.wall_ms = Some(WALL_MS - ago * 1_000);
        seen.time = format!("10:{} on Thursday 31 December 2026", 24 - ago / 60);
        let mut fresh = Fresh {
            // One picture, of now: the desk before is told in words.
            frames: Vec::from_iter(there.then(|| Frame {
                at_us: now_us,
                jpeg: vec![1],
                changed_pct: Some(40),
                large: None,
                pose: None,
            })),
            ..Fresh::default()
        };
        if there {
            seen.who =
                vec!["In view (f1): somebody; who it is isn't known just now, for 2 s.".into()];
            fresh.events = vec!["arrived".into(), "face_came (f1)".into()];
            (fresh.arrived, fresh.begins, fresh.stirred) = (true, true, true);
        }
        stream.poll(now_us, &seen, fresh);
        for later in 1..8 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            stream.poll(now_us + later * 100_000, &seen, Fresh::default());
        }
    }
    let asked = model.asked.lock().unwrap();
    // The one that is told of it as new.
    let newest = |messages: &&Value| {
        messages
            .as_array()
            .and_then(|all| all.last())
            .is_some_and(|last| last.to_string().contains("arrived"))
    };
    println!(
        "{}",
        json!({"asks": asked.len(), "messages": asked.iter().find(newest)})
    );
}
