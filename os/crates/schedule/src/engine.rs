//! Durable scheduling policy. Every mutation is prepared on a copy, committed,
//! then made visible. No publication or speech is a storage acknowledgement.
use crate::{
    protocol::{Asker, Guard, MAX_PAGE_SIZE, MAX_REPLY_BYTES, Request},
    store::{MAX_STATE_BYTES, Store},
    time::{self, ClockSample, Deadline, When},
};
use pai_local_time::LocalTime;
use pai_msgs::{
    ClockStamp, ScheduleDue, ScheduleNext, ScheduleNotice, ScheduleTold, ScheduleWords,
    ScheduledItem, ScheduledKind,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fmt, io};

use time::skips::{self, Omission};
mod deeds;
mod installed;
mod stored;

/// The highest `schema` this build reads. It writes 1 or 2 alone ([`written_schema`]): a lamp goes back to
/// the build before by itself when an update fails, and one that meets a higher number than it knows sets the
/// whole store aside, so no alarm of that lamp sounds any more. The build in people's homes reads 2, and
/// keeps an item it can't read as it is while the others sound (`stored::read`, #1680). So what is new says
/// so in its own item: an older build must fail to read that item, never misread it. A new enum value or
/// another shape does; an optional field that would change what is done or when has to stand inside such a
/// one ([`Content`] refuses a field it doesn't know). Other optional metadata may be added freely.
/// So may no bound grow under its old name: that build reads such an item, finds it wrong and refuses the
/// whole store ([`stored::WIDER_EVERY`]).
/// 2: a reminder every so many minutes or hours (`Repeat::Every`).
/// 3, 4 and 5: builds of 24 to 26 December wrote them for a skill, a page's own time and a list of days.
const SCHEMA: u32 = 5;

/// 2 while the store holds an `every`, which the builds that read 1 would refuse whole; else 1.
fn written_schema(state: &State) -> u32 {
    let every = |deadline: &crate::time::Deadline| {
        matches!(deadline.repeat, Some(crate::time::Repeat::Every { .. }))
    };
    if state
        .items
        .iter()
        .any(|item| every(&item.deadline) || item.snooze.as_ref().is_some_and(every))
    {
        2
    } else {
        1
    }
}

pub const MAX_ITEMS: usize = 128;
// Even an escaped label, its repeat, the list cursor and visibility notes
// must fit beside these dates in a single 4080-byte tool result.
const MAX_SKIPPED: usize = 24;
pub const MAX_TEXT_BYTES: usize = 300;
/// A deadline's `local` up to its minute: `2026-12-25T15:00`.
const LOCAL_MINUTE: usize = 16;
pub const LATE_AFTER_MS: u64 = 1000;

/// A one-time reminder or timer said later than this after it was due, or
/// late by an unknown amount, is kept in the said record as waiting for an
/// answer (29e7, 2 Nov: four reminders 13 to 38 hours late were said back
/// to back as the microphones opened and were gone six minutes later).
/// The voice joins pending ones this late into one line.
pub const SAID_LATE_MS: u64 = 10 * 60_000;
/// One said late waits this long for someone to answer a line after it
/// ([`Request::Noticed`]); after it, it counts as noticed.
pub const NOTICE_GRACE_MS: i64 = 2 * 3_600_000;
/// A one-time reminder or timer just said may still be snoozed or
/// cancelled for this long after it was said (C68, lamp-06c1 on 11 Nov at
/// 01:30: "Call the plumber." was said, "snooze it" came 9 s later, and with
/// the reminder already gone from the set list nothing could be snoozed).
/// Keep the same interval as the announcement in both minds.
pub const SAID_SNOOZABLE_MS: i64 = pai_msgs::OWN_KEEPS.as_millis() as i64;
/// The said record holds at most this many reminders and timers...
pub const SAID_KEPT: usize = 20;
/// ...and none said longer ago than this.
pub const SAID_KEPT_MS: i64 = 7 * 86_400_000;

pub trait Persistence {
    fn load(&self) -> io::Result<Option<Vec<u8>>>;
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Durably retain the current store under another name, without replacing
    /// anything, and start an empty one. Backends without that operation refuse
    /// newer schemas; they must never overwrite them with an empty snapshot.
    fn set_aside(&mut self, _label: &str) -> io::Result<String> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this persistence cannot set a newer schedule aside",
        ))
    }
    /// The snapshot of the newest store kept aside, if any. Backends that
    /// can't set one aside have none.
    fn kept_snapshot(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

impl Persistence for Store {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        self.load()
    }
    fn commit(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.commit(bytes)
    }
    fn set_aside(&mut self, label: &str) -> io::Result<String> {
        self.set_aside(label)
    }
    fn kept_snapshot(&self) -> io::Result<Option<Vec<u8>>> {
        self.kept_snapshot()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: &'static str,
    pub message: &'static str,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}

fn err(code: &'static str, message: &'static str) -> Error {
    Error { code, message }
}
fn storage(_: impl fmt::Display) -> Error {
    err(
        "storage",
        "Schedule storage is unavailable; restart and inspect it before retrying.",
    )
}
fn bad_time(_: impl fmt::Display) -> Error {
    err(
        "bad_time",
        "The time, zone, clock trust or daylight-saving choice is not valid.",
    )
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Pending {
    /// This occurrence has sounded. Its words are still pending.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    rang: bool,
    /// The same of a timer (contract 0.538), under a name of its own: a build from before refuses a store in which a timer
    /// `rang`, and passes over this. There it rings once more, and is said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    timer_rang: bool,
    overdue_at_detection_ms: u64,
    recovered_late: bool,
    /// What kept this start waiting and whether the person heard it.
    /// Both go with the occurrence on cancel, snooze, forget or start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blocked: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    told: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged, deny_unknown_fields)]
enum Content {
    // Old stores and ordinary reminders still hold a string. A reader that
    // predates skills preserves a non-string as unread instead of saying it.
    Speech(String),
    Installed {
        skill: String,
        schedule: pai_msgs::SkillTime,
    },
    Skill {
        skill: String,
        words: String,
        cause: String,
    },
    /// What the talk does itself then, in the person's words.
    Yours {
        yours: String,
    },
}

impl Content {
    fn new(request: &Request, text: &str) -> Self {
        let words = text.trim().to_owned();
        match request {
            Request::SetSkill { skill, cause, .. } => Self::Skill {
                skill: skill.clone(),
                words,
                cause: cause.clone(),
            },
            Request::SetYours { .. } => Self::Yours { yours: words },
            _ => Self::Speech(words),
        }
    }
    /// The talk's, to say or to do: not a skill.
    fn spoken(&self) -> bool {
        matches!(self, Self::Speech(_) | Self::Yours { .. })
    }
    fn yours(&self) -> bool {
        matches!(self, Self::Yours { .. })
    }
    fn label(&self) -> &str {
        match self {
            Self::Speech(text) | Self::Yours { yours: text } => text,
            Self::Skill { skill, .. } | Self::Installed { skill, .. } => skill,
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::Speech(text) | Self::Yours { yours: text } => valid_text(text),
            Self::Installed { skill, schedule } => {
                pai_msgs::is_skill(skill) && time::skill_when(schedule).is_ok()
            }
            Self::Skill {
                skill,
                words,
                cause,
            } => pai_msgs::is_skill(skill) && pai_msgs::is_id(cause) && valid_text(words),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Missed {
    delivery: u64,
    unix_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Item {
    /// Purpose of the call, kept across snoozes and repeats. No inference from its words.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    wake: bool,
    /// The last missed start of this page. Its next time is independent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missed: Option<Missed>,
    id: u64,
    text: Content,
    /// When the original timer was set. A change creates a replacement,
    /// whose own creation time still measures its new duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_set_unix_ms: Option<i64>,
    created_unix_ms: i64,
    request_id: String,
    // Keep the ordinary deadline readable on a downgrade. The next
    // non-skipped occurrence is derived on load and after each change.
    #[serde(
        deserialize_with = "stored::deadline",
        serialize_with = "stored::write_deadline"
    )]
    deadline: Deadline,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    skipped: Vec<Omission>,
    #[serde(skip)]
    after_skip: Option<Deadline>,
    #[serde(default, deserialize_with = "stored::snooze")]
    snooze: Option<Deadline>,
    delivery: u64,
    pending: Option<Pending>,
    /// Who set it, as a memory person id (#4527's P2, (a)): optional stored
    /// metadata, so no `schema` bump. An item stored before it, or set with
    /// nobody sure, has none and is the room's ([`Asker::may_see`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    person: Option<String>,
    /// Set while the time of day wasn't known: the wall-clock times of `deadline` and `created_unix_ms` are a guess, until
    /// it is known on the same boot. Optional stored metadata: an older build leaves it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    guessed: bool,
    /// The same of `snooze`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    snooze_guessed: bool,
}

impl Item {
    /// Whether [`Self::effective`]'s wall-clock time is a guess that nothing puts right any more: the lamp began again
    /// before it knew the time, and how long it was off nobody knows.
    fn lost_count(&self, now: &ClockSample) -> bool {
        let guessed = match self.snooze {
            Some(_) => self.snooze_guessed,
            None => self.guessed,
        };
        let elapsed = self.effective().elapsed.as_ref();
        guessed && elapsed.is_some_and(|elapsed| elapsed.boot_id != now.boot_id)
    }

    fn valid_skips(&self) -> bool {
        self.skipped.is_empty()
            || (self.skipped.len() <= MAX_SKIPPED
                && self.text.spoken()
                && self.deadline.repeat.is_some()
                && self.skipped.iter().all(Omission::valid))
    }

    fn project(&mut self) -> Result<(), Error> {
        self.after_skip = if self.skipped.iter().any(|s| s.includes(&self.deadline)) {
            Some(skips::allowed(self.deadline.clone(), &self.skipped).map_err(bad_time)?)
        } else {
            None
        };
        Ok(())
    }
    fn series(&self) -> &Deadline {
        self.after_skip.as_ref().unwrap_or(&self.deadline)
    }
    fn skip_receipt(&self, restored: bool) -> Value {
        json!({"id": self.id, "delivery":self.delivery, "skipped":self.skipped, "restored":restored,
            "local":self.effective().local, "due_unix_ms":self.effective().unix_ms})
    }

    fn effective(&self) -> &Deadline {
        self.snooze.as_ref().unwrap_or_else(|| self.series())
    }

    fn speech(&self) -> Option<ScheduleWords> {
        let Content::Speech(text) = &self.text else {
            return None;
        };
        Some(ScheduleWords {
            kind: if self.timer() {
                ScheduledKind::Timer
            } else {
                ScheduledKind::Reminder
            },
            text: text.clone(),
            person: self.person.clone(),
        })
    }

    fn rang(&self) -> bool {
        (self.pending.as_ref()).is_some_and(|pending| pending.rang || pending.timer_rang)
    }

    /// A timer: a duration from now (`set_timer`'s `After`), the only kind
    /// whose deadline keeps an elapsed clock. A snooze never changes the
    /// original deadline, so a snoozed timer stays a timer (#1595).
    fn timer(&self) -> bool {
        self.text.spoken() && self.deadline.elapsed.is_some()
    }

    /// A timer the room hears ([`visible`]): set with nobody sure, for at
    /// most [`ROOM_TIMER_MS`] from when it was set.
    fn rooms(&self) -> bool {
        self.person.is_none() && self.short_timer()
    }

    /// A timer set for at most [`ROOM_TIMER_MS`]: a kitchen timer's, not a
    /// relative reminder's ("in three weeks, renew my prescription").
    fn short_timer(&self) -> bool {
        self.timer() && self.deadline.unix_ms.saturating_sub(self.created_unix_ms) <= ROOM_TIMER_MS
    }
}

/// The longest a timer set with nobody sure may run and still be the room's:
/// a kitchen timer is minutes, a roast's an hour or two. `set_timer` also
/// sets relative reminders, up to a year out ("in three weeks, renew my
/// prescription", Reviewer-three's P1 and Third's line on #4668), and a
/// longer one is kept as a reminder is. Since a reminder set with nobody sure
/// is the room's too (#4710, 3 Nov), it no longer changes who hears one:
/// every line does ([`Asker::may_see`]); left for a follow-up to remove.
const ROOM_TIMER_MS: i64 = 2 * 3_600_000;

/// Whether `asker`, if any, may see `item`: no asker sees everything, and
/// every line sees the room's timers. A timer set with nobody sure, for two
/// hours at most, is the room's (option 1 on #4656's after-merge P2): asked
/// after from the stove with no face in view, and said aloud to whoever is
/// there when it's due. A timer a person set stays theirs, as their
/// relative reminders do, and their forget cancels it.
fn visible(asker: Option<&Asker>, item: &Item) -> bool {
    item.rooms() || asker.is_none_or(|asker| asker.may_see(item.person.as_deref()))
}

/// A one-time reminder or timer already said, as the said record keeps it
/// (29e7, 2 Nov): what, when it was due, when it was said and how late,
/// and whose, as its item was. Optional stored metadata (`State::said`),
/// so no `schema` bump; an older build leaves it out when it writes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Said {
    id: u64,
    text: String,
    timer: bool,
    /// The room's timer ([`Item::rooms`]): every line hears it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    room: bool,
    due_unix_ms: i64,
    due_local: String,
    said_unix_ms: i64,
    /// How late it was said; none when the clock could not tell.
    late_by_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    person: Option<String>,
    /// Said late ([`SAID_LATE_MS`]) and nobody has answered a line since.
    waiting: bool,
    /// The one-time item as it was when said, while it may still be
    /// snoozed or cancelled ([`SAID_SNOOZABLE_MS`]); taken by that snooze or
    /// cancel, and left out once the window has passed. Optional stored
    /// metadata, so no `schema` bump: a build from before leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    again: Option<Box<Item>>,
}

impl Said {
    /// Still waiting for an answer at `now`: said late, unanswered, and
    /// within [`NOTICE_GRACE_MS`].
    fn waiting_at(&self, now: &ClockSample) -> bool {
        self.waiting && now.unix_ms.saturating_sub(self.said_unix_ms) < NOTICE_GRACE_MS
    }
    /// Kept at `now`: said within [`SAID_KEPT_MS`].
    fn kept_at(&self, now: &ClockSample) -> bool {
        now.unix_ms.saturating_sub(self.said_unix_ms) <= SAID_KEPT_MS
    }
    fn visible(&self, asker: Option<&Asker>) -> bool {
        self.room || asker.is_none_or(|asker| asker.may_see(self.person.as_deref()))
    }
    /// It may still be snoozed or cancelled at `now`: said within the last
    /// [`SAID_SNOOZABLE_MS`], and neither snoozed nor cancelled since.
    fn again_at(&self, now: &ClockSample) -> bool {
        self.again.is_some()
            && (0..SAID_SNOOZABLE_MS).contains(&now.unix_ms.saturating_sub(self.said_unix_ms))
    }
    fn valid(&self, next_id: u64) -> bool {
        self.again.as_ref().is_none_or(|item| {
            item.id == self.id
                && item.delivery > 0
                && item.pending.is_none()
                && item.snooze.is_none()
                && item.deadline.repeat.is_none()
                && item.deadline.check().is_ok()
                && item.text.spoken()
                && item.text.valid()
                && valid_request_id(&item.request_id)
                && item.person == self.person
        }) && self.id > 0
            && self.id < next_id
            && valid_text(&self.text)
            && (time::MIN_UNIX_MS..=time::MAX_UNIX_MS).contains(&self.due_unix_ms)
            && (time::MIN_UNIX_MS..=time::MAX_UNIX_MS).contains(&self.said_unix_ms)
            && !self.due_local.is_empty()
            && self.due_local.len() <= 256
            && !self.due_local.chars().any(char::is_control)
            && self.person.as_deref().is_none_or(valid_person)
    }
}

/// `said` added to the record at `now`: those older than [`SAID_KEPT_MS`]
/// dropped, then the oldest no longer waiting, or else the oldest, until
/// [`SAID_KEPT`] are left.
fn remember_said(record: &mut Vec<Said>, said: Said, now: &ClockSample) {
    record.retain(|kept| kept.kept_at(now));
    for kept in record.iter_mut().filter(|kept| !kept.again_at(now)) {
        kept.again = None;
    }
    record.push(said);
    while record.len() > SAID_KEPT {
        let oldest = record
            .iter()
            .position(|kept| !kept.waiting_at(now))
            .unwrap_or(0);
        record.remove(oldest);
    }
}

/// A setter's person id as memory makes them: `p-` and 16 hex digits.
fn valid_person(person: &str) -> bool {
    pai_msgs::known::is_person_id(person) && person.len() <= 64
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Receipt {
    request: Request,
    response: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct State {
    schema: u32,
    store_id: String,
    revision: u64,
    next_id: u64,
    /// The reminders and timers this build reads. One it can't (a newer
    /// build's value, written without a `schema` bump, or a zone its time
    /// zone rules don't know) is in [`State::unread`].
    #[serde(deserialize_with = "stored::readable_items")]
    items: Vec<Item>,
    /// Reminders and timers in the store this build can't read, as their own
    /// JSON text and id: never sounded, snoozed or acknowledged here, and
    /// written back as they are, so the build that wrote them still finds
    /// them (#1680).
    #[serde(skip)]
    unread: Vec<Unread>,
    // Read separately: an unreadable retry cache must not hide valid items,
    // nor may unknown request fields be stripped to manufacture an exact retry.
    #[serde(skip_deserializing)]
    last_receipt: Option<Receipt>,
    /// One-time reminders and timers already said, oldest first (29e7, 2
    /// Nov): at most [`SAID_KEPT`], none older than [`SAID_KEPT_MS`]. A
    /// store from before it has none; one this build can't read is dropped.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "stored::readable_said"
    )]
    said: Vec<Said>,
    /// The last acknowledged spoken occurrences, including repeats. Separate from
    /// snooze and late-answer state: neither operation undoes what was said.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "stored::readable_said"
    )]
    told: Vec<ScheduleTold>,
    /// Occurrences that builds before contract 0.352 dropped as too late, never said. None is added any more: read, so that a
    /// `forget` reaches them.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "stored::readable_said"
    )]
    dropped_late: Vec<Said>,
}

/// A stored reminder or timer this build can't read: its JSON text as
/// stored, and its `id` when that alone reads, to keep the items in order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unread {
    id: Option<u64>,
    json: String,
}

/// The state as stored: its items, read or not, in `id` order, each unread
/// one as its own text, byte for byte, under the oldest schema that reads
/// them all ([`written_schema`]).
fn encode(state: &State) -> Result<Vec<u8>, Error> {
    let schema = written_schema(state);
    if state.schema != schema {
        let mut written = state.clone();
        written.schema = schema;
        return encode_as_is(&written);
    }
    encode_as_is(state)
}

fn encode_as_is(state: &State) -> Result<Vec<u8>, Error> {
    if state.unread.is_empty() {
        return serde_json::to_vec(state).map_err(storage);
    }
    #[derive(Serialize)]
    #[serde(untagged)]
    enum Slot<'a> {
        Read(&'a Item),
        Unread(Box<serde_json::value::RawValue>),
    }
    #[derive(Serialize)]
    struct Out<'a> {
        #[serde(flatten)]
        rest: serde_json::Map<String, Value>,
        items: Vec<Slot<'a>>,
    }
    let Value::Object(mut rest) = serde_json::to_value(state).map_err(storage)? else {
        return Err(storage("state is not an object"));
    };
    rest.remove("items");
    let mut slots: Vec<(u64, Slot)> = state
        .items
        .iter()
        .map(|item| (item.id, Slot::Read(item)))
        .collect();
    for unread in &state.unread {
        let raw = serde_json::value::RawValue::from_string(unread.json.clone()).map_err(storage)?;
        slots.push((unread.id.unwrap_or(u64::MAX), Slot::Unread(raw)));
    }
    slots.sort_by_key(|(id, _)| *id);
    let items = slots.into_iter().map(|(_, slot)| slot).collect();
    serde_json::to_vec(&Out { rest, items }).map_err(storage)
}

/// The identity, revision and next id of a store a newer build wrote, read
/// from its top level as this build writes them, or `None` if any is missing
/// or not of this build's shape. Nothing else of it is read.
fn carried_identity(bytes: &[u8]) -> Option<(String, u64, u64)> {
    #[derive(Deserialize)]
    struct Top {
        store_id: String,
        revision: u64,
        next_id: u64,
    }
    let top: Top = serde_json::from_slice(bytes).ok()?;
    (valid_id(&top.store_id) && top.next_id >= 1 && top.revision < u64::MAX).then_some((
        top.store_id,
        top.revision,
        top.next_id,
    ))
}

fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn valid_request_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.:".contains(&c))
}

/// The reason a scheduled label or job cannot be saved. Never echo private words.
pub fn text_error(text: &str) -> Option<&'static str> {
    if text.len() > MAX_TEXT_BYTES {
        Some("Nothing was scheduled. The text is too long. The limit is 300 UTF-8 bytes.")
    } else if text.trim().is_empty() {
        Some("Nothing was scheduled. The text is blank.")
    } else if text.chars().any(char::is_control) {
        Some("Nothing was scheduled. The text contains a line break or another control character.")
    } else {
        None
    }
}

pub(crate) fn valid_text(text: &str) -> bool {
    text_error(text).is_none()
}

impl State {
    fn check(&self) -> Result<(), Error> {
        let invalid = || {
            err(
                "storage",
                "Schedule state has an unsupported or invalid shape.",
            )
        };
        if !(1..=SCHEMA).contains(&self.schema)
            || !valid_id(&self.store_id)
            || self.next_id == 0
            || self.items.len() + self.unread.len() > MAX_ITEMS
            // An unread item's id is one this build never gives again.
            || self
                .unread
                .iter()
                .any(|unread| unread.id.is_some_and(|id| id == 0 || id >= self.next_id))
        {
            return Err(invalid());
        }
        let mut last_id = 0;
        for item in &self.items {
            if item.id <= last_id
                || item.id >= self.next_id
                || item.delivery == 0
                || !item.valid_skips()
                || !item.text.valid()
                || item.missed.as_ref().is_some_and(|m| {
                    !item.text.installed()
                        || m.delivery == 0
                        || m.delivery >= item.delivery
                        || !(time::MIN_UNIX_MS..=time::MAX_UNIX_MS).contains(&m.unix_ms)
                })
                || (item.rang() && (item.wake || item.speech().is_none()))
                || (item.pending.as_ref())
                    .is_some_and(|p| p.rang && item.timer() || p.timer_rang && !item.timer())
                || item.pending.as_ref().is_some_and(|p| match &p.blocked {
                    Some(why) => item.text.spoken() || !pai_msgs::is_code(why),
                    None => p.told,
                })
                || !valid_request_id(&item.request_id)
                || !(time::MIN_UNIX_MS..=time::MAX_UNIX_MS).contains(&item.created_unix_ms)
                || item.person.as_deref().is_some_and(|p| !valid_person(p))
            {
                return Err(invalid());
            }
            item.deadline.check().map_err(|_| invalid())?;
            if let Some(snooze) = &item.snooze {
                snooze.check().map_err(|_| invalid())?;
                if snooze.repeat.is_some() || snooze.elapsed.is_none() {
                    return Err(invalid());
                }
            }
            last_id = item.id;
        }
        ScheduleTold::check_list(&self.told).map_err(|_| invalid())?;
        if self.told.iter().any(|one| one.id >= self.next_id) {
            return Err(invalid());
        }
        for record in [&self.said, &self.dropped_late] {
            if record.len() > SAID_KEPT || record.iter().any(|said| !said.valid(self.next_id)) {
                return Err(invalid());
            }
        }
        if let Some(receipt) = &self.last_receipt {
            let guard = receipt.request.guard().ok_or_else(invalid)?;
            if guard.store_id != self.store_id
                || !valid_request_id(&guard.request_id)
                || guard.revision >= self.revision
                || receipt.response["ok"] != true
                || receipt.response["store_id"] != self.store_id
                || receipt.response["revision"]
                    .as_u64()
                    .is_none_or(|r| r > self.revision || r <= guard.revision)
                || serde_json::to_vec(receipt).map_err(|_| invalid())?.len() > 16_384
            {
                return Err(invalid());
            }
            let receipt_revision = guard.revision.checked_add(1).ok_or_else(invalid)?;
            let body = match &receipt.request {
                Request::Set { text, person, .. }
                | Request::SetSkill { text, person, .. }
                | Request::SetYours { text, person, .. } => {
                    let item = self.items.last().ok_or_else(invalid)?;
                    if item.id != self.next_id - 1
                        || item.request_id != guard.request_id
                        || item.person != *person
                        || item.wake != matches!(receipt.request, Request::Set { wake: true, .. })
                        || item.text != Content::new(&receipt.request, text)
                        || item.delivery != 1
                        || item.snooze.is_some()
                        || !valid_text(text)
                    {
                        return Err(invalid());
                    }
                    json!({"id":item.id,"delivery":1,"due_unix_ms":item.deadline.unix_ms,"local":item.deadline.local})
                }
                Request::Skip { id, restore, .. } => {
                    let item = self
                        .items
                        .iter()
                        .find(|i| i.id == *id)
                        .ok_or_else(invalid)?;
                    if !*restore && item.skipped.is_empty() {
                        return Err(invalid());
                    }
                    item.skip_receipt(*restore)
                }
                Request::Cancel { id, .. } => {
                    if *id == 0 || self.items.iter().any(|i| i.id == *id) {
                        return Err(invalid());
                    }
                    let delivery = receipt.response["delivery"]
                        .as_u64()
                        .filter(|d| *d > 0)
                        .ok_or_else(invalid)?;
                    json!({"cancelled":true,"id":id,"delivery":delivery})
                }
                Request::Forget { person, .. } => {
                    if self
                        .items
                        .iter()
                        .any(|i| i.person.as_deref() == Some(person.as_str()))
                        || self
                            .said
                            .iter()
                            .chain(&self.dropped_late)
                            .any(|s| s.person.as_deref() == Some(person.as_str()))
                    {
                        return Err(invalid());
                    }
                    let forgotten = receipt.response["forgotten"].as_u64().ok_or_else(invalid)?;
                    json!({"forgotten":forgotten})
                }
                Request::Snooze { id, delivery, .. } => {
                    let item = self
                        .items
                        .iter()
                        .find(|i| i.id == *id)
                        .ok_or_else(invalid)?;
                    let until = item.snooze.as_ref().ok_or_else(invalid)?;
                    if *delivery == 0 || delivery.checked_add(1) != Some(item.delivery) {
                        return Err(invalid());
                    }
                    json!({"snoozed":true,"id":id,"delivery":item.delivery,"due_unix_ms":until.unix_ms,"local":until.local})
                }
                Request::Rung { id, delivery, .. } => {
                    let pending = self
                        .items
                        .iter()
                        .any(|item| item.id == *id && item.delivery == *delivery && item.rang());
                    let finished = self
                        .told
                        .iter()
                        .any(|d| d.id == *id && d.delivery == *delivery && d.ring_only);
                    if !(pending || finished) {
                        return Err(invalid());
                    }
                    json!({"rung":true,"id":id,"delivery":delivery})
                }
                Request::Ack { id, delivery, .. } | Request::AckSkill { id, delivery, .. } => {
                    if *id == 0
                        || *delivery == 0
                        || self.items.iter().find(|i| i.id == *id).is_some_and(|i| {
                            delivery.checked_add(1) != Some(i.delivery) || i.snooze.is_some()
                        })
                    {
                        return Err(invalid());
                    }
                    json!({"acknowledged":true,"id":id,"delivery":delivery})
                }
                _ => return Err(invalid()),
            };
            if receipt.response != with_identity(body, &self.store_id, receipt_revision) {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

/// A late heartbeat changes whether a skill may start. It cannot withdraw a
/// time from the last complete list this boot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pages {
    Unknown,
    LastKnown,
    Current,
}

pub struct Engine<P: Persistence> {
    persistence: P,
    /// The saved deadlines are inert until this boot has the enabled list.
    pages: Pages,
    // Only the live enabled list can say that an installed skill has code.
    code_skills: BTreeSet<String>,
    /// Missing from the store for lack of room, in the enabled list's name order.
    unplaced: Vec<String>,
    set_aside: Option<String>,
    state: State,
    /// The zone a new reminder is set in, by name: `--zone`'s, or with
    /// `--zone system` the system's as setup last pointed it ([`Self::system`]).
    zone: String,
    /// `--zone system` (#820): the system's zone, named again at each request,
    /// so a re-setup is followed without a restart. A reminder already set
    /// keeps the zone it was set in.
    system: Option<LocalTime>,
    /// The zone asked for when it is not one this build knows, and
    /// [`Self::zone`] is the fallback (#1680).
    zone_asked: Option<String>,
    /// The fallback is UTC with no offset stored to stand for the lamp's
    /// zone: a new reminder at a clock time with no zone of its own is
    /// refused, as it would ring hours off (#1680).
    no_wall_clock: bool,
    /// [`Self::allow_every`] (the service always does): a new reminder may
    /// repeat every so many minutes or hours. Off, one is refused as a kind
    /// this build doesn't take, as an older build refuses it.
    every: bool,
    last_clock: ClockSample,
    recovered: BTreeSet<u64>,
    failed: bool,
}

impl<P: Persistence> Engine<P> {
    /// `new_store_id` is fresh random data in serve, and injectable in tests.
    /// Existing stores retain their identity and monotonically rising IDs.
    ///
    /// A zone this build's time zone rules don't know never stops it: see
    /// [`Self::open_with_system`].
    pub fn open(
        persistence: P,
        zone: &str,
        now: &ClockSample,
        new_store_id: &str,
    ) -> Result<Self, Error> {
        Self::open_with_offset(persistence, zone, None, now, new_store_id)
    }

    /// [`Self::open`] with `offset_minutes`, the lamp's UTC offset east when
    /// setup ran (`PAI_UTC_OFFSET_MINUTES` in `zone.env`), for the fallback
    /// from a zone this build doesn't know.
    pub fn open_with_offset(
        persistence: P,
        zone: &str,
        offset_minutes: Option<i32>,
        now: &ClockSample,
        new_store_id: &str,
    ) -> Result<Self, Error> {
        Self::open_with_system(
            persistence,
            zone,
            || LocalTime::zone("system"),
            offset_minutes,
            now,
            new_store_id,
        )
    }

    /// [`Self::open`] with `system` for the system's zone. A zone asked for
    /// that this build's time zone rules don't know (a newer tzdb's, in
    /// `zone.env`) falls back to the system's zone, followed as with `--zone
    /// system`. Setup points the system's zone at the same name, so that is
    /// unknown too, and the fallback is then the fixed offset
    /// `offset_minutes` (`Etc/GMT+3` for -180): 07:00 rings at 07:00 at the
    /// lamp, an hour off at most across summer time. With no offset stored,
    /// or one that is not whole hours, it is UTC, and a new reminder at a
    /// clock time with no zone of its own is refused, while one in minutes
    /// from now is set. A journal line and [`Self::zone_fallback`] for health
    /// say which (#1680). A reminder already set keeps ringing at the time it
    /// was set for, in its own zone.
    pub fn open_with_system(
        persistence: P,
        zone: &str,
        system: impl FnOnce() -> io::Result<LocalTime>,
        offset_minutes: Option<i32>,
        now: &ClockSample,
        new_store_id: &str,
    ) -> Result<Self, Error> {
        if zone != "system" && time::validate_zone(zone).is_ok() {
            return Self::open_in(persistence, zone, None, None, now, new_store_id);
        }
        let system = system()
            .map_err(|error| eprintln!("schedule: the system's time zone cannot be read: {error}"))
            .ok();
        Self::fall_back(persistence, zone, system, offset_minutes, now, new_store_id)
    }

    /// [`Self::open`] following `system`, the system's zone (`--zone system`).
    /// One whose name is not a zone the bundled zones know falls back to UTC
    /// until it names one, with a line (#1680).
    pub fn open_following(
        persistence: P,
        system: LocalTime,
        now: &ClockSample,
        new_store_id: &str,
    ) -> Result<Self, Error> {
        Self::fall_back(persistence, "system", Some(system), None, now, new_store_id)
    }

    /// Open in the system's zone when it names one this build knows, else
    /// in the fixed offset `offset_minutes`, else in UTC; `asked` is the zone
    /// asked for, said when it is not the one used.
    fn fall_back(
        persistence: P,
        asked: &str,
        system: Option<LocalTime>,
        offset_minutes: Option<i32>,
        now: &ClockSample,
        new_store_id: &str,
    ) -> Result<Self, Error> {
        let named = system
            .as_ref()
            .and_then(LocalTime::name)
            .filter(|name| time::validate_zone(name).is_ok());
        // `--zone system` with a system zone it knows is no fallback.
        let fell_back = named.is_none() || asked != "system";
        let fixed = offset_minutes.and_then(fixed_offset_zone);
        let no_wall_clock = named.is_none() && fixed.is_none();
        let zone = named
            .or_else(|| fixed.clone())
            .unwrap_or_else(|| "Etc/UTC".to_owned());
        let asked = fell_back.then(|| asked.to_owned());
        if let Some(asked) = &asked {
            let asked = if asked == "system" {
                "the system's zone"
            } else {
                asked
            };
            if no_wall_clock {
                eprintln!(
                    "schedule: {asked} is not a zone this build knows, and no whole-hour UTC offset is stored for the lamp; a new reminder at a clock time with no zone of its own is refused, one in minutes from now is set, and one already set rings at the time it was set for, in its own zone"
                );
            } else if fixed.as_deref() == Some(zone.as_str()) {
                eprintln!(
                    "schedule: {asked} is not a zone this build knows; a new reminder with no zone of its own is set in {zone} time, the lamp's UTC offset when setup ran (07:00 is 07:00 at the lamp, an hour off at most across summer time), and one already set rings at the time it was set for, in its own zone"
                );
            } else {
                eprintln!(
                    "schedule: {asked} is not a zone this build knows; a new reminder with no zone of its own is set in {zone} time (07:00 is 07:00 {zone}), and one already set rings at the time it was set for, in its own zone"
                );
            }
        }
        let mut engine = Self::open_in(persistence, &zone, asked, system, now, new_store_id)?;
        engine.no_wall_clock = no_wall_clock;
        Ok(engine)
    }

    fn open_in(
        mut persistence: P,
        zone: &str,
        zone_asked: Option<String>,
        system: Option<LocalTime>,
        now: &ClockSample,
        new_store_id: &str,
    ) -> Result<Self, Error> {
        time::validate_zone(zone).map_err(bad_time)?;
        now.check().map_err(bad_time)?;
        let bytes = persistence.load().map_err(storage)?;
        let mut set_aside = None;
        let mut carried = None;
        let mut dropped_receipt = false;
        let stored = match bytes {
            Some(bytes) if bytes.is_empty() || bytes.len() > MAX_STATE_BYTES => {
                return Err(storage("snapshot exceeds its byte bound"));
            }
            Some(bytes) => match stored::read(&bytes)? {
                stored::Read::Current(state, dropped) => {
                    dropped_receipt = dropped;
                    Some(*state)
                }
                stored::Read::Newer(schema) => {
                    // Validate before moving anything. The retained database
                    // is named by its schema and the second it was set aside,
                    // as pai-tasks names its own (`newer-<schema>-<unix
                    // seconds>`), so a health reader can tell the newest.
                    if !valid_id(new_store_id) {
                        return Err(storage("invalid new store identity"));
                    }
                    let seconds = now.unix_ms.max(0) / 1000;
                    let kept = persistence
                        .set_aside(&format!("newer-{schema}-{seconds}"))
                        .map_err(storage)?;
                    set_aside = Some((schema, kept));
                    carried = carried_identity(&bytes);
                    None
                }
            },
            // An empty store with one kept aside beside it: a set-aside whose
            // successor was never committed (a crash between the rename and
            // the commit). Its identity is carried as if the set-aside had
            // just happened, so the ledger still follows (the reviewer's P3
            // on #1616). A kept store that can't be read leaves it fresh.
            None => {
                if let Some(kept) = persistence.kept_snapshot().ok().flatten() {
                    carried = carried_identity(&kept);
                    if carried.is_some() {
                        eprintln!(
                            "schedule: the store is empty and one set aside from a newer build is beside it; this store keeps its identity"
                        );
                    }
                }
                None
            }
        };
        let existing = stored.is_some();
        let state = match stored {
            Some(state) => state,
            // After a set-aside, the empty store keeps the set-aside one's
            // identity and goes on from its revision and ids where they can
            // be read, so the voice's delivery ledger, fenced to that identity,
            // follows it: a reminder set now is said, and one set aside is
            // gone as a deleted one is (the reviewer's P2 on #1562).
            None => match carried {
                Some((store_id, revision, next_id)) => State {
                    schema: SCHEMA,
                    store_id,
                    revision: revision + 1,
                    next_id,
                    items: Vec::new(),
                    unread: Vec::new(),
                    last_receipt: None,
                    said: Vec::new(),
                    told: Vec::new(),
                    dropped_late: Vec::new(),
                },
                None => State {
                    schema: SCHEMA,
                    store_id: new_store_id.into(),
                    revision: 0,
                    next_id: 1,
                    items: Vec::new(),
                    unread: Vec::new(),
                    last_receipt: None,
                    said: Vec::new(),
                    told: Vec::new(),
                    dropped_late: Vec::new(),
                },
            },
        };
        state.check()?;
        if !existing {
            persistence.commit(&encode(&state)?).map_err(storage)?;
        }
        if let Some((schema, kept)) = &set_aside {
            eprintln!(
                "schedule: storage was written by a newer build (schema {schema}, this build reads {SCHEMA}); it is set aside as {kept}, and this build starts with an empty store"
            );
        } else if dropped_receipt {
            eprintln!("schedule: the last mutation receipt is not one this build reads; dropped");
        }
        let recovered = state.items.iter().map(|item| item.id).collect();
        Ok(Self {
            persistence,
            pages: Pages::Unknown,
            code_skills: BTreeSet::new(),
            unplaced: Vec::new(),
            set_aside: set_aside.map(|(_, name)| name),
            state,
            zone: zone.into(),
            zone_asked,
            no_wall_clock: false,
            every: false,
            system,
            last_clock: now.clone(),
            recovered,
            failed: false,
        })
    }

    /// Lets a new reminder repeat every so many minutes or hours
    /// (allowed by the service). One already kept is served either way.
    pub fn allow_every(&mut self, on: bool) {
        self.every = on;
    }

    /// Stored reminders and timers this build can't read, kept as they are
    /// and never sounded here (#1680).
    pub fn unread(&self) -> usize {
        self.state.unread.len()
    }

    /// The zone asked for and the one used instead, when the one asked for
    /// (`--zone`, or the system's with `--zone system`) is not one this
    /// build's time zone rules know (#1680). `None` when it is.
    pub fn zone_fallback(&self) -> Option<(&str, &str)> {
        self.zone_asked
            .as_deref()
            .map(|asked| (asked, self.zone.as_str()))
    }

    /// The retained database's name when opening a newer schema started a
    /// fresh store. Nothing from the retained store is delivered or merged.
    pub fn set_aside(&self) -> Option<&str> {
        self.set_aside.as_deref()
    }

    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn revision(&self) -> u64 {
        self.state.revision
    }
    pub fn store_id(&self) -> &str {
        &self.state.store_id
    }

    fn observe(&mut self, now: &ClockSample) -> Result<(), Error> {
        if self.failed {
            return Err(storage("previous failure"));
        }
        now.check().map_err(bad_time)?;
        if now.boot_id != self.last_clock.boot_id || now.boot_ms < self.last_clock.boot_ms {
            return Err(err(
                "clock",
                "The boot clock changed or moved backwards; restart Schedule.",
            ));
        }
        self.last_clock = now.clone();
        Ok(())
    }

    fn save(&mut self, candidate: State) -> Result<(), Error> {
        candidate.check()?;
        let bytes = encode(&candidate)?;
        if let Err(error) = self.persistence.commit(&bytes) {
            // A failed sync may follow a committed transaction. Publishing the
            // older in-memory state or retrying it would hide that ambiguity.
            self.failed = true;
            return Err(storage(error));
        }
        self.state = candidate;
        Ok(())
    }

    /// One bounded scan. Pending occurrences never become future again after a
    /// clock correction. A repeat advances only when its exact delivery is acked,
    /// then to its next occurrence still ahead: after time off it is said once.
    /// However late one is, it stays due until it was said: whether it still
    /// means anything is for whoever says it.
    pub fn tick(&mut self, now: &ClockSample) -> Result<bool, Error> {
        self.observe(now)?;
        let mut next = self.state.clone();
        let mut changed = self.knows_the_time(&mut next, now)?;
        for item in &mut next.items {
            if item.pending.is_some() {
                continue;
            }
            if let Some(mut remaining) =
                time::remaining_ms(item.effective(), now).map_err(bad_time)?
            {
                let recovered = self.recovered.remove(&item.id);
                if recovered && remaining < 0 && item.text.installed() {
                    // A restart is not a new request to run a missed page.
                    // Move the repeat on now so nobody has to hear the news
                    // before tomorrow's work can start.
                    // Only starts strictly before this sample were missed.
                    let mut before = now.clone();
                    before.unix_ms -= 1;
                    let missed = time::newest_due(&item.deadline, &before).map_err(bad_time)?;
                    item.missed = Some(Missed {
                        delivery: item.delivery,
                        unix_ms: missed.unix_ms,
                    });
                    item.deadline = time::next_ahead(&missed, &before)
                        .map_err(bad_time)?
                        .ok_or_else(|| err("storage", "An installed time must repeat."))?;
                    item.delivery = item
                        .delivery
                        .checked_add(1)
                        .ok_or_else(|| err("full", "Delivery identifiers are exhausted."))?;
                    if next
                        .last_receipt
                        .as_ref()
                        .is_some_and(|r| r.response["id"] == item.id)
                    {
                        next.last_receipt = None;
                    }
                    remaining = item.deadline.unix_ms - now.unix_ms;
                    changed = true;
                }
                if remaining <= 0 {
                    item.pending = Some(Pending {
                        rang: false,
                        timer_rang: false,
                        overdue_at_detection_ms: remaining.unsigned_abs(),
                        recovered_late: recovered && remaining < 0,
                        blocked: None,
                        told: false,
                    });
                    changed = true;
                }
            }
        }
        if changed {
            next.revision = next
                .revision
                .checked_add(1)
                .ok_or_else(|| err("full", "Schedule revision is exhausted."))?;
            self.save(next)?;
        }
        Ok(changed)
    }

    /// The time of day is known now: what was set or put off without it on this boot gets its real one, for whoever asks when,
    /// and for another boot.
    fn knows_the_time(&self, next: &mut State, now: &ClockSample) -> Result<bool, Error> {
        if !now.wall_trusted {
            return Ok(false);
        }
        let here = |deadline: &Deadline| {
            let elapsed = deadline.elapsed.as_ref();
            elapsed.is_some_and(|elapsed| elapsed.boot_id == now.boot_id)
        };
        let real =
            |deadline: &Deadline| time::by_the_clock(deadline, now, &self.zone).map_err(bad_time);
        let mut changed = false;
        for item in &mut next.items {
            if item.guessed && here(&item.deadline) {
                let was = item.deadline.unix_ms;
                item.deadline = real(&item.deadline)?;
                item.created_unix_ms += item.deadline.unix_ms - was;
                item.guessed = false;
                changed = true;
            }
            if let Some(snooze) = item.snooze.as_mut().filter(|snooze| here(snooze))
                && item.snooze_guessed
            {
                *snooze = real(snooze)?;
                item.snooze_guessed = false;
                changed = true;
            }
        }
        // The last change's answer may name one as it was: asked again, that meets the newer revision.
        if changed && next.check().is_err() {
            next.last_receipt = None;
        }
        Ok(changed)
    }

    /// The occurrence a pending repeat stands for: after time off its newest
    /// missed one, so it is said once and late by that one's lateness, not by
    /// the oldest's (#811). The ack steps over the rest (`time::next_ahead`).
    /// The stored deadline stays as it is: its last receipt names it.
    fn shown(item: &Item, now: &ClockSample) -> Deadline {
        if item.snooze.is_some() || item.pending.is_none() {
            return item.effective().clone();
        }
        time::newest_except(item.series(), now, &item.skipped)
            .unwrap_or_else(|_| item.series().clone())
    }

    fn late(&self, item: &Item, now: &ClockSample) -> (bool, Option<u64>) {
        let Some(pending) = &item.pending else {
            return (false, None);
        };
        if item.lost_count(now) {
            return (true, None);
        }
        let shown = Self::shown(item, now);
        let stepped = shown != *item.effective();
        let late_by = time::remaining_ms(&shown, now)
            .ok()
            .flatten()
            .map(|remaining| {
                if remaining < 0 {
                    remaining.unsigned_abs()
                } else {
                    0
                }
            })
            .map(|ms| {
                if stepped {
                    ms
                } else {
                    ms.max(pending.overdue_at_detection_ms)
                }
            });
        (
            pending.recovered_late
                || late_by.unwrap_or(pending.overdue_at_detection_ms) > LATE_AFTER_MS,
            late_by,
        )
    }

    /// The pending occurrence at `index` in `next` is done with, acknowledged
    /// as said: a repeat goes on to its next occurrence
    /// still ahead, and a one-time one leaves the items (the `bool`). Either
    /// way, the occurrence as the said record keeps it, at `now`.
    fn settle(
        &self,
        next: &mut State,
        index: usize,
        now: &ClockSample,
    ) -> Result<(Said, bool), Error> {
        let (_, late_by_ms) = self.late(&next.items[index], now);
        let shown = Self::shown(&next.items[index], now);
        let item = &next.items[index];
        let mut said = Said {
            id: item.id,
            room: item.rooms(),
            timer: item.timer(),
            text: item.text.label().to_owned(),
            due_unix_ms: shown.unix_ms,
            due_local: shown.local.clone(),
            said_unix_ms: now.unix_ms,
            late_by_ms,
            person: item.person.clone(),
            waiting: late_by_ms.is_none_or(|ms| ms > SAID_LATE_MS),
            again: None,
        };
        // A late delivery can already have stepped across a long omission.
        // A snooze alone has no repeat of its own.
        let original = if item.snooze.is_some() {
            item.series().clone()
        } else {
            shown
        };
        match time::next_ahead(&original, now).map_err(bad_time)? {
            Some(deadline) => {
                let item = &mut next.items[index];
                item.delivery = item
                    .delivery
                    .checked_add(1)
                    .ok_or_else(|| err("full", "Delivery identifiers are exhausted."))?;
                item.skipped.retain(|s| s.after(&original));
                item.deadline = deadline;
                item.project()?;
                item.pending = None;
                item.snooze = None;
                item.snooze_guessed = false;
                Ok((said, false))
            }
            None => {
                let item = next.items.remove(index);
                said.again = Some(Box::new(Item {
                    pending: None,
                    snooze: None,
                    snooze_guessed: false,
                    ..item
                }));
                Ok((said, true))
            }
        }
    }

    fn item_view(&self, item: &Item, now: &ClockSample) -> Value {
        let remaining = time::remaining_ms(item.effective(), now).ok().flatten();
        let (late, late_by_ms) = self.late(item, now);
        let mut view = json!({
            "id": item.id, "delivery": item.delivery, "text": item.text.label(),
            "kind": if !item.text.spoken() { "skill" } else if item.timer() { "timer" } else { "reminder" },
            "request_id": item.request_id,
            "state": if item.pending.is_some() { "pending" } else if remaining.is_none() { "waiting_for_clock" } else { "scheduled" },
            "due_unix_ms": Self::shown(item, now).unix_ms, "local": Self::shown(item, now).local,
            "original_due_unix_ms": item.deadline.unix_ms,
            "repeat": item.series().repeat, "snoozed": item.snooze.is_some(),
            "remaining_ms": remaining.map(|r| r.max(0)), "late": late, "late_by_ms": late_by_ms
        });
        if !item.skipped.is_empty() {
            view["skipped"] = json!(item.skipped);
        }
        if item.text.yours() {
            view["you_do_it"] = json!(true);
        }
        view
    }

    /// [`Self::item_view`] with when it was set ([`Request::ListSet`]), in
    /// the lamp's zone (`time::set_at`): null when that can't be said,
    /// which the model is told as unknown.
    fn item_view_set(&self, item: &Item, now: &ClockSample) -> Value {
        let mut view = self.item_view(item, now);
        if item.wake {
            view["wake"] = json!(true);
        }
        let set = time::set_at(
            item.first_set_unix_ms.unwrap_or(item.created_unix_ms),
            now,
            &self.zone,
        )
        .ok();
        // The actual time of this setting, also after a change.
        if let Some(first) = item.first_set_unix_ms {
            view["first_set_unix_ms"] = json!(first);
        }
        view["set_unix_ms"] = json!(item.created_unix_ms);
        view["set_local"] = json!(set.as_ref().map(|(local, _)| local));
        view["set_day"] = json!(set.as_ref().map(|(_, day)| day));
        // Set by no one, the room's: a move sets it again as the room's,
        // never as its mover's (#8840). Never who set it.
        view["set_by_room"] = json!(item.person.is_none());
        view
    }

    fn reply(&self, body: Value) -> Value {
        with_identity(body, &self.state.store_id, self.state.revision)
    }

    pub fn counts(&self, now: &ClockSample) -> (usize, usize, usize) {
        let pending = self
            .state
            .items
            .iter()
            .filter(|i| i.pending.is_some())
            .count();
        let waiting = self
            .state
            .items
            .iter()
            .filter(|i| {
                i.pending.is_none()
                    && time::remaining_ms(i.effective(), now)
                        .ok()
                        .flatten()
                        .is_none()
            })
            .count();
        (self.state.items.len(), pending, waiting)
    }

    pub fn due(&self, now: &ClockSample, stamp: ClockStamp, ready: bool) -> ScheduleDue {
        let (_, _, waiting) = self.counts(now);
        let pending = self
            .state
            .items
            .iter()
            .filter(|item| item.pending.is_some() && item.text.spoken() && !item.text.yours())
            .count();
        let ready = ready && !self.failed;
        // By the occurrence each stands for: after time off, a repeat's newest missed one, not its stored
        // deadline.
        let offered = |of: fn(&Content) -> bool| {
            let mut due: Vec<&Item> = (self.state.items.iter())
                .filter(|i| ready && self.active(i) && i.pending.is_some() && of(&i.text))
                .collect();
            // A reminder that sounded during a call can wait behind the next alert.
            due.sort_by_key(|i| (i.rang(), Self::shown(i, now).unix_ms, i.id));
            due
        };
        let notice = |item: &Item| {
            let (late, late_by_ms) = self.late(item, now);
            ScheduleNotice {
                words: item.speech(),
                rang: item.rang(),
                wake: item.wake,
                id: item.id,
                delivery: item.delivery,
                due_unix_ms: Self::shown(item, now).unix_ms,
                late_by_ms,
                late,
            }
        };
        let oldest = |of| offered(of).first().map(|item| notice(item));
        ScheduleDue {
            stamp,
            store_id: self.state.store_id.clone(),
            revision: self.state.revision,
            enabled: true,
            ready,
            pending: pending as u32,
            waiting_for_clock: waiting as u32,
            oldest: oldest(|text| text.spoken() && !text.yours()),
            told: self
                .state
                .told
                .iter()
                .filter(|d| ready && now.unix_ms.saturating_sub(d.said_unix_ms) <= SAID_KEPT_MS)
                .cloned()
                .collect(),
            skill: oldest(|text| !text.spoken()),
            yours: offered(Content::yours).into_iter().map(notice).collect(),
            missed_skill: ready
                && self.pages == Pages::Current
                && self.state.items.iter().any(|i| i.missed.is_some()),
        }
    }

    /// What is still to come, the soonest first (`schedule/next`, contract 0.189).
    pub fn next(&self) -> ScheduleNext {
        let mut ahead: Vec<&Item> = (self.state.items.iter())
            .filter(|item| {
                item.pending.is_none() && (self.pages != Pages::Unknown || !item.text.installed())
            })
            .collect();
        ahead.sort_by_key(|item| (item.effective().unix_ms, item.id));
        let more = ahead.len().saturating_sub(ScheduleNext::MOST);
        ahead.truncate(ScheduleNext::MOST);
        let items = ahead.into_iter().map(|item| ScheduledItem {
            id: item.id,
            kind: if !item.text.spoken() {
                ScheduledKind::Skill
            } else if item.timer() {
                ScheduledKind::Timer
            } else {
                ScheduledKind::Reminder
            },
            text: item.text.label().to_owned(),
            person: item.person.clone(),
            first_set_unix_ms: item.first_set_unix_ms,
            set_unix_ms: item.created_unix_ms,
            due_unix_ms: item.effective().unix_ms,
            due_local: item.effective().local.chars().take(LOCAL_MINUTE).collect(),
            left_out: item.skipped.iter().map(Omission::days).collect(),
            again: item.deadline.repeat.is_some(),
            yours: item.text.yours(),
        });
        ScheduleNext {
            items: items.collect(),
            more: u32::try_from(more).unwrap_or(u32::MAX),
        }
    }

    pub fn answer(&mut self, request: Request, now: &ClockSample) -> Result<Value, Error> {
        self.read_for(request, now, false)
    }

    /// Only the talker's reads and the in-process list adapter need the setter,
    /// the talker's also before an item is due: it words one 10 s ahead. Keep
    /// the socket, the app and the stored receipts unchanged.
    pub(crate) fn read_for(
        &mut self,
        request: Request,
        now: &ClockSample,
        with_setter: bool,
    ) -> Result<Value, Error> {
        self.read_replacing(request, now, with_setter, None)
    }

    fn read_replacing(
        &mut self,
        request: Request,
        now: &ClockSample,
        with_setter: bool,
        first_set_unix_ms: Option<i64>,
    ) -> Result<Value, Error> {
        // `ListSet` is `List` whose items also say when each was set.
        // With an asker, only the items that line may see (#4527's P2).
        let (request, with_set, asker) = match request {
            Request::ListSet {
                after_id,
                limit,
                pending_only,
                asker,
            } => (
                Request::List {
                    after_id,
                    limit,
                    pending_only,
                },
                true,
                asker,
            ),
            request => (request, false, None),
        };
        self.follow_zone();
        self.tick(now)?;
        match &request {
            Request::Status {} => {
                let (items, pending, waiting) = self.counts(now);
                let mut status = json!({"items":items,"pending":pending,"waiting_for_clock":waiting,
                    "wall_trusted":now.wall_trusted,"zone":self.zone,"max_items":MAX_ITEMS,
                    "last_receipt":self.state.last_receipt.as_ref().map(|r| json!({
                        "request_id":r.request.guard().expect("validated mutation receipt").request_id,
                        "op":r.request.name(),"response":r.response}))});
                if !self.unplaced.is_empty() {
                    status["unscheduled_skills"] = json!(self.unplaced.len());
                }
                return Ok(self.reply(status));
            }
            Request::UnscheduledSkills { after } => {
                let start = self
                    .unplaced
                    .partition_point(|name| after.as_ref().is_some_and(|a| name <= a));
                let end = (start + usize::from(MAX_PAGE_SIZE)).min(self.unplaced.len());
                let names = &self.unplaced[start..end];
                let mut page = json!({"skills": names, "confirmed": self.pages == Pages::Current});
                if end < self.unplaced.len() {
                    page["next_after"] = json!(names.last());
                }
                return Ok(self.reply(page));
            }
            Request::List {
                after_id,
                limit,
                pending_only,
            } => {
                if !(1..=MAX_PAGE_SIZE).contains(limit) {
                    return Err(err("bad_request", "Page limit must be from 1 to 8."));
                }
                let available: Vec<_> = self
                    .state
                    .items
                    .iter()
                    .filter(|item| {
                        item.id > *after_id
                            && self.active(item)
                            && (item.text.spoken() || (with_set && !pending_only))
                            && (!pending_only || item.pending.is_some())
                            && visible(asker.as_ref(), item)
                    })
                    .take(usize::from(*limit) + 1)
                    .collect();
                let mut views = Vec::new();
                for item in available.iter().take(usize::from(*limit)) {
                    let mut view = if with_set {
                        self.item_view_set(item, now)
                    } else {
                        self.item_view(item, now)
                    };
                    if with_setter && (with_set || *pending_only) {
                        view["person"] = json!(item.person);
                        if item.rang() && *pending_only {
                            view["rang"] = json!(true);
                        }
                        // The mind refreshes the pending item just before wording it.
                        if item.wake {
                            view["wake"] = json!(true);
                        }
                    }
                    views.push(view);
                    // Reserve the largest cursor representation. Text is never
                    // truncated just to fit a page, including escaped Unicode.
                    let probe = self.reply(json!({"items":views,"next_after_id":u64::MAX}));
                    if serde_json::to_vec(&probe).map_err(storage)?.len() > MAX_REPLY_BYTES {
                        views.pop();
                        break;
                    }
                }
                if views.is_empty() && !available.is_empty() {
                    return Err(err(
                        "too_long",
                        "A single item cannot fit in a bounded response.",
                    ));
                }
                let next_after_id =
                    (views.len() < available.len()).then(|| available[views.len() - 1].id);
                let mut body = json!({"items":views,"next_after_id":next_after_id});
                if let Some(asker) = &asker {
                    // What this line may see that is set and not yet due,
                    // never the whole store's count (#1595, #4527's P2).
                    body["not_yet_due"] = json!(
                        self.state
                            .items
                            .iter()
                            .filter(|i| i.pending.is_none() && visible(Some(asker), i))
                            .count()
                    );
                    // How many the room's line may not see, a person's own
                    // (the memory owner's option 2, 4 Nov, 29e7): a count,
                    // never their text, time or whose, so its list is never
                    // told as the whole one. A person's line counts none.
                    body["hidden"] = json!(if asker.person.is_none() {
                        self.state
                            .items
                            .iter()
                            .filter(|i| {
                                (!pending_only || i.pending.is_some()) && !visible(Some(asker), i)
                            })
                            .count()
                    } else {
                        0
                    });
                }
                if with_set {
                    // The time it was read at, beside each item's
                    // `set_unix_ms`, on the same clock.
                    body["now_unix_ms"] = json!(now.unix_ms);
                }
                if with_set && *after_id == 0 && !pending_only {
                    body["said"] = self.said_views(asker.as_ref(), &body, now)?;
                }
                if with_set {
                    says_no_clock(&mut body, now);
                }
                return Ok(self.reply(body));
            }
            Request::GetSkill {
                store_id,
                id,
                delivery,
            } => {
                let item = &self.state.items[find_pending(&self.state, *id, *delivery)?];
                if *store_id != self.state.store_id || item.text.spoken() || !self.active(item) {
                    return Err(err("not_found", "No such scheduled skill."));
                }
                // A refusal of the first skill must not hold the ones behind it.
                let key = |i: &Item| (Self::shown(i, now).unix_ms, i.id);
                let here = key(item);
                let next = self
                    .state
                    .items
                    .iter()
                    .filter(|i| {
                        self.active(i) && !i.text.spoken() && i.pending.is_some() && key(i) > here
                    })
                    .min_by_key(|i| key(i))
                    .map(|i| (i.id, i.delivery));
                let blocked = item.pending.as_ref().and_then(|p| p.blocked.as_deref());
                let mut work = item.work();
                // The pending occurrence is what prompted this job. Its words
                // and the setter stay in their own fields.
                let source = if item.text.installed() {
                    "The skill"
                } else {
                    "A person"
                };
                let when = (now.wall_trusted && !item.guessed)
                    .then(|| Self::shown(item, now).scheduled_for())
                    .flatten();
                work["because"] = json!(match when {
                    Some(at) => format!("{source} scheduled this run for {at}."),
                    None => format!("{source} scheduled this run."),
                });
                if item.text.installed() && self.code_skills.contains(item.text.label()) {
                    work["at_its_time"] = json!(true);
                }
                return Ok(self.reply(json!({"id":id, "delivery":delivery, "work":work,
                    "person":item.person, "blocked":blocked, "next":next})));
            }
            Request::SkillNews { store_id, after_id } => {
                if *store_id != self.state.store_id {
                    return Err(err("not_found", "Wrong schedule."));
                }
                let news = self.state.items.iter().find_map(|item| {
                    if item.id <= *after_id || !self.active(item) {
                        return None;
                    }
                    if let Some(missed) = &item.missed {
                        let local = time::set_at(missed.unix_ms, now, &self.zone)
                            .ok()
                            .map(|(when, _)| when);
                        return Some(json!({
                            "id":item.id, "delivery":missed.delivery, "skill":item.text.label(),
                            "person":null, "missed":true, "local":local,
                            "late_by_ms":now.unix_ms.saturating_sub(missed.unix_ms).max(0)
                        }));
                    }
                    let pending = item.pending.as_ref()?;
                    let why = pending.blocked.as_ref()?;
                    if pending.told {
                        return None;
                    }
                    Some(json!({
                        "id":item.id, "delivery":item.delivery, "skill":item.text.label(),
                        "person":item.person, "why":why, "local":Self::shown(item,now).local,
                        "late_by_ms":self.late(item,now).1
                    }))
                });
                return Ok(self.reply(json!({"news":news})));
            }
            Request::SkillBlocked {
                store_id,
                id,
                delivery,
                why,
            } => {
                if !pai_msgs::is_code(why) {
                    return Err(err("bad_request", "A refusal needs a reason code."));
                }
                return self.skill_news(store_id, *id, *delivery, Some(why));
            }
            Request::SkillTold {
                store_id,
                id,
                delivery,
            } => {
                return self.skill_news(store_id, *id, *delivery, None);
            }
            Request::Noticed {} => return self.noticed(now),
            Request::Get { id } => {
                let item = self
                    .state
                    .items
                    .iter()
                    .find(|i| i.id == *id && i.text.spoken())
                    .ok_or_else(|| {
                        err("not_found", "That reminder or timer is no longer active.")
                    })?;
                let mut view = self.item_view(item, now);
                if item.wake && with_setter {
                    view["wake"] = json!(true);
                }
                if with_setter && item.rang() {
                    view["rang"] = json!(true);
                }
                if with_setter {
                    view["person"] = json!(item.person);
                }
                let mut body = json!({"item":view});
                if item.text.yours() {
                    // The talk does it as whoever asked, and tells them when they had.
                    body["person"] = json!(item.person);
                    // How long ago, not when: the talk may be on another clock than this one.
                    let ago = |unix_ms: i64| now.unix_ms.saturating_sub(unix_ms).max(0);
                    body["asked_ago_ms"] = json!(ago(item.created_unix_ms));
                    body["due_ago_ms"] = json!(ago(Self::shown(item, now).unix_ms));
                    let pending = item.pending.as_ref();
                    body["missed"] = json!(pending.is_some_and(|p| p.recovered_late));
                }
                says_no_clock(&mut body, now);
                return Ok(self.reply(body));
            }
            _ => {}
        }
        let guard = request.guard().expect("mutation has a guard");
        if !valid_request_id(&guard.request_id) || guard.store_id != self.state.store_id {
            return Err(err(
                "bad_guard",
                "Use the current store identity and a valid request ID.",
            ));
        }
        if let Some(receipt) = &self.state.last_receipt
            && receipt.request == request
        {
            return Ok(receipt.response.clone());
        }
        // Asked again, as its answer was lost. A timer's bell leaves no receipt.
        if let Request::Rung { id, delivery, .. } = &request
            && (self.state.items.iter()).any(|item| {
                item.id == *id && item.delivery == *delivery && item.rang() && item.timer()
            })
        {
            return Ok(self.reply(json!({"rung":true,"id":id,"delivery":delivery})));
        }
        self.guard(guard)?;
        let mut next = self.state.clone();
        let mut receipt_kept = true;
        let body = match &request {
            Request::Set {
                text, when, person, ..
            }
            | Request::SetSkill {
                text, when, person, ..
            }
            | Request::SetYours {
                text, when, person, ..
            } => {
                if let Some(reason) = text_error(text) {
                    return Err(err("bad_text", reason));
                }
                let content = Content::new(&request, text);
                if !content.spoken() && !content.valid() {
                    return Err(err(
                        "bad_request",
                        "A scheduled skill needs a skill, a line and its words.",
                    ));
                }
                if person.as_deref().is_some_and(|p| !valid_person(p)) {
                    return Err(err("bad_request", "The setter is not a person id."));
                }
                // Items this build can't read count too: they stay.
                if next.items.len() + next.unread.len() >= MAX_ITEMS {
                    return Err(err(
                        "full",
                        "There are already 128 active reminders and timers; cancel or acknowledge one.",
                    ));
                }
                if matches!(when, When::Every { .. }) && !self.every {
                    return Err(err(
                        "bad_request",
                        "This lamp doesn't take a reminder every so many minutes or hours.",
                    ));
                }
                if self.no_wall_clock
                    && matches!(
                        when,
                        When::At { zone: None, .. }
                            | When::Daily { zone: None, .. }
                            | When::Weekdays { zone: None, .. }
                            | When::Days { zone: None, .. }
                            | When::Weekly { zone: None, .. }
                            | When::Every { zone: None, .. }
                    )
                {
                    return Err(err(
                        "bad_time",
                        "This lamp's zone is not one this build knows and no UTC offset is stored, so a reminder at a clock time can't be set; one in minutes from now, or at a time in a named zone, can.",
                    ));
                }
                let deadline = time::resolve(when, now, &self.zone).map_err(bad_time)?;
                let id = next.next_id;
                next.next_id = id
                    .checked_add(1)
                    .ok_or_else(|| err("full", "Schedule identifiers are exhausted."))?;
                next.items.push(Item {
                    wake: matches!(request, Request::Set { wake: true, .. }),
                    id,
                    text: content,
                    missed: None,
                    first_set_unix_ms,
                    created_unix_ms: now.unix_ms,
                    request_id: guard.request_id.clone(),
                    skipped: Vec::new(),
                    after_skip: None,
                    deadline: deadline.clone(),
                    snooze: None,
                    delivery: 1,
                    pending: None,
                    person: person.clone(),
                    guessed: !now.wall_trusted,
                    snooze_guessed: false,
                });
                json!({"id":id,"delivery":1,"due_unix_ms":deadline.unix_ms,"local":deadline.local})
            }
            Request::Skip {
                id,
                restore,
                day,
                through,
                time,
                asker,
                ..
            } => {
                let index = find_for(&next, *id, asker.as_ref())?;
                let item = &mut next.items[index];
                if !item.text.spoken() || item.deadline.repeat.is_none() {
                    return Err(err("not_series", "Choose a repeating reminder."));
                }
                let shown = Self::shown(item, now);
                let unchanged = || {
                    self.reply(json!({"id":id,"delivery":item.delivery,"skipped":false,
                    "local":shown.local,"due_unix_ms":shown.unix_ms}))
                };
                let before = item.effective().clone();
                if *restore {
                    if through.is_some() || time.is_some() {
                        return Err(bad_time("one day"));
                    }
                    let Some((remaining, ordinary)) =
                        skips::restore(&item.deadline, &item.skipped, now, day)
                            .map_err(bad_time)?
                    else {
                        return Ok(unchanged());
                    };
                    item.skipped = remaining;
                    // Advance only a past skipped base. Keep any delivery
                    // already due, and let project apply the remaining skips.
                    if item.deadline.unix_ms <= now.unix_ms && item.series().unix_ms > now.unix_ms {
                        item.deadline = ordinary;
                    }
                } else {
                    let first = if item.snooze.is_some() {
                        item.series()
                    } else {
                        &shown
                    };
                    let Some((omission, takes_current)) = Omission::resolve(
                        first,
                        item.snooze.as_ref(),
                        now,
                        day,
                        through.as_deref(),
                        time.as_deref(),
                    )
                    .map_err(bad_time)?
                    else {
                        return Ok(unchanged());
                    };
                    if item.skipped.contains(&omission) {
                        return Ok(unchanged());
                    }
                    if takes_current {
                        if item.snooze.is_some() {
                            item.deadline = time::next_ahead(first, now)
                                .map_err(bad_time)?
                                .ok_or_else(|| bad_time("series"))?;
                        } else if item.pending.is_some() {
                            item.deadline = shown;
                        }
                        item.snooze = None;
                        item.snooze_guessed = false;
                    }
                    item.skipped.push(omission);
                }
                if item.skipped.len() > MAX_SKIPPED {
                    return Err(err("skips_full", "No more dates fit beside this reminder."));
                }
                item.project()?;
                if item.effective() != &before {
                    item.delivery = item
                        .delivery
                        .checked_add(1)
                        .ok_or_else(|| err("full", "Delivery identifiers are exhausted."))?;
                    item.pending = None;
                }
                item.skip_receipt(*restore)
            }
            Request::Cancel { id, asker, .. } => {
                // Just said: ended for good, never said again (C68).
                if let Some(again) = take_said(&mut next, *id, asker.as_ref(), now) {
                    eprintln!("schedule: id {id} cancelled just after it was said");
                    let delivery = again.delivery;
                    json!({"cancelled":true,"id":id,"delivery":delivery})
                } else {
                    let index = find_for(&next, *id, asker.as_ref())?;
                    if next.items[index].text.installed() {
                        return Err(err(
                            "skill_time",
                            "Turn the skill off to stop its own schedule.",
                        ));
                    }
                    let delivery = next.items[index].delivery;
                    next.items.remove(index);
                    json!({"cancelled":true,"id":id,"delivery":delivery})
                }
            }
            Request::Snooze {
                id,
                delivery,
                seconds,
                asker,
                ..
            } => {
                // Just said: set again, as it was, then snoozed (C68).
                let index = if let Some(again) = take_said(&mut next, *id, asker.as_ref(), now) {
                    if again.delivery != *delivery {
                        return Err(err(
                            "stale_delivery",
                            "That exact delivery is not pending; read the current item.",
                        ));
                    }
                    if next.items.len() + next.unread.len() >= MAX_ITEMS {
                        return Err(err(
                            "full",
                            "There are already 128 active reminders and timers; cancel or acknowledge one.",
                        ));
                    }
                    let at = next.items.partition_point(|i| i.id < *id);
                    next.items.insert(at, *again);
                    eprintln!("schedule: id {id} snoozed just after it was said");
                    at
                } else {
                    find_for(&next, *id, asker.as_ref())?;
                    find_pending(&next, *id, *delivery)?
                };
                let until = time::resolve(&When::After { seconds: *seconds }, now, &self.zone)
                    .map_err(bad_time)?;
                let item = &mut next.items[index];
                item.delivery = item
                    .delivery
                    .checked_add(1)
                    .ok_or_else(|| err("full", "Delivery identifiers are exhausted."))?;
                item.snooze = Some(until.clone());
                item.snooze_guessed = !now.wall_trusted;
                item.pending = None;
                json!({"snoozed":true,"id":id,"delivery":item.delivery,"due_unix_ms":until.unix_ms,"local":until.local})
            }
            Request::Forget { person, .. } => {
                if !valid_person(person) {
                    return Err(err("bad_request", "That is not a person id."));
                }
                let before = next.items.len();
                next.items
                    .retain(|i| i.person.as_deref() != Some(person.as_str()));
                // What was said to them goes with what was set (29e7).
                next.said
                    .retain(|s| s.person.as_deref() != Some(person.as_str()));
                next.told
                    .retain(|d| d.words.person.as_deref() != Some(person.as_str()));
                next.dropped_late
                    .retain(|s| s.person.as_deref() != Some(person.as_str()));
                json!({"forgotten":before - next.items.len()})
            }
            Request::Rung { id, delivery, .. }
            | Request::Ack { id, delivery, .. }
            | Request::AckSkill { id, delivery, .. } => {
                let index = find_pending(&next, *id, *delivery)?;
                let spoken = next.items[index].text.spoken();
                let ring_only = matches!(request, Request::Rung { .. });
                if spoken == matches!(request, Request::AckSkill { .. })
                    || ring_only && (next.items[index].wake || next.items[index].speech().is_none())
                {
                    return Err(err("not_found", "Wrong delivery kind."));
                }
                if ring_only {
                    // A sound tells nobody what it was for, of a timer neither. Keep the original pending item. Cancellation,
                    // snooze and forget still reach it, and a restart knows to offer only the words.
                    let timer = next.items[index].timer();
                    let pending = next.items[index].pending.as_mut().expect("checked pending");
                    match timer {
                        true => pending.timer_rang = true,
                        false => pending.rang = true,
                    }
                    // A build from before 0.538 refuses the receipt of a bell whose item didn't `rang`.
                    receipt_kept = !timer;
                } else {
                    // Record this delivery in the very commit that settles it, before a
                    // series advances. A skill or a job the talk ran is not speech.
                    if let Some(words) = next.items[index].speech() {
                        next.told
                            .retain(|d| now.unix_ms.saturating_sub(d.said_unix_ms) <= SAID_KEPT_MS);
                        if next.told.len() == ScheduleNext::MOST {
                            next.told.remove(0);
                        }
                        next.told.push(ScheduleTold {
                            ring_only: false,
                            id: *id,
                            delivery: *delivery,
                            words,
                            said_unix_ms: now.unix_ms,
                        });
                    }
                    // Said, and a one-time one kept in the said record: one said
                    // late waits there for an answer (29e7, 2 Nov).
                    if let (said, true) = self.settle(&mut next, index, now)?
                        && spoken
                    {
                        remember_said(&mut next.said, said, now);
                    }
                }
                if ring_only {
                    json!({"rung":true,"id":id,"delivery":delivery})
                } else {
                    json!({"acknowledged":true,"id":id,"delivery":delivery})
                }
            }
            _ => unreachable!("read-only requests returned above"),
        };
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or_else(|| err("full", "Schedule revision is exhausted."))?;
        let response = with_identity(body, &next.store_id, next.revision);
        next.last_receipt = receipt_kept.then(|| Receipt {
            request,
            response: response.clone(),
        });
        self.save(next)?;
        Ok(response)
    }

    /// [`Request::Noticed`]: each reminder said late and still waiting is
    /// answered, and stays in the said record as said. With none waiting,
    /// nothing is written.
    fn noticed(&mut self, now: &ClockSample) -> Result<Value, Error> {
        let waiting = self
            .state
            .said
            .iter()
            .filter(|said| said.waiting_at(now))
            .count();
        if waiting == 0 {
            return Ok(self.reply(json!({"noticed":0})));
        }
        let mut next = self.state.clone();
        for said in &mut next.said {
            said.waiting = false;
        }
        next.said.retain(|said| said.kept_at(now));
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or_else(|| err("full", "Schedule revision is exhausted."))?;
        self.save(next)?;
        Ok(self.reply(json!({"noticed":waiting})))
    }

    /// Each change is idempotent for the exact occurrence. Neither takes
    /// the work out of the queue. Its eventual start still needs an ack.
    fn skill_news(
        &mut self,
        store: &str,
        id: u64,
        delivery: u64,
        why: Option<&str>,
    ) -> Result<Value, Error> {
        if store != self.state.store_id {
            return Err(err("not_found", "Wrong schedule."));
        }
        let mut next = self.state.clone();
        if why.is_none()
            && let Some(item) = next.items.iter_mut().find(|item| {
                item.id == id && item.missed.as_ref().is_some_and(|m| m.delivery == delivery)
            })
        {
            item.missed = None;
        } else {
            let index = find_pending(&self.state, id, delivery)?;
            if next.items[index].text.spoken() {
                return Err(err("not_found", "No such scheduled skill."));
            }
            let p = next.items[index].pending.as_mut().expect("checked pending");
            match why {
                Some(code) if p.blocked.as_deref() != Some(code) => {
                    p.blocked = Some(code.to_owned())
                }
                None if p.blocked.is_some() && !p.told => p.told = true,
                _ => return Ok(self.reply(json!({"changed":false}))),
            }
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or_else(|| err("full", "Schedule revision is exhausted."))?;
        self.save(next)?;
        Ok(self.reply(json!({"changed":true})))
    }

    /// The said record as `asker`'s line may hear it, newest first, as
    /// many as fit in a reply beside `body`: each with when it was due and
    /// said, in the lamp's zone, how late, and whether it still waits for
    /// an answer.
    fn said_views(
        &self,
        asker: Option<&Asker>,
        body: &Value,
        now: &ClockSample,
    ) -> Result<Value, Error> {
        let mut views = Vec::new();
        let mut probe = body.clone();
        for said in self
            .state
            .said
            .iter()
            .rev()
            .filter(|said| said.kept_at(now) && said.visible(asker))
        {
            let at = |unix_ms| time::set_at(unix_ms, now, &self.zone).ok();
            let (said_local, said_day) = at(said.said_unix_ms).unzip();
            let due_day = at(said.due_unix_ms).map(|(_, day)| day);
            views.push(json!({
                "id": said.id, "text": said.text,
                "kind": if said.timer { "timer" } else { "reminder" },
                "due_unix_ms": said.due_unix_ms, "due_local": said.due_local, "due_day": due_day,
                "said_unix_ms": said.said_unix_ms, "said_local": said_local, "said_day": said_day,
                "late_by_ms": said.late_by_ms,
                "on_time": said.late_by_ms.is_some_and(|ms| ms <= SAID_LATE_MS),
                "waiting_for_answer": said.waiting_at(now),
            }));
            // Just said (C68): its id and delivery, to snooze or cancel it
            // by, and until when.
            if let Some(again) = said.again.as_ref().filter(|_| said.again_at(now)) {
                let view = views.last_mut().expect("just pushed");
                view["can_snooze_or_cancel"] = json!(true);
                view["delivery"] = json!(again.delivery);
                view["request_id"] = json!(again.request_id);
                view["until_unix_ms"] = json!(said.said_unix_ms + SAID_SNOOZABLE_MS);
            }
            probe["said"] = json!(views);
            if serde_json::to_vec(&self.reply(probe.clone()))
                .map_err(storage)?
                .len()
                > MAX_REPLY_BYTES
            {
                views.pop();
                break;
            }
        }
        Ok(json!(views))
    }

    /// With `--zone system`, the system's zone as it is now; one that names
    /// no zone this build knows keeps the last that did.
    fn follow_zone(&mut self) {
        if let Some(name) = self.system.as_ref().and_then(LocalTime::name)
            && name != self.zone
            && time::validate_zone(&name).is_ok()
        {
            eprintln!(
                "schedule: the system's zone is now {name} (was {})",
                self.zone
            );
            self.zone = name;
            self.no_wall_clock = false;
            // `--zone system` naming a zone it knows again is no fallback.
            if self.zone_asked.as_deref() == Some("system") {
                self.zone_asked = None;
            }
        }
    }

    fn guard(&self, guard: &Guard) -> Result<(), Error> {
        if guard.revision != self.state.revision {
            return Err(err(
                "conflict",
                "Schedule changed. Read its status and items before choosing another operation.",
            ));
        }
        Ok(())
    }
}

/// The tzdb's fixed-offset zone for `minutes` east of UTC (`Etc/GMT+3` for
/// -180: its sign is POSIX's, west positive), when the offset is whole hours
/// and such a zone exists.
fn fixed_offset_zone(minutes: i32) -> Option<String> {
    if minutes % 60 != 0 {
        return None;
    }
    let west = -(minutes / 60);
    let name = match west {
        0 => "Etc/GMT".to_owned(),
        west => format!("Etc/GMT{west:+}"),
    };
    time::validate_zone(&name).is_ok().then_some(name)
}

fn with_identity(mut body: Value, store_id: &str, revision: u64) -> Value {
    let object = body.as_object_mut().expect("response is an object");
    object.insert("ok".into(), true.into());
    object.insert("store_id".into(), store_id.into());
    object.insert("revision".into(), revision.into());
    body
}

fn find(state: &State, id: u64) -> Result<usize, Error> {
    state
        .items
        .iter()
        .position(|i| i.id == id)
        .ok_or_else(|| err("not_found", "That reminder or timer is no longer active."))
}
/// [`find`] for a line that may see only its own ([`Asker::may_see`]): one
/// it may not see is not found, never named as someone else's.
fn find_for(state: &State, id: u64, asker: Option<&Asker>) -> Result<usize, Error> {
    let index = find(state, id)?;
    if !visible(asker, &state.items[index]) {
        return Err(err(
            "not_found",
            "That reminder or timer is no longer active.",
        ));
    }
    Ok(index)
}
/// The one-time item `id` said within [`SAID_SNOOZABLE_MS`] of `now`, that
/// `asker`'s line may see, taken from the said record to be snoozed or
/// cancelled (C68). None while an item `id` is still set, or once its
/// window has passed: a "snooze it" then changes nothing.
fn take_said(
    state: &mut State,
    id: u64,
    asker: Option<&Asker>,
    now: &ClockSample,
) -> Option<Box<Item>> {
    if state.items.iter().any(|i| i.id == id) {
        return None;
    }
    let at = state
        .said
        .iter()
        .rposition(|s| s.id == id && s.again_at(now) && s.visible(asker))?;
    state.said[at].again.take()
}
/// Says beside an answer that the time of day isn't known: its clock times are guesses.
fn says_no_clock(body: &mut Value, now: &ClockSample) {
    if !now.wall_trusted {
        body["wall_trusted"] = json!(false);
    }
}

fn find_pending(state: &State, id: u64, delivery: u64) -> Result<usize, Error> {
    let index = find(state, id)?;
    let item = &state.items[index];
    if item.delivery != delivery || item.pending.is_none() {
        return Err(err(
            "stale_delivery",
            "That exact delivery is not pending; read the current item.",
        ));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_up_call_keeps_its_purpose_across_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("store");
        let mut at = ClockSample {
            unix_ms: 1_791_964_800_000,
            boot_ms: 1_000,
            boot_id: "test-boot".into(),
            wall_trusted: true,
        };
        let open = |at: &ClockSample| {
            Engine::open(Store::open(&path).unwrap(), "Etc/UTC", at, &"ab".repeat(16)).unwrap()
        };
        let mut engine = open(&at);
        for wake in [false, true] {
            let guard = Guard {
                store_id: engine.store_id().into(),
                revision: engine.revision(),
                request_id: format!("call-{wake}"),
            };
            let request = Request::Set {
                wake,
                guard,
                text: "Seven".into(),
                when: When::After { seconds: 60 },
                person: None,
            };
            let saved = serde_json::to_value(&request).unwrap();
            assert_eq!(saved.get("wake").is_some(), wake);
            engine.answer(request, &at).unwrap();
        }
        drop(engine);
        at.boot_ms += 60_000;
        at.unix_ms += 60_000;
        let mut engine = open(&at);
        let pending = Request::List {
            after_id: 0,
            limit: 8,
            pending_only: true,
        };
        let ledger = engine.answer(pending.clone(), &at).unwrap();
        let refresh = engine.read_for(pending, &at, true).unwrap();
        for (id, wake) in [(1, false), (2, true)] {
            let index = (id - 1) as usize;
            assert!(ledger["items"][index].get("wake").is_none());
            assert_eq!(refresh["items"][index]["wake"] == true, wake, "{refresh}");
            let get = Request::Get { id };
            assert!(
                engine.answer(get.clone(), &at).unwrap()["item"]
                    .get("wake")
                    .is_none()
            );
            let item = engine.read_for(get, &at, true).unwrap();
            assert_eq!(item["item"]["wake"] == true, wake, "{item}");
        }
        // The bus says it of the one that is due, for whoever keeps the lamp low at night (contract 0.534).
        for wake in [false, true] {
            let stamp = ClockStamp {
                clock_id: "test-boot".into(),
                sequence: 1,
                at_us: 61_000_000,
            };
            let due = engine.due(&at, stamp, true).oldest.unwrap();
            assert_eq!(due.wake, wake, "{due:?}");
            let guard = Guard {
                store_id: engine.state.store_id.clone(),
                revision: engine.state.revision,
                request_id: format!("over-{wake}"),
            };
            let cancel = Request::Cancel {
                guard,
                id: due.id,
                asker: None,
            };
            engine.answer(cancel, &at).unwrap();
        }
    }

    #[test]
    fn the_setter_follows_the_occurrence_on_the_lamp_only() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("store")).unwrap();
        let mut at = ClockSample {
            unix_ms: 1_791_964_800_000,
            boot_ms: 1_000,
            boot_id: "test-boot".into(),
            wall_trusted: true,
        };
        let mut engine = Engine::open(store, "Etc/UTC", &at, &"ab".repeat(16)).unwrap();
        let person = "p-0123456789abcdef";
        let guard = Guard {
            store_id: engine.store_id().into(),
            revision: engine.revision(),
            request_id: "tea".into(),
        };
        engine
            .answer(
                Request::Set {
                    wake: false,
                    guard,
                    text: "Tea".into(),
                    when: When::After { seconds: 60 },
                    person: Some(person.into()),
                },
                &at,
            )
            .unwrap();
        assert_eq!(engine.next().items[0].person.as_deref(), Some(person));
        let get = Request::Get { id: 1 };
        // Ten seconds before it is due the talk has it worded, and has to know whose it is.
        at.boot_ms += 50_000;
        at.unix_ms += 50_000;
        let raw = engine.answer(get.clone(), &at).unwrap();
        assert!(!raw.to_string().contains(person));
        let ahead = engine.read_for(get.clone(), &at, true).unwrap();
        assert_eq!(ahead["item"]["person"], person);
        at.boot_ms += 10_000;
        at.unix_ms += 10_000;
        let pending = Request::List {
            after_id: 0,
            limit: 8,
            pending_only: true,
        };
        for (ask, path) in [(get, "/item/person"), (pending, "/items/0/person")] {
            let raw = engine.answer(ask.clone(), &at).unwrap();
            assert!(!raw.to_string().contains(person));
            let talk = engine.read_for(ask, &at, true).unwrap();
            assert_eq!(talk.pointer(path).and_then(Value::as_str), Some(person));
        }
        let stamp = ClockStamp {
            clock_id: "test-boot".into(),
            sequence: 1,
            at_us: 61_000_000,
        };
        let due = engine.due(&at, stamp, true);
        assert_eq!(due.pending, 1);
        assert_eq!(json!(due)["oldest"]["words"]["person"], person);
        let raw = serde_json::to_vec(&due).unwrap();
        let public = pai_msgs::leaving_the_lamp(ScheduleDue::TOPIC, &raw);
        assert!(!std::str::from_utf8(&public).unwrap().contains(person));
    }
}
