//! `pai-speak`: words into sound (`docs/hear-and-speak.md`). It says what it is given, at once, stops
//! when told, and tells what was heard. It doesn't know whether something may be said.
pub mod cut;
pub mod desk;
pub mod door;
pub mod keep;
mod lift;
pub mod own_sound;
mod phonon;
pub mod recording;
pub mod serve;
pub mod service;
pub mod setting;
#[cfg(test)]
mod stand_in;
pub mod talk;
mod took;
pub mod voices;
pub mod way;
