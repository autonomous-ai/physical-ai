//! The night (`docs/learn.md`, "The night", contract 0.295): each day that is over is read once, for
//! each person who spoke on it, and what is worth keeping of it is written down; then their week, once
//! it is over. `pai-memory` says what is owed, gives the text of each job, and checks and keeps the
//! answer (`memory/night`); here the model is asked in between.
pub mod prompt;

use pai_msgs::memory_night::{Ask, Day, Kept, Owed, Week};
use serde_json::Value;
use std::collections::BTreeSet;

/// What the night asks of the lamp.
pub trait World {
    /// Memory's answer to `ask`, with what the model `said` beside it, and the text beside the answer.
    fn memory(&mut self, ask: &Ask, said: Option<&Value>)
    -> Result<(Value, Option<Value>), String>;
    /// What the model says to `user` under `system`; none when the slide was shut meanwhile.
    fn model(&mut self, system: &str, user: &str) -> Result<Option<String>, String>;
    /// Waits until nobody is talking with the lamp; false when the slide was shut meanwhile.
    fn quiet(&mut self) -> bool;
}

/// One thing to write.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Job {
    Day(Day),
    Week(Week),
}

impl Job {
    /// Its name in the journal, which never says whose it is.
    fn name(&self) -> &'static str {
        match self {
            Self::Day(_) => "a day",
            Self::Week(_) => "a week",
        }
    }

    fn person(&self) -> &str {
        match self {
            Self::Day(day) => &day.person,
            Self::Week(week) => &week.person,
        }
    }

    /// The ask for its text.
    fn ask(&self) -> Ask {
        match self.clone() {
            Self::Day(Day {
                person,
                day,
                after_id,
            }) => Ask::Day {
                person,
                day,
                after_id,
            },
            Self::Week(Week { person, week }) => Ask::Week { person, week },
        }
    }

    /// What the model is told for its text `input`: the instructions, and the text as data.
    fn told(&self, input: &Value) -> (String, String) {
        match self {
            Self::Day(_) => (prompt::day_system(input), prompt::day_user(input)),
            Self::Week(_) => (prompt::week_system().to_owned(), prompt::week_user(input)),
        }
    }
}

/// What one step did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing is owed any more today.
    Done,
    /// The job named was answered, and this is what memory kept of it.
    Wrote(&'static str, Kept),
    /// The slide was shut: nothing was sent, or what came back was let go. The job is still owed.
    Shut,
}

/// What this day's steps have done, none of it needed after a restart: memory says what is owed.
#[derive(Debug, Default)]
pub struct Night {
    today: i64,
    /// Not asked again today: answered, or failed twice.
    over: BTreeSet<Job>,
    /// Failed once today.
    failed: BTreeSet<Job>,
}

impl Night {
    /// The next thing owed, asked of the model and handed to memory. `today` is the local day, by which
    /// what failed is tried again. An error names what failed, never a word of the talk.
    pub fn step(&mut self, today: i64, world: &mut impl World) -> Result<Step, String> {
        if self.today != today {
            *self = Self {
                today,
                ..Self::default()
            };
        }
        let (owed, _) = world.memory(&Ask::Owed {}, None)?;
        let owed: Owed = serde_json::from_value(owed).map_err(|_| "memory's list".to_owned())?;
        let days = owed.days.into_iter().map(Job::Day);
        let weeks = owed.weeks.into_iter().map(Job::Week);
        let mut jobs = days.chain(weeks);
        let Some(job) = jobs.find(|job| !self.over.contains(job)) else {
            return Ok(Step::Done);
        };
        match write(&job, world) {
            Ok(None) => Ok(Step::Shut),
            Ok(Some(kept)) => {
                let name = job.name();
                self.over.insert(job);
                Ok(Step::Wrote(name, kept))
            }
            Err(why) => {
                let why = format!("{}: {why}", job.name());
                if !self.failed.insert(job.clone()) {
                    self.over.insert(job);
                }
                Err(why)
            }
        }
    }
}

/// `job` from memory's text to memory's word on what it kept; none when the slide was shut.
fn write(job: &Job, world: &mut impl World) -> Result<Option<Kept>, String> {
    let (_, input) = world.memory(&job.ask(), None)?;
    let Some(input) = input else {
        return Ok(Some(Kept::default()));
    };
    let id = input["job"].as_str().ok_or("memory's text has no job")?;
    let (system, user) = job.told(&input);
    let Some(answer) = world.model(&system, &user)? else {
        return Ok(None);
    };
    let said = object(&answer).ok_or("the model's answer is no JSON object")?;
    // Memory does one thing at a time, and somebody may have come while the model answered: what they
    // ask memory goes first.
    if !world.quiet() {
        return Ok(None);
    }
    let keep = Ask::Keep {
        person: job.person().to_owned(),
        job: id.to_owned(),
    };
    let (kept, _) = world.memory(&keep, Some(&said))?;
    let kept = serde_json::from_value(kept).map_err(|_| "memory's word on it".to_owned())?;
    Ok(Some(kept))
}

/// The model's text as one JSON object, a code fence around it allowed.
fn object(text: &str) -> Option<Value> {
    let text = text.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|text| text.strip_suffix("```"))
        .unwrap_or(text);
    serde_json::from_str::<Value>(text.trim())
        .ok()
        .filter(Value::is_object)
}

#[cfg(test)]
mod tests;
