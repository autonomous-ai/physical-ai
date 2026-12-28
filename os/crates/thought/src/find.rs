//! Where a thing is, once a step has named it as what the stream attends to (`mind/state`'s `attends`'
//! `at`, contract 0.134): a short question of its own to the stream's model, with that step's
//! newest picture alone, so no step waits for it. The step doesn't say it itself: beside its own
//! last answers it wrote the old numbers again once the head had turned, 12 times in 13; asked by
//! itself it was right 14 times in 14 (Builder 4's count, c8031141609 on #12872).
use crate::stream::{Call, STEP_WITHIN, Who, with_pictures};
use pai_mind::model::{Ask, Model};
use pai_msgs::Place;
use pai_msgs::head_settle::{Pose, picture_moved};
use serde_json::{Value, json};
use std::sync::Arc;

/// What it is asked, THING being the thing in the step's own words.
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/where.md");

/// The same once it was found: which one was meant, by the picture it was first found in, and PLACE, where it was there. By its words
/// alone "the small white object" was another white thing 8 times in 10 where both were in view, with these once (29 Dec, #13080;
/// `os/tools/brain-counts/qwen/which_one.py`).
pub const AGAIN: &str = include_str!("../../../deploy/robots/lamp/thought/where-again.md");

/// A picture it is asked in: small, how the lamp stood as it was taken, and who was in view.
#[derive(Clone)]
pub(crate) struct Then {
    /// None once somebody in it has gone, as any picture of them.
    pub url: Option<String>,
    pub pose: Option<Pose>,
    pub who: Who,
    /// Whether anybody was in view at all, also by their body alone, whom `who` doesn't know.
    pub somebody: bool,
}

impl Then {
    /// Lets the picture go once whoever was in it has gone: somebody else is `there`, or nobody is here.
    pub fn keep_nobody_gone(&mut self, there: &Who, nobody_here: bool) {
        if self.somebody && nobody_here || self.who.gave_way_to(there) {
            self.url = None;
        }
    }
}

/// The thing as it was first found, which it is known by, and where it was found last.
pub(crate) struct First {
    pub then: Then,
    pub at: Place,
    /// The last place, and how the lamp stood for it: somebody may have moved it since the first.
    pub last: (Place, Option<Pose>),
}

impl First {
    /// Whether it lies outside a picture taken from `now`, unless somebody moved it: then there is nothing to ask. Asked all the same, the
    /// model named the other white thing in it 9 times in 10. Where nobody knows how the lamp stood, or stands, it is asked.
    pub fn is_out_of(&self, now: Option<Pose>) -> bool {
        let aim = |pose: Pose| [pose.base_yaw, pose.head_pitch + pose.shoulder - pose.elbow];
        let (at, was) = self.last;
        let Some((was, now)) = was.zip(now) else {
            return false;
        };
        let [across, down] = picture_moved(aim(was), aim(now));
        [at.x + across, at.y + down]
            .iter()
            .any(|at| !(0.0..=1.0).contains(at))
    }
}

/// One question under way: which thing it is of, and when its picture was taken.
pub(crate) struct Finding {
    /// The step that named the thing.
    pub step: String,
    pub seen_at_us: u64,
    /// The picture it is asked in, to know it by later.
    pub then: Option<Then>,
    call: Call,
}

impl Finding {
    /// Asks where `what` is in the picture at `url`, taken at `seen_at_us`: that same one, once it was found `first`.
    pub fn ask(
        model: &Arc<dyn Model>,
        what: &str,
        step: String,
        seen_at_us: u64,
        url: &str,
        first: Option<&First>,
        then: Option<Then>,
    ) -> Self {
        let known = first.and_then(|first| Some((first.then.url.as_deref()?, first.at)));
        let content = match known {
            Some((was, at)) => {
                let part = |at: f32| (at * 1_000.0).round() as u32;
                let place = format!(r#"{{"x": {}, "y": {}}}"#, part(at.x), part(at.y));
                let words = AGAIN.trim().replace("PLACE", &place).replace("THING", what);
                with_pictures(&words, &[was, url])
            }
            None => with_pictures(PROMPT.trim().replace("THING", what).as_str(), &[url]),
        };
        let ask = Ask {
            messages: vec![json!({"role": "user", "content": content})],
            what: "where a thing is",
            ..Ask::default()
        };
        Self {
            step,
            seen_at_us,
            then,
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
        assert_eq!(AGAIN.matches("THING").count(), 1);
        assert_eq!(AGAIN.matches("PLACE").count(), 1);
    }

    #[test]
    fn a_thing_the_head_has_turned_away_from_is_out_of_the_picture() {
        let pose = |base_yaw, head_pitch| {
            Some(Pose {
                base_yaw,
                shoulder: 0.2,
                elbow: 0.4,
                head_roll: 0.0,
                head_pitch,
            })
        };
        let at = Place { x: 0.2, y: 0.5 };
        let first = |pose| First {
            then: Then {
                url: None,
                pose,
                who: Who::default(),
                somebody: false,
            },
            at,
            last: (at, pose),
        };
        // From one edge to the other the head turns by some 2.3 rad across and 1.7 down.
        for (now, out) in [
            (pose(0.0, 0.0), false),
            (pose(0.3, 0.0), false),
            (pose(0.7, 0.0), true),
            (pose(-1.7, 0.0), false),
            (pose(-2.0, 0.0), true),
            (pose(0.0, 1.0), true),
            (None, false),
        ] {
            assert_eq!(first(pose(0.0, 0.0)).is_out_of(now), out, "{now:?}");
        }
        assert!(!first(None).is_out_of(pose(3.0, 0.0)));
    }
}
