//! The write behind a run's question. Only pai-control sees the receipt, outside
//! the script's result. A second question has its own receipt, even for identical mail.
use super::*;
use std::collections::BTreeMap;

struct Held {
    run: String,
    skill: String,
    pending: writes::Pending,
    until_us: u64,
}

#[derive(Default)]
pub(super) struct Questions(Mutex<BTreeMap<String, Held>>);

impl Questions {
    fn waiting(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Held>> {
        let mut waiting = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let now = pai_bus::monotonic_us();
        waiting.retain(|_, held| held.until_us > now);
        waiting
    }

    pub(super) fn forget(&self, code: Option<&str>) {
        self.waiting()
            .retain(|_, held| code.is_some_and(|code| code != held.pending.service));
    }

    fn take(&self, call: &Value) -> Option<Held> {
        let mut waiting = self.waiting();
        let receipt = call["receipt"].as_str()?;
        let held = waiting.get(receipt)?;
        if call["run"] != held.run || call["skill"] != held.skill {
            return None;
        }
        waiting.remove(receipt)
    }
}

impl<H: Http, M: Mail> Services<H, M> {
    pub(super) async fn prepare_question(
        &self,
        call: &Value,
        skill: &str,
        args: &Value,
    ) -> Result<Value, NotDone> {
        if !self.private_room {
            return Err(pai_msgs::ServicesLinkedReply::NOT_THE_OWNER.into());
        }
        let run = call["run"]
            .as_str()
            .filter(|run| run_calls::run_ok(run))
            .ok_or("no skill run")?;
        let (_, _, pending) = self.ready(args).await?;
        let room = run_read_back_room(skill, pending.service);
        let bytes = run_read_back_bytes(&pending.read_back);
        if bytes > room {
            return Err(run_too_long(room, bytes).into());
        }
        let receipt = writes::random_id();
        let until_us = pai_bus::monotonic_us().saturating_add(writes::HOLD.as_micros() as u64);
        let answer = json!({"ok": true,
            "result": {"held": true, "sent": false, "read_back": pending.read_back, "next": RUN_HELD},
            "question": {"receipt": receipt, "goes_to": pending.goes_to(), "until_us": until_us}});
        if answer.to_string().len() >= RUN_ANSWER_MOST {
            return Err("the answer was too long to give".into());
        }
        let mut waiting = self.questions.waiting();
        if waiting.len() >= AT_ONCE || waiting.contains_key(&receipt) {
            return Err(RUN_WRITE_WAITS.into());
        }
        waiting.insert(
            receipt,
            Held {
                run: run.to_owned(),
                skill: skill.to_owned(),
                pending,
                until_us,
            },
        );
        Ok(answer)
    }

    pub(super) async fn finish_question(&self, call: &Value) -> Value {
        let Some(held) = self.questions.take(call) else {
            return json!({"ok": false, "error": "no such write waiting"});
        };
        if call["yes"] != true || !self.private_room {
            return json!({"ok": true, "result": {"sent": false, "cancelled": true}});
        }
        let args = json!({"service": held.pending.service, "sha256": call["sha256"]});
        match self.confirmed(&args, held.pending, Some(held.skill)).await {
            Ok(result) => json!({"ok": true, "result": result}),
            Err(not) => json!({"ok": false, "error": not.why, "unsure": not.unsure}),
        }
    }
}

#[cfg(test)]
impl Questions {
    pub(super) fn expire(&self) {
        for held in self.waiting().values_mut() {
            held.until_us = 0;
        }
    }
}
