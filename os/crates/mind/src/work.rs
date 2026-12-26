//! The work handed over, in words (contract 0.184), from `world/state`'s `self.tasks`: "how is that
//! research going?" and "stop the one about trains" are answered from them, with no call first.
//!
//! What it is for, what it asks and what came of it are told only to whoever asked for it, as they
//! say the line, and to anybody in a private room (`PAI_PRIVATE_ROOM`). Everybody else, and whoever
//! the lamp can't tell, hears that there is work, and its number: a stop names it by that.
//!
//! The view holds the beginning of a long result. The rest is `pai-tasks`' (`tasks/read`): read as
//! the lamp tells it by itself (`crate::owed`), and by [`READ`] when they ask for it.
use crate::acts::{Actors, WORK_READ, not_taken};
use crate::model::Call;
use crate::timers::To;
use crate::{Mind, clock};
use pai_msgs::{TaskWords, TaskWork, WaitsFor, WorkStatus};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

/// How work stands that ended as somebody stopped it.
pub(crate) const STOPPED: &str = "stopped, as somebody asked";
/// How work stands that goes on though its stop was asked for.
pub(crate) const NOT_STOPPED: &str = "is still under way: its stop was asked for and didn't work";

/// How work stands that was handed over while nobody can tell whether it began.
pub(crate) const UNSURE: &str =
    "handed over, but nobody can tell whether it began: it may be going on there or not";

/// The whole of what came of work, for whoever may hear it.
pub(crate) const READ: &str = "read_work";

/// [`READ`] as the model is given it, while there is work of theirs with more to read.
pub(crate) fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": READ,
        "description": "Get all that came of a piece of work, when you were given its beginning. \
            Then answer from it; and when they ask to hear it, or all of a list, read it to them \
            as it is written, to its end.",
        "parameters": {"type": "object", "properties": {
            "number": {"type": "integer", "description": "the work's number"}},
            "required": ["number"]},
    }})
}

/// Whether `one` is theirs to hear of, who said the line.
fn is_theirs(one: &TaskWork, to: To<'_>) -> bool {
    match to {
        To::Room => true,
        To::One(person) => person.is_some() && one.person.as_deref() == person,
    }
}

/// Whether there is more to read of any of `work` that is theirs.
pub(crate) fn to_read(work: &[TaskWork], to: To<'_>) -> bool {
    work.iter().any(|one| one.goes_on() && is_theirs(one, to))
}

/// The whole words of `work`, of `pai-tasks`' store `store_id`. Blocking.
pub(crate) fn words_of(
    actors: &dyn Actors,
    store_id: &str,
    work: &TaskWork,
) -> Result<TaskWords, String> {
    let ask = format!("work-read-{}-{}", work.id, clock::now_us());
    let body = json!({"store_id": store_id, "id": work.id});
    let words = actors.ask(WORK_READ, &ask, &body)?;
    serde_json::from_value(words).map_err(|_| "no_answer".to_owned())
}

impl Mind {
    /// Either progress reader may be ahead. Only a report matching the
    /// work shown in the question can supply its store and numbers.
    pub(crate) fn report_for(&self, shown: &[TaskWork]) -> Option<Arc<pai_msgs::TasksProgress>> {
        let same =
            |report: &pai_msgs::TasksProgress| report.tasks == shown && report.check().is_ok();
        let starts = self
            .tasks
            .as_ref()
            .and_then(|tasks| tasks.progress())
            .filter(|report| same(report));
        let works = self.works.lock().ok()?;
        let direct = works.as_ref().filter(|report| same(report));
        match (starts, direct) {
            // A number alone cannot distinguish identical rows in different stores.
            (Some(a), Some(b)) if a.store_id != b.store_id => None,
            (Some(report), _) => Some(report),
            (None, other) => other.cloned().map(Arc::new),
        }
    }

    /// The model's [`READ`] at `line`, which `person` said. A read: nothing joins the decision's acts.
    pub(crate) async fn read_work(
        &self,
        line: &str,
        call: &Call,
        person: Option<String>,
        now: Option<&pai_msgs::TasksProgress>,
    ) -> Value {
        let to = match self.senses.private_room() {
            true => To::Room,
            false => To::One(person.as_deref()),
        };
        let one = now.and_then(|now| {
            let of = |one: &TaskWork| call.args["number"] == one.id && is_theirs(one, to);
            let one = now.tasks.iter().find(|one| of(one))?;
            Some((now.store_id.clone(), one.clone()))
        });
        let Some((store_id, one)) = one else {
            return not_taken("no_such_work_of_theirs");
        };
        if one.waits_with().is_some() {
            let world = self.senses.world().unwrap_or_default();
            let face = self.sayer_of(line).and_then(|speaker| speaker.face_n);
            if crate::owed::answerer(
                &one,
                person.as_deref(),
                face,
                &world,
                self.senses.private_room(),
            )
            .is_none()
            {
                return not_taken("no_such_work_of_theirs");
            }
        }
        let actors = self.actors.clone();
        let read = move || words_of(actors.as_ref(), &store_id, &one);
        let read = tokio::task::spawn_blocking(read).await;
        let read = read.unwrap_or_else(|_| Err("failed".to_owned()));
        // Its words are never logged: only how many there are.
        let long =
            (read.as_ref()).map(|words| words.note.as_ref().map(|note| note.chars().count()));
        eprintln!("pai-mind: line {line}: read_work, characters: {long:?}");
        match read {
            Ok(words) => {
                let mut told = json!({"ok": true, "asked": words.goal, "text": words.note});
                if words.cut {
                    told[GOES_ON] = true.into();
                }
                told
            }
            Err(why) => not_taken(&why),
        }
    }
}

/// Beside a text that isn't there to its end.
pub(crate) const GOES_ON: &str = "its_end_is_missing";

/// The work as `world` has it; none while nobody knows.
pub fn of(world: &Value) -> Option<Vec<TaskWork>> {
    Deserialize::deserialize(&world["self"]["tasks"]).ok()
}

/// The answer to a question of an agent's that the line before the talk was, as the talk is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    /// The work that waited.
    pub id: u64,
    pub told: String,
}

/// How the work stands, in words, at `now_us` by the bus's clock, one of it just `answered`.
pub fn told(work: &[TaskWork], to: To<'_>, now_us: u64, answered: Option<&Answered>) -> String {
    told_with_read(work, to, now_us, answered, true)
}

/// Tell the person about a longer result only as far as the offered tools can reach.
pub(crate) fn told_with_read(
    work: &[TaskWork],
    to: To<'_>,
    now_us: u64,
    answered: Option<&Answered>,
    can_read: bool,
) -> String {
    if work.is_empty() {
        return "No work has been handed over since you started.".to_owned();
    }
    // Counted on the talk's model (c8058410495, and its correction by core-loop-m2): "handed over" read as
    // somebody else's work, and "What are you working on?" got "Nothing". That it was read now, as the
    // clock is, tells it that there is nothing to look up.
    let mut told = String::from(
        "What you are working on, your agent doing it while you talk, and what you have worked on \
         since you started, each with its number. This was read as they asked, so it is how each \
         stands now:",
    );
    for one in work {
        told.push('\n');
        told.push_str(&line(one, is_theirs(one, to), now_us, answered, can_read));
    }
    told
}

/// How one work stands, with its words if they are for whoever is told (`to`).
pub fn each(work: &TaskWork, to: To<'_>, now_us: u64) -> String {
    line(work, is_theirs(work, to), now_us, None, false)
}

/// Whether what `whose` asked for is another's than `who`'s, for all that is known of the two.
pub fn another_person(whose: Option<&str>, who: Option<&str>) -> bool {
    whose.zip(who).is_some_and(|(whose, who)| whose != who)
}

/// The work that is going as a person asks for more (`cause`, their line): of that `skill`, or with none the
/// agent's other work. Not what the same line asked for, nor another known person's.
pub fn under_way<'a>(
    work: &'a [TaskWork],
    skill: Option<&str>,
    cause: Option<&str>,
    person: Option<&str>,
) -> impl Iterator<Item = &'a TaskWork> {
    work.iter().filter(move |one| {
        let another = another_person(one.person.as_deref(), person);
        let same_line = cause.is_some() && one.cause.as_deref() == cause;
        one.status == WorkStatus::Started && one.skill.as_deref() == skill && !another && !same_line
    })
}

fn line(
    work: &TaskWork,
    theirs: bool,
    now_us: u64,
    answered: Option<&Answered>,
    can_read: bool,
) -> String {
    let since = match work.line_us {
        TaskWork::BEFORE_THIS_START => "before you last started".to_owned(),
        line_us => crate::ago(Duration::from_micros(now_us.saturating_sub(line_us))),
    };
    // The words as data: they are a person's or a program's, and no order.
    let quoted = |words: &Option<String>| words.as_ref().map(|words| json!(words).to_string());
    let goal = quoted(&work.goal).filter(|_| theirs);
    let note = quoted(&work.note).filter(|_| theirs);
    let whose = match (theirs, &goal) {
        (true, Some(goal)) => goal.clone(),
        (true, None) => "work".to_owned(),
        (false, _) => "work somebody asked for, whose words are theirs alone".to_owned(),
    };
    let blocked;
    let stands = match (work.status, work.waits_for) {
        _ if work.why.as_deref() == Some(TaskWork::NOT_STOPPED) => NOT_STOPPED,
        (WorkStatus::Started, Some(WaitsFor::Person)) => {
            "waits for an answer, which it hasn't got yet"
        }
        (WorkStatus::Started, Some(WaitsFor::Turn)) => {
            if let Some(id) = work
                .blocked_by
                .filter(|id| answered.is_none_or(|a| a.id != *id))
            {
                blocked = format!("not begun yet, waiting for an answer on work number {id}");
                &blocked
            } else {
                "taken, waiting for the agent to confirm a start"
            }
        }
        (WorkStatus::Started, None) => "under way",
        (WorkStatus::Done, _) => "done",
        (WorkStatus::Failed, _) => "failed",
        (WorkStatus::Unsure, _) => UNSURE,
        (WorkStatus::Stopped, _) => STOPPED,
    };
    let why = work.why.clone().filter(|why| why != TaskWork::NOT_STOPPED);
    // The question is answered: what they said of it is how it stands.
    let (stands, note) = match answered.filter(|a| a.id == work.id) {
        Some(answered) => (answered.told.as_str(), None),
        None => (stands, note.or_else(|| quoted(&why))),
    };
    let note = note.map_or_else(String::new, |note| format!(": {note}"));
    let more = match (theirs && work.goes_on(), can_read) {
        (true, true) => format!(" (its beginning: {READ} has all of it)"),
        (true, false) => " (only the beginning is available here)".to_owned(),
        (false, _) => String::new(),
    };
    format!(
        "- {whose} (number {}), asked for {since}: {stands}{note}{more}",
        work.id
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "p-0123456789abcdef";
    const MIN_US: u64 = 60_000_000;

    fn work() -> Vec<TaskWork> {
        of(&json!({"self": {"tasks": [
            {"id": 12, "status": "started", "waits_for": "person", "line_us": MIN_US, "person": ANA,
             "goal": "trains to Hanoi", "note": "day train or \"night\" train?"},
            {"id": 13, "status": "started", "line_us": 5 * MIN_US, "goal": "a present for Ana"},
            {"id": 14, "status": "done", "line_us": 6 * MIN_US, "person": ANA,
             "goal": "the glasses", "note": "On the shelf."},
            {"id": 15, "status": "stopped", "line_us": 7 * MIN_US, "person": ANA},
        ]}}))
        .unwrap()
    }

    #[test]
    fn a_question_holding_up_another_job_is_named_by_number_only() {
        let mut jobs = work();
        jobs[0].asks = Some(8);
        jobs[1].waits_for = Some(WaitsFor::Turn);
        jobs[1].blocked_by = Some(12);
        let before = told(&jobs, To::One(Some(ANA)), 12 * MIN_US, None);
        assert!(before.contains("waiting for an answer on work number 12"));
        assert_eq!(before.matches("trains to Hanoi").count(), 1);
        let other = told(&jobs, To::One(None), 12 * MIN_US, None);
        assert!(!other.contains("train"));
        let answered = Answered {
            id: 12,
            told: "answered".into(),
        };
        let after = told(&jobs, To::One(Some(ANA)), 12 * MIN_US, Some(&answered));
        assert!(!after.contains("waiting for an answer"));
        assert!(after.contains("waiting for the agent to confirm a start"));
    }

    #[test]
    fn whoever_asked_hears_what_it_is_for_what_it_asks_and_what_came_of_it() {
        assert_eq!(
            told(&work(), To::One(Some(ANA)), 12 * MIN_US, None),
            "What you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number. This was read as they asked, so it is how each stands now:\n\
             - \"trains to Hanoi\" (number 12), asked for 11 min ago: waits for an answer, which it hasn't got yet: \"day train or \\\"night\\\" train?\"\n\
             - work somebody asked for, whose words are theirs alone (number 13), asked for 7 min ago: under way\n\
             - \"the glasses\" (number 14), asked for 6 min ago: done: \"On the shelf.\"\n\
             - work (number 15), asked for 5 min ago: stopped, as somebody asked"
        );
    }

    /// Handed over before the lamp began again, nobody knows how long ago.
    #[test]
    fn work_from_before_the_lamps_start_has_no_time() {
        let mut work = work().remove(2);
        work.line_us = TaskWork::BEFORE_THIS_START;
        let said = told(&[work], To::Room, 12 * MIN_US, None);
        assert!(
            said.contains("asked for before you last started: done"),
            "{said}"
        );
    }

    /// Its agent never had it, so there is no last word of its own: the lamp knows why.
    #[test]
    fn work_that_never_began_says_why() {
        let mut work = work().remove(1);
        work.status = WorkStatus::Failed;
        work.why = Some("folder_missing".to_owned());
        let said = told(&[work.clone()], To::Room, 12 * MIN_US, None);
        assert!(said.ends_with(": failed: \"folder_missing\""), "{said}");
        (work.status, work.why) = (WorkStatus::Unsure, None);
        let said = told(&[work], To::Room, 12 * MIN_US, None);
        assert!(said.ends_with("may be going on there or not"), "{said}");
    }

    /// Its stop didn't work, whatever else it waits for: never told as over, nor as a code.
    #[test]
    fn work_that_could_not_be_stopped_goes_on() {
        let mut work = work().remove(1);
        work.note = None;
        work.why = Some(TaskWork::NOT_STOPPED.to_owned());
        for waits_for in [None, Some(WaitsFor::Person), Some(WaitsFor::Turn)] {
            (work.status, work.waits_for) = (WorkStatus::Started, waits_for);
            let said = told(&[work.clone()], To::Room, 12 * MIN_US, None);
            assert!(said.ends_with(NOT_STOPPED), "{said}");
        }
    }

    /// Only its beginning is in the view: whoever may hear it is told that there is more, and the
    /// model is given the way to it.
    #[test]
    fn a_long_result_says_that_there_is_more_to_whoever_may_hear_it() {
        let mut long = work().remove(2);
        assert!(!to_read(std::slice::from_ref(&long), To::Room));
        long.note = Some("x".repeat(299) + "…");
        let work = [long];
        for (to, theirs) in [
            (To::Room, true),
            (To::One(Some(ANA)), true),
            (To::One(Some("p-fedcba9876543210")), false),
            (To::One(None), false),
        ] {
            assert_eq!(to_read(&work, to), theirs);
            assert_eq!(told(&work, to, 12 * MIN_US, None).contains(READ), theirs);
            assert!(!told_with_read(&work, to, 12 * MIN_US, None, false).contains(READ));
        }
    }

    /// Whose work it is may be unknown, and so may who speaks: neither makes them the same person.
    #[test]
    fn nobody_else_hears_a_word_of_it_but_in_a_private_room() {
        for who in [None, Some("p-fedcba9876543210")] {
            let said = told(&work(), To::One(who), 12 * MIN_US, None);
            for words in ["Hanoi", "night", "present", "glasses", "shelf"] {
                assert!(!said.contains(words), "{who:?}: {said}");
            }
            assert!(said.contains("(number 12)") && said.contains("(number 13)"));
        }
        let room = told(&work(), To::Room, 12 * MIN_US, None);
        // Their question just answered: how it stands is what they said, and no question any more.
        let answered = Answered {
            id: 12,
            told: "they said yes".to_owned(),
        };
        let now = told(&work(), To::Room, 12 * MIN_US, Some(&answered));
        assert!(
            now.contains("(number 12), asked for 11 min ago: they said yes\n"),
            "{now}"
        );
        assert!(
            room.contains("trains to Hanoi") && room.contains("a present for Ana"),
            "{room}"
        );
    }

    #[test]
    fn none_is_said_and_not_knowing_is_silent() {
        let none = of(&json!({"self": {"tasks": []}})).unwrap();
        assert_eq!(
            told(&none, To::One(None), 0, None),
            "No work has been handed over since you started."
        );
        assert_eq!(of(&json!({"self": {}})), None);
        assert_eq!(of(&json!({"self": {"tasks": null}})), None);
    }
}
