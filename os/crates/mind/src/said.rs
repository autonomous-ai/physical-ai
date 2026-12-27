//! What was said to the lamp that one answer is to, in its pieces: each with its line, who said it, how the lamp was
//! called by it, and its words with the lamp's name put right ([`EarlierLine`]).
//!
//! The talk, each small question beside it and a job read the pieces here and never gather them from the line
//! themselves: a question that wants only a part asks for that part. Of "For the children" and then "um, make a
//! handout" one question had both, and what went out with the job had the second alone (core-loop-m2, 27 Dec). Nothing
//! is kept beside the line, so nothing can say otherwise than it does.
use crate::{EarlierLine, Line};

pub(crate) struct Said {
    /// Oldest first, the newest line itself last.
    pub pieces: Vec<EarlierLine>,
}

impl EarlierLine {
    /// `line` itself, without those that wait beside it.
    pub(crate) fn of(line: &Line) -> Self {
        Self {
            line: line.line.clone(),
            words: line.words.clone(),
            who: line.who,
            called: pai_msgs::Called {
                open: true,
                why: line.why,
            },
            start_us: line.start_us,
            early: line.early,
            voice: line.voice,
            face: line.face.clone(),
        }
    }
}

impl Line {
    /// Every piece an answer to this line is to.
    pub(crate) fn said(&self) -> Said {
        let mut pieces = self.earlier.clone();
        pieces.push(EarlierLine::of(self));
        Said { pieces }
    }
}

impl Said {
    /// Only those of whoever said the newest: what somebody else said before it is no word of theirs. Where no face
    /// was seen, those with none seen either, as nobody can tell these apart.
    pub(crate) fn theirs(mut self) -> Self {
        let face = self.pieces.last().and_then(|newest| newest.face.clone());
        self.pieces.retain(|piece| piece.face == face);
        self
    }

    /// Their words, a line each.
    pub(crate) fn words(&self) -> String {
        let words: Vec<_> = (self.pieces.iter())
            .map(|piece| piece.words.as_str())
            .collect();
        words.join("\n")
    }
}
