//! pai-choice: the choice (Brain v3, pieces 4 and 5, `docs/brain-v3.md`,
//! `docs/choice.md`), its own program since the owner split it out of
//! pai-policy (20 Dec 2026). What the lamp
//! would start by itself is raised as an impulse (`skills/impulses`), and
//! this one function lets each through at an opening, holds it or drops it.
//!
//! - [`decide`] is the rule: one impulse, the opening `world/state` shows,
//!   and whether something is already under way, give `go`, `wait` or
//!   `dropped` with a short reason. Arithmetic on names, nothing else.
//! - [`Choice`] keeps what each impulse became: a `go` with words asks the
//!   mind (`mind/moment`), one without words asks the skill (`skills/run`).
//!   An owed impulse the mind has not begun within [`MIND_BEGINS_WITHIN_MS`]
//!   is handed back to its skill to be said in its plain words, and it is
//!   kept until a `robot/outcome` says it was said.
//! - [`run`] is the loop on the bus that feeds it.
//!
//! Every decision goes out on `policy/decisions`, so "why did it say that
//! now?" has an answer. No words travel here: ids, names, numbers and
//! states only. The plain words stay with the skill.
//!
//! The shapes are the contract's (`docs/brain-v3-contract.md`), written
//! here until they are in `pai_msgs`.

pub mod clock;
pub mod rules;
pub mod run;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

/// How long the mind has to begin an owed impulse it was handed before its
/// skill says it in plain words: 2 s, so that the plain words begin within
/// 3 s of the go (the first loop's bar, and decision 7's "never past 3").
pub const MIND_BEGINS_WITHIN_MS: u64 = 2_000;
pub const MIND_BEGINS_WITHIN: u64 = MIND_BEGINS_WITHIN_MS * 1_000;
/// The mind's window is one deadline for the choice, the mind and the voice
/// alike (the contract's `mind/moment` row): it counts from the ask as the bus stamped it, less
/// any time the ask waited in the choice's own queue, and the mind's words
/// begin inside it or never (its ask of the voice expires with it). So the
/// plain way never goes on the choice's own clock: only on the mind's answer,
/// which comes by the deadline, or on what an answer lost turns out to be.
/// How long past its deadline the mind's answer is still waited for before
/// it is taken as lost: the mind answers by its deadline, so only a reply
/// lost on the way, or a mind stuck, comes this late.
pub const MIND_ANSWER_GRACE_MS: u64 = 1_500;
/// A lost answer is asked again under the same call id, for this long: the
/// bus gives back the answer it kept, or the one still to come.
pub const MIND_ASK_AGAIN_MS: u64 = 500;
/// How long a begun act may go without its outcome before the impulse is
/// decided again: an outcome is an event and may be lost.
pub const OUTCOME_WITHIN: u64 = 30_000_000;
/// After a refusal or a failure, the soonest the same impulse goes again.
pub const AGAIN_AFTER: u64 = 5_000_000;
/// The longest wait between tries: each refusal or failure doubles the
/// wait from [`AGAIN_AFTER`] up to this, so a muted voice is not asked every
/// 5 s for two hours.
pub const AGAIN_AT_MOST: u64 = 300_000_000;
/// After the mind was not there (no answer by its deadline, or a failed
/// call), how long the choice goes straight to the skills without asking it.
pub const MIND_AWAY_FOR: u64 = 30_000_000;
/// An owed impulse held only because people are talking with each other
/// goes anyway after this long: what a person asked to be told is told.
pub const OWED_WAITS_AT_MOST: u64 = 120_000_000;
/// The acts the choice let through, by their outcome's ask, kept for the
/// notes `pai-learn` says about them (`learn/notes`, at most ten seconds
/// after each act): the newest this many.
pub const ACTS_KEPT: usize = 64;
/// After the person didn't want a skill's own act (`learn/notes` `cut_in` or
/// `left`), its own impulses wait this long...
pub const NOT_WANTED_WAIT: u64 = 600_000_000;
/// ...doubling with each such note after, at most this long.
pub const NOT_WANTED_WAIT_AT_MOST: u64 = 3_600_000_000;

/// How long a skill's own impulses wait after its `times`-th unwanted act in
/// a row: [`NOT_WANTED_WAIT`], doubling, at most [`NOT_WANTED_WAIT_AT_MOST`].
fn not_wanted_wait(times: u32) -> u64 {
    NOT_WANTED_WAIT
        .saturating_mul(1u64 << times.saturating_sub(1).min(16))
        .min(NOT_WANTED_WAIT_AT_MOST)
}

/// The wait after `misses` tries that didn't say it: [`AGAIN_AFTER`],
/// doubling, at most [`AGAIN_AT_MOST`].
fn back_off(misses: u32) -> u64 {
    AGAIN_AFTER
        .saturating_mul(1u64 << misses.min(16))
        .min(AGAIN_AT_MOST)
}

/// `skills/impulses`: every impulse true now, renewed each second.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SkillImpulses {
    pub impulses: Vec<Impulse>,
}

impl SkillImpulses {
    pub const TOPIC: &str = "skills/impulses";
    /// As `pai_msgs::Impulses` names it (contract 0.4).
    pub const TYPE: &str = "pai_msgs/Impulses";
}

/// What kind of impulse: something owed to a person, a moment's act such
/// as the hello, or the lamp's own idea.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Moment,
    Owed,
    Own,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impulse {
    pub id: String,
    pub skill: String,
    pub kind: Kind,
    /// It needs words, so the mind words it.
    pub words: bool,
    /// Whether its skill has plain words to say if the mind is late
    /// (contract 0.3: a bool; the skill keeps the words). Today's string,
    /// the words' framing, is read as true.
    #[serde(default, deserialize_with = "plain_words")]
    pub plain: bool,
    /// The person it is for, as the contract's slot.
    #[serde(default)]
    pub person: Option<u8>,
    pub since_us: u64,
    pub until_us: u64,
    #[serde(default)]
    pub facts: Map<String, Value>,
}

/// `plain` as a bool (contract 0.3), or as the string the first draft
/// carried: any words there are plain words to say.
fn plain_words<'de, D: serde::Deserializer<'de>>(given: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(given)? {
        Value::Bool(plain) => plain,
        Value::String(text) => !text.is_empty(),
        _ => false,
    })
}

/// Whether the person is open to a word, as `world/state`'s `open` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Open {
    Away,
    Busy,
    Settled,
    Arrived,
    Paused,
    ToMe,
}

impl Open {
    pub fn name(self) -> &'static str {
        match self {
            Open::Away => "away",
            Open::Busy => "busy",
            Open::Settled => "settled",
            Open::Arrived => "arrived",
            Open::Paused => "paused",
            Open::ToMe => "to_me",
        }
    }
}

/// The moment as the choice reads it from `world/state`, and the gate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opening {
    /// None until a `world/state` came.
    pub open: Option<Open>,
    /// What the world view holds, by scope and why (`hold[]`, and the
    /// voice's mute and the slide as a hold on speaking). Each holds its own
    /// scope only, and never what is owed to a person.
    pub holds: Vec<(String, String)>,
    /// What `pai-gate` says (`gate/senses`, `gate/hold`).
    pub gate: Gate,
    /// The people's kept rules about speaking first (`memory/rules`,
    /// `crate::rules`) hold the hello now, or the lamp's own ideas. Never a
    /// reminder a person set.
    pub rule_holds_hello: bool,
    pub rule_holds_own: bool,
}

/// The gate as the choice reads it (contract 0.2: the gate starts shut).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// `gate/senses`' `open`: None until it is heard (or once it is stale
    /// with `gate/hold`), which holds everything, as a shut gate does.
    pub senses_open: Option<bool>,
    /// `gate/hold`'s scopes: none when nothing is held.
    pub hold: Vec<String>,
}

impl Gate {
    /// Open, holding nothing.
    pub fn open() -> Self {
        Gate {
            senses_open: Some(true),
            hold: Vec::new(),
        }
    }
}

impl Opening {
    /// Read from `world/state` as JSON. `open` and `hold[]` are the grown
    /// world view's; a world view from before them is read from the fields
    /// it has (people in view, talking, the conversation, mute, slide).
    pub fn from_world(world: &Value) -> Opening {
        let open = world["open"]
            .as_str()
            .and_then(|name| serde_json::from_value(Value::from(name)).ok())
            .or_else(|| {
                let in_view = world["people_in_view"].as_u64()?;
                let talking = world["someone_talking"].as_bool().unwrap_or(false);
                let to_lamp = world["talking_to"] == "lamp"
                    || world["conversation_open"].as_bool().unwrap_or(false);
                Some(if to_lamp {
                    Open::ToMe
                } else if talking {
                    Open::Busy
                } else if in_view == 0 {
                    Open::Away
                } else {
                    Open::Settled
                })
            });
        let mut holds: Vec<(String, String)> = world["hold"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|hold| {
                let scope = hold["scope"].as_str().unwrap_or("all").to_owned();
                let why = hold["why"].as_str().unwrap_or("hold").to_owned();
                (scope, why)
            })
            .collect();
        if world["muted"] == true {
            holds.push(("speak".into(), "muted".into()));
        }
        if world["privacy"] == "closed" {
            holds.push(("speak".into(), "slide_closed".into()));
        }
        Opening {
            open,
            holds,
            ..Opening::default()
        }
    }

    /// The opening as the contract names it. With no world view nobody is
    /// seen: `away` (the decision's why says `no_world`).
    fn name(&self) -> &'static str {
        self.open.map_or("away", Open::name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Go,
    Wait,
    Dropped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum To {
    Skill,
    Mind,
}

/// The rule, for one impulse: `busy` is whether another act of the
/// choice's is under way, `waited_us` how long this one has waited.
pub fn decide(
    impulse: &Impulse,
    opening: &Opening,
    busy: bool,
    now_us: u64,
) -> (Verdict, &'static str) {
    use Verdict::*;
    if impulse.until_us <= now_us {
        return (Dropped, "expired");
    }
    let owed = impulse.kind == Kind::Owed;
    // What a person asked for always passes the holds: a hold holds its own
    // scope, and the gate holds the lamp's own acts (its doc: "never a
    // person's ask or something owed"). The voice keeps its own mute and
    // slide for a reminder, as it always has.
    if !owed {
        // The gate starts shut: nothing of the lamp's own goes before it is
        // heard. Shut senses hold what needs words.
        match opening.gate.senses_open {
            None => return (Wait, "gate_unheard"),
            Some(false) if impulse.words => return (Wait, "senses_shut"),
            _ => {}
        }
        if holds(opening.gate.hold.iter(), impulse) {
            return (Wait, "gate_holds");
        }
        if holds(opening.holds.iter().map(|(scope, _)| scope), impulse) {
            return (Wait, "held");
        }
        let ruled = match impulse.kind {
            Kind::Moment => opening.rule_holds_hello,
            _ => opening.rule_holds_own,
        };
        if ruled {
            return (Wait, "kept_rule");
        }
    }
    let Some(open) = opening.open else {
        // No world view: something owed still goes (the voice judges its
        // moment), the lamp's own waits.
        return if owed {
            if busy {
                (Wait, "one_at_a_time")
            } else {
                (Go, "owed")
            }
        } else {
            (Wait, "no_world")
        };
    };
    let waited = now_us.saturating_sub(impulse.since_us);
    let verdict = match (impulse.kind, open) {
        // The hello: when they come and sit down, never into talk, and
        // gone with them.
        (Kind::Moment, Open::Away) => (Dropped, "left"),
        (Kind::Moment, Open::Arrived | Open::Settled) => (Go, "open"),
        (Kind::Moment, Open::Paused) => (Wait, "pausing"),
        (Kind::Moment, Open::Busy | Open::ToMe) => (Wait, "talking"),
        // What a person asked for: at any quiet, never over them talking
        // to the lamp, and over others' talk only once it has waited long.
        (Kind::Owed, Open::ToMe) => (Wait, "talking_to_lamp"),
        (Kind::Owed, Open::Busy) if waited >= OWED_WAITS_AT_MOST => (Go, "waited_long"),
        (Kind::Owed, Open::Busy) => (Wait, "talking"),
        (Kind::Owed, Open::Away) => (Go, "owed"),
        (Kind::Owed, Open::Arrived | Open::Settled | Open::Paused) => (Go, "open"),
        // The lamp's own idea: only to someone settled at the desk.
        (Kind::Own, Open::Arrived | Open::Settled) => (Go, "open"),
        (Kind::Own, Open::Away) => (Wait, "nobody"),
        (Kind::Own, Open::Paused) => (Wait, "pausing"),
        (Kind::Own, Open::Busy | Open::ToMe) => (Wait, "talking"),
    };
    if verdict.0 == Go && busy {
        return (Wait, "one_at_a_time");
    }
    verdict
}

/// Whether a hold of these scopes holds `impulse`, by the contract's "What
/// a hold holds" (0.9): asked of `pai_msgs::GateHold::holds`, never weighed
/// here. The impulse is the act [`act_of`] says.
fn holds<'a>(scopes: impl Iterator<Item = &'a String>, impulse: &Impulse) -> bool {
    let (act, output) = act_of(impulse);
    pai_msgs::GateHold {
        scopes: scopes.cloned().collect(),
        why: None,
    }
    .holds(act, output)
}

/// What a hold sees of an impulse: something owed is `Owed` (never held);
/// the lamp's own and the hello are `Own`. Its output is `speak` when it has
/// words, and a move when it has none (music sway, a seen reaction's turn,
/// the mood's lean and stretch): its skill's own light and moves beside the
/// words each obey `gate/hold` at their actor.
fn act_of(impulse: &Impulse) -> (pai_msgs::ActFor, pai_msgs::Output) {
    let act = match impulse.kind {
        Kind::Owed => pai_msgs::ActFor::Owed,
        Kind::Own | Kind::Moment => pai_msgs::ActFor::Own,
    };
    let output = if impulse.words {
        pai_msgs::Output::Speak
    } else {
        pai_msgs::Output::Move
    };
    (act, output)
}

/// One thing the choice decided, on `policy/decisions`. It is today's
/// `pai_msgs/Decision` (the topic's one type, which the bus holds to), with
/// the contract's fields added: `about` is `impulse` and `choice` the
/// verdict, so a reader of today's decisions passes it over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoiceDecision {
    pub about: String,
    pub choice: String,
    pub probability: f32,
    pub answers: BTreeMap<String, f32>,
    pub by: String,
    pub took_ms: u32,
    pub shadow: bool,
    pub impulse: String,
    pub verdict: Verdict,
    pub why: String,
    /// Where a go goes: only for a go, and always for one
    /// (`pai_msgs::ImpulseDecision::check`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<To>,
    pub opening: String,
    /// How long the go's taker has: only for a go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
    /// The impulse's skill, so the why tool needs nothing else to name it.
    pub skill: String,
}

/// How long a skill has to take a go: `skills/run`'s answer.
pub const SKILL_TAKES_WITHIN_MS: u64 = 2_000;

impl ChoiceDecision {
    pub const TOPIC: &str = "policy/decisions";
    pub const TYPE: &str = "pai_msgs/Decision";
    pub const ABOUT: &str = "impulse";

    fn new(
        impulse: &Impulse,
        verdict: Verdict,
        why: &str,
        to: Option<To>,
        opening: &Opening,
    ) -> Self {
        let choice = match verdict {
            Verdict::Go => "go",
            Verdict::Wait => "wait",
            Verdict::Dropped => "dropped",
        };
        ChoiceDecision {
            about: Self::ABOUT.into(),
            choice: choice.into(),
            probability: if verdict == Verdict::Go { 1.0 } else { 0.0 },
            answers: BTreeMap::new(),
            by: "rule".into(),
            took_ms: 0,
            shadow: false,
            impulse: impulse.id.clone(),
            verdict,
            why: why.into(),
            to,
            opening: opening.name().into(),
            deadline_ms: to.map(|to| match to {
                To::Mind => MIND_BEGINS_WITHIN_MS,
                To::Skill => SKILL_TAKES_WITHIN_MS,
            }),
            skill: impulse.skill.clone(),
        }
    }
}

/// `robot/outcome`, as far as the choice reads it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RobotOutcome {
    pub ask: String,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub what: String,
    pub outcome: String,
    #[serde(default)]
    pub why: Option<String>,
}

impl RobotOutcome {
    pub const TOPIC: &str = "robot/outcome";

    /// Whether it was something said: a voice line, or a skill's say. Only
    /// that discharges what is owed in words; a nod never does.
    pub fn spoken(&self) -> bool {
        self.who == "voice" || self.what == "say" || self.ask.starts_with("voice-")
    }
}

/// The voice's line kinds, as the world view names their acts.
const VOICE_ACTS: [&str; 4] = ["exact", "cached", "recording", "reply"];

/// The acts the kept world view says were done (`world/state`'s
/// `self.last[]{ask, cause, act, outcome, why}`, contract 0.1), as
/// outcomes. Only those that were done: a cut or a failure stays in that
/// list after the impulse has gone again, so only the event says it.
pub fn said_in_world(world: &Value) -> Vec<RobotOutcome> {
    world["self"]["last"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|last| last["outcome"] == "did")
        .filter_map(|last| {
            let ask = last["ask"].as_str()?.to_owned();
            let act = last["act"].as_str().unwrap_or_default();
            let voice = ask.starts_with("voice-") || VOICE_ACTS.contains(&act);
            Some(RobotOutcome {
                ask,
                cause: last["cause"].as_str().map(str::to_owned),
                who: if voice { "voice".into() } else { String::new() },
                what: act.to_owned(),
                outcome: "did".into(),
                why: None,
            })
        })
        .collect()
}

/// What the choice asks of the bus.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Decided(ChoiceDecision),
    /// `mind/moment`: these impulses, at this opening, begun within the
    /// deadline or not at all.
    AskMind {
        impulses: Vec<String>,
        opening: String,
        deadline_ms: u64,
    },
    /// `skills/run`: this impulse's run, or its plain words.
    RunSkill {
        skill: String,
        impulse: String,
        plain: bool,
    },
}

/// Where one impulse is.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Waiting { again_at: u64 },
    AtMind { asked: u64, begun: bool },
    AtSkill { asked: u64 },
    Said,
    Dropped,
}

#[derive(Clone, Debug)]
struct Track {
    impulse: Impulse,
    phase: Phase,
    /// The last wait or drop told, so a wait is told once, not each second.
    told: Option<(Verdict, &'static str)>,
    /// The other impulses the mind took in the same moment: one decision
    /// words them all, so its words said end them all.
    moment: Vec<String>,
    /// It went, and the mind left it to its skill, which waited its turn:
    /// its next turn goes to the skill.
    to_skill: bool,
    /// In the newest set its skill raised.
    raised: bool,
    /// Its `go` was told: a later try is no second `go` (the acceptance's
    /// one-go; the skill's ask names the impulse as its cause).
    went: bool,
    /// Tries that ended without it said, for the wait before the next.
    misses: u32,
    /// Its plain way was tried: a moment's is tried once (contract 0.8).
    plain_tried: bool,
    /// It was asked of the mind: one impulse is asked of the mind once at
    /// most, whatever waits come between (the 14:20 double hello on
    /// build 12, #11876).
    mind_asked: bool,
    /// The mind took it (or may have begun its words, its answer lost):
    /// not said, its moment has passed, and nothing tries it again.
    mind_took: bool,
}

impl Track {
    fn new(impulse: Impulse) -> Self {
        Track {
            impulse,
            phase: Phase::Waiting { again_at: 0 },
            told: None,
            moment: Vec::new(),
            to_skill: false,
            raised: true,
            went: false,
            misses: 0,
            plain_tried: false,
            mind_asked: false,
            mind_took: false,
        }
    }

    /// Back to waiting after a try that didn't say it, the wait doubling. A
    /// moment whose plain way was tried is over instead (contract 0.8: once).
    fn missed(&mut self, now_us: u64) {
        if self.impulse.kind == Kind::Moment && self.plain_tried {
            self.phase = Phase::Dropped;
            self.told = Some((Verdict::Dropped, "plain_once"));
            return;
        }
        // The mind took it and its words weren't said (cut, refused, no
        // outcome): its moment has passed. Asked again, or run plain, it
        // would be said twice. Never what is owed: it stays until said, and
        // the mind never takes it.
        if self.mind_took && self.impulse.kind != Kind::Owed {
            self.phase = Phase::Dropped;
            self.told = Some((Verdict::Dropped, "mind_once"));
            return;
        }
        let wait = back_off(self.misses);
        self.misses += 1;
        self.phase = Phase::Waiting {
            again_at: now_us + wait,
        };
        self.told = None;
    }

    /// It has a plain way its skill can take (contract 0.8: an owed
    /// impulse, or a moment that has one, such as the hello).
    fn has_plain(&self) -> bool {
        self.impulse.plain && matches!(self.impulse.kind, Kind::Owed | Kind::Moment)
    }
}

/// The choice's state: every impulse it was shown, what each became, and
/// the opening.
#[derive(Debug, Default)]
pub struct Choice {
    tracks: BTreeMap<String, Track>,
    opening: Opening,
    /// Ids it was told of, said or dropped, kept a while after the skill
    /// stops raising them so a late renewal is not taken anew.
    done: HashMap<String, u64>,
    /// The mind's decisions on a moment, by their id: the impulse each was
    /// for, so the voice's outcome of its words (whose cause is the
    /// decision) is matched to it.
    decided: HashMap<String, String>,
    /// Until when the mind is taken to be away.
    mind_away_until: u64,
    /// When each person was last greeted: the hello once an hour to each
    /// person, as the old gate held it (`hello.rs`).
    hellos: HashMap<u8, u64>,
    /// The acts it let through that ended, newest last: each outcome's ask,
    /// the impulse, the skill and the kind, for `learn/notes`
    /// ([`Choice::note`]).
    acted: std::collections::VecDeque<(String, String, String, Kind)>,
    /// Each skill whose own acts the person didn't want lately (`cut_in` or
    /// `left`, in a row, until one is welcome with `went_on`): how many, and
    /// until when its own impulses wait.
    careful: HashMap<String, (u32, u64)>,
}

/// One hello an hour to each person.
pub const HELLO_EVERY: u64 = 3_600_000_000;

impl Choice {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn opening(&self) -> &Opening {
        &self.opening
    }

    /// The impulses as the skill renews them: new ones are taken, one no
    /// longer raised is forgotten (its skill let it go).
    pub fn impulses(&mut self, now_us: u64, impulses: &SkillImpulses) {
        // One its skill no longer raises is let go, unless its act is under
        // way: a gap in renewals (a skills restart, a stale topic) never
        // makes a second go for it; its outcome ends it.
        self.tracks.retain(|id, track| {
            track.raised = impulses.impulses.iter().any(|impulse| &impulse.id == id);
            track.raised || matches!(track.phase, Phase::AtMind { .. } | Phase::AtSkill { .. })
        });
        for impulse in &impulses.impulses {
            if self.done.contains_key(&impulse.id) {
                continue;
            }
            match self.tracks.get_mut(&impulse.id) {
                Some(track) => track.impulse = impulse.clone(),
                None => {
                    self.tracks
                        .insert(impulse.id.clone(), Track::new(impulse.clone()));
                }
            }
        }
        // Forget the finished ones an hour on.
        self.done
            .retain(|_, at| now_us.saturating_sub(*at) < 3_600_000_000);
    }

    pub fn world(&mut self, opening: Opening) {
        let gate = std::mem::take(&mut self.opening.gate);
        let (hello, own) = (self.opening.rule_holds_hello, self.opening.rule_holds_own);
        self.opening = Opening {
            gate,
            rule_holds_hello: hello,
            rule_holds_own: own,
            ..opening
        };
    }

    /// What the people's kept rules hold now: the hello, the lamp's own.
    pub fn rules(&mut self, hello: bool, own: bool) {
        self.opening.rule_holds_hello = hello;
        self.opening.rule_holds_own = own;
    }

    /// What `pai-gate` says now.
    pub fn gate(&mut self, gate: Gate) {
        self.opening.gate = gate;
    }

    /// An act ended: said, or not.
    pub fn outcome(&mut self, now_us: u64, outcome: &RobotOutcome) {
        let id = [outcome.cause.as_deref(), Some(outcome.ask.as_str())]
            .into_iter()
            .flatten()
            .map(|id| self.decided.get(id).map_or(id, String::as_str))
            .find(|id| self.tracks.contains_key(*id))
            .map(str::to_owned);
        let Some(id) = id else { return };
        let track = self.tracks.get_mut(&id).expect("found above");
        if !self.acted.iter().any(|(ask, ..)| *ask == outcome.ask) {
            self.acted.push_back((
                outcome.ask.clone(),
                id.clone(),
                track.impulse.skill.clone(),
                track.impulse.kind,
            ));
            while self.acted.len() > ACTS_KEPT {
                self.acted.pop_front();
            }
        }
        let owed_words = track.impulse.kind == Kind::Owed && track.impulse.words;
        // What is owed in words is discharged only by words said, and by
        // words said whenever they come: a late "did" after a fallback, or
        // while it waits, still ends it, so it is never said again.
        if owed_words && !outcome.spoken() {
            return;
        }
        let under_way = matches!(track.phase, Phase::AtMind { .. } | Phase::AtSkill { .. });
        // Words said for anything with words end it whenever they come: a
        // mind's late words, or the voice's own reminder while it waits.
        let said_late = track.impulse.words
            && outcome.spoken()
            && outcome.outcome == "did"
            && matches!(track.phase, Phase::Waiting { .. });
        if !under_way && !said_late {
            return;
        }
        if outcome.outcome == "did" {
            track.phase = Phase::Said;
            let together = std::mem::take(&mut track.moment);
            for other in together {
                if let Some(track) = self.tracks.get_mut(&other)
                    && matches!(track.phase, Phase::AtMind { begun: true, .. })
                {
                    track.phase = Phase::Said;
                    self.done.insert(other, now_us);
                }
            }
            let track = self.tracks.get_mut(&id).expect("found above");
            if track.impulse.kind == Kind::Moment
                && let Some(person) = track.impulse.person
            {
                self.hellos.insert(person, now_us);
            }
            self.done.insert(id, now_us);
        } else {
            track.missed(now_us);
            if track.phase == Phase::Dropped {
                self.done.insert(id, now_us);
            }
        }
    }

    /// What `pai-learn` says happened after an act (`learn/notes`, contract):
    /// a note only makes the lamp's own starts more careful, and only for an
    /// own act the choice let through. `cut_in` or `left` ends that impulse
    /// (`dropped`, `not_wanted`: never tried again) and makes the skill's own
    /// impulses wait [`not_wanted_wait`], doubling with each such note in a
    /// row; `went_on` on its own act clears that; `repeated` and the rest
    /// change nothing. Nothing owed, no moment (the hello) and nothing a
    /// person asked is ever touched. Says the decision when an impulse ends.
    pub fn note(&mut self, now_us: u64, note: &pai_msgs::LearnNote) -> Vec<Act> {
        use pai_msgs::NoteWhat;
        let Some((_, impulse, skill, Kind::Own)) = self
            .acted
            .iter()
            .find(|(ask, ..)| *ask == note.after)
            .cloned()
        else {
            return Vec::new();
        };
        match note.what {
            NoteWhat::WentOn => {
                self.careful.remove(&skill);
                Vec::new()
            }
            NoteWhat::CutIn | NoteWhat::Left => {
                let times = self.careful.get(&skill).map_or(0, |(times, _)| *times) + 1;
                self.careful
                    .insert(skill, (times, now_us + not_wanted_wait(times)));
                let mut acts = Vec::new();
                if let Some(track) = self.tracks.get_mut(&impulse)
                    && track.phase != Phase::Said
                    && track.phase != Phase::Dropped
                {
                    track.phase = Phase::Dropped;
                    track.told = Some((Verdict::Dropped, "not_wanted"));
                    acts.push(Act::Decided(ChoiceDecision::new(
                        &track.impulse,
                        Verdict::Dropped,
                        "not_wanted",
                        None,
                        &self.opening,
                    )));
                    self.done.insert(impulse, now_us);
                }
                acts
            }
            _ => Vec::new(),
        }
    }

    /// A `mind/decision`: one on a moment (`cause: moment`) names the
    /// impulse it words as its `cause_id`.
    pub fn mind_decided(&mut self, decision: &Value) {
        if decision["cause"] != "moment" {
            return;
        }
        let (Some(id), Some(impulse)) = (decision["id"].as_str(), decision["cause_id"].as_str())
        else {
            return;
        };
        if self.tracks.contains_key(impulse) {
            if self.decided.len() >= 256 {
                self.decided.clear();
            }
            self.decided.insert(id.to_owned(), impulse.to_owned());
        }
    }

    /// The mind's answer to `mind/moment` for these impulses: `taken` is
    /// begun. `None` is a mind not there: the ask was never sent, or was
    /// refused unread, so nothing of it was begun. An answer lost on its way
    /// is [`Self::mind_unknown`].
    pub fn mind_answered(
        &mut self,
        now_us: u64,
        asked: &[String],
        taken: Option<&[String]>,
    ) -> Vec<Act> {
        let mut acts = Vec::new();
        // What the mind took first: its words are under way, and what it
        // left waits behind them.
        let begun = |track: &Track| matches!(track.phase, Phase::AtMind { begun: false, .. });
        for id in asked {
            if let Some(taken) = taken.filter(|taken| taken.contains(id))
                && let Some(track) = self.tracks.get_mut(id)
                && begun(track)
            {
                track.phase = Phase::AtMind {
                    asked: now_us,
                    begun: true,
                };
                track.mind_took = true;
                track.moment = taken.iter().filter(|other| *other != id).cloned().collect();
            }
            // A mind not there never had the ask: it isn't one.
            if taken.is_none()
                && let Some(track) = self.tracks.get_mut(id)
            {
                track.mind_asked = false;
            }
        }
        let mut handed = self.handed_to_skill();
        for id in asked {
            let Some(track) = self.tracks.get_mut(id) else {
                continue;
            };
            if !begun(track) {
                continue;
            }
            acts.extend(Self::late(
                track,
                now_us,
                &self.opening,
                taken.is_none(),
                &mut handed,
            ));
            if track.phase == Phase::Dropped {
                self.done.insert(id.clone(), now_us);
            }
        }
        if taken.is_none() {
            self.mind_away_until = now_us + MIND_AWAY_FOR;
        }
        acts
    }

    /// The mind's answer for these impulses was lost: no reply by the
    /// deadline and its grace, nor when asked again under the same call id.
    /// The mind may have begun the words (they begin inside the deadline or
    /// never), so no plain way goes: each impulse is taken as begun, alone,
    /// until its own outcome ends it (through the mind's decision, or its
    /// skill's), or the outcome window decides it again. The mind is then
    /// skipped a while, as one that is not there.
    pub fn mind_unknown(&mut self, now_us: u64, asked: &[String]) {
        for id in asked {
            if let Some(track) = self.tracks.get_mut(id)
                && matches!(track.phase, Phase::AtMind { begun: false, .. })
            {
                track.phase = Phase::AtMind {
                    asked: now_us,
                    begun: true,
                };
                track.mind_took = true;
                track.moment.clear();
            }
        }
        self.mind_away_until = now_us + MIND_AWAY_FOR;
    }

    /// Whether a run is with a skill now: a fallback waits for it to end,
    /// one at a time.
    fn handed_to_skill(&self) -> bool {
        // The mind's words under way too: a reminder handed to its skill now
        // would be said before them (the voice puts an exact line behind a
        // waiting reminder).
        self.tracks.values().any(|track| {
            matches!(
                track.phase,
                Phase::AtSkill { .. } | Phase::AtMind { begun: true, .. }
            )
        })
    }

    /// The mind did not begin it (`absent`: it isn't there to ask). The
    /// moment is decided again first: held, talked over or past its time,
    /// it waits, still owed. Then an owed impulse goes to its skill's plain
    /// way; with no mind at all, any other goes to its skill to do it its
    /// own way (Welcome back says its own hello, as it did before the
    /// mind); a mind that declined leaves it to the next opening. One at a
    /// time (`handed`): another already with a skill, it waits its turn. No
    /// second `go` is told: the go was told once, and the skill's ask names
    /// the impulse as its cause, so the chain is still whole.
    fn late(
        track: &mut Track,
        now_us: u64,
        opening: &Opening,
        absent: bool,
        handed: &mut bool,
    ) -> Vec<Act> {
        track.told = None;
        if decide(&track.impulse, opening, false, now_us).0 != Verdict::Go {
            track.phase = Phase::Waiting { again_at: now_us };
            return Vec::new();
        }
        let plain = track.has_plain() && !(track.impulse.kind == Kind::Moment && track.plain_tried);
        if !plain && !absent {
            // Left by the mind, with no plain way: never the mind again (one
            // ask an impulse), and nothing else can say it, so it ends.
            // What is owed waits for the next opening instead.
            if track.impulse.kind != Kind::Owed {
                track.phase = Phase::Dropped;
                track.told = Some((Verdict::Dropped, "mind_once"));
                return vec![Act::Decided(ChoiceDecision::new(
                    &track.impulse,
                    Verdict::Dropped,
                    "mind_once",
                    None,
                    opening,
                ))];
            }
            track.missed(now_us);
            return Vec::new();
        }
        if *handed {
            track.phase = Phase::Waiting { again_at: now_us };
            track.to_skill = true;
            return Vec::new();
        }
        *handed = true;
        track.phase = Phase::AtSkill { asked: now_us };
        track.plain_tried |= plain;
        vec![Act::RunSkill {
            skill: track.impulse.skill.clone(),
            impulse: track.impulse.id.clone(),
            plain,
        }]
    }

    /// The skill refused or could not be asked.
    pub fn skill_refused(&mut self, now_us: u64, impulse: &str) {
        if let Some(track) = self.tracks.get_mut(impulse)
            && matches!(track.phase, Phase::AtSkill { .. })
        {
            track.missed(now_us);
            if track.phase == Phase::Dropped {
                self.done.insert(impulse.to_owned(), now_us);
            }
        }
    }

    /// What to do now: deadlines first, then each impulse decided.
    pub fn step(&mut self, now_us: u64) -> Vec<Act> {
        let mut acts = Vec::new();
        let mut dropped = Vec::new();
        // Outcomes that never came. The mind's deadline is not kept here: an
        // impulse at the mind waits for its answer, which always comes (the
        // call has its own limit), so a reply late on its way is never passed
        // over for a plain way already gone. One with no answer at all in the
        // outcome window (its call never ended) is decided again, as begun.
        for track in self.tracks.values_mut() {
            match track.phase {
                Phase::AtMind { asked, .. } | Phase::AtSkill { asked }
                    if now_us >= asked + OUTCOME_WITHIN =>
                {
                    track.missed(now_us);
                    if track.phase == Phase::Dropped {
                        dropped.push(track.impulse.id.clone());
                        continue;
                    }
                    track.told = Some((Verdict::Wait, "no_outcome"));
                    acts.push(Act::Decided(ChoiceDecision::new(
                        &track.impulse,
                        Verdict::Wait,
                        "no_outcome",
                        None,
                        &self.opening,
                    )));
                }
                _ => {}
            }
        }
        for id in dropped {
            self.done.insert(id, now_us);
        }
        let mind_away = now_us < self.mind_away_until;
        let mut busy = self
            .tracks
            .values()
            .any(|track| matches!(track.phase, Phase::AtMind { .. } | Phase::AtSkill { .. }));
        // The hello first, then what is owed, then the lamp's own; oldest
        // first within each.
        let mut order: Vec<String> = self.tracks.keys().cloned().collect();
        order.sort_by_key(|id| {
            let impulse = &self.tracks[id].impulse;
            (impulse.kind, impulse.since_us, impulse.id.clone())
        });
        let mut to_mind = Vec::new();
        for id in order {
            let opening = self.opening.clone();
            let track = self.tracks.get_mut(&id).expect("listed above");
            let Phase::Waiting { again_at } = track.phase else {
                continue;
            };
            let (mut verdict, mut why) = decide(&track.impulse, &opening, busy, now_us);
            // The hello once an hour to each person.
            if track.impulse.kind == Kind::Moment
                && let Some(person) = track.impulse.person
                && self
                    .hellos
                    .get(&person)
                    .is_some_and(|at| now_us.saturating_sub(*at) < HELLO_EVERY)
            {
                (verdict, why) = (Verdict::Dropped, "hello_this_hour");
            }
            if verdict == Verdict::Go && now_us < again_at {
                (verdict, why) = (Verdict::Wait, "again_soon");
            }
            // The person didn't want this skill's own acts lately
            // (`learn/notes`): its own impulses wait.
            if verdict == Verdict::Go
                && track.impulse.kind == Kind::Own
                && self
                    .careful
                    .get(&track.impulse.skill)
                    .is_some_and(|(_, until)| now_us < *until)
            {
                (verdict, why) = (Verdict::Wait, "not_wanted_lately");
            }
            // Everything with words that may go now goes to the mind in one
            // moment: it may join them in one line, the hello first.
            if verdict == Verdict::Wait
                && why == "one_at_a_time"
                && track.impulse.words
                && !to_mind.is_empty()
                && now_us >= again_at
            {
                let (alone, alone_why) = decide(&track.impulse, &opening, false, now_us);
                if alone == Verdict::Go {
                    (verdict, why) = (alone, alone_why);
                }
            }
            match verdict {
                Verdict::Go => {
                    // Words go to the mind; with the mind away, to the
                    // skill, its plain words or its own way.
                    // No world view, no mind: its ask names the opening.
                    let to = if track.impulse.words
                        && !mind_away
                        && opening.open.is_some()
                        && !track.to_skill
                        && !track.mind_asked
                    {
                        To::Mind
                    } else {
                        To::Skill
                    };
                    let why = if track.impulse.words && mind_away {
                        "mind_away"
                    } else {
                        why
                    };
                    let plain = track.has_plain()
                        && !(track.impulse.kind == Kind::Moment && track.plain_tried);
                    // Asked of the mind once already, with no plain way
                    // left: never the mind again, and its skill's own run
                    // would say it in words too. It ends.
                    if track.mind_asked
                        && track.impulse.words
                        && !plain
                        && track.impulse.kind != Kind::Owed
                    {
                        track.phase = Phase::Dropped;
                        track.told = Some((Verdict::Dropped, "mind_once"));
                        acts.push(Act::Decided(ChoiceDecision::new(
                            &track.impulse,
                            Verdict::Dropped,
                            "mind_once",
                            None,
                            &opening,
                        )));
                        self.done.insert(id.clone(), now_us);
                        continue;
                    }
                    // One `go` an impulse: a later try (after a cut, a
                    // refusal, the mind leaving it to its skill) is not told
                    // again; the skill's ask names the impulse as its cause.
                    track.to_skill = false;
                    if !std::mem::replace(&mut track.went, true) {
                        acts.push(Act::Decided(ChoiceDecision::new(
                            &track.impulse,
                            Verdict::Go,
                            why,
                            Some(to),
                            &opening,
                        )));
                    }
                    track.told = None;
                    busy = true;
                    if to == To::Mind {
                        track.phase = Phase::AtMind {
                            asked: now_us,
                            begun: false,
                        };
                        track.mind_asked = true;
                        to_mind.push(id.clone());
                    } else {
                        track.phase = Phase::AtSkill { asked: now_us };
                        track.plain_tried |= plain;
                        acts.push(Act::RunSkill {
                            skill: track.impulse.skill.clone(),
                            impulse: id.clone(),
                            plain,
                        });
                    }
                }
                Verdict::Wait | Verdict::Dropped => {
                    // A wait for its retry is told only when nothing else
                    // was told since it went (a refusal or a cut clears it).
                    let retry_told = why == "again_soon" && track.told.is_some();
                    if track.told != Some((verdict, why)) && !retry_told {
                        track.told = Some((verdict, why));
                        acts.push(Act::Decided(ChoiceDecision::new(
                            &track.impulse,
                            verdict,
                            why,
                            None,
                            &opening,
                        )));
                    }
                    if verdict == Verdict::Dropped {
                        track.phase = Phase::Dropped;
                        self.done.insert(id.clone(), now_us);
                    }
                }
            }
        }
        if !to_mind.is_empty() {
            acts.push(Act::AskMind {
                impulses: to_mind,
                opening: self.opening.name().into(),
                deadline_ms: MIND_BEGINS_WITHIN_MS,
            });
        }
        // Said, dropped, or let go by its skill and no longer under way.
        self.tracks.retain(|_, track| {
            !matches!(track.phase, Phase::Said | Phase::Dropped)
                && (track.raised || !matches!(track.phase, Phase::Waiting { .. }))
        });
        acts
    }

    /// Whether anything is under way or waiting: the loop steps often then.
    pub fn is_idle(&self) -> bool {
        self.tracks.is_empty()
    }
}
