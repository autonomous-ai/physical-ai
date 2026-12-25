//! A person's answer to a change in a linked account that was read back to them (contract 0.276): a mail
//! to send, an event to make. Asked of `pai-services` on `services/send`, which checks the yes itself and
//! does it. Its end is told here.
use crate::Replied;
use pai_bus::{Bus, service::Client};
use pai_msgs::{ServicesSendReply, ServicesSendRequest, Went};
use serde_json::{Value, json};
use std::time::Duration;

/// Longer than `pai-services` ever takes to send one: only one that is stuck is let go by it.
const WITHIN: Duration = Duration::from_secs(30);

/// The answer in `args`, said in `line`.
pub(crate) fn send(
    bus: &Bus,
    services: &mut Option<Client>,
    id: &str,
    line: Option<&str>,
    args: &Value,
) -> Replied {
    let Some(ask) = line.and_then(|line| ServicesSendRequest::of(line, args)) else {
        return failed("args_not_facts", None);
    };
    let reply = crate::held(services, || {
        let (service, stem) = (ServicesSendRequest::SERVICE, ServicesSendRequest::STEM);
        let writers = ServicesSendReply::WRITERS;
        pai_ipc::private_call::client(bus, service, stem, crate::BUS_NAME, writers)
    })
    .and_then(|client| client.call(id, &json!(ask), WITHIN));
    let reply = match reply {
        Ok(reply) => serde_json::from_value::<ServicesSendReply>(reply).unwrap_or_default(),
        Err(error) => {
            *services = None;
            return Replied {
                ends: Some(Went::Failed),
                ..Replied::failed(&error)
            };
        }
    };
    match reply {
        ServicesSendReply {
            result: Some(result),
            ..
        } => Replied {
            result: Some(result),
            ends: Some(Went::Did),
            ..Replied::taken()
        },
        // A code as it is; the account's own words beside one.
        ServicesSendReply { why: Some(why), .. } if pai_msgs::is_code(&why) => failed(&why, None),
        ServicesSendReply { why, .. } => failed("not_done", why.as_deref()),
    }
}

fn failed(why: &str, words: Option<&str>) -> Replied {
    Replied {
        result: words.map(|words| json!({"error": words})),
        ends: Some(Went::Failed),
        ..Replied::refused(why)
    }
}
