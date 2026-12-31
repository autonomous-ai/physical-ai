//! What was said while `pai-world` was gone comes into it all the same (`world/missed`).
//!
//! The bus keeps nothing of an event: whoever wasn't listening does not get it. `pai-world` is gone for some two seconds when it is started again, and a line
//! that fell into them was in the world never, 8 times of 8 (#13331, 31 December 2026). Whoever says a thing therefore holds it until the world has read it,
//! which is some milliseconds, and says it to the world once more where that has begun anew before.
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// One thing that was said on its own topic and that `pai-world` can't have read there, as it was gone. `pai-world` alone reads it, as if it had come at `at_us`
/// where it belongs. On its own topic it isn't said again: memory, the app and the skills would take it for said twice. It has people's words in it, so it
/// stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]) and no skill is given it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Missed {
    /// Where it was said: one of [`Self::OF`].
    pub topic: String,
    /// When, on the lamp's clock.
    pub at_us: u64,
    /// The name its publisher had there, as in its messages' `boot`: whoever waits for a line's better words sees by it whether anybody is there to
    /// say them. Only of `hearing/line`, and absent from an older one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot: Option<String>,
    /// What was said there, whole.
    pub body: serde_json::Value,
}

impl Missed {
    pub const TYPE: &str = "pai_msgs/Missed";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "world/missed";
    /// The events that the world alone brings to the others, and nobody says a second time.
    pub const OF: [&str; 6] = [
        crate::HearingLine::TOPIC,
        crate::CallVerdict::TOPIC,
        crate::MindDecision::TOPIC,
        crate::SaidLine::TOPIC,
        crate::ActProgress::TOPIC,
        crate::LookFound::TOPIC,
    ];
    /// Those who say them: `pai-hear` what people said, `pai-speak` what the lamp said, `pai-thought` what its looks found, and `pai-act` the rest, which all comes by it.
    pub const WRITERS: &[Writer] = &[
        Writer::new("pai-hear.service", "pai"),
        Writer::new("pai-speak.service", "pai"),
        Writer::new("pai-act.service", "pai"),
        Writer::new("pai-thought.service", "root"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.at_us == 0 || !Self::OF.contains(&self.topic.as_str()) || !self.body.is_object() {
            return invalid("a time, a topic of an event and its message".into());
        }
        Ok(())
    }
}

/// What a program has said and `pai-world` may not have read yet.
///
/// The world reads all that waits for it and then says `world/state`. A state newer than a thing may still have been in the making as it was said; behind the
/// second one it has been read for certain, and is let go. So nothing is held for a time, and while the world is there nothing for longer than it takes to say
/// two states. What it reads and leaves out, a private line, it is not told again either.
#[derive(Debug, Default)]
pub struct Untaken {
    /// The oldest first, each with how many states of the same world came since.
    held: VecDeque<(Missed, u8)>,
    /// Which world the last state was of: a publisher's `boot`.
    world: Option<String>,
    /// When the first state of a world begun anew was made.
    anew_us: Option<u64>,
}

impl Untaken {
    /// While the world is gone for good: so many of the newest are held.
    pub const MOST: usize = 32;
    const READ_FOR_CERTAIN: u8 = 2;

    /// `body` was said on `topic` at `at_us`. It is given back where it is to be said to the world at once: one of the time in which it was gone, that is heard of only
    /// behind the first word of the next.
    #[must_use]
    pub fn said(&mut self, topic: &str, at_us: u64, body: serde_json::Value) -> Option<Missed> {
        self.said_by(topic, at_us, body, None)
    }

    /// [`Self::said`], by the publisher that is `boot` on `topic`: for `hearing/line`.
    #[must_use]
    pub fn said_by(
        &mut self,
        topic: &str,
        at_us: u64,
        body: serde_json::Value,
        boot: Option<&str>,
    ) -> Option<Missed> {
        let missed = Missed {
            topic: topic.to_owned(),
            at_us,
            boot: boot.map(str::to_owned),
            body,
        };
        if missed.check().is_err() {
            return None;
        }
        self.held.push_back((missed.clone(), 0));
        let old = self.held.len().saturating_sub(Self::MOST);
        self.held.drain(..old);
        (self.anew_us)
            .is_some_and(|anew| at_us <= anew)
            .then_some(missed)
    }

    /// Somebody shut its senses: nothing of before is held any more.
    pub fn shut(&mut self) {
        self.held.clear();
    }

    /// `world/state` came: of the world `boot`, made at `made_us`. `forgot_us` tells which forget it knows of, and is asked only where something is held: a state is
    /// large to read. What is to be said to it once more.
    pub fn world(
        &mut self,
        boot: &str,
        made_us: u64,
        forgot_us: impl FnOnce() -> Option<u64>,
    ) -> Vec<Missed> {
        let anew = self.world.as_deref().is_some_and(|known| known != boot);
        if self.world.as_deref() != Some(boot) {
            self.world = Some(boot.to_owned());
            self.anew_us = anew.then_some(made_us);
        }
        if self.held.is_empty() {
            return Vec::new();
        }
        let forgot_us = forgot_us();
        // Nothing that was forgotten is held, or said again.
        self.held
            .retain(|(missed, _)| forgot_us.is_none_or(|forgot| missed.at_us > forgot));
        if anew {
            // Said now, so it is read as any other: held until this world has said two states.
            for (_, states) in &mut self.held {
                *states = 0;
            }
            return self.held.iter().map(|(missed, _)| missed.clone()).collect();
        }
        for (missed, states) in &mut self.held {
            *states += u8::from(made_us > missed.at_us);
        }
        self.held
            .retain(|(_, states)| *states < Self::READ_FOR_CERTAIN);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LINE: &str = crate::SaidLine::TOPIC;

    fn said(held: &mut Untaken, at_us: u64) {
        let late = held.said(LINE, at_us, json!({"text": format!("{at_us}")}));
        assert!(late.is_none());
    }

    fn times(missed: &[Missed]) -> Vec<u64> {
        missed.iter().map(|one| one.at_us).collect()
    }

    /// It is let go behind the second state, and before that said again to a world begun anew, once.
    #[test]
    fn it_is_held_until_the_world_has_read_it_for_certain() {
        let mut held = Untaken::default();
        assert!(
            held.world("a", 5, || None).is_empty(),
            "the first it hears of"
        );
        said(&mut held, 10);
        // Made before it was said, in the making as it was said, and behind that.
        for made_us in [9, 11] {
            assert!(held.world("a", made_us, || None).is_empty());
            assert_eq!(held.held.len(), 1, "{made_us}");
        }
        assert!(held.world("a", 12, || None).is_empty());
        assert!(held.held.is_empty(), "read for certain");
        said(&mut held, 20);
        held.world("a", 21, || None);
        said(&mut held, 30);
        // Gone here. Both may have been missed.
        assert_eq!(times(&held.world("b", 40, || None)), [20, 30]);
        assert!(held.world("b", 41, || None).is_empty(), "said once");
        assert!(held.world("b", 42, || None).is_empty());
        assert!(held.held.is_empty());
    }

    /// The world ends again before it has said what it was told again: that is told to the next one.
    #[test]
    fn it_is_said_again_to_each_world_that_had_no_time_to_read_it() {
        let mut held = Untaken::default();
        held.world("a", 5, || None);
        said(&mut held, 10);
        assert_eq!(times(&held.world("b", 20, || None)), [10]);
        assert_eq!(times(&held.world("c", 30, || None)), [10]);
    }

    /// One of the gap that is read only behind the new world's first state goes to it at once; one said since the world hears itself.
    #[test]
    fn what_is_heard_of_late_is_said_to_it_at_once() {
        let mut held = Untaken::default();
        held.world("a", 5, || None);
        held.world("b", 20, || None);
        let late = held.said(LINE, 15, json!({"text": "late"}));
        assert_eq!(late.map(|late| late.at_us), Some(15));
        said(&mut held, 21);
        assert_eq!(held.held.len(), 2, "and held as any other");
    }

    #[test]
    fn what_was_forgotten_meanwhile_is_not_said_again() {
        let mut held = Untaken::default();
        held.world("a", 5, || None);
        said(&mut held, 10);
        said(&mut held, 20);
        assert_eq!(times(&held.world("b", 30, || Some(10))), [20]);
    }

    /// With no world at all the newest are held, and of a topic that isn't one of these nothing.
    #[test]
    fn it_holds_no_more_than_its_most() {
        let mut held = Untaken::default();
        held.world("a", 5, || None);
        for at_us in 1..=100 {
            said(&mut held, at_us * 10);
        }
        assert!(held.said("world/state", 2_000, json!({})).is_none());
        assert_eq!(held.held.len(), Untaken::MOST);
        let again = held.world("b", 2_000, || None);
        assert_eq!((again.len(), again[0].at_us), (Untaken::MOST, 690));
    }
}
