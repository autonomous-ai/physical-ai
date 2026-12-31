//! The way to the speaker for one ask's sound: what to say on `speaker/play` now, from what is in
//! hand and what `speaker/played` told.
//!
//! The sound that is ahead stays here, and only a little is handed over ([`AHEAD`]), so that a stop
//! has little to drop. Each piece goes once, as the bus says whether it arrived. Its newest goes again
//! ([`Way::again`]) only once nothing is told of it any more: what told its end was lost, or `pai-sound`
//! started anew, and neither may leave the ask without an end. `pai-sound` tells the same block by its
//! `from` and passes it over, and an ask it doesn't know that doesn't begin at its first sample it ends
//! as failed.
use pai_msgs::{Audio, PlayedEnd, SpeakerPlay, SpeakerPlayed};

const A_MS: usize = Audio::SPEAKER_SAMPLE_RATE as usize / 1_000;
/// The samples of one block: 20 ms.
pub const BLOCK: usize = 20 * A_MS;
/// The most samples handed over and not told as heard: 160 ms. What was heard is told up to 20 ms
/// late and read up to 20 ms after that, so at least 120 ms are really in hand, and a busy moment
/// makes no gap in a word.
pub const AHEAD: u64 = (8 * BLOCK) as u64;
/// What is in hand before the first of it goes: 350 ms, as the old voice has it
/// (`--playout-start-ms`), so that a slow service doesn't break the first word.
pub const LEAD: usize = 350 * A_MS;
/// What of a later sentence is in hand before it begins, unless all of it is: 2 s. Its service sends it in bursts, and
/// one begun on its first burst broke off inside a word while the rest came (Jade, 30 Dec: 6 of 7 gaps inside a piece,
/// 0.3-1.6 s into it, #13224). Waiting at the sentence's beginning moves that wait between two sentences.
pub const NEXT_LEAD: usize = 2_000 * A_MS;

/// One message for `speaker/play`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub header: SpeakerPlay,
    /// S16LE.
    pub samples: Vec<u8>,
}

/// One ask's sound, from the service to the loudspeaker.
#[derive(Debug)]
pub struct Way {
    of: String,
    /// What has come and isn't handed over, from sample `sent`.
    hand: std::collections::VecDeque<i16>,
    /// What went of the sentence that sounds, up to `sent`: it may be begun once more.
    went: std::collections::VecDeque<i16>,
    /// How many of its samples `pai-sound` took.
    pub(crate) sent: u64,
    /// A scheduled call can take the turn once the speaker has heard this sentence.
    pub(crate) through: Option<u64>,
    /// The answer that is yielding to this call.
    pub(crate) before: Option<String>,
    /// How many were heard, as told.
    heard: u64,
    /// Up to here it goes on at once, a full block or not: a part of the words ends there, and the next
    /// may be long in coming.
    at_once: u64,
    /// Nothing more comes.
    whole: bool,
    /// `pai-sound` was handed the `last`.
    last_sent: bool,
    dropped: bool,
    /// `pai-sound` was handed the drop.
    drop_sent: bool,
    /// What went last, to say again.
    newest: Option<Block>,
    ended: Option<PlayedEnd>,
}

impl Way {
    pub fn new(of: &str) -> Self {
        Self {
            of: of.to_owned(),
            hand: std::collections::VecDeque::new(),
            went: std::collections::VecDeque::new(),
            sent: 0,
            through: None,
            before: None,
            heard: 0,
            at_once: 0,
            whole: false,
            last_sent: false,
            dropped: false,
            drop_sent: false,
            newest: None,
            ended: None,
        }
    }

    /// The next of its sound, as the service sent it.
    pub fn sound(&mut self, samples: &[i16]) {
        if !self.dropped && !self.whole {
            self.hand.extend(samples);
        }
    }

    /// A sentence ends here: none of it waits for what follows.
    pub fn pause(&mut self) {
        self.at_once = self.sent + self.hand.len() as u64;
    }

    /// Of what isn't handed over yet, what lies past sample `end` isn't played. What comes next follows there.
    pub fn end_at(&mut self, end: u64) {
        self.hand.truncate(end.saturating_sub(self.sent) as usize);
        self.pause();
    }

    /// Whether all that came was handed over.
    pub fn is_empty(&self) -> bool {
        self.hand.is_empty()
    }

    /// All its sound has come. With none at all it is over: the speaker has nothing to tell of it.
    pub fn whole(&mut self) {
        self.whole = true;
        if self.sent == 0 && self.hand.is_empty() {
            self.ended.get_or_insert(PlayedEnd::Whole);
        }
    }

    /// It ends here: nothing more of it is to be heard.
    pub fn stop(&mut self) {
        self.dropped = true;
        self.hand.clear();
        self.went.clear();
        // None of it was handed over, so there is nobody to ask what became of it.
        if self.sent == 0 {
            self.ended.get_or_insert(PlayedEnd::Dropped);
        }
    }

    /// What went from sample `from` on goes once more, behind all that went: how many samples that is. None of it if its
    /// last was handed over, or not all of that is still here.
    pub fn once_more(&mut self, from: u64) -> u64 {
        let again = self.sent.saturating_sub(from);
        if self.last_sent || self.dropped || again > self.went.len() as u64 {
            return 0;
        }
        for sample in self.went.drain(..).rev().take(again as usize) {
            self.hand.push_front(sample);
        }
        self.at_once += again;
        again
    }

    /// What went before sample `from` isn't said again.
    pub fn past(&mut self, from: u64) {
        let kept = self.sent.saturating_sub(from) as usize;
        self.went.drain(..self.went.len().saturating_sub(kept));
    }

    /// Whether any of it is on its way to the loudspeaker.
    pub fn under_way(&self) -> bool {
        self.sent > 0
    }

    /// Whether any of it sounds now: some was handed over that isn't told as heard.
    pub fn sounds(&self) -> bool {
        self.ended.is_none() && self.sent > self.heard
    }

    /// How many of its samples were heard.
    pub fn heard(&self) -> u64 {
        self.heard
    }

    /// How it ended, once it has.
    pub fn ended(&self) -> Option<PlayedEnd> {
        self.ended
    }

    /// Nobody reads `speaker/play`: no `pai-sound` is there, so no end of it comes.
    pub fn nobody(&mut self) {
        self.ended.get_or_insert(PlayedEnd::Failed);
    }

    /// `speaker/played` came. That of another ask changes nothing.
    pub fn played(&mut self, played: &SpeakerPlayed) {
        if played.of.as_deref() != Some(&self.of) || self.ended.is_some() {
            return;
        }
        // Whole is every sample. The end says no place of its own where its last stretch was told before it, and that may be lost.
        self.heard = match played.ended {
            Some(PlayedEnd::Whole) => self.sent,
            _ => self.heard.max(played.to.min(self.sent)),
        };
        self.ended = played.ended;
    }

    /// What is to be said now. The same until [`Way::taken`] says that it was taken.
    pub fn due(&self) -> Option<Block> {
        if self.ended.is_some() {
            return None;
        }
        if self.dropped {
            return (!self.drop_sent).then(|| self.block(0, false, true));
        }
        self.next()
    }

    /// What went last, to be said again, as nothing is told of it any more.
    pub fn again(&self) -> Option<Block> {
        if self.ended.is_some() {
            return None;
        }
        if self.dropped {
            return Some(self.block(0, false, true));
        }
        self.newest.clone()
    }

    fn next(&self) -> Option<Block> {
        let begins = self.sent == 0;
        // At a sentence's beginning all that came before is sent ([`Way::pause`]); once all of it is here, it is past.
        let next_sentence = !begins && self.sent == self.at_once;
        let lead = if begins { LEAD } else { NEXT_LEAD };
        if (begins || next_sentence) && !self.whole && self.hand.len() < lead {
            return None;
        }
        let mut of_it = self.hand.len().min(BLOCK);
        if let Some(end) = self.through {
            of_it = of_it.min(end.saturating_sub(self.sent) as usize);
        }
        let last = self.whole && of_it == self.hand.len();
        // Less than a block waits for the rest of it, unless none comes, or not soon.
        let fits = self.sent - self.heard + (of_it as u64) <= AHEAD;
        let ends = of_it > 0 && self.sent + of_it as u64 <= self.at_once;
        let has = of_it == BLOCK || ends || last && !self.last_sent;
        (has && fits).then(|| self.block(of_it, last, false))
    }

    fn block(&self, samples: usize, last: bool, drop: bool) -> Block {
        let samples = self.hand.iter().take(samples);
        Block {
            header: SpeakerPlay {
                of: Some(self.of.clone()),
                before: self.before.clone().filter(|_| self.sent == 0 && !drop),
                from: self.sent,
                last,
                drop,
            },
            samples: samples.flat_map(|sample| sample.to_le_bytes()).collect(),
        }
    }

    /// `pai-sound` took `block`, which [`Way::due`] gave.
    pub fn taken(&mut self, block: Block) {
        self.drop_sent |= block.header.drop;
        if block.header.drop {
            return;
        }
        let samples = block.samples.len() / 2;
        let went = self.hand.drain(..samples.min(self.hand.len()));
        self.went.extend(went);
        self.sent += samples as u64;
        self.last_sent |= block.header.last;
        self.newest = Some(block);
    }
}

#[cfg(test)]
mod tests;
