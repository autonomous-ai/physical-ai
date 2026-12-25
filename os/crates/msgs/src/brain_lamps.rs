//! Lamps together (`docs/lamps.md`): what `pai-lamps` says of the other lamps on this network, and
//! what `pai-act` asks of it. `pai-lamps` reports and decides nothing: whether to tell, invite, join,
//! decline or stop is the mind's, by an act of [`ActionKind::Lamps`].
//!
//! Nothing between lamps is signed: whoever is on the network can send, under any name. So a text
//! is only ever what another lamp said, on one line, and an invitation names only acts this lamp
//! already has ([`LampsAct`]). Contract 0.182, a number reserved and not yet claimed. Every topic
//! here stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
use crate::brain_v3::{check_code, check_id};
use crate::{ActionKind, Invalid, StepAction, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most characters of a text between lamps.
pub const LAMPS_TEXT_MOST: usize = 400;
/// The most characters of a lamp's name.
pub const LAMPS_NAME_MOST: usize = 40;
/// The most characters of a reason another lamp gives.
pub const LAMPS_WHY_MOST: usize = 100;
/// The most lamps named in one message here.
pub const LAMPS_MOST: usize = 50;

/// `text` on one line, at most `most` characters: control characters, line ends and the marks that
/// turn or hide text become spaces, and spaces run together. What a lamp sends or takes in passes
/// through here, so that it can't look like more than one line of the model's record.
pub fn lamps_line(text: &str, most: usize) -> String {
    let plain: String = text
        .chars()
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = line.chars().take(most).collect();
    cut.trim_end().to_owned()
}

/// Not seen as itself: control characters, Unicode's own line and paragraph ends, and the zero-width
/// and direction marks.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}')
}

/// Whether `name` is a lamp's name: 1 to [`LAMPS_NAME_MOST`] ASCII letters, digits or `-_.`.
pub fn is_lamp_name(name: &str) -> bool {
    (1..=LAMPS_NAME_MOST).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn check_lamp(what: &str, name: &str) -> Result<(), Invalid> {
    if is_lamp_name(name) {
        Ok(())
    } else {
        invalid(format!("{what} {name:?} is not a lamp's name"))
    }
}

fn check_lamps(what: &str, names: &[String]) -> Result<(), Invalid> {
    if names.len() > LAMPS_MOST {
        return invalid(format!("{what}: at most {LAMPS_MOST} lamps"));
    }
    names.iter().try_for_each(|name| check_lamp(what, name))
}

/// Some text, as [`lamps_line`] leaves it.
fn check_line(what: &str, text: &str, most: usize) -> Result<(), Invalid> {
    if text.is_empty() || lamps_line(text, most) != text {
        return invalid(format!(
            "{what} is one plain line of 1 to {most} characters"
        ));
    }
    Ok(())
}

/// What kind of act lamps do together. Nothing else ever comes from another lamp: no talk, skill,
/// task, note, call or timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LampsActKind {
    /// `what` is a move or a dance clip by name.
    Body,
    /// `what` and `args` as in a light act of the lamp's own.
    Light,
}

/// One act lamps do together. Whether this lamp has it is asked before it joins, and again by
/// `pai-act` before it starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LampsAct {
    pub kind: LampsActKind,
    pub what: String,
    /// The light's settings; none for a move.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, serde_json::Value>,
}

impl LampsAct {
    /// The most acts in one invitation: a move and a light.
    pub const MOST: usize = 2;

    /// The act as `pai-act` gives it to its part.
    pub fn action(&self) -> StepAction {
        StepAction {
            kind: match self.kind {
                LampsActKind::Body => ActionKind::Body,
                LampsActKind::Light => ActionKind::Light,
            },
            what: self.what.clone(),
            answers: None,
            args: self.args.clone(),
        }
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.kind == LampsActKind::Body {
            check_code("a move", &self.what)?;
            if !self.args.is_empty() {
                return invalid("a move together has no settings".into());
            }
        }
        check_line("what", &self.what, LAMPS_WHY_MOST)?;
        // Each lamp would give back only what it asked for itself: nothing to see together.
        let word = self
            .what
            .trim()
            .trim_end_matches(|c: char| c.is_ascii_punctuation());
        if self.kind == LampsActKind::Light && word.eq_ignore_ascii_case("settle") {
            return invalid(
                "`settle` gives a lamp's own light back: nothing to do together".into(),
            );
        }
        self.action().check()
    }

    /// One or two, and no two of a kind.
    pub fn check_all(acts: &[LampsAct]) -> Result<(), Invalid> {
        if acts.is_empty() || acts.len() > Self::MOST {
            return invalid(format!("1 to {} acts together", Self::MOST));
        }
        if acts.len() == 2 && acts[0].kind == acts[1].kind {
            return invalid("at most one move and one light together".into());
        }
        acts.iter().try_for_each(LampsAct::check)
    }
}

/// What `pai-act` asks of `pai-lamps` (`lamps/ask`): one act of [`ActionKind::Lamps`], its `id`
/// the act's own. Answered at once ([`LampsAskReply`]); how it ended comes on `robot/outcome` under
/// the same id, and who has it or joined on [`LampsSent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum LampsAsk {
    /// Say `text` to every lamp on this network, or to the one named.
    Tell {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
    },
    /// Ask them to do `actions` together with this lamp, beginning `in_ms` from now.
    Invite {
        id: String,
        actions: Vec<LampsAct>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        /// [`LampsAsk::IN_MS`] when not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        in_ms: Option<u64>,
    },
    /// Say yes to the invitation `code`.
    Join { id: String, code: String },
    Decline {
        id: String,
        code: String,
        /// In a few words, for the lamp that asked.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Call it off, or stop it once begun.
    Stop {
        id: String,
        code: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
}

impl LampsAsk {
    pub const SERVICE: &str = "lamps/ask";
    pub const STEM: &str = "pai_msgs/LampsAsk";
    pub const TYPE: &str = "pai_msgs/LampsAskRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/ask/request";
    /// Its one asker, as the kernel names it.
    pub const CALLERS: &[Writer] = &[Writer::new("pai-act.service", "pai")];
    /// How long after the asking an invitation's acts begin, when it doesn't say: time for the
    /// other lamps' minds to answer.
    pub const IN_MS: u64 = 11_000;
    /// The furthest ahead: a day.
    pub const IN_MS_MOST: u64 = 86_400_000;
    /// An invitation's `what` in an act of [`ActionKind::Lamps`] that is a light alone.
    pub const LIGHT_ALONE: &str = "light";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Tell { id, .. }
            | Self::Invite { id, .. }
            | Self::Join { id, .. }
            | Self::Decline { id, .. }
            | Self::Stop { id, .. } => id,
        }
    }

    /// The ask that `action`, an act of [`ActionKind::Lamps`] asked as `id`, stands for. `args.do`
    /// is the op, and `what` its text (`tell`), its move (`invite`; [`Self::LIGHT_ALONE`] for a
    /// light alone) or its code (`join`, `decline`, `stop`). Beside them `args.to`, `args.in_ms`,
    /// `args.why`, and `args.light`: a light's word, or `{what, args}`. A setting that isn't its op's is refused.
    pub fn of(id: &str, action: &StepAction) -> Result<Self, Invalid> {
        let op = action.args.get("do").and_then(|op| op.as_str());
        let allowed: &[&str] = match op {
            Some("tell") => &["do", "to"],
            Some("invite") => &["do", "to", "in_ms", "light"],
            Some("join") => &["do"],
            Some("decline" | "stop") => &["do", "why"],
            _ => return invalid("args.do is tell, invite, join, decline or stop".into()),
        };
        if let Some(other) = action
            .args
            .keys()
            .find(|key| !allowed.contains(&key.as_str()))
        {
            return invalid(format!(
                "args.{other} is not for {}",
                op.unwrap_or_default()
            ));
        }
        let text = |key: &str| match action.args.get(key) {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(serde_json::Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => invalid(format!("args.{key} is text")),
        };
        let (id, what) = (id.to_owned(), action.what.clone());
        let ask = match op {
            Some("tell") => Self::Tell {
                id,
                text: lamps_line(&what, LAMPS_TEXT_MOST),
                to: text("to")?,
            },
            Some("invite") => {
                let mut actions = Vec::new();
                if what != Self::LIGHT_ALONE {
                    actions.push(LampsAct {
                        kind: LampsActKind::Body,
                        what,
                        args: BTreeMap::new(),
                    });
                }
                if let Some(light) = action.args.get("light").filter(|light| !light.is_null()) {
                    #[derive(Deserialize)]
                    #[serde(deny_unknown_fields)]
                    struct Lit {
                        what: String,
                        #[serde(default)]
                        args: BTreeMap<String, serde_json::Value>,
                    }
                    let light = match light {
                        serde_json::Value::String(word) => serde_json::json!({"what": word}),
                        light => light.clone(),
                    };
                    let Ok(lit) = serde_json::from_value::<Lit>(light) else {
                        return invalid("args.light is a light's word, or {what, args}".into());
                    };
                    actions.push(LampsAct {
                        kind: LampsActKind::Light,
                        what: lit.what,
                        args: lit.args,
                    });
                }
                let in_ms = match action.args.get("in_ms") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(ms) => match ms.as_u64() {
                        Some(ms) => Some(ms),
                        None => return invalid("args.in_ms is whole milliseconds".into()),
                    },
                };
                Self::Invite {
                    id,
                    actions,
                    to: text("to")?,
                    in_ms,
                }
            }
            Some("join") => Self::Join { id, code: what },
            Some("decline") => Self::Decline {
                id,
                code: what,
                why: text("why")?.map(|why| lamps_line(&why, LAMPS_WHY_MOST)),
            },
            _ => Self::Stop {
                id,
                code: what,
                why: text("why")?.map(|why| lamps_line(&why, LAMPS_WHY_MOST)),
            },
        };
        ask.check()?;
        Ok(ask)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", self.id())?;
        match self {
            Self::Tell { text, to, .. } => {
                check_line("text", text, LAMPS_TEXT_MOST)?;
                to.iter().try_for_each(|to| check_lamp("to", to))
            }
            Self::Invite {
                actions, to, in_ms, ..
            } => {
                LampsAct::check_all(actions)?;
                to.iter().try_for_each(|to| check_lamp("to", to))?;
                if in_ms.is_some_and(|ms| ms == 0 || ms > Self::IN_MS_MOST) {
                    return invalid(format!("in_ms is 1 to {}", Self::IN_MS_MOST));
                }
                Ok(())
            }
            Self::Join { code, .. } => check_code("code", code),
            Self::Decline { code, why, .. } | Self::Stop { code, why, .. } => {
                check_code("code", code)?;
                why.iter()
                    .try_for_each(|why| check_line("why", why, LAMPS_WHY_MOST))
            }
        }
    }
}

/// `pai-lamps`' answer, at once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsAskReply {
    pub accepted: bool,
    /// Why not, as a short code: exactly when it was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The invitation's code, for one accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl LampsAskReply {
    pub const TYPE: &str = "pai_msgs/LampsAskReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/ask/reply";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.accepted == self.why.is_some() {
            return invalid("a refusal says why, and only a refusal".into());
        }
        if !self.accepted && self.code.is_some() {
            return invalid("only an invitation taken has a code".into());
        }
        self.why.iter().try_for_each(|why| check_code("why", why))?;
        self.code
            .iter()
            .try_for_each(|code| check_code("code", code))
    }
}

/// What another lamp said (`lamps/heard`), once however often it came.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsHeard {
    /// This lamp's own id for it.
    pub id: String,
    /// The name it was sent under. Nobody vouches for it.
    pub from: String,
    /// The one lamp it was meant for; none, every lamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Meant for this lamp, by name or as one of all.
    pub mine: bool,
    pub text: String,
    /// Which message between lamps this is since a person last spoke, this one counted, sent or
    /// heard. A fact for the mind, never a limit.
    pub in_a_row: u32,
    pub at_us: u64,
}

impl LampsHeard {
    pub const TYPE: &str = "pai_msgs/LampsHeard";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/heard";
    /// The one unit a reader takes any topic of this module from.
    pub const WRITERS: &[Writer] = &[Writer::new("pai-lamps.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        check_lamp("from", &self.from)?;
        if let Some(to) = &self.to {
            check_lamp("to", to)?;
        } else if !self.mine {
            return invalid("what is for every lamp is for this one".into());
        }
        check_line("text", &self.text, LAMPS_TEXT_MOST)?;
        if self.in_a_row == 0 || self.at_us == 0 {
            return invalid("in_a_row or at_us is 0".into());
        }
        Ok(())
    }
}

/// Another lamp asks this one to do something together (`lamps/invited`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsInvited {
    /// What to join, decline or stop it by.
    pub code: String,
    pub from: String,
    pub mine: bool,
    pub actions: Vec<LampsAct>,
    /// When it would begin, on this lamp's monotonic clock.
    pub start_us: u64,
    /// This lamp could: it has each act by that name, both clocks are set by the network and
    /// agree, and there is time left. A fact, not a yes.
    pub can: bool,
    /// What keeps it from it, one of [`LampsInvited::WHY_NOTS`]: exactly when it can't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_not: Option<String>,
    pub at_us: u64,
}

impl LampsInvited {
    pub const TYPE: &str = "pai_msgs/LampsInvited";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/invited";
    pub const WRITERS: &[Writer] = LampsHeard::WRITERS;
    pub const WHY_NOTS: [&str; 9] = [
        // Not one move and one light at most: `actions` is then empty.
        "bad_actions",
        // This lamp has no act of that name.
        "unknown_action",
        // Its act's file doesn't say that another lamp may ask for it.
        "not_open",
        // What each sent as its version differs: the digest of its act, or of its recording.
        "other_version",
        // This lamp's clock isn't set by the network; the two are apart.
        "clock_not_set",
        "clocks_apart",
        "too_late",
        "already_planned",
        // `gate/hold` holds this lamp's own move or light, after a person's stop or while asleep.
        "held",
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_code("code", &self.code)?;
        check_lamp("from", &self.from)?;
        if self.why_not.as_deref() != Some("bad_actions") || !self.actions.is_empty() {
            LampsAct::check_all(&self.actions)?;
        }
        if self.start_us == 0 || self.at_us == 0 {
            return invalid("start_us or at_us is 0".into());
        }
        match &self.why_not {
            Some(why) if !Self::WHY_NOTS.contains(&why.as_str()) => invalid(format!(
                "why_not {why:?} is not one of {:?}",
                Self::WHY_NOTS
            )),
            why if why.is_some() == self.can => {
                invalid("why_not is given exactly when it can't".into())
            }
            _ => Ok(()),
        }
    }
}

/// Where a plan is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LampsPlanState {
    /// This lamp is in: `pai-act` begins its acts at `start_us`.
    Agreed,
    /// Called off, or stopped once begun: `pai-act` withdraws its acts.
    Off,
    /// It ended by itself.
    Over,
}

/// What this lamp and others are to do together (`lamps/plan`), kept: the newest is the one that
/// counts. Said again as more lamps join.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsPlan {
    pub code: String,
    /// This lamp's ask that agreed to it, its invitation or its yes: its acts go under it.
    pub ask: String,
    /// Who invited, this lamp too.
    pub by: String,
    /// The others that are in.
    pub with: Vec<String>,
    /// This lamp's place, from 0, who invited being 0, and how many are in, this one counted.
    pub index: u32,
    pub of: u32,
    pub actions: Vec<LampsAct>,
    /// The digest both lamps have of its move, when that is an act of the library (`act/library`):
    /// `pai-act` begins that act, and only while it is open and still the same. None for a move of
    /// the body's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// On this lamp's monotonic clock.
    pub start_us: u64,
    pub state: LampsPlanState,
    /// Why it is off, as a short code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub at_us: u64,
}

impl LampsPlan {
    pub const TYPE: &str = "pai_msgs/LampsPlan";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/plan";
    pub const WRITERS: &[Writer] = LampsHeard::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_code("code", &self.code)?;
        check_id("ask", &self.ask)?;
        check_lamp("by", &self.by)?;
        check_lamps("with", &self.with)?;
        LampsAct::check_all(&self.actions)?;
        let hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if (self.digest.iter()).any(|same| same.len() != 64 || !same.bytes().all(hex)) {
            return invalid("digest is no act's".into());
        }
        if self.index >= self.of {
            return invalid("index is below of".into());
        }
        if self.start_us == 0 || self.at_us == 0 {
            return invalid("start_us or at_us is 0".into());
        }
        if self.why.is_some() != (self.state == LampsPlanState::Off) {
            return invalid("a plan that is off says why, and only that one".into());
        }
        self.why.iter().try_for_each(|why| check_code("why", why))
    }
}

/// A lamp that said no.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsNo {
    pub name: String,
    /// In its own words, or its code.
    pub why: String,
}

/// Who has what this lamp sent (`lamps/sent`), once, as `robot/outcome` ends the ask: the names an
/// outcome has no room for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsSent {
    /// The ask's id.
    pub id: String,
    /// The lamps that said they have it.
    pub got: Vec<String>,
    /// Of an invitation: who is in, and who said no.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declined: Vec<LampsNo>,
    /// The other lamps heard on this network lately.
    pub others: Vec<String>,
    pub at_us: u64,
}

impl LampsSent {
    pub const TYPE: &str = "pai_msgs/LampsSent";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/sent";
    pub const WRITERS: &[Writer] = LampsHeard::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        for (what, names) in [
            ("got", &self.got),
            ("joined", &self.joined),
            ("others", &self.others),
        ] {
            check_lamps(what, names)?;
        }
        if self.declined.len() > LAMPS_MOST {
            return invalid(format!("declined: at most {LAMPS_MOST} lamps"));
        }
        for no in &self.declined {
            check_lamp("declined", &no.name)?;
            check_line("declined.why", &no.why, LAMPS_WHY_MOST)?;
        }
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        Ok(())
    }
}

/// The lamps' topics: what `declaration_of` finds for each.
pub fn brain_lamps_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (LampsAsk::TOPIC, LampsAsk::declaration()),
        (LampsAskReply::TOPIC, LampsAskReply::declaration()),
        (LampsHeard::TOPIC, LampsHeard::declaration()),
        (LampsInvited::TOPIC, LampsInvited::declaration()),
        (LampsPlan::TOPIC, LampsPlan::declaration()),
        (LampsSent::TOPIC, LampsSent::declaration()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn act(what: &str, args: Value) -> StepAction {
        serde_json::from_value(json!({"kind": "lamps", "what": what, "args": args})).unwrap()
    }

    #[test]
    fn an_act_of_the_mind_is_the_ask_it_stands_for() {
        for (what, args, ask) in [
            (
                "hello\nthere",
                json!({"do": "tell", "to": "lamp-b"}),
                json!({"op": "tell", "id": "a-1", "text": "hello there", "to": "lamp-b"}),
            ),
            (
                "nod",
                json!({"do": "invite", "in_ms": 9000, "light": {"what": "glow", "args": {"level": 3}}}),
                json!({"op": "invite", "id": "a-1", "in_ms": 9000, "actions": [
                    {"kind": "body", "what": "nod"}, {"kind": "light", "what": "glow", "args": {"level": 3}}]}),
            ),
            (
                "nod",
                json!({"do": "invite", "light": "warm"}),
                json!({"op": "invite", "id": "a-1", "actions": [
                    {"kind": "body", "what": "nod"}, {"kind": "light", "what": "warm"}]}),
            ),
            (
                "light",
                json!({"do": "invite", "light": {"what": "glow"}}),
                json!({"op": "invite", "id": "a-1", "actions": [{"kind": "light", "what": "glow"}]}),
            ),
            (
                "5f2a",
                json!({"do": "join"}),
                json!({"op": "join", "id": "a-1", "code": "5f2a"}),
            ),
            (
                "5f2a",
                json!({"do": "decline", "why": "he is asleep"}),
                json!({"op": "decline", "id": "a-1", "code": "5f2a", "why": "he is asleep"}),
            ),
            (
                "5f2a",
                json!({"do": "stop"}),
                json!({"op": "stop", "id": "a-1", "code": "5f2a"}),
            ),
        ] {
            let action = act(what, args);
            // A text of two lines is the mind's slip, mended here; a step's own check refuses it.
            assert_eq!(action.check().is_ok(), !what.contains('\n'), "{what}");
            assert_eq!(json!(LampsAsk::of("a-1", &action).unwrap()), ask);
        }
        for (what, args) in [
            ("hello", json!({})),
            ("hello", json!({"do": "shout"})),
            ("hello", json!({"do": "tell", "light": {"what": "glow"}})),
            ("hello", json!({"do": "tell", "to": "every one"})),
            ("light", json!({"do": "invite"})),
            ("nod", json!({"do": "invite", "in_ms": 0})),
            ("nod", json!({"do": "invite", "in_ms": "soon"})),
            ("two words", json!({"do": "invite"})),
            ("5f2a", json!({"do": "join", "why": "fun"})),
        ] {
            assert!(act(what, args.clone()).check().is_err(), "{what} {args}");
        }
    }

    #[test]
    fn only_a_move_and_a_light_come_from_another_lamp() {
        for kind in ["talk", "skill", "task", "note", "call", "timer", "lamps"] {
            let said = json!({"kind": kind, "what": "x"});
            assert!(serde_json::from_value::<LampsAct>(said).is_err(), "{kind}");
        }
        let nod: LampsAct = serde_json::from_value(json!({"kind": "body", "what": "nod"})).unwrap();
        assert!(LampsAct::check_all(&[]).is_err());
        assert!(LampsAct::check_all(std::slice::from_ref(&nod)).is_ok());
        assert!(LampsAct::check_all(&[nod.clone(), nod]).is_err());
    }

    #[test]
    fn a_text_is_one_plain_line_cut_short() {
        assert_eq!(
            lamps_line(" a\r\n\tb\u{202e}c\u{0} \u{2028}d ", 400),
            "a b c d"
        );
        assert_eq!(lamps_line("đèn đèn", 4), "đèn");
        assert_eq!(lamps_line("\u{200b}\n", 400), "");
        assert!(is_lamp_name("lamp-1a2b") && !is_lamp_name("") && !is_lamp_name("a b"));
        assert!(!is_lamp_name(&"a".repeat(41)));
    }

    #[test]
    fn what_is_said_of_other_lamps_makes_sense() {
        let heard = json!({"id": "h-1", "from": "lamp-b", "mine": true, "text": "hi", "in_a_row": 1, "at_us": 5});
        let invited = json!({"code": "5f2a", "from": "lamp-b", "mine": true, "can": true, "start_us": 9, "at_us": 5,
            "actions": [{"kind": "body", "what": "nod"}]});
        let plan = json!({"code": "5f2a", "ask": "a-1", "by": "lamp-b", "with": ["lamp-b"], "index": 1, "of": 2,
            "actions": [{"kind": "body", "what": "nod"}], "start_us": 9, "state": "agreed", "at_us": 5});
        let with = |of: &Value, more: Value| {
            let mut of = of.clone();
            of.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            of
        };
        let ok_heard = |v: Value| {
            serde_json::from_value::<LampsHeard>(v)
                .unwrap()
                .check()
                .is_ok()
        };
        let ok_invited = |v: Value| {
            serde_json::from_value::<LampsInvited>(v)
                .unwrap()
                .check()
                .is_ok()
        };
        let ok_plan = |v: Value| {
            serde_json::from_value::<LampsPlan>(v)
                .unwrap()
                .check()
                .is_ok()
        };
        assert!(ok_heard(heard.clone()));
        assert!(!ok_heard(with(&heard, json!({"mine": false}))));
        assert!(ok_heard(with(
            &heard,
            json!({"mine": false, "to": "lamp-c"})
        )));
        assert!(!ok_heard(with(&heard, json!({"text": "two\nlines"}))));
        assert!(!ok_heard(with(&heard, json!({"text": "x".repeat(401)}))));
        assert!(ok_invited(invited.clone()));
        assert!(!ok_invited(with(&invited, json!({"can": false}))));
        assert!(!ok_invited(with(&invited, json!({"why_not": "too_late"}))));
        assert!(ok_invited(with(
            &invited,
            json!({"can": false, "why_not": "too_late"})
        )));
        assert!(!ok_invited(with(
            &invited,
            json!({"can": false, "why_not": "bored"})
        )));
        assert!(!ok_invited(with(&invited, json!({"actions": []}))));
        assert!(ok_invited(with(
            &invited,
            json!({"actions": [], "can": false, "why_not": "bad_actions"})
        )));
        assert!(ok_plan(plan.clone()));
        assert!(!ok_plan(with(&plan, json!({"index": 2}))));
        assert!(!ok_plan(with(&plan, json!({"state": "off"}))));
        assert!(ok_plan(with(
            &plan,
            json!({"state": "off", "why": "person"})
        )));
    }

    #[test]
    fn settle_is_nothing_to_do_together() {
        for what in ["settle", " Settle. "] {
            let act = LampsAct {
                kind: LampsActKind::Light,
                what: what.into(),
                args: BTreeMap::new(),
            };
            assert!(LampsAct::check_all(&[act]).is_err(), "{what:?}");
        }
        let asked = act(
            "light",
            json!({"do": "invite", "light": {"what": "settle"}}),
        );
        assert!(LampsAsk::of("a1", &asked).is_err());
    }
}
