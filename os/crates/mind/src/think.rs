//! The thinking half of `pai-mind`: the stream, Brain v3's own small loop (the Dec 22 build, piece 2, #11876
//! c7959402467). One conversation with the model, kept open all day; a step at once on a change
//! and on the clock while awake; each step's record published on `thought/step`
//! (`docs/thought.md`).
pub mod attends;
pub mod day;
mod day_rows;
pub mod describe;
pub mod door;
pub mod find;
pub mod glimpse;
pub mod moment;
pub mod record;
pub mod rest;
pub mod route;
pub mod run;
pub mod seen;
pub mod stream;
pub mod thinking;

/// Why the thinking can't go on, in words for the journal.
pub type Failed = String;

#[cfg(test)]
mod tests;
