//! `pai-act`, the shared action layer (the design page's row 19, the
//! Curious Lamp, 23 Dec 2026). The lamp's own minds, the stream
//! (`pai-thought`), the reflexes (`pai-attention`, `pai-expression`) and the
//! talker, each say what they want done on `act/request`. `pai-act` gives
//! each device one turn at a time by one fixed rank ([`pai_msgs::rank`],
//! [`turns`]) and is the one writer of what the lamp's minds ask the parts:
//!
//! - `body`: `body/move`, by name.
//! - `light`: `light/request`.
//! - `talk`: `mind/moment`'s `talk`: the talker words it.
//! - `skill`: `skills/run`.
//! - `call`: the speaker's volume by `volume/call` (`pai-sound`'s), the light by `light/call`, a
//!   timer or reminder by `schedule/call`, as `timer` is ([`pai_msgs::Actor::of_ask`]), and any
//!   other is refused here, since nobody does it; a setting that isn't the volume, its own program ([`settings`]).
//! - `note`: `memory/note`.
//! - `task`: work under way stopped, or the person's computer signed in ([`tasks`]). Its start is
//!   asked of `pai-tasks` itself.
//!
//! It decides nothing about meaning: no word lists, no paces, no caps (the
//! product owner, 23 Dec 2026). Only safety and privacy hold: an unheard or
//! stale gate, a `gate/hold`, the mute and the slide. Each act's outcome
//! comes on `act/progress` under the request's id, and `act/turns` says
//! what became of each request, with codes and never words.
//!
//! A person's app and paired computer ask the volume here too; their light and
//! moves keep their own ways to the parts, above the rank.

pub mod acts;
mod alone;
#[cfg(test)]
mod alone_tests;
pub mod carried;
mod fold;
pub mod opening;
mod own_face;
pub mod phrases;
mod pieces;
mod playing;
pub mod poses;
mod record;
mod rung;
mod settings;
mod talks;
pub mod tasks;
mod tellings;
pub mod turns;
mod voice;

use pai_bus::{
    Bus, Subscriber,
    service::{Client, Request, Server},
};
use pai_msgs::{
    ActAskReply, ActNow, ActProgress, ActRequest, ActTurn, ActionKind, BodyLease, BodyNow,
    GateHold, GateMaySay, LeaseState, Missed, Priority, TasksProgress, Went, body_command,
    memory_note,
};
use serde_json::{Value, json};
use std::{
    io,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

/// How it names itself in its asks' claims.
pub const SOURCE: &str = "pai-act";
/// How it names itself on the bus, as a publisher and a caller: a bus name
/// is `[a-z][a-z0-9_]`.
pub const BUS_NAME: &str = ActRequest::READER;
/// The talker's service and the skills', with the types they are declared as.
pub const MIND_MOMENT_SERVICE: &str = "mind/moment";
pub const MIND_MOMENT_TYPE: &str = "pai_msgs/MindMoment";
pub const SKILLS_RUN_SERVICE: &str = "skills/run";
pub const SKILLS_RUN_TYPE: &str = "pai_msgs/SkillsRun";
pub const SCHEDULE_CALL_SERVICE: &str = "schedule/call";
pub const SCHEDULE_CALL_TYPE: &str = "pai_msgs/ScheduleCall";
/// `pai-light`'s private service: a light asked for by name (`docs/light.md`).
pub const LIGHT_CALL_SERVICE: &str = "light/call";
pub const LIGHT_CALL_TYPE: &str = "pai_msgs/LightCall";
use pai_ipc::act_ends::{self, Where};
/// A kept topic not renewed in this long is taken as gone.
use pai_ipc::start_asks::{STALE_US, Verdicts, world_holds};
/// A talk is worded and begun within this or not at all.
pub const TALK_WITHIN_MS: u64 = 3_000;
/// The talker answers by its deadline; past this more, its answer is lost.
const TALK_ANSWER_GRACE_MS: u64 = 1_500;
/// A part that didn't answer in time: it may have taken the ask.
const NO_ANSWER: &str = "no_answer";
/// The talker answered, and left the talk unsaid.
const NOT_SAID: &str = "not_said";
/// What the voice says under an ask of its own, by name, on `act/progress`.
const SAY: &str = "say";
/// The voice had a talk's first piece after all, too late to tell: the talk was taken back from it.
const TAKEN_BACK: &str = "taken_back";
/// How long a part has to take or refuse an ask.
const ACT_WAIT: Duration = Duration::from_millis(1_500);
/// `gate/hold`'s one writer, as `gate/senses`' (`GateSenses::WRITERS`): what
/// holds the lamp for safety and privacy counts only from `pai-gate`.
pub const GATE_HOLD_WRITERS: &[pai_bus::Writer] =
    &[pai_bus::Writer::new("pai-gate.service", "pai")];
/// Who says `voice/phrase` (each marked phrase as it begins to sound, and each speech as it ends) and `voice/line`:
/// `pai-speak`.
pub const VOICE_PHRASE_WRITERS: &[pai_bus::Writer] =
    &[pai_bus::Writer::new("pai-speak.service", "pai")];

/// What the asks' thread sends back: an act, taken or refused by its part.
struct Answer {
    id: String,
    replied: Replied,
    /// The talk it answers for, whose end is told here: nothing else names it.
    talk: Option<Ended>,
    /// The talk whose first piece it answers for: told here when the voice never took it.
    say: Option<Ended>,
    /// The work for the agent, or the setting, it answers for: told here as far as its program
    /// doesn't ([`Replied::ends`]).
    work: Option<Ended>,
}

/// How the talker answered a talk.
#[derive(Debug, PartialEq)]
enum Worded {
    /// The voice has it, or may: the `voice/say` ask that carries the first words, when the talker
    /// named it.
    Said(Option<String>),
    Unsaid,
}

/// What a part said to an ask: taken, or refused with a short code; and its
/// note to the asker and its result, passed on as they came.
#[derive(Debug, Default, PartialEq)]
struct Replied {
    accepted: bool,
    why: String,
    next: Option<String>,
    result: Option<Value>,
    /// Of a talk, once the talker answered.
    worded: Option<Worded>,
    /// Of work for the agent, a setting, or a move the body was never asked: how the ask ended, when
    /// its program tells no end of it.
    ends: Option<Went>,
    /// The part said no itself, so it tells the end.
    told: bool,
    /// What it was about, before and after ([`Replied::telling`]).
    changes: Vec<pai_msgs::Change>,
    /// Its answer didn't come, and its part's list has how it ended.
    known: Option<Box<ActProgress>>,
    /// Its answer didn't come, and the list couldn't be read: looked at again.
    look_again: bool,
    /// Of a line that was weighed, whether it fits now; none within, `pai-mind` didn't say.
    fits: Option<Option<bool>>,
}

impl Replied {
    /// What it changed, where its part's answer says so and its end is told here.
    fn effect(&self) -> Option<pai_msgs::Effect> {
        let done = self.ends == Some(Went::Did);
        (self.result.as_ref().filter(|_| done)).and_then(pai_msgs::Effect::of_reply)
    }

    /// Of a setting or a skill's switch: what its part says it was and is goes on the end told here, which
    /// everybody reads. Of anything else asked here it stays in the reply to who asked.
    pub(crate) fn telling(self) -> Self {
        let changes = (self.result.as_ref()).map(pai_msgs::Change::of_reply);
        Self {
            changes: changes.unwrap_or_default(),
            ..self
        }
    }

    fn taken() -> Self {
        Self {
            accepted: true,
            ..Self::default()
        }
    }

    /// `why` is a code, as the contract has it: words in its place are told as `refused`.
    fn refused(why: &str) -> Self {
        let why = if pai_msgs::is_code(why) {
            why
        } else {
            "refused"
        };
        Self {
            why: why.into(),
            ..Self::default()
        }
    }

    /// The voice's own no, whose end it tells itself.
    fn told(why: &str) -> Self {
        Self {
            told: true,
            ..Self::refused(why)
        }
    }

    /// Its part was never asked, so its end is told here.
    fn ended(self, went: Went) -> Self {
        Self {
            ends: Some(went),
            ..self
        }
    }

    /// The call itself failed: its code, as `pai-mind` names them for its model.
    fn failed(error: &io::Error) -> Self {
        Self::refused(match error.kind() {
            io::ErrorKind::NotConnected => "not_there",
            io::ErrorKind::TimedOut => NO_ANSWER,
            io::ErrorKind::PermissionDenied => "not_allowed",
            io::ErrorKind::WouldBlock => "busy",
            _ => return Self::refused(&error.to_string()),
        })
    }
}

/// An act that ends here, since no part will tell how it went.
#[derive(Clone, Debug, PartialEq)]
struct Ended {
    ask: String,
    cause: Option<String>,
    who: pai_msgs::Actor,
    what: String,
}

impl Ended {
    /// The end of a request passed over. None for a note and a feeling, which no actor plays (they are
    /// passed over only when they say nothing), for an intention, which is asked of nobody, and for the light of
    /// a feeling, which is no act of its own.
    fn of(request: &ActRequest) -> Option<Self> {
        use pai_msgs::{ActionKind, Actor, RobotOutcome};
        if request.cause.as_deref() == Some(ActRequest::FEELING) {
            return None;
        }
        let named = |verb: &str, on: Option<&str>| {
            RobotOutcome::act(verb, on).unwrap_or_else(|| verb.to_owned())
        };
        let what = request.action.what.as_str();
        let (who, what) = match request.action.kind {
            ActionKind::Body => {
                let word = turns::body_word(what);
                let what = match request.pose() {
                    Some(pose) => named(ActRequest::POSE, Some(pose.name)),
                    None => named(RobotOutcome::MOVE, word.as_deref()),
                };
                (Actor::Body, what)
            }
            ActionKind::Act => (Actor::Body, named("act", Some(what.trim()))),
            ActionKind::Light => (Actor::Light, "light".to_owned()),
            ActionKind::Talk => (Actor::Voice, "talk".to_owned()),
            ActionKind::Skill => (Actor::Skills, named("run", Some(what))),
            ActionKind::Timer => (Actor::Schedule, "set_timer".to_owned()),
            ActionKind::Call => Self::of_call(what, &json!(request.action.args)),
            ActionKind::Task => (Actor::Tasks, "task".to_owned()),
            ActionKind::Feel
            | ActionKind::Note
            | ActionKind::Withdraw
            | ActionKind::Stop
            | ActionKind::Intention
            | ActionKind::Search => return None,
        };
        Some(Self {
            ask: request.id.clone(),
            cause: request.cause.clone(),
            who,
            what,
        })
    }

    /// Who does the call `name`, and the name its end has.
    fn of_call(name: &str, args: &Value) -> (pai_msgs::Actor, String) {
        let who = pai_msgs::Actor::of_ask(name, args);
        let on = match name {
            pai_msgs::SET_SETTING => args["name"].as_str(),
            _ => args["to"]
                .as_str()
                .filter(|_| who == pai_msgs::Actor::Light),
        };
        let what = pai_msgs::RobotOutcome::act(name, on);
        (who, what.unwrap_or_else(|| "call".to_owned()))
    }

    /// The ends a `pai-act` that is gone left untold, by the last it said of itself (`act/now`): what
    /// still waited never began, and how a talk or an act of the library's went isn't known. What a
    /// part of its own had under way, that part ends (contract 0.151).
    fn left(now: &ActNow) -> Vec<(Self, Went)> {
        use pai_msgs::ActionKind::{Act, Talk};
        let queues = [&now.head, &now.voice, &now.skills];
        let began = (queues.iter().filter_map(|queue| queue.now.as_ref()))
            .filter(|held| matches!(held.kind, Some(Act | Talk)))
            .map(|held| (held, Went::Failed));
        let waited = queues.iter().flat_map(|queue| &queue.waiting);
        (began.chain(waited.map(|held| (held, Went::Dropped))))
            .filter_map(|(held, went)| Some((Self::of_held(held)?, went)))
            .collect()
    }

    fn of_held(held: &pai_msgs::ActHeld) -> Option<Self> {
        use pai_msgs::{ActionKind, Actor, RobotOutcome};
        let named = |verb: &str| {
            RobotOutcome::act(verb, held.what.as_deref()).unwrap_or_else(|| verb.to_owned())
        };
        let (who, what) = match held.kind? {
            ActionKind::Body => (Actor::Body, named(RobotOutcome::MOVE)),
            ActionKind::Act => (Actor::Body, named("act")),
            ActionKind::Skill => (Actor::Skills, named("run")),
            ActionKind::Talk => (Actor::Voice, "talk".to_owned()),
            _ => return None,
        };
        Some(Self {
            ask: held.id.clone(),
            cause: held.cause.clone(),
            who,
            what,
        })
    }

    /// The end of a talk, as the voice ended the say that carried its words, and at that moment: a
    /// reader of both hears of one end.
    fn said_of(self, say: &pai_msgs::RobotOutcome) -> pai_msgs::RobotOutcome {
        pai_msgs::RobotOutcome {
            ask: self.ask,
            cause: self.cause,
            who: self.who,
            what: self.what,
            ..say.clone()
        }
    }

    fn outcome(self, went: Went, why: &str, now_us: u64) -> pai_msgs::RobotOutcome {
        pai_msgs::RobotOutcome {
            ask: self.ask,
            cause: self.cause,
            who: self.who,
            what: self.what,
            outcome: went,
            effect: None,
            changes: Vec::new(),
            // What was done has no reason to give.
            why: (!why.is_empty()).then(|| why.to_owned()),
            by: None,
            by_ask: None,
            from: None,
            at_us: now_us,
            took_ms: 0,
            undone: Vec::new(),
            heard: None,
        }
    }
}

/// The action layer on the bus.
pub struct Act {
    turns: turns::Turns,
    /// The moves and lights waiting for their phrase.
    phrases: phrases::Phrases,
    note: Box<dyn Fn(String) + Send>,
    requests: Subscriber,
    /// `act/ask`: the asks whose asker is told at once what became of them.
    door: Server,
    /// The ask that ended the last wait ([`Self::wait`]), and the part's answer that did.
    knocked: Option<Request>,
    came: Option<Answer>,
    /// The calls of `door` for work that `pai-tasks` hasn't said yet, in the order they came ([`turns::Turns::work_unsaid`]).
    unsaid: Vec<(Request, ActRequest)>,
    /// The calls of `door` whose part hasn't answered yet, by the ask's id.
    asking: Vec<(String, Request)>,
    may_say: Subscriber,
    hold: Subscriber,
    world: Subscriber,
    /// `light/state`: the person's own light, which `dim` and `lift` go from.
    own_light: Subscriber,
    verdicts: Subscriber,
    outcomes: Subscriber,
    lease: Subscriber,
    /// `body/now`: the body's own look to someone who called has the head.
    plays: Subscriber,
    spoken: Subscriber,
    /// `voice/now`: which person's line the voice answers now, and when that was last said.
    voice: Subscriber,
    voice_at: u64,
    stops: Subscriber,
    /// The work under way (`pai-tasks` alone), whoever started it.
    works: Subscriber,
    lights: pai_bus::Publisher,
    /// `body/request`: the pose held, said to the body.
    posed: pai_bus::Publisher,
    told: pai_bus::Publisher,
    /// `act/now`, and what it last said and when.
    now: pai_bus::Publisher,
    said: Option<(ActNow, u64)>,
    /// The last word of the `pai-act` before this one, until what it left open is ended.
    left: Option<ActNow>,
    /// `act/progress`, for an act no part will tell the end of.
    ended: pai_ipc::act_ends::ActEnds,
    /// `policy/decisions`, written until 10 January for the SDK's apps.
    decisions: pai_bus::Publisher,
    parts: Parts,
    answers: Receiver<Answer>,
    may_say_at: Option<(u64, GateMaySay)>,
    hold_at: Option<(u64, Vec<String>)>,
    world_at: Option<(u64, Vec<String>)>,
    /// The newest `world/state`, for the fold of a lamp nobody can think for.
    world_seen: Option<Value>,
    folds: fold::Folds,
    /// The lines nobody answered, for while no mind is there, and the topics they are known by.
    alone: alone::Alone,
    /// `schedule/due`: what a mind tells, and this program while there is none.
    dues: Subscriber,
    rung: rung::Rung,
    /// A mind was there since this program began: with none on the bus now, it is gone.
    mind_was: bool,
    heard: Subscriber,
    names: Subscriber,
    /// Which hearing was the name last ([`pai_msgs::NameHeard::hearing`]).
    named: u64,
    bus: Bus,
    /// The opening `world/state` last said, when it said one.
    opening_at: Option<(u64, pai_msgs::Opening)>,
    /// `body/lease`, when last read: whether a paired computer holds the head.
    lease_at: Option<(u64, bool)>,
    /// `body/now`, when last read: whether something plays that asked no
    /// turn: a reflex of the body's, or a move that came another way.
    reflex_at: Option<(u64, bool)>,
    /// Whether the move the body plays came another way than here (`body/now`): an app's, the voice's nod.
    other_plays: bool,
    /// `body/now`, when last read: the ask whose move plays.
    plays_at: Option<(u64, Option<String>)>,
    /// When the body first said of the ask it plays now that it does, by the body's own stamp.
    plays_since: Option<(String, u64)>,
    /// The last person's stop read: each is acted on once. None until the
    /// first is read.
    stopped: Option<String>,
    /// The newest light asked at each claim, and when that claim ends: what a
    /// stop gives back.
    lit: Vec<Lit>,
    /// The talks being worded or said, whose end is told here.
    talks: talks::Talks,
    /// Which ask told a thing last, for the journal alone.
    tellings: tellings::Tellings,
    /// The asks that ended last. An end can come twice, told again or found on a list as well as heard:
    /// the first one counts.
    over: std::collections::VecDeque<String>,
    /// The asks to look up on the lists, each once this time is past: the lights, which nobody answers and
    /// none is taken once its claim is over, and those whose list couldn't be read.
    unread: Vec<(Ended, u64)>,
    /// Where the parts keep their lists of what they have.
    lists: Bus,
    /// The talks said as they are written, open now.
    pieces: pieces::Pieces,
    /// `mind/decision`: the voice's asks that carry a talk's words.
    minds: Subscriber,
    /// `call/verdict`'s newest verdicts, by line: whether each was called.
    lines: Verdicts,
    /// The day's record, and the two topics read for it alone.
    record: record::Record,
    lines_said: Subscriber,
    /// What comes by here and the world alone tells the others, each until the world has read it: the ends of all acts, the verdicts, what the mind decided.
    untaken: pai_msgs::Untaken,
    missed: pai_bus::Publisher,
    light_shown: Subscriber,
    /// The acts there are, when they were last looked at, and why they can't be.
    library: acts::Library,
    looked_us: Option<u64>,
    no_library: Option<String>,
    acts_told: pai_bus::Publisher,
    playing: Option<playing::Playing>,
    /// How many acts this program has begun.
    acts_begun: u64,
}

impl Act {
    /// Opens its readers (`act/request` from its writers alone, the gate,
    /// `world/state`, `call/verdict` from `pai-call` alone, `act/progress`)
    /// and its writers (`light/request`, `act/turns`, and the asks' thread)
    /// on `bus`. `note` is told what is worth a journal line: codes, never
    /// words.
    pub fn open(bus: &Bus, note: Box<dyn Fn(String) + Send>) -> io::Result<Self> {
        Self::open_on(bus, bus, note)
    }

    /// As [`Act::open`], its asks of the parts (`body/move`, `mind/moment`,
    /// `skills/run`) going out on `asks`: on a scene, the bus on the host's
    /// clock. Every part's server judges a call by the host's clock, so one
    /// stamped on the scene's reads as another boot's and is dropped with no
    /// answer.
    pub fn open_on(bus: &Bus, asks: &Bus, note: Box<dyn Fn(String) + Send>) -> io::Result<Self> {
        // On the host's clock, as every ask is.
        let door = Server::bind_private(
            asks,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &callers(),
        )?;
        Self::open_with(bus, asks, door, note)
    }

    /// [`Act::open_on`] with `act/ask` already bound: the tests' seam, as a
    /// test names its caller itself.
    fn open_with(
        bus: &Bus,
        asks: &Bus,
        door: Server,
        note: Box<dyn Fn(String) + Send>,
    ) -> io::Result<Self> {
        let (answers_in, answers) = mpsc::channel();
        Ok(Self {
            turns: turns::Turns::new(),
            phrases: phrases::Phrases::default(),
            note,
            requests: one_writer(
                bus,
                ActRequest::TOPIC,
                ActRequest::TYPE,
                ActRequest::WRITERS,
            )?,
            door,
            knocked: None,
            came: None,
            unsaid: Vec::new(),
            asking: Vec::new(),
            may_say: one_writer(
                bus,
                GateMaySay::TOPIC,
                GateMaySay::TYPE,
                GateMaySay::WRITERS,
            )?,
            hold: one_writer(bus, GateHold::TOPIC, GateHold::TYPE, GATE_HOLD_WRITERS)?,
            works: one_writer(
                bus,
                TasksProgress::TOPIC,
                TasksProgress::TYPE,
                TasksProgress::WRITERS,
            )?,
            world: bus.subscribe("world/state", BUS_NAME)?,
            own_light: bus.subscribe(pai_msgs::Light::TOPICS[1], BUS_NAME)?,
            verdicts: one_writer(
                bus,
                pai_msgs::CallVerdict::TOPIC,
                pai_msgs::CallVerdict::TYPE,
                pai_msgs::CallVerdict::WRITERS,
            )?,
            outcomes: pai_ipc::act_ends::subscribe(bus, BUS_NAME)?,
            // The body's lease (`pai-body` alone): while a paired computer
            // holds the head, the lamp's own minds wait for it.
            lease: one_writer(bus, BodyLease::TOPIC, BodyLease::TYPE, BodyLease::WRITERS)?,
            plays: one_writer(bus, BodyNow::TOPIC, BodyNow::TYPE, BodyNow::WRITERS)?,
            // The phrases the lamp speaks, as they begin (the program that speaks alone).
            spoken: one_writer(
                bus,
                pai_msgs::VoicePhrase::TOPIC,
                pai_msgs::VoicePhrase::TYPE,
                VOICE_PHRASE_WRITERS,
            )?,
            voice: one_writer(
                bus,
                pai_msgs::VoiceNow::TOPIC,
                pai_msgs::VoiceNow::TYPE,
                VOICE_PHRASE_WRITERS,
            )?,
            voice_at: 0,
            // A person's stop (`pai-gate` alone): every turn ends, and nothing
            // asked before it goes.
            stops: one_writer(
                bus,
                ActRequest::TOPIC,
                ActRequest::TYPE,
                pai_msgs::GateStop::WRITERS,
            )?,
            lights: bus.publisher_declared(
                pai_msgs::LightRequest::TOPIC,
                &pai_msgs::LightRequest::declaration(),
                BUS_NAME,
            )?,
            posed: bus.publisher_declared(
                body_command::REQUESTS_TOPIC,
                &body_command::request(),
                BUS_NAME,
            )?,
            told: bus.publisher_declared(ActTurn::TOPIC, &ActTurn::declaration(), BUS_NAME)?,
            now: bus.publisher_declared(ActNow::TOPIC, &ActNow::declaration(), BUS_NAME)?,
            untaken: pai_msgs::Untaken::default(),
            missed: bus.publisher_declared(Missed::TOPIC, &Missed::declaration(), BUS_NAME)?,
            said: None,
            left: (bus.latest(ActNow::TOPIC)?).and_then(|last| last.parse().ok()),
            ended: pai_ipc::act_ends::ActEnds::on(bus, BUS_NAME)?,
            dues: one_writer(
                bus,
                pai_msgs::ScheduleDue::TOPIC,
                pai_msgs::ScheduleDue::TYPE,
                SCHEDULE,
            )?,
            rung: rung::Rung::default(),
            mind_was: false,
            decisions: bus.publisher_declared(
                pai_msgs::Decision::TOPIC,
                &pai_msgs::Decision::declaration(),
                BUS_NAME,
            )?,
            parts: Parts::new(asks, &answers_in),
            answers,
            may_say_at: None,
            hold_at: None,
            world_at: None,
            world_seen: None,
            folds: fold::Folds::default(),
            opening_at: None,
            lease_at: None,
            reflex_at: None,
            other_plays: false,
            plays_at: None,
            plays_since: None,
            stopped: None,
            lit: Vec::new(),
            talks: talks::Talks::default(),
            tellings: tellings::Tellings::default(),
            over: Default::default(),
            unread: Vec::new(),
            lists: bus.clone(),
            pieces: pieces::Pieces::default(),
            minds: one_writer(
                bus,
                pai_msgs::MindDecision::TOPIC,
                pai_msgs::MindDecision::TYPE,
                pai_msgs::MindDecision::WRITERS,
            )?,
            lines: Verdicts::default(),
            record: record::Record::default(),
            lines_said: one_writer(
                bus,
                pai_msgs::SaidLine::TOPIC,
                pai_msgs::SaidLine::TYPE,
                VOICE_PHRASE_WRITERS,
            )?,
            light_shown: one_writer(
                bus,
                pai_msgs::LightShow::TOPIC,
                pai_msgs::LightShow::TYPE,
                record::LIGHT_SHOW_WRITERS,
            )?,
            alone: alone::Alone::default(),
            heard: bus.subscribe_typed(
                pai_msgs::HearingLine::TOPIC,
                BUS_NAME,
                pai_msgs::HearingLine::TYPE,
            )?,
            names: bus.subscribe_typed(
                pai_msgs::NameHeard::TOPIC,
                BUS_NAME,
                pai_msgs::NameHeard::TYPE,
            )?,
            named: 0,
            bus: bus.clone(),
            library: acts::Library::default(),
            looked_us: None,
            no_library: None,
            acts_told: bus.publisher_declared(
                pai_msgs::ActLibrary::TOPIC,
                &pai_msgs::ActLibrary::declaration(),
                BUS_NAME,
            )?,
            playing: None,
            acts_begun: 0,
        })
    }

    /// Hands what becomes of each act to the day's record from now on (contract 0.124).
    pub fn recording(&mut self, hand: pai_ipc::day_record::DayRecord) {
        self.record.keep(hand);
    }

    /// On a scene's clock: what it says of its own (`act/turns`,
    /// `act/now`, `policy/decisions`) is stamped on that clock, so a reader on it judges
    /// them by it, as every other part on the scene is. `light/request` keeps
    /// the host's, as every claim on a scene does. Returns whether the bus
    /// knows a boot to stamp with.
    pub fn stamp_on_scene_clock(&mut self) -> bool {
        let told = self.told.stamp_monotonic_clock();
        let now = self.now.stamp_monotonic_clock();
        let missed = self.missed.stamp_monotonic_clock();
        let ended = self.ended.stamp_monotonic_clock();
        let decisions = self.decisions.stamp_monotonic_clock();
        let acts = self.acts_told.stamp_monotonic_clock();
        told && now && missed && ended && decisions && acts
    }

    /// Between two turns of the loop: at most `at_most`, and no longer than until the talker asks
    /// something, or a part answers an ask whose asker waits. So an act a person asked for goes to
    /// its part, and the lamp's words about it follow, with no turn of the loop in between.
    pub fn wait(&mut self, at_most: Duration) {
        if self.knocked.is_some() || self.came.is_some() {
            return;
        }
        if !self.asking.is_empty() {
            self.came = self.answers.recv_timeout(at_most).ok();
            return;
        }
        match self.door.recv(at_most) {
            Ok(call) => self.knocked = call,
            // Told by the next turn's own read.
            Err(_) => thread::sleep(at_most),
        }
    }

    /// The ends the last `pai-act` left untold, each unless somebody knows better.
    fn end_what_was_left(&mut self, now_us: u64) {
        let Some(last) = self.left.take() else {
            return;
        };
        let mut again = false;
        for (ended, went) in Ended::left(&last) {
            // Its own list, if it came to write that end.
            if self.ended.holds().knows_the_end_of(&ended.ask) {
                continue;
            }
            // Its part's: a line whose words came with the ask is the voice's, which is still saying it
            // or has told its end.
            match act_ends::find(&self.lists, lists_of(ended.who), &ended.ask) {
                Where::Held | Where::Ended(_) => continue,
                Where::Unreadable => {
                    again = true;
                    continue;
                }
                Where::Nobody | Where::NoList => {}
            }
            (self.note)(format!(
                "act/request {}: left by the last pai-act",
                ended.ask
            ));
            self.end(ended, went, "not_known", now_us);
        }
        // What is ended by now is on its own list, so none is told twice.
        self.left = again.then_some(last);
    }

    /// One turn of the loop at `now_us`, never blocking: reads what came,
    /// gives each new request its turn or passes it over, and sends a step's
    /// next move when its turn comes.
    pub fn poll(&mut self, now_us: u64) {
        self.end_what_was_left(now_us);
        self.read(now_us);
        self.look_at_library(now_us);
        let gate = self.gate(now_us);
        self.play(&gate, now_us);
        while let Ok(Some(message)) = self.requests.recv(Duration::ZERO) {
            let request = match message.parse::<ActRequest>() {
                // A talk's words, and whose a reminder is, come on `act/ask`, which is private,
                // never on this topic. An agent's act comes there too, by its door.
                Ok(request)
                    if request.check().is_ok()
                        && !names_a_set_time(&request)
                        && request.piece.is_none()
                        && request.caller.is_none()
                        && request.from != pai_msgs::ActFrom::Agent =>
                {
                    request
                }
                Ok(_) => {
                    (self.note)("act/request: a request out of its bounds, passed over".into());
                    continue;
                }
                Err(error) => {
                    (self.note)(format!("act/request not read: {error}"));
                    continue;
                }
            };
            // A stop has ended what was asked before it already (`read`), taken from `pai-gate` alone.
            if request.action.kind == ActionKind::Stop {
                continue;
            }
            if request.action.kind == ActionKind::Withdraw {
                let _ = self.withdraw(&request, now_us);
                continue;
            }
            if request.phrase().is_some() {
                let taken = self
                    .phrases
                    .wait(&request, now_us)
                    .map_or(turns::Taken::Waits, turns::Taken::Passed);
                self.taken(&request, taken, now_us);
                continue;
            }
            let taken = self.weigh(&request, &gate, now_us);
            self.taken(&request, taken, now_us);
        }
        if let Some(call) = self.knocked.take() {
            self.asked(call, &gate, now_us);
        }
        loop {
            match self.door.recv(Duration::ZERO) {
                Ok(Some(call)) => self.asked(call, &gate, now_us),
                Ok(None) => break,
                Err(error) => {
                    (self.note)(format!("act/ask not read: {error}"));
                    break;
                }
            }
        }
        // After the door: what is taken back in this turn never goes.
        self.ask_what_waited(&gate, now_us);
        // The moves whose phrase begins now take their turn like any other's.
        for out in self.phrases.poll(now_us) {
            let (request, taken) = match out {
                phrases::Out::Goes(request) => {
                    let taken = self.turns.request(&request, &gate, &|_| None, now_us);
                    (request, taken)
                }
                phrases::Out::Passed(request, why) => (request, turns::Taken::Passed(why)),
            };
            self.taken(&request, taken, now_us);
        }
        let lines = &self.lines;
        let verdict = |line: &str| lines.called(line);
        for (request, taken) in self.turns.poll(&gate, &verdict, now_us) {
            match request {
                Some(request) => {
                    self.taken(&request, taken, now_us);
                }
                None => {
                    if let turns::Taken::Given(ask) = taken {
                        (self.note)(match &ask {
                            turns::Ask::Fits { id, .. } => {
                                format!("act/request {id}: does this line fit now?")
                            }
                            ask => format!("act/request {}: the next move goes", ask.id()),
                        });
                        self.send(ask, now_us);
                    }
                }
            }
        }
        // A step's later moves that waited behind a turn that ended or was
        // taken: each is told, so every request has its line.
        for (request, why) in self.turns.passed_over() {
            self.taken(&request, turns::Taken::Passed(why), now_us);
        }
        self.fold_alone(&gate, now_us);
        self.speak_alone(&gate, now_us);
        self.ring_alone(&gate, now_us);
        self.pose(now_us);
        self.say_now(now_us);
    }

    /// Says the pose held to the body when that is due, and tells the end of each that is over.
    fn pose(&mut self, now_us: u64) {
        if let Some(say) = self.turns.pose_due(now_us) {
            let sent = self.posed.publish_json(pai_ipc::monotonic_us(), &say);
            let heard = sent.is_ok()
                && self.posed.subscribers().iter().any(|reader| {
                    reader.socket.split('.').next() == Some(body_command::REQUESTS_READER)
                        && reader.delivered > 0
                });
            if !heard {
                self.turns.pose_unheard();
            }
        }
        for over in self.turns.poses_over() {
            if let Some(ended) = Ended::of(&over.request) {
                let mut end = ended.outcome(over.went, over.why, now_us);
                end.took_ms = now_us.saturating_sub(over.began_us) / 1_000;
                self.tell_end(&end, now_us);
            }
        }
    }

    /// Asks the lamp down when nobody can think for it and nobody is there ([`fold`]).
    fn fold_alone(&mut self, gate: &turns::Gate, now_us: u64) {
        let fresh = |at: u64| now_us.saturating_sub(at) <= STALE_US;
        let world = self.world_at.as_ref().filter(|(at, _)| fresh(*at));
        let world = world.and(self.world_seen.as_ref());
        let act = self.turns.now();
        let Some((world, why)) = world.and_then(|world| Some((world, fold::why(world)?))) else {
            // It thinks again, or no world says who is there: the next time is asked for anew.
            self.folds.over();
            return;
        };
        let (request, nobody) = (fold::ask(&why, now_us), fold::nobody(world));
        let stand = fold::stands(world).map(|(stand, _)| stand);
        let others = act
            .head
            .now
            .iter()
            .chain(&act.head.waiting)
            .map(|act| &act.id)
            .chain(&gate.head_plays)
            .any(|id| !self.folds.is(id));
        let held = gate.head_reflex || gate.head_leased || turns::held(&request, gate).is_some();
        if others || held {
            self.folds.over();
        } else if act.head.now.is_none() && self.folds.due(stand, nobody, &act) {
            self.folds.went(&request.id);
            (self.note)("nobody can think for the lamp and nobody is there: asked down".into());
            let taken = self.weigh(&request, gate, now_us);
            self.taken(&request, taken, now_us);
        }
    }

    /// Tells [`alone`] which minds are there. False when the bus can't say.
    fn see_minds(&mut self) -> bool {
        let minds = self.bus.publishers(pai_msgs::MindDecision::TOPIC).ok();
        let known = minds.is_some();
        self.alone
            .there(minds.map(|minds| minds.into_iter().map(|mind| mind.boot).collect()));
        known
    }

    /// Answers who calls a lamp with no mind ([`alone`]). `pai-voice` does it by itself while it runs, as
    /// only it says `voice/care`.
    fn speak_alone(&mut self, gate: &turns::Gate, now_us: u64) {
        let old_voice = pai_msgs::VoiceCare::TOPIC;
        if !self.alone.waits(now_us)
            || !(self.bus.publishers(old_voice)).is_ok_and(|by| by.is_empty())
            || !self.see_minds()
        {
            return;
        }
        let kept = |topic: &str| {
            let message = self.bus.latest(topic).ok().flatten();
            message.filter(|message| !message.expired)
        };
        let online = kept(pai_msgs::Online::TOPIC)
            .and_then(|message| message.parse::<pai_msgs::Online>().ok()?.online);
        let pieces = &self.pieces;
        let written = |ask: &str| pieces.is_written(ask);
        match self.alone.due(written, online, now_us) {
            None => {}
            Some(alone::Do::End(of)) => {
                (self.note)(format!("{of}: the mind that wrote it is gone: ended"));
                let id = format!("{of}-alone");
                self.parts.send(turns::Ask::Hush { id, of });
            }
            Some(alone::Do::Say(line, words)) => {
                let language = self.language();
                let words = match words {
                    alone::Words::Line(line) => {
                        pai_msgs::trouble::in_language(line, &language).to_owned()
                    }
                    alone::Words::Place => pai_care::line_here(&language),
                };
                let request = alone_request(&line, words, now_us);
                // Said once a hold lifts, not passed over for it.
                if turns::held(&request, gate).is_some() {
                    return;
                }
                (self.note)(format!("{line}: no mind is there to answer it: told so"));
                self.alone.answers(&line, &request.id, true);
                let taken = self.turns.request(&request, gate, &|_| Some(true), now_us);
                self.taken(&request, taken, now_us);
            }
        }
    }

    /// The language the lamp speaks, by its code: English while nobody says.
    fn language(&self) -> String {
        let said = self.bus.latest(pai_msgs::SetupLanguage::TOPIC);
        (said.ok().flatten())
            .filter(|message| !message.expired)
            .and_then(|message| message.parse::<pai_msgs::SetupLanguage>().ok()?.language)
            .unwrap_or_else(|| "en".to_owned())
    }

    /// Tells what is due while no mind is there to ([`rung`]).
    fn ring_alone(&mut self, gate: &turns::Gate, now_us: u64) {
        // Not `mind/state`: that is the thinking's, which goes on without the mind.
        if !self.rung.waits()
            || !self.mind_was
            || !(self.bus.publishers(pai_msgs::MindDecision::TOPIC)).is_ok_and(|by| by.is_empty())
        {
            return;
        }
        let voice = self.turns.now().voice;
        let asked = voice.now.into_iter().chain(voice.waiting);
        let asked: Vec<String> = asked.map(|act| act.id).collect();
        let online = (self.bus.latest(pai_msgs::Online::TOPIC).ok().flatten())
            .filter(|message| !message.expired)
            .and_then(|message| message.parse::<pai_msgs::Online>().ok()?.online);
        match self.rung.due(&asked, online) {
            None => {}
            Some(rung::Do::Told(ask, body)) => {
                let id = format!("{ask}-told-{now_us}");
                self.parts.send(turns::Ask::Rang { id, body });
            }
            Some(rung::Do::Say(begins, words)) => {
                let words = pai_msgs::word_for_word::in_language(&words, &self.language());
                let request = rung::request(&begins, words.into_owned(), now_us);
                // Said once a hold lifts, not passed over for it.
                if turns::held(&request, gate).is_some() {
                    return;
                }
                (self.note)(format!("{}: due, and no mind is there: told", request.id));
                let taken = self.turns.request(&request, gate, &|_| Some(true), now_us);
                self.taken(&request, taken, now_us);
            }
        }
    }

    /// `act/now` at `now_us`: said on a change, and again each
    /// [`ActNow::EVERY`].
    fn say_now(&mut self, now_us: u64) {
        let value = self.turns.now();
        if self.said.as_ref().is_some_and(|(said, at)| {
            *said == value && now_us.saturating_sub(*at) < ActNow::EVERY.as_micros() as u64
        }) {
            return;
        }
        let said = match value.check() {
            Ok(()) => self.now.publish_json(now_us, &value).map(|_| ()),
            Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error.0)),
        };
        if let Err(error) = said {
            (self.note)(format!("act/now not said: {error}"));
        }
        self.said = Some((value, now_us));
    }

    /// A request's turn, a talk's by `pai-call`'s verdict on its line.
    fn weigh(&mut self, request: &ActRequest, gate: &turns::Gate, now_us: u64) -> turns::Taken {
        let lines = &self.lines;
        let verdict = |line: &str| lines.called(line);
        if self.plays_above(request) {
            return turns::Taken::Passed("busy");
        }
        self.turns.request(request, gate, &verdict, now_us)
    }

    /// The work there is, as `pai-tasks` said it last. What goes no more ends here with all it asked.
    fn read_works(&mut self, now_us: u64) {
        let mut newest = None;
        while let Ok(Some(message)) = self.works.recv(Duration::ZERO) {
            match message.parse::<TasksProgress>() {
                Ok(said) => newest = Some((said, message.header.at_us)),
                Err(error) => (self.note)(format!("tasks/progress not read: {error}")),
            }
        }
        let Some((said, at_us)) = newest else {
            return;
        };
        self.turns.works_said(at_us);
        for task in self.turns.works_are(said) {
            let over = ActRequest::work_over(task, now_us);
            self.end_work(&over, task, now_us);
        }
        self.end_stopped_works(self.stopped.clone(), now_us);
    }

    /// One call of `act/ask`: its request takes its turn as one on
    /// `act/request` does, and the asker is told what became of it: at once,
    /// or as its part answers.
    fn asked(&mut self, call: Request, gate: &turns::Gate, now_us: u64) {
        let request = match serde_json::from_value::<ActRequest>(call.body.clone()) {
            Ok(request) if request.check().is_ok() => request,
            _ => {
                (self.note)("act/ask: a request out of its bounds, refused".into());
                self.reply(call, refused("bad_request"));
                return;
            }
        };
        let unit = call.caller.unit.as_deref();
        if !may_ask_for(unit, &request) {
            (self.note)("act/ask: more than its asker may ask, refused".into());
            self.reply(call, refused("not_allowed"));
            return;
        }
        if let Some(task) = request.task {
            // First of all, as the word of its work may have come with it.
            if request.action.kind == ActionKind::Withdraw
                && self.unwait(task, &request.action.what, now_us)
            {
                self.tell(&request, "given", None, now_us);
                self.reply(call, given());
                return;
            }
            self.read_works(now_us);
            // What came before it goes before it.
            self.ask_what_waited(gate, now_us);
            if request.action.kind != ActionKind::Withdraw && self.turns.work_unsaid(&request) {
                self.unsaid.push((call, request));
                return;
            }
        }
        self.asked_now(call, request, gate, now_us);
    }

    /// The calls that waited for the word of their work and wait no more, each as if it came now. One whose asker's
    /// time is over goes no more.
    fn ask_what_waited(&mut self, gate: &turns::Gate, now_us: u64) {
        for (call, request) in std::mem::take(&mut self.unsaid) {
            if Instant::now() >= call.deadline {
                // Its asker has told it as not done.
                self.taken(&request, turns::Taken::Passed("unknown_work"), now_us);
                self.reply(call, refused("unknown_work"));
            } else if self.turns.work_unsaid(&request) {
                self.unsaid.push((call, request));
            } else {
                self.asked_now(call, request, gate, now_us);
            }
        }
    }

    /// The work `task` takes back `what`, its act by that id or the whole work by its number, of the calls that still wait
    /// for the word of it. Whether it was one of those acts: then nobody else has it.
    fn unwait(&mut self, task: u64, what: &str, now_us: u64) -> bool {
        let whole = what == task.to_string();
        let (over, stay): (Vec<_>, Vec<_>) = (self.unsaid.drain(..))
            .partition(|(_, act)| act.task == Some(task) && (whole || act.id == what));
        self.unsaid = stay;
        let one = !whole && !over.is_empty();
        for (call, act) in over {
            self.taken(&act, turns::Taken::Passed("withdrawn"), now_us);
            self.reply(call, refused("withdrawn"));
        }
        one
    }

    /// One call of `act/ask` whose work, if it is for one, is known as far as it ever will be.
    fn asked_now(&mut self, call: Request, request: ActRequest, gate: &turns::Gate, now_us: u64) {
        // A marked act has its own way in, a talk comes here with its words, or from a skill or
        // a computer with what it has to say, which is private too, and only the stream keeps notes and
        // names a feeling this way.
        let to_be_worded = request.action.kind == ActionKind::Talk
            && request.piece.is_none()
            && request.file().is_none();
        if request.phrase().is_some()
            || matches!(request.action.kind, ActionKind::Note | ActionKind::Feel)
            || (to_be_worded
                && !matches!(
                    request.from,
                    pai_msgs::ActFrom::Skill | pai_msgs::ActFrom::Computer
                ))
        {
            self.reply(call, refused("not_carried"));
            return;
        }
        if let Some(piece) = &request.piece {
            if piece.n != 1 {
                let piece = piece.clone();
                self.more(call, request.id, piece, now_us);
                return;
            }
            // An answer that ends with no words is no act: it tells the voice that its line gets
            // none. It takes no turn, so a stop, which leaves many lines so, never holds it back.
            if let Some(line) = &request.action.answers {
                // One answer to a line: the mind that came back to it is late.
                if self.alone.answered(line) {
                    self.reply(call, refused("answered"));
                    return;
                }
                self.see_minds();
                match piece.has_nothing() {
                    true => self.alone.over(line),
                    false => self.alone.answers(line, &request.id, false),
                }
            }
            if piece.has_nothing()
                && let Some(ask) = self.turns.ask(&request, now_us)
            {
                self.parts.send(ask);
                self.asking.push((request.id, call));
                return;
            }
            if !self.pieces.first(&request.id, piece) {
                self.reply(call, given());
                return;
            }
            if let Some(line) = &request.action.answers {
                self.phrases.says(&request.id, line);
            }
        }
        if request.action.kind == ActionKind::Withdraw {
            match self.withdraw(&request, now_us) {
                Ok(true) => self.asking.push((request.id, call)),
                Ok(false) => self.reply(call, given()),
                Err(why) => self.reply(call, refused(why)),
            }
            return;
        }
        let taken = self.weigh(&request, gate, now_us);
        // The part's own answer is the asker's, but the light has none: the
        // ring is told on a topic. An act is played here.
        let by_its_part = matches!(&taken, turns::Taken::Given(ask) if !matches!(ask, turns::Ask::Light { .. } | turns::Ask::Pose { .. } | turns::Ask::Act(_)));
        let reply = match &taken {
            turns::Taken::Given(_) | turns::Taken::Renewed(_) | turns::Taken::Voiced => given(),
            turns::Taken::Follows | turns::Taken::Waits => ActAskReply {
                turn: "waits".into(),
                behind: self.turns.ahead_of(&request),
                ..ActAskReply::default()
            },
            turns::Taken::Passed(why) => refused(why),
        };
        self.taken(&request, taken, now_us);
        if by_its_part {
            self.asking.push((request.id, call));
        } else {
            self.reply(call, reply);
        }
    }

    /// A later piece of a talk: on to the voice behind the ones before it, or kept with them while
    /// the talk waits.
    fn more(&mut self, call: Request, id: String, piece: pai_msgs::TalkPiece, now_us: u64) {
        match self.pieces.later(id, piece) {
            pieces::Next::Goes { ask, later } => {
                let (id, piece) = *later;
                self.turns.talks_on(&ask, now_us, piece.unbroken);
                self.asking.push((id.clone(), call));
                let piece = Box::new(piece);
                self.parts.send(turns::Ask::More { id, piece });
            }
            pieces::Next::Waits { ask } => self.reply(
                call,
                ActAskReply {
                    turn: "waits".into(),
                    behind: Some(ask),
                    ..ActAskReply::default()
                },
            ),
            pieces::Next::Cut => self.reply(call, refused("cut")),
        }
    }

    /// An asker takes back an act of its own (`what`, its id). One that waits
    /// is let go, and told `withdrawn`; a move under way is ended by the body,
    /// whose outcome says so. Whether its part still has to answer, or why it
    /// can't be taken back: `over`, or `not_carried` for a talk the talker
    /// words or a run under way, which their parts can't end by its id yet.
    fn withdraw(&mut self, request: &ActRequest, now_us: u64) -> Result<bool, &'static str> {
        let id = request.action.what.as_str();
        let done = match request.task {
            None if request.ends_its_line() => self.end_line(request, id, now_us),
            Some(task) if id == task.to_string() => Ok(self.end_work(request, task, now_us)),
            Some(task) if !self.turns.is_of(id, task) => Err("over"),
            _ => self.take_back(request, id, now_us),
        };
        let turn = if done.is_ok() { "given" } else { "passed" };
        self.tell(request, turn, done.err(), now_us);
        done
    }

    /// The work `task` ended, or a person stopped it: everything it has under way or waiting is
    /// taken back, its light too, and it gets no turn any more. Whether the body still has to
    /// answer.
    pub(crate) fn end_work(&mut self, request: &ActRequest, task: u64, now_us: u64) -> bool {
        let (over, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lit)
            .into_iter()
            .partition(|kept| self.turns.is_of(&kept.ask, task));
        self.lit = stay;
        let shows_us = pai_ipc::monotonic_us();
        let over = over.into_iter().filter(|kept| kept.until_us > shows_us);
        let over = over.collect();
        self.give_back(&request.id, over);
        self.turns.work_over(task);
        // Its act too, which may have let the head go.
        if let Some(playing) = (self.playing).take_if(|playing| playing.request.task == Some(task))
        {
            self.act_over(playing, Went::Cut, "withdrawn", None, now_us);
        }
        let mut waits = false;
        for id in self.turns.acts_of(task) {
            waits |= self.take_back(request, &id, now_us) == Ok(true);
        }
        // Nobody waits for this one: most work has no light with a time.
        self.parts.send(turns::Ask::Unlight {
            id: format!("work-over.{task}"),
            source: ActRequest::agents(task),
            of: None,
        });
        waits
    }

    /// A computer is done with its own `line`: everything asked in it that is under way or waiting is
    /// taken back, whoever asked it, and it gets no turn any more. Whether a part still has to
    /// answer. A line somebody else said is `not_theirs`; of one not judged yet nothing is taken
    /// back before its verdict.
    fn end_line(
        &mut self,
        request: &ActRequest,
        line: &str,
        now_us: u64,
    ) -> Result<bool, &'static str> {
        if !self.turns.line_over(line, &request.id) {
            return Err("not_theirs");
        }
        Ok(self.take_back_line(line, now_us))
    }

    /// What was asked in `line` is taken back, if a computer opened it and is done with it. Whether a
    /// part still has to answer.
    fn take_back_line(&mut self, line: &str, now_us: u64) -> bool {
        let Some(ask) = self.turns.line_ends(line) else {
            return false;
        };
        let marked = (self.phrases).let_go(|waits| turns::line_of(waits) == Some(line));
        for waited in &marked {
            self.tell(waited, "passed", Some("withdrawn"), now_us);
        }
        let mut waits = false;
        for asked in self.turns.asked_in(line) {
            let id = asked.id.clone();
            let its_asker = ActRequest {
                id: ask.clone(),
                ..asked
            };
            waits |= self.take_back(&its_asker, &id, now_us) == Ok(true);
        }
        self.end_stopped_works(Some(line.to_owned()), now_us);
        waits
    }

    /// The act `id` of `request`'s asker is taken back ([`Self::withdraw`]).
    fn take_back(
        &mut self,
        request: &ActRequest,
        id: &str,
        now_us: u64,
    ) -> Result<bool, &'static str> {
        let plays = |playing: &playing::Playing| {
            let whose = (playing.request.from, playing.request.source());
            playing.request.id == id && whose == (request.from, request.source())
        };
        if let Some(playing) = self.playing.take_if(|playing| plays(playing)) {
            self.act_over(playing, Went::Cut, "withdrawn", None, now_us);
            return Ok(false);
        }
        let its = |kept: &Lit| {
            let whose = (kept.from, kept.source.as_deref());
            kept.ask == id && whose == (request.from, request.source())
        };
        if let Some(at) = self.lit.iter().position(its) {
            let light = self.lit.remove(at);
            self.give_back(&request.id, vec![light]);
            return Ok(false);
        }
        let marked = self.phrases.withdraw(id, request.from);
        let waited = match marked {
            Some(waited) => turns::Withdrawn::Waited(Box::new(waited)),
            None => self.turns.withdraw(id, request.from),
        };
        match waited {
            turns::Withdrawn::Waited(waited) => {
                self.tell(&waited, "passed", Some("withdrawn"), now_us);
                Ok(false)
            }
            turns::Withdrawn::Holds(turns::Device::Head) => {
                self.parts.send(turns::Ask::End {
                    id: request.id.clone(),
                    of: id.to_owned(),
                });
                Ok(true)
            }
            // Whoever's words the voice has. A long talk's turn has run out while the voice still says
            // it: the voice has it until its end is told.
            turns::Withdrawn::Holds(turns::Device::Voice | turns::Device::BetweenSentences)
                if turns::has_its_words(request.from) || self.pieces.sent(id) =>
            {
                self.parts.send(turns::Ask::Hush {
                    id: request.id.clone(),
                    of: id.to_owned(),
                });
                Ok(true)
            }
            turns::Withdrawn::Over
                if request.from == pai_msgs::ActFrom::Talk && self.pieces.sent(id) =>
            {
                self.parts.send(turns::Ask::Hush {
                    id: request.id.clone(),
                    of: id.to_owned(),
                });
                Ok(true)
            }
            turns::Withdrawn::Posed => Ok(false),
            turns::Withdrawn::Holds(_) => Err("not_carried"),
            // An agent's light with a time is held by `pai-light`, which says whether it is over.
            turns::Withdrawn::Over => {
                let task = request.task.ok_or("over")?;
                self.parts.send(turns::Ask::Unlight {
                    id: request.id.clone(),
                    source: ActRequest::agents(task),
                    of: Some(id.to_owned()),
                });
                Ok(true)
            }
        }
    }

    /// `act/ask`'s answer to its asker.
    fn reply(&mut self, call: Request, reply: ActAskReply) {
        let reply = serde_json::to_value(&reply).map_err(|error| error.to_string());
        if let Err(error) = self.door.reply(call, reply) {
            (self.note)(format!("act/ask: an asker not answered: {error}"));
        }
    }

    /// What became of a request: sent, told on `act/turns`, and journaled.
    fn taken(&mut self, request: &ActRequest, taken: turns::Taken, now_us: u64) {
        match taken {
            turns::Taken::Given(ask) => {
                self.tell(request, "given", None, now_us);
                self.send(ask, now_us);
                for (id, piece) in self.pieces.given(&request.id) {
                    let piece = Box::new(piece);
                    self.parts.send(turns::Ask::More { id, piece });
                }
            }
            turns::Taken::Renewed(ask) => {
                if let Some(ask) = ask {
                    self.send(ask, now_us);
                }
            }
            turns::Taken::Voiced => {
                self.tell(request, "given", None, now_us);
                if let Some(ended) = Ended::of(request) {
                    let who = pai_msgs::Actor::Voice;
                    self.end(Ended { who, ..ended }, Went::Did, "", now_us);
                }
            }
            turns::Taken::Follows => self.tell(request, "follows", None, now_us),
            turns::Taken::Waits => self.tell(request, "waits", None, now_us),
            turns::Taken::Passed(why) => {
                (self.note)(format!(
                    "act/request {}: {:?} passed over ({why})",
                    request.id, request.action.kind
                ));
                // Off the lamp, `act/turns` never says a line wasn't for
                // the lamp: that would tell someone said something to
                // someone else. The journal keeps the exact reason.
                // Nor that people there talk with each other.
                let of_others = ["not_for_lamp", turns::OTHERS_TALK].contains(&why);
                let told = if of_others { "held" } else { why };
                self.tell(request, "passed", Some(told), now_us);
                for act in self.turns.left_of(request, why) {
                    let gate = self.gate(now_us);
                    let taken = self.turns.request(&act, &gate, &|_| None, now_us);
                    self.taken(&act, taken, now_us);
                }
            }
        }
    }

    /// One act to its part: the light on `light/request` at once, the rest on
    /// the asks' thread.
    fn send(&mut self, ask: turns::Ask, now_us: u64) {
        match ask {
            turns::Ask::Light {
                id,
                from,
                source,
                pixels,
                drawn,
                cause,
                light,
                pattern,
                fade_ms,
                lasts_us,
                back,
                owed,
                priority,
            } => {
                let mood = from == pai_msgs::ActFrom::Expression;
                // What a stop, its asker or its act's end takes back. The mood's own light has an end of
                // its own; one of an act that a feeling makes ends with that act, as any act's.
                if !mood || playing::is_of_an_act(&id) {
                    let asked = Lit {
                        ask: id.clone(),
                        from,
                        source: match mood {
                            true => Some(moods_source(cause.as_deref())),
                            false => source.clone(),
                        },
                        priority,
                        light: light.clone(),
                        asked_us: self.turns.asked_us(&id),
                        owed,
                        until_us: pai_ipc::monotonic_us().saturating_add(lasts_us),
                    };
                    lit(&mut self.lit, asked, back);
                }
                let until_us = pai_ipc::monotonic_us().saturating_add(lasts_us);
                let on_a_list = self.unread.iter_mut().find(|(asked, _)| asked.ask == id);
                // One given back that no list has goes to the ring with no id, so nobody else tells its end.
                let settles = back && !mood && on_a_list.is_none();
                match on_a_list {
                    Some((_, until)) => *until = until_us,
                    None if back => {}
                    None => self.unread.push((
                        Ended {
                            ask: id.clone(),
                            cause: cause.clone(),
                            who: pai_msgs::Actor::Light,
                            what: "light".to_owned(),
                        },
                        until_us,
                    )),
                }
                let shown = Shown {
                    light,
                    pattern,
                    pixels,
                    drawn,
                    fade_ms,
                    lasts_us,
                    back,
                };
                let sent = light_request(&id, cause.as_deref(), source.as_deref(), shown, priority)
                    .map(|request| if mood { of_the_mood(request) } else { request })
                    .and_then(|request| {
                        self.lights.publish_json(pai_ipc::monotonic_us(), &request)
                    });
                let ended = Ended {
                    ask: id.clone(),
                    cause,
                    who: pai_msgs::Actor::Light,
                    what: "light".to_owned(),
                };
                match sent {
                    Err(error) => {
                        (self.note)(format!("act/request {id}: light not sent: {error}"));
                        self.end(ended, Went::Failed, "not_sent", now_us);
                    }
                    Ok(_) if settles => self.end(ended, Went::Did, "", now_us),
                    Ok(_) => {}
                }
            }
            turns::Ask::Act(request) => self.begin(*request, now_us),
            // Said to the body as its time comes, now first ([`Self::pose`]).
            turns::Ask::Pose { .. } => {}
            mut ask => {
                if matches!(ask, turns::Ask::Talk { .. }) {
                    self.talks.asked();
                }
                if let turns::Ask::Call { by, .. } = &mut ask
                    && let Some((line, world)) = by.line.as_deref().zip(self.world_seen.as_ref())
                {
                    by.person = said_by(line, world);
                    by.face = face_that_said(line, world);
                }
                self.parts.send(ask);
            }
        }
    }

    /// The newest `world/state`. Has `pai-world` begun anew, it is told the ends that it can't have heard of.
    fn world_said(&mut self) -> Option<Value> {
        let mut newest = None;
        while let Ok(Some(message)) = self.world.recv(Duration::ZERO) {
            let Ok(world) = message.json() else {
                (self.note)(format!("{} not read", self.world.topic()));
                continue;
            };
            let header = &message.header;
            let forgot_us = || world["happened"]["forgot_us"].as_u64();
            let missed = (self.untaken).world(&header.boot, header.at_us, forgot_us);
            self.tell_the_world(missed);
            newest = Some(world);
        }
        newest
    }

    /// `said` came by on `topic`.
    fn held_for_the_world(&mut self, topic: &str, said: &pai_bus::Message) {
        if let Ok(body) = said.json() {
            self.holds_for_the_world(topic, said.header.at_us, body);
        }
    }

    fn holds_for_the_world(&mut self, topic: &str, at_us: u64, body: Value) {
        let missed = self.untaken.said(topic, at_us, body);
        self.tell_the_world(missed);
    }

    fn tell_the_world(&mut self, missed: impl IntoIterator<Item = Missed>) {
        let now_us = self.bus.now().monotonic_us;
        if let Err(error) = self.untaken.say(&mut self.missed, now_us, missed) {
            (self.note)(format!("{} not said: {error}", Missed::TOPIC));
        }
    }

    /// An act ended so, as its part told it: its turn is free, and what waited for it goes on. The move
    /// that goes next.
    fn ended_so(
        &mut self,
        outcome: &pai_msgs::RobotOutcome,
        gate: &turns::Gate,
        now_us: u64,
    ) -> Option<turns::Ask> {
        if self.over.contains(&outcome.ask) {
            return None;
        }
        self.over.push_back(outcome.ask.clone());
        if self.over.len() > pai_msgs::ActHolds::ENDS_KEPT {
            self.over.pop_front();
        }
        self.turns.stood(outcome, now_us);
        self.turns.refused(outcome);
        let next = (self.turns).outcome(&outcome.ask, &outcome.outcome, gate, now_us);
        self.record.did(outcome, now_us);
        let by = outcome.by.clone().map(|by| (by, outcome.by_ask.clone()));
        self.step_over(&outcome.ask, outcome.outcome, outcome.why.as_deref(), by);
        self.pieces.over(&outcome.ask);
        self.alone
            .ended(&outcome.ask, outcome.outcome, outcome.heard);
        self.rung.ended(outcome);
        self.unread.retain(|(asked, _)| asked.ask != outcome.ask);
        self.talks.ended(outcome);
        for note in self.tellings.ended(outcome) {
            (self.note)(note);
        }
        // Of a talk given up before its first word the voice begins no phrase, so it tells no end of
        // one: this is its end.
        if outcome.who == pai_msgs::Actor::Voice
            && outcome.outcome != Went::Did
            && let Some(of) = self.phrases.speech_of_ask(&outcome.ask)
        {
            self.phrases.ends(&of, true);
            self.turns.speech_cut(&of);
        }
        next
    }

    /// The one end of an act no part will tell: `act/progress` under its id.
    fn end(&mut self, ended: Ended, went: Went, why: &str, now_us: u64) {
        self.tell_end(&ended.outcome(went, why, now_us), now_us);
    }

    fn tell_end(&mut self, outcome: &pai_msgs::RobotOutcome, now_us: u64) {
        let task = self.turns.task_of(&outcome.ask);
        let said = match outcome.check() {
            Ok(()) => self.ended.tell_for(now_us, outcome, task),
            Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error.0)),
        };
        if let Err(error) = said {
            (self.note)(format!("act/progress {}: not said: {error}", outcome.ask));
        }
    }

    /// An act taken that can't go yet: only here is it known.
    fn waits(&mut self, act: Ended, asked_by: Option<String>, now_us: u64) {
        let ask = (act.ask.as_str(), act.cause.as_deref());
        let Some(kind) = pai_msgs::ActSort::of(act.who) else {
            return;
        };
        let waits = ActProgress::waits(ask, kind, act.what, now_us);
        self.going(waits, asked_by);
    }

    /// An act that waits or started, on `act/progress`, with the work and the person it is for.
    fn going(&mut self, told: ActProgress, asked_by: Option<String>) {
        let task = self.turns.task_of(&told.id);
        let told = ActProgress {
            task,
            asked_by,
            ..told
        };
        if told.check().is_err() || self.ended.goes_on(&told).is_err() {
            (self.note)(format!(
                "act/progress {}: not said {:?}",
                told.id, told.status
            ));
        }
    }

    /// Where `request` goes no further by what a person did, how its end says that, and with which ask of theirs: a stop
    /// it was asked before, or the quiet they want. `held` is told of the gate's own holds and of the world's too, and for
    /// words in need it says no more than that. In a fault nobody asked for quiet.
    fn a_person_did<'a>(
        &self,
        request: &ActRequest,
        why: &'a str,
    ) -> Option<(&'a str, Option<Option<String>>)> {
        let wants_quiet = || {
            let may = self.may_say_at.as_ref().map(|(_, may)| may);
            may.is_some_and(|may| may.ends_before_us.is_some())
        };
        match why {
            "held" | "stopped" if self.turns.stopped_before(request) => {
                Some(("stopped", Some(self.stopped.clone())))
            }
            "shut" if wants_quiet() => Some((why, Some(None))),
            _ => None,
        }
    }

    /// What became of a request, on `act/turns`; one passed over ends there, so the mind that
    /// asked is told on `act/progress` too. One already asked (`seen`) ends as its part says.
    fn tell(&mut self, request: &ActRequest, turn: &str, why: Option<&str>, now_us: u64) {
        if turn == "passed" && why != Some("seen") {
            self.pieces.over(&request.id);
        }
        if turn == "given" {
            self.tellings.given(request);
        }
        if turn == "passed"
            && let Some(why) = why.filter(|why| *why != "seen")
            && let Some(ended) = Ended::of(request)
        {
            let (why, person) = self.a_person_did(request, why).unwrap_or((why, None));
            let mut end = ended.outcome(Went::Dropped, why, now_us);
            if let Some(by_ask) = person {
                (end.by, end.by_ask) = (Some("person".to_owned()), by_ask);
            }
            self.tell_end(&end, now_us);
        }
        if ["waits", "follows"].contains(&turn)
            && let Some(ended) = Ended::of(request)
        {
            self.waits(ended, request.asked_by.clone(), now_us);
        }
        self.record.turn(request, turn, why, now_us);
        let told = ActTurn {
            id: request.id.clone(),
            cause: request.cause.clone(),
            asked_by: request.asked_by.clone(),
            of: turns::line_of(request).map(str::to_owned),
            from: request.from,
            kind: request.action.kind,
            turn: turn.into(),
            why: why.map(str::to_owned),
            at_us: now_us,
        };
        if let Err(error) = told.check() {
            (self.note)(format!("act/turns {}: not said: {}", told.id, error.0));
            return;
        }
        if let Err(error) = self.told.publish_json(now_us, &told) {
            (self.note)(format!("act/turns not written: {error}"));
        }
        self.decide(request, turn, why, now_us);
    }

    /// The same turn as `policy/decisions` says it, until 10 January (the
    /// PM's 18:23 on #12464): the whole `ImpulseDecision` the rc12 SDK's apps
    /// read, one for each request's turn and never one for a heard line.
    /// `impulse` is the request's id and `why` a code, so no words go in it.
    /// The opening is the world view's (`opening::from_world`), kept for the
    /// record; with none fresh, no record is written.
    fn decide(&mut self, request: &ActRequest, turn: &str, why: Option<&str>, now_us: u64) {
        let Some(opening) = self
            .opening_at
            .filter(|(at, _)| now_us.saturating_sub(*at) <= STALE_US)
            .map(|(_, opening)| opening)
        else {
            return;
        };
        let Some(decided) = decision(request, turn, why, opening) else {
            return;
        };
        if let Err(error) = decided.check() {
            (self.note)(format!(
                "policy/decisions {}: not said: {}",
                request.id, error.0
            ));
            return;
        }
        if let Err(error) = self.decisions.publish_json(now_us, &decided) {
            (self.note)(format!("policy/decisions not written: {error}"));
        }
    }

    /// The gate and the world's holds as last read, at `now_us`: a kept
    /// topic gone stale is unheard.
    fn gate(&self, now_us: u64) -> turns::Gate {
        let fresh = |at: u64| now_us.saturating_sub(at) <= STALE_US;
        turns::Gate {
            may_say: (self.may_say_at.as_ref())
                .filter(|(at, _)| fresh(*at))
                .map(|(_, may)| may.clone()),
            hold: self
                .hold_at
                .as_ref()
                .filter(|(at, _)| fresh(*at))
                .map(|(_, scopes)| GateHold {
                    scopes: scopes.clone(),
                    why: None,
                    word_us: None,
                    told_to_wait: None,
                }),
            world_holds: self
                .world_at
                .as_ref()
                .filter(|(at, _)| fresh(*at))
                .map(|(_, holds)| holds.clone())
                .unwrap_or_default(),
            head_leased: self
                .lease_at
                .as_ref()
                .is_some_and(|(at, held)| fresh(*at) && *held),
            head_reflex: self.reflex_at.is_some_and(|(at, plays)| fresh(at) && plays),
            head_elsewhere: self.other_plays,
            head_plays: self
                .plays_at
                .as_ref()
                .filter(|(at, _)| fresh(*at))
                .and_then(|(_, ask)| ask.clone()),
            // With no word of the world's it isn't known, and then nothing nobody asked for goes on.
            in_need: (self.world_at.as_ref().filter(|(at, _)| fresh(*at)))
                .and(self.world_seen.as_ref())
                .is_none_or(|world| world["signals"]["in_need_us"].is_u64()),
            quiet_night: (self.world_at.as_ref().filter(|(at, _)| fresh(*at)))
                .and(self.world_seen.as_ref())
                .is_some_and(|world| world["quiet_hours"] == true),
            nobody: (self.world_at.as_ref().filter(|(at, _)| fresh(*at)))
                .and(self.world_seen.as_ref())
                .is_some_and(fold::nobody),
        }
    }

    /// Everything that came since the last read, at `now_us`.
    fn read(&mut self, now_us: u64) {
        self.read_works(now_us);
        if let Some(read) = newest::<GateMaySay>(&mut self.may_say, &*self.note) {
            self.may_say_at = Some((now_us, read));
        }
        if let Some(read) = newest::<Value>(&mut self.hold, &*self.note) {
            let scopes = read["scopes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|scope| scope.as_str().map(str::to_owned))
                .collect();
            self.hold_at = Some((now_us, scopes));
        }
        if let Some(due) = newest::<pai_msgs::ScheduleDue>(&mut self.dues, &*self.note) {
            // The schedule says it each second, due or not: so a mind is seen before anything is.
            let minds = self.bus.publishers(pai_msgs::MindDecision::TOPIC);
            self.mind_was |= minds.is_ok_and(|by| !by.is_empty());
            self.rung.read(due);
        }
        if let Some(world) = self.world_said() {
            if let Some((stand, since_us)) = fold::stands(&world) {
                self.turns.stands(stand, since_us);
            }
            self.world_at = Some((now_us, world_holds(&world)));
            self.opening_at = opening::from_world(&world).map(|opening| (now_us, opening));
            self.world_seen = Some(world);
        }
        if let Some(light) = newest::<pai_msgs::Light>(&mut self.own_light, &*self.note) {
            self.turns.person_light(light);
        }
        if let Some(lease) = newest::<BodyLease>(&mut self.lease, &*self.note) {
            // The computer's hold stands while someone talks to the lamp too
            // (`suspended`): it ranks above speaking (the PM's 10:46).
            let held = lease.state != LeaseState::Free;
            self.lease_at = Some((now_us, held));
        }
        while let Ok(Some(message)) = self.plays.recv(Duration::ZERO) {
            match message.parse::<BodyNow>() {
                Ok(plays) => {
                    self.reflex_at = Some((now_us, plays.reflex.is_some() || plays.other));
                    self.other_plays = plays.other;
                    if let Some(ask) = &plays.ask {
                        self.turns.began(ask, now_us);
                    }
                    let since = self.plays_since.take();
                    self.plays_since = (plays.ask.clone()).map(|ask| {
                        since
                            .filter(|(before, _)| *before == ask)
                            .unwrap_or((ask, message.header.at_us.min(now_us)))
                    });
                    self.plays_at = Some((now_us, plays.ask));
                }
                Err(error) => (self.note)(format!("body/now not read: {error}")),
            }
        }
        while let Ok(Some(message)) = self.names.recv(Duration::ZERO) {
            // Once for each hearing, as soon as it is surely the name: it is told again as it gets
            // surer (contract 0.342), and a second time would be taken for the next line's.
            if let Ok(name) = message.parse::<pai_msgs::NameHeard>()
                && name.score >= pai_msgs::NameHeard::ITS_NAME
                && (name.hearing == 0 || name.hearing != self.named)
            {
                self.named = name.hearing;
                self.alone.named(name.began_us(message.header.at_us));
            }
        }
        while let Ok(Some(message)) = self.heard.recv(Duration::ZERO) {
            if let Ok(line) = message.parse::<pai_msgs::HearingLine>()
                && line.check().is_ok()
            {
                if line.r#final {
                    self.see_minds();
                }
                self.alone.heard(&line, now_us);
            }
        }
        while let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) {
            // One put right by the better words as well, which nothing here goes by.
            if message
                .parse()
                .is_ok_and(|verdict: pai_msgs::CallVerdict| verdict.settled)
            {
                self.held_for_the_world(pai_msgs::CallVerdict::TOPIC, &message);
            }
            if let Some(verdict) = judged(&message) {
                self.alone.judged(&verdict);
                self.record.verdict(&verdict, now_us);
                if let Some(ended_us) = verdict.ended_us {
                    self.turns.line_ended(&verdict.line, ended_us);
                }
                if verdict.settled {
                    let by_a_computer = verdict.called.why == Some(pai_msgs::CalledWhy::Computer);
                    self.turns.line_judged(&verdict.line, by_a_computer);
                    self.take_back_line(&verdict.line, now_us);
                }
                self.lines.judged(verdict);
            }
        }
        // Read after the verdicts, which say when each line ended.
        while let Ok(Some(message)) = self.stops.recv(Duration::ZERO) {
            if let Some(stop) = pai_msgs::GateStop::read(&message)
                && self.stopped.as_deref() != Some(stop.id.as_str())
            {
                self.stop(&stop, now_us);
            }
        }
        while let Ok(Some(message)) = self.voice.recv(Duration::ZERO) {
            match message.parse::<pai_msgs::VoiceNow>() {
                Ok(voice) if voice.check().is_ok() => {
                    self.voice_at = now_us;
                    let line = voice.answers.as_deref();
                    self.turns.answer_owed = voice.owed;
                    self.turns.answering(line.map(|line| (line, voice.at_us)));
                }
                Ok(_) => {}
                Err(error) => (self.note)(format!("voice/now not read: {error}")),
            }
        }
        while let Ok(Some(message)) = self.spoken.recv(Duration::ZERO) {
            match message.parse::<Value>() {
                Ok(said) => {
                    phrase(&mut self.phrases, &said);
                    if let Some(of) = said["of"].as_str() {
                        match said["ended"].as_str() {
                            Some("cut") => self.turns.speech_cut(of),
                            Some(_) => self.turns.speech_said(of, self.other_plays),
                            None => {}
                        }
                    }
                }
                Err(error) => (self.note)(format!("voice/phrase not read: {error}")),
            }
        }
        if now_us.saturating_sub(self.voice_at) > STALE_US {
            // A voice gone answers nobody.
            self.turns.answer_owed = false;
            self.turns.answering(None);
        }
        let gate = self.gate(now_us);
        let mut next = Vec::new();
        // Whoever has an ask is on a list, and strikes it off after telling its end. So what is told is
        // read after the lists, and the answers, which name what to look for, before them.
        let came: Vec<Answer> = (self.came.take().into_iter())
            .chain(std::iter::from_fn(|| self.answers.try_recv().ok()))
            .collect();
        for answer in &came {
            if let Some(talk) = answer.talk.clone() {
                let words = match &answer.replied.worded {
                    Some(Worded::Said(Some(say))) => talks::Words::Asked(say.clone()),
                    // No answer is not a no: the talk may still be said.
                    Some(Worded::Said(None)) | None => talks::Words::Unknown,
                    Some(Worded::Unsaid) => talks::Words::None,
                };
                self.talks.answered(talk, words);
            }
        }
        let mut decided = Vec::new();
        while let Ok(Some(message)) = self.minds.recv(Duration::ZERO) {
            if let Ok(decision) = message.parse::<pai_msgs::MindDecision>() {
                self.held_for_the_world(pai_msgs::MindDecision::TOPIC, &message);
                decided.push(decision);
            }
        }
        let find = |parts: &[&str], ask: &str| act_ends::find(&self.lists, parts, ask);
        if self.talks.is_open() {
            self.talks
                .look_at_the_talkers(|ask| find(&["mind"], ask) != Where::Nobody);
        }
        for decision in decided {
            for line in decision.also.iter().chain([&decision.cause_id]) {
                self.alone.over(line);
            }
            self.talks.decided(decision);
        }
        if self.talks.is_open() {
            self.talks
                .look_at_the_voices(|ask| find(act_ends::VOICE, ask));
        }
        let now = pai_ipc::monotonic_us();
        let (mut nobodys, mut missed) = (Vec::new(), Vec::new());
        self.unread.retain(|(asked, until_us)| {
            if *until_us >= now {
                return true;
            }
            match find(lists_of(asked.who), &asked.ask) {
                Where::Unreadable => return true,
                // Its part tells the end.
                Where::Held => {}
                Where::Ended(end) => missed.push(end),
                Where::Nobody | Where::NoList => nobodys.push(asked.clone()),
            }
            false
        });
        missed.extend(
            came.iter()
                .filter_map(|answer| answer.replied.known.clone()),
        );
        while let Ok(Some(message)) = self.outcomes.recv(Duration::ZERO) {
            let Ok(act) = message.parse::<ActProgress>() else {
                continue;
            };
            self.talks.started(&act);
            if let Some(outcome) = act.end() {
                self.held_for_the_world(ActProgress::TOPIC, &message);
                next.extend(self.ended_so(&outcome, &gate, now_us));
            }
        }
        // Told already, maybe not heard: how it ended stands on its part's list.
        for told in &missed {
            let Some(end) = told.end() else { continue };
            // Nor maybe by the world.
            if let Ok(body) = serde_json::to_value(told) {
                self.holds_for_the_world(ActProgress::TOPIC, told.at_us, body);
            }
            next.extend(self.ended_so(&end, &gate, now_us));
        }
        for asked in nobodys {
            if !self.over.contains(&asked.ask) {
                self.end(asked, Went::Dropped, NO_ANSWER, now_us);
            }
        }
        while let Ok(Some(message)) = self.lines_said.recv(Duration::ZERO) {
            if let Ok(line) = message.parse::<Value>() {
                self.record.said(&line, now_us);
            }
        }
        while let Ok(Some(message)) = self.light_shown.recv(Duration::ZERO) {
            if let Ok(show) = message.parse::<Value>() {
                self.record.light(&show, now_us);
            }
        }
        for Answer {
            id,
            replied,
            talk,
            say,
            work,
        } in came
        {
            if let Some(fits) = replied.fits {
                self.turns.fits(&id, fits);
                continue;
            }
            // One its part had and is through with has its end, whatever came of the answer.
            let told = self.over.contains(&id);
            if replied.look_again
                && !told
                && let Some(asked) = say.as_ref().or(work.as_ref())
            {
                self.unread.push((asked.clone(), 0));
            }
            if !replied.accepted {
                (self.note)(format!("act/request {id}: refused ({})", replied.why));
                self.turns.outcome(&id, &Went::Dropped, &gate, now_us);
                self.step_over(&id, Went::Dropped, Some(&replied.why), None);
            }
            if let (Some(talk), Some(Worded::Unsaid)) = (talk, &replied.worded) {
                self.end(talk, Went::Dropped, &replied.why, now_us);
            }
            if let Some(say) = say.filter(|_| !replied.accepted) {
                self.pieces.over(&id);
                if !told && !replied.told {
                    self.end(say, Went::Dropped, &replied.why, now_us);
                }
            }
            if let (Some(work), Some(went), false) = (work, replied.ends, told) {
                let end = pai_msgs::RobotOutcome {
                    effect: replied.effect(),
                    changes: replied.changes.clone(),
                    ..work.outcome(went, &replied.why, now_us)
                };
                self.tell_end(&end, now_us);
            }
            if let Some(at) = self.asking.iter().position(|(asked, _)| *asked == id) {
                let (_, call) = self.asking.swap_remove(at);
                self.reply(call, answered(replied));
            }
        }
        // Its words go out under asks its asker doesn't know: what goes with the talk starts now.
        for started in self.talks.heard() {
            self.going(started, None);
        }
        for end in self.talks.over(now_us) {
            self.tell_end(&end, now_us);
        }
        for ask in next {
            (self.note)(format!("act/request {}: the next move goes", ask.id()));
            self.send(ask, now_us);
        }
    }

    /// A person's stop: every turn ends and nothing asked before it goes; what a person asked for since stays (0.122). What waited (a step's later moves, a talk waiting for
    /// its verdict, a move waiting for its phrase) is told passed over as `held`, as the gate holds `all`
    /// just after a stop.
    fn stop(&mut self, stop: &pai_msgs::GateStop, now_us: u64) {
        self.stopped = Some(stop.id.clone());
        self.alone.stopped();
        self.record.stop(stop, now_us);
        // Work for an agent goes on after a "wait", only what it had on the robot ends.
        let waits = stop.by == pai_msgs::StopBy::Wait;
        self.turns.line_stops(&stop.id, stop.said());
        let mut dropped = if waits {
            self.turns.wait(stop.said(), stop.at_us)
        } else {
            self.turns.stop(stop.said(), stop.at_us)
        };
        let turns = &self.turns;
        // The voice counts an ask from when it got it, and may keep one that is over here. It would wait for the rest
        // of its words, which nobody takes any more, and say that it speaks for as long.
        for of in self.pieces.stop(|ask| turns.has(ask)) {
            let id = format!("{of}-{}", stop.id);
            self.parts.send(turns::Ask::Hush { id, of });
        }
        dropped.extend(self.phrases.let_go(|request| turns.ended_by_stop(request)));
        (self.note)(format!(
            "stop {}: every turn asked before it ends, {} waiting passed over",
            stop.id,
            dropped.len()
        ));
        for request in &dropped {
            self.tell(request, "passed", Some("held"), now_us);
        }
        // The lights its turns asked are given back, as `settle` gives one
        // back: the claim asked again, already lapsed. A person's own light,
        // the app's, a computer's and the mood's are other askers' claims, and
        // a stop leaves them (Peter-actor's 18:56 on #12464).
        let over = still_lit(&mut self.lit, stop.said(), pai_ipc::monotonic_us());
        for light in over.iter().filter(|_| !waits) {
            self.turns.stop_work_of(&light.ask);
        }
        self.give_back(&stop.id, over);
        if let Some(playing) = self.playing.take() {
            if self.turns.has_head(&playing.request.id) {
                self.playing = Some(playing);
            } else {
                if !waits {
                    self.turns.stop_work_of(&playing.request.id);
                }
                // As the parts say it of a move a stop cut.
                let by = Some(("person".to_owned(), Some(stop.id.clone())));
                self.act_over(playing, Went::Cut, "stopped", by, now_us);
            }
        }
        self.end_stopped_works(self.stopped.clone(), now_us);
    }

    /// The works a person's stop ended, or the end of a computer's `line`, are ended in their agents
    /// too: refused act by act, an agent went on for 8 to 13 s and told its work as done.
    fn end_stopped_works(&mut self, line: Option<String>, now_us: u64) {
        for task in self.turns.stopped_works() {
            self.parts.send(turns::Ask::Task {
                id: format!("stop-{task}-{now_us}"),
                line: line.clone(),
                stop: Some(turns::Which::Task(task)),
                sign_in: None,
                answer: None,
                line_us: None,
                person: None,
            });
        }
    }

    /// `lights` are given back for the ask `id`, each at its claim.
    fn give_back(&mut self, id: &str, lights: Vec<Lit>) {
        for Lit {
            source,
            priority,
            light,
            ..
        } in lights
        {
            let shown = Shown {
                light,
                pattern: None,
                pixels: None,
                drawn: None,
                fade_ms: None,
                lasts_us: 0,
                back: true,
            };
            if let Err(error) = light_request(id, None, source.as_deref(), shown, priority)
                .and_then(|request| self.lights.publish_json(pai_ipc::monotonic_us(), &request))
            {
                (self.note)(format!("{id}: light not given back: {error}"));
            }
        }
    }
}

/// A request's turn as `policy/decisions`' `ImpulseDecision`, with blue's
/// fields (c7989697619): given is `go` (to the talker for a talk, to the
/// skills' way for the rest, by its claim's length), `follows` and `waits`
/// are `wait`, and passed is `dropped` with its code. None for a turn this
/// layer doesn't tell.
pub fn decision(
    request: &ActRequest,
    turn: &str,
    why: Option<&str>,
    opening: pai_msgs::Opening,
) -> Option<pai_msgs::ImpulseDecision> {
    use pai_msgs::{DecisionTo, ImpulseVerdict};
    // Taking an act back is no choice to act, and nor is what the lamp feels.
    if matches!(request.action.kind, ActionKind::Withdraw | ActionKind::Feel) {
        return None;
    }
    let (verdict, why) = match turn {
        "given" => (ImpulseVerdict::Go, "given"),
        "follows" | "waits" => (ImpulseVerdict::Wait, turn),
        "passed" => (ImpulseVerdict::Dropped, why.unwrap_or("passed")),
        _ => return None,
    };
    let go = verdict == ImpulseVerdict::Go;
    Some(pai_msgs::ImpulseDecision {
        decision: pai_msgs::Decision {
            about: pai_msgs::ImpulseDecision::ABOUT.into(),
            choice: verdict.as_str().into(),
            probability: if go { 1.0 } else { 0.0 },
            answers: Default::default(),
            by: "rule".into(),
            took_ms: 0,
            shadow: false,
            request: None,
            task: None,
            arrival: None,
            ask: None,
            proposal: None,
        },
        impulse: request.id.clone(),
        verdict,
        why: why.into(),
        to: go.then_some(if request.action.kind == pai_msgs::ActionKind::Talk {
            DecisionTo::Mind
        } else {
            DecisionTo::Skill
        }),
        opening,
        deadline_ms: go.then(|| {
            u32::try_from(turns::holds_us(request.action.kind) / 1_000).unwrap_or(u32::MAX)
        }),
    })
}

/// One `voice/phrase`: a phrase begins (`of`, `mark`, `at_us`), or its speech
/// is over (`of`, `ended`: `done` or `cut`). Anything else says nothing.
fn phrase(phrases: &mut phrases::Phrases, said: &Value) {
    let Some(of) = said["of"].as_str() else {
        return;
    };
    if let Some(how) = said["ended"].as_str() {
        phrases.ends(of, how == "cut");
    } else if let (Some(mark), Some(at_us)) = (said["mark"].as_str(), said["at_us"].as_u64()) {
        phrases.begins(of, mark, at_us);
    }
}

/// The newest message waiting on a kept topic, read as `T`.
fn newest<T: serde::de::DeserializeOwned>(
    subscriber: &mut Subscriber,
    note: &dyn Fn(String),
) -> Option<T> {
    let mut newest = None;
    while let Ok(Some(message)) = subscriber.recv(Duration::ZERO) {
        match serde_json::from_slice(&message.payload) {
            Ok(read) => newest = Some(read),
            Err(error) => note(format!("{} not read: {error}", subscriber.topic())),
        }
    }
    newest
}

/// A topic read from its writers, as the kernel names them (Linux, every
/// lamp). Off Linux no kernel names a sender, so the check can't be made:
/// there it is read by its type alone, as in the tests, which write as the other parts.
#[cfg(all(target_os = "linux", not(test)))]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_from(topic, BUS_NAME, type_name, writers)
}

#[cfg(not(all(target_os = "linux", not(test))))]
fn one_writer(
    bus: &Bus,
    topic: &str,
    type_name: &str,
    _writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, BUS_NAME, type_name)
}

/// The ask to say `words`, all there is, to who said `line`.
fn alone_request(line: &str, words: String, now_us: u64) -> ActRequest {
    let id = format!("act-alone-{now_us}");
    ActRequest {
        at_us: now_us,
        cause: Some(line.to_owned()),
        asked_by: None,
        from: pai_msgs::ActFrom::Talk,
        action: pai_msgs::StepAction {
            kind: ActionKind::Talk,
            what: "answer".to_owned(),
            args: Default::default(),
            answers: Some(line.to_owned()),
        },
        when: None,
        withheld: None,
        forgot_us: None,
        drawn: None,
        piece: Some(pai_msgs::TalkPiece {
            whole_so_far: false,
            unbroken: false,
            talk: id.clone(),
            n: 1,
            text: words,
            marks: Vec::new(),
            ended: Some(pai_msgs::AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
            own: None,
        }),
        said_us: None,
        caller: None,
        task: None,
        id,
    }
}

/// An act's claim at `priority`, on the host's clock as every part judges a
/// claim, for as long as a turn holds ([`turns::HOLDS_US`]).
fn claim(priority: Priority) -> pai_msgs::Claim {
    claim_for(priority, turns::HOLDS_US)
}

/// The claim `pai-act` asks at `priority`, for `holds_us` from now.
fn claim_for(priority: Priority, holds_us: u64) -> pai_msgs::Claim {
    pai_msgs::Claim {
        source: SOURCE.into(),
        priority,
        clock_id: pai_bus::kernel_boot_id().unwrap_or("host").to_owned(),
        until_us: pai_ipc::monotonic_us() + holds_us,
    }
}

/// A light `pai-act` asked, at its claim, until the claim ends.
#[derive(Clone, Debug, PartialEq)]
struct Lit {
    /// The ask that lit it.
    ask: String,
    from: pai_msgs::ActFrom,
    /// Whose it is at the ring; none, `pai-act`'s own ([`SOURCE`]).
    source: Option<String>,
    priority: Priority,
    light: serde_json::Map<String, Value>,
    /// When a person asked for it, when that is known.
    asked_us: Option<u64>,
    /// It is owed ([`ActRequest::owed`]).
    owed: bool,
    until_us: u64,
}

/// A light sent: the newest of each asker's is kept, as the ring keeps it; one given `back`
/// leaves nothing to give back.
fn lit(lit: &mut Vec<Lit>, asked: Lit, back: bool) {
    lit.retain(|kept| kept.source != asked.source);
    if !back {
        lit.push(asked);
    }
}

/// The lights whose claim still holds at `now_us`, each to be given back and none of them kept. One
/// a person is known to have asked for no earlier than the stop at `said_us` stays, and so do the
/// app's, a computer's and one that is owed, which are theirs to take back.
fn still_lit(lit: &mut Vec<Lit>, said_us: u64, now_us: u64) -> Vec<Lit> {
    use pai_msgs::ActFrom::{App, Computer};
    let since = |kept: &Lit| {
        kept.owed
            || matches!(kept.from, App | Computer)
            || kept.asked_us.is_some_and(|asked| asked >= said_us)
    };
    let (stay, over): (Vec<_>, Vec<_>) = std::mem::take(lit).into_iter().partition(since);
    *lit = stay;
    over.into_iter()
        .filter(|kept| kept.until_us > now_us)
        .collect()
}

/// A light as the action layer asks it: what the ring shows, how it moves
/// and fades, for how long, and whether it is given back.
struct Shown {
    light: serde_json::Map<String, Value>,
    pattern: Option<Value>,
    pixels: Option<Value>,
    drawn: Option<pai_msgs::DrawnLight>,
    fade_ms: Option<u64>,
    lasts_us: u64,
    back: bool,
}

/// A light as `light/request`, checked as the ring checks it. One given
/// `back` is asked again with its time already passed and no id of its own:
/// it ends the light it gives back, and is never told as dropped. It goes under its asker's own
/// `source`, so that two askers' lights are two at the ring; none, `pai-act`'s.
fn light_request(
    id: &str,
    cause: Option<&str>,
    source: Option<&str>,
    shown: Shown,
    priority: Priority,
) -> io::Result<pai_msgs::LightRequest> {
    let bad = |error: String| io::Error::new(io::ErrorKind::InvalidData, error);
    let mut claim = claim(priority);
    if let Some(source) = source {
        claim.source = source.to_owned();
    }
    claim.until_us = pai_ipc::monotonic_us().saturating_add(shown.lasts_us);
    let mut asked = if shown.back {
        claim.until_us = pai_ipc::monotonic_us();
        json!({"claim": claim, "light": shown.light})
    } else {
        json!({"claim": claim, "light": shown.light, "id": id, "cause": cause})
    };
    if let Some(pattern) = shown.pattern {
        asked["pattern"] = pattern;
    }
    if let Some(pixels) = shown.pixels {
        asked["pixels"] = pixels;
    }
    if let Some(drawn) = shown.drawn {
        asked["drawn"] = json!(drawn);
    }
    if let Some(fade_ms) = shown.fade_ms {
        asked["fade_ms"] = Value::from(fade_ms);
    }
    let request: pai_msgs::LightRequest =
        serde_json::from_value(asked).map_err(|error| bad(error.to_string()))?;
    request.check().map_err(|error| bad(error.0))?;
    Ok(request)
}

/// `act/ask`'s yes, with nothing more to say.
fn given() -> ActAskReply {
    ActAskReply {
        turn: "given".into(),
        ..ActAskReply::default()
    }
}

/// The mood's light (`from: expression`), under a name of its own for each
/// cause: the ring keeps one light for each asker, the newest, so a feeling
/// renewed under [`SOURCE`] would end what the mind asked. A sign's end says by its
/// cause what it was for. A feeling's carries neither its id nor its cause, so the
/// ring tells no end of it ([`ActRequest::FEELING`]).
fn of_the_mood(mut request: pai_msgs::LightRequest) -> pai_msgs::LightRequest {
    request.claim.source = moods_source(request.cause.as_deref());
    if request.cause.as_deref() == Some(ActRequest::FEELING) {
        (request.id, request.cause) = (None, None);
    }
    request
}

/// Whose the mood's light of `cause` is at the ring. That it thinks takes the place of its answer to the call.
fn moods_source(cause: Option<&str>) -> String {
    match cause {
        None => "expression".to_owned(),
        Some(ActRequest::THINKS | ActRequest::TOUCHED) => {
            format!("expression-{}", ActRequest::CALLED)
        }
        Some(cause) => format!("expression-{cause}"),
    }
}

/// The developer kit's bridge as the kernel names it.
const KIT: &str = "pai-bridge.service";

/// Whether the developer kit may ask `request`. A laptop's program could change the lamp's volume,
/// light, timers and reminders before their changes came here, and it gains nothing by their coming:
/// the volume's and the schedule's named functions and the light, as an app's own ask for nobody
/// by name, and nothing else. `light {to}` is what the bridge makes of the seven light functions of
/// `actions/call`, which programs already out call by name, and `light {light}`, the light whole,
/// of what they publish on `light/command`.
fn the_kit_may(request: &ActRequest) -> bool {
    let args = &request.action.args;
    // The one table of who does what.
    let named = match pai_msgs::Actor::of_call(&request.action.what) {
        pai_msgs::Actor::Voice | pai_msgs::Actor::Schedule => true,
        pai_msgs::Actor::Light => {
            args.len() == 1 && (args.contains_key("to") || args.contains_key("light"))
        }
        _ => false,
    };
    request.from == pai_msgs::ActFrom::App
        && request.action.kind == ActionKind::Call
        && named
        // Its own ask, never a line a person said to the lamp.
        && request.asked_by.as_ref() == Some(&request.id)
        && request.caller.is_none()
        && request.action.answers.is_none()
        && request.when.is_none()
        && request.piece.is_none()
        && request.drawn.is_none()
        && request.said_us.is_none()
}

/// What a developer's program may ask in its own name: a move, a light, and its own act taken back,
/// never as a person's ask or in answer to their line.
fn the_kits_program_may(request: &ActRequest) -> bool {
    request.from == pai_msgs::ActFrom::Computer
        && matches!(
            request.action.kind,
            ActionKind::Act | ActionKind::Body | ActionKind::Light | ActionKind::Withdraw
        )
        && request.asked_by.is_none()
        && request.action.answers.is_none()
}

/// What a developer's program may have said: its own words, all of them and as they are written, by
/// when they begin at the latest, and the same taken back. No priority, no recording, no mark.
fn a_program_may_say(request: &ActRequest) -> bool {
    let whole = |piece: &pai_msgs::TalkPiece| {
        piece.n == 1 && piece.ended == Some(pai_msgs::AnswerEnd::Whole) && piece.marks.is_empty()
    };
    let words = match request.action.kind {
        ActionKind::Talk => request.piece.as_ref().is_some_and(whole),
        ActionKind::Withdraw => request.piece.is_none(),
        _ => false,
    };
    let known = [ActRequest::SOURCE, ActRequest::BEGINS_BY];
    request.from == pai_msgs::ActFrom::Program
        && words
        && (request.action.args.keys()).all(|key| known.contains(&key.as_str()))
        && request.asked_by.is_none()
        && request.action.answers.is_none()
        && request.when.is_none()
        && request.drawn.is_none()
}

// A scheduled run is a private ask, never a step on the request topic.
fn names_a_set_time(request: &ActRequest) -> bool {
    request.action.kind == ActionKind::Skill && request.action.args.contains_key("at_its_time")
}

fn may_ask_for(unit: Option<&str>, request: &ActRequest) -> bool {
    if names_a_set_time(request) {
        // The schedule queue has a single reader. No arbitrary args, line
        // attribution, or other act may ride on that reader's permission.
        return matches!(unit, Some("pai-tasks.service") | None)
            && pai_msgs::is_skill(&request.action.what)
            && request.cause.as_ref().is_some_and(|cause| {
                *request
                    == ActRequest::scheduled_skill(
                        request.id.clone(),
                        cause.clone(),
                        request.action.what.clone(),
                        request.at_us,
                    )
            });
    }
    ActAskReply::may_ask(unit, request.from)
        && ActAskReply::may_name(unit, request.source())
        && its_asker_may(unit, request)
}

/// Whether `unit` may ask `request`: the developer kit its few, and a program's whole line for the
/// schedule from the developer kit alone. No unit is named off a lamp.
fn its_asker_may(unit: Option<&str>, request: &ActRequest) -> bool {
    match unit {
        None => true,
        Some(KIT) => {
            the_kit_may(request) || the_kits_program_may(request) || a_program_may_say(request)
        }
        Some(_) => {
            request.action.kind != ActionKind::Call
                || request.action.what != pai_msgs::Actor::SCHEDULE_CHANGE
        }
    }
}

/// `act/ask`'s refusal, with its short code.
fn refused(why: &str) -> ActAskReply {
    ActAskReply {
        turn: "refused".into(),
        why: Some(why.into()),
        ..ActAskReply::default()
    }
}

/// A part's answer, as `act/ask` gives it to the asker.
fn answered(replied: Replied) -> ActAskReply {
    ActAskReply {
        turn: if replied.accepted { "given" } else { "refused" }.into(),
        behind: None,
        why: (!replied.accepted).then_some(replied.why),
        next: replied.next,
        result: replied.result,
    }
}

/// Who may call `act/ask`: the talker ([`ActAskReply::CALLERS`]), and off a
/// lamp, where no kernel or no unit names a caller (a Mac, the virtual lamp's
/// container: `LAMPOS_CONTAINER=1`, which no product unit sets), this
/// process's own user, as pai-mind takes its own private asks.
fn callers() -> Vec<pai_bus::Writer> {
    let mut callers = ActAskReply::CALLERS.to_vec();
    let container = std::env::var("LAMPOS_CONTAINER").as_deref() == Ok("1");
    if pai_bus::service::GUESSES_SAME_USER_CALLERS || container {
        callers.push(pai_bus::Writer::same_user());
    }
    callers
}

/// The parts' threads, one for each: the talker words a talk for seconds, and
/// may itself ask for a move or a skill meanwhile.
struct Parts {
    body: Sender<turns::Ask>,
    skills: Sender<turns::Ask>,
    mind: Sender<turns::Ask>,
    volume: Sender<turns::Ask>,
    schedule: Sender<turns::Ask>,
    light: Sender<turns::Ask>,
    settings: Sender<turns::Ask>,
    memory: Sender<turns::Ask>,
    expression: Sender<turns::Ask>,
    tasks: Sender<turns::Ask>,
    voice: Sender<turns::Ask>,
}

impl Parts {
    fn new(bus: &Bus, answers: &Sender<Answer>) -> Self {
        let part = |name: &str| part(name, bus.clone(), answers.clone());
        Self {
            body: part("act-body"),
            skills: part("act-skills"),
            mind: part("act-mind"),
            volume: part("act-volume"),
            schedule: part("act-schedule"),
            light: part("act-light"),
            settings: part("act-settings"),
            memory: part("act-memory"),
            expression: part("act-feel"),
            tasks: part("act-tasks"),
            voice: part("act-voice"),
        }
    }

    /// `ask` to its part's thread. A light with a claim never comes here
    /// ([`Act::send`]); one asked for by name does.
    fn send(&self, ask: turns::Ask) {
        let part = match &ask {
            turns::Ask::Skill { .. } => &self.skills,
            turns::Ask::Talk { .. } | turns::Ask::Fits { .. } => &self.mind,
            turns::Ask::Rang { .. } => &self.schedule,
            turns::Ask::Unlight { .. } => &self.light,
            turns::Ask::Call { name, args, .. } => {
                let args = json!(args);
                match pai_msgs::Actor::of_ask(name, &args) {
                    pai_msgs::Actor::Voice => &self.volume,
                    pai_msgs::Actor::Light => &self.light,
                    pai_msgs::Actor::Schedule => &self.schedule,
                    // One of the lamp's other settings, or a name nobody has.
                    _ => &self.settings,
                }
            }
            turns::Ask::Note(_) => &self.memory,
            turns::Ask::Feel { .. } => &self.expression,
            turns::Ask::Task { .. } => &self.tasks,
            turns::Ask::Say { .. }
            | turns::Ask::More { .. }
            | turns::Ask::Sound { .. }
            | turns::Ask::Hush { .. } => &self.voice,
            // An act is played here and never comes this way ([`Act::send`]).
            turns::Ask::Move { .. }
            | turns::Ask::End { .. }
            | turns::Ask::Light { .. }
            | turns::Ask::Pose { .. }
            | turns::Ask::Act(_) => &self.body,
        };
        let _ = part.send(ask);
    }
}

/// A thread that asks one part each of its acts in turn. What became of each
/// goes back as an [`Answer`]; how it went comes on `act/progress`.
fn part(name: &str, bus: Bus, answers: Sender<Answer>) -> Sender<turns::Ask> {
    let (asks_in, asks) = mpsc::channel::<turns::Ask>();
    let _ = thread::Builder::new().name(name.into()).spawn(move || {
        let mut body = None::<Client>;
        let mut skills = None::<Client>;
        let mut mind = None::<Client>;
        let mut volume = None::<Client>;
        let mut schedule = None::<Client>;
        let mut light = None::<Client>;
        let mut kept = settings::Kept::default();
        let mut memory = None::<Client>;
        let mut expression = None::<Client>;
        let mut tasks = None::<tasks::Work>;
        let mut voice = voice::Voice::default();
        for ask in asks {
            let id = ask.id().to_owned();
            let talk = match &ask {
                turns::Ask::Talk { cause, .. } => Some(Ended {
                    ask: id.clone(),
                    cause: cause.clone(),
                    who: pai_msgs::Actor::Voice,
                    what: "talk".to_owned(),
                }),
                _ => None,
            };
            let say = match &ask {
                turns::Ask::Say { cause, .. } | turns::Ask::Sound { cause, .. } => Some(Ended {
                    ask: id.clone(),
                    cause: cause.clone(),
                    who: pai_msgs::Actor::Voice,
                    what: SAY.to_owned(),
                }),
                _ => None,
            };
            let work = match &ask {
                turns::Ask::Task {
                    line,
                    sign_in,
                    answer,
                    ..
                } => Some(Ended {
                    ask: id.clone(),
                    cause: line.clone(),
                    who: pai_msgs::Actor::Tasks,
                    what: match (sign_in, answer) {
                        (Some(_), _) => "sign_in",
                        (None, Some(_)) => "answer",
                        (None, None) => "stop",
                    }
                    .to_owned(),
                }),
                turns::Ask::Call {
                    name, args, cause, ..
                } if settings::is_asked_here(name, &json!(args)) => Some(Ended {
                    ask: id.clone(),
                    cause: cause.clone(),
                    who: pai_msgs::Actor::Actions,
                    what: match name == pai_msgs::SET_SETTING {
                        true => named_setting(args),
                        false => name.clone(),
                    },
                }),
                turns::Ask::Move { cause, name, .. } => Some(Ended {
                    ask: id.clone(),
                    cause: cause.clone(),
                    who: pai_msgs::Actor::Body,
                    what: pai_msgs::RobotOutcome::act(pai_msgs::RobotOutcome::MOVE, Some(name))
                        .unwrap_or_else(|| pai_msgs::RobotOutcome::MOVE.to_owned()),
                }),
                turns::Ask::Skill { cause, skill, .. } => Some(Ended {
                    ask: id.clone(),
                    cause: cause.clone(),
                    who: pai_msgs::Actor::Skills,
                    what: pai_msgs::RobotOutcome::act("run", Some(skill))
                        .unwrap_or_else(|| "run".to_owned()),
                }),
                turns::Ask::Call {
                    name, args, cause, ..
                } => {
                    let (who, what) = Ended::of_call(name, &json!(args));
                    Some(Ended {
                        ask: id.clone(),
                        cause: cause.clone(),
                        who,
                        what,
                    })
                }
                _ => None,
            };
            let clients = Clients {
                body: &mut body,
                skills: &mut skills,
                mind: &mut mind,
                volume: &mut volume,
                schedule: &mut schedule,
                light: &mut light,
                kept: &mut kept,
                memory: &mut memory,
                expression: &mut expression,
                tasks: &mut tasks,
                voice: &mut voice,
            };
            let replied = act(&bus, clients, ask);
            let answer = Answer {
                id,
                replied,
                talk,
                say,
                work,
            };
            if answers.send(answer).is_err() {
                return;
            }
        }
    });
    asks_in
}

/// The parts' clients, each made when first needed and dropped when a call
/// fails.
struct Clients<'a> {
    body: &'a mut Option<Client>,
    skills: &'a mut Option<Client>,
    mind: &'a mut Option<Client>,
    volume: &'a mut Option<Client>,
    schedule: &'a mut Option<Client>,
    light: &'a mut Option<Client>,
    /// `pai-voice`, `pai-eyes` and `pai-skills`, for what each keeps.
    kept: &'a mut settings::Kept,
    memory: &'a mut Option<Client>,
    expression: &'a mut Option<Client>,
    /// `pai-tasks`, with the work it has prepared.
    tasks: &'a mut Option<tasks::Work>,
    /// `pai-voice`, with the talk it says.
    voice: &'a mut voice::Voice,
}

type MakesClient = fn(&Bus) -> io::Result<Client>;

/// The answer to a call whose name no part has: refused, in the words a person may be told.
fn nobody_does_it() -> Replied {
    Replied {
        result: Some(json!({"error": "I can't do that."})),
        ..Replied::refused("unknown_function")
    }
}

/// What a part's reply says: taken, or refused with its short code. A
/// failed call leaves the client in doubt: a new one next time.
fn taken(
    reply: io::Result<Value>,
    slot: &mut Option<Client>,
    (bus, parts, id): (&Bus, &[&str], &str),
) -> Replied {
    match reply {
        Ok(mut reply) => {
            // `memory/note` says `taken`.
            let accepted = ["accepted", "ok", "taken"]
                .iter()
                .any(|yes| reply[*yes] == true);
            let why = reply["why"].as_str().or(reply["code"].as_str());
            let said = if accepted {
                Replied::taken()
            } else {
                Replied::refused(why.unwrap_or("refused"))
            };
            Replied {
                next: reply["next"].as_str().map(str::to_owned),
                // A part may say why in words (`error`), which the asker
                // words its answer from.
                result: match reply.get_mut("result").map(Value::take) {
                    Some(result) if !result.is_null() => Some(result),
                    _ => reply
                        .get("error")
                        .map(|error| json!({"error": error.clone()})),
                },
                ..said
            }
        }
        Err(error) => {
            *slot = None;
            unanswered(bus, parts, id, &error)
        }
    }
}

/// The height kept on `body/stand_asked`, and the one a person asked for: with none, the lamp's own.
fn height(bus: &Bus) -> io::Result<pai_msgs::StandAsked> {
    use pai_msgs::StandAsked;
    let kept = bus.latest(StandAsked::TOPIC)?;
    let kept = kept.and_then(|kept| kept.parse::<StandAsked>().ok());
    Ok(kept.unwrap_or(StandAsked::theirs(StandAsked::MOST)))
}

/// The height the lamp stands at from now on, kept on `body/stand_asked` until the next.
fn keep_height(bus: &Bus, height: pai_msgs::StandAsked) -> io::Result<()> {
    use pai_msgs::StandAsked;
    bus.publisher_declared(StandAsked::TOPIC, &StandAsked::declaration(), BUS_NAME)?
        .publish_json(pai_ipc::monotonic_us(), &height)
        .map(drop)
}

/// Why the lamp's own `stand`, its minds' or an agent's, isn't made at a height over the one a
/// person asked for, nor a move of its own that would stand it up again: somebody who has it sit finds it so.
const PERSON_ASKED_LOWER: &str = "person_asked_lower";

/// One act asked of its part: taken, or refused with a short code.
fn act(bus: &Bus, clients: Clients<'_>, ask: turns::Ask) -> Replied {
    use turns::Ask;
    match ask {
        Ask::Move {
            id,
            cause,
            name,
            level,
            share,
            theirs,
            down,
            priority,
            drawn,
            asked_at_us,
            said_us,
            instead,
            from,
            source,
        } => {
            if down {
                return Replied::refused(PERSON_ASKED_LOWER).ended(Went::Dropped);
            }
            // The height first: the body reads it as it takes the `stand`, and is there once the
            // lamp is.
            let mut before = None;
            if name == pai_msgs::BodyMoveRequest::STAND && drawn.is_none() {
                let was = match height(bus) {
                    Ok(was) => was,
                    Err(error) => return Replied::failed(&error).ended(Went::Failed),
                };
                let person = was.persons();
                // One that names no height is at the person's.
                let share = share.unwrap_or(person);
                if share > person && !theirs {
                    return Replied::refused(PERSON_ASKED_LOWER).ended(Went::Dropped);
                }
                let to = pai_msgs::StandAsked {
                    share,
                    person: Some(if theirs { share } else { person }),
                };
                if to != was
                    && let Err(error) = keep_height(bus, to)
                {
                    return Replied::failed(&error).ended(Went::Failed);
                }
                before = Some((was, to)).filter(|(was, to)| was != to);
            }
            // A move holds its claim long enough to play whole from a fold.
            let mut claim = claim_for(priority, turns::MOVE_HOLDS_US);
            claim.source = source.unwrap_or(claim.source);
            let mut asked = json!({"id": id, "cause": cause, "claim": claim, "move": name,
                "asked_at_us": asked_at_us, "from": from});
            if let Some(said_us) = said_us {
                asked["said_us"] = Value::from(said_us);
            }
            if let Some(level) = level {
                asked["level"] = Value::from(level);
            }
            if let Some(drawn) = drawn {
                asked["drawn"] = json!(drawn);
            }
            if let Some(instead) = instead {
                asked["instead"] = json!(instead);
            }
            let reply = held(clients.body, || {
                Client::new(bus, "body/move", "pai_msgs/BodyMove", BUS_NAME)
            })
            .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            let replied = taken(reply, clients.body, (bus, &["body"], &id));
            // A `stand` the body doesn't take leaves the height as it was, unless another asked since.
            // One it didn't answer may have been taken.
            if let Some((was, to)) = before
                && !replied.accepted
                && (replied.why != NO_ANSWER || replied.ends.is_some())
                && height(bus).is_ok_and(|kept| kept == to)
            {
                let _ = keep_height(bus, was);
            }
            replied
        }
        Ask::Say { .. } | Ask::More { .. } | Ask::Sound { .. } | Ask::Hush { .. } => {
            voice::ask(bus, clients.voice, ask)
        }
        Ask::End { id, of } => {
            let reply = held(clients.body, || {
                Client::new(bus, "body/move", "pai_msgs/BodyMove", BUS_NAME)
            })
            .and_then(|client| client.call(&id, &json!({"id": id, "end": of}), ACT_WAIT));
            taken(reply, clients.body, (bus, &["body"], &id))
        }
        Ask::Unlight { id, source, of } => {
            let mut claim = claim(Priority::Idle);
            claim.source = source;
            let asked = json!({"op": "withdraw", "id": id, "of": of, "claim": claim});
            let reply = held(clients.light, || light_client(bus))
                .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            taken(reply, clients.light, (bus, &["light"], &id))
        }
        Ask::Skill {
            id,
            cause,
            skill,
            args,
            priority,
            said_us,
        } => {
            let asked = json!({"id": id, "cause": cause, "claim": claim(priority),
                "said_us": said_us, "skill": skill, "impulse": null, "args": args});
            let reply = held(clients.skills, || skills_client(bus))
                .and_then(|client| client.call(&id, &asked, ACT_WAIT));
            taken(reply, clients.skills, (bus, &["skills"], &id))
        }
        Ask::Talk {
            id,
            what,
            answers,
            args,
            withheld,
            forgot_us,
            ..
        } => {
            // The talker words it (`mind/moment`'s `talk`): its reply takes
            // the talk's id, and says whether it spoke.
            let mut talk = talk_of(&id, &what, answers.as_deref(), args);
            if let Some(why) = withheld {
                talk["withheld"] = json!(why);
            }
            if let Some(forgot_us) = forgot_us {
                talk["forgot_us"] = json!(forgot_us);
            }
            let asked = json!({"opening": "settled",
                "deadline_ms": TALK_WITHIN_MS, "talk": talk});
            let limit = Duration::from_millis(TALK_WITHIN_MS + TALK_ANSWER_GRACE_MS);
            match held(clients.mind, || mind_client(bus))
                .and_then(|client| client.call(&id, &asked, limit))
            {
                Ok(reply) if taken_of(&reply).contains(&id) && reply["said"] == true => Replied {
                    worded: Some(Worded::Said(reply["say"].as_str().map(str::to_owned))),
                    ..Replied::taken()
                },
                // The voice was asked and gave no answer: not taken, and its end tells whether the
                // words were said.
                Ok(reply) if reply["say"].is_string() => Replied {
                    worded: Some(Worded::Said(reply["say"].as_str().map(str::to_owned))),
                    ..Replied::refused(reply["why"].as_str().unwrap_or(NOT_SAID))
                },
                Ok(reply) => Replied {
                    worded: Some(Worded::Unsaid),
                    ..Replied::refused(reply["why"].as_str().unwrap_or(NOT_SAID))
                },
                Err(error) => {
                    *clients.mind = None;
                    // One that had it and let it go has told its decision.
                    let never = error.kind() != io::ErrorKind::TimedOut
                        && unanswered(bus, &["mind"], &id, &error).ends.is_some();
                    Replied {
                        worded: never.then_some(Worded::Unsaid),
                        ..Replied::failed(&error)
                    }
                }
            }
        }
        Ask::Fits { id, words } => {
            // The question's own id: the line itself is asked for later, if it fits.
            let call = format!("{id}-fits");
            let asked = json!({pai_msgs::LineFits::ARG: {"id": id, "words": words}});
            let limit = Duration::from_millis(TALK_WITHIN_MS);
            let reply = held(clients.mind, || mind_client(bus))
                .and_then(|client| client.call(&call, &asked, limit));
            let fits = match reply {
                Ok(reply) if taken_of(&reply).contains(&id) => Some(true),
                Ok(reply) if reply["why"] == turns::OTHERS_TALK => Some(false),
                Ok(_) => None,
                Err(_) => {
                    *clients.mind = None;
                    None
                }
            };
            Replied {
                fits: Some(fits),
                ..Replied::taken()
            }
        }
        // Refused, as the schedule changed meanwhile, it is told again with its next word.
        Ask::Rang { id, body } => {
            let reply = held(clients.schedule, || schedule_client(bus))
                .and_then(|client| client.call(&id, &body, ACT_WAIT));
            taken(reply, clients.schedule, (bus, &["schedule"], &id))
        }
        Ask::Call {
            source,
            id,
            cause,
            name,
            args,
            caller,
            by,
            priority,
            said_us,
        } => {
            let given = json!(args);
            if settings::is_asked_here(&name, &given) {
                let person = own_face::whose(&name, by.person.as_deref(), caller.as_ref());
                let face = by.face.as_ref();
                if pai_msgs::is_their_face(&name) {
                    return own_face::call(
                        bus,
                        &mut clients.kept.eyes,
                        &id,
                        &name,
                        &given,
                        (person, face),
                    );
                }
                if name == pai_msgs::TURN_SKILLS {
                    return settings::turn_skills(bus, &mut clients.kept.skills, &id, &given)
                        .telling();
                }
                let line = settings::Line {
                    id: cause.as_deref(),
                    person,
                };
                return settings::set(bus, clients.kept, clients.tasks, &id, line, &given);
            }
            let mut claim = claim(priority);
            if let Some(source) = source {
                claim.source = source;
            }
            let mut asked = json!({"op": "call", "name": name, "args": args, "id": id,
                "cause": cause, "claim": claim});
            let who = pai_msgs::Actor::of_ask(&name, &given);
            let (slot, client): (_, MakesClient) = match who {
                pai_msgs::Actor::Voice => (clients.volume, volume_client),
                pai_msgs::Actor::Light => {
                    asked["said_us"] = json!(said_us);
                    (clients.light, light_client)
                }
                pai_msgs::Actor::Schedule => {
                    // An app and a skill's step say whose it is; for a line a person said, it is
                    // the line's own. A program's whole line says so itself.
                    if name != pai_msgs::Actor::SCHEDULE_CHANGE {
                        asked["caller"] = caller
                            .map_or_else(|| self::caller(&by, private_room()), |own| json!(own));
                    }
                    (clients.schedule, schedule_client)
                }
                _ => return nobody_does_it(),
            };
            let reply =
                held(slot, || client(bus)).and_then(|part| part.call(&id, &asked, ACT_WAIT));
            taken(reply, slot, (bus, lists_of(who), &id))
        }
        Ask::Note(note) => {
            let asked = json!(note);
            let reply = held(clients.memory, || memory_client(bus))
                .and_then(|client| client.call(&note.id, &asked, ACT_WAIT));
            taken(reply, clients.memory, (bus, &["memory"], &note.id))
        }
        Ask::Feel { id, feel } => {
            let reply = held(clients.expression, || expression_client(bus))
                .and_then(|client| client.call(&id, &json!(feel), ACT_WAIT));
            taken(reply, clients.expression, (bus, &["expression"], &id))
        }
        Ask::Task {
            id,
            line,
            stop,
            sign_in,
            answer,
            line_us,
            person,
        } => {
            let asked = tasks::TaskAsk {
                id,
                cause: line,
                line_us,
                person,
            };
            let tasks = clients
                .tasks
                .get_or_insert_with(|| tasks::Work::new(bus.clone()));
            let brought = match (sign_in, answer) {
                (Some(sign_in), _) => Some(tasks.sign_in(&asked, sign_in)),
                (None, Some(to)) => Some(tasks.answer(&asked, &to)),
                (None, None) => None,
            };
            if let Some(told) = brought {
                return match told {
                    Ok(told) => Replied {
                        result: Some(told),
                        ends: Some(Went::Did),
                        ..Replied::taken()
                    },
                    Err(why) => Replied {
                        ends: Some(Went::Dropped),
                        ..Replied::refused(&why)
                    },
                };
            }
            if let Some(which) = stop {
                return stopped(tasks.stop(&asked, which));
            }
            // Neither: no such ask is made ([`turns`]).
            Replied::refused("bad_request")
        }
        // The light is sent at once, and an act is played here.
        Ask::Light { .. } | Ask::Pose { .. } | Ask::Act(_) => Replied::refused("not_here"),
    }
}

/// How a stop of work went, as `pai-tasks` said it: the asker is told in its own words, and the
/// ask ends here, since `pai-tasks` tells only the work's end.
fn stopped(said: Result<Value, tasks::NotStopped>) -> Replied {
    match said {
        Ok(result) => Replied {
            result: Some(result),
            ends: Some(Went::Did),
            ..Replied::taken()
        },
        Err(not) => Replied {
            // Sent, and not known to have stopped anything yet.
            ends: Some(if not.sent {
                Went::Failed
            } else {
                Went::Dropped
            }),
            result: not.going.map(|going| json!({"going": going})),
            ..Replied::refused(&not.why)
        },
    }
}

/// A talk as `mind/moment` takes it. The work its step had for the agent (`args.task`) goes as the
/// talk's own `task` (contract 0.109): the talker offers it, and starts nothing without a yes.
fn talk_of(
    id: &str,
    what: &str,
    answers: Option<&str>,
    mut args: serde_json::Map<String, Value>,
) -> Value {
    let work = args.remove(pai_msgs::MindTalk::TASK);
    let mut talk = json!({"id": id, "what": what, "answers": answers});
    if !args.is_empty() {
        talk["args"] = Value::Object(args);
    }
    if let Some(work) = work {
        talk["task"] = work;
    }
    talk
}

/// The ids a talker's answer says it took.
fn taken_of(reply: &Value) -> Vec<String> {
    reply["taken"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// What became of the ask `id` when its call failed with `error`, by the list of the part that was asked.
/// Held: it is taken, though its yes didn't come. Over already: taken too, and that is its end. On no
/// list: nobody has it, so it ends here, unless its part has told an end since. Where a part keeps no
/// list, one that only didn't answer may have it.
fn unanswered(bus: &Bus, parts: &[&str], id: &str, error: &io::Error) -> Replied {
    use io::ErrorKind::{NotConnected, PermissionDenied, WouldBlock};
    let failed = Replied::failed(error);
    match act_ends::find(bus, parts, id) {
        Where::Held => Replied::taken(),
        Where::Ended(end) => Replied {
            known: Some(end),
            ..Replied::taken()
        },
        Where::Unreadable => Replied {
            look_again: true,
            ..Replied::taken()
        },
        Where::Nobody => failed.ended(Went::Dropped),
        Where::NoList if matches!(error.kind(), NotConnected | PermissionDenied | WouldBlock) => {
            failed.ended(Went::Dropped)
        }
        Where::NoList => failed,
    }
}

/// The parts an ask of `who` may be with, by the names of their lists.
fn lists_of(who: pai_msgs::Actor) -> &'static [&'static str] {
    use pai_msgs::Actor;
    match who {
        // Its volume is the sound card's.
        Actor::Voice => &["voice", "speak", "sound"],
        Actor::Body => &["body"],
        Actor::Light => &["light"],
        // The settings, which are done here.
        Actor::Actions => &["act"],
        Actor::Schedule => &["schedule"],
        Actor::Skills => &["skills"],
        Actor::Tasks => &["tasks"],
        Actor::Apps => &[],
    }
}

/// The client in `slot`, made by `make` when there is none.
fn held(
    slot: &mut Option<Client>,
    make: impl FnOnce() -> io::Result<Client>,
) -> io::Result<&mut Client> {
    if slot.is_none() {
        *slot = Some(make()?);
    }
    Ok(slot.as_mut().expect("made above"))
}

/// `mind/moment` is private: on a lamp only pai-mind's answer is taken, as
/// the kernel names it (it runs as `pai`).
fn mind_client(bus: &Bus) -> io::Result<Client> {
    const MIND: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "pai")];
    pai_ipc::private_call::client(bus, MIND_MOMENT_SERVICE, MIND_MOMENT_TYPE, BUS_NAME, MIND)
}

/// `skills/run` is private: on a lamp only pai-skills' answer is taken.
fn skills_client(bus: &Bus) -> io::Result<Client> {
    const SKILLS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-skills.service", "pai")];
    pai_ipc::private_call::client(bus, SKILLS_RUN_SERVICE, SKILLS_RUN_TYPE, BUS_NAME, SKILLS)
}

/// `memory/note` is private: on a lamp only pai-memory's answer is taken.
fn memory_client(bus: &Bus) -> io::Result<Client> {
    const MEMORY: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-memory.service", "pai-memory")];
    pai_ipc::private_call::client(
        bus,
        memory_note::SERVICE,
        memory_note::TYPE,
        BUS_NAME,
        MEMORY,
    )
}

/// `volume/call` is private: on a lamp only `pai-sound`'s answer (the old voice's where it still runs) is taken.
fn volume_client(bus: &Bus) -> io::Result<Client> {
    use pai_ipc::volume_call::{SERVER, TYPE, VOLUME_CALL};
    pai_ipc::private_call::client(bus, VOLUME_CALL, TYPE, BUS_NAME, SERVER)
}

/// What a setting's end is told as: `set_setting.usage_reports`.
fn named_setting(args: &serde_json::Map<String, Value>) -> String {
    let name = args.get("name").and_then(Value::as_str);
    pai_msgs::RobotOutcome::act(pai_msgs::SET_SETTING, name)
        .unwrap_or_else(|| pai_msgs::SET_SETTING.to_owned())
}

const EXPRESSION: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-expression.service", "pai")];

/// `expression/feel` is private: on a lamp only pai-expression's answer is taken.
fn expression_client(bus: &Bus) -> io::Result<Client> {
    pai_ipc::private_call::client(
        bus,
        pai_msgs::FeelAsk::SERVICE,
        pai_msgs::FeelAsk::STEM,
        BUS_NAME,
        EXPRESSION,
    )
}

/// `light/call` is private: on a lamp only pai-light's answer is taken.
fn light_client(bus: &Bus) -> io::Result<Client> {
    const LIGHT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-light.service", "pai")];
    pai_ipc::private_call::client(bus, LIGHT_CALL_SERVICE, LIGHT_CALL_TYPE, BUS_NAME, LIGHT)
}

const SCHEDULE: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-schedule.service", "pai")];

/// `schedule/call` is private: on a lamp only pai-schedule's answer is taken.
fn schedule_client(bus: &Bus) -> io::Result<Client> {
    pai_ipc::private_call::client(
        bus,
        SCHEDULE_CALL_SERVICE,
        SCHEDULE_CALL_TYPE,
        BUS_NAME,
        SCHEDULE,
    )
}

/// Who said `line`, by memory's id, as `world/state`'s `happened` has it (contract 0.159). None
/// when nobody can tell: never a guess from who is in view.
fn said_by(line: &str, world: &Value) -> Option<String> {
    let entries = world["happened"]["entries"].as_array()?;
    let heard =
        (entries.iter().rev()).find(|entry| entry["ref"] == line && entry["heard"].is_object())?;
    let person = heard["heard"]["person"].as_str()?;
    pai_msgs::known::is_person_id(person).then(|| person.to_owned())
}

/// The eyes' passing id of the face that said the heard line `line`, as it was then, and from when to
/// when it did, by `world/state` (contract 0.351). None when nobody can tell. Never the id it has by now:
/// ids are joined by place, and whose face it is the eyes tell by the print they read as it spoke.
fn face_that_said(line: &str, world: &Value) -> Option<(String, [u64; 2])> {
    let entries = world["happened"]["entries"].as_array()?;
    let entry =
        (entries.iter().rev()).find(|entry| entry["ref"] == line && entry["heard"].is_object())?;
    let (heard, from_us) = (&entry["heard"], entry["since_us"].as_u64()?);
    let for_us = heard["sound"]["for_ms"].as_u64()?.saturating_mul(1_000);
    let to_us = from_us.saturating_add(for_us);
    Some((heard["face"].as_str()?.to_owned(), [from_us, to_us]))
}

/// The switch the voice and `pai-skills` read too (`docs/switches.md`).
const PRIVATE_ROOM: &str = "PAI_PRIVATE_ROOM";

/// Whether the lamp is a private room, where each line hears and changes every reminder.
fn private_room() -> bool {
    pai_env::var(PRIVATE_ROOM).as_deref() == Ok("on")
}

/// Who a reminder call is for, as `pai-schedule` takes it (its `tools::Caller`): a reminder is
/// kept as the one's who asked for it, and in a private room every line still sees it.
fn caller(by: &turns::AskedBy, private_room: bool) -> Value {
    json!({"asker": {"person": by.person, "owner": false}, "setter": by.person,
        "everyone": private_room})
}

/// What the mind made of a line. None for one that only says that the line's second reading was had (contract
/// 0.265): the call it tells of again may be older than the last one.
fn judged(message: &pai_bus::Message) -> Option<pai_msgs::CallVerdict> {
    let verdict: pai_msgs::CallVerdict = message.parse().ok()?;
    verdict.again.is_none().then_some(verdict)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate lets the lamp say all.
    fn all() -> GateMaySay {
        GateMaySay::of(pai_msgs::MaySay::All)
    }
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    };

    /// A part's answer comes back to the asker of `act/ask` as it came: taken with its note and its
    /// result, or refused with its code, and the part's own words.
    #[test]
    fn a_parts_answer_is_the_askers() {
        let root = std::env::temp_dir().join(format!("act-answers-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let of = |reply| taken(reply, &mut None, (&bus, &["body"], "m1"));
        let answer = |reply: Value| answered(of(Ok(reply)));
        let given = answer(json!({"accepted": true, "next": "Say it has begun."}));
        assert_eq!(given.check(), Ok(()));
        assert_eq!(
            (given.turn.as_str(), given.next.as_deref()),
            ("given", Some("Say it has begun."))
        );
        let set = answer(json!({"ok": true, "result": {"result": "The volume is 40."}}));
        assert_eq!(set.check(), Ok(()));
        assert_eq!(set.result, Some(json!({"result": "The volume is 40."})));
        let busy = answer(json!({"accepted": false, "why": "no_skill"}));
        assert_eq!(busy.check(), Ok(()));
        assert_eq!(busy.why.as_deref(), Some("no_skill"));
        let failed = answer(json!({"ok": false, "error": "this lamp has no volume control"}));
        assert_eq!(failed.check(), Ok(()));
        assert_eq!(
            (failed.why.as_deref(), failed.result),
            (
                Some("refused"),
                Some(json!({"error": "this lamp has no volume control"}))
            )
        );
        // A part's words where its code belongs aren't handed on as one.
        let words = answer(json!({"accepted": false, "why": "The arm is folded."}));
        assert_eq!(words.check(), Ok(()));
        assert_eq!(words.why.as_deref(), Some("refused"));
        assert!(refused("The arm is folded.").check().is_err());
        // A call that failed says how by a code too, never by the bus's own words.
        let failed = |error: io::Error| answered(of(Err(error)));
        for (error, why) in [
            (io::ErrorKind::TimedOut.into(), "no_answer"),
            (io::ErrorKind::NotConnected.into(), "not_there"),
            (
                io::Error::new(io::ErrorKind::PermissionDenied, "not allowed"),
                "not_allowed",
            ),
            (io::Error::other("bad_request"), "bad_request"),
            (io::Error::other("the body said no"), "refused"),
        ] {
            let lost = failed(error);
            assert_eq!(lost.check(), Ok(()));
            assert_eq!(
                (lost.turn.as_str(), lost.why.as_deref()),
                ("refused", Some(why))
            );
        }
        // With a list of what the body has: held, its yes was lost alone. Off it, nobody has the ask.
        let timed_out = || Err(io::ErrorKind::TimedOut.into());
        let unknown = of(timed_out());
        assert_eq!((unknown.accepted, unknown.ends), (false, None));
        let (holds, _) = act_ends::Holds::on(&bus, "body").unwrap();
        for held in [true, false] {
            if held {
                let soon = std::time::Instant::now() + Duration::from_secs(9);
                assert!(holds.takes(has("m1", pai_msgs::Actor::Body), soon));
            } else {
                holds.over("m1").unwrap();
            }
            for gone in [io::ErrorKind::TimedOut, io::ErrorKind::NotConnected] {
                let replied = of(Err(gone.into()));
                let ends = (!held).then_some(Went::Dropped);
                assert_eq!((replied.accepted, replied.ends), (held, ends), "{gone:?}");
            }
        }
        // Over already: taken, and how it ended is on the list.
        drop(holds);
        let mut body = act_ends::ActEnds::on(&bus, "body").unwrap();
        let did = Ended {
            ask: "m1".to_owned(),
            cause: None,
            who: pai_msgs::Actor::Body,
            what: "move.nod".to_owned(),
        };
        let did = did.outcome(Went::Did, "", 5);
        body.tell(5, &did).unwrap();
        let replied = of(timed_out());
        let known = replied.known.and_then(|end| end.end());
        assert_eq!((replied.accepted, known), (true, Some(did)));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn has(id: &str, who: pai_msgs::Actor) -> pai_msgs::ActHeldAsk {
        pai_msgs::ActHeldAsk {
            id: id.to_owned(),
            cause: None,
            who,
            what: "nod".to_owned(),
            at_us: 1,
        }
    }

    /// Nobody answers a light asked for on its topic. One that nobody took by the time its claim is
    /// over ends here, and one that `pai-light` has ends there.
    #[test]
    fn a_light_nobody_took_ends() {
        let root = std::env::temp_dir().join(format!("act-light-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut heard = act_ends::subscribe(&bus, "mind").unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let (holds, _) = act_ends::Holds::on(&bus, "light").unwrap();
        let soon = std::time::Instant::now() + Duration::from_secs(9);
        assert!(holds.takes(has("lit", pai_msgs::Actor::Light), soon));
        // The volume is asked in the voice's name and set by the sound card's program.
        let (sound, _) = act_ends::Holds::on(&bus, "sound").unwrap();
        assert!(sound.takes(has("louder", pai_msgs::Actor::Voice), soon));
        let louder = Ended {
            ask: "louder".to_owned(),
            cause: None,
            who: pai_msgs::Actor::Voice,
            what: "volume_set".to_owned(),
        };
        let light = |id: &str| Ended {
            ask: id.to_owned(),
            cause: None,
            who: pai_msgs::Actor::Light,
            what: "light".to_owned(),
        };
        let later = pai_ipc::monotonic_us() + 60_000_000;
        act.unread = vec![
            (light("lit"), 1),
            (louder, 1),
            (light("lost"), 1),
            (light("new"), later),
        ];
        act.read(6);
        act.read(7);
        let mut ends = Vec::new();
        while let Ok(Some(message)) = heard.recv(Duration::ZERO) {
            let end = message.parse::<ActProgress>().unwrap().end().unwrap();
            ends.push((end.ask, end.outcome, end.why));
        }
        let lost = ("lost".to_owned(), Went::Dropped, Some(NO_ANSWER.to_owned()));
        assert_eq!(ends, [lost]);
        assert_eq!(act.unread.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_queued_name_cannot_call_the_fallback_voice_for_another_line() {
        use pai_msgs::NameHeard;
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut names = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        // The name was 900 ms old when sent, and waited another second on the bus.
        // The fallback voice must not answer the next line on its account.
        let read = pai_ipc::monotonic_us();
        let sent = read - 1_000_000;
        names
            .publish_json(sent, &json!({"hearing":sent,"score":1.0,"ago_ms":900}))
            .unwrap();
        act.poll(read);
        assert_eq!(act.named, sent);
        let later =
            json!({"line":"h-earlier","final":true,"called":{"open":false},"start_us":read});
        act.alone
            .heard(&serde_json::from_value(later).unwrap(), read);
        assert!(!act.alone.waits(read));
    }

    /// Who calls a lamp with no mind is told so by the voice, once; so is who called one whose mind went in
    /// the middle of its answer, and words of harm get the line with a place to turn. With a mind there, or
    /// `pai-voice`, which tells it itself, nothing is said here.
    #[test]
    fn who_calls_a_lamp_with_no_mind_is_told() {
        use pai_msgs::{HearingLine, MindDecision, NameHeard, VoiceCare, VoiceNow, trouble};
        let root = std::path::PathBuf::from(format!("/tmp/pact-alone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut voice = pai_bus::action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "voice",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let out = |topic, declared: &pai_bus::Declaration, by| {
            bus.publisher_declared(topic, declared, by).unwrap()
        };
        let mut names = out(NameHeard::TOPIC, &NameHeard::declaration(), "name");
        let mut lines = out(HearingLine::TOPIC, &HearingLine::declaration(), "hear");
        let mut new = out(VoiceNow::TOPIC, &VoiceNow::declaration(), "speak");
        // A stop's hold is waited out.
        let now = pai_ipc::monotonic_us();
        act.alone.named(now);
        let line =
            json!({"line": "h-0", "final": true, "called": {"open": false}, "start_us": now});
        act.alone.heard(&serde_json::from_value(line).unwrap(), now);
        act.speak_alone(&turns::Gate::default(), now);
        assert!(act.turns.now().voice.now.is_none());
        assert!(act.alone.waits(now));
        act.alone.over("h-0");
        let mut said = |id: &str, called: bool, more: Value| -> Option<Value> {
            let now = pai_ipc::monotonic_us();
            // Something like its name, and then, if it is `called`, surely: told again as it gets
            // surer, and that is one call, for this line and not for the next as well.
            let told = [(0.6, true), (0.95, true), (0.99, true), (0.99, false)];
            for (score, rising) in &told[..if called { 4 } else { 1 }] {
                let heard =
                    json!({"hearing": now, "score": score, "ago_ms": 900, "rising": rising});
                names.publish_json(now, &heard).unwrap();
            }
            act.poll(now);
            let mut line = json!({"line": id, "final": true, "called": {"open": false},
                "start_us": now, "words": "what time is it"});
            let more = more.as_object().unwrap().clone();
            line.as_object_mut().unwrap().extend(more);
            lines.publish_json(now, &line).unwrap();
            // Longer than its answer takes, so that nothing is taken for never.
            for _ in 0..60 {
                let now = pai_ipc::monotonic_us();
                (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
                act.poll(now);
                if let Some(goal) = voice.recv_goal(Duration::from_millis(5)).unwrap() {
                    let body = goal.body.clone();
                    let id = voice.accept(goal).unwrap();
                    let spoken = json!({"outcome": "spoken"});
                    voice
                        .finish(&id, pai_bus::action::Outcome::Succeeded, &spoken)
                        .unwrap();
                    act.turns.outcome(
                        body["talk"].as_str().unwrap(),
                        &Went::Did,
                        &act.gate(now),
                        now,
                    );
                    return Some(body);
                }
            }
            None
        };
        // `pai-speak` says whose line it answers, and is no old voice.
        let now = json!({"at_us": pai_ipc::monotonic_us()});
        new.publish_json(pai_ipc::monotonic_us(), &now).unwrap();
        let told = said("h-1", true, json!({})).expect("told");
        assert_eq!(told["text"], trouble::SLOW);
        assert_eq!(
            (&told["cause"], &told["ended"]),
            (&json!("h-1"), &json!("whole"))
        );
        assert_eq!(told["claim"]["priority"], json!("person"));
        assert_eq!(said("h-1", false, json!({})), None, "once");
        assert_eq!(said("h-2", false, json!({})), None, "to somebody else");
        let harm = said("h-3", false, json!({"harm": true, "care": true})).expect("told");
        assert_eq!(harm["text"], json!(pai_care::line_here("en")));
        // The old voice is there.
        let mut old = out(VoiceCare::TOPIC, &VoiceCare::declaration(), "voice");
        old.alive().unwrap();
        assert_eq!(said("h-4", true, json!({})), None);
        let _ = std::fs::remove_dir_all(&root);
        // A mind is there.
        std::fs::create_dir_all(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let declared = MindDecision::declaration();
        let mind = bus.publisher_declared(MindDecision::TOPIC, &declared, "mind");
        let _mind = mind.unwrap();
        let now = pai_ipc::monotonic_us();
        act.alone.named(now);
        let line =
            json!({"line": "h-5", "final": true, "called": {"open": false}, "start_us": now});
        act.alone.heard(&serde_json::from_value(line).unwrap(), now);
        assert!(act.alone.waits(now));
        act.speak_alone(&act.gate(now), now);
        assert!(act.turns.now().voice.now.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A timer that is due while the mind is gone (tests-9674 on #13006, `made-one-gone`): it is told in plain words,
    /// once, and the schedule lets it go. While a mind is there it is that one's to tell. The lamp sleeps, and speaks
    /// Vietnamese: it is told as what they set to sound then (Reviewers 4 and 5 on #13006).
    #[test]
    fn what_is_due_is_told_and_let_go_while_the_mind_is_gone() {
        use pai_msgs::{MindDecision, ScheduleDue};
        let root = std::env::temp_dir().join(format!("pact-rung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let (unit, from) = (
            "pai-act.service",
            &[pai_bus::Writer::new("pai-act.service", "root")],
        );
        let caller = || pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let mut voice = pai_bus::action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "voice",
            from,
            caller(),
        )
        .unwrap();
        let mut schedule = Server::bind_private_for_test(
            &bus,
            SCHEDULE_CALL_SERVICE,
            SCHEDULE_CALL_TYPE,
            "part",
            from,
            caller(),
        )
        .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut dues = bus
            .publisher_declared(ScheduleDue::TOPIC, &ScheduleDue::declaration(), "schedule")
            .unwrap();
        let declared = pai_msgs::SetupLanguage::declaration();
        let mut language = bus
            .publisher_declared(pai_msgs::SetupLanguage::TOPIC, &declared, "setup")
            .unwrap();
        let theirs = json!({"language": "vi"});
        language
            .publish_json(pai_ipc::monotonic_us(), &theirs)
            .unwrap();
        let store = "0123456789abcdef0123456789abcdef";
        let mut turn = |act: &mut Act| {
            let now = pai_ipc::monotonic_us();
            let due = json!({"stamp": {"clock_id": "boot", "at_us": now, "sequence": 1}, "store_id": store,
                "revision": 4, "enabled": true, "ready": true, "pending": 1, "waiting_for_clock": 0,
                "oldest": {"id": 7, "delivery": 1, "due_unix_ms": 1, "late": false,
                    "words": {"kind": "timer", "text": "rice"}}});
            dues.publish_json(now, &due).unwrap();
            // The thinking is another program, and goes on.
            act.world_seen = Some(json!({"signals": {"mind": {"at_us": now, "thinking": true}}}));
            act.world_at = Some((now, Vec::new()));
            let asleep = GateMaySay::of(pai_msgs::MaySay::Set);
            (act.may_say_at, act.hold_at) = (Some((now, asleep)), Some((now, Vec::new())));
            act.poll(now);
            now
        };
        turn(&mut act);
        assert!(act.turns.now().voice.now.is_none(), "none has come yet");
        let declared = MindDecision::declaration();
        let mind = bus.publisher_declared(MindDecision::TOPIC, &declared, "mind");
        turn(&mut act);
        assert!(act.turns.now().voice.now.is_none(), "a mind is there");
        drop(mind.unwrap());
        let mut said = Vec::new();
        for _ in 0..400 {
            let now = turn(&mut act);
            if let Some(goal) = voice.recv_goal(Duration::from_millis(5)).unwrap() {
                let body = goal.body.clone();
                voice.accept(goal).unwrap();
                // While it is being said it isn't asked for again.
                for _ in 0..5 {
                    turn(&mut act);
                }
                assert!(voice.recv_goal(Duration::ZERO).unwrap().is_none());
                let end = json!({"ask": body["talk"], "who": "voice", "what": "say", "outcome": "did",
                    "heard": 24, "at_us": now, "took_ms": 900});
                let gate = act.gate(now);
                act.ended_so(&serde_json::from_value(end).unwrap(), &gate, now);
                said.push(body);
            }
            let Some(call) = schedule.recv(Duration::from_millis(5)).unwrap() else {
                continue;
            };
            let [told] = &said[..] else {
                panic!("told once: {said:?}")
            };
            assert_eq!(told["text"], "Hẹn giờ của bạn đã xong rồi. rice");
            assert_eq!(told["rings"], true);
            assert_eq!(told["ended"], "whole");
            let ask = told["talk"].as_str().unwrap();
            assert!(ask.starts_with("due-01234567-7-1-"), "{ask}");
            assert_eq!(
                call.body,
                json!({"op": "ack", "id": 7, "delivery": 1,
                    "guard": {"store_id": store, "revision": 4, "request_id": ask}})
            );
            let _ = std::fs::remove_dir_all(&root);
            return;
        }
        panic!("the schedule wasn't told: {said:?}");
    }

    /// The talker asks on `act/ask` and is answered: here nothing says the gate is open, so the
    /// move is refused as `held`. A talk isn't asked here, nor anything out of its bounds.
    #[test]
    fn an_ask_is_answered_at_once() {
        let root = std::env::temp_dir().join(format!("act-ask-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-mind.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-mind.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&bus, ActAskReply::SERVICE, ActAskReply::STEM, "mind").unwrap();
            let bodies = [
                json!({"id": "c1", "at_us": 1, "cause": "l1", "from": "talk",
                    "action": {"kind": "body", "what": "nod"}}),
                json!({"id": "c2", "at_us": 1, "cause": "l1", "from": "talk",
                    "action": {"kind": "talk", "what": "say hi"}}),
                json!({"id": "c3"}),
            ];
            bodies.map(|body| {
                let id = body["id"].as_str().unwrap().to_owned();
                let reply = client.call(&id, &body, Duration::from_secs(5)).unwrap();
                serde_json::from_value::<ActAskReply>(reply).unwrap()
            })
        });
        while !asker.is_finished() {
            act.poll(pai_ipc::monotonic_us());
            thread::sleep(Duration::from_millis(2));
        }
        let replies = asker.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        for (reply, why) in replies.iter().zip(["held", "not_carried", "bad_request"]) {
            assert_eq!(reply.check(), Ok(()));
            assert_eq!(
                (reply.turn.as_str(), reply.why.as_deref()),
                ("refused", Some(why))
            );
        }
    }

    /// The work 7 of a person's line, on `bus` as `pai-tasks` says it.
    fn works_on(bus: &Bus) -> impl FnMut(&str) + use<> {
        let declared = TasksProgress::declaration();
        let mut out = (bus.publisher_declared(TasksProgress::TOPIC, &declared, "tasks")).unwrap();
        move |status: &str| {
            let now = pai_ipc::monotonic_us();
            let said = json!({"store_id": "a".repeat(32), "tasks": [
                {"id": 7, "status": status, "line_us": now, "cause": "line-1"}]});
            out.publish_json(now, &said).unwrap();
        }
    }

    /// A computer ends its own line: what was asked in it goes, whoever asked it, and nothing asked
    /// for it later gets a turn. What a person asked in theirs stays, and theirs isn't its to end.
    #[test]
    fn a_computer_ends_what_its_own_line_asked_and_nothing_else() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-line-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| ())).unwrap();
        let declared = pai_msgs::CallVerdict::declaration();
        let mut verdicts =
            (bus.publisher_declared(pai_msgs::CallVerdict::TOPIC, &declared, "mind")).unwrap();
        let now = pai_ipc::monotonic_us();
        let mut judged = |act: &mut Act, line: &str, why: &str| {
            let said = json!({"line": line, "called": {"open": true, "why": why},
                "waited_ms": 0, "at_us": now, "settled": true});
            verdicts.publish_json(now, &said).unwrap();
            act.read(now);
        };
        let asks = |act: &mut Act, id: &str, line: &str, from: &str| {
            (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
            let blue: ActRequest = serde_json::from_value(json!({"id": id, "at_us": now,
                "from": from, "asked_by": line, "action": {"kind": "light", "what": "blue"}}))
            .unwrap();
            let taken = act.weigh(&blue, &act.gate(now), now);
            let why = match &taken {
                turns::Taken::Passed(why) => *why,
                _ => "goes",
            };
            act.taken(&blue, taken, now);
            why
        };
        let ends = |act: &mut Act, id: &str, line: &str| {
            let end: ActRequest = serde_json::from_value(json!({"id": id, "at_us": now,
                "from": "computer", "asked_by": line, "action": {"kind": "withdraw",
                    "what": line, "args": {"source": "control:c_1"}}}))
            .unwrap();
            end.check().unwrap();
            act.withdraw(&end, now)
        };
        judged(&mut act, "theirs", "name");
        assert_eq!(asks(&mut act, "a1", "theirs", "talk"), "goes");
        assert_eq!(ends(&mut act, "w1", "theirs"), Err("not_theirs"));
        assert_eq!(act.lit.len(), 1);
        judged(&mut act, "its", "computer");
        assert_eq!(asks(&mut act, "a2", "its", "talk"), "goes");
        assert_eq!(act.lit[0].ask, "a2");
        assert_eq!(ends(&mut act, "w2", "its"), Ok(false));
        assert!(act.lit.is_empty(), "{:?}", act.lit);
        assert_eq!(asks(&mut act, "a3", "its", "talk"), "withdrawn");
        assert_eq!(asks(&mut act, "a4", "theirs", "talk"), "goes");
        // Ended before it is judged: nothing ends until it is known whose it is. A computer's then does,
        // with what was asked in it before; somebody's (words of harm are answered before any verdict)
        // goes on.
        let lit =
            |act: &Act| -> Vec<String> { act.lit.iter().map(|one| one.ask.clone()).collect() };
        assert_eq!(asks(&mut act, "a7", "next", "talk"), "goes");
        assert_eq!(ends(&mut act, "w3", "next"), Ok(false));
        assert_eq!(lit(&act), ["a7"]);
        judged(&mut act, "next", "computer");
        assert!(act.lit.is_empty(), "{:?}", act.lit);
        assert_eq!(asks(&mut act, "a8", "somebodys", "talk"), "goes");
        assert_eq!(ends(&mut act, "w4", "somebodys"), Ok(false));
        assert_eq!(lit(&act), ["a8"]);
        judged(&mut act, "somebodys", "name");
        assert_eq!(lit(&act), ["a8"]);
        assert_eq!(asks(&mut act, "a5", "next", "talk"), "withdrawn");
        assert_eq!(asks(&mut act, "a6", "somebodys", "talk"), "goes");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Work that `pai-tasks` says is done ends here: what it lit goes back, and nothing more of it goes.
    /// Nobody here started it, and nobody's door had to say its end.
    #[test]
    fn work_that_is_done_there_gives_its_light_back_here() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-done-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| ())).unwrap();
        let mut works = works_on(&bus);
        let now = pai_ipc::monotonic_us();
        let blue = |act: &mut Act, id: &str| {
            (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
            let blue: ActRequest = serde_json::from_value(json!({"id": id, "at_us": now,
                "from": "agent", "task": 7, "action": {"kind": "light", "what": "blue"}}))
            .unwrap();
            let taken = act.weigh(&blue, &act.gate(now), now);
            let why = match &taken {
                turns::Taken::Passed(why) => *why,
                _ => "goes",
            };
            act.taken(&blue, taken, now);
            why
        };
        assert_eq!(blue(&mut act, "c1"), "unknown_work");
        works("started");
        act.read(now);
        assert_eq!((blue(&mut act, "c2"), act.lit.len()), ("goes", 1));
        works("started");
        act.read(now);
        assert_eq!(act.lit.len(), 1);
        works("done");
        act.read(now);
        assert!(act.lit.is_empty(), "{:?}", act.lit);
        assert_eq!(blue(&mut act, "c3"), "stopped");
        // Somebody writes to its agent again: it goes on, and so does the lamp for it.
        works("started");
        act.read(now);
        assert_eq!((blue(&mut act, "c4"), act.lit.len()), ("goes", 1));
        // Its own door says it is over before pai-tasks does: so it stays until pai-tasks says so too.
        let over = ActRequest::work_over(7, now);
        act.end_work(&over, 7, now);
        works("started");
        act.read(now);
        assert_eq!(blue(&mut act, "c5"), "stopped");
        for status in ["done", "started"] {
            works(status);
            act.read(now);
        }
        assert_eq!(blue(&mut act, "c6"), "goes");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The agent's door asks for an agent alone. What a work lit goes back as the work ends, and it
    /// gets no turn after that.
    #[test]
    fn an_agents_door_asks_for_its_work_and_ends_it() {
        let root = std::path::PathBuf::from(format!("/tmp/act-agent-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-control.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-control.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        works_on(&bus)("started");
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&bus, ActAskReply::SERVICE, ActAskReply::STEM, "door").unwrap();
            let ask = |id: &str, from: &str, kind: &str, what: &str| {
                json!({"id": id, "at_us": pai_ipc::monotonic_us(), "from": from,
                    "task": (from == "agent").then_some(7),
                    "action": {"kind": kind, "what": what}})
            };
            let bodies = [
                ask("c1", "talk", "body", "nod"),
                ask("c2", "agent", "light", "blue"),
                ask("c3", "agent", "withdraw", "c9"),
                ask("c4", "agent", "withdraw", "7"),
                ask("c5", "agent", "light", "blue"),
            ];
            bodies.map(|body| {
                // Each in a turn of the loop of its own, so that the light is seen between two.
                thread::sleep(Duration::from_millis(20));
                let id = body["id"].as_str().unwrap().to_owned();
                let reply = client.call(&id, &body, Duration::from_secs(5)).unwrap();
                let reply = serde_json::from_value::<ActAskReply>(reply).unwrap();
                (reply.turn, reply.why)
            })
        });
        let mut shone = false;
        while !asker.is_finished() {
            let now = pai_ipc::monotonic_us();
            (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
            act.poll(now);
            shone |= !act.lit.is_empty();
            thread::sleep(Duration::from_millis(2));
        }
        let replies = asker.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let refused = |why: &str| ("refused".to_owned(), Some(why.to_owned()));
        let given = ("given".to_owned(), None);
        assert_eq!(
            replies,
            [
                refused("not_allowed"),
                given.clone(),
                refused("over"),
                given,
                refused("stopped"),
            ]
        );
        assert!(shone && act.lit.is_empty(), "{:?}", act.lit);
    }

    /// A skill's first acts may come before the word that names their work, though that was said first. They wait for it,
    /// their asker for its answer, and then go in the order they came. What is taken back or stopped meanwhile doesn't go.
    #[test]
    fn an_act_that_comes_before_the_word_of_its_work_waits_for_that_word() {
        let root = std::path::PathBuf::from(format!("/tmp/act-unsaid-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-control.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-control.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let ask = |id: &'static str, task: u64, kind: &str, what: &str, within: Duration| {
            let body = json!({"id": id, "at_us": pai_ipc::monotonic_us(), "from": "agent", "task": task,
                "action": {"kind": kind, "what": what}});
            let bus = bus.clone();
            thread::spawn(move || {
                let (service, stem) = (ActAskReply::SERVICE, ActAskReply::STEM);
                let mut client = Client::new_private(&bus, service, stem, id).unwrap();
                let reply = client.call(id, &body, within).ok()?;
                let reply = serde_json::from_value::<ActAskReply>(reply).unwrap();
                Some((reply.turn, reply.why))
            })
        };
        // One call taken, as in the middle of a turn of the loop.
        let take = |act: &mut Act| {
            let call = act.door.recv(Duration::from_secs(5)).unwrap().unwrap();
            let now = pai_ipc::monotonic_us();
            (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
            act.asked(call, &act.gate(now), now);
        };
        let lit = |act: &Act| {
            act.lit
                .iter()
                .map(|lit| lit.ask.clone())
                .collect::<Vec<_>>()
        };
        let given = Some(("given".to_owned(), None));
        let refused = |why: &str| Some(("refused".to_owned(), Some(why.to_owned())));
        let long = Duration::from_secs(5);
        let declared = TasksProgress::declaration();
        let mut out = (bus.publisher_declared(TasksProgress::TOPIC, &declared, "tasks")).unwrap();
        let mut says = |task: u64, line_us: u64| {
            let said = json!({"store_id": "a".repeat(32), "tasks": [
                {"id": task, "status": "started", "line_us": line_us, "cause": "line-1"}]});
            out.publish_json(pai_ipc::monotonic_us(), &said).unwrap();
        };
        let (topic, kind) = (pai_msgs::ActTurn::TOPIC, pai_msgs::ActTurn::TYPE);
        let mut turns = bus.subscribe_typed(topic, "test", kind).unwrap();

        let blue = ask("c1", 7, "light", "blue", long);
        take(&mut act);
        let gone = ask("c2", 7, "light", "green", long);
        take(&mut act);
        assert_eq!((lit(&act).len(), act.unsaid.len()), (0, 2));
        // Its own asker takes one back.
        let back = ask("c3", 7, "withdraw", "c2", long);
        take(&mut act);
        assert_eq!(back.join().unwrap(), given);
        assert_eq!(gone.join().unwrap(), refused("withdrawn"));
        // The word comes, and the next ask in the same turn: the light is the newer one's.
        says(7, 1);
        let red = ask("c4", 7, "light", "red", long);
        take(&mut act);
        assert_eq!(lit(&act), ["c4"]);
        act.poll(pai_ipc::monotonic_us());
        assert_eq!((lit(&act), act.unsaid.len()), (vec!["c4".to_owned()], 0));
        assert_eq!(
            (blue.join().unwrap(), red.join().unwrap()),
            (given.clone(), given.clone())
        );

        // The word and the taking back in one turn, by the act's id or by its work's number: it never goes.
        for (id, back, task, what) in [("d1", "d2", 11, "d1"), ("d3", "d4", 12, "12")] {
            let gone = ask(id, task, "light", "green", long);
            take(&mut act);
            assert_eq!(act.unsaid.len(), 1);
            let back = ask(back, task, "withdraw", what, long);
            let call = act.door.recv(long).unwrap().unwrap();
            says(task, 1);
            // The turn that finds both.
            act.knocked = Some(call);
            act.poll(pai_ipc::monotonic_us());
            assert_eq!(gone.join().unwrap(), refused("withdrawn"));
            assert_eq!(back.join().unwrap(), given);
            assert!(!lit(&act).contains(&id.to_owned()));
        }
        let mut told = Vec::new();
        while let Some(turn) = turns.recv(Duration::ZERO).unwrap() {
            let turn: pai_msgs::ActTurn = turn.parse().unwrap();
            if turn.kind == ActionKind::Light && turn.turn == "given" {
                told.push(turn.id);
            }
        }
        assert_eq!(told, ["c1", "c4"]);

        // Work that a word said since doesn't name: there is none.
        let nobodys = ask("c5", 8, "light", "blue", long);
        take(&mut act);
        assert_eq!(act.unsaid.len(), 1);
        says(7, 1);
        act.poll(pai_ipc::monotonic_us());
        assert_eq!(nobodys.join().unwrap(), refused("unknown_work"));
        // A stop said meanwhile is weighed by when the work was asked for, once that is known.
        let stopped = ask("c6", 9, "light", "blue", long);
        take(&mut act);
        let now = pai_ipc::monotonic_us();
        act.turns.stop(now, now);
        says(9, now - 1);
        act.poll(pai_ipc::monotonic_us());
        assert_eq!(stopped.join().unwrap(), refused("stopped"));
        // Nobody says it: no longer than its asker waits.
        let late = ask("c7", 10, "light", "blue", Duration::from_millis(200));
        take(&mut act);
        assert_eq!(late.join().unwrap(), None);
        thread::sleep(Duration::from_millis(50));
        act.poll(pai_ipc::monotonic_us());
        assert!(act.unsaid.is_empty() && !lit(&act).contains(&"c7".to_owned()));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An agent's light with a time is its work's own at `pai-light`, and is taken back there: by its
    /// id, and with the work.
    #[test]
    fn an_agents_light_for_a_while_is_taken_back_where_it_is_held() {
        let root = std::path::PathBuf::from(format!("/tmp/act-unlight-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut light = Server::bind_private_for_test(
            &bus,
            LIGHT_CALL_SERVICE,
            LIGHT_CALL_TYPE,
            "part",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| ())).unwrap();
        let now = pai_ipc::monotonic_us();
        works_on(&bus)("started");
        act.read(now);
        (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
        let gate = act.gate(now);
        let agents = |id: &str, kind: &str, what: &str, args: Value| -> ActRequest {
            serde_json::from_value(json!({"id": id, "at_us": now, "from": "agent", "task": 7,
                "action": {"kind": kind, "what": what, "args": args}}))
            .unwrap()
        };
        let mut heard = || {
            let call = light.recv(Duration::from_secs(5)).unwrap().unwrap();
            let body = call.body.clone();
            light.reply(call, Ok(json!({"ok": true}))).unwrap();
            assert_eq!(body["claim"]["source"], "agent:7");
            body
        };
        let blue = agents("c1", "call", "light", json!({"to": "blue", "seconds": 60}));
        let taken = act.weigh(&blue, &gate, now);
        act.taken(&blue, taken, now);
        let body = heard();
        assert_eq!((&body["op"], &body["id"]), (&json!("call"), &json!("c1")));
        assert_eq!(body["said_us"], Value::Null, "a stop ends it");
        let back = agents("c2", "withdraw", "c1", json!({}));
        assert_eq!(act.withdraw(&back, now), Ok(true));
        let body = heard();
        assert_eq!(
            (&body["op"], &body["of"]),
            (&json!("withdraw"), &json!("c1"))
        );
        let over = agents("c3", "withdraw", "7", json!({}));
        assert_eq!(act.withdraw(&over, now), Ok(false));
        let body = heard();
        assert_eq!(
            (&body["op"], &body["of"]),
            (&json!("withdraw"), &Value::Null)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The wait between two turns ends as the talker asks, and as the part it waits for answers.
    /// The asker's reply comes in far less than the waits it would sit through.
    #[test]
    fn an_ask_waits_for_no_turn_of_the_loop() {
        let root = std::path::PathBuf::from(format!("/tmp/act-wait-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let caller = |unit: &str| pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-mind.service", "root")],
            caller("pai-mind.service"),
        )
        .unwrap();
        let mut body = Server::bind_for_test(
            &bus,
            "body/move",
            "pai_msgs/BodyMove",
            "body",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            caller("pai-act.service"),
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let moves = thread::spawn(move || {
            let asked = body.recv(Duration::from_secs(20)).unwrap().unwrap();
            body.reply(asked, Ok(json!({"accepted": true}))).unwrap();
        });
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&bus, ActAskReply::SERVICE, ActAskReply::STEM, "mind").unwrap();
            let asked = json!({"id": "c1", "at_us": 1, "cause": "l1", "asked_by": "l1",
                "from": "talk", "action": {"kind": "body", "what": "look_up"}});
            client.call("c1", &asked, Duration::from_secs(20)).unwrap()
        });
        let (from, waits) = (std::time::Instant::now(), Duration::from_secs(8));
        let mut asked = false;
        // Until the asker's reply has gone: nobody waits any more.
        while !(asked && act.asking.is_empty()) && from.elapsed() < waits {
            act.wait(waits);
            let now = pai_ipc::monotonic_us();
            act.may_say_at = Some((now, all()));
            act.hold_at = Some((now, Vec::new()));
            act.poll(now);
            asked |= !act.asking.is_empty();
        }
        let reply = asker.join().unwrap();
        let _ = moves.join();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(reply["turn"], "given", "{reply}");
        assert!(from.elapsed() < waits / 2, "{:?}", from.elapsed());
    }

    /// The names `pai-act` takes from the developer kit, pinned: one added to the table of who does
    /// what fails here until somebody decides it is right for a laptop's program too. Every word
    /// of the files that name the calls is tried, so no new table goes past it.
    #[test]
    fn the_developer_kits_calls_are_pinned() {
        let named = [
            include_str!("../../msgs/src/brain_v3.rs"),
            include_str!("../../msgs/src/action_done.rs"),
        ];
        let part_of_a_name = |c: char| c.is_ascii_lowercase() || c == '_';
        let taken: std::collections::BTreeSet<&str> = named
            .iter()
            .flat_map(|source| source.split(move |c| !part_of_a_name(c)))
            .filter(|what| {
                let action = json!({"kind": "call", "what": what, "args": {"to": "on"}});
                let asked = json!({"id": "k1", "at_us": 1, "cause": "k1", "asked_by": "k1",
                    "from": "app", "action": action});
                serde_json::from_value(asked).is_ok_and(|request| the_kit_may(&request))
            })
            .collect();
        let pinned = std::collections::BTreeSet::from([
            "volume_down",
            "volume_mute",
            "volume_muted",
            "volume_step",
            "volume_to",
            "volume_unmute",
            "volume_up",
            "cancel_reminder",
            "change_timer",
            "skip_reminder",
            "move_reminder",
            "repeat_reminder",
            "set_reminder",
            "set_timer",
            "snooze_reminder",
            // A program's own guarded request of `schedule/call`, whole.
            "schedule_change",
            // The bridge's own `light {to}`, for the seven light functions a program calls.
            "light",
        ]);
        assert_eq!(taken, pinned);
    }

    /// A developer's program has its own words said and takes them back, and nothing beside them; no
    /// other unit asks as one.
    #[test]
    fn a_programs_own_words_are_all_it_has_said() {
        let asked = |change: &dyn Fn(&mut Value)| {
            let mut ask = json!({"id": "k1", "at_us": 1, "from": "program",
                "action": {"kind": "talk", "what": "say",
                    "args": {"source": "program:x", "start_before_us": 9}},
                "piece": {"talk": "k1", "n": 1, "text": "Hi.", "ended": "whole"}});
            change(&mut ask);
            let request: ActRequest = serde_json::from_value(ask).unwrap();
            request.check().is_ok()
                && ActAskReply::may_ask(Some(KIT), request.from)
                && its_asker_may(Some(KIT), &request)
        };
        assert!(asked(&|_| ()));
        assert!(asked(&|ask| {
            ask["action"]["kind"] = json!("withdraw");
            ask["piece"] = Value::Null;
        }));
        let changes: [&dyn Fn(&mut Value); 9] = [
            &|ask| ask["action"]["args"]["priority"] = json!("safety"),
            &|ask| ask["action"]["args"]["file"] = json!("/tmp/x.wav"),
            &|ask| ask["action"]["args"]["source"] = json!("skill:smoke"),
            &|ask| ask["action"]["args"]["source"] = json!("part:reset"),
            &|ask| ask["action"]["kind"] = json!("act"),
            &|ask| ask["piece"] = Value::Null,
            &|ask| ask["piece"]["ended"] = Value::Null,
            &|ask| ask["asked_by"] = json!("line-1"),
            &|ask| ask["action"]["answers"] = json!("line-1"),
        ];
        for (n, change) in changes.iter().enumerate() {
            assert!(!asked(change), "change {n}");
        }
        for other in [
            "pai-control.service",
            "pai-skills.service",
            "pai-setup.service",
        ] {
            let program = pai_msgs::ActFrom::Program;
            assert!(!ActAskReply::may_ask(Some(other), program), "{other}");
        }
    }

    /// A program's whole line for the schedule comes from the bridge alone; the app and a paired
    /// computer have the timers' own names.
    #[test]
    fn a_programs_line_for_the_schedule_is_the_bridges_alone() {
        let ask = |unit: &str, what: &str| {
            let request = serde_json::from_value(json!({"id": "k1", "at_us": 1, "cause": "k1",
                "asked_by": "k1", "from": "app", "action": {"kind": "call", "what": what}}))
            .unwrap();
            its_asker_may(Some(unit), &request)
        };
        assert!(ask(KIT, "schedule_change"));
        for other in [
            "pai-cloud.service",
            "pai-control.service",
            "pai-voice.service",
        ] {
            assert!(!ask(other, "schedule_change"), "{other}");
            assert!(ask(other, "set_timer"), "{other}");
        }
    }

    /// The developer kit's bridge asks the volume's and the timers' changes and `light {to}` as an app's
    /// own and nothing else: a talk, a skill, a move, another call, a light with more than `to`, or either
    /// as the talker's or a computer's is refused. Its program asks moves and lights in its own name.
    #[test]
    fn the_developer_kit_asks_the_volume_the_timers_and_the_light_and_nothing_else() {
        let root = std::path::PathBuf::from(format!("/tmp/act-kit-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new(KIT, "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some(KIT.into()),
            },
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let whole = json!({"on": true, "colour": "blue", "level": 3});
        let asks = [
            ("talk", json!({"kind": "talk", "what": "say hello"})),
            ("app", json!({"kind": "talk", "what": "say hello"})),
            ("app", json!({"kind": "skill", "what": "dance"})),
            ("app", json!({"kind": "body", "what": "nod"})),
            ("app", json!({"kind": "call", "what": "light_on"})),
            ("app", json!({"kind": "call", "what": "list_reminders"})),
            ("app", json!({"kind": "call", "what": "volume_level"})),
            ("app", json!({"kind": "call", "what": "light"})),
            (
                "app",
                json!({"kind": "call", "what": "light", "args": {"to": "blue", "for_s": 60}}),
            ),
            (
                "app",
                json!({"kind": "call", "what": "light", "args": {"light": whole, "seconds": 60}}),
            ),
            (
                "talk",
                json!({"kind": "call", "what": "light", "args": {"to": "blue"}}),
            ),
            // As if a person had asked in a line the lamp heard.
            ("app:line", json!({"kind": "call", "what": "volume_up"})),
            ("talk", json!({"kind": "call", "what": "volume_up"})),
            ("talk", json!({"kind": "call", "what": "set_timer"})),
            ("computer", json!({"kind": "call", "what": "volume_up"})),
            ("computer", json!({"kind": "call", "what": "set_timer"})),
            ("computer", json!({"kind": "talk", "what": "say hello"})),
            ("computer", json!({"kind": "skill", "what": "dance"})),
            // A move in a person's name, which a program never has.
            ("computer:line", json!({"kind": "body", "what": "nod"})),
            ("computer", json!({"kind": "body", "what": "nod"})),
            ("app", json!({"kind": "call", "what": "set_timer"})),
            ("app", json!({"kind": "call", "what": "volume_up"})),
            (
                "app",
                json!({"kind": "call", "what": "light", "args": {"to": "blue"}}),
            ),
            (
                "app",
                json!({"kind": "call", "what": "light", "args": {"light": whole}}),
            ),
        ];
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&bus, ActAskReply::SERVICE, ActAskReply::STEM, "bridge")
                    .unwrap();
            asks.iter()
                .enumerate()
                .map(|(number, (from, action))| {
                    let id = format!("k{number}");
                    let (from, line) = from.split_once(':').unwrap_or((from, &id));
                    let mut asked = json!({"id": id, "at_us": 1, "cause": id, "asked_by": line,
                        "from": from, "action": action});
                    if from == "computer" {
                        asked["action"]["args"] = json!({"source": "my-program"});
                        if line == id {
                            asked["asked_by"] = Value::Null;
                        }
                    }
                    client.call(&id, &asked, Duration::from_secs(20)).unwrap()
                })
                .collect::<Vec<_>>()
        });
        let started = std::time::Instant::now();
        while !asker.is_finished() && started.elapsed() < Duration::from_secs(60) {
            act.wait(Duration::from_millis(100));
            let now = pai_ipc::monotonic_us();
            act.may_say_at = Some((now, all()));
            act.hold_at = Some((now, Vec::new()));
            act.poll(now);
        }
        let replies = asker.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let (others, parts) = replies.split_at(replies.len() - 5);
        for reply in others {
            assert_eq!(reply["why"], "not_allowed", "{reply}");
        }
        // Neither part serves here: each ask got as far as its part, not the guard.
        for reply in parts {
            assert_ne!(reply["why"], "not_allowed", "{reply}");
        }
    }

    /// A mind that goes in the middle of its answer leaves the voice waiting for the rest: the talk is ended,
    /// and then the person is told that the answer was lost.
    #[test]
    fn an_answer_whose_mind_went_is_ended_at_the_voice_and_told() {
        use pai_bus::action;
        use pai_msgs::RobotOutcome;
        use std::time::Instant;
        let root = std::path::PathBuf::from(format!("/tmp/act-went-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let caller = |unit: &str| pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-mind.service", "root")],
            caller("pai-mind.service"),
        )
        .unwrap();
        let mut voice = action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "voice",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            caller("pai-act.service"),
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let mut ends = act_ends::ActEnds::on(&bus, "voice").unwrap();
        let declared = pai_msgs::MindDecision::declaration();
        let topic = pai_msgs::MindDecision::TOPIC;
        let mut mind = Some(bus.publisher_declared(topic, &declared, "mind").unwrap());
        let now = pai_ipc::monotonic_us();
        let line = json!({"line": "l1", "final": true, "called": {"open": true}, "start_us": now});
        act.alone.named(now);
        act.alone.heard(&serde_json::from_value(line).unwrap(), now);
        let ask_bus = bus.clone();
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&ask_bus, ActAskReply::SERVICE, ActAskReply::STEM, "mind")
                    .unwrap();
            let half = json!({"id": "p1", "at_us": now, "from": "talk",
                "piece": {"talk": "t1", "n": 1, "text": "It is three and"},
                "action": {"kind": "talk", "what": "answer", "answers": "l1",
                    "args": {"start_before_us": now + 20_000_000}}});
            client.call("p1", &half, Duration::from_secs(15)).unwrap();
        });
        let (mut said, mut ended) = (Vec::new(), None);
        let from = Instant::now();
        while said.len() < 2 {
            assert!(
                from.elapsed() < Duration::from_secs(20),
                "{said:?} {ended:?}"
            );
            let now = pai_ipc::monotonic_us();
            (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
            act.poll(now);
            if let Some(mind) = &mut mind {
                mind.alive().unwrap();
            }
            if let Some(goal) = voice.recv_goal(Duration::from_millis(5)).unwrap() {
                said.push(goal.body["text"].as_str().unwrap().to_owned());
                voice.accept(goal).unwrap();
                // Nothing is ended while the mind is there, and it is now gone.
                assert!(
                    voice
                        .recv_cancel(Duration::from_millis(200))
                        .unwrap()
                        .is_none()
                );
                mind = None;
            }
            if let Some(cancel) = voice.recv_cancel(Duration::ZERO).unwrap() {
                let cut = json!({"outcome": "cut"});
                voice
                    .finish(&cancel.goal_id, action::Outcome::Cancelled, &cut)
                    .unwrap();
                ended = Some(cancel.goal_id);
                let end = json!({"ask": "p1", "who": "voice", "what": "t1", "outcome": "cut",
                    "why": "cancelled", "took_ms": 900, "heard": 11, "at_us": pai_ipc::monotonic_us()});
                let end: RobotOutcome = serde_json::from_value(end).unwrap();
                ends.tell(pai_ipc::monotonic_us(), &end).unwrap();
            }
        }
        assert!(ended.is_some());
        assert_eq!(said, ["It is three and", pai_msgs::TURN_LOST]);
        asker.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Words of harm as one mind goes and the next is there within a second. The bus lists the one that went for up
    /// to 3 s more, so nobody ever sees the lamp without a mind. However they fall, somebody answers, and once.
    #[test]
    fn a_line_between_two_minds_is_answered_once() {
        use pai_bus::action;
        use pai_msgs::{HearingLine, MindDecision, RobotOutcome};
        use std::time::Instant;
        /// What the mind says to the line, and which mind: as it asks, in ms after the line.
        struct Says(&'static str, u64, bool);
        let place = pai_care::line_here("en");
        let (own, half) = ("I'm here with you.", "I'm here, and");
        // What it is; when the first mind goes, and the next one shows itself; who answers; what is heard.
        // The line comes at 300 ms.
        type Case<'a> = (&'a str, u64, u64, Option<Says>, Vec<&'a str>);
        let cases: Vec<Case> = vec![
            ("between the two", 100, 1_000, None, vec![&place]),
            (
                "the first had it and never answered",
                600,
                900,
                None,
                vec![&place],
            ),
            (
                "the first answered it",
                1_200,
                1_500,
                Some(Says(own, 100, true)),
                vec![own],
            ),
            (
                "the first was in its answer",
                700,
                1_000,
                Some(Says(half, 100, false)),
                vec![half, &place],
            ),
            (
                "the next had it too, and is late",
                100,
                600,
                Some(Says(own, 700, true)),
                vec![&place],
            ),
            (
                "the next answers as it shows itself",
                100,
                250,
                Some(Says(own, 100, true)),
                vec![own],
            ),
            (
                "the first stays, and is slow",
                9_000,
                9_000,
                Some(Says(own, 1_500, true)),
                vec![own],
            ),
        ];
        for (n, (what, goes, comes, says, heard)) in cases.into_iter().enumerate() {
            let root = std::path::PathBuf::from(format!("/tmp/act-two-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let caller = |unit: &str| pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some(unit.into()),
            };
            let door = Server::bind_private_for_test(
                &bus,
                ActAskReply::SERVICE,
                ActAskReply::STEM,
                BUS_NAME,
                &[pai_bus::Writer::new("pai-mind.service", "root")],
                caller("pai-mind.service"),
            )
            .unwrap();
            let mut voice = action::Server::bind_private_for_test(
                &bus,
                pai_msgs::SAY_ACTION,
                pai_msgs::SAY_TYPE,
                "voice",
                &[pai_bus::Writer::new("pai-act.service", "root")],
                caller("pai-act.service"),
            )
            .unwrap();
            let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
            let mut ends = pai_ipc::act_ends::ActEnds::on(&bus, "voice").unwrap();
            let mut lines = bus
                .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
                .unwrap();
            let shows = || {
                let declared = MindDecision::declaration();
                let mind = bus.publisher_declared(MindDecision::TOPIC, &declared, "mind");
                mind.unwrap()
            };
            let (mut first, mut next) = (Some(shows()), None);
            let (mut line, mut asked, mut said) = (None, None, Vec::new());
            let from = Instant::now();
            while from.elapsed() < Duration::from_millis(3_500) {
                let at = from.elapsed().as_millis() as u64;
                // As a program that ends: nobody takes its name off the list.
                if at >= goes
                    && let Some(gone) = first.take()
                {
                    std::mem::forget(gone);
                }
                if at >= comes && next.is_none() {
                    next = Some(shows());
                }
                for mind in first.iter_mut().chain(&mut next) {
                    mind.alive().unwrap();
                }
                let now = pai_ipc::monotonic_us();
                if at >= 300 && line.is_none() {
                    let harm = json!({"line": "l1", "final": true, "called": {"open": false},
                        "harm": true, "care": true, "start_us": now, "words": "I want to die."});
                    lines.publish_json(now, &harm).unwrap();
                    line = Some(at);
                }
                if let Some(Says(words, after, whole)) = &says
                    && line.is_some_and(|line| at >= line + after)
                    && asked.is_none()
                {
                    let mut piece = json!({"talk": "t1", "n": 1, "text": words});
                    if *whole {
                        piece["ended"] = json!("whole");
                    }
                    let ask = json!({"id": "p1", "at_us": now, "from": "talk", "piece": piece,
                        "action": {"kind": "talk", "what": "answer", "answers": "l1",
                            "args": {"start_before_us": now + 20_000_000}}});
                    let bus = bus.clone();
                    asked = Some(thread::spawn(move || {
                        let (name, stem) = (ActAskReply::SERVICE, ActAskReply::STEM);
                        let mut client = Client::new_private(&bus, name, stem, "mind").unwrap();
                        client.call("p1", &ask, Duration::from_secs(5)).unwrap()
                    }));
                }
                (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
                act.poll(now);
                let mut ended = |of: &str, how: &str, heard: usize| {
                    let ask = if of == "t1" { "p1" } else { of };
                    let end = json!({"ask": ask, "who": "voice", "what": of, "outcome": how,
                        "took_ms": 1, "heard": heard, "at_us": pai_ipc::monotonic_us()});
                    let end: RobotOutcome = serde_json::from_value(end).unwrap();
                    ends.tell(pai_ipc::monotonic_us(), &end).unwrap();
                };
                if let Some(goal) = voice.recv_goal(Duration::from_millis(5)).unwrap() {
                    let text = goal.body["text"].as_str().unwrap().to_owned();
                    let talk = goal.body["talk"].as_str().unwrap().to_owned();
                    let whole = goal.body["ended"] == "whole";
                    let id = voice.accept(goal).unwrap();
                    if whole {
                        let spoken = json!({"outcome": "spoken"});
                        voice
                            .finish(&id, action::Outcome::Succeeded, &spoken)
                            .unwrap();
                        ended(&talk, "did", text.len());
                    }
                    said.push(text);
                }
                if let Some(cancel) = voice.recv_cancel(Duration::ZERO).unwrap() {
                    let cut = json!({"outcome": "cut"});
                    voice
                        .finish(&cancel.goal_id, action::Outcome::Cancelled, &cut)
                        .unwrap();
                    ended("t1", "cut", 5);
                }
            }
            if let Some(asked) = asked {
                eprintln!("{what}: the mind was told {}", asked.join().unwrap());
            }
            let _ = std::fs::remove_dir_all(&root);
            assert_eq!(said, heard, "{what}");
        }
    }

    /// What `pai-mind`'s `asks` come to, one after the other, against a voice of the test's own: each
    /// answer, and what the voice heard, a talk's stop too. `ran_out`: a talk's turn has run out before
    /// it is taken back (`w1`), as in the middle of a long story.
    fn at_a_voice(
        name: &str,
        asks: Vec<Value>,
        ran_out: bool,
    ) -> (Act, Vec<ActAskReply>, Vec<(String, Value)>) {
        use pai_bus::action;
        let root = std::path::PathBuf::from(format!("/tmp/act-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let caller = |unit: &str| pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-mind.service", "root")],
            caller("pai-mind.service"),
        )
        .unwrap();
        let mut voice = action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "voice",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            caller("pai-act.service"),
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let now = pai_ipc::monotonic_us();
        // The gate's word, as the bus would bring it.
        act.may_say_at = Some((now, all()));
        act.hold_at = Some((now, Vec::new()));
        let (done, over) = mpsc::channel::<()>();
        let speaks = thread::spawn(move || {
            let (mut heard, mut talk) = (Vec::new(), None);
            while over.try_recv() == Err(mpsc::TryRecvError::Empty) {
                if let Ok(Some(goal)) = voice.recv_goal(Duration::from_millis(2)) {
                    heard.push((goal.call_id.clone(), goal.body.clone()));
                    let id = voice.accept(goal).unwrap();
                    if talk.is_none() {
                        talk = Some(id);
                    } else {
                        let taken = json!({"outcome": "taken"});
                        let _ = voice.finish(&id, action::Outcome::Succeeded, &taken);
                    }
                }
                if let Ok(Some(cancel)) = voice.recv_cancel(Duration::ZERO) {
                    assert_eq!(Some(&cancel.goal_id), talk.as_ref());
                    heard.push(("stopped".to_owned(), Value::Null));
                    let cut = json!({"outcome": "cut"});
                    let _ = voice.finish(&cancel.goal_id, action::Outcome::Cancelled, &cut);
                }
            }
            heard
        });
        let ask_bus = bus.clone();
        let later_us = std::sync::Arc::new(AtomicU64::new(0));
        let later = std::sync::Arc::clone(&later_us);
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&ask_bus, ActAskReply::SERVICE, ActAskReply::STEM, "mind")
                    .unwrap();
            let answer = |body: Value| {
                let id = body["id"].as_str().unwrap().to_owned();
                if id == "w1" {
                    let by_us = if ran_out { 2 * turns::HOLDS_US } else { 0 };
                    later.store(by_us, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(50));
                }
                let reply = client.call(&id, &body, Duration::from_secs(5)).unwrap();
                serde_json::from_value::<ActAskReply>(reply).unwrap()
            };
            asks.into_iter().map(answer).collect::<Vec<_>>()
        });
        while !asker.is_finished() {
            let now = pai_ipc::monotonic_us() + later_us.load(Ordering::SeqCst);
            act.may_say_at = Some((now, all()));
            act.hold_at = Some((now, Vec::new()));
            act.poll(now);
            thread::sleep(Duration::from_millis(1));
        }
        let replies = asker.join().unwrap();
        let _ = done.send(());
        let heard = speaks.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        (act, replies, heard)
    }

    /// A talk said as it is written: its first piece is the whole talk's ask, with the line, the cause
    /// and a claim; each later one goes on as it came, and one asked again is the voice's to say once.
    /// Its asker stops it by that ask's id, and after its end nobody hears more of it.
    #[test]
    fn a_talk_goes_to_the_voice_as_it_is_written() {
        let now = pai_ipc::monotonic_us();
        let piece = |id: &str, piece: Value| {
            json!({"id": id, "at_us": now, "from": "talk", "piece": piece,
                "action": {"kind": "talk", "what": "answer", "answers": "l1",
                    "args": {"start_before_us": now + 9_000_000}}})
        };
        let asks = vec![
            piece("p0", json!({"talk": "t0", "n": 2, "text": "Too late."})),
            piece("p1", json!({"talk": "t1", "n": 1, "text": "Hello, "})),
            piece("p2", json!({"talk": "t1", "n": 2, "text": "it is ten."})),
            json!({"id": "w1", "at_us": now, "from": "talk",
                "action": {"kind": "withdraw", "what": "p1"}}),
        ];
        let (act, replies, heard) = at_a_voice("piece", asks, true);
        assert!(!act.turns.has("p1"), "its turn has run out");
        let said: Vec<_> = (replies.iter())
            .map(|reply| (reply.turn.as_str(), reply.why.as_deref()))
            .collect();
        let yes = ("given", None);
        assert_eq!(said, [("refused", Some("cut")), yes, yes, yes], "{heard:?}");
        let ids: Vec<_> = heard.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["p1", "p2", "stopped"]);
        // What is marked in it ends with that ask.
        assert_eq!(act.phrases.speech_of_ask("p1").as_deref(), Some("l1"));
        let first = &heard[0].1;
        assert_eq!(
            (&first["talk"], &first["text"], &first["answers_line"]),
            (&json!("t1"), &json!("Hello, "), &json!("l1"))
        );
        assert_eq!(first["cause"], json!("l1"));
        assert_eq!(first["claim"]["priority"], json!("person"));
        assert_eq!(first["start_before_us"], json!(now + 9_000_000));
        assert_eq!(
            heard[1].1,
            json!({"talk": "t1", "n": 2, "text": "it is ten."})
        );
    }

    /// A story is written in a few seconds and said for twenty. All its words are with the voice when a
    /// reminder comes to wait behind it, and it is still taken back, to make room for that one.
    #[test]
    fn a_story_with_all_its_words_is_taken_back_for_what_waits_behind_it() {
        let now = pai_ipc::monotonic_us();
        let asks = vec![
            json!({"id": "p1", "at_us": now, "from": "talk", "asked_by": "l1",
                "piece": {"talk": "t1", "n": 1, "text": "Once it rained. ", "ended": "whole"},
                "action": {"kind": "talk", "what": "answer", "answers": "l1",
                    "args": {"start_before_us": now + 9_000_000}}}),
            json!({"id": "p2", "at_us": now, "from": "talk", "asked_by": "p2",
                "piece": {"talk": "t2", "n": 1, "text": "Your tea is ready.", "ended": "whole"},
                "action": {"kind": "talk", "what": "answer",
                    "args": {"start_before_us": now + 9_000_000}}}),
            json!({"id": "w1", "at_us": now, "from": "talk",
                "action": {"kind": "withdraw", "what": "p1"}}),
        ];
        let (_, replies, heard) = at_a_voice("story", asks, false);
        let said: Vec<_> = (replies.iter())
            .map(|reply| (reply.turn.as_str(), reply.why.as_deref()))
            .collect();
        let yes = ("given", None);
        assert_eq!(said, [yes, ("waits", None), yes], "{heard:?}");
        let ids: Vec<_> = heard.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids[..2], ["p1", "stopped"]);
    }

    /// What the voice is asked when `unit` has something to say, as `from` and under the name `source`: words, or the
    /// recording `file`, with `more` of its args. Once the voice says it, it is taken back.
    fn at_the_voice(
        unit: &'static str,
        from: &'static str,
        source: &'static str,
        file: Option<&'static str>,
        more: Value,
    ) -> Value {
        use pai_bus::action;
        let root = std::path::PathBuf::from(format!("/tmp/act-line-{from}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let caller = |unit: &str| pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new(unit, "root")],
            caller(unit),
        )
        .unwrap();
        let mut voice = action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "speak",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            caller("pai-act.service"),
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let now = pai_ipc::monotonic_us();
        act.may_say_at = Some((now, all()));
        act.hold_at = Some((now, Vec::new()));
        act.world_at = Some((now, Vec::new()));
        act.world_seen = Some(json!({}));
        let speaks = thread::spawn(move || {
            let goal = voice.recv_goal(Duration::from_secs(9)).unwrap().unwrap();
            let heard = (goal.call_id.clone(), goal.body.clone());
            let says = voice.accept(goal).unwrap();
            let back = voice.recv_cancel(Duration::from_secs(9)).unwrap().unwrap();
            assert_eq!(back.goal_id, says);
            let cut = json!({"outcome": "cut"});
            (voice.finish(&says, action::Outcome::Cancelled, &cut)).unwrap();
            heard
        });
        let ask_bus = bus.clone();
        let asker = thread::spawn(move || {
            let mut body = json!({"id": "p1", "at_us": now, "from": from, "action": {"kind": "talk", "what": "say",
                "args": {"source": source, "start_before_us": now + 9_000_000}}});
            for (arg, value) in more.as_object().unwrap() {
                body["action"]["args"][arg] = value.clone();
            }
            match file {
                Some(file) => body["action"]["args"]["file"] = json!(file),
                None => {
                    body["piece"] =
                        json!({"talk": "p1", "n": 1, "text": "Time for tea.", "ended": "whole"});
                }
            }
            let mut client =
                Client::new_private(&ask_bus, ActAskReply::SERVICE, ActAskReply::STEM, "skills")
                    .unwrap();
            let back = json!({"id": "w1", "at_us": now, "from": from,
                "action": {"kind": "withdraw", "what": "p1", "args": {"source": source}}});
            [("p1", body), ("w1", back)]
                .map(|(id, ask)| client.call(id, &ask, Duration::from_secs(5)).unwrap())
        });
        while !asker.is_finished() {
            act.poll(pai_ipc::monotonic_us());
            thread::sleep(Duration::from_millis(1));
        }
        for answer in asker.join().unwrap() {
            assert_eq!(answer["turn"], json!("given"), "{from}: {answer}");
        }
        let (id, said) = speaks.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(id, "p1");
        assert_eq!(said["claim"]["priority"], json!("skill"));
        assert_eq!(said["talk"], Value::Null);
        assert_eq!(said["start_before_us"], json!(now + 9_000_000));
        let left_ms = said["expires_in_ms"].as_u64().unwrap();
        assert!((1..=9_000).contains(&left_ms), "{left_ms}");
        said
    }

    /// A skill's line, a computer's and a recording of set-up's reach the voice whole, each as its own, with when it may
    /// begin at the latest.
    #[test]
    fn whoever_has_a_line_to_say_has_it_said_whole_in_its_own_name() {
        let read = at_the_voice(
            "pai-skills.service",
            "skill",
            "skill:tea",
            None,
            json!({"private_read":true}),
        );
        assert_eq!(read["text"], "Time for tea.");
        assert_eq!(read["private_read"], true);
        let said = at_the_voice("pai-skills.service", "skill", "skill:tea", None, json!({}));
        assert_eq!(
            (&said["skill"], &said["text"], &said["exact"]),
            (&json!("tea"), &json!("Time for tea."), &json!(true))
        );
        let said = at_the_voice(
            "pai-control.service",
            "computer",
            "control:c_1",
            None,
            json!({}),
        );
        assert_eq!(
            (&said["skill"], &said["by"], &said["text"]),
            (&json!("control"), &json!("c_1"), &json!("Time for tea."))
        );
        let lost = "/opt/pai/speak/notices/wifi-lost.en-US.wav";
        let said = at_the_voice(
            "pai-setup-wifi@.service",
            "part",
            "part:wifi",
            Some(lost),
            json!({}),
        );
        assert_eq!(
            (&said["skill"], &said["file"], &said["text"]),
            (&json!("wifi"), &json!(lost), &Value::Null)
        );
        let hers = json!({"voice": "Sarah"});
        let said = at_the_voice("pai-cloud.service", "part", "part:app", None, hers);
        assert_eq!(
            (&said["skill"], &said["voice"], &said["exact"]),
            (&json!("app"), &json!("Sarah"), &json!(true))
        );
    }

    /// Each turn says itself on `policy/decisions` as the rc12 SDK reads it
    /// (blue's fields, the PM's 18:23): the whole `ImpulseDecision`, its
    /// `impulse` the request's id and its `why` a code, never words.
    #[test]
    fn each_turn_says_itself_as_an_impulse_decision_for_the_sdks_apps() {
        use pai_msgs::{ImpulseVerdict, Opening};
        let ask = |id: &str, kind: &str, what: &str| -> ActRequest {
            serde_json::from_value(
                json!({"id": id, "at_us": 1, "cause": "s1", "from": "thought",
                "action": {"kind": kind, "what": what}}),
            )
            .unwrap()
        };
        let talk = decision(
            &ask("s1-0", "talk", "tell him the time"),
            "given",
            None,
            Opening::ToMe,
        )
        .unwrap();
        talk.check().unwrap();
        assert_eq!(talk.verdict, ImpulseVerdict::Go);
        assert_eq!(talk.to, Some(pai_msgs::DecisionTo::Mind));
        assert_eq!(talk.deadline_ms, Some(10_000));
        let wire = serde_json::to_value(&talk).unwrap();
        assert_eq!(
            (
                &wire["about"],
                &wire["choice"],
                &wire["probability"],
                &wire["by"]
            ),
            (&json!("impulse"), &json!("go"), &json!(1.0), &json!("rule"))
        );
        assert_eq!(
            (&wire["took_ms"], &wire["shadow"]),
            (&json!(0), &json!(false))
        );
        assert_eq!(wire["answers"], json!({}));
        assert_eq!(
            (&wire["impulse"], &wire["opening"]),
            (&json!("s1-0"), &json!("to_me"))
        );
        assert!(!wire.to_string().contains("time"), "no words: {wire}");
        let nod = decision(&ask("s1-1", "body", "nod"), "given", None, Opening::Settled).unwrap();
        assert_eq!(
            (nod.to, nod.deadline_ms),
            (Some(pai_msgs::DecisionTo::Skill), Some(20_000))
        );
        for (turn, why, verdict, said) in [
            ("follows", None, ImpulseVerdict::Wait, "follows"),
            ("waits", None, ImpulseVerdict::Wait, "waits"),
            ("passed", Some("busy"), ImpulseVerdict::Dropped, "busy"),
            ("passed", Some("held"), ImpulseVerdict::Dropped, "held"),
        ] {
            let decided = decision(&ask("s2-0", "body", "nod"), turn, why, Opening::Busy).unwrap();
            decided.check().unwrap();
            assert_eq!(
                (decided.verdict, decided.why.as_str()),
                (verdict, said),
                "{turn}"
            );
            assert_eq!(
                (
                    decided.to,
                    decided.deadline_ms,
                    decided.decision.probability
                ),
                (None, None, 0.0)
            );
        }
        assert!(decision(&ask("s3-0", "body", "nod"), "renewed", None, Opening::Away).is_none());
    }

    /// A step's work for the agent reaches the talker as the talk's own `task`, beside the package.
    #[test]
    fn a_talk_takes_its_steps_work_to_the_talker() {
        let args = json!({"light": "warm", "task": "find a pancake recipe"});
        let Value::Object(args) = args else {
            unreachable!()
        };
        let talk = talk_of("s1-0", "tell him you can", Some("l-1"), args);
        assert_eq!(
            talk,
            json!({"id": "s1-0", "what": "tell him you can", "answers": "l-1",
                   "args": {"light": "warm"}, "task": "find a pancake recipe"})
        );
        let talk: pai_msgs::MindTalk = serde_json::from_value(talk).unwrap();
        talk.check().unwrap();
        let plain = talk_of("s1-0", "greet him", None, Default::default());
        assert_eq!(
            plain,
            json!({"id": "s1-0", "what": "greet him", "answers": null})
        );
    }

    #[test]
    fn a_second_reading_had_is_no_newer_call() {
        let root = std::env::temp_dir().join(format!("pai-act-had-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let topic = pai_msgs::CallVerdict::TOPIC;
        let mut verdicts = bus.subscribe(topic, "test").unwrap();
        let declared = pai_msgs::CallVerdict::declaration();
        let mut call = bus.publisher_declared(topic, &declared, "test").unwrap();
        let mut verdict = json!({"line": "l-1", "called": {"open": true, "why": "name"}, "score": 0.9,
            "waited_ms": 40, "at_us": 6, "settled": true});
        call.publish_json(1, &verdict).unwrap();
        verdict["again"] = json!("had");
        call.publish_json(2, &verdict).unwrap();
        let mut read = || {
            let message = verdicts.recv(Duration::from_secs(5)).unwrap().unwrap();
            judged(&message).map(|verdict| verdict.line)
        };
        assert_eq!((read(), read()), (Some("l-1".to_owned()), None));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A reminder call says who asked for it: the known person whose line it came from, as the world
    /// told it, and nobody when the line is nobody's known, isn't there, or was never said.
    #[test]
    fn a_reminder_call_says_who_said_its_line() {
        let ana = "p-0123456789abcdef";
        let world = json!({"people": [{"track": "f1", "person": "p-00000000000000aa"}],
            "happened": {"n": 4, "entries": [
                {"n": 1, "kind": "heard", "ref": "l1", "heard": {"words": "one", "person": ana}},
                {"n": 2, "kind": "judged", "ref": "l1", "judged": "yes"},
                {"n": 3, "kind": "heard", "ref": "l2", "heard": {"words": "two"}},
                {"n": 4, "kind": "heard", "ref": "l3", "heard": {"person": "Ana"}}]}});
        assert_eq!(said_by("l1", &world).as_deref(), Some(ana));
        for line in ["l2", "l3", "l4"] {
            assert_eq!(said_by(line, &world), None, "{line}");
        }
        assert_eq!(said_by("l1", &json!({})), None);
        // Whose face said it, by the id it had then.
        let world = json!({"people": [{"face": {"n": 1, "ids": ["f2", "f7"]}}, {"face": {"n": 2, "ids": ["f3"]}}],
            "happened": {"n": 2, "entries": [
                {"n": 1, "since_us": 5_000, "kind": "heard", "ref": "l1", "heard": {"words": "one", "face": "f2", "sound": {"for_ms": 2}}},
                {"n": 2, "since_us": 9_000, "kind": "heard", "ref": "l2", "heard": {"words": "two", "face": "f1", "sound": {"for_ms": 3}}},
                {"n": 3, "since_us": 9_000, "kind": "heard", "ref": "l3", "heard": {"words": "yes"}}]}});
        let face = |line| face_that_said(line, &world);
        assert_eq!(
            (face("l1"), face("l2")),
            (
                Some(("f2".into(), [5_000, 7_000])),
                Some(("f1".into(), [9_000, 12_000]))
            )
        );
        assert_eq!((face("l3"), face("l4")), (None, None));
        let by = turns::AskedBy {
            line: Some("l1".into()),
            person: Some(ana.into()),
            face: None,
        };
        assert_eq!(
            caller(&by, true),
            json!({"asker": {"person": ana, "owner": false}, "setter": ana, "everyone": true})
        );
        assert_eq!(
            caller(&turns::AskedBy::default(), false),
            json!({"asker": {"person": null, "owner": false}, "setter": null, "everyone": false})
        );
    }

    /// `voice/phrase` as the voice says it: a phrase as it begins, then the
    /// speech's end. One with neither says nothing.
    #[test]
    fn a_phrase_and_the_speechs_end_are_read_off_the_bus() {
        let asked = |id: &str, mark: &str| -> ActRequest {
            serde_json::from_value(json!({"id": id, "at_us": 1, "from": "talk",
                "action": {"kind": "light", "what": "warm"}, "when": {"of": "l-7", "mark": mark}}))
            .unwrap()
        };
        let mut waiting = phrases::Phrases::default();
        for (id, mark) in [("a1", "m1"), ("a2", "m2")] {
            assert_eq!(waiting.wait(&asked(id, mark), 0), None);
        }
        phrase(&mut waiting, &json!({"of": "l-7"}));
        phrase(&mut waiting, &json!({"mark": "m1", "at_us": 5}));
        assert!(waiting.poll(10).is_empty());
        phrase(
            &mut waiting,
            &json!({"of": "l-7", "mark": "m1", "at_us": 20}),
        );
        assert_eq!(waiting.poll(20), [phrases::Out::Goes(asked("a1", "m1"))]);
        phrase(&mut waiting, &json!({"of": "l-7", "ended": "cut"}));
        assert_eq!(
            waiting.poll(30),
            [phrases::Out::Passed(asked("a2", "m2"), "speech_over")]
        );
    }

    /// `act/now` is said at once on a change, again each second, and not in between.
    #[test]
    fn what_holds_the_lamp_is_said_on_a_change_and_each_second() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-nw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut now = bus
            .subscribe_typed(ActNow::TOPIC, "test", ActNow::TYPE)
            .unwrap();
        let mut heard = |act: &mut Act, at: u64| -> Option<ActNow> {
            act.say_now(at);
            now.recv(Duration::ZERO)
                .unwrap()
                .map(|message| message.parse().unwrap())
        };
        let second = ActNow::EVERY.as_micros() as u64;
        assert_eq!(heard(&mut act, 1), Some(ActNow::default()));
        assert_eq!(heard(&mut act, second), None);
        assert_eq!(heard(&mut act, second + 1), Some(ActNow::default()));
        let open = turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        let nod: ActRequest = serde_json::from_value(
            json!({"id": "9-0", "at_us": 5, "cause": "9", "from": "thought",
            "action": {"kind": "body", "what": "look_up"}}),
        )
        .unwrap();
        let taken = act.weigh(&nod, &open, second + 2);
        assert!(matches!(taken, turns::Taken::Given(_)), "{taken:?}");
        let said = heard(&mut act, second + 2).expect("said on the change");
        assert_eq!(said.head.now.map(|act| act.id).as_deref(), Some("9-0"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A mark taken back before its phrase ends once, `withdrawn`; taken back again it is `over`,
    /// and so is another asker's.
    #[test]
    fn an_act_taken_back_ends_once_as_withdrawn() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-wd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut heard = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let ask = |value: Value| -> ActRequest {
            let request: ActRequest = serde_json::from_value(value).unwrap();
            assert_eq!(request.check(), Ok(()));
            request
        };
        let laugh = ask(
            json!({"id": "m1", "at_us": 5, "cause": "line-1", "from": "talk",
            "action": {"kind": "body", "what": "laugh"}, "when": {"of": "line-1", "mark": "m"}}),
        );
        assert_eq!(act.phrases.wait(&laugh, 5), None);
        let back = |id: &str, from: &str| {
            ask(json!({"id": id, "at_us": 6, "from": from,
                "action": {"kind": "withdraw", "what": "m1"}}))
        };
        assert_eq!(act.withdraw(&back("w0", "thought"), 6), Err("over"));
        assert_eq!(act.withdraw(&back("w1", "talk"), 7), Ok(false));
        assert_eq!(act.withdraw(&back("w2", "talk"), 8), Err("over"));
        let end: pai_msgs::RobotOutcome = heard
            .recv(Duration::ZERO)
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(
            (end.ask.as_str(), end.outcome, end.why.as_deref()),
            ("m1", Went::Dropped, Some("withdrawn"))
        );
        assert!(heard.recv(Duration::ZERO).unwrap().is_none(), "once");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `pai-world` is gone as an act ends, whichever part's: the next one is told of it, once. One it had time to read is told to nobody.
    #[test]
    fn a_world_begun_anew_is_told_which_acts_ended_while_it_was_gone() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-ms-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut missed = bus.subscribe(Missed::TOPIC, "test").unwrap();
        let mut body =
            (bus.publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "body"))
                .unwrap();
        let declared = pai_msgs::WorldState::declaration();
        let begins = || {
            bus.publisher_declared("world/state", &declared, "lamp_world")
                .unwrap()
        };
        let looks = |act: &mut Act| {
            act.world_said();
            while let Ok(Some(message)) = act.outcomes.recv(Duration::from_millis(30)) {
                act.held_for_the_world(ActProgress::TOPIC, &message);
            }
        };
        let mut ends = |ask: &str| {
            let end = json!({"id": ask, "kind": "move", "what": "bob", "status": "done", "at_us": 1, "took_ms": 9});
            body.publish_json(pai_bus::monotonic_us(), &end).unwrap();
        };
        let mut told = || -> Vec<String> {
            let mut told = Vec::new();
            while let Ok(Some(message)) = missed.recv(Duration::from_millis(60)) {
                let one: Missed = message.parse().unwrap();
                assert!(one.check().is_ok() && one.topic == ActProgress::TOPIC);
                told.push(one.body["id"].as_str().unwrap().to_owned());
            }
            told
        };
        let state = json!({"happened": {"forgot_us": 5, "entries": []}});
        let says = |world: &mut pai_bus::Publisher| {
            world.publish_json(pai_bus::monotonic_us(), &state).unwrap();
        };
        let mut world = begins();
        says(&mut world);
        looks(&mut act);
        ends("read");
        looks(&mut act);
        for _ in 0..2 {
            says(&mut world);
            looks(&mut act);
        }
        drop(world);
        ends("missed");
        looks(&mut act);
        // This one is still on its way as the next world has said its first word.
        ends("late");
        let mut world = begins();
        says(&mut world);
        looks(&mut act);
        assert_eq!(told(), ["missed", "late"]);
        for _ in 0..3 {
            says(&mut world);
            looks(&mut act);
        }
        assert!(told().is_empty(), "once");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// On a scene's clock it is told by that one: the computer's runs ahead of it in a scene, and the bus gives nobody a message that is still to come.
    #[test]
    fn a_world_begun_anew_is_told_on_the_scenes_clock() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-sc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let scene_us = || pai_bus::monotonic_us() - 25_000_000;
        let bus = Bus::new(&root).unwrap();
        let bus = bus
            .clocks(|| 1_800_000_000_000, scene_us)
            .boot_id(Some("a-scene"));
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        assert!(act.stamp_on_scene_clock());
        let mut missed = bus.subscribe(Missed::TOPIC, "test").unwrap();
        let says = |topic: &str, declared, by: &str, body: Value| {
            let mut says = bus.publisher_declared(topic, &declared, by).unwrap();
            assert!(says.stamp_monotonic_clock());
            says.publish_json(scene_us(), &body).unwrap();
            says
        };
        let world = || {
            let state = json!({"happened": {"forgot_us": 5, "entries": []}});
            says(
                "world/state",
                pai_msgs::WorldState::declaration(),
                "lamp_world",
                state,
            )
        };
        let gone = world();
        act.poll(scene_us());
        drop(gone);
        let end = json!({"id": "s-1", "kind": "move", "what": "bob", "status": "done", "at_us": 1, "took_ms": 9});
        let _body = says(ActProgress::TOPIC, ActProgress::declaration(), "body", end);
        act.poll(scene_us());
        let from_us = scene_us();
        let _world = world();
        act.poll(scene_us());
        let told = missed
            .recv(Duration::from_millis(200))
            .unwrap()
            .expect("told");
        assert!(
            !told.expired && told.header.at_us >= from_us,
            "{:?}",
            told.header
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What the mind decided and a line's settled verdict come by here as well: a world begun anew
    /// is told of each. A verdict still open is said again by its own.
    #[test]
    fn a_world_begun_anew_is_told_what_was_decided_and_judged() {
        use pai_msgs::{CallVerdict, MindDecision};
        let root = std::path::PathBuf::from(format!("/tmp/pact-md-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut missed = bus.subscribe(Missed::TOPIC, "test").unwrap();
        let says = |topic: &str, declared, by: &str, body: Value| {
            let mut says = bus.publisher_declared(topic, &declared, by).unwrap();
            says.publish_json(pai_bus::monotonic_us(), &body).unwrap();
            says
        };
        let state = || json!({"happened": {"forgot_us": 5, "entries": []}});
        let world = || {
            says(
                "world/state",
                pai_msgs::WorldState::declaration(),
                "lamp_world",
                state(),
            )
        };
        let gone = world();
        act.poll(pai_ipc::monotonic_us());
        drop(gone);
        let decision = json!({"id": "d-1", "cause": "line", "cause_id": "l-1", "acts": [], "said": true,
            "says": ["a-1"], "withheld": "sign_in"});
        let verdict = |line: &str, settled: bool| {
            json!({"line": line, "called": {"open": true}, "settled": settled,
                "waited_ms": 40, "at_us": 6})
        };
        let judged = CallVerdict::declaration;
        let _all = [
            says(
                MindDecision::TOPIC,
                MindDecision::declaration(),
                "mind",
                decision,
            ),
            says(CallVerdict::TOPIC, judged(), "mind", verdict("l-0", false)),
        ];
        let _last = says(CallVerdict::TOPIC, judged(), "mind", verdict("l-1", true));
        act.poll(pai_ipc::monotonic_us());
        let _world = world();
        act.poll(pai_ipc::monotonic_us());
        let mut told = Vec::new();
        while let Ok(Some(message)) = missed.recv(Duration::from_millis(60)) {
            let one: Missed = message.parse().unwrap();
            assert!(one.check().is_ok(), "{one:?}");
            let of = one.body["id"].as_str().or(one.body["line"].as_str());
            told.push((one.topic.clone(), of.unwrap_or_default().to_owned()));
        }
        told.sort();
        let wanted = [(CallVerdict::TOPIC, "l-1"), (MindDecision::TOPIC, "d-1")];
        let mut wanted = wanted.map(|(topic, of)| (topic.to_owned(), of.to_owned()));
        wanted.sort();
        assert_eq!(told, wanted);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Who is there is the world's word alone. Somebody it only heard keeps the lamp up; with the world gone
    /// nobody knows, and nothing is asked until it is back and says that nobody is there.
    #[test]
    fn with_no_world_nobody_knows_who_is_there_and_nothing_is_asked() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-ey-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let world = |here: Value| {
            json!({"here": here, "people_in_view": 0, "signals": {"mind": {"at_us": 2,
                "thinking": false, "why": "gone", "since_us": 1}},
                "self": {"posture": {"stand": "standing", "share": 100}}})
        };
        let mut at = |second: u64, said: Option<Value>| {
            let now = second * 1_000_000;
            if let Some(said) = said {
                act.world_at = Some((now, Vec::new()));
                act.world_seen = Some(said);
            }
            act.may_say_at = Some((now, all()));
            act.hold_at = Some((now, Vec::new()));
            act.fold_alone(&act.gate(now), now);
            act.turns.now().head.now.is_some()
        };
        assert!(!at(1, None), "no world yet");
        let heard = json!({"someone": true, "since_us": 1, "heard_us": 1});
        assert!(!at(2, Some(world(heard))), "somebody it only heard");
        assert!(!at(60, None), "the world is gone");
        let empty = world(json!({"someone": false, "since_us": 1}));
        assert!(at(61, Some(empty)), "it is back, and nobody is there");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Whether nobody is there for "I'm updating now" is the world's own word. With the camera shut the world has no
    /// `here`, and counts nobody in view all the same: somebody may well stand beside the lamp, so it is said.
    #[test]
    fn a_line_for_whoever_is_there_goes_by_what_the_world_knows() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-hr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        act.may_say_at = Some((5, all()));
        act.hold_at = Some((5, Vec::new()));
        let update: ActRequest =
            serde_json::from_value(json!({"id": "u-1", "at_us": 5, "from": "part",
            "action": {"kind": "talk", "what": "say",
                "args": {"source": "part:update", "only_if_here": true}}}))
            .unwrap();
        let mut why = |world: Value| {
            act.world_at = Some((5, Vec::new()));
            act.world_seen = Some(world);
            turns::held(&update, &act.gate(5))
        };
        let world = |here: Value| json!({"here": here, "people_in_view": 0});
        assert_eq!(
            why(json!({"people_in_view": 0})),
            None,
            "the camera is shut"
        );
        let left = world(json!({"someone": false, "since_us": 1}));
        assert_eq!(why(left), Some("world_holds"));
        let heard = world(json!({"someone": true, "since_us": 1, "heard_us": 1}));
        assert_eq!(why(heard), None, "somebody it only heard");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Whether somebody is in need is the world's to say. While it says nothing, not yet or no more, it isn't
    /// known, and nothing nobody asked for goes on.
    #[test]
    fn with_no_word_of_the_worlds_somebody_may_be_in_need() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-in-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        assert!(act.gate(1).in_need, "no world yet");
        for (says, in_need) in [(json!({}), false), (json!({"in_need_us": 5}), true)] {
            act.world_at = Some((10, Vec::new()));
            act.world_seen = Some(json!({"signals": says}));
            assert_eq!(act.gate(10 + STALE_US).in_need, in_need);
            assert!(act.gate(11 + STALE_US).in_need, "the world is late");
        }
        for quiet in [true, false] {
            act.world_seen = Some(json!({"quiet_hours": quiet}));
            assert_eq!(act.gate(10).quiet_night, quiet);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A lamp left standing with nobody there, and a mind that is gone: `fold` is asked, once.
    /// Done, it is how the lamp stands, and the lamp's own.
    #[test]
    fn a_standing_lamp_is_asked_down_when_its_stream_is_gone() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-fo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let world = |someone: bool, why: Option<&str>| {
            json!({"here": {"someone": someone}, "people_in_view": 0,
                "signals": {"mind": {"at_us": 2, "thinking": why.is_none(), "why": why,
                    "since_us": 1}},
                "self": {"posture": {"stand": "standing", "share": 100}}})
        };
        let head = |act: &Act| act.turns.now().head.now;
        act.world_at = Some((5, Vec::new()));
        act.world_seen = Some(world(true, Some("gone")));
        act.fold_alone(&act.gate(5), 5);
        assert_eq!(head(&act), None, "someone is there");
        act.world_seen = Some(world(false, Some("gone")));
        act.fold_alone(&act.gate(6), 6);
        assert_eq!(head(&act), None, "the gate unheard holds it, as any move");
        act.may_say_at = Some((7, all()));
        act.hold_at = Some((7, Vec::new()));
        act.fold_alone(&act.gate(7), 7);
        let asked = head(&act).unwrap();
        assert_eq!(
            (asked.what.as_deref(), asked.asked_by),
            (Some("fold"), None)
        );
        assert_eq!(asked.cause.as_deref(), Some("nobody-can-choose-gone"));
        let end = |ask: &str, what: &str| -> pai_msgs::RobotOutcome {
            serde_json::from_value(json!({"ask": ask, "cause": "line-3", "who": "body",
                "what": what, "outcome": "did", "at_us": 9, "took_ms": 1}))
            .unwrap()
        };
        act.turns.stood(&end(&asked.id, "move.fold"), 9);
        act.turns.outcome(&asked.id, &Went::Did, &act.gate(9), 9);
        let now = act.turns.now();
        assert_eq!(now.check(), Ok(()));
        assert_eq!(now.posture.map(|posture| posture.since_us), Some(9));
        act.fold_alone(&act.gate(10), 10);
        assert_eq!(head(&act), None, "asked once for that stand");
        // Dropped by a stop, it isn't lost: once the gate's hold is over, it is asked again.
        act.hold_at = Some((11, vec!["all".into()]));
        act.fold_alone(&act.gate(11), 11);
        assert_eq!(head(&act), None, "held");
        act.hold_at = Some((12, Vec::new()));
        act.fold_alone(&act.gate(12), 12);
        let again = head(&act).unwrap();
        // The mind is back, and offline with the lamp still up: asked anew.
        act.turns
            .outcome(&again.id, &Went::Failed, &act.gate(13), 13);
        act.fold_alone(&act.gate(13), 13);
        assert_eq!(head(&act), None);
        act.world_seen = Some(world(false, None));
        act.fold_alone(&act.gate(14), 14);
        assert_eq!(head(&act), None);
        act.world_seen = Some(world(false, Some("offline")));
        act.fold_alone(&act.gate(15), 15);
        let cause = head(&act).unwrap().cause;
        assert_eq!(cause.as_deref(), Some("nobody-can-choose-offline"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// How the lamp stands is the world's word. While the world says nothing, who had it stand stays known, and a
    /// person's act and their stop go on as ever.
    #[test]
    fn how_it_stands_is_the_worlds_word_and_no_act_waits_for_it() {
        const S: u64 = 1_000_000;
        let root = std::path::PathBuf::from(format!("/tmp/pact-bw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut world = (bus.publisher_declared(
            pai_msgs::WorldState::TOPIC,
            &pai_msgs::WorldState::declaration(),
            pai_msgs::WorldState::SOURCE,
        ))
        .unwrap();
        let stood: pai_msgs::RobotOutcome = serde_json::from_value(json!({"ask": "d-1-a1",
            "cause": "line-3", "who": "body", "what": "move.stand", "outcome": "did", "at_us": 9,
            "took_ms": 1}))
        .unwrap();
        act.turns.stood(&stood, 10);
        let mut says = |act: &mut Act, at: u64, stand: &str, since_us: u64| {
            let said = json!({"self": {"posture":
                {"stand": stand, "share": 100, "since_us": since_us}}});
            world.publish_json(pai_bus::monotonic_us(), &said).unwrap();
            std::thread::sleep(Duration::from_millis(20));
            act.read(at * S);
            act.turns.now().posture.is_some()
        };
        assert!(says(&mut act, 1, "standing", 8));
        assert!(says(&mut act, 2, "folded", 9), "its word from before");
        // It is late, and then gone.
        act.read(60 * S);
        assert!(act.turns.now().posture.is_some());
        let now = 60 * S;
        act.may_say_at = Some((now, all()));
        act.hold_at = Some((now, Vec::new()));
        let fold: ActRequest = serde_json::from_value(json!({"id": "a-1", "at_us": now,
            "cause": "line-4", "asked_by": "line-4", "from": "talk",
            "action": {"kind": "body", "what": "fold"}}))
        .unwrap();
        let taken = act
            .turns
            .request(&fold, &act.gate(now), &|_| Some(true), now);
        assert!(matches!(taken, turns::Taken::Given(_)), "{taken:?}");
        act.taken(&fold, taken, now);
        assert_eq!(
            act.turns.now().head.now.map(|act| act.id),
            Some("a-1".into())
        );
        let stop = pai_msgs::GateStop {
            id: "stop-1".to_owned(),
            by: pai_msgs::StopBy::Said,
            at_us: now + 1,
            said_us: None,
        };
        act.stop(&stop, now + 1);
        assert_eq!(act.turns.now().head.now, None);
        assert!(!says(&mut act, 61, "folded", 20), "it is back");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A note goes to memory on `memory/note` as it was asked, and nothing else tells it.
    #[test]
    fn a_note_is_asked_of_memory() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-nm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut memory = Server::bind_private_for_test(
            &bus,
            memory_note::SERVICE,
            memory_note::TYPE,
            "memory",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let request: ActRequest = serde_json::from_value(json!({
            "id": "9-0", "at_us": 5, "cause": "9", "from": "thought",
            "action": {"kind": "note", "what": "likes tea", "args": {"about": "owner"}}
        }))
        .unwrap();
        let gate = act.gate(7);
        let taken = act.weigh(&request, &gate, 7);
        act.taken(&request, taken, 7);
        let call = memory
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("the note is asked of memory");
        assert_eq!(
            call.body,
            json!({"id": "9-0", "cause": "9", "what": "likes tea", "about": "owner"})
        );
        memory.reply(call, Ok(json!({"taken": true}))).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Expression is named as its unit runs, or a lamp would take no answer of its.
    #[test]
    fn the_user_named_for_pai_expression_is_its_units() {
        let unit = include_str!("../../../deploy/product/pai-expression.service");
        let user = unit.lines().find_map(|line| line.strip_prefix("User="));
        assert_eq!(Some(EXPRESSION[0].user), user);
    }

    /// The same of the program that speaks, or no phrase of its would be counted.
    #[test]
    fn the_program_that_speaks_is_named_as_its_unit_has_it() {
        let unit = include_str!("../../../deploy/product/pai-speak.service");
        let user = unit.lines().find_map(|line| line.strip_prefix("User="));
        let mut writers = VOICE_PHRASE_WRITERS.iter();
        let speaks = writers.find(|writer| writer.unit == "pai-speak.service");
        assert_eq!(speaks.map(|writer| writer.user), user);
        assert!(user.is_some());
    }

    /// A feeling is asked of `pai-expression` with the step it is felt by, on a lamp a person has just
    /// stopped too: it moves nothing itself.
    #[test]
    fn a_feeling_is_asked_of_expression_whatever_holds_the_lamp() {
        use pai_msgs::FeelAsk;
        let root = std::path::PathBuf::from(format!("/tmp/pact-fl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut expression = Server::bind_private_for_test(
            &bus,
            FeelAsk::SERVICE,
            FeelAsk::STEM,
            "expression",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        act.stop(
            &serde_json::from_value(json!({"id": "l-1", "by": "said", "said_us": 6, "at_us": 6}))
                .unwrap(),
            6,
        );
        let request: ActRequest = serde_json::from_value(json!({
            "id": "9-feel", "at_us": 5, "cause": "9", "from": "thought",
            "action": {"kind": "feel", "what": "happy", "args": {"strength": "big"}}
        }))
        .unwrap();
        request.check().unwrap();
        let gate = act.gate(7);
        let taken = act.weigh(&request, &gate, 7);
        act.taken(&request, taken, 7);
        let call = expression
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("the feeling is asked of expression");
        assert_eq!(
            call.body,
            json!({"from": "thought", "id": "9", "kind": "happy", "strength": "big"})
        );
        expression
            .reply(call, Ok(json!({"ok": true, "step": "9"})))
            .unwrap();
        // The same step's again is no second ask.
        let taken = act.weigh(&request, &gate, 8);
        assert!(matches!(taken, turns::Taken::Passed("seen")), "{taken:?}");
        let talk: ActRequest = serde_json::from_value(json!({
            "id": "l-2-feel", "at_us": 9, "cause": "l-2", "from": "talk",
            "action": {"kind": "feel", "what": "sad", "args": {}}
        }))
        .unwrap();
        talk.check().unwrap();
        let taken = act.weigh(&talk, &gate, 9);
        act.taken(&talk, taken, 9);
        let call = expression.recv(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(
            call.body,
            json!({"from": "talk", "id":"l-2", "kind":"sad", "strength":"small"})
        );
        expression
            .reply(call, Ok(json!({"ok":true, "step":"l-2"})))
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A pose is said to the body as it is asked, and is over with one end when its asker takes it
    /// back. With no body there it is told as not sent.
    #[test]
    fn a_pose_is_said_to_the_body_and_ends_when_taken_back() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-pos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut ends = pai_ipc::act_ends::ends(&bus, "ends").unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let gate = turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        let ask = |act: &mut Act, id: &str, now_us: u64| {
            let request: ActRequest = serde_json::from_value(json!({
                "id": id, "at_us": 5, "cause": "w", "from": "skill",
                "action": {"kind": "body", "what": "pose", "args": {"name": "reading"}}
            }))
            .unwrap();
            let taken = act.weigh(&request, &gate, now_us);
            act.taken(&request, taken, now_us);
            act.pose(now_us);
            request
        };
        let mut end = || -> pai_msgs::RobotOutcome {
            let told = ends.recv(Duration::from_secs(5)).unwrap();
            let end: pai_msgs::RobotOutcome = told.expect("an end").parse().unwrap();
            end.check().unwrap();
            assert_eq!(end.what, "pose.reading");
            end
        };
        ask(&mut act, "p-1", 7);
        let lost = end();
        assert_eq!(
            (lost.ask.as_str(), lost.outcome, lost.why.as_deref()),
            ("p-1", Went::Failed, Some("not_sent"))
        );
        // A publisher looks for readers once a second at most: another `pai-act` finds the body at once.
        drop(act);
        let mut body = bus
            .subscribe_typed(
                body_command::REQUESTS_TOPIC,
                body_command::REQUESTS_READER,
                body_command::REQUESTS_TYPE,
            )
            .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut back = ask(&mut act, "p-2", 8);
        let said = body.recv(Duration::from_secs(5)).unwrap().expect("said");
        assert_eq!(
            said.parse::<Value>().unwrap(),
            json!({"mood": "reading", "level": 0})
        );
        back.action.kind = pai_msgs::ActionKind::Withdraw;
        back.action.what = std::mem::replace(&mut back.id, "p-3".into());
        assert_eq!(act.withdraw(&back, 9), Ok(false));
        act.pose(9);
        let over = end();
        assert_eq!(
            (over.ask.as_str(), over.outcome, over.why.as_deref()),
            ("p-2", Went::Cut, Some("withdrawn"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A `stand` at a height: the height is kept for the body before the body is asked to stand, and
    /// the ask is the body's own, whose end is the body's to tell. One the body refuses leaves the
    /// height, and whose it is, as they were.
    #[test]
    fn a_height_is_kept_before_the_body_is_asked_to_stand() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-hgt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut body = Server::bind_for_test(
            &bus,
            "body/move",
            "pai_msgs/BodyMove",
            "body",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut ends = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let gate = turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        // A person's height is theirs: one of the lamp's own over it isn't asked of the body, and one
        // that names none is at it.
        for (n, from, line, share, kept, person, takes) in [
            (1, "skill", None, Some(60), 60, 100, true),
            (2, "thought", None, None, 100, 100, true),
            (3, "talk", Some("sit down"), Some(30), 30, 30, true),
            (4, "agent", Some("be a cat"), Some(20), 20, 30, true),
            (5, "agent", Some("be a cat"), Some(60), 20, 30, false),
            (6, "agent", Some("be a cat"), None, 30, 30, true),
            (7, "thought", None, Some(100), 30, 30, false),
            (8, "app", Some("stand up"), Some(100), 100, 100, true),
            (9, "talk", Some("sit down"), Some(30), 30, 30, false),
            (10, "thought", None, Some(100), 100, 100, true),
        ] {
            let mut request: ActRequest = serde_json::from_value(json!({
                "id": format!("w-{n}"), "at_us": 5, "cause": "w", "from": from, "asked_by": line,
                "action": {"kind": "body", "what": "stand"}
            }))
            .unwrap();
            if let Some(share) = share {
                let args = &mut request.action.args;
                args.insert(ActRequest::SHARE.into(), json!(share));
            }
            let taken = act.weigh(&request, &gate, 7);
            assert!(matches!(taken, turns::Taken::Given(_)), "{n}: {taken:?}");
            act.taken(&request, taken, 7);
            let own = !takes && from != "talk";
            if own {
                // Whoever asked hears why, though the body was never asked.
                let until = std::time::Instant::now() + Duration::from_secs(5);
                let end: pai_msgs::RobotOutcome = loop {
                    act.read(7);
                    if let Some(end) = ends.recv(Duration::from_millis(20)).unwrap() {
                        break end.parse().unwrap();
                    }
                    assert!(std::time::Instant::now() < until, "{n}: no end told");
                };
                assert_eq!(
                    (&*end.ask, &*end.what, end.outcome, end.why.as_deref()),
                    (
                        &*request.id,
                        "move.stand",
                        Went::Dropped,
                        Some(PERSON_ASKED_LOWER)
                    )
                );
                let height = height(&bus).unwrap();
                assert_eq!((height.share, height.persons()), (kept, person), "{n}");
                continue;
            }
            let call = body
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("the body is asked");
            assert_eq!(
                (&call.body["move"], &call.body["id"]),
                (&json!("stand"), &json!(format!("w-{n}")))
            );
            let height = bus.latest(pai_msgs::StandAsked::TOPIC).unwrap().unwrap();
            let height: pai_msgs::StandAsked = height.parse().unwrap();
            assert_eq!((height.share, height.person), (kept, Some(person)), "{n}");
            let reply = if takes {
                json!({"accepted": true})
            } else {
                json!({"accepted": false, "why": "playing"})
            };
            body.reply(call, Ok(reply)).unwrap();
            // Over, so that the next has the head.
            act.turns.outcome(&request.id, &Went::Did, &gate, 7);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A person has the lamp sit: no move of its own stands it up again, drawn or by name, and whoever asked hears why.
    /// Nor does a look at whoever speaks or seems to call: a settled call has the body stand up by itself. What a person asks
    /// for goes, and so does a `stand` its minds choose.
    #[test]
    fn a_lamp_a_person_had_sit_isnt_stood_up_by_a_move_of_its_own() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-sit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let ask = |from: &str, line: Option<&str>, what: &str, args: Value| -> ActRequest {
            let drawn = (what == "drawn")
                .then(|| json!({"step_ms": 200, "frames": [[0, 0, 0, 0, 0], [90, 0, 0, 0, 0], [0, 0, 0, 0, 0]]}));
            serde_json::from_value(
                json!({"id": "m", "at_us": 5, "cause": "w", "from": from, "asked_by": line,
                "action": {"kind": "body", "what": what, "args": args}, "drawn": drawn}),
            )
            .unwrap()
        };
        let down = |act: &mut Act, request: &ActRequest| match act.turns.ask(request, 7) {
            Some(turns::Ask::Move { down, .. }) => down,
            other => panic!("{other:?}"),
        };
        let own = [
            ask("thought", None, "drawn", json!({})),
            ask("talk", None, "drawn", json!({})),
            ask("expression", None, "drawn", json!({})),
            ask("thought", None, "look_left", json!({})),
            ask("agent", None, "drawn", json!({})),
            ask("attention", None, "look", json!({"why": "heard"})),
            ask("attention", None, "look", json!({"why": "called"})),
        ];
        let theirs = [
            ask("talk", Some("nod"), "drawn", json!({})),
            ask("skill", Some("dance"), "drawn", json!({})),
            ask("app", None, "drawn", json!({})),
            ask("computer", None, "drawn", json!({})),
            ask("thought", None, "stand", json!({})),
            ask("thought", None, "fold", json!({})),
        ];
        let fold = |cause: Value| -> pai_msgs::RobotOutcome {
            serde_json::from_value(
                json!({"ask": "f", "cause": cause, "who": "body", "what": "move.fold",
                "outcome": "did", "at_us": 6, "took_ms": 1}),
            )
            .unwrap()
        };
        // Down by itself, or by nobody known: as before.
        for sat in [None, Some(Value::Null)] {
            if let Some(cause) = sat {
                act.turns.stood(&fold(cause), 6);
            }
            assert!(
                own.iter()
                    .chain(&theirs)
                    .all(|asked| !down(&mut act, asked))
            );
        }
        act.turns.stood(&fold(json!("line-1")), 6);
        for asked in &own {
            assert!(down(&mut act, asked), "{asked:?}");
        }
        for asked in &theirs {
            assert!(!down(&mut act, asked), "{asked:?}");
        }
        // Up again, by whoever let it: its own moves go.
        act.turns.stands(pai_msgs::Stand::Standing, 9);
        assert!(own.iter().all(|asked| !down(&mut act, asked)));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A light a person asked for by name goes to `pai-light` on `light/call`, whole, and its answer
    /// back to the asker.
    #[test]
    fn a_light_by_name_is_asked_of_the_light() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-lc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let part = |service: &str, stem: &str| {
            Server::bind_private_for_test(
                &bus,
                service,
                stem,
                "part",
                &[pai_bus::Writer::new("pai-act.service", "root")],
                pai_bus::caller::Caller {
                    pid: 1,
                    uid: 0,
                    unit: Some("pai-act.service".into()),
                },
            )
            .unwrap()
        };
        let mut light = part(LIGHT_CALL_SERVICE, LIGHT_CALL_TYPE);
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let request: ActRequest = serde_json::from_value(json!({
            "id": "c-1", "at_us": 5, "cause": "l-1", "asked_by": "l-1", "from": "talk",
            "action": {"kind": "call", "what": "light", "args": {"to": "blue"}}
        }))
        .unwrap();
        act.turns.line_ended("l-1", 4);
        // An unheard gate holds everything, a person's too: here it is heard, and open.
        let gate = turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        let taken = act.weigh(&request, &gate, 7);
        act.taken(&request, taken, 7);
        let call = light
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("the light is asked");
        assert_eq!(
            (
                &call.body["name"],
                &call.body["args"],
                &call.body["id"],
                &call.body["cause"]
            ),
            (
                &json!("light"),
                &json!({"to": "blue"}),
                &json!("c-1"),
                &json!("l-1")
            )
        );
        // When they asked: a stop leaves the light that is theirs.
        assert_eq!(call.body["said_us"], 4);
        light.reply(call, Ok(json!({"ok": true}))).unwrap();
        // One in a line whose end nobody knows, as a written one's, is theirs too.
        let written = ActRequest {
            id: "c-2".into(),
            at_us: 6,
            asked_by: Some("l-2".into()),
            ..request
        };
        let taken = act.weigh(&written, &gate, 8);
        act.taken(&written, taken, 8);
        let call = light
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("the light is asked");
        assert_eq!(call.body["said_us"], 6);
        light.reply(call, Ok(json!({"ok": true}))).unwrap();
        // A skill's, in a run a person asked for, is the skill's: a stop ends it. One for while nobody is there
        // says so to the light, which gives it back as somebody comes.
        let mut skills = ActRequest {
            id: "c-3".into(),
            at_us: 8,
            from: pai_msgs::ActFrom::Skill,
            ..written
        };
        skills.action.args = serde_json::from_value(json!({
            "to": "off", "until": "someone", "source": "skill:light-out",
        }))
        .unwrap();
        skills.check().unwrap();
        let taken = act.weigh(&skills, &gate, 9);
        act.taken(&skills, taken, 9);
        let call = light
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("the light is asked");
        assert_eq!(call.body["said_us"], Value::Null);
        assert_eq!(call.body["args"], json!({"to": "off", "until": "someone"}));
        light.reply(call, Ok(json!({"ok": true}))).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A name no part has is refused at once, with a code and words for a person: nobody is asked.
    #[test]
    fn a_name_nobody_has_is_refused() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-nb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let (answers, said) = mpsc::channel();
        Parts::new(&bus, &answers).send(turns::Ask::Call {
            source: None,
            id: "c-1".into(),
            cause: None,
            name: "light_show".into(),
            args: serde_json::Map::new(),
            caller: None,
            by: Default::default(),
            priority: Priority::Person,
            said_us: None,
        });
        let answer = said.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!answer.replied.accepted);
        assert_eq!(answer.replied.why, "unknown_function");
        assert_eq!(
            answer.replied.result,
            Some(json!({"error": "I can't do that."}))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One passed over ends as the light's own act, as `pai-light` would tell it.
    #[test]
    fn a_light_by_name_passed_over_ends_as_the_lights() {
        let ended = |what: &str, args: Value| {
            let request: ActRequest = serde_json::from_value(json!({
                "id": "c-1", "at_us": 5, "cause": "l-1", "from": "talk",
                "action": {"kind": "call", "what": what, "args": args}
            }))
            .unwrap();
            let ended = Ended::of(&request).unwrap();
            (ended.who, ended.what)
        };
        assert_eq!(
            ended("light", json!({"to": "off"})),
            (pai_msgs::Actor::Light, "light.off".to_owned())
        );
        assert_eq!(
            ended("volume_up", json!({})),
            (pai_msgs::Actor::Voice, "volume_up".to_owned())
        );
    }

    /// Seam 3 (contract 0.115): an ask passed over ends with one end on `act/progress` under its id, so
    /// the mind that asked is told; the same id again, already asked, gets no second end.
    #[test]
    fn an_ask_passed_over_ends_with_one_outcome_under_its_id() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-ao-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut heard = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let request = |id: &str, kind: &str, what: &str| -> ActRequest {
            serde_json::from_value(
                json!({"id": id, "at_us": 5, "cause": "9", "from": "thought",
                "action": {"kind": kind, "what": what}}),
            )
            .unwrap()
        };
        for (id, kind, what, why) in [
            ("9-0", "body", "look_up", "busy"),
            ("9-1", "talk", "greet him", "held"),
            ("9-2", "skill", "dance", "busy"),
            ("9-3", "light", "warm", "held"),
            ("9-4", "body", "look_up", "seen"),
            ("9-5", "note", "he likes tea", "held"),
        ] {
            act.taken(&request(id, kind, what), turns::Taken::Passed(why), 7);
        }
        let task = request("9-7", "task", "find the news");
        act.taken(&task, turns::Taken::Passed("held"), 7);
        // One line said it wasn't for the lamp: the outcome says no more than `act/turns` does.
        act.taken(
            &request("9-6", "talk", "answer them"),
            turns::Taken::Passed("not_for_lamp"),
            7,
        );
        let mut told = Vec::new();
        while let Some(message) = heard.recv(Duration::ZERO).unwrap() {
            let outcome: pai_msgs::RobotOutcome = message.parse().unwrap();
            outcome.check().unwrap();
            assert_eq!(outcome.outcome, Went::Dropped);
            assert_eq!(outcome.cause.as_deref(), Some("9"));
            assert!(!outcome.what.contains(' '), "no words: {}", outcome.what);
            told.push((outcome.ask, outcome.what, outcome.why.unwrap()));
        }
        let told: Vec<(&str, &str, &str)> = told
            .iter()
            .map(|(ask, what, why)| (ask.as_str(), what.as_str(), why.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                ("9-0", "move.look_up", "busy"),
                ("9-1", "talk", "held"),
                ("9-2", "run.dance", "busy"),
                ("9-3", "light", "held"),
                ("9-7", "task", "held"),
                ("9-6", "talk", "held"),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What goes no further by a person's stop, or by the quiet they want, ends by them, of whatever kind it is. Only
    /// what was asked before the stop does: an idea of its own that a hold keeps later is the hold's. In a fault, and in
    /// a hold, nobody is named.
    #[test]
    fn an_ask_a_person_stopped_or_muted_ends_by_them() {
        use pai_msgs::MaySay;
        let root = std::path::PathBuf::from(format!("/tmp/pact-ap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut heard = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let request = |id: &str, kind: &str, at_us: u64| -> ActRequest {
            let what = if kind == "body" { "look_up" } else { "warm" };
            serde_json::from_value(
                json!({"id": id, "at_us": at_us, "cause": id, "from": "thought",
                "action": {"kind": kind, "what": what}}),
            )
            .unwrap()
        };
        let mut end = |act: &mut Act, request: &ActRequest, why| {
            act.taken(request, turns::Taken::Passed(why), 200);
            let end = heard.recv(Duration::ZERO).unwrap().expect("its end");
            let end: pai_msgs::RobotOutcome = end.parse().unwrap();
            end.check().unwrap();
            (end.why.unwrap(), end.by, end.by_ask)
        };
        let quiet = |may, asked: bool| {
            let ends_before_us = asked.then_some(90);
            Some((
                200,
                GateMaySay {
                    may,
                    ends_before_us,
                },
            ))
        };
        let nobodys = |why: &str| (why.to_owned(), None, None);
        let theirs = |why: &str, ask: Option<&str>| {
            (
                why.to_owned(),
                Some("person".to_owned()),
                ask.map(str::to_owned),
            )
        };
        assert_eq!(
            end(&mut act, &request("a", "body", 10), "held"),
            nobodys("held")
        );
        act.stop(
            &pai_msgs::GateStop {
                id: "l-9".to_owned(),
                by: pai_msgs::StopBy::Said,
                at_us: 100,
                said_us: Some(80),
            },
            100,
        );
        for (n, kind) in ["body", "talk", "light", "skill"].into_iter().enumerate() {
            let asked = request(&format!("b{n}"), kind, 50);
            assert_eq!(
                end(&mut act, &asked, "held"),
                theirs("stopped", Some("l-9")),
                "{kind}"
            );
        }
        assert_eq!(
            end(&mut act, &request("c", "body", 150), "held"),
            nobodys("held")
        );
        for (n, (may, asked)) in [
            (MaySay::Nothing, true),
            (MaySay::Set, true),
            (MaySay::Nothing, false),
        ]
        .into_iter()
        .enumerate()
        {
            act.may_say_at = quiet(may, asked);
            let told = end(&mut act, &request(&format!("d{n}"), "talk", 150), "shut");
            let is = if asked {
                theirs("shut", None)
            } else {
                nobodys("shut")
            };
            assert_eq!(told, is, "{may:?} {asked}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Contract 0.443: an act's turn says what it belongs to, an answer's too and a nod's in it, of which nobody is said
    /// to have asked; the lamp's own idea names nothing.
    #[test]
    fn a_turn_says_what_its_act_belongs_to() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-al-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let (topic, kind) = (pai_msgs::ActTurn::TOPIC, pai_msgs::ActTurn::TYPE);
        let mut turns = bus.subscribe_typed(topic, "test", kind).unwrap();
        for (id, more, asked_by, of) in [
            (
                "d-1-s1",
                json!({"action": {"kind": "talk", "what": "Yes.", "answers": "l-1"}}),
                None,
                Some("l-1"),
            ),
            (
                "d-1-a1",
                json!({"asked_by": "l-1"}),
                Some("l-1"),
                Some("l-1"),
            ),
            (
                "d-1-m1",
                json!({"when": {"of": "l-1", "mark": "m1"}}),
                None,
                Some("l-1"),
            ),
            ("s-1-0", json!({}), None, None),
        ] {
            let mut asked = json!({"id": id, "at_us": 5, "cause": "d-1", "from": "talk",
                "action": {"kind": "body", "what": "nod"}});
            for (field, value) in more.as_object().unwrap() {
                asked[field] = value.clone();
            }
            let asked = serde_json::from_value(asked).unwrap();
            act.taken(&asked, turns::Taken::Passed("busy"), 7);
            let turn = turns.recv(Duration::from_secs(5)).unwrap().unwrap();
            let turn: pai_msgs::ActTurn = turn.parse().unwrap();
            assert_eq!(
                (
                    turn.id.as_str(),
                    turn.asked_by.as_deref(),
                    turn.of.as_deref()
                ),
                (id, asked_by, of)
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A talk the talker answered it leaves unsaid ends so; one it gave no answer for doesn't
    /// end here, since it may still be said.
    #[test]
    fn a_talk_left_unsaid_ends_and_one_with_no_answer_is_not_known() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-au-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut heard = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let (answers_in, answers) = mpsc::channel();
        act.answers = answers;
        let talk = |id: &str| Ended {
            ask: id.to_owned(),
            cause: Some("9".to_owned()),
            who: pai_msgs::Actor::Voice,
            what: "talk".to_owned(),
        };
        for (id, why, worded) in [
            ("9-0", "timed out", None),
            ("9-1", "late", Some(Worded::Unsaid)),
        ] {
            let answer = Answer {
                id: id.to_owned(),
                replied: Replied {
                    worded,
                    ..Replied::refused(why)
                },
                talk: Some(talk(id)),
                work: None,
                say: None,
            };
            answers_in.send(answer).unwrap();
        }
        act.read(7);
        let outcome: pai_msgs::RobotOutcome = heard
            .recv(Duration::ZERO)
            .unwrap()
            .expect("the unsaid talk ends")
            .parse()
            .unwrap();
        assert_eq!(
            (outcome.ask.as_str(), outcome.why.as_deref()),
            ("9-1", Some("late"))
        );
        assert!(heard.recv(Duration::ZERO).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A line whose words came with the ask (the updater's, a skill's) is the voice's own, and goes on
    /// while `pai-act` begins again: the voice tells its end, and the next `pai-act` tells none.
    #[test]
    fn a_line_the_voice_still_says_is_not_ended_by_the_next_pai_act() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-lv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut heard = bus
            .subscribe_typed(ActProgress::TOPIC, "test", ActProgress::TYPE)
            .unwrap();
        let mut voice = act_ends::ActEnds::on(&bus, "voice").unwrap();
        let soon = std::time::Instant::now() + Duration::from_secs(9);
        for id in ["said", "over"] {
            assert!(voice.holds().takes(has(id, pai_msgs::Actor::Voice), soon));
        }
        let over = pai_msgs::RobotOutcome {
            ask: "over".to_owned(),
            cause: None,
            who: pai_msgs::Actor::Voice,
            what: "say".to_owned(),
            outcome: Went::Did,
            effect: None,
            changes: Vec::new(),
            why: None,
            by: None,
            by_ask: None,
            from: None,
            at_us: 5,
            took_ms: 2_400,
            undone: Vec::new(),
            heard: None,
        };
        voice.tell(5, &over).unwrap();
        let of = |id: &str| pai_msgs::ActHeld {
            id: id.to_owned(),
            from: pai_msgs::ActFrom::Part,
            kind: Some(pai_msgs::ActionKind::Talk),
            asked_by: None,
            cause: None,
            what: None,
            since_us: 1,
            beat: None,
        };
        assert!(heard.recv(Duration::ZERO).unwrap().is_some(), "the voice's");
        for (id, why) in [
            ("said", None),
            ("over", None),
            ("nobodys", Some("not_known")),
        ] {
            let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
            act.left = Some(ActNow {
                voice: pai_msgs::ActQueue {
                    now: Some(of(id)),
                    waiting: Vec::new(),
                },
                ..ActNow::default()
            });
            act.end_what_was_left(9);
            act.end_what_was_left(10);
            let told = heard.recv(Duration::ZERO).unwrap();
            let told = told.map(|message| message.parse::<ActProgress>().unwrap());
            assert_eq!(
                told.as_ref().and_then(|end| end.why.as_deref()),
                why,
                "{id}"
            );
            assert!(heard.recv(Duration::ZERO).unwrap().is_none(), "{id}, once");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A talk the voice took ends as the voice ends the asks that carry its words, a stop's cut too,
    /// though that end is read before the talker's answer.
    #[test]
    fn a_said_talk_ends_as_its_say_does() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-as-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut heard = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let talk = |id: &str| Ended {
            ask: id.to_owned(),
            cause: Some("9".to_owned()),
            who: pai_msgs::Actor::Voice,
            what: "talk".to_owned(),
        };
        let said = |say: &str, outcome, by: Option<&str>| pai_msgs::RobotOutcome {
            ask: say.to_owned(),
            cause: Some("d-4".to_owned()),
            who: pai_msgs::Actor::Voice,
            what: "say.mind".to_owned(),
            outcome,
            effect: None,
            changes: Vec::new(),
            why: by.map(|_| "stop".to_owned()),
            by: by.map(str::to_owned),
            by_ask: None,
            from: None,
            at_us: 5,
            took_ms: 2_400,
            undone: Vec::new(),
            heard: None,
        };
        let mut next = || {
            heard
                .recv(Duration::ZERO)
                .unwrap()
                .map(|message| message.parse::<pai_msgs::RobotOutcome>().unwrap())
        };
        let (answers_in, answers) = mpsc::channel();
        act.answers = answers;
        let mut voice = pai_ipc::act_ends::ActEnds::on(&bus, "voice").unwrap();
        let mut mind = bus
            .publisher_declared(
                pai_msgs::MindDecision::TOPIC,
                &pai_msgs::MindDecision::declaration(),
                "mind",
            )
            .unwrap();
        act.talks.asked();
        let end = said("d-4-s1", Went::Cut, Some("person"));
        voice.tell(5, &end).unwrap();
        assert_eq!(next(), Some(end), "the voice's own");
        let decided = json!({"id": "d-4", "cause": "moment", "cause_id": "9-0", "said": true,
            "says": ["d-4-s1"]});
        mind.publish_json(5, &decided).unwrap();
        act.read(6);
        assert_eq!(next(), None, "the talker hasn't answered");
        let answer = Answer {
            id: "9-0".to_owned(),
            replied: Replied {
                worded: Some(Worded::Said(Some("d-4-s1".to_owned()))),
                ..Replied::taken()
            },
            talk: Some(talk("9-0")),
            work: None,
            say: None,
        };
        answers_in.send(answer).unwrap();
        act.read(7);
        let end = next().expect("the talk ends");
        assert_eq!((end.ask.as_str(), end.what.as_str()), ("9-0", "talk"));
        assert_eq!(
            (&end.cause, &end.outcome),
            (&Some("9".to_owned()), &Went::Cut)
        );
        assert_eq!(
            (end.why.as_deref(), end.by.as_deref()),
            (Some("stop"), Some("person"))
        );
        assert_eq!((end.took_ms, end.at_us), (2_400, 5), "the say's own end");
        act.read(8);
        assert_eq!(next(), None, "ended once");
        // One the voice never ended: not while a voice has it, at once when none does.
        let soon = std::time::Instant::now() + Duration::from_secs(9);
        let its = has("d-5-s1", pai_msgs::Actor::Voice);
        assert!(voice.holds().takes(its, soon));
        act.talks.asked();
        (act.talks).answered(talk("10-0"), talks::Words::Asked("d-5-s1".to_owned()));
        let decided = json!({"id": "d-5", "cause": "moment", "cause_id": "10-0", "said": true,
            "says": ["d-5-s1"]});
        mind.publish_json(9, &decided).unwrap();
        act.read(10);
        act.read(11);
        assert_eq!(next(), None, "it is being said");
        voice.holds().over("d-5-s1").unwrap();
        act.read(12);
        let end = next().expect("the talk ends");
        assert_eq!((end.ask.as_str(), &end.outcome), ("10-0", &Went::Failed));
        assert_eq!(end.why.as_deref(), Some("not_known"));
        act.read(13);
        assert_eq!(next(), None, "once");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A stop gives back the lights `pai-act` asked whose claims still hold,
    /// the newest at each claim, and nothing it already gave back or that
    /// lapsed (Peter-actor's 18:56 on #12464).
    #[test]
    fn a_stop_gives_back_the_lights_its_turns_asked() {
        let mut kept = Vec::new();
        let warm = warm();
        let mut blue = warm.clone();
        blue.insert("colour".into(), json!("blue"));
        let of = |source: Option<&str>, priority, light: &serde_json::Map<String, Value>| Lit {
            ask: "a1".into(),
            from: pai_msgs::ActFrom::Thought,
            source: source.map(str::to_owned),
            priority,
            light: light.clone(),
            asked_us: None,
            owed: false,
            until_us: 300,
        };
        let newest = Lit {
            asked_us: Some(9),
            ..of(None, Priority::Skill, &blue)
        };
        // A skill's light at the same claim is another asker's: neither takes the other's place.
        let skills = of(Some("skill:tea"), Priority::Skill, &warm);
        let lapsed = Lit {
            until_us: 50,
            ..of(Some("skill:song"), Priority::Skill, &warm)
        };
        // The ring keeps one for each asker, whatever its priority: the older has gone there.
        lit(&mut kept, of(None, Priority::Conversation, &warm), false);
        lit(&mut kept, skills.clone(), false);
        lit(&mut kept, newest.clone(), false);
        lit(&mut kept, lapsed, false);
        lit(
            &mut kept,
            of(Some("skill:nap"), Priority::Skill, &warm),
            false,
        );
        lit(
            &mut kept,
            of(Some("skill:nap"), Priority::Skill, &warm),
            true,
        );
        // Asked at 9: a stop said before that leaves it.
        assert_eq!(still_lit(&mut kept, 9, 60), vec![skills]);
        let back = still_lit(&mut kept, 10, 60);
        assert_eq!(back, vec![newest]);
        assert!(kept.is_empty());
        assert!(still_lit(&mut kept, 10, 60).is_empty());
        // Given back as `settle` is: the claim asked again, already lapsed.
        let shown = Shown {
            light: warm,
            pattern: None,
            pixels: None,
            drawn: None,
            fade_ms: None,
            lasts_us: 0,
            back: true,
        };
        let request = light_request("stop-1", None, None, shown, Priority::Skill).unwrap();
        assert!(request.claim.until_us <= pai_ipc::monotonic_us());
        assert_eq!(request.claim.priority, Priority::Skill);
    }

    /// What holds the lamp for safety and privacy, and the head's lease, are
    /// taken from their one writer alone: a `held` from another unit is
    /// never read, so it keeps no mind off the head.
    #[test]
    fn a_lease_or_a_hold_from_another_unit_changes_nothing() {
        assert_eq!(
            BodyLease::WRITERS,
            &[pai_bus::Writer::new("pai-body.service", "pai")]
        );
        assert_eq!(GATE_HOLD_WRITERS, pai_msgs::GateSenses::WRITERS);
        let root = std::path::PathBuf::from(format!("/tmp/pact-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root)
            .unwrap()
            .rescan_every(Duration::from_millis(5));
        // As root in the test, the one name a Mac can take: the writer list
        // is checked by unit, as on a lamp.
        const AS_ROOT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-body.service", "root")];
        let as_body = Arc::new(AtomicBool::new(false));
        let naming = Arc::clone(&as_body);
        let mut reader = bus
            .subscribe_from_naming(
                BodyLease::TOPIC,
                BUS_NAME,
                BodyLease::TYPE,
                AS_ROOT,
                Box::new(move |_| {
                    let unit = if naming.load(Ordering::Acquire) {
                        "pai-body.service"
                    } else {
                        "pai-skills.service"
                    };
                    Some(pai_bus::caller::Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some(unit.to_owned()),
                    })
                }),
            )
            .unwrap();
        let mut writer = bus
            .publisher_declared(BodyLease::TOPIC, &BodyLease::declaration(), "body")
            .unwrap();
        let held = json!({"state": "held", "why": null, "since_us": 1});
        writer.publish_json(pai_ipc::monotonic_us(), &held).unwrap();
        assert!(
            reader.recv(Duration::from_millis(500)).unwrap().is_none(),
            "a lease from pai-skills was read"
        );
        as_body.store(true, Ordering::Release);
        writer.publish_json(pai_ipc::monotonic_us(), &held).unwrap();
        assert!(reader.recv(Duration::from_millis(500)).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// From the request to the ring: a light the stream asked and a feeling
    /// renewed beside it are two askers there, and a stop gives back the
    /// stream's alone.
    #[test]
    fn a_feeling_renewed_leaves_the_streams_light_at_the_ring() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-mood-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut ring = bus
            .subscribe_typed(
                pai_msgs::LightRequest::TOPIC,
                "ring",
                pai_msgs::LightRequest::TYPE,
            )
            .unwrap();
        let open = turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        let asked = |id: &str, cause: &str, from: &str, colour: &str| -> ActRequest {
            serde_json::from_value(json!({"id": id, "at_us": 1, "cause": cause, "from": from,
                "action": {"kind": "light", "what": colour, "args": {"level": 2}}}))
            .unwrap()
        };
        let stream = asked("s1-1", "s1", "thought", "blue");
        let glow = asked("feeling-1", ActRequest::FEELING, "expression", "yellow");
        for request in [&stream, &glow, &glow] {
            let taken = act.turns.request(request, &open, &|_| None, 1);
            act.taken(request, taken, 1);
        }
        let mut sent = Vec::new();
        while let Some(message) = ring.recv(Duration::ZERO).unwrap() {
            let light: pai_msgs::LightRequest = message.parse().unwrap();
            sent.push((light.claim.source, light.light.colour, light.id));
        }
        let mood = ("expression-feeling".to_owned(), "yellow".to_owned(), None);
        let mind = (
            SOURCE.to_owned(),
            "blue".to_owned(),
            Some("s1-1".to_owned()),
        );
        assert_eq!(sent, [mind, mood.clone(), mood]);
        let now = pai_ipc::monotonic_us();
        let back = still_lit(&mut act.lit, now, now);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].light["colour"], "blue");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The longest light over time, every pixel of every frame drawn, goes through `act/ask` and to
    /// the ring's own topic whole.
    #[test]
    fn the_longest_drawn_light_goes_through_the_door() {
        let root = std::path::PathBuf::from(format!("/tmp/act-frames-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let door = Server::bind_private_for_test(
            &bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            BUS_NAME,
            &[pai_bus::Writer::new("pai-control.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-control.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open_with(&bus, &bus, door, Box::new(|_| ())).unwrap();
        let mut ring = bus
            .subscribe_typed(
                pai_msgs::LightRequest::TOPIC,
                "ring",
                pai_msgs::LightRequest::TYPE,
            )
            .unwrap();
        let drawn = pai_msgs::DrawnLight {
            step_ms: 100,
            frames: vec![
                vec![[255; 3]; pai_msgs::LightRequest::PIXELS];
                pai_msgs::DrawnLight::MOST_FRAMES
            ],
        };
        let body = json!({"id": "c1", "at_us": pai_ipc::monotonic_us(), "from": "computer",
            "drawn": drawn, "action": {"kind": "light", "what": "red",
                "args": {"level": 3, "source": "control:c_1", "lasts_ms": 10_000}}});
        let asker = thread::spawn(move || {
            let mut client =
                Client::new_private(&bus, ActAskReply::SERVICE, ActAskReply::STEM, "door").unwrap();
            client.call("c1", &body, Duration::from_secs(5)).unwrap()
        });
        while !asker.is_finished() {
            let now = pai_ipc::monotonic_us();
            (act.may_say_at, act.hold_at) = (Some((now, all())), Some((now, Vec::new())));
            act.poll(now);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(asker.join().unwrap()["turn"], "given");
        let light = ring.recv(Duration::from_secs(1)).unwrap().unwrap();
        let light: pai_msgs::LightRequest = light.parse().unwrap();
        assert_eq!(light.drawn, Some(drawn));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A light that is owed, as a watch's sign is, stays through a person's stop, is renewed after it,
    /// and is taken new while the gate holds everything or the lamp sleeps. Only its asker ends it. Any
    /// other light of the same skill's ends at the stop and is held after it.
    #[test]
    fn a_light_that_is_owed_stays_through_a_stop_and_a_hold() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-owed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let (topic, kind) = (pai_msgs::LightRequest::TOPIC, pai_msgs::LightRequest::TYPE);
        let mut ring = bus.subscribe_typed(topic, "ring", kind).unwrap();
        let gate = |scope: Option<&str>| turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: scope.map(str::to_owned).into_iter().collect(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        let asked = |id: &str, source: &str, owed: bool, at_us: u64| -> ActRequest {
            let mut args = json!({"level": 1, "source": source, "lasts_ms": 15_000});
            if owed {
                args[ActRequest::OWED] = json!(true);
            }
            let request: ActRequest = serde_json::from_value(json!({"id": id, "at_us": at_us,
                "from": "skill", "action": {"kind": "light", "what": "blue", "args": args}}))
            .unwrap();
            request.check().unwrap();
            request
        };
        let mut ask = |act: &mut Act, request: &ActRequest, scope: Option<&str>| {
            let taken = act.turns.request(request, &gate(scope), &|_| None, 1);
            let why = match &taken {
                turns::Taken::Passed(why) => Some(*why),
                _ => None,
            };
            act.taken(request, taken, 1);
            let sent = ring.recv(Duration::ZERO).unwrap().is_some();
            assert_eq!(sent, why.is_none(), "{}", request.id);
            why
        };
        assert_eq!(
            ask(&mut act, &asked("g1", "skill:guard", true, 5), None),
            None
        );
        assert_eq!(
            ask(&mut act, &asked("t1", "skill:tea", false, 5), None),
            None
        );
        // A person's stop.
        let now = pai_ipc::monotonic_us();
        act.turns.stop(now, now);
        let over = still_lit(&mut act.lit, now, now);
        let over: Vec<_> = over.iter().map(|lit| lit.ask.as_str()).collect();
        assert_eq!(over, ["t1"]);
        // After it the gate holds all; asleep, all that is the lamp's own.
        for (n, scope) in ["all", "own"].into_iter().enumerate() {
            let renewed = asked("g1", "skill:guard", true, now + 9);
            assert_eq!(ask(&mut act, &renewed, Some(scope)), None);
            // Asked before the stop, and come after it.
            let new = asked(&format!("g{}", n + 2), "skill:watch", true, 5);
            assert_eq!(ask(&mut act, &new, Some(scope)), None);
            let light = asked(&format!("t{}", n + 2), "skill:tea", false, now + 9);
            assert_eq!(ask(&mut act, &light, Some(scope)), Some("held"));
        }
        let back: ActRequest =
            serde_json::from_value(json!({"id": "w", "at_us": now, "from": "skill",
            "action": {"kind": "withdraw", "what": "g1", "args": {"source": "skill:guard"}}}))
            .unwrap();
        assert_eq!(act.withdraw(&back, 2), Ok(false));
        assert!(act.lit.iter().all(|lit| lit.ask != "g1"));
        // Nobody but a skill, for a light in its own name, says it is one.
        for (from, kind, owed) in [
            ("thought", "light", json!(true)),
            ("skill", "body", json!(true)),
            ("skill", "light", json!(false)),
        ] {
            let said: ActRequest = serde_json::from_value(json!({"id": "x", "at_us": 1, "from": from,
                "action": {"kind": kind, "what": "nod", "args": {"source": "skill:tea", "owed": owed}}}))
            .unwrap();
            assert!(said.check().is_err(), "{from} {kind} {owed}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Every light goes to the ring under its asker's own name, a computer's with the pixels it
    /// draws. A stop gives back the lamp's own and a skill's, and leaves the app's and a computer's.
    #[test]
    fn each_askers_light_keeps_its_own_name_at_the_ring() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-whose-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let mut ring = bus
            .subscribe_typed(
                pai_msgs::LightRequest::TOPIC,
                "ring",
                pai_msgs::LightRequest::TYPE,
            )
            .unwrap();
        let open = turns::Gate {
            may_say: Some(all()),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..turns::Gate::default()
        };
        let pixels = json!(vec![[9, 8, 7]; pai_msgs::LightRequest::PIXELS]);
        for (id, from, args) in [
            ("a1", "thought", json!({"level": 2})),
            ("a2", "skill", json!({"level": 2, "source": "skill:tea"})),
            (
                "a3",
                "computer",
                json!({"level": 2, "source": "control:c_1", "pixels": pixels}),
            ),
            ("a4", "app", json!({"level": 2})),
        ] {
            let request: ActRequest = serde_json::from_value(json!({"id": id, "at_us": 1,
                "cause": "c", "from": from, "action": {"kind": "light", "what": "blue", "args": args}}))
            .unwrap();
            request.check().unwrap();
            let taken = act.turns.request(&request, &open, &|_| None, 1);
            act.taken(&request, taken, 1);
        }
        let mut heard = || {
            let mut heard = Vec::new();
            while let Some(message) = ring.recv(Duration::ZERO).unwrap() {
                let light: pai_msgs::LightRequest = message.parse().unwrap();
                heard.push((light.claim.source, light.pixels.is_some(), light.id));
            }
            heard
        };
        let named = |source: &str, pixels, id: Option<&str>| {
            (source.to_owned(), pixels, id.map(str::to_owned))
        };
        assert_eq!(
            heard(),
            [
                named(SOURCE, false, Some("a1")),
                named("skill:tea", false, Some("a2")),
                named("control:c_1", true, Some("a3")),
                named(ActRequest::APP, false, Some("a4")),
            ]
        );
        let now = pai_ipc::monotonic_us();
        let over = still_lit(&mut act.lit, now, now);
        act.give_back("stop-1", over);
        assert_eq!(
            heard(),
            [named(SOURCE, false, None), named("skill:tea", false, None)]
        );
        // The computer takes its own back; the app's isn't its to take.
        for (of, gone) in [("a4", false), ("a3", true)] {
            let back: ActRequest = serde_json::from_value(json!({"id": "w", "at_us": 2,
                "from": "computer", "action": {"kind": "withdraw", "what": of,
                    "args": {"source": "control:c_1"}}}))
            .unwrap();
            back.check().unwrap();
            assert_eq!(act.withdraw(&back, 2).is_ok(), gone);
        }
        assert_eq!(heard(), [named("control:c_1", false, None)]);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn warm() -> serde_json::Map<String, Value> {
        json!({"on": true, "colour": "warm", "level": 3})
            .as_object()
            .unwrap()
            .clone()
    }

    /// Each cause of the mood's has a name of its own at the ring, never the
    /// mind's, so a feeling renewed twice a second ends no light the mind asked.
    #[test]
    fn the_moods_light_goes_under_its_own_name() {
        let sent = |id: &str, cause: &str| {
            let shown = Shown {
                light: warm(),
                pattern: None,
                pixels: None,
                drawn: None,
                fade_ms: None,
                lasts_us: 1_000_000,
                back: false,
            };
            of_the_mood(light_request(id, Some(cause), None, shown, Priority::Idle).unwrap())
        };
        let glow = sent("feeling-1", ActRequest::FEELING);
        glow.check().unwrap();
        assert_eq!(glow.claim.source, pai_msgs::LightRequest::FEELING);
        assert_eq!(
            (glow.id, glow.cause),
            (None, None),
            "its end is told to nobody"
        );
        let lift = sent("notice-1", "notice");
        lift.check().unwrap();
        assert_eq!(lift.claim.source, "expression-notice");
        assert_eq!(
            (lift.id.as_deref(), lift.cause.as_deref()),
            (Some("notice-1"), Some("notice")),
            "its end says what it was for"
        );
        let thinks = sent("thinks-1", ActRequest::THINKS);
        thinks.check().unwrap();
        assert_eq!(
            thinks.claim.source,
            sent("called-1", ActRequest::CALLED).claim.source,
            "one takes the other's place"
        );
        assert_eq!(thinks.cause.as_deref(), Some(ActRequest::THINKS));
    }

    /// A light is an ask of its own, with its id and cause, so the ring
    /// tells how it went; a `settle` gives the light back with no id and its
    /// claim already lapsed, and is never told itself as dropped.
    #[test]
    fn a_settle_gives_the_light_back_with_no_id_of_its_own() {
        let shown = |back: bool, lasts_us: u64| Shown {
            light: warm(),
            pattern: None,
            pixels: None,
            drawn: None,
            fade_ms: None,
            lasts_us,
            back,
        };
        let asked = light_request(
            "s1-0",
            Some("s1"),
            None,
            shown(false, turns::HOLDS_US),
            Priority::Skill,
        )
        .unwrap();
        assert_eq!(asked.id.as_deref(), Some("s1-0"));
        assert_eq!(asked.cause.as_deref(), Some("s1"));
        assert_eq!(asked.claim.source, SOURCE);
        assert_eq!(asked.claim.priority, Priority::Skill);
        assert!(asked.claim.until_us > pai_ipc::monotonic_us());
        let back = light_request(
            "s2-0",
            Some("s2"),
            None,
            shown(true, turns::HOLDS_US),
            Priority::Idle,
        )
        .unwrap();
        assert_eq!(back.id, None);
        assert_eq!(back.cause, None);
        assert!(back.claim.until_us <= pai_ipc::monotonic_us());
        // Its own length, movement and fade, as the ring checks them.
        let mut notice = shown(false, 1_500_000);
        notice.pattern = Some(json!({"kind": "breathe", "period_ms": 4000, "low": 1}));
        notice.fade_ms = Some(1_000);
        let asked = light_request("n1", Some("arrive"), None, notice, Priority::Idle).unwrap();
        assert!(asked.claim.until_us <= pai_ipc::monotonic_us() + 1_500_000);
        assert!(asked.pattern.is_some());
        assert_eq!(asked.fade_ms, Some(1_000));
    }

    /// The ring never knows whose a `settle` was, so its one end is told here (Pipeline on #12964, 8089385012).
    #[test]
    fn a_light_given_back_ends_as_done() {
        let root = std::path::PathBuf::from(format!("/tmp/pact-settle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut ends = pai_ipc::act_ends::ends(&bus, "test").unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        let settle: ActRequest =
            serde_json::from_value(json!({"id": "l-1", "at_us": 5, "cause": "w",
            "from": "thought", "action": {"kind": "light", "what": "settle"}}))
            .unwrap();
        let gate = turns::Gate {
            may_say: Some(all()),
            hold: Some(serde_json::from_value(json!({"scopes": []})).unwrap()),
            ..turns::Gate::default()
        };
        let taken = act.weigh(&settle, &gate, 7);
        assert!(matches!(taken, turns::Taken::Given(_)), "{taken:?}");
        act.taken(&settle, taken, 7);
        let end = ends.recv(Duration::from_secs(5)).unwrap().expect("an end");
        let end: pai_msgs::RobotOutcome = end.parse().unwrap();
        assert_eq!((&*end.ask, &*end.what), ("l-1", "light"));
        assert_eq!((end.outcome, end.why), (Went::Did, None));
        assert!(ends.recv(Duration::ZERO).unwrap().is_none(), "once");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The world's holds: `hold[]` by scope, and the mute and the slide as a
    /// hold on speaking.
    #[test]
    fn the_worlds_holds_name_their_scopes_and_the_mute_holds_speech() {
        assert!(world_holds(&json!({})).is_empty());
        assert_eq!(
            world_holds(&json!({"hold": [{"scope": "move", "why": "asleep"}, {"why": "x"}]})),
            ["move", "all"]
        );
        assert_eq!(world_holds(&json!({"muted": true})), ["speak"]);
        assert_eq!(world_holds(&json!({"privacy": "closed"})), ["speak"]);
    }

    #[test]
    fn scheduled_skill_code_only_the_due_reader_can_offer_that_exact_act() {
        let mut act = ActRequest::scheduled_skill(
            "due-7".into(),
            "installed-1-2".into(),
            "night-light".into(),
            1000,
        );
        act.check().unwrap();
        assert!(names_a_set_time(&act));
        let tasks = Some("pai-tasks.service");
        assert!(may_ask_for(tasks, &act));
        for other in [
            "pai-control.service",
            "pai-mind.service",
            "pai-bridge.service",
            "pai-skills.service",
        ] {
            assert!(!may_ask_for(Some(other), &act));
        }
        act.action.args.insert("on".into(), json!("other"));
        assert!(!may_ask_for(tasks, &act));
        act.action.args.clear();
        assert!(!may_ask_for(tasks, &act));
    }
}
