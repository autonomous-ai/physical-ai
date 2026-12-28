//! Whether something has happened that somebody asked the lamp to wait for: "remind me to call the bank when I'm
//! back" (contract 0.433). A short question of its own to the stream's model, beside the steps, asked only while
//! something waits and only once the facts have changed ([`crate::stream::Stream`]). A step that was to judge it beside
//! all else told it too early in 8 to 17 of 80 moments ("they are here, so now"); asked alone, in 1 of 100, and at the
//! right one in 46 of 50 (Qwen, 27 Dec). What is due is said as a skill's own line is.
use crate::stream::ago;
use pai_bus::Bus;
use pai_bus::service::Client;
use pai_local_time::LocalTime;
use pai_mind::model::Ask;
use pai_msgs::WorldPerson;
use pai_msgs::memory_asked::TakeBack;
use pai_msgs::memory_page::One;
use serde_json::{Value, json};

/// What it is asked, WAITS being what it waits for.
const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/once.md");

/// One thing to be done once, when something happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Once {
    /// What takes it back once somebody heard it.
    pub back: TakeBack,
    /// Who asked it, and all of it in their words.
    pub what: String,
    /// What has to happen, who asked it and when, and whether it saw them all the time since: all the question is told of it.
    pub waits: String,
}

/// What of `each` waits for something, as `world` and the wall clock have it now. What is between the lamp and one of
/// them waits only while that one alone is there: the question's answer is said aloud.
pub fn waiting<'a>(
    each: impl Iterator<Item = &'a One>,
    world: &Value,
    zone: Option<&LocalTime>,
    now_unix_ms: Option<u64>,
) -> Vec<Once> {
    let people: Vec<WorldPerson> =
        serde_json::from_value(world["people"].clone()).unwrap_or_default();
    let there = pai_mind::remembered::alone_in_view(Some(world));
    let alone = |one: &One| one.person.is_some() && one.person == there;
    each.filter(|one| !one.secret || alone(one))
        .filter(|one| !matches!((one.until_unix_ms, now_unix_ms), (Some(until), Some(now)) if until <= now))
        .filter_map(|one| {
            let (when, id) = (one.when.as_ref()?, one.id?);
            let at = zone.map(|zone| pai_mind::time::dated(zone, one.at_unix_ms));
            let at = at.map_or_else(String::new, |at| format!(" at {at}"));
            let since_ms = now_unix_ms.and_then(|now| now.checked_sub(one.at_unix_ms));
            let long = since_ms.map_or_else(String::new, |ms| format!(", {}", ago(ms * 1_000)));
            let theirs = one.person.as_ref().map(|id| {
                let mut people = people.iter();
                people.find(|there| there.person.as_ref() == Some(id))
            });
            let since = match (theirs, since_ms) {
                (Some(None), _) => " You don't see them now.".to_owned(),
                (Some(Some(there)), Some(ms)) if u64::from(there.here_s) * 1_000 >= ms => {
                    " They have been here ever since.".to_owned()
                }
                (Some(Some(there)), _) => there.away_s.map_or_else(String::new, |away_s| {
                    let away = pai_mind::now::for_how_long(u64::from(away_s) * 1_000_000);
                    format!(" Since then you had not seen them for {away}, and see them again.")
                }),
                (None, Some(ms)) => unseen(&people, ms),
                (None, None) => String::new(),
            };
            Some(Once {
                back: TakeBack::of(one.person.as_deref(), id),
                what: format!("what {} asked you to do once, and now is when: \"{}\"", one.by, one.text),
                waits: format!("\"{when}\". Asked by {}{at}{long}.{since}", one.by),
            })
        })
        .collect()
}

/// The same of one whose face it doesn't know, who asked `since_ms` ago: it has nobody to look for, so whoever came into view since is all
/// there is to go by. With nothing said of it, any voice in the room was them, back 11 s later (the hour of 28 Dec).
fn unseen(people: &[WorldPerson], since_ms: u64) -> String {
    let here_ms = |one: &WorldPerson| u64::from(one.here_s) * 1_000;
    // Told in whole seconds, rounded down: who came in the very second they asked is no news, and whoever was there then
    // is never told as having come.
    let came = people
        .iter()
        .map(here_ms)
        .filter(|here| here + 1_000 <= since_ms)
        .min();
    let seen = match came {
        Some(here_ms) => format!("Somebody came into view {}", ago(here_ms * 1_000)),
        None if people.is_empty() => "You see nobody now".to_owned(),
        None => "Nobody has come into view since".to_owned(),
    };
    format!(" You don't know their face, so a voice alone can't tell you that it is them. {seen}.")
}

/// Has memory take `back` what somebody has heard now. Blocking.
pub fn take_back(services: &Bus, back: &TakeBack) -> Result<(), String> {
    let memory = &[crate::day::MEMORY];
    let mut client = Client::new_private_from(
        services,
        "memory/forget",
        "pai_msgs/Forget",
        "thought",
        memory,
    )
    .map_err(|error| error.to_string())?;
    // Its own for each ask: a server answers an id it knows with what it answered then.
    let call = format!("once-done-{}", pai_bus::monotonic_us());
    let reply = client.call(&call, &json!(back), crate::day::WAIT);
    reply.map(drop).map_err(|error| error.to_string())
}

/// The question of `waits`, with how things are in `moment`.
pub(crate) fn ask(waits: &[Once], moment: &str) -> Ask {
    let each = waits.iter().enumerate();
    let each = each.map(|(at, one)| format!("{}. {}", at + 1, one.waits));
    let each = each.collect::<Vec<_>>().join("\n");
    Ask {
        messages: vec![json!({"role": "user",
            "content": format!("{}\n\n{moment}", PROMPT.trim().replacen("WAITS", &each, 1))})],
        ..Ask::default()
    }
    // It says first what it goes by, for each of them.
    .of("whether what they wait for is so", 200 * waits.len() as u32)
}

/// Which of the `waits` things asked about have happened, by `answer`: the last word on each number counts, as the model
/// says first what it goes by.
pub(crate) fn happened(answer: &str, waits: usize) -> Vec<usize> {
    let mut said = vec![false; waits];
    let mut at = None;
    for line in answer.lines() {
        let line = line.to_lowercase();
        let words: Vec<_> = line
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        // "2 people are here: yes" answers for no number 2: a mark or nothing stands behind one that counts.
        let counts = |word: &&&str| {
            let behind = line.split_once(**word).map_or("", |(_, behind)| behind);
            !behind.starts_with(char::is_whitespace)
        };
        let number = words.first().filter(counts);
        let number = number.and_then(|word| word.parse::<usize>().ok());
        if let Some(number) = number {
            at = number.checked_sub(1);
        }
        let last = (0..words.len()).rev().find_map(|n| match words[n] {
            "yes" => Some(true),
            "yet" if n > 0 && words[n - 1] == "not" => Some(false),
            _ => None,
        });
        if let (Some(last), Some(said)) = (last, at.and_then(|at| said.get_mut(at))) {
            *said = last;
        }
    }
    let said = said.into_iter().enumerate();
    said.filter_map(|(at, yes)| yes.then_some(at)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-fedcba9876543210";
    const ASKED_MS: u64 = 1_798_294_200_000;
    const MINUTE_MS: u64 = 60_000;

    fn bank() -> One {
        One {
            by: "the person you live with".into(),
            person: Some(ANA.into()),
            text: "When I'm back: call the bank".into(),
            at_unix_ms: ASKED_MS,
            until_unix_ms: None,
            secret: false,
            when: Some("When I'm back".into()),
            id: Some(7),
        }
    }

    fn person(id: &str, here_s: u32, away_s: Option<u32>) -> Value {
        json!({"track": "t1", "person": id, "known": true, "near": true, "facing": true,
            "speaking": false, "here_s": here_s, "away_s": away_s})
    }

    fn told(one: One, people: Value) -> Vec<Once> {
        let zone = LocalTime::zone("UTC").unwrap();
        let world = json!({ "people": people });
        let now = Some(ASKED_MS + 45 * MINUTE_MS);
        waiting([&one].into_iter(), &world, Some(&zone), now)
    }

    /// Whether they were away since is a sum of three numbers, so the program does it: "in view for 55 min" and
    /// "asked at 15:25" were read as "they are back". It says what the lamp saw and no more: told that they had been
    /// "away for 10 s", which its eyes had only lost them for, it took them for back in 25 of 42, and so in 11.
    #[test]
    fn it_is_told_whether_it_saw_them_all_the_time_since_they_asked() {
        for (people, since) in [
            (json!([person(ANA, 55 * 60, Some(600))]), "ever since."),
            (
                json!([person(ANA, 4, Some(42 * 60))]),
                "for 42 min, and see them again.",
            ),
            (json!([person(BEN, 4, None)]), "don't see them now."),
            (json!([]), "don't see them now."),
        ] {
            let told = told(bank(), people);
            assert!(told[0].waits.ends_with(since), "{}", told[0].waits);
            assert!(
                told[0]
                    .waits
                    .starts_with("\"When I'm back\". Asked by the person you live with at "),
                "{}",
                told[0].waits
            );
            assert!(told[0].what.contains("call the bank"), "{}", told[0].what);
            assert_eq!(told[0].back, TakeBack::of(Some(ANA), 7));
        }
    }

    /// Nobody was seen asking, so there is nobody to be away. It is told who came into view since, and that a voice says
    /// nothing of who it is: told nothing, a radio's or another lamp's next words were them, back.
    #[test]
    fn of_one_it_did_not_see_ask_it_is_told_who_came_into_view_since() {
        let room = One {
            person: None,
            by: "somebody you couldn't tell".into(),
            ..bank()
        };
        // There 11.75 s and asked 11.5 s ago, told as 11 s: they were there.
        let moment = WorldPerson {
            here_s: 11,
            ..serde_json::from_value(person(BEN, 11, None)).unwrap()
        };
        assert!(
            unseen(std::slice::from_ref(&moment), 11_500)
                .ends_with("Nobody has come into view since.")
        );
        assert!(unseen(&[moment], 12_000).ends_with("Somebody came into view 11 s ago."));
        for (people, seen) in [
            (json!([]), "You see nobody now."),
            (
                json!([person(BEN, 55 * 60, None)]),
                "Nobody has come into view since.",
            ),
            (
                json!([person(BEN, 4, None)]),
                "Somebody came into view 4 s ago.",
            ),
            (
                json!([person(BEN, 55 * 60, None), person(ANA, 90, None)]),
                "Somebody came into view 1 min ago.",
            ),
        ] {
            let told = told(room.clone(), people);
            let waits = &told[0].waits;
            assert!(waits.contains("You don't know their face"), "{waits}");
            assert!(waits.ends_with(seen), "{waits}");
        }
    }

    #[test]
    fn a_wish_that_waits_for_nothing_is_none_and_a_secret_waits_for_them_alone() {
        let plain = One {
            when: None,
            id: None,
            ..bank()
        };
        assert!(told(plain, json!([])).is_empty());
        let secret = One {
            secret: true,
            ..bank()
        };
        let (ana, ben) = (person(ANA, 4, None), person(BEN, 4, None));
        assert_eq!(told(secret.clone(), json!([ana])).len(), 1);
        for people in [json!([ana, ben]), json!([ben]), json!([])] {
            assert!(told(secret.clone(), people).is_empty());
        }
        let over = One {
            until_unix_ms: Some(ASKED_MS + MINUTE_MS),
            ..bank()
        };
        assert!(told(over, json!([ana])).is_empty());
    }

    #[test]
    fn the_last_word_on_each_number_counts() {
        for (answer, yes) in [
            ("1: Mai being back, she came in 4 s ago: yes", vec![0]),
            (
                "**1.** Mum, somebody else came: not yet\n2. the music, it stopped — \"yes\"",
                vec![1],
            ),
            (
                "1: rain, I hear it, yes\nWait, that was the tap: not yet",
                vec![],
            ),
            ("1: not yet\n2: yes.\n3: yes\n9: yes", vec![1, 2]),
            ("1: everybody, 2 of them:\n2 people are here: yes", vec![0]),
            ("yes", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(happened(answer, 3), yes, "{answer}");
        }
    }
}
