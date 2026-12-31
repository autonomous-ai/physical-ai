//! What the judge takes from the hearing and the voice, held against the same in `world/state` (contract 0.604), for as long
//! as both ways stand: the old one decides, and whatever differs is written down by topic and field, never a word of it.
use super::SUBSCRIBER;
use pai_bus::{Bus, Message, Subscriber};
use pai_msgs::{HearingHeard, HearingLine, HearingTurn, Step, VoiceState, WorldState, WorldSteps};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

/// How long one way may be behind the other: past it, what came by one alone won't come by the other.
const BEHIND_US: u64 = 1_000_000;
/// How often it is said how the two stand.
const SAID_US: u64 = 600_000_000;
/// The most differences written down between two such words: a fault in one field is one in each message.
const LINES_MOST: u32 = 20;

/// The steps alone, of all that `world/state` says.
#[derive(Deserialize)]
struct View {
    signals: Option<Signals>,
}

#[derive(Deserialize)]
struct Signals {
    #[serde(default)]
    steps: WorldSteps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Source,
    World,
}

/// One message that came by one way so far.
struct Waits {
    way: Way,
    topic: &'static str,
    /// Which message of its topic it is.
    key: String,
    said: serde_json::Value,
    came_us: u64,
}

#[derive(Default)]
pub(super) struct Stands {
    same: u32,
    others: u32,
    /// How much later each came by the world, below 0 where it came first.
    later_us: Vec<i64>,
}

pub(super) struct TwoWays {
    world: Option<Subscriber>,
    began_us: u64,
    waits: VecDeque<Waits>,
    /// The newest of each topic by its source, where the same is said again and again.
    newest: BTreeMap<&'static str, String>,
    /// The newest step taken from the world.
    taken: u64,
    stands: Stands,
    said_us: u64,
}

/// Which message it is: by when its writer said it, or, where the same is said again, by what it says.
fn key(topic: &str, at_us: u64, boot: &str, said: &serde_json::Value) -> String {
    if topic == HearingLine::TOPIC || topic == HearingHeard::TOPIC {
        format!("{boot} {at_us}")
    } else {
        format!("{boot} {said}")
    }
}

/// The fields in which the two differ, by name.
fn differ(one: &serde_json::Value, other: &serde_json::Value) -> Vec<String> {
    let none = serde_json::Map::new();
    let (one, other) = (
        one.as_object().unwrap_or(&none),
        other.as_object().unwrap_or(&none),
    );
    let mut names: Vec<String> = (one.keys().chain(other.keys()))
        .filter(|name| one.get(*name) != other.get(*name))
        .cloned()
        .collect();
    names.sort();
    names.dedup();
    names
}

impl TwoWays {
    pub(super) fn on(bus: &Bus, now_us: u64) -> std::io::Result<Self> {
        let world = bus.subscribe_typed(WorldState::TOPIC, SUBSCRIBER, WorldState::TYPE)?;
        Ok(Self {
            world: Some(world),
            ..Self::from(now_us)
        })
    }

    fn from(now_us: u64) -> Self {
        Self {
            world: None,
            began_us: now_us,
            waits: VecDeque::new(),
            newest: BTreeMap::new(),
            taken: 0,
            stands: Stands::default(),
            said_us: now_us,
        }
    }

    /// `it`, as its own topic told it.
    pub(super) fn told<T: Serialize>(
        &mut self,
        topic: &'static str,
        message: &Message,
        it: &T,
        now_us: u64,
    ) {
        let (at_us, boot) = (message.header.at_us, message.header.boot.as_str());
        self.of_source(topic, (at_us, boot), it, now_us);
    }

    fn of_source<T: Serialize>(
        &mut self,
        topic: &'static str,
        (at_us, boot): (u64, &str),
        it: &T,
        now_us: u64,
    ) {
        // What was kept from before is told by one way and not by the other.
        if at_us < self.began_us {
            return;
        }
        let Ok(said) = serde_json::to_value(it) else {
            return;
        };
        // Said again it is no step, but for how far the hearing has listened: that is one each time.
        let again = format!("{boot} {said}");
        if topic != HearingHeard::TOPIC && self.newest.get(topic) == Some(&again) {
            return;
        }
        self.newest.insert(topic, again);
        let key = key(topic, at_us, boot, &said);
        self.came(Way::Source, topic, key, said, now_us);
    }

    fn of_world<T: Serialize>(&mut self, topic: &'static str, steps: &[Step<T>], now_us: u64) {
        let taken = self.taken;
        for step in steps.iter().filter(|step| step.n > taken) {
            if step.at_us >= self.began_us
                && let Ok(said) = serde_json::to_value(&step.it)
            {
                let key = key(topic, step.at_us, &step.boot, &said);
                self.came(Way::World, topic, key, said, now_us);
            }
        }
    }

    fn steps(&mut self, steps: &WorldSteps, now_us: u64) {
        self.of_world(HearingLine::TOPIC, &steps.lines, now_us);
        self.of_world(HearingTurn::TOPIC, &steps.turns, now_us);
        self.of_world(HearingHeard::TOPIC, steps.heard.as_slice(), now_us);
        self.of_world(VoiceState::TOPIC, &steps.voice, now_us);
        let newest = [
            steps.lines.last().map(|step| step.n),
            steps.turns.last().map(|step| step.n),
            steps.heard.as_ref().map(|step| step.n),
            steps.voice.last().map(|step| step.n),
        ];
        self.taken = newest.into_iter().flatten().fold(self.taken, u64::max);
    }

    fn came(
        &mut self,
        way: Way,
        topic: &'static str,
        key: String,
        said: serde_json::Value,
        now_us: u64,
    ) {
        let other = self.waits.iter().position(|waits| {
            // One said again bears the later time where the world tells it only then.
            let is_it = waits.key == key || waits.said == said;
            waits.way != way && waits.topic == topic && is_it
        });
        let Some(other) = other.and_then(|at| self.waits.remove(at)) else {
            self.waits.push_back(Waits {
                way,
                topic,
                key,
                said,
                came_us: now_us,
            });
            return;
        };
        let apart = i64::try_from(now_us.saturating_sub(other.came_us)).unwrap_or(i64::MAX);
        let later = if way == Way::World { apart } else { -apart };
        self.stands.later_us.push(later);
        let names = differ(&said, &other.said);
        if names.is_empty() {
            self.stands.same += 1;
        } else {
            self.differs(topic, &format!("differs in {}", names.join(", ")));
        }
    }

    fn differs(&mut self, topic: &str, how: &str) {
        self.stands.others += 1;
        if self.stands.others <= LINES_MOST {
            eprintln!("pai-call: two ways: {topic} {how}");
        }
    }

    /// Reads the world, and says what came by one way alone.
    pub(super) fn look(&mut self, now_us: u64) {
        while let Some(Ok(Some(message))) =
            (self.world.as_mut()).map(|world| world.recv(Duration::ZERO))
        {
            if let Ok(View {
                signals: Some(said),
            }) = message.parse::<View>()
            {
                self.steps(&said.steps, now_us);
            }
        }
        let late = |waits: &Waits| now_us.saturating_sub(waits.came_us) > BEHIND_US;
        while self.waits.front().is_some_and(late)
            && let Some(waits) = self.waits.pop_front()
        {
            match waits.way {
                Way::World => self.differs(waits.topic, "came by the world alone"),
                // The world holds the last word alone on how far the hearing has listened.
                Way::Source if waits.topic == HearingHeard::TOPIC => {}
                Way::Source => {
                    let fields = differ(&waits.said, &serde_json::Value::Null).join(", ");
                    self.differs(
                        waits.topic,
                        &format!("never came by the world, with {fields}"),
                    );
                }
            }
        }
        if now_us.saturating_sub(self.said_us) >= SAID_US {
            self.said_us = now_us;
            let mut stands = std::mem::take(&mut self.stands);
            stands.later_us.sort_unstable();
            let ms = |us: Option<&i64>| us.map_or(0.0, |us| *us as f64 / 1_000.0);
            let later = &stands.later_us;
            eprintln!(
                "pai-call: two ways: {} the same, {} not; by the world {:.1} ms later in the middle, {:.1} at the most",
                stands.same,
                stands.others,
                ms(later.get(later.len() / 2)),
                ms(later.last())
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{TurnState, Voice};
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn line(words: &str, sure: Option<u8>) -> HearingLine {
        serde_json::from_value(
            json!({"line": "l-1", "final": false, "called": {"open": false},
            "start_us": S, "words": words, "person_sure": sure}),
        )
        .unwrap()
    }

    fn step<T>(n: u64, at_us: u64, it: T) -> Step<T> {
        Step {
            n,
            at_us,
            boot: "ear-1".into(),
            it,
        }
    }

    fn lines(steps: Vec<Step<HearingLine>>) -> WorldSteps {
        WorldSteps {
            lines: steps,
            ..WorldSteps::default()
        }
    }

    #[test]
    fn what_comes_by_both_ways_is_the_same_whichever_comes_first() {
        let mut ways = TwoWays::from(S);
        let (one, two) = (line("What", None), line("What time", None));
        ways.of_source(HearingLine::TOPIC, (2 * S, "ear-1"), &one, 2 * S);
        let steps = lines(vec![
            step(1, 2 * S, one.clone()),
            step(2, 2 * S + 9, two.clone()),
        ]);
        ways.steps(&steps, 2 * S + 4_000);
        // Each step stands in several snapshots.
        ways.steps(&steps, 2 * S + 5_000);
        ways.of_source(
            HearingLine::TOPIC,
            (2 * S + 9, "ear-1"),
            &two,
            2 * S + 6_000,
        );
        assert_eq!((ways.stands.same, ways.stands.others), (2, 0));
        assert_eq!(ways.stands.later_us, [4_000, -2_000]);
        ways.look(9 * S);
        assert_eq!(ways.stands.others, 0);
    }

    #[test]
    fn a_field_that_got_lost_and_a_message_that_never_came_are_told_apart() {
        let mut ways = TwoWays::from(S);
        ways.of_source(
            HearingLine::TOPIC,
            (2 * S, "ear-1"),
            &line("What", Some(9)),
            2 * S,
        );
        ways.steps(&lines(vec![step(1, 2 * S, line("What", None))]), 2 * S);
        assert_eq!((ways.stands.same, ways.stands.others), (0, 1));
        ways.of_source(
            HearingLine::TOPIC,
            (3 * S, "ear-1"),
            &line("What", None),
            3 * S,
        );
        ways.look(3 * S + BEHIND_US);
        assert_eq!(ways.stands.others, 1, "it may come yet");
        ways.look(3 * S + BEHIND_US + 1);
        assert_eq!(ways.stands.others, 2);
        // From before it listened.
        ways.of_source(
            HearingLine::TOPIC,
            (S - 1, "ear-1"),
            &line("What", None),
            5 * S,
        );
        assert!(ways.waits.is_empty());
        let (one, other) = (line("What", Some(9)), line("What time", None));
        let value = |line: &HearingLine| serde_json::to_value(line).unwrap();
        assert_eq!(
            differ(&value(&one), &value(&other)),
            ["person_sure", "words"]
        );
    }

    #[test]
    fn what_is_said_again_and_again_is_one_step() {
        let mut ways = TwoWays::from(S);
        let speaks = VoiceState::of(Voice::Speaking);
        let turn = HearingTurn {
            line: "l-1".into(),
            state: TurnState::Speaking,
            since_us: 2 * S,
            request: None,
            words: None,
            began_after: false,
        };
        for at in [2 * S, 2 * S + 100_000, 2 * S + 200_000] {
            ways.of_source(VoiceState::TOPIC, (at, "ear-1"), &speaks, at);
            ways.of_source(HearingTurn::TOPIC, (at, "ear-1"), &turn, at);
        }
        let steps = WorldSteps {
            turns: vec![step(1, 2 * S + 200_000, turn)],
            voice: vec![step(2, 2 * S + 200_000, speaks)],
            ..WorldSteps::default()
        };
        ways.steps(&steps, 2 * S + 200_000);
        ways.look(9 * S);
        assert_eq!((ways.stands.same, ways.stands.others), (2, 0));
        // How far it has listened: the world holds the last alone.
        for at in [10 * S, 10 * S + 100_000] {
            let heard = HearingHeard {
                until_us: at,
                line: None,
            };
            ways.of_source(HearingHeard::TOPIC, (at, "ear-1"), &heard, at);
        }
        ways.look(20 * S);
        assert_eq!(ways.stands.others, 0);
        // And no further than before, said once more: the world tells each as a step of its own.
        let still = HearingHeard {
            until_us: 21 * S,
            line: None,
        };
        for (n, at) in [(3, 21 * S), (4, 21 * S + 100_000)] {
            ways.of_source(HearingHeard::TOPIC, (at, "ear-1"), &still, at);
            let steps = WorldSteps {
                heard: Some(step(n, at, still.clone())),
                ..WorldSteps::default()
            };
            ways.steps(&steps, at);
        }
        ways.look(30 * S);
        assert_eq!((ways.stands.same, ways.stands.others), (4, 0));
    }
}
