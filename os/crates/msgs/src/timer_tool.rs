//! The robot's `timer` tool ([`crate::RobotTool`]) in the schedule's own terms: one call of the tool is
//! one of `pai-schedule`'s functions ([`crate::Actor::SCHEDULE_CALLS`], and the list, which is no act).
use serde_json::{Map, Value};

/// The schedule's function that reads the list. No act: it is asked of `schedule/call`.
pub const LIST: &str = "list_reminders";

/// The function `args` asks for and what it takes, or why it is none, in words a model can go by. What is
/// given beside the form asked for is refused, never left out unsaid.
pub fn of(args: &Value) -> Result<(&'static str, Map<String, Value>), String> {
    let mut given = args.as_object().cloned().unwrap_or_default();
    let op = given.remove("op");
    let op = op.as_ref().and_then(Value::as_str).unwrap_or_default();
    // Each field as the tool names it, and as the schedule does.
    type Fields = &'static [(&'static str, &'static str)];
    let (name, needs, may): (_, Fields, Fields) = match (op, &given) {
        ("list", _) => (LIST, &[], &[]),
        ("cancel", _) => ("cancel_reminder", &[("id", "id")], &[]),
        ("snooze", _) => (
            "snooze_reminder",
            &[("id", "id"), ("seconds", "seconds")],
            &[],
        ),
        ("change", given) if given.contains_key("more_seconds") => (
            "change_timer",
            &[("id", "id"), ("more_seconds", "more_seconds")],
            &[],
        ),
        ("change", given) if given.contains_key("seconds") => (
            "change_timer",
            &[("id", "id"), ("seconds", "left_seconds")],
            &[],
        ),
        ("change", _) => (
            "move_reminder",
            &[("id", "id"), ("time", "time")],
            &[("day", "day")],
        ),
        ("set", given) if given.get("every").is_some_and(|every| every == "interval") => (
            "repeat_reminder",
            &[("text", "text"), ("every", "every")],
            &[
                ("every_hours", "hours"),
                ("every_minutes", "minutes"),
                ("from", "from"),
                ("to", "to"),
                ("zone", "zone"),
            ],
        ),
        ("set", given) if given.contains_key("every") => (
            "repeat_reminder",
            &[("text", "text"), ("every", "every"), ("time", "time")],
            &[("weekday", "weekday"), ("zone", "zone")],
        ),
        ("set", given) if given.contains_key("time") => (
            "set_reminder",
            &[("text", "text"), ("time", "time")],
            &[("day", "day"), ("zone", "zone"), ("fold", "fold")],
        ),
        ("set", given) if given.contains_key("seconds") => (
            "set_timer",
            &[("text", "text"), ("seconds", "seconds")],
            &[],
        ),
        ("set", _) => return Err("timer: set takes seconds, time or every".into()),
        _ => return Err(format!("timer: no op {op:?}")),
    };
    let mut asked = Map::new();
    for (field, own) in needs {
        let value = given
            .remove(*field)
            .ok_or_else(|| format!("timer: {op} needs {field} here"))?;
        asked.insert((*own).to_owned(), value);
    }
    for (field, own) in may {
        if let Some(value) = given.remove(*field) {
            asked.insert((*own).to_owned(), value);
        }
    }
    match given.keys().next() {
        Some(field) => Err(format!("timer: {op} takes no {field} here")),
        None => Ok((name, asked)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Actor, RobotTool, ToolCaller};
    use serde_json::json;

    #[test]
    fn each_op_is_one_of_the_schedules_functions() {
        for (args, name, asked) in [
            (json!({"op": "list"}), LIST, json!({})),
            (
                json!({"op": "set", "text": "tea", "seconds": 240}),
                "set_timer",
                json!({"text": "tea", "seconds": 240}),
            ),
            (
                json!({"op": "set", "text": "call", "time": "09:00", "day": "tomorrow", "zone": "Asia/Tokyo", "fold": "later"}),
                "set_reminder",
                json!({"text": "call", "time": "09:00", "day": "tomorrow", "zone": "Asia/Tokyo", "fold": "later"}),
            ),
            (
                json!({"op": "set", "text": "bins", "every": "weekly", "weekday": "monday", "time": "19:00"}),
                "repeat_reminder",
                json!({"text": "bins", "every": "weekly", "weekday": "monday", "time": "19:00"}),
            ),
            (
                json!({"op": "set", "text": "water", "every": "interval", "every_hours": 2, "from": "08:00", "to": "18:00"}),
                "repeat_reminder",
                json!({"text": "water", "every": "interval", "hours": 2, "from": "08:00", "to": "18:00"}),
            ),
            (
                json!({"op": "change", "id": 3, "time": "10:00", "day": "tomorrow"}),
                "move_reminder",
                json!({"id": 3, "time": "10:00", "day": "tomorrow"}),
            ),
            (
                json!({"op": "change", "id": 3, "more_seconds": -60}),
                "change_timer",
                json!({"id": 3, "more_seconds": -60}),
            ),
            (
                json!({"op": "change", "id": 3, "seconds": 600}),
                "change_timer",
                json!({"id": 3, "left_seconds": 600}),
            ),
            (
                json!({"op": "cancel", "id": 3}),
                "cancel_reminder",
                json!({"id": 3}),
            ),
            (
                json!({"op": "snooze", "id": 3, "seconds": 300}),
                "snooze_reminder",
                json!({"id": 3, "seconds": 300}),
            ),
        ] {
            // What the tool's own page lets a model ask.
            RobotTool::check("timer", &args, ToolCaller::Agent).unwrap();
            let (function, given) = of(&args).unwrap();
            assert_eq!((function, json!(given)), (name, asked), "{args}");
            assert!(function == LIST || Actor::SCHEDULE_CALLS.contains(&function));
        }
    }

    #[test]
    fn what_no_form_takes_is_said_and_never_dropped() {
        for (args, why) in [
            (
                json!({"op": "set", "text": "tea"}),
                "timer: set takes seconds, time or every",
            ),
            (
                json!({"op": "set", "seconds": 5}),
                "timer: set needs text here",
            ),
            (
                json!({"op": "set", "text": "tea", "seconds": 5, "day": "tomorrow"}),
                "timer: set takes no day here",
            ),
            (
                json!({"op": "set", "text": "tea", "seconds": 5, "time": "09:00"}),
                "timer: set takes no seconds here",
            ),
            (
                json!({"op": "snooze", "id": 3}),
                "timer: snooze needs seconds here",
            ),
            (
                json!({"op": "cancel", "id": 3, "text": "tea"}),
                "timer: cancel takes no text here",
            ),
            (json!({}), "timer: no op \"\""),
        ] {
            assert_eq!(of(&args).unwrap_err(), why, "{args}");
        }
    }
}
