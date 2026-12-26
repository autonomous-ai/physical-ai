//! Brain v3: `gate/hold`, obeyed at the voice's ask door
//! (`docs/brain-v3-contract.md`, "What a hold holds"; `docs/speaking-first.md`,
//! "Asking on the bus"). A `voice/say` goal the gate holds is not taken: it is
//! refused [`HELD`], and a Brain v3 ask's one `robot/outcome` is `dropped`,
//! with `why` [`HELD`] and `by` [`BY`], as `pai-actions` and `pai-skills` end
//! a held act.
//!
//! What a hold holds is `GateHold::holds`' to say, never weighed here. This
//! part says only whose the say is; its output is always speech:
//!
//! - **A person's:** from a unit that speaks for a person (the app's
//!   `pai-cloud` and `pai-control`, and the voice's own parts, which say
//!   only a person's or an owed line), or one whose claim says `person` from
//!   `pai-mind` (the line said to the lamp) or `pai-controls`. No scope
//!   holds it.
//! - **Owed:** `pai-seen`'s line said back to a person's yes. Never held.
//! - **Weighed already:** `pai-skills`' says, as it weighs each run before
//!   it begins, and the mind's at `skill`, each carrying a go the choice
//!   weighed (contract 0.14, "An act is weighed once").
//! - **The lamp's own** is every other: the body's seat line, and anything
//!   the mind asks at another priority.
//!
//! The hold is read from the bus as each goal is read, on the action's own
//! thread: one read of a kept topic, never on the speaking path. A reply to
//! a person's line goes by the chat door and the turn, never by this door,
//! so no hold reaches it.
use pai_bus::{Bus, Message};
use pai_msgs::{ActFor, GateHold, Output, Priority};

/// The name pai-gate publishes under (`gate/src/main.rs`).
const SOURCE: &str = "gate";
/// Who a held say's outcome names as having held it.
pub(super) const BY: &str = "pai-gate";
/// The code a held goal is refused with, and its outcome's `why`.
pub(super) const HELD: &str = "held";

/// The part that weighed its run before it asked.
const SKILLS: &str = "pai-skills.service";
const MIND: &str = "pai-mind.service";
/// Asks for the lamp's minds, each act weighed as the mind's.
const ACT: &str = "pai-act.service";
const CONTROLS: &str = "pai-controls.service";
/// The units whose every say is a person's: the app's two doors, and the
/// voice's own parts.
const PERSONS: [&str; 3] = [
    "pai-cloud.service",
    "pai-control.service",
    "pai-voice.service",
];
/// The units whose every say is owed: the opt-in said back.
const OWED: [&str; 1] = ["pai-seen.service"];

/// The hold the last `gate/hold` says: none when there is none, it has
/// expired (the gate said nothing for 3 s, by the clock its header names), it
/// can't be read, another program said it, or it names no scope known here.
/// So read, as pai-actions reads it, a lamp without the gate says as before.
pub(super) fn held_in(message: Option<Message>) -> Option<GateHold> {
    let message = message.filter(|m| !m.expired && m.header.source == SOURCE)?;
    message
        .parse::<GateHold>()
        .ok()
        .filter(|hold| hold.check().is_ok() && !hold.scope_list().is_empty())
}

/// Whose a say from `unit` (as the kernel names it) with a claim at
/// `priority`, if any, is: none when it was weighed already, by the part
/// that started its act.
pub(super) fn whose(unit: &str, priority: Option<Priority>) -> Option<ActFor> {
    match unit {
        SKILLS => None,
        MIND | ACT if priority == Some(Priority::Skill) => None,
        MIND | ACT | CONTROLS if priority == Some(Priority::Person) => Some(ActFor::Person),
        unit if PERSONS.contains(&unit) => Some(ActFor::Person),
        unit if OWED.contains(&unit) => Some(ActFor::Owed),
        _ => Some(ActFor::Own),
    }
}

/// Whether `hold` keeps a say from `unit` with a claim at `priority` from
/// being taken.
pub(super) fn holds(hold: &GateHold, unit: &str, priority: Option<Priority>) -> bool {
    whose(unit, priority).is_some_and(|act| hold.holds(act, Output::Speak))
}

/// The gate as the say action reads it: the bus it is said on.
pub(super) struct Gate(Bus);

impl Gate {
    pub(super) fn new(bus: &Bus) -> Self {
        Self(bus.clone())
    }

    /// Whether what the gate holds now keeps a say from `unit` with a claim
    /// at `priority` from being taken.
    pub(super) fn keeps(&self, unit: &str, priority: Option<Priority>) -> bool {
        held_in(self.0.latest(GateHold::TOPIC).ok().flatten())
            .is_some_and(|hold| holds(&hold, unit, priority))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every scope the contract has.
    const SCOPES: [&str; 5] = ["own", "speak", "move", "light", "all"];

    fn hold(scope: &str) -> GateHold {
        GateHold {
            scopes: vec![scope.to_owned()],
            why: Some("asleep".to_owned()),
            word_us: None,
            told_to_wait: None,
        }
    }

    #[test]
    fn a_persons_say_and_an_owed_one_are_never_held() {
        for scope in SCOPES {
            let hold = hold(scope);
            for unit in PERSONS.iter().chain(&OWED) {
                for priority in [None, Some(Priority::Idle), Some(Priority::Person)] {
                    assert!(!holds(&hold, unit, priority), "{scope} {unit}");
                }
            }
            // The mind's line for a line said to the lamp, and a touch's.
            for unit in [MIND, CONTROLS] {
                assert!(!holds(&hold, unit, Some(Priority::Person)), "{unit}");
            }
        }
    }

    /// `pai-skills` weighed the run, and the choice the mind's go: neither is
    /// weighed again here, whatever is held.
    #[test]
    fn a_say_weighed_already_is_not_weighed_again() {
        for scope in SCOPES {
            let hold = hold(scope);
            for priority in [None, Some(Priority::Idle), Some(Priority::Skill)] {
                assert!(!holds(&hold, SKILLS, priority), "{scope}");
            }
            assert!(!holds(&hold, MIND, Some(Priority::Skill)), "{scope}");
        }
    }

    /// A hold read holds only while pai-gate says it: none said, one that
    /// lapsed (the gate says it each second, and it lasts 3 s), one another
    /// program said, or one with no scope known here holds nothing.
    #[test]
    fn a_hold_holds_only_while_the_gate_says_it() {
        use std::sync::{
            Arc,
            atomic::{AtomicU64, Ordering},
        };
        let root = std::env::temp_dir().join(format!("vgate{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        struct Gone(std::path::PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _gone = Gone(root.clone());
        // On the test's own clocks: a hold's age is judged by the wall clock
        // it was sent at.
        let wall_ms = Arc::new(AtomicU64::new(1_800_000_000_000));
        let bus = Bus::new(&root).unwrap().clocks(
            {
                let wall_ms = wall_ms.clone();
                move || wall_ms.load(Ordering::Relaxed)
            },
            {
                let wall_ms = wall_ms.clone();
                move || wall_ms.load(Ordering::Relaxed) * 1_000
            },
        );
        let gate = Gate::new(&bus);
        let own = "pai-body.service";
        assert!(!gate.keeps(own, None), "nothing said");
        let say = |source: &str, scopes: &[&str]| {
            let mut publisher = bus
                .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), source)
                .unwrap();
            let hold = GateHold {
                scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
                why: Some("asleep".to_owned()),
                word_us: None,
                told_to_wait: None,
            };
            publisher
                .publish_json(bus.now().monotonic_us, &hold)
                .unwrap();
        };
        let now_ms = wall_ms.load(Ordering::Relaxed);
        wall_ms.store(now_ms - 10_000, Ordering::Relaxed);
        say(SOURCE, &["own"]);
        wall_ms.store(now_ms, Ordering::Relaxed);
        assert!(!gate.keeps(own, None), "lapsed");
        say(SOURCE, &["own"]);
        assert!(gate.keeps(own, None), "said now");
        assert!(!gate.keeps(SKILLS, None), "weighed");
        say("mood", &["own"]);
        assert!(!gate.keeps(own, None), "another's");
        say(SOURCE, &["dream"]);
        assert!(!gate.keeps(own, None), "unknown scope");
    }

    #[test]
    fn any_other_say_is_the_lamps_own_held_by_speech() {
        for (scope, held) in [
            ("own", true),
            ("all", true),
            ("speak", true),
            ("move", false),
            ("light", false),
            // A newer gate's scope holds nothing here.
            ("dream", false),
        ] {
            let hold = hold(scope);
            assert_eq!(holds(&hold, "pai-body.service", None), held, "{scope}");
            // Only the parts that may say `person` are spared by it.
            for priority in [None, Some(Priority::Idle), Some(Priority::Conversation)] {
                assert_eq!(holds(&hold, MIND, priority), held, "{scope}");
            }
            assert_eq!(holds(&hold, CONTROLS, None), held, "{scope}");
        }
    }
}
