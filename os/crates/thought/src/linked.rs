//! Which accounts are linked, for the question whether a skill fits (contract 0.326): a skill that reads
//! somebody's calendar has no moment without it. `pai-services` keeps the links and is asked by its private
//! `services/linked`, names and link capabilities only. Linking one is said on no topic, so it is asked again each minute somebody
//! is there, as the question itself is, and nothing waits for the answer.
use pai_bus::{Bus, service::Client};
use pai_msgs::{LinkedAccount, ServicesLinkedReply, ServicesLinkedRequest as Ask};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

/// Between two asks.
const EVERY: Duration = Duration::from_secs(60);
/// The longest one takes.
const WITHIN: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Linked {
    /// Public names and capabilities, absent while unknown.
    names: Option<Vec<LinkedAccount>>,
    asking: Option<JoinHandle<Option<Vec<LinkedAccount>>>>,
    asked: Option<Instant>,
}

impl Linked {
    /// Takes in an answer that came, and asks `pai-services` on `asks` again once it is time.
    pub async fn follow(&mut self, asks: &Bus, at: Instant) -> Option<Vec<LinkedAccount>> {
        let asks = asks.clone();
        self.asking(at, move || asked(&asks)).await
    }

    async fn asking(
        &mut self,
        at: Instant,
        ask: impl FnOnce() -> Option<Vec<LinkedAccount>> + Send + 'static,
    ) -> Option<Vec<LinkedAccount>> {
        if let Some(came) = self.asking.take_if(|asking| asking.is_finished()) {
            self.names = came.await.ok().flatten();
        }
        let due = (self.asked).is_none_or(|asked| at.saturating_duration_since(asked) >= EVERY);
        if due && self.asking.is_none() {
            self.asked = Some(at);
            self.asking = Some(tokio::task::spawn_blocking(ask));
        }
        self.names.clone()
    }
}

/// Those linked now. None when it can't be said: no `pai-services`, or nobody knows whose they are.
fn asked(asks: &Bus) -> Option<Vec<LinkedAccount>> {
    let servers = ServicesLinkedReply::WRITERS;
    let mut client =
        Client::new_private_from(asks, Ask::SERVICE, Ask::STEM, "thought", servers).ok()?;
    let line = format!("fits-{}", pai_bus::monotonic_us());
    let body = serde_json::to_value(Ask { line: line.clone() }).ok()?;
    names(&client.call(&line, &body, WITHIN).ok()?)
}

/// Only account facts supplied by the service. No reply is different from an empty list.
fn names(reply: &serde_json::Value) -> Option<Vec<LinkedAccount>> {
    let reply: ServicesLinkedReply = serde_json::from_value(reply.clone()).ok()?;
    Some(reply.linked)
}

/// What a link allows is separate from the skill's own permission and from any content.
pub fn for_read(name: &str, links: Option<&[LinkedAccount]>) -> String {
    let status = match links {
        None => return format!("Needs permission to read {name}. Its link status is unknown."),
        Some(links) => match links.iter().find(|a| a.name == name) {
            None => format!("{name} isn't linked."),
            Some(link) if link.ended => format!("The link to {name} has ended."),
            Some(link) if link.cant_read => format!("{name} is linked but can't be read."),
            Some(_) => format!("{name} is linked for reading."),
        },
    };
    format!("Needs permission to read {name}. {status}")
}

pub fn told(links: Option<&[LinkedAccount]>) -> String {
    let Some(links) = links else {
        return String::new();
    };
    if links.is_empty() {
        return "No account is linked, so no skill of yours can read a calendar or mail.\n".into();
    }
    let readable: Vec<_> = links
        .iter()
        .filter(|a| !a.ended && !a.cant_read)
        .map(|a| a.name.as_str())
        .collect();
    let mut text = String::new();
    if !readable.is_empty() {
        text = format!(
            "Linked accounts, which your skills can read: {}.\n",
            readable.join(", ")
        );
    }
    for account in links {
        if account.ended {
            text.push_str(&format!("The link to {} has ended.\n", account.name));
        } else if account.cant_read {
            text.push_str(&format!("{} is linked but can't be read.\n", account.name));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// It is asked at once, then once a minute, one ask at a time, and what isn't known any more is
    /// told no more.
    #[tokio::test]
    async fn the_links_are_asked_once_a_minute() {
        let (mut linked, start) = (Linked::default(), Instant::now());
        let calendar = || names(&json!({"linked":[{"name":"Google Calendar"}]}));
        assert_eq!(linked.asking(start, calendar).await, None, "under way");
        while !linked.asking.as_ref().unwrap().is_finished() {
            tokio::task::yield_now().await;
        }
        let soon = start + EVERY / 2;
        let not_yet = || -> Option<Vec<LinkedAccount>> { panic!("asked too soon") };
        assert_eq!(linked.asking(soon, not_yet).await, calendar());
        assert!(linked.asking.is_none());
        assert_eq!(linked.asking(start + EVERY, || None).await, calendar());
        while !linked.asking.as_ref().unwrap().is_finished() {
            tokio::task::yield_now().await;
        }
        assert_eq!(linked.asking(start + EVERY, not_yet).await, None);
    }

    #[test]
    fn permission_to_read_is_not_assumed_from_a_link() {
        let links = names(&json!({"linked":[{"name":"Gmail","cant_read":true},{"name":"Google Calendar"},{"name":"Drive","ended":true}]})).unwrap();
        let of = |name| for_read(name, Some(&links));
        assert!(of("Gmail").contains("linked but can't be read"));
        assert!(of("Google Calendar").contains("linked for reading"));
        assert!(of("Drive").contains("has ended"));
        assert!(of("Tasks").contains("isn't linked"));
        assert!(for_read("Gmail", None).contains("unknown"));
        assert!(
            told(Some(&links))
                .starts_with("Linked accounts, which your skills can read: Google Calendar.\n")
        );
        assert!(told(Some(&[])).starts_with("No account is linked"));
        assert_eq!(told(None), "");
    }
}
