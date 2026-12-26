//! `services/linked` on the bus (`pai_msgs::ServicesLinkedRequest`, contract 0.191): the mind asks
//! which accounts are linked, for a person who wants to know. Names alone: an address or a token
//! never goes on it.
//!
//! In a private room whoever speaks is the owner (`PAI_PRIVATE_ROOM`, as the voice has it for the
//! services themselves). Without it nobody can say yet whose line it is, so nobody is told.
use crate::{catalog, mail::Mail, net::Http, serve::Services};
use pai_bus::{Bus, Writer, service::Server};
use pai_msgs::{LinkedAccount, ServicesLinkedReply, ServicesLinkedRequest};
use serde_json::Value;
use std::{io, sync::Arc, thread, time::Duration};

/// The switch the voice and `pai-skills` read too (`docs/switches.md`).
pub const PRIVATE_ROOM: &str = "PAI_PRIVATE_ROOM";
/// This program on the bus.
const SOURCE: &str = "services";
/// One wait for an ask.
const WAIT: Duration = Duration::from_millis(250);
/// Between two tries for a bus that isn't there yet.
pub(crate) const AGAIN: Duration = Duration::from_secs(5);

/// The linked services as `list` has them, by the name a person says, each once, and what can be done
/// there: one service under two links has ended only when both have, and can do what either can.
pub fn accounts(list: &[Value]) -> Vec<LinkedAccount> {
    let mut linked: Vec<LinkedAccount> = Vec::new();
    for one in list {
        let Some(link) = one["code"].as_str().and_then(catalog::service) else {
            continue;
        };
        let name = catalog::service(catalog::asked_as(link.code)).map_or(link.name, |own| own.name);
        let link = LinkedAccount {
            name: name.to_owned(),
            ended: one["expired"] == true,
            cant_read: !link.reads(),
            cant_write: !link.writes(),
        };
        match linked.iter_mut().find(|known| known.name == name) {
            Some(known) if known.ended && !link.ended => *known = link,
            Some(known) if !link.ended => {
                known.cant_read &= link.cant_read;
                known.cant_write &= link.cant_write;
            }
            Some(_) => {}
            None => linked.push(link),
        }
    }
    linked
}

/// Answers for as long as the program runs, on a thread of its own: the services' own sockets never
/// wait for the bus.
pub fn start<H, M>(services: Arc<Services<H, M>>, private_room: bool)
where
    H: Http + Send + Sync + 'static,
    M: Mail + Send + Sync + 'static,
{
    thread::spawn(move || {
        let mut told = false;
        loop {
            let served = Bus::from_environment().and_then(|bus| {
                serve(&bus, ServicesLinkedRequest::CALLERS, private_room, || {
                    services.links()
                })
            });
            if let Err(error) = served
                && !told
            {
                eprintln!(
                    "pai-services: {} can't be served yet: {error}; tried again every {} s",
                    ServicesLinkedRequest::SERVICE,
                    AGAIN.as_secs()
                );
                told = true;
            }
            thread::sleep(AGAIN);
        }
    });
}

/// One service bound and answered until the bus gives an error.
fn serve(
    bus: &Bus,
    callers: &[Writer],
    private_room: bool,
    links: impl Fn() -> Vec<Value>,
) -> io::Result<()> {
    let mut asks = Server::bind_private(
        bus,
        ServicesLinkedRequest::SERVICE,
        ServicesLinkedRequest::STEM,
        SOURCE,
        callers,
    )?;
    loop {
        if let Some(call) = asks.recv(WAIT)? {
            let answer = answered(&call.body, private_room, &links);
            asks.reply(call, answer)?;
        }
    }
}

fn answered(
    body: &Value,
    private_room: bool,
    links: &impl Fn() -> Vec<Value>,
) -> Result<Value, String> {
    let ask = serde_json::from_value::<ServicesLinkedRequest>(body.clone())
        .ok()
        .filter(|ask| ask.check().is_ok())
        .ok_or_else(|| "bad_request".to_owned())?;
    if !private_room {
        eprintln!("pai-services: line {}: whose accounts, not known", ask.line);
        return Err(ServicesLinkedReply::NOT_THE_OWNER.to_owned());
    }
    let linked = accounts(&links());
    eprintln!("pai-services: line {}: {} linked", ask.line, linked.len());
    serde_json::to_value(ServicesLinkedReply { linked }).map_err(|_| "failed".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Client;
    use serde_json::json;

    fn links() -> Vec<Value> {
        vec![
            json!({"code": "gmail", "account": "ana@example.test", "expired": true}),
            json!({"code": "notion", "account": "", "expired": true}),
            json!({"code": "gmail", "account": "ana@example.test", "expired": false}),
            json!({"code": "no-such-service", "expired": false}),
        ]
    }

    #[test]
    fn each_service_is_named_once_and_nothing_else_of_it_is_told() {
        let line = json!({"line": "l-1"});
        let told = answered(&line, true, &links).unwrap();
        assert_eq!(
            told,
            json!({"linked": [{"name": "Gmail"}, {"name": "Notion", "ended": true}]})
        );
        // A Google sign-in only sends. With an app password beside it, mail can be read.
        let sign_in = json!({"code": "gmail-app", "expired": false});
        for (links, told) in [
            (
                vec![sign_in.clone()],
                json!({"name": "Gmail", "cant_read": true}),
            ),
            (
                vec![json!({"code": "gmail", "expired": false}), sign_in],
                json!({"name": "Gmail"}),
            ),
        ] {
            assert_eq!(json!(accounts(&links)), json!([told]));
        }
        assert_eq!(
            answered(&line, true, &Vec::new).unwrap(),
            json!({"linked": []})
        );
    }

    #[test]
    fn with_no_private_room_nobody_is_told() {
        let line = json!({"line": "l-1"});
        assert_eq!(answered(&line, false, &links), Err("not_the_owner".into()));
        assert_eq!(
            answered(&json!({}), true, &links),
            Err("bad_request".into())
        );
    }

    /// Over a real bus: the answer reaches who asks.
    #[test]
    fn the_answer_comes_over_the_bus() {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut asker = Client::new_private(
            &bus,
            ServicesLinkedRequest::SERVICE,
            ServicesLinkedRequest::STEM,
            "mind",
        )
        .unwrap();
        thread::spawn(move || serve(&bus, &[Writer::same_user()], true, links));
        let until = std::time::Instant::now() + Duration::from_secs(5);
        let mut n = 0;
        let told = loop {
            n += 1;
            let ask = json!({"line": "l-1"});
            match asker.call(&format!("s-{n}"), &ask, Duration::from_millis(500)) {
                Ok(told) => break told,
                Err(error) => assert!(std::time::Instant::now() < until, "{error}"),
            }
        };
        assert_eq!(told["linked"][0]["name"], "Gmail");
    }
}
