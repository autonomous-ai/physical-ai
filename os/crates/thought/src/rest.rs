//! Awake or asleep, and the feeling held: `mood/state`.
//!
//! The lamp stays awake and thinking: sleep is parked while the brain is built (the product
//! owner's, 23 Dec 2026, 18:4x), so [`Keeper`] never lets it sleep. The parked rule, with no clock
//! and no model: someone seen or heard keeps the lamp awake; after [`SLEEP_AFTER_US`] of nobody it
//! sleeps; someone who comes, its name, a touch or a reminder that comes due wakes it. It has a
//! thread of its own, so it holds with no model and no network, and while the stream waits on an
//! answer.
use crate::Failed;
use pai_bus::service::{Request, Server};
use pai_bus::{Bus, Message, Subscriber};
use pai_msgs::{
    ClockStamp, Dials, Familiarity, FeelAsk, Felt, FeltKind, FeltStrength, HearingLine,
    MOOD_BREATH_US, MoodBreath, MoodState, NameHeard, ScheduleDue, ThoughtStep, Voice, VoiceState,
    WorldEvent, WorldEventKind, WorldState, mood_pace, plain_breath_phase,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// Nobody seen or heard for this long, and it sleeps, at any hour: the parked rule's.
pub const SLEEP_AFTER_US: u64 = 15 * 60 * 1_000_000;
/// A feeling goes this long after a step last named it.
pub const FELT_HOLD_US: u64 = 90_000_000;
/// The least a feeling stays before another takes its place: time for its own move, whose longest
/// is a wiggle of about four seconds. No longer, or joy waits behind a curious look.
pub const FELT_STAYS_US: u64 = 5_000_000;
/// A feeling stays at least this long before `calm` ends it: long enough for the people in the
/// room to see it, since most steps say `calm`.
pub const CALM_WAITS_US: u64 = 20_000_000;
/// `energy` and `warmth` at rest, and as each feeling holds: happy's are what a smile moved them
/// by, and excited's gives the quickest breath. They leave the lamp and `felt` doesn't, so sad,
/// scared, shy, sleepy and confused have calm's: no number may tell a program that someone
/// here is low.
const CALM: (f32, f32) = (0.30, 0.60);
const HAPPY: (f32, f32) = (0.40, 0.63);
const EXCITED: (f32, f32) = (0.70, 0.60);
const PLAYFUL: (f32, f32) = (0.60, 0.63);
const SURPRISED: (f32, f32) = (0.55, 0.60);
const CURIOUS: (f32, f32) = (0.45, 0.55);
/// The least sure `pai-name` is for its word to be the lamp's name.
const NAME_SCORE: f32 = 0.9;
const TICK: Duration = Duration::from_millis(50);
const SAY_EVERY_US: u64 = 1_000_000;
const MOST_AT_ONCE: usize = 64;

#[derive(Clone, Debug, PartialEq)]
struct Held {
    kind: FeltKind,
    dials: Dials,
    strength: FeltStrength,
    /// The step that named it first.
    step: Option<String>,
    since_us: u64,
    until_us: u64,
}

/// The rule, on times it is given.
#[derive(Debug)]
pub struct Rest {
    /// How long with nobody until it sleeps; `None`, never.
    sleeps_after_us: Option<u64>,
    asleep: bool,
    /// When someone was last seen or heard, or woke it.
    around_us: u64,
    held: Option<Held>,
    /// The lamp's one breath, moved on at the feeling's pace.
    breath: f64,
    breath_us: u64,
}

impl Rest {
    /// It starts awake: a restart in the middle of a talk never bows.
    pub fn new(now_us: u64, sleeps_after_us: Option<u64>) -> Self {
        Self {
            sleeps_after_us,
            asleep: false,
            around_us: now_us,
            held: None,
            breath: plain_breath_phase(now_us),
            breath_us: now_us,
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
        self.asleep = false;
        self.around_us = now_us;
    }

    /// The feeling a step named, and how strong. It is nobody around, and none is taken asleep.
    /// Named again it goes on. Named stronger than it is, it begins anew at that; weaker, it stays as
    /// it began: nothing is played twice for one feeling.
    pub fn named(
        &mut self,
        kind: FeltKind,
        strength: FeltStrength,
        step: Option<&str>,
        now_us: u64,
    ) {
        if self.asleep {
            return;
        }
        let until_us = now_us.saturating_add(FELT_HOLD_US);
        match &mut self.held {
            Some(held) if held.kind == kind && strength <= held.strength => {
                held.until_us = until_us;
            }
            Some(held)
                if held.kind != kind && now_us.saturating_sub(held.since_us) < FELT_STAYS_US => {}
            _ => {
                self.held = Some(Held {
                    kind,
                    dials: kind.dials(),
                    strength,
                    step: step.map(str::to_owned),
                    since_us: now_us,
                    until_us,
                });
            }
        }
    }

    /// A step named `calm`: the feeling held goes, once it has had its time.
    pub fn calm(&mut self, now_us: u64) {
        if self
            .held
            .as_ref()
            .is_some_and(|held| now_us.saturating_sub(held.since_us) >= CALM_WAITS_US)
        {
            self.held = None;
        }
    }

    /// A test's ask ([`FeelAsk`]), as a step's own but that it may say the dials and the strength,
    /// begins anew each time, and its `calm` waits for nothing. `Err`: why it wasn't taken.
    pub fn asked(&mut self, ask: &FeelAsk, now_us: u64) -> Result<Option<String>, &'static str> {
        let Some(kind) = named(&ask.kind) else {
            return Err("no feeling has that name");
        };
        if self.asleep {
            return Err("the lamp is asleep");
        }
        let Some(kind) = kind else {
            self.held = None;
            return Ok(None);
        };
        let dials = ask.dials.unwrap_or_else(|| kind.dials());
        if dials.check().is_err() {
            return Err("the dials are out of their bounds");
        }
        if self
            .held
            .as_ref()
            .is_some_and(|held| now_us.saturating_sub(held.since_us) < FELT_STAYS_US)
        {
            return Err("another feeling has only just begun");
        }
        let step = format!("{}{now_us}", FeelAsk::STEP);
        self.held = Some(Held {
            kind,
            dials,
            strength: ask.strength,
            step: Some(step.clone()),
            since_us: now_us,
            until_us: now_us.saturating_add(FELT_HOLD_US),
        });
        Ok(Some(step))
    }

    /// Time passes. `busy`: the lamp is thinking of an answer or speaking, which puts sleep off
    /// to the end of its words and is nobody around.
    pub fn tick(&mut self, now_us: u64, busy: bool) {
        let alone_us = now_us.saturating_sub(self.around_us);
        if !busy && self.sleeps_after_us.is_some_and(|after| alone_us >= after) {
            self.asleep = true;
        }
        if self
            .held
            .as_ref()
            .is_some_and(|held| self.asleep || now_us >= held.until_us)
        {
            self.held = None;
        }
    }

    pub fn felt(&self) -> Option<FeltKind> {
        self.held.as_ref().map(|held| held.kind)
    }

    /// Which feeling is held: its name and when it began.
    fn which(&self) -> Option<(FeltKind, u64)> {
        self.held.as_ref().map(|held| (held.kind, held.since_us))
    }

    /// `awake`, `energy` and `warmth`, which say the feeling as numbers.
    fn levels(&self) -> (f32, f32, f32) {
        if self.asleep {
            return (0.0, CALM.0, CALM.1);
        }
        let (energy, warmth) = match self.felt() {
            Some(FeltKind::Happy | FeltKind::Amused) => HAPPY,
            Some(FeltKind::Excited) => EXCITED,
            Some(FeltKind::Playful) => PLAYFUL,
            Some(FeltKind::Surprised) => SURPRISED,
            Some(FeltKind::Curious) => CURIOUS,
            Some(
                FeltKind::Scared
                | FeltKind::Shy
                | FeltKind::Sad
                | FeltKind::Sleepy
                | FeltKind::Confused,
            )
            | None => CALM,
        };
        (1.0, energy, warmth)
    }

    fn pace(&self) -> f32 {
        let (awake, energy, _) = self.levels();
        mood_pace(awake, energy, self.asleep)
    }

    /// Moves the breath on to `now_us` at the pace it has had: before anything changes, so that
    /// a new pace goes on from where the breath is.
    fn breathe(&mut self, now_us: u64) {
        let gone = now_us.saturating_sub(self.breath_us) as f64;
        self.breath = (self.breath + gone / MOOD_BREATH_US as f64 * f64::from(self.pace())).fract();
        self.breath_us = self.breath_us.max(now_us);
    }

    /// `mood/state` as it is now, its breath as [`Self::breathe`] last moved it.
    pub fn mood(&self, stamp: ClockStamp, session_id: &str) -> MoodState {
        let (awake, energy, warmth) = self.levels();
        MoodState {
            felt: self.held.as_ref().map(|held| Felt {
                kind: held.kind,
                until_us: held.until_us,
                dials: Some(held.dials),
                strength: held.strength,
                since_us: Some(held.since_us),
                step: held.step.clone(),
            }),
            breath: Some(MoodBreath {
                // A phase that rounds up to 1 as f32 is the last below it.
                phase: (self.breath as f32).min(1.0 - f32::EPSILON),
                pace: self.pace(),
            }),
            stamp,
            session_id: session_id.to_owned(),
            awake,
            energy,
            warmth,
            asleep: self.asleep,
            attention: None,
            familiarity: Familiarity::Unknown,
            familiar: None,
        }
    }
}

/// What a step's mood answer names ([`felt`]), without how strong it is.
pub fn named(answer: &str) -> Option<Option<FeltKind>> {
    felt(answer).map(|felt| felt.map(|(kind, _)| kind))
}

/// What a step's mood answer says: the whole answer is the name, in any case, and after a comma how
/// strong it is ("happy, big"); a name alone is a small one. `Some(None)` is `calm`, however strong.
/// An empty answer and anything outside the twelve names and the three strengths say nothing: no word
/// is looked for in it.
pub fn felt(answer: &str) -> Option<Option<(FeltKind, FeltStrength)>> {
    let (name, strength) = match answer.split_once(',') {
        None => (answer.trim(), FeltStrength::Small),
        Some((name, strength)) => (
            name.trim(),
            match strength.trim().to_ascii_lowercase().as_str() {
                "small" => FeltStrength::Small,
                "medium" => FeltStrength::Medium,
                "big" => FeltStrength::Big,
                _ => return None,
            },
        ),
    };
    if name.eq_ignore_ascii_case("calm") {
        return Some(None);
    }
    FeltKind::NAMED.into_iter().find_map(|(kind, own)| {
        name.eq_ignore_ascii_case(own)
            .then_some(Some((kind, strength)))
    })
}

/// The rule at work on the bus, on its own thread.
pub struct Keeper {
    asleep: Arc<AtomicBool>,
    steps: mpsc::Sender<(Option<(FeltKind, FeltStrength)>, String)>,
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
        let mut tests = Tests::on(bus, source);
        let asleep = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&asleep);
        let (steps, named) = mpsc::channel::<(Option<(FeltKind, FeltStrength)>, String)>();
        // Never asleep: sleep is parked.
        let mut rest = Rest::new(now_us(), None);
        says.say(&mut rest, now_us());
        let thread = std::thread::Builder::new()
            .name("rest".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(TICK);
                    let now = now_us();
                    // Before anything changes the pace.
                    rest.breathe(now);
                    senses.take(&mut rest, now);
                    for (felt, step) in named.try_iter() {
                        match felt {
                            Some((kind, strength)) => rest.named(kind, strength, Some(&step), now),
                            None => rest.calm(now),
                        }
                    }
                    let test = tests.as_mut().and_then(|tests| tests.take(&mut rest, now));
                    rest.tick(now, senses.busy());
                    told.store(rest.asleep(), Ordering::Relaxed);
                    says.say(&mut rest, now);
                    // Answered once it is said, so a yes is a feeling the lamp can show.
                    if let (Some(tests), Some((request, answer))) = (&mut tests, test) {
                        let _ = tests.0.reply(request, answer);
                    }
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
        if let Some(felt) = felt(&step.answers.mood) {
            let _ = self.steps.send((felt, step.id.clone()));
        }
    }
}

/// Who may ask for a feeling: a person's own root shell on the lamp, no program. The virtual lamp's
/// builds, never a lamp's, take the developer's own processes too: nobody signs in to it.
fn testers() -> Vec<pai_bus::Writer> {
    let mut testers = vec![pai_bus::Writer::by_hand()];
    if pai_bus::sim_units::SIM_PATHS {
        testers.push(pai_bus::Writer::same_user());
    }
    testers
}

/// [`FeelAsk::SERVICE`]: a test's asks.
struct Tests(Server);

impl Tests {
    /// None when it can't be served: the lamp goes on without it.
    fn on(bus: &Bus, source: &str) -> Option<Self> {
        Server::bind_private(bus, FeelAsk::SERVICE, FeelAsk::STEM, source, &testers())
            .map(Self)
            .inspect_err(|error| {
                eprintln!("pai-thought: {} not served: {error}", FeelAsk::SERVICE);
            })
            .ok()
    }

    fn take(
        &mut self,
        rest: &mut Rest,
        now_us: u64,
    ) -> Option<(Request, Result<serde_json::Value, String>)> {
        let request = self.0.recv(Duration::ZERO).ok()??;
        let answer = serde_json::from_value::<FeelAsk>(request.body.clone())
            .map_err(|error| error.to_string())
            .and_then(|ask| rest.asked(&ask, now_us).map_err(str::to_owned))
            .map(|step| serde_json::json!({ "step": step }));
        Some((request, answer))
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

/// The host's boot, whose clock a stamp is on; a development host that says none is `host`.
fn boot_id() -> String {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map(|id| id.trim().to_owned())
        .ok()
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| "host".to_owned())
}

/// What it says: `mood/state`, at each change and every second.
struct Says {
    mood: pai_bus::Publisher,
    clock_id: String,
    session_id: String,
    sequence: u64,
    said: Option<Said>,
    failing: bool,
}

#[derive(Clone, Copy)]
struct Said {
    asleep: bool,
    felt: Option<(FeltKind, u64)>,
    at_us: u64,
}

impl Says {
    fn on(bus: &Bus, source: &str, scene: bool) -> Result<Self, Failed> {
        let mut mood = bus
            .publisher_declared(MoodState::TOPIC, &MoodState::declaration(), source)
            .map_err(|error| format!("{}: {error}", MoodState::TOPIC))?;
        if scene {
            mood.stamp_monotonic_clock();
        }
        Ok(Self {
            mood,
            clock_id: boot_id(),
            session_id: format!("thought-{}", std::process::id()),
            sequence: 0,
            said: None,
            failing: false,
        })
    }

    /// Said again at the next look when the bus refused it.
    fn say(&mut self, rest: &mut Rest, now_us: u64) {
        rest.breathe(now_us);
        let changed = self
            .said
            .is_none_or(|said| said.asleep != rest.asleep() || said.felt != rest.which());
        if !changed
            && self
                .said
                .is_some_and(|said| now_us.saturating_sub(said.at_us) < SAY_EVERY_US)
        {
            return;
        }
        let stamp = ClockStamp {
            clock_id: self.clock_id.clone(),
            at_us: now_us,
            sequence: self.sequence + 1,
        };
        match self
            .mood
            .publish_json(now_us, &rest.mood(stamp, &self.session_id))
        {
            Ok(_) => {
                if self.said.is_some_and(|said| said.asleep != rest.asleep()) {
                    let word = if rest.asleep() { "asleep" } else { "awake" };
                    eprintln!("pai-thought: {word}");
                }
                self.sequence += 1;
                self.said = Some(Said {
                    asleep: rest.asleep(),
                    felt: rest.which(),
                    at_us: now_us,
                });
                self.failing = false;
            }
            Err(error) => {
                if !self.failing {
                    eprintln!("pai-thought: not said: {}: {error}", MoodState::TOPIC);
                }
                self.failing = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn fifteen_minutes_with_nobody_and_it_sleeps() {
        let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
        rest.seen(10 * S);
        rest.heard(20 * S);
        rest.tick(20 * S + SLEEP_AFTER_US - 1, false);
        assert!(!rest.asleep());
        rest.tick(20 * S + SLEEP_AFTER_US, false);
        assert!(rest.asleep());
    }

    #[test]
    fn with_sleep_parked_a_day_with_nobody_leaves_it_awake_and_feeling() {
        let mut rest = Rest::new(S, None);
        let day = 24 * 3_600 * S;
        rest.tick(day, false);
        assert!(!rest.asleep());
        rest.named(FeltKind::Happy, FeltStrength::Small, None, day);
        rest.tick(day + S, false);
        assert_eq!(rest.felt(), Some(FeltKind::Happy));
    }

    #[test]
    fn someone_who_comes_or_calls_wakes_it_and_a_voice_alone_does_not() {
        for (who, wakes) in [("seen", true), ("called", true), ("heard", false)] {
            let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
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
                rest.tick(at + SLEEP_AFTER_US - 1, false);
                assert!(!rest.asleep(), "{who}: a whole 15 minutes again");
            }
        }
    }

    #[test]
    fn its_own_words_put_sleep_off_and_never_count_as_someone() {
        let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
        rest.tick(S + SLEEP_AFTER_US + 5 * S, true);
        assert!(!rest.asleep());
        rest.tick(S + SLEEP_AFTER_US + 6 * S, false);
        assert!(rest.asleep());
    }

    #[test]
    fn a_feeling_stays_five_seconds_and_goes_ninety_after_its_last_name() {
        let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
        let felt = Rest::felt;
        rest.named(FeltKind::Happy, FeltStrength::Small, None, 10 * S);
        rest.named(FeltKind::Sad, FeltStrength::Small, None, 14 * S);
        assert_eq!(felt(&rest), Some(FeltKind::Happy));
        rest.named(FeltKind::Happy, FeltStrength::Small, None, 14 * S);
        rest.tick(14 * S + FELT_HOLD_US - 1, false);
        assert_eq!(
            felt(&rest),
            Some(FeltKind::Happy),
            "the same name holds it on"
        );
        rest.named(FeltKind::Sad, FeltStrength::Small, None, 15 * S);
        assert_eq!(felt(&rest), Some(FeltKind::Sad));
        rest.tick(15 * S + FELT_HOLD_US - 1, false);
        assert_eq!(felt(&rest), Some(FeltKind::Sad));
        rest.tick(15 * S + FELT_HOLD_US, false);
        assert_eq!(felt(&rest), None);
    }

    #[test]
    fn sleep_ends_a_feeling_and_takes_none() {
        let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
        rest.named(FeltKind::Excited, FeltStrength::Small, None, SLEEP_AFTER_US);
        rest.tick(S + SLEEP_AFTER_US, false);
        assert!(rest.asleep());
        assert_eq!(rest.felt(), None);
        rest.named(
            FeltKind::Happy,
            FeltStrength::Small,
            None,
            2 * SLEEP_AFTER_US,
        );
        assert_eq!(rest.felt(), None);
    }

    /// A feeling is no company: steps that name one each second never keep it awake.
    #[test]
    fn a_feeling_does_not_keep_it_awake() {
        let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
        rest.named(FeltKind::Happy, FeltStrength::Small, None, SLEEP_AFTER_US);
        rest.tick(S + SLEEP_AFTER_US, false);
        assert!(rest.asleep());
    }

    /// `mood/state` in its whole shape, which programs read: valid awake, asleep and with each
    /// feeling, and a breath that goes on from where it is when the pace changes.
    #[test]
    fn the_mood_said_is_whole_and_its_breath_never_leaps() {
        let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
        let said = |rest: &mut Rest, at_us: u64| {
            rest.breathe(at_us);
            let stamp = ClockStamp {
                clock_id: "boot".into(),
                at_us,
                sequence: 1,
            };
            let mood = rest.mood(stamp, "s");
            assert_eq!(mood.check(), Ok(()));
            mood
        };
        let calm = said(&mut rest, 2 * S);
        assert_eq!((calm.awake, calm.energy, calm.warmth), (1.0, 0.3, 0.6));
        assert!((calm.breath_at(2 * S).unwrap().0 - plain_breath_phase(2 * S)).abs() < 1e-6);
        for (kind, pace) in [
            (FeltKind::Excited, pai_msgs::MOOD_PACE_QUICKEST),
            (FeltKind::Happy, 1.0625),
            (FeltKind::Sad, 1.0),
        ] {
            let mut rest = Rest::new(S, Some(SLEEP_AFTER_US));
            let before = said(&mut rest, 3 * S);
            rest.named(kind, FeltStrength::Small, None, 3 * S);
            let after = said(&mut rest, 3 * S);
            assert_eq!(after.felt.unwrap().kind, kind);
            let (was, now) = (before.breath.unwrap(), after.breath.unwrap());
            assert_eq!(was.phase, now.phase, "{kind:?}");
            assert!((now.pace - pace).abs() < 1e-6, "{kind:?} {}", now.pace);
        }
        let mut low = Rest::new(S, Some(SLEEP_AFTER_US));
        low.named(FeltKind::Sad, FeltStrength::Small, None, 2 * S);
        let low = said(&mut low, 2 * S);
        assert_eq!(
            (low.awake, low.energy, low.warmth, low.breath),
            (calm.awake, calm.energy, calm.warmth, calm.breath),
            "low shows in `felt` alone, which stays on the lamp"
        );
        rest.breathe(S + SLEEP_AFTER_US);
        rest.tick(S + SLEEP_AFTER_US, false);
        let slept = said(&mut rest, S + SLEEP_AFTER_US);
        assert!(slept.asleep && slept.awake == 0.0 && slept.felt.is_none());
        assert_eq!(slept.breath.unwrap().pace, pai_msgs::MOOD_PACE_SLOWEST);
    }

    /// "happy, big": the strength after the name. Any other word there and it says nothing.
    #[test]
    fn a_step_says_how_strong_its_feeling_is() {
        for (answer, strength) in [
            ("happy", FeltStrength::Small),
            ("happy, small", FeltStrength::Small),
            (" Happy ,Medium", FeltStrength::Medium),
            ("happy, big", FeltStrength::Big),
        ] {
            assert_eq!(
                felt(answer),
                Some(Some((FeltKind::Happy, strength))),
                "{answer}"
            );
            assert_eq!(named(answer), Some(Some(FeltKind::Happy)), "{answer}");
        }
        assert_eq!(felt("calm, big"), Some(None));
        for answer in ["happy, very", "happy, big, sad", "big", "happy big", ","] {
            assert_eq!(felt(answer), None, "{answer}");
        }
    }

    /// Named again, at its strength or a weaker one, it goes on as it began; stronger, it begins anew.
    #[test]
    fn a_feeling_that_grows_begins_anew_and_one_that_fades_does_not() {
        let mut rest = Rest::new(S, None);
        let held = |rest: &Rest| {
            let held = rest.held.as_ref().unwrap();
            (held.strength, held.since_us, held.step.clone())
        };
        let steps = [
            (10, FeltStrength::Small, FeltStrength::Small, 10),
            (12, FeltStrength::Big, FeltStrength::Big, 12),
            (14, FeltStrength::Big, FeltStrength::Big, 12),
            (16, FeltStrength::Small, FeltStrength::Big, 12),
            (18, FeltStrength::Big, FeltStrength::Big, 12),
        ];
        for (at, said, is, since) in steps {
            rest.named(FeltKind::Happy, said, Some(&format!("t-{at}")), at * S);
            assert_eq!(
                held(&rest),
                (is, since * S, Some(format!("t-{since}"))),
                "{at}"
            );
        }
    }

    #[test]
    fn only_an_answer_that_is_a_feelings_name_names_it() {
        for (kind, name) in FeltKind::NAMED {
            assert_eq!(named(name), Some(Some(kind)));
            assert_eq!(
                named(&format!(" {} ", name.to_uppercase())),
                Some(Some(kind))
            );
        }
        assert_eq!(named(" Calm"), Some(None));
        for answer in ["happy, they are back", "not happy", "glad", ""] {
            assert_eq!(named(answer), None, "{answer:?}");
        }
    }

    /// One feeling is one beginning, however many steps name it: a reader that asks for a gesture
    /// as it begins asks once.
    #[test]
    fn a_feeling_keeps_its_beginning_and_the_step_that_named_it_first() {
        let felt_at = |rest: &Rest, now_us: u64| {
            let stamp = ClockStamp {
                clock_id: "boot".into(),
                at_us: now_us,
                sequence: 1,
            };
            let state = rest.mood(stamp, "thought-1");
            state.check().unwrap();
            state.felt.unwrap()
        };
        let mut rest = Rest::new(S, None);
        rest.named(FeltKind::Happy, FeltStrength::Small, Some("t-1"), 10 * S);
        rest.named(FeltKind::Happy, FeltStrength::Small, Some("t-2"), 14 * S);
        let felt = felt_at(&rest, 14 * S);
        assert_eq!(
            (felt.since_us, felt.step.as_deref()),
            (Some(10 * S), Some("t-1"))
        );
        assert_eq!(felt.until_us, 14 * S + FELT_HOLD_US);
        assert_eq!(felt.dials(), FeltKind::Happy.dials());
        rest.named(FeltKind::Sad, FeltStrength::Small, Some("t-3"), 20 * S);
        let felt = felt_at(&rest, 20 * S);
        assert_eq!(
            (felt.kind, felt.since_us, felt.step.as_deref()),
            (FeltKind::Sad, Some(20 * S), Some("t-3"))
        );
    }

    fn ask(body: serde_json::Value) -> FeelAsk {
        serde_json::from_value(body).unwrap()
    }

    /// It is held as a step's own: it goes by itself, a step's other name takes its place after
    /// the same five seconds, and it tells itself apart by its step.
    #[test]
    fn a_tests_feeling_is_held_as_a_steps_own_and_says_it_is_a_test() {
        let mut rest = Rest::new(S, None);
        let sad = ask(serde_json::json!({
            "kind": "sad", "strength": "big",
            "dials": {"energy": 0.5, "warmth": -0.5, "direction": 0.0}
        }));
        let step = rest.asked(&sad, 10 * S).unwrap().unwrap();
        assert!(step.starts_with(FeelAsk::STEP) && pai_msgs::is_id(&step));
        let held = rest.held.clone().unwrap();
        assert_eq!(held.strength, FeltStrength::Big);
        assert_eq!(held.dials.energy, 0.5);
        assert_eq!(held.step, Some(step));
        rest.named(FeltKind::Happy, FeltStrength::Small, Some("t-1"), 14 * S);
        assert_eq!(rest.felt(), Some(FeltKind::Sad));
        rest.named(FeltKind::Happy, FeltStrength::Small, Some("t-2"), 15 * S);
        let held = rest.held.clone().unwrap();
        assert_eq!(
            (held.kind, held.strength),
            (FeltKind::Happy, FeltStrength::Small)
        );
        assert_eq!(held.dials, FeltKind::Happy.dials());

        rest.asked(&ask(serde_json::json!({"kind": "shy"})), 30 * S)
            .unwrap();
        assert_eq!(rest.held.as_ref().unwrap().dials, FeltKind::Shy.dials());
        rest.tick(30 * S + FELT_HOLD_US, false);
        assert_eq!(rest.felt(), None);
    }

    #[test]
    fn a_tests_calm_ends_a_feeling_at_once() {
        let mut rest = Rest::new(S, None);
        rest.named(FeltKind::Happy, FeltStrength::Small, Some("t-1"), 10 * S);
        let calm = ask(serde_json::json!({"kind": "calm"}));
        assert_eq!(rest.asked(&calm, 11 * S), Ok(None));
        assert_eq!(rest.felt(), None);
        let shy = ask(serde_json::json!({"kind": "shy"}));
        assert!(
            rest.asked(&shy, 11 * S).is_ok(),
            "nothing is left to wait for"
        );
    }

    #[test]
    fn a_tests_ask_that_is_not_taken_changes_nothing_and_says_why() {
        let mut rest = Rest::new(S, None);
        rest.named(FeltKind::Happy, FeltStrength::Small, Some("t-1"), 10 * S);
        let held = rest.held.clone();
        for body in [
            serde_json::json!({"kind": "wistful"}),
            serde_json::json!({"kind": "sad", "dials": {"energy": 2.0, "warmth": 0.0, "direction": 0.0}}),
            // The one held began a second ago.
            serde_json::json!({"kind": "sad"}),
        ] {
            assert!(rest.asked(&ask(body.clone()), 11 * S).is_err(), "{body}");
            assert_eq!(rest.held, held);
        }
        let mut asleep = Rest::new(S, Some(SLEEP_AFTER_US));
        asleep.tick(S + SLEEP_AFTER_US, false);
        let sad = ask(serde_json::json!({"kind": "sad"}));
        assert!(asleep.asked(&sad, 2 * S + SLEEP_AFTER_US).is_err());
    }

    /// Asked over the bus: root by hand is answered, a part of the lamp is refused.
    #[test]
    fn a_feeling_is_asked_for_by_hand_alone() {
        use pai_bus::service::{Client, TEST_BY_HAND};
        for (unit, taken) in [(TEST_BY_HAND, true), ("pai-skills.service", false)] {
            let dir = tempfile::tempdir().unwrap();
            let bus = Bus::new(dir.path()).unwrap();
            let caller = pai_bus::caller::Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(unit.into()),
            };
            let (name, stem) = (FeelAsk::SERVICE, FeelAsk::STEM);
            let server = Server::bind_private_for_test(
                &bus,
                name,
                stem,
                "thought",
                &[pai_bus::Writer::by_hand()],
                caller,
            )
            .unwrap();
            let mut tests = Tests(server);
            let asking = std::thread::spawn(move || {
                let mut client = Client::new_private(&bus, name, stem, "test").unwrap();
                let body = serde_json::json!({"kind": "happy", "strength": "medium"});
                client.call("a-1", &body, Duration::from_secs(5))
            });
            let mut rest = Rest::new(S, None);
            while !asking.is_finished() {
                if let Some((request, answer)) = tests.take(&mut rest, 10 * S) {
                    tests.0.reply(request, answer).unwrap();
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let answer = asking.join().unwrap();
            assert_eq!(answer.is_ok(), taken, "{unit}: {answer:?}");
            assert_eq!(rest.felt().is_some(), taken, "{unit}");
        }
    }

    /// Most steps say calm: a feeling is seen for twenty seconds first, then calm ends it.
    #[test]
    fn calm_ends_a_feeling_once_it_has_been_seen() {
        let mut rest = Rest::new(S, None);
        rest.calm(2 * S);
        rest.named(FeltKind::Happy, FeltStrength::Small, None, 10 * S);
        rest.calm(12 * S);
        rest.calm(10 * S + CALM_WAITS_US - 1);
        assert_eq!(rest.felt(), Some(FeltKind::Happy));
        rest.calm(10 * S + CALM_WAITS_US);
        assert_eq!(rest.felt(), None);
    }
}
