//! `see`: the talk looks for itself (contract 0.237). A person asks something only eyes can answer
//! ("What does this label say?"), its model calls `see`, and the camera's newest picture goes back to
//! it as the tool's answer: no other model is asked, and the head doesn't move (that is `look`).
//! What they hear meanwhile is in the call (`say`, as a search's, [`crate::search::say_of`], 0.393).
//!
//! The picture is `pai-eyes`' (`camera/glimpse`, a private call), which judges each ask by the
//! camera's permission and the yes to being watched. Who asks with their own words now has said yes to
//! that one picture, and the mind tells the eyes so (`they_asked`, 0.402). It stays in the one answer it was taken for: the
//! mind writes it to no journal, record or history.
use pai_msgs::camera_glimpse::Glimpse;
use pai_msgs::{ConsentState, RobotTool, ToolCaller};
use serde_json::{Value, json};
use std::time::Duration;

/// The function's name, as the one list has it (`pai_msgs::RobotTool`).
pub const NAME: &str = "see";
/// The picture's longest side: all the camera has. Print is read as well at 640, but of 37 small
/// things on real desks (a phone, keys, a stapler) the talk found 28 at this size and 16 at that one
/// (tests-9674's count on #12992, 26 Dec). It takes 0.2 to 0.5 s more, while they hear its `say`.
pub const LONGEST: u32 = 1280;
/// The most the eyes are waited for: they need up to 40 ms.
pub const WITHIN: Duration = Duration::from_millis(500);

/// The most a skill's pose takes to begin once its run was taken: 0.4 to 0.8 s on the virtual lamp (27 Dec). A head that
/// hasn't begun by then is there already, as at the second look at one page.
pub const BEGINS: Duration = Duration::from_millis(1_200);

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
    /// The person has asked not to be looked at (`watching_desk`), and didn't ask for this picture
    /// themselves: a program's note, or what the lamp does by itself at a time.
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

/// `declared`, a skill's function that looks ([`crate::acts::LOOKS`]), with what they hear meanwhile, as [`tool`]'s own.
pub fn says_so(mut declared: Value) -> Value {
    let own = tool().unwrap_or_default();
    let parameters = &mut declared["function"]["parameters"];
    parameters["properties"]["say"] = own["function"]["parameters"]["properties"]["say"].clone();
    match parameters["required"].as_array_mut() {
        Some(required) => required.push("say".into()),
        None => parameters["required"] = json!(["say"]),
    }
    declared
}

/// What a skill's note is, where it looked and there is no picture.
pub const UNSEEN: &str = "You have no picture, so you know nothing of what is there. Say that you couldn't see it, and \
why. Judge nothing.";

/// What it is where the picture was to be checked first, and no answer came: judged with its first word, "7 x 8 = 54" was
/// "Looks good to me" (our Qwen, 27 Dec, `os/tools/brain-counts/talk/page_check.py`).
pub const UNCHECKED: &str = "You have the picture, but it couldn't be checked just now, so you don't know whether what \
stands there is right. Tell them that in a few words, and that they can ask again.";

/// The most that check is waited for. They have heard that it looks; twenty pages took 0.8 s each in the middle.
pub const CHECKED: Duration = Duration::from_secs(10);

/// The most tokens of its answer: a full page, each line twice.
pub const A_CHECK: u32 = 2_000;

/// The picture alone, for a question of its own.
pub fn alone(jpeg: &[u8]) -> Value {
    content(&Value::Null, jpeg)[1].take()
}

/// What such a check found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Its one sentence for the talk: `tell`, the last field of its JSON.
    pub tell: String,
    /// With what the skill's function runs once more before a word is said (`again`): point light's turn to a book off to the
    /// side. The look knew the place in 16 of 16, and the talk, told of it, said "I see it" and turned in 5 (27 Dec).
    pub again: Option<serde_json::Map<String, Value>>,
}

pub fn found(answer: &str) -> Option<Found> {
    let json = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    let mut said = serde_json::from_str::<Value>(json).ok()?;
    let tell = said["tell"].as_str()?.trim().to_owned();
    let again = match said["again"].take() {
        Value::Object(mut args) => {
            // `{"toward": null}` is "nowhere else", written into the shape it was shown: run with that, it was refused, and a
            // book right under the light was told as off to the side.
            args.retain(|_, value| !value.is_null());
            (!args.is_empty()).then_some(args)
        }
        _ => None,
    };
    (!tell.is_empty()).then_some(Found { tell, again })
}

/// Where a skill's question to its picture has this, it is given what they said, quoted.
const ASKED: &str = "{asked}";

/// `question`, with what they `said` where it asks for that.
pub fn of_their_words(question: &str, said: &str) -> String {
    question.replace(ASKED, &json!(said).to_string())
}

/// What the talk is told where the turn it was to make was refused: `tell` spoke of it as made.
pub const NOT_TURNED: &str =
    "You saw it, but it lies off to the side, and you couldn't turn to it. Say so in a few words.";

/// Why the eyes gave none, read once they have refused: they say every refusal alike. Where `they_asked`
/// for it, their wish not to be watched kept nothing back.
pub fn refused(
    world: Option<&Value>,
    consents: Option<&ConsentState>,
    they_asked: bool,
) -> &'static str {
    if world.is_some_and(|world| world["signals"]["camera"] == false) {
        why::CLOSED
    } else if !they_asked && consents.is_some_and(|said| !said.seen_activity.allowed) {
        why::ASKED_NOT
    } else {
        why::NONE
    }
}

/// What the model is told beside the picture: how long after the person's words it was taken, as
/// what they held up may be down again, that small print is easily misread (it was told as sure in
/// the count), as the eyes don't measure how sharp a picture is, that nobody can see whether somebody is a he or a she (the
/// thinking is told the same, `thought/record.md`), and that the head was moving:
/// `there` is whether a turn asked before it has ended, None with none asked.
pub fn told(seen: &Glimpse, said_us: u64, there: Option<bool>, world: Option<&Value>) -> Value {
    let after_s = seen.at_us.saturating_sub(said_us) as f64 / 1_000_000.0;
    let mut told = json!({
        "ok": true,
        "taken": format!("{after_s:.1} s after they said it"),
        "print": "small or blurred print is easily misread: say so when you aren't sure of it",
        "somebody": "whether somebody is a he or a she can't be seen, only told: until then they are \"they\"",
    });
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
            pose: None,
            larger: None,
        };
        let moves = json!({"self": {"doing": [{"who": "body", "what": "nod"}]}});
        for (there, world, moving) in [
            (Some(true), Some(&moves), false),
            (Some(false), None, true),
            (None, Some(&moves), true),
            (None, None, false),
        ] {
            let told = told(&seen, 1, there, world);
            assert_eq!(told["your_head"] == "was moving", moving, "{told}");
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
        for (world, yes, they_asked, told) in [
            (world(false), yes(true), true, why::CLOSED),
            (world(false), yes(false), false, why::CLOSED),
            (world(true), yes(false), false, why::ASKED_NOT),
            (world(true), yes(false), true, why::NONE),
            (world(true), yes(true), true, why::NONE),
            (None, None, false, why::NONE),
        ] {
            assert_eq!(refused(world.as_ref(), yes.as_ref(), they_asked), told);
        }
    }
}
