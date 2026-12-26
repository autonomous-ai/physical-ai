//! What is said in the room while the lamp answers over a voice that talks on
//! (a radio, a television). That voice cuts nothing, so its sound takes no turn,
//! and nobody would hear a word said then. It is read here beside the answer:
//! each piece speech to text has settled is told as a line of its own, and what
//! it means is the mind's to say, as of any line. A "stop" in it ends the
//! answer; the radio's talk doesn't.
//!
//! What isn't settled when the answer is over is no line yet: the next line
//! begins with that sound ([`Beside::sound_before`]), so no word is told twice.
use super::{AUDIO_QUEUE, Ends, Marks, OwnWords, Shared, care_marked, harm_said, persons_words};
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};
use tokio::sync::mpsc;

/// A block of the microphone's sound, and when it was read.
type Block = (Vec<i16>, u64);

/// These lines are no request's, and are numbered from the other end.
static NUMBER: AtomicU64 = AtomicU64::new(u64::MAX);

/// The sound nothing settled was heard in yet.
#[derive(Default)]
struct Unsettled {
    blocks: Vec<Block>,
    /// When the newest block given was read.
    last_us: u64,
}

/// The room, read while one answer is said.
pub(super) struct Beside {
    /// The answer's request.
    answer: u64,
    /// The microphone generation it was heard under.
    pub(super) privacy: u64,
    unsettled: Arc<Mutex<Unsettled>>,
    /// Until that answer is over.
    reading: Option<(mpsc::Sender<Block>, Ends)>,
    /// When it was over.
    pub(super) ended: Option<Instant>,
}

fn held(unsettled: &Mutex<Unsettled>) -> std::sync::MutexGuard<'_, Unsettled> {
    unsettled.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Beside {
    pub(super) fn new(shared: &Arc<Shared>, answer: u64, privacy: u64) -> Self {
        let (sound, blocks) = mpsc::channel(AUDIO_QUEUE);
        let unsettled = Arc::<Mutex<Unsettled>>::default();
        let task = read(Arc::clone(shared), answer, blocks, Arc::clone(&unsettled));
        Self {
            answer,
            privacy,
            unsettled,
            reading: Some((sound, Ends(tokio::spawn(task)))),
            ended: None,
        }
    }

    pub(super) fn is_of(&self, answer: u64, privacy: u64) -> bool {
        (self.answer, self.privacy) == (answer, privacy)
    }

    pub(super) fn hear(&mut self, samples: Vec<i16>, read_us: u64) {
        let Some((sound, _)) = &self.reading else {
            return;
        };
        let mut kept = held(&self.unsettled);
        kept.last_us = read_us;
        kept.blocks.push((samples.clone(), read_us));
        if sound.try_send((samples, read_us)).is_err() {
            // Speech to text is gone: the next line begins as without this.
            *kept = Unsettled::default();
            drop(kept);
            self.reading = None;
        }
    }

    /// The answers up to `through` are over: nothing more is read or told.
    pub(super) fn over(&mut self, through: u64, now: Instant) {
        if self.answer <= through {
            self.reading = None;
            self.ended.get_or_insert(now);
        }
    }

    /// What a line of the microphone generation `privacy` begins with, whose
    /// sound so far was read at `read_us`: all that is not settled, once, when
    /// that sound was heard here too. None when it was not, and this is done with.
    pub(super) fn sound_before(&mut self, privacy: u64, read_us: u64) -> Option<Vec<Block>> {
        let mut kept = held(&self.unsettled);
        (self.privacy == privacy && read_us <= kept.last_us)
            .then(|| std::mem::take(&mut kept.blocks))
    }
}

/// Reads `sound` until the answer is over, and tells each settled piece.
async fn read(
    shared: Arc<Shared>,
    answer: u64,
    mut sound: mpsc::Receiver<Block>,
    unsettled: Arc<Mutex<Unsettled>>,
) {
    let services = &shared.services;
    let listener = if services.splits() {
        services.listen_as(crate::second_config::SttModel::Nova)
    } else {
        services.listen()
    };
    let marks = Marks {
        over_the_lamps_voice: true,
        ..Marks::default()
    };
    let why = match listener.await {
        Ok(mut listener) => match listener.listened() {
            Some(mut results) => {
                let mut heard = OwnWords::default();
                loop {
                    tokio::select! {
                        block = sound.recv() => {
                            let Some((samples, read_us)) = block else { return };
                            heard.sent(samples.len(), read_us);
                            if let Err(error) = listener.send(&samples) {
                                break error.to_string();
                            }
                        }
                        result = results.recv() => {
                            let Some(result) = result else {
                                break "its stream ended".to_owned();
                            };
                            let (settled, words) = (result.r#final, result.settled.clone());
                            heard.listened(result);
                            let Some(through_us) = heard.through_us().filter(|_| settled) else {
                                continue;
                            };
                            let from_us = {
                                let mut kept = held(&unsettled);
                                let from = kept.blocks.first().map(|(_, at)| *at);
                                kept.blocks.retain(|(_, at)| *at > through_us);
                                from.filter(|from| *from <= through_us)
                            };
                            // With none of it left, the next line has it and tells it.
                            if let (Some(words), Some(from_us)) = (words, from_us) {
                                tell(&shared, answer, &words, (from_us, through_us), &marks);
                            }
                        }
                    }
                }
            }
            None => "it tells nothing before a line's end".to_owned(),
        },
        Err(error) => error.to_string(),
    };
    eprintln!("pai-voice second: request {answer}: what is said over it can't be read: {why}");
    sound.close();
    *held(&unsettled) = Unsettled::default();
}

/// `words`, said over the answer, are a line, unless they are the lamp's own.
fn tell(shared: &Arc<Shared>, answer: u64, words: &str, said: (u64, u64), marks: &Marks) {
    let words = if shared.unfinished_words {
        crate::unfinished_words::without_fillers(words)
    } else {
        words.to_owned()
    };
    let words = persons_words(shared, answer, &words, &Mutex::new(said), marks);
    let Some(every) = shared.telling_words().filter(|_| !words.trim().is_empty()) else {
        return;
    };
    let line = NUMBER.fetch_sub(1, Ordering::Relaxed);
    if harm_said(shared, &words) {
        care_marked(shared, line, false);
    }
    eprintln!(
        "pai-voice second: request {answer}: {} words said over it are a line",
        words.split_whitespace().count()
    );
    every(line, &words);
}
