//! When an installed skill's own file says it starts, as one plain sentence (contract 0.326). Its
//! trigger starts nothing any more, and `pai-thought` picks a skill by what it is for: so the
//! moment its author wrote as `[[trigger]]` is told to it in words, in the units the facts have.

use crate::{Skill, SkillKind, Test, Trigger, When};
use serde_json::Value;

/// When a skill is for, as it is told to whoever picks its moment.
pub enum Told {
    /// Its author's own line: `SKILL.md`'s `when`.
    Authors(String),
    /// Its triggers in words, for a file that says it nowhere else.
    Triggers(String),
}

/// When `skill` is for. Its author's `when` stands alone: the triggers said beside it made one moment
/// two, and the model weighed them without end. An installed one without it is told by its triggers.
/// None for one whose moment nobody picks ([`Skill::unpicked`]), and for a small act of the lamp's own
/// that says no `when`: the thinking does those by itself, by its acts, its light and its words.
pub fn told(skill: &Skill) -> Option<Told> {
    if skill.unpicked() {
        return None;
    }
    match &skill.when {
        // With a function of its own, `when` is about the call (#6218).
        Some(when) if skill.tool.is_none() => Some(Told::Authors(when.clone())),
        _ if skill.kind == SkillKind::Core => None,
        _ => said(skill).map(|moment| Told::Triggers(format!("{moment}."))),
    }
}

/// `skill`'s own moments as the beginning of a sentence ("When somebody comes back to the desk
/// after 5 min or more away"); none when it has no trigger.
pub fn said(skill: &Skill) -> Option<String> {
    let mut moments: Vec<String> = Vec::new();
    for moment in skill.triggers.iter().map(of) {
        if !moments.contains(&moment) {
            moments.push(moment);
        }
    }
    if moments.is_empty() {
        return None;
    }
    let mut text = format!("When {}", moments.join(", or when "));
    // The lamp never starts a skill over somebody's words: `voice/state` says nothing of the moment.
    let only: Vec<String> = skill
        .conditions
        .iter()
        .filter(|condition| condition.topic != "voice/state")
        .map(|condition| lasting(holds(&condition.topic, &condition.test), condition.for_us))
        .collect();
    if !only.is_empty() {
        text.push_str(&format!(", and only while {}", only.join(" and ")));
    }
    Some(text)
}

/// The time of a skill whose one moment is a time and nothing else ("every day at 22:00", as a skill
/// made by talking writes it): no judgment is asked, so `pai-schedule` keeps it and nobody picks it.
/// None with a second moment, a while instead of a time, or a condition.
/// In those cases such a moment keeps its meaning, told in words ([`said`]).
pub(crate) fn set_time(skill: &Skill) -> Option<pai_msgs::SkillTime> {
    let [trigger] = skill.triggers.as_slice() else {
        return None;
    };
    let plain = trigger.topic == crate::LOCAL_CLOCK_TOPIC
        && matches!(&trigger.test, Test::Equals(field, Value::Bool(true)) if field == "known")
        && matches!(trigger.when, When::Present)
        && (trigger.for_us, trigger.wait_us) == (0, 0)
        && !trigger.unless_heard
        && trigger.follows.is_none()
        && trigger.yields_to.is_none()
        && (skill.conditions.iter()).all(|condition| condition.topic == "voice/state");
    let time = trigger.during.filter(|_| plain)?.time()?;
    match &trigger.days {
        None => Some(pai_msgs::SkillTime::Daily { time }),
        Some(days) => days.at(time),
    }
}

fn of(trigger: &Trigger) -> String {
    let mut text = match trigger.when {
        When::Appears => begins(trigger),
        When::Present => lasting(holds(&trigger.topic, &trigger.test), trigger.for_us),
        When::Changes => format!("{} changes", plain(&trigger.topic)),
    };
    if let Some(rise) = &trigger.rise {
        text.push_str(&format!(
            " and has risen by {} within {}",
            rise.by,
            span(rise.within_us)
        ));
    }
    if let Some(window) = &trigger.during {
        let window = window.to_string();
        // "it is 22:00", but "comes to the desk at 22:00".
        let window = match trigger.topic == crate::LOCAL_CLOCK_TOPIC {
            true => window.trim_start_matches("at "),
            false => &window,
        };
        text.push_str(&format!(" {window}"));
    }
    if let Some(days) = &trigger.days {
        text.push_str(&format!(" on {days}"));
    }
    if trigger.once_per_day {
        text.push_str(", once a day");
    }
    if trigger.cooldown_us > 0 {
        text.push_str(&format!(", at most once in {}", span(trigger.cooldown_us)));
    }
    text
}

/// What has just come to hold.
fn begins(trigger: &Trigger) -> String {
    let away = |what: &str| match trigger.absent_for_us {
        0 => what.to_owned(),
        us => format!("{what} after {} or more away", span(us)),
    };
    match (trigger.topic.as_str(), &trigger.test) {
        ("room/presence", Test::Equals(field, Value::Bool(there))) if field == "someone" => {
            match there {
                true => away("somebody comes to the desk"),
                false => "somebody gets up and leaves the desk".to_owned(),
            }
        }
        ("humans/faces/tracked", Test::Faces(_)) => away("somebody comes into view"),
        ("humans/faces/tracked", Test::NoFaces) => "the last person goes out of view".to_owned(),
        (topic, test) => lasting(holds(topic, test), trigger.for_us),
    }
}

/// What holds.
fn holds(topic: &str, test: &Test) -> String {
    match (topic, test) {
        ("room/presence", Test::Equals(field, Value::Bool(there))) if field == "someone" => {
            match there {
                true => "somebody is at the desk".to_owned(),
                false => "nobody is at the desk".to_owned(),
            }
        }
        (crate::LOCAL_CLOCK_TOPIC, Test::Equals(field, Value::Bool(true))) if field == "known" => {
            "it is".to_owned()
        }
        ("humans/faces/tracked", Test::Faces(_)) => "somebody is in view".to_owned(),
        ("humans/faces/tracked", Test::NoFaces) => "nobody is in view".to_owned(),
        ("humans/faces/tracked", Test::FacesAtMost(most)) => {
            format!("at most {most} people are in view")
        }
        // A length of time is said as one, as the facts say it: a model reads 5400 as less than 1200.
        ("room/stood_up", Test::Above(field, seconds)) if field == "sitting_s" => {
            if *seconds < 1.0 {
                "somebody stands up".to_owned()
            } else {
                format!(
                    "somebody stands up after sitting for {} or more",
                    span((*seconds * 1e6) as u64)
                )
            }
        }
        // The facts tell the air by its feel, never by its number.
        ("air/state", Test::Above(field, _)) if field == "co2_ppm" => {
            "the air is stuffy".to_owned()
        }
        (topic, Test::Equals(field, value)) => {
            format!("{} says {field} is {}", plain(topic), word(value))
        }
        (topic, Test::NotEquals(field, value)) => {
            format!("{} says {field} is not {}", plain(topic), word(value))
        }
        (topic, Test::Above(field, line)) => {
            format!("{} says {field} is over {line}", plain(topic))
        }
        (topic, Test::Below(field, line)) => {
            format!("{} says {field} is under {line}", plain(topic))
        }
        (topic, Test::Number(field)) => format!("{} tells {field}", plain(topic)),
        (topic, Test::Faces(_) | Test::NoFaces | Test::FacesAtMost(_)) => {
            format!("{} says so", plain(topic))
        }
    }
}

fn lasting(what: String, for_us: u64) -> String {
    match for_us {
        0 => what,
        us => format!("{what}, for {} or more", span(us)),
    }
}

/// A topic's name as words: `controls/pet` is "controls pet".
fn plain(topic: &str) -> String {
    topic.replace(['/', '_'], " ")
}

fn word(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// A length of time as the world's facts say one: "45 s", "5 min", "1 h 30 min".
fn span(us: u64) -> String {
    let seconds = us / 1_000_000;
    let (hours, minutes) = (seconds / 3600, seconds % 3600 / 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds} s"),
        (0, _) => format!("{minutes} min"),
        (_, 0) => format!("{hours} h"),
        _ => format!("{hours} h {minutes} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    /// The guide's two skills that start themselves, as their files stand.
    #[test]
    fn a_guides_skill_says_its_own_moment() {
        let guide =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../sdk/guide/tutorials/skills");
        let of = |name: &str| said(&crate::load_with(&guide.join(name), false).unwrap());
        assert_eq!(
            of("back-at-desk").as_deref(),
            Some(
                "When somebody comes to the desk after 5 min or more away, at most once in 30 min"
            )
        );
        assert_eq!(
            of("goodnight").as_deref(),
            Some(
                "When somebody gets up and leaves the desk between 22:30 and 03:00, at most once in 1 h"
            )
        );
        // One somebody asks for has no moment of its own.
        assert_eq!(of("pep-talk"), None);
    }

    /// Lengths in the facts' units, the days, more than one moment, and a condition; the voice's
    /// own "resting" is left out.
    #[test]
    fn a_written_skill_says_its_own_moment() {
        let dir = std::env::temp_dir().join(format!("pai-skills-moment-{}", std::process::id()));
        let of = |name: &str, topics: &str, rules: &str| {
            let folder = dir.join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("SKILL.md"),
                format!(
                    "---\nname: {name}\ndescription: A slow blue wave of light.\n---\n\n# Wave\n"
                ),
            )
            .unwrap();
            fs::write(
                folder.join("skill.toml"),
                format!(
                    "version = \"1.0.0\"\n[permissions]\ntopics = [{topics}]\nlight = true\n{rules}\n\
                     [ask]\npolicy = \"Is now a good time?\"\n\
                     [[do]]\nlight = {{ colour = \"blue\", level = 2, for = \"20s\" }}\n"
                ),
            )
            .unwrap();
            said(&crate::load_with(&folder, false).unwrap()).unwrap()
        };
        assert_eq!(
            of(
                "blue-wave",
                "\"room/stood_up\"",
                "[[trigger]]\ntopic = \"room/stood_up\"\nfield = \"sitting_s\"\nabove = 5400"
            ),
            "When somebody stands up after sitting for 1 h 30 min or more"
        );
        assert_eq!(
            of(
                "open-up",
                "\"air/state\", \"voice/state\"",
                "[[trigger]]\ntopic = \"air/state\"\nfield = \"co2_ppm\"\nabove = 1200\nfor = \"5m\"\n\
                 [[while]]\ntopic = \"voice/state\"\nfield = \"state\"\nequals = \"resting\""
            ),
            "When the air is stuffy, for 5 min or more"
        );
        assert_eq!(
            of(
                "home-time",
                "\"room/presence\"",
                "[[trigger]]\ntopic = \"room/presence\"\nfield = \"someone\"\nequals = false\n\
                 when = \"appears\"\nduring = { from = \"17:00\", to = \"18:30\" }\ndays = [\"weekdays\"]"
            ),
            "When somebody gets up and leaves the desk between 17:00 and 18:30 on mon, tue, wed, thu, fri"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A lone time is a set time, on any combination of days, and then nobody picks its moment;
    /// a window, a condition or a second moment keeps its meaning.
    #[test]
    fn a_time_that_stands_alone_is_a_set_time() {
        use pai_msgs::SkillTime;
        let dir = std::env::temp_dir().join(format!("pai-skills-time-{}", std::process::id()));
        let of = |name: &str, rules: &str| {
            let folder = dir.join(name);
            fs::create_dir_all(&folder).unwrap();
            let front =
                format!("---\nname: {name}\ndescription: A slow blue wave.\n---\n\n# Wave\n");
            fs::write(folder.join("SKILL.md"), front).unwrap();
            let file = format!(
                "[permissions]\ntopics = [\"clock/local\", \"room/presence\", \"voice/state\"]\n\
                 light = true\n{rules}\n\
                 [[do]]\nlight = {{ colour = \"blue\", level = 2, for = \"20s\" }}\n"
            );
            fs::write(folder.join("skill.toml"), file).unwrap();
            let skill = crate::load_with(&folder, false).unwrap();
            assert_eq!(skill.unpicked(), skill.schedule.is_some(), "{name}");
            if name == "every-day" {
                assert_eq!(said(&skill).as_deref(), Some("When it is 22:00"));
            }
            skill.schedule
        };
        let clock = "[[trigger]]\ntopic = \"clock/local\"\nfield = \"known\"\nequals = true\n\
                     rearm = \"ends\"\n";
        let at = "during = { from = \"22:00\", to = \"22:01\" }\n";
        let ask = "[ask]\npolicy = \"nudge\"\n";
        let time = || "22:00".to_owned();
        assert_eq!(
            of("every-day", &format!("{clock}{at}{ask}")),
            Some(SkillTime::Daily { time: time() })
        );
        assert_eq!(
            of(
                "weekdays",
                &format!("{clock}{at}days = [\"weekdays\"]\n{ask}")
            ),
            Some(SkillTime::Weekdays { time: time() })
        );
        assert_eq!(
            of("fridays", &format!("{clock}{at}days = [\"fri\"]\n{ask}")),
            Some(SkillTime::Weekly {
                weekday: "friday".into(),
                time: time()
            })
        );
        assert_eq!(
            of(
                "written",
                "[schedule]\nkind = \"daily\"\ntime = \"22:00\"\n"
            ),
            Some(SkillTime::Daily { time: time() })
        );
        let pair = |a: &str, b: &str| {
            Some(SkillTime::Days {
                days: vec![a.to_owned(), b.to_owned()],
                time: time(),
            })
        };
        assert_eq!(
            of(
                "two-days",
                &format!("{clock}{at}days = [\"mon\", \"fri\"]\n{ask}")
            ),
            pair("monday", "friday")
        );
        assert_eq!(
            of("weekend", &format!("{clock}{at}days = \"weekend\"\n{ask}")),
            pair("saturday", "sunday")
        );
        assert_eq!(
            of(
                "written-days",
                "[schedule]\nkind = \"days\"\ntime = \"22:00\"\ndays = [\"monday\", \"friday\"]\n"
            ),
            pair("monday", "friday")
        );
        let there = "[[while]]\ntopic = \"room/presence\"\nfield = \"someone\"\nequals = true\n";
        for (name, rules) in [
            (
                "a-while",
                format!("{clock}during = {{ from = \"22:00\", to = \"23:00\" }}\n{ask}"),
            ),
            ("if-somebody-is-there", format!("{clock}{at}{there}{ask}")),
        ] {
            assert_eq!(of(name, &rules), None, "{name}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
