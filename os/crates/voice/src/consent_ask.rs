//! "Stop looking at me", and "you can look again", asked by `pai-mind`
//! (`consent/ask`, `pai_msgs::ConsentAskRequest`, contract 0.168): the voice
//! keeps the lamp's yeses ([`crate::consent_out`] says them), so it alone
//! writes this one too, by the same steps as its own spoken stop
//! ([`crate::seen_yes::asked`]). The answer goes out once the choice is
//! kept; every reader hears it on `consent/state` at once.
use pai_bus::service::{self, Server};
use pai_bus::{Bus, Writer};
use pai_msgs::{ConsentAskReply, ConsentAskRequest};
use serde_json::Value;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// The longest the thread waits at a time, so a stop is seen soon.
const STOP_WAIT: Duration = Duration::from_millis(250);

/// The thread that answers `consent/ask`, stopped when dropped.
pub struct ConsentAsks {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ConsentAsks {
    /// Served on the lamp's bus with `PAI_BUS=on` (the product's), kept by
    /// [`crate::seen_yes::asked`]. Without it nobody can ask, and the mind
    /// says so.
    pub fn from_environment() -> Option<Self> {
        if pai_env::var(crate::bus_out::ENVIRONMENT).as_deref() != Ok("on") {
            return None;
        }
        Bus::from_environment()
            .and_then(|bus| Self::start(&bus, &callers(), crate::seen_yes::asked))
            .inspect_err(|error| {
                eprintln!(
                    "pai-voice: {} can't be served: {error}; nobody can ask the lamp to stop looking",
                    ConsentAskRequest::SERVICE
                );
            })
            .ok()
    }

    /// `keep` is given what was asked, whether to look, and says what came
    /// of it; `None` when it could not be kept.
    pub fn start(
        bus: &Bus,
        callers: &[Writer],
        keep: impl Fn(bool) -> Option<ConsentAskReply> + Send + 'static,
    ) -> io::Result<Self> {
        let mut asks = Server::bind_private(
            bus,
            ConsentAskRequest::SERVICE,
            ConsentAskRequest::STEM,
            crate::bus_out::SOURCE,
            callers,
        )?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("consent-ask".into())
            .spawn({
                let stop = Arc::clone(&stop);
                move || {
                    while !stop.load(Ordering::Acquire) {
                        match asks.recv(STOP_WAIT) {
                            Ok(Some(call)) => {
                                let answer = answered(&call.body, &keep);
                                if let Err(error) = asks.reply(call, answer) {
                                    eprintln!("pai-voice: consent/ask not answered: {error}");
                                }
                            }
                            Ok(None) => {}
                            Err(error) => {
                                eprintln!(
                                    "pai-voice: consent/ask: the bus gave an error ({error}); nobody can ask until the voice starts again"
                                );
                                return;
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for ConsentAsks {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn answered(
    body: &Value,
    keep: &impl Fn(bool) -> Option<ConsentAskReply>,
) -> Result<Value, String> {
    let ask = serde_json::from_value::<ConsentAskRequest>(body.clone())
        .ok()
        .filter(|ask| ask.check().is_ok())
        .ok_or_else(|| "bad_request".to_owned())?;
    let kept = keep(ask.looking).ok_or_else(|| "not_kept".to_owned())?;
    eprintln!(
        "pai-voice: consent/ask in {}: looking {}",
        ask.line,
        if kept.looking { "on" } else { "off" }
    );
    serde_json::to_value(kept).map_err(|_| "failed".to_owned())
}

/// `pai-mind` alone, and off a lamp, where no unit names a caller (a Mac,
/// the virtual lamp's container), this process's own user, as `pai-gate`
/// takes `gate/ask_stop`.
fn callers() -> Vec<Writer> {
    let mut callers = ConsentAskRequest::CALLERS.to_vec();
    let container = pai_env::var("LAMPOS_CONTAINER").as_deref() == Ok("1");
    if service::GUESSES_SAME_USER_CALLERS || container {
        callers.push(Writer::same_user());
    }
    callers
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    #[test]
    fn an_ask_is_kept_as_asked_and_answered_with_what_came_of_it() {
        let asked = Cell::new(None);
        let keep = |looking: bool| {
            asked.set(Some(looking));
            Some(ConsentAskReply {
                looking,
                changed: true,
                said_back: false,
            })
        };
        assert_eq!(
            answered(&json!({"line": "l-1", "looking": false}), &keep),
            Ok(json!({"looking": false, "changed": true, "said_back": false}))
        );
        assert_eq!(asked.take(), Some(false));
        // Nothing that doesn't say which way is ever kept.
        for wrong in [
            json!({"line": "l-1"}),
            json!({"looking": true}),
            json!({"line": "", "looking": true}),
            json!({"line": "l-1", "looking": "no"}),
        ] {
            assert_eq!(answered(&wrong, &keep), Err("bad_request".into()));
            assert_eq!(asked.take(), None, "{wrong}");
        }
        // One that could not be written is never told as done.
        assert_eq!(
            answered(&json!({"line": "l-1", "looking": false}), &|_| None),
            Err("not_kept".into())
        );
    }
}
