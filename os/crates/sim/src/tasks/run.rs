//! The stand-in's starts for Brain v3's minds, as pai-tasks takes them
//! (`crates/tasks/src/runtime/bus_tasks.rs`, `start` and `tell`): work and a skill
//! are asked for on `tasks/request` (contract 0.217), weighed as pai-tasks weighs
//! them, and start at once with their `words`, with nothing prepared before them.
//! Each ask ends with one end of the tasks (`what: run`): a refused one is
//! `dropped` with its code; one that began is told as a task (`agent/step`,
//! `tasks/status`) and, once that has ended, told `did`, or `cut` when it was
//! stopped, or `failed` with `--tasks-fail`.
use super::{Store, reply, tell};
use pai_bus::{Bus, Publisher};
use pai_ipc::act_ends::ActEnds;
use pai_ipc::start_asks::{Starts, Weighed};
use pai_msgs::{Actor, RobotOutcome, TasksRequest, Went};
use serde_json::json;
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// One ask: its id, the line it came from and when it came, on the outcomes' clock.
struct Ask {
    id: String,
    cause: Option<String>,
    began_us: u64,
    task: Option<u64>,
}

/// An ask whose task was told, and how it ended ([`super::Work`]'s `stands`).
type Did = (String, u8);

/// The asks, their ends' publisher and the asks whose task is being told.
pub(super) struct Door {
    outcomes: ActEnds,
    clock: Bus,
    told: (Sender<Did>, Receiver<Did>),
    asks: Vec<Ask>,
    starts: Starts,
}

impl Door {
    /// `tasks/request` and the asks' ends on `outcomes`, stamped with its clock when that is the
    /// scene's.
    pub(super) fn new(outcomes: &Bus) -> io::Result<Self> {
        let mut ends = ActEnds::on(outcomes, "tasks")?;
        if outcomes.this_boot() == Some(crate::scene::BOOT_ID) {
            ends.stamp_monotonic_clock();
        }
        let asks =
            outcomes.subscribe_typed(TasksRequest::TOPIC, "tasks_starts", TasksRequest::TYPE)?;
        let starts = Starts::open(asks, outcomes, |bus, topic, kind, _| {
            bus.subscribe_typed(topic, "tasks_starts", kind)
        })?;
        Ok(Self {
            starts,
            outcomes: ends,
            clock: outcomes.clone(),
            told: channel(),
            asks: Vec::new(),
        })
    }

    /// One look: runs whose news has ended are told so, and what is asked for is
    /// taken or refused. Whether anything was done.
    pub(super) fn tick(
        &mut self,
        store: &Mutex<Store>,
        steps: &Arc<Mutex<Publisher>>,
        status: &Arc<Mutex<Publisher>>,
    ) -> bool {
        let mut busy = false;
        while let Ok((id, how)) = self.told.1.try_recv() {
            busy = true;
            let (went, why) = match how {
                super::STOPPED => (Went::Cut, Some("cancelled")),
                super::FAILED => (Went::Failed, Some("failed")),
                _ => (Went::Did, None),
            };
            if let Some(at) = self.asks.iter().position(|ask| ask.id == id) {
                let ask = self.asks.swap_remove(at);
                self.tell(&ask, went, why);
            }
        }
        for asked in self.starts.look(self.clock.now().monotonic_us) {
            busy = true;
            self.start(asked, store, steps, status);
        }
        busy
    }

    /// Tells how started work goes, and its one end.
    fn follow(
        &mut self,
        ask: Ask,
        (task, work): (u64, super::Work),
        steps: &Arc<Mutex<Publisher>>,
        status: &Arc<Mutex<Publisher>>,
    ) {
        let told = self.told.0.clone();
        let ended = ask.id.clone();
        self.asks.push(Ask {
            task: Some(task),
            ..ask
        });
        tell(task, work, steps.clone(), status.clone(), move |how| {
            let _ = told.send((ended, how));
        });
    }

    /// Work or a skill asked for: no offer before it, so its words are the work.
    fn start(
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
            task: None,
        };
        // The same receipt as the lamp's, before any decision on the ask.
        if self.outcomes.tells_again(&ask.id) || self.asks.iter().any(|one| one.id == ask.id) {
            return;
        }
        if !self.outcomes.holds().keeps(pai_msgs::ActHeldAsk {
            id: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Tasks,
            what: "run".into(),
            at_us: ask.began_us.max(1),
        }) {
            return self.tell(&ask, Went::Dropped, Some("busy"));
        }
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
                    && work.skill == asked.skill
                    && work.text == asked.words
            });
        if own_under_way {
            eprintln!("pai-sim: --tasks: {topic} answered: that work is under way");
            return self.tell(&ask, Went::Dropped, Some("already_under_way"));
        }
        let place = match &asked.skill {
            Some(_) => Ok(pai_msgs::ROBOT.to_owned()),
            None => super::place(store, asked.on.as_deref()),
        };
        let on = match place {
            Ok(on) => on,
            Err(why) => {
                eprintln!("pai-sim: --tasks: {topic} refused: {why}");
                return self.tell(&ask, Went::Dropped, Some(why));
            }
        };
        // Nor does the lamp's own begin while a person's job holds that agent (its engine's
        // `persons_work_under_way`).
        let persons_under_way = asked.cause.is_none()
            && (store.lock().expect("store").started.values()).any(|work| {
                work.going()
                    && work.cause.is_some()
                    && work.skill.is_none()
                    && work.on.as_deref() == Some(on.as_str())
            });
        if persons_under_way {
            eprintln!("pai-sim: --tasks: {topic} answered: a person's work holds that agent");
            return self.tell(&ask, Went::Dropped, Some("persons_work_under_way"));
        }
        let mut start = json!(asked);
        start["op"] = json!("prepare");
        start["text"] = start["words"].take();
        let offered = reply(&start, true, store, |_, _| {});
        let mut confirm = json!({"op": "confirm", "ask": asked.id, "id": offered["id"],
            "prepared_digest": offered["prepared_digest"], "skill": asked.skill,
            "on": on, "line_us": asked.line_us, "tell": asked.tell, "then": asked.handover.then,
            "for_person": asked.handover.for_person});
        if let Some(cause) = asked.cause {
            confirm["cause"] = json!(cause);
        }
        let mut started = None;
        reply(&confirm, true, store, |task, work| {
            started = Some((task, work));
        });
        match started {
            Some(work) => {
                eprintln!("pai-sim: --tasks: {topic} answered: a run begins");
                self.follow(ask, work, steps, status);
            }
            None => self.tell(&ask, Went::Dropped, Some("refused")),
        }
    }

    /// The ask's one end on `act/progress`, as pai-tasks' `tell` says it.
    fn tell(&mut self, ask: &Ask, went: Went, why: Option<&str>) {
        let at_us = self.clock.now().monotonic_us;
        let outcome = RobotOutcome {
            ask: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Tasks,
            what: "run".to_owned(),
            outcome: went,
            // A completed job changed from asked to done. Its words stay with the job.
            effect: (went == Went::Did && ask.task.is_some()).then_some(pai_msgs::Effect::Changed),
            changes: Vec::new(),
            why: why.filter(|why| pai_msgs::is_code(why)).map(str::to_owned),
            by: None,
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(ask.began_us) / 1_000,
            undone: Vec::new(),
            heard: None,
        };
        if outcome.check().is_ok() && self.outcomes.tell_for(at_us, &outcome, ask.task).is_err() {
            eprintln!("pai-sim: --tasks: how a run went was not said");
        }
    }
}

#[cfg(test)]
mod tests;
