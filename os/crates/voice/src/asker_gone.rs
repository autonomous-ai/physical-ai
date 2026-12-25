//! Whose voice goes on in an open line: the one that called the lamp, or
//! another that was there before (a radio, a television).
//!
//! A line ends when it grows quiet, and with a radio on it never does. But the
//! line holds both voices: the sound before the lamp's name is the other
//! one's, the sound from the name on is the asker's. Once a piece after that is
//! more like each piece from before the name than the asker's voice is like
//! any of these, or like that piece ([`crate::same_voice`]), the asker has
//! stopped, and what they said is the sound from the name to there. That is a
//! comparison, with no bar of its own. When it was the asker who talked before
//! the name, all of it is one voice, and the comparison finds nobody gone.
//!
//! It only says when their voice went, and it can be wrong in a long request.
//! Whether they have finished is asked of who reads the words
//! ([`crate::pause_judged`]).
//!
//! Nothing is asked, and nothing costs anything, in a line that no name called
//! or with no other voice before the name.
use crate::same_voice::{LEAST_SAMPLES, Printer, RATE, cosine};
use std::{
    collections::VecDeque,
    sync::{
        Arc, LazyLock, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::sync::watch;

/// The sound one print is made of: the least that tells two voices apart.
const PIECE: usize = LEAST_SAMPLES;
/// From one piece's beginning to the next's. A print takes about 0.24 s of a
/// core on the lamp, one at a time.
const STEP: usize = RATE / 2;
/// Pieces before the name that make the other voice's print.
const BEFORE: usize = 2;
/// The sound kept while no name has called the line: those pieces, and as long
/// as a name may be told after it began.
const KEPT: usize = BEFORE * PIECE + 5 * RATE;

/// When the lamp's name last began to be said, by the lamp's clock.
static CALLED: LazyLock<watch::Sender<Option<u64>>> = LazyLock::new(|| watch::Sender::new(None));
/// Each print asked for has a number of its own, whichever line asks.
static ASKED: AtomicU64 = AtomicU64::new(1);

/// The lamp's name began to be said at `began_us`, told by who reads
/// `name/heard` (`crate::hearing`).
pub(crate) fn name_began(began_us: u64) {
    CALLED.send_replace(Some(began_us));
}

/// When the lamp's name last began to be said.
pub(crate) fn last_name() -> Option<u64> {
    *CALLED.borrow()
}

impl<P: Printer> Printer for Arc<Mutex<P>> {
    fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
        let mut prints = self.lock().unwrap_or_else(PoisonError::into_inner);
        prints.ask(request, samples)
    }
    fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
        let mut prints = self.lock().unwrap_or_else(PoisonError::into_inner);
        prints.answer()
    }
}

/// What the asker said, as far as is known: the line's sound from their call to
/// `until`, in samples, and when that was read from the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said {
    from: usize,
    until: usize,
    pub until_us: u64,
}

/// `words` up to the last end of a sentence in them, when more follow it. With
/// their voice gone, what follows may be what the other one said over their end.
pub fn whole_sentences(words: &str) -> Option<&str> {
    let words = words.trim_end();
    words
        .match_indices(char::is_whitespace)
        .map(|(at, _)| &words[..at])
        .rfind(|before| before.ends_with(['.', '?', '!', '…']))
}

/// What the newest piece of the line tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    /// It is the other one's, and the one before it was the asker's.
    Gone(Said),
    /// It is the other one's still.
    StillGone,
    /// It is the asker's again.
    Back,
}

/// What a print is made of.
enum Of {
    Before,
    Asker,
    Piece(usize),
}

/// A voice's print: the sum of those of its pieces, each as long as the other.
#[derive(Default)]
struct Sum(Vec<f32>);

impl Sum {
    fn add(&mut self, print: &[f32]) {
        let length = print.iter().map(|x| x * x).sum::<f32>().sqrt();
        if length == 0.0 {
            return;
        }
        self.0.resize(print.len(), 0.0);
        for (sum, x) in self.0.iter_mut().zip(print) {
            *sum += x / length;
        }
    }

    fn like(&self, print: &[f32]) -> Option<f32> {
        cosine(&self.0, print)
    }
}

/// One open line: its sound, and the two voices in it.
pub struct AskerGone<P> {
    prints: P,
    /// The line's sound from its sample `first` on.
    sound: Vec<i16>,
    first: usize,
    /// Where each block of it ends, and when that was read.
    read: VecDeque<(usize, u64)>,
    /// When the name began, and where that is in the line.
    called: Option<(u64, usize)>,
    /// The print being made.
    asked: Option<(u64, Of)>,
    /// The pieces before the name.
    others: Vec<Vec<f32>>,
    /// How many of these were asked for and came.
    before: usize,
    askers: Sum,
    /// The newest piece of theirs, not in [`Self::askers`] yet: only with one
    /// more of theirs after it is it sure to hold nobody else.
    newest: Option<Vec<f32>>,
    /// Where the newest piece compared begins.
    reached: usize,
    /// Where the first piece of the other one's begins, since they are gone.
    gone: Option<usize>,
    /// Where the newest of these begins.
    still: usize,
    /// Asked as far as that piece's end.
    whole_piece: bool,
}

impl<P: Printer> AskerGone<P> {
    pub fn new(prints: P) -> Self {
        Self {
            prints,
            sound: Vec::new(),
            first: 0,
            read: VecDeque::new(),
            called: None,
            asked: None,
            others: Vec::new(),
            before: 0,
            askers: Sum::default(),
            newest: None,
            reached: 0,
            gone: None,
            still: 0,
            whole_piece: false,
        }
    }

    fn end(&self) -> usize {
        self.first + self.sound.len()
    }

    /// More of the line, whose last sample was read at `read_us`.
    pub fn heard(&mut self, samples: &[i16], read_us: u64) {
        self.sound.extend_from_slice(samples);
        self.read.push_back((self.end(), read_us));
        if self.called.is_none() && self.sound.len() > KEPT {
            let gone = self.sound.len() - KEPT;
            self.sound.drain(..gone);
            self.first += gone;
            while self.read.front().is_some_and(|(end, _)| *end <= self.first) {
                self.read.pop_front();
            }
        }
    }

    /// The lamp's name began to be said at `began_us`: whoever says it is the
    /// asker. Nothing when that isn't in this line, or is known already.
    pub fn called(&mut self, began_us: u64) {
        if self.called.is_some_and(|(known, _)| known == began_us) {
            return;
        }
        let Some(&(end, read_us)) = self.read.iter().find(|(_, read_us)| *read_us >= began_us)
        else {
            return;
        };
        let since = usize::try_from((read_us - began_us) * RATE as u64 / 1_000_000).unwrap_or(end);
        let Some(at) = end.checked_sub(since).filter(|at| *at >= self.first) else {
            return;
        };
        self.called = Some((began_us, at));
        self.asked = None;
        self.others.clear();
        self.before = 0;
        self.askers = Sum::default();
        self.newest = None;
        self.reached = at;
        self.gone = None;
    }

    /// Whether the asker's voice is gone, as far as is known.
    pub fn is_gone(&self) -> bool {
        self.gone.is_some()
    }

    /// Whether the lamp's name was said in this line.
    pub fn is_called(&self) -> bool {
        self.called.is_some()
    }

    /// Whether they are gone, and a whole piece with none of the sound that was
    /// read as theirs ([`Self::not_all`]) is another's too.
    pub fn is_gone_since(&self) -> bool {
        self.gone.is_some_and(|gone| self.still >= gone + PIECE)
    }

    /// Takes the print that has come, if one has, and asks for the next. Never
    /// waits: called at each block of the line.
    pub fn look(&mut self) -> Option<Voice> {
        let mut tells = None;
        while let Some((number, print)) = self.prints.answer() {
            // Not one an earlier line, or an earlier name, asked for.
            let Some((_, of)) = self.asked.take_if(|(asked, _)| *asked == number) else {
                continue;
            };
            match (of, print) {
                (Of::Before, Ok(print)) => {
                    self.others.push(print);
                    self.before += 1;
                }
                (Of::Asker, Ok(print)) => self.askers.add(&print),
                (Of::Piece(at), Ok(print)) => tells = self.compare(at, print).or(tells),
                (Of::Piece(_), Err(_)) => {}
                // With one voice unknown there is nothing to compare.
                (Of::Before | Of::Asker, Err(_)) => {
                    self.others.clear();
                    self.before = BEFORE;
                }
            }
        }
        if self.asked.is_none()
            && let Some((from, of)) = self.next()
        {
            let number = ASKED.fetch_add(1, Ordering::Relaxed);
            let from = from - self.first;
            if self.prints.ask(number, &self.sound[from..from + PIECE]) {
                if let Of::Piece(at) = of {
                    self.reached = at;
                }
                self.asked = Some((number, of));
            }
        }
        tells
    }

    /// The next print to make, by where its sound begins.
    fn next(&self) -> Option<(usize, Of)> {
        let (_, called) = self.called?;
        let end = self.end();
        if self.before < BEFORE
            && let Some(from) = called.checked_sub((self.before + 1) * PIECE)
            && from >= self.first
        {
            return Some((from, Of::Before));
        }
        if self.others.is_empty() || end < called + PIECE {
            return None;
        }
        if self.askers.0.is_empty() {
            return Some((called, Of::Asker));
        }
        // The newest there is: late prints never put it further behind.
        let from = called + (end - PIECE - called) / STEP * STEP;
        (from > self.reached).then_some((from, Of::Piece(from)))
    }

    fn compare(&mut self, at: usize, print: Vec<f32>) -> Option<Voice> {
        let asker = self.askers.like(&print)?;
        // As near as it is to the least like of the other one's pieces, and as
        // near as the asker is to the most like of them.
        let (mut other, mut between) = (f32::INFINITY, asker);
        for piece in &self.others {
            other = other.min(cosine(piece, &print)?);
            between = between.max(self.askers.like(piece)?);
        }
        if other <= between {
            // Nobody else for sure: theirs, or while they are gone still not.
            if self.gone.is_some() && asker < other {
                self.still = at;
                return Some(Voice::StillGone);
            }
            if let Some(sure) = self.newest.replace(print) {
                self.askers.add(&sure);
            }
            return self.gone.take().map(|_| Voice::Back);
        }
        self.newest = None;
        self.still = at;
        if self.gone.is_some() {
            return Some(Voice::StillGone);
        }
        self.gone = Some(at);
        self.whole_piece = false;
        // More of the piece is the other one's: they stopped by its middle.
        self.said(at + PIECE / 2).map(Voice::Gone)
    }

    /// Their words up to where they were thought to have stopped are not all:
    /// up to the end of that piece, the first time.
    pub fn not_all(&mut self) -> Option<Said> {
        let at = self.gone?;
        if std::mem::replace(&mut self.whole_piece, true) {
            return None;
        }
        self.said(at + PIECE)
    }

    fn said(&self, until: usize) -> Option<Said> {
        let (_, from) = self.called?;
        let &(end, read_us) = self.read.iter().find(|(end, _)| *end >= until)?;
        Some(Said {
            from,
            until,
            until_us: read_us.saturating_sub((end - until) as u64 * 1_000_000 / RATE as u64),
        })
    }

    /// The sound of it.
    pub fn sound(&self, said: Said) -> Vec<i16> {
        self.sound[said.from - self.first..said.until - self.first].to_vec()
    }
}

#[cfg(test)]
mod tests;
