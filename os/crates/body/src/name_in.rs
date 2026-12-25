//! The lamp called, for a body that turns to a call
//! (`body::Limits::look_at_name`): its name, heard (`name/heard`,
//! `docs/name.md`), or a line `pai-mind` says was for it (`call/verdict`),
//! which is the one that knows. The ear's sign comes while the name is still
//! being said; a line it missed is known by its words. Looked at once a step
//! and never waited for: the body's loop reads and writes the servos every
//! 20 ms and either is a few bytes, a few times a minute at most.

use pai_bus::{Bus, Subscriber};
use pai_msgs::{CallVerdict, CalledWhy, NameHeard};
use std::{io, time::Duration};

/// A hearing whose name began longer ago than this, or a verdict given
/// longer ago, is not a call to turn to now: the listener says one a tenth
/// of a second or more after the name began, so anything later is a body
/// that was busy, a bus behind, or a verdict kept from before it started.
const FRESH_MS: u32 = 1_500;

/// The body's end of `name/heard` and `call/verdict`.
pub struct NameIn {
    heard: Subscriber,
    /// From `pai-mind` alone, which judges every line. None when it can't be
    /// subscribed: then only the name's own hearing is a call.
    verdicts: Option<Subscriber>,
    /// Whose clock a verdict is stamped by.
    clock: Bus,
    /// The line last taken as a call: its verdict is said again as the line
    /// ends, and after a second reading.
    line: String,
}

impl NameIn {
    /// Accept fresh calls on the next control step. `pai-mind` runs on the
    /// scene's clock on a virtual lamp, so its verdicts are read on `mind`.
    pub fn on(bus: &Bus, mind: Bus) -> io::Result<Self> {
        Ok(Self {
            heard: bus.subscribe_typed(
                NameHeard::TOPIC,
                crate::bus_out::SOURCE,
                NameHeard::TYPE,
            )?,
            verdicts: verdicts(&mind)
                .inspect_err(|error| {
                    eprintln!("pai-body: only its name is a call, no call/verdict: {error}")
                })
                .ok(),
            clock: mind,
            line: String::new(),
        })
    }

    /// Whether a fresh call came since the last look. Never waits.
    pub fn called(&mut self) -> bool {
        let mut called = false;
        for _ in 0..8 {
            let Ok(Some(message)) = self.heard.recv(Duration::ZERO) else {
                break;
            };
            called |= message
                .parse::<NameHeard>()
                .is_ok_and(|heard| fresh(&heard));
        }
        for _ in 0..8 {
            let Some(Ok(Some(message))) = self
                .verdicts
                .as_mut()
                .map(|verdicts| verdicts.recv(Duration::ZERO))
            else {
                break;
            };
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.line != self.line
                && for_it(&verdict, self.clock.now().monotonic_us)
            {
                self.line = verdict.line;
                called = true;
            }
        }
        called
    }
}

/// `pai-mind`'s alone. A test names no sender, so there it is taken by type.
fn verdicts(bus: &Bus) -> io::Result<Subscriber> {
    let (topic, source, kind) = (
        CallVerdict::TOPIC,
        crate::bus_out::SOURCE,
        CallVerdict::TYPE,
    );
    if cfg!(all(target_os = "linux", not(test))) {
        bus.subscribe_from(topic, source, kind, CallVerdict::WRITERS)
    } else {
        bus.subscribe_typed(topic, source, kind)
    }
}

/// A line somebody said to the lamp, just judged. A hand on it is answered as
/// a touch, and nobody spoke a line that was typed or came from a computer.
fn for_it(verdict: &CallVerdict, now_us: u64) -> bool {
    verdict.check().is_ok()
        && verdict.called.open
        && matches!(verdict.called.why, Some(CalledWhy::Name | CalledWhy::ForMe))
        && now_us.saturating_sub(verdict.at_us) <= u64::from(FRESH_MS) * 1_000
}

fn fresh(heard: &NameHeard) -> bool {
    heard.check().is_ok() && heard.ago_ms <= FRESH_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_sound_and_recent_hearing_is_a_call() {
        let heard = |score, ago_ms| NameHeard { score, ago_ms };
        assert!(fresh(&heard(0.8, 300)));
        assert!(fresh(&heard(0.8, FRESH_MS)));
        assert!(!fresh(&heard(0.8, FRESH_MS + 1)));
        assert!(!fresh(&heard(1.5, 300)));
    }

    #[test]
    fn a_fresh_call_needs_no_voice_state_and_is_consumed_once() {
        let root = std::env::temp_dir().join(format!("lb-name-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut input = NameIn::on(&bus, bus.clone()).unwrap();
        let mut publisher = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        assert!(!input.called());
        publisher
            .publish_json(
                1,
                &NameHeard {
                    score: 0.95,
                    ago_ms: 100,
                },
            )
            .unwrap();
        assert!(input.called());
        assert!(!input.called());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A line said to the lamp without a name the ear knew (Pipeline, 26 Dec: 40 such lines on the
    /// test lamp, and the body stirred in 5): `pai-mind` says it was for the lamp, once by its words
    /// and again after a second reading, and it is one call.
    #[test]
    fn a_line_the_mind_says_was_for_it_is_one_call() {
        let root = std::env::temp_dir().join(format!("lb-verdict-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut input = NameIn::on(&bus, bus.clone()).unwrap();
        let mut mind = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "pai-mind")
            .unwrap();
        let now = bus.now().monotonic_us;
        let mut takes = |line: &str, why: Option<&str>, at_us: u64| {
            let said: CallVerdict = serde_json::from_value(serde_json::json!({
                "line": line, "called": { "open": why.is_some(), "why": why },
                "waited_ms": 900, "at_us": at_us, "settled": true
            }))
            .unwrap();
            mind.publish_json(at_us, &said).unwrap();
            input.called()
        };
        assert!(takes("l-1", Some("for_me"), now - 20_000));
        assert!(!takes("l-1", Some("for_me"), now - 10_000), "said again");
        assert!(!takes("l-2", None, now), "to somebody else");
        assert!(!takes("l-3", Some("typed"), now), "nobody spoke");
        assert!(!takes("l-4", Some("computer"), now), "nobody spoke here");
        assert!(!takes("l-5", Some("for_me"), now - 2_000_000), "long over");
        assert!(takes("l-6", Some("name"), now));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
