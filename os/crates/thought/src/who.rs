//! Who is with the lamp, as each moment tells it (contract 0.245): whether it knows them, how long
//! they have been here, how long it had not seen them before that, and what it remembers of them.
//! Facts alone: whether to say hello, and what to ask, is the model's.
//!
//! - **Their name,** when memory has it, and whether they are the one it lives with: both minds are
//!   told the same facts (the PM's 8070432540 on #12964).
//! - **What it remembers of somebody** is told only while they are alone in view, as the talk has it
//!   (contract 0.239): with somebody else there, only who came and how long they had been away.
//! - **Read anew for every moment** from `memory/people/<person>`, and none of it is kept here, so a
//!   forget holds from the very next step.
use crate::stream::time_told;
use pai_local_time::LocalTime;
use pai_msgs::{MemoryOfPerson, WorldPerson};
use serde_json::Value;

/// The time now and the lamp's zone, for the times of what was said.
pub type Clock<'a> = (u64, &'a LocalTime);

/// `us` in words, in days once it is two of them.
fn for_how_long(us: u64) -> String {
    match us / 86_400_000_000 {
        0 | 1 => pai_mind::now::for_how_long(us),
        days => format!("{days} days"),
    }
}

/// A line for each person in view in `world`, the nearest first. `remembered` reads what memory has
/// of one, by memory's id.
pub fn told(
    world: &Value,
    clock: Option<Clock>,
    remembered: impl Fn(&str) -> Option<MemoryOfPerson>,
) -> Vec<String> {
    let people: Vec<WorldPerson> =
        serde_json::from_value(world["people"].clone()).unwrap_or_default();
    let alone = people.len() == 1;
    people
        .iter()
        .map(|one| {
            let of = one.person.as_deref().and_then(&remembered);
            line(one, of.as_ref(), alone, clock)
        })
        .collect()
}

fn line(
    one: &WorldPerson,
    of: Option<&MemoryOfPerson>,
    alone: bool,
    clock: Option<Clock>,
) -> String {
    let name = of.and_then(|of| of.name.as_deref()).map(str::trim);
    let name = name.filter(|name| !name.is_empty());
    let known = if of.is_some_and(|of| of.owner) {
        "the person you live with"
    } else if one.person.is_some() || one.known {
        "somebody you know"
    } else {
        "somebody whose face you have not recognised"
    };
    let who = name.map_or_else(|| known.to_owned(), |name| format!("{name}, {known}"));
    let here = for_how_long(u64::from(one.here_s) * 1_000_000);
    let mut text = format!("In view ({}): {who}, for {here}.", one.track);
    if let Some(away) = one.away_s {
        let away = for_how_long(u64::from(away) * 1_000_000);
        text.push_str(&format!(" Before that you had not seen them for {away}."));
    }
    let Some(of) = of.filter(|_| alone) else {
        return text;
    };
    // The page of the one it lives with is in the opening already.
    if !of.owner && !of.about.trim().is_empty() {
        text.push_str(&format!("\nWhat you know of them:\n{}", of.about.trim()));
    }
    if let Some((now_ms, zone)) = clock {
        let came_ms = now_ms.saturating_sub(u64::from(one.here_s) * 1_000);
        // What was said since they came is among what has happened.
        let before: Vec<_> = (of.last.iter())
            .filter(|line| line.at_unix_ms < came_ms)
            .collect();
        if let Some(newest) = before.last() {
            let ago = for_how_long(now_ms.saturating_sub(newest.at_unix_ms) * 1_000);
            let at = time_told(newest.at_unix_ms, zone);
            text.push_str(&format!(
                "\nThe last you two talked, before they came now, was {ago} ago, at {at}:"
            ));
            for line in before {
                for (whose, words) in [("they", &line.heard), ("you", &line.said)] {
                    let words = words.trim().replace('"', "'").replace(['\n', '\r'], " ");
                    if !words.is_empty() {
                        text.push_str(&format!("\n  - {whose} said: \"{words}\""));
                    }
                }
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::LastLine;
    use serde_json::json;

    const ANA: &str = "p-0123456789abcdef";
    /// Friday 25 December 2026, 09:00 UTC.
    const NOW: u64 = 1_798_189_200_000;

    fn person(track: &str, id: Option<&str>, here_s: u32, away_s: Option<u32>) -> Value {
        json!({"track": track, "person": id, "known": id.is_some(), "near": true, "facing": true,
            "speaking": false, "here_s": here_s, "away_s": away_s})
    }

    fn remembered(owner: bool) -> MemoryOfPerson {
        MemoryOfPerson {
            name: Some("Ana".into()),
            owner,
            about: "- likes tea".into(),
            last: vec![
                LastLine {
                    at_unix_ms: NOW - 16 * 3_600_000,
                    heard: "I see the \"dentist\" tomorrow".into(),
                    said: "Good luck!".into(),
                },
                LastLine {
                    at_unix_ms: NOW - 2_000,
                    heard: "Hello".into(),
                    said: String::new(),
                },
            ],
            ..MemoryOfPerson::default()
        }
    }

    fn all(people: Value, owner: bool) -> Vec<String> {
        let zone = LocalTime::zone("UTC").unwrap();
        told(&json!({"people": people}), Some((NOW, &zone)), |id| {
            (id == ANA).then(|| remembered(owner))
        })
    }

    #[test]
    fn whoever_comes_back_is_told_by_name_with_how_long_and_what_was_said_last() {
        let back = all(json!([person("f1", Some(ANA), 4, Some(57_600))]), true);
        assert_eq!(
            back,
            [
                "In view (f1): Ana, the person you live with, for 4 s. Before that you had not seen them \
              for 16 h.\nThe last you two talked, before they came now, was 16 h ago, at 17:00 on \
              Thursday:\n  - they said: \"I see the 'dentist' tomorrow\"\n  - you said: \"Good \
              luck!\""
            ]
        );
        let other = all(json!([person("f1", Some(ANA), 4, None)]), false).remove(0);
        assert!(other.starts_with(
            "In view (f1): Ana, somebody you know, for 4 s.\nWhat you \
             know of them:\n- likes tea\n"
        ));
    }

    #[test]
    fn with_somebody_else_there_only_who_came_is_told_and_a_stranger_is_nobody_it_knows() {
        let two = json!([
            person("f1", Some(ANA), 4, Some(120)),
            person("f2", None, 60, None)
        ]);
        assert_eq!(
            all(two, false),
            [
                "In view (f1): Ana, somebody you know, for 4 s. Before \
                 that you had not seen them for 2 min.",
                "In view (f2): somebody whose face you have not recognised, for 1 min."
            ]
        );
        assert!(told(&json!({}), None, |_| None).is_empty());
    }
}
