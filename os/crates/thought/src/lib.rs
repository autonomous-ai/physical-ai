//! `pai-thought`: the stream, Brain v3's own small loop (the Dec 22 build, piece 2, #11876
//! c7959402467). One conversation with the model, kept open all day; a step at once on a change
//! and on the clock while awake; each step's record published on `thought/step`
//! (`docs/thought.md`).
pub mod day;
pub mod lessons;
pub mod record;
pub mod route;
pub mod stream;

#[cfg(test)]
mod tests;
