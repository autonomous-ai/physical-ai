//! Whether `pai-act` is there to choose what the lamp does (`act/now`,
//! `pai_msgs::ActNow`, contract 0.119): said each second, and good for three
//! ([`ActNow::LASTS`]). One gone stale, or never said, is a `pai-act` that is
//! gone: a `stand` or a `fold` asked before that holds no longer, and the body
//! goes by its own clocks. As it goes, what is under way ends ([`ActIn::left`]):
//! nobody is left to end it. The voice reads it here too. What `act/now` says is
//! not read.

use pai_bus::{Bus, Message};
use pai_msgs::ActNow;
use std::time::{Duration, Instant};

/// One file read ten times a second at most, as `crate::presence_in`.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// Whether `message`, read at `now_us` (this boot's monotonic clock), is of a
/// `pai-act` that runs.
fn fresh(message: &Message, now_us: u64) -> bool {
    !message.expired
        && now_us
            .checked_sub(message.header.at_us)
            .is_some_and(|age| age <= ActNow::LASTS.as_micros() as u64)
}

/// The body's end of `act/now`.
pub struct ActIn {
    bus: Bus,
    /// On a virtual lamp's scene, the bus on its clock.
    scene: Option<Bus>,
    looked: Option<Instant>,
    gone: bool,
    /// It was there when [`Self::left`] last looked.
    there: bool,
}

impl ActIn {
    pub fn on(bus: Bus, scene: Option<Bus>) -> Self {
        Self {
            bus,
            scene,
            looked: None,
            gone: true,
            there: false,
        }
    }

    /// Whether `pai-act` is gone, as last read. Never waits longer than a file
    /// read.
    pub fn gone(&mut self) -> bool {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            let mut now_us = pai_ipc::monotonic_us();
            let mut said = self.bus.latest(ActNow::TOPIC).ok().flatten();
            if let Some(scene) = &self.scene
                && let Some(message) = said.as_mut()
                && message.header.clock.is_some()
                && message.header.clock.as_deref() == scene.this_boot()
            {
                let now = scene.now();
                message.expired = message.header.expired_by(&now);
                now_us = now.monotonic_us;
            }
            self.gone = !said.is_some_and(|message| fresh(&message, now_us));
        }
        self.gone
    }

    /// Whether `pai-act` went since the last look: it was there, and is gone.
    /// Said once each time, and never for one that wasn't there yet.
    pub fn left(&mut self) -> bool {
        let there = !self.gone();
        std::mem::replace(&mut self.there, there) && !there
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Never said, it is gone; said, it is there for as long as that is good.
    #[test]
    fn act_is_gone_when_it_has_said_nothing_for_three_seconds() {
        let root = std::env::temp_dir().join(format!("body-act-in-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        assert!(ActIn::on(bus.clone(), None).gone());
        let mut out = bus
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        let at = pai_ipc::monotonic_us();
        out.publish_json(at, &serde_json::json!({})).unwrap();
        assert!(!ActIn::on(bus.clone(), None).gone());
        let message = bus.latest(ActNow::TOPIC).unwrap().unwrap();
        let lasts = ActNow::LASTS.as_micros() as u64;
        assert!(fresh(&message, at + lasts));
        assert!(!fresh(&message, at + lasts + 1));
        assert!(!fresh(&message, at - 1), "from the future");
        let _ = std::fs::remove_dir_all(root);
    }

    /// It goes once each time it goes, however it went: one that hangs says no more either.
    #[test]
    fn act_leaves_once_each_time_it_goes() {
        let root = std::env::temp_dir().join(format!("body-act-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut act = ActIn::on(bus.clone(), None);
        assert!(!act.left(), "not there yet");
        let mut out = bus
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        let old = ActNow::LASTS.as_micros() as u64 + 1;
        for _ in 0..2 {
            for (at_us, left) in [(0, false), (old, true), (old, false)] {
                let at = pai_ipc::monotonic_us() - at_us;
                out.publish_json(at, &serde_json::json!({})).unwrap();
                std::thread::sleep(LOOK_EVERY);
                assert_eq!(act.left(), left);
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
