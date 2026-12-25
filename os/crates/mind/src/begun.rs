//! The talk begun beside the question "was it said to me?" (`docs/mind.md`), so that a yes costs the
//! person no second wait. While the model is asked whom a line was said to, the talker's first ask of
//! its own model goes out too, made of what it would be made of after the yes. It only reads: nothing
//! is said, done, kept or let go for it. The settled verdict decides. On a yes the answer goes on
//! from what the model has written by then; anything else drops the call, and the journal says why.
//! What the talk was told may change while the question runs (the answer before it ends, the lamp says
//! something): it is begun again as that is seen, not after the yes.

use crate::acts::{self, SkillFunction};
use crate::aloud::LOOK_EVERY;
use crate::held::{self, Cut};
use crate::model::{Ask, Piece};
use crate::{
    Answer, LINES_KEPT, Line, Mind, Own, READS, SEES_NOTHING, app_tools, aware_note, care, clock,
    earlier_note, early_note, learned_note, over_note, own_lines_note, person_of, prompt, repair,
    rules, search, set_note, status, tasks, timed, timers, who_note, work,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

/// What the talker reads before its first ask of the model.
struct Read {
    world: Option<Value>,
    time: Option<String>,
    recalled: Vec<String>,
    settings: Vec<Value>,
    skills: Vec<SkillFunction>,
    paged: Vec<tasks::Paged>,
    running: Vec<pai_msgs::AppsTools>,
    aware: Option<String>,
    own: Vec<Own>,
    learned: Vec<String>,
    took: [Duration; READS.len()],
}

/// The first ask of the model for a line, and what its answer is then held to.
pub(crate) struct First {
    pub ask: Ask,
    pub settings: Vec<Value>,
    pub skills: Vec<SkillFunction>,
    pub apps: Vec<app_tools::Offered>,
    pub world: Option<Value>,
    /// Which of the first reads gave nothing.
    pub missing: [bool; 3],
    pub took: [Duration; READS.len()],
}

/// What the line before leaves for this one: told of it once, so taking it changes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Left {
    /// The person cut in on the last words.
    cut: bool,
    /// What they heard of them, and what they did not.
    held: Option<Held>,
    /// Work waited for a yes, and this line says no.
    declined: bool,
    /// Work waits for a yes, and this line may be one.
    waiting: Option<String>,
    /// The work going, when somebody was asked which to stop, and who says this line.
    which: Option<(tasks::AskedWhich, Option<String>)>,
}

/// What the line is told of the last answer.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Held {
    /// They heard nothing of it.
    Unheard(String),
    /// It was cut.
    Cut(Cut),
}

impl Held {
    /// A "wait" comes before what nobody heard, and that before any other cut.
    fn of(cut: Option<Cut>, unheard: Option<String>) -> Option<Self> {
        match (cut, unheard) {
            (Some(Cut::Off { .. }), Some(unheard)) | (None, Some(unheard)) => {
                Some(Self::Unheard(unheard))
            }
            (cut, _) => cut.map(Self::Cut),
        }
    }

    fn told(&self) -> String {
        match self {
            Self::Unheard(note) => note.clone(),
            Self::Cut(cut) => cut.told(),
        }
    }
}

/// A first ask already with the model.
struct Begun {
    line: Line,
    at: Instant,
    forgot_us: u64,
    left: Left,
    care: String,
    own: Vec<Own>,
    first: First,
    pieces: mpsc::Receiver<Piece>,
}

/// One on its way, or waiting for its line's verdict. Dropped, its call of the model ends.
pub(crate) struct Beginning {
    line: String,
    /// Told once its line has its yes: what is begun by then is handed over.
    yes: Option<oneshot::Sender<()>>,
    task: JoinHandle<Begun>,
}

impl Drop for Beginning {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Mind {
    /// Begins the talk for `line` on `runtime`, while somebody is asked whether it was said to the
    /// lamp. Its settled verdict takes it up ([`Self::first_of`]) or lets it go ([`Self::drop_begun`]).
    pub fn begin(self: &Arc<Self>, line: Line, runtime: &tokio::runtime::Handle) {
        let (mind, id) = (Arc::clone(self), line.line.clone());
        let (yes, wanted) = oneshot::channel();
        let task = runtime.spawn(async move { mind.begun_until(line, wanted).await });
        if let Ok(mut begun) = self.begun.lock() {
            begun.push_back(Beginning {
                line: id,
                yes: Some(yes),
                task,
            });
            // Each line's verdict takes its own out: this only bounds what a lost one leaves.
            while begun.len() > LINES_KEPT {
                begun.pop_front();
            }
        }
    }

    /// The talk begun for `heard`, and begun again each time what it was told is no longer so, until
    /// it is `wanted`.
    async fn begun_until(&self, heard: Line, mut wanted: oneshot::Receiver<()>) -> Begun {
        let mut begun = self.begun(heard.clone()).await;
        loop {
            tokio::select! {
                _ = &mut wanted => return begun,
                () = tokio::time::sleep(LOOK_EVERY) => {}
            }
            let line = self.with_the_waiting(heard.clone());
            let own = self.last_lines(&of(&line)).await;
            let (left, care) = (self.look_at_left(&line), self.care_for(&line));
            if let Some(why) = self.changed(&begun, &line, &own, &left, &care) {
                eprintln!(
                    "pai-mind: line {}: the talk begun beside the question is begun again: {why}",
                    heard.line
                );
                begun = self.begun(heard.clone()).await;
            }
        }
    }

    /// Why `begun` can't be the answer to `line` any more, if what it was told has changed.
    fn changed(
        &self,
        begun: &Begun,
        line: &Line,
        own: &[Own],
        left: &Left,
        care: &str,
    ) -> Option<&'static str> {
        if begun.forgot_us != self.senses.forgot_us() {
            Some("a_forget")
        } else if !same_line(&begun.line, line) {
            Some("another_line")
        } else if begun.left != *left {
            Some("the_last_answer")
        } else if !same_lines(&begun.own, own) {
            Some("something_said")
        } else if begun.care != care {
            Some("the_care_line")
        } else {
            None
        }
    }

    async fn begun(&self, line: Line) -> Begun {
        let (at, forgot_us) = (Instant::now(), self.senses.forgot_us());
        let line = self.with_the_waiting(line);
        let read = self.read_for(&line).await;
        let own = read.own.clone();
        let left = self.look_at_left(&line);
        // Begun before anybody knows who says the answer: taken to be the mind's own to say.
        let care = self.care_for(&line);
        let first = self.first(&line, read, &left, &care);
        let pieces = self.model.ask(first.ask.clone());
        Begun {
            line,
            at,
            forgot_us,
            left,
            care,
            own,
            first,
            pieces,
        }
    }

    fn take_begun(&self, line: &str) -> Option<Beginning> {
        let mut begun = self.begun.lock().ok()?;
        let at = begun.iter().position(|begun| begun.line == line)?;
        begun.remove(at)
    }

    /// Whether a talk begun for `line` still waits for its verdict.
    #[cfg(test)]
    pub(crate) fn has_a_talk_begun(&self, line: &str) -> bool {
        let begun = self.begun.lock().unwrap();
        begun.iter().any(|begun| begun.line == line)
    }

    /// Drops the talk begun for `line`, if there is one: it won't be said, for `why`.
    pub fn drop_begun(&self, line: &str, why: &str) {
        if self.take_begun(line).is_some() {
            thrown_away(line, why);
        }
    }

    /// The first ask of the model for `line`, and its pieces when it was begun beside the question
    /// and nothing it was told has changed since.
    pub(crate) async fn first_of(
        &self,
        line: &Line,
        answer: &mut Answer,
    ) -> (First, Option<mpsc::Receiver<Piece>>) {
        let begun = match self.take_begun(&line.line) {
            Some(mut begun) => {
                if let Some(yes) = begun.yes.take() {
                    let _ = yes.send(());
                }
                let done = (&mut begun.task).await;
                done.ok()
            }
            None => None,
        };
        let Some(begun) = begun else {
            let read = self.read_for(line).await;
            let left = self.take_left(line, answer);
            let care = self.care_for(line);
            return (self.first(line, read, &left, &care), None);
        };
        // Read again before what is left is taken: a forget read with them empties it.
        let own = self.last_lines(&of(line)).await;
        let left = self.take_left(line, answer);
        let care = self.care_for(line);
        if let Some(why) = self.changed(&begun, line, &own, &left, &care) {
            thrown_away(&line.line, why);
            let read = self.read_for(line).await;
            return (self.first(line, read, &left, &care), None);
        }
        eprintln!(
            "pai-mind: line {}: its talk was begun beside the question, {} ms ago",
            line.line,
            begun.at.elapsed().as_millis()
        );
        (begun.first, Some(begun.pieces))
    }

    /// All the talker reads before it asks its model about `line`.
    async fn read_for(&self, line: &Line) -> Read {
        let (answering, words) = (of(line), line.all_words());
        let (world, time, recalled, offered, aware, own, learned) = tokio::join!(
            timed(self.world()),
            timed(self.time()),
            timed(self.recall(&line.line, &words)),
            timed(async {
                tokio::join!(
                    self.settings(),
                    self.skills(),
                    self.apps_running(),
                    self.paged()
                )
            }),
            timed(self.aware()),
            timed(self.last_lines(&answering)),
            self.learned()
        );
        let took = [world.1, time.1, recalled.1, offered.1, aware.1, own.1];
        // Only the lamp's own settings reach the model, and only they may be asked (R11, R12).
        let (offered, catalog, running, paged) = offered.0;
        let settings = rules::settings(&offered);
        Read {
            world: world.0,
            time: time.0,
            recalled: recalled.0,
            skills: acts::skill_functions(&catalog, &settings),
            settings,
            running,
            paged,
            aware: aware.0,
            own: own.0,
            learned,
            took,
        }
    }

    /// What the line before leaves for `line`, taken: the next line is told nothing of it.
    fn take_left(&self, line: &Line, answer: &mut Answer) -> Left {
        let cut = self.take_cut(line);
        let judged = self.senses.judged();
        let unheard = line
            .cut
            .as_ref()
            .and_then(|cut| self.held.unheard(cut, judged.as_ref()));
        let stopped_us = self.senses.stopped_us();
        let held = Held::of(self.held.for_the_next(judged.as_ref(), stopped_us), unheard);
        let declined = self.tasks.is_some() && self.declined(line, answer);
        let which = self.asked_which(line);
        // Words that didn't come may be the answer to that: they can be said again.
        if !line.is_note()
            && line.worded()
            && let Ok(mut asked) = self.which.lock()
        {
            *asked = None;
        }
        Left {
            which,
            cut,
            held,
            declined,
            waiting: self
                .tasks
                .as_ref()
                .filter(|_| !declined)
                .and_then(|_| self.waiting(line)),
        }
    }

    /// The same, only looked at.
    fn look_at_left(&self, line: &Line) -> Left {
        let cut = self.actors.cut(&self.spoken.recent());
        let judged = self.senses.judged();
        let unheard = line
            .cut
            .as_ref()
            .and_then(|cut| self.held.unheard(cut, judged.as_ref()));
        let held = self.held.to_tell_next(
            cut.as_deref(),
            line.cut.as_ref(),
            judged.as_ref(),
            self.senses.stopped_us(),
        );
        let declined = self.tasks.is_some() && self.declines(line);
        Left {
            which: self.asked_which(line),
            cut: cut.is_some(),
            held: Held::of(held, unheard),
            declined,
            waiting: self
                .tasks
                .as_ref()
                .filter(|_| !declined)
                .and_then(|_| self.waiting(line)),
        }
    }

    /// The work going, when somebody was asked which to stop before `line`, and who says `line`.
    /// A program's note is nobody's answer, and nothing from before a forget is told.
    fn asked_which(&self, line: &Line) -> Option<(tasks::AskedWhich, Option<String>)> {
        if line.is_note() {
            return None;
        }
        let asked = self.which.lock().ok()?.clone()?;
        (asked.at_us > self.senses.forgot_us())
            .then(|| (asked, person_of(line, self.senses.world().as_ref())))
    }

    /// How to answer words that may mean harm, and whether the voice's own line follows ([`care`]).
    fn care_for(&self, line: &Line) -> String {
        care::note(line.care, self.senses.care().as_ref(), true)
    }

    /// The first ask of the model for `line`, made of what was `read`, what was `left` and its
    /// `care` ([`Self::care_for`]).
    fn first(&self, line: &Line, read: Read, left: &Left, care: &str) -> First {
        // With those still to come told below, none has to be looked up first. How long is left
        // is counted on a clock that is set, or not at all.
        let clock_set = (read.time.as_deref()).is_some_and(|time| time != crate::time::TOLD_UNSET);
        let timers = (read.world.as_ref().and_then(timers::of))
            .zip(clock::wall_ms())
            .filter(|_| clock_set);
        let reminders = timers.is_none()
            && (read.settings.iter()).any(|setting| setting["name"] == "list_reminders");
        let time = read
            .time
            .map(|time| crate::time::for_a_line(time, reminders));
        let missing = [
            read.world.is_none(),
            time.is_none(),
            read.recalled.is_empty(),
        ];
        let world = read.world.as_ref();
        let acts = self.senses.acts();
        let mut system = prompt(&acts, world, time.as_deref(), &read.recalled);
        let person = person_of(line, world);
        let to = match self.senses.private_room() {
            true => timers::To::Room,
            false => timers::To::One(person.as_deref()),
        };
        if let Some((ahead, now_ms)) = &timers {
            system.push_str("\n\n");
            system.push_str(&timers::told(ahead, to, *now_ms));
        }
        if let Some(due) = self.owed_note(&line.line) {
            system.push_str("\n\n");
            system.push_str(&due);
        }
        if let Some(work) = world.and_then(work::of) {
            system.push_str("\n\n");
            system.push_str(&work::told(&work, to, clock::now_us()));
        }
        // A program's note can't change one.
        if !line.is_note() {
            system.push_str(&set_note(&self.senses.set_now()));
        }
        system.push_str(&learned_note(&read.learned));
        system.push_str(&own_lines_note(&read.own, line.face.as_deref(), world));
        system.push_str(&aware_note(read.aware.as_deref().unwrap_or(SEES_NOTHING)));
        system.push_str(who_note(&line.line, line.face.as_deref(), line.why, world));
        system.push_str(&earlier_note(line, world, clock::now_us()));
        system.push_str(&over_note(line));
        system.push_str(early_note(line));
        system.push_str(care);
        // The person cut in on the last words: this line is answered knowing it, once. Paused by
        // a "wait", it is told what they heard and what they did not.
        if let Some(held) = &left.held {
            system.push_str("\n\n");
            system.push_str(&held.told());
        } else if left.cut {
            system.push_str("\n\n");
            system.push_str(repair::CUT_NOTE);
        }
        let mut tools = acts::tools(&acts, &read.settings, &read.skills);
        // A program's note is only worded: nobody asked for anything to be forgotten or
        // changed, or to stop.
        if line.is_note() {
            tools.retain(|tool| {
                let name = tool["function"]["name"].as_str().unwrap_or_default();
                name != acts::STOP && !acts::is_a_persons(name)
            });
        }
        // What the lamp can't know itself (the weather, the news) is looked up in this answer,
        // through pai-cloud's search, and worded in the next round: never an agent's task.
        tools.push(search::tool());
        tools.push(status::tool());
        tools.push(crate::time::tool());
        // The running apps' own tools: a name the lamp's own functions have stays theirs.
        let apps = {
            let taken: Vec<Value> = tools.iter().cloned().chain(tasks::every_tool()).collect();
            let named = self
                .app_named
                .lock()
                .map(|named| named.clone())
                .unwrap_or_default();
            app_tools::offered(&read.running, &named, &line.all_words(), &taken)
        };
        tools.extend(app_tools::functions(&apps));
        if self.tasks.is_some() {
            if left.declined {
                system.push_str("\n\n");
                system.push_str(tasks::DECLINED_NOTE);
            } else if let Some(target) = &left.waiting {
                system.push_str("\n\n");
                system.push_str(&tasks::pending_note(target));
            }
            if let Some((asked, person)) = &left.which {
                system.push_str("\n\n");
                system.push_str(&tasks::which_note(
                    asked,
                    person.as_deref(),
                    clock::now_us(),
                ));
            }
            tools.extend(tasks::tools(left.waiting.is_some()));
            // Only a person's line starts one: their ask is the yes.
            if !line.is_note() {
                tools.extend(tasks::skill_tool(&read.paged));
            }
            // Nobody asked for anything to be stopped.
            if line.is_note() {
                tools.retain(|tool| tool["function"]["name"] != tasks::STOP_TASK);
            }
        }
        let words = if line.worded() {
            line.words.clone()
        } else {
            // Nothing that can be read asks for anything.
            if line.all_words().trim().is_empty() {
                tools.clear();
            }
            let heard = self.senses.heard_sound(&line.line);
            held::called_no_words(line.why, &held::sound(heard.as_ref(), line.was.as_ref()))
        };
        First {
            ask: Ask::line(&system, &words, tools),
            settings: read.settings,
            skills: read.skills,
            apps,
            missing,
            world: read.world,
            took: read.took,
        }
    }
}

/// The lines an answer to `line` is to.
fn of(line: &Line) -> Vec<String> {
    let mut lines = line.also();
    lines.push(line.line.clone());
    lines
}

/// Whether `one` and `other` are the same line in the same words. Two readers of one sound write its
/// commas and capitals each in their own way, which is no other line.
fn same_line(one: &Line, other: &Line) -> bool {
    let words = |line: &Line| {
        let words = line.words.to_lowercase().replace('’', "'");
        let asks = words.trim_end().ends_with('?');
        let words = words.split(|c: char| !c.is_alphanumeric() && c != '\'');
        let words: Vec<String> =
            (words.filter(|word| !word.is_empty()).map(str::to_owned)).collect();
        (words, asks)
    };
    let but_for_words = Line {
        words: other.words.clone(),
        ..one.clone()
    };
    but_for_words == *other && words(one) == words(other)
}

/// Whether the same was said lately, whenever each was read.
fn same_lines(one: &[Own], other: &[Own]) -> bool {
    let said = |own: &Own| (own.theirs, own.cut, own.text.clone());
    one.iter().map(said).eq(other.iter().map(said))
}

/// A call of the model that nobody hears, counted by its line in the journal.
fn thrown_away(line: &str, why: &str) {
    eprintln!("pai-mind: line {line}: the talk begun beside the question is thrown away: {why}");
}
