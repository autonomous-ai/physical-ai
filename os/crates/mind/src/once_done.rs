//! What the lamp says of a deed stands in the call itself (`say`), and is heard once the deed is done.
//!
//! A light, a volume, a timer is done 0.03 s after its call. Where the model wrote no word beside it, it was asked a second
//! time only to say "There", and somebody waited for that: 30 of 140 answers on the lamp, 3.2 s until the first word
//! where the others took 2.3 (28 Dec, #13080). A sentence that asks for words beside the call changed nothing, and words
//! written before a call are heard whether or not a deed follows them. So they go with it, as a look's do
//! ([`crate::search::say_of`]), but are held until its result is there. Done, they are heard. Otherwise nobody hears them,
//! and the model words what came of it.
//!
//! The second round stays, behind words that are playing already: without it a question beside the deed had no answer, 5 of
//! 6 (27 Dec). It is told what they have heard, and brings only what else they asked for.

use crate::acts;
use crate::model::Call;
use serde_json::{Value, json};

const SAY: &str = "say";

/// What it is, in each function that has it.
const SAY_IS: &str = "What they hear the moment this is done: a few words, of this alone.";

/// And once for all of them.
pub(crate) const TOLD: &str = "\n\nA function that has `say` takes your words with it: they hear them the moment it is done. So \
what you say of it goes in there, with your feeling's mark in front, and beside the call you write nothing. A clock time they \
didn't name stands only in its result, so leave it out. What else they asked, you answer right after: you are told once they \
have heard it. When it isn't done, or was so already, nobody hears your `say`, and you are told that too.";

/// Whether `name` does something of which the words can stand before it is done: one of the `settings` on offer that changes
/// something, a move, a wish or a fact it keeps, a skill turned off or on. A forget is worded by what it found, and falling
/// asleep has its own way.
fn may_carry(name: &str, settings: &[Value]) -> bool {
    acts::is_a_move(name)
        || [
            "remember",
            acts::FROM_NOW_ON,
            acts::REMIND_WHEN,
            acts::NOT_ANY_MORE,
            crate::remembered::CORRECT,
            acts::TURN_SKILLS,
        ]
        .contains(&name)
        || crate::undone::lasts(name) && settings.iter().any(|setting| setting["name"] == name)
}

/// Gives those among `tools` their `say`. Whether there is one.
pub(crate) fn offer(tools: &mut [Value], settings: &[Value]) -> bool {
    let mut any = false;
    for tool in tools {
        let function = &mut tool["function"];
        let carries = (function["name"].as_str()).is_some_and(|name| may_carry(name, settings));
        if !carries || !function["parameters"]["properties"][SAY].is_null() {
            continue;
        }
        let parameters = &mut function["parameters"];
        parameters["properties"][SAY] = json!({"type": "string", "description": SAY_IS});
        match parameters["required"].as_array_mut() {
            Some(required) => required.push(SAY.into()),
            None => parameters["required"] = json!([SAY]),
        }
        any = true;
    }
    any
}

/// Each call's `say`, taken out of it: the functions refuse an argument they don't know. Only where it is the one given here.
pub(crate) fn taken(calls: &mut [Call], tools: &[Value]) -> Vec<Option<String>> {
    let is_ours = |name: &str| {
        tools.iter().any(|tool| {
            let function = &tool["function"];
            function["name"] == name
                && function["parameters"]["properties"][SAY]["description"] == SAY_IS
        })
    };
    let take = |call: &mut Call| {
        let given = is_ours(&call.name).then(|| call.args.as_object_mut()?.remove(SAY));
        let say = given.flatten()?.as_str()?.trim().to_owned();
        (!say.is_empty()).then_some(say)
    };
    calls.iter_mut().map(take).collect()
}

/// Those of them that are true now: their deed did what was asked, and leaves nothing to word ([`acts::said_already`]).
/// The same words for two deeds are said once.
pub(crate) fn true_now(
    says: Vec<Option<String>>,
    calls: &[Call],
    results: &[Value],
) -> Vec<String> {
    let mut now: Vec<String> = Vec::new();
    for (say, (call, result)) in says.into_iter().zip(calls.iter().zip(results)) {
        let done = acts::said_already(std::slice::from_ref(call), std::slice::from_ref(result));
        now.extend(say.filter(|say| done && !now.contains(say)));
    }
    now
}

/// What the second round is told of the words they `heard`.
pub(crate) fn heard_note(heard: &[String]) -> Value {
    let heard = heard.join(" ").replace('"', "'");
    json!({"role": "user", "content": format!(
        "(For you to know, not said by anybody: that is done, and they have just heard you say \"{heard}\" If they asked for \
    something else in the same breath, do or answer that now, and only that. If this was all, write only [quiet].)"
    )})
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
    fn what_does_something_has_it_and_what_only_reads_has_not() {
        let settings = [
            json!({"name": "light", "parameters": {"type": "object", "properties": {"to": {}}, "required": ["to"]}}),
            json!({"name": "list_reminders", "parameters": {"type": "object", "properties": {}}}),
            json!({"name": "dim_all"}),
            json!({"name": "announce", "parameters": {"properties": {"say": {"type": "string"}}}}),
        ];
        let mut tools = acts::tools(&crate::library::todays(), &settings, &[]);
        tools.push(crate::search::tool(true));
        assert!(offer(&mut tools, &settings));
        let needs = |name: &str| {
            let tool = (tools.iter()).find(|tool| tool["function"]["name"] == name);
            tool.unwrap()["function"]["parameters"]["required"].clone()
        };
        assert_eq!(needs("light"), json!(["to", "say"]));
        assert_eq!(needs("dim_all"), json!(["say"]));
        assert_eq!(needs(acts::SET_POSE), json!(["pose", "say"]));
        assert_eq!(needs("remember"), json!(["text", "say"]));
        for name in ["list_reminders", "announce", acts::STOP] {
            assert_eq!(needs(name), Value::Null, "{name}");
        }
        assert_eq!(needs(acts::FORGET), json!(["words"]));

        let mut calls = [
            call("light", json!({"to": "on", "say": " There. "})),
            call("dim_all", json!({"say": " "})),
            call("announce", json!({"say": "Dinner!"})),
            call(
                crate::search::NAME,
                json!({"query": "rain", "say": "Let me look."}),
            ),
        ];
        let says = taken(&mut calls, &tools);
        assert_eq!(says, [Some("There.".to_owned()), None, None, None]);
        assert_eq!(calls[0].args, json!({"to": "on"}));
        assert_eq!(calls[2].args, json!({"say": "Dinner!"}));
        assert_eq!(calls[3].args["say"], "Let me look.");
    }

    #[test]
    fn only_what_was_done_is_said_and_the_same_words_once() {
        let done = json!({"ok": true, "state": "done"});
        let calls = [call("light", json!({})), call("set_timer", json!({}))];
        let says = |one: &str, two: &str| vec![Some(one.to_owned()), Some(two.to_owned())];
        let both = [done.clone(), done.clone()];
        assert_eq!(
            true_now(says("There.", "Ten."), &calls, &both),
            ["There.", "Ten."]
        );
        assert_eq!(true_now(says("Okay.", "Okay."), &calls, &both), ["Okay."]);
        for other in [
            json!({"ok": false, "state": "failed", "why": "blocked"}),
            json!({"ok": true, "state": "done", "effect": "already"}),
            json!({"ok": true, "state": "started"}),
            json!({"ok": true, "state": "done", "next": "Ask which."}),
        ] {
            let results = [other, done.clone()];
            assert_eq!(true_now(says("There.", "Ten."), &calls, &results), ["Ten."]);
        }
    }
}
