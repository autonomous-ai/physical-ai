//! What the lamp feels, read from `mood/state`, for the speed and the height
//! of its breath (`crate::breath`). Read from the topic's kept value at most
//! four times a second. Taken only while the state is fresh and the feeling
//! holds; else the lamp breathes as with none. Said by `pai-thought`.

use pai_bus::Bus;
use pai_msgs::{Dials, MoodState};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_millis(250);
/// `mood/state` comes every second and is good for this long.
const FRESH_US: u64 = 2_500_000;

/// What `state` says the lamp feels at `now_us`, as its dials.
pub fn felt_at(state: &MoodState, now_us: u64) -> Option<Dials> {
    let fresh = now_us.saturating_sub(state.stamp.at_us) <= FRESH_US;
    state
        .felt
        .as_ref()
        .filter(|felt| fresh && now_us < felt.until_us)
        .map(pai_msgs::Felt::dials)
}

/// The lamp's energy while `state` says it feels nothing at `now_us`: how it
/// sits at rest (`crate::rest`). None while it feels something, and when no
/// fresh state says.
pub fn rest_at(state: &MoodState, now_us: u64) -> Option<f32> {
    let fresh = now_us.saturating_sub(state.stamp.at_us) <= FRESH_US;
    (fresh && felt_at(state, now_us).is_none()).then_some(state.energy)
}

/// The body's end of `mood/state`.
pub struct FeltIn {
    bus: Bus,
    looked: Option<Instant>,
    state: Option<MoodState>,
}

impl FeltIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            looked: None,
            state: None,
        }
    }

    /// What the lamp feels at `now_us`. Never waits longer than a file read.
    pub fn felt(&mut self, now_us: u64) -> Option<Dials> {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            self.state = self
                .bus
                .latest(MoodState::TOPIC)
                .ok()
                .flatten()
                .and_then(|message| message.parse().ok());
        }
        self.state.as_ref().and_then(|state| felt_at(state, now_us))
    }

    /// The lamp's energy if it feels nothing, from what [`Self::felt`] last
    /// read.
    pub fn rest(&self, now_us: u64) -> Option<f32> {
        self.state.as_ref().and_then(|state| rest_at(state, now_us))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feeling_counts_while_its_state_is_fresh_and_it_holds() {
        let state = |felt: serde_json::Value| -> MoodState {
            serde_json::from_value(serde_json::json!({
                "stamp": {"clock_id": "boot", "at_us": 10_000_000, "sequence": 1},
                "session_id": "s", "awake": 1.0, "energy": 0.5, "warmth": 0.5,
                "asleep": false, "familiarity": "unknown", "felt": felt,
            }))
            .unwrap()
        };
        let happy = state(serde_json::json!({"kind": "happy", "until_us": 12_000_000}));
        assert_eq!(
            felt_at(&happy, 11_000_000),
            Some(pai_msgs::FeltKind::Happy.dials())
        );
        assert_eq!(felt_at(&happy, 12_000_000), None, "it no longer holds");
        let long = state(serde_json::json!({"kind": "sad", "until_us": 60_000_000}));
        assert_eq!(
            felt_at(&long, 12_500_000),
            Some(pai_msgs::FeltKind::Sad.dials())
        );
        assert_eq!(felt_at(&long, 12_500_001), None, "its state is old");
        let calm = state(serde_json::Value::Null);
        assert_eq!(felt_at(&calm, 10_000_000), None);
        assert_eq!(rest_at(&calm, 12_500_000), Some(0.5));
        assert_eq!(rest_at(&calm, 12_500_001), None, "its state is old");
        assert_eq!(rest_at(&happy, 11_000_000), None, "it feels something");
        assert_eq!(rest_at(&happy, 12_000_000), Some(0.5));
    }
}
