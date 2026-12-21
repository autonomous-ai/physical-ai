//! The actions part as this program asks it (#10709): a run's light and its
//! level steps, a skill's reminders and its output caps go on pai-actions'
//! private service `actions/call` (`pai_ipc::actions_call`) where pai-actions
//! can name this program as its caller ([`crate::named_on_bus`]), else, as before,
//! as a line on its socket. The body is the same either way, and so is the
//! answer.
use pai_bus::{Bus, service::Calls};
use serde_json::Value;
use std::{io, path::PathBuf, time::Duration};

/// The name this program's calls on `actions/call` go under.
const SOURCE: &str = "skills";

/// Where the actions part is asked.
#[derive(Clone)]
pub struct Actions {
    /// pai-actions' socket: the way off a lamp's system service.
    pub socket: PathBuf,
    /// `actions/call`, where [`crate::named_on_bus`]: every call goes there.
    pub calls: Option<Calls>,
}

impl Actions {
    /// The actions part on its socket only.
    pub fn socket(socket: PathBuf) -> Self {
        Self {
            socket,
            calls: None,
        }
    }

    /// On `actions/call` on `bus` where [`crate::named_on_bus`], else on
    /// the socket.
    pub fn on(self, bus: &Bus) -> Self {
        Self {
            calls: crate::named_on_bus().then(|| pai_ipc::actions_call::calls(bus, SOURCE)),
            ..self
        }
    }

    /// `body` on `actions/call` within `limit`, its answer whole; `None`
    /// where the socket is the way.
    pub fn on_bus(&self, body: &Value, limit: Duration) -> Option<io::Result<Value>> {
        let calls = self.calls.as_ref()?;
        Some(pai_ipc::actions_call::call(calls, SOURCE, body, limit))
    }

    /// Where the calls go, for the journal's line at the start.
    pub fn route(&self) -> String {
        match self.calls {
            Some(_) => format!(
                "pai-skills: the actions part is asked on {}",
                pai_ipc::actions_call::SERVICE
            ),
            None => {
                let writer = pai_body::targets::SKILLS;
                format!(
                    "pai-skills: the actions part is asked on {} (not run as {} as {})",
                    self.socket.display(),
                    writer.unit,
                    writer.user
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off pai-skills.service (a test, the simulator, a Mac) pai-actions
    /// can't name this program, so its socket stays the way, and the
    /// journal says so.
    #[test]
    fn off_the_lamps_unit_the_socket_is_the_way() {
        let root = tempfile::Builder::new()
            .prefix("ac")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path().join("bus")).unwrap();
        let actions = Actions::socket("/run/pai-actions/call.sock".into()).on(&bus);
        assert!(actions.calls.is_none());
        assert_eq!(
            actions.route(),
            "pai-skills: the actions part is asked on /run/pai-actions/call.sock (not run as pai-skills.service as pai)"
        );
    }
}
