//! Metadata for the Schedule owner's durable due queue. A bus value is neither
//! a durable delivery record nor permission to speak; the owner serves the
//! exact notice over its private socket and records completion there.
use crate::{ClockStamp, Invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Pending notices and schedules waiting for a usable clock share this bound.
pub const SCHEDULE_MAX_ITEMS: u32 = 128;
/// Last millisecond of 9999-12-31 UTC.
pub const SCHEDULE_MAX_UNIX_MS: i64 = 253_402_300_799_999;

/// Who a voice line is, for whose reminders it hears and may change
/// (Reviewer-three's after-merge P2 on #4527, the first builder's (a)): a
/// reminder set by a person is theirs alone; one set with nobody sure (before
/// this, or by an unknown face or the room) is the room's, heard and changed
/// on every line (the first builder on #4710, 3 Nov 10:09: a guest, or an
/// owner whose face never matches, set one and could not stop it). A request
/// without one, the app's and the due reminder's own reads, sees every item,
/// as before.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScheduleAsker {
    /// The line's memory person id (`p-` and 16 hex digits), when its
    /// reads are a person's: `None` is the room's.
    #[serde(default)]
    pub person: Option<String>,
    /// The line is the owner's own.
    #[serde(default)]
    pub owner: bool,
}

impl ScheduleAsker {
    /// Whether this line hears of, and may change, a reminder `set_by`: a
    /// person's only on their own line, the room's (set by no one) on all.
    pub fn may_see(&self, set_by: Option<&str>) -> bool {
        set_by.is_none_or(|person| self.person.as_deref() == Some(person))
    }
}

/// Whose timers and reminders an ask hears and changes, and who one it sets is kept as: beside a call
/// on `schedule/call`, and beside an ask of `act/ask` ([`crate::ActRequest::caller`]). An ask without
/// one is nobody's: it hears and changes only the room's (set by no one, the first builder on #4710,
/// 3 Nov 10:09), and what it sets is the room's.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScheduleCaller {
    #[serde(default)]
    pub asker: ScheduleAsker,
    /// The memory person id a keep in this line would be written for; none
    /// when nobody is sure.
    #[serde(default)]
    pub setter: Option<String>,
    /// The owner's app and the voice in a private room (`PAI_PRIVATE_ROOM`) can
    /// see and change every item. New items still keep their `setter`. Only
    /// items without a setter belong to the room (contract 0.189).
    #[serde(default)]
    pub everyone: bool,
}

impl ScheduleCaller {
    pub fn check(&self) -> Result<(), Invalid> {
        for person in [&self.asker.person, &self.setter].into_iter().flatten() {
            if !crate::known::is_person_id(person) {
                return Err(Invalid("a caller is one of memory's person ids".into()));
            }
        }
        Ok(())
    }
}

/// The part of a label that adds to the spoken kind. A caller may supply the
/// kind itself as the required text. Keep the stored label intact.
pub fn ring_label<'a>(kind: &str, text: &'a str) -> Option<&'a str> {
    let label = text.trim();
    (!label.is_empty() && !label.eq_ignore_ascii_case(kind)).then_some(label)
}

/// What is said of a due `kind` ("timer", or else a reminder) with no model to word it: how it begins, which the
/// voice has kept as sound, and what it was for.
pub fn ring_words(kind: &str, text: &str) -> String {
    let begins = match kind {
        "timer" => crate::RING_TIMER_DONE,
        _ => crate::RING_REMINDER_DUE,
    };
    match ring_label(kind, text) {
        Some(label) => format!("{begins} {label}"),
        None => begins.to_owned(),
    }
}

/// The words of a spoken occurrence. Only on the lamp, with the audience of schedule/next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleWords {
    pub kind: ScheduledKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

impl ScheduleWords {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.kind == ScheduledKind::Skill
            || self.text.trim().is_empty()
            || self.text.len() > 300
            || self.text.chars().any(char::is_control)
            || !self
                .person
                .as_deref()
                .is_none_or(crate::known::is_person_id)
        {
            return crate::invalid("invalid spoken reminder or timer".into());
        }
        Ok(())
    }
}

/// A delivery the voice acknowledged, oldest first in the list. Contract 0.430.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleTold {
    pub id: u64,
    pub delivery: u64,
    pub words: ScheduleWords,
    pub said_unix_ms: i64,
    /// The sound alone finished the timer, and no words were spoken: from a build before contract 0.538. Since then a timer that only rang is still due.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ring_only: bool,
}

impl ScheduleTold {
    pub fn check_list(list: &[Self]) -> Result<(), Invalid> {
        if list.len() > ScheduleNext::MOST {
            return crate::invalid("too many spoken deliveries".into());
        }
        for (i, one) in list.iter().enumerate() {
            one.words.check()?;
            if (one.ring_only && one.words.kind != ScheduledKind::Timer)
                || one.id == 0
                || one.delivery == 0
                || !(0..=SCHEDULE_MAX_UNIX_MS).contains(&one.said_unix_ms)
                || list[..i]
                    .iter()
                    .any(|earlier| earlier.id == one.id && earlier.delivery == one.delivery)
            {
                return crate::invalid("invalid spoken delivery".into());
            }
        }
        Ok(())
    }
}

/// One pending occurrence, without the person's reminder text. On the lamp
/// alone the oldest spoken one also carries its words. The store keeps
/// this identity until an explicit durable acknowledgement, cancellation, or
/// snooze. Renewing a bus heartbeat does not create another delivery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleNotice {
    pub id: u64,
    pub delivery: u64,
    /// Scheduled instant, in milliseconds since 1970 UTC, through year 9999.
    pub due_unix_ms: i64,
    /// Current known lateness in milliseconds; absent when the clock cannot
    /// establish it. Absence must not be interpreted as zero lateness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_by_ms: Option<u64>,
    pub late: bool,
    /// On the lamp only, for the oldest spoken notice. Absent on older publishers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<ScheduleWords>,
    /// On the lamp only: it sounded during a call, and its words wait for the talk (contract 0.511).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rang: bool,
    /// On the lamp only: a wake-up call somebody set. It sounds as loud as they have the lamp by day, in their quiet night
    /// too (contract 0.534).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wake: bool,
}

impl ScheduleNotice {
    pub fn check(&self) -> Result<(), Invalid> {
        if let Some(words) = &self.words {
            words.check()?;
        }
        if self.id == 0 || self.delivery == 0 {
            return Err(Invalid("schedule id and delivery must be positive".into()));
        }
        if !(0..=SCHEDULE_MAX_UNIX_MS).contains(&self.due_unix_ms) {
            return Err(Invalid(
                "schedule due_unix_ms must be within years 1970 through 9999".into(),
            ));
        }
        Ok(())
    }
}

/// The oldest actionable notice from the Schedule owner's persistent queue.
/// Consumers validate freshness, host boot, publisher identity and ordering,
/// then retrieve this exact store/id/delivery from the private socket before
/// considering speech. Only confirmed completion may be acknowledged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleDue {
    pub stamp: ClockStamp,
    /// Persistent store identity: exactly 32 lowercase hexadecimal characters.
    pub store_id: String,
    pub revision: u64,
    /// False in shadow mode: retained metadata cannot authorize an action.
    pub enabled: bool,
    /// Whether the Schedule owner can currently serve due work, not whether
    /// Voice can speak or retain a person's input.
    pub ready: bool,
    pub pending: u32,
    pub waiting_for_clock: u32,
    /// Present exactly when enabled, ready and pending is positive. Disabled
    /// or unavailable owners may still report counts but offer no notice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest: Option<ScheduleNotice>,
    /// On the lamp only. Recent spoken deliveries, including those of a series.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<ScheduleTold>,
    /// First agent skill awaiting a start, independent of the spoken queue.
    /// The skill and the person's words stay on the private service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<ScheduleNotice>,
    /// What the talk is to do itself, as a person asked it to at that time (contract 0.382), the first
    /// due first. All of it, since one that was missed waits until whoever asked is there, and the next
    /// is due all the same. It isn't in `pending`: what is only to be said doesn't wait for it either.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yours: Vec<ScheduleNotice>,
    /// A page came due while off. Only the talker can read its name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missed_skill: bool,
}

impl ScheduleDue {
    pub const TYPE: &str = "pai_msgs/ScheduleDue";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "schedule/due";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Duration::from_secs(1))
            .lasting(Duration::from_secs(3))
    }

    /// How the id of every ask begins that tells the oldest one, whichever program asks: so each finds the
    /// other's, and its end.
    pub fn asks_begin(&self) -> Option<String> {
        let notice = self
            .oldest
            .as_ref()
            .filter(|_| self.enabled && self.ready)?;
        let store = self.store_id.get(..8)?;
        Some(format!("due-{store}-{}-{}-", notice.id, notice.delivery))
    }

    /// Structural validation only. The receiver must independently validate
    /// current clock/boot, message age and monotonic publisher ordering.
    pub fn check(&self) -> Result<(), Invalid> {
        self.stamp.check()?;
        if self.store_id.len() != 32
            || !self
                .store_id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(Invalid(
                "schedule store_id must be 32 lowercase hexadecimal characters".into(),
            ));
        }
        if self.pending > SCHEDULE_MAX_ITEMS
            || self.waiting_for_clock > SCHEDULE_MAX_ITEMS
            || self.pending + self.waiting_for_clock > SCHEDULE_MAX_ITEMS
        {
            return Err(Invalid(
                "schedule pending and waiting_for_clock must total at most 128".into(),
            ));
        }
        if self.oldest.is_some() != (self.pending > 0 && self.enabled && self.ready) {
            return Err(Invalid(
                "schedule oldest requires enabled, ready and positive pending, and is required then"
                    .into(),
            ));
        }
        if !(self.yours.is_empty() || self.enabled && self.ready) {
            return Err(Invalid("what the talk does needs a ready schedule".into()));
        }
        if self.missed_skill && !(self.enabled && self.ready) {
            return Err(Invalid("a missed skill needs a ready schedule".into()));
        }
        ScheduleTold::check_list(&self.told)?;
        if !(self.told.is_empty() || self.enabled && self.ready)
            || self
                .skill
                .iter()
                .chain(&self.yours)
                .any(|n| n.words.is_some())
        {
            return crate::invalid("spoken deliveries need a ready speech queue".into());
        }
        if let Some(work) = &self.skill {
            if !self.enabled
                || !self.ready
                || self.oldest.as_ref().is_some_and(|n| n.id == work.id)
                || self.pending + self.waiting_for_clock >= SCHEDULE_MAX_ITEMS
            {
                return Err(Invalid(
                    "schedule skill needs its own ready delivery".into(),
                ));
            }
            work.check()?;
        }
        if let Some(notice) = &self.oldest {
            notice.check()?;
        }
        Ok(())
    }
}

/// What the person wants at the given time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledKind {
    Timer,
    Reminder,
    Skill,
}

/// A timer, reminder or skill still to come (contracts 0.189 and 0.329).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledItem {
    /// The number a change or a cancel names it by.
    pub id: u64,
    pub kind: ScheduledKind,
    /// The person's own words for a timer or reminder, or the name of a scheduled skill.
    pub text: String,
    /// Memory's id of who set it ([`crate::known::is_person_id`]). Absent when nobody could tell:
    /// it is everyone's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// When a timer was first set, if a change replaced it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_set_unix_ms: Option<i64>,
    /// When this item was set, including a replacement.
    pub set_unix_ms: i64,
    /// When it comes next, a snooze counted.
    pub due_unix_ms: i64,
    /// The same on the lamp's own wall clock and calendar: `2026-12-25T15:00`.
    pub due_local: String,
    /// Occurrences left out in the series' own calendar, including any
    /// specific time. Older builds have no exceptions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
    /// It comes again after that.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// The talk does it then, itself (contract 0.382): `text` is what they asked it to do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yours: bool,
}

/// Timers, reminders and skills still to come, the soonest first. One that is due is
/// [`ScheduleDue`]'s. It holds people's words, so it stays on the lamp
/// ([`crate::STAYS_ON_THE_LAMP`]) and no skill reads it. An empty list says that none is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleNext {
    pub items: Vec<ScheduledItem>,
    /// How many more there are, later than these.
    pub more: u32,
}

impl ScheduleNext {
    pub const TYPE: &str = "pai_msgs/ScheduleNext";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "schedule/next";
    /// As many as any list of the view holds.
    pub const MOST: usize = crate::WorldSelf::LIST_MOST;
    /// How often it is said, and how long each is good for, as [`ScheduleDue`]'s.
    pub const EVERY: Duration = Duration::from_secs(1);
    pub const LASTS: Duration = Duration::from_secs(3);

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.items.len() > Self::MOST {
            return crate::invalid(format!("schedule/next: at most {} items", Self::MOST));
        }
        for item in &self.items {
            let person = item.person.as_deref();
            if item.id == 0
                || !(0..=SCHEDULE_MAX_UNIX_MS).contains(&item.due_unix_ms)
                || !person.is_none_or(crate::known::is_person_id)
            {
                return crate::invalid("schedule/next: an item's id, time or person".into());
            }
        }
        Ok(())
    }
}

/// Optional Schedule topics, separate from the original seventeen topics.
pub fn schedule_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (ScheduleDue::TOPIC, ScheduleDue::declaration()),
        (ScheduleNext::TOPIC, ScheduleNext::declaration()),
    ]
}
