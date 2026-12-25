//! The one list of the robot's tools (contract 0.188): what each is called, the line a model is told, its inputs, which
//! program answers and who may call it. `pai-mind` and `pai-thought` read it here; `sdk/reference/gen.py` writes it into
//! the SDK's `catalog.json`, which a tool server for agents reads. So a tool's line is written once.
//!
//! The list is always whole: a tool whose part is away answers `failed`, `why: away`. A robot's skills and a running
//! app's own tools aren't here: they come after it, and change.

use crate::{BodyMoveRequest, Light};
use serde::Serialize;
use serde_json::{Map, Value, json};

/// Who calls a tool. The door says so, never the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCaller {
    /// `pai-mind`, answering a line somebody said.
    Talk,
    /// `pai-thought`, by itself.
    Thinking,
    /// An agent at its work, or a script it runs.
    Agent,
}

impl ToolCaller {
    pub const ALL: [Self; 3] = [Self::Talk, Self::Thinking, Self::Agent];
}

/// When the talk has its answer. An agent always has it at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolAnswers {
    /// As the act begins, so that the words don't wait for it.
    Begins,
    /// With what came of it.
    Result,
}

/// One tool.
#[derive(Clone, Copy, Debug)]
pub struct RobotTool {
    pub name: &'static str,
    /// What a model is told of it.
    pub line: &'static str,
    /// The programs that do it.
    pub parts: &'static [&'static str],
    pub answers: ToolAnswers,
    pub callers: &'static [ToolCaller],
    inputs: fn(ToolCaller) -> Value,
}

const ALL: &[ToolCaller] = &ToolCaller::ALL;
/// Only for a line a person said to the robot: words in a mail an agent reads must not become a setting or a memory
/// forgotten.
const ASKED: &[ToolCaller] = &[ToolCaller::Talk];
const MINDS: &[ToolCaller] = &[ToolCaller::Talk, ToolCaller::Thinking];

/// The sixteen.
pub const ROBOT_TOOLS: [RobotTool; 16] = [
    RobotTool {
        name: "move",
        line: "Make one or more moves with your head and body, by name, in the order you give. When someone asks for a \
               move, make the one they name or the nearest to it: \"do a happy wiggle\" is happy_wiggle, \"look at me\" is \
               look_at_face. By yourself, make one when it fits: a nod for yes, a headshake for no. stand, lower and sit \
               are how tall you stand, and you stay so: \"stand up\" and \"back to your normal height\" are stand, \"get \
               lower\" is lower, \"sit down\" is sit.",
        parts: &["pai-body"],
        answers: ToolAnswers::Begins,
        callers: ALL,
        inputs: |_| {
            object(
                json!({"moves": {"type": "array", "minItems": 1, "items": object(
                    json!({
                        "name": {"type": "string", "enum": tool_moves()},
                        "level": {"type": "integer", "minimum": 1, "maximum": 5,
                                  "description": "How big and quick. Leave it out for the usual."},
                    }),
                    &["name"],
                )}}),
                &["moves"],
            )
        },
    },
    RobotTool {
        name: "look",
        line: "Turn your head one way and see what is there. It answers with the picture taken there. person is whoever \
               you are with. To look for something, look one way, go by what you see, then look another.",
        parts: &["pai-body", "pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |_| {
            object(
                json!({"at": {"type": "string", "enum": ["left", "right", "desk", "person", "wall"]}}),
                &["at"],
            )
        },
    },
    RobotTool {
        name: "light",
        line: "Change your own light. A colour by its name: warm is a warm white, and white and warm are colours, not \
               brightness. brighter and dimmer are one step, warmer and cooler too, and 1 to 5 is how bright. With \
               seconds it goes back by itself; without, it stays, which is only for when somebody asks for it.",
        parts: &["pai-light"],
        answers: ToolAnswers::Begins,
        callers: ALL,
        inputs: |caller| {
            let to: Vec<String> = ["on", "off", "brighter", "dimmer", "warmer", "cooler"]
                .iter()
                .chain(&Light::COLOURS)
                .map(|word| (*word).to_owned())
                .chain((1..=Light::BRIGHTEST).map(|level| level.to_string()))
                .collect();
            // Without seconds it is the person's own light, so whoever has no line of theirs says how long.
            let required: &[&str] = match caller {
                ToolCaller::Talk => &["to"],
                ToolCaller::Thinking | ToolCaller::Agent => &["to", "seconds"],
            };
            object(
                json!({
                    "to": {"type": "string", "enum": to},
                    "seconds": {"type": "number", "exclusiveMinimum": 0},
                    "pattern": {"type": "string", "enum": ["breathe", "candle", "pulse"]},
                }),
                required,
            )
        },
    },
    RobotTool {
        name: "stop",
        line: "Stop. In a talk: what you are saying and doing, all of it, when the person asks you to stop or to be \
               quiet, however they say it; or, with task, that one piece of work and nothing else. By yourself or at \
               your work: what you asked for yourself. Not for a timer, and not when somebody only speaks of stopping.",
        parts: &["pai-gate", "pai-act", "pai-tasks"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |caller| match caller {
            ToolCaller::Talk => object(
                json!({"task": {"type": "integer", "minimum": 0,
                                "description": "The work's number, for \"stop that task\"."}}),
                &[],
            ),
            ToolCaller::Thinking | ToolCaller::Agent => object(json!({}), &[]),
        },
    },
    RobotTool {
        name: "see",
        line: "See what is in front of you now, without moving. It answers with the picture.",
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: nothing,
    },
    RobotTool {
        name: "remember_face",
        line: "Learn the face of the person you are talking with, so that you know them again. Only when they ask.",
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: nothing,
    },
    RobotTool {
        name: "forget_face",
        line: "Forget the face of the person you are talking with. Only when they ask.",
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: nothing,
    },
    RobotTool {
        name: "recall",
        line: "Look up what you remember, by what it is about, by the day, or both. Each line comes with whose it is.",
        parts: &["pai-memory"],
        answers: ToolAnswers::Result,
        callers: MINDS,
        inputs: |_| {
            object(
                json!({
                    "about": {"type": "string", "description": "In a few words."},
                    "day": {"type": "string", "description": "today, yesterday, or YYYY-MM-DD."},
                }),
                &[],
            )
        },
    },
    RobotTool {
        name: "remember",
        line: "Keep something the person asked you to remember, in their words.",
        parts: &["pai-memory"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| object(json!({"text": {"type": "string"}}), &["text"]),
    },
    RobotTool {
        name: "correct",
        line: "Put right something you remember, when the person tells you that it is wrong or no longer so.",
        parts: &["pai-memory"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| {
            object(
                json!({
                    "text": {"type": "string", "description": "What you remember now."},
                    "instead": {"type": "string", "description": "What is right, in their words."},
                }),
                &["text", "instead"],
            )
        },
    },
    RobotTool {
        name: "forget",
        line: "Forget something for good, only when the person clearly asks you to: \"forget about the party\". Never for \
               \"never mind\", \"forget it\" or \"I forgot\". Everything you kept with all of the words goes. If you \
               can't tell what to forget, ask first.",
        parts: &["pai-memory"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| {
            object(
                json!({"words": {"type": "array", "items": {"type": "string"}, "minItems": 1,
                    "description": "The one to three words that name it, one word each, as it was said and with no \
                                    filler: \"the recheck party\" is recheck, party."}}),
                &["words"],
            )
        },
    },
    RobotTool {
        name: "web_search",
        line: "Look something up on the web that you cannot know yourself: the weather, today's news, a score, opening \
               hours, a price. One short query, with the place and the month and year when they matter. Never a place \
               you guessed.",
        parts: &["pai-search"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |_| {
            object(
                json!({"query": {"type": "string", "description": "What to search for, in a few words."}}),
                &["query"],
            )
        },
    },
    RobotTool {
        name: "timer",
        line: "Timers and reminders, only when asked. set: with text, and either seconds from now (\"in ten minutes\" is \
               600) or a local time; add every for one that repeats. change, cancel and snooze: with its id, or its \
               text. list: all that is set. Never work out a clock time from \"in ten minutes\", and never choose a \
               length or a time they didn't give: ask. Say that it is set only once this says so.",
        parts: &["pai-schedule"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |_| {
            let time = |of: &str| json!({"type": "string", "description": format!("{of}Local time, HH:MM.")});
            object(
                json!({
                    "op": {"type": "string", "enum": ["set", "change", "cancel", "snooze", "list"]},
                    "id": {"type": "integer", "minimum": 1, "description": "As list gave it. Never guess one."},
                    "text": {"type": "string", "description": "What it is for, in a few of their words."},
                    "seconds": {"type": "integer", "minimum": 1, "description": "From now."},
                    "time": time(""),
                    "day": {"type": "string",
                            "description": "today, tomorrow or YYYY-MM-DD. Left out: the next time it is that time."},
                    "every": {"type": "string", "enum": ["daily", "weekly", "interval"]},
                    "weekday": {"type": "string", "enum": ["monday", "tuesday", "wednesday", "thursday", "friday",
                                                           "saturday", "sunday"], "description": "For weekly."},
                    "hours": {"type": "integer", "minimum": 1, "description": "For interval: hours or minutes."},
                    "minutes": {"type": "integer", "minimum": 1},
                    "from": time("For interval, when it begins each day. "),
                    "to": time("For interval, when it ends each day. "),
                    "zone": {"type": "string", "description": "An IANA time zone, only if they named a place."},
                    "fold": {"type": "string", "enum": ["earlier", "later", "reject"],
                             "description": "Which, when the clocks go back and the time comes twice."},
                }),
                &["op"],
            )
        },
    },
    RobotTool {
        name: "start_task",
        line: "Hand something over to be done: one of your skills, by its name, or longer work (research, writing, code) \
               in the person's words, whole. Never do such work yourself. A skill begins at once. For longer work it \
               answers with an offer: read the work back in a few words and ask, and once they have said yes, call this \
               with that offer alone.",
        parts: &["pai-tasks"],
        answers: ToolAnswers::Begins,
        callers: MINDS,
        inputs: |caller| {
            let mut inputs = json!({
                "skill": {"type": "string", "description": "A skill's name, from the list."},
                "task": {"type": "string", "description": "Longer work, as they asked for it."},
                "words": {"type": "string", "description": "What they said, and what the work needs to know."},
            });
            // A yes is a person's, in a line of theirs.
            if caller == ToolCaller::Talk {
                inputs["offer"] =
                    json!({"type": "string", "description": "The offer they said yes to."});
            }
            object(inputs, &[])
        },
    },
    RobotTool {
        name: "status",
        line: "Read what is set up: accounts (which are linked), computer (whether theirs is connected), reports, or \
               settings (your voice, language, volume, and what you watch for).",
        parts: &["pai-services", "pai-tasks", "pai-control", "pai-voice"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |_| {
            object(
                json!({"of": {"type": "string", "enum": ["accounts", "computer", "reports", "settings"]}}),
                &["of"],
            )
        },
    },
    RobotTool {
        name: "set_setting",
        line: "Change one of your settings, only when the person asks. volume: 0 to 100, louder, quieter, mute or \
               unmute. language and voice: by name. reports: off. watching_desk: on or off. work_goes_to: robot, or a \
               computer as status names it. Of the person who said it: tell_others_i_was_here, yes or no; ask_my_name, \
               no.",
        parts: &[
            "pai-actions",
            "pai-voice",
            "pai-control",
            "pai-tasks",
            "pai-eyes",
        ],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| {
            object(
                json!({
                    "name": {"type": "string", "enum": ["volume", "language", "voice", "reports", "watching_desk",
                                                        "work_goes_to", "tell_others_i_was_here", "ask_my_name"]},
                    "value": {"type": ["string", "integer"]},
                }),
                &["name", "value"],
            )
        },
    },
];

impl RobotTool {
    /// The tool by its name.
    pub fn named(name: &str) -> Option<&'static Self> {
        ROBOT_TOOLS.iter().find(|tool| tool.name == name)
    }

    /// Its inputs as `caller` may give them, a JSON Schema; none when it isn't for them.
    pub fn inputs(&self, caller: ToolCaller) -> Option<Value> {
        self.callers
            .contains(&caller)
            .then(|| (self.inputs)(caller))
    }

    /// As a model's API takes it (`{type, function: {name, description, parameters}}`), for `caller`.
    pub fn declared(&self, caller: ToolCaller) -> Option<Value> {
        let parameters = self.inputs(caller)?;
        Some(json!({"type": "function", "function": {
            "name": self.name, "description": self.line, "parameters": parameters,
        }}))
    }

    /// Whether `caller` may make this call, and else why not, in words a model can go by. Its door asks this: leaving a
    /// tool out of an agent's list doesn't keep the agent from calling it.
    pub fn check(name: &str, args: &Value, caller: ToolCaller) -> Result<&'static Self, String> {
        let tool = Self::named(name).ok_or_else(|| format!("there is no tool {name}"))?;
        let inputs = tool
            .inputs(caller)
            .ok_or_else(|| format!("{name} is only for what a person asks of the robot"))?;
        fits(args, &inputs, "")?;
        Ok(tool)
    }

    /// The whole list as the SDK's `catalog.json` has it: each tool with its inputs for each caller.
    pub fn catalogue() -> Value {
        let tool = |tool: &Self| {
            let inputs: Map<String, Value> = (tool.callers.iter())
                .filter_map(|caller| {
                    Some((json!(caller).as_str()?.to_owned(), tool.inputs(*caller)?))
                })
                .collect();
            json!({"name": tool.name, "line": tool.line, "parts": tool.parts, "answers": tool.answers, "inputs": inputs})
        };
        ROBOT_TOOLS.iter().map(tool).collect()
    }
}

/// The moves a model may name: all the contract's but a feeling's own (it names the feeling, and the move follows), the
/// whole-arm looks (`look` makes those), and two. `perk_up`: where a standing lamp's head rests its bounds leave it no room
/// (it was made in 3 of 11 asks, 24 Dec). `shift`: another way of sitting at rest, which a lamp that talks takes only once it
/// is done. `lower` and `sit` are the two lower stands; the body's own word for the lowest is `fold`.
pub fn tool_moves() -> Vec<&'static str> {
    let not = [
        BodyMoveRequest::STAND,
        BodyMoveRequest::FOLD,
        BodyMoveRequest::SHIFT,
        "perk_up",
    ];
    let own = BodyMoveRequest::NAMED.into_iter().filter(|name| {
        !not.contains(name) && !BodyMoveRequest::FELT.contains(name) && !name.starts_with("aim_")
    });
    [BodyMoveRequest::STAND, "lower", "sit"]
        .into_iter()
        .chain(own)
        .collect()
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

fn nothing(_: ToolCaller) -> Value {
    object(json!({}), &[])
}

/// Whether `given` fits `schema`, as much of JSON Schema as the inputs above use; `at` names the place in an answer.
fn fits(given: &Value, schema: &Value, at: &str) -> Result<(), String> {
    let place = if at.is_empty() { "the call" } else { at };
    let is = |kind: &str| match kind {
        "object" => given.is_object(),
        "array" => given.is_array(),
        "string" => given.is_string(),
        "integer" => given.is_i64() || given.is_u64(),
        "number" => given.is_number(),
        _ => false,
    };
    let kinds: Vec<&str> = match &schema["type"] {
        Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
        kind => kind.as_str().into_iter().collect(),
    };
    if !kinds.iter().any(|kind| is(kind)) {
        return Err(format!("{place} has to be of type {}", kinds.join(" or ")));
    }
    if let Some(one_of) = schema["enum"]
        .as_array()
        .filter(|one_of| !one_of.contains(given))
    {
        let names: Vec<&str> = one_of.iter().filter_map(Value::as_str).collect();
        return Err(format!("{place} is one of {}", names.join(", ")));
    }
    if let Some(number) = given.as_f64() {
        let low = schema["minimum"]
            .as_f64()
            .is_some_and(|least| number < least)
            || schema["exclusiveMinimum"]
                .as_f64()
                .is_some_and(|least| number <= least);
        if low || schema["maximum"].as_f64().is_some_and(|most| number > most) {
            return Err(format!("{place} is out of its range"));
        }
    }
    if let Some(items) = given.as_array() {
        if (items.len() as u64) < schema["minItems"].as_u64().unwrap_or(0) {
            return Err(format!("{place} is empty"));
        }
        for item in items {
            fits(item, &schema["items"], &format!("each of {place}"))?;
        }
    }
    if let Some(fields) = given.as_object() {
        for name in schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !fields.contains_key(name) {
                return Err(format!("{name} is missing"));
            }
        }
        for (name, value) in fields {
            match schema["properties"].get(name) {
                Some(inner) => fits(value, inner, name)?,
                None => return Err(format!("there is no {name}")),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn may(name: &str, args: Value, caller: ToolCaller) -> Result<(), String> {
        RobotTool::check(name, &args, caller).map(|_| ())
    }

    #[test]
    fn who_may_call_what_is_as_the_contract_says() {
        let of = |caller| -> Vec<&str> {
            (ROBOT_TOOLS.iter())
                .filter(|tool| tool.inputs(caller).is_some())
                .map(|tool| tool.name)
                .collect()
        };
        assert_eq!(of(ToolCaller::Talk).len(), 16);
        let agent = [
            "move",
            "look",
            "light",
            "stop",
            "see",
            "web_search",
            "timer",
            "status",
        ];
        assert_eq!(of(ToolCaller::Agent), agent);
        let mut thinking = of(ToolCaller::Thinking);
        thinking.retain(|name| !agent.contains(name));
        assert_eq!(thinking, ["recall", "start_task"]);
        assert!(may("forget", json!({"words": ["party"]}), ToolCaller::Agent).is_err());
    }

    /// The light without an end is the person's own.
    #[test]
    fn only_a_persons_line_sets_a_light_that_stays() {
        assert_eq!(
            may("light", json!({"to": "warm"}), ToolCaller::Talk),
            Ok(())
        );
        for caller in [ToolCaller::Thinking, ToolCaller::Agent] {
            assert_eq!(
                may("light", json!({"to": "warm"}), caller),
                Err("seconds is missing".into())
            );
            assert_eq!(
                may("light", json!({"to": "warm", "seconds": 5}), caller),
                Ok(())
            );
        }
    }

    /// Work begins on a person's yes, and only a talk hears one; a plain stop of everything is a person's too.
    #[test]
    fn a_yes_and_a_task_to_stop_are_the_talks_alone() {
        assert_eq!(
            may("start_task", json!({"offer": "o-1"}), ToolCaller::Talk),
            Ok(())
        );
        assert_eq!(
            may("start_task", json!({"offer": "o-1"}), ToolCaller::Thinking),
            Err("there is no offer".into())
        );
        assert_eq!(may("stop", json!({"task": 4}), ToolCaller::Talk), Ok(()));
        assert_eq!(
            may("stop", json!({"task": 4}), ToolCaller::Agent),
            Err("there is no task".into())
        );
    }

    #[test]
    fn a_wrong_call_says_what_is_wrong() {
        let talk = |name, args| may(name, args, ToolCaller::Talk).unwrap_err();
        assert_eq!(talk("dance", json!({})), "there is no tool dance");
        assert_eq!(
            talk("look", json!({"at": "up"})),
            "at is one of left, right, desk, person, wall"
        );
        assert_eq!(talk("move", json!({"moves": []})), "moves is empty");
        assert_eq!(
            talk("move", json!({"moves": "nod"})),
            "moves has to be of type array"
        );
        assert!(
            talk("move", json!({"moves": [{"name": "aim_desk"}]}))
                .starts_with("name is one of stand, lower, sit, nod")
        );
        assert_eq!(
            talk("move", json!({"moves": [{"name": "nod", "level": 9}]})),
            "level is out of its range"
        );
        assert_eq!(
            talk("light", json!({"to": "red", "seconds": 0})),
            "seconds is out of its range"
        );
        assert_eq!(
            talk("set_setting", json!({"name": "volume", "value": true})),
            "value has to be of type string or integer"
        );
        assert_eq!(
            may(
                "set_setting",
                json!({"name": "volume", "value": 40}),
                ToolCaller::Talk
            ),
            Ok(())
        );
    }

    /// Each move a model may name is one the body has, or one of the two stands with a name of its own.
    #[test]
    fn the_moves_are_the_bodys() {
        let moves = tool_moves();
        assert!(
            moves.iter().all(
                |name| BodyMoveRequest::NAMED.contains(name) || ["lower", "sit"].contains(name)
            )
        );
        for not in ["shift", "fold", "perk_up", "aim_left", "cower"] {
            assert!(!moves.contains(&not), "{not}");
        }
    }

    /// Every input uses only what [`fits`] knows, so that nothing in a schema goes unchecked.
    #[test]
    fn the_check_knows_all_that_the_inputs_say() {
        fn known(schema: &Value, at: &str) {
            for key in schema.as_object().unwrap().keys() {
                let known = [
                    "type",
                    "properties",
                    "required",
                    "additionalProperties",
                    "description",
                    "enum",
                    "minimum",
                    "maximum",
                    "exclusiveMinimum",
                    "minItems",
                    "items",
                ];
                assert!(known.contains(&key.as_str()), "{at}: {key}");
            }
            for (name, inner) in schema["properties"].as_object().into_iter().flatten() {
                known(inner, name);
            }
            if let Some(items) = schema.get("items") {
                known(items, at);
            }
        }
        for tool in &ROBOT_TOOLS {
            for caller in tool.callers {
                known(&tool.inputs(*caller).unwrap(), tool.name);
            }
        }
    }
}
