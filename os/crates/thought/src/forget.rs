//! A private copy of memory's own match, for one transition only.
//! The notice and the page revision can arrive in either order.
use pai_bus::{Bus, service::Server};
use pai_msgs::thought_forget::{self, ForgetChange};
use std::io;
use std::sync::mpsc::{self, Receiver};

/// Accept from memory alone. No calls back to memory on this thread: the
/// store owner can be waiting for this receipt while the stream asks a page.
pub fn listen(bus: &Bus, source: &str, room: usize) -> io::Result<Receiver<ForgetChange>> {
    let server = Server::bind_private(
        bus,
        thought_forget::SERVICE,
        thought_forget::TYPE,
        source,
        thought_forget::CALLERS,
    )?;
    listen_on(server, room)
}

fn listen_on(server: Server, room: usize) -> io::Result<Receiver<ForgetChange>> {
    let (send, receive) = mpsc::sync_channel(room);
    pai_ipc::spawn_without_signals("forget", move || {
        let mut server = server;
        while let Ok(next) = server.recv(pai_msgs::MemoryPages::EVERY) {
            let Some(mut request) = next else {
                continue;
            };
            let result = serde_json::from_value::<ForgetChange>(request.body.take())
                .ok()
                .filter(ForgetChange::valid)
                .and_then(|change| {
                    let receipt = serde_json::json!({"forgot":change.after});
                    send.try_send(change).ok().map(|()| receipt)
                })
                .ok_or_else(|| "unavailable".to_owned());
            let _ = server.reply(request, result);
        }
    })?;
    Ok(receive)
}

/// Some marks have no private scope (old builds, a missed handoff, a
/// different operation). Never use another operation's words for those.
pub enum Forget {
    None,
    All,
    About(ForgetChange),
}

/// Each private call is issued *after* deletion, before any public notice.
/// Consume the words even if the notice was lost. A gap in the chain, an
/// unmarked event or a full forget always wins.
pub fn resolve(
    last: Option<&str>,
    page: Option<&str>,
    notices: &[Option<String>],
    all: bool,
    changes: Vec<ForgetChange>,
) -> Forget {
    if all || notices.iter().any(Option::is_none) {
        return Forget::All;
    }
    let known = |mark: &str| last == Some(mark) || changes.iter().any(|c| c.after == mark);
    if notices.iter().flatten().any(|m| !known(m))
        || (last.is_some() && page.is_some_and(|m| !known(m)))
    {
        return Forget::All;
    }
    let mut changes = changes.into_iter();
    let Some(mut result) = changes.next() else {
        return Forget::None;
    };
    if last != Some(result.before.as_str()) {
        return Forget::All;
    }
    for next in changes {
        if next.before != result.after {
            return Forget::All;
        }
        result.after = next.after;
        result.about.extend(next.about);
    }
    Forget::About(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn change(before: &str, after: &str, word: &str) -> ForgetChange {
        ForgetChange {
            before: before.into(),
            after: after.into(),
            about: vec![vec![word.into()]],
        }
    }

    #[test]
    fn a_single_forget_covers_both_notices_even_when_the_page_is_first() {
        for page in [None, Some("a"), Some("b")] {
            let first = resolve(Some("a"), page, &[], false, vec![change("a", "b", "party")]);
            assert!(matches!(first, Forget::About(_)));
            assert!(matches!(
                resolve(Some("b"), Some("b"), &[Some("b".into())], false, vec![]),
                Forget::None
            ));
        }
    }

    #[test]
    fn an_unmarked_event_a_gap_and_a_full_forget_never_borrow_a_scope() {
        for (page, notices, all) in [
            (Some("d"), vec![], false),
            (None, vec![None], false),
            (Some("b"), vec![], true),
            (None, vec![Some("c".into())], false),
        ] {
            assert!(matches!(
                resolve(
                    Some("a"),
                    page,
                    &notices,
                    all,
                    vec![change("a", "b", "party")]
                ),
                Forget::All
            ));
        }
        assert!(matches!(
            resolve(
                Some("a"),
                Some("c"),
                &[],
                false,
                vec![change("b", "c", "party")]
            ),
            Forget::All
        ));
        assert!(matches!(
            resolve(Some("a"), Some("b"), &[], false, vec![]),
            Forget::All
        ));
    }

    #[test]
    fn two_requests_are_applied_in_order_even_with_only_the_final_page() {
        let Forget::About(c) = resolve(
            Some("a"),
            Some("c"),
            &[],
            false,
            vec![change("a", "b", "party"), change("b", "c", "bun")],
        ) else {
            panic!()
        };
        assert!(c.matches("parties") && c.matches("BÚN") && !c.matches("particular"));
        assert_eq!((c.before.as_str(), c.after.as_str()), ("a", "c"));
    }

    #[test]
    fn the_private_receipt_and_the_public_notice_have_no_words() {
        use pai_bus::{
            Writer,
            service::{Caller, Client},
        };
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let unit = thought_forget::CALLERS[0].unit;
        let caller = Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some(unit.into()),
        };
        let server = Server::bind_private_for_test(
            &bus,
            thought_forget::SERVICE,
            thought_forget::TYPE,
            "thought",
            &[Writer::new(unit, "root")],
            caller,
        )
        .unwrap();
        let rx = listen_on(server, 1).unwrap();
        let mut client = Client::new_private(
            &bus,
            thought_forget::SERVICE,
            thought_forget::TYPE,
            "memory",
        )
        .unwrap();
        let body = serde_json::to_value(change("a", "b", "walnut")).unwrap();
        let sent = std::time::Instant::now();
        let receipt = client.call("first", &body, crate::day::WAIT).unwrap();
        eprintln!("private change receipt {:?}", sent.elapsed());
        assert_eq!(receipt, serde_json::json!({"forgot":"b"}));
        assert!(client.call("full", &body, crate::day::WAIT).is_err());
        assert!(rx.try_recv().unwrap().matches("Walnuts"));
        assert_eq!(
            client.call("first", &body, crate::day::WAIT).unwrap(),
            receipt
        );
        assert!(rx.try_recv().is_err());
        assert!(
            client
                .call(
                    "bad",
                    &serde_json::json!({"before":"b","after":"c","about":[]}),
                    crate::day::WAIT
                )
                .is_err()
        );
        assert!(rx.try_recv().is_err());
        let event = serde_json::from_value::<pai_msgs::MemoryForgotOne>(receipt).unwrap();
        assert_eq!(event.forgot.as_deref(), Some("b"));
    }
}
