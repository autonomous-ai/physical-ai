//! The part that hears the lamp's name. See `docs/name.md`.
//!
//! The service that writes down what the lamp hears almost never writes
//! "Lamp": it writes "Milan", "Hey man", "Amen", or leaves the name out.
//! So the lamp cannot tell from that text that it was called. This part
//! listens to the sound itself, for the lamp's name and nothing else.
//!
//! - [`follows`]: whether a block of sound goes on from the last one.
//! - [`hear`]: three small models run every 80 ms over what the
//!   microphone hears, and give a score for "the name was just said".
//! - [`embed`]: the second model's layers worked out once a frame for all
//!   the grids of `--step-ms`, the same numbers at a fraction of the work.
//! - [`pair`]: a small model that listens and a larger one that checks its hits, beside the
//!   three; [`engine`]: how they are run.
//! - [`quiet`]: leading silence for the models and loudness diagnostics.
//! - [`said`]: when a run of scores is one hearing, and what is said of it.
//!
//! It keeps no sound and writes none down: samples are held for about a
//! fifth of a second, until they are the numbers the models work on, and
//! of those the last two seconds' worth are kept.

// Nothing in this library prints: the program does.
#![deny(clippy::print_stderr, clippy::print_stdout, clippy::dbg_macro)]

pub mod asleep;
pub mod beside;
pub mod embed;
pub mod engine;
pub mod follows;
pub mod hear;
pub mod own;
pub mod pair;
pub mod pinned;
pub mod quiet;
pub mod said;
pub mod told;
