//! A person's answer to a change in a linked account that was read back to them (contract 0.280): a mail
//! to send, an event to make. Asked of `pai-services` on `services/send`, which checks the yes itself and
//! does it. Its end is told here.
use crate::Replied;
use pai_bus::{Bus, service::Client};
use pai_msgs::{MAY_BE_DONE, ServicesSendReply, ServicesSendRequest, Went};
use serde_json::{Value, json};
use std::{io, time::Duration};

/// How long the talk's line can wait for it. `pai-services` may take longer with a slow account: then it
/// may be done all the same, and is told so.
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
            if !never_asked(&error) {
                return failed(MAY_BE_DONE, Some(NO_ANSWER_CAME));
            }
            return Replied {
                ends: Some(Went::Failed),
                ..Replied::failed(&error)
            };
        }
    };
    match reply {
        ServicesSendReply {
            why, unsure: true, ..
        } => failed(MAY_BE_DONE, Some(why.as_deref().unwrap_or(NO_ANSWER_CAME))),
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
        ServicesSendReply { why: Some(why), .. } => failed("not_done", Some(&why)),
        // An answer that says neither.
        ServicesSendReply { why: None, .. } => failed(MAY_BE_DONE, Some(NO_ANSWER_CAME)),
    }
}

/// What the person is to know when no answer came.
const NO_ANSWER_CAME: &str = "nobody can tell whether it was done, as no answer came: look in the \
account before it is done again";

/// Whether `error` says that `pai-services` never had the ask.
fn never_asked(error: &io::Error) -> bool {
    use io::ErrorKind::{NotConnected, PermissionDenied, WouldBlock};
    [NotConnected, PermissionDenied, WouldBlock].contains(&error.kind())
}

fn failed(why: &str, words: Option<&str>) -> Replied {
    Replied {
        result: words.map(|words| json!({"error": words})),
        ends: Some(Went::Failed),
        ..Replied::refused(why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Server;

    /// `pai-services`' answer, as the talk is told it: only what surely wasn't done is told as that.
    #[test]
    fn a_change_nobody_answered_is_never_told_as_not_done() {
        let root = std::path::PathBuf::from(format!("/tmp/pacc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut services = Server::bind_private_for_test(
            &bus,
            ServicesSendRequest::SERVICE,
            ServicesSendRequest::STEM,
            "services",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let answers = [
            (json!({"result": {"sent": true}}), None),
            (json!({"why": "not_called"}), Some("not_called")),
            (
                json!({"why": "not sent: Gmail refused it"}),
                Some("not_done"),
            ),
            (
                json!({"why": "no answer came", "unsure": true}),
                Some(MAY_BE_DONE),
            ),
            (json!({}), Some(MAY_BE_DONE)),
        ];
        let said = answers.clone();
        let played = std::thread::spawn(move || {
            for (answer, _) in said {
                let call = services
                    .recv(Duration::from_secs(5))
                    .unwrap()
                    .expect("asked");
                services.reply(call, Ok(answer)).unwrap();
            }
        });
        let (mut client, args) = (None, json!({"id": "w-1", "yes": true}));
        for (at, (answer, why)) in answers.into_iter().enumerate() {
            let told = send(&bus, &mut client, &format!("a-{at}"), Some("l-2"), &args);
            assert_eq!(told.why, why.unwrap_or_default(), "{answer}");
            let ends = if why.is_none() {
                Went::Did
            } else {
                Went::Failed
            };
            assert_eq!(told.ends, Some(ends), "{answer}");
        }
        played.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// It had the ask, unless it was never there to have it.
    #[test]
    fn an_ask_that_got_no_answer_was_asked() {
        use io::ErrorKind::{NotConnected, PermissionDenied, TimedOut, UnexpectedEof, WouldBlock};
        for (kind, never) in [
            (NotConnected, true),
            (PermissionDenied, true),
            (WouldBlock, true),
            (TimedOut, false),
            (UnexpectedEof, false),
        ] {
            assert_eq!(never_asked(&kind.into()), never, "{kind:?}");
        }
    }
}
