//! What a person asked the lamp itself to do at a time (contract 0.382): "at seven, look up what's on at
//! eight", "at ten, dim your light". A timer or a reminder knew what and when, and not whose job it is
//! then: so the lamp only read those words out, though it had said that it would look.
//!
//! - The functions that set a timer or a reminder have `yours`. It is kept with `pai-schedule`, which
//!   takes it from this mind alone (`set_yours`): from a program it would pass for a person's wish.
//! - `schedule/due` offers it beside what is only to be said (`yours`), so a bell never waits for it.
//! - Its words are answered as the line of theirs they are, with every function a line has. So it gives
//!   way to whatever they say meanwhile, and what came of it is told as any answer is.
//! - It begins only while nobody speaks and nothing is being said. `pai-schedule` lets it go once its
//!   answer is over and what it looked up was told. Before that it is still due, also over a restart.
//! - When the model fails, it is told as a reminder is: the person knows at least what was to be done.
use crate::acts::{Actors, SCHEDULE_CALL};
use crate::model::Call;
use crate::{Act, Line, Mind, clock, quiet, time};
use pai_msgs::{ScheduleDue, ScheduleNotice};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::runtime::Handle;

/// The functions that set one, and what of the lamp's own they can say.
const SETS: [&str; 3] = ["set_timer", "set_reminder", "repeat_reminder"];
const YOURS: &str = "yours";
/// core-loop-m2's cases, counted by Bench M2 (b) before it was built: the lamp's ten marked 20 of 20, ten
/// reminders left theirs 20 of 20, six asked for now looked up now 12 of 12 (26 Dec).
const YOURS_IS: &str = "True when it is you who does it then, not they: look something up, check on \
something, find something out for them, change something of yours. `text` is then what you do, whole, in \
their words, and you do it at that time and tell them what came of it. Leave it out when they are only \
to be reminded.";

/// Those functions among `tools`, with whose job it is.
pub fn offer(tools: &mut [Value]) {
    for tool in tools {
        let function = &mut tool["function"];
        if SETS.iter().any(|name| function["name"] == *name) {
            function["parameters"]["properties"][YOURS] =
                json!({"type": "boolean", "description": YOURS_IS});
        }
    }
}

/// Whether `call` sets something the lamp does itself.
pub fn is(call: &Call) -> bool {
    SETS.contains(&call.name.as_str()) && call.args[YOURS] == true
}

/// `call` kept with `pai-schedule` for `person`, under the ask's own id: the act, and what the model is
/// told. Refused, nothing is set, and it is never done at once. Blocking.
pub fn set(actors: &dyn Actors, ask: &str, call: &Call, person: Option<&str>) -> (Act, Value) {
    let kept = keep(actors, ask, call, person);
    let setting = match &kept {
        Ok(_) => "accepted".to_owned(),
        Err(why) => crate::tasks::short_code(why["error"].as_str().unwrap_or("refused")),
    };
    let act = Act::new("schedule", &call.name, Some(setting));
    (act, kept.unwrap_or_else(|why| why))
}

fn keep(actors: &dyn Actors, ask: &str, call: &Call, person: Option<&str>) -> Result<Value, Value> {
    let mut args = call.args.clone();
    if let Some(args) = args.as_object_mut() {
        args.remove(YOURS);
    }
    let (text, when) = pai_schedule::tools::asked(&call.name, &args)?;
    let refused = |why: &str| json!({"ok": false, "error": why});
    let sent = |step: &str, body: Value| {
        let reply = actors
            .ask(SCHEDULE_CALL, &format!("{ask}-{step}"), &body)
            .map_err(|why| refused(&why))?;
        match reply["ok"] == true {
            true => Ok(reply),
            false => Err(reply),
        }
    };
    let status = sent("status", json!({"op": "status"}))?;
    let guard = json!({"request_id": ask, "store_id": status["store_id"],
        "revision": status["revision"]});
    let kept = sent(
        "set",
        json!({"op": "set_yours", "guard": guard, "text": text, "when": when, "person": person}),
    )?;
    Ok(
        json!({"ok": true, "state": "set", "id": kept["id"], "local": kept["local"],
        "now": "You do it then, by yourself, and tell them what came of it. Nothing of it is done yet. Tell \
                them when you will."}),
    )
}

/// How far the one that is due has come.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    ToDo,
    Begun,
    /// Its answer is over.
    Over,
    /// The model did nothing of it: told as a reminder is.
    Failed,
}

/// The same, for whoever does it and whoever looks after it.
#[derive(Clone)]
struct How(Arc<Mutex<Stands>>);

impl How {
    fn now(&self) -> Stands {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn is(&self, stands: Stands) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = stands;
    }
}

/// The one that is due, as the lamp does it.
pub(crate) struct Doing {
    /// The occurrence: its store, number and delivery.
    of: String,
    line: Line,
    stands: How,
}

/// `text` as the line of theirs it is: said before, and to be done now. `at` is the clock now and as they
/// asked, where it is known.
fn words(text: &Value, at: Option<(String, String)>) -> String {
    let (now, then) = at.map_or_else(
        || (String::new(), "Before".to_owned()),
        |(now, then)| (format!("It is {now}. "), format!("At {then}")),
    );
    format!(
        "{now}{then} they asked you to do this at this time: {text}. Do it now, and tell them what came of it. \
         They have said nothing just now."
    )
}

/// The eyes' own id of the face of `person`, by memory's id, while they are in view.
fn face_of(person: Option<&str>, world: &Value) -> Option<String> {
    let person = person?;
    let there = world["people"].as_array()?;
    let one = there.iter().find(|one| one["person"] == person)?;
    one["face"]["ids"][0].as_str().map(str::to_owned)
}

fn occurrence(store: &str, notice: &ScheduleNotice) -> String {
    format!("own-{store}-{}-{}-", notice.id, notice.delivery)
}

impl Mind {
    /// `due` with what the model did nothing of as something to be said, once nothing else is.
    pub(crate) fn said_instead(&self, mut due: ScheduleDue) -> ScheduleDue {
        let of = due.yours.as_ref().zip(due.store_id.get(..8));
        let of = of.map(|(notice, store)| occurrence(store, notice));
        let failed = self.doing.lock().is_ok_and(|doing| {
            (doing.as_ref()).is_some_and(|one| {
                Some(&one.of) == of.as_ref() && one.stands.now() == Stands::Failed
            })
        });
        if failed && due.oldest.is_none() {
            due.oldest = due.yours.take();
            due.pending = 1;
        }
        due
    }

    /// `schedule/due` as it is now: begins what the lamp is to do itself, or tells `pai-schedule` that it
    /// is over. Blocking, and called each time that is said.
    pub(crate) fn due_yours(self: &Arc<Self>, due: &ScheduleDue, on: &Handle) {
        let offered = due.yours.as_ref().filter(|_| due.enabled && due.ready);
        let (Some(notice), Some(store)) = (offered, due.store_id.get(..8)) else {
            if let Ok(mut doing) = self.doing.lock() {
                // Told or stopped. One that is under way goes on.
                doing.take_if(|one| one.stands.now() != Stands::Begun);
            }
            return;
        };
        let of = occurrence(store, notice);
        let kept = self.doing.lock().ok().and_then(|doing| {
            let one = doing.as_ref().filter(|one| one.of == of)?;
            Some((one.line.clone(), one.stands.clone()))
        });
        let (line, stands) = match kept {
            Some(kept) => kept,
            None => {
                let Ok(got) = self.schedule(&json!({"op": "get", "id": notice.id})) else {
                    return;
                };
                let line = self.line_of(&of, &got);
                let stands = How(Arc::new(Mutex::new(Stands::ToDo)));
                if let Ok(mut doing) = self.doing.lock() {
                    *doing = Some(Doing {
                        of,
                        line: line.clone(),
                        stands: stands.clone(),
                    });
                }
                (line, stands)
            }
        };
        match stands.now() {
            // What it looked up is told in a turn of its own, and until then it isn't done.
            Stands::Over if !self.looks_for(&line.line) => self.had(due, notice, &line.line),
            Stands::ToDo if self.senses.open() && !self.somebody_speaks() => {
                stands.is(Stands::Begun);
                self.do_it(line, stands, on);
            }
            _ => {}
        }
    }

    /// Whether somebody speaks, or something is being said or worded.
    fn somebody_speaks(&self) -> bool {
        self.aloud.load(Ordering::SeqCst) > 0 || self.line_to_come(|_| true)
    }

    /// `got`, what `pai-schedule` has of it, as their line.
    fn line_of(&self, of: &str, got: &Value) -> Line {
        let zone = time::zone_now();
        let at = zone.and_then(|(zone, now_ms)| {
            let set_ms = got["set_unix_ms"].as_u64()?;
            Some((time::at(&zone, now_ms), time::at(&zone, set_ms)))
        });
        let world = self.senses.world().unwrap_or_default();
        Line {
            line: format!("{of}{}", clock::now_us()),
            words: words(&got["item"]["text"], at),
            // Nobody called the lamp by it, and it is no program's note.
            why: None,
            who: None,
            face: face_of(got["person"].as_str(), &world),
            start_us: clock::now_us(),
            cut: None,
            earlier: Vec::new(),
            care: false,
            was: None,
            early: false,
            note: false,
        }
    }

    fn do_it(self: &Arc<Self>, line: Line, stands: How, on: &Handle) {
        let mind = self.clone();
        let line = Line {
            start_us: clock::now_us(),
            ..line
        };
        on.spawn(async move {
            // None: answered with a newer line of theirs, or ended by their stop.
            let heard = mind.hear_aloud(line).await;
            let failed = heard.is_some_and(|heard| {
                [quiet::MODEL_FAILED, quiet::USAGE_LIMIT].contains(&heard.ended)
                    && heard.decision.acts.is_empty()
            });
            stands.is(if failed { Stands::Failed } else { Stands::Over });
        });
    }
}
