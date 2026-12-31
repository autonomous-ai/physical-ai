//! What the lamp's own looks have found, for the talk: `found` in the world's `happened` (contract 0.584). What the thinking saw reaches the talk
//! once a thought is whole; the list has a find as soon as the look has.

use pai_msgs::{Happened, HappenedFind, WorldHappened};
use serde::Deserialize;
use serde_json::Value;

/// Before the finds. The list keeps the newest twelve for whoever asks minutes later, so all of them are told, also what a thought has taken in: what
/// it saw says what is there, and nothing of what went.
const FOUND: &str =
    "What your own quick looks found to be different from the look before, the oldest first:";

/// The finds the list has, each with when it was seen and how long it hadn't looked there; empty with none, and nothing from before `forgot_us`,
/// when memory last forgot: the list lets go of it a moment later. What somebody did there is told in a private room alone, as what they said is
/// ([`crate::lately`]): the list has it for hours, and who asks "what's new?" by then may be another.
pub(crate) fn note(
    world: Option<&Value>,
    now_us: u64,
    forgot_us: u64,
    private_room: bool,
) -> String {
    let list = world.and_then(|world| WorldHappened::deserialize(world.get("happened")?).ok());
    let mut finds: Vec<_> = (list.iter().flat_map(|list| &list.entries))
        .filter(|entry| entry.at_us > forgot_us)
        .filter_map(|entry| Some((entry, entry.found.as_ref()?)))
        .filter(|(_, find)| private_room || find.thing || find.who)
        .collect();
    // One it looked at twice comes into the list behind what a newer picture showed.
    finds.sort_by_key(|(entry, _)| entry.at_us);
    let told: String = (finds.into_iter())
        .map(|(entry, find)| in_words(entry, find, now_us))
        .collect();
    match told.is_empty() {
        true => told,
        false => format!("{FOUND}{told}"),
    }
}

fn in_words(entry: &Happened, find: &HappenedFind, now_us: u64) -> String {
    let since = std::time::Duration::from_micros(now_us.saturating_sub(entry.at_us));
    let before = crate::now::for_how_long(entry.at_us.saturating_sub(entry.since_us));
    let what = crate::lately::in_a_row(&find.what);
    let ago = crate::ago(since);
    let doubt = doubt(find);
    format!("\n- {ago}, where you had looked {before} before: \"{what}\"{doubt}")
}

/// What speaks against a find, as the thinking is told it: a look has dreamt of people in an empty room.
fn doubt(find: &HappenedFind) -> &'static str {
    if find.twice {
        ". Your eyes and ears hadn't noticed anybody, but you looked twice and saw them both times"
    } else if find.nobody_between {
        ". Nobody had been there in between, by your eyes and ears, so you may be wrong"
    } else if find.unseen {
        ". Your eyes saw nobody come or go, so you may be wrong about who is there"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    const S: u64 = 1_000_000;

    fn world(finds: &[(u64, Value)]) -> Value {
        let entries: Vec<Value> = (finds.iter().enumerate())
            .map(|(n, (at_s, found))| {
                json!({"n": n + 1, "kind": "found", "at_us": at_s * S, "since_us": (at_s - 30) * S, "found": found})
            })
            .collect();
        let list = json!({"n": entries.len(), "entries": entries});
        let read: pai_msgs::WorldHappened = serde_json::from_value(list.clone()).unwrap();
        read.check().unwrap();
        json!({"happened": list})
    }

    /// Each find with its time, the oldest first, in the look's own words on one line, with what speaks against it; none from before a forget.
    #[test]
    fn each_find_is_told_with_its_time_and_its_doubt() {
        let world = world(&[
            (40, json!({"what": "gone, the \"red\"\ncup", "thing": true})),
            (
                100,
                json!({"what": "new, a mouse", "thing": true, "nobody_between": true}),
            ),
            (
                120,
                json!({"what": "came, somebody", "who": true, "unseen": true}),
            ),
            (
                150,
                json!({"what": "came, somebody", "who": true, "unseen": true, "nobody_between": true, "twice": true}),
            ),
        ]);
        let told = super::note(Some(&world), 160 * S, 0, false);
        assert_eq!(
            told,
            "What your own quick looks found to be different from the look before, the oldest first:\
             \n- 2 min ago, where you had looked 30 s before: \"gone, the 'red' cup\"\
             \n- 1 min ago, where you had looked 30 s before: \"new, a mouse\". Nobody had been there in between, by your eyes and ears, so you may be wrong\
             \n- 40 s ago, where you had looked 30 s before: \"came, somebody\". Your eyes saw nobody come or go, so you may be wrong about who is there\
             \n- 10 s ago, where you had looked 30 s before: \"came, somebody\". Your eyes and ears hadn't noticed anybody, but you looked twice and saw them both times"
        );
        assert!(!super::note(Some(&world), 160 * S, 40 * S, false).contains("cup"));
        assert_eq!(super::note(Some(&world), 160 * S, 150 * S, false), "");
        assert_eq!(super::note(Some(&json!({})), 160 * S, 0, true), "");
        assert_eq!(super::note(None, 160 * S, 0, true), "");
    }

    /// What somebody did at the desk isn't told to whoever asks later, but for a private room; that they came is.
    #[test]
    fn what_somebody_did_there_is_told_in_a_private_room_alone() {
        let world = world(&[
            (40, json!({"what": "came, somebody", "who": true})),
            (50, json!({"what": "now eating at the desk"})),
        ]);
        let told = |private_room: bool| super::note(Some(&world), 60 * S, 0, private_room);
        assert!(told(true).contains("eating") && told(true).contains("came"));
        assert!(!told(false).contains("eating") && told(false).contains("came"));
    }
}
