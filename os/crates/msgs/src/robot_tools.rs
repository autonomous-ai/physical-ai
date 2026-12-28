//! The one list of the robot's tools (contract 0.188): what each is called, the line a model is told, its inputs, which
//! program answers and who may call it. `pai-mind` and `pai-thought` read it here; `sdk/reference/gen.py` writes it into
//! the SDK's `catalog.json`, which a tool server for agents reads. So a tool's line is written once.
//!
//! The list is always whole: a tool whose part is away answers `failed`, `why: away`. A robot's skills and a running
//! app's own tools aren't here: they come after it, and change.

use crate::{BodyMoveRequest, Light, status};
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
    /// The programs that do it.
    pub parts: &'static [&'static str],
    pub answers: ToolAnswers,
    pub callers: &'static [ToolCaller],
    /// What a model is told of it. It names no input its caller hasn't got.
    line: fn(ToolCaller) -> &'static str,
    inputs: fn(ToolCaller) -> Value,
}

const ALL: &[ToolCaller] = &ToolCaller::ALL;
/// Only for a line a person said to the robot: words in a mail an agent reads must not become a setting or a memory
/// forgotten.
const ASKED: &[ToolCaller] = &[ToolCaller::Talk];
/// For work alone: the skill says how, and what comes back is told by the talk as what the work found.
const AGENT: &[ToolCaller] = &[ToolCaller::Agent];
const MINDS: &[ToolCaller] = &[ToolCaller::Talk, ToolCaller::Thinking];

/// All of them.
pub const ROBOT_TOOLS: [RobotTool; 21] = [
    RobotTool {
        name: "move",
        line: |caller| match caller {
            ToolCaller::Talk | ToolCaller::Thinking => {
                "Make one or more of your own moves, in order. stand, lower and sit set your height."
            }
            ToolCaller::Agent => {
                "Make one or more of your own moves, in order, each with its light. stand, lower and sit set your \
                height; stand is the height a person asked you to have, when one did. The others are the moves \
                status tells with of: moves."
            }
        },
        parts: &["pai-body"],
        answers: ToolAnswers::Begins,
        callers: ALL,
        inputs: |_| {
            object(
                json!({"moves": {"type": "array", "minItems": 1, "items": object(
                    json!({"name": {"type": "string"}}),
                    &["name"],
                )}}),
                &["moves"],
            )
        },
    },
    RobotTool {
        name: "look",
        line: |caller| match caller {
            ToolCaller::Talk => {
                "Turn your head to one of these places, when someone asks you to look there. \
                \"Look at me\" is person. It only turns your head and brings no picture: to know \
                what is there, see."
            }
            ToolCaller::Thinking | ToolCaller::Agent => "Turn your head there and see.",
        },
        parts: &["pai-body", "pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |_| {
            object(
                json!({"at": {"type": "string", "enum": ["left", "right", "up", "down", "desk", "person", "wall"]}}),
                &["at"],
            )
        },
    },
    RobotTool {
        name: "light",
        line: |caller| match caller {
            ToolCaller::Talk => {
                "Change your own light, when somebody asks for it. Without seconds it holds until \
                you put your light out yourself, as you do when nobody is there; what they want of it for then, \
                however they say it, is from_now_on. seconds only when they say for how long, and then it goes back to what it was: \"your \
                light on for ten minutes\" is on with seconds 600, and no timer. For \"a moment\", 5. pattern, \
                with seconds, is how it moves, beside to: \"be a candle\" is to warm, pattern candle. A colour by \
                its name: warm is a warm white, and white and warm are colours, not brightness (\"make it warm\" \
                is warm, \"make it white\" is white). brighter and dimmer are one step, for more light, or for a \
                light too bright, harsh or not soft enough; 1 to 5 goes straight to that level: \"as bright as you \
                can\" is 5, \"as low as you can\" is 1. warmer (cosier, more golden) and cooler (whiter, more like \
                daylight) are one step in tone, also for \"a little warm\" or \"a bit cooler\". on and off keep \
                its colour. \"Turn yourself up\" or \"down\" is your voice, not your light."
            }
            ToolCaller::Thinking | ToolCaller::Agent => {
                "Your own light, for so many seconds, or until somebody is there; then it is as it \
                was. pattern is how it moves."
            }
        },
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
            // Without seconds it is the person's own light, so whoever has no line of theirs says how long. The thinking may
            // say until when instead ([`RobotTool::check`]).
            let required: &[&str] = match caller {
                ToolCaller::Talk | ToolCaller::Thinking => &["to"],
                ToolCaller::Agent => &["to", "seconds"],
            };
            let mut inputs = json!({
                "to": {"type": "string", "enum": to},
                "seconds": {"type": "integer", "minimum": 1, "maximum": 86_400},
                "pattern": {"type": "string", "enum": ["breathe", "candle", "pulse"]},
            });
            // The mind alone knows who is there: a person's ask is a person's, and an agent sees no room. Its twin,
            // `nobody`, for as long as they are there, is a skill's to ask: taken for this one, it would leave
            // whoever comes home in the dark (Reviewer 6, 26 Dec).
            if caller == ToolCaller::Thinking {
                inputs["until"] = json!({
                    "type": "string",
                    "enum": ["someone"],
                    "description": "For while nobody is there: as it was again the moment somebody comes.",
                });
            }
            object(inputs, required)
        },
    },
    RobotTool {
        name: "stop",
        line: |caller| match caller {
            ToolCaller::Talk => "End what you say and do, or a piece of work.",
            ToolCaller::Thinking | ToolCaller::Agent => "End what you asked for yourself.",
        },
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
        name: "go_to_sleep",
        line: |_| {
            "Go to sleep yourself, because somebody tells you to, in whatever words. Only this puts you to sleep: call \
             it before you say a word about it. With words alone you stay awake, and go on hearing and seeing. How \
             they wake you comes back with it: tell them so in your good night."
        },
        parts: &["pai-gate"],
        answers: ToolAnswers::Begins,
        callers: ASKED,
        inputs: nothing,
    },
    RobotTool {
        name: "see",
        line: |caller| match caller {
            ToolCaller::Agent => {
                "What is in front of you now, with no move, and where your head points. A move \
                such as look_left brings your head back: to see another place, use look."
            }
            // As core-loop-m2 counted it on #12964, 25 Dec: seldom called in fewer words.
            ToolCaller::Talk => {
                "Take a picture of what is in front of you now and look at it yourself, with no \
                move: the room you are in and what stands in it, somebody and what they are doing, \
                what they hold up or show you, a label or a page to read, what lies on the desk. \
                The few words that go with this call are its `say`, which they hear while you \
                look, so you write none beside it."
            }
            ToolCaller::Thinking => "What is in front of you now, with no move.",
        },
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |caller| match caller {
            ToolCaller::Talk => object(
                json!({"say": {"type": "string",
                    "description": "What they hear meanwhile: two to four words of yours. More than that is still \
                        being said when you have the picture, and holds your answer up. You have seen nothing yet, \
                        so no answer and no guess."}}),
                &["say"],
            ),
            ToolCaller::Thinking | ToolCaller::Agent => nothing(caller),
        },
    },
    RobotTool {
        name: "remember_face",
        line: |_| "Know this person again. When they ask, or said yes when you asked if you may. What you keep of their face stays on the lamp. It takes a few seconds, and they should face you.",
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| {
            let mut inputs = object(
                json!({
                    "name": {"type": "string", "description": "Their own name, as they said it. Leave it out if they \
                             haven't said it."},
                    "said": {"type": "string", "description": "The words they said their name in, just as they said \
                             them. If they haven't said it, leave out both, and you'll be told to ask."},
                    "spelled": {"type": "boolean", "description": "Only after you were told to ask them to spell it, \
                                and they did."},
                    "new_name": {"type": "boolean", "description": "Only after you were told to ask whether they want \
                                 to be called by the new name, and they said yes."},
                }),
                &[],
            );
            // A model fills in a name it remembers less often when it has to give these words too. A name without them
            // is no broken call: `pai-act` answers it with what to ask.
            inputs["dependentRequired"] = json!({"name": ["said"]});
            inputs
        },
    },
    RobotTool {
        name: "forget_face",
        line: |_| "Forget this person's face. Only when they ask.",
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: nothing,
    },
    RobotTool {
        name: "keep_photo_face",
        line: |_| "Their yes or no, after you asked whether you should remember a face that someone added from a photo.",
        parts: &["pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| {
            object(
                json!({"keep": {"type": "boolean", "description": "true if they said yes, false if they said no."}}),
                &["keep"],
            )
        },
    },
    RobotTool {
        name: "recall",
        line: |_| "Look up what you remember, by subject or day.",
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
        line: |_| {
            "Keep something a person wants kept: they ask you to remember it or to note it, or tell you \
               something and that it mustn't be forgotten. It is kept once this says so."
        },
        parts: &["pai-memory"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| object(json!({"text": {"type": "string"}}), &["text"]),
    },
    RobotTool {
        name: "correct",
        line: |_| "Put right something you remember.",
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
        line: |_| {
            "Forget something for good. Only when clearly asked: \"never mind\", \"forget it\" and \"I \
               forgot\" ask for nothing of the kind. If you can't tell what to forget, ask first."
        },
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
        line: |_| "What you can't know yourself: weather, news, a price.",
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
        line: |_| {
            "Timers and reminders. `seconds` is how long from now, ten minutes is 600; `time` is a time of \
               day; `every`, `every_hours` and `every_minutes` are for one that comes again and again."
        },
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
                    "more_seconds": {"type": "integer", "description": "With change, for a timer: so much longer than now, less than 0 for shorter."},
                    "time": time(""),
                    "day": {"type": "string",
                            "description": "today, tomorrow or YYYY-MM-DD. Left out: the next time it is that time, or with change the date it has."},
                    "every": {"type": "string", "enum": ["daily", "weekly", "interval"]},
                    "weekday": {"type": "string", "enum": ["monday", "tuesday", "wednesday", "thursday", "friday",
                                                           "saturday", "sunday"], "description": "For weekly."},
                    "every_hours": {"type": "integer", "minimum": 1, "description": "For interval: every so many hours."},
                    "every_minutes": {"type": "integer", "minimum": 1, "description": "For interval: every so many minutes."},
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
        line: |_| "Hand over a skill, or longer work: research, writing, code.",
        parts: &["pai-tasks"],
        answers: ToolAnswers::Begins,
        callers: MINDS,
        inputs: |caller| {
            let mut inputs = json!({
                "skill": {"type": "string", "description": "A skill's name, from the list."},
                "task": {"type": "string", "description": "Longer work, when no skill is meant for it. It is offered to the person first."},
                "words": {"type": "string", "description": "What they said, and what the work needs to know."},
                "on": {"type": "string", "description": "Only when they said where this longer work is to be \
                       done: \"robot\" for yourself, or a computer as your status names it."},
            });
            // A yes, and more about work under way, are a person's, in a line of theirs.
            if caller == ToolCaller::Talk {
                inputs["task"]["description"] = json!(
                    "Longer work, when no skill is meant for it. It is answered with an offer: read it back and ask."
                );
                inputs["offer"] =
                    json!({"type": "string", "description": "The offer they said yes to, alone."});
                inputs["about"] = json!({"type": "integer", "minimum": 0,
                    "description": "The number of work under way that their words are about: \"make it shorter\"."});
            }
            object(inputs, &[])
        },
    },
    RobotTool {
        name: "status",
        line: |caller| match caller {
            ToolCaller::Talk | ToolCaller::Thinking => {
                "Look up what is set up and allowed on you: whether your camera is on and whose face you may \
                read, your volume, voice and language, whether reports go out about you and who turned them off, \
                their linked accounts, and which computers are on, signed in, and have agents that can work."
            }
            ToolCaller::Agent => {
                "Look up the moves you can make, and what is set up and allowed on you: whether your camera is on \
                and whose face you may read, your volume, voice and language, whether reports go out about you and \
                who turned them off, their linked accounts, and which computers are on, signed in, and have agents \
                that can work."
            }
        },
        parts: &["pai-services", "pai-tasks", "pai-control", "pai-voice"],
        answers: ToolAnswers::Result,
        callers: ALL,
        inputs: |caller| {
            let mut of = json!({"type": "string", "enum": status::OF,
                "description": "accounts: their linked accounts; computer: their computers and the agents on them; \
                                usage_reports: the reports about how you run, that go to your makers; settings: camera, faces, \
                                volume, voice, language"});
            // The minds have the acts before them already.
            if caller == ToolCaller::Agent {
                of["enum"] = [&status::OF[..], &[status::MOVES]].concat().into();
                let others = of["description"].as_str().unwrap_or_default();
                of["description"] = format!("{others}; moves: the names move takes").into();
            }
            object(json!({"of": of}), &["of"])
        },
    },
    RobotTool {
        name: "account",
        line: |_| {
            "Read in an account the person linked to the robot, such as their calendar. The skill you work by says \
             which service, what to read there, and with what."
        },
        parts: &["pai-services"],
        answers: ToolAnswers::Result,
        callers: AGENT,
        inputs: |_| {
            object(
                json!({
                    "service": {"type": "string"},
                    "what": {"type": "string"},
                    "with": {"type": "object", "description": "What that read takes, by its names."},
                }),
                &["service", "what"],
            )
        },
    },
    RobotTool {
        name: "account_change",
        line: |_| {
            "Send, make or change something in an account the person linked to the robot, such as a mail or an event \
             in their calendar. The skill you work by says which service, what to do there, and with what. The person \
             is asked first: they are told all of it and it is done only on their yes, so don't ask them yourself. It \
             waits until they have answered, and gives you their words, whether those were a yes, and what was done. \
             When they want it otherwise, call it again with what they want."
        },
        parts: &["pai-services", "pai-tasks"],
        answers: ToolAnswers::Result,
        callers: AGENT,
        inputs: |_| {
            object(
                json!({
                    "service": {"type": "string"},
                    "what": {"type": "string"},
                    "with": {"type": "object", "description": "What that takes, by its names."},
                }),
                &["service", "what", "with"],
            )
        },
    },
    RobotTool {
        name: "ask_person",
        line: |_| {
            "Ask the person who gave you this work something only they can tell you: a choice, or their yes. Ask \
             before you do what can't be undone, such as sending something, with all of it in the question, so that \
             they know what they say yes to. Write it as the robot says it aloud to them. It waits until they have \
             answered, however long that takes, and gives you their words and whether those were a yes."
        },
        parts: &["pai-tasks"],
        answers: ToolAnswers::Result,
        callers: AGENT,
        inputs: |_| object(json!({"question": {"type": "string"}}), &["question"]),
    },
    RobotTool {
        name: "set_setting",
        line: |_| "Change one of your settings. Only when asked.",
        parts: &["pai-voice", "pai-control", "pai-tasks", "pai-eyes"],
        answers: ToolAnswers::Result,
        callers: ASKED,
        inputs: |_| {
            object(
                json!({
                    "name": {"type": "string", "enum": ["volume", "language", "voice", crate::SPEECH_SPEED, "usage_reports", "watching_desk",
                                                        "work_goes_to", "tell_others_i_was_here", "ask_my_name"]},
                    "value": {"type": ["string", "integer"],
                        "description": "volume: louder or quieter for a step, 0 to 100 when they say a number, mute or \
                                        unmute. language: what you hear and speak from then on, by its name. voice: \
                                        its name. speech_speed: slow, normal or fast. usage_reports: off; back on is done in the app. watching_desk: on \
                                        or off; off when they don't want to be looked at or watched, as your camera \
                                        stays on when you only turn your head away. work_goes_to, who does their \
                                        longer work: robot, that is you, or a computer's own name, as status tells \
                                        it. Of the person who said it: tell_others_i_was_here, yes or no; \
                                        ask_my_name, no."},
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

    /// What a model is told of it, for `caller`; none when it isn't for them.
    pub fn line(&self, caller: ToolCaller) -> Option<&'static str> {
        self.callers.contains(&caller).then(|| (self.line)(caller))
    }

    /// As a model's API takes it (`{type, function: {name, description, parameters}}`), for `caller`.
    pub fn declared(&self, caller: ToolCaller) -> Option<Value> {
        let parameters = self.inputs(caller)?;
        Some(json!({"type": "function", "function": {
            "name": self.name, "description": self.line(caller)?, "parameters": parameters,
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
        if name == "light"
            && caller == ToolCaller::Thinking
            && args.get("seconds").is_none()
            && args.get("until").is_none()
        {
            return Err("a light of the lamp's own says for how long, or until when".to_owned());
        }
        Ok(tool)
    }

    /// The whole list as the SDK's `catalog.json` has it: each tool with its line and its inputs for each caller.
    pub fn catalogue() -> Value {
        let tool = |tool: &Self| {
            let (mut lines, mut inputs) = (Map::new(), Map::new());
            for caller in tool.callers {
                let by = json!(caller).as_str().unwrap_or_default().to_owned();
                lines.insert(by.clone(), json!((tool.line)(*caller)));
                inputs.insert(by, (tool.inputs)(*caller));
            }
            json!({"name": tool.name, "lines": lines, "parts": tool.parts, "answers": tool.answers, "inputs": inputs})
        };
        ROBOT_TOOLS.iter().map(tool).collect()
    }
}

/// The lamp's height as the `move` tool names it, by the body's own word, and for `lower` how high, in percent of the
/// lamp's own (`args.share`, contract 0.194), the Pose skill's. `stand` names none: it is at the height a person
/// asked for, else at the lamp's own (0.222). None for any other name: that is an act of the library's
/// ([`crate::ActLibrary`], contract 0.345).
pub fn stand_move(name: &str) -> Option<(&'static str, Option<u8>)> {
    match name {
        "stand" => Some((BodyMoveRequest::STAND, None)),
        "lower" => Some((BodyMoveRequest::STAND, Some(60))),
        "sit" => Some((BodyMoveRequest::FOLD, None)),
        _ => None,
    }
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
        "boolean" => given.is_boolean(),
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
            .is_some_and(|least| number < least);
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
        // One with no properties named is another program's to check.
        let named = schema["properties"].as_object();
        for (name, value) in fields.iter().filter(|_| named.is_some()) {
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
        assert_eq!(of(ToolCaller::Talk).len(), 18);
        let agent = [
            "move",
            "look",
            "light",
            "stop",
            "see",
            "web_search",
            "timer",
            "status",
            "account",
            "account_change",
            "ask_person",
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
        let until = json!({"to": "off", "until": "someone"});
        assert_eq!(may("light", until.clone(), ToolCaller::Thinking), Ok(()));
        assert!(
            may("light", until, ToolCaller::Agent).is_err(),
            "an agent sees no room"
        );
        for caller in [ToolCaller::Thinking, ToolCaller::Agent] {
            assert!(may("light", json!({"to": "warm"}), caller).is_err());
            assert_eq!(
                may("light", json!({"to": "warm", "seconds": 5}), caller),
                Ok(())
            );
        }
    }

    /// Work begins on a person's yes, and only a talk hears one; a plain stop of everything is a person's too.
    #[test]
    fn a_yes_and_a_task_to_stop_are_the_talks_alone() {
        let more = json!({"about": 4, "words": "Make it shorter."});
        assert_eq!(may("start_task", more.clone(), ToolCaller::Talk), Ok(()));
        assert_eq!(
            may("start_task", more, ToolCaller::Thinking),
            Err("there is no about".into())
        );
        assert_eq!(
            may("start_task", json!({"offer": "o-1"}), ToolCaller::Talk),
            Ok(())
        );
        assert_eq!(
            may("start_task", json!({"offer": "o-1"}), ToolCaller::Thinking),
            Err("there is no offer".into())
        );
        // A skill needs no yes, so both minds have it (contract 0.217); an agent starts no work.
        let skill = json!({"skill": "act-it-out", "words": "Be a cat waking up."});
        assert_eq!(may("start_task", skill.clone(), ToolCaller::Talk), Ok(()));
        assert_eq!(
            may("start_task", skill.clone(), ToolCaller::Thinking),
            Ok(())
        );
        assert!(may("start_task", skill, ToolCaller::Agent).is_err());
        assert_eq!(may("stop", json!({"task": 4}), ToolCaller::Talk), Ok(()));
        assert_eq!(
            may("stop", json!({"task": 4}), ToolCaller::Agent),
            Err("there is no task".into())
        );
    }

    #[test]
    fn all_spoken_settings_are_known_to_the_talk() {
        for setting in crate::SETTINGS {
            let args = json!({"name": setting.name, "value": "example"});
            assert_eq!(
                may("set_setting", args, ToolCaller::Talk),
                Ok(()),
                "{}",
                setting.name
            );
        }
        let speed = json!({"name": crate::SPEECH_SPEED, "value": "slow"});
        assert!(may("set_setting", speed, ToolCaller::Agent).is_err());
    }

    #[test]
    fn a_wrong_call_says_what_is_wrong() {
        let talk = |name, args| may(name, args, ToolCaller::Talk).unwrap_err();
        assert_eq!(talk("dance", json!({})), "there is no tool dance");
        assert_eq!(
            talk("look", json!({"at": "behind"})),
            "at is one of left, right, up, down, desk, person, wall"
        );
        assert_eq!(talk("move", json!({"moves": []})), "moves is empty");
        assert_eq!(
            talk("move", json!({"moves": "nod"})),
            "moves has to be of type array"
        );
        assert_eq!(
            talk("move", json!({"moves": [{"name": "nod", "level": 2}]})),
            "there is no level"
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

    /// A caller who has no `task`, no `offer` and no light that stays isn't told of them.
    #[test]
    fn a_line_names_no_input_its_caller_has_not() {
        for caller in [ToolCaller::Thinking, ToolCaller::Agent] {
            let line = |name| {
                RobotTool::named(name)
                    .and_then(|tool| tool.line(caller))
                    .unwrap_or_default()
            };
            assert!(!line("light").contains("Without seconds"));
            assert!(!line("stop").contains("work"));
        }
        let hand_over = RobotTool::named("start_task")
            .unwrap()
            .declared(ToolCaller::Thinking);
        assert!(!hand_over.unwrap().to_string().contains("read it back"));
        assert_eq!(
            RobotTool::named("forget").unwrap().line(ToolCaller::Agent),
            None
        );
    }

    /// A face's name without the words it was said in is still a call, for `pai-act` to answer.
    #[test]
    fn a_name_without_its_words_goes_on_to_be_answered() {
        for args in [
            json!({"name": "Tom"}),
            json!({"name": "Tom", "said": "I'm Tom."}),
        ] {
            assert_eq!(may("remember_face", args, ToolCaller::Talk), Ok(()));
        }
        let tool = RobotTool::named("remember_face").unwrap();
        let inputs = tool.inputs(ToolCaller::Talk).unwrap();
        assert_eq!(inputs["dependentRequired"], json!({"name": ["said"]}));
    }

    /// Only its height is the body's own move by name: no other name of the body's is one here.
    #[test]
    fn only_the_height_is_the_bodys_own() {
        assert_eq!(
            stand_move("lower"),
            Some((BodyMoveRequest::STAND, Some(60)))
        );
        assert_eq!(stand_move("sit"), Some((BodyMoveRequest::FOLD, None)));
        assert_eq!(stand_move("stand"), Some((BodyMoveRequest::STAND, None)));
        for name in BodyMoveRequest::NAMED {
            assert_eq!(stand_move(name).is_some(), name == "stand", "{name}");
        }
    }

    /// The minds are told the acts by themselves; an agent looks them up.
    #[test]
    fn an_agent_alone_looks_up_the_moves() {
        let of = json!({"of": "moves"});
        assert_eq!(may("status", of.clone(), ToolCaller::Agent), Ok(()));
        for mind in [ToolCaller::Talk, ToolCaller::Thinking] {
            assert!(may("status", of.clone(), mind).is_err());
        }
    }

    /// Each way `look` offers is one the body turns to: `aim_` and the word, the person its `aim_user`.
    #[test]
    fn the_body_has_every_way_to_look() {
        let look = ROBOT_TOOLS.iter().find(|tool| tool.name == "look").unwrap();
        let inputs = (look.inputs)(ToolCaller::Talk);
        let ways = inputs["properties"]["at"]["enum"].as_array().unwrap();
        for way in ways.iter().map(|way| way.as_str().unwrap()) {
            let aim = format!("aim_{}", if way == "person" { "user" } else { way });
            assert!(BodyMoveRequest::NAMED.contains(&aim.as_str()), "{aim}");
        }
        assert!(ways.contains(&json!("up")) && ways.contains(&json!("down")));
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
                    "minItems",
                    "items",
                    // `pai-act` checks it, and answers with what to ask the person: a call refused here says only that
                    // its inputs don't fit.
                    "dependentRequired",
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
