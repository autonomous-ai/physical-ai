//! `pai-sound`: the speaker, microphone 2, and the canceller that takes the one out of the other
//! (`docs/hear-and-speak.md`). It plays what `speaker/play` gives it and says what has really sounded; it says what the
//! microphone heard, with the lamp's own sound taken out. It knows nothing of words, lines or talks, and never decides
//! whether something may be said.
//!
//! The speaker has a thread of its own ([`card`]), so nothing the canceller does can make a gap in a word. It passes
//! every sample the card took to the microphone's ([`microphone`]), silence too. The rest ([`serve`]) is the bus.
pub mod amp;
pub mod card;
pub mod microphone;
pub mod pair;
pub mod player;
pub mod reference;
pub mod serve;
pub mod speaker_check;
pub mod virtual_lamp;
pub mod volume;

/// A device that isn't there is tried again this often.
const AGAIN: std::time::Duration = std::time::Duration::from_millis(250);

fn log(line: &str) {
    eprintln!("pai-sound: {line}");
}
