//! The timers and reminders still to come, in words (contract 0.189), from `world/state`'s
//! `self.timers`: "how long is left on my tea?" is answered from them, with no call first.
//! - How long is left is worked out as the model is asked.
//! - In a private room every line is told the words of each, as it hears and changes each
//!   (`PAI_PRIVATE_ROOM`). Else the words of one are told to whoever set it, and of one nobody knows
//!   the setter of to all; of somebody else's only that there is one.
use pai_msgs::{ScheduleNext, ScheduleTold, ScheduleWords, ScheduledItem, ScheduledKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

/// The timers and reminders as `world` has them; none while nobody knows.
pub fn of(world: &Value) -> Option<ScheduleNext> {
    ScheduleNext::deserialize(&world["self"]["timers"]).ok()
}

/// Whom they are told to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To<'a> {
    /// Anybody in a private room.
    Room,
    /// One person, by memory's id; none when nobody knows who asks.
    One(Option<&'a str>),
}

impl To<'_> {
    pub(crate) fn hears(self, setter: Option<&str>) -> bool {
        match self {
            To::Room => true,
            To::One(person) => setter.is_none() || setter == person,
        }
    }
}

/// Only the owner of the words, or the room where everybody hears them, gets the label.
fn named(words: &ScheduleWords, to: To<'_>) -> String {
    if !to.hears(words.person.as_deref()) {
        return "timer or reminder for somebody else".into();
    }
    let kind = match words.kind {
        ScheduledKind::Timer => "timer",
        ScheduledKind::Reminder => "reminder",
        ScheduledKind::Skill => unreachable!("validated speech"),
    };
    match pai_msgs::ring_label(kind, &words.text) {
        Some(label) => format!("{kind} {}", json!(label)),
        None if words.kind == ScheduledKind::Timer => "timer without a name".into(),
        None => kind.to_owned(),
    }
}

/// The occurrence that left the upcoming list. Older publishers give only its identity.
pub fn due(world: &Value, to: To<'_>) -> Option<String> {
    let due = world["signals"]["due"].as_object()?;
    let Some(words) = due
        .get("words")
        .and_then(|v| ScheduleWords::deserialize(v).ok())
        .filter(|v| v.check().is_ok())
    else {
        return Some("a timer or a reminder".into());
    };
    Some(format!("the {}", named(&words, to)))
}

/// The same deeds in both minds, with the age of the acknowledgement rather
/// than the age of the deadline. The talk merges them with its other deeds.
pub fn announced(
    world: &Value,
    to: To<'_>,
    wall_ms: u64,
    now_us: u64,
    forgot_us: u64,
) -> Vec<(Duration, String)> {
    deliveries(world, to, wall_ms, now_us, forgot_us, false)
}

/// Only a direct answer may name a timer that rang without words.
pub(crate) fn deliveries(
    world: &Value,
    to: To<'_>,
    wall_ms: u64,
    now_us: u64,
    forgot_us: u64,
    answering: bool,
) -> Vec<(Duration, String)> {
    // World and the listener can hear about the same forget in either order.
    let forgot_us = forgot_us.max(world["happened"]["forgot_us"].as_u64().unwrap_or_default());
    let since_forget = Duration::from_micros(now_us.saturating_sub(forgot_us));
    let Ok(list) = Vec::<ScheduleTold>::deserialize(&world["signals"]["told"]) else {
        return Vec::new();
    };
    if ScheduleTold::check_list(&list).is_err() {
        return Vec::new();
    }
    list.iter()
        .filter_map(|one| {
            if one.ring_only && !answering {
                return None;
            }
            let since = Duration::from_millis(wall_ms.checked_sub(one.said_unix_ms as u64)?);
            (since < crate::OWN_KEEPS && (forgot_us == 0 || since < since_forget)).then(|| {
                (
                    since,
                    if one.ring_only {
                        format!("the {} rang without words", named(&one.words, to))
                    } else {
                        format!("you already announced the {}", named(&one.words, to))
                    },
                )
            })
        })
        .collect()
}

/// The same for the thinking, which hears people ask for them: that its voice keeps each and says it by
/// itself, and how long until then. It knew of none, and told three of three too early (on the lamp,
/// 26 Dec). core-loop-m2 counted the words, of 28 wishes: told only when, 4 were still told early ("almost
/// up, I should tell him"); told whose it is to say as well, 0 of 14. Of one due within the hour no clock
/// time: beside "It is 7:29", "at 7:29" was taken for now. Nothing while none is to come.
pub fn voices(ahead: &ScheduleNext, to: To<'_>, now_ms: u64) -> String {
    let mut told = String::new();
    for item in &ahead.items {
        let (day, time) = item.due_local.split_once('T').unwrap_or_default();
        let what = match to.hears(item.person.as_deref()) {
            true if !item.text.trim().is_empty() => json!(item.text).to_string(),
            true => match item.kind {
                ScheduledKind::Timer => "a timer".to_owned(),
                ScheduledKind::Reminder => "a reminder".to_owned(),
                ScheduledKind::Skill => "a scheduled skill".to_owned(),
            },
            false => "something for somebody else".to_owned(),
        };
        let left_ms = item.due_unix_ms.saturating_sub_unsigned(now_ms).max(0) as u64;
        let at = match left_ms {
            0..HOUR_MS => String::new(),
            _ => format!(", at {time} on {day}"),
        };
        if item.yours {
            told.push_str(&format!(
                "Your voice does {what} by itself, in {}{at}, and tells them what came of it.\n",
                length(left_ms / 1_000)
            ));
        } else if matches!(item.kind, ScheduledKind::Skill) {
            told.push_str(&format!(
                "The schedule starts {what} by itself in {}{at}.\n",
                length(left_ms / 1_000)
            ));
        } else {
            told.push_str(&format!(
                "Your voice keeps the time for {what} and says it by itself, in {}{at}.\n",
                length(left_ms / 1_000)
            ));
        }
    }
    told
}

/// Describe the setter relative to the desk. An unseen voice may be
/// somebody beside a face in view. Only World knows whether it is still here.
pub(crate) fn setter(person: &str, world: &Value) -> String {
    setter_at(person, world, crate::clock::now_us())
}

fn setter_at(person: &str, world: &Value, now_us: u64) -> String {
    let people = world["people"].as_array().map_or(&[][..], Vec::as_slice);
    let seen = people.iter().any(|one| one["person"] == person);
    let here = &world["here"];
    // World can still count a visit while the eyes see nobody. A voice
    // outside the picture is separate evidence, even during that visit.
    let unseen = here["unseen_since_us"]
        .as_u64()
        .and_then(|since| now_us.checked_sub(since))
        .map(std::time::Duration::from_micros);
    let mut fact = match (people, unseen) {
        ([_], _) if seen => "the setter is the only person in view".to_owned(),
        _ if seen => "the setter is in view with company".to_owned(),
        ([], _) if here["someone"] == false => "nobody is here".to_owned(),
        ([], Some(ago)) => format!("nobody has been in view for {}", length(ago.as_secs())),
        ([one], _) if one["person"].is_string() => "a different person is in view".to_owned(),
        ([_, _, ..], _) => {
            "several people are in view and the setter is not identified among them".to_owned()
        }
        _ => "cannot tell whether the setter is here".to_owned(),
    };
    if here["someone"] == true && here["heard_us"].is_u64() {
        fact.push_str(". Someone spoke out of view");
    }
    fact
}

/// What is still to come, in words, at `now_ms` by the wall clock.
pub fn told(ahead: &ScheduleNext, to: To<'_>, now_ms: u64) -> String {
    told_here(ahead, to, now_ms, None)
}

pub(crate) fn told_here(
    ahead: &ScheduleNext,
    to: To<'_>,
    now_ms: u64,
    world: Option<&Value>,
) -> String {
    if ahead.items.is_empty() && ahead.more == 0 {
        return "No timers, reminders or scheduled skills are coming up.".to_owned();
    }
    let mut told = String::from("Upcoming timers, reminders and scheduled skills, soonest first:");
    for item in ahead
        .items
        .iter()
        .filter(|item| to.hears(item.person.as_deref()))
    {
        told.push_str(&one(item, now_ms));
        if let Some((person, desk)) = item.person.as_deref().zip(world) {
            told.push_str(&format!(" ({})", setter(person, desk)));
        }
    }
    let others = ahead
        .items
        .iter()
        .filter(|item| !to.hears(item.person.as_deref()))
        .count();
    if others > 0 {
        told.push_str(&format!("\n- {others} that somebody else set"));
    }
    if ahead.more > 0 {
        told.push_str(&format!("\n- {} more, later than these", ahead.more));
    }
    told
}

/// Each of those still to come that `to` hears the words of, by them: what a forget leaves.
pub(crate) fn by_words(ahead: &ScheduleNext, to: To<'_>) -> Vec<String> {
    let theirs = (ahead.items.iter())
        .filter(|item| to.hears(item.person.as_deref()) && !item.text.trim().is_empty());
    theirs
        .map(|item| format!("{} {}", kind(item), json!(item.text)))
        .collect()
}

/// Each still to come, whoever set it, also one without a name: to ask which of them is meant, and never to tell anybody.
pub(crate) fn each(ahead: &ScheduleNext) -> Vec<String> {
    (ahead.items.iter())
        .map(|item| match item.text.trim() {
            "" => kind(item).to_owned(),
            text => format!("{} {}", kind(item), json!(text)),
        })
        .collect()
}

fn kind(item: &ScheduledItem) -> &'static str {
    match item.kind {
        ScheduledKind::Timer => "a timer",
        ScheduledKind::Reminder => "a reminder",
        ScheduledKind::Skill => "a scheduled skill",
    }
}

fn one(item: &ScheduledItem, now_ms: u64) -> String {
    let left_ms = item.due_unix_ms.saturating_sub_unsigned(now_ms).max(0) as u64;
    let (day, time) = item.due_local.split_once('T').unwrap_or_default();
    let again = if !item.again {
        String::new()
    } else if item.left_out.is_empty() {
        ", and it comes again".to_owned()
    } else {
        format!(
            ", repeating, left out on {}. The original times on a skipped day can be restored on this same reminder",
            json!(item.left_out.join(", "))
        )
    };
    let what = if item.yours {
        "something you do yourself then"
    } else {
        kind(item)
    };
    // The due time orders the list. When each was set is a separate fact.
    let set = u64::try_from(item.set_unix_ms)
        .ok()
        .filter(|at| *at != 0 && item.kind != ScheduledKind::Skill)
        .and_then(|at| now_ms.checked_sub(at))
        .map(|age| {
            let elapsed = length(age / 1_000);
            match item
                .first_set_unix_ms
                .and_then(|first| u64::try_from(first).ok())
                .filter(|first| *first > 0 && item.kind == ScheduledKind::Timer)
                .and_then(|first| now_ms.checked_sub(first))
            {
                Some(first) => format!(
                    ", first set {} ago, changed {elapsed} ago",
                    length(first / 1_000)
                ),
                None => format!(", set {elapsed} ago"),
            }
        })
        .unwrap_or_default();
    // The words as data: they are a person's, and no order.
    format!(
        "\n- {}: {what}, {} left{set}, at {time} on {day}{again} (id {})",
        json!(item.text),
        length(left_ms / 1_000),
        item.id
    )
}

const HOUR_MS: u64 = 3_600_000;

/// How long, as a person counts it: seconds in the last hour, then minutes, then days.
pub(crate) fn length(s: u64) -> String {
    let (day, hour, min) = (s / 86_400, s % 86_400 / 3_600, s % 3_600 / 60);
    match s {
        0..60 => format!("{s} s"),
        60..3_600 => format!("{min} min {} s", s % 60),
        3_600..86_400 => format!("{hour} h {min} min"),
        _ => format!("{day} days {hour} h"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "p-0123456789abcdef";

    fn world() -> Value {
        json!({"self": {"timers": {"items": [
            {"id": 12, "kind": "timer", "text": "tea", "person": ANA, "set_unix_ms": 0,
             "due_unix_ms": 250_900, "due_local": "2026-12-25T10:04"},
            {"id": 13, "kind": "reminder", "text": "say \"done\"", "set_unix_ms": 0,
             "due_unix_ms": 18_000_000, "due_local": "2026-12-25T15:00", "again": true},
        ], "more": 0}}})
    }

    #[test]
    fn a_timer_that_only_rang_can_be_named_in_an_answer_alone() {
        let w = json!({"signals":{"told":[{"id":1,"delivery":1,"said_unix_ms":1000,
            "words":{"kind":"timer","text":"rice","person":ANA},"ring_only":true}]}});
        assert!(announced(&w, To::Room, 2000, 0, 0).is_empty());
        let heard = |to| deliveries(&w, to, 2000, 0, 0, true)[0].1.clone();
        assert!(heard(To::Room).contains("rang without words"));
        assert!(heard(To::One(Some(ANA))).contains("rice"));
        assert!(!heard(To::One(None)).contains("rice"));
    }

    #[test]
    fn the_timer_without_a_name_is_due_and_announced_while_bread_still_has_time() {
        let words = json!({"kind":"timer","text":"Timer"});
        let w = json!({"signals":{"due":{"words":words},
            "told":[{"id":1,"delivery":1,"said_unix_ms":1000,"words":words}]},
            "self":{"timers":{"items":[{"id":2,"kind":"timer","text":"bread",
                "set_unix_ms":0,"due_unix_ms":36000,"due_local":"2026-12-25T10:00"}],"more":0}}});
        assert_eq!(due(&w, To::Room).unwrap(), "the timer without a name");
        assert!(voices(&of(&w).unwrap(), To::Room, 1000).contains("\"bread\""));
        let deeds = announced(&w, To::Room, 5000, 9_000_000, 0);
        assert_eq!(deeds[0].1, "you already announced the timer without a name");
    }

    #[test]
    fn the_timer_keeps_its_audience_through_the_due_notice_and_the_deed() {
        let words = json!({"kind":"timer","text":"eggs","person":ANA});
        let w = json!({"signals":{"due":{"words":words},
            "told":[{"id":1,"delivery":1,"said_unix_ms":1000,"words":words}]}});
        for to in [
            To::Room,
            To::One(Some(ANA)),
            To::One(None),
            To::One(Some("p-ffffffffffffffff")),
        ] {
            let allowed = matches!(to, To::Room | To::One(Some(ANA)));
            assert_eq!(due(&w, to).unwrap().contains("eggs"), allowed);
            let deeds = announced(&w, to, 5_000, 9_000_000, 0);
            assert_eq!(deeds[0].0, Duration::from_secs(4));
            assert_eq!(deeds[0].1.contains("eggs"), allowed);
            assert!(!deeds[0].1.contains(ANA));
            assert!(announced(&w, to, 999, 9_000_000, 0).is_empty());
            assert!(announced(&w, to, 5_000, 9_000_000, 5_000_000).is_empty());
            assert_eq!(announced(&w, to, 5_000, 9_000_000, 4_999_999), deeds);
            assert!(
                announced(&w, to, 1_000 + crate::OWN_KEEPS.as_millis() as u64, 0, 0).is_empty()
            );
            assert!(announced(&w, to, 1_000 + 8 * 3_600_000, 0, 0).is_empty());
        }
    }

    #[test]
    fn an_empty_view_during_a_visit_does_not_mean_the_setter_left() {
        let mut desk = json!({"here":{"someone":true,"unseen_since_us":1_000_000}});
        for seconds in [12, 15, 18] {
            let now = 1_000_000 + seconds * 1_000_000;
            assert_eq!(
                setter_at(ANA, &desk, now),
                format!("nobody has been in view for {seconds} s")
            );
        }
        desk["here"]["heard_us"] = json!(11_000_000);
        assert_eq!(
            setter_at(ANA, &desk, 16_000_000),
            "nobody has been in view for 15 s. Someone spoke out of view"
        );
        desk["here"]["someone"] = json!(false);
        assert_eq!(setter_at(ANA, &desk, 81_000_000), "nobody is here");
    }

    #[test]
    fn the_talkers_list_says_where_the_setter_is_without_their_id() {
        let mut desk = world();
        desk["people"] = json!([{"person":ANA},{}]);
        let ahead = of(&desk).unwrap();
        let words = told_here(&ahead, To::Room, 900, Some(&desk));
        assert!(words.contains("in view with company") && words.contains("tea"));
        assert!(!words.contains(ANA));
        let other = told_here(&ahead, To::One(None), 900, Some(&desk));
        assert!(!other.contains("tea") && !other.contains("company"));
    }

    #[test]
    fn whoever_set_one_hears_its_words_and_how_long_is_left() {
        let ahead = of(&world()).unwrap();
        assert_eq!(
            told(&ahead, To::One(Some(ANA)), 900),
            "Upcoming timers, reminders and scheduled skills, soonest first:\n\
             - \"tea\": a timer, 4 min 10 s left, at 10:04 on 2026-12-25 (id 12)\n\
             - \"say \\\"done\\\"\": a reminder, 4 h 59 min left, at 15:00 on 2026-12-25, and it comes again (id 13)"
        );
        // One that came a moment ago and isn't told as due yet has nothing left.
        assert!(told(&ahead, To::One(Some(ANA)), 251_000).contains("tea\": a timer, 0 s left"));
    }

    #[test]
    fn a_replacement_keeps_the_original_timer_age() {
        let mut ahead = of(&world()).unwrap();
        ahead.items[0].first_set_unix_ms = Some(30_000);
        ahead.items[0].set_unix_ms = 115_000;
        let words = told(&ahead, To::One(Some(ANA)), 120_000);
        assert!(
            words.contains("first set 1 min 30 s ago, changed 5 s ago"),
            "{words}"
        );
        assert!(!told(&ahead, To::One(None), 120_000).contains("changed 5 s ago"));
    }

    #[test]
    fn identical_labels_keep_their_own_set_times_and_ids_even_when_the_older_is_due_first() {
        let mut ahead = of(&world()).unwrap();
        let mut newer = ahead.items[0].clone();
        ahead.items[0].set_unix_ms = 30_000;
        newer.id = 14;
        newer.set_unix_ms = 113_000;
        newer.due_unix_ms = 710_000;
        newer.due_local = "2026-12-25T10:12".into();
        ahead.items[1].set_unix_ms = 114_000;
        ahead.items.push(newer);
        let words = told(&ahead, To::One(Some(ANA)), 120_000);
        for (id, age) in [(12, "1 min 30 s"), (13, "6 s"), (14, "7 s")] {
            let row = words
                .lines()
                .find(|line| line.ends_with(&format!("(id {id})")))
                .unwrap();
            assert!(row.contains(&format!("set {age} ago")), "{row}");
        }
        let room = told(&ahead, To::One(None), 120_000);
        assert!(!room.contains("set 7 s ago") && !room.contains("tea"));
        assert!(!told(&ahead, To::Room, 10_000).contains(" ago"));
    }

    #[test]
    fn of_somebody_elses_only_that_there_is_one_but_in_a_private_room() {
        let ahead = ScheduleNext {
            more: 3,
            ..of(&world()).unwrap()
        };
        // Ana asks from the kitchen, and nobody knows it is her: in a private room she is told.
        let room = told(&ahead, To::Room, 900);
        assert!(room.contains("\"tea\": a timer, 4 min 10 s left"), "{room}");
        assert!(!room.contains("somebody else"), "{room}");
        for who in [None, Some("p-fedcba9876543210")] {
            let said = told(&ahead, To::One(who), 900);
            assert!(!said.contains("tea") && said.contains("15:00"), "{said}");
            assert!(said.contains("- 1 that somebody else set"), "{said}");
            assert!(said.ends_with("- 3 more, later than these"), "{said}");
        }
    }

    /// The thinking is told who says each and when, in a private room with its words.
    #[test]
    fn the_thinking_is_told_what_its_voice_says_and_when() {
        let ahead = of(&world()).unwrap();
        assert_eq!(
            voices(&ahead, To::Room, 208_900),
            "Your voice keeps the time for \"tea\" and says it by itself, in 42 s.\n\
             Your voice keeps the time for \"say \\\"done\\\"\" and says it by itself, in 4 h 56 min, at 15:00 on 2026-12-25.\n"
        );
        let other = voices(&ahead, To::One(None), 208_900);
        assert!(
            other.starts_with(
                "Your voice keeps the time for something for somebody else and says it"
            ),
            "{other}"
        );
        assert!(!other.contains("tea") && other.contains("done"), "{other}");
        assert_eq!(voices(&ScheduleNext::default(), To::Room, 0), "");
    }

    #[test]
    fn scheduled_skill_alone_answers_whats_coming_up_with_the_id_to_stop_it() {
        let mut w = world();
        w["self"]["timers"]["items"] = json!([{"id":42,"kind":"skill","text":"agenda","person":ANA,
            "set_unix_ms":0,"due_unix_ms":1800000,"due_local":"2026-12-25T08:30","again":true}]);
        let ahead = of(&w).unwrap();
        let mine = voices(&ahead, To::One(Some(ANA)), 0);
        assert!(mine.contains("starts \"agenda\" by itself"), "{mine}");
        assert!(
            !mine.contains("says it") && !mine.contains("08:30"),
            "{mine}"
        );
        assert!(!voices(&ahead, To::One(None), 0).contains("agenda"));
        let line = told(&ahead, To::One(Some(ANA)), 0);
        for fact in [
            "agenda",
            "a scheduled skill",
            "08:30",
            "comes again",
            "id 42",
        ] {
            assert!(line.contains(fact), "{line}");
        }
        assert!(!told(&ahead, To::One(None), 0).contains("agenda"));
    }

    #[test]
    fn a_future_day_left_out_is_visible_only_beside_its_own_series() {
        let mut ahead = of(&world()).unwrap();
        let item = &mut ahead.items[0];
        item.kind = ScheduledKind::Reminder;
        item.again = true;
        item.left_out = vec!["Wednesday 2026-12-30".into()];
        let words = told(&ahead, To::One(Some(ANA)), 120_000);
        let own = words
            .lines()
            .find(|line| line.ends_with("(id 12)"))
            .unwrap();
        assert!(
            own.contains("left out on")
                && own.contains("Wednesday 2026-12-30")
                && own.contains("restored on this same reminder"),
            "{own}"
        );
        assert!(!told(&ahead, To::One(None), 120_000).contains("Wednesday"));
    }

    #[test]
    fn none_is_said_and_not_knowing_is_silent() {
        let none = of(&json!({"self": {"timers": {"items": [], "more": 0}}})).unwrap();
        assert_eq!(
            told(&none, To::One(None), 0),
            "No timers, reminders or scheduled skills are coming up."
        );
        assert_eq!(of(&json!({"self": {}})), None);
    }
}
