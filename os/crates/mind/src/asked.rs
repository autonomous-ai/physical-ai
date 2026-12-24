//! What a person asked of the lamp from then on (`pai_msgs::memory_asked`, #12831): told at every
//! line and every remark as a fact, and changed by two functions of the model's. The model alone
//! goes by it; nothing here reads a sense out of an entry.
use crate::acts::{Actors, MEMORY_FORGET, MEMORY_REMEMBER};
use crate::model::Call;
use pai_bus::Bus;
use pai_msgs::memory_asked::{Asked, Keep, TakeBack, list_in};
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
    /// Their name, when memory has it.
    pub name: Option<String>,
    pub asked: Vec<Asked>,
}

impl List {
    /// Whose it is, as the model is told.
    fn whose(&self) -> String {
        match (&self.person, &self.name) {
            (Some(_), Some(name)) => format!("{name} asked:"),
            (Some(_), None) => "Somebody you know, but not by name, asked:".to_owned(),
            (None, _) => "Somebody asked, and you couldn't tell who:".to_owned(),
        }
    }
}

/// What `person` asked, or the room with nobody named, as memory keeps it on the bus: none while
/// memory doesn't say it.
pub fn kept(bus: &Bus, person: Option<&str>) -> List {
    let topic = match person {
        Some(person) => pai_msgs::person_topic(person),
        None => Some(pai_msgs::MemoryToday::TOPIC.to_owned()),
    };
    let said = topic.and_then(|topic| bus.latest(&topic).ok().flatten());
    let body = said
        .filter(|message| !message.expired)
        .and_then(|message| message.json().ok())
        .unwrap_or_default();
    List {
        person: person.map(str::to_owned),
        name: person.and(body["name"].as_str()).map(str::to_owned),
        asked: list_in(&body),
    }
}

/// Memory's ids of the people of `world` it knows.
pub fn people_in(world: Option<&Value>) -> Vec<String> {
    let people = world.and_then(|world| world["people"].as_array());
    (people.into_iter().flatten())
        .filter_map(|one| one["person"].as_str().map(str::to_owned))
        .collect()
}

/// The lists an answer was told, in the order told: an entry's number is its place in them, from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told(pub Vec<List>);

impl Told {
    /// What each of `people` and the room asked, each read by `asked`.
    pub fn of(people: Vec<String>, asked: impl Fn(Option<&str>) -> List) -> Self {
        let people = people.into_iter().map(Some).chain([None]);
        Self(people.map(|person| asked(person.as_deref())).collect())
    }

    fn entries(&self) -> impl Iterator<Item = (&List, &Asked)> {
        self.0
            .iter()
            .flat_map(|list| list.asked.iter().map(move |one| (list, one)))
    }

    /// The lists as the model is told them, each under whose it is: nothing when nobody asked
    /// anything. With `numbered`, each entry has the number [`NOT_ANY_MORE`] takes.
    pub fn note(&self, numbered: bool) -> String {
        let mut text = String::new();
        let mut whose = None;
        for (at, (list, one)) in self.entries().enumerate() {
            if whose != Some(&list.person) {
                whose = Some(&list.person);
                text.push('\n');
                text.push_str(&list.whose());
            }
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
            "Keep what the person asks of you for good: who you are to be, how you are to speak or \
             behave with them, or what you are to leave out. Playing along in one answer keeps \
             nothing: without this you have forgotten it by the next. Not for this one answer, \
             not for a time or a day (that is a reminder), and not for something about them, which \
             is remember. When it changes one they asked before, take that one back as well.",
            json!({"type": "object", "properties": {"text": {"type": "string",
                   "description": "one short sentence to yourself, with every condition they gave"}},
                   "required": ["text"]}),
        ),
        function(
            NOT_ANY_MORE,
            "Take back one thing the person asked of you before, when they no longer want that one. \
             When they want you to be yourself again, only who they asked you to be ends: whatever \
             else they asked stays until they take it back too. Only one that is under \"What they \
             asked of you\".",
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
