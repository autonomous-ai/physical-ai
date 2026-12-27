//! Where a thing is, once a step has named it as what the stream attends to (`mind/state`'s `attends`'
//! `at`, contract 0.134): a short question of its own to the stream's model, with that step's
//! newest picture alone, so no step waits for it. The step doesn't say it itself: beside its own
//! last answers it wrote the old numbers again once the head had turned, 12 times in 13; asked by
//! itself it was right 14 times in 14 (Builder 4's count, c8031141609 on #12872).
use crate::stream::{Call, STEP_WITHIN, with_pictures};
use pai_mind::model::{Ask, Model};
use pai_msgs::Place;
use serde_json::{Value, json};
use std::sync::Arc;

/// What it is asked, THING being the thing in the step's own words.
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/where.md");

/// One question under way: which thing it is of, and when its picture was taken.
pub(crate) struct Finding {
    /// The step that named the thing.
    pub step: String,
    pub seen_at_us: u64,
    call: Call,
}

impl Finding {
    /// Asks where `what` is in the picture at `url`, taken at `seen_at_us`.
    pub fn ask(
        model: &Arc<dyn Model>,
        what: &str,
        step: String,
        seen_at_us: u64,
        url: &str,
    ) -> Self {
        let content = with_pictures(PROMPT.trim().replace("THING", what).as_str(), &[url]);
        let ask = Ask {
            messages: vec![json!({"role": "user", "content": content})],
            what: "where a thing is",
            ..Ask::default()
        };
        Self {
            step,
            seen_at_us,
            call: Call::start(model, ask, STEP_WITHIN),
        }
    }

    /// Its answer once it has ended: the place, or none when the thing isn't in the picture, the
    /// call failed or the answer is no place.
    pub fn taken(&mut self) -> Option<Option<Place>> {
        let answer = self.call.taken()?;
        Some(answer.ok().and_then(|text| read(&text)))
    }
}

/// The JSON object in an answer. Words or a code fence around it change nothing.
pub(crate) fn object(answer: &str) -> Option<Value> {
    let object = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    serde_json::from_str(object).ok()
}

/// The place in an answer, in thousandths of the picture: a JSON object with both numbers within it.
fn read(answer: &str) -> Option<Place> {
    let object = object(answer)?;
    let part = |name: &str| {
        let thousandths = object.get(name)?.as_f64()?;
        (0.0..=1_000.0)
            .contains(&thousandths)
            .then_some((thousandths / 1_000.0) as f32)
    };
    Some(Place {
        x: part("x")?,
        y: part("y")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_both_numbers_within_the_picture() {
        let at = |x: f32, y: f32| Some(Place { x, y });
        assert_eq!(read(r#"{"x": 463, "y": 804}"#), at(0.463, 0.804));
        let fenced = "```json\n{\"x\": 0, \"y\": 1000}\n```";
        assert_eq!(read(fenced), at(0.0, 1.0));
        for none in [
            r#"{"x": null, "y": null}"#,
            r#"{"x": 463}"#,
            r#"{"x": 463, "y": 1804}"#,
            r#"{"x": -1, "y": 5}"#,
            "It is on the left.",
            "}{",
            "",
        ] {
            assert_eq!(read(none), None, "{none}");
        }
    }

    #[test]
    fn the_question_names_the_thing_once() {
        assert_eq!(PROMPT.matches("THING").count(), 1);
    }
}
