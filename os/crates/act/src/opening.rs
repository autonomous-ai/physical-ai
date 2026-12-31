//! The opening a `policy/decisions` record names: `pai-choice`'s own reading of
//! `world/state`'s facts (`Opening::from_world`), carried here when `pai-act`
//! took `policy/decisions` over until 10 January (the PM's 18:23 on #12464).
//! It is kept for the record the SDK's apps read and decides nothing: no turn
//! waits on it. Without a world view there is no opening, and then no record
//! is written, never a made-up one.

use pai_msgs::Opening;
use serde_json::Value;

/// Someone who came this recently has arrived; then they are settled.
pub const ARRIVED_US: u64 = 10_000_000;

/// The opening `world/state` says, as `pai-choice` read it: the person's
/// line (`turn`), the conversation, whether someone is here (`here`, held
/// through a face lost for a moment) and the talk. An `open` from a world
/// view before contract 0.35 is taken as it is. None when the view says
/// neither who is here nor who is in view.
pub fn from_world(world: &Value) -> Option<Opening> {
    if let Some(open) = world["open"]
        .as_str()
        .and_then(|name| serde_json::from_value(Value::from(name)).ok())
    {
        return Some(open);
    }
    if world["turn"]["state"] == "pausing" {
        return Some(Opening::Paused);
    }
    let here = &world["here"];
    let someone = here["someone"].as_bool();
    let in_view = world["people_in_view"].as_u64();
    if someone.is_none() && in_view.is_none() {
        return None;
    }
    let came = someone == Some(true)
        && here["since_us"]
            .as_u64()
            .zip(world["at_ms"].as_u64())
            .is_some_and(|(since, at)| {
                at.saturating_mul(1_000).saturating_sub(since) <= ARRIVED_US
            });
    let talking = world["someone_talking"].as_bool().unwrap_or(false);
    let to_lamp =
        world["talking_to"] == "lamp" || world["conversation_open"].as_bool().unwrap_or(false);
    Some(if to_lamp {
        Opening::ToMe
    } else if talking || world["talking_to"] == "each_other" {
        Opening::Busy
    } else if in_view.unwrap_or(0) == 0 && someone != Some(true) {
        Opening::Away
    } else if came {
        Opening::Arrived
    } else {
        Opening::Settled
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Each opening from the facts that make it, in the order they win, and
    /// none from a view that says nothing of who is here.
    #[test]
    fn the_opening_is_read_from_the_worlds_facts_as_the_choice_read_it() {
        let settled = json!({"here": {"someone": true, "since_us": 1_000_000}, "at_ms": 60_000,
            "people_in_view": 1});
        assert_eq!(from_world(&settled), Some(Opening::Settled));
        let came = json!({"here": {"someone": true, "since_us": 55_000_000}, "at_ms": 60_000,
            "people_in_view": 1});
        assert_eq!(from_world(&came), Some(Opening::Arrived));
        let away = json!({"here": {"someone": false}, "people_in_view": 0});
        assert_eq!(from_world(&away), Some(Opening::Away));
        let busy = json!({"here": {"someone": true}, "someone_talking": true});
        assert_eq!(from_world(&busy), Some(Opening::Busy));
        let each_other = json!({"here": {"someone": true}, "talking_to": "each_other"});
        assert_eq!(from_world(&each_other), Some(Opening::Busy));
        let to_me = json!({"here": {"someone": true}, "someone_talking": true,
            "talking_to": "lamp"});
        assert_eq!(from_world(&to_me), Some(Opening::ToMe));
        let open = json!({"here": {"someone": true}, "conversation_open": true});
        assert_eq!(from_world(&open), Some(Opening::ToMe));
        let pausing = json!({"turn": {"state": "pausing"}, "here": {"someone": true},
            "talking_to": "lamp"});
        assert_eq!(from_world(&pausing), Some(Opening::Paused));
        // A world view before 0.35 says its opening itself.
        assert_eq!(from_world(&json!({"open": "to_me"})), Some(Opening::ToMe));
        assert_eq!(from_world(&json!({})), None);
        assert_eq!(from_world(&json!({"turn": {"state": "idle"}})), None);
    }
}
