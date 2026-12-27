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
//! - "Look it up now and once more in fifty minutes" is work for now and one of these. Come due, the talk is
//!   told which of its work was for the same wish ([`before`]): that is what the new finding is held against.
//! - When nothing came of the attempt, the person is told what was left undone.
use crate::acts::{Actors, SCHEDULE_CALL};
use crate::model::Call;
use crate::{Act, Line, Mind, clock, quiet, time, work};
use pai_msgs::{ScheduleDue, ScheduleNotice, TaskWords, TaskWork};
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

/// `call` as the functions know it. That it isn't the lamp's own job may be said in so many words
/// (`"yours": false`), and the functions refuse an argument they don't know: then no reminder was set.
pub fn without(mut call: Call) -> Call {
    if SETS.contains(&call.name.as_str())
        && let Some(args) = call.args.as_object_mut()
    {
        args.remove(YOURS);
    }
    call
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
    let args = without(call.clone()).args;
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
    /// What `pai-schedule` has of it.
    got: Value,
    /// When they asked and for when, on this mind's own clock, where that is known.
    at_ms: Option<[u64; 2]>,
    /// The lamp was shut or off at its time.
    missed: bool,
    /// The id of the line it is done as, once it is begun.
    line: String,
    stands: How,
}

/// `text` as the line of theirs it is, with what is so by now: when they asked and for when, the time now
/// (`times`), which work was for the same wish (`before`), and whether whoever asked is `away`. `missed`:
/// the lamp was shut or off at that time. Told to do it if it still made sense, the talk's model dimmed the light "at ten tonight" at eight the next
/// morning, 12 of 12 (Bench M2 (b)'s count, 26 Dec): so then it does nothing, says so, and they say
/// whether they still want it.
fn words(
    text: &Value,
    times: Option<[String; 3]>,
    before: &[u64],
    away: bool,
    missed: bool,
) -> String {
    let asked = times.map_or_else(
        || "Before, they asked you to do this about now".to_owned(),
        |[asked, due, now]| format!("It is {now}. At {asked} they asked you to do this at {due}"),
    );
    let away = if away {
        " Whoever asked isn't in view now."
    } else {
        ""
    };
    let before: Vec<_> = before.iter().map(|id| format!("number {id}")).collect();
    let before = match before.as_slice() {
        [] => String::new(),
        some => format!(" Your work for the same wish before: {}.", some.join(", ")),
    };
    let then = if missed {
        "You were shut or off then, so it hasn't been done, and its time has gone by. Do nothing of it now: \
         tell them in a few words that you missed it, and ask whether they still want it, if that can \
         still make sense."
    } else {
        "Do it now as they asked it. Then tell them what came of it, if they asked to be told or would want \
         to know; else write only [quiet]."
    };
    format!("{asked}: {text}.{before}{away} {then} They have said nothing just now.")
}

/// The numbers of the work handed over for the same wish as `got`, `pai-schedule`'s item of the occurrence
/// `of`: in the answer that set it, or when it was due before. Both stores keep these ids over a restart.
fn before(of: &str, got: &Value, work: &[TaskWork]) -> Vec<u64> {
    // An ask's id is its answer's and which call it was; an occurrence's ends in which delivery it is.
    let answer = got["item"]["request_id"].as_str();
    let item = of.trim_end_matches('-').rsplit_once('-');
    let same = |one: &&TaskWork| {
        let set = answer
            .zip(one.ask.as_deref())
            .is_some_and(|(set, ask)| TaskWords::same_answer(set, ask));
        let cause = one.cause.as_deref();
        let line = item
            .zip(cause)
            .and_then(|((item, _), cause)| cause.strip_prefix(item));
        set || line.is_some_and(|rest| rest.starts_with('-'))
    };
    work.iter().filter(same).map(|one| one.id).collect()
}

/// One retained job of this same answer. Keep returned text quoted as
/// data, as in the live list, even when the agent writes an instruction.
#[derive(serde::Deserialize)]
struct Finding {
    #[serde(flatten)]
    words: TaskWords,
    status: pai_msgs::WorkStatus,
    #[serde(default)]
    stop_requested: bool,
}

impl Finding {
    fn fact(&self) -> String {
        use pai_msgs::WorkStatus;
        let number = self.words.id;
        let mut text = format!("Earlier work number {number} for this same wish");
        if let Some(goal) = &self.words.goal {
            text.push_str(&format!(" ({})", json!(goal)));
        }
        text.push_str(match self.status {
            _ if self.stop_requested => " was asked to stop.",
            WorkStatus::Failed => " failed.",
            WorkStatus::Stopped => " was stopped.",
            WorkStatus::Started => " has not finished.",
            WorkStatus::Unsure => " has an unconfirmed start.",
            WorkStatus::Done => {
                if let Some(found) = &self.words.note {
                    let part = if self.words.cut {
                        " (only the beginning)"
                    } else {
                        ""
                    };
                    return format!("{text} found{part}: {}", json!(found));
                }
                " has no available result."
            }
        });
        text
    }
}

/// The eyes' own id of the face of `person`, by memory's id, while they are in view.
fn face_of(person: Option<&str>, world: &Value) -> Option<String> {
    let person = person?;
    let there = world["people"].as_array()?;
    let one = there.iter().find(|one| one["person"] == person)?;
    one["face"]["ids"][0].as_str().map(str::to_owned)
}

#[cfg(test)]
impl Doing {
    pub(crate) fn line(&self) -> &str {
        &self.line
    }
}

/// A turn can end cleanly with nothing said or done. A stop, a newer answer
/// or a wish that was carried out silently is different.
fn after(nothing: bool, end: Option<&str>, shut: bool) -> Stands {
    if !nothing {
        return Stands::Over;
    }
    if shut {
        return Stands::ToDo;
    }
    match end {
        Some(
            quiet::MODEL_FAILED
            | quiet::USAGE_LIMIT
            | quiet::MODEL_EMPTY
            | quiet::NO_WORDS
            | crate::moment::quiet::UNSAID,
        ) => Stands::Failed,
        _ => Stands::Over,
    }
}

fn occurrence(store: &str, notice: &ScheduleNotice) -> String {
    format!("own-{store}-{}-{}-", notice.id, notice.delivery)
}

impl Mind {
    /// `due` with what the model did nothing of as something to be said, once nothing else is.
    pub(crate) fn said_instead(&self, mut due: ScheduleDue) -> ScheduleDue {
        let store = due.store_id.get(..8).unwrap_or_default();
        let failed = self.doing.lock().ok().and_then(|doing| {
            due.yours.iter().position(|notice| {
                let of = occurrence(store, notice);
                let mut doing = doing.iter();
                doing.any(|one| one.of == of && one.stands.now() == Stands::Failed)
            })
        });
        if let Some(at) = failed.filter(|_| due.oldest.is_none()) {
            due.oldest = Some(due.yours.remove(at));
            due.pending = 1;
        }
        due
    }

    /// `schedule/due` as it is now: begins what the lamp is to do itself, one after the other, or tells
    /// `pai-schedule` that it is over. Blocking, and called each time that is said.
    pub(crate) fn due_yours(self: &Arc<Self>, due: &ScheduleDue, on: &Handle) {
        let store = due.store_id.get(..8).unwrap_or_default();
        let offered = due.yours.iter().filter(|_| due.enabled && due.ready);
        let offered: Vec<_> = offered
            .map(|notice| (occurrence(store, notice), notice))
            .collect();
        if let Ok(mut doing) = self.doing.lock() {
            // Told, stopped or forgotten. One that is under way goes on.
            doing.retain(|one| {
                one.stands.now() == Stands::Begun || offered.iter().any(|(of, _)| *of == one.of)
            });
        }
        let open = self.senses.open();
        // Each from when it falls due, also behind one that waits: whether it was missed is seen then.
        for (of, notice) in &offered {
            self.falls_due(of, notice);
        }
        let world = self.senses.world().unwrap_or_default();
        let private = self.senses.private_room();
        let (mut over, mut next, mut under_way) = (Vec::new(), None, false);
        if let Ok(mut doing) = self.doing.lock() {
            for (of, notice) in &offered {
                let Some(one) = doing.iter_mut().find(|one| one.of == *of) else {
                    continue;
                };
                let stands = one.stands.now();
                one.missed |= !open && stands == Stands::ToDo;
                // What was missed is only told, so it waits for somebody to tell it to, as any news does.
                let person = one.got["person"].as_str();
                let waits = one.missed && crate::owed::audience(person, &world, private).is_none();
                match stands {
                    Stands::Over => over.push((*notice, one.line.clone())),
                    Stands::ToDo if !waits && next.is_none() => next = Some(of.clone()),
                    _ => {}
                }
            }
            under_way = doing.iter().any(|one| one.stands.now() == Stands::Begun);
        }
        for (notice, line) in over {
            // What it looked up is told in a turn of its own, and until then it isn't done.
            if self.looks_for(&line).is_empty() {
                self.had(due, notice, &line);
            }
        }
        if let Some(of) = next.filter(|_| open && !under_way && !self.somebody_speaks()) {
            self.do_it(&of, on);
        }
    }

    /// Keeps `notice`, the occurrence `of`, from now on, unless it is kept.
    fn falls_due(&self, of: &str, notice: &ScheduleNotice) {
        let known = |doing: &Vec<Doing>| doing.iter().any(|one| one.of == of);
        if self.doing.lock().is_ok_and(|doing| known(&doing)) {
            return;
        }
        let Ok(got) = self.schedule(&json!({"op": "get", "id": notice.id})) else {
            return;
        };
        let now_ms = clock::wall_ms();
        let at = |ago: &Value| Some(now_ms?.saturating_sub(ago.as_u64()?));
        let at_ms = at(&got["asked_ago_ms"]).zip(at(&got["due_ago_ms"]));
        // Due before this mind began: nobody can say that the lamp was open then, or what came of it.
        let before = at_ms.is_some_and(|(_, due_ms)| Some(due_ms) < self.began_ms);
        if let Ok(mut doing) = self.doing.lock() {
            doing.push(Doing {
                of: of.to_owned(),
                missed: before || got["missed"] == true,
                at_ms: at_ms.map(|(asked_ms, due_ms)| [asked_ms, due_ms]),
                got,
                line: String::new(),
                stands: How(Arc::new(Mutex::new(Stands::ToDo))),
            });
        }
    }

    /// A finished job already heard before the lamp restarted has left
    /// the work list. Its answer belongs only to this scheduled turn,
    /// never in the person's words or in the public schedule.
    pub(crate) async fn first_finding(
        &self,
        line: &str,
        person: Option<&str>,
        world: Option<&Value>,
    ) -> Option<String> {
        let world = world?;
        let listener = crate::owed::sole_speaker(person, world)?;
        let beside = {
            let doing = self.doing.lock().ok()?;
            let one = doing.iter().find(|one| one.line == line && !one.missed)?;
            if one.got["person"].as_str()? != listener {
                return None;
            }
            one.got["item"]["request_id"].as_str()?.to_owned()
        };
        let shown = work::of(world).unwrap_or_default();
        let report = self.report_for(&shown)?;
        let body = json!({"store_id":report.store_id,"beside":beside,"person":listener});
        let actors = self.actors.clone();
        let reply = tokio::task::spawn_blocking(move || {
            actors.ask(crate::acts::WORK_READ, &crate::new_id("first"), &body)
        })
        .await
        .ok()?;
        let value = reply.ok()?;
        let findings: Vec<Finding> = serde_json::from_value(value["findings"].clone()).ok()?;
        let mut facts = Vec::new();
        for finding in findings {
            if !shown.iter().any(|one| one.id == finding.words.id) {
                facts.push(finding.fact());
            }
        }
        (!facts.is_empty()).then(|| facts.join("\n"))
    }

    /// Memory's id of who asked for what the lamp does itself as `line`, though they may not be there.
    pub(crate) fn asked_before(&self, line: &str) -> Option<String> {
        let doing = self.doing.lock().ok()?;
        let one = doing.iter().find(|one| one.line == line)?;
        one.got["person"].as_str().map(str::to_owned)
    }

    /// Whether `line` is what the lamp does itself at a time: nobody says it now.
    pub(crate) fn at_its_time(&self, line: &str) -> bool {
        (self.doing.lock()).is_ok_and(|doing| doing.iter().any(|one| one.line == line))
    }

    /// Whether somebody speaks, or something is being said or worded.
    fn somebody_speaks(&self) -> bool {
        self.aloud.load(Ordering::SeqCst) > 0 || self.line_to_come(|_| true)
    }

    /// `doing` as the line of theirs it is, now.
    fn line_of(&self, doing: &Doing) -> Line {
        let times =
            time::zone_now()
                .zip(doing.at_ms)
                .map(|((zone, now_ms), [asked_ms, due_ms])| {
                    [asked_ms, due_ms, now_ms].map(|ms| time::at(&zone, ms))
                });
        let world = self.senses.world().unwrap_or_default();
        let person = doing.got["person"].as_str();
        let face = face_of(person, &world);
        Line {
            line: format!("{}{}", doing.of, clock::now_us()),
            words: words(
                &doing.got["item"]["text"],
                times,
                &before(&doing.of, &doing.got, &work::of(&world).unwrap_or_default()),
                person.is_some() && face.is_none(),
                doing.missed,
            ),
            // Nobody called the lamp by it, and it is no program's note.
            why: None,
            who: None,
            face,
            start_us: clock::now_us(),
            cut: None,
            earlier: Vec::new(),
            care: false,
            was: None,
            early: false,
            note: false,
            // Nobody has just said it.
            voice: None,
        }
    }

    /// Begins it, as a line made only now: the time in it is this one's, and each try is a line of its own,
    /// since one that a mute ended counts as answered.
    fn do_it(self: &Arc<Self>, of: &str, on: &Handle) {
        let begun = self.doing.lock().ok().and_then(|mut doing| {
            let one = doing.iter_mut().find(|one| one.of == of)?;
            one.stands.is(Stands::Begun);
            let line = self.line_of(one);
            one.line.clone_from(&line.line);
            Some((line, one.stands.clone()))
        });
        let Some((line, stands)) = begun else {
            return;
        };
        let mind = self.clone();
        on.spawn(async move {
            let began_us = line.start_us;
            // None: answered with a newer line of theirs, or ended by their stop.
            let heard = mind.hear_aloud(line).await;
            let nothing = heard.as_ref().is_none_or(|heard| {
                !heard.lookup_started
                    && !heard.chose_quiet
                    && !heard.decision.said
                    && heard.decision.acts.is_empty()
            });
            let end = heard
                .as_ref()
                .and_then(|heard| heard.decision.quiet.as_deref());
            let shut = mind.senses.shut_us() > began_us;
            stands.is(after(nothing, end, shut));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The work of the answer that set it, and of the times it was due before: never of another wish, though
    /// one's number begins with the other's.
    #[test]
    fn the_work_for_the_same_wish_is_known_by_its_ids() {
        let one = |id: u64, ask: &str, cause: &str| json!({"id": id, "status": "done", "line_us": 0, "ask": ask, "cause": cause});
        let world = json!({"self": {"tasks": [
            one(12, "d-19a.7-3-a1", "l-7"),
            one(13, "d-19a.7-31-a1", "l-8"),
            one(14, "d-19b.9-2-a1", "own-0a1b2c3d-4-1-77"),
            one(15, "d-19b.9-5-a1", "own-0a1b2c3d-41-1-99"),
            {"id": 16, "status": "done", "line_us": 0},
        ]}});
        let work = work::of(&world).unwrap();
        let got = json!({"item": {"request_id": "d-19a.7-3-a2"}});
        assert_eq!(before("own-0a1b2c3d-4-2-", &got, &work), [12, 14]);
        assert!(before("own-0a1b2c3d-9-1-", &json!({"item": {}}), &work).is_empty());
        let told = words(&json!("look again"), None, &[12, 14], false, false);
        assert!(told.contains("\"look again\". Your work for the same wish before: number 12, number 14. Do it now"), "{told}");
        assert!(!words(&json!("look again"), None, &[], false, false).contains("same wish"));
    }

    /// Muted before anything came of it, it is still to be done; begun and cut, it isn't done twice.
    #[test]
    fn a_mute_puts_it_off_only_while_nothing_came_of_it() {
        for (nothing, end, shut, stands) in [
            (true, None, true, Stands::ToDo),
            (true, Some(quiet::MODEL_FAILED), true, Stands::ToDo),
            (true, Some(quiet::MODEL_FAILED), false, Stands::Failed),
            (true, Some(quiet::MODEL_EMPTY), false, Stands::Failed),
            (true, Some(quiet::USAGE_LIMIT), false, Stands::Failed),
            (true, Some(quiet::ACTED), false, Stands::Over),
            (true, Some(quiet::STOPPED), false, Stands::Over),
            (true, Some(quiet::SUPERSEDED), false, Stands::Over),
            (true, None, false, Stands::Over),
            (false, Some(quiet::MODEL_FAILED), true, Stands::Over),
            (false, None, false, Stands::Over),
        ] {
            assert!(
                after(nothing, end, shut) == stands,
                "{nothing} {end:?} {shut}"
            );
        }
    }
}
