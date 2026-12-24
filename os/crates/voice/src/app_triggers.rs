//! A spoken line that is a running app's trigger, word for word, starts that
//! app in code ([`said`]), with no model. On the voice's own chat the model
//! can also request one through [`START_APP`] (#7415). Either way only the
//! manifest's own trigger is sent to pai-control, and an app that takes the
//! request within [`HOLD`] speaks for itself.
use pai_msgs::{AppTook, AppTrigger, AppTriggers, AppsTriggers};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// The removed switch's name, kept only as the label the second route's
/// log lines carry and the coordinator passes on (always on since 11 Dec).
pub const ENVIRONMENT: &str = "PAI_APP_TRIGGERS";
/// How long `start_app` waits for the app to accept a request.
pub const HOLD: Duration = Duration::from_secs(3);

/// Always on: the switch was removed (it was on in the product). Kept for
/// the second route's callers.
pub fn on() -> bool {
    true
}

/// The words the lamp itself reads as an answer or a command: a trigger made
/// only of these ("yes go ahead", "send it now", "forget everything") is no
/// trigger an app may hold, whatever its manifest says, or it would take the
/// person's reply to the lamp (#7736).
const LAMPS_OWN: &[&str] = &[
    "yes",
    "yeah",
    "yep",
    "no",
    "nope",
    "ok",
    "okay",
    "sure",
    "stop",
    "cancel",
    "forget",
    "send",
    "go",
    "ahead",
    "it",
    "now",
    "everything",
    "that",
    "this",
    "never",
    "mind",
    "please",
    "do",
    "the",
    "a",
    "confirm",
    "delete",
    "remove",
    "rename",
    "change",
    "keep",
    "not",
    "all",
    "thanks",
    "thank",
    "you",
    "start",
    "again",
    "continue",
    "proceed",
];

/// The typed apostrophe and the curly one speech to text may write.
const APOSTROPHES: [char; 2] = ['\'', '\u{2019}'];

/// A line's words, lower case, without apostrophes ("it's" and "its" are one).
fn words(line: &str) -> Vec<String> {
    line.split(|c: char| !c.is_alphanumeric() && !APOSTROPHES.contains(&c))
        .map(|word| word.replace(APOSTROPHES, "").to_lowercase())
        .filter(|word| !word.is_empty())
        .collect()
}

/// Tell pai-control `line` says `app`'s `trigger` and wait up to `hold` for
/// that app to take that request: whether it did. The app is told the
/// manifest's own trigger words and never the line around them (apps.md:
/// "its phrases, never the words around them"). `took` is this line's own
/// answers; one for another request or app is not an answer.
pub fn told_and_taken(
    publish: impl FnOnce(AppTrigger),
    took: &Receiver<AppTook>,
    request: u64,
    (app, trigger): (String, String),
    at_ms: u64,
    hold: Duration,
) -> bool {
    // A took left from before this line is not its answer.
    while took.try_recv().is_ok() {}
    publish(AppTrigger {
        turn: request,
        app: app.clone(),
        phrase: trigger.clone(),
        trigger,
        at_ms,
    });
    let end = std::time::Instant::now() + hold;
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        match took.recv_timeout(left) {
            Ok(answer) if answer.turn == request && answer.app == app => return true,
            Ok(_) => continue,
            Err(_) => return false,
        }
    }
}

/// The lines waiting for an app to take them, by request: the `app-took`
/// thread hands each took to its own line, so no lock is held across a wait
/// and one line's wait never delays, or drops the reply of, another's.
type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<AppTook>>>>;

/// What the voice knows of the running apps and can ask of them: the
/// triggers they list now, and an app told one of its own triggers for a
/// request, whether it took it. The bus's ([`AppTaker`]); a test's own.
pub trait Apps: Send + Sync {
    /// The running apps' triggers, as checked ([`AppTriggers::check`]):
    /// none when `apps/triggers` is old or unreadable.
    fn running(&self) -> Vec<AppsTriggers>;
    /// `request`'s app told its `trigger`, and whether it took it within
    /// [`HOLD`]. Blocking.
    fn take(&self, request: u64, app: &str, trigger: &str) -> bool;
}

/// The bus side of [`Apps`]: the latest `apps/triggers`, `apps/trigger` out
/// and `apps/took` in.
pub struct AppTaker {
    bus: pai_bus::Bus,
    publisher: Mutex<pai_bus::Publisher>,
    waiting: Waiting,
}

impl AppTaker {
    /// The bus at `root`, with the `apps/trigger` publisher and the thread
    /// that hands each `apps/took` to the line that waits for it. `None`
    /// when the bus cannot be reached: every line goes to the model as
    /// ever.
    pub fn start(root: &Path) -> Option<Arc<Self>> {
        let bus = pai_bus::Bus::new(root).ok()?;
        let publisher = bus
            .publisher_declared(AppTrigger::TOPIC, &AppTrigger::declaration(), "voice")
            .ok()?;
        let mut tooks = bus.subscribe(AppTook::TOPIC, "voice").ok()?;
        let waiting: Waiting = Arc::default();
        let hand_on = waiting.clone();
        // The bus's subscriber waits on this thread; each line's wait is a channel.
        std::thread::Builder::new()
            .name("app-took".into())
            .spawn(move || {
                while let Ok(message) = tooks.recv(Duration::from_secs(1)) {
                    let Some(message) = message else { continue };
                    if let Ok(took) = message.parse::<AppTook>()
                        && took.check().is_ok()
                        && let Ok(waiting) = hand_on.lock()
                        && let Some(line) = waiting.get(&took.turn)
                    {
                        let _ = line.send(took);
                    }
                }
            })
            .ok()?;
        Some(Arc::new(Self {
            bus,
            publisher: Mutex::new(publisher),
            waiting,
        }))
    }
}

impl Apps for AppTaker {
    fn running(&self) -> Vec<AppsTriggers> {
        self.bus
            .latest(AppTriggers::TOPIC)
            .ok()
            .flatten()
            .filter(|message| !message.expired)
            .and_then(|message| message.parse::<AppTriggers>().ok())
            .filter(|triggers| triggers.check().is_ok())
            .map(|triggers| triggers.apps)
            .unwrap_or_default()
    }

    fn take(&self, request: u64, app: &str, trigger: &str) -> bool {
        let (send, took) = mpsc::channel::<AppTook>();
        match self.waiting.lock() {
            Ok(mut waiting) => waiting.insert(request, send),
            Err(_) => return false,
        };
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let taken = told_and_taken(
            |trigger| {
                // Held for the one publish, never across the wait.
                if let Ok(mut publisher) = self.publisher.lock() {
                    crate::bus_out::loud(
                        publisher.publish_json(pai_ipc::monotonic_us(), &trigger),
                        publisher.topic(),
                    );
                }
            },
            &took,
            request,
            (app.to_owned(), trigger.to_owned()),
            now_ms,
            HOLD,
        );
        if let Ok(mut waiting) = self.waiting.lock() {
            waiting.remove(&request);
        }
        taken
    }
}

/// Whether a trigger is made only of the lamp's own words ([`LAMPS_OWN`]).
fn is_lamps_own(trigger: &str) -> bool {
    let own = words(trigger);
    own.is_empty() || own.iter().all(|word| LAMPS_OWN.contains(&word.as_str()))
}

/// The running app and its own trigger that `line` says, word for word
/// whatever the case or punctuation, with nothing before or after it. The
/// caller takes the lamp's name off first. None for a trigger made only of
/// the lamp's own words ([`LAMPS_OWN`]), and none when two apps have it:
/// nothing says which was meant.
pub fn said(line: &str, running: &[AppsTriggers]) -> Option<(String, String)> {
    let line = words(line);
    if line.is_empty() {
        return None;
    }
    let mut matching = running.iter().filter_map(|app| {
        app.triggers
            .iter()
            .find(|trigger| words(trigger) == line && !is_lamps_own(trigger))
            .map(|trigger| (app.app.clone(), trigger.clone()))
    });
    let first = matching.next()?;
    matching.next().is_none().then_some(first)
}

/// The apps the model may start, held by the tool settings (which are
/// compared and printed in tests): the same handle is the same apps.
#[derive(Clone)]
pub struct AppStart(pub Arc<dyn Apps>);

impl std::fmt::Debug for AppStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AppStart")
    }
}

impl PartialEq for AppStart {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for AppStart {}

#[cfg(test)]
mod tests;
