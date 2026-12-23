//! Falling asleep and waking as body language (the PM's 14:07 on #12464,
//! 23 Dec 2026): a reflex on `mood/state`'s `asleep` changing, asked of
//! `pai-act` on `act/request` at the breathing rank, so anything else goes
//! before it.
//!
//! - **Falling asleep:** `fall_asleep`, at once: a lamp that is up sinks as
//!   v1's `sleepy` does and folds; a folded one stays down.
//! - **Waking:** `stretching`, once it has had time to turn to who woke it.
//!   The head's own small stretch and the light answer at once (`alive.rs`,
//!   the ring's `ring_face.rs`). It is never asked while the lamp listens,
//!   thinks or speaks, and one asked just before ends as the lamp answers
//!   (the body's rule for an idle move), so it delays no answer.
use pai_msgs::{ActFrom, ActRequest, ActionKind, StepAction};

/// The turn to a person comes first: about a second from their arrival.
pub const STRETCH_AFTER_US: u64 = 1_500_000;
/// A stretch later than this after waking belongs to nothing.
pub const STRETCH_WITHIN_US: u64 = 5_000_000;
pub const FALL_ASLEEP: &str = "fall_asleep";
pub const STRETCH: &str = "stretching";

#[derive(Debug, Default)]
pub struct Rouse {
    asleep: Option<bool>,
    woke_us: Option<u64>,
}

impl Rouse {
    /// The move to ask now, if any. `asleep`: the one sleep rule's, `None`
    /// while it says nothing (then as it was). `resting`: the voice at rest,
    /// `None` not known.
    pub fn step(
        &mut self,
        now_us: u64,
        asleep: Option<bool>,
        resting: Option<bool>,
    ) -> Option<&'static str> {
        if let Some(asleep) = asleep {
            match (self.asleep.replace(asleep), asleep) {
                (Some(false), true) => {
                    self.woke_us = None;
                    return Some(FALL_ASLEEP);
                }
                (Some(true), false) => self.woke_us = Some(now_us),
                _ => {}
            }
        }
        let since = now_us.saturating_sub(self.woke_us?);
        if resting == Some(false) || since >= STRETCH_WITHIN_US {
            self.woke_us = None;
            return None;
        }
        (resting == Some(true) && since >= STRETCH_AFTER_US).then(|| {
            self.woke_us = None;
            STRETCH
        })
    }
}

/// The `n`th ask of this run of the service.
pub fn request(session: &str, n: u64, at_us: u64, what: &str) -> ActRequest {
    // An id is at most 64 bytes, and a session is a boot's uuid.
    let run: String = session
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(32)
        .collect();
    ActRequest {
        id: format!("expression-{run}-{n}"),
        at_us,
        cause: None,
        from: ActFrom::Expression,
        action: StepAction {
            kind: ActionKind::Body,
            what: what.to_owned(),
            answers: None,
            args: Default::default(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    /// What it asks over `seconds`, in ticks of 20 ms, and when.
    fn run(
        rouse: &mut Rouse,
        from: u64,
        seconds: u64,
        asleep: Option<bool>,
        resting: impl Fn(u64) -> Option<bool>,
    ) -> Vec<(u64, &'static str)> {
        (0..seconds * 50)
            .map(|tick| tick * 20_000)
            .filter_map(|at| {
                rouse
                    .step(from + at, asleep, resting(at))
                    .map(|name| (at, name))
            })
            .collect()
    }

    #[test]
    fn it_nods_off_at_once_and_stretches_after_the_turn_once_each() {
        let mut rouse = Rouse::default();
        let quiet = |_| Some(true);
        assert_eq!(run(&mut rouse, 0, 5, Some(false), quiet), []);
        assert_eq!(
            run(&mut rouse, 5 * S, 20, Some(true), quiet),
            [(0, FALL_ASLEEP)]
        );
        // The rule gone silent is no waking.
        assert_eq!(run(&mut rouse, 25 * S, 5, None, quiet), []);
        assert_eq!(
            run(&mut rouse, 30 * S, 20, Some(false), quiet),
            [(STRETCH_AFTER_US, STRETCH)]
        );
    }

    #[test]
    fn a_restart_asks_nothing_whichever_it_finds() {
        for asleep in [true, false] {
            let mut rouse = Rouse::default();
            assert_eq!(run(&mut rouse, 0, 20, Some(asleep), |_| Some(true)), []);
        }
    }

    #[test]
    fn it_never_stretches_when_someone_speaks_to_it() {
        // Called: the voice listens from 0.4 s on, then answers and rests.
        let mut rouse = Rouse::default();
        rouse.step(0, Some(true), Some(true));
        let called = |at| Some(!(400_000..3 * S).contains(&at));
        assert_eq!(run(&mut rouse, S, 20, Some(false), called), []);
        // The voice not known: nothing, and nothing late once it is.
        let mut rouse = Rouse::default();
        rouse.step(0, Some(true), Some(true));
        let late = |at| (at >= 6 * S).then_some(true);
        assert_eq!(run(&mut rouse, S, 20, Some(false), late), []);
    }

    #[test]
    fn its_asks_are_ones_the_shared_action_takes() {
        for what in [FALL_ASLEEP, STRETCH] {
            let ask = request("0a1b2c3d-0a1b-0a1b-0a1b-0a1b2c3d4e5f", u64::MAX, 7, what);
            ask.check().unwrap();
            assert!(pai_msgs::BodyMoveRequest::NAMED.contains(&what), "{what}");
        }
        assert!(
            ActRequest::WRITERS
                .iter()
                .any(|writer| format!("{writer:?}").contains("pai-expression.service"))
        );
    }
}
