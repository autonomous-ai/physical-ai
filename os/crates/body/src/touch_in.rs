//! Whether a hand is on the lamp's head, for what its joints' loads are judged
//! by (`docs/body.md`, "What the roll pushes before it starts"): the kept value
//! of `controls/touch_state`, looked at ten times a second, as often as
//! pai-controls says it.

use pai_bus::Bus;
use pai_msgs::TouchState;

const LOOK_EVERY_US: u64 = 100_000;

/// The touch as last said; None when nothing fresh and valid says it.
pub(crate) fn read(bus: &Bus) -> Option<bool> {
    bus.latest(TouchState::TOPIC)
        .ok()
        .flatten()
        .filter(|message| !message.expired)
        .and_then(|message| message.parse::<TouchState>().ok())
        .and_then(|state| crate::unseat_in::touched(&state))
}

/// The body's end of it on the bus.
pub struct TouchIn {
    bus: Bus,
    looked_us: Option<u64>,
    touched: Option<bool>,
}

impl TouchIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            looked_us: None,
            touched: None,
        }
    }

    /// Whether the head or the button is touched, as last read; None when not
    /// known. Never waits longer than a file read, and never on pai-controls.
    pub fn touched(&mut self, now_us: u64) -> Option<bool> {
        if self
            .looked_us
            .is_none_or(|at| now_us.saturating_sub(at) >= LOOK_EVERY_US)
        {
            self.looked_us = Some(now_us);
            self.touched = read(&self.bus);
        }
        self.touched
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unseat_in::tests::state;
    use std::time::Duration;

    #[test]
    fn a_hand_on_the_head_is_known_while_it_is_said_and_unknown_once_that_is_old() {
        let root = std::env::temp_dir().join(format!("lamp-body-touch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut touch = TouchIn::on(bus.clone());
        assert_eq!(touch.touched(0), None, "nobody has said");
        let mut out = bus
            .publisher_declared(TouchState::TOPIC, &TouchState::declaration(), "controls")
            .unwrap();
        for (at_us, head) in [(LOOK_EVERY_US, true), (3 * LOOK_EVERY_US, false)] {
            out.publish_json(at_us, &state(Some(false), Some(head)))
                .unwrap();
            assert_eq!(touch.touched(at_us), Some(head));
            // Between two looks, as last read.
            assert_eq!(touch.touched(at_us + LOOK_EVERY_US - 1), Some(head));
        }
        // Controls went: what it said last is no touch and no release.
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(touch.touched(9 * LOOK_EVERY_US), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
