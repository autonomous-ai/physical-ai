//! The stand-in's `tasks/run` for Brain v3's mind, as pai-tasks serves it
//! (`crates/tasks/src/runtime/bus_tasks.rs`, `goal` and `tell`): a goal is a
//! `confirm` of work the action layer prepared, taken only from `pai-act.service`.
//! Each goal is an ask, and ends with one `robot/outcome` of the tasks
//! (`what: run`): its `ask` the goal's call id, its `cause` the confirm's.
//! A confirm the stand-in refuses is `dropped` with its code; a confirmed one
//! is told as a task (`tasks/step`, `tasks/status`) and, once that has ended,
//! finished `succeeded` and told `did`, or `cancelled` and `cut` when it was
//! stopped. A goal that names a `skill` (contract 0.201) starts at once with its
//! `words`, with nothing prepared before it, and its number is the first word on
//! how it goes. The mind never cancels a run (it is
//! no caller of `tasks/cancel`), so a cancel is not served.
use super::{RUN, Store, reply, tell};
use pai_bus::action::{Goal, Outcome, Server};
use pai_bus::{Bus, Publisher};
use pai_msgs::{Actor, RobotOutcome, Went};
use serde_json::json;
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// One goal as an ask: its id (the goal's call id), its cause (the
/// confirm's, when it is an id) and when it came, on the outcomes' clock.
struct Ask {
    id: String,
    cause: Option<String>,
    began_us: u64,
}

/// A goal whose task was told, and whether it did what it was asked.
type Did = (String, bool);

/// The goal server, the outcomes' publisher and the goals whose task is
/// being told.
pub(super) struct Door {
    server: Server,
    outcomes: Publisher,
    clock: Bus,
    told: (Sender<Did>, Receiver<Did>),
    asks: Vec<(String, Ask)>,
}

impl Door {
    /// The goals of `server` (`tasks/run`, as pai-tasks binds it), and
    /// `robot/outcome` on `outcomes`, stamped with its clock when that is the
    /// scene's.
    pub(super) fn new(server: Server, outcomes: &Bus) -> io::Result<Self> {
        let mut publisher = outcomes.publisher_declared(
            RobotOutcome::TOPIC,
            &RobotOutcome::declaration(),
            "tasks",
        )?;
        if outcomes.this_boot() == Some(crate::scene::BOOT_ID) {
            publisher.stamp_monotonic_clock();
        }
        Ok(Self {
            server,
            outcomes: publisher,
            clock: outcomes.clone(),
            told: channel(),
            asks: Vec::new(),
        })
    }

    /// One look: runs whose news has ended are finished and told `did`, and
    /// a new goal is taken or refused. Whether anything was done.
    pub(super) fn tick(
        &mut self,
        store: &Mutex<Store>,
        steps: &Arc<Mutex<Publisher>>,
        status: &Arc<Mutex<Publisher>>,
    ) -> bool {
        let mut busy = false;
        while let Ok((key, stopped)) = self.told.1.try_recv() {
            busy = true;
            let (outcome, state, went, why) = if stopped {
                let why = "cancelled";
                (Outcome::Cancelled, why, Went::Cut, Some(why))
            } else {
                (Outcome::Succeeded, "answered", Went::Did, None)
            };
            let _ = self.server.finish(&key, outcome, &json!({"state": state}));
            if let Some(at) = self.asks.iter().position(|(k, _)| *k == key) {
                let (_, ask) = self.asks.swap_remove(at);
                self.tell(&ask, went, why);
            }
        }
        if let Ok(Some(goal)) = self.server.recv_goal(std::time::Duration::ZERO) {
            busy = true;
            self.take(goal, store, steps, status);
        }
        busy
    }

    fn take(
        &mut self,
        goal: Goal,
        store: &Mutex<Store>,
        steps: &Arc<Mutex<Publisher>>,
        status: &Arc<Mutex<Publisher>>,
    ) {
        let mut confirm = goal.body.clone();
        // As pai-tasks: a goal refused before its confirm is read names no cause.
        let mut ask = Ask {
            id: goal.call_id.clone(),
            cause: None,
            began_us: self.clock.now().monotonic_us,
        };
        let Some(fields) = confirm.as_object_mut() else {
            self.refuse(goal, &ask, "bad_request");
            return;
        };
        if fields.entry("op").or_insert(json!("confirm")) != "confirm" {
            self.refuse(goal, &ask, "wrong_operation");
            return;
        }
        ask.cause = confirm["cause"]
            .as_str()
            .filter(|cause| pai_msgs::is_id(cause))
            .map(str::to_owned);
        // A skill is asked for by name: no offer before it, so its words are the work.
        if confirm.get("skill").is_some() {
            let mut offered = json!({"op": "prepare", "text": confirm["words"]});
            if confirm["person"].is_string() {
                offered["person"] = confirm["person"].clone();
            }
            let offered = reply(&offered, true, store, |_, _| {});
            confirm["id"] = offered["id"].clone();
            confirm["prepared_digest"] = offered["prepared_digest"].clone();
        }
        let mut started = None;
        let answer = reply(&confirm, true, store, |task, work| {
            started = Some((task, work));
        });
        let Some((task, work)) = started else {
            let code = answer["error"].as_str().unwrap_or("refused").to_owned();
            self.refuse(goal, &ask, &code);
            return;
        };
        match self.server.accept(goal) {
            Ok(key) => {
                eprintln!("pai-sim: --tasks: {RUN} answered: a run begins");
                let _ = self.server.feedback(&key, &json!({"id": task}));
                let told = self.told.0.clone();
                let ended = key.clone();
                self.asks.push((key, ask));
                tell(task, work, steps.clone(), status.clone(), move |stopped| {
                    let _ = told.send((ended, stopped));
                });
            }
            // Confirmed, and the goal not taken: as pai-tasks, the work may
            // run anyway, so it is `failed`, `uncertain`.
            Err(_) => self.tell(&ask, Went::Failed, Some("uncertain")),
        }
    }

    fn refuse(&mut self, goal: Goal, ask: &Ask, code: &str) {
        eprintln!("pai-sim: --tasks: {RUN} refused: {code}");
        let _ = self.server.refuse(goal, code);
        self.tell(ask, Went::Dropped, Some(code));
    }

    /// The ask's one `robot/outcome`, as pai-tasks' `tell` says it.
    fn tell(&mut self, ask: &Ask, went: Went, why: Option<&str>) {
        let at_us = self.clock.now().monotonic_us;
        let outcome = RobotOutcome {
            ask: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Tasks,
            what: "run".to_owned(),
            outcome: went,
            why: why.filter(|why| pai_msgs::is_code(why)).map(str::to_owned),
            by: None,
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(ask.began_us) / 1_000,
            undone: Vec::new(),
            heard: None,
        };
        if outcome.check().is_ok() && self.outcomes.publish_json(at_us, &outcome).is_err() {
            eprintln!("pai-sim: --tasks: a run's robot/outcome was not said");
        }
    }
}

#[cfg(test)]
mod tests;
