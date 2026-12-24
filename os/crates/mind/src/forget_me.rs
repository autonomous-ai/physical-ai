//! "Forget my face" and "forget everything about me" (contract 0.169): offered by one function,
//! asked back once, and done on the same person's yes, as work for an agent is ([`crate::tasks`]).
//! Memory and the eyes each forget their own, and only what they said is told as gone.
//!
//! Stricter than work on two points, as nothing brings it back: the yes is that person's own, by
//! their face, and it is their next line or none.
use crate::acts::{Actors, EYES_WHO, MEMORY_FORGET};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Asks what is to go; nothing goes yet.
pub const FORGET_ME: &str = "forget_me";
/// Their yes.
pub const CONFIRM: &str = "confirm_forget_me";

/// Told when the eyes can't say whose line it is: nobody's things may go for somebody else's word.
pub const CANT_TELL_WHO: &str = "Nothing was forgotten: you can't tell who is asking. Ask them to look at you and say it again. If you don't know their face, you have nothing kept under their name.";
/// Told of an offer.
pub const ASKS: &str = "Not done yet. Ask them once, in a few plain words, whether you should: it can't be brought back. Then stop.";
/// What "everything" leaves, told with what went.
pub const STAYS: &str = "what was said here when you couldn't see who said it, what others told you about them, and reminders they set";

/// How much is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Face,
    Everything,
}

impl What {
    fn of(args: &Value) -> Option<Self> {
        match args["what"].as_str() {
            Some("face") => Some(Self::Face),
            Some("everything") => Some(Self::Everything),
            _ => None,
        }
    }

    fn told(self) -> &'static str {
        match self {
            Self::Face => "forget their face",
            Self::Everything => "forget everything about them, their name and face too",
        }
    }
}

/// What waits for its person's yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub what: What,
    pub person: String,
    pub line: String,
    pub at: Instant,
}

impl Offer {
    /// What `args` ask to forget of `person`, who said `line`; or what the model is told instead.
    pub fn of(args: &Value, person: Option<&str>, line: &str) -> Result<Self, Value> {
        let Some(what) = What::of(args) else {
            return Err(json!({"ok": false, "why": "unknown_ask"}));
        };
        let Some(person) = person else {
            return Err(json!({"ok": false, "why": "who_unknown", "tell": CANT_TELL_WHO}));
        };
        Ok(Self {
            what,
            person: person.to_owned(),
            line: line.to_owned(),
            at: Instant::now(),
        })
    }

    /// Whether `line`, all of it said by `person`, is where its yes may come.
    pub fn may_be_answered(&self, line: &str, person: Option<&str>) -> bool {
        self.line != line
            && person == Some(self.person.as_str())
            && self.at.elapsed() <= crate::tasks::CONFIRM_WITHIN
    }

    /// The note beside the line that may say yes.
    pub fn note(&self) -> String {
        format!(
            "(For you to know, not to answer: you asked this person whether to {}. If they say yes now, call {CONFIRM}. If they say anything else, nothing goes.)",
            self.what.told()
        )
    }
}

fn function(name: &str, description: &str, parameters: Value) -> Value {
    json!({"type": "function", "function": {
        "name": name, "description": description, "parameters": parameters}})
}

/// The function that offers, for a line a person said.
pub fn tool() -> Value {
    function(
        FORGET_ME,
        "Forget the person who is speaking, only when they ask for it: \"forget my face\" is \
         \"face\"; \"forget everything about me\" is \"everything\". One thing they told you is \
         forget, not this. Nothing goes yet: ask them once whether you should.",
        json!({"type": "object", "properties": {"what": {"type": "string",
               "enum": ["face", "everything"]}}, "required": ["what"]}),
    )
}

/// The function that does it, only beside a line that may say yes.
pub fn confirm_tool() -> Value {
    function(
        CONFIRM,
        "Do the forgetting you asked them about. Call it only when they have just said yes to it. \
         Then say in a few words what is gone, and what isn't when the answer names it.",
        json!({"type": "object", "properties": {}}),
    )
}

/// The forget itself, each part by the program that keeps it, under the ask's id. Memory goes
/// first: once the face is gone nobody could be told by it, and a memory still there could never
/// be asked for again. Blocking, as every ask of an actor is.
pub fn run(actors: &dyn Actors, offer: &Offer, ask: &str) -> Value {
    let mut told = json!({"ok": true});
    if offer.what == What::Everything {
        let body = json!({"op": "forget_person", "person": offer.person});
        if let Err(why) = actors.ask(MEMORY_FORGET, &format!("{ask}-m"), &body) {
            return json!({"ok": false, "why": why, "memory": "kept", "face": "kept"});
        }
        told["memory"] = json!("gone");
        // As `next`, so it is worded also after words that came with the call.
        told["next"] = json!(format!("Say what is gone, and that this isn't: {STAYS}."));
    }
    match actors.ask(
        EYES_WHO,
        &format!("{ask}-f"),
        &json!({"forget_id": offer.person}),
    ) {
        // Copies the eyes couldn't search yet: their forget waits for those by itself.
        Ok(answer) if answer["unsearched"].as_u64().unwrap_or(0) > 0 => {
            told["face"] = json!("gone, but an old copy is still being searched for");
        }
        Ok(answer) if answer["forgot"] == true => told["face"] = json!("gone"),
        // Gone already, by the app say: what they asked for is so.
        Ok(answer) if answer["forgot"] == false => told["face"] = json!("not kept"),
        Ok(answer) => {
            told["ok"] = json!(false);
            told["why"] = json!(answer["error"].as_str().unwrap_or("failed"));
            told["face"] = json!("kept");
        }
        Err(why) => {
            told["ok"] = json!(false);
            told["why"] = json!(why);
            told["face"] = json!("kept");
        }
    }
    told
}
