//! `thought/found` (contract 0.423): the pages of a look-up the thinking made itself, for the voice
//! that tells them. A private call (`docs/bus.md`, "Private calls"), so the web's words are on no topic
//! and in no journal: `pai-thought` keeps them ([`SERVER`]), `pai-mind` alone may ask ([`CALLERS`]).
//!
//! The ask is `{id}`, the look-up a talk names in its [`crate::MindTalk::LOOKED_UP`]; the answer
//! `{query, found_s_ago, results: [{title, url, text, date}]}`, as the talk is told a look-up of its own. A look-up
//! forgotten since, or none of that name, is refused [`GONE`].
use pai_bus::Writer;

/// The service's name on the bus.
pub const SERVICE: &str = "thought/found";
/// Its message type.
pub const TYPE: &str = "pai_msgs/ThoughtFound";
/// `pai-mind`, run as `pai`: the voice's words are its.
pub const CALLERS: &[Writer] = &[Writer::new("pai-mind.service", "pai")];
/// `pai-thought`, run as root: the only server whose answers are taken.
pub const SERVER: &[Writer] = &[Writer::new("pai-thought.service", "root")];
/// The refusal when there is no such look-up, or none any more.
pub const GONE: &str = "gone";
