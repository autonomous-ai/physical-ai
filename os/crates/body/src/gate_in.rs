//! Brain v3: `gate/hold`, obeyed by the body (`docs/brain-v3-contract.md`,
//! "What a hold holds"; `docs/body.md`, "Held by the gate"). While the gate
//! holds the lamp's own moves, `body/move` starts none of them, and a lamp at
//! rest makes no shift.
//!
//! What a hold holds is `GateHold::holds`' to say, never weighed here. This
//! part says only whose an ask on `body/move` is; its output is always a
//! move:
//!
//! - **A person's:** the mind's at `person`, the line said to the lamp. No
//!   scope holds it.
//! - **Weighed already:** `pai-skills`' asks, as it weighs each run before it
//!   begins, and the mind's at `skill`, each carrying a go the choice weighed
//!   ("An act is weighed once").
//! - **The lamp's own** is every other.
//!
//! Read as `pai-actions` and the voice read it, so a lamp without the gate
//! moves as before.
use crate::claims::SceneClock;
use pai_bus::{Bus, Message};
use pai_msgs::{ActFor, GateHold, Output, Priority};
use std::{
    io,
    time::{Duration, Instant},
};

/// The name pai-gate publishes under (`gate/src/main.rs`).
const SOURCE: &str = "gate";
/// Who a held ask's outcome names as having held it.
pub(crate) const BY: &str = "pai-gate";
/// The code a held ask is answered with, and its outcome's `why`.
pub(crate) const HELD: &str = "held";
/// The gate says its hold each second, and a shift at rest is slow.
const LOOK_EVERY: Duration = Duration::from_secs(1);

const MIND: &str = "pai-mind.service";
const SKILLS: &str = "pai-skills.service";

/// The hold the last `gate/hold` says: none when there is none, it has
/// expired (the gate said nothing for 3 s, by the clock its header names), it
/// can't be read, or another program said it.
fn held_in(message: Option<Message>) -> Option<GateHold> {
    let message = message.filter(|m| !m.expired && m.header.source == SOURCE)?;
    let hold = message.parse::<GateHold>().ok()?;
    hold.check().is_ok().then_some(hold)
}

/// Whose an ask from `unit` with a claim at `priority` is: none when it was
/// weighed already, by the part that started its act.
fn whose(unit: Option<&str>, priority: Priority) -> Option<ActFor> {
    match unit {
        Some(SKILLS) => None,
        Some(MIND) if priority == Priority::Skill => None,
        Some(MIND) if priority == Priority::Person => Some(ActFor::Person),
        _ => Some(ActFor::Own),
    }
}

/// The body's end of `gate/hold`.
pub struct GateIn {
    bus: Bus,
    looked: Option<Instant>,
    still: bool,
}

impl GateIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            looked: None,
            still: false,
        }
    }

    /// On this lamp's bus, or on a scene's clock where there is one: the
    /// gate says its hold on that.
    pub fn from_environment(scene: Option<&SceneClock>) -> io::Result<Self> {
        let bus = Bus::from_environment()?;
        Ok(Self::on(match scene {
            Some(scene) => scene.bus(bus),
            None => bus,
        }))
    }

    fn holds(&self, act: ActFor) -> bool {
        held_in(self.bus.latest(GateHold::TOPIC).ok().flatten())
            .is_some_and(|hold| hold.holds(act, Output::Move))
    }

    /// Whether what the gate holds now keeps an ask from `unit` with a claim
    /// at `priority` from starting.
    pub(crate) fn keeps(&self, unit: Option<&str>, priority: Priority) -> bool {
        whose(unit, priority).is_some_and(|act| self.holds(act))
    }

    /// Whether it holds the lamp's own moves, looked at once a second. Never
    /// waits longer than a file read.
    pub fn still(&mut self) -> bool {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            let still = self.holds(ActFor::Own);
            if still != self.still {
                let says = if still { "holds" } else { "lets go of" };
                eprintln!("pai-body: the gate {says} the lamp's own moves");
            }
            self.still = still;
        }
        self.still
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::GateScope;

    const PRIORITIES: [Priority; 5] = [
        Priority::Idle,
        Priority::Skill,
        Priority::Conversation,
        Priority::Safety,
        Priority::Person,
    ];

    struct Root(std::path::PathBuf);
    impl Root {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("bg-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Self(root)
        }
        fn bus(&self) -> Bus {
            Bus::new(&self.0).unwrap()
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn hold(scope: &str) -> GateHold {
        GateHold {
            scopes: vec![scope.to_owned()],
            why: Some("asleep".to_owned()),
        }
    }

    /// Only the lamp's own is held, and only by a scope that holds moves.
    #[test]
    fn the_gate_holds_the_lamps_own_asks_and_no_others() {
        let root = Root::new("whose");
        let gate = GateIn::on(root.bus());
        let mut said = root
            .bus()
            .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), SOURCE)
            .unwrap();
        for scope in GateScope::EVERY {
            said.publish_json(1, &hold(scope.as_str())).unwrap();
            let moves = matches!(scope, GateScope::Own | GateScope::Move | GateScope::All);
            for priority in PRIORITIES {
                assert!(!gate.keeps(Some(SKILLS), priority), "weighed: {priority:?}");
                let own = !matches!(priority, Priority::Skill | Priority::Person);
                assert_eq!(
                    gate.keeps(Some(MIND), priority),
                    own && moves,
                    "{scope:?} {priority:?}"
                );
            }
        }
    }

    /// A lamp with no gate, one whose gate holds nothing, and one where
    /// another program says a hold all move as before. A scope not known here
    /// is passed over, and the ones known still hold.
    #[test]
    fn it_is_still_only_while_the_gate_itself_says_so() {
        let root = Root::new("still");
        let mut gate = GateIn::on(root.bus());
        let look = |gate: &mut GateIn| {
            gate.looked = None;
            gate.still()
        };
        assert!(!look(&mut gate), "nothing said");
        let declared = GateHold::declaration();
        let mut other = root
            .bus()
            .publisher_declared(GateHold::TOPIC, &declared, "skills")
            .unwrap();
        other.publish_json(1, &hold("move")).unwrap();
        assert!(!look(&mut gate), "another program's");
        let mut said = root
            .bus()
            .publisher_declared(GateHold::TOPIC, &declared, SOURCE)
            .unwrap();
        said.publish_json(1, &hold("move")).unwrap();
        assert!(look(&mut gate));
        let nothing = GateHold {
            scopes: vec![],
            why: None,
        };
        said.publish_json(2, &nothing).unwrap();
        assert!(gate.still(), "looked at once a second");
        assert!(!look(&mut gate));
        said.publish_json(3, &hold("dream")).unwrap();
        assert!(!look(&mut gate), "a scope there is not");
        let newer = GateHold {
            scopes: vec!["dream".into(), "own".into()],
            why: Some("asleep".into()),
        };
        said.publish_json(4, &newer).unwrap();
        assert!(look(&mut gate));
    }

    /// The gate gone for longer than its hold lasts holds nothing.
    #[test]
    fn a_hold_ends_with_the_gate_that_said_it() {
        let root = Root::new("gone");
        let old = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
            - 3_500;
        let then = pai_bus::monotonic_us().saturating_sub(3_500_000);
        let mut said = root
            .bus()
            .clocks(move || old, move || then)
            .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), SOURCE)
            .unwrap();
        said.publish_json(then, &hold("own")).unwrap();
        assert!(!GateIn::on(root.bus()).still());
    }
}
