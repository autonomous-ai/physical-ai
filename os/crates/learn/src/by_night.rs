//! The night on a lamp ([`pai_learn::night`]): in the lamp's quiet, with the privacy slide open, on a
//! thread of its own, so a day read at the model holds up neither the list nor a stop.
use crate::{LEARN_LOOK, chat, runtime, whole_answer};
use pai_bus::{Bus, Subscriber, monotonic_us, service::Client};
use pai_learn::learner::{EVERY_US, quiet};
use pai_learn::night::{Night, Step, World};
use pai_learn::{PUBLISHER, SUBSCRIBER};
use pai_msgs::memory_night::{Ask, SERVER, SERVICE, TYPE};
use pai_msgs::{GateSenses, SlideState};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;
use tokio::sync::watch;

/// The most an ask of memory is waited for: a day of a full store is read and checked in it.
const MEMORY_WITHIN: Duration = Duration::from_secs(5);
/// The most bytes of a text memory gives: its own bound, and the message round it.
const MOST_TEXT: usize = 128 * 1024;

/// Whether the privacy slide is open, by the gate's last word while that lasts.
pub struct Slide {
    pub(super) senses: Subscriber,
    open_at: Option<u64>,
    says: watch::Sender<bool>,
}

impl Slide {
    /// The slide, and where its state is read. Shut until the gate says otherwise.
    pub fn new(bus: &Bus) -> std::io::Result<(Self, watch::Receiver<bool>)> {
        let (topic, of) = (GateSenses::TOPIC, GateSenses::TYPE);
        // The kernel names a writer on Linux alone.
        let senses = if cfg!(target_os = "linux") {
            bus.subscribe_from(topic, SUBSCRIBER, of, GateSenses::WRITERS)?
        } else {
            bus.subscribe_typed(topic, SUBSCRIBER, of)?
        };
        let (says, open) = watch::channel(false);
        let slide = Self {
            senses,
            open_at: None,
            says,
        };
        Ok((slide, open))
    }

    /// Takes what the gate said since.
    pub fn look(&mut self) {
        while let Ok(Some(message)) = self.senses.recv(Duration::ZERO) {
            if let Ok(senses) = message.parse::<GateSenses>() {
                let open = senses.slide() == SlideState::Open;
                self.open_at = open.then(monotonic_us);
            }
        }
        let lasts = GateSenses::LASTS.as_micros() as u64;
        let open = self
            .open_at
            .is_some_and(|at| monotonic_us().saturating_sub(at) < lasts);
        self.says
            .send_if_modified(|said| std::mem::replace(said, open) != open);
    }
}

/// Memory and the model, as the night asks them.
struct Lamp {
    runtime: tokio::runtime::Runtime,
    config: PathBuf,
    night: Client,
    open: watch::Receiver<bool>,
    /// When the last line was heard, 0 for none yet.
    heard_us: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}

impl Lamp {
    /// Whether nobody is talking with it, by the last line heard.
    fn is_quiet(&self) -> bool {
        let heard = self.heard_us.load(Ordering::Relaxed);
        quiet(monotonic_us(), (heard != 0).then_some(heard))
    }
}

impl World for Lamp {
    fn memory(
        &mut self,
        ask: &Ask,
        said: Option<&Value>,
    ) -> Result<(Value, Option<Value>), String> {
        let ask = serde_json::to_value(ask).map_err(|_| "an ask".to_owned())?;
        let said = said.map(|said| said.to_string().into_bytes());
        let id = pai_mind::new_id("night");
        let (answer, text) = self
            .night
            .call_attached(&id, &ask, said.as_deref(), MOST_TEXT, MEMORY_WITHIN)
            .map_err(|error| format!("memory: {error}"))?;
        let text = text.map(|text| serde_json::from_slice(&text)).transpose();
        Ok((answer, text.map_err(|_| "memory's text".to_owned())?))
    }

    fn model(&mut self, system: &str, user: &str) -> Result<Option<String>, String> {
        let messages = vec![
            serde_json::json!({"role": "system", "content": system}),
            serde_json::json!({"role": "user", "content": user}),
        ];
        // Asked as the counted nights were: with no temperature of its own.
        let chat = chat(&self.config, None, None)?;
        let open = &mut self.open;
        self.runtime.block_on(async {
            tokio::select! {
                biased;
                _ = open.wait_for(|open| !open) => Ok(None),
                answer = whole_answer(&chat, messages) => answer.map(Some),
            }
        })
    }

    fn quiet(&mut self) -> bool {
        while !self.stop.load(Ordering::Relaxed) && *self.open.borrow() {
            if self.is_quiet() {
                return true;
            }
            thread::sleep(LEARN_LOOK);
        }
        false
    }
}

/// Writes what is owed until `stop`. `heard_us` is when the last line was heard, 0 for none yet.
pub fn run(
    root: PathBuf,
    config: PathBuf,
    heard_us: Arc<AtomicU64>,
    open: watch::Receiver<bool>,
    stop: Arc<AtomicBool>,
) {
    let opened = (|| -> Result<_, String> {
        let bus = Bus::new(&root).map_err(|error| format!("bus: {error}"))?;
        let night = Client::new_private_from(&bus, SERVICE, TYPE, PUBLISHER, SERVER)
            .map_err(|error| format!("{SERVICE}: {error}"))?;
        let local = pai_local_time::LocalTime::zone("system").map_err(|error| error.to_string())?;
        Ok((runtime()?, night, local))
    })();
    let (runtime, night, local) = match opened {
        Ok(opened) => opened,
        Err(why) => return eprintln!("pai-learn: no night is ever written: {why}"),
    };
    let mut lamp = Lamp {
        runtime,
        config,
        night,
        open,
        heard_us,
        stop: Arc::clone(&stop),
    };
    let mut night = Night::default();
    // The day with nothing more owed, and when something failed.
    let (mut done, mut failed_us) = (None, None::<u64>);
    while !stop.load(Ordering::Relaxed) {
        let now = monotonic_us();
        let unix = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let today = local.day(unix.as_millis() as u64);
        let waits = done == Some(today)
            || !*lamp.open.borrow()
            || !lamp.is_quiet()
            || failed_us.is_some_and(|at| now.saturating_sub(at) < EVERY_US);
        if waits {
            thread::sleep(LEARN_LOOK);
            continue;
        }
        failed_us = None;
        match night.step(today, &mut lamp) {
            Ok(Step::Done) => {
                eprintln!("pai-learn: the night: nothing more is owed today");
                done = Some(today);
            }
            Ok(Step::Shut) => {}
            Ok(Step::Wrote(what, kept)) => eprintln!(
                "pai-learn: the night: {what}: {} kept, {} not {:?}",
                kept.accepted, kept.dropped, kept.reasons
            ),
            Err(why) => {
                eprintln!("pai-learn: the night: {why}");
                failed_us = Some(now);
            }
        }
    }
}
