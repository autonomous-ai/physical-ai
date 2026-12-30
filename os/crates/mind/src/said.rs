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

/// Whether two lines are taken for one person's, by their face and else by their voice. Of two nobody has seen or can
/// tell apart by voice they are: "No, wait" is too short for a voice to be known by. The number of a short word is a guess, and
/// 3 to 11 of 100 were another's (contract 0.548): a guess tells nobody apart ([`EarlierLine::told_apart_by`]).
pub(crate) fn one_persons(
    one: (&Option<String>, Option<u64>),
    other: (&Option<String>, Option<u64>),
) -> bool {
    match (one, other) {
        ((Some(one), _), (Some(other), _)) => one == other,
        ((_, Some(one)), (_, Some(other))) => one == other,
        ((one, _), (other, _)) => one == other,
    }
}

impl EarlierLine {
    /// The number of the voice that said it, unless that is known to be a guess: what two people are told apart by.
    pub(crate) fn told_apart_by(&self) -> Option<u64> {
        self.voice
            .filter(|_| !pai_msgs::HeardSound::a_guess(self.sure))
    }

    /// The number of the voice that said it, where that is known.
    pub(crate) fn known_by_voice(&self) -> Option<u64> {
        pai_msgs::HeardSound::surely(self.voice, self.sure)
    }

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
            ended_us: line.was.as_ref().and_then(|was| was.ended_us),
            early: line.early,
            voice: line.voice,
            sure: line.sure,
            face: line.face.clone(),
        }
    }

    /// What of its words was said to the lamp for certain, as `called.why` it is for it. Words before the call may have
    /// been for somebody else: "You don't have to whisper any more, sweetheart. Hey Lamp, what time is it?" ended the
    /// lamp's own whispering in 8 of 11 (Qwen, 27 Dec). Told that they may, the question still ended it in 4 of 11, or
    /// thought on without an end.
    pub(crate) fn to_it(&self) -> &str {
        use pai_msgs::CalledWhy::{ForMe, Name};
        let words = self.words.as_str();
        let call = match self.called.why {
            Some(Name) => crate::call::within(words, true),
            Some(ForMe) => crate::call::within(words, false),
            _ => None,
        };
        call.map_or(words, |call| crate::call::from_the_call(words, &call))
    }
}

impl From<pai_msgs::HearingLine> for EarlierLine {
    fn from(heard: pai_msgs::HearingLine) -> Self {
        Self {
            line: heard.line,
            words: heard.words.unwrap_or_default(),
            who: heard.who,
            called: heard.called,
            start_us: heard.start_us,
            ended_us: None,
            early: heard.sound.is_some_and(|sound| sound.early),
            voice: heard.sound.and_then(|sound| sound.voice),
            sure: heard.sound.and_then(|sound| sound.sure),
            face: heard.face,
        }
    }
}

impl Line {
    /// As [`EarlierLine::told_apart_by`].
    pub(crate) fn told_apart_by(&self) -> Option<u64> {
        EarlierLine::of(self).told_apart_by()
    }

    /// The number of their voice, where no face was seen saying it and it is known: what a yes may go by (contract 0.548).
    pub(crate) fn known_by_voice(&self) -> Option<u64> {
        pai_msgs::HeardSound::surely(self.voice, self.sure).filter(|_| self.face.is_none())
    }

    /// When the first of its pieces began.
    pub(crate) fn oldest_us(&self) -> u64 {
        let earlier = self.earlier.iter().map(|one| one.start_us);
        earlier.fold(self.start_us, u64::min)
    }

    /// Every piece an answer to this line is to.
    pub(crate) fn said(&self) -> Said {
        let mut pieces = self.earlier.clone();
        pieces.push(EarlierLine::of(self));
        Said { pieces }
    }
}

impl Said {
    /// Only those of whoever said the newest ([`one_persons`]): what somebody else said before it is no word of theirs.
    pub(crate) fn theirs(mut self) -> Self {
        let newest = self.pieces.last();
        let newest = newest.map(|newest| (newest.face.clone(), newest.told_apart_by()));
        if let Some((face, voice)) = newest {
            (self.pieces)
                .retain(|piece| one_persons((&piece.face, piece.told_apart_by()), (&face, voice)));
        }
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
