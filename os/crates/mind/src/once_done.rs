//! What the lamp says of a deed stands in the call itself (`say`), and is heard once the deed is done.
//!
//! A light, a volume, a timer is done 0.05 s after its call, and the model was then asked a whole second time only to
//! say "There": 99 of 179 answers to such lines were silent until that second ask, 0.97 s in the middle on the usual
//! model, 1.2 to 2.5 on another (27 Dec). Words written before the call would be heard whether or not a deed follows
//! them. So they go with it, as a look's do ([`crate::search::say_of`]), but are held until its result is there: done,
//! they are the answer, and nothing more is asked. Otherwise nobody hears them, and the model words what came of it.

use crate::acts;
use crate::model::Call;
use serde_json::{Value, json};

pub(crate) const SAY: &str = "say";

/// What it is, once for all the functions that have it.
pub(crate) const TOLD: &str = "\n\nA function that has `say` takes your answer with it: they hear it the moment the \
thing is done, and you are not asked again. So all you want to tell them now goes in there, with your feeling's mark \
in front, and also what else they asked you; beside the call you write no words. With two such calls each says its \
own part. When a timer will ring stands only in its result. When it isn't done, or was so already, nobody hears your \
`say`, and you are asked again.";

/// Whether `name` is one of the `settings` on offer that changes something, with no `say` of its own.
fn has(name: &str, settings: &[Value]) -> bool {
    crate::undone::lasts(name)
        && settings.iter().any(|setting| {
            setting["name"] == name && setting["parameters"]["properties"][SAY].is_null()
        })
}

/// Gives those among `tools` their `say`. Whether there is one.
pub(crate) fn offer(tools: &mut [Value], settings: &[Value]) -> bool {
    let mut any = false;
    for tool in tools {
        let function = &mut tool["function"];
        if !function["name"]
            .as_str()
            .is_some_and(|name| has(name, settings))
        {
            continue;
        }
        let parameters = &mut function["parameters"];
        parameters["properties"][SAY] = json!({"type": "string", "description": "Your answer, heard once this is done: a few words."});
        match parameters["required"].as_array_mut() {
            Some(required) => required.push(SAY.into()),
            None => parameters["required"] = json!([SAY]),
        }
        any = true;
    }
    any
}

/// Each call's `say`, taken out of it: the functions refuse an argument they don't know.
pub(crate) fn taken(calls: &mut [Call], settings: &[Value]) -> Vec<Option<String>> {
    let take = |call: &mut Call| {
        let given = has(&call.name, settings)
            .then(|| call.args.as_object_mut()?.remove(SAY))
            .flatten()?;
        let say = given.as_str()?.trim();
        (!say.is_empty()).then(|| say.to_owned())
    };
    calls.iter_mut().map(take).collect()
}

/// Those of them that are true now, by where they stand: their deed did what was asked, and leaves nothing to word
/// ([`acts::said_already`]). The same words for two deeds are said once.
pub(crate) fn true_now(says: &[Option<String>], calls: &[Call], results: &[Value]) -> Vec<usize> {
    let mut now: Vec<usize> = Vec::new();
    for (at, (call, result)) in calls.iter().zip(results).enumerate() {
        let done = acts::said_already(std::slice::from_ref(call), std::slice::from_ref(result));
        if done && says[at].is_some() && !now.iter().any(|before| says[*before] == says[at]) {
            now.push(at);
        }
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, args: Value) -> Call {
        Call {
            id: "call-0".to_owned(),
            name: name.to_owned(),
            args,
        }
    }

    #[test]
    fn what_changes_something_has_it_and_what_only_reads_has_not() {
        let settings = [
            json!({"name": "light", "parameters": {"type": "object", "properties": {"to": {}}, "required": ["to"]}}),
            json!({"name": "list_reminders", "parameters": {"type": "object", "properties": {}}}),
            json!({"name": "dim_all"}),
            json!({"name": "announce", "parameters": {"properties": {"say": {"type": "string"}}}}),
        ];
        let mut tools = acts::tools(&crate::library::todays(), &settings, &[]);
        assert!(offer(&mut tools, &settings));
        let needs = |name: &str| {
            let tool = (tools.iter()).find(|tool| tool["function"]["name"] == name);
            tool.unwrap()["function"]["parameters"]["required"].clone()
        };
        assert_eq!(needs("light"), json!(["to", "say"]));
        assert_eq!(needs("dim_all"), json!(["say"]));
        assert_eq!(needs("list_reminders"), Value::Null);
        assert_eq!(needs("announce"), Value::Null);
        assert_eq!(needs(acts::SET_POSE), json!(["pose"]));

        let mut calls = [
            call("light", json!({"to": "on", "say": " There. "})),
            call("dim_all", json!({"say": " "})),
            call("announce", json!({"say": "Dinner!"})),
        ];
        let says = taken(&mut calls, &settings);
        assert_eq!(says, [Some("There.".to_owned()), None, None]);
        assert_eq!(calls[0].args, json!({"to": "on"}));
        assert_eq!(calls[2].args, json!({"say": "Dinner!"}));
    }

    #[test]
    fn only_what_was_done_is_said_and_the_same_words_once() {
        let done = json!({"ok": true, "state": "done"});
        let calls = [call("light", json!({})), call("set_timer", json!({}))];
        let says = |one: &str, two: &str| [Some(one.to_owned()), Some(two.to_owned())];
        let both = [done.clone(), done.clone()];
        assert_eq!(true_now(&says("There.", "Ten."), &calls, &both), [0, 1]);
        assert_eq!(true_now(&says("Okay.", "Okay."), &calls, &both), [0]);
        for other in [
            json!({"ok": false, "state": "failed", "why": "blocked"}),
            json!({"ok": true, "state": "done", "effect": "already"}),
            json!({"ok": true, "state": "started"}),
            json!({"ok": true, "state": "done", "next": "Ask which."}),
        ] {
            let results = [other, done.clone()];
            assert_eq!(true_now(&says("There.", "Ten."), &calls, &results), [1]);
        }
    }
}
