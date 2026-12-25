//! What the lamp feels, for the speed and the height of its breath (`crate::breath`):
//! `world/state`'s `self.mood`, which `pai-expression` holds. Read from the topic's kept value at
//! most four times a second. Taken only while the world is fresh and the feeling holds; else the
//! lamp breathes as with none. On a virtual lamp's scene, a value stamped on the scene's clock is
//! judged by that clock ([`FeltIn::on_scene`]).

use pai_bus::Bus;
use pai_msgs::{Dials, Felt, Mood, WorldState};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_millis(250);

/// The body's end of `self.mood`.
pub struct FeltIn {
    bus: Bus,
    /// On a virtual lamp's scene, the bus on its clock ([`Self::on_scene`]).
    scene: Option<Bus>,
    looked: Option<Instant>,
    /// The mood of a fresh world.
    mood: Option<Mood>,
    /// It came on the scene's clock, by its header.
    of_the_scene: bool,
}

impl FeltIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            scene: None,
            looked: None,
            mood: None,
            of_the_scene: false,
        }
    }

    /// On a scene, `pai-world` stamps on the scene's clock: a value stamped on that clock is judged
    /// by it, and any other by the host's, so the lamp breathes and sits by what it feels there
    /// too. A real lamp has one clock and no scene.
    pub fn on_scene(mut self, scene: Option<Bus>) -> Self {
        self.scene = scene;
        self
    }

    /// The time the feeling is judged at: the scene's when it came on the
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
            let mut said = self.bus.latest(WorldState::TOPIC).ok().flatten();
            self.of_the_scene = false;
            if let Some(scene) = &self.scene
                && let Some(message) = said.as_mut()
                && message.header.clock.is_some()
                && message.header.clock.as_deref() == scene.this_boot()
            {
                message.expired = message.header.expired_by(&scene.now());
                self.of_the_scene = true;
            }
            self.mood = said.as_ref().and_then(Mood::in_world);
        }
        self.mood
            .as_ref()?
            .felt_at(self.judged_at(now_us))
            .map(Felt::dials)
    }

    /// The lamp's energy if it feels nothing, from what [`Self::felt`] last read: how it sits at
    /// rest (`crate::rest`). None while it feels something, and with no fresh world.
    pub fn rest(&self, now_us: u64) -> Option<f32> {
        let mood = self.mood.as_ref()?;
        mood.felt_at(self.judged_at(now_us))
            .is_none()
            .then_some(mood.energy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;
    use serde_json::{Value, json};

    fn world(felt: Value) -> Value {
        json!({"self": {"mood": {
            "energy": 0.5, "warmth": 0.5,
            "breath": {"phase": 0.0, "pace": 1.0, "at_us": 1}, "felt": felt,
        }}})
    }

    fn say(bus: &Bus, at_us: u64, felt: Value) {
        let mut out = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        out.stamp_monotonic_clock();
        out.publish_json(at_us, &world(felt)).unwrap();
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let root =
            std::env::temp_dir().join(format!("lamp-body-felt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_feeling_counts_while_its_world_is_fresh_and_it_holds() {
        let root = folder("fresh");
        let bus = Bus::new(&root).unwrap();
        let now = pai_ipc::monotonic_us();
        let happy = json!({"kind": "happy", "until_us": now + 5_000_000});
        say(&bus, now, happy);
        let mut felt = FeltIn::on(bus.clone());
        assert_eq!(felt.felt(now), Some(FeltKind::Happy.dials()));
        assert_eq!(felt.rest(now), None, "it feels something");
        assert_eq!(felt.felt(now + 5_000_000), None, "it no longer holds");
        assert_eq!(felt.rest(now + 5_000_000), Some(0.5));
        say(&bus, now, Value::Null);
        let mut calm = FeltIn::on(bus.clone());
        assert_eq!((calm.felt(now), calm.rest(now)), (None, Some(0.5)));
        let old = now.saturating_sub(WorldState::LASTS.as_micros() as u64 + 1_000_000);
        say(
            &bus,
            old,
            json!({"kind": "sad", "until_us": now + 5_000_000}),
        );
        let mut gone = FeltIn::on(bus);
        assert_eq!((gone.felt(now), gone.rest(now)), (None, None), "it is old");
        let _ = std::fs::remove_dir_all(root);
    }

    /// On a scene, the world is said on the scene's clock and judged by it. By the host's it is
    /// old, and the lamp never sat in a posture there.
    #[test]
    fn on_a_scene_a_feeling_stamped_on_its_clock_is_judged_by_it() {
        let root = folder("scene");
        let host = Bus::new(&root).unwrap();
        // A scene a few seconds in, on a clock of its own.
        let scene_now = 4_000_000;
        let scene = Bus::new(&root)
            .unwrap()
            .clocks(|| 1_000, move || scene_now)
            .boot_id(Some("scene-felt-test"));
        // The host's clock, a minute ahead of what the scene said.
        let host_now = 64_000_000;
        say(&scene, scene_now - 100_000, Value::Null);
        let mut on_scene = FeltIn::on(host.clone()).on_scene(Some(scene.clone()));
        assert_eq!(on_scene.felt(host_now), None);
        assert_eq!(on_scene.rest(host_now), Some(0.5));
        let happy = json!({"kind": "happy", "until_us": scene_now + 1_000_000});
        say(&scene, scene_now - 100_000, happy);
        let mut on_scene = FeltIn::on(host).on_scene(Some(scene));
        assert_eq!(on_scene.felt(host_now), Some(FeltKind::Happy.dials()));
        assert_eq!(on_scene.rest(host_now), None, "it feels something");
        let _ = std::fs::remove_dir_all(root);
    }
}
