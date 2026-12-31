//! `memory/record` (contract 0.124): one thing the lamp did or was asked, and why, kept for a day by
//! `pai-memory`. A private service: `pai-thought`, `pai-mind` and `pai-act` hand each row over as it
//! happens, as the attachment of the ask (`docs/bus.md`, "Attachments"), since a prompt can be longer
//! than a message. The rows hold people's words: they go to memory alone, and are never logged.
use pai_bus::Writer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The service's name on the bus.
pub const SERVICE: &str = "memory/record";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryRecord";
/// `pai-memory`: the only server a row is handed to.
pub const SERVER: &[Writer] = &[Writer::new("pai-memory.service", "pai-memory")];
/// The most bytes of one row, as the bus takes an attachment.
pub const MOST_BYTES: usize = 4 << 20;

/// One row.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// The step's, the decision's or the act's own id.
    pub id: String,
    /// What happened, by a short code: `asked`, `answered`, `turn`.
    pub what: String,
    /// When, on the wall clock and on the lamp's one clock.
    pub at_ms: u64,
    pub at_us: u64,
    /// When the thing the row is about began, on the host's own clock (`pai_ipc::monotonic_us`, on a
    /// scene too): words begun before a forget aren't kept after it.
    pub began_us: u64,
    /// The newest forget that all it was told from knows of, by the time on memory's own message
    /// (`world/state`'s `happened.forgot_us`): its words are kept only when that is memory's newest. Absent
    /// on a row of no such facts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    /// Why the sender left its words out, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<Withheld>,
    /// Ids, times and codes, always kept.
    pub facts: Map<String, Value>,
    /// All else, held back after a forget.
    #[serde(default)]
    pub words: Map<String, Value>,
    /// The long texts `words` names.
    #[serde(default)]
    pub parts: Vec<Part>,
}

/// Whose words a row leaves out: it is of them, or of an answer that was told of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Withheld {
    /// A care turn's (contract 0.121).
    Care,
    /// Words said before something was forgotten: they may name it.
    Forgot,
    /// An answer's that was given a sign-in's code or account to say (contract 0.235).
    SignIn,
    /// The answer is about a wish made in confidence, or a change to one.
    BetweenUs,
    /// A skill read aloud from a private account (0.500).
    PrivateRead,
}

/// A long text that seldom changes, kept once where rows name it: a row has `{"part": is}` in its
/// place.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// A hash of the text.
    pub is: String,
    pub text: String,
}

/// Its id and size only.
impl std::fmt::Debug for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Row({} {}, {} words)",
            self.id,
            self.what,
            self.words.len()
        )
    }
}

/// Its hash only.
impl std::fmt::Debug for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Part({}, {} bytes)", self.is, self.text.len())
    }
}

impl Row {
    /// Its own sense: ids and codes in short plain characters, and no words where they are withheld.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        let plain = |text: &str, most: usize| {
            (1..=most).contains(&text.len())
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
        };
        if !crate::is_id(&self.id) || !plain(&self.what, 32) {
            return crate::invalid("id and what: short plain characters".into());
        }
        if !self.parts.iter().all(|part| plain(&part.is, 64)) {
            return crate::invalid("a part is named by its hash".into());
        }
        if self.withheld.is_some() && !(self.words.is_empty() && self.parts.is_empty()) {
            return crate::invalid("words that are withheld".into());
        }
        Ok(())
    }
}
