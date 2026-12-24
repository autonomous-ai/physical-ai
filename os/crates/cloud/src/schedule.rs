//! The lamp's timers and reminders for the app's Lamp 2 page (#2195, Mobile
//! on #1396).
//!
//! pai-schedule keeps them. `schedule.list` reads them a page at a time from its private
//! `schedule/call`, and `schedule.cancel` cancels one through the action layer (`act/ask`), as
//! every change is made ([`pai_schedule::door`]). Its failures are fixed sentences
//! that never carry a reminder's words. The reminders are the household's,
//! as anyone at the lamp can list or cancel them by voice; with the switch
//! the owner's app can too, and their words pass through the broker to it.
use pai_msgs::{ActFrom, ScheduleCaller};
use pai_schedule::door::{Door, For, WITHIN};
use serde_json::{Value, json};

/// The app's door on `bus`; none without a bus.
pub fn on(bus: Option<&pai_bus::Bus>) -> Option<Door> {
    bus.map(|bus| Door::new(bus.root().to_path_buf(), "cloud", ActFrom::App))
}

/// `name`, for the owner's app: it sees and changes every item.
fn ask(door: &Door, name: &str, args: &Value) -> Result<Value, String> {
    let everyone = ScheduleCaller {
        everyone: true,
        ..ScheduleCaller::default()
    };
    let who = For {
        caller: Some(&everyone),
        ..For::default()
    };
    let answer = door.call(name, args, who, WITHIN);
    answered(answer.unwrap_or_else(|lost| lost.told()))
}

/// `schedule.list`: `{"after_id"?: n}`, a page of at most eight, each as the
/// lamp keeps it (`id`, `kind`, `text`, `state`, `local`, `clock`,
/// `due_unix_ms`, `repeat`, `snoozed`, `late`; when it was set is the voice's
/// alone), with `next_after_id` for the next page and
/// `complete` when there is none.
pub fn list(door: &Door, data: &Value) -> Result<Option<Value>, String> {
    let after_id = match data.get("after_id") {
        None | Some(Value::Null) => 0,
        Some(value) => value.as_u64().ok_or("after_id must be a whole number")?,
    };
    let page = ask(door, "list_reminders", &json!({"after_id": after_id}))?;
    let items: Vec<Value> = page["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            json!({
                "id": item["id"],
                "kind": item["kind"],
                "text": item["text"],
                "state": item["state"],
                "local": item["local"],
                "clock": item["clock"],
                "due_unix_ms": item["due_unix_ms"],
                "repeat": item["repeat"],
                "snoozed": item["snoozed"],
                "late": item["late"],
            })
        })
        .collect();
    Ok(Some(json!({
        "items": items,
        "next_after_id": page["next_after_id"],
        "complete": page["complete"],
    })))
}

/// `schedule.cancel`: `{"id": n}`, the timer or the whole reminder series
/// cancelled: `{"cancelled": true, "id": n}`, or why not, in the person's
/// words (no longer active, changed meanwhile: list again, or not confirmed:
/// it may have happened).
pub fn cancel(door: &Door, data: &Value) -> Result<Option<Value>, String> {
    let id = data
        .get("id")
        .and_then(Value::as_u64)
        .filter(|id| *id > 0)
        .ok_or("id must be a whole number above 0")?;
    ask(door, "cancel_reminder", &json!({"id": id}))?;
    Ok(Some(json!({"cancelled": true, "id": id})))
}

/// The client's envelope: its result, or its fixed sentence.
fn answered(reply: Value) -> Result<Value, String> {
    if reply["ok"] == true {
        Ok(reply["result"].clone())
    } else {
        Err(reply["error"]
            .as_str()
            .unwrap_or("the reminder store could not be used just now")
            .to_owned())
    }
}
