//! Which accounts are linked, for the question whether a skill fits (contract 0.326): a skill that reads
//! somebody's calendar has no moment without it. `pai-services` keeps the links and is asked by its private
//! `services/linked`, names alone. Linking one is said on no topic, so it is asked again each minute somebody
//! is there, as the question itself is, and nothing waits for the answer.
use pai_bus::{Bus, service::Client};
use pai_msgs::{ServicesLinkedReply, ServicesLinkedRequest as Ask};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

/// Between two asks.
const EVERY: Duration = Duration::from_secs(60);
/// The longest one takes.
const WITHIN: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Linked {
    /// Their names, as a person says them; none while that isn't known.
    names: Option<Vec<String>>,
    asking: Option<JoinHandle<Option<Vec<String>>>>,
    asked: Option<Instant>,
}

impl Linked {
    /// Takes in an answer that came, and asks `pai-services` on `asks` again once it is time.
    pub async fn follow(&mut self, asks: &Bus, at: Instant) -> Option<Vec<String>> {
        let asks = asks.clone();
        self.asking(at, move || asked(&asks)).await
    }

    async fn asking(
        &mut self,
        at: Instant,
        ask: impl FnOnce() -> Option<Vec<String>> + Send + 'static,
    ) -> Option<Vec<String>> {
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
fn asked(asks: &Bus) -> Option<Vec<String>> {
    let servers = ServicesLinkedReply::WRITERS;
    let mut client =
        Client::new_private_from(asks, Ask::SERVICE, Ask::STEM, "thought", servers).ok()?;
    let line = format!("fits-{}", pai_bus::monotonic_us());
    let body = serde_json::to_value(Ask { line: line.clone() }).ok()?;
    names(&client.call(&line, &body, WITHIN).ok()?)
}

/// The names in `reply`, without one whose link has ended: no skill can read that.
fn names(reply: &serde_json::Value) -> Option<Vec<String>> {
    let reply: ServicesLinkedReply = serde_json::from_value(reply.clone()).ok()?;
    let live = reply.linked.into_iter().filter(|one| !one.ended);
    Some(live.map(|one| one.name).collect())
}

/// They as the question is told them; nothing while that isn't known.
pub fn told(names: Option<&[String]>) -> String {
    match names {
        None => String::new(),
        Some([]) => {
            "No account is linked, so no skill of yours can read a calendar or mail.\n".to_owned()
        }
        Some(names) => format!(
            "Linked accounts, which your skills can read: {}.\n",
            names.join(", ")
        ),
    }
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
        let calendar = || Some(vec!["Google Calendar".to_owned()]);
        assert_eq!(linked.asking(start, calendar).await, None, "under way");
        while !linked.asking.as_ref().unwrap().is_finished() {
            tokio::task::yield_now().await;
        }
        let soon = start + EVERY / 2;
        let not_yet = || -> Option<Vec<String>> { panic!("asked too soon") };
        assert_eq!(linked.asking(soon, not_yet).await, calendar());
        assert!(linked.asking.is_none());
        assert_eq!(linked.asking(start + EVERY, || None).await, calendar());
        while !linked.asking.as_ref().unwrap().is_finished() {
            tokio::task::yield_now().await;
        }
        assert_eq!(linked.asking(start + EVERY, not_yet).await, None);
    }

    #[test]
    fn what_is_linked_is_told_by_name_and_an_ended_link_is_none() {
        let reply =
            json!({"linked": [{"name": "Gmail", "ended": true}, {"name": "Google Calendar"}]});
        let linked = names(&reply).unwrap();
        assert_eq!(
            told(Some(&linked)),
            "Linked accounts, which your skills can read: Google Calendar.\n"
        );
        let none = names(&json!({"linked": [{"name": "Gmail", "ended": true}]})).unwrap();
        assert!(told(Some(&none)).starts_with("No account is linked"));
        assert_eq!(told(None), "");
    }
}
