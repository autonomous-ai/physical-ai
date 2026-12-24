//! What a skill's step asks of the lamp's action layer (`act/ask`): a step is asked through
//! `pai-act` as every act is, naming the run it is of, and its answer is waited for.
use pai_bus::{Bus, service::Client};
use pai_msgs::{ActAskReply, ActFrom, ActRequest, ActionKind, StepAction};
use serde_json::Value;
use std::{io, time::Duration};

/// The name this program's asks go under.
const SOURCE: &str = "skills";
/// The only server `act/ask`'s answers are taken from, where the kernel names one
/// ([`crate::named_on_bus`]).
const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "pai")];

/// The action layer, as a skill's run asks it.
#[derive(Clone)]
pub struct Acts(Bus);

impl Acts {
    /// `act/ask` on `bus`. Nothing is made until an ask.
    pub fn on(bus: &Bus) -> Self {
        Self(bus.clone())
    }

    fn client(&self) -> io::Result<Client> {
        let (bus, name, stem) = (&self.0, ActAskReply::SERVICE, ActAskReply::STEM);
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
        let request = step(run, name, args, at_us);
        let body = serde_json::json!(request);
        let reply = self.client()?.call(&request.id, &body, limit)?;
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
    let args = match args {
        Value::Object(args) => args.into_iter().collect(),
        _ => Default::default(),
    };
    ActRequest {
        id: pai_ipc::actions_call::call_id("skill"),
        at_us,
        cause: run.map(str::to_owned),
        asked_by: None,
        from: ActFrom::Skill,
        action: StepAction {
            kind: ActionKind::Call,
            what: name.to_owned(),
            answers: None,
            args,
        },
        when: None,
        drawn: None,
        work: None,
        piece: None,
        said_us: None,
        caller: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A step says which run it is of, and nothing of whose wish it is.
    #[test]
    fn a_step_names_its_run() {
        let asked = step(
            Some("talk-7"),
            "light_colour",
            json!({"colour": "warm"}),
            90,
        );
        asked.check().unwrap();
        assert_eq!(asked.from, ActFrom::Skill);
        assert_eq!(asked.cause.as_deref(), Some("talk-7"));
        assert_eq!(asked.asked_by, None);
        assert_eq!(asked.action.kind, ActionKind::Call);
        assert_eq!(asked.action.what, "light_colour");
        assert_eq!(asked.action.args["colour"], "warm");
        let own = step(None, "light_dimmer", json!({}), 90);
        own.check().unwrap();
        assert_eq!(own.cause, None);
        assert_ne!(own.id, asked.id);
    }
}
