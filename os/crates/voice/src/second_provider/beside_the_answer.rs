//! What is said in the room while the lamp answers over a voice that talks on
//! (a radio, a television). That voice cuts nothing, so its sound takes no turn,
//! and nobody would hear a word said then. It is read here beside the answer:
//! each piece speech to text has settled is told as a line of its own, and what
//! it means is the mind's to say, as of any line. A "stop" in it ends the
//! answer; the radio's talk doesn't.
//!
//! What isn't settled when the answer is over is read on, till it is: a "stop"
//! said in its last second is told, though nobody speaks after it. A line that
//! begins first begins with that sound instead ([`Beside::sound_before`]), so a
//! sentence stays whole and no word is told twice.
use super::{
    AUDIO_QUEUE, Ends, Marks, OwnWords, ProviderOutput, Shared, care_marked, harm_said,
    persons_words,
};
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
    /// The same, when the answer was over: once it is settled up to here,
    /// nothing said over the answer is left.
    until_us: Option<u64>,
}

/// The room, read while one answer is said.
pub(super) struct Beside {
    /// The answer's request.
    answer: u64,
    /// The microphone generation it was heard under.
    pub(super) privacy: u64,
    unsettled: Arc<Mutex<Unsettled>>,
    /// Until all that was said over that answer is settled.
    reading: Option<(mpsc::Sender<Block>, Ends)>,
    /// When it was over.
    pub(super) ended: Option<Instant>,
}

fn held(unsettled: &Mutex<Unsettled>) -> std::sync::MutexGuard<'_, Unsettled> {
    unsettled.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Beside {
    /// `begun` is sound said over the answer before this one that nothing had
    /// settled: this reading begins with it.
    pub(super) fn new(shared: &Arc<Shared>, answer: u64, privacy: u64, begun: Vec<Block>) -> Self {
        let (sound, blocks) = mpsc::channel(AUDIO_QUEUE);
        let unsettled = Arc::<Mutex<Unsettled>>::default();
        let task = read(Arc::clone(shared), answer, blocks, Arc::clone(&unsettled));
        let mut beside = Self {
            answer,
            privacy,
            unsettled,
            reading: Some((sound, Ends(tokio::spawn(task)))),
            ended: None,
        };
        for (samples, read_us) in begun {
            beside.hear(samples, read_us);
        }
        beside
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

    /// The answers up to `through` are over. What was said over this one is
    /// read on until it is settled.
    pub(super) fn over(&mut self, through: u64, now: Instant) {
        if self.answer <= through {
            self.ended.get_or_insert(now);
            let mut kept = held(&self.unsettled);
            let last_us = kept.last_us;
            kept.until_us.get_or_insert(last_us);
        }
    }

    /// Another turn has the lamp: no more of the room's sound comes, and speech
    /// to text is asked for the words of what it has.
    pub(super) fn no_more_sound(&mut self) {
        if self.ended.is_some()
            && let Some((sound, _)) = &mut self.reading
        {
            // The task sees its channel closed.
            *sound = mpsc::channel(1).0;
        }
    }

    /// What a line of the microphone generation `privacy` begins with, whose
    /// sound so far was read at `read_us`: all that is not settled, once, when
    /// that sound was heard here too. None when it was not, and this is done with.
    pub(super) fn sound_before(&mut self, privacy: u64, read_us: u64) -> Option<Vec<Block>> {
        if read_us > held(&self.unsettled).last_us {
            return None;
        }
        self.sound_unsettled(privacy)
    }

    /// All that is not settled, once, for whoever reads it from here on.
    pub(super) fn sound_unsettled(&mut self, privacy: u64) -> Option<Vec<Block>> {
        if self.privacy != privacy {
            return None;
        }
        self.reading = None;
        Some(std::mem::take(&mut held(&self.unsettled).blocks))
    }
}

/// Reads `sound` until all that was said over the answer is settled, and tells
/// each settled piece.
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
                let mut more = true;
                loop {
                    tokio::select! {
                        block = sound.recv(), if more => {
                            let Some((samples, read_us)) = block else {
                                more = false;
                                if held(&unsettled).blocks.is_empty() {
                                    return;
                                }
                                if let Err(error) = listener.flush() {
                                    break error.to_string();
                                }
                                continue;
                            };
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
                            let all_of_it = !more && result.asked_for;
                            heard.listened(result);
                            let Some(through_us) = heard.through_us().filter(|_| settled) else {
                                continue;
                            };
                            let (from_us, done) = {
                                let mut kept = held(&unsettled);
                                let from = kept.blocks.first().map(|(_, at)| *at);
                                kept.blocks.retain(|(_, at)| *at > through_us);
                                let done = kept.until_us.is_some_and(|until| until <= through_us);
                                (from.filter(|from| *from <= through_us), done || all_of_it)
                            };
                            // With none of it left, the next line has it and tells it.
                            if let (Some(words), Some(from_us)) = (words, from_us) {
                                tell(&shared, answer, &words, (from_us, through_us), &marks);
                            }
                            if done {
                                shared.emit(ProviderOutput::RoomRead { request: answer }).await;
                                return;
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
    shared
        .emit(ProviderOutput::RoomRead { request: answer })
        .await;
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
