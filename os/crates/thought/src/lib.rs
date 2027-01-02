//! `pai-thought`: the stream, Brain v3's own small loop (the Dec 22 build, piece 2, #11876
//! c7959402467). One conversation with the model, kept open all day; a step at once on a change
//! and on the clock while awake; each step's record published on `thought/step`
//! (`docs/thought.md`).
pub mod another;
pub mod back;
pub mod beside;
mod both;
pub mod curious;
pub mod day;
mod day_rows;
pub mod describe;
pub mod face;
pub mod feeling;
pub mod find;
pub mod fits;
pub mod forget;
pub mod glimpse;
pub mod handover;
pub mod linked;
pub mod list;
pub mod lookup;
pub mod moment;
pub mod needed;
pub mod now_by;
pub mod once;
pub mod one_spot;
pub mod parts_beside;
pub mod people;
pub mod person_memory;
pub mod record;
pub mod room_memory;
mod round;
pub mod seen;
pub mod small;
pub mod still;
pub mod stops;
pub mod stream;
mod taken;
pub mod thinking;
pub mod told;
pub mod turning;
mod voices;
pub mod waits;
pub mod weigh;
pub mod who;

/// Why the program can't go on, in words for its journal.
pub type Failed = String;

#[cfg(test)]
mod tests;
