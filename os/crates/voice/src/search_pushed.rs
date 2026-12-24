//! A push on the lamp's body during a skill's search (#2904): the voice
//! learns of it as pai-skills does, from `body/hand`, and the search ends
//! for the voice too, as a spoken stop ends it. On lamp-c0a4 on 22 Oct
//! (#2835, 12:42) a push ended look-for-things' run in pai-skills within
//! 211 ms, but the voice wasn't told: the pushed look's picture still went
//! to the model, which called `look_for` again 4 s later, and the base
//! turned again.
//!
//! The coordinator drops the held look's picture and ends the search
//! (`coordinator::look_note`). Only a push while a search goes on does any
//! of it: with no search, a push changes nothing here.

/// Why a look is dropped after a push, in the journal and the trace.
pub const WHY: &str = "the body was pushed";

/// The body says `body/hand` at least every 100 ms while it runs: older
/// than this, it is not running, and its last word is no push now.
const FRESH_MS: u64 = 1_000;

/// The bus is looked at this often.
const LOOK_EVERY_US: u64 = 50_000;

/// The body's word on a push, read from `body/hand` as pai-skills reads
/// it: each push once, by when it began (`since_us`, the body's clock).
#[derive(Default)]
pub struct HandIn {
    bus: Option<pai_bus::Bus>,
    looked_at_us: Option<u64>,
    taken: Option<u64>,
}

impl HandIn {
    pub fn on(bus: pai_bus::Bus) -> Self {
        Self {
            bus: Some(bus),
            ..Self::default()
        }
    }

    /// With `PAI_BUS=on` and a bus that can be used; else nothing.
    pub fn from_environment() -> Option<Self> {
        if pai_env::var(crate::bus_out::ENVIRONMENT).ok().as_deref() != Some("on") {
            return None;
        }
        pai_bus::Bus::from_environment().ok().map(Self::on)
    }

    /// Whether a push began since the last look. Never waits, and looks at
    /// the bus at most every 50 ms however often it is asked.
    pub fn pushed(&mut self, now_us: u64) -> bool {
        if self
            .looked_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LOOK_EVERY_US)
        {
            return false;
        }
        self.looked_at_us = Some(now_us);
        let Some(message) = self
            .bus
            .as_ref()
            .and_then(|bus| bus.latest(pai_msgs::Hand::TOPIC).ok().flatten())
        else {
            return false;
        };
        let Ok(hand) = message.parse::<pai_msgs::Hand>() else {
            return false;
        };
        let age_ms = unix_ms().saturating_sub(message.header.at_unix_ms);
        new_push(hand, age_ms, &mut self.taken)
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// Whether `hand`, said `age_ms` ago, is a push not yet taken.
fn new_push(hand: pai_msgs::Hand, age_ms: u64, taken: &mut Option<u64>) -> bool {
    if !hand.pushed || age_ms > FRESH_MS || *taken == Some(hand.since_us) {
        return false;
    }
    *taken = Some(hand.since_us);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_fresh_push_is_taken_once() {
        let hand = |pushed, since_us| pai_msgs::Hand { pushed, since_us };
        let mut taken = None;
        assert!(!new_push(hand(false, 0), 10, &mut taken));
        assert!(new_push(hand(true, 500), 10, &mut taken));
        assert!(!new_push(hand(true, 500), 60, &mut taken));
        assert!(new_push(hand(true, 900), 10, &mut taken));
        // The body's last word, from before it stopped: no push now.
        assert!(!new_push(hand(true, 1_300), FRESH_MS + 1, &mut taken));
    }

    #[test]
    fn the_reader_takes_a_push_from_the_bus() {
        let root = std::env::temp_dir().join(format!("lv-hand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut body = bus
            .publisher_declared(
                pai_msgs::Hand::TOPIC,
                &pai_msgs::Hand::declaration(),
                "body",
            )
            .unwrap();
        let mut hand = HandIn::on(bus);
        assert!(!hand.pushed(0));
        body.publish_json(
            1,
            &pai_msgs::Hand {
                pushed: true,
                since_us: 7,
            },
        )
        .unwrap();
        assert!(hand.pushed(LOOK_EVERY_US));
        assert!(!hand.pushed(2 * LOOK_EVERY_US));
        let _ = std::fs::remove_dir_all(&root);
    }
}
