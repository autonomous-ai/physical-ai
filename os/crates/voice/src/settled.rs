//! What each line was, as `pai-call` settled it (`call/verdict`'s `settled`,
//! contract 0.114): called, and by what; a stop or a pause; or not for the
//! lamp. The voice answers by this alone and has no rule of its own for it.
//!
//! `pai-call` judges a line from its words, which the voice says first
//! ([`crate::hearing`]), so a turn waits here for its line's verdict
//! ([`Settled::of`]). It waits as long as there is none: while `pai-call` is
//! not running nobody else judges, and a new `pai-call` is told the lines
//! still waiting again ([`crate::hearing::say_again`]).
use crate::{
    attention::Verdict,
    second_provider::worker::{SIMPLE_CALLED, SIMPLE_GOING_ON},
};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{CallKind, CallVerdict, CalledWhy, Diagnostic};
use std::{
    collections::VecDeque,
    io,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::watch;

/// The reader's name on the bus.
const SUBSCRIBER: &str = "voice_call";
/// `pai-call`'s name on `diagnostics`, said each second while it runs.
const HEALTH_NAME: &str = "call";
/// Verdicts kept.
pub(crate) const KEPT: usize = 32;
/// The most the reader's thread waits for one message before it looks at the
/// rest, and whether anyone still wants them.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// Why words are not answered: they were said as no line, so nobody judged
/// them.
pub const NO_LINE: &str = "said as no line, so nobody judged it";
/// Why a line is not answered: `pai-call` didn't take it as for the lamp.
pub const NOT_CALLED: &str = "not for the lamp, pai-call says";
/// Why a line is not answered here: only the stream could tell it was for the
/// lamp, after this turn was over, so the mind answers it by its own asks.
pub const THE_STREAMS: &str = "the stream took it as for the lamp: the mind answers it by itself";
/// Why a stop is not handed on: it is done once it is said.
pub const STOPPED: &str = "a stop, pai-call says";
/// Why a pause is not handed on: the mind keeps what it was saying, and is
/// told at the next line how much of it was heard.
pub const PAUSED: &str = "a pause, pai-call says";

/// What the voice does with a line settled as `said`.
pub fn answered(said: &CallVerdict) -> Verdict {
    match (said.kind, said.called.why) {
        (Some(CallKind::Stop), _) => Verdict::Hold(STOPPED),
        (Some(CallKind::Pause), _) => Verdict::Hold(PAUSED),
        (_, None) => Verdict::Hold(NOT_CALLED),
        (_, Some(CalledWhy::ForMe)) => Verdict::Hold(THE_STREAMS),
        (_, Some(CalledWhy::Window)) => Verdict::Play(SIMPLE_GOING_ON),
        (_, Some(_)) => Verdict::Play(SIMPLE_CALLED),
    }
}

/// Whether the voice's part in the line is known from `verdict`: it is
/// settled, or only the stream can still call it. That one is no line of the
/// voice's either way, as the mind answers what the stream calls by its own asks, so
/// the turn ends and leaves the lamp's voice free for it. One `pai-call` is
/// `unsure` of was said from the sound, before the line's words were read, and
/// decides nothing.
fn decides(verdict: &CallVerdict) -> bool {
    verdict.settled || (!verdict.unsure && !verdict.called.open && verdict.kind.is_none())
}

/// The verdicts that decide the voice's part, newest last.
pub struct Settled {
    kept: Mutex<VecDeque<CallVerdict>>,
    /// The lines called while they were still being said, newest last.
    called: Mutex<VecDeque<String>>,
    came: watch::Sender<()>,
}

impl Default for Settled {
    fn default() -> Self {
        Self {
            kept: Mutex::default(),
            called: Mutex::default(),
            came: watch::Sender::new(()),
        }
    }
}

impl Settled {
    /// Keeps `verdict`, if it decides the voice's part in its line, and wakes
    /// who waits for it.
    pub fn take(&self, verdict: CallVerdict) {
        if verdict.called.open {
            let mut called = self.called.lock().unwrap_or_else(PoisonError::into_inner);
            called.retain(|line| *line != verdict.line);
            called.push_back(verdict.line.clone());
            while called.len() > KEPT {
                called.pop_front();
            }
        }
        if !decides(&verdict) {
            self.came.send_replace(());
            return;
        }
        if verdict.settled {
            crate::hearing::line_settled(&verdict.line);
        }
        {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            kept.retain(|other| other.line != verdict.line);
            kept.push_back(verdict);
            while kept.len() > KEPT {
                kept.pop_front();
            }
        }
        self.came.send_replace(());
    }

    /// What the line `request` was, if it is settled already.
    pub fn now(&self, request: u64) -> Option<CallVerdict> {
        let line = crate::hearing::line_of(request)?;
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.iter()
            .rev()
            .find(|verdict| verdict.line == line)
            .cloned()
    }

    /// Once the line `request` is said to have called the lamp, which can be
    /// while it is still being said; never, if it isn't.
    pub async fn called(&self, request: u64) {
        let mut came = self.came.subscribe();
        loop {
            if let Some(line) = crate::hearing::opened_line(request)
                && let Ok(called) = self.called.lock()
                && called.contains(&line)
            {
                return;
            }
            // Never an error: the sender outlives this.
            let _ = came.changed().await;
        }
    }

    /// What the line `request` was, settled for good; none for a request with
    /// no line. An earlier no may still become the stream's yes.
    pub async fn for_good(&self, request: u64) -> Option<CallVerdict> {
        let mut came = self.came.subscribe();
        loop {
            if let Some(said) = self.now(request).filter(|said| said.settled) {
                return Some(said);
            }
            if crate::hearing::final_of(request) == Some(None) {
                return None;
            }
            // Never an error: the sender outlives this.
            let _ = came.changed().await;
        }
    }

    /// What the line `request` was, once it is settled; none for a request
    /// with no line, which nobody judges.
    pub async fn of(&self, request: u64) -> Option<CallVerdict> {
        let mut came = self.came.subscribe();
        let mut finals = crate::hearing::finals_came();
        loop {
            if let Some(verdict) = self.now(request) {
                return Some(verdict);
            }
            if crate::hearing::final_of(request) == Some(None) {
                return None;
            }
            // Never an error: both senders outlive this.
            tokio::select! {
                _ = came.changed() => {}
                _ = finals.changed() => {}
            }
        }
    }
}

/// `pai-call`'s settled verdicts, kept by a thread of their own from the bus
/// at `root`. A bus that can't be read is tried again until it can: the lines
/// wait for their verdict as while `pai-call` is not running, and nobody else
/// judges them. An error only when `root` is no bus or no thread starts.
pub fn start(root: &Path) -> io::Result<Arc<Settled>> {
    let bus = Bus::new(root)?;
    let settled = Arc::new(Settled::default());
    let kept = Arc::downgrade(&settled);
    std::thread::Builder::new()
        .name("pai-voice-call".into())
        .spawn(move || {
            let mut told = false;
            let (mut verdicts, mut health) = loop {
                match listen(&bus) {
                    Ok(both) => break both,
                    Err(error) => {
                        if !told {
                            eprintln!("pai-voice second: pai-call's verdicts can't be read, so lines wait for them: {error}");
                            told = true;
                        }
                    }
                }
                if kept.strong_count() == 0 {
                    return;
                }
                std::thread::sleep(LOOK_EVERY);
            };
            // The `pai-call` that runs, by its publisher's start.
            let mut runs: Option<String> = None;
            // Until the turns that read it are gone.
            while let Some(settled) = kept.upgrade() {
                if let Ok(Some(message)) = verdicts.recv(LOOK_EVERY)
                    && let Ok(verdict) = message.parse()
                {
                    settled.take(verdict);
                }
                while let Ok(Some(message)) = health.recv(Duration::ZERO) {
                    if message.expired
                        || !message.parse::<Diagnostic>().is_ok_and(|diagnostic| {
                            diagnostic.name == HEALTH_NAME && !diagnostic.is_stopping()
                        })
                    {
                        continue;
                    }
                    if runs.as_deref() != Some(message.header.boot.as_str()) {
                        runs = Some(message.header.boot);
                        crate::hearing::say_again();
                    }
                }
            }
        })?;
    Ok(settled)
}

/// `pai-call`'s verdicts on `bus`, for the reader `name`.
pub(crate) fn verdicts(bus: &Bus, name: &str) -> io::Result<Subscriber> {
    #[cfg(all(target_os = "linux", not(test)))]
    return bus.subscribe_from(
        CallVerdict::TOPIC,
        name,
        CallVerdict::TYPE,
        CallVerdict::WRITERS,
    );
    // Off Linux no sender is named, and a test on Linux is no `pai-call`, so a
    // writer list would take nothing.
    #[cfg(not(all(target_os = "linux", not(test))))]
    bus.subscribe_typed(CallVerdict::TOPIC, name, CallVerdict::TYPE)
}

/// The verdicts, and `pai-call`'s health, on `bus`.
fn listen(bus: &Bus) -> io::Result<(Subscriber, Subscriber)> {
    let verdicts = verdicts(bus, SUBSCRIBER)?;
    let health = bus.subscribe_typed(Diagnostic::TOPIC, SUBSCRIBER, Diagnostic::TYPE)?;
    Ok((verdicts, health))
}

#[cfg(test)]
pub(crate) mod tests;
