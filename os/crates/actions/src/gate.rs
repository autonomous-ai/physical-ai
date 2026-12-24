//! Brain v3: `gate/hold`, obeyed (`docs/brain-v3-contract.md`; `docs/actions.md`,
//! "Held by the gate"). An act the gate holds is not started: its caller is
//! answered `held`, and its `robot/outcome` is `dropped`, with `by` the gate.
//!
//! What a hold holds is `GateHold::holds`' to say, never weighed here. This
//! part says only whose the ask is, and its output:
//!
//! - A person's: from a unit that speaks for a person (the voice's line, the
//!   app, control, an agent's task, setup, a root shell at the lamp), or one
//!   whose claim says `person` from `pai-mind` or `pai-controls`, the parts
//!   the contract lets say it. No scope holds it.
//! - `pai-skills`': passed as it is. An act is weighed once, by the part that
//!   starts it, and `pai-skills` weighs each run before it begins: its own,
//!   what it owes (a reminder) or a warning. Its asks here don't say which.
//! - The mind's at `skill`: passed too. Each carries a go the choice weighed,
//!   and an owed impulse it words is never held.
//! - Every other ask is the lamp's own.
//!
//! The hold is read from the bus at each call, and the caller's unit only
//! while something is held: with nothing held, a call costs one read of a
//! kept topic and no more.
use pai_bus::{Bus, Message};
use pai_msgs::{ActFor, GateHold, Output};
use serde_json::Value;
use std::sync::OnceLock;

/// The part that weighed its run before it asked.
pub const SKILLS: &str = "pai-skills.service";

/// The name pai-gate publishes under (`gate/src/main.rs`).
pub const SOURCE: &str = "gate";
/// Who a held act's outcome names as having held it.
pub const BY: &str = "pai-gate";
/// The code a held call is answered with, and its outcome's `why`.
pub const HELD: &str = "held";

static GATE: OnceLock<Bus> = OnceLock::new();

/// Obey the gate on `bus` from now on. Without it, nothing is held.
pub fn start(bus: &Bus) {
    let _ = GATE.set(bus.clone());
}

/// The hold the last `gate/hold` says: none when there is none, it has
/// expired (the gate said nothing for 3 s, by the clock its header names), it
/// can't be read, another program said it, or it names no scope known here.
/// So read, as pai-world reads it, a lamp without the gate is held as before.
pub fn held_in(message: Option<Message>) -> Option<GateHold> {
    let message = message.filter(|m| !m.expired && m.header.source == SOURCE)?;
    message
        .parse::<GateHold>()
        .ok()
        .filter(|hold| hold.check().is_ok() && !hold.scope_list().is_empty())
}

/// What the gate holds now.
pub fn held() -> Option<GateHold> {
    held_in(GATE.get()?.latest(GateHold::TOPIC).ok().flatten())
}

/// The claim's priority an ask carries (`claim.priority`), if any.
pub fn priority(request: &Value) -> Option<&str> {
    request.get("claim")?.get("priority")?.as_str()
}

/// Whether an ask from `unit` (as the kernel names it; `root` for a uid-0
/// caller in no service) with `priority` is a person's.
pub fn for_a_person(unit: Option<&str>, root: bool, priority: Option<&str>) -> bool {
    match unit {
        Some(
            "pai-voice.service"
            | "pai-cloud.service"
            | "pai-control.service"
            | "pai-bridge.service"
            | "pai-tasks.service"
            | "pai-setup.service",
        ) => true,
        // `pai-act` carries a person's ask from the talker or the stream.
        Some("pai-mind.service" | "pai-act.service" | "pai-controls.service") => {
            priority == Some("person")
        }
        Some(_) => false,
        None => root,
    }
}

/// The output an act is on: the light's, else the lamp's sound (its volume,
/// and the timers and reminders that ring).
fn output_of(operation: &str) -> Output {
    if operation.starts_with("light_") {
        Output::Light
    } else {
        Output::Speak
    }
}

/// Whether an ask was weighed already, by the part that started its act: a
/// skill's run by `pai-skills`, and the choice's go that the mind's ask at
/// `skill` carries.
fn weighed(unit: Option<&str>, priority: Option<&str>) -> bool {
    unit == Some(SKILLS) || (unit == Some("pai-mind.service") && priority == Some("skill"))
}

/// Whether `hold` keeps the act `operation`, asked by `unit` with `priority`,
/// from starting.
pub fn holds(
    hold: &GateHold,
    operation: &str,
    unit: Option<&str>,
    root: bool,
    priority: Option<&str>,
) -> bool {
    if weighed(unit, priority) {
        return false;
    }
    let act = if for_a_person(unit, root, priority) {
        ActFor::Person
    } else {
        ActFor::Own
    };
    hold.holds(act, output_of(operation))
}

/// The answer a held call gets: its own fixed words, never a caller's.
pub fn held_answer() -> Value {
    serde_json::json!({"ok": false, "code": HELD, "error": "I can't do that just now."})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every scope the contract has.
    const SCOPES: [&str; 5] = ["own", "speak", "move", "light", "all"];
    /// The units that speak for a person by themselves.
    const PERSONS: [&str; 6] = [
        "pai-voice.service",
        "pai-cloud.service",
        "pai-control.service",
        "pai-bridge.service",
        "pai-tasks.service",
        "pai-setup.service",
    ];

    fn hold(scope: &str) -> GateHold {
        GateHold {
            scopes: vec![scope.to_owned()],
            why: Some("asleep".to_owned()),
        }
    }

    #[test]
    fn a_persons_ask_is_never_held() {
        for scope in SCOPES {
            let hold = hold(scope);
            for operation in ["light_on", "volume_up", "set_timer"] {
                for unit in PERSONS {
                    assert!(
                        !holds(&hold, operation, Some(unit), false, None),
                        "{scope} {unit} {operation}"
                    );
                }
                // The mind's setting for a line said to the lamp, itself or by `pai-act`.
                for unit in ["pai-mind.service", "pai-act.service"] {
                    assert!(!holds(&hold, operation, Some(unit), false, Some("person")));
                }
                // A root shell at the lamp is a person.
                assert!(!holds(&hold, operation, None, true, None));
            }
        }
        // Only the parts that speak for a person may say `person`.
        for (unit, priority) in [
            (Some("pai-mind.service"), Some("idle")),
            (Some("pai-mind.service"), None),
            (Some("pai-act.service"), Some("conversation")),
            (Some("pai-learn.service"), Some("person")),
            (None, Some("person")),
        ] {
            assert!(!for_a_person(unit, false, priority), "{unit:?}");
            assert!(holds(&hold("own"), "volume_up", unit, false, priority));
        }
    }

    /// `pai-skills` weighed the run before it began: what it asks for an owed
    /// reminder or a warning is not weighed again here, where it reads as any
    /// other of its asks.
    #[test]
    fn a_runs_asks_are_not_weighed_again() {
        for scope in SCOPES {
            for operation in ["light_on", "light_off", "volume_up", "set_timer"] {
                assert!(!holds(&hold(scope), operation, Some(SKILLS), false, None));
                // The choice's go, carried by the mind, and by it alone.
                let go = Some("skill");
                let mind = Some("pai-mind.service");
                assert!(!holds(&hold(scope), operation, mind, false, go));
            }
        }
    }

    #[test]
    fn any_other_ask_is_the_lamps_own_held_by_its_output() {
        let other = Some("pai-learn.service");
        for (scope, light, sound) in [
            ("own", true, true),
            ("all", true, true),
            ("light", true, false),
            ("speak", false, true),
            ("move", false, false),
            // A newer gate's scope holds nothing here.
            ("dream", false, false),
        ] {
            let hold = hold(scope);
            assert_eq!(holds(&hold, "light_on", other, false, None), light);
            assert_eq!(holds(&hold, "volume_up", other, false, None), sound);
            // A claim alone spares nothing.
            for claim in ["safety", "skill"] {
                assert_eq!(holds(&hold, "light_on", other, false, Some(claim)), light);
            }
        }
    }

    #[test]
    fn the_claims_priority_is_read_from_the_ask() {
        let ask = serde_json::json!({"op": "call", "claim": {"priority": "idle"}});
        assert_eq!(priority(&ask), Some("idle"));
        assert_eq!(priority(&serde_json::json!({"op": "call"})), None);
    }
}
