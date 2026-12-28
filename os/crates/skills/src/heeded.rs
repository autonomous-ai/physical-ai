//! Whether somebody has shown that they heard a warning (#13006, 27 Dec). A person who smells smoke calls, looks whether
//! anybody moves, and calls again.
use pai_msgs::{WorldEventKind, WorldView};

/// A touch or a hand raised to the lamp, or a line that `pai-mind` says shows it ([`pai_msgs::AgainHad::HeardAWarning`]): it
/// asks of each line begun after the warning's first sound, whoever said it and to whom. No answer of its is no sign.
/// Nor is a push that the body feels (`body/hand`): it can't tell a hand from what the head bumped into (contract 0.384), and
/// each call lifts the head.
pub fn heeded(world: &WorldView, since_us: u64) -> bool {
    let mut entries = world.happened.iter().flat_map(|list| &list.entries);
    entries.any(|entry| {
        entry.since_us >= since_us
            && match entry.kind {
                WorldEventKind::Touch | WorldEventKind::HandRaised => true,
                _ => entry.heard_a_warning,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_world::World;
    use serde_json::{Value, json};

    /// When the warning began to sound, and somebody's sign after it, by the lamp's clock.
    const WARNED: u64 = 100_000_000;
    const THEN: u64 = WARNED + 5_000_000;

    /// `sign` told to the real world at `at`, and whether that shows it.
    fn after(sign: impl Fn(&mut World, u64), at: u64) -> bool {
        let mut world = World::new();
        sign(&mut world, at);
        heeded(&world.view(THEN + 1_000_000, false), WARNED)
    }

    fn is<T: serde::de::DeserializeOwned>(value: Value) -> T {
        serde_json::from_value(value).unwrap()
    }

    fn judged(world: &mut World, at: u64, again: Option<&str>) {
        let verdict = json!({"line": "l-1", "called": {"open": true, "why": "for_me"}, "waited_ms": 0,
            "at_us": at, "settled": true, "again": again});
        world.verdict(&is(verdict), at);
    }

    #[test]
    fn a_line_that_shows_it_or_a_hand() {
        let line = |again: Option<&'static str>| {
            move |world: &mut World, at: u64| {
                judged(world, at, None);
                judged(world, at, again);
            }
        };
        assert!(
            !after(line(None), THEN),
            "to the lamp: it may be of the weather"
        );
        assert!(!after(line(Some("had")), THEN));
        assert!(after(line(Some("heard_a_warning")), THEN));
        let touched = |world: &mut World, at: u64| {
            let stamp = json!({"clock_id": "controls", "at_us": at, "sequence": 1});
            let touch = json!({"stamp": stamp, "session_id": "s1", "reader_session_id": "r1", "enabled": true,
                "source": "head", "name": "head", "contact_id": 1, "gesture": "tap", "when_speaking": "stop",
                "when_quiet": "attend", "began_us": at, "observed_us": at, "active_mask": 1,
                "active_names": ["front"], "distance": 0.0, "speed": 0.0});
            world.touch(&is(touch), at);
        };
        let held = |world: &mut World, at: u64| {
            world.hand(&is(json!({"pushed": true, "since_us": at})), at);
        };
        let raised = |world: &mut World, at: u64| {
            let seen = json!({"kind": "raised_hand", "confidence": 0.9, "x": 0.5, "y": 0.5, "size": 0.07, "from": "hand"});
            world.gesture_seen(&is(seen), at);
        };
        assert!(
            !after(held, THEN),
            "it may be a shelf that the head bumped into"
        );
        type Sign<'a> = &'a dyn Fn(&mut World, u64);
        let seen: [(&str, Sign); 3] = [
            ("heard", &line(Some("heard_a_warning"))),
            ("touched", &touched),
            ("raised", &raised),
        ];
        for (what, sign) in seen {
            assert!(after(sign, THEN), "{what}");
            assert!(!after(sign, WARNED - 1_000_000), "{what} before it");
        }
        assert!(!after(|_, _| {}, THEN));
    }
}
