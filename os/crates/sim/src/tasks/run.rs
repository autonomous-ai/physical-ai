//! The stand-in's `tasks/run` for Brain v3's mind, as pai-tasks serves it
//! (`crates/tasks/src/runtime/bus_tasks.rs`, `goal` and `tell`): a goal is a
//! `confirm` of work the action layer prepared, taken only from `pai-act.service`.
//! Each goal is an ask, and ends with one `robot/outcome` of the tasks
//! (`what: run`): its `ask` the goal's call id, its `cause` the confirm's.
//! A confirm the stand-in refuses is `dropped` with its code; a confirmed one
//! is told as a task (`agent/step`, `tasks/status`) and, once that has ended,
//! finished `succeeded` and told `did`, or `cancelled` and `cut` when it was
//! stopped, or `failed` with `--tasks-fail`. A skill is asked for on `tasks/request` (contract 0.217), weighed as
//! pai-tasks weighs it, and starts at once with its `words`, with nothing
//! prepared before it. The mind never cancels a run (it is
//! no caller of `tasks/cancel`), so a cancel is not served.
use super::{RUN, Store, reply, tell};
use pai_bus::action::{Goal, Outcome, Server};
use pai_bus::{Bus, Publisher};
use pai_ipc::start_asks::{Starts, Weighed};
use pai_msgs::{Actor, RobotOutcome, TasksRequest, Went};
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

/// A goal whose task was told, and how it ended ([`super::Work`]'s `stands`).
type Did = (String, u8);

/// The goal server, the outcomes' publisher and the goals whose task is
/// being told.
pub(super) struct Door {
    server: Server,
    outcomes: Publisher,
    clock: Bus,
    told: (Sender<Did>, Receiver<Did>),
    asks: Vec<(String, Ask)>,
    starts: Starts,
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
        let asks =
            outcomes.subscribe_typed(TasksRequest::TOPIC, "tasks_starts", TasksRequest::TYPE)?;
        let starts = Starts::open(asks, outcomes, |bus, topic, kind, _| {
            bus.subscribe_typed(topic, "tasks_starts", kind)
        })?;
        Ok(Self {
            starts,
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
        while let Ok((key, how)) = self.told.1.try_recv() {
            busy = true;
            let (outcome, state, went, why) = match how {
                super::STOPPED => {
                    let why = "cancelled";
                    (Outcome::Cancelled, why, Went::Cut, Some(why))
                }
                super::FAILED => (Outcome::Failed, "failed", Went::Failed, Some("failed")),
                _ => (Outcome::Succeeded, "answered", Went::Did, None),
            };
            let _ = self.server.finish(&key, outcome, &json!({"state": state}));
            if let Some(at) = self.asks.iter().position(|(k, _)| *k == key) {
                let (_, ask) = self.asks.swap_remove(at);
                self.tell(&ask, went, why);
            }
        }
        for asked in self.starts.look(self.clock.now().monotonic_us) {
            busy = true;
            self.skill(asked, store, steps, status);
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
                self.follow(key, ask, (task, work), steps, status);
            }
            // Confirmed, and the goal not taken: as pai-tasks, the work may
            // run anyway, so it is `failed`, `uncertain`.
            Err(_) => self.tell(&ask, Went::Failed, Some("uncertain")),
        }
    }

    /// Tells how started work goes, and its one end under `key`.
    fn follow(
        &mut self,
        key: String,
        ask: Ask,
        (task, work): (u64, super::Work),
        steps: &Arc<Mutex<Publisher>>,
        status: &Arc<Mutex<Publisher>>,
    ) {
        let told = self.told.0.clone();
        let ended = key.clone();
        self.asks.push((key, ask));
        tell(task, work, steps.clone(), status.clone(), move |how| {
            let _ = told.send((ended, how));
        });
    }

    /// A skill asked for by name: no offer before it, so its words are the work.
    fn skill(
        &mut self,
        (asked, may): Weighed,
        store: &Mutex<Store>,
        steps: &Arc<Mutex<Publisher>>,
        status: &Arc<Mutex<Publisher>>,
    ) {
        let topic = TasksRequest::TOPIC;
        let ask = Ask {
            id: asked.id.clone(),
            cause: asked.cause.clone(),
            began_us: self.clock.now().monotonic_us,
        };
        if let Err(why) = may {
            eprintln!("pai-sim: --tasks: {topic} refused: {why}");
            return self.tell(&ask, Went::Dropped, Some(why));
        }
        // The lamp's own work asked for again word for word is that work, as pai-tasks answers it
        // (its engine's `own_under_way`).
        let own_under_way = asked.cause.is_none()
            && (store.lock().expect("store").started.values()).any(|work| {
                work.going()
                    && work.cause.is_none()
                    && work.skill.as_ref() == Some(&asked.skill)
                    && work.text == asked.words
            });
        if own_under_way {
            eprintln!("pai-sim: --tasks: {topic} answered: that work is under way");
            return self.tell(&ask, Went::Dropped, Some("already_under_way"));
        }
        let mut start = json!(asked);
        start["op"] = json!("prepare");
        start["text"] = start["words"].take();
        let offered = reply(&start, true, store, |_, _| {});
        let mut confirm = json!({"op": "confirm", "ask": asked.id, "id": offered["id"],
            "prepared_digest": offered["prepared_digest"], "skill": asked.skill,
            "line_us": asked.line_us});
        if let Some(cause) = asked.cause {
            confirm["cause"] = json!(cause);
        }
        let mut started = None;
        reply(&confirm, true, store, |task, work| {
            started = Some((task, work));
        });
        match started {
            Some(work) => {
                eprintln!("pai-sim: --tasks: {topic} answered: a skill begins");
                self.follow(format!("{topic}/{}", ask.id), ask, work, steps, status);
            }
            None => self.tell(&ask, Went::Dropped, Some("refused")),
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
