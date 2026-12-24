//! pai-learn: what happened next (`docs/learn.md`, `docs/brain-v3.md`).
//!
//! Every act ends with one `robot/outcome`. pai-learn watches what the
//! person does in the ten seconds after it, from what just happened as
//! `pai-world` lists it (`world/state`'s `happened`: a line heard, whether it
//! was for the lamp, someone leaving; never a line's words), and says one
//! note for the act on `learn/notes`:
//!
//! - `cut_in`: the act was cut, and a line said to the lamp began while it
//!   ran (or within a second of its end, as a cut is said before the line
//!   that made it);
//! - `left`: the person left within the watch;
//! - `repeated`: the act was dropped or failed, and the person said a line
//!   to the lamp again within the watch;
//! - `went_on`: none of these within the watch. A line that began within it and is
//!   still being said, or not judged yet, may still answer the act: the act
//!   waits for that.
//!
//! `corrected` and `thanked` need the words, which pai-learn does not read
//! yet: they come with `mind/thread`.
//!
//! Each act is noted once, by the first of these that happens. An act the
//! lamp did of itself with no cause (a body's or a light's reflex) is not
//! watched: nobody asked for it, and nobody answers it.
pub mod learner;
pub mod list;

use pai_msgs::{
    Actor, HearingTurn, LearnNote, NoteWhat, RobotOutcome, TurnState, Went, WorldEventKind,
    WorldHappened, WorldView,
};
use std::collections::VecDeque;
use std::time::Duration;

/// pai-learn's name as a publisher.
pub const PUBLISHER: &str = "learn";
/// pai-learn's name as a subscriber.
pub const SUBSCRIBER: &str = "learn";
/// Every name pai-learn takes on the bus, for the test that the bus takes
/// each.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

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

/// The two parts of `world/state` pai-learn reads: the rest is passed over.
#[derive(Debug, Default, serde::Deserialize)]
pub struct World {
    pub happened: Option<WorldHappened>,
    pub signals: Option<Signals>,
}

/// Of the world's `signals`, the line being said.
#[derive(Debug, Default, serde::Deserialize)]
pub struct Signals {
    pub turn: Option<HearingTurn>,
}

impl World {
    /// Whether what it read is as the contract has it.
    pub fn fits(&self) -> bool {
        self.happened.iter().all(|list| list.check().is_ok())
            && self.turn().is_none_or(|turn| turn.check().is_ok())
    }

    fn turn(&self) -> Option<&HearingTurn> {
        self.signals.as_ref()?.turn.as_ref()
    }
}

/// What pai-learn keeps.
#[derive(Debug, Default)]
pub struct Learn {
    watched: VecDeque<Watched>,
    lines: VecDeque<Line>,
    /// The lines begun that the list doesn't have yet, and the newest one's id.
    begun: VecDeque<Line>,
    newest: Option<String>,
    /// The lines in the list that nobody has judged yet.
    unjudged: Vec<Line>,
    /// When the world last spoke, by pai-learn's clock.
    world_us: u64,
    /// How far into the world's list it has read; none before the first.
    taken_n: Option<u64>,
    notes: Vec<LearnNote>,
    /// Acts let go unnoted because too many were watched at once.
    pub let_go: u64,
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
        // Nobody saw an act that never began, so nobody's line or leaving answers it: only someone
        // who asked for it can ask again. (`pai-act` tells the ends of the lamp's own ideas too.)
        let asked = |cause: &String| self.lines.iter().any(|line| line.id == *cause);
        if outcome.outcome == Went::Dropped && !outcome.cause.as_ref().is_some_and(asked) {
            return;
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

    /// The world as it is, taken at `taken_us` by pai-learn's clock. True when somebody was heard,
    /// whoever they spoke to.
    pub fn world(&mut self, world: &World, taken_us: u64) -> bool {
        self.world_us = taken_us;
        self.begins(world.turn());
        let Some(list) = &world.happened else {
            return false;
        };
        let of = |kind| list.entries.iter().filter(move |entry| entry.kind == kind);
        self.begun.retain(|begun| {
            !of(WorldEventKind::Heard).any(|line| line.r#ref.as_ref() == Some(&begun.id))
        });
        self.unjudged = of(WorldEventKind::Heard)
            .filter(|line| {
                line.heard
                    .as_ref()
                    .is_some_and(|heard| heard.called.is_none())
            })
            .filter(|line| !of(WorldEventKind::Judged).any(|word| word.r#ref == line.r#ref))
            .filter_map(|line| {
                Some(Line {
                    id: line.r#ref.clone()?,
                    start_us: line.since_us,
                })
            })
            .collect();
        self.happened(list)
    }

    /// Where the newest line is. With none, the voice is gone and so is what it had begun.
    fn begins(&mut self, turn: Option<&HearingTurn>) {
        let Some(turn) = turn else {
            self.begun.clear();
            self.newest = None;
            return;
        };
        if self.newest.as_ref() != Some(&turn.line) {
            self.newest = Some(turn.line.clone());
            if self.begun.len() == LINES_KEPT {
                self.begun.pop_front();
            }
            self.begun.push_back(Line {
                id: turn.line.clone(),
                start_us: turn.since_us,
            });
        }
        // Room sound: nobody said anything.
        if turn.state == TurnState::Ended && turn.words == Some(false) {
            self.begun.retain(|begun| begun.id != turn.line);
        }
    }

    /// What just happened, as `pai-world` lists it: each entry new since the last list, once. The
    /// first list is only read up to its end: what is in it was answered, or not, before pai-learn
    /// was there.
    fn happened(&mut self, list: &WorldHappened) -> bool {
        let from = match self.taken_n.replace(list.n) {
            None => return false,
            // The lamp started again, and the count with it.
            Some(taken) if taken > list.n => 0,
            Some(taken) => taken,
        };
        let mut heard = false;
        for entry in list.entries.iter().filter(|entry| entry.n > from) {
            let called = match entry.kind {
                WorldEventKind::Heard => {
                    heard = true;
                    entry.heard.as_ref().and_then(|line| line.called)
                }
                WorldEventKind::Judged => entry.judged,
                WorldEventKind::Left => {
                    self.left(entry.at_us);
                    None
                }
                _ => None,
            };
            // Only a line said to the lamp counts. Judged later than it was told, it is further up.
            if called.is_some_and(|called| called.open)
                && let Some(id) = &entry.r#ref
                && let Some(line) = list.entries.iter().find(|line| {
                    line.kind == WorldEventKind::Heard && line.r#ref.as_ref() == Some(id)
                })
            {
                self.said_to_the_lamp(id, line.since_us);
            }
        }
        heard
    }

    fn said_to_the_lamp(&mut self, id: &str, start_us: u64) {
        if self.lines.iter().any(|kept| kept.id == id) {
            return;
        }
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(Line {
            id: id.to_owned(),
            start_us,
        });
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

    /// A person leaving answers every act they left within its watch.
    fn left(&mut self, at_us: u64) {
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
    /// person went on, unless a line of theirs may still answer the act.
    pub fn tick(&mut self, now_us: u64) {
        // A world that has stopped speaking says nothing of a line.
        let silent = Duration::from_micros(now_us.saturating_sub(self.world_us));
        if WorldView::declaration()
            .lifespan()
            .is_some_and(|lasts| silent > lasts)
        {
            self.begins(None);
            self.unjudged.clear();
        }
        let (begun, unjudged) = (&self.begun, &self.unjudged);
        let may_answer = |act: &Watched| {
            begun.iter().chain(unjudged).any(|line| {
                answer(act.outcome, act.started_us, act.ended_us, line.start_us).is_some()
            })
        };
        let mut found = Vec::new();
        self.watched.retain(|act| {
            if now_us.saturating_sub(act.taken_us) >= WATCH_US && !may_answer(act) {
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
