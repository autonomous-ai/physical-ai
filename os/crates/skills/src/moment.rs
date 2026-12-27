//! When an installed skill's own file says it starts, as one plain sentence (contract 0.326). Its
//! trigger starts nothing any more, and `pai-thought` picks a skill by what it is for: so the
//! moment its author wrote as `[[trigger]]` is told to it in words, in the units the facts have.

use crate::{Skill, SkillKind, Test, Trigger, When};
use pai_msgs::{SkillNeed, SkillStart};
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
        // What it does stands before it, and "when" is not a part of that.
        _ => said(skill).map(|moment| {
            Told::Triggers(format!("It starts w{}.", moment.trim_start_matches('W')))
        }),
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

/// The same moments as numbers, for whoever tells what is so now beside them. What no number says (a pat,
/// the lamp's name) stays in the words alone.
pub fn starts(skill: &Skill) -> Vec<SkillStart> {
    if !matches!(told(skill), Some(Told::Triggers(_))) {
        return Vec::new();
    }
    let mut only: Vec<Option<SkillNeed>> = Vec::new();
    for asks in &skill.conditions {
        // As in the words: the lamp never starts a skill over somebody's.
        if asks.topic != "voice/state" {
            only.push(need(&asks.topic, &asks.test, asks.for_us, 0));
        }
    }
    let mut starts: Vec<SkillStart> = Vec::new();
    for trigger in &skill.triggers {
        let mut needs = Vec::new();
        let level = trigger.when != When::Changes && trigger.rise.is_none();
        let mut once = level && (trigger.when == When::Appears || trigger.rearm);
        if !level {
            needs.push(None);
        } else if trigger.topic != crate::LOCAL_CLOCK_TOPIC {
            let (for_us, away_us) = (trigger.for_us, trigger.absent_for_us);
            let own = need(&trigger.topic, &trigger.test, for_us, away_us);
            // What no number says has no beginning to tell.
            once &= own.is_some();
            needs.push(own);
        } else {
            once &= trigger.during.is_some();
        }
        if let Some(window) = trigger.during {
            let (from, to) = window.minutes();
            let days = trigger.days.map(|days| days.each()).unwrap_or_default();
            needs.push(Some(SkillNeed::Clock { from, to, days }));
        }
        needs.extend(only.iter().cloned());
        let start = SkillStart {
            in_words: needs.contains(&None),
            needs: needs.into_iter().flatten().collect(),
            once,
            wait_s: (once && trigger.wait_us > 0).then(|| whole_s(trigger.wait_us)),
            between_s: (trigger.cooldown_us > 0).then(|| whole_s(trigger.cooldown_us)),
            once_a_day: trigger.once_per_day,
        };
        if !starts.contains(&start) {
            starts.push(start);
        }
    }
    // With no number at all there is nothing to hold against the facts.
    if starts.iter().all(|start| start.needs.is_empty()) {
        starts.clear();
    }
    starts
}

fn whole_s(us: u64) -> u32 {
    (us / 1_000_000).try_into().unwrap_or(u32::MAX)
}

fn need(topic: &str, test: &Test, for_us: u64, away_us: u64) -> Option<SkillNeed> {
    let for_s = whole_s(for_us);
    // Only a whole number: a line of 8.5 is told as it stands in the words.
    let whole = |line: f64| (line >= 0.0 && line.fract() == 0.0).then_some(line as u32);
    Some(match (topic, test) {
        ("room/presence", Test::NotEquals(field, Value::Bool(not))) => {
            let is = Test::Equals(field.clone(), Value::Bool(!not));
            return need(topic, &is, for_us, away_us);
        }
        ("room/presence", Test::Equals(field, Value::Bool(there))) if field == "someone" => {
            match there {
                true => SkillNeed::Here {
                    for_s,
                    away_s: whole_s(away_us),
                },
                false => SkillNeed::Gone { for_s },
            }
        }
        ("room/presence", Test::Above(field, seconds)) if field == "nobody_s" => SkillNeed::Gone {
            for_s: whole(*seconds)?.max(for_s),
        },
        ("humans/faces/tracked", Test::Faces(_)) => SkillNeed::Here {
            for_s,
            away_s: whole_s(away_us),
        },
        ("humans/faces/tracked", Test::NoFaces) => SkillNeed::OutOfView { for_s },
        ("room/stood_up", Test::Above(field, seconds)) if field == "sitting_s" => {
            SkillNeed::StoodUp {
                sat_s: whole(seconds.floor())?,
            }
        }
        (pai_msgs::SoundClasses::TOPIC, Test::Above(field, _)) if field == "scores.music" => {
            SkillNeed::Music { for_s }
        }
        (pai_msgs::AirState::TOPIC, Test::Above(field, line)) => match field.as_str() {
            "co2_ppm" => SkillNeed::Co2 {
                over: whole(*line)?,
                for_s,
            },
            "pm2_5" => SkillNeed::Dust {
                over: whole(*line)?,
                for_s,
            },
            _ => return None,
        },
        _ => return None,
    })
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

/// What a hand, a sound or the air is called in the facts beside the question: with the topic's name instead
/// ("controls pet says ended is true") a model had to guess that it is the pat it is told of. None for what they
/// don't tell.
fn felt_or_heard(topic: &str, test: &Test) -> Option<&'static str> {
    Some(match (topic, test) {
        (pai_msgs::HeadPet::TOPIC, Test::Equals(field, Value::Bool(true))) if field == "ended" => {
            "somebody has just stopped patting your head"
        }
        (pai_msgs::HeadPet::TOPIC, _) => "somebody pats your head",
        (pai_msgs::NameHeard::TOPIC, _) => "somebody says your name",
        (pai_msgs::TouchEvent::TOPIC, Test::Equals(field, on)) if field == "source" => {
            match on.as_str()? {
                "head" => "somebody touches your head",
                "strip" => "somebody touches the strip on your base",
                "primary" => "somebody presses the button on your base",
                _ => return None,
            }
        }
        (pai_msgs::TouchEvent::TOPIC, _) => "somebody touches you",
        (pai_msgs::ControlGesture::TOPIC, Test::Equals(field, on))
            if (field.as_str(), on.as_str()) == ("source", Some("headpad"))
                || (field.as_str(), on.as_str()) == ("gesture", Some("pet")) =>
        {
            "somebody touches your head"
        }
        (pai_msgs::ControlGesture::TOPIC, _) => "somebody presses the button on your base",
        (pai_msgs::SoundClasses::TOPIC, Test::Above(field, _)) => match field.as_str() {
            "scores.laughter" => "somebody laughs",
            "scores.music" => "music plays",
            "scores.speech" => "somebody talks",
            "scores.door" => "a door or a knock is heard",
            "scores.footsteps" => "steps are heard",
            _ => return None,
        },
        (pai_msgs::SoundClasses::TOPIC, Test::Below(field, _)) => match field.as_str() {
            "scores.laughter" => "nobody laughs",
            "scores.music" => "no music plays",
            "scores.speech" => "nobody talks",
            "scores.door" => "no door or knock is heard",
            "scores.footsteps" => "no steps are heard",
            _ => return None,
        },
        (pai_msgs::AirState::TOPIC, Test::Equals(field, value)) => {
            match (field.as_str(), value.as_str()?) {
                ("dust", "dusty") => "the air is dusty",
                ("dust", "not_elevated") => "the air isn't dusty",
                ("feel", "stuffy") => "the air is stuffy",
                ("feel", "very_stuffy") => "the air is very stuffy",
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// What a number of `air/state` measures, as the facts name it, and its unit.
fn in_the_air(field: &str) -> Option<(&'static str, &'static str)> {
    match field {
        "co2_ppm" => Some(("CO₂", "ppm")),
        "pm2_5" => Some(("PM2.5", "µg/m³")),
        _ => None,
    }
}

/// What holds.
fn holds(topic: &str, test: &Test) -> String {
    // "Is not true" of a yes or no is the other one.
    if let Test::NotEquals(field, Value::Bool(not)) = test {
        return holds(topic, &Test::Equals(field.clone(), Value::Bool(!not)));
    }
    if let Some(told) = felt_or_heard(topic, test) {
        return told.to_owned();
    }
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
        ("room/presence", Test::Above(field, seconds)) if field == "nobody_s" => {
            lasting("nobody is at the desk".to_owned(), (*seconds * 1e6) as u64)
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
        // The facts have the air's own numbers beside its feel, and where it turns stuffy or dusty is the sensor's word:
        // an author's 700 or 8 is neither.
        (pai_msgs::AirState::TOPIC, Test::Above(field, line)) if in_the_air(field).is_some() => {
            let (what, unit) = in_the_air(field).unwrap_or_default();
            format!("{what} is over {line} {unit}")
        }
        (pai_msgs::AirState::TOPIC, Test::Below(field, line)) if in_the_air(field).is_some() => {
            let (what, unit) = in_the_air(field).unwrap_or_default();
            format!("{what} is under {line} {unit}")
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

    /// The same two as numbers: what whoever picks the moment holds against the facts.
    #[test]
    fn a_guides_skill_gives_its_moment_in_numbers() {
        let guide =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../sdk/guide/tutorials/skills");
        let of = |name: &str| starts(&crate::load_with(&guide.join(name), false).unwrap());
        let here = SkillNeed::Here {
            for_s: 0,
            away_s: 300,
        };
        let back = SkillStart {
            needs: vec![here],
            in_words: false,
            once: true,
            wait_s: None,
            between_s: Some(1_800),
            once_a_day: false,
        };
        assert_eq!(of("back-at-desk"), [back]);
        let night = SkillNeed::Clock {
            from: 1_350,
            to: 180,
            days: Vec::new(),
        };
        let left = SkillStart {
            needs: vec![SkillNeed::Gone { for_s: 0 }, night],
            in_words: false,
            once: true,
            wait_s: None,
            between_s: Some(3_600),
            once_a_day: false,
        };
        assert_eq!(of("goodnight"), [left]);
        assert_eq!(of("pep-talk"), []);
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
            "When CO₂ is over 1200 ppm, for 5 min or more"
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

    /// What a public skill may start by is told as the facts tell it, and never by a topic's name.
    #[test]
    fn a_pat_a_laugh_and_dust_are_told_as_the_facts_tell_them() {
        let is = |field: &str, value: Value| Test::Equals(field.into(), value);
        let not = |field: &str, value: Value| Test::NotEquals(field.into(), value);
        for (topic, test, told) in [
            (
                "controls/pet",
                is("ended", false.into()),
                "somebody pats your head",
            ),
            (
                "controls/pet",
                Test::Above("swaps".into(), 3.0),
                "somebody pats your head",
            ),
            (
                "controls/touch",
                is("source", "head".into()),
                "somebody touches your head",
            ),
            (
                "controls/touch",
                is("gesture", "tap".into()),
                "somebody touches you",
            ),
            (
                "controls/gesture",
                is("gesture", "double_tap".into()),
                "somebody presses the button on your base",
            ),
            (
                "name/heard",
                Test::Above("score".into(), 0.9),
                "somebody says your name",
            ),
            (
                "ears/classes",
                Test::Above("scores.laughter".into(), 0.5),
                "somebody laughs",
            ),
            (
                "ears/classes",
                Test::Below("scores.music".into(), 0.2),
                "no music plays",
            ),
            (
                "air/state",
                Test::Above("pm2_5".into(), 8.0),
                "PM2.5 is over 8 µg/m³",
            ),
            (
                "controls/pet",
                is("ended", true.into()),
                "somebody has just stopped patting your head",
            ),
            ("air/state", is("dust", "dusty".into()), "the air is dusty"),
            (
                "air/state",
                Test::Below("co2_ppm".into(), 900.0),
                "CO₂ is under 900 ppm",
            ),
            (
                "room/presence",
                not("someone", true.into()),
                "nobody is at the desk",
            ),
            (
                "room/presence",
                Test::Above("nobody_s".into(), 60.0),
                "nobody is at the desk, for 1 min or more",
            ),
        ] {
            assert_eq!(holds(topic, &test), told, "{topic} {test:?}");
        }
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
