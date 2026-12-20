//! Brain v3: `gate/hold`, obeyed (`docs/brain-v3-contract.md`; `docs/actions.md`,
//! "Held by the gate"). An act a hold covers is not started: its caller is
//! answered `held`, and its `robot/outcome` is `dropped`, with `by` the gate.
//! What a person asked for is never held.
//!
//! - `all` holds every act; `light` the light's (`light_*`); `own` the lamp's
//!   own acts while it sleeps, which here is an ask whose claim says `idle`.
//!   An owed ask (an alarm, a reminder) is never `own`: it still rings.
//! - A person's ask: one from a unit that speaks for a person (the voice's
//!   line, the app, control, an agent's task, setup, a root shell at the
//!   lamp), or one whose claim says `person` from `pai-mind` or
//!   `pai-controls`, the parts the contract lets say it.
//!
//! The hold is read from the bus at each call, and the caller's unit only
//! while something is held: with nothing held, a call costs one read of a
//! kept topic and no more.
use pai_bus::{Bus, Message};
use serde_json::Value;
use std::sync::OnceLock;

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

/// What `gate/hold` holds of pai-actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub own: bool,
    pub light: bool,
    pub all: bool,
}

impl Held {
    pub fn any(self) -> bool {
        self.own || self.light || self.all
    }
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
        light: has("light"),
        all: has("all"),
    }
}

/// What the gate holds now.
pub fn held() -> Held {
    GATE.get().map_or_else(Held::default, |bus| {
        held_in(bus.latest(pai_msgs::GateHold::TOPIC).ok().flatten())
    })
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
            | "pai-tasks.service"
            | "pai-setup.service",
        ) => true,
        Some("pai-mind.service" | "pai-controls.service") => priority == Some("person"),
        Some(_) => false,
        None => root,
    }
}

/// Whether `held` keeps the act `operation` from starting. A person's ask is
/// never held, and neither is a warning (a claim of `safety`), by any scope:
/// the contract keeps a warning as today until its rule is calibrated.
pub fn holds(held: Held, operation: &str, person: bool, priority: Option<&str>) -> bool {
    !person
        && priority != Some("safety")
        && (held.all
            || (held.light && operation.starts_with("light_"))
            || (held.own && priority == Some("idle")))
}

/// The answer a held call gets: its own fixed words, never a caller's.
pub fn held_answer() -> Value {
    serde_json::json!({"ok": false, "code": HELD, "error": "I can't do that just now."})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persons_ask_is_never_held() {
        let all = Held {
            own: true,
            light: true,
            all: true,
        };
        for unit in [
            "pai-voice.service",
            "pai-cloud.service",
            "pai-control.service",
            "pai-tasks.service",
            "pai-setup.service",
        ] {
            assert!(for_a_person(Some(unit), false, None), "{unit}");
            assert!(!holds(all, "light_on", true, None));
        }
        // Only the parts that speak for a person may say `person`.
        assert!(for_a_person(
            Some("pai-mind.service"),
            false,
            Some("person")
        ));
        assert!(!for_a_person(
            Some("pai-mind.service"),
            false,
            Some("skill")
        ));
        assert!(!for_a_person(
            Some("pai-skills.service"),
            false,
            Some("person")
        ));
        // A root shell at the lamp is a person; another caller is not.
        assert!(for_a_person(None, true, None));
        assert!(!for_a_person(None, false, Some("person")));
    }

    #[test]
    fn each_scope_holds_its_own_acts_of_the_lamps() {
        let only = |own, light, all| Held { own, light, all };
        // `all`: every act.
        assert!(holds(only(false, false, true), "volume_up", false, None));
        // `light`: the light's, not the volume.
        assert!(holds(only(false, true, false), "light_on", false, None));
        assert!(!holds(only(false, true, false), "volume_up", false, None));
        // `own`: an ask that says it is the idle life's, never an owed one.
        assert!(holds(
            only(true, false, false),
            "light_on",
            false,
            Some("idle")
        ));
        assert!(!holds(
            only(true, false, false),
            "light_on",
            false,
            Some("skill")
        ));
        assert!(!holds(only(true, false, false), "volume_up", false, None));
        // A warning (`safety`): no scope holds it, `all` included.
        for held in [
            only(true, false, false),
            only(false, true, false),
            only(false, false, true),
        ] {
            assert!(!holds(held, "light_on", false, Some("safety")));
        }
        // Nothing held, nothing held.
        assert!(!holds(Held::default(), "light_on", false, Some("idle")));
        assert!(!Held::default().any());
    }

    #[test]
    fn the_claims_priority_is_read_from_the_ask() {
        let ask = serde_json::json!({"op": "call", "claim": {"priority": "idle"}});
        assert_eq!(priority(&ask), Some("idle"));
        assert_eq!(priority(&serde_json::json!({"op": "call"})), None);
    }
}
