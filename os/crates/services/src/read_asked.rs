//! `services/read` on the bus (`pai_msgs::ServicesReadRequest`, contract 0.273): one read in a linked
//! account, for the line a person asks the talk in. The same allow-lists, quoting and masks as on the
//! tools' socket ([`Services::tool`]). What can be read now is kept on `services/offered`, so an
//! answer waits for nobody to know it.
//!
//! In a private room whoever speaks is the owner (`PAI_PRIVATE_ROOM`). Without it nobody can say yet
//! whose line it is, so nothing can be read, and `services/offered` says so.
use crate::{linked_asked::AGAIN, mail::Mail, net::Http, serve::Services, tools};
use pai_bus::{
    Bus, Writer,
    service::{Request, Server},
};
use pai_msgs::{ServicesLinkedReply, ServicesOffered, ServicesReadReply, ServicesReadRequest};
use serde_json::{Value, json};
use std::{io, rc::Rc, sync::Arc, thread, time::Duration};
use tokio::task::{JoinSet, LocalSet};

/// This program on the bus.
const SOURCE: &str = "services";
/// One wait for an ask while nothing is read. What can be read is looked at after each.
const WAIT: Duration = Duration::from_secs(1);
/// How often asks are looked for while something is read. The bus reader is synchronous.
const READ_EVERY: Duration = Duration::from_millis(10);

/// One read under way, and the ask it answers.
type Reading = JoinSet<(Request, Value)>;

/// Answers for as long as the program runs, on a thread of its own.
pub fn start<H, M>(services: Arc<Services<H, M>>, private_room: bool)
where
    H: Http + Send + Sync + 'static,
    M: Mail + Send + Sync + 'static,
{
    thread::spawn(move || {
        let mut told = false;
        loop {
            let callers = ServicesReadRequest::CALLERS;
            let served = Bus::from_environment()
                .and_then(|bus| serve(&bus, callers, private_room, services.clone()));
            if let Err(error) = served
                && !told
            {
                eprintln!(
                    "pai-services: {} can't be served yet: {error}; tried again every {} s",
                    ServicesReadRequest::SERVICE,
                    AGAIN.as_secs()
                );
                told = true;
            }
            thread::sleep(AGAIN);
        }
    });
}

/// The service bound and answered, and what can be read said at each change, until the bus gives an
/// error.
fn serve<H, M>(
    bus: &Bus,
    callers: &[Writer],
    private_room: bool,
    services: Arc<Services<H, M>>,
) -> io::Result<()>
where
    H: Http + 'static,
    M: Mail + 'static,
{
    let mut asks = Server::bind_private(
        bus,
        ServicesReadRequest::SERVICE,
        ServicesReadRequest::STEM,
        SOURCE,
        callers,
    )?;
    let mut offered = bus.publisher_declared(
        ServicesOffered::TOPIC,
        &ServicesOffered::declaration(),
        SOURCE,
    )?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let services = Rc::new(services);
    let (mut said, mut reading) = (None, Reading::new());
    LocalSet::new().block_on(&runtime, async {
        loop {
            let now = offered_now(private_room, &services.links());
            if said.as_ref() != Some(&now) {
                offered.publish_json(pai_bus::monotonic_us(), &now)?;
                said = Some(now);
            }
            let mut wait = if reading.is_empty() {
                WAIT
            } else {
                Duration::ZERO
            };
            while let Some(ask) = asks.recv(wait)? {
                wait = Duration::ZERO;
                let services = services.clone();
                reading.spawn_local(async move {
                    let answer = answered(&ask.body, private_room, &services).await;
                    (ask, answer)
                });
            }
            let over = tokio::time::timeout(READ_EVERY, reading.join_next());
            if let Ok(Some(Ok((ask, answer)))) = over.await {
                // An asker that is gone is told nothing.
                let _ = asks.reply(ask, Ok(answer));
            }
        }
    })
}

/// What can be read of the accounts in `links` that haven't ended.
fn offered_now(private_room: bool, links: &[Value]) -> ServicesOffered {
    let codes: Vec<&str> = (links.iter())
        .filter(|link| private_room && link["expired"] != true)
        .filter_map(|link| link["code"].as_str())
        .collect();
    ServicesOffered {
        read: tools::read_of(&codes),
        write: tools::write_of(&codes),
    }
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
    let call = json!({"op": "call", "name": tools::READ, "args": ask.args});
    let mut answer = services.tool(&call.to_string()).await;
    if answer["ok"] == true {
        json!(ServicesReadReply {
            result: Some(answer["result"].take()),
            why: None
        })
    } else {
        none(answer["error"].as_str().unwrap_or("failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::tests::linked_gmail;
    use pai_bus::service::Client;
    use std::time::Instant;

    /// Over a real bus: what can be read is there before anybody asks, and a read answers with the
    /// mail or with why not.
    #[test]
    fn what_can_be_read_is_kept_and_a_read_comes_over_the_bus() {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut asker = Client::new_private(
            &bus,
            ServicesReadRequest::SERVICE,
            ServicesReadRequest::STEM,
            "mind",
        )
        .unwrap();
        let (kept, services) = linked_gmail();
        let served = bus.clone();
        thread::spawn(move || {
            let _kept = kept;
            serve(&served, &[Writer::same_user()], true, services)
        });
        let until = Instant::now() + Duration::from_secs(10);
        let offered = loop {
            if let Some(said) = bus.latest(ServicesOffered::TOPIC).unwrap() {
                break said.parse::<ServicesOffered>().unwrap();
            }
            assert!(Instant::now() < until);
            thread::sleep(Duration::from_millis(20));
        };
        offered.check().unwrap();
        assert!(offered.read.unwrap().description.contains("gmail: recent"));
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
        assert!(read.result.unwrap().to_string().contains("Mom"));
        let none = ask(json!({"service": "notion", "what": "tools"}));
        assert!(none.result.is_none() && none.why.unwrap().contains("isn't linked"));
    }

    /// Nobody can tell whose line it is: nothing is offered, and nothing is read.
    #[test]
    fn with_no_private_room_nothing_can_be_read() {
        let links = [json!({"code": "gmail", "expired": false})];
        assert!(offered_now(true, &links).read.is_some());
        assert_eq!(offered_now(false, &links), ServicesOffered::default());
        let ended = [json!({"code": "gmail", "expired": true})];
        assert_eq!(offered_now(true, &ended), ServicesOffered::default());
        let (_kept, services) = linked_gmail();
        let body = json!({"line": "l-1", "args": {"service": "gmail", "what": "recent"}});
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let of = |body: &Value, private| runtime.block_on(answered(body, private, &services));
        assert_eq!(of(&body, false), json!({"why": "not_the_owner"}));
        assert_eq!(of(&json!({}), true), json!({"why": "bad_request"}));
    }
}
