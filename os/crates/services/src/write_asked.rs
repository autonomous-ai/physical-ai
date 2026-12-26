//! A change in a linked account on the bus (contract 0.280): made ready on `services/prepare` for the
//! line a person asks the talk in, and done on `services/send` once they say yes, asked by the action
//! layer. The same checks, read-backs and hold as on the tools' socket ([`Services::tool`]).
//!
//! The yes is checked here too, as `pai-tasks` checks the one to a computer's sign-in: a line called
//! for the lamp on `call/verdict`, its one writer, that began after what waits was handed over to be
//! read to them. So neither the line that asked for it nor any line before it is ever the yes.
use crate::{linked_asked::AGAIN, mail::Mail, net::Http, serve::Services, tools};
use pai_bus::{Bus, Subscriber, Writer, service::Server};
use pai_msgs::{
    CallKind, CallVerdict, Prepared, ServicesLinkedReply, ServicesPrepareReply,
    ServicesPrepareRequest, ServicesSendReply, ServicesSendRequest,
};
use serde_json::{Value, json};
use std::{collections::VecDeque, io, sync::Arc, thread, time::Duration};

/// This program on the bus.
const SOURCE: &str = "services";
/// One wait for an ask; an ask wakes the thread at once.
const WAIT: Duration = Duration::from_secs(1);
/// The lines called for the lamp that are kept, newest last.
const CALLED_MOST: usize = 32;

/// When what waits was handed over, by its id. One alone waits ([`crate::writes::Desk`]).
type HandedOver = Arc<std::sync::Mutex<Option<(String, u64)>>>;

/// Answers for as long as the program runs, on two threads of their own: making one ready may take
/// seconds, and so may a send.
pub fn start<H, M>(services: Arc<Services<H, M>>, private_room: bool)
where
    H: Http + Send + Sync + 'static,
    M: Mail + Send + Sync + 'static,
{
    let handed = HandedOver::default();
    let (ready, waits) = (services.clone(), handed.clone());
    again(ServicesPrepareRequest::SERVICE, move |bus| {
        let callers = ServicesPrepareRequest::CALLERS;
        serve_prepare(bus, callers, private_room, &ready, &waits)
    });
    again(ServicesSendRequest::SERVICE, move |bus| {
        let (callers, judges) = (ServicesSendRequest::CALLERS, CallVerdict::WRITERS);
        serve_send(bus, callers, judges, &services, &handed)
    });
}

/// `serve` on a thread, begun again when the bus gives an error.
fn again(service: &'static str, serve: impl Fn(&Bus) -> io::Result<()> + Send + 'static) {
    thread::spawn(move || {
        let mut told = false;
        loop {
            if let Err(error) = Bus::from_environment().and_then(|bus| serve(&bus))
                && !std::mem::replace(&mut told, true)
            {
                eprintln!(
                    "pai-services: {service} can't be served yet: {error}; tried again every {} s",
                    AGAIN.as_secs()
                );
            }
            thread::sleep(AGAIN);
        }
    });
}

fn runtime() -> io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

fn serve_prepare<H: Http, M: Mail>(
    bus: &Bus,
    callers: &[Writer],
    private_room: bool,
    services: &Services<H, M>,
    handed: &HandedOver,
) -> io::Result<()> {
    let (service, stem) = (
        ServicesPrepareRequest::SERVICE,
        ServicesPrepareRequest::STEM,
    );
    let mut asks = Server::bind_private(bus, service, stem, SOURCE, callers)?;
    let runtime = runtime()?;
    loop {
        let Some(ask) = asks.recv(WAIT)? else {
            continue;
        };
        let reply = runtime.block_on(prepared(&ask.body, private_room, services));
        if let (Some(ready), Ok(mut handed)) = (&reply.ready, handed.lock()) {
            *handed = Some((ready.id.clone(), pai_bus::monotonic_us()));
        }
        // An asker that is gone is told nothing.
        let _ = asks.reply(ask, Ok(json!(reply)));
    }
}

async fn prepared<H: Http, M: Mail>(
    body: &Value,
    private_room: bool,
    services: &Services<H, M>,
) -> ServicesPrepareReply {
    let none = |why: &str| ServicesPrepareReply {
        why: Some(why.to_owned()),
        ..Default::default()
    };
    let ask = (serde_json::from_value::<ServicesPrepareRequest>(body.clone()).ok())
        .filter(|ask| ask.check().is_ok());
    let Some(ServicesPrepareRequest { mut args, .. }) = ask else {
        return none("bad_request");
    };
    if !private_room {
        return none(ServicesLinkedReply::NOT_THE_OWNER);
    }
    // A yes comes on the other service alone.
    if let Some(args) = args.as_object_mut() {
        args.retain(|name, _| name != "send_id" && name != "said");
    }
    let call = json!({"op": "call", "name": tools::WRITE, "args": args});
    let answer = services.tool(&call.to_string()).await;
    let ready = answer["result"]["send_id"].as_str().and_then(|id| {
        let (_, read_back, waits) = services.waits(id)?;
        Some(Prepared {
            id: id.to_owned(),
            read_back,
            goes_to: services.goes_to(id),
            waits_ms: waits.as_millis() as u64,
        })
    });
    match ready {
        Some(ready) => ServicesPrepareReply {
            ready: Some(ready),
            why: None,
        },
        None => none(answer["error"].as_str().unwrap_or("failed")),
    }
}

fn serve_send<H: Http, M: Mail>(
    bus: &Bus,
    callers: &[Writer],
    judges: &'static [Writer],
    services: &Services<H, M>,
    handed: &HandedOver,
) -> io::Result<()> {
    let (service, stem) = (ServicesSendRequest::SERVICE, ServicesSendRequest::STEM);
    let mut verdicts = subscribe(bus, judges)?;
    let mut asks = Server::bind_private(bus, service, stem, SOURCE, callers)?;
    let (runtime, mut called) = (runtime()?, Called::default());
    loop {
        let ask = asks.recv(WAIT)?;
        while let Some(message) = verdicts.recv(Duration::ZERO)? {
            if let Ok(verdict) = message.parse::<CallVerdict>() {
                called.take(&verdict, message.header.at_us);
            }
        }
        if let Some(ask) = ask {
            let reply = runtime.block_on(sent(&ask.body, services, handed, &called));
            let _ = asks.reply(ask, Ok(json!(reply)));
        }
    }
}

/// `call/verdict`, from its one writer as the kernel names it.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe(bus: &Bus, judges: &'static [Writer]) -> io::Result<Subscriber> {
    bus.subscribe_from(CallVerdict::TOPIC, SOURCE, CallVerdict::TYPE, judges)
}

/// Off Linux no kernel names a writer, and a test's is no `pai-mind.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe(bus: &Bus, _judges: &'static [Writer]) -> io::Result<Subscriber> {
    bus.subscribe_typed(CallVerdict::TOPIC, SOURCE, CallVerdict::TYPE)
}

/// The lines called for the lamp, each with when it began.
#[derive(Default)]
struct Called(VecDeque<(String, u64)>);

impl Called {
    /// Only a start is an answer: a "stop" or a "wait" is called too.
    fn take(&mut self, verdict: &CallVerdict, at_us: u64) {
        // Settled as not for the lamp after an early sign that it was: no answer to anything.
        if verdict.settled && !verdict.called.open {
            self.0.retain(|(line, _)| *line != verdict.line);
        }
        let start = matches!(verdict.kind, None | Some(CallKind::Start));
        if !verdict.called.open || !start || verdict.line.is_empty() {
            return;
        }
        // Said again once it is settled: the same line, which began when it did.
        if self.0.iter().any(|(line, _)| *line == verdict.line) {
            return;
        }
        if self.0.len() == CALLED_MOST {
            self.0.pop_front();
        }
        let began_us = at_us.saturating_sub(u64::from(verdict.waited_ms) * 1_000);
        self.0.push_back((verdict.line.clone(), began_us));
    }

    fn since(&self, line: &str, us: u64) -> bool {
        (self.0.iter()).any(|(called, began_us)| called == line && *began_us > us)
    }
}

async fn sent<H: Http, M: Mail>(
    body: &Value,
    services: &Services<H, M>,
    handed: &HandedOver,
    called: &Called,
) -> ServicesSendReply {
    let none = |why: &str| ServicesSendReply {
        why: Some(why.to_owned()),
        ..Default::default()
    };
    let ask = (serde_json::from_value::<ServicesSendRequest>(body.clone()).ok())
        .filter(|ask| ask.check().is_ok());
    let Some(ask) = ask else {
        return none("bad_request");
    };
    let handed_us = (handed.lock().ok())
        .and_then(|handed| handed.clone())
        .filter(|(id, _)| *id == ask.id)
        .map(|(_, at_us)| at_us);
    let (Some(at_us), Some((service, ..))) = (handed_us, services.waits(&ask.id)) else {
        return none("nothing_waits");
    };
    if !called.since(&ask.line, at_us) {
        // It still waits: a line that is one may come yet.
        return none("not_called");
    }
    let said = if ask.yes { "send" } else { "no" };
    let args = json!({"service": service, "send_id": ask.id, "said": said});
    let call = json!({"op": "call", "name": tools::WRITE, "args": args});
    let mut answer = services.tool(&call.to_string()).await;
    if answer["ok"] == true {
        ServicesSendReply {
            result: Some(answer["result"].take()),
            ..Default::default()
        }
    } else {
        ServicesSendReply {
            unsure: answer["unsure"] == true,
            ..none(answer["error"].as_str().unwrap_or("failed"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::tests::{linked_gmail, linked_gmail_that};
    use pai_bus::service::Client;
    use std::time::Instant;

    fn verdict(line: &str, open: bool, more: Value) -> CallVerdict {
        let mut verdict =
            json!({"line": line, "called": {"open": open}, "waited_ms": 0, "at_us": 1});
        if open {
            verdict["called"]["why"] = json!("name");
        }
        for (name, value) in more.as_object().unwrap() {
            verdict[name] = value.clone();
        }
        serde_json::from_value(verdict).unwrap()
    }

    /// Only a line called for the lamp that began after it was handed over is an answer.
    #[test]
    fn a_line_answers_only_when_it_was_called_and_began_after() {
        let mut called = Called::default();
        called.take(&verdict("early", true, json!({"waited_ms": 5})), 10_000);
        called.take(&verdict("late", true, json!({"waited_ms": 1})), 10_000);
        called.take(&verdict("not", false, json!({})), 10_000);
        called.take(&verdict("stop", true, json!({"kind": "stop"})), 10_000);
        let of = |called: &Called, line: &str| called.since(line, 7_000);
        assert!(of(&called, "late"));
        for no in ["early", "not", "stop", "never"] {
            assert!(!of(&called, no), "{no}");
        }
        // The same line said again later began when it did.
        called.take(&verdict("early", true, json!({"settled": true})), 90_000);
        assert!(!of(&called, "early"));
        called.take(&verdict("late", false, json!({"settled": true})), 11_000);
        assert!(!of(&called, "late"));
    }

    /// Over a real bus: a mail is made ready and nothing is sent; the line that asked for it is no yes,
    /// a later one called for the lamp is, once.
    #[test]
    fn a_mail_is_made_ready_and_sent_only_for_a_later_line() {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let (_kept, services) = linked_gmail();
        let handed = HandedOver::default();
        let (ready, waits, on) = (services.clone(), handed.clone(), bus.clone());
        thread::spawn(move || serve_prepare(&on, &[Writer::same_user()], true, &ready, &waits));
        let on = bus.clone();
        thread::spawn(move || {
            let writers = CallVerdict::WRITERS;
            serve_send(&on, &[Writer::same_user()], writers, &services, &handed)
        });
        let until = Instant::now() + Duration::from_secs(15);
        let mut n = 0;
        let mut ask = |client: &mut Client, ask: Value| loop {
            n += 1;
            match client.call(&format!("a-{n}"), &ask, Duration::from_secs(2)) {
                Ok(told) => break told,
                Err(error) => assert!(Instant::now() < until, "{error}"),
            }
        };
        let client = |service, stem| Client::new_private(&bus, service, stem, "asker").unwrap();
        let mut prepare = client(
            ServicesPrepareRequest::SERVICE,
            ServicesPrepareRequest::STEM,
        );
        let mut send = client(ServicesSendRequest::SERVICE, ServicesSendRequest::STEM);
        let mut judge = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        let mut call = |line: &str| {
            let mut verdict = verdict(line, true, json!({}));
            verdict.at_us = pai_bus::monotonic_us();
            judge.publish_json(verdict.at_us, &verdict).unwrap();
        };
        let mail = json!({"service": "gmail", "action": "send_mail", "to": ["bo@example.test"],
            "subject": "Friday", "text": "Dinner at seven."});
        call("l-1");
        let made = ask(&mut prepare, json!({"line": "l-1", "args": mail}));
        let made: ServicesPrepareReply = serde_json::from_value(made).unwrap();
        made.check().unwrap();
        let made = made.ready.expect("ready");
        assert!(made.read_back.contains("Dinner at seven."), "{made:?}");
        assert!(made.waits_ms > 100_000);
        assert_eq!(
            made.goes_to,
            ["bo@example.test"],
            "and not the account's own"
        );
        let yes = |line: &str| json!({"line": line, "id": made.id, "yes": true});
        assert_eq!(ask(&mut send, yes("l-1")), json!({"why": "not_called"}));
        assert_eq!(
            ask(
                &mut send,
                json!({"line": "l-1", "id": "other", "yes": true})
            ),
            json!({"why": "nothing_waits"})
        );
        call("l-2");
        let sent = ask(&mut send, yes("l-2"));
        assert!(sent["result"].is_object(), "{sent}");
        assert_eq!(
            ask(&mut send, yes("l-2")),
            json!({"why": "nothing_waits"}),
            "once"
        );
    }

    /// A no lets go of it, and with no private room nothing is made ready.
    #[test]
    fn a_no_lets_go_of_it_and_nobody_unknown_prepares_one() {
        let (_kept, services) = linked_gmail();
        let runtime = runtime().unwrap();
        let mail = json!({"line": "l-1", "args": {"service": "gmail", "action": "send_mail",
            "to": ["bo@example.test"], "subject": "Friday", "text": "Dinner."}});
        let of = |private| runtime.block_on(prepared(&mail, private, &services));
        assert_eq!(of(false).why.as_deref(), Some("not_the_owner"));
        let id = of(true).ready.unwrap().id;
        let handed: HandedOver = Arc::new(std::sync::Mutex::new(Some((id.clone(), 5))));
        let mut called = Called::default();
        called.take(&verdict("l-2", true, json!({})), 10);
        let no = json!({"line": "l-2", "id": id, "yes": false});
        let let_go = runtime.block_on(sent(&no, &services, &handed, &called));
        assert!(let_go.result.is_some(), "{let_go:?}");
        assert!(services.waits(&id).is_none());
    }

    /// Gmail took it and gave no answer: told as that, and it waits no longer.
    #[test]
    fn a_send_nobody_answered_is_told_as_unsure() {
        let (_kept, services) = linked_gmail_that(true);
        let runtime = runtime().unwrap();
        let mail = json!({"line": "l-1", "args": {"service": "gmail", "action": "send_mail",
            "to": ["bo@example.test"], "subject": "Friday", "text": "Dinner."}});
        let id = (runtime.block_on(prepared(&mail, true, &services)).ready).unwrap();
        let handed: HandedOver = Arc::new(std::sync::Mutex::new(Some((id.id.clone(), 5))));
        let mut called = Called::default();
        called.take(&verdict("l-2", true, json!({})), 10);
        let yes = json!({"line": "l-2", "id": id.id, "yes": true});
        let told = runtime.block_on(sent(&yes, &services, &handed, &called));
        told.check().unwrap();
        assert!(told.unsure && told.result.is_none(), "{told:?}");
        let why = told.why.unwrap();
        assert!(
            why.starts_with("nobody can tell whether it was done"),
            "{why}"
        );
        assert!(services.waits(&id.id).is_none());
    }
}
