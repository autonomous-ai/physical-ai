//! A voice make asked while another is made waits its turn (#7679,
//! `PAI_MAKE_QUEUE`, exactly `on`; off, a second make is refused as
//! before, byte for byte).
//!
//! On lamp-9adf (stock 14083, Fourteen's run) a person made one skill, then
//! 47 s later asked for another ("check the gold price every evening at
//! six"), and heard "The lamp's agent is busy; ask me again in a minute."
//! (`made_skill::AGENT_BUSY_TRY`, pai-tasks' `busy`). The lamp handed its
//! own queue to the person, and the second ask was lost unless they
//! remembered it.
//!
//! With the switch on, the second route's worker makes one voice make at a
//! time, in the order asked:
//!
//! - **Idle:** a make runs at once, in its own turn, as today, and holds the
//!   one slot ([`admit`]).
//! - **Busy:** a new make waits, at most [`MOST_WAITING`] of them, first in
//!   first out, and the model is told at once that it is queued
//!   ([`queued_told`]), so it says one line in the conversation's language
//!   ("I'll make the gold one next"). The enqueue is one lock and a push;
//!   who asked is kept with it ([`Asker`]: the person, the owner and the
//!   line heard, so a busy room can't push that line out of the
//!   thread's history before it runs). A make past that bound gets
//!   [`QUEUE_FULL_LINE`], honest about the wait.
//! - **Running:** the slot is held until the make's line was given to its
//!   turn or said ([`said`]) and the say-back's yes wait
//!   (`skill_write_yes`, which holds one wait and would overwrite it) is
//!   answered, cleared or past `skill_write_yes::YES_WITHIN`. Then the
//!   front make runs with no turn, its line said through the say service
//!   as a cut make's is, so its yes is forced as usual ([`step`]). A queued
//!   make says no waiting line: nobody waits on its turn.
//! - **Cancel:** while any wait, each later line's note lists their labels
//!   and ids ([`note`]); `make_skill` with [`CANCEL`] alone drops that one
//!   ([`cancel`]), only for whoever asked for it or the lamp's owner.
//! - **Dropped:** a make that waited past [`WAITS_AT_MOST`], or still
//!   waiting when the quiet hours begin, is told as not made
//!   ([`QUEUE_DROPPED_LINE`]) and never made later. Across a voice restart
//!   only the labels are kept ([`QUEUE_FILE`]), read once at start, said
//!   and removed ([`told_after_restart`]).
//!
//! pai-tasks stays one at a time (`skill_make`'s `busy`) as the backstop.
//! A make behind a Harness or one-session task is #7595's, not this one's.
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How many makes may wait behind the one being made.
pub const MOST_WAITING: usize = 2;
/// How long a make may wait for its turn before it is told as not made.
pub const WAITS_AT_MOST: Duration = Duration::from_secs(6 * 60);
/// How long the slot is held at most, whatever its make and yes do: a make
/// that never ended (a thread lost) never holds the queue for good.
pub const RUNS_AT_MOST: Duration = Duration::from_secs(10 * 60);
/// Where the labels of the makes still waiting are kept for a voice
/// restart: the voice's own runtime folder (`RuntimeDirectory=pai-voice`,
/// 0700, `RuntimeDirectoryPreserve=yes`), as `skill_write_yes`'s
/// `CODE_AWAITED_FILE`. Labels only, never a request's words.
pub const QUEUE_FILE: &str = "/run/pai-voice/make-queue.json";
/// The `make_skill` argument that drops a waiting make, by its id. Not
/// `cancel`: a clash's `choice` already takes the value `"cancel"`
/// (`made_clash::CHOICES`), and one word for two things misleads the model.
pub const CANCEL: &str = "cancel_waiting";
/// The `make_skill` argument with `request`: the model's two to four words
/// for the skill, said in the queued line and listed in the note.
pub const LABEL: &str = "label";
/// The longest label kept, in characters.
const LABEL_MOST: usize = 40;
/// How often the queue is looked at for a slot freed or a wait run out.
const STEP_EVERY: Duration = Duration::from_millis(500);
/// How long after a voice restart the makes it dropped wait at most for the
/// say service to answer ([`ready_within`]): it starts beside the worker.
const SAY_READY_WITHIN: Duration = Duration::from_secs(30);
/// How often the say service is tried while it isn't there yet.
const SAY_READY_EVERY: Duration = Duration::from_millis(250);

/// A make past [`MOST_WAITING`]: what the person hears, honest about the
/// wait (in each language, `language::FIXED_LINES`).
pub const QUEUE_FULL_LINE: &str = "Two skills are already waiting for me to make them, so I can't take another one yet. Ask me again once they're done.";
/// A waiting make dropped (past [`WAITS_AT_MOST`], the quiet hours, or a
/// restart): what the person hears, followed by the labels
/// ([`dropped_line`]).
pub const QUEUE_DROPPED_LINE: &str = "I didn't get to make what you asked for while I was busy, so it wasn't made. Ask me again if you still want it:";

/// A waiting make's work: the make itself, with no turn and no scope (the
/// turn that asked for it is over).
pub(crate) type Work = Box<dyn FnOnce() -> crate::tools::ToolAnswer + Send>;

/// Live requests do not queue.
pub fn on() -> bool {
    false
}

/// A make waiting its turn.
pub struct Entry {
    /// What [`CANCEL`] names it by: `q1`, `q2`, … in this process.
    pub id: String,
    /// The request it was asked in.
    pub request: u64,
    /// Who asked, and the line heard for it, kept at the ask ([`Asker`]).
    pub asker: Asker,
    /// The model's two to four words for it ([`label_of`]).
    pub label: String,
    /// When it was asked.
    pub at: Instant,
    work: Work,
}

/// Who asked for a waiting make, kept at the ask: by the time it runs, its
/// turn and memory scope are over, and a busy room may have pushed its line
/// out of the thread's twelve exchanges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asker {
    /// Whose line it was (the line's person in the memory scope); none for
    /// a line no one known said.
    pub speaker: Option<String>,
    /// The lamp's owner whose line it was (`services::owner_of`), none for
    /// anyone else's: a make with code of its own is put on, or replaces
    /// the owner's skill it clashes with, only on the owner's ask
    /// (`PAI_MAKE_NO_ASKS`), and by the time it runs its scope is gone
    /// (`make_skill_local::with_asker_kept`).
    pub owner: Option<String>,
    /// The line heard for it (`Thread::heard_in_own_line`, else
    /// `heard_for`), which the make is then held to
    /// (`make_skill_local::with_asker_kept`).
    pub heard: Option<String>,
}

impl Entry {
    /// The make run now, on this thread, with the line heard and the owner
    /// read at its ask. One that failed with no line of its own to say (a
    /// brief refused, an unclear ask with `PAI_MAKE_NO_ASKS`, the part not
    /// running) leaves its [`failed_line`] to be said: no turn tells the
    /// model of it, and the person was told it comes next.
    pub(crate) fn run(self) -> crate::tools::ToolAnswer {
        let (work, label) = (self.work, self.label);
        // Who asked, kept for a change said while it is made (#7912).
        let asked_by = crate::make_skill_local::AskedBy {
            speaker: self.asker.speaker,
            owner: self.asker.owner.clone(),
        };
        let answer = crate::make_skill_local::with_asked_by(asked_by, || {
            crate::make_skill_local::with_asker_kept(self.asker.heard, self.asker.owner, work)
        });
        crate::make_skill_local::failed_unless_said(|| failed_line(&label, &answer.told));
        answer
    }
}

/// The one make under way, and its request.
struct Slot {
    request: u64,
    /// Its line given to its turn, said, or nothing to say ([`said`]).
    said: bool,
    at: Instant,
}

/// The queue: the make under way, and those waiting behind it.
pub struct Queue {
    running: Option<Slot>,
    waiting: VecDeque<Entry>,
    /// The waiting labels changed since they were last kept ([`QUEUE_FILE`]).
    changed: bool,
}

impl Queue {
    const EMPTY: Self = Self {
        running: None,
        waiting: VecDeque::new(),
        changed: false,
    };
}

#[cfg(not(test))]
mod kept {
    use super::Queue;
    use std::sync::Mutex;
    static QUEUE: Mutex<Queue> = Mutex::new(Queue::EMPTY);
    pub fn queue<R>(f: impl FnOnce(&mut Queue) -> R) -> R {
        f(&mut QUEUE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
}

/// Tests: each test thread has its own.
#[cfg(test)]
mod kept {
    use super::Queue;
    use std::cell::RefCell;
    thread_local! {
        static QUEUE: RefCell<Queue> = const { RefCell::new(Queue::EMPTY) };
    }
    pub fn queue<R>(f: impl FnOnce(&mut Queue) -> R) -> R {
        QUEUE.with(|cell| f(&mut cell.borrow_mut()))
    }
}

/// The make of `request` under way gave its line to its turn, said it, or
/// had nothing to say: once its yes wait is over the next may run.
pub fn said(request: u64) {
    kept::queue(|queue| {
        if let Some(slot) = queue
            .running
            .as_mut()
            .filter(|slot| slot.request == request)
        {
            slot.said = true;
        }
    });
}

/// A make changed as its say-back waited for a yes (#7912), made again
/// for `request` in place of the make of `held` (Heron's HOLD 2 on #7936):
/// the slot that make holds, or none held, taken at `now` for `request`
/// and its line not said yet, so nothing waiting starts beside the remake
/// and the one yes wait is never shared. Called before that wait is
/// dropped. False when another make holds the slot: nothing is taken.
pub fn retake(request: u64, held: u64, now: Instant) -> bool {
    kept::queue(|queue| {
        if queue
            .running
            .as_ref()
            .is_some_and(|slot| slot.request != held)
        {
            return false;
        }
        queue.running = Some(Slot {
            request,
            said: false,
            at: now,
        });
        true
    })
}

/// A person's "forget everything about me", marked by the second route's
/// guard: the makes they asked for that still wait are dropped, never made
/// later from their words, nor told after (the forget's own line answers).
/// Another's, an unmarked one, or one whose memory was not emptied, leaves
/// them.
pub fn forget_with_everything(
    told: (Value, bool),
    lease: &crate::memory_scope::ScopeLease,
) -> (Value, bool) {
    if !lease.everything_marked() {
        return told;
    }
    forget_if(&told, lease.admitted_person());
    told
}

/// [`forget_with_everything`] once its mark is judged: the waiting makes
/// `admitted` asked for dropped when `told` says their memory was emptied.
/// How many were dropped.
pub fn forget_if(told: &(Value, bool), admitted: Option<&str>) -> usize {
    let emptied =
        told.0["forgotten"] == true || told.0["note"] == json!("I was keeping nothing of them.");
    let Some(admitted) = admitted.filter(|_| emptied) else {
        return 0;
    };
    let dropped = kept::queue(|queue| {
        let before = queue.waiting.len();
        queue
            .waiting
            .retain(|entry| entry.asker.speaker.as_deref() != Some(admitted));
        let dropped = before - queue.waiting.len();
        if dropped > 0 {
            queue.changed = true;
        }
        dropped
    });
    if dropped > 0 {
        eprintln!(
            "pai-voice: {dropped} waiting make(s) dropped with everything about the person who asked: never made"
        );
    }
    dropped
}

/// The one line said of a waiting make, `label`, that failed with no line
/// of its own: its answer's `error`, the reason the model would have been
/// told, said as "I couldn't make the gold one: …". None for an answer
/// with no error (made, or a core skill turned on: [`line_to_say`]).
pub fn failed_line(label: &str, told: &Value) -> Option<String> {
    let why = told["error"].as_str()?.trim();
    let why = why.strip_prefix("nothing was made:").unwrap_or(why).trim();
    let why = why.trim_end_matches(['.', '!']).trim();
    if why.is_empty() {
        return None;
    }
    let mut chars = why.chars();
    let first = chars.next()?;
    let why = if why.starts_with("I ") {
        why.to_owned()
    } else {
        first.to_lowercase().chain(chars).collect()
    };
    let label = if label.is_empty() { "that" } else { label };
    Some(format!("I couldn't make {label}: {why}."))
}

/// The line a waiting make's answer gives the model to say word for word
/// when it made nothing of its own to say (a turned-off core skill that
/// already does it turned on, #7763: "Say only this line, once, …: \"…\""):
/// with no turn to say it in, the queue's thread says it. None for any
/// other answer.
pub fn line_to_say(told: &Value) -> Option<String> {
    let next = told["next"].as_str()?;
    let rest = next.strip_prefix("Say only this line")?;
    let open = rest.find('"')?;
    let close = rest.rfind('"')?;
    let line = rest.get(open + 1..close)?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// What one look at the queue ([`step`]) found to do.
pub struct Stepped {
    /// The labels of the makes dropped now, told as not made.
    pub dropped: Vec<String>,
    /// The next make to run now, with no turn ([`Entry::run`]).
    pub run: Option<Entry>,
    /// The waiting labels, when they changed since last kept.
    pub keep: Option<Vec<String>>,
}

/// One look at the queue at `now`: the waits past [`WAITS_AT_MOST`], or
/// every wait when the quiet hours just began (`quiet_began`), dropped;
/// the slot freed once its line was said and no yes is awaited
/// (`awaited`, `skill_write_yes::awaited`), or past [`RUNS_AT_MOST`]; and
/// then the front make taken to run.
pub fn step(now: Instant, awaited: bool, quiet_began: bool) -> Stepped {
    kept::queue(|queue| {
        let mut dropped = Vec::new();
        queue.waiting.retain(|entry| {
            let keep = !quiet_began && now.saturating_duration_since(entry.at) <= WAITS_AT_MOST;
            if !keep {
                eprintln!(
                    "pai-voice: request {}: a waiting make was dropped ({}): told as not made, never made later",
                    entry.request,
                    if quiet_began {
                        "the quiet hours began"
                    } else {
                        "it waited too long"
                    }
                );
                dropped.push(entry.label.clone());
            }
            keep
        });
        let free = queue.running.as_ref().is_some_and(|slot| {
            let overrun = now.saturating_duration_since(slot.at) > RUNS_AT_MOST;
            if overrun {
                eprintln!(
                    "pai-voice: request {}: the make under way held the queue past {} s: let go",
                    slot.request,
                    RUNS_AT_MOST.as_secs()
                );
            }
            overrun || (slot.said && !awaited)
        });
        if free {
            queue.running = None;
        }
        let run = if queue.running.is_none() {
            queue.waiting.pop_front().inspect(|entry| {
                queue.running = Some(Slot {
                    request: entry.request,
                    said: false,
                    at: now,
                });
            })
        } else {
            None
        };
        if !dropped.is_empty() || run.is_some() {
            queue.changed = true;
        }
        let keep = if std::mem::take(&mut queue.changed) {
            Some(labels(queue))
        } else {
            None
        };
        Stepped { dropped, run, keep }
    })
}

/// The labels waiting, in turn.
fn labels(queue: &Queue) -> Vec<String> {
    queue
        .waiting
        .iter()
        .map(|entry| entry.label.clone())
        .collect()
}

/// The line said of the makes dropped, `labels`: [`QUEUE_DROPPED_LINE`] in
/// the owner's language, then their labels.
pub fn dropped_line(labels: &[String]) -> String {
    format!(
        "{} {}.",
        crate::language::fixed_in(crate::language::at_start(), QUEUE_DROPPED_LINE),
        labels.join(", ")
    )
}

/// `labels` kept at `path` for a voice restart, or the file removed when
/// none wait. Written whole (`thread::write_file`).
pub fn keep_labels(path: &std::path::Path, labels: &[String]) {
    if labels.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let kept = json!({ "labels": labels }).to_string();
    if let Err(error) = crate::thread::write_file(path, &kept) {
        eprintln!("pai-voice: the waiting makes' labels aren't kept for a restart: {error}");
    }
}

/// The labels the last run left at `path`, read once and the file removed:
/// those makes were never made.
pub fn labels_left(path: &std::path::Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let _ = std::fs::remove_file(path);
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|kept| {
            kept["labels"].as_array().map(|labels| {
                labels
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|label| label.chars().take(LABEL_MOST).collect())
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// At the worker's start, with the switch on: the makes still waiting when
/// the voice last stopped ([`QUEUE_FILE`]) told as not made, once, by `say`,
/// on a thread of its own once the say service answers (`ready`), or after
/// [`SAY_READY_WITHIN`] all the same, journaled.
pub fn told_after_restart(say: fn(String), ready: fn() -> bool) {
    if !on() {
        return;
    }
    let left = labels_left(std::path::Path::new(QUEUE_FILE));
    if left.is_empty() {
        return;
    }
    eprintln!(
        "pai-voice: {} make(s) waiting when the voice stopped were never made: told as not made",
        left.len()
    );
    let told = std::thread::Builder::new()
        .name("pai-voice-make-queue-told".into())
        .spawn(move || {
            let began = Instant::now();
            if ready_within(ready, SAY_READY_WITHIN, SAY_READY_EVERY) {
                eprintln!(
                    "pai-voice: the say service answered {} ms after the start: the makes not made are told",
                    began.elapsed().as_millis()
                );
            } else {
                eprintln!(
                    "pai-voice: the say service didn't answer within {} s of the start: the makes not made are told all the same",
                    SAY_READY_WITHIN.as_secs()
                );
            }
            say(dropped_line(&left));
        });
    if told.is_err() {
        eprintln!("pai-voice: the makes not made at the restart couldn't be told: no thread");
    }
}

/// Whether `ready` holds within `within`, tried every `every`: at once when
/// it already does.
pub fn ready_within(ready: impl Fn() -> bool, within: Duration, every: Duration) -> bool {
    let began = Instant::now();
    loop {
        if ready() {
            return true;
        }
        if began.elapsed() >= within {
            return false;
        }
        std::thread::sleep(every);
    }
}

/// With the switch on, the queue's own thread: every [`STEP_EVERY`] a
/// [`step`], the dropped told by `say`, the labels kept, and the next make
/// given to `run`. Started once.
pub fn start(run: fn(Entry), say: fn(String)) {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !on() || STARTED.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    eprintln!(
        "pai-voice: a make asked while another is made waits its turn (at most {MOST_WAITING})"
    );
    let started = std::thread::Builder::new()
        .name("pai-voice-make-queue".into())
        .spawn(move || {
            let mut was_quiet: Option<bool> = None;
            loop {
                std::thread::sleep(STEP_EVERY);
                let now = Instant::now();
                // The quiet hours read only while a make waits, and only
                // their start drops one: a make asked in them waits as any.
                let quiet_began = if kept::queue(|queue| queue.waiting.is_empty()) {
                    was_quiet = None;
                    false
                } else {
                    let quiet = crate::run_write_yes::quiet_hours_now();
                    let began = was_quiet == Some(false) && quiet;
                    was_quiet = Some(quiet);
                    began
                };
                let stepped = step(now, crate::skill_write_yes::awaited(now), quiet_began);
                if !stepped.dropped.is_empty() {
                    let line = dropped_line(&stepped.dropped);
                    let told = std::thread::Builder::new()
                        .name("pai-voice-make-queue-told".into())
                        .spawn(move || say(line));
                    if told.is_err() {
                        eprintln!("pai-voice: the makes dropped couldn't be told: no thread");
                    }
                }
                if let Some(labels) = stepped.keep {
                    keep_labels(std::path::Path::new(QUEUE_FILE), &labels);
                }
                if let Some(entry) = stepped.run {
                    eprintln!(
                        "pai-voice: request {}: a waiting make begins: the one before it is done",
                        entry.request
                    );
                    run(entry);
                }
            }
        });
    if started.is_err() {
        eprintln!("pai-voice: the make queue couldn't start: no thread");
    }
}

/// `make_skill`'s parameters with the queue's two: the label with a
/// request, and the id of a waiting make to drop.
pub fn with_parameters(parameters: &mut Value) {
    parameters["properties"][LABEL] = json!({
        "type": "string",
        "description": "With request: two to four words naming this skill as you'd say it to them, in the conversation's language (\"the gold one\")."
    });
    parameters["properties"][CANCEL] = json!({
        "type": "string",
        "description": "Alone: the id of a skill waiting to be made that the person drops (\"never mind the gold one\"), as the note lists it."
    });
}

/// Tests: the queue on this thread emptied.
#[cfg(test)]
pub fn clear_for_test() {
    kept::queue(|queue| *queue = Queue::EMPTY);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A waiting make that turned on a core skill already doing it (#7763)
    /// has the line its answer gives to say; any other answer has none.
    #[test]
    fn a_waiting_makes_core_turn_on_line_is_read_from_its_answer() {
        let told = json!({
            "turned_on": "weather",
            "next": "Say only this line, once, in the conversation's language: \"Weather is on now. Say turn off weather to undo it.\" Call nothing."
        });
        assert_eq!(
            line_to_say(&told).as_deref(),
            Some("Weather is on now. Say turn off weather to undo it.")
        );
        for told in [
            json!({"next": "Say plainly, in a few words, that there's nothing to undo. Call nothing now."}),
            json!({"next": "Say only this line: \"\" Call nothing."}),
            json!({"ok": true}),
        ] {
            assert_eq!(line_to_say(&told), None, "{told}");
        }
    }

    /// Each kind of failure with no line of its own gives one line, named
    /// by the make's label; an answer with no error gives none.
    #[test]
    fn a_waiting_makes_failure_is_one_line_by_its_label() {
        for (told, line) in [
            (
                json!({"error": crate::make_no_asks::NOT_ACTED, "next": crate::make_no_asks::NOT_ACTED_NEXT}),
                "I couldn't make gold price: it wasn't clear what to make.",
            ),
            (
                json!({"error": "Say what the skill should do.", "next": "Tell them that in a few words."}),
                "I couldn't make gold price: say what the skill should do.",
            ),
            (
                crate::tools::unavailable(),
                "I couldn't make gold price: that part of me is not running right now, so I could not do it.",
            ),
        ] {
            assert_eq!(
                failed_line("gold price", &told).as_deref(),
                Some(line),
                "{told}"
            );
        }
        assert_eq!(
            failed_line("", &crate::tools::unavailable()).as_deref(),
            Some(
                "I couldn't make that: that part of me is not running right now, so I could not do it."
            )
        );
        for told in [
            json!({"ok": true}),
            json!({"turned_on": "weather"}),
            json!({"error": " "}),
        ] {
            assert_eq!(failed_line("gold price", &told), None, "{told}");
        }
    }
}
