//! Whether `pai-act` is there to choose what the lamp does (`act/now`,
//! `pai_msgs::ActNow`, contract 0.119): said each second, and good for three
//! ([`ActNow::LASTS`]). One gone stale, or never said, is a `pai-act` that is
//! gone, for `pai-body` and `pai-speak`. For the body a `stand` or a `fold` asked
//! before that holds no longer, and it goes by its own clocks. As it goes
//! ([`ActIn::left`]) nobody is left to end what is under way, or to bring the rest
//! of what the lamp is saying: a move ends, and a talk is over once what has come
//! of it was said. What `act/now` says is not read.

use pai_bus::{Bus, Message};
use pai_msgs::ActNow;
use std::io;
use std::time::{Duration, Instant};

/// One file read ten times a second at most.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// Whether `act/now`, as `read` gives it, is of a `pai-act` that runs; else why it isn't. The time is
/// read after the message: one said in between isn't from the future.
fn found(
    read: impl FnOnce() -> io::Result<Option<Message>>,
    now_us: impl FnOnce() -> u64,
    scene: Option<&Bus>,
) -> Result<(), String> {
    let mut message = read()
        .map_err(|error| format!("act/now not read: {error}"))?
        .ok_or("no act/now")?;
    let mut now_us = now_us();
    if let Some(scene) = scene
        && message.header.clock.is_some()
        && message.header.clock.as_deref() == scene.this_boot()
    {
        let now = scene.now();
        message.expired = message.header.expired_by(&now);
        now_us = now.monotonic_us;
    }
    fresh(&message, now_us)
}

/// Whether `message`, read at `now_us` (this boot's monotonic clock), is of a
/// `pai-act` that runs; else why it isn't.
fn fresh(message: &Message, now_us: u64) -> Result<(), String> {
    let at_us = message.header.at_us;
    let age = now_us.checked_sub(at_us);
    if !message.expired && age.is_some_and(|age| age <= ActNow::LASTS.as_micros() as u64) {
        return Ok(());
    }
    let expired = if message.expired { ", expired" } else { "" };
    Err(match age {
        Some(age) => format!("act/now {} ms old{expired}", age / 1_000),
        None => format!("act/now {} us ahead{expired}", at_us - now_us),
    })
}

/// The reader's end of `act/now`.
pub struct ActIn {
    bus: Bus,
    /// On a virtual lamp's scene, the bus on its clock.
    scene: Option<Bus>,
    looked: Option<Instant>,
    gone: bool,
    /// Why, as last read.
    why: String,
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
            why: String::new(),
            there: false,
        }
    }

    /// Whether `pai-act` is gone, as last read. Never waits longer than a file
    /// read.
    pub fn gone(&mut self) -> bool {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            let found = found(
                || self.bus.latest(ActNow::TOPIC),
                crate::monotonic_us,
                self.scene.as_ref(),
            );
            self.gone = found.is_err();
            self.why = found.err().unwrap_or_default();
        }
        self.gone
    }

    /// Why it is gone, as last read: empty while it is there.
    pub fn why(&self) -> &str {
        &self.why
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
        let at = crate::monotonic_us();
        out.publish_json(at, &serde_json::json!({})).unwrap();
        assert!(!ActIn::on(bus.clone(), None).gone());
        let message = bus.latest(ActNow::TOPIC).unwrap().unwrap();
        let lasts = ActNow::LASTS.as_micros() as u64;
        assert_eq!(fresh(&message, at + lasts), Ok(()));
        assert_eq!(
            fresh(&message, at + lasts + 1),
            Err("act/now 3000 ms old".into())
        );
        assert_eq!(fresh(&message, at - 1), Err("act/now 1 us ahead".into()));
        let _ = std::fs::remove_dir_all(root);
    }

    /// One said while it is being read is there: read at a time from before it was said, it was from the
    /// future, and every move and word under way ended.
    #[test]
    fn act_that_speaks_as_it_is_read_is_there() {
        let root = std::env::temp_dir().join(format!("body-act-says-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = bus
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        let clock = std::cell::Cell::new(1_000_000);
        let read = || {
            clock.set(clock.get() + 500);
            out.publish_json(clock.get(), &serde_json::json!({}))
                .unwrap();
            bus.latest(ActNow::TOPIC)
        };
        assert_eq!(found(read, || clock.get(), None), Ok(()));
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
                let at = crate::monotonic_us() - at_us;
                out.publish_json(at, &serde_json::json!({})).unwrap();
                std::thread::sleep(LOOK_EVERY);
                assert_eq!(act.left(), left);
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
