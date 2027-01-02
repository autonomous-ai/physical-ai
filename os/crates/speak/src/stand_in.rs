//! `pai-sound`, for the tests.
use crate::way::{BLOCK, Block};
use pai_msgs::{PlayedEnd, SpeakerPlayed};

/// What `pai-sound` does with `speaker/play`, by the page: it plays 20 ms at each step.
#[derive(Default)]
pub(crate) struct Sound {
    pub of: Option<String>,
    /// All of it that has come, silence where a block was lost.
    pub have: Vec<u8>,
    /// How many bytes of it were heard.
    heard: usize,
    whole: bool,
    /// The last one that ended, and how.
    ended: Option<(String, PlayedEnd)>,
}

impl Sound {
    pub fn told(of: &str, from: u64, to: u64, ended: Option<PlayedEnd>) -> SpeakerPlayed {
        SpeakerPlayed {
            of: Some(of.to_owned()),
            from,
            to,
            start_us: 1,
            end_us: 1 + (to - from),
            level: 0.0,
            coming: Vec::new(),
            ended,
        }
    }

    fn end(&mut self, of: &str, how: PlayedEnd) -> SpeakerPlayed {
        let at = self.heard as u64 / 2;
        self.of = None;
        self.ended = Some((of.to_owned(), how));
        Self::told(of, at, at, Some(how))
    }

    pub fn comes(&mut self, block: &Block) -> Option<SpeakerPlayed> {
        block.header.check(&block.samples).unwrap();
        let of = block.header.of.clone().unwrap();
        if let Some((_, how)) = self.ended.clone().filter(|(ended, _)| *ended == of) {
            return Some(self.end(&of, how));
        }
        let from = 2 * block.header.from as usize;
        if self.of.as_ref() != Some(&of) {
            if from > 0 || block.header.drop {
                return Some(self.end(&of, PlayedEnd::Failed));
            }
            *self = Self {
                of: Some(of.clone()),
                ended: self.ended.take(),
                ..Self::default()
            };
        }
        if block.header.drop {
            return Some(self.end(&of, PlayedEnd::Dropped));
        }
        if from >= self.have.len() {
            self.have.resize(from, 0);
            self.have.extend(&block.samples);
            self.whole = block.header.last;
        }
        None
    }

    /// How many samples of the last ask were heard.
    pub fn heard(&self) -> u64 {
        self.heard as u64 / 2
    }

    pub fn plays(&mut self) -> Option<SpeakerPlayed> {
        let of = self.of.clone()?;
        let from = self.heard;
        self.heard = (from + 2 * BLOCK).min(self.have.len());
        if self.whole && self.heard == self.have.len() {
            let how = Self::told(&of, from as u64 / 2, self.heard as u64 / 2, None);
            self.end(&of, PlayedEnd::Whole);
            return Some(SpeakerPlayed {
                ended: Some(PlayedEnd::Whole),
                ..how
            });
        }
        (self.heard > from).then(|| Self::told(&of, from as u64 / 2, self.heard as u64 / 2, None))
    }
}
