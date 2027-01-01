//! Which sound is next, which has sounded, and how each ask ended. No device and no clock in here.
use pai_audio::RENDER_RATE;
use pai_msgs::{PlayedEnd, SpeakerPlay, SpeakerPlayed};
use std::{collections::VecDeque, sync::Arc};

/// How many asks that are over it remembers, to answer a `last` or `drop` told again and to know their late blocks.
const REMEMBERED: usize = 64;
/// The most sound of one ask in hand, 10 s: a writer that never stops can't fill the memory. A block beyond it is lost
/// like one lost on the way, and counted.
const MOST_IN_HAND: usize = RENDER_RATE as usize * 10;
/// A stretch on `speaker/played`, 20 ms.
const STRETCH: usize = (RENDER_RATE as u128 * SpeakerPlayed::STRETCH.as_millis() / 1_000) as usize;

/// One kind of silence written into an ask that had begun, for the journal line at its end (#13224).
#[derive(Default)]
struct Silences {
    samples: u64,
    stretches: u32,
    /// The ask's sample where the first began.
    first: Option<u64>,
}

impl Silences {
    /// `samples` more at the ask's sample `at`; `goes_on` when they follow the last without sound between.
    fn add(&mut self, at: u64, samples: usize, goes_on: bool) {
        if !goes_on || self.stretches == 0 {
            self.stretches += 1;
        }
        self.first.get_or_insert(at);
        self.samples += samples as u64;
    }

    fn told(&self, what: &str) -> Option<String> {
        let ms = |samples: u64| samples * 1_000 / u64::from(RENDER_RATE);
        (self.samples > 0).then(|| {
            format!(
                "{} ms {what}, in {} stretch(es), the first {} ms in",
                ms(self.samples),
                self.stretches,
                ms(self.first.unwrap_or(0))
            )
        })
    }
}

/// An ask whose sound is still to come or to play.
struct Ask {
    of: Arc<str>,
    /// Its samples before this one are played, or lost.
    next: u64,
    /// How many it has in all, once `last` said so.
    total: Option<u64>,
    /// Whether a sample of it was lost.
    gap: bool,
    /// Stretches in the middle that never came, a later one being there: the ask ends `Failed`.
    lost: Silences,
    /// Silence while nothing more was in hand and the ask wasn't over: its sound came too late, or the voice stood still
    /// on purpose. The ask still ends `Whole`.
    paused: Silences,
    /// The last block for the card ended in such a pause.
    pausing: bool,
    /// Where the last lost stretch ended.
    lost_end: u64,
    /// In order, with the place of each block's first sample.
    blocks: VecDeque<(u64, Vec<i16>)>,
    in_hand: usize,
    /// What was told last of its sound.
    last: Option<SpeakerPlayed>,
    /// A block of it came again that has been played: whoever says it again doesn't know that it was heard.
    asked_again: bool,
}

/// What a block for the card is made of, in order.
enum Part {
    Silence(usize),
    Sound {
        of: Arc<str>,
        from: u64,
        /// When its first sample sounds.
        start_us: u64,
        samples: Vec<i16>,
    },
    /// The ask's last sample is before this; none for every ask's.
    Over(Option<Arc<str>>, PlayedEnd),
}

/// Sound that has been heard and not been told yet.
struct Stretch {
    of: Arc<str>,
    from: u64,
    start_us: u64,
    samples: Vec<i16>,
}

fn level(samples: &[i16]) -> f32 {
    f32::from(pai_ring_loop::ring_face::level_of(samples)) / 255.0
}

fn us(frames: usize) -> u64 {
    frames as u64 * 1_000_000 / u64::from(RENDER_RATE)
}

impl Stretch {
    fn to(&self) -> u64 {
        self.from + self.samples.len() as u64
    }

    fn told(self) -> SpeakerPlayed {
        SpeakerPlayed {
            from: self.from,
            to: self.to(),
            start_us: self.start_us,
            end_us: self.start_us + us(self.samples.len()),
            level: level(&self.samples),
            coming: Vec::new(),
            ended: None,
            of: Some(self.of.to_string()),
        }
    }
}

#[derive(Default)]
pub struct Player {
    asks: VecDeque<Ask>,
    over: VecDeque<(Arc<str>, PlayedEnd)>,
    /// Made and not yet given to the card.
    made: VecDeque<Part>,
    /// Given to the card and not yet heard.
    given: VecDeque<Part>,
    heard: Option<Stretch>,
    /// Samples lost on the way, or not taken.
    pub lost: u64,
    /// A line for each ask that ended with silence written inside it, for the journal (#13224): until then a break in
    /// a word left no trace there of which answer it was in, or where.
    pub told_silences: Vec<String>,
}

impl Player {
    fn ends(&mut self, of: Arc<str>, how: PlayedEnd) {
        self.made.push_back(Part::Over(Some(Arc::clone(&of)), how));
        if self.over.len() == REMEMBERED {
            self.over.pop_front();
        }
        self.over.push_back((of, how));
    }

    /// One message of `speaker/play`.
    pub fn take(&mut self, play: SpeakerPlay, samples: Vec<i16>) {
        let Some(of) = play.of else {
            for ask in std::mem::take(&mut self.asks) {
                self.ends(ask.of, PlayedEnd::Dropped);
            }
            self.made.push_back(Part::Over(None, PlayedEnd::Dropped));
            return;
        };
        if let Some((of, how)) = self.over.iter().find(|(over, _)| **over == *of) {
            // Late sound of an ask that is over is nobody's; who asks again how it ended is told again.
            if play.last || play.drop {
                self.made.push_back(Part::Over(Some(Arc::clone(of)), *how));
            }
            return;
        }
        let known = self.asks.iter().position(|ask| *ask.of == *of);
        if play.drop {
            let how = if known.is_some() {
                PlayedEnd::Dropped
            } else {
                PlayedEnd::Failed
            };
            if let Some(ask) = known {
                self.asks.remove(ask);
            }
            return self.ends(of.into(), how);
        }
        let at = match known {
            Some(at) => at,
            None if play.from == 0 => {
                // The speaker has heard the end of the sentence. Keep the
                // answer's sample cursor and outcome open while the call plays.
                let at = play
                    .before
                    .as_deref()
                    .and_then(|id| self.asks.iter().position(|ask| ask.of.as_ref() == id))
                    .unwrap_or(self.asks.len());
                self.asks.insert(
                    at,
                    Ask {
                        of: of.into(),
                        next: 0,
                        total: None,
                        gap: false,
                        lost: Silences::default(),
                        paused: Silences::default(),
                        pausing: false,
                        lost_end: 0,
                        blocks: VecDeque::new(),
                        in_hand: 0,
                        last: None,
                        asked_again: false,
                    },
                );
                at
            }
            // Its beginning never came here.
            None => return self.ends(of.into(), PlayedEnd::Failed),
        };
        let ask = &mut self.asks[at];
        if play.last {
            ask.total = Some(play.from + samples.len() as u64);
        }
        if !samples.is_empty() && play.from + samples.len() as u64 <= ask.next {
            ask.asked_again = true;
            return;
        }
        if ask.in_hand + samples.len() > MOST_IN_HAND {
            return;
        }
        if !samples.is_empty() {
            ask.in_hand += samples.len();
            ask.blocks.push_back((play.from, samples));
        }
    }

    /// Whether there is sound in hand for the next block.
    pub fn has_sound(&self) -> bool {
        // Of any: one that is over makes way within the same block.
        self.asks.iter().any(|ask| !ask.blocks.is_empty())
    }

    /// A block of silence for the card, though there may be sound in hand: that waits.
    pub fn waits(&mut self, block: &mut [i16]) {
        block.fill(0);
        self.made.push_back(Part::Silence(block.len()));
    }

    /// The next block for the card: sound in hand, silence where there is none.
    pub fn fill(&mut self, block: &mut [i16]) {
        let mut at = 0;
        while let Some(ask) = self.asks.front_mut() {
            let room = block.len() - at;
            while let Some((from, samples)) = ask.blocks.front_mut() {
                // Told twice, or later than what has been played since.
                let old = ask.next.saturating_sub(*from).min(samples.len() as u64) as usize;
                samples.drain(..old);
                ask.in_hand -= old;
                *from += old as u64;
                if !samples.is_empty() {
                    break;
                }
                ask.blocks.pop_front();
            }
            // Where its next sound begins; with none in hand, where the ask ends. What is missing before that was lost.
            let next = ask.blocks.front().map(|(from, _)| *from).or(ask.total);
            let Some(next) = next else {
                // Its sound comes too slowly: a pause.
                break;
            };
            if ask.blocks.is_empty() && next <= ask.next {
                let ask = self.asks.pop_front().expect("the first ask");
                let parts: Vec<String> = [
                    ask.lost.told("never came"),
                    ask.paused.told("paused with nothing in hand"),
                ]
                .into_iter()
                .flatten()
                .collect();
                if !parts.is_empty() {
                    self.told_silences.push(format!(
                        "{} ended with silence in it: {}",
                        ask.of,
                        parts.join("; ")
                    ));
                }
                let how = if ask.gap {
                    PlayedEnd::Failed
                } else {
                    PlayedEnd::Whole
                };
                self.ends(ask.of, how);
                continue;
            }
            if room == 0 {
                break;
            }
            if next > ask.next {
                let gap = (next - ask.next).min(room as u64) as usize;
                block[at..at + gap].fill(0);
                ask.lost.add(ask.next, gap, ask.lost_end == ask.next);
                ask.next += gap as u64;
                ask.lost_end = ask.next;
                ask.pausing = false;
                ask.gap = true;
                self.lost += gap as u64;
                self.made.push_back(Part::Silence(gap));
                at += gap;
                continue;
            }
            let Some((from, samples)) = ask.blocks.front_mut() else {
                break;
            };
            let frames = samples.len().min(room);
            let sound: Vec<i16> = samples.drain(..frames).collect();
            block[at..at + frames].copy_from_slice(&sound);
            self.made.push_back(Part::Sound {
                of: Arc::clone(&ask.of),
                from: *from,
                start_us: 0,
                samples: sound,
            });
            *from += frames as u64;
            ask.next = *from;
            ask.in_hand -= frames;
            ask.pausing = false;
            at += frames;
        }
        if at < block.len() {
            // An ask that has begun, with nothing in hand and not over, waits for its sound: a pause inside it.
            if let Some(ask) = self.asks.front_mut()
                && ask.next > 0
                && ask.blocks.is_empty()
                && ask.total.is_none()
            {
                ask.paused.add(ask.next, block.len() - at, ask.pausing);
                ask.pausing = true;
            }
            block[at..].fill(0);
            self.made.push_back(Part::Silence(block.len() - at));
        }
    }

    /// The card took the next `frames` of what [`Self::fill`] made; the first of them sounds at `start_us`.
    pub fn given(&mut self, mut frames: usize, mut start_us: u64) {
        while frames > 0 {
            let Some(part) = self.made.pop_front() else {
                return;
            };
            let taken = match part {
                Part::Over(..) => {
                    self.given.push_back(part);
                    continue;
                }
                Part::Silence(all) => {
                    let taken = all.min(frames);
                    if taken < all {
                        self.made.push_front(Part::Silence(all - taken));
                    }
                    self.given.push_back(Part::Silence(taken));
                    taken
                }
                Part::Sound {
                    of,
                    from,
                    mut samples,
                    ..
                } => {
                    let taken = samples.len().min(frames);
                    let rest = samples.split_off(taken);
                    if !rest.is_empty() {
                        self.made.push_front(Part::Sound {
                            of: Arc::clone(&of),
                            from: from + taken as u64,
                            start_us: 0,
                            samples: rest,
                        });
                    }
                    self.given.push_back(Part::Sound {
                        of,
                        from,
                        start_us,
                        samples,
                    });
                    taken
                }
            };
            frames -= taken;
            start_us += us(taken);
        }
        // What ended with the last of them.
        while matches!(self.made.front(), Some(Part::Over(..))) {
            self.given.extend(self.made.pop_front());
        }
    }

    /// The card still has `queued` samples to play: what has sounded since the last look, told in order. Of an
    /// ask with nothing new its last once more, for whoever said a block again: what was told of it was lost on the way.
    pub fn sounded(&mut self, queued: usize, now_us: u64) -> Vec<SpeakerPlayed> {
        let frames = |part: &Part| match part {
            Part::Silence(frames) => *frames,
            Part::Sound { samples, .. } => samples.len(),
            Part::Over(..) => 0,
        };
        let mut ahead: usize = self.given.iter().map(frames).sum();
        let mut told = Vec::new();
        let mut again = Vec::new();
        while let Some(part) = self.given.front() {
            ahead -= frames(part);
            if ahead < queued && frames(part) > 0 {
                break;
            }
            match self.given.pop_front().expect("the first part") {
                Part::Silence(_) => told.extend(self.heard.take().map(Stretch::told)),
                Part::Over(of, how) => self.tell_over(of, how, now_us, &mut told),
                Part::Sound {
                    of,
                    from,
                    start_us,
                    samples,
                } => match &mut self.heard {
                    Some(heard) if heard.of == of && heard.to() == from => {
                        heard.samples.extend(samples);
                    }
                    heard => {
                        told.extend(heard.take().map(Stretch::told));
                        *heard = Some(Stretch {
                            of,
                            from,
                            start_us,
                            samples,
                        });
                    }
                },
            }
            if self
                .heard
                .as_ref()
                .is_some_and(|heard| heard.samples.len() >= STRETCH)
            {
                told.extend(self.heard.take().map(Stretch::told));
            }
        }
        if let Some(last) = told.last_mut()
            && last.ended.is_none()
            && let Some(of) = last.of.as_deref()
        {
            last.coming = self.coming(of, last.to);
        }
        for ask in &mut self.asks {
            let its = told
                .iter()
                .rfind(|told| told.to > told.from && told.of.as_deref() == Some(&*ask.of));
            let asked_again = std::mem::take(&mut ask.asked_again);
            if let Some(last) = its {
                ask.last = Some(SpeakerPlayed {
                    coming: Vec::new(),
                    ..last.clone()
                });
            } else if asked_again {
                again.extend(ask.last.clone());
            }
        }
        told.extend(again);
        told
    }

    /// How loud the ask goes on from this sample of it, as far as its sound is in hand.
    fn coming(&self, of: &str, mut from: u64) -> Vec<f32> {
        let heard = self.heard.iter();
        let heard = heard.map(|part| (&part.of, part.from, &part.samples));
        let parts = self.given.iter().chain(&self.made);
        let parts = parts.filter_map(|part| match part {
            Part::Sound {
                of, from, samples, ..
            } => Some((of, *from, samples)),
            _ => None,
        });
        let asks = self.asks.iter().flat_map(|ask| {
            let blocks = ask.blocks.iter();
            blocks.map(|(from, samples)| (&ask.of, *from, samples))
        });
        let most = STRETCH * SpeakerPlayed::COMING_MOST;
        let mut sound = Vec::with_capacity(most);
        for (_, at, samples) in heard
            .chain(parts)
            .chain(asks)
            .filter(|(ask, ..)| ***ask == *of)
        {
            // Up to where some of it is missing.
            if at > from || sound.len() >= most {
                break;
            }
            let known = ((from - at) as usize).min(samples.len());
            sound.extend_from_slice(&samples[known..]);
            from += (samples.len() - known) as u64;
        }
        sound.truncate(most);
        sound.chunks_exact(STRETCH).map(level).collect()
    }

    fn tell_over(
        &mut self,
        of: Option<Arc<str>>,
        how: PlayedEnd,
        now_us: u64,
        told: &mut Vec<SpeakerPlayed>,
    ) {
        told.extend(self.heard.take().map(Stretch::told));
        // On its last stretch, when that is told just now.
        if let Some(last) = told.last_mut()
            && last.ended.is_none()
            && last.of.as_deref() == of.as_deref()
        {
            last.ended = Some(how);
            return;
        }
        told.push(SpeakerPlayed {
            of: of.map(|of| of.to_string()),
            from: 0,
            to: 0,
            start_us: now_us,
            end_us: now_us,
            level: 0.0,
            coming: Vec::new(),
            ended: Some(how),
        });
    }

    /// The speaker is gone: what it hadn't played by then nobody hears, and each ask has failed.
    pub fn fail(&mut self, now_us: u64) -> Vec<SpeakerPlayed> {
        let mut told: Vec<_> = self.heard.take().map(Stretch::told).into_iter().collect();
        let mut cut = Vec::new();
        for part in self.given.drain(..).chain(self.made.drain(..)) {
            match part {
                Part::Sound { of, .. } if !cut.contains(&of) => cut.push(of),
                Part::Over(of, how) => {
                    let missed = of
                        .as_ref()
                        .is_some_and(|of| cut.contains(of) && how == PlayedEnd::Whole);
                    let how = if missed { PlayedEnd::Failed } else { how };
                    for (over, ended) in &mut self.over {
                        if missed && of.as_ref() == Some(over) {
                            *ended = how;
                        }
                    }
                    told.push(SpeakerPlayed {
                        of: of.map(|of| of.to_string()),
                        from: 0,
                        to: 0,
                        start_us: now_us,
                        end_us: now_us,
                        level: 0.0,
                        coming: Vec::new(),
                        ended: Some(how),
                    });
                }
                Part::Sound { .. } | Part::Silence(_) => {}
            }
        }
        for ask in std::mem::take(&mut self.asks) {
            self.ends(ask.of, PlayedEnd::Failed);
        }
        while let Some(Part::Over(of, how)) = self.made.pop_front() {
            self.tell_over(of, how, now_us, &mut told);
        }
        told
    }
}

#[cfg(test)]
mod tests;
