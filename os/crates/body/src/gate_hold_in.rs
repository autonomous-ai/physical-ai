//! What the gate holds of the motors (`gate/hold`, `docs/body.md`), straight
//! from `pai-gate`: while its scopes name `move` or `all`, the lamp keeps
//! still. Looked at once a step and never waited for. Taken from
//! `pai-gate.service` alone, by datagram only, as a stop is.
//!
//! `own` is not taken here: the lamp asleep is Expression's to keep quiet
//! (`pai-expression`), and its body still breathes and folds.

use pai_bus::{Bus, Subscriber};
use pai_msgs::{GateHold, GateScope, GateStop};
use std::{io, time::Duration};

/// How long a hold is good for after it was last heard. The gate says it
/// each second; a gate that died holding lets the body go.
pub const LASTS: Duration = Duration::from_secs(3);

/// The last word of the gate, and when it came, on the body's own clock.
#[derive(Debug, Default)]
pub struct Holds {
    at_us: Option<u64>,
    /// Held because the lamp may have been told to stop.
    maybe_stop: bool,
}

impl Holds {
    /// A `gate/hold` read at `now_us`. One that doesn't check is passed over.
    pub fn take(&mut self, hold: &GateHold, now_us: u64) {
        if hold.check().is_err() {
            return;
        }
        let motors = hold
            .scope_list()
            .iter()
            .any(|scope| matches!(scope, GateScope::Move | GateScope::All));
        self.at_us = motors.then_some(now_us);
        self.maybe_stop = hold.why.as_deref() == Some(GateHold::MAYBE_STOP);
    }

    pub fn holds(&self, now_us: u64) -> bool {
        self.at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LASTS.as_micros() as u64)
    }

    /// Whether it holds because the lamp may have been told to stop: what a
    /// person asked for waits then too (`Asked::maybe_stop`).
    pub fn maybe_stop(&self, now_us: u64) -> bool {
        self.maybe_stop && self.holds(now_us)
    }
}

/// The body's end of `gate/hold`.
pub struct HoldIn {
    holds: Subscriber,
    kept: Holds,
    was: bool,
}

impl HoldIn {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            holds: bus.subscribe_from(
                GateHold::TOPIC,
                crate::bus_out::SOURCE,
                GateHold::TYPE,
                GateStop::WRITERS,
            )?,
            kept: Holds::default(),
            was: false,
        })
    }

    /// Whether that is because the lamp may have been told to stop, as last read by [`Self::holds`].
    pub fn maybe_stop(&self, now_us: u64) -> bool {
        self.kept.maybe_stop(now_us)
    }

    /// Whether the motors are held now; each change is said. Never waits.
    pub fn holds(&mut self, now_us: u64, say: impl FnOnce(&str)) -> bool {
        for _ in 0..8 {
            let Ok(Some(message)) = self.holds.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(hold) = message.parse::<GateHold>() {
                self.kept.take(&hold, now_us);
            }
        }
        let holds = self.kept.holds(now_us);
        if holds != std::mem::replace(&mut self.was, holds) {
            say(if holds {
                "the gate holds its moves: what plays pauses"
            } else {
                "the gate lets its moves go: what paused goes on"
            });
        }
        holds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(scopes: &[&str]) -> GateHold {
        GateHold {
            scopes: scopes.iter().map(|scope| scope.to_string()).collect(),
            why: (!scopes.is_empty()).then(|| "hearing".into()),
            word_us: None,
            told_to_wait: None,
        }
    }

    #[test]
    fn move_or_all_holds_the_motors_until_it_lifts_and_the_rest_never_do() {
        for scopes in [
            &["move"][..],
            &["all"],
            &["light", "move"],
            &["later", "move"],
        ] {
            let mut holds = Holds::default();
            assert!(!holds.holds(0));
            holds.take(&hold(scopes), 1_000);
            assert!(holds.holds(1_000), "{scopes:?}");
            holds.take(&hold(&[]), 2_000);
            assert!(!holds.holds(2_000), "{scopes:?}");
        }
        for scopes in [&["own"][..], &["speak", "light"], &["later"]] {
            let mut holds = Holds::default();
            holds.take(&hold(scopes), 1_000);
            assert!(!holds.holds(1_000), "{scopes:?}");
        }
    }

    #[test]
    fn a_maybe_stop_is_told_from_the_other_reasons_until_it_lifts() {
        let mut maybe = hold(&["move"]);
        maybe.why = Some(GateHold::MAYBE_STOP.into());
        let mut holds = Holds::default();
        holds.take(&hold(&["move"]), 1_000);
        assert!(holds.holds(1_000) && !holds.maybe_stop(1_000));
        holds.take(&maybe, 2_000);
        assert!(holds.holds(2_000) && holds.maybe_stop(2_000));
        assert!(!holds.maybe_stop(2_000 + LASTS.as_micros() as u64));
        holds.take(&hold(&[]), 3_000);
        assert!(!holds.holds(3_000) && !holds.maybe_stop(3_000));
    }

    #[test]
    fn a_gate_that_goes_silent_lets_the_body_go() {
        let mut holds = Holds::default();
        holds.take(&hold(&["move"]), 1_000);
        let lasts = LASTS.as_micros() as u64;
        assert!(holds.holds(1_000 + lasts - 1));
        assert!(!holds.holds(1_000 + lasts));
        // Said again each second, it holds on; one that doesn't check
        // changes nothing.
        holds.take(&hold(&["move"]), 5_000_000);
        let mut bad = hold(&[]);
        bad.scopes = vec!["move".into()];
        holds.take(&bad, 5_000_001);
        assert!(holds.holds(5_000_001));
    }
}
