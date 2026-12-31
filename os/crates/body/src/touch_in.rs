//! Whether a hand is on the lamp's head, for the bound its roll is judged by
//! (`docs/body.md`, "What the roll pushes by itself"): the kept value of
//! `controls/touch_state`, looked at ten times a second, as often as
//! pai-controls says it.

use pai_bus::Bus;
use pai_msgs::{TouchSource, TouchState};

const LOOK_EVERY_US: u64 = 100_000;

/// The touch as last said; None when nothing fresh says it.
pub(crate) fn read(bus: &Bus) -> Option<TouchState> {
    bus.latest(TouchState::TOPIC)
        .ok()
        .flatten()
        .filter(|message| !message.expired)
        .and_then(|message| message.parse::<TouchState>().ok())
}

/// Whether a hand is on the head or the button. Nobody only where the head's
/// pads say so and no button is silent: a pad that can't be read may have a
/// hand on it, so that is not known.
fn felt(state: &TouchState) -> Option<bool> {
    let touched = crate::unseat_in::touched(state)?;
    let says = |of| state.sources.iter().find(|source| source.source == of);
    let nobody = says(TouchSource::Head).is_some_and(|head| head.active.is_some())
        && says(TouchSource::Primary).is_none_or(|button| button.active.is_some());
    (touched || nobody).then_some(touched)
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
            self.touched = read(&self.bus).as_ref().and_then(felt);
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
    fn nobody_is_known_only_where_every_pad_says_so() {
        assert_eq!(felt(&state(Some(false), Some(false))), Some(false));
        assert_eq!(felt(&state(Some(true), None)), Some(true));
        assert_eq!(felt(&state(None, Some(true))), Some(true));
        assert_eq!(felt(&state(Some(false), None)), None);
        assert_eq!(felt(&state(None, Some(false))), None);
        let without = |gone| {
            let mut state = state(Some(false), Some(false));
            state.sources.retain(|source| source.source != gone);
            felt(&state)
        };
        assert_eq!(without(TouchSource::Head), None, "no pads on this lamp");
        assert_eq!(without(TouchSource::Primary), Some(false));
        let mut off = state(Some(false), Some(false));
        off.enabled = false;
        assert_eq!(felt(&off), None);
    }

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
