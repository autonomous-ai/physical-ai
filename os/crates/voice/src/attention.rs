//! Whom the lamp answers: its own rule, applied before any sound is let out.
//!
//! The model decides what to say. Whether an answer is played is, for the
//! first things a new session hears, decided here.
//!
//! **What goes wrong.** A session that has just opened has no history of
//! leaving talk alone, and takes what it hears for the start of a
//! conversation with it. On lamp-4ace on 2026-10-13, over three runs of
//! new sessions that each heard two people talking to each other, 9 of 35
//! spoke words to them within their first two requests, whether the
//! session was told how the room was, given a function to decline with, or
//! neither. A session that has been running does this far less: 2 of 87
//! things heard, that afternoon.
//!
//! **The rule.** In a room the lamp knows to be busy, an answer to one of
//! a session's first [`FRESH_REQUESTS`] requests is held back, unless the
//! lamp is already in a conversation, began the turn itself, or the text
//! of what it heard shows it was called. Everywhere else the model's own
//! judgement stands, as before.
//!
//! **What the rule may not lean on.** The first form of it held back every
//! answer in a busy room unless the lamp's name was in the service's text
//! of what it heard. Played the same evening it stopped every answer to
//! other people's talk (0 of 11 sessions) and also held back both of two
//! questions that used the name: the service does not write the name. It
//! wrote "Milan, what is the capital of Italy?" for "Hey Lamp, ...",
//! dropped "Lamp," from the other, and in 310 lines heard that day wrote
//! "Lamp" not once. So the text can show that the lamp was called and can
//! never show that it was not. Here it is used the first way only, and
//! the hold is kept to the few requests where the model is known to be
//! unreliable. The cost that remains: someone who calls the lamp in a busy
//! room within its first two requests after a new session, in words the
//! text gives no sign of, is not answered until they say it again.
//!
//! What makes holding possible at all is timing: in those runs the text of
//! what was heard had arrived before the first sound of every one of 24
//! answers, by 0.32 s at the least.
//!
//! An answer held back is dropped in the provider worker like one the
//! model declined itself (docs/tools.md). Off unless the service's
//! environment says `on`. A better sign of being called (the lamp
//! spotting its name in its own sound, the eyes seeing someone face it)
//! is to take the text's place (docs/attention.md).

use crate::language::Language;
use crate::room_told::Room;
use std::sync::atomic::{AtomicU64, Ordering};

/// Where the coordinator reads whether the rule is applied. `on` only.
pub const ENVIRONMENT: &str = "PAI_ATTENTION";
/// The provider worker's flag for it.
pub const FLAG: &str = "--attention";

/// Where the coordinator reads whether a request that continues one the lamp
/// ended early, within a second of that end or after an end sent early,
/// keeps what the rule knew of it (#782). `on` only.
///
/// Why: the 400 ms early end (`--endpoint smart-turn-fast`) ends a turn at a
/// pause the person goes on after, and the rest comes as a new request.
/// On lamp-4ace on 2026-10-15, 9 of 84 such ends in the played scenes fell
/// at a comma inside a line, and two more were ended by the 600 ms window
/// just after "Hey Lamp,". The name was then said 1.5 s or more before the
/// new request began, so it did not count for it, and in a busy room the
/// rest was held as not said to the lamp (as on 2026-10-14 at 13:32, four
/// times). With this, the continuation keeps the first part's name, its
/// surest score, the text heard so far and whether it was close.
pub const CUT_KEEPS_NAME_ENVIRONMENT: &str = "PAI_CUT_KEEPS_NAME";

/// Whether the voice's environment says `PAI_CUT_KEEPS_NAME=on`, read once.
pub fn cut_keeps_name() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| keeps_name(pai_env::var(CUT_KEEPS_NAME_ENVIRONMENT).ok().as_deref()))
}

fn keeps_name(value: Option<&str>) -> bool {
    value == Some("on")
}

worker_global! {}

/// The provider worker's argument for the switch in the environment.
pub fn arguments_from_environment() -> Vec<String> {
    arguments(pai_env::var(ENVIRONMENT).ok().as_deref())
}

pub(crate) fn arguments(value: Option<&str>) -> Vec<String> {
    match value {
        Some("on") => vec![FLAG.to_owned()],
        Some("busy") => vec![FLAG.to_owned(), BUSY_FLAG.to_owned()],
        Some("busy-near") => vec![FLAG.to_owned(), BUSY_FLAG.to_owned(), NEAR_FLAG.to_owned()],
        _ => Vec::new(),
    }
}

/// The provider worker's flag, right after [`FLAG`], for the rule's busy
/// form (`PAI_ATTENTION=busy`): in a room the lamp knows to be busy, every
/// answer is held unless something shows it was meant for the lamp, and a
/// name heard in the sound counts only with someone turned to the lamp.
///
/// Why: on lamp-4ace on 2026-10-14 a meeting at the table beside it went
/// on for twenty minutes and the lamp answered it three times, none in a
/// new session's first requests. Silent probes the same day, with the
/// session told the office was busy, still had "What is 2 + 2?" answered
/// "Four." and "How was your weekend?" answered: told is not enough. A
/// person at the next desk answers a question in a busy room when it is
/// put to them by name or by a look.
pub const BUSY_FLAG: &str = "--attention-busy";

/// Take a leading `--attention-busy` off a worker's flags, after
/// [`take`].
pub fn take_busy(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == BUSY_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// The provider worker's flag, right after [`BUSY_FLAG`], for a name heard
/// close to the lamp counting as a call (`PAI_ATTENTION=busy-near`): in a
/// busy room, a hearing of the name at [`NEAR_SCORE`] or more, while the
/// room microphone rose [`NEAR_RISE_DB`] or more over the room's quiet
/// during the request, is let out though nobody is seen turned to the lamp.
///
/// Why: in played busy-room scenes on lamp-4ace on 2026-10-14 the calls
/// that were held had their name heard at 0.97 to 0.99 with no face seen
/// (the busy rule wants 0.999 or a face). With the owner at the desk the
/// same evening, the room microphone rose 19.5 to 26.5 dB over its quiet
/// for the ten lines said to the lamp, and 9.8 to 15.1 dB for people
/// farther off (`docs/ears.md`). Someone at the desk can also be talking to
/// someone else: so the name must be heard as well.
pub const NEAR_FLAG: &str = "--attention-near";
/// A name heard at least this surely counts as a call when it is close:
/// setup's measurement uses the same bar (`pai_near_call::SCORE`).
pub const NEAR_SCORE: f32 = pai_near_call::SCORE;
/// Close: the room microphone this far over its quiet during the request,
/// unless this home's own bar is used ([`near_rise_db`]).
pub const NEAR_RISE_DB: f32 = pai_near_call::DEFAULT_RISE_DB;
/// How often the file is looked at again: a new measurement is used within
/// this, with no restart.
pub const NEAR_READ_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// The near threshold in dB above the room noise floor.
pub fn near_rise_db() -> f32 {
    NEAR_RISE_DB
}

/// This home's bar as last read from its file ([`near_rise_db`]).
#[derive(Debug)]
pub struct NearBar {
    path: std::path::PathBuf,
    looked: Option<std::time::Instant>,
    modified: Option<Option<std::time::SystemTime>>,
    bar: f32,
}

impl NearBar {
    pub fn new(path: std::path::PathBuf) -> Self {
        Self {
            path,
            looked: None,
            modified: None,
            bar: NEAR_RISE_DB,
        }
    }

    /// The bar at `now`: the file's, looked at again once
    /// [`NEAR_READ_EVERY`] has passed, or [`NEAR_RISE_DB`] with none that
    /// fits.
    pub fn now(&mut self, now: std::time::Instant) -> f32 {
        if self
            .looked
            .is_some_and(|looked| now.saturating_duration_since(looked) < NEAR_READ_EVERY)
        {
            return self.bar;
        }
        self.looked = Some(now);
        let modified = std::fs::metadata(&self.path)
            .and_then(|metadata| metadata.modified())
            .ok();
        if self.modified == Some(modified) {
            return self.bar;
        }
        let first = self.modified.is_none();
        self.modified = Some(modified);
        let read = pai_near_call::read(&self.path);
        let bar = read.unwrap_or(NEAR_RISE_DB);
        if first || bar != self.bar {
            eprintln!(
                "pai-voice: the near rule's bar is {bar:.1} dB over the room's quiet ({})",
                if read.is_some() {
                    "this home's, measured at setup"
                } else {
                    "the default: no measurement that fits"
                }
            );
        }
        self.bar = bar;
        bar
    }
}

/// Take a leading `--attention-near` off a worker's flags, after
/// [`take_busy`].
pub fn take_near(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == NEAR_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Where the coordinator reads whether "the lamp" said in passing is no
/// call (#829). `ignored` only.
///
/// Why: [`called`] takes the word "lamp" anywhere in what was heard as the
/// lamp called, so in a busy room "I left the lamp on in the kitchen", said
/// by one person to another, lets an answer out. It was played on lamp-4ace
/// on 14 and 15 October, and both times the model declined it of its own
/// accord. With this, the name counts only when it is said to the lamp, not
/// about it ([`called_by_name`]).
pub const PASSING_ENVIRONMENT: &str = "PAI_NAME_IN_PASSING";
/// The provider worker's flag for it, right after [`NEAR_FLAG`].
pub const PASSING_FLAG: &str = "--name-in-passing-ignored";

/// The provider worker's argument for that switch in the environment.
pub fn passing_arguments_from_environment() -> Vec<String> {
    passing_arguments(pai_env::var(PASSING_ENVIRONMENT).ok().as_deref())
}

pub(crate) fn passing_arguments(value: Option<&str>) -> Vec<String> {
    if value == Some("ignored") {
        vec![PASSING_FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// Take a leading `--name-in-passing-ignored` off a worker's flags, after
/// [`take_near`].
pub fn take_passing(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == PASSING_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Where the coordinator reads whether the lamp speaks only when spoken
/// to (#829, step 2). `on`, or `day-and-night` for that and the day's own
/// bars ([`BY_DAY_FLAG`]).
///
/// Why: outside a busy room, and in a session the rule trusts, every
/// answer is played, whatever was said and to whom. On lamp-4ace on
/// 16 October at 02:16, "Did you get my message about the budget?", said
/// by one person to another with no name and nobody at the lamp, was
/// answered 11 times in 12; on 15 October at 14:49 a word overheard in
/// the office's talk turned the lamp's volume up for 11 hours. With this,
/// in every room, an answer is played only when something shows the lamp
/// was spoken to: its name, a face turned to it, a conversation with it
/// going on, or a person close to it and turned to it; or the lamp began
/// the turn itself. A reply to the lamp's own news outside a busy room, and
/// a question about its own work, are played too ([`NEWS_REPLY_US`],
/// [`about_its_work`]).
/// And only talk between people makes the room busy
/// (`crate::room_told::RoomTold::count_only_talk`).
pub const SPOKEN_TO_ENVIRONMENT: &str = "PAI_SPOKEN_TO";
/// The provider worker's flag for it, right after [`PASSING_FLAG`].
pub const SPOKEN_TO_FLAG: &str = "--spoken-to";
/// The provider worker's flag for `PAI_SPOKEN_TO=day-and-night`, right
/// after [`SPOKEN_TO_FLAG`]: the switch, and by day, in a busy room with
/// nobody turned to the lamp, the name counts only heard surely, and close
/// to the lamp only with a face turned to it or its words calling it by
/// name (#829, the first builder at 15:23 and 17:09). With `on` the name
/// needs no face by day or at night. The day's half is its own value
/// because no lamp has played it by day (the reviewer on #1158).
pub const BY_DAY_FLAG: &str = "--spoken-to-by-day";

/// The provider worker's argument for that switch in the environment.
pub fn spoken_to_arguments_from_environment() -> Vec<String> {
    spoken_to_arguments(pai_env::var(SPOKEN_TO_ENVIRONMENT).ok().as_deref())
}

pub(crate) fn spoken_to_arguments(value: Option<&str>) -> Vec<String> {
    match value {
        Some("on") => vec![SPOKEN_TO_FLAG.to_owned()],
        Some("day-and-night") => vec![SPOKEN_TO_FLAG.to_owned(), BY_DAY_FLAG.to_owned()],
        _ => Vec::new(),
    }
}

/// Take a leading `--spoken-to` off a worker's flags, after
/// [`take_passing`].
pub fn take_spoken_to(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == SPOKEN_TO_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Take a leading `--spoken-to-by-day` off a worker's flags, after
/// [`take_spoken_to`].
pub fn take_by_day(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == BY_DAY_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Why an answer is held when nothing shows the lamp was spoken to.
pub const NOT_SPOKEN_TO: &str =
    "nobody spoke to the lamp: no name, nobody turned to it, no conversation with it going on";

/// With `PAI_ONE_REPLY_WINDOW` ([`Attention::one_reply_window`]): the lamp's
/// own news is replied to as any answer is, within the conversation's 20 s
/// (`PAI_FOLLOW_UPS`' window after the lamp's words), not [`NEWS_REPLY_US`];
/// and a line about its work opens nothing of its own ([`WORK_ASKED_US`]).
pub const ONE_REPLY_WINDOW_US: u64 = 20_000_000;

const ANSWERING_ANOTHER: &str =
    "a reply to someone the room had just called by name, not said to the lamp";
/// With the switch, a line that itself calls someone other than the lamp
/// by name ("Daniel, are you coming to the meeting at two?") is said to
/// them, however it follows the lamp: the first builder's 15:40 on #829,
/// where such a line and its reply could be one request.
const TO_ANOTHER: &str = "said to someone it calls by name, not to the lamp";

/// Whether a line held for `why` was said to someone else by name, or in
/// reply to someone the room had just called by name: people talking to
/// each other. With `PAI_NAME_OR_FOLLOW_UP`, in a room not known to be
/// busy, it is talk (`room_told::RoomTold::count_held_talk`); a line held
/// only as said to nobody ([`NOT_SPOKEN_TO`]) is talk only with someone in
/// view and not turned to the lamp (`room_told::RoomTold::seen_talking`). The
/// holds given only in a busy room, [`AFTER_QUESTION`] and
/// [`TURNED_NOT_SPOKEN_TO`], never come there, so they are not among them.
pub(crate) fn said_to_another(why: &str) -> bool {
    [ANSWERING_ANOTHER, TO_ANOTHER].contains(&why)
}

/// Words that open a sentence of their own before a comma, and are no
/// one's name ("Okay, stop.", "Well, I think so.").
const NOT_NAMES: &[&str] = &[
    "okay", "ok", "well", "so", "yes", "yeah", "yep", "no", "nope", "oh", "ah", "hey", "hi",
    "hello", "right", "sure", "thanks", "thank", "please", "sorry", "now", "then", "also",
    "actually", "look", "listen", "wait", "um", "uh", "hmm", "hm", "alright", "and", "but",
    "anyway", "honestly", "really", "fine", "great", "cool", "good", "wow", "huh", "first", "lamp",
    "lamb", "ooh", "aw", "mm",
];

/// The name signal (`PAI_NAME_SIGNAL`, a measurement switch: the model
/// asked to say when it hears the lamp's name) was removed as measured
/// worse (attention.md, 13 Oct: heard 6 of 7 calls, answered 1). Its flag,
/// still taken off a worker's flags so a worker started with it starts.
pub const NAME_FLAG: &str = "--name-signal";
/// The function the model was offered when it heard the name. The second
/// route's worker still names it, and a call to it is still no answer
/// ([`answers`]).
pub const HEARD_MY_NAME: &str = "heard_my_name";

/// The provider worker's arguments for the removed name signal: none. Kept
/// only because the coordinator still asks for them.
pub fn name_arguments_from_environment() -> Vec<String> {
    Vec::new()
}

/// Take a leading `--name-signal` (the removed name signal's flag) off a
/// worker's flags. It turns nothing on.
pub fn take_name(flags: &[String]) -> &[String] {
    match flags {
        [flag, rest @ ..] if flag == NAME_FLAG => rest,
        _ => flags,
    }
}

/// Take a leading `--attention` off a worker's flags.
pub fn take(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Whether the text of what was heard shows the lamp was called. Its name,
/// or one of the words the service has written in its place at the start
/// of a called request in the lamp's own records ("Milan, what is the
/// capital of Italy?", "Man, tell me a joke.", "Lam", "Lan", "plan", "Helen,
/// what color is the sky on a clear day?", "Amen", "Weiland").
/// Each was written for "Lamp" or "Hey Lamp" at least once on lamp-4ace.
/// Positive evidence only: a text without them says nothing either way.
pub fn called(heard: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.called(heard);
    }
    let mut words = heard
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    let is = |word: &str, list: &[&str]| list.iter().any(|known| word.eq_ignore_ascii_case(known));
    let all: Vec<&str> = words.by_ref().collect();
    if all.iter().any(|word| is(word, &REAL_NAMES)) {
        return true;
    }
    // A misheard name stands where the name stood: first, or after a
    // greeting. Or the name as the owner's language writes it (#4473).
    called_by_stand_in(&all)
        || calls_as_written(heard, crate::language::now())
            .next()
            .is_some()
}

/// The lamp's name as the service writes it in English, and "lamb", which it
/// writes for it as often ([`called`]).
const REAL_NAMES: [&str; 2] = ["lamp", "lamb"];

/// Words the service has written in the lamp's name's place ([`called`]).
const STAND_INS: &[&str] = &[
    "lam", "lan", "milan", "man", "plan", "helen", "amen", "weiland",
];

/// More words the service writes for the lamp's name, counted as its call
/// only standing alone, set off as a name is ("Hey, Lynn. How are you
/// today?", "Thank you, Lynn."), and never as someone else's name (#1712,
/// 19 Oct on lamp-4ace: "Hey Lamp, how are you today?" and "Lamp, what
/// time is it?" came back with "Lynn" and were held as said to someone
/// else; "Len", "Palin" and "Palan" on lamp-52e6 on 15 Oct; "Land" and
/// "Line" in the first builder's trials; "Lin" and "Lump" as the first
/// builder asked). "Line up the meetings" is no call.
///
/// On the second route only (#1973, the first builder at 22:38): Deepgram
/// writes "Lamp" so, Gemini's transcript doesn't, and Linh and Lin are
/// common names, so "Lin, pass me that." between people stays held on a
/// Live lamp.
///
/// "Louvre" is the word written for "Lamp," most often: 27 of the played
/// lines on lamp-4ace from 22 to 25 October, every one said as "Lamp" or
/// "Hey Lamp". 15 of them were held, 11 as said to someone it calls by
/// name ("Louvre, what did I just ask you?" five times of five). Nobody's
/// name, and pai-name heard none of those five, so the near rule
/// (`PAI_NAME_NEAR`) could not take it. "Lampy" too: on lamp-4ace on 26 Oct
/// (6999, 14:1x) "Lamp, what did I just ask you?" came back as "Lampy, …"
/// and was held as said to someone it calls by name.
///
/// "One" is not among them: with `PAI_ONE_AS_LAMP=on` only, and read
/// more narrowly, as [`opens_with_one`] reads it (#4710).
const STAND_ALONE_INS: &[&str] = &[
    "lynn", "len", "lin", "lump", "land", "line", "palin", "palan", "louvre", "lampy",
];

/// Where the second worker reads whether "One," at a line's start is the
/// lamp's name, "Wang," and "Lung," with a second sign, and a line that
/// mostly repeats a held one is no reply to the one it named (`on`, and
/// nothing else; [`Attention::count_one_as_the_lamp`], #4710).
pub const ONE_AS_LAMP_ENVIRONMENT: &str = "PAI_ONE_AS_LAMP";

/// With `PAI_ONE_AS_LAMP=on`, Deepgram's most frequent word for "Lamp," on
/// lamp-3e83 on 2 Nov: a tester's "Lamp, …" came back mostly as "One, …"
/// ("One, how do I make a pour over coffee?", "One, what should I eat for
/// lunch?") and each was held as said to someone it calls by name (#4710).
/// Nobody's name, so with the switch never someone else's. But "one" is an
/// everyday reply word, so it calls the lamp only as [`opens_with_one`]
/// reads it, opening a request of at least three words ("One, what time
/// is it?"; never "Yes, one.", "One.", "One, please.", "One, I think.",
/// "One, two, three." or "One more thing"), and never in a busy
/// room, as a stand-in never shows a call there ([`called_by_real_name`];
/// Seventh's P2 on #4953). Not in [`written_for_the_name`] or
/// [`only_the_name`] either: a bare "One," cut at a pause is not carried
/// as a call the way "Lynn," is, since a bare "One." is as often the answer
/// to "How many?" and the call needs its words after the comma.
const ONE_STAND_INS: &[&str] = &["one"];

/// Number words: "One," followed by one is counting or an amount ("One,
/// two, three, go!", "One, maybe two."), not a call ([`opens_with_one`]).
const NUMBER_WORDS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "twenty", "hundred", "thousand", "half",
];

/// With `PAI_ONE_AS_LAMP=on`, what Deepgram also wrote for "Lamp," on
/// lamp-3e83 on 2 Nov ("Wang, what did I ask you a minute ago?", "Lung,
/// …"). They are people's names, so they stand in for the lamp's only
/// with a second sign: the one that lets a name that is also a word go
/// ([`NAMES_ALSO_WORDS`], [`Attention::one_person_present`]), a
/// conversation with the lamp going on, in a room not known to be busy,
/// with only one person at the lamp. Then nobody else is there to be
/// called. Elsewhere they are names as before.
const STAND_INS_WITH_A_SIGN: &[&str] = &["wang", "lung"];

/// With `PAI_ONE_AS_LAMP=on`, a line that follows one held as said to
/// someone it calls by name is no reply to that someone when it mostly
/// repeats it: at least this share of the held line's words (in tenths)
/// and at least [`RETRY_LEAST_WORDS`] of them are in it (#4710: "One, how
/// do I make for over coffee?" after "One, how do I make a pour over
/// coffee?", 6 of 8). It is then judged on its own.
const RETRY_SHARE_TENTHS: usize = 6;
const RETRY_LEAST_WORDS: usize = 3;

/// Words that say nothing of what a line asks, left out when a retry is
/// measured ([`retries`]).
const RETRY_FILLERS: &[&str] = &[
    "um", "uh", "er", "hmm", "hm", "oh", "ah", "hey", "hi", "hello", "okay", "ok", "so", "well",
    "like",
];

/// A line's words as a retry is measured: lower case, split as [`called`]
/// splits them, its opening word set off as a name is left out ("One,",
/// "Daniel,", "Yes,"; past a greeting), and [`RETRY_FILLERS`], each once.
fn retry_words(line: &str) -> std::collections::BTreeSet<String> {
    let from = crate::second_provider::first_word_set_off(line).map_or(0, |(_, end)| end);
    line[from..]
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .filter(|word| !RETRY_FILLERS.contains(&word.as_str()))
        .collect()
}

/// Whether `line` mostly repeats `held`: at least [`RETRY_SHARE_TENTHS`]
/// of `held`'s words ([`retry_words`]) are in it, and at least
/// [`RETRY_LEAST_WORDS`]. "Yes, I can." after "Daniel, can you come at
/// two?" shares one word of five, and is no retry. Only when `held` opens
/// with a word Deepgram writes for the lamp's name, set off ("One,",
/// "Wang,", "Lung,"; [`ONE_STAND_INS`], [`STAND_INS_WITH_A_SIGN`]): after a
/// real name ("Daniel, can you send me the file?") a reply echoes the
/// question ("I can send you the file.") and stays that person's (Seventh's
/// P2 on #4953). A line in unspaced Japanese, Chinese or Korean is one
/// "word" here, so it is never a retry, and is judged as before.
pub(crate) fn retries(held: &str, line: &str) -> bool {
    let for_the_lamp =
        crate::second_provider::first_word_set_off(held).is_some_and(|(start, end)| {
            ONE_STAND_INS
                .iter()
                .chain(STAND_INS_WITH_A_SIGN)
                .any(|word| held[start..end].eq_ignore_ascii_case(word))
        });
    if !for_the_lamp {
        return false;
    }
    let held = retry_words(held);
    let line = retry_words(line);
    let shared = held.intersection(&line).count();
    shared >= RETRY_LEAST_WORDS && shared * 10 >= held.len() * RETRY_SHARE_TENTHS
}

/// [`STAND_ALONE_INS`] when they count, else none.
fn stand_alone(counted: bool) -> &'static [&'static str] {
    if counted { STAND_ALONE_INS } else { &[] }
}

/// Greetings that may come before the name of a call ("Hey Lamp,").
pub(crate) const GREETINGS: &[&str] = &["hey", "hi", "ok", "okay", "oh", "hello"];

/// How far into a line a hearing of the name may begin and still be "Hey
/// Lamp" at its start, with `PAI_NAME_HEY_ONLY`, when the word after the
/// greeting is the name or like it: the greeting, a pause of up to about a
/// second, and the name, with the soft lead. Wider than
/// [`NAME_AT_THE_START_US`] (1.3 s), which needs no such word: on lamp-74ff
/// on 26 Nov a played "Hey, Lamp. What day is it today?" was heard 1.93 s in.
pub const HEY_AT_THE_START_US: u64 = 2_500_000;

/// Whether `word` is a greeting a call may open with ([`GREETINGS`]).
pub(crate) fn is_greeting(word: &str) -> bool {
    GREETINGS
        .iter()
        .any(|greeting| word.eq_ignore_ascii_case(greeting))
}

/// Whether `word` is the lamp's name or a word the service has written for
/// it ([`STAND_INS`], [`STAND_ALONE_INS`]): for a name a person gives, where
/// such a word opening the line called the lamp (`known_faces`).
pub(crate) fn written_for_the_name(word: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.alone(word);
    }
    ["lamp", "lamb"]
        .iter()
        .chain(STAND_INS)
        .chain(STAND_ALONE_INS)
        .any(|known| word.eq_ignore_ascii_case(known))
}

/// [`called`], with the name counted only where it is said to the lamp
/// (`PAI_NAME_IN_PASSING=ignored`, #829): opening a sentence, after any
/// greeting ("Lamp, ...", "Hey Lamp, ...", "Okay. Lamp, ..."), or right
/// after a comma ("..., Lamp?", "Can you, lamp, ..."). "I left the lamp
/// on", "a new lamp", "her desk lamp" are not calls. What the service
/// writes in the name's place is read as [`called`] reads it: first, or
/// after a greeting.
pub fn called_by_name(heard: &str) -> bool {
    called_by_name_on(heard, false)
}

/// [`called_by_name`], with the words written for the lamp's name standing
/// alone ([`STAND_ALONE_INS`]) counted as its call when `stand_alone_ins`:
/// on the second route only ([`Attention::count_stand_alone_ins`]).
pub fn called_by_name_on(heard: &str, stand_alone_ins: bool) -> bool {
    name_said_to(heard, stand_alone(stand_alone_ins), true)
}

/// Whether `heard` says the name to the lamp. With `stand_ins`, the words
/// the recognizer writes in its place count too.
fn name_said_to(heard: &str, alone: &[&str], stand_ins: bool) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.called(heard);
    }
    // Words, and the punctuation between them that marks a sentence's start
    // or a comma.
    #[derive(Clone, Copy, PartialEq)]
    enum Token<'a> {
        Word(&'a str),
        Comma,
        Stop,
    }
    let mut tokens = Vec::new();
    let mut word_start = None;
    for (at, c) in heard.char_indices() {
        if c.is_alphanumeric() {
            word_start.get_or_insert(at);
            continue;
        }
        if let Some(start) = word_start.take() {
            tokens.push(Token::Word(&heard[start..at]));
        }
        match c {
            ',' | ';' | ':' => tokens.push(Token::Comma),
            '.' | '?' | '!' => tokens.push(Token::Stop),
            _ => {}
        }
    }
    if let Some(start) = word_start {
        tokens.push(Token::Word(&heard[start..]));
    }
    let is = |word: &str, list: &[&str]| list.iter().any(|known| word.eq_ignore_ascii_case(known));
    let said_to = tokens.iter().enumerate().any(|(at, token)| {
        let Token::Word(word) = token else {
            return false;
        };
        // The name, or a word written for it set off as a name is: nothing
        // after it but a comma, a stop or the line's end.
        let standing_alone = is(word, alone)
            && matches!(
                tokens.get(at + 1),
                None | Some(Token::Comma) | Some(Token::Stop)
            );
        if !(is(word, &["lamp", "lamb"]) || standing_alone) {
            return false;
        }
        // What came before it, greetings passed over.
        let before = tokens[..at]
            .iter()
            .rev()
            .find(|token| !matches!(token, Token::Word(word) if is(word, GREETINGS)));
        matches!(before, None | Some(Token::Comma) | Some(Token::Stop))
    });
    let words: Vec<&str> = tokens
        .iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(*word),
            _ => None,
        })
        .collect();
    said_to
        || (stand_ins && called_by_stand_in(&words))
        || calls_as_written(heard, crate::language::now()).any(|call| stand_ins || call.real)
}

/// Whether what was heard is the lamp's name alone, or a word written for
/// it, with greetings at most: "Lamp.", "Hey Lamp,", "Hey, Lynn." A call cut
/// off at a pause, the rest still to come. For the second route's carry, so
/// read as that route reads a call: [`called_by_name_on`] with the words
/// written for the name standing alone (#1973).
pub fn only_the_name(heard: &str) -> bool {
    if let Some(robot) = crate::call_name::robot() {
        return robot.alone(heard);
    }
    let is = |word: &str, list: &[&str]| list.iter().any(|known| word.eq_ignore_ascii_case(known));
    let words: Vec<&str> = heard
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().any(|word| !is(word, GREETINGS))
        && words.iter().all(|word| {
            is(word, GREETINGS)
                || is(word, &["lamp", "lamb"])
                || is(word, STAND_INS)
                || is(word, STAND_ALONE_INS)
        })
        && called_by_name_on(heard, true)
        || only_the_name_as_written(heard, crate::language::now())
}

/// How the owner's language's speech to text writes the lamp's name and the
/// "Hey" before it (#4473: on lamp-52e6 on 30 Oct, with `ja`, "Hey Lamp.
/// 今何時ですか？" came back as 「エイランク、今何時ですか。」). English has
/// none: its name is read as above, and nothing here changes it. `real`
/// are the name itself, read where the name is; `stand_ins` are words
/// speech to text writes for it that are also other words ("ランク" is
/// "rank", "làm" is "do"), read only set off, alone in their clause past
/// any greetings (a greeting alone is not enough: "Ê làm bài tập chưa?").
struct Written {
    greetings: &'static [&'static str],
    real: &'static [&'static str],
    stand_ins: &'static [&'static str],
    /// Spaced words (Vietnamese): a greeting or a stand-in is a whole word.
    /// Otherwise a greeting or a stand-in is a clause's opening characters.
    whole_words: bool,
    /// A character that, right after the name itself, makes it no call:
    /// more katakana, a longer word (「ランプシェード」), where a particle or
    /// a verb still calls (「ランプを消して」); a Korean subject or object
    /// particle, talk about the lamp ("램프가 고장났어."), where "렘프야"
    /// calls. Chinese, often written unpunctuated ("兰普现在几点"), has none.
    not_the_name: fn(char) -> bool,
    /// The stand-ins are everyday one-word replies ("Làm!" is "do it!",
    /// "Lắm." is "a lot."): they count only in the line's first clause,
    /// greeted ("Hây lăm.") or with more clauses after ("Làm, mấy giờ rồi?").
    everyday: bool,
    /// Stand-ins that are also common words anywhere else (前 is "before",
    /// "front": 「前に」, 「この前」, 「前の日」, 「駅の前で」, a bare 「前。」 as
    /// "forward." in a reply): a call only as the line's whole first token,
    /// with no greeting, followed by punctuation, a space or the line's end.
    /// 前 joined to what follows (「前のプレゼント…」, the call merged into a
    /// word, seen on lamp-52e6, #4866) and 前 after a filler (「はい、前。」)
    /// are misses, taken over answering room talk that opens with 「前の…」.
    line_start: &'static [&'static str],
}

fn written(language: Language) -> Written {
    match language {
        Language::Japanese => Written {
            // "a": 「Aランク。」 for "Hey Lamp." on lamp-52e6 (#4554).
            greetings: &["hey", "ヘイ", "エイ", "a"],
            real: &["ランプ", "らんぷ"],
            // 「ヘイ、マンプ。」 on lamp-52e6 (#4554): マンプス is "mumps".
            stand_ins: &["ランク", "マンプ"],
            whole_words: false,
            not_the_name: |c| matches!(c, '\u{30A0}'..='\u{30FF}'),
            everyday: false,
            // 「前、今何時？」 for "Hey Lamp, …" on lamp-52e6 (#4866).
            line_start: &["前"],
        },
        Language::Chinese => Written {
            greetings: &["hey", "嘿", "嗨"],
            real: &["兰普", "蓝普", "lamp"],
            stand_ins: &[],
            whole_words: false,
            not_the_name: |_| false,
            everyday: false,
            line_start: &[],
        },
        Language::Korean => Written {
            greetings: &["hey", "헤이"],
            real: &["램프", "렘프"],
            stand_ins: &[],
            whole_words: false,
            not_the_name: |c| "가를이은는의도".contains(c),
            everyday: false,
            line_start: &[],
        },
        // "Lamp" stays Latin and is read as English reads it; "làm" and
        // "lắm" are everyday words, so never one mid-sentence.
        Language::Vietnamese => Written {
            greetings: &["hey", "hây", "hê", "ê", "này"],
            real: &[],
            stand_ins: &["lam", "lăm", "làm", "lắm", "lem"],
            whole_words: true,
            not_the_name: |_| false,
            everyday: true,
            line_start: &[],
        },
        // French (#8381): the call is "Hey Lamp", as in English, and read
        // as English reads it. "Lampe", the everyday word for a lamp ("la
        // lampe est cassée"), is never the name (the owner, 23 Nov).
        // Deepgram `fr` writes the English call as "Hey man.", "Hé make.",
        // "Hey madame." and "Thème." (#8517, lamp-e82d, 25 Nov): stand-ins,
        // everyday words, so only greeted or set off in the first clause.
        Language::French => Written {
            greetings: &["hey", "hé"],
            real: &[],
            // "Thème" is an everyday word too: only set off, as the others
            // ("Thème de la soirée ?" is no call, SubDarren's P2 on #8571).
            stand_ins: &["man", "make", "madame", "thème"],
            whole_words: true,
            not_the_name: |_| false,
            everyday: true,
            line_start: &[],
        },
        // Danish (#9703): the call is "Hey Lamp", as in English and French,
        // and read as English reads it. "Lampe", the everyday word for a
        // lamp ("lampen er i stykker"), is never the name, as French's.
        // Deepgram `da` may write the English "Hey" as Danish "Hej": "Hej
        // Lamp" opens a line as "Hey Lamp" does, the name a whole word.
        // What else it writes for the call is not yet seen on a lamp, so
        // there are no stand-ins.
        Language::Danish => Written {
            greetings: &["hey", "hej"],
            real: &["lamp"],
            stand_ins: &[],
            whole_words: true,
            not_the_name: char::is_alphanumeric,
            everyday: false,
            line_start: &[],
        },
        // Spanish (#10520): the call is "Hey Lamp", as in English, French and
        // Danish, and read as English reads it. "Lámpara", the everyday word
        // for a lamp ("la lámpara está rota"), is never the name, nor is
        // "lampara" written without its accent. Deepgram `es` may write the
        // English "Hey" as "Ey", "Hei" or "Hay": each opens a line as "Hey"
        // does, before "Lamp" as a whole word ("Hay" alone, "there is", is
        // never a call). What else `es` writes for the call is not yet seen
        // on a lamp, so there are no stand-ins.
        Language::Spanish => Written {
            greetings: &["hey", "ey", "hei", "hay"],
            real: &["lamp"],
            stand_ins: &[],
            whole_words: true,
            not_the_name: char::is_alphanumeric,
            everyday: false,
            line_start: &[],
        },
    }
}

/// A clause that opens with the name as [`Written`].
#[derive(Clone, Copy)]
struct WrittenCall {
    /// The name itself, not a stand-in.
    real: bool,
    greeted: bool,
    /// Nothing after it in its clause.
    set_off: bool,
}

/// What `heard` is split into clauses at: any punctuation, the ideographic
/// "、" and "。" among it.
fn clauses(heard: &str) -> impl Iterator<Item = &str> {
    heard
        .split(|c: char| !c.is_alphanumeric() && !c.is_whitespace())
        .map(str::trim)
        .filter(|clause| !clause.is_empty())
}

/// `text` past `word` at its start, lower case already, or `None`.
fn past<'a>(text: &'a str, word: &str, whole: bool) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    (!whole || !rest.starts_with(char::is_alphanumeric)).then_some(rest)
}

/// Each clause's call with the name as `language` writes it, in order,
/// `None` for a clause that is none: at its start, past greetings, as the
/// English name is read at a sentence's start. Empty for English.
fn calls_by_clause(heard: &str, language: Option<Language>) -> Vec<Option<WrittenCall>> {
    let Some(written) = language.map(written) else {
        return Vec::new();
    };
    let clauses: Vec<&str> = clauses(heard).collect();
    let last = clauses.len().saturating_sub(1);
    clauses
        .iter()
        .enumerate()
        .map(|(at, clause)| {
            opens_as_written(clause, &written)
                .filter(|call| {
                    call.real || !written.everyday || at == 0 && (call.greeted || at < last)
                })
                .or_else(|| (at == 0).then(|| opens_line(heard, &written)).flatten())
        })
        .collect()
}

/// Each call in `heard` with the name as `language` writes it. None for
/// English.
fn calls_as_written(heard: &str, language: Option<Language>) -> impl Iterator<Item = WrittenCall> {
    calls_by_clause(heard, language).into_iter().flatten()
}

/// `clause`, lower case, past the greetings it opens with, and whether
/// there were any.
fn past_greetings(clause: &str, written: &Written) -> (String, bool) {
    let lower = clause.to_lowercase();
    let mut rest = lower.as_str();
    let mut greeted = false;
    while let Some(after) = written
        .greetings
        .iter()
        .find_map(|greeting| past(rest, greeting, written.whole_words))
    {
        rest = after.trim_start();
        greeted = true;
    }
    (rest.to_owned(), greeted)
}

fn opens_as_written(clause: &str, written: &Written) -> Option<WrittenCall> {
    let (rest, greeted) = past_greetings(clause, written);
    let rest = rest.as_str();
    let names = written.real.iter().filter_map(|name| {
        let after = rest.strip_prefix(name)?;
        (!after.starts_with(written.not_the_name)).then_some((after, true))
    });
    let stand_ins = (written.stand_ins.iter())
        .filter_map(|name| Some((past(rest, name, written.whole_words)?, false)));
    names.chain(stand_ins).find_map(|(after, real)| {
        let set_off = after.trim().is_empty();
        (real || set_off).then_some(WrittenCall {
            real,
            greeted,
            set_off,
        })
    })
}

/// The line opening with one of [`Written::line_start`] as its whole first
/// token: nothing before it, and after it punctuation, a space or the
/// line's end, never another character. Set off when nothing else is in
/// its clause.
fn opens_line(heard: &str, written: &Written) -> Option<WrittenCall> {
    let after =
        (written.line_start.iter()).find_map(|word| heard.trim_start().strip_prefix(word))?;
    if after.starts_with(char::is_alphanumeric) {
        return None;
    }
    let clause = clauses(after)
        .next()
        .filter(|_| after.starts_with(char::is_whitespace));
    Some(WrittenCall {
        real: false,
        greeted: false,
        set_off: clause.is_none(),
    })
}

/// [`only_the_name`] for the name as `language` writes it: every clause a
/// greeting or the name set off, the name in one ("エイランク。", "嘿，兰普",
/// "Hây lăm"; not a bare Vietnamese stand-in, "Làm!", "Này, làm.").
/// Onboarding's how_you_sound takes such a line as its call
/// (`second_provider::name_alone`).
pub(crate) fn only_the_name_as_written(heard: &str, language: Option<Language>) -> bool {
    let Some(written) = language.map(written) else {
        return false;
    };
    let mut named = false;
    let calls = calls_by_clause(heard, language);
    let all = clauses(heard).zip(calls).all(|(clause, call)| match call {
        Some(call) if call.set_off => {
            named = true;
            true
        }
        Some(_) => false,
        None => past_greetings(clause, &written).0.is_empty(),
    });
    all && named
}

fn called_by_stand_in(words: &[&str]) -> bool {
    let is = |word: &str, list: &[&str]| list.iter().any(|known| word.eq_ignore_ascii_case(known));
    words
        .iter()
        .find(|word| !is(word, GREETINGS))
        .is_some_and(|word| is(word, STAND_INS))
}

/// Whether a call for this function is the start of an answer, to be
/// decided like one: every call but the two that only say something about
/// what was heard and do nothing.
pub fn answers(function: &str) -> bool {
    function != HEARD_MY_NAME && function != crate::tools::NOT_FOR_ME
}

/// Whether an answer is played, and why, for the record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Play(&'static str),
    Hold(&'static str),
}

/// The lamp's name counts for a request if it began to be heard no longer
/// than this before the request began: the name is the first thing said,
/// and the voice takes a moment to be sure someone is speaking.
pub const NAME_BEFORE_US: u64 = 1_500_000;

const NAMED: &str = "its name was heard in the room's sound";

/// With `PAI_NAME_SECOND_SIGN=on`, a hearing of the name that began no
/// later than this into the line's sound (from [`NAME_BEFORE_US`] before
/// it) is the name at the line's start, a call ("Hey Lamp, …", "Lamp, …"),
/// and is its own second sign ([`Attention::weigh_the_name`]). Both times
/// are the voice's: the line's sound opens with its first block, the
/// detector's pre-roll (`activity::PRE_ROLL_BLOCKS`, 0.3 s, dated when each
/// block was read), and a hearing is dated from when it began, the time
/// `pai-name` said it less its `ago_ms`, never from when it was said
/// (`pai-name` says one once its score falls, up to 0.8 s on). But
/// `pai-name`'s "began" is when its score reached the bar, which is as the
/// name ends and a little after, not as the name is first said. On
/// lamp-4ace on 2026-10-21 at 08:06 (b0802) "Hey Lamp, good morning!",
/// played at 08:06:33.988, was heard from about 08:06:35.05, about 1.06 s
/// on, and was dropped with 0.7 s here (the first builder at 09:12 on
/// #1722). Taking the line's sound as opening when it was played (the
/// pre-roll against the speaker's and the detector's delays, not
/// measured), "Lamp" ends about 0.8 s in at 0.3 s a word, so the hearing
/// began about a quarter of a second after the name's end. A passing mention
/// comes a few words in ("Yes, the lamp looked at me…", "I left the lamp
/// on…"), its hearing from about 1.55 s in. On 03:38 the same greeting,
/// its words written "Mainland. Good morning.", was dropped without the
/// sign at all (the first builder at 03:54 on #1722).
// ponytail: one played greeting measured, between it and the earliest
// passing mention; set it again from the journal's "began … ms into the
// line" once more played tests are read.
pub const NAME_AT_THE_START_US: u64 = 1_300_000;

/// A tap on the lamp's head (#711, `docs/creature.md` "Touch") counts as a
/// call for a request that begins no longer than this after it: the tap
/// asks the lamp to listen, and the person may take a breath first. It is
/// the one window the lamp shows it listens for, the ring's listening face
/// ([`crate::ring_face::TAP_LISTENS_US`]) uses the control turn window.
/// A request that begins inside it keeps it however long it goes on.
pub const TAPPED_BEFORE_US: u64 = 8_000_000;
// The ring keeps the listening face at rest for the same window.
const _: () = assert!(TAPPED_BEFORE_US == crate::ring_face::TAP_LISTENS_US);
/// A computer opened a turn through pai-control (`docs/control.md`,
/// "Turns and listening"), and the line began in its window: a call, as a
/// tap is. The voice decides the window ([`ONE_REPLY_WINDOW_US`]);
/// this worker is told only which request began in it.
const OPENED: &str = "a computer opened a turn for it to answer";

/// The provider worker's flag for taking the head's taps (#711), given
/// with `PAI_HEAD_TOUCH=on`. The worker reads them from the bus, so they
/// count only when it has one (`PAI_BUS=on`), as the name heard does.
pub const HEAD_TOUCH_FLAG: &str = "--head-touch";

/// The provider worker's arguments for the head's taps.
pub fn head_touch_arguments_from_environment() -> Vec<String> {
    if crate::hand_controls::head_touch_from_environment() {
        vec![HEAD_TOUCH_FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// Take a leading `--head-touch` off a worker's flags.
pub fn take_head_touch(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == HEAD_TOUCH_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// The rule. `fresh`: the request is one of its session's first
/// [`FRESH_REQUESTS`]. `heard`: the text of what was heard since the
/// request began, empty when none has arrived. `named`: the lamp's name
/// was heard in the sound itself as the request began (`docs/name.md`),
/// which like the text can speak for playing and never against.
pub fn decide(
    room: Room,
    going_on: bool,
    own: bool,
    fresh: bool,
    heard: &str,
    named: bool,
) -> Verdict {
    decide_busy(room, going_on, own, fresh, heard, named, false, None)
}

pub(crate) const TURNED: &str = "someone is turned to the lamp";
pub(crate) const GOING_ON: &str = "a conversation with the lamp is going on";
/// Two first reasons that, with `--spoken-to`, let nothing out alone: a line
/// let out so had another sign as well (the second route names it, #1712).
pub(crate) const TRUSTED: &str = "the session has heard enough to be trusted";
pub(crate) const ROOM_NOT_BUSY: &str = "the room is not known to be busy";
/// The strict busy rule's holds ([`decide_busy`]).
pub(crate) const BUSY_NAMED_UNTURNED: &str =
    "a busy room: its name was heard in the sound, and nobody is turned to the lamp";
pub(crate) const BUSY_UNCALLED: &str =
    "a busy room, and nothing shows it was called or that anyone is turned to the lamp";
/// With `PAI_NAME_OR_FOLLOW_UP` ([`Attention::face_shows`]): the strict
/// busy rule's hold of a line whose only sign is a face turned to the lamp.
pub(crate) const BUSY_TURNED_ALONE: &str =
    "a busy room: someone is turned to the lamp, but nothing else shows it was called";
/// The text calling the lamp, as the rule says it.
pub(crate) const CALLED_IN_TEXT: &str = "the text shows it was called";

/// A hearing of the name this sure counts as a call in a busy room even
/// with nobody seen turned to the lamp. On lamp-4ace on 2026-10-14, from
/// 07:45 to 13:02 with nobody calling it, the part that listens for the
/// name heard it 17 times in people's talk, at 0.903 to 0.997; played calls
/// that afternoon scored 1.000, 1.000, 0.999 and 0.922.
pub const SURE_SCORE: f32 = 0.999;

/// The same, in its busy form when `strict` ([`BUSY_FLAG`]): in a busy room
/// every request is covered, not only a new session's first, and the name
/// heard in the sound counts only with someone turned to the lamp.
/// `turned`: whether the eyes' newest fresh look has a face turned to the
/// lamp (`crate::bus_out::someone_turned_to_lamp`), which speaks for
/// playing and never against.
#[allow(clippy::too_many_arguments)]
pub fn decide_busy(
    room: Room,
    going_on: bool,
    own: bool,
    fresh: bool,
    heard: &str,
    named: bool,
    strict: bool,
    turned: Option<bool>,
) -> Verdict {
    decide_called(
        room,
        going_on,
        own,
        fresh,
        called(heard),
        named,
        strict,
        turned,
        true,
    )
}

/// [`decide_busy`] with whether the text shows a call already read, and
/// whether a face turned to the lamp lets a line out alone
/// (`turned_alone`): it does unless `PAI_NAME_OR_FOLLOW_UP`
/// ([`Attention::face_shows`]), and then it only confirms the name heard.
#[allow(clippy::too_many_arguments)]
fn decide_called(
    room: Room,
    going_on: bool,
    own: bool,
    fresh: bool,
    called_in_text: bool,
    named: bool,
    strict: bool,
    turned: Option<bool>,
    turned_alone: bool,
) -> Verdict {
    if own {
        Verdict::Play("the lamp began this turn itself")
    } else if !(fresh || strict && room == Room::Busy) {
        Verdict::Play(TRUSTED)
    } else if room != Room::Busy {
        Verdict::Play(ROOM_NOT_BUSY)
    } else if going_on {
        Verdict::Play(GOING_ON)
    } else if called_in_text {
        Verdict::Play(CALLED_IN_TEXT)
    } else if turned == Some(true) && (turned_alone || named) {
        Verdict::Play(TURNED)
    } else if named && !strict {
        Verdict::Play(NAMED)
    } else if strict && named {
        Verdict::Hold(BUSY_NAMED_UNTURNED)
    } else if strict && turned == Some(true) {
        Verdict::Hold(BUSY_TURNED_ALONE)
    } else if strict {
        Verdict::Hold(BUSY_UNCALLED)
    } else {
        Verdict::Hold("a new session in a busy room, and nothing shows it was called")
    }
}

#[cfg(test)]
mod tests {

    /// #753: this home's bar is read from setup's file once it fits, looked
    /// at again only every [`NEAR_READ_EVERY`], and the default is kept
    /// without one, or with one its own tries don't make.
    #[test]
    fn this_homes_near_bar_is_read_from_setups_file_and_the_default_kept_without_one() {
        use super::{NEAR_READ_EVERY, NEAR_RISE_DB, NearBar};
        use std::time::{Duration, Instant};
        let folder = std::env::temp_dir().join(format!("lamp-near-bar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("near-call.json");
        let mut bar = NearBar::new(path.clone());
        let at = Instant::now();
        assert_eq!(bar.now(at), NEAR_RISE_DB);
        let tries = [22.4, 25.0, 23.1].map(|rise_db| pai_near_call::Try {
            rise_db,
            score: Some(0.98),
            heard_by: pai_near_call::HeardBy::Name,
        });
        let measured = pai_near_call::Calibrated::of(tries.to_vec(), 1_760_000_000).unwrap();
        pai_near_call::write(&path, &measured).unwrap();
        // Not looked at again within the interval.
        assert_eq!(bar.now(at + Duration::from_secs(1)), NEAR_RISE_DB);
        assert_eq!(bar.now(at + NEAR_READ_EVERY), 19.4);
        assert_eq!(bar.now(at + NEAR_READ_EVERY * 2), 19.4);
        // A bar its tries don't make, then no file: the default again.
        let edited = pai_near_call::Calibrated {
            near_rise_db: 30.0,
            ..measured
        };
        std::thread::sleep(Duration::from_millis(20));
        pai_near_call::write(&path, &edited).unwrap();
        assert_eq!(bar.now(at + NEAR_READ_EVERY * 3), NEAR_RISE_DB);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(bar.now(at + NEAR_READ_EVERY * 4), NEAR_RISE_DB);
    }

    use super::*;

    /// #4866, lamp-52e6 on 2 Nov: with `ja`, "Hey Lamp." came back as 「前」
    /// opening the line. Only the line's whole first token set off counts;
    /// 前 joined to anything after it, or past the first clause, is none.
    #[test]
    fn a_ja_line_opening_with_mae_set_off_is_the_call() {
        use Language::{Chinese, Japanese, Korean, Vietnamese};
        let called = |heard: &str, language| calls_as_written(heard, language).next().is_some();
        for heard in [
            "前、今何時？",
            "前。ちょっと疲れやすいんです。",
            "前 今夜は何を食べようかな。",
            "前",
            "前。",
        ] {
            assert!(called(heard, Some(Japanese)), "{heard}");
            assert!(!called(heard, None), "English adds nothing: {heard}");
        }
        for heard in [
            // Merged into the next word: a miss, taken over a false call.
            "前のプレゼントを探しています。",
            // A filler before it puts it past the line's first clause.
            "はい、前。明日の朝は早いです。",
            "前に言ったけど、明日は休みだよ。",
            "前回の話",
            "前の日",
            "この前の話",
            "駅の前で待ってる。",
            "どっちに行く？前。",
            "エイ前。",
        ] {
            assert!(!called(heard, Some(Japanese)), "{heard}");
        }
        assert!(only_the_name_as_written("前。", Some(Japanese)));
        assert!(!only_the_name_as_written("前 今夜は", Some(Japanese)));
        for (language, heard) in [
            (Chinese, "前，现在几点？"),
            (Korean, "前, 지금 몇 시야?"),
            (Vietnamese, "前, mấy giờ rồi?"),
        ] {
            assert!(!called(heard, Some(language)), "{heard}");
            assert!(!called(heard, None), "{heard}");
        }
    }

    /// #4473, lamp-52e6 on 30 Oct: with `ja`, "Hey Lamp. 今何時ですか？" came
    /// back as 「エイランク、今何時ですか。」 and was not taken as a call. The
    /// name as each language writes it is a call; English adds nothing; the
    /// sound inside a word, or an everyday word mid-sentence, is none.
    #[test]
    fn the_name_is_heard_as_each_language_writes_it() {
        use Language::{Chinese, Danish, French, Japanese, Korean, Spanish, Vietnamese};
        let called = |heard: &str, language| calls_as_written(heard, language).next().is_some();
        for (language, heard) in [
            (Japanese, "エイランク、今何時ですか。"),
            (Japanese, "ヘイランプ、電気をつけて。"),
            (Japanese, "エイランプ。"),
            (Japanese, "ヘイランク、天気は？"),
            (Japanese, "ランプ、今何時ですか。"),
            (Japanese, "らんぷ、聞こえる？"),
            (Japanese, "今何時ですか。ランク。"),
            (Japanese, "ヘイ、マンプ。"),
            (Japanese, "Aランク。今何時？"),
            (Japanese, "Aランク、明日の天気は？"),
            (Chinese, "兰普，现在几点？"),
            (Chinese, "蓝普，开灯。"),
            (Chinese, "嘿兰普，现在几点？"),
            (Chinese, "嗨兰普。"),
            (Chinese, "嘿Lamp，现在几点？"),
            (Korean, "램프, 지금 몇 시야?"),
            (Korean, "헤이 램프, 지금 몇 시야?"),
            (Korean, "렘프야, 불 켜 줘."),
            (Vietnamese, "Hây lăm, mấy giờ rồi?"),
            (Vietnamese, "Hê lăm, bật đèn lên."),
            (Vietnamese, "Này lem, mấy giờ rồi?"),
            (Vietnamese, "Làm, mấy giờ rồi?"),
            (Vietnamese, "Ê lắm."),
            // #8517: "Hey Lamp," said in English, then French, as Deepgram
            // `fr` wrote it on lamp-e82d.
            (French, "Hey man. Et l'heure est-il"),
            (
                French,
                "Hé make. Je voudrais refaire l'étape de mon prénom.",
            ),
            (French, "Hey madame. Refais l'étape, s'il te plaît."),
            (French, "Hé man. Oui."),
            (French, "Thème. Comment dire merci en anglais"),
            // #9703: "Hey Lamp," said in English, as Deepgram `da` may
            // write it.
            (Danish, "Hej Lamp, hvad er klokken?"),
            (Danish, "Hej lamp. Tænd lyset."),
            (Danish, "Lamp, sluk lyset."),
            // #10520: "Hey Lamp," said in English, as Deepgram `es` may
            // write it.
            (Spanish, "Hey Lamp, ¿qué hora es?"),
            (Spanish, "Ey Lamp, ¿qué hora es?"),
            (Spanish, "Hei lamp. Prende la luz."),
            (Spanish, "Hay Lamp, apaga la luz."),
            (Spanish, "Lamp, apaga la luz."),
        ] {
            assert!(called(heard, Some(language)), "{heard}");
            assert!(!called(heard, None), "English adds nothing: {heard}");
        }
        for (language, heard) in [
            (Japanese, "今何時ですか。"),
            (Japanese, "クランクを回す。"),
            (Japanese, "ランクを上げたい。"),
            (Chinese, "我买了一个兰普。"),
            (Korean, "캠프 가고 싶어."),
            (Korean, "어제 캠프에서 램프를 샀어."),
            (Vietnamese, "Tôi làm việc nhiều lắm."),
            (Vietnamese, "Làm việc đi."),
            (Vietnamese, "Lắm chuyện quá."),
            // A greeting alone does not make a stand-in a call: it must be
            // set off, alone in its clause.
            (Vietnamese, "Ê làm bài tập chưa?"),
            (Japanese, "エイランクのホテルに泊まった。"),
            (Japanese, "エイランクだね。"),
            (Japanese, "Aランクのホテルに泊まった。"),
            (Japanese, "Aランクだね。"),
            (Japanese, "マンプス"),
            (Japanese, "マンプスにかかった。"),
            (Japanese, "A lamp is on the desk."),
            // Vietnamese's stand-ins are everyday one-word replies: only
            // in the first clause, greeted or with more after.
            (Vietnamese, "Ừ, làm."),
            (Vietnamese, "Làm!"),
            (Vietnamese, "Lắm."),
            (Vietnamese, "Nhiều không? Lắm."),
            (Vietnamese, "Này, làm."),
            (Vietnamese, "Lem."),
            (Vietnamese, "Ừ, làm đi."),
            // French's call is "Hey Lamp", as English's: "lampe", the
            // everyday word for a lamp, never is one (the owner, 23 Nov).
            (French, "La lampe est cassée."),
            (French, "Éteins la lampe."),
            (French, "Lampe."),
            (French, "Oui, lampe."),
            (French, "Hé lampe, quelle heure est-il ?"),
            (French, "Lampe, allume la lumière."),
            (French, "Hey lampe."),
            // Its stand-ins are everyday words: never mid-sentence, never
            // a later clause, never "Hé non" (the row's negative).
            (French, "Hé non, je ne viens pas."),
            (French, "C'est un thème difficile."),
            (French, "Le thème de la soirée."),
            (French, "Thème de la soirée ?"),
            (French, "Thème du jour, les pirates."),
            (French, "Oui, man."),
            (French, "Hey man tu viens ce soir ?"),
            (French, "Man."),
            // Danish's call is "Hey Lamp" too: "lampe", the everyday word
            // for a lamp, never is one.
            (Danish, "Lampen er i stykker."),
            (Danish, "Sluk lampen."),
            (Danish, "Lampe."),
            (Danish, "Ja, lampe."),
            (Danish, "Hej lampe, hvad er klokken?"),
            (Danish, "Hej, hvordan går det?"),
            // Spanish's call is "Hey Lamp" too: "lámpara", the everyday word
            // for a lamp, never is one, nor is a bare "Hay" ("there is").
            (Spanish, "La lámpara está rota."),
            (Spanish, "Apaga la lámpara."),
            (Spanish, "Lámpara."),
            (Spanish, "Sí, lámpara."),
            (Spanish, "Ey lámpara, ¿qué hora es?"),
            (Spanish, "Hay lampara en la mesa."),
            (Spanish, "Hay, qué lindo día."),
            (Spanish, "Ey, ¿cómo estás?"),
            // The name opening a longer word, or Korean's subject or
            // object particle after it, is talk about a lamp.
            (Japanese, "ランプシェード"),
            (Korean, "램프가 고장났어."),
            (Korean, "램프를 꺼 줘."),
        ] {
            assert!(!called(heard, Some(language)), "{heard}");
        }
        for (language, heard) in [
            (Japanese, "ランプ"),
            (Japanese, "ランプ 消して"),
            (Japanese, "ランプを消して"),
            (Chinese, "兰普现在几点"),
            (Korean, "램프야"),
            (Korean, "헤이 램프"),
        ] {
            assert!(called(heard, Some(language)), "{heard}");
        }
        // The line opens with it, greeted or set off.
        // "Hey Lamp" in French is read as English reads it.
        assert!(super::called("Hey Lamp, quelle heure est-il ?"));
        // Onboarding's how_you_sound: the name alone, greetings at most.
        for (language, alone) in [
            (Japanese, "エイランク。"),
            (Japanese, "ヘイ、ランプ。"),
            (Japanese, "ヘイ、マンプ。"),
            (Japanese, "Aランク。"),
            (Chinese, "嘿兰普。"),
            (Korean, "헤이 램프."),
            (Vietnamese, "Hây lăm."),
            // #8517: "Hey Lamp." said in English, as Deepgram `fr` writes it.
            (French, "Hey man."),
            (French, "Hé make."),
            (French, "Hey madame."),
            (Danish, "Hej Lamp."),
            (Danish, "Hej, Lamp."),
            (Spanish, "Ey Lamp."),
            (Spanish, "Hay, Lamp."),
            (Spanish, "Hei Lamp."),
        ] {
            assert!(only_the_name_as_written(alone, Some(language)), "{alone}");
            assert!(!only_the_name_as_written(alone, None), "{alone}");
        }
        for (language, not) in [
            (Japanese, "エイランク、今何時ですか。"),
            (Japanese, "ヘイ。"),
            (Japanese, "クランク。"),
            (Korean, "캠프."),
            (Vietnamese, "Làm việc."),
            (Vietnamese, "Làm!"),
            (Vietnamese, "Lắm."),
            (Vietnamese, "Lem."),
            (Vietnamese, "Này, làm."),
            (French, "Lampe."),
            (French, "La lampe."),
            (French, "Hé lampe."),
            (Danish, "Lampe."),
            (Danish, "Hej lampe."),
            (Danish, "Hej."),
            (Spanish, "Lámpara."),
            (Spanish, "Ey lámpara."),
            (Spanish, "Hay."),
        ] {
            assert!(!only_the_name_as_written(not, Some(language)), "{not}");
        }
    }

    #[test]
    fn the_head_touch_flag_is_taken_only_first() {
        let flags = |list: &[&str]| list.iter().map(|flag| flag.to_string()).collect::<Vec<_>>();
        let given = flags(&[HEAD_TOUCH_FLAG, "--bus-root", "/run/pai-bus"]);
        let (on, rest) = take_head_touch(&given);
        assert!(on);
        assert_eq!(rest, &given[1..]);
        let without = flags(&["--bus-root", "/run/pai-bus"]);
        assert_eq!(take_head_touch(&without), (false, &without[..]));
    }

    #[test]
    fn busy_near_is_the_busy_rule_with_the_near_call() {
        assert_eq!(arguments(Some("busy-near")), [FLAG, BUSY_FLAG, NEAR_FLAG]);
        assert_eq!(arguments(Some("busy")), [FLAG, BUSY_FLAG]);
        let flags = vec![NEAR_FLAG.to_owned(), "--x".to_owned()];
        assert_eq!(take_near(&flags), (true, &flags[1..]));
        assert_eq!(take_near(&flags[1..]), (false, &flags[1..]));
    }

    /// The meeting of 2026-10-14: a session long past its first requests,
    /// a busy room. The busy form holds what nothing shows was meant for the
    /// lamp, a name heard in the sound with nobody turned to it included,
    /// and lets out what was called in the text or asked with a look.
    #[test]
    fn in_its_busy_form_a_busy_room_needs_a_sign_on_every_request() {
        let busy = |heard: &str, named: bool, turned: Option<bool>| {
            decide_busy(Room::Busy, false, false, false, heard, named, true, turned)
        };
        assert!(matches!(
            busy("What is 2 + 2?", false, None),
            Verdict::Hold(_)
        ));
        assert!(matches!(busy("", false, Some(false)), Verdict::Hold(_)));
        assert_eq!(
            busy("", true, Some(false)),
            Verdict::Hold(
                "a busy room: its name was heard in the sound, and nobody is turned to the lamp"
            )
        );
        assert!(matches!(busy("", true, None), Verdict::Hold(_)));
        assert_eq!(busy("", true, Some(true)), Verdict::Play(TURNED));
        assert_eq!(busy("", false, Some(true)), Verdict::Play(TURNED));
        assert_eq!(
            busy("Lamp, what is 2 + 2?", false, None),
            Verdict::Play("the text shows it was called")
        );
        // A conversation with the lamp, and its own turns, go on.
        assert!(matches!(
            decide_busy(Room::Busy, true, false, false, "", false, true, None),
            Verdict::Play(_)
        ));
        assert!(matches!(
            decide_busy(Room::Busy, false, true, false, "", false, true, None),
            Verdict::Play(_)
        ));
        // Any other room: as before, whatever the form.
        for room in [Room::Quiet, Room::Unknown] {
            assert!(matches!(
                decide_busy(room, false, false, false, "", false, true, None),
                Verdict::Play(_)
            ));
            assert!(matches!(
                decide_busy(room, false, false, true, "", false, true, None),
                Verdict::Play(_)
            ));
        }
        // And without the busy form, nothing changes past a session's
        // first requests.
        assert!(matches!(
            decide_busy(
                Room::Busy,
                false,
                false,
                false,
                "",
                true,
                false,
                Some(false)
            ),
            Verdict::Play(_)
        ));
        assert_eq!(
            decide_busy(Room::Busy, false, false, true, "", true, false, None),
            Verdict::Play(NAMED)
        );
    }

    #[test]
    fn busy_adds_its_flag_after_the_rules_own() {
        assert_eq!(arguments(Some("busy")), [FLAG, BUSY_FLAG]);
        let flags = [FLAG.to_owned(), BUSY_FLAG.to_owned(), "rest".to_owned()];
        let (on, rest) = take(&flags);
        let (busy, rest) = take_busy(rest);
        assert!(on && busy);
        assert_eq!(rest, ["rest"]);
        let (busy, rest) = take_busy(&flags[2..]);
        assert!(!busy);
        assert_eq!(rest, ["rest"]);
    }

    #[test]
    fn only_on_turns_it_on_and_the_flag_is_taken_from_the_front() {
        assert_eq!(arguments(Some("on")), [FLAG]);
        assert!(arguments(Some("yes")).is_empty());
        assert!(arguments(None).is_empty());
        let flags = [FLAG.to_owned(), "rest".to_owned()];
        assert_eq!(take(&flags), (true, &flags[1..]));
        assert_eq!(take(&flags[1..]), (false, &flags[1..]));
    }

    #[test]
    fn the_name_in_passing_switch_is_ignored_only_and_its_flag_follows_near() {
        assert_eq!(passing_arguments(Some("ignored")), [PASSING_FLAG]);
        assert!(passing_arguments(Some("on")).is_empty());
        assert!(passing_arguments(None).is_empty());
        let flags = [PASSING_FLAG.to_owned(), "rest".to_owned()];
        assert_eq!(take_passing(&flags), (true, &flags[1..]));
        assert_eq!(take_passing(&flags[1..]), (false, &flags[1..]));
    }

    #[test]
    fn the_spoken_to_switch_is_on_or_day_and_night_and_its_flags_follow_the_passing_one() {
        assert_eq!(spoken_to_arguments(Some("on")), [SPOKEN_TO_FLAG]);
        assert_eq!(
            spoken_to_arguments(Some("day-and-night")),
            [SPOKEN_TO_FLAG, BY_DAY_FLAG]
        );
        for value in ["ignored", "by-day", "ON", ""] {
            assert!(spoken_to_arguments(Some(value)).is_empty(), "{value}");
        }
        assert!(spoken_to_arguments(None).is_empty());
        let flags = [SPOKEN_TO_FLAG.to_owned(), "rest".to_owned()];
        assert_eq!(take_spoken_to(&flags), (true, &flags[1..]));
        assert_eq!(take_spoken_to(&flags[1..]), (false, &flags[1..]));
        let both = [PASSING_FLAG.to_owned(), SPOKEN_TO_FLAG.to_owned()];
        let (passing, rest) = take_passing(&both);
        assert_eq!((passing, take_spoken_to(rest)), (true, (true, &[][..])));
        let by_day = [SPOKEN_TO_FLAG.to_owned(), BY_DAY_FLAG.to_owned()];
        let (spoken_to, rest) = take_spoken_to(&by_day);
        assert_eq!((spoken_to, take_by_day(rest)), (true, (true, &[][..])));
        assert_eq!(take_by_day(&by_day), (false, &by_day[..]));
    }

    const GOING_ON: Verdict = Verdict::Play("a conversation with the lamp is going on");

    #[test]
    fn someone_called_by_name_is_told_from_the_lamp_and_from_words_that_open_a_sentence() {
        // #1712: on the second route the words written for the lamp's name
        // are not someone else's, and standing alone they call the lamp.
        for heard in [
            "Hey, Lynn. How are you today?",
            "Hey Lynn, how are you today?",
            "Lynn, what time is it?",
            "Thank you, Lynn.",
            "Thank you. Lynn.",
            "Palin, set a timer for five minutes.",
            "Len, what's the weather?",
            "Lin, what time is it?",
            "Louvre, what did I just ask you?",
            "Hey, Louvre. What time is it in London right now?",
            "Lampy, what did I just ask you?",
        ] {
            assert!(called_by_name_on(heard, true), "{heard}");
        }
        for heard in [
            "Line up the meetings for me.",
            "We should land the plan soon.",
            "We went to the Louvre in May.",
        ] {
            assert!(!called_by_name_on(heard, true), "{heard}");
        }
        // #1973, the first builder at 22:38: on Live they are people's
        // names, as before.
        for heard in [
            "Lin, pass me that.",
            "Lynn, what time is it?",
            "Thank you, Lin.",
        ] {
            assert!(!called_by_name(heard), "{heard}");
        }
    }

    #[test]
    fn addressing_a_family_member_is_not_a_call() {
        let words = |line: &'static str| -> Vec<&'static str> {
            line.split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect()
        };
        for line in [
            "Mom, can I have a snack?",
            "Mom, can you leave the lamp on tonight?",
            "Hey, mom. You dropped your keys.",
            "Hi Mom, I will be home at six.",
        ] {
            assert!(!called_by_stand_in(&words(line)), "{line}");
        }
        for line in [
            "Man, tell me a joke.",
            "Hey, Lam. Set your light back to normal.",
            "Helen, what is the weather like?",
            "Plan, set a timer for ten minutes.",
        ] {
            assert!(called_by_stand_in(&words(line)), "{line}: still a stand-in");
        }
        assert!(called("Hey, Lamp. Good morning."), "the name itself");
        assert!(!called_by_stand_in(&words("Where is my mom?")), "not first");
    }

    /// #829: with the switch the name counts when it is said to the lamp,
    /// as every call the service wrote on 2026-10-13 said it, and not when
    /// the lamp is spoken of; without it every one of these is a call.
    #[test]
    fn the_name_said_to_the_lamp_is_a_call_and_the_lamp_spoken_of_is_not_with_the_switch() {
        for shows in [
            "Lamp, what is two plus two?",
            "Hey Lamp, tell me a joke.",
            "What time is it, Lamp?",
            "Hey, Lamb, how many days are there in a week?",
            "Milan, what is the capital of Italy?",
            "Man, tell me a joke.",
            "Ok Lam, stop.",
            "Hey Lan",
            "Helen, what color is the sky on a clear day?",
            "Weiland, tell me a joke.",
            "Can you, lamp, turn the light down?",
            "Hey Lamp, write a short story about a lamp who learns to sing.",
            // At the end, set off by a comma: the reviewer's on #864.
            "Can you explain that, Lamp?",
            "What is this, Lamp?",
            "Thanks, Lamp.",
            "Okay. Lamp, what time is it?",
        ] {
            assert!(called_by_name(shows), "{shows}");
            assert!(called(shows), "{shows}");
        }
        for spoken_of in [
            "I left the lamp on in the kitchen.",
            "I left the lamb on in the kitchen.",
            "Did you see the lamp turn its head this morning?",
            "Yes, the lamp looked at me when I came in.",
            "My lamp is broken again.",
            "Ask the lamp what time it is.",
            "That lamp's light is too bright.",
            // A lamp spoken of with words before it: the reviewer's on #864.
            "I bought a new lamp yesterday.",
            "The old lamp stopped working.",
            "Did you see her desk lamp?",
            "The lamp, the chair and the table are new.",
        ] {
            assert!(!called_by_name(spoken_of), "{spoken_of}");
            assert!(called(spoken_of), "{spoken_of}");
        }
        for silent in [
            "How was your weekend?",
            "The lamps in the storage room are new.",
            "",
        ] {
            assert!(!called_by_name(silent), "{silent}");
        }
    }

    #[test]
    fn the_real_name_call_keeps_positions_without_recognizer_stand_ins() {
        // Recognition-supported callers retain their existing substitutes.
        assert!(called_by_name_on("Plan.", true));
        assert!(called_by_name_on("Plan.", false));
    }

    /// What the service really wrote for called requests in the lamp's
    /// records of 2026-10-13, and what it wrote for other people's talk.
    #[test]
    fn the_text_can_show_a_call_by_the_name_or_by_what_the_service_writes_in_its_place() {
        for shows in [
            "Lamp, what is two plus two?",
            "Hey Lamp, tell me a joke.",
            "What time is it, Lamp?",
            "Hey, Lamb, how many days are there in a week?",
            "Milan, what is the capital of Italy?",
            "Milan, how are you feeling right now?",
            "Man, tell me a joke.",
            "Ok Lam, stop.",
            "Hey Lan",
            "plan",
            "Helen, what color is the sky on a clear day?",
            "Amen.",
            "Weiland, tell me a joke.",
        ] {
            assert!(called(shows), "{shows}");
        }
        for silent in [
            // Called, and written with nothing left of the name: the text
            // cannot show it, which is why it is never read as "not called".
            "What color is the sky on a clear day?",
            "What is your favorite color?",
            // Other people's talk.
            "How was your weekend?",
            "Do you know where the new monitors went?",
            "The lamps in the storage room are new.",
            "We planned it with the man from Milan.",
            "Did you ask Helen about the report?",
            "Bây giờ mình có một vấn đề hơi khó.",
            "",
        ] {
            assert!(!called(silent), "{silent}");
        }
    }

    /// Each line of the rule. Only one case holds an answer back.
    #[test]
    fn only_a_new_sessions_first_requests_in_a_busy_room_are_held_and_every_doubt_plays() {
        let weekend = "How was your weekend?";
        assert_eq!(
            decide(Room::Busy, false, false, true, weekend, false),
            Verdict::Hold("a new session in a busy room, and nothing shows it was called")
        );
        // No text at all is held too: the text can only ever speak for
        // playing, and its absence says nothing.
        assert!(matches!(
            decide(Room::Busy, false, false, true, "", false),
            Verdict::Hold(_)
        ));
        // The same request on a session that has heard enough: played.
        assert!(matches!(
            decide(Room::Busy, false, false, false, weekend, false),
            Verdict::Play("the session has heard enough to be trusted")
        ));
        assert!(matches!(
            decide(
                Room::Busy,
                false,
                false,
                true,
                "Milan, how was your weekend?",
                false,
            ),
            Verdict::Play("the text shows it was called")
        ));
        assert!(matches!(
            decide(Room::Busy, true, false, true, weekend, false),
            Verdict::Play("a conversation with the lamp is going on")
        ));
        assert!(matches!(
            decide(Room::Busy, false, true, true, weekend, false),
            Verdict::Play("the lamp began this turn itself")
        ));
        for room in [Room::Quiet, Room::Unknown] {
            assert!(matches!(
                decide(room, false, false, true, weekend, false),
                Verdict::Play("the room is not known to be busy")
            ));
        }
        // The name heard in the sound plays what would have been held,
        // whatever the text says or does not say.
        for text in [weekend, ""] {
            assert_eq!(
                decide(Room::Busy, false, false, true, text, true),
                Verdict::Play("its name was heard in the room's sound")
            );
        }
    }

    /// #2002's P1: the piece a pause after the name leaves, heard as the
    /// name alone, and nothing more.
    #[test]
    fn the_name_alone_is_told_from_a_line_with_it() {
        for alone in [
            "Lamp.",
            "lamp",
            "Hey Lamp,",
            "Hey, Lynn.",
            "Louvre.",
            "Okay. Lamp?",
            "Lamb.",
        ] {
            assert!(only_the_name(alone), "{alone}");
        }
        for not in [
            "",
            "Hey.",
            "Lamp, what time is it?",
            "Thank you, Lamp.",
            "Line up the meetings.",
            "The lamp.",
        ] {
            assert!(!only_the_name(not), "{not}");
        }
    }
}
