//! The mind acting on purpose (`docs/brain-v3-contract.md`, "Services" and "An ask, a claim, an
//! outcome"): a small list of functions the model may call. Each act is asked of the action layer
//! (`pai-act`, by `act/ask`), which has its actor do it; what is kept or forgotten, of memory.
//!
//! - `move`: a named move of the body.
//! - the skills installed now (`pai-skills`' `tools.json`, [`skill_functions`]): each one's own
//!   function, asked as `run_skill`, by the skill's name. With no
//!   list to be read, `run_skill` itself is offered.
//! - `remember`: something the person asked the lamp to keep, `memory/remember` to `pai-memory`.
//! - `forget`: one thing the person asked the lamp to forget, `memory/forget` to `pai-memory`.
//! - `forget_everything`: all of it, once they said yes ([`crate::forget_me`]).
//! - `from_now_on`, `not_any_more`: what a person asks of the lamp from then on, and one of it taken
//!   back (`pai_msgs::memory_asked`, contract 0.263), to `pai-memory`.
//! - `set_pose`: the person's stand (stand up tall, back to normal, lower, sit), the Pose skill's
//!   function (contract 0.15): its `args` are the function's.
//! - the settings: each function the lamp's parts offer (`tools.json`'s shape: volume, light).
//! - timers and reminders: a change is an act like any other, done by `pai-schedule`; the list is
//!   asked of `schedule/call` itself, in the same turn, and is no act.
//!
//! Every act carries its id and the line that asked for it, so `pai-act` asks it as the person's.
//! An actor that refuses, or is not there, is told to the model as a short code, and the model
//! words what happened. The decision lists every act asked, by actor, verb and a closed setting;
//! never words (a thing remembered is no actor's act, and is not listed).
use crate::Act;
use crate::model::Call;
use crate::remembered::CORRECT;
use pai_bus::Bus;
use pai_bus::service::Client;
#[cfg(any(target_os = "linux", test))]
use pai_bus::service::Writer;
use pai_msgs::memory_asked::{CHANGED_SINCE, Keep, TakeBack, holds_of};
use pai_msgs::memory_note::MOST_CHARS;
use pai_msgs::{
    ActAskReply, ActFrom, ActLibrary, ActRequest, ActionKind, Actor, Claim, Priority, Ring,
    RobotOutcome, StepAction, TaskWords,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The name the mind's words go to the voice under (`voice/say`'s `skill`).
pub const SAY_SKILL: &str = "mind";
/// How long the voice may keep the mind's words before they mean nothing.
pub const SAY_EXPIRES_MS: u64 = 10_000;
/// The mind's words begin within this or not at all (`voice/say`'s `start_before_us`).
pub const SAY_START_WITHIN_US: u64 = 3_000_000;
/// An answer to a person's line waits longer for a pause in the room's talk: with 3 s, every
/// answer asked while people talked on ran out unsaid (the main test lamp, 23 Dec, 16:36). Still
/// within its claim ([`CLAIM_US`]).
pub const ANSWER_START_WITHIN_US: u64 = 8_000_000;
/// The rest of what the lamp says of its own, asked while its first words still play: with 3 s it ran out whenever they
/// lasted longer (24 Dec, #12464).
pub const REST_START_WITHIN_US: u64 = ANSWER_START_WITHIN_US;
/// Whom the mind's words are for (`voice/say`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaidFor<'a> {
    /// The person's line they answer, by its id.
    Line(&'a str),
    /// What a person asked to be told of, now due: asked at a person's rank (contract 0.177), as a
    /// talk whose end tells how much of it was heard (0.209). `rings`: they set it to sound at its
    /// time, so it does on a lamp they sent to sleep too (0.367). Ended work doesn't. `ring`: what sounds
    /// before the words. `asks`: they are a question, which stays whole.
    Due {
        rings: bool,
        ring: Option<Ring>,
        asks: bool,
    },
    /// The same in plain words, whose beginning the voice has as sound: one line, said with no link.
    Ring(Option<Ring>),
    /// The person is on the phone. One scheduled sound, without speech.
    SoundOnly,
    /// Nobody asked: the lamp's own words.
    Own,
    /// The same, and they may be said beside the talk of others: a hello to whoever has just come ([`crate::guest`]).
    Hello,
    /// Nobody asked, and it is a warning, as somebody may be hurt: unlike a remark it isn't over when somebody talks into it.
    Danger,
}

impl<'a> SaidFor<'a> {
    /// The answer to `line`, or the lamp's own words.
    pub fn answering(line: Option<&'a str>) -> Self {
        line.map_or(Self::Own, Self::Line)
    }
    /// The person's line they answer, if any.
    pub fn line(self) -> Option<&'a str> {
        match self {
            Self::Line(line) => Some(line),
            Self::Due { .. }
            | Self::Ring(_)
            | Self::SoundOnly
            | Self::Own
            | Self::Hello
            | Self::Danger => None,
        }
    }
    /// What sounds before them.
    pub fn ring(self) -> Option<Ring> {
        match self {
            Self::Due { ring, .. } | Self::Ring(ring) => ring,
            Self::SoundOnly => Some(Ring::Timer),
            Self::Line(_) | Self::Own | Self::Hello | Self::Danger => None,
        }
    }
}

/// How long the words asked as `call_id` have to begin: the first are `-s1`, the rest `-s2`
/// (`Mind::say`). What a person waits for has an answer's time to find a pause.
pub(crate) fn start_within_us(call_id: &str, to: SaidFor) -> u64 {
    if !matches!(to, SaidFor::Own | SaidFor::Hello | SaidFor::Danger) {
        ANSWER_START_WITHIN_US
    } else if call_id.ends_with("-s1") {
        SAY_START_WITHIN_US
    } else {
        REST_START_WITHIN_US
    }
}

/// How long an actor has to take or refuse an ask.
pub const ASK_LIMIT: Duration = Duration::from_millis(1_500);
/// How long a face to learn has: the eyes look for up to 4 s, and `pai-act` waits 4.5 s for them.
pub const FACE_LIMIT: Duration = Duration::from_millis(5_000);
/// How long a claim holds: the act starts within it, or not at all.
pub const CLAIM_US: u64 = 10_000_000;
/// Forgets one thing the lamp was told: `memory/forget`'s `forget_about` to `pai-memory`
/// (contract 0.105).
pub const FORGET: &str = "forget";
/// Keeps what a person asks of the lamp from then on (`pai_msgs::memory_asked`): it is told before
/// every line, and to the stream before every step, until they take it back.
pub const FROM_NOW_ON: &str = "from_now_on";
/// When one of those ends, where they said for how long: a day and time by the lamp's clock.
const UNTIL: &str = "until";
/// Whether one of those is something of theirs that stays between the two of them.
pub(crate) const BETWEEN_US: &str = "between_us";
/// Whether one of those is that the body isn't to start at a sudden noise, which it does before anybody could think of a wish.
pub(crate) const NO_START: &str = "no_start_at_noises";
/// Of a [`CORRECT`]: the number of the wish that changes, on its own list. Memory's kept things have
/// numbers of theirs, so one name for both said nothing of which was meant.
pub(crate) const CHANGES_WISH: &str = "asked_number";
/// When the wish that a [`CORRECT`] changes ends: the mind writes it, null for one with no end.
pub(crate) const OLD_ENDS: &str = "old_ends_unix_ms";
/// Keeps one thing to say once something happens ("when I'm back"): a wish to be done once, then.
pub(crate) const REMIND_WHEN: &str = "remind_when";
/// Whether they want it every time that happens.
const EACH_TIME: &str = "each_time";
/// What has to happen first, in their words.
pub(crate) const WHEN: &str = "when";
/// Whether the one a wish takes the place of waits for something, in the call as the mind hands it on.
pub(crate) const OLD_WAITS: &str = "old_waits";
/// The function for one reminder at a time, which `pai-schedule` keeps.
const SET_REMINDER: &str = "set_reminder";
/// Takes one of those back, by its number among those told ([`TAKES`]).
pub const NOT_ANY_MORE: &str = "not_any_more";
/// Beside its number, the ask of memory that number stands for
/// ([`crate::remembered::Remembered::takes_back`]): the mind writes it, null for no such number.
pub(crate) const TAKES: &str = "takes";
/// Why nothing was kept: memory would hold it without its end.
const TOO_LONG: &str = "too_long";
/// Why a [`FORGET`] did nothing: memory had nothing of it.
pub const NOTHING_FOUND: &str = "nothing_found";
/// Beside what a [`FORGET`] came to: what memory still has that comes closest to its words, by
/// meaning. Memory forgets by the words themselves, and "my nut allergy" may be kept as "allergic to
/// nuts": the model alone can say whether that is what they meant.
pub const CLOSEST: &str = "closest";
/// Of what memory answered a [`FORGET`]: the lines it left (their reply went), as their words can't
/// tell whether they are about the thing ("my pottery class is on Monday evenings", answered "... and
/// yoga on Thursday", for [yoga, class]). They are told as [`CLOSEST`] lines, and held as those are
/// ([`forgets_offered`]): one goes only after the person's yes. Alone, they are no forget done: nothing
/// is asked of what of theirs is still on ([`STAYS`]).
pub const UNSURE: &str = "unsure";
/// Beside what a [`FORGET`] came to: what the same person asked for about the very thing, which a forget doesn't end
/// ([`crate::still_on`]).
pub const STAYS: &str = "still_on";
/// What the talk does with [`STAYS`]. It asks for words and has none to repeat: "It is forgotten. What is still_on …" was
/// said to them word for word in 6 of 10, and this one told in its own words 10 of 10 (27 Dec).
pub const IF_IT_STAYS: &str =
    "Say that you have forgotten it, and that this one is still on. Ask whether it should go too.";
/// Why a [`FORGET`] was not done: it would take a [`CLOSEST`] line the same line was told beside a
/// forget that took something, which the person never named ([`forgets_offered`]).
pub const ASK_FIRST: &str = "ask_first";
/// What the talk does with a [`FORGET`] held for [`ASK_FIRST`].
pub const IF_CLOSEST: &str =
    "Ask them whether they meant this one too, in its own words. Forget it only after their yes.";

/// The [`CLOSEST`] line, of those this line was told (`offered`), that a [`FORGET`] would take by
/// memory's own match of its words, when the person's own line (`theirs`) doesn't name it in those
/// words. Closest is what memory still keeps nearest by meaning, a guess at what they meant: "my
/// husband drives a red Fiat" after "forget what I said about my car" (Nova, 29 Dec). It is forgotten
/// at a later line of theirs, once they have answered, never at the one it was told at. What they
/// named themselves ("forget the blue Volvo and the red Fiat") is no guess, and goes.
pub(crate) fn forgets_offered<'a>(
    call: &Call,
    offered: &'a [String],
    theirs: &str,
) -> Option<&'a str> {
    if call.name != FORGET {
        return None;
    }
    let about = pai_msgs::thought_forget::subjects_of(&[forget_words(&call.args["words"])]);
    if about.is_empty() || pai_msgs::thought_forget::about_any(&about, theirs) {
        return None;
    }
    let mut lines = offered.iter();
    let taken = lines.find(|line| pai_msgs::thought_forget::about_any(&about, line))?;
    Some(taken.as_str())
}

/// A [`FORGET`] held for the person's yes ([`forgets_offered`]): the closest line it would take, to ask
/// them about.
pub(crate) fn ask_first(closest: &str) -> Value {
    let mut told = not_taken(ASK_FIRST);
    told[CLOSEST] = json!([closest]);
    told["next"] = IF_CLOSEST.into();
    told
}

/// The most words that name what to forget.
pub const MOST_FORGET_WORDS: usize = 6;
/// What the model is told of a [`FORGET`]'s words. Memory finds a line by its words as written, so
/// "fall" never finds "my son fell off the roof": the model has the told line in front of it (in
/// recall, the note or [`CLOSEST`]), and copies its words from there (#13157, Jade 29 Dec).
pub(crate) const FORGET_WORDS: &str = "one to three single words that name it, each copied as it stands in the line you were told it in (recall, the note or closest), not as they say it now";
/// The most bytes of a setting the decision names.
const MOST_SETTING: usize = 32;

/// Whether every act of a round did what was asked, so nothing in their results is left to word
/// (the Dec 22 build, piece 14): each was taken (`ok`), its outcome says it did (`state: done`,
/// [`crate::outcomes::told`]), and it changed something ([`changed`]). A read (a list, a
/// search) or a task's prepare has no outcome, so it is never done here, and is worded; so is an
/// act refused, failed, cut, dropped, still under way, or one that found it already so.
pub fn all_did(results: &[Value]) -> bool {
    !results.is_empty()
        && results
            .iter()
            .all(|result| result["ok"] == true && result["state"] == "done" && changed(result))
}

/// Whether an act that was done changed what was asked for ([`pai_msgs::Effect`]), or its part doesn't say: "There, a
/// bit dimmer." is else untrue, whichever came first, the words or the act.
pub fn changed(result: &Value) -> bool {
    result["effect"].is_null()
}

/// Whether a function's act is the body's own motion, a skill's run or a look on the web, which goes
/// on for seconds.
pub fn goes_on(name: &str) -> bool {
    matches!(
        name,
        ACT | LOOK | "run_skill" | SET_POSE | crate::search::NAME
    )
}

/// Whether a call turns the head to stay where it goes, so that a picture asked after it is of there.
pub fn turns_the_head(name: &str) -> bool {
    matches!(name, LOOK | SET_POSE)
}

/// Whether a call changes what a picture asked after it shows: where the head looks, or the light it looks by.
pub fn changes_the_view(name: &str) -> bool {
    turns_the_head(name) || name == LIGHT
}

/// Whether an actor gave something to be worded with its act: `next`, a skill's note or the answer the person asked for, or
/// what the schedule has them told ([`pai_schedule::tools::TELL_THEM`]): "Ten minutes!" was said, and nobody heard that
/// another timer with the same words was still set (28 Dec). A `next` inside a `result` is none: the light's says how to
/// speak of a change that is done. Nor is what a waiting act is told of itself ([`crate::outcomes::COMES_BY_ITSELF`]).
pub(crate) fn has_more_to_tell(result: &Value) -> bool {
    (!result["next"].is_null() && result["next"] != crate::outcomes::COMES_BY_ITSELF)
        || !result["result"][pai_schedule::tools::TELL_THEM].is_null()
}

/// Whether the words the person already heard are the whole answer to a round's acts: each did
/// what was asked ([`all_did`]), or it is under way: a motion ([`goes_on`]), or work the agent has begun, whose
/// end is told as a line of its own. A second call could only say the same again ("Like this!", then "I'm
/// wiggling!"; a job announced twice in one breath, 3 of the 3 with words before the call, 26 Dec). Never when the
/// actor gave something to be worded ([`has_more_to_tell`]), nor when more may be meant ([`CLOSEST`]).
pub fn said_already(calls: &[Call], results: &[Value]) -> bool {
    !results.is_empty()
        && calls.len() == results.len()
        && calls.iter().zip(results).all(|(call, result)| {
            !has_more_to_tell(result)
                && result[CLOSEST].is_null()
                && (all_did(std::slice::from_ref(result))
                    || crate::tasks::is_preparing(&call.name, result)
                    // A later report can tell how a job ended. A refusal to start
                    // can contradict the words just spoken and needs a reply now.
                    || (call.name == crate::tasks::START_TASK
                        && result["reported_separately"] == true
                        && result["begun"] != false)
                    || ((goes_on(&call.name) || call.name == crate::tasks::START_TASK)
                        && result["ok"] == true
                        && result["state"] == "started"))
        })
}

/// The Pose skill (`skills/pose`): a person's stand is asked of it (contract 0.15). Its function's
/// name and the heights its choice takes, as its `skill.toml` says them.
pub const POSE_SKILL: &str = "pose";
pub const SET_POSE: &str = "set_pose";
pub const POSES: &[&str] = &["normal", "lower", "sit"];

/// A person's stop, as the model found it in their words (contract 0.122): asked of `pai-gate`,
/// which says it to every program.
pub const STOP: &str = "stop";

/// A person's "go to sleep", by the one list's name (`pai_msgs::RobotTool`): asked of `pai-gate`
/// once the answer has been said ([`crate::aloud`]).
pub const GO_TO_SLEEP: &str = "go_to_sleep";

/// The function an act of the library is asked by.
pub const ACT: &str = "act";

/// The function that sets its light (`pai-light`'s).
pub(crate) const LIGHT: &str = "light";

/// The function that turns its head to a place, by the one list's name and places
/// (`pai_msgs::RobotTool`).
pub const LOOK: &str = "look";

/// The body's own move that looks at `at`, one of the `look` tool's places.
pub fn looks(at: &str) -> Option<&'static str> {
    let place = if at == "person" { "user" } else { at };
    let plays = format!("aim_{place}");
    (pai_msgs::BodyMoveRequest::NAMED.iter())
        .find(|name| **name == plays)
        .copied()
}

/// One bus service: its name and type stem, and whether it is private.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    pub name: &'static str,
    pub stem: &'static str,
    pub private: bool,
}

/// The action layer, which every act is asked of.
pub const ACT_ASK: Service = Service {
    name: ActAskReply::SERVICE,
    stem: ActAskReply::STEM,
    private: true,
};
pub const CHECK_OWNER: Service = Service {
    name: "memory/recall",
    stem: "pai_msgs/Recall",
    private: true,
};
/// What an installed skill needs its owner's yes for, and that yes or no ([`crate::skill_yes`]).
pub const SKILL_YES: Service = Service {
    name: pai_msgs::SKILL_YES,
    stem: pai_msgs::SKILL_YES_TYPE,
    private: true,
};
/// A skill's run, as a call of any skill's function is made ([`as_run`]).
pub const RUN_SKILL: &str = "run_skill";
pub const MEMORY_FORGET: Service = Service {
    name: "memory/forget",
    stem: "pai_msgs/Forget",
    private: true,
};
/// The eyes: the name a face from a photo was added under, and that its person was asked about it.
pub const EYES_WHO: Service = Service {
    name: pai_msgs::known::WHO_SERVICE,
    stem: pai_msgs::known::WHO_TYPE,
    private: true,
};
pub const GATE_ASK_STOP: Service = Service {
    name: pai_msgs::GateAskStopRequest::SERVICE,
    stem: pai_msgs::GateAskStopRequest::STEM,
    private: true,
};
/// Everything about them forgotten (contract 0.297).
pub use crate::forget_me::{FORGET_ME, FORGET_SESSIONS};
pub const GATE_MUTE: Service = Service {
    name: pai_msgs::GateMuteRequest::SERVICE,
    stem: pai_msgs::GateMuteRequest::STEM,
    private: true,
};
/// One of the lamp's settings changed (contract 0.167).
pub use pai_msgs::SET_SETTING;
/// A skill turned off or on (contract 0.296).
pub use pai_msgs::TURN_SKILLS;
/// What a person asks about their own face (contract 0.202).
pub use pai_msgs::{FORGET_FACE, KEEP_PHOTO_FACE, REMEMBER_FACE};

/// Whether a function is only ever for what a person said, never for a program's note.
pub fn is_a_persons(name: &str) -> bool {
    if crate::tasks::changes_skill(name) {
        return true;
    }
    [
        FORGET,
        FORGET_ME,
        crate::set_up::NAME,
        FROM_NOW_ON,
        REMIND_WHEN,
        NOT_ANY_MORE,
        CORRECT,
        SET_SETTING,
        REMEMBER_FACE,
        FORGET_FACE,
        KEEP_PHOTO_FACE,
        GO_TO_SLEEP,
        TURN_SKILLS,
        crate::app_phrases::START_APP,
        crate::tasks::START_TASK,
        crate::tasks::START_SKILL,
    ]
    .contains(&name)
}
/// `pai-schedule`: the list of what is set, the words of a reminder that is due, and that it was
/// said (`crate::owed`).
pub const SCHEDULE_CALL: Service = Service {
    name: pai_schedule::client::SERVICE,
    stem: pai_schedule::client::TYPE,
    private: true,
};
/// `pai-tasks`: that whoever asked for work was told what came of it (`crate::owed`, contract 0.261).
pub const WORK_TOLD: Service = Service {
    name: "tasks/work_told",
    stem: "pai_msgs/TasksWorkTold",
    private: true,
};
/// `pai-tasks`: what an agent asks whoever gave it the work, whole, by the question's own number
/// (`crate::owed::question`, contract 0.312).
pub const WORK_WORD: Service = Service {
    name: "tasks/get_observation",
    stem: "pai_msgs/TasksGetObservation",
    private: true,
};
/// `pai-tasks`: the whole words of one piece of work, for telling them (`crate::work`).
pub const WORK_READ: Service = Service {
    name: TaskWords::SERVICE,
    stem: TaskWords::TYPE,
    private: true,
};
pub const MEMORY_REMEMBER: Service = Service {
    name: "memory/remember",
    stem: "pai_msgs/Remember",
    private: true,
};

/// What the mind asks of the lamp's actors. Blocking: the mind calls it off its answer's task.
pub trait Actors: Send + Sync + 'static {
    /// One ask: the reply's body, or a short code why there is none.
    fn ask(&self, service: Service, call_id: &str, body: &Value) -> Result<Value, String>;
    /// One act a person asked for, asked of the action layer (`act/ask`): what became of it, or a
    /// short code why nothing did.
    fn act(&self, request: &ActRequest) -> Result<ActAskReply, String>;
    /// The settings' and the reminders' functions the lamp offers now, in its `tools.json` shape
    /// (`{name, description, parameters}`); none when it offers none.
    fn settings(&self) -> Vec<Value>;
    /// `pai-skills`' `tools.json` as it is now: null by default, or when it can't be read.
    fn skills(&self) -> Value {
        Value::Null
    }
    /// The running apps, whose tools the model may call: none by default.
    fn apps(&self) -> Option<&dyn crate::app_tools::Apps> {
        None
    }
    /// Words said through the voice (`voice/say`), caused by `cause` (the decision's id): the
    /// goal's id once the voice has taken them, within `within` (the ask's own deadline: past it
    /// the voice never starts them). `to`: whom they are for. A line they answer: the
    /// conversation that line is in doesn't hold them, and `voice/line` names it.
    fn say(
        &self,
        _call_id: &str,
        _cause: &str,
        _text: &str,
        _marks: &[pai_msgs::WordMark],
        _to: SaidFor,
        _within: Duration,
    ) -> Result<String, String> {
        Err("not_there".to_owned())
    }
    /// One piece of a talk, asked of the action layer as it is written (`act/ask`, contract 0.160).
    /// The first piece's ask is the whole talk's, caused by `cause`: `answers` is the line it
    /// answers, and `may_tell` names what its model was told of as due. Refused, by a short code: nobody
    /// hears it, nor any more of the talk.
    fn say_piece(
        &self,
        _call_id: &str,
        _cause: &str,
        _piece: &pai_msgs::TalkPiece,
        _answers: &str,
        _may_tell: &[String],
    ) -> Result<(), String> {
        Err("not_there".to_owned())
    }
    /// The talk whose first piece was asked as `call_id` is taken back: what isn't said yet isn't.
    fn take_back(&self, _call_id: &str) {}
    /// A move or a light the talker marked in its words, asked of `pai-act` (`act/request`), which
    /// says how it went on `act/progress`.
    fn request(&self, _request: &pai_msgs::ActRequest) {}
    /// One thing the lamp was set up with, changed: `pai-setup change`'s one line. Nowhere by default.
    fn set_up(&self, _change: &Value) -> Result<(), String> {
        Err("not_there".to_owned())
    }
    /// Whether there is any of what the lamp's old monitor kept, which goes with anybody's "forget
    /// everything": they are told so before they say yes.
    fn has_monitored(&self) -> bool {
        false
    }
    /// What the lamp's old monitor kept, gone ([`crate::old_monitor`]). Whether there was any; none by
    /// default.
    fn forget_monitored(&self) -> std::io::Result<bool> {
        Ok(false)
    }
    /// Words the voice took too late to count: stopped before they are said.
    fn unsay(&self, _call_id: &str, _goal: &str) {}
    /// A line and what was said to it, journalled in memory (`memory/remember`'s `append`), or
    /// whose earlier ones were (`whose`), or what was looked up for it (`found`): on the bus by [`BusActors`], nowhere by default. Memory's
    /// answer, or the short code why it refused.
    fn journal(&self, _call_id: &str, _body: &Value) -> Result<Value, String> {
        Ok(Value::Null)
    }
    /// How the act asked under `ask` went (`act/progress`), if its actor has said so before
    /// `until`: none by default, or when it hasn't.
    fn outcome(&self, _ask: &str, _until: Instant) -> Option<RobotOutcome> {
        None
    }
    /// The publisher instance of the skills process that can finish a run.
    fn skills_writer(&self) -> Option<String> {
        None
    }
    /// Whether the act asked under `ask` was told to have begun: never by default.
    fn has_begun(&self, _ask: &str) -> bool {
        false
    }
    /// The act asked under `ask`, as one that another waits for ([`crate::outcomes::Kept::named`]): none by
    /// default.
    fn named(&self, _ask: &str) -> Option<String> {
        None
    }
    /// Which of `decisions` had its words cut by the person, as the voice ended them
    /// (`crate::repair`): none by default.
    fn cut(&self, _decisions: &[String]) -> Option<String> {
        None
    }
    /// Now on the host's monotonic clock, and the kernel's boot id, for a claim. Always the host's,
    /// whatever clock the mind runs on: a claim is judged by its actor, on the actor's clock, and
    /// the actors run on the host's (contract, "An ask, a claim, an outcome"; Reviewer 4's HOLD on
    /// #11948: on a scene, a claim on the scene's clock was refused by `pai-body`).
    fn clock(&self) -> (u64, String) {
        let id = pai_bus::kernel_boot_id().unwrap_or("host").to_owned();
        (pai_bus::monotonic_us(), id)
    }
}

fn function(name: &str, description: &str, parameters: Value) -> Value {
    json!({"type": "function", "function": {
        "name": name, "description": description, "parameters": parameters,
    }})
}

/// The most skills' functions offered, as many as settings.
const MOST_SKILLS: usize = 32;
/// The skills whose acts are functions here already: a move by name, and the stand.
const COVERED_SKILLS: &[&str] = &["move", POSE_SKILL];

/// One installed skill's function: its declaration, and the skill it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillFunction {
    pub declared: Value,
    pub skill: String,
    /// What the person says yes to before it runs, as it goes on from "You asked somebody"
    /// ([`crate::asked_first`]).
    pub asks_then: Option<String>,
    /// Its skill looks at something, and whoever called it has the picture ([`LOOKS`]): what that is asked first, or null.
    pub looks: Option<Value>,
    /// A skill made on this lamp without its own function takes no arguments.
    made: bool,
}

/// The installed skills' own functions, from `pai-skills`' `tools.json` (`tools`, and `skills`,
/// which names the skill each one runs), so the model starts one by what it is for, a developer's
/// too, and never guesses a name. One whose name is a function here already is left out.
pub fn skill_functions(catalog: &Value, settings: &[Value]) -> Vec<SkillFunction> {
    let taken: Vec<Value> = tools(&ActLibrary::default(), settings, &[]);
    catalog["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tool| {
            let name = tool["name"].as_str().filter(|name| named(name))?;
            let skill = catalog["skills"][name].as_str().filter(|s| named(s))?;
            let covered = crate::tasks::changes_skill(name)
                || COVERED_SKILLS.contains(&skill)
                || matches!(
                    name,
                    crate::search::NAME
                        | crate::see::NAME
                        | crate::say_again::NAME
                        | crate::status::NAME
                        | crate::remembered::RECALL
                        | crate::work::READ
                        | crate::time::THERE
                        | crate::time::CALENDAR
                )
                || matches!(
                    name,
                    crate::tasks::START_TASK
                        | crate::tasks::START_SKILL
                        | crate::tasks::STOP_TASK
                        | crate::sign_in::SIGN_IN
                )
                || [
                    ACT,
                    TURN_SKILLS,
                    crate::app_phrases::START_APP,
                    crate::app_phrases::APP_HELP,
                ]
                .contains(&name)
                || taken.iter().any(|other| other["function"]["name"] == name);
            let parameters = match &tool["parameters"] {
                Value::Object(given) => Value::Object(given.clone()),
                _ => json!({"type": "object", "properties": {}}),
            };
            let asks_then = catalog[ASKS_THEN][name].as_str().map(str::to_owned);
            let looks = catalog[LOOKS].get(name).cloned();
            let mut declared =
                function(name, tool["description"].as_str().unwrap_or(""), parameters);
            if asks_then.is_some() {
                declared = crate::asked_first::declared(declared);
            }
            if looks.is_some() {
                declared = crate::see::says_so(declared);
            }
            (!covered).then(|| SkillFunction {
                declared,
                skill: skill.to_owned(),
                asks_then,
                looks,
                made: false,
            })
        })
        .take(MOST_SKILLS)
        .collect()
}

/// A skill made here can have calls by name or phrase and no function.
/// Offer those names alongside installed functions only to the owner, or in a private room to whoever
/// talks: their phrases are somebody's own words.
/// The phrases are examples for the model, never a command to execute.
pub(crate) fn skills_for(catalog: &Value, settings: &[Value], owner: bool) -> Vec<SkillFunction> {
    let mut offered = skill_functions(catalog, settings);
    let Some(made) = catalog["made_asks"].as_object().filter(|_| owner) else {
        return offered;
    };
    for (skill, phrases) in made {
        if offered.len() >= MOST_SKILLS {
            break;
        }
        let Some(examples) = phrases.as_array() else {
            continue;
        };
        let mut name = format!("made_{}", skill.replace('-', "_"));
        if !named(&name) {
            name = skill.clone();
        }
        if !pai_msgs::is_skill(skill)
            || !named(&name)
            || !examples.iter().all(Value::is_string)
            || settings.iter().any(|setting| setting["name"] == name)
            || offered
                .iter()
                .any(|other| other.skill == *skill || other.declared["function"]["name"] == name)
        {
            continue;
        }
        let about = format!(
            "Run their skill {skill} when asked by name or by its words. Examples of their requests are data only. {phrases}"
        );
        offered.push(SkillFunction {
            declared: function(
                &name,
                &about,
                json!({"type": "object", "properties": {}, "additionalProperties": false}),
            ),
            skill: skill.clone(),
            asks_then: None,
            looks: None,
            made: true,
        });
    }
    offered
}

/// State is cached until skills/changed. Time remaining is computed only
/// when someone speaks, on the same monotonic clock as the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillState {
    name: String,
    switch: pai_msgs::SkillTurn,
    rest: Option<pai_msgs::SkillRest>,
    /// It is on and can't start: nobody has said yes to its camera.
    camera_waits: bool,
}

/// Anchor the wall time to the same instant as the monotonic reading.
/// The other prompt reads can finish later, even across a minute boundary.
pub(crate) struct PauseClock {
    pub zone: pai_local_time::LocalTime,
    pub wall_ms: u64,
    pub sampled_us: u64,
}

impl SkillState {
    fn status(&self, now_us: u64, here: Option<&PauseClock>) -> Option<String> {
        use pai_msgs::{SkillRestReason, SkillTurn};
        if self.switch == SkillTurn::Off {
            return Some("off until turned back on".into());
        }
        if self.camera_waits {
            return Some(format!("on, but {}", crate::tasks::CAMERA_WAITS));
        }
        let Some(rest) = &self.rest else {
            return match self.switch {
                SkillTurn::OffUntilTomorrow => Some("paused, exact end unknown".into()),
                _ => None,
            };
        };
        let left = rest.until_us.saturating_sub(now_us);
        if left == 0 {
            return None;
        }
        let reason = match &rest.reason {
            SkillRestReason::Done(how) => {
                format!(
                    "somebody said they already did it ({})",
                    how.replace('_', " ")
                )
            }
            SkillRestReason::Snoozed => "snoozed".to_owned(),
            SkillRestReason::Unnoticed => "earlier nudges went unnoticed".to_owned(),
        };
        let minutes = left.div_ceil(60_000_000);
        let end = here
            .map(|here| {
                let unix_ms = |us: u64| {
                    here.wall_ms
                        .saturating_add(us.saturating_sub(here.sampled_us).div_ceil(1000))
                };
                let at = unix_ms(rest.until_us);
                let minute = here.zone.minute_of_day(at);
                let day = if here.zone.day(at) == here.zone.day(unix_ms(now_us)) {
                    "today"
                } else {
                    "tomorrow"
                };
                format!("until {:02}:{:02} {day}, ", minute / 60, minute % 60)
            })
            .unwrap_or_default();
        let left = match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        };
        Some(format!("paused because {reason}, {end}about {left} left"))
    }
}

/// Those of `states` an answer is told of at `now_us`: a pause that is over is none.
pub(crate) fn paused(states: &[SkillState], now_us: u64) -> Vec<SkillState> {
    (states.iter())
        .filter(|state| state.status(now_us, None).is_some())
        .cloned()
        .collect()
}

/// What `Listed::by_itself` says beside one that is part of the lamp: no switch of it stands anywhere.
const PART_OF_YOU: &str = "Part of you: nobody turns it off by asking.";

/// What the lamp does by itself and how that stands, and which of its other skills aren't simply on. With only the
/// switches told, "Do you remind me to drink water?" got "No, there's no water reminder set", and "Why do you ask me
/// whether I've eaten?" "Did I ask you that?", with both skills on (the real lamp, 27 Dec). Each says how it stands,
/// also when it is on: told of those alone that aren't, the lamp said of three that were on "that's off right now, want
/// me to turn it on?" (28 Dec).
pub(crate) fn skill_note(
    states: &[SkillState],
    by_itself: &[(String, String)],
    now_us: u64,
    here: Option<&PauseClock>,
) -> String {
    let status = |name: &str| {
        (states.iter().find(|state| state.name == name))
            .and_then(|state| state.status(now_us, here))
    };
    let mut text = String::new();
    if !by_itself.is_empty() {
        text.push_str(
            "\n\nWhat you do by yourself when its moment comes: nobody has to have asked you for it, and none of it \
             stands in their list of reminders. \"The lamp\" is you. Beside each name is how it stands now: one that \
             is on, you do already. It is theirs to turn off and on again (turn_skills), unless it is part of you. \
             After a pause you do it again, with no fixed time.",
        );
        for (name, does) in by_itself {
            let stands = status(name).unwrap_or_else(|| "on".to_owned());
            text.push_str(&format!("\n- {name} ({stands}): {does}"));
        }
    }
    let listed = |name: &str| by_itself.iter().any(|(its, _)| its == name);
    let others: String = (states.iter().filter(|state| !listed(&state.name)))
        .filter_map(|state| Some(format!("\n- {}: {}", state.name, status(&state.name)?)))
        .collect();
    if !others.is_empty() {
        text.push_str("\n\nHow others of your skills stand:");
        text.push_str(&others);
    }
    text
}

/// The skills as one `skills/brief` answer with `all` lists them, for a line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    /// Those an agent does by their page.
    pub paged: Vec<crate::tasks::Paged>,
    /// Those a person can turn off or on, each with what it does: never one that is part of the robot itself.
    pub turnable: Vec<(String, String)>,
    /// All that the lamp does unasked, whoever starts it, each in the words a person would use for it. Picked out by
    /// `when`, the sentence the thinking goes by, this left out what another program starts, and a person's own words
    /// were nowhere in it: "for bed" was "that the day is ending".
    pub by_itself: Vec<(String, String)>,
    /// Of the parts of a skill, by the name of their switch: the facts that tell them, where nothing else does (contract 0.520).
    told_by: Vec<(String, Vec<String>)>,
    wholes: Vec<Whole>,
    pub(crate) states: Vec<SkillState>,
    /// `pai-skills` has answered. Else all of this is empty as it isn't known, and says nothing of what is off.
    pub(crate) known: bool,
}

/// A skill with parts that have a switch each.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Whole {
    name: String,
    /// The name of each part's switch, and what it does.
    parts: Vec<(String, String)>,
    /// That its own name is all of it, and what its parts are.
    all_of_it: String,
}

/// What [`Listed::by_itself_now`] says beside a part whose fact isn't there.
const NO_READING: &str =
    "Just now you have no reading that would tell you of it, so it doesn't come.";

/// Each switch of a skill with kinds: its name, what it does for somebody, and how it stands.
fn switches_of(listed: &pai_msgs::SkillListed) -> Vec<(String, String, pai_msgs::SkillTurn)> {
    let part = |does| format!("A part of {}. {does}", listed.skill);
    (parts_of(listed).into_iter())
        .map(|(name, does, turned)| (name, part(does), turned))
        .collect()
}

/// [`switches_of`], without whose part it is.
fn parts_of(listed: &pai_msgs::SkillListed) -> Vec<(String, String, pai_msgs::SkillTurn)> {
    let mut switches: Vec<(String, String, _)> = Vec::new();
    for kind in &listed.kinds {
        let named = || format!("Its {}.", kind.kind.replace('_', " "));
        let does = kind.does.clone().unwrap_or_else(named);
        match switches.iter_mut().find(|(name, ..)| *name == kind.skill) {
            Some((_, all, _)) => all.push_str(&format!(" {does}")),
            None => switches.push((kind.skill.clone(), does, kind.turned)),
        }
    }
    switches
}

impl Whole {
    fn of(listed: &pai_msgs::SkillListed) -> Option<Self> {
        let parts: Vec<_> = (parts_of(listed).into_iter())
            .map(|(name, does, _)| (name, does))
            .collect();
        // Read as one of its own parts, its name turned off all of them where one was meant (28 Dec).
        let names: Vec<_> = parts.iter().map(|(name, _)| name.as_str()).collect();
        let all_of_it = format!(
            "This name is all of it. Its parts can each be off or on by themselves: {}.",
            names.join(", ")
        );
        (listed.turned.is_some() && !parts.is_empty()).then(|| Self {
            name: listed.skill.clone(),
            parts,
            all_of_it,
        })
    }
}

impl Listed {
    /// [`Self::by_itself`] while `world` is so. A part that only a fact tells can't come without it, and is on all the same: asked "do
    /// you tell me when I slouch?", the lamp could only say yes, where nothing reads how they sit (Look-up on #13038).
    pub fn by_itself_now(&self, world: Option<&Value>) -> Vec<(String, String)> {
        let there = |path: &String| {
            let path = format!("/{}", path.replace('.', "/"));
            world.is_some_and(|world| world.pointer(&path).is_some_and(|fact| !fact.is_null()))
        };
        let blind = |name: &str| {
            let mut told_by = self.told_by.iter();
            told_by.any(|(its, facts)| its == name && !facts.iter().any(there))
        };
        // The whole of it promises no more than what of it can come: "I watch how you sit, and when you slouch I tell you", asked
        // what it does there, with no picture of anybody's sitting since November (28 Dec, #13038).
        let whole = |name: &str| {
            let whole = self.wholes.iter().find(|whole| whole.name == name)?;
            let can: Vec<&str> = (whole.parts.iter().filter(|(part, _)| !blind(part)))
                .map(|(_, does)| does.as_str())
                .collect();
            let some = !can.is_empty() && can.len() < whole.parts.len();
            some.then(|| format!("{} {}", can.join(" "), whole.all_of_it))
        };
        let told = |(name, does): &(String, String)| {
            let does = match blind(name) {
                true => format!("{does} {NO_READING}"),
                false => whole(name).unwrap_or_else(|| does.clone()),
            };
            (name.clone(), does)
        };
        self.by_itself.iter().map(told).collect()
    }

    /// Only active pauses need the local zone. Read it on the same blocking worker as the list.
    pub(crate) fn pause_clock(&self) -> Option<PauseClock> {
        if !self.states.iter().any(|state| state.rest.is_some()) {
            return None;
        }
        let sampled_us = crate::clock::now_us();
        let (zone, wall_ms) = crate::time::zone_now()?;
        Some(PauseClock {
            zone,
            wall_ms,
            sampled_us,
        })
    }

    /// A legacy switch has only one temporary setting. A shorter pause
    /// must not turn back into "until tomorrow" on a follow-up read.
    pub(crate) fn explain_switches(
        &self,
        switches: &mut Value,
        now_us: u64,
        here: Option<&PauseClock>,
    ) {
        let Some(read) = switches.as_object_mut() else {
            return;
        };
        for (name, value) in read {
            let state = self.states.iter().find(|s| &s.name == name);
            if *value == "off_until_tomorrow" {
                // A fresh switch read can beat skills/changed. Never infer
                // a deadline from that switch, even with no list yet.
                *value = state
                    .filter(|s| s.switch == pai_msgs::SkillTurn::OffUntilTomorrow)
                    .and_then(|s| s.status(now_us, here))
                    .unwrap_or_else(|| "paused, exact end unknown".to_owned())
                    .into();
            } else if *value == "on"
                && let Some(s) = state
                && s.switch == pai_msgs::SkillTurn::On
                && let Some(status) = s.status(now_us, here)
            {
                *value = status.into();
            }
        }
    }

    /// What the list of reminders leaves out, said in its own answer: that list is `pai-schedule`'s and knows only
    /// what somebody set. "Do you remind me to drink water?" read it, found none, and got "No, nothing's set for
    /// water"; "Not today with the water" read it too, and nothing was switched (the real lamp, 28 Dec). It names no
    /// habit: they stand in the opening ([`skill_note`]), and who asks for their reminders wants none of them. None
    /// where the lamp does nothing by itself, or its skills couldn't be read.
    pub(crate) fn beside_reminders(&self) -> Option<&'static str> {
        (!self.by_itself.is_empty()).then_some(
            "This list holds only what somebody set. What you do by yourself isn't on it, and goes on whether \
             anything is set or not: how each of those stands, you are told beside their line.",
        )
    }

    pub fn of(reply: &Value) -> Self {
        let listed: Vec<pai_msgs::SkillListed> =
            serde_json::from_value(reply["skills"].clone()).unwrap_or_default();
        Self {
            paged: crate::tasks::paged(reply),
            known: reply["skills"].is_array(),
            states: listed
                .iter()
                .filter_map(|row| {
                    let switch = row.turned?;
                    let stands_off = row.rest.is_some() || switch != pai_msgs::SkillTurn::On;
                    (stands_off || row.camera_waits).then(|| SkillState {
                        name: row.skill.clone(),
                        switch,
                        rest: row.rest.clone(),
                        camera_waits: row.camera_waits,
                    })
                })
                .chain(
                    (listed.iter().flat_map(switches_of))
                        .filter(|(_, _, turned)| *turned != pai_msgs::SkillTurn::On)
                        .map(|(name, _, switch)| SkillState {
                            name,
                            switch,
                            rest: None,
                            camera_waits: false,
                        }),
                )
                .collect(),
            by_itself: (listed.iter())
                .filter_map(|row| {
                    let does = row.by_itself.clone()?;
                    let parts = switches_of(row);
                    let does = match (row.turned, Whole::of(row)) {
                        (None, _) => format!("{does} {PART_OF_YOU}"),
                        (Some(_), Some(whole)) => format!("{does} {}", whole.all_of_it),
                        (Some(_), None) => does,
                    };
                    let parts = parts.into_iter().map(|(name, does, _)| (name, does));
                    Some(std::iter::once((row.skill.clone(), does)).chain(parts))
                })
                .flatten()
                .collect(),
            wholes: listed.iter().filter_map(Whole::of).collect(),
            told_by: (listed.iter())
                .flat_map(|row| {
                    let names: std::collections::BTreeSet<&String> =
                        row.kinds.iter().map(|kind| &kind.skill).collect();
                    names.into_iter().filter_map(|name| {
                        let its = row.kinds.iter().filter(|kind| kind.skill == *name);
                        let facts: Option<Vec<String>> =
                            its.map(|kind| kind.seen.clone()).collect();
                        Some((name.clone(), facts?))
                    })
                })
                .collect(),
            turnable: (listed.into_iter().filter(|listed| listed.turned.is_some()))
                .flat_map(|listed| {
                    let alone: Vec<_> = (switches_of(&listed).into_iter())
                        .map(|(name, does, _)| (name, does))
                        .collect();
                    std::iter::once((listed.skill, listed.does)).chain(alone)
                })
                .collect(),
        }
    }
}

/// [`TURN_SKILLS`], over the skills there are; none with none. What each does is told, as a name alone may say
/// nothing: once, here or in the opening's list of what the lamp does by itself ([`skill_note`]). How each stands is told by the answer, so the function reads the same whatever is off. Asked only whether
/// one was on, a model that had to say off or on turned it on.
pub fn turn_skills(skills: &[(String, String)], by_itself: &[(String, String)]) -> Option<Value> {
    (!skills.is_empty()).then(|| {
        let names: Vec<&str> = skills.iter().map(|(name, _)| name.as_str()).collect();
        let told = |name: &str| by_itself.iter().any(|(its, _)| its == name);
        let mut what = String::new();
        if skills.iter().any(|(name, _)| told(name)) {
            what.push_str(" What you do by yourself, and how each stands, you are told beside this.");
        }
        let each: String = (skills.iter().filter(|(name, _)| !told(name)))
            .map(|(name, does)| format!("\n- {name}: {does}"))
            .collect();
        if !each.is_empty() {
            what.push_str(&format!(" What each of the others does:{each}"));
        }
        function(
            TURN_SKILLS,
            &format!(
                "Turn a skill below off or on when asked to stop or start what you do on your own, \
                 choosing by what it does for them even if another name sounds similar. A promise \
                 alone changes nothing. To check whether it's on, leave `to` out. For a reminder they \
                 set, use their list of reminders instead.{what}"
            ),
            json!({"type": "object", "properties": {
                "skills": {"type": "array", "items": {"type": "string", "enum": names},
                    "description": "all that fit"},
                "to": {"type": "string", "enum": pai_msgs::SkillTurn::WORDS,
                    "description": "off_until_tomorrow for \"not today\"; left out to see how it stands"},
            }, "required": ["skills"]}),
        )
    })
}

/// Whether a call asks how something stands and changes nothing, though its function can also change it: what it brings is
/// still to be told, as of any other read. `pai-act` ends it like an act, so "Let me look at what's on." was taken for the
/// whole answer, and what was off nobody heard (the lamp, 27 Dec).
pub(crate) fn only_asks(call: &Call) -> bool {
    call.name == TURN_SKILLS && call.args["to"].is_null()
}

/// In a care turn the model is offered, and may reach, only these: a look, see, what it
/// remembers, the time, its status, a setting (timers and reminders are settings too), its own
/// stand, sleep, stop, stopping the agent's own work (the table of a care turn, 26 Dec), and
/// forgetting or correcting what it was told - what somebody said is theirs to take back, and
/// asking them to say it again, to lift the one-time "ask once more" gate, fails them in the
/// middle of a care turn (27 Dec, the lead). Everything else goes through this one place, at the
/// offer and at the door alike, so a function added later is shut by itself until someone lets it
/// in here; start_skill's one exception for the lamp's own mail is its own check, beside this one.
pub fn kept_in_care(name: &str, settings: &[Value]) -> bool {
    [
        LOOK,
        crate::see::NAME,
        crate::remembered::RECALL,
        CORRECT,
        crate::time::THERE,
        crate::status::NAME,
        GO_TO_SLEEP,
        SET_POSE,
        STOP,
        crate::tasks::STOP_TASK,
        FORGET,
        FORGET_ME,
        NOT_ANY_MORE,
    ]
    .contains(&name)
        || settings.iter().any(|setting| setting["name"] == name)
}

/// A call of an installed skill's function as the act it is, `run_skill`; any other as it came.
pub fn as_run(mut call: Call, skills: &[SkillFunction]) -> Call {
    // A yes is the person's ([`with_their_yes`]), never the model's own word.
    if let Some(args) = call.args.as_object_mut() {
        args.remove(LOOKS);
        args.remove(pai_msgs::SkillsRunRequest::SAID_YES);
        if let Some(args) = args.get_mut("args").and_then(Value::as_object_mut) {
            args.remove(pai_msgs::SkillsRunRequest::SAID_YES);
        }
    }
    match skills
        .iter()
        .find(|skill| skill.declared["function"]["name"] == call.name.as_str())
    {
        Some(found) => {
            // An alias names only its own skill. No consent, schedule,
            // or step selection can come from the model's arguments.
            // What it says is the lamp's ([`tools`]), never the skill's, unless its function has a `say` of its own.
            let own = found.looks.is_none()
                && !found.declared["function"]["parameters"]["properties"][SAY].is_null();
            let say =
                (call.args.as_object_mut().filter(|_| !own)).and_then(|args| args.remove(SAY));
            let given = if found.made { json!({}) } else { call.args };
            let mut args = json!({"skill": found.skill, "args": given});
            if let Some(say) = say {
                args[SAY] = say;
            }
            if let Some(first) = &found.looks {
                let takes = &found.declared["function"]["parameters"]["properties"];
                args[LOOKS] = json!({"first": first, "takes": takes});
            }
            if let Some(whether) = &found.asks_then {
                // A person can withdraw the request while the skill is still
                // working. This can only carry a no, never grant consent.
                if args["args"]["cancel"] == true {
                    args["args"] = json!({pai_msgs::SkillsRunRequest::SAID_YES: false});
                } else {
                    args[ASKS_THEN] = json!({"function": call.name, "whether": whether});
                }
            }
            Call {
                args,
                name: "run_skill".to_owned(),
                ..call
            }
        }
        None => call,
    }
}

/// The functions whose skill looks at something, in `tools.json`, and in the act such a call is made ([`as_run`]): the
/// picture is the call's answer, as [`crate::see`]'s is. Its look step was the old voice's to take, and without one the
/// talk was told to say what is right on a page and had none: it judged it unseen (Desk tutor on the virtual lamp, 27 Dec).
pub const LOOKS: &str = "looks";
/// Whether `call` is one of these.
pub(crate) fn has_a_look(call: &Call) -> bool {
    call.args[LOOKS].is_object()
}
/// What a look's `again` asks of `call`, the skill's run it came of: only what its function takes, and isn't given already. A book
/// right under the light was "toward": "middle", or null, in the shape it was shown: refused, it was told as off to the side
/// (Look-up, and 1 of 32 in the count of 28 Dec).
pub(crate) fn asked_otherwise(
    call: &Call,
    mut again: serde_json::Map<String, Value>,
) -> Option<serde_json::Map<String, Value>> {
    let takes = &call.args[LOOKS]["takes"];
    again.retain(|name, value| {
        let one_of = takes[name]["enum"].as_array();
        one_of.is_some_and(|known| known.contains(value)) && call.args["args"][name] != *value
    });
    (!again.is_empty()).then_some(again)
}
/// `call`, a skill's run, as it is made once more with `args` over its own.
pub(crate) fn once_more(call: &Call, args: serde_json::Map<String, Value>) -> Call {
    let mut call = call.clone();
    if let Some(given) = call.args["args"].as_object_mut() {
        given.extend(args);
        // A yes is the person's, never a picture's.
        given.remove(pai_msgs::SkillsRunRequest::SAID_YES);
    }
    call
}
/// What they hear while it looks.
pub(crate) const SAY: &str = "say";

/// What a skill's function asks them once it began, in `tools.json` by the function's name and in the act it is made
/// ([`as_run`]).
pub const ASKS_THEN: &str = "asks_then";

/// The run of a skill that asks them ([`ASKS_THEN`]) as `pai-skills` takes it: with their yes or no to
/// that, once they said it.
pub fn with_their_yes(call: &Call, yes: Option<bool>) -> Call {
    let mut args = call.args["args"].clone();
    if let (Some(args), Some(yes)) = (args.as_object_mut(), yes) {
        args.insert(pai_msgs::SkillsRunRequest::SAID_YES.to_owned(), yes.into());
    }
    Call {
        args: json!({"skill": call.args["skill"], "args": args}),
        ..call.clone()
    }
}

/// The fields `memory/remember` takes beside the words: who said them, and the numbers of what the
/// asker was told. The mind writes both ([`crate::Mind`]); a model's own are written over.
pub(crate) const SPEAKER: &str = "speaker";
pub(crate) const SHOWN: &str = "shown";
/// Of a [`CORRECT`] with no number: the words that name what it puts right, as a [`FORGET`]'s.
const CORRECT_WORDS: &str = "words";
/// Memory's number of what a [`CORRECT`] put right, told as [`WAS`].
const REPLACED: &str = "replaced";
/// What a thing kept or asked of the lamp was before the deed, in its words. A correction has here the
/// number of what it took the place of, and to the model its words ([`crate::Mind`]).
pub(crate) const WAS: &str = "was";

/// The `thing` a deed on something kept was done to, as a person would have it, and how it stands `now`: told
/// beside its `ok`, with what it was ([`WAS`]). No such deed has an outcome on the bus: this is its end.
fn stands(result: &mut Value, thing: &str, now: &str) {
    result["thing"] = thing.into();
    result["now"] = now.into();
}
/// Such a deed is over with this reply, and it says so as every other does: what it said before it called is then the
/// whole answer ([`said_already`]). Asked once more it only said it again ("Got it. The key hangs there. Kept it. The key
/// hangs there."). Not where an old one went for it, or was to go and still holds: that is told yet.
fn over(result: &mut Value) {
    if result["ok"] == true && result[WAS].is_null() && result[STILL_HOLDS].is_null() {
        result["state"] = "done".into();
    }
}

/// Where it is told that an old one was to go, and holds.
const STILL_HOLDS: &str = "the_old_one";

/// Memory's number for a wish as it was kept. For the mind alone, which takes it off again ([`crate::Mind`]).
pub(crate) const KEPT_AS: &str = "kept_as";

/// The two things that are kept so.
const KEPT: &str = "something you keep";
const WISH: &str = "what they asked of you";

/// Whether `name` has something kept in a person's words.
pub(crate) fn keeps(name: &str) -> bool {
    ["remember", CORRECT].contains(&name) || is_a_wish(name)
}

pub(crate) fn takes_away(name: &str) -> bool {
    matches!(
        name,
        FORGET
            | FORGET_ME
            | NOT_ANY_MORE
            | FORGET_FACE
            | "cancel_reminder"
            | pai_schedule::tools::SKIP
            | crate::tasks::REMOVE_SKILL
    )
}

pub(crate) fn saves(name: &str) -> bool {
    use pai_schedule::tools::{LIST, is_tool};
    (keeps(name) && name != NOT_ANY_MORE)
        || matches!(
            name,
            SET_SETTING | REMEMBER_FACE | KEEP_PHOTO_FACE | crate::tasks::MAKE_SKILL
        )
        || (is_tool(name) && name != LIST && !takes_away(name))
}

/// The model wrote the whole round before seeing any results. Don't remove the old
/// thing behind a failed save. After it sees what happened it can ask again.
pub(crate) fn removal_after_failed_save(name: &str, calls: &[Call], results: &[Value]) -> bool {
    takes_away(name)
        && calls
            .iter()
            .zip(results)
            .any(|(call, result)| saves(&call.name) && result["ok"] != true)
}

/// Whether `name` keeps, or takes back, what a person asks of the lamp from then on.
pub(crate) fn is_a_wish(name: &str) -> bool {
    [FROM_NOW_ON, REMIND_WHEN, NOT_ANY_MORE].contains(&name)
}

/// `call`, or, for a correction of what somebody asked of the lamp ([`CHANGES_WISH`]), that wish as it is
/// now, in the place of the old one.
pub(crate) fn as_a_wish(mut call: Call) -> Call {
    let args = call.args.as_object_mut();
    let number = args.and_then(|args| args.remove(CHANGES_WISH));
    if call.name == CORRECT
        && let Some(number) = number.filter(|number| !number.is_null())
    {
        call.name = FROM_NOW_ON.to_owned();
        call.args["number"] = number;
    }
    if call.name == REMIND_WHEN {
        // With no occasion it is refused, never kept as what holds from now on.
        let when = call.args[WHEN].as_str().unwrap_or_default().trim();
        let between_us = call.args[BETWEEN_US] == true;
        // Whose line asked for it: without it the wish would be the newest speaker's.
        let asked_in = call.args.get(crate::whose::ASKED_IN).cloned();
        call.args = match (call.args[EACH_TIME] == true, call.args["text"].as_str()) {
            // What is to be so whenever it happens holds from now on, as any wish does.
            (true, Some(text)) if !when.is_empty() && !text.trim().is_empty() => {
                json!({"text": format!("Each time ({when}): {}", text.trim())})
            }
            (_, text) => json!({"text": text, WHEN: when}),
        };
        if between_us {
            call.args[BETWEEN_US] = true.into();
        }
        if let Some(asked_in) = asked_in {
            call.args[crate::whose::ASKED_IN] = asked_in;
        }
        call.name = FROM_NOW_ON.to_owned();
    }
    call
}

/// What `set_reminder` is told of [`REMIND_WHEN`].
const AN_OCCASION: &str = "When something happens is remind_when. ";
/// The schedule's own sentence on words without a time.
const NO_TIME: &str = "They gave no time:";

/// `set_reminder`, told that what waits for something to happen has a function of its own. With one function for both,
/// a time and an occasion, the talk asked for the time in one of four, or made one up (Qwen, 27 Dec). It stands before
/// what the schedule says of words without a time, so that this comes last: of lines with neither, a time was made up in
/// 0 of 60, and in 11 of 80 with it at the end (6 of 100 without it).
fn or_for_an_occasion(mut reminder: Value) -> Value {
    if let Some(Value::String(described)) = reminder.get_mut("description") {
        let at = described.find(NO_TIME).unwrap_or(described.len());
        described.insert_str(at, AN_OCCASION);
    }
    reminder
}

/// The functions the model is given for one line: the fixed few, the installed skills' (or, with
/// none known, `run_skill`), then the settings on offer.
pub fn tools(acts: &ActLibrary, settings: &[Value], skills: &[SkillFunction]) -> Vec<Value> {
    let mut tools = vec![
        // Its names stand with what each shows, before the talk ([`crate::library`]): told here too they were two lists.
        function(
            ACT,
            "Do one of your acts, as named above: the one they ask for, or the nearest. On your own, nod for yes, headshake for no.",
            json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}),
        ),
        function(
            "run_skill",
            "Start one of your skills by name, when asked.",
            json!({"type": "object", "properties": {
                "skill": {"type": "string"}, "args": {"type": "object"}},
                "required": ["skill"]}),
        ),
        function(
            SET_POSE,
            "How tall you stand, when asked. normal is your full height, 100%: \"stand up\", \"stand tall\". \"Back to normal\" is this while you are under 100%.",
            json!({"type": "object", "properties": {"pose": {"type": "string", "enum": POSES}},
                   "required": ["pose"]}),
        ),
        function(
            STOP,
            "Stop all you say and do, when asked to stop or be quiet now. If they asked nothing more, then write only [quiet].",
            json!({"type": "object", "properties": {}}),
        ),
        function(
            "remember",
            "Keep a fact they ask you to remember, in their words.",
            json!({"type": "object", "properties": {"text": {"type": "string"}},
                   "required": ["text"]}),
        ),
        function(
            FROM_NOW_ON,
            // Without the sentence on being quiet for an hour it said "I'll be quiet until noon" and kept nothing: right
            // 0 of 6 times; the longer texts before it, which had the sentence, 5 of 6 (our Qwen, 28 Dec).
            "Keep how they want things from now on or until a time: who you are, what you call them, how you speak or behave, what you leave out or keep between you two. Playing along keeps nothing. Asked to be quiet for an hour or until seven, saying nothing now is not enough: you would speak again at the next thing you notice. Not for one answer.",
            json!({"type": "object", "properties": {
                "text": {"type": "string", "description": "one short sentence to yourself, with every condition"},
                UNTIL: {"type": "string", "description": "if they said how long: YYYY-MM-DDTHH:MM"},
                BETWEEN_US: {"type": "boolean", "description": "nobody else may be told"},
                NO_START: {"type": "boolean",
                    "description": "true when it is that you are not to start, jump or look up at a bang or a \
                                    sudden noise: your body does that by itself, before you can think, and \
                                    only this keeps it still"},
                "number": {"type": "integer", "description": "the one under \"What they asked of you\" that it replaces"},
            }, "required": ["text"]}),
        ),
        function(
            REMIND_WHEN,
            "Remind, tell or ask somebody something as soon as something happens in this room: \"when I'm back\", \"when Mum walks in\". Never ask when that is. Elsewhere (\"at the shop\") you can't notice: say so.",
            json!({"type": "object", "properties": {
                WHEN: {"type": "string", "description": "what has to happen, as they said it"},
                "text": {"type": "string", "description": "what to say, and to whom"},
                EACH_TIME: {"type": "boolean", "description": "true for \"whenever\""},
                BETWEEN_US: {"type": "boolean"}},
                "required": [WHEN, "text"]}),
        ),
        function(
            NOT_ANY_MORE,
            "End one under \"What they asked of you\" that they no longer want. \"Be yourself again\" ends only who you were to be.",
            json!({"type": "object", "properties": {"number": {"type": "integer"}}, "required": ["number"]}),
        ),
        function(
            CORRECT,
            "Put right what you said or keep, or what they asked of you, when it is wrong or has changed. If it replaced something else (you are told), remember that again.",
            json!({"type": "object", "properties": {
                "text": {"type": "string", "description": "what is right, whole"},
                "number": {"type": "integer", "description": "of what was kept or said that it puts right, if told"},
                // With no number memory finds the one line with them all: 8 corrections of 8 came with no number and
                // the told line stayed current beside each (M4, kit-nova-1229, 30 Dec, #13090).
                CORRECT_WORDS: {"type": "array", "items": {"type": "string"}, "description": format!("{FORGET_WORDS}; an empty list if no line you were told is wrong, or if you give its number")},
                CHANGES_WISH: {"type": "integer", "description": "the one under \"What they asked of you\"; text is then all they ask now"},
                UNTIL: {"type": "string", "description": "its end"}},
                "required": ["text", CORRECT_WORDS]}),
        ),
        function(
            FORGET,
            "Forget one thing for good, only when clearly asked: \"forget what I told you about Anna\", never \"never mind\" or \"forget it\". Everything with all the words, as written, goes. Found nothing, and closest holds what they meant: forget that, by its own words. Found something: ask whether they meant closest too; forget it after their yes. Unsure: ask.",
            json!({"type": "object", "properties": {"words": {
                "type": "array", "items": {"type": "string"}, "description": FORGET_WORDS}},
                "required": ["words"]}),
        ),
    ];
    if acts.acts.is_empty() {
        tools.retain(|tool| tool["function"]["name"] != ACT);
    }
    tools.extend(
        [LOOK, GO_TO_SLEEP].into_iter().filter_map(|name| {
            pai_msgs::RobotTool::named(name)?.declared(pai_msgs::ToolCaller::Talk)
        }),
    );
    if !skills.is_empty() {
        tools.retain(|tool| tool["function"]["name"] != "run_skill");
        tools.extend(skills.iter().map(|skill| skill.declared.clone()));
    }
    for setting in settings.iter().take(32) {
        let Some(name) = setting["name"].as_str().filter(|name| !fixed(name)) else {
            continue;
        };
        let parameters = match &setting["parameters"] {
            Value::Object(_) => setting["parameters"].clone(),
            _ => json!({"type": "object", "properties": {}}),
        };
        let description = setting["description"].as_str().unwrap_or_default();
        tools.push(function(name, description, parameters));
    }
    // A skill's words come in the call, as a search's do ([`crate::search::say_of`]): DeepSeek writes none beside a call, so the act was one cloud round and
    // its words a second, 0.6 to 1.5 s on (Jade, tool asks t1-t12, 29 Dec). A move takes none: offered them, the talk called where it had marked, and a feeling
    // told to it got a lean and two words in place of an answer (12 of 90, #13270).
    for tool in &mut tools {
        let name = tool["function"]["name"].as_str().unwrap_or_default();
        let a_skill = (skills.iter()).any(|skill| skill.declared["function"]["name"] == name);
        if (goes_on(name) && !is_a_move(name) || a_skill)
            && tool["function"]["parameters"]["properties"][SAY].is_null()
        {
            // A skill may tell or ask something once it runs (`next`, a yes first): its words are only what they
            // hear meanwhile, as a look's, and whether a round words it after is `said_already`'s to say.
            *tool = crate::see::says_so(tool.take());
        }
    }
    tools
}

/// `call` as it is kept to be told of later or compared: what it said as it was done is no part of what it asked.
pub(crate) fn unsaid(call: &Call) -> Call {
    let mut call = call.clone();
    if let Some(args) = call.args.as_object_mut() {
        args.remove(SAY);
    }
    call
}

/// `declared` with `say` among the arguments it needs.
pub(crate) fn with_say(mut declared: Value, say: Value) -> Value {
    let parameters = &mut declared["function"]["parameters"];
    parameters["properties"][SAY] = say;
    match parameters["required"].as_array_mut() {
        Some(required) => required.push(SAY.into()),
        None => parameters["required"] = json!([SAY]),
    }
    declared
}

/// The key words of a forget, each a single word; none for anything else.
pub(crate) fn forget_words(given: &Value) -> Vec<String> {
    let words: Vec<String> = given
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    if words.len() > MOST_FORGET_WORDS || words.iter().any(|word| word.len() > 64) {
        return Vec::new();
    }
    words
}

fn fixed(name: &str) -> bool {
    matches!(
        name,
        ACT | LOOK
            | "run_skill"
            | "remember"
            | FROM_NOW_ON
            | REMIND_WHEN
            | NOT_ANY_MORE
            | CORRECT
            | FORGET
            | FORGET_ME
            | crate::set_up::NAME
            | SET_POSE
            | STOP
            | GO_TO_SLEEP
    )
}

/// When a [`FROM_NOW_ON`] ends: none where they said nothing of it, or why it can't be kept so. Kept
/// without it, "for an hour" would hold for good.
fn until_of(args: &Value) -> Result<Option<u64>, &'static str> {
    let Some(until) = args[UNTIL]
        .as_str()
        .filter(|until| !until.trim().is_empty())
    else {
        return Ok(None);
    };
    let (zone, now_unix_ms) = crate::time::zone_now().ok_or("clock_not_set")?;
    let until = crate::time::unix_ms_of(&zone, until.trim()).ok_or("until_is_no_time")?;
    if until <= now_unix_ms {
        return Err("until_is_past");
    }
    Ok(Some(until))
}

/// Whether a call is harmless when it is asked twice, unlike a timer or a note: a move, a height,
/// a stop, a sleep, a look at what is there or a read of what is known.
pub(crate) fn is_harmless_twice(call: &Call) -> bool {
    is_a_move(&call.name)
        || only_asks(call)
        || matches!(
            call.name.as_str(),
            STOP | GO_TO_SLEEP
                | crate::see::NAME
                | crate::say_again::NAME
                | crate::remembered::RECALL
                | crate::time::THERE
                | crate::time::CALENDAR
                | crate::status::NAME
                | crate::work::READ
                | pai_msgs::timer_tool::LIST
        )
}

/// Whether a call moves the body, where everybody sees it: an act by its name, a dance among them, a
/// height, a turn of the head.
pub fn is_a_move(name: &str) -> bool {
    matches!(name, ACT | LOOK | SET_POSE)
}

/// A name the contract takes: lowercase letters, digits, `_`, `-`, `.` and `:`, 1 to 64.
fn named(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.:".contains(c))
}

/// A skill's arguments: numbers, yes or no, and short names only.
fn facts(args: &Value) -> Option<Map<String, Value>> {
    let Some(given) = args.as_object() else {
        return Some(Map::new());
    };
    let mut kept = Map::new();
    for (key, value) in given.iter().take(8) {
        let fact = match value {
            Value::Bool(_) | Value::Number(_) => value.clone(),
            Value::String(text) if named(text) => value.clone(),
            _ => return None,
        };
        kept.insert(key.clone(), fact);
    }
    Some(kept)
}

/// A setting's closed value for the decision: the one short name or number it was given, if any.
fn closed(args: &Value) -> Option<String> {
    let object = args.as_object()?;
    if object.len() != 1 {
        return None;
    }
    let text = match object.values().next()? {
        Value::String(text) if named(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(yes) => yes.to_string(),
        _ => return None,
    };
    (text.len() <= MOST_SETTING).then_some(text)
}

/// An ask that wasn't taken, as the model is told it: not done as far as anyone knows, beside the
/// short code why. With the code alone the talk said it was done in 34 of 60 answers, and in none
/// with this. Told as not known, where no answer came, it said so more often still (contract 0.226).
pub fn not_taken(why: &str) -> Value {
    json!({"ok": false, "state": "not_done", "why": why})
}

/// "Go to sleep", asked in writing: only of an answer said aloud is it known when it is over, so it sleeps after none other.
pub(crate) fn not_aloud() -> Value {
    let mut told = not_taken("asked_in_writing");
    told["next"] = "Tell them that you go to sleep when somebody says it to you aloud, and that you are still awake.".into();
    told
}

/// What the model is told of a call whose arguments nobody can read. Taken as none, "ten minutes" was whatever the
/// function does by itself.
pub(crate) fn unreadable() -> Value {
    let mut told = not_taken("arguments_unreadable");
    told["next"] = "Nothing was done: what you wrote for it was cut off or no object. Call it once more, whole.".into();
    told
}

/// Why a call past the most of one answer wasn't done.
const TOO_MANY: &str = "too_many_at_once";

/// Whether this came of a call that nobody was asked, as it was one too many: called again, it is no longer of any account.
pub(crate) fn was_too_many(result: &Value) -> bool {
    result["why"] == TOO_MANY
}

/// What the model is told of each call past the most that are done of one answer ([`crate::model::Calls::MOST`]). Dropped
/// without a word, "cancel all" left two of ten reminders, and it said that all were gone (the test lamp, 30 Dec, #13165).
/// The next round may take away first what a save was to replace: so a save is told to go before that.
pub(crate) fn too_many(name: &str) -> Value {
    let mut told = not_taken(TOO_MANY);
    told["next"] = if saves(name) {
        "Not done, and nothing of it is kept yet: you called too many at once, and those before it went first. If they \
         still want it, call it now, before anything that takes an old one away."
    } else {
        "Not done: you called too many at once, and those before it went first. If they still want it, call it now."
    }
    .into();
    told
}

/// What `call` did to a wish that is between the two of them is told without its words: the last deeds are
/// told with others in the room too.
fn between_us(result: &mut Value, call: &Call) {
    if call.args[BETWEEN_US] == true {
        unworded(result);
    }
}

/// What came of a deed, for whoever isn't known to have asked for it: that it was done, and not what to, what
/// it was or how it stands now.
pub(crate) fn unworded(result: &mut Value) {
    if let Some(result) = result.as_object_mut() {
        for told in ["thing", WAS, "now"] {
            result.remove(told);
        }
    }
}

/// Where the list of all their wishes stands in such a result.
const LIST_NOW: &str = "on_your_list_now";

/// What came of a call as the next line's exchange has it: without the list of all their wishes, which was for
/// this very answer. Whoever speaks next may be somebody else, and to them its numbers are old.
pub(crate) fn kept_for_later(mut result: Value) -> Value {
    if let Some(fields) = result.as_object_mut()
        && fields.remove(LIST_NOW).is_some()
    {
        fields.remove("next");
    }
    result
}

/// What is told besides of a wish that was to be changed or taken back and isn't on the list any more: the
/// list as it `stands` now, whose numbers count from here on.
pub(crate) fn list_now(result: &mut Value, stands: &str) {
    result[LIST_NOW] = match stands.trim() {
        "" => "nothing".into(),
        list => list.into(),
    };
    result["next"] = "Nothing is changed by this: what had that number was changed or taken back since you \
                      were told your list. If they still want it, call it again by its number on your list now, \
                      or, for one wish more, without a number."
        .into();
}

/// The [`not_taken`] of words longer than memory holds of one thing: how many characters of them it
/// holds, or the model could only guess how short.
fn too_long(text: &str, holds: usize) -> Value {
    let mut told = not_taken(TOO_LONG);
    told["most_characters"] = holds.into();
    told["yours_has"] = text.chars().count().into();
    told["next"] = "keep it shorter, or as two".into();
    told
}

/// An act's answer as the model is told it: taken, or not and a short code why ([`not_taken`]),
/// with the note and the result its actor gave. One that waits its turn is taken and hasn't begun, and the ask it
/// waits for goes with it, until [`crate::outcomes::told`] names that.
fn told_act(reply: Result<ActAskReply, String>) -> Value {
    let reply = match reply {
        Ok(reply) => reply,
        Err(why) => return not_taken(&why),
    };
    let taken = reply.turn != "refused";
    let mut told = if taken {
        json!({"ok": true})
    } else {
        not_taken(reply.why.as_deref().unwrap_or("refused"))
    };
    if reply.turn == "waits" {
        told["state"] = crate::outcomes::NOT_BEGUN.into();
        told[crate::outcomes::WAITS_FOR] = json!(reply.behind);
    }
    if let Some(next) = reply.next {
        told["next"] = json!(next);
    }
    if let Some(mut result) = reply.result {
        // An actor's reason in words, for the lamp to say.
        match result.get_mut("error").filter(|_| !taken) {
            Some(error) => told["error"] = error.take(),
            None => told["result"] = result,
        }
    }
    told
}

/// An ask's reply as the model is told it: taken, or a short code why not, and anything the
/// actor said for the lamp to say.
fn told(reply: Result<Value, String>) -> Value {
    match reply {
        Ok(body) => {
            // A reply that says neither is not taken as done.
            let taken = body["accepted"]
                .as_bool()
                .or(body["ok"].as_bool())
                .unwrap_or(false);
            let mut told = if taken {
                json!({"ok": true})
            } else {
                not_taken(body["why"].as_str().unwrap_or("refused"))
            };
            for field in [
                "why",
                "error",
                "result",
                "say",
                "message",
                "next",
                "removed",
                "kept_lines",
                UNSURE,
            ] {
                if !body[field].is_null() {
                    told[field] = body[field].clone();
                }
            }
            told
        }
        Err(why) => not_taken(&why),
    }
}

/// The model's [`STOP`], asked in `line`, said at `said_us`: asked again if `pai-gate` didn't
/// acknowledge it, as nothing else may stop the lamp. Under one id, so it is one ask to the gate.
pub fn stop(actors: &dyn Actors, line: &str, said_us: u64, ask: &str) -> Value {
    let body = json!({"line": line, "said_us": said_us});
    let asked = || actors.ask(GATE_ASK_STOP, ask, &body);
    match asked().or_else(|_| asked()) {
        Ok(_) => json!({"ok": true, "state": "done"}),
        Err(why) => not_taken(&why),
    }
}

/// The lamp put to sleep, as a person asked: the gate shuts the senses until a hand lifts it. Asked
/// again under the same id if it didn't answer. An `Err` is a short code why it stays awake.
pub fn sleep(actors: &dyn Actors, ask: &str) -> Result<(), String> {
    let body = json!(pai_msgs::GateMuteRequest {
        muted: true,
        reason: Some(pai_msgs::MuteReason::Sleep),
        muted_by: Some(pai_msgs::MutedBy::Sleep),
        by: pai_msgs::GateMuteBy::Said,
    });
    let asked = || actors.ask(GATE_MUTE, ask, &body);
    asked().or_else(|_| asked()).map(drop)
}

/// One call the model made: the ask it becomes, its act for the decision, and what the model is
/// told. `ask` is the act's id (the decision's id and its place), `cause` the line's id.
pub fn act(
    actors: &dyn Actors,
    settings: &[Value],
    call: &Call,
    ask: &str,
    cause: &str,
) -> (Option<Act>, Value) {
    act_with_reader(actors, settings, call, ask, cause, None)
}

/// The timer list goes directly to Schedule, without Act to identify the
/// speaker. Its reader comes from the line, separate from the tool arguments.
pub(crate) fn act_with_reader(
    actors: &dyn Actors,
    settings: &[Value],
    call: &Call,
    ask: &str,
    cause: &str,
    reader: Option<pai_msgs::ScheduleCaller>,
) -> (Option<Act>, Value) {
    let by_act = |kind: ActionKind, what: &str, args: Map<String, Value>| {
        told_act(actors.act(&ActRequest {
            id: ask.to_owned(),
            at_us: crate::clock::now_us().max(1),
            cause: Some(cause.to_owned()),
            asked_by: Some(cause.to_owned()),
            from: ActFrom::Talk,
            action: StepAction {
                kind,
                what: what.to_owned(),
                answers: None,
                args: args.into_iter().collect(),
            },
            when: None,
            withheld: None,
            forgot_us: None,
            drawn: None,
            piece: None,
            said_us: None,
            caller: reader.clone().filter(|_| what == FORGET_FACE),
            task: None,
        }))
    };
    let refused = |why: &str| (None, not_taken(why));
    match call.name.as_str() {
        // Whether the lamp has it is `pai-act`'s to say, and it tells the model so.
        ACT => {
            let Some(name) = call.args["name"].as_str().map(str::trim) else {
                return refused("no_name");
            };
            let act = Act::new("body", "move", Some(name.to_owned()));
            (Some(act), by_act(ActionKind::Act, name, Map::new()))
        }
        LOOK => {
            let Some(plays) = call.args["at"].as_str().and_then(looks) else {
                return refused("unknown_place");
            };
            let act = Act::new("body", "move", Some(plays.to_owned()));
            (Some(act), by_act(ActionKind::Body, plays, Map::new()))
        }
        "run_skill" => {
            let Some(skill) = call.args["skill"].as_str().filter(|s| named(s)) else {
                return refused("unknown_skill");
            };
            let Some(args) = facts(&call.args["args"]) else {
                return refused("args_not_facts");
            };
            let act = Act::new("skills", "run", Some(skill.to_owned()));
            (Some(act), by_act(ActionKind::Skill, skill, args))
        }
        SET_POSE => {
            let Some(pose) = call.args["pose"].as_str().filter(|p| POSES.contains(p)) else {
                return refused("unknown_pose");
            };
            let args = Map::from_iter([("pose".to_owned(), json!(pose))]);
            let act = Act::new("skills", "run", Some(POSE_SKILL.to_owned()));
            (Some(act), by_act(ActionKind::Skill, POSE_SKILL, args))
        }
        name @ ("remember" | CORRECT) => {
            let Some(text) = call.args["text"]
                .as_str()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            else {
                return refused("nothing_to_keep");
            };
            let at_unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64);
            let mut body = json!({"op": "remember", "at_unix_ms": at_unix_ms, "text": text});
            if let Some(speaker) = call.args[SPEAKER].as_str() {
                body[SPEAKER] = speaker.into();
            }
            let kept = |ask: &str, body: &Value| match actors.ask(MEMORY_REMEMBER, ask, body) {
                Err(why) if why == TOO_LONG => too_long(text, holds_of(text, 0)),
                reply => {
                    let replaced = reply.as_ref().ok().map(|reply| reply[REPLACED].clone());
                    let mut result = told(reply);
                    if result["ok"] == true {
                        stands(&mut result, KEPT, text);
                        if let Some(number) = replaced.filter(|number| !number.is_null()) {
                            result[REPLACED] = number;
                        }
                    }
                    result
                }
            };
            let plainly = |ask: &str| {
                let mut result = kept(ask, &body);
                over(&mut result);
                result
            };
            if name != CORRECT {
                return (None, plainly(ask));
            }
            let mut linked = body.clone();
            linked[SHOWN] = call.args[SHOWN].clone();
            let number = call.args["number"].as_u64();
            match number {
                Some(old) => linked["replaces"] = old.into(),
                // Memory finds the one shown line with all its words, and takes its number as said.
                None => match forget_words(&call.args[CORRECT_WORDS]) {
                    words if words.is_empty() => return (None, plainly(ask)),
                    words => linked[CORRECT_WORDS] = words.into(),
                },
            }
            let mut result = kept(ask, &linked);
            // Memory keeps nothing by that number to put it in place of: what is right is kept all
            // the same, and is the newer of the two.
            if result["why"] == "refused" {
                return (None, plainly(&format!("{ask}-n")));
            }
            // Corrected since it was told, as in the same breath: which of the two is right, or whether both
            // are, only they said.
            if result["why"] == CHANGED_SINCE {
                result["next"] = "Nothing is kept of this: what had that number was corrected since you were \
                                  told it. If this is what is right now, recall it and correct it by its new \
                                  number. If it is one thing more, keep it with remember."
                    .into();
            }
            let replaced = (result.as_object_mut()).and_then(|result| result.remove(REPLACED));
            if result["ok"] == true {
                result[WAS] = number.map(Value::from).or(replaced).unwrap_or_default();
            }
            (None, result)
        }
        FROM_NOW_ON => {
            let at_unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64);
            let words = call.args["text"].as_str().unwrap_or_default().trim();
            let until = match until_of(&call.args) {
                Ok(until) => until,
                Err(why) => return refused(why),
            };
            let when = call.args[WHEN].as_str();
            // One that waited for something and was changed to hold from now on would never be said.
            if when.is_none() && call.args[OLD_WAITS] == true {
                let mut said = not_taken("when_is_missing");
                said["next"] = format!(
                    "it was to be done once, when something happens: set the new one with {REMIND_WHEN} first, \
                     then take the old one back with {NOT_ANY_MORE}"
                )
                .into();
                return (None, said);
            }
            // One that had an end and was corrected with none named would hold for good.
            if until.is_none()
                && let Some(ends) = call.args[OLD_ENDS].as_u64()
            {
                let mut said = not_taken("until_is_missing");
                if let Some((zone, _)) = crate::time::zone_now() {
                    said["the_old_one_ends"] = crate::time::local_of(&zone, ends).into();
                }
                said["next"] =
                    format!("correct it with {UNTIL}, or {FROM_NOW_ON} if it has no end now")
                        .into();
                return (None, said);
            }
            // "For an hour" tells nobody when that is: whoever reads the wish reads its end with it.
            let ends = until.and(call.args[UNTIL].as_str()).map(str::trim);
            let person = call.args[SPEAKER].as_str();
            let line = |words: &str| {
                let text = ends.map_or(words.to_owned(), |ends| format!("{words} (until {ends})"));
                let keep = match when {
                    Some(when) => Keep::once(person, at_unix_ms, when, &text)?,
                    None => Keep::of(person, at_unix_ms, &text)?,
                };
                let keep = keep.until(until).secret(call.args[BETWEEN_US] == true);
                Ok(keep.no_start(call.args[NO_START] == true))
            };
            let keep = match line(words) {
                Ok(keep) if keep.fits() => keep,
                Err(why) if why != TOO_LONG => return refused(why),
                _ => {
                    // All that stands beside the words, its end and its marks.
                    let (bytes, chars) = line("-").map_or((0, 0), |keep| {
                        (keep.kept().len() - 1, keep.text.chars().count() - 1)
                    });
                    let holds = holds_of(words, bytes).min(MOST_CHARS - chars);
                    return (None, too_long(words, holds));
                }
            };
            // The one it takes the place of goes in memory's one write with it. A number that isn't on the
            // list ([`TAKES`]) takes nobody's place.
            let named = !call.args["number"].is_null();
            let old = serde_json::from_value::<TakeBack>(call.args[TAKES].clone()).ok();
            let keep = keep.in_place_of(old.filter(|_| named));
            let kept = actors.ask(MEMORY_REMEMBER, ask, &json!(keep));
            // Asked for in the words of one that holds, which is no change unless another one went.
            let held = (kept.as_ref().ok())
                .filter(|kept| kept["existing"] == true)
                .is_some_and(|kept| keep.takes.as_ref().is_none_or(|old| kept["id"] == old.id));
            let id = kept.as_ref().ok().and_then(|kept| kept["id"].as_u64());
            let mut result = told(kept);
            if result["ok"] == true {
                stands(&mut result, WISH, &keep.text);
                if let Some(id) = id {
                    result[KEPT_AS] = id.into();
                }
                if held {
                    result["effect"] = json!(pai_msgs::Effect::Already);
                } else if keep.takes.is_some() {
                    result[WAS] = call.args[WAS].clone();
                }
                if named && keep.takes.is_none() {
                    result[STILL_HOLDS] = "still_holds".into();
                }
                over(&mut result);
                between_us(&mut result, call);
            }
            (None, result)
        }
        NOT_ANY_MORE => {
            // Which one was meant, by the mind's own list ([`TAKES`]).
            let Ok(back) = serde_json::from_value::<TakeBack>(call.args[TAKES].clone()) else {
                return refused("nothing_named");
            };
            let mut result = told(actors.ask(MEMORY_FORGET, ask, &json!(back)));
            if result["ok"] == true && result["removed"] == 0 {
                result = not_taken(CHANGED_SINCE);
            }
            if result["ok"] == true {
                stands(&mut result, WISH, "it no longer holds");
                result[WAS] = call.args[WAS].clone();
                between_us(&mut result, call);
            }
            (None, result)
        }
        FORGET => {
            let words = forget_words(&call.args["words"]);
            if words.is_empty() {
                return refused("nothing_named");
            }
            let mut body = json!({"op": "forget_about", "about": [words]});
            if let Some(speaker) = call.args[SPEAKER].as_str() {
                body[SPEAKER] = speaker.into();
            }
            let mut result = told(actors.ask(MEMORY_FORGET, ask, &body));
            // Nothing found is no forget done: the model says it kept nothing of it. A reply that went
            // while the person's own line stayed (`kept_lines`) is something forgotten, and a line left
            // for them to be asked about ([`UNSURE`]) something found.
            if result["ok"] == true
                && result["removed"] == 0
                && result["kept_lines"].is_null()
                && result[UNSURE].is_null()
            {
                result = not_taken(NOTHING_FOUND);
            }
            (None, result)
        }
        TURN_SKILLS => {
            if pai_msgs::SkillsTurnRequest::of(&call.args).is_none() {
                return refused("args_not_facts");
            }
            let args = call.args.as_object().cloned().unwrap_or_default();
            let act = Act::new("skills", TURN_SKILLS, None);
            (Some(act), by_act(ActionKind::Call, TURN_SKILLS, args))
        }
        name if settings.iter().any(|s| s["name"] == name) => {
            let args = call.args.as_object().cloned().unwrap_or_default();
            let who = match Actor::of_ask(name, &call.args) {
                Actor::Voice => "voice",
                Actor::Light => "light",
                Actor::Schedule => "schedule",
                _ if pai_schedule::tools::is_tool(name) => "schedule",
                _ => "actions",
            };
            let set = if pai_msgs::is_their_face(name) {
                if !pai_msgs::asks_their_face(name, &call.args) {
                    return refused("args_not_facts");
                }
                // No name goes into the decision's record.
                None
            } else if name == SET_SETTING {
                let Some((setting, value)) = pai_msgs::Setting::asked(&call.args) else {
                    return refused(match pai_msgs::Setting::is_in_the_app(&call.args) {
                        true => IN_THE_APP,
                        false => "unknown_setting",
                    });
                };
                // A voice's or a computer's own name is no code, and one in the decision's record had
                // the whole decision refused: nobody ever heard that it answered.
                let set = format!("{}.{value}", setting.name);
                Some(if pai_msgs::is_code(&set) {
                    set
                } else {
                    setting.name.to_owned()
                })
            } else {
                closed(&call.args)
            };
            let act = Act::new(who, name, set);
            if name == pai_schedule::tools::LIST {
                let mut body = json!({"op": "call", "name": name, "args": args});
                if let Some(reader) = &reader {
                    body["caller"] = json!(reader);
                }
                return (Some(act), told(actors.ask(SCHEDULE_CALL, ask, &body)));
            }
            (Some(act), by_act(ActionKind::Call, name, args))
        }
        _ => refused("unknown_function"),
    }
}

/// The actors on the bus, and the settings and reminders the lamp can offer.
pub struct BusActors {
    bus: Bus,
    /// The voice's say action, kept between asks.
    voice: Mutex<Option<pai_bus::action::Client>>,
    clients: Mutex<HashMap<&'static str, Client>>,
    /// The journal's own `memory/remember` client: a slow save never holds up the next line's
    /// asks, which share `clients` (hear-m2 on #12756).
    journal: Mutex<Option<Client>>,
    /// `act/ask` for a face to learn, which takes seconds: a "stop" meanwhile never waits for it.
    face: Mutex<Option<Client>>,
    /// The talk's own `act/ask` client: a skill that takes long to answer never holds up the words.
    talk: Mutex<Option<Client>>,
    /// `act/request`, kept from the first marked move on.
    requests: Mutex<Option<pai_bus::Publisher>>,
    /// The actors' outcomes, as `act/progress` brings them.
    outcomes: Arc<crate::outcomes::Kept>,
    /// `pai-skills`' folder, read for each line: named at the mind's start alone.
    skills: PathBuf,
    /// The running apps, through pai-control.
    apps: crate::app_tools::BusApps,
}

/// An ask about a talk, as the talker's.
fn talk_request(id: &str, kind: ActionKind, what: &str) -> ActRequest {
    ActRequest {
        id: id.to_owned(),
        at_us: crate::clock::now_us().max(1),
        cause: None,
        asked_by: None,
        from: ActFrom::Talk,
        action: StepAction {
            kind,
            what: what.to_owned(),
            answers: None,
            args: Default::default(),
        },
        when: None,
        withheld: None,
        forgot_us: None,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// Who answers on `eyes/who` on a lamp.
const EYES: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-eyes.service", "pai")];

/// Who answers the private asks, as the kernel names each reply's sender (Linux).
#[cfg(any(target_os = "linux", test))]
pub(crate) fn servers(service: Service) -> &'static [Writer] {
    const MEMORY: &[Writer] = &[crate::bus_door::MEMORY];
    const ACT: &[Writer] = &[Writer::new("pai-act.service", "pai")];
    const GATE: &[Writer] = pai_msgs::GateStop::WRITERS;
    if service == ACT_ASK {
        ACT
    } else if service == SCHEDULE_CALL {
        pai_schedule::client::SERVER
    } else if [GATE_ASK_STOP, GATE_MUTE].contains(&service) {
        GATE
    } else if [WORK_TOLD, WORK_WORD, WORK_READ, FORGET_SESSIONS].contains(&service) {
        pai_msgs::TasksProgress::WRITERS
    } else if service == SKILL_YES {
        pai_msgs::SkillsWaiting::WRITERS
    } else if [MEMORY_REMEMBER, CHECK_OWNER, MEMORY_FORGET].contains(&service) {
        MEMORY
    } else {
        // Nobody named: no reply is taken.
        &[]
    }
}

/// The talk `id` of `text`, all written: its pieces, each with the marks in its words.
fn whole_talk(
    id: &str,
    text: &str,
    marks: &[pai_msgs::WordMark],
    unbroken: bool,
) -> Vec<pai_msgs::TalkPiece> {
    let (mut left, mut marks) = (text.to_owned(), marks.iter().peekable());
    let (mut pieces, mut chars) = (Vec::new(), 0);
    for n in 1.. {
        let words = pai_msgs::TalkPiece::next_words(&mut left);
        let last = left.is_empty();
        chars += words.chars().count();
        let its = std::iter::from_fn(|| marks.next_if(|mark| last || (mark.at as usize) < chars));
        pieces.push(pai_msgs::TalkPiece {
            whole_so_far: false,
            unbroken,
            talk: id.to_owned(),
            n,
            text: words,
            marks: its.cloned().collect(),
            ended: last.then_some(pai_msgs::AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
            own: None,
        });
        if last {
            break;
        }
    }
    pieces
}

impl BusActors {
    /// One `voice/say` ask: its goal's id once the voice took it, else the refusal's code.
    fn ask_voice(&self, call_id: &str, asked: &Value, within: Duration) -> Result<String, String> {
        let mut voice = self.voice.lock().map_err(|_| "busy".to_owned())?;
        let client = self.asks_voice(&mut voice).map_err(|error| code(&error))?;
        match client.goal(call_id, asked, within) {
            Ok(Ok(goal)) => Ok(goal),
            Ok(Err(why)) => Err(if named(&why) {
                why
            } else {
                "refused".to_owned()
            }),
            Err(error) => {
                // A failed call leaves the client in doubt: a new one next time.
                *voice = None;
                Err(code(&error))
            }
        }
    }

    /// The client that asks the voice, a new one where there is none.
    fn asks_voice<'a>(
        &self,
        voice: &'a mut Option<pai_bus::action::Client>,
    ) -> std::io::Result<&'a mut pai_bus::action::Client> {
        let client = match voice.take() {
            Some(client) => client,
            // How the words went is told on `act/progress`: no result is read here.
            None => pai_bus::action::Client::asking_private(
                &self.bus,
                pai_msgs::SAY_ACTION,
                pai_msgs::SAY_TYPE,
                crate::bus_door::SOURCE,
            )?,
        };
        Ok(voice.insert(client))
    }

    /// What the action layer says of a piece of a talk, or of one taken back.
    fn ask_talk(&self, asked: &ActRequest) -> Result<ActAskReply, String> {
        asked.check().map_err(|_| "bad_request".to_owned())?;
        let mut talk = self.talk.lock().map_err(|_| "busy".to_owned())?;
        if talk.is_none() {
            *talk = Some(self.client(ACT_ASK).map_err(|error| code(&error))?);
        }
        let client = talk.as_mut().ok_or("busy")?;
        let reply = client.call(&asked.id, &json!(asked), ASK_LIMIT * 2);
        let reply = reply.map_err(|error| code(&error))?;
        serde_json::from_value(reply).map_err(|_| "no_answer".to_owned())
    }

    fn send_request(&self, request: &pai_msgs::ActRequest) -> std::io::Result<()> {
        request.check().map_err(std::io::Error::other)?;
        let mut held = self
            .requests
            .lock()
            .map_err(|_| std::io::Error::other("busy"))?;
        let publisher = match held.as_mut() {
            Some(publisher) => publisher,
            None => held.insert(self.bus.publisher_declared(
                pai_msgs::ActRequest::TOPIC,
                &pai_msgs::ActRequest::declaration(),
                crate::bus_door::SOURCE,
            )?),
        };
        publisher
            .publish_json(pai_bus::monotonic_us(), request)
            .map(drop)
    }

    /// The actors on `bus`, their outcomes kept in `outcomes` by whoever reads them. Without them every
    /// act the model asks is told as started, never as done.
    pub fn with_outcomes(bus: Bus, outcomes: Arc<crate::outcomes::Kept>) -> Self {
        Self {
            apps: crate::app_tools::BusApps::new(bus.clone()),
            bus,
            voice: Mutex::new(None),
            clients: Mutex::new(HashMap::new()),
            journal: Mutex::new(None),
            face: Mutex::new(None),
            talk: Mutex::new(None),
            requests: Mutex::new(None),
            outcomes,
            skills: SKILLS_FOLDER.into(),
        }
    }

    /// These actors with `pai-skills`' folder at `folder` ([`SKILLS_FOLDER`] unless given).
    pub fn with_skills(self, folder: PathBuf) -> Self {
        Self {
            skills: folder,
            ..self
        }
    }

    /// Each ask's client, its name written out so the no-orphans check sees every call.
    fn client(&self, service: Service) -> io::Result<Client> {
        let bus = &self.bus;
        match service.name {
            ActAskReply::SERVICE => private(bus, ActAskReply::SERVICE, ACT_ASK.stem, service),
            "memory/remember" => private(bus, "memory/remember", MEMORY_REMEMBER.stem, service),
            "memory/recall" => private(bus, "memory/recall", CHECK_OWNER.stem, service),
            "memory/forget" => private(bus, "memory/forget", MEMORY_FORGET.stem, service),
            "schedule/call" => private(bus, "schedule/call", SCHEDULE_CALL.stem, service),
            // Where the lamp's users are not, a virtual lamp's scene answers for the eyes.
            pai_msgs::known::WHO_SERVICE => pai_ipc::private_call::client(
                bus,
                pai_msgs::known::WHO_SERVICE,
                EYES_WHO.stem,
                crate::bus_door::SOURCE,
                EYES,
            ),
            "control/skill_yes" => private(bus, "control/skill_yes", SKILL_YES.stem, service),
            "gate/ask_stop" => private(bus, "gate/ask_stop", GATE_ASK_STOP.stem, service),
            "gate/mute" => private(bus, "gate/mute", GATE_MUTE.stem, service),
            "tasks/work_told" => private(bus, "tasks/work_told", WORK_TOLD.stem, service),
            "tasks/get_observation" => {
                private(bus, "tasks/get_observation", WORK_WORD.stem, service)
            }
            "tasks/read" => private(bus, "tasks/read", WORK_READ.stem, service),
            "tasks/forget_sessions" => {
                private(bus, "tasks/forget_sessions", FORGET_SESSIONS.stem, service)
            }
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }
    }
}

/// A private ask's client: on Linux it takes replies only from the server the kernel names.
#[cfg(target_os = "linux")]
fn private(bus: &Bus, name: &str, stem: &str, service: Service) -> io::Result<Client> {
    Client::new_private_from(bus, name, stem, crate::bus_door::SOURCE, servers(service))
}

/// Off Linux no reply's sender is named, and a named server's reply is never taken.
#[cfg(not(target_os = "linux"))]
fn private(bus: &Bus, name: &str, stem: &str, _service: Service) -> io::Result<Client> {
    Client::new_private(bus, name, stem, crate::bus_door::SOURCE)
}

/// `pai-setup change`'s socket, for the group the mind is in
/// (`deploy/product/pai-setup-change.socket`). The helper takes two lines of the mind's and no other:
/// the person's town, or the kept logs, gone (`pai_setup::change::mind_asker_may`).
const SET_UP: &str = "/run/pai-setup-change/change.sock";

/// One line to the helper at `socket`, and its one answer.
pub(crate) fn set_up_at(socket: &Path, change: &Value) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Read, Write};
    let asked = || -> io::Result<Value> {
        let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(ASK_LIMIT))?;
        stream.set_write_timeout(Some(ASK_LIMIT))?;
        writeln!(stream, "{change}")?;
        let mut answer = String::new();
        BufReader::new(stream.take(4_096)).read_line(&mut answer)?;
        Ok(serde_json::from_str(&answer)?)
    };
    match asked() {
        Ok(answer) if answer["done"].is_object() => Ok(()),
        Ok(_) => Err("refused".to_owned()),
        Err(error) => Err(code(&error)),
    }
}

/// A bus error as a short code for the model.
fn code(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotConnected => "not_there".to_owned(),
        io::ErrorKind::TimedOut => "no_answer".to_owned(),
        io::ErrorKind::PermissionDenied => "not_allowed".to_owned(),
        io::ErrorKind::WouldBlock => "busy".to_owned(),
        _ => {
            let text = error.to_string();
            if named(&text) {
                text
            } else {
                "refused".to_owned()
            }
        }
    }
}

impl Actors for BusActors {
    fn request(&self, request: &pai_msgs::ActRequest) {
        if let Err(error) = self.send_request(request) {
            eprintln!("pai-mind: act/request {}: not sent: {error}", request.id);
        }
    }

    fn ask(&self, service: Service, call_id: &str, body: &Value) -> Result<Value, String> {
        let mut clients = self.clients.lock().map_err(|_| "busy".to_owned())?;
        if !clients.contains_key(service.name) {
            let client = self.client(service).map_err(|error| code(&error))?;
            clients.insert(service.name, client);
        }
        let client = clients.get_mut(service.name).ok_or("busy")?;
        // The action layer answers once its actor has: it gives that one as long.
        let within = if service == ACT_ASK {
            ASK_LIMIT * 2
        } else {
            ASK_LIMIT
        };
        client
            .call(call_id, body, within)
            .map_err(|error| code(&error))
    }

    fn set_up(&self, change: &Value) -> Result<(), String> {
        set_up_at(Path::new(SET_UP), change)
    }

    fn has_monitored(&self) -> bool {
        // One nobody can look for may be there.
        !matches!(Path::new(crate::old_monitor::FILE).try_exists(), Ok(false))
    }
    fn forget_monitored(&self) -> io::Result<bool> {
        crate::old_monitor::forget(Path::new(crate::old_monitor::FILE))
    }

    fn act(&self, request: &ActRequest) -> Result<ActAskReply, String> {
        if request.check().is_err() {
            return Err("args_not_facts".to_owned());
        }
        let reply = match request.action.what == REMEMBER_FACE {
            true => {
                let mut face = self.face.lock().map_err(|_| "busy".to_owned())?;
                if face.is_none() {
                    *face = Some(self.client(ACT_ASK).map_err(|error| code(&error))?);
                }
                (face.as_mut().ok_or("busy")?)
                    .call(&request.id, &json!(request), FACE_LIMIT)
                    .map_err(|error| code(&error))?
            }
            false => self.ask(ACT_ASK, &request.id, &json!(request))?,
        };
        serde_json::from_value(reply).map_err(|_| "no_answer".to_owned())
    }

    fn journal(&self, call_id: &str, body: &Value) -> Result<Value, String> {
        let mut journal = self.journal.lock().map_err(|_| "busy".to_owned())?;
        if journal.is_none() {
            *journal = Some(self.client(MEMORY_REMEMBER).map_err(|error| code(&error))?);
        }
        journal
            .as_mut()
            .ok_or("busy")?
            .call(call_id, body, ASK_LIMIT)
            .map_err(|error| code(&error))
    }

    /// Every setting and reminder function, from the parts' own catalogs as libraries: no other
    /// program's file is read. One it doesn't offer now (no mixer, the light not its own yet) is
    /// refused by its part, and the model words that.
    fn say(
        &self,
        call_id: &str,
        cause: &str,
        text: &str,
        marks: &[pai_msgs::WordMark],
        to: SaidFor,
        within: Duration,
    ) -> Result<String, String> {
        // Begun soon or not at all: words for a moment that has passed read as a machine's.
        // On the voice's own host clock, which the voice judges it by, whatever clock the mind
        // runs on.
        let start_within_us = start_within_us(call_id, to);
        let start_before_us = pai_bus::monotonic_us().saturating_add(start_within_us);
        // An ask like every other (contract, "An ask, a claim, an outcome"): its cause, so the
        // voice ends it with one end on `act/progress` that names the decision, and a claim at `skill`,
        // the lamp's own line at an opening, or at `person` for what a person asked to be told of,
        // on the host's clock as every claim.
        let (now, clock_id) = self.clock();
        let claim = Claim {
            source: "pai-mind".to_owned(),
            priority: if matches!(
                to,
                SaidFor::Due { .. } | SaidFor::Ring(_) | SaidFor::SoundOnly
            ) {
                Priority::Person
            } else {
                Priority::Skill
            },
            clock_id,
            until_us: now.saturating_add(CLAIM_US),
        };
        let mut asked = json!({"skill": SAY_SKILL, "text": text, "exact": true, "answers": to.line().is_some(),
            "expires_in_ms": SAY_EXPIRES_MS, "start_before_us": start_before_us,
            "cause": cause, "claim": claim});
        // In pieces, as an answer goes: a result put into one was refused for its length, each time it was asked.
        let mut pieces = Vec::new().into_iter();
        if let SaidFor::Due { asks, .. } = to {
            pieces = whole_talk(call_id, text, marks, asks).into_iter();
            asked = json!(pieces.next());
            // The voice lets an answer go first by this (Arena on #12992: left out, it didn't).
            asked["answers"] = json!(false);
            asked["start_before_us"] = json!(start_before_us);
            asked["cause"] = json!(cause);
            asked["claim"] = json!(claim);
        } else if !marks.is_empty() {
            asked["marks"] = json!(marks);
        }
        if let Some(line) = to.line() {
            asked["answers_line"] = json!(line);
        }
        if to == SaidFor::SoundOnly {
            // An older speaker refuses this form. Never give it words it could read aloud.
            asked = json!({"cause": cause, "claim": claim, "answers": false,
                           "expires_in_ms": SAY_EXPIRES_MS, "start_before_us": start_before_us});
        }
        if matches!(
            to,
            SaidFor::Due { rings: true, .. } | SaidFor::Ring(_) | SaidFor::SoundOnly
        ) {
            asked[ActRequest::RINGS] = json!(true);
        }
        if let Some(ring) = to.ring() {
            asked[Ring::ARG] = json!(ring);
        }
        if to == SaidFor::Danger {
            asked[ActRequest::WARNS] = json!(true);
        }
        if to == SaidFor::Hello {
            asked[ActRequest::BESIDE_TALK] = json!(true);
        }
        let goal = self.ask_voice(call_id, &asked, within)?;
        for piece in pieces {
            let its = format!("{call_id}-{}", piece.n);
            if let Err(why) = self.ask_voice(&its, &json!(piece), within) {
                // The voice has the first of it, whose end tells how much was heard. No more of it comes.
                eprintln!("pai-mind: {its}: the voice didn't take it: {why}");
                self.unsay(call_id, &goal);
                break;
            }
        }
        Ok(goal)
    }

    fn say_piece(
        &self,
        call_id: &str,
        cause: &str,
        piece: &pai_msgs::TalkPiece,
        answers: &str,
        may_tell: &[String],
    ) -> Result<(), String> {
        let mut asked = talk_request(call_id, ActionKind::Talk, "answer");
        asked.cause = Some(cause.to_owned());
        if piece.n == 1 {
            // On the voice's own host clock, which the voice judges it by, whatever clock the mind
            // runs on.
            let by = pai_bus::monotonic_us().saturating_add(ANSWER_START_WITHIN_US);
            asked.action.answers = Some(answers.to_owned());
            (asked.action.args).insert(ActRequest::BEGINS_BY.to_owned(), json!(by));
            if !may_tell.is_empty() {
                (asked.action.args).insert(ActRequest::MAY_TELL.to_owned(), json!(may_tell));
                // More names than an ask may carry: it goes without them.
                if asked.action.check().is_err() {
                    asked.action.args.remove(ActRequest::MAY_TELL);
                }
            }
        }
        asked.piece = Some(piece.clone());
        let reply = self.ask_talk(&asked)?;
        if reply.turn == "refused" {
            return Err(reply.why.unwrap_or_else(|| "refused".to_owned()));
        }
        Ok(())
    }

    fn take_back(&self, call_id: &str) {
        let asked = talk_request(&format!("{call_id}-stop"), ActionKind::Withdraw, call_id);
        match self.ask_talk(&asked) {
            // `over`: it ended meanwhile, and its outcome says how.
            Ok(reply) if reply.turn != "refused" || reply.why.as_deref() == Some("over") => {}
            Ok(reply) => eprintln!(
                "pai-mind: {call_id}: not taken back: {}",
                reply.why.as_deref().unwrap_or("refused")
            ),
            Err(why) => eprintln!("pai-mind: {call_id}: not taken back: {why}"),
        }
    }

    fn unsay(&self, call_id: &str, goal: &str) {
        let Ok(mut voice) = self.voice.lock() else {
            return;
        };
        // The client that asked is gone after a call that failed, and the words may be said all the same.
        let taken_back = (self.asks_voice(&mut voice))
            .and_then(|client| client.cancel(&format!("{call_id}-stop"), goal, ASK_LIMIT));
        if let Err(error) = taken_back {
            eprintln!("pai-mind: the voice may still say words taken back: {error}");
        }
    }

    fn outcome(&self, ask: &str, until: Instant) -> Option<RobotOutcome> {
        self.outcomes.wait(ask, until)
    }

    fn skills_writer(&self) -> Option<String> {
        self.bus
            .publishers(pai_msgs::SkillsChanged::TOPIC)
            .ok()?
            .into_iter()
            .find(|writer| writer.name == "skills")
            .map(|writer| writer.boot)
    }

    fn has_begun(&self, ask: &str) -> bool {
        self.outcomes.has_begun(ask)
    }

    fn named(&self, ask: &str) -> Option<String> {
        self.outcomes.named(ask)
    }

    fn cut(&self, decisions: &[String]) -> Option<String> {
        self.outcomes.cut_of(decisions)
    }

    fn settings(&self) -> Vec<Value> {
        settings()
    }

    fn skills(&self) -> Value {
        skills_file(&self.skills).unwrap_or(Value::Null)
    }

    fn apps(&self) -> Option<&dyn crate::app_tools::Apps> {
        Some(&self.apps)
    }
}

/// The most of `pai-skills`' `tools.json` read.
pub const MOST_SKILLS_BYTES: u64 = 65_536;

/// `pai-skills`' own folder on a lamp (its unit's `RuntimeDirectory`), which holds its `tools.json`.
pub const SKILLS_FOLDER: &str = "/run/pai-skills";

/// `folder`'s `tools.json`: one regular file, never through a link. None when it isn't there or
/// isn't that.
fn skills_file(folder: &Path) -> Option<Value> {
    let folder = pai_bus::files::dir(folder).ok()?;
    let bytes = pai_bus::files::read_regular_at(&folder, "tools.json".as_ref(), MOST_SKILLS_BYTES)
        .ok()??;
    if bytes.len() as u64 > MOST_SKILLS_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// What the model is told of a value that only the person may set (`pai_msgs::Setting::in_app`).
pub const IN_THE_APP: &str = "nothing changed: only the person can do that, in the app";

/// Every setting the model may ask for, in the `tools.json` shape: the one tool for the lamp's own
/// settings (`pai_msgs::SETTINGS`), a person's own face, the light's (`pai-light`), then the timers'
/// and reminders' (`pai-schedule`): a timer is a function of its own, never a skill (the main test
/// lamp's A/B, 20 Dec).
pub fn settings() -> Vec<Value> {
    let light = pai_ipc::settled::catalog_file(&pai_light::jobs::catalog());
    let mut settings = vec![json!({
        "name": SET_SETTING,
        "description": pai_msgs::Setting::description(),
        "parameters": pai_msgs::Setting::parameters(),
    })];
    settings.extend(
        [REMEMBER_FACE, FORGET_FACE, KEEP_PHOTO_FACE]
            .into_iter()
            .filter_map(pai_msgs::RobotTool::named)
            .filter_map(|tool| {
                let talk = pai_msgs::ToolCaller::Talk;
                Some(json!({"name": tool.name, "description": tool.line(talk)?,
                            "parameters": tool.inputs(talk)?}))
            }),
    );
    settings.extend(
        serde_json::from_str::<Value>(&light)
            .ok()
            .and_then(|catalog| catalog["tools"].as_array().cloned())
            .unwrap_or_default(),
    );
    settings.extend(pai_schedule::tools::catalog().iter().map(|function| {
        let told = json!(function);
        match function.name == SET_REMINDER {
            true => or_for_an_occasion(told),
            false => told,
        }
    }));
    settings
}
