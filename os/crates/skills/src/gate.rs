//! Brain v3: `gate/hold`, obeyed (`docs/brain-v3-contract.md`; `docs/skills.md`,
//! "Held by the gate"). A run the gate holds is not started: it is told
//! refused on `robot/did`, and its `robot/outcome` is `dropped`, with `by` the
//! gate. The rule is the contract's, [`GateHold::holds`]: no scope holds what
//! a person asked for or what is owed.
//!
//! - **A person's:** the owner's spoken ask (`run_now`), a model's call in a
//!   conversation, and a `skills/run` ask whose claim says `person` (the mind
//!   for a line said to the lamp).
//! - **Owed:** an owed impulse's run, or a run that says what is owed (a
//!   reminder due, a task's news, an onboarding invitation:
//!   [`Call::SayFrom`]).
//! - **The lamp's own** is every other run. `own` and `all` hold it; `speak`,
//!   `move` and `light` hold it when it would speak, move or light.
//! - **A warning is never held**, by any scope, `all` included (Smoky air:
//!   its manifest has "smoke at night matters most", and the contract keeps a
//!   warning as today until its rule is calibrated for the product).
//!
//! The hold is read from the bus as a run begins: one read of a kept topic.
//! `skills/run` asks it before it takes an ask ([`keeps`]), and refuses one
//! that is held with [`HELD`], so no ask is left open for a run never made.
//! The bus is kept for the thread that starts the runs, as the `robot/did`
//! teller is (`main.rs`, `DID`), so a test's gate is its own.
use crate::{Call, did};
use pai_bus::{Bus, Message};
use pai_msgs::{ActFor, DidWhat, GateHold, Output};
use std::cell::RefCell;

/// The name pai-gate publishes under (`gate/src/main.rs`).
pub const SOURCE: &str = "gate";
/// Who a held run's outcome names as having held it.
pub const BY: &str = "pai-gate";
/// A held run's outcome's `why`.
pub const HELD: &str = "held";

thread_local! {
    static GATE: RefCell<Option<Bus>> = const { RefCell::new(None) };
}

/// Obey the gate on `bus` from now on, on this thread: the one that starts
/// the runs. Without it, nothing is held.
pub fn start(bus: &Bus) {
    GATE.with(|gate| *gate.borrow_mut() = Some(bus.clone()));
}

/// The skills whose runs are warnings, which the gate never holds. #11926's
/// `impulses::direct(..).warning` says the same of the same skill; once it is
/// in, this is that.
pub const WARNINGS: &[&str] = &["smoky-air"];

/// Whether `skill`'s runs are a warning, which the gate never holds.
pub fn warning(skill: &str) -> bool {
    WARNINGS.contains(&skill)
}

/// What the gate holds, from the last `gate/hold`: nothing when there is
/// none, it has expired (the gate said nothing for 3 s, by the clock its
/// header names), it can't be read, or another program said it. So read,
/// as pai-world reads it, a lamp without the gate is held as before.
pub fn held_in(message: Option<Message>) -> Option<GateHold> {
    let message = message?;
    if message.expired || message.header.source != SOURCE {
        return None;
    }
    message
        .parse::<GateHold>()
        .ok()
        .filter(|hold| hold.check().is_ok())
}

/// What the gate holds now.
pub fn held() -> Option<GateHold> {
    GATE.with(|gate| {
        let gate = gate.borrow();
        held_in(gate.as_ref()?.latest(GateHold::TOPIC).ok().flatten())
    })
}

/// A run that says what is owed: a reminder due, a task's news, an
/// onboarding invitation.
pub fn owed(calls: &[Call]) -> bool {
    calls.iter().any(|call| matches!(call, Call::SayFrom(..)))
}

/// Whose a run of the lamp's with `calls` is: owed when it says what is owed,
/// else its own.
pub fn lamps(calls: &[Call]) -> ActFor {
    if owed(calls) {
        ActFor::Owed
    } else {
        ActFor::Own
    }
}

/// Whether `hold` keeps a run of `skill` with `calls`, done `act` for, from
/// starting. A warning is never held.
pub fn holds(hold: Option<&GateHold>, act: ActFor, skill: &str, calls: &[Call]) -> bool {
    let Some(hold) = hold.filter(|_| !warning(skill)) else {
        return false;
    };
    // Every output held is `own` or `all`: those hold a run with no output of
    // its own too (a task handed over).
    let outputs = [
        (Output::Speak, DidWhat::Spoke),
        (Output::Move, DidWhat::Moved),
        (Output::Light, DidWhat::Lit),
    ];
    if outputs.iter().all(|(output, _)| hold.holds(act, *output)) {
        return true;
    }
    let kinds = did::kinds(calls);
    // A reminder set is sound to come, as `pai-actions` counts `set_reminder`,
    // `set_timer` and `repeat_reminder` (its `output_of`): `speak` holds it as
    // it holds a say. Only here: `did::kinds` is left as it is, so no outcome
    // says the skill spoke.
    let reminds = calls.iter().any(|call| matches!(call, Call::Remind(_)));
    outputs.iter().any(|(output, kind)| {
        (kinds.contains(kind) || (reminds && *output == Output::Speak)) && hold.holds(act, *output)
    })
}

/// [`holds`], by what the gate holds now.
pub fn keeps(act: ActFor, skill: &str, calls: &[Call]) -> bool {
    holds(held().as_ref(), act, skill, calls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    fn hold(scope: &str) -> GateHold {
        GateHold {
            scopes: vec![scope.into()],
            why: Some("asleep".into()),
        }
    }

    fn held_by(scope: &str, act: ActFor, skill: &str, calls: &[Call]) -> bool {
        holds(Some(&hold(scope)), act, skill, calls)
    }

    const SCOPES: [&str; 5] = ["own", "speak", "move", "light", "all"];

    #[test]
    fn the_lamps_own_runs_are_held_and_what_is_owed_or_asked_never_is() {
        let nudge = [Call::Say("Time for some water.".into())];
        assert_eq!(lamps(&nudge), ActFor::Own);
        for scope in ["own", "all", "speak"] {
            assert!(held_by(scope, ActFor::Own, "water", &nudge), "{scope}");
        }
        for source in [Source::Schedule, Source::Tasks, Source::Onboarding] {
            assert_eq!(lamps(&[Call::SayFrom(source, None)]), ActFor::Owed);
        }
        for scope in SCOPES {
            for act in [ActFor::Owed, ActFor::Person] {
                assert!(!held_by(scope, act, "water", &nudge), "{scope} {act:?}");
            }
        }
    }

    #[test]
    fn a_warning_is_held_by_no_scope() {
        let smoke = [Call::Say("I smell smoke.".into())];
        for scope in SCOPES {
            assert!(!held_by(scope, ActFor::Own, "smoky-air", &smoke), "{scope}");
        }
        assert!(held_by("own", ActFor::Own, "stuffy-air", &smoke));
    }

    #[test]
    fn speak_move_and_light_hold_a_run_that_would_do_it() {
        let say = [Call::Say("Hello.".into())];
        assert!(held_by("speak", ActFor::Own, "water", &say));
        assert!(!held_by("move", ActFor::Own, "water", &say));
        assert!(!held_by("light", ActFor::Own, "water", &say));
        assert!(!holds(None, ActFor::Own, "water", &say));
        // A run that only sets a reminder is held by `speak`, as a say is
        // (Core Loop's finding on #11926), and not by `move` or `light`.
        let remind = [Call::Remind(crate::remind::Remind {
            when: crate::remind::When::In(1_200),
            words: "Time to stretch.".into(),
        })];
        assert!(held_by("speak", ActFor::Own, "stretch-reminder", &remind));
        assert!(!held_by("move", ActFor::Own, "stretch-reminder", &remind));
        assert!(!held_by("light", ActFor::Own, "stretch-reminder", &remind));
        // What is owed still goes: a run that says what is owed, with a
        // reminder in it, is never held, `speak` included.
        let owed = [Call::SayFrom(Source::Schedule, None), remind[0].clone()];
        assert_eq!(lamps(&owed), ActFor::Owed);
        for scope in SCOPES {
            assert!(!held_by(scope, lamps(&owed), "reminders", &owed), "{scope}");
        }
        // A run with no output of its own is held by `own` and `all` alone.
        for scope in SCOPES {
            let whole = matches!(scope, "own" | "all");
            assert_eq!(held_by(scope, ActFor::Own, "water", &[]), whole, "{scope}");
        }
    }
}
