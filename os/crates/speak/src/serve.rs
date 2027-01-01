//! The program's one loop: what is asked on `speak/say` is made into sound, goes to `pai-sound` on
//! `speaker/play`, and ends as `speaker/played` tells.
use crate::{
    desk::{Ask, Desk, Outcome, Tell, of_a_talk},
    door::{self, Read},
    keep::Keep,
    own_sound, recording,
    service::{Fault, Provider, Service, Setting},
    setting::with_nearer,
    voices::{Made, Making, News, runtime},
};
use pai_bus::{
    Bus, Message, Notice, Publisher, Subscriber, Writer,
    action::{Goal, Outcome as Result_, Server},
    monotonic_us, ready_or,
};
use pai_ipc::{act_ends::ActEnds, act_in::ActIn, near::Near};
use pai_msgs::{
    ActHeldAsk, ActProgress, ActRequest, ActSort, Actor, Audio, CallPause, CallVerdict, Diagnostic,
    GateHold, GateMaySay, GateStop, Happened, HearingTurn, Level, MindDecision, Missed, PhrasesEnd,
    Ring, RobotOutcome, SaidLine, SpeakerPlay, SpeakerPlayed, TurnState, Untaken, VoiceNow,
    VoicePhrase, VoiceSaying, VoiceState, Went, WorldHappened, WorldState,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    io,
    path::PathBuf,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use tokio::{runtime::Handle, task::JoinHandle};

/// The name it has on the bus.
pub const NAME: &str = "speak";
/// The action it serves. `voice/say` is the old voice's until this takes its place.
pub const SAY: &str = pai_msgs::SAY_ACTION;
const TYPE: &str = pai_msgs::SAY_TYPE;
/// Who may ask, as the kernel names them: `pai-act`, for everybody who has something to say, and `pai-mind`, the words of
/// a talk that `pai-act` has given its turn.
const CALLERS: &[Writer] = &[
    Writer::new("pai-act.service", "pai"),
    Writer::new("pai-mind.service", "pai"),
];
/// Between two looks at the sound that comes, while something is said.
const STEP: Duration = Duration::from_millis(10);
/// Between two looks while nothing is.
const REST: Duration = Duration::from_millis(100);

/// What it reads.
pub struct Doors {
    goals: Server,
    played: Subscriber,
    stops: Subscriber,
    hold: Subscriber,
    may_say: Subscriber,
    turns: Subscriber,
    world: Subscriber,
    verdicts: Subscriber,
    pauses: Subscriber,
    decisions: Subscriber,
}

impl Doors {
    /// Each from its writers alone, as the kernel names them. `asks` is the same bus on the host's clock, on which every ask
    /// is judged, also in a scene.
    pub fn on(bus: &Bus, asks: &Bus) -> io::Result<Self> {
        let goals = Server::bind_private(asks, SAY, TYPE, NAME, CALLERS)?;
        Self::of(bus, goals, false)
    }

    /// The same topics for a test, whose own process writes them all. It binds `goals` itself.
    #[doc(hidden)]
    pub fn for_a_test(bus: &Bus, goals: Server) -> io::Result<Self> {
        Self::of(bus, goals, true)
    }

    /// `anybody` may write them, or each its writers alone.
    fn of(bus: &Bus, goals: Server, anybody: bool) -> io::Result<Self> {
        Ok(Self {
            goals,
            played: from(
                bus,
                anybody,
                SpeakerPlayed::TOPIC,
                SpeakerPlayed::TYPE,
                SpeakerPlayed::WRITERS,
            )?,
            stops: from(
                bus,
                anybody,
                ActRequest::TOPIC,
                ActRequest::TYPE,
                GateStop::WRITERS,
            )?,
            hold: from(
                bus,
                anybody,
                GateHold::TOPIC,
                GateHold::TYPE,
                GateStop::WRITERS,
            )?,
            may_say: from(
                bus,
                anybody,
                GateMaySay::TOPIC,
                GateMaySay::TYPE,
                GateMaySay::WRITERS,
            )?,
            turns: bus.subscribe_typed(HearingTurn::TOPIC, NAME, HearingTurn::TYPE)?,
            world: bus.subscribe_typed(WorldState::TOPIC, NAME, WorldState::TYPE)?,
            verdicts: from(
                bus,
                anybody,
                CallVerdict::TOPIC,
                CallVerdict::TYPE,
                CallVerdict::WRITERS,
            )?,
            pauses: from(
                bus,
                anybody,
                CallPause::TOPIC,
                CallPause::TYPE,
                CallPause::WRITERS,
            )?,
            decisions: from(
                bus,
                anybody,
                MindDecision::TOPIC,
                MindDecision::TYPE,
                MindDecision::WRITERS,
            )?,
        })
    }
}

/// `topic`, from its `writers` alone unless `anybody` may write it.
fn from(
    bus: &Bus,
    anybody: bool,
    topic: &str,
    of: &str,
    writers: &'static [Writer],
) -> io::Result<Subscriber> {
    if anybody {
        bus.subscribe_typed(topic, NAME, of)
    } else {
        bus.subscribe_from(topic, NAME, of, writers)
    }
}

/// An ask that is open.
struct Open {
    /// Its goal, as the action server names it.
    goal: String,
    /// None for a recording: its sound is read, not made.
    making: Option<Making>,
    /// The first voice that couldn't say it.
    passed: Option<(Provider, Fault)>,
}

/// The lamp's own lines, kept as sound ([`Keep`]).
struct Kept {
    keep: Keep,
    /// Which they are now, in the lamp's language.
    lines: Box<dyn Fn() -> Vec<String>>,
    /// A voice may be able to make what is missing: at the start, and since one said something whole.
    due: bool,
    making: Option<JoinHandle<()>>,
}

pub struct Serve {
    doors: Doors,
    desk: Desk,
    open: HashMap<String, Open>,
    /// The folders whose recordings it plays.
    recordings: Vec<PathBuf>,
    /// Those with the lamp's own words among its recordings.
    notices: Vec<PathBuf>,
    /// The lines whose sound it keeps.
    kept: Option<Kept>,
    /// `pai-sound` has let go of what one that ran before had said and not ended.
    begun: bool,
    /// When `pai-sound` last told something, or was last handed something: until this passes, what it was handed is
    /// under way.
    under_way_until: u64,
    /// Whose voice it speaks in now.
    voices: Box<dyn Fn() -> Vec<Setting>>,
    services: Vec<(Setting, Arc<Service>)>,
    /// The relay's nearer server for the lamp's own voice.
    near: Near,
    on: Handle,
    news: (mpsc::Sender<News>, mpsc::Receiver<News>),
    play: Publisher,
    phrases: Publisher,
    sayings: Publisher,
    ends: ActEnds,
    /// Its own words, each until the world has read it.
    untaken: Untaken,
    missed: Publisher,
    lines: Publisher,
    now: Publisher,
    /// `voice/now` as it was last said.
    answered: Option<VoiceNow>,
    state: Publisher,
    /// The state told last, and when.
    told: Option<(VoiceState, u64)>,
    bus: Bus,
    /// Until when the newest hold and the newest turn stand, if nobody says them again.
    hold_until: Option<u64>,
    turn_until: Option<u64>,
    /// The line somebody is saying, or said last.
    line: Option<String>,
    /// Whether `pai-act` is there, which brings the pieces of a talk.
    act: ActIn,
    /// The voice that couldn't say the last answer, though it was to be its first.
    passed: Option<(Provider, Fault)>,
}

/// Its one act, by name.
const SAYS: &str = "say";

/// `ask` is the lamp's voice's from here on, until its end is told. A no if its asker no longer waits.
fn writes_down(ends: &ActEnds, ask: &Ask, deadline: Instant) -> Result<(), &'static str> {
    let held = ActHeldAsk {
        id: ask.id.clone(),
        cause: ask.cause.clone(),
        who: Actor::Voice,
        what: SAYS.to_owned(),
        at_us: ask.asked_us.max(1),
    };
    let taken = ends.holds().takes_also_unwritten(held, deadline);
    taken.then_some(()).ok_or("too_late")
}

/// The end of what holds for `long` from `now_us`.
fn lasts(now_us: u64, long: Duration) -> u64 {
    now_us + long.as_micros() as u64
}

/// By when `pai-sound` has told more of what it plays: it does so all the while, and what it told last holds this long.
fn tells_by(now_us: u64) -> u64 {
    let holds = SpeakerPlayed::declaration().lifespan_ms.unwrap_or_default();
    lasts(now_us, Duration::from_millis(holds))
}

/// What it tells of itself couldn't be told, or not be kept: said in the journal, and it goes on. Whoever reads it may miss
/// something; whoever listens to the lamp may not. (A lamp whose `/run` was full was silent for three minutes, 28 Dec 2026.)
/// A publisher says it once for each such time.
fn told_or_not<T>(what: &str, told: io::Result<T>) -> Option<T> {
    told.inspect_err(|error| eprintln!("pai-speak: {what} isn't told: {error}"))
        .ok()
}

/// The messages that wait on `subscriber`.
fn waiting(subscriber: &mut Subscriber) -> impl Iterator<Item = Message> + '_ {
    std::iter::from_fn(|| subscriber.recv(Duration::ZERO).ok().flatten())
}

impl Serve {
    pub fn on(
        bus: &Bus,
        doors: Doors,
        voices: impl Fn() -> Vec<Setting> + 'static,
    ) -> io::Result<Self> {
        let mut serve = Self {
            doors,
            desk: Desk::default(),
            open: HashMap::new(),
            near: Near::default(),
            voices: Box::new(voices),
            services: Vec::new(),
            on: runtime()?,
            news: mpsc::channel(),
            play: bus.publisher_declared(SpeakerPlay::TOPIC, &SpeakerPlay::declaration(), NAME)?,
            phrases: bus.publisher_declared(
                VoicePhrase::TOPIC,
                &VoicePhrase::declaration(),
                NAME,
            )?,
            sayings: bus.publisher_declared(
                VoiceSaying::TOPIC,
                &VoiceSaying::declaration(),
                NAME,
            )?,
            ends: ActEnds::on(bus, NAME)?,
            untaken: Untaken::default(),
            missed: bus.publisher_declared(Missed::TOPIC, &Missed::declaration(), NAME)?,
            lines: bus.publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), NAME)?,
            now: bus.publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), NAME)?,
            answered: None,
            state: bus.publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), NAME)?,
            told: None,
            bus: bus.clone(),
            hold_until: None,
            turn_until: None,
            line: None,
            act: ActIn::on(bus.clone(), None),
            passed: None,
            recordings: Vec::new(),
            notices: Vec::new(),
            kept: None,
            begun: false,
            under_way_until: 0,
        };
        // Before the first ask is taken: whoever waits for the end of what the last voice had learns by
        // it that nobody will tell.
        serve.says_now();
        Ok(serve)
    }

    /// It hears by the ReSpeaker Lite: a line begun over its voice doesn't stand it still until a word (#13224).
    pub fn on_a_lite(mut self) -> Self {
        self.desk = Desk::on_a_lite();
        self
    }

    /// What it says is stamped with its bus's clock: a scene's on the virtual lamp, whose readers judge its age by that.
    pub fn on_a_scene(mut self) -> Self {
        for publisher in [
            &mut self.play,
            &mut self.phrases,
            &mut self.sayings,
            &mut self.lines,
            &mut self.missed,
            &mut self.now,
            &mut self.state,
        ] {
            publisher.stamp_monotonic_clock();
        }
        self.ends.stamp_monotonic_clock();
        self
    }

    /// The time now, on its bus's clock.
    fn now_us(&self) -> u64 {
        self.bus.now().monotonic_us
    }

    /// The folders whose recordings it plays; none without. They are other programs': a skill's, a paired computer's.
    pub fn playing(mut self, folders: Vec<PathBuf>) -> Self {
        self.recordings = folders;
        self
    }

    /// The folders with the lamp's own words, recorded for a time with no network: they are as loud as it speaks, whoever has
    /// them played.
    pub fn with_notices(mut self, folders: Vec<PathBuf>) -> Self {
        self.notices = folders;
        self
    }

    /// Keeps the sound of `lines` in `keep`, for when no voice can make it; none without.
    pub fn keeping(mut self, keep: Keep, lines: impl Fn() -> Vec<String> + 'static) -> Self {
        self.kept = Some(Kept {
            keep,
            lines: Box::new(lines),
            due: true,
            making: None,
        });
        self
    }

    /// Makes what is missing of them, while nothing is said: an ask never waits behind it.
    fn keeps(&mut self) {
        let idle = self.open.is_empty();
        let Some(kept) = &mut self.kept else { return };
        if !idle {
            if let Some(making) = kept.making.take().filter(|making| !making.is_finished()) {
                making.abort();
                kept.due = true;
            }
            return;
        }
        if !std::mem::take(&mut kept.due) {
            return;
        }
        let (keep, lines) = (kept.keep.clone(), (kept.lines)());
        let voices = self.voices();
        let making = self.on.spawn(keep.make(lines, voices));
        if let Some(kept) = &mut self.kept {
            kept.making = Some(making);
        }
    }

    /// The relay's nearer server for the lamp's own voice; the relay's own address without.
    pub fn nearer(mut self, near: Near) -> Self {
        self.near = near;
        self
    }

    /// How it is, for `diagnostics`: which voice was set and couldn't speak in the last answer, so that
    /// a person whose own key is refused can be told.
    pub fn is(&self) -> Diagnostic {
        let Some((provider, why)) = self.passed else {
            return Diagnostic::ok(NAME);
        };
        let is = Diagnostic::new(Level::Warn, NAME, "a voice can't speak; the next one does")
            .with("voice", format!("{provider:?}").to_lowercase());
        match why {
            Fault::Refused(status) => is.with("refused", status),
            why => is.with("failed", format!("{why:?}").to_lowercase()),
        }
    }

    /// One look at all that came, and what follows from it.
    pub fn step(&mut self) -> io::Result<()> {
        let most = if self.open.is_empty() { REST } else { STEP };
        let doors = &self.doors;
        ready_or(
            [
                &doors.played,
                &doors.stops,
                &doors.hold,
                &doors.may_say,
                &doors.turns,
                &doors.verdicts,
                &doors.pauses,
                &doors.decisions,
            ],
            Some(doors.goals.goal_fd()),
            most,
        )?;
        self.is_told();
        self.asked()?;
        if self.act.left() {
            eprintln!(
                "pai-speak: pai-act is gone ({}): no more of a talk comes",
                self.act.why()
            );
            self.desk.act_gone();
        }
        for News { ask, nth, made } in self.news.1.try_iter() {
            let Some(talk) = self.desk.words(&ask) else {
                continue;
            };
            match made {
                Made::Sound(samples) => talk.sound(nth, &samples),
                Made::Whole => {
                    talk.sounded(nth);
                    let words = self.open.get(&ask).filter(|open| open.making.is_some());
                    self.passed = words.map_or(self.passed, |open| open.passed);
                    if let Some(kept) = self.kept.as_mut().filter(|_| words.is_some()) {
                        kept.due = true;
                    }
                }
                Made::Passed(voice, why) => {
                    eprintln!(
                        "pai-speak: {voice:?} can't say it ({why:?}); the next voice is asked"
                    );
                    if let Some(open) = self.open.get_mut(&ask) {
                        open.passed.get_or_insert((voice, why));
                    }
                }
                Made::Lost(why) => {
                    eprintln!("pai-speak: {ask}: a part of it has no sound ({why:?})");
                    talk.lost(nth);
                }
            }
        }
        let now_us = self.now_us();
        for message in waiting(&mut self.doors.played) {
            if let Ok(played) = message.parse::<SpeakerPlayed>()
                && played.check().is_ok()
            {
                self.begun |= played.of.is_none();
                self.under_way_until = tells_by(now_us);
                self.desk.played(&played);
            }
        }
        self.desk.rings_out();
        self.make();
        // Asked again: what came since the first look may have taken a while (a file read, an ask written down).
        self.holds();
        self.sound()?;
        self.told();
        self.keeps();
        self.says_now();
        self.says_state()
    }

    /// What people and the gate say, up to now.
    fn is_told(&mut self) {
        let now_us = self.now_us();
        for message in waiting(&mut self.doors.stops) {
            if let Some(stop) = GateStop::read(&message).filter(|stop| stop.fresh(now_us)) {
                self.desk.stop(&stop);
            }
        }
        self.holds();
        self.hears();
    }

    fn asked(&mut self) -> io::Result<()> {
        while let Some(cancel) = self.doors.goals.recv_cancel(Duration::ZERO)? {
            // Its asker takes it back for what it heard, which was said before that and is here by now: whoever said that
            // ends it.
            self.is_told();
            let ask = self
                .open
                .iter()
                .find(|(_, open)| open.goal == cancel.goal_id);
            if let Some((ask, _)) = ask {
                self.desk.cancel(ask);
            }
        }
        while let Some(goal) = self.doors.goals.recv_goal(Duration::ZERO)? {
            // An ask's times are the host's, also in a scene; what the desk weighs them against is its bus's.
            let (hosts_us, now_us) = (monotonic_us(), self.now_us());
            let goals = &mut self.doors.goals;
            match door::read(&goal, hosts_us).map(|read| read.on_the_bus(hosts_us, now_us)) {
                Ok(Read::More(piece)) => match self.desk.more(piece) {
                    Ok(()) => {
                        let id = goals.accept(goal)?;
                        let done =
                            goals.finish(&id, Result_::Succeeded, &json!({"outcome": "taken"}));
                        told_or_not("a piece taken", done);
                    }
                    Err(why) => goals.refuse(goal, why)?,
                },
                Err(why) => self.says_no(goal, why)?,
                Ok(Read::First(ask, piece)) => {
                    let id = ask.id.clone();
                    let voices = match ask.voice.as_deref() {
                        None => Ok(self.voices()),
                        Some(name) => self.named(name),
                    };
                    let taken = voices.and_then(|voices| {
                        writes_down(&self.ends, &ask, goal.deadline)?;
                        self.desk.ask(*ask, piece)?;
                        Ok(voices)
                    });
                    match taken {
                        Ok(voices) => {
                            let Some(goal) = self.accepts(goal, &id) else {
                                continue;
                            };
                            let making =
                                Making::new(&id, voices, self.news.0.clone(), self.on.clone())
                                    .keeping(self.kept.as_ref().map(|kept| kept.keep.clone()));
                            self.takes(id, goal, Some(making));
                        }
                        Err(why) => self.says_no(goal, why)?,
                    }
                }
                Ok(Read::Play(ask, file)) => {
                    // A warning's clip is as loud as its file as well: nobody asks for one. So is what a person set to sound at its
                    // time, their song at seven: it is to wake them, and by then a skill plays it.
                    let as_it_is = ask.whose == pai_msgs::ActFor::Person || ask.warns || ask.rings;
                    let id = ask.id.clone();
                    let taken = writes_down(&self.ends, &ask, goal.deadline);
                    match taken.and_then(|()| self.desk.play(*ask)) {
                        Ok(()) => {
                            let Some(goal) = self.accepts(goal, &id) else {
                                continue;
                            };
                            self.read(&id, file, as_it_is)?;
                            self.takes(id, goal, None);
                        }
                        Err(why) => self.says_no(goal, why)?,
                    }
                }
                Ok(Read::Own(ask, sound)) => {
                    let samples = own_sound::samples(sound, &ask.id);
                    self.sounds(goal, ask, &samples)?;
                }
                Ok(Read::Ring(ask)) => {
                    self.sounds(goal, ask, &own_sound::ring(Ring::Timer).samples)?;
                }
            }
        }
        Ok(())
    }

    /// `goal` is a sound made here, with no words.
    fn sounds(&mut self, goal: Goal, ask: Box<Ask>, samples: &[i16]) -> io::Result<()> {
        let id = ask.id.clone();
        let taken = writes_down(&self.ends, &ask, goal.deadline);
        if let Err(why) = taken.and_then(|()| self.desk.play(*ask)) {
            return self.says_no(goal, why);
        }
        let Some(goal) = self.accepts(goal, &id) else {
            return Ok(());
        };
        if let Some(talk) = self.desk.words(&id) {
            talk.sound(0, samples);
            talk.sounded(0);
        }
        self.takes(id, goal, None);
        Ok(())
    }

    /// The goal of the ask `id`, which stands on the list. With no room for one more it isn't done.
    fn accepts(&mut self, goal: Goal, id: &str) -> Option<String> {
        let ask = door::named(&goal);
        match self.doors.goals.accept(goal) {
            Ok(goal) => Some(goal),
            Err(error) => {
                eprintln!("pai-speak: {id} isn't taken: {error}");
                self.desk.cancel(id);
                self.not_taken(ask, "busy");
                None
            }
        }
    }

    /// Refuses `goal`. Whoever says no to an ask tells its end: its asker may have stopped waiting for
    /// the answer (contract 0.336).
    fn says_no(&mut self, goal: Goal, why: &str) -> io::Result<()> {
        let ask = door::named(&goal);
        let refused = self.doors.goals.refuse(goal, why);
        self.not_taken(ask, why);
        refused
    }

    fn not_taken(&mut self, ask: Option<(String, Option<String>)>, why: &str) {
        let Some((ask, cause)) = ask else {
            return;
        };
        let now_us = self.now_us();
        let told = RobotOutcome {
            ask,
            cause,
            who: Actor::Voice,
            what: SAYS.to_owned(),
            outcome: Went::Dropped,
            effect: None,
            changes: Vec::new(),
            why: Some(why.to_owned()),
            by: None,
            by_ask: None,
            from: None,
            at_us: now_us,
            took_ms: 0,
            undone: Vec::new(),
            heard: None,
        };
        self.ended(now_us, &told);
    }

    /// `end` is told. One that can't go out now stands on the list and goes out by itself, so the voice
    /// speaks on.
    fn ended(&mut self, now_us: u64, end: &RobotOutcome) {
        if let Err(error) = self.ends.tell(now_us, end) {
            eprintln!("pai-speak: {}: its end is told later: {error}", end.ask);
        }
    }

    /// One of the lamp's lines is told.
    fn says(&mut self, now_us: u64, line: &SaidLine) {
        told_or_not(SaidLine::TOPIC, self.lines.publish_json(now_us, line));
        let line = serde_json::to_value(line).ok();
        // Said this very moment: never one of the time before the world that is there.
        let _ = line.and_then(|line| self.untaken.said(SaidLine::TOPIC, now_us, line));
    }

    /// `world/state` came. Has `pai-world` begun anew, it is told what it can't have heard of this program's.
    fn world_is_there(&mut self, world: &Message) {
        let forgot_us = || {
            let world = world.parse::<serde_json::Value>().ok()?;
            world["happened"]["forgot_us"].as_u64()
        };
        let header = &world.header;
        let missed = (self.untaken).world(&header.boot, header.at_us, forgot_us);
        let now_us = self.bus.now().monotonic_us;
        if let Err(error) = self.untaken.say(&mut self.missed, now_us, missed) {
            eprintln!("pai-speak: {} not said: {error}", Missed::TOPIC);
        }
    }

    /// The services of the voices as they are set now. One that is set as before stays, with its
    /// open connection.
    fn voices(&mut self) -> Arc<Vec<Arc<Service>>> {
        let mut now = Vec::new();
        for (setting, near) in with_nearer((self.voices)(), &self.near) {
            let kept = self.services.iter().find(|(was, _)| *was == setting);
            let service = match kept {
                Some((_, service)) => service.clone(),
                None => match near.map_or_else(
                    || Service::new(setting.clone()),
                    |near| Service::nearer(setting.clone(), near),
                ) {
                    Ok(service) => Arc::new(service),
                    Err(why) => {
                        eprintln!("pai-speak: a voice can't be asked ({why:?})");
                        continue;
                    }
                },
            };
            now.push((setting, service));
        }
        self.services = now;
        let services = self.services.iter();
        Arc::new(services.map(|(_, service)| service.clone()).collect())
    }

    /// The lamp's own service in another of its voices, and nobody in its stead: it is asked to be
    /// heard in that voice.
    fn named(&self, voice: &str) -> Result<Arc<Vec<Arc<Service>>>, &'static str> {
        let own = (self.voices)().pop();
        let own = own.filter(|own| own.provider == Provider::ElevenLabs);
        let mut setting = own.ok_or("no_such_voice")?;
        voice.clone_into(&mut setting.voice);
        let service = Service::new(setting).map_err(|_| "no_such_voice")?;
        Ok(Arc::new(vec![Arc::new(service)]))
    }

    /// Ask for the sound of every part that has its words.
    fn takes(&mut self, id: String, goal: String, making: Option<Making>) {
        self.open.entry(id).or_insert(Open {
            goal,
            making,
            passed: None,
        });
    }

    /// The recording's sound, read beside this loop: a slow disk makes no gap in what sounds now. A clip that no person
    /// asked for is no louder than a sound of the lamp's own; `as_it_is`: one they asked for, or a warning's.
    fn read(&self, ask: &str, file: PathBuf, as_it_is: bool) -> io::Result<()> {
        let (ask, news) = (ask.to_owned(), self.news.0.clone());
        let (clips, notices) = (self.recordings.clone(), self.notices.clone());
        thread::Builder::new()
            .name("speak-recording".to_owned())
            .spawn(move || {
                let clip = |_| -> io::Result<Vec<i16>> {
                    let samples = recording::read(&file, &clips)?;
                    Ok(match as_it_is {
                        true => samples,
                        false => recording::no_louder_than_its_own(samples),
                    })
                };
                let made = match recording::read(&file, &notices).or_else(clip) {
                    Ok(samples) => vec![Made::Sound(samples), Made::Whole],
                    Err(why) => {
                        eprintln!("pai-speak: {ask}: its recording can't be read ({why})");
                        vec![Made::Lost(Fault::NoSound)]
                    }
                };
                for made in made {
                    // Nobody reads it any more: the program ends.
                    let _ = news.send(News {
                        ask: ask.clone(),
                        nth: 0,
                        made,
                    });
                }
            })?;
        Ok(())
    }

    fn make(&mut self) {
        for (ask, open) in &mut self.open {
            if let Some(talk) = self.desk.words(ask) {
                while let Some((nth, words)) = talk.to_ask() {
                    if let Some(making) = &mut open.making {
                        if crate::service::has_words(&words) {
                            making.make(nth, words);
                        } else {
                            // Keep the character offsets for later marks. This part
                            // is complete without asking a voice for sound.
                            talk.sounded(nth);
                        }
                    }
                }
            }
        }
    }

    /// Hand the speaker what is due of the ask that sounds.
    fn sound(&mut self) -> io::Result<()> {
        let now_us = self.now_us();
        let nothing_told = now_us >= self.under_way_until;
        if !self.begun {
            if !nothing_told {
                return Ok(());
            }
            // One that died in the middle of an ask left it without an end, and what comes after it would
            // wait behind it for ever. Said until it is answered; with no `pai-sound` there is none.
            let all = SpeakerPlay {
                drop: true,
                ..SpeakerPlay::default()
            };
            let sent = (self.play).publish_bytes(now_us, Audio::ENCODING, &all.block(&[])?);
            // It may have come all the same: whoever plays it tells.
            let sent = told_or_not(SpeakerPlay::TOPIC, sent).unwrap_or_default();
            if sent.delivered + sent.dropped > 0 {
                self.under_way_until = tells_by(now_us);
                return Ok(());
            }
        }
        let Some(talk) = self.desk.sounding() else {
            return Ok(());
        };
        let mut handed = false;
        while let Some(block) = talk.way.due() {
            let payload = block.header.block(&block.samples)?;
            let sent = self.play.publish_bytes(now_us, Audio::ENCODING, &payload);
            // It may have come all the same. Said again at the next look, it is passed over where it did.
            let Some(sent) = told_or_not(SpeakerPlay::TOPIC, sent) else {
                return Ok(());
            };
            if sent.delivered == 0 {
                if sent.dropped == 0 {
                    talk.way.nobody();
                }
                return Ok(());
            }
            talk.way.taken(block);
            handed = true;
        }
        if nothing_told
            && !handed
            && let Some(block) = talk.way.again()
        {
            let payload = block.header.block(&block.samples)?;
            let sent = self.play.publish_bytes(now_us, Audio::ENCODING, &payload);
            told_or_not(SpeakerPlay::TOPIC, sent);
            handed = true;
        }
        if handed {
            self.under_way_until = tells_by(now_us);
        }
        Ok(())
    }

    /// What the gate holds. One that says nothing any more holds nothing.
    fn holds(&mut self) {
        let now_us = self.now_us();
        for message in waiting(&mut self.doors.hold) {
            let hold = message.parse::<GateHold>().ok();
            if let Some(hold) = hold.filter(|hold| hold.check().is_ok()) {
                self.hold_until = Some(lasts(now_us, GateHold::LASTS));
                self.desk.hold(Some(hold));
            }
        }
        if self.hold_until.take_if(|by| *by <= now_us).is_some() {
            self.desk.hold(None);
        }
        for message in waiting(&mut self.doors.may_say) {
            let may = message.parse::<GateMaySay>().ok();
            if let Some(may) = may.filter(|may| may.check().is_ok()) {
                self.desk.may_say(may);
            }
        }
    }

    /// Who talks, and to whom. A turn that nobody renews is over, and nobody hears where no hearing is.
    fn hears(&mut self) {
        let now_us = self.now_us();
        let mut begins = false;
        for message in waiting(&mut self.doors.turns) {
            let turn = message.parse::<HearingTurn>().ok();
            if let Some(turn) = turn.filter(|turn| turn.check().is_ok()) {
                let newest = self.line.as_ref() == Some(&turn.line);
                if turn.state != TurnState::Ended {
                    self.turn_until = Some(lasts(now_us, HearingTurn::LASTS));
                    if !newest {
                        self.line = Some(turn.line.clone());
                        begins = true;
                    }
                } else if newest {
                    // An older line's end is told again once its words are read: it ends nobody else's.
                    self.turn_until = None;
                }
                self.desk.talks(Some(turn));
            }
        }
        // Somebody begins to speak: the lamp may have something to say right after.
        if begins && let Some(first) = self.voices().first().cloned() {
            self.on.spawn(async move { first.ready().await });
        }
        let lapsed = self.turn_until.take_if(|by| *by <= now_us).is_some();
        if lapsed || self.doors.turns.notices().contains(&Notice::SourceGone) {
            self.desk.talks(None);
        }
        // Looked at while something rings alone: whoever sits up without a word is awake too.
        // Each of them counts for what it has read by then, the newest tells how it is.
        let mut world = None;
        for state in waiting(&mut self.doors.world).collect::<Vec<_>>() {
            self.world_is_there(&state);
            world = Some(state);
        }
        if self.desk.rings_on()
            && let Some(world) = world.as_ref()
            && let Ok(world) = world.parse::<serde_json::Value>()
            && let Some(at_us) = world["signals"]["stirred_us"].as_u64()
        {
            self.desk.stirred(at_us);
        }
        // Read before the pauses and gone by after them: what the mind says of a line on `call/pause` before its verdict is
        // here by then, and isn't missed between the two.
        let verdicts: Vec<_> = waiting(&mut self.doors.verdicts).collect();
        for message in waiting(&mut self.doors.pauses) {
            let said = message.parse::<CallPause>().ok();
            if let Some(said) = said.filter(|said| said.check().is_ok()) {
                self.desk.so_far(&said);
            }
        }
        for message in verdicts {
            // Another mind than before counts anew: what the last one had still to say nobody says.
            if message.gap > 0 || message.publisher_restarted {
                self.desk.missed_a_verdict();
            }
            let verdict = message.parse::<CallVerdict>().ok();
            if let Some(verdict) = verdict.filter(|verdict| verdict.check().is_ok()) {
                self.desk.judged(&verdict);
            }
        }
        // Taken before the verdicts and gone by after them: of what the world knows the mind's own word is here by then, unless it was
        // lost. The mind's own says more, as which answer a line leaves alone.
        self.hears_of_the_lost(world.as_ref());
        for message in waiting(&mut self.doors.decisions) {
            let decision = message.parse::<MindDecision>().ok();
            if let Some(decision) = decision.filter(|decision| decision.check().is_ok()) {
                self.desk.decided(&decision);
            }
        }
        if (self.doors.decisions.notices()).contains(&Notice::SourceGone) {
            self.desk.mind_gone();
        }
    }

    /// The mind's last word on a line for which something waits, where it never came: as the world has it.
    fn hears_of_the_lost(&mut self, world: Option<&Message>) {
        let waits = self.desk.waits_for_a_word();
        let Some(world) = world.filter(|_| !waits.is_empty()) else {
            return;
        };
        let world = world.parse::<serde_json::Value>().unwrap_or_default();
        let Ok(happened) = WorldHappened::deserialize(&world["happened"]) else {
            return;
        };
        let in_need = world["signals"]["in_need_us"].is_u64();
        for line in waits {
            // It may stand in an entry of its own.
            let of_it = |one: &&Happened| one.r#ref.as_ref() == Some(&line);
            let of_it = || happened.entries.iter().rev().filter(of_it);
            let first = || of_it().find_map(|one| one.heard.as_ref()?.called);
            if let Some(called) = of_it().find_map(|one| one.judged).or_else(first) {
                self.desk.told_by_the_world(&line, called.open, in_need);
            }
        }
    }

    /// Which person's line it answers, and where that answer stands still, as that changes and once a second. While it is said the mind
    /// knows that its answer is on its way, however long that takes, and takes nothing back.
    fn says_now(&mut self) {
        let now_us = self.now_us();
        let (answers, owed) = self.desk.answers().unzip();
        let owed = owed.unwrap_or(false);
        let silent = self.desk.silent();
        let every = VoiceNow::EVERY.as_micros() as u64;
        let said = (self.answered.as_ref()).is_some_and(|now| {
            now.answers.as_deref() == answers
                && now.owed == owed
                && (now.silent, now.heard) == (silent.is_some(), silent.flatten())
                && now_us < now.at_us + every
        });
        if !said {
            let now = VoiceNow {
                answers: answers.map(str::to_owned),
                at_us: now_us,
                owed,
                silent: silent.is_some(),
                heard: silent.flatten(),
            };
            told_or_not(VoiceNow::TOPIC, self.now.publish_json(now_us, &now));
            self.answered = Some(now);
        }
    }

    /// Whether it speaks, or thinks of what to say: as that changes, and once a second.
    fn says_state(&mut self) -> io::Result<()> {
        let now_us = self.now_us();
        let state = self.desk.state();
        let state = VoiceState {
            state,
            remark: self.desk.remarks(),
            holds: self.desk.holds_the_rest(),
        };
        let again = |(told, at): (VoiceState, u64)| {
            told != state || now_us >= at + VoiceState::LASTS.as_micros() as u64 / 3
        };
        if self.told.is_none_or(again) {
            self.told = Some((state, now_us));
            // The mind shows itself on this topic also while it has nothing to say.
            let minds = self.bus.publishers(MindDecision::TOPIC)?;
            self.desk
                .judged_by(minds.into_iter().map(|mind| mind.boot).collect());
            told_or_not(VoiceState::TOPIC, self.state.publish_json(now_us, &state));
        }
        Ok(())
    }

    fn told(&mut self) {
        let now_us = self.now_us();
        for tell in self.desk.tell(now_us) {
            match tell {
                Tell::Begun { ask, at_us } => {
                    if !self.open.contains_key(&ask.id) {
                        continue;
                    }
                    if let Some(line) = ask.line.as_ref().filter(|line| !of_a_talk(line)) {
                        self.says(now_us, line);
                    }
                    let begun = json!({"event": "begun", "at_us": at_us});
                    let Some(open) = self.open.get(&ask.id) else {
                        continue;
                    };
                    let begun = self.doors.goals.feedback(&open.goal, &begun);
                    told_or_not("that it has begun", begun);
                    let took_ms = at_us.saturating_sub(ask.asked_us) / 1_000;
                    let ids = (ask.id.as_str(), ask.cause.as_deref());
                    let started =
                        ActProgress::started(ids, ActSort::Speech, SAYS.to_owned(), at_us, took_ms);
                    told_or_not(ActProgress::TOPIC, self.ends.goes_on(&started));
                }
                Tell::Phrase { of, mark, at_us } => {
                    self.phrase(of, Some(mark), at_us, None);
                }
                Tell::Saying(saying) => {
                    let told = self.sayings.publish_json(now_us, &saying);
                    told_or_not(VoiceSaying::TOPIC, told);
                }
                Tell::Over(end) => self.over(*end, now_us),
            }
        }
    }

    fn phrase(&mut self, of: String, mark: Option<String>, at_us: u64, ended: Option<PhrasesEnd>) {
        let phrase = VoicePhrase {
            of,
            mark,
            at_us,
            ended,
        };
        let told = (self.phrases).publish_json(self.bus.now().monotonic_us, &phrase);
        told_or_not(VoicePhrase::TOPIC, told);
    }

    fn over(&mut self, end: Outcome, now_us: u64) {
        let id = end.ask.id.clone();
        let Some(open) = self.open.remove(&id) else {
            return;
        };
        // A cut can fall inside the first word. A completed talk can be
        // punctuation alone, with no sound at all.
        let heard = end.outcome == Went::Cut || end.heard > 0;
        let line = end
            .ask
            .line
            .as_ref()
            .filter(|line| of_a_talk(line) && heard);
        if let Some(line) = line.filter(|line| !line.text.trim().is_empty()) {
            self.says(now_us, line);
        }
        // One given up before its first word has no phrase: the end of its ask is the end of what was
        // marked in it (contract 0.254), and a newer answer to that line keeps its own.
        if end.marked && heard {
            let how = if end.outcome == Went::Did {
                PhrasesEnd::Done
            } else {
                PhrasesEnd::Cut
            };
            self.phrase(end.ask.speech().to_owned(), None, now_us, Some(how));
        }
        let (result, outcome) = match (end.outcome, end.why) {
            (Went::Did, _) => (Result_::Succeeded, "spoken"),
            (_, Some("cancelled")) => (Result_::Cancelled, "cancelled"),
            (_, Some("expired")) => (Result_::Failed, "expired"),
            (Went::Failed, _) => (Result_::Failed, "unavailable"),
            _ => (Result_::Failed, "dropped"),
        };
        let done = (self.doors.goals).finish(&open.goal, result, &json!({"outcome": outcome}));
        told_or_not("how it ended", done);
        let told = RobotOutcome {
            ask: id,
            cause: end.ask.cause,
            who: Actor::Voice,
            what: SAYS.to_owned(),
            outcome: end.outcome,
            effect: None,
            changes: Vec::new(),
            why: end.why.map(str::to_owned),
            by: end.by,
            by_ask: None,
            from: None,
            at_us: now_us,
            took_ms: now_us.saturating_sub(end.ask.asked_us) / 1_000,
            undone: Vec::new(),
            heard: Some(end.heard),
        };
        self.ended(now_us, &told);
    }
}
