//! pai-learn: what happened next (`docs/learn.md`, `docs/brain-v3.md`).
//!
//! Every act ends with one `robot/outcome`. pai-learn watches what the
//! person does in the ten seconds after it, from the lines heard
//! (`hearing/line`, which carries no words) and the world's events
//! (`world/events`), and says one note for the act on `learn/notes`:
//!
//! - `cut_in`: the act was cut, and a line said to the lamp began while it
//!   ran (or within a second of its end, as a cut is said before the line
//!   that made it);
//! - `left`: the person left within the watch;
//! - `repeated`: the act was dropped or failed, and the person said a line
//!   to the lamp again within the watch;
//! - `went_on`: none of these within the watch.
//!
//! `corrected` and `thanked` need the words, which pai-learn does not read
//! yet: they come with `mind/thread`.
//!
//! Each act is noted once, by the first of these that happens. An act the
//! lamp did of itself with no cause (a body's or a light's reflex) is not
//! watched: nobody asked for it, and nobody answers it.
//!
//! The stream (`thought/step`, from `pai-thought`) answers "learning" at
//! each step: how the last act landed, in its own words. pai-learn keeps
//! the newest few of those beside the act before the step and its own note
//! for that act, and says them on `learn/lessons` for the stream to read
//! at its next step (the Dec 22 build, piece 15).
use pai_msgs::{
    Actor, HearingLine, LearnLessons, LearnNote, Lesson, NoteWhat, RobotOutcome, Went, WorldEvent,
    WorldEventKind,
};
use std::collections::VecDeque;

/// pai-learn's name as a publisher.
pub const PUBLISHER: &str = "learn";
/// pai-learn's name as a subscriber.
pub const SUBSCRIBER: &str = "learn";
/// Every name pai-learn takes on the bus, for the test that the bus takes
/// each.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// The stream's steps (`thought/step`, contract 0.33), from `pai-thought`.
pub const STEP_TOPIC: &str = "thought/step";

/// A step's id and its learning answer, from the step as the bus carries
/// it. Read untyped until the step's type is merged: the id is `id` (or
/// `step`), and the answer `answers.learning` (or `learning`). None when
/// either is missing or the id is no id; an empty answer is an answer.
pub fn step_learning(step: &serde_json::Value) -> Option<(String, String)> {
    let id = step
        .get("id")
        .or_else(|| step.get("step"))
        .and_then(serde_json::Value::as_str)
        .filter(|id| pai_msgs::is_id(id))?;
    let learning = step
        .get("answers")
        .and_then(|answers| answers.get("learning"))
        .or_else(|| step.get("learning"))
        .and_then(serde_json::Value::as_str)?;
    Some((id.to_string(), learning.to_string()))
}

/// How long after an act ends what the person does is taken as their
/// answer to it.
pub const WATCH_US: u64 = 10_000_000;
/// A line begun this soon after a cut act ended still counts as what cut
/// it: the act's end can be said before the line is.
pub const CUT_GRACE_US: u64 = 1_000_000;
/// The most acts watched at once. Past it the oldest goes unnoted.
pub const WATCHED_MOST: usize = 64;
/// The most lines kept for an outcome that comes after its line.
pub const LINES_KEPT: usize = 16;

/// An act being watched.
#[derive(Clone, Debug)]
struct Watched {
    ask: String,
    outcome: Went,
    /// When it began, by its actor's clock.
    started_us: u64,
    /// When it ended, by its actor's clock.
    ended_us: u64,
    /// When pai-learn took its outcome, by pai-learn's clock: the watch
    /// runs out by this, so a quiet bus still ends it.
    taken_us: u64,
}

/// A line said to the lamp: its id and when it began.
#[derive(Clone, Debug)]
struct Line {
    id: String,
    start_us: u64,
}

/// The newest act pai-learn took an outcome for, and its note once made.
#[derive(Clone, Debug)]
struct LastAct {
    ask: String,
    what: String,
    went: Went,
    note: Option<NoteWhat>,
}

/// What pai-learn keeps.
#[derive(Debug, Default)]
pub struct Learn {
    watched: VecDeque<Watched>,
    lines: VecDeque<Line>,
    notes: Vec<LearnNote>,
    /// Acts let go unnoted because too many were watched at once.
    pub let_go: u64,
    last_act: Option<LastAct>,
    lessons: VecDeque<Lesson>,
    /// Counts each change to the lessons.
    lessons_seq: u64,
    lessons_changed: bool,
    /// Steps taken, a lesson made or not.
    pub steps: u64,
}

/// A learning answer that says nothing was learned.
const SAYS_NOTHING: [&str; 7] = ["", "nothing", "none", "no", "-", "n/a", "…"];

/// A step's learning answer as a lesson keeps it: one line, its spaces
/// made single, cut to [`LearnLessons::LEARNED_MOST`] characters. None
/// when it says nothing.
pub fn learned(answer: &str) -> Option<String> {
    let line = answer
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let bare = line
        .trim_end_matches(['.', '!'])
        .trim_matches(['"', '\''])
        .to_lowercase();
    if SAYS_NOTHING.contains(&bare.as_str()) || bare == "..." {
        return None;
    }
    Some(line.chars().take(LearnLessons::LEARNED_MOST).collect())
}

fn ms(us: u64) -> u32 {
    u32::try_from(us / 1_000).unwrap_or(u32::MAX)
}

/// Whether an act is watched: one with a cause, or one of an actor that
/// acts only when asked.
pub fn watched(outcome: &RobotOutcome) -> bool {
    outcome.cause.is_some() || !matches!(outcome.who, Actor::Body | Actor::Light)
}

impl Learn {
    pub fn new() -> Self {
        Self::default()
    }

    fn note(&mut self, ask: String, what: NoteWhat, within_us: u64) {
        if let Some(last) = self.last_act.as_mut().filter(|last| last.ask == ask) {
            last.note = Some(what);
        }
        for lesson in &mut self.lessons {
            if lesson.after.as_deref() == Some(ask.as_str()) && lesson.note.is_none() {
                lesson.note = Some(what);
                self.lessons_changed = true;
            }
        }
        self.notes.push(LearnNote {
            after: ask,
            what,
            within_ms: ms(within_us),
        });
    }

    /// An act's outcome, taken at `taken_us` by pai-learn's clock.
    pub fn outcome(&mut self, outcome: &RobotOutcome, taken_us: u64) {
        // An outcome told again while its act is watched is the same act.
        if !watched(outcome) || self.watched.iter().any(|act| act.ask == outcome.ask) {
            return;
        }
        if self
            .last_act
            .as_ref()
            .is_none_or(|last| last.ask != outcome.ask)
        {
            self.last_act = Some(LastAct {
                ask: outcome.ask.clone(),
                what: outcome.what.clone(),
                went: outcome.outcome,
                note: None,
            });
        }
        let ended_us = outcome.at_us;
        let started_us = ended_us.saturating_sub(outcome.took_ms.saturating_mul(1_000));
        // A line that came before the outcome did: the cut it made, or the
        // ask said again before the act's end was told.
        let answered = self
            .lines
            .iter()
            .find_map(|line| answer(outcome.outcome, started_us, ended_us, line.start_us));
        if let Some((what, within_us)) = answered {
            self.note(outcome.ask.clone(), what, within_us);
            return;
        }
        if self.watched.len() == WATCHED_MOST {
            self.watched.pop_front();
            self.let_go += 1;
        }
        self.watched.push_back(Watched {
            ask: outcome.ask.clone(),
            outcome: outcome.outcome,
            started_us,
            ended_us,
            taken_us,
        });
    }

    /// A heard line. Only a line said to the lamp counts, once.
    pub fn line(&mut self, line: &HearingLine) {
        if !line.called.open || self.lines.iter().any(|kept| kept.id == line.line) {
            return;
        }
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(Line {
            id: line.line.clone(),
            start_us: line.start_us,
        });
        let start_us = line.start_us;
        let mut found = Vec::new();
        self.watched.retain(|act| {
            match answer(act.outcome, act.started_us, act.ended_us, start_us) {
                Some((what, within)) => {
                    found.push((act.ask.clone(), what, within));
                    false
                }
                None => true,
            }
        });
        for (ask, what, within) in found {
            self.note(ask, what, within);
        }
    }

    /// Something the world saw. A person leaving answers every act they
    /// left within its watch.
    pub fn event(&mut self, event: &WorldEvent) {
        if event.kind != WorldEventKind::Left {
            return;
        }
        let at_us = event.at_us;
        let mut found = Vec::new();
        self.watched.retain(|act| {
            if at_us >= act.ended_us && at_us - act.ended_us <= WATCH_US {
                found.push((act.ask.clone(), at_us - act.ended_us));
                false
            } else {
                true
            }
        });
        for (ask, within) in found {
            self.note(ask, NoteWhat::Left, within);
        }
    }

    /// The watches that ran out by `now_us` on pai-learn's clock: the
    /// person went on.
    pub fn tick(&mut self, now_us: u64) {
        let mut found = Vec::new();
        self.watched.retain(|act| {
            if now_us.saturating_sub(act.taken_us) >= WATCH_US {
                found.push(act.ask.clone());
                false
            } else {
                true
            }
        });
        for ask in found {
            self.note(ask, NoteWhat::WentOn, WATCH_US);
        }
    }

    /// The notes made since the last take, in the order made.
    pub fn take(&mut self) -> Vec<LearnNote> {
        std::mem::take(&mut self.notes)
    }

    /// Acts still watched.
    pub fn watching(&self) -> usize {
        self.watched.len()
    }

    /// A step of the stream, `step` its id, with its learning answer, taken
    /// at `at_us`. It is kept as a lesson beside the newest act before it,
    /// unless it says nothing, says what the newest lesson says, or is a
    /// step already kept.
    pub fn step(&mut self, step: &str, learning: &str, at_us: u64) {
        self.steps += 1;
        let Some(learned) = learned(learning) else {
            return;
        };
        if self.lessons.iter().any(|lesson| lesson.step == step)
            || self
                .lessons
                .back()
                .is_some_and(|newest| newest.learned.to_lowercase() == learned.to_lowercase())
        {
            return;
        }
        let last = self.last_act.clone();
        if self.lessons.len() == LearnLessons::MOST {
            self.lessons.pop_front();
        }
        self.lessons.push_back(Lesson {
            step: step.to_string(),
            at_us,
            after: last.as_ref().map(|last| last.ask.clone()),
            act: last.as_ref().map(|last| last.what.clone()),
            went: last.as_ref().map(|last| last.went),
            note: last.and_then(|last| last.note),
            learned,
        });
        self.lessons_changed = true;
    }

    /// The lessons as `learn/lessons` says them, at `at_us`.
    pub fn lessons(&self, at_us: u64) -> LearnLessons {
        LearnLessons {
            seq: self.lessons_seq,
            at_us,
            lessons: self.lessons.iter().cloned().collect(),
        }
    }

    /// Whether the lessons changed since the last ask, counted as a change.
    pub fn lessons_changed(&mut self) -> bool {
        let changed = std::mem::take(&mut self.lessons_changed);
        if changed {
            self.lessons_seq += 1;
        }
        changed
    }
}

/// What a line said to the lamp, begun at `start_us`, says of an act that
/// ran from `started_us` to `ended_us` and went as `went`: a cut act the
/// line began during (or just after) was cut in on; a dropped or failed
/// act the line came after, within the watch, was asked again. With how
/// long after the act's start (a cut) or end (a repeat) the line began.
fn answer(went: Went, started_us: u64, ended_us: u64, start_us: u64) -> Option<(NoteWhat, u64)> {
    match went {
        Went::Cut
            if start_us >= started_us && start_us <= ended_us.saturating_add(CUT_GRACE_US) =>
        {
            Some((NoteWhat::CutIn, start_us - started_us))
        }
        Went::Dropped | Went::Failed if start_us > ended_us && start_us - ended_us <= WATCH_US => {
            Some((NoteWhat::Repeated, start_us - ended_us))
        }
        _ => None,
    }
}

pub mod replay;

#[cfg(test)]
mod tests;
