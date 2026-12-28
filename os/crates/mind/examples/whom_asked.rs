//! Writes down what the mind asks of whom a line was said to, for made-up lines (`tools/brain-counts/too-short/count.py`).
//! A desk's tool, never on a lamp: it asks no model.
//!
//! `whom_asked CASES.json`
use pai_mind::for_me::{Before, Heard, Sounds, Turned, View, Who, YOURS_FIRST, ask_in};
use pai_mind::model::{Ask, Model, Piece};
use serde_json::{Value, json};
use std::error::Error;
use std::sync::Mutex;
use tokio::sync::mpsc;

/// Keeps what it is asked, and answers nothing.
#[derive(Default)]
struct Keeps(Mutex<Vec<Value>>);

impl Model for Keeps {
    fn ask(&self, ask: Ask) -> mpsc::Receiver<Piece> {
        if let Ok(mut kept) = self.0.lock() {
            kept.clone_from(&ask.messages);
        }
        mpsc::channel(1).1
    }
}

fn who(said: &Value) -> Who {
    match said.as_str() {
        Some("you") => Who::Lamp,
        Some(voice) => Who::Voice(voice.to_owned()),
        None => Who::Somebody,
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let file = std::env::args().nth(1).ok_or("whom_asked CASES.json")?;
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(file)?)?;
    for case in cases {
        let before = case["before"].as_array().into_iter().flatten();
        let heard = Heard {
            words: text(&case["words"]),
            who: who(&case["who"]),
            turned: (case["turned"] == "away").then_some(Turned::Away),
            view: View::Faces(usize::try_from(case["faces"].as_u64().unwrap_or(0))?),
            before: before
                .map(|said| Before {
                    event: 0,
                    ago_s: said["ago"].as_u64().unwrap_or(0),
                    who: who(&said["who"]),
                    words: text(&said["words"]),
                })
                .collect(),
            sounds: Sounds::default(),
            person_sure: None,
            speech_ms: None,
            saying: None,
            asking: false,
            so_far: None,
            unanswered: None,
        };
        let model = Keeps::default();
        // It never answers: what it was asked is all that is wanted.
        let _ = ask_in(YOURS_FIRST, &model, &heard).await;
        let messages = model.0.lock().map_err(|_| "the lock")?.clone();
        println!("{}", json!({"id": case["id"], "messages": messages}));
    }
    Ok(())
}
