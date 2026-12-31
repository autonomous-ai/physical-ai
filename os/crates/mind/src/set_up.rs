//! Who set the lamp up, asked of the person themselves (contract 0.366).
//!
//! - **The fact:** memory says on somebody's page that it may have been them, while nobody is known to have
//!   set the lamp up and they haven't said that it wasn't them. The name typed at the setup is told to
//!   nobody: the old voice put it to strangers as theirs.
//! - **The question is the talk's own:** it is told that it doesn't know, and that it would love to. When it
//!   asks, and how, it decides.
//! - **Whether it was a yes:** [`crate::asked_first`], and theirs alone. A yes and a no are both kept, each
//!   under memory's id of who said it, so nobody is asked twice.
use crate::asked_first::{self, For, Whose};
use crate::model::Call;
use crate::{Answer, Mind, Yes, acts, blocking, rules};
use pai_msgs::memory_told::SaidOfSetUp;
use serde_json::{Value, json};

pub const NAME: &str = "ask_who_set_you_up";

/// What they are asked, as it goes on from "You asked somebody" ([`asked_first::Asked::whether`]).
const WHETHER: &str = "whether it was them who set you up when you were new";

/// What the talk is told while nobody is known to have set the lamp up.
pub(crate) const TOLD: &str = "\n\nWhat you don't know yet and would love to: who set you up when you were new. \
                               It may have been who is with you now. ask_who_set_you_up is how you ask them.";

pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": "Ask the person you talk with whether it was them who set you up when you were new, \
            or have it kept when they tell you so by themselves. Call it before you ask: you are told to, \
            and what they say to that is then kept for you.",
        "parameters": {"type": "object", "properties": {}},
    }})
}

/// What the talk is told in place of what only the owner may ask for, while it isn't known who that is and
/// it may be whoever asks.
pub fn nobody_yet() -> Value {
    json!({"ok": false, "why": "owner_not_known_yet",
        "next": format!("Nothing is done. Only whoever set you up may ask for this, and nobody has told you yet \
                         who that was: it may have been them. Say so shortly, and call {NAME}.")})
}

/// The same beside "forget everything": what else would go then.
pub fn more_would_go(owners: &str) -> String {
    format!(
        "Nobody has told you yet who set you up. If it was them, these could go too: {owners}. {NAME} asks \
             them that; then they ask you again to forget everything."
    )
}

/// What the talk is told of what they said, once memory has it or hasn't (`why`).
fn told(yes: bool, why: Option<&str>) -> Value {
    match (why, yes) {
        (None, true) => json!({"ok": true, "now": "You know it now: it was them who set you up."}),
        (None, false) => json!({"ok": true, "now": "You know now that it wasn't them."}),
        (Some(why), _) => json!({"ok": false, "why": why}),
    }
}

impl Mind {
    /// Whether who said `answer`'s line set the lamp up: kept as they said, or what they are to be asked.
    pub(crate) async fn who_set_up(
        &self,
        call: &Call,
        ask: String,
        turn: u64,
        answer: &mut Answer,
    ) -> Value {
        let Some(person) = self.who_said(answer, call).await else {
            return acts::not_taken("cant_tell_who_this_is");
        };
        let asked = (NAME, WHETHER, Whose::Person(person.clone()));
        let yes = match self.their_yes(call, asked, turn, answer) {
            Yes::Said => true,
            Yes::SaidNo => false,
            Yes::Already(told) => return told,
            Yes::Cut => return acts::not_taken(rules::why::CUT),
            not_yet @ (Yes::AskFirst | Yes::TooSoon | Yes::HeldBack) => {
                // Their no is kept as well.
                if let Some(asked) = &mut answer.asks_first
                    && let For::Call { call, on_no } = &mut asked.of
                {
                    *on_no = Some(call.clone());
                }
                return not_yet.asks(asked_first::ask_first(WHETHER));
            }
        };
        let actors = self.actors.clone();
        let said = json!(SaidOfSetUp::of(&person, yes));
        let kept = blocking(move || actors.ask(acts::MEMORY_REMEMBER, &ask, &said)).await;
        told(yes, kept.err().as_deref())
    }
}
