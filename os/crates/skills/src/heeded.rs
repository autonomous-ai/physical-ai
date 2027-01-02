//! Whether somebody has shown that they heard a warning (#13006, 27 Dec). A person who smells smoke calls, looks whether
//! anybody moves, and calls again.
use pai_msgs::{WorldEventKind, WorldView};

/// A hand on the lamp or raised to it, or words begun after `since_us` by a face in view or to the lamp. A television has no
/// face and doesn't talk to it, and whoever talks on over the warning hasn't shown anything.
pub fn heeded(world: &WorldView, since_us: u64) -> bool {
    let entries = || world.happened.iter().flat_map(|list| &list.entries);
    entries().any(|entry| {
        if entry.since_us < since_us {
            return false;
        }
        match entry.kind {
            WorldEventKind::Touch | WorldEventKind::HandOn | WorldEventKind::HandRaised => true,
            WorldEventKind::Heard => entry.heard.as_ref().is_some_and(|line| {
                let to_it = |of: &pai_msgs::Called| of.open;
                let judged = entries().any(|later| {
                    later.r#ref == entry.r#ref && later.judged.as_ref().is_some_and(to_it)
                });
                let said = line.words.is_some() || line.words_unknown;
                said && (line.face.is_some() || line.called.as_ref().is_some_and(to_it) || judged)
            }),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn after(entries: Value) -> bool {
        let world = json!({"people_in_view": 1, "known_in_view": 0, "facing_lamp": 1, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": false, "window_left_ms": 0,
            "tasks_running": 0, "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
            "at_ms": 1, "seq": 1, "happened": {"n": 9, "entries": entries}});
        heeded(&serde_json::from_value(world).unwrap(), 100)
    }

    #[test]
    fn a_word_or_a_hand_of_somebody_who_is_there() {
        let line = |since_us: u64, heard: Value| json!({"n": 1, "kind": "heard", "ref": "l-1", "at_us": since_us + 50, "since_us": since_us, "heard": heard});
        let words = |face: Option<&str>, open: bool| json!({"words": "Oh! The toast.", "face": face, "faced": false, "called": {"open": open}});
        assert!(
            after(json!([line(120, words(Some("f1"), false))])),
            "a face said it"
        );
        assert!(after(json!([line(120, words(None, true))])), "to the lamp");
        assert!(
            !after(json!([line(120, words(None, false))])),
            "a television"
        );
        assert!(
            !after(json!([line(80, words(Some("f1"), false))])),
            "they talk on over it"
        );
        let judged = json!({"n": 2, "kind": "judged", "ref": "l-1", "at_us": 190, "since_us": 190, "judged": {"open": true}});
        assert!(after(json!([line(120, words(None, false)), judged])));
        for (kind, hand) in [
            ("touch", true),
            ("hand_raised", true),
            ("face_came", false),
            ("laughed", false),
        ] {
            let entry = |at: u64| json!([{"n": 1, "kind": kind, "at_us": at, "since_us": at}]);
            assert_eq!(after(entry(120)), hand, "{kind}");
            assert!(!after(entry(90)), "{kind} before it");
        }
        assert!(!after(json!([])));
    }
}
