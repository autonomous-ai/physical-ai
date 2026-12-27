//! A complete act can depend on several parts. Keep what was installed separate from
//! what can be chosen now. In particular, a light beside a move waits for that move.
use super::{BUS_NAME, STALE_US};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{ActParts, BodyNow, Hand, VoiceState};
use std::time::Duration;

pub(super) struct Reports {
    hand: Subscriber,
    voice: Subscriber,
    held: bool,
    body: Option<u64>,
    light: Option<u64>,
    speaking: Option<u64>,
}

impl Reports {
    pub(super) fn new(bus: &Bus) -> std::io::Result<Self> {
        Ok(Self {
            hand: bus.subscribe_typed(Hand::TOPIC, BUS_NAME, Hand::TYPE)?,
            voice: bus.subscribe_typed(VoiceState::TOPIC, BUS_NAME, VoiceState::TYPE)?,
            held: false,
            body: None,
            light: None,
            speaking: None,
        })
    }

    pub(super) fn body(&mut self, at: u64, now: &BodyNow) {
        self.body = now.arm_seat.is_none().then_some(at);
    }

    pub(super) fn light(&mut self, at: u64) {
        self.light = Some(at);
    }

    pub(super) fn available(&mut self, now: u64, leased: bool, waits: bool) -> ActParts {
        while let Ok(Some(message)) = self.hand.recv(Duration::ZERO) {
            if let Ok(hand) = message.parse::<Hand>() {
                self.held = hand.wanted || hand.pushed;
            }
        }
        while let Ok(Some(message)) = self.voice.recv(Duration::ZERO) {
            if !message.expired && message.parse::<VoiceState>().is_ok() {
                self.speaking = Some(message.header.at_us);
            }
        }
        let fresh = |at: Option<u64>, lasts| at.is_some_and(|at| now.saturating_sub(at) <= lasts);
        ActParts {
            body: !self.held
                && !leased
                && !waits
                && fresh(self.body, BodyNow::LASTS.as_micros() as u64),
            light: fresh(self.light, STALE_US),
            voice: fresh(self.speaking, VoiceState::LASTS.as_micros() as u64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_part_lasts_on_its_own_and_a_hand_or_protective_seat_can_end() {
        let root = std::env::temp_dir().join(format!("parts-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut reports = Reports::new(&bus).unwrap();
        let mut voice = bus
            .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "speak")
            .unwrap();
        let mut hand = bus
            .publisher_declared(Hand::TOPIC, &Hand::declaration(), "body")
            .unwrap();
        let now = pai_ipc::monotonic_us();
        let available = |reports: &mut Reports| reports.available(now, false, false);
        assert_eq!(available(&mut reports), ActParts::default());
        let say = VoiceState::of(pai_msgs::Voice::Resting);
        voice.publish_json(now, &say).unwrap();
        reports.light(now);
        let sound_and_light = ActParts {
            body: false,
            light: true,
            voice: true,
        };
        assert_eq!(available(&mut reports), sound_and_light);
        // The stand can rise from an ordinary fold. Only the protective seat prevents it.
        let ready = serde_json::from_value(json!({"since_us":now,"stand_motion":"still"})).unwrap();
        reports.body(now, &ready);
        assert!(available(&mut reports).body);
        assert!(!reports.available(now, true, false).body);
        assert!(!reports.available(now, false, true).body);
        for (pushed, wanted) in [(true, false), (false, true), (false, false)] {
            hand.publish_json(
                now,
                &Hand {
                    pushed,
                    wanted,
                    since_us: now,
                },
            )
            .unwrap();
            assert_eq!(available(&mut reports).body, !pushed && !wanted);
        }
        let down = serde_json::from_value(json!({"since_us":now,"arm_seat":{"since_us":now,"joint":"elbow","reason":"strained_until_hold","head_hold_us":1}})).unwrap();
        reports.body(now, &down);
        assert_eq!(available(&mut reports), sound_and_light);
        reports.body(now, &ready);
        assert!(available(&mut reports).body);
        let later = now + BodyNow::LASTS.as_micros() as u64 + 1;
        assert_eq!(reports.available(later, false, false), ActParts::default());
        reports.body(later, &ready);
        assert_eq!(
            reports.available(later, false, false),
            ActParts {
                body: true,
                ..ActParts::default()
            }
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
