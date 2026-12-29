//! `pai-lamps`: the lamps on one network, talking. The network only: it reports facts and decides
//! nothing.
//!
//! [`link`] is the wire, with no socket and no bus in it: bytes and the time go in, what was heard
//! and what to send come out.
// A lamp's programs are release builds, and the comparison's way with words is on no lamp.
#[cfg(all(feature = "compare-words", not(debug_assertions)))]
compile_error!("compare-words is for the comparison on virtual lamps: no release build has it");

pub mod link;
pub mod net;
pub mod speaking;
