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
use pai_msgs::{CallPause, Finished};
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
/// Lines whose newest answer is kept: one is open at a time.
const KEPT: usize = 8;
/// How often a line that waits looks whether its mind still runs, and the
/// reader's thread whether anyone still wants the answers.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// The newest pause, by its request, whose words never went out on
/// `hearing/line`.
static UNASKED: LazyLock<watch::Sender<Option<(u64, u64)>>> =
    LazyLock::new(|| watch::Sender::new(None));

/// The words of `request`'s line at the pause after `until_us` were not said,
/// so nobody answers: told by who says the lines (`crate::hearing`).
pub(crate) fn nobody_asked(request: u64, until_us: u64) {
    UNASKED.send_replace(Some((request, until_us)));
}

/// The minds running now, by process and start; none when that can't be told.
type Minds = Option<Vec<(u32, String)>>;

/// `pai-mind`'s answers about the pauses, and which of it run.
pub struct PauseAnswers {
    /// Each line's newest, newest last.
    kept: Mutex<VecDeque<CallPause>>,
    came: watch::Sender<()>,
    minds: Box<dyn Fn() -> Minds + Send + Sync>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PauseAnswers {
    pub fn new(minds: impl Fn() -> Minds + Send + Sync + 'static) -> Self {
        Self {
            kept: Mutex::default(),
            came: watch::Sender::new(()),
            minds: Box::new(minds),
        }
    }

    pub fn take(&self, answer: CallPause) {
        // It waits for the answer anyhow.
        if answer.finished == Finished::Asked {
            return;
        }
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

    /// Who can be asked now; nobody when no mind is known to run.
    fn minds(&self) -> Vec<(u32, String)> {
        (self.minds)().unwrap_or_default()
    }

    /// The answer to the pause after `until_us` in the open line `request`,
    /// once it isn't `told`. Not known when none of the minds `asked` runs any
    /// more, as one begun since was never asked, and when the words weren't said
    /// to anybody.
    async fn of(
        &self,
        request: u64,
        until_us: u64,
        asked: &[(u32, String)],
        told: Option<Finished>,
    ) -> Finished {
        let mut came = self.came.subscribe();
        let mut unasked = UNASKED.subscribe();
        loop {
            let nobody = *unasked.borrow_and_update() == Some((request, until_us))
                || (self.minds)().is_some_and(|now| !now.iter().any(|one| asked.contains(one)));
            let finished = if nobody {
                Some(Finished::NotKnown)
            } else {
                crate::hearing::opened_line(request).and_then(|line| {
                    held(&self.kept)
                        .iter()
                        .find(|answer| answer.line == line && answer.until_us == until_us)
                        .map(|answer| answer.finished)
                })
            };
            if let Some(finished) = finished.filter(|_| finished != told) {
                return finished;
            }
            // Never an error: the senders outlive this. The bus lists what
            // runs, and tells no end.
            tokio::select! {
                _ = came.changed() => {}
                _ = unasked.changed() => {}
                () = tokio::time::sleep(LOOK_EVERY) => {}
            }
        }
    }
}

enum Stage {
    /// Speech to text is asked for all words up to it, by then.
    Words(Instant),
    /// `hearing/line` said them, these minds are asked, and this was last told.
    Asked(Vec<(u32, String)>, Option<Finished>),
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
        let judged = self
            .answers
            .as_ref()
            .is_some_and(|answers| !answers.minds().is_empty());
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
        let minds = self.answers.as_ref().map(|answers| answers.minds());
        self.pause = self
            .pause
            .take()
            .zip(minds.filter(|minds| told && !minds.is_empty()))
            .map(|((until_us, _), minds)| (until_us, Stage::Asked(minds, None)));
        self.pause.is_some()
    }

    /// The next there is to say of the pause `request`'s line is in; pending
    /// while there is nothing new.
    pub async fn next(&self, request: u64) -> (u64, Finished) {
        let Some((until_us, stage)) = &self.pause else {
            return std::future::pending().await;
        };
        let finished = match (stage, &self.answers) {
            (Stage::Asked(minds, told), Some(answers)) => {
                answers.of(request, *until_us, minds, *told).await
            }
            (Stage::Words(by), _) => {
                tokio::time::sleep_until(*by).await;
                Finished::NotKnown
            }
            (Stage::Asked(..), None) => Finished::NotKnown,
        };
        (*until_us, finished)
    }

    /// Since when they are quiet, of the pause an answer is still to come of.
    pub fn until_us(&self) -> Option<u64> {
        self.pause.as_ref().map(|(until_us, _)| *until_us)
    }

    /// The pause is over: no answer about it is wanted.
    pub fn over(&mut self) {
        self.pause = None;
    }

    /// `finished` was told on. Once asked, more may follow: a mind that has no
    /// answer yet says so at once.
    pub fn told(&mut self, finished: Finished) {
        match &mut self.pause {
            Some((_, Stage::Asked(_, told))) => *told = Some(finished),
            pause => *pause = None,
        }
    }
}

/// `call/pause`, kept by a thread of its own from the bus at `root`. An error
/// only when `root` is no bus or no thread starts.
pub fn start(root: &Path) -> io::Result<Arc<PauseAnswers>> {
    let (bus, minds) = (Bus::new(root)?, Bus::new(root)?);
    let answers = Arc::new(PauseAnswers::new(move || {
        crate::second_provider::talks::minds(&minds)
    }));
    let kept = Arc::downgrade(&answers);
    std::thread::Builder::new()
        .name("pai-voice-pause".into())
        .spawn(move || {
            let mut told = false;
            // Until the lines that read them are gone.
            let mut pauses = loop {
                match listen(&bus) {
                    Ok(pauses) => break pauses,
                    Err(error) if !told => {
                        eprintln!("pai-voice second: call/pause can't be read yet: {error}");
                        told = true;
                    }
                    Err(_) => {}
                }
                if kept.strong_count() == 0 {
                    return;
                }
                std::thread::sleep(LOOK_EVERY);
            };
            while let Some(answers) = kept.upgrade() {
                if let Ok(Some(message)) = pauses.recv(LOOK_EVERY)
                    && let Ok(answer) = message.parse::<CallPause>()
                    && answer.check().is_ok()
                {
                    answers.take(answer);
                }
            }
        })?;
    Ok(answers)
}

/// The answers, from `pai-mind` alone, on `bus`.
fn listen(bus: &Bus) -> io::Result<Subscriber> {
    #[cfg(all(target_os = "linux", not(test)))]
    return bus.subscribe_from(
        CallPause::TOPIC,
        SUBSCRIBER,
        CallPause::TYPE,
        CallPause::WRITERS,
    );
    // Off Linux no sender is named, and a test on Linux is no `pai-mind`.
    #[cfg(not(all(target_os = "linux", not(test))))]
    bus.subscribe_typed(CallPause::TOPIC, SUBSCRIBER, CallPause::TYPE)
}

#[cfg(test)]
pub(crate) mod tests;
