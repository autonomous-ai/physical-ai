//! The settings the voice keeps, asked for a person by `pai-act` (`voice/set`,
//! `pai_msgs::VoiceSetRequest`, contract 0.167):
//!
//! - `watching_desk`: the lamp's yes to look at the people here. The voice
//!   keeps the yeses ([`crate::consent_out`] says them), so this one is kept
//!   by the same steps as its own spoken stop ([`crate::seen_yes::asked`]).
//! - `language` and `voice`: by root's helper, as the app's own change
//!   ([`crate::language_asked::set`]). The helper says it on the bus, and
//!   the voice takes it at its next line.
//!
//! The answer goes out once the setting is kept.
use pai_bus::service::{self, Server};
use pai_bus::{Bus, Writer};
use pai_msgs::{VoiceSetReply, VoiceSetRequest};
use serde_json::Value;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// The longest the thread waits at a time, so a stop is seen soon.
const STOP_WAIT: Duration = Duration::from_millis(250);

/// What came of one: what is kept now, or a short code why not.
type Kept = Result<VoiceSetReply, &'static str>;

/// One setting kept, by the program's own way of keeping it.
fn keep(name: &str, value: &str) -> Kept {
    match name {
        pai_msgs::WATCHING_DESK => crate::seen_yes::asked(value == "on").ok_or("not_kept"),
        pai_msgs::LANGUAGE | pai_msgs::VOICE => crate::language_asked::set(name, value),
        _ => Err("unknown_setting"),
    }
}

/// The thread that answers `voice/set`, stopped when dropped.
pub struct SettingsAsked {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SettingsAsked {
    /// Served on the lamp's bus with `PAI_BUS=on` (the product's). Without it
    /// nobody can ask, and the mind says so.
    pub fn from_environment() -> Option<Self> {
        if pai_env::var(crate::bus_out::ENVIRONMENT).as_deref() != Ok("on") {
            return None;
        }
        Bus::from_environment()
            .and_then(|bus| Self::start(&bus, &callers(), keep))
            .inspect_err(|error| {
                eprintln!(
                    "pai-voice: {} can't be served: {error}; no setting of the voice can be asked for",
                    VoiceSetRequest::SERVICE
                );
            })
            .ok()
    }

    /// `keep` is given the setting's name and value, and says what came of it.
    pub fn start(
        bus: &Bus,
        callers: &[Writer],
        keep: impl Fn(&str, &str) -> Kept + Send + 'static,
    ) -> io::Result<Self> {
        let mut asks = Server::bind_private(
            bus,
            VoiceSetRequest::SERVICE,
            VoiceSetRequest::STEM,
            crate::bus_out::SOURCE,
            callers,
        )?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("voice-set".into())
            .spawn({
                let stop = Arc::clone(&stop);
                move || {
                    while !stop.load(Ordering::Acquire) {
                        match asks.recv(STOP_WAIT) {
                            Ok(Some(call)) => {
                                let answer = answered(&call.body, &keep);
                                if let Err(error) = asks.reply(call, answer) {
                                    eprintln!("pai-voice: voice/set not answered: {error}");
                                }
                            }
                            Ok(None) => {}
                            Err(error) => {
                                eprintln!(
                                    "pai-voice: voice/set: the bus gave an error ({error}); nobody can ask until the voice starts again"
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

impl Drop for SettingsAsked {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn answered(body: &Value, keep: &impl Fn(&str, &str) -> Kept) -> Result<Value, String> {
    let ask = serde_json::from_value::<VoiceSetRequest>(body.clone())
        .ok()
        .filter(|ask| ask.check().is_ok())
        .ok_or_else(|| "bad_request".to_owned())?;
    let kept = keep(&ask.name, &ask.value);
    let came = kept
        .as_ref()
        .map_or_else(|why| *why, |kept| kept.value.as_str());
    // Every name and value is the table's own word.
    eprintln!(
        "pai-voice: voice/set in {}: {} {} asked: {came}",
        ask.line, ask.name, ask.value
    );
    serde_json::to_value(kept?).map_err(|_| "failed".to_owned())
}

/// `pai-act` alone, and off a lamp, where no unit names a caller (a Mac,
/// the virtual lamp's container), this process's own user, as `pai-gate`
/// takes `gate/ask_stop`.
fn callers() -> Vec<Writer> {
    let mut callers = VoiceSetRequest::CALLERS.to_vec();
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
    use std::cell::RefCell;

    #[test]
    fn an_ask_is_kept_as_asked_and_answered_with_what_came_of_it() {
        let asked = RefCell::new(None);
        let keep = |name: &str, value: &str| {
            asked.replace(Some((name.to_owned(), value.to_owned())));
            Ok(VoiceSetReply {
                value: value.to_owned(),
                changed: true,
                note: None,
            })
        };
        for (name, value) in [
            ("watching_desk", "off"),
            ("language", "es"),
            ("voice", "Brian"),
        ] {
            let ask = json!({"line": "l-1", "name": name, "value": value});
            let kept = json!({"value": value, "changed": true});
            assert_eq!(answered(&ask, &keep), Ok(kept));
            assert_eq!(asked.take(), Some((name.to_owned(), value.to_owned())));
        }
        // Nothing but the voice's own settings, at a value they take, is ever kept.
        for wrong in [
            json!({"line": "l-1", "name": "watching_desk"}),
            json!({"line": "", "name": "watching_desk", "value": "on"}),
            json!({"line": "l-1", "name": "watching_desk", "value": "maybe"}),
            json!({"line": "l-1", "name": "volume", "value": "louder"}),
            json!({"line": "l-1", "name": "language", "value": "Klingon"}),
        ] {
            assert_eq!(answered(&wrong, &keep), Err("bad_request".into()));
            assert_eq!(asked.take(), None, "{wrong}");
        }
        // One that could not be kept is never told as done.
        let ask = json!({"line": "l-1", "name": "watching_desk", "value": "off"});
        assert_eq!(
            answered(&ask, &|_, _| Err("not_kept")),
            Err("not_kept".into())
        );
    }
}
