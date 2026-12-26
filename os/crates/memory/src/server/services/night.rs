//! `memory/night` (contract 0.295): what is still to be written about the people, the texts the model
//! is given for it, and what it said, checked by the store. Each ask is one of the store's own; whose
//! lamp it is and what a night may write are said here, by memory, and never by the caller.
use pai_msgs::memory_night::{Ask, Day, Kept, Owed, Week};
use serde_json::{Value, json};

/// The store's own line for `ask`, by the caller's `answer` to it when it is one; `owner` is memory's
/// id of whose lamp it is.
pub(super) fn line(
    ask: &Ask,
    proposal: Option<Value>,
    owner: Option<&str>,
) -> Result<Value, String> {
    Ok(match ask {
        Ask::Owed {} => json!({"op": "nightly_pending"}),
        Ask::Day {
            person,
            day,
            after_id,
        } => {
            let mut line = json!({"op": "nightly_prepare", "person": person, "day": day, "after_id": after_id});
            // The habits the lamp already holds, for one of them to grow: the owner's alone (#9425).
            if owner == Some(person.as_str()) {
                line["knowledge"] = json!(true);
            }
            line
        }
        Ask::Week { person, week } => {
            json!({"op": "weekly_prepare", "person": person, "week": week})
        }
        Ask::Keep { person, job } => {
            let proposal = proposal.ok_or("bad request")?;
            let mut line = json!({"person": person, "job": job, "proposal": proposal});
            line["op"] = match job.as_bytes().first() {
                Some(b'n') => {
                    line["patterns"] = json!(true);
                    line["feelings"] = json!(true);
                    "nightly_apply".into()
                }
                Some(b'w') => "weekly_apply".into(),
                _ => return Err("bad request".to_owned()),
            };
            line
        }
    })
}

/// The store's answer `value` to `ask` as the caller is told it, and the text that goes beside it.
pub(super) fn told(ask: &Ask, mut value: Value) -> Result<(Value, Option<Vec<u8>>), String> {
    let bad = |_| "failed".to_owned();
    match ask {
        Ask::Owed {} => {
            let days: Vec<Day> = serde_json::from_value(value["pending"].take()).map_err(bad)?;
            let weeks: Vec<Week> = serde_json::from_value(value["weeks"].take()).map_err(bad)?;
            let owed = Owed { days, weeks };
            Ok((serde_json::to_value(owed).map_err(bad)?, None))
        }
        Ask::Day { .. } | Ask::Week { .. } => {
            let input = Some(value["input"].take())
                .filter(Value::is_object)
                .map(|input| input.to_string().into_bytes());
            Ok((json!({}), input))
        }
        Ask::Keep { .. } => {
            // A day's counts are by kind, a week's one number.
            let count = |of: &Value| match of.as_object() {
                Some(kinds) => kinds.values().filter_map(Value::as_u64).sum(),
                None => of.as_u64().unwrap_or(0),
            };
            let kept = Kept {
                accepted: count(&value["accepted"]),
                dropped: count(&value["dropped"]),
                reasons: serde_json::from_value(value["reasons"].take()).unwrap_or_default(),
            };
            Ok((serde_json::to_value(kept).map_err(bad)?, None))
        }
    }
}
