//! The turns: each device's one turn at a time, by [`pai_msgs::rank`]. Pure:
//! the bus is [`crate::Act`]'s.
//!
//! - **One turn per device:** the head (`body/move`), the voice (the
//!   talker), the skills, and the tasks, notes and timers. A request whose
//!   rank goes before the turn holding its device is given at once: its
//!   claim is higher, so the part cuts the one before, as it does today. One
//!   that doesn't is `busy`, except a step's later move, which follows its
//!   move before it, what a person asked for, which waits its turn, and, each
//!   in one place behind that, the lamp's own remark and the moves of the
//!   thinking's newest step.
//! - **The same id again renews** its turn and its claim: a reflex keeping
//!   its light or its look while its reason holds.
//! - **The light** takes every request: the ring keeps the newest of each
//!   asker, by claim.
//! - **Safety and privacy hold, nothing else:** an unheard or stale gate
//!   holds the lamp's own acts, a `gate/hold` holds its scope, the voice's
//!   mute and the slide hold its own speech, and while a paired computer
//!   holds the head (`body/lease`) the lamp's own minds wait for it. A talk
//!   answering a line waits for `pai-call`'s verdict on that line, and goes
//!   only if it's for the lamp. No pace, no cap, no kept rule: the brain
//!   decides when (the product owner, 23 Dec 2026).
//! - **The stream's words become the parts' names:** the five body words at
//!   the head of `what`, the light's words. That's the stream's own
//!   vocabulary, not the meaning of the rest.

use crate::poses::{Over, Poses};
use pai_msgs::{
    ActFor, ActFrom, ActHeld, ActNow, ActQueue, ActRequest, ActionKind, Actor, BodyMoveRequest,
    Drawn, DrawnLight, DrawnMove, GateHold, GateMaySay, Output, Priority, RobotOutcome, Stand,
    TasksProgress, Went, memory_note::Note, rank,
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap, VecDeque};

/// How long a turn holds its device with no outcome: its claim's length.
/// An outcome is an event and may be lost.
pub const HOLDS_US: u64 = 10_000_000;
/// A move's claim and turn hold this long: v1's longest moves play 8 to 11 s
/// (`scanning` 11.3 s), and a folded lamp stands first, 4 to 6 s more, so 10 s
/// cut them before they ended (Mood's and Peter-actor's 17:5x on #12464). The
/// body takes a claim of up to 30 s (`Claim::MOST_US`), and the turn still ends
/// on the move's own outcome, so the longer hold keeps nothing once it's over.
pub const MOVE_HOLDS_US: u64 = 20_000_000;
/// How long a talk answering a line waits for `pai-call`'s verdict on it:
/// the name and a tap call it as it is heard, and any other line is asked of
/// the model once its words are in.
pub use pai_ipc::start_asks::VERDICT_WITHIN_US;
/// Why a skill's line that nobody asked for is left unsaid, as `pai-mind` names it for the lamp's own remark.
pub const OTHERS_TALK: &str = "others_are_talking";
/// The level a light takes when the request names only its colour.
pub const LEVEL: u8 = 3;
/// How many of the five levels a `dim` goes down: one is hard to see, and the lamp has often just said that it
/// dims (the PM's 04:46 on #12464, 24 Dec).
const DIM_BY: u8 = 2;
/// How long a light marked in the lamp's words holds. The ring shows the speaking face over it until the words end, so
/// in [`HOLDS_US`] it was gone before anyone saw it. Under the longest a claim may be (`Claim::MOST_US`).
pub const SAID_LIGHT_US: u64 = 25_000_000;
/// Why attention turns to someone: a person who called, arrived, or newly
/// spoke (the PM's 14:50 on #12464), or whose line the lamp begins to hear
/// (contract 0.142). `facing`, someone simply sitting there,
/// is no turn, so a nod while a person talks still goes.
pub const ATTENTION_TURNS: [&str; 4] = ["called", "heard", "arrived", "speaking"];
/// The stream's body words, as its opening offers them, the longest first.
pub const BODY_WORDS: [&str; 3] = BodyMoveRequest::WORDS;
/// Request ids remembered, so one said again after its turn is taken once.
const SEEN_MOST: usize = 256;

/// The devices, each with one turn at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Device {
    Head,
    Voice,
    /// A scheduled line prepared for the next sentence break. The answer
    /// still owns Voice, including all its later pieces and its stop.
    BetweenSentences,
    /// A warning goes into whatever the voice says ([`ActRequest::warns`]), which keeps its turn.
    Warning,
    Skills,
}

/// The device a kind takes: none for the light, which takes every request,
/// nor for work for the agent, which `pai-tasks` queues itself, nor for a timer or a setting (two set in one step are both set), nor for a note, which
/// memory writes down, nor for a feeling, which moves nothing itself, nor for an intention, which
/// stays in the stream.
pub fn device_of(kind: ActionKind) -> Option<Device> {
    match kind {
        ActionKind::Act | ActionKind::Body => Some(Device::Head),
        ActionKind::Talk => Some(Device::Voice),
        ActionKind::Skill => Some(Device::Skills),
        ActionKind::Light
        | ActionKind::Task
        | ActionKind::Note
        | ActionKind::Timer
        | ActionKind::Call
        | ActionKind::Withdraw
        | ActionKind::Stop
        | ActionKind::Feel
        | ActionKind::Intention
        | ActionKind::Search => None,
    }
}

/// The claim a rank is sent under: the parts cap what `pai-act` may claim at
/// `conversation` (`pai-body`'s door).
pub fn priority_of(from: ActFrom) -> Priority {
    priority_at(rank(from))
}

/// Who goes first with this request: by who asks, and a computer's program by the priority it names,
/// up to a talk's, which is the most the body and the ring let it claim (contract 0.194).
fn rank_of(request: &ActRequest) -> u8 {
    match request.priority() {
        // The light and the head answer a call as one.
        None if request.answers_a_call() => rank(ActFrom::Attention),
        Some(Priority::Idle) => rank(ActFrom::Expression),
        Some(Priority::Skill) | None => rank(request.from),
        Some(_) => rank(ActFrom::Talk),
    }
}

fn priority_at(rank: u8) -> Priority {
    match rank {
        ..=4 => Priority::Conversation,
        5 => Priority::Skill,
        _ => Priority::Idle,
    }
}

/// What the gate, the world and the body say now: `None` is unheard or
/// stale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// `gate/may_say`.
    pub may_say: Option<GateMaySay>,
    /// `gate/hold`'s scopes.
    pub hold: Option<GateHold>,
    /// `world/state`'s holds, by scope (the mute and the slide as `speak`).
    pub world_holds: Vec<String>,
    /// `body/lease` says a paired computer holds the head.
    pub head_leased: bool,
    /// Whether the body looks to someone who called, by its own reflex
    /// (`body/now`): it refuses every ask until that ends, so the head isn't
    /// free. The same while a move plays that came another way than here (the voice's nod, an app's).
    pub head_reflex: bool,
    /// Of that, a move that came another way: it may be long, where a look is over in a moment.
    pub head_elsewhere: bool,
    /// The ask whose move plays now, as the body says it (`body/now`): one of
    /// these turns, or one of a sender that still asks the body itself.
    pub head_plays: Option<String>,
    /// Somebody is in need (`world/state`'s `signals.in_need_us`, contract 0.339), or no world says whether
    /// anybody is: nothing nobody asked for
    /// is shown or said ([`unasked`]).
    pub in_need: bool,
    /// It is the quiet night that its owner set (`world/state`'s `quiet_hours`): the lamp says nothing by itself
    /// ([`says_by_itself`]).
    pub quiet_night: bool,
    /// Nobody is there, by `world/state`'s own word. Not known, as with the camera closed, isn't nobody: words for
    /// whoever is there are said then ([`ActRequest::only_if_here`]).
    pub nobody: bool,
}

/// An ask for one part, with the request's id and cause.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// `level`: how lively, 1 to 5, when the stream says (`body/move`'s own,
    /// for the body's curious moves); none, as the move is drawn.
    Move {
        id: String,
        cause: Option<String>,
        name: String,
        level: Option<u8>,
        /// The height a `stand` is asked at ([`ActRequest::share`]).
        share: Option<u8>,
        /// Whether a person asks it, and no agent in its work for them: a height so asked is theirs.
        theirs: bool,
        /// The lamp's own, while it is down because a person had it sit ([`Turns::keeps_down`]).
        down: bool,
        priority: Priority,
        /// The move itself, when a skill drew it: passed on unread, `name`
        /// its own.
        drawn: Option<DrawnMove>,
        /// Whose it is, for a paired computer's: the body knows the one that holds it by its name.
        source: Option<String>,
        /// When it was asked: the body plays none asked before a stop.
        asked_at_us: u64,
        /// When a person asked for it, as [`Ask::Run`]'s.
        said_us: Option<u64>,
        /// The move it takes the place of, `Some(None)` for none
        /// ([`Turns::instead_of`]). None says nothing of it, and the body
        /// ranks the two by their claims.
        instead: Option<Option<String>>,
        /// Who asks: a program's move is judged otherwise by the body than the lamp's own.
        from: ActFrom,
    },
    /// `back`: the light given back to what the ring shows by itself (its
    /// claim asked again, already lapsed, with no id). `pattern` and
    /// `fade_ms` as `light/request` takes them; `lasts_us` the claim's
    /// length. `from` and `source` name whose light it is at the ring; `pixels` as it draws them.
    Light {
        id: String,
        from: ActFrom,
        source: Option<String>,
        pixels: Option<Value>,
        /// A light over time.
        drawn: Option<DrawnLight>,
        cause: Option<String>,
        light: Map<String, Value>,
        pattern: Option<Value>,
        fade_ms: Option<u64>,
        lasts_us: u64,
        back: bool,
        /// It is owed ([`ActRequest::owed`]), and stays through a stop.
        owed: bool,
        priority: Priority,
    },
    /// `args`: the package the stream hands the talker with what to say (its
    /// feeling, the moves, the light), passed on as it came.
    Talk {
        id: String,
        cause: Option<String>,
        what: String,
        answers: Option<String>,
        args: Map<String, Value>,
        withheld: Option<pai_msgs::memory_record::Withheld>,
        forgot_us: Option<u64>,
    },
    /// A talk's first piece, its words written by its asker: the whole talk's
    /// ask. `begins_by_us` is its asker's own, if it has one.
    Say {
        id: String,
        cause: Option<String>,
        answers: Option<String>,
        between: bool,
        piece: Box<pai_msgs::TalkPiece>,
        begins_by_us: Option<u64>,
        priority: Priority,
        holds_us: u64,
        /// Whose line it is, all of it there: the voice says it as theirs, and tells it so.
        whose: Option<Whose>,
        /// A person set it to sound at its time, or it is a warning: heard on a sleeping lamp too.
        rings: bool,
    },
    /// A later piece of the talk the voice has.
    More {
        id: String,
        piece: Box<pai_msgs::TalkPiece>,
    },
    /// What an act of the library says itself (contract 0.256), with the tags its file gives it.
    /// `made`: it begins with a move, so it is said only if it is made already.
    Sound {
        id: String,
        cause: Option<String>,
        words: String,
        /// One of the lamp's own with no words, in place of them (contract 0.304).
        own: Option<pai_msgs::OwnSound>,
        made: bool,
        priority: Priority,
    },
    /// Whether a skill's line that nobody asked for may be said now: others may be talking with each other.
    Fits { id: String, words: String },
    /// Stops the talk or the sound asked under `of`, which its asker took back.
    Hush { id: String, of: String },
    Skill {
        id: String,
        cause: Option<String>,
        skill: String,
        args: Value,
        priority: Priority,
        /// When a person asked for it, when that is known: a stop asked no later leaves it. None
        /// says nothing of it, and a stop ends it.
        said_us: Option<u64>,
    },
    /// What was due was told while no mind is there: `body` says so, as `pai-schedule` takes it.
    Rang { id: String, body: Value },
    /// A change of the volume, of the light, or of a timer or reminder, by its name.
    Call {
        /// Whose it is, when it isn't the lamp's own ([`ActRequest::source`]).
        source: Option<String>,
        id: String,
        cause: Option<String>,
        name: String,
        args: Map<String, Value>,
        /// Whose timers and reminders it changes, passed on unread.
        caller: Option<pai_msgs::ScheduleCaller>,
        by: AskedBy,
        priority: Priority,
        /// When a person asked for this itself; none, nobody did, and a stop ends a light with a
        /// time. What an agent or a skill does in the work they asked for is its own.
        said_us: Option<u64>,
    },
    /// An act of the library's: its file is run, and asks for the rest ([`Turns::step`]).
    Act(Box<ActRequest>),
    /// Ends the move `of`, which its asker took back.
    End { id: String, of: String },
    /// Puts out the light with a time that `source` asked for: `of`, or none, whichever it has.
    Unlight {
        id: String,
        source: String,
        of: Option<String>,
    },
    /// A pose to hold, which is kept here ([`Turns::pose_due`]) and said to the body again and again.
    Pose { id: String },
    /// A note memory keeps (`memory/note`).
    Note(Note),
    /// What the lamp feels (`expression/feel`).
    Feel { id: String, feel: pai_msgs::FeelAsk },
    /// Work for the lamp's agent (`pai-tasks`) stopped, a `sign_in`, or an `answer` to its question. `line`
    /// is the person's line that asked.
    Task {
        id: String,
        line: Option<String>,
        /// Work under way to stop, for the person: which, or the only one going.
        stop: Option<Which>,
        /// Signing the person's computer in: what is asked of it.
        sign_in: Option<SignIn>,
        /// What the person said to a question of its agent's.
        answer: Option<AnswerTo>,
        /// When that line ended, on the bus's clock.
        line_us: Option<u64>,
        /// Memory's id of who asks, when the talk knows them.
        person: Option<String>,
    },
}

/// Who a reminder call is for (contract 0.189).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AskedBy {
    /// The person's line it came from; none for the lamp's own idea.
    pub line: Option<String>,
    /// Memory's id of who said that line, as `world/state` tells it when the call is sent. None
    /// when nobody can tell.
    pub person: Option<String>,
    /// The eyes' passing id of the face that said it, as it was then, and from when to when it did
    /// (contract 0.351). None when nobody can tell.
    pub face: Option<(String, [u64; 2])>,
}

/// What is asked about signing a person's computer in ([`ActRequest::SIGN_IN`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignIn {
    /// The code to say: a new one's, or the open one's.
    Start,
    /// How far it is, with the account to ask about.
    State,
    /// What the person answered to sign-in `id`'s "Sign in as …?".
    Answer { id: u64, yes: bool },
}

impl SignIn {
    fn of(asked: &Value) -> Option<Self> {
        match (
            asked.as_str(),
            asked["id"].as_u64(),
            asked["answer"].as_str(),
        ) {
            (Some("start"), ..) => Some(Self::Start),
            (Some("state"), ..) => Some(Self::State),
            (None, Some(id), Some("yes")) => Some(Self::Answer { id, yes: true }),
            (None, Some(id), Some("no")) => Some(Self::Answer { id, yes: false }),
            _ => None,
        }
    }
}

/// The question a person's words answer ([`ActRequest::ANSWER`]), and whether those were a yes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AnswerTo {
    pub task: u64,
    pub word: u64,
    pub yes: bool,
    /// What they said, in their words.
    pub words: String,
}

/// The work a stop is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The only one going.
    Only,
    /// By pai-tasks' number.
    Task(u64),
}

impl Ask {
    pub fn id(&self) -> &str {
        match self {
            Self::Move { id, .. }
            | Self::Light { id, .. }
            | Self::Talk { id, .. }
            | Self::Say { id, .. }
            | Self::More { id, .. }
            | Self::Hush { id, .. }
            | Self::Fits { id, .. }
            | Self::Sound { id, .. }
            | Self::Skill { id, .. }
            | Self::Rang { id, .. }
            | Self::Call { id, .. }
            | Self::End { id, .. }
            | Self::Unlight { id, .. }
            | Self::Pose { id }
            | Self::Feel { id, .. }
            | Self::Task { id, .. } => id,
            Self::Note(note) => &note.id,
            Self::Act(request) => &request.id,
        }
    }
}

/// What became of one request.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// Given its device: asked of its part.
    Given(Ask),
    /// The same id again, its turn renewed; `Some` when the part is asked
    /// again too (a light, whose claim the ring renews by its id).
    Renewed(Option<Ask>),
    /// An act that is only how the voice says its phrase, which begins now: it takes no device.
    Voiced,
    /// A step's later move: it waits for the move before it.
    Follows,
    /// A talk answering a line, waiting for `pai-call`'s verdict; or what a
    /// person asked for, waiting for its device.
    Waits,
    /// Passed over, with a short code: `busy`, `leased`, `held`, `shut`,
    /// `world_holds`, `not_for_lamp`, `unknown_move`, `empty`, `seen`,
    /// `not_ours`.
    Passed(&'static str),
}

/// What an act its asker takes back was doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Withdrawn {
    /// It waited, and waits no more.
    Waited(Box<ActRequest>),
    /// It holds this device: its part ends it, and its outcome frees the
    /// device.
    Holds(Device),
    /// It was a pose, which is let go, and its end told.
    Posed,
    /// Neither: it has ended, was never asked, or is another's.
    Over,
}

/// A turn holding a device.
#[derive(Clone, Debug)]
struct Turn {
    /// The act that holds it, as `act/now` says it.
    act: ActHeld,
    unbroken: bool,
    /// Somebody set it to sound at its time ([`ActRequest::rings`]).
    rings: bool,
    /// Whose it is, when it isn't the lamp's own ([`ActRequest::source`]).
    source: Option<String>,
    /// The speech it is marked in ([`speech_of`]).
    speech: Option<String>,
    rank: u8,
    /// Whether it's a person's: they asked for it ([`by_a_person`]), or it's
    /// the turn to their call ([`reflex`]).
    asked: bool,
    until_us: u64,
    /// The length of a move the body hasn't begun yet ([`begins_later`]): it counts from its beginning
    /// ([`Turns::began`]).
    to_begin_us: Option<u64>,
}

/// Only a clear yes lets an unsolicited skill line go to the voice.
#[derive(Debug)]
enum LineFit {
    Fits,
    OthersTalk,
    Unknown,
}

/// The devices' turns.
#[derive(Debug, Default)]
pub struct Turns {
    held: HashMap<Device, Turn>,
    /// The answer to a person the voice gives now (`voice/now`): it asked for
    /// no turn, and has the voice for as long as the voice says so.
    answer: Option<ActHeld>,
    /// An answer is promised but its words have not reached the speaker yet.
    pub(crate) answer_owed: bool,
    /// The last move sent to the body whose end isn't told yet: it may outlast
    /// its turn here.
    sent: Option<String>,
    /// A step's later moves, in order, behind the move holding the head.
    following: VecDeque<ActRequest>,
    /// What a person asked for, waiting for its device, in the order it came.
    asked: VecDeque<ActRequest>,
    /// The lamp's own remark, waiting for the voice behind everything a person asked for. One only:
    /// a newer one is what the lamp would say now, so it takes the older one's place.
    remark: Option<ActRequest>,
    /// The lines of skills' own ([`a_line`]) and what somebody asked to be told once ([`asked_for_once`]), in the order
    /// they came, behind everything a person asked for. Each was promised (a reminder, a warning), so no newer one takes
    /// its place, and no stop ends it here: `pai-skills` takes back those that aren't owed.
    lines: VecDeque<ActRequest>,
    /// The line `pai-mind` is asked of, whether it fits now, and what it said ([`Self::fits`]).
    weighed: Option<(String, Option<LineFit>)>,
    /// The moves of the thinking's newest step, waiting for the head behind everything a person asked
    /// for: a living thing finishes its nod, then peeks. A newer step's take their place.
    idea: VecDeque<ActRequest>,
    /// What the stream asks for a line it heard, a talk that answers it or an
    /// act asked for in it, waiting for its verdict, each since when; and the turn to who called
    /// or is heard while a hold keeps the lamp still ([`waits_for_the_lift`]).
    waiting_verdict: VecDeque<(ActRequest, u64)>,
    seen: VecDeque<String>,
    /// The light last asked, while its claim holds: `dim` and `lift` go from it.
    shown: Option<Shown>,
    /// The person's own light (`light/state`), which every other lapses to: `dim` and `lift` go from it when none of
    /// ours holds. None before it is first read.
    person: Option<pai_msgs::Light>,
    /// The side the last glance went to: the next goes the other way.
    glanced_left: bool,
    /// The step's later moves passed over since last asked, each with its
    /// code: they waited behind a turn that ended or was taken.
    passed_over: Vec<(ActRequest, &'static str)>,
    /// The last `stand` or `fold` that was done, for `act/now`.
    posture: Option<ActHeld>,
    /// The newest person's stop: what was asked before it gets no turn.
    stopped: Option<StoppedAt>,
    /// When the newest lines ended (`call/verdict`'s `ended_us`), by their id.
    lines_ended: VecDeque<(String, u64)>,
    /// Of the acts given for a line whose end is known, that end, by the act's id.
    asked_at: VecDeque<(String, u64)>,
    /// The newest skills' runs started here.
    runs: VecDeque<Run>,
    /// The newest work for an agent started here.
    works: Vec<Work>,
    /// The store of `pai-tasks` their numbers are of.
    store: String,
    /// When `pai-tasks` said them last, on the bus's clock.
    works_us: u64,
    /// The agents' newest acts, each with its work's number.
    of_work: VecDeque<(String, u64)>,
    /// The newest lines judged, each with 1 for one a computer opened, else 0.
    computers: VecDeque<(String, u64)>,
    /// The lines whose computer is done with them.
    lines_over: VecDeque<(String, String)>,
    /// The newest acts asked in a line, each as it was asked, without what it draws.
    in_line: VecDeque<(String, ActRequest)>,
    /// The works a person's stop ended, for `pai-tasks` to end in their agents.
    stopped_works: Vec<u64>,
    /// The names of the library's acts.
    library: BTreeSet<String>,
    /// Those of them that are the voice's alone.
    voice_only: BTreeSet<String>,
    /// The pose held, which takes no turn.
    poses: Poses,
    /// The act a person asked for that has the ring.
    lights: Option<Lights>,
}

/// An act a person asked for has lit the ring: it keeps it until it is over, or gives it back.
#[derive(Clone, Debug, PartialEq)]
pub struct Lights {
    /// The line it was asked for in.
    pub line: Option<String>,
    /// When that ended, where it is known.
    pub asked_us: Option<u64>,
}

/// Work for an agent, as `pai-tasks` says it on `tasks/progress`, whoever started it.
#[derive(Debug, Clone)]
struct Work {
    task: u64,
    /// The line a person asked for it in, if one did.
    asked_by: Option<String>,
    /// When that line ended, else when it was started: a stop said since holds its acts, however
    /// long ago the line was.
    asked_us: u64,
    /// A skill on the robot: the robot's own doing, so a person's stop ends it between two moves
    /// too, and before its first.
    skill: bool,
    /// It is under way there.
    goes: bool,
    /// Nothing asked for it gets a turn: its agent has let go of it, or a person stopped it.
    over: bool,
    /// It has moved the head.
    moved: bool,
}

/// A skill's run, as it was started.
#[derive(Debug, Clone)]
struct Run {
    /// The ask that started it, which its steps name as their cause.
    id: String,
    /// The line a person asked for it in, if one did.
    asked_by: Option<String>,
    /// A person's stop has ended it: no step of it still goes.
    stopped: bool,
    /// A step of it has moved the head.
    moved: bool,
    /// Why the thinking picked it, for the line it says ([`pai_msgs::MindTalk::WHY`]), and what the pick
    /// knew: a line worded by it is kept no better and goes no later than the pick itself.
    why: Option<Value>,
    withheld: Option<pai_msgs::memory_record::Withheld>,
    forgot_us: Option<u64>,
}

impl Run {
    /// Its line, asked for as a note, gets why the skill was picked. Words written by its author stand
    /// as they are.
    fn tells_why(&self, line: &mut ActRequest) {
        let note =
            line.action.kind == ActionKind::Talk && line.piece.is_none() && line.file().is_none();
        let Some(why) = self.why.clone().filter(|_| note) else {
            return;
        };
        (line.action.args).insert(pai_msgs::MindTalk::WHY.to_owned(), why);
        line.withheld = line.withheld.or(self.withheld);
        line.forgot_us = line.forgot_us.or(self.forgot_us);
    }
}

/// When a person's stop came.
#[derive(Debug, Clone, Copy)]
struct StoppedAt {
    /// When the person asked it (contract 0.122).
    said_us: u64,
    /// When the gate took it.
    at_us: u64,
}

/// A light asked for, and until when it holds.
#[derive(Debug, Clone)]
struct Shown {
    id: String,
    /// False for the lamp's own `off`.
    on: bool,
    colour: String,
    level: u8,
    until_us: u64,
}

/// Remembers `at_us` for `id`, the newest [`SEEN_MOST`].
fn keep(kept: &mut VecDeque<(String, u64)>, id: &str, at_us: u64) {
    kept.retain(|(known, _)| known != id);
    kept.push_back((id.to_owned(), at_us));
    while kept.len() > SEEN_MOST {
        kept.pop_front();
    }
}

fn found(kept: &VecDeque<(String, u64)>, id: &str) -> Option<u64> {
    let mut newest = kept.iter().rev();
    newest
        .find(|(known, _)| known == id)
        .map(|(_, at_us)| *at_us)
}

impl Turns {
    pub fn new() -> Self {
        Self::default()
    }

    /// The person's own light, as `light/state` says it. One they set since the light we last asked is the light there
    /// now: ours is no longer what a `dim`, a `lift` or a move's warm glow goes from (Finn 1 Jan, #13320: a thought's
    /// act drew the yellow of the lamp's words over the blue the person had set since).
    pub fn person_light(&mut self, light: pai_msgs::Light) {
        let light = light.check().is_ok().then_some(light);
        if self.person.is_some() && light != self.person {
            self.shown = None;
        }
        self.person = light;
    }

    /// One request at `now_us`, under `gate`. `verdict` is `pai-call`'s on a
    /// line: `Some(called)` once it said, `None` before.
    pub fn request(
        &mut self,
        request: &ActRequest,
        gate: &Gate,
        verdict: &dyn Fn(&str) -> Option<bool>,
        now_us: u64,
    ) -> Taken {
        // A skill's step is its run's: whoever asked for the run asked for it, and nobody else.
        let step;
        let request = if request.from == ActFrom::Skill {
            let mut runs = self.runs.iter().rev();
            let run = runs.find(|run| request.cause.as_ref() == Some(&run.id));
            if run.is_some_and(|run| run.stopped) && !request.owed() {
                return self.passed_new(request, "held");
            }
            let mut its = ActRequest {
                asked_by: run.and_then(|run| run.asked_by.clone()),
                ..request.clone()
            };
            if its.piece.is_some() {
                // Like asked_by, the line a skill answers belongs to its run.
                its.action.answers = None;
            }
            if let Some(run) = run {
                run.tells_why(&mut its);
            }
            step = its;
            &step
        } else if let Some(task) = request.task {
            // `pai-tasks` hasn't said it: when it was asked for isn't known, so neither is whether a stop has ended it.
            let Some(work) = self.work(task) else {
                return self.passed_new(request, "unknown_work");
            };
            step = ActRequest {
                asked_by: work.asked_by.clone(),
                ..request.clone()
            };
            keep(&mut self.of_work, &request.id, task);
            &step
        } else {
            request
        };
        let action = &request.action;
        // A timer is set by the call `set_timer`, as somebody asks for it: a step has none.
        let nobodys = [ActionKind::Timer, ActionKind::Intention, ActionKind::Search];
        if nobodys.contains(&action.kind) {
            return Taken::Passed("not_ours");
        }
        // A note moves nothing and says nothing aloud: it waits for no turn
        // and no verdict, and no stop or hold keeps it off its page. Nor does
        // a feeling: what shows of it is asked for by itself, and held then.
        if matches!(action.kind, ActionKind::Note | ActionKind::Feel) {
            if self.seen.contains(&request.id) {
                return Taken::Passed("seen");
            }
            self.saw(request);
            return match self.ask(request, now_us) {
                Some(ask) => Taken::Given(ask),
                None => Taken::Passed("empty"),
            };
        }
        // Asked before a person's stop: it goes no further, a person's own
        // app's included (contract 0.57).
        let over = (request.task)
            .is_some_and(|task| self.work(task).is_some_and(|work| work.over || !work.goes));
        if over || (self.stopped_before(request) && !request.owed()) {
            // An agent is told what held it: its work may go on without the robot.
            let agent = request.from == ActFrom::Agent;
            return self.passed_new(request, if agent { "stopped" } else { "held" });
        }
        if let Some(line) = line_of(request).filter(|_| !request.owed()) {
            if self.is_over(line) {
                return self.passed_new(request, "withdrawn");
            }
            self.in_line.retain(|(_, asked)| asked.id != request.id);
            let asked = ActRequest {
                drawn: None,
                piece: None,
                ..request.clone()
            };
            self.in_line.push_back((line.to_owned(), asked));
            while self.in_line.len() > SEEN_MOST {
                self.in_line.pop_front();
            }
        }
        if waits_for_the_lift(request, gate) && !self.seen.contains(&request.id) {
            self.saw(request);
            // It turns to the newest.
            let (older, kept): (Vec<_>, Vec<_>) =
                (self.waiting_verdict.drain(..)).partition(|(waiting, _)| turns_to_a_line(waiting));
            self.waiting_verdict = kept.into();
            (self.passed_over).extend(older.into_iter().map(|(look, _)| (look, "withdrawn")));
            self.waiting_verdict.push_back((request.clone(), now_us));
            return Taken::Waits;
        }
        if let Some(why) = held(request, gate) {
            return self.passed_new(request, why);
        }
        if let Some(taken) = self.renew(request, now_us) {
            return taken;
        }
        if self.seen.contains(&request.id) {
            return Taken::Passed("seen");
        }
        self.saw(request);
        let queues = (a_line(request) || asked_for_once(request)) && !request.warns();
        if queues
            && !self.answers_by_run(request)
            && (!self.lines.is_empty() || self.weighed_first(request))
        {
            self.line_waits(request);
            return Taken::Waits;
        }
        if heard_in(request).is_none() {
            return self.give(request, gate, now_us);
        }
        match settled(request, verdict) {
            Some(settled) => self.give_settled(settled, gate, now_us),
            None => {
                self.waiting_verdict.push_back((request.clone(), now_us));
                Taken::Waits
            }
        }
    }

    /// The act a person asked for that has the ring now; none, nobody's.
    pub fn ring_has(&mut self, lights: Option<Lights>) {
        self.lights = lights;
    }

    /// Whether an act a person asked for keeps the ring from `request`: from a mark in the lamp's words, from an idea of its
    /// own, and from the light for a call the act already answers. What a person asks for since goes, and so does the
    /// light for a newer call, as the head's turn to it does ([`Self::answered_by`]).
    fn ring_is_kept(&self, request: &ActRequest) -> bool {
        let Some(lights) =
            (self.lights.as_ref()).filter(|_| request.action.kind == ActionKind::Light)
        else {
            return false;
        };
        let since = |line: Option<&str>, ended: Option<u64>| {
            let older = ended
                .zip(lights.asked_us)
                .is_some_and(|(its, was)| its <= was);
            line != lights.line.as_deref() && !older
        };
        if request.answers_a_call() {
            let line = request.action.args.get("line").and_then(Value::as_str);
            return !since(line, line.and_then(|line| found(&self.lines_ended, line)));
        }
        let theirs = request.phrase().is_none() && by_a_person(request);
        matches!(request.from, ActFrom::Talk | ActFrom::Thought)
            && !request.owed()
            && !(theirs && since(heard_line(request).as_deref(), self.line_us(request)))
    }

    /// `line` ended at `at_us`.
    pub fn line_ended(&mut self, line: &str, at_us: u64) {
        keep(&mut self.lines_ended, line, at_us);
    }

    /// `line` says a stop, at `said_us`. That is its end where nobody told one: as a reminder comes due, the mind may ask
    /// for a stop in a line of the lamp's own, which no ear heard. What is asked in that line isn't what it stops.
    pub fn line_stops(&mut self, line: &str, said_us: u64) {
        if found(&self.lines_ended, line).is_none() {
            keep(&mut self.lines_ended, line, said_us);
        }
    }

    /// `line` is judged, and whether a computer opened it.
    pub fn line_judged(&mut self, line: &str, by_a_computer: bool) {
        keep(&mut self.computers, line, u64::from(by_a_computer));
    }

    /// A computer is done with `line`, by its withdraw `ask`. False for a line that is somebody else's.
    /// Of one not judged yet nobody knows whose it is, so nothing ends until its verdict says that a
    /// computer opened it ([`Self::line_ends`]).
    pub fn line_over(&mut self, line: &str, ask: &str) -> bool {
        if found(&self.computers, line) == Some(0) {
            return false;
        }
        self.lines_over.retain(|(known, _)| known != line);
        self.lines_over.push_back((line.to_owned(), ask.to_owned()));
        while self.lines_over.len() > SEEN_MOST {
            self.lines_over.pop_front();
        }
        true
    }

    /// `line` ends now, if a computer opened it and is done with it: nothing asked in it gets a turn
    /// from now on, and its skills on the robot are over. The id of the withdraw that said so.
    pub fn line_ends(&mut self, line: &str) -> Option<String> {
        if !self.is_over(line) {
            return None;
        }
        for run in &mut self.runs {
            run.stopped |= run.asked_by.as_deref() == Some(line);
        }
        self.stop_works(|work| work.skill && work.asked_by.as_deref() == Some(line));
        let mut over = self.lines_over.iter();
        over.find(|(known, _)| known == line)
            .map(|(_, ask)| ask.clone())
    }

    fn is_over(&self, line: &str) -> bool {
        let done = self.lines_over.iter().any(|(known, _)| known == line);
        done && found(&self.computers, line) == Some(1)
    }

    /// What was asked in `line`, over or not, each as its asker asked it.
    pub fn asked_in(&self, line: &str) -> Vec<ActRequest> {
        let its = self.in_line.iter().filter(|(of, _)| of == line);
        its.map(|(_, asked)| asked.clone()).collect()
    }

    /// When the person asked for `request`: the end of the line it is for, when that is known.
    fn line_us(&self, request: &ActRequest) -> Option<u64> {
        if let Some(task) = request.task {
            return self.work(task).map(|work| work.asked_us);
        }
        let line = (request.asked_by.as_ref())
            .or(request.action.answers.as_ref())
            .or(request.phrase().map(|when| &when.of))?;
        found(&self.lines_ended, line)
    }

    /// The work `task`, if `pai-tasks` said it.
    fn work(&self, task: u64) -> Option<&Work> {
        self.works.iter().find(|work| work.task == task)
    }

    /// `pai-tasks` said which work there is at `at_us`, on the bus's clock.
    pub fn works_said(&mut self, at_us: u64) {
        self.works_us = self.works_us.max(at_us);
    }

    /// Whether the word that names `request`'s work may still be on its way. Work is said before it is handed over, but
    /// topics have no order between them: only what `pai-tasks` said since this was asked surely names it.
    pub fn work_unsaid(&self, request: &ActRequest) -> bool {
        self.works_us < request.at_us
            && (request.task).is_some_and(|task| self.work(task).is_none())
    }

    /// The work there is, as `pai-tasks` says it now: the numbers of what went and goes no more, for
    /// its acts to end. A number is its store's, so with another store nothing kept holds. What was
    /// marked over here is so until it ends there too: taken up again, it has turns again.
    pub fn works_are(&mut self, said: TasksProgress) -> Vec<u64> {
        let kept = std::mem::take(&mut self.works);
        let same = self.store == said.store_id;
        let over = |task| {
            let mut marked = kept.iter().filter(|kept| kept.goes && kept.over);
            same && marked.any(|kept| kept.task == task)
        };
        let moved = |task| {
            let mut moved = kept.iter().filter(|kept| kept.goes && kept.moved);
            same && moved.any(|kept| kept.task == task)
        };
        let works = said.tasks.into_iter().map(|work| Work {
            task: work.id,
            goes: work.may_act(),
            asked_by: work.cause,
            asked_us: work.line_us,
            skill: work.skill.is_some(),
            over: over(work.id),
            moved: moved(work.id),
        });
        self.works = works.collect();
        self.store = said.store_id;
        // A skill first said after the stop that ends it.
        if let Some(stopped) = self.stopped {
            self.stop_skills(stopped.said_us);
        }
        let goes = |task| same && self.work(task).is_some_and(|work| work.goes);
        let went = kept.iter().filter(|kept| kept.goes && !goes(kept.task));
        went.map(|work| work.task).collect()
    }

    /// Whether a skill that moves the head is under way. Between two of its moves the head has no
    /// turn, and what it does is not over: an idea of the thinking's there would be a twitch in the
    /// middle of a dance.
    fn a_skill_moves(&self) -> bool {
        let run = self.held.get(&Device::Skills);
        let run = run.is_some_and(|run| {
            let mut moved = self.runs.iter().filter(|run| run.moved && !run.stopped);
            moved.any(|moved| moved.id == run.act.id)
        });
        run || (self.works.iter()).any(|work| work.skill && work.goes && !work.over && work.moved)
    }

    /// `request` has the head: the skill it is a move of moves it.
    fn moves_the_head(&mut self, request: &ActRequest) {
        for run in &mut self.runs {
            run.moved |= request.from == ActFrom::Skill && request.cause.as_ref() == Some(&run.id);
        }
        for work in &mut self.works {
            work.moved |= request.task == Some(work.task);
        }
    }

    /// A person's stop ended the act `id`: the work it was for ends with it.
    pub fn stop_work_of(&mut self, id: &str) {
        let task = found(&self.of_work, id);
        self.stop_works(|work| task == Some(work.task));
    }

    fn stop_works(&mut self, ends: impl Fn(&Work) -> bool) {
        for work in &mut self.works {
            if work.goes && !work.over && ends(work) {
                work.over = true;
                self.stopped_works.push(work.task);
            }
        }
    }

    /// A stop said at `said_us` ends the skills on the robot asked for before it.
    fn stop_skills(&mut self, said_us: u64) {
        self.stop_works(|work| work.skill && work.asked_us < said_us);
    }

    /// The works a person's stop ended since last asked, by number.
    pub fn stopped_works(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.stopped_works)
    }

    /// The work `task` is over: nothing asked for it gets a turn from now on.
    pub fn work_over(&mut self, task: u64) {
        for work in &mut self.works {
            work.over |= work.task == task;
        }
    }

    /// The acts of the work `task` that hold a device or wait for one.
    pub fn acts_of(&self, task: u64) -> Vec<String> {
        let its = self.of_work.iter().filter(|(_, of)| *of == task);
        its.map(|(id, _)| id.clone())
            .filter(|id| {
                self.has(id)
                    || self.poses.has(id)
                    || self.following.iter().any(|waits| waits.id == *id)
            })
            .collect()
    }

    /// The work the act `id` is of.
    pub fn task_of(&self, id: &str) -> Option<u64> {
        found(&self.of_work, id)
    }

    /// Whether the act `id` is of the work `task`.
    pub fn is_of(&self, id: &str, task: u64) -> bool {
        self.task_of(id) == Some(task)
    }

    /// The same, of the act `id`, once it was given.
    pub fn asked_us(&self, id: &str) -> Option<u64> {
        found(&self.asked_at, id)
    }

    /// Whether the act `id` has a turn or still waits for one.
    pub fn has(&self, id: &str) -> bool {
        let asked = (self.asked.iter().chain(&self.lines)).chain(&self.remark);
        let asked = asked.chain(&self.idea);
        let judged = self.waiting_verdict.iter().map(|(request, _)| request);
        self.held.values().any(|turn| turn.act.id == id)
            || asked.chain(judged).any(|request| request.id == id)
    }

    /// Whether `request` was asked before the newest stop: by its line's end, or, when that isn't
    /// known, by when the request was made and the stop taken.
    pub fn stopped_before(&self, request: &ActRequest) -> bool {
        self.stopped
            .is_some_and(|stopped| match self.line_us(request) {
                Some(asked) => asked < stopped.said_us,
                None => request.at_us < stopped.at_us,
            })
    }

    /// Whether the newest stop ends `request`, which still waits: it does unless its line is known
    /// to have ended no earlier than the stop.
    pub fn ended_by_stop(&self, request: &ActRequest) -> bool {
        self.stopped
            .is_some_and(|stopped| self.line_us(request).is_none_or(|us| us < stopped.said_us))
    }

    /// Remembers a request's id, so that one said again is taken once.
    fn saw(&mut self, request: &ActRequest) {
        self.seen.push_back(request.id.clone());
        while self.seen.len() > SEEN_MOST {
            self.seen.pop_front();
        }
    }

    /// A request passed over for `why`, unless its id was asked before: that act ends as its part
    /// says, and only a new one ends here.
    fn passed_new(&self, request: &ActRequest, why: &'static str) -> Taken {
        let asked = self.seen.contains(&request.id);
        Taken::Passed(if asked { "seen" } else { why })
    }

    /// A request whose line has its verdict: weighed as what it now is.
    fn give_settled(
        &mut self,
        settled: Result<ActRequest, &'static str>,
        gate: &Gate,
        now_us: u64,
    ) -> Taken {
        match settled {
            Ok(request) => match held(&request, gate) {
                Some(why) => Taken::Passed(why),
                None => self.give(&request, gate, now_us),
            },
            Err(why) => Taken::Passed(why),
        }
    }

    /// A request past its holds and its verdict: its device's turn, or why
    /// not. Whatever else has the head or waits for it from now on, a program's move that waited lets it be.
    fn give(&mut self, request: &ActRequest, gate: &Gate, now_us: u64) -> Taken {
        let taken = self.give_turn(request, gate, now_us);
        let comes = match &taken {
            Taken::Given(_) | Taken::Follows => true,
            Taken::Waits => by_a_person(request),
            _ => false,
        };
        let head = device_of(request.action.kind) == Some(Device::Head);
        if comes && head && request.pose().is_none() {
            let why = if a_programs_move(request) {
                "withdrawn"
            } else {
                "busy"
            };
            self.pass_programs_moves(Some(&request.id), why);
        }
        taken
    }

    fn give_turn(&mut self, request: &ActRequest, gate: &Gate, now_us: u64) -> Taken {
        let action = &request.action;
        let Some(device) = self.turn_for(request) else {
            if self.ring_is_kept(request) {
                return Taken::Passed("busy");
            }
            return match self.ask(request, now_us) {
                Some(ask) => Taken::Given(ask),
                None => Taken::Passed("empty"),
            };
        };
        // Attention asks the head only to turn to someone, and says why.
        if request.from == ActFrom::Attention
            && action.kind == ActionKind::Body
            && !action
                .args
                .get("why")
                .and_then(Value::as_str)
                .is_some_and(|why| ATTENTION_TURNS.contains(&why))
        {
            return Taken::Passed("not_a_turn");
        }
        let pose = drawn_move(request).is_none() && request.pose().is_some();
        if action.kind == ActionKind::Body
            && drawn_move(request).is_none()
            && !pose
            && (body_word(&action.what).is_none() || request.is_no_height())
        {
            return Taken::Passed(if action.what.trim().is_empty() {
                "empty"
            } else {
                "unknown_move"
            });
        }
        if action.kind == ActionKind::Act && !self.library.contains(action.what.trim()) {
            return Taken::Passed("unknown_act");
        }
        if action.kind == ActionKind::Act && self.voice_only.contains(action.what.trim()) {
            return match request.phrase() {
                Some(_) => Taken::Voiced,
                None => Taken::Passed("voice_only"),
            };
        }
        if device == Device::Head && gate.head_leased && gives_way(request) {
            return Taken::Passed("leased");
        }
        if pose {
            return self.pose(request, now_us);
        }
        self.lapse(now_us);
        if device == Device::Head && by_a_person(request) {
            self.pass_older_asked(request);
            // The next step of work under way waits for the newer move's end, and the work goes on.
            let next_step = matches!(request.from, ActFrom::Skill | ActFrom::Agent);
            if !next_step && self.newer_was_asked(request) {
                return Taken::Passed("withdrawn");
            }
        }
        if own_remark(request)
            && let Some(older) = self.remark.take()
        {
            self.passed_over.push((older, "withdrawn"));
        }
        if own_move(request)
            && (self.idea.front()).is_some_and(|older| older.cause != request.cause)
        {
            let older = self.idea.drain(..).map(|older| (older, "withdrawn"));
            self.passed_over.extend(older);
        }
        // The body's look to someone who called has the head: what a person
        // asks waits for its end, as "Hey Lamp, do a dance" does, and so does
        // what the answer to that call is marked with.
        if device == Device::Head && gate.head_reflex && !reflex(request) {
            let waits = waits_out_a_look(request) || self.only_a_look_is_before(request);
            if waits && !gate.head_elsewhere {
                self.following.push_back(request.clone());
                return Taken::Follows;
            }
            return self
                .mark_follows(request)
                .unwrap_or_else(|| self.wait_or_pass(request));
        }
        if device == Device::Voice && self.voice_answers(request) {
            return self.wait_or_pass(request);
        }
        // A device just let go is the first waiting person's, not whoever
        // asks next. An answer to the line the voice answers now has no one
        // to wait for: it is being said.
        let said_now = device == Device::Voice && self.answer.is_some();
        let promised = !said_now
            && !self.held.contains_key(&device)
            && self
                .asked
                .iter()
                .any(|first| device_of(first.action.kind) == Some(device) && !reflex(request));
        if promised || own_move(request) && self.a_skill_moves() {
            return self.wait_or_pass(request);
        }
        if let Some(turn) = self.held.get(&device) {
            if device == Device::BetweenSentences {
                return self.wait_or_pass(request);
            }
            // A move marked in the lamp's words waits out the one marked before it, while they are
            // still being said ([`Self::next_mark`]).
            let same_step = request.cause.is_some()
                && request.cause == turn.act.cause
                && request.source() == turn.source.as_deref();
            // A work's acts name no cause, but the work. Its agent may ask for the next one before the end of the last is
            // read here: it hears that end on the bus as this does, and nobody promises who is first. What a person asked
            // for waits its turn anyway.
            let same_work = request.task.is_some()
                && !by_a_person(request)
                && self.task_of(&turn.act.id) == request.task;
            let same_plan = device == Device::Head
                && request.phrase().is_none()
                && (same_step || same_work)
                && rank_of(request) == turn.rank;
            // A run keeps its own beat: its next move goes as it is asked, and the body lays it over
            // the last one, already on its way home.
            // A computer's newer move is what its program wants now: it takes the last one's place.
            // A paired one's takes any other's too: another computer's, a skill's, the lamp's own. Not
            // what a person asked for, nor a higher rank's. Its moves alone: its next line waits for the last one's end.
            let next_step = same_plan && request.from == ActFrom::Skill
                || device == Device::Head
                    && (request.from == ActFrom::Computer
                        && turn.source.as_deref() == request.source()
                        || paired(request) && !turn.asked && rank_of(request) <= turn.rank);
            // A library act marked in an answer has no asked_by. The look
            // as the line is heard can arrive even before the call verdict.
            // Keep the act for the gate's wait or stop to end (0.346).
            let in_answer =
                turn.act.from == ActFrom::Talk && turn.act.kind == Some(ActionKind::Act);
            let look_follows = device == Device::Head
                && turns_to_a_line(request)
                && (turn.act.asked_by.is_some() || in_answer)
                && !self.answered_by(request, turn);
            if same_plan && !next_step || look_follows {
                if request.from == ActFrom::Attention {
                    self.pass_older_looks();
                }
                self.following.push_back(request.clone());
                return Taken::Follows;
            }
            let instead =
                next_step || device == Device::Head && self.takes_the_place(request, turn);
            if !instead && (!goes_before(request, turn, device) || self.answered_by(request, turn))
            {
                // Turning to who spoke is short, and the lamp's first words come within it: the laugh marked on them
                // waits it out, where it was lost, and a second look too: a call asks for two. A gesture marked
                // before it is finished first as well. The answer's next mark takes its place in the wait.
                let looks = turn.rank == rank(ActFrom::Attention);
                // So does a skill's gesture: its run answers what they just said, and its words begin within that look.
                // And a program's, with nothing else before it.
                let waits = waits_out_a_look(request) || self.only_a_look_is_before(request);
                if looks && device == Device::Head && waits {
                    self.following.push_back(request.clone());
                    return Taken::Follows;
                }
                let waits = looks || self.next_mark(request, turn, device);
                let follows = waits.then(|| self.mark_follows(request)).flatten();
                return follows.unwrap_or_else(|| self.wait_or_pass(request));
            }
            // A higher rank: what waited behind the turn it cuts goes too.
            if device == Device::Head {
                let cut = turn.act.cause.clone();
                self.pass_following("busy");
                self.pass_asked(cut.as_deref(), "busy");
            }
        }
        let Some(mut ask) = self.ask(request, now_us) else {
            return Taken::Passed("empty");
        };
        // Attention's turn to a caller can cut the lamp's own move. By its claim alone the body would
        // keep a program's gesture at a talk's level, or a person's dance, and drop the look, so it
        // says what it takes the place of, as any turn given here does (the laptop team on #12831,
        // 8061082778). Not while a move plays that came another way, which no ask can name: the
        // claims rank the two, as before (Reviewer 4, 8061375493). Nor an app's own move.
        let names_it = !reflex(request) || called(request) && !gate.head_reflex;
        self.say_instead(&mut ask, names_it, gate);
        if device == Device::Head {
            self.moves_the_head(request);
        }
        self.held.insert(
            device,
            Turn {
                source: request.source().map(str::to_owned),
                speech: speech_of(request).map(str::to_owned),
                act: act_of(request, now_us),
                unbroken: request.piece.as_ref().is_some_and(|p| p.unbroken),
                rings: request.rings(),
                rank: rank_of(request),
                asked: by_a_person(request) || reflex(request),
                until_us: now_us.saturating_add(turn_us(request)),
                to_begin_us: begins_later(request),
            },
        );
        Taken::Given(ask)
    }

    /// A pose lies under the moves and takes no turn: it holds until it is taken back, its time is
    /// over, a stop, or another's of its rank or before it.
    fn pose(&mut self, request: &ActRequest, now_us: u64) -> Taken {
        let until_us = now_us.saturating_add(lasts_us(request));
        let (rank, asked_us) = (rank_of(request), self.line_us(request));
        if !(self.poses).hold(request, rank, asked_us, now_us, until_us) {
            return Taken::Passed("busy");
        }
        Taken::Given(Ask::Pose {
            id: request.id.clone(),
        })
    }

    /// What the body is to be told of the pose held, when that is due.
    pub fn pose_due(&mut self, now_us: u64) -> Option<Value> {
        self.poses.due(now_us)
    }

    /// The body didn't hear of the pose.
    pub fn pose_unheard(&mut self) {
        self.poses.unheard();
    }

    /// The poses that ended since last asked, for their ends to be told.
    pub fn poses_over(&mut self) -> Vec<Over> {
        self.poses.over()
    }

    /// The voice says something to a person now, or is about to: an act's sound gives way to it.
    pub fn speaks_to_someone(&self) -> bool {
        let turn = self.held.get(&Device::Voice);
        self.answer.is_some() || turn.is_some_and(|turn| turn.asked)
    }

    /// The voice answers `line`, as it said at `at_us`, or nobody (`voice/now`): told, never asked.
    /// Said again each second, an answer keeps the time it was first told.
    pub fn answering(&mut self, line: Option<(&str, u64)>) {
        let same = |answer: &ActHeld| line.is_some_and(|(line, _)| answer.id == line);
        if self.answer.as_ref().is_some_and(same) {
            return;
        }
        self.answer = line.map(|(line, at_us)| ActHeld {
            id: line.to_owned(),
            from: ActFrom::Talk,
            kind: None,
            asked_by: Some(line.to_owned()),
            cause: None,
            what: None,
            since_us: at_us,
            beat: None,
        });
    }

    /// The names of the acts there are.
    pub fn knows(&mut self, acts: impl Iterator<Item = String>) {
        self.library = acts.collect();
    }

    /// The names of those that are the voice's alone.
    pub fn knows_voiced(&mut self, acts: impl Iterator<Item = String>) {
        self.voice_only = acts.collect();
    }

    /// Whether the act `id` has the head.
    pub fn has_head(&self, id: &str) -> bool {
        let turn = self.held.get(&Device::Head);
        turn.is_some_and(|turn| turn.act.id == id)
    }

    /// A move of the act `id` is under way, so its turn holds, however long the act is. With none it
    /// runs out as any turn does: a script that hangs, or only lights, lets the head go.
    pub fn moves_on(&mut self, id: &str, now_us: u64) {
        let turn = self.held.get_mut(&Device::Head);
        if let Some(turn) = turn.filter(|turn| turn.act.id == id) {
            turn.until_us = now_us.saturating_add(MOVE_HOLDS_US);
        }
    }

    /// The body has begun a move of the act `id`: its beat goes with the act's turn, for as long as that move plays.
    pub fn beats(&mut self, id: &str, beat: Option<pai_msgs::ActBeat>) {
        if let Some(turn) = self.held.get_mut(&Device::Head)
            && turn.act.id == id
        {
            turn.act.beat = beat;
        }
    }

    /// The body plays the move `id` now (`body/now`): a length it was asked with counts from here. A lamp
    /// that is folded stands up first, and a look of 2 s was over before it had begun.
    pub fn began(&mut self, id: &str, now_us: u64) {
        let turn = self.held.get_mut(&Device::Head);
        if let Some(turn) = turn.filter(|turn| turn.act.id == id)
            && let Some(lasts_us) = turn.to_begin_us.take()
        {
            turn.until_us = now_us.saturating_add(lasts_us);
        }
    }

    /// The act `act`, whose turn ran out, moves again: it has the head once more if it is free.
    fn has_again(&mut self, act: &ActRequest, now_us: u64) -> bool {
        self.held
            .entry(Device::Head)
            .or_insert_with(|| Turn {
                source: act.source().map(str::to_owned),
                speech: speech_of(act).map(str::to_owned),
                act: act_of(act, now_us),
                unbroken: false,
                rings: false,
                rank: rank_of(act),
                asked: by_a_person(act),
                until_us: now_us.saturating_add(MOVE_HOLDS_US),
                to_begin_us: None,
            })
            .act
            .id
            == act.id
    }

    /// An ask of the script of `act`: a move goes inside that act's own turn, so
    /// nobody's comes between two of them, and a newer move takes the place of the one before. The gate
    /// and a computer's lease hold it as they hold any other. One that waits is asked again by the act.
    pub fn step(
        &mut self,
        act: &ActRequest,
        request: &ActRequest,
        gate: &Gate,
        now_us: u64,
    ) -> Taken {
        let kind = request.action.kind;
        let move_ = kind == ActionKind::Body;
        if !matches!(
            kind,
            ActionKind::Body | ActionKind::Light | ActionKind::Talk
        ) {
            return Taken::Passed("not_carried");
        }
        if request.action.check().is_err() || !pai_msgs::is_id(&request.id) {
            return Taken::Passed("empty");
        }
        let fits = |drawn: &Drawn| match drawn {
            Drawn::Move(drawn) => move_ && drawn.check().is_ok(),
            Drawn::Light(drawn) => kind == ActionKind::Light && drawn.check().is_ok(),
        };
        if (request.drawn.as_ref()).is_some_and(|drawn| !fits(drawn)) {
            return Taken::Passed("unknown_move");
        }
        // A piece is weighed as its act was: marked in an answer's words, the act has their phrase and no
        // `asked_by`, and its piece alone would read as something nobody asked for.
        let piece = ActRequest {
            when: act.when.clone(),
            ..request.clone()
        };
        if let Some(why) = held(&piece, gate) {
            return Taken::Passed(why);
        }
        // The voice says one thing at a time, and what it says to somebody goes before an act's sound.
        // It takes no turn itself: nobody's words wait for it ([`crate::Act::hush_sounds`]).
        let speaks = self.answer.is_some() || self.held.contains_key(&Device::Voice);
        if kind == ActionKind::Talk && speaks {
            return Taken::Passed("busy");
        }
        // The body's look to someone who called has the head: a move of what a person asked for waits
        // for its end, as the ask itself does ([`Self::give`]), and so does one of an act marked in the answer.
        if move_ && gate.head_reflex {
            return match by_a_person(act) || act.phrase().is_some() {
                true => Taken::Waits,
                false => Taken::Passed("busy"),
            };
        }
        if move_ && gate.head_leased && gives_way(request) {
            return Taken::Passed("leased");
        }
        if move_ && !self.has_again(act, now_us) {
            return Taken::Passed("busy");
        }
        if !self.seen.contains(&request.id) {
            self.saw(request);
        } else if kind != ActionKind::Light {
            return Taken::Passed("seen");
        }
        if kind == ActionKind::Talk {
            let own = request.action.args.get(pai_msgs::OwnSound::ARG);
            let Ok(own) = own.map(pai_msgs::OwnSound::deserialize).transpose() else {
                return Taken::Passed("empty");
            };
            return Taken::Given(Ask::Sound {
                id: request.id.clone(),
                cause: request.cause.clone(),
                words: request.action.what.trim().to_owned(),
                own,
                made: false,
                priority: claim_of(request),
            });
        }
        let Some(mut ask) = self.ask(request, now_us) else {
            return Taken::Passed(if move_ { "unknown_move" } else { "empty" });
        };
        self.say_instead(&mut ask, true, gate);
        if let Ask::Light {
            lasts_us, pixels, ..
        } = &mut ask
        {
            let args = &request.action.args;
            *pixels = args.get("pixels").cloned();
            // One that says no end is the act's until it ends, and is asked again while it goes on.
            let says = args.get("lasts_ms").and_then(Value::as_u64);
            let most = pai_msgs::Claim::MOST_US;
            *lasts_us = says.map_or(most, |ms| ms.saturating_mul(1_000).clamp(1, most));
        }
        Taken::Given(ask)
    }

    /// More words came of the talk `id`, whose turn it is: it holds the voice on.
    pub fn talks_on(&mut self, id: &str, now_us: u64, unbroken: bool) {
        for device in [Device::Voice, Device::BetweenSentences] {
            if let Some(turn) = self.held.get_mut(&device)
                && turn.act.id == id
            {
                turn.unbroken |= unbroken;
                turn.until_us = now_us.saturating_add(holds_us(ActionKind::Talk));
                break;
            }
        }
    }

    /// Keep the grant of what is being said while what goes between two of its sentences is prepared: an answer lets in
    /// a part and what somebody asked for, anything else what somebody set to sound at its time.
    /// Only the speaker knows which sentence can finish before it sounds.
    fn turn_for(&self, request: &ActRequest) -> Option<Device> {
        if request.warns() {
            return Some(Device::Warning);
        }
        let says = self.held.get(&Device::Voice);
        if request.from == ActFrom::Talk
            && request.rings()
            && !self.answer_owed
            && self.answer.is_none()
            && says.is_some_and(|turn| !turn.unbroken && !turn.rings)
        {
            return Some(Device::BetweenSentences);
        }
        if request.action.kind == ActionKind::Talk
            && request.action.answers.is_none()
            && !self.answer_owed
            && let Some(answer) = &self.answer
            && (request.from == ActFrom::Part
                || request.asked_by.as_ref().is_some_and(|by| *by != answer.id))
            && let Some(turn) = self.held.get(&Device::Voice)
            && !turn.unbroken
            && turn.act.from == ActFrom::Talk
            && turn.act.asked_by.as_ref() == Some(&answer.id)
        {
            return Some(Device::BetweenSentences);
        }
        device_of(request.action.kind)
    }

    /// A skill's own words can be part of the answer. Only the recorded
    /// run supplies its line here, after the run itself was admitted.
    fn answers_by_run(&self, request: &ActRequest) -> bool {
        request.from == ActFrom::Skill
            && request.piece.is_some()
            && self
                .answer
                .as_ref()
                .is_some_and(|answer| request.asked_by.as_ref() == Some(&answer.id))
    }

    /// Whether the voice answers a person now, so that `request` has to wait or be let go. Not for a
    /// talk that answers that very line, which the talker takes as said.
    fn voice_answers(&self, request: &ActRequest) -> bool {
        // Reserve the next sentence break for what the person set. The talk
        // can word it now. Only the speaker knows when that sentence was heard.
        if self.held.contains_key(&Device::BetweenSentences) {
            return true;
        }
        if request.from == ActFrom::Talk
            && request.rings()
            && !self.held.contains_key(&Device::Voice)
        {
            return self.answer_owed;
        }
        self.answer
            .as_ref()
            .is_some_and(|answer| request.action.answers.as_ref() != Some(&answer.id))
            && !self.answers_by_run(request)
    }

    /// Which move a new one takes the place of, for the body to check against what really plays:
    /// the last one sent whose end isn't told, else the one the body says plays, else none
    /// (`Some(None)`). None at all while a move plays that a sender asked of the body itself, as the
    /// talker and the skills still do: no turn was given for it, so the claims rank the two.
    fn instead_of(&self, gate: &Gate) -> Option<Option<String>> {
        let plays = gate.head_plays.as_ref();
        if plays.is_some_and(|id| !self.seen.contains(id)) {
            return None;
        }
        Some(self.sent.as_ref().or(plays).cloned())
    }

    /// Says in a move's ask what it takes the place of, for one that has a `turn` of its own, and
    /// remembers it as the last one sent.
    fn say_instead(&mut self, ask: &mut Ask, turn: bool, gate: &Gate) {
        if let Ask::Move { id, instead, .. } = ask {
            *instead = turn.then(|| self.instead_of(gate)).flatten();
            self.sent = Some(id.clone());
        }
    }

    /// A request whose device isn't free for it: what a person asked for waits
    /// its turn, the lamp's own remark and the thinking's own moves wait behind
    /// that, and anything else of its own is passed over.
    fn wait_or_pass(&mut self, request: &ActRequest) -> Taken {
        // A mark goes with its phrase, and is never asked for.
        if request.phrase().is_none() && by_a_person(request) {
            self.asked.push_back(request.clone());
            return Taken::Waits;
        }
        if a_line(request) || asked_for_once(request) {
            self.line_waits(request);
            return Taken::Waits;
        }
        if own_remark(request) {
            self.remark = Some(request.clone());
            return Taken::Waits;
        }
        if own_move(request) {
            self.idea.push_back(request.clone());
            return Taken::Waits;
        }
        Taken::Passed("busy")
    }

    /// Whether nobody is spoken to, and nothing a person asked for waits for the voice.
    fn voice_is_free(&self) -> bool {
        let voice = |act: &ActRequest| device_of(act.action.kind) == Some(Device::Voice);
        self.answer.is_none()
            && !self.held.contains_key(&Device::Voice)
            && !self.held.contains_key(&Device::BetweenSentences)
            && !self.asked.iter().any(voice)
    }

    /// The skills' lines, and what somebody asked to be told once: each whose time to begin is over is passed over, and
    /// the first of the others is given once the voice is free for it.
    fn lines_next(&mut self, gate: &Gate, now_us: u64) -> Vec<(Option<ActRequest>, Taken)> {
        let late = |line: &ActRequest| begins_by_us(line).is_some_and(|by_us| by_us <= now_us);
        let (over, kept): (Vec<_>, Vec<_>) = self.lines.drain(..).partition(late);
        self.lines = kept.into();
        let over = over.into_iter();
        let mut done: Vec<_> = (over.map(|line| (Some(line), Taken::Passed("late")))).collect();
        let next = if self.voice_is_free() {
            (!self.lines.is_empty()).then_some(0)
        } else {
            // What fitted may fit no more by the time the voice is free.
            self.weighed.take_if(|(_, fits)| fits.is_some());
            let may_speak = |line: &ActRequest| {
                self.turn_for(line) == Some(Device::BetweenSentences)
                    || (!self.held.contains_key(&Device::Voice) && self.answers_by_run(line))
            };
            (!self.held.contains_key(&Device::BetweenSentences))
                .then(|| self.lines.iter().position(may_speak))
                .flatten()
        };
        let Some((at, line)) = next.and_then(|at| Some((at, self.lines.get(at)?.clone()))) else {
            return done;
        };
        let mut why = held(&line, gate);
        if why.is_none() && self.weighed_first(&line) {
            match &self.weighed {
                Some((id, Some(fits))) if *id == line.id => {
                    why = match fits {
                        LineFit::Fits => None,
                        LineFit::OthersTalk => Some(OTHERS_TALK),
                        LineFit::Unknown => Some("held"),
                    };
                }
                // The answer to this one, or to one that is gone, is to come.
                Some((_, None)) => return done,
                _ => {
                    self.weighed = Some((line.id.clone(), None));
                    let ask = Ask::Fits {
                        id: line.id.clone(),
                        words: line
                            .piece
                            .as_ref()
                            .filter(|_| {
                                line.action.args.get(ActRequest::PRIVATE_READ)
                                    != Some(&serde_json::Value::Bool(true))
                            })
                            .map_or_else(String::new, |piece| piece.text.clone()),
                    };
                    done.push((None, Taken::Given(ask)));
                    return done;
                }
            }
        }
        self.lines.remove(at);
        self.weighed.take_if(|(id, _)| *id == line.id);
        let taken = match why {
            Some(why) => Taken::Passed(why),
            None => self.give(&line, gate, now_us),
        };
        done.push((Some(line), taken));
        done
    }

    /// Whether `line` goes through the question the lamp's own remarks do (contract 0.394): two people who talk with
    /// each other aren't broken into for what can wait. One with words of its own, of a skill's run that is known to be
    /// nobody's: a job's late answer names no run, and somebody may wait for it. Not one that goes first, for safety.
    /// What a skill has the lamp word itself `pai-mind` weighs as it words it.
    fn weighed_first(&self, line: &ActRequest) -> bool {
        let of_nobody = |run: &Run| run.asked_by.is_none() && line.cause.as_ref() == Some(&run.id);
        line.from == ActFrom::Skill
            && line.piece.is_some()
            && a_line(line)
            && !line.goes_first()
            && self.runs.iter().any(of_nobody)
    }

    /// `pai-mind` has said whether the line `id` fits now. An unanswered check leaves it unsaid.
    pub fn fits(&mut self, id: &str, fits: Option<bool>) {
        if let Some((asked, answer)) = &mut self.weighed
            && asked == id
        {
            *answer = Some(match fits {
                Some(true) => LineFit::Fits,
                Some(false) => LineFit::OthersTalk,
                None => LineFit::Unknown,
            });
        }
    }

    /// A skill's line waits behind those asked before it; one that goes first, behind such ones alone.
    fn line_waits(&mut self, line: &ActRequest) {
        // The thinking began anew and asks for the same again: nobody is left who would strike the older one off.
        let wish = |request: &ActRequest| {
            (request.action.args.get(pai_msgs::MindTalk::ASKED).cloned())
                .filter(|_| asked_for_once(request))
        };
        if let Some(asked) = wish(line)
            && let Some(older) =
                (self.lines.iter_mut()).find(|older| wish(older).as_ref() == Some(&asked))
        {
            let older = std::mem::replace(older, line.clone());
            self.passed_over.push((older, "withdrawn"));
            return;
        }
        let ahead = match line.goes_first() {
            true => self
                .lines
                .iter()
                .take_while(|line| line.goes_first())
                .count(),
            false => self.lines.len(),
        };
        self.lines.insert(ahead, line.clone());
    }

    /// The lamp's own remark, once the voice is free for it and no skill's line waits: given, or passed over if a
    /// hold keeps it now.
    fn remark_next(&mut self, gate: &Gate, now_us: u64) -> Option<(Option<ActRequest>, Taken)> {
        if !self.voice_is_free() || !self.lines.is_empty() {
            return None;
        }
        let request = self.remark.take()?;
        let taken = match held(&request, gate) {
            Some(why) => Taken::Passed(why),
            None => self.give(&request, gate, now_us),
        };
        Some((Some(request), taken))
    }

    /// The thinking's own moves, once the head is free and nothing else waits for it: the first is
    /// given, and the rest of its step follow it. Passed over if a hold keeps them now.
    fn idea_next(&mut self, gate: &Gate, now_us: u64) -> Vec<(Option<ActRequest>, Taken)> {
        let head = |act: &ActRequest| device_of(act.action.kind) == Some(Device::Head);
        if gate.head_reflex
            || self.held.contains_key(&Device::Head)
            || self.following.iter().chain(&self.asked).any(head)
            || self.a_skill_moves()
        {
            return Vec::new();
        }
        let mut done = Vec::new();
        for request in std::mem::take(&mut self.idea) {
            let taken = match held(&request, gate) {
                Some(why) => Taken::Passed(why),
                None if gate.head_leased => Taken::Passed("leased"),
                None => self.give(&request, gate, now_us),
            };
            done.push((Some(request), taken));
        }
        done
    }

    /// What a person asked for whose device is now free, in the order it
    /// came: given, or passed over if a hold now keeps it.
    fn asked_next(&mut self, gate: &Gate, now_us: u64) -> Vec<(Option<ActRequest>, Taken)> {
        let mut done = Vec::new();
        for request in std::mem::take(&mut self.asked) {
            let device = self.turn_for(&request);
            let taken = |device: Device| {
                self.held.contains_key(&device)
                    || (device == Device::Head && gate.head_reflex)
                    || (device == Device::Voice && self.voice_answers(&request))
            };
            if device.is_some_and(taken) {
                self.asked.push_back(request);
                continue;
            }
            // `asked` holds only those still waiting before this one, each for
            // another device, so this one is the first for its own.
            let taken = match held(&request, gate) {
                Some(why) => Taken::Passed(why),
                None => self.give(&request, gate, now_us),
            };
            done.push((Some(request), taken));
        }
        done
    }

    /// What a thought's talk carried (`moves`, `light` and its `level`,
    /// contract 0.97), as acts of the step's own, when the talk is passed
    /// over for `why`: the talker never sees it, so nothing else would play
    /// them. Each takes its own turn under its own holds: a muted lamp still
    /// nods, and one told to stop doesn't. None for a talk asked again, nor for
    /// a remark a newer one took the place of.
    pub fn left_of(&self, talk: &ActRequest, why: &str) -> Vec<ActRequest> {
        let given = self.held.values().any(|turn| turn.act.id == talk.id);
        if talk.action.kind != ActionKind::Talk || matches!(why, "seen" | "withdrawn") || given {
            return Vec::new();
        }
        let args = &talk.action.args;
        let act = |id: String, kind, what: &Value| {
            let mut act = talk.clone();
            act.id = id;
            act.action.kind = kind;
            act.action.what = what.as_str()?.to_owned();
            act.action.answers = None;
            act.action.args = Default::default();
            // The step's own idea of what goes with its words.
            act.asked_by = None;
            Some(act)
        };
        let moves = args.get("moves").and_then(Value::as_array);
        let mut acts: Vec<ActRequest> = moves
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(n, what)| {
                let kind = match body_word(what.as_str()?) {
                    Some(_) => ActionKind::Body,
                    None => ActionKind::Act,
                };
                act(format!("{}-m{}", talk.id, n + 1), kind, what)
            })
            .collect();
        if let Some(mut light) = args
            .get("light")
            .and_then(|what| act(format!("{}-light", talk.id), ActionKind::Light, what))
        {
            if let Some(level) = args.get("level") {
                light.action.args.insert("level".into(), level.clone());
            }
            acts.push(light);
        }
        acts.retain(|act| act.check().is_ok());
        acts
    }

    /// The same id again while its turn holds: the turn's claim renewed, and
    /// a light asked again under that id, so the ring keeps one ask and cuts
    /// nothing. None when it isn't a renewal.
    fn renew(&mut self, request: &ActRequest, now_us: u64) -> Option<Taken> {
        let kind = request.action.kind;
        if kind == ActionKind::Light {
            let seen = self.seen.contains(&request.id);
            return seen.then(|| match self.ring_is_kept(request) {
                true => Taken::Passed("seen"),
                false => Taken::Renewed(self.ask(request, now_us)),
            });
        }
        let device = device_of(kind)?;
        if request.pose().is_some() {
            let until = now_us.saturating_add(lasts_us(request));
            return (self.poses.renew(request, until)).then_some(Taken::Renewed(None));
        }
        let turn = self
            .held
            .get_mut(&device)
            .filter(|turn| turn.act.id == request.id && turn.until_us > now_us)?;
        let lasts_us = match turn.to_begin_us {
            Some(_) => turn_us(request),
            None => lasts_us(request),
        };
        turn.until_us = now_us.saturating_add(lasts_us);
        Some(Taken::Renewed(None))
    }

    /// The body refused the last move sent for another ask's, which it names (`by_ask`): that one still
    /// has the head there, played or waiting for the lamp to stand up, so it is what the next move
    /// takes the place of.
    pub fn refused(&mut self, end: &RobotOutcome) {
        let last = self.sent.as_ref() == Some(&end.ask);
        let there = end
            .by_ask
            .as_ref()
            .filter(|there| self.seen.contains(there));
        if last && end.who == Actor::Body && end.outcome == Went::Dropped && there.is_some() {
            self.sent = there.cloned();
        }
    }

    /// An act ended (`act/progress` names its id, and how it went), at
    /// `now_us`: its device is free. A move that didn't end done (cut,
    /// dropped, failed) ends its step's plan, so what waited after it is
    /// passed over; one that did lets the next go. Returns the next move to
    /// send, if any.
    pub fn outcome(&mut self, id: &str, went: &Went, gate: &Gate, now_us: u64) -> Option<Ask> {
        self.sent.take_if(|sent| *sent == id);
        let device = self
            .held
            .iter()
            .find_map(|(device, turn)| (turn.act.id == id).then_some(*device))?;
        let ended = self.held.remove(&device);
        if device != Device::Head {
            return None;
        }
        if !matches!(went, Went::Did) {
            self.pass_following("before_ended");
            self.pass_asked(
                ended.and_then(|turn| turn.act.cause).as_deref(),
                "before_ended",
            );
            return None;
        }
        self.next_move(gate, now_us)
    }

    /// The step's later moves passed over since last asked, each with its
    /// code (`busy`, `before_ended`, or the hold's), to be told on
    /// `act/turns`.
    pub fn passed_over(&mut self) -> Vec<(ActRequest, &'static str)> {
        std::mem::take(&mut self.passed_over)
    }

    /// A turn to someone still waiting, now that attention asks a newer one:
    /// the newer says who the lamp attends to, and a look goes to whoever that
    /// is as it plays. Kept, they lined up behind each other: on the main test
    /// lamp 882 looks in 28 minutes, half of them over 45 s after they were
    /// asked, and a person's call behind them all (tests-9674 on #12831, 24 Dec).
    fn pass_older_looks(&mut self) {
        let (older, kept): (Vec<_>, Vec<_>) = self
            .following
            .drain(..)
            .partition(|waiting| waiting.from == ActFrom::Attention);
        self.following = kept.into();
        self.passed_over
            .extend(older.into_iter().map(|request| (request, "withdrawn")));
    }

    fn pass_following(&mut self, why: &'static str) {
        let following = std::mem::take(&mut self.following);
        self.passed_over
            .extend(following.into_iter().map(|request| (request, why)));
    }

    /// Whether `request` is a program's move with nothing before it but a look to somebody: it waits for that one's end.
    /// Its own older move that waits there gives it its place, as one that plays does.
    fn only_a_look_is_before(&self, request: &ActRequest) -> bool {
        let head = |act: &ActRequest| device_of(act.action.kind) == Some(Device::Head);
        let gives_place = |older: &ActRequest| {
            a_programs_move(older) && (older.source() == request.source() || paired(request))
        };
        let turn = self.held.get(&Device::Head);
        a_programs_move(request)
            && turn.is_none_or(|turn| turn.act.from == ActFrom::Attention)
            && self.following.iter().all(gives_place)
            && !self.asked.iter().any(head)
    }

    /// The programs' moves that wait for a look's end go no further, but `newer`.
    fn pass_programs_moves(&mut self, newer: Option<&str>, why: &'static str) {
        let goes = |waits: &ActRequest| a_programs_move(waits) && newer != Some(&*waits.id);
        let (over, kept): (Vec<_>, Vec<_>) = self.following.drain(..).partition(goes);
        self.following = kept.into();
        (self.passed_over).extend(over.into_iter().map(|request| (request, why)));
    }

    /// Whether `request` is the next mark of the speech whose mark has the `device`: a living thing
    /// finishes its nod, then tilts its head. An act asked for with the tool has no mark, so none waits
    /// for it so, nor goes before one that waits.
    fn next_mark(&self, request: &ActRequest, turn: &Turn, device: Device) -> bool {
        let asked =
            |act: &ActRequest| act.phrase().is_none() && device_of(act.action.kind) == Some(device);
        let speech = speech_of(request);
        speech.is_some()
            && speech == turn.speech.as_deref()
            && !self.asked.iter().chain(&self.following).any(asked)
    }

    /// A move marked in words that waits for the head to be free, in the place of an older mark of the
    /// same words; none for one marked in no words, or while another speech's mark waits.
    fn mark_follows(&mut self, request: &ActRequest) -> Option<Taken> {
        self.pass_older_mark(speech_of(request)?);
        let alone = (self.following.iter()).all(|waits| waits.phrase().is_none());
        alone.then(|| {
            self.following.push_back(request.clone());
            Taken::Follows
        })
    }

    /// The mark of `speech` that still waits, now that the voice is at a newer one.
    fn pass_older_mark(&mut self, speech: &str) {
        let (older, kept): (Vec<_>, Vec<_>) =
            (self.following.drain(..)).partition(|waiting| speech_of(waiting) == Some(speech));
        self.following = kept.into();
        (self.passed_over).extend(older.into_iter().map(|request| (request, "withdrawn")));
    }

    /// Whether a move a person asks for takes the place of the one they asked for before, which has
    /// the head: people change their minds. Newer is the line that ended later, whichever ask came
    /// first; with either unknown it waits. Moves of one line are one plan, and go in order. A skill's
    /// step counts by the line its run was asked in, so an older dance takes nothing back.
    fn takes_the_place(&self, request: &ActRequest, turn: &Turn) -> bool {
        let older = turn.act.asked_by.as_ref();
        let older = older.and_then(|line| found(&self.lines_ended, line));
        by_a_person(request) && older.is_some_and(|older| self.line_us(request) > Some(older))
    }

    /// Whether a turn to who called is for a call no newer than what a person asked for that has the
    /// head: they were heard, and what plays is the answer. A move of the lamp's own, in its words to
    /// that call too, is no such answer.
    fn answered_by(&self, look: &ActRequest, turn: &Turn) -> bool {
        let line = look.action.args.get("line").and_then(Value::as_str);
        called(look)
            && turn.asked
            && line.is_some_and(|line| {
                let asked = found(&self.asked_at, &turn.act.id);
                turn.act.asked_by.as_deref() == Some(line)
                    || (found(&self.lines_ended, line).zip(asked))
                        .is_some_and(|(called, asked)| called <= asked)
            })
    }

    /// Whether a person has since asked for another move, which plays or waits: one asked for in an
    /// older line, come late, is not what they want now.
    fn newer_was_asked(&self, request: &ActRequest) -> bool {
        let Some(asked) = self.line_us(request) else {
            return false;
        };
        let line = |act: &ActHeld| {
            let line = act.asked_by.as_ref()?;
            found(&self.lines_ended, line)
        };
        let plays = self.held.get(&Device::Head);
        plays.and_then(|turn| line(&turn.act)) > Some(asked)
            || self.asked.iter().any(|waits| {
                device_of(waits.action.kind) == Some(Device::Head)
                    && by_a_person(waits)
                    && self.line_us(waits) > Some(asked)
            })
    }

    /// The moves asked for in an older line, still waiting now that a person asks for this one.
    fn pass_older_asked(&mut self, newer: &ActRequest) {
        let Some(asked) = self.line_us(newer) else {
            return;
        };
        let (older, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.asked)
            .into_iter()
            .partition(|request| {
                device_of(request.action.kind) == Some(Device::Head)
                    && self.line_us(request).is_some_and(|line| line < asked)
            });
        self.asked = kept.into();
        self.passed_over
            .extend(older.into_iter().map(|request| (request, "withdrawn")));
    }

    /// The moves a person asked for in one line, or one step, are one plan:
    /// "look left, then nod". One of `cause` ended early, so those of it still
    /// waiting go no further.
    fn pass_asked(&mut self, cause: Option<&str>, why: &'static str) {
        let Some(cause) = cause else {
            return;
        };
        let (ended, kept): (Vec<_>, Vec<_>) = self.asked.drain(..).partition(|request| {
            device_of(request.action.kind) == Some(Device::Head)
                && request.cause.as_deref() == Some(cause)
        });
        self.asked = kept.into();
        self.passed_over
            .extend(ended.into_iter().map(|request| (request, why)));
    }

    /// At `now_us`: turns past their claim let go; each talk whose verdict
    /// came, or whose wait ran out, decided; a turn that waits for the hold
    /// given once it lifts; and the head's next waiting move
    /// sent if its turn lapsed. Returns each, with the request it answers
    /// when it was one that waited.
    pub fn poll(
        &mut self,
        gate: &Gate,
        verdict: &dyn Fn(&str) -> Option<bool>,
        now_us: u64,
    ) -> Vec<(Option<ActRequest>, Taken)> {
        let mut done = Vec::new();
        let waiting = std::mem::take(&mut self.waiting_verdict);
        for (request, since) in waiting {
            // Never judged is not called.
            let late = now_us.saturating_sub(since) >= VERDICT_WITHIN_US;
            if !late && waits_for_the_lift(&request, gate) {
                self.waiting_verdict.push_back((request, since));
                continue;
            }
            let by = |line: &str| pai_ipc::start_asks::a_persons(verdict(line), since, now_us);
            let Some(settled) = settled(&request, &by) else {
                self.waiting_verdict.push_back((request, since));
                continue;
            };
            let taken = self.give_settled(settled, gate, now_us);
            done.push((Some(request), taken));
        }
        self.lapse(now_us);
        // A step's next move goes as its last one ends ([`Self::outcome`]), or
        // here: when that one's turn lapsed, or the body looked to a caller.
        let head_free = !self.held.contains_key(&Device::Head);
        if head_free && let Some(ask) = self.next_move(gate, now_us) {
            done.push((None, Taken::Given(ask)));
        }
        done.extend(self.asked_next(gate, now_us));
        done.extend(self.lines_next(gate, now_us));
        done.extend(self.remark_next(gate, now_us));
        done.extend(self.idea_next(gate, now_us));
        done
    }

    /// A person's stop, asked at `said_us` and taken at `at_us`: every turn ends, as
    /// every part ends what it has under way, and nothing waits on: a step's later moves, what a
    /// person asked for and the talks waiting for a verdict are returned, to be passed over as
    /// `held` (the gate holds `all` just after a stop). A request made before the stop gets no turn
    /// after it. **What a person asked for in a line that ended no earlier than `said_us` stays**
    /// (contract 0.122): the model judges a stop about a second after its words, and what was asked
    /// meanwhile isn't what they stopped. The work whose act it ends is over too, and so is a skill
    /// on the robot ([`Self::stopped_works`]); work with nothing on the robot goes on.
    pub fn stop(&mut self, said_us: u64, at_us: u64) -> Vec<ActRequest> {
        let (cut, waited) = self.end_all(said_us, at_us);
        for id in cut {
            self.stop_work_of(&id);
        }
        waited
    }

    /// A person's "wait" (contract 0.346): as [`Self::stop`], but work for an agent goes on.
    pub fn wait(&mut self, said_us: u64, at_us: u64) -> Vec<ActRequest> {
        self.end_all(said_us, at_us).1
    }

    /// Ends what a person stopped: the acts that were cut, by id, and the requests that waited.
    fn end_all(&mut self, said_us: u64, at_us: u64) -> (Vec<String>, Vec<ActRequest>) {
        let was = self.stopped.unwrap_or(StoppedAt { said_us, at_us });
        let stopped = StoppedAt {
            said_us: was.said_us.max(said_us),
            at_us: was.at_us.max(at_us),
        };
        self.stopped = Some(stopped);
        let (asked_at, lines_ended) = (&self.asked_at, &self.lines_ended);
        let stays = |id: &str| found(asked_at, id).is_some_and(|us| us >= stopped.said_us);
        // When its line ended may be known only since it was given: a line of the lamp's own has no end before the
        // stop it asks for.
        let turn_stays = |act: &ActHeld| {
            let line = act.asked_by.as_deref();
            let ended = line.and_then(|line| found(lines_ended, line));
            stays(&act.id) || ended.is_some_and(|us| us >= stopped.said_us)
        };
        let cut = self.held.values().filter(|turn| !turn_stays(&turn.act));
        let mut cut: Vec<_> = cut.map(|turn| turn.act.id.clone()).collect();
        cut.extend(self.poses.stop(stopped.said_us));
        self.held.retain(|_, turn| turn_stays(&turn.act));
        for run in &mut self.runs {
            run.stopped |= !stays(&run.id);
        }
        self.shown.take_if(|shown| !stays(&shown.id));
        let mut waited = Vec::new();
        for request in std::mem::take(&mut self.following) {
            if self.ended_by_stop(&request) {
                waited.push(request);
            } else {
                self.following.push_back(request);
            }
        }
        for request in std::mem::take(&mut self.asked) {
            if self.ended_by_stop(&request) {
                waited.push(request);
            } else {
                self.asked.push_back(request);
            }
        }
        for (request, since_us) in std::mem::take(&mut self.waiting_verdict) {
            if self.ended_by_stop(&request) {
                waited.push(request);
            } else {
                self.waiting_verdict.push_back((request, since_us));
            }
        }
        waited.extend(self.remark.take());
        waited.extend(self.idea.drain(..));
        self.stop_skills(stopped.said_us);
        (cut, waited)
    }

    /// The act `id` is no longer wanted by `from`, who asked it. Only its own
    /// asker takes an act back.
    pub fn withdraw(&mut self, id: &str, from: ActFrom) -> Withdrawn {
        let its = |request: &ActRequest| request.id == id && request.from == from;
        let waited = if let Some(at) = self.following.iter().position(its) {
            self.following.remove(at)
        } else if let Some(at) = self.asked.iter().position(its) {
            self.asked.remove(at)
        } else if let Some(at) = self.lines.iter().position(its) {
            self.lines.remove(at)
        } else if self.remark.as_ref().is_some_and(its) {
            self.remark.take()
        } else if let Some(at) = self.idea.iter().position(its) {
            self.idea.remove(at)
        } else if let Some(at) = self.waiting_verdict.iter().position(|(r, _)| its(r)) {
            self.waiting_verdict.remove(at).map(|(request, _)| request)
        } else {
            None
        };
        if let Some(request) = waited {
            return Withdrawn::Waited(Box::new(request));
        }
        if self.poses.withdraw(id, from) {
            return Withdrawn::Posed;
        }
        self.held
            .iter()
            .find(|(_, turn)| turn.act.id == id && turn.act.from == from)
            .map_or(Withdrawn::Over, |(device, _)| Withdrawn::Holds(*device))
    }

    /// The speech `of` was cut: a move marked in it that still waits goes no further, or the lamp would laugh after it was
    /// interrupted.
    pub fn speech_cut(&mut self, of: &str) {
        let marked = |request: &ActRequest| request.phrase().is_some_and(|when| when.of == of);
        let (cut, kept): (Vec<_>, Vec<_>) = self.following.drain(..).partition(marked);
        self.following = kept.into();
        self.passed_over
            .extend(cut.into_iter().map(|request| (request, "speech_over")));
    }

    /// The speech `of` was said to its end: its mark that still waits out the one before it goes on, as
    /// the last the words said the body does ("Ooh, party lights! [light_show] Here they come!"). Only
    /// the newest waits ([`Self::pass_older_mark`]). An act of the library outlasts a short answer, 9 s
    /// beside 5: let go here, the party light somebody asked for never came, nor a made-up move's second
    /// step (Finn, 2 Jan, #13315). Behind a move that came another way (`other_plays`, the body's word),
    /// which may be long, it ends with its words.
    pub fn speech_said(&mut self, of: &str, other_plays: bool) {
        if other_plays {
            self.speech_cut(of);
        }
    }

    /// The act `request` waits behind: the last one waiting before it for its
    /// device, or the one that holds it.
    pub fn ahead_of(&self, request: &ActRequest) -> Option<String> {
        let device = device_of(request.action.kind)?;
        let waiting = if device == Device::Head {
            self.following.iter().chain(&self.asked)
        } else {
            // No step's later moves wait for another device.
            self.asked.iter().chain(&self.following)
        };
        (waiting.chain(&self.lines).chain(&self.remark))
            .chain(&self.idea)
            .take_while(|other| other.id != request.id)
            .filter(|other| device_of(other.action.kind) == Some(device))
            .last()
            .map(|other| other.id.clone())
            .or_else(|| self.held.get(&device).map(|turn| turn.act.id.clone()))
    }

    /// What holds each device now, and what waits for it, the next first
    /// (`act/now`). A talk or an act still waiting for its line's verdict is
    /// in no queue yet.
    pub fn now(&self) -> ActNow {
        let queue = |device: Device| {
            let waits = self.following.iter().chain(&self.asked);
            let waits = (waits.chain(&self.lines).chain(&self.remark)).chain(&self.idea);
            ActQueue {
                now: self.held.get(&device).map(|turn| turn.act.clone()),
                waiting: waits
                    .filter(|request| device_of(request.action.kind) == Some(device))
                    .map(|request| act_of(request, request.at_us))
                    .collect(),
            }
        };
        let mut voice = queue(Device::Voice);
        if let Some(answer) = &self.answer {
            // A scheduled call may be getting its words for the next break.
            // Keep its grant visible until its own outcome arrives.
            if let Some(held) = voice.now.take()
                && held.asked_by.as_ref() != Some(&answer.id)
            {
                voice.waiting.insert(0, held);
            }
            voice.now = Some(answer.clone());
        }
        if let Some(grant) = self.held.get(&Device::BetweenSentences) {
            if voice.now.is_some() {
                voice.waiting.insert(0, grant.act.clone());
            } else {
                voice.now = Some(grant.act.clone());
            }
        }
        if let Some(warning) = self.held.get(&Device::Warning)
            && let Some(under_it) = voice.now.replace(warning.act.clone())
        {
            voice.waiting.insert(0, under_it);
        }
        ActNow {
            head: queue(Device::Head),
            voice,
            skills: queue(Device::Skills),
            posture: self.posture.clone(),
        }
    }

    /// How a move ended: a `stand` or a `fold` that was done is how the lamp stands from then on, by
    /// whoever asked it. One that wasn't asked here is the talker's, which asks the body itself when
    /// a person asks for a move, with their line as its cause.
    pub fn stood(&mut self, end: &RobotOutcome, at_us: u64) {
        let Some(name) = [BodyMoveRequest::STAND, BodyMoveRequest::FOLD]
            .into_iter()
            .find(|name| end.what.strip_prefix("move.") == Some(name))
        else {
            return;
        };
        if end.who != Actor::Body || end.outcome != Went::Did || end.check().is_err() {
            return;
        }
        let held = self.held.get(&Device::Head).map(|turn| &turn.act);
        self.posture = match held.filter(|act| act.id == end.ask) {
            Some(act) => Some(act.clone()),
            // Its own, whose turn is over: whose it was isn't known any more.
            None if self.seen.contains(&end.ask) => None,
            None => Some(ActHeld {
                id: end.ask.clone(),
                from: ActFrom::Talk,
                kind: None,
                asked_by: end.cause.clone(),
                cause: end.cause.clone(),
                what: Some(name.to_owned()),
                since_us: at_us,
                beat: None,
            }),
        }
        .map(|act| ActHeld {
            since_us: at_us,
            beat: None,
            ..act
        });
    }

    /// The body's own word on how it stands, since when: once it is the other way, the last `stand`
    /// or `fold` is no longer why. An arm that only settles never gets there.
    pub fn stands(&mut self, stand: Stand, since_us: u64) {
        let other = match stand {
            Stand::Standing => BodyMoveRequest::FOLD,
            Stand::Folded => BodyMoveRequest::STAND,
            Stand::Rising | Stand::Folding => return,
        };
        self.posture = self
            .posture
            .take()
            .filter(|last| last.what.as_deref() != Some(other) || since_us <= last.since_us);
    }

    /// How many requests wait behind the head's turn.
    pub fn waiting(&self) -> usize {
        self.following.len()
    }

    fn lapse(&mut self, now_us: u64) {
        // A look the body never began, nor told the end of: what a program asked beside it is long past.
        let look = self.held.get(&Device::Head);
        if look.is_some_and(|look| look.until_us <= now_us && look.to_begin_us.is_some()) {
            self.pass_programs_moves(None, "busy");
        }
        self.held.retain(|_, turn| turn.until_us > now_us);
    }

    /// The step's next move, given the head, unless the gate, the world or
    /// the lease now holds it.
    fn next_move(&mut self, gate: &Gate, now_us: u64) -> Option<Ask> {
        // It goes once the body's look to a caller has ended ([`Self::poll`]).
        if gate.head_reflex {
            // A move that came another way may be long.
            if gate.head_elsewhere {
                self.pass_programs_moves(None, "busy");
            }
            return None;
        }
        while let Some(request) = self.following.pop_front() {
            let why = held(&request, gate)
                .or((gate.head_leased && gives_way(&request)).then_some("leased"));
            if let Some(why) = why {
                self.passed_over.push((request, why));
                self.pass_following(why);
                return None;
            }
            if let Some(mut ask) = self.ask(&request, now_us) {
                self.say_instead(&mut ask, true, gate);
                self.moves_the_head(&request);
                self.held.insert(
                    Device::Head,
                    Turn {
                        source: request.source().map(str::to_owned),
                        speech: speech_of(&request).map(str::to_owned),
                        act: act_of(&request, now_us),
                        unbroken: false,
                        rings: false,
                        rank: rank_of(&request),
                        asked: by_a_person(&request),
                        until_us: now_us.saturating_add(MOVE_HOLDS_US),
                        to_begin_us: None,
                    },
                );
                return Some(ask);
            }
        }
        None
    }

    /// Whether a move would stand up a lamp that a person had sit, with no person asking for it: what a person asked goes
    /// before the lamp's own. Attention's look is the lamp's own too: it comes at the first sound of a line, before anybody
    /// knows for whom it is. A settled call has the body stand up by itself (contract 0.376), and a `stand` is a choice the
    /// minds make knowing whose the fold was.
    fn keeps_down(&self, request: &ActRequest) -> bool {
        use ActFrom::{App, Computer, Program};
        let theirs = request.asked_by.is_some() || matches!(request.from, App | Computer | Program);
        let sat = (self.posture.as_ref()).is_some_and(|last| {
            last.what.as_deref() == Some(BodyMoveRequest::FOLD) && last.asked_by.is_some()
        });
        let height = [BodyMoveRequest::STAND, BodyMoveRequest::FOLD];
        sat && !theirs && !height.contains(&request.action.what.trim())
    }

    /// A request as its part's ask: None when there's nothing to send.
    pub(crate) fn ask(&mut self, request: &ActRequest, now_us: u64) -> Option<Ask> {
        let action = &request.action;
        let line_us = self.line_us(request);
        if let Some(line_us) = line_us {
            keep(&mut self.asked_at, &request.id, line_us);
        }
        if action.kind == ActionKind::Skill {
            self.runs.push_back(Run {
                id: request.id.clone(),
                asked_by: heard_line(request),
                stopped: false,
                moved: false,
                why: action.args.get(pai_msgs::MindTalk::WHY).cloned(),
                withheld: request.withheld,
                forgot_us: request.forgot_us,
            });
            while self.runs.len() > SEEN_MOST {
                self.runs.pop_front();
            }
        }
        let id = request.id.clone();
        // A part takes `person` only with the line, or the call, it is for.
        let cause = request.cause.clone().or_else(|| request.asked_by.clone());
        let priority = claim_of(request);
        let what = action.what.trim();
        let whose = request.source().map(str::to_owned);
        let down = self.keeps_down(request);
        match action.kind {
            ActionKind::Act => Some(Ask::Act(Box::new(request.clone()))),
            ActionKind::Body if drawn_move(request).is_some() => Some(Ask::Move {
                id,
                cause,
                name: what.to_owned(),
                level: None,
                share: None,
                theirs: false,
                down,
                priority,
                drawn: drawn_move(request).cloned(),
                asked_at_us: request.at_us,
                said_us: line_us,
                instead: None,
                from: request.from,
                source: of_paired(request),
            }),
            ActionKind::Body => {
                let word = body_word(what)?;
                let level = action
                    .args
                    .get("level")
                    .and_then(Value::as_u64)
                    .filter(|level| (1..=5).contains(level))
                    .map(|level| level as u8)
                    // A glance is the body's look that way at level 1; a look
                    // by its side, with none, goes far enough to see the thing.
                    .or((word == "glance").then_some(1));
                Some(Ask::Move {
                    id,
                    cause,
                    name: self.move_of(&word),
                    level,
                    share: request.share(),
                    theirs: by_a_person(request) && request.from != ActFrom::Agent,
                    down,
                    priority,
                    drawn: None,
                    asked_at_us: request.at_us,
                    said_us: line_us,
                    instead: None,
                    from: request.from,
                    source: of_paired(request),
                })
            }
            ActionKind::Light => {
                let (light, back) = self.light_of(request, now_us)?;
                Some(Ask::Light {
                    id,
                    from: request.from,
                    pixels: (action.args.get("pixels"))
                        .filter(|_| whose.is_some())
                        .cloned(),
                    drawn: (request.drawn.as_ref()).and_then(Drawn::a_light).map(
                        |drawn| match self.theirs_under(request, now_us) {
                            Some(theirs) => warm_in(drawn, &theirs),
                            None => drawn.clone(),
                        },
                    ),
                    // What is marked in the lamp's words is the talk's, and no idea of the thinking's takes its place.
                    source: whose.or_else(|| {
                        let said = request.phrase().is_some();
                        said.then(|| pai_msgs::LightRequest::SAID.to_owned())
                    }),
                    cause,
                    light,
                    pattern: action.args.get("pattern").cloned(),
                    fade_ms: action.args.get("fade_ms").and_then(Value::as_u64),
                    lasts_us: lasts_us(request),
                    back,
                    owed: request.owed(),
                    priority,
                })
            }
            ActionKind::Talk if request.piece.is_some() || request.file().is_some() => {
                Some(Ask::Say {
                    id,
                    // A person's line is a cause, as the voice's outcome names one.
                    cause: cause.or_else(|| action.answers.clone()),
                    answers: if self.answers_by_run(request) {
                        request.asked_by.clone()
                    } else {
                        action.answers.clone()
                    },
                    between: self.turn_for(request) == Some(Device::BetweenSentences),
                    piece: Box::new(
                        request
                            .piece
                            .clone()
                            .unwrap_or_else(|| nothing_said(&request.id)),
                    ),
                    begins_by_us: begins_by_us(request),
                    priority,
                    holds_us: lasts_us(request),
                    whose: Whose::of(request),
                    rings: request.rings(),
                })
            }
            ActionKind::Talk if !what.is_empty() => Some(Ask::Talk {
                id,
                cause,
                what: what.to_owned(),
                answers: action.answers.clone(),
                args: action.args.clone().into_iter().collect(),
                withheld: request.withheld,
                forgot_us: request.forgot_us,
            }),
            ActionKind::Skill if !what.is_empty() => Some(Ask::Skill {
                id,
                cause,
                skill: what.to_owned(),
                // A yes or a no is a person's, and the talk alone hears it (contract 0.320). Why it was
                // picked is for its line alone: `skills/run` takes codes.
                args: (action.args.clone().into_iter())
                    .filter(|(name, _)| match name.as_str() {
                        pai_msgs::SkillsRunRequest::SAID_YES => {
                            request.from == ActFrom::Talk && by_a_person(request)
                        }
                        name => name != pai_msgs::MindTalk::WHY,
                    })
                    .collect(),
                priority,
                said_us: line_us,
            }),
            ActionKind::Call if !what.is_empty() => Some(Ask::Call {
                source: whose.or_else(|| request.task.map(ActRequest::agents)),
                id,
                cause,
                name: what.to_owned(),
                // Whose it is goes in the claim: the part's own names alone are its arguments.
                args: (action.args.clone().into_iter())
                    .filter(|(name, _)| name != ActRequest::SOURCE && name != ActRequest::PRIORITY)
                    .collect(),
                caller: request.caller.clone(),
                by: AskedBy {
                    line: heard_line(request),
                    person: None,
                    face: None,
                },
                priority,
                // A written line has no end: as it is asked, then.
                said_us: (line_us.or_else(|| by_a_person(request).then_some(request.at_us)))
                    .filter(|_| !of_a_program(request)),
            }),
            ActionKind::Talk
            | ActionKind::Skill
            | ActionKind::Timer
            | ActionKind::Call
            | ActionKind::Withdraw
            | ActionKind::Stop
            | ActionKind::Intention
            | ActionKind::Search => None,
            ActionKind::Note => {
                let cause = cause.as_deref().unwrap_or(&id);
                Note::of(&id, cause, action).map(Ask::Note)
            }
            ActionKind::Feel => Some(Ask::Feel {
                feel: pai_msgs::FeelAsk {
                    from: Some(request.from),
                    // The step it is felt by.
                    id: Some(cause.unwrap_or_else(|| id.clone())),
                    kind: what.to_owned(),
                    dials: None,
                    strength: action.strength().ok()?,
                },
                id,
            }),
            ActionKind::Task => {
                let stop = action.args.get(ActRequest::STOP).map(|stop| {
                    let task = stop.as_u64();
                    task.map_or(Which::Only, Which::Task)
                });
                // The code and the account are for the talk that says them: nobody else is given either.
                let sign_in = match action.args.get(ActRequest::SIGN_IN) {
                    None => None,
                    Some(asked) if request.from == ActFrom::Talk => Some(SignIn::of(asked)?),
                    Some(_) => return None,
                };
                // Only the talk hears what a person says to a question.
                let answer = match action.args.get(ActRequest::ANSWER) {
                    None => None,
                    Some(said) if request.from == ActFrom::Talk => {
                        let said = AnswerTo::deserialize(said).ok()?;
                        Some(said).filter(|said| !said.words.trim().is_empty())
                    }
                    Some(_) => return None,
                };
                let asks = stop.is_some() || sign_in.is_some() || answer.is_some();
                asks.then(|| Ask::Task {
                    id,
                    line: heard_line(request).or(cause),
                    stop,
                    sign_in,
                    answer,
                    line_us: self.line_us(request),
                    person: action
                        .args
                        .get(ActRequest::PERSON)
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                })
            }
        }
    }

    /// A body word as a move `body/move` plays by name: `look` turns to the
    /// face in view, a `glance` goes left, then right, as a person's would,
    /// and `turn away` lowers the head. The body's own names go as they are.
    fn move_of(&mut self, word: &str) -> String {
        match word {
            "look" => "look_at_face".into(),
            "glance" => {
                self.glanced_left = !self.glanced_left;
                if self.glanced_left {
                    "look_left".into()
                } else {
                    "look_right".into()
                }
            }
            "turn away" => "look_down".into(),
            other => other.to_owned(),
        }
    }

    /// The colour of the light there now, when a move's glow is drawn partly in the lamp's resting `warm` over it:
    /// those pixels take it and keep how bright they are, so that a colour somebody asked for isn't covered by the
    /// lamp's amber for as long as the move lasts (#13320: acknowledge, lean, tilt, curious each drew
    /// `glow("warm")`, and world told the lamp's warm in place of the green they had asked for). The light there
    /// now is as [`Turns::light_of`] has it: one the mind asked while it holds, else the person's own. A move
    /// drawn in other colours (a light show, a dance) keeps them; a light asked by name carries no drawing; with
    /// no colour there, one off, or a warm one, the move is as drawn.
    fn theirs_under(&self, request: &ActRequest, now_us: u64) -> Option<String> {
        let drawn = (request.drawn.as_ref()).and_then(Drawn::a_light)?;
        let named_warm = request.action.what.trim().eq_ignore_ascii_case("warm");
        let some_warm = drawn.frames.iter().flatten().any(is_warm);
        let ours = self.shown.as_ref().filter(|shown| shown.until_us > now_us);
        let there = match (ours, self.person.as_ref()) {
            (Some(ours), _) => (ours.on, ours.colour.as_str()),
            (None, Some(own)) => (own.on, own.colour.as_str()),
            (None, None) => return None,
        };
        (named_warm && some_warm && there.0 && there.1 != "warm").then(|| there.1.to_owned())
    }

    /// A light request as `light/request`'s `light`, and whether it is
    /// given back: `warm` (the lamp's resting amber at [`LEVEL`], or at the
    /// person's own level when that is higher), `dim` ([`DIM_BY`] levels down) and
    /// `lift` (one up) from the light there now, `settle` (given back) and
    /// `off`; or one of [`pai_msgs::Light::COLOURS`], at `args.level` (1 to
    /// [`pai_msgs::Light::BRIGHTEST`]) or as `warm` is. The light there now is the one last asked while it
    /// holds, else the person's own. Asked again under its id, a light is what it was.
    fn light_of(
        &mut self,
        request: &ActRequest,
        now_us: u64,
    ) -> Option<(Map<String, Value>, bool)> {
        let action = &request.action;
        let what = action
            .what
            .trim()
            .trim_end_matches(|c: char| c.is_ascii_punctuation())
            .to_ascii_lowercase();
        let ours = self.shown.as_ref().filter(|shown| shown.until_us > now_us);
        let again = ours.is_some_and(|shown| shown.id == request.id);
        let person = self.person.as_ref();
        let (lit, colour, level) = match (ours, person) {
            (Some(ours), _) => (ours.on, ours.colour.clone(), ours.level),
            (None, Some(own)) => (own.on, own.colour.clone(), own.level),
            (None, None) => (true, "warm".to_owned(), LEVEL),
        };
        let brightest = pai_msgs::Light::BRIGHTEST;
        let (on, colour, level, back) = match what.as_str() {
            // Another asker says how bright it is to be when it comes on again.
            "off" => {
                let own = request.source().and(action.args.get("level"));
                let own = own.and_then(Value::as_u64);
                let own = own.filter(|level| (1..=u64::from(brightest)).contains(level));
                (false, colour, own.map_or(level, |own| own as u8), false)
            }
            "settle" => (true, colour, level, true),
            "dim" | "lift" if again => (true, colour, level, false),
            // Nothing is lit to dim. An `off` asked here would stand over the person's light, put on while it held.
            "dim" if !lit => return None,
            "dim" => (true, colour, level.saturating_sub(DIM_BY).max(1), false),
            "lift" => (true, colour, (level + 1).min(brightest), false),
            named if pai_msgs::Light::COLOURS.contains(&named) => {
                let theirs = self.theirs_under(request, now_us);
                let named = theirs.as_deref().unwrap_or(named);
                let level = match action.args.get("level") {
                    None | Some(Value::Null) => person
                        .filter(|own| own.on)
                        .map_or(LEVEL, |own| own.level.max(LEVEL)),
                    Some(level) => level
                        .as_u64()
                        .filter(|level| (1..=u64::from(brightest)).contains(level))
                        .map(|level| level as u8)?,
                };
                (true, named.to_owned(), level, false)
            }
            _ => return None,
        };
        // `dim` and `lift` go from a light the mind asked, never from the mood's, another asker's or a move's drawn one.
        let asked_by_name = request.source().is_none() && request.drawn.is_none();
        if request.from != ActFrom::Expression && asked_by_name {
            self.shown = (!back).then(|| Shown {
                id: request.id.clone(),
                on,
                colour: colour.clone(),
                level,
                until_us: now_us.saturating_add(lasts_us(request)),
            });
        }
        let mut light = Map::new();
        light.insert("on".into(), Value::Bool(on));
        light.insert("colour".into(), Value::String(colour));
        light.insert("level".into(), Value::from(level));
        Some((light, back))
    }
}

/// How far a pixel's channel shares may be from `warm`'s tint and still be the lamp's resting amber.
const WARM_WITHIN: f32 = 0.12;

/// Whether a pixel is lit in `warm`'s tint ([`pai_msgs::Light::TINTS`]), at any brightness.
fn is_warm(pixel: &[u8; 3]) -> bool {
    let Some((_, tint)) = (pai_msgs::Light::TINTS.iter()).find(|(name, _)| *name == "warm") else {
        return false;
    };
    let bright = f32::from(*pixel.iter().max().unwrap_or(&0));
    bright > 0.0 && (0..3).all(|c| (f32::from(pixel[c]) / bright - tint[c]).abs() <= WARM_WITHIN)
}

/// A drawn light with its `warm` pixels in another of [`pai_msgs::Light::COLOURS`]: each keeps how bright it
/// is, its brightest channel, in that colour's tint. Every other pixel, and an unknown colour, stays as drawn.
fn warm_in(drawn: &DrawnLight, colour: &str) -> DrawnLight {
    let Some((_, tint)) = (pai_msgs::Light::TINTS.iter()).find(|(name, _)| *name == colour) else {
        return drawn.clone();
    };
    let lit = |pixel: &[u8; 3]| {
        if !is_warm(pixel) {
            return *pixel;
        }
        let bright = f32::from(*pixel.iter().max().unwrap_or(&0));
        tint.map(|share| (share * bright).round().clamp(0.0, 255.0) as u8)
    };
    DrawnLight {
        step_ms: drawn.step_ms,
        frames: (drawn.frames.iter())
            .map(|frame| frame.iter().map(lit).collect())
            .collect(),
    }
}

/// How long a request's turn and claim last: `args.lasts_ms` when it says,
/// at most [`holds_us`] of its kind, or [`SAID_LIGHT_US`] for a light marked in the lamp's words, else that.
fn lasts_us(request: &ActRequest) -> u64 {
    let most = match request.action.kind {
        ActionKind::Light if request.phrase().is_some() => SAID_LIGHT_US,
        // Another asker's holds as long as it says, as long as any claim may.
        ActionKind::Light if request.source().is_some() => pai_msgs::Claim::MOST_US,
        // The voice waits with it until nobody in the room talks.
        ActionKind::Talk if a_line(request) => pai_msgs::Claim::MOST_US,
        kind => holds_us(kind),
    };
    request
        .action
        .args
        .get("lasts_ms")
        .and_then(Value::as_u64)
        .map_or(most, |ms| ms.saturating_mul(1_000).clamp(1, most))
}

/// The length a move of the body was asked with, which counts once the body plays it ([`Turns::began`]).
fn begins_later(request: &ActRequest) -> Option<u64> {
    let says = request.action.args.contains_key("lasts_ms");
    (request.action.kind == ActionKind::Body && says).then(|| lasts_us(request))
}

/// How long a request's turn holds from when it is given: as long as any move's while the body is still
/// to begin it, else its own length.
fn turn_us(request: &ActRequest) -> u64 {
    match begins_later(request) {
        Some(_) => holds_us(request.action.kind),
        None => lasts_us(request),
    }
}

/// How long an act of `kind` holds its turn and its claim at most: a move
/// [`MOVE_HOLDS_US`], the rest [`HOLDS_US`].
pub fn holds_us(kind: ActionKind) -> u64 {
    if matches!(kind, ActionKind::Act | ActionKind::Body) {
        MOVE_HOLDS_US
    } else {
        HOLDS_US
    }
}

/// The claim one request is sent under: `person` for what a person asked for,
/// as every part knows it by (the contract's claim lines). A light keeps its asker's: over the person's
/// own light from the app or a switch it would hide what they set since.
fn claim_of(request: &ActRequest) -> Priority {
    if request.action.kind != ActionKind::Light && by_a_person(request) {
        Priority::Person
    } else {
        priority_at(rank_of(request))
    }
}

/// An act as `act/now` says it: its ids, and its name when it is a move or a
/// skill whose `what` is a name. A talk's is words.
fn act_of(request: &ActRequest, since_us: u64) -> ActHeld {
    let action = &request.action;
    let what = match action.kind {
        ActionKind::Body if drawn_move(request).is_none() => body_word(&action.what),
        ActionKind::Act | ActionKind::Body | ActionKind::Skill => {
            Some(action.what.trim().to_owned())
        }
        _ => None,
    };
    ActHeld {
        id: request.id.clone(),
        from: request.from,
        kind: Some(action.kind),
        asked_by: request.asked_by.clone().or_else(|| action.answers.clone()),
        cause: request.cause.clone(),
        what: what.filter(|name| pai_msgs::RobotOutcome::act("run", Some(name)).is_some()),
        since_us,
        beat: None,
    }
}

/// Turning to someone who called the lamp by name: the one reflex that asks
/// here.
fn called(request: &ActRequest) -> bool {
    request.from == ActFrom::Attention
        && request.action.args.get("why").and_then(Value::as_str) == Some("called")
}

/// Whether a turn to who called, or to who is heard, waits for the hold on the lamp's own moves to
/// lift. After a stop the call itself ends the quiet, but attention reads its verdict as soon as the
/// gate does, and asks before the lift is said, by the gate or by the world after it: the look was
/// lost, and what played went on (the laptop team on #12831, 8066403812). One who called before the
/// stop too is turned to as their new line is `heard`, before it has a verdict at all. The body
/// keeps still by the same `gate/hold`, so the look goes after the lift, and not past the hold. It
/// waits as long as a talk does for its line's verdict.
fn waits_for_the_lift(request: &ActRequest, gate: &Gate) -> bool {
    turns_to_a_line(request) && held(request, gate).is_some()
}

/// Attention's turn to someone for what they say: their call, or their line as it is heard.
fn turns_to_a_line(request: &ActRequest) -> bool {
    let why = request.action.args.get("why").and_then(Value::as_str);
    request.from == ActFrom::Attention && matches!(why, Some("called" | "heard"))
}

/// The speech a request is marked in: the line it answers, or the lamp's own say.
fn speech_of(request: &ActRequest) -> Option<&str> {
    request.phrase().map(|phrase| phrase.of.as_str())
}

/// Whether a request waits for nobody: turning to a call, or a person's own
/// app or computer.
fn reflex(request: &ActRequest) -> bool {
    called(request) || request.from == ActFrom::App
}

/// Whether a request goes before the turn that holds its device, and cuts it:
/// what a person asked for goes before the lamp's own, and never the other way
/// round. Between two of one kind, the rank. The voice can't cut a talk under
/// way yet, so there the answer waits it out.
fn goes_before(request: &ActRequest, turn: &Turn, device: Device) -> bool {
    let first = rank_of(request) < turn.rank;
    if reflex(request) {
        return first;
    }
    match (by_a_person(request), turn.asked) {
        (true, false) => first || device != Device::Voice,
        // `pai-skills` runs several at once: none a person asks for waits for another.
        (true, true) if device == Device::Skills => true,
        (_, true) => false,
        (false, false) => first,
    }
}

/// Whether a paired computer asks it, which `pai-control` alone may say.
fn paired(request: &ActRequest) -> bool {
    of_paired(request).is_some()
}

/// Whose line the voice says: a skill's name or a part's, and of a computer's line which one asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Whose {
    pub skill: String,
    pub by: Option<String>,
    /// A linked account read keeps its words off the shared topics.
    pub private_read: bool,
    /// The recording it plays in place of words.
    pub file: Option<String>,
    /// The voice its words are said in, in place of the lamp's own.
    pub voice: Option<String>,
    /// It waits for nobody who speaks.
    pub warns: bool,
}

impl Whose {
    fn of(request: &ActRequest) -> Option<Self> {
        let source = request.source()?;
        let (skill, by) = match request.from {
            ActFrom::Skill => (source.strip_prefix("skill:")?, None),
            ActFrom::Part => (source.strip_prefix("part:")?, None),
            // Its own name, as a program's line always had; one that gives none is the bridge's, and
            // so is one with the name of a computer's lines or of the lamp's own mind's, which would
            // be told as theirs.
            ActFrom::Program => {
                let name = source.strip_prefix("program:");
                let own = name.filter(|name| !["control", "mind"].contains(name));
                (own.unwrap_or("bridge"), None)
            }
            ActFrom::Computer => (
                "control",
                Some(source.strip_prefix("control:").unwrap_or(source)),
            ),
            _ => return None,
        };
        Some(Self {
            skill: skill.to_owned(),
            by: by.map(str::to_owned),
            private_read: request.from == ActFrom::Skill
                && request.action.args.get(ActRequest::PRIVATE_READ)
                    == Some(&serde_json::Value::Bool(true)),
            file: request.file().map(str::to_owned),
            voice: request.voice().map(str::to_owned),
            warns: request.warns(),
        })
    }
}

/// The words of a talk that has none: it plays a recording.
fn nothing_said(talk: &str) -> pai_msgs::TalkPiece {
    pai_msgs::TalkPiece {
        whole_so_far: false,
        unbroken: false,
        talk: talk.to_owned(),
        n: 1,
        text: String::new(),
        marks: Vec::new(),
        ended: None,
        why: None,
        back_at: None,
        withheld: None,
        own: None,
    }
}

/// The paired computer that asks it, by its name.
fn of_paired(request: &ActRequest) -> Option<String> {
    let named = (request.source()).filter(|name| name.starts_with("control:"));
    named
        .filter(|_| request.from == ActFrom::Computer)
        .map(str::to_owned)
}

/// Whether a move gives way to a paired computer that holds the head: the lamp's own do. What a
/// person asked for doesn't, nor does their app. Nor does a computer's own: which of them has the
/// head is `pai-control`'s to know, and it asks for no other.
fn gives_way(request: &ActRequest) -> bool {
    !matches!(request.from, ActFrom::App | ActFrom::Computer) && !by_a_person(request)
}

/// The heard line whose verdict a request waits for: the one a talk answers,
/// or the one the stream says a person asked in. The stream hears the whole
/// room, a television too. The talker is given called lines alone, so the words
/// it writes wait for no verdict, and a touch or an app's ask is no line.
fn heard_in(request: &ActRequest) -> Option<&str> {
    if request.piece.is_some() && request.from == ActFrom::Talk {
        return None;
    }
    let stream = request.from == ActFrom::Thought;
    let asked = request.asked_by.as_deref().filter(|_| stream);
    request.action.answers.as_deref().or(asked)
}

/// The person's line a request came from, by whichever name it gives it.
pub(crate) fn heard_line(request: &ActRequest) -> Option<String> {
    let line = request.action.answers.as_ref();
    line.or(request.asked_by.as_ref()).cloned()
}

/// The line `request` was asked in, or whose words it goes with.
pub(crate) fn line_of(request: &ActRequest) -> Option<&str> {
    let line = (request.action.answers.as_ref()).or(request.asked_by.as_ref());
    line.or(request.phrase().map(|when| &when.of))
        .map(String::as_str)
}

/// A request as `pai-call`'s verdict on its line leaves it; none before the
/// verdict. Of a line not called, a talk that answers it goes no further
/// (`not_for_lamp`), and an act is the lamp's own idea.
fn settled(
    request: &ActRequest,
    verdict: &dyn Fn(&str) -> Option<bool>,
) -> Option<Result<ActRequest, &'static str>> {
    let called = heard_in(request).map_or(Some(true), verdict)?;
    let mut settled = request.clone();
    if !called {
        if request.action.answers.is_some() {
            return Some(Err("not_for_lamp"));
        }
        settled.asked_by = None;
    }
    Some(Ok(settled))
}

/// Whether a person asked for it: it names the line, the touch or the app's
/// ask it came from, or it's the talk that answers a line.
pub(crate) fn by_a_person(request: &ActRequest) -> bool {
    request.asked_by.is_some() || request.action.answers.is_some()
}

/// Whether `one` has a higher rank than `other`.
pub(crate) fn ranks_above(one: &ActRequest, other: &ActRequest) -> bool {
    rank_of(one) < rank_of(other)
}

/// The move its asker drew itself, if it did.
fn drawn_move(request: &ActRequest) -> Option<&DrawnMove> {
    request.drawn.as_ref().and_then(Drawn::a_move)
}

/// Whether an agent, a skill or a computer's program asks it, in work a person may have asked for.
fn of_a_program(request: &ActRequest) -> bool {
    use ActFrom::{Agent, Computer, Program, Skill};
    matches!(request.from, Agent | Computer | Program | Skill)
}

/// A remark the lamp makes by itself, asked for by nobody.
fn own_remark(request: &ActRequest) -> bool {
    request.action.kind == ActionKind::Talk
        && request.phrase().is_none()
        && !by_a_person(request)
        && !a_line(request)
        && !asked_for_once(request)
}

/// What somebody asked to be told once something has happened, and now it has (contract 0.433): "remind me to call the
/// bank when I'm back". The thinking asks for it as for a remark of its own, but it is theirs: it waits its turn as a
/// skill's line does, and no newer remark takes its place.
fn asked_for_once(request: &ActRequest) -> bool {
    request.from == ActFrom::Thought
        && request.action.kind == ActionKind::Talk
        && (request.action.args).contains_key(pai_msgs::MindTalk::ASKED)
}

/// What the lamp, a skill, an agent or a computer's program shows or says with nobody having asked for it: a
/// remark, a greeting, a skill's words or its light. Not an answer or what goes with its phrases, nor what a
/// person asked for or set for a time, an app's tap, the light that is owed, or a warning of a part's. A
/// computer's program lights the lamp and lets it go dark as ever: somebody chose it, and a light says nothing.
/// What the thinking has to say goes to `pai-mind`, which words it: a danger is said, and by its words alone is
/// it known for one (`Mind::fits_beside_somebody_in_need`).
fn unasked(request: &ActRequest) -> bool {
    let lights = match request.action.kind {
        ActionKind::Light => true,
        ActionKind::Call => {
            pai_msgs::Actor::of_call(&request.action.what) == pai_msgs::Actor::Light
        }
        _ => false,
    };
    let shows = lights
        || matches!(
            request.action.kind,
            ActionKind::Talk | ActionKind::Body | ActionKind::Act | ActionKind::Skill
        );
    // Each asker by its name, so that a new one can't go by unweighed.
    let by_itself = match request.from {
        ActFrom::Thought => shows && request.action.kind != ActionKind::Talk,
        ActFrom::Skill | ActFrom::Agent => shows,
        ActFrom::Computer | ActFrom::Program => shows && !lights,
        ActFrom::Talk => shows && request.phrase().is_none(),
        ActFrom::Attention | ActFrom::Expression | ActFrom::App | ActFrom::Gate | ActFrom::Part => {
            false
        }
    };
    let wanted = by_a_person(request) || request.answers_a_call() || request.owed();
    // The air reads like smoke: nobody asked, and it can't wait for anybody ([`ActRequest::warns`]).
    by_itself && !wanted && !request.warns()
}

/// What the lamp's own minds and skills would say though nobody asked: a remark, a hello, a skill's line. A computer or a
/// program somebody set to work goes on telling what comes of it. What the thinking has to say goes to `pai-mind`, which
/// keeps it but for a danger ([`unasked`]).
fn says_by_itself(request: &ActRequest) -> bool {
    let ours = !matches!(request.from, ActFrom::Computer | ActFrom::Program);
    ours && request.action.kind == ActionKind::Talk && unasked(request)
}

/// What a skill, a part of the lamp, a computer or a program has to say by itself, a reminder or a warning: it waits
/// its turn. It is owed ([`ActFor::Owed`]), as the voice weighs it, but a program's, which nobody has weighed.
fn a_line(request: &ActRequest) -> bool {
    has_its_words(request.from) && request.action.kind == ActionKind::Talk && !by_a_person(request)
}

/// Whether what `from` has to say comes with its words, or as a recording: `pai-mind` words nothing of it.
pub(crate) fn has_its_words(from: ActFrom) -> bool {
    matches!(
        from,
        ActFrom::Skill | ActFrom::Part | ActFrom::Computer | ActFrom::Program
    )
}

/// When a talk begins at the latest, as its asker said.
fn begins_by_us(request: &ActRequest) -> Option<u64> {
    (request.action.args.get(ActRequest::BEGINS_BY)).and_then(Value::as_u64)
}

/// A move the thinking makes by itself, asked for by nobody and marked in no words.
fn own_move(request: &ActRequest) -> bool {
    request.from == ActFrom::Thought
        && device_of(request.action.kind) == Some(Device::Head)
        && request.phrase().is_none()
        && request.pose().is_none()
        && !by_a_person(request)
}

/// A move of a skill's run that no person asked for: the thinking let the run go.
fn a_skills_step(request: &ActRequest) -> bool {
    request.from == ActFrom::Skill
        && request.cause.is_some()
        && request.phrase().is_none()
        && request.pose().is_none()
        && !by_a_person(request)
}

/// A gesture that is all there is of an answer: "Hey Lamp, just nod" (Welcome's `door-nod`, #13331). `pai-mind` marks it in no
/// words, as there are none, and doesn't say that somebody asked for it, as it answers a mere "Hi Lamp" so too.
fn a_wordless_answer(request: &ActRequest) -> bool {
    request.from == ActFrom::Talk
        && request.action.kind == ActionKind::Act
        && request.cause.is_some()
        && request.phrase().is_none()
        && !by_a_person(request)
}

/// Whether a move that nobody asked for by name waits for the end of a look to somebody, a second or two: that look is where the lamp turns to whoever it answers.
fn waits_out_a_look(request: &ActRequest) -> bool {
    a_skills_step(request) || a_wordless_answer(request)
}

/// A move of a program on a computer that no person asked for by name: "Hello nod", as somebody comes back to their desk.
fn a_programs_move(request: &ActRequest) -> bool {
    request.from == ActFrom::Computer
        && device_of(request.action.kind) == Some(Device::Head)
        && request.phrase().is_none()
        && request.pose().is_none()
        && !by_a_person(request)
}

/// Why the gate or the world holds a request now, if they do. A person's
/// own app or computer is never held by the lamp's own holds, nor is a light that is owed
/// ([`ActRequest::owed`]); the lamp's minds are. Its line is a line as a skill's is: none is said
/// while the slide is closed or a person has muted the lamp.
pub(crate) fn held(request: &ActRequest, gate: &Gate) -> Option<&'static str> {
    // It says no more than that: why it is held stays on the lamp.
    if gate.in_need && unasked(request) {
        return Some("held");
    }
    if gate.quiet_night && says_by_itself(request) {
        return Some("quiet_night");
    }
    if gate.nobody && request.only_if_here() {
        return Some("world_holds");
    }
    let theirs = matches!(request.from, ActFrom::App | ActFrom::Computer) && !a_line(request);
    if theirs || request.owed() {
        return None;
    }
    // The light that stays is the person's own: the thinking and an agent's work may light it for a
    // while (contract 0.188).
    let not_theirs = match request.from {
        ActFrom::Thought => !by_a_person(request),
        ActFrom::Agent => true,
        _ => false,
    };
    if not_theirs
        && request.action.kind == ActionKind::Call
        && pai_msgs::Actor::of_call(&request.action.what) == pai_msgs::Actor::Light
        && !request.action.args.contains_key("seconds")
    {
        return Some("not_theirs");
    }
    // What a person asked for is never held (contract 0.9). A talk answering
    // a line goes only on the line's own verdict: the line that ends the
    // quiet after a stop is answered, though the gate may still hold `all` as
    // it is read (#12765).
    // The light's answer to a call is one too: the next "Hey Lamp" after a stop comes before
    // anything has said that the quiet is over.
    let act = if by_a_person(request) || request.answers_a_call() {
        ActFor::Person
    } else if a_line(request) && request.from != ActFrom::Program {
        ActFor::Owed
    } else {
        ActFor::Own
    };
    let output = match request.action.kind {
        ActionKind::Light => Output::Light,
        ActionKind::Call
            if pai_msgs::Actor::of_call(&request.action.what) == pai_msgs::Actor::Light =>
        {
            Output::Light
        }
        ActionKind::Talk => Output::Speak,
        _ => Output::Move,
    };
    // A timer rings, so a hold on sound holds it as one on moves does. It is weighed here alone:
    // `pai-schedule` does what it is asked. One a skill's step sets was weighed with its run.
    let rings = match request.action.kind {
        ActionKind::Call => {
            pai_msgs::Actor::of_call(&request.action.what) == pai_msgs::Actor::Schedule
        }
        _ => false,
    };
    if rings && request.from == ActFrom::Skill {
        return None;
    }
    let hold = gate.hold.as_ref();
    if rings && hold.is_some_and(|hold| hold.holds(act, Output::Speak)) {
        return Some("held");
    }
    pai_ipc::start_asks::held(
        hold,
        gate.may_say.as_ref(),
        request.rings(),
        &gate.world_holds,
        act,
        output,
    )
}

/// A body request's word: one of [`BODY_WORDS`] as `what` begins ("glance
/// at the door" is `glance`), or one of the body's own names
/// ([`pai_msgs::BodyMoveRequest::NAMED`]), with spaces or not. None for
/// anything else, an act of the library's too. `look` goes toward the person,
/// so it is taken bare or as "look at …"; another aim after it ("look away")
/// is passed over, since the head would go the opposite way.
pub fn body_word(what: &str) -> Option<String> {
    let what = what.trim().to_ascii_lowercase();
    let what = what.trim_end_matches(|c: char| c.is_ascii_punctuation());
    let named = what.replace(' ', "_");
    if pai_msgs::BodyMoveRequest::NAMED.contains(&named.as_str()) {
        return Some(named);
    }
    let what = what.replace('_', " ");
    let (word, rest) = BODY_WORDS.iter().find_map(|word| {
        let rest = what.strip_prefix(*word)?;
        (rest.is_empty() || rest.starts_with(|c: char| !c.is_ascii_alphanumeric()))
            .then_some((*word, rest.trim_start()))
    })?;
    let toward = rest.is_empty() || rest == "at" || rest.starts_with("at ");
    (word != "look" || toward).then(|| word.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::MaySay;
    use serde_json::json;

    fn open() -> Gate {
        Gate {
            may_say: Some(GateMaySay::of(MaySay::All)),
            hold: Some(GateHold {
                scopes: vec![],
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            world_holds: vec![],
            head_leased: false,
            head_reflex: false,
            head_elsewhere: false,
            head_plays: None,
            in_need: false,
            quiet_night: false,
            nobody: false,
        }
    }

    /// No verdict yet on any line.
    fn unjudged(_: &str) -> Option<bool> {
        None
    }

    /// `line-7` called for the lamp, `line-8` not.
    fn judged(line: &str) -> Option<bool> {
        match line {
            "line-7" => Some(true),
            "line-8" => Some(false),
            _ => None,
        }
    }

    fn req(id: &str, cause: &str, from: &str, kind: &str, what: &str) -> ActRequest {
        serde_json::from_value(json!({"id": id, "at_us": 1, "cause": cause, "from": from,
            "action": {"kind": kind, "what": what}}))
        .unwrap()
    }

    /// "I'm updating now" is for whoever is there: with nobody there it isn't said at all.
    /// Another part's line is said to an empty room too, as somebody may hear it from the next one.
    #[test]
    fn a_line_for_whoever_is_there_is_not_said_to_nobody() {
        let empty = Gate {
            nobody: true,
            ..open()
        };
        let mut update = req("a-1", "a", "part", "talk", "say");
        (update.action.args).insert(ActRequest::SOURCE.into(), json!("part:update"));
        assert_eq!(held(&update, &empty), None, "another part's line");
        (update.action.args).insert(ActRequest::ONLY_IF_HERE.into(), json!(true));
        assert_eq!(held(&update, &empty), Some("world_holds"));
        assert_eq!(held(&update, &open()), None, "somebody is there");
    }

    /// While somebody is in need nothing is shown or said that nobody asked for, whoever would; what a person
    /// asked for or set for a time, the answer to them with its gestures, the light that is owed and a warning
    /// go on (contract 0.339).
    #[test]
    fn while_somebody_is_in_need_only_what_was_asked_for_goes_on() {
        let in_need = Gate {
            in_need: true,
            ..open()
        };
        let own = |from: &str, kind: &str, what: &str| req("a-1", "a", from, kind, what);
        for unasked in [
            own("thought", "body", "stand"),
            own("thought", "act", "happy_wiggle"),
            own("thought", "light", "blue"),
            own("thought", "skill", "dance"),
            own("talk", "talk", "hello"),
            own("skill", "talk", "Fancy a stretch?"),
            own("skill", "light", "pink"),
            own("computer", "talk", "The build is done."),
            own("computer", "act", "nod"),
        ] {
            assert_eq!(held(&unasked, &in_need), Some("held"), "{unasked:?}");
            assert_eq!(held(&unasked, &open()), None, "else it goes: {unasked:?}");
        }
        let more = |mut request: ActRequest, set: &dyn Fn(&mut ActRequest)| {
            set(&mut request);
            request
        };
        let asked = |request| {
            more(request, &|request: &mut ActRequest| {
                request.asked_by = Some("l-1".into());
            })
        };
        for goes in [
            asked(own("talk", "light", "blue")),
            asked(own("skill", "talk", "Eleven degrees.")),
            asked(own("computer", "talk", "It is done.")),
            // A reminder's turn is asked by its own id.
            asked(own("talk", "talk", "a reminder")),
            more(own("talk", "talk", "answer"), &|request| {
                request.action.answers = Some("l-1".into());
            }),
            more(own("talk", "act", "nod"), &|request| {
                request.when = Some(pai_msgs::ActWhen::Phrase(
                    serde_json::from_value(json!({"of": "l-1", "mark": "m1"})).unwrap(),
                ));
            }),
            more(own("skill", "light", "watching"), &|request| {
                request
                    .action
                    .args
                    .insert(ActRequest::OWED.into(), json!(true));
            }),
            own("app", "light", "green"),
            // A program's light goes on and off, and is given back.
            own("computer", "light", "green"),
            own("computer", "call", "light"),
            own("computer", "call", "settle"),
            own("gate", "body", "stop"),
            own("thought", "note", "today: he was sad"),
            // It may be of a danger: whoever words it knows.
            own("thought", "talk", "tell them that the pan is on fire"),
        ] {
            assert_eq!(held(&goes, &in_need), None, "{goes:?}");
        }
    }

    /// The air reads like smoke at three in the morning, or as somebody lies on the floor: that is said (the laptop team, 28 Dec,
    /// with the marks `pai-skills` puts on the smoke line). The same skill's remark waits.
    #[test]
    fn a_warning_is_said_whatever_the_night_or_somebodys_need() {
        let mut smoke = req("a-1", "a", "skill", "talk", "The air smells of smoke.");
        smoke.action.args = [ActRequest::RINGS, ActRequest::WARNS]
            .map(|arg| (arg.to_owned(), json!(true)))
            .into();
        (smoke.action.args).insert("priority".into(), json!("safety"));
        let mut remark = smoke.clone();
        remark.action.args.remove(ActRequest::WARNS);
        for (what, gate) in [
            ("by day", open()),
            (
                "at night",
                Gate {
                    quiet_night: true,
                    ..open()
                },
            ),
            (
                "in need",
                Gate {
                    in_need: true,
                    ..open()
                },
            ),
        ] {
            assert_eq!(held(&smoke, &gate), None, "{what}");
            assert_eq!(held(&remark, &gate).is_some(), what != "by day", "{what}");
        }
    }

    /// In the quiet night that its owner set it says nothing by itself. It answers, tells what somebody set or asked for, and
    /// what comes of a computer's work; and it still moves and lights up.
    #[test]
    fn in_their_quiet_night_it_says_nothing_by_itself() {
        let night = Gate {
            quiet_night: true,
            ..open()
        };
        let own = |from: &str, kind: &str, what: &str| req("a-1", "a", from, kind, what);
        for unasked in [
            own("talk", "talk", "hello"),
            own("skill", "talk", "Fancy a stretch?"),
        ] {
            assert_eq!(held(&unasked, &night), Some("quiet_night"), "{unasked:?}");
            assert_eq!(held(&unasked, &open()), None, "by day: {unasked:?}");
        }
        let mut answer = own("talk", "talk", "answer");
        answer.action.answers = Some("l-1".into());
        let mut reminder = own("talk", "talk", "a reminder");
        reminder.asked_by = Some("l-1".into());
        for goes in [
            answer,
            reminder,
            own("computer", "talk", "The build is done."),
            own("thought", "talk", "tell them that the pan is on fire"),
            own("thought", "act", "happy_wiggle"),
            own("thought", "light", "blue"),
        ] {
            assert_eq!(held(&goes, &night), None, "{goes:?}");
        }
    }

    /// Why the thinking picked a skill goes to the talk that words its line, with what the pick knew. The
    /// skill itself isn't told, and words its author wrote stand as they are.
    #[test]
    fn a_skills_line_is_told_why_it_was_picked() {
        let mut turns = Turns::new();
        let mut pick = req("s1-fits-0", "s1-fits", "thought", "skill", "posture");
        pick.action.args = [("on", "neck"), ("why", "their neck hurts")]
            .map(|(name, said)| (name.to_owned(), json!(said)))
            .into();
        pick.forgot_us = Some(7);
        pick.withheld = Some(pai_msgs::memory_record::Withheld::Care);
        let taken = turns.request(&pick, &open(), &unjudged, 1);
        assert!(
            matches!(given(&taken), Ask::Skill { args, .. } if *args == json!({"on": "neck"})),
            "{taken:?}"
        );
        let line = req("run-0", "s1-fits-0", "skill", "talk", "Lift your head.");
        let taken = turns.request(&line, &open(), &unjudged, 2);
        assert!(
            matches!(given(&taken), Ask::Talk { args, withheld: Some(_), forgot_us: Some(7), .. }
                if args["why"] == "their neck hurts"),
            "{taken:?}"
        );
        // Another's line has nothing of it.
        let mut turns = Turns::new();
        turns.request(&pick, &open(), &unjudged, 1);
        let line = req("run-1", "other", "skill", "talk", "Lift your head.");
        let taken = turns.request(&line, &open(), &unjudged, 2);
        assert!(
            matches!(given(&taken), Ask::Talk { args, withheld: None, forgot_us: None, .. } if args.is_empty()),
            "{taken:?}"
        );
    }

    /// A move a skill drew takes the head's turn as any move of its run, and goes to the body whole,
    /// by its own name, with when it was asked.
    #[test]
    fn a_skills_drawn_move_goes_on_whole_in_its_turn() {
        let mut wave = req("run-1-0", "run-1", "skill", "body", "wave-to-you");
        let drawn = DrawnMove {
            step_ms: 40,
            frames: vec![[0; 5], [0, 0, 90, 0, 0], [0; 5]],
            hand_over_at_ms: Some(40),
            path: Default::default(),
            as_it_is: true,
        };
        wave.drawn = Some(Drawn::Move(drawn.clone()));
        assert_eq!(wave.check(), Ok(()));
        let mut turns = Turns::new();
        let taken = turns.request(&wave, &open(), &unjudged, 1);
        assert_eq!(
            given(&taken),
            &Ask::Move {
                id: "run-1-0".into(),
                cause: Some("run-1".into()),
                name: "wave-to-you".into(),
                level: None,
                share: None,
                theirs: false,
                down: false,
                priority: Priority::Skill,
                drawn: Some(drawn),
                asked_at_us: 1,
                said_us: None,
                instead: Some(None),
                from: ActFrom::Skill,
                source: None,
            }
        );
        // The head is its own until it ends.
        let nod = req("s2-0", "s2", "thought", "body", "look_up");
        let taken = turns.request(&nod, &open(), &unjudged, 2);
        assert_eq!(taken, Taken::Waits);
    }

    /// What a program says of its own act goes on with it, and what a mind writes of the kind is
    /// read by nobody: a skill's light holds as long as a claim may, `off`
    /// keeps the brightness it says, and a light asked by name goes under its asker's name.
    #[test]
    fn a_programs_own_words_of_its_act_go_with_it() {
        let asked = |from: &str, kind: &str, what: &str, args: Value| {
            let mut act = req("a1", "c1", from, kind, what);
            act.action.args = serde_json::from_value(args).unwrap();
            match Turns::new().request(&act, &open(), &judged, 1) {
                Taken::Given(ask) => ask,
                other => panic!("{other:?}"),
            }
        };
        let args = json!({"source": "skill:tea", "level": 5, "lasts_ms": 15_000});
        let Ask::Light {
            light,
            lasts_us,
            source,
            ..
        } = asked("skill", "light", "off", args.clone())
        else {
            panic!("a light");
        };
        assert_eq!((&light["on"], &light["level"]), (&json!(false), &json!(5)));
        assert_eq!(
            (lasts_us, source.as_deref()),
            (15_000_000, Some("skill:tea"))
        );
        let Ask::Light {
            light,
            lasts_us,
            source,
            ..
        } = asked("thought", "light", "off", args)
        else {
            panic!("a light");
        };
        assert_eq!(
            (&light["level"], lasts_us, source),
            (&json!(LEVEL), HOLDS_US, None)
        );
        let args = json!({"to": "blue", "source": "skill:tea"});
        let Ask::Call { args, source, .. } = asked("skill", "call", "light", args) else {
            panic!("a call");
        };
        assert_eq!(
            (json!(args), source.as_deref()),
            (json!({"to": "blue"}), Some("skill:tea"))
        );
        assert!(matches!(
            asked("app", "call", "light", json!({"to": "blue"})),
            Ask::Call { source: Some(source), .. } if source == ActRequest::APP
        ));
    }

    /// The light's answer to a call goes over a dance's light, which its other lifts stay
    /// under, and the move goes on. No one else's light is one by saying so.
    #[test]
    fn the_light_that_answers_a_call_shows_over_a_dance() {
        let mut turns = Turns::new();
        let moves = req("s1-0", "s1", "thought", "body", "look_up");
        assert!(matches!(
            turns.request(&moves, &open(), &judged, 1),
            Taken::Given(_)
        ));
        let mut light = |from: &str, cause: &str| {
            let id = format!("{from}-{cause}");
            let mut act = req(&id, cause, from, "light", "white");
            act.action.args =
                serde_json::from_value(json!({"level": 5, "lasts_ms": 1_000})).unwrap();
            match turns.request(&act, &open(), &judged, 2) {
                Taken::Given(Ask::Light { priority, .. }) => priority,
                other => panic!("{other:?}"),
            }
        };
        let called = ActRequest::CALLED;
        assert_eq!(light("expression", called), Priority::Conversation);
        assert_eq!(
            light("expression", ActRequest::THINKS),
            Priority::Conversation
        );
        assert_eq!(light("expression", "notice"), Priority::Idle);
        assert_eq!(light("thought", called), Priority::Skill);
        assert_eq!(turns.held[&Device::Head].act.id, "s1-0");
    }

    /// After a stop everything of the lamp's own is held until someone calls it: the light that
    /// answers the call is not its own.
    #[test]
    fn the_light_that_answers_a_call_is_never_held() {
        let quiet = Gate {
            hold: Some(GateHold {
                scopes: vec!["all".into()],
                why: Some("stop".into()),
                word_us: None,
                told_to_wait: None,
            }),
            world_holds: vec!["all".into()],
            ..open()
        };
        for (cause, given) in [(ActRequest::CALLED, true), ("notice", false)] {
            let mut act = req("l1", cause, "expression", "light", "white");
            act.action.args =
                serde_json::from_value(json!({"level": 5, "lasts_ms": 1_000})).unwrap();
            let mut turns = Turns::new();
            turns.stop(1, 2);
            act.at_us = 10;
            let taken = turns.request(&act, &quiet, &judged, 10);
            assert_eq!(
                matches!(taken, Taken::Given(_)),
                given,
                "{cause}: {taken:?}"
            );
        }
    }

    /// Every code a request is passed over with here can be said on `act/turns`. One that a line
    /// wasn't for the lamp is told there as `held`.
    #[test]
    fn every_why_here_can_be_told() {
        let (code, _) = include_str!("turns.rs").split_once("mod tests").unwrap();
        let asides = |rest: &'static str| rest.split('"').skip(1).step_by(2);
        let whys = ["Taken::Passed(", "self.passed_new(request, "]
            .iter()
            .flat_map(|said| code.split(said).skip(1))
            .filter_map(|rest| rest.split_once(')'))
            .flat_map(|(said, _)| asides(said));
        // What is passed over later, each with its word.
        let over = code.split("passed_over").skip(1);
        let over = over.filter_map(|rest| rest.split_once(';'));
        let whys = whys.chain(over.flat_map(|(said, _)| asides(said)));
        // `held` gives its codes back, and they are passed over with further on.
        let (_, held) = code.split_once("fn held(").unwrap();
        let (held, _) = held.split_once("\n}\n").unwrap();
        let of_held = held.split("Some(\"").skip(1);
        let of_held = of_held.filter_map(|rest| rest.split_once('"').map(|(why, _)| why));
        let untold: Vec<_> = (whys.chain(of_held))
            .filter(|why| *why != "not_for_lamp" && !pai_msgs::ActTurn::WHYS.contains(why))
            .collect();
        assert_eq!(untold, Vec::<&str>::new());
    }

    /// `act/now`: the act that holds each device and those behind it, in the order they will go,
    /// by id and name; a talk without its words; and nothing once each has ended.
    #[test]
    fn what_holds_each_device_and_what_waits_is_said_in_order() {
        let mut turns = Turns::new();
        let mut asked = |id: &str, kind: &str, what: &str, line: &str, now| {
            let mut act = req(id, id, "talk", kind, what);
            act.asked_by = Some(line.into());
            act.at_us = now;
            turns.request(&act, &open(), &judged, now)
        };
        assert!(matches!(
            asked("a1", "body", "aim_desk", "line-1", 10),
            Taken::Given(_)
        ));
        assert_eq!(asked("a2", "body", "look_up", "line-1", 20), Taken::Waits);
        assert_eq!(asked("a3", "body", "look_left", "line-1", 30), Taken::Waits);
        assert!(matches!(
            asked("a4", "skill", "clock", "line-3", 40),
            Taken::Given(_)
        ));
        let mut talk = req("a5", "s1", "thought", "talk", "say good night to Linh");
        talk.action.answers = Some("line-7".into());
        turns.request(&talk, &open(), &judged, 50);
        let said = |act: &ActHeld| (act.id.clone(), act.what.clone(), act.since_us);
        let now = turns.now();
        assert_eq!(now.check(), Ok(()));
        let name = |what: &str| Some(what.to_owned());
        assert_eq!(
            now.head.now.as_ref().map(said),
            Some(("a1".into(), name("aim_desk"), 10))
        );
        let waiting: Vec<_> = now.head.waiting.iter().map(said).collect();
        assert_eq!(
            waiting,
            [
                ("a2".to_owned(), name("look_up"), 20),
                ("a3".to_owned(), name("look_left"), 30)
            ]
        );
        assert_eq!(
            now.skills.now.as_ref().map(said),
            Some(("a4".into(), name("clock"), 40))
        );
        let voice = now.voice.now.expect("the talk holds the voice");
        assert_eq!((voice.what, voice.asked_by), (None, name("line-7")));
        for id in ["a1", "a4", "a5"] {
            turns.outcome(id, &Went::Did, &open(), 60);
        }
        turns.poll(&open(), &judged, 60);
        let now = turns.now();
        assert_eq!(now.head.now.as_ref().map(said).unwrap().0, "a2");
        assert_eq!((now.voice, now.skills), Default::default());
        // A stop leaves nothing under way and nothing waiting.
        turns.stop(70, 70);
        assert_eq!(turns.now(), ActNow::default());
    }

    /// A reminder comes due in a line of the lamp's own, which no ear heard end: a stop asked for there says when it was.
    /// The answer in that same line is no more what it stops than one given since, known before the stop or not.
    #[test]
    fn a_stop_asked_for_in_the_lamps_own_line_keeps_that_lines_answer() {
        let talk = |id: &str, line: &str| {
            let mut act = req(id, line, "talk", "talk", "Stopping now.");
            (act.asked_by, act.at_us) = (Some(line.into()), 300);
            act
        };
        for (line, stays) in [("own-1", true), ("l-1", false), ("nobody-knows", false)] {
            let mut turns = Turns::new();
            turns.line_ended("l-1", 100);
            let taken = turns.request(&talk("t1", line), &open(), &judged, 300);
            assert!(matches!(taken, Taken::Given(_)), "{line}: {taken:?}");
            turns.line_stops("own-1", 200);
            turns.stop(200, 400);
            assert_eq!(turns.has("t1"), stays, "{line}");
        }
        // An end that was heard stands.
        let mut turns = Turns::new();
        turns.line_ended("l-1", 100);
        turns.line_stops("l-1", 200);
        assert_eq!(found(&turns.lines_ended, "l-1"), Some(100));
    }

    /// The model judges "Be quiet." a second after the words (contract 0.122). What was asked before
    /// them ends, by its line and not by when the act was asked, and doesn't start after them; what
    /// was asked since, under way or waiting, stays.
    #[test]
    fn a_stop_ends_what_was_asked_before_its_words_and_nothing_asked_after() {
        let asked = |id: &str, line: &str, kind: &str, what: &str, at_us: u64| {
            let mut act = req(id, line, "talk", kind, what);
            act.asked_by = Some(line.into());
            act.at_us = at_us;
            act
        };
        let mut turns = Turns::new();
        // "Dance.", "Be quiet." and "Play me a song, and nod." end at 100, 200 and 250.
        for (line, at_us) in [("l-1", 100), ("l-2", 200), ("l-3", 250)] {
            turns.line_ended(line, at_us);
        }
        let given = |taken: Taken| matches!(taken, Taken::Given(_));
        let mut request = |act: &ActRequest| turns.request(act, &open(), &judged, act.at_us);
        assert!(given(request(&asked(
            "a1",
            "l-1",
            "body",
            "look_left",
            210
        ))));
        assert!(given(request(&asked("a2", "l-3", "skill", "song", 260))));
        assert_eq!(
            request(&asked("a3", "l-1", "body", "look_up", 270)),
            Taken::Follows
        );
        // It would take the bob's place at once, but for the look to who called.
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let nod = asked("a4", "l-3", "body", "look_up", 280);
        assert_eq!(turns.request(&nod, &looking, &judged, 280), Taken::Waits);

        let stopped = turns.stop(200, 1_200);
        let waited: Vec<_> = stopped.iter().map(|act| act.id.as_str()).collect();
        assert_eq!(waited, ["a3"]);
        let now = turns.now();
        assert_eq!(now.head.now, None);
        assert_eq!(now.skills.now.unwrap().id, "a2");
        assert_eq!(now.head.waiting[0].id, "a4");
        let done = turns.poll(&open(), &judged, 1_201);
        assert!(
            matches!(&done[..], [(Some(act), Taken::Given(Ask::Move { said_us: Some(250), .. }))]
                if act.id == "a4"),
            "{done:?}"
        );
        // One for the first line that comes only now is as old as its line.
        let late = asked("a5", "l-1", "skill", "dance", 1_300);
        assert_eq!(
            turns.request(&late, &open(), &judged, 1_300),
            Taken::Passed("held")
        );
    }

    /// Signing a computer in is the talk's alone to ask, and only as one of the three things asked of
    /// it: anything else is taken as no act, never as work to start.
    #[test]
    fn an_agents_question_is_answered_by_the_talk_alone() {
        let asked = |from: &str, said: Value| {
            let mut ask = req("d0-a1", "line-1", from, "task", "answer");
            ask.asked_by = Some("line-1".into());
            ask.action.args.insert(ActRequest::ANSWER.into(), said);
            // As it comes over the bus: past the message's own check first.
            ask.check().ok()?;
            match Turns::new().request(&ask, &open(), &judged, 60) {
                Taken::Given(Ask::Task { answer, .. }) => answer,
                _ => None,
            }
        };
        let said = |words: &str| json!({"task": 7, "word": 5, "yes": true, "words": words});
        let answer = AnswerTo {
            task: 7,
            word: 5,
            yes: true,
            words: "Yes, send it.".into(),
        };
        assert_eq!(asked("talk", said("Yes, send it.")), Some(answer));
        assert_eq!(asked("talk", said(" ")), None);
        assert_eq!(asked("talk", json!({"task": 7, "words": "Yes."})), None);
        assert_eq!(asked("thought", said("Yes.")), None);
    }

    #[test]
    fn a_sign_in_is_asked_by_the_talk_alone() {
        let asked = |from: &str, sign_in: Value| {
            let mut ask = req("d0-a1", "line-1", from, "task", "sign_in");
            ask.asked_by = Some("line-1".into());
            ask.action.args.insert(ActRequest::SIGN_IN.into(), sign_in);
            match Turns::new().request(&ask, &open(), &judged, 60) {
                Taken::Given(Ask::Task { sign_in, line, .. }) => {
                    assert_eq!(line.as_deref(), Some("line-1"));
                    sign_in
                }
                _ => None,
            }
        };
        let answer = |answer: &str| json!({"id": 7, "answer": answer});
        assert_eq!(asked("talk", json!("start")), Some(SignIn::Start));
        assert_eq!(asked("talk", json!("state")), Some(SignIn::State));
        for (said, yes) in [("yes", true), ("no", false)] {
            let taken = asked("talk", answer(said));
            assert_eq!(taken, Some(SignIn::Answer { id: 7, yes }));
        }
        for wrong in [
            json!("stop"),
            json!(true),
            json!({"id": 7}),
            answer("maybe"),
        ] {
            assert_eq!(asked("talk", wrong), None);
        }
        for from in ["thought", "app", "computer", "skill", "agent"] {
            assert_eq!(asked(from, json!("start")), None, "{from}");
        }
    }

    /// "Wait" ends what a stop ends on the robot, and the work the agent does for them goes on (contract
    /// 0.346): its next move is its own to ask.
    #[test]
    fn a_wait_ends_the_moves_and_leaves_an_agents_work() {
        for waits in [true, false] {
            let mut turns = Turns::new();
            let going = json!([{"id": 7, "status": "started", "line_us": 100}]);
            turns.works_are(works('a', going));
            let mut step = req("m1", "run-1", "thought", "body", "look_up");
            (step.from, step.task) = (ActFrom::Agent, Some(7));
            let taken = turns.request(&step, &open(), &judged, 200);
            assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
            if waits {
                turns.wait(300, 300);
            } else {
                turns.stop(300, 300);
            }
            assert_eq!(turns.now().head.now, None);
            let ended = if waits { vec![] } else { vec![7] };
            assert_eq!(turns.stopped_works(), ended);
        }
    }

    /// A dance an agent runs: the move under way ends with a person's stop, and the next one, asked
    /// after it, gets no turn, however many lines were said since the dance was asked for. Work
    /// asked for since moves the lamp.
    #[test]
    fn a_skill_the_thinking_starts_by_itself_is_the_lamps_own_and_a_stop_ends_it() {
        let mut turns = Turns::new();
        let going = json!([{"id": 7, "status": "started", "line_us": 100, "skill": "act-it-out"}]);
        assert!(turns.works_are(works('a', going)).is_empty());
        let step = |id: &str| {
            let mut act = req(id, "run-1", "thought", "body", "look_left");
            (act.from, act.task) = (ActFrom::Agent, Some(7));
            act
        };
        let taken = turns.request(&step("m1"), &open(), &judged, 200);
        assert!(matches!(taken, Taken::Given(Ask::Move { .. })), "{taken:?}");
        assert!(turns.now().head.now.unwrap().asked_by.is_none());
        // What a person asks for takes the head from it.
        let mut theirs = req("p1", "line-2", "talk", "body", "look_up");
        theirs.asked_by = Some("line-2".into());
        let taken = turns.request(&theirs, &open(), &judged, 300);
        assert!(!matches!(taken, Taken::Passed(_)), "{taken:?}");
        turns.stop(400, 400);
        assert_eq!(turns.stopped_works(), [7]);
        let next = turns.request(&step("m2"), &open(), &judged, 500);
        assert_eq!(next, Taken::Passed("stopped"));
    }

    /// Between two moves of a skill's dance the head has no turn, and the dance isn't over: a nod of
    /// the thinking's, waiting or asked just there, goes once the skill has ended. A skill that
    /// moves nothing, and an agent's other work, keep it from nothing.
    #[test]
    fn the_thinkings_own_move_waits_for_a_skills_dance_to_end() {
        let said = |status: &str, skill: bool| {
            let mut work = json!({"id": 7, "status": status, "line_us": 100});
            if skill {
                work["skill"] = json!("act-it-out");
            }
            works('a', json!([work]))
        };
        let step = |id: &str| {
            let mut act = req(id, "run-1", "thought", "body", "look_left");
            (act.from, act.task) = (ActFrom::Agent, Some(7));
            act
        };
        let nod = |id: &str| req(id, id, "thought", "body", "look_up");
        for asked_in_the_gap in [false, true] {
            let mut turns = Turns::new();
            turns.works_are(said("started", true));
            given(&turns.request(&step("m1"), &open(), &judged, 200));
            if !asked_in_the_gap {
                let taken = turns.request(&nod("n1"), &open(), &judged, 210);
                assert_eq!(taken, Taken::Waits);
            }
            assert!(turns.outcome("m1", &Went::Did, &open(), 220).is_none());
            if asked_in_the_gap {
                let taken = turns.request(&nod("n1"), &open(), &judged, 230);
                assert_eq!(taken, Taken::Waits);
            }
            // Said again as under way, it is still the one that moves.
            turns.works_are(said("started", true));
            assert!(turns.poll(&open(), &judged, 240).is_empty());
            given(&turns.request(&step("m2"), &open(), &judged, 250));
            assert!(turns.outcome("m2", &Went::Did, &open(), 260).is_none());
            assert!(turns.poll(&open(), &judged, 270).is_empty());
            assert_eq!(turns.works_are(said("done", true)), [7]);
            let done = turns.poll(&open(), &judged, 280);
            assert!(
                matches!(&done[..], [(Some(own), Taken::Given(_))] if own.id == "n1"),
                "{done:?}"
            );
        }
        for (skill, moves) in [(true, false), (false, true)] {
            let mut turns = Turns::new();
            turns.works_are(said("started", skill));
            if moves {
                given(&turns.request(&step("m1"), &open(), &judged, 200));
                assert!(turns.outcome("m1", &Went::Did, &open(), 210).is_none());
            }
            given(&turns.request(&nod("n1"), &open(), &judged, 220));
        }
        // A run of `pai-skills`, which has the skills' turn until it ends.
        let mut turns = Turns::new();
        let run = req("r1", "s1", "thought", "skill", "dance");
        given(&turns.request(&run, &open(), &judged, 1));
        let mut bob = req("r1-1", "r1", "thought", "body", "look_left");
        bob.from = ActFrom::Skill;
        given(&turns.request(&bob, &open(), &judged, 2));
        turns.outcome("r1-1", &Went::Did, &open(), 3);
        assert_eq!(turns.request(&nod("n1"), &open(), &judged, 4), Taken::Waits);
        assert!(turns.poll(&open(), &judged, 5).is_empty());
        turns.outcome("r1", &Went::Did, &open(), 6);
        assert_eq!(turns.poll(&open(), &judged, 7).len(), 1);
    }

    #[test]
    fn an_agents_next_move_after_a_stop_gets_no_turn_by_when_its_work_was_asked_for() {
        let mut turns = Turns::new();
        // As `pai-tasks` says it: whoever started it, a computer's tab or the talk.
        let mut said = Vec::new();
        let mut work = |turns: &mut Turns, line: &str, line_us: u64, id: u64| {
            said.push(json!({"id": id, "status": "started", "line_us": line_us, "cause": line}));
            assert!(turns.works_are(works('a', json!(said))).is_empty());
        };
        let step = |id: &str, task: u64, at_us: u64| {
            let mut act = req(id, "run-1", "thought", "body", "look_left");
            (act.from, act.task, act.at_us) = (ActFrom::Agent, Some(task), at_us);
            act
        };
        // Work nobody said: a stop could have ended it, so nothing of it moves the lamp.
        assert_eq!(
            turns.request(&step("s0", 9, 50), &open(), &judged, 50),
            Taken::Passed("unknown_work")
        );
        work(&mut turns, "line-1", 100, 7);
        for n in 0..(SEEN_MOST as u64 + 5) {
            turns.line_ended(&format!("other-{n}"), 200 + n);
        }
        let stop_us = 10_000;
        let first = step("s1", 7, 9_000);
        let taken = turns.request(&first, &open(), &judged, 9_000);
        assert!(matches!(taken, Taken::Given(Ask::Move { .. })), "{taken:?}");
        assert_eq!(turns.acts_of(7), ["s1"]);
        assert_eq!(
            turns.now().head.now.unwrap().asked_by.as_deref(),
            Some("line-1")
        );

        turns.stop(stop_us, stop_us + 1_000);
        assert_eq!(turns.now(), ActNow::default());
        let next = step("s2", 7, stop_us + 2_000);
        assert_eq!(
            turns.request(&next, &open(), &judged, stop_us + 2_000),
            Taken::Passed("stopped")
        );
        // Asked for since, then stopped by its number.
        work(&mut turns, "line-2", stop_us + 3_000, 8);
        let since = step("s3", 8, stop_us + 4_000);
        let taken = turns.request(&since, &open(), &judged, stop_us + 4_000);
        assert!(matches!(taken, Taken::Given(Ask::Move { .. })), "{taken:?}");
        turns.work_over(8);
        let late = step("s4", 8, stop_us + 5_000);
        assert_eq!(
            turns.request(&late, &open(), &judged, stop_us + 5_000),
            Taken::Passed("stopped")
        );
    }

    /// A person's stop ends the work whose act it cuts, and a skill on the robot also between two
    /// moves and before its first. Work with nothing on the robot goes on, and so does what was
    /// asked for since; what ended by itself is not ended again.
    #[test]
    fn a_stop_ends_the_work_it_cuts_and_a_skill_on_the_robot() {
        const LINE_US: u64 = 100;
        const STOP_US: u64 = 1_000;
        // Work 7, asked for in a line that ended at `line_us`, as `pai-tasks` says it.
        let said = |skill: bool, status: &str, line_us: u64| {
            let mut work =
                json!({"id": 7, "status": status, "line_us": line_us, "cause": "line-1"});
            if skill {
                work["skill"] = json!("a-dance");
            }
            works('a', json!([work]))
        };
        let started = |skill: bool, line_us: u64| {
            let mut turns = Turns::new();
            assert!(turns.works_are(said(skill, "started", line_us)).is_empty());
            turns
        };
        let moves = |turns: &mut Turns, now_us: u64| {
            let mut act = req("s1", "run-1", "thought", "body", "look_left");
            (act.from, act.task, act.at_us) = (ActFrom::Agent, Some(7), now_us);
            let taken = turns.request(&act, &open(), &judged, now_us);
            assert!(matches!(taken, Taken::Given(Ask::Move { .. })), "{taken:?}");
        };
        let ends = |turns: &mut Turns| {
            turns.stop(STOP_US, STOP_US + 5);
            let ended = turns.stopped_works();
            // A second stop finds nothing more to end.
            turns.stop(STOP_US + 10, STOP_US + 15);
            assert_eq!(turns.stopped_works(), Vec::<u64>::new());
            ended
        };
        for (skill, moved, over, ended) in [
            (false, true, false, vec![7]),
            (true, true, false, vec![7]),
            // Its move is over, and the next one not asked yet.
            (false, true, true, vec![]),
            (true, true, true, vec![7]),
            // It hasn't moved yet.
            (false, false, false, vec![]),
            (true, false, false, vec![7]),
        ] {
            let mut turns = started(skill, LINE_US);
            if moved {
                moves(&mut turns, 200);
            }
            if over {
                turns.outcome("s1", &Went::Did, &open(), 300);
            }
            assert_eq!(ends(&mut turns), ended, "{skill}, {moved}, {over}");
            // Still said as under way until its agent has let go of it: ended once all the same.
            turns.works_are(said(skill, "started", LINE_US));
            assert_eq!(turns.stopped_works(), Vec::<u64>::new());
        }
        // One that `pai-tasks` first says after the stop is ended then.
        let mut turns = Turns::new();
        assert_eq!(ends(&mut turns), Vec::<u64>::new());
        turns.works_are(said(true, "started", LINE_US));
        assert_eq!(turns.stopped_works(), [7]);
        // Done before the stop, or asked for after its words.
        let mut turns = started(true, LINE_US);
        turns.works_are(said(true, "done", LINE_US));
        assert_eq!(ends(&mut turns), Vec::<u64>::new());
        let mut turns = started(true, STOP_US + 50);
        turns.stop(STOP_US, STOP_US + 60);
        assert_eq!(turns.stopped_works(), Vec::<u64>::new());
    }

    fn works(store: char, tasks: Value) -> TasksProgress {
        let store = store.to_string().repeat(32);
        let said: TasksProgress =
            serde_json::from_value(json!({"store_id": store, "tasks": tasks})).unwrap();
        said.check().unwrap();
        said
    }

    /// The agent of a work the lamp began by itself hears the end of its act before it is read here, and asks for the next:
    /// that follows. Another work's is not of the same plan, and one that a stop ended leaves nothing to follow.
    #[test]
    fn a_works_next_act_follows_the_one_whose_end_isnt_read_yet() {
        let step = |id: &str, task: u64, kind: &str, what: &str| {
            let mut act = req(id, "run-1", "thought", kind, what);
            (act.from, act.cause, act.task) = (ActFrom::Agent, None, Some(task));
            act
        };
        let dances = || {
            let mut turns = Turns::new();
            turns.knows(["bob".to_owned(), "tilt".to_owned()].into_iter());
            let work = |id: u64| json!({"id": id, "status": "started", "skill": "act-it-out", "line_us": 100});
            turns.works_are(works('a', json!([work(7), work(8)])));
            given(&turns.request(&step("m1", 7, "act", "bob"), &open(), &judged, 200));
            let taken = turns.request(&step("m2", 7, "act", "tilt"), &open(), &judged, 210);
            assert_eq!(taken, Taken::Follows);
            turns
        };
        let mut turns = dances();
        let other = turns.request(&step("o1", 8, "act", "tilt"), &open(), &judged, 220);
        assert_eq!(other, Taken::Passed("busy"));
        assert!(turns.poll(&open(), &judged, 225).is_empty());
        let next = turns.outcome("m1", &Went::Did, &open(), 230);
        assert_eq!(next.map(|ask| ask.id().to_owned()).as_deref(), Some("m2"));
        assert_eq!(turns.now().head.now.unwrap().id, "m2");
        let mut turns = dances();
        turns.outcome("m1", &Went::Failed, &open(), 230);
        let over: Vec<_> = turns
            .passed_over()
            .into_iter()
            .map(|(act, why)| (act.id, why))
            .collect();
        assert_eq!(over, [("m2".to_owned(), "before_ended")]);
        let mut turns = dances();
        let held: Vec<_> = turns.stop(500, 500).into_iter().map(|act| act.id).collect();
        assert_eq!(held, ["m2"]);
    }

    /// Work ends once, whatever is said of it again, and what its own door took back stays so. A
    /// number is its store's: with another store the same one is other work.
    #[test]
    fn work_that_goes_no_more_is_told_once_and_a_number_is_its_stores() {
        let said = |status: &str| {
            json!([{"id": 7, "status": status, "line_us": 100},
                {"id": 8, "status": "started", "line_us": 200, "cause": "line-2"}])
        };
        let mut turns = Turns::new();
        let mut asked = 0;
        let mut moves = |turns: &mut Turns, task: u64| {
            asked += 1;
            let mut act = req(
                &format!("s{asked}"),
                "run-1",
                "thought",
                "body",
                "look_left",
            );
            (act.from, act.task) = (ActFrom::Agent, Some(task));
            let taken = turns.request(&act, &open(), &judged, 900);
            turns.outcome(&act.id, &Went::Did, &open(), 900);
            match taken {
                Taken::Passed(why) => why,
                _ => "goes",
            }
        };
        assert!(turns.works_are(works('a', said("started"))).is_empty());
        assert_eq!(
            (moves(&mut turns, 7), moves(&mut turns, 8)),
            ("goes", "goes")
        );
        let mut pending = said("started");
        pending[0]["stop_requested"] = true.into();
        assert_eq!(turns.works_are(works('a', pending)), [7]);
        assert_eq!(
            (moves(&mut turns, 7), moves(&mut turns, 8)),
            ("stopped", "goes")
        );
        assert!(turns.works_are(works('a', said("done"))).is_empty());
        assert!(turns.works_are(works('a', said("done"))).is_empty());
        assert_eq!(
            (moves(&mut turns, 7), moves(&mut turns, 8)),
            ("stopped", "goes")
        );
        // It is taken up again.
        assert!(turns.works_are(works('a', said("started"))).is_empty());
        assert_eq!(moves(&mut turns, 7), "goes");
        turns.work_over(8);
        assert!(turns.works_are(works('a', said("started"))).is_empty());
        assert_eq!(
            (moves(&mut turns, 7), moves(&mut turns, 8)),
            ("goes", "stopped")
        );
        assert_eq!(turns.works_are(works('b', said("started"))), [7, 8]);
        assert_eq!(
            (moves(&mut turns, 7), moves(&mut turns, 8)),
            ("goes", "goes")
        );
        assert_eq!(turns.works_are(works('b', json!([]))), [7, 8]);
        assert_eq!(moves(&mut turns, 7), "unknown_work");
    }

    /// The lamp's own move, begun between the words of a stop and the stop, ends with it: its ask
    /// says no person's time, so the body ends it, and its turn is over.
    #[test]
    fn the_lamps_own_move_begun_after_the_words_of_a_stop_says_nobody_asked() {
        let mut own = req("s1-0", "s1", "thought", "body", "look_up");
        own.at_us = 300;
        let mut turns = Turns::new();
        let taken = turns.request(&own, &open(), &unjudged, 300);
        assert!(
            matches!(
                &taken,
                Taken::Given(Ask::Move {
                    said_us: None,
                    asked_at_us: 300,
                    ..
                })
            ),
            "{taken:?}"
        );
        assert!(turns.stop(200, 1_200).is_empty());
        assert_eq!(turns.now(), ActNow::default());
    }

    /// A person's yes to what a skill asks (contract 0.320) goes on from the talk, for a line of
    /// theirs, and from nobody else.
    #[test]
    fn a_yes_goes_on_to_a_skill_from_the_talk_alone() {
        for (from, line, passes) in [
            ("talk", Some("line-1"), true),
            ("talk", None, false),
            ("thought", None, false),
            ("app", Some("line-1"), false),
            ("computer", Some("line-1"), false),
            ("skill", Some("line-1"), false),
        ] {
            let mut act = req("a1", "line-1", from, "skill", "prepare-unplug");
            act.asked_by = line.map(str::to_owned);
            for name in [pai_msgs::SkillsRunRequest::SAID_YES, "on"] {
                act.action.args.insert(name.into(), json!(true));
            }
            let taken = Turns::new().request(&act, &open(), &judged, 10);
            let Ask::Skill { args, .. } = given(&taken) else {
                panic!("{from}: {taken:?}");
            };
            let sent = match passes {
                true => json!({"said_yes": true, "on": true}),
                false => json!({"on": true}),
            };
            assert_eq!(*args, sent, "{from} {line:?}");
        }
    }

    /// "Stand up tall" while a dance someone asked for still runs: `pai-skills` runs both, so the
    /// second goes to it at once. The lamp's own idea of a skill doesn't.
    #[test]
    fn a_skill_a_person_asks_for_waits_for_no_other() {
        let mut turns = Turns::new();
        for (id, skill, line) in [("a1", "dance", "line-1"), ("a2", "pose", "line-2")] {
            let mut act = req(id, line, "talk", "skill", skill);
            act.asked_by = Some(line.into());
            let taken = turns.request(&act, &open(), &judged, 10);
            assert!(matches!(given(&taken), Ask::Skill { .. }), "{taken:?}");
        }
        let own = req("s1-0", "s1", "thought", "skill", "clock");
        let taken = turns.request(&own, &open(), &judged, 20);
        assert_eq!(taken, Taken::Passed("busy"));
    }

    /// An asker takes back its own act and no other's: one that waits leaves the queue and the rest
    /// keep their order; one that holds the head holds it until its outcome comes.
    #[test]
    fn an_asker_takes_back_its_own_act_waiting_or_under_way() {
        let mut turns = Turns::new();
        for (id, what) in [("a1", "aim_desk"), ("a2", "look_up"), ("a3", "look_left")] {
            let mut act = req(id, id, "talk", "body", what);
            act.asked_by = Some("line-1".into());
            turns.request(&act, &open(), &unjudged, 0);
        }
        let talk = ActFrom::Talk;
        assert_eq!(turns.withdraw("a2", ActFrom::Thought), Withdrawn::Over);
        assert!(
            matches!(turns.withdraw("a2", talk), Withdrawn::Waited(act) if act.id == "a2"),
            "it waited"
        );
        assert_eq!(turns.withdraw("a2", talk), Withdrawn::Over);
        assert_eq!(turns.withdraw("a1", talk), Withdrawn::Holds(Device::Head));
        assert_eq!(turns.now().head.now.unwrap().id, "a1", "until it has ended");
        turns.outcome("a1", &Went::Cut, &open(), 1);
        let done = turns.poll(&open(), &unjudged, 1);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(_))] if next.id == "a3"),
            "{done:?}"
        );
        // One waiting for its line's verdict is taken back too.
        let mut answer = req("s1-0", "s1", "thought", "talk", "it is noon");
        answer.action.answers = Some("line-9".into());
        assert_eq!(turns.request(&answer, &open(), &unjudged, 2), Taken::Waits);
        let taken = turns.withdraw("s1-0", ActFrom::Thought);
        assert!(matches!(taken, Withdrawn::Waited(_)), "{taken:?}");
    }

    /// A person's change of a reminder goes on with whose it is; a hold on sound holds the lamp's
    /// own, but not a person's nor a skill's step, whose run was weighed before it.
    #[test]
    fn a_reminder_is_asked_with_whose_it_is_and_held_as_what_it_does() {
        let quiet = Gate {
            hold: Some(GateHold {
                scopes: vec!["speak".into()],
                why: None,
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        for (from, asked_by, given) in [
            ("talk", Some("line-1"), true),
            ("app", Some("a1"), true),
            ("skill", None, true),
            ("talk", None, false),
        ] {
            let mut turns = Turns::new();
            let mut set = req("a1", "line-1", from, "call", "set_timer");
            set.asked_by = asked_by.map(str::to_owned);
            set.caller = Some(pai_msgs::ScheduleCaller {
                setter: Some("p-0123456789abcdef".into()),
                ..Default::default()
            });
            assert_eq!(set.check(), Ok(()));
            let taken = turns.request(&set, &quiet, &|_| None, 5);
            if !given {
                assert_eq!(taken, Taken::Passed("held"), "{from}");
                continue;
            }
            let Taken::Given(Ask::Call { name, caller, .. }) = &taken else {
                panic!("{from}: {taken:?}");
            };
            assert_eq!((name.as_str(), caller), ("set_timer", &set.caller));
        }
        // Only a timer's or a reminder's change has one.
        let mut volume = req("a2", "line-1", "talk", "call", "volume_up");
        volume.caller = Some(pai_msgs::ScheduleCaller::default());
        assert!(volume.check().is_err());
    }

    /// A note goes to memory at once, whatever holds the lamp and whatever else is asked, each of
    /// a step's own and once: its words as one line, about whom it says.
    #[test]
    fn a_note_goes_to_memory_whatever_holds_the_lamp() {
        let mut turns = Turns::new();
        turns.stop(1_000, 1_000);
        let mut about = req("s1-1", "s1", "thought", "note", "likes tea");
        about.action.args.insert("about".into(), json!("owner"));
        about.asked_by = Some("line-1".into());
        for (request, who) in [
            (
                req("s1-0", "s1", "thought", "note", "the window is open"),
                None,
            ),
            (about, Some("owner")),
        ] {
            // Nothing is heard of the gate: every other act of its own is held.
            let taken = turns.request(&request, &Gate::default(), &unjudged, 5);
            let Taken::Given(Ask::Note(note)) = &taken else {
                panic!("{taken:?}");
            };
            assert_eq!(note.check(), Ok(()));
            assert_eq!(
                (
                    note.id.as_str(),
                    note.cause.as_str(),
                    note.what.as_str(),
                    note.about.as_deref()
                ),
                (request.id.as_str(), "s1", request.action.what.as_str(), who)
            );
            assert_eq!(
                turns.request(&request, &Gate::default(), &unjudged, 6),
                Taken::Passed("seen")
            );
        }
    }

    /// A computer's next line or clip waits for its last one, which keeps the voice and its end: taking its place, it
    /// left nobody to say how the last one went, and an app that plays a song clip by clip was told `uncertain` and
    /// stopped (tc69's #13479). Of its moves the newer one is what it wants now.
    #[test]
    fn a_computers_next_clip_waits_for_its_last() {
        for source in ["control:c_1", "bridge-demo"] {
            let clip = |id: &str| {
                let mut clip = req(id, id, "computer", "talk", "say");
                let args = [("source", source), ("file", "/tmp/la.wav")];
                clip.action.args = args.map(|(name, value)| (name.into(), json!(value))).into();
                clip
            };
            let mut turns = Turns::new();
            let voice = |turns: &Turns| {
                let voice = turns.now().voice;
                let waiting: Vec<_> = voice.waiting.into_iter().map(|act| act.id).collect();
                (voice.now.map(|act| act.id), waiting)
            };
            let first = turns.request(&clip("one"), &open(), &judged, 10);
            assert!(matches!(first, Taken::Given(Ask::Say { .. })), "{first:?}");
            assert_eq!(
                turns.request(&clip("two"), &open(), &judged, 20),
                Taken::Waits
            );
            assert_eq!(voice(&turns), (Some("one".into()), vec!["two".into()]));
            turns.outcome("one", &Went::Did, &open(), 30);
            let next = turns.poll(&open(), &judged, 40);
            assert!(
                matches!(&next[..], [(Some(two), Taken::Given(Ask::Say { .. }))] if two.id == "two"),
                "{next:?}"
            );
            assert_eq!(voice(&turns), (Some("two".into()), vec![]));
        }
    }

    /// A computer's move goes while it has the head and whatever the lamp's own holds are, below a
    /// talk. It takes the place of its own last one, another computer's and the lamp's own.
    #[test]
    fn a_computers_newer_move_takes_its_last_ones_place() {
        let moves = |id: &str, source: &str| {
            let mut nod = req(id, "c-1", "computer", "body", "look_up");
            nod.action.args.insert("source".into(), json!(source));
            nod
        };
        let leased = Gate {
            head_leased: true,
            hold: Some(GateHold {
                scopes: vec!["move".into()],
                why: Some("asleep".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        let mut turns = Turns::default();
        let ask = |turns: &mut Turns, nod: &ActRequest, at| match turns
            .request(nod, &leased, &judged, at)
        {
            Taken::Given(Ask::Move {
                priority,
                instead,
                source,
                ..
            }) => {
                assert_eq!(source.as_deref(), nod.source(), "under its own name");
                Ok((priority, instead))
            }
            other => Err(format!("{other:?}")),
        };
        let first = ask(&mut turns, &moves("m1", "control:c_1"), 10);
        assert_eq!(first, Ok((Priority::Skill, Some(None))));
        let newer = ask(&mut turns, &moves("m2", "control:c_1"), 20);
        assert_eq!(newer, Ok((Priority::Skill, Some(Some("m1".into())))));
        let others = ask(&mut turns, &moves("m3", "control:c_2"), 30);
        assert_eq!(others, Ok((Priority::Skill, Some(Some("m2".into())))));
        // A developer's program has no such hold of the head, and nobody takes it from a person.
        let program = ask(&mut turns, &moves("m4", "bridge-demo"), 40);
        assert_eq!(program, Err("Passed(\"busy\")".into()));
        for (asked_by, taken) in [(None, true), (Some("line-7".to_owned()), false)] {
            let mut turns = Turns::default();
            let mut dance = req("d1", "s-1", "thought", "body", "look_up");
            dance.asked_by = asked_by;
            assert!(matches!(
                turns.request(&dance, &open(), &judged, 10),
                Taken::Given(_)
            ));
            let over = ask(&mut turns, &moves("m5", "control:c_1"), 20);
            assert_eq!(over.is_ok(), taken, "{over:?}");
        }
        // A program names a priority of its own, never over a talk's.
        for (named, priority) in [
            ("idle", Priority::Idle),
            ("conversation", Priority::Conversation),
            ("person", Priority::Conversation),
        ] {
            let mut nod = moves("p1", "control:c_1");
            nod.action.args.insert("priority".into(), json!(named));
            let taken = ask(&mut Turns::default(), &nod, 35);
            assert_eq!(taken, Ok((priority, Some(None))));
        }
        // The talk's move goes before it.
        let gate = Gate {
            head_leased: true,
            ..open()
        };
        let mut nod = req("t1", "line-7", "talk", "body", "look_up");
        nod.asked_by = Some("line-7".into());
        assert!(matches!(
            turns.request(&nod, &gate, &judged, 40),
            Taken::Given(_)
        ));
    }

    /// A program's gesture asked at a talk's level holds the head as a talk's move does, and a call by
    /// the lamp's name still takes it (the laptop team on #12831, 8061082778): the look says it takes
    /// the gesture's place, so the body doesn't weigh the two equal claims and drop the look.
    #[test]
    fn a_call_by_name_takes_the_head_from_a_programs_gesture() {
        let mut gesture = req("p1", "c-1", "computer", "body", "look_up");
        gesture
            .action
            .args
            .insert("source".into(), json!("bridge-demo"));
        gesture
            .action
            .args
            .insert("priority".into(), json!("conversation"));
        let mut turns = Turns::default();
        let taken = turns.request(&gesture, &open(), &judged, 10);
        assert!(
            matches!(
                given(&taken),
                Ask::Move {
                    priority: Priority::Conversation,
                    ..
                }
            ),
            "{taken:?}"
        );
        let taken = turns.request(&turn_to("a1", Some("called")), &open(), &judged, 20);
        assert!(
            matches!(
                given(&taken),
                Ask::Move { priority: Priority::Conversation, instead: Some(Some(gesture)), .. }
                    if gesture == "p1"
            ),
            "{taken:?}"
        );
        // While a move plays that came another way (`body/now`'s `other`), no ask can name it: the
        // call says nothing, and the claims rank the two, as a talk's goes before a socket's.
        let other = Gate {
            head_reflex: true,
            ..open()
        };
        let taken = Turns::default().request(&turn_to("a3", Some("called")), &other, &judged, 20);
        assert!(
            matches!(given(&taken), Ask::Move { instead: None, .. }),
            "{taken:?}"
        );
        // Attention's other turns given here already said so; the call was the one that didn't.
        let mut turns = Turns::default();
        turns.request(&gesture, &open(), &judged, 10);
        let taken = turns.request(&turn_to("a2", Some("arrived")), &open(), &judged, 20);
        assert!(
            matches!(given(&taken), Ask::Move { instead: Some(Some(gesture)), .. } if gesture == "p1"),
            "{taken:?}"
        );
    }

    /// The body looks to who called just after an act was given its turn: the first move of what a
    /// person asked for waits for the look's end, and so does that of one marked in the answer. One of the
    /// lamp's own is passed over, as before.
    #[test]
    fn a_step_of_a_persons_act_waits_for_the_look_to_a_caller() {
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let marked: pai_msgs::ActWhen =
            serde_json::from_value(json!({"of": "line-1", "mark": "m1"})).unwrap();
        for (asked_by, when, during) in [
            (Some("line-1"), None, Taken::Waits),
            (None, Some(marked), Taken::Waits),
            (None, None, Taken::Passed("busy")),
        ] {
            let mut turns = Turns::new();
            turns.library = std::iter::once("sway".to_owned()).collect();
            let mut act = req("a1", "line-1", "talk", "act", "sway");
            act.asked_by = asked_by.map(str::to_owned);
            act.when = when;
            let given = turns.request(&act, &open(), &unjudged, 0);
            assert!(matches!(given, Taken::Given(_)), "{given:?}");
            let mut nod = req("act-1-0", "a1", "talk", "body", "look_up");
            nod.asked_by = act.asked_by.clone();
            assert_eq!(turns.step(&act, &nod, &looking, 1), during);
            let after = turns.step(&act, &nod, &open(), 2);
            assert!(matches!(after, Taken::Given(_)), "{after:?}");
        }
    }

    /// While the body looks to someone who called, the head isn't free: the dance they ask for
    /// waits and goes as the look ends, a step's next move with it, and the lamp's own new idea
    /// waits behind it.
    #[test]
    fn a_dance_asked_during_the_look_to_a_caller_goes_as_the_look_ends() {
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let mut turns = Turns::new();
        let mut dance = req("a1", "line-1", "talk", "body", "aim_desk");
        dance.asked_by = Some("line-1".into());
        assert_eq!(turns.request(&dance, &looking, &unjudged, 0), Taken::Waits);
        let nod = req("s1-0", "s1", "thought", "body", "look_up");
        assert_eq!(turns.request(&nod, &looking, &unjudged, 1), Taken::Waits);
        assert!(turns.poll(&looking, &unjudged, 2).is_empty());
        let done = turns.poll(&open(), &unjudged, 3);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(_))] if next.id == "a1"),
            "{done:?}"
        );
        // A step's second move, whose first ended just as someone called.
        let mut turns = Turns::new();
        for (id, taken) in [("s2-0", true), ("s2-1", false)] {
            let next = turns.request(
                &req(id, "s2", "thought", "body", "look_up"),
                &open(),
                &unjudged,
                4,
            );
            assert_eq!(matches!(next, Taken::Given(_)), taken, "{next:?}");
        }
        assert_eq!(turns.outcome("s2-0", &Went::Did, &looking, 5), None);
        assert!(turns.poll(&looking, &unjudged, 6).is_empty());
        let done = turns.poll(&open(), &unjudged, 7);
        assert!(
            matches!(&done[..], [(None, Taken::Given(ask))] if ask.id() == "s2-1"),
            "{done:?}"
        );
    }

    /// Each move says which one it takes the place of: none on a free head, the lamp's own that a
    /// person's ask cuts, the one the body still plays past its turn here. Beside a move asked of the
    /// body by another it says nothing, and the claims rank the two.
    #[test]
    fn a_move_says_which_one_it_takes_the_place_of() {
        let instead = |taken: &Taken| match taken {
            Taken::Given(Ask::Move { instead, .. }) => instead.clone(),
            other => panic!("{other:?}"),
        };
        let playing = |id: &str| Gate {
            head_plays: Some(id.into()),
            ..open()
        };
        let own = |id: &str| req(id, id, "thought", "body", "look_up");
        let mut turns = Turns::new();
        let first = turns.request(&own("s1-0"), &open(), &unjudged, 1);
        assert_eq!(instead(&first), Some(None));
        let mut dance = req("a1", "line-1", "talk", "body", "aim_desk");
        dance.asked_by = Some("line-1".into());
        let cuts = turns.request(&dance, &playing("s1-0"), &unjudged, 2);
        assert_eq!(instead(&cuts), Some(Some("s1-0".into())));
        // The end of the one it cut isn't the dance's.
        assert_eq!(turns.outcome("s1-0", &Went::Cut, &open(), 3), None);
        let later = 3 + MOVE_HOLDS_US;
        let after = turns.request(&own("s2-0"), &playing("a1"), &unjudged, later);
        assert_eq!(instead(&after), Some(Some("a1".into())));
        // Refused, so the body still plays the one before it.
        assert_eq!(turns.outcome("s2-0", &Went::Dropped, &open(), later), None);
        let again = turns.request(&own("s3-0"), &playing("a1"), &unjudged, later);
        assert_eq!(instead(&again), Some(Some("a1".into())));
        assert_eq!(turns.outcome("s3-0", &Went::Did, &open(), later), None);
        let beside = turns.request(&own("s4-0"), &playing("run-7-0"), &unjudged, later);
        assert_eq!(instead(&beside), None);
    }

    /// Somebody arrives, the lamp stands up to look at them, and they call it and ask for a dance before
    /// it stands. The body refuses the turn to the caller for the look that waits, and names it: the
    /// dance takes that look's place. Naming none, it was refused too (`playing`), and nobody danced.
    #[test]
    fn what_a_refused_move_stood_behind_still_has_the_head() {
        let look = |id: &str, why: &str| {
            let mut look = req(id, "attention", "attention", "body", "look");
            look.action.args.insert("why".into(), json!(why));
            look
        };
        let end = |ask: &str, outcome: &str, by_ask: Option<&str>| -> RobotOutcome {
            serde_json::from_value(json!({
                "ask": ask, "cause": "attention", "who": "body", "what": "move.look_at_face",
                "outcome": outcome, "why": (outcome != "did").then_some("outranked"),
                "by": by_ask.map(|_| "pai-act"), "by_ask": by_ask, "at_us": 3, "took_ms": 1,
            }))
            .unwrap()
        };
        let instead = |refused: &RobotOutcome, over: Option<&str>| {
            let mut turns = Turns::new();
            // The first one's turn is over here by the time they call.
            let called = 1 + MOVE_HOLDS_US;
            for (look, at) in [
                (look("look-1", "arrived"), 1),
                (look("look-2", "called"), called),
            ] {
                let taken = turns.request(&look, &open(), &unjudged, at);
                assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
            }
            turns.refused(refused);
            turns.outcome(&refused.ask, &refused.outcome, &open(), called);
            if let Some(over) = over {
                turns.outcome(over, &Went::Did, &open(), called);
            }
            let mut dance = req("a1", "line-1", "talk", "body", "aim_desk");
            dance.asked_by = Some("line-1".into());
            match turns.request(&dance, &open(), &unjudged, called) {
                Taken::Given(Ask::Move { instead, .. }) => instead,
                other => panic!("{other:?}"),
            }
        };
        let refused = end("look-2", "dropped", Some("look-1"));
        assert_eq!(instead(&refused, None), Some(Some("look-1".into())));
        // That look is over by then: nothing has the head.
        assert_eq!(instead(&refused, Some("look-1")), Some(None));
        // Refused for nobody's move, one not asked here, or done: none is named.
        for other in [
            end("look-2", "dropped", None),
            end("look-2", "dropped", Some("run-7-0")),
            end("look-2", "did", None),
        ] {
            assert_eq!(instead(&other, None), Some(None), "{other:?}");
        }
    }

    /// While the voice answers a person, the lamp's own remark is let go and an answer the stream asks
    /// for waits; it goes once the voice answers nobody.
    #[test]
    fn an_answer_the_voice_gives_holds_the_voice() {
        let called = |_: &str| Some(true);
        let own = |id: &str| req(id, id, "thought", "talk", "say it rains");
        let mut turns = Turns::new();
        turns.answering(Some(("line-2", 2)));
        turns.answering(Some(("line-2", 3)));
        let now = turns.now().voice.now.unwrap();
        assert_eq!((now.id.as_str(), now.since_us), ("line-2", 2));
        assert_eq!(
            turns.request(&own("s1-0"), &open(), &called, 3),
            Taken::Waits
        );
        let mut answer = own("s2-0");
        answer.action.answers = Some("line-3".into());
        assert_eq!(turns.request(&answer, &open(), &called, 4), Taken::Waits);
        // The one the voice answers is the talker's to take as said.
        let mut same = own("s3-0");
        same.action.answers = Some("line-2".into());
        let taken = turns.request(&same, &open(), &called, 5);
        assert!(matches!(taken, Taken::Given(Ask::Talk { .. })), "{taken:?}");
        assert_eq!(turns.outcome("s3-0", &Went::Dropped, &open(), 6), None);
        assert!(turns.poll(&open(), &called, 7).is_empty());
        turns.answering(None);
        assert_eq!(turns.now().voice.now, None);
        let done = turns.poll(&open(), &called, 8);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(_))] if next.id == "s2-0"),
            "{done:?}"
        );
        // The lamp's own remark comes last of all, once that answer has ended too.
        assert!(turns.poll(&open(), &called, 9).is_empty());
        assert_eq!(turns.outcome("s2-0", &Went::Did, &open(), 10), None);
        let done = turns.poll(&open(), &called, 11);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(_))] if next.id == "s1-0"),
            "{done:?}"
        );
    }

    /// Somebody comes in while the lamp answers (tests-9674's `mind-arrives`): the hello waits for
    /// the answer to end. Of two remarks only the newer waits, and the older's asker is told; a hold
    /// that came meanwhile passes it over, told as well; a stop ends it, and its asker can take it back.
    #[test]
    fn the_lamps_own_remark_waits_for_its_answer_to_end() {
        let own = |id: &str| req(id, id, "thought", "talk", "say hello to who came in");
        let answering = || {
            let mut turns = Turns::new();
            turns.answering(Some(("line-2", 2)));
            assert_eq!(
                turns.request(&own("s1-0"), &open(), &judged, 3),
                Taken::Waits
            );
            turns
        };
        let mut turns = answering();
        assert_eq!(turns.now().voice.waiting[0].id, "s1-0");
        assert_eq!(
            turns.request(&own("s2-0"), &open(), &judged, 4),
            Taken::Waits
        );
        let over = turns.passed_over();
        assert!(matches!(&over[..], [(older, "withdrawn")] if older.id == "s1-0"));
        assert!(turns.poll(&open(), &judged, 5).is_empty());
        turns.answering(None);
        let done = turns.poll(&open(), &judged, 6);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(Ask::Talk { .. }))] if next.id == "s2-0"),
            "{done:?}"
        );
        assert!(turns.now().voice.waiting.is_empty());

        // The answer is over, and before the remark has gone the lamp has a newer one.
        let mut turns = answering();
        turns.answering(None);
        let newer = turns.request(&own("s2-0"), &open(), &judged, 4);
        assert!(matches!(newer, Taken::Given(_)), "{newer:?}");
        assert_eq!(turns.passed_over().len(), 1);

        let mut turns = answering();
        turns.answering(None);
        let quiet = Gate {
            may_say: Some(GateMaySay::of(MaySay::Nothing)),
            ..open()
        };
        let done = turns.poll(&quiet, &judged, 5);
        assert!(
            matches!(&done[..], [(Some(_), Taken::Passed("shut"))]),
            "{done:?}"
        );

        let mut turns = answering();
        assert_eq!(turns.stop(5, 5).len(), 1);
        let mut turns = answering();
        let back = turns.withdraw("s1-0", ActFrom::Thought);
        assert!(matches!(back, Withdrawn::Waited(_)));
        turns.answering(None);
        assert!(turns.poll(&open(), &judged, 6).is_empty());
    }

    /// The nod, then the peek: a move the thinking asks while another has the head waits for its end.
    /// Its step's moves wait as one plan; a newer step's take their place, and the older's asker is
    /// told. What a person asks for goes first. A hold passes them over, a stop ends them, and their
    /// asker can take one back.
    #[test]
    fn the_thinkings_own_move_waits_for_the_one_before_it_to_end() {
        let own = |id: &str, step: &str, what: &str| req(id, step, "thought", "body", what);
        let nodding = || {
            let mut turns = Turns::new();
            let nod = turns.request(&own("s1-0", "s1", "look_up"), &open(), &judged, 1);
            assert!(matches!(nod, Taken::Given(_)));
            for (n, what) in ["glance", "look_right"].into_iter().enumerate() {
                let act = own(&format!("s2-{n}"), "s2", what);
                assert_eq!(turns.request(&act, &open(), &judged, 2), Taken::Waits);
            }
            turns
        };
        let waiting = |turns: &Turns| -> Vec<String> {
            let waits = turns.now().head.waiting;
            waits.into_iter().map(|act| act.id).collect()
        };
        let mut turns = nodding();
        assert_eq!(waiting(&turns), ["s2-0", "s2-1"]);
        assert!(turns.has("s2-1"));
        assert!(turns.poll(&open(), &judged, 3).is_empty());
        // The nod ends: the glance, and the lean after it.
        turns.outcome("s1-0", &Went::Did, &open(), 4);
        let done = turns.poll(&open(), &judged, 5);
        assert!(
            matches!(&done[..], [(Some(first), Taken::Given(_)), (Some(next), Taken::Follows)]
                if first.id == "s2-0" && next.id == "s2-1"),
            "{done:?}"
        );
        let next = turns.outcome("s2-0", &Went::Did, &open(), 6);
        assert!(
            matches!(&next, Some(Ask::Move { id, .. }) if id == "s2-1"),
            "{next:?}"
        );

        // A newer step's idea is what it wants now.
        let mut turns = nodding();
        let newer = turns.request(&own("s3-0", "s3", "look_up"), &open(), &judged, 3);
        assert_eq!(newer, Taken::Waits);
        assert_eq!(waiting(&turns), ["s3-0"]);
        let over = turns.passed_over();
        assert!(over.iter().all(|(_, why)| *why == "withdrawn"));
        assert_eq!(over.len(), 2);

        // A person's goes first, as it is asked.
        let mut dance = req("a1", "line-1", "talk", "body", "aim_desk");
        dance.asked_by = Some("line-1".into());
        let taken = turns.request(&dance, &open(), &judged, 4);
        assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
        assert!(turns.poll(&open(), &judged, 5).is_empty());
        turns.outcome("a1", &Went::Did, &open(), 6);
        let done = turns.poll(&open(), &judged, 7);
        assert!(
            matches!(&done[..], [(Some(own), Taken::Given(_))] if own.id == "s3-0"),
            "{done:?}"
        );

        let leased = Gate {
            head_leased: true,
            ..open()
        };
        let mut turns = nodding();
        turns.outcome("s1-0", &Went::Did, &open(), 4);
        let done = turns.poll(&leased, &judged, 5);
        assert_eq!(done.len(), 2);
        assert!(
            done.iter()
                .all(|(_, taken)| *taken == Taken::Passed("leased"))
        );

        assert_eq!(nodding().stop(5, 5).len(), 2);
        let mut turns = nodding();
        let back = turns.withdraw("s2-0", ActFrom::Thought);
        assert!(matches!(back, Withdrawn::Waited(_)));
        assert_eq!(waiting(&turns), ["s2-1"]);
    }

    /// A timer rings for a person, so the talk sets it: one of the thinking's goes nowhere.
    #[test]
    fn a_timer_of_a_step_is_not_set() {
        let mut timer = req("s1-0", "s1", "thought", "timer", "tea");
        timer.action.args.insert("seconds".into(), json!(300));
        assert_eq!(timer.check(), Ok(()));
        let taken = Turns::new().request(&timer, &open(), &|_| None, 0);
        assert_eq!(taken, Taken::Passed("not_ours"));
    }

    /// A request with attention's reason to turn to someone, `called`: a
    /// move of anyone else's never reads it.
    fn called(mut request: ActRequest) -> ActRequest {
        request.action.args.insert("why".into(), json!("called"));
        request
    }

    /// Attention's ask to turn to someone, and why.
    fn turn_to(id: &str, why: Option<&str>) -> ActRequest {
        let mut request = req(id, "t1", "attention", "body", "look");
        if let Some(why) = why {
            request.action.args.insert("why".into(), json!(why));
        }
        request.action.args.insert("lasts_ms".into(), json!(2_000));
        request
    }

    /// The rank decides on the head: attention's turn to someone (3) cuts
    /// the stream's move (5) under way, with a look at attention's claim, and
    /// what waited behind it is passed over as `busy`. Through the turn the
    /// stream's moves are busy; a person's app goes over it.
    #[test]
    fn a_turn_to_someone_takes_the_head_from_the_lamps_own_moves() {
        let mut turns = Turns::new();
        let (gate, no) = (open(), &unjudged);
        let nod = req("s1-0", "s1", "thought", "body", "look_up");
        assert!(matches!(turns.request(&nod, &gate, no, 0), Taken::Given(_)));
        let lean = req("s1-1", "s1", "thought", "body", "look_right");
        assert_eq!(turns.request(&lean, &gate, no, 1), Taken::Follows);
        let taken = turns.request(&turn_to("a1", Some("called")), &gate, no, 100);
        assert!(
            matches!(given(&taken), Ask::Move { id, name, priority: Priority::Conversation, .. }
                if id == "a1" && name == "look_at_face")
        );
        let passed = turns.passed_over();
        assert_eq!(
            passed
                .iter()
                .map(|(r, why)| (r.id.as_str(), *why))
                .collect::<Vec<_>>(),
            [("s1-1", "busy")]
        );
        let glance = req("s2-0", "s2", "thought", "body", "glance");
        assert_eq!(turns.request(&glance, &gate, no, 200), Taken::Waits);
        let breath = req("e1", "e", "expression", "body", "look_up");
        assert_eq!(
            turns.request(&breath, &gate, no, 250),
            Taken::Passed("busy")
        );
        // The cut nod's outcome changes nothing of attention's turn.
        assert_eq!(turns.outcome("s1-0", &Went::Cut, &gate, 300), None);
        let again = req("s3-0", "s3", "thought", "body", "look_up");
        assert_eq!(turns.request(&again, &gate, no, 400), Taken::Waits);
        let app = req("p1", "p", "app", "body", "look_up");
        assert!(matches!(
            turns.request(&app, &gate, no, 500),
            Taken::Given(_)
        ));
        // Its turn holds what it asked, 2 s, once the body plays it: after, the stream goes again.
        let mut turns = Turns::new();
        turns.request(&turn_to("a2", Some("arrived")), &gate, no, 0);
        turns.began("a2", 0);
        assert!(matches!(
            turns.request(&glance, &gate, no, 2_000_000),
            Taken::Given(_)
        ));
    }

    /// Somebody comes to a folded lamp: it stands up before it looks, which takes longer than the look's
    /// 2 s. The glance the stream asks meanwhile waits for the look, and doesn't take its place (the
    /// virtual lamp, 26 Dec, 5 of 5: the look dropped with nothing of it played).
    #[test]
    fn a_looks_length_counts_from_when_the_body_plays_it() {
        let (gate, no) = (open(), &unjudged);
        let look = turn_to("a1", Some("arrived"));
        let glance = |id: &str| req(id, "s1", "thought", "body", "glance");
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&look, &gate, no, 0),
            Taken::Given(_)
        ));
        // Asked again while the lamp stands up, it holds on, and no other move's beginning is its own.
        assert_eq!(
            turns.request(&look, &gate, no, 1_000_000),
            Taken::Renewed(None)
        );
        turns.began("s0-0", 1_500_000);
        assert_eq!(
            turns.request(&glance("s1-0"), &gate, no, 5_000_000),
            Taken::Waits
        );
        // The body says it once a second, and it began once.
        turns.began("a1", 6_700_000);
        turns.began("a1", 7_700_000);
        assert_eq!(
            turns.request(&glance("s1-1"), &gate, no, 8_600_000),
            Taken::Waits
        );
        assert!(turns.has_head("a1"));
        let goes = turns.poll(&gate, no, 8_700_000);
        assert!(
            goes.iter()
                .any(|(_, taken)| matches!(taken, Taken::Given(_))),
            "{goes:?}"
        );
        assert!(!turns.has_head("a1"), "2 s after it began");
        // One the body never plays and never ends lets the head go as any move does.
        let mut turns = Turns::new();
        turns.request(&look, &gate, no, 0);
        turns.poll(&gate, no, MOVE_HOLDS_US - 1);
        assert!(turns.has_head("a1"));
        turns.poll(&gate, no, MOVE_HOLDS_US);
        assert!(!turns.has_head("a1"));
    }

    /// An act that is only the voice's takes no head from what goes with the same words, and one asked
    /// for with no words to say isn't told as done.
    #[test]
    fn an_act_of_the_voice_alone_leaves_the_head_free() {
        let (gate, no) = (open(), &unjudged);
        let mut turns = Turns::new();
        turns.knows(["nod", "whisper"].map(str::to_owned).into_iter());
        turns.knows_voiced(std::iter::once("whisper".to_owned()));
        let mut marked = |name: &str| {
            let mut act = req(&format!("a-{name}"), "asks", "talk", "act", name);
            act.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
                of: "asks".into(),
                mark: "m1".into(),
            }));
            turns.request(&act, &gate, no, 300)
        };
        assert_eq!(marked("whisper"), Taken::Voiced);
        assert!(matches!(marked("nod"), Taken::Given(_)));
        assert_eq!(marked("whisper"), Taken::Passed("seen"));
        let called = req("c1", "asks", "talk", "act", "whisper");
        assert_eq!(
            turns.request(&called, &gate, no, 400),
            Taken::Passed("voice_only")
        );
    }

    /// Who called from out of view is turned to when their face is found. What they asked for in
    /// that call plays by then, and the turn cut it (the virtual lamp, 25 Dec: a dance cut as it
    /// began). A newer call, even one not over yet, gets a look when the act finishes.
    #[test]
    fn a_turn_for_the_call_that_asked_for_what_plays_does_not_cut_it() {
        let (gate, no) = (open(), &unjudged);
        let plays = |line: &str| {
            let mut turns = Turns::new();
            for (line, at_us) in [("older", 50), ("asks", 100), ("newer", 200)] {
                turns.line_ended(line, at_us);
            }
            turns.knows(std::iter::once("dance_529".to_owned()));
            let mut dance = req("d1", "asks", "talk", "act", "dance_529");
            dance.asked_by = Some("asks".to_owned());
            assert!(matches!(
                turns.request(&dance, &gate, no, 300),
                Taken::Given(_)
            ));
            let mut look = turn_to("a1", Some("called"));
            look.action.args.insert("line".into(), json!(line));
            let taken = turns.request(&look, &gate, no, 400);
            assert!(turns.has_head("d1"));
            (turns, taken)
        };
        for line in ["asks", "older"] {
            assert_eq!(plays(line).1, Taken::Passed("busy"));
        }
        for line in ["newer", "still being said"] {
            let (mut turns, taken) = plays(line);
            assert_eq!(taken, Taken::Follows);
            assert!(matches!(turns.outcome("d1", &Went::Did, &gate, 500),
                Some(Ask::Move { id, .. }) if id == "a1"));
        }
        let (mut turns, _) = plays("newer");
        let latest = turn_to("a2", Some("called"));
        assert_eq!(turns.request(&latest, &gate, no, 500), Taken::Follows);
        assert_eq!(turns.passed_over()[0].0.id, "a1");
        assert!(turns.has_head("d1"));
        let waiting = turns.wait(550, 600);
        assert!(!turns.has_head("d1"));
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].id, "a2");
        assert!(turns.poll(&gate, no, 700).is_empty());
    }

    /// A dance marked in a reply is the talker's own ask. Hearing the next
    /// line and then finding it was a call must leave the gate a dance to pause.
    #[test]
    fn a_look_follows_the_act_marked_in_an_answer() {
        let (gate, no) = (open(), &unjudged);
        let mut turns = Turns::new();
        turns.knows(std::iter::once("dance_529".to_owned()));
        let mut dance = req("d1", "asks", "talk", "act", "dance_529");
        dance.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
            of: "asks".into(),
            mark: "m1".into(),
        }));
        assert!(matches!(
            turns.request(&dance, &gate, no, 300),
            Taken::Given(_)
        ));
        for (id, why) in [("a1", "heard"), ("a2", "called")] {
            let look = turn_to(id, Some(why));
            assert_eq!(turns.request(&look, &gate, no, 400), Taken::Follows);
            assert!(turns.has_head("d1"));
        }
        assert_eq!(turns.passed_over()[0].0.id, "a1");
        let waiting = turns.wait(550, 600);
        assert!(!turns.has_head("d1"));
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].id, "a2");
        assert!(turns.poll(&gate, no, 700).is_empty());
    }

    /// A nod the lamp makes in its own words to that call was asked for by nobody: the turn takes the
    /// head from it (Reviewer 4 on #12831). An agent's move, in work a person asked for in that call,
    /// is their answer as a dance is.
    #[test]
    fn a_turn_for_a_call_cuts_the_lamps_own_nod_and_not_the_work_it_asked_for() {
        let (gate, no) = (open(), &unjudged);
        let look = |id: &str| {
            let mut look = turn_to(id, Some("called"));
            look.action.args.insert("line".into(), json!("asks"));
            look
        };
        let mut turns = Turns::new();
        turns.line_ended("asks", 100);
        let mut nod = req("n1", "asks", "talk", "body", "look_up");
        nod.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
            of: "asks".into(),
            mark: "m1".into(),
        }));
        let taken = turns.request(&nod, &gate, no, 300);
        assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
        let taken = turns.request(&look("a1"), &gate, no, 400);
        assert!(matches!(taken, Taken::Given(_)), "{taken:?}");

        let mut turns = Turns::new();
        turns.line_ended("asks", 100);
        turns.works_are(works(
            'a',
            json!([{"id": 7, "status": "started", "line_us": 100, "cause": "asks",
                "skill": "act-it-out"}]),
        ));
        let mut step = req("s1", "run-1", "thought", "body", "look_left");
        (step.from, step.task, step.at_us) = (ActFrom::Agent, Some(7), 300);
        let taken = turns.request(&step, &gate, no, 300);
        assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
        let taken = turns.request(&look("a2"), &gate, no, 400);
        assert_eq!(taken, Taken::Passed("busy"));
    }

    /// Attention asks the head only to turn to someone who called, arrived
    /// or newly spoke, or whose line it hears: `facing`, or no reason, is no turn. A computer's lease
    /// keeps the head from it too.
    #[test]
    fn attention_asks_the_head_only_to_turn_to_someone() {
        let (gate, no) = (open(), &unjudged);
        let mut turns = Turns::new();
        for (id, why) in [("a1", Some("facing")), ("a2", None)] {
            assert_eq!(
                turns.request(&turn_to(id, why), &gate, no, 0),
                Taken::Passed("not_a_turn")
            );
        }
        for (id, why) in [
            ("a3", "called"),
            ("a4", "arrived"),
            ("a5", "speaking"),
            ("a7", "heard"),
        ] {
            let mut turns = Turns::new();
            assert!(matches!(
                turns.request(&turn_to(id, Some(why)), &gate, no, 0),
                Taken::Given(Ask::Move { .. })
            ));
        }
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        assert_eq!(
            turns.request(&turn_to("a6", Some("called")), &leased, no, 0),
            Taken::Passed("leased")
        );
    }

    fn given(taken: &Taken) -> &Ask {
        match taken {
            Taken::Given(ask) => ask,
            other => panic!("{other:?}"),
        }
    }

    /// Each kind goes to its part with the request's id and cause, under the
    /// claim its rank is sent at.
    #[test]
    fn each_kind_goes_to_its_part() {
        let mut turns = Turns::new();
        let no = &unjudged;
        let taken = turns.request(
            &req("s1-0", "s1", "thought", "body", "look_up"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Move { name, id, cause, priority, .. }
                if name == "look_up" && id == "s1-0" && cause.as_deref() == Some("s1") && *priority == Priority::Skill)
        );
        let taken = turns.request(
            &req("s1-1", "s1", "thought", "light", "warm"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Light { light, back: false, lasts_us, .. }
                if light["colour"] == "warm" && *lasts_us == HOLDS_US)
        );
        let taken = turns.request(
            &req("s1-2", "s1", "thought", "talk", "greet him"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Talk { what, answers: None, .. } if what == "greet him")
        );
        let taken = turns.request(
            &req("s1-3", "s1", "thought", "skill", "timer"),
            &open(),
            no,
            0,
        );
        assert!(matches!(given(&taken), Ask::Skill { skill, .. } if skill == "timer"));
        let taken = turns.request(
            &req("e1", "e1", "expression", "light", "warm"),
            &open(),
            no,
            0,
        );
        assert!(matches!(
            given(&taken),
            Ask::Light {
                priority: Priority::Idle,
                ..
            }
        ));
        let taken = turns.request(
            &called(req("a1", "f1", "attention", "body", "look")),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(given(&taken), Ask::Move { name, priority: Priority::Conversation, .. }
                if name == "look_at_face")
        );
        let taken = turns.request(
            &req("s1-4", "s1", "thought", "intention", "ask later"),
            &open(),
            no,
            0,
        );
        assert_eq!(taken, Taken::Passed("not_ours"));
    }

    /// The rank decides on one device: turning to someone cuts the brain's
    /// move, the brain's move waits behind turning to someone, and breathing
    /// waits behind both. The outcome frees the device.
    #[test]
    fn the_rank_decides_who_goes_on_one_device() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let brain = req("s1-0", "s1", "thought", "body", "look_up");
        assert!(matches!(
            turns.request(&brain, &open(), no, 0),
            Taken::Given(_)
        ));
        let turn_to = called(req("a1", "f1", "attention", "body", "look"));
        assert!(matches!(
            turns.request(&turn_to, &open(), no, 10),
            Taken::Given(_)
        ));
        let breathe = req("e1", "e1", "expression", "body", "look_up");
        assert_eq!(
            turns.request(&breathe, &open(), no, 20),
            Taken::Passed("busy")
        );
        let brain2 = req("s2-0", "s2", "thought", "body", "look_up");
        assert_eq!(turns.request(&brain2, &open(), no, 30), Taken::Waits);
        assert_eq!(turns.outcome("a1", &Went::Did, &open(), 40), None);
        let brain3 = req("s3-0", "s3", "thought", "body", "look_up");
        assert!(matches!(
            turns.request(&brain3, &open(), no, 50),
            Taken::Given(_)
        ));
        // No outcome: the turn lapses with its claim.
        let late = req("e2", "e2", "expression", "body", "look_up");
        assert!(matches!(
            turns.request(&late, &open(), no, 50 + MOVE_HOLDS_US),
            Taken::Given(_)
        ));
    }

    /// "Remind me to call the bank when I'm back", and they are: the hello waits for the voice too, and so does a newer
    /// remark. The reminder is theirs, so neither takes its place, nor it theirs, and it is said before them.
    #[test]
    fn what_somebody_asked_for_once_is_no_remark_a_newer_one_takes_the_place_of() {
        let no = &judged;
        let remark = |id: &str| req(id, id, "thought", "talk", "say hello");
        let mut bank = req("s1-once-0", "s1-once", "thought", "talk", "call the bank");
        let back = json!({"op": "asked_back", "id": 7});
        (bank.action.args).insert(pai_msgs::MindTalk::ASKED.into(), back);
        let mut turns = Turns::new();
        turns.answering(Some(("line-2", 2)));
        for request in [&remark("s0-0"), &bank, &remark("s2-0")] {
            assert_eq!(turns.request(request, &open(), no, 3), Taken::Waits);
        }
        let over = turns.passed_over();
        assert!(matches!(&over[..], [(older, "withdrawn")] if older.id == "s0-0"));
        let waits = turns.now().voice.waiting.into_iter();
        let waits: Vec<_> = waits.map(|act| act.id).collect();
        assert_eq!(waits, ["s1-once-0", "s2-0"]);
        turns.answering(None);
        let done = turns.poll(&open(), no, 4);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(Ask::Talk { .. }))] if next.id == "s1-once-0"),
            "{done:?}"
        );

        // The thinking began anew while it waits, and asks for it under another name: it is said once. Another wish is
        // another reminder.
        let mut turns = Turns::new();
        turns.answering(Some(("line-2", 2)));
        let mut again = bank.clone();
        again.id = "r2-once-0".into();
        let mut plants = bank.clone();
        plants.id = "r2-once-1".into();
        let other = json!({"op": "asked_back", "id": 8});
        (plants.action.args).insert(pai_msgs::MindTalk::ASKED.into(), other);
        for request in [&bank, &plants, &again] {
            assert_eq!(turns.request(request, &open(), no, 3), Taken::Waits);
        }
        let over = turns.passed_over();
        assert!(matches!(&over[..], [(older, "withdrawn")] if older.id == "s1-once-0"));
        let waits = turns.now().voice.waiting.into_iter();
        let waits: Vec<_> = waits.map(|act| act.id).collect();
        assert_eq!(waits, ["r2-once-0", "r2-once-1"]);
    }

    /// Two reminders fall due while the lamp answers: both wait, in order, whatever remark comes since, and neither a
    /// stop nor a hold on the lamp's own words loses one. One past its time is told as late.
    #[test]
    fn a_lines_wait_in_order_and_none_is_lost() {
        let line = |id: &str, by_us: u64| {
            let mut line = req(id, "run-1", "skill", "talk", "say");
            let piece = json!({"talk": id, "n": 1, "text": "Time for tea.", "ended": "whole"});
            line.piece = serde_json::from_value(piece).unwrap();
            let args = [
                ("source", json!("skill:tea")),
                ("start_before_us", json!(by_us)),
            ];
            line.action.args = args.map(|(name, value)| (name.to_owned(), value)).into();
            assert_eq!(line.check(), Ok(()));
            line
        };
        let no = &judged;
        let mut turns = Turns::new();
        turns.answering(Some(("line-2", 2)));
        for (id, by_us) in [("a", 900), ("b", 40), ("c", 900)] {
            assert_eq!(
                turns.request(&line(id, by_us), &open(), no, 3),
                Taken::Waits
            );
        }
        let remark = req("s1-0", "s1", "thought", "talk", "say hello");
        assert_eq!(turns.request(&remark, &open(), no, 4), Taken::Waits);
        assert!(turns.passed_over().is_empty());
        // The air reads like smoke: before the others, and behind another such.
        let mut smoke = Turns::new();
        smoke.answering(Some(("line-2", 2)));
        for (id, first) in [("a", false), ("b", true), ("c", true)] {
            let mut line = line(id, 900);
            if first {
                let priority = (ActRequest::PRIORITY.to_owned(), json!("safety"));
                line.action.args.extend([priority]);
            }
            assert_eq!(smoke.request(&line, &open(), no, 3), Taken::Waits);
        }
        let ids: Vec<_> = smoke.lines.iter().map(|line| line.id.as_str()).collect();
        assert_eq!(ids, ["b", "c", "a"]);
        let waiting = |turns: &Turns| -> Vec<_> {
            let waits = turns.now().voice.waiting.into_iter();
            waits.map(|act| act.id).collect()
        };
        assert_eq!(waiting(&turns), ["a", "b", "c", "s1-0"]);
        // The stop ends the remark alone.
        assert_eq!(turns.stop(20, 20).len(), 1);
        assert_eq!(waiting(&turns), ["a", "b", "c"]);
        let done = turns.poll(&open(), no, 50);
        assert!(
            matches!(&done[..], [(Some(late), Taken::Passed("late"))] if late.id == "b"),
            "{done:?}"
        );
        turns.answering(None);
        let done = turns.poll(&open(), no, 60);
        assert!(
            matches!(&done[..], [(Some(first), Taken::Given(Ask::Say { whose: Some(Whose { skill, .. }), .. }))]
                if first.id == "a" && skill == "tea"),
            "{done:?}"
        );
        assert_eq!(waiting(&turns), ["c"]);
        assert!(matches!(
            turns.withdraw("c", ActFrom::Skill),
            Withdrawn::Waited(_)
        ));
    }

    /// The air reads like smoke while the lamp answers somebody and a reminder waits: the warning is given at once, what the
    /// voice says keeps its turn, and nothing that waits is lost.
    #[test]
    fn a_warning_waits_for_no_turn() {
        let no = &judged;
        let line = |id: &str, warns: bool| {
            let mut line = req(id, "run-1", "skill", "talk", "say");
            let piece =
                json!({"talk": id, "n": 1, "text": "The air reads like smoke.", "ended": "whole"});
            line.piece = serde_json::from_value(piece).unwrap();
            line.action.args = [("source".to_owned(), json!("skill:smoky-air"))].into();
            if warns {
                for arg in [ActRequest::RINGS, ActRequest::WARNS] {
                    line.action.args.insert(arg.to_owned(), json!(true));
                }
            }
            line
        };
        let mut turns = Turns::new();
        turns.answering(Some(("line-2", 2)));
        assert_eq!(
            turns.request(&line("tea", false), &open(), no, 3),
            Taken::Waits
        );
        let given = turns.request(&line("smoke", true), &open(), no, 4);
        assert!(
            matches!(&given, Taken::Given(Ask::Say { between: false, whose: Some(whose), .. }) if whose.warns),
            "{given:?}"
        );
        assert_eq!(turns.now().voice.now.unwrap().id, "smoke");
        turns.outcome("smoke", &Went::Did, &open(), 50);
        let voice = turns.now().voice;
        assert_eq!(voice.now.unwrap().id, "line-2", "the answer goes on");
        assert_eq!(voice.waiting[0].id, "tea");
        // A model's own talk can't make itself one.
        let mut own = req("s1-0", "s1", "thought", "talk", "smoke!");
        own.action.args = [(ActRequest::WARNS.to_owned(), json!(true))].into();
        assert_eq!(turns.request(&own, &open(), no, 60), Taken::Waits);
    }

    /// The thinking picks a skill, and the skill asks for its line, as both come in a scene.
    #[test]
    fn the_line_of_a_picked_skill_is_weighed() {
        let mut turns = Turns::new();
        let mut pick = req(
            "s-18-fits-0",
            "s-18-fits",
            "thought",
            "skill",
            "short-break",
        );
        pick.action.args.insert("why".into(), json!("they said so"));
        let taken = turns.request(&pick, &open(), &unjudged, 1);
        assert!(
            matches!(taken, Taken::Given(Ask::Skill { .. })),
            "{taken:?}"
        );
        let mut line = req("skill.1.1.0", "s-18-fits-0", "skill", "talk", "say");
        let source = json!("skill:short-break");
        line.action.args.insert(ActRequest::SOURCE.into(), source);
        let piece =
            json!({"talk": line.id, "n": 1, "text": "Time for a short break.", "ended": "whole"});
        line.piece = serde_json::from_value(piece).unwrap();
        assert_eq!(turns.request(&line, &open(), &unjudged, 2), Taken::Waits);
    }

    /// A skill's line that nobody asked for waits for `pai-mind` to say whether it fits: said, or left unsaid while others
    /// talk. No answer leaves it unsaid. An answer to a person goes first, and then it is asked anew. What a person asked for or may
    /// have, a note, a program's and one for safety are asked of nobody.
    #[test]
    fn a_skills_line_nobody_asked_for_is_weighed_first() {
        let line = |id: &str, from: &str| {
            let mut line = req(id, "run-1", from, "talk", "say");
            let piece = json!({"talk": id, "n": 1, "text": "Time for a break.", "ended": "whole"});
            line.piece = serde_json::from_value(piece).unwrap();
            let source = (ActRequest::SOURCE.to_owned(), json!(format!("{from}:rest")));
            line.action.args.extend([source]);
            line
        };
        // The lamp's own pick of a skill, as `pai-act` keeps it.
        let picked = |asked_by: Option<&str>| {
            let mut turns = Turns::new();
            turns.runs.push_back(Run {
                id: "run-1".into(),
                asked_by: asked_by.map(str::to_owned),
                stopped: false,
                moved: false,
                why: None,
                withheld: None,
                forgot_us: None,
            });
            turns
        };
        let asks = |done: &[(Option<ActRequest>, Taken)], of: &str| matches!(done, [(None, Taken::Given(Ask::Fits { id, .. }))] if id == of);
        for private in [true, false] {
            let mut turns = picked(None);
            let mut req = line("read-1", "skill");
            if private {
                req.action
                    .args
                    .insert(ActRequest::PRIVATE_READ.into(), json!(true));
            }
            assert_eq!(turns.request(&req, &open(), &judged, 1), Taken::Waits);
            let done = turns.poll(&open(), &judged, 2);
            let [(None, Taken::Given(Ask::Fits { words, .. }))] = &done[..] else {
                panic!()
            };
            assert_eq!(words, if private { "" } else { "Time for a break." });
            turns.fits("read-1", Some(true));
            let done = turns.poll(&open(), &judged, 3);
            let [(Some(actual), Taken::Given(Ask::Say { .. }))] = &done[..] else {
                panic!()
            };
            assert_eq!(actual.piece.as_ref().unwrap().text, "Time for a break.");
        }
        for (says, why) in [
            (Some(true), None),
            (None, Some("held")),
            (Some(false), Some(OTHERS_TALK)),
        ] {
            let mut turns = picked(None);
            assert_eq!(
                turns.request(&line("a", "skill"), &open(), &judged, 1),
                Taken::Waits
            );
            assert!(asks(&turns.poll(&open(), &judged, 2), "a"));
            assert!(turns.poll(&open(), &judged, 3).is_empty(), "asked once");
            turns.fits("another", Some(true));
            assert!(
                turns.poll(&open(), &judged, 4).is_empty(),
                "not of this one"
            );
            turns.fits("a", says);
            let done = turns.poll(&open(), &judged, 5);
            let [(Some(one), taken)] = &done[..] else {
                panic!("{says:?}: {done:?}")
            };
            assert_eq!(one.id, "a");
            if let Some(why) = why {
                assert_eq!(*taken, Taken::Passed(why));
            } else {
                assert!(matches!(taken, Taken::Given(Ask::Say { .. })), "{taken:?}");
            }
        }
        // Somebody is answered as the yes comes: later the talk may be another.
        let mut turns = picked(None);
        turns.request(&line("a", "skill"), &open(), &judged, 1);
        assert!(asks(&turns.poll(&open(), &judged, 2), "a"));
        turns.answering(Some(("line-2", 2)));
        turns.fits("a", Some(true));
        assert!(turns.poll(&open(), &judged, 3).is_empty());
        turns.answering(None);
        assert!(asks(&turns.poll(&open(), &judged, 4), "a"));
        // One that went meanwhile keeps the next from nothing.
        assert!(matches!(
            turns.withdraw("a", ActFrom::Skill),
            Withdrawn::Waited(_)
        ));
        turns.request(&line("b", "skill"), &open(), &judged, 5);
        turns.fits("a", Some(false));
        assert!(asks(&turns.poll(&open(), &judged, 6), "b"));
        // Asked of nobody.
        let mut smoke = line("s", "skill");
        let safety = (ActRequest::PRIORITY.to_owned(), json!("safety"));
        smoke.action.args.extend([safety]);
        for said in [smoke, line("p", "program")] {
            let taken = picked(None).request(&said, &open(), &judged, 1);
            assert!(matches!(taken, Taken::Given(Ask::Say { .. })), "{taken:?}");
        }
        // A person asked for the skill, or nobody knows who did, as with a job's late answer: somebody may wait for it.
        for mut turns in [picked(Some("line-1")), Turns::new()] {
            let taken = turns.request(&line("a", "skill"), &open(), &judged, 1);
            assert!(matches!(taken, Taken::Given(Ask::Say { .. })), "{taken:?}");
        }
        // What the lamp is to word itself is weighed as it is worded, and not without words here.
        let mut note = line("n", "skill");
        (note.piece, note.action.what) = (None, "Suggest a short break.".into());
        let taken = picked(None).request(&note, &open(), &judged, 1);
        assert!(matches!(taken, Taken::Given(Ask::Talk { .. })), "{taken:?}");
    }

    /// Nobody weighed a program's line before it was asked, so what holds the lamp's own words holds it: as it is asked,
    /// and as its turn comes. A skill's, weighed with its run, is owed.
    #[test]
    fn a_hold_keeps_a_programs_line() {
        let line = |id: &str, from: &str| {
            let mut line = req(id, id, from, "talk", "say");
            let source = (ActRequest::SOURCE.to_owned(), json!(format!("{from}:x")));
            line.action.args.extend([source]);
            line
        };
        let holds = |scope: &str| GateHold {
            scopes: vec![scope.to_owned()],
            why: None,
            word_us: None,
            told_to_wait: None,
        };
        for (scope, kept) in [
            ("own", true),
            ("speak", true),
            ("all", true),
            ("move", false),
            ("light", false),
        ] {
            let by_gate = Gate {
                hold: Some(holds(scope)),
                ..open()
            };
            let by_world = Gate {
                world_holds: vec![scope.to_owned()],
                ..open()
            };
            for (gate, why) in [(&by_gate, "held"), (&by_world, "world_holds")] {
                let why = kept.then_some(why);
                let asked = line("k1", "program");
                assert_eq!(held(&asked, gate), why, "{scope}");
                assert_eq!(held(&line("s1", "skill"), gate), None, "{scope}");
                let taken = Turns::new().request(&asked, gate, &judged, 3);
                assert_eq!(taken == Taken::Passed(why.unwrap_or("")), kept, "{scope}");

                let mut turns = Turns::new();
                turns.answering(Some(("line-2", 2)));
                assert_eq!(turns.request(&asked, &open(), &judged, 3), Taken::Waits);
                turns.answering(None);
                let done = turns.poll(gate, &judged, 9);
                let [(Some(_), taken)] = &done[..] else {
                    panic!("{scope}: {done:?}")
                };
                assert_eq!(*taken == Taken::Passed(why.unwrap_or("")), kept, "{scope}");
            }
        }
    }

    /// A program's line is told by the program's own name, and never as a paired computer's or as the
    /// lamp's own.
    #[test]
    fn a_programs_line_has_its_own_name() {
        let named = |source: &str| {
            let mut line = req("k1", "k1", "program", "talk", "say");
            let source = (ActRequest::SOURCE.to_owned(), json!(source));
            line.action.args.extend([source]);
            Whose::of(&line).map(|whose| (whose.skill, whose.by))
        };
        for (source, skill) in [
            ("program:sitting-nudge", "sitting-nudge"),
            ("program:bridge", "bridge"),
            ("program:control", "bridge"),
            ("program:mind", "bridge"),
        ] {
            assert_eq!(named(source), Some((skill.to_owned(), None)), "{source}");
        }
    }

    /// The answer to a called line waits out the lamp's own remark, where it was refused and the
    /// person got no answer (hear-m2's 11:10 on #12464). It goes before a newer remark, and a stop
    /// ends it.
    #[test]
    fn an_answer_waits_out_the_lamps_own_remark() {
        let remark = |id: &str| req(id, id, "thought", "talk", "wonder about the rain");
        let mut answer = req("s2-0", "s2", "thought", "talk", "tell him a story");
        answer.action.answers = Some("line-7".into());
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&remark("s1-0"), &open(), &judged, 0),
            Taken::Given(_)
        ));
        assert_eq!(turns.request(&answer, &open(), &judged, 10), Taken::Waits);
        assert!(turns.poll(&open(), &judged, 20).is_empty());
        assert_eq!(turns.ahead_of(&answer).as_deref(), Some("s1-0"));
        // The remark is over: the voice is the answer's, not the next remark's.
        assert_eq!(turns.outcome("s1-0", &Went::Did, &open(), 30), None);
        assert_eq!(
            turns.request(&remark("s3-0"), &open(), &judged, 31),
            Taken::Waits
        );
        let done = turns.poll(&open(), &judged, 32);
        assert!(
            matches!(&done[..], [(Some(request), Taken::Given(Ask::Talk { .. }))] if request.id == "s2-0"),
            "{done:?}"
        );
        // A stop ends what waits.
        let mut turns = Turns::new();
        turns.request(&remark("s1-0"), &open(), &judged, 0);
        turns.request(&answer, &open(), &judged, 10);
        let dropped = turns.stop(20, 20);
        assert_eq!(
            dropped.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["s2-0"]
        );
        assert!(turns.poll(&open(), &judged, 30).is_empty());
    }

    /// Faces that change id faster than a look can play (tests-9674's finding, 24 Dec): one look
    /// plays and only the newest waits, so none is played long after it was asked, and who calls
    /// by name is next, not behind them all. Each one passed over ends once. A laugh marked in the
    /// lamp's words, which waits out the first turn, keeps its place.
    #[test]
    fn of_the_turns_to_someone_only_the_newest_waits() {
        let no = &unjudged;
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&turn_to("a0", Some("arrived")), &open(), no, 0),
            Taken::Given(_)
        ));
        let mut laugh = req("m1", "l1", "talk", "body", "aim_wall");
        laugh.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
            of: "l1".into(),
            mark: "p1".into(),
        }));
        assert_eq!(turns.request(&laugh, &open(), no, 1), Taken::Follows);
        for n in 1..=20 {
            let why = if n == 20 { "called" } else { "arrived" };
            let look = turn_to(&format!("a{n}"), Some(why));
            assert_eq!(turns.request(&look, &open(), no, n), Taken::Follows);
        }
        assert_eq!(turns.waiting(), 2, "the laugh and the newest look");
        let passed = turns.passed_over();
        assert_eq!(passed.len(), 19);
        assert!(
            passed
                .iter()
                .enumerate()
                .all(|(at, (look, why))| look.id == format!("a{}", at + 1) && *why == "withdrawn")
        );
        let mut next = |ended: &str, at| {
            let ask = turns.outcome(ended, &Went::Did, &open(), at);
            ask.map(|ask| ask.id().to_owned())
        };
        assert_eq!(next("a0", 100).as_deref(), Some("m1"));
        assert_eq!(next("m1", 200).as_deref(), Some("a20"));
        assert_eq!(next("a20", 300), None);
    }

    /// Two moves a person asked for in one line, while the lamp turns to who spoke: both wait for
    /// the turn and play in order, and the lamp's own idea after them.
    #[test]
    fn what_a_person_asked_for_waits_its_turn_in_order() {
        let no = &judged;
        let asked = |id: &str, cause: &str, what: &str| {
            let mut act = req(id, cause, "thought", "body", what);
            act.asked_by = Some("line-7".into());
            act
        };
        let mut turns = Turns::new();
        turns.request(&turn_to("a1", Some("called")), &open(), no, 0);
        for (id, cause, what) in [("d1", "d1", "aim_desk"), ("d2", "d2", "look_up")] {
            assert_eq!(
                turns.request(&asked(id, cause, what), &open(), no, 10),
                Taken::Waits
            );
        }
        let own = req("s1-0", "s1", "thought", "body", "look_right");
        assert_eq!(turns.request(&own, &open(), no, 20), Taken::Waits);
        let mut played = Vec::new();
        for (at, ended) in [(100, "a1"), (200, "d1"), (300, "d2")] {
            assert_eq!(turns.outcome(ended, &Went::Did, &open(), at), None);
            for (_, taken) in turns.poll(&open(), no, at) {
                played.push(given(&taken).id().to_owned());
            }
        }
        assert_eq!(played, ["d1", "d2", "s1-0"]);
    }

    /// A dance a person asked for cuts the lamp's own move, and nothing of the lamp's own cuts the
    /// dance. Even the turn to a caller waits. It is sent as the person's, with the line it answers, which
    /// is how each part knows it; the lamp's own move and light never are.
    #[test]
    fn what_a_person_asked_for_goes_before_the_lamps_own() {
        let no = &judged;
        let mut dance = req("d1", "l1", "thought", "body", "aim_desk");
        dance.cause = None;
        dance.asked_by = Some("line-7".into());
        let priority = |taken: &Taken| match given(taken) {
            Ask::Move { priority, .. } | Ask::Light { priority, .. } => *priority,
            other => panic!("{other:?}"),
        };
        let mut turns = Turns::new();
        let own = req("s1-0", "s1", "thought", "body", "look_up");
        assert_eq!(
            priority(&turns.request(&own, &open(), no, 0)),
            Priority::Skill
        );
        let taken = turns.request(&dance, &open(), no, 10);
        assert_eq!(priority(&taken), Priority::Person);
        assert!(
            matches!(given(&taken), Ask::Move { cause: Some(cause), .. } if cause == "line-7"),
            "{taken:?}"
        );
        let mark = req("m1", "l0", "talk", "body", "aim_wall");
        for lamps in [&turn_to("a1", Some("arrived")), &mark] {
            assert_eq!(
                turns.request(lamps, &open(), no, 20),
                Taken::Passed("busy"),
                "{lamps:?}"
            );
        }
        let taken = turns.request(&turn_to("a2", Some("called")), &open(), no, 30);
        assert_eq!(taken, Taken::Follows);
        assert!(turns.has_head("d1"));
        assert!(matches!(
            turns.outcome("d1", &Went::Did, &open(), 35),
            Some(Ask::Move { id, priority: Priority::Conversation, .. }) if id == "a2"
        ));
        let mut warm = req("d2", "l1", "thought", "light", "warm");
        warm.asked_by = Some("line-7".into());
        assert_eq!(
            priority(&turns.request(&warm, &open(), no, 40)),
            Priority::Skill
        );
    }

    /// The stream says a person asked for a dance in a line it heard: it goes as the person's once
    /// `pai-call` says the line was for the lamp. For a line that wasn't, a television's, or one never
    /// judged, it is the lamp's own idea: held as one, and it cuts nothing.
    #[test]
    fn what_the_stream_says_was_asked_waits_for_its_lines_verdict() {
        let dance = |line: &str| {
            let mut act = req("d1", "s1", "thought", "body", "aim_desk");
            act.asked_by = Some(line.into());
            act
        };
        let holding = Gate {
            hold: Some(GateHold {
                scopes: vec!["own".into()],
                why: Some("asleep".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        let is_persons = |taken: &Taken| {
            matches!(
                given(taken),
                Ask::Move {
                    priority: Priority::Person,
                    ..
                }
            )
        };
        let taken = Turns::new().request(&dance("line-7"), &holding, &judged, 0);
        assert!(is_persons(&taken));
        let taken = Turns::new().request(&dance("line-8"), &holding, &judged, 0);
        assert_eq!(taken, Taken::Passed("held"));
        let mut turns = Turns::new();
        let nod = req("m1", "l0", "talk", "body", "look_up");
        turns.request(&nod, &open(), &judged, 0);
        let taken = turns.request(&dance("line-8"), &open(), &judged, 1);
        assert_eq!(taken, Taken::Waits);
        // The verdict comes just after the ask, or never.
        for (at, line, persons) in [(1, "line-7", true), (VERDICT_WITHIN_US, "line-9", false)] {
            let mut turns = Turns::new();
            assert_eq!(
                turns.request(&dance(line), &open(), &unjudged, 0),
                Taken::Waits
            );
            let done = turns.poll(&open(), &judged, at);
            assert!(
                matches!(&done[..], [(Some(_), taken)] if is_persons(taken) == persons),
                "{line}: {done:?}"
            );
        }
    }

    /// "Hey Lamp." after a stop: attention asks for the turn before the gate, and the world after
    /// it, have said that the quiet is over. It waits for both, and then goes. One who called
    /// before the stop too is asked for as `heard`. A turn to someone who only came is held.
    #[test]
    fn the_turn_to_who_called_waits_for_the_hold_to_lift() {
        let no = &judged;
        let quiet = Gate {
            hold: Some(GateHold {
                scopes: vec!["all".into()],
                why: Some("stop".into()),
                word_us: None,
                told_to_wait: None,
            }),
            world_holds: vec!["all".into()],
            ..open()
        };
        let the_world_later = Gate {
            world_holds: vec!["all".into()],
            ..open()
        };
        let stopped = || {
            let mut turns = Turns::new();
            turns.stop(1, 2);
            turns
        };
        let asked = |id: &str, why: &str| {
            let mut look = turn_to(id, Some(why));
            look.at_us = 10;
            look
        };
        for why in ["arrived", "speaking"] {
            for (gate, code) in [(&quiet, "held"), (&the_world_later, "world_holds")] {
                assert_eq!(
                    stopped().request(&asked("a0", why), gate, no, 10),
                    Taken::Passed(code),
                    "{why}"
                );
            }
        }
        let look = asked("a1", "called");
        for look in [look.clone(), asked("a1", "heard")] {
            let mut turns = stopped();
            assert_eq!(turns.request(&look, &quiet, no, 10), Taken::Waits);
            assert_eq!(
                turns.request(&look, &quiet, no, 11),
                Taken::Passed("seen"),
                "said again"
            );
            assert!(turns.poll(&quiet, no, 20).is_empty());
            assert!(turns.poll(&the_world_later, no, 25).is_empty());
            let done = turns.poll(&open(), no, 30);
            assert!(
                matches!(&done[..], [(Some(request), Taken::Given(_))] if request.id == "a1"),
                "{done:?}"
            );
            assert!(turns.poll(&open(), no, 40).is_empty(), "once");
            // The gate has said it as the ask comes, and the world not yet.
            assert_eq!(
                stopped().request(&look, &the_world_later, no, 10),
                Taken::Waits
            );
        }

        // A second call meanwhile: one turn, to the newer.
        let mut turns = stopped();
        turns.request(&look, &quiet, no, 10);
        let newer = asked("a2", "called");
        assert_eq!(turns.request(&newer, &quiet, no, 12), Taken::Waits);
        let over: Vec<_> = turns.passed_over().into_iter().collect();
        assert!(
            matches!(&over[..], [(older, "withdrawn")] if older.id == "a1"),
            "{over:?}"
        );
        let done = turns.poll(&open(), no, 30);
        assert!(
            matches!(&done[..], [(Some(request), Taken::Given(_))] if request.id == "a2"),
            "{done:?}"
        );

        // Never lifted, as after a name heard in a noise: no turn, and it doesn't wait for good.
        let mut turns = stopped();
        turns.request(&look, &quiet, no, 10);
        let late = 10 + VERDICT_WITHIN_US;
        assert!(turns.poll(&quiet, no, late - 1).is_empty());
        let done = turns.poll(&quiet, no, late);
        assert!(
            matches!(&done[..], [(Some(_), Taken::Passed("held"))]),
            "{done:?}"
        );

        // "Hey Lamp, stop": the stop ends the turn that waits.
        let mut turns = stopped();
        turns.request(&look, &quiet, no, 10);
        let over = turns.stop(20, 21);
        assert!(matches!(&over[..], [look] if look.id == "a1"), "{over:?}");
        assert!(turns.poll(&open(), no, 30).is_empty());
    }

    /// What a person asked for is never held: a hold on the lamp's own moves that comes while it
    /// waits doesn't lose it, nor one there as it is asked. The lamp's own nod is held.
    #[test]
    fn what_a_person_asked_for_is_never_held() {
        let no = &judged;
        let mut dance = req("d1", "l1", "talk", "body", "aim_desk");
        dance.asked_by = Some("line-7".into());
        let mut turns = Turns::new();
        turns.request(&turn_to("a1", Some("called")), &open(), no, 0);
        assert_eq!(turns.request(&dance, &open(), no, 10), Taken::Waits);
        for scope in ["move", "own", "all"] {
            let holding = Gate {
                hold: Some(GateHold {
                    scopes: vec![scope.into()],
                    why: Some("asleep".into()),
                    word_us: None,
                    told_to_wait: None,
                }),
                ..open()
            };
            let mut nod = req("s1-0", "s1", "thought", "body", "look_up");
            assert_eq!(
                Turns::new().request(&nod, &holding, no, 0),
                Taken::Passed("held"),
                "{scope}"
            );
            nod.asked_by = Some("line-7".into());
            assert!(
                matches!(Turns::new().request(&nod, &holding, no, 0), Taken::Given(_)),
                "{scope}"
            );
        }
        let holding = Gate {
            hold: Some(GateHold {
                scopes: vec!["move".into()],
                why: Some("asleep".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        assert_eq!(turns.outcome("a1", &Went::Did, &holding, 100), None);
        let done = turns.poll(&holding, no, 100);
        assert!(
            matches!(&done[..], [(Some(request), Taken::Given(_))] if request.id == "d1"),
            "{done:?}"
        );
    }

    /// A setting a person asked for takes no device: it goes at once, by its name, with its
    /// arguments as they came.
    #[test]
    fn a_setting_is_asked_by_its_name() {
        let mut volume = req("c1", "l1", "talk", "call", "set_volume");
        volume.asked_by = Some("l1".into());
        volume.action.args.insert("level".into(), json!(40));
        assert_eq!(volume.check(), Ok(()));
        let mut turns = Turns::new();
        let taken = turns.request(&volume, &open(), &unjudged, 0);
        assert!(
            matches!(given(&taken), Ask::Call { name, args, .. }
                if name == "set_volume" && args["level"] == 40),
            "{taken:?}"
        );
        assert_eq!(turns.ahead_of(&volume), None);
    }

    /// A reminder that is due is the talker's own ask, and a person asked for it: held with none of
    /// the lamp's own acts, waiting for no verdict, and asked again under its id it is one turn.
    #[test]
    fn a_reminder_that_is_due_is_a_persons_and_one_turn() {
        let mut turns = Turns::new();
        let quiet = Gate {
            hold: Some(GateHold {
                scopes: vec!["own".into()],
                why: Some("asleep".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        let mut due = req(
            "due-0a1b2c3d-4-1-9",
            "due-0a1b2c3d-4-1-9",
            "talk",
            "talk",
            "say it",
        );
        let own = turns.request(&due, &quiet, &unjudged, 1);
        assert_eq!(own, Taken::Passed("held"), "the lamp's own remark");
        due.id = "due-0a1b2c3d-4-1-10".into();
        due.asked_by = Some(due.id.clone());
        let taken = turns.request(&due, &quiet, &unjudged, 2);
        assert!(matches!(given(&taken), Ask::Talk { .. }), "{taken:?}");
        let again = turns.request(&due, &quiet, &unjudged, 3);
        assert!(!matches!(again, Taken::Given(_)), "{again:?}");
    }

    /// A light asked for by name is the light's: a hold on the light holds one the lamp asks by
    /// itself, a hold on moving doesn't, and neither holds a person's.
    #[test]
    fn a_light_by_name_is_held_as_a_light() {
        let mut blue = req("c1", "l1", "thought", "call", "light");
        blue.action.args.insert("to".into(), json!("blue"));
        // One that stays is the person's: the thinking says for how long.
        assert_eq!(held(&blue, &open()), Some("not_theirs"));
        blue.action.args.insert("seconds".into(), json!(20));
        assert_eq!(held(&blue, &open()), None);
        let holding = |scope: &str| Gate {
            hold: Some(GateHold {
                scopes: vec![scope.into()],
                why: Some("asleep".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        assert_eq!(held(&blue, &holding("light")), Some("held"));
        assert_eq!(held(&blue, &holding("move")), None);
        blue.asked_by = Some("l1".into());
        assert_eq!(held(&blue, &holding("light")), None);
        blue.action.args.remove("seconds");
        assert_eq!(held(&blue, &holding("light")), None);
        // An agent's work says for how long, also what a person asked for: they asked for the work.
        blue.from = ActFrom::Agent;
        assert_eq!(held(&blue, &open()), Some("not_theirs"));
        blue.action.args.insert("seconds".into(), json!(20));
        assert_eq!(held(&blue, &open()), None);
    }

    /// A skill a person asked for in `line`.
    fn wiggles(id: &str, line: &str) -> ActRequest {
        let mut run = req(id, line, "talk", "skill", "wiggles");
        run.asked_by = Some(line.into());
        run
    }

    #[test]
    fn only_the_skill_run_answering_the_owed_line_can_say_its_own_words_now() {
        for (parent, answers) in [("line-1", true), ("line-2", false)] {
            let mut turns = Turns::new();
            turns.answering(Some(("line-1", 1)));
            turns.answer_owed = true;
            let run = wiggles("run-1", parent);
            assert!(matches!(
                turns.request(&run, &open(), &judged, 2),
                Taken::Given(_)
            ));
            let mut say = req("say-1", "run-1", "skill", "talk", "say");
            say.action
                .args
                .insert(ActRequest::SOURCE.into(), json!("skill:wiggles"));
            say.piece = serde_json::from_value(json!({"talk":"say-1", "n":1, "text":"Please leave me plugged in.", "ended":"whole"})).unwrap();
            // An unrelated line queued first must keep waiting for that answer.
            let mut other = say.clone();
            other.id = "other".into();
            other.cause = Some("another-run".into());
            other.asked_by = Some("line-1".into());
            other.action.answers = Some("line-1".into());
            assert_eq!(turns.request(&other, &open(), &judged, 3), Taken::Waits);
            // A line already queued when the voice first reserves its turn
            // must also be able to use it.
            let mut queued = Turns::new();
            queued.request(&run, &open(), &judged, 1);
            queued.line_waits(&ActRequest {
                asked_by: Some(parent.into()),
                ..say.clone()
            });
            queued.answering(Some(("line-1", 2)));
            queued.answer_owed = true;
            let ready = queued.poll(&open(), &judged, 3);
            assert_eq!(
                matches!(&ready[..], [(_, Taken::Given(Ask::Say { answers: Some(id), .. }))] if id=="line-1"),
                answers,
                "{ready:?}"
            );
            let taken = turns.request(&say, &open(), &judged, 4);
            if answers {
                assert!(
                    matches!(&taken, Taken::Given(Ask::Say{ answers:Some(id),cause:Some(run),.. }) if id=="line-1" && run=="run-1"),
                    "{taken:?}"
                );
            } else {
                assert_eq!(taken, Taken::Waits);
            }
        }
    }

    /// "Do your wiggles": each step of the run is as much what the person asked for as the run is, so
    /// it cuts the lamp's own nod, and it plays though a computer has the head. A run the lamp began
    /// by itself gives its steps nobody's rank, and neither does a skill that says a person asked.
    #[test]
    fn a_skills_step_ranks_as_whoever_asked_for_its_run() {
        let no = &unjudged;
        let step = |id: &str, run: &str| {
            let mut step = req(id, run, "skill", "body", "look_left");
            step.asked_by = Some("line-9".into());
            step
        };
        let mut turns = Turns::new();
        turns.request(&wiggles("run-1", "line-1"), &open(), no, 0);
        turns.request(
            &req("s1-0", "s1", "thought", "body", "look_up"),
            &open(),
            no,
            1,
        );
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        let taken = turns.request(&step("w1", "run-1"), &leased, no, 2);
        assert!(
            matches!(given(&taken), Ask::Move { priority: Priority::Person, instead: Some(Some(nod)), .. } if nod == "s1-0"),
            "{taken:?}"
        );
        let asked_by = turns.now().head.now.unwrap().asked_by;
        assert_eq!(asked_by.as_deref(), Some("line-1"));
        // The next step doesn't wait for the last to be home, or the dance would stop between them.
        let taken = turns.request(&step("w2", "run-1"), &open(), no, 3);
        assert!(
            matches!(given(&taken), Ask::Move { instead: Some(Some(last)), .. } if last == "w1"),
            "{taken:?}"
        );
        let mut turns = Turns::new();
        let own = req("run-2", "s2", "thought", "skill", "wiggles");
        turns.request(&own, &open(), no, 0);
        for (id, run) in [("w1", "run-2"), ("w2", "run-0")] {
            let taken = turns.request(&step(id, run), &leased, no, 1);
            assert_eq!(taken, Taken::Passed("leased"), "{run}");
        }
    }

    #[test]
    fn scheduled_skill_code_carries_the_due_ask_to_its_steps_until_stopped() {
        let gate = Gate {
            hold: Some(GateHold {
                scopes: vec!["all".into()],
                why: Some("quiet".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        let ordinary = req("ordinary", "s1", "thought", "skill", "night-light");
        assert_eq!(
            Turns::new().request(&ordinary, &gate, &unjudged, 100),
            Taken::Passed("held")
        );
        let mut turns = Turns::new();
        let due = ActRequest::scheduled_skill(
            "due.1".into(),
            "installed-1-1".into(),
            "night-light".into(),
            100,
        );
        due.check().unwrap();
        let taken = turns.request(&due, &gate, &unjudged, 100);
        assert!(
            matches!(
                taken,
                Taken::Given(Ask::Skill {
                    priority: Priority::Person,
                    said_us: None,
                    ..
                })
            ),
            "{taken:?}"
        );
        let mut stranger = req("not-linked", "not-this-run", "skill", "light", "blue");
        stranger.asked_by = Some(due.id.clone());
        assert_eq!(
            turns.request(&stranger, &gate, &unjudged, 105),
            Taken::Passed("held")
        );
        let closed = Gate {
            may_say: Some(GateMaySay::of(MaySay::Nothing)),
            ..open()
        };
        let mut silent = req("closed", &due.id, "skill", "talk", "Time for the bus.");
        silent.at_us = 106;
        assert_eq!(
            turns.request(&silent, &closed, &unjudged, 106),
            Taken::Passed("shut")
        );
        for (kind, what) in [("light", "blue"), ("talk", "Time for the bus.")] {
            let mut line = req(kind, &due.id, "skill", kind, what);
            line.at_us = 107;
            let taken = turns.request(&line, &gate, &unjudged, 107);
            assert!(matches!(taken, Taken::Given(_)), "{kind}: {taken:?}");
        }
        let mut step = req("first", &due.id, "skill", "body", "look_up");
        step.at_us = 110;
        let taken = turns.request(&step, &gate, &unjudged, 110);
        assert!(
            matches!(
                taken,
                Taken::Given(Ask::Move {
                    priority: Priority::Person,
                    ..
                })
            ),
            "{taken:?}"
        );
        assert_eq!(
            turns.now().head.now.unwrap().asked_by.as_ref(),
            Some(&due.id)
        );
        turns.stop(200, 210);
        let mut late = req("second", &due.id, "skill", "light", "blue");
        late.at_us = 220;
        assert_eq!(
            turns.request(&late, &open(), &unjudged, 220),
            Taken::Passed("held")
        );
    }

    /// "Stop" ends the run and every step still to come, whenever that step is asked, the lamp's own
    /// run too. A run asked for after the words of the stop goes on.
    #[test]
    fn a_stop_ends_a_skills_run_and_the_steps_still_to_come() {
        let no = &unjudged;
        let mut turns = Turns::new();
        for (line, at_us) in [("line-1", 100), ("line-2", 250)] {
            turns.line_ended(line, at_us);
        }
        turns.request(&wiggles("run-1", "line-1"), &open(), no, 110);
        let own = req("run-3", "s3", "thought", "skill", "clock");
        turns.request(&wiggles("run-2", "line-2"), &open(), no, 260);
        turns.stop(200, 1_200);
        let mut step = |id: &str, run: &str| {
            let mut step = req(id, run, "skill", "body", "look_left");
            step.at_us = 1_300;
            turns.request(&step, &open(), no, 1_300)
        };
        assert_eq!(step("w1", "run-1"), Taken::Passed("held"));
        assert!(matches!(step("w2", "run-2"), Taken::Given(_)));
        let mut turns = Turns::new();
        turns.request(&own, &open(), no, 110);
        turns.stop(200, 1_200);
        let mut late = req("w3", "run-3", "skill", "body", "look_left");
        late.at_us = 1_300;
        let taken = turns.request(&late, &open(), no, 1_300);
        assert_eq!(taken, Taken::Passed("held"));
    }

    /// "Do a dance", then "no, nod": the nod takes the dance's place at once, whether the dance plays
    /// or still waits for the look to who called. The dance's next step doesn't take the head back,
    /// nor does a dance the thinking asks for late, for the older line. "Look left, then nod" in one
    /// line still plays in order, and so do two lines when nobody said which came first.
    #[test]
    fn a_persons_newer_line_takes_the_place_of_their_older_move() {
        let no = &unjudged;
        let asked = |id: &str, line: &str, from: &str, what: &str| {
            let mut act = req(id, id, from, "body", what);
            act.asked_by = Some(line.into());
            act
        };
        let dance = asked("a1", "line-1", "talk", "aim_desk");
        let then = asked("a2", "line-1", "talk", "look_left");
        let nod = asked("b1", "line-2", "talk", "look_up");
        let codes = |turns: &mut Turns| {
            let passed = turns.passed_over().into_iter();
            passed.map(|(r, why)| (r.id, why)).collect::<Vec<_>>()
        };
        let heard = || {
            let mut turns = Turns::new();
            turns.line_ended("line-1", 100);
            turns.line_ended("line-2", 200);
            turns
        };
        let mut turns = heard();
        assert!(matches!(
            turns.request(&dance, &open(), no, 0),
            Taken::Given(_)
        ));
        assert_eq!(turns.request(&then, &open(), no, 1), Taken::Waits);
        let taken = turns.request(&nod, &open(), no, 2);
        assert!(
            matches!(given(&taken), Ask::Move { instead: Some(Some(old)), priority: Priority::Person, .. } if old == "a1"),
            "{taken:?}"
        );
        assert_eq!(codes(&mut turns), [("a2".to_owned(), "withdrawn")]);
        turns.request(&wiggles("run-1", "line-1"), &open(), no, 3);
        let step = req("run-1-2", "run-1", "skill", "body", "look_left");
        assert_eq!(turns.request(&step, &open(), no, 3), Taken::Waits);
        let late = asked("s1-0", "line-1", "thought", "aim_desk");
        let taken = turns.request(&late, &open(), &|_: &str| Some(true), 4);
        assert_eq!(taken, Taken::Passed("withdrawn"));
        assert_eq!(turns.now().head.now.map(|act| act.id), Some("b1".into()));
        // While the body looks to who called, nothing goes; then the newer one alone.
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let mut turns = heard();
        assert_eq!(turns.request(&dance, &looking, no, 0), Taken::Waits);
        assert_eq!(turns.request(&nod, &looking, no, 1), Taken::Waits);
        assert_eq!(codes(&mut turns), [("a1".to_owned(), "withdrawn")]);
        let done = turns.poll(&open(), no, 2);
        assert!(
            matches!(&done[..], [(Some(next), Taken::Given(_))] if next.id == "b1"),
            "{done:?}"
        );
        // Their own app's move isn't a line of theirs: it ends first.
        let mut turns = heard();
        turns.request(&req("p1", "p1", "app", "body", "look_up"), &open(), no, 0);
        assert_eq!(turns.request(&nod, &open(), no, 1), Taken::Waits);
        // Nobody said when either line was said.
        let mut turns = Turns::new();
        turns.request(&dance, &open(), no, 0);
        assert_eq!(turns.request(&nod, &open(), no, 1), Taken::Waits);
    }

    /// "Sit down" during a dance they asked for: the height is the step of a run asked for in the newer
    /// line, so it takes the dance's place, or that of a dance that still waits. The dance's next step,
    /// or a move asked for late in its older line, takes nothing back.
    #[test]
    fn a_skills_step_of_a_newer_line_takes_the_place_of_an_older_move() {
        let yes = &|_: &str| Some(true);
        let heard = || {
            let mut turns = Turns::new();
            turns.line_ended("line-1", 100);
            turns.line_ended("line-2", 200);
            turns.request(&wiggles("dances", "line-1"), &open(), yes, 0);
            turns.request(&wiggles("sits", "line-2"), &open(), yes, 0);
            turns
        };
        let sit = req("sit", "sits", "skill", "body", "stand");
        let mut talks = req("dance", "dance", "talk", "body", "aim_desk");
        talks.asked_by = Some("line-1".into());
        for dance in [talks, req("dance", "dances", "skill", "body", "aim_desk")] {
            let mut turns = heard();
            let taken = turns.request(&dance, &open(), yes, 0);
            assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
            let taken = turns.request(&sit, &open(), yes, 1);
            assert!(
                matches!(given(&taken), Ask::Move { instead: Some(Some(old)), .. } if old == "dance"),
                "{taken:?}"
            );
            let next = req("next", "dances", "skill", "body", "look_left");
            assert_eq!(turns.request(&next, &open(), yes, 2), Taken::Waits);
            let mut late = req("late", "late", "thought", "body", "look_up");
            late.asked_by = Some("line-1".into());
            let taken = turns.request(&late, &open(), yes, 3);
            assert_eq!(taken, Taken::Passed("withdrawn"));

            let looking = Gate {
                head_reflex: true,
                ..open()
            };
            let mut turns = heard();
            assert_eq!(turns.request(&dance, &looking, yes, 0), Taken::Waits);
            assert_eq!(turns.request(&sit, &looking, yes, 1), Taken::Waits);
            let done = turns.poll(&open(), yes, 2);
            assert!(
                matches!(&done[..], [(Some(first), Taken::Given(_))] if first.id == "sit"),
                "{done:?}"
            );
        }
    }

    /// "Look left, then nod", asked while the head is busy: the look fails, so the nod goes no
    /// further. A move asked for in another line still plays, with neither line's end known.
    #[test]
    fn a_plan_a_person_asked_for_ends_with_its_failed_move() {
        let no = &unjudged;
        let asked = |id: &str, cause: &str, what: &str| {
            let mut act = req(id, cause, "talk", "body", what);
            act.asked_by = Some(cause.into());
            act
        };
        let mut turns = Turns::new();
        turns.request(&turn_to("a1", Some("called")), &open(), no, 0);
        for (id, cause, what) in [
            ("r1-0", "l1", "look_left"),
            ("r1-1", "l1", "look_up"),
            ("r2-0", "l2", "look_left"),
        ] {
            assert_eq!(
                turns.request(&asked(id, cause, what), &open(), no, 10),
                Taken::Waits
            );
        }
        turns.outcome("a1", &Went::Did, &open(), 20);
        turns.poll(&open(), no, 20);
        turns.outcome("r1-0", &Went::Failed, &open(), 30);
        let passed = turns.passed_over();
        assert_eq!(
            passed
                .iter()
                .map(|(r, why)| (r.id.as_str(), *why))
                .collect::<Vec<_>>(),
            [("r1-1", "before_ended")]
        );
        let done = turns.poll(&open(), no, 30);
        assert!(
            matches!(&done[..], [(Some(request), Taken::Given(_))] if request.id == "r2-0"),
            "{done:?}"
        );
    }

    /// While a paired computer holds the head, every move of the lamp's own
    /// minds is `leased`, turning to someone too; the light still goes, and so does a move a person
    /// asks for: "Lamp, nod" nods while somebody's laptop has the head.
    #[test]
    fn a_leased_head_takes_no_move_of_the_lamps_own() {
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        let no = &unjudged;
        for (id, from, what) in [
            ("a1", "attention", "look"),
            ("s1-0", "thought", "look_up"),
            ("e1", "expression", "look_up"),
        ] {
            assert_eq!(
                Turns::new().request(&called(req(id, id, from, "body", what)), &leased, no, 0),
                Taken::Passed("leased"),
                "{from}"
            );
        }
        let light = req("s1-1", "s1", "thought", "light", "warm");
        assert!(matches!(
            Turns::new().request(&light, &leased, no, 0),
            Taken::Given(_)
        ));
        let mut asked = req("a2", "line-1", "talk", "body", "look_up");
        asked.asked_by = Some("line-1".into());
        let taken = Turns::new().request(&asked, &leased, no, 0);
        assert!(
            matches!(
                given(&taken),
                Ask::Move {
                    priority: Priority::Person,
                    ..
                }
            ),
            "{taken:?}"
        );
        // What waited behind the head's turn is passed over once it's leased.
        let mut turns = Turns::new();
        turns.request(
            &req("s2-0", "s2", "thought", "body", "look_right"),
            &open(),
            no,
            0,
        );
        turns.request(
            &req("s2-1", "s2", "thought", "body", "look_up"),
            &open(),
            no,
            0,
        );
        assert_eq!(turns.outcome("s2-0", &Went::Did, &leased, 1), None);
    }

    /// The body's own curious moves go by their names, "perk up" as
    /// `perk_up`, with `args.level` from 1 to 5 carried, and none otherwise.
    #[test]
    fn a_moves_liveliness_is_carried_only_from_one_to_five() {
        let no = &unjudged;
        let mut peek: ActRequest = serde_json::from_value(json!({"id": "c1", "at_us": 1,
            "cause": "c", "from": "thought", "action": {"kind": "body", "what": "look_up",
            "args": {"level": 4}}}))
        .unwrap();
        assert!(matches!(
            given(&Turns::new().request(&peek, &open(), no, 0)),
            Ask::Move { level: Some(4), .. }
        ));
        for (n, level) in [json!(0), json!(6), json!("high")].into_iter().enumerate() {
            peek.id = format!("c-{n}");
            peek.action.args.insert("level".into(), level);
            assert!(matches!(
                given(&Turns::new().request(&peek, &open(), no, 0)),
                Ask::Move { level: None, .. }
            ));
        }
    }

    /// A `stand` says how high, for whoever asks it, and no other move does. One without a height
    /// says none, and one that isn't a height is no ask.
    #[test]
    fn a_stand_is_asked_at_its_height() {
        let share = |what: &str, args: Value| {
            let mut stand = req("c1", "c", "skill", "body", what);
            stand.action.args = serde_json::from_value(args).unwrap();
            assert_eq!(stand.check(), Ok(()));
            match Turns::new().request(&stand, &open(), &unjudged, 0) {
                Taken::Given(Ask::Move { name, share, .. }) if name == what => Some(share),
                Taken::Passed("unknown_move") => None,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(share("stand", json!({"share": 60})), Some(Some(60)));
        assert_eq!(share("stand", json!({})), Some(None));
        assert_eq!(share("look_up", json!({"share": 60})), Some(None));
        for not in [json!(0), json!(101), json!("low")] {
            assert_eq!(share("stand", json!({"share": not})), None);
        }
    }

    /// A pose takes no turn: a move is made over it, and it is said again each second, toward where
    /// its asker says now. Each ends once: by its time, its asker, a stop, or another's place.
    #[test]
    fn a_pose_is_held_under_the_moves_and_ends_once() {
        const S: u64 = 1_000_000;
        let pose = |id: &str, from: &str, args: Value| {
            let mut pose = req(id, "run-1", from, "body", "pose");
            pose.action.args = serde_json::from_value(args).unwrap();
            assert_eq!(pose.check(), Ok(()));
            pose
        };
        let reading = |id: &str, toward: f64| {
            let args = json!({"name": "reading", "toward": toward, "lasts_ms": 3_000});
            pose(id, "skill", args)
        };
        let ends = |turns: &mut Turns| -> Vec<_> {
            let over = turns.poses_over().into_iter();
            over.map(|over| (over.request.id, over.went, over.why))
                .collect()
        };
        let mut turns = Turns::new();
        let ask = |turns: &mut Turns, request: &ActRequest, at: u64| {
            turns.request(request, &open(), &unjudged, at)
        };
        let given = |id: &str| Taken::Given(Ask::Pose { id: id.into() });
        assert_eq!(ask(&mut turns, &reading("p1", 0.5), S), given("p1"));
        let said = json!({"mood": "reading", "level": 0, "toward": 0.5});
        assert_eq!(turns.pose_due(S), Some(said));
        assert_eq!(turns.pose_due(S + S / 2), None);
        // The head is free for a move meanwhile.
        let nod = ask(
            &mut turns,
            &req("n1", "run-1", "skill", "body", "look_up"),
            S + 1,
        );
        assert!(matches!(nod, Taken::Given(Ask::Move { .. })), "{nod:?}");
        // Renewed under the same id, and no longer once that is over.
        assert_eq!(
            ask(&mut turns, &reading("p1", -0.5), 3 * S),
            Taken::Renewed(None)
        );
        assert_eq!(turns.pose_due(3 * S).unwrap()["toward"], json!(-0.5));
        assert!(turns.pose_due(5 * S).is_some() && ends(&mut turns).is_empty());
        assert_eq!(turns.pose_due(6 * S), None);
        assert_eq!(ends(&mut turns), [("p1".to_owned(), Went::Did, "")]);
        assert_eq!(
            ask(&mut turns, &reading("p1", 0.0), 6 * S),
            Taken::Passed("seen")
        );
        // Another's takes its place, unless its asker goes before.
        ask(&mut turns, &reading("p2", 0.0), 7 * S);
        assert_eq!(ask(&mut turns, &reading("p3", 0.0), 7 * S), given("p3"));
        assert_eq!(ends(&mut turns), [("p2".to_owned(), Went::Cut, "replaced")]);
        let idle = pose("p4", "expression", json!({"name": "reading"}));
        assert_eq!(ask(&mut turns, &idle, 7 * S), Taken::Passed("busy"));
        // Its own asker takes it back, and nobody else.
        assert_eq!(turns.withdraw("p3", ActFrom::Computer), Withdrawn::Over);
        assert_eq!(turns.withdraw("p3", ActFrom::Skill), Withdrawn::Posed);
        assert_eq!(
            ends(&mut turns),
            [("p3".to_owned(), Went::Cut, "withdrawn")]
        );
        assert_eq!(turns.pose_due(8 * S), None);
        // A stop.
        ask(&mut turns, &reading("p5", 0.0), 8 * S);
        turns.stop(9 * S, 9 * S);
        assert_eq!(ends(&mut turns), [("p5".to_owned(), Went::Cut, "stopped")]);
        assert_eq!(turns.pose_due(9 * S), None);
        // One there isn't.
        for args in [
            json!({}),
            json!({"name": "sleeping"}),
            json!({"name": "reading", "toward": 2}),
        ] {
            let none = pose("p6", "skill", args);
            let taken = ask(&mut Turns::new(), &none, S);
            assert_eq!(taken, Taken::Passed("unknown_move"));
        }
    }

    /// A person's own app ranks above the lamp's own minds: the lamp's holds
    /// never hold it, and the lease (its own, often) never takes its move.
    #[test]
    fn a_persons_app_is_neither_held_nor_leased() {
        let no = &unjudged;
        let app = req("p1", "p1", "app", "body", "look_up");
        assert!(matches!(
            Turns::new().request(&app, &Gate::default(), no, 0),
            Taken::Given(_)
        ));
        let leased = Gate {
            head_leased: true,
            ..open()
        };
        assert!(matches!(
            Turns::new().request(&app, &leased, no, 0),
            Taken::Given(_)
        ));
        let mut turns = Turns::new();
        turns.request(
            &req("s1-0", "s1", "thought", "body", "look_up"),
            &open(),
            no,
            0,
        );
        assert!(
            matches!(turns.request(&app, &open(), no, 1), Taken::Given(_)),
            "rank 2 cuts 5"
        );
    }

    /// A step's later moves follow its first in order; a move cut, dropped
    /// or failed passes over what waits; a higher rank passes it over too.
    #[test]
    fn a_steps_moves_follow_one_another() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let lean = req("s1-0", "s1", "thought", "body", "look_right");
        let look = req("s1-1", "s1", "thought", "body", "look");
        let nod = req("s1-2", "s1", "thought", "body", "look_up");
        assert!(matches!(
            turns.request(&lean, &open(), no, 0),
            Taken::Given(_)
        ));
        assert_eq!(turns.request(&look, &open(), no, 0), Taken::Follows);
        assert_eq!(turns.request(&nod, &open(), no, 0), Taken::Follows);
        let next = turns.outcome("s1-0", &Went::Did, &open(), 1).unwrap();
        assert!(matches!(next, Ask::Move { ref name, .. } if name == "look_at_face"));
        let next = turns.outcome("s1-1", &Went::Did, &open(), 2).unwrap();
        assert!(matches!(next, Ask::Move { ref name, .. } if name == "look_up"));
        assert_eq!(turns.outcome("s1-2", &Went::Did, &open(), 3), None);
        for went in [Went::Cut, Went::Dropped, Went::Failed] {
            let mut turns = Turns::new();
            turns.request(&lean, &open(), no, 0);
            turns.request(&look, &open(), no, 0);
            assert_eq!(turns.outcome("s1-0", &went, &open(), 1), None, "{went:?}");
            assert_eq!(turns.waiting(), 0);
            // Each one passed over is told, so every request has its line.
            let passed = turns.passed_over();
            assert_eq!(passed.len(), 1);
            assert_eq!(
                (passed[0].0.id.as_str(), passed[0].1),
                ("s1-1", "before_ended")
            );
        }
        let mut turns = Turns::new();
        turns.request(&lean, &open(), no, 0);
        turns.request(&look, &open(), no, 0);
        let turn_to = called(req("a1", "f1", "attention", "body", "look"));
        assert!(matches!(
            turns.request(&turn_to, &open(), no, 1),
            Taken::Given(_)
        ));
        assert_eq!(turns.waiting(), 0, "a higher rank passes the plan over");
        assert_eq!(turns.passed_over()[0].1, "busy");
        // A lost outcome: the next move goes once the turn lapses.
        let mut turns = Turns::new();
        turns.request(&lean, &open(), no, 0);
        turns.request(&look, &open(), no, 0);
        assert!(turns.poll(&open(), no, MOVE_HOLDS_US - 1).is_empty());
        assert_eq!(turns.poll(&open(), no, MOVE_HOLDS_US).len(), 1);
    }

    /// A move holds its turn long enough to play whole, from a fold too: v1's
    /// longest moves outlast 10 s, so a move's hold is 20 s, a light's and a
    /// talk's 10 s. `lasts_ms` shortens it, and never past the kind's own.
    #[test]
    fn a_move_holds_its_turn_long_enough_to_play_whole() {
        assert_eq!(holds_us(ActionKind::Body), MOVE_HOLDS_US);
        assert_eq!(holds_us(ActionKind::Light), HOLDS_US);
        // Scanning, 11.3 s, from a fold, which stands first in up to 6 s.
        const { assert!(MOVE_HOLDS_US > 11_300_000 + 6_000_000) };
        let no = &unjudged;
        let mut turns = Turns::new();
        let scanning = req("s1-0", "s1", "thought", "body", "aim_down");
        assert!(matches!(
            turns.request(&scanning, &open(), no, 0),
            Taken::Given(_)
        ));
        let nod = req("s2-0", "s2", "thought", "body", "look_up");
        assert_eq!(turns.request(&nod, &open(), no, HOLDS_US), Taken::Waits);
        let later = req("s3-0", "s3", "thought", "body", "look_up");
        assert!(matches!(
            turns.request(&later, &open(), no, MOVE_HOLDS_US),
            Taken::Given(_)
        ));
        let mut long = req("s4-0", "s4", "thought", "body", "look_up");
        long.action.args.insert("lasts_ms".into(), json!(60_000));
        assert_eq!(lasts_us(&long), MOVE_HOLDS_US);
        let mut glow = req("s4-1", "s4", "thought", "light", "warm");
        glow.action.args.insert("lasts_ms".into(), json!(60_000));
        assert_eq!(lasts_us(&glow), HOLDS_US);
    }

    /// The quiet after a stop holds what the lamp starts, never its answer to
    /// the line that ends it. A mute or a closed slide still shuts both.
    #[test]
    fn a_called_line_is_answered_while_the_gate_still_holds_all() {
        let quiet = Gate {
            hold: Some(GateHold {
                scopes: vec!["all".into()],
                why: Some("stop".into()),
                word_us: None,
                told_to_wait: None,
            }),
            world_holds: vec!["all".into()],
            ..open()
        };
        let answer = |id: &str, line: &str| {
            let mut request = req(id, "s1", "thought", "talk", "tell him the time");
            request.action.answers = Some(line.into());
            request
        };
        let mut turns = Turns::new();
        let own = req("t0", "s1", "thought", "talk", "greet him");
        assert_eq!(
            turns.request(&own, &quiet, &judged, 0),
            Taken::Passed("held")
        );
        assert!(matches!(
            turns.request(&answer("t1", "line-7"), &quiet, &judged, 0),
            Taken::Given(Ask::Talk { .. })
        ));
        assert_eq!(
            turns.request(&answer("t2", "line-8"), &quiet, &judged, 0),
            Taken::Passed("not_for_lamp")
        );
        let shut = Gate {
            may_say: Some(GateMaySay::of(MaySay::Nothing)),
            ..quiet
        };
        assert_eq!(
            Turns::new().request(&answer("t3", "line-7"), &shut, &judged, 0),
            Taken::Passed("shut")
        );
    }

    /// A skill's line that nobody asked for waits for the voice, and is asked about only then. A part's line behind it still
    /// goes between two sentences of the story.
    #[test]
    fn a_line_still_to_be_weighed_holds_none_that_goes_between_two_sentences() {
        let mut turns = Turns::new();
        let mut story = req("story", "story", "talk", "talk", "answer");
        story.action.answers = Some("answer".into());
        story.piece = Some(
            serde_json::from_value(json!({"talk":"story","n":1,"text":"Once upon a time."}))
                .unwrap(),
        );
        turns.request(&story, &open(), &unjudged, 1);
        turns.answering(Some(("answer", 1)));
        let line = |id: &str, from: &str| {
            let mut line = req(id, id, from, "talk", "say");
            let source = json!(format!("{from}:rest"));
            line.action.args.insert(ActRequest::SOURCE.into(), source);
            let piece = json!({"talk": id, "n": 1, "text": "Time for a break.", "ended": "whole"});
            line.piece = serde_json::from_value(piece).unwrap();
            line
        };
        turns.runs.push_back(Run {
            id: "rest".into(),
            asked_by: None,
            stopped: false,
            moved: false,
            why: None,
            withheld: None,
            forgot_us: None,
        });
        let rest = line("rest", "skill");
        assert_eq!(turns.request(&rest, &open(), &unjudged, 2), Taken::Waits);
        assert!(turns.poll(&open(), &unjudged, 3).is_empty(), "not yet");
        let update = line("update", "part");
        assert_eq!(turns.request(&update, &open(), &unjudged, 4), Taken::Waits);
        let done = turns.poll(&open(), &unjudged, 5);
        assert!(
            matches!(&done[..], [(Some(one), Taken::Given(Ask::Say { between: true, .. }))] if one.id == "update"),
            "{done:?}"
        );
        turns.outcome("update", &Went::Did, &open(), 6);
        turns.outcome("story", &Went::Did, &open(), 6);
        turns.answering(None);
        let done = turns.poll(&open(), &unjudged, 7);
        assert!(
            matches!(&done[..], [(None, Taken::Given(Ask::Fits { id, .. }))] if id == "rest"),
            "{done:?}"
        );
    }

    /// The news of a job and a remark let in what somebody set to sound at its time, and keep the voice meanwhile. A
    /// timer lets in no other, nor does news let in other news.
    #[test]
    fn what_was_set_goes_between_the_sentences_of_whatever_is_said() {
        let owed = |id: &str, rings: bool| {
            let mut due = req(id, id, "talk", "talk", "tea");
            due.asked_by = Some(id.to_owned());
            if rings {
                (due.action.args).insert(ActRequest::RINGS.to_owned(), json!(true));
            }
            due
        };
        let remark = req("says", "says", "thought", "talk", "nice plant");
        for (says, comes, goes) in [
            (owed("says", false), owed("comes", true), true),
            (remark.clone(), owed("comes", true), true),
            (owed("says", true), owed("comes", true), false),
            (owed("says", false), owed("comes", false), false),
        ] {
            let mut turns = Turns::new();
            let said = turns.request(&says, &open(), &unjudged, 1);
            assert!(matches!(said, Taken::Given(_)));
            let taken = turns.request(&comes, &open(), &unjudged, 2);
            assert_eq!(matches!(taken, Taken::Given(_)), goes, "{taken:?}");
            assert!(turns.has("says"), "it keeps its turn");
            // One that waited has the voice once that is over.
            let over = if goes { "comes" } else { "says" };
            turns.outcome(over, &Went::Did, &open(), 3);
            turns.poll(&open(), &unjudged, 4);
            assert_eq!((turns.has("says"), turns.has("comes")), (goes, !goes));
        }
        // It breaks into no answer that is still to come.
        let mut turns = Turns::new();
        turns.answering(Some(("answer", 1)));
        turns.answer_owed = true;
        let taken = turns.request(&owed("comes", true), &open(), &unjudged, 1);
        assert_eq!(taken, Taken::Waits);
    }

    #[test]
    fn a_story_break_is_for_a_part_or_what_somebody_asked_for() {
        let mut turns = Turns::new();
        let mut long = req("story", "story", "talk", "talk", "answer");
        long.action.answers = Some("answer".into());
        long.piece = Some(
            serde_json::from_value(json!({"talk":"story","n":1,"text":"Once upon a time."}))
                .unwrap(),
        );
        assert!(matches!(
            turns.request(&long, &open(), &unjudged, 1),
            Taken::Given(Ask::Say { .. })
        ));
        turns.answering(Some(("answer", 1)));
        let ordinary = req("later", "later", "thought", "talk", "news");
        assert!(matches!(
            turns.request(&ordinary, &open(), &unjudged, 2),
            Taken::Waits
        ));
        let mut due = req("timer", "timer", "talk", "talk", "tea");
        due.asked_by = Some(due.id.clone());
        due.action
            .args
            .insert(ActRequest::RINGS.to_owned(), json!(true));
        let mut protected = Turns::new();
        long.piece.as_mut().unwrap().unbroken = true;
        protected.request(&long, &open(), &unjudged, 1);
        protected.answering(Some(("answer", 1)));
        assert_eq!(protected.request(&due, &open(), &unjudged, 2), Taken::Waits);
        let mut pending = Turns::new();
        pending.answering(Some(("answer", 1)));
        pending.answer_owed = true;
        assert!(matches!(
            pending.request(&due, &open(), &unjudged, 2),
            Taken::Waits
        ));
        pending.answer_owed = false;
        assert!(matches!(
            pending.poll(&open(), &unjudged, 3).as_slice(),
            [(_, Taken::Given(Ask::Talk { .. }))]
        ));
        let taken = turns.request(&due, &open(), &unjudged, 3);
        assert!(matches!(taken, Taken::Given(Ask::Talk { .. })), "{taken:?}");
        assert_eq!(turns.now().voice.now.unwrap().id, "answer");
        assert!(
            turns
                .now()
                .voice
                .waiting
                .iter()
                .any(|held| held.id == "timer")
        );
        assert!(turns.poll(&open(), &unjudged, 4).is_empty());
        turns.outcome("timer", &Went::Did, &open(), 5);
        assert!(turns.poll(&open(), &unjudged, 6).is_empty());
        assert!(turns.has("story") && !turns.has("timer"));
        let mut part = req("update", "update", "part", "talk", "say");
        part.action
            .args
            .insert(ActRequest::SOURCE.into(), json!("part:update"));
        part.piece = serde_json::from_value(
            json!({"talk":"update","n":1,"text":"Updating now.","ended":"whole"}),
        )
        .unwrap();
        assert!(matches!(
            turns.request(&part, &open(), &unjudged, 6),
            Taken::Given(Ask::Say { between: true, .. })
        ));
        turns.talks_on("update", 100, false);
        assert!(
            turns.held[&Device::BetweenSentences].until_us > turns.held[&Device::Voice].until_us
        );
        let mut job = req("job", "job", "talk", "talk", "news");
        job.asked_by = Some("job".into());
        assert_eq!(turns.request(&job, &open(), &unjudged, 6), Taken::Waits);
        turns.outcome("update", &Went::Did, &open(), 6);
        assert!(matches!(
            turns.poll(&open(), &unjudged, 6).as_slice(),
            [(_, Taken::Given(Ask::Talk { .. }))]
        ));
        turns.outcome("job", &Went::Did, &open(), 6);
        turns.outcome("story", &Went::Did, &open(), 6);
        turns.answering(None);
        assert_eq!(turns.poll(&open(), &unjudged, 7).len(), 1);
    }

    /// On a lamp put to sleep a talk goes that a person set to sound at its time, and a warning, and no other.
    /// Muted, those don't either. Only a follow-up for the same call carries its receipt.
    #[test]
    fn a_sleeping_lamp_rings_and_says_nothing_else() {
        let due = |rings: bool, from: &str| {
            let mut due = req("due-1", "due-1", from, "talk", "tell what is due");
            due.asked_by = Some("due-1".into());
            if rings {
                due.action.args = [(ActRequest::RINGS.to_owned(), json!(true))].into();
            }
            due
        };
        let goes = |request: &ActRequest, may: MaySay| {
            let gate = Gate {
                may_say: Some(GateMaySay::of(may)),
                ..open()
            };
            Turns::new().request(request, &gate, &unjudged, 0) != Taken::Passed("shut")
        };
        let mut again = due(true, "thought");
        again.action.what = pai_msgs::MindTalk::WAKE_AGAIN.into();
        again.asked_by = None;
        assert!(!goes(&again, MaySay::Set));
        again
            .action
            .args
            .insert(pai_msgs::MindTalk::RANG_US.into(), json!(1));
        for (request, asleep) in [
            (again, true),
            (due(true, "talk"), true),
            (due(false, "talk"), false),
            (due(true, "thought"), false),
            // A warning of `pai-skills`', that the air reads like smoke.
            (due(true, "skill"), true),
            (due(false, "skill"), false),
        ] {
            assert_eq!(goes(&request, MaySay::Set), asleep, "{request:?}");
            assert!(!goes(&request, MaySay::Nothing), "{request:?}");
            assert!(goes(&request, MaySay::All), "{request:?}");
        }
    }

    /// Muted, the lamp says nobody's line, a computer's or a part's no more than its own; what a computer moves still
    /// goes. A hold on the lamp's own words holds no line.
    #[test]
    fn nobodys_line_is_said_while_the_slide_is_closed() {
        let line = |from: &str, source: &str| {
            let mut line = req("l1", "l1", from, "talk", "say");
            line.cause = None;
            let piece = json!({"talk": "l1", "n": 1, "text": "Time for tea.", "ended": "whole"});
            line.piece = serde_json::from_value(piece).unwrap();
            line.action.args = [("source".to_owned(), json!(source))].into();
            assert_eq!(line.check(), Ok(()));
            line
        };
        let shut = Gate {
            may_say: Some(GateMaySay::of(MaySay::Nothing)),
            ..open()
        };
        let held = Gate {
            hold: Some(GateHold {
                scopes: vec!["all".into()],
                why: Some("stop".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        for (from, source) in [
            ("skill", "skill:tea"),
            ("part", "part:wifi"),
            ("computer", "control:c_1"),
        ] {
            let line = line(from, source);
            let asked = |gate| Turns::new().request(&line, gate, &judged, 0);
            assert_eq!(asked(&shut), Taken::Passed("shut"), "{from}");
            assert!(matches!(asked(&held), Taken::Given(_)), "{from}");
        }
        let mut nod = req("m1", "m1", "computer", "body", "look_up");
        nod.action.args = [("source".to_owned(), json!("control:c_1"))].into();
        assert!(matches!(
            Turns::new().request(&nod, &shut, &judged, 0),
            Taken::Given(_)
        ));
    }

    /// A talk the voice can't say leaves its step's move and light: muted, the
    /// lamp still nods; the light keeps its level, and is no more than that.
    #[test]
    fn a_talk_passed_over_leaves_its_moves_and_its_light() {
        // A move is the library's act, one the body has no name for too; a look is the body's.
        let package = json!({"moves": ["sway", "look at him"], "light": "warm",
            "level": 2, "feeling": "happy"});
        let mut talk = req("s1-0", "s1", "thought", "talk", "greet him");
        talk.action.args = serde_json::from_value(package).unwrap();
        let muted = Gate {
            world_holds: vec!["speak".into()],
            ..open()
        };
        let mut turns = Turns::new();
        turns.library = std::iter::once("sway".to_owned()).collect();
        assert_eq!(
            turns.request(&talk, &muted, &unjudged, 0),
            Taken::Passed("world_holds")
        );
        let left = turns.left_of(&talk, "world_holds");
        let kinds: Vec<_> = left.iter().map(|act| act.action.kind).collect();
        assert_eq!(
            kinds,
            [ActionKind::Act, ActionKind::Body, ActionKind::Light]
        );
        let told: Vec<_> = left
            .iter()
            .map(|act| (act.id.as_str(), act.action.what.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                ("s1-0-m1", "sway"),
                ("s1-0-m2", "look at him"),
                ("s1-0-light", "warm")
            ]
        );
        assert_eq!(left[2].action.args["level"], json!(2));
        assert!(left.iter().all(|act| act.cause == talk.cause));
        let taken: Vec<_> = left
            .iter()
            .map(|act| turns.request(act, &muted, &unjudged, 1))
            .collect();
        assert!(
            matches!(
                &taken[..],
                [
                    Taken::Given(Ask::Act(_)),
                    Taken::Follows,
                    Taken::Given(Ask::Light { .. })
                ]
            ),
            "{taken:?}"
        );
        // Asked again, or under way: nothing plays twice.
        assert!(turns.left_of(&talk, "seen").is_empty());
        let mut turns = Turns::new();
        given(&turns.request(&talk, &open(), &unjudged, 0));
        assert!(turns.left_of(&talk, "held").is_empty());
        // Asked before a stop, its acts go no further either.
        let mut turns = Turns::new();
        turns.stop(5, 5);
        for act in turns.left_of(&talk, "held") {
            let taken = turns.request(&act, &open(), &unjudged, 6);
            assert_eq!(taken, Taken::Passed("held"));
        }
        // A talk with no package, and any other act, leaves nothing.
        let plain = req("s2-0", "s2", "thought", "talk", "greet him");
        assert!(turns.left_of(&plain, "busy").is_empty());
        let nod = req("s2-1", "s2", "thought", "body", "nod");
        assert!(turns.left_of(&nod, "busy").is_empty());
    }

    /// A move marked in the lamp's words takes its turn as its phrase begins:
    /// over the brain's own move, and once the one marked before it is done:
    /// the newest mark waits, for as long as the words last. What a person
    /// asked for with the tool is never cut by a mark, and one that waits goes
    /// before the next mark.
    #[test]
    fn a_marked_move_waits_out_the_one_marked_before_it() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let of = |id: &str, speech: &str| {
            let mut request = req(id, "l-7", "talk", "body", "look_up");
            request.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
                of: speech.into(),
                mark: id.into(),
            }));
            request
        };
        let marked = |id: &str| of(id, "l-7");
        let brain = req("s1-0", "s1", "thought", "body", "glance");
        assert!(matches!(
            turns.request(&brain, &open(), no, 0),
            Taken::Given(_)
        ));
        assert!(matches!(
            turns.request(&marked("a1"), &open(), no, 10),
            Taken::Given(Ask::Move { .. })
        ));
        // The words are at the third mark before the first one's move is done: the second is let go.
        for id in ["a1b", "a2"] {
            assert_eq!(turns.request(&marked(id), &open(), no, 20), Taken::Follows);
            assert!(turns.has_head("a1"));
        }
        let told = turns.passed_over();
        assert!(matches!(&told[..], [(older, "withdrawn")] if older.id == "a1b"));
        let next = turns.outcome("a1", &Went::Did, &open(), 30);
        assert!(next.is_some_and(|next| next.id() == "a2"));
        assert!(turns.has_head("a2"));
        // The words are over while the next mark waits: it is the last they said the body does, and it
        // goes once the one that plays is finished.
        assert_eq!(
            turns.request(&marked("a2b"), &open(), no, 35),
            Taken::Follows
        );
        turns.speech_said("l-6", false);
        assert_eq!(turns.waiting(), 1);
        turns.speech_said("l-7", false);
        assert!(turns.passed_over().is_empty());
        assert!(turns.has_head("a2"));
        assert_eq!(turns.waiting(), 1);
        // Its talker takes it back.
        assert!(matches!(
            turns.withdraw("a2b", ActFrom::Talk),
            Withdrawn::Waited(_)
        ));
        // Another speech's mark is no next one.
        let other = turns.request(&of("b1", "say-9"), &open(), no, 40);
        assert_eq!(other, Taken::Passed("busy"));
        // Asked for with the tool: it waits for the mark's move, and the next mark doesn't go before it.
        let shy = req("d1", "l-7", "talk", "body", "aim_up");
        assert_eq!(turns.request(&shy, &open(), no, 50), Taken::Follows);
        let third = turns.request(&marked("a3"), &open(), no, 60);
        assert_eq!(third, Taken::Passed("busy"));
        let next = turns.outcome("a2", &Went::Did, &open(), 70);
        assert!(next.is_some_and(|next| next.id() == "d1"));
        // Nor is it cut by one.
        let fourth = turns.request(&marked("a4"), &open(), no, 80);
        assert_eq!(fourth, Taken::Passed("busy"));
        assert!(turns.has_head("d1"));
        assert_eq!(turns.waiting(), 0);
    }

    /// "Hey Lamp, just nod": the answer is a nod and no word, and the lamp has just begun to look at who called. The nod comes as that look ends; it was lost as `busy`, and
    /// nobody asked again (`door-nod`, #13331). A stop meanwhile ends it, one beside a move that came another way is let go, and an idea of the thinking's stays an idea.
    #[test]
    fn a_nod_that_is_the_whole_answer_waits_out_the_look_to_who_called() {
        let no = &unjudged;
        let fresh = || {
            let mut turns = Turns::new();
            turns.library = std::iter::once("nod".to_owned()).collect();
            turns
        };
        let nod = || req("d1-m1", "line-1", "talk", "act", "nod");
        for why in ["heard", "called"] {
            let looks = || {
                let mut turns = fresh();
                let look = turns.request(&turn_to("t1-0", Some(why)), &open(), no, 0);
                assert!(matches!(look, Taken::Given(_)), "{look:?}");
                assert_eq!(turns.request(&nod(), &open(), no, 10), Taken::Follows);
                turns
            };
            let next = looks().outcome("t1-0", &Went::Did, &open(), 1_600_000);
            assert!(
                matches!(&next, Some(Ask::Act(act)) if act.id == "d1-m1"),
                "{why}: {next:?}"
            );
            let mut turns = looks();
            turns.stop(20, 20);
            assert_eq!(turns.outcome("t1-0", &Went::Cut, &open(), 30), None);
            assert!(turns.poll(&open(), no, 40).is_empty(), "a stop ends it");
        }
        // The body's own look, which no turn here names; and a move that came another way.
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let mut turns = fresh();
        assert_eq!(turns.request(&nod(), &looking, no, 10), Taken::Follows);
        let done = turns.poll(&open(), no, 1_000_000);
        assert!(
            matches!(&done[..], [(None, Taken::Given(Ask::Act(act)))] if act.id == "d1-m1"),
            "{done:?}"
        );
        let nods = Gate {
            head_elsewhere: true,
            ..looking
        };
        let taken = fresh().request(&nod(), &nods, no, 10);
        assert_eq!(taken, Taken::Passed("busy"));
        // With nothing in its way it goes at once, as before.
        let taken = fresh().request(&nod(), &open(), no, 10);
        assert!(matches!(taken, Taken::Given(_)), "{taken:?}");
    }

    /// "It is close in here": the lamp turns to who said it, and the skill the thinking picks has its line said within that
    /// look. Its gesture waits the look out, where it was lost as `busy`, and its run's end takes it back.
    #[test]
    fn a_skills_gesture_waits_out_the_turn_to_who_spoke() {
        let no = &unjudged;
        let fresh = || {
            let mut turns = Turns::new();
            turns.library = std::iter::once("sleepy".to_owned()).collect();
            turns
        };
        let turned = |why: &str| {
            let mut turns = fresh();
            let look = turns.request(&turn_to("t1-0", Some(why)), &open(), no, 0);
            assert!(matches!(look, Taken::Given(_)), "{look:?}");
            turns
        };
        let gesture = |id: &str| req(id, "fits-0", "skill", "act", "sleepy");
        for why in ["heard", "called", "arrived"] {
            let mut turns = turned(why);
            assert_eq!(
                turns.request(&gesture("g1"), &open(), no, 10),
                Taken::Follows
            );
            let next = turns.outcome("t1-0", &Went::Did, &open(), 1_000_000);
            assert!(
                matches!(&next, Some(Ask::Act(act)) if act.id == "g1"),
                "{why}: {next:?}"
            );
        }
        // Its run is over, or a stop came, before the look is.
        let mut turns = turned("heard");
        assert_eq!(
            turns.request(&gesture("g1"), &open(), no, 10),
            Taken::Follows
        );
        assert!(matches!(
            turns.withdraw("g1", ActFrom::Skill),
            Withdrawn::Waited(_)
        ));
        assert!(turns.outcome("t1-0", &Went::Did, &open(), 20).is_none());
        // The body's own look to who called, which no turn here names, is waited out the same way; a move that came another
        // way may be long, and isn't.
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let mut turns = fresh();
        let taken = turns.request(&gesture("g1"), &looking, no, 10);
        assert_eq!(taken, Taken::Follows);
        assert!(turns.poll(&looking, no, 500_000).is_empty());
        let done = turns.poll(&open(), no, 1_000_000);
        assert!(
            matches!(&done[..], [(None, Taken::Given(Ask::Act(act)))] if act.id == "g1"),
            "{done:?}"
        );
        let nods = Gate {
            head_elsewhere: true,
            ..looking
        };
        let taken = fresh().request(&gesture("g1"), &nods, no, 10);
        assert_eq!(taken, Taken::Passed("busy"));
        // Its run moves the head from its first move on, also where that one waited: no idea of the thinking's comes between it
        // and the next (Arena, 28 Dec).
        let mut turns = fresh();
        let run = req("fits-0", "fits", "thought", "skill", "stretch-break");
        assert!(matches!(
            turns.request(&run, &open(), no, 0),
            Taken::Given(_)
        ));
        let look = turns.request(&turn_to("t1-0", Some("heard")), &open(), no, 0);
        assert!(matches!(look, Taken::Given(_)), "{look:?}");
        assert_eq!(
            turns.request(&gesture("g1"), &open(), no, 10),
            Taken::Follows
        );
        assert!(
            turns
                .outcome("t1-0", &Went::Did, &open(), 1_000_000)
                .is_some()
        );
        assert!(
            turns
                .outcome("g1", &Went::Did, &open(), 2_000_000)
                .is_none()
        );
        let glance = req("s1-0", "s1", "thought", "body", "look_up");
        assert_eq!(turns.request(&glance, &open(), no, 2_000_010), Taken::Waits);
        // Behind a dance somebody asked for it would come long after its words: passed over, as before.
        let mut turns = fresh();
        let mut dance = req("a1", "line-1", "talk", "body", "aim_desk");
        dance.asked_by = Some("line-1".into());
        assert!(matches!(
            turns.request(&dance, &open(), &|_: &str| Some(true), 0),
            Taken::Given(_)
        ));
        let taken = turns.request(&gesture("g1"), &open(), no, 10);
        assert_eq!(taken, Taken::Passed("busy"));
        // And an own idea of another part's is no answer to them.
        let mut turns = turned("heard");
        let idea = req("i1", "habit-1", "part", "act", "sleepy");
        assert_eq!(turns.request(&idea, &open(), no, 10), Taken::Passed("busy"));
    }

    /// Somebody comes back, the lamp turns to them, and the kit's first example nods 2 ms later: the nod comes as that look
    /// ends, where it was lost as `busy` (Reviewer 1 on #13392). With nothing in its way it goes at once.
    #[test]
    fn a_programs_nod_waits_out_the_look_to_who_came() {
        let no = &unjudged;
        let fresh = || {
            let mut turns = Turns::new();
            turns.library = std::iter::once("nod".to_owned()).collect();
            turns
        };
        let of = |id: &str, kind: &str, what: &str, source: &str| {
            let mut ask = req(id, "p", "computer", kind, what);
            ask.cause = None;
            ask.action
                .args
                .insert(ActRequest::SOURCE.into(), json!(source));
            ask
        };
        let nod = |id: &str| of(id, "act", "nod", "skill:hello-nod");
        let turned = || {
            let mut turns = fresh();
            let look = turns.request(&turn_to("t1-0", Some("arrived")), &open(), no, 0);
            assert!(matches!(look, Taken::Given(_)), "{look:?}");
            turns
        };
        let waits = || {
            let mut turns = turned();
            assert_eq!(turns.request(&nod("n1"), &open(), no, 2), Taken::Follows);
            turns
        };
        let told = |turns: &mut Turns| -> Vec<(String, &str)> {
            let over = turns.passed_over().into_iter();
            over.map(|(request, why)| (request.id, why)).collect()
        };
        let busy = || vec![("n1".to_owned(), "busy")];
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let nods = Gate {
            head_elsewhere: true,
            ..looking.clone()
        };

        let next = waits().outcome("t1-0", &Went::Did, &open(), 20_000);
        assert!(matches!(&next, Some(Ask::Act(act)) if act.id == "n1"));
        // A move by name as well, and behind the body's own look, which no turn here names.
        let mut turns = turned();
        let up = of("n1", "body", "look_up", "control:c_1");
        assert_eq!(turns.request(&up, &open(), no, 2), Taken::Follows);
        assert!(turns.outcome("t1-0", &Went::Did, &open(), 20_000).is_some());
        let mut turns = fresh();
        assert_eq!(turns.request(&nod("n1"), &looking, no, 2), Taken::Follows);
        assert!(turns.poll(&looking, no, 500_000).is_empty());
        let done = turns.poll(&open(), no, 1_000_000);
        assert!(
            matches!(&done[..], [(None, Taken::Given(Ask::Act(act)))] if act.id == "n1"),
            "{done:?}"
        );
        let taken = fresh().request(&nod("n1"), &open(), no, 2);
        assert!(matches!(taken, Taken::Given(_)), "{taken:?}");

        // Taken back, or a stop: it never plays.
        let mut turns = waits();
        assert!(matches!(
            turns.withdraw("n1", ActFrom::Computer),
            Withdrawn::Waited(_)
        ));
        assert_eq!(turns.outcome("t1-0", &Went::Did, &open(), 20), None);
        let mut turns = waits();
        assert_eq!(turns.stop(20, 20).len(), 1);
        assert!(turns.poll(&open(), no, 40).is_empty());
        // Nor after a look that was cut.
        let mut turns = waits();
        assert_eq!(turns.outcome("t1-0", &Went::Cut, &open(), 20), None);
        assert_eq!(told(&mut turns), [("n1".to_owned(), "before_ended")]);

        // The same program's newer move takes its place; another program's finds it taken.
        let mut turns = waits();
        assert_eq!(turns.request(&nod("n2"), &open(), no, 3), Taken::Follows);
        assert_eq!(told(&mut turns), [("n1".to_owned(), "withdrawn")]);
        let other = of("n3", "act", "nod", "skill:other");
        assert_eq!(turns.request(&other, &open(), no, 4), Taken::Passed("busy"));
        let next = turns.outcome("t1-0", &Went::Did, &open(), 20_000);
        assert!(next.is_some_and(|next| next.id() == "n2"));
        assert!(turns.outcome("n2", &Went::Did, &open(), 30_000).is_none());

        // Whatever else comes for the head lets it go: a second look, what somebody asks for, their app's move, an
        // answer's gesture, a skill's.
        let yes: &dyn Fn(&str) -> Option<bool> = &|_| Some(true);
        let mut dance = req("a1", "line-1", "talk", "body", "aim_desk");
        dance.asked_by = Some("line-1".into());
        for newer in [
            turn_to("t2-0", Some("called")),
            dance.clone(),
            req("a1", "tap", "app", "body", "look_up"),
            req("d1-m1", "line-1", "talk", "act", "nod"),
            req("g1", "fits-0", "skill", "act", "nod"),
        ] {
            let mut turns = waits();
            let taken = turns.request(&newer, &open(), yes, 10);
            assert!(!matches!(taken, Taken::Passed(_)), "{newer:?}: {taken:?}");
            assert_eq!(told(&mut turns), busy(), "{newer:?}");
        }
        // Behind the body's own look what somebody asks for waits too, and goes first, whichever came first.
        let mut turns = fresh();
        assert_eq!(turns.request(&nod("n1"), &looking, no, 2), Taken::Follows);
        assert_eq!(turns.request(&dance, &looking, yes, 3), Taken::Waits);
        assert_eq!(told(&mut turns), busy());
        assert_eq!(
            turns.request(&nod("n2"), &looking, no, 4),
            Taken::Passed("busy")
        );
        // With a look waiting already it isn't the only thing before it.
        let mut turns = turned();
        let second = turns.request(&turn_to("t2-0", Some("called")), &open(), no, 1);
        assert_eq!(second, Taken::Follows);
        assert_eq!(
            turns.request(&nod("n1"), &open(), no, 2),
            Taken::Passed("busy")
        );

        // A move that came another way may be long, also one that begins as the look ends.
        let taken = fresh().request(&nod("n1"), &nods, no, 2);
        assert_eq!(taken, Taken::Passed("busy"));
        let mut turns = waits();
        assert_eq!(turns.outcome("t1-0", &Went::Did, &nods, 20_000), None);
        assert_eq!(told(&mut turns), busy());

        // The end of the look is never told: its 2 s from when the body began it are its end. Never begun, the nod is let go.
        let mut turns = waits();
        turns.began("t1-0", 100);
        assert!(turns.poll(&open(), no, 1_999_999).is_empty());
        let done = turns.poll(&open(), no, 2_000_100);
        assert!(matches!(&done[..], [(None, Taken::Given(ask))] if ask.id() == "n1"));
        let mut turns = waits();
        assert!(turns.poll(&open(), no, MOVE_HOLDS_US).is_empty());
        assert_eq!(told(&mut turns), busy());
    }

    /// A move marked on the lamp's first words waits out its turn to who spoke, 2 s at most, and then plays: a laugh at
    /// a joke, a shy look at a kind word. The next one takes its place there, and a stop drops it.
    #[test]
    fn the_first_marked_move_waits_out_the_turn_to_who_spoke() {
        let no = &unjudged;
        let marked = |id: &str, what: &str| {
            let mut request = req(id, "l-7", "talk", "body", what);
            request.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
                of: "l-7".into(),
                mark: id.into(),
            }));
            request
        };
        let turned = || {
            let mut turns = Turns::new();
            let look = turn_to("t1-0", Some("called"));
            assert!(matches!(
                turns.request(&look, &open(), no, 0),
                Taken::Given(_)
            ));
            let laugh = marked("m1", "aim_wall");
            assert_eq!(turns.request(&laugh, &open(), no, 10), Taken::Follows);
            turns
        };
        let laughs = |ask: &Ask| matches!(ask, Ask::Move { name, .. } if name == "aim_wall");
        // A call asks for two looks, as it is heard and as it is called: the move waits out both.
        let mut turns = Turns::new();
        for (id, why) in [("t1-0", "heard"), ("t2-0", "called")] {
            let look = ActRequest {
                cause: Some("l-7".into()),
                ..turn_to(id, Some(why))
            };
            let taken = turns.request(&look, &open(), no, 0);
            assert_eq!(matches!(taken, Taken::Follows), id == "t2-0", "{taken:?}");
        }
        let nod = marked("m1", "look_up");
        assert_eq!(turns.request(&nod, &open(), no, 10), Taken::Follows);
        let look = turns.outcome("t1-0", &Went::Did, &open(), 700_000);
        assert!(look.is_some_and(|look| look.id() == "t2-0"));
        let next = turns.outcome("t2-0", &Went::Did, &open(), 730_000);
        assert!(
            matches!(&next, Some(Ask::Move { name, .. }) if name == "look_up"),
            "{next:?}"
        );
        // The body's own look to them, which no turn here names, is waited out the same way.
        let looking = Gate {
            head_reflex: true,
            ..open()
        };
        let mut turns = Turns::new();
        let laugh = marked("m1", "aim_wall");
        assert_eq!(turns.request(&laugh, &looking, no, 10), Taken::Follows);
        assert!(turns.poll(&looking, no, 500_000).is_empty());
        let done = turns.poll(&open(), no, 1_000_000);
        assert!(
            matches!(&done[..], [(None, Taken::Given(ask))] if laughs(ask)),
            "{done:?}"
        );
        // A move that came another way may be long: there the mark ends with its words, and no other's.
        let mut turns = Turns::new();
        assert_eq!(turns.request(&laugh, &looking, no, 10), Taken::Follows);
        turns.speech_said("l-6", true);
        assert_eq!(turns.waiting(), 1);
        turns.speech_said("l-7", true);
        let told = turns.passed_over();
        assert!(matches!(&told[..], [(laugh, "speech_over")] if laugh.id == "m1"));
        assert!(turns.poll(&open(), no, 1_000_000).is_empty());
        // The turn is done.
        let mut turns = turned();
        let next = turns.outcome("t1-0", &Went::Did, &open(), 1_000_000);
        assert!(next.as_ref().is_some_and(laughs), "{next:?}");
        // The words are at the next mark before the turn is done.
        let mut turns = turned();
        let second = marked("m2", "look_up");
        assert_eq!(turns.request(&second, &open(), no, 20), Taken::Follows);
        let told = turns.passed_over();
        assert!(matches!(&told[..], [(laugh, "withdrawn")] if laugh.id == "m1"));
        let next = turns.outcome("t1-0", &Went::Did, &open(), 1_000_000);
        assert!(next.is_some_and(|next| next.id() == "m2"));
        // Or its 2 s are over, from when the body began it, with no word of how it went.
        let mut turns = turned();
        turns.began("t1-0", 0);
        assert!(turns.poll(&open(), no, 1_999_999).is_empty());
        let done = turns.poll(&open(), no, 2_000_000);
        assert!(
            matches!(&done[..], [(None, Taken::Given(ask))] if laughs(ask)),
            "{done:?}"
        );
        let mut turns = turned();
        assert_eq!(turns.stop(20, 20).len(), 1);
        assert_eq!(turns.waiting(), 0);
        // The person cuts the answer: no laugh after it. Another speech's end leaves it.
        let mut turns = turned();
        turns.speech_cut("l-6");
        // Said to its end, it is the first of the words' moves, so it still goes.
        turns.speech_said("l-7", false);
        assert_eq!(turns.waiting(), 1);
        turns.speech_cut("l-7");
        assert_eq!(turns.waiting(), 0);
        let told = turns.passed_over();
        assert!(matches!(&told[..], [(laugh, "speech_over")] if laugh.id == "m1"));
        assert_eq!(turns.outcome("t1-0", &Went::Did, &open(), 30), None);
    }

    /// "Party lights, please!": "[happy_wiggle] Ooh, party lights! [light_show] Here they come!". The
    /// wiggle plays 9 s, the words are over in 5, and the light show still comes after it (Finn, 2 Jan,
    /// #13315: it was dropped `speech_over`). Cut by the person, it goes no further. Two of the body's
    /// moves stand for the two acts here.
    #[test]
    fn the_last_mark_of_words_said_to_their_end_still_goes() {
        let no = &unjudged;
        let marked = |id: &str, what: &str| {
            let mut request = req(id, "l-7", "talk", "body", what);
            request.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
                of: "l-7".into(),
                mark: id.into(),
            }));
            request
        };
        for cut in [false, true] {
            let mut turns = Turns::new();
            let wiggle = turns.request(&marked("m1", "look_up"), &open(), no, 0);
            assert!(matches!(wiggle, Taken::Given(_)), "{wiggle:?}");
            let show = marked("m2", "aim_wall");
            assert_eq!(turns.request(&show, &open(), no, 2_000_000), Taken::Follows);
            match cut {
                false => turns.speech_said("l-7", false),
                true => turns.speech_cut("l-7"),
            }
            let next = turns.outcome("m1", &Went::Did, &open(), 9_000_000);
            match cut {
                false => {
                    assert!(turns.passed_over().is_empty());
                    assert!(next.is_some_and(|next| next.id() == "m2"));
                }
                true => {
                    let told = turns.passed_over();
                    assert!(matches!(&told[..], [(m2, "speech_over")] if m2.id == "m2"));
                    assert!(next.is_none());
                }
            }
        }
    }

    /// The same id again renews its turn and claim: a light is asked again
    /// under that id; a look keeps the head past its first claim. Once its
    /// turn is over, the same id is taken once.
    #[test]
    fn the_same_id_again_renews_its_turn() {
        let no = &unjudged;
        let mut turns = Turns::new();
        let glow = req("e1", "feel", "expression", "light", "warm");
        assert!(matches!(
            turns.request(&glow, &open(), no, 0),
            Taken::Given(_)
        ));
        assert!(matches!(
            turns.request(&glow, &open(), no, 500_000),
            Taken::Renewed(Some(Ask::Light { ref id, .. })) if id == "e1"
        ));
        let look = called(req("a1", "f1", "attention", "body", "look"));
        assert!(matches!(
            turns.request(&look, &open(), no, 0),
            Taken::Given(_)
        ));
        assert_eq!(
            turns.request(&look, &open(), no, HOLDS_US - 1),
            Taken::Renewed(None)
        );
        let brain = req("s1-0", "s1", "thought", "body", "look_up");
        assert_eq!(
            turns.request(&brain, &open(), no, HOLDS_US + 1),
            Taken::Waits,
            "the renewed look still holds the head"
        );
        turns.outcome("a1", &Went::Did, &open(), HOLDS_US + 2);
        assert_eq!(
            turns.request(&look, &open(), no, HOLDS_US + 3),
            Taken::Passed("seen")
        );
        // A light's own length and movement, as light/request takes them.
        let mut notice: ActRequest = serde_json::from_value(json!({"id": "n1", "at_us": 1,
            "cause": "arrive", "from": "expression", "action": {"kind": "light", "what": "warm",
            "args": {"lasts_ms": 1500, "fade_ms": 800, "pattern": {"kind": "breathe"}}}}))
        .unwrap();
        assert!(matches!(
            given(&Turns::new().request(&notice, &open(), no, 0)),
            Ask::Light {
                lasts_us: 1_500_000,
                fade_ms: Some(800),
                pattern: Some(_),
                ..
            }
        ));
        notice.action.args.insert("lasts_ms".into(), json!(60_000));
        notice.id = "n2".into();
        assert!(matches!(
            given(&Turns::new().request(&notice, &open(), no, 0)),
            Ask::Light {
                lasts_us: HOLDS_US,
                ..
            }
        ));
    }

    /// A person's stop ends every turn and what waits: a step's later moves
    /// and a talk still waiting for its verdict go no further, so nothing
    /// asked before "stop" is said or played after it. What is asked after
    /// it goes as ever (the gate's own hold just after a stop is its own).
    #[test]
    fn a_stop_ends_every_turn_and_what_waits() {
        let mut turns = Turns::new();
        let (gate, no) = (open(), &unjudged);
        let at = |id: &str, cause: &str, kind: &str, what: &str, at_us: u64| {
            let mut request = req(id, cause, "thought", kind, what);
            request.at_us = at_us;
            request
        };
        let nod = at("s1-0", "s1", "body", "look_up", 10);
        assert!(matches!(
            turns.request(&nod, &gate, no, 10),
            Taken::Given(_)
        ));
        let lean = at("s1-1", "s1", "body", "look_right", 10);
        assert_eq!(turns.request(&lean, &gate, no, 10), Taken::Follows);
        let mut answer = at("s1-2", "s1", "talk", "tell him the time", 10);
        answer.action.answers = Some("line-9".into());
        assert_eq!(turns.request(&answer, &gate, no, 10), Taken::Waits);
        let dropped = turns.stop(100, 100);
        assert_eq!(
            dropped.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["s1-1", "s1-2"]
        );
        assert_eq!(turns.waiting(), 0);
        // Nothing left waits for the verdict, and the head is free.
        assert!(turns.poll(&gate, &|_| Some(true), 200).is_empty());
        let late = at("s0-0", "s0", "body", "glance", 90);
        assert_eq!(turns.request(&late, &gate, no, 200), Taken::Passed("held"));
        let mut app = at("a1", "a", "body", "look_up", 90);
        app.from = ActFrom::App;
        assert_eq!(turns.request(&app, &gate, no, 200), Taken::Passed("held"));
        let after = at("s2-0", "s2", "body", "look_up", 150);
        assert!(matches!(
            turns.request(&after, &gate, no, 200),
            Taken::Given(_)
        ));
        // The nod the stop cut, asked again: its part tells its end, so it isn't passed over anew.
        assert_eq!(turns.request(&nod, &gate, no, 210), Taken::Passed("seen"));
        // An older stop read late moves nothing back.
        turns.stop(50, 50);
        let between = at("s3-0", "s3", "light", "warm", 80);
        assert_eq!(
            turns.request(&between, &gate, no, 300),
            Taken::Passed("held")
        );
    }

    /// A talk answering a line waits for `pai-call`'s verdict: it goes once
    /// the line is called for the lamp, and is passed over if it isn't, or if
    /// no verdict comes within `VERDICT_WITHIN_US`.
    #[test]
    fn a_talk_answering_a_line_waits_for_its_verdict() {
        let answering = |id: &str, line: &str| {
            let mut talk = req(id, id, "thought", "talk", "answer him");
            talk.action.answers = Some(line.into());
            talk
        };
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&answering("t1", "line-7"), &open(), &judged, 0),
            Taken::Given(_)
        ));
        assert_eq!(
            turns.request(&answering("t2", "line-8"), &open(), &judged, 0),
            Taken::Passed("not_for_lamp")
        );
        // The verdict comes just after the request.
        let mut turns = Turns::new();
        assert_eq!(
            turns.request(&answering("t3", "line-7"), &open(), &unjudged, 0),
            Taken::Waits
        );
        assert!(turns.poll(&open(), &unjudged, 1).is_empty());
        let done = turns.poll(&open(), &judged, 24_000);
        assert!(
            matches!(&done[..], [(Some(request), Taken::Given(Ask::Talk { .. }))] if request.id == "t3")
        );
        // Never judged: passed over once the wait runs out.
        let mut turns = Turns::new();
        turns.request(&answering("t4", "line-9"), &open(), &unjudged, 0);
        assert!(
            turns
                .poll(&open(), &unjudged, VERDICT_WITHIN_US - 1)
                .is_empty()
        );
        let done = turns.poll(&open(), &unjudged, VERDICT_WITHIN_US);
        assert!(matches!(
            &done[..],
            [(Some(_), Taken::Passed("not_for_lamp"))]
        ));
        // Called, but the gate shut meanwhile: held.
        let mut turns = Turns::new();
        turns.request(&answering("t5", "line-7"), &open(), &unjudged, 0);
        let done = turns.poll(&Gate::default(), &judged, 1);
        assert!(matches!(&done[..], [(Some(_), Taken::Passed("held"))]));
    }

    /// Safety and privacy hold the lamp's own acts; a request said again
    /// after its turn is taken once.
    #[test]
    fn safety_and_privacy_hold_and_nothing_else() {
        let no = &unjudged;
        let nod = |id: &str, from: &str| req(id, id, from, "body", "look_up");
        let talk = |id: &str| req(id, id, "thought", "talk", "say hi");
        assert_eq!(
            Turns::new().request(&nod("1", "thought"), &Gate::default(), no, 0),
            Taken::Passed("held")
        );
        let asleep = Gate {
            hold: Some(GateHold {
                scopes: vec!["own".into()],
                why: Some("asleep".into()),
                word_us: None,
                told_to_wait: None,
            }),
            ..open()
        };
        assert_eq!(
            Turns::new().request(&nod("3", "attention"), &asleep, no, 0),
            Taken::Passed("held")
        );
        let shut = Gate {
            may_say: Some(GateMaySay::of(MaySay::Nothing)),
            ..open()
        };
        assert_eq!(
            Turns::new().request(&talk("4"), &shut, no, 0),
            Taken::Passed("shut")
        );
        assert!(matches!(
            Turns::new().request(&nod("5", "thought"), &shut, no, 0),
            Taken::Given(_)
        ));
        let muted = Gate {
            world_holds: vec!["speak".into()],
            ..open()
        };
        assert_eq!(
            Turns::new().request(&talk("6"), &muted, no, 0),
            Taken::Passed("world_holds")
        );
        let mut turns = Turns::new();
        assert!(matches!(
            turns.request(&nod("8", "thought"), &open(), no, 0),
            Taken::Given(_)
        ));
        turns.outcome("8", &Went::Did, &open(), 1);
        assert_eq!(
            turns.request(&nod("8", "thought"), &open(), no, 2),
            Taken::Passed("seen")
        );
    }

    /// The stream's words: the body's at the head of `what`, with `look` only
    /// toward; a glance goes one way then the other; the light's
    /// words go from the light last asked.
    #[test]
    fn the_streams_words_become_the_parts_names() {
        for (what, name) in [
            ("look_up", Some("look_up")),
            ("glance at the door", Some("glance")),
            ("Look at him.", Some("look")),
            ("look away", None),
            ("look out of the window", None),
            ("look down", Some("look_down")),
            ("Look right.", Some("look_right")),
            // Acts of the library's, and no words of the body's.
            ("nod", None),
            ("lean in", None),
            ("perk_up", None),
            ("turn away from the window", Some("turn away")),
            ("aim_left", Some("aim_left")),
            ("nodding slowly", None),
            ("wave", None),
        ] {
            assert_eq!(body_word(what).as_deref(), name, "{what}");
        }
        let no = &unjudged;
        let mut turns = Turns::new();
        let mut moved = |n: u64, what: &str| match turns.request(
            &req(&format!("g{n}"), &format!("g{n}"), "thought", "body", what),
            &open(),
            no,
            n * MOVE_HOLDS_US,
        ) {
            Taken::Given(Ask::Move { name, level, .. }) => (name, level),
            other => panic!("{other:?}"),
        };
        let first = moved(0, "glance");
        let second = moved(1, "glance");
        let third = moved(2, "turn away");
        // A glance is the small look, level 1; a look by its side the real one.
        let side = moved(3, "look left");
        assert_eq!(
            [first, second, third, side],
            [
                ("look_left", Some(1)),
                ("look_right", Some(1)),
                ("look_down", None),
                ("look_left", None),
            ]
            .map(|(name, level)| (name.to_owned(), level))
        );
        let mut turns = Turns::new();
        let mut light = |n: u64, word: &str| match turns.request(
            &req(&format!("l{n}"), "l", "thought", "light", word),
            &open(),
            no,
            n,
        ) {
            Taken::Given(Ask::Light { light, back, .. }) => Some((light["level"].clone(), back)),
            Taken::Passed(_) => None,
            other => panic!("{other:?}"),
        };
        assert_eq!(light(0, "warm"), Some((json!(3), false)));
        assert_eq!(light(1, "lift"), Some((json!(4), false)));
        assert_eq!(light(2, "dim"), Some((json!(2), false)));
        assert_eq!(light(3, "settle"), Some((json!(2), true)));
        assert_eq!(light(4, "sparkle"), None);
    }

    /// A `dim` is dimmer than the light there now, never brighter: from the person's own light once none of ours holds.
    /// The lamp said it would dim, and at rest it asked for level 2 over the resting 1 (the PM's 04:46 on #12464).
    #[test]
    fn a_dim_goes_down_from_the_light_there_now() {
        let own = |on: bool, level: u8| pai_msgs::Light::new(on, "warm", level).unwrap();
        let ask = |turns: &mut Turns, id: &str, word: &str, now_us: u64| {
            let request = req(id, "l", "talk", "light", word);
            match turns.request(&request, &open(), &unjudged, now_us) {
                Taken::Given(Ask::Light { light, .. })
                | Taken::Renewed(Some(Ask::Light { light, .. })) => {
                    (light["on"] == true, light["level"].as_u64().unwrap())
                }
                other => panic!("{other:?}"),
            }
        };
        for (level, dimmed) in [(5, 3), (4, 2), (3, 1), (2, 1), (1, 1)] {
            let mut turns = Turns::new();
            turns.person_light(own(true, level));
            assert_eq!(ask(&mut turns, "a1", "dim", 0), (true, dimmed), "{level}");
            // Asked again under its id, it goes no lower.
            assert_eq!(ask(&mut turns, "a1", "dim", 1), (true, dimmed), "{level}");
            // Once it has lapsed, the person's own light is there again.
            let later = ask(&mut turns, "a2", "dim", HOLDS_US + 2);
            assert_eq!(later, (true, dimmed), "{level}");
        }
        let mut turns = Turns::new();
        turns.person_light(own(true, 5));
        assert_eq!(ask(&mut turns, "a1", "warm", 0), (true, 5));
        turns.person_light(own(true, 1));
        assert_eq!(ask(&mut turns, "a2", "warm", 1), (true, 3));
        // A light that is off, by the person or by the lamp itself, stays off, and nothing is asked over it.
        let dim = req("a2", "l", "talk", "light", "dim");
        let mut turns = Turns::new();
        turns.person_light(own(false, 4));
        let taken = turns.request(&dim, &open(), &unjudged, 0);
        assert_eq!(taken, Taken::Passed("empty"));
        let mut turns = Turns::new();
        turns.person_light(own(true, 4));
        assert!(!ask(&mut turns, "a1", "off", 0).0);
        let taken = turns.request(&dim, &open(), &unjudged, 1);
        assert_eq!(taken, Taken::Passed("empty"));
    }

    /// A move's glow drawn in the lamp's resting warm takes the colour the person asked for, and keeps how bright
    /// each picture is: green asked, then an acknowledge, stays green (Finn 1 Jan, #13320). With no colour of
    /// theirs, theirs off or warm, or a glow drawn in another colour, it is as drawn.
    #[test]
    fn a_moves_warm_glow_takes_the_persons_colour() {
        let drawn = DrawnLight {
            step_ms: 100,
            frames: vec![vec![[255, 140, 0]], vec![[128, 70, 0]], vec![[0, 0, 0]]],
        };
        let glow = |what: &str, drawn: Option<&DrawnLight>| {
            let mut request = req("g1", "m1", "talk", "light", what);
            request.drawn = drawn.map(|drawn| Drawn::Light(drawn.clone()));
            request
        };
        let asked = |turns: &mut Turns, request: &ActRequest| match turns.request(
            request,
            &open(),
            &unjudged,
            0,
        ) {
            Taken::Given(Ask::Light { light, drawn, .. }) => (light["colour"].clone(), drawn),
            other => panic!("{other:?}"),
        };
        let green = pai_msgs::Light::new(true, "green", 3).unwrap();
        let mut turns = Turns::new();
        turns.person_light(green.clone());
        let (colour, shown) = asked(&mut turns, &glow("warm", Some(&drawn)));
        assert_eq!(colour, json!("green"));
        let frames = shown.unwrap().frames;
        assert_eq!(
            frames,
            vec![vec![[0, 255, 31]], vec![[0, 128, 15]], vec![[0, 0, 0]]]
        );
        // As drawn: nobody's colour, theirs off, theirs warm, a glow drawn in red.
        for (own, what) in [
            (None, "warm"),
            (
                Some(pai_msgs::Light::new(false, "green", 3).unwrap()),
                "warm",
            ),
            (Some(pai_msgs::Light::new(true, "warm", 3).unwrap()), "warm"),
            (Some(green.clone()), "red"),
        ] {
            let mut turns = Turns::new();
            if let Some(own) = own.clone() {
                turns.person_light(own);
            }
            let (colour, shown) = asked(&mut turns, &glow(what, Some(&drawn)));
            assert_eq!(colour, json!(what), "{own:?} {what}");
            assert_eq!(shown.as_ref(), Some(&drawn), "{own:?} {what}");
        }
        // A warm asked by name, with no drawing (the mind's "warmer"), is warm over their green as before.
        let mut turns = Turns::new();
        turns.person_light(green.clone());
        assert_eq!(
            asked(&mut turns, &glow("warm", None)),
            (json!("warm"), None)
        );
        // Only its warm pixels take their colour: a blue one beside it stays blue (RL c8272539127).
        let mixed = DrawnLight {
            step_ms: 100,
            frames: vec![
                vec![[255, 140, 0], [0, 56, 255]],
                vec![[128, 70, 0], [0, 28, 128]],
            ],
        };
        let mut turns = Turns::new();
        turns.person_light(green.clone());
        let (colour, shown) = asked(&mut turns, &glow("warm", Some(&mixed)));
        assert_eq!(colour, json!("green"));
        let want = vec![
            vec![[0, 255, 31], [0, 56, 255]],
            vec![[0, 128, 15], [0, 28, 128]],
        ];
        assert_eq!(shown.unwrap().frames, want);
        // A light show or a dance that names no colour draws no warm: its fireworks stay, and so does its name.
        let show = DrawnLight {
            step_ms: 100,
            frames: vec![
                vec![[255, 204, 0], [0, 56, 255]],
                vec![[255, 0, 180], [0, 230, 255]],
            ],
        };
        let mut turns = Turns::new();
        turns.person_light(green.clone());
        let (colour, shown) = asked(&mut turns, &glow("warm", Some(&show)));
        assert_eq!((colour, shown), (json!("warm"), Some(show)));
        // The light there now is one the mind asked while it holds, before theirs: the move's warm takes its blue.
        let mut turns = Turns::new();
        turns.person_light(green);
        let blue = req("b1", "l", "talk", "light", "blue");
        let taken = turns.request(&blue, &open(), &unjudged, 0);
        assert!(
            matches!(taken, Taken::Given(Ask::Light { .. })),
            "{taken:?}"
        );
        let (colour, shown) = asked(&mut turns, &glow("warm", Some(&drawn)));
        assert_eq!(colour, json!("blue"));
        assert_eq!(shown.unwrap().frames[0], vec![[0, 56, 255]]);
    }

    /// A move's own colour is its own alone: cut short or over, it's not the light the next move's warm glow takes, nor
    /// what a `dim` goes down from. Both go from the person's.
    #[test]
    fn a_moves_own_colour_is_not_kept_for_what_comes_next() {
        let glow = |id: &str, by: &str, what: &str, pixel: [u8; 3]| {
            let mut request = req(id, by, "talk", "light", what);
            request.drawn = Some(Drawn::Light(DrawnLight {
                step_ms: 100,
                frames: vec![vec![pixel]; 20],
            }));
            request
        };
        // A delight's yellow, and a show named warm that draws none.
        for first in ["yellow", "warm"] {
            let mut turns = Turns::new();
            turns.person_light(pai_msgs::Light::new(true, "green", 4).unwrap());
            let mut asked = |request: &ActRequest, at_us| match turns.request(
                request,
                &open(),
                &unjudged,
                at_us,
            ) {
                Taken::Given(Ask::Light { light, .. }) => light,
                other => panic!("{other:?}"),
            };
            asked(&glow("d1", "m1", first, [255, 204, 0]), 0);
            let next = asked(&glow("a1", "m2", "warm", [255, 140, 0]), 500_000);
            assert_eq!(next["colour"], json!("green"), "after {first}");
            let dimmed = asked(&req("l1", "m3", "talk", "light", "dim"), 1_000_000);
            assert_eq!(dimmed["colour"], json!("green"), "after {first}");
            assert_eq!(dimmed["level"], json!(4 - DIM_BY), "after {first}");
        }
    }

    /// A light the person sets after one the mind asked is the light there now, while the mind's still holds: a thought
    /// act's warm glow and a `dim` go from their blue, not from the yellow the lamp's words asked before (Finn 1 Jan,
    /// #13320). The same light said again changes nothing.
    #[test]
    fn the_persons_newer_light_wins_over_one_the_mind_asked_before() {
        let glow = |id: &str| {
            let mut request = req(id, "m1", "thought", "light", "warm");
            request.drawn = Some(Drawn::Light(DrawnLight {
                step_ms: 100,
                frames: vec![vec![[255, 140, 0]]; 20],
            }));
            request
        };
        let asked = |turns: &mut Turns, request: &ActRequest, at_us| match turns.request(
            request,
            &open(),
            &unjudged,
            at_us,
        ) {
            Taken::Given(Ask::Light { light, .. }) => light,
            other => panic!("{other:?}"),
        };
        let mut turns = Turns::new();
        turns.person_light(pai_msgs::Light::new(true, "yellow", 5).unwrap());
        asked(&mut turns, &req("y1", "l", "talk", "light", "yellow"), 0);
        // Said again, the same light leaves the mind's in place.
        turns.person_light(pai_msgs::Light::new(true, "yellow", 5).unwrap());
        assert_eq!(asked(&mut turns, &glow("g0"), 1)["colour"], json!("yellow"));
        turns.person_light(pai_msgs::Light::new(true, "blue", 5).unwrap());
        assert_eq!(asked(&mut turns, &glow("g1"), 2)["colour"], json!("blue"));
        let dimmed = asked(&mut turns, &req("d1", "m2", "thought", "light", "dim"), 3);
        assert_eq!(dimmed["colour"], json!("blue"));
    }

    /// The mood's light is no light of the mind's to go down or up from.
    #[test]
    fn a_dim_never_goes_down_from_the_moods_light() {
        let no = &unjudged;
        let mut turns = Turns::new();
        turns.person_light(pai_msgs::Light::new(true, "blue", 5).unwrap());
        let mut glow = req("feeling-1", "feeling", "expression", "light", "yellow");
        glow.action.args.insert("level".into(), json!(2));
        assert!(matches!(
            turns.request(&glow, &open(), no, 0),
            Taken::Given(Ask::Light {
                from: ActFrom::Expression,
                ..
            })
        ));
        // From the person's blue at 5, not from the feeling's yellow at 2.
        let taken = turns.request(
            &req("s1-1", "s1", "thought", "light", "dim"),
            &open(),
            no,
            1,
        );
        let Taken::Given(Ask::Light { light, .. }) = taken else {
            panic!("{taken:?}");
        };
        assert_eq!(light["colour"], "blue");
        assert_eq!(light["level"], 5 - DIM_BY);
        // Nor does a feeling renewed meanwhile change what the next goes from.
        assert!(matches!(
            turns.request(&glow, &open(), no, 2),
            Taken::Renewed(Some(_))
        ));
        let taken = turns.request(
            &req("s2-1", "s2", "thought", "light", "lift"),
            &open(),
            no,
            3,
        );
        let Taken::Given(Ask::Light { light, .. }) = taken else {
            panic!("{taken:?}");
        };
        assert_eq!(
            (&light["colour"], &light["level"]),
            (&json!("blue"), &json!(5 - DIM_BY + 1))
        );
    }

    /// What the talk is told of a skill its agent does (`pai-mind`'s `SKILL_HAS`): beside it a mark of
    /// the lamp's words is lost, dropped while a move of the skill plays and cut by its next one in
    /// a gap, and a light of theirs has the higher claim.
    #[test]
    fn a_mark_beside_a_skill_somebody_asked_for_is_lost_and_its_light_hides_the_skills() {
        let mut turns = Turns::new();
        turns.works_are(works(
            'a',
            json!([{"id": 7, "status": "started", "line_us": 0, "cause": "line-7"}]),
        ));
        let step = |id: &str, kind: &str, what: &str| {
            let mut act = req(id, id, "agent", kind, what);
            act.task = Some(7);
            act
        };
        let marked = |id: &str, kind: &str, what: &str| {
            let mut act = req(id, "line-7", "talk", kind, what);
            act.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
                of: "line-7".into(),
                mark: id.into(),
            }));
            act
        };
        let ask = |turns: &mut Turns, act: &ActRequest, now_us: u64| {
            turns.request(act, &open(), &judged, now_us)
        };
        let first = ask(&mut turns, &step("s1", "body", "look_up"), 10);
        assert!(matches!(first, Taken::Given(Ask::Move { .. })), "{first:?}");
        let beside = ask(&mut turns, &marked("m1", "body", "look_up"), 20);
        assert_eq!(beside, Taken::Passed("busy"));
        turns.outcome("s1", &Went::Did, &open(), 30);
        let gap = ask(&mut turns, &marked("m2", "body", "look_up"), 40);
        assert!(matches!(gap, Taken::Given(Ask::Move { .. })), "{gap:?}");
        let next = ask(&mut turns, &step("s2", "body", "look_up"), 50);
        assert!(matches!(next, Taken::Given(Ask::Move { .. })), "{next:?}");
        assert!(turns.has_head("s2"));
        let its = claim_of(&step("s3", "light", "warm"));
        assert!(claim_of(&marked("m3", "light", "warm")) > its);
    }

    /// The ring keeps one light for each name: what the lamp marks in its words is under one of its own, so no idea of the
    /// thinking's takes its place. A skill's keeps the skill's.
    #[test]
    fn a_light_marked_in_the_words_has_a_name_of_its_own() {
        let mut marked = req("a1", "l-7", "talk", "light", "warm");
        marked.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
            of: "l-7".into(),
            mark: "m1".into(),
        }));
        let own = req("s1-0", "s1", "thought", "light", "blue");
        let mut skills = req("t1", "t1", "skill", "light", "blue");
        (skills.action.args).insert("source".into(), json!("skill:tea"));
        for (request, name) in [
            (marked, Some(pai_msgs::LightRequest::SAID)),
            (own, None),
            (skills, Some("skill:tea")),
        ] {
            let taken = Turns::new().request(&request, &open(), &unjudged, 0);
            let Taken::Given(Ask::Light { source, .. }) = taken else {
                panic!("{taken:?}");
            };
            assert_eq!(source.as_deref(), name, "{}", request.id);
        }
    }

    /// A light marked in the lamp's words is still there when they end: the speaking face covers it until then.
    #[test]
    fn a_light_marked_in_the_words_outlasts_them() {
        const { assert!(SAID_LIGHT_US > HOLDS_US && SAID_LIGHT_US < pai_msgs::Claim::MOST_US) };
        let mut marked = req("a1", "l-7", "talk", "light", "dim");
        assert_eq!(lasts_us(&marked), HOLDS_US);
        marked.when = Some(pai_msgs::ActWhen::Phrase(pai_msgs::ActPhrase {
            of: "l-7".into(),
            mark: "m1".into(),
        }));
        assert_eq!(lasts_us(&marked), SAID_LIGHT_US);
        assert!(matches!(
            Turns::new().request(&marked, &open(), &unjudged, 0),
            Taken::Given(Ask::Light {
                lasts_us: SAID_LIGHT_US,
                ..
            })
        ));
    }

    /// Whoever had the lamp stand or fold is kept until the lamp is seen the other way: a person's
    /// own words reach the body past `pai-act`, and an arm that settles is no new reason (the scene
    /// `seam-stand-fold`, 24 Dec).
    #[test]
    fn who_had_it_stand_is_known_until_it_is_the_other_way() {
        let end = |ask: &str, what: &str, went: &str| -> RobotOutcome {
            let why = (went == "failed").then_some("paused");
            serde_json::from_value(
                serde_json::json!({"ask": ask, "cause": "line-3", "who": "body",
                "what": what, "outcome": went, "why": why, "at_us": 9, "took_ms": 1}),
            )
            .unwrap()
        };
        let mut turns = Turns::default();
        turns.stood(&end("d-1-a1", "move.nod", "did"), 9);
        turns.stood(&end("d-1-a1", "move.stand", "failed"), 9);
        assert_eq!(turns.now().posture, None);
        turns.stood(&end("d-1-a1", "move.stand", "did"), 10);
        let now = turns.now();
        assert_eq!(now.check(), Ok(()));
        let last = now.posture.unwrap();
        assert_eq!((last.from, last.since_us), (ActFrom::Talk, 10));
        assert_eq!(last.asked_by.as_deref(), Some("line-3"));
        // It settles, and a word from before the stand comes late.
        for (stand, since) in [
            (Stand::Folding, 12),
            (Stand::Standing, 13),
            (Stand::Folded, 5),
        ] {
            turns.stands(stand, since);
            assert!(turns.now().posture.is_some(), "{stand:?}");
        }
        turns.stands(Stand::Folded, 20);
        assert_eq!(turns.now().posture, None);
        turns.stood(&end("d-2-a1", "move.fold", "did"), 30);
        turns.stands(Stand::Folded, 29);
        assert!(turns.now().posture.is_some());
        turns.stands(Stand::Standing, 40);
        assert_eq!(turns.now().posture, None);
    }
}
