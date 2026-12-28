//! One bounded JSON request and response per connection. Mutation guards belong
//! to the local caller, never to the language model.
use crate::time::When;
pub use pai_msgs::ScheduleAsker as Asker;
use serde::{Deserialize, Serialize};

pub const MAX_LINE_BYTES: usize = pai_msgs::Actor::SCHEDULE_CHANGE_MOST;
pub const MAX_REPLY_BYTES: usize = 8192;
pub const DEFAULT_PAGE_SIZE: u16 = 8;
pub const MAX_PAGE_SIZE: u16 = 8;

/// A compare-and-set guard prevents a timed-out or reordered mutation from
/// being performed twice. Reusing the exact most recent mutation returns its
/// original durable receipt; otherwise the caller must read the current state.
// Saved exactly in the delivery ledger's Ack: a new field needs a `delivery::SCHEMA`
// bump, or an older build refuses the whole ledger instead of setting it aside.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    pub store_id: String,
    pub revision: u64,
    pub request_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Status {},
    /// Page times that did not fit. Names stay on the private read path.
    UnscheduledSkills {
        #[serde(default)]
        after: Option<String>,
    },
    List {
        #[serde(default)]
        after_id: u64,
        #[serde(default = "default_page_size")]
        limit: u16,
        #[serde(default)]
        pending_only: bool,
    },
    /// [`Request::List`] with each item's set time, `set_local` and
    /// `set_day` (the person's call, 30 Oct: "when did I set that
    /// reminder?"). A request of its own, so `List`'s items stay exactly
    /// what the delivery ledger reads strictly; an older build refuses it as
    /// `bad_request`, and the caller lists without it.
    ///
    /// With `asker`, only the items that line may see ([`Asker::may_see`]),
    /// and `not_yet_due`, how many of those are set and not yet due, and
    /// `hidden`, how many it may not see (`pending_only`'s filter kept): for
    /// the room's line (no `person`) only, a count and nothing else of them;
    /// 0 on a person's line.
    ///
    /// Its first page (`after_id` 0, not `pending_only`) also has `said`:
    /// the one-time reminders and timers already said that the line may
    /// see, newest first, from the store's said record (29e7, 2 Nov), as
    /// many as fit. Each item also has `set_unix_ms`, and the reply
    /// `now_unix_ms`, the time it was read at.
    ListSet {
        #[serde(default)]
        after_id: u64,
        #[serde(default = "default_page_size")]
        limit: u16,
        #[serde(default)]
        pending_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asker: Option<Asker>,
    },
    Get {
        id: u64,
    },
    /// `person`: who set it, a memory person id; none when nobody is sure.
    Set {
        /// They asked the lamp to wake them. Older callers leave it out.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wake: bool,
        /// They want to be told of something then, whatever way they said when. Left out for a length of time that is only to
        /// be counted, and by older callers: with [`When::After`] that is a timer.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        remind: bool,
        guard: Guard,
        text: String,
        when: When,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
    },
    /// A person's instruction to run a named skill at a time. Only the talker can set it.
    SetSkill {
        guard: Guard,
        skill: String,
        text: String,
        cause: String,
        when: When,
        person: Option<String>,
    },
    /// What the talk is to do itself at a time, as a person asked it to. Only the talker can set it: from
    /// anybody else these words would pass for a person's.
    SetYours {
        guard: Guard,
        text: String,
        when: When,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
    },
    /// Only pai-tasks can collect or acknowledge a due skill.
    GetSkill {
        store_id: String,
        id: u64,
        delivery: u64,
    },
    /// A refused start stays due. Only the first refusal needs telling.
    SkillBlocked {
        store_id: String,
        id: u64,
        delivery: u64,
        why: String,
    },
    SkillNews {
        store_id: String,
        after_id: u64,
    },
    SkillTold {
        store_id: String,
        id: u64,
        delivery: u64,
    },
    AckSkill {
        guard: Guard,
        id: u64,
        delivery: u64,
    },
    /// With `asker`, an item that line may not see is `not_found`.
    Cancel {
        guard: Guard,
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asker: Option<Asker>,
    },
    /// Omit one time or a range of local days without replacing the series.
    Skip {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        restore: bool,
        guard: Guard,
        id: u64,
        day: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        through: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asker: Option<Asker>,
    },
    /// With `asker`, an item that line may not see is `not_found`.
    Snooze {
        guard: Guard,
        id: u64,
        delivery: u64,
        seconds: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asker: Option<Asker>,
    },
    /// Every reminder and timer `person` set, cancelled: their "forget
    /// everything about me", or the app removing them entirely. Their
    /// reminders already said go from the said record too.
    Forget {
        guard: Guard,
        person: String,
    },
    /// Someone answered a line after a reminder said late (29e7, 2 Nov):
    /// each one said late and still waiting for an answer is noticed, and
    /// moves to the said record. Unguarded: noticing twice is noticing once,
    /// and nothing is set, cancelled or said by it. An older build refuses
    /// it as `bad_request`, and its late reminders were never kept.
    Noticed {},
    /// The scheduled sound played without speech. A reminder still owes its words.
    Rung {
        guard: Guard,
        id: u64,
        delivery: u64,
    },
    // Saved exactly in the delivery ledger: a new field needs a `delivery::SCHEMA`
    // bump, or an older build refuses the whole ledger instead of setting it aside.
    Ack {
        guard: Guard,
        id: u64,
        delivery: u64,
    },
}

const fn default_page_size() -> u16 {
    DEFAULT_PAGE_SIZE
}

impl Request {
    pub fn guard(&self) -> Option<&Guard> {
        match self {
            Self::Set { guard, .. }
            | Self::SetSkill { guard, .. }
            | Self::SetYours { guard, .. }
            | Self::AckSkill { guard, .. }
            | Self::Cancel { guard, .. }
            | Self::Skip { guard, .. }
            | Self::Snooze { guard, .. }
            | Self::Forget { guard, .. }
            | Self::Rung { guard, .. }
            | Self::Ack { guard, .. } => Some(guard),
            _ => None,
        }
    }

    /// Whether it only tells what is set.
    pub fn reads(&self) -> bool {
        matches!(
            self.name(),
            "status"
                | "unscheduled_skills"
                | "list"
                | "list_set"
                | "get"
                | "get_skill"
                | "skill_news"
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Status {} => "status",
            Self::UnscheduledSkills { .. } => "unscheduled_skills",
            Self::List { .. } => "list",
            Self::ListSet { .. } => "list_set",
            Self::Get { .. } => "get",
            Self::Set { .. } => "set",
            Self::SetSkill { .. } => "set_skill",
            Self::SetYours { .. } => "set_yours",
            Self::GetSkill { .. } => "get_skill",
            Self::SkillBlocked { .. } => "skill_blocked",
            Self::SkillNews { .. } => "skill_news",
            Self::SkillTold { .. } => "skill_told",
            Self::AckSkill { .. } => "ack_skill",
            Self::Cancel { .. } => "cancel",
            Self::Skip { .. } => "skip",
            Self::Snooze { .. } => "snooze",
            Self::Forget { .. } => "forget",
            Self::Noticed {} => "noticed",
            Self::Rung { .. } => "rung",
            Self::Ack { .. } => "ack",
        }
    }

    pub fn parse(line: &[u8]) -> Result<Self, &'static str> {
        if line.len() > MAX_LINE_BYTES {
            return Err("too_long");
        }
        serde_json::from_slice(line).map_err(|_| "bad_request")
    }
}

pub fn refusal(code: &str, message: &str) -> serde_json::Value {
    serde_json::json!({"ok": false, "error": code, "message": message})
}
