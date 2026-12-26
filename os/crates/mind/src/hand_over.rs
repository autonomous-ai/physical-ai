//! What a person hears as the lamp hands something on, to the web, its eyes or its agent: a part of the
//! call itself (`say`). The words and the call were two things of the model's, and nothing held them
//! together: on the test lamp it said in 5 of 12 look-ups that it looks and had asked nothing, and that
//! its agent writes a list nobody had asked it for (26 Dec). With no call there is no such word now.
use crate::model::Call;
use serde_json::{Value, json};

/// The functions that hand something on: what is added to each one's description, and what its `say` is
/// about. The search's are the words core-loop-m2 counted on the talk's model: 20 of 20 looked up and none
/// promised, and 9 for 8 of 20 it knows by itself (26 Dec).
const HANDS_ON: [(&str, &str, &str); 4] = [
    (
        crate::search::NAME,
        " While it looks they hear your `say`, so the call is all you write: words that you are looking, \
         with no call, look nothing up.",
        "that you are looking, that fit what they asked. Nothing is found yet, so no answer and no guess.",
    ),
    (
        crate::see::NAME,
        " While you look they hear your `say`, so the call is all you write.",
        "that you are having a look, that fit what they asked. You see nothing yet, so no guess.",
    ),
    (
        crate::tasks::START_TASK,
        " They hear your `say` as it starts, so the call is all you write: words that your agent does it, \
         with no call, start nothing.",
        "on what your agent does for them now. Nothing of it is done yet.",
    ),
    (
        crate::tasks::START_SKILL,
        " They hear your `say` as it starts, so the call is all you write: words that you do it, with no \
         call, start nothing.",
        "on what you do for them now. Nothing of it is done yet.",
    ),
];

/// The declared function `tool` with its `say`, when it hands something on; any other as it came.
pub fn with_say(mut tool: Value) -> Value {
    let function = &mut tool["function"];
    let hands_on = HANDS_ON.iter().find(|(name, ..)| function["name"] == *name);
    let Some((_, adds, about)) = hands_on else {
        return tool;
    };
    let description = function["description"].as_str().unwrap_or_default();
    function["description"] = json!(format!("{description}{adds}"));
    let parameters = &mut function["parameters"];
    parameters["properties"]["say"] = json!({"type": "string",
        "description": format!("What they hear now: a few words of yours {about}")});
    match parameters["required"].as_array_mut() {
        Some(required) => required.push(json!("say")),
        None => parameters["required"] = json!(["say"]),
    }
    tool
}

/// What the person hears of `calls`: the `say` of the first that hands something on and has one.
/// `ask_first`: no work is started in this answer ([`crate::tasks::ASK_FIRST`]), so none is said to be.
pub fn say_of(calls: &[Call], ask_first: bool) -> Option<&str> {
    let hands_on = |call: &&Call| {
        HANDS_ON.iter().any(|(name, ..)| call.name == *name)
            && !(ask_first && crate::tasks::hands_over(&call.name))
    };
    let says = calls.iter().filter(hands_on);
    says.filter_map(|call| call.args["say"].as_str().map(str::trim))
        .find(|say| !say.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hands_something_on_says_so_itself_and_nothing_else_does() {
        for tool in (crate::tasks::tools().into_iter())
            .chain([crate::search::tool(true)])
            .chain(crate::see::tool())
        {
            let name = tool["function"]["name"].as_str().unwrap().to_owned();
            let says = with_say(tool.clone());
            let hands_on = name != crate::tasks::STOP_TASK;
            assert_eq!(says != tool, hands_on, "{name}");
            if hands_on {
                let given = &says["function"]["parameters"];
                assert_eq!(given["properties"]["say"]["type"], "string", "{name}");
                assert!(
                    given["required"]
                        .as_array()
                        .unwrap()
                        .contains(&json!("say"))
                );
                // Nothing in its description still asks for words of its own.
                let told = says["function"]["description"].as_str().unwrap();
                assert!(!told.contains("say in a few words"), "{told}");
            }
        }
    }

    #[test]
    fn the_first_word_of_a_hand_over_is_heard_and_no_other_functions() {
        let call = |name: &str, args: Value| Call {
            id: "c".into(),
            name: name.into(),
            args,
        };
        let calls = [
            call("set_light", json!({"say": "not mine"})),
            call(crate::see::NAME, json!({"say": " "})),
            call(
                crate::tasks::START_TASK,
                json!({"task": "t", "say": " My agent writes it. "}),
            ),
            call(
                crate::search::NAME,
                json!({"query": "q", "say": "Let me look."}),
            ),
        ];
        assert_eq!(say_of(&calls, false), Some("My agent writes it."));
        assert_eq!(say_of(&calls, true), Some("Let me look."), "it asks first");
        assert_eq!(say_of(&calls[..2], false), None);
    }
}
