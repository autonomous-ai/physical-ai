//! Where a thing is, once a step has named it as what the stream attends to (`mind/state`'s `attends`'
//! `at`, contract 0.134): a short question of its own to the stream's model, with that step's
//! newest picture alone, so no step waits for it. The step doesn't say it itself: beside its own
//! last answers it wrote the old numbers again once the head had turned, 12 times in 13; asked by
//! itself it was right 14 times in 14 (Builder 4's count, c8031141609 on #12872).
use crate::another::Grey;
use crate::stream::{Call, STEP_WITHIN, View, Who, with_pictures};
use pai_mind::model::{Ask, Model};
use pai_msgs::Place;
use pai_msgs::head_settle::{Pose, picture_moved};
use serde_json::{Value, json};
use std::sync::Arc;

/// What it is asked, THING being the thing in the step's own words.
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/where.md");

/// The same once it was found: which one was meant, by the picture it was first found in, and PLACE, where it was there. By its words
/// alone "the small white object" was another white thing in 11 of 20 rooms where both were in view, with these in one (29 Dec, #13080;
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
    /// Lets the picture go once whoever was in it has gone, as `view` has it ([`Who::has_gone`]).
    pub fn keep_nobody_gone(&mut self, view: &View) {
        if self.who.has_gone(self.somebody, view) {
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
        let (at, was) = self.last;
        was.zip(now)
            .is_some_and(|(was, now)| carried(at, was, now).is_none())
    }
}

/// Never what it shows.
impl std::fmt::Debug for LookedOver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LookedOver(moved {}, at {})", self.moved, self.at_us)
    }
}

/// Where what lay `at` in a picture taken from `was` lies in one taken from `now`, by the turn of the aim. None where that is outside of it.
fn carried(at: Place, was: Pose, now: Pose) -> Option<Place> {
    let aim = |pose: Pose| [pose.base_yaw, pose.head_pitch + pose.shoulder - pose.elbow];
    let [across, down] = picture_moved(aim(was), aim(now));
    let (x, y) = (at.x + across, at.y + down);
    let within = |at: f32| (0.0..=1.0).contains(&at);
    (within(x) && within(y)).then_some(Place { x, y })
}

/// What a look at a place it had seen before says of the things there ([`crate::describe`]): it is asked for all that is different, so whether the thing the eyes are on
/// has moved needs no question of its own.
#[derive(Clone)]
pub struct LookedOver {
    /// When its picture was taken, how the lamp stood, and what it shows, small and grey.
    pub at_us: u64,
    pub pose: Option<Pose>,
    pub(crate) grey: Option<Grey>,
    pub(crate) who: Who,
    pub(crate) somebody: bool,
    /// Whether a thing is different: it came, is gone or lies somewhere else.
    pub moved: bool,
}

/// The picture the thing was last looked for in, and what came of it. A question about a picture is asked once of it, and its answer counts for
/// every later one that shows the same there (the product owner's "only when something has changed", #13196, 30 Dec): it was asked behind each
/// thought, 665 times an hour, for mostly the same thing in the same picture.
pub(crate) struct LookedFor {
    /// None once somebody in it has gone, as any picture of them, till a look has another.
    pub grey: Option<Grey>,
    pub at_us: u64,
    pub pose: Option<Pose>,
    pub who: Who,
    pub somebody: bool,
    /// None where it wasn't in the picture.
    pub at: Option<Place>,
}

/// What the last question says of a newer picture.
pub(crate) enum Still {
    /// It is there, at this place in the newer one.
    At(Place),
    /// It wasn't there, and nothing in the picture is different.
    NotThere,
}

impl LookedFor {
    /// What is known of the picture `now`, taken from `pose`. None: it has to be asked. Where the lamp points somewhere else it has, and where
    /// something is different at its place or right beside it. A thing that wasn't there may have come anywhere.
    pub fn says_of(&self, now: &Grey, pose: Option<Pose>) -> Option<Still> {
        if !self.is_from(pose) {
            return None;
        }
        let grey = self.grey.as_ref()?;
        let Some(at) = self.at else {
            return (now.differs(grey) == 0).then_some(Still::NotThere);
        };
        let (x, y) = now.still_at(grey, (at.x, at.y))?;
        Some(Still::At(Place { x, y }))
    }

    /// Whether the lamp stood so as that picture was taken.
    pub fn is_from(&self, pose: Option<Pose>) -> bool {
        crate::describe::same_place(self.pose, pose)
    }

    /// Where it lies in a picture taken from `pose`, if only the head and the base have turned since: that the joints say. An arm that went up or down carries the camera elsewhere, and what
    /// is near then lies otherwise than what is far.
    pub fn turned_to(&self, pose: Option<Pose>) -> Option<Place> {
        let (was, now) = self.pose.zip(pose)?;
        let turned = Pose {
            base_yaw: now.base_yaw,
            head_pitch: now.head_pitch,
            ..was
        };
        let arm_stands = crate::describe::same_place(Some(turned), Some(now));
        carried(self.at.filter(|_| arm_stands)?, was, now)
    }

    /// A look has nothing else among the things there: it is where it was, or still not there, and that look's picture is what a newer one is held against.
    pub fn is_as_looked(&mut self, look: &LookedOver) {
        if let (Some(at), Some((was, now))) = (self.at, self.pose.zip(look.pose)) {
            self.at = carried(at, was, now).or(self.at);
        }
        (self.grey, self.at_us, self.pose) = (look.grey.clone(), look.at_us, look.pose);
        (self.who, self.somebody) = (look.who.clone(), look.somebody);
    }
}

/// What a question brought.
#[derive(Debug, PartialEq)]
pub(crate) enum Answer {
    At(Place),
    /// The thing isn't in the picture.
    NotThere,
    /// The call failed, or it says neither: nothing is known of that picture.
    Nothing,
}

/// One question under way: which thing it is of, and when its picture was taken.
pub(crate) struct Finding {
    /// The step that named the thing.
    pub step: String,
    pub seen_at_us: u64,
    /// The picture it is asked in, to know it by later.
    pub then: Option<Then>,
    /// The same, to tell it from a later one.
    pub grey: Option<Grey>,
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
            // Two numbers: while it is being asked no newer picture says where the thing is (Echo, 30 December).
            most: Some(pai_mind::model::A_WORD),
            ..Ask::default()
        };
        Self {
            step,
            seen_at_us,
            then,
            grey: None,
            call: Call::start(model, ask, STEP_WITHIN),
        }
    }

    /// Its answer once it has ended.
    pub fn taken(&mut self) -> Option<Answer> {
        let answer = self.call.taken()?;
        Some(answer.map_or(Answer::Nothing, |text| read(&text)))
    }
}

/// The JSON object in an answer. Words or a code fence around it change nothing.
pub(crate) fn object(answer: &str) -> Option<Value> {
    let object = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    serde_json::from_str(object).ok()
}

/// The place in an answer, in thousandths of the picture: a JSON object with both numbers within it.
fn read(answer: &str) -> Answer {
    let Some(object) = object(answer) else {
        return Answer::Nothing;
    };
    let null = |name: &str| object.get(name).is_some_and(Value::is_null);
    if null("x") && null("y") {
        return Answer::NotThere;
    }
    let part = |name: &str| {
        let thousandths = object.get(name)?.as_f64()?;
        (0.0..=1_000.0)
            .contains(&thousandths)
            .then_some((thousandths / 1_000.0) as f32)
    };
    match part("x").zip(part("y")) {
        Some((x, y)) => Answer::At(Place { x, y }),
        None => Answer::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_both_numbers_within_the_picture() {
        let at = |x: f32, y: f32| Answer::At(Place { x, y });
        assert_eq!(read(r#"{"x": 463, "y": 804}"#), at(0.463, 0.804));
        let fenced = "```json\n{\"x\": 0, \"y\": 1000}\n```";
        assert_eq!(read(fenced), at(0.0, 1.0));
        // That it isn't there is an answer of its own.
        assert_eq!(read(r#"{"x": null, "y": null}"#), Answer::NotThere);
        for none in [
            r#"{"x": null, "y": 4}"#,
            r#"{"x": 463}"#,
            r#"{"x": 463, "y": 1804}"#,
            r#"{"x": -1, "y": 5}"#,
            "It is on the left.",
            "}{",
            "",
        ] {
            assert_eq!(read(none), Answer::Nothing, "{none}");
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
