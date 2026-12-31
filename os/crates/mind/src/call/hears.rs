//! What the judge takes in of the hearing and the voice: each step of it out of `world/state` (`signals.steps`, contract 0.604),
//! the one place all programs go by. A stop, and a request, mustn't hang on that program alone: what a topic of theirs told and
//! the world didn't within [`Ears::waits_us`] is taken from there, each once whichever way it came, and said in the journal.
use super::{SUBSCRIBER, run::MOST_AT_ONCE};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{HearingHeard, HearingLine, HearingTurn, Step, VoiceState, WorldState, WorldSteps};
use serde::{Deserialize, de::DeserializeOwned};
use std::collections::VecDeque;
use std::time::Duration;

/// How many messages of a source are held, and of how many taken it is known when they were said.
const HELD_MOST: usize = 64;
/// How long the world has to tell what a source told. In a played night it was 94 ms behind at the most (31 Dec).
const WAITS_US: u64 = 150_000;
/// The same for how far the hearing has listened: the world tells it with whatever else it says, once a second at the least.
const HEARD_WAITS_US: u64 = 1_500_000;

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

/// One topic, both ways.
struct Ears<T> {
    source: Subscriber,
    waits_us: u64,
    /// What the source told and the world hasn't yet, each with when it was read.
    held: VecDeque<(u64, Step<T>)>,
    /// The newest step taken from the world.
    taken: u64,
    /// What was taken last, and when each of the last ones was said.
    last: Option<Step<T>>,
    had: VecDeque<u64>,
    /// What the world still has from before the judge began.
    past_us: u64,
    /// What there is to take now, oldest first.
    new: Vec<Step<T>>,
}

impl<T: DeserializeOwned + Clone + PartialEq> Ears<T> {
    fn on(
        bus: &Bus,
        (topic, type_name): (&str, &str),
        waits_us: u64,
        now_us: u64,
    ) -> std::io::Result<Self> {
        Ok(Self {
            source: bus.subscribe_typed(topic, SUBSCRIBER, type_name)?,
            waits_us,
            held: VecDeque::new(),
            taken: 0,
            last: None,
            had: VecDeque::new(),
            past_us: now_us,
            new: Vec::new(),
        })
    }

    fn take(&mut self, step: Step<T>) {
        if self.had.len() >= HELD_MOST {
            self.had.pop_front();
        }
        self.had.push_back(step.at_us);
        self.last = Some(step.clone());
        self.new.push(step);
    }

    /// Whether it says once more what was taken last.
    fn is_said_again(&self, step: &Step<T>) -> bool {
        (self.last.as_ref()).is_some_and(|last| last.boot == step.boot && last.it == step.it)
    }

    fn by_world(&mut self, steps: Vec<Step<T>>) {
        for step in steps {
            // One step said again is so still.
            let is_new = step.n > self.taken || step.n == self.taken && self.is_said_again(&step);
            self.taken = self.taken.max(step.n);
            if !is_new || step.at_us <= self.past_us || self.had.contains(&step.at_us) {
                continue;
            }
            self.held
                .retain(|(_, held)| held.at_us > step.at_us || held.it != step.it);
            self.take(step);
        }
    }

    /// Reads the source, and takes from it what the world is too late with, or everything where it is `silent`. How many the
    /// world was too late with.
    fn by_source(&mut self, silent: bool, now_us: u64, unreadable: &mut u64) -> usize {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.source.recv(Duration::ZERO) else {
                break;
            };
            let Ok(it) = message.parse::<T>() else {
                *unreadable += 1;
                continue;
            };
            let step = Step {
                n: 0,
                at_us: message.header.at_us,
                boot: message.header.boot,
                it,
            };
            if self.had.contains(&step.at_us) {
                continue;
            }
            if silent {
                self.take(step);
            } else if !self.is_said_again(&step) {
                self.held.push_back((now_us, step));
            }
        }
        let mut late = 0;
        while let Some((read_us, _)) = self.held.front()
            && (silent || now_us.saturating_sub(*read_us) > self.waits_us)
            && let Some((_, step)) = self.held.pop_front()
        {
            // How far it has listened is of the past once a later one was taken; and what was said again is the same.
            let is_past = self.waits_us > WAITS_US
                && (self.last.as_ref()).is_some_and(|last| last.at_us >= step.at_us);
            if !is_past && !self.is_said_again(&step) {
                late += 1;
                self.take(step);
            }
        }
        late
    }
}

pub(super) struct Hears {
    world: Subscriber,
    /// When the world last told of the hearing or the voice, and whether somebody listened then.
    told: Option<(u64, bool)>,
    /// It was silent at the last look.
    silent: bool,
    lines: Ears<HearingLine>,
    turns: Ears<HearingTurn>,
    heard: Ears<HearingHeard>,
    voice: Ears<VoiceState>,
}

impl Hears {
    pub(super) fn on(bus: &Bus, now_us: u64) -> std::io::Result<Self> {
        Ok(Self {
            world: bus.subscribe_typed(WorldState::TOPIC, SUBSCRIBER, WorldState::TYPE)?,
            told: None,
            silent: true,
            turns: Ears::on(
                bus,
                (HearingTurn::TOPIC, HearingTurn::TYPE),
                WAITS_US,
                now_us,
            )?,
            heard: Ears::on(
                bus,
                (HearingHeard::TOPIC, HearingHeard::TYPE),
                HEARD_WAITS_US,
                now_us,
            )?,
            voice: Ears::on(bus, (VoiceState::TOPIC, VoiceState::TYPE), WAITS_US, now_us)?,
            lines: Ears::on(
                bus,
                (HearingLine::TOPIC, HearingLine::TYPE),
                WAITS_US,
                now_us,
            )?,
        })
    }

    /// Takes in what was told since. How many there were, and how many that can't be read.
    pub(super) fn look(&mut self, now_us: u64) -> (u64, u64) {
        let mut unreadable = 0;
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.world.recv(Duration::ZERO) else {
                break;
            };
            if message.expired {
                continue;
            }
            let Ok(view) = message.parse::<View>() else {
                unreadable += 1;
                continue;
            };
            // An older `pai-world` tells no step, and nobody hears or speaks where a newer one has none.
            let steps = view.signals.map(|signals| signals.steps);
            let Some(steps) = steps.filter(|steps| !steps.is_empty()) else {
                continue;
            };
            self.told = Some((now_us, steps.heard.is_some()));
            self.lines.by_world(steps.lines);
            self.turns.by_world(steps.turns);
            self.heard.by_world(steps.heard.into_iter().collect());
            self.voice.by_world(steps.voice);
        }
        let lasts_us = WorldState::LASTS.as_micros() as u64;
        let silent = (self.told).is_none_or(|(at, _)| now_us.saturating_sub(at) > lasts_us);
        if silent != self.silent {
            eprintln!(
                "pai-call: {}",
                if silent {
                    "the world tells nothing: the hearing and the voice are taken from their own topics"
                } else {
                    "the hearing and the voice are taken from the world"
                }
            );
            self.silent = silent;
        }
        for (topic, late) in [
            (
                HearingLine::TOPIC,
                self.lines.by_source(silent, now_us, &mut unreadable),
            ),
            (
                HearingTurn::TOPIC,
                self.turns.by_source(silent, now_us, &mut unreadable),
            ),
            (
                HearingHeard::TOPIC,
                self.heard.by_source(silent, now_us, &mut unreadable),
            ),
            (
                VoiceState::TOPIC,
                self.voice.by_source(silent, now_us, &mut unreadable),
            ),
        ] {
            if late > 0 && !silent {
                eprintln!(
                    "pai-call: {topic}: {late} the world didn't tell in time, taken from there"
                );
            }
        }
        let new = self.lines.new.len()
            + self.turns.new.len()
            + self.heard.new.len()
            + self.voice.new.len();
        (new as u64, unreadable)
    }

    pub(super) fn lines(&mut self) -> Vec<Step<HearingLine>> {
        let mut new = std::mem::take(&mut self.lines.new);
        new.retain(|step| step.it.check().is_ok());
        new
    }

    pub(super) fn turns(&mut self) -> Vec<Step<HearingTurn>> {
        let mut new = std::mem::take(&mut self.turns.new);
        new.retain(|step| step.it.check().is_ok());
        new
    }

    pub(super) fn heard(&mut self) -> Vec<Step<HearingHeard>> {
        let mut new = std::mem::take(&mut self.heard.new);
        new.retain(|step| step.it.check().is_ok());
        new
    }

    pub(super) fn voice(&mut self) -> Vec<Step<VoiceState>> {
        std::mem::take(&mut self.voice.new)
    }

    /// Whether a line's own topic told something of it that the world hasn't yet: so far it isn't lost.
    pub(super) fn has_a_line_on_its_way(&self) -> bool {
        !self.lines.held.is_empty()
    }

    /// Whether nobody says any more how far they have listened.
    pub(super) fn nobody_listens(&mut self) -> bool {
        match self.told {
            Some((_, listens)) if !self.silent => !listens,
            _ => self.heard.source.source_gone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::now_us;
    use pai_bus::Publisher;
    use serde_json::json;

    const S: u64 = 1_000_000;

    /// A lamp's bus with the two ways a line can come.
    struct Desk {
        bus: Bus,
        hears: Hears,
        source: Publisher,
        world: Publisher,
        root: std::path::PathBuf,
    }

    fn line(words: &str) -> HearingLine {
        serde_json::from_value(
            json!({"line": "l-1", "final": false, "called": {"open": false},
            "start_us": 1, "words": words}),
        )
        .unwrap()
    }

    impl Desk {
        fn new(name: &str) -> Self {
            let root =
                std::path::PathBuf::from(format!("/tmp/phears-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let bus = Bus::new(&root).unwrap();
            let hears = Hears::on(&bus, now_us() - S).unwrap();
            let source = bus
                .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
                .unwrap();
            let world = bus
                .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
                .unwrap();
            Self {
                bus,
                hears,
                source,
                world,
                root,
            }
        }

        fn told(&mut self, at_us: u64, words: &str) {
            self.source.publish_json(at_us, &line(words)).unwrap();
        }

        /// The world with these lines in it, by number, when and words.
        fn world(&mut self, lines: &[(u64, u64, &str)]) {
            let steps = WorldSteps {
                lines: lines
                    .iter()
                    .map(|&(n, at_us, words)| Step {
                        n,
                        at_us,
                        boot: self.source.boot().into(),
                        it: line(words),
                    })
                    .collect(),
                ..WorldSteps::default()
            };
            let view = json!({"signals": {"steps": steps}});
            self.world.publish_json(now_us(), &view).unwrap();
        }

        fn words(&mut self, now_us: u64) -> Vec<String> {
            self.hears.look(now_us);
            let lines = self.hears.lines().into_iter();
            lines.map(|step| step.it.words.unwrap()).collect()
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_line_comes_once_by_the_world_and_its_own_topic_adds_none() {
        let mut desk = Desk::new("once");
        let t = now_us();
        desk.world(&[(7, t, "What")]);
        assert_eq!(desk.words(t), ["What"]);
        // Both are told of the next two, its own topic first, and each stands in several of the world's.
        desk.told(t + 1, "What time");
        assert!(desk.words(t + 1).is_empty(), "the world has yet to say it");
        desk.world(&[(7, t, "What"), (8, t + 1, "What time")]);
        desk.world(&[(8, t + 1, "What time"), (9, t + 2, "What time is it")]);
        desk.told(t + 2, "What time is it");
        assert_eq!(desk.words(t + 2), ["What time", "What time is it"]);
        assert!(desk.words(t + 3).is_empty());
        assert!(!desk.bus.publishers(HearingLine::TOPIC).unwrap().is_empty());
    }

    /// `pai-world` begins again in the middle of a request: what it had yet to say is taken from its topic, each once, and once it is
    /// back nothing is done a second time.
    #[test]
    fn while_the_world_is_silent_the_lamp_still_hears() {
        let mut desk = Desk::new("silent");
        let t = now_us();
        desk.world(&[(7, t, "What")]);
        desk.told(t, "What");
        assert_eq!(desk.words(t), ["What"]);
        desk.told(t + 1, "What time");
        assert!(desk.words(t + 1).is_empty());
        assert!(
            desk.words(t + WAITS_US).is_empty(),
            "the world may still say it"
        );
        assert!(desk.hears.has_a_line_on_its_way());
        assert_eq!(desk.words(t + WAITS_US + 2), ["What time"]);
        assert!(!desk.hears.has_a_line_on_its_way());
        // Late it tells it all the same.
        desk.world(&[(7, t, "What"), (8, t + 1, "What time")]);
        assert!(desk.words(t + S).is_empty());
        // Known to be silent, nothing waits for it.
        desk.told(t + 5 * S, "What time is it");
        assert_eq!(desk.words(t + 5 * S), ["What time is it"]);
        // Another start of it, which has the last of them too.
        desk.world(&[
            (1_000, t + 5 * S, "What time is it"),
            (1_001, t + 6 * S, "And"),
        ]);
        assert_eq!(desk.words(t + 6 * S), ["And"]);
        desk.told(t + 6 * S, "And");
        assert!(desk.words(t + 7 * S).is_empty());
    }

    /// The hearing says some lines again until they are had.
    #[test]
    fn what_is_said_again_is_taken_from_the_world_alone() {
        let mut desk = Desk::new("again");
        let t = now_us();
        desk.world(&[(7, t, "What")]);
        assert_eq!(desk.words(t), ["What"]);
        desk.told(t + S, "What");
        assert!(desk.words(t + S).is_empty());
        assert!(desk.words(t + 2 * S).is_empty());
        desk.world(&[(7, t + S, "What")]);
        assert_eq!(desk.words(t + 2 * S), ["What"]);
    }

    /// Said before the judge began, it was judged by the one before, or is told again.
    #[test]
    fn what_the_world_still_holds_from_before_it_began_is_no_news() {
        let mut desk = Desk::new("before");
        let t = now_us();
        desk.world(&[(7, t - 2 * S, "What"), (8, t, "What time")]);
        assert_eq!(desk.words(t), ["What time"]);
    }

    /// An older `pai-world` has no steps: the topics alone tell.
    #[test]
    fn a_world_without_steps_is_a_silent_one() {
        let mut desk = Desk::new("older");
        let t = now_us();
        desk.world(&[]);
        desk.told(t, "What");
        assert_eq!(desk.words(t), ["What"]);
    }
}
