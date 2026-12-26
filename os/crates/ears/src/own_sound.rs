//! When the lamp itself sounds, by what left for its loudspeaker (`speaker/played`): its words, and
//! as much a "hm?" to a tap, an act's music or a timer's ring, of which the voice's state says
//! nothing. What the room microphone hears then is no sound of the room's.
use pai_msgs::{PlayedEnd, SpeakerPlayed};

/// `speaker/played` is told as often as this while something sounds.
const STRETCH_US: u64 = SpeakerPlayed::STRETCH.as_micros() as u64;

#[derive(Clone, Copy, Debug, Default)]
pub struct OwnSound {
    /// Sound of its own is known up to here, on the lamp's clock.
    until_us: u64,
}

impl OwnSound {
    /// What sounded, and what comes right after it, read at `now_us`. A drop takes back what was to
    /// come. Silence it plays is no sound. However far on its clock is, it holds for no longer than
    /// one message can tell of, so that nothing makes the room deaf.
    pub fn played(&mut self, played: &SpeakerPlayed, now_us: u64) {
        if played.ended == Some(PlayedEnd::Dropped) {
            self.until_us = self.until_us.min(played.end_us);
        }
        let coming = played.coming.iter().rposition(|level| *level > 0.0);
        let sounds_us = match coming {
            Some(last) => (last as u64 + 1) * STRETCH_US,
            None if played.level > 0.0 => 0,
            None => return,
        };
        let most_us = now_us.saturating_add(2 * SpeakerPlayed::COMING_MOST as u64 * STRETCH_US);
        let until_us = played.end_us.saturating_add(sounds_us).min(most_us);
        self.until_us = self.until_us.max(until_us);
    }

    /// Until when it sounds, as far as is known: the next word of it is a stretch away at most, and
    /// one more on its way here.
    pub fn until_us(&self) -> u64 {
        self.until_us.saturating_add(2 * STRETCH_US)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000;

    fn played(end_ms: u64, level: f32, coming: &[f32], ended: Option<PlayedEnd>) -> SpeakerPlayed {
        SpeakerPlayed {
            of: Some("a".into()),
            from: 0,
            to: 480,
            start_us: (end_ms - 20) * MS,
            end_us: end_ms * MS,
            level,
            coming: coming.to_vec(),
            ended,
        }
    }

    #[test]
    fn it_sounds_from_what_was_played_to_the_end_of_what_is_coming() {
        let mut own = OwnSound::default();
        own.played(&played(1_000, 0.0, &[], None), 1_000 * MS);
        assert_eq!(own.until_us(), 40 * MS, "silence it plays");
        own.played(&played(1_020, 0.0, &[0.0, 0.3, 0.2, 0.0], None), 1_020 * MS);
        assert_eq!(
            own.until_us(),
            1_120 * MS,
            "80 ms on, before any of it sounds"
        );
        own.played(&played(1_080, 0.2, &[0.0], None), 1_080 * MS);
        assert_eq!(own.until_us(), 1_120 * MS);
        own.played(&played(1_100, 0.2, &[0.4; 10], None), 1_100 * MS);
        assert_eq!(own.until_us(), 1_340 * MS);
        own.played(
            &played(1_120, 0.4, &[], Some(PlayedEnd::Dropped)),
            1_120 * MS,
        );
        assert_eq!(own.until_us(), 1_160 * MS, "a drop takes back the rest");
        own.played(&played(90_000, 0.4, &[], None), 1_140 * MS);
        assert_eq!(own.until_us(), 1_580 * MS, "a clock of another's");
    }
}
