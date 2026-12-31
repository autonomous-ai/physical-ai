//! `mind/moment` (`docs/brain-v3-contract.md`, 0.33): `pai-act` asks for what the lamp's own stream of thought chose
//! to say. The mind words it in one model call, says it through the voice (`voice/say`), and answers `{taken, said}`
//! as soon as the voice has taken the first words, inside the ask's deadline. It publishes `mind/decision`.
//!
//! - Memory is asked, as for a line (`memory/recall`, private, memory's unit named), alongside the world and the time.
//! - What a person is doing (`world/doing`) never reaches the model (contract 0.5): on a call, its own words wait.
//! - The deadline is the asker's own: it counts from the ask as the bus stamped it, not from when the mind reads it, and
//!   the words begin inside it or never (the ask of the voice expires with it). A person's line coming in the meantime
//!   stops the rest.
use crate::acts::SaidFor;
use crate::asked_before::{Open, Warning, Words};
use crate::clauses::Clauses;
use crate::guest::Seen;
use crate::guest::{Guest, NoDanger};
use crate::looked::{Again, queries};
use crate::marks::{self, Marked};
use crate::model::{Ask, Call, Piece};
use crate::owed::{Drafted, HeldBack, Wording as Owed};
use crate::remembered::alone_in_view;
use crate::that_danger::{ThatDanger, gives_way};
use crate::{Decision, Mind, Sayer, new_id, person_with};
use pai_bus::Bus;
use pai_bus::service::{Request, Server, Writer};
use pai_msgs::memory_asked::TakeBack;
use pai_msgs::memory_record::Withheld;
use pai_msgs::{MindMomentRequest, Ring};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// The shared action layer (pai-act), which asks for the lamp's own minds' talks, each in its turn
/// (contract 0.52, `docs/act.md`).
pub const ACT: Writer = Writer::new("pai-act.service", "pai");
/// What the virtual lamp's container sets (`LAMPOS_CONTAINER=1`); no product unit sets it.
pub const CONTAINER_ENV: &str = "LAMPOS_CONTAINER";

/// Who may ask: `pai-act`, by its unit. Off Linux no kernel names a caller, and the virtual
/// lamp's container runs its parts under no unit: there the mind's own user is taken too, as
/// pai-skills takes it for `skills/run`, `pai-act`'s other private ask. Without it the container's
/// asker was refused here, and an `own` line, which has no plain way, was never said.
pub fn callers() -> Vec<Writer> {
    callers_in(pai_env::var_os(CONTAINER_ENV).as_deref())
}

/// [`callers`] for the container variable's value.
pub(crate) fn callers_in(container: Option<&std::ffi::OsStr>) -> Vec<Writer> {
    let mut callers = vec![ACT];
    if cfg!(not(target_os = "linux")) || container.is_some_and(|value| value == "1") {
        callers.push(Writer::same_user());
    }
    callers
}
/// What a person is doing that holds the lamp's own words (`world/doing`'s kind).
pub const ON_A_CALL: &str = "on_a_call";
/// How sure the eyes must be before what a person is doing holds a moment.
pub const SURE_ENOUGH: f32 = 0.5;
/// How many talks said are remembered by their ids, newest kept: an id is never made again.
pub const SAID_KEPT: usize = 256;
/// Kept back from the asker's deadline for the answer's way back.
pub const MARGIN: Duration = Duration::from_millis(150);
/// How long the rest of the words is waited for once the first are written, so the whole is said
/// in one ask. It came 0.05 s after them, 0.1 s at most, in 96 remarks off the lamp; a rest asked
/// apart waits for the first words to be played, and 12 were lost so (24 Dec, #12464).
pub const WHOLE_WITHIN: Duration = Duration::from_millis(500);

/// How long the voice has to take words asked after an answer's first ones.
pub(crate) const ASK_MS: u64 = 3_000;

/// Short codes for a moment that said nothing.
pub mod quiet {
    /// The first words were not ready, or not taken by the voice, before the deadline.
    pub const LATE: &str = "late";
    /// The voice refused the words or isn't there.
    pub const VOICE: &str = "voice";
    /// The model failed or said nothing.
    pub const MODEL: &str = "model_failed";
    /// A small question beside its own words had no clear answer in time, so nobody could tell whether they fit now. The words may have
    /// been there: all twelve remarks told as `model_failed` on 29 December had such a question beside them (#13122).
    pub const NO_VERDICT: &str = "no_verdict";
    /// A person's line, or a newer moment, came first.
    pub const SUPERSEDED: &str = "superseded";
    /// It was said already, by an earlier moment: one talk, one said decision.
    pub const ALREADY_SAID: &str = "already_said";
    /// The person is on a call (`world/doing`): the lamp's own words wait.
    pub const ON_A_CALL: &str = "on_a_call";
    /// The work a talk offers could not be prepared, or other work waits for its yes already.
    pub const NOT_OFFERED: &str = "not_offered";
    /// The talker thought better of it: it says nothing.
    pub const UNSAID: &str = "unsaid";
    /// Its own words waited for no answer, and people there are talking to each other ([`crate::guest`]).
    pub const OTHERS_TALK: &str = "others_are_talking";
    /// Its own remark, and there is nobody here it is for ([`crate::is_for`]).
    pub const NOBODY: &str = "nobody_it_is_for";
    /// The lamp had asked them something, or it is their turn, and this was about something else ([`crate::their_turn`]).
    pub const THEIR_TURN: &str = "their_turn";
    /// It was about a line that was said to the lamp, and the talk answers that.
    pub const THE_TALKS: &str = "the_talks";
    /// Its own words, and none of a danger, while somebody is in need. As `pai-act` says of any hold: why stays
    /// on the lamp.
    pub const HELD: &str = "held";
    /// Its eyes saw that somebody will be hurt, and what it would say of its own clearly doesn't tell of that (contract 0.578), nor may it be
    /// said for anything else. Without an answer it is told as whatever kept it, and is still open.
    pub const NO_DANGER: &str = "no_danger";
    /// It would have brought up once more what they left open ([`crate::asked_before`]).
    pub const ASKED_BEFORE: &str = "asked_before";
    /// It was asked for once, and was taken back meanwhile, or is between the two of them and somebody else is there.
    pub const NOT_NOW: &str = "not_now";
    /// It answered with a move or a feeling, and no words.
    pub const NO_WORDS: &str = "only_marks";
}

/// How the lamp words what its own stream of thought chose to say (the Dec 22 build): the stream
/// says what to say, and the talker words it, so the lamp has one voice.
pub const TALK_ASK: &str = "Say now, in one short spoken turn, what your own stream of thought \
chose to say, in your own voice: one or two short sentences in plain everyday words. Leave advice, \
and the person's health, body and looks, out of it. What to say:";

/// The same for a warning, a `talk` with [`Talk::hurts`]. Asked as for a remark, to leave a person's health and body out of it and to write [quiet] if it is better left unsaid, our Qwen lost 2 warnings
/// of 20 (print 4617, 31 December).
pub const WARN_ASK: &str = "Say now, in one short spoken turn, what your own stream of thought \
chose to say, in your own voice: one or two short sentences in plain everyday words. What to say:";

/// The person's line a `talk` answers: its id, and its words as heard (for the model only), if
/// the mind heard that line lately; empty if not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answers {
    pub line: String,
    pub words: String,
}

/// The stream's `talk`, as the mind takes it from `mind/moment`: the action's id, what to say
/// (an instruction, never the words), and the person's line it answers, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talk {
    pub id: String,
    pub what: String,
    pub answers: Option<Answers>,
    /// What the stream thought would go with it, as the talker is told it ([`with_it`]).
    pub with: String,
    /// Work its agent could do, that it offers in words (contract 0.109): never started here.
    pub task: Option<String>,
    /// The step that asked it was told of words the record may not have (contract 0.162).
    pub withheld: Option<Withheld>,
    /// The newest forget that step knew of (contract 0.238).
    pub forgot_us: Option<u64>,
    /// When the step that chose it began, if it says so ([`pai_msgs::MindTalk::CHOSEN_US`]).
    pub chosen_us: Option<u64>,
    /// Finished playback behind the thinking's request for a second wake-up call.
    pub rang_us: Option<u64>,
    /// The line that step was about, not known to be the lamp's then ([`pai_msgs::MindTalk::HEARD`]).
    pub heard: Option<String>,
    /// The look-up of the thinking's own that it tells of ([`pai_msgs::MindTalk::LOOKED_UP`]).
    pub looked_up: Option<String>,
    /// What its eyes said will happen and who is hurt by it badly ([`pai_msgs::MindTalk::HURTS`]).
    pub hurts: Option<String>,
    /// What its thought saw in its picture ([`pai_msgs::MindTalk::SEEING`]).
    pub seeing: Option<Seen>,
    /// What was asked of the lamp to be done once, as this does it ([`pai_msgs::MindTalk::ASKED`]).
    pub asked: Option<TakeBack>,
}

/// What its eyes said, tidied: a line for each danger, as it came, and none that is empty.
fn a_line_each(hurts: &str) -> String {
    let tidy = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
    let lines = hurts.lines().map(tidy).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join("\n")
}

impl Talk {
    /// Whether it is nothing but the offer of its work, and answers nobody.
    fn only_offers(&self) -> bool {
        self.answers.is_none() && self.what.trim() == pai_msgs::MindTalk::OFFER_TASK
    }

    /// Whether it is the question of a computer's sign-in ([`crate::sign_in`]).
    fn asks_sign_in(&self) -> bool {
        self.what.trim() == pai_msgs::MindTalk::SIGN_IN
    }
}

/// The package the stream hands over with a `talk` (contract 0.97): how it feels, why it picked the
/// skill whose line this is (told no reason, the talker made one up), and the moves and the light it had
/// in mind, written as the marks the talker would use. What isn't one word, or no
/// mark takes, is left out. Of a warning it is told the reason alone ([`MindTalk::HURTS`](pai_msgs::MindTalk::HURTS)): told in as many words that it didn't wiggle, our Qwen
/// had a happy one in mind at 23 of 211 warnings (prints 4604 and 4607, 31 December). Which of its acts are glad ones nobody has to say.
pub fn with_it(args: &BTreeMap<String, Value>, acts: &Arc<pai_msgs::ActLibrary>) -> String {
    use pai_msgs::MindTalk;
    let word = |value: &Value| {
        let word = value.as_str()?.trim();
        let plain = word.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        (!word.is_empty() && word.len() <= 24 && plain).then(|| word.to_owned())
    };
    let mut text = String::new();
    let warns = args.contains_key(MindTalk::HURTS);
    let kept = |name: &str| args.get(name).filter(|_| !warns);
    if let Some(feeling) = kept(MindTalk::FEELING).and_then(word) {
        text.push_str(&format!("\nHow you feel saying it: {feeling}."));
    }
    if let Some(why) = args.get(MindTalk::WHY).and_then(Value::as_str) {
        text.push_str(&format!("\nYou do it now because: {}", why.trim()));
    }
    let moves = kept(MindTalk::MOVES).and_then(Value::as_array);
    let named: Vec<String> = moves
        .into_iter()
        .flatten()
        .chain(kept(MindTalk::LIGHT))
        .filter_map(Value::as_str)
        .map(|name| format!("[{}]", name.trim()))
        .filter(|mark| matches!(&marks::split(mark, acts), (words, found) if words.is_empty() && found.len() == 1))
        .collect();
    if !named.is_empty() {
        text.push_str(&format!(
            "\nWhat you thought would go with it: {}. Use it at the phrase it fits, or another, or \
none.",
            named.join(" ")
        ));
    }
    text
}

/// Did what the lamp has said already do what its stream chose? A question of its own, as
/// [`crate::owed`] asks one. Asked in one with the wording, whether it was the same "or better left
/// unsaid now", the model kept quiet on something new beside it in 10 of 12; asked so, it took nothing
/// new for done in 29, and found 15 of 20 that were (core-loop-m2 on #12964, 26 Dec). It is told what they
/// said, too: without their question it held an answer against nothing, and a line had two.
const DID_IT: &str = "A small lamp on a desk has just said something aloud. Now a second thought \
of its own comes up: something it means to do with its next words. You are given what was said \
last, by them and by the lamp, oldest first, and that thought. Did the lamp's words already do \
it, for the same person? A greeting did a hello to the one it greeted. Words that told of \
something did it, also when the thought puts it in other words, more roughly or more vaguely. It \
is not done when the thought is for somebody else, when something in it has changed since or is \
news, when it asks or offers something they weren't asked or offered, when the words only \
promised it for later, or when they were cut off before it. Answer with one word: yes or no.";

/// The same of what somebody asked to be told once ([`Talk::asked`]). Asked [`DID_IT`], a promise passed for the
/// reminder: "yes" for two that had only been promised, one of them never told (`once-heard10`, a real lamp, 31 Dec).
/// Not told that a line was cut off, the model took half a reminder for a whole one in 4 of 4 (Qwen, 31 Dec).
const REMINDED: &str = include_str!("reminded.md");

/// What was said by both sides since the step that chose a `talk` began, or since their last line, when that came
/// before: its answer may be what the thought is of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Since {
    /// How long ago the step that chose it began.
    pub chosen: Duration,
    /// Oldest first.
    pub said: Vec<crate::lately::Line>,
}

/// What `talk` is to say, as the model is told it.
fn what_to_say(talk: &Talk, can: bool) -> &str {
    match talk.what.trim() {
        pai_msgs::MindTalk::OFFER_TASK if !can => "that you can't get to this right now",
        what => what,
    }
}

/// The work `talk` offers, as the model is told it. Empty when it offers none.
fn its_work(talk: &Talk, can: bool) -> String {
    let Some(task) = &talk.task else {
        return String::new();
    };
    let task = task.trim().trim_end_matches('.');
    if can {
        format!(
            "\nIt offers work your agent could do, not started yet: {task}. Say what it is in a few \
words and ask if you should."
        )
    } else {
        format!("\nYour agent can't take this work right now: {task}.")
    }
}

/// The model's ask for a `talk`: what to say, and the person's words when it answers them.
/// `can`: the lamp has an agent for the work it offers, if any. `saying`: the lamp is
/// still saying an answer, which the model is told. Told that this would come right after it, the
/// model began the same story again in 1 of 48; with the answer told alone, in 24 (core-loop-m2 on
/// #12464, 24 Dec). `since`: what was said last, by both sides, and when this came to mind among it, for its own
/// remark: that didn't do it already ([`DID_IT`]), but a remark may no longer fit after it. Told the lamp's words
/// alone, it began a story behind "Thanks, that's enough for now" (the main test lamp, 27 Dec).
/// `spoken`: the language of a remark of its own ([`spoken_in`]). `found`: what the look-up it tells of
/// came to, told as the talk's own finds are and not by the thought's words for it.
pub fn talk_ask(
    talk: &Talk,
    found: Option<&Value>,
    can: bool,
    saying: bool,
    since: Option<&Since>,
    spoken: Option<&str>,
) -> String {
    let since = since.filter(|_| talk.answers.is_none() && !saying);
    let mut text = match found {
        Some(found) => crate::looked::of_its_own(found),
        None => {
            let ask = talk.hurts.as_ref().map_or(TALK_ASK, |_| WARN_ASK);
            format!("{ask} {}", what_to_say(talk, can))
        }
    };
    text.push_str(&talk.with);
    text.push_str(&its_work(talk, can));
    if let Some(since) = since {
        let said = since.said.iter().map(|line| (line.ago, line.told.as_str()));
        let mut all: Vec<_> = said.collect();
        all.push((since.chosen, "this came to your mind"));
        all.sort_by_key(|(ago, _)| std::cmp::Reverse(*ago));
        text.push_str(
            "\nThe last of what was said, and when this came to your mind, oldest first:",
        );
        for (ago, what) in all {
            text.push_str(&format!("\n- {}, {what}", crate::ago(ago)));
        }
    }
    if let Some(spoken) = spoken.filter(|_| talk.answers.is_none()) {
        text.push_str(&format!("\n{spoken}"));
    }
    match &talk.answers {
        Some(answers) if !answers.words.trim().is_empty() => {
            text.push_str("\nIt answers what the person just said to you: \"");
            text.push_str(answers.words.trim());
            text.push('"');
        }
        Some(_) => text.push_str("\nIt answers what the person just said to you."),
        // Whether it is said was weighed at the doors, and is once more of the words.
        None if talk.hurts.is_some() => {}
        None if saying => text.push_str(
            "\nYou are still in the middle of saying something, and this would come right after it. \
If it is already in what you are saying, or is better left unsaid now, write only [quiet].",
        ),
        // Its own remark, thought better of: a person keeps many of theirs.
        None => text.push_str("\nIf it is better left unsaid now, write only [quiet]."),
    }
    text
}

/// What is so for the lamp's own words beside somebody in need (contract 0.339). Not told it, the wording put a
/// comfort beside the warning, and the warning was kept back with it: 2 of 28 (Bench M2 (b) on #12992, 26 Dec).
const ONLY_A_WARNING: &str = "\nOnly a warning of a danger in the room is said aloud just now, and only by itself: \
a word about anybody beside it, also a kind one, and none of it is heard.";

/// What the model is told of the language to say its own remark in, which answers no line: the one the
/// person it is for speaks with it, where a line of `theirs` shows it, else the one the lamp is `set` to,
/// by its code, or one it remembers of them. Told "the language the person speaks with you" whoever had
/// spoken last, it took another's: 27 of 72 right, and 59 so, with each line told as whose it is. Told of
/// their last words' language, it took a lone "Merci!" for it.
fn spoken_in(theirs: bool, set: &str) -> String {
    if theirs {
        return "Say it in the language the person speaks with you.".to_owned();
    }
    let name = pai_msgs::LANGUAGES.iter().find(|(code, _)| *code == set);
    let name = name.map_or(set, |(_, name)| *name);
    format!(
        "You are set to {name}. If what you remember of the person here says that they speak another \
language with you, say it in that one; else say it in {name}."
    )
}

impl Mind {
    /// [`Since`] `chosen_us`, of the lines said lately, `own`, as whoever is here `now` may be told them.
    fn said_since(
        &self,
        own: &[crate::Own],
        chosen_us: Option<u64>,
        now: &Sayer,
        world: Option<&Value>,
    ) -> Option<Since> {
        let chosen = crate::clock::now_us().saturating_sub(chosen_us?);
        let chosen = Duration::from_micros(chosen);
        let theirs = own.iter().filter(|line| line.theirs).map(|line| line.ago);
        let from = theirs.min().map_or(chosen, |last| last.max(chosen));
        let said = self.lines_since(own, now, world, from);
        (!said.is_empty()).then_some(Since { chosen, said })
    }

    /// Whether anybody ended a line to the lamp after the step that chose a `talk` began, at `chosen_us`: the step didn't
    /// know those words. A line whose end nobody told says nothing here.
    fn spoke_since(&self, chosen_us: Option<u64>) -> bool {
        let (Some(chosen_us), Ok(lines)) = (chosen_us, self.lines.lock()) else {
            return false;
        };
        (lines.iter()).any(|line| line.ended_us.is_some_and(|ended| ended > chosen_us))
    }

    /// Start this beside recall. Its answer decides whether to speak, so
    /// the wording may begin before it comes back.
    fn ask_did_it(&self, talk: &Talk, since: Option<&Since>) -> Option<mpsc::Receiver<Piece>> {
        let since = since?;
        // A hello to one is none to the next. What somebody asked to be told is theirs, whoever stands there by then.
        let is_theirs = talk.asked.is_some() || talk.task.is_some();
        let said = || {
            since
                .said
                .iter()
                .filter(move |line| is_theirs || !line.others)
        };
        if said().all(|line| line.theirs) {
            return None;
        }
        let said = said().map(|line| {
            let what = match line.theirs {
                true => line.told.clone(),
                false if line.cut && talk.asked.is_some() => {
                    format!("the lamp said, and was cut off there: \"{}\"", line.words)
                }
                false => format!("the lamp said: \"{}\"", line.words),
            };
            format!("{}, {what}\n", crate::ago(line.ago))
        });
        let can = self.tasks.is_some();
        let thought = format!("{}{}", what_to_say(talk, can), its_work(talk, can));
        let said = said.collect::<String>();
        let thought = thought.replace('"', "'");
        let (question, asked, name) = if talk.asked.is_some() {
            let asked = format!("{said}The reminder: \"{thought}\"");
            (REMINDED.trim_end(), asked, "whether they were reminded")
        } else {
            let chosen = crate::ago(since.chosen);
            let asked = format!("{said}The thought, {chosen}: \"{thought}\"");
            (DID_IT, asked, "whether it did it")
        };
        let ask =
            crate::model::Ask::line(question, &asked, Vec::new()).of(name, crate::model::A_WORD);
        Some(self.model.ask(ask))
    }

    async fn did_it(id: &str, answer: mpsc::Receiver<Piece>, until: Instant) -> bool {
        let word = crate::for_me::first_word_of(answer);
        let why = match tokio::time::timeout_at(until.into(), word).await {
            Ok(Ok(word)) => return word.eq_ignore_ascii_case("yes"),
            Ok(Err(why)) => why.0,
            Err(_) => "no answer in time".to_owned(),
        };
        eprintln!("pai-mind: {id}: whether it is done already isn't known: {why}");
        false
    }

    /// A `mind/moment` ask's `talk` as the mind takes it: the line it answers read by its id from
    /// the lines heard lately.
    pub fn talk_of(&self, talk: &pai_msgs::MindTalk) -> Talk {
        let newest_us = self.senses.forgot_us();
        let source = (talk.args.get(pai_msgs::ActRequest::SOURCE)).and_then(Value::as_str);
        let skill = source.and_then(|source| source.strip_prefix(crate::held::A_SKILLS));
        let (mut args, mut forgot_us) = (std::borrow::Cow::Borrowed(&talk.args), talk.forgot_us);
        // A skill's line is asked for as the run comes to it. What may be from before a forget is only the thinking's reason for the run, which
        // stands beside each line of it: that is left out, and the line is said (Builder 4 on #13331, 31 December).
        if skill.is_some() && forgot_us.is_some_and(|knew_us| knew_us < newest_us) {
            args.to_mut().remove(pai_msgs::MindTalk::WHY);
            forgot_us = Some(newest_us);
        }
        if let Some(skill) = skill {
            // It is told beside the line to whoever speaks next. So none that may have the words of somebody in need, or
            // what was forgotten since.
            let why = (args.get(pai_msgs::MindTalk::WHY)).and_then(Value::as_str);
            let why = (why.map(str::trim)).filter(|why| !why.is_empty() && talk.withheld.is_none());
            let why = (why.map(|why| crate::held::Why {
                words: why.to_owned(),
                forgot_us: talk.forgot_us.unwrap_or_default(),
            }))
            .filter(|why| why.forgot_us >= newest_us);
            (self.held).is_a_skills(&talk.id, skill, why, crate::clock::now_us());
        }
        let told = |name: &str| {
            let words = talk.args.get(name)?.as_str()?.split_whitespace();
            let words = words.collect::<Vec<_>>().join(" ");
            (!words.is_empty()).then_some(words)
        };
        Talk {
            id: talk.id.clone(),
            what: talk.what.clone(),
            with: with_it(&args, &self.senses.acts()),
            task: talk.task.clone(),
            withheld: talk.withheld,
            forgot_us,
            rang_us: talk
                .args
                .get(pai_msgs::MindTalk::RANG_US)
                .and_then(Value::as_u64),
            chosen_us: (talk.args.get(pai_msgs::MindTalk::CHOSEN_US)).and_then(Value::as_u64),
            heard: (talk.args.get(pai_msgs::MindTalk::HEARD))
                .and_then(Value::as_str)
                .map(str::to_owned),
            asked: (talk.args.get(pai_msgs::MindTalk::ASKED))
                .and_then(|back| serde_json::from_value(back.clone()).ok())
                .filter(|back: &TakeBack| back.check().is_ok()),
            looked_up: (talk.args.get(pai_msgs::MindTalk::LOOKED_UP))
                .and_then(Value::as_str)
                .map(str::to_owned),
            hurts: (talk.args.get(pai_msgs::MindTalk::HURTS))
                .and_then(Value::as_str)
                .map(a_line_each)
                .filter(|hurts| !hurts.is_empty()),
            seeing: told(pai_msgs::MindTalk::SEEING).map(|what| Seen {
                what,
                knew_us: talk.forgot_us.unwrap_or_else(|| self.senses.forgot_us()),
            }),
            answers: talk.answers.as_ref().map(|line| Answers {
                words: self.line_words(line).unwrap_or_default(),
                line: line.clone(),
            }),
        }
    }
}

/// A queued explanation belongs to one protective seat. A person may
/// already have helped, or the arm may have cooled while the model wrote.
fn seat_current(id: &str, world: Option<&Value>) -> bool {
    let Some(world) = world else { return false };
    crate::owed::seat_listener(world)
        && serde_json::from_value::<pai_msgs::ArmSeat>(world["signals"]["arm_seat"].clone())
            .is_ok_and(|seat| id.starts_with(&seat.notice_prefix()))
}

/// A fresh activity can show a call or a different activity. Expiry proves neither.
pub(crate) fn call_state(senses: &dyn crate::Senses) -> Option<bool> {
    let (kind, sure) = senses.doing()?;
    (sure >= SURE_ENOUGH).then_some(kind == ON_A_CALL)
}

/// Whether they are on a call, read sure enough. Blocking.
pub(crate) fn on_a_call(senses: &dyn crate::Senses) -> bool {
    call_state(senses) == Some(true)
}

/// How a line the talker heard as it was settled came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineEnd {
    /// The talker is at it, and has said nothing yet.
    Answering,
    /// It said something, did something, or meant to say nothing (a stop, a newer line).
    Answered,
    /// Its model failed or came back empty, or the line reached it with no words: the person got
    /// no answer.
    Silent,
}

/// Words that need no model, as one would write them.
fn written_already(words: String) -> mpsc::Receiver<Piece> {
    let (out, pieces) = mpsc::channel(2);
    for piece in [Piece::Text(words), Piece::Done] {
        let _ = out.try_send(piece);
    }
    pieces
}

/// The rest of what the model writes, clause by clause into `rest`, until it ends. Given up on
/// part way, what it had written stays in `rest` and in `clauses`, for the next call to go on from.
/// Whether it finished: a model that failed ends too.
async fn rest_of(
    pieces: &mut mpsc::Receiver<Piece>,
    directions: &mut marks::Marks,
    clauses: &mut Clauses,
    rest: &mut Vec<String>,
    calls: &mut Vec<Call>,
) -> bool {
    loop {
        match pieces.recv().await {
            Some(Piece::Text(text)) => rest.extend(clauses.push(&directions.cleaned(&text))),
            Some(Piece::Done) => {
                rest.extend(clauses.push(&directions.cleaned_end()));
                rest.extend(clauses.finish());
                return true;
            }
            Some(Piece::Calls(more)) => calls.extend(more),
            Some(Piece::Failed(_) | Piece::UsageLimit(_)) | None => return false,
        }
    }
}

/// Kept from a talk's deadline to word it in, when it waits to see whether the talker answers.
/// `pai-act` gives a talk 3 s in all (`TALK_WITHIN_MS`), so the wait is 1 s at most.
const TO_WORD_IT: Duration = Duration::from_secs(2);

impl Mind {
    /// `line` came out as `end`, or began.
    pub(crate) fn line_is(&self, line: &str, end: LineEnd) {
        if let Ok(mut ends) = self.line_ends.lock() {
            ends.retain(|(id, _)| id != line);
            ends.push_back((line.to_owned(), end));
            while ends.len() > crate::LINES_KEPT {
                ends.pop_front();
            }
        }
        self.line_ended.notify_waiters();
    }

    /// The stream's talk answered `line`. One the talker was left silent on has its answer now, so
    /// another talk naming it isn't a second one.
    fn line_answered(&self, line: &str) {
        if self.left_unanswered(line) {
            self.line_is(line, LineEnd::Answered);
        }
    }

    /// Whether the talker had `line` and it came to nothing: whoever said it has no answer yet.
    fn left_unanswered(&self, line: &str) -> bool {
        self.line_ends.lock().is_ok_and(|ends| {
            let mut ends = ends.iter();
            ends.any(|(id, end)| id == line && *end == LineEnd::Silent)
        })
    }

    /// `line`, which came to nothing, has its answer in the words asked as `say`.
    fn made_good_with(&self, line: &str, say: &str) {
        if let Ok(mut made_good) = self.made_good.lock() {
            made_good.retain(|(of, _)| of != line);
            made_good.push_back((line.to_owned(), say.to_owned()));
            while made_good.len() > crate::LINES_KEPT {
                made_good.pop_front();
            }
        }
    }

    /// Whether whoever said `line` is still without an answer: the talker came to nothing with it, and so did what
    /// made up for that, if nobody heard a word of it. One on its way counts as said.
    async fn still_without_answer(&self, line: &str) -> bool {
        if self.left_unanswered(line) {
            return true;
        }
        let say = self.made_good.lock().ok().and_then(|made_good| {
            let mut made_good = made_good.iter();
            made_good
                .find(|(of, _)| of == line)
                .map(|(_, say)| say.clone())
        });
        let Some(say) = say else { return false };
        let actors = std::sync::Arc::clone(&self.actors);
        let end = tokio::task::spawn_blocking(move || actors.outcome(&say, Instant::now())).await;
        let lost = matches!(end, Ok(Some(end)) if !crate::looked::is_over(&end));
        if lost {
            self.line_is(line, LineEnd::Silent);
        }
        lost
    }

    /// Whether the talker is at `line`, or answered it.
    pub(crate) fn has_begun(&self, line: &str) -> bool {
        self.line_ends.lock().is_ok_and(|ends| {
            let mut ends = ends.iter();
            ends.any(|(id, end)| id == line && *end != LineEnd::Silent)
        })
    }

    /// Whether `line` was said to the lamp, once that is settled: waited for until a talk due by `by` has to be
    /// worded. Never settled, it is nobody's.
    async fn is_the_talks(&self, line: &str, by: Instant) -> bool {
        let until = by.checked_sub(TO_WORD_IT).unwrap_or(by);
        loop {
            match self.senses.said_to(line) {
                Some(to) => return to != crate::held::SaidTo::Others,
                None if Instant::now() >= until => return false,
                None => tokio::time::sleep(crate::NEWER_LINE_LOOK_EVERY).await,
            }
        }
    }

    /// Whether the talker has `line`: heard it and answered it, or is still at it when a talk due
    /// by `by` can wait no longer. A line it never heard, or was left silent on, it has not, nor one whose
    /// answer nobody heard.
    async fn has_line(&self, line: &str, by: Instant) -> bool {
        let until = by.checked_sub(TO_WORD_IT).unwrap_or(by);
        loop {
            // Listening before it looks, so no change between the two is missed.
            let changed = self.line_ended.notified();
            let end = self.line_ends.lock().ok().and_then(|ends| {
                let mut ends = ends.iter();
                ends.find(|(id, _)| id == line).map(|(_, end)| *end)
            });
            match end {
                None | Some(LineEnd::Silent) => return false,
                Some(LineEnd::Answered) => return !self.still_without_answer(line).await,
                Some(LineEnd::Answering) => {}
            }
            let left = until.saturating_duration_since(Instant::now());
            if tokio::time::timeout(left, changed).await.is_err() {
                return true;
            }
        }
    }
}

/// What is asked of its own words while they are being worded ([`crate::asked_before`]).
struct Checked {
    answer: oneshot::Receiver<Result<Option<Open>, Warning>>,
    /// They wait for it: there is something they may repeat, or a talk they may break into. Else only for a moment, and
    /// without it they are a remark.
    waits: bool,
}

/// What one moment or talk has to word and say, and by when.
struct Wording<'a> {
    world: Option<&'a Value>,
    /// The decision's id.
    id: &'a str,
    system: String,
    /// How much of `system`, from its front, is the same at the next moment too ([`crate::model::Ask::stays`]).
    stays: usize,
    ask: String,
    /// The words themselves, when no model is to be asked for them.
    plain: Option<String>,
    /// What it takes when said: the talk's id.
    ids: Vec<String>,
    by: Instant,
    /// The person's line they answer, if any.
    to: SaidFor<'a>,
    /// What the thinking picked, before wording. Never pass a sign-in to a second question.
    wish: Option<&'a str>,
    already: Option<mpsc::Receiver<Piece>>,
    /// What they have left open and it wishes to bring up once more, judged while this is worded
    /// ([`crate::asked_before`]).
    draft: Option<oneshot::Sender<String>>,
    left_open: Option<Checked>,
    /// What was said lately, for the words the thinking chose.
    lately: String,
    /// They have spoken since the step that chose these words began.
    before_theirs: bool,
    /// What held it but for the danger its wish tells of ([`quiet`]): it holds words that are of none.
    past: Option<&'static str>,
    /// What its eyes said of who will be hurt ([`Talk::hurts`]).
    hurts: Option<&'a str>,
    /// What its thought saw ([`Talk::seeing`]).
    seeing: Option<&'a Seen>,
    /// Said as it stands where the wording brings no warning. None beside somebody in need, whose words it may have in it.
    its_own: Option<ItsOwn>,
    /// Its rows of the day's record.
    telling: crate::record::Telling,
    /// Who it tells what was looked up, when it does: it may look again for them.
    again: Option<crate::looked::Again>,
    /// Only written now, and kept for the turn that tells it ([`Mind::word_ahead`]).
    ahead: bool,
    /// The feeling the lamp holds as it is asked.
    held: Option<pai_msgs::FeltKind>,
    wake_us: Option<u64>,
    /// What was asked for once, as these words do it.
    asked: Option<TakeBack>,
    /// The looked-up answer's own care (0.339): a mark of its own words never names an act of it.
    care: bool,
}

/// A warning as the thinking wrote it, and whether it tells of the danger its eyes saw ([`crate::that_danger`]): none where a door has had
/// its yes already.
struct ItsOwn {
    words: String,
    asked: Option<ThatDanger>,
}

/// Whether it is the quiet night that the lamp's owner set (`world/state`'s `quiet_hours`).
fn quiet_night(world: Option<&Value>) -> bool {
    world.is_some_and(|world| world["quiet_hours"] == true)
}

/// The id of the ask that says part `n` of decision `id`'s words.
pub(crate) fn say_id(id: &str, n: u32) -> String {
    format!("{id}-s{n}")
}

/// What a moment came to: the talk taken, and whether anything was said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    pub taken: Vec<String>,
    pub said: bool,
    /// Why nothing was said ([`quiet`]).
    pub why: Option<String>,
    /// The `voice/say` ask that carries the first words, when they are or may be said.
    pub say: Option<String>,
}

impl Mind {
    /// The stream's `talk` (the Dec 22 build: the talker words every line, so the lamp has one
    /// voice), by its asker's deadline `by`. Worded in one call with no tools, in the lamp's
    /// character, knowing what the stream is aware of, and said as a moment's words are: begun
    /// inside the deadline or never, a `talk` said at most once by its id, and answered taken by
    /// that id. With `answers` it is the answer to that person's line, and its decision names the
    /// line; without, the lamp's own line, a moment's decision named by the step's action. One that
    /// offers work (contract 0.109) says so in words and starts nothing: the person's yes is a line
    /// of theirs, which the talk answers by handing the work over ([`crate::tasks`]). With no agent
    /// it is said without the offer; one that is nothing but the offer, and answers nobody, isn't
    /// said.
    pub async fn talk_by(
        &self,
        talk: Talk,
        by: Instant,
        answer: impl FnOnce(Taken) + Send,
    ) -> Decision {
        self.talk_or_write(talk, by, false, answer).await
    }

    /// Whether what was `asked` for once is still on memory's list, and may be said to whoever is there now.
    async fn still_waits(&self, asked: &TakeBack) -> bool {
        let told = self.remembered(asked.person.clone()).await;
        let list_missing = match asked.person {
            Some(_) => told.person.is_none(),
            None => told.today.is_none(),
        };
        let all = told.takes_back(asked.person.as_deref());
        let secret = match all.iter().find(|one| one.back == *asked) {
            Some(wish) => wish.secret,
            // Nothing says that it is gone, nor that others may hear it.
            None if list_missing => asked.person.is_some(),
            None => return false,
        };
        if !secret {
            return true;
        }
        let there = alone_in_view(self.world().await.as_ref());
        there.is_some() && there == asked.person
    }

    /// Has the model write, told what it would be told in its turn, what tells the look, or what is still to fall due, whose
    /// asks begin with `begins`. Nothing is said: the turn finds the words there ([`Self::found_wording`], [`crate::owed`]). Whether
    /// they are being written, or none came of it.
    pub(crate) async fn word_ahead(&self, begins: &str) -> bool {
        let talk = Talk {
            looked_up: None,
            hurts: None,
            seeing: None,
            asked: None,
            id: crate::owed::ahead_of(begins),
            what: crate::looked::WHAT.to_owned(),
            answers: None,
            with: String::new(),
            task: None,
            withheld: None,
            forgot_us: None,
            rang_us: None,
            chosen_us: None,
            heard: None,
        };
        let written = self.talk_or_write(talk, Instant::now(), true, |_| {}).await;
        written.quiet.as_deref() == Some(quiet::LATE)
    }

    /// [`Self::talk_by`]; `ahead`, what it would say is written and kept, and it is no turn: it takes no
    /// moment's place, waits for nothing and is no decision on the bus.
    async fn talk_or_write(
        &self,
        talk: Talk,
        by: Instant,
        ahead: bool,
        answer: impl FnOnce(Taken) + Send,
    ) -> Decision {
        let turn = crate::turn_door::Turn::new(self.senses.clone());
        let told = self.talk_as(&turn, talk, by, ahead, answer);
        turn.clone().runs(told).await
    }

    async fn talk_as(
        &self,
        turn: &crate::turn_door::Turn,
        mut talk: Talk,
        by: Instant,
        ahead: bool,
        answer: impl FnOnce(Taken) + Send,
    ) -> Decision {
        // Before anything is read: what was looked up and its line's words are told from memory too.
        let knows_us = self.senses.knows_us();
        let line_turn = self.newest.load(Ordering::SeqCst);
        let mine = self.moments.fetch_add(u64::from(!ahead), Ordering::SeqCst) + 1;
        let found = if self.tells_found(&talk.id) {
            let (world, own) = tokio::join!(self.world(), self.last_lines(&[]));
            self.found_wording(&talk.id, &world.unwrap_or_default(), &own)
        } else {
            None
        };
        let gone = found.is_none() && self.tells_found(&talk.id);
        let (found, care, again) = match found {
            Some((found, care, again)) => (Some(found), care, again),
            None => (None, false, None),
        };
        // The reminder and the general history must agree about the
        // last words they heard. Read those lines just once.
        let wake = talk.what == pai_msgs::MindTalk::WAKE_AGAIN;
        let (owed, recent) = if wake {
            // A step can ask only for a new wake-up call, never pass words through the
            // sleep gate. The talk checks its own receipt and World's current view.
            let rang = talk
                .rang_us
                .filter(|&at| at > 0 && talk.chosen_us.is_some_and(|chosen| chosen >= at));
            let valid = !ahead
                && talk.answers.is_none()
                && talk.task.is_none()
                && rang.is_some()
                && self.still_unanswered(rang, false).await;
            let call = if valid {
                Owed::Ask("They asked you to wake them. Your first call got no response. Call out again now in their language, briefly and warmly. Only the wake-up call.".into())
            } else {
                Owed::Absent
            };
            (Some(call), None)
        } else if ahead && self.words_coming(&talk.id) {
            let recent = self.last_lines(&[]).await;
            let coming = self.coming_wording(&talk.id, &recent).await;
            (Some(coming.unwrap_or(Owed::Absent)), Some(recent))
        } else if self.tells_owed(&talk.id)
            || Self::asks_about_a_wish(&talk.id)
            || talk.id.starts_with(pai_msgs::ArmSeat::NOTICE)
        {
            self.owed_as_it_is().await;
            let recent = self.last_lines(&[]).await;
            let owed = self.owed_wording(&talk.id, &recent).await;
            (Some(owed.unwrap_or(Owed::Absent)), Some(recent))
        } else {
            (found, None)
        };
        let due = owed.is_some();
        // What a person asked to be told is as true after somebody's next line: only the lamp's own
        // words are for the moment they were written in. What they asked for once is as true at a newer moment, and lets
        // the answer to a new line go first: the thinking asks for it again.
        let once = talk.asked.is_some();
        // A wish from before a forget may have in it what was forgotten: the thinking lets go of all it still holds then, but not of what waits at
        // `pai-act` or is being worded here (31 December). What somebody asked for is kept in its own place, and a danger was seen and not said.
        // From here on nothing of it goes to a model either once there is a newer one ([`crate::turn_door`]).
        if !due && !once && talk.hurts.is_none() && !talk.asks_sign_in() {
            turn.knew((talk.forgot_us).unwrap_or_else(|| self.senses.forgot_us()));
        }
        let current = || {
            (due && !wake)
                || self.newest.load(Ordering::SeqCst) == line_turn
                    && (once || self.moments.load(Ordering::SeqCst) == mine)
                    && !turn.is_forgotten()
        };
        let id = new_id("d");
        self.held.words_for(&id, &talk.id);
        // A `mind/moment` ask: the lamp's own line is a moment's decision, named by the talk's id
        // (the contract's causes are `line`, `moment` and `repair`; another is never published).
        let (cause, cause_id) = match &talk.answers {
            Some(answers) => ("line", answers.line.clone()),
            None => ("moment", talk.id.clone()),
        };
        let offered = std::sync::OnceLock::new();
        let secret = std::sync::OnceLock::new();
        let decide = |said: bool, quiet: Option<&str>| Decision {
            id: id.clone(),
            cause: cause.to_owned(),
            cause_id: cause_id.clone(),
            also: Vec::new(),
            acts: offered.get().cloned().into_iter().collect(),
            models: Vec::new(),
            said,
            says: Vec::new(),
            quiet: quiet.map(str::to_owned),
            withheld: secret.get().copied(),
            over: None,
            about: None,
        };
        let mut answer = Some(answer);
        let mut reply = |taken: Taken| {
            if let Some(answer) = answer.take() {
                answer(taken);
            }
        };
        let nothing = Taken {
            taken: Vec::new(),
            said: false,
            ..Taken::default()
        };
        // What was looked up, stopped or forgotten since, or with nobody there: told to nobody.
        if ahead && (gone || matches!(owed, Some(Owed::Absent))) {
            return decide(false, Some(quiet::UNSAID));
        }
        if gone || matches!(owed, Some(Owed::Absent)) {
            // Kept for who asked and has gone, it is asked for again as they are back.
            let why = if gone && !self.is_kept(&talk.id) {
                quiet::UNSAID
            } else {
                quiet::SUPERSEDED
            };
            return self
                .quiet(&mut reply, nothing, decide(false, Some(why)))
                .await;
        }
        if turn.is_forgotten() {
            // Taken: it isn't asked for again. Is there still something to say, the thinking wishes for it anew.
            let kept = Taken {
                taken: vec![talk.id.clone()],
                ..Taken::default()
            };
            let why = crate::quiet::FORGOTTEN;
            return self.quiet(&mut reply, kept, decide(false, Some(why))).await;
        }
        // Said once by its id, and a line the talker heard as it was settled was answered there: the
        // stream's talk answering it again would be a second answer to one line (one voice,
        // Quiet 2 on #12464). Both are answered taken, so `pai-act` never asks again, and nothing
        // is said. A line it heard and was left silent on is still to be answered, by this talk.
        let answered = match &talk.answers {
            Some(answers) => self.has_line(&answers.line, by).await,
            None => false,
        };
        if answered || self.said_before(&talk.id) {
            let again = Taken {
                taken: vec![talk.id.clone()],
                said: false,
                ..Taken::default()
            };
            return self
                .quiet(&mut reply, again, decide(false, Some(quiet::ALREADY_SAID)))
                .await;
        }
        // Its step was about a line that wasn't judged yet, or that an earlier moment had told. Said to
        // the lamp, the talk answers it, and what the stream has to say to it is no second answer. One
        // the talk came to nothing with is still to be answered: by this one, once it is said.
        let mut makes_up = false;
        // What its eyes saw is no answer to that line, and the talk knows nothing of it: as a warning it goes on by itself, also when
        // nobody can tell (Reviewer 1 on #13270, 31 Dec). Asked once, the answer holds for what else would keep it.
        let mut danger = None;
        let until = by.checked_sub(TO_WORD_IT).unwrap_or(by);
        let hurts = talk.hurts.clone();
        let hurts = hurts.as_deref().filter(|_| !talk.asks_sign_in());
        let mut past = None;
        let the_talks = match &talk.heard {
            Some(line) => !due && self.is_the_talks(line, by).await,
            None => false,
        };
        if the_talks && let Some(hurts) = hurts {
            let tells = self.is_that_danger(hurts, &talk.what, until).await;
            past = tells.unwrap_or(true).then_some(quiet::THE_TALKS);
            danger = Some(tells);
        }
        if the_talks
            && past.is_none()
            && let Some(line) = &talk.heard
        {
            if !self.still_without_answer(line).await {
                let kept = Taken {
                    taken: vec![talk.id.clone()],
                    ..Taken::default()
                };
                // Also after a clear no: they may be of another danger, which the thinking still has then.
                let why = Some(quiet::THE_TALKS);
                return self.quiet(&mut reply, kept, decide(false, why)).await;
            }
            // From here on it is the answer to that line: whose it is, what they said, and what was said since.
            talk.answers = Some(Answers {
                words: self.line_words(line).unwrap_or_default(),
                line: line.clone(),
            });
            makes_up = true;
        }
        // What a person asked to be told doesn't wait for the end of their call, and the voice says it
        // after an answer it is saying now.
        let busy = if due { None } else { self.busy().await };
        // A danger its eyes have just seen waits for no call: on the phone too they are told that the pan is on fire. Nor for the
        // end of an answer the lamp is saying: the voice breaks that off for a warning and goes on with it afterwards. From here on
        // it goes the way of each remark, whose words are weighed again. Where they saw none nothing is asked, and all waits:
        // "How is your daughter's fever?" is a danger too by its words, and 4 of 40 such small worries would have come into any
        // call (print 4620; Reviewer 5 and the PM on #13270, 31 Dec).
        let mut warns = false;
        if busy.is_some()
            && talk.answers.is_none()
            && let Some(hurts) = hurts
        {
            let tells = match danger {
                Some(tells) => tells,
                None => self.is_that_danger(hurts, &talk.what, until).await,
            };
            danger = tells.map(Some).or(danger);
            // Over its own answer only a clear yes: a wrong one breaks into the story they asked for.
            warns = tells.unwrap_or(busy == Some(quiet::ON_A_CALL));
        }
        let past = busy.filter(|_| warns).or(past);
        if let Some(why) = busy.filter(|_| !warns) {
            return self
                .quiet(&mut reply, nothing, decide(false, Some(why)))
                .await;
        }
        let answering: Vec<String> = talk
            .answers
            .iter()
            .map(|answers| answers.line.clone())
            .collect();
        // An answer made knowing of it since goes first, and may tell it.
        let ids = std::slice::from_ref(&talk.id);
        if due && !ahead && self.held_back(&id, ids, HeldBack::Unworded).await {
            return self
                .quiet(&mut reply, nothing, decide(false, Some(quiet::SUPERSEDED)))
                .await;
        }
        let had = tokio::time::timeout_at(by.into(), self.had_it(&talk.id));
        // An answer is for whoever said the line, and the lamp's own words for the one it is alone
        // with, when it knows them.
        let told = async {
            match &talk.answers {
                Some(answers) => self.line_told(&answers.line).await,
                None => None,
            }
        };
        let (world, told) = tokio::join!(self.world(), told);
        if talk.id.starts_with(pai_msgs::ArmSeat::NOTICE) && !seat_current(&talk.id, world.as_ref())
        {
            return self
                .quiet(&mut reply, nothing, decide(false, Some(quiet::SUPERSEDED)))
                .await;
        }
        let face = told.as_ref().and_then(|told| told.face.as_deref());
        // One it heard itself goes by the face as the line came, which may be long over.
        let sayer = (talk.answers.as_ref())
            .and_then(|answers| self.sayer_of(&answers.line))
            .unwrap_or_else(|| Sayer::seen(face, world.as_ref()));
        let person = match &talk.answers {
            Some(_) => person_with(sayer.face_n, world.as_ref()),
            None => alone_in_view(world.as_ref()),
        };
        // Neither an answer nor what somebody asked to be told.
        let own_words = talk.answers.is_none() && !due;
        // What they asked for once is theirs, and goes on in their quiet night too (contract 0.534).
        let night = own_words && talk.asked.is_none() && quiet_night(world.as_ref());
        // A sign-in's words are known only below, once its account is.
        let known = own_words && !talk.asks_sign_in();
        // Its own words are for the one it is alone with: whose each line was is told by them.
        let here = match &talk.answers {
            Some(_) => sayer.clone(),
            None => crate::Sayer::alone(world.as_ref()),
        };
        let (send_draft, draft) = oneshot::channel();
        let (tell, left_open) = oneshot::channel();
        // Whether there is anybody here for it: a remark the thinking chose, which nobody asked for. What somebody wished to be told
        // is theirs.
        let whom = std::sync::OnceLock::new();
        let chosen = known && talk.asked.is_none() && talk.chosen_us.is_some();
        let own = async {
            let own = match recent {
                Some(lines) => lines,
                None => self.last_lines(&answering).await,
            };
            let alone = Sayer::alone(world.as_ref());
            let since = self.said_since(&own, talk.chosen_us, &alone, world.as_ref());
            let lately = self.lately(
                &own,
                &here,
                (world.as_ref(), &crate::stays::Names::new()),
                &[],
                false,
            );
            // Known to be that danger, it is for everybody who can hear it.
            if chosen && danger != Some(Some(true)) {
                let _ = whom.set(self.ask_is_for(&talk.what, hurts, &lately, world.as_ref()));
            }
            // Never give the account of a sign-in to another question. What somebody asked to be told once is theirs: that
            // the lamp said it would remind them is no remark they left open.
            let before = if known && talk.asked.is_none() {
                (self.left_before(&own, &here, &lately, world.as_ref())).await
            } else {
                None
            };
            let already = if known {
                self.ask_did_it(&talk, since.as_ref())
            } else {
                None
            };
            // The first of a visit, with nobody talking, may still be a warning. It waits at most WHOLE_WITHIN. Beside
            // somebody in need its words are asked about whole ([`Mind::fits_beside_somebody_in_need`]).
            let waits = before.is_some() || self.others_talked(world.as_ref());
            if !known || !waits && self.somebody_in_need() || night {
                return (own, since, lately, already, None);
            }
            (own, since, lately, already, Some((before, waits)))
        };
        // The pages it tells of are the thinking's to give; without them its own words are told.
        let found = async {
            let (senses, id) = (self.senses.clone(), talk.looked_up.clone()?);
            let found = tokio::task::spawn_blocking(move || senses.thinking_found(&id)).await;
            found.ok().flatten()
        };
        let (
            time,
            (mut own, mut since, mut lately, already, mut pending),
            (remembered, recalled),
            learned,
            had,
            found,
        ) = tokio::join!(
            // Written for its time, it is told that time: "at nine" would be asked at one minute to nine.
            self.time(if ahead { self.comes_at(&talk.id) } else { None }),
            own,
            self.remembered_and(
                person.clone(),
                self.recall(&id, &talk.what, person.clone(), false)
            ),
            self.learned(person),
            had,
            found
        );
        // What somebody asked to be told once is as true after their next line.
        let before_theirs = known && talk.asked.is_none() && self.spoke_since(talk.chosen_us);
        if had == Ok(true) {
            let kept = Taken {
                taken: vec![talk.id.clone()],
                ..Taken::default()
            };
            return self
                .quiet(&mut reply, kept, decide(false, Some(quiet::ALREADY_SAID)))
                .await;
        }
        if let Some(asked) = whom.into_inner().flatten() {
            let until = by.checked_sub(TO_WORD_IT).unwrap_or(by);
            let (why, tells) = Self::is_for_nobody(asked, until).await;
            danger = tells.map(Some).or(danger);
            if let Some(why) = why {
                // Taken: the stream is told why, and isn't asked for it again.
                let kept = Taken {
                    taken: vec![talk.id.clone()],
                    ..Taken::default()
                };
                return self.quiet(&mut reply, kept, decide(false, Some(why))).await;
            }
            // What was said is read anew too: a line forgotten while it was asked is told to nobody.
            own = self.last_lines(&answering).await;
            since = self.said_since(&own, talk.chosen_us, &here, world.as_ref());
            lately = self.lately(
                &own,
                &here,
                (world.as_ref(), &crate::stays::Names::new()),
                &[],
                false,
            );
            // And so is what it is held against beside the wording: asked by the older lines, that had a forgotten one in it.
            if let Some((before, waits)) = &mut pending {
                *before = (self.left_before(&own, &here, &lately, world.as_ref())).await;
                *waits = before.is_some() || self.others_talked(world.as_ref());
            }
        }
        // The wish and its history are known by now: they are asked about beside the wording.
        let pending = pending.map(|(before, waits)| {
            let wish = talk.what.clone();
            let first = before.is_none().then(|| lately.clone());
            let judged = async move {
                let until = by.checked_sub(MARGIN).unwrap_or(by);
                let verdict = match before {
                    Some(before) => Ok(Some(self.left_open(before, draft, &wish, until).await)),
                    None => self
                        .may_be_hurt(first.as_deref().unwrap_or_default(), &wish, until)
                        .await
                        .map(|_| None),
                };
                let _ = tell.send(verdict);
            };
            (judged, waits)
        });
        if !ahead && matches!(owed, Some(Owed::SoundOnly)) {
            return self.alert(ids, by, decide(true, None), &mut reply).await;
        }
        let can = self.tasks.is_some();
        if talk.task.is_some() && !can && talk.only_offers() {
            let why = Some(quiet::NOT_OFFERED);
            return self.quiet(&mut reply, nothing, decide(false, why)).await;
        }
        // Asked for only now that it is about to be said: the time for their yes counts from here.
        let account = if talk.asks_sign_in() {
            let until = by.checked_sub(TO_WORD_IT);
            let (act, account) = self.account_of(&id, &cause_id, until).await;
            let _ = offered.set(act);
            if account.is_none() {
                let why = Some(quiet::NOT_OFFERED);
                return self.quiet(&mut reply, nothing, decide(false, why)).await;
            }
            account
        } else {
            None
        };
        if let Some(account) = &account {
            let _ = secret.set(pai_msgs::memory_record::Withheld::SignIn);
            talk.what = crate::sign_in::question(account);
            if own_words
                && let Some(answer) = self.ask_did_it(&talk, since.as_ref())
                && Self::did_it(&talk.id, answer, by.checked_sub(TO_WORD_IT).unwrap_or(by)).await
            {
                let kept = Taken {
                    taken: vec![talk.id.clone()],
                    ..Taken::default()
                };
                return self
                    .quiet(&mut reply, kept, decide(false, Some(quiet::ALREADY_SAID)))
                    .await;
            }
        }
        let mut cause = json!({"cause": cause, "cause_id": cause_id});
        if makes_up && let Some(answers) = &talk.answers {
            cause["answers"] = answers.line.clone().into();
        }
        // What was looked up for a line is read with that line.
        if let Some(line) = self.found_for_line(&talk.id) {
            cause["answers"] = line.into();
        }
        // Its words come before the world has what their step was told.
        if let Some(why) = talk.withheld {
            self.withhold(why);
        }
        let mut telling = self.telling(&id, cause, care, knows_us);
        // Its words are a step's, which may have been asked before a forget and waited since.
        if let Some(forgot_us) = talk.forgot_us {
            telling.knows(forgot_us);
        }
        if account.is_some() {
            telling.withhold(pai_msgs::memory_record::Withheld::SignIn);
            let of = [cause_id.clone(), id.clone(), say_id(&id, 1), say_id(&id, 2)];
            self.keep_untold(crate::sign_in::Secret::Account, of);
        }
        let none = [world.is_none(), time.is_none(), recalled.lines.is_empty()];
        self.told_from(&mut telling, world.as_ref(), &none);
        // What was asked about it until now took its time. Over in the middle, it would end as if the model had failed.
        if turn.is_forgotten() {
            let kept = Taken {
                taken: vec![talk.id.clone()],
                ..Taken::default()
            };
            let why = crate::quiet::FORGOTTEN;
            return self.quiet(&mut reply, kept, decide(false, Some(why))).await;
        }
        // Who the lamp is stands before its function, as in the talk ([`crate::model::Ask::stays`]).
        let mut who = crate::who_it_is(&self.senses.acts(), self.senses.character().as_deref());
        let stays = who.len();
        who.push_str(&remembered.told());
        let mut system = crate::prompt_now(who, world.as_ref(), time.as_deref(), &recalled.lines);
        if own_words && let Some(of) = &remembered.person {
            system.push_str(&self.last_note(of, world.as_ref()).await);
        }
        system.push_str(&learned);
        system.push_str(&crate::photo::note(world.as_ref()));
        system.push_str(&lately);
        // The world's page tells of an answer for a moment longer than the voice says it, and in just that moment a remark that
        // waited has its turn: told as still speaking, it wasn't told what they had said since it came to mind.
        let saying = match self.senses.answers_nobody() {
            true => String::new(),
            false => crate::saying_note(world.as_ref()),
        };
        system.push_str(&saying);
        if let Some(aware) = self.aware(world.as_ref()) {
            system.push_str(&crate::aware_note(&aware));
        }
        if talk.answers.is_some() {
            let place = self.place_told();
            system.push_str(&crate::care::note(false, Some(&place), false));
        }
        // Its own words too, after such words: what fits then is the model's to judge.
        let now = match face {
            Some(_) => crate::Sayer::seen(face, world.as_ref()),
            None => crate::Sayer::alone(world.as_ref()),
        };
        let hard = self.hard_note(&now, world.as_ref());
        system.push_str(&hard);
        telling.leave_out(hard);
        // Of a line the voice's telling of is gone, nobody can say whether its face was seen.
        if let Some(told) = &told {
            let why = told.called.why;
            let who = crate::who_note(&told.line, face, why, world.as_ref());
            system.push_str(&crate::who_named(who, remembered.person.as_ref()));
        }
        let senses = self.senses.clone();
        let set = tokio::task::spawn_blocking(move || senses.place().1).await;
        let forgot_us = self.senses.forgot_us();
        let theirs = crate::lately::has_theirs(&own, &here, world.as_ref(), forgot_us);
        let spoken = spoken_in(theirs, set.as_deref().unwrap_or("en"));
        let ring = matches!(owed, Some(Owed::Plain(_)));
        // Whoever words it may refuse, answer too late or make a remark of it, and she isn't to go unwarned for that (print 4619 on #13270, 31 December).
        // What a door has asked of the wish isn't asked once more: without its yes there, it is no warning here either.
        let its_own = (hurts.filter(|_| danger.is_none_or(|tells| tells == Some(true))))
            .filter(|_| known && !self.somebody_in_need())
            .map(|hurts| ItsOwn {
                words: talk.what.clone(),
                asked: (danger.is_none()).then(|| self.ask_that_danger(hurts, &talk.what)),
            });
        let wording = Wording {
            world: world.as_ref(),
            id: &id,
            system,
            stays,
            ask: match &owed {
                Some(Owed::Ask(ask)) => ask.clone(),
                _ => {
                    let mut ask = talk_ask(
                        &talk,
                        found.as_ref(),
                        can,
                        !saying.is_empty(),
                        since.as_ref(),
                        Some(&spoken),
                    );
                    if own_words && self.somebody_in_need() || night {
                        ask.push_str(ONLY_A_WARNING);
                    }
                    ask
                }
            },
            plain: match owed {
                Some(Owed::Plain(words) | Owed::Again(words)) => Some(words),
                _ => None,
            },
            ids: vec![talk.id.clone()],
            by,
            to: if ring {
                SaidFor::Ring(self.owed_ring(&talk.id))
            } else if due {
                SaidFor::Due {
                    rings: wake || self.owed_rings(&talk.id),
                    asks: self.owed_asks(&talk.id),
                    ring: if wake {
                        Some(Ring::WakeUp)
                    } else {
                        self.owed_ring(&talk.id)
                    },
                }
            } else {
                SaidFor::answering(talk.answers.as_ref().map(|answers| answers.line.as_str()))
            },
            wish: known.then_some(&talk.what),
            already,
            draft: Some(send_draft),
            left_open: Some(Checked {
                answer: left_open,
                waits: pending.as_ref().is_some_and(|(_, waits)| *waits),
            }),
            lately,
            before_theirs,
            past,
            hurts,
            seeing: talk.seeing.as_ref(),
            its_own,
            telling,
            again,
            ahead,
            held: crate::holds(world.as_ref()),
            wake_us: talk.rang_us.filter(|_| wake),
            asked: talk.asked.clone(),
            care,
        };
        // Marked as its first words are taken, not after the rest: another talk may come between.
        let mut reply = |taken: Taken| {
            if taken.said
                && let Some(answers) = &talk.answers
            {
                if self.left_unanswered(&answers.line)
                    && let Some(say) = &taken.say
                {
                    self.made_good_with(&answers.line, say);
                }
                self.line_answered(&answers.line);
            }
            reply(taken);
        };
        let said = self.say_moment(wording, current, decide, &mut reply);
        let Some((judged, _)) = pending else {
            return said.await;
        };
        tokio::pin!(said);
        tokio::select! {
            biased;
            decision = &mut said => decision,
            () = judged => said.await,
        }
    }

    /// The turn `ids` is over, and the model still writes what it is to tell: `so_far`, and what comes in `pieces`. It is
    /// kept for the next turn, which waits for it, and the model isn't asked for it again ([`crate::owed`]).
    fn owed_late(
        &self,
        ids: &[String],
        so_far: String,
        mut pieces: mpsc::Receiver<Piece>,
        mut directions: marks::Marks,
        mut clauses: Clauses,
    ) {
        if !self.owed_drafted(ids, Drafted::Writing) {
            return;
        }
        let (mind, ids) = (self.me.clone(), ids.to_vec());
        tokio::spawn(async move {
            let (mut rest, mut calls) = (vec![so_far], Vec::new());
            let whole = rest_of(
                &mut pieces,
                &mut directions,
                &mut clauses,
                &mut rest,
                &mut calls,
            );
            let whole = whole.await;
            let words = rest.join(" ").trim().to_owned();
            let Some(mind) = mind.upgrade() else { return };
            mind.owed_drafted(
                &ids,
                if whole && !words.is_empty() {
                    Drafted::Written(words)
                } else {
                    Drafted::Failed
                },
            );
        });
    }

    /// Check again just before speaking, when the receipt may be used once.
    async fn still_unanswered(&self, receipt: Option<u64>, consume: bool) -> bool {
        let Some(at) = receipt else { return false };
        let world = self.world().await.unwrap_or_default();
        let signals = &world["signals"];
        if signals["rang"]["at_us"].as_u64() != Some(at)
            || signals["due"].is_object()
            || signals["line"].is_object()
        {
            return false;
        }
        let valid = |state: &pai_msgs::TalkState| {
            state.rang.is_some_and(|r| r.at_us == at)
                && at > self.person_line_us.load(Ordering::SeqCst)
        };
        if !consume {
            return self.talk.lock().is_ok_and(|state| valid(&state));
        }
        // The room can change during wording. Only the first submission spends this call.
        let mut taken = false;
        self.talk(|state| {
            if valid(state) {
                taken = state.rang.take().is_some();
            }
        });
        taken
    }

    /// By a clear yes. With a no, or no answer by `until`, it isn't said as it stands.
    async fn is_a_warning_itself(asked: Option<ThatDanger>, until: Instant) -> bool {
        match asked {
            Some(asked) => asked.tells(until).await == Some(true),
            None => true,
        }
    }

    /// What a moment or a talk has to say, worded in one call and said: whole in one ask when the
    /// rest is written within [`WHOLE_WITHIN`] of the first words, else those by the deadline or
    /// nothing and the rest once written, unless a person's line or a newer moment came meanwhile.
    /// Its ids are reserved as said just before. Answers taken (`ids`) once the
    /// voice took the first words.
    async fn say_moment(
        &self,
        wording: Wording<'_>,
        current: impl Fn() -> bool + Send,
        decide: impl Fn(bool, Option<&str>) -> Decision + Send,
        reply: &mut (impl FnMut(Taken) + Send),
    ) -> Decision {
        let Wording {
            world,
            id,
            system,
            stays,
            ask,
            plain,
            ids,
            by,
            to,
            wish,
            already,
            draft,
            left_open,
            lately,
            before_theirs,
            past,
            hurts,
            seeing,
            its_own,
            mut telling,
            again,
            ahead,
            mut held,
            wake_us,
            asked,
            care,
        } = wording;
        let models = telling.by().clone();
        // The earlier remark this one is about, once that is judged.
        let about = Arc::new(std::sync::OnceLock::new());
        let judged = about.clone();
        let decide = move |said: bool, quiet: Option<&str>| Decision {
            models: models.models(),
            about: judged.get().cloned(),
            ..decide(said, quiet)
        };
        let deadline = by.checked_sub(MARGIN).unwrap_or(by);
        let nothing = Taken {
            taken: Vec::new(),
            said: false,
            ..Taken::default()
        };
        let library = self.senses.acts();
        // Beside somebody in need the words still go, without a move (91cedaf41c): a mark
        // dances neither in a care turn nor then, whosever words these are (0.339).
        let in_need = to == SaidFor::Own && self.somebody_in_need();
        let night = to == SaidFor::Own && asked.is_none() && quiet_night(world);
        // News too ([SaidFor::Due]) comes at once now beside a need ([Mind::since_need]), and could
        // carry a dance a mark would write: pai-act lets a dance through with its own phrase, not a
        // mark's (27 Dec, the lead).
        let news_in_need = matches!(to, SaidFor::Due { .. }) && self.somebody_in_need();
        let mut directions = marks::Marks::of(library.clone(), care || in_need || news_in_need);
        let mut pieces = match plain {
            Some(words) => written_already(words),
            None => {
                let tools = match again {
                    Some(_) => vec![crate::search::tool(false)],
                    None => Vec::new(),
                };
                directions.offered(&tools);
                let mut ask =
                    Ask::line(&system, &ask, tools).of("a moment's words", crate::model::A_TALK);
                ask.stays = stays;
                telling.ask(self.model.as_ref(), ask)
            }
        };
        let (checking, their_turn) = if to == SaidFor::Own && !in_need && !ahead {
            // What somebody asked to be told is owed to them, whatever they still mean to answer.
            let remark = wish.filter(|_| asked.is_none());
            (
                self.check_talk(world, wish, seeing),
                self.check_their_turn(remark, world),
            )
        } else {
            (None, None)
        };
        // The model can write in parallel. Nothing it writes, even a
        // gesture, leaves here until the earlier question is settled.
        if let Some(answer) = already
            && Self::did_it(id, answer, by.checked_sub(TO_WORD_IT).unwrap_or(by)).await
        {
            let kept = Taken {
                taken: ids,
                ..Taken::default()
            };
            return self
                .quiet(reply, kept, decide(false, Some(quiet::ALREADY_SAID)))
                .await;
        }
        let mut clauses = Clauses::default();
        let mut calls = Vec::new();
        // The first words: one clause, before the deadline, with the marks before it. Any more the
        // same piece completed are kept for after it. Only marks, and no words: its choice too.
        let mut first = String::new();
        // Its own warning needs a moment to be weighed and taken once these haven't come.
        let first_by = match its_own {
            Some(_) => deadline.checked_sub(MARGIN).unwrap_or(deadline),
            None => deadline,
        };
        let left = first_by.saturating_duration_since(Instant::now());
        let words = async {
            if ahead {
                return None;
            }
            let words = tokio::time::timeout(left, async {
                loop {
                    match pieces.recv().await {
                        Some(Piece::Text(text)) => {
                            let mut ready = clauses.push(&directions.cleaned(&text)).into_iter();
                            while let Some(clause) = ready.next() {
                                first.push_str(&clause);
                                first.push(' ');
                                if !marks::split(&first, &library).0.is_empty() {
                                    return Ok((first, ready.collect(), false));
                                }
                            }
                        }
                        Some(Piece::Calls(more)) => calls.extend(more),
                        Some(Piece::Done) => {
                            for clause in clauses.push(&directions.cleaned_end()) {
                                first.push_str(&clause);
                                first.push(' ');
                            }
                            first.push_str(&clauses.finish().unwrap_or_default());
                            let (words, marked) = marks::split(&first, &library);
                            return if words.is_empty() && marked.is_empty() && calls.is_empty() {
                                Err(quiet::MODEL)
                            } else {
                                Ok((first, Vec::new(), true))
                            };
                        }
                        Some(Piece::Failed(_) | Piece::UsageLimit(_)) | None => {
                            return Err(quiet::MODEL);
                        }
                    }
                }
            });
            words.await.ok()
        };
        // Why no words came. Not told yet where the thinking's own may be said.
        let mut no_words = None;
        let (mut first, mut rest, done) = match words.await {
            Some(Ok(first)) => first,
            words @ (Some(Err(_)) | None) if its_own.is_some() => {
                no_words = Some(match words {
                    Some(Err(why)) => why,
                    _ => quiet::LATE,
                });
                (String::new(), Vec::new(), true)
            }
            Some(Err(why)) => {
                let decision = decide(false, Some(why));
                return self.quiet(reply, nothing, decision).await;
            }
            None => {
                if ids.iter().any(|id| self.tells_found(id)) {
                    let asked = again.map(|again| again.asked);
                    self.found_late(&ids, asked, ahead, async move {
                        let mut rest = Vec::new();
                        let whole = rest_of(
                            &mut pieces,
                            &mut directions,
                            &mut clauses,
                            &mut rest,
                            &mut calls,
                        );
                        whole.await.then(|| (rest.join(" "), calls))
                    });
                } else {
                    self.owed_late(&ids, String::new(), pieces, directions, clauses);
                }
                let decision = decide(false, Some(quiet::LATE));
                if ahead {
                    return decision;
                }
                return self.quiet(reply, nothing, decision).await;
            }
        };
        // The rest, waited for a moment and said with the first words. Not written by then, they go
        // alone, and the rest follows them.
        let left = deadline.saturating_duration_since(Instant::now());
        // Words no record may have go in one ask, so that the decision that says so is out before
        // they are heard. So do its own beside somebody in need and in their quiet night: they are weighed whole.
        let soon = match decide(true, None).withheld {
            Some(_) => left,
            None if in_need || night => left,
            None => WHOLE_WITHIN.min(left),
        };
        // One sentence is only complete as the model finishes: nothing more comes to be read.
        let written = async {
            done || rest_of(
                &mut pieces,
                &mut directions,
                &mut clauses,
                &mut rest,
                &mut calls,
            )
            .await
        };
        let written = tokio::time::timeout(soon, written).await;
        // `ended`: no more comes, though the model may have failed. `whole`: it finished.
        let (mut ended, mut whole) = (written.is_ok(), written == Ok(true));
        if ended {
            first.push_str(&rest.join(" "));
            rest.clear();
        }
        // Its own words go into a talk of others as a good guest's would ([`crate::guest`]).
        let own_words = marks::split(&first, &library).0;
        // Its own words bring up nothing twice that somebody left open ([`crate::asked_before`]).
        let left_open = async {
            let Some(check) = left_open else {
                return Ok(None);
            };
            if let Some(draft) = draft {
                let _ = draft.send(own_words.clone());
            }
            let known = if check.waits {
                check.answer.await.ok()
            } else {
                // As long as for the rest of its words, and no hello waits for a model that hangs.
                let soon = tokio::time::timeout(WHOLE_WITHIN, check.answer).await;
                soon.ok().and_then(Result::ok)
            };
            let Some(mut open) = known.unwrap_or(Ok(None))? else {
                return Ok(None);
            };
            // The last check may use all the wording time, but leave the
            // voice its margin even when no answer comes.
            let are = self.words_are(&mut open, &own_words, deadline).await;
            // Judged of the wish: words about something else aren't about that earlier one.
            if are != Words::Another
                && let Some(earlier) = open.about(&own_words)
            {
                let _ = about.set(earlier);
            }
            match are {
                Words::Again => Ok(Some(quiet::ASKED_BEFORE)),
                Words::Unknown => Ok(Some(quiet::NO_VERDICT)),
                // It isn't what it said already: a warning waits for no other question.
                Words::New | Words::Another if open.danger || open.worry => Err(Warning),
                Words::New | Words::Another => Ok(None),
            }
        };
        let mut danger = false;
        // Somebody may be hurt, and it is no danger: a remark, that is said all the same, unless they have spoken since.
        let mut worry = false;
        // Its eyes saw a danger, and its words clearly tell of something else.
        let mut of_another = false;
        // What is known of others' talk, for a warning that shows later.
        let mut beside = Guest::default();
        let unfit = if to != SaidFor::Own {
            None
        } else if in_need {
            let until = deadline.checked_sub(MARGIN).unwrap_or(deadline);
            let fits = match ended && !own_words.is_empty() {
                true => {
                    self.fits_beside_somebody_in_need(&own_words, hurts, until)
                        .await
                }
                false => Err(NoDanger(false)),
            };
            // Only a warning is let out here.
            danger = fits.is_ok();
            match fits {
                Ok(()) => None,
                Err(NoDanger(true)) if hurts.is_some() => Some(quiet::NO_DANGER),
                Err(_) => Some(quiet::HELD),
            }
        } else if own_words.is_empty() {
            None
        } else if night {
            let until = deadline.checked_sub(MARGIN).unwrap_or(deadline);
            danger = ended && self.may_be_a_warning(&own_words, hurts, until).await;
            match danger {
                true => None,
                false if ended && hurts.is_some() => Some(quiet::NO_DANGER),
                false => Some(quiet::HELD),
            }
        } else {
            // A known warning goes out even if the question about the room
            // is still unanswered by then. A missing answer is never a warning.
            let until = deadline.checked_sub(MARGIN).unwrap_or(deadline);
            // Its eyes saw a danger: beside the others it is asked whether the words tell of it, and what keeps silent leaves the voice its margin.
            let last = if hurts.is_some() { until } else { deadline };
            let mut that = std::pin::pin!(async {
                match hurts {
                    Some(hurts) => self.is_that_danger(hurts, &own_words, until).await,
                    None => Some(false),
                }
            });
            let mut tells = None;
            let look = async {
                tells = Some(that.as_mut().await);
                Ok(())
            };
            let mut guest = std::pin::pin!(self.guest(&own_words, last, checking, seeing));
            // Its answer may come before the warning does, and is needed beside it.
            let mut known = None;
            let turn = self.is_their_turn(their_turn, &own_words, last);
            let asked = async {
                known = Some(guest.as_mut().await);
                Ok(())
            };
            match tokio::try_join!(left_open, asked, turn, look) {
                Err(Warning) => {
                    let tells = match tells {
                        Some(tells) => tells,
                        None => that.await,
                    };
                    of_another = hurts.is_some() && tells == Some(false);
                    if tells != Some(false) {
                        // The one its eyes saw, or nobody can tell: a warning, whatever else is said here, and asked no further.
                        danger = true;
                        None
                    } else {
                        let guest = async {
                            match known {
                                Some(guest) => guest,
                                None => guest.await,
                            }
                        };
                        match tokio::time::timeout_at(until.into(), guest).await {
                            // No danger is a remark like any other, and what is known of others' talk counts for it: "Who is that?" had come in
                            // by this door three times in an afternoon, at a breath of people who were talking (28 Dec, #13122).
                            Ok(guest) => {
                                let quiet = guest.quiet;
                                let guest = std::future::ready(guest);
                                danger = self
                                    .talks_over(guest, wish, &lately, &own_words, until)
                                    .await;
                                worry = !danger;
                                quiet.filter(|_| worry)
                            }
                            Err(_) => {
                                danger = true;
                                None
                            }
                        }
                    }
                }
                // Let into their talk because it can't wait, it is a warning to the voice too if somebody may be hurt.
                Ok((repeat, (), turn, ())) => {
                    let guest = known.unwrap_or_default();
                    let held = guest.quiet.is_some() && repeat.is_none();
                    let guest = if held && wish != Some(own_words.as_str()) {
                        self.check_draft(guest, &own_words, last).await
                    } else {
                        guest
                    };
                    let quiet = (guest.quiet.or(repeat)).or(turn.filter(|_| !guest.cant_wait));
                    // What nobody could tell is no reason to keep what its eyes saw, or to let the first word of anybody end it: with no
                    // clear no it is a warning to the voice (Sounds on #13270, 31 Dec).
                    of_another = hurts.is_some() && tells == Some(Some(false));
                    // A hello came into their talk as a hello alone: their talk holds it as a warning still, until a clear yes.
                    let held = quiet.or(guest.greets.then_some(quiet::OTHERS_TALK));
                    danger = gives_way(held, tells.flatten())
                        || guest.cant_wait
                            && quiet.is_none()
                            && self.may_hurt(&guest, &own_words, until).await;
                    beside = guest;
                    quiet.filter(|_| !danger)
                }
            }
        };
        // It came this far as a danger. Do its words tell of another matter, it waits like all else. With no answer the first yes stands
        // (Builder 4 and Reviewer 5 on #13270, 31 Dec).
        let unfit = unfit.or(past.filter(|_| !danger && !own_words.is_empty()));
        let greets = beside.greets;
        // A thought from before what they said last isn't said behind the answer to that: "are you okay?", chosen while their
        // words weren't clear yet, came a second after the whole answer to them (#13006, 28 Dec). A danger is as true then,
        // and the finished words may name one that the wish left out. What can't wait isn't old yet: "Your train leaves in five
        // minutes!" (Quiet on #13038, 28 Dec).
        let unfit = if before_theirs
            && to == SaidFor::Own
            && !danger
            && !beside.cant_wait
            && unfit.is_none()
            && !own_words.is_empty()
        {
            let until = deadline.checked_sub(MARGIN).unwrap_or(deadline);
            // "Are you okay?" gets a yes to "may somebody be hurt?" as well, and is no danger: kept behind their question, it would come
            // after each answer. What is known to be none already isn't asked about again.
            if !worry && self.may_be_hurt(&lately, &own_words, until).await.is_err() {
                let guest = std::future::ready(beside);
                danger = self
                    .talks_over(guest, wish, &lately, &own_words, until)
                    .await;
            }
            // As a warning that gave way to their words the thinking would wish it again each time, and each time it would be none.
            (!danger).then_some(match of_another {
                true => quiet::NO_DANGER,
                false => quiet::SUPERSEDED,
            })
        } else {
            unfit
        };
        // The wording has brought no warning, and the wish is one: said as the thinking wrote it. Not where it was said already.
        let said_before = matches!(unfit, Some(quiet::ALREADY_SAID | quiet::ASKED_BEFORE));
        let unsaid =
            (marks::split(&first, &library).1.iter()).any(|(mark, _)| *mark == Marked::Quiet);
        let (mut danger, mut unfit) = (danger, unfit);
        if let Some(own) = its_own.filter(|_| (!danger || unsaid) && !said_before)
            && Self::is_a_warning_itself(own.asked, deadline).await
        {
            eprintln!("pai-mind: a warning was worded as none, so it is said as it was thought");
            (first, rest, no_words) = (own.words, Vec::new(), None);
            (ended, whole, danger, unfit) = (true, true, true, None);
        }
        if let Some(why) = no_words {
            return self.quiet(reply, nothing, decide(false, Some(why))).await;
        }
        // So that the voice can tell it from a remark, and a hello that may go beside their talk from one that waits for its end.
        let to = match to {
            _ if danger => SaidFor::Danger,
            SaidFor::Own if greets => SaidFor::Hello,
            to => to,
        };
        // A person's line, or a newer moment, came while the words were written: nothing said.
        let seat_over = if let [ask] = ids.as_slice()
            && ask.starts_with(pai_msgs::ArmSeat::NOTICE)
        {
            !seat_current(ask, self.world().await.as_ref())
        } else {
            false
        };
        if seat_over
            || (wake_us.is_some() && !self.still_unanswered(wake_us, true).await)
            || !current()
        {
            let decision = decide(false, Some(quiet::SUPERSEDED));
            return self.quiet(reply, nothing, decision).await;
        }
        if let Some(asked) = &asked
            && !self.still_waits(asked).await
        {
            let decision = decide(false, Some(quiet::NOT_NOW));
            return self.quiet(reply, nothing, decision).await;
        }
        // Whatever becomes of this turn, what is due has its words for the next.
        let so_far = |first: &str, rest: &[String]| format!("{first} {}", rest.join(" "));
        if ended && whole {
            self.owed_drafted(&ids, Drafted::Written(first.clone()));
        }
        // Said through the voice, and taken once the voice has taken it inside the deadline. The
        // ask's own deadline is the asker's, so the voice never starts words it was asked too
        // late. Words it took by that deadline are taken; any it took past it are stopped: the
        // lamp never says a hello twice.
        if matches!(to, SaidFor::Due { rings: true, .. } | SaidFor::Ring(_))
            && (to.ring() == Some(Ring::Timer) || self.rang(&ids))
        {
            let senses = self.senses.clone();
            let call = tokio::task::spawn_blocking(move || call_state(&*senses))
                .await
                .ok()
                .flatten();
            if call == Some(true) && to.ring() == Some(Ring::Timer) {
                return self.alert(&ids, by, decide(true, None), reply).await;
            }
            if to.ring().is_none()
                && self.call_still_holds(&ids, call, &self.world().await.unwrap_or_default())
            {
                return self
                    .quiet(reply, nothing, decide(false, Some(quiet::ON_A_CALL)))
                    .await;
            }
        }
        if matches!(to, SaidFor::Due { .. }) && self.work_on_call(&ids).await {
            if !ended {
                self.owed_late(&ids, so_far(&first, &rest), pieces, directions, clauses);
            }
            return self
                .quiet(reply, nothing, decide(false, Some(quiet::ON_A_CALL)))
                .await;
        }
        // Reserved, all at once, just before they are said: if another moment said any of them
        // meanwhile, or is saying it now, these words are not said, and only what was said is
        // answered taken. The reservation is let go if the voice doesn't take the words.
        if let Err(said) = self.reserve(&ids) {
            let again = Taken {
                taken: said,
                said: false,
                ..Taken::default()
            };
            let decision = decide(false, Some(quiet::ALREADY_SAID));
            return self.quiet(reply, again, decision).await;
        }
        let mut acts = Vec::new();
        let written = first.clone();
        let (words, mut marked) = marks::split(&first, &library);
        // The body keeps still beside somebody in need: the words of a danger go without a move.
        if in_need {
            marked.retain(|(mark, _)| *mark == Marked::Quiet);
        }
        // It thought better of it: taken, so the stream isn't asked for it again, and what it marked
        // without words goes at once. Left out for the moment it would be said in, its gestures go with
        // the words.
        let unsaid = marked.iter().any(|(mark, _)| *mark == Marked::Quiet);
        // Where the pages first found call for another look, what it wrote of them is no answer: "The pages don't agree. Let me look
        // again." was written in 7 look-ups of 46 (the lamp, 29 Dec, #13080), 13 to 20 s to say before the answer. Words written ahead go
        // the same way ([`Self::found_late`]). What it says of a later look is heard: they have waited long by then.
        let looks_on = ended
            && (again.as_ref()).is_some_and(Again::of_the_first)
            && queries(&calls).next().is_some();
        if words.is_empty() || unsaid || unfit.is_some() || looks_on {
            if unfit.is_none() && !looks_on {
                self.ask_marked_say(id, 1, &marked, false, &mut acts);
            }
            let kept = Taken {
                taken: ids.clone(),
                said: false,
                ..Taken::default()
            };
            let mut decision = decide(
                false,
                Some(match unfit {
                    Some(why) => why,
                    None if unsaid => quiet::UNSAID,
                    None => quiet::NO_WORDS,
                }),
            );
            decision.acts.extend(acts);
            self.look_again(&ids, again.map(|again| again.asked), &calls, "");
            return self.quiet(reply, kept, decision).await;
        }
        let within = by.saturating_duration_since(Instant::now());
        let mut sent = words.clone();
        if self.wish_is_settled(&ids) {
            self.let_go(&ids);
            let decision = decide(false, Some(quiet::UNSAID));
            return self.quiet(reply, nothing, decision).await;
        }
        if matches!(to, SaidFor::Due { .. }) {
            self.owed_words(&ids, id, &sent, whole);
            // With a call, what it wrote isn't all it did: it is asked again.
            if whole && calls.is_empty() {
                self.found_words(&ids, &written);
            }
            self.found_said(&ids, &sent);
        }
        if self.found_is_over(&ids).await {
            self.let_go(&ids);
            let decision = decide(false, Some(quiet::UNSAID));
            return self.quiet(reply, nothing, decision).await;
        }
        // So does one made while this was worded, and these words are kept.
        if self.held_back(id, &ids, HeldBack::Worded).await {
            self.let_go(&ids);
            if !ended {
                self.owed_late(&ids, so_far(&written, &rest), pieces, directions, clauses);
            }
            let decision = decide(false, Some(quiet::SUPERSEDED));
            return self.quiet(reply, nothing, decision).await;
        }
        let voices = own_names(marks::voices(&words, &marked, None), &say_id(id, 1));
        let felt = marks::feelings((&say_id(id, 1), id), &words, &marked, &voices, None);
        let feeling = marks::at_words(&words, &mut marked, &library, &mut held);
        let said = (self.say(id, 1, words, (&marked, voices), to, within)).await;
        // No answer from the voice: whether it took the words isn't known, and the answer may only
        // have been lost, so the reservation is kept: at most a hello not said, never two
        // (Reviewer 4's P3 on #12215). Refused, or taken late and stopped: let go.
        let (why, unknown) = match said {
            Ok(goal) if Instant::now() > by => {
                self.unsay(id, 1, goal).await;
                (Some(quiet::LATE), false)
            }
            Ok(_) => (None, false),
            Err(why) if why == "no_answer" => (Some(quiet::LATE), true),
            // Its words are good for the next ask.
            Err(why) if why == pai_msgs::VoiceNow::ANSWER_FIRST => {
                HeldBack::ByTheVoice.tells(id, None);
                (Some(quiet::SUPERSEDED), false)
            }
            Err(_) => (Some(quiet::VOICE), false),
        };
        if let Some(why) = why {
            if !unknown {
                self.let_go(&ids);
            }
            if !ended {
                self.owed_late(&ids, so_far(&written, &rest), pieces, directions, clauses);
            }
            let mut decision = decide(false, Some(why));
            if unknown {
                decision.says.push(say_id(id, 1));
            }
            return self.quiet(reply, nothing, decision).await;
        }
        let mut says = vec![say_id(id, 1)];
        reply(Taken {
            taken: ids.clone(),
            said: true,
            why: None,
            say: Some(say_id(id, 1)),
        });
        self.spoken.said(id);
        self.ask_marked_say(id, 1, &marked, true, &mut acts);
        self.ask_felt(id, 1, felt);
        // The rest that wasn't written soon, said once it is, unless a person has begun a line.
        if !ended {
            self.owed_drafted(&ids, Drafted::Writing);
            whole = rest_of(
                &mut pieces,
                &mut directions,
                &mut clauses,
                &mut rest,
                &mut calls,
            )
            .await;
            let all = whole.then(|| Drafted::Written(so_far(&written, &rest)));
            self.owed_drafted(&ids, all.unwrap_or(Drafted::Failed));
        }
        let (words, mut marked) = marks::split(&rest.join(" "), &library);
        // Somebody talked into the first half of a remark: its moment is over, and the second would come alone.
        let first_over = matches!(to, SaidFor::Own | SaidFor::Hello)
            && (self.actors.outcome(&say_id(id, 1), Instant::now()))
                .is_some_and(|end| end.outcome != pai_msgs::Went::Did);
        let left = !words.is_empty() && current() && !first_over;
        let rest_waits = left && self.found_rest_waits(&ids, &sent).await;
        if current() && !first_over && !rest_waits && !self.found_is_over(&ids).await {
            let within = Duration::from_millis(ASK_MS);
            let worded = !words.is_empty();
            let more = words.clone();
            let voices = marks::voices(&words, &marked, feeling.as_ref());
            let voices = own_names(voices, &say_id(id, 2));
            let of = say_id(id, 2);
            let felt = marks::feelings((&of, id), &words, &marked, &voices, feeling.as_ref());
            marks::at_words(&words, &mut marked, &library, &mut held);
            let said = self.say(id, 2, words, (&marked, voices), to, within);
            let said = if worded {
                said.await
            } else {
                Ok(String::new())
            };
            // Taken, or it may be: the talk isn't over before this ask is.
            if worded
                && said
                    .as_ref()
                    .map_or_else(|why| why == "no_answer", |_| true)
            {
                says.push(say_id(id, 2));
            }
            if said.is_ok() {
                if worded {
                    sent.push(' ');
                    sent.push_str(&more);
                }
                if matches!(to, SaidFor::Due { .. }) {
                    self.owed_words(&ids, id, &sent, whole);
                    self.found_said(&ids, &sent);
                }
                self.ask_marked_say(id, 2, &marked, worded, &mut acts);
                self.ask_felt(id, 2, felt);
            } else {
                whole = false;
            }
        } else if !words.is_empty() || !marked.is_empty() {
            // Something was left to say. A line begun once all was said cuts nothing: it may be
            // the yes to what these words asked.
            whole = false;
        }
        if !rest_waits {
            self.keeps_its_word(&ids, again, &calls, &sent, &system);
        }
        let mut decision = decide(true, None);
        decision.acts.extend(acts);
        decision.says = says;
        let ended = if whole {
            crate::ended::WHOLE
        } else {
            crate::quiet::CUT
        };
        self.told(&telling, &decision, ended, &sent);
        self.publish(decision.clone()).await;
        decision
    }

    /// The talk keeps the scheduled grant. Only its sound goes to the speaker.
    async fn alert(
        &self,
        ids: &[String],
        by: Instant,
        mut decision: Decision,
        reply: &mut (impl FnMut(Taken) + Send),
    ) -> Decision {
        let id = &decision.id;
        let mut taken = Taken::default();
        let why = if let Some(line) = self.owed_waits(ids) {
            HeldBack::Unworded.tells(id, Some(&line));
            Some(quiet::SUPERSEDED)
        } else if self.reserve(ids).is_err() {
            Some(quiet::SUPERSEDED)
        } else if !self.sound_only(ids) {
            self.let_go(ids);
            Some(quiet::SUPERSEDED)
        } else {
            let within = by.saturating_duration_since(Instant::now());
            match self
                .say(
                    id,
                    1,
                    String::new(),
                    (&[], Vec::new()),
                    SaidFor::SoundOnly,
                    within,
                )
                .await
            {
                Ok(goal) if Instant::now() > by => {
                    self.unsay(id, 1, goal).await;
                    self.let_go(ids);
                    Some(quiet::LATE)
                }
                Ok(_) => {
                    decision.says.push(say_id(id, 1));
                    taken.taken = ids.to_vec();
                    taken.said = true;
                    None
                }
                Err(why) if why == "no_answer" => {
                    decision.says.push(say_id(id, 1));
                    Some(quiet::LATE)
                }
                Err(_) => {
                    self.let_go(ids);
                    Some(quiet::VOICE)
                }
            }
        };
        decision.said = taken.said;
        decision.quiet = why.map(str::to_owned);
        self.quiet(reply, taken, decision).await
    }

    async fn quiet(
        &self,
        reply: &mut (impl FnMut(Taken) + Send),
        mut nothing: Taken,
        decision: Decision,
    ) -> Decision {
        nothing.why.clone_from(&decision.quiet);
        let cause = json!({"cause": decision.cause, "cause_id": decision.cause_id});
        self.telling(&decision.id, cause, false, self.senses.knows_us())
            .ended(&decision, decision.quiet.as_deref().unwrap_or_default(), "");
        nothing.say = decision.says.first().cloned();
        reply(nothing);
        self.publish(decision.clone()).await;
        decision
    }

    /// The words said through the voice, the ask bounded by `within` itself: the goal's id once
    /// the voice took them. Never cut short from here: an ask given up on while the voice may still
    /// take it is how words get said that nobody counted.
    pub(crate) async fn say(
        &self,
        id: &str,
        n: u32,
        text: String,
        (marked, voices): (&[(Marked, usize)], Vec<pai_msgs::WordMark>),
        to: SaidFor<'_>,
        within: Duration,
    ) -> Result<String, String> {
        let actors = self.actors.clone();
        let (call_id, cause) = (say_id(id, n), id.to_owned());
        let line = to.line().map(str::to_owned);
        let owed = match to {
            SaidFor::Due { rings, ring, asks } => Some(SaidFor::Due { rings, ring, asks }),
            SaidFor::Ring(ring) => Some(SaidFor::Ring(ring)),
            SaidFor::Danger => Some(SaidFor::Danger),
            SaidFor::Hello => Some(SaidFor::Hello),
            SaidFor::SoundOnly => Some(SaidFor::SoundOnly),
            SaidFor::Line(_) | SaidFor::Own => None,
        };
        let acts = self.senses.acts();
        let mut marks: Vec<pai_msgs::WordMark> = marked
            .iter()
            .take(pai_msgs::WordMark::MOST)
            .enumerate()
            .filter(|(_, (mark, _))| mark.timed())
            .map(|(nth, (mark, at))| pai_msgs::WordMark {
                id: format!("{call_id}-m{}", nth + 1),
                at: u32::try_from(*at).unwrap_or(u32::MAX),
                voice: mark.voice(&acts),
                holds: false,
            })
            .chain(voices)
            .collect();
        marks.sort_by_key(|mark| mark.at);
        marks.truncate(pai_msgs::WordMark::MOST);
        let said = crate::aloud::Asked {
            ask: call_id.clone(),
            at: Instant::now(),
            chars: text.chars().count(),
            rings_s: to.ring().map_or(0, Ring::at_most_s),
        };
        let senses = self.senses.clone();
        let (taken, world) = tokio::task::spawn_blocking(move || {
            let to = owed.unwrap_or(SaidFor::answering(line.as_deref()));
            let taken = actors.say(&call_id, &cause, &text, &marks, to, within);
            (taken, senses.world())
        })
        .await
        .unwrap_or_else(|_| (Err("failed".to_owned()), None));
        // Also where the voice gave no answer: it may be saying them.
        self.said_to_whom(&said.ask, to.line(), world.as_ref());
        match &taken {
            Ok(_) => {
                if let Ok(mut last) = self.last_say.lock() {
                    *last = Some(said.clone());
                }
                self.until_said(said);
            }
            Err(why) => eprintln!("pai-mind: {}: the voice didn't take it: {why}", said.ask),
        }
        taken
    }

    /// What this decision's say `n` marked, asked of `pai-act` once the voice took the words, so a
    /// refused line moves nothing: each with its phrase (contract 0.94), or at once when it was
    /// marked with no words (`worded` false).
    fn ask_marked_say(
        &self,
        id: &str,
        n: u32,
        marked: &[(Marked, usize)],
        worded: bool,
        acts: &mut Vec<crate::Act>,
    ) {
        for (nth, (mark, _)) in marked.iter().take(pai_msgs::WordMark::MOST).enumerate() {
            // A feeling goes with the mark that tells the voice how to say it ([`Self::ask_felt`]).
            if matches!(mark, Marked::Feel(_)) {
                continue;
            }
            let of = say_id(id, n);
            let call_id = format!("{of}-m{}", nth + 1);
            let mark_id = call_id.clone();
            let when = worded.then_some(pai_msgs::ActPhrase { of, mark: mark_id });
            if let Some(request) = mark.request(call_id, id, when) {
                self.actors.request(&request);
                acts.extend(mark.act());
            }
        }
    }

    /// The feelings of this decision's say `n`, asked of `pai-act` once the voice took the words: each with its phrase,
    /// and one that has none at once.
    fn ask_felt(&self, id: &str, n: u32, felt: Vec<(Marked, Option<pai_msgs::ActRequest>)>) {
        for (mark, request) in felt {
            match request {
                Some(request) => self.actors.request(&request),
                None => self.ask_feeling(&say_id(id, n), id, &mark),
            }
        }
    }

    /// Words the voice took too late: stopped.
    pub(crate) async fn unsay(&self, id: &str, n: u32, goal: String) {
        let actors = self.actors.clone();
        let call_id = say_id(id, n);
        let _ = tokio::task::spawn_blocking(move || actors.unsay(&call_id, &goal)).await;
    }

    /// Whether what the person is doing holds the moment: on a call, read sure enough.
    async fn busy(&self) -> Option<&'static str> {
        // A person's answer is being said, by asks the voice doesn't know are one answer.
        if self.speaking_aloud() && !self.waits_for_its_moment() {
            return Some(quiet::SUPERSEDED);
        }
        let senses = self.senses.clone();
        let on_a_call = tokio::task::spawn_blocking(move || on_a_call(&*senses));
        (on_a_call.await.ok()?).then_some(quiet::ON_A_CALL)
    }

    /// Whether a skill's `line` that nobody asked for may be said now, known by `by`: the question the lamp's own remarks
    /// go through ([`Mind::guest_quiet`]). A recording has no words to weigh, so of it only the talk counts.
    pub(crate) async fn line_fits(
        &self,
        line: pai_msgs::LineFits,
        by: Instant,
    ) -> pai_msgs::MindMomentReply {
        let why = self.guest_quiet(&line.words, by, None, None).await;
        pai_msgs::MindMomentReply {
            taken: why.is_none().then_some(line.id).into_iter().collect(),
            why: why.map(str::to_owned),
            ..Default::default()
        }
    }

    /// Whether an earlier moment said this talk, or is saying it now.
    fn said_before(&self, talk: &str) -> bool {
        self.said_talks
            .lock()
            .is_ok_and(|said| said.iter().any(|id| id == talk))
    }

    /// These talks reserved as said, under one lock, kept the newest [`SAID_KEPT`]: or, when
    /// any was said or is being said already, none reserved and those given back.
    pub(crate) fn reserve(&self, talks: &[String]) -> Result<(), Vec<String>> {
        let Ok(mut said) = self.said_talks.lock() else {
            return Err(Vec::new());
        };
        let already: Vec<String> = talks
            .iter()
            .filter(|id| said.contains(id))
            .cloned()
            .collect();
        if !already.is_empty() {
            return Err(already);
        }
        for id in talks {
            said.push_back(id.clone());
            while said.len() > SAID_KEPT {
                said.pop_front();
            }
        }
        Ok(())
    }

    /// A reservation let go: the voice didn't take these words, so they may be said again.
    pub(crate) fn let_go(&self, talks: &[String]) {
        if let Ok(mut said) = self.said_talks.lock() {
            said.retain(|id| !talks.contains(id));
        }
    }
}

/// Serves `mind/moment` until `stop` is set: each ask is answered by [`Mind::talk_by`], on
/// `runtime`, as soon as it knows what it took. A caller gone before its answer is logged, and the
/// door goes on. Blocking: run it on a thread of its own.
///
/// The door is private, as `skills/run` is: only a private door names its caller off Linux (by its
/// reply socket, `docs/bus.md` "On a developer's machine"), so a public one refused its caller on a
/// Mac as `not allowed` every time, and every hello and reminder of the virtual lamp went plain.
pub fn serve(
    bus: &Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    let server = Server::bind_private(
        bus,
        MindMomentRequest::SERVICE,
        MindMomentRequest::STEM,
        crate::bus_door::SOURCE,
        &callers(),
    )?;
    // What the last one was wording is nobody's now: a talk that is off the list with no decision
    // told was lost with it (contract 0.336).
    let (holds, _) = pai_ipc::act_ends::Holds::on(bus, crate::bus_door::SOURCE)?;
    holds.clear()?;
    serve_with(server, mind, runtime, stop, Some(holds))
}

/// The marks the voice is told, each by a name no other words have: `pai-act` waits for it by that name.
fn own_names(marks: Vec<pai_msgs::WordMark>, of: &str) -> Vec<pai_msgs::WordMark> {
    let named = |mark: pai_msgs::WordMark| pai_msgs::WordMark {
        id: format!("{of}-{}", mark.id),
        ..mark
    };
    marks.into_iter().map(named).collect()
}

/// A talk on the mind's list, struck off once its decision is told, however that went.
struct Worded(pai_ipc::act_ends::Holds, String);

impl Drop for Worded {
    fn drop(&mut self) {
        if let Err(error) = self.0.over(&self.1) {
            eprintln!("pai-mind: a talk still stands on the list: {error}");
        }
    }
}

/// [`serve`] on a server already bound: the tests' seam, as a test names its caller through the
/// bus's `bind_private_for_test` (off Linux no kernel names one).
pub fn serve_on(
    server: Server,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> io::Result<()> {
    serve_with(server, mind, runtime, stop, None)
}

fn serve_with(
    mut server: Server,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
    holds: Option<pai_ipc::act_ends::Holds>,
) -> io::Result<()> {
    let (done_tx, done_rx) = std::sync::mpsc::channel::<(Request, Result<Value, String>)>();
    while !stop.load(Ordering::SeqCst) {
        while let Ok((request, outcome)) = done_rx.try_recv() {
            if let Err(error) = server.reply(request, outcome) {
                eprintln!(
                    "pai-mind: mind/moment: an answer not delivered: {}",
                    error.kind()
                );
            }
        }
        let request = match server.recv(Duration::from_millis(20)) {
            Ok(Some(request)) => request,
            Ok(None) => continue,
            Err(error) => {
                eprintln!(
                    "pai-mind: mind/moment: a request not read: {}",
                    error.kind()
                );
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        if let Some(line) = pai_msgs::LineFits::of(&request.body) {
            let by = request
                .deadline
                .checked_sub(MARGIN)
                .unwrap_or(request.deadline);
            let (mind, done) = (mind.clone(), done_tx.clone());
            runtime.spawn(async move {
                let answer = match line {
                    Ok(line) => Ok(mind.line_fits(line, by).await),
                    Err(_) => Err("bad_request".to_owned()),
                };
                let _ = done.send((request, answer.map(|answer| json!(answer))));
            });
            continue;
        }
        let asked = serde_json::from_value::<MindMomentRequest>(request.body.clone());
        let asked = match asked {
            Ok(asked) if asked.check().is_ok() => asked,
            _ => {
                if let Err(error) = server.reply(request, Err("bad_request".into())) {
                    eprintln!(
                        "pai-mind: mind/moment: a refusal not delivered: {}",
                        error.kind()
                    );
                }
                continue;
            }
        };
        let held = holds.as_ref().map(|holds| {
            let id = asked.talk.id.clone();
            let ask = pai_msgs::ActHeldAsk {
                id: id.clone(),
                cause: None,
                who: pai_msgs::Actor::Voice,
                what: "talk".to_owned(),
                at_us: pai_bus::monotonic_us(),
            };
            let in_time = holds.takes(ask, request.deadline);
            (Worded(holds.clone(), id), in_time)
        });
        if held.as_ref().is_some_and(|(_, in_time)| !in_time) {
            // Its asker takes it for nobody's by now.
            let _ = server.reply(request, Err("too_late".into()));
            continue;
        }
        // The asker's deadline, from its ask's stamp on the bus: the request's own expiry, less
        // the life it gave the call, is when it was sent.
        let sent = request
            .header
            .expires_ms
            .and_then(|life| request.deadline.checked_sub(Duration::from_millis(life)))
            .unwrap_or_else(Instant::now);
        let by = sent + Duration::from_millis(u64::from(asked.deadline_ms));
        let (mind, done) = (mind.clone(), done_tx.clone());
        runtime.spawn(async move {
            let _held = held;
            let mut request = Some(request);
            let answer = move |taken: Taken| {
                if let Some(request) = request.take() {
                    let body = json!(pai_msgs::MindMomentReply {
                        taken: taken.taken,
                        said: taken.said,
                        why: taken.why,
                        say: taken.say,
                    });
                    let _ = done.send((request, Ok(body)));
                }
            };
            mind.talk_by(mind.talk_of(&asked.talk), by, answer).await;
        });
    }
    Ok(())
}
