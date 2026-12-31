//! What the judge takes in of the hearing and the voice: each step of it out of `world/state` (`signals.steps`, contract 0.604),
//! the one place all programs go by. While the world says nothing, their own topics tell it: the lamp isn't deaf to a request
//! for as long as `pai-world` begins again. Never both: what was taken one way isn't taken the other.
use super::{SUBSCRIBER, run::MOST_AT_ONCE};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{HearingHeard, HearingLine, HearingTurn, Step, VoiceState, WorldState, WorldSteps};
use serde::{Deserialize, de::DeserializeOwned};
use std::collections::VecDeque;
use std::time::Duration;

/// How many messages of a source are held while the world tells: more than come in the time after which it is silent, but for
/// a turn said again.
const HELD_MOST: usize = 128;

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
    /// What the source told lately, for when the world falls silent.
    held: VecDeque<Step<T>>,
    /// The newest step taken from the world.
    taken: u64,
    /// When the newest one taken was said, whichever way it came.
    last_us: u64,
    /// What was said by then the world may still tell, and it is taken already, or from before the judge began.
    past_us: u64,
    /// What there is to take now, oldest first.
    new: Vec<Step<T>>,
}

impl<T: DeserializeOwned + Clone> Ears<T> {
    fn on(bus: &Bus, topic: &str, type_name: &str, now_us: u64) -> std::io::Result<Self> {
        Ok(Self {
            source: bus.subscribe_typed(topic, SUBSCRIBER, type_name)?,
            held: VecDeque::new(),
            taken: 0,
            last_us: 0,
            past_us: now_us,
            new: Vec::new(),
        })
    }

    fn take(&mut self, step: Step<T>) {
        self.last_us = self.last_us.max(step.at_us);
        self.new.push(step);
    }

    fn by_world(&mut self, steps: Vec<Step<T>>) {
        for step in steps {
            // One step said again is so still.
            let is_new = step.n > self.taken || step.n == self.taken && step.at_us > self.last_us;
            if is_new && step.at_us > self.past_us {
                self.taken = step.n;
                self.take(step);
            }
        }
    }

    /// Reads the source, and goes by it where the world is silent.
    fn by_source(&mut self, silent: bool, unreadable: &mut u64) {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.source.recv(Duration::ZERO) else {
                break;
            };
            match message.parse::<T>() {
                Ok(it) => self.held.push_back(Step {
                    n: 0,
                    at_us: message.header.at_us,
                    boot: message.header.boot,
                    it,
                }),
                Err(_) => *unreadable += 1,
            }
            if self.held.len() > HELD_MOST {
                self.held.pop_front();
            }
        }
        if silent {
            let since_us = self.last_us;
            for step in std::mem::take(&mut self.held) {
                if step.at_us > since_us {
                    self.take(step);
                }
            }
            self.past_us = self.past_us.max(self.last_us);
        }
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
            turns: Ears::on(bus, HearingTurn::TOPIC, HearingTurn::TYPE, now_us)?,
            heard: Ears::on(bus, HearingHeard::TOPIC, HearingHeard::TYPE, now_us)?,
            voice: Ears::on(bus, VoiceState::TOPIC, VoiceState::TYPE, now_us)?,
            lines: Ears::on(bus, HearingLine::TOPIC, HearingLine::TYPE, now_us)?,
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
                    "the world says nothing: the hearing and the voice are taken from their own topics"
                } else {
                    "the hearing and the voice are taken from the world"
                }
            );
            self.silent = silent;
        }
        self.lines.by_source(silent, &mut unreadable);
        self.turns.by_source(silent, &mut unreadable);
        self.heard.by_source(silent, &mut unreadable);
        self.voice.by_source(silent, &mut unreadable);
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
                    .map(|&(n, at_us, words)| step(n, at_us, words))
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

    fn step(n: u64, at_us: u64, words: &str) -> Step<HearingLine> {
        Step {
            n,
            at_us,
            boot: "ear-1".into(),
            it: line(words),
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
        assert!(
            desk.words(t + 2 * S).is_empty(),
            "the world may still say it"
        );
        assert_eq!(desk.words(t + 3 * S + 1), ["What time"]);
        desk.told(t + 4 * S, "What time is it");
        assert_eq!(desk.words(t + 4 * S), ["What time is it"]);
        // Another start of it, which has the last of them too.
        desk.world(&[
            (1_000, t + 4 * S, "What time is it"),
            (1_001, t + 5 * S, "And"),
        ]);
        assert_eq!(desk.words(t + 5 * S), ["And"]);
        desk.told(t + 5 * S, "And");
        assert!(desk.words(t + 5 * S + 1).is_empty());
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
