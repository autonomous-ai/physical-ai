//! Whether somebody has finished, asked at a pause of who reads the words
//! (contract 0.249): the end of a line as `pai-mind` judges it.
//!
//! The detector says when a line comes into a pause. Speech to text is asked
//! for all words up to it, the open `hearing/line` says them with `until_us`,
//! and `pai-mind` answers on `call/pause`. [`OpenPause`] is that way for one
//! line, [`PauseAnswers`] what the bus says to all of them. Every pause taken
//! gets an answer: with no words, no answer from speech to text or no
//! `pai-mind`, nobody knows, and the sound decides.
use crate::second_provider::net;
use pai_bus::{Bus, Subscriber};
use pai_msgs::{CallPause, Diagnostic, Finished};
use std::{
    collections::VecDeque,
    io,
    path::Path,
    sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::{sync::watch, time::Instant};

/// The reader's name on the bus.
const SUBSCRIBER: &str = "voice_pause";
/// `pai-mind`'s name on `diagnostics` for its judge, said while it runs.
const HEALTH_NAME: &str = "call";
/// Lines whose newest answer is kept: one is open at a time.
const KEPT: usize = 8;
/// The most the reader's thread waits for one message before it looks whether
/// anyone still wants them.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The newest pause, by its request, whose words never went out on
/// `hearing/line`.
static UNASKED: LazyLock<watch::Sender<Option<(u64, u64)>>> =
    LazyLock::new(|| watch::Sender::new(None));

/// The words of `request`'s line at the pause after `until_us` were not said,
/// so nobody answers: told by who says the lines (`crate::hearing`).
pub(crate) fn nobody_asked(request: u64, until_us: u64) {
    UNASKED.send_replace(Some((request, until_us)));
}

/// `pai-mind`'s answers about the pauses, and whether it runs.
pub struct PauseAnswers {
    /// Each line's newest, newest last.
    kept: Mutex<VecDeque<CallPause>>,
    /// The judge that runs, by its publisher's start.
    judge: Mutex<Option<String>>,
    came: watch::Sender<()>,
}

impl Default for PauseAnswers {
    fn default() -> Self {
        Self {
            kept: Mutex::default(),
            judge: Mutex::default(),
            came: watch::Sender::new(()),
        }
    }
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PauseAnswers {
    pub fn take(&self, answer: CallPause) {
        {
            let mut kept = held(&self.kept);
            kept.retain(|other| other.line != answer.line);
            kept.push_back(answer);
            while kept.len() > KEPT {
                kept.pop_front();
            }
        }
        self.came.send_replace(());
    }

    /// The judge that runs now; none once it said it stops.
    pub fn judge_is(&self, run: Option<&str>) {
        let mut judge = held(&self.judge);
        if judge.as_deref() != run {
            *judge = run.map(str::to_owned);
            drop(judge);
            self.came.send_replace(());
        }
    }

    fn judge(&self) -> Option<String> {
        held(&self.judge).clone()
    }

    /// What `judge` says of the pause after `until_us` in the open line
    /// `request`, once that isn't `told`. Not known when it no longer runs: the
    /// next one was never asked; nor when the words weren't said to anybody.
    async fn of(
        &self,
        request: u64,
        until_us: u64,
        judge: &str,
        told: Option<Finished>,
    ) -> Finished {
        let mut came = self.came.subscribe();
        let mut unasked = UNASKED.subscribe();
        loop {
            let nobody = *unasked.borrow_and_update() == Some((request, until_us));
            if nobody || self.judge().as_deref() != Some(judge) {
                return Finished::NotKnown;
            }
            if let Some(line) = crate::hearing::opened_line(request)
                && let Some(finished) = held(&self.kept)
                    .iter()
                    .find(|answer| answer.line == line && answer.until_us == until_us)
                    .map(|answer| answer.finished)
                && told != Some(finished)
            {
                return finished;
            }
            // Never an error: the senders outlive this.
            tokio::select! {
                _ = came.changed() => {}
                _ = unasked.changed() => {}
            }
        }
    }
}

enum Stage {
    /// Speech to text is asked for all words up to it, by then.
    Words(Instant),
    /// `hearing/line` said them, this judge is asked, and this was last told.
    Asked(String, Option<Finished>),
}

/// The pause one open line is in, from its words to the answer.
#[derive(Default)]
pub struct OpenPause {
    answers: Option<Arc<PauseAnswers>>,
    /// The requests for the words so far that speech to text has yet to answer.
    asked_for: u32,
    /// Since when they are quiet, and how far that is asked.
    pause: Option<(u64, Stage)>,
}

impl OpenPause {
    pub fn new(answers: Option<Arc<PauseAnswers>>) -> Self {
        Self {
            answers,
            ..Self::default()
        }
    }

    /// Speech to text was asked for its words so far.
    pub fn words_asked_for(&mut self) {
        self.asked_for += 1;
    }

    /// The line came into the pause after `until_us`; `words`: all of them are
    /// asked for and will be told. Whether an answer will come of it.
    pub fn begins(&mut self, until_us: u64, words: bool) -> bool {
        let judged = self.answers.as_ref().is_some_and(|a| a.judge().is_some());
        // As long as a line's end waits for the same answer of speech to text.
        self.pause =
            (words && judged).then(|| (until_us, Stage::Words(Instant::now() + net::FINALIZE)));
        self.pause.is_some()
    }

    /// One result of speech to text, which has listened to what was read at
    /// `through_us`: the pause all words up to are in now, if they are. The
    /// last answer asked for has them, and so has any final result that
    /// listened past it.
    pub fn listened(&mut self, result: &net::Listened, through_us: Option<u64>) -> Option<u64> {
        if result.asked_for {
            self.asked_for = self.asked_for.saturating_sub(1);
        }
        let Some((until_us, Stage::Words(_))) = self.pause else {
            return None;
        };
        let past = result.r#final && through_us >= Some(until_us);
        ((result.asked_for && self.asked_for == 0) || past).then_some(until_us)
    }

    /// Its words are on `hearing/line`, or it had none (`told`). Whether an
    /// answer will come of it.
    pub fn words_told(&mut self, told: bool) -> bool {
        let judge = self.answers.as_ref().and_then(|answers| answers.judge());
        self.pause = self
            .pause
            .take()
            .zip(judge.filter(|_| told))
            .map(|((until_us, _), judge)| (until_us, Stage::Asked(judge, None)));
        self.pause.is_some()
    }

    /// The next there is to say of the pause `request`'s line is in; pending
    /// while there is nothing new.
    pub async fn next(&self, request: u64) -> (u64, Finished) {
        let Some((until_us, stage)) = &self.pause else {
            return std::future::pending().await;
        };
        let finished = match (stage, &self.answers) {
            (Stage::Asked(judge, told), Some(answers)) => {
                answers.of(request, *until_us, judge, *told).await
            }
            (Stage::Words(by), _) => {
                tokio::time::sleep_until(*by).await;
                Finished::NotKnown
            }
            (Stage::Asked(..), None) => Finished::NotKnown,
        };
        (*until_us, finished)
    }

    /// `finished` was told on. More may follow, unless nobody knows.
    pub fn told(&mut self, finished: Finished) {
        match &mut self.pause {
            Some((_, Stage::Asked(_, told))) if finished != Finished::NotKnown => {
                *told = Some(finished);
            }
            pause => *pause = None,
        }
    }
}

/// `call/pause` and the judge's health, kept by a thread of their own from the
/// bus at `root`. While the bus can't be read no judge is known, so the sound
/// decides. An error only when `root` is no bus or no thread starts.
pub fn start(root: &Path) -> io::Result<Arc<PauseAnswers>> {
    let bus = Bus::new(root)?;
    let answers = Arc::new(PauseAnswers::default());
    let kept = Arc::downgrade(&answers);
    std::thread::Builder::new()
        .name("pai-voice-pause".into())
        .spawn(move || {
            let mut told = false;
            let (mut pauses, mut health) = loop {
                match listen(&bus) {
                    Ok(both) => break both,
                    Err(error) => {
                        if !told {
                            eprintln!("pai-voice second: call/pause can't be read, so the sound ends the lines: {error}");
                            told = true;
                        }
                    }
                }
                if kept.strong_count() == 0 {
                    return;
                }
                std::thread::sleep(LOOK_EVERY);
            };
            // Until the lines that read them are gone.
            while let Some(answers) = kept.upgrade() {
                if let Ok(Some(message)) = pauses.recv(LOOK_EVERY)
                    && let Ok(answer) = message.parse::<CallPause>()
                    && answer.check().is_ok()
                {
                    answers.take(answer);
                }
                while let Ok(Some(message)) = health.recv(Duration::ZERO) {
                    if !message.expired
                        && let Ok(said) = message.parse::<Diagnostic>()
                        && said.name == HEALTH_NAME
                    {
                        let run = message.header.boot.as_str();
                        answers.judge_is((!said.is_stopping()).then_some(run));
                    }
                }
            }
        })?;
    Ok(answers)
}

/// The answers, from `pai-mind` alone, and its health, on `bus`.
fn listen(bus: &Bus) -> io::Result<(Subscriber, Subscriber)> {
    #[cfg(all(target_os = "linux", not(test)))]
    let pauses = bus.subscribe_from(
        CallPause::TOPIC,
        SUBSCRIBER,
        CallPause::TYPE,
        CallPause::WRITERS,
    )?;
    // Off Linux no sender is named, and a test on Linux is no `pai-mind`.
    #[cfg(not(all(target_os = "linux", not(test))))]
    let pauses = bus.subscribe_typed(CallPause::TOPIC, SUBSCRIBER, CallPause::TYPE)?;
    let health = bus.subscribe_typed(Diagnostic::TOPIC, SUBSCRIBER, Diagnostic::TYPE)?;
    Ok((pauses, health))
}

#[cfg(test)]
pub(crate) mod tests;
