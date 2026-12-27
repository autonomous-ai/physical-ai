//! What a person may ask about their own face (contract 0.202): that the lamp learns it, forgets it, or may tell others
//! they came by. `pai-act` asks each of `pai-eyes`, on `eyes/who`, for the line a person said.
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Learns the face of the one person at the lamp, under the name they said.
pub const REMEMBER_FACE: &str = "remember_face";
/// Forgets the face of whoever said the line.
pub const FORGET_FACE: &str = "forget_face";
/// Their yes or no, once the lamp asked whether it may keep the face somebody added from a photo of them.
pub const KEEP_PHOTO_FACE: &str = "keep_photo_face";

/// What is asked for the person whose line it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TheirWish {
    /// Their face is forgotten.
    Forget,
    /// Others may be told they were here: taken only from the known face at the lamp now.
    Tell,
    /// Others may not.
    DontTell,
}

/// One ask on `eyes/who` for the person who said a line, by memory's id: no name is sent, so nobody's face is reached by
/// a name a model wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TheirFace {
    /// Memory's id of who said the line ([`crate::known::is_person_id`]).
    pub theirs: String,
    #[serde(rename = "do")]
    pub wish: TheirWish,
}

impl TheirFace {
    /// The ask in `body`, if it is one with a person's id.
    pub fn of(body: &[u8]) -> Option<Self> {
        let ask: Self = serde_json::from_slice(body).ok()?;
        crate::known::is_person_id(&ask.theirs).then_some(ask)
    }
}

/// Whether a call is about the asker's own face, with inputs its tool takes.
pub fn asks_their_face(name: &str, args: &Value) -> bool {
    is_their_face(name) && crate::RobotTool::check(name, args, crate::ToolCaller::Talk).is_ok()
}

pub fn is_their_face(name: &str) -> bool {
    [REMEMBER_FACE, FORGET_FACE, KEEP_PHOTO_FACE].contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_ask_names_a_person_by_id_and_nothing_more() {
        let of = |body: Value| TheirFace::of(body.to_string().as_bytes());
        let id = crate::known::person_id("Generated Person");
        for (word, wish) in [
            ("forget", TheirWish::Forget),
            ("tell", TheirWish::Tell),
            ("dont_tell", TheirWish::DontTell),
        ] {
            let ask = of(json!({"theirs": id, "do": word})).unwrap();
            assert_eq!((ask.theirs.as_str(), ask.wish), (id.as_str(), wish));
            assert_eq!(json!(ask), json!({"theirs": id, "do": word}));
        }
        assert_eq!(
            of(json!({"theirs": "Generated Person", "do": "forget"})),
            None
        );
        assert_eq!(of(json!({"theirs": id, "do": "remember"})), None);
        assert_eq!(of(json!({"theirs": id})), None);
        assert_eq!(of(json!({"theirs": id, "do": "forget", "name": "A"})), None);
    }

    /// Both are for a person's own line, as a setting is.
    #[test]
    fn only_a_persons_line_asks_about_a_face() {
        let ask = |from: &str, asked_by: Option<&str>, name: &str, args: Value| {
            let mut ask = json!({"id": "s-1", "at_us": 5, "cause": "l-1", "from": from,
                "action": {"kind": "call", "what": name, "args": args}});
            if let Some(line) = asked_by {
                ask["asked_by"] = json!(line);
            }
            let ask: crate::ActRequest = serde_json::from_value(ask).unwrap();
            ask.check().is_ok()
        };
        let named = || json!({"name": "Anna Lee", "said": "I'm Anna Lee."});
        assert!(ask("talk", Some("l-1"), REMEMBER_FACE, named()));
        assert!(ask("talk", Some("l-1"), FORGET_FACE, json!({})));
        assert!(!ask("talk", None, FORGET_FACE, json!({})));
        // Whose it is may come with it, and with no other of these.
        for (name, args, takes) in [
            (FORGET_FACE, json!({}), true),
            (KEEP_PHOTO_FACE, json!({"keep": true}), false),
        ] {
            let asked: crate::ActRequest = serde_json::from_value(json!({"id": "a-1", "at_us": 1, "cause": "l-1",
                "asked_by": "l-1", "from": "talk", "action": {"kind": "call", "what": name, "args": args},
                "caller": {"asker": {"person": "p-00000000000000a1"}}}))
            .unwrap();
            assert_eq!(asked.check().is_ok(), takes, "{name}");
        }
        assert!(!ask("thought", Some("l-1"), REMEMBER_FACE, named()));
        assert!(!ask("skill", Some("l-1"), FORGET_FACE, json!({})));
        // A forget names nobody: it is for whoever said it.
        assert!(!ask("talk", Some("l-1"), FORGET_FACE, named()));
        // They may not have said their name yet: that is for the lamp to ask, not for a model to fill in.
        assert!(ask("talk", Some("l-1"), REMEMBER_FACE, json!({})));
        for keep in [true, false] {
            let answer = json!({"keep": keep});
            assert!(ask("talk", Some("l-1"), KEEP_PHOTO_FACE, answer.clone()));
            assert!(!ask("talk", None, KEEP_PHOTO_FACE, answer));
        }
        assert!(!ask("talk", Some("l-1"), KEEP_PHOTO_FACE, json!({})));
    }
}
