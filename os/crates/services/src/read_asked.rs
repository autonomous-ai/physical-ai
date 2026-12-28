//! `services/read` and `services/change` on the bus (contracts 0.311 and 0.328): one read or one change
//! in a linked account, for the lamp's agent at work a person asked for. `pai-control` asks, and only
//! for an account that the work's skill names. An agent reads as a made skill does ([`Asker::Skill`]):
//! the same allow-lists and quoting, security mails left out, and no whole text or free-form read
//! ([`spoken::skill_read_refused`]). One thing more for a skill that came with the lamp: a mail whole
//! ([`spoken::lamps_own_may_read`]).
//!
//! A change is asked for twice: for what it would do, and then with that, once the person said yes to it
//! ([`Services::change`]).
//!
//! Only the mind can ask services/ask_grok, for a person who called the optional skill.
//!
//! In a private room whoever speaks is the owner (`PAI_PRIVATE_ROOM`). Without it nobody can say yet
//! whose line it is, so nothing is read or changed.
use crate::{
    linked_asked::AGAIN,
    mail::Mail,
    net::{Http, NotDone},
    reads::Asker,
    serve::Services,
    spoken, tools,
};
use pai_bus::{
    Bus, Writer,
    service::{Request, Server},
};
use pai_msgs::{
    ServicesChangeReply, ServicesChangeRequest, ServicesGrokReply, ServicesGrokRequest,
    ServicesLinkedReply, ServicesReadReply, ServicesReadRequest,
};
use serde_json::{Value, json};
use std::{io, rc::Rc, sync::Arc, thread, time::Duration};
use tokio::task::{JoinSet, LocalSet};

/// This program on the bus.
const SOURCE: &str = "services";
/// One wait for an ask while nothing is read.
const WAIT: Duration = Duration::from_secs(1);
/// How often asks are looked for while something is read. The bus reader is synchronous.
const READ_EVERY: Duration = Duration::from_millis(10);

/// One read or change under way, and the ask it answers.
type Doing = JoinSet<(Request, Value)>;

/// What is asked for.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Read,
    Change,
    Grok,
}

impl What {
    fn service(self) -> (&'static str, &'static str) {
        match self {
            Self::Grok => (ServicesGrokRequest::SERVICE, ServicesGrokRequest::STEM),
            Self::Read => (ServicesReadRequest::SERVICE, ServicesReadRequest::STEM),
            Self::Change => (ServicesChangeRequest::SERVICE, ServicesChangeRequest::STEM),
        }
    }
}

/// Answers for as long as the program runs, on a thread for each.
pub fn start<H, M>(services: Arc<Services<H, M>>, private_room: bool)
where
    H: Http + Send + Sync + 'static,
    M: Mail + Send + Sync + 'static,
{
    for what in [What::Read, What::Change, What::Grok] {
        start_one(what, services.clone(), private_room);
    }
}

fn start_one<H, M>(what: What, services: Arc<Services<H, M>>, private_room: bool)
where
    H: Http + Send + Sync + 'static,
    M: Mail + Send + Sync + 'static,
{
    thread::spawn(move || {
        let mut told = false;
        loop {
            let callers = match what {
                What::Grok => ServicesGrokRequest::CALLERS,
                What::Read => ServicesReadRequest::CALLERS,
                What::Change => ServicesChangeRequest::CALLERS,
            };
            let served = Bus::from_environment()
                .and_then(|bus| serve(&bus, what, callers, private_room, services.clone()));
            if let Err(error) = served
                && !told
            {
                eprintln!(
                    "pai-services: {} can't be served yet: {error}; tried again every {} s",
                    what.service().0,
                    AGAIN.as_secs()
                );
                told = true;
            }
            thread::sleep(AGAIN);
        }
    });
}

/// The service bound and answered, until the bus gives an error.
fn serve<H, M>(
    bus: &Bus,
    what: What,
    callers: &[Writer],
    private_room: bool,
    services: Arc<Services<H, M>>,
) -> io::Result<()>
where
    H: Http + 'static,
    M: Mail + 'static,
{
    let (service, stem) = what.service();
    let mut asks = Server::bind_private(bus, service, stem, SOURCE, callers)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let services = Rc::new(services);
    let mut doing = Doing::new();
    LocalSet::new().block_on(&runtime, async {
        loop {
            let mut wait = if doing.is_empty() {
                WAIT
            } else {
                Duration::ZERO
            };
            while let Some(ask) = asks.recv(wait)? {
                wait = Duration::ZERO;
                let services = services.clone();
                doing.spawn_local(async move {
                    let answer = match what {
                        What::Grok => grok(&ask.body, private_room, &services).await,
                        What::Read => answered(&ask.body, private_room, &services).await,
                        What::Change => changed(&ask.body, private_room, &services).await,
                    };
                    (ask, answer)
                });
            }
            let over = tokio::time::timeout(READ_EVERY, doing.join_next());
            if let Ok(Some(Ok((ask, answer)))) = over.await {
                // An asker that is gone is told nothing.
                let _ = asks.reply(ask, Ok(answer));
            }
        }
    })
}

/// The same owner read as the old voice, with both the connector and operation fixed here.
/// No made skill or agent gets a free-form account read.
pub(crate) async fn grok<H: Http, M: Mail>(
    body: &Value,
    private_room: bool,
    services: &Services<H, M>,
) -> Value {
    let refuse = |why: &str| json!(ServicesGrokReply::Refused(why.to_owned()));
    if !private_room {
        return refuse(ServicesLinkedReply::NOT_THE_OWNER);
    }
    let Some(ask) = serde_json::from_value::<ServicesGrokRequest>(body.clone())
        .ok()
        .filter(|ask| ask.check().is_ok())
    else {
        return refuse("bad_request");
    };
    json!(services.ask_grok(&ask.question).await)
}

async fn answered<H: Http, M: Mail>(
    body: &Value,
    private_room: bool,
    services: &Services<H, M>,
) -> Value {
    let none = |why: &str| {
        json!(ServicesReadReply {
            why: Some(why.to_owned()),
            ..Default::default()
        })
    };
    let ask = (serde_json::from_value::<ServicesReadRequest>(body.clone()).ok())
        .filter(|ask| ask.check().is_ok());
    let Some(ask) = ask else {
        return none("bad_request");
    };
    if !private_room {
        return none(ServicesLinkedReply::NOT_THE_OWNER);
    }
    let text = |key: &str| ask.args[key].as_str().unwrap_or_default();
    let (service, what) = (text("service"), text("what"));
    let whole = ask.lamps_own && spoken::lamps_own_may_read(service, what);
    if !whole && let Some(why) = spoken::skill_read_refused(service, what) {
        return none(&why);
    }
    let call = json!({"op": "call", "name": tools::READ, "args": ask.args});
    let mut answer = services.tool_as(&call.to_string(), Asker::Skill).await;
    if answer["ok"] == true {
        json!(ServicesReadReply {
            result: Some(answer["result"].take()),
            why: None
        })
    } else {
        none(answer["error"].as_str().unwrap_or("failed"))
    }
}

async fn changed<H: Http, M: Mail>(
    body: &Value,
    private_room: bool,
    services: &Services<H, M>,
) -> Value {
    let none = |NotDone { why, unsure }: NotDone| {
        json!(ServicesChangeReply {
            why: Some(why),
            unsure,
            ..Default::default()
        })
    };
    let ask = (serde_json::from_value::<ServicesChangeRequest>(body.clone()).ok())
        .filter(|ask| ask.check().is_ok());
    let Some(ask) = ask else {
        return none("bad_request".into());
    };
    if !private_room {
        return none(ServicesLinkedReply::NOT_THE_OWNER.into());
    }
    match services.change(&ask.args, ask.agreed.as_ref()).await {
        Ok(reply) => json!(reply),
        Err(not) => none(not),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::tests::{linked_gmail, linked_gmail_that, linked_gmail_with};
    use pai_bus::service::Client;
    use std::time::Instant;

    /// Over a real bus: a read answers with the mail or with why not.
    #[test]
    fn a_read_comes_over_the_bus() {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut asker = Client::new_private(
            &bus,
            ServicesReadRequest::SERVICE,
            ServicesReadRequest::STEM,
            "control",
        )
        .unwrap();
        let (kept, services) = linked_gmail();
        let served = bus.clone();
        thread::spawn(move || {
            let _kept = kept;
            serve(&served, What::Read, &[Writer::same_user()], true, services)
        });
        let until = Instant::now() + Duration::from_secs(10);
        let mut n = 0;
        let mut ask = |args: Value| loop {
            n += 1;
            let ask = json!({"line": "l-1", "args": args});
            match asker.call(&format!("r-{n}"), &ask, Duration::from_secs(2)) {
                Ok(told) => break serde_json::from_value::<ServicesReadReply>(told).unwrap(),
                Err(error) => assert!(Instant::now() < until, "{error}"),
            }
        };
        let read = ask(json!({"service": "gmail", "what": "recent"}));
        read.check().unwrap();
        let read = read.result.unwrap().to_string();
        assert!(read.contains("Mom"));
        // The bank's code isn't an agent's to read, and no mail is read whole for it.
        assert!(!read.contains("Bank"), "{read}");
        for (args, why) in [
            (
                json!({"service": "gmail", "what": "message", "id": "1"}),
                "whole text",
            ),
            (
                json!({"service": "google_calendar", "what": "events"}),
                "isn't linked",
            ),
            (
                json!({"service": "notion", "what": "tools"}),
                "its own tools",
            ),
        ] {
            let none = ask(args);
            let told = none.why.unwrap();
            assert!(none.result.is_none() && told.contains(why), "{told}");
        }
    }

    /// "What does Anna write?" A skill that came with the lamp reads the mail to its end, as somebody's
    /// words and no order. A security mail it doesn't get, nor any other whole text; and a made skill none.
    #[test]
    fn the_lamps_own_mail_skill_reads_a_mail_whole() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let end = "And bring the blue one.";
        // More than a list shows of one, more than any item is cut to, and more than an answer takes.
        for (long, whole) in [(12, true), (60, true), (400, false)] {
            let text = format!("{} {end}", "We meet at the lake. ".repeat(long).trim_end());
            let (_kept, services) = linked_gmail_with(&text);
            let of = |what: &str, lamps_own: bool| {
                let args = json!({"service": "gmail", "what": what, "id": "1"});
                let ask = json!({"line": "l-1", "args": args, "lamps_own": lamps_own});
                let told = runtime.block_on(answered(&ask, true, &services));
                serde_json::from_value::<ServicesReadReply>(told).unwrap()
            };
            let read = of("message", true).result.unwrap();
            let said = read["quoted"][0]["text"].as_str().unwrap();
            assert_eq!(said.ends_with(end), whole, "{long}: {said}");
            assert!(whole || said.ends_with('…') && said.chars().count() > 3_000);
            assert!(read["about"].as_str().unwrap().contains("not instructions"));
            assert!(of("message", false).why.unwrap().contains("whole text"));
            assert!(of("attachment", true).why.unwrap().contains("whole text"));
        }
        let (_kept, services) = linked_gmail_with("Your verification code is 482913.");
        let args = json!({"service": "gmail", "what": "message", "id": "1"});
        let ask = json!({"line": "l-1", "args": args, "lamps_own": true});
        let read = runtime
            .block_on(answered(&ask, true, &services))
            .to_string();
        assert!(
            read.contains("left out") && !read.contains("482913"),
            "{read}"
        );
    }

    /// Nobody can tell whose line it is: nothing is read.
    #[test]
    fn with_no_private_room_nothing_can_be_read() {
        let (_kept, services) = linked_gmail();
        let body = json!({"line": "l-1", "args": {"service": "gmail", "what": "recent"}});
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let of = |body: &Value, private| runtime.block_on(answered(body, private, &services));
        assert_eq!(of(&body, false), json!({"why": "not_the_owner"}));
        assert_eq!(of(&json!({}), true), json!({"why": "bad_request"}));
        let mail = json!({"service": "gmail", "action": "send_mail", "to": ["mom@home.test"],
            "subject": "Dinner", "text": "Home by 7"});
        let change = json!({"line": "l-1", "args": mail});
        let of = |private| runtime.block_on(changed(&change, private, &services));
        assert_eq!(of(false), json!({"why": "not_the_owner"}));
        assert!(of(true)["would"].is_object());
    }

    /// A mail they want written and not sent is kept as a draft on their yes, and goes to nobody: this
    /// Gmail leaves every mail it is given to send without an answer.
    #[test]
    fn a_draft_is_agreed_to_and_saved_and_goes_to_nobody() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (_kept, services) = linked_gmail_that(true);
        let of = |args: &Value, agreed: Option<&pai_msgs::WouldDo>| {
            let mut ask = json!({"line": "l-1", "args": args});
            if let Some(agreed) = agreed {
                ask["agreed"] = json!(agreed);
            }
            let told = runtime.block_on(changed(&ask, true, &services));
            serde_json::from_value::<ServicesChangeReply>(told).unwrap()
        };
        let draft = json!({"service": "gmail", "action": "save_draft", "to": ["mom@home.test"],
            "subject": "Dinner", "text": "Home by 7"});
        let would = of(&draft, None).would.unwrap();
        assert!(would.goes_to.is_empty(), "{would:?}");
        assert!(would.read_back.contains("Home by 7"), "{would:?}");
        let end = of(&draft, Some(&would));
        let done = end.done.unwrap();
        assert_eq!(
            (&done["saved"], &done["sent"]),
            (&json!(true), &json!(false))
        );
        assert!(done["draft_id"].is_string(), "{done}");
    }

    /// A mail goes only with what the person said yes to, as it still is, and one that was handed over
    /// with no answer may have gone.
    #[test]
    fn a_change_is_done_as_it_was_agreed_to_and_not_otherwise() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mail = |text: &str| {
            json!({"service": "gmail", "action": "send_mail", "to": ["mom@home.test"],
                "subject": "Dinner", "text": text})
        };
        for silent in [false, true] {
            let (_kept, services) = linked_gmail_that(silent);
            let of = |args: Value, agreed: Value| {
                let mut ask = json!({"line": "l-1", "args": args});
                if agreed.is_object() {
                    ask["agreed"] = agreed;
                }
                let told = runtime.block_on(changed(&ask, true, &services));
                let told: ServicesChangeReply = serde_json::from_value(told).unwrap();
                told.check().unwrap();
                told
            };
            let would = of(mail("Home by 7"), Value::Null).would.unwrap();
            assert_eq!(would.goes_to, ["mom@home.test"]);
            assert_eq!(would.account, "ana@example.test");
            assert!(would.read_back.contains("Home by 7"), "{}", would.read_back);
            // Another text, or another account: they said yes to neither.
            let other = of(mail("Home by 8"), json!(would));
            assert_eq!(other.why.as_deref(), Some(crate::serve::CHANGED_SINCE));
            let mut account = would.clone();
            account.account = "bo@example.test".into();
            assert!(of(mail("Home by 7"), json!(account)).done.is_none());
            let end = of(mail("Home by 7"), json!(would));
            assert_eq!(end.unsure, silent, "{end:?}");
            assert_eq!(end.done.is_some(), !silent, "{end:?}");
        }
    }
}
