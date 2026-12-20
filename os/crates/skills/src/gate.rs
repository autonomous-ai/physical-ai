//! Brain v3: `gate/hold`, obeyed (`docs/brain-v3-contract.md`; `docs/skills.md`,
//! "Held by the gate"). A run the gate holds is not started: it is told
//! refused on `robot/did`, and its `robot/outcome` is `dropped`, with `by` the
//! gate. What a person asked for is never held: the owner's spoken ask
//! (`run_now`) and a model's call in a conversation are a person's; a
//! trigger's run is the lamp's.
//!
//! - `own` (the lamp asleep) holds the lamp's own runs, never an owed one:
//!   a run that says what is owed (a reminder due, a task's news, an
//!   onboarding invitation: [`Call::SayFrom`]) still says it.
//! - `speak`, `move` and `light` hold a run that would speak, move or light;
//!   `all` holds every run of the lamp's.
//!
//! The hold is read from the bus as a run begins: one read of a kept topic.
//! The bus is kept for the thread that starts the runs, as the `robot/did`
//! teller is (`main.rs`, `DID`), so a test's gate is its own.
use crate::{Call, did};
use pai_bus::{Bus, Message};
use pai_msgs::DidWhat;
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

/// What `gate/hold` holds of pai-skills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub own: bool,
    pub speak: bool,
    pub moves: bool,
    pub light: bool,
    pub all: bool,
}

/// What the gate holds, from the last `gate/hold`: nothing when there is
/// none, it has expired (the gate said nothing for 3 s, by the clock its
/// header names), it can't be read, or another program said it. So read,
/// as pai-world reads it, a lamp without the gate is held as before.
pub fn held_in(message: Option<Message>) -> Held {
    let Some(message) = message else {
        return Held::default();
    };
    if message.expired || message.header.source != SOURCE {
        return Held::default();
    }
    let Some(hold) = message
        .parse::<pai_msgs::GateHold>()
        .ok()
        .filter(|hold| hold.check().is_ok())
    else {
        return Held::default();
    };
    let has = |name: &str| hold.scopes.iter().any(|scope| scope == name);
    Held {
        own: has("own"),
        speak: has("speak"),
        moves: has("move"),
        light: has("light"),
        all: has("all"),
    }
}

/// What the gate holds now.
pub fn held() -> Held {
    GATE.with(|gate| {
        gate.borrow().as_ref().map_or_else(Held::default, |bus| {
            held_in(bus.latest(pai_msgs::GateHold::TOPIC).ok().flatten())
        })
    })
}

/// A run that says what is owed: a reminder due, a task's news, an
/// onboarding invitation.
pub fn owed(calls: &[Call]) -> bool {
    calls.iter().any(|call| matches!(call, Call::SayFrom(..)))
}

/// Whether `held` keeps a run of the lamp's with `calls` from starting. A
/// person's run is never asked.
pub fn holds(held: Held, calls: &[Call]) -> bool {
    if held.all || (held.own && !owed(calls)) {
        return true;
    }
    let kinds = did::kinds(calls);
    (held.speak && kinds.contains(&DidWhat::Spoke))
        || (held.moves && kinds.contains(&DidWhat::Moved))
        || (held.light && kinds.contains(&DidWhat::Lit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    fn only(scope: &str) -> Held {
        held_from(&[scope])
    }

    fn held_from(scopes: &[&str]) -> Held {
        let has = |name: &str| scopes.contains(&name);
        Held {
            own: has("own"),
            speak: has("speak"),
            moves: has("move"),
            light: has("light"),
            all: has("all"),
        }
    }

    #[test]
    fn asleep_the_lamps_own_runs_are_held_and_what_is_owed_is_said() {
        let nudge = [Call::Say("Time for some water.".into())];
        assert!(holds(only("own"), &nudge));
        for source in [Source::Schedule, Source::Tasks, Source::Onboarding] {
            assert!(!holds(only("own"), &[Call::SayFrom(source, None)]));
        }
        // `all` holds even what is owed: every run of the lamp's.
        assert!(holds(only("all"), &[Call::SayFrom(Source::Schedule, None)]));
    }

    #[test]
    fn speak_move_and_light_hold_a_run_that_would_do_it() {
        let say = [Call::Say("Hello.".into())];
        assert!(holds(only("speak"), &say));
        assert!(!holds(only("move"), &say));
        assert!(!holds(only("light"), &say));
        assert!(!holds(Held::default(), &say));
    }
}
