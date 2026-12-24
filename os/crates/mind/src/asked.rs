//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`, #12831): told at every
//! line and every remark as a fact, and changed by two functions of the model's. The model alone
//! goes by it; nothing here reads a sense out of an entry.
use crate::acts::{Actors, MEMORY_FORGET, MEMORY_REMEMBER};
use crate::model::Call;
use pai_msgs::memory_asked::{Asked, Keep, TakeBack};
use serde_json::{Value, json};

/// Keeps one more.
pub const FROM_NOW_ON: &str = "from_now_on";
/// Takes one off the list.
pub const NOT_ANY_MORE: &str = "not_any_more";

/// Whether `name` is one of the two.
pub fn is(name: &str) -> bool {
    matches!(name, FROM_NOW_ON | NOT_ANY_MORE)
}

/// One person's list, or the room's when nobody is named.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pub person: Option<String>,
    pub asked: Vec<Asked>,
}

/// The lists an answer was told, in the order told: an entry's number is its place in them, from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told(pub Vec<List>);

impl Told {
    fn entries(&self) -> impl Iterator<Item = (&List, &Asked)> {
        self.0
            .iter()
            .flat_map(|list| list.asked.iter().map(move |one| (list, one)))
    }

    /// The lists as the model is told them: nothing when nobody asked anything. With `numbered`,
    /// each has the number [`NOT_ANY_MORE`] takes.
    pub fn note(&self, numbered: bool) -> String {
        let mut text = String::new();
        for (at, (_, one)) in self.entries().enumerate() {
            text.push_str("\n- ");
            if numbered {
                text.push_str(&format!("({}) ", at + 1));
            }
            text.push_str(&one.text);
        }
        if text.is_empty() {
            return text;
        }
        let number = if numbered {
            " A number is for not_any_more alone: never say it."
        } else {
            ""
        };
        format!("{}{number}{text}", pai_msgs::memory_asked::TOLD)
    }
}

/// The two functions, for a line a person said.
pub fn tools() -> [Value; 2] {
    let function = |name: &str, description: &str, parameters: Value| {
        json!({"type": "function", "function": {
            "name": name, "description": description, "parameters": parameters}})
    };
    [
        function(
            FROM_NOW_ON,
            "Keep what the person asks of you for good: how you are to speak or behave with them, \
             what you are to leave out, or who you are to be. Without this you do it wrong again \
             tomorrow. Not for this one answer, not for a time or a day (that is a reminder), and \
             not for something about them, which is remember. When it changes one they asked \
             before, take that one back as well.",
            json!({"type": "object", "properties": {"text": {"type": "string",
                   "description": "one short sentence to yourself, with every condition they gave"}},
                   "required": ["text"]}),
        ),
        function(
            NOT_ANY_MORE,
            "Take back one thing the person asked of you before, when they no longer want it, or \
             want you to be yourself again. Only one that is under \"What they asked of you\".",
            json!({"type": "object", "properties": {"number": {"type": "integer",
                   "description": "its number there"}}, "required": ["number"]}),
        ),
    ]
}

/// One call of either, asked of memory: what the model is told of it. `person` said the line, when
/// that is known; what is kept is then theirs, else the room's.
pub fn act(
    actors: &dyn Actors,
    call: &Call,
    ask: &str,
    person: Option<&str>,
    told: &Told,
) -> Value {
    let refused = |why: &str| json!({"ok": false, "why": why});
    let answer = if call.name == FROM_NOW_ON {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        match Keep::of(person, now, call.args["text"].as_str().unwrap_or_default()) {
            Ok(keep) => actors.ask(MEMORY_REMEMBER, ask, &json!(keep)),
            Err(why) => return refused(why),
        }
    } else {
        let one = call.args["number"]
            .as_u64()
            .and_then(|number| usize::try_from(number).ok()?.checked_sub(1))
            .and_then(|at| told.entries().nth(at));
        let Some((list, one)) = one else {
            return refused("no_such_number");
        };
        let back = TakeBack::of(list.person.as_deref(), one.id);
        actors.ask(MEMORY_FORGET, ask, &json!(back))
    };
    match answer {
        Ok(body) if body["ok"] == true && body["removed"] != 0 => json!({"ok": true}),
        Ok(body) if body["ok"] == true => refused("not_there_any_more"),
        Ok(_) => refused("failed"),
        Err(why) => refused(&why),
    }
}
