//! "Was it said to me?" ([`pai_mind::for_me`]) asked beside today's verdicts and followed by
//! nobody, to see on lines really said near a lamp how often the two agree (#12831, 24 Dec).
//! Each line with words that no name and no hand called is asked about once it is over, and the
//! answer's word goes to the journal with the line's id and how long it took. `pai-call` writes its
//! own verdict there under the same id. No words, and nothing on the bus. The one mind's step 3
//! asks the question itself and takes this out.
use pai_bus::Bus;
use pai_mind::for_me::{self, Heard};
use pai_mind::model::Model;
use pai_msgs::{HearingLine, WorldState, WorldView};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The reader thread's longest wait for one message; it ends a stop later at most by this.
const READ_EVERY: Duration = Duration::from_millis(500);

/// Whether `line` is one to ask about: over, with words the stream is told too, and not called by
/// itself, which is a name, a touch or typed words.
fn unsettled(line: &HearingLine) -> bool {
    line.r#final && line.words.is_some() && !line.care && !line.called.open
}

/// The journal's line: the answer's code, or why there is none.
async fn told(model: &dyn Model, line: &str, heard: &Heard) -> String {
    let began = Instant::now();
    let answer = match for_me::ask(model, heard).await {
        Ok(to) => format!("{to:?}").to_lowercase(),
        Err(why) => format!("no answer ({})", why.0),
    };
    format!(
        "said to me? line {line}: {answer} after {} ms, {} lines before it",
        began.elapsed().as_millis(),
        heard.before.len()
    )
}

/// Reads `hearing/line` until `stop`, and has each line that nothing called asked about on
/// `runtime`.
pub fn serve(
    bus: &Bus,
    model: &Arc<dyn Model>,
    runtime: &tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, "said_to_me", HearingLine::TYPE)?;
    while !stop.load(Ordering::Relaxed) {
        let line = match lines.recv(READ_EVERY) {
            Ok(Some(message)) => message.parse::<HearingLine>().ok(),
            Ok(None) => None,
            Err(error) => {
                eprintln!("pai-thought: said to me? hearing/line: {error}");
                std::thread::sleep(READ_EVERY);
                None
            }
        };
        let Some(line) = line.filter(|line| line.check().is_ok() && unsettled(line)) else {
            continue;
        };
        let world = bus
            .latest(WorldState::TOPIC)
            .ok()
            .flatten()
            .filter(|message| !message.expired)
            .and_then(|message| message.parse::<WorldView>().ok());
        let Some(heard) =
            world.and_then(|world| Heard::of(&line, pai_mind::clock::now_us(), &world))
        else {
            eprintln!("pai-thought: said to me? line {}: no world view", line.line);
            continue;
        };
        let model = Arc::clone(model);
        runtime.spawn(async move {
            eprintln!("pai-thought: {}", told(&*model, &line.line, &heard).await);
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_mind::for_me::{View, Who};
    use pai_mind::model::{End, Scripted, Turn};

    fn line(more: serde_json::Value) -> HearingLine {
        let mut line = serde_json::json!({
            "line": "h-1", "final": true, "called": {"open": false}, "start_us": 1,
            "words": "a private thing",
        });
        let fields = line.as_object_mut().unwrap();
        fields.extend(more.as_object().unwrap().clone());
        serde_json::from_value(line).unwrap()
    }

    #[test]
    fn only_a_line_with_words_that_nothing_called_is_asked_about() {
        assert!(unsettled(&line(serde_json::json!({}))));
        for more in [
            serde_json::json!({"final": false}),
            serde_json::json!({"words": null}),
            serde_json::json!({"care": true}),
            serde_json::json!({"called": {"open": true, "why": "name"}}),
            serde_json::json!({"called": {"open": true, "why": "touch"}}),
        ] {
            assert!(!unsettled(&line(more.clone())), "{more}");
        }
    }

    #[tokio::test]
    async fn the_journal_has_the_answers_code_and_none_of_the_words() {
        let heard = Heard {
            words: "a private thing".into(),
            who: Who::Somebody,
            turned: None,
            view: View::NotKnown,
            before: Vec::new(),
        };
        for (turn, said) in [
            (Turn::says(&["person"]), "line h-1: person after "),
            (Turn::says(&["self"]), "line h-1: themselves after "),
            (
                Turn::says(&["a private thing, I think"]),
                "line h-1: no answer (another word) after ",
            ),
            (Turn::says(&[]).ending(End::Failed), "line h-1: no answer ("),
        ] {
            let told = told(&*Scripted::new(vec![turn]), "h-1", &heard).await;
            assert!(told.contains(said), "{told}");
            assert!(!told.contains("private"), "{told}");
        }
    }
}
