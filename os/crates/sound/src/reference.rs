//! What the speaker played, beside what the microphone heard: one block of the one for each block of the other, so
//! that the canceller can take it out. The two devices have clocks of their own; `pai_audio::drift` follows the
//! difference, as it did in the old voice, whose numbers these are (`tests/as_it_was.rs`).
use pai_audio::{
    CAPTURE_RATE, CAPTURE_SAMPLES, EchoProcessor, RENDER_RATE, RENDER_SAMPLES, RenderBlock, Result,
    drift::{CAPACITY_FRAMES, Controller, Resampler, TARGET_FRAMES},
    duplex::Hearing,
};
use std::collections::VecDeque;

/// What the card took longer ago than this says nothing of what it plays now: it holds 40 ms.
const CARD_HOLDS_US: u64 = 40_000;
/// The most the card can have taken since it last said so, two blocks, for the count of what is in hand.
const SINCE_US: u64 = 20_000;

/// What the speaker's thread tells.
pub enum FromCard {
    /// Its clock begins, and it has played nothing before.
    Starts,
    /// It took these samples, and holds `queued` now, these among them.
    Took {
        at_us: u64,
        queued: usize,
        samples: Vec<i16>,
    },
    /// A line for the journal, printed here and not on the card's thread, where a slow journal would be a gap of its own.
    Says(String),
}

pub struct Reference {
    /// The last samples the card took, to begin from.
    taken: VecDeque<i16>,
    ring: Resampler,
    rate: Controller,
    /// The ring holds what belongs to the microphone's next block.
    in_step: bool,
    at_us: u64,
    queued: usize,
    /// How often the canceller began anew.
    pub begun: u64,
    /// What the speaker played beside the microphone's newest block, where [`Self::step`] knew it.
    pub played: RenderBlock,
}

impl Default for Reference {
    fn default() -> Self {
        Self {
            taken: VecDeque::new(),
            ring: Resampler::default(),
            rate: Controller::default(),
            in_step: false,
            at_us: 0,
            queued: 0,
            begun: 0,
            played: [0; RENDER_SAMPLES],
        }
    }
}

impl Reference {
    pub fn from_card(&mut self, said: FromCard) {
        match said {
            FromCard::Starts => {
                self.in_step = false;
                self.taken.clear();
                // It was silent before.
                self.taken.resize(CAPACITY_FRAMES, 0);
            }
            FromCard::Took {
                at_us,
                queued,
                samples,
            } => {
                (self.at_us, self.queued) = (at_us, queued);
                if self.in_step {
                    self.in_step = self.ring.push(&samples).is_ok();
                }
                let most = self.taken.len() + samples.len();
                self.taken
                    .drain(..most.saturating_sub(CAPACITY_FRAMES).min(self.taken.len()));
                self.taken.extend(samples);
            }
            FromCard::Says(line) => crate::log(&line),
        }
    }

    /// The microphone lost sound, or begins: nothing in the ring belongs to its next block.
    pub fn microphone_begins(&mut self) {
        self.in_step = false;
    }

    /// Begins anew from what the card took last, `since` microseconds ago, `waiting` samples of the microphone's not
    /// read yet. As much in hand as the rate then keeps there, to the nearest block, as the card takes whole ones.
    fn begin(&mut self, waiting: usize, since: u64, echo: &mut EchoProcessor) -> bool {
        let taken_since = (since * u64::from(RENDER_RATE) / 1_000_000) as usize;
        let frames = (TARGET_FRAMES
            + RENDER_SAMPLES
            + waiting * RENDER_RATE as usize / CAPTURE_RATE as usize)
            .saturating_sub(taken_since);
        let frames = (frames + RENDER_SAMPLES / 2) / RENDER_SAMPLES * RENDER_SAMPLES;
        let Some(before) = self.taken.len().checked_sub(frames) else {
            return false;
        };
        let last: Vec<i16> = self.taken.range(before..).copied().collect();
        self.ring.reset();
        if self.ring.push(&last).is_err() {
            return false;
        }
        // The same two clocks as before: what was learned of them holds.
        self.rate.hold();
        self.ring.set_ppm(self.rate.ppm());
        echo.reset();
        echo.read_at(self.rate.ppm());
        self.begun += 1;
        true
    }

    /// Gives the canceller what the speaker played beside the microphone's next block, and says how late the
    /// microphone hears it, in milliseconds. None: that isn't known, as while there is no speaker.
    pub fn step(
        &mut self,
        waiting: usize,
        now_us: u64,
        echo: &mut EchoProcessor,
    ) -> Result<Option<u16>> {
        let since = now_us.saturating_sub(self.at_us);
        self.in_step &= since < CARD_HOLDS_US && self.ring.ready();
        if !self.in_step {
            self.in_step = since < CARD_HOLDS_US && self.begin(waiting, since, echo);
        }
        if !self.in_step {
            return Ok(None);
        }
        let frames = |us: u64| us * u64::from(RENDER_RATE) / 1_000_000;
        let queued = self.queued.saturating_sub(frames(since) as usize);
        let late = queued.saturating_sub(self.ring.unread()) as u64 * 1_000
            / u64::from(RENDER_RATE)
            + waiting as u64 * 1_000 / u64::from(CAPTURE_RATE);
        let mut block = [0; RENDER_SAMPLES];
        if self.ring.take(&mut block).is_err() {
            self.in_step = false;
            return Ok(None);
        }
        echo.render(&block)?;
        self.played = block;
        let owed = since.min(SINCE_US) as f64 * f64::from(RENDER_RATE) / 1e6;
        let ppm = self.rate.observe(self.ring.unread() as f64 + owed);
        self.ring.set_ppm(ppm);
        echo.read_at(ppm);
        Ok(Some(late as u16))
    }

    /// Whether nothing of the lamp's can still be in the room at `now_us`: there is no speaker, or what it took last has
    /// long been played, and rung out.
    pub fn silent(&self, now_us: u64) -> bool {
        let blocks = usize::from(Hearing::EVALUATED.clear_after_blocks);
        let rings = (blocks * CAPTURE_SAMPLES) as u64 * 1_000_000 / u64::from(CAPTURE_RATE);
        now_us.saturating_sub(self.at_us) >= CARD_HOLDS_US + rings
    }

    /// How much faster the speaker's clock is than the microphone's, as far as it is learned.
    pub fn drift_ppm(&self) -> f64 {
        self.rate.steady_ppm()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lamp talks for eight seconds, on a clock 157 ppm faster than the microphone's, and is heard 60 ms later.
    /// Half way the card runs dry and starts again, as after a stall.
    #[test]
    fn the_lamps_own_voice_is_taken_out_and_known() {
        let mut reference = Reference::default();
        let mut echo = EchoProcessor::new(false).with_over_voice();
        let (mut seed, mut smooth) = (5u64, [0f32; 3]);
        let mut talk = move |at: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let mut sample = f32::from((seed >> 48) as i16);
            for stage in &mut smooth {
                *stage += (sample - *stage) * 0.25;
                sample = *stage;
            }
            (sample * (at as f32 / 2_400.0).sin().abs()) as i16
        };
        let begins = 1_000_000;
        let took = |at_us, samples| FromCard::Took {
            at_us,
            queued: 460,
            samples,
        };
        let mut room = VecDeque::from(vec![0i16; 960]);
        let (mut taken, mut told) = (0u64, Vec::new());
        for block in 0..800u64 {
            let now = begins + block * 10_000 + 1_500;
            if block % 400 == 0 {
                reference.from_card(FromCard::Starts);
                for _ in 0..2 {
                    reference.from_card(took(now, vec![0; RENDER_SAMPLES]));
                }
            }
            while begins + taken * 9_998 <= now {
                let from = taken as usize * RENDER_SAMPLES;
                let samples: Vec<i16> = (from..from + RENDER_SAMPLES).map(&mut talk).collect();
                room.extend(
                    samples
                        .chunks_exact(3)
                        .flat_map(|of| [of[0] / 4, of[1] / 8 + of[2] / 8]),
                );
                reference.from_card(took(begins + taken * 9_998, samples));
                taken += 1;
            }
            let heard: Vec<i16> = room.drain(..CAPTURE_SAMPLES).collect();
            let heard = heard.try_into().unwrap();
            let late = reference.step(0, now, &mut echo).unwrap();
            let left = echo.capture(&heard, late.expect("it knows")).unwrap();
            told.push((heard, left, echo.whose()));
        }
        assert_eq!(reference.begun, 2);
        // Never said to be somebody else's: not at the start either, nor while the room rings with what it played before
        // the card stopped.
        assert!(told.iter().all(|block| block.2 != Some(false)));
        for of in [&told[300..400], &told[700..800]] {
            let level = |samples: &mut dyn Iterator<Item = i16>| {
                samples.map(|s| f64::from(s).powi(2)).sum::<f64>().sqrt()
            };
            let heard = level(&mut of.iter().flat_map(|block| block.0));
            let left = level(&mut of.iter().flat_map(|block| block.1));
            assert!(
                left < heard / 10.0,
                "{heard:.0} came in, {left:.0} were left"
            );
            let own = |is| of.iter().filter(|block| block.2 == is).count();
            assert!(own(Some(true)) > 80, "{} of 100", own(Some(true)));
        }
    }

    /// With no speaker, or one that stopped telling, nothing is known, and it says so. What it took last may ring for a
    /// moment yet; then nothing in the room is the lamp's.
    #[test]
    fn a_speaker_that_says_nothing_is_not_known() {
        let mut reference = Reference::default();
        let mut echo = EchoProcessor::new(false);
        assert_eq!(reference.step(0, 1_000_000, &mut echo).unwrap(), None);
        assert!(reference.silent(1_000_000));
        reference.from_card(FromCard::Starts);
        for _ in 0..2 {
            reference.from_card(FromCard::Took {
                at_us: 1_000_000,
                queued: 480,
                samples: vec![0; RENDER_SAMPLES],
            });
        }
        assert!(reference.step(0, 1_005_000, &mut echo).unwrap().is_some());
        assert_eq!(reference.step(0, 1_050_000, &mut echo).unwrap(), None);
        assert!(!reference.silent(1_050_000) && !reference.silent(1_330_000));
        assert!(reference.silent(1_340_000));
    }
}
