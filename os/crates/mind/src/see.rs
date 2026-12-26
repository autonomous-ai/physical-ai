//! `see`: the talk looks for itself (contract 0.237). A person asks something only eyes can answer
//! ("What does this label say?"), its model calls `see`, and the camera's newest picture goes back to
//! it as the tool's answer: no other model is asked, and the head doesn't move (that is `look`).
//! What they hear meanwhile is in the call (`say`, as a search's, [`crate::search::say_of`]). When
//! something in the picture is too small to tell, the model asks for that part of it, `closer`, and
//! has it at the camera's own size, as somebody leans in (contract 0.393).
//!
//! The picture is `pai-eyes`' (`camera/glimpse`, a private call), which judges each ask by the
//! camera's permission and the yes to being seen. It stays in the one answer it was taken for: the
//! mind writes it to no journal, record or history.
use pai_msgs::camera_glimpse::{Glimpse, Part};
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

/// About the time to the camera's next frame.
pub const FRAME: Duration = Duration::from_millis(40);
/// The most a turn of the head asked before it, in the same answer, is waited for: on the lamp a look
/// at the desk took 2.2 to 3.8 s. Its own outcome ends the wait.
pub const ARRIVED: Duration = Duration::from_secs(4);

/// What the model is told where it is offered `see`, and only there: with the text's old "you ask to
/// see it", it asked the person to hold up what it could have looked at (8069215920 on #12964).
/// It names what only a picture tells, and orders no look. While it ended in "Look before you
/// guess.", it took a picture at "Is it done yet?" of its agent's work, 35 of 54; without that, and
/// with the work told as read now (`work.rs`), 13 (core-loop-m2, 26 Dec).
pub const TOLD: &str = "\n\nWhat is in front of you now you know only from see, which takes a picture at once: before that \
you can't tell whether a thing is there.";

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
    /// It asked for a part of the picture there isn't.
    pub const NO_PART: &str = "no_such_part";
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

/// Which part of the picture the call asks for: none is the whole.
pub fn part_of(args: &Value) -> Result<Option<Part>, &'static str> {
    match args.get("closer").filter(|closer| !closer.is_null()) {
        None => Ok(None),
        Some(closer) => (closer.as_str().and_then(Part::named))
            .map(Some)
            .ok_or(why::NO_PART),
    }
}

/// What the eyes are asked.
pub fn ask_of(part: Option<Part>) -> Value {
    let mut ask = json!({"longest": LONGEST});
    if let Some(part) = part {
        ask["part"] = part.name.into();
    }
    ask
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
/// the count), as the eyes don't measure how sharp a picture is, and that the head was moving:
/// `there` is whether a turn asked before it has ended, None with none asked. `part`: the picture is
/// of that part alone.
pub fn told(
    seen: &Glimpse,
    part: Option<Part>,
    said_us: u64,
    there: Option<bool>,
    world: Option<&Value>,
) -> Value {
    let after_s = seen.at_us.saturating_sub(said_us) as f64 / 1_000_000.0;
    let mut told = json!({
        "ok": true,
        "taken": format!("{after_s:.1} s after they said it"),
        "print": "small or blurred print is easily misread: say so when you aren't sure of it",
    });
    if let Some(part) = part {
        told["closer"] = part.name.into();
    }
    let doing = world.and_then(|world| world["self"]["doing"].as_array());
    let moves = || doing.is_some_and(|doing| doing.iter().any(|one| one["who"] == "body"));
    if there.map_or_else(moves, |there| !there) {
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

    /// A turn asked before the picture tells of the head by itself, and the room's word without one.
    #[test]
    fn the_head_is_told_as_moving_by_the_turn_asked_or_else_by_the_room() {
        let seen = Glimpse {
            width: 640,
            height: 480,
            at_us: 2,
            at_unix_ms: 1,
            changed_pct: None,
        };
        let moves = json!({"self": {"doing": [{"who": "body", "what": "nod"}]}});
        for (there, world, moving) in [
            (Some(true), Some(&moves), false),
            (Some(false), None, true),
            (None, Some(&moves), true),
            (None, None, false),
        ] {
            let told = told(&seen, None, 1, there, world);
            assert_eq!(told["your_head"] == "was moving", moving, "{told}");
        }
    }

    /// The whole at first, then a part by its name: what the eyes are asked, and what is told of it.
    #[test]
    fn a_closer_look_is_of_one_part_of_the_picture() {
        assert_eq!(part_of(&json!({"say": "Hm."})), Ok(None));
        assert_eq!(ask_of(None), json!({"longest": 640}));
        let part = part_of(&json!({"closer": "bottom right"})).unwrap();
        assert_eq!(
            ask_of(part),
            json!({"longest": 640, "part": "bottom right"})
        );
        assert!(pai_msgs::camera_glimpse::asked(&ask_of(part)).is_some());
        let seen = Glimpse {
            width: 640,
            height: 480,
            at_us: 2,
            at_unix_ms: 1,
            changed_pct: None,
        };
        assert_eq!(told(&seen, part, 1, None, None)["closer"], "bottom right");
        assert!(told(&seen, None, 1, None, None).get("closer").is_none());
        for wrong in [json!({"closer": "behind"}), json!({"closer": 3})] {
            assert_eq!(part_of(&wrong), Err(why::NO_PART), "{wrong}");
        }
    }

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
