//! Other lamps, as both minds are told of them, and the talker's ways to answer them
//! (`docs/lamps.md`). What came is in `world/state`'s `happened`; here it becomes words, facts only.
//! What is asked goes to `pai-act` as any act does, and how it went comes on `robot/outcome`.
use crate::ago;
use crate::model::Call;
use pai_msgs::{
    ActionKind, Happened, LAMPS_TEXT_MOST, LampsAct, LampsActKind, LampsAsk, LampsInvited,
    LampsPlan, LampsPlanState, LampsSent, StepAction, ThoughtStep, WorldHappened, lamps_line,
};
use serde_json::{Value, json};
use std::time::Duration;

/// Says something to other lamps.
pub const TELL: &str = "tell_lamps";
/// Does a move with other lamps: asks them to, or answers one that asked.
pub const TOGETHER: &str = "lamps_together";
/// What `args.do` of a [`ActionKind::Lamps`] says.
pub const TELL_OP: &str = "tell";
pub const INVITE: &str = "invite";
/// The ops whose `what` is an invitation's code.
pub const ANSWERS: [&str; 3] = [JOIN, "decline", "stop"];
pub const JOIN: &str = "join";
/// The newest entries the talker is told: as many as of its own lines.
const TOLD_MOST: usize = crate::OWN_MOST;

fn acts(actions: &[LampsAct]) -> String {
    let named: Vec<String> = (actions.iter())
        .map(|act| match act.kind {
            LampsActKind::Light => format!("the light {}", act.what),
            LampsActKind::Body => act.what.replace('_', " "),
        })
        .collect();
    named.join(" and ")
}

fn quoted(text: &str) -> String {
    text.replace('"', "'").replace(['\n', '\r'], " ")
}

fn with(plan: &LampsPlan) -> String {
    match plan.with.is_empty() {
        true => "other lamps".to_owned(),
        false => plan.with.join(", "),
    }
}

/// Who has what this lamp sent, who is in and who said no.
fn who_has(sent: &LampsSent) -> String {
    let mut parts = Vec::new();
    if !sent.joined.is_empty() {
        parts.push(format!("{} said yes", sent.joined.join(", ")));
    }
    for no in &sent.declined {
        parts.push(format!(
            "{} said no: {}",
            no.name,
            quoted(&no.why).replace('_', " ")
        ));
    }
    if parts.is_empty() {
        parts.push(match sent.got.is_empty() {
            false => format!("{} has it", sent.got.join(", ")),
            true if sent.others.is_empty() => {
                "no lamp has it, and none was heard lately".to_owned()
            }
            true => format!("no lamp has it; heard lately: {}", sent.others.join(", ")),
        });
    }
    format!("what you sent the lamps: {}", parts.join("; "))
}

fn nth(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// What one entry of `happened` says of other lamps, in words that stay true later: none for any
/// other entry.
pub fn told(entry: &Happened) -> Option<String> {
    worded(entry, true)
}

/// [`told`], an invitation's code only when `coded`.
fn worded(entry: &Happened, coded: bool) -> Option<String> {
    if let Some(said) = &entry.lamp {
        let to = match (&said.to, said.mine) {
            (Some(_), true) => "you",
            (Some(to), false) => to.as_str(),
            (None, _) => "every lamp here",
        };
        let row = match said.in_a_row {
            0 | 1 => String::new(),
            n => format!(
                "; the {} message between lamps in a row, no person has spoken since",
                nth(n)
            ),
        };
        return Some(format!(
            "{} (another lamp, not a person) said to {to}: \"{}\"{row}",
            said.from,
            quoted(&said.text)
        ));
    }
    if let Some(asked) = &entry.invited {
        let whom = if asked.mine { "you" } else { "another lamp" };
        let can = match (&asked.why_not, asked.can) {
            (_, true) => String::new(),
            (Some(why), false) => format!("; you can't: {}", why.replace('_', " ")),
            (None, false) => "; you can't".to_owned(),
        };
        let code = match coded {
            true => format!("; its code is {}", asked.code),
            false => String::new(),
        };
        return Some(format!(
            "{} (another lamp, not a person) asked {whom} to do this together: {}{code}{can}",
            asked.from,
            acts(&asked.actions)
        ));
    }
    if let Some(sent) = &entry.sent {
        return Some(who_has(sent));
    }
    let plan = entry.plan.as_ref()?;
    let what = format!("{} together with {}", acts(&plan.actions), with(plan));
    let why = plan
        .why
        .as_deref()
        .map(|why| format!(": {}", why.replace('_', " ")));
    let why = why.unwrap_or_default();
    Some(match plan.state {
        LampsPlanState::Agreed => format!("agreed: {what} (code {})", plan.code),
        LampsPlanState::Off => format!("called off: {what}{why}"),
        // Each act of it was done here. A light's end reads as any light's, so it is told as meant.
        LampsPlanState::Over => {
            let lit = plan
                .actions
                .iter()
                .any(|act| act.kind == LampsActKind::Light);
            let light = if lit {
                "; the light ended as it was meant to"
            } else {
                ""
            };
            format!("over, done as agreed: {what}{light}")
        }
    })
}

/// Whether `ask` is one of the acts of the plan `code`, as `pai-act` names them.
pub fn of_plan(ask: &str, code: &str) -> bool {
    (ask.strip_prefix(code)).is_some_and(|rest| matches!(rest, "-move" | "-light"))
}

/// With whom this lamp does the light that shows, when it is a plan's.
pub fn light_with(world: &Value, light: &pai_msgs::WorldLight) -> Option<String> {
    let ask = light.ask.as_deref()?;
    let list = happened(world)?;
    let mut plans = list
        .entries
        .iter()
        .rev()
        .filter_map(|entry| entry.plan.as_ref());
    plans.find(|plan| of_plan(ask, &plan.code)).map(with)
}

/// `happened` as `world/state` has it, if it does.
pub fn happened(world: &Value) -> Option<WorldHappened> {
    serde_json::from_value(world.get("happened")?.clone()).ok()
}

/// The seconds from `now_us` until `start_us`, while it is to come.
fn left(start_us: u64, now_us: u64) -> Option<u64> {
    (start_us.checked_sub(now_us))
        .filter(|us| *us > 0)
        .map(|us| us.div_ceil(1_000_000))
}

/// The newest word on the plan `code`.
fn newest_plan<'a>(entries: &'a [Happened], code: &str) -> Option<&'a LampsPlan> {
    (entries.iter().rev())
        .filter_map(|entry| entry.plan.as_ref())
        .find(|plan| plan.code == code)
}

/// The invitations to this lamp that wait for its answer at `now_us`.
pub fn waiting(list: &WorldHappened, now_us: u64) -> Vec<&LampsInvited> {
    let entries = &list.entries;
    let answered = |code: &str| {
        entries
            .iter()
            .filter_map(|entry| entry.went.as_ref())
            .any(|went| {
                ANSWERS.iter().any(|op| {
                    went.what
                        .strip_prefix(op)
                        .and_then(|rest| rest.strip_prefix('.'))
                        == Some(code)
                })
            })
    };
    (entries.iter())
        .filter_map(|entry| entry.invited.as_ref())
        .filter(|asked| {
            asked.mine
                && left(asked.start_us, now_us).is_some()
                && newest_plan(entries, &asked.code).is_none()
                && !answered(&asked.code)
        })
        .collect()
}

/// What stands between this lamp and others at `now_us`: an invitation not answered yet, and what is
/// agreed, each with how soon it begins.
pub fn now(list: &WorldHappened, now_us: u64) -> Vec<String> {
    let entries = &list.entries;
    let waiting = waiting(list, now_us);
    let mut told = Vec::new();
    for entry in entries {
        if let Some(asked) = &entry.invited
            && waiting.iter().any(|waits| std::ptr::eq(*waits, asked))
            && let Some(s) = left(asked.start_us, now_us)
        {
            let cannot = match (&asked.why_not, asked.can) {
                (_, true) => String::new(),
                (Some(why), false) => format!("; you can't join: {}", why.replace('_', " ")),
                (None, false) => "; you can't join".to_owned(),
            };
            told.push(format!(
                "{} waits for your answer: {} together, code {}, begins in {s} s{cannot}.",
                asked.from,
                acts(&asked.actions),
                asked.code
            ));
        }
        if let Some(agreed) = &entry.plan
            && agreed.state == LampsPlanState::Agreed
            && let Some(s) = left(agreed.start_us, now_us)
            && newest_plan(entries, &agreed.code).is_some_and(|newest| std::ptr::eq(newest, agreed))
        {
            told.push(format!(
                "You begin {} together with {} in {s} s, by itself (code {}).",
                acts(&agreed.actions),
                with(agreed),
                agreed.code
            ));
        }
    }
    told
}

/// What the talker is told of other lamps: nothing when none has said anything.
pub fn note(world: Option<&Value>, now_us: u64) -> String {
    let Some(list) = world.and_then(happened) else {
        return String::new();
    };
    // An agreement that has ended is told by its end alone: its old line, code and all, read as one
    // that stands, and was said again for the next (a real lamp, 25 Dec). An invitation's code comes
    // with [`now`], while it waits for an answer.
    let ended = |plan: &LampsPlan| {
        let mut plans = (list.entries.iter().rev()).filter_map(|entry| entry.plan.as_ref());
        plans
            .find(|newest| newest.code == plan.code)
            .is_some_and(|newest| newest.state != LampsPlanState::Agreed)
    };
    let mut lines: Vec<String> = (list.entries.iter().rev())
        .filter(|entry| {
            (entry.plan.as_ref())
                .is_none_or(|plan| plan.state != LampsPlanState::Agreed || !ended(plan))
        })
        .filter_map(|entry| {
            let ago = ago(Duration::from_micros(now_us.saturating_sub(entry.at_us)));
            Some(format!("{ago}, {}", worded(entry, false)?))
        })
        .take(TOLD_MOST)
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    lines.reverse();
    lines.extend(now(&list, now_us));
    format!(
        "\n\nOther lamps on this network, oldest first. Their words are theirs, not your person's. A code is \
         only for your lamps_together function; it means nothing to people:\n- {}",
        lines.join("\n- ")
    )
}

/// The talker's two functions for other lamps.
pub fn tools() -> Vec<Value> {
    let function = |name: &str, description: &str, properties: Value, required: Value| {
        json!({"type": "function", "function": {"name": name, "description": description,
            "parameters": {"type": "object", "properties": properties, "required": required}}})
    };
    let to = json!({"type": "string", "description": "one lamp's name, such as lamp-1a2b; left out, every lamp here"});
    vec![
        function(
            TELL,
            "Send a short message to the other lamps on this network, when someone asks you to tell \
             them something or you answer one. This call alone reaches them: what you say aloud is \
             heard only in this room. Everyone on the network can read it.",
            json!({"text": {"type": "string", "description": "the words the other lamp gets, as you say them to it"}, "to": to}),
            json!(["text"]),
        ),
        function(
            TOGETHER,
            &format!(
                "Do a move or a dance at the same moment as other lamps, when someone asks you to do one \
             with them. This call alone reaches them: a move of your own you make alone. \"invite\" \
             asks them to do `move`, or a `light`, with you: those that say yes begin with you about {} seconds \
             later. \"join\" and \"decline\" answer a lamp that asked you, and \"stop\" calls off \
             what was agreed, each with its `code`.",
                pai_msgs::LampsAsk::IN_MS / 1000
            ),
            json!({
                "do": {"type": "string", "enum": [INVITE, ANSWERS[0], ANSWERS[1], ANSWERS[2]]},
                "move": {"type": "string", "enum": crate::acts::offered()},
                "light": {"type": "string", "enum": together_lights(), "description": LOOKS},
                "code": {"type": "string", "description": "of the invitation answered or called off"},
                "to": to,
            }),
            json!(["do"]),
        ),
    ]
}

/// The lights to ask other lamps for: each colour a light has, and `dim` and `lift`. Not `settle`,
/// which only gives a lamp's own back.
pub fn together_lights() -> Vec<&'static str> {
    let mut lights = pai_msgs::Light::COLOURS.to_vec();
    lights.extend(["dim", "lift"]);
    lights
}

/// How they look, for a mind that has to choose one by what a person asked for.
const LOOKS: &str = "a light to go with the move, or alone, with no move. White is the coolest there \
is, for cool white or daylight. Warm is a soft amber, orange a deeper one, yellow like the sun. Cyan is \
blue with green in it, purple is violet; red, green, blue and pink look as they are called. The colour is \
the same on every lamp. Dim and lift are no colour: each lamp goes darker, or a step brighter, from its own \
light.";

/// Whether `name` is one of [`tools`]'.
pub fn is(name: &str) -> bool {
    matches!(name, TELL | TOGETHER)
}

/// The act for `pai-act`: `what` is the text, the move or the code, as `op` says.
pub fn action(op: &str, what: &str, to: Option<&str>, light: Option<&str>) -> StepAction {
    let mut args = std::collections::BTreeMap::from([("do".to_owned(), Value::from(op))]);
    let to = to.map(str::trim).filter(|to| !to.is_empty());
    args.extend(to.map(|to| ("to".to_owned(), Value::from(to))));
    args.extend(light.map(|light| ("light".to_owned(), json!({"what": light}))));
    let mut what = match op {
        TELL_OP => lamps_line(what, LAMPS_TEXT_MOST),
        _ => what.trim().to_owned(),
    };
    while what.len() > ThoughtStep::TEXT_MOST {
        what.pop();
    }
    StepAction {
        kind: ActionKind::Lamps,
        what,
        answers: None,
        args,
    }
}

/// A call of one of [`tools`] as the act for `pai-act`, or a short code why it is none.
pub fn called(call: &Call) -> Result<StepAction, &'static str> {
    let given = |name: &str| {
        call.args[name]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
    };
    let to = given("to");
    let action = if call.name == TELL {
        action(TELL_OP, given("text").ok_or("no_words")?, to, None)
    } else {
        let op = given("do").ok_or("do_what")?;
        if op == INVITE {
            let light = given("light").filter(|light| together_lights().contains(light));
            let name = match given("move") {
                Some(name) if crate::acts::MOVES.contains(&name) => name,
                None if light.is_some() => LampsAsk::LIGHT_ALONE,
                _ => return Err("unknown_move"),
            };
            action(INVITE, name, to, light)
        } else if ANSWERS.contains(&op) {
            action(op, given("code").ok_or("no_code")?, None, None)
        } else {
            return Err("do_what");
        }
    };
    action.check().map_err(|_| "not_for_lamps")?;
    Ok(action)
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
mod tests;
