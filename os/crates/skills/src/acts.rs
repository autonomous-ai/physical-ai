//! What a skill's step asks of the lamp's action layer (`act/ask`): a step is asked through
//! `pai-act` as every act is, naming the run it is of, and its answer is waited for.
use pai_bus::{Bus, service::Client};
use pai_msgs::{ActAskReply, ActFrom, ActRequest, ActionKind, StepAction};
use serde_json::Value;
use std::{
    io,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The name this program's asks go under.
const SOURCE: &str = "skills";
/// The only server `act/ask`'s answers are taken from, where the kernel names one
/// ([`crate::named_on_bus`]).
const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "pai")];

/// The action layer, as a skill's run asks it.
#[derive(Clone)]
pub struct Acts {
    bus: Bus,
    /// Callers open and not in a call now. Opening one takes longer than the ask itself, and runs ask
    /// beside each other, so each takes one from here or opens its own, and leaves it for the next.
    open: Arc<Mutex<Vec<Client>>>,
}

impl Acts {
    /// `act/ask` on `bus`. Nothing is made until an ask.
    pub fn on(bus: &Bus) -> Self {
        Self {
            bus: bus.clone(),
            open: Arc::default(),
        }
    }

    /// One caller opened now, so that the first ask doesn't wait for it: opening writes what it asks
    /// to the disk. One that can't be opened yet is opened by the first ask.
    pub fn ready(&self) -> io::Result<()> {
        let client = self.client()?;
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.push(client);
        Ok(())
    }

    fn client(&self) -> io::Result<Client> {
        let (bus, name, stem) = (&self.bus, ActAskReply::SERVICE, ActAskReply::STEM);
        if crate::named_on_bus() {
            Client::new_private_from(bus, name, stem, SOURCE, SERVER)
        } else {
            Client::new_private(bus, name, stem, SOURCE)
        }
    }

    /// The setting `name`, asked for a step of `run` (the id of the ask the run is for) at `at_us`:
    /// done, or its turn still to come, or why not.
    pub fn call(
        &self,
        run: Option<&str>,
        name: &str,
        args: Value,
        at_us: u64,
        limit: Duration,
    ) -> io::Result<Result<(), String>> {
        self.ask(&step(run, name, args, at_us), limit)
    }

    /// `request` asked: taken or waiting for its turn, or why not, in `pai-act`'s short code or the
    /// part's own words.
    pub fn ask(&self, request: &ActRequest, limit: Duration) -> io::Result<Result<(), String>> {
        let body = serde_json::json!(request);
        let open = || self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let left = open().pop();
        let mut client = left.map_or_else(|| self.client(), Ok)?;
        // One whose call failed is closed: the next ask opens a new one.
        // An ask made again under its id is a call of its own: the service answers a repeated call id
        // from what it kept, and `pai-act` never hears it.
        let call_id = pai_ipc::actions_call::call_id("skill");
        let reply = client.call(&call_id, &body, limit)?;
        open().push(client);
        let reply: ActAskReply = serde_json::from_value(reply)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok(match reply.why {
            None => Ok(()),
            Some(why) => Err(reply.next.unwrap_or(why)),
        })
    }
}

/// The setting `name` as a step of `run` asks it. Whose wish it is `pai-act` knows by the run.
fn step(run: Option<&str>, name: &str, args: Value, at_us: u64) -> ActRequest {
    let id = pai_ipc::actions_call::call_id("skill");
    act(ActionKind::Call, id, run, name, args, at_us)
}

/// `what` of `kind` under `id`, as a step of `run` asks it, with its settings.
pub fn act(
    kind: ActionKind,
    id: String,
    run: Option<&str>,
    what: &str,
    args: Value,
    at_us: u64,
) -> ActRequest {
    let args = match args {
        Value::Object(args) => args.into_iter().collect(),
        _ => Default::default(),
    };
    ActRequest {
        id,
        at_us,
        cause: run.map(str::to_owned),
        asked_by: None,
        from: ActFrom::Skill,
        action: StepAction {
            kind,
            what: what.to_owned(),
            answers: None,
            args,
        },
        when: None,
        withheld: None,
        forgot_us: None,
        drawn: None,
        work: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A step says which run it is of, and nothing of whose wish it is.
    #[test]
    fn a_step_names_its_run() {
        let asked = step(Some("talk-7"), "light", json!({"to": "warm"}), 90);
        asked.check().unwrap();
        assert_eq!(asked.from, ActFrom::Skill);
        assert_eq!(asked.cause.as_deref(), Some("talk-7"));
        assert_eq!(asked.asked_by, None);
        assert_eq!(asked.action.kind, ActionKind::Call);
        assert_eq!(asked.action.what, "light");
        assert_eq!(asked.action.args["to"], "warm");
        let own = step(None, "light", json!({"to": "dimmer"}), 90);
        own.check().unwrap();
        assert_eq!(own.cause, None);
        assert_ne!(own.id, asked.id);
    }
}
