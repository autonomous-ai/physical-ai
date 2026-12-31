//! A time set by a person is enough to start their skill. The heartbeat
//! names the delivery. Its words and the original line come only from the
//! schedule owner, and it retains the delivery until our store has the page
//! or the action owner takes the local skill.
use super::*;
use pai_msgs::{ActAskReply, ActFrom, ActRequest, ActTurn, ScheduleDue};
use pai_schedule::client::SERVICE;
use pai_schedule::{client, runtime::CLIENT_DEADLINE};
use sha2::{Digest, Sha256};

pub(super) type Acceptance = SyncSender<Result<(), String>>;
type Start = (TasksRequest, Acceptance);

pub(super) struct Starts {
    incoming: Receiver<Start>,
    due: pai_bus::Subscriber,
    notices: SyncSender<ScheduleDue>,
}

impl Starts {
    pub(super) fn take(&mut self) -> Option<Start> {
        if let Ok(Some(message)) = self.due.recv(Duration::ZERO)
            && let Ok(value) = message.parse::<ScheduleDue>()
            && value.skill.is_some()
            && value.check().is_ok()
        {
            // Latest. If a handoff is still in progress the next heartbeat
            // will offer anything the schedule still owes.
            let _ = self.notices.try_send(value);
        }
        self.incoming.try_recv().ok()
    }

    pub(super) fn open(bus: &Bus) -> io::Result<Self> {
        let (name, kind) = (ScheduleDue::TOPIC, ScheduleDue::TYPE);
        #[cfg(all(target_os = "linux", not(test)))]
        let due = bus.subscribe_from(name, "tasks_due", kind, client::SERVER)?;
        #[cfg(not(all(target_os = "linux", not(test))))]
        let due = bus.subscribe_typed(name, "tasks_due", kind)?;
        let (send, incoming) = mpsc::sync_channel(1);
        let (notices, work) = mpsc::sync_channel(1);
        let mut calls =
            pai_ipc::private_call::client(bus, SERVICE, client::TYPE, "tasks", client::SERVER)?;
        let mut actions = pai_ipc::private_call::client(
            bus,
            ActAskReply::SERVICE,
            ActAskReply::STEM,
            "tasks",
            ActTurn::WRITERS,
        )?;
        let mut runs = LocalRuns::default();
        let mut sequence = 0u64;
        // The bus thread must stay free for stops while the schedule owner
        // reads its store or commits a receipt.
        thread::Builder::new()
            .name("tasks-due".into())
            .spawn(move || {
                while let Ok(value) = work.recv() {
                    collect(
                        &value,
                        &send,
                        |work| {
                            runs.start(work, |act| {
                                actions.call(&act.id, &json!(act), CLIENT_DEADLINE).ok()
                            })
                        },
                        |body| {
                            sequence = sequence.wrapping_add(1);
                            let id = format!("work-{}-{sequence}", pai_bus::monotonic_us());
                            calls.call(&id, &body, CLIENT_DEADLINE).ok()
                        },
                    );
                }
            })?;
        Ok(Self {
            incoming,
            due,
            notices,
        })
    }
}

fn collect(
    due: &ScheduleDue,
    send: &SyncSender<Start>,
    mut run: impl FnMut(&TasksRequest) -> Result<(), String>,
    mut call: impl FnMut(Value) -> Option<Value>,
) {
    let Some(work) = due.skill.as_ref().filter(|_| due.check().is_ok()) else {
        return;
    };
    let mut occurrence = (work.id, work.delivery);
    // A refusal leaves this work due. Walk the rest of this queue so
    // an unavailable agent cannot hold up another person's work.
    for _ in 0..pai_msgs::SCHEDULE_MAX_ITEMS {
        let Some(next) = offer(due, occurrence, send, &mut run, &mut call) else {
            break;
        };
        occurrence = next;
    }
}

fn offer(
    due: &ScheduleDue,
    (id, delivery): (u64, u64),
    send: &SyncSender<Start>,
    run: &mut impl FnMut(&TasksRequest) -> Result<(), String>,
    call: &mut impl FnMut(Value) -> Option<Value>,
) -> Option<(u64, u64)> {
    let reply =
        call(json!({"op":"get_skill","store_id":due.store_id,"id":id,"delivery":delivery}))?;
    if reply["ok"] != true
        || reply["store_id"] != due.store_id
        || reply["id"] != id
        || reply["delivery"] != delivery
    {
        return None;
    }
    let (Some(revision), Some(skill), Some(words), Some(cause)) = (
        reply["revision"].as_u64(),
        reply["work"]["skill"].as_str(),
        reply["work"]["words"].as_str(),
        reply["work"]["cause"].as_str(),
    ) else {
        return None;
    };
    let Ok(person) = serde_json::from_value(reply["person"].clone()) else {
        return None;
    };
    let request_id = format!(
        "{:x}",
        Sha256::digest(format!("schedule:{}:{id}:{delivery}", due.store_id))
    );
    let request = TasksRequest {
        handover: pai_msgs::TaskHandover {
            because: reply["work"]["because"].as_str().map(str::to_owned),
            then: Some(pai_msgs::TaskAnswer::Summary),
            ..Default::default()
        },
        id: request_id.clone(),
        from: ActFrom::Talk,
        at_us: pai_bus::monotonic_us(),
        skill: Some(skill.to_owned()),
        on: None,
        words: words.to_owned(),
        cause: Some(cause.to_owned()),
        // The original line may predate this boot. This run starts now.
        line_us: None,
        person,
        tell: false,
    };
    request.check().ok()?;
    let result = if reply["work"]["at_its_time"] == true {
        run(&request)
    } else {
        let (accepted, result) = mpsc::sync_channel(1);
        send.send((request, accepted)).ok()?;
        result.recv().ok()?
    };
    match result {
        Ok(()) => {
            call(json!({"op":"ack_skill", "id":id, "delivery":delivery,
                "guard":{"store_id":due.store_id, "revision":revision, "request_id":request_id}}));
            None
        }
        Err(why) => {
            if reply["blocked"].as_str() != Some(why.as_str()) {
                call(
                    json!({"op":"skill_blocked","store_id":due.store_id,"id":id,"delivery":delivery,"why":why}),
                );
            }
            serde_json::from_value(reply["next"].clone()).ok()
        }
    }
}

/// A lost schedule receipt repeats the offer. Remember each accepted
/// delivery, and retry an unanswered act with its original bus call id.
#[derive(Default)]
struct LocalRuns {
    attempts: VecDeque<(String, Option<ActRequest>)>,
}

impl LocalRuns {
    fn start(
        &mut self,
        work: &TasksRequest,
        mut ask: impl FnMut(&ActRequest) -> Option<Value>,
    ) -> Result<(), String> {
        let attempt = self
            .attempts
            .iter()
            .position(|(id, _)| id == &work.id)
            .and_then(|index| self.attempts.remove(index));
        let act = match attempt {
            Some((_, None)) => {
                self.attempts.push_back((work.id.clone(), None));
                return Ok(());
            }
            Some((_, Some(act))) => act,
            None => ActRequest::scheduled_skill(
                pai_ipc::call_id::call_id("due"),
                work.cause.clone().ok_or("missing_cause")?,
                work.skill.clone().ok_or("missing_skill")?,
                work.at_us,
            ),
        };
        act.check().map_err(|_| "bad_request")?;
        let reply = ask(&act)
            .and_then(|v| serde_json::from_value::<ActAskReply>(v).ok())
            .filter(|r| r.check().is_ok());
        if let Some(why) = reply.as_ref().and_then(|r| r.why.clone()) {
            // An explicit refusal takes no turn. A later offer may try anew.
            return Err(why);
        }
        if self.attempts.len() == pai_msgs::SCHEDULE_MAX_ITEMS as usize {
            self.attempts.pop_front();
        }
        let unanswered = reply.is_none();
        self.attempts
            .push_back((work.id.clone(), unanswered.then_some(act)));
        if unanswered {
            Err("act_unavailable".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduled_skill_code_is_not_sent_to_the_agent_and_ack_waits_for_the_turn() {
        let store = "0123456789abcdef0123456789abcdef";
        let due = ScheduleDue {
            told: Vec::new(),
            stamp: pai_msgs::ClockStamp {
                clock_id: "boot-a".into(),
                at_us: 1_000,
                sequence: 1,
            },
            store_id: store.into(),
            revision: 1,
            enabled: true,
            ready: true,
            pending: 0,
            waiting_for_clock: 0,
            oldest: None,
            yours: Vec::new(),
            missed_skill: false,
            skill: Some(pai_msgs::ScheduleNotice {
                words: None,
                rang: false,
                id: 2,
                delivery: 3,
                due_unix_ms: 1_000,
                late: false,
                late_by_ms: Some(0),
                wake: false,
            }),
        };
        let (send, agent) = mpsc::sync_channel(1);
        let mut runs = LocalRuns::default();
        let mut starts = 0;
        let mut calls = Vec::new();
        for _ in 0..3 {
            collect(
                &due,
                &send,
                |work| {
                    runs.start(work, |request| {
                        assert_eq!(request.action.what, "bell");
                        starts += 1;
                        Some(if starts == 1 {
                            json!({"turn":"refused","why":"busy"})
                        } else {
                            json!({"turn":"given"})
                        })
                    })
                },
                |body| {
                    let get = body["op"] == "get_skill";
                    calls.push(body);
                    get.then(||json!({"ok":true,"store_id":store,"id":2,"delivery":3,"revision":1,
                    "work":{"skill":"bell","cause":"installed-2-3","words":"Run bell.","at_its_time":true}}))
                },
            );
        }
        assert!(agent.try_recv().is_err());
        assert_eq!(starts, 2);
        assert_eq!(calls.len(), 6);
        assert_eq!(calls[1]["op"], "skill_blocked");
        assert_eq!(calls[1]["why"], "busy");
        assert_eq!(calls[3]["op"], "ack_skill");
        assert_eq!(calls[3], calls[5]);
    }

    #[test]
    fn scheduled_skill_code_retries_only_an_unanswered_call_and_remembers_acceptance() {
        let mut runs = LocalRuns::default();
        let mut work = TasksRequest {
            handover: Default::default(),
            id: "first".into(),
            from: ActFrom::Talk,
            at_us: 1_000,
            skill: Some("night-light".into()),
            on: None,
            words: "Run the scheduled skill night-light.".into(),
            cause: Some("installed-1-1".into()),
            line_us: None,
            person: None,
            tell: false,
        };
        let mut sent = Vec::new();
        for reply in [
            None,
            Some(json!({"turn":"refused","why":"busy"})),
            Some(json!({"turn":"given"})),
        ] {
            let given = reply.as_ref().is_some_and(|r| r["turn"] == "given");
            let result = runs.start(&work, |act| {
                sent.push(act.clone());
                reply.clone()
            });
            assert_eq!(result.is_ok(), given);
        }
        assert_eq!(sent[0], sent[1]);
        assert_ne!(sent[1].id, sent[2].id);
        assert_eq!(sent[0].action.what, "night-light");
        assert_eq!(sent[0].action.args["at_its_time"], true);
        runs.start(&work, |_| panic!("lost ack ran a skill twice"))
            .unwrap();
        work.id = "second".into();
        work.cause = Some("installed-1-2".into());
        runs.start(&work, |_| Some(json!({"turn":"waits","behind":"another"})))
            .unwrap();
        runs.start(&work, |_| panic!("already queued")).unwrap();
    }
}
