use super::*;
use serde_json::json;
use std::collections::VecDeque;

const ANA: &str = "p-00000000000000aa";
const BEN: &str = "p-00000000000000bb";

/// Memory by its own list of what is owed, and a model whose answers are a script.
#[derive(Default)]
struct Lamp {
    owed: Owed,
    says: VecDeque<Result<Option<String>, String>>,
    asked: Vec<Ask>,
    told: Vec<(String, String)>,
    kept: Vec<Value>,
    /// How many looks somebody still talks once the model has answered; past them it is quiet.
    talk: usize,
    /// Whether the slide is shut in that talk.
    shut: bool,
    /// What was asked of memory while they talked.
    in_talk: usize,
}

impl Lamp {
    fn says(answers: &[&str]) -> Self {
        let says = answers.iter().map(|text| Ok(Some((*text).to_owned())));
        Self {
            says: says.collect(),
            ..Self::default()
        }
    }

    fn owes_day(mut self, person: &str, day: &str) -> Self {
        self.owed.days.push(Day {
            person: person.to_owned(),
            day: day.to_owned(),
            after_id: 0,
        });
        self
    }
}

impl World for Lamp {
    fn memory(
        &mut self,
        ask: &Ask,
        said: Option<&Value>,
    ) -> Result<(Value, Option<Value>), String> {
        self.in_talk += usize::from(self.talk > 0 && !self.told.is_empty());
        self.asked.push(ask.clone());
        let text = |job: &str| Ok((json!({}), Some(json!({"job": job, "most_bytes": 1024}))));
        match ask {
            Ask::Owed {} => Ok((serde_json::to_value(&self.owed).unwrap(), None)),
            Ask::Day { .. } => text("n1"),
            Ask::Week { .. } => text("w1"),
            Ask::Keep { person, job } => {
                self.kept.push(said.unwrap().clone());
                match job.as_bytes()[0] {
                    b'n' => self.owed.days.retain(|day| day.person != *person),
                    _ => self.owed.weeks.retain(|week| week.person != *person),
                }
                Ok((json!({"accepted": 1, "dropped": 0}), None))
            }
        }
    }

    fn model(&mut self, system: &str, user: &str) -> Result<Option<String>, String> {
        self.told.push((system.to_owned(), user.to_owned()));
        self.says.pop_front().unwrap()
    }

    fn quiet(&mut self) -> bool {
        self.talk = 0;
        !std::mem::take(&mut self.shut)
    }
}

fn wrote(step: Result<Step, String>) -> &'static str {
    match step.unwrap() {
        Step::Wrote(what, _) => what,
        other => panic!("{other:?}"),
    }
}

/// The days first, for the week is written from them, and each is asked in its own words.
#[test]
fn the_days_come_before_the_week() {
    let mut lamp = Lamp::says(&["{}", "```json\n{\"facts\": []}\n```", "{}"])
        .owes_day(ANA, "2026-12-24")
        .owes_day(BEN, "2026-12-25");
    lamp.owed.weeks.push(Week {
        person: ANA.to_owned(),
        week: "2026-12-14".to_owned(),
    });
    let mut night = Night::default();
    let names: Vec<_> = (0..3).map(|_| wrote(night.step(1, &mut lamp))).collect();
    assert_eq!(names, ["a day", "a day", "a week"]);
    assert_eq!(night.step(1, &mut lamp), Ok(Step::Done));
    assert_eq!(
        lamp.kept[1],
        json!({"facts": []}),
        "a fence is no part of it"
    );
    for (n, begins) in [
        (0, "You read one day"),
        (
            2,
            "You read what a lamp kept about one person over one week",
        ),
    ] {
        assert!(lamp.told[n].0.starts_with(begins), "{n}");
        assert!(lamp.told[n].1.contains("<data>\n{"), "{n}");
    }
}

/// One day the model can't answer holds up no other: it is asked once more, then left until the local
/// day turns, and nothing is kept of it meanwhile.
#[test]
fn a_day_that_fails_is_asked_twice_and_then_the_next_day() {
    let mut lamp = Lamp::says(&["no JSON", "[1]", "{}", "{}"])
        .owes_day(ANA, "2026-12-24")
        .owes_day(BEN, "2026-12-25");
    let mut night = Night::default();
    for _ in 0..2 {
        let why = night.step(1, &mut lamp).unwrap_err();
        assert!(!why.contains("no JSON,") && !why.contains(ANA), "{why}");
    }
    assert!(lamp.kept.is_empty());
    assert_eq!(wrote(night.step(1, &mut lamp)), "a day");
    assert_eq!(lamp.owed.days[0].person, ANA);
    assert_eq!(night.step(1, &mut lamp), Ok(Step::Done));
    assert_eq!(wrote(night.step(2, &mut lamp)), "a day");
    assert!(lamp.owed.days.is_empty());
}

/// The slide shut while the model answers: nothing is kept, and the day is asked again once it is open.
#[test]
fn a_slide_shut_meanwhile_keeps_nothing_and_loses_nothing() {
    let mut lamp = Lamp::says(&[]).owes_day(ANA, "2026-12-24");
    lamp.says
        .extend([Ok(None), Ok(None), Ok(None), Ok(Some("{}".to_owned()))]);
    let mut night = Night::default();
    for _ in 0..3 {
        assert_eq!(night.step(1, &mut lamp), Ok(Step::Shut));
    }
    assert!(lamp.kept.is_empty());
    assert_eq!(wrote(night.step(1, &mut lamp)), "a day");
}

/// Somebody came while the model answered: memory is asked nothing until they are done, and then has the
/// answer. The slide shut in their talk lets it go, and the day stays owed.
#[test]
fn what_the_model_said_waits_for_the_end_of_a_talk() {
    for shut in [false, true] {
        let mut lamp = Lamp::says(&["{}"]).owes_day(ANA, "2026-12-24");
        (lamp.talk, lamp.shut) = (3, shut);
        let step = Night::default().step(1, &mut lamp);
        assert_eq!(lamp.in_talk, 0, "{shut}");
        assert_eq!(lamp.kept.len(), usize::from(!shut));
        assert_eq!(lamp.owed.days.len(), usize::from(shut));
        assert_eq!(step == Ok(Step::Shut), shut);
    }
}

/// The habits' rule is told only of one whose habits the lamp holds.
#[test]
fn a_habit_already_held_is_told_with_its_rule() {
    let rule = "is a habit the lamp already holds";
    let held = |kind: &str| prompt::day_system(&json!({"existing": [{"id": 1, "kind": kind}]}));
    assert!(held("pattern").contains(rule));
    assert!(!held("fact").contains(rule));
    assert!(!prompt::day_system(&json!({})).contains(rule));
}

/// A correction names the old item by its id and its text, for facts and profile lines alike: memory keeps a
/// change only when the two name one row (#13398).
#[test]
fn a_correction_names_the_old_item_by_its_text_too() {
    let day = prompt::day_system(&json!({}));
    let named = r#"\"supersedes\":{\"id\":ID,\"text\":\"its text in existing\"}"#.replace('\\', "");
    assert_eq!(day.matches(&named).count(), 2, "{day}");
    assert!(!day.contains(r#""supersedes":ID"#), "{day}");
}
