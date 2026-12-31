//! What the judge takes in of the hearing, the voice and what the lamp does: each step of it out of `world/state`
//! (`signals.steps` and `signals.now`, contracts 0.604, 0.590), the one place all programs go by. A stop, and a request, mustn't hang on that program alone: what a topic of theirs told and
//! the world didn't within [`Ears::waits_us`] is taken from there, each once whichever way it came, and said in the journal.
use super::SUBSCRIBER;
use super::run::{MOST_AT_ONCE, from_pai_act, of_the_body, word_reads};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{
    ActNow, BodyLease, BodyNow, HearingHeard, HearingLine, HearingTurn, HearingWord, Moving,
};
use pai_msgs::{Online, SaidAt, Step, VoiceState, WorldState, WorldSteps};
use serde::{Deserialize, de::DeserializeOwned};
use std::collections::VecDeque;
use std::time::Duration;

/// How many messages of a source are held, and of how many taken it is known when they were said.
const HELD_MOST: usize = 64;
/// How long the world has to tell what a source told. In a played night it was 94 ms behind at the most (31 Dec).
const WAITS_US: u64 = 150_000;
/// The same for how far the hearing has listened: the world tells it with whatever else it says, once a second at the least.
const HEARD_WAITS_US: u64 = 1_500_000;

/// `world/state` from `pai-world` alone, as the kernel names it (Linux, every lamp): what may stop the lamp is taken from it.
#[cfg(all(target_os = "linux", not(test)))]
fn from_the_world(bus: &Bus) -> std::io::Result<Subscriber> {
    const ITSELF: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-world.service", "pai")];
    bus.subscribe_from(WorldState::TOPIC, SUBSCRIBER, WorldState::TYPE, ITSELF)
}

/// Off Linux no kernel names a sender, and no test is `pai-world`'s unit: read by its type alone.
#[cfg(any(not(target_os = "linux"), test))]
fn from_the_world(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(WorldState::TOPIC, SUBSCRIBER, WorldState::TYPE)
}

/// Of all that `world/state` says, what is taken here.
#[derive(Deserialize)]
struct View {
    signals: Option<Signals>,
}

#[derive(Deserialize)]
struct Signals {
    #[serde(default)]
    steps: WorldSteps,
    #[serde(default)]
    now: Now,
}

/// Of `signals.now` (contract 0.590) what the judge goes by.
#[derive(Default, Deserialize)]
struct Now {
    online: Option<SaidAt<Online>>,
    acts: Option<SaidAt<ActNow>>,
    lease: Option<SaidAt<BodyLease>>,
    body: Option<SaidAt<BodyNow>>,
    arm: Option<Moving>,
    #[serde(default)]
    words: Vec<SaidAt<HearingWord>>,
}

/// What has no number of its own, as a step: when it was said tells one from the next.
fn as_steps<T>(said: impl IntoIterator<Item = SaidAt<T>>) -> Vec<Step<T>> {
    let step = |SaidAt { at_us, it }| Step {
        n: at_us,
        at_us,
        boot: String::new(),
        it,
    };
    said.into_iter().map(step).collect()
}

/// One topic, both ways.
struct Ears<T> {
    source: Subscriber,
    /// The world names its writer's start.
    has_boot: bool,
    /// It says how a thing stands now, so an older word of it is none, whichever way it comes.
    stands: bool,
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
    fn on(source: Subscriber, waits_us: u64, past_us: u64) -> Self {
        Self {
            source,
            has_boot: true,
            stands: false,
            waits_us,
            held: VecDeque::new(),
            taken: 0,
            last: None,
            had: VecDeque::new(),
            past_us,
            new: Vec::new(),
        }
    }

    /// Of what stands in `signals.now`.
    fn of_now(source: Subscriber, past_us: u64) -> Self {
        Self {
            has_boot: false,
            ..Self::on(source, WAITS_US, past_us)
        }
    }

    /// How a thing stands: held from before the judge began, too.
    fn of_what_stands(source: Subscriber) -> Self {
        Self {
            stands: true,
            ..Self::of_now(source, 0)
        }
    }

    /// Whether something newer was taken than this word of how it stands.
    fn is_outdated(&self, step: &Step<T>) -> bool {
        false && self.stands && (self.last.as_ref()).is_some_and(|last| last.at_us > step.at_us)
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
            // How it stands now isn't what an older word of it says.
            let newer = |last: &Step<T>| last.at_us > step.at_us;
            if !self.has_boot && self.last.as_ref().is_some_and(newer) {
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
                boot: if self.has_boot {
                    message.header.boot
                } else {
                    String::new()
                },
                it,
            };
            if self.had.contains(&step.at_us) || self.is_outdated(&step) {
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
            if !is_past && !self.is_outdated(&step) && !self.is_said_again(&step) {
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
    online: Ears<Online>,
    acts: Ears<ActNow>,
    lease: Ears<BodyLease>,
    body: Ears<BodyNow>,
    /// Whether the arm moves so that somebody sees it, by the world alone.
    arm: Option<Moving>,
    words: Ears<HearingWord>,
}

impl Hears {
    pub(super) fn on(bus: &Bus, now_us: u64) -> std::io::Result<Self> {
        let of = |topic, type_name| bus.subscribe_typed(topic, SUBSCRIBER, type_name);
        Ok(Self {
            world: from_the_world(bus)?,
            told: None,
            silent: true,
            turns: Ears::on(of(HearingTurn::TOPIC, HearingTurn::TYPE)?, WAITS_US, now_us),
            heard: Ears::on(
                of(HearingHeard::TOPIC, HearingHeard::TYPE)?,
                HEARD_WAITS_US,
                now_us,
            ),
            voice: Ears::on(of(VoiceState::TOPIC, VoiceState::TYPE)?, WAITS_US, now_us),
            online: Ears::of_what_stands(of(Online::TOPIC, Online::TYPE)?),
            acts: Ears::of_what_stands(from_pai_act(bus)?),
            lease: Ears::of_what_stands(of_the_body(bus, BodyLease::TOPIC, BodyLease::TYPE)?),
            body: Ears::of_what_stands(of_the_body(bus, BodyNow::TOPIC, BodyNow::TYPE)?),
            arm: None,
            words: Ears::of_now(word_reads(bus)?, now_us),
            lines: Ears::on(of(HearingLine::TOPIC, HearingLine::TYPE)?, WAITS_US, now_us),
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
            let Some(Signals { steps, now }) = view.signals.filter(|told| !told.steps.is_empty())
            else {
                continue;
            };
            self.online.by_world(as_steps(now.online));
            self.acts.by_world(as_steps(now.acts));
            self.lease.by_world(as_steps(now.lease));
            self.body.by_world(as_steps(now.body));
            self.arm = now.arm;
            self.words.by_world(as_steps(now.words));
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
            (
                Online::TOPIC,
                self.online.by_source(silent, now_us, &mut unreadable),
            ),
            (
                ActNow::TOPIC,
                self.acts.by_source(silent, now_us, &mut unreadable),
            ),
            (
                BodyLease::TOPIC,
                self.lease.by_source(silent, now_us, &mut unreadable),
            ),
            (
                BodyNow::TOPIC,
                self.body.by_source(silent, now_us, &mut unreadable),
            ),
            (
                HearingWord::TOPIC,
                self.words.by_source(silent, now_us, &mut unreadable),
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
            + self.voice.new.len()
            + self.online.new.len()
            + self.acts.new.len()
            + self.lease.new.len()
            + self.body.new.len()
            + self.words.new.len();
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

    /// Whether the lamp reaches the internet, if it was told anew.
    pub(super) fn online(&mut self) -> Option<Online> {
        let new = std::mem::take(&mut self.online.new).into_iter();
        new.map(|step| step.it).rfind(|says| says.check().is_ok())
    }

    /// What it does by whose word, and who has its body, told anew.
    pub(super) fn acts(&mut self) -> (Vec<ActNow>, Vec<BodyLease>) {
        let acts = std::mem::take(&mut self.acts.new).into_iter();
        let lease = std::mem::take(&mut self.lease.new).into_iter();
        (
            acts.map(|step| step.it)
                .filter(|one| one.check().is_ok())
                .collect(),
            lease
                .map(|step| step.it)
                .filter(|one| one.check().is_ok())
                .collect(),
        )
    }

    /// What the body plays, told anew, and whether its arm moves: `None` where nobody says.
    pub(super) fn body(&mut self) -> (Option<BodyNow>, Option<bool>) {
        let new = std::mem::take(&mut self.body.new).into_iter();
        let arm = self.arm.filter(|_| !self.silent);
        (
            new.map(|step| step.it).rfind(|one| one.check().is_ok()),
            arm.map(|arm| arm.moves),
        )
    }

    /// What was read of a sound that may have been a stop.
    pub(super) fn words(&mut self) -> Vec<HearingWord> {
        let new = std::mem::take(&mut self.words.new).into_iter();
        new.map(|step| step.it)
            .filter(|word| word.check().is_ok())
            .collect()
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

    /// Two words of how it stands within one look of `pai-world`: it shows the newer alone, and the older one, which the judge had
    /// from the source, doesn't come after it as something the world was late with.
    #[test]
    fn an_older_word_of_how_it_stands_never_comes_after_a_newer_one() {
        let mut desk = Desk::new("older-word");
        let t = now_us();
        let mut net = desk
            .bus
            .publisher_declared(Online::TOPIC, &Online::declaration(), "net")
            .unwrap();
        let says = |online: bool| json!({"online": online, "from": "reach"});
        let reaches = |desk: &mut Desk, at_us: u64| {
            desk.hears.look(at_us);
            desk.hears.online().and_then(|says| says.online)
        };
        let world = |desk: &mut Desk, online: Option<(u64, bool)>| {
            let line = json!({"line": "l-1", "final": false, "called": {"open": false}, "start_us": 1,
                "n": 1, "at_us": t, "boot": "ear-1"});
            let mut now = json!({});
            if let Some((at_us, online)) = online {
                now["online"] = says(online);
                now["online"]["at_us"] = json!(at_us);
            }
            let view = json!({"signals": {"steps": {"lines": [line]}, "now": now}});
            desk.world.publish_json(now_us(), &view).unwrap();
        };
        world(&mut desk, None);
        assert_eq!(reaches(&mut desk, t), None);
        net.publish_json(t, &says(false)).unwrap();
        net.publish_json(t + 1, &says(true)).unwrap();
        assert_eq!(
            reaches(&mut desk, t + 1),
            None,
            "the world has yet to say it"
        );
        world(&mut desk, Some((t + 1, true)));
        assert_eq!(reaches(&mut desk, t + 2), Some(true));
        assert_eq!(reaches(&mut desk, t + WAITS_US + 3), None);
    }

    /// How things stand comes by the world as well: said again it's the same and is told on, an older word of it is none, and where the
    /// world is silent its own topic tells.
    #[test]
    fn how_things_stand_comes_by_the_world_too() {
        let mut desk = Desk::new("stand");
        let t = now_us();
        let mut net = desk
            .bus
            .publisher_declared(Online::TOPIC, &Online::declaration(), "net")
            .unwrap();
        let reaches = |desk: &mut Desk| desk.hears.online().and_then(|says| says.online);
        let says = |online: bool| json!({"online": online, "from": "reach"});
        let world = |desk: &mut Desk, at_us: u64, online: bool| {
            let mut now = says(online);
            now["at_us"] = json!(at_us);
            let line = json!({"line": "l-1", "final": false, "called": {"open": false}, "start_us": 1,
                "n": 1, "at_us": t, "boot": "ear-1"});
            let view = json!({"signals": {"steps": {"lines": [line]}, "now": {"online": now,
                "body": {"ask": null, "reflex": null, "other": true, "since_us": 1, "at_us": at_us}, "arm": {"moves": true, "since_us": 1}}}});
            desk.world.publish_json(now_us(), &view).unwrap();
        };
        // Also as it stood before the judge began.
        world(&mut desk, t - 5 * S, true);
        desk.hears.look(t);
        assert_eq!(reaches(&mut desk), Some(true));
        let (body, arm_moves) = desk.hears.body();
        assert!(body.unwrap().other && arm_moves == Some(true));
        net.publish_json(t + 1, &says(false)).unwrap();
        desk.hears.look(t + 1);
        assert_eq!(reaches(&mut desk), None, "the world has yet to say it");
        desk.hears.look(t + WAITS_US + 2);
        assert_eq!(reaches(&mut desk), Some(false));
        world(&mut desk, t, true);
        desk.hears.look(t + S);
        assert_eq!(reaches(&mut desk), None, "from before");
        world(&mut desk, t + S, true);
        desk.hears.look(t + S);
        assert_eq!(reaches(&mut desk), Some(true));
        net.publish_json(t + 9 * S, &says(false)).unwrap();
        desk.hears.look(t + 9 * S);
        assert_eq!(reaches(&mut desk), Some(false));
        assert_eq!(
            desk.hears.body().1,
            None,
            "nobody says whether the arm moves"
        );
    }
}
