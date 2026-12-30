//! The lamp called, for a body that turns to a call
//! (`body::Limits::look_at_name`): a line `pai-mind` says was for it (`call/verdict`),
//! which is the one that knows. The first sign of its name turns the head by `pai-attention`
//! (contract 0.342). Looked at once a step
//! and never waited for: the body's loop reads and writes the servos every
//! 20 ms and either is a few bytes, a few times a minute at most.

use pai_bus::{Bus, Subscriber};
use pai_msgs::{CallVerdict, CalledWhy};
use std::{io, time::Duration};

/// A verdict given longer ago than this is not a call to turn to now: it was kept from before the
/// body started, or the body was busy.
const FRESH_MS: u32 = 1_500;

/// The first sign can turn the head. A line judged for the lamp can raise an arm
/// that somebody asked to stay folded. They may arrive on different steps.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Calls {
    pub first: bool,
    pub addressed: bool,
    /// That line had its name in the words, as the judge read them.
    pub named: bool,
}

/// The body's end of `call/verdict`.
pub struct NameIn {
    /// From `pai-mind` alone, which judges every line.
    verdicts: Subscriber,
    /// Whose clock a verdict is stamped by.
    clock: Bus,
    /// The line last taken as a call: its verdict is said again as the line
    /// ends, and after a second reading.
    line: String,
    /// Last settled yes, kept separately from the first sign, and whether its name was confirmed: a second reading may find
    /// it, and is then said once more.
    addressed: (String, bool),
}

impl NameIn {
    /// Accept fresh calls on the next control step. `pai-mind` runs on the
    /// scene's clock on a virtual lamp, and so must `bus`.
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            verdicts: verdicts(bus)?,
            clock: bus.clone(),
            line: String::new(),
            addressed: (String::new(), false),
        })
    }

    /// Whether a fresh call came since the last look. Never waits.
    pub fn calls(&mut self) -> Calls {
        let mut calls = Calls::default();
        for _ in 0..8 {
            let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && for_it(&verdict, self.clock.now().monotonic_us)
            {
                // A settled Name can still be sound alone.
                if verdict.settled
                    && (verdict.called.why == Some(CalledWhy::ForMe) || verdict.name_confirmed)
                    && (verdict.line != self.addressed.0
                        || (verdict.name_confirmed && !self.addressed.1))
                {
                    self.addressed = (verdict.line.clone(), verdict.name_confirmed);
                    calls.addressed = true;
                    calls.named |= verdict.name_confirmed;
                }
                if verdict.line != self.line {
                    self.line = verdict.line;
                    calls.first = true;
                }
            }
        }
        calls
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A line said to the lamp without a name the ear knew (Pipeline, 26 Dec: 40 such lines on the
    /// test lamp, and the body stirred in 5): `pai-mind` says it was for the lamp, once by its words
    /// and again after a second reading, and it is one call.
    #[test]
    fn a_line_the_mind_says_was_for_it_is_one_call() {
        let root = std::env::temp_dir().join(format!("lb-verdict-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut input = NameIn::on(&bus).unwrap();
        let mut mind = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind")
            .unwrap();
        let now = bus.now().monotonic_us;
        let mut verdict =
            |line: &str, why: Option<&str>, at_us: u64, settled: bool, confirmed: bool| {
                let said: CallVerdict = serde_json::from_value(serde_json::json!({
                "line": line, "called": { "open": why.is_some(), "why": why },
                "waited_ms": 900, "at_us": at_us, "settled": settled, "name_confirmed": confirmed
            }))
            .unwrap();
                mind.publish_json(at_us, &said).unwrap();
                input.calls()
            };
        let first = Calls {
            first: true,
            ..Calls::default()
        };
        let yes = Calls {
            addressed: true,
            ..Calls::default()
        };
        let named = Calls { named: true, ..yes };
        let both = Calls { first: true, ..yes };
        assert_eq!(verdict("named", Some("name"), now, false, false), first);
        assert_eq!(verdict("named", Some("name"), now, true, true), named);
        assert_eq!(
            verdict("named", Some("name"), now, true, true),
            Calls::default()
        );
        assert_eq!(
            verdict("early", Some("name"), now, false, true),
            Calls::default()
        );
        assert_eq!(
            verdict("old", Some("name"), now - 2_000_000, true, true),
            Calls::default()
        );
        // Judged by its words, and the name found by the second reading: said once more, and then no more.
        assert_eq!(verdict("late", Some("for_me"), now, false, false), first);
        assert_eq!(verdict("late", Some("for_me"), now, true, false), yes);
        assert_eq!(verdict("late", Some("for_me"), now, true, true), named);
        assert_eq!(
            verdict("late", Some("for_me"), now, true, true),
            Calls::default()
        );
        let mut read = |line: &str, why: Option<&str>, at_us: u64, settled: bool| {
            verdict(line, why, at_us, settled, false)
        };
        assert_eq!(read("mentioned", Some("name"), now, false), first);
        assert_eq!(read("mentioned", None, now, true), Calls::default());
        assert_eq!(read("asked", Some("name"), now, false), first);
        assert_eq!(read("asked", Some("name"), now, true), Calls::default());
        assert_eq!(read("judged", Some("for_me"), now, false), first);
        assert_eq!(read("judged", Some("for_me"), now, true), yes);
        assert_eq!(read("judged", Some("for_me"), now, true), Calls::default());
        assert_eq!(read("spoken", Some("for_me"), now, true), both);
        let mut takes =
            |line: &str, why: Option<&str>, at_us: u64| read(line, why, at_us, true).first;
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
