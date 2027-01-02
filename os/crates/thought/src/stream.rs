//! The stream: one conversation with the model, kept open all day, one step at a time.
//!
//! The conversation starts with a fixed opening (the character, requests, yesterday's page
//! and the skills), then the day so far, then what has happened since, one entry for each thing
//! that happened ([`Entry`]), and last the new moment: the picture, the events and the lines heard
//! since the last step, and the frames. The model answers with a record ([`crate::record`]).
//!
//! **An entry is an event, not a tick** (the product owner, 24 Dec, #12831 c8029674363). A step runs
//! about every second whether anything changed or not. Kept each on its own, the history was forty
//! copies of one moment, and the model copied them: on a lamp 488 of 624 steps heard, noticed and
//! thought word for word what the step before had, and after "I need to focus" it asked the same
//! question for 48 s. So an entry holds its input, what had happened by then with what came of it,
//! and its output, the record. A step to which nothing new had come, and which does what the one
//! before did, is no entry of its own: the one before stands for it, its newest record in place, an
//! act as a rest. What the lamp did comes back once, with its result, in the entry after it.
//!
//! When to step: nonstop, the next step as soon as the last ends while awake, each carrying all
//! that is new (the product owner's "streaming means nonstop", 23 Dec, #12464); a failed step
//! waits [`failed_wait`]. A step is a change when one of eleven events of the world started it
//! (`world/events`, the kinds that [`pai_msgs::WorldEventKind::starts_a_step`]: someone arrives,
//! leaves or looks, a face comes into view, a touch, its name, a laugh, a hand raised to it, a
//! line said by someone turned to the lamp), else the clock's. Any other line heard is part of the moment, like a
//! frame, and never starts a step. With nobody at a lamp nearly all that happens is gathered for the
//! next ([`Stream::gathers`]). None begins while offline or with no world ([`awake`]), and nothing
//! is forgotten by that: the first one after is told for how long it was so. A step
//! in flight is
//! never cut by a new moment: what comes meanwhile waits for the next step, which carries all of
//! it, and an event that came meanwhile starts that step as soon as this one ends. Only a
//! forget lets a running step go, and [`STEP_WITHIN`] lets a stuck one go (the PM's
//! design change, 23 Dec 06:50, #12464 c7972389981: in an office a line came every 1 to 3 s, and
//! every step was cut before it ended). **And words said to the lamp:** a step that has none of them is let go for theirs
//! ([`Stream::theirs_first`]), and one that has some ends, whatever comes.
//!
//! When the history grows past [`LONG_CHARS`], a second call writes the day so far from the older
//! exchanges, and it is swapped in for them at a quiet moment: no step running, no change waiting.
use crate::another::{Grey, Pictures};
use crate::record::{self, Refused};
use crate::round::Round;
use crate::waits::{Came as CameOf, On, Waits as WaitsFor};
use pai_ipc::day_record::{About, DayRecord};
use pai_mind::model::{Ask, Model, Piece};
pub use pai_mind::now::{Chosen, Now, Posture, Waiting, for_how_long};
pub use pai_msgs::StepCause as Cause;
use pai_msgs::memory_record::Withheld;
use pai_msgs::world_differs::ToldWorld;
use pai_msgs::{ActionKind, ThoughtStep};
pub(crate) use pai_world_text::facts::quoted;
use pai_world_text::facts::{
    Fact, Say, World, as_they_sit, of_the_desk, requested_when, stop_of, write,
};
pub use pai_world_text::facts::{Owed, OwedFrom, SAID_CHARS, Talk, picture};
use pai_world_text::text::{OURS as OWN, OWN_LIST, Source, Text, WORLD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// The most one step may take to its first word: past it, the stuck step is let go and the next starts. Whoever writes isn't stuck, and may finish: a
/// connection that stands still in the middle is ended by the model's own `NEXT_WITHIN`, and an answer without an end by [`WRITES_MOST`]. While it held for the
/// last word, 39 of 434 thoughts in an hour were let go as they wrote, and with the wait of a failed one behind each the lamp was without a thought
/// for a third of it (Reviewer 1 on #13196, 30 December).
pub const STEP_WITHIN: Duration = Duration::from_secs(10);
/// The most tokens of an answer that has no clock once it is being written ([`Call::start`]): it ends one that has no end, and nothing else. A whole record has some
/// 500 letters and the longest of a day 1,400 (Reviewer 1); what it sees, a moment kept and the page of the day are a few sentences.
pub const WRITES_MOST: u32 = 1_000;
/// The most the day-so-far summary may take: it writes more than a step, and no step waits on it.
pub const SUMMARY_WITHIN: Duration = Duration::from_secs(30);

/// The history's size, in characters, past which the older exchanges are summarised.
pub const LONG_CHARS: usize = 24_000;
/// The newest exchanges kept as they are when the older ones are summarised.
pub const KEEP_EXCHANGES: usize = 4;
/// The most lines, events or frames one moment carries; older ones are counted, not told.
pub const MOST_PER_MOMENT: usize = 12;
/// The most of each (events, lines, frames) kept between whole steps: while every step fails
/// (the relay at its limit all night), older ones are let go and counted, never kept without end.
pub const MOST_KEPT: usize = 4 * MOST_PER_MOMENT;
/// The most of each that waits for a thought to be told of it: one begins at [`MOST_KEPT`] at the latest ([`Stream::has_gathered_enough`]), and as many again may come while that is on its way, or its model doesn't answer.
pub(crate) const KEPT_UNTOLD: usize = 2 * MOST_KEPT;
/// Between the id of a talk that found no room and how often its voice has been asked for it again.
const AGAIN: &str = "-again-";
/// How old a picture may be and still be shown: a moment shows the model only what is there now
/// (the PM's 23:49 on #12464, point 5). Past it the camera has stopped, and the stream sees
/// nothing. With the newest one current, those up to this long before it are shown with it.
pub const PICTURE_KEEPS: Duration = pai_msgs::camera_glimpse::KEPT;
/// With someone there and no words heard or said for this long, the moment says so.
pub const QUIET_TOLD_AFTER: Duration = Duration::from_secs(10);

/// How many pictures a moment shows when something moves or someone speaks, a third of a second
/// apart, unless `--pictures` says another number; with nothing changing it shows the newest
/// alone. Ten by the daytime test (the PM's 11:18 on #12464, 24 Dec): the movement was named right
/// in 18 of 40 calls, against 11 with five, for 0.11 s more, and in 19 with fifteen.
pub const PICTURES_SHOWN: usize = 10;
/// The most `--pictures` may ask.
pub const PICTURES_MOST: usize = 10;
/// How much of a picture has to change for something to be moving, in percent of its area: a
/// waving hand across a desk is a few. A first number, not measured on a lamp yet.
pub const MOVING_PCT: u8 = 2;

/// The most bytes of one picture: a larger one is never shown (`camera/glimpse`'s own most).
pub const FRAME_MOST_BYTES: usize = pai_msgs::camera_glimpse::MOST_BYTES;
/// After the route refuses a step that carried a picture, how long the stream asks without
/// pictures before it tries them again (the PM's 15:35 on #12464: that step goes on without it).
pub const PICTURES_PAUSE: Duration = Duration::from_secs(600);

/// The opening used when no opening file is given: the robot's own files
/// (`os/deploy/robots/lamp/thought/`), in their order: who it is, its days in steps, its
/// manners, then the record it answers with, a blank line between them but for the first two,
/// which are one part. Who it is, `character.md`, is `pai-mind`'s too, so the lamp's thoughts and
/// its words come from one character. The day's parts (the person, yesterday's page and
/// the skills) go between the manners and the record once their pieces give them.
pub const DEFAULT_OPENING: &str = concat!(
    include_str!("../../../deploy/robots/lamp/thought/character.md"),
    include_str!("../../../deploy/robots/lamp/thought/steps.md"),
    "\n",
    include_str!("../../../deploy/robots/lamp/thought/manners.md"),
    "\n",
    include_str!("../../../deploy/robots/lamp/thought/record.md"),
);

/// How the page of what was is written (`deploy/robots/lamp/thought/page.md`).
const SUMMARY_SYSTEM: &str = include_str!("../../../deploy/robots/lamp/thought/page.md");

/// The cause's name, as `thought/step` writes it.
pub fn cause_name(cause: Cause) -> &'static str {
    match cause {
        Cause::Change => "change",
        Cause::Clock => "clock",
    }
}

/// A failed step's wait before the next, doubling while failures run, so a relay that refuses
/// or is down isn't asked once a second. It ends as the talk's model answers, or a look is
/// ([`Fresh::model_answered`], [`Fresh::look_answered`]).
pub const FAILED_WAIT: Duration = Duration::from_secs(5);
/// The longest wait after failures in a row.
pub const FAILED_WAIT_MOST: Duration = Duration::from_secs(60);

/// The wait after `failures` failed steps in a row (1 or more).
pub fn failed_wait(failures: u32) -> Duration {
    FAILED_WAIT
        .saturating_mul(1 << failures.saturating_sub(1).min(4))
        .min(FAILED_WAIT_MOST)
}

/// What the thinking is told while its voice keeps the rest of a cut answer ([`View::keeps`]).
const KEEPS_THE_REST: &str = "Your voice keeps the rest of what it was telling, and goes on with it \
if they want it.\n";

/// A time in which nobody is with the lamp ([`View::with_it`]): since when, how often its body has moved in it, by whoever's wish,
/// and when last. Told, or it doesn't know how restless it has been: on 28 December it moved some 1,900 times among people who were
/// busy with each other. A glance ends that time, and the count with it. A move is one that its joints tell of ([`crate::turning::ArmMoves`]), whoever made it. Until
/// 30 December it was an act that had ended, or its base come to rest elsewhere: a head that nodded for somebody's face and a lamp that got up were none,
/// and of 743 pages that said it hadn't moved 83 were wrong, on a morning on which it took itself for stuck (#13196).
#[derive(Clone, Copy, Debug, PartialEq)]
struct OwnTime {
    since_us: u64,
    /// It was so already as the program started: nobody knows for how long.
    from_start: bool,
    moved: u32,
    last_us: Option<u64>,
    /// Since when the act goes on in which it last moved. Most gestures hold still for a moment in their middle: what moves behind that in the same act
    /// is the same move, or `fear` were five (Quiet, 30 Dec, #13196).
    in_act_us: Option<u64>,
}

impl OwnTime {
    fn told(&self, somebody_here: bool, turn_seen: bool, now_us: u64) -> String {
        let who = match (somebody_here, turn_seen) {
            (true, true) => {
                "the people here are busy without you, none of them looking at you or talking with you"
            }
            // No direction that no eye saw (contract 0.486).
            (true, false) => {
                "nobody here is talking with you, and you can't see whether anybody is turned to you"
            }
            (false, _) => "you are on your own",
        };
        let least = if self.from_start { "at least " } else { "" };
        let long = for_how_long(now_us.saturating_sub(self.since_us));
        let moved = match self.last_us {
            Some(last) => {
                let times = match self.moved {
                    1 => "once".to_owned(),
                    n => format!("{n} times"),
                };
                let ago = ago(now_us.saturating_sub(last));
                format!("you have moved {times}, last {ago}")
            }
            None => "you haven't moved".to_owned(),
        };
        format!(
            "You have the time to yourself: {who}, for {least}{long} now. In that time {moved}.\n"
        )
    }
}

/// Told after what its voice will tell them: only that is the voice's. Without it a pan on fire beside a
/// look-up was spoken of in 1 of 8, with it in 8 of 8 (core-loop-m2, 26 Dec).
const THE_REST: &str = "Anything else you see or think of is yours to say, now as ever.\n";

/// A skill awaiting an answer is still open, but is not doing work.
fn skill_wait(work: &pai_msgs::TaskWork) -> Option<&'static str> {
    stop_of(work).or_else(|| {
        (work.waits_for == Some(pai_msgs::WaitsFor::Person))
            .then_some("waiting for the person's answer")
    })
}

/// What its voice keeps for people, and says at its time ([`pai_mind::timers`]), at `wall_ms`:
/// `private` is a private room, where everybody may hear everything. One that is due is among those to come no
/// more, and its voice is at it until they have heard it (`signals.due`).
pub fn timers_told(world: &Value, private: bool, wall_ms: u64) -> String {
    timers_told_since(world, private, wall_ms, pai_mind::clock::now_us(), 0)
}

/// As above, also respecting a forget heard directly before World catches up.
pub fn timers_told_since(
    world: &Value,
    private: bool,
    wall_ms: u64,
    now_us: u64,
    forgot_us: u64,
) -> String {
    use pai_mind::timers::{To, announced, of, voices};
    let to = match private {
        true => To::Room,
        false => To::One(None),
    };
    let mut told = of(world).map_or_else(String::new, |ahead| voices(&ahead, to, wall_ms));
    // A pending delivery is the voice's work. The stream still has
    // signals.due for turn-taking. Acknowledgement makes it a deed.
    let deeds = announced(world, to, wall_ms, now_us, forgot_us);
    if !deeds.is_empty() {
        told.push_str("What you have done lately, newest last:\n");
        for (since, what) in deeds {
            told.push_str(&format!("- {}, {what}.\n", pai_mind::ago(since)));
        }
    }
    told
}

/// The lamp as the newest `world/state`, the sleep rule and `robot/online` have it.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub choices: crate::handover::Choices,
    /// Awake ([`awake`]): only then does the stream step or keep what arrives.
    pub awake: bool,
    /// Its eyes and ears are shut, by the slide or the mute.
    pub closed: bool,
    /// Somebody sent it to sleep, and it sleeps ([`Stream::rests`]).
    pub sent_to_sleep: bool,
    /// The wall clock, which `pai-skills` says by when a skill was last done.
    pub wall_ms: Option<u64>,
    pub people: u8,
    /// Somebody in view is turned to the lamp.
    pub faced: bool,
    /// The world says that nobody is here: told a while after the last sign of them, so one whose back is
    /// turned, with no face to see, hasn't left.
    pub nobody_here: bool,
    pub conversation_open: bool,
    /// The picture of now, as text (the world view, compact), its times left out: they are told
    /// in words ([`Now`]).
    pub picture: String,
    /// How long things have been as they are, from the same `world/state`.
    pub now: Now,
    /// The newest forget this program had let go for when it took this view, or when it began to hear
    /// of them ([`pai_msgs::memory_record::Row::forgot_us`]).
    pub knows_us: u64,
    /// The work there is, from `tasks/progress`; none while nobody says. Of it only a skill's name
    /// is told, and its own words of what it asked for itself: a person's stay on the lamp.
    pub works: Option<pai_msgs::TasksProgress>,
    /// What has the voice or waits for it, by the ids of the asks, and when `act/now` said so. None
    /// while it isn't heard.
    pub voice: Option<(u64, Vec<String>)>,
    /// The same of the head.
    pub head: Option<(u64, Vec<String>)>,
    /// Since when the camera's aim stands by the body's word, or that it turns (`signals.now.head`). None while no body is heard, or it
    /// doesn't say how fast it turns.
    pub stands: Option<Option<u64>>,
    /// The talk its voice is in now (`world/state`'s `signals.talk`, contract 0.162).
    pub talk: Option<Talk>,
    /// Somebody here is in need, since when (`signals.in_need_us`, contract 0.339).
    pub in_need_us: Option<u64>,
    /// What its voice looks up for somebody and has yet to tell them (`signals.looking`, contract 0.315).
    pub owes: Vec<Owed>,
    /// What its voice waits for from somebody, as in a game (`signals.waits_for`, contract 0.388).
    pub waits_for: Option<pai_msgs::TalkWait>,
    /// The answers its voice keeps the rest of, by the decisions they were said for (`signals.keeps`).
    pub keeps: Vec<String>,
    /// The timers and reminders its voice keeps, in words ([`timers_told`]).
    pub timers: String,
    /// When a scheduled call finished and the local time it was for. Gone as soon
    /// as World has a sign of someone since then.
    pub rang: Option<(u64, String)>,
    /// The lamp's local time ([`time_told`]), "09:32 on Tuesday 22 December 2026"; empty when the clock isn't set.
    pub time: String,
    /// The same as numbers: the local minute and the weekday (0 is Monday).
    pub clock: Option<(u16, usize)>,
    /// The routines on the person's page due now (`day::due`), told after the time.
    pub due: Vec<String>,
    /// What was asked of the lamp, and holds ([`crate::day::holds`]).
    pub asked: Vec<String>,
    /// What it is to do once, when something happens ([`crate::once`]).
    pub once: Vec<crate::once::Once>,
    /// Memory forgot, and hasn't given the day's pages again: what they asked of the lamp isn't known, which
    /// is not that they asked for nothing. What comes is taken, and nothing begins until it is known.
    pub pages_out: bool,
    /// Who is in view, and what is remembered of them ([`crate::who`]).
    pub who: Vec<String>,
    /// The accounts that are linked, by name ([`crate::linked`]); none while that isn't known.
    pub linked: Option<Vec<String>>,
    /// The moments it chose to keep, and what came of each ([`crate::moment::Moments::told`]).
    pub kept: Vec<String>,
    /// When the oldest of those was chosen: none with none kept.
    pub kept_since_us: Option<u64>,
    /// The `world/state` all this is from, whole, for the day's record (`day_rows`), and who
    /// is there, for a skill's moment ([`Stream::changed`]).
    pub world: Value,
}

impl View {
    /// Whether it has anybody in view, by their face or by their body alone.
    pub(crate) fn sees_somebody(&self) -> bool {
        self.people > 0 || !self.world["signals"]["body"].is_null()
    }

    /// Whether the eyes can tell of everybody here which way they are turned: not with the slide shut, nor of a face they can't read,
    /// nor of somebody who is out of the picture.
    fn turn_seen(&self) -> bool {
        let people = self.world["people"].as_array();
        !self.closed
            && people.is_some_and(|people| {
                !people.is_empty()
                    && !(people.iter()).any(|one| one["facing"] == false && one["turned"].is_null())
            })
    }

    /// Whether anybody is with the lamp, and not only in the room: turned to it, in a talk with it (its name just said is one), waiting
    /// for what its voice owes them, with a hand on it, or in need. People who are busy with each other or with their work are here and
    /// not with it (the PM for the product owner, 28 Dec).
    pub fn with_it(&self) -> bool {
        self.faced || self.waits_for_it()
    }

    /// Who is turned to it and who talks with it, each by itself and with its time. Both stood in one sentence, and at a desk where nobody said
    /// a word to it eight of its thirteen acts in ten minutes were a listener's: a face that looks past it at a screen got the words of
    /// somebody who speaks to it (the PM on #13470, 2 January). `first_us`: since when it would know of words.
    pub(crate) fn with_it_told(&self, first_us: u64, now_us: u64) -> String {
        let long = |at_us: u64| for_how_long(now_us.saturating_sub(at_us));
        let mut told = String::new();
        // Behind a remark of its own a talk is open too, and nobody talks with it.
        if self.talk.is_some() || self.world["heard"]["talks_us"].is_u64() {
            told.push_str("Somebody is talking with you now. ");
        }
        let people = self.world["people"].as_array().into_iter().flatten();
        let mut toward: Vec<u64> = (people.filter(|one| one["facing"] == true))
            .filter_map(|one| one["toward_us"].as_u64())
            .collect();
        toward.sort_unstable();
        match toward[..] {
            [] if self.faced => told.push_str("Somebody's face is turned your way. "),
            [] => {}
            [since] => told.push_str(&format!(
                "Somebody's face is turned your way, for {} now. ",
                long(since)
            )),
            [since, .., newest] => told.push_str(&format!(
                "{} faces are turned your way, one for {} now, the newest for {}. ",
                toward.len(),
                long(since),
                long(newest)
            )),
        }
        let said_us = (self.world["heard"]["said_to_it_ms_ago"].as_u64())
            .zip(self.world["at_ms"].as_u64())
            .map(|(ago_ms, at_ms)| at_ms.saturating_sub(ago_ms) * 1_000);
        told.push_str(&match said_us {
            Some(at_us) => format!("Somebody last said something to you {} ago.\n", long(at_us)),
            None => format!(
                "Nobody has said anything to you for at least {}.\n",
                long(first_us)
            ),
        });
        told
    }

    /// Whether anybody waits for what it does next: a talk with it, an answer that it owes, a hand on it, or somebody in need. A face that
    /// is turned to it isn't that by itself: whoever works at its desk has theirs its way all day (29 Dec, #13122).
    pub fn waits_for_it(&self) -> bool {
        self.conversation_open || self.talk.is_some() || self.needs_it_now()
    }

    /// Whether its head could go to a thing: not while somebody talks with it, as it is with them, nor while it lies folded. Only the head goes by where a thing is, so nobody asks for that meanwhile
    /// (Mirror PM on #13331, 31 December); once it is free the thing is looked for ([`Stream::keeps_in_sight`]).
    fn has_its_head(&self) -> bool {
        let lies = (self.now.posture.as_ref()).is_some_and(|posture| posture.stand == "folded");
        !lies && !self.conversation_open && self.talk.is_none() && !its_voice_speaks(&self.now)
    }

    /// The same but for an open talk by itself: there a line begins a thought as it comes, and the clock's has nobody behind it.
    fn needs_it_now(&self) -> bool {
        !self.owes.is_empty()
            || self.now.hand.is_some()
            || self.world["signals"]["head"]["hand"] == true
            || self.in_need_us.is_some()
    }

    /// A time of day, never a person's reminder text. The words actually said are
    /// already in the conversation, even after the schedule has dropped the item.
    pub fn scheduled_call(&mut self, zone: &pai_local_time::LocalTime) {
        let signal = self.world["signals"]["rang"].clone();
        self.rang = serde_json::from_value::<pai_msgs::Rang>(signal)
            .ok()
            .map(|rang| {
                let due = u64::try_from(rang.due_unix_ms).unwrap_or_default();
                (rang.at_us, time_told(due, zone))
            });
    }

    /// All that its voice will tell somebody: what it looks up itself, and what its agent is at.
    fn all_it_owes(&self) -> Vec<Owed> {
        let agent = Owed::of_the_agent(self.works.as_ref(), &self.world);
        self.owes.iter().cloned().chain(agent).collect()
    }

    /// As the one writer of the text takes it (`pai-world-text`).
    pub(crate) fn as_world<'a>(&'a self, now_us: u64, owes: &'a [Owed]) -> World<'a> {
        World {
            state: &self.world,
            now: &self.now,
            now_us,
            open: !self.closed,
            time: &self.time,
            due: &self.due,
            picture: &self.picture,
            who: &self.who,
            asked: &self.asked,
            accounts: self.linked.as_deref(),
            talk: self.talk.as_ref(),
            in_need_us: self.in_need_us,
            owes,
            waits_for: self.waits_for.as_ref(),
            timers: &self.timers,
        }
    }

    /// The newest forget that all of this view knows of. The world lets go of what was forgotten a
    /// moment after memory does, and says when it has.
    pub(crate) fn forgot_us(&self) -> u64 {
        let world_knows =
            (!self.world.is_null()).then(|| self.world["happened"]["forgot_us"].as_u64());
        let talk_knows = self.talk.as_ref().and_then(|talk| talk.forgot_us);
        (self.knows_us)
            .min(world_knows.map_or(u64::MAX, Option::unwrap_or_default))
            .min(talk_knows.unwrap_or(u64::MAX))
    }
}

/// The first moment the lamp's clock can be trusted: 2025-01-01 UTC. Before it, the clock was
/// never set (a lamp up before the network), and a time told would be wrong.
const CLOCK_SET_MS: u64 = 1_735_689_600_000;

/// The lamp's local time at `unix_ms` in `zone`, as each moment and each entry of the history tells
/// it: "09:32 on Tuesday 22 December 2026". With the weekday alone no search of its own said which day
/// it is, two of seven asked for 2024, and a page of more than a week had two Mondays (27 Dec, #12992).
/// Empty before the clock was set ([`CLOCK_SET_MS`]). The stream is never told the time
/// otherwise, and a routine "around 9:30 on weekdays" needs both.
pub fn time_told(unix_ms: u64, zone: &pai_local_time::LocalTime) -> String {
    match clock(unix_ms, zone) {
        Some(_) => pai_mind::time::dated(zone, unix_ms),
        None => String::new(),
    }
}

/// How many faces are in view.
fn in_view(view: &View) -> usize {
    view.world["people"].as_array().map_or(0, Vec::len)
}

/// How long ago `skill` was last done; none for one that wasn't.
fn did_us(skill: &crate::fits::Skill, view: &View) -> Option<u64> {
    let (at_ms, now_ms) = skill.did_ms.zip(view.wall_ms)?;
    now_ms.checked_sub(at_ms)?.checked_mul(1_000)
}

/// The local minute, weekday (0 is Monday) and calendar day since 1970-01-01 at `unix_ms`; none before the clock
/// was set ([`CLOCK_SET_MS`]).
pub fn clock(unix_ms: u64, zone: &pai_local_time::LocalTime) -> Option<(u16, usize, i64)> {
    if unix_ms < CLOCK_SET_MS {
        return None;
    }
    // 1970-01-01 was a Thursday.
    let day = zone.day(unix_ms);
    let weekday = (day + 3).rem_euclid(7) as usize;
    Some((zone.minute_of_day(unix_ms), weekday, day))
}

/// Whether the lamp is awake for the stream, from the newest fresh `world/state` (`world`), the
/// `robot/online` word (`online`). With no fresh world, or offline, it doesn't step.
pub fn awake(world: Option<&Value>, online: Option<bool>) -> bool {
    world.is_some() && online != Some(false)
}

/// The view from the newest fresh `world/state` and `robot/online`.
pub fn view(world: Option<&Value>, online: Option<bool>) -> View {
    let Some(state) = world else {
        return View::default();
    };
    View {
        closed: false,
        sent_to_sleep: false,
        wall_ms: None,
        awake: awake(world, online),
        people: state["people_in_view"].as_u64().unwrap_or(0).min(255) as u8,
        faced: state["facing_lamp"]
            .as_u64()
            .is_some_and(|facing| facing > 0),
        // Somebody across the room is nobody who has come to the lamp (contract 0.539), and hasn't left either: a hello kept for
        // them went with "they went without turning to you" while they stood in view.
        nobody_here: state["here"]["someone"] == false
            && state["people_in_view"].as_u64().unwrap_or(0) == 0,
        conversation_open: state["conversation_open"].as_bool().unwrap_or(false),
        picture: picture(state),
        now: Now::of(state),
        knows_us: 0,
        works: None,
        voice: None,
        head: None,
        stands: None,
        talk: Talk::of(state),
        in_need_us: state["signals"]["in_need_us"].as_u64(),
        owes: Owed::of(state),
        waits_for: Option::deserialize(&state["signals"]["waits_for"]).unwrap_or_default(),
        keeps: Vec::deserialize(&state["signals"]["keeps"]).unwrap_or_default(),
        timers: String::new(),
        rang: None,
        time: String::new(),
        clock: None,
        due: Vec::new(),
        asked: Vec::new(),
        once: Vec::new(),
        pages_out: false,
        choices: Default::default(),
        who: Vec::new(),
        linked: None,
        kept: Vec::new(),
        kept_since_us: None,
        world: state.clone(),
    }
}

/// What became of a line said to the lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    /// The voice said or did something to it.
    Answered,
    Nothing,
    /// It was a stop or a "wait".
    Stop,
}

/// What arrived since the last poll.
#[derive(Clone, Debug, Default)]
pub struct Fresh {
    /// The world's changes: each starts a step at once, or the next one as soon as the running
    /// one ends.
    pub events: Vec<String>,
    /// When each move of its body's began, whoever had asked for it, and when it was last seen to go on ([`Self::body_says`]).
    pub moved: Vec<u64>,
    pub moves_us: Option<u64>,
    /// Events told in the next moment that are never a change (all but the eleven kinds that
    /// [`pai_msgs::WorldEventKind::starts_a_step`]): the lamp's own (how its act went), so a
    /// step's own nod doesn't start the next step, and the many a busy room's talk brings.
    pub own: Vec<String>,
    /// Something happened, or somebody said something, that starts no step while somebody is with it, and does while it is
    /// alone ([`pai_msgs::WorldEventKind::starts_a_step_alone`]); and the event's ref, or the line's id.
    pub stirred: bool,
    /// An event came that begins a thought by itself ([`crate::weigh::always`]), with somebody there too.
    pub begins: bool,
    /// A hand was on it, as last told then: a thought begins once it is off again.
    pub touched: Option<u64>,
    /// What came that a thought may have waited for ([`crate::waits`]).
    pub came: Vec<On>,
    /// Its second look found, twice, that somebody came or left of whom no sense knows ([`Self::saw`]), or that somebody smiles: that begins one, also with nobody there by any
    /// sense, as nobody else would tell it. How somebody sits now is only told with the next.
    pub finds: bool,
    /// The same of somebody of whom the eyes know too: whoever comes to the lamp has an event of their own that begins one, and who passes, passes. With nobody there it begins one as well.
    pub passes: bool,
    /// Its second look found a thing that is new, gone or otherwise: that begins one while somebody is there, and is gathered with nobody ([`Stream::gathers`]).
    pub things: bool,
    /// One of them wasn't here before, by the look's own word ([`crate::describe::New::first`]).
    pub firsts: bool,
    /// The room's memory saw something as well where a look had found a thing gone or moved ([`crate::beside::Beside::saw_it_too`]).
    pub saw_it_too: bool,
    /// Its look has found something and has somebody at the desk, sure or not, or has seen somebody come or go while some sense knows of somebody about: with nobody there by the senses that begins one at once, told as unsure.
    pub perhaps: bool,
    /// Which events begin one ([`Self::begins`]), for the record alone: the kind of each, or that one was lost on the way.
    pub begun_by: Vec<String>,
    pub stirred_id: Option<String>,
    /// Those of `events` and `own` that are of a face alone, that it came, went or turned: as told, and the face's track.
    pub of_faces: Vec<(String, String)>,
    /// A talk with the lamp is over.
    pub talk_over: bool,
    /// The asks of others than a step, each with what they were for: a line's id where its voice did it.
    pub of_line: Vec<(String, String)>,
    /// The slide over its eyes was opened.
    pub slide_opens: bool,
    /// Looks that have nothing to be held against ([`Self::meets`]): when the picture was taken, and how the lamp stood; and what they saw.
    pub meets: Vec<(u64, Option<pai_msgs::head_settle::Pose>)>,
    pub met: Vec<(u64, Option<pai_msgs::head_settle::Pose>, String)>,
    /// Somebody has arrived: that they turn to it is news again.
    pub arrived: bool,
    /// The asks whose act was cut as another ask took its place: nothing came to nothing there.
    pub outdone: Vec<String>,
    /// Those of `events` and `own` that a line heard says itself (`WorldEventKind::is_of_a_line`):
    /// told as new, and not again among what has happened.
    pub once: Vec<String>,
    /// Each heard line as told, and beside it, in the same order, its `hearing/line` id: told in
    /// the next step, never a change.
    pub lines: Vec<String>,
    pub line_ids: Vec<String>,
    /// One of the lines is of self-harm (`hearing/line`'s `care`).
    pub care: bool,
    /// What `pai-call` said of a line since the last look (`call/verdict`), by the line's id: a line
    /// goes out before anyone has judged it (contract 0.114). Taken by [`Fresh::judged`].
    pub called: Vec<(String, pai_msgs::Called)>,
    /// Where a settled line went (0.425). No words come on this wire.
    pub said_to: Vec<(String, pai_msgs::SaidTo)>,
    /// The lines said by somebody who was turned to the lamp, by their ids.
    pub faced_lines: Vec<String>,
    /// The lines among them that open with the lamp's own name, whatever word was written for it.
    pub named: Vec<String>,
    /// What became of lines said to the lamp, as `mind/decision` and `call/verdict` tell it.
    pub answered: Vec<(String, Became)>,
    /// The lines that got one answer together, by `mind/decision`: a question said in two pieces is one.
    pub together: Vec<Vec<String>>,
    /// Whether any of those lines had words: a sound that brought none answers nobody.
    pub worded: bool,
    /// The words of those that had any, each with when it was heard: told in every moment for
    /// as long as there is room ([`SAID_ROOM`]), beside the lamp's own.
    pub heard: Vec<Heard>,
    /// Lines given before, read a second time (contract 0.265): these are their words.
    pub again: Vec<Again>,
    /// Pictures from the camera, about three a second: the newest few are shown to the model in
    /// the next moment, and none is kept in the history (the product owner: feed the image to
    /// Qwen, a VLM; the PM's 15:15 on #12464).
    pub frames: Vec<Frame>,
    /// The lines the lamp itself said (`voice/line`'s words), each with when, and whether it was
    /// cut short: told in every moment while there is room, never a change.
    pub said: Vec<Said>,
    /// Of each talk that was cut short, its ask and how many of its characters were heard, spaces left
    /// out (`act/progress`).
    pub cut: Vec<(String, u32)>,
    /// The asks whose words began to sound (`act/progress`): of a talk of its own, `pai-act` tells it under
    /// the talk's own ask.
    pub began: Vec<String>,
    /// Each ask that is over (`act/progress`), and whether somebody heard some of it or it isn't to be said again
    /// ([`pai_mind::looked::is_over`]). [`Did::went`] is for the model: a talk they spoke into is a sentence there.
    pub ended: Vec<(String, bool)>,
    /// The lamp's acts and what came of each (`act/progress`): told in every moment while there is
    /// room, never a change.
    pub did: Vec<Did>,
    /// What came of what a step asked to know, from the web ([`crate::lookup`]): told
    /// while there is room, never a change.
    pub found: Vec<crate::lookup::Found>,
    /// What its second look found new in a place, and when that picture was taken
    /// ([`crate::describe::New`]): told while there is room, never a change and no news from the room.
    pub looked: Vec<(u64, String)>,
    /// Something is new that it may want to do something about ([`crate::weigh::is_new`]), beside what it looked up.
    pub new: bool,
    /// Of what happened, as it is told: what is nothing new to weigh by itself, by the same measure.
    pub slight: Vec<String>,
    /// Somebody came into its picture or went out of it ([`Self::saw`]).
    pub passed: bool,
    /// Somebody has sat down at its own desk ([`Self::sits_down`]).
    pub sat_down: bool,
    /// The talks of its own that weren't said as others were talking, by their asks ([`Stream::kept_for_room`]).
    pub no_room: Vec<String>,
    /// Those that weren't said as somebody spoke first, by their asks: kept as well ([`Stream::gave_way`]).
    pub gave_way: Vec<String>,
    /// Somebody turned to the lamp, as the world tells it (`facing`): a turn that held, not a face that
    /// swept past.
    pub turned: bool,
    /// The newest thing a person did that ends what the stream keeps to say: a stop, a mute, or a word to
    /// the lamp.
    pub over: Option<Over>,
    /// The newest stop or mute among these. A word to the lamp doesn't end what gave way to it.
    pub hushed: Option<Over>,
    /// The talk's model answered a person's line (`mind/decision`): after a failed step, the way to
    /// a model is open again.
    pub model_answered: bool,
    /// Who looks at it, and neither smiles nor laughs who didn't before ([`crate::face::New::glance`]).
    pub glances: Vec<Glance>,
    /// A look has found something otherwise than before.
    pub looks_found: bool,
    /// What a look wrote that found nobody come or go and no other thing, so what somebody does, and when its picture was taken.
    pub doing: Vec<(u64, String)>,
    /// The model that the steps ask answered a look, or what somebody's face shows. A look that had just seen a fire waited up to a minute for the thought (Radio on #13270, 31 December). It
    /// ends the wait of a step that failed before it. One that came while the step was under way ends none: looks go on beside each step, and a slow model would be asked without a pause.
    pub look_answered: bool,
    /// The id of the newest change among these: an event's ref.
    pub cause_id: Option<String>,
    /// Where the head was sent since, each time it was said and when (`body/gaze_command`, contract 0.558): the look at a thing
    /// (`thing.look`), or none.
    pub sent: Vec<(u64, Option<u32>)>,
    /// One of `events` is more than words to the lamp and the turn to it that goes with them: something fell, a hand, somebody came.
    pub to_look_at: bool,
}

impl Fresh {
    /// Takes what its joints said at `at_us` of its moving.
    pub fn body_says(&mut self, at_us: u64, moved: crate::turning::Moved) {
        use crate::turning::Moved;
        if moved == Moved::Begins {
            self.moved.push(at_us);
        }
        if moved != Moved::Stands {
            self.moves_us = self.moves_us.max(Some(at_us));
        }
    }

    /// Takes what its second look found different. A thing that came, is gone or is otherwise than before may be a reason to do something,
    /// and so may who came into the picture or went, until the room is busy: then a thing that changed with them is none of its own, as whoever
    /// goes lays something bare each time. Whoever sits down at its own desk is one in a busy room too: they don't pass. How somebody sits now, who was there already, is told as well and is none. Nor is what no sense bears out
    /// ([`crate::describe::New::borne_out`]): that is told with the next thought, as something that may be wrong.
    pub fn saw(&mut self, new: &crate::describe::New) {
        let (thing, who) = new.borne_out();
        self.new |= thing && !who;
        self.passed |= who;
        self.finds |= who && !new.known;
        self.passes |= who && new.known;
        self.things |= thing;
        self.perhaps |= new.near || new.who && new.anybody;
        self.looks_found = true;
        if !thing && !who {
            self.doing.push((new.at_us, new.what.clone()));
        }
        self.firsts |= thing && new.first;
        if thing && !new.first {
            self.came.push(On::Thing);
        }
        self.looked.push((new.at_us, new.told()));
    }

    /// Somebody has sat down at its own desk by the picture of `at_us`: a reason in a busy room too, as they don't pass, and told with what that look found.
    pub fn sits_down(&mut self, at_us: u64) {
        self.sat_down = true;
        self.finds = true;
        let told = "Somebody is right here at your desk now, and nobody was before";
        match (self.looked.last_mut()).filter(|(looked_us, _)| *looked_us == at_us) {
            Some((_, found)) => found.push_str(&format!(". {told}")),
            None => self.looked.push((at_us, told.to_owned())),
        }
    }

    /// Its second look is asked of the picture of `at_us` with no older one of the place at `pose` beside it: it won't be able to say what is new there.
    pub fn meets(&mut self, at_us: u64, pose: Option<pai_msgs::head_settle::Pose>) {
        self.meets.push((at_us, pose));
    }

    /// What such a look saw there, once it has answered, as long as it is to be told ([`crate::describe::Describer::saw_there`]).
    pub fn met(&mut self, at_us: u64, pose: Option<pai_msgs::head_settle::Pose>, seen: &str) {
        self.met.push((at_us, pose, seen.to_owned()));
    }

    /// Takes what it noticed of whoever is there ([`crate::face`]). It is a reason in a busy room too: it is of who is near, and not of who passes.
    pub fn noticed(&mut self, new: &crate::face::New) {
        if new.glance {
            self.glances.push(Glance {
                at_us: new.at_us,
                told: new.told(),
                only_looks: new.only_looks,
                who: new.who.clone(),
                waits: new.waits,
                amid_talk: new.amid_talk,
            });
            return;
        }
        self.new |= new.begins;
        self.finds |= new.begins;
        self.looked.push((new.at_us, new.told()));
    }

    /// Takes `pai-call`'s word on a line: a call at once, a "not called" only once it is settled.
    /// An early one is no no: the stream itself may still take that line as for the lamp. That a line's second
    /// reading was had (contract 0.265) is nothing new about it, unless the better words say that it was for somebody else after all:
    /// then that is so from now on. Seven of a day's 74 lines for the lamp were none, and it was told of each "said to you" (28 Dec).
    pub fn judged(&mut self, verdict: pai_msgs::CallVerdict) {
        // A stop or a "wait" is said to the lamp and opens nothing: there is nothing to say to it.
        if verdict.to_the_lamp() == Some(true) && !verdict.called.open && !verdict.line.is_empty() {
            self.answered.push((verdict.line.clone(), Became::Stop));
        }
        // The line itself comes before `pai-gate`'s word on it.
        if verdict.kind == Some(pai_msgs::CallKind::Stop) {
            self.is_hushed(
                verdict.ended_us.unwrap_or(verdict.at_us),
                "they stopped you",
            );
        } else if verdict.kind == Some(pai_msgs::CallKind::Pause) {
            // "Wait", which a stop is heard as at times: whatever it keeps is over (Reviewer 5 on #13165).
            self.is_hushed(verdict.at_us, "they spoke to you");
        } else if verdict.called.open {
            self.is_over(verdict.at_us, "they spoke to you");
        }
        let corrected = verdict.again.is_some() && verdict.to_the_lamp() == Some(false);
        if (verdict.again.is_none() || corrected)
            && !verdict.line.is_empty()
            && (verdict.settled || verdict.called.open)
        {
            self.named
                .extend(verdict.name_confirmed.then(|| verdict.line.clone()));
            if let Some(to) = verdict.said_to {
                self.said_to.push((verdict.line.clone(), to));
            }
            self.called.push((verdict.line, verdict.called));
        }
    }

    /// What the stream chose to say before `at_us` is over: `why`, as it is told it.
    pub fn is_over(&mut self, at_us: u64, why: &'static str) {
        self.over = self.over.max(Some(Over { at_us, why }));
    }

    /// A person stopped or muted it at `at_us`: over is what it chose before, whatever that waits for.
    pub fn is_hushed(&mut self, at_us: u64, why: &'static str) {
        self.is_over(at_us, why);
        self.hushed = self.hushed.max(Some(Over { at_us, why }));
    }
}

/// Something that ends what the stream chose to say before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Over {
    /// On the host's monotonic clock.
    pub at_us: u64,
    pub why: &'static str,
}

/// One line with words that a person said, as `hearing/line` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub at_us: u64,
    /// Its `hearing/line` id.
    pub line: String,
    pub text: String,
    /// The same as they were read: once its own name is confirmed in them, `text` has it.
    pub read: String,
    /// Whether it was said to the lamp, as far as the line itself says. `pai-call`'s word on it
    /// (`Fresh::called`) settles it, and may come after the line; none yet, and it isn't guessed.
    pub to_lamp: Option<bool>,
}

/// A line's second reading: a line has one text, the newest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Again {
    /// Its `hearing/line` id.
    pub line: String,
    /// The whole line as it is told now.
    pub told: String,
    /// Its words, or none: the better reader found no word in it.
    pub words: Option<String>,
    /// Then what the first one had written, if anything (contract 0.577).
    pub first: Option<String>,
}

/// Said behind words that one of two readers alone had.
const DOUBTED: &str = " (one reader of the sound wrote this, and a better one found no word in it: nobody knows which is right)";

/// What a line told of before is by its second reading.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Reread {
    Words(String),
    /// The first reader's alone.
    Doubted(String),
    Nothing,
}

/// One line the lamp said, as `voice/line` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// The hearing line this answers, even when the reply never repeats the subject.
    pub answers: Option<String>,
    pub at_us: u64,
    pub text: String,
    /// Cut short (talked over, stopped): `text` is what was written, not all of what was said.
    pub cut: bool,
    /// Of one cut short, how many of its characters were heard, once that is told ([`Fresh::cut`]).
    pub heard: Option<u32>,
    /// The ask it was said for, as its end names it.
    pub ask: Option<String>,
    /// Whether they were the lamp's own, and not ones a skill or a computer had it say.
    pub own: bool,
    /// It told a timer or a reminder that somebody had set, and not to an empty room.
    pub due: bool,
}

impl Said {
    /// `line` of `voice/line`, said at `at_us`. What a step asks to say goes through `pai-mind`, whose
    /// ask the voice tells as a skill's.
    pub fn told(line: &pai_msgs::SaidLine, at_us: u64) -> Self {
        let by_mind = line.app.as_deref() == Some(pai_mind::acts::SAY_SKILL);
        Self {
            at_us,
            answers: line.answers.clone(),
            text: line.text.trim().to_owned(),
            cut: line.cut,
            heard: None,
            ask: line.ask.clone(),
            own: match line.by {
                pai_msgs::LineBy::Lamp => true,
                pai_msgs::LineBy::Skill => by_mind,
                pai_msgs::LineBy::Computer => false,
            },
            due: line.own == Some(pai_msgs::OwnLine::Reminder),
        }
    }
}

/// One act of the lamp and what came of it, as `act/progress` gives it: no words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Did {
    pub at_us: u64,
    /// The act's ask.
    pub ask: String,
    /// The act by name, as the outcome's `what` says it (`move.look_at_face`, `light.warm`).
    pub what: String,
    /// How it went: `did`, `failed` or `cut`, then why and by whom where the outcome says.
    pub went: String,
}

/// One thing that happened, in the stream's one list.
#[derive(Clone, Debug)]
struct Happening {
    /// When it came to the stream: which step was the first to be told it. What came of an act may
    /// come after a step began that the act had already ended by, and is new to the step after it.
    came_us: u64,
    /// When it was so, which is what is told.
    at_us: u64,
    what: What,
}

#[derive(Clone, Debug)]
enum What {
    /// What the world said that a step was already told as new.
    World(String),
    /// What it saw itself when it looked at its picture beside an older one: told, and no news from the
    /// room, so no question is asked anew for it or let go.
    Looked(String),
    Heard(Heard),
    Said(Said),
    Act(Act),
    /// What came of what a step asked to know.
    Found(crate::lookup::Found),
    /// What a step wished to say to a line and was left out, as what is said to the lamp is the talk's to
    /// answer.
    Left {
        what: String,
        line: String,
    },
}

/// The id of the newest look-up in `past` with these words that found something.
fn found_by(past: &std::collections::VecDeque<Happening>, words: &str) -> Option<String> {
    past.iter().rev().find_map(|past| match &past.what {
        What::Found(found) if found.came.is_ok() && found.ask.words.trim() == words.trim() => {
            Some(found.ask.id.clone())
        }
        _ => None,
    })
}

/// What one line of a moment or of the history tells, and when it was.
struct Line {
    at_us: u64,
    /// When it was taken in: a look's find some seconds after its picture.
    came_us: u64,
    /// The act or the words themselves.
    what: String,
    /// Of the lamp's own doing alone: what it came to, each end once with how many times in a row.
    came_to: Vec<(String, usize)>,
}

impl Line {
    fn of((at_us, came_us): (u64, u64), what: String) -> Self {
        Self {
            at_us,
            came_us,
            what,
            came_to: Vec::new(),
        }
    }

    /// `other`, the same act or words again, is told on this line.
    fn take(&mut self, other: Self) {
        (self.at_us, self.came_us) = (other.at_us, other.came_us);
        for (end, times) in other.came_to {
            match self.came_to.iter_mut().find(|(known, _)| *known == end) {
                Some((_, known)) => *known += times,
                None => self.came_to.push((end, times)),
            }
        }
    }

    fn words(&self) -> String {
        let ends: Vec<String> = (self.came_to.iter())
            .filter(|(end, times)| !end.is_empty() || *times > 1)
            .map(|(end, times)| match (end.as_str(), times) {
                (end, 1) => end.to_owned(),
                ("", times) => format!("{times} times in a row"),
                (end, times) => format!("{end}, {times} times in a row"),
            })
            .collect();
        match ends.is_empty() {
            true => self.what.clone(),
            false => format!("{} ({})", self.what, ends.join("; ")),
        }
    }
}

impl Happening {
    /// Whether it is something that happened to the lamp. Its own words and the end of what a step
    /// of its own asked for are what that step came to, and no news.
    fn is_news(&self) -> bool {
        match &self.what {
            What::Said(said) => !said.own,
            What::Left { .. } | What::Looked(_) => false,
            What::Act(act) => act.asked.is_none() && !act.did.ask.is_empty(),
            What::World(_) | What::Heard(_) | What::Found(_) => true,
        }
    }

    /// Whether a step is told something by it: all but a move or light of its own that went as it asked, and
    /// what it left to its voice.
    fn is_told(&self) -> bool {
        match &self.what {
            What::Act(act) => self.is_news() || !act.did.went.starts_with("did"),
            What::Left { .. } => false,
            What::Said(_) | What::World(_) | What::Looked(_) | What::Heard(_) | What::Found(_) => {
                true
            }
        }
    }

    /// Its room, in characters.
    fn size(&self) -> usize {
        let size = |text: &str| text.chars().count().min(SAID_CHARS);
        match &self.what {
            What::World(what) | What::Left { what, .. } => size(what),
            // Told to its end, however long a look's line is.
            What::Looked(what) => what.chars().count(),
            What::Heard(heard) => size(&heard.text),
            What::Said(said) => size(&said.text),
            What::Act(act) => act.words().chars().count(),
            What::Found(found) => found.told().chars().count(),
        }
    }
}

/// Why a thought begins when somebody looks at it ([`crate::face::New::glance`]).
const A_GLANCE: &str = "a glance";

/// Why one begins when somebody looks at it still as it looks at them once more ([`crate::face::New::waits`]).
const LOOKS_ON: &str = "looks on";

/// Somebody who looked at it and waited, when, the step that answered them, and what it chose then.
#[derive(Clone, Debug, Default)]
struct WaitedBefore {
    who: Turned,
    at_us: u64,
    step: String,
    did: Vec<String>,
}

impl WaitedBefore {
    /// By their visit, or by name. Of a face lost and found that it doesn't know, nobody can say.
    fn is_of(&self, who: &Turned) -> bool {
        (self.who.iter()).any(|(had, knew)| {
            (who.iter()).any(|(visit, person)| visit == had || person.is_some() && person == knew)
        })
    }
}

/// Why a thought begins behind a look that one had asked for ([`is_a_look`]).
const A_LOOK: &str = "a look";

/// Why one begins as a look is asked that has no older picture of its place beside it ([`Fresh::meets`]), and how that is told.
const A_PLACE: &str = "a place";
const A_NEW_PLACE: &str = "You see this place for the first time, or for the first time since somebody else was here: you can't say what is new in it, so look at all of it.\n";

/// A look that a step has asked for ([`is_a_look`]), for as long as pictures of it may come.
struct OwnMove {
    ask: String,
    from_us: u64,
    ended_us: Option<u64>,
    /// Asked for by a thought that a look or a place had begun.
    of_a_look: bool,
}

impl OwnMove {
    /// Whether the lamp sees what it saw at `at_us` by its own move, and that begins no thought: as long as it moves, for the end of a look does; and behind a look that a look had
    /// brought for as long as its second look may take to come, or a lamp by itself would turn to a new place, think, and turn on, without an end.
    fn brought(&self, at_us: u64) -> bool {
        let every = crate::describe::EVERY.as_micros() as u64;
        let until = match self.ended_us {
            Some(at) => at + if self.of_a_look { every } else { 0 },
            // The longest look, the one round, takes nine seconds. An end that never came must not hold what it sees for good.
            None => self.from_us + 2 * every,
        };
        (self.from_us..=until).contains(&at_us)
    }
}

/// Whether the act of a step, by its own words, was to see something: a look at a place, a peek or a look round. That is a question, and its end the answer: it looked over to where a
/// bang had come from, and never said a word of what it saw or didn't (Radio on #13196, 30 December). A look at a person is none, nor is any other act.
fn is_a_look(words: &str) -> bool {
    let what = words.strip_prefix("act ").unwrap_or(words);
    let at_a_place = what.starts_with("aim_") && Some(what) != pai_mind::acts::looks("person");
    at_a_place || is_a_round(words)
}

/// Whether it is one that ends where it began ([`Round`]).
fn is_a_round(words: &str) -> bool {
    ["act peek", "act scanning"].contains(&words)
}

/// Behind an act that its voice did for a line.
const FOR_THEM: &str = ", by your voice, for what they had said";

/// Behind a timer's or a reminder's line that sounded to its end, in the thinking's list.
const TOLD_THEM: &str = " (the timer or reminder they had set: they have been told now)";

/// How long the notes the stream wrote are told in each moment, so it doesn't write the same one
/// again (the PM's 13:46 on #12464: 97 notes in 10 minutes in an empty room).
pub const NOTES_KEEPS: Duration = Duration::from_secs(600);
/// The most of them told in one moment, and of what its eyes were on before: the newest.
pub const NOTES_MOST: usize = 12;

/// The room, in characters, for the moments it chose to keep, in one moment ([`crate::moment`]): past
/// it the oldest goes. Room is its only limit (contract 0.116). A quarter of the history's own.
pub const SAID_ROOM: usize = LONG_CHARS / 4;

/// What it attends to, in its own words where it gave any.
fn attended(to: pai_msgs::AttendsTo, which: Option<&str>) -> String {
    match (to, which) {
        (pai_msgs::AttendsTo::Nothing, _) => "nothing".to_owned(),
        (_, Some(which)) => which.replace('"', "'"),
        (_, None) => "someone".to_owned(),
    }
}

/// How a skill it picked for the moment stands until what became of it is told.
const PICKED: &str = "picked for this moment, under way";

/// The name of the visit of `one` of `world/state`'s people: their track from an older `pai-world`, which names none.
fn visit_of(one: &Value) -> &str {
    let visit = one["visit"]["id"].as_str();
    visit.or(one["track"].as_str()).unwrap_or_default()
}

/// Whether anybody speaks just now, somebody in the room or the lamp itself. Somebody who has paused in the middle of a line isn't through.
fn speaks(now: &pai_mind::now::Now) -> bool {
    somebody_speaks(now) || its_voice_speaks(now)
}

/// Whether somebody in the room does.
fn somebody_speaks(now: &pai_mind::now::Now) -> bool {
    now.turn
        .is_some_and(|(state, _)| state != pai_msgs::TurnState::Ended)
}

/// Whether the lamp itself speaks just now.
fn its_voice_speaks(now: &pai_mind::now::Now) -> bool {
    let its_own =
        |(who, what, ..): &(String, String, u64, bool)| who == "voice" && what == "speaking";
    now.doing.iter().any(its_own)
}

/// The minute a time is in, for comparison only.
fn whole_minute(at_us: u64) -> u64 {
    const MINUTE: u64 = 60_000_000;
    at_us - at_us % MINUTE
}

/// How long ago, said simply.
pub(crate) fn ago(us: u64) -> String {
    pai_mind::ago(Duration::from_micros(us))
}

/// One picture from the camera, as `pai-eyes` gives it: a small JPEG, never journaled.
#[derive(Clone, PartialEq)]
pub struct Frame {
    /// When it was taken, not when it came.
    pub at_us: u64,
    pub jpeg: Vec<u8>,
    /// How much of it changed since the one before, in percent (`Glimpse::changed_pct`).
    pub changed_pct: Option<u8>,
    /// The same view larger ([`crate::glimpse::NEWEST`]), for the newest of a moment: the model
    /// says where a thing is in it. None when the eyes gave none.
    pub large: Option<Vec<u8>>,
    /// How the lamp stood then (`Glimpse::pose`); none when the body didn't say.
    pub pose: Option<pai_msgs::head_settle::Pose>,
}

/// Others who talk with each other are thought about once, when nobody has said a word for so long: 137 thoughts an hour in place of 308, and with five
/// seconds or twenty nearly the same (the PM on #13196, 30 December).
const OTHERS_REST_US: u64 = 10_000_000;
/// For how long as many as were seen together stand for who is around: a head that turns takes a face away for less, and who is gone for longer has left. A stay lasts a day in an
/// office, and three who walked by in the morning would else hide whoever sits down beside somebody in the afternoon.
const TOGETHER_US: u64 = 10 * 60 * 1_000_000;
/// So long after the last word of anybody in the room a radio or a television that is heard says that they have stopped: `pai-world`'s own minute, after which a talk is over.
const RADIO_ALONE_US: u64 = 60_000_000;

/// What the last thought had before it, to tell whether anything is new since ([`Stream::what_is_new`]).
struct ThoughtOf {
    /// What of `world/state` counts ([`pai_msgs::world_differs`]), and what is due by their pages, asked for or linked, which isn't in it.
    world: ToldWorld,
    pages: [Vec<String>; 3],
    /// [`Stream::own`].
    own: u64,
    /// [`Stream::broke`], and the timer that rang.
    broke: u64,
    due: Value,
    /// Since when the last part of it that failed has done so ([`failed_us`]).
    failed_us: Option<u64>,
}

/// Since when the last of its parts that don't work has failed: later with each more that fails, and gone once all work (contract 0.614).
fn failed_us(world: &Value) -> Option<u64> {
    world["self"]["failed_since_us"].as_u64()
}

/// Its parts have started, so that whoever sits there can talk with it (`self.ready`).
fn is_ready(world: &Value) -> bool {
    world["self"]["ready"] == true
}

/// Who came, as told, and that no eye sees them any more where that is so: they may have gone as it thought about something else, and nobody greets an empty chair (Learn
/// on #13196, 30 December). That they left the room it doesn't say.
fn who_is_out_of_view(what: &str, view: &View) -> String {
    let came = ["arrived (", "face_came (", "known ("];
    let track = (came.iter().find_map(|kind| what.strip_prefix(kind)))
        .and_then(|rest| rest.strip_suffix(')'));
    let people = view.world["people"].as_array();
    let gone = track.zip(people).is_some_and(|(track, people)| {
        !people.iter().any(|one| {
            let ids = one["ids"].as_array().into_iter().flatten();
            one["track"] == track || ids.into_iter().any(|id| id == track)
        })
    });
    match gone {
        true => format!("{what}, out of your sight now"),
        false => what.to_owned(),
    }
}

/// One hand on the lamp, however often it is told: the controls' run, where it was, and its number there.
type Contact = (String, pai_msgs::TouchSource, u64);

/// The hand that was last told of at `at_us`, once it is off. Only a state of the pads that is younger than that word says so: the one before it
/// says as well that there is none. One that is told of as it lets go, a tap or a button, is off by its own word.
fn hand_off(world: &Value, at_us: u64) -> Option<Contact> {
    let signals = &world["signals"];
    let touch: pai_msgs::TouchEvent = serde_json::from_value(signals["touch"].clone()).ok()?;
    let released = touch.released_us.is_some();
    let off = if touch.source == pai_msgs::TouchSource::Head {
        let head = &signals["head"];
        let since_us = head["since_us"].as_u64().filter(|_| head["hand"] == false);
        since_us.is_some_and(|since_us| since_us > at_us || since_us == at_us && released)
    } else {
        let lies = signals["held"].as_array().into_iter().flatten();
        released
            || !lies
                .into_iter()
                .any(|hand| hand["contact_id"] == touch.contact_id)
    };
    off.then_some((touch.session_id, touch.source, touch.contact_id))
}

/// Some who turned to the lamp, each by their visit, and memory's id where it knows them.
pub type Turned = Vec<(String, Option<String>)>;

/// Somebody looks at it: when, in what words, whether these say nothing else, and who it may be.
#[derive(Clone, Debug, Default)]
pub struct Glance {
    pub at_us: u64,
    pub told: String,
    pub only_looks: bool,
    pub who: Turned,
    /// They look at it still ([`crate::face::New::waits`]).
    pub waits: bool,
    /// And somebody has talked meanwhile.
    pub amid_talk: bool,
}

/// Who is turned to the lamp now: their visit, and memory's id where it knows them.
pub(crate) fn turned_to_it(world: &Value) -> Turned {
    let people = world["people"].as_array().into_iter().flatten();
    people
        .filter(|one| one["facing"] == true)
        .filter_map(|one| {
            let person = one["person"].as_str().map(str::to_owned);
            Some((one["visit"]["id"].as_str()?.to_owned(), person))
        })
        .collect()
}

/// Whether that somebody turns to it is news: since somebody arrived at most once for each who is there, and again for one whom it knows as somebody else. Whoever sits at the desk
/// looks up some 360 times an hour, for a second; and by their visits alone, which begin anew as a face is lost and found, it was 42 and 39 thoughts an hour (the PM's two hours on
/// #13196, 30 December).
fn turns_anew(world: &Value, told: &[(String, Option<String>)]) -> bool {
    are_anew(&turned_to_it(world), world, told)
}

/// Whether one of `turned` is somebody that `told` hasn't: a face lost and found is another visit, and no other somebody, unless more are there than were told of.
fn are_anew(
    turned: &[(String, Option<String>)],
    world: &Value,
    told: &[(String, Option<String>)],
) -> bool {
    let people = world["people"].as_array().into_iter().flatten();
    let there = people.filter(|one| one["visit"]["id"].is_string()).count();
    let knew: Vec<_> = (told.iter())
        .filter_map(|(_, person)| person.as_ref())
        .collect();
    (turned.iter())
        .filter(|(visit, _)| !told.iter().any(|(of, _)| of == visit))
        // Told of already, in another visit: whoever sits beside them makes it no news (Learn on #13196, 30 December).
        .filter(|(_, person)| !person.as_ref().is_some_and(|one| knew.contains(&one)))
        .any(|(_, person)| there > told.len() || !knew.is_empty() && person.is_some())
}

/// Who has turned to it since the last thought began, in their order, and who is turned to it now. Whoever waited stands first: a face lost and found is another visit, and
/// [`are_told`] lays the new one in the place of the one that's gone (Quiet 2 on #13392, 1 January).
fn and_now(
    mut waited: Vec<(String, Option<String>)>,
    world: &Value,
) -> Vec<(String, Option<String>)> {
    for one in turned_to_it(world) {
        match waited.iter_mut().find(|(visit, _)| *visit == one.0) {
            // Known by now, maybe.
            Some(before) => before.1 = one.1.or(before.1.take()),
            None => waited.push(one),
        }
    }
    waited
}

/// A whole thought with `world` before it was told that `turned` had turned to it. A face lost and found is another visit of the same one: it stands in the place of the
/// visit that is gone, unless more are there than were told of. Counted as one more each time, one person was as many as their face had been lost, and a second who
/// sat down beside them and turned to it was no news.
fn are_told(
    told: &mut Vec<(String, Option<String>)>,
    turned: Vec<(String, Option<String>)>,
    world: &Value,
) {
    let people = world["people"].as_array().into_iter().flatten();
    let there: Vec<_> = people
        .filter_map(|one| one["visit"]["id"].as_str())
        .collect();
    for (visit, person) in turned {
        let may_be = |(of, knew): &(String, Option<String>)| {
            !there.contains(&of.as_str()) && (knew.is_none() || person.is_none())
        };
        let same = (told.iter().position(|(of, _)| *of == visit))
            .or_else(|| (told.iter()).position(|(_, knew)| knew.is_some() && *knew == person))
            .or_else(|| (there.len() <= told.len()).then(|| told.iter().position(may_be))?);
        match same {
            Some(n) => {
                let knew = told[n].1.take();
                told[n] = (visit, person.or(knew));
            }
            None => told.push((visit, person)),
        }
    }
}

/// Of those it was told had turned to it as many stay as are in view, and one at least while somebody is here: a visitor of the morning who counted on would
/// make the next one, who turns to it in the afternoon, no news. First those go that aren't in view and have no name.
fn leave_no_place(told: &mut Vec<(String, Option<String>)>, together: usize, world: &Value) {
    let people = world["people"].as_array().into_iter().flatten();
    let there: Vec<_> = people
        .filter_map(|one| one["visit"]["id"].as_str())
        .collect();
    while told.len() > together.max(1) {
        let gone = |(of, _): &(String, Option<String>)| !there.contains(&of.as_str());
        let which = (told.iter().position(|one| gone(one) && one.1.is_none()))
            .or_else(|| told.iter().position(gone));
        let Some(n) = which else { break };
        told.remove(n);
    }
}

/// What a thought is told from their pages and not by the world: routines that are due, what they asked for, and what is linked.
fn pages(view: &View) -> [Vec<String>; 3] {
    let linked = view.linked.clone().unwrap_or_default();
    [view.due.clone(), view.asked.clone(), linked]
}

/// The larger one of a moment's newest picture, asked for as the moment is due.
struct Larger {
    /// When the picture was taken.
    of_us: u64,
    /// Since when the moment waits, whichever picture is its newest by now.
    since_us: u64,
    /// It came, or couldn't be had.
    answered: bool,
}

pub(crate) fn jpeg_url(jpeg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", base64(jpeg))
}

impl Frame {
    /// The picture as a `data:` URL, for an `image_url` part.
    pub fn data_url(&self) -> String {
        jpeg_url(&self.jpeg)
    }

    /// The same for the newest of a moment: the larger one, when there is one.
    fn newest_url(&self) -> String {
        let jpeg = self.large.as_ref().unwrap_or(&self.jpeg);
        format!("data:image/jpeg;base64,{}", base64(jpeg))
    }
}

/// A picture and what it said it saw in it, from the step that first said so. While it says the same again it stays: with the
/// picture of the step before it compared a thing that had come meanwhile with itself. A red box stood on the desk for 39
/// minutes, and in none of 351 steps it named it: it wrote its own last words again. With such a picture beside the newest it
/// named the box in 12 of 12, without in none (our Qwen, 27 Dec, #13006; `os/tools/brain-counts/hour/anew.py`).
struct Described {
    at_us: u64,
    what: String,
    /// Small: large it was 185 KB more for each step to send.
    url: String,
    /// How the lamp stood then: beside a picture of another place all that stood there would be new.
    pose: Option<pai_msgs::head_settle::Pose>,
    who: Who,
    /// Whether anybody was in view, also by their body alone.
    somebody: bool,
}

/// Who is in view, each by the number of their face and by memory's id: the same one is who has either.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Who(Vec<[Value; 2]>);

impl Who {
    pub fn of(world: &Value) -> Self {
        let people = world["people"].as_array().into_iter().flatten();
        let who = people.map(|one| [one["face"]["n"].clone(), one["person"].clone()]);
        Self(
            who.filter(|who| who.iter().any(|by| !by.is_null()))
                .collect(),
        )
    }

    /// Memory's ids of them, as far as it knows them.
    fn ids(&self) -> Vec<String> {
        let ids = self.0.iter().filter_map(|who| who[1].as_str());
        ids.map(str::to_owned).collect()
    }

    fn has(&self, who: &[Value; 2]) -> bool {
        let same = |one: &[Value; 2]| {
            (one.iter().zip(who)).any(|(one, other)| !one.is_null() && one == other)
        };
        self.0.iter().any(same)
    }

    /// Whether somebody of these whom it knows is out of view, where all who are `there` are known: a face without a name may be theirs.
    fn misses_somebody(&self, there: &Self) -> bool {
        let known = |who: &[Value; 2]| !who[1].is_null();
        !there.0.is_empty()
            && there.0.iter().all(known)
            && self.0.iter().any(|who| known(who) && !there.has(who))
    }

    /// Whether a picture of these is one of who has gone, as `view` has it now: somebody else is there, or nobody is here. `somebody`:
    /// whether anybody was in it at all, also by their body alone, whom these don't know. They have gone once no body is in view either:
    /// a coat on a chair is a body too, and nobody is ever here beside it.
    pub fn has_gone(&self, somebody: bool, view: &View) -> bool {
        match self.0.is_empty() {
            true => somebody && view.nobody_here && !view.sees_somebody(),
            false => view.nobody_here || self.gave_way_to(&Self::of(&view.world)),
        }
    }

    /// These, and whoever of `more` isn't one of them.
    pub(crate) fn join(&mut self, more: Self) {
        for who in more.0 {
            if !self.has(&who) {
                self.0.push(who);
            }
        }
    }

    /// Whether all of these are `there`, each known again by the number of their face or by memory: none of a body without a face.
    pub(crate) fn is_there_again(&self, there: &Self) -> bool {
        !self.0.is_empty() && self.0.iter().all(|who| there.has(who))
    }

    /// Whether somebody of these has gone and somebody else is `there`: a picture of these isn't shown on, beside one
    /// of another. Whoever only joins them ends nothing, nor does an empty room by itself.
    pub fn gave_way_to(&self, there: &Self) -> bool {
        self.0.iter().any(|who| !there.has(who)) && there.0.iter().any(|who| !self.has(who))
    }
}

/// Whose faces were seen since nobody was here, each with every number they had and memory's id: who is known to have been here, whoever may be somebody new, who was in view last, and of
/// which numbers the eyes have ever said that it is plainly another than one more.
#[derive(Default)]
struct Faces {
    were: Vec<Who>,
    new: Vec<Who>,
    last: Who,
    read: Vec<Value>,
}

impl Faces {
    /// Whether somebody in view in `world` has come in the place of one who is gone, and is plainly none of all who were here before: said once of each. The eyes have to have said so of
    /// everybody of those whom they have read. Two who sit there both and are seen by turns are each unlike the other, and so is one who is back before the eyes know them again.
    fn another(&mut self, world: &Value) -> bool {
        let now = Who::of(world);
        if now == Who::default() {
            return false;
        }
        let entries = || {
            world["happened"]["entries"]
                .as_array()
                .into_iter()
                .flatten()
        };
        let others = |entry: &Value| entry["unlike"].as_array().cloned().unwrap_or_default();
        for entry in entries().filter(|entry| !others(entry).is_empty()) {
            for n in others(entry).iter().chain([&entry["face"]["n"]]) {
                if !self.read.contains(n) {
                    self.read.push(n.clone());
                }
            }
        }
        let unlike = |one: &Value, other: &Value| {
            let says = |a: &Value, b: &Value| {
                entries().any(|entry| entry["face"]["n"] == *a && others(entry).contains(b))
            };
            says(one, other) || says(other, one)
        };
        let mut another = false;
        for who in &now.0 {
            // By the numbers they had before, too (contract 0.483).
            let mut people = world["people"].as_array().into_iter().flatten();
            let was = people.find(|one| !who[0].is_null() && one["face"]["n"] == who[0]);
            let was = was.and_then(|one| one["face"]["was"].as_array());
            let is_them = |those: &Who| {
                let had = |n: &Value| was.is_some_and(|was| was.contains(n));
                those.has(who) || those.0.iter().any(|one| had(&one[0]))
            };
            // The first ones, or more than there were: that is told by itself.
            let told = self.last == Who::default() || now.0.len() > self.last.0.len();
            if let Some(those) = self.were.iter_mut().find(|those| is_them(those)) {
                those.join(Who(vec![who.clone()]));
                self.new.retain(|those| !is_them(those));
                continue;
            }
            let at = self.new.iter().position(is_them);
            let mut those = at.map_or_else(Who::default, |at| self.new.remove(at));
            those.join(Who(vec![who.clone()]));
            let is_none_of = |other: &Who| {
                (other.0.iter()).any(|other| those.0.iter().any(|one| unlike(&one[0], &other[0])))
            };
            let gone = || {
                let away = |other: &&Who| !other.0.iter().any(|one| now.has(one));
                self.were.iter().chain(&self.new).filter(away)
            };
            let is_read = |other: &&Who| other.0.iter().any(|one| self.read.contains(&one[0]));
            let is_another = gone().any(is_none_of) && gone().filter(is_read).all(is_none_of);
            another |= !told && is_another;
            match told || is_another {
                true => self.were.push(those),
                false => self.new.push(those),
            }
        }
        keep_newest(&mut self.were, MOST_KEPT);
        keep_newest(&mut self.new, MOST_KEPT);
        keep_newest(&mut self.read, 4 * MOST_KEPT);
        self.last = now;
        another
    }
}

/// The bytes' size only: a picture is never printed.
impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Frame({} bytes at {})", self.jpeg.len(), self.at_us)
    }
}

/// Standard base64 with padding (RFC 4648), for a picture's `data:` URL.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ABC[(n >> shift) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

impl Fresh {
    fn changed(&self) -> bool {
        !self.events.is_empty()
    }
}

/// A step's id on the bus: this run's mark (when it started) and the step's number, so ids
/// stay unique across restarts as the contract asks; the number alone with no mark (tests).
pub fn step_id(run: &str, n: u64) -> String {
    if run.is_empty() {
        n.to_string()
    } else {
        format!("{run}-{n}")
    }
}

/// The work ready to start after publishing the step that chose it.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    pub took: Duration,
    /// Those of its acts that went out before it was whole ([`Out::Early`]), by their ids.
    pub gone: Vec<String>,
    pub jobs: Vec<pai_msgs::TasksRequest>,
}

/// What a poll gave, for the bus and the journal.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// A whole step, checked by the contract, and how long its call took.
    Step(Box<ThoughtStep>, Finished),
    /// Moves and light of a step still being written: somebody waits for what it does about their words.
    Early(Vec<pai_msgs::ActRequest>),
    /// The model answered, but not with a record the contract takes.
    Refused(u64, Refused),
    /// The step's call failed: a short reason.
    Failed(u64, String),
    /// Falling asleep or a forget let the step go; its half answer is dropped.
    Cut(u64),
    /// The step left out this many actions, a move the body doesn't have or a light with no such name;
    /// the step itself goes on, and the next moment says so to the model.
    Dropped(u64, usize),
    /// The day so far was swapped in for this many older exchanges.
    Summarised(usize),
    /// The route refused the step for its picture: it goes on without, and this many have been
    /// refused so far.
    ImagesRefused(u64, u64),
    /// A step asked this many things a person had said to the lamp asks for, a talk that answers
    /// them, or an act or work they asked for: the talker's, so left out.
    TheTalkers(u64, usize),
    /// What a step kept to say until somebody turned to the lamp ([`Stream::kept_until_turned`]):
    /// they have, so its voice is asked.
    Say(Box<pai_msgs::ActRequest>),
    /// A skill that fits this moment ([`crate::fits`]), to be started now.
    Fits(Box<Fit>),
    /// What somebody asked the lamp to do once ([`crate::once`]): what they waited for has happened.
    Once(Box<pai_msgs::ActRequest>),
    /// Whether a skill fits couldn't be answered: why. It is asked again once the facts change.
    FitUnknown(String),
}

/// A skill picked for the moment, by a question of its own beside the steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fit {
    job: Option<Box<(String, pai_msgs::TaskHandover)>>,
    /// The question's id, the cause of what it starts.
    pub id: String,
    pub skill: crate::fits::Skill,
    pub step: Option<String>,
    /// Why now, in the model's own words.
    pub why: Option<String>,
    pub withheld: Option<Withheld>,
    pub forgot_us: u64,
    /// When it was asked: what came after it the pick doesn't know of, a stop above all.
    pub asked_us: u64,
    /// How often its run was asked for once more, as it had found no room ([`Stream::skill_for_room`]): each time under an id of its own.
    again: u32,
}

impl Fit {
    pub(crate) fn ask(&self) -> String {
        match self.again {
            0 => format!("{}-0", self.id),
            n => format!("{}-0{AGAIN}{n}", self.id),
        }
    }

    /// Whether the world itself says when what it was picked for is over: by a fact that tells of its kind, or by the numbers of its file.
    fn is_told_by_the_world(&self) -> bool {
        let tells = |step: &String| self.skill.tells_of(step);
        !self.skill.starts.is_empty() || self.step.as_ref().is_some_and(tells)
    }

    /// What it asked for, as the thinking is told it.
    fn words(&self) -> String {
        let step = (self.step.as_ref()).map_or(String::new(), |step| format!(", {step}"));
        format!("skill {}{step}", self.skill.name)
    }

    /// The act that runs it, asked of `pai-act` as a step's own is; none for one an agent does.
    pub fn act_request(&self) -> Option<pai_msgs::ActRequest> {
        let on = self.step.iter().map(|step| ("on".to_owned(), json!(step)));
        let why = (self.why.iter()).map(|why| (pai_msgs::MindTalk::WHY.to_owned(), json!(why)));
        (!self.skill.page).then(|| pai_msgs::ActRequest {
            id: self.ask(),
            at_us: self.asked_us,
            cause: Some(self.id.clone()),
            from: pai_msgs::ActFrom::Thought,
            action: record::Action {
                kind: ActionKind::Skill,
                what: self.skill.name.clone(),
                answers: None,
                args: on.chain(why).collect(),
            },
            when: None,
            asked_by: None,
            withheld: self.withheld,
            forgot_us: Some(self.forgot_us),
            drawn: None,
            piece: None,
            said_us: None,
            caller: None,
            task: None,
        })
    }

    /// The work that does it, asked of `pai-tasks`, for one an agent does by its page.
    pub fn skill_request(&self) -> Option<pai_msgs::TasksRequest> {
        let (goal, handover) = self.job.as_deref()?;
        Some(pai_msgs::TasksRequest {
            handover: handover.clone(),
            id: self.ask(),
            at_us: self.asked_us,
            from: pai_msgs::ActFrom::Thought,
            skill: Some(self.skill.name.clone()),
            on: None,
            words: goal.clone(),
            cause: None,
            line_us: None,
            person: None,
            tell: false,
        })
    }
}

/// What was before the history, in the model's own words, and from when to when. Told as "the day so far"
/// it was still that on the next morning: the day's calendar was taken for read in 9 of 30, and "tomorrow"
/// stayed tomorrow in 9 of 10 (27 Dec).
#[derive(Clone, Debug)]
struct Page {
    text: String,
    from: String,
    until: String,
}

impl Page {
    fn told(&self) -> String {
        let when = match self.from.is_empty() || self.until.is_empty() {
            true => String::new(),
            false => format!(", from {} to {}", self.from, self.until),
        };
        format!("Your page of what was{when}:\n{}", self.text)
    }
}

/// The conversation: the opening, the page of what was, and an entry for each thing that happened since.
#[derive(Clone, Debug)]
pub struct Conversation {
    opening: String,
    summary: Option<Page>,
    history: Vec<Entry>,
}

/// One thing that happened, as the history keeps it: when, and what the lamp made of it. What it was
/// is told from the stream's own lists as they stand ([`Stream::history`]), so a verdict or a result
/// that comes later is told where it belongs.
#[derive(Clone, Debug)]
pub struct Entry {
    /// When its last step began, on the host's clock: it holds what came after the entry before it,
    /// up to then.
    pub until_us: u64,
    /// The time its first and its last step were told, in words.
    pub when: (String, String),
    /// Its first step on the host's clock and by the time of day, so that what happened before it can say its own minute ([`Began::minute_of`]).
    began: Option<Began>,
    /// How many steps it stands for.
    pub times: usize,
    /// What its record did, as the model wrote it.
    pub actions: Vec<(record::Kind, String)>,
    /// The record of the newest of them, whole: for the page of the day alone ([`Conversation::summary_ask`]).
    pub answer: String,
    /// That record's own notes, which come back at the next step ([`Conversation::ask`]).
    pub notes: String,
}

/// When a step began: on the host's clock, and how many seconds of its day had passed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Began {
    at_us: u64,
    day_s: u64,
    /// Until when nobody was there and what came was gathered ([`Stream::gathers`]): all that was taken in since the thought before says its own minute, also what came just before they
    /// left. With somebody there a thought is told of it within seconds.
    alone_us: u64,
}

impl Began {
    const DAY_S: u64 = 24 * 60 * 60;

    /// None where nothing was gathered for it, or the lamp has no clock.
    fn of(view: &View, at_us: u64, alone_us: Option<u64>) -> Option<Self> {
        let alone_us = alone_us?;
        let ((minute, _), wall_ms) = view.clock.zip(view.wall_ms)?;
        let day_s = u64::from(minute) * 60 + wall_ms / 1_000 % 60;
        Some(Self {
            at_us,
            day_s,
            alone_us,
        })
    }

    /// The minute in which something was that a step was told of later, as "09:58" or "the day before, 23:00", where the step began in another: gathered alone over a night, all of it had else happened
    /// at the minute of the thought that told it (tests-9674 on #13331, 31 December).
    fn minute_of(&self, line: &Line) -> Option<String> {
        let before_s = self.at_us.checked_sub(line.at_us)?.div_ceil(1_000_000);
        if line.came_us > self.alone_us || before_s <= self.day_s % 60 {
            return None;
        }
        let day_s = (self.day_s + Self::DAY_S - before_s % Self::DAY_S) % Self::DAY_S;
        let at = format!("{:02}:{:02}", day_s / 3_600, day_s / 60 % 60);
        // Sunday's 10:00 under Monday's "At 09:00" read as an hour from then (Reviewer 6 there).
        Some(
            match before_s.saturating_sub(self.day_s).div_ceil(Self::DAY_S) {
                0 => at,
                1 => format!("the day before, {at}"),
                midnights => format!("{midnights} days before, {at}"),
            },
        )
    }
}

impl Entry {
    /// Its first step as [`Began`] has it.
    fn begun(mut self, began: Option<Began>) -> Self {
        self.began = began;
        self
    }

    /// A step begun at `at_us`, told it was `when`, that answered `answer`.
    pub fn new(at_us: u64, when: &str, answer: String) -> Self {
        let (actions, notes) = record::parse(&answer).map_or_else(
            |_| (Vec::new(), String::new()),
            |record| {
                let acts = record.actions.into_iter().map(|act| (act.kind, act.what));
                (acts.collect(), record.answers.notes)
            },
        );
        Self {
            until_us: at_us,
            when: (when.to_owned(), when.to_owned()),
            began: None,
            times: 1,
            actions,
            answer,
            notes,
        }
    }

    /// Its first line: when it was, and of one in which `nothing` happened how many steps like it there were. What
    /// happened did so once, however many quiet steps stand behind it: told "65 moments alike" over one knock, the
    /// next one was no news (27 Dec).
    fn words(&self, nothing: bool) -> String {
        let (from, to) = (&self.when.0, &self.when.1);
        let at = match from.is_empty() {
            true => "Earlier".to_owned(),
            false => format!("At {from}"),
        };
        match self.times {
            1 => format!("{at}:"),
            // An act done over and over went on until its last.
            _ if !nothing && !self.actions.is_empty() && from != to => format!("{at}, until {to}:"),
            _ if !nothing => format!("{at}:"),
            times if from == to => format!("{at}, {times} moments alike:"),
            times => format!("{at}, {times} moments alike, the last at {to}:"),
        }
    }
}

impl Entry {
    /// The steps after its first, to which nothing new came but what the lamp's own acts came to.
    fn quiet(&self) -> String {
        let moments = match self.times - 1 {
            1 => "1 moment".to_owned(),
            times => format!("{times} moments"),
        };
        let last = match self.when.0 == self.when.1 {
            true => String::new(),
            false => format!(", the last at {}", self.when.1),
        };
        format!("then nothing new for {moments}{last}")
    }
}

/// A user message's content with pictures: its words, then each as an `image_url` part
/// (OpenAI's shape, which the relay passes on).
pub(crate) fn with_pictures(words: &str, urls: &[&str]) -> Value {
    let mut parts = vec![json!({"type": "text", "text": words})];
    parts.extend(
        urls.iter()
            .map(|url| json!({"type": "image_url", "image_url": {"url": url}})),
    );
    Value::Array(parts)
}

impl Conversation {
    pub fn new(opening: String) -> Self {
        Self {
            opening,
            summary: None,
            history: Vec::new(),
        }
    }

    fn system(&self) -> String {
        match &self.summary {
            Some(page) => format!("{}\n\n{}", self.opening, page.told()),
            None => self.opening.clone(),
        }
    }

    /// The request for a step: the opening with the day so far, `history` as what came and what the lamp
    /// did, then the newest entry with the last step's notes, and the whole new moment. None of its own
    /// records is sent back: the model writes again what it sees it wrote, a quiet step or an act alike
    /// (855 steps with one thought, then one act in 73 of 90; core-loop-m2's counts, 25 Dec, #12964).
    pub fn ask(&self, history: &[(String, String)], moment: &str) -> Ask {
        let mut messages = vec![json!({"role": "system", "content": self.system()})];
        // The entries before the newest stay as they are from step to step, in a message of their own:
        // the service needn't read them anew, nor the day's record keep them again.
        if let Some(((newest, _), before)) = history.split_last() {
            let before: Vec<&str> = before.iter().map(|(line, _)| line.as_str()).collect();
            if !before.is_empty() {
                let past = format!("Your time so far, oldest first:\n{}", before.join("\n"));
                messages.push(json!({"role": "user", "content": past}));
            }
            let mut last = newest.clone();
            let notes = self.newest().map_or("", |entry| entry.notes.trim());
            if !notes.is_empty() {
                let words = notes.replace('"', "'").replace(['\n', '\r'], " ");
                last.push_str(&format!("\nYour notes from your last step: \"{words}\""));
            }
            messages.push(json!({"role": "user", "content": last}));
        }
        messages.push(json!({"role": "user", "content": moment}));
        Ask {
            messages,
            what: "a step",
            ..Ask::default()
        }
    }

    /// The ask for `moment` with pictures: the moment's user message holds its words and then
    /// each picture as an `image_url` part. The history never holds one.
    pub fn ask_seeing(&self, history: &[(String, String)], moment: &str, images: &[&str]) -> Ask {
        let mut ask = self.ask(history, moment);
        if !images.is_empty()
            && let Some(last) = ask.messages.last_mut()
        {
            last["content"] = with_pictures(moment, images);
        }
        ask
    }

    /// Keeps a step. One to which nothing `new` had come but what its own acts came to, and which does
    /// what the newest entry did, is that entry going on: the entry stands for it too, with its record.
    pub fn keep(&mut self, step: Entry, new: bool) {
        if let Some(last) = self.history.last_mut()
            && !new
            && last.actions == step.actions
        {
            last.until_us = step.until_us;
            last.when.1 = step.when.1;
            last.times += 1;
            last.answer = step.answer;
            last.notes = step.notes;
            return;
        }
        self.history.push(step);
    }

    /// What the last step noted for the next one is told no more.
    fn lets_go_of_notes(&mut self) {
        if let Some(last) = self.history.last_mut() {
            last.notes.clear();
        }
    }

    /// The newest entry.
    pub fn newest(&self) -> Option<&Entry> {
        self.history.last()
    }

    /// Up to when the history tells what happened.
    fn until_us(&self) -> Option<u64> {
        self.history.last().map(|entry| entry.until_us)
    }

    pub fn exchanges(&self) -> usize {
        self.history.len()
    }

    pub fn summary(&self) -> Option<&str> {
        self.summary.as_ref().map(|page| page.text.as_str())
    }

    /// The request that writes the day so far from the entries `older`, the first of the history.
    pub fn summary_ask(&self, older: &[(String, String)]) -> Ask {
        let mut text = String::new();
        if let Some(page) = &self.summary {
            text.push_str(&page.told());
            text.push_str("\n\n");
        }
        for (line, answer) in older {
            text.push_str(line);
            text.push('\n');
            text.push_str(answer);
            text.push_str("\n\n");
        }
        Ask {
            messages: vec![
                json!({"role": "system", "content": SUMMARY_SYSTEM.trim_end()}),
                json!({"role": "user", "content": text}),
            ],
            what: "the day so far",
            ..Ask::default()
        }
    }

    /// The day so far, in place of the first `older` exchanges.
    pub fn swap(&mut self, summary: String, older: usize) {
        let older = older.min(self.history.len());
        let gone: Vec<Entry> = self.history.drain(..older).collect();
        let (first, last) = (gone.first(), gone.last());
        let had = self.summary.take();
        let from = had.as_ref().map(|page| page.from.clone());
        self.summary = Some(Page {
            text: summary,
            from: from
                .unwrap_or_else(|| first.map_or_else(String::new, |entry| entry.when.0.clone())),
            until: last.map_or_else(
                || had.map_or_else(String::new, |page| page.until),
                |entry| entry.when.1.clone(),
            ),
        });
    }
}

/// A call in flight: its answer comes on `answer`; aborting `task` drops the request.
pub(crate) struct Call {
    task: JoinHandle<()>,
    answer: oneshot::Receiver<Result<String, String>>,
    came: Arc<Mutex<Came>>,
}

/// When an answer's first words were there, and when its last, from the ask on, in ms: for the day's record. The whole took 1.8 s from a
/// computer and 2.4 to 3.1 on the lamp with the same texts and pictures, and nothing said where the rest went (29 Dec, #13080).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Came {
    pub first_ms: Option<u64>,
    pub last_ms: Option<u64>,
    /// How many letters had come by then: of one that was let go nothing else says whether it was long or slow.
    pub letters: u64,
    /// Its actions, where it was asked for them first and they are whole, and when that was.
    pub acts: Option<String>,
    pub acts_ms: Option<u64>,
}

impl Call {
    /// `within` is the most its first word may take. From then on only its length ends one that writes: the ask's own, or [`WRITES_MOST`].
    pub(crate) fn start(model: &Arc<dyn Model>, ask: Ask, within: Duration) -> Self {
        Self::start_since(model, ask, within, Instant::now())
    }

    /// [`Self::start`] for a step that `began` before it had its pictures ready: its first and last words are told from there on, as its whole
    /// time is, or the two can't be held against each other (dev.sh on #13165).
    fn start_since(model: &Arc<dyn Model>, mut ask: Ask, within: Duration, began: Instant) -> Self {
        ask.most.get_or_insert(WRITES_MOST);
        Self::asked(model, ask, Some(within), began)
    }

    /// [`Self::start`] with no clock on it: whoever asked lets it go once what it was asked for is
    /// over. A connection that has gone dead ends it all the same (`pai_mind::model`'s `NEXT_WITHIN`).
    pub(crate) fn as_long_as_it_takes(model: &Arc<dyn Model>, ask: Ask) -> Self {
        Self::asked(model, ask, None, Instant::now())
    }

    fn asked(model: &Arc<dyn Model>, ask: Ask, within: Option<Duration>, began: Instant) -> Self {
        let (tx, answer) = oneshot::channel();
        let model = Arc::clone(model);
        let came = Arc::<Mutex<Came>>::default();
        // From the ask on, as the step's own time: what this program does before the task has its turn comes before the first word, and
        // isn't told as something behind the last (Mood 2 on #13080).
        let when = (began, Arc::clone(&came));
        let task = tokio::spawn(async move {
            let _ = tx.send(whole(model, ask, within, when).await);
        });
        Self { task, answer, came }
    }

    /// When its first and its last words came.
    pub(crate) fn came(&self) -> Came {
        (self.came.lock())
            .map(|came| came.clone())
            .unwrap_or_default()
    }

    /// The answer once it has come.
    pub(crate) fn taken(&mut self) -> Option<Result<String, String>> {
        match self.answer.try_recv() {
            Ok(said) => Some(said),
            Err(oneshot::error::TryRecvError::Empty) => None,
            Err(oneshot::error::TryRecvError::Closed) => Some(Err("the call stopped".to_owned())),
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        // The request and its stream go with the task.
        self.task.abort();
    }
}

/// The model's whole text for `ask`, its first word `within` that time where one is given.
async fn whole(
    model: Arc<dyn Model>,
    ask: Ask,
    within: Option<Duration>,
    (began, came): (Instant, Arc<Mutex<Came>>),
) -> Result<String, String> {
    let mut pieces = model.ask(ask);
    let mut text = String::new();
    // From the ask on, and not from when its step began: the pictures are made ready before it.
    let by = within.map(|within| tokio::time::Instant::now() + within);
    loop {
        let piece = match by.filter(|_| text.is_empty()) {
            None => pieces.recv().await,
            Some(by) => match tokio::time::timeout_at(by, pieces.recv()).await {
                Ok(piece) => piece,
                Err(_) => return Err("no word in time".to_owned()),
            },
        };
        let Some(piece) = piece else {
            break;
        };
        match piece {
            Piece::Text(words) => {
                let ms = began.elapsed().as_millis() as u64;
                if let Ok(mut came) = came.lock() {
                    came.first_ms.get_or_insert(ms);
                    came.last_ms = Some(ms);
                    came.letters += words.chars().count() as u64;
                }
                text.push_str(&words);
                if let Ok(mut came) = came.lock()
                    && came.acts.is_none()
                    && let Some(acts) = record::acts_written(&text)
                {
                    came.acts = Some(acts.to_owned());
                    came.acts_ms = Some(ms);
                }
            }
            Piece::Calls(_) => {}
            Piece::Done => return Ok(text),
            Piece::Failed(why) => return Err(why),
            Piece::UsageLimit(_) => return Err(pai_mind::model::USAGE_LIMIT_WHY.to_owned()),
        }
    }
    Err("cut".to_owned())
}

struct Running {
    /// What had come of what was waited for, and how many of [`Stream::came_since`] it was told of; whose turn to it; and the world it was given.
    came: (CameOf, usize),
    turned: Vec<(String, Option<String>)>,
    world: Value,
    /// The places it was shown: when each picture was taken, and how the lamp stood.
    shown: Vec<(u64, Option<pai_msgs::head_settle::Pose>)>,
    /// The newest picture it was shown, small and grey ([`crate::another`]).
    grey: Option<Grey>,
    /// What was new as it began, where it is asked what it wants to do.
    asked_of: Option<u64>,
    /// Something other than their words began it ([`BESIDE_THEIR_WORDS`]).
    beside: bool,
    seen: crate::handover::Seen,
    /// The actual playback this step was told of, if any.
    rang_us: Option<u64>,
    id: u64,
    cause: Cause,
    cause_id: Option<String>,
    /// The ids of the lines this moment told: a talk may answer only one of them. The newest `whole` of them were numbered ([`Stream::lines_whole`]).
    line_ids: Vec<String>,
    whole: usize,
    at_us: u64,
    began: Instant,
    /// The time it was told it was, in words; and as [`Began`] has it.
    when: String,
    began_at: Option<Began>,
    /// It was asked for its actions first ([`ACTS_FIRST`]); and those that went out so, once they are written.
    acts_first: bool,
    early: Option<Vec<pai_msgs::ActRequest>>,
    /// The lines in it that were said to the lamp, as far as was known when it began.
    for_them: Vec<String>,
    /// What it began with, for the next if it is let go: the look before it, and whether something was to be looked at.
    before: (Option<(Who, bool)>, bool),
    /// How many of each buffer the moment took: the events and the lines.
    took: (usize, usize),
    /// The second readings it was told of.
    again: Vec<(u64, String, Reread)>,
    /// Whether the ask carried a picture.
    seeing: bool,
    /// Whether it was shown what it saw as it looked round ([`Round`]).
    round: bool,
    /// When the newest picture it carried was taken.
    seen_at_us: Option<u64>,
    /// That picture as it was sent, to ask where a thing it names is ([`Stream::find`]).
    newest: Option<(u64, String)>,
    /// The same picture small, how the lamp stood, and who was in view: what is kept of it once it is described ([`Described`]).
    small: Option<(u64, String, Option<pai_msgs::head_settle::Pose>)>,
    who: Who,
    /// Whether anybody was, also by their body alone.
    somebody: bool,
    /// The light it was told that it shows.
    light: Option<pai_msgs::Light>,
    /// Whose words it was told that the day's record may not have ([`Stream::withheld`]).
    withheld: Option<Withheld>,
    /// The visits in which the lamp had said nothing as it began: its first words may be a hello.
    visits: Vec<String>,
    /// The newest forget that all it was told from knows of.
    forgot_us: u64,
    /// Its rows in the day's record, if one is kept.
    about: Option<About>,
    call: Call,
}

impl Running {
    /// The picture it was shown, small, as a thing found in it is known by later.
    fn then(&self) -> Option<crate::find::Then> {
        let (_, url, pose) = self.small.as_ref()?;
        Some(crate::find::Then {
            url: Some(url.clone()),
            pose: *pose,
            who: self.who.clone(),
            somebody: self.somebody,
        })
    }
}

impl Running {
    /// Writes down how it ended, with all the model wrote ([`crate::day_rows`]).
    fn ended(&self, at_us: u64, how: &'static str, text: Option<&str>, why: Option<&str>) {
        if let Some(about) = &self.about {
            let took_ms = self.began.elapsed().as_millis() as u64;
            let came = self.call.came();
            crate::day_rows::came_back(about, at_us, (took_ms, came), how, text, why);
        }
    }

    /// Cut, for `why`: nothing of its answer is taken, nor was it whole.
    fn cut(self, why: &'static str) -> Out {
        self.ended(pai_mind::clock::now_us(), why, None, None);
        Out::Cut(self.id)
    }
}

/// A skill a step of its own asked for (`tasks/request`), until `pai-tasks` says something of it.
#[derive(Clone, Debug)]
struct Starting {
    ask: String,
    skill: String,
    at_us: u64,
}

/// Something a step asked its voice to say, until it is said or let go.
#[derive(Clone, Debug)]
struct Saying {
    ask: String,
    what: String,
    at_us: u64,
    /// Its first sound went ([`Fresh::began`]).
    began: bool,
}

/// An act as the stream keeps it.
#[derive(Clone, Debug)]
struct Act {
    did: Did,
    /// What the step that asked for it wrote (`talk: ask what the noise was`), if one of its own did.
    asked: Option<String>,
    /// How many times in a row: the first of them is when it was new.
    times: usize,
}

impl Act {
    /// As a moment tells it, without when.
    fn words(&self) -> String {
        self.line(0).words()
    }

    fn line(&self, at_us: u64) -> Line {
        // An act of the library's by its file's name, as it is asked for and as what the lamp does now is told.
        let named = &self.did.what;
        let named = named.strip_prefix("act.").unwrap_or(named);
        let what = self.asked.as_deref().unwrap_or(named);
        Line {
            at_us,
            came_us: at_us,
            what: format!("your act: {}", quoted(what)),
            came_to: vec![(self.did.went.replace('_', " "), self.times)],
        }
    }
}

/// Where a sentence of `words` ends, the last one's own end not among them.
fn sentence_ends(words: &str) -> impl Iterator<Item = usize> + '_ {
    let after = words.chars().skip(1);
    let marks = words.char_indices().zip(after);
    marks.filter_map(|((at, mark), next)| {
        let ends = match mark {
            '.' | '!' | '?' => next.is_whitespace(),
            '。' | '！' | '？' => true,
            _ => false,
        };
        ends.then_some(at + mark.len_utf8())
    })
}

/// The beginning and the end of an answer too long to be told whole ([`SAID_CHARS`]), and that there was more between;
/// none of one that fits. No longer than the room it has: the sentences that fit in each half of it, and of one too long
/// for its half as much as does. Told by its first characters alone, with no sign that there was more, a story that was
/// over looked broken off in the middle, and the thinking told its end once more
/// (`os/tools/brain-counts/long_story`, 27 Dec).
fn by_both_ends(words: &str) -> Option<String> {
    let words = words.trim();
    let half = SAID_CHARS / 2;
    let place = |chars: usize| words.char_indices().nth(chars).map(|(at, _)| at);
    // The room is passed, so both places are there.
    place(SAID_CHARS)?;
    let (first, last) = (place(half)?, place(words.chars().count() - half)?);
    let begins = sentence_ends(words).take_while(|at| *at <= first).last();
    let rest = |at: &usize| words[*at..].trim().chars().count();
    let ends = sentence_ends(words).find(|at| rest(at) <= half);
    let (begins, ends) = (begins.unwrap_or(first), ends.unwrap_or(last));
    Some(format!(
        "{} […] {}",
        quoted(words[..begins].trim()),
        quoted(words[ends..].trim())
    ))
}

struct Summarising {
    older: usize,
    call: Call,
}

/// What the skill question was last asked with: the facts that count for it, and the news it had heard of.
type Asked = Option<(String, std::collections::BTreeSet<String>)>;

/// Behind the moment of a step that somebody waits for: its opening stays the one the service knows, and what it does stands first. Its
/// actions were there 0.5 s after the ask where the whole record took 1.2, and on a busy morning 2; two readers liked them as well as
/// those it writes last (29 Dec, #13080; `os/tools/brain-counts/qwen/acts_first.py`, `thought_after.py`).
const ACTS_FIRST: &str = "They are waiting for you. This once write your actions first, as they stand in the record, and the twelve \
lines behind them.\n";

/// Behind the moment of a thought that begins because something has just happened: what it does about it stands first too, and what it waits for right behind, as that was the line
/// lost in 2 of 20 where it stood last of all. Its actions were there in 0.56 s in place of 1.37, and all 20 records whole; two readers who didn't know which was which liked them as
/// well (30 December, #13196, print 4533; `os/tools/brain-counts/qwen/acts_first.py`). One that looks up by itself or for an hour it named has nobody and nothing waiting.
const HAPPENED: [&str; 13] = [
    "event",
    "touch",
    "a talk",
    "a feeling",
    "a meal",
    "music",
    "looked",
    A_GLANCE,
    LOOKS_ON,
    "turned",
    "own",
    "a timer",
    "a part",
];
const HAPPENED_FIRST: &str = "Something has just happened. This once write your actions first, as they stand in the record, then the line \"waits for\", \
and the other eleven lines behind them.\n";

/// The temperature a step is asked at that only thinks ([`Stream::thinking_with`]). At the 0.3 of a reply to a person the same scene gave nearly the
/// same thought: 62 new ones in 100 steps, and 98 at this, every record whole and as much of what is there (our Qwen, 29 Dec,
/// #13080; `os/tools/brain-counts/qwen/a_new_thought.py`). A step that is
/// asked what it wants to do, and a question with a yes or a no, keep the reply's: warmer it wished 22 moves an hour, not 16.
pub const THOUGHT_TEMPERATURE: f64 = 1.0;

/// The stream's state between polls.
pub struct Stream {
    /// Asked each step that only thinks: the same model, at a thought's temperature ([`Self::thinking_with`]).
    thinks: Arc<dyn Model>,
    /// Asked all else: what it wants to do ([`Self::is_asked`]), whether what it waits for has happened, where a thing is, a page of what was.
    model: Arc<dyn Model>,
    conversation: Conversation,
    running: Option<Running>,
    summarising: Option<Summarising>,
    /// A summary come back, waiting for a quiet moment: its text and how many exchanges it holds.
    ready: Option<(String, usize)>,
    next_id: u64,
    /// This run's mark in every step's id.
    run: String,
    /// When the clock's next step is due; none before the first poll awake.
    due_us: Option<u64>,
    /// When the talk's model last answered ([`Fresh::model_answered`]).
    model_answered_us: Option<u64>,
    /// An event came while a step ran: the next step starts as soon as it ends.
    pending: bool,
    /// While nobody is with it.
    own_time: Option<OwnTime>,
    /// When it first took a moment in: what was said before, it may not know.
    first_us: Option<u64>,
    /// Whether it is asked what it wants to do ([`Stream::is_asked`]).
    weigh: crate::weigh::Weigh,
    /// Its eyes were shut, and it hasn't seen the room since from where it stands.
    unseen: bool,
    /// The routines due that it has been told of.
    due_before: Vec<String>,
    deeds: crate::weigh::Deeds,
    /// It has looked at the world once.
    looked: bool,
    /// Nobody was with it as its last step began. Whoever speaks from behind is somebody there from their first word on, so
    /// now is too late to ask whether it was alone.
    alone: bool,
    /// Alone, something happened that no step has told yet: the next one is that change's, and waits for no start of a
    /// skill's and no rest. After a failed step it waits its time, as a room's talk would ask a model that is down at each word.
    stirred: bool,
    /// Failed steps in a row, for [`failed_wait`].
    failures: u32,
    /// Steps that ended in rest (no action) since the last kept exchange: counted, not kept.
    /// All that has happened, each thing once, in the order it came to the stream.
    past: std::collections::VecDeque<Happening>,
    /// The newest talks cut short, by their ask, and how much of each was heard ([`Fresh::cut`]): told
    /// before the talk's line or after it.
    cut: std::collections::VecDeque<(String, u32)>,
    /// Of `events`, those a line heard says itself ([`Fresh::once`]).
    once: Vec<String>,
    /// The words of each act its own steps asked for, by the ask's id, for what came of it.
    asked: std::collections::VecDeque<(String, String)>,
    /// The skills its own steps asked for, of which nothing has been said yet.
    starting: Vec<Starting>,
    /// What its steps asked its voice to say that isn't said yet ([`Stream::not_said_yet`]).
    saying: Vec<Saying>,
    /// What its steps asked to look up that hasn't come back, with when ([`Stream::not_found_yet`]).
    looking: Vec<(u64, crate::lookup::Ask)>,
    /// The lines the talk looked something up for (`signals.looking`), the newest last.
    looked_for: Vec<String>,
    /// The lines that got one answer together ([`Fresh::together`]).
    together: Vec<Vec<String>>,
    /// What it keeps to say until somebody turns to it: the ask as its voice will have it. One, the
    /// newest: it is told it at every step, so a step that says another means that one.
    to_say: Option<pai_msgs::ActRequest>,
    /// Who was in view as it chose that: it is theirs.
    to_say_to: Who,
    /// Somebody turned to it before it knew whether that is for them.
    turned_first: bool,
    /// The talks its steps asked its voice for, each with who was in view, the newest last: one that found no room is kept.
    offered: std::collections::VecDeque<(pai_msgs::ActRequest, Who, u64)>,
    /// What found no room, as they were talking with each other or on the phone ([`Stream::kept_for_room`]). One, the newest.
    for_room: Option<ForRoom>,
    /// The runs of skills it picked whose end isn't told yet, each with whom it was for and when it was picked.
    skills_out: std::collections::VecDeque<(Fit, Who, u64, u64)>,
    /// The skills it picked whose run found no room, the longest waiting first ([`Stream::skill_for_room`]): each has its own place.
    skills_wait: Vec<SkillForRoom>,
    /// See [`Self::goes_on_wishing`].
    wished_before: Vec<pai_msgs::MindWish>,
    /// The kinds it has told them of that are so still: said once, it is said until it clears ([`Self::clears`]).
    said_of: Vec<pai_msgs::MindSaid>,
    /// The last of them that has begun, and when somebody had last spoken by then: another one waits until somebody has spoken since.
    began_in: Option<(String, Option<u64>)>,
    /// The longest quiet in which there was held to be no room yet for what it has to say. Whoever wasn't through after that isn't
    /// after a shorter one either. Of none once that is said or let go.
    not_in_us: u64,
    /// The last words said when it was held so the last time: until somebody speaks again it is the same silence.
    no_room_since: Option<u64>,
    /// The newest thing that ends it ([`Fresh::over`]).
    over: Option<Over>,
    /// The newest stop or mute ([`Fresh::hushed`]).
    hushed: Option<Over>,
    /// The `note`s its own published steps wrote, with when, oldest first.
    notes: std::collections::VecDeque<(u64, String)>,
    /// When the last whole step ended: a moment with nothing new says how long ago.
    last_whole_us: Option<u64>,
    /// How far it has come in the world's list ([`crate::list`]).
    list: crate::list::Taken,
    /// What the last whole step that was shown a picture said it saw (its `seeing` answer): told
    /// beside a new picture, so the stream can tell what in it is new (the PM's 21:18 on #12464,
    /// item 1), and said with a step shown none (contract 0.123). With when that picture was taken.
    last_seeing: Option<pai_msgs::MindNotice>,
    /// See [`Self::stands_there`].
    stands_there: Vec<(&'static str, String)>,
    /// Who was there for the step just before, if that one looked: who its picture could tell apart, and whether anybody was in view.
    last_look: Option<(Who, bool)>,
    /// The picture its newest words on what it sees were first said of ([`Described`]).
    described: Option<Described>,
    /// The newest step's awareness that said anything, and when that step began.
    last_aware: Option<pai_msgs::MindNotice>,
    /// How the people in the last picture it was shown seemed to it: a step's `people` answer.
    last_people: Option<pai_msgs::MindNotice>,
    /// Why its newest steps that asked for an act did, oldest first (`mind/state`'s `chose`).
    chose: std::collections::VecDeque<pai_msgs::MindReason>,
    /// The newest step that was told of words the record may not have.
    last_withheld: Option<pai_msgs::MindWithheld>,
    /// The feeling its steps name, and when the first of them began: told in every moment and said
    /// with every step (contract 0.116). None while calm.
    felt: Option<pai_msgs::StepFelt>,
    /// When it last forgot: a feeling that began before then isn't taken up again from the world.
    forgot_us: u64,
    /// What its steps attend to, from the step that named it, and which one in its own words
    /// (contract 0.143). None until a step names one.
    attends: Option<(pai_msgs::ThoughtAttends, Option<String>)>,
    /// The thing it attends to as it was first found, while it goes on with it: which one was meant ([`crate::find::First`]).
    first_found: Option<crate::find::First>,
    /// The pictures the things it attends to were looked for in, by their names ([`crate::find::AskedIn`]).
    asked_in: crate::find::AskedIn,
    /// Whether its head could go to a thing just now ([`View::has_its_head`]).
    has_its_head: bool,
    /// How many questions in a row where it is brought no answer, and when the last of them ended.
    no_place: Option<(u32, u64)>,
    /// How often in a row it was asked by itself with no picture to hold a newer one against, and when last ([`Self::keeps_in_sight`]).
    unheld: Option<(u32, u64)>,
    /// When the picture was taken by which the thing was last kept in sight ([`Self::keeps_in_sight`]).
    in_sight_us: u64,
    /// What it attended to before that, oldest first: what, and for how long. Told in every moment,
    /// so it knows how its attention went and how long it has stayed.
    attended: std::collections::VecDeque<(String, u64)>,
    /// Where the thing it attends to is, being asked ([`Self::find`]).
    finding: Option<crate::find::Finding>,
    /// Whether that is the first question about a thing it has just named.
    names_anew: bool,
    /// Whether its head is still on the way ([`crate::turning`]).
    turning: crate::turning::Turning,
    /// Since when a thought of the clock's waits for that; and those that did.
    held: Option<u64>,
    waits: crate::turning::Waits,
    /// The model asked whether a skill fits: its own, thinking first ([`Self::picking_with`]).
    picks: Arc<dyn Model>,
    /// The skills that are on, and what memory gives of the day, told beside them.
    skills: (Vec<crate::fits::Skill>, String),
    /// The start of `pai-skills` last heard of ([`Self::skills_run`]).
    skills_run: String,
    /// Last request for each page, separate from what the agent actually did.
    asked_skill: std::collections::HashMap<String, crate::fits::Request>,
    /// Whether one of them fits, being asked ([`Self::fits`]), with what it was told that the day's
    /// record may not have, the newest forget it knows of, and its rows there.
    fitting: Option<Asking>,
    /// Who of those in view has come to the lamp ([`Self::sees_who_came`]): the name of their visit, and each id their face has had.
    came: Vec<String>,
    /// Each of their visits in this stay, and who they are once that is known. They are in it also while no picture shows them: somebody
    /// was gone and back within three seconds again and again in an afternoon in an office, and each time was asked anew. That they
    /// have left is an event of its own.
    stay: std::collections::BTreeMap<String, Option<String>>,
    /// Most people seen together at a thought or a face arrival during this stay. Tracks and visits can change when a head turns.
    /// And when as many were last in view ([`TOGETHER_US`]).
    most_together: (usize, u64),
    /// Whose faces were seen since nobody was here ([`Self::another_has_come`]).
    faces: Faces,
    /// Since when more are on the list of who had turned to it than were seen together ([`Self::still_together`]).
    told_too_many_us: Option<u64>,
    /// What a face did that hasn't, when it came in and as it was told: it is told, and is no news to the skill question.
    across: Vec<(u64, String)>,
    /// What happened and is nothing new to weigh by itself ([`Fresh::slight`]), for as long as it is told of.
    slight: Vec<(u64, String)>,
    /// The facts it was last asked with, and how many times it was asked.
    fitted: (Asked, u64),
    /// A thought has come whole since then, or somebody has said something that wasn't for the lamp ([`Self::fits`]).
    fit_owed: bool,
    /// Which kinds of its skills a fact of the world tells of now ([`crate::fits::Skill::tells_of`]).
    facts_tell: std::collections::BTreeSet<(String, String)>,
    /// Somebody has said something to somebody else, and they haven't stopped yet: then it is owed.
    fit_rests: bool,
    /// How many of these questions failed one after another, and when the last did.
    fit_failed: (u32, u64),
    /// Those facts, and the skills picked while nothing else was so: each has one turn in a moment. What is [slight](Self::is_slight) begins none.
    had: (Asked, Vec<String>),
    /// When the last of each question beside the steps was asked: whether a skill fits, and what somebody waits for.
    fits_asked_us: Option<u64>,
    once_asked_us: Option<u64>,
    /// Whether something has happened that it waits for, being asked ([`Self::once`]).
    waiting: Option<OnceAsking>,
    /// The facts it was last asked that with, and how many times it was asked.
    waited: (String, u64),
    /// What its voice was asked to say of it.
    once_said: Vec<OnceSaid>,
    /// That question got no answer: it is asked again once the model has answered a step.
    once_missed: bool,
    /// How many of these in a row got none, and when the last of them ended.
    once_failed: (u32, u64),
    /// The skills it picked and did, and what they did then.
    taken: crate::taken::Taken,
    /// When words were last heard in the room or said by the lamp, or the stream began: a long
    /// quiet is told in words.
    words_us: Option<u64>,
    /// When the stream began to listen: a quiet in which nobody was heard began then.
    listens_us: Option<u64>,
    /// When each line was heard or being said ([`crate::voices`]), and when each that had words was whole.
    voices: crate::voices::Voices,
    worded: crate::voices::Voices,
    /// When the lamp's own words were last said: known also once the page of the day has them.
    spoke_us: Option<u64>,
    /// When its voice was last out. A skill's line and a timer's are told as they begin, and may last for seven seconds more.
    voice_us: Option<u64>,
    /// Whether those words were its own ([`Said::own`]).
    spoke_own: bool,
    /// The scheduled call that nobody has answered, as this look has it ([`Stream::unanswered`]): a sleeper hasn't been told.
    unanswered_call: Option<u64>,
    /// The latest scheduled call a step has asked to repeat. A step that
    /// chooses to wait leaves the same observation for the next one.
    called_again_us: u64,
    /// When a line with words was last heard, so the stream knows whether it spoke last. Whether one of them
    /// answered it is another thing ([`Stream::no_answer_since`]).
    heard_us: Option<u64>,
    /// Since when it can't think, and whether for want of the world: else it can't reach its model.
    gap: Option<(u64, bool)>,
    /// Since when its eyes and ears are shut on purpose, and when they opened last: nobody knows what was said or done in between.
    shut_us: Option<u64>,
    opened_us: Option<u64>,
    /// The history's length when a summary last failed: tried again only once it grows.
    summary_failed_at: Option<usize>,
    /// Since the last whole step, each with when it came.
    pub(crate) events: Vec<(u64, String)>,
    lines: Vec<(u64, String)>,
    line_ids: Vec<String>,
    /// The lines of theirs after which they left there what the lamp asked, as memory says it ([`Self::they_left`]).
    left: std::collections::BTreeSet<String>,
    /// When the newest of them was called so: what a step begun by then notes for the next one may still be about it.
    left_at_us: Option<u64>,
    /// `pai-call`'s newest word on each line, of the newest [`MOST_KEPT`]: it may come before the line
    /// itself, or while the line waits for its step.
    called: Vec<(String, pai_msgs::Called)>,
    said_to: Vec<(String, pai_msgs::SaidTo)>,
    /// Said turned to the lamp, and whom they were for isn't settled yet ([`Fresh::faced_lines`]).
    faced_lines: Vec<String>,
    /// Last world entry read for an addressee. Numbers grow across world restarts.
    said_to_through: Option<u64>,
    /// The same of each line that has happened ([`Self::past`]), and whether it told the lamp to stop or to wait, for as long as the line is told of. By the newest
    /// [`MOST_KEPT`] alone the 49th sentence made the oldest one a line that nobody knew the hearer of, and it was news again (Reviewer 5 on #13196, 30 Dec).
    whom: std::collections::HashMap<String, (Option<pai_msgs::SaidTo>, bool)>,
    /// The person's own light as it last showed: the lamp's glow may lie over it now.
    persons_light: Option<pai_msgs::WorldLight>,
    /// The last time somebody looked up: since when their head had been down, and for how many whole
    /// minutes (in microseconds). Kept through a glance down again, so many glances are at most one change a minute.
    looked_up: Option<(u64, u64)>,
    /// Since when the air is over what a skill asks for.
    air_over: crate::needed::Over,
    /// The skills whose own numbers are all so, and how often one of them came to be.
    met: (Vec<String>, u64),
    /// The lines a step was told of whose words are others now ([`Again`]), each with when that came and
    /// its words: told in the next moment.
    again: Vec<(u64, String, Reread)>,
    /// The lines with other words than they were judged by: that they called it by its name was said of the first.
    reworded: Vec<String>,
    /// Lines whose words one of two readers alone had (contract 0.577).
    doubted: Vec<String>,
    /// The lines that open with the lamp's own name, as `call/verdict` said ([`Fresh::named`]).
    named: Vec<String>,
    /// What became of lines said to the lamp, by their ids ([`Fresh::answered`]).
    answered: Vec<(String, Became)>,
    /// The camera's newest pictures, oldest first, at most [`Self::pictures`] of them: what the
    /// next moment may show.
    recent: std::collections::VecDeque<Frame>,
    /// What it saw to the sides as it looked round, until a thought was shown it.
    round: Option<Round>,
    /// When its newest try to look got no answer; none once a picture came, or the camera said it has none.
    look_failed_us: Option<u64>,
    /// Whether who polls it fetches the larger one of a moment's newest picture ([`Self::wants_larger`]).
    fetches_larger: bool,
    /// The larger one a moment that is due waits for.
    larger: Option<Larger>,
    /// How many a moment shows when something moves or someone speaks.
    pictures: usize,
    /// Until when the stream asks without pictures, the route having refused one.
    pictures_off_until_us: Option<u64>,
    /// How many steps the route refused for their picture, since the start.
    images_refused: u64,
    /// A thought begins only when something is new since the last one, and never by the clock ([`Self::what_is_new`]).
    only_new: bool,
    /// None before the first, and once one has failed: what it had is new still.
    thought_of: Option<ThoughtOf>,
    /// It asks its model only for what is always waited for and what a thought said it waits for ([`Self::what_it_waited_for`]).
    only_waited: bool,
    /// Until when it gathered what happened, since the last whole thought began ([`Began::alone_us`]).
    gathered_us: Option<u64>,
    /// What its thoughts wait for, and what of that has come since.
    waits_for: WaitsFor,
    came_since: Vec<On>,
    /// A hand was on it, as last told then, and no thought has begun since it was off.
    touch_waits: Option<u64>,
    /// The hand that a thought has begun for.
    touch_told: Option<Contact>,
    /// Who a whole thought was told had turned to it since somebody arrived ([`turns_anew`]).
    turned_told: Vec<(String, Option<String>)>,
    /// Whoever has turned to it anew since the last thought began. A look at it lasts a second, and one while a thought ran began none: the next came up to 83 s later
    /// (Builder 2b and tests-9674 on #13392, 1 January).
    turned_waits: Vec<(String, Option<String>)>,
    /// An event that begins a thought ([`crate::weigh::always`]) has come since.
    event_waits: bool,
    /// When the slide was opened, until a picture from after that was thought about: "it is open" by itself began one before there was anything to see (Radio on #13196, 30 December).
    opened_slide_us: Option<u64>,
    /// A thought was told since the start that it hears, understands and speaks ([`is_ready`]). Once: that it hears again after it was muted has an event of its own.
    was_ready: bool,
    /// So is that a look it had asked for has ended ([`is_a_look`]): what it wanted to see is there now.
    look_waits: Option<u64>,
    /// The steps that began by that. What these look at is told with the next: a lamp that looks round an empty room would think on without an end.
    by_a_look: Vec<String>,
    /// So is that it sees a place it has no older picture of.
    place_waits: Option<Option<pai_msgs::head_settle::Pose>>,
    own_moves: Vec<OwnMove>,
    /// The places that thoughts were shown, by when their newest picture was taken: what one has seen needs no second.
    shown_places: Vec<(u64, Option<pai_msgs::head_settle::Pose>)>,
    /// What looks without an older picture saw ([`Fresh::met`]), while only the thought under way was shown that place.
    saw_there: Vec<(u64, Option<pai_msgs::head_settle::Pose>, String)>,
    /// So is what somebody was seen to do ([`crate::weigh::Deeds::done_since`]).
    deed_waits: Option<&'static str>,
    /// Somebody looked at it, and that begins a thought; and somebody looks at it still, which does in any case.
    glance_waits: bool,
    looks_on: bool,
    /// Whose look that was; and of the thoughts begun so since one had begun otherwise, be it by its own wish to look up, whose looks those were. Until then whoever of them looks at it again is told with
    /// the next: 51 of 66 thoughts in half an hour of four who talk had been begun by a face, and were about the face and not what was said (the PM on #13392, 1 January). Each one's first is their own:
    /// by "somebody has looked" alone whoever sat there and waited was passed over for the newcomer's look half a minute before, 3 of 3 (Echo there).
    /// Somebody who works in silence and looks over after half an hour is answered again, as it has looked up by itself since (Quiet 2 there).
    glancing: Turned,
    glanced: Turned,
    /// Who was answered as they looked on, the newest last; and by their visits, whose newest look at it began a thought, as then whoever looks on by that one has been answered.
    waited_before: Vec<WaitedBefore>,
    look_began: Vec<String>,
    /// How often somebody has looked at it since, when that began, and when the last was.
    glances: Option<(u32, u64, u64)>,
    /// How often somebody still looked as it looked at them once more, and that began none.
    went_on: u32,
    /// Its small acts, and the question for one of them ([`crate::small`]).
    small: crate::small::Small,
    small_asking: Option<SmallAsking>,
    /// Its eyes found something since it was last asked that, and that began no thought.
    small_waits: bool,
    /// It has done something of its own since the last thought ended: that thought, or one small thing. Nobody asks for more until the next has ended.
    has_done: bool,
    small_n: u64,
    in_between: InBetween,
    /// What the last looks wrote of what somebody does, and the question whether they are still at it ([`crate::still`]).
    doing: Vec<(u64, String)>,
    still_asking: Option<StillAsking>,
    /// The newest such line that couldn't be asked about yet.
    still_waits: Option<(u64, String)>,
    /// The last such question got no answer: the next waits until the same model has answered a look.
    still_failed: bool,
    still_n: u64,
    /// The last thought began because it got dark or light. Until something else has begun one, the next turn is told with the next: a film in a dark room turns it every few seconds, and
    /// each had begun one, 47 in ten minutes (Quiet on #13392, 1 January).
    by_the_light: bool,
    /// So is that a talk with it was over.
    talk_waits: bool,
    /// Lines said on the phone, or to each other in a room that isn't quiet, have been heard, and that isn't over yet ([`Self::they_stopped`]).
    on_the_phone: bool,
    /// To whom their newest words were said, as far as it is known: on the phone, to somebody here, a pet or themselves.
    newest_to: Option<pai_msgs::SaidTo>,
    they_talk: bool,
    /// When a line of theirs was last judged, and whether only a radio has been heard for a while since ([`RADIO_ALONE_US`]).
    theirs_us: u64,
    radio_alone: bool,
    /// When a talk was last over.
    talk_over_us: u64,
    /// Which those were ([`Fresh::begun_by`]).
    begun_by: Vec<String>,
    /// So has something its second look found ([`Fresh::finds`]).
    find_waits: bool,
    /// Somebody has come or gone of whom the eyes know too ([`Fresh::passes`]).
    pass_waits: bool,
    /// The same of a thing ([`Fresh::things`]).
    thing_waits: bool,
    /// One that wasn't here before is among them, or one gone or moved that the room's memory saw too.
    first_waits: bool,
    /// The same of somebody who may have come or gone ([`Fresh::perhaps`]).
    perhaps_waits: bool,
    /// So has something to weigh that comes with no event: what somebody was seen to do ([`crate::weigh::Deeds`]), the room as its eyes open, or the word
    /// on a line that a thought was told before anybody knew whom it was for.
    weigh_waits: bool,
    /// How many things came to it that it had asked for or done: an act that ended, words of its own, an answer looked up.
    own: u64,
    /// How many of these came to nothing or broke off, or were an answer it had looked up.
    broke: u64,
    /// What the camera shows, held against what the last thought was shown.
    views: Pictures,
    /// What was new, for each thought begun since the counts were last taken.
    news: std::collections::BTreeMap<&'static str, u64>,
    /// Steps begun, and how many of them carried a picture, since the counts were last taken.
    seen_counts: (u64, u64),
    /// How many were let go past [`MOST_KEPT`] since the last whole step.
    let_go: usize,
    /// The newest change's id since the last whole step.
    cause_id: Option<String>,
    /// What the newest change was of, by its event: the line, where somebody turned to it said one. Never a voice that only stirred it.
    faced: Option<String>,
    /// Something has happened since the last step began that isn't only words to it ([`Fresh::to_look_at`]).
    to_look_at: bool,
    /// The day's record of what each step was given and answered, with the model's name.
    record: Option<(DayRecord, String)>,
    /// The steps are told of a line of self-harm (contract 0.121), or may be: their rows have ids and
    /// times and no words, and each says so on `thought/step` ([`Stream::free_words`]).
    withheld: Option<Withheld>,
    /// The conversation is a fresh one since then: lines, notes and kept moments from before it are
    /// still told.
    carried_us: Option<u64>,
    /// When it was last polled: nothing it is told of before a fresh conversation is newer.
    polled_us: u64,
}

/// A question whether a skill fits, under way.
struct Asking {
    seen: crate::handover::Seen,
    fitting: crate::fits::Fitting,
    began: Instant,
    asked_us: u64,
    /// When what happened in the room happened, of all it was told.
    events: Vec<u64>,
    /// The moment it was asked for ([`Stream::changed`]).
    moment: String,
    /// The skills it was asked about, each with its kinds ([`kinds_of`]).
    offered: std::collections::BTreeSet<(String, String)>,
    withheld: Option<Withheld>,
    forgot_us: u64,
    about: Option<About>,
    /// The skill it picked, until nobody is in the middle of a line.
    picked: Option<Box<crate::fits::Pick>>,
}

/// The runs of its own skills that the list doesn't have yet, by name ([`Stream::own_run`]).
type OwnRuns = std::collections::BTreeMap<String, (u64, bool)>;

/// How long ago a skill was last done or, under way, begun.
fn since_us(own: &OwnRuns, skill: &crate::fits::Skill, view: &View) -> Option<u64> {
    let own = own.get(&skill.name).map(|(ago, _)| *ago);
    own.or_else(|| did_us(skill, view))
}

/// Each of `skills` with each of its kinds, and one without any by its name alone.
fn kinds_of(skills: &[crate::fits::Skill]) -> std::collections::BTreeSet<(String, String)> {
    let kinds = |skill: &crate::fits::Skill| {
        let kinds = skill.steps.iter().cloned().chain([String::new()]);
        kinds
            .map(|kind| (skill.name.clone(), kind))
            .collect::<Vec<_>>()
    };
    skills.iter().flat_map(kinds).collect()
}

/// Whether somebody is saying a line, or has said one that isn't read yet: `pai-hear` tells a line's end first, and
/// whether it had words once it is read. Whose line it is nobody knows by then, so it is any voice's, a television's
/// too. One the hearing knows to go on beside the person who spoke to the lamp (`goes_on`) isn't waited for.
fn line_under_way(world: &serde_json::Value) -> bool {
    let signals = &world["signals"];
    let turn = match &signals["turn"] {
        none if none.is_null() => &world["turn"],
        turn => turn,
    };
    match turn["state"].as_str() {
        Some("speaking" | "pausing" | "resumed") => true,
        Some("ended") if signals["turn"].is_object() => {
            turn["words"].is_null() || turn["words"] == true && signals["line"].is_object()
        }
        _ => false,
    }
}

/// What it had to say while others were talking: kept as it chose it, and its voice finds the words once there is room.
struct ForRoom {
    say: pai_msgs::ActRequest,
    to: Who,
    /// How often its voice has been asked for it again: each time under an id of its own.
    again: u32,
    /// A step has ended since: what there is to weigh is another moment's.
    stepped: bool,
    /// Somebody spoke before it was said: it has its turn right behind the answer.
    gave_way: bool,
    /// As for [`SkillForRoom`].
    there: bool,
}

impl ForRoom {
    fn chosen_us(&self) -> u64 {
        let chosen = self.say.action.args.get(pai_msgs::MindTalk::CHOSEN_US);
        chosen.and_then(Value::as_u64).unwrap_or(self.say.at_us)
    }
}

/// A skill whose run said nothing, as others were talking: kept as it was picked, and begun once there is room.
struct SkillForRoom {
    fit: Fit,
    to: Who,
    /// When it was picked, however often its run was asked for since.
    chosen_us: u64,
    /// A step has ended since, as for [`ForRoom`].
    stepped: bool,
    /// Somebody has been here since it is kept: only then can they have gone. In 16 of 19 cases of an hour among people nobody was here already, by a lamp that
    /// heard them and saw no face, and the same remark was let go at the next look and thought of anew (#13331, 31 December).
    there: bool,
}

/// Something to be done once that its voice was asked for.
struct OnceSaid {
    back: pai_msgs::memory_asked::TakeBack,
    ask: String,
    /// None until the words have ended.
    end: Option<Told>,
    /// From when on the question had looked: should nobody have been there to hear it, the next one looks from there again.
    from_us: Option<u64>,
    /// The local time at which nobody was there to hear it.
    to_nobody: Option<String>,
}

/// How words that somebody had asked for came to their end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    Heard,
    /// They weren't said whole.
    Unheard,
    /// They were, and nobody was here. It was taken off memory's list all the same, and whoever had asked for it never heard of it (Reviewer 5 on #13270, 31 December).
    ToNobody,
}

/// What went on between its thoughts since last asked: for the journal, counts alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InBetween {
    /// Somebody looked at it, and that began no thought.
    pub glances: u32,
    /// Somebody still looked as it looked at them once more, and that began none: while others talked, so that they only listened; and as the look they still look by had been answered already.
    pub listened: u32,
    pub looked_on: u32,
    /// It was asked for a small thing of its own, and did one.
    pub asked: u32,
    pub did: u32,
    /// Whether they are still at what they were at was asked, and was no longer so.
    pub still_asked: u32,
    pub stopped: u32,
}

/// The question whether somebody is still at it, under way.
struct StillAsking {
    call: Call,
    began: Instant,
    /// The look's line it is asked of, and when.
    of: (u64, String),
    about: Option<About>,
}

/// The question for one small thing of its own, under way.
struct SmallAsking {
    call: Call,
    n: u64,
    began: Instant,
    withheld: Option<Withheld>,
    forgot_us: u64,
    about: Option<About>,
}

/// A question whether something has happened that it waits for, under way.
struct OnceAsking {
    call: Call,
    n: u64,
    began: Instant,
    asked_us: u64,
    /// When the one before it was asked: what has happened is told from there on.
    from_us: Option<u64>,
    of: Vec<crate::once::Once>,
    withheld: Option<Withheld>,
    forgot_us: u64,
    about: Option<About>,
}

/// Whether what would begin a thought is only a laugh or a bang somewhere ([`Fresh::begun_by`]).
fn only_heard(begun_by: &[String]) -> bool {
    let heard = |by: &String| ["laughed", "sudden_sound"].contains(&by.as_str());
    !begun_by.is_empty() && begun_by.iter().all(heard)
}

/// Lets the oldest go past [`MOST_KEPT`], and says how many, so a running step's count of what
/// it took moves with them.
fn keep_newest<T>(items: &mut Vec<T>, most: usize) -> usize {
    let over = items.len().saturating_sub(most);
    items.drain(..over);
    over
}

/// The lines heard, as [`told`]; more than one are numbered, so the model can say which of them were
/// for it ([`Listened::ForMe`]).
fn told_lines(lines: &[(u64, String)], now_us: u64, most: usize) -> String {
    if lines.len() < 2 {
        return told(lines, now_us);
    }
    let from = lines.len().saturating_sub(most);
    let numbered: Vec<(u64, String)> = (lines[from..].iter().enumerate())
        .map(|(n, (at_us, line))| (*at_us, format!("{}: {line}", n + 1)))
        .collect();
    let told = rows(&numbered, now_us);
    match from {
        0 => told,
        from => format!("  ({from} earlier, told below)\n{told}"),
    }
}

/// What came, one a line, each with how long ago.
fn told(items: &[(u64, String)], now_us: u64) -> String {
    let from = items.len().saturating_sub(MOST_PER_MOMENT);
    let rows = rows(&items[from..], now_us);
    match from {
        0 => rows,
        from => format!("  ({from} earlier, not told)\n{rows}"),
    }
}

/// Each with how long ago it was.
fn rows(items: &[(u64, String)], now_us: u64) -> String {
    let row = |(at_us, item): &(u64, String)| {
        let when = ago(now_us.saturating_sub(*at_us));
        format!("  - {when}: {item}\n")
    };
    items.iter().map(row).collect()
}

impl Stream {
    pub fn new(model: Arc<dyn Model>, opening: String) -> Self {
        Self {
            picks: Arc::clone(&model),
            thinks: Arc::clone(&model),
            model,
            conversation: Conversation::new(opening),
            running: None,
            summarising: None,
            ready: None,
            next_id: 1,
            run: String::new(),
            due_us: None,
            model_answered_us: None,
            pending: false,
            own_time: None,
            first_us: None,
            weigh: {
                let mut weigh = crate::weigh::Weigh::default();
                weigh.comes();
                weigh
            },
            unseen: false,
            due_before: Vec::new(),
            deeds: crate::weigh::Deeds::default(),
            looked: false,
            alone: false,
            stirred: false,
            failures: 0,
            past: std::collections::VecDeque::new(),
            cut: std::collections::VecDeque::new(),
            notes: std::collections::VecDeque::new(),
            last_whole_us: None,
            list: crate::list::Taken::default(),
            last_seeing: None,
            stands_there: Vec::new(),
            last_look: None,
            described: None,
            last_aware: None,
            last_people: None,
            chose: Default::default(),
            last_withheld: None,
            felt: None,
            forgot_us: 0,
            attends: None,
            first_found: None,
            asked_in: crate::find::AskedIn::default(),
            has_its_head: true,
            no_place: None,
            unheld: None,
            in_sight_us: 0,
            attended: std::collections::VecDeque::new(),
            finding: None,
            names_anew: false,
            turning: crate::turning::Turning::default(),
            held: None,
            waits: crate::turning::Waits::default(),
            skills: (Vec::new(), String::new()),
            skills_run: String::new(),
            asked_skill: std::collections::HashMap::new(),
            fitting: None,
            came: Vec::new(),
            stay: std::collections::BTreeMap::new(),
            most_together: (0, 0),
            faces: Faces::default(),
            told_too_many_us: None,
            across: Vec::new(),
            slight: Vec::new(),
            fitted: (None, 0),
            fit_owed: false,
            facts_tell: std::collections::BTreeSet::new(),
            fit_rests: false,
            fit_failed: (0, 0),
            had: (None, Vec::new()),
            fits_asked_us: None,
            once_asked_us: None,
            waiting: None,
            waited: (String::new(), 0),
            once_said: Vec::new(),
            once_missed: false,
            once_failed: (0, 0),
            taken: crate::taken::Taken::default(),
            recent: std::collections::VecDeque::new(),
            round: None,
            fetches_larger: false,
            larger: None,
            look_failed_us: None,
            words_us: None,
            listens_us: None,
            voices: Default::default(),
            worded: Default::default(),
            spoke_us: None,
            voice_us: None,
            spoke_own: false,
            unanswered_call: None,
            called_again_us: 0,
            heard_us: None,
            once: Vec::new(),
            asked: std::collections::VecDeque::new(),
            starting: Vec::new(),
            saying: Vec::new(),
            looking: Vec::new(),
            looked_for: Vec::new(),
            together: Vec::new(),
            to_say: None,
            to_say_to: Who::default(),
            turned_first: false,
            offered: std::collections::VecDeque::new(),
            for_room: None,
            skills_out: std::collections::VecDeque::new(),
            skills_wait: Vec::new(),
            wished_before: Vec::new(),
            said_of: Vec::new(),
            began_in: None,
            not_in_us: 0,
            no_room_since: None,
            over: None,
            hushed: None,
            gap: None,
            shut_us: None,
            opened_us: None,
            summary_failed_at: None,
            events: Vec::new(),
            lines: Vec::new(),
            line_ids: Vec::new(),
            left: std::collections::BTreeSet::new(),
            left_at_us: None,
            called: Vec::new(),
            said_to: Vec::new(),
            faced_lines: Vec::new(),
            said_to_through: None,
            whom: std::collections::HashMap::new(),
            persons_light: None,
            looked_up: None,
            air_over: Default::default(),
            met: Default::default(),
            named: Vec::new(),
            answered: Vec::new(),
            again: Vec::new(),
            reworded: Vec::new(),
            doubted: Vec::new(),
            pictures: PICTURES_SHOWN,
            pictures_off_until_us: None,
            images_refused: 0,
            only_new: false,
            thought_of: None,
            only_waited: false,
            gathered_us: None,
            waits_for: WaitsFor::default(),
            came_since: Vec::new(),
            touch_waits: None,
            touch_told: None,
            turned_told: Vec::new(),
            turned_waits: Vec::new(),
            event_waits: false,
            glance_waits: false,
            looks_on: false,
            glancing: Turned::new(),
            glanced: Turned::new(),
            waited_before: Vec::new(),
            look_began: Vec::new(),
            glances: None,
            went_on: 0,
            small: crate::small::Small::default(),
            small_asking: None,
            small_waits: false,
            has_done: true,
            small_n: 0,
            in_between: InBetween::default(),
            doing: Vec::new(),
            still_asking: None,
            still_waits: None,
            still_failed: false,
            still_n: 0,
            talk_waits: false,
            deed_waits: None,
            by_the_light: false,
            opened_slide_us: None,
            was_ready: false,
            look_waits: None,
            by_a_look: Vec::new(),
            place_waits: None,
            own_moves: Vec::new(),
            shown_places: Vec::new(),
            saw_there: Vec::new(),
            on_the_phone: false,
            newest_to: None,
            they_talk: false,
            theirs_us: 0,
            radio_alone: false,
            talk_over_us: 0,
            begun_by: Vec::new(),
            find_waits: false,
            pass_waits: false,
            thing_waits: false,
            first_waits: false,
            perhaps_waits: false,
            weigh_waits: false,
            own: 0,
            broke: 0,
            views: Pictures::default(),
            news: std::collections::BTreeMap::new(),
            seen_counts: (0, 0),
            let_go: 0,
            cause_id: None,
            to_look_at: false,
            faced: None,
            record: None,
            withheld: None,
            carried_us: None,
            polled_us: 0,
        }
    }

    /// The judgment stays with the line, even if its words are read again.
    fn addressed_to(&self, id: &str) -> Option<&'static str> {
        use pai_msgs::SaidTo;
        // It opens nothing, and by that alone reads like a line for somebody else.
        if self.asked_to_be_quiet(id) {
            return Some("said to you, to stop or to wait");
        }
        Some(match self.whom(id)? {
            SaidTo::Person => "said to somebody else",
            SaidTo::Phone => "said on the phone",
            SaidTo::Themselves => "they spoke to themselves",
            SaidTo::Pet => "said to a pet",
            SaidTo::Radio => "heard from a radio",
            SaidTo::Own => "your own voice",
            SaidTo::Nobody => "nobody spoke",
            SaidTo::NotKnown => "nobody could tell whom it was said to",
        })
    }

    /// The lines waiting, each with whether it called the lamp as `pai-call` last said it. One
    /// `pai-call` has said nothing of is told as `hearing/line` had it: called by a name or a
    /// touch, or with no word on it.
    fn lines_told(&self) -> Vec<(u64, String)> {
        self.lines
            .iter()
            .enumerate()
            .map(|(n, (at_us, line))| {
                let called = self
                    .line_ids
                    .get(n)
                    .and_then(|id| self.called.iter().find(|(of, _)| of == id))
                    .and_then(|(_, called)| serde_json::to_value(called).ok());
                let told = match serde_json::from_str::<Value>(line) {
                    Ok(Value::Object(mut fields)) => {
                        if let Some(called) = called {
                            fields.insert("called".to_owned(), called);
                        }
                        let id = self.line_ids.get(n);
                        let reworded = id.is_some_and(|id| self.reworded.contains(id));
                        // Judged by the first words, it is said to the lamp still. That a name in these is
                        // its own nobody has said: told so, the model took another's for it, 40 of 40 (Learn).
                        if reworded
                            && let Some(called) =
                                fields.get_mut("called").and_then(Value::as_object_mut)
                            && (called.get("why"))
                                .is_some_and(|why| *why == "name" || *why == "for_me")
                        {
                            called.remove("why");
                        }
                        if id.is_some_and(|id| self.named.contains(id))
                            && !reworded
                            && let Some(words) = fields.get("words").and_then(Value::as_str)
                        {
                            let words = pai_mind::call::addressed(words, true).into_owned();
                            fields.insert("words".to_owned(), words.into());
                        }
                        // The talk is given every called line, and does what it asks.
                        if fields
                            .get("called")
                            .is_some_and(|called| called["open"] == true)
                        {
                            fields.insert(VOICE_ANSWERS.to_owned(), true.into());
                        } else if let Some(who) = id.and_then(|id| self.addressed_to(id)) {
                            fields.insert("said_to".into(), who.into());
                        }
                        Value::Object(fields).to_string()
                    }
                    _ => line.clone(),
                };
                (*at_us, told)
            })
            .collect()
    }

    /// Takes a line's second reading. Not told yet, its words stand in place of the first; told already, the
    /// history has them too, and the next moment says so. One that was let go since stays so.
    fn read_again(&mut self, again: Again, now_us: u64) {
        let heard = (self.past.iter())
            .position(|past| matches!(&past.what, What::Heard(heard) if heard.line == again.line));
        let Some(n) = heard else {
            return;
        };
        let What::Heard(heard) = &mut self.past[n].what else {
            return;
        };
        if again.words.as_ref() == Some(&heard.read) {
            return;
        }
        let same = (again.words.as_ref())
            .is_some_and(|words| pai_mind::aloud::same_words(&heard.read, words));
        self.doubted.retain(|line| *line != again.line);
        match (&again.words, &again.first) {
            (Some(words), _) => {
                heard.text.clone_from(words);
                heard.read.clone_from(words);
            }
            // Somebody may have said it all the same, so it stays, with what is known of it.
            (None, Some(first)) => {
                heard.text.clone_from(first);
                self.doubted.push(again.line.clone());
                keep_newest(&mut self.doubted, MOST_KEPT);
            }
            (None, None) => drop(self.past.remove(n)),
        }
        if !same {
            self.reworded.retain(|line| *line != again.line);
            self.reworded.push(again.line.clone());
            keep_newest(&mut self.reworded, MOST_KEPT);
        }
        let waits = self.line_ids.iter().position(|line| *line == again.line);
        if let Some((_, line)) = waits.and_then(|n| self.lines.get_mut(n)) {
            *line = again.told;
        }
        // The step under way was told the first words.
        let took = self.running.as_ref().map_or(0, |running| running.took.1);
        if !same && waits.is_none_or(|n| n < took) {
            self.again.retain(|(_, line, _)| *line != again.line);
            let what = match (again.words, again.first) {
                (Some(words), _) => Reread::Words(words),
                (None, Some(first)) => Reread::Doubted(first),
                (None, None) => Reread::Nothing,
            };
            self.again.push((now_us, again.line, what));
            keep_newest(&mut self.again, MOST_KEPT);
        }
    }

    /// The lines told of before that have other words now, for the next moment.
    fn again_told(&self) -> Vec<(u64, String)> {
        // One whose step was let go is told anew, with these words.
        let told = (self.again.iter()).filter(|(_, line, _)| !self.line_ids.contains(line));
        told.map(|(at_us, line, words)| {
            let to_it = (self.called.iter()).any(|(of, called)| of == line && called.open);
            let what = match words {
                // The talk had the first words, and has these.
                Reread::Words(words) if to_it => format!(
                    "they said to you, and that is your voice's to answer: \"{}\"",
                    quoted(words)
                ),
                Reread::Words(words) => {
                    let who = self.addressed_to(line).unwrap_or("they said");
                    format!("{who}: \"{}\"", quoted(words))
                }
                Reread::Doubted(first) => format!("\"{}\"{DOUBTED}", quoted(first)),
                Reread::Nothing => "it was a sound, and nobody said a word".to_owned(),
            };
            (*at_us, what)
        })
        .collect()
    }

    /// Marks every step's id with `run` (this start's time), so ids stay unique across restarts.
    pub fn marked(mut self, run: &str) -> Self {
        self.run = run.to_owned();
        self
    }

    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    /// What of a question's fixed text isn't the lamp's own words, each with where it's from: for the day's record alone.
    pub fn stands_there(&mut self, parts: &[(&'static str, Option<&str>)]) {
        let parts =
            (parts.iter()).filter_map(|(from, words)| Some((*from, words.as_ref()?.trim())));
        let parts: Vec<_> = parts.filter(|(_, words)| !words.is_empty()).collect();
        let same = |((from, words), part): (&(&str, String), &(&str, &str))| {
            (*from, words.as_str()) == *part
        };
        if parts.len() != self.stands_there.len() || !self.stands_there.iter().zip(&parts).all(same)
        {
            self.stands_there = (parts.into_iter())
                .map(|(from, words)| (from, words.to_owned()))
                .collect();
        }
    }

    /// The same with the day so far.
    fn fixed(&self) -> Vec<(&'static str, String)> {
        let page = self.conversation.summary.as_ref();
        (self.stands_there.iter().cloned())
            .chain(page.map(|page| (OWN_LIST, page.told())))
            .collect()
    }

    /// Put `opening` in the place of the conversation's opening, keeping its history and the day so
    /// far: memory's pages came later, or changed (`day::Follow`).
    pub fn set_opening(&mut self, opening: String) {
        self.conversation.opening = opening;
    }

    /// Rebuild on the clean opening, carrying only independently checkable
    /// records. A model step, its draft and a summary can mix all its inputs.
    /// A reply and what it answered are one exchange, as in memory.
    pub fn forget_about(
        &mut self,
        opening: String,
        change: &pai_msgs::thought_forget::ForgetChange,
        fresh: &mut Fresh,
        now: u64,
        lost_pages: &[String],
    ) -> Option<Out> {
        if fresh.care {
            self.withheld = Some(Withheld::Care);
        }
        for heard in fresh.heard.drain(..) {
            self.happens(now, heard.at_us, What::Heard(heard));
        }
        for again in fresh.again.drain(..) {
            self.read_again(again, now);
        }
        for said in fresh.said.drain(..) {
            self.happens(now, said.at_us, What::Said(said));
        }
        for found in fresh.found.drain(..) {
            self.happens(now, found.at_us, What::Found(found));
        }
        fresh.looked.retain(|(_, text)| !change.matches(text));
        self.keep_to_room();
        let mut past = std::mem::take(&mut self.past);
        let (held, for_room) = (self.to_say.take(), self.for_room.take());
        let cut = self.afresh(opening);
        // Once the question has fallen out of history, there is no evidence
        // a bare reply or a draft answering it is independent.
        // Their line and the lamp's reply to it. The line of one the words can't tell is about the
        // thing stays, as memory keeps it until they say (`thought_forget::unsure`); its reply goes,
        // as memory's does (it always has a word of the thing, the one the line lacks).
        let mut exchanges = std::collections::HashMap::<String, (String, String)>::new();
        for row in &past {
            if let What::Heard(line) = &row.what {
                let theirs = format!("{} {}", line.read, line.text);
                exchanges.insert(line.line.clone(), (theirs, String::new()));
            }
        }
        for row in &past {
            if let What::Said(said) = &row.what
                && let Some((_, reply)) = said.answers.as_ref().and_then(|id| exchanges.get_mut(id))
            {
                reply.push(' ');
                reply.push_str(&said.text);
            }
        }
        let mut replies_go = std::collections::HashSet::new();
        exchanges.retain(|id, (theirs, reply)| {
            if !change.matches(&format!("{theirs} {reply}")) {
                return true;
            }
            let unsure = pai_msgs::thought_forget::unsure(&change.about, theirs, reply);
            if unsure {
                replies_go.insert(id.clone());
            }
            unsure
        });
        past.retain(|row| match &row.what {
            What::Heard(line) => exchanges.contains_key(&line.line),
            What::Said(said) => said.answers.as_ref().map_or_else(
                || !change.matches(&said.text),
                |id| exchanges.contains_key(id) && !replies_go.contains(id),
            ),
            What::World(text) | What::Looked(text) => !change.matches(text),
            What::Left { line, what } => exchanges.contains_key(line) && !change.matches(what),
            What::Act(act) => {
                !change.matches(&act.did.what)
                    && !change.matches(&act.did.went)
                    && !act.asked.as_ref().is_some_and(|s| change.matches(s))
            }
            What::Found(found) => {
                !lost_pages.contains(&found.ask.id)
                    && !change.matches(&found.ask.words)
                    && !found
                        .came
                        .as_ref()
                        .is_ok_and(|lines| change.matches(&lines.join(" ")))
            }
        });
        self.past = past;
        self.notes.retain(|(_, text)| !change.matches(text));
        let newest = self
            .past
            .iter()
            .filter_map(|row| match &row.what {
                What::Said(said) => Some(said),
                _ => None,
            })
            .max_by_key(|said| said.at_us);
        self.spoke_us = newest.map(|said| said.at_us);
        self.spoke_own = newest.is_some_and(|said| said.own);
        let stays = |ask: &pai_msgs::ActRequest| {
            let action = &ask.action;
            ask.withheld.is_none()
                && !change.matches(&action.what)
                && action
                    .answers
                    .iter()
                    .chain(&ask.asked_by)
                    .all(|id| exchanges.contains_key(id))
                && action
                    .args
                    .get(pai_msgs::MindTalk::HEARD)
                    .is_none_or(|v| v.as_str().is_some_and(|id| exchanges.contains_key(id)))
                && !action.args.iter().any(|(key, v)| {
                    key != pai_msgs::MindTalk::HEARD
                        && key != pai_msgs::MindTalk::LOOKED_UP
                        && v.as_str().is_some_and(|s| change.matches(s))
                })
                && !action
                    .args
                    .get(pai_msgs::MindTalk::LOOKED_UP)
                    .and_then(Value::as_str)
                    .is_some_and(|id| lost_pages.iter().any(|lost| lost == id))
        };
        self.to_say = held.filter(&stays);
        self.for_room = for_room.filter(|kept| stays(&kept.say));
        cut
    }

    /// Start the conversation afresh on `opening`, after memory forgot (`memory/forgot`): a step
    /// under way is cut and its half answer dropped, a summary asked or waiting is dropped, and
    /// nothing told before is kept, not the history, the day so far or what waits for the next
    /// moment. Step ids go on, unique. The cut step's id, if one ran.
    pub fn afresh(&mut self, opening: String) -> Option<Out> {
        let cut = (self.running.take()).map(|running| running.cut("fresh_start"));
        self.summarising = None;
        self.ready = None;
        self.summary_failed_at = None;
        self.pending = false;
        self.stirred = false;
        self.events.clear();
        // What its steps wrote goes with them; that an act was done is still told.
        // One left out has no name but those words, so it goes too (Reviewer 1).
        self.past.retain(|past| match &past.what {
            What::World(_) | What::Looked(_) | What::Found(_) | What::Left { .. } => false,
            What::Act(act) => !act.did.ask.is_empty(),
            _ => true,
        });
        self.asked.clear();
        self.asked_skill.clear();
        self.taken.forget();
        self.starting.clear();
        self.saying.clear();
        self.looking.clear();
        self.to_say = None;
        self.for_room = None;
        // Its reason is in the model's words, of what is forgotten now. If it is so still, it is picked again.
        self.skills_out.clear();
        self.skills_wait.clear();
        self.wished_before.clear();
        self.said_of.clear();
        self.began_in = None;
        self.offered.clear();
        for past in &mut self.past {
            if let What::Act(act) = &mut past.what {
                act.asked = None;
            }
        }
        self.lines.clear();
        self.line_ids.clear();
        self.again.clear();
        self.recent.clear();
        self.place_waits = None;
        self.round = None;
        self.shown_places.clear();
        self.saw_there.clear();
        self.let_go = 0;
        self.cause_id = None;
        // What it said it saw describes who was in front of it: a forget drops it too (Reviewer 1
        // on #12745).
        self.last_seeing = None;
        self.last_look = None;
        self.described = None;
        self.thought_of = None;
        self.waits_for.forget();
        self.came_since.clear();
        self.turned_told.clear();
        self.turned_waits.clear();
        (self.glance_waits, self.looks_on, self.glances) = (false, false, None);
        // What they were at, and what was asked by it.
        self.doing.clear();
        (self.still_asking, self.still_waits) = (None, None);
        (self.small_asking, self.small_waits) = (None, false);
        self.went_on = 0;
        (self.glancing, self.glanced) = (Turned::new(), Turned::new());
        (self.waited_before, self.look_began) = (Vec::new(), Vec::new());
        self.most_together = (0, 0);
        self.faces = Faces::default();
        self.views.forget();
        self.last_aware = None;
        self.last_people = None;
        self.chose.clear();
        // Nor does it go on saying what it named before (Reviewer 1).
        self.felt = None;
        self.forgot_us = self.polled_us;
        // What it attended to was in the conversation that is gone.
        self.attends = None;
        self.first_found = None;
        self.asked_in.forget();
        self.attended.clear();
        self.finding = None;
        self.let_fitting_go("fresh_start");
        self.fitted.0 = None;
        self.had.1.clear();
        self.waiting = None;
        self.waited.0.clear();
        self.conversation = Conversation::new(opening);
        // The history is gone. What was said and noted may still be told ([`Self::forget_said`]).
        self.carried_us = Some(self.polled_us);
        cut
    }

    /// Goes on in the world's list where the thinking before this one had been told.
    pub fn goes_on_from(mut self, told: Option<u64>) -> Self {
        self.list = crate::list::Taken::from(told);
        self
    }

    /// A look of its own found something at `at_us`: taken here, and not once more by its entry in the world's list.
    pub fn has_found(&mut self, at_us: u64) {
        self.list.finds(at_us);
    }

    /// What it keeps until there is room, as the world is told it.
    fn wishes(&self) -> Vec<pai_msgs::MindWish> {
        let wish = |fit: &Fit, to: &Who, since_us: u64| pai_msgs::MindWish {
            skill: fit.skill.name.clone(),
            kind: fit.step.clone(),
            since_us,
            people: match fit.is_told_by_the_world() {
                true => Vec::new(),
                false => to.ids(),
            },
        };
        let waits = (self.skills_wait.iter()).map(|kept| wish(&kept.fit, &kept.to, kept.chosen_us));
        // One that is just being tried once more is no less its wish for that.
        let tried = (self.skills_out.iter()).filter(|(fit, ..)| fit.again > 0);
        let tried = tried.map(|(fit, to, chosen_us, _)| wish(fit, to, *chosen_us));
        let mut all: Vec<_> = waits.chain(tried).collect();
        all.sort_by_key(|wish| wish.since_us);
        let mut names = std::collections::BTreeSet::new();
        all.retain(|wish| names.insert(wish.skill.clone()));
        all
    }

    /// What the thinking before this one kept until there is room (`mind/state`'s `waits`): it is found again once the skills are known.
    pub fn goes_on_wishing(mut self, waits: Vec<pai_msgs::MindWish>) -> Self {
        self.wished_before = waits;
        self
    }

    /// What the thinking before this one had told them of (`mind/state`'s `said`).
    pub fn has_said(mut self, said: Vec<pai_msgs::MindSaid>) -> Self {
        self.said_of = said;
        self
    }

    /// They have been told of what `fit` was picked for, by its own sentence or by the talk. Kept only where a fact tells of its kind: of anything else nobody
    /// could say when it is over.
    fn is_told(&mut self, fit: &Fit, now_us: u64) {
        let Some(kind) = fit.step.as_ref().filter(|kind| fit.skill.tells_of(kind)) else {
            return;
        };
        (self.said_of).retain(|said| said.skill != fit.skill.name || said.kind != *kind);
        self.said_of.push(pai_msgs::MindSaid {
            skill: fit.skill.name.clone(),
            kind: kind.clone(),
            at_us: now_us,
        });
    }

    #[cfg(test)]
    pub(crate) fn offers_now(&self, view: &View, now_us: u64) -> Vec<crate::fits::Skill> {
        self.offered(view, now_us, &OwnRuns::default())
    }

    /// Lets go of what has cleared since it was said: the next time it is so it is new. While no reading says anything of it, it goes on.
    pub(crate) fn clears(&mut self, view: &View) {
        let skills = &self.skills.0;
        self.said_of.retain(|said| {
            let skill = skills.iter().find(|skill| skill.name == said.skill);
            skill.is_none_or(|skill| skill.goes_on(&said.kind, said.at_us, &view.world))
        });
    }

    /// Those of the thinking before this one that the world says are so still: else it had the dust on its mind a second time. What was told in words alone was
    /// of that moment, and is over with it.
    fn finds_its_wishes(&mut self, view: &View, now_us: u64) {
        if self.wished_before.is_empty() || self.skills.0.is_empty() || view.world.is_null() {
            return;
        }
        for (n, wish) in (0..).zip(std::mem::take(&mut self.wished_before)) {
            let Some(skill) = (self.skills.0.iter()).find(|skill| skill.name == wish.skill) else {
                continue;
            };
            let fit = Fit {
                job: None,
                id: format!("{}-wished-{n}", step_id(&self.run, 0)),
                skill: skill.clone(),
                step: wish.kind,
                why: None,
                withheld: None,
                forgot_us: 0,
                asked_us: now_us,
                again: 0,
            };
            if fit.is_told_by_the_world() && self.fits_still(&fit, view, now_us) {
                self.asked.push_back((fit.ask(), fit.words()));
                self.skills_wait.push(SkillForRoom {
                    fit,
                    to: Who::default(),
                    chosen_us: wish.since_us,
                    stepped: false,
                    there: true,
                });
            }
        }
    }

    /// The talk has told them of what `skill` wished to say: it waits no more. The thinking alone says what it still wishes. Neither is it kept again where
    /// its own sentence is just on its way and finds no room (Quiet 2 on #13392).
    pub fn has_told_of(&mut self, skill: &str, now_us: u64) {
        let waits = (self.skills_wait.iter()).position(|kept| kept.fit.skill.name == skill);
        let out = (self.skills_out.iter()).position(|(fit, ..)| fit.skill.name == skill);
        let waits = waits.map(|at| self.skills_wait.remove(at).fit);
        let out = out
            .and_then(|at| self.skills_out.remove(at))
            .map(|(fit, ..)| fit);
        let Some(fit) = waits.or(out) else {
            return;
        };
        self.is_told(&fit, now_us);
        let told = Did {
            at_us: now_us,
            ask: fit.ask(),
            what: fit.skill.name,
            went: "did, your voice told them of it as they talked with you".to_owned(),
        };
        self.keep_act(now_us, told);
    }

    /// What has come into the world's list since it last looked, of what is taken from there.
    pub fn takes_from_the_list(&mut self, world: &Value) -> Vec<pai_msgs::Happened> {
        let news = self.list.takes(world);
        // What was found stands in no moment and in no line of the past any more.
        self.past.retain(|past| {
            !matches!(past.what, What::Looked(_)) || !news.taken_back.contains(&past.at_us)
        });
        news.new
    }

    /// What it attends to (`mind/state`'s `attends`): the last one a step named.
    pub fn attends(&self) -> Option<&pai_msgs::ThoughtAttends> {
        self.attends.as_ref().map(|(attends, _)| attends)
    }

    /// What it noticed, for the talk (`mind/state`, contract 0.162).
    pub fn noticed(&self) -> crate::back::Noticed {
        crate::back::Noticed {
            aware: self.last_aware.clone(),
            saw: self.last_seeing.clone(),
            people: self.last_people.clone(),
            chose: self.chose.iter().cloned().collect(),
            withheld: self.last_withheld,
            told: self.list.told(),
            near: None,
            waits: self.wishes(),
            said: self.said_of.clone(),
        }
    }

    /// What has happened that no whole thought was told.
    fn untold(&self) -> impl Iterator<Item = &Happening> {
        let since = self.conversation.until_us();
        (self.past.iter()).filter(move |past| since.is_none_or(|after| past.came_us > after))
    }

    /// Where its eyes have been, by what its own steps named: `Your eyes: on him for 4 min now.
    /// Before that: the mug, 20 s; nothing, 1 min.`, the newest first. Told it, the stream
    /// stayed with someone who had just spoken in 10 chains of 18, not 1 of 9, and in a quiet stretch
    /// it settles sooner (Builder 4's count on #12872).
    pub(crate) fn eyes(&self, now_us: u64) -> Option<String> {
        let (held, which) = self.attends.as_ref()?;
        let mut text = format!(
            "Your eyes: on {} for {} now.",
            attended(held.to, which.as_deref()),
            for_how_long(now_us.saturating_sub(held.since_us))
        );
        let before: Vec<String> = (self.attended.iter().rev())
            .map(|(what, us)| format!("{what}, {}", for_how_long(*us)))
            .collect();
        if !before.is_empty() {
            text.push_str(&format!(" Before that: {}.", before.join("; ")));
        }
        Some(text)
    }

    /// Lets go of what the lamp said, after a forget: a reply may hold what was forgotten. A wake
    /// keeps it, so a fresh conversation still knows what it said a minute ago and doesn't say
    /// it again (the PM's 12:23 on #12464).
    pub fn forget_said(&mut self) {
        // What people said most of all, its acts, what the world said, and what people did after.
        self.past.clear();
        self.spoke_us = None;
        self.asked.clear();
        self.asked_skill.clear();
        self.taken.forget();
        self.saying.clear();
        self.looking.clear();
        // Its own notes may hold what was forgotten too.
        self.notes.clear();
        self.withheld = None;
        self.last_withheld = None;
    }

    /// When each line was said that came by `until_us` and is still told.
    fn told_at_by(&self, until_us: u64) -> impl Iterator<Item = u64> + '_ {
        (self.past.iter())
            .filter(move |past| past.came_us <= until_us)
            .filter(|past| matches!(past.what, What::Heard(_) | What::Said(_)))
            .map(|past| past.at_us)
    }

    /// When each line and note was said that a fresh conversation is still told.
    fn told_at(&self) -> impl Iterator<Item = u64> + '_ {
        self.told_at_by(u64::MAX)
            .chain(self.notes.iter().map(|(at_us, _)| *at_us))
    }

    /// Lets go of `withheld` once nothing from before a fresh conversation is told: not a line, a
    /// note, nor a moment it chose to keep, the oldest from `kept_since_us`.
    fn free_words(&mut self, kept_since_us: Option<u64>) {
        if let Some(carried) = self.carried_us
            && !(self.told_at().chain(kept_since_us)).any(|at_us| at_us <= carried)
        {
            self.withheld = None;
        }
    }

    /// Keeps what each step is given and answers in the day's record (contract 0.124), with the
    /// model's name.
    pub fn recorded(mut self, record: DayRecord, model: &str) -> Self {
        self.record = Some((record, model.to_owned()));
        self
    }

    /// How many pictures a moment shows when something moves or someone speaks (`--pictures`),
    /// at least one and at most [`PICTURES_MOST`].
    pub fn showing(mut self, pictures: usize) -> Self {
        self.pictures = pictures.clamp(1, PICTURES_MOST);
        self
    }

    /// Who polls it fetches the larger one of a moment's newest picture as [`Self::wants_larger`] names it, so the
    /// larger ones that no moment shows are never made (contract 0.535).
    pub fn fetching_larger(mut self) -> Self {
        self.fetches_larger = true;
        self
    }

    /// When the picture was taken whose larger one a moment waits for: to ask for before any newer picture.
    pub fn wants_larger(&self) -> Option<u64> {
        (self.larger.as_ref())
            .filter(|larger| !larger.answered)
            .map(|larger| larger.of_us)
    }

    /// The larger one of the picture taken at `of_us`, or none when it couldn't be had: the moment goes with the
    /// small one then.
    pub fn larger(&mut self, of_us: u64, jpeg: Option<Vec<u8>>) {
        if let Some(larger) = (self.larger.as_mut()).filter(|larger| larger.of_us == of_us) {
            larger.answered = true;
        }
        if let Some(frame) = (self.recent.back_mut()).filter(|frame| frame.at_us == of_us) {
            frame.large = jpeg.filter(|jpeg| !jpeg.is_empty() && jpeg.len() <= FRAME_MOST_BYTES);
        }
    }

    /// Whether a moment that is due waits a little: until the larger one of its newest picture is here, for
    /// [`crate::glimpse::WAIT`] in all, the most one call takes. A picture it wouldn't show is not waited for.
    fn waits_for_larger(&mut self, view: &View, now_us: u64) -> bool {
        let rest = (self.pictures_off_until_us).is_some_and(|until| now_us < until);
        let keeps = PICTURE_KEEPS.as_micros() as u64;
        let of_us = (self.recent.back())
            .filter(|_| self.fetches_larger && !rest && view.now.eyes_shut.is_none())
            .filter(|frame| frame.large.is_none() && now_us.saturating_sub(frame.at_us) <= keeps)
            .map(|frame| frame.at_us);
        let Some(of_us) = of_us else {
            return false;
        };
        let since_us = self
            .larger
            .as_ref()
            .map_or(now_us, |larger| larger.since_us);
        let answered =
            (self.larger.as_ref()).is_some_and(|larger| larger.of_us == of_us && larger.answered);
        self.larger = Some(Larger {
            of_us,
            since_us,
            answered,
        });
        !answered && now_us.saturating_sub(since_us) < crate::glimpse::WAIT.as_micros() as u64
    }

    /// Whether to ask the camera for a picture now: always while awake, unless pictures rest.
    /// `Glimpses` keeps the asks [`crate::glimpse::AT_MOST_EVERY`] apart, one at a time.
    pub fn wants_picture(&self, now_us: u64) -> bool {
        self.pictures_off_until_us
            .is_none_or(|until| now_us >= until)
    }

    /// The camera said it has no picture (shut, muted, or its frame stale): the stream sees
    /// nothing from now, the conversation's picture let go at once (Reviewer 1 on #12668).
    pub fn no_picture(&mut self) {
        // Every picture kept for the next moment, so a step that fails doesn't send one again
        // either (Reviewer 1's HOLD on #12676). None is kept with a step or in the history.
        self.recent.clear();
        self.place_waits = None;
        self.round = None;
        self.look_failed_us = None;
        self.described = None;
        self.views.forget();
        if let Some(running) = &mut self.running {
            (running.small, running.grey) = (None, None);
        }
        // The question of where a thing is carries one too, and what it knows the thing by.
        self.finding = None;
        self.first_found = None;
        self.asked_in.forget();
    }

    /// It tried to look at `now_us` and got no answer: what it sees may be older than it seems, until a
    /// picture comes or the camera says that it has none.
    pub fn look_failed(&mut self, now_us: u64) {
        self.look_failed_us = Some(now_us);
    }

    /// The camera's permission was taken back (a shut on `gate/senses`, or no word for its
    /// `LASTS`): the stream sees nothing from now. Every picture goes, and a step whose ask
    /// carries one is let go at once, its moment's words and events kept for the next step, so
    /// nothing more with a picture leaves the lamp (blue's privacy read on #12668). Says the step
    /// let go.
    pub fn eyes_closed(&mut self) -> Option<Out> {
        self.no_picture();
        // Nor is it told any more how somebody looked: no newer picture will say that they went.
        self.last_people = None;
        // Nor what a look saw that waited for the thought let go now: whoever shuts its eyes hasn't asked it to tell.
        self.saw_there.clear();
        if !self.running.as_ref().is_some_and(|running| running.seeing) {
            return None;
        }
        self.let_go_of_step("camera_shut")
    }

    /// A person stopped the lamp ([`crate::stops`]): the step under way began without knowing it, so
    /// nothing of it is taken. Says the step let go.
    pub fn stopped(&mut self) -> Option<Out> {
        self.let_go_of_step("stopped")
    }

    /// Lets the step under way go at once, for `why`: its moment's words and events are kept for the
    /// next one.
    fn let_go_of_step(&mut self, why: &'static str) -> Option<Out> {
        // Dropping the call aborts its request; nothing of it is taken.
        let running = self.running.take()?;
        self.pending = true;
        Some(running.cut(why))
    }

    /// Steps begun, and how many carried a picture, since the last time these were taken: the
    /// journal's once-a-minute count, so a lamp's read can tell pictures go (Pipeline on #12464,
    /// c7989143620). Counts only, never a picture.
    pub fn take_news(&mut self) -> std::collections::BTreeMap<&'static str, u64> {
        std::mem::take(&mut self.news)
    }

    /// What went on between its thoughts, since this was last asked.
    pub fn take_in_between(&mut self) -> InBetween {
        std::mem::take(&mut self.in_between)
    }

    /// Steps begun, and how many of them carried a picture, since this was last asked.
    pub fn take_seen_counts(&mut self) -> (u64, u64) {
        std::mem::take(&mut self.seen_counts)
    }

    /// The thoughts that waited until they had seen where its head turned to, since the last time these were taken.
    /// One that lasts still is told as that each time.
    pub fn take_waits(&mut self) -> crate::turning::Waits {
        let lasts = self.held.map(|since_us| {
            let for_us = self.polled_us.saturating_sub(since_us);
            (self.turning.behind(), for_us / 1_000)
        });
        crate::turning::Waits {
            lasts,
            ..std::mem::take(&mut self.waits)
        }
    }

    pub fn stepping(&self) -> bool {
        self.running.is_some()
    }

    /// Lets the oldest of what has happened go, whatever it was, until the rest fits [`LONG_CHARS`]: the
    /// page of the day takes them long before that, unless it can't be written.
    fn keep_to_room(&mut self) {
        let mut used: usize = self.past.iter().map(Happening::size).sum();
        while used > LONG_CHARS
            && let Some(gone) = self.past.pop_front()
        {
            used -= gone.size();
        }
    }

    /// What its looks found and no thought has taken yet, the newest of it as of anything else: the older are counted. What no sense bears out begins no thought, so in an empty office
    /// it came to 115 lines before the first one of the morning, and what had been said in the evening was let go to make room for them.
    fn keeps_newest_looks(&mut self) {
        let since = self.conversation.until_us();
        let waits = |past: &Happening| {
            matches!(past.what, What::Looked(_)) && since.is_none_or(|after| past.came_us > after)
        };
        let all = self.past.iter().filter(|past| waits(past)).count();
        let mut old = all.saturating_sub(KEPT_UNTOLD);
        self.let_go += old;
        self.past.retain(|past| {
            let goes = old > 0 && waits(past);
            old -= usize::from(goes);
            !goes
        });
    }

    /// Whether `line` is one that somebody said, by now or with what came just now.
    fn has_heard(&self, line: &str, now: &[Heard]) -> bool {
        let past = self.past.iter().filter_map(|past| match &past.what {
            What::Heard(heard) => Some(heard),
            _ => None,
        });
        past.chain(now).any(|heard| heard.line == line)
    }

    /// Whether a step of this run asked for the act `ask`. One that no part ever saw has no id.
    fn has_asked(&self, ask: &str) -> bool {
        ask.is_empty() || self.run.is_empty() || ask.starts_with(&format!("{}-", self.run))
    }

    /// That one of `who` has looked and waited before, and what it did then, in the words it asked for it by.
    fn waited_as_well(&self, who: &Turned, now_us: u64) -> String {
        let mut before = self.waited_before.iter().rev();
        let Some(before) = before.find(|before| before.is_of(who)) else {
            return String::new();
        };
        let when = ago(now_us.saturating_sub(before.at_us));
        let did = match before.did.is_empty() {
            true => String::new(),
            false => format!(", and then you chose: {}", quoted(&before.did.join("; "))),
        };
        format!(". They looked at you and waited like that {when} as well{did}")
    }

    /// Somebody looks at it. Each one's first begins a thought, and the next ones only once something else has begun one: till then they are counted. Whether one of them is new to weigh.
    fn takes_glances(&mut self, now_us: u64, glances: Vec<Glance>, world: &Value) -> bool {
        let mut answered = false;
        for glance in glances {
            if glance.waits {
                // By the same look that had begun a thought they have been answered. Each look that goes on is a question of its own: whoever looked away and comes back to wait means it more, and
                // not less (Radio and the PM on #13392, 1 January).
                let mut who = glance.who;
                who.retain(|(visit, _)| !self.look_began.contains(visit));
                // A radio on its own is nobody's talk.
                let listens = glance.amid_talk && !self.radio_alone;
                if who.is_empty() || listens {
                    self.went_on += 1;
                    match listens && !who.is_empty() {
                        true => self.in_between.listened += 1,
                        false => self.in_between.looked_on += 1,
                    }
                } else {
                    (self.looks_on, answered) = (true, true);
                    self.look_began
                        .extend(who.iter().map(|(visit, _)| visit.clone()));
                    let told = format!("{}{}", glance.told, self.waited_as_well(&who, now_us));
                    self.waited_before.retain(|before| !before.is_of(&who));
                    self.waited_before.push(WaitedBefore {
                        who: who.clone(),
                        at_us: glance.at_us,
                        ..WaitedBefore::default()
                    });
                    keep_newest(&mut self.waited_before, MOST_KEPT);
                    self.glancing.extend(who);
                    self.happens(now_us, glance.at_us, What::Looked(told));
                }
                continue;
            }
            // Of whom the eyes had no visit nobody can say whose it is: that counts as one and the same.
            let nobody = self.glanced.is_empty() && self.glancing.is_empty() && !self.glance_waits;
            let told = [self.glanced.as_slice(), &self.glancing].concat();
            let first = nobody || are_anew(&glance.who, world, &told) || self.a_talk_goes_on(world);
            (self.glance_waits, answered) = (self.glance_waits || first, answered || first);
            for (visit, _) in &glance.who {
                self.look_began.retain(|had| had != visit);
                if first {
                    self.look_began.push(visit.clone());
                }
            }
            keep_newest(&mut self.look_began, MOST_KEPT);
            if first {
                let who = glance.who;
                self.glancing.extend(match who.is_empty() {
                    true => vec![(String::new(), None)],
                    false => who,
                });
            }
            if first || !glance.only_looks {
                self.happens(now_us, glance.at_us, What::Looked(glance.told));
            } else {
                let (times, from_us, _) = self.glances.unwrap_or((0, glance.at_us, glance.at_us));
                self.glances = Some((times + 1, from_us, glance.at_us));
                self.in_between.glances += 1;
            }
        }
        answered
    }

    /// Whether a talk goes on in the room: from its first words (`someone_talking`, as a line counts only once it's over) until nobody has said a word for a minute, as the world has it (`voices_recent`), whoever it was for and whoever's, also on the phone or from a
    /// loudspeaker. Then each look at the lamp begins a thought. By the untold lines alone it was over for seconds at a time as a thought took them, and just there somebody
    /// lifts a thing or laughs: of 35 such moments 11 were clearly had for 18 (tests-9674 and the PM on #13392, 2 January). Where nobody can tell whether there is one, there may be, also without a world.
    pub fn a_talk_goes_on(&self, world: &Value) -> bool {
        let mut unknown = world["unknown"].as_array().into_iter().flatten();
        world.is_null()
            || world["someone_talking"] == true
            || world["voices_recent"].as_u64().is_some_and(|n| n > 0)
            || unknown.any(|name| name == "voices_recent")
            || self.has_talk_to_tell()
    }

    /// Whether something was said that no thought has been told yet, nor the one that runs: the lines heard, but for a beep taken for words and the lamp's own voice. Then each look at the lamp
    /// begins a thought: of a lively half hour's talk nothing was clearly had by thoughts any more once glances began none (0 of 20 moments for 9), and at a quiet desk
    /// nothing was lost by it (the PM and tests-9674 on #13392, 2 January).
    fn has_talk_to_tell(&self) -> bool {
        self.untold_talk().next().is_some()
    }

    /// Of each such line whom it was said to, where that is known yet.
    fn untold_talk(&self) -> impl Iterator<Item = Option<&pai_msgs::SaidTo>> {
        use pai_msgs::SaidTo;
        let told = self.running.as_ref().map_or(0, |running| running.took.1);
        let each = self.line_ids.iter().skip(told).map(|id| self.whom(id));
        each.filter(|to| !matches!(to, Some(SaidTo::Nobody | SaidTo::Own)))
    }

    /// Those that were counted, for the thought that begins now: once, by how many.
    fn tells_glances(&mut self, now_us: u64) {
        let went_on = match std::mem::take(&mut self.went_on) {
            0 => String::new(),
            1 => "somebody still looked at you as you looked at them once more".to_owned(),
            n => format!("somebody still looked at you as you looked at them once more, {n} times"),
        };
        let counted = self.glances.take();
        let last_us = counted.map_or(now_us, |(.., last_us)| last_us);
        let counted = match counted {
            None => String::new(),
            Some((1, ..)) => "somebody looked at you once more".to_owned(),
            Some((times, from_us, last_us)) => format!(
                "somebody looked at you {times} times more in {}",
                for_how_long(last_us.saturating_sub(from_us))
            ),
        };
        let told: Vec<_> = [counted, went_on]
            .into_iter()
            .filter(|one| !one.is_empty())
            .collect();
        if !told.is_empty() {
            let told = format!(
                "{}, by a picture each, so you may be wrong",
                told.join("; ")
            );
            self.happens(now_us, last_us, What::Looked(told));
        }
    }

    /// Puts `what`, that was so at `at_us`, in the list in the place it came at.
    fn happens(&mut self, came_us: u64, at_us: u64, what: What) {
        // What the world told, whom a line was for, and what its second look saw begin their thought by themselves, or none. Nor does an act that no step asked
        // for: a head that turned to a face, in 30 of 40 such thoughts of an hour (Reviewer 1 on #13196, 30 December). All are told with the next.
        let begun = match &what {
            What::World(_) | What::Heard(_) | What::Looked(_) => true,
            What::Act(act) => !self.has_asked(&act.did.ask),
            _ => false,
        };
        self.own += u64::from(!begun);
        // What it had asked for and that came to nothing, an answer it looked up, and its words when they broke off. That one ended as it was meant to is told with the
        // next, and so is what wasn't said for want of room: it is kept, and goes out by itself (Sounds and Reviewer 1, 30 December).
        self.broke += u64::from(match &what {
            What::Act(act) => {
                !begun
                    && ["failed", "cut"]
                        .iter()
                        .any(|end| act.did.went.starts_with(end))
            }
            What::Said(said) => said.cut,
            What::Found(_) => true,
            _ => false,
        });
        let place =
            (self.past.iter().rposition(|past| past.came_us <= came_us)).map_or(0, |n| n + 1);
        self.past.insert(
            place,
            Happening {
                came_us,
                at_us,
                what,
            },
        );
    }

    /// Keeps an act that ended: the same act with the same end again, and nothing said, heard or
    /// happened between, is counted on the one before, so a head that looks up all day is one line.
    fn keep_act(&mut self, came_us: u64, did: Did) {
        let asked = (self.asked.iter().rev())
            .find(|(ask, _)| *ask == did.ask)
            .map(|(_, words)| words.clone());
        // What became of a skill it picked is told where it was picked.
        let picked = self
            .past
            .iter_mut()
            .rev()
            .find_map(|past| match &mut past.what {
                What::Act(act) if act.did.ask == did.ask && act.did.went == PICKED => Some(act),
                _ => None,
            });
        if let Some(picked) = picked {
            // One that wasn't done, as they were on the phone, is nothing they could take up.
            if did.went.starts_with("did") {
                self.taken.done(&picked.did.what, did.at_us);
            }
            // Its end is told as `run` or `say`, by no skill's name.
            picked.did = Did {
                what: std::mem::take(&mut picked.did.what),
                ..did
            };
            return;
        }
        if let Some(What::Act(last)) = self.past.back_mut().map(|past| &mut past.what)
            && (&last.did.what, &last.did.went, &last.asked) == (&did.what, &did.went, &asked)
        {
            last.did = did;
            last.times += 1;
            return;
        }
        let at_us = did.at_us;
        let act = Act {
            did,
            asked,
            times: 1,
        };
        self.happens(came_us, at_us, What::Act(act));
    }

    /// What became of its skill requests, once each. A new publisher may
    /// have no row for one, which leaves its outcome unknown.
    fn begun(&mut self, view: &View, now_us: u64) -> Vec<Did> {
        let Some(works) = &view.works else {
            return Vec::new();
        };
        let mut told = Vec::new();
        self.starting.retain(|start| {
            let work = (works.tasks.iter()).find(|work| work.ask.as_ref() == Some(&start.ask));
            let went = match work {
                Some(work) if work.waits_for == Some(pai_msgs::WaitsFor::Turn) => return true,
                // A refused dispatch never began. Its reason comes on act/progress.
                Some(work) if work.status == pai_msgs::WorkStatus::Failed && work.why.is_some() => {
                    return false;
                }
                Some(work) if work.status == pai_msgs::WorkStatus::Failed => {
                    let fact = match work.untold {
                        Some(pai_msgs::TaskWork::NEVER_BEGAN) => "never began",
                        _ => "failed",
                    };
                    format!("{fact}, {}, your ask", start.skill)
                }
                Some(work) if work.status == pai_msgs::WorkStatus::Unsure => {
                    format!("start unconfirmed, {}, your ask", start.skill)
                }
                Some(work) if work.status == pai_msgs::WorkStatus::Stopped => {
                    format!("stopped, {}, your ask", start.skill)
                }
                Some(_) => format!("began, {}, your ask", start.skill),
                None if works.since_us > Some(start.at_us) => {
                    "outcome unknown after a restart, your ask".to_owned()
                }
                None => return true,
            };
            told.push(Did {
                at_us: now_us,
                ask: start.ask.clone(),
                what: start.skill.clone(),
                went,
            });
            false
        });
        told
    }

    /// These, and only these, can still hold the clock back for a start.
    pub fn awaiting_skills(&self) -> impl Iterator<Item = &str> {
        self.starting.iter().map(|start| start.ask.as_str())
    }

    /// Whether a skill it asked for has no answer yet from a `pai-tasks` that is heard. The next step
    /// of the clock's begins with it: told only that it had asked, it asked again in 11 of 17 runs,
    /// and told that it began in 1 of 20 (core-loop-m2, #12831 c8064839297). A change waits for none.
    fn awaits_a_start(&self, view: &View) -> bool {
        view.works.is_some() && !self.starting.is_empty()
    }

    /// What a step of its own wrote as it asked for `ask`, its kind first.
    fn words_of(&self, ask: &str) -> Option<&str> {
        let asked = self.asked.iter().rev().find(|(id, _)| id == ask);
        asked.map(|(_, words)| words.as_str())
    }

    /// The skills under way, for as long as they are: its own by its own words, any other by the
    /// skill's name alone, as what a person asked for in their words stays on the lamp. One it
    /// asked for that has no answer yet is told as that.
    fn under_way(&self, view: &View, now_us: u64) -> String {
        let going = (view.works.iter())
            .flat_map(|works| &works.tasks)
            .filter(|work| work.status == pai_msgs::WorkStatus::Started)
            .filter(|work| {
                work.waits_for != Some(pai_msgs::WaitsFor::Turn) && skill_wait(work).is_none()
            })
            .filter_map(|work| {
                let skill = work.skill.as_deref()?;
                let when = requested_when(now_us, work.line_us);
                let own = work.ask.as_deref().and_then(|ask| self.words_of(ask));
                Some(match own {
                    Some(words) => {
                        let words = words.strip_prefix("task ").unwrap_or(words);
                        format!(
                            "{} ({skill}, your own idea, requested {when})",
                            quoted(words)
                        )
                    }
                    None if work.cause.is_some() => {
                        format!("{skill} (a person asked for it {when})")
                    }
                    None => format!("{skill} (requested {when})"),
                })
            });
        let starting = self.starting.iter().map(|start| {
            let words = self.words_of(&start.ask).unwrap_or(&start.skill);
            format!(
                "{} ({}, your own idea, asked for {}, not begun yet)",
                quoted(words.strip_prefix("task ").unwrap_or(words)),
                start.skill,
                ago(now_us.saturating_sub(start.at_us))
            )
        });
        let going: Vec<String> = going.chain(starting).collect();
        let mut text = match going.is_empty() {
            true => String::new(),
            false => format!("Work of yours under way: {}.\n", going.join("; ")),
        };
        for work in view.works.iter().flat_map(|works| &works.tasks) {
            if work.status == pai_msgs::WorkStatus::Started
                && work.waits_for != Some(pai_msgs::WaitsFor::Turn)
                && let (Some(skill), Some(fact)) = (work.skill.as_deref(), skill_wait(work))
            {
                text.push_str(&format!("{skill}: {fact}.\n"));
            }
        }
        text
    }

    /// What it asked its voice to say and isn't said to its end yet. The clock's next step begins before
    /// the ask is out: with nothing told of it, it asked the same question in three steps in a row, and
    /// two were heard (Pipeline's record, #12831 c8066171459).
    /// Told so, it asked again in 0 of 24 steps, not 8 (core-loop-m2, c8066931281). Of this moment
    /// alone: what became of it is told when it is known. From its first sound on they are hearing it: told
    /// as not said yet until its last word, it asked for the same offer again meanwhile (the test lamp, 27 Dec).
    fn not_said_yet(&self) -> impl Iterator<Item = (u64, String)> {
        let told = |say: &Saying| {
            let stands = match say.began {
                true => "you are saying it now",
                false => "asked, not said yet",
            };
            format!("your talk: {} ({stands})", quoted(&say.what))
        };
        self.saying.iter().map(move |say| (say.at_us, told(say)))
    }

    /// The look-ups its steps asked for that nothing has come of yet, told as such: not told it, it can ask the
    /// same again.
    fn not_found_yet(&self) -> impl Iterator<Item = (u64, String)> {
        let told = |ask: &crate::lookup::Ask| {
            let words = quoted(&ask.words);
            format!("you are looking up \"{words}\" on the web (nothing has come back yet)")
        };
        (self.looking.iter()).map(move |(at_us, ask)| (*at_us, told(ask)))
    }

    #[cfg(test)]
    pub(crate) fn knows_its_head_is_away(&self) -> bool {
        self.turning.is_away()
    }

    #[cfg(test)]
    pub(crate) fn keeps_to_say(&self) -> bool {
        self.to_say.is_some()
    }

    /// Whether what it keeps to say is for whoever is in view. None where that can't be told yet: it is for somebody it
    /// knows, and the eyes haven't said who this is. A number is a face's for as long as the eyes hold it, so another
    /// number is no other person: of somebody it doesn't know by name it is said to whoever turns, as nobody can tell.
    fn is_theirs(to: &Who, view: &View) -> Option<bool> {
        let there = Who::of(&view.world).0;
        let known = |who: &[Value; 2]| !who[1].is_null();
        if there.iter().any(|who| to.has(who)) {
            return Some(true);
        }
        match to.0.iter().any(known) && !there.is_empty() {
            false => Some(true),
            true => there.iter().all(known).then_some(false),
        }
    }

    /// What it keeps to say until somebody turns to it, once that is settled. They `turned`, and its voice
    /// is asked, which weighs it as any talk of the stream's, knowing when it was chosen. Or it is let go
    /// and told why: since it was chosen a word went between them, or a person stopped or muted the lamp,
    /// or nobody is here any more.
    fn kept_until_turned(&mut self, view: &View, turned: bool, now_us: u64) -> Option<Out> {
        let chosen_us = self.to_say.as_ref()?.at_us;
        let turned = turned || self.turned_first && view.faced;
        let theirs = Self::is_theirs(&self.to_say_to, view);
        let why = self
            .over_since(chosen_us)
            .or((view.nobody_here).then_some("they went without turning to you"))
            .or((turned && theirs == Some(false)).then_some("somebody else is there"));
        // Turned to it before it knows who they are: it waits for that, and not for another turn.
        self.turned_first = turned && theirs.is_none();
        if turned && why.is_none() && theirs == Some(true) {
            let say = self.to_say.take()?;
            let to = self.to_say_to.clone();
            return Some(self.asks_its_voice(say, to, now_us));
        }
        if let Some(why) = why
            && let Some(kept) = self.to_say.take()
        {
            self.lets_go(kept.id, why, now_us);
        }
        None
    }

    /// Why what it chose to say at `chosen_us` is over: a person stopped or muted it since, or a word went between them.
    fn over_since(&self, chosen_us: u64) -> Option<&'static str> {
        let over = self.over.filter(|over| chosen_us < over.at_us);
        let spoke = self.spoke_us.is_some_and(|said| chosen_us < said);
        over.map(|over| over.why)
            .or(spoke.then_some("you have spoken since"))
    }

    /// The same for what waits for room: a line to the lamp doesn't end it, nor the answer to that. Whether it still fits behind them its
    /// voice asks (`pai-mind`, a thought from before their last words). Another remark of its own does: it had the word. What found no room was
    /// over with any line, also one taken for the lamp's by mistake: 32 of 175 of a day's (29 Dec, #13165).
    fn hushed_since(&self, chosen_us: u64) -> Option<&'static str> {
        let hushed = self.hushed.filter(|over| chosen_us < over.at_us);
        let remarked = self.past.iter().any(|past| match &past.what {
            What::Said(said) => {
                said.own && said.answers.is_none() && !said.due && chosen_us < said.at_us
            }
            _ => false,
        });
        hushed
            .map(|over| over.why)
            .or(remarked.then_some("you have spoken since"))
    }

    /// Its voice is asked for what it kept, now.
    fn asks_its_voice(&mut self, mut say: pai_msgs::ActRequest, to: Who, now_us: u64) -> Out {
        say.at_us = now_us;
        self.saying.push(Saying {
            ask: say.id.clone(),
            what: say.action.what.clone(),
            at_us: now_us,
            began: false,
        });
        self.offers(say.clone(), to);
        Out::Say(Box::new(say))
    }

    fn offers(&mut self, say: pai_msgs::ActRequest, to: Who) {
        let quiet_us = self.quiet_so_far_us();
        self.offered.push_back((say, to, quiet_us));
        while self.offered.len() > MOST_KEPT {
            self.offered.pop_front();
        }
    }

    /// What it kept is said no more, and it is told why.
    fn lets_go(&mut self, ask: String, why: &str, now_us: u64) {
        let let_go = Did {
            at_us: now_us,
            ask,
            what: "say".to_owned(),
            went: format!("let go, {why}"),
        };
        self.keep_act(now_us, let_go);
    }

    /// For how long nobody has said a word. None while somebody speaks.
    fn quiet_us(&self, view: &View, now_us: u64) -> Option<u64> {
        (!speaks(&view.now)).then(|| now_us.saturating_sub(self.words_us.unwrap_or(now_us)))
    }

    /// How long the silence is that something is asked in, or that has just ended.
    fn quiet_so_far_us(&self) -> u64 {
        (self.words_us).map_or(0, |words| self.polled_us.saturating_sub(words))
    }

    /// There was no room in a silence as long as this one: the one it was asked in, `asked_in_us` by then, also where somebody speaks as the "no" comes. That
    /// counted as none, and the next try came a second later, four times in a minute (Reviewer 5 on #13196, 30 December).
    fn no_room_in(&mut self, asked_in_us: u64, view: &View, now_us: u64) {
        let quiet_us = self.quiet_us(view, now_us).unwrap_or(0);
        // A new silence says nothing of how long the last one was.
        let before = match self.only_waited && self.no_room_since != self.words_us {
            true => 0,
            false => self.not_in_us,
        };
        self.not_in_us = before.max(quiet_us).max(asked_in_us);
        self.no_room_since = self.words_us;
    }

    /// Whether there is room by now for what found none.
    ///
    /// By what it waits for: once they have stopped, which is nobody saying a word for as long as others who talk with each other are waited for
    /// ([`OTHERS_REST_US`]). Not in a gap between two of their sentences, where `pai-mind` was asked ten times in a minute. And in the
    /// same silence only after twice as long as the last time: whoever listens on the phone is silent for minutes, and whoever has said their last word is too. Nor does it have to be longer than one that wasn't enough:
    /// behind a call with a long silence in it the remark waited for one as long, and was never said (Radio's `door-phone`, #13196, 30 December).
    /// What gave way to a question of theirs (`gave_way`) has its turn behind the answer, without that.
    ///
    /// Without that, nobody has spoken for longer than it was held to be no room in.
    fn is_there_room(&self, gave_way: bool, view: &View, now_us: u64) -> bool {
        (self.quiet_us(view, now_us)).is_some_and(|quiet_us| {
            if !self.only_waited || gave_way {
                return quiet_us > self.not_in_us;
            }
            // Whoever was heard on the phone is on it until nobody has said a word for a minute ([`Self::they_stopped`]): they listen too, and ten seconds are no end of it. Not once their newest words were to
            // somebody else: in an office the room is never silent for a minute, and behind one call nothing would have gone out any more (`pai-mind` has it so as well; Builder 4 on #13392, 2 January).
            if self.on_the_phone && self.newest_to == Some(pai_msgs::SaidTo::Phone) {
                return false;
            }
            let same = self.no_room_since.is_some() && self.no_room_since == self.words_us;
            let refused = same && self.not_in_us >= OTHERS_REST_US;
            quiet_us >= OTHERS_REST_US && !(refused && quiet_us <= 2 * self.not_in_us)
        })
    }

    /// `ask` wasn't said, as others were talking. Nobody noticed anything of it, so it is kept as it was chosen. Thrown away, it was
    /// wished for again every 12 s: 290 such remarks of a day among people were 24 different things, and 16 of these were never
    /// heard (28 Dec, #13038). True when it is kept.
    fn found_no_room(&mut self, ask: &str, view: &View, now_us: u64) -> bool {
        let Some(at) = self.offered.iter().position(|(say, ..)| say.id == ask) else {
            return false;
        };
        let Some((say, to, asked_in_us)) = self.offered.remove(at) else {
            return false;
        };
        self.no_room_in(asked_in_us, view, now_us);
        self.keeps_newest(say, to, false, !view.nobody_here)
    }

    /// `ask` wasn't said, as somebody spoke first. A question of theirs is no reason to drop it: "something is burning" gave way to
    /// "what time is it?", its second wish was taken for a second answer to that, and it was never told (29 Dec, #13080). True when it
    /// is kept. Did nobody speak since its voice was asked, then that has weighed it with their words known, and that was the answer.
    fn gave_way(&mut self, ask: &str, heard: bool, view: &View) -> bool {
        let Some(at) = self.offered.iter().position(|(say, ..)| say.id == ask) else {
            return false;
        };
        let Some((say, to, _)) = self.offered.remove(at) else {
            return false;
        };
        let spoke =
            heard || speaks(&view.now) || self.words_us.is_some_and(|words| words > say.at_us);
        spoke && self.keeps_newest(say, to, true, !view.nobody_here)
    }

    /// Keeps `say`, unless what it keeps already was chosen later. True when it is kept.
    fn keeps_newest(
        &mut self,
        say: pai_msgs::ActRequest,
        to: Who,
        gave_way: bool,
        there: bool,
    ) -> bool {
        let chosen_us = |say: &pai_msgs::ActRequest| {
            let chosen = say.action.args.get(pai_msgs::MindTalk::CHOSEN_US);
            chosen.and_then(Value::as_u64).unwrap_or(say.at_us)
        };
        let before = self.for_room.take();
        if let Some(newer) = before.filter(|kept| chosen_us(&kept.say) > chosen_us(&say)) {
            self.for_room = Some(newer);
            return false;
        }
        let again = say.id.rsplit_once(AGAIN).and_then(|(_, n)| n.parse().ok());
        self.for_room = Some(ForRoom {
            again: again.unwrap_or(0),
            to,
            stepped: false,
            gave_way,
            say,
            there,
        });
        true
    }

    /// Whatever they asked is answered first.
    fn is_answered(view: &View) -> bool {
        view.talk.is_none()
            && !view.world["signals"]["line"].is_object()
            && !line_under_way(&view.world)
    }

    /// What it keeps as others were talking, once that is settled. Nobody speaks, and for longer than it was held to be no room in:
    /// its voice is asked again, which weighs it as any talk of the stream's, by what is so now, and finds the words then. Or it is
    /// let go, as what waits for a turn is ([`Self::kept_until_turned`]).
    fn kept_for_room(&mut self, view: &View, stepped: bool, now_us: u64) -> Option<Out> {
        let kept = self.for_room.as_mut()?;
        kept.stepped |= stepped;
        kept.there |= !view.nobody_here;
        let stepped = kept.stepped;
        let chosen_us = kept.chosen_us();
        let theirs = Self::is_theirs(&kept.to, view);
        // A wish doesn't say for which of them it is (Welcome, 28 Dec): asked of whoever stayed, it may be the wrong one. So it waits
        // for the other. Whoever talks with somebody looks at them: of 1,033 faces that went out of view beside others, half were
        // back within five seconds (Builder 3, 28 Dec).
        let misses = kept.to.misses_somebody(&Who::of(&view.world));
        let (gave_way, there) = (kept.gave_way, kept.there);
        let answered = Self::is_answered(view);
        // What waits for room waits for no thought: one would tell it nothing it needs (Builder 4, 30 December). A skill that has just gone out goes first.
        let room = (stepped || self.only_waited && self.skills_out.is_empty())
            && self.saying.is_empty()
            && answered
            && self.is_there_room(gave_way, view, now_us);
        let why = self
            .hushed_since(chosen_us)
            .or((view.nobody_here && there).then_some("they went before there was room for it"))
            .or((room && theirs == Some(false)).then_some("somebody else is there"));
        if let Some(why) = why {
            let kept = self.for_room.take()?;
            self.not_in_us = 0;
            self.lets_go(kept.say.id, why, now_us);
            return None;
        }
        if !room || theirs.is_none() || misses {
            return None;
        }
        let ForRoom {
            mut say, to, again, ..
        } = self.for_room.take()?;
        let first = say.id.split(AGAIN).next().unwrap_or_default();
        say.id = format!("{first}{AGAIN}{}", again + 1);
        let words = format!("{} {}", record::name(say.action.kind), say.action.what);
        self.asked.push_back((say.id.clone(), words));
        Some(self.asks_its_voice(say, to, now_us))
    }

    /// The run `ask` of a skill it picked said and did nothing, as others were talking. What it wished to remark by itself was kept
    /// then and this wasn't: on 28 December it wished 60 times to tell of the air, among people who talked, and was heard 5 times
    /// (#13080). True when it is kept.
    fn skill_found_no_room(&mut self, ask: &str, view: &View, now_us: u64) -> bool {
        let Some(at) = self
            .skills_out
            .iter()
            .position(|(fit, ..)| fit.ask() == ask)
        else {
            return false;
        };
        let Some((fit, to, chosen_us, asked_in_us)) = self.skills_out.remove(at) else {
            return false;
        };
        self.no_room_in(asked_in_us, view, now_us);
        (self.skills_wait).retain(|kept| kept.fit.skill.name != fit.skill.name);
        let kept = SkillForRoom {
            fit,
            to,
            chosen_us,
            stepped: false,
            there: !view.nobody_here,
        };
        let at = (self.skills_wait).partition_point(|other| other.chosen_us <= chosen_us);
        self.skills_wait.insert(at, kept);
        true
    }

    /// How often a wish that waits for room has found none, and for how long: nothing where it was refused once, as its act says that.
    fn no_room_so_far(again: u32, chosen_us: u64, now_us: u64) -> String {
        match again {
            0 => String::new(),
            again => format!(
                " There was none {} times in {}.",
                again + 1,
                for_how_long(now_us.saturating_sub(chosen_us))
            ),
        }
    }

    /// Whether what `fit` was picked for is so still: the skill is on, its kind is what the world says, and its maker's numbers are met.
    fn fits_still(&self, fit: &Fit, view: &View, now_us: u64) -> bool {
        let Some(skill) = (self.skills.0.iter()).find(|skill| skill.name == fit.skill.name) else {
            return false;
        };
        let own = self.own_run(skill, view, now_us).map(|(ago, _)| ago);
        let did_s = own.or_else(|| did_us(skill, view)).map(|us| us / 1_000_000);
        let is = |now: crate::fits::Skill| match &fit.step {
            Some(step) => now.steps.contains(step),
            None => true,
        };
        self.needed(view, now_us).can_be(&skill.starts, did_s)
            && skill.as_it_is(&view.world).is_some_and(is)
    }

    /// The skills it keeps as others were talking, once one is settled: its run is asked for again once there is room by the same
    /// measure as for a remark of its own ([`Self::kept_for_room`]), the longest waiting first and one in a pause.
    ///
    /// It stands until it is said or what it was picked for is over, and is asked about no more till then. Whether it is over a fact says, or its maker's
    /// numbers ([`Fit::is_told_by_the_world`]): the air is as stale for whoever comes next, and with somebody gone nobody has sat for an hour. It was let go as they
    /// went and picked anew a minute later: 60 times of 114 on 31 December (#13392). One told in words alone nothing says that of, so it is over as they go, and with any word to the lamp or of the lamp's (Quiet 2).
    fn skill_for_room(&mut self, view: &View, stepped: bool, now_us: u64) -> Option<Out> {
        self.clears(view);
        self.finds_its_wishes(view, now_us);
        let quiet = self.saying.is_empty()
            && Self::is_answered(view)
            && self.is_there_room(false, view, now_us);
        let (mut next, mut let_go_of) = (None, false);
        for mut kept in std::mem::take(&mut self.skills_wait) {
            kept.stepped |= stepped;
            kept.there |= !view.nobody_here;
            let stands = kept.fit.is_told_by_the_world();
            let theirs = Self::is_theirs(&kept.to, view);
            let went = view.nobody_here && kept.there;
            let room = quiet && (kept.stepped || self.only_waited);
            // The air is no better for somebody having asked the time, nor for what the lamp has said meanwhile: only a stop, a mute or a "wait" ends it, but one told in words alone, whose moment may be over. Any word did,
            // and of 114 let go on 31 December 54 were so, each picked anew (tests-9674 on #13392).
            let hushed = self.hushed.filter(|over| kept.chosen_us < over.at_us);
            let words = match stands {
                true => hushed.map(|over| over.why),
                false => self.over_since(kept.chosen_us),
            };
            let why = words
                .or((went && !stands).then_some("they went before there was room for it"))
                .or((!self.fits_still(&kept.fit, view, now_us)).then_some("it is no longer so"))
                .or((room && !stands && theirs == Some(false)).then_some("somebody else is there"));
            if let Some(why) = why {
                let let_go = Did {
                    at_us: now_us,
                    ask: kept.fit.ask(),
                    what: kept.fit.skill.name,
                    went: format!("let go, {why}"),
                };
                self.keep_act(now_us, let_go);
                let_go_of = true;
                continue;
            }
            let to_them = match stands {
                // Into an empty room nobody says it.
                true => !went,
                false => theirs.is_some() && !kept.to.misses_somebody(&Who::of(&view.world)),
            };
            let another = (self.began_in.as_ref()).is_some_and(|(name, spoke_us)| {
                *name != kept.fit.skill.name && *spoke_us == self.voices.last_us()
            });
            match next.is_none() && room && to_them && !another {
                true => next = Some(kept),
                false => self.skills_wait.push(kept),
            }
        }
        let Some(kept) = next else {
            if let_go_of && self.skills_wait.is_empty() && self.for_room.is_none() {
                self.not_in_us = 0;
            }
            return None;
        };
        let SkillForRoom {
            mut fit,
            to,
            chosen_us,
            ..
        } = kept;
        self.began_in = Some((fit.skill.name.clone(), self.voices.last_us()));
        fit.again += 1;
        fit.asked_us = now_us;
        let words = fit.words();
        self.asked.push_back((fit.ask(), words.clone()));
        self.picked(&fit, words, now_us);
        self.skill_begins(fit.clone(), to, chosen_us);
        Some(Out::Fits(Box::new(fit)))
    }

    /// Tells the thinking that the skill of `fit` is about to begin, as an act of its own.
    fn picked(&mut self, fit: &Fit, words: String, now_us: u64) {
        let act = Act {
            did: Did {
                at_us: now_us,
                ask: fit.ask(),
                what: fit.skill.name.clone(),
                went: PICKED.to_owned(),
            },
            asked: Some(words),
            times: 1,
        };
        self.happens(now_us, now_us, What::Act(act));
    }

    /// Keeps `say` as what found no room.
    #[cfg(test)]
    pub(crate) fn keeps_for_room(&mut self, say: pai_msgs::ActRequest) {
        self.keeps_newest(say, Who::default(), false, true);
    }

    fn skill_begins(&mut self, fit: Fit, to: Who, chosen_us: u64) {
        let quiet_us = self.quiet_so_far_us();
        self.skills_out.push_back((fit, to, chosen_us, quiet_us));
        while self.skills_out.len() > MOST_KEPT {
            self.skills_out.pop_front();
        }
    }

    /// Whether it was told that words said for `decision` were cut short: then it knows what "the rest" is.
    fn was_cut(&self, decision: &str) -> bool {
        self.past.iter().any(|past| {
            matches!(&past.what, What::Said(said) if said.cut
                && (said.ask.as_deref())
                    .and_then(|ask| ask.strip_prefix(decision))
                    .is_some_and(|part| part.starts_with('-')))
        })
    }

    /// What memory tells `last` of anybody it has told of, at `wall_ms` by the clock and `now_us` on the bus: of a line that they left
    /// there (contract 0.527) neither it nor what the lamp said to it is told any more, as in what is told of them. With it
    /// still in the time so far the lamp brought it up in 6 visits of 8, without it in none (#13038, 28 Dec). Held for as long as
    /// the line itself is, for memory tells of the newest few alone.
    /// Its own notes can have it too ("ask about the knee, later"), and each step is given the last one's and writes them on. As the
    /// mark comes they are let go of once, whatever they say, and the next step writes them from what it is told then (Brain Loop,
    /// #13038, 28 Dec). Memory calls it so some minutes after the talk, mostly while they are away.
    pub fn they_left(
        &mut self,
        last: impl IntoIterator<Item = pai_msgs::LastLine>,
        wall_ms: u64,
        now_us: u64,
    ) {
        for left in last.into_iter().filter(|line| line.left) {
            // Memory wrote it down once it was answered: theirs is the newest with these words that was said by then.
            let by_us = now_us.saturating_sub(wall_ms.saturating_sub(left.at_unix_ms) * 1_000);
            let words = pai_msgs::memory_told::as_told(&left.heard);
            let theirs = self.past.iter().rev().find_map(|past| match &past.what {
                What::Heard(heard)
                    if past.at_us <= by_us
                        && pai_msgs::memory_told::as_told(&heard.text) == words =>
                {
                    Some(heard.line.clone())
                }
                _ => None,
            });
            if let Some(theirs) = theirs
                && self.left.insert(theirs)
            {
                self.left_at_us = Some(now_us);
            }
        }
        if self.left_at_us == Some(now_us) {
            self.conversation.lets_go_of_notes();
            self.notes.clear();
        }
        let past = &self.past;
        self.left.retain(|line| {
            (past.iter())
                .any(|past| matches!(&past.what, What::Heard(heard) if heard.line == *line))
        });
    }

    /// Whether `what` belongs to a line that they left there.
    fn is_left(&self, what: &What) -> bool {
        let line = match what {
            What::Heard(heard) => Some(&heard.line),
            What::Said(said) => said.answers.as_ref(),
            What::Left { line, .. } => Some(line),
            What::World(_) | What::Looked(_) | What::Act(_) | What::Found(_) => None,
        };
        line.is_some_and(|line| self.left.contains(line))
    }

    /// What came to the stream after `after_us` (all of it for none) and by `by_us`, each thing once,
    /// oldest first, with when it was and what came of it: what was said by both sides, the lamp's own
    /// acts, and what the world said. What this moment tells as new, with all its fields, isn't told
    /// twice. An act of its own, or words of its own, again with nothing else between is told once, with
    /// all it came to.
    /// `voice` is what the voice does with a line left to it: in the newest step it is answering them
    /// now, in the history it answered them (0 of 30 wished again so; "answered" in both, 3).
    /// `new` are the lines the moment tells as new by themselves.
    fn happened(
        &self,
        after_us: Option<u64>,
        by_us: u64,
        voice: &str,
        new: &[String],
    ) -> Vec<(u64, String)> {
        (self.happened_in_lines(after_us, by_us, voice, new).iter())
            .map(|line| (line.at_us, line.words()))
            .collect()
    }

    /// The same with when each was taken in.
    fn happened_in_lines(
        &self,
        after_us: Option<u64>,
        by_us: u64,
        voice: &str,
        new: &[String],
    ) -> Vec<Line> {
        let within = |past: &&Happening| {
            past.came_us <= by_us
                && after_us.is_none_or(|after| past.came_us > after)
                && !self.is_left(&past.what)
        };
        let mut all: Vec<(bool, bool, Line)> = Vec::new();
        for (n, past) in (self.past.iter().enumerate()).filter(|(_, past)| within(past)) {
            let news = past.is_news();
            let line = |what: String| Line::of((past.at_us, past.came_us), what);
            let told = match &past.what {
                What::World(what) | What::Looked(what) => line(what.clone()),
                What::Found(found) => line(found.told()),
                What::Heard(heard) if new.contains(&heard.line) => continue,
                What::Heard(heard) => {
                    // `pai-call`'s word on it stands, whenever it came.
                    let who = match heard.to_lamp {
                        Some(true) => "they said to you",
                        _ => self
                            .addressed_to(&heard.line)
                            .unwrap_or(if heard.to_lamp.is_some() {
                                "heard in the room"
                            } else {
                                "they said"
                            }),
                    };
                    let doubted = match self.doubted.contains(&heard.line) {
                        true => DOUBTED,
                        false => "",
                    };
                    line(format!("{who}: \"{}\"{doubted}", quoted(&heard.text)))
                }
                What::Said(said) => {
                    let after = self.past.iter().skip(n + 1);
                    let after = after.filter_map(|later| match &later.what {
                        What::Said(later) => Some(later.text.as_str()),
                        _ => None,
                    });
                    let (heard, unheard) = match said.heard {
                        Some(heard) => pai_mind::held::parts(&said.text, heard, after),
                        None => (said.text.as_str(), ""),
                    };
                    // None of it heard, and said after all: that later line tells it.
                    if heard.is_empty() && unheard.is_empty() {
                        continue;
                    }
                    let ends = by_both_ends(heard).filter(|_| !said.cut);
                    let heard = ends.unwrap_or_else(|| quoted(heard));
                    let mut told = pai_mind::held::you_said(&heard, &quoted(unheard), said.cut);
                    // As any other of its lines it left the thinking with half of it: "the oven timer rang" went on in its
                    // notes, and 39 s later it told them once more (#13006, 27 Dec).
                    if said.due && !said.cut && self.unanswered_call != Some(said.at_us) {
                        told.push_str(TOLD_THEM);
                    }
                    Line {
                        came_to: vec![(String::new(), 1)],
                        ..line(told)
                    }
                }
                What::Act(act) => Line {
                    came_us: past.came_us,
                    ..act.line(past.at_us)
                },
                What::Left { what, line: to } => Line {
                    came_to: vec![(self.why_left(to, voice), 1)],
                    ..line(format!("your talk: {}", quoted(what)))
                },
            };
            // The cup goes, comes back and goes again: three finds, and the last is none of the first (Reviewer 5 on #13331, 31 December).
            let each = news || matches!(past.what, What::Looked(_));
            all.push((news, each, told));
        }
        all.sort_by_key(|(.., line)| line.at_us);
        let mut told: Vec<Line> = Vec::new();
        // Where the lamp's own doing since the last news begins.
        let mut own = 0;
        for (news, each, line) in all {
            let again = (own..told.len()).find(|n| !each && told[*n].what == line.what);
            let line = match again {
                Some(n) => {
                    let mut known = told.remove(n);
                    known.take(line);
                    known
                }
                None => line,
            };
            told.push(line);
            if news {
                own = told.len();
            }
        }
        told
    }

    /// Whether anything happened to the lamp after `after_us` and by `by_us`, beside its own doing.
    fn news(&self, after_us: Option<u64>, by_us: u64) -> bool {
        (self.past.iter())
            .filter(|past| {
                past.came_us <= by_us && after_us.is_none_or(|after| past.came_us > after)
            })
            .any(Happening::is_news)
    }

    /// How many of the lines that wait are told with all their fields, the newest; those before them by their words and whom they were for alone. Of what was gathered with nobody there it is
    /// every one: who said it and how sure its reader was would else be told to no thought (tests-9674 on #13331, 31 December).
    fn lines_whole(&self) -> usize {
        match self.gathered_us {
            Some(_) => KEPT_UNTOLD,
            None => MOST_PER_MOMENT,
        }
    }

    /// The history as it is sent: each entry's words, what had happened by then since the one before
    /// it, and its record, which only the page of the day is made from. An entry says the time and not how long ago, so it reads the same at the
    /// next step: the service needn't read it anew, nor the day's record keep it again.
    pub fn history(&self) -> Vec<(String, String)> {
        let mut after_us = None;
        let mut told = Vec::new();
        for entry in &self.conversation.history {
            let voice = "answered them";
            let happened = self.happened_in_lines(after_us, entry.until_us, voice, &self.line_ids);
            let mut text = entry.words(happened.is_empty());
            // An act it did over and over is counted in the list itself.
            let still = !happened.is_empty() && entry.actions.is_empty() && entry.times > 1;
            let quiet = still.then(|| entry.quiet());
            if happened.is_empty() && entry.actions.is_empty() {
                text.push_str(" nothing new, and you did nothing.");
            } else if happened.is_empty() {
                text.push_str(" nothing new.");
            }
            for line in happened {
                let what = line.words();
                match entry.began.and_then(|began| began.minute_of(&line)) {
                    Some(at) => text.push_str(&format!("\n  - {at}: {what}")),
                    None => text.push_str(&format!("\n  - {what}")),
                }
            }
            if let Some(quiet) = quiet {
                text.push_str(&format!("\n  - {quiet}"));
            }
            told.push((text, entry.answer.clone()));
            after_us = Some(entry.until_us);
        }
        told
    }

    /// Why a talk of its own to the line `to` wasn't said, by what is known of that line now: whom it was
    /// for, and what the voice made of it. `voice` is what the voice does with one it answers. The step's own
    /// "for me" is no word on either: it was told that its voice had answered a line said to somebody else,
    /// and wished the same again (the laptop team's busy room, 26 Dec).
    fn why_left(&self, to: &str, voice: &str) -> String {
        let of = |(line, _): &&(String, Became)| line == to;
        let called = self.called.iter().find(|(line, _)| line == to);
        match (self.answered.iter().find(of), called) {
            (Some((_, Became::Stop)), _) => "not said: they asked you to stop".to_owned(),
            (Some((_, Became::Nothing)), _) => {
                "not said, and your voice said nothing to it".to_owned()
            }
            (Some((_, Became::Answered)), _) => format!("not said, your voice {voice}"),
            (None, Some((_, called))) if called.open && voice == ANSWERS_NOW => {
                format!("not said, your voice {voice}")
            }
            // No word came of it, as when `pai-mind` began again.
            (None, Some((_, called))) if called.open => {
                "not said, as that was your voice's to answer".to_owned()
            }
            (None, Some(_)) => "not said: that wasn't said to you".to_owned(),
            (None, None) => "not said: whether that was said to you isn't known yet".to_owned(),
        }
    }

    /// How long the history is, in characters.
    pub fn chars(&self) -> usize {
        (self.history().iter())
            .map(|(line, answer)| line.len() + answer.len())
            .sum()
    }

    /// Lets go of what happened by `until_us`, once the page of the day has it. A skill's run still under way
    /// stays: let go, it was offered again while it ran, and its end found no pick to be told of.
    pub(crate) fn paged(&mut self, until_us: u64) {
        // A line from before a fresh conversation is in this one's page now, told for as long as it
        // lasts: what was withheld for it stays withheld (Reviewer 4).
        if let Some(carried) = self.carried_us
            && (self.told_at_by(until_us)).any(|at_us| at_us <= carried)
        {
            self.carried_us = None;
        }
        self.past.retain(|past| {
            let under_way = matches!(&past.what, What::Act(act) if act.did.went == PICKED);
            past.came_us > until_us || under_way
        });
    }

    /// The newest line it had been told by `at_us`, by its `hearing/line` id: the one a step means that
    /// answers somebody in a moment with no new line.
    fn heard_last(&self, at_us: u64) -> Option<&str> {
        let before = |past: &&Happening| past.came_us <= at_us;
        (self.past.iter().rev().filter(before)).find_map(|past| match &past.what {
            What::Heard(heard) => Some(heard.line.as_str()),
            _ => None,
        })
    }

    /// Whether `line` was a "stop" or a "wait": said to the lamp, though it opens nothing.
    fn asked_to_be_quiet(&self, line: &str) -> bool {
        (self.answered.iter()).any(|(of, became)| of == line && *became == Became::Stop)
            || self.whom.get(line).is_some_and(|(_, stop)| *stop)
    }

    /// Whom a line was said to, where that is known.
    fn whom(&self, line: &str) -> Option<&pai_msgs::SaidTo> {
        let newest = self.said_to.iter().find(|(of, _)| of == line);
        newest.map_or_else(
            || self.whom.get(line).and_then(|(to, _)| to.as_ref()),
            |(_, to)| Some(to),
        )
    }

    /// Keeps that beside each line that has happened. What was said of it last counts, also that it was for the lamp after all.
    fn keep_whom(&mut self) {
        let mut kept = std::collections::HashMap::new();
        for past in &self.past {
            let What::Heard(heard) = &past.what else {
                continue;
            };
            let line = &heard.line;
            if kept.contains_key(line) {
                continue;
            }
            let to = self.said_to.iter().find(|(of, _)| of == line);
            let stop =
                (self.answered.iter()).any(|(of, became)| of == line && *became == Became::Stop);
            let now = (to.map(|(_, to)| *to), stop);
            // A verdict that says neither whom it was for nor that it was for the lamp takes nothing back: each list keeps its own newest.
            let called = |(of, called): &(String, pai_msgs::Called)| of == line && called.open;
            let known = now.0.is_some() || stop || self.called.iter().any(called);
            let whom = match self.whom.remove(line) {
                Some(before) if !known => before,
                _ => now,
            };
            kept.insert(line.clone(), whom);
        }
        self.whom = kept;
    }

    /// Whether nobody has answered what the lamp said at `said_us`. Any words are the last said here, but an answer
    /// is what was said to it: by `pai-call`'s word on each line heard since, a "stop" or a "wait" too, which opens
    /// nothing. One not judged yet may be the answer.
    fn no_answer_since(&self, said_us: u64) -> bool {
        if self.heard_us.is_none_or(|heard| heard < said_us) {
            return true;
        }
        let mut since = (self.past.iter())
            .filter(|past| past.came_us >= said_us)
            .filter_map(|past| match &past.what {
                What::Heard(heard) => Some(match self.asked_to_be_quiet(&heard.line) {
                    true => Some(true),
                    false => heard.to_lamp,
                }),
                _ => None,
            })
            .peekable();
        // Its own words gone from the list, an answer to them may be gone too.
        let told =
            |past: &Happening| matches!(&past.what, What::Said(said) if said.at_us == said_us);
        self.past.iter().any(told)
            && since.peek().is_some()
            && since.all(|to_lamp| to_lamp == Some(false))
    }

    /// The stream must have the words. After a restart a time alone doesn't
    /// say what they were for. The room can change while the model is answering.
    fn unanswered(&self, view: &View, now_us: u64) -> Option<u64> {
        let (at, _) = view.rang.as_ref()?;
        (*at > self.called_again_us
            && *at <= now_us
            && self.spoke_us == Some(*at)
            && self.no_answer_since(*at)
            && self.over.is_none_or(|over| over.at_us < *at)
            && !view.world["signals"]["due"].is_object()
            && !view.world["signals"]["line"].is_object()
            && view.talk.is_none())
        .then_some(*at)
    }

    /// The scheduled call of `call_us` woke nobody: it stays a line of the lamp's that nobody has answered.
    fn nobody_had(&mut self, call_us: u64) {
        for past in &mut self.past {
            if let What::Said(said) = &mut past.what {
                said.due &= said.at_us != call_us;
            }
        }
        self.spoke_own |= self.spoke_us == Some(call_us);
    }

    /// How the world stands, as a thought is told it: what's its own to say goes in between.
    fn world_told(&self, cause: Cause, view: &View, now_us: u64) -> Text {
        let cause = format!("A new moment ({}).\n", cause_name(cause));
        let weighed = if !self.is_asked(view, now_us) {
            crate::weigh::WEIGHED
        } else if !view.waits_for_it() && self.weigh.is_due() {
            crate::weigh::NEW
        } else {
            ""
        };
        let owes = view.all_it_owes();
        write(
            OWN,
            &[
                Say::Own(&cause),
                Say::Is(Fact::Time),
                Say::Is(Fact::Routines),
                Say::Is(Fact::Picture),
                Say::Is(Fact::Who),
                Say::Is(Fact::NowButTouch),
                Say::Own(&self.whose_time(view, now_us)),
                Say::Own(weighed),
                Say::Is(Fact::Hand),
                Say::From(WORLD, &self.under_way(view, now_us)),
                Say::Is(Fact::InNeed),
                Say::Is(Fact::Talk),
                Say::Is(Fact::Owes),
                Say::Is(Fact::Timers),
                Say::Own(if owes.is_empty() { "" } else { THE_REST }),
                Say::Is(Fact::WaitsFor),
                Say::Own(&self.eyes_told(view, now_us)),
            ],
            &view.as_world(now_us, &owes),
        )
    }

    /// Whether what somebody or something did begins a thought by itself ([`crate::weigh::ANSWERED`]).
    fn begins_by(&self, did: &str) -> bool {
        crate::weigh::ANSWERED.contains(&did)
            && !(did == crate::weigh::THE_LIGHT && self.by_the_light)
    }

    /// The whole moment the model is told.
    fn moment(&self, cause: Cause, view: &View, now_us: u64, shown: usize) -> Text {
        let mut text = self.world_told(cause, view, now_us);
        // What it waits for the end of, and has heard nothing of that goes on: it could wait for ever for a call that never was one, or that it hasn't heard since it began anew.
        let unheard = [(On::Call, self.on_the_phone), (On::Talk, self.they_talk)];
        let unheard: Vec<On> = (unheard.into_iter())
            .filter_map(|(on, heard)| (!heard).then_some(on))
            .collect();
        // In an office the room is never silent for a minute, so a call there is over for the wait long after they have turned to somebody else.
        let turned_from_it = self.on_the_phone
            && matches!(self.newest_to, Some(to) if to != pai_msgs::SaidTo::Phone);
        text.push_str(
            &self
                .waits_for
                .words(&self.come(view), &unheard, turned_from_it, now_us),
        );
        if !self.events.is_empty() {
            text.now_from("world/event")
                .push_str("Events since the last moment:\n");
            // Every one that waits: of what was gathered none may be missing (the product owner on #13331, 31 December: "make sure we don't lose any information").
            for (at_us, what) in &self.events {
                let when = ago(now_us.saturating_sub(*at_us));
                text.push_str(&format!("  - {when}: {}\n", who_is_out_of_view(what, view)));
            }
        }
        if !self.lines.is_empty() {
            text.now_from(WORLD)
                .push_str("Heard since the last moment:\n");
            text.push_str(&told_lines(&self.lines_told(), now_us, self.lines_whole()));
        }
        let again = self.again_told();
        if !again.is_empty() {
            text.now_from(WORLD)
                .push_str("A line you were told before, now read a second time and better:\n");
            text.push_str(&told(&again, now_us));
        }
        text.now_from(OWN);
        if let Some(newest) = self.recent.back().filter(|_| shown > 0) {
            // The pictures go with this moment, after its words (`Conversation::ask_seeing`), and
            // with no other. Beside them, what the stream last said it saw: what is new in front
            // of it is what differs (the PM's 21:18 on #12464, item 1: pictures held up to it
            // went unremarked).
            let newest_ago = ago(now_us.saturating_sub(newest.at_us));
            // Only if the head is there still: another thought may have run meanwhile. Else what it saw is told in words ([`Fresh::met`]).
            if (self.place_waits).is_some_and(|pose| crate::describe::same_place(pose, newest.pose))
            {
                text.push_str(A_NEW_PLACE);
            }
            let before = self.beside_the_newest(shown);
            let of = before.map(|before| ago(now_us.saturating_sub(before.at_us)));
            let sides: Vec<_> = (self.seen_round().iter())
                .map(|side| ago(now_us.saturating_sub(side.at_us)))
                .collect();
            text.push_str(&if !sides.is_empty() {
                format!(
                    "{} pictures from your camera are attached: what you saw as you looked round, as far as your head went to {} ({}), then \
                     the newest, with your head back ({newest_ago}).\n",
                    if sides.len() == 1 { "Two" } else { "Three" },
                    if sides.len() == 1 { "the side" } else { "each side" },
                    sides.join(", then ")
                )
            } else if let Some(of) = of.as_ref().filter(|_| shown == 1) {
                format!(
                    "Two pictures from your camera are attached: the one of {of}, then the newest ({newest_ago}).\n"
                )
            } else if let Some(of) = &of {
                format!(
                    "{} pictures from your camera are attached: the one of {of}, then the last {shown}, oldest first, about \
                     a third of a second apart; the last is the newest ({newest_ago}).\n",
                    shown + 1
                )
            } else if shown == 1 {
                format!("Your camera's newest picture is attached ({newest_ago}).\n")
            } else {
                format!(
                    "Your camera's last {shown} pictures are attached, oldest first, about a \
                     third of a second apart; the last is the newest ({newest_ago}).\n"
                )
            });
            if let Some(seeing) = &self.last_seeing {
                let words: String = seeing.what.chars().take(SAID_CHARS).collect();
                let when = match before {
                    Some(_) => "in the first".to_owned(),
                    None => format!("before, {}", ago(now_us.saturating_sub(seeing.at_us))),
                };
                text.push_str(&format!(
                    "What you saw {when}: \"{}\"\n",
                    words.replace('"', "'").replace(['\n', '\r'], " ")
                ));
            }
        }
        if shown == 0 {
            text.push_str("No picture from your camera comes with this moment.\n");
            // Held back for the words' sake: what it saw stands in for it, as old as it is.
            if let Some(seeing) = (self.last_seeing.as_ref()).filter(|_| self.sees()) {
                let words: String = seeing.what.chars().take(SAID_CHARS).collect();
                text.push_str(&format!(
                    "What you saw before, {}: \"{}\"\n",
                    ago(now_us.saturating_sub(seeing.at_us)),
                    words.replace('"', "'").replace(['\n', '\r'], " ")
                ));
            }
        }
        if let Some(failed) = self.look_failed_us {
            text.push_str(&format!(
                "You tried to look again {}, and got no picture.\n",
                ago(now_us.saturating_sub(failed))
            ));
        }
        if self.let_go > 0 {
            text.push_str(&format!(
                "({} more since the last moment, not kept)\n",
                self.let_go
            ));
        }
        let since = self.conversation.until_us();
        // Of a long talk that has stopped only the newest lines are told above: what was said before them is told here, in its place.
        let newest = self.line_ids.len().saturating_sub(self.lines_whole());
        let mut happened = self.happened(since, now_us, ANSWERS_NOW, &self.line_ids[newest..]);
        happened.extend(self.not_said_yet());
        happened.extend(self.not_found_yet());
        happened.sort_by_key(|(at_us, _)| *at_us);
        // Said plainly when nothing came, so a quiet room reads as quiet (the PM's 13:46). A
        // picture alone is no news: the camera streams, as eyes do.
        if self.events.is_empty()
            && self.lines.is_empty()
            && again.is_empty()
            && self.let_go == 0
            // Said over an answer, a move that failed or what a look-up brought, it was untrue: they stand below.
            && self.looking.is_empty()
            && !(self.past.iter())
                .filter(|past| since.is_none_or(|after| past.came_us > after))
                .any(Happening::is_told)
            // An unanswered call carries its own elapsed time below. The last step
            // may have ended just now even when nobody has stirred for a while.
            && self.unanswered(view, now_us).is_none()
            // Somebody has spoken, or speaks still, and none of it is read yet.
            && (self.voices.last_us()).is_none_or(|words| since.is_none_or(|after| words <= after))
            && let Some(last) = self.last_whole_us
        {
            // With a new picture, only the picture may be new: never "nothing new" over it. What somebody did and what turned come with no event, and "nothing happened" was untrue over them.
            text.push_str(&if let Some(did) = self.deed_waits {
                format!(
                    "New since your last step ({}): {}, as told above.\n",
                    ago(now_us.saturating_sub(last)),
                    crate::weigh::told(did)
                )
            } else if shown == 0 {
                format!(
                    "Nothing new since your last step ({}).\n",
                    ago(now_us.saturating_sub(last))
                )
            } else {
                format!(
                    "Nothing heard or happened since your last step ({}); only the picture is new.\n",
                    ago(now_us.saturating_sub(last))
                )
            });
        }
        // A long quiet with someone there is something to notice too.
        if view.people > 0
            && let Some(words) = self.words_us
            && now_us.saturating_sub(words) >= QUIET_TOLD_AFTER.as_micros() as u64
        {
            text.now_from(WORLD).push_str(&format!(
                "Nothing has been said for {}.\n",
                for_how_long(now_us.saturating_sub(words))
            ));
        }
        text.now_from(OWN);
        // Whose the rest of a cut answer is. It can end, so it is told here and in no step before.
        if (view.keeps.iter()).any(|decision| self.was_cut(decision)) {
            text.push_str(KEEPS_THE_REST);
        }
        // Its own words were the last said: a fact, so it can leave the others their turn. Told it,
        // the stream spoke again within 10 s of its answer in none of 120 talks, not 19, and asked
        // the same thing twice in none, not 12 (core-loop-m2 on #12464, 24 Dec).
        // Not while it speaks: a line of it is told once it is over, so in the middle of a story this counted from the line before.
        if let Some(said) = self.spoke_us
            && self.no_answer_since(said)
            && !its_voice_speaks(&view.now)
        {
            // From when it was silent again: some lines are told as they begin.
            let until = self.voice_us.map_or(said, |out| out.max(said));
            let when = ago(now_us.saturating_sub(until));
            let last = self.heard_us.is_none_or(|heard| heard < said);
            // Nobody owes an answer to a timer's line or to one a computer had it read out.
            let own = self.spoke_own || self.unanswered_call == Some(said);
            text.now_from(WORLD).push_str(&match (own, last) {
                (true, true) => format!("You spoke last, {when}, and nobody has answered yet.\n"),
                (true, false) => format!(
                    "You spoke {when}, and nobody has answered yet: what you heard since wasn't said to you.\n"
                ),
                (false, true) => format!(
                    "The last words here, {when}, were said in your voice for a timer, a skill or a computer.\n"
                ),
                (false, false) => String::new(),
            });
        }
        text.now_from(OWN);
        if !self.notes.is_empty() {
            // Asked: its page is memory's, and nothing here knows yet that it has them.
            let old = (self.notes.front())
                .is_some_and(|(at, _)| now_us.saturating_sub(*at) > NOTES_KEEPS.as_micros() as u64);
            text.push_str(match old {
                false => "Notes you asked to be kept in the last 10 minutes:\n",
                true => "Notes you asked to be kept:\n",
            });
            for (at_us, what) in &self.notes {
                let words: String = what.chars().take(SAID_CHARS).collect();
                text.push_str(&format!(
                    "  - {}: \"{}\"\n",
                    ago(now_us.saturating_sub(*at_us)),
                    words.replace('"', "'").replace(['\n', '\r'], " ")
                ));
            }
        }
        if !view.kept.is_empty() {
            text.push_str("Moments you chose to keep for good, oldest first:\n");
            for kept in &view.kept {
                text.push_str(&format!("  - {kept}\n"));
            }
        }
        text.now_from(OWN_LIST);
        if !happened.is_empty() {
            text.push_str(match since {
                Some(_) => "What has happened since, oldest first:\n",
                None => "What has happened, oldest first:\n",
            });
        }
        for (at_us, what) in happened {
            let when = ago(now_us.saturating_sub(at_us));
            text.push_str(&format!("  - {when}, {what}\n"));
        }
        text.now_from(OWN);
        if let Some(kept) = &self.to_say {
            text.push_str(&format!(
                "You keep this to say when they turn to you: \"{}\".\n",
                quoted(&kept.action.what)
            ));
        }
        if let Some(kept) = &self.for_room {
            text.push_str(&format!(
                "You keep this until there is room for it, and your voice says it then by itself: \"{}\".{}\n",
                quoted(&kept.say.action.what),
                Self::no_room_so_far(kept.again, kept.chosen_us(), now_us)
            ));
        }
        for kept in &self.skills_wait {
            text.push_str(&format!(
                "You keep this until there is room for it, and it begins then by itself: {}.{}\n",
                kept.fit.words(),
                Self::no_room_so_far(kept.fit.again, kept.chosen_us, now_us)
            ));
        }
        if !view.asked.is_empty() {
            text.now_from("memory/page")
                .push_str(&view.asked.join("\n"));
            text.now_from(OWN)
                .push_str(&format!(" {}\n", crate::day::GO_BY_IT));
        }
        text
    }

    /// Whether the stream holds any picture the next moment could show.
    pub fn sees(&self) -> bool {
        !self.recent.is_empty()
    }

    /// The moves and the light of the step under way, once they are written and it was asked for them first: they needn't wait for the
    /// record behind them. Only where nothing in it is somebody's or goes with words, as the whole step would leave them alone too:
    /// what it wants to say, look up or hand on waits for all of it. None while there is nothing to tell, or once it is told.
    fn goes_early(&self, view: &View, now_us: u64) -> Option<Vec<pai_msgs::ActRequest>> {
        let running =
            (self.running.as_ref()).filter(|one| one.acts_first && one.early.is_none())?;
        let text = running.call.came().acts?;
        // Whoever may be in need is thought of first.
        if running.asked_of.is_none() || running.rang_us.is_some() || running.withheld.is_some() {
            return Some(Vec::new());
        }
        let better = (running.again.iter()).rfind(|(_, _, what)| matches!(what, Reread::Words(_)));
        let better = better.map(|(_, line, _)| line);
        let (told, cause) = ((&running.line_ids[..], running.whole), running.cause);
        let record = record::parse(&text)
            .and_then(|record| answered(record, told, better, cause, &running.cause_id));
        let Ok(mut record) = record else {
            return Some(Vec::new());
        };
        // The numbers of what stands behind it would be others than in the whole.
        if running.is_another_light(view) && !record::without_steps_of_light(&mut record).is_empty()
        {
            return Some(Vec::new());
        }
        let called =
            |line: &str| (self.called.iter()).any(|(id, called)| id == line && called.open);
        // Something they asked for, in a line that no verdict has as the lamp's yet: the whole says whose it is, behind the actions, and
        // leaves it to the voice. Gone out here, it was done twice (Stage on #13122).
        let not_known =
            |action: &record::Action| (action.answers.as_deref()).is_some_and(|line| !called(line));
        if record.actions.iter().any(not_known) {
            return Some(Vec::new());
        }
        let looked_for = |line: &str| self.looked_for.iter().any(|of| of == line);
        let written: Vec<_> = (record.actions.iter())
            .map(|action| (action.kind, action.what.clone()))
            .collect();
        let (record, _, _) = its_own(record, None, called, looked_for, None, false);
        // What stood before a move is the voice's now, and may be its own again by the end: the move would have its number, and its
        // words be taken for asked already and heard by nobody (Mood 2 on #13122).
        let moved_up = |(n, action): (usize, &record::Action)| {
            is_shown(action) && written.get(n) != Some(&(action.kind, action.what.clone()))
        };
        if record.actions.iter().enumerate().any(moved_up) {
            return Some(Vec::new());
        }
        let alone = |action: &record::Action| {
            let kept = [ActionKind::Note, ActionKind::Intention];
            action.answers.is_none() && (is_shown(action) || kept.contains(&action.kind))
        };
        if !record.actions.iter().all(alone) {
            return Some(Vec::new());
        }
        let step = ThoughtStep {
            id: step_id(&self.run, running.id),
            at_us: running.at_us,
            seen_at_us: running.seen_at_us,
            last_saw: None,
            felt: None,
            attends: None,
            withheld: running.withheld,
            forgot_us: Some(running.forgot_us),
            cause: running.cause,
            cause_id: running.cause_id.clone(),
            answers: record.answers,
            actions: record.actions,
        };
        let shown = (step.actions.iter().enumerate()).filter(|(_, action)| is_shown(action));
        Some(
            shown
                .map(|(n, action)| request(&step, n, action, now_us))
                .collect(),
        )
    }

    /// Whether its voice has answered a line since `since_us`, or one was said to it, as far as is known by now.
    fn has_talked(&self, since_us: u64) -> bool {
        (self.past.iter().rev())
            .take_while(|past| past.came_us > since_us)
            .any(|past| match &past.what {
                What::Said(said) => said.answers.is_some(),
                What::Heard(heard) => {
                    (self.said_to_it(&heard.line)).unwrap_or(heard.to_lamp == Some(true))
                }
                _ => false,
            })
    }

    /// Whether the line `id` was said to the lamp, once that is known for good or its name was heard in it.
    fn said_to_it(&self, id: &String) -> Option<bool> {
        let (_, called) = self.called.iter().find(|(line, _)| line == id)?;
        Some(called.open)
    }

    /// The lines waiting that were said to the lamp: by their verdict, and as long as there is none by whether they were turned to it.
    fn words_to_it(&self) -> impl Iterator<Item = &String> {
        self.line_ids.iter().filter(|id| {
            self.said_to_it(id)
                .unwrap_or_else(|| self.faced.as_ref() == Some(*id))
        })
    }

    /// Lets the step under way go where somebody has said something to the lamp and that step has no such words: nobody waits for it, and
    /// theirs would stand behind it. That was 1.8 s in the middle and 3.4 for one line in ten (57 lines among people, 29 Dec, #13122). Never one
    /// that has words said to it, so that each of those is thought to its end however much is said. By the verdict alone: people at the desk
    /// say a hundred lines an hour to each other with a face its way, and by that each of them would end a step (Quiet on #13122). What it was told stays for the
    /// next, with what is to be looked at; and what the step before it saw is still the newest that was seen.
    fn theirs_first(&mut self, view: &View, now_us: u64) -> Option<Out> {
        let running = self.running.as_ref()?;
        // Begun by a line said facing it that was for somebody else, as is known by now: that one waits for nothing here.
        let theirs = |id: &String| self.said_to_it(id) != Some(false);
        // Its move has gone out: the next would know nothing of it, and only the rest of its record is still to come (Stage and Quiet there).
        let moved = running.early.as_ref().is_some_and(|acts| !acts.is_empty());
        let nobody_waits =
            !moved && !running.for_them.iter().any(theirs) && running.rang_us.is_none();
        let said = (self.line_ids.iter()).any(|id| self.said_to_it(id) == Some(true));
        if !nobody_waits || !view.awake || view.pages_out || !said {
            return None;
        }
        let running = self.running.take()?;
        self.last_look.clone_from(&running.before.0);
        self.to_look_at |= running.before.1;
        self.pending = true;
        self.due_us = Some(now_us);
        Some(running.cut("theirs_first"))
    }

    /// Somebody has said something, and the step just before looked: then this one goes by what that one saw, and is there sooner. Any new
    /// picture has the model's service read the whole opening anew, 1.1 s to the first word where it is 0.34 without (29 Dec, #12192).
    /// The next step looks again, however much is said. Who has come since is seen, not guessed from words of before they were there.
    fn goes_by_what_it_saw(&self, view: &View) -> bool {
        let now = Who::of(&view.world);
        // A line that waits says nothing of what began the step: something fell while two others talked. And where something fell and
        // then they asked "what was that?", the words are the newest cause, and it looks all the same.
        // By its verdict too: the world tells a call without its line, often before the words, and then no change brings them (Stage).
        // Alone, any line begins a step: whose it is, it doesn't know, and looks.
        self.words_to_it().next().is_some()
            && !self.to_look_at
            && self.last_seeing.is_some()
            // The thought behind a talk is the only one sure to come, and nobody waits for that: what it saw may be a quarter of an hour old, and it looks, at what they held up or put
            // down meanwhile (Reviewer 5 on #13196, 30 December).
            && (!self.only_waited || view.waits_for_it())
            && (self.last_look.as_ref()).is_some_and(|(who, somebody)| {
                (*somebody || !view.sees_somebody()) && now.0.iter().all(|one| who.has(one))
            })
    }

    /// How many of the newest pictures this moment shows. While somebody is here or in view, all of them when something moves in them,
    /// someone spoke, or a change began the step (a touch, someone arriving), so the model sees the movement; the newest alone when
    /// nothing changes; none without one of now. With nobody here the newest alone, whatever began the step: a picture that differs shows
    /// the lamp's own head or its breath, and a noise is in none of the ten. In two hours alone nearly nine in ten thoughts carried them,
    /// at 0.4 s each (29 Dec, #13080; `qwen/its_own_head.py`). Here is more than in view: hands on the desk without a face, and who has
    /// just gone out, are shown as they move (Mirror PM and Quiet 2 there).
    fn to_show(&self, cause: Cause, view: &View) -> usize {
        if self.goes_by_what_it_saw(view) {
            return 0;
        }
        // The newest behind what it saw to the sides, in place of the last seconds of the way back.
        if !self.seen_round().is_empty() {
            return 1;
        }
        let anybody = view.sees_somebody() || !view.nobody_here;
        let changed = |frame: &Frame| frame.changed_pct.is_some_and(|pct| pct >= MOVING_PCT);
        let moving = || self.recent.iter().any(changed);
        if anybody && (cause == Cause::Change || !self.lines.is_empty() || moving()) {
            self.recent.len()
        } else {
            self.recent.len().min(1)
        }
    }

    /// What it saw to the sides as it looked round, for a moment that shows the newest picture behind it.
    fn seen_round(&self) -> Vec<&Frame> {
        let both = self.round.as_ref().zip(self.recent.back());
        both.map_or_else(Vec::new, |(round, newest)| round.beside(newest))
    }

    /// An ask of a step's own, with the words it was asked in.
    fn is_asked_for(&mut self, ask: String, words: String) {
        if is_a_round(&words) {
            self.round = Some(Round::asked(&ask));
        }
        self.asked.push_back((ask, words));
    }

    /// What goes before a moment's own pictures: the one it described last, if it is of the same place and isn't one of them. Also where something
    /// moves in them: a hand that puts a thing down is all that the ten tell, and the thing would be in the next one described.
    fn beside_the_newest(&self, shown: usize) -> Option<&Described> {
        if !self.seen_round().is_empty() {
            return None;
        }
        let first = self.recent.iter().rev().take(shown).next_back()?;
        let described = self.described.as_ref();
        let now = self.recent.back()?.pose;
        described.filter(|described| {
            described.at_us < first.at_us && crate::describe::same_place(described.pose, now)
        })
    }

    /// It can think again. How long it couldn't is told as that: without a word on it the time read as one in which nothing
    /// happened. No start tells of itself, and no gap too short to have a length.
    fn knows_again(&mut self, now_us: u64) {
        let Some((since_us, blind)) = self.gap.take() else {
            return;
        };
        self.due_us = None;
        let long = for_how_long(now_us.saturating_sub(since_us));
        if self.last_whole_us.is_some() && long != "0 s" {
            let told = match blind {
                true => format!("for {long} you couldn't tell who or what was around you"),
                false => format!("for {long} you couldn't think, as your connection was gone"),
            };
            self.events.push((now_us, told));
        }
    }

    /// Its eyes and ears were shut, and are open again. By whom it doesn't say: they are shut as well while `pai-gate` is begun anew (Reviewer 1). That is told as it is: without a word on it an hour asleep read
    /// "nothing has been said for 1 h" (Welcome on #13196, 30 Dec).
    fn opens_again(&mut self, closed: bool, now_us: u64, fresh: &mut Fresh) {
        if closed {
            self.shut_us.get_or_insert(now_us);
            return;
        }
        let Some(since_us) = self.shut_us.take() else {
            return;
        };
        let long = for_how_long(now_us.saturating_sub(since_us));
        if long == "0 s" {
            return;
        }
        self.opened_us = Some(now_us);
        if self.last_whole_us.is_some() {
            fresh.own.push(format!(
                "for {long} your eyes and ears were shut: you don't know what was in between"
            ));
        }
    }

    /// Lets the described picture go once somebody in it has gone and somebody else is there, or nobody is: a picture of who
    /// isn't there any more would go out with every step. Whoever only joins them ends nothing.
    fn keep_no_picture_of_who_has_gone(&mut self, view: &View) {
        self.described
            .take_if(|described| (described.who).has_gone(described.somebody, view));
        self.round.take_if(|round| round.is_of_who_has_gone(view));
        self.keep_no_thing_by_who_has_gone(view);
    }

    /// Nor is a thing known by a picture of who has gone. Where it was stays: that shows nobody.
    fn keep_no_thing_by_who_has_gone(&mut self, view: &View) {
        if let Some(first) = &mut self.first_found {
            first.then.keep_nobody_gone(view);
        }
        self.asked_in.keep_nobody_gone(view);
    }

    /// Asks where the thing it attends to is in `newest`, a step's own picture and when it was
    /// taken ([`crate::find`]). Nothing for a person or nothing, without a picture, or while it is
    /// being asked already, or while the head has turned away from it. Nor where what was last asked still holds: then its place is that of the
    /// newer picture, and is told with that one's time, as the body knows for a few seconds only where the head pointed. No step waits for it.
    /// `then` is the same picture small.
    fn find(
        &mut self,
        newest: Option<&(u64, String)>,
        then: Option<crate::find::Then>,
        grey: Option<Grey>,
    ) {
        let now = then.as_ref().and_then(|then| then.pose);
        let Some((at_us, url)) = newest else {
            return;
        };
        if !self.attends_to_a_thing()
            || self.finding.is_some()
            || !self.has_its_head
            || (self.first_found.as_ref()).is_some_and(|first| first.is_out_of(now))
            || self.is_still_there(grey.as_ref(), now, *at_us)
        {
            return;
        }
        if let Some((held, Some(what))) = &self.attends {
            let (step, first) = (held.step.clone(), self.first_found.as_ref());
            let mut asked =
                crate::find::Finding::ask(&self.model, what, step, *at_us, url, first, then);
            asked.grey = grey;
            self.finding = Some(asked);
        }
    }

    fn attends_to_a_thing(&self) -> bool {
        (self.attends.as_ref()).is_some_and(|(held, _)| held.to == pai_msgs::AttendsTo::Thing)
    }

    /// Whether what was last asked still holds in the picture `grey`, taken at `at_us` from `pose`: then its place is that picture's from now on.
    fn is_still_there(
        &mut self,
        grey: Option<&Grey>,
        pose: Option<pai_msgs::head_settle::Pose>,
        at_us: u64,
    ) -> bool {
        let what = self.attends.as_ref().and_then(|(_, what)| what.as_deref());
        let asked = what.zip(grey);
        let Some(still) = asked.and_then(|(what, grey)| self.asked_in.says_of(what, grey, pose))
        else {
            return false;
        };
        if let (crate::find::Still::At(place), Some((held, _))) = (still, &mut self.attends) {
            (held.at, held.seen_at_us) = (Some(place), Some(at_us));
            if let Some(first) = &mut self.first_found {
                first.last = (place, pose);
            }
        }
        true
    }

    /// Between two thoughts, which may be minutes where nothing is new: once a second the thing it attends to is held against the newest picture. If
    /// it is still there its place is told with that one's time, as the body turns back to it only by a place a few seconds old. And a question that
    /// brought no answer is asked again, after the wait of a thought that failed; and so is one that no thought with a picture will ask: of a thing that was
    /// named without one, and where something is different at its place, once nothing moves. No thought need begin for any of these. While something
    /// moves there, or the head has turned away from it, nothing is said, and the last time it was seen there stands.
    fn keeps_in_sight(&mut self, view: &View, now_us: u64) {
        if !self.only_new
            || !self.attends_to_a_thing()
            || self.finding.is_some()
            || view.now.eyes_shut.is_some()
            || !self.wants_picture(now_us)
        {
            return;
        }
        let newest = (self.recent.back()).map(|newest| (newest.at_us, newest.pose));
        let Some((at_us, pose)) =
            newest.filter(|(at_us, _)| at_us.saturating_sub(self.in_sight_us) >= 1_000_000)
        else {
            return;
        };
        self.in_sight_us = at_us;
        self.keep_no_thing_by_who_has_gone(view);
        let grey = self.views.newest().cloned();
        if self.is_still_there(grey.as_ref(), pose, at_us) {
            self.unheld = None;
            return;
        }
        // One with nothing to be held against, as whoever was in its picture went or it couldn't be read, waits as one that failed from the second time on.
        let what = self.attends.as_ref().and_then(|(_, what)| what.clone());
        let has_none = |asked_in: &crate::find::AskedIn| {
            what.as_ref().is_none_or(|what| asked_in.has_none_of(what))
        };
        let unheld = self.unheld.filter(|_| has_none(&self.asked_in));
        let asks = match self.no_place.or(unheld) {
            Some((times, last_us)) => {
                now_us.saturating_sub(last_us) >= failed_wait(times).as_micros() as u64
            }
            // Something is different there: once nothing moves any more. And one that a thought named without a picture was never looked for.
            None => has_none(&self.asked_in) || self.views.is_still(),
        };
        if let Some(newest) = self.recent.back().filter(|_| asks) {
            let then = crate::find::Then {
                url: Some(newest.data_url()),
                pose,
                who: Who::of(&view.world),
                somebody: view.sees_somebody(),
            };
            let newest = (at_us, newest.newest_url());
            self.find(Some(&newest), Some(then), grey);
            if self.finding.is_some() && has_none(&self.asked_in) {
                let times = self.unheld.map_or(0, |(times, _)| times);
                self.unheld = Some((times.saturating_add(1), now_us));
            }
        }
    }

    /// The answer of [`Self::find`], once it has come: the place and its picture, together. With no
    /// place in it, what was known before stays.
    fn found(&mut self, now_us: u64) {
        use crate::find::{Answer, LookedFor};
        let Some(answer) = self.finding.as_mut().and_then(crate::find::Finding::taken) else {
            return;
        };
        // Its first answer ends the wait for it, whichever it is: one that brought nothing is asked again by itself, and holds no thought up.
        let named = std::mem::take(&mut self.names_anew);
        let place = match answer {
            Answer::At(place) => Some(place),
            Answer::NotThere => None,
            // Nothing is known of that picture: it is asked again.
            Answer::Nothing => {
                self.finding = None;
                let times = self.no_place.map_or(0, |(times, _)| times);
                self.no_place = Some((times.saturating_add(1), now_us));
                return;
            }
        };
        self.no_place = None;
        if named && let Some(at) = place {
            self.turning.found(at, self.polled_us);
        }
        let (Some(mut asked), Some((held, what))) = (self.finding.take(), &mut self.attends) else {
            return;
        };
        if held.step != asked.step {
            return;
        }
        if let Some((grey, then)) = asked.grey.take().zip(asked.then.as_ref()) {
            self.asked_in.keeps(LookedFor {
                what: what.clone().unwrap_or_default(),
                grey,
                pose: then.pose,
                who: then.who.clone(),
                somebody: then.somebody,
                at: place,
            });
        }
        if let Some(place) = place {
            (held.at, held.seen_at_us) = (Some(place), Some(asked.seen_at_us));
            let pose = asked.then.as_ref().and_then(|then| then.pose);
            match &mut self.first_found {
                Some(first) => first.last = (place, pose),
                None => {
                    self.first_found = asked.then.map(|then| crate::find::First {
                        then,
                        at: place,
                        last: (place, pose),
                    });
                }
            }
        }
    }

    /// Asks its model only when something is new ([`Self::what_is_new`]). Without it one thought begins as the last one ends.
    pub fn only_when_something_is_new(mut self) -> Self {
        self.only_new = true;
        self
    }

    /// Asks its model only to understand something new or to decide about something it was waiting for ([`Self::what_it_waited_for`]; the product owner, 30 December).
    pub fn only_for_what_it_waits_for(mut self) -> Self {
        (self.only_new, self.only_waited) = (true, true);
        self
    }

    /// With `model` asked each step that only thinks: not one that is asked what it wants to do, nor the questions beside it.
    pub fn thinking_with(mut self, model: Arc<dyn Model>) -> Self {
        self.thinks = model;
        self
    }

    /// With `model` asked whether a skill fits the moment.
    pub fn picking_with(mut self, model: Arc<dyn Model>) -> Self {
        self.picks = model;
        self
    }

    /// The skills it may pick ([`crate::fits::skills`]), and what memory gives of the day, told beside
    /// them: a wish of the person's ("don't tell me how to sit") is in it.
    pub fn may_pick(&mut self, skills: &[crate::fits::Skill], page: Option<&str>) {
        let page = page.unwrap_or_default().trim();
        if self.skills.0 != skills {
            self.asked_skill
                .retain(|name, _| skills.iter().any(|s| s.page && s.name == *name));
            self.skills.0 = skills.to_vec();
        }
        if self.skills.1 != page {
            page.clone_into(&mut self.skills.1);
        }
    }

    /// `run` is this start of `pai-skills` (`skills/changed`). What it had under way before it began anew has no
    /// end that anybody will tell.
    pub fn skills_run(&mut self, run: &str) {
        if self.skills_run == run {
            return;
        }
        if !std::mem::replace(&mut self.skills_run, run.to_owned()).is_empty() {
            for past in &mut self.past {
                if let What::Act(act) = &mut past.what
                    && act.did.went == PICKED
                {
                    act.did.went = "outcome unknown after a restart, your ask".to_owned();
                }
            }
        }
    }

    /// Where its own eyes are, while they are open ([`Self::eyes`]).
    fn eyes_told(&self, view: &View, now_us: u64) -> String {
        let eyes = (view.now.eyes_shut.is_none()).then(|| self.eyes(now_us));
        (eyes.flatten()).map_or_else(String::new, |eyes| format!("{eyes}\n"))
    }

    /// The facts at the instant we ask. Only the comparison in `changed`
    /// uses whole minutes. The room description is the step's filtered text.
    fn facts(&self, view: &View, now_us: u64, asked: &[String]) -> Text {
        let looks = view.now.eyes_shut.is_none();
        let picture = match looks && !view.picture.is_empty() {
            true => Say::Is(Fact::Picture),
            false => Say::Own(""),
        };
        let saw = (self.last_seeing.as_ref().filter(|_| looks)).map(|seeing| {
            format!(
                "What you saw before, {}: \"{}\"\n",
                ago(now_us.saturating_sub(seeing.at_us)),
                quoted(&seeing.what)
            )
        });
        write(
            OWN,
            &[
                Say::Is(Fact::Routines),
                Say::Is(Fact::Who),
                Say::Is(Fact::Asked),
                picture,
                Say::Own(saw.as_deref().unwrap_or_default()),
                Say::Is(Fact::Alone),
                Say::Is(Fact::Accounts),
                Say::Is(Fact::Now),
                Say::Is(Fact::Desk),
                Say::Is(Fact::Sits),
                Say::From(WORLD, &self.under_way(view, now_us)),
                Say::Is(Fact::InNeed),
                Say::Is(Fact::Talk),
                Say::Is(Fact::Owes),
                Say::Is(Fact::Timers),
                Say::Is(Fact::WaitsFor),
                Say::Own(&self.eyes_told(view, now_us)),
            ],
            &World {
                asked,
                ..view.as_world(now_us, &view.all_it_owes())
            },
        )
    }

    /// What of [`Self::facts`] is a change for a skill: who is there, how long somebody has sat, the
    /// air, a routine due, work they asked for. Their head down and music are told, but are no change: with
    /// somebody there it is asked each minute they sit. That they look up is one ([`Self::looked_up`]): a
    /// word for then came up to a minute late. The lamp's own doing is told, but is no change: its body's
    /// share alone moved in nearly every step, and each asked again (#12964 c8085397522). So is how they
    /// sit and for how long they were seen at work, measured anew with each look: which work it is
    /// counts. That somebody is speaking or has paused is none: the line is, once it is whole. Told as one, it was
    /// asked anew 23 times a minute while people talked, and four in five were let go before a word had come
    /// (the test lamp, 27 Dec). Nor is the lamp's own glow over the person's light, as they haven't touched it, nor whether it can make
    /// out sounds just now: that came and went with the room, no skill begins by it, and it ended 1,311 questions in a day (28 Dec).
    /// Dark or light before its eyes counts from the next whole minute on, since a film turns it
    /// every few seconds. With nobody there each minute counts while a light burns for nobody, and once
    /// it is out time alone changes nothing.
    fn changed(&self, view: &View, now_us: u64) -> String {
        let minute = whole_minute(now_us);
        let burns = (view.now.light.as_ref())
            .is_some_and(|light| light.light.on && light.whose != pai_msgs::LightOwner::Skill);
        // Nobody at the lamp, which is not the same as no face in the picture just now: with the desk empty, each face that passed
        // made it one and then the other. A world that doesn't say goes by the picture.
        let here = view.world["here"]["someone"].as_bool();
        let nobody = here.map_or(view.now.unseen.is_some(), |someone| !someone);
        let now_us = if nobody && !burns { 0 } else { minute };
        let desk = view.now.desk.map(|mut desk| {
            desk.posture = None;
            if let Some(work) = desk.seen_more.as_mut().and_then(|more| more.work.as_mut()) {
                (work.last_us, work.for_s) = (now_us, 0);
            }
            // It goes up with every look.
            if let Some(seen) = &mut desk.last_seen {
                seen.watched_s = None;
            }
            desk
        });
        let eyes = view.now.eyes.map(|eyes| match eyes.since_us {
            Some(at) if at >= minute => pai_msgs::SeenLight {
                dark: !eyes.dark,
                since_us: eyes.before_us,
                before_us: None,
            },
            _ => pai_msgs::SeenLight {
                before_us: None,
                ..eyes
            },
        });
        // Which part isn't well and how badly: its own words are said anew every few seconds.
        let unwell: String = (view.now.unwell.iter())
            .map(|one| format!("{} {:?}\n", one.part, one.level))
            .collect();
        let now = pai_mind::now::Now {
            desk,
            eyes,
            unwell: Vec::new(),
            listening: None,
            posture: None,
            sits: None,
            unpushed: false,
            moved: None,
            unseen: None,
            last_with: None,
            doing: Vec::new(),
            waiting: Vec::new(),
            light: self.persons_light.clone(),
            turn: None,
            ..view.now.clone()
        };
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{}{}{}{}{}",
            self.stay,
            self.met.1,
            self.looked_up,
            nobody.then_some(now_us),
            view.due,
            view.asked,
            now.words(now_us),
            of_the_desk(&view.world, now_us, false),
            unwell,
            crate::linked::told(view.linked.as_deref()),
            self.asked_work(view, minute)
        )
    }

    fn needed<'a>(&'a self, view: &'a View, now_us: u64) -> crate::needed::Facts<'a> {
        crate::needed::Facts {
            world: &view.world,
            now_us,
            clock: view.clock,
            over: &self.air_over,
        }
    }

    /// The last run of `skill` that the lamp picked by itself, for as long as `pai-skills`' list doesn't have it: how long ago
    /// it ended, or began if it is still under way (`true`). That list is written once a run is over and comes a little later
    /// still. By it alone "you did it 8 min ago, before that began" was told of one that ran right then, and it was picked
    /// again as it ended: six of twelve starts nobody wanted (the laptop team's four days, 28 Dec).
    fn own_run(&self, skill: &crate::fits::Skill, view: &View, now_us: u64) -> Option<(u64, bool)> {
        let ago = |at_us: u64| now_us.saturating_sub(at_us);
        let (picked_us, did) = self.past.iter().rev().find_map(|past| match &past.what {
            What::Act(act) if act.asked.is_some() && act.did.what == skill.name => {
                // One that was let go, as they were on the phone, was never done.
                let ran = [PICKED, "did", "cut"]
                    .iter()
                    .any(|how| act.did.went.starts_with(how));
                ran.then_some((past.at_us, &act.did))
            }
            _ => None,
        })?;
        if did_us(skill, view).is_some_and(|listed| listed <= ago(picked_us)) {
            return None;
        }
        Some((ago(did.at_us), did.went == PICKED))
    }

    /// Notes which skills' own numbers are all so now. That one comes to be so is a change, also with nobody
    /// there and between two whole minutes: it is asked then, and not up to a minute later or never. That one
    /// is so no more is none, as it is once the lamp has done it.
    fn numbers_met(&mut self, view: &View, now_us: u64) {
        let facts = self.needed(view, now_us);
        let met = self.skills.0.iter().filter(|skill| {
            // One under way may still be let go: come to be so again by that, it would be picked and let go in a circle.
            let did_s = match self.own_run(skill, view, now_us) {
                Some((ended, false)) => Some(ended),
                _ => did_us(skill, view),
            }
            .map(|us| us / 1_000_000);
            (skill.starts.iter()).any(|start| facts.met(start, did_s))
        });
        let met: Vec<String> = met.map(|skill| skill.name.clone()).collect();
        let new = met.iter().filter(|name| !self.met.0.contains(name)).count();
        self.met = (met, self.met.1 + new as u64);
    }

    /// The work under way that a person asked for. What the lamp began by itself is its own doing: with its
    /// begin and its end a change, a skill was picked again while it ran, for the very light and droop it
    /// had just brought (the test lamp, 26 Dec: 20 of 27 picks within a minute of the one before).
    fn asked_work(&self, view: &View, now_us: u64) -> String {
        let work = view.works.iter().flat_map(|works| &works.tasks);
        work.filter(|work| work.status == pai_msgs::WorkStatus::Started && work.cause.is_some())
            .filter(|work| work.waits_for != Some(pai_msgs::WaitsFor::Turn))
            .filter(|work| {
                let own = work.ask.as_deref().and_then(|ask| self.words_of(ask));
                own.is_none()
            })
            .filter_map(|work| {
                let when = requested_when(now_us, work.line_us);
                let skill = work.skill.as_deref()?;
                Some(match skill_wait(work) {
                    Some(fact) => format!("{skill}: {fact}\n"),
                    None => format!("{skill}, requested {when}\n"),
                })
            })
            .collect()
    }

    /// What has happened to the lamp since the page of the day, as one that changes with each of them.
    /// Only what is new to weigh by itself, with `weighty`, and no sentence for somebody else: neither gives a skill a second turn.
    fn each_news(&self, weighty: bool) -> std::collections::BTreeSet<String> {
        // An act is the lamp's own, whichever part asked for it: a skill's light, a glow while it is spoken to. So is
        // a line, whoever gave it the words.
        let own = |past: &Happening| matches!(past.what, What::Act(_) | What::Said(_));
        let across = |past: &Happening| matches!(&past.what, What::World(what) if self.is_across(past.at_us, what));
        let left_out = |past: &Happening| {
            weighty
                && match &past.what {
                    What::World(what) => self.is_slight(past.at_us, what),
                    What::Heard(heard) => self.is_for_others(heard),
                    _ => false,
                }
        };
        let news = |past: &&Happening| {
            past.is_news()
                && !own(past)
                && !self.not_judged_yet(past)
                && !across(past)
                && !left_out(past)
        };
        let each = self.past.iter().filter(news).map(|past| {
            // `pai-call`'s word on a line is news too.
            let (to_lamp, who) = match &past.what {
                What::Heard(heard) => (heard.to_lamp, self.addressed_to(&heard.line)),
                _ => (None, None),
            };
            format!("{}{} {to_lamp:?}", who.unwrap_or_default(), past.at_us)
        });
        // What no step has taken yet is told by now ([`Self::just_now`]), and is the same news once one has.
        let waiting = self
            .waiting_news()
            .filter(|(at_us, what)| !(weighty && self.is_slight(*at_us, what)))
            .map(|(at_us, _)| format!("{at_us} {:?}", None::<bool>));
        each.chain(waiting).collect()
    }

    /// What has happened and no step has taken yet, each with when it came. Not what is told to one step alone, as that they
    /// are talking or have paused: it never comes on the list, and among people there are 47 of those a minute (Builder 3 on
    /// #13038, 28 Dec).
    fn waiting_news(&self) -> impl Iterator<Item = &(u64, String)> {
        self.events
            .iter()
            .filter(|(at_us, what)| !self.once.contains(what) && !self.is_across(*at_us, what))
    }

    /// Notes who of those in view has come to the lamp: whoever has been near it, or whose face it knows. They have for as long as
    /// their visit lasts, also from across the room, as `pai-world` has it of somebody who is here (contract 0.539). Whoever only
    /// passes at the edge of the picture hasn't, and is no reason to think of a skill: a face came or went behind nine in ten of its questions
    /// in an afternoon in an office, and alone behind four (Echo on #13038, 28 Dec).
    fn sees_who_came(&mut self, view: &View) {
        // The stay is over: whoever comes now has to come anew.
        if view.world["here"]["someone"] == false {
            self.came.clear();
            self.stay.clear();
            self.most_together = (0, 0);
        }
        for one in view.world["people"].as_array().into_iter().flatten() {
            let visit = visit_of(one);
            if one["near"] == false && !one["person"].is_string() && !self.has_come(visit) {
                continue;
            }
            let who = self.stay.entry(visit.to_owned()).or_default();
            if let Some(person) = one["person"].as_str() {
                *who = Some(person.to_owned());
            }
            let ids = one["ids"].as_array().into_iter().flatten();
            let names = [visit, one["track"].as_str().unwrap_or_default()];
            for name in ids.filter_map(Value::as_str).chain(names) {
                if !name.is_empty() && !self.has_come(name) {
                    self.came.push(name.to_owned());
                }
            }
        }
    }

    /// A new track alone cannot tell us another person came. A larger group can, even without a name.
    /// The first arrival and a face recognised by the lamp have their own events. Keep every face event in the account.
    fn more_together(&mut self, view: &View, now_us: u64) -> bool {
        if view.world["here"]["someone"] == false {
            return false;
        }
        let (together, before) = (in_view(view), self.most_together.0);
        let more = together > before;
        if more {
            self.most_together = (together, now_us);
        }
        // Who joins has joined somebody. Where nobody was in view before, they came into an empty room, or the eyes only see again: behind an update all programs begin anew, and for its first
        // seconds the world has nobody.
        more && before > 0
    }

    /// Whether somebody has come in the place of somebody who has gone, by the eyes' own word that it is plainly another face, and none of those who were here before. It is once so for each. For a
    /// minute and more behind whoever left the world still has somebody here, so whoever comes then has not `arrived`; nor are there more of them than before: of 22 who came so on film none
    /// began a thought (Radio on #13270, 31 December). A face lost and found is no such thing, nor are two who sit there both and are seen by turns; and one of whom the eyes can't say it isn't
    /// taken for one.
    fn another_has_come(&mut self, view: &View) -> bool {
        if view.nobody_here {
            // Whoever comes now arrives.
            self.faces = Faces::default();
            return false;
        }
        self.faces.another(&view.world)
    }

    /// As many as before are in view still, or it has been fewer for so long that the others have left.
    fn still_together(&mut self, view: &View, now_us: u64) {
        let (together, (most, seen_us)) = (in_view(view), self.most_together);
        if seen_us == 0 {
            // Whoever is there at the first look has joined nobody: what it waits for outlives a new start of this program, and two who had sat there all along would be who has come.
            if !view.world.is_null() {
                self.most_together = (together, now_us);
            }
        } else if together >= most {
            self.most_together.1 = now_us;
        } else if now_us.saturating_sub(seen_us) > TOGETHER_US {
            self.most_together = (together, now_us);
            // Nor is whoever comes next one of those who were told of and have left.
            leave_no_place(&mut self.turned_told, together, &view.world);
        }
        // Two whom it knows, one behind the other and never both in view: the first has left as well.
        let at_most = self.most_together.0.max(together).max(1);
        if self.turned_told.len() <= at_most {
            self.told_too_many_us = None;
        } else if now_us.saturating_sub(*self.told_too_many_us.get_or_insert(now_us)) > TOGETHER_US
        {
            self.told_too_many_us = None;
            leave_no_place(&mut self.turned_told, at_most, &view.world);
        }
    }

    fn has_come(&self, name: &str) -> bool {
        self.came.iter().any(|came| came == name)
    }

    /// Whether what happened at `at_us`, told as `what`, is of a face alone that hasn't come to the lamp.
    fn is_across(&self, at_us: u64, what: &str) -> bool {
        (self.across.iter()).any(|(at, told)| *at == at_us && told == what)
    }

    /// Whether what happened at `at_us`, told as `what`, is nothing new to weigh by itself ([`Fresh::slight`]).
    fn is_slight(&self, at_us: u64, what: &str) -> bool {
        (self.slight.iter()).any(|(at, told)| *at == at_us && told == what)
    }

    /// Which of the events that wait are told, or kept, where there is room for `most`: what is new to it before a face that passed or turned
    /// ([`crate::weigh::is_new`]), and of each the newest; in the order they came. Thoughts are a minute and more apart now, and the newest twelve of everything
    /// were faces at the edge of the picture: of 100 other events 20 were in no thought's text, and with these behind them 2 (30 December, #13196).
    fn weightiest(&self, most: usize) -> Vec<usize> {
        let mut which: Vec<usize> = (0..self.events.len()).rev().collect();
        which.sort_by_key(|n| {
            let (at_us, what) = &self.events[*n];
            self.is_slight(*at_us, what)
        });
        which.truncate(most);
        which.sort_unstable();
        which
    }

    /// Lets the events go for which there is no room ([`Self::weightiest`]), and says how many. What a running step took of them is counted anew.
    fn keep_weightiest(&mut self) -> usize {
        let over = self.events.len().saturating_sub(KEPT_UNTOLD);
        if over > 0 {
            let kept = self.weightiest(KEPT_UNTOLD);
            if let Some(running) = self.running.as_mut() {
                running.took.0 = kept.partition_point(|n| *n < running.took.0);
            }
            let mut at = 0..;
            self.events
                .retain(|_| at.next().is_some_and(|n| kept.binary_search(&n).is_ok()));
        }
        over
    }

    /// Whether what was said is known to have been for somebody else, a phone or a pet, or to have come out of a radio or from nobody: it ends no question
    /// whether a skill fits. What they say to themselves may be of them ("my back hurts"), and so may a line of which nobody has
    /// told, or could tell, whom it was for.
    fn is_for_others(&self, heard: &Heard) -> bool {
        use pai_msgs::SaidTo::{NotKnown, Themselves};
        heard.to_lamp != Some(true)
            && !self.asked_to_be_quiet(&heard.line)
            && (self.whom(&heard.line)).is_some_and(|to| !matches!(to, Themselves | NotKnown))
    }

    /// Whether it is a line of which nobody has said yet whom it was for. The skill question is asked of it once that is
    /// known: asked before, it was asked again a second later, for each sentence in a room full of people.
    fn not_judged_yet(&self, past: &Happening) -> bool {
        matches!(&past.what, What::Heard(heard)
            if heard.to_lamp.is_none() && self.addressed_to(&heard.line).is_none())
    }

    /// What happened since the last step, for a question beside the steps, and what the last such question, asked at
    /// `asked_us`, hadn't heard of: a bell that began a step while it was out would be in none of them.
    fn just_now(&self, now_us: u64, asked_us: Option<u64>) -> String {
        let news = |past: &&Happening| {
            past.is_news()
                && !matches!(past.what, What::Act(_))
                && asked_us.is_some_and(|asked| past.came_us > asked)
        };
        let missed = self.past.iter().filter(news).map(|past| past.came_us).min();
        let before =
            |until: u64| missed.map_or(until, |missed| until.min(missed.saturating_sub(1)));
        let since = self.conversation.until_us().map(before);
        // A line just said is in nothing else it is told.
        let mut happened = self.happened(since, now_us, ANSWERS_NOW, &[]);
        happened.extend(self.not_said_yet());
        // Nor is what no step has taken yet.
        happened.extend(self.waiting_news().cloned());
        happened.sort_by_key(|(at_us, _)| *at_us);
        let mut text = String::new();
        if !happened.is_empty() {
            text.push_str("Just now, oldest first:\n");
        }
        for (at_us, what) in happened {
            let when = ago(now_us.saturating_sub(at_us));
            text.push_str(&format!("  - {when}, {what}\n"));
        }
        text
    }

    /// The day's record of a question beside the steps, as it is asked.
    fn given(
        &self,
        id: &str,
        cause: &'static str,
        view: &View,
        now_us: u64,
        (ask, fixed, from): (&Ask, &[(&'static str, String)], &[Source]),
    ) -> Option<About> {
        self.record.as_ref().map(|(record, model)| {
            let mut about = record.about(id);
            about.knows(view.forgot_us());
            if let Some(why) = self.withheld {
                about.withhold(why);
            }
            let given = crate::day_rows::Given {
                cause,
                cause_id: None,
                new: cause,
                events: &[],
                pictures: Vec::new(),
                model,
                world: &view.world,
                from: (fixed, from),
            };
            crate::day_rows::given(&about, now_us, &given, ask);
            about
        })
    }

    /// Asks whether something has happened that it is to do something at, once ([`crate::once`]): only while something
    /// waits, and once what a skill's question goes by has changed, what they do or what waits. One its voice has been
    /// asked to say is left out until that is over, and for good once somebody heard it.
    fn once(&mut self, now_us: u64, view: &View) {
        (self.once_said).retain(|said| view.once.iter().any(|one| one.back == said.back));
        // Somebody is here again: what nobody had heard is asked about anew, with all that has happened since before it was said. A dream of the empty room is mostly over by then.
        if !view.nobody_here {
            let nobodys =
                (self.once_said.iter_mut()).filter(|said| said.end == Some(Told::ToNobody));
            for said in nobodys {
                said.end = Some(Told::Unheard);
                self.once_asked_us = self.once_asked_us.into_iter().chain(said.from_us).min();
                self.waited.0.clear();
            }
        }
        if view.closed || self.waiting.is_some() {
            return;
        }
        let said = |one: &&crate::once::Once| {
            (self.once_said.iter())
                .any(|said| said.back == one.back && said.end != Some(Told::Unheard))
        };
        let mut of: Vec<_> = (view.once.iter())
            .filter(|one| !said(one))
            .cloned()
            .collect();
        // What came of it may stand nowhere else by now: a bang is over in a moment, and the page of the day takes it out of what is told.
        for one in &mut of {
            let nobodys = self.once_said.iter().find(|said| said.back == one.back);
            if let Some(time) = nobodys.and_then(|said| said.to_nobody.as_ref()) {
                one.waits.push_str(&crate::once::told_nobody(time));
            }
        }
        if of.is_empty() {
            self.once_asked_us = None;
            return;
        }
        let doing = view.now.desk.and_then(|desk| desk.seen_more);
        let doing = doing.and_then(|more| more.work).map(|work| work.what);
        let ids: Vec<_> = of.iter().map(|one| &one.back).collect();
        // "When the music stops": that it plays or has stopped is a change here, though none for a skill.
        let heard = &view.world["heard"];
        let music = ["music_playing_s", "music_stopped_ms_ago"].map(|of| heard[of].is_u64());
        let facts = format!(
            "{}{}{ids:?}{doing:?}{music:?}{:?}",
            self.changed(view, now_us),
            Vec::from_iter(self.each_news(false)).join("\n"),
            // What its eyes show may be what they wait for, with nothing else changed.
            self.last_seeing.as_ref().map(|seen| &seen.what),
        );
        if facts == self.waited.0 {
            return;
        }
        let n = self.waited.1 + 1;
        self.waited = (facts, n);
        let mut moment = String::new();
        if !view.time.is_empty() {
            moment.push_str(&format!("It is {}.\n", view.time));
        }
        if view.who.is_empty() {
            moment.push_str("Nobody is in view.\n");
        }
        moment.push_str(&self.facts(view, now_us, &[]));
        // Told to what waits alone: for a skill, or a word of its own, music long over is no news.
        if let Some(ms) = heard["music_stopped_ms_ago"].as_u64() {
            let ago = ago(ms.saturating_mul(1_000));
            moment.push_str(&format!("Music was playing here, and stopped {ago}.\n"));
        }
        moment.push_str(&self.just_now(now_us, self.once_asked_us));
        let from_us = (self.once_asked_us.replace(now_us)).or(self.conversation.until_us());
        let ask = crate::once::ask(&of, moment.trim_end());
        self.waiting = Some(OnceAsking {
            about: self.given(&self.once_id(n), "once", view, now_us, (&ask, &[], &[])),
            call: Call::start(&self.model, ask, STEP_WITHIN),
            n,
            began: Instant::now(),
            asked_us: now_us,
            from_us,
            of,
            withheld: self.withheld,
            forgot_us: view.forgot_us(),
        });
    }

    /// Asks whether somebody is still at what they were at, at each look that wrote only what they do ([`crate::still`]): where nobody talks, as amid a talk whoever looks at it begins a thought. What can't be asked about just now waits,
    /// the newest alone, and is what they were at before only once that has been asked: laid there at once, "shuts the laptop" amid a thought was told with the next look as what they had been at all along (Quiet 2 on #13470).
    fn asks_whether_still(&mut self, now_us: u64, view: &View, doing: Vec<(u64, String)>) {
        // Whoever sits down next goes on with nothing of theirs.
        if view.nobody_here {
            self.doing.clear();
            self.still_waits = None;
        }
        if let Some(newest) = doing.into_iter().next_back() {
            self.still_waits =
                Some(newest).filter(|(_, now)| self.doing.iter().all(|(_, had)| had != now));
        }
        // The first line of a visit has nothing before it, and amid a talk it isn't asked.
        if self.doing.is_empty() || self.a_talk_goes_on(&view.world) {
            self.doing.extend(self.still_waits.take());
            keep_newest(&mut self.doing, crate::still::BEFORE);
            return;
        }
        let may = self.still_asking.is_none()
            && !self.still_failed
            && !self.find_waits
            && self.has_time_for_something_small(view);
        let Some(of) = self.still_waits.take_if(|_| may) else {
            return;
        };
        self.still_n += 1;
        self.in_between.still_asked += 1;
        let id = format!("{}-still", step_id(&self.run, self.still_n));
        let ask = crate::still::ask(&self.doing, &of.1, of.0);
        self.still_asking = Some(StillAsking {
            about: self.given(&id, "still", view, now_us, (&ask, &[], &[])),
            call: Call::start(&self.model, ask, STEP_WITHIN),
            began: Instant::now(),
            of,
        });
    }

    /// The answer of [`Self::asks_whether_still`], once it has come: have they left off, a thought begins as by any other find. It is told with that what the look wrote.
    fn still_found(&mut self, now_us: u64, view: &View) {
        let Some(asking) = self.still_asking.as_mut() else {
            return;
        };
        let Some(answer) = asking.call.taken() else {
            return;
        };
        let Some(asking) = self.still_asking.take() else {
            return;
        };
        if let Some(about) = &asking.about {
            let took_ms = asking.began.elapsed().as_millis() as u64;
            let (how, text, why) = match &answer {
                Ok(text) => ("whole", Some(text.as_str()), None),
                Err(why) => ("failed", None, Some(why.as_str())),
            };
            let took = (took_ms, asking.call.came());
            crate::day_rows::came_back(about, now_us, took, how, text, why);
        }
        let Ok(answer) = answer else {
            // Nothing is known of it: it is asked again, if no newer one waits, and not at once: a service in trouble would have a question at each turn of this loop (Reviewer 4 there).
            self.still_waits.get_or_insert(asking.of);
            self.still_failed = true;
            return;
        };
        self.doing.push(asking.of);
        keep_newest(&mut self.doing, crate::still::BEFORE);
        let stopped = crate::still::stopped(&answer);
        if stopped == Some(true) && !view.closed && !view.nobody_here {
            self.in_between.stopped += 1;
            self.find_waits = true;
        }
    }

    /// The small acts the lamp has, as its library says.
    pub fn has_small_acts(&mut self, library: &pai_msgs::ActLibrary) {
        self.small = crate::small::Small::of(library);
    }

    /// Whether it may be asked for a small thing of its own now: somebody is there and works, nobody talks or waits for it, and no thought is under way or about to begin.
    fn has_time_for_something_small(&self, view: &View) -> bool {
        let idle = self.running.is_none() && !self.pending;
        let theirs =
            view.waits_for_it() || self.a_talk_goes_on(&view.world) || its_voice_speaks(&view.now);
        let shut = view.closed || view.sent_to_sleep || self.withheld.is_some();
        idle && !theirs && !shut && !view.nobody_here && view.sees_somebody()
    }

    /// Whether a small act is in nobody's way: nobody looks at it, or it would turn away from them just then, and it stands. Folded it would get up for it first (Reviewer 4 on #13470, 2 January).
    fn may_do_something_small(&self, view: &View) -> bool {
        let stands = (view.now.posture.as_ref()).is_none_or(|posture| posture.stand == "standing");
        // "Keep still while I write": nobody has counted yet whether this short question keeps to what was asked of it, so the thought alone weighs that (Reviewer 4 and Quiet 2 there).
        let asked = !view.asked.is_empty();
        stands && !asked && !view.faced && self.has_time_for_something_small(view)
    }

    /// Asks for one small thing of its own where what its eyes found waits for the next thought ([`crate::small`]): one between two thoughts, and none where the thought has done something itself.
    fn asks_for_something_small(&mut self, now_us: u64, view: &View) {
        let waits = std::mem::take(&mut self.small_waits);
        if !waits
            || self.has_done
            || self.small_asking.is_some()
            || self.small.is_empty()
            || !self.may_do_something_small(view)
        {
            return;
        }
        let newest = self.past.iter().rev().find_map(|past| match &past.what {
            What::Looked(told) => Some(told.as_str()),
            _ => None,
        });
        let feels = self.felt.map(|felt| json!(felt.kind));
        let feels = feels.as_ref().and_then(Value::as_str).unwrap_or("calm");
        let mut moment = format!("You feel: {feels}\n");
        moment.push_str(&self.whose_time(view, now_us));
        moment.push_str(&format!(
            "You have just seen: {}\n",
            newest.unwrap_or("nothing new")
        ));
        moment.push_str(&format!(
            "What you did in the last ten minutes: {}\n",
            self.did_lately(now_us)
        ));
        self.small_n += 1;
        self.in_between.asked += 1;
        let (n, ask) = (self.small_n, self.small.ask(moment.trim_end()));
        self.small_asking = Some(SmallAsking {
            about: self.given(&self.small_id(n), "small", view, now_us, (&ask, &[], &[])),
            call: Call::start(&self.thinks, ask, STEP_WITHIN),
            n,
            began: Instant::now(),
            withheld: self.withheld,
            forgot_us: view.forgot_us(),
        });
    }

    fn small_id(&self, n: u64) -> String {
        format!("{}-small", step_id(&self.run, n))
    }

    /// What it did by itself in the last ten minutes, the newest last, each with how long ago.
    fn did_lately(&self, now_us: u64) -> String {
        const LATELY_US: u64 = 600_000_000;
        let did = self.past.iter().filter_map(|past| match &past.what {
            What::Act(act) if now_us.saturating_sub(past.at_us) <= LATELY_US => Some(format!(
                "{}, {}",
                act.words(),
                ago(now_us.saturating_sub(past.at_us))
            )),
            _ => None,
        });
        let did: Vec<_> = did.collect();
        if did.is_empty() {
            "nothing".to_owned()
        } else {
            did.join("; ")
        }
    }

    /// The answer of [`Self::asks_for_something_small`], once it has come. What came meanwhile is the next thought's: then it does nothing.
    fn small_found(&mut self, now_us: u64, view: &View) -> Option<Out> {
        let answer = self.small_asking.as_mut()?.call.taken()?;
        let asking = self.small_asking.take()?;
        if let Some(about) = &asking.about {
            let took_ms = asking.began.elapsed().as_millis() as u64;
            let (how, text, why) = match &answer {
                Ok(text) => ("whole", Some(text.as_str()), None),
                Err(why) => ("failed", None, Some(why.as_str())),
            };
            crate::day_rows::came_back(
                about,
                now_us,
                (took_ms, asking.call.came()),
                how,
                text,
                why,
            );
        }
        let (kind, what) = self.small.chosen(&answer.ok()?)?;
        if self.has_done || !self.may_do_something_small(view) {
            return None;
        }
        self.has_done = true;
        self.in_between.did += 1;
        let cause = self.small_id(asking.n);
        let id = format!("{cause}-0");
        // As of an act that a step asks for: a thought of the clock's waits until its head stands (Stage there). None of them is a look, so there is no picture of its own to tell apart.
        let words = format!("{} {what}", record::name(kind));
        if view.head.is_some() && takes_the_head(kind) {
            self.turning.asks(&id, now_us);
        }
        self.is_asked_for(id.clone(), words);
        Some(Out::Early(vec![pai_msgs::ActRequest {
            id,
            task: None,
            at_us: now_us,
            cause: Some(cause),
            from: pai_msgs::ActFrom::Thought,
            action: record::Action {
                kind,
                what,
                answers: None,
                args: Default::default(),
            },
            when: None,
            asked_by: None,
            withheld: asking.withheld,
            forgot_us: Some(asking.forgot_us),
            drawn: None,
            piece: None,
            said_us: None,
            caller: None,
        }]))
    }

    /// What was asked for once and somebody has heard, while it is on the list still: it is to be taken back. Each in
    /// its turn, so that one memory won't give up holds up no other.
    pub fn heard_once(&mut self, view: &View) -> Option<pai_msgs::memory_asked::TakeBack> {
        let done = |said: &OnceSaid| said.end == Some(Told::Heard);
        let at = (self.once_said.iter())
            .position(|said| done(said) && view.once.iter().any(|one| one.back == said.back))?;
        let heard = self.once_said.remove(at);
        let back = heard.back.clone();
        self.once_said.push(heard);
        Some(back)
    }

    fn once_id(&self, n: u64) -> String {
        format!("{}-once", step_id(&self.run, n))
    }

    /// The answer of [`Self::once`], once it has come: what its voice is to say now. Taken back meanwhile, or between
    /// the two of them with somebody else come in, it waits for nothing any more, or waits on.
    fn once_found(&mut self, now_us: u64, view: &View) -> Vec<Out> {
        let Some(answer) = self
            .waiting
            .as_mut()
            .and_then(|waiting| waiting.call.taken())
        else {
            return Vec::new();
        };
        let Some(waiting) = self.waiting.take() else {
            return Vec::new();
        };
        if let Some(about) = &waiting.about {
            let took_ms = waiting.began.elapsed().as_millis() as u64;
            let (how, text, why) = match &answer {
                Ok(text) => ("whole", Some(text.as_str()), None),
                Err(why) => ("failed", None, Some(why.as_str())),
            };
            let took = (took_ms, waiting.call.came());
            crate::day_rows::came_back(about, now_us, took, how, text, why);
        }
        self.once_missed = answer.is_err();
        self.once_failed = match self.once_missed {
            true => (self.once_failed.0.saturating_add(1), now_us),
            false => (0, 0),
        };
        if answer.is_ok() {
            // It has been asked of each with that beside it, and with somebody here. Told at every question from then on, a dream would be judged anew all afternoon until a yes came
            // (Reviewer 5 on #13270, 31 December). With no answer it stays.
            let asked = (self.once_said.iter_mut())
                .filter(|said| waiting.of.iter().any(|one| one.back == said.back));
            for said in asked {
                said.to_nobody = None;
            }
        }
        let answer = answer.unwrap_or_default();
        let cause = self.once_id(waiting.n);
        let happened = crate::once::happened(&answer, waiting.of.len());
        let mut out = Vec::new();
        for (at, one) in happened.into_iter().enumerate() {
            let one = &waiting.of[one];
            if view.closed || !view.once.iter().any(|now| now.back == one.back) {
                continue;
            }
            let id = format!("{cause}-{at}");
            self.asked
                .push_back((id.clone(), format!("talk {}", one.what)));
            (self.once_said).retain(|said| said.back != one.back);
            (self.once_said).push(OnceSaid {
                back: one.back.clone(),
                ask: id.clone(),
                end: None,
                from_us: waiting.from_us,
                to_nobody: None,
            });
            out.push(Out::Once(Box::new(pai_msgs::ActRequest {
                id,
                at_us: waiting.asked_us,
                cause: Some(cause.clone()),
                from: pai_msgs::ActFrom::Thought,
                action: record::Action {
                    kind: ActionKind::Talk,
                    what: one.what.clone(),
                    answers: None,
                    args: [
                        (pai_msgs::MindTalk::ASKED.to_owned(), json!(one.back)),
                        (
                            pai_msgs::MindTalk::CHOSEN_US.to_owned(),
                            json!(waiting.asked_us),
                        ),
                    ]
                    .into(),
                },
                when: None,
                asked_by: None,
                withheld: waiting.withheld,
                forgot_us: Some(waiting.forgot_us),
                drawn: None,
                piece: None,
                said_us: None,
                caller: None,
                task: None,
            })));
        }
        out
    }

    pub(crate) fn own_runs(&self, view: &View, now_us: u64) -> OwnRuns {
        (self.skills.0.iter())
            .filter_map(|skill| Some((skill.name.clone(), self.own_run(skill, view, now_us)?)))
            .collect()
    }

    /// Said once, it is said until it clears: the skill without the kinds of it that were told already, and none where that leaves nothing of it.
    fn left_to_tell(&self, mut skill: crate::fits::Skill) -> Option<crate::fits::Skill> {
        let had = !skill.steps.is_empty();
        let told = |kind: &String| {
            (self.said_of.iter()).any(|said| said.skill == skill.name && said.kind == *kind)
        };
        let steps: Vec<String> = (skill.steps.iter())
            .filter(|kind| !told(kind))
            .cloned()
            .collect();
        skill.steps = steps;
        (!had || !skill.steps.is_empty()).then_some(skill)
    }

    /// The skills it can be asked about now. One whose maker's own numbers aren't met isn't: that was said already.
    pub(crate) fn offered(
        &self,
        view: &View,
        now_us: u64,
        own: &OwnRuns,
    ) -> Vec<crate::fits::Skill> {
        let facts = self.needed(view, now_us);
        let can_be = |skill: &crate::fits::Skill| {
            let did_s = since_us(own, skill, view).map(|us| us / 1_000_000);
            facts.can_be(&skill.starts, did_s)
        };
        (self.skills.0.iter())
            .filter(|&skill| can_be(skill) && !self.had.1.contains(&skill.name))
            // It is picked already, and waits for room, or is just being tried once more: in that half second it stood in neither list, was asked about and picked anew in 8 of 12
            // plays (`thought-wish-told`, 1 January).
            .filter(|skill| {
                let is = |fit: &Fit| fit.skill.name == skill.name;
                let waits = self.skills_wait.iter().any(|kept| is(&kept.fit));
                let tried = (self.skills_out.iter()).any(|(fit, ..)| fit.again > 0 && is(fit));
                let under_way = own
                    .get(&skill.name)
                    .is_some_and(|(_, under_way)| *under_way);
                !(waits || tried && under_way)
            })
            .filter_map(|skill| skill.as_it_is(&view.world))
            .filter_map(|skill| self.left_to_tell(skill))
            .map(|mut skill| {
                // What `pai-skills` tells of the parts is of the run before this one.
                if own.contains_key(&skill.name) {
                    skill.did_parts.clear();
                }
                skill
            })
            .collect()
    }

    /// The air has turned stuffy, or somebody leans in: a skill waits for just that, so it is asked about now and not behind the next thought, which may be minutes away.
    fn fact_comes(&mut self, view: &View) {
        let told = |skill: &crate::fits::Skill| -> Vec<(String, String)> {
            let Some(skill) = skill.as_it_is(&view.world) else {
                return Vec::new();
            };
            let kinds = skill.steps.iter().filter(|kind| skill.tells_of(kind));
            kinds
                .map(|kind| (skill.name.clone(), kind.clone()))
                .collect()
        };
        let now = self.skills.0.iter().flat_map(told).collect();
        self.fit_owed |= !self.facts_tell.is_superset(&now);
        self.facts_tell = now;
    }

    /// Asks whether one of the skills fits ([`crate::fits`]), once something [changed](Self::changed) or happened since it was last asked, and either a thought has come whole or
    /// somebody has said something that wasn't for the lamp: by the measure of [`Self::a_line_counts`], at once where it was to themselves, and else as they have stopped. Such words
    /// begin no thought, and "I sat over those papers since nine" is just what a skill is for: behind thoughts alone 1 of 15 came (`made-skills`, 30 Dec, #13270).
    /// One question at a time, and one for each of these at most. Asked by each change, it was the second largest thing the model was asked, and mostly a throw: the same moment asked
    /// five times named the skill it had picked 36 times in 175, and where it had picked none one in 25 of 170 (30 Dec, #13196). What is due stays so, and is asked about behind the next of them.
    fn fits(&mut self, now_us: u64, view: &View) {
        if view.closed || self.fitting.is_some() || self.skills.0.is_empty() || !self.fit_owed {
            return;
        }
        // Nobody has answered: that is no "none", and the next thought may be minutes away (Reviewer 5 on #13196, 30 December).
        let (times, failed_us) = self.fit_failed;
        if times > 0 && now_us.saturating_sub(failed_us) < failed_wait(times).as_micros() as u64 {
            return;
        }
        let moment = self.changed(view, now_us);
        let news = self.each_news(false);
        // An entry that leaves the list, for its room or with the page of the day, is no news.
        let knew = |of: &Asked, news: &std::collections::BTreeSet<String>| {
            of.as_ref()
                .is_some_and(|(at, heard)| *at == moment && news.is_subset(heard))
        };
        self.fit_owed = false;
        if knew(&self.fitted.0, &news) {
            return;
        }
        // By the same: else a skill just picked had a second turn in its moment, as an entry left the list. Nor does a head that turned
        // begin a new one: whoever looks up as the lamp says "a sip of water" would hear it again.
        let weighty = self.each_news(true);
        if !knew(&self.had.0, &weighty) {
            self.had = (Some((moment.clone(), weighty)), Vec::new());
        }
        let own = self.own_runs(view, now_us);
        let offered = self.offered(view, now_us, &own);
        if offered.is_empty() {
            return;
        }
        let mut text = Text::new(OWN_LIST);
        if let Some(page) = &self.conversation.summary {
            text.push_str(&format!("{}\n\n", page.told()));
        }
        let day = self.history();
        if !day.is_empty() {
            let day: Vec<&str> = day.iter().map(|(line, _)| line.as_str()).collect();
            text.push_str(&format!(
                "Your day so far, oldest first:\n{}\n\n",
                day.join("\n")
            ));
        }
        text.now_from(OWN).push_str("Now:\n");
        if !view.time.is_empty() {
            text.now_from("the clock")
                .push_str(&format!("It is {}.\n", view.time));
        }
        text.append(&self.facts(view, now_us, &view.asked));
        text.now_from(WORLD)
            .push_str(&crate::fits::parts_told(&view.world, &view.now.unwell));
        text.now_from(OWN_LIST);
        text.push_str(&self.just_now(now_us, self.fits_asked_us));
        self.fits_asked_us = Some(now_us);
        self.fitted = (Some((moment.clone(), news)), self.fitted.1 + 1);
        let (skills, page) = &self.skills;
        let runs = |skill: &crate::fits::Skill| own.get(&skill.name).is_some_and(|(_, runs)| *runs);
        let since_us = |skill: &crate::fits::Skill| since_us(&own, skill, view);
        let last = |skill: &crate::fits::Skill| {
            let ago = ago(since_us(skill)?);
            Some(match runs(skill) {
                true => format!("{ago}, and that is still under way"),
                false => ago,
            })
        };
        let facts = self.needed(view, now_us);
        let now = |skill: &crate::fits::Skill| {
            let did_s = since_us(skill).map(|us| us / 1_000_000);
            let told = facts.told(&skill.starts, did_s)?;
            Some(match runs(skill) {
                true => format!("{told} That last run is still under way."),
                false => told,
            })
        };
        let told = crate::fits::opening(&offered, last, now, page);
        for skill in skills.iter().filter(|skill| skill.page) {
            text.push_str(&crate::fits::page_history(
                &skill.name,
                self.asked_skill.get(&skill.name),
                view.works.as_ref(),
                now_us,
            ));
        }
        if let Some(desk) = &view.now.desk
            && let Some(sat_us) = desk.sitting_since_us
        {
            for past in &self.past {
                if let What::Heard(heard) = &past.what
                    && heard.to_lamp == Some(true)
                {
                    self.taken.said(heard.at_us);
                }
            }
            self.taken.seen(desk);
            text.push_str(&self.taken.told(sat_us, now_us).unwrap_or_default());
        }
        // With each skill's own time alone it had to work out which came last, and thought for long.
        let last = (skills.iter())
            .filter(|skill| !skill.page)
            .filter_map(|skill| Some((since_us(skill)?, &skill.name)))
            .min();
        if let Some((us, name)) = last {
            text.push_str(&format!(
                "The most recent of these was {name}, {}.\n",
                ago(us)
            ));
        }
        let seen = crate::handover::Seen::at(view);
        // Only facts fit for the agent. The paged history, who is here, their
        // words and the private reason for the choice stay in the first call.
        let mut facts = of_the_desk(&view.world, now_us, true);
        facts.push_str(&as_they_sit(&view.world, &view.now, now_us));
        if let Some(at) = view.now.sitting {
            facts.push_str(&format!(
                "Someone has sat for {}.\n",
                pai_mind::now::for_how_long(now_us.saturating_sub(at))
            ));
        }
        let public = seen.occasion(&facts);
        let n = self.fitted.1;
        let asked_about = kinds_of(&offered);
        let (words, from) = text.into_parts();
        let mut fixed = self.fixed();
        fixed.extend(
            offered
                .iter()
                .map(|skill| ("skills/brief", skill.when.clone())),
        );
        fixed.push(("memory/page", page.clone()));
        let (fitting, ask) = crate::fits::Fitting::ask(
            &self.picks,
            &told,
            page,
            words,
            public,
            n,
            offered.into_iter().map(|skill| skill.name).collect(),
        );
        let forgot_us = view.forgot_us();
        let about = self.given(
            &self.fit_id(n),
            "skills",
            view,
            now_us,
            (&ask, &fixed, &from),
        );
        let events = (self.past.iter()).filter(|past| matches!(past.what, What::World(_)));
        let events = events
            .map(|past| past.at_us)
            .chain(self.waiting_news().map(|(at_us, _)| *at_us))
            .collect();
        self.fitting = Some(Asking {
            events,
            seen,
            fitting,
            began: Instant::now(),
            asked_us: now_us,
            moment,
            offered: asked_about,
            withheld: self.withheld,
            forgot_us,
            about,
            picked: None,
        });
    }

    /// Lets the question go once somebody said something that may be for the lamp ("stop", "no more of that"): it is asked anew at once, with that. A sentence
    /// for somebody else ([`Self::is_for_others`]) ends none: two thirds of these questions were let go before an answer, 5,131 of 7,575 on a day among people,
    /// all of them sent (29 Dec, #13196). Nor does a fact that [changed](Self::changed), nor what happened in the room: let go for those, of 160 questions in an hour
    /// 52 were thrown away, and nearly all of them put again within seconds (31 December, #13331). Once this one is answered it is asked once more, with all of that ([`Self::fit_found`]).
    fn fit_passed(&mut self) {
        let Some(asking) = &self.fitting else {
            return;
        };
        let spoke = self.past.iter().any(|past| {
            matches!(&past.what, What::Heard(heard)
                if past.came_us > asking.asked_us
                    && !self.not_judged_yet(past)
                    && !self.is_for_others(heard))
        });
        if spoke {
            self.let_fitting_go("over_somebody_spoke");
        }
    }

    /// Whether something new to weigh ([`crate::weigh::is_new`]) has happened that `asking` wasn't told: a pat, a laugh, somebody who came, and not that
    /// a head turned to the lamp or away.
    fn happened_since(&self, asking: &Asking) -> bool {
        let new = |at_us: u64, what: &str| {
            !asking.events.contains(&at_us) && !self.is_slight(at_us, what)
        };
        // Told while it waited for a step, it is on the list with the same time.
        let taken = self.past.iter().any(|past| {
            matches!(&past.what, What::World(what)
                if !self.is_across(past.at_us, what) && new(past.at_us, what))
        });
        taken || self.waiting_news().any(|(at_us, what)| new(*at_us, what))
    }

    /// Whether it is out by now.
    #[cfg(test)]
    pub(crate) fn asks_whether_a_skill_fits(&self) -> bool {
        self.fitting.is_some()
    }

    fn fit_id(&self, n: u64) -> String {
        format!("{}-fits", step_id(&self.run, n))
    }

    /// The answer of [`Self::fits`], once it has come: the skill it picked, told as an act of the lamp's
    /// own from now on, so that neither a step nor the next question asks for it again. Picked for facts that have changed since, or before something happened, it is
    /// asked anew at once, and so it is behind a "none": once, with all that has come meanwhile, however much that was. So nothing that has changed or happened goes unasked, and no question is thrown away for it.
    fn fit_found(&mut self, now_us: u64, view: &View) -> Option<Out> {
        if self.fitting.as_ref()?.picked.is_none() {
            // As it was asked: asked about for its dust alone, the air had "stuffy" among its kinds once more, which was told an hour ago (tests-9674 on #13392, 1 January).
            let skills: Vec<_> = (self.skills.0.iter())
                .filter_map(|skill| skill.as_it_is(&view.world))
                .filter_map(|skill| self.left_to_tell(skill))
                .collect();
            let asking = self.fitting.as_mut()?;
            let (picked, said) = match asking.fitting.taken(&self.picks, &skills) {
                crate::fits::Fits::Waits => return None,
                crate::fits::Fits::Asks(ask) => {
                    if let Some(about) = &asking.about {
                        crate::day_rows::asked_again(about, now_us, &ask);
                    }
                    return None;
                }
                crate::fits::Fits::Ended(picked, said) => (picked, said),
            };
            if let Some(about) = asking.about.take() {
                let took_ms = asking.began.elapsed().as_millis() as u64;
                let (how, text, why) = match &said {
                    Ok(text) => ("whole", Some(text.as_str()), None),
                    Err(why) => ("failed", None, Some(why.as_str())),
                };
                let took = (took_ms, Came::default());
                crate::day_rows::came_back(&about, now_us, took, how, text, why);
            }
            asking.picked = picked;
            if said.is_ok() {
                self.fit_failed = (0, 0);
            } else {
                self.fit_failed = (self.fit_failed.0.saturating_add(1), now_us);
                self.fitted.0 = None;
                self.fit_owed = true;
            }
            if asking.picked.is_none() {
                let asked = self.fitting.take()?;
                let now = self.offered(view, now_us, &self.own_runs(view, now_us));
                // Nothing that came meanwhile goes unasked: a "none" was for how things were (31 December, #13331).
                self.fit_owed |= !kinds_of(&now).is_subset(&asked.offered)
                    || self.changed(view, asked.asked_us) != asked.moment
                    || self.happened_since(&asked);
                return match said {
                    Ok(text) if crate::fits::is_none(&text) => None,
                    Ok(_) => Some(Out::FitUnknown("no skill by that name".to_owned())),
                    Err(why) => Some(Out::FitUnknown(why)),
                };
            }
        }
        let asking = self.fitting.as_ref()?;
        let over = (self.changed(view, asking.asked_us) != asking.moment)
            .then_some("over_facts_changed")
            .or(self.happened_since(asking).then_some("over_it_happened"));
        if let Some(why) = over {
            self.let_fitting_go(why);
            return None;
        }
        // What somebody is saying may take it back ([`Self::fit_passed`]), so it begins once that is read, and once it
        // is known whom it was for.
        let asked_us = asking.asked_us;
        let unread = |past: &Happening| past.came_us > asked_us && self.not_judged_yet(past);
        if line_under_way(&view.world) || self.past.iter().any(unread) {
            return None;
        }
        let mut asking = self.fitting.take()?;
        let crate::fits::Pick {
            skill,
            step,
            why,
            job,
        } = *asking.picked.take()?;
        let job = if skill.page {
            let goal = job["goal"].as_str().and_then(crate::handover::brief);
            let extra = if asking.withheld.is_some()
                || self.withheld.is_some()
                || !asking.seen.still_public(view)
            {
                None
            } else {
                asking.seen.handover(
                    view,
                    now_us.saturating_sub(asking.asked_us),
                    why.as_deref(),
                    &job,
                )
            };
            let goal = extra
                .as_ref()
                .and(goal)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Carry out {} as its page describes.", skill.name));
            // The authorisation to share the answer can disappear with the
            // audience. A generic autonomous job owes no public speech.
            let mut handover = extra.unwrap_or_else(crate::handover::silent);
            asking.seen.address(view, &mut handover);
            Some(Box::new((goal, handover)))
        } else {
            None
        };
        let fit = Fit {
            job,
            id: self.fit_id(asking.fitting.n),
            skill,
            step,
            why,
            withheld: asking.withheld,
            forgot_us: asking.forgot_us,
            asked_us: asking.asked_us,
            again: 0,
        };
        let words = fit.words();
        self.asked.push_back((fit.ask(), words.clone()));
        if fit.skill.page {
            self.asked_skill.insert(
                fit.skill.name.clone(),
                crate::fits::Request::new(fit.ask(), now_us),
            );
            self.starting.push(Starting {
                ask: fit.ask(),
                skill: fit.skill.name.clone(),
                at_us: now_us,
            });
        } else {
            self.picked(&fit, words, now_us);
            self.skill_begins(fit.clone(), Who::of(&view.world), fit.asked_us);
        }
        // One answer takes one skill. With another due in the same moment the question isn't answered yet: once
        // somebody has gone nothing else changes, and that one was never asked about again.
        self.had.1.push(fit.skill.name.clone());
        if self.another_due(view, now_us) {
            self.fitted.0 = None;
            self.fit_owed = true;
        }
        Some(Out::Fits(Box::new(fit)))
    }

    /// Whether a skill that had no turn in this moment yet has its own numbers met now, can be picked as things are, and
    /// isn't under way already. One that was let go at once is still due: asked about again for the other's pick, the two were
    /// picked in a circle.
    fn another_due(&self, view: &View, now_us: u64) -> bool {
        self.skills.0.iter().any(|skill| {
            !self.had.1.contains(&skill.name)
                && self.met.0.contains(&skill.name)
                && skill.as_it_is(&view.world).is_some()
                && !matches!(self.own_run(skill, view, now_us), Some((_, true)))
        })
    }

    /// Lets a question whether a skill fits go, for `why`: what it was told no longer holds.
    fn let_fitting_go(&mut self, why: &'static str) {
        let asking = self.fitting.take();
        self.fit_owed |= asking.is_some();
        if let Some(pick) = asking.as_ref().and_then(|asking| asking.picked.as_ref()) {
            eprintln!(
                "pai-thought: the skill {} doesn't begin: {why}",
                pick.skill.name
            );
        }
        if let Some(asking) = asking
            && let Some(about) = &asking.about
        {
            let took_ms = asking.began.elapsed().as_millis() as u64;
            let now_us = pai_mind::clock::now_us();
            let took = (took_ms, Came::default());
            crate::day_rows::came_back(about, now_us, took, why, None, None);
        }
    }

    fn begin(&mut self, cause: Cause, new: &'static str, view: &View, now_us: u64) {
        self.tells_glances(now_us);
        // Only pictures of now: one past `PICTURE_KEEPS` is let go, and while pictures rest none
        // is shown.
        // A frame from just before a desk opt-out can still be recent.
        if view.now.eyes_shut.is_some()
            || self
                .pictures_off_until_us
                .is_some_and(|until| now_us < until)
        {
            self.recent.clear();
            self.round = None;
            (self.described, self.first_found) = (None, None);
            self.asked_in.forget();
            self.views.forget();
        }
        let keeps = PICTURE_KEEPS.as_micros() as u64;
        // Counted from the newest, so the run of pictures before it is whole.
        let newest = self.recent.back().map_or(0, |frame| frame.at_us);
        if now_us.saturating_sub(newest) > keeps {
            self.recent.clear();
        }
        self.recent
            .retain(|frame| newest.saturating_sub(frame.at_us) <= keeps);
        self.keep_no_picture_of_who_has_gone(view);
        // Who has joined stands in the view up to half a second before the event that says so. A thought begun by their face as it turns to the lamp was told that it still waits for
        // another person, with them before it; and as it had seen them, the event was no news any more, and the wait stood until a third came (`door-kept`, 30 December).
        if self.more_together(view, now_us) {
            self.came_since.push(On::Another);
        }
        let for_them: Vec<String> = self.words_to_it().cloned().collect();
        let they_wait = self.goes_by_what_it_saw(view);
        // By name, so that a new reason is told no such thing by itself: where it sees a place for the first time, or an account was linked, nothing has happened (Echo and Reviewer 1 on
        // #13270, 30 December).
        let just_now = self.only_waited && (HAPPENED.contains(&new) || On::named(new).is_some());
        let acts_first = they_wait || just_now;
        let shown = self.to_show(cause, view);
        let mut urls: Vec<String> = self
            .recent
            .iter()
            .enumerate()
            .skip(self.recent.len() - shown)
            .map(|(n, frame)| match n + 1 == self.recent.len() {
                true => frame.newest_url(),
                false => frame.data_url(),
            })
            .collect();
        let before = self.beside_the_newest(shown);
        let mut before_us: Vec<u64> = before
            .map(|described| described.at_us)
            .into_iter()
            .collect();
        if let Some(described) = before {
            urls.insert(0, described.url.clone());
        }
        let mut round = self.seen_round();
        round.retain(|_| shown > 0);
        before_us.extend(round.iter().map(|side| side.at_us));
        urls.splice(0..0, round.iter().map(|side| side.data_url()));
        let round = !round.is_empty();
        let images: Vec<&str> = urls.iter().map(String::as_str).collect();
        let mut moment = self.moment(cause, view, now_us, shown);
        let seen = crate::handover::Seen::at(view);
        let mut how = String::new();
        seen.instruction(&mut how);
        moment.push_str(&how);
        let rang_us = self.unanswered(view, now_us);
        if let Some(at) = rang_us
            && let Some((_, when)) = &view.rang
        {
            let when = if when.is_empty() {
                String::new()
            } else {
                format!(" at {when}")
            };
            let response = if view.now.eyes_shut.is_some() {
                "You haven't heard anyone speak since. You can't see whether anyone has stirred."
            } else {
                "In all that time you haven't seen anyone stir or heard anyone speak."
            };
            moment.push_str(&format!(
                "\nThey asked you to wake them{when}. Their wake-up call has sounded once, {}. You haven't called again. \
                {response} If they still need waking, you can call again with this action:\n- talk: wake_again\n",
                ago(now_us - at)
            ));
        }
        if acts_first {
            moment.push_str(if they_wait {
                ACTS_FIRST
            } else {
                HAPPENED_FIRST
            });
        }
        let mut ask = self
            .conversation
            .ask_seeing(&self.history(), &moment, &images);
        ask.what = "a thought";
        let (_, from) = moment.into_parts();
        let seeing = shown > 0;
        let seen_at_us = (self.recent.back())
            .filter(|frame| seeing && frame.at_us > 0)
            .map(|frame| frame.at_us);
        self.seen_counts.0 += 1;
        self.seen_counts.1 += u64::from(seeing);
        let id = self.next_id;
        self.next_id += 1;
        for before in (self.waited_before.iter_mut()).filter(|before| before.step.is_empty()) {
            before.step = step_id(&self.run, id);
        }
        if [A_LOOK, A_PLACE].contains(&new) {
            self.by_a_look.push(step_id(&self.run, id));
            keep_newest(&mut self.by_a_look, MOST_KEPT);
        }
        let cause_id = match cause {
            Cause::Change => self.cause_id.clone(),
            Cause::Clock => None,
        };
        self.free_words(view.kept_since_us);
        let forgot_us = view.forgot_us();
        let about = self.record.as_ref().map(|(record, model)| {
            let mut about = record.about(&step_id(&self.run, id));
            about.knows(forgot_us);
            if let Some(why) = self.withheld {
                about.withhold(why);
            }
            let given = crate::day_rows::Given {
                cause: cause_name(cause),
                cause_id: cause_id.as_deref(),
                new,
                events: &self.begun_by,
                pictures: (before_us.iter().copied())
                    .chain(
                        (self.recent.iter().skip(self.recent.len() - shown))
                            .map(|frame| frame.at_us),
                    )
                    .collect(),
                model,
                world: &view.world,
                from: (&self.fixed(), &from),
            };
            crate::day_rows::given(&about, now_us, &given, &ask);
            about
        });
        *self.news.entry(new).or_default() += 1;
        self.thought_of = Some(ThoughtOf {
            world: ToldWorld::of(&view.world),
            pages: pages(view),
            own: self.own,
            broke: self.broke,
            due: view.world["signals"]["due"]["id"].clone(),
            failed_us: failed_us(&view.world),
        });
        (self.event_waits, self.find_waits, self.pass_waits) = (false, false, false);
        (self.thing_waits, self.first_waits, self.perhaps_waits) = (false, false, false);
        (self.talk_waits, self.deed_waits) = (false, None);
        (self.glance_waits, self.looks_on) = (false, false);
        let glancing = std::mem::take(&mut self.glancing);
        if [A_GLANCE, LOOKS_ON].contains(&new) {
            are_told(&mut self.glanced, glancing, &view.world);
        } else {
            self.glanced.clear();
        }
        // That it looks up by itself is nothing that happened to a film: with "again in 2" it had begun ten thoughts in ten minutes (Quiet 2 there). Nor is a look at the lamp, or whoever
        // glances over while it runs would have each turn of it answered.
        self.by_the_light = new == crate::weigh::THE_LIGHT
            || self.by_the_light
                && (new == "looks up"
                    || [A_GLANCE, LOOKS_ON].contains(&new) && !self.a_talk_goes_on(&view.world));
        self.was_ready |= is_ready(&view.world);
        // A thought about their words that goes by what it saw before is shown no picture, and leaves the look and the place to the next (Reviewer 1 on #13270,
        // 30 December). Any other has had its turn, also in the dark: there would be no end to it.
        if !they_wait {
            (self.look_waits, self.place_waits) = (None, None);
        }
        // The newest, and what it saw to the sides as it looked round.
        let places: Vec<_> = (self.seen_round().into_iter().chain(self.recent.back()))
            .filter(|_| shown > 0)
            .map(|frame| (frame.at_us, frame.pose))
            .collect();
        if ![A_LOOK, A_PLACE].contains(&new) {
            // Something else has happened since, and what it does about that is no going on.
            self.own_moves.retain(|own| own.ended_us.is_none());
        }
        if self.opens_its_eyes(view) {
            self.opened_slide_us = None;
        }
        self.weigh_waits = false;
        // A hand that is still there when something else begins one has its own once it is off.
        if let Some(hand) = self
            .touch_waits
            .and_then(|at_us| hand_off(&view.world, at_us))
        {
            (self.touch_waits, self.touch_told) = (None, Some(hand));
        }
        self.pending = false;
        self.stirred = false;
        self.begun_by.clear();
        self.alone = view.nobody_here;
        let before = (self.last_look.take(), std::mem::take(&mut self.to_look_at));
        let asked = self.is_asked(view, now_us);
        let began = Instant::now();
        let came = self.waits_for.begins(self.come(view), now_us);
        self.running = Some(Running {
            came: (came, self.came_since.len()),
            turned: and_now(std::mem::take(&mut self.turned_waits), &view.world),
            world: view.world.clone(),
            shown: places,
            asked_of: asked.then(|| self.weigh.now()),
            beside: BESIDE_THEIR_WORDS.contains(&new),
            seen,
            rang_us,
            id,
            cause,
            cause_id,
            line_ids: self.line_ids.clone(),
            whole: self.lines_whole(),
            at_us: now_us,
            began,
            when: view.time.clone(),
            began_at: Began::of(view, now_us, self.gathered_us),
            acts_first,
            early: None,
            for_them,
            before,
            took: (self.events.len(), self.lines.len()),
            again: self.again.clone(),
            seeing,
            round,
            seen_at_us,
            grey: self.views.newest().filter(|_| seeing).cloned(),
            newest: seen_at_us.zip(urls.pop()),
            small: (seen_at_us.zip(self.recent.back()))
                .map(|(at_us, frame)| (at_us, frame.data_url(), frame.pose)),
            who: Who::of(&view.world),
            somebody: view.sees_somebody(),
            light: light_told(view),
            withheld: self.withheld,
            visits: pai_msgs::WorldVisit::without_a_word(&view.world),
            forgot_us,
            about,
            call: Call::start_since(
                if asked { &self.model } else { &self.thinks },
                ask,
                STEP_WITHIN,
                began,
            ),
        });
    }

    /// One look: takes what arrived, and starts, cuts or ends a step. Call it often (every
    /// 50 ms or so), on the runtime that runs the model's calls.
    pub fn poll(&mut self, now_us: u64, view: &View, fresh: Fresh) -> Vec<Out> {
        self.polled_us = now_us;
        self.found(now_us);
        for said in &mut self.once_said {
            if let Some((_, heard)) = fresh.ended.iter().rfind(|(ended, _)| *ended == said.ask) {
                said.end = Some(match (heard, view.nobody_here) {
                    (false, _) => Told::Unheard,
                    (true, false) => Told::Heard,
                    (true, true) => Told::ToNobody,
                });
                said.to_nobody = (said.end == Some(Told::ToNobody)).then(|| view.time.clone());
            }
        }
        if let Some(light) = &view.now.light
            && light.whose == pai_msgs::LightOwner::Person
        {
            self.persons_light = Some(light.clone());
        }
        let down = view.now.desk.and_then(|desk| desk.head_down);
        if let Some((since, until)) = down.and_then(|down| Some((down.since_us, down.until_us?))) {
            self.looked_up = Some((since, whole_minute(until.saturating_sub(since))));
        }
        let starts = self.skills.0.iter().flat_map(|skill| &skill.starts);
        self.air_over.seen(starts, &view.world, now_us);
        self.numbers_met(view, now_us);
        self.sees_who_came(view);
        let mut fresh = fresh;
        let doing = std::mem::take(&mut fresh.doing);
        self.small_waits |= fresh.looks_found;
        self.still_failed &= !fresh.look_answered;
        let mut out = self.step(now_us, view, fresh);
        if view.awake && !view.pages_out {
            self.asks_whether_still(now_us, view, doing);
            self.fit_passed();
            out.extend(self.fit_found(now_us, view));
            let rested = (self.quiet_us(view, now_us)).is_some_and(|us| us >= OTHERS_REST_US);
            if rested {
                self.fit_owed |= std::mem::take(&mut self.fit_rests);
            }
            self.fact_comes(view);
            self.fits(now_us, view);
            out.extend(self.once_found(now_us, view));
            self.once(now_us, view);
            self.still_found(now_us, view);
            out.extend(self.small_found(now_us, view));
            self.asks_for_something_small(now_us, view);
        }
        out
    }

    fn step(&mut self, now_us: u64, view: &View, fresh: Fresh) -> Vec<Out> {
        let mut out = Vec::new();
        // The lamp's own lines are kept awake or not (it answers its name asleep too).
        let mut fresh = fresh;
        if its_voice_speaks(&view.now) {
            self.voice_us = Some(now_us);
        }
        for mut said in std::mem::take(&mut fresh.said) {
            said.due &= !view.nobody_here;
            // Called once more, a sleeper hadn't had the call before.
            if let Some(call) = self.unanswered_call.take_if(|_| said.due) {
                self.nobody_had(call);
            }
            if self.spoke_us <= Some(said.at_us) {
                self.spoke_us = Some(said.at_us);
                self.spoke_own = said.own && !said.due;
            }
            self.happens(now_us, said.at_us, What::Said(said));
        }
        self.unanswered_call = self.unanswered(view, now_us);
        self.cut.extend(std::mem::take(&mut fresh.cut));
        while self.cut.len() > pai_mind::LINES_KEPT {
            self.cut.pop_front();
        }
        for past in &mut self.past {
            if let What::Said(said) = &mut past.what
                && let Some((_, heard)) =
                    (self.cut.iter()).find(|(of, _)| said.ask.as_ref() == Some(of))
            {
                said.heard = Some(*heard);
                // A remark of its own is told as it begins, so its line can't know that somebody will speak over it: six of a day's
                // stood here as said whole (Reviewer 4 on #13270, 31 December).
                let letters = said.text.chars().filter(|c| !c.is_whitespace()).count();
                said.cut |= (*heard as usize) < letters;
            }
        }
        // The talk's words are told too, and may come here before the line itself does.
        let talk = view.talk.as_ref().and_then(|talk| talk.withheld);
        let care = fresh.care
            || view.in_need_us.is_some()
            || view.all_it_owes().iter().any(|owed| owed.care);
        if let Some(why) = care.then_some(Withheld::Care).or(talk) {
            self.withheld = Some(why);
            self.carried_us = None;
        }
        self.keep_to_room();
        if fresh.model_answered {
            self.model_answered_us = Some(now_us);
        }
        if fresh.model_answered || fresh.look_answered {
            // Whatever wait a failed step left is over.
            self.due_us = None;
        }
        let from_start = !std::mem::replace(&mut self.looked, true);
        self.first_us.get_or_insert(now_us);
        self.opens_again(view.closed, now_us, &mut fresh);
        self.own_time = (!view.with_it()).then(|| {
            let mut own = self.own_time.unwrap_or(OwnTime {
                since_us: now_us,
                from_start,
                moved: 0,
                last_us: None,
                in_act_us: None,
            });
            let mut acts = view.now.doing.iter();
            let act_us =
                acts.find_map(|(who, _, since_us, _)| (who == "body").then_some(*since_us));
            if act_us.is_none() || own.in_act_us != act_us {
                own.moved += fresh.moved.len() as u32;
            }
            own.last_us = own.last_us.max(fresh.moved.iter().max().copied());
            // What ended as the act began, or before, is no move of the act's.
            let goes_on = fresh.moves_us.is_some_and(|at_us| Some(at_us) > act_us);
            if !fresh.moved.is_empty() || goes_on {
                own.in_act_us = act_us;
            }
            // It was under way already as this time began.
            if let Some(at_us) = fresh.moves_us {
                own.moved = own.moved.max(1);
                own.last_us = own.last_us.max(Some(at_us));
            }
            own
        });
        // A line for it, what it looked up, a routine that is due now, what somebody was seen to
        // do, and a voice where nobody is. That nobody is there says no more than that nobody is at the lamp.
        // In a talk that goes on a sentence is nothing new.
        let called = fresh.called.iter().any(|(_, called)| called.open);
        let due = view.due.iter().any(|due| !self.due_before.contains(due));
        // And who comes into its picture or goes: a cat looks up at them in a quiet room, and not at each who walks by in a full office, where
        // the room was busy in every one of 31 an hour (28 Dec, #13080). Whoever comes to the lamp has `arrived` in a busy one too.
        let busy = view.world["room"] == "busy";
        let nobody = (self.alone || view.nobody_here) && !busy;
        let before = self.deeds;
        let deed = self.deeds.came(&view.now, &view.world);
        // What no whole thought was told of yet as a fact is told as something that happened, at its own minute, and begins none.
        let told_us = self.conversation.until_us().max(Some(view.forgot_us()));
        let passed = self.deeds.passes(&view.now).into_iter();
        let passed = passed.filter(|(at_us, _)| Some(*at_us) > told_us);
        let passed = passed.map(|(at_us, what)| (at_us, format!("somebody at the desk {what}")));
        let music = self.deeds.music_ends(&view.world, now_us);
        // By when the world told of it: a thought that began before that had no music in it, though it was playing.
        let music = music.filter(|(known_us, ..)| Some(*known_us) > told_us);
        let music = music.map(|(_, began_us, until_us)| {
            let long = for_how_long(until_us - began_us);
            (
                began_us,
                format!("music played here for {long}, and is over"),
            )
        });
        for (at_us, told) in passed.chain(music) {
            // In the order in which it was, among what waits: a sip is told as the next one comes, and the yawn before it only as they get up. What a running thought has taken stays in its place.
            let taken = self.running.as_ref().map_or(0, |running| running.took.0);
            let taken = taken.min(self.events.len());
            let before = (self.events[taken..].iter()).rposition(|(came_us, _)| *came_us <= at_us);
            let place = taken + before.map_or(0, |n| n + 1);
            self.events.insert(place, (at_us, told));
        }
        let did = self.deeds.done_since(&before);
        // What begins one keeps its place: a yawn isn't forgotten over the light that turns behind it.
        let (waits, comes) = (self.deed_waits, did.filter(|did| self.begins_by(did)));
        let first = waits.filter(|did| self.begins_by(did));
        self.deed_waits = first.or(comes).or(waits).or(did);
        // The room as it finds it once its eyes are open again. That they open is told while it still gets up, and what it sees then passes by.
        let stands = (view.now.posture.as_ref()).is_some_and(|posture| posture.stand == "standing");
        self.unseen |= view.now.eyes_shut.is_some();
        let first_look = self.unseen && view.now.eyes_shut.is_none() && stands && self.sees();
        self.unseen &= !first_look;
        // A voice there counts once somebody is known to have spoken: a beep read as "Okay." came every 2.7 s of an hour alone (29 Dec).
        let nobodys =
            |to: &pai_msgs::SaidTo| matches!(to, pai_msgs::SaidTo::Nobody | pai_msgs::SaidTo::Own);
        let spoke = fresh.said_to.iter().any(|(_, to)| !nobodys(to));
        let glance = self.takes_glances(now_us, std::mem::take(&mut fresh.glances), &view.world);
        if fresh.new
            || called
            || due
            || !fresh.found.is_empty()
            || deed
            || first_look
            || spoke && nobody
            || fresh.passed && !busy
            || fresh.sat_down
            || glance
        {
            self.weigh.comes();
        }
        self.weigh_waits |= called || deed || first_look;
        self.due_before.clone_from(&view.due);
        let turned = fresh.turned;
        self.over = self.over.max(fresh.over);
        self.hushed = self.hushed.max(fresh.hushed);
        let kept_before = self.to_say.is_some();
        for (line, called) in std::mem::take(&mut fresh.called) {
            self.called.retain(|(of, _)| *of != line);
            self.called.push((line, called));
        }
        keep_newest(&mut self.called, MOST_KEPT);
        // call/verdict keeps only its latest line. Recover earlier judgments from
        // the world's numbered history, never the words or any new lines.
        let entries = view.world["happened"]["entries"].as_array();
        let entries = entries.map_or(&[][..], Vec::as_slice);
        for entry in entries {
            // A full world list is longer than our history. Reading its oldest
            // entries again would evict newer judgments on each look.
            let Some(n) = entry["n"].as_u64() else {
                continue;
            };
            if self.said_to_through.is_some_and(|last| n <= last) {
                continue;
            }
            self.said_to_through = Some(n);
            let Some(id) = entry["ref"].as_str() else {
                continue;
            };
            // The last word on the line counts, which may stand in an entry of its own.
            let corrects = |one: &&Value| one["ref"] == id && one["judged"].is_object();
            let last = entries.iter().rfind(corrects).unwrap_or(entry);
            let open = (last["judged"]["open"].as_bool())
                .or_else(|| last["heard"]["called"]["open"].as_bool());
            // For the lamp, and it opened nothing: a stop or a "wait" (contract 0.496).
            match (open, last["to_the_lamp"].as_bool()) {
                (Some(false), Some(true)) if !self.asked_to_be_quiet(id) => {
                    self.answered.retain(|(of, _)| of != id);
                    self.answered.push((id.to_owned(), Became::Stop));
                }
                (Some(true), _) | (_, Some(false)) => {
                    self.answered
                        .retain(|(of, became)| of != id || *became != Became::Stop);
                    if let Some((_, stop)) = self.whom.get_mut(id) {
                        *stop = false;
                    }
                }
                _ => {}
            }
            let to = (last["said_to"].as_str())
                .filter(|_| open == Some(false))
                .and_then(|word| serde_json::from_value(Value::from(word)).ok());
            let known = self.whom(id).copied();
            // Another word than the one known, or none any more as it was for the lamp.
            if known.is_some_and(|known| {
                to.map_or(open == Some(true) || last["to_the_lamp"] == true, |to| {
                    to != known
                })
            }) {
                self.said_to.retain(|(line, _)| line != id);
                self.whom.remove(id);
                if to.is_none() {
                    self.voices.is_somebodys(id);
                    self.worded.is_somebodys(id);
                }
            }
            if let Some(to) = to
                && !self.said_to.iter().any(|(line, _)| line == id)
            {
                self.said_to.push((id.to_owned(), to));
            }
        }
        for (id, to) in std::mem::take(&mut fresh.said_to) {
            use pai_msgs::SaidTo::{Person, Pet, Phone, Radio, Themselves};
            match to {
                Person | Pet | Phone | Themselves => {
                    (self.theirs_us, self.radio_alone) = (now_us, false);
                    self.newest_to = Some(to);
                    self.fit_owed |= to == Themselves;
                    self.fit_rests |= to != Themselves;
                }
                Radio => {
                    let rested_us = now_us.saturating_sub(self.theirs_us);
                    self.radio_alone = rested_us >= RADIO_ALONE_US;
                    if rested_us >= OTHERS_REST_US {
                        self.fit_owed |= std::mem::take(&mut self.fit_rests);
                    }
                }
                _ => {}
            }
            self.on_the_phone |= to == Phone;
            // One sentence in a quiet room is no talk yet.
            self.they_talk |=
                matches!(to, Person | Pet | Themselves) && view.world["room"] != "quiet";
            self.said_to.retain(|(line, _)| *line != id);
            self.said_to.push((id, to));
        }
        keep_newest(&mut self.said_to, MOST_KEPT);
        self.named.append(&mut fresh.named);
        keep_newest(&mut self.named, MOST_KEPT);
        for (line, answered) in std::mem::take(&mut fresh.answered) {
            // That it was a stop stands: its decision says only that nothing was said.
            if self.answered.contains(&(line.clone(), Became::Stop)) {
                continue;
            }
            self.answered.retain(|(of, _)| *of != line);
            self.answered.push((line, answered));
        }
        keep_newest(&mut self.answered, MOST_KEPT);
        // One that was for somebody else is over with that, and one for the lamp is new by its call. A stop or
        // a "wait" opens nothing, and wants nothing done.
        // Taken for the lamp's until somebody has told, though it begins no thought by itself.
        if let Some(line) = fresh.faced_lines.last() {
            self.faced = Some(line.clone());
        }
        self.faced_lines.append(&mut fresh.faced_lines);
        keep_newest(&mut self.faced_lines, MOST_KEPT);
        let (called, said_to, became) = (&self.called, &self.said_to, &self.answered);
        let mut untold = false;
        self.faced_lines.retain(|id| {
            let Some((_, called)) = called.iter().find(|(line, _)| line == id) else {
                return true;
            };
            let to = said_to
                .iter()
                .find(|(line, _)| line == id)
                .map(|(_, to)| to);
            let stops = became.contains(&(id.clone(), Became::Stop));
            untold |=
                !called.open && !stops && matches!(to, None | Some(pai_msgs::SaidTo::NotKnown));
            false
        });
        self.weigh_waits |= untold;
        if untold {
            self.weigh.comes();
        }
        // `pai-act` has had the ask and no longer names it: it was said, or let go. Not heard, nobody
        // knows, and nothing is told.
        match &view.voice {
            Some((said_us, held)) => {
                (self.saying).retain(|say| *said_us <= say.at_us || held.contains(&say.ask));
            }
            None => self.saying.clear(),
        }
        for say in &mut self.saying {
            say.began |= fresh.began.contains(&say.ask);
        }
        // An end answers the ask even when the work began and ended between two looks.
        self.starting
            .retain(|start| !fresh.did.iter().any(|did| did.ask == start.ask));
        for began in self.begun(view, now_us) {
            self.keep_act(now_us, began);
        }
        for request in self.asked_skill.values_mut() {
            request.observe(view.works.as_ref(), &fresh.did, now_us);
        }
        // Said, or not to be said any more: how long they weren't through goes with it.
        let over = |say: &pai_msgs::ActRequest| {
            let ends = fresh.did.iter().map(|did| &did.ask);
            fresh.began.contains(&say.id)
                || ends.into_iter().any(|ask| *ask == say.id)
                    && ![&fresh.no_room, &fresh.gave_way]
                        .iter()
                        .any(|kept| kept.contains(&say.id))
        };
        let offered = self.offered.len();
        self.offered.retain(|(say, ..)| !over(say));
        if self.offered.len() < offered && self.for_room.is_none() && self.skills_wait.is_empty() {
            self.not_in_us = 0;
        }
        let heard = !fresh.lines.is_empty();
        for mut did in std::mem::take(&mut fresh.did) {
            let no_room = fresh.no_room.contains(&did.ask);
            // A skill's run and a remark of its own alike.
            let again = did.ask.contains(AGAIN);
            let kept = no_room
                && (self.skill_found_no_room(&did.ask, view, now_us)
                    || self.found_no_room(&did.ask, view, now_us));
            if let Some(at) = (self.skills_out.iter()).position(|(fit, ..)| fit.ask() == did.ask)
                && let Some((fit, ..)) = self.skills_out.remove(at)
                // Cut short, as with "not now", they have heard what it was about (Quiet 2 on #13392).
                && ["did", "cut"].iter().any(|how| did.went.starts_with(how))
            {
                self.is_told(&fit, now_us);
            }
            let gave_way =
                fresh.gave_way.contains(&did.ask) && self.gave_way(&did.ask, heard, view);
            if kept || gave_way {
                did.went.push_str(", so you keep it until there is room");
            }
            self.saying.retain(|say| say.ask != did.ask);
            self.turning.ends(&did.ask, did.at_us);
            // The wish stands as it stood, and each thought is told of it and how often there was no room ([`Self::no_room_so_far`]): that one more try of it found none is nothing new. Told each time, it was 67 lines and 5,600 letters after
            // ten minutes of others' talk (core-loop-m2 on #13392, 1 January).
            if kept && again {
                self.past.retain(|past| {
                    !matches!(&past.what, What::Act(act) if act.did.ask == did.ask && act.did.went == PICKED)
                });
                continue;
            }
            // "Just nod", and its voice had nodded: the thought behind it was told of a nod with no word of whose it was, and nodded once more (the PM on #13196, 30 December).
            let of = fresh.of_line.iter().find(|(ask, _)| *ask == did.ask);
            if of.is_some_and(|(_, line)| self.has_heard(line, &fresh.heard)) {
                did.went.push_str(FOR_THEM);
            }
            let looked =
                did.went.starts_with("did") && self.words_of(&did.ask).is_some_and(is_a_look);
            let of_a_look = (did.ask.rsplit_once('-'))
                .is_some_and(|(step, _)| self.by_a_look.iter().any(|by| by == step));
            if looked && !of_a_look {
                self.look_waits = Some(now_us);
            }
            if let Some(mut round) = self.round.take_if(|round| round.is_of(&did.ask)) {
                round.ends();
                self.round = looked.then_some(round);
            }
            for own in &mut self.own_moves {
                if own.ask == did.ask {
                    own.ended_us.get_or_insert(now_us);
                }
            }
            // Cut by its own next act or by another part of the lamp: 21 in two hours, and nothing it has to understand (Reviewer 1 on #13196, 30 December).
            let (broke, outdone) = (self.broke, fresh.outdone.contains(&did.ask));
            self.keep_act(now_us, did);
            if outdone {
                self.broke = broke;
            }
        }
        self.turning.sees(view, &fresh.sent, &fresh.frames, now_us);
        let looks = Vec::<pai_msgs::TalkLook>::deserialize(&view.world["signals"]["looking"]);
        let looks = looks.unwrap_or_default().into_iter().map(|look| look.line);
        self.together.append(&mut fresh.together);
        keep_newest(&mut self.together, MOST_KEPT);
        let mut lines: Vec<String> = looks.collect();
        // It looks for one of them and answers them all.
        for of in &self.together {
            if (of.iter()).any(|line| lines.contains(line) || self.looked_for.contains(line)) {
                lines.extend(of.iter().cloned());
            }
        }
        for line in lines {
            if !self.looked_for.contains(&line) {
                self.looking
                    .retain(|(_, ask)| ask.line.as_ref() != Some(&line));
                self.looked_for.push(line);
            }
        }
        keep_newest(&mut self.looked_for, MOST_KEPT);
        for found in std::mem::take(&mut fresh.found) {
            self.looking.retain(|(_, ask)| ask.id != found.ask.id);
            // The talk looked something up for that line too, and tells them.
            let line = found.ask.line.as_ref();
            if !line.is_some_and(|line| self.looked_for.contains(line)) {
                self.happens(now_us, found.at_us, What::Found(found));
            }
        }
        for (at_us, pose) in std::mem::take(&mut fresh.meets) {
            if self.is_news_of_a_place(at_us, pose) {
                self.place_waits = Some(pose);
            }
        }
        self.saw_there.append(&mut fresh.met);
        keep_newest(&mut self.saw_there, MOST_KEPT);
        self.tells_what_looks_saw(now_us);
        for (at_us, looked) in std::mem::take(&mut fresh.looked) {
            self.happens(now_us, at_us, What::Looked(looked));
        }
        self.keeps_newest_looks();
        self.keep_to_room();
        // With a thought when something comes they are for the next one, however long that takes (Reviewer 1, 30 December).
        let notes_from = match self.only_waited {
            true => self.last_whole_us.map_or(0, |last| now_us.min(last)),
            false => now_us,
        }
        .saturating_sub(NOTES_KEEPS.as_micros() as u64);
        while self.notes.front().is_some_and(|(at, _)| *at < notes_from) {
            self.notes.pop_front();
        }
        while self.notes.len() > NOTES_MOST {
            self.notes.pop_front();
        }
        self.once.append(&mut fresh.once);
        keep_newest(&mut self.once, MOST_KEPT);
        if view.awake {
            self.knows_again(now_us);
        } else {
            // It can't tell what is around it, or can't ask its model. That is no sleep: nobody has taken back what they said.
            // Whatever is missing, it couldn't think. That it couldn't tell who was there it says only if that was so all along.
            let (_, blind) = self.gap.get_or_insert((now_us, true));
            *blind &= view.world.is_null();
            // Asked anew once it knows more, on the facts of then.
            self.finding = None;
            self.let_fitting_go("nothing known now");
            self.waiting = None;
        }
        if self.only_waited {
            self.gathered_us = Some(now_us);
        }
        // A bang in an empty room is gathered with the rest ([`Self::gathers`]).
        let gathered = self.gathers(view) && only_heard(&fresh.begun_by);
        let changed = fresh.changed() && !gathered;
        self.to_look_at |= fresh.to_look_at;
        self.event_waits |= fresh.begins;
        if fresh.slide_opens {
            self.opened_slide_us = Some(now_us);
        }
        if fresh.arrived {
            self.turned_told.clear();
            self.turned_waits.clear();
            if let Some(running) = &mut self.running {
                running.turned.clear();
            }
        }
        self.waits_for.sees(&view.world);
        self.touch_waits = self.touch_waits.max(fresh.touched);
        self.still_together(view, now_us);
        // Whoever joins those who are there begins one, whether a thought had waited for them or not, as whoever comes to an empty desk does: 2 of 13 who came or joined were
        // thought about within 5 s (the product owner on #13196, 30 December: "less, but don't lose anything").
        if fresh.came.contains(&On::Another) {
            match self.more_together(view, now_us) {
                true => {
                    self.event_waits = true;
                    self.begun_by.push("joined".into());
                }
                false => fresh.came.retain(|on| *on != On::Another),
            }
        }
        if self.another_has_come(view) {
            self.event_waits = true;
            self.begun_by.push("another".into());
            fresh.came.push(On::Another);
            // They haven't turned to it yet, whoever did before them.
            let people = view.world["people"].as_array().into_iter().flatten();
            let there: Vec<_> = people
                .filter_map(|one| one["visit"]["id"].as_str())
                .collect();
            (self.turned_told).retain(|(visit, _)| there.contains(&visit.as_str()));
        }
        self.turns_wait(view);
        self.begun_by.append(&mut fresh.begun_by);
        keep_newest(&mut self.begun_by, MOST_KEPT);
        fresh.came.extend(self.they_stopped(view));
        self.came_since.append(&mut fresh.came);
        keep_newest(&mut self.came_since, MOST_KEPT);
        self.find_waits |= fresh.finds;
        self.pass_waits |= fresh.passes;
        self.thing_waits |= fresh.things;
        // Unless a thought was told of that find meanwhile.
        self.first_waits |= fresh.firsts || self.thing_waits && fresh.saw_it_too;
        self.perhaps_waits |= fresh.perhaps;
        self.has_its_head = view.has_its_head();
        if changed && fresh.cause_id.is_some() {
            self.faced.clone_from(&fresh.cause_id);
            self.cause_id = fresh.cause_id;
        }
        let was_alone = self.alone || view.nobody_here;
        // By what it waits for, whoever comes has an event of their own. That somebody is there again, as a face was gone for a moment, began a thought past that list, 7 to 9 an hour
        // (Builder 2b on #13196, 30 December).
        let somebody_now = view.awake && !view.nobody_here && !self.only_waited;
        if was_alone && (fresh.stirred && !gathered || somebody_now) {
            self.stirred = true;
            if !changed && !self.pending && fresh.stirred_id.is_some() {
                self.cause_id = fresh.stirred_id;
            }
        }
        // Kept for as long as it is told of.
        let told = |(at_us, told): &(u64, String)| {
            let waits = self
                .events
                .iter()
                .any(|(at, what)| at == at_us && what == told);
            let listed = |past: &Happening| {
                past.at_us == *at_us && matches!(&past.what, What::World(what) if what == told)
            };
            waits || self.past.iter().any(listed)
        };
        let mut across = std::mem::take(&mut self.across);
        across.retain(told);
        let far = (fresh.of_faces.into_iter()).filter(|(_, track)| !self.has_come(track));
        across.extend(far.map(|(told, _)| (now_us, told)));
        self.across = across;
        let mut slight = std::mem::take(&mut self.slight);
        slight.retain(told);
        slight.extend(fresh.slight.into_iter().map(|told| (now_us, told)));
        self.slight = slight;
        self.events
            .extend(fresh.events.into_iter().map(|event| (now_us, event)));
        self.events
            .extend(fresh.own.into_iter().map(|event| (now_us, event)));
        // A noise that was read as words is nobody speaking, once that is said: in an empty office a fan had made 774 lines in 37 min,
        // and by each the quiet began anew, so what waits for a pause never found one (29 Dec, #13080).
        let named = |n: usize| fresh.line_ids.get(n).map(String::as_str);
        for n in 0..fresh.lines.len() {
            self.voices.heard(named(n), now_us);
        }
        if fresh.worded {
            for heard in &fresh.heard {
                self.worded.heard(Some(&heard.line), now_us);
            }
            if fresh.heard.is_empty() {
                self.worded.heard(None, now_us);
            }
        }
        // A quiet begins when the last who spoke has stopped: counted from when a line began, or from the last one that was read,
        // the page said "Someone is speaking, for 40 s" and right below "Nothing has been said for 10 s", 590 of 752 times in an
        // afternoon among people (28 Dec).
        if somebody_speaks(&view.now) {
            let line = view.world["signals"]["turn"]["line"].as_str();
            self.voices.heard(line, now_us);
        }
        self.voices.judged(&self.said_to);
        self.worded.judged(&self.said_to);
        self.heard_us = self.worded.last_us();
        // Its own words count too.
        let words = self.voices.last_us();
        let began = *self.listens_us.get_or_insert(now_us);
        self.words_us = words.max(self.spoke_us).max(self.voice_us).or(Some(began));
        // Whether anything was said while its ears were shut nobody knows.
        self.words_us = self.words_us.max(self.opened_us);
        for heard in fresh.heard {
            self.happens(now_us, heard.at_us, What::Heard(heard));
        }
        // One in which nothing was said, by it or to it, was its name misheard, 23 of 33 in two hours. That it was called and never answered is one all the same (the PM on
        // #13196, 30 December).
        if fresh.talk_over {
            let since = std::mem::replace(&mut self.talk_over_us, now_us);
            if self.has_talked(since) {
                self.talk_waits = true;
                self.begun_by.push("conversation_over".into());
            }
        }
        self.keep_to_room();
        self.lines
            .extend(fresh.lines.into_iter().map(|line| (now_us, line)));
        self.line_ids.extend(fresh.line_ids);
        // Whichever of the two came first: somebody looked at it, something was said, and neither has been told. Only once it is known that somebody said it: a line comes before the gate's word on it, and a
        // beep would begin one wherever somebody had looked over since the last (first-hey and Reviewer 4 on #13392, 2 January).
        let counted = self.glances.is_some() && !self.glance_waits;
        if counted && (self.untold_talk().any(|to| to.is_some())) {
            self.glance_waits = true;
            self.weigh.comes();
        }
        for again in fresh.again {
            self.read_again(again, now_us);
        }
        for past in &mut self.past {
            if let What::Heard(heard) = &mut past.what
                && let Some((_, called)) = self.called.iter().find(|(of, _)| *of == heard.line)
            {
                // A stop or a "wait" opens nothing, and was said to it.
                let quiet = (self.answered.iter())
                    .any(|(of, became)| *of == heard.line && *became == Became::Stop);
                heard.to_lamp = Some(called.open || quiet);
                // A name confirmed in the first words is none in others, whenever that word comes.
                let named =
                    self.named.contains(&heard.line) && !self.reworded.contains(&heard.line);
                heard.text = pai_mind::call::addressed(&heard.text, named).into_owned();
            }
        }
        self.keep_whom();
        if !fresh.frames.is_empty() {
            self.look_failed_us = None;
        }
        if self.only_new
            && let Some(newest) = fresh.frames.last()
            && newest.jpeg.len() <= FRAME_MOST_BYTES
        {
            self.views.sees(newest.at_us, &newest.jpeg);
        }
        if let Some(round) = &mut self.round {
            for frame in fresh
                .frames
                .iter()
                .filter(|frame| !frame.jpeg.is_empty() && frame.jpeg.len() <= FRAME_MOST_BYTES)
            {
                round.sees(frame, view);
            }
        }
        // One whose end is never told keeps no pictures for good.
        let looks = |round: &Round| {
            (self.own_moves.iter()).any(|own| round.is_of(&own.ask) && own.brought(now_us))
        };
        self.round
            .take_if(|round| round.is_of_who_has_gone(view) || !round.is_over() && !looks(round));
        // The newest few wait for the next moment, whichever of them it shows.
        self.recent.extend(
            fresh
                .frames
                .into_iter()
                .filter(|frame| !frame.jpeg.is_empty() && frame.jpeg.len() <= FRAME_MOST_BYTES),
        );
        while self.recent.len() > self.pictures {
            self.recent.pop_front();
        }
        // Only the newest is ever shown large.
        let older = self.recent.len().saturating_sub(1);
        for frame in self.recent.iter_mut().take(older) {
            frame.large = None;
        }
        let let_go = (
            self.keep_weightiest(),
            keep_newest(&mut self.lines, KEPT_UNTOLD),
        );
        keep_newest(&mut self.line_ids, KEPT_UNTOLD);
        self.let_go += let_go.0 + let_go.1;
        if let Some(running) = self.running.as_mut() {
            running.took.1 = running.took.1.saturating_sub(let_go.1);
        }
        // A step in flight is never cut by a new moment: an event waits for it to end, and
        // then starts the next step at once.
        if changed && self.running.is_some() {
            self.pending = true;
        }
        if let Some(acts) = self.goes_early(view, now_us) {
            for act in &acts {
                let words = format!("{} {}", record::name(act.action.kind), act.action.what);
                if view.head.is_some() && takes_the_head(act.action.kind) {
                    self.turning.asks(&act.id, now_us);
                }
                self.moves(&act.id, &words, now_us);
                self.is_asked_for(act.id.clone(), words);
            }
            if let Some(running) = self.running.as_mut() {
                running.early = Some(acts.clone());
            }
            if !acts.is_empty() {
                out.push(Out::Early(acts));
            }
        }
        if let Some(running) = self.running.as_mut()
            && let Some(said) = running.call.taken()
        {
            let running = self.running.take().expect("a step is running");
            let who = running.who.clone();
            let took = running.began.elapsed();
            match &said {
                Ok(text) => {
                    let refused = record::parse(text).err();
                    let how = if refused.is_some() {
                        "refused"
                    } else {
                        "whole"
                    };
                    running.ended(now_us, how, Some(text), refused.map(|why| why.0));
                }
                Err(why) => running.ended(now_us, "failed", None, Some(why)),
            }
            match said {
                Ok(text) => {
                    if std::mem::take(&mut self.once_missed) {
                        self.waited.0.clear();
                    }
                    self.again.retain(|again| !running.again.contains(again));
                    let record = record::parse(&text);
                    self.taken(running.took, record.is_err());
                    self.fit_owed = true;
                    let record = record.and_then(|record| {
                        // Its better words are a line's too. Only by itself, so that the numbers of the
                        // new lines stay as they were told ([`ForMe`]).
                        let better = (running.again.iter())
                            .rfind(|(_, _, what)| matches!(what, Reread::Words(_)));
                        let better = better.map(|(_, line, _)| line);
                        let (told, cause) = ((&running.line_ids[..], running.whole), running.cause);
                        answered(record, told, better, cause, &running.cause_id)
                    });
                    let said = listened(&format!("{text}\n"));
                    // What answers a line said to the lamp is left out before the rest is packaged:
                    // the step's move and light would go with its talk.
                    let mut theirs = Vec::new();
                    let record = record.map(|mut record| {
                        if let Some(asked) = running.asked_of {
                            self.weigh.answered(asked);
                        }
                        // What went out early has its number, and so have those behind it.
                        let mut passed = Vec::new();
                        if running.early.as_ref().is_none_or(Vec::is_empty)
                            && running.is_another_light(view)
                        {
                            passed = record::without_steps_of_light(&mut record);
                        }
                        let mut lines = std::mem::take(&mut record.lines);
                        record.lines.clone_from(&lines);
                        let called = |line: &str| {
                            let mut lines = self.called.iter();
                            lines.any(|(id, called)| id == line && called.open)
                        };
                        let looked_for = |line: &str| self.looked_for.iter().any(|of| of == line);
                        // The line a step with no new one still means.
                        let before = self
                            .heard_last(running.at_us)
                            .filter(|_| running.line_ids.is_empty());
                        let (mut record, left_out, talks) = its_own(
                            record,
                            said.as_ref(),
                            called,
                            looked_for,
                            before,
                            running.beside,
                        );
                        // Only now: what somebody said to the lamp is the talk's by now, and a line between others was only beside
                        // what it thought of by itself (Moves, 28 Dec).
                        let mut not_asked = Vec::new();
                        if running.asked_of.is_none() {
                            lines.retain(|line| !left_out.contains(line));
                            record.lines = lines;
                            not_asked = record::only_thinks(&mut record, self.attends.is_some());
                        }
                        // Still about a line that an earlier moment told: the talk knows what became of it.
                        if matches!(said, Some(Listened::ForMe(_)))
                            && running.line_ids.is_empty()
                            && let Some(line) = self.heard_last(running.at_us)
                        {
                            name_the_line(&mut record, line);
                        }
                        // Taken out with nothing said of it, it was wished again in 27 of 30 steps;
                        // told why, in none, nor a step later once its history has it too
                        // (core-loop-m2, 25 Dec, on #12964).
                        for what in talks {
                            self.happens(now_us, now_us, what);
                        }
                        if !left_out.is_empty() {
                            out.push(Out::TheTalkers(running.id, left_out.len()));
                        }
                        theirs = [passed, not_asked, left_out].concat();
                        // A glance goes left, then right, as a person's would.
                        // What has gone out already is in no talk's package: a yes taken back meanwhile leaves its words standing, and
                        // the same lean went once more with them (Mood 2 on #13122).
                        let went = running.early.as_ref().is_some_and(|acts| !acts.is_empty());
                        let mut record = match went {
                            true => record,
                            false => record::packaged(record, running.id % 2 == 1),
                        };
                        // Only the receipt this step saw may travel back. A second copy
                        // of the action or a receipt written by the model counts for nothing.
                        let mut still = running
                            .rang_us
                            .filter(|at| self.unanswered(view, now_us) == Some(*at));
                        record.actions.retain_mut(|action| {
                            if action.kind != ActionKind::Talk {
                                return true;
                            }
                            action.args.remove(pai_msgs::MindTalk::RANG_US);
                            // What is to be done once is another question's ([`Self::once`]).
                            action.args.remove(pai_msgs::MindTalk::ASKED);
                            // By its words the model names a look-up, by its id the voice finds it. One
                            // that found nothing, or that nobody made, has no pages to tell.
                            let looked_up = pai_msgs::MindTalk::LOOKED_UP;
                            let named = action.args.remove(looked_up);
                            let named = named.as_ref().and_then(Value::as_str);
                            if let Some(id) = named.and_then(|words| found_by(&self.past, words)) {
                                action.args.insert(looked_up.into(), json!(id));
                            }
                            if action.what != pai_msgs::MindTalk::WAKE_AGAIN {
                                return true;
                            }
                            let Some(at) = still.take() else {
                                return false;
                            };
                            self.called_again_us = at;
                            // Until the next one sounds they sleep on.
                            self.nobody_had(at);
                            action.args.clear();
                            action
                                .args
                                .insert(pai_msgs::ActRequest::RINGS.into(), json!(true));
                            action.answers = None;
                            action
                                .args
                                .insert(pai_msgs::MindTalk::RANG_US.into(), json!(at));
                            true
                        });
                        record
                    });
                    // Its history shows none of them either, or it writes them again.
                    let text = record::without(&text, &theirs);
                    match record {
                        Ok(record) => {
                            if !record.dropped.is_empty() {
                                out.push(Out::Dropped(running.id, record.dropped.len()));
                            }
                            // The same feeling named again goes on. With an answer that names none, `still` above
                            // all, it is what `pai-expression` holds: that alone lets it fade.
                            match crate::feeling::named(&record.answers.mood) {
                                Some(Some(kind))
                                    if self.felt.is_none_or(|felt| felt.kind != kind) =>
                                {
                                    self.felt = Some(pai_msgs::StepFelt {
                                        kind,
                                        since_us: running.at_us,
                                    });
                                }
                                Some(None) => self.felt = None,
                                Some(Some(_)) => {}
                                None => {
                                    if let Some(held) =
                                        felt_now(&view.world, now_us, running.at_us, self.forgot_us)
                                    {
                                        self.felt = held;
                                    }
                                }
                            }
                            // So does what it attends to: `still`, or the same one named again.
                            // Then only when it was last said moves on.
                            let again = match (&record.attending, &self.attends) {
                                (Some(record::Attending::Still), Some(_)) => true,
                                (Some(record::Attending::On(to, which)), Some((held, was))) => {
                                    held.to == *to && was == which
                                }
                                _ => false,
                            };
                            if again {
                                if let Some((held, _)) = &mut self.attends {
                                    held.said_at_us = Some(running.at_us);
                                }
                                // At every step: somebody may have the head for longer than the
                                // body keeps where it pointed, or have moved the thing.
                                self.keep_no_thing_by_who_has_gone(view);
                                let grey = running.grey.clone();
                                self.find(running.newest.as_ref(), running.then(), grey);
                            } else if let Some(record::Attending::On(to, which)) = record.attending
                            {
                                let named = pai_msgs::ThoughtAttends {
                                    step: step_id(&self.run, running.id),
                                    to,
                                    since_us: running.at_us,
                                    said_at_us: None,
                                    seen_at_us: running.seen_at_us,
                                    // Where a thing is comes with the answer of [`Self::find`].
                                    at: None,
                                };
                                self.turning.lets_go();
                                if let Some((was, what)) = self.attends.replace((named, which)) {
                                    self.attended.push_back((
                                        attended(was.to, what.as_deref()),
                                        running.at_us.saturating_sub(was.since_us),
                                    ));
                                    if self.attended.len() > NOTES_MOST {
                                        self.attended.pop_front();
                                    }
                                }
                                (self.finding, self.first_found) = (None, None);
                                (self.no_place, self.unheld) = (None, None);
                                self.keep_no_thing_by_who_has_gone(view);
                                let (grey, then) = (running.grey.clone(), running.then());
                                if let Some((_, Some(what))) = &self.attends {
                                    let pose = then.as_ref().and_then(|then| then.pose);
                                    self.asked_in.is_named_anew(what, grey.as_ref(), pose);
                                }
                                self.find(running.newest.as_ref(), then, grey);
                                // With nobody who sends the head there, there is nothing to wait for.
                                self.names_anew =
                                    self.finding.is_some() && self.turning.is_sent_by_somebody();
                                // It knows already where that is: the head is about to be sent there just so.
                                let at = self.attends.as_ref().and_then(|(held, _)| held.at);
                                if let Some(at) = at.filter(|_| self.turning.is_sent_by_somebody())
                                {
                                    self.turning.found(at, self.polled_us);
                                }
                            }
                            // No part ever sees such an ask, so its end is told here, as every
                            // other's is (contract 0.115): once, in the next moment.
                            for (ask, why) in record.dropped {
                                let dropped = Did {
                                    at_us: now_us,
                                    ask: String::new(),
                                    what: ask,
                                    went: format!("dropped, {why}, your ask"),
                                };
                                self.keep_act(now_us, dropped);
                            }
                            let mut actions = record.actions;
                            for action in &mut actions {
                                may_tell(action, &running.visits);
                            }
                            let step = ThoughtStep {
                                id: step_id(&self.run, running.id),
                                at_us: running.at_us,
                                seen_at_us: running.seen_at_us,
                                last_saw: (self.last_seeing.as_ref())
                                    .filter(|_| running.seen_at_us.is_none())
                                    .map(|saw| pai_msgs::StepSaw {
                                        at_us: saw.at_us,
                                        what: saw.what.clone(),
                                    }),
                                felt: self.felt,
                                attends: self.attends.as_ref().map(|(held, which)| {
                                    pai_msgs::StepAttends {
                                        to: held.to,
                                        what: which.clone(),
                                        since_us: held.since_us,
                                    }
                                }),
                                withheld: running.withheld,
                                forgot_us: Some(running.forgot_us),
                                cause: running.cause,
                                cause_id: running.cause_id,
                                answers: record.answers,
                                actions,
                            };
                            self.last_whole_us = Some(now_us);
                            self.list.is_told(&running.world);
                            // Told is what stood in a thought that came whole: only now is anything waited for no more.
                            let (came, n) = &running.came;
                            self.came_since.drain(..(*n).min(self.came_since.len()));
                            let clock = view.clock.map(|(minute, _)| minute);
                            let said = record.waits.unwrap_or_default();
                            self.waits_for
                                .told(came, said, &running.world, clock, now_us);
                            are_told(&mut self.turned_told, running.turned, &running.world);
                            keep_newest(&mut self.turned_told, MOST_KEPT);
                            self.shown_places.extend(running.shown);
                            keep_newest(&mut self.shown_places, MOST_KEPT);
                            // One without pictures leaves it at what an earlier one was shown.
                            if running.seeing {
                                self.views.is_shown(running.grey);
                            }
                            if running.round {
                                self.round.take_if(|round| round.is_over());
                            }
                            // It was told what they have left there since.
                            let noted_before_left =
                                (self.left_at_us).is_some_and(|left| running.at_us <= left);
                            let notice = |at_us: u64, what: &str| pai_msgs::MindNotice {
                                at_us,
                                what: what.to_owned(),
                                forgot_us: step.forgot_us,
                            };
                            // Only a step that was shown a picture saw anything, when it was taken.
                            if let Some(at_us) = step.seen_at_us
                                && !step.answers.seeing.trim().is_empty()
                            {
                                let seeing = step.answers.seeing.trim();
                                self.last_look = Some((running.who.clone(), running.somebody));
                                // What it says it saw to the sides stands in no picture of what is ahead.
                                if let Some((at_us, url, pose)) =
                                    running.small.filter(|_| !running.round)
                                    && (self.described.as_ref()).is_none_or(|described| {
                                        described.what != seeing
                                            || !crate::describe::same_place(described.pose, pose)
                                    })
                                {
                                    self.described = Some(Described {
                                        at_us,
                                        what: seeing.to_owned(),
                                        url,
                                        pose,
                                        who: running.who,
                                        somebody: running.somebody,
                                    });
                                }
                                self.last_seeing = Some(notice(at_us, seeing));
                            }
                            // The newest picture decides, also when it says nothing of anybody: how
                            // somebody looked goes with them.
                            if let Some(at_us) = step.seen_at_us {
                                let people = step.answers.people.trim();
                                self.last_people =
                                    (!people.is_empty()).then(|| notice(at_us, people));
                            }
                            let aware = step.answers.awareness.trim();
                            if !aware.is_empty() {
                                self.last_aware = Some(notice(step.at_us, aware));
                            }
                            if let Some(why) = why_it_chose(&step) {
                                if self.chose.len() == pai_msgs::WorldSelf::LAST_MOST {
                                    self.chose.pop_front();
                                }
                                self.chose.push_back(pai_msgs::MindReason {
                                    step: step.id.clone(),
                                    notice: notice(step.at_us, &why),
                                });
                            }
                            if let Some(why) = step.withheld {
                                let at_us = step.at_us;
                                self.last_withheld = Some(pai_msgs::MindWithheld { at_us, why });
                            }
                            if step.check().is_ok() && !noted_before_left {
                                for action in &step.actions {
                                    if action.kind == record::Kind::Note
                                        && !kept_nowhere(&step, action)
                                    {
                                        self.notes.push_back((now_us, action.what.clone()));
                                    }
                                }
                                while self.notes.len() > NOTES_MOST {
                                    self.notes.pop_front();
                                }
                            }
                            let jobs = skill_requests(&step, now_us, &running.seen, view);
                            // Those that are the very same, wherever they stand by now: whatever the whole says otherwise goes as it says.
                            let early = running.early.as_deref().unwrap_or_default();
                            let gone: Vec<String> = (step.actions.iter().enumerate())
                                .map(|(n, action)| request(&step, n, action, now_us))
                                .filter(|whole| early.iter().any(|act| act.action == whole.action))
                                .map(|act| act.id)
                                .collect();
                            for (n, action) in step.actions.iter().enumerate() {
                                let words =
                                    format!("{} {}", record::name(action.kind), action.what);
                                if action.kind != record::Kind::Note {
                                    (self.waited_before.iter_mut())
                                        .filter(|before| before.step == step.id)
                                        .for_each(|before| before.did.push(words.clone()));
                                }
                                let ask = format!("{}-{n}", step.id);
                                if let Some(skill) = skill_of(action)
                                    && step.check().is_ok()
                                {
                                    if self.skills.0.iter().any(|s| s.page && s.name == skill) {
                                        self.asked_skill.insert(
                                            skill.to_owned(),
                                            crate::fits::Request::new(ask.clone(), now_us),
                                        );
                                    }
                                    self.starting.push(Starting {
                                        ask: ask.clone(),
                                        skill: skill.to_owned(),
                                        at_us: now_us,
                                    });
                                }
                                if action.waits_for_a_turn() && step.check().is_ok() {
                                    self.to_say = Some(request(&step, n, action, step.at_us));
                                    self.to_say_to.clone_from(&who);
                                } else if action.kind == ActionKind::Talk && step.check().is_ok() {
                                    // What answers somebody is the talk's own.
                                    if action.answers.is_none() {
                                        let say = request(&step, n, action, step.at_us);
                                        self.offers(say, who.clone());
                                    }
                                    self.saying.push(Saying {
                                        ask: ask.clone(),
                                        what: action.what.clone(),
                                        at_us: now_us,
                                        began: false,
                                    });
                                }
                                if !gone.contains(&ask) {
                                    if view.head.is_some()
                                        && takes_the_head(action.kind)
                                        && step.check().is_ok()
                                    {
                                        self.turning.asks(&ask, now_us);
                                    }
                                    self.moves(&ask, &words, now_us);
                                    self.is_asked_for(ask, words);
                                }
                            }
                            while self.asked.len() > MOST_KEPT {
                                self.asked.pop_front();
                            }
                            if step.check().is_ok() {
                                let asked = crate::lookup::asked(&step).into_iter();
                                self.looking.extend(asked.map(|ask| (now_us, ask)));
                            }
                            self.has_done = step.actions.iter().any(|action| {
                                [ActionKind::Act, ActionKind::Body].contains(&action.kind)
                                    && skill_of(action).is_none()
                            });
                            match step.check() {
                                Ok(()) => out
                                    .push(Out::Step(Box::new(step), Finished { took, gone, jobs })),
                                Err(_) => out.push(Out::Refused(
                                    running.id,
                                    Refused("a step the contract refuses"),
                                )),
                            }
                            // A picture alone is no news: the camera streams, as eyes do.
                            let after = self.conversation.until_us();
                            let new = self.news(after, running.at_us);
                            self.conversation.keep(
                                Entry::new(running.at_us, &running.when, text)
                                    .begun(running.began_at),
                                new,
                            );
                            // What came while it ran waits for the next.
                            self.gathered_us =
                                self.gathered_us.filter(|until| *until > running.at_us);
                            if noted_before_left {
                                self.conversation.lets_go_of_notes();
                            }
                        }
                        // A refused answer is not kept: the model isn't shown it as its own turn.
                        Err(why) => out.push(Out::Refused(running.id, why)),
                    }
                }
                // The route refused a step that carried a picture: the step goes on at once
                // without it, its moment kept, and pictures rest for `PICTURES_PAUSE` (the PM's
                // 15:35 on #12464: nothing hangs and nothing is lost).
                Err(why) if refused(&why) && running.seeing => {
                    self.images_refused += 1;
                    self.recent.clear();
                    self.round = None;
                    (self.described, self.first_found) = (None, None);
                    self.asked_in.forget();
                    self.pictures_off_until_us = Some(now_us + PICTURES_PAUSE.as_micros() as u64);
                    self.pending = true;
                    out.push(Out::ImagesRefused(running.id, self.images_refused));
                }
                Err(why) => {
                    // A request the service refuses (a 4xx) is let go with its moment, so the
                    // next step never sends it again; a step that failed on the way (no answer,
                    // a 5xx) keeps its moment for the next. Neither touches the history.
                    if refused(&why) {
                        self.again.retain(|again| !running.again.contains(again));
                        self.taken(running.took, false);
                    }
                    // A step that carried a picture tells its failure without the service's own
                    // words: they may speak of the picture (blue's privacy read on #12668).
                    let why = if running.seeing {
                        without_words(&why)
                    } else {
                        why
                    };
                    out.push(Out::Failed(running.id, why));
                }
            }
            // An answer that can't be used is none: what it had is new still, and a model that always answers so isn't asked without end.
            let failed = match out.last() {
                Some(Out::Failed(..)) => true,
                Some(Out::Refused(..)) => self.only_new,
                _ => false,
            };
            self.failures = if failed { self.failures + 1 } else { 0 };
            if failed {
                self.thought_of = None;
            }
            // Not when the talk's model answered since this step began: the way is open again.
            let open = self.model_answered_us.is_some_and(|at| at > running.at_us);
            let wait = if failed && !open {
                failed_wait(self.failures)
            } else {
                Duration::ZERO
            };
            self.due_us = Some(now_us + wait.as_micros() as u64);
        }
        let stepped = matches!(out.last(), Some(Out::Step(..)));
        out.extend(self.theirs_first(view, now_us));
        // The thought behind their words begins in this very look: it is told what only the one just let go was shown.
        self.tells_what_looks_saw(now_us);
        // One turned to the lamp as the step ends has what it keeps at once.
        let turned = turned || !kept_before && view.faced;
        if !view.awake || view.pages_out {
            // Nothing new is begun without facts, without a model, or without what they asked of it. What came is
            // told with the first step after.
            self.pending |= changed;
            // Turned to it by now, they needn't turn a second time.
            self.turned_first |= turned && self.to_say.is_some();
            // Nor is a picture waited for: with the moment gone it would be asked for at every look.
            self.larger = None;
            return out;
        }
        self.keeps_in_sight(view, now_us);
        out.extend(self.kept_until_turned(view, turned, now_us));
        // The skill first: it was what the lamp had wished for longest. The remark then waits for a step that ended since, as after any
        // "no room", and is over once the skill has spoken. By the run's own end it would wait for ever where that is never told.
        let skill = self.skill_for_room(view, stepped, now_us);
        match (&skill, &mut self.for_room) {
            (Some(_), Some(remark)) => remark.stepped = false,
            (Some(_), None) => {}
            (None, _) => out.extend(self.kept_for_room(view, stepped, now_us)),
        }
        out.extend(skill);
        // A summary waiting is swapped in between two steps, before the next starts: a stream
        // that never stops has no other quiet moment.
        self.summarise(changed, &mut out);
        if self.running.is_none() {
            let due = self.due_us.is_none_or(|due| now_us >= due);
            let cause = if changed || self.pending || self.stirred && due {
                Some((Cause::Change, "event"))
            } else {
                let clock = due && !self.awaits_a_start(view) && !self.rests(view, now_us);
                let new = clock.then(|| self.what_is_new(view, now_us)).flatten();
                let waits = new.is_some() && self.waits_to_see(view, now_us);
                if waits && self.held.is_none() {
                    self.held = Some(now_us);
                    self.turning.is_waited_for();
                }
                if new.is_none() {
                    // What was new is as it was before, and nothing waits any more: else the next thought, minutes later, would be counted as having
                    // waited so long (Builder 2b, 30 December).
                    self.held = None;
                }
                new.filter(|_| !waits).map(|new| (Cause::Clock, new))
            };
            match cause {
                Some(_) if self.waits_for_larger(view, now_us) => self.pending |= changed,
                Some((cause, new)) => {
                    self.larger = None;
                    if let Some(since_us) = self.held.take() {
                        let end = match cause {
                            Cause::Clock => self.turning.ended(),
                            Cause::Change => crate::turning::End::Else,
                        };
                        let waited_us = now_us.saturating_sub(since_us);
                        self.waits.ends(self.turning.behind(), end, waited_us);
                    }
                    self.begin(cause, new, view, now_us);
                }
                None => self.larger = None,
            }
        }
        out
    }

    /// Whether a thought, for which something is new, waits until a picture shows where its head turned to by its own wish. Not while somebody needs it now or
    /// something new is there to weigh, nor where no picture can be had: then it thinks on with what it has.
    fn waits_to_see(&self, view: &View, now_us: u64) -> bool {
        let pictures = self.sees()
            && self.look_failed_us.is_none()
            && self.wants_picture(now_us)
            && view.now.eyes_shut.is_none();
        let asks_where = self.asks_where();
        // Nor while a wake-up call is unanswered, or behind words said to the lamp.
        let nobody_waits =
            self.unanswered(view, now_us).is_none() && self.words_to_it().next().is_none();
        let nothing_new = !view.needs_it_now() && !self.weigh.is_due() && nobody_waits;
        pictures && nothing_new && (asks_where || self.turning.is_away())
    }

    /// Whether the thing it has just named is still looked for.
    fn asks_where(&self) -> bool {
        self.names_anew && self.finding.is_some()
    }

    /// Writes down in the day's record that a look was asked, of the pictures taken at `pictures`: the older one of its place and the newest, or that alone.
    /// `differed`: what made it another ([`crate::describe::Describer::differed`]).
    pub fn look_asked(
        &self,
        n: u64,
        ask: &Ask,
        (pictures, turned): (Vec<u64>, bool),
        differed: &[String],
        view: &View,
        now_us: u64,
    ) -> Option<About> {
        let (record, model) = self.record.as_ref()?;
        let mut about = record.about(&format!("{}-look", step_id(&self.run, n)));
        about.knows(view.forgot_us());
        let given = crate::day_rows::Given {
            cause: "look",
            cause_id: None,
            events: differed,
            new: match (turned, pictures.len()) {
                (true, _) => "turned",
                (_, 0 | 1) => "never seen",
                _ => "another",
            },
            pictures,
            model,
            world: &Value::Null,
            from: (&[], &[]),
        };
        crate::day_rows::given(&about, now_us, &given, ask);
        Some(about)
    }

    /// Writes down there too that how somebody seems was asked, of the picture taken at `at_us`: `turned`, as they had turned to it.
    pub fn face_asked(
        &self,
        n: u64,
        ask: &Ask,
        (at_us, turned): (u64, bool),
        view: &View,
        now_us: u64,
    ) -> Option<About> {
        let (record, model) = self.record.as_ref()?;
        let mut about = record.about(&format!("{}-face", step_id(&self.run, n)));
        about.knows(view.forgot_us());
        let given = crate::day_rows::Given {
            cause: "face",
            cause_id: None,
            events: &[],
            new: if turned { "turned" } else { "another" },
            pictures: vec![at_us],
            model,
            world: &Value::Null,
            from: (&[], &[]),
        };
        crate::day_rows::given(&about, now_us, &given, ask);
        Some(about)
    }

    /// What it waited for was of something that is forgotten: it goes, and so does a thought that was told of it.
    pub fn forget_waits(&mut self) -> Option<Out> {
        self.waits_for.forget();
        self.came_since.clear();
        self.thought_of = None;
        (self.running.take()).map(|running| running.cut("fresh_start"))
    }

    /// What its thoughts wait for, to be kept over a new start ([`crate::waits::Waits::kept`]); none while it was told something no record may have.
    pub fn waits_kept(&self, now_us: u64, wall_ms: u64) -> Option<Value> {
        self.withheld
            .is_none()
            .then(|| self.waits_for.kept(now_us, wall_ms))?
    }

    /// Goes on waiting for what the one before this start had waited for.
    pub fn takes_up_waits(&mut self, kept: &Value, now_us: u64, wall_ms: u64) {
        self.waits_for = WaitsFor::taken_up(kept, now_us, wall_ms);
    }

    /// What has come of what a thought waits for.
    fn come(&self, view: &View) -> Vec<On> {
        self.waits_for
            .come(&view.world, |on| self.came_since.contains(&on))
    }

    /// Whether their call or their talk with each other is over by now, by what the world makes of the lines: a call once nobody has said a word for a minute, as who is on the
    /// phone listens too; a talk once the room is quiet, so that two who go on behind a sip of tea have had one. Each once, and also where a thought in the middle of it was told all their lines.
    /// By ten seconds of silence it was 20 and 21 an hour (30 December, #13196).
    ///
    /// To the world a television talks as they do: with one on the room is never quiet, and no talk or call beside it would ever be over (Stage and Mirror PM on the head before the door, Reviewer 5 here).
    fn they_stopped(&mut self, view: &View) -> Vec<On> {
        let nobody = self.radio_alone || view.world["voices_recent"] == 0;
        let quiet = self.radio_alone || view.world["room"] == "quiet";
        let call = nobody && std::mem::take(&mut self.on_the_phone);
        let talk = quiet && std::mem::take(&mut self.they_talk);
        let over = [(call, On::Call), (talk, On::Talk)];
        over.into_iter()
            .filter(|(is, _)| *is)
            .map(|(_, on)| on)
            .collect()
    }

    /// Keeps who turns to it anew until a thought has begun: whoever the one under way began with is none.
    fn turns_wait(&mut self, view: &View) {
        let mut told = self.turned_told.clone();
        if let Some(running) = &self.running {
            are_told(&mut told, running.turned.clone(), &running.world);
        }
        if !turns_anew(&view.world, &told) {
            return;
        }
        for one in turned_to_it(&view.world) {
            let known = |(visit, _): &(String, Option<String>)| *visit == one.0;
            if !told.iter().any(known) && !self.turned_waits.iter().any(known) {
                self.turned_waits.push(one);
            }
        }
        keep_newest(&mut self.turned_waits, MOST_KEPT);
    }

    /// A step asks for `words`: is it a look, what it sees by that is its own doing.
    fn moves(&mut self, ask: &str, words: &str, now_us: u64) {
        if is_a_look(words) && !self.own_moves.iter().any(|own| own.ask == ask) {
            let step = ask.rsplit_once('-').map_or(ask, |(step, _)| step);
            self.own_moves.push(OwnMove {
                ask: ask.to_owned(),
                from_us: now_us,
                ended_us: None,
                of_a_look: self.by_a_look.iter().any(|by| by == step),
            });
            keep_newest(&mut self.own_moves, MOST_KEPT);
        }
    }

    /// Tells what looks without an older picture saw ([`Fresh::met`]).
    ///
    /// Where no thought was shown the place since, as the head had gone on by then or it was the lamp's own look, the next one is told what was there. A thought from before that look
    /// is none: what was put down between the two is in the first picture kept of the place, and no later look would find it new.
    fn tells_what_looks_saw(&mut self, now_us: u64) {
        for (at_us, pose, seen) in std::mem::take(&mut self.saw_there) {
            let of_it = |(when, of): &(u64, Option<pai_msgs::head_settle::Pose>)| {
                *when >= at_us && crate::describe::same_place(*of, pose)
            };
            let shown = self.shown_places.iter().any(of_it);
            // Only the one under way has it: told is what stood in a thought that came whole, and they may speak to the lamp and end this one (Radio on #13270, 30 December).
            if !shown && (self.running.as_ref()).is_some_and(|one| one.shown.iter().any(of_it)) {
                self.saw_there.push((at_us, pose, seen));
                continue;
            }
            if !shown {
                let told = format!(
                    "you looked at a place for the first time, or for the first time since somebody else was here, and saw: \"{}\"",
                    seen.replace('"', "'").replace(['\n', '\r'], " ")
                );
                self.happens(now_us, at_us, What::Looked(told));
            }
        }
    }

    /// Whether a thought was shown the place at `pose` at about `at_us`.
    fn was_shown(&self, at_us: u64, pose: Option<pai_msgs::head_settle::Pose>) -> bool {
        let every = crate::describe::EVERY.as_micros() as u64;
        let now = self.running.iter().flat_map(|one| &one.shown);
        (self.shown_places.iter()).chain(now).any(|(when, of)| {
            when.abs_diff(at_us) < every && crate::describe::same_place(*of, pose)
        })
    }

    /// Whether a look without an older picture of its place, the one of `at_us`, begins a thought: not where one was shown that place just then, nor where the lamp had only turned there itself
    /// (the PM on #13270, 30 December: of 39 things and people 16 were lost without it, and none with it).
    fn is_news_of_a_place(&self, at_us: u64, pose: Option<pai_msgs::head_settle::Pose>) -> bool {
        !self.was_shown(at_us, pose) && !self.own_moves.iter().any(|own| own.brought(at_us))
    }

    /// Whether it sees the room for the first time since its slide was opened, and stands still.
    fn opens_its_eyes(&self, view: &View) -> bool {
        let moves = |posture: &pai_mind::now::Posture| {
            ["rising", "folding"].contains(&posture.stand.as_str())
        };
        let still = !view.now.posture.as_ref().is_some_and(moves);
        let newest = self.recent.back().map(|frame| frame.at_us);
        still
            && self
                .opened_slide_us
                .is_some_and(|opened| newest > Some(opened))
    }

    /// Why a thought begins now, in one word, or nothing: the one place that decides it (the page on #13196, 30 December, B and C). Something new to it here, or
    /// somebody who comes, leaves or turns to it, a hand once it is off, a talk that is over, what it is to do and when, work or an answer that has come or failed: always.
    /// All else only while a thought waits for it, each wait by its own name; and it looks up by itself when it has said so. What begins none is told with the next.
    fn what_it_waited_for(&self, of: &ThoughtOf, view: &View, now_us: u64) -> Option<&'static str> {
        // Shut or asleep it waits for nothing but what was promised for its hour.
        if self.waits_for.an_hour_is_due(now_us) {
            return Some("an hour");
        }
        let gathers = self.gathers(view);
        if self.event_waits && !(gathers && only_heard(&self.begun_by)) {
            return Some("event");
        }
        let off = (self.touch_waits).and_then(|at_us| hand_off(&view.world, at_us));
        // The hand that sent it to sleep was a switch: it is told of as it wakes.
        if off.is_some() && off != self.touch_told && !view.sent_to_sleep {
            return Some("touch");
        }
        if self.talk_waits {
            return Some("a talk");
        }
        // A yawn back three minutes later is none, and nobody cheers by themselves: for some hours of 1 January these were only told with the next, and the lamp sat there as if nothing had
        // happened (`made-moments`, #13392). A sip or a bite is told with the next, or begins one that waits for it by its name.
        let answered = (self.deed_waits).filter(|did| self.begins_by(did));
        if answered.is_some() && !gathers {
            return answered;
        }
        if self.opens_its_eyes(view) {
            return Some("first sight");
        }
        // With a picture from after its end: the newest may be from while the head was still on its way (Reviewer 5 there).
        let newest = self.recent.back().map(|frame| frame.at_us);
        if !gathers && self.look_waits.is_some_and(|ended| newest > Some(ended)) {
            return Some(A_LOOK);
        }
        // A look has seen somebody come or go, sit down, smile or look at it, also where no sense has them; or, with somebody there, a thing that wasn't here before. So does one
        // gone or moved, once the room's memory saw something there too: whoever moves the cup before its eyes sees it noticed (core-loop-m2 and the PM on #13392, 1 January). One by the
        // look's word alone, one that was changed, a place its head came by and a sip that somebody takes begin none by themselves: whichever of them it wants to know of it waits for by its
        // name. Of 57 thoughts that a find or a place had begun and that two readers found needless, 26 did again what one or two thoughts before had done, and of 21 that
        // fitted 1 (Quiet 2 on #13331, 31 December). Nor does somebody of whom the eyes know as well while others are there: whoever comes to the lamp had an event for it
        // already, and who passes, passes. In an hour at a desk 24 of the 53 that were left began by such a look, and the senses knew of 8 who came or went (#13392, 1 January).
        // Alone, whoever may have come waits for no second look: by an arm at the desk alone a visit stood untold for 44 s (core-loop-m2 on #13331, 31 December).
        let seen_alone = if gathers {
            self.perhaps_waits || self.pass_waits
        } else {
            self.first_waits
        };
        if self.find_waits || seen_alone {
            return Some("looked");
        }
        if self.looks_on {
            return Some(LOOKS_ON);
        }
        if self.glance_waits {
            return Some(A_GLANCE);
        }
        // Whoever set it up may have sat there since before it could say a word, and waits to know whether it hears them: its first hello (`first-minute-there`).
        if is_ready(&view.world) && !self.was_ready {
            return Some("ready");
        }
        if !self.turned_waits.is_empty() {
            return Some("turned");
        }
        // What it had looked up of its own accord it wonders about, also with nobody there.
        let answered = || {
            self.untold()
                .any(|past| matches!(past.what, What::Found(_)))
        };
        if self.broke != of.broke && (!gathers || answered()) {
            return Some("own");
        }
        if !view.world["signals"]["due"]["id"].is_null()
            && view.world["signals"]["due"]["id"] != of.due
        {
            return Some("a timer");
        }
        // One that came back is told with the next (the PM on #13392, 1 January).
        if !gathers && failed_us(&view.world) > of.failed_us {
            return Some("a part");
        }
        if of.pages != pages(view) {
            return Some("a page");
        }
        let (times, ended_us) = self.once_failed;
        let waited = now_us.saturating_sub(ended_us) >= failed_wait(times).as_micros() as u64;
        if self.once_missed && waited {
            return Some("asked for");
        }
        if view.closed || view.sent_to_sleep {
            return None;
        }
        if self.has_gathered_enough() {
            return Some("gathered");
        }
        // What it said it waits for is its own open question, with nobody there as well (the product owner on #13331, 31 December: "a living thing").
        if let Some(on) = self.come(view).first() {
            return Some(on.name());
        }
        self.waits_for.looks_up(now_us).then_some("looks up")
    }

    /// Whether what happens is gathered for the next thought and begins none by itself: nobody is at the lamp and none in view, so nobody waits for what it makes of it. Of 1,009 questions in an hour at a desk 603 were asked
    /// while nobody was there, 164 of them thoughts (the product owner on #13331, 31 December: "fewer calls with zero loss"). What somebody waits for still begins one: that they come or go, a hand, a timer, an hour, work that ended.
    fn gathers(&self, view: &View) -> bool {
        self.only_waited && view.nobody_here && !view.sees_somebody()
    }

    /// Whether as much waits as one thought is told whole: with one thing more some of it would be let go.
    fn has_gathered_enough(&self) -> bool {
        let (mut finds, mut size) = (0, 0);
        for past in self.untold() {
            finds += usize::from(matches!(past.what, What::Looked(_)));
            size += past.size();
        }
        // Of faces that pass or turn there is room for more: somebody at a desk looks up some 360 times an hour.
        let events = (self.events.iter()).filter(|(at_us, what)| !self.is_slight(*at_us, what));
        finds.max(events.count()) >= MOST_PER_MOMENT
            || self.events.len().max(self.lines.len()) >= MOST_KEPT
            || size >= SAID_ROOM
    }

    /// What is new since the last thought began, in one word, or nothing: then its model isn't asked. "The key thing here is to detect if there's a
    /// change in the world state, then we process this. Otherwise we don't have to do anything" (the product owner, 30 December). Of the
    /// 650 to 980 thoughts an hour 6 to 8 in 10 had begun only because the last one was over. No time that passes is in it, and no share of a
    /// picture. While somebody is in need, or a wake-up call is unanswered, it thinks on: there the silence is the news.
    fn what_is_new(&self, view: &View, now_us: u64) -> Option<&'static str> {
        if !self.only_new {
            return Some("clock");
        }
        let Some(of) = &self.thought_of else {
            return Some("first");
        };
        if view.in_need_us.is_some() {
            return Some("need");
        }
        if self.unanswered(view, now_us).is_some() {
            return Some("unanswered");
        }
        if self.only_waited {
            return self.what_it_waited_for(of, view, now_us);
        }
        if self.a_line_counts(view, now_us) {
            return Some("line");
        }
        if self.event_waits {
            return Some("event");
        }
        if self.find_waits || self.pass_waits || self.thing_waits {
            return Some("looked");
        }
        // Not all that is new to weigh: with nobody there that is each sentence of others, and they are waited for ([`Self::a_line_counts`]).
        if self.weigh_waits {
            return Some("to weigh");
        }
        if self.own != of.own {
            return Some("own");
        }
        // What it keeps until there is room goes out behind a thought that has ended since.
        let kept = self.for_room.as_ref().is_some_and(|kept| !kept.stepped)
            || self.skills_wait.iter().any(|kept| !kept.stepped);
        if kept {
            return Some("kept");
        }
        // Whether something they asked to be told of has happened got no answer, and is asked again once a thought has ended (core-loop-m2, 30 Dec): after
        // the wait of a thought that failed, or a service in trouble would have a thought behind each question.
        let (times, ended_us) = self.once_failed;
        let waited = now_us.saturating_sub(ended_us) >= failed_wait(times).as_micros() as u64;
        if self.once_missed && waited {
            return Some("asked for");
        }
        if let Some(fact) = of.world.differs(&ToldWorld::of(&view.world)).first() {
            return Some(fact);
        }
        if of.pages != pages(view) {
            return Some("a page");
        }
        // While pictures rest none would be shown, and each would be the first again.
        let seen = self.wants_picture(now_us) && !self.recent.is_empty();
        (seen && self.views.is_another()).then_some("picture")
    }

    /// Whether one of the lines that wait, or a better reading of one, is worth a thought by itself. One said to the lamp or to themselves is, and one of which
    /// nobody could tell whom it was for; one that nobody said is not. What others say to each other, on a phone or out of a radio is once they have
    /// stopped, all of it together: a polite listener doesn't think at each sentence. So is one of which nobody has told whom it was for, however long that
    /// takes. In an hour at noon 370 of 439 thoughts would have come by such lines, 133 an hour by one that nobody had said (30 Dec, #13196).
    fn a_line_counts(&self, view: &View, now_us: u64) -> bool {
        use pai_msgs::SaidTo;
        let to = |id: Option<&String>| id.and_then(|id| self.whom(id));
        // Nor does a television that talks on keep them talking: a line that wasn't theirs and came so long after their last says that they have stopped
        // (Mirror PM, 30 December).
        // One of which nobody has told yet is neither: among the lines of a television there is always one.
        let came = |theirs: bool| {
            let each = self.lines.iter().zip(&self.line_ids);
            each.filter(move |(_, id)| {
                to(Some(id)).is_some_and(|to| {
                    let nobodys = matches!(to, SaidTo::Radio | SaidTo::Nobody | SaidTo::Own);
                    nobodys != theirs
                })
            })
            .map(|((at_us, _), _)| *at_us)
            .max()
        };
        let talks_over = came(true)
            .zip(came(false))
            .is_some_and(|(theirs, other)| other.saturating_sub(theirs) >= OTHERS_REST_US);
        let rested =
            || talks_over || (self.quiet_us(view, now_us)).is_some_and(|us| us >= OTHERS_REST_US);
        let counts = |id: Option<&String>| {
            match to(id) {
                _ if id.is_some_and(|id| {
                    self.said_to_it(id) == Some(true) || self.asked_to_be_quiet(id)
                }) =>
                {
                    true
                }
                Some(SaidTo::Themselves | SaidTo::NotKnown) => true,
                Some(SaidTo::Nobody | SaidTo::Own) => false,
                Some(SaidTo::Person | SaidTo::Phone | SaidTo::Pet) | None => rested(),
                // By itself only once it is quiet.
                Some(SaidTo::Radio) => {
                    (self.quiet_us(view, now_us)).is_some_and(|us| us >= OTHERS_REST_US)
                }
            }
        };
        (0..self.lines.len()).any(|n| counts(self.line_ids.get(n)))
            || (self.again.iter()).any(|(_, line, _)| counts(Some(line)))
    }

    /// Whether the thought that begins now is asked what it wants to do. While somebody waits for it always, and to wake somebody who hasn't
    /// stirred; else once there is something new ([`crate::weigh`]), as that somebody calls it. Asked at each thought for as long as a face was
    /// turned its way, it moved 115 times an hour with people at the desk before it (29 Dec, #13122).
    fn is_asked(&self, view: &View, now_us: u64) -> bool {
        // A thought that was waited for is there to decide about it.
        self.only_waited
            || view.waits_for_it()
            || self.weigh.is_due()
            || self.unanswered(view, now_us).is_some()
    }

    /// Whose time it is. Nothing where somebody is with it who is neither turned to it nor talks: what its voice owes them, their
    /// hand and their need each have a line of their own, and whoever is owed something may have gone out.
    fn whose_time(&self, view: &View, now_us: u64) -> String {
        if view.faced || view.conversation_open || view.talk.is_some() {
            return view.with_it_told(self.first_us.unwrap_or(now_us), now_us);
        }
        self.own_time.map_or_else(String::new, |own| {
            own.told(!view.nobody_here, view.turn_seen(), now_us)
        })
    }

    /// Whether no step begins by the clock alone: somebody sent the lamp to sleep, and nothing in the room is
    /// new to a lamp whose eyes and ears are shut. Whatever happens still begins one, and is told until a step
    /// took it. So does a wake-up call that nobody has answered: there the silence is the news.
    fn rests(&self, view: &View, now_us: u64) -> bool {
        view.sent_to_sleep
            && self.events.is_empty()
            && self.lines.is_empty()
            && self.unanswered(view, now_us).is_none()
            && !self.waits_for.an_hour_is_due(now_us)
    }

    /// Lets go of what a moment took (`took`: its events, lines and frames), once it was
    /// answered or refused. Of an answer that was no record (`unread`) nothing was kept, so all that happened is told to the next thought, as the lines are: also what a line says itself and is
    /// told once, and what is from before the last whole thought and came behind it. A `faced_line` was told to nobody so (tests-9674 on #13392, 1 January).
    fn taken(&mut self, took: (usize, usize), unread: bool) {
        let (events, lines) = took;
        let untold_us = match unread {
            false => 0,
            true => self.conversation.until_us().map_or(0, |until| until + 1),
        };
        let told: Vec<_> = (self.events)
            .drain(..events.min(self.events.len()))
            .collect();
        for (at_us, what) in told {
            match self.once.iter().position(|once| *once == what) {
                Some(n) if !unread => drop(self.once.remove(n)),
                once => {
                    once.map(|n| self.once.remove(n));
                    self.happens(at_us.max(untold_us), at_us, What::World(what));
                }
            }
        }
        self.lines.drain(..lines.min(self.lines.len()));
        self.line_ids.drain(..lines.min(self.line_ids.len()));
        self.let_go = 0;
        if !self.pending && !self.stirred {
            self.cause_id = None;
        }
    }

    fn summarise(&mut self, changed: bool, out: &mut Vec<Out>) {
        if let Some(summarising) = self.summarising.as_mut()
            && let Some(said) = summarising.call.taken()
        {
            let older = summarising.older;
            self.summarising = None;
            match said.map(|text| text.trim().to_owned()) {
                Ok(text) if !text.is_empty() => self.ready = Some((text, older)),
                // Failed or empty: tried again only once the history has grown, never each poll.
                _ => self.summary_failed_at = Some(self.conversation.exchanges()),
            }
        }
        if self.ready.is_some() && self.running.is_none() && !changed {
            let (summary, older) = self.ready.take().expect("a summary is ready");
            let until_us = (older.checked_sub(1))
                .and_then(|last| self.conversation.history.get(last))
                .map(|entry| entry.until_us);
            self.conversation.swap(summary, older);
            if let Some(until_us) = until_us {
                self.paged(until_us);
            }
            out.push(Out::Summarised(older));
        }
        if self.summarising.is_none()
            && self.ready.is_none()
            && self
                .summary_failed_at
                .is_none_or(|at| self.conversation.exchanges() > at)
            && self.conversation.exchanges() > KEEP_EXCHANGES
            && self.chars() > LONG_CHARS
        {
            let older = self.conversation.exchanges() - KEEP_EXCHANGES;
            let ask = self.conversation.summary_ask(&self.history()[..older]);
            self.summary_failed_at = None;
            self.summarising = Some(Summarising {
                older,
                call: Call::start(&self.model, ask, SUMMARY_WITHIN),
            });
        }
    }
}

/// A failure's reason with only its status, `type` and `code`: the service's `param`, `message`
/// and `detail` are left out.
pub fn without_words(why: &str) -> String {
    let cut = ["param=", "message=", "detail="]
        .iter()
        .filter_map(|field| why.find(field))
        .min()
        .unwrap_or(why.len());
    why[..cut].trim_end_matches([' ', ':']).to_owned()
}

/// Whether nothing may keep what `action` says: a `note` of a step told a line of self-harm, or
/// that may have been, since it may say those words again (contract 0.121). It goes to no page and
/// no kept moment. All else such a step does goes on: a person in need is answered.
pub fn kept_nowhere(step: &ThoughtStep, action: &record::Action) -> bool {
    action.kind == ActionKind::Note && step.withheld == Some(Withheld::Care)
}

/// Why `step` asked for what it asks for, in its own words: what it thought, and why it chose that. None of a step
/// that asks for nothing, says neither, or was told of words the record may not have.
fn why_it_chose(step: &ThoughtStep) -> Option<String> {
    if step.withheld.is_some() || act_requests(step, step.at_us).is_empty() {
        return None;
    }
    let said = [&step.answers.thought, &step.answers.selection].map(|said| said.trim());
    let mut why = said
        .into_iter()
        .filter(|said| !said.is_empty())
        .collect::<Vec<_>>()
        .join("; ");
    why.truncate(why.floor_char_boundary(ThoughtStep::TEXT_MOST));
    (!why.is_empty()).then_some(why)
}

/// Whether an action is a move or a light: what somebody sees at once.
fn is_shown(action: &record::Action) -> bool {
    let seen = [ActionKind::Act, ActionKind::Body, ActionKind::Light];
    seen.contains(&action.kind) && skill_of(action).is_none()
}

/// The acts a published step asks of `pai-act` (`act/request`): what it feels, when its mood answer
/// names it (`<step>-feel`), then one per action, in the record's order, each `<step>-<n>` (`n` its
/// place), all with the step as their cause. A rest asks nothing more, an `intention` stays in the
/// stream, and what it asks to know is no act ([`crate::lookup`]): the stream holds, rests and
/// follows nothing itself, which is `pai-act`'s (the design's row 19). Nor is a talk that waits for
/// somebody to turn to the lamp asked yet ([`Stream::kept_until_turned`]).
pub fn act_requests(step: &ThoughtStep, at_us: u64) -> Vec<pai_msgs::ActRequest> {
    let feels = crate::feeling::felt(&step.answers.mood).map(|felt| {
        let (what, strength) = match felt {
            Some((kind, strength)) => (json!(kind), Some(strength)),
            None => (json!(pai_msgs::FeelAsk::CALM), None),
        };
        let action = record::Action {
            kind: ActionKind::Feel,
            what: what.as_str().unwrap_or_default().to_owned(),
            answers: None,
            args: strength
                .map(|strength| (record::Action::STRENGTH.to_owned(), json!(strength)))
                .into_iter()
                .collect(),
        };
        ask(step, format!("{}-feel", step.id), action, None, at_us)
    });
    let acts = step
        .actions
        .iter()
        .enumerate()
        .filter(|(_, action)| {
            !matches!(action.kind, ActionKind::Intention | ActionKind::Search)
                && !kept_nowhere(step, action)
                && skill_of(action).is_none()
                && !action.waits_for_a_turn()
        })
        .map(|(n, action)| request(step, n, action, at_us));
    feels.into_iter().chain(acts).collect()
}

/// Whether an act of its own moves the head: a look, or one of the library's.
fn takes_the_head(kind: ActionKind) -> bool {
    matches!(kind, ActionKind::Body | ActionKind::Act)
}

/// One ask of `step`'s to `pai-act`.
fn ask(
    step: &ThoughtStep,
    id: String,
    action: record::Action,
    asked_by: Option<String>,
    at_us: u64,
) -> pai_msgs::ActRequest {
    pai_msgs::ActRequest {
        id,
        at_us,
        cause: Some(step.id.clone()),
        from: pai_msgs::ActFrom::Thought,
        action,
        when: None,
        asked_by,
        withheld: step.withheld,
        forgot_us: step.forgot_us,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// Talk names the `visits` it may be a hello for. Left out where it already carries all an action may.
fn may_tell(action: &mut record::Action, visits: &[String]) {
    if action.kind != ActionKind::Talk || visits.is_empty() {
        return;
    }
    let arg = pai_msgs::ActRequest::MAY_TELL;
    action.args.insert(arg.to_owned(), json!(visits));
    if action.check().is_err() {
        action.args.remove(arg);
    }
}

/// What `step`'s action `action`, its `n`th, asks of `pai-act`.
fn request(
    step: &ThoughtStep,
    n: usize,
    action: &record::Action,
    at_us: u64,
) -> pai_msgs::ActRequest {
    let mut action = action.clone();
    // The line in which a person asked for it: a talk's is the line it answers, which
    // stays in the act too, as `pai-act` waits for that line's verdict.
    let asked_by = action.answers.clone();
    // It has come: nothing more to wait for.
    if action.waits_for_a_turn() {
        action.args.remove(record::Action::WHEN);
    }
    if action.kind != ActionKind::Talk {
        action.answers = None;
    } else {
        // What the lamp says from here on, this step didn't know. Left out where the talk
        // already carries all an action may.
        let chosen = pai_msgs::MindTalk::CHOSEN_US;
        action.args.insert(chosen.to_owned(), json!(step.at_us));
        if action.check().is_err() {
            action.args.remove(chosen);
        }
    }
    // A light with its time is the `light` tool's call, by its name (contract 0.195).
    if action.kind == ActionKind::Light && action.args.contains_key(record::SECONDS) {
        let call = record::light_call(&action.what, &action.args);
        action.kind = ActionKind::Call;
        action.what = "light".to_owned();
        action.args = serde_json::from_value(call).unwrap_or_default();
    }
    ask(step, format!("{}-{n}", step.id), action, asked_by, at_us)
}

/// The skill a step's task names: one the lamp starts at once, by itself or for a person.
fn skill_of(action: &record::Action) -> Option<&str> {
    let skill = action.args.get(pai_msgs::ActRequest::SKILL);
    skill.filter(|_| action.kind == ActionKind::Task)?.as_str()
}

/// The skills a published step starts, asked of `pai-tasks` (`tasks/request`, contract 0.217), each
/// under the id its act would have. One a person asked for names their line; when that ended is in
/// the line's verdict, which `pai-tasks` waits for. Any other names none: it is the lamp's own.
pub(crate) fn skill_requests(
    step: &ThoughtStep,
    at_us: u64,
    seen: &crate::handover::Seen,
    view: &View,
) -> Vec<pai_msgs::TasksRequest> {
    let named = step.actions.iter().enumerate();
    let asked = named.filter_map(|(n, action)| Some((n, action, skill_of(action)?)));
    asked
        .map(|(n, action, skill)| {
            // The step sees the private day. Its task is the one it already
            // asked for. No new free text from that conversation goes with it.
            let reason = action.answers.as_ref().map(|_| "A person asked");
            let fallback = || {
                if action.answers.is_none() {
                    crate::handover::silent()
                } else {
                    Default::default()
                }
            };
            let mut handover = if step.withheld.is_some() {
                fallback()
            } else {
                seen.handover(
                    view,
                    at_us.saturating_sub(step.at_us),
                    reason,
                    &json!(action.args),
                )
                .unwrap_or_else(fallback)
            };
            if action.answers.is_none() {
                seen.address(view, &mut handover);
            }
            pai_msgs::TasksRequest {
                handover,
                id: format!("{}-{n}", step.id),
                at_us,
                from: pai_msgs::ActFrom::Thought,
                skill: Some(skill.to_owned()),
                on: None,
                words: action.what.clone(),
                cause: action.answers.clone(),
                line_us: None,
                person: None,
                tell: false,
            }
        })
        .collect()
}

/// Whether a step's failure is the service refusing the request itself (`status 4xx`), not a
/// failure on the way: a timeout (408) or too many requests (429) is the way, not the request.
pub fn refused(why: &str) -> bool {
    let code: String = why
        .strip_prefix("status ")
        .unwrap_or("")
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    code.len() == 3 && code.starts_with('4') && code != "408" && code != "429"
}

/// The light there is, as a moment tells it.
fn light_told(view: &View) -> Option<pai_msgs::Light> {
    pai_mind::light_of(&view.world).map(|shows| shows.light)
}

impl Running {
    /// Whether another light shows by now than it was told of. A step is a wish for that one: "a bit dimmer, please" at level 3, the talk makes it
    /// 2, and a thought that was told 3 wished it dimmer too, so it was 1. So it went behind 11 of the 34 steps that somebody had asked for in the
    /// evening of 29 December (core-loop-m2 on #13165). Not known, it isn't another.
    fn is_another_light(&self, view: &View) -> bool {
        (self.light.as_ref())
            .is_some_and(|told| light_told(view).is_some_and(|shows| shows != *told))
    }
}

/// The line each action of a step would answer, in its `answers`: a talk's, a task's, and an act's
/// that a person asked for (`(asked)`). The model may name a talk's in its args
/// (`{"answers": "line-9"}`), and it must be a line this moment told. With none named, it is the
/// line the step is about ([`about`]). In a moment that told no new line it is the one it was told
/// `better` words of ([`Fresh::again`]), if it was. None in one that told neither. What becomes of
/// them is [`its_own`]'s.
fn answered(
    mut record: record::Record,
    (told, whole): (&[String], usize),
    better: Option<&String>,
    cause: Cause,
    cause_id: &Option<String>,
) -> Result<record::Record, Refused> {
    let started_by_a_line = about((told, whole), cause, cause_id, &record.answers.listening)
        .or_else(|| better.cloned());
    for (n, action) in record.actions.iter_mut().enumerate() {
        // Work beside a line is that line's, whether or not it says so, and so is a look-up.
        if matches!(action.kind, record::Kind::Task | record::Kind::Search) {
            action.answers = started_by_a_line.clone();
            continue;
        }
        if action.kind != record::Kind::Talk {
            // Asked for by a person, in the line the step is about; with no line told, nobody
            // asked, and it is the lamp's own.
            if record.asked.contains(&n) {
                action.answers = started_by_a_line.clone();
            }
            continue;
        }
        match action.args.remove("answers") {
            Some(Value::String(line)) if told.contains(&line) || better == Some(&line) => {
                action.answers = Some(line);
            }
            Some(_) => return Err(Refused("a talk answering a line the moment didn't tell")),
            None => action.answers = started_by_a_line.clone(),
        }
    }
    Ok(record)
}

/// The line a step is about: of the lines its `listening` says were for the lamp, the newest; with
/// none named, the one that started the step, or else the newest its moment told. None when it told
/// none.
fn about(
    (told, whole): (&[String], usize),
    cause: Cause,
    cause_id: &Option<String>,
    listening: &str,
) -> Option<String> {
    let named = match listened(&format!("listening: {listening}\n")) {
        Some(Listened::ForMe(named)) => ForMe::of(told, whole, &named).newest(),
        _ => None,
    };
    named.or_else(|| match (cause, cause_id) {
        (Cause::Change, Some(id)) if told.contains(id) => Some(id.clone()),
        _ => told.last().cloned(),
    })
}

/// The step's own actions, and the lines of the model's text that asked the ones left out as the
/// talker's ([`record::Record::lines`]): words said to the lamp are the talker's alone (the product
/// owner, 24 Dec, #12831 c8029674363), which hears the same line, answers it and does what they
/// asked. Asked here too, a person had two answers, and the stream asked its own again at each new
/// line. A line is said to the lamp when the step says so (`for me`), or `pai-call` does
/// (`called`). Whatever a step does beside any other line is its own idea, and answers nobody. But it
/// may be judged the lamp's after the step: what it would say goes on with that line
/// ([`pai_msgs::MindTalk::HEARD`]), or it came behind the talk's answer as an idea of its own (8 of 19
/// remarks beside an answer on the main test lamp, 26 Dec, #12992).
fn its_own(
    mut record: record::Record,
    said: Option<&Listened>,
    called: impl Fn(&str) -> bool,
    looked_for: impl Fn(&str) -> bool,
    before: Option<&str>,
    beside: bool,
) -> (record::Record, Vec<usize>, Vec<What>) {
    let for_me = matches!(said, Some(Listened::ForMe(_)));
    let (mut theirs, mut talks) = (Vec::new(), Vec::new());
    let mut lines = std::mem::take(&mut record.lines).into_iter();
    record.actions.retain_mut(|action| {
        let written = lines.next();
        // A timer rings for a person, so it is never the lamp's own idea: the talk sets it, as they ask for it. A minute
        // after "remind me in one minute to stretch" one set here rang once more (27 Dec, #13006).
        if action.kind == record::Kind::Timer {
            theirs.extend(written);
            return false;
        }
        // What the talk looks up for a line isn't looked up here too. Beside something they told it, it wonders by
        // itself: a comet is coming, so what is it made of?
        if action.kind == record::Kind::Search {
            let of = action
                .answers
                .take()
                .or_else(|| before.filter(|_| for_me).map(str::to_owned));
            let of = of.filter(|line| for_me || called(line));
            let talks = of.as_deref().is_some_and(&looked_for);
            theirs.extend(written.filter(|_| talks));
            action.answers = of;
            return !talks;
        }
        let Some(line) = action.answers.take() else {
            // Work said to the lamp, and in no line this step was told: it is of one before, and the talk has done
            // that. Handed over again, a person had their job done twice.
            let of_before = for_me && action.kind == record::Kind::Task;
            theirs.extend(written.filter(|_| of_before));
            return !of_before;
        };
        if !for_me && !called(&line) {
            // It may yet be judged the lamp's: whoever says this will know.
            if action.kind == record::Kind::Talk {
                let heard = pai_msgs::MindTalk::HEARD.to_owned();
                action.args.insert(heard, Value::from(line));
            }
            return true;
        }
        // Somebody came in, or something banged, while its voice answered them: that began this one, and it says itself that the line isn't what it is about. So the
        // word is of what came. Left to the talk, nobody ever said it, as no thought behind it is begun by the same (Radio on #13196, 30 December).
        if beside && !for_me && action.kind == record::Kind::Talk {
            return true;
        }
        theirs.extend(written);
        talks.extend((action.kind == record::Kind::Talk).then(|| What::Left {
            what: action.what.clone(),
            line,
        }));
        false
    });
    // Its places are the old ones, and what they marked has been settled here.
    record.asked.clear();
    (record, theirs, talks)
}

/// `line` in each thing `record` would say that names none yet ([`pai_msgs::MindTalk::HEARD`]).
fn name_the_line(record: &mut record::Record, line: &str) {
    for action in &mut record.actions {
        if action.kind == record::Kind::Talk {
            let heard = action.args.entry(pai_msgs::MindTalk::HEARD.to_owned());
            heard.or_insert_with(|| Value::from(line));
        }
    }
}

/// What a line's field says of whoever said it, turned to the lamp as they did.
pub const TURNED_TO_YOU: &str = "said_turned_to_you";
/// The name of the words that a line's first reader had, where the better one found none.
pub const ONE_READER_ALONE: &str = "one_reader_wrote_and_a_better_one_found_no_word";
/// The reasons ([`Stream::what_it_waited_for`]) a thought begins for that are something other than what was said to it. It is told their line as well, as no thought is begun by that.
const BESIDE_THEIR_WORDS: [&str; 6] = ["event", "touch", "looked", A_GLANCE, LOOKS_ON, "turned"];
/// What a called line's field says of the talk, which has the same line and is answering it.
const VOICE_ANSWERS: &str = "your_voice_is_answering_this";

/// What the voice does, in the newest step, with a line it answers.
const ANSWERS_NOW: &str = "is answering them now";

/// How the model says, at the start of its `listening` answer, that what it heard was said to the
/// lamp (`deploy/robots/lamp/thought/record.md`).
pub const FOR_ME: &str = "for me:";

/// What a `listening` answer says of what was heard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listened {
    /// Said to the lamp: the lines it names by their numbers in the moment (`for me (1, 3): ...`),
    /// or none named.
    ForMe(Vec<usize>),
    /// Anything else.
    NotForMe,
}

/// How a `listening` answer reads. The one reading of it: the early yes and the record's own both
/// go by it.
fn read_listening(heard: &str) -> Listened {
    // Less a quote mark the model puts before it: 21 of 30 questions said to the lamp read as not
    // for it that way (tests-9674 on #12464, c8002692424).
    let heard =
        heard.trim_start_matches(|c: char| c.is_whitespace() || "\"'`\u{201c}\u{2018}".contains(c));
    let label = FOR_ME.trim_end_matches(':');
    let Some((head, rest)) = heard.split_at_checked(label.len()) else {
        return Listened::NotForMe;
    };
    let Some((which, _)) = rest.split_once(':') else {
        return Listened::NotForMe;
    };
    // Between "for me" and its colon stand only the numbers.
    let numbers = which
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | ',' | '(' | ')'));
    if !head.eq_ignore_ascii_case(label) || !numbers {
        return Listened::NotForMe;
    }
    Listened::ForMe(
        which
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect(),
    )
}

/// What the lamp feels at `now_us` by `world/state`, for a step that began at `step_us`: nothing it goes out
/// with began after it, and not one from before it forgot. None while the world tells no mood, then nobody knows.
fn felt_now(
    world: &Value,
    now_us: u64,
    step_us: u64,
    forgot_us: u64,
) -> Option<Option<pai_msgs::StepFelt>> {
    let mood = pai_msgs::Mood::deserialize(&world["self"]["mood"]).ok()?;
    let felt = mood.felt_at(now_us).and_then(|felt| {
        let since_us = felt.since_us.filter(|since| *since > forgot_us)?;
        Some(pai_msgs::StepFelt {
            kind: felt.kind,
            since_us: since_us.clamp(1, step_us.max(1)),
        })
    });
    Some(felt)
}

/// What an answer, as far as it has come, says in its `listening` line: none until that line is
/// whole (ended by a newline). The line is read as the record's parser reads it.
pub fn listened(text: &str) -> Option<Listened> {
    text.split_inclusive('\n')
        .filter(|line| line.ends_with('\n'))
        .filter_map(record::labelled)
        .find(|(label, _)| label == "listening")
        .map(|(_, heard)| read_listening(heard))
}

/// The lines a "for me" is of, in the order they were told: the ones it names, or the only one
/// there was. None when it names none of several: nobody but the model can say which.
struct ForMe<'a>(Vec<&'a String>);

impl<'a> ForMe<'a> {
    fn of(told: &'a [String], whole: usize, named: &[usize]) -> Self {
        Self(match told {
            [only] => vec![only],
            _ => {
                let shown = &told[told.len().saturating_sub(whole)..];
                shown
                    .iter()
                    .enumerate()
                    .filter(|(n, _)| named.contains(&(n + 1)))
                    .map(|(_, line)| line)
                    .collect()
            }
        })
    }

    fn newest(&self) -> Option<String> {
        self.0.last().map(|line| (*line).clone())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod stream_state {
    use super::*;
    use pai_mind::model::Scripted;
    use serde_json::json;

    /// "for me (2): ..." is the second of the lines that were numbered: of all twenty gathered alone, or of the newest twelve.
    #[test]
    fn a_number_means_the_line_it_stood_at() {
        let told: Vec<String> = (1..=20).map(|n| format!("l-{n}")).collect();
        let is = |whole: usize| about((&told, whole), Cause::Clock, &None, "for me (2): a bus");
        assert_eq!(is(KEPT_UNTOLD).as_deref(), Some("l-2"));
        assert_eq!(is(MOST_PER_MOMENT).as_deref(), Some("l-10"));
    }

    /// One face, lost and found while they waited, is one who has turned to it: whoever sits beside them and turns to it next is news.
    #[test]
    fn who_glanced_twice_is_one_and_the_next_is_news() {
        let sees = |visits: &[(&str, bool)]| {
            let one = |(id, facing): &(&str, bool)| json!({"visit": {"id": id}, "facing": facing});
            json!({"people": visits.iter().map(one).collect::<Vec<_>>()})
        };
        let now = sees(&[("v-2", true)]);
        let mut told = Vec::new();
        let turned = and_now(vec![("v-1".to_owned(), None)], &now);
        are_told(&mut told, turned, &now);
        assert_eq!(told, [("v-2".to_owned(), None)]);
        assert!(!turns_anew(&now, &told));
        assert!(turns_anew(&sees(&[("v-2", false), ("v-3", true)]), &told));

        let knows = json!({"people": [{"visit": {"id": "v-2"}, "facing": true, "person": "p-1"}]});
        let known = vec![("v-2".to_owned(), Some("p-1".to_owned()))];
        assert_eq!(and_now(told, &knows), known);
        assert_eq!(and_now(known.clone(), &now), known);
    }

    /// By a step of 9:00:30: its own minute, the same morning, the day before on either side of midnight, and further back.
    #[test]
    fn what_was_before_a_step_says_when() {
        let began = Began {
            at_us: 1_000_000 * 1_000_000,
            day_s: 9 * 3_600 + 30,
            alone_us: u64::MAX,
        };
        let line = |at_s: u64, came_s: u64| {
            Line::of((at_s * 1_000_000, came_s * 1_000_000), "a cup".into())
        };
        let ago = |before_s: u64| {
            let at_s = 1_000_000 - before_s;
            began.minute_of(&line(at_s, at_s))
        };
        for (before_s, says) in [
            (30, None),
            (31, Some("08:59")),
            (9 * 3_600 + 30, Some("00:00")),
            (9 * 3_600 + 31, Some("the day before, 23:59")),
            (23 * 3_600 + 30, Some("the day before, 10:00")),
            (33 * 3_600 + 30, Some("the day before, 00:00")),
            (33 * 3_600 + 31, Some("2 days before, 23:59")),
            (71 * 3_600 + 30, Some("3 days before, 10:00")),
        ] {
            assert_eq!(ago(before_s).as_deref(), says, "{before_s} s");
        }
        let began = Began {
            alone_us: 990_000 * 1_000_000,
            ..began
        };
        let says = |at_s, came_s| began.minute_of(&line(at_s, came_s)).is_some();
        assert!(says(900_000, 900_004) && says(989_996, 990_000));
        assert!(!says(989_996, 990_001), "taken in with somebody there");
    }

    #[test]
    fn a_pending_remark_follows_its_source_even_without_the_same_words() {
        let change = pai_msgs::thought_forget::ForgetChange {
            before: "a".into(),
            after: "b".into(),
            about: vec![vec!["party".into()]],
        };
        for (source, keep) in [("a", false), ("b", true), ("unknown", false)] {
            let mut stream = Stream::new(Scripted::new(vec![]), "opening".into());
            let mut draft: pai_msgs::ActRequest = serde_json::from_value(json!({
                "id":"s-1","at_us":2,"from":"thought",
                "action":{"kind":"talk","what":"say yes"}
            }))
            .unwrap();
            draft
                .action
                .args
                .insert(pai_msgs::MindTalk::HEARD.to_owned(), json!(source));
            stream.to_say = Some(draft);
            stream.notes.push_back((5, "the party".into()));
            stream.notes.push_back((6, "a garden".into()));
            let mut fresh = Fresh::default();
            for (id, text) in [("a", "party"), ("b", "train")] {
                fresh.heard.push(Heard {
                    line: id.into(),
                    text: text.into(),
                    read: text.into(),
                    at_us: 1,
                    to_lamp: None,
                });
            }
            stream.forget_about("fresh".into(), &change, &mut fresh, 10, &[]);
            assert_eq!(stream.keeps_to_say(), keep);
            assert_eq!(
                stream.notes.iter().collect::<Vec<_>>(),
                vec![&(6, "a garden".into())]
            );
        }
    }

    /// The line of an exchange the words can't tell is about the thing stays in the history, as it stays
    /// in memory until they say, and the lamp's reply goes, as memory's does
    /// (Nova, 30 Dec: "my pottery class", answered "... and yoga on Thursday", and "I'm off to yoga
    /// tonight.", answered "Enjoy the class!", for [yoga, class]); the one that names it goes.
    #[test]
    fn an_exchange_the_words_cant_tell_stays_in_the_history() {
        let change = pai_msgs::thought_forget::ForgetChange {
            before: "a".into(),
            after: "b".into(),
            about: vec![vec!["yoga".into(), "class".into()]],
        };
        let mut stream = Stream::new(Scripted::new(vec![]), "opening".into());
        let mut fresh = Fresh::default();
        for (id, text, reply) in [
            (
                "yoga",
                "My yoga class is on Thursday mornings.",
                "Thursday mornings!",
            ),
            (
                "pottery",
                "My pottery class is on Monday evenings.",
                "So you've got pottery on Monday and yoga on Thursday.",
            ),
            ("tonight", "I'm off to yoga tonight.", "Enjoy the class!"),
        ] {
            fresh.heard.push(Heard {
                line: id.into(),
                text: text.into(),
                read: text.into(),
                at_us: 1,
                to_lamp: None,
            });
            fresh.said.push(Said {
                answers: Some(id.into()),
                at_us: 2,
                text: reply.into(),
                cut: false,
                heard: None,
                ask: None,
                own: true,
                due: false,
            });
        }
        stream.forget_about("fresh".into(), &change, &mut fresh, 10, &[]);
        let left: Vec<&str> = (stream.past.iter())
            .filter_map(|row| match &row.what {
                What::Heard(line) => Some(line.line.as_str()),
                What::Said(said) => said.answers.as_deref(),
                _ => None,
            })
            .collect();
        assert_eq!(left, ["pottery", "tonight"]);
    }

    fn view(extra: Value) -> View {
        let mut work = json!({"id":1, "status":"started", "skill":"shopping", "line_us":1_000_000,
            "cause":"l-1", "ask":"a-1", "goal":"private list"});
        work.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let works: pai_msgs::TasksProgress = serde_json::from_value(json!({
            "store_id":"0a1b2c3d".repeat(4), "since_us":200, "tasks":[work]
        }))
        .unwrap();
        works.check().unwrap();
        View {
            works: Some(works),
            ..View::default()
        }
    }

    #[test]
    fn the_request_dates_neither_the_start_of_work_nor_the_lamps_uptime() {
        let stream = Stream::new(Scripted::new(vec![]), "opening".into());
        for (line, when) in [(1_000_000, "4 s ago"), (0, "before this boot")] {
            let v = view(json!({"line_us":line}));
            let work = stream.under_way(&v, 5_000_000);
            let picker = stream.asked_work(&v, 5_000_000);
            assert!(
                work.contains(&format!("a person asked for it {when}")),
                "{work}"
            );
            assert_eq!(picker, format!("shopping, requested {when}\n"));
            let v = view(json!({"line_us":line,"skill":null}));
            let agent = Owed::of_the_agent(v.works.as_ref(), &v.world)
                .next()
                .unwrap()
                .told(5_000_000);
            assert!(agent.contains(&format!("requested {when}")), "{agent}");
        }
    }

    #[test]
    fn the_first_report_of_a_skill_can_be_a_failure() {
        for (status, untold, fact) in [
            ("failed", Some(0), "never began"),
            ("failed", Some(3), "failed"),
            ("failed", None, "failed"),
            ("stopped", None, "stopped"),
            ("unsure", None, "start unconfirmed"),
            ("started", None, "began"),
        ] {
            let mut stream = Stream::new(Scripted::new(vec![]), "opening".into());
            stream.starting.push(Starting {
                ask: "a-1".into(),
                skill: "shopping".into(),
                at_us: 1_000_000,
            });
            let v = view(json!({"status":status,"untold":untold}));
            let first = stream.begun(&v, 5_000_000);
            assert_eq!(first.len(), 1);
            assert_eq!(first[0].went, format!("{fact}, shopping, your ask"));
            assert!(stream.begun(&v, 6_000_000).is_empty());
        }
    }

    #[test]
    fn a_skill_waiting_for_a_person_is_distinct_from_work_and_from_a_queue() {
        let stream = Stream::new(Scripted::new(vec![]), "opening".into());
        let both = |v: View| {
            [
                stream.under_way(&v, 5_000_000),
                stream.asked_work(&v, 5_000_000),
            ]
        };
        let running = both(view(json!({})));
        for untold in [None, Some(3)] {
            let waiting = both(view(
                json!({"waits_for":"person","asks":3,"untold":untold,"note":"Which list?"}),
            ));
            for (fact, going) in waiting.iter().zip(&running) {
                assert!(
                    fact.contains("shopping: waiting for the person's answer"),
                    "{fact}"
                );
                assert!(
                    !fact.contains("under way") && !fact.contains("list"),
                    "{fact}"
                );
                assert!(
                    going.contains("shopping") && !going.contains("waiting"),
                    "{going}"
                );
            }
        }
        assert!(
            both(view(json!({"waits_for":"turn"})))
                .iter()
                .all(String::is_empty)
        );
        for fact in both(view(
            json!({"waits_for":"person","asks":3,"stop_requested":true}),
        )) {
            assert!(
                fact.contains("stop was requested") && !fact.contains("waiting"),
                "{fact}"
            );
        }
    }

    /// Three answers of the eyes are three different things to a step: something new in a place, a look that got no
    /// picture, and a camera that has none.
    #[test]
    fn something_new_a_failed_look_and_no_picture_are_told_apart() {
        const NEW: &str = "this is different there now: \"a box\"";
        const FAILED: &str = "You tried to look again 1 s ago, and got no picture.\n";
        const NONE: &str = "No picture from your camera comes with this moment.\n";
        const S: u64 = 1_000_000;
        let model = Scripted::new(vec![]);
        let told = |stream: &Stream, now_us| {
            let shown = stream.to_show(Cause::Clock, &View::default());
            let moment = stream.moment(Cause::Clock, &View::default(), now_us, shown);
            [NEW, FAILED, NONE].map(|what| moment.contains(what))
        };
        let mut stream = Stream::new(model, "opening".into());
        assert_eq!(told(&stream, S), [false, false, true]);
        stream.recent.push_back(Frame {
            at_us: S,
            jpeg: b"foo".to_vec(),
            changed_pct: None,
            large: None,
            pose: None,
        });
        stream.happens(S, S, What::Looked(NEW.to_owned()));
        assert_eq!(told(&stream, S), [true, false, false]);
        stream.look_failed(2 * S);
        assert_eq!(told(&stream, 3 * S), [true, true, false]);
        stream.no_picture();
        assert_eq!(told(&stream, 3 * S), [true, false, true]);
        assert!(!stream.news(None, 3 * S), "its own look is no news");
    }

    /// The step's older picture is of the same place as its newest, or there is none: after a turn of the head all that
    /// stood there would be new.
    #[test]
    fn a_step_compares_pictures_of_one_place_alone() {
        const S: u64 = 1_000_000;
        let pose = |base_yaw| {
            Some(pai_msgs::head_settle::Pose {
                base_yaw,
                shoulder: 0.0,
                elbow: 0.0,
                head_roll: 0.0,
                head_pitch: 0.2,
            })
        };
        let mut stream = Stream::new(Scripted::new(vec![]), "opening".into());
        stream.described = Some(Described {
            at_us: S,
            what: "a desk".into(),
            url: "data:,desk".into(),
            pose: pose(0.0),
            who: Who::default(),
            somebody: false,
        });
        for (base_yaw, beside) in [(0.0, true), (1.5, false)] {
            stream.recent.clear();
            stream.recent.push_back(Frame {
                at_us: 60 * S,
                jpeg: b"foo".to_vec(),
                changed_pct: None,
                large: None,
                pose: pose(base_yaw),
            });
            assert_eq!(stream.beside_the_newest(1).is_some(), beside);
        }
    }

    /// With nobody here a picture that changed is no movement: its own head turned, or it breathes. Nor does what happens there bring
    /// them all. Somebody it sees does, by their face or their body alone, and so does somebody who is here and not seen.
    #[test]
    fn with_nobody_here_a_changed_picture_is_no_movement() {
        let nobody = View {
            nobody_here: true,
            ..View::default()
        };
        // Hands on the desk without a face, or somebody who has just gone out.
        let unseen = View::default();
        let face = View {
            people: 1,
            nobody_here: true,
            ..View::default()
        };
        let body = View {
            nobody_here: true,
            world: json!({"signals": {"body": {"score": 0.8}}}),
            ..View::default()
        };
        for (turns, cause, view, shown) in [
            (0.0, Cause::Clock, &nobody, 1),
            (0.01, Cause::Clock, &nobody, 1),
            (0.5, Cause::Clock, &nobody, 1),
            (0.5, Cause::Change, &nobody, 1),
            (0.5, Cause::Change, &face, 4),
            (0.0, Cause::Clock, &unseen, 4),
            (0.5, Cause::Change, &unseen, 4),
            (0.5, Cause::Clock, &face, 4),
            (0.5, Cause::Clock, &body, 4),
        ] {
            let mut stream = Stream::new(Scripted::new(vec![]), "opening".into());
            stream.recent.extend((0..4_u8).map(|n| Frame {
                at_us: 1_000_000 + u64::from(n) * 333_000,
                jpeg: vec![1],
                changed_pct: Some(40),
                large: None,
                pose: Some(pai_msgs::head_settle::Pose {
                    base_yaw: f64::from(n) * turns,
                    shoulder: 0.0,
                    elbow: 0.0,
                    head_roll: 0.0,
                    head_pitch: 0.0,
                }),
            }));
            assert_eq!(stream.to_show(cause, view), shown, "{turns} {cause:?}");
        }
    }
}
