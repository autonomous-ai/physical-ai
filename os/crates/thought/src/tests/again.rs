//! Steps of a recording asked again: what the program would ask now, at just those steps. For `tools/brain-counts/remarks`.
use super::*;
use crate::stream::{DEFAULT_OPENING, Heard, Said};
use serde_json::Value;

/// How many steps before a wish are played, each with what it wrote then: the history and the notes are its own.
const BEFORE: usize = 20;

/// `STEPS=STEPS.json AGAIN=OUT.jsonl cargo test -p pai-thought --lib asked_again -- --ignored`. What people said is in both files, so neither
/// is in the repository.
#[tokio::test]
#[ignore = "needs a recording, which stays out of the repository"]
async fn asked_again() {
    let cases = std::fs::read(std::env::var("STEPS").unwrap()).unwrap();
    let cases: Vec<Value> = serde_json::from_slice(&cases).unwrap();
    let mut rows = String::new();
    for case in &cases {
        let steps = case["steps"].as_array().unwrap();
        for (n, wish) in steps.iter().enumerate() {
            if wish["wished"].as_array().unwrap().is_empty() {
                continue;
            }
            let from = n.saturating_sub(BEFORE);
            let answers = steps[from..=n]
                .iter()
                .map(|step| Turn::says(&[step["answer"].as_str().unwrap()]))
                .collect();
            let model = Scripted::new(answers);
            let mut stream = Stream::new(model.clone(), DEFAULT_OPENING.into());
            for (i, step) in steps[..=n].iter().enumerate() {
                let at = step["at_us"].as_u64().unwrap();
                let fresh = fresh_of(step);
                if i < from {
                    continue;
                }
                let view = View {
                    timers: step["timers"].as_str().unwrap().to_owned(),
                    ..crate::stream::view(Some(&step["world"]), Some(true))
                };
                // A step begins as the one before it lands, so that one lands in the view of this one.
                stream.poll(at, &view, fresh);
                let began = Instant::now();
                while model.asked().len() < i - from + 1 {
                    assert!(
                        began.elapsed() < Duration::from_secs(5),
                        "{} {i}",
                        case["case"]
                    );
                    tokio::time::sleep(Duration::from_millis(2)).await;
                    stream.poll(at, &view, Fresh::default());
                }
            }
            let asked = model.asked();
            let messages = &asked.last().unwrap().messages[1..];
            rows += &json!({"case": case["case"], "step": n, "wished": wish["wished"], "messages": messages}).to_string();
            rows.push('\n');
        }
    }
    std::fs::write(std::env::var("AGAIN").unwrap(), rows).unwrap();
}

/// The lines heard and said since the step before.
fn fresh_of(step: &Value) -> Fresh {
    let text = |of: &Value, name: &str| of[name].as_str().unwrap_or_default().to_owned();
    let heard = step["heard"].as_array().unwrap();
    Fresh {
        lines: heard
            .iter()
            .map(|line| format!("\"{}\"", text(line, "words")))
            .collect(),
        line_ids: heard.iter().map(|line| text(line, "line")).collect(),
        worded: !heard.is_empty(),
        heard: heard
            .iter()
            .map(|line| Heard {
                at_us: line["at_us"].as_u64().unwrap(),
                line: text(line, "line"),
                text: text(line, "words"),
                read: text(line, "words"),
                to_lamp: line["to_lamp"].as_bool(),
            })
            .collect(),
        said: (step["said"].as_array().unwrap().iter())
            .map(|line| Said {
                at_us: line["at_us"].as_u64().unwrap(),
                text: text(line, "text"),
                cut: line["cut"] == true,
                heard: None,
                ask: line["ask"].as_str().map(str::to_owned),
                own: true,
                due: line["due"] == true,
            })
            .collect(),
        ..Fresh::default()
    }
}
