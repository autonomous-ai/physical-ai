//! What a pause holds (piece F of #12464's plan): a person who says "wait" over the lamp's words
//! has not had enough of them, as one who says "stop" has.
//!
//! - The mind keeps the words of its last answer, while it says them and after ([`Held::telling`]).
//! - `pai-call` judges the "wait" (`call/verdict`, `kind: "pause"`); the voice cuts the speech, and
//!   tells how much was heard with the next line it hands over ([`crate::Line::cut`]).
//! - The "wait" itself never comes here, nor does a "stop": the voice hands over only a line
//!   `pai-call` settled as called (contract 0.114).
//! - The next line is given what was heard and what was not ([`Held::for_the_next`]), and the model answers what
//!   is said now. No word list decides anything here.
//! - An answer that was written to its end is kept past that line, whatever was said meanwhile, and beside each line
//!   it is asked whether they want its rest now ([`crate::rest`]). The mind says it as it was written
//!   ([`Held::rest`]), so it is known when it has been said, and it is let go by that. Told the rest once,
//!   and a question in between, "go on" went on from elsewhere 29 times of 54; told it always, the model
//!   told the same rest twice, 10 of 16 (Builder 4's count on #12964, 26 Dec).
//! - Words that are no "wait" cut an answer too ("Fine.", "go on", a question). Their line is given
//!   the same, with how long ago the answer began: not told where a story stopped, the model could
//!   only begin it again.
//!
//! A stop after the pause lets it go, and so does [`KEPT_FOR`]. The words stay in this process: on
//! no topic, and in no log.
use crate::marks::{Bit, Marked};
use crate::model::Call;
use crate::rest::Rest;
use crate::{CutHeard, EarlierLine, Line, LineKept, LineWas, Sayer};
use pai_msgs::{
    CallKind, CallVerdict, CalledWhy, GateMaySay, GateStop, HearingLine, OverWhat, StopBy,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The longest a paused answer is kept to be gone on with.
pub const KEPT_FOR: Duration = Duration::from_secs(10 * 60);
/// The last pause or stop `pai-call` judged, and when it came here.
#[derive(Debug, Clone)]
pub struct Judged {
    pub kind: CallKind,
    pub at: Instant,
    /// The ask by which the gate ended what ran, for a "wait" (contract 0.346).
    pub wait: Option<String>,
}

/// Whom a line was said to, as its settled `call/verdict` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaidTo {
    /// The lamp, and it is answered.
    TheLamp,
    /// The lamp, as a stop or a "wait": it gets no answer, and ends the one it was said over.
    ToHalt,
    /// Somebody else, or nobody.
    Others,
}

impl SaidTo {
    fn of(settled: &CallVerdict) -> Option<Self> {
        Some(match settled.to_the_lamp()? {
            true if settled.called.open => Self::TheLamp,
            true => Self::ToHalt,
            false => Self::Others,
        })
    }
}

/// The newest pause or stop, and whom the newest lines were said to, kept by the thread that reads `call/verdict`.
#[derive(Default)]
pub struct Calls {
    last: Mutex<Option<Judged>>,
    /// The newest settled lines by their ids, newest last.
    settled: Mutex<VecDeque<(String, SaidTo)>>,
    /// The gate's ask for the last "wait".
    wait: Mutex<Option<String>>,
    /// When the person last meant the lamp to stop ([`Calls::stopped_us`]): 0 before any.
    stopped_us: AtomicU64,
    /// When a person last asked for quiet ([`Calls::shut_us`]): 0 before any.
    shut_us: AtomicU64,
}

impl Calls {
    /// `verdict`, come now. Of a pause or a stop a settled one repeats what was said before it.
    pub fn keep(&self, verdict: &CallVerdict) {
        if matches!(verdict.kind, Some(CallKind::Pause | CallKind::Stop)) {
            // When it began to be said, not when that was known: a line begun meanwhile comes after.
            let waited_us = u64::from(verdict.waited_ms) * 1_000;
            let began_us = verdict.at_us.saturating_sub(waited_us);
            self.stopped_us.fetch_max(began_us, Ordering::SeqCst);
        }
        if let Some(to) = SaidTo::of(verdict) {
            if let Ok(mut settled) = self.settled.lock() {
                settled.push_back((verdict.line.clone(), to));
                while settled.len() > crate::LINES_KEPT {
                    settled.pop_front();
                }
            }
            return;
        }
        if let Some(kind @ (CallKind::Pause | CallKind::Stop)) = verdict.kind
            && let Ok(mut last) = self.last.lock()
        {
            *last = Some(Judged {
                kind,
                at: Instant::now(),
                wait: None,
            });
        }
    }

    /// Whom `line` was said to: none before that is settled.
    pub fn said_to(&self, line: &str) -> Option<SaidTo> {
        let settled = self.settled.lock().ok()?;
        let mut newest = settled.iter().rev();
        newest.find(|(of, _)| of == line).map(|(_, to)| *to)
    }

    pub fn last(&self) -> Option<Judged> {
        let mut last = self.last.lock().ok()?.clone()?;
        if last.kind == CallKind::Pause {
            last.wait = self.wait.lock().ok()?.clone();
        }
        Some(last)
    }

    /// `stop`, as the gate took it: a press, or one said, which `pai-call` or the talker's own model
    /// found in the words. Only the gate tells of the last, so what a said stop ends ends here too.
    pub fn keep_stop(&self, stop: &GateStop) {
        self.stopped_us.fetch_max(stop.said(), Ordering::SeqCst);
        let ago = Duration::from_micros(crate::clock::now_us().saturating_sub(stop.said()));
        if stop.by == StopBy::Said
            && let Some(at) = Instant::now().checked_sub(ago)
            && let Ok(mut last) = self.last.lock()
            && last.as_ref().is_none_or(|last| last.at < at)
        {
            *last = Some(Judged {
                kind: CallKind::Stop,
                at,
                wait: None,
            });
        }
        if stop.by == StopBy::Wait
            && let Ok(mut wait) = self.wait.lock()
        {
            *wait = Some(stop.id.clone());
        }
    }

    /// When the person last pressed stop, or began to say stop or "wait", on the lamp's one clock: 0
    /// before any. `pai-call` says one once its words are read: "Hey Lamp" itself can sound like one.
    pub fn stopped_us(&self) -> u64 {
        self.stopped_us.load(Ordering::SeqCst)
    }

    /// `may`, as the gate says it on each change and twice a second: it has when a person asked for less
    /// to be said, and has none where the microphones shut by a fault or as the gate begins again.
    pub fn keep_may_say(&self, may: &GateMaySay) {
        if let Some(asked_us) = may.ends_before_us {
            self.shut_us.fetch_max(asked_us, Ordering::SeqCst);
        }
    }

    /// When a person last asked for quiet, by a mute, the slide or sleep, on the lamp's one clock: 0
    /// before any.
    pub fn shut_us(&self) -> u64 {
        self.shut_us.load(Ordering::SeqCst)
    }
}

/// Whom an answer is for: who said its line, as they were seen then, and whether that was somebody in need.
#[derive(Clone, Debug, Default)]
pub struct Whose {
    pub by: Sayer,
    pub care: bool,
}

/// Somebody's words of need: the line they were last said in, and by whom, as they were seen then.
#[derive(Clone, Debug)]
struct Need {
    line: String,
    by: Sayer,
    at: Instant,
}

impl Need {
    /// It ends as the need itself does ([`pai_care::HOLD`]).
    fn is_over(&self) -> bool {
        self.at.elapsed() >= pai_care::HOLD
    }
}

/// Who says the line a note is for, in the world as it is then.
pub struct Speaks<'a> {
    pub by: Sayer,
    pub world: Option<&'a Value>,
    /// Everybody here may hear every word (`PAI_PRIVATE_ROOM`).
    pub private_room: bool,
    /// Among what is kept are words that only their own tool may give again, a sign-in's code: then none are told.
    pub secret: bool,
}

impl<'a> Speaks<'a> {
    pub fn of(line: &Line, world: Option<&'a Value>, private_room: bool) -> Self {
        let by = Sayer::seen(line.face.as_deref(), world);
        Self {
            by,
            world,
            private_room,
            secret: false,
        }
    }

    /// Whether somebody came in since `told` began, before whom its rest waits.
    fn somebody_came(&self, told: &Telling) -> bool {
        let came = crate::rest::somebody_came(&told.whose.by, told.began.elapsed(), self.world);
        came && !self.private_room
    }

    /// Whether they are the one `whose` answer it was; none when nobody can tell.
    fn is(&self, whose: &Whose) -> Option<bool> {
        whose.by.is(&self.by, self.world)
    }
}

/// The last answer, as far as the model has written it.
#[derive(Clone)]
pub struct Telling {
    line: String,
    /// What was said to it; of one that went on with another, what that one was said to.
    about: String,
    whose: Whose,
    decision: String,
    words: String,
    began: Instant,
    /// The same on the lamp's one clock, as a forget is told.
    began_us: u64,
    /// The person cut it, by the voice's outcome or its next line.
    cut: bool,
    /// How many of its characters were heard, spaces left out, once the voice said.
    heard: Option<u32>,
    /// It is written to its end.
    whole: bool,
    /// The voice has said it to its end.
    said: bool,
    /// The ask that told them what their agent brought, where it is the rest of that ([`Held::keep`]).
    job: Option<String>,
    /// Its marks, each with how many of its characters come before it.
    marks: Vec<(usize, Marked)>,
}

/// An answer cut in the middle, until its rest was heard.
#[derive(Clone)]
struct Paused {
    told: Telling,
    /// Where its rest begins, in bytes: with the sentence it was cut in, as the voice begins one once more.
    from: usize,
    /// When they said "wait", or the line after the cut came.
    at: Instant,
    /// When a line came after it.
    at_us: u64,
    /// The line answered now was told of it, so its answer may go on with it.
    offered: bool,
    /// It is what the line answered now cut, or came right after: nothing else was said since.
    just_cut: bool,
    /// They told it to wait there, and so mean to come back to it. Who only spoke over it has said nothing of the kind.
    waited: bool,
    /// What the lamp asked them in an answer before it, and whether no line has come since ([`Held::asked_them`]).
    asked: Option<(AskedThem, bool)>,
    /// The line whose answer has said it, as it was written, until the voice tells how that ended ([`Held::said`]).
    by: Option<String>,
}

impl Paused {
    /// None where there is no rest to say as it was written: it was still being written, was heard to its end, or
    /// nobody told how much was heard.
    fn of(told: Telling, at: Instant, waited: bool) -> Option<Self> {
        // One nobody heard any of is answered anew, with the line that came over it ([`Held::unheard`]).
        if !waited && told.heard == Some(0) {
            return None;
        }
        let from = goes_on_from(&told.words, told.heard.filter(|_| told.whole)?)?;
        let at_us = crate::clock::now_us();
        Some(Self {
            told,
            from,
            at,
            at_us,
            offered: true,
            just_cut: true,
            waited,
            asked: None,
            by: None,
        })
    }

    /// Whether whoever `speaks`, after a line in between, is told of it. It isn't another's to hear, and what was
    /// said to somebody in need is offered on to them alone.
    fn is_for(&self, speaks: &Speaks<'_>) -> bool {
        speaks.is(&self.told.whose).unwrap_or(!self.told.whose.care)
    }

    /// Its rest, and each mark where it stood. The feeling that held where it was cut goes before it: a feeling lasts up
    /// to the next one, and the voice begins anew (contract 0.337). What else stood in the words they heard was done with them,
    /// and isn't done twice.
    fn rest(&self) -> Vec<Bit> {
        let mut bits = Vec::new();
        let unheard = split(&self.told.words, self.told.heard.unwrap_or(0)).1;
        let cut = self.told.words.trim_end().len() - unheard.len();
        let mut at = self.from;
        let place = |chars: usize| {
            let mut places = self.told.words.char_indices().map(|(place, _)| place);
            places.nth(chars).unwrap_or(self.told.words.len())
        };
        let mut feelings = (self.told.marks.iter())
            .filter(|(chars, mark)| matches!(mark, Marked::Feel(_)) && place(*chars) <= self.from);
        // One that begins just there stands among its marks already.
        let held = feelings
            .next_back()
            .filter(|(chars, _)| place(*chars) < self.from);
        bits.extend(
            (held.map(|(_, mark)| mark))
                .filter(|mark| mark.felt().is_some())
                .map(|mark| Bit::Mark(mark.clone())),
        );
        for (chars, mark) in &self.told.marks {
            let place = place(*chars);
            let done = place < cut && !matches!(mark, Marked::Feel(_));
            if place < self.from || done {
                continue;
            }
            if place > at {
                bits.push(Bit::Text(self.told.words[at..place].to_owned()));
                at = place;
            }
            bits.push(Bit::Mark(mark.clone()));
        }
        bits.push(Bit::Text(self.told.words[at..].to_owned()));
        bits
    }

    /// What the line right after a "wait" is told of it.
    fn note(&self) -> String {
        let was = was(&self.told.words, self.told.heard);
        format!(
            "(For you to know: somebody told you to wait in the middle of what you were saying, so you stopped. {was}{IS_KEPT} \
What they say now may be about something else, and then answer that.)"
        )
    }
}

/// They wanted something before the rest, and the lamp's answer to that asked them something back: the rest waits for what they say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedThem {
    pub wanted: String,
    pub asked: String,
}

/// An act of the lamp's own library that a "wait" ended.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ended {
    act: String,
    /// The gate's ask that ended it.
    wait: String,
    /// It was gone on with.
    again: bool,
}

/// The lamp's last words before `line`, which its answer may say as they were.
struct OnceMore {
    line: String,
    words: String,
    /// They came from a picture.
    pictured: bool,
    told_us: u64,
}

/// The act that the "wait" `last` ended, by its end in `world/state`'s `happened`, which names the ask that ended it.
pub fn act_ended(
    world: Option<&serde_json::Value>,
    last: Option<&Judged>,
    acts: &pai_msgs::ActLibrary,
) -> Option<String> {
    let wait = last?.wait.as_deref()?;
    let list = pai_msgs::WorldHappened::deserialize(world?.get("happened")?).ok()?;
    let mut ended = list.entries.iter().rev().filter_map(|one| {
        let went = one.went.as_ref()?;
        let by_it = went.outcome == pai_msgs::Went::Cut && went.by_ask.as_deref() == Some(wait);
        went.what.strip_prefix("act.").filter(|_| by_it)
    });
    let known = |name: &&str| acts.acts.iter().any(|act| act.name == **name);
    ended.find(known).map(str::to_owned)
}

/// A line answered, and nobody heard any of it: it waits for its answer still.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StillOpen {
    pub line: String,
    /// Its own words, even when several lines shared the answer.
    pub words: String,
    /// It waits beside the newest line too, and is told there: its words aren't here.
    pub waits: bool,
    pub by: Sayer,
    /// Whether the one who speaks now said it; none when nobody can tell.
    pub theirs: Option<bool>,
    /// When the line ended. `at_us` is when its answer began.
    pub ended_us: Option<u64>,
    pub at_us: u64,
    /// What was asked for it already ([`asked_for`]).
    pub asked_for: String,
    /// It was said in need: its answer is a care turn, whichever line it is given with.
    pub care: bool,
}

/// What is known of an act by its actor's word, once the answer that asked for it is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    /// Let go before it began, and why.
    NeverBegan(String),
    /// It began, or was done.
    Began,
}

/// An act an answer asked for.
struct Called {
    /// The model's id of the call.
    id: String,
    /// The id its actor is asked under, which its end names (`act/progress`).
    ask: String,
    /// The call, as the model wrote it.
    act: String,
    /// Why it was not done, once its actor said so.
    not_done: Option<String>,
    /// What its actor answered in words, when it was not done: what is still wanted of the person.
    answer: Option<String>,
    at: Instant,
    /// The line it was first asked in, where that is an older one ([`Held::first_asked_in`]).
    first_in: Option<String>,
}

impl Called {
    /// The function it calls.
    fn name(&self) -> &str {
        self.act.split(' ').next().unwrap_or_default()
    }

    /// Whether it does something that would be done twice if it were asked again.
    fn is_a_deed(&self) -> bool {
        let args = self.act.split_once(' ').map_or("", |(_, args)| args);
        !crate::acts::is_harmless_twice(&Call {
            id: self.id.clone(),
            name: self.name().to_owned(),
            args: serde_json::from_str(args).unwrap_or_default(),
        })
    }
}

/// A line answered, and what was asked for it.
struct Asked {
    line: String,
    whose: Whose,
    /// The person's own words.
    words: String,
    ended_us: Option<u64>,
    /// The lines before it that the same answer is to, each with its speaker, the oldest first.
    beside: Vec<LineKept>,
    began: Instant,
    /// The same on the bus's clock, which a forget is told by.
    at_us: u64,
    /// The acts its answer asked for.
    acts: Vec<Called>,
    /// The voice said that nobody heard any of its answer.
    unheard: bool,
}

impl Asked {
    /// Whether whoever said this is known to be another than who said `newer`.
    fn is_anothers(&self, newer: &Self) -> bool {
        self.whose.by.is(&newer.whose.by, None) == Some(false)
    }
}

/// The lines [`Held::answering`] keeps: the one answered now, and the few before it.
const ASKED_KEPT: usize = 4;

/// The lines answered from a picture that are kept: as many as `world/state` keeps of what was said.
const PICTURED_KEPT: usize = 128;

/// Before a skill's name, as `pai-skills` writes whose a line is, and as it stands among what a line was said for.
pub(crate) const A_SKILLS: &str = "skill:";

/// A timer or a reminder that an answer set, by its number on the world's list of what is still to come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rings {
    timer: bool,
    id: u64,
}

impl Rings {
    fn of(call: &Call, result: &Value) -> Option<Self> {
        use pai_schedule::tools;
        let sets = tools::is_tool(&call.name)
            && tools::changes(&call.name)
            && !crate::acts::takes_away(&call.name);
        let id = result["result"]["id"].as_u64()?;
        (sets && result["ok"] == true).then_some(Self {
            timer: ["set_timer", tools::CHANGE_TIMER].contains(&call.name.as_str()),
            id,
        })
    }

    /// That it isn't set any more, where `world` says so. What has come due and waits to be said is on no list either, and is still to
    /// ring: while something is due nothing is told, nor where the list isn't whole.
    fn gone(self, world: &Value) -> Option<&'static str> {
        if crate::timers::due(world, crate::timers::To::Room).is_some() {
            return None;
        }
        let ahead = crate::timers::of(world)?;
        let gone = ahead.more == 0 && ahead.items.iter().all(|item| item.id != self.id);
        gone.then_some(match self.timer {
            true => " The timer it had set there isn't set any more.",
            false => " The reminder it had set there isn't set any more.",
        })
    }
}

/// One thing an answer set, changed or ended.
#[derive(Clone, Debug)]
pub(crate) struct Deed {
    /// The line it was done for, and when that was said.
    pub line: String,
    pub said_us: u64,
    pub at_us: u64,
    /// The id its actor was asked under.
    pub ask: String,
    /// Who said that line, and their words.
    pub by: Sayer,
    pub words: String,
    /// As the model asked it, and what came of it.
    pub call: Call,
    pub result: Value,
    /// The part actually heard of this refusal's answer, until its receipt
    /// catches up. It expires and is forgotten with the call.
    pub correction: Option<(u64, String, bool)>,
}

/// What an answer thought back to ([`crate::remembered::RECALL`]), for the line right after it alone: "Shall I go on?",
/// "Yes, please", and the day was gone, so 10 of 10 answers made the rest of it up (Qwen, 27 Dec).
#[derive(Clone, Debug)]
pub(crate) struct ThoughtBack {
    /// The line it was asked for, and with it each line it was kept back at, as nobody could tell whose that one was:
    /// they look at the lamp, say it again, and it is still there.
    pub lines: Vec<String>,
    /// When the first of them was said.
    pub said_us: u64,
    /// Whose memory it was, by memory's id: theirs beside what everybody may hear. None for the latter alone.
    pub of: Option<String>,
    /// As the model asked it, and what came of it.
    pub args: Value,
    pub result: Value,
    /// The kept things it told, by memory's number.
    pub kept: Vec<(u64, String)>,
}

/// Told behind the last exchange, where nobody can tell that the line after it is of the one whose own was thought back
/// to. With nothing said of it the rest was made up, 10 of 10; as the call's answer, before the lamp's own last words, 5
/// of 10; behind them 3 of 10 (Qwen, 27 Dec).
const NOT_KNOWN: &str = "What your memory brought for your last answer: it is one person's own, and you can't tell who \
says this line, so it isn't here. If they want more of it, tell them that, and ask them to look at you and say it again.";
/// The same where the lamp knows that it is somebody else who speaks.
const ANOTHERS: &str = "What your memory brought for your last answer: it is another person's own, so it isn't here. If the \
one speaking now wants more of it, tell them that.";

impl ThoughtBack {
    fn is_for(&self, person: Option<&str>) -> bool {
        self.of.is_none() || self.of.as_deref() == person
    }

    /// The call as it stands beside the last exchange, for `person`'s line. What is one person's own is told nobody
    /// else, nor somebody nobody knows, and not what was asked for either: then why it isn't there.
    pub(crate) fn told_to(self, person: Option<&str>) -> Result<Told, &'static str> {
        if !self.is_for(person) {
            return Err(person.map_or(NOT_KNOWN, |_| ANOTHERS));
        }
        let call = Call {
            id: String::new(),
            name: crate::remembered::RECALL.into(),
            args: self.args,
        };
        Ok((call, self.result, self.kept))
    }
}

/// A call, what came of it, and the kept things it told, by memory's number.
type Told = (Call, Value, Vec<(u64, String)>);

/// What a skill has the lamp say: the talk or the decision, whose it is, since when, and why the thinking picked it
/// then, in its own words. Told for the wording alone, "why are you asking me that?" got "I just wanted to check on you".
#[derive(Clone)]
struct ASkills {
    id: String,
    skill: String,
    why: Option<Why>,
    at_us: u64,
}

/// Why it was picked, and the newest forget the thinking knew of as it said so: what was let go since may be in it.
#[derive(Clone)]
pub(crate) struct Why {
    pub words: String,
    pub forgot_us: u64,
}

/// The last answer, and the last lines answered.
#[derive(Default)]
pub struct Held {
    /// The lines whose answers took a picture, each with when it was said.
    pictured: Mutex<VecDeque<(String, u64)>>,
    /// The talks and the decisions on them that are a skill's line.
    skills: Mutex<VecDeque<ASkills>>,
    /// What the last answers set, changed or ended, the newest last: as many as lines are told ([`crate::OWN_MOST`]).
    did: Mutex<VecDeque<Deed>>,
    /// What each answer of the last [`KEPT_FOR`] set that rings, by its line and its number: as long as a rest of it may be kept.
    rings: Mutex<Vec<(Instant, String, Rings)>>,
    /// What the answer to the newest line that asked its memory thought back to.
    thought: Mutex<Vec<ThoughtBack>>,
    /// How many calls the answers made that are kept so ([`Self::did`]), of all lines.
    calls: std::sync::atomic::AtomicU64,
    /// The line whose look back ([`crate::undone`]) goes on, or was ended before it had an answer, when it was said, and
    /// whether its answer had called anything: what its words promised may still be undone.
    open: Mutex<Option<(String, u64, bool)>>,
    telling: Mutex<Option<Telling>>,
    /// What was cut before the last answer, or cut of that one, once a line came after it. The oldest first.
    paused: Mutex<Vec<Paused>>,
    /// The jobs whose rest was let go of after [`KEPT_FOR`], until each is owed again ([`Held::rest_is`]).
    unwanted: Mutex<Vec<String>>,
    /// The act the last "wait" ended.
    ended: Mutex<Option<Ended>>,
    asked: Mutex<VecDeque<Asked>>,
    need: Mutex<Option<Need>>,
    /// The last words of the lamp's for each line answered lately. Bound to the line, as an answer begun for a newer one
    /// has others.
    again: Mutex<VecDeque<OnceMore>>,
}

impl Held {
    /// Whether somebody else than the one in need is known to be there: beside them in view, or as whoever said one of
    /// the last lines. Not when `world` has the one in need alone, nor where nobody can tell.
    pub fn another_is_there(&self, world: Option<&Value>) -> bool {
        let people = world.and_then(|world| world["people"].as_array());
        if people.is_some_and(|people| people.len() > 1) {
            return true;
        }
        let Some(need) = self.in_need() else {
            return false;
        };
        let alone = need.by.is(&Sayer::alone(world), world) == Some(true);
        let others = |one: &Asked| need.by.is(&one.whose.by, world) == Some(false);
        !alone && (self.asked.lock()).is_ok_and(|asked| asked.iter().any(others))
    }

    /// Whether `line` is known to be somebody else's than who is in need.
    pub fn is_anothers(&self, line: &str, world: Option<&Value>) -> bool {
        let need = self.in_need();
        need.is_some_and(|need| need.by.is(&self.whose(line).0.by, world) == Some(false))
    }

    /// Whether every line answered since `line` is known to be somebody else's than who is in need, or with nobody
    /// known to be, than who said that one.
    pub fn only_others_since(&self, line: &str, world: Option<&Value>) -> bool {
        let need = self.in_need().map(|need| need.by);
        let by = need.unwrap_or_else(|| self.whose(line).0.by);
        self.asked.lock().is_ok_and(|asked| {
            let mut since = asked.iter().rev().take_while(|one| one.line != line);
            since.all(|one| by.is(&one.whose.by, world) == Some(false))
        })
    }

    /// `line`, by whoever was seen as `by`, has words of need. `sure`: by the words themselves. Else it only belongs
    /// to such a talk ("who can I call?"), which another may ask too: it tells who is in need when nobody else is known to be.
    /// Words of need from somebody nobody saw may be anybody's: then nobody can say who it is, whoever it was before.
    pub fn needs(&self, line: &str, by: &Sayer, sure: bool) {
        if let Ok(mut need) = self.need.lock()
            && (sure || need.as_ref().is_none_or(Need::is_over))
        {
            *need = by.face.is_some().then(|| Need {
                line: line.to_owned(),
                by: by.clone(),
                at: Instant::now(),
            });
        }
    }

    /// Whether the words of need were in one of `lines`.
    pub fn answers_the_need(&self, lines: &[String]) -> bool {
        (self.in_need()).is_some_and(|need| lines.contains(&need.line))
    }

    fn in_need(&self) -> Option<Need> {
        let need = self.need.lock().ok()?;
        need.clone().filter(|need| !need.is_over())
    }

    /// The newest line and those before it have one answer. Each keeps its own speaker and end.
    pub(super) fn answering(&self, newest: LineKept, beside: Vec<LineKept>) {
        if let Ok(mut asked) = self.asked.lock() {
            while asked.len() >= ASKED_KEPT {
                asked.pop_front();
            }
            asked.push_back(Asked {
                line: newest.id,
                whose: Whose {
                    by: newest.by,
                    care: newest.care,
                },
                words: newest.words.trim().to_owned(),
                ended_us: newest.ended_us,
                beside,
                began: Instant::now(),
                at_us: newest.at_us,
                acts: Vec::new(),
                unheard: false,
            });
        }
    }

    /// The answer to `line` asks for `act` now, the model's call `id`, of its actor as `ask`.
    pub fn acted(&self, line: &str, (id, ask): (&str, String), act: String) {
        if let Ok(mut asked) = self.asked.lock()
            && let Some(asked) = asked.iter_mut().rev().find(|asked| asked.line == line)
        {
            asked.acts.push(Called {
                id: id.to_owned(),
                ask,
                act,
                not_done: None,
                answer: None,
                at: Instant::now(),
                first_in: None,
            });
        }
    }

    /// The line in which the act of the call `id`, asked in the answer to `line`, was asked for first: an older one, if
    /// `line` cut the answer to that or is answered together with it, and that asked for the same already. It was theirs
    /// then and is one ask still, so whoever does it can tell that it is done. "Remind me in two minutes" was set again as
    /// "2" came over its answer (the PM on #13006, 27 Dec). What somebody known to be another asked for stays theirs.
    pub fn first_asked_in(&self, line: &str, id: &str, cut: Option<&str>) -> String {
        let itself = || line.to_owned();
        let Ok(mut asked) = self.asked.lock() else {
            return itself();
        };
        let Some(now) = asked.iter().rposition(|asked| asked.line == line) else {
            return itself();
        };
        let Some(at) = asked[now].acts.iter().rposition(|act| act.id == id) else {
            return itself();
        };
        let act = &asked[now].acts[at];
        let before = (asked[now].beside.iter().map(|one| one.id.as_str())).chain(cut);
        let first = before.filter(|_| act.is_a_deed()).find_map(|older| {
            let older = asked.iter().rfind(|asked| asked.line == older)?;
            if older.is_anothers(&asked[now]) {
                return None;
            }
            let same = older.acts.iter().rfind(|one| {
                one.not_done.is_none() && crate::aloud::same_words(&one.act, &act.act)
            })?;
            Some(same.first_in.as_ref().unwrap_or(&older.line).clone())
        });
        asked[now].acts[at].first_in.clone_from(&first);
        first.unwrap_or_else(itself)
    }

    /// The act the answer to `line` asked for by the call `id` was not done, and `why`, with its
    /// actor's `answer` in words, if it gave one.
    pub fn not_done(&self, line: &str, id: &str, why: &str, answer: Option<&str>) {
        if let Ok(mut asked) = self.asked.lock()
            && let Some(act) = asked
                .iter_mut()
                .rev()
                .find(|asked| asked.line == line)
                .and_then(|asked| asked.acts.iter_mut().rev().find(|act| act.id == id))
        {
            act.not_done = Some(why.to_owned());
            act.answer = answer.map(str::to_owned);
        }
    }

    /// The acts their actors let go before they began, each with why, as `dropped` finds it by the id its
    /// actor was asked under: their ends come after the answer has gone on without them, and a dance
    /// that waited its turn and never began was told as one they had seen.
    ///
    /// And those kept as not done for want of an answer: their actor may have had them all the same, and an answer
    /// that was stopped is gone before its acts' ends are waited for. Their next line was told "not done: no_answer"
    /// of a timer that ran (Mirror PM, 27 Dec).
    pub fn now_known(&self, known: impl Fn(&str) -> Option<Known>) {
        if let Ok(mut asked) = self.asked.lock() {
            for act in asked.iter_mut().flat_map(|asked| &mut asked.acts) {
                let unanswered = act.not_done.as_deref() == Some(crate::outcomes::NO_ANSWER);
                if act.not_done.is_some() && !unanswered {
                    continue;
                }
                match known(&act.ask) {
                    Some(Known::NeverBegan(why)) => act.not_done = Some(why),
                    Some(Known::Began) => (act.not_done, act.answer) = (None, None),
                    None => {}
                }
            }
        }
    }

    /// Why each act of the answer to `line` is kept as not done.
    #[cfg(test)]
    pub(crate) fn not_done_of(&self, line: &str) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        let its = asked.iter().filter(|asked| asked.line == line);
        its.flat_map(|asked| asked.acts.iter().filter_map(|act| act.not_done.clone()))
            .collect()
    }

    /// What was told as not done yet ([`Held::not_done`]) is done now.
    pub fn done(&self, line: &str, id: &str) {
        if let Ok(mut asked) = self.asked.lock() {
            let of_line = asked.iter_mut().filter(|asked| asked.line == line);
            for act in of_line.flat_map(|asked| &mut asked.acts) {
                if act.id == id {
                    (act.not_done, act.answer) = (None, None);
                }
            }
        }
    }

    /// The calls whose actor answered in words that they weren't done, as the last lines have them,
    /// until the same function is called again: "They haven't told you their name. Ask for it" is
    /// still open when they say it, and told only what was said, the talker said "Got it!" and kept
    /// nothing (5 of 11, 25 Dec). Not those for the lines answered `now`, nor for one whose answer
    /// nobody heard, whose calls are told with it ([`Held::unheard`]).
    pub fn not_done_yet(&self, now: &[String]) -> Vec<crate::Own> {
        let Ok(asked) = self.asked.lock() else {
            return Vec::new();
        };
        let calls: Vec<(&Asked, &Called)> = asked
            .iter()
            .flat_map(|asked| asked.acts.iter().map(move |call| (asked, call)))
            .collect();
        let again = |at: usize| {
            let mut later = calls[at + 1..].iter();
            later.any(|(_, later)| later.name() == calls[at].1.name())
        };
        let open = (calls.iter().enumerate())
            .filter(|(at, (asked, _))| !asked.unheard && !now.contains(&asked.line) && !again(*at));
        open.filter_map(|(_, (_, call))| {
            let answer = call.answer.as_deref()?.replace(['\n', '\r'], " ");
            Some(crate::Own {
                ago: call.at.elapsed(),
                theirs: false,
                by: crate::Sayer::default(),
                text: format!("you called {}. Not done yet: {answer}", call.act),
                cut: false,
                as_is: true,
                of: Vec::new(),
                unheard: String::new(),
            })
        })
        .filter(|call| call.ago < crate::OWN_KEEPS)
        .collect()
    }

    /// Whether something was asked for `line` that would be done twice if it were asked again. Not a
    /// move or a read: a question it had only looked something up for was let go as done, and never
    /// answered (the main test lamp, 26 Dec 14:31).
    pub fn has_acted(&self, line: &str) -> bool {
        let asked = self.asked.lock();
        asked.is_ok_and(|asked| {
            let mut asked = asked.iter();
            asked.any(|asked| asked.line == line && asked.acts.iter().any(Called::is_a_deed))
        })
    }

    /// The moves asked for `line` and not refused, as the model wrote them. The line still wants its
    /// answer, and without this a dance they have seen was danced once more for it.
    pub fn moved_for(&self, line: &str) -> Option<String> {
        let asked = self.asked.lock().ok()?;
        moved(asked.iter().find(|asked| asked.line == line)?)
    }

    /// The voice's `cut`, as the next line comes: an answer nobody heard promised them nothing.
    pub fn told_unheard(&self, cut: Option<&CutHeard>) {
        if let Some(cut) = cut.filter(|cut| cut.unheard)
            && let Ok(mut asked) = self.asked.lock()
        {
            for asked in asked.iter_mut().filter(|asked| asked.line == cut.line) {
                asked.unheard = true;
            }
        }
    }

    /// Whether nobody heard any of the answer to `line` ([`Held::told_unheard`]).
    pub fn nobody_heard(&self, line: &str) -> bool {
        self.asked.lock().is_ok_and(|asked| {
            asked
                .iter()
                .any(|asked| asked.line == line && asked.unheard)
        })
    }

    /// The answer to `line`, said at `said_us`, has a picture before it.
    pub fn took_a_picture(&self, line: &str, said_us: u64) {
        if let Ok(mut pictured) = self.pictured.lock()
            && !pictured.iter().any(|(had, _)| had == line)
        {
            if pictured.len() == PICTURED_KEPT {
                pictured.pop_front();
            }
            pictured.push_back((line.to_owned(), said_us));
        }
    }

    /// The talk `id` is what `skill` has the lamp say, picked because of `why`.
    pub(crate) fn is_a_skills(&self, id: &str, skill: &str, why: Option<Why>, now_us: u64) {
        self.keep_a_skills(ASkills {
            id: id.to_owned(),
            skill: skill.to_owned(),
            why,
            at_us: now_us,
        });
    }

    fn keep_a_skills(&self, one: ASkills) {
        if let Ok(mut skills) = self.skills.lock() {
            skills.push_back(one);
            while skills.len() > crate::LINES_KEPT {
                skills.pop_front();
            }
        }
    }

    /// The decision `id` words the talk `talk`: its lines are the skill's whose that is.
    pub(crate) fn words_for(&self, id: &str, talk: &str) {
        let of = self
            .skills
            .lock()
            .ok()
            .and_then(|skills| skills.iter().rfind(|one| one.id == talk).cloned());
        if let Some(of) = of {
            self.keep_a_skills(ASkills {
                id: id.to_owned(),
                ..of
            });
        }
    }

    /// The skill that had the lamp say the line `of` these: worded here, or in its own fixed words
    /// ([`crate::bus_door`] keeps whose beside the line).
    pub(crate) fn skill_of(&self, of: &[String]) -> Option<String> {
        if let Some(skill) = of.iter().find_map(|one| one.strip_prefix(A_SKILLS)) {
            return Some(skill.to_owned());
        }
        Some(self.a_skills(of)?.skill)
    }

    /// Why the thinking had a skill say the line `of` these, where it said why.
    pub(crate) fn why_it_did(&self, of: &[String]) -> Option<String> {
        Some(self.a_skills(of)?.why?.words)
    }

    fn a_skills(&self, of: &[String]) -> Option<ASkills> {
        let skills = self.skills.lock().ok()?;
        let said_for = |id: &str| {
            let mut asks = of.iter().filter_map(|ask| ask.strip_prefix(id));
            asks.any(|rest| rest.starts_with("-s"))
        };
        skills.iter().rfind(|one| said_for(&one.id)).cloned()
    }

    /// Whether words of the lamp's for one of the lines `of` were said from a picture.
    pub fn from_a_picture(&self, of: &[String]) -> bool {
        self.pictured
            .lock()
            .is_ok_and(|pictured| pictured.iter().any(|(line, _)| of.contains(line)))
    }

    /// The answer to `line`, said at `said_us`, asked these too, each under its ask's id, and that came of them.
    pub(crate) fn did(&self, line: &str, said_us: u64, calls: Vec<(String, Call, Value)>) {
        let asked = self.asked.lock().ok().and_then(|asked| {
            let of = asked.iter().rfind(|asked| asked.line == line)?;
            Some((of.whose.by.clone(), of.words.clone()))
        });
        let (by, words) = asked.unwrap_or_default();
        let at_us = crate::clock::now_us();
        (self.calls).fetch_add(calls.len() as u64, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut rings) = self.rings.lock() {
            rings.retain(|(at, ..)| at.elapsed() <= KEPT_FOR);
            let new = calls
                .iter()
                .filter_map(|(_, call, result)| Rings::of(call, result));
            rings.extend(new.map(|new| (Instant::now(), line.to_owned(), new)));
        }
        if let Ok(mut did) = self.did.lock() {
            // One too many before, and called again now: this is what came of it. Kept both, of eleven cancelled two had no
            // place left. One that was refused stays, whatever comes after it.
            for (_, call, _) in &calls {
                if let Some(at) = did.iter().position(|deed| {
                    deed.line == line
                        && crate::acts::was_too_many(&deed.result)
                        && (&deed.call.name, &deed.call.args) == (&call.name, &call.args)
                }) {
                    did.remove(at);
                }
            }
            did.extend(calls.into_iter().map(|(ask, call, result)| Deed {
                line: line.to_owned(),
                said_us,
                at_us,
                ask,
                by: by.clone(),
                words: words.clone(),
                call,
                result,
                correction: None,
            }));
            let over = did.len().saturating_sub(crate::OWN_MOST);
            did.drain(..over);
        }
    }

    /// Whether what `call` asks for was done for a line said after `since_us`: they said it again. What was done for the same line
    /// is another part of it: of two reminders for five o'clock the first was set, and a stop came before the second.
    /// Unless it is the very same to the word: the talk calls a thing twice in one answer now and then, and it is done.
    pub(crate) fn done_since(&self, call: &Call, since_us: u64) -> bool {
        (self.did.lock()).is_ok_and(|did| {
            let mut since = did
                .iter()
                .filter(|deed| deed.at_us > since_us && deed.result["ok"] == true);
            since.any(|deed| match deed.said_us > since_us {
                true => crate::taken_back::is_the_same(&deed.call, call),
                false => deed.call.name == call.name && deed.call.args == call.args,
            })
        })
    }

    /// The task reader and the voice may finish in either order. Keep the
    /// voice's evidence on the exact calls that could need a second telling.
    pub(crate) fn heard_refusal(&self, line: &str, heard: &(u64, String, bool)) {
        if let Ok(mut did) = self.did.lock() {
            for deed in did.iter_mut().filter(|d| {
                d.line == line
                    && d.call.name == crate::tasks::START_TASK
                    && d.result["begun"] == false
                    && d.result["reported_separately"] == true
                    && d.result["state"] == "failed"
            }) {
                deed.correction = Some(heard.clone());
            }
        }
    }

    pub(crate) fn take_correction(&self, ask: &str, line: &str) -> Option<(u64, String, bool)> {
        let mut did = self.did.lock().ok()?;
        let deed = did.iter_mut().find(|d| d.ask == ask && d.line == line)?;
        deed.correction.take()
    }

    /// How many calls all answers made so far that are kept ([`Self::did`]).
    pub(crate) fn calls(&self) -> u64 {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A look back at the answer to `line`, said at `said_us`, begins, and it had `called` something or nothing. Until
    /// [`Self::looked_back`] it goes on, or was ended before it had an answer. One line at a time: a newer line's look
    /// comes after the one before has ended.
    pub(crate) fn looks_back(&self, line: &str, said_us: u64, called: bool) {
        if let Ok(mut open) = self.open.lock() {
            *open = Some((line.to_owned(), said_us, called));
        }
    }

    /// The look back at the answer to `line` had its answer.
    pub(crate) fn looked_back(&self, line: &str) {
        if let Ok(mut open) = self.open.lock() {
            open.take_if(|(had, ..)| had == line);
        }
    }

    /// Whether the answer to one of the lines `of` had called anything, where the look back at it is still open.
    pub(crate) fn is_open(&self, of: &[String]) -> Option<bool> {
        let open = self.open.lock().ok()?;
        (open.as_ref().filter(|(line, ..)| of.contains(line))).map(|(.., called)| *called)
    }

    /// What the last answers set, changed or ended, the newest last.
    pub(crate) fn deeds(&self) -> Vec<Deed> {
        let did = self.did.lock();
        did.map(|did| did.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Keep the ask identifier for matching a public outcome to its call.
    pub(crate) fn deeds_for<'a>(&self, lines: &'a [String]) -> impl Iterator<Item = Deed> + 'a {
        self.deeds()
            .into_iter()
            .filter(move |deed| lines.contains(&deed.line))
    }

    /// The answer to a line thought back to this. Only what goes with that line stays beside it, and what was asked twice
    /// for it, as its words grew, once.
    pub(crate) fn thought_back(&self, one: ThoughtBack) {
        if let Ok(mut thought) = self.thought.lock()
            && thought.iter().all(|kept| kept.said_us <= one.said_us)
        {
            let beside =
                |kept: &ThoughtBack| one.lines.iter().any(|line| kept.lines.contains(line));
            // The same asked for somebody else is another thing: a room's empty day never takes the place of theirs.
            let same = |kept: &ThoughtBack| kept.args == one.args && kept.of == one.of;
            thought.retain(|kept| beside(kept) && !same(kept));
            thought.push(one);
        }
    }

    /// What the answers to `lines` thought back to, for an answer to `line`, which `person` said. What isn't for them goes
    /// along to the line after this one.
    pub(crate) fn thought_back_for(
        &self,
        lines: &[String],
        line: &str,
        person: Option<&str>,
    ) -> Vec<ThoughtBack> {
        let Ok(mut thought) = self.thought.lock() else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for one in thought.iter_mut() {
            if !one.lines.iter().any(|of| lines.contains(of)) {
                continue;
            }
            all.push(one.clone());
            if !one.is_for(person) && !one.lines.iter().any(|of| of == line) {
                one.lines.push(line.to_owned());
            }
        }
        all
    }

    /// The answers to `lines` alone, each call with what came of it.
    pub(crate) fn did_for(&self, lines: &[String]) -> Vec<(Call, Value)> {
        self.deeds_for(lines)
            .map(|deed| (deed.call, deed.result))
            .collect()
    }

    /// The lines asked from before a forget, at `forgot_us`, go.
    pub fn forget_asked(&self, forgot_us: u64) {
        if let Ok(mut did) = self.did.lock() {
            did.retain(|deed| deed.said_us > forgot_us);
        }
        if let Ok(mut thought) = self.thought.lock() {
            thought.retain(|one| one.said_us > forgot_us);
        }
        if let Ok(mut open) = self.open.lock() {
            open.take_if(|(_, said_us, _)| *said_us <= forgot_us);
        }
        if let Ok(mut pictured) = self.pictured.lock() {
            pictured.retain(|(_, said_us)| *said_us > forgot_us);
        }
        if let Ok(mut skills) = self.skills.lock() {
            skills.retain(|one| one.at_us > forgot_us);
            // Its line came after the forget, its reason was thought before it.
            for one in skills.iter_mut() {
                one.why.take_if(|why| why.forgot_us < forgot_us);
            }
        }
        if let Ok(mut asked) = self.asked.lock() {
            asked.retain(|asked| asked.at_us > forgot_us);
        }
    }

    /// The line whose answer nobody heard any of, finished or not, with what was asked for it. So too each line
    /// just before that one whose answer nobody heard, as its own was then to see to them. None from before a stop.
    /// They stand in the talk as lines that still wait (`all_said`), each once: one that is among those that `wait`
    /// beside the newest is told there.
    ///
    /// Words in need of somebody known to be another are told to nobody else; the lamp turns to them by itself.
    pub fn unheard(
        &self,
        cut: &CutHeard,
        last: Option<&Judged>,
        speaks: &Speaks<'_>,
        wait: &[EarlierLine],
    ) -> Vec<StillOpen> {
        if !cut.unheard {
            return Vec::new();
        }
        let Ok(asked) = self.asked.lock() else {
            return Vec::new();
        };
        let Some(at) = asked.iter().rposition(|asked| asked.line == cut.line) else {
            return Vec::new();
        };
        let stopped = last.filter(|last| last.kind == CallKind::Stop);
        let first = (0..=at)
            .rev()
            .take_while(|&one| {
                (one == at || asked[one].unheard)
                    && stopped.is_none_or(|stop| stop.at < asked[one].began)
            })
            .last();
        let Some(from) = first else {
            return Vec::new();
        };
        let waits = |line: &str| wait.iter().any(|one| one.line == line);
        let its_own = |line: &str| asked.range(from..=at).any(|asked| asked.line == line);
        let mut told: Vec<&str> = Vec::new();
        let mut open = Vec::new();
        for asked in asked.range(from..=at) {
            let theirs = speaks.is(&asked.whose);
            if theirs == Some(false) && asked.whose.care {
                continue;
            }
            // One answer can be for two people. Joining their words under the last
            // line here makes a later job belong to whoever happened to speak last.
            for one in &asked.beside {
                if waits(&one.id) || its_own(&one.id) || told.contains(&one.id.as_str()) {
                    continue;
                }
                let same = one.by.is(&speaks.by, speaks.world);
                if same == Some(false) && one.care {
                    continue;
                }
                told.push(&one.id);
                open.push(StillOpen {
                    line: one.id.clone(),
                    words: one.words.trim().to_owned(),
                    waits: false,
                    by: one.by.clone(),
                    theirs: same,
                    ended_us: one.ended_us,
                    at_us: one.at_us,
                    asked_for: String::new(),
                    care: one.care,
                });
            }
            let waits = waits(&asked.line);
            open.push(StillOpen {
                line: asked.line.clone(),
                words: if waits {
                    String::new()
                } else {
                    asked.words.clone()
                },
                waits,
                by: asked.whose.by.clone(),
                theirs,
                ended_us: asked.ended_us,
                at_us: asked.at_us,
                asked_for: asked_for(asked),
                care: asked.whose.care,
            });
        }
        open
    }

    /// `text` of the answer to `line` goes out now.
    pub fn telling(&self, line: &str, decision: &str, text: &str) {
        let (whose, about) = self.whose(line);
        let Ok(mut telling) = self.telling.lock() else {
            return;
        };
        match telling.as_mut() {
            Some(told) if told.decision == decision => told.words.push_str(text),
            _ => {
                *telling = Some(Telling {
                    line: line.to_owned(),
                    about,
                    whose,
                    decision: decision.to_owned(),
                    words: text.to_owned(),
                    began: Instant::now(),
                    began_us: crate::clock::now_us(),
                    cut: false,
                    heard: None,
                    whole: false,
                    said: false,
                    job: None,
                    marks: Vec::new(),
                });
            }
        }
    }

    /// Whose line `line` was, and its words; nobody's that was seen where no person said it.
    fn whose(&self, line: &str) -> (Whose, String) {
        let asked = self.asked.lock().ok();
        let of = asked
            .as_ref()
            .and_then(|asked| asked.iter().rfind(|asked| asked.line == line));
        of.map(|asked| (asked.whose.clone(), asked.words.clone()))
            .unwrap_or_default()
    }

    /// `mark` stands after the first `at` characters of what `decision` says for `line`.
    pub fn marked(&self, line: &str, decision: &str, at: u32, mark: Marked) {
        self.telling(line, decision, "");
        if let Ok(mut telling) = self.telling.lock()
            && let Some(told) = telling.as_mut()
        {
            told.marks.push((at as usize, mark));
        }
    }

    /// Keeps the rest of `words`, told `person` as the ask `ask` from `began_us` on and cut once `heard` of their
    /// characters were heard: of what their agent brought for the words `about`, to be read as it is. Whether there is
    /// one.
    pub(crate) fn keep(
        &self,
        ask: &str,
        (about, person): (&str, Option<&str>),
        (words, began_us): (&str, u64),
        heard: u32,
    ) -> bool {
        let now = Instant::now();
        let ago = Duration::from_micros(crate::clock::now_us().saturating_sub(began_us));
        let told = Telling {
            line: ask.to_owned(),
            about: about.to_owned(),
            whose: Whose {
                by: Sayer {
                    person: person.map(str::to_owned),
                    ..Sayer::default()
                },
                care: false,
            },
            decision: ask.to_owned(),
            words: words.to_owned(),
            began: now.checked_sub(ago).unwrap_or(now),
            began_us,
            cut: true,
            heard: Some(heard),
            whole: true,
            said: false,
            job: Some(ask.to_owned()),
            marks: Vec::new(),
        };
        let rest = Paused::of(told, now, false);
        let kept = rest.is_some();
        if let Ok(mut paused) = self.paused.lock() {
            paused.extend(rest);
        }
        kept
    }

    /// How the rest of what the ask `job` told stands. It counts as heard once the voice has said it, not when it is
    /// written.
    pub(crate) fn rest_is(&self, job: &str, last: Option<&Judged>, stopped_us: u64) -> RestIs {
        let telling = self.telling.lock().ok().and_then(|told| told.clone());
        let Ok(mut paused) = self.paused.lock() else {
            return RestIs::Kept;
        };
        let of = |one: &Paused| one.told.job.as_deref() == Some(job);
        let Some(at) = paused.iter().position(of) else {
            let unwanted = self.unwanted.lock().ok().and_then(|mut unwanted| {
                let at = unwanted.iter().position(|one| one == job)?;
                Some(unwanted.remove(at))
            });
            return unwanted.map_or(RestIs::Over, |_| RestIs::Unwanted);
        };
        let rest = &paused[at];
        let cut = telling.as_ref().is_some_and(|told| told.cut);
        let written = self.was_heard(rest, telling.as_ref(), cut);
        let said = written && telling.is_some_and(|told| told.said);
        let is = if said || stopped(rest, last, stopped_us) {
            RestIs::Over
        } else if written || rest.by.is_some() || rest.at.elapsed() <= KEPT_FOR {
            RestIs::Kept
        } else {
            RestIs::Unwanted
        };
        if is != RestIs::Kept {
            paused.remove(at);
        }
        is
    }

    /// Whether what an answer for one of the lines `of`, told `ago`, had left waits for somebody who came in since. As
    /// that is told only once it ended, and most come in while the lamp speaks, it counts from when it began.
    pub fn waits(&self, of: &[String], ago: Duration, world: Option<&Value>) -> bool {
        let kept = self.paused.lock().ok().and_then(|paused| {
            let told = &paused
                .iter()
                .rfind(|paused| of.contains(&paused.told.line))?
                .told;
            Some((told.whose.by.clone(), told.began.elapsed()))
        });
        let asked = || {
            let asked = self.asked.lock().ok()?;
            let asked = asked.iter().rfind(|asked| of.contains(&asked.line))?;
            let ago = crate::clock::now_us().saturating_sub(asked.at_us);
            Some((asked.whose.by.clone(), Duration::from_micros(ago)))
        };
        let (by, ago) = (kept.or_else(asked)).unwrap_or_else(|| (Sayer::default(), ago));
        crate::rest::somebody_came(&by, ago, world)
    }

    /// How the answer to `line` ended, by the voice: all of it was said, or not.
    pub(crate) fn said(&self, line: &str, whole: bool) {
        // Held to the end: a line that comes just now sees both or neither.
        let Ok(mut telling) = self.telling.lock() else {
            return;
        };
        if let Some(told) = telling.as_mut().filter(|told| told.line == line) {
            told.said = whole;
        }
        let Ok(mut paused) = self.paused.lock() else {
            return;
        };
        paused.retain_mut(|one| {
            let its = one.by.as_deref() == Some(line);
            // What was cut there is still to be heard.
            one.by.take_if(|_| its);
            !(its && whole)
        });
    }

    /// All `decision` says is written.
    pub fn whole(&self, decision: &str) {
        if let Ok(mut telling) = self.telling.lock()
            && let Some(told) = telling.as_mut().filter(|told| told.decision == decision)
        {
            told.whole = true;
        }
    }

    /// The act a "wait" ended, to begin again now, if the line answered now was told of it.
    pub fn go_on(&self) -> Option<Marked> {
        let mut ended = self.ended.lock().ok()?;
        let ended = ended.as_mut().filter(|ended| !ended.again)?;
        ended.again = true;
        Some(Marked::Act(ended.act.clone()))
    }

    /// What was cut and is kept for whoever said the line answered now, the oldest first.
    pub fn rests(&self) -> Vec<Rest> {
        (self.paused.lock()).map_or_else(|_| Vec::new(), |paused| offered(&paused))
    }

    /// What [`Held::rests`] would give for whoever `speaks`, once [`Held::cut`] was told `decision` and `heard`: only
    /// looked at.
    pub fn rests_next(
        &self,
        decision: Option<&str>,
        heard: Option<&CutHeard>,
        last: Option<&Judged>,
        stopped_us: u64,
        speaks: &Speaks<'_>,
    ) -> Vec<Rest> {
        let mut telling = self.telling.lock().ok().and_then(|told| told.clone());
        if let Some(told) = &mut telling {
            let heard = heard.filter(|heard| heard.line == told.line);
            told.cut |= heard.is_some() || decision == Some(told.decision.as_str());
            told.heard = heard.map(|heard| heard.heard).or(told.heard);
        }
        let kept = self.kept_after(telling.as_ref(), last, stopped_us, speaks);
        offered(&kept.unwrap_or_default())
    }

    /// As if they had told it to wait in each of those kept.
    #[cfg(test)]
    pub(crate) fn they_said_wait(&self) {
        (self.paused.lock().unwrap().iter_mut()).for_each(|paused| paused.waited = true);
    }

    /// The decision of each answer whose rest is kept, whoever it is for.
    pub(crate) fn kept(&self) -> Vec<String> {
        self.paused.lock().map_or_else(
            |_| Vec::new(),
            |kept| kept.iter().map(|one| one.told.decision.clone()).collect(),
        )
    }

    /// The rest of `decision` waits for what they say to what the lamp `asked` them. That holds for their next line alone.
    pub fn asked_them(&self, decision: &str, asked: AskedThem) {
        if let Ok(mut paused) = self.paused.lock()
            && let Some(paused) = (paused.iter_mut()).find(|one| one.told.decision == decision)
        {
            paused.asked = Some((asked, true));
        }
    }

    /// The rests whose decision is `one` of those are let go.
    pub fn no_more_of(&self, one: impl Fn(&String) -> bool) {
        if let Ok(mut paused) = self.paused.lock() {
            paused.retain(|paused| !one(&paused.told.decision));
        }
    }

    /// The rest of `decision`'s words, to say now. It stays until it was heard: refused, or gone before a word of it,
    /// it is kept still. None once a stop came.
    pub fn rest(&self, decision: &str, last: Option<&Judged>, stopped_us: u64) -> Option<Vec<Bit>> {
        let paused = self.paused.lock().ok()?;
        let paused = paused.iter().find(|one| one.told.decision == decision)?;
        stays(paused, last, stopped_us).then(|| paused.rest())
    }

    /// The answer to `line` may say `words` once more ([`crate::say_again`]), which came from a picture or not; none if
    /// there are none.
    pub fn may_say_again(&self, line: &str, words: Option<(&str, bool)>, now_us: u64) {
        if let Ok(mut again) = self.again.lock() {
            again.retain(|one| one.line != line);
            if again.len() >= crate::OWN_MOST {
                again.pop_front();
            }
            again.extend(words.map(|(words, pictured)| OnceMore {
                line: line.to_owned(),
                words: words.to_owned(),
                pictured,
                told_us: now_us,
            }));
        }
    }

    /// The words the answer to `line`, said at `said_us`, says once more, if there are any: once, then they are said. What came from a picture is
    /// from one still: as plain words the next answer copied it for what is in view then (Reviewer 4 on #13006).
    pub fn once_more(&self, line: &str, said_us: u64) -> Option<String> {
        let (words, pictured) = {
            let mut again = self.again.lock().ok()?;
            let at = again.iter().position(|one| one.line == line)?;
            let one = again.remove(at)?;
            (one.words, one.pictured)
        };
        if pictured {
            self.took_a_picture(line, said_us);
        }
        Some(words)
    }

    /// The act the "wait" `last` ended, until it was gone on with; `act`, as [`act_ended`] finds it now.
    fn ended(&self, last: Option<&Judged>, act: Option<String>) -> Option<Ended> {
        let last =
            last.filter(|last| last.kind == CallKind::Pause && last.at.elapsed() <= KEPT_FOR)?;
        let wait = last.wait.clone()?;
        let kept = self.ended.lock().ok()?.clone();
        match kept.filter(|kept| kept.wait == wait) {
            Some(kept) => (!kept.again).then_some(kept),
            None => act.map(|act| Ended {
                act,
                wait,
                again: false,
            }),
        }
    }

    /// What a line is told of the act a "wait" ended: only looked at.
    pub fn act_to_tell(&self, last: Option<&Judged>, act: Option<String>) -> Option<Cut> {
        let Ended { act, .. } = self.ended(last, act)?;
        Some(Cut::Paused(format!(
            "(For you to know: somebody told you to wait in the middle of your {act}, so you stopped. When they want \
you to go on, write [{}]: it begins again then. What they say now may be about something else, and then answer that.)",
            crate::marks::GO_ON
        )))
    }

    /// The same, and [`Held::go_on`] begins it again.
    pub fn act_for_the_next(&self, last: Option<&Judged>, act: Option<String>) -> Option<Cut> {
        let ended = self.ended(last, act)?;
        let told = self.act_to_tell(last, Some(ended.act.clone()));
        *self.ended.lock().ok()? = Some(ended);
        told
    }

    /// Whether the rest of what was cut has been heard by now: `last`, the last answer, said it, and nobody cut it.
    /// Cut, it has a rest of its own.
    fn was_heard(&self, paused: &Paused, last: Option<&Telling>, cut: bool) -> bool {
        last.is_some_and(|last| !cut && last.says(paused) && !self.nobody_heard(&last.line))
    }

    /// The decisions whose rest is kept, whoever speaks next, the newest last: from the cut on, and not only once a line
    /// after it was told of it. Not one that is being said now. `cut` is the decision whose words the person cut, by the
    /// voice's outcome.
    pub fn keeps(&self, cut: Option<&str>, last: Option<&Judged>, stopped_us: u64) -> Vec<String> {
        let (Ok(telling), Ok(paused)) = (self.telling.lock(), self.paused.lock()) else {
            return Vec::new();
        };
        let was_cut = |told: &Telling| told.cut || cut == Some(told.decision.as_str());
        let newest = telling.as_ref().filter(|told| {
            let over = !waits(told, last) && ended_by_stop(told, last, stopped_us);
            told.whole && was_cut(told) && !over
        });
        let says = |one: &Paused| telling.as_ref().is_some_and(|told| told.says(one));
        let kept = (paused.iter())
            .filter(|one| one.by.is_none() && stays(one, last, stopped_us) && !says(one))
            .map(|one| &one.told);
        kept.chain(newest)
            .map(|told| told.decision.clone())
            .collect()
    }

    /// The decision whose words it keeps.
    pub fn decision(&self) -> Option<String> {
        let telling = self.telling.lock().ok()?;
        telling.as_ref().map(|told| told.decision.clone())
    }

    /// The words written of the answer to `line`, and when they began.
    pub fn words_of(&self, line: &str) -> Option<(u64, String)> {
        let telling = self.telling.lock().ok()?;
        let told = telling.as_ref().filter(|told| told.line == line)?;
        Some((told.began_us, told.words.trim().to_owned()))
    }

    /// An answer begun before a forget at `forgot_us` may have what was forgotten in it.
    pub fn forget(&self, forgot_us: u64) {
        if let Ok(mut telling) = self.telling.lock() {
            telling.take_if(|told| told.began_us <= forgot_us);
        }
        if let Ok(mut paused) = self.paused.lock() {
            paused.retain(|paused| paused.told.began_us > forgot_us);
        }
        if let Ok(mut again) = self.again.lock() {
            again.retain(|one| one.told_us > forgot_us);
        }
    }

    /// What is known of a cut by now: the decision whose words the person cut, and what the voice
    /// says was heard of an answer.
    pub fn cut(&self, decision: Option<&str>, heard: Option<&CutHeard>) {
        if let Ok(mut telling) = self.telling.lock()
            && let Some(told) = telling.as_mut()
        {
            told.cut |= decision == Some(told.decision.as_str());
            if let Some(heard) = heard.filter(|heard| heard.line == told.line) {
                told.cut = true;
                told.heard = Some(heard.heard);
            }
        }
    }

    /// What the next line is told of the last answer, when it was cut: after a pause, that they
    /// asked for it; else what was heard of it and what was not, once the voice has told how much.
    /// None after a stop, said or by a press (`stopped_us`, the last one's time): they wanted no
    /// more of it. The last answer is let go here, cut or not. Of one that was cut, the rest is kept
    /// until it was heard ([`Held::go_on`]).
    ///
    /// It is told to whom the answer was for. Somebody known to be another isn't offered the rest of it, and it stays
    /// for the first one; nor are they told of an answer to somebody in need, however it was cut.
    pub fn for_the_next(
        &self,
        last: Option<&Judged>,
        stopped_us: u64,
        speaks: &Speaks<'_>,
    ) -> Option<Cut> {
        let told = self.to_tell_next(None, None, last, stopped_us, speaks);
        let mut last_one = self.telling.lock().ok()?;
        let telling = last_one.take();
        let kept = self.kept_after(telling.as_ref(), last, stopped_us, speaks);
        if let (Some(kept), Ok(mut paused)) = (kept, self.paused.lock()) {
            let before = std::mem::replace(&mut *paused, kept);
            let cut = telling.as_ref().is_some_and(|told| told.cut);
            let aged = before.into_iter().filter(|one| {
                one.at.elapsed() > KEPT_FOR && !self.was_heard(one, telling.as_ref(), cut)
            });
            let gone = aged.filter_map(|one| one.told.job);
            let gone =
                gone.filter(|job| !paused.iter().any(|one| one.told.job.as_ref() == Some(job)));
            if let Ok(mut unwanted) = self.unwanted.lock() {
                unwanted.extend(gone);
            }
        }
        told
    }

    /// What was cut and is kept once `last_one` is the answer before, and what of it whoever `speaks` is offered.
    fn kept_after(
        &self,
        last_one: Option<&Telling>,
        last: Option<&Judged>,
        stopped_us: u64,
        speaks: &Speaks<'_>,
    ) -> Option<Vec<Paused>> {
        let cut = last_one.filter(|telling| telling.cut);
        let mut newer = cut.and_then(|telling| {
            let waited = last.filter(|_| waits(telling, last));
            if waited.is_none() && ended_by_stop(telling, last, stopped_us) {
                return None;
            }
            let at = waited.map_or_else(Instant::now, |last| last.at);
            let mut newer = Paused::of(telling.clone(), at, waited.is_some())?;
            newer.offered =
                speaks.is(&telling.whose) != Some(false) && !speaks.somebody_came(telling);
            Some(newer)
        });
        let mut paused = self.paused.lock().ok()?.clone();
        paused.retain_mut(|paused| {
            paused.just_cut = false;
            let asked = paused.asked.take().filter(|(_, next)| *next);
            paused.asked = asked.map(|(asked, _)| (asked, false));
            // Cut in the middle of what an answer before had left, it has the rest of that.
            if let Some(newer) = newer.as_mut().filter(|newer| newer.told.says(paused)) {
                newer.told.about.clone_from(&paused.told.about);
                newer.told.job.clone_from(&paused.told.job);
                newer.waited |= paused.waited;
                return false;
            }
            if self.was_heard(paused, last_one, cut.is_some()) {
                paused.by = last_one
                    .filter(|last| !last.said)
                    .map(|last| last.line.clone());
                return paused.by.is_some() && !stopped(paused, last, stopped_us);
            }
            paused.by.is_some() && !stopped(paused, last, stopped_us)
                || stays(paused, last, stopped_us)
        });
        for paused in &mut paused {
            paused.offered =
                paused.by.is_none() && paused.is_for(speaks) && !speaks.somebody_came(&paused.told);
        }
        paused.extend(newer);
        Some(paused)
    }

    /// What each line after that is told of an older answer they only spoke over: what they heard and what they haven't, and that what it had
    /// set is over. Nobody is asked whether they want it ([`crate::rest`]), so the talk gives them what they come back for.
    fn with_its_words(&self, told: &Telling, world: Option<&Value>) -> Option<String> {
        let (heard, unheard) = split(&told.words, told.heard?);
        let about = match told.about.as_str() {
            "" => "an answer of yours".to_owned(),
            about => format!("your answer to {}", crate::let_off::quoted(about)),
        };
        let rings = self.rings.lock().ok()?;
        let gone = (rings.iter().filter(|(_, of, _)| *of == told.line))
            .find_map(|(.., one)| one.gone(world?))
            .unwrap_or_default();
        Some(format!(
            "(For you to know: {about} was cut off, {}. They heard: {} They have not heard yet: {}{gone} Tell of that only if what they say \
now asks for it.)",
            crate::ago(told.began.elapsed()),
            crate::let_off::quoted(heard),
            crate::let_off::quoted(unheard),
        ))
    }

    /// What [`Held::for_the_next`] would say once [`Held::cut`] was told the same: only looked at.
    pub fn to_tell_next(
        &self,
        decision: Option<&str>,
        heard: Option<&CutHeard>,
        last: Option<&Judged>,
        stopped_us: u64,
        speaks: &Speaks<'_>,
    ) -> Option<Cut> {
        let telling = self.telling.lock().ok()?;
        // Asked where the last answer wasn't cut.
        let before = || {
            let paused = self.paused.lock().ok()?;
            let kept = (paused.iter())
                .filter(|paused| paused.by.is_none() && paused.is_for(speaks))
                .filter(|paused| stays(paused, last, stopped_us))
                .filter(|paused| !self.was_heard(paused, telling.as_ref(), false));
            let kept: Vec<_> = kept.collect();
            let waits = kept.iter().any(|paused| speaks.somebody_came(&paused.told));
            // Of one they only spoke over nobody is asked any more: the talk gives them what they come back for. Whoever told it to wait is
            // asked, and the program says the rest: with its words the talk would too. What an agent wrote is read on by itself.
            let is_kept = |paused: &&Paused| waits || paused.waited || paused.told.job.is_some();
            let (kept, over): (Vec<&Paused>, Vec<&Paused>) = kept.into_iter().partition(is_kept);
            // A program's note was said to nobody's words.
            let about = |paused: &&Paused| match paused.told.about.as_str() {
                "" => "an answer of yours".to_owned(),
                about => format!("your answer to \"{about}\""),
            };
            let kept: Vec<String> = kept.iter().map(about).collect();
            let kept = (!kept.is_empty()).then(|| still_kept(&kept.join(", and of "), waits));
            // A sign-in's code is given again by its own tool alone.
            let words = |paused: &&Paused| {
                let told =
                    (!speaks.secret).then(|| self.with_its_words(&paused.told, speaks.world));
                told.flatten().unwrap_or_else(|| not_kept(&about(paused)))
            };
            let notes: Vec<String> = over.iter().map(words).chain(kept).collect();
            (!notes.is_empty()).then(|| Cut::Paused(notes.join("\n")))
        };
        let Some(told) = telling.as_ref() else {
            return before();
        };
        let heard = heard.filter(|heard| heard.line == told.line);
        let cut = told.cut || heard.is_some() || decision == Some(told.decision.as_str());
        if !cut {
            return before();
        }
        let heard = heard.map(|heard| heard.heard).or(told.heard);
        let waited = waits(told, last);
        if speaks.is(&told.whose) == Some(false) && (waited || told.whose.care) {
            return None;
        }
        let whole = Telling {
            heard,
            marks: Vec::new(),
            ..told.clone()
        };
        if speaks.somebody_came(told) && (waited || !ended_by_stop(told, last, stopped_us)) {
            return Some(Cut::Paused(waits_for_them_to_go(&told.words, heard)));
        }
        if waited {
            let paused = last.and_then(|last| Paused::of(whole, last.at, true));
            let once = || note(&told.words, heard);
            return Some(Cut::Paused(
                paused.map_or_else(once, |paused| paused.note()),
            ));
        }
        if ended_by_stop(told, last, stopped_us) {
            return None;
        }
        let theirs = speaks.is(&told.whose) != Some(false);
        Some(Cut::Off {
            was: was(&told.words, Some(heard?)),
            began: told.began,
            goes_on: theirs && Paused::of(whole, told.began, false).is_some(),
        })
    }
}

impl Telling {
    /// Whether the rest of `paused` is among its words.
    fn says(&self, paused: &Paused) -> bool {
        squeezed(&self.words).contains(&squeezed(&paused.told.words[paused.from..]))
    }
}

/// Those of `paused` that whoever speaks now is offered.
fn offered(paused: &[Paused]) -> Vec<Rest> {
    let of = |paused: &Paused| {
        let (heard, unheard) = split(&paused.told.words, paused.told.heard?);
        Some(Rest {
            decision: paused.told.decision.clone(),
            line: paused.told.line.clone(),
            just_cut: paused.just_cut,
            waited: paused.waited,
            asked: paused.asked.as_ref().map(|(asked, _)| asked.clone()),
            about: paused.told.about.clone(),
            heard: heard.to_owned(),
            unheard: unheard.to_owned(),
            by: paused.told.whose.by.clone(),
            began: paused.told.began,
            job: paused.told.job.clone(),
        })
    };
    let offered = paused.iter().filter(|paused| paused.offered);
    offered.filter_map(of).collect()
}

/// Whether a stop ended `told`, said or by a press (`stopped_us`, the last one's time): they wanted no more of it.
fn ended_by_stop(told: &Telling, last: Option<&Judged>, stopped_us: u64) -> bool {
    let said = last.is_some_and(|last| last.at >= told.began && last.kind == CallKind::Stop);
    said || stopped_us >= told.began_us
}

/// Whether the last thing judged is a "wait" said since `told` began, not long ago.
fn waits(told: &Telling, last: Option<&Judged>) -> bool {
    let last = last.filter(|last| last.at >= told.began && last.kind == CallKind::Pause);
    last.is_some_and(|last| last.at.elapsed() <= KEPT_FOR)
}

/// Whether what was cut may still be gone on with: not once they said "stop" or pressed it, nor after
/// [`KEPT_FOR`].
fn stays(paused: &Paused, last: Option<&Judged>, stopped_us: u64) -> bool {
    !stopped(paused, last, stopped_us) && paused.at.elapsed() <= KEPT_FOR
}

/// Whether they said "stop" or pressed it since: they want no more of it.
fn stopped(paused: &Paused, last: Option<&Judged>, stopped_us: u64) -> bool {
    let said = |kind| last.is_some_and(|last| last.kind == kind && last.at > paused.at);
    // `stopped_us` is a "wait"'s time too: one more of those lets go of nothing.
    let pressed = stopped_us >= paused.at_us && !said(CallKind::Pause);
    said(CallKind::Stop) || pressed
}

/// How a rest stands ([`Held::rest_is`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestIs {
    /// Kept for the next line.
    Kept,
    /// They heard it, or wanted no more of it.
    Over,
    /// Nobody asked for it as long as it was kept.
    Unwanted,
}

/// The note on the last answer, by how it was cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    /// By a "wait".
    Paused(String),
    /// By anything else said or heard over it: what was heard of it and what was not, and when it
    /// began. How long ago that is, is told as the model is asked. `goes_on`: its rest is kept for them.
    Off {
        was: String,
        began: Instant,
        goes_on: bool,
    },
}

impl Cut {
    /// What the model is told of it beside a line said as the lamp was at `line`.
    pub fn told(&self, line: Option<&LineWas>) -> String {
        match self {
            Self::Paused(note) => note.clone(),
            Self::Off {
                was,
                began,
                goes_on,
            } => cut_off(was, began.elapsed(), self.tells_the_sound(line), *goes_on),
        }
    }

    /// Whether what is told of it holds that the sound over the lamp's words was like a stop. Then
    /// nothing else says so too: told twice, the model took a real question over its words for a stop
    /// 7 times of 70, and once told 3. Its own name alone it took for one 6 times of 32, and 0, and
    /// was silent to it 7 times, and 3 (hear-m2, 26 Dec).
    pub fn tells_the_sound(&self, line: Option<&LineWas>) -> bool {
        matches!(self, Self::Off { .. })
            && line.is_some_and(|line| line.stop_sound && line.over.contains(&OverWhat::Words))
    }
}

/// Where `words` go on after their first `heard` characters, spaces left out, in bytes: with the sentence they were cut in,
/// where the voice begins it once more itself. None when they were heard to their end.
pub(crate) fn goes_on_from(words: &str, heard: u32) -> Option<usize> {
    let rest = split(words, heard).1;
    if rest.is_empty() {
        return None;
    }
    let cut = words.trim_end().len() - rest.len();
    Some(pai_msgs::VoiceSaying::sentence_begins(words, cut))
}

/// `words` where their first `heard` characters end, spaces left out.
pub(crate) fn split(words: &str, heard: u32) -> (&str, &str) {
    let mut left = heard;
    for (at, c) in words.char_indices() {
        if c.is_whitespace() {
            continue;
        }
        if left == 0 {
            return (words[..at].trim(), words[at..].trim());
        }
        left -= 1;
    }
    (words.trim(), "")
}

/// A line of the lamp's as a model is told it: the words `heard`, and those it never got to say,
/// `unheard`, none when it said them after all or nobody told how much was heard.
pub fn you_said(heard: &str, unheard: &str, cut: bool) -> String {
    you_said_from(false, heard, unheard, cut)
}

/// The same of an answer that took a picture first, where `pictured`.
pub fn you_said_from(pictured: bool, heard: &str, unheard: &str, cut: bool) -> String {
    let (you, it) = you(pictured);
    match (heard, unheard) {
        _ if !cut => format!("{you} said{it}: \"{heard}\""),
        (_, "") => format!("{you} said{it}: \"{heard}\" (cut short)"),
        ("", _) => format!(
            "{you} had just begun to say{it}: \"{unheard}\" (cut short, and they heard almost none of it)"
        ),
        _ => {
            format!("{you} said{it}: \"{heard}\" (cut short, and they did not hear: \"{unheard}\")")
        }
    }
}

/// What stands before and after "said" of the lamp's own words, with whether they came from a picture.
/// Told alike either way, the talk copied its own earlier answers, "Let me look." and what it saw, and
/// left out the look: 15 of 144 questions, six talks of 24, and none once told so (Bench M2 (b), 26 Dec).
pub fn you(pictured: bool) -> (&'static str, &'static str) {
    match pictured {
        true => ("you took a picture, and", " from it"),
        false => ("you", ""),
    }
}

/// `text` with its spaces left out, as what was heard is counted.
pub(crate) fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Of a line cut short with `heard` of its characters heard, what was heard and what was not. What the
/// lamp said `after` all, in a later line of its own, is no longer unheard: a story that made room for
/// the tea has its rest said after it.
pub fn parts<'a>(
    words: &'a str,
    heard: u32,
    after: impl Iterator<Item = &'a str>,
) -> (&'a str, &'a str) {
    let (said, rest) = split(words, heard);
    let left = squeezed(rest);
    let mut after = after;
    match after.any(|later| squeezed(later).contains(&left)) {
        true => (said, ""),
        false => (said, rest),
    }
}

/// What the model is told beside the line that follows a pause.
fn note(words: &str, heard: Option<u32>) -> String {
    let was = was(words, heard);
    format!(
        "(For you to know: the person asked you to wait while you were speaking, so you paused. \
{was} What they say now may ask for the rest, or be about something new.)"
    )
}

/// What the model is told beside the line after words of the lamp's that were cut, begun `ago`.
/// `by_stop`: the sound that cut them was like a stop. Not told so, the model took a stop whose words
/// were written wrong for a wish to hear on, and told the rest: 15 of 20, against 3 (core-loop-m2, 26
/// Dec). `rest`: what they did not hear is kept, to go on with.
fn cut_off(was: &str, ago: Duration, by_stop: bool, rest: bool) -> String {
    let ago = crate::ago(ago);
    let by = if by_stop {
        "by a sound like somebody saying stop"
    } else {
        "as you were speaking"
    };
    let rest = if rest { IS_KEPT } else { "" };
    format!(
        "(For you to know: your last answer, begun {ago}, was cut off {by}. {was}{rest} \
What they say now may be about it, ask for the rest, or be about something new.)"
    )
}

/// What the line right after a cut is told of the rest ([`crate::rest`]).
const IS_KEPT: &str =
    " That rest is kept for when they want it: tell of it only if what they say now asks for it.";
/// The same where somebody came in since.
const WAITS: &str = "What they haven't heard waits until whoever came in since is gone. If they ask for it, say so.";

/// What the line right after a cut is told where somebody came in since: not the words that wait.
fn waits_for_them_to_go(words: &str, heard: Option<u32>) -> String {
    let heard = heard.map_or("", |heard| split(words, heard).0);
    format!(
        "(For you to know: your last answer was cut off. They heard: \"{heard}\" {WAITS} What they say now may be \
about something else, and then answer that.)"
    )
}

/// What each line after that is told.
fn still_kept(about: &str, waits: bool) -> String {
    let then = if waits {
        WAITS
    } else {
        "Tell of it only if what they say now asks for it."
    };
    format!("(For you to know: the rest of {about}, which was cut off, is still kept. {then})")
}

/// The same of what they only spoke over. Told that its rest was kept, and without its words, the talk made one up, or said that it had
/// never spoken of such a thing (Qwen, 30 Dec, #13165).
fn not_kept(about: &str) -> String {
    format!(
        "(For you to know: {about}: that was cut off, and the words that were left are gone. If they come back to it, say that you \
were cut off there, and tell it anew.)"
    )
}

/// The moves `asked` for and not refused: nobody saw one that was.
fn moved(asked: &Asked) -> Option<String> {
    let moves = asked
        .acts
        .iter()
        .filter(|called| crate::acts::is_a_move(called.name()) && called.not_done.is_none());
    let moves: Vec<_> = moves.map(|called| called.act.as_str()).collect();
    (!moves.is_empty()).then(|| moves.join("; "))
}

/// What the model is told was asked for `asked`, a line whose answer nobody heard; empty when nothing was.
fn asked_for(asked: &Asked) -> String {
    // What it only looked up for it, it may ask again: the answer to that is gone. A move they saw.
    let mut told: Vec<String> = Vec::new();
    if let Some(moved) = moved(asked) {
        told.push(format!("you have moved for it already: {moved}"));
    }
    let deeds = asked.acts.iter().filter(|called| called.is_a_deed());
    let (not_done, done): (Vec<_>, Vec<_>) = deeds.partition(|called| called.not_done.is_some());
    if !done.is_empty() {
        let done: Vec<_> = done.iter().map(|called| called.act.as_str()).collect();
        told.push(format!(
            "you have already asked for {}; asked again, it would be done twice",
            done.join("; ")
        ));
    }
    for called in not_done {
        let why = called.not_done.as_deref().unwrap_or_default();
        told.push(format!("{} was not done: {why}", called.act));
    }
    match told.is_empty() {
        true => String::new(),
        false => format!(" ({})", told.join(". ")),
    }
}

/// The same measure whether or not the reader made words of it.
pub(crate) fn speech_duration(for_ms: u32) -> String {
    if for_ms == 0 {
        "nothing in it went on like speech".to_owned()
    } else {
        format!(
            "what sounded like speech in it lasted {:.1} s",
            f64::from(for_ms) / 1_000.0
        )
    }
}

/// What is known of a sound with no words, for the model to judge by, with no judgment here: what
/// `hearing/line` told of it (`line`), and what the lamp was at (`was`). Empty when nothing is.
pub fn sound(line: Option<&HearingLine>, was: Option<&LineWas>) -> String {
    let mut known = Vec::new();
    if let Some(sound) = line.and_then(|line| line.sound.as_ref()) {
        known.push(speech_duration(sound.for_ms));
        if let Some(over) = sound.over_room_db {
            known.push(format!("it was {over} dB louder than the room"));
        }
    }
    if let Some(sure) = line.and_then(|line| line.person_sure) {
        known.push(format!(
            "by the sound alone you are {sure} of 100 sure that a person spoke"
        ));
    }
    if line.is_some_and(|line| line.faced) {
        known.push("somebody was turned to you as it came".to_owned());
    }
    if line.is_some_and(|line| line.words_unknown) {
        known.push("your hearing failed on it, so there may have been words in it".to_owned());
    }
    if was.is_some_and(|was| was.stop_sound) {
        known.push("it sounded as if it might be a stop".to_owned());
    }
    if was.is_some_and(|was| was.over.contains(&OverWhat::Move)) {
        known.push("you were moving too, which makes a sound of its own".to_owned());
    }
    if known.is_empty() {
        return String::new();
    }
    format!("Of that sound you know: {}. ", known.join("; "))
}

/// What stands in the person's place when they called the lamp (`why`) and no words came of it.
pub fn called_no_words(why: Option<CalledWhy>, sound: &str) -> String {
    let how = match why {
        Some(CalledWhy::Name) => "Somebody called you by your name",
        Some(CalledWhy::Touch) => "Somebody touched you to speak to you",
        _ => "Somebody spoke to you",
    };
    format!(
        "(Nobody's words: {how}, and none of what they said came to you as words. {sound}They may have \
said only your name, to have you look at them; or something you didn't catch. You can ask, in a few \
words, for it to be said again. Or you can only look, and say nothing: write only [quiet]. Choose as \
a person would.)"
    )
}

/// What was heard of `words`, and what was not.
fn was(words: &str, heard: Option<u32>) -> String {
    match heard.map(|heard| split(words, heard)) {
        None => format!(
            "You were saying: \"{}\" They may not have heard all of it.",
            words.trim()
        ),
        Some(("", rest)) => format!("You had just begun: \"{rest}\" They heard almost none of it."),
        Some((said, "")) => {
            format!("They heard: \"{said}\" You had more to say and had not yet put it into words.")
        }
        Some((said, rest)) => {
            format!("They heard: \"{said}\" They did not yet hear: \"{rest}\"")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Of a line cut short both parts are told, until the rest is said after all; cut before a word
    /// was over, it is told as hardly begun, and never as said.
    #[test]
    fn of_a_line_cut_short_heard_and_unheard_are_told_apart() {
        let story = "One day. Then a whale came.";
        let none = || std::iter::empty::<&str>();
        assert_eq!(parts(story, 7, none()), ("One day.", "Then a whale came."));
        assert_eq!(parts(story, 0, none()), ("", story));
        assert_eq!(parts(story, 99, none()), (story, ""));
        let after = ["Your tea is ready.", "Then a  whale came. It sang."];
        assert_eq!(parts(story, 7, after.into_iter()), ("One day.", ""));
        let told = |(heard, unheard)| you_said(heard, unheard, true);
        assert_eq!(
            told(parts(story, 7, none())),
            "you said: \"One day.\" (cut short, and they did not hear: \"Then a whale came.\")"
        );
        assert!(told(parts(story, 0, none())).starts_with("you had just begun to say: \"One day."));
        assert_eq!(
            told((story, "")),
            format!("you said: \"{story}\" (cut short)")
        );
        assert_eq!(you_said(story, "", false), format!("you said: \"{story}\""));
        assert_eq!(
            you_said_from(true, "Two mugs.", "", false),
            "you took a picture, and said from it: \"Two mugs.\""
        );
    }

    /// Which lines had a picture is kept through a talk of a hundred questions, and let go by a forget.
    #[test]
    fn the_lines_with_a_picture_are_kept_until_a_forget() {
        let held = Held::default();
        for at in 1..=(PICTURED_KEPT as u64 + 1) {
            held.took_a_picture(&format!("l-{at}"), at);
        }
        let has = |line: &str| held.from_a_picture(&["d-1-s1".to_owned(), line.to_owned()]);
        assert!(!has("l-1") && has("l-2") && has("l-100") && !has("l-900"));
        held.forget_asked(100);
        assert!(!has("l-100") && has("l-101"));
    }

    fn a_line(id: &str, words: &str, at_us: u64) -> LineKept {
        LineKept {
            id: id.into(),
            words: words.into(),
            by: Sayer::default(),
            care: false,
            ended_us: None,
            at_us,
        }
    }

    fn beside(line: &str, words: &str) -> EarlierLine {
        EarlierLine {
            line: line.into(),
            words: words.into(),
            who: None,
            face: None,
            called: pai_msgs::Called {
                open: true,
                why: None,
            },
            ended_us: None,
            start_us: 1,
            early: false,
            voice: None,
            sure: None,
        }
    }

    /// A line is told once, whether its own answer or the next one's was let go, and whether it waits beside the
    /// newest or not (three questions, each over the answer to the one before: the first was in the talk five times).
    #[test]
    fn each_line_nobody_heard_the_answer_to_is_told_once() {
        let held = Held::default();
        let cut = |line: &str| CutHeard {
            line: line.into(),
            heard: 0,
            unheard: true,
        };
        let (sea, hill) = (beside("l-1", "The sea?"), beside("l-2", "The hill?"));
        held.answering(a_line("l-1", "The sea?", 10), vec![]);
        held.told_unheard(Some(&cut("l-1")));
        let both = vec![a_line("l-1", "The sea?", 10)];
        held.answering(a_line("l-2", "The hill?", 20), both);
        held.told_unheard(Some(&cut("l-2")));
        let open = |wait: &[EarlierLine]| -> Vec<(String, String, bool)> {
            let open = held.unheard(&cut("l-2"), None, &somebody(), wait);
            let open = open.into_iter().map(|one| (one.line, one.words, one.waits));
            open.collect()
        };
        let one = |line: &str, words: &str, waits| (line.to_owned(), words.to_owned(), waits);
        assert_eq!(
            open(&[]),
            [
                one("l-1", "The sea?", false),
                one("l-2", "The hill?", false)
            ]
        );
        assert_eq!(
            open(&[sea, hill]),
            [one("l-1", "", true), one("l-2", "", true)]
        );

        // The first had no answer of its own yet: only the one to both was let go.
        let held = Held::default();
        let sea = vec![a_line("l-1", "The sea?", 10)];
        held.answering(a_line("l-2", "The hill?", 20), sea);
        assert_eq!(told(&held, &cut("l-2")), "The sea?\nThe hill?");
    }

    /// The first line waited beside the second. Its words stay with their speaker,
    /// and a deed of the shared answer is reported only once.
    #[test]
    fn an_unheard_shared_answer_keeps_each_line_and_the_deed_once() {
        for care in [false, true] {
            let held = Held::default();
            let first = LineKept {
                by: says(Some("ana")).by,
                care,
                ended_us: Some(13),
                ..a_line("l-1", "Find my books.", 25)
            };
            let second = LineKept {
                by: says(Some("ben")).by,
                care,
                ended_us: Some(23),
                ..a_line("l-2", "Set a timer.", 25)
            };
            held.answering(second, vec![first]);
            held.acted("l-2", ("c-1", "a-1".into()), "set_timer {}".into());
            let cut = CutHeard {
                line: "l-2".into(),
                heard: 0,
                unheard: true,
            };
            let open = held.unheard(&cut, None, &says(Some("ben")), &[]);
            assert_eq!(open.len(), if care { 1 } else { 2 });
            if !care {
                assert_eq!(open[0].line, "l-1");
                assert_eq!(open[0].theirs, Some(false));
                assert_eq!(open[0].ended_us, Some(13));
                assert!(open[0].asked_for.is_empty());
            }
            let last = open.last().unwrap();
            assert_eq!(last.line, "l-2");
            assert_eq!(last.theirs, Some(true));
            assert_eq!(last.ended_us, Some(23));
            assert_eq!(last.words, "Set a timer.");
            assert!(last.asked_for.contains("set_timer"));
        }
    }

    /// What the answer that was cut had asked for is that line's still, but for somebody known to be another.
    #[test]
    fn a_deed_of_the_answer_that_was_cut_is_known_to_all_but_another() {
        let set = |text: &str| format!("set_timer {{\"seconds\":120,\"text\":\"{text}\"}}");
        for (who, known) in [(Some("ana"), true), (None, true), (Some("ben"), false)] {
            let held = Held::default();
            let first = LineKept {
                by: says(Some("ana")).by,
                ..a_line("l-1", "Remind me.", 10)
            };
            held.answering(first, Vec::new());
            held.acted("l-1", ("c-1", "a-1".into()), set("Bread"));
            let second = LineKept {
                by: says(who).by,
                ..a_line("l-2", "2", 20)
            };
            held.answering(second, Vec::new());
            held.acted("l-2", ("c-1", "b-1".into()), set("bread"));
            held.acted("l-2", ("c-2", "b-2".into()), set("Tea"));
            let of = |id: &str| held.first_asked_in("l-2", id, Some("l-1"));
            assert_eq!(of("c-1"), if known { "l-1" } else { "l-2" }, "{who:?}");
            assert_eq!(of("c-2"), "l-2");
        }
    }

    /// The lines still open, as the talk has them.
    fn told(held: &Held, cut: &CutHeard) -> String {
        let open = held.unheard(cut, None, &somebody(), &[]);
        let open = open
            .iter()
            .map(|open| format!("{}{}", open.words, open.asked_for));
        open.collect::<Vec<_>>().join("\n")
    }

    /// Only what would be done twice is told as asked for already, and lets the line go.
    #[test]
    fn a_line_it_only_looked_something_up_for_still_wants_its_answer() {
        let held = Held::default();
        let cut = CutHeard {
            line: "l-1".into(),
            heard: 0,
            unheard: true,
        };
        held.answering(a_line("l-1", "What do I have to do today?", 10), vec![]);
        held.acted(
            "l-1",
            ("c-1", String::new()),
            "list_reminders {}".to_owned(),
        );
        assert_eq!(held.moved_for("l-1"), None);
        let note = told(&held, &cut);
        assert_eq!(note, "What do I have to do today?");
        // A move they saw is told, and lets no line go. One that was refused nobody saw.
        let dance = "act {\"name\":\"dance_529\"}";
        held.acted("l-1", ("c-2", String::new()), dance.to_owned());
        held.acted(
            "l-1",
            ("c-4", String::new()),
            "look {\"at\":\"left\"}".to_owned(),
        );
        held.not_done("l-1", "c-4", "waiting_for_a_hand", None);
        assert!(!held.has_acted("l-1"));
        assert_eq!(held.moved_for("l-1").as_deref(), Some(dance));
        let note = told(&held, &cut);
        assert!(
            note.contains("moved for it already: act {\"name\":\"dance_529\"}"),
            "{note}"
        );
        // One its actor let go before it began, told after the answer had gone on: nobody saw it either.
        let turn = "look {\"at\":\"right\"}";
        held.acted("l-1", ("c-5", "d-1-a5".to_owned()), turn.to_owned());
        assert!(
            held.moved_for("l-1")
                .is_some_and(|told| told.contains(turn))
        );
        let never = |why: &str| Some(Known::NeverBegan(why.to_owned()));
        held.now_known(|ask| (ask == "d-1-a5").then(|| never("outranked")).flatten());
        assert_eq!(held.moved_for("l-1").as_deref(), Some(dance));
        // Only what nobody answered for is asked about again: a refusal stays one, whatever is said of its ask later.
        held.now_known(|_| Some(Known::Began));
        assert!(!held.not_done_of("l-1").is_empty());
        held.acted(
            "l-1",
            ("c-3", String::new()),
            "set_timer {\"minutes\":10}".to_owned(),
        );
        assert!(held.has_acted("l-1"));
        let note = told(&held, &cut);
        assert!(
            note.contains("asked for set_timer {\"minutes\":10}; asked again"),
            "{note}"
        );
    }

    /// A call its actor answered in words is among the last lines until the same function is called
    /// again; one refused with a code alone isn't, and neither is one for the line answered now.
    #[test]
    fn a_call_that_waits_for_the_persons_answer_stays_told() {
        let held = Held::default();
        let ask = "Ask for it, then call this again with it.";
        held.answering(a_line("l-1", "Remember my face.", 5), vec![]);
        held.acted("l-1", ("c-1", String::new()), "remember_face {}".to_owned());
        held.not_done("l-1", "c-1", "no_name", Some(ask));
        held.acted("l-1", ("c-2", String::new()), "look_at {}".to_owned());
        held.not_done("l-1", "c-2", "busy", None);
        let told = |now: &str| -> Vec<String> {
            let open = held.not_done_yet(&[now.to_owned()]);
            open.into_iter().map(|call| call.text).collect()
        };
        assert_eq!(
            told("l-2"),
            [format!(
                "you called remember_face {{}}. Not done yet: {ask}"
            )]
        );
        assert!(told("l-1").is_empty());
        held.answering(a_line("l-2", "Tom.", 6), vec![]);
        held.acted(
            "l-2",
            ("c-3", String::new()),
            "remember_face {\"name\":\"Tom\"}".to_owned(),
        );
        assert!(told("l-3").is_empty());
    }

    /// Only what is known of it, and nothing made up for what isn't.
    #[test]
    fn a_sound_is_told_by_what_is_known_of_it() {
        let line = |more: serde_json::Value| -> HearingLine {
            let mut line = serde_json::json!({"line": "l-2", "final": true,
                "called": {"open": false}, "start_us": 1});
            for (key, value) in more.as_object().unwrap() {
                line[key] = value.clone();
            }
            serde_json::from_value(line).unwrap()
        };
        let word = line(serde_json::json!({"faced": true,
            "sound": {"for_ms": 640, "over_room_db": 21}}));
        let was = LineWas {
            over: vec![OverWhat::Words, OverWhat::Move],
            stop_sound: true,
            ended_us: None,
        };
        assert_eq!(
            sound(Some(&word), Some(&was)),
            "Of that sound you know: what sounded like speech in it lasted 0.6 s; it was 21 dB louder \
than the room; somebody was turned to you as it came; it sounded as if it might be a stop; you were \
moving too, which makes a sound of its own. "
        );
        let knock = line(serde_json::json!({"sound": {"for_ms": 0}}));
        assert_eq!(
            sound(Some(&knock), Some(&LineWas::default())),
            "Of that sound you know: nothing in it went on like speech. "
        );
        let motors = line(serde_json::json!({"person_sure": 5}));
        assert_eq!(
            sound(Some(&motors), None),
            "Of that sound you know: by the sound alone you are 5 of 100 sure that a person spoke. "
        );
        assert_eq!(sound(Some(&line(serde_json::json!({}))), None), "");
        let failed = line(serde_json::json!({"words_unknown": true}));
        assert_eq!(
            sound(Some(&failed), None),
            "Of that sound you know: your hearing failed on it, so there may have been words in it. "
        );
        assert_eq!(sound(None, None), "");
    }

    fn judged(kind: CallKind) -> Judged {
        Judged {
            kind,
            at: Instant::now(),
            wait: None,
        }
    }

    #[test]
    fn the_words_split_where_the_hearing_stopped() {
        let words = "One two. Three four.";
        assert_eq!(split(words, 7), ("One two.", "Three four."));
        assert_eq!(split(words, 0), ("", words));
        assert_eq!(split(words, 99), (words, ""));
        assert_eq!(split("Một hai. Ba.", 7), ("Một hai.", "Ba."));
    }

    /// A line whose answer nobody heard is told with the next one, with what was asked for it and
    /// what was not, though not a word of it was written. A stop ends it, and so does a forget.
    #[test]
    fn a_line_whose_answer_nobody_heard_is_told_with_the_next_one() {
        let held = Held::default();
        let cut = |unheard: bool| CutHeard {
            line: "l-1".into(),
            heard: 0,
            unheard,
        };
        let none = |one: &CutHeard, last: Option<&Judged>| {
            held.unheard(one, last, &somebody(), &[]).is_empty()
        };
        assert!(none(&cut(true), None), "a line not kept");
        held.answering(a_line("l-1", "Set a timer for ten minutes.", 10), vec![]);
        held.answering(a_line("l-2", "And turn on the light.", 20), vec![]);
        let note = told(&held, &cut(true));
        assert_eq!(note, "Set a timer for ten minutes.");
        held.acted(
            "l-1",
            ("c-1", String::new()),
            "set_timer {\"minutes\":10}".to_owned(),
        );
        held.telling("l-1", "d-1", "Ten minutes.");
        let note = told(&held, &cut(true));
        assert!(note.contains("set_timer {\"minutes\":10}"), "{note}");
        // What it had begun to say to it isn't told: the model takes it for done.
        assert!(!note.contains("Ten minutes."), "{note}");
        assert!(note.contains("done twice"), "{note}");
        held.not_done("l-1", "c-1", "busy", None);
        let note = told(&held, &cut(true));
        assert!(note.contains("was not done: busy"), "{note}");
        assert!(!note.contains("done twice"), "{note}");
        // A third line, over the second's answer: told of the second, and of the first once
        // nobody heard that one either.
        let second = CutHeard {
            line: "l-2".into(),
            ..cut(true)
        };
        held.told_unheard(Some(&second));
        let note = told(&held, &second);
        assert!(note.contains("turn on the light"), "{note}");
        assert!(!note.contains("Set a timer"), "{note}");
        held.told_unheard(Some(&cut(true)));
        let note = told(&held, &second);
        let (timer, light) = (note.find("Set a timer"), note.find("turn on the light"));
        assert!(timer.is_some() && timer < light, "{note}");
        assert!(none(&cut(false), None), "its first words were played");
        let stop = judged(CallKind::Stop);
        assert!(none(&cut(true), Some(&stop)));
        held.forget_asked(9);
        assert!(!none(&cut(true), None));
        held.forget_asked(10);
        assert!(none(&cut(true), None));
    }

    /// A settled verdict says again what was heard: it is no second pause.
    #[test]
    fn a_settled_verdict_is_no_second_pause() {
        let verdict = |settled: bool| CallVerdict {
            line: "l-2".into(),
            called: pai_msgs::Called {
                open: false,
                why: None,
            },
            score: None,
            waited_ms: 0,
            at_us: 1,
            kind: Some(CallKind::Pause),
            settled,
            over: Vec::new(),
            stop_sound: false,
            ended_us: None,
            said_to: None,
            name_confirmed: false,
            seems_for_it: false,
            name_read: false,
            again: None,
        };
        let calls = Calls::default();
        calls.keep(&verdict(true));
        assert!(calls.last().is_none());
        calls.keep(&verdict(false));
        let first = calls.last().unwrap().at;
        calls.keep(&verdict(true));
        assert_eq!(calls.last().unwrap().at, first);
    }

    #[test]
    fn only_a_cut_answer_paused_since_it_began_is_held() {
        let before = judged(CallKind::Pause);
        std::thread::sleep(Duration::from_millis(2));
        let told = || {
            let held = Held::default();
            held.telling("l-1", "d-1", "One two. ");
            held.telling("l-1", "d-1", "Three four.");
            held
        };
        let cut = CutHeard {
            line: "l-1".into(),
            heard: 7,
            unheard: false,
        };
        let held = told();
        let pause = || judged(CallKind::Pause);
        held.cut(None, Some(&cut));
        let Some(Cut::Paused(note)) = held.for_the_next(Some(&pause()), 0, &somebody()) else {
            panic!("held");
        };
        assert!(note.contains("They heard: \"One two.\""), "{note}");
        assert!(note.contains("not yet hear: \"Three four.\""), "{note}");
        assert!(
            held.for_the_next(Some(&pause()), 0, &somebody()).is_none(),
            "once"
        );
        // Cut by the voice's outcome, with no word of how much was heard.
        let held = told();
        held.cut(Some("d-1"), None);
        assert!(held.for_the_next(Some(&pause()), 0, &somebody()).is_some());
        // Cut by other words: no verdict, or a pause from before it began.
        for last in [None, Some(before)] {
            let held = told();
            held.cut(None, Some(&cut));
            let looked = held.to_tell_next(None, None, last.as_ref(), 0, &somebody());
            let next = held.for_the_next(last.as_ref(), 0, &somebody());
            assert_eq!(looked, next, "looked at early, it is the same");
            let Some(next @ Cut::Off { .. }) = next else {
                panic!("{last:?}");
            };
            let was = |over, stop_sound| LineWas {
                over: vec![over],
                stop_sound,
                ended_us: None,
            };
            let stop = "was cut off by a sound like somebody saying stop.";
            for (line, by_stop) in [
                (was(OverWhat::Words, true), true),
                (was(OverWhat::Words, false), false),
                // Said over a move alone, it isn't what cut the words.
                (was(OverWhat::Move, true), false),
            ] {
                assert_eq!(next.told(Some(&line)).contains(stop), by_stop, "{line:?}");
            }
            let note = next.told(None);
            assert!(note.contains("not yet hear: \"Three four.\""), "{note}");
            assert!(!note.contains("asked you to wait"), "{note}");
        }
        // Said to its end; a stop; another answer's cut.
        assert!(
            told()
                .for_the_next(Some(&pause()), 0, &somebody())
                .is_none()
        );
        let held = told();
        held.cut(None, Some(&cut));
        let stop = judged(CallKind::Stop);
        assert!(held.for_the_next(Some(&stop), 0, &somebody()).is_none());
        // A press names no line: it is known by its time alone. One from before the answer began isn't
        // about it, and a "wait" still holds it.
        for (waited, pressed_us, told_of) in [
            (false, u64::MAX, false),
            (false, 0, true),
            (true, u64::MAX, true),
        ] {
            let held = told();
            held.cut(None, Some(&cut));
            let last = waited.then(&pause);
            let next = held.for_the_next(last.as_ref(), pressed_us, &somebody());
            assert_eq!(next.is_some(), told_of, "{last:?} {pressed_us}");
        }
        let held = told();
        held.cut(
            Some("d-0"),
            Some(&CutHeard {
                line: "l-0".into(),
                heard: 1,
                unheard: false,
            }),
        );
        assert!(held.for_the_next(Some(&pause()), 0, &somebody()).is_none());
    }

    /// What of a cut answer would be said now: the newest rest that is offered.
    fn kept(held: &Held) -> Option<Vec<Bit>> {
        let newest = held.rests().pop()?;
        held.rest(&newest.decision, None, 0)
    }

    fn waited(words: &str, heard: u32) -> Held {
        let held = Held::default();
        held.telling("l-1", "d-1", words);
        held.whole("d-1");
        let line = "l-1".into();
        held.cut(
            None,
            Some(&CutHeard {
                line,
                heard,
                unheard: false,
            }),
        );
        let next = held.for_the_next(Some(&judged(CallKind::Pause)), 0, &somebody());
        assert!(matches!(next, Some(Cut::Paused(_))), "{next:?}");
        assert!(
            held.rests().iter().all(|rest| rest.waited),
            "they said wait"
        );
        held
    }

    /// Who says a line, known by `name`; nobody that was seen without one.
    fn says(name: Option<&str>) -> Speaks<'static> {
        let person = name.map(str::to_owned);
        let by = Sayer {
            person,
            ..Sayer::default()
        };
        Speaks {
            by,
            world: None,
            private_room: false,
            secret: false,
        }
    }

    fn somebody() -> Speaks<'static> {
        says(None)
    }

    /// The words of an older answer they only spoke over stand in the talk's note. Not where the program may say them itself, as they had told
    /// it to wait, nor a sign-in's code, nor an agent's page, which is read on by itself, nor before somebody who came in since.
    #[test]
    fn an_older_answer_is_told_with_its_words_only_where_nothing_else_says_them() {
        let came =
            json!({"people": [{"track": "f2", "here_s": 0}, {"track": "f1", "here_s": 900}]});
        for (case, words) in [
            ("plain", true),
            ("waited", false),
            ("secret", false),
            ("job", false),
            ("came", false),
        ] {
            let held = Held::default();
            held.telling("l-1", "d-1", "One two. Three four.");
            held.whole("d-1");
            let heard = CutHeard {
                line: "l-1".into(),
                heard: 7,
                unheard: false,
            };
            held.cut(None, Some(&heard));
            held.for_the_next(None, 0, &somebody());
            held.telling("l-2", "d-2", "It's ten.");
            held.whole("d-2");
            if case == "waited" {
                held.they_said_wait();
            }
            if case == "job" {
                held.paused.lock().unwrap()[0].told.job = Some("a-1".to_owned());
            }
            let speaks = Speaks {
                secret: case == "secret",
                world: (case == "came").then_some(&came),
                ..somebody()
            };
            let Some(Cut::Paused(note)) = held.to_tell_next(None, None, None, 0, &speaks) else {
                panic!("{case}: it is told that a rest is kept");
            };
            assert_eq!(note.contains("Three four"), words, "{case}: {note}");
            let kept = ["waited", "job", "came"].contains(&case);
            assert_eq!(note.contains("is still kept"), kept, "{case}: {note}");
            assert_eq!(
                note.contains("the words that were left are gone"),
                case == "secret",
                "{case}: {note}"
            );
        }
    }

    /// That a timer it had set is over is told beside it, by its number on the world's list, and only where that is sure.
    #[test]
    fn a_timer_that_is_over_is_told_beside_the_answer_that_set_it() {
        let item = |id: u64| {
            json!({"id": id, "kind": "timer", "text": "tea", "set_unix_ms": 0, "due_unix_ms": 28_800_000,
                "due_local": "2026-12-27T07:00"})
        };
        let list = |id: u64, more: u64| json!({"items": [item(id)], "more": more});
        for (timers, due, over) in [
            (list(9, 0), Value::Null, true),
            (list(5, 0), Value::Null, false),
            (list(9, 1), Value::Null, false),
            (Value::Null, Value::Null, false),
            // Its time has come, and it waits to be said.
            (list(9, 0), json!({"id": 5}), false),
        ] {
            let world = json!({"self": {"timers": timers}, "signals": {"due": due}});
            let held = Held::default();
            held.telling("l-1", "d-1", "Seven minutes. Put them in cold water.");
            held.whole("d-1");
            let call = Call {
                id: "1".into(),
                name: "set_timer".into(),
                args: json!({"seconds": 420}),
            };
            let result = json!({"ok": true, "result": {"id": 5}});
            held.did("l-1", 0, vec![("a-1".to_owned(), call, result)]);
            let heard = CutHeard {
                line: "l-1".into(),
                heard: 12,
                unheard: false,
            };
            held.cut(None, Some(&heard));
            held.for_the_next(None, 0, &somebody());
            held.telling("l-2", "d-2", "It's ten.");
            held.whole("d-2");
            let speaks = Speaks {
                world: Some(&world),
                ..somebody()
            };
            let Some(Cut::Paused(note)) = held.to_tell_next(None, None, None, 0, &speaks) else {
                panic!("it is told of it");
            };
            assert!(note.contains("cold water"), "{note}");
            assert_eq!(
                note.contains("The timer it had set there isn't set any more."),
                over,
                "{world}: {note}"
            );
        }
    }

    /// An answer to Ana, cut once "One two." was heard.
    fn for_ana(care: bool) -> Held {
        let held = Held::default();
        let by = says(Some("ana")).by;
        held.answering(
            LineKept {
                by,
                care,
                ..a_line("l-1", "Tell me.", 1)
            },
            vec![],
        );
        held.telling("l-1", "d-1", "One two. Three four.");
        held.whole("d-1");
        let cut = CutHeard {
            line: "l-1".into(),
            heard: 7,
            unheard: false,
        };
        held.cut(None, Some(&cut));
        held
    }

    /// Ana's answer is cut by her "wait", and Ben speaks next: he is told nothing of it and can't have it said on. It
    /// stays for Ana. Whoever can't be told from her is offered it, but not what was said to her in need: that is told
    /// to the very next line alone, as she says that one more often than not.
    #[test]
    fn the_rest_of_an_answer_is_for_whom_it_was() {
        let (ana, ben) = (Some("ana"), Some("ben"));
        for (care, spoke) in [
            (
                false,
                vec![(ben, false), (None, true), (ben, false), (ana, true)],
            ),
            (true, vec![(ben, false), (None, false), (ana, true)]),
            (true, vec![(None, true), (None, false), (ana, true)]),
        ] {
            let held = for_ana(care);
            let pause = judged(CallKind::Pause);
            for (n, (who, told)) in spoke.iter().enumerate() {
                let speaks = says(*who);
                let looked = held.to_tell_next(None, None, Some(&pause), 0, &speaks);
                assert_eq!(looked, held.for_the_next(Some(&pause), 0, &speaks));
                let offered = matches!(&looked, Some(Cut::Paused(note)) if note.contains("still kept") || note.contains("rest is kept"));
                assert_eq!(offered, *told, "{care} {n} {who:?}: {looked:?}");
                assert_eq!(!held.rests().is_empty(), *told, "{care} {n} {who:?}");
                if !told {
                    assert_eq!(kept(&held), None, "{care} {n} {who:?}");
                }
                let line = format!("l-{}", n + 2);
                held.telling(&line, &line, "It's ten.");
                held.whole(&line);
            }
            let rest = vec![Bit::Text("Three four.".into())];
            assert_eq!(kept(&held), Some(rest));
        }
    }

    /// Ana asked for something, and Ben spoke before any of the answer was heard. It is still wanted, and told as what
    /// somebody else said. What she said in need he isn't told, and his own line before it stays.
    #[test]
    fn what_another_asked_is_told_as_theirs() {
        for (care, who, told) in [
            (false, Some("ana"), true),
            (false, None, true),
            (false, Some("ben"), true),
            (true, Some("ana"), true),
            (true, None, true),
            (true, Some("ben"), false),
        ] {
            let held = Held::default();
            let first = LineKept {
                by: says(Some("ben")).by,
                ..a_line("l-0", "Turn on the light.", 1)
            };
            held.answering(first, vec![]);
            let by = says(Some("ana")).by;
            held.answering(
                LineKept {
                    by,
                    care,
                    ..a_line("l-1", "Cancel my reminders.", 2)
                },
                vec![],
            );
            let cut = |line: &str| CutHeard {
                line: line.into(),
                heard: 0,
                unheard: true,
            };
            let open = held.unheard(&cut("l-1"), None, &says(who), &[]);
            let of: Vec<_> = (open.iter())
                .map(|open| (open.words.as_str(), open.theirs))
                .collect();
            let hers = ("Cancel my reminders.", who.map(|who| who == "ana"));
            assert_eq!(of, told.then_some(hers).as_slice(), "{care} {who:?}");
            held.told_unheard(Some(&cut("l-0")));
            let open = held.unheard(&cut("l-1"), None, &says(Some("ben")), &[]);
            let of: Vec<_> = (open.iter())
                .map(|open| (open.line.as_str(), open.theirs))
                .collect();
            let both = [("l-0", Some(true)), ("l-1", Some(false))];
            assert_eq!(of, both[..2 - usize::from(care)], "{care}");
        }
    }

    /// Ben came in while the lamp spoke to Ana. Its rest waits until he is gone, and nobody is told its words till then;
    /// where everybody may hear everything it doesn't.
    #[test]
    fn a_rest_waits_for_who_came_in_since() {
        let ana = || Sayer {
            face_n: Some(1),
            ..Sayer::default()
        };
        let face = |n: u64, here_s: u64| serde_json::json!({"face": {"n": n}, "here_s": here_s});
        let alone = serde_json::json!({"people": [face(1, 900)]});
        let with_ben = serde_json::json!({"people": [face(1, 900), face(2, 0)]});
        for (world, private_room, waits) in [
            (&alone, false, false),
            (&with_ben, false, true),
            (&with_ben, true, false),
        ] {
            let held = Held::default();
            let hers = LineKept {
                by: ana(),
                ..a_line("l-1", "Tell me.", 1)
            };
            held.answering(hers, vec![]);
            held.telling("l-1", "d-1", "One two. Three four.");
            held.whole("d-1");
            let cut = CutHeard {
                line: "l-1".into(),
                heard: 7,
                unheard: false,
            };
            let speaks = |world| Speaks {
                by: ana(),
                world: Some(world),
                private_room,
                secret: false,
            };
            let next = held.rests_next(None, Some(&cut), None, 0, &speaks(world));
            assert_eq!(next.is_empty(), waits);
            held.cut(None, Some(&cut));
            let looked = held.to_tell_next(None, None, None, 0, &speaks(world));
            assert_eq!(looked, held.for_the_next(None, 0, &speaks(world)));
            let told = looked.unwrap().told(None);
            assert!(told.contains("One two."), "{told}");
            assert_eq!(told.contains("Three four."), !waits, "{told}");
            assert_eq!(held.rests(), next, "as it was looked at: {told}");
            // He is gone.
            held.telling("l-2", "d-2", "Okay.");
            held.whole("d-2");
            assert!(held.for_the_next(None, 0, &speaks(&alone)).is_some());
            assert_eq!(held.rests().len(), 1);
        }
    }

    /// Ben came in in the middle of 40 s of words, told as said only 2 s ago, at their cut.
    #[test]
    fn who_came_in_during_the_words_came_in_since() {
        let held = Held::default();
        let by = Sayer {
            face_n: Some(1),
            ..Sayer::default()
        };
        let asked_us = crate::clock::now_us().saturating_sub(42_000_000);
        let line = LineKept {
            by,
            ..a_line("l-1", "Tell me.", asked_us)
        };
        held.answering(line, vec![]);
        let ben = |here_s: u64| {
            serde_json::json!({"people": [
                {"face": {"n": 1}, "here_s": 900},
                {"face": {"n": 2}, "here_s": here_s}]})
        };
        let waits =
            |world: &Value| held.waits(&["l-1".to_owned()], Duration::from_secs(2), Some(world));
        assert!(waits(&ben(22)));
        assert!(!waits(&ben(100)), "he was there");
    }

    /// Ben speaks over the lamp's words to Ana. He is told what they were, but for those to her in need.
    #[test]
    fn nobody_else_is_told_of_an_answer_to_somebody_in_need() {
        for (care, who, told) in [
            (true, Some("ben"), false),
            (true, Some("ana"), true),
            (true, None, true),
            (false, Some("ben"), true),
        ] {
            let (held, speaks) = (for_ana(care), says(who));
            let looked = held.to_tell_next(None, None, None, 0, &speaks);
            assert_eq!(looked, held.for_the_next(None, 0, &speaks));
            assert_eq!(looked.is_some(), told, "{care} {who:?}: {looked:?}");
        }
    }

    /// A story, "wait", a question and its answer, "go on" (tests-9674's third, #12964, 26 Dec): the rest is
    /// offered to each line until it is said, and to none after that.
    #[test]
    fn the_rest_of_a_paused_answer_is_offered_until_it_is_said() {
        let pause = judged(CallKind::Pause);
        let held = waited("One two. Three four.", 7);
        for line in ["l-2", "l-3"] {
            held.telling(line, line, "It's ten.");
            held.whole(line);
            let looked = held.to_tell_next(None, None, Some(&pause), 0, &somebody());
            assert_eq!(looked, held.for_the_next(Some(&pause), 0, &somebody()));
            let Some(Cut::Paused(note)) = looked else {
                panic!("offered to {line}")
            };
            assert!(note.contains("is still kept"), "{note}");
            assert!(!note.contains("Three four."), "its words once: {note}");
        }
        assert_eq!(held.rests()[0].decision, "d-1");
        let rest = vec![Bit::Text("Three four.".into())];
        assert_eq!(kept(&held), Some(rest));
        held.telling("l-4", "d-9", "Three four.");
        assert!(held.for_the_next(Some(&pause), 0, &somebody()).is_none());
    }

    /// Cut by anything else said, an answer goes on as one cut by a "wait" does. Its rest stays, through what is
    /// asked in between, until it was heard: said by the mark or in the same words, and neither cut nor refused.
    #[test]
    fn any_answer_that_was_cut_is_kept_until_its_rest_was_heard() {
        let cut_at = |held: &Held, line: &str, heard: u32| {
            let line = line.to_owned();
            let unheard = heard == 0;
            held.cut(
                None,
                Some(&CutHeard {
                    line,
                    heard,
                    unheard,
                }),
            );
        };
        let next = |held: &Held| {
            let looked = held.to_tell_next(None, None, None, 0, &somebody());
            assert_eq!(looked, held.for_the_next(None, 0, &somebody()));
            looked.map(|cut| cut.told(None)).unwrap_or_default()
        };
        let told = |heard: u32| {
            let held = Held::default();
            held.telling("l-1", "d-1", "One two. Three four. Five six.");
            held.whole("d-1");
            cut_at(&held, "l-1", heard);
            held
        };
        let goes_on = |held: &Held| match kept(held).as_deref() {
            Some([Bit::Text(rest)]) => rest.clone(),
            other => panic!("{other:?}"),
        };
        let held = told(7);
        let first = next(&held);
        assert!(
            first.contains("was cut off as you were speaking"),
            "{first}"
        );
        assert!(first.contains("That rest is kept"), "{first}");
        // A question in between doesn't take it away.
        held.telling("l-2", "d-2", "It's ten.");
        held.whole("d-2");
        let later = next(&held);
        assert!(
            later.contains("They have not heard yet: \"Three four. Five six.\""),
            "{later}"
        );
        assert_eq!(goes_on(&held), "Three four. Five six.");
        // Refused before its first word, it is offered again.
        assert!(next(&held).contains("They have not heard yet"));
        // Cut in the middle, it goes on from there.
        assert_eq!(goes_on(&held), "Three four. Five six.");
        held.telling("l-4", "d-4", "Three four. Five six.");
        held.whole("d-4");
        cut_at(&held, "l-4", 10);
        assert!(next(&held).contains("not yet hear: \"Five six.\""));
        assert_eq!(goes_on(&held), "Five six.");
        held.telling("l-5", "d-5", "Five six.");
        held.whole("d-5");
        assert_eq!(next(&held), "", "heard");
        assert_eq!(kept(&held), None);
        // Another answer that is cut stands beside it, and each is told by what it was said to.
        let held = told(7);
        next(&held);
        held.answering(a_line("l-2", "a bit louder", 1), vec![]);
        held.telling("l-2", "d-2", "Okay. Louder now.");
        held.whole("d-2");
        cut_at(&held, "l-2", 5);
        next(&held);
        let about: Vec<_> = held.rests().into_iter().map(|rest| rest.about).collect();
        assert_eq!(about, ["", "a bit louder"]);
        assert_eq!(goes_on(&held), "Louder now.");
        let first = held.rest("d-1", None, 0);
        assert_eq!(first, Some(vec![Bit::Text("Three four. Five six.".into())]));
        assert_eq!(held.rest("d-1", None, u64::MAX), None, "a stop came");
        // Said again by the model itself, it was heard as well.
        let held = told(7);
        next(&held);
        held.telling("l-2", "d-2", "So: Three four. Five six.");
        assert_eq!(next(&held), "");
        // One nobody heard any of is answered anew, and one still being written has no rest to say.
        let held = told(0);
        assert!(!next(&held).contains("rest is kept"));
        assert_eq!(kept(&held), None);
        let held = Held::default();
        held.telling("l-1", "d-1", "One two. Three four.");
        cut_at(&held, "l-1", 7);
        assert!(!next(&held).contains("rest is kept"));
        assert_eq!(kept(&held), None);
        // A stop, said or pressed, wants no more of it.
        let held = told(7);
        assert!(held.for_the_next(None, u64::MAX, &somebody()).is_none());
        assert_eq!(kept(&held), None);
        let held = told(7);
        let stop = judged(CallKind::Stop);
        assert!(held.for_the_next(Some(&stop), 0, &somebody()).is_none());
        assert_eq!(kept(&held), None);
    }

    /// Whoever else thinks is told whose the rest is: from the cut on, before any line came after it, until it is said, or
    /// let go of. Not of one still being written, nor of one they stopped.
    #[test]
    fn it_is_told_whose_the_rest_is_until_it_is_said() {
        let held = Held::default();
        held.telling("l-1", "d-1", "One two. Three four.");
        let none = Vec::<String>::new();
        assert_eq!(held.keeps(Some("d-1"), None, 0), none, "not whole");
        held.whole("d-1");
        assert_eq!(held.keeps(None, None, 0), none, "not cut");
        assert_eq!(held.keeps(Some("d-1"), None, 0), ["d-1"]);
        let stop = judged(CallKind::Stop);
        assert_eq!(held.keeps(Some("d-1"), Some(&stop), 0), none, "stopped");
        assert_eq!(held.keeps(Some("d-1"), None, u64::MAX), none, "pressed");
        let pause = judged(CallKind::Pause);
        assert_eq!(held.keeps(Some("d-1"), Some(&pause), 0), ["d-1"]);

        // A line in between lets go of nothing. Being said, it isn't kept beside that.
        let held = waited("One two. Three four.", 7);
        assert_eq!(held.keeps(None, None, 0), ["d-1"]);
        held.telling("l-2", "d-2", "It is ten.");
        assert_eq!(held.keeps(None, None, 0), ["d-1"]);
        held.whole("d-2");
        assert_eq!(held.keeps(Some("d-2"), None, 0), ["d-1", "d-2"]);
        held.telling("l-3", "d-3", "Three four.");
        assert_eq!(held.keeps(None, None, 0), none, "being said");

        let held = waited("One two. Three four.", 7);
        held.forget(crate::clock::now_us());
        assert_eq!(held.keeps(None, None, 0), none, "forgotten");
    }

    /// "Stop" after it, or a forget: that one is no longer gone on with. Of two, the newer goes on first.
    #[test]
    fn a_paused_answer_is_let_go_by_a_stop_a_forget_or_a_newer_one() {
        let held = waited("One two. Three four.", 7);
        std::thread::sleep(Duration::from_millis(2));
        let stop = judged(CallKind::Stop);
        assert!(held.for_the_next(Some(&stop), 0, &somebody()).is_none());
        assert_eq!(kept(&held), None);

        let held = waited("One two. Three four.", 7);
        assert!(
            held.for_the_next(None, u64::MAX, &somebody()).is_none(),
            "pressed"
        );
        assert_eq!(kept(&held), None);

        let held = waited("One two. Three four.", 7);
        held.forget(crate::clock::now_us());
        assert_eq!(kept(&held), None);

        let held = waited("One two. Three four.", 7);
        held.telling("l-2", "d-2", "Five. Six.");
        held.whole("d-2");
        held.cut(Some("d-2"), None);
        let cut = CutHeard {
            line: "l-2".into(),
            heard: 5,
            unheard: false,
        };
        held.cut(None, Some(&cut));
        held.for_the_next(Some(&judged(CallKind::Pause)), 0, &somebody());
        assert_eq!(kept(&held), Some(vec![Bit::Text("Six.".into())]));
    }

    /// "Wait" said once more, over nothing or over an answer that was still being written, lets go of nothing.
    #[test]
    fn a_second_wait_keeps_what_the_first_one_cut() {
        let held = waited("One two. Three four.", 7);
        std::thread::sleep(Duration::from_millis(2));
        let again = judged(CallKind::Pause);
        assert!(
            held.for_the_next(Some(&again), u64::MAX, &somebody())
                .is_some()
        );
        held.telling("l-2", "d-2", "It's ten");
        held.cut(Some("d-2"), None);
        let again = judged(CallKind::Pause);
        assert!(
            held.for_the_next(Some(&again), u64::MAX, &somebody())
                .is_some()
        );
        assert_eq!(kept(&held), Some(vec![Bit::Text("Three four.".into())]));
    }

    /// The dance a "wait" ended, and not the nod another ask took the place of, is offered until it was begun again;
    /// after a "stop" it isn't.
    #[test]
    fn an_act_a_wait_ended_is_begun_again_once() {
        let act = |name: &str| serde_json::json!({"name": name, "line": "x", "digest": "d"});
        let acts = serde_json::json!({"acts": [act("music_hype"), act("nod")]});
        let acts: pai_msgs::ActLibrary = serde_json::from_value(acts).unwrap();
        let ended = |n: u64, what: &str, by_ask: &str| {
            serde_json::json!({"n": n, "kind": "outcome", "at_us": n, "since_us": n, "ref": format!("a-{n}"),
                "went": {"who": "body", "what": what, "outcome": "cut", "by": "person", "by_ask": by_ask}})
        };
        let list = [
            ended(1, "act.music_hype", "wait-l-2"),
            ended(2, "act.nod", "touch-9"),
        ];
        let world = serde_json::json!({"happened": {"n": 2, "entries": list}});
        let wait = Judged {
            wait: Some("wait-l-2".into()),
            ..judged(CallKind::Pause)
        };
        let found = |last: &Judged| act_ended(Some(&world), Some(last), &acts);
        assert_eq!(found(&wait).as_deref(), Some("music_hype"));
        let held = Held::default();
        for _ in 0..2 {
            let looked = held.act_to_tell(Some(&wait), found(&wait));
            let Some(Cut::Paused(note)) = &looked else {
                panic!("offered")
            };
            assert!(note.contains("your music_hype"), "{note}");
            assert_eq!(held.act_for_the_next(Some(&wait), found(&wait)), looked);
        }
        let dance = Marked::Act("music_hype".into());
        assert_eq!(held.go_on(), Some(dance));
        assert_eq!(held.go_on(), None);
        assert_eq!(held.act_for_the_next(Some(&wait), found(&wait)), None);

        let stop = judged(CallKind::Stop);
        assert_eq!(found(&stop), None);
        let act = Some("music_hype".to_owned());
        assert_eq!(Held::default().act_for_the_next(Some(&stop), act), None);
    }

    /// The gate's ask for the "wait" is known with the "wait".
    #[test]
    fn a_wait_is_known_with_the_gates_ask_for_it() {
        let calls = Calls::default();
        let verdict = serde_json::json!({"line": "l-2", "called": {"open": false}, "waited_ms": 0,
            "at_us": 1, "kind": "pause"});
        calls.keep(&serde_json::from_value(verdict).unwrap());
        assert_eq!(calls.last().unwrap().wait, None);
        calls.keep_stop(&GateStop {
            id: "wait-l-2".into(),
            by: StopBy::Wait,
            at_us: 1,
            said_us: None,
        });
        let last = calls.last().unwrap();
        assert_eq!(last.kind, CallKind::Pause);
        assert_eq!(last.wait.as_deref(), Some("wait-l-2"));
    }

    /// "… and the beam went round": behind an answer of its own, the rest of a story began in the middle of a sentence. It takes
    /// up the sentence it was cut in, as the voice does, with the gestures they didn't see yet. What was heard to its end, or
    /// was still being written, has no rest to say as it stands.
    #[test]
    fn it_goes_on_with_the_sentence_it_was_cut_in_and_the_gestures_to_come() {
        let text = |text: &str| Bit::Text(text.into());
        for (words, heard, rest) in [
            (
                "It was dark. The lamp turned, and the beam went round. Then it slept.",
                30,
                "The lamp turned, and the beam went round. Then it slept.",
            ),
            // Between two sentences nothing is said twice.
            (
                "It was dark. The lamp turned, and the beam went round. Then it slept.",
                10,
                "The lamp turned, and the beam went round. Then it slept.",
            ),
            (
                "Oil, then clay, then glass.",
                13,
                "Oil, then clay, then glass.",
            ),
            (
                "Oil, then clay, then glass.",
                0,
                "Oil, then clay, then glass.",
            ),
            (
                "It's at 10:00, by the door.",
                11,
                "It's at 10:00, by the door.",
            ),
            (
                "Hết dầu. Rồi đất sét, rồi kính.",
                15,
                "Rồi đất sét, rồi kính.",
            ),
        ] {
            let held = waited(words, heard);
            assert_eq!(kept(&held), Some(vec![text(rest)]), "{words:?} {heard}");
        }
        assert_eq!(kept(&waited("One two.", 7)), None);

        let held = Held::default();
        let act = |name: &str| Marked::Act(name.into());
        for (at, words, mark) in [
            (0, "Far away. ", "sway"),
            (10, "Then ", "shock"),
            (15, "a bang! ", "nod"),
            (23, "Quiet.", "shy"),
        ] {
            held.marked("l-1", "d-1", at, act(mark));
            held.telling("l-1", "d-1", words);
        }
        let cut = CutHeard {
            line: "l-1".into(),
            heard: 12,
            unheard: false,
        };
        held.whole("d-1");
        held.cut(None, Some(&cut));
        held.for_the_next(Some(&judged(CallKind::Pause)), 0, &somebody());
        // "Then" was heard, and its gesture made. That of the word it was cut before is still to come.
        let rest = [
            text("Then "),
            Bit::Mark(act("nod")),
            text("a bang! "),
            Bit::Mark(act("shy")),
            text("Quiet."),
        ];
        assert_eq!(kept(&held), Some(rest.to_vec()));
    }

    /// A sad answer that a "wait" cut goes on sadly: the feeling that held where it was cut stands before the rest. One
    /// that begins there takes its place, and calm is the everyday voice.
    #[test]
    fn it_goes_on_in_the_feeling_it_was_cut_in() {
        let text = |text: &str| Bit::Text(text.into());
        let feel = |name: &str| Marked::Feel(name.into());
        for (then, rest) in [
            (None, vec![Bit::Mark(feel("sad")), text("Quiet.")]),
            (
                Some((16, "happy")),
                vec![Bit::Mark(feel("happy")), text("Quiet.")],
            ),
            (Some((10, "calm")), vec![text("Quiet.")]),
        ] {
            let held = Held::default();
            held.marked("l-1", "d-1", 0, feel("sad"));
            held.telling("l-1", "d-1", "Far away. Bang! Quiet.");
            if let Some((at, name)) = then {
                held.marked("l-1", "d-1", at, feel(name));
            }
            let cut = CutHeard {
                line: "l-1".into(),
                heard: 14,
                unheard: false,
            };
            held.whole("d-1");
            held.cut(None, Some(&cut));
            held.for_the_next(Some(&judged(CallKind::Pause)), 0, &somebody());
            assert_eq!(kept(&held), Some(rest), "{then:?}");
        }
    }
}
