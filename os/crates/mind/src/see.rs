//! `see`: the talk looks for itself (contract 0.237). A person asks something only eyes can answer
//! ("What does this label say?"), its model calls `see`, and the camera's newest picture goes back to
//! it as the tool's answer: no other model is asked, and the head doesn't move (that is `look`).
//!
//! The picture is `pai-eyes`' (`camera/glimpse`, a private call), which judges each ask by the
//! camera's permission and the yes to being seen. It stays in the one answer it was taken for: the
//! mind writes it to no journal, record or history.
use pai_msgs::camera_glimpse::Glimpse;
use pai_msgs::{ConsentState, RobotTool, ToolCaller};
use serde_json::{Value, json};
use std::time::Duration;

/// The function's name, as the one list has it (`pai_msgs::RobotTool`).
pub const NAME: &str = "see";
/// The picture's longest side: print read at 1280 was read at this size too, and answered 0.4 s
/// sooner (core-loop-m2's count on #12964, 25 Dec).
pub const LONGEST: u32 = 640;
/// The most the eyes are waited for: they need up to 40 ms.
pub const WITHIN: Duration = Duration::from_millis(500);

/// Why there is no picture.
pub mod why {
    /// The slide is shut, or the lamp is muted.
    pub const CLOSED: &str = "camera_closed";
    /// The person has asked not to be looked at (`watching_desk`).
    pub const ASKED_NOT: &str = "asked_not_to_look";
    /// The camera may be open, and gives none.
    pub const NONE: &str = "no_picture";
    /// The eyes don't answer.
    pub const AWAY: &str = "away";
}

/// One picture and what the eyes say of it.
pub struct Seen {
    pub glimpse: Glimpse,
    pub jpeg: Vec<u8>,
}

/// The function as the talk's model is given it.
pub fn tool() -> Option<Value> {
    RobotTool::named(NAME)?.declared(ToolCaller::Talk)
}

/// Why the eyes gave none, read once they have refused: they say every refusal alike.
pub fn refused(world: Option<&Value>, consents: Option<&ConsentState>) -> &'static str {
    if world.is_some_and(|world| world["signals"]["camera"] == false) {
        why::CLOSED
    } else if consents.is_some_and(|said| !said.seen_activity.allowed) {
        why::ASKED_NOT
    } else {
        why::NONE
    }
}

/// What the model is told beside the picture: how long after the person's words it was taken, as
/// what they held up may be down again, that small print is easily misread (it was told as sure in
/// the count), as the eyes don't measure how sharp a picture is, and that the head was moving.
pub fn told(seen: &Glimpse, said_us: u64, world: Option<&Value>) -> Value {
    let after_s = seen.at_us.saturating_sub(said_us) as f64 / 1_000_000.0;
    let mut told = json!({
        "ok": true,
        "taken": format!("{after_s:.1} s after they said it"),
        "print": "small or blurred print is easily misread: say so when you aren't sure of it",
    });
    let moves = world
        .and_then(|world| world["self"]["doing"].as_array())
        .is_some_and(|doing| doing.iter().any(|one| one["who"] == "body"));
    if moves {
        told["your_head"] = json!("was moving");
    }
    told
}

/// A tool's answer with its picture, as the chat wire takes one.
pub fn content(told: &Value, jpeg: &[u8]) -> Value {
    use base64::Engine;
    let jpeg = base64::engine::general_purpose::STANDARD.encode(jpeg);
    json!([
        {"type": "text", "text": told.to_string()},
        {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{jpeg}")}},
    ])
}

/// `message` with no picture in it, for the day's record.
pub fn unpictured(message: &mut Value) {
    let parts = message.get_mut("content").and_then(Value::as_array_mut);
    for part in parts.into_iter().flatten() {
        if part["type"] == "image_url" {
            *part = json!({"type": "text", "text": "a picture"});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_told_by_what_is_so() {
        let world = |camera: bool| Some(json!({"signals": {"camera": camera}}));
        let yes = |allowed: bool| {
            let mut said = ConsentState::default();
            said.seen_activity.allowed = allowed;
            Some(said)
        };
        for (world, yes, told) in [
            (world(false), yes(true), why::CLOSED),
            (world(false), yes(false), why::CLOSED),
            (world(true), yes(false), why::ASKED_NOT),
            (world(true), yes(true), why::NONE),
            (None, None, why::NONE),
        ] {
            assert_eq!(refused(world.as_ref(), yes.as_ref()), told);
        }
    }
}
