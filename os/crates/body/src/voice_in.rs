//! What the voice is doing (`voice/state`): the body listens, thinks and
//! speaks by it, as the ring of light does. The voice judges once whether a
//! line is for the lamp, and says nothing of one nobody called it with, so
//! its own motor heard as a voice does not end what the body plays (#12964).
//! A remark of the lamp's own is no talk (`VoiceState::remark`): nobody spoke
//! to it, so the body stays at rest under it. The move that comes with the
//! words goes on, somebody who calls it then is looked at, and a folded lamp
//! isn't stood up by its own words.
//! Looked at once a step and never waited for, from the program that speaks alone.

use crate::gesture::Mood;
use pai_bus::{Bus, Subscriber, Writer};
use pai_msgs::{Voice, VoiceState};
use std::{io, time::Duration};

/// Who says it: `pai-speak`, and `pai-voice` until it goes. Only one of them runs.
pub const WRITERS: &[Writer] = &[
    Writer::new("pai-voice.service", "root"),
    Writer::new("pai-speak.service", "pai"),
];
/// How long a state is good for after it was last heard. The voice says it
/// each second; a voice that died speaking lets the head go.
pub const LASTS: Duration = Duration::from_secs(3);

/// The last word of the voice, and when it came, on the body's own clock.
#[derive(Debug, Default)]
pub struct Kept(Option<(VoiceState, u64)>);

impl Kept {
    pub fn take(&mut self, state: VoiceState, now_us: u64) {
        self.0 = Some((state, now_us));
    }

    /// The mood it asks for, or none when the voice hasn't been heard.
    pub fn mood(&self, now_us: u64) -> Option<Mood> {
        self.0
            .filter(|(_, at)| now_us.saturating_sub(*at) < LASTS.as_micros() as u64)
            .map(|(voice, _)| match voice.state {
                _ if voice.remark => Mood::Resting,
                Voice::Resting => Mood::Resting,
                Voice::Listening => Mood::Listening,
                Voice::Thinking => Mood::Thinking,
                Voice::Speaking => Mood::Speaking,
            })
    }
}

/// The body's end of `voice/state`.
pub struct VoiceIn {
    /// On a lamp one; on a virtual lamp's scene also the scene's clock,
    /// which its voice stamps by.
    inputs: Vec<Subscriber>,
    kept: Kept,
}

impl VoiceIn {
    pub fn on(host: &Bus, scene: Option<&Bus>) -> io::Result<Self> {
        let inputs = std::iter::once(host)
            .chain(scene)
            .map(|bus| {
                let (topic, kind) = (VoiceState::TOPIC, VoiceState::TYPE);
                bus.subscribe_from(topic, crate::bus_out::SOURCE, kind, WRITERS)
            })
            .collect::<io::Result<_>>()?;
        Ok(Self {
            inputs,
            kept: Kept::default(),
        })
    }

    /// The mood now. Never waits.
    pub fn mood(&mut self, now_us: u64) -> Option<Mood> {
        for input in &mut self.inputs {
            for _ in 0..8 {
                let Ok(Some(message)) = input.recv(Duration::ZERO) else {
                    break;
                };
                if let Ok(state) = message.parse() {
                    self.kept.take(state, now_us);
                }
            }
        }
        self.kept.mood(now_us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The writer is the unit as it is installed, by the user it runs as.
    #[test]
    fn the_program_that_speaks_is_named_as_its_unit_has_it() {
        let unit = include_str!("../../../deploy/product/pai-speak.service");
        let user = unit.lines().find_map(|line| line.strip_prefix("User="));
        let speaks = WRITERS.iter().find(|w| w.unit == "pai-speak.service");
        assert_eq!(speaks.map(|w| w.user), user);
        assert!(user.is_some());
    }

    #[test]
    fn the_body_does_what_the_voice_says_until_the_voice_is_gone() {
        let mut kept = Kept::default();
        assert_eq!(kept.mood(0), None);
        for (state, mood) in [
            (Voice::Listening, Mood::Listening),
            (Voice::Thinking, Mood::Thinking),
            (Voice::Speaking, Mood::Speaking),
            (Voice::Resting, Mood::Resting),
        ] {
            kept.take(VoiceState::of(state), 1_000_000);
            assert_eq!(kept.mood(1_000_000), Some(mood));
            // One word lost on the way is not a voice gone.
            assert_eq!(kept.mood(3_500_000), Some(mood));
            assert_eq!(kept.mood(4_000_000), None);
        }
    }

    #[test]
    fn a_remark_of_its_own_is_rest_to_the_body_and_an_answer_is_a_talk() {
        let mut kept = Kept::default();
        let speaking = VoiceState::of(Voice::Speaking);
        let remark = VoiceState {
            remark: true,
            ..speaking
        };
        for (said, mood) in [
            (remark, Mood::Resting),
            // It stands still as somebody speaks: still no talk.
            (
                VoiceState {
                    state: Voice::Listening,
                    holds: true,
                    ..remark
                },
                Mood::Resting,
            ),
            // What they say is for the lamp, and is answered.
            (VoiceState::of(Voice::Listening), Mood::Listening),
            (speaking, Mood::Speaking),
            // From one to the other, with no rest between them.
            (remark, Mood::Resting),
            (speaking, Mood::Speaking),
        ] {
            kept.take(said, 1_000_000);
            assert_eq!(kept.mood(1_000_000), Some(mood), "{said:?}");
        }
    }
}
