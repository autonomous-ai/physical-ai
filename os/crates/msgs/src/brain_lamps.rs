//! Lamps on one network: what `pai-lamps` says of the others, and what the minds ask of it.
//! `pai-lamps` reports and decides nothing.
//!
//! Nothing between lamps is signed: whoever is on the network can send, under any name. So a text
//! is only ever what another lamp said, on one line. No program of the developer kit is offered
//! any topic here.
use crate::brain_v3::{check_code, check_id};
use crate::{Invalid, invalid};
use pai_bus::{Declaration, Kind, Writer};
use serde::{Deserialize, Serialize};

/// The most characters of a text between lamps.
pub const LAMPS_TEXT_MOST: usize = 400;
/// The most characters of a lamp's name.
pub const LAMPS_NAME_MOST: usize = 40;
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

/// Some text, as [`lamps_line`] leaves it.
fn check_line(what: &str, text: &str, most: usize) -> Result<(), Invalid> {
    if text.is_empty() || lamps_line(text, most) != text {
        return invalid(format!(
            "{what} is one plain line of 1 to {most} characters"
        ));
    }
    Ok(())
}

fn check_lamps(what: &str, names: &[String]) -> Result<(), Invalid> {
    if names.len() > LAMPS_MOST {
        return invalid(format!("{what}: at most {LAMPS_MOST} lamps"));
    }
    names.iter().try_for_each(|name| check_lamp(what, name))
}

/// What a mind asks of `pai-lamps` (`lamps/ask`), answered at once ([`LampsAskReply`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum LampsAsk {
    /// Say `text` to every lamp on this network, or to the one named. Who has it comes on
    /// [`LampsSent`] under the same id.
    Tell {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
    },
}

impl LampsAsk {
    pub const SERVICE: &str = "lamps/ask";
    pub const STEM: &str = "pai_msgs/LampsAsk";
    pub const TYPE: &str = "pai_msgs/LampsAskRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/ask/request";
    /// Its askers, as the kernel names them: the minds, which ask it themselves.
    pub const CALLERS: &[Writer] = &[
        Writer::new("pai-mind.service", "pai"),
        Writer::new("pai-thought.service", "pai"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        let Self::Tell { id, text, to } = self;
        check_id("id", id)?;
        check_line("text", text, LAMPS_TEXT_MOST)?;
        to.iter().try_for_each(|to| check_lamp("to", to))
    }
}

/// `pai-lamps`' answer, at once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsAskReply {
    pub accepted: bool,
    /// Why not, as a short code: exactly when it was refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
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
        self.why.iter().try_for_each(|why| check_code("why", why))
    }
}

/// The lamps heard from lately (`lamps/near`), said when that changes and kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsNear {
    /// Their names, in order. Nobody vouches for them.
    pub lamps: Vec<String>,
    pub at_us: u64,
}

impl LampsNear {
    pub const TYPE: &str = "pai_msgs/LampsNear";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/near";
    /// The one unit a reader takes any topic of this module from.
    pub const WRITERS: &[Writer] = &[Writer::new("pai-lamps.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_lamps("lamps", &self.lamps)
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
    pub const WRITERS: &[Writer] = LampsNear::WRITERS;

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

/// Who has a text that was to be said (`lamps/sent`), once it has been said the last time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsSent {
    /// The ask's id.
    pub id: String,
    /// The lamps that said they have it; none, nobody answered.
    pub got: Vec<String>,
    pub at_us: u64,
}

impl LampsSent {
    pub const TYPE: &str = "pai_msgs/LampsSent";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/sent";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        check_lamps("got", &self.got)
    }
}

/// Another lamp began or stopped speaking (`lamps/speaking`). No lamp's build says its words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampsSpeaking {
    /// The name it was sent under. Nobody vouches for it.
    pub from: String,
    pub on: bool,
    /// Once it stopped, how long it spoke; absent when its end was never heard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
    /// A piece of what it says, **in the comparison's build alone** (`pai-lamps`' `compare-words`),
    /// for what judges a line heard meanwhile: kept nowhere, used and then gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Its own name is sounding in what it says just now: whoever hears "Lamp" in this time asks whom it was for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name: bool,
    pub at_us: u64,
}

impl LampsSpeaking {
    pub const TYPE: &str = "pai_msgs/LampsSpeaking";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "lamps/speaking";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_lamp("from", &self.from)?;
        if self.on && self.ms.is_some() {
            return invalid("how long is known once it stopped".into());
        }
        if let Some(words) = &self.words {
            check_line("words", words, LAMPS_TEXT_MOST)?;
        }
        Ok(())
    }
}

/// The lamps' topics: what `declaration_of` finds for each.
pub fn brain_lamps_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (LampsAsk::TOPIC, LampsAsk::declaration()),
        (LampsAskReply::TOPIC, LampsAskReply::declaration()),
        (LampsNear::TOPIC, LampsNear::declaration()),
        (LampsHeard::TOPIC, LampsHeard::declaration()),
        (LampsSent::TOPIC, LampsSent::declaration()),
        (LampsSpeaking::TOPIC, LampsSpeaking::declaration()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
