//! The self-test's check of the loudspeaker (docs/speaker-check.md): what microphone 2 made of the last time the lamp
//! spoke. Nothing is played for it. Asked on `selftest/speaker/request`, answered at once on `selftest/speaker`.
use crate::{log, microphone::Block, serve::NAME};
use pai_audio::speaker_check::{Turns, verdict};
use pai_bus::{Bus, Publisher, Subscriber, monotonic_us};
use pai_msgs::{SpeakerCheck, SpeakerCheckRequest};
use std::{io, time::Duration};

pub struct Check {
    requests: Subscriber,
    answers: Publisher,
    turns: Turns,
}

impl Check {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        let asked = (SpeakerCheckRequest::TOPIC, SpeakerCheckRequest::TYPE);
        Ok(Self {
            requests: bus.subscribe_typed(asked.0, NAME, asked.1)?,
            answers: bus.publisher_declared(
                SpeakerCheck::TOPIC,
                &SpeakerCheck::declaration(),
                NAME,
            )?,
            turns: Turns::default(),
        })
    }

    /// Each block the microphone gives.
    pub fn hears(&mut self, block: &Block) {
        if block.begins {
            self.turns.broken();
        }
        if let Some(echo) = &block.echo {
            self.turns.observe(echo, block.at_us);
        }
    }

    /// Answers a request that waits. A failure is this check's own and stops no sound.
    pub fn answers(&mut self) {
        if let Err(error) = self.answer() {
            log(&format!("{}: {error}", SpeakerCheck::TOPIC));
        }
    }

    fn answer(&mut self) -> io::Result<()> {
        let Some(message) = self.requests.recv(Duration::ZERO)? else {
            return Ok(());
        };
        if message.expired {
            return Ok(());
        }
        let request: SpeakerCheckRequest = message.parse()?;
        let now = monotonic_us();
        let refused = request.check().err();
        let last = self.turns.last().filter(|_| refused.is_none());
        let (verdict, reason) = match refused {
            Some(why) => ("not_checked", why.0),
            None => verdict(last),
        };
        self.answers.publish_json(
            now,
            &SpeakerCheck {
                id: request.id,
                verdict: verdict.into(),
                reason,
                rise_db: last.map(|turn| turn.rise_db),
                delay_ms: None,
                cancelled_db: last.map(|turn| turn.cancelled_db),
                cancelled_median_db: last.map(|turn| turn.cancelled_median_db),
                cancelled_lower_bound: last.map(|turn| turn.lower_bound),
                turn_age_s: last
                    .map(|turn| (now.saturating_sub(turn.ended_at_us) / 1_000_000) as u32),
            },
        )?;
        Ok(())
    }
}
