//! A time set by a person is enough to start their skill. The heartbeat
//! names the delivery. Its words and the original line come only from the
//! schedule owner, and it retains the delivery until our store has it.
use super::*;
use pai_msgs::{ActFrom, ScheduleDue};
use pai_schedule::client::SERVICE;
use pai_schedule::{client, runtime::CLIENT_DEADLINE};
use sha2::{Digest, Sha256};

type Start = (TasksRequest, SyncSender<()>);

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
        let mut sequence = 0u64;
        // The bus thread must stay free for stops while the schedule owner
        // reads its store or commits a receipt.
        thread::Builder::new()
            .name("tasks-due".into())
            .spawn(move || {
                while let Ok(value) = work.recv() {
                    collect(&value, &send, |body| {
                        sequence = sequence.wrapping_add(1);
                        let id = format!("work-{}-{sequence}", pai_bus::monotonic_us());
                        calls.call(&id, &body, CLIENT_DEADLINE).ok()
                    });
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
    mut call: impl FnMut(Value) -> Option<Value>,
) {
    let Some(work) = due.skill.as_ref().filter(|_| due.check().is_ok()) else {
        return;
    };
    let (id, delivery) = (work.id, work.delivery);
    let Some(reply) =
        call(json!({"op":"get_skill", "store_id":due.store_id, "id":id, "delivery":delivery}))
    else {
        return;
    };
    if reply["ok"] != true
        || reply["store_id"] != due.store_id
        || reply["id"] != id
        || reply["delivery"] != delivery
    {
        return;
    }
    let (Some(revision), Some(skill), Some(words), Some(cause)) = (
        reply["revision"].as_u64(),
        reply["work"]["skill"].as_str(),
        reply["work"]["words"].as_str(),
        reply["work"]["cause"].as_str(),
    ) else {
        return;
    };
    let Ok(person) = serde_json::from_value(reply["person"].clone()) else {
        return;
    };
    let request_id = format!(
        "{:x}",
        Sha256::digest(format!("schedule:{}:{id}:{delivery}", due.store_id))
    );
    let request = TasksRequest {
        id: request_id.clone(),
        from: ActFrom::Talk,
        at_us: pai_bus::monotonic_us(),
        skill: skill.to_owned(),
        words: words.to_owned(),
        cause: Some(cause.to_owned()),
        // The original line may predate this boot. This run starts now.
        line_us: None,
        person,
    };
    let (accepted, result) = mpsc::sync_channel(1);
    if request.check().is_err() || send.send((request, accepted)).is_err() || result.recv().is_err()
    {
        return;
    }
    call(json!({"op":"ack_skill", "id":id, "delivery":delivery,
        "guard":{"store_id":due.store_id, "revision":revision, "request_id":request_id}}));
}
