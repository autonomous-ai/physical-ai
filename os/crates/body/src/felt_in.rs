//! What the lamp feels, read from `mood/state`, for the speed and the height
//! of its breath (`crate::breath`). Read from the topic's kept value at most
//! four times a second. Taken only while the state is fresh and the feeling
//! holds; else the lamp breathes as with none. Said by `pai-thought`. On a
//! virtual lamp's scene, a state stamped on the scene's clock is judged by
//! that clock ([`FeltIn::on_scene`]).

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
    /// On a virtual lamp's scene, the bus on its clock ([`Self::on_scene`]).
    scene: Option<Bus>,
    looked: Option<Instant>,
    state: Option<MoodState>,
    /// `state` came on the scene's clock, by its header.
    of_the_scene: bool,
}

impl FeltIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            scene: None,
            looked: None,
            state: None,
            of_the_scene: false,
        }
    }

    /// On a scene, `pai-thought` says `mood/state` on the scene's clock: a
    /// state stamped on that clock is judged by it, and any other by the
    /// host's, so the lamp breathes and sits by what it feels there too. A
    /// real lamp has one clock and no scene.
    pub fn on_scene(mut self, scene: Option<Bus>) -> Self {
        self.scene = scene;
        self
    }

    /// The time the state is judged at: the scene's when it came on the
    /// scene's clock, else `now_us`, the host's.
    fn judged_at(&self, now_us: u64) -> u64 {
        self.scene
            .as_ref()
            .filter(|_| self.of_the_scene)
            .map_or(now_us, |scene| scene.now().monotonic_us)
    }

    /// What the lamp feels at `now_us`. Never waits longer than a file read.
    pub fn felt(&mut self, now_us: u64) -> Option<Dials> {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            let said = self.bus.latest(MoodState::TOPIC).ok().flatten();
            // The header names the clock; the state's own stamp names the
            // host's boot, on a scene too.
            self.of_the_scene = said.as_ref().is_some_and(|message| {
                message.header.clock.is_some()
                    && message.header.clock.as_deref()
                        == self.scene.as_ref().and_then(|scene| scene.this_boot())
            });
            self.state = said.and_then(|message| message.parse().ok());
        }
        self.state
            .as_ref()
            .and_then(|state| felt_at(state, self.judged_at(now_us)))
    }

    /// The lamp's energy if it feels nothing, from what [`Self::felt`] last
    /// read.
    pub fn rest(&self, now_us: u64) -> Option<f32> {
        self.state
            .as_ref()
            .and_then(|state| rest_at(state, self.judged_at(now_us)))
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

    /// On a scene, what the lamp feels is said on the scene's clock and
    /// judged by it. By the host's it is old, and the lamp never sat in a
    /// posture there.
    #[test]
    fn on_a_scene_a_feeling_stamped_on_its_clock_is_judged_by_it() {
        let root =
            std::env::temp_dir().join(format!("lamp-body-felt-scene-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let host = Bus::new(&root).unwrap();
        // A scene a few seconds in, on a clock of its own.
        let scene_now = 4_000_000;
        let scene = Bus::new(&root)
            .unwrap()
            .clocks(|| 1_000, move || scene_now)
            .boot_id(Some("scene-felt-test"));
        let say = |bus: &Bus, at_us: u64, felt: serde_json::Value| {
            let mut mood = bus
                .publisher(MoodState::TOPIC, pai_bus::Kind::Latest, "thought")
                .unwrap();
            mood.stamp_monotonic_clock();
            mood.publish_json(
                at_us,
                &serde_json::json!({
                    // As `pai-thought` says it: the host's boot, on a scene too.
                    "stamp": {"clock_id": "boot", "at_us": at_us, "sequence": 1},
                    "session_id": "s", "awake": 1.0, "energy": 0.5, "warmth": 0.5,
                    "asleep": false, "familiarity": "unknown", "felt": felt,
                }),
            )
            .unwrap();
        };
        // The host's clock, a minute ahead of what the scene said.
        let host_now = 64_000_000;
        say(&scene, scene_now - 100_000, serde_json::Value::Null);
        let mut host_only = FeltIn::on(host.clone());
        assert_eq!(host_only.felt(host_now), None);
        assert_eq!(host_only.rest(host_now), None, "old by the host's clock");
        let mut on_scene = FeltIn::on(host.clone()).on_scene(Some(scene.clone()));
        assert_eq!(on_scene.felt(host_now), None);
        assert_eq!(on_scene.rest(host_now), Some(0.5));
        let happy = serde_json::json!({"kind": "happy", "until_us": scene_now + 1_000_000});
        say(&scene, scene_now - 100_000, happy);
        let mut on_scene = FeltIn::on(host.clone()).on_scene(Some(scene.clone()));
        assert_eq!(
            on_scene.felt(host_now),
            Some(pai_msgs::FeltKind::Happy.dials())
        );
        assert_eq!(on_scene.rest(host_now), None, "it feels something");
        // Said on the host's clock, the host's judges it, on a scene too.
        say(&host, host_now - 100_000, serde_json::Value::Null);
        let mut on_scene = FeltIn::on(host.clone()).on_scene(Some(scene));
        assert_eq!(on_scene.felt(host_now), None);
        assert_eq!(on_scene.rest(host_now), Some(0.5));
        let _ = std::fs::remove_dir_all(root);
    }
}
