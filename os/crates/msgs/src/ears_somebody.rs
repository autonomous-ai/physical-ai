//! `ears/somebody`: is there a voice in this sound? A private call (`docs/bus.md`, "Private
//! calls"), its sound an attachment. `pai-hear` asks it about a line that is over, and says the
//! answer beside the line's words; `pai-ears` has the sound model. It is a fact for whoever judges
//! the line: neither of the two compares it with anything.
use crate::{Invalid, invalid};
use pai_bus::Writer;
use serde::{Deserialize, Serialize};

/// The call. The request's body is `{}`. Its attachment is the sound: 16 kHz, one channel, S16LE.
/// An error is one of [`Self::NO_SOUND`], [`Self::NO_MODEL`], [`Self::NOT_NOW`] and
/// [`Self::FAILED`].
pub struct EarsSomebody;

impl EarsSomebody {
    pub const NAME: &'static str = "ears/somebody";
    pub const STEM: &'static str = "pai_msgs/EarsSomebody";
    pub const CALLERS: &'static [Writer] = &[Writer::new("pai-hear.service", "pai")];
    pub const SERVER: &'static [Writer] = &[Writer::new("pai-ears.service", "pai")];
    /// No sound came with the call, or it isn't whole samples.
    pub const NO_SOUND: &'static str = "no_sound";
    /// The lamp has no sound model.
    pub const NO_MODEL: &'static str = "no_model";
    /// The microphones are muted, or there is no yes to room sounds.
    pub const NOT_NOW: &'static str = "not_now";
    /// The model gave no answer.
    pub const FAILED: &'static str = "failed";
}

/// The answer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Somebody {
    /// How sure the model is that somebody speaks, 0 to 1, in the second of the sound where it is
    /// surest. The lamp's own voice is a voice too.
    pub sure: f32,
}

impl Somebody {
    pub fn check(&self) -> Result<(), Invalid> {
        if !(0.0..=1.0).contains(&self.sure) {
            return invalid("sure is from 0 to 1".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_how_sure_from_0_to_1() {
        assert_eq!(
            serde_json::to_string(&Somebody { sure: 0.5 }).unwrap(),
            r#"{"sure":0.5}"#
        );
        for (sure, good) in [
            (0.0, true),
            (1.0, true),
            (-0.1, false),
            (1.1, false),
            (f32::NAN, false),
        ] {
            assert_eq!(Somebody { sure }.check().is_ok(), good, "{sure}");
        }
    }
}
