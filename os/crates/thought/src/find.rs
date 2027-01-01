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
        let Some([across, down]) = turned(was, now) else {
            return false;
        };
        [at.x + across, at.y + down]
            .iter()
            .any(|at| !(0.0..=1.0).contains(at))
    }
}

/// How far what stands still has moved in the picture since the lamp stood as it `was`, by the joints, to the right and down, in parts of it. None where nobody knows how it stood, or stands.
fn turned(was: Option<Pose>, now: Option<Pose>) -> Option<[f32; 2]> {
    let aim = |pose: Pose| [pose.base_yaw, pose.head_pitch + pose.shoulder - pose.elbow];
    was.zip(now)
        .map(|(was, now)| picture_moved(aim(was), aim(now)))
}

/// The picture the thing was last looked for in, and what came of it. A question about a picture is asked once of it, and its answer counts for
/// every later one that shows the same there (the product owner's "only when something has changed", #13196, 30 Dec): it was asked behind each
/// thought, 665 times an hour, for mostly the same thing in the same picture.
pub(crate) struct LookedFor {
    /// What was looked for, in the words of its steps.
    pub what: String,
    pub grey: Grey,
    pub pose: Option<Pose>,
    /// None where it wasn't in the picture.
    pub at: Option<Place>,
}

/// The pictures the things it attends to were looked for in, each by its name, the newest first: with the head back where it stood before nobody is asked either, nor once the hand before the
/// thing is gone again, nor when it comes back to a thing from another and nothing is different. Each is the one a question was asked in, so nothing adds up.
/// On the films of `thing_kept.py` one settles 418 of 675 pictures after a turn, two 467, four 504 and eight 525, 3 of them in a wrong place, with 3 gone ones taken for still there; sixteen settle 543, with 4 and 4
/// (`os/tools/brain-counts/looks/room/thing_kept.py --many`, 1 January).
/// They go out to nobody, so whoever was in one may have gone: what lies about the thing says whether it is there still, whoever sits beside it now. A face that the eyes lost has another
/// number each time, and with the pictures gone by it 42 of 87 questions of a busy hour had none to go by (31 December). Shut eyes and a forget take them all.
#[derive(Default)]
pub(crate) struct AskedIn(Vec<LookedFor>);

/// How many of them.
const MOST_ASKED_IN: usize = 8;

impl AskedIn {
    pub fn keeps(&mut self, newest: LookedFor) {
        self.0.insert(0, newest);
        self.0.truncate(MOST_ASKED_IN);
    }

    /// A thought names this thing after another one. The same name may mean another thing by now, a second mug that somebody holds up while the first stands there still: only where nothing at all
    /// is different from a picture it was asked in, from the same stand, is it the one from before. Else nothing is known of it (Reviewer 6, 1 January).
    pub fn is_named_anew(&mut self, what: &str, now: Option<&Grey>, pose: Option<Pose>) {
        let is_as_then = |one: &LookedFor| {
            one.what == what
                && crate::describe::same_place(one.pose, pose)
                && now.is_some_and(|now| now.differs(&one.grey) == 0)
        };
        if !self.0.iter().any(is_as_then) {
            self.0.retain(|one| one.what != what);
        }
    }

    /// What the newest that says anything says of this thing in `now`.
    pub fn says_of(&self, what: &str, now: &Grey, pose: Option<Pose>) -> Option<Still> {
        let mut of_it = self.0.iter().filter(|one| one.what == what);
        of_it.find_map(|one| one.says_of(now, pose))
    }

    pub fn has_none_of(&self, what: &str) -> bool {
        !self.0.iter().any(|one| one.what == what)
    }

    pub fn forget(&mut self) {
        self.0.clear();
    }
}

/// What the last question says of a newer picture.
pub(crate) enum Still {
    /// It is there, at this place in the newer one.
    At(Place),
    /// It wasn't there, and nothing in the picture is different.
    NotThere,
}

impl LookedFor {
    /// What is known of the picture `now`, taken from `pose`. None: it has to be asked. It has where
    /// something is different at its place or right beside it, or where that isn't in both pictures. Where the head has turned since the joints say by how much, and the thing is held against what
    /// lies there now (1 January: each turn asked anew). A thing that wasn't there may have come anywhere.
    pub fn says_of(&self, now: &Grey, pose: Option<Pose>) -> Option<Still> {
        if !crate::describe::same_place(self.pose, pose) {
            let (at, turned) = (self.at?, turned(self.pose, pose)?);
            let (x, y) = now.still_at_turned(&self.grey, (at.x, at.y), turned)?;
            return Some(Still::At(Place { x, y }));
        }
        let Some(at) = self.at else {
            return (now.differs(&self.grey) == 0).then_some(Still::NotThere);
        };
        let (x, y) = now.still_at(&self.grey, (at.x, at.y))?;
        Some(Still::At(Place { x, y }))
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

    /// The head has turned by a tenth of the picture: the cup is there still, and nobody is asked. Once it is gone somebody is, as where nobody knows how the lamp stood.
    #[test]
    fn a_turn_of_the_head_asks_nobody() {
        let by = 2.0 * f64::from(pai_msgs::head_settle::CAMERA_TURN[0]) * std::f64::consts::TAU;
        let stands = |share: f64| {
            Some(Pose {
                base_yaw: share * by / 4_096.0,
                shoulder: 0.2,
                elbow: 0.4,
                head_roll: 0.0,
                head_pitch: 0.0,
            })
        };
        let office = |right, cup| Grey::of(&crate::both::tests::office((right, 0), cup, None));
        // The middle of its cup, 155 and 130 of 320 by 240.
        let at = Place { x: 0.484, y: 0.542 };
        let asked = |pose| LookedFor {
            what: "the cup".into(),
            grey: office(0, true).unwrap(),
            pose,
            at: Some(at),
        };
        let now = office(32, true).unwrap();
        let Some(Still::At(place)) = asked(stands(0.0)).says_of(&now, stands(0.1)) else {
            panic!("it is there still");
        };
        assert!((place.x - 0.384).abs() < 0.015 && (place.y - at.y).abs() < 0.015);
        let gone = office(32, false).unwrap();
        assert!(asked(stands(0.0)).says_of(&gone, stands(0.1)).is_none());
        assert!(asked(None).says_of(&now, stands(0.1)).is_none());
        let not_there = LookedFor {
            at: None,
            ..asked(stands(0.0))
        };
        assert!(not_there.says_of(&now, stands(0.1)).is_none());

        // The head goes on by more than half a picture and comes back: the picture from before still says it, also behind one in which the cup wasn't.
        let mut all = AskedIn::default();
        all.keeps(asked(stands(0.0)));
        all.keeps(LookedFor {
            grey: office(200, true).unwrap(),
            at: None,
            ..asked(stands(0.625))
        });
        let says = |all: &AskedIn| all.says_of("the cup", &now, stands(0.1));
        assert!(matches!(says(&all), Some(Still::At(_))));
        assert!(all.says_of("the cup", &gone, stands(0.1)).is_none());
        assert!(all.says_of("the plant", &now, stands(0.1)).is_none());
        // From the same stand with a hand before it: once the hand has gone, the one without says it again.
        let hand = crate::both::tests::office((0, 0), true, Some(175));
        all.keeps(LookedFor {
            grey: Grey::of(&hand).unwrap(),
            ..asked(stands(0.0))
        });
        let clean = office(0, true).unwrap();
        assert!(all.0[0].says_of(&clean, stands(0.0)).is_none());
        assert!(all.says_of("the cup", &clean, stands(0.0)).is_some());
        // The oldest goes.
        for share in 2..=MOST_ASKED_IN {
            all.keeps(asked(stands(share as f64)));
        }
        assert_eq!(all.0.len(), MOST_ASKED_IN);
        assert!(says(&all).is_none());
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
