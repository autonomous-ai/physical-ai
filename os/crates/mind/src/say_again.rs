//! `say_again`: the lamp's last words once more, as they were. The model has them in the talk, but all it can do with them is
//! write new ones: after a story "Once more, please." brought another story 2 times of 10, and of thirty answers asked for
//! again 4 came back in the same words (27 Dec, #13006). So the words are said here, from where they are kept
//! ([`crate::held::Held::once_more`]), and the model only says that they are wanted. As a mark in its words, like
//! `[go_on]`, it wrote it 0 times of 42.
//!
//! What it says is an answer and no deed: nothing is kept of the call for the next lines.
use serde_json::{Value, json};

pub const NAME: &str = "say_again";

/// The function as the model is given it: with every line of a person's, so that what comes first in each ask stays the same.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": "Say your last words to them once more: they didn't hear, or want it again. Written by you they come out in other words, so write nothing.",
        "parameters": {"type": "object", "properties": {}},
    }})
}

/// What the model is told where there are no such words.
pub fn nothing() -> Value {
    json!({"ok": false, "why": "nothing_to_repeat",
        "next": "Say what they need in your own words: you have just said your last ones again, or there are none that they heard to the end."})
}
