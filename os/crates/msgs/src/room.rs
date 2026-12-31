//! What the lamp knows of the place it stands in (contract 0.601): where it has looked, and which things its looks have found there. Things alone, never a person: of who is
//! there the senses speak. It is a part of the world, so that every program knows the same room; a day of descriptions in one program's own file was no use to the talk
//! ("where's my cup?"), and by a word in it nothing was ever new (Quiet 2 on #13331, 31 December).
use crate::head_settle::Pose;
use crate::{Invalid, ThoughtStep, invalid};
use serde::{Deserialize, Serialize};

/// One look of the lamp's own that has its answer (`look/at`): where it looked, and the look's own line on a thing. `pai-world` alone reads it, for the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LookAt {
    /// When the picture was taken.
    pub at_us: u64,
    /// When the older picture was taken that it was held against; absent for the first look at a place, which has none. What stood there then can't be new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// How the head stood. Absent for a body that doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<Pose>,
    /// How a thing is different, which it is and where, in the look's own words: "new, a red cup, at the left". Absent when none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<String>,
    /// The newest forget known as the look was asked ([`ThoughtStep::forgot_us`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
}

impl LookAt {
    pub const TYPE: &str = "pai_msgs/LookAt";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "look/at";
    /// The program that thinks.
    pub const WRITERS: &[pai_bus::Writer] = ThoughtStep::WRITERS;

    pub fn declaration() -> pai_bus::Declaration {
        pai_bus::Declaration::new(Self::TYPE, Self::VERSION, pai_bus::Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.at_us == 0 || self.since_us.is_some_and(|since| since > self.at_us) {
            return invalid("at_us is 0 or before since_us".into());
        }
        if self.pose.is_some_and(|pose| !pose.check()) {
            return invalid("pose: a joint is nowhere".into());
        }
        let words =
            |thing: &String| !thing.trim().is_empty() && thing.len() <= ThoughtStep::TEXT_MOST;
        if !self.thing.as_ref().is_none_or(words) {
            return invalid("thing: some words, and no more than a step's answer".into());
        }
        Ok(())
    }
}

/// The room, as the lamp knows it. `n` rises with every change and with nothing else: that it looked once more and all was as before is no change, and stands beside it as
/// [`LookedLast`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomKnown {
    pub n: u64,
    /// The directions it has looked in, in the order it first did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<RoomPlace>,
    /// The things its looks have found another there, in the order they first did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<RoomThing>,
}

/// A direction the lamp has looked in, by the middle of its picture. Whatever a look takes in whose middle lies in this one's picture, and this one's in its, is the same place: by how the
/// head stood each turn of it was a new one, 24 of 34 in an hour (Quiet on #13331, 31 December).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomPlace {
    pub n: u32,
    /// Across and down, in widths and heights of the picture ([`Pose::aims`]). Absent for a body that doesn't say how it stands: then there is one place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
    /// First looked at, on the wall clock.
    pub since_ms: u64,
    /// Last looked at before it looked elsewhere. For the place it looks at now [`LookedLast`] says it.
    pub looked_ms: u64,
}

/// A thing that a look found new, gone, moved or changed. A model said so by two pictures, and it may be wrong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomThing {
    pub n: u32,
    /// The look's own words for it, the newest: "a red cup".
    pub what: String,
    /// And for where it is, or was.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lies: String,
    /// The place in whose picture it was found last ([`RoomPlace::n`]).
    pub place: u32,
    /// Whether it had gone by the last look that spoke of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// Since when it is known, on the wall clock. Of one that was found gone, moved or changed it had been there before, nobody knows how long: then `older`.
    pub since_ms: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub older: bool,
    /// When a look spoke of it last. That it still lies there nobody has said since.
    pub told_ms: u64,
}

impl RoomThing {
    /// Whether nobody had known of it before `told_ms`: this is the first that was ever said of it, and it was said to be new.
    pub fn is_first_seen(&self) -> bool {
        !self.older && !self.gone && self.since_ms == self.told_ms
    }
}

/// What goes into the picture of now beside the room's number: where the lamp looks, and when it last did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookedLast {
    /// The room's number ([`RoomKnown::n`]).
    pub n: u64,
    /// [`RoomPlace::n`].
    pub place: u32,
    pub looked_us: u64,
}

impl RoomKnown {
    pub const TYPE: &str = "pai_msgs/RoomKnown";
    pub const VERSION: u32 = 1;

    pub fn check(&self) -> Result<(), Invalid> {
        let known = |place: u32| self.places.iter().any(|one| one.n == place);
        if self.things.iter().any(|thing| !known(thing.place)) {
            return invalid("things: one in a place that isn't there".into());
        }
        if self.places.iter().any(|one| one.looked_ms < one.since_ms)
            || self.things.iter().any(|one| one.told_ms < one.since_ms)
        {
            return invalid("a last time before the first".into());
        }
        if self.things.iter().any(|one| one.what.trim().is_empty()) {
            return invalid("things: one without a word".into());
        }
        Ok(())
    }
}
