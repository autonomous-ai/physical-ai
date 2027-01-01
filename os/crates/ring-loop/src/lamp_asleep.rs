//! Whether the lamp sleeps, for the ring: by `world/state`'s `signals.now.asleep`. While the world is silent, by `expression/state` itself, from which the world has it:
//! the night's face and an update's look ([`crate::ring_night`], [`crate::ring_update`]) go on as it begins anew.
use pai_bus::{Bus, Subscriber};
use pai_msgs::{ExpressionState, WorldState};
use serde::Deserialize;
use std::time::Duration;

/// What `world/state` says of it, and no more of the world.
#[derive(Deserialize)]
struct Said {
    #[serde(default)]
    signals: Signals,
}

#[derive(Default, Deserialize)]
struct Signals {
    #[serde(default)]
    now: Now,
}

#[derive(Default, Deserialize)]
struct Now {
    #[serde(default)]
    asleep: Option<bool>,
}

pub struct LampAsleep {
    bus: Bus,
    /// None where it can't be listened to: then its own topic says it alone.
    states: Option<Subscriber>,
    /// The last, and until when it is good.
    last: Option<(Option<bool>, u64)>,
}

impl LampAsleep {
    /// `name` is the one it listens under, another one for each that asks.
    pub fn on(bus: Bus, name: &str) -> Self {
        let states = bus.subscribe_typed(WorldState::TOPIC, name, WorldState::TYPE);
        let states = states
            .inspect_err(|error| {
                eprintln!("pai-light ring: asleep or not, by the world, isn't read: {error}")
            })
            .ok();
        Self {
            bus,
            states,
            last: None,
        }
    }

    /// Whether it sleeps now. Nobody who says so is no sleep.
    pub fn now(&mut self) -> bool {
        let now_us = pai_ipc::monotonic_us();
        self.by_the_world(now_us).unwrap_or_else(|| {
            let own = self.bus.latest(ExpressionState::TOPIC).ok().flatten();
            own.is_some_and(|own| crate::ring_night::asleep_in(&own, now_us))
        })
    }

    /// Whether the lamp sleeps, by the world as it stands at `now_us`; none while it doesn't say, which is
    /// never taken for "awake": read at a wrong place it would agree with a lamp that's awake for ever (Light and Welcome, #13392).
    fn by_the_world(&mut self, now_us: u64) -> Option<bool> {
        let Some(states) = &mut self.states else {
            return None;
        };
        while let Ok(Some(state)) = states.recv(Duration::ZERO) {
            if state.header.source == WorldState::SOURCE
                && !state.expired
                && let Ok(said) = state.parse::<Said>()
            {
                let lasts_us = WorldState::LASTS.as_micros() as u64;
                self.last = Some((said.signals.now.asleep, now_us + lasts_us));
            }
        }
        self.last
            .filter(|(_, until_us)| now_us < *until_us)
            .and_then(|(asleep, _)| asleep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring_night::tests::state;
    use pai_msgs::WorldNow;

    /// Read from what `pai-world` itself says, by its own type. Its word decides, also against the topic it has it from; where it says nothing, that one.
    #[test]
    fn the_world_says_whether_it_sleeps_and_its_own_topic_while_that_is_silent() {
        let root = std::env::temp_dir().join(format!("ring-asleep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut lamp = LampAsleep::on(bus.clone(), "test");
        assert!(!lamp.now(), "nobody says so");
        let now_us = pai_ipc::monotonic_us;
        let mut own = bus
            .publisher_declared(
                ExpressionState::TOPIC,
                &ExpressionState::declaration(),
                ExpressionState::SOURCE,
            )
            .unwrap();
        own.publish_json(now_us(), &state(Some(true), true))
            .unwrap();
        assert!(lamp.now(), "the world hasn't said anything yet");
        let mut world = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        let mut says = |asleep| {
            let now = WorldNow {
                asleep,
                ..WorldNow::default()
            };
            world
                .publish_json(now_us(), &serde_json::json!({"signals": {"now": now}}))
                .unwrap();
        };
        for (by_the_world, by_its_own, sleeps) in [
            (Some(false), true, false),
            (Some(true), false, true),
            (None, true, true),
            (None, false, false),
        ] {
            own.publish_json(now_us(), &state(Some(by_its_own), true))
                .unwrap();
            says(by_the_world);
            assert_eq!(lamp.now(), sleeps, "{by_the_world:?} {by_its_own}");
        }
        // Its last word holds for as long as the world's do, and no longer.
        says(Some(true));
        assert!(lamp.now());
        let (_, until_us) = lamp.last.unwrap();
        assert_eq!(lamp.by_the_world(until_us - 1), Some(true));
        assert_eq!(lamp.by_the_world(until_us), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `pai-world` is gone for longer than its last word holds, while the lamp sleeps: at no look is it awake.
    #[test]
    fn a_sleeping_lamp_stays_asleep_while_the_world_begins_anew() {
        let root = std::env::temp_dir().join(format!("ring-gap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut lamp = LampAsleep::on(bus.clone(), "test_gap");
        let now_us = pai_ipc::monotonic_us;
        let mut own = bus
            .publisher_declared(
                ExpressionState::TOPIC,
                &ExpressionState::declaration(),
                ExpressionState::SOURCE,
            )
            .unwrap();
        let said = serde_json::json!({"signals": {"now": {"asleep": true}}});
        let begins = || {
            bus.publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap()
        };
        let mut world = begins();
        world.publish_json(now_us(), &said).unwrap();
        drop(world);
        let (mut silent, mut back) = (0, false);
        for look in 0..40 {
            own.publish_json(now_us(), &state(Some(true), true))
                .unwrap();
            if look == 36 {
                begins().publish_json(now_us(), &said).unwrap();
            }
            assert!(lamp.now(), "look {look}");
            silent += u32::from(lamp.by_the_world(now_us()).is_none());
            back = lamp.by_the_world(now_us()).is_some();
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(silent > 5 && back, "{silent}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
