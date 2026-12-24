//! `pai-lamps`: the lamps on one network, talking (docs/lamps.md). The network and the bookkeeping
//! only: it reports facts and decides nothing.
//!
//! [`link`] is the wire, with no socket and no bus in it: bytes and the time go in, what was heard
//! and what to send come out. `invitations` (its own module) reads the `data` of a message.
pub mod invitations;
pub mod link;
pub mod net;
