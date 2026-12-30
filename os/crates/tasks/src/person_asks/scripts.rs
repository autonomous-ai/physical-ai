//! A script can finish successfully while its prepared change still waits
//! for an answer. Only control, with the exact live run, may open that question.
use super::{Asked, Asks, Said};
use crate::skill_task::HandOver;
use pai_msgs::{TaskWork, TasksProgress, WorkStatus};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

struct Caller {
    skill: String,
    cause: String,
    person: Option<String>,
    line_us: u64,
    cancelled: Arc<AtomicBool>,
    revoked: AtomicBool,
    claimed: AtomicBool,
}

static RUNS: Mutex<BTreeMap<String, Arc<Caller>>> = Mutex::new(BTreeMap::new());

pub(crate) struct Bound(String, bool);
impl Bound {
    pub(crate) fn end(mut self, ok: bool) {
        self.1 = ok;
    }
}
impl Drop for Bound {
    fn drop(&mut self) {
        if let Ok(mut runs) = RUNS.lock()
            && let Some(caller) = runs.remove(&self.0)
            && !self.1
        {
            caller.revoked.store(true, Ordering::Release);
        }
    }
}

pub(crate) fn revoke(run: &str) {
    if let Ok(runs) = RUNS.lock()
        && let Some(c) = runs.get(run)
    {
        c.revoked.store(true, Ordering::Release);
    }
}

pub(crate) fn forget() {
    if let Ok(mut runs) = RUNS.lock() {
        for c in runs.values() {
            c.revoked.store(true, Ordering::Release);
        }
        runs.clear();
    }
}

pub(crate) fn bind(hand: &HandOver, run: &str, cancelled: &Arc<AtomicBool>) -> Option<Bound> {
    let cause = hand.cause.as_ref()?;
    if !pai_msgs::is_id(cause)
        || hand.watch
        || hand
            .person
            .as_deref()
            .is_some_and(|p| !pai_msgs::known::is_person_id(p))
    {
        return None;
    }
    let mut runs = RUNS.lock().ok()?;
    if runs.contains_key(run) {
        return None;
    }
    runs.insert(
        run.into(),
        Arc::new(Caller {
            skill: hand.skill.clone(),
            cause: cause.clone(),
            person: hand.person.clone(),
            line_us: hand.line_us.unwrap_or_else(pai_bus::monotonic_us),
            cancelled: cancelled.clone(),
            revoked: false.into(),
            claimed: false.into(),
        }),
    );
    Some(Bound(run.into(), false))
}

pub(super) struct Pending {
    run: String,
    caller: Arc<Caller>,
    until_us: u64,
}
impl Pending {
    fn active(&self) -> bool {
        !self.caller.revoked.load(Ordering::Acquire)
            && !self.caller.cancelled.load(Ordering::Acquire)
    }

    fn live(&self) -> bool {
        self.active() && pai_bus::monotonic_us() < self.until_us
    }
    fn work(&self, id: u64) -> TaskWork {
        let who = &self.caller;
        TaskWork {
            id,
            status: WorkStatus::Started,
            cause: Some(who.cause.clone()),
            line_us: who.line_us,
            person: who.person.clone(),
            skill: Some(who.skill.clone()),
            goal: TaskWork::shown(&who.skill),
            note: None,
            ask: None,
            waits_for: None,
            blocked_by: None,
            on: None,
            why: None,
            untold: None,
            asks: None,
            then: None,
            ended_boot_ms: None,
            for_person: None,
            tell: false,
            stop_requested: false,
        }
    }
}

impl Asks {
    pub(crate) fn ask_run(
        &mut self,
        mut now: TasksProgress,
        run: &str,
        skill: &str,
        until_us: u64,
        (question, say): (&str, &[String]),
        next: impl FnOnce() -> Result<u64, &'static str>,
    ) -> Said {
        let caller = RUNS
            .lock()
            .map_err(|_| "unavailable")?
            .get(run)
            .filter(|c| c.skill == skill)
            .cloned()
            .ok_or("nobody_to_ask")?;
        let pending = Pending {
            run: run.into(),
            caller,
            until_us,
        };
        if !pending.live() {
            return Err("not_running");
        }
        if question.trim().is_empty() {
            return Err("bad_request");
        }
        if pending.caller.claimed.swap(true, Ordering::AcqRel) {
            return Err("asked_already");
        }
        self.follow(&now);
        self.add_runs(&mut now);
        if now.tasks.len() >= pai_msgs::TASK_STATUS_MOST_TASKS {
            return Err("full");
        }
        let id = next()?;
        if !pending.live() {
            return Err("not_running");
        }
        now.tasks.push(pending.work(id));
        now.check().map_err(|_| "bad_request")?;
        let result = self.ask(&now, id, (question, say), pai_bus::monotonic_us())?;
        self.0.get_mut(&id).ok_or("not_asked")?.script = Some(pending);
        Ok(result)
    }

    /// Only the matching pending change can report an outcome. The
    /// readback, answer, run id and service details never enter the store.
    pub(crate) fn receipt(
        &self,
        id: u64,
        word: u64,
        run: &str,
        result: &str,
    ) -> Result<TaskWork, &'static str> {
        let asked = self.one(id, word).ok_or("not_asked")?;
        let p = asked
            .script
            .as_ref()
            .filter(|p| p.run == run)
            .ok_or("not_asked")?;
        let mut work = p.work(id);
        let yes = asked.answer.as_ref().is_some_and(|a| a["yes"] == true);
        work.status = match result {
            "done" if yes => WorkStatus::Done,
            "cancelled" => WorkStatus::Stopped,
            "failed" => WorkStatus::Failed,
            "uncertain" => WorkStatus::Unsure,
            _ => return Err("bad_request"),
        };
        work.untold = Some(word.saturating_add(1));
        Ok(work)
    }

    pub(crate) fn read_for(&mut self, id: u64, word: u64, run: Option<&str>, finish: bool) -> Said {
        let asked = self.one(id, word).ok_or("not_asked")?;
        if asked.script.as_ref().map(|p| p.run.as_str()) != run {
            return Err("not_asked");
        }
        if !finish {
            return self.state(id, word);
        }
        if run.is_none() {
            return self.has_it(id, word);
        }
        self.0.remove(&id);
        Ok(json!({"id":id,"word":word,"finished":true}))
    }
    pub(super) fn add_runs(&self, now: &mut TasksProgress) {
        for (id, asked) in &self.0 {
            if let Some(p) = &asked.script
                && p.live()
                && asked.answer.is_none()
                && now.tasks.len() < pai_msgs::TASK_STATUS_MOST_TASKS
                && !now.tasks.iter().any(|w| w.id == *id)
            {
                now.tasks.push(p.work(*id));
            }
        }
        now.tasks.sort_unstable_by_key(|w| w.id);
    }
    pub(crate) fn forget_runs(&mut self) {
        forget();
        self.0.retain(|_, asked| asked.script.is_none());
    }
    fn waiting(&self) -> impl Iterator<Item = (u64, &Caller)> {
        self.0.iter().filter_map(|(id, a)| {
            let p = a.script.as_ref()?;
            (a.answer.is_none() && p.live()).then_some((*id, p.caller.as_ref()))
        })
    }
    pub(crate) fn for_stop(
        &self,
        mut list: Vec<crate::engine::Recent>,
    ) -> Vec<crate::engine::Recent> {
        list.extend(self.waiting().map(|(task_id, _)| crate::engine::Recent {
            task_id,
            engine: "agent".into(),
            target: crate::runtime::PAI_TARGET.into(),
            watched: false,
            settled: None,
            settled_ago_ms: None,
            told: false,
            told_ago_ms: None,
            reason: None,
            queued: false,
        }));
        list
    }
    pub(crate) fn task(&self, id: u64, person: Option<&str>) -> Option<serde_json::Value> {
        let (_, caller) = self.waiting().find(|(n, _)| *n == id)?;
        let theirs = person.is_some() && caller.person.as_deref() == person;
        Some(json!({"task":{"id":id,"theirs":theirs},"text":theirs.then_some(&caller.skill)}))
    }

    pub(crate) fn stop_run(&mut self, id: u64) -> bool {
        if !self
            .0
            .get(&id)
            .is_some_and(|a| a.script.is_some() && a.answer.is_none())
        {
            return false;
        }
        self.0.remove(&id);
        true
    }
}

impl Asked {
    pub(super) fn live(&self) -> bool {
        // The deadline closes the question. Once answered, control still
        // needs that answer and the same work number to report the outcome.
        self.script.as_ref().is_none_or(|pending| {
            if self.answer.is_some() {
                pending.active()
            } else {
                pending.live()
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn caller() -> HandOver {
        serde_json::from_value(json!({
            "op":"skill_run","skill":"desk","task":"Prepare the mail","run":"scripts/main.py",
            "folder":"/skills/desk","sha256":"a".repeat(64),"grants":["speak"],
            "cause":"line-3","person":"p-1234567890abcdef","line_us":5
        }))
        .unwrap()
    }
    fn work() -> TasksProgress {
        serde_json::from_value(json!({"store_id":"01122334".repeat(4),"tasks":[]})).unwrap()
    }
    fn open(asks: &mut Asks, run: &str, id: u64) -> Said {
        asks.ask_run(
            work(),
            run,
            "desk",
            u64::MAX,
            ("Send the note?", &["Ben".into()]),
            || Ok(id),
        )
    }
    #[test]
    fn script_exit_keeps_only_its_own_question_until_control_finishes() {
        let mut asks = Asks::default();
        let first = bind(&caller(), "first", &Arc::new(false.into())).unwrap();
        let second = bind(&caller(), "second", &Arc::new(false.into())).unwrap();
        let one = open(&mut asks, "first", 7).unwrap()["word"]
            .as_u64()
            .unwrap();
        assert_eq!(open(&mut asks, "first", 9), Err("asked_already"));
        let two = open(&mut asks, "second", 8).unwrap()["word"]
            .as_u64()
            .unwrap();
        first.end(true);
        second.end(true);
        let mut now = work();
        asks.tell(&mut now);
        now.check().unwrap();
        assert_eq!(now.tasks.len(), 2);
        assert_eq!(now.tasks[0].cause.as_deref(), Some("line-3"));
        assert_eq!(now.tasks[0].person.as_deref(), Some("p-1234567890abcdef"));
        assert_eq!(now.tasks[0].waits_for, Some(pai_msgs::WaitsFor::Person));
        assert_eq!(asks.whole(7, one).unwrap()["data"]["say"][0], "Ben");
        assert_eq!(asks.read_for(7, one, None, false), Err("not_asked"));
        assert_eq!(
            asks.read_for(7, one, Some("second"), true),
            Err("not_asked")
        );
        assert_eq!(
            asks.answer((7, one), ("Yes", true), one),
            Err("asked_since")
        );
        asks.answer((7, one), ("Yes", true), one + 1).unwrap();
        assert_eq!(
            asks.read_for(7, one, Some("first"), false).unwrap()["answer"]["yes"],
            true
        );
        assert_eq!(
            asks.read_for(8, two, Some("second"), false).unwrap()["waits"],
            true
        );
        assert!(asks.receipt(8, two, "second", "done").is_err());
        assert!(asks.receipt(7, one, "second", "done").is_err());
        for (result, status) in [
            ("done", WorkStatus::Done),
            ("cancelled", WorkStatus::Stopped),
            ("failed", WorkStatus::Failed),
            ("uncertain", WorkStatus::Unsure),
        ] {
            let receipt = asks.receipt(7, one, "first", result).unwrap();
            assert_eq!(receipt.status, status);
            assert_ne!(receipt.untold, Some(one));
            assert!(receipt.asks.is_none() && receipt.note.is_none());
            let stored = serde_json::to_string(&receipt).unwrap();
            assert!(
                !stored.contains("Ben") && !stored.contains("first") && !stored.contains("Yes")
            );
        }
        assert!(asks.read_for(7, one, Some("first"), true).is_ok());
        assert!(!asks.has(7, one));
        assert_eq!(asks.for_stop(vec![])[0].task_id, 8);
        assert!(asks.task(8, None).unwrap()["text"].is_null());
        assert_eq!(
            asks.task(8, Some("p-1234567890abcdef")).unwrap()["text"],
            "desk"
        );
        assert!(asks.stop_run(8));
        assert!(asks.for_stop(vec![]).is_empty());
        assert_eq!(
            asks.answer((8, two), ("Yes", true), two + 1),
            Err("not_asked")
        );
    }
    #[test]
    fn a_timely_answer_survives_the_deadline_until_the_provider_replies() {
        for (run, yes) in [("slow-yes", true), ("slow-no", false)] {
            let mut asks = Asks::default();
            let bound = bind(&caller(), run, &Arc::new(false.into())).unwrap();
            let word = open(&mut asks, run, 31).unwrap()["word"].as_u64().unwrap();
            bound.end(true);
            asks.answer((31, word), ("reply", yes), word + 1).unwrap();
            asks.0
                .get_mut(&31)
                .unwrap()
                .script
                .as_mut()
                .unwrap()
                .until_us = 0;
            let mut now = work();
            asks.follow(&now);
            asks.tell(&mut now);
            assert!(now.tasks.is_empty());
            assert_eq!(
                asks.read_for(31, word, Some(run), false).unwrap()["answer"]["yes"],
                yes
            );
            assert_eq!(
                asks.answer((31, word), ("again", true), word + 2),
                Err("answered_already")
            );
            assert!(asks.receipt(31, word, "wrong-run", "done").is_err());
            assert_eq!(asks.receipt(31, word, run, "done").is_ok(), yes);
            let result = if yes { "done" } else { "cancelled" };
            let receipt = asks.receipt(31, word, run, result).unwrap();
            assert_eq!(receipt.id, 31);
            assert!(receipt.untold.is_some());
            asks.read_for(31, word, Some(run), true).unwrap();
            assert!(asks.receipt(31, word, run, result).is_err());
        }
    }

    #[test]
    fn cancellation_or_revocation_still_ends_an_answered_run() {
        for run in ["revoke-answered", "cancel-answered"] {
            let mut asks = Asks::default();
            let cancel = Arc::new(AtomicBool::new(false));
            let _bound = bind(&caller(), run, &cancel).unwrap();
            let word = open(&mut asks, run, 32).unwrap()["word"].as_u64().unwrap();
            asks.answer((32, word), ("yes", true), word + 1).unwrap();
            if run == "revoke-answered" {
                revoke(run);
            } else {
                cancel.store(true, Ordering::Release);
            }
            asks.follow(&work());
            assert!(asks.read_for(32, word, Some(run), false).is_err());
            assert!(asks.receipt(32, word, run, "done").is_err());
        }
    }

    #[test]
    fn missing_caller_wrong_skill_stopped_failed_or_expired_runs_get_no_yes() {
        let mut asks = Asks::default();
        let mut nobody = caller();
        nobody.cause = None;
        assert!(bind(&nobody, "nobody", &Arc::new(false.into())).is_none());
        assert_eq!(open(&mut asks, "nobody", 7), Err("nobody_to_ask"));
        for run in ["failed", "killed", "expired", "stopping"] {
            let cancelled = Arc::new(AtomicBool::new(false));
            let bound = bind(&caller(), run, &cancelled).unwrap();
            assert_eq!(
                asks.ask_run(work(), run, "other", u64::MAX, ("Send?", &[]), || Ok(4)),
                Err("nobody_to_ask")
            );
            assert_eq!(
                asks.ask_run(work(), run, "desk", 0, ("Send?", &[]), || Ok(4)),
                Err("not_running")
            );
            let word = open(&mut asks, run, 7).unwrap()["word"].as_u64().unwrap();
            match run {
                "failed" => bound.end(false),
                "expired" => {
                    asks.0
                        .get_mut(&7)
                        .unwrap()
                        .script
                        .as_mut()
                        .unwrap()
                        .until_us = 0
                }
                "killed" => cancelled.store(true, Ordering::Release),
                _ => revoke(run),
            }
            assert_eq!(
                asks.answer((7, word), ("Yes", true), word + 1),
                Err("not_asked")
            );
            let mut now = work();
            asks.tell(&mut now);
            assert!(now.tasks.is_empty());
        }
    }
}
