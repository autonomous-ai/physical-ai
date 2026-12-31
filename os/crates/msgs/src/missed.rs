//! What was said while `pai-world` was gone comes into it all the same (`world/missed`).
//!
//! The bus keeps nothing of an event: whoever wasn't listening does not get it. `pai-world` is gone for some two seconds when it is started again, and a line
//! that fell into them was in the world never, 8 times of 8 (#13331, 31 December 2026). Whoever says a thing therefore holds it until the world has read it,
//! which is some milliseconds, and says it to the world once more where that has begun anew before.
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Publisher, Writer};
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
    /// What was said there, whole.
    pub body: serde_json::Value,
    /// Which start of its writer said it there, for whoever takes it as that writer's next step ([`crate::Step::boot`]). Absent where nobody goes by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot: Option<String>,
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
    /// [`Missed::boot`] of all that is held.
    boot: Option<String>,
    /// What didn't get through to it, by topic and time: its queue was full, as all that was said in the gap comes at once ([`Self::say`]).
    owed: Vec<(String, u64)>,
    /// How many were owed the time before, and how often in a row it wasn't fewer.
    owed_before: usize,
    none_taken: u8,
}

impl Untaken {
    /// While the world is gone for good: so many of the newest are held.
    pub const MOST: usize = 32;
    const READ_FOR_CERTAIN: u8 = 2;

    /// For who says it with a publisher whose `boot` this is, and whose lines are steps.
    pub fn of(boot: &str) -> Self {
        Self {
            boot: Some(boot.to_owned()),
            ..Self::default()
        }
    }

    /// `body` was said on `topic` at `at_us`. It is given back where it is to be said to the world at once: one of the time in which it was gone, that is heard of only
    /// behind the first word of the next.
    #[must_use]
    pub fn said(&mut self, topic: &str, at_us: u64, body: serde_json::Value) -> Option<Missed> {
        let missed = Missed {
            topic: topic.to_owned(),
            at_us,
            body,
            boot: self.boot.clone(),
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

    /// Says `missed` on `world/missed`. What isn't taken there is given back once more with the next `world/state`: by then the world has read all that
    /// waited for it, so there is room again.
    pub fn say(
        &mut self,
        world: &mut Publisher,
        now_us: u64,
        missed: impl IntoIterator<Item = Missed>,
    ) -> std::io::Result<()> {
        let mut said = Ok(());
        for missed in missed {
            match world.publish_json(now_us, &missed) {
                Ok(told) if told.dropped > 0 => self.owed.push((missed.topic, missed.at_us)),
                Ok(_) => {}
                Err(error) => said = Err(error),
            }
        }
        said
    }

    /// What is owed and still held. Another sender may have filled the queue before this one, so none getting through once says little. Does none for as long
    /// as it takes the world to read for certain, it isn't the world whose queue is full.
    fn owed(&mut self) -> Vec<Missed> {
        let owed = std::mem::take(&mut self.owed);
        let none_taken = !owed.is_empty() && owed.len() >= self.owed_before;
        self.none_taken = if none_taken { self.none_taken + 1 } else { 0 };
        if owed.is_empty() || self.none_taken > Self::READ_FOR_CERTAIN {
            return Vec::new();
        }
        self.owed_before = owed.len();
        let is_owed = |missed: &Missed| {
            (owed.iter()).any(|(topic, at_us)| *topic == missed.topic && *at_us == missed.at_us)
        };
        let owed = self.held.iter_mut().filter(|(missed, _)| is_owed(missed));
        owed.map(|(missed, states)| {
            *states = 0;
            missed.clone()
        })
        .collect()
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
            self.owed.clear();
            (self.owed_before, self.none_taken) = (self.held.len(), 0);
            return self.held.iter().map(|(missed, _)| missed.clone()).collect();
        }
        let owed = self.owed();
        for (missed, states) in &mut self.held {
            *states += u8::from(made_us > missed.at_us);
        }
        self.held
            .retain(|(_, states)| *states < Self::READ_FOR_CERTAIN);
        owed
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

    /// More falls into the gap than the world's queue takes at once: what found no room is said again with each state, until all of it is there. A listener
    /// that never reads has it said some times more and then no oftener.
    #[test]
    fn what_found_no_room_is_said_again_until_it_is_there() {
        use pai_bus::Bus;
        use std::time::Duration;
        let root = std::path::PathBuf::from(format!("/tmp/pms-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out =
            (bus.publisher_declared(Missed::TOPIC, &Missed::declaration(), "test")).unwrap();
        // Long ones, so that a queue is full before all of them are in it.
        let gap = |held: &mut Untaken| {
            for at_us in 10..42 {
                let line = json!({"text": "la ".repeat(6_000)});
                assert!(held.said(LINE, at_us, line).is_none());
            }
        };
        for reads in [true, false] {
            let mut world = bus.subscribe(Missed::TOPIC, "world").unwrap();
            let mut held = Untaken::default();
            held.world("a", 5, || None);
            gap(&mut held);
            let (mut came, mut rounds) = (std::collections::BTreeSet::new(), 0);
            for made_us in 100..140 {
                let missed = held.world("b", made_us, || None);
                if missed.is_empty() {
                    break;
                }
                rounds += 1;
                held.say(&mut out, made_us, missed).unwrap();
                while reads && let Some(one) = world.recv(Duration::ZERO).unwrap() {
                    came.insert(one.parse::<Missed>().unwrap().at_us);
                }
            }
            assert!(
                rounds > 1,
                "the queue took all of it at once: it shows nothing"
            );
            if reads {
                assert_eq!(came.len(), 32, "in {rounds} rounds");
            } else {
                assert!(rounds <= 5, "{rounds} rounds for one that never reads");
            }
        }
        // One line alone, behind another's burst that has filled the queue: there once the world has read that.
        let mut world = bus.subscribe(Missed::TOPIC, "world").unwrap();
        for words in [6_000, 100, 1] {
            let full = json!({"topic": LINE, "at_us": 1, "body": {"text": "la ".repeat(words)}});
            while out.publish_json(100, &full).unwrap().dropped == 0 {}
        }
        let mut held = Untaken::default();
        held.world("a", 5, || None);
        said(&mut held, 50);
        let mut came = false;
        for made_us in 100..104 {
            let missed = held.world("b", made_us, || None);
            held.say(&mut out, made_us, missed).unwrap();
            while let Some(one) = world.recv(Duration::ZERO).unwrap() {
                came |= one.parse::<Missed>().unwrap().at_us == 50;
            }
        }
        assert!(came);
        let _ = std::fs::remove_dir_all(&root);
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
