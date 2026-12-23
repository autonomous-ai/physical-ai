//! Awake or asleep, and the feeling held: `thought/state` and `thought/mood`.
//!
//! One rule, with no clock and no model (the product owner's, 23 Dec 2026): someone seen or
//! heard keeps the lamp awake; after [`SLEEP_AFTER_US`] of nobody it sleeps; someone who comes,
//! its name, a touch or a reminder that comes due wakes it. It has a thread of its own, so it
//! holds with no model and no network, and while the stream waits on an answer.
use crate::Failed;
use pai_bus::{Bus, Message, Subscriber};
use pai_msgs::{
    FeltKind, HearingLine, NameHeard, ScheduleDue, ThoughtMood, ThoughtState, ThoughtStep, Voice,
    VoiceState, WorldEvent, WorldEventKind, WorldState,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// Nobody seen or heard for this long, and it sleeps, at any hour.
pub const SLEEP_AFTER_US: u64 = 15 * 60 * 1_000_000;
/// A feeling goes this long after a step last named it.
pub const FELT_HOLD_US: u64 = 90_000_000;
/// The least a feeling stays before another takes its place: the head comes into one and goes
/// from it over about two seconds each, so names that change each step would leave it bobbing.
pub const FELT_STAYS_US: u64 = 30_000_000;
/// The least sure `pai-name` is for its word to be the lamp's name.
const NAME_SCORE: f32 = 0.9;
const TICK: Duration = Duration::from_millis(50);
const SAY_EVERY_US: u64 = 1_000_000;
const MOST_AT_ONCE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    kind: FeltKind,
    since_us: u64,
    until_us: u64,
}

/// The rule, on times it is given.
#[derive(Debug)]
pub struct Rest {
    asleep: bool,
    since_us: u64,
    /// When someone was last seen or heard, or woke it.
    around_us: u64,
    held: Option<Held>,
    felt_since_us: u64,
}

impl Rest {
    /// It starts awake: a restart in the middle of a talk never bows.
    pub fn new(now_us: u64) -> Self {
        Self {
            asleep: false,
            since_us: now_us,
            around_us: now_us,
            held: None,
            felt_since_us: now_us,
        }
    }

    pub fn asleep(&self) -> bool {
        self.asleep
    }

    /// Someone in view: it is awake while they are.
    pub fn seen(&mut self, now_us: u64) {
        self.wake(now_us);
    }

    /// Someone's words: they keep it awake and wake nothing, so a voice in the next room leaves
    /// it asleep.
    pub fn heard(&mut self, now_us: u64) {
        if !self.asleep {
            self.around_us = now_us;
        }
    }

    /// Its name, a touch, or a reminder come due.
    pub fn wake(&mut self, now_us: u64) {
        if self.asleep {
            self.asleep = false;
            self.since_us = now_us;
        }
        self.around_us = now_us;
    }

    /// The feeling a step named. A name only: it is nobody around, and none is taken asleep.
    pub fn named(&mut self, kind: FeltKind, now_us: u64) {
        if self.asleep {
            return;
        }
        let until_us = now_us.saturating_add(FELT_HOLD_US);
        match &mut self.held {
            Some(held) if held.kind == kind => held.until_us = until_us,
            Some(held) if now_us.saturating_sub(held.since_us) < FELT_STAYS_US => {}
            _ => {
                self.held = Some(Held {
                    kind,
                    since_us: now_us,
                    until_us,
                });
                self.felt_since_us = now_us;
            }
        }
    }

    /// Time passes. `busy`: the lamp is thinking of an answer or speaking, which puts sleep off
    /// to the end of its words and is nobody around.
    pub fn tick(&mut self, now_us: u64, busy: bool) {
        if !self.asleep && !busy && now_us.saturating_sub(self.around_us) >= SLEEP_AFTER_US {
            self.asleep = true;
            self.since_us = now_us;
        }
        if self
            .held
            .is_some_and(|held| self.asleep || now_us >= held.until_us)
        {
            self.held = None;
            self.felt_since_us = now_us;
        }
    }

    pub fn state(&self, now_us: u64) -> ThoughtState {
        ThoughtState {
            at_us: now_us,
            asleep: self.asleep,
            since_us: self.since_us,
        }
    }

    pub fn mood(&self, now_us: u64) -> ThoughtMood {
        ThoughtMood {
            at_us: now_us,
            felt: self.held.map(|held| held.kind),
            since_us: self.felt_since_us,
        }
    }
}

/// The feeling a step's mood answer names: the whole answer is the name, in any case. `calm`, an
/// empty answer and anything outside the set name none: no word is looked for in it.
pub fn named(answer: &str) -> Option<FeltKind> {
    let answer = answer.trim();
    [
        ("glad", FeltKind::Glad),
        ("lively", FeltKind::Lively),
        ("low", FeltKind::Low),
    ]
    .into_iter()
    .find_map(|(name, kind)| answer.eq_ignore_ascii_case(name).then_some(kind))
}

/// The rule at work on the bus, on its own thread.
pub struct Keeper {
    asleep: Arc<AtomicBool>,
    steps: mpsc::Sender<FeltKind>,
    thread: std::thread::JoinHandle<()>,
}

impl Keeper {
    /// Starts it on `bus`, whose clock `now_us` reads. `scene`: say the clock in each header, as
    /// the stream's own steps do on a scene's clock.
    pub fn start(
        bus: &Bus,
        source: &str,
        scene: bool,
        now_us: fn() -> u64,
        stop: Arc<AtomicBool>,
    ) -> Result<Self, Failed> {
        let mut senses = Senses::on(bus, source)?;
        let mut says = Says::on(bus, source, scene)?;
        let asleep = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&asleep);
        let (steps, named) = mpsc::channel();
        let mut rest = Rest::new(now_us());
        says.say(&rest, now_us());
        let thread = std::thread::Builder::new()
            .name("rest".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(TICK);
                    let now = now_us();
                    senses.take(&mut rest, now);
                    for kind in named.try_iter() {
                        rest.named(kind, now);
                    }
                    rest.tick(now, senses.busy());
                    told.store(rest.asleep(), Ordering::Relaxed);
                    says.say(&rest, now);
                }
            })
            .map_err(|error| format!("the rest thread: {error}"))?;
        Ok(Self {
            asleep,
            steps,
            thread,
        })
    }

    pub fn asleep(&self) -> bool {
        self.asleep.load(Ordering::Relaxed)
    }

    /// Whether its thread ended: the program ends too, to be started again, rather than leave
    /// the lamp awake or asleep for good.
    pub fn ended(&self) -> bool {
        self.thread.is_finished()
    }

    /// A step as it is published: only the feeling its mood answer names is taken.
    pub fn step(&self, step: &ThoughtStep) {
        if let Some(kind) = named(&step.answers.mood) {
            let _ = self.steps.send(kind);
        }
    }
}

/// What it reads, each from the one program that says it.
struct Senses {
    bus: Bus,
    events: Subscriber,
    lines: Subscriber,
    names: Subscriber,
    /// The reminder last seen due: one still waiting wakes it once.
    due: Option<(String, u64, u64)>,
}

impl Senses {
    fn on(bus: &Bus, source: &str) -> Result<Self, Failed> {
        let open = |topic: &str, kind: &str| {
            bus.subscribe_typed(topic, source, kind)
                .map_err(|error| format!("{topic}: {error}"))
        };
        Ok(Self {
            events: open(WorldEvent::TOPIC, WorldEvent::TYPE)?,
            lines: open(HearingLine::TOPIC, HearingLine::TYPE)?,
            names: open(NameHeard::TOPIC, NameHeard::TYPE)?,
            bus: bus.clone(),
            due: None,
        })
    }

    fn take(&mut self, rest: &mut Rest, now_us: u64) {
        for message in waiting(&mut self.lines, "voice") {
            if message
                .parse::<HearingLine>()
                .is_ok_and(|line| line.check().is_ok() && line.r#final)
            {
                rest.heard(now_us);
            }
        }
        for message in waiting(&mut self.events, WorldState::SOURCE) {
            if message
                .parse::<WorldEvent>()
                .is_ok_and(|event| event.kind == WorldEventKind::Touch)
            {
                rest.wake(now_us);
            }
        }
        for message in waiting(&mut self.names, "name") {
            if message
                .parse::<NameHeard>()
                .is_ok_and(|name| name.score >= NAME_SCORE)
            {
                rest.wake(now_us);
            }
        }
        if self
            .newest(ScheduleDue::TOPIC, "schedule")
            .and_then(|message| message.parse::<ScheduleDue>().ok())
            .is_some_and(|due| self.reminded(due))
        {
            rest.wake(now_us);
        }
        if self
            .newest(WorldState::TOPIC, WorldState::SOURCE)
            .and_then(|message| message.json().ok())
            .and_then(|world| world["people_in_view"].as_u64())
            .is_some_and(|people| people > 0)
        {
            rest.seen(now_us);
        }
    }

    /// Whether this is a reminder that wasn't due before.
    fn reminded(&mut self, due: ScheduleDue) -> bool {
        let Some(notice) = due.oldest.filter(|_| due.enabled && due.ready) else {
            return false;
        };
        let this = Some((due.store_id, notice.id, notice.delivery));
        let new = self.due != this;
        self.due = this;
        new
    }

    fn busy(&self) -> bool {
        self.newest(VoiceState::TOPIC, "voice")
            .and_then(|message| message.parse::<VoiceState>().ok())
            .is_some_and(|voice| matches!(voice.state, Voice::Thinking | Voice::Speaking))
    }

    /// The newest kept value on `topic` from `writer`, while it hasn't run out.
    fn newest(&self, topic: &str, writer: &str) -> Option<Message> {
        self.bus
            .latest(topic)
            .ok()
            .flatten()
            .filter(|message| !message.expired && message.header.source == writer)
    }
}

/// What waits on `subscriber` from `writer`.
fn waiting(subscriber: &mut Subscriber, writer: &str) -> Vec<Message> {
    let mut taken = Vec::new();
    for _ in 0..MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) if message.header.source == writer => taken.push(message),
            Ok(Some(_)) => {}
            _ => break,
        }
    }
    taken
}

/// What it says: the state at each change and every second, the feeling only when it changes.
struct Says {
    state: pai_bus::Publisher,
    mood: pai_bus::Publisher,
    state_said: Option<(bool, u64)>,
    felt_said: Option<Option<FeltKind>>,
    failing: bool,
}

impl Says {
    fn on(bus: &Bus, source: &str, scene: bool) -> Result<Self, Failed> {
        let open = |topic: &str, declaration: pai_bus::Declaration| {
            let mut publisher = bus
                .publisher_declared(topic, &declaration, source)
                .map_err(|error| format!("{topic}: {error}"))?;
            if scene {
                publisher.stamp_monotonic_clock();
            }
            Ok::<_, Failed>(publisher)
        };
        Ok(Self {
            state: open(ThoughtState::TOPIC, ThoughtState::declaration())?,
            mood: open(ThoughtMood::TOPIC, ThoughtMood::declaration())?,
            state_said: None,
            felt_said: None,
            failing: false,
        })
    }

    /// Said again at the next look when the bus refused it.
    fn say(&mut self, rest: &Rest, now_us: u64) {
        let mut failed = None;
        let state = rest.state(now_us);
        let changed = self.state_said.map(|(asleep, _)| asleep) != Some(state.asleep);
        if changed
            || self
                .state_said
                .is_some_and(|(_, at)| now_us.saturating_sub(at) >= SAY_EVERY_US)
        {
            match self.state.publish_json(now_us, &state) {
                Ok(_) => {
                    if changed && self.state_said.is_some() {
                        let word = if state.asleep { "asleep" } else { "awake" };
                        eprintln!("pai-thought: {word}");
                    }
                    self.state_said = Some((state.asleep, now_us));
                }
                Err(error) => failed = Some(format!("{}: {error}", ThoughtState::TOPIC)),
            }
        }
        let mood = rest.mood(now_us);
        if self.felt_said != Some(mood.felt) {
            match self.mood.publish_json(now_us, &mood) {
                Ok(_) => self.felt_said = Some(mood.felt),
                Err(error) => failed = Some(format!("{}: {error}", ThoughtMood::TOPIC)),
            }
        }
        if let Some(why) = &failed
            && !self.failing
        {
            eprintln!("pai-thought: not said: {why}");
        }
        self.failing = failed.is_some();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn fifteen_minutes_with_nobody_and_it_sleeps() {
        let mut rest = Rest::new(S);
        rest.seen(10 * S);
        rest.heard(20 * S);
        rest.tick(20 * S + SLEEP_AFTER_US - 1, false);
        assert!(!rest.asleep());
        rest.tick(20 * S + SLEEP_AFTER_US, false);
        let state = rest.state(20 * S + SLEEP_AFTER_US + S);
        assert!(state.asleep);
        assert_eq!(state.since_us, 20 * S + SLEEP_AFTER_US);
        assert_eq!(state.check(), Ok(()));
    }

    #[test]
    fn someone_who_comes_or_calls_wakes_it_and_a_voice_alone_does_not() {
        for (who, wakes) in [("seen", true), ("called", true), ("heard", false)] {
            let mut rest = Rest::new(S);
            rest.tick(S + SLEEP_AFTER_US, false);
            assert!(rest.asleep());
            let at = 2 * SLEEP_AFTER_US;
            match who {
                "seen" => rest.seen(at),
                "called" => rest.wake(at),
                _ => rest.heard(at),
            }
            rest.tick(at, false);
            assert_eq!(rest.asleep(), !wakes, "{who}");
            if wakes {
                assert_eq!(rest.state(at).since_us, at);
                rest.tick(at + SLEEP_AFTER_US - 1, false);
                assert!(!rest.asleep(), "{who}: a whole 15 minutes again");
            }
        }
    }

    #[test]
    fn its_own_words_put_sleep_off_and_never_count_as_someone() {
        let mut rest = Rest::new(S);
        rest.tick(S + SLEEP_AFTER_US + 5 * S, true);
        assert!(!rest.asleep());
        rest.tick(S + SLEEP_AFTER_US + 6 * S, false);
        assert!(rest.asleep());
    }

    #[test]
    fn a_feeling_stays_thirty_seconds_and_goes_ninety_after_its_last_name() {
        let mut rest = Rest::new(S);
        let felt = |rest: &Rest| rest.mood(S).felt;
        rest.named(FeltKind::Glad, 10 * S);
        rest.named(FeltKind::Low, 39 * S);
        assert_eq!(felt(&rest), Some(FeltKind::Glad));
        rest.named(FeltKind::Glad, 39 * S);
        rest.tick(39 * S + FELT_HOLD_US - 1, false);
        assert_eq!(
            rest.mood(S).since_us,
            10 * S,
            "the same name keeps its start"
        );
        rest.named(FeltKind::Low, 40 * S);
        assert_eq!(felt(&rest), Some(FeltKind::Low));
        rest.tick(40 * S + FELT_HOLD_US - 1, false);
        assert_eq!(felt(&rest), Some(FeltKind::Low));
        rest.tick(40 * S + FELT_HOLD_US, false);
        assert_eq!(felt(&rest), None);
        assert_eq!(rest.mood(S).since_us, 40 * S + FELT_HOLD_US);
    }

    #[test]
    fn sleep_ends_a_feeling_and_takes_none() {
        let mut rest = Rest::new(S);
        rest.named(FeltKind::Lively, SLEEP_AFTER_US);
        rest.tick(S + SLEEP_AFTER_US, false);
        assert!(rest.asleep());
        assert_eq!(rest.mood(S).felt, None);
        rest.named(FeltKind::Glad, 2 * SLEEP_AFTER_US);
        assert_eq!(rest.mood(S).felt, None);
    }

    /// A feeling is no company: steps that name one each second never keep it awake.
    #[test]
    fn a_feeling_does_not_keep_it_awake() {
        let mut rest = Rest::new(S);
        rest.named(FeltKind::Glad, SLEEP_AFTER_US);
        rest.tick(S + SLEEP_AFTER_US, false);
        assert!(rest.asleep());
    }

    #[test]
    fn only_an_answer_that_is_a_feelings_name_names_it() {
        for (answer, kind) in [
            ("glad", Some(FeltKind::Glad)),
            (" Lively ", Some(FeltKind::Lively)),
            ("low", Some(FeltKind::Low)),
            ("glad, they are back", None),
            ("not glad", None),
            ("calm", None),
            ("", None),
        ] {
            assert_eq!(named(answer), kind, "{answer:?}");
        }
    }
}
