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

/// `memory/record_read` (contract 0.126): the rows, to the lamp's own local page alone.
pub const READ_SERVICE: &str = "memory/record_read";
/// Its message type.
pub const READ_TYPE: &str = "pai_msgs/MemoryRecordRead";
/// `pai-peek`, which runs in monitor mode alone: the only program that reads the rows.
pub const READER: &[Writer] = &[Writer::new("pai-peek.service", "pai")];

/// The ids of rows that are of no one thing, each a thing of its own: a line that answered nothing,
/// the person's own light, a stop with no line.
pub const LOOSE: [&str; 3] = ["voice", "light", "stop"];

/// What is read: one of the two.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// All there is of the thing this id is of, from what began it to what came of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The latest things that ended before this, on the wall clock, without what the model was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_ms: Option<u64>,
}

/// The answer's attachment. No `Debug`: it holds people's words.
#[derive(Default, Serialize, Deserialize)]
pub struct Shown {
    /// The latest thing first; each has its rows in the order they came.
    pub things: Vec<Vec<Map<String, Value>>>,
    /// The long texts the rows name, by their hash.
    #[serde(default)]
    pub parts: Map<String, Value>,
    /// There is more: older things, or words that didn't fit.
    #[serde(default)]
    pub more: bool,
}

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
