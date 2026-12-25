//! What every setting's call shares, whichever part serves it: how a function is told to the
//! model, what became of a call, and the few words said after it. The volume (`pai-voice`), the
//! light (`pai-light`) and the timers (`pai-schedule`) answer in these, so the talk hears one voice.

use serde_json::{Value, json};

/// The volume's calls answered in numbers, never offered to the model and never said short.
pub const VOLUME_NUMBERS: [&str; 4] = ["volume_level", "volume_to", "volume_step", "volume_muted"];

/// A function as the voice's model is told of it (docs/tools.md).
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Function {
    pub name: &'static str,
    pub description: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
}

/// What became of one call: said to the model either way.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// What was established, as a sentence.
    Done(String),
    /// Done, and nothing changed: it already was so ("My light is already
    /// orange."). Said to the model as a `Done` is. With the switch, a light
    /// or volume call so answered carries its own few words too
    /// ([`already_say`]), told that nothing changed ([`SHORT_ALREADY_NEXT`])
    /// and marked `"already"`, so the voice never takes it for a change made:
    /// the voice says them at once, where without them a light that couldn't
    /// change waited for the next chat round, 2.8 to 3.3 s against 1.3 to 1.8 s
    /// with the voice's answer at once off (lamp-4ace on 31 Oct, the first
    /// builder on #4710 at 17:35).
    Already(String),
    /// Why it was not done, or could not be confirmed, as a sentence.
    Failed(String),
}
impl Outcome {
    /// The line that answers the call.
    pub fn line(&self) -> Value {
        match self {
            Self::Done(said) | Self::Already(said) => {
                json!({"ok": true, "result": {"result": said}})
            }
            Self::Failed(said) => json!({"ok": false, "error": said}),
        }
    }

    /// The line that answers `name`, short when the call is one of the
    /// light's or the volume's and was done: the model is told
    /// to say only a word or two after it ([`SHORT_NEXT`]). The change is
    /// the answer, seen or heard; the words after it only cost time
    /// (the first builder on #705, 13:4x). What was
    /// established is still told, and a call not done, or one that changed
    /// nothing ([`Outcome::Already`]), is said as before. The line carries
    /// the call's own words too ([`short_say`], `"say"`), which the voice's
    /// second route speaks in place of a further chat round when every call
    /// of a turn is so answered (#2877).
    pub fn line_for(&self, name: &str) -> Value {
        match self {
            Self::Done(said) if is_short(name) => {
                json!({"ok": true, "result": {"result": said, "next": SHORT_NEXT, "say": short_say(name)}})
            }
            Self::Already(said) if is_short(name) => {
                json!({"ok": true, "result": {"result": said, "already": true, "next": SHORT_ALREADY_NEXT, "say": already_say(name)}})
            }
            _ => self.line(),
        }
    }
}

/// What the model is told to say after a light or volume change it asked
/// for.
pub const SHORT_NEXT: &str = "It is done. About this change, say only a word or two, in your own words and not the same each time. Answer anything else they asked as you would.";

/// Whether `name` is answered short: the light's and the
/// volume's functions, whose change is the answer.
pub fn is_short(name: &str) -> bool {
    name.starts_with("light_") || (name.starts_with("volume_") && !VOLUME_NUMBERS.contains(&name))
}

/// The call's own short line for a change answered short (#2877): a step
/// is named by its way ("Brighter.", "Quieter."), anything else is
/// "Done.". At most two words, as the battery's row asks of the reply
/// after "make it brighter" (#2877).
pub fn short_say(name: &str) -> &'static str {
    match name {
        "light_brighter" => "Brighter.",
        "light_dimmer" => "Dimmer.",
        "light_warmer" => "Warmer.",
        "light_cooler" => "Cooler.",
        "volume_up" => "Louder.",
        "volume_down" => "Quieter.",
        _ => SHORT_DONE_SAY,
    }
}

/// [`short_say`] for a change with no way to name: on, off, a colour, mute
/// and unmute.
pub const SHORT_DONE_SAY: &str = "Done.";

/// What the model is told after a light or volume call that changed
/// nothing ([`Outcome::Already`]).
pub const SHORT_ALREADY_NEXT: &str = "Nothing changed: it already was so. About this, say only a few words, in your own words. Answer anything else they asked as you would.";

/// The call's own words when it changed nothing ([`Outcome::Already`]): a
/// step at its end says so in the lamp's own voice ("I'm already as warm as
/// I go.", as the model put it on lamp-4ace on 31 Oct), anything else
/// [`SHORT_ALREADY_SAY`].
pub fn already_say(name: &str) -> &'static str {
    match name {
        "light_brighter" => "I'm already as bright as I go.",
        "light_dimmer" => "I'm already as dim as I go.",
        "light_warmer" => "I'm already as warm as I go.",
        "light_cooler" => "I'm already as cool as I go.",
        "volume_up" => "I'm already as loud as I go.",
        "volume_down" => "I'm already as quiet as I go.",
        _ => SHORT_ALREADY_SAY,
    }
}

/// [`already_say`] for a call with no end to name: on, off, a colour, mute
/// and unmute, each already so.
pub const SHORT_ALREADY_SAY: &str = "It already is.";

/// Every line the executive itself says after a light or volume call
/// ([`short_say`] and [`already_say`], each once). The voice reads a reply
/// that is or opens with one of them, in a turn that made no such call, as
/// a claim of an action never done (`PAI_ACTION_CLAIM_CHECKED`, #5215);
/// its own copy is held equal to this by a test of the voice's, and a test
/// here holds this equal to what the two functions say.
pub const SAID_LINES: [&str; 14] = [
    "Brighter.",
    "Dimmer.",
    "Warmer.",
    "Cooler.",
    "Louder.",
    "Quieter.",
    SHORT_DONE_SAY,
    "I'm already as bright as I go.",
    "I'm already as dim as I go.",
    "I'm already as warm as I go.",
    "I'm already as cool as I go.",
    "I'm already as loud as I go.",
    "I'm already as quiet as I go.",
    SHORT_ALREADY_SAY,
];

/// The list as the voice reads it.
pub fn catalog_file(functions: &[Function]) -> String {
    json!({"tools": functions}).to_string()
}
