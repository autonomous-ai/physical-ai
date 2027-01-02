//! How a line is told: `hearing/turn` while it is open and `hearing/line` as it begins, grows and is over. What is
//! known of the sound and nothing else: whether a line was for the lamp, who said it and what it means are said by the
//! programs that know.
//!
//! **Each line stands for itself.** One that is over waits here for its words while the next is already open, and the
//! next is never kept waiting for them.
use crate::{asleep::sounded, ear::log, whole::OfTwo};
use pai_msgs::{
    Called, HeardBy, HeardSound, HearingLine, HearingTurn, OpenLine, OpenedBy, ReadAgain, TurnState,
};
use std::collections::VecDeque;

/// What one level is of (`ears/level`).
const LEVEL_US: u64 = 100_000;
/// How many are kept from before a line is known: a second's.
const LEVELS_KEPT: usize = 10;

/// How the reading of a whole line went.
#[derive(Clone, Debug, PartialEq)]
pub enum Read {
    Words(String),
    /// These are all it had when speech to text broke off, and nobody could read it whole: some may be wrong or missing.
    Early(String),
    /// Read whole, with no words in it.
    Nothing,
    /// It couldn't be read, so what was said isn't known.
    Failed,
}

/// How a line's reader ended it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Read,
    BrokeOff,
    NotRead,
}

impl Ending {
    /// The same of `read`, with how many words it had.
    fn of(read: &Read) -> (Self, usize) {
        let many = |words: &str| kept(words).map_or(0, |words| words.split_whitespace().count());
        match read {
            Read::Words(words) => (Self::Read, many(words)),
            Read::Early(words) => (Self::BrokeOff, many(words)),
            Read::Nothing => (Self::Read, 0),
            Read::Failed => (Self::NotRead, 0),
        }
    }
}

/// One line, told so far.
#[derive(Clone, Debug)]
struct Told {
    line: String,
    start_us: u64,
    /// Where its sound begins, when that is further back than any other line's.
    read_from_us: Option<u64>,
    spoke_us: u64,
    state: TurnState,
    since_us: u64,
    words: Option<String>,
    /// While no word is settled: yes, if one is heard that may still change; no, if it is read up to the pause they are in,
    /// and has none.
    worded: Option<bool>,
    /// The words so far that only its pieces have, and the reading in one piece hasn't: a noise's. The line won't have them.
    none: Option<String>,
    /// The pause up to which that is known.
    none_us: Option<u64>,
    by: HeardBy,
    /// The piece up to something like the lamp's name was read by itself, and calls it.
    named: bool,
    /// It goes on beside whoever is owed an answer, and began behind them.
    began_after: bool,
    /// Begun over the lamp's voice, and nothing in it surely somebody yet ([`crate::turn::Turn::faint`]).
    faint: bool,
    /// How sure the ears are that a person speaks in it, up to where they last spoke.
    person_sure: Option<u8>,
    /// Whose voice it is, by its passing number.
    voice: Option<u64>,
    /// How sure that is.
    sure: Option<u8>,
    /// The loudest 100 ms of it over the room's own quiet.
    over_room_db: Option<u8>,
    opened: OpenedBy,
    /// For the journal ([`Told::journal`]): how sure its reader was of its words, the mean over them and the least.
    surely: Option<(f64, f64)>,
    /// It was read whole, in one request.
    whole: bool,
    /// It was cut short: somebody else went on in it.
    cut: bool,
    /// Its words were kept from everybody by a sleeping lamp.
    kept_asleep: bool,
    /// Of such a line at its name: when the name's first sign was, and what may be said of it ([`crate::asleep::Asleep`]).
    at_its_name: Option<(u64, String)>,
    /// How its reader ended it and with how many words, as the reading told it: a sleeping lamp changes what is told on.
    reader: Option<(Ending, usize)>,
}

impl Told {
    /// Whether the 100 ms that end at `end_us` have some of its speech, as far as it is told.
    fn sounds(&self, end_us: u64) -> bool {
        let spoke_us = match self.state {
            TurnState::Pausing => self.since_us,
            TurnState::Ended => self.spoke_us,
            _ => u64::MAX,
        };
        self.start_us < end_us && end_us < spoke_us.saturating_add(LEVEL_US)
    }

    /// The room was so loud in those 100 ms.
    fn level(&mut self, end_us: u64, over_db: u8) {
        if self.sounds(end_us) {
            self.over_room_db = self.over_room_db.max(Some(over_db));
        }
    }

    fn line(&self) -> HearingLine {
        HearingLine {
            name_in_line: None,
            words_before_name: false,
            since_name: false,
            another_voice: false,
            line: self.line.clone(),
            r#final: false,
            called: Called {
                open: false,
                why: None,
            },
            who: None,
            face: None,
            seen_by: None,
            not_by: Vec::new(),
            faced: false,
            start_us: self.start_us,
            words: self.words.clone(),
            until_us: None,
            voices: Vec::new(),
            person_sure: None,
            sound: None,
            opened: Some(self.opened),
            care: false,
            harm: false,
            cut_answer: false,
            words_unknown: false,
            language: None,
            other_reading: None,
            first_words: None,
            again: None,
            read_from_us: self.read_from_us,
        }
    }

    fn turn(&self, words: Option<bool>) -> HearingTurn {
        HearingTurn {
            line: self.line.clone(),
            state: self.state,
            since_us: self.since_us,
            request: None,
            words,
            began_after: self.began_after && self.state == TurnState::GoesOn,
            faint: self.faint,
        }
    }

    /// The same while it is open: whether it has words, as far as that is known.
    fn open_turn(&self) -> HearingTurn {
        self.turn(self.has_words().then_some(true).or(self.worded))
    }

    /// Its pieces may settle their words of a pause only after it is known that there are none in it: those are none either.
    fn still_none(&mut self) {
        if self.is_none() {
            self.none = self.words.clone();
        }
    }

    /// Whether they are in the very pause up to which it is known that the line has no word.
    fn is_none(&self) -> bool {
        self.state == TurnState::Pausing && self.none_us == Some(self.since_us)
    }

    /// Whether it has settled words, as far as is known: more than those it won't have.
    fn has_words(&self) -> bool {
        self.words.is_some() && self.words != self.none
    }

    /// How it sounded, up to their last speech at `spoke_us`.
    fn sound(&self, spoke_us: u64) -> HeardSound {
        let for_ms = spoke_us.saturating_sub(self.start_us) / 1_000;
        HeardSound {
            for_ms: u32::try_from(for_ms).unwrap_or(u32::MAX),
            over_room_db: self.over_room_db,
            heard_by: Some(self.by),
            early: false,
            voice: self.voice,
            finished: None,
            named: self.named,
            sure: self.sure,
        }
    }

    /// The journal's one line for a line that is over for good: how it was read, and numbers. Never a word of it. `how`: none for
    /// one that the senses shut before it was read.
    fn journal(&self, how: Option<&str>, (ending, many): (Ending, usize), over: &HearingLine) {
        let by = match self.by {
            HeardBy::Nova => "nova",
            HeardBy::Parakeet => "parakeet",
        };
        let what = match how {
            None => "shut before it was read".to_owned(),
            // A count, too, says something of talk that was never for the lamp.
            Some(how) if self.kept_asleep => {
                // Read, and withheld because nobody can say whether the name was in it: nothing is wrong with the reader.
                let name = if ending != Ending::NotRead && over.words_unknown {
                    ", its name not known"
                } else {
                    ""
                };
                let kept = format!("{how}{name}, kept by the sleeping lamp");
                match &self.at_its_name {
                    Some((name_us, of)) => {
                        let lasts_us = self.spoke_us.saturating_sub(self.start_us);
                        let sound = sounded(*name_us, self.start_us, lasts_us);
                        format!("{kept}; at its name: line {sound}, {of}")
                    }
                    None => kept,
                }
            }
            // Of the reader's own: the words told may be the piece's up to the name.
            Some(how) if ending == Ending::NotRead => format!("{how} by {by}, words not known"),
            Some(how) => {
                let sure = self.surely.map_or_else(
                    || "not said".to_owned(),
                    |(mean, least)| format!("{mean:.2}, least {least:.2}"),
                );
                format!("{how} by {by}, {many} words, how sure {sure}")
            }
        };
        written(&format!("line {}: {what}", self.line));
    }

    fn over(&self, read: Read) -> (HearingLine, HearingTurn) {
        let words = match &read {
            Read::Words(words) | Read::Early(words) => kept(words),
            Read::Nothing | Read::Failed => None,
        };
        let turn = self.turn(Some(words.is_some()));
        let sound = HeardSound {
            early: words.is_some() && matches!(read, Read::Early(_)),
            ..self.sound(self.spoke_us)
        };
        let line = HearingLine {
            r#final: true,
            person_sure: self.person_sure,
            words_unknown: read == Read::Failed,
            words,
            sound: Some(sound),
            ..self.line()
        };
        (line, turn)
    }
}

/// `line`'s words are of one of two languages, where both were asked.
pub(crate) fn read_in(line: &mut HearingLine, of_two: Option<OfTwo>) {
    let of_two = of_two.filter(|_| line.words.is_some());
    (line.language, line.other_reading) = match of_two {
        Some(OfTwo { language, other }) => (Some(language), other),
        None => (None, None),
    };
}

/// `words` as a message may carry them: none for blanks, and no more than fit.
pub(crate) fn kept(words: &str) -> Option<String> {
    let words = words.trim();
    let fits = words.floor_char_boundary(HearingLine::WORDS_MOST);
    (!words.is_empty()).then(|| words[..fits].to_owned())
}

/// The lines of one run of the program.
pub struct Lines {
    /// In each line's id, so that no two runs give one id twice.
    run: String,
    count: u64,
    open: Option<Told>,
    /// Over, and waiting for their words.
    ended: Vec<Told>,
    /// How loud the room was lately, by when: a line is known a little after its first speech.
    levels: VecDeque<(u64, u8)>,
}

impl Lines {
    pub fn new(run: String) -> Self {
        Self {
            run,
            count: 0,
            open: None,
            ended: Vec::new(),
            levels: VecDeque::new(),
        }
    }

    /// The id of the line that begins next.
    pub fn next(&self) -> String {
        format!("{}-line-{}", self.run, self.count + 1)
    }

    /// Somebody began to speak at `spoke_us`; `by` hears it, from `read_from_us` on where that is further back than for any other line.
    /// `opened`: who opened the line for them.
    pub fn began(
        &mut self,
        spoke_us: u64,
        read_from_us: Option<u64>,
        by: HeardBy,
        opened: OpenedBy,
        faint: bool,
    ) -> (HearingLine, HearingTurn) {
        let mut told = Told {
            line: self.next(),
            start_us: spoke_us,
            // A line that says otherwise is no line, and its words would be lost.
            read_from_us: read_from_us.filter(|from_us| (1..=spoke_us).contains(from_us)),
            spoke_us,
            state: TurnState::Speaking,
            began_after: false,
            faint,
            since_us: spoke_us,
            words: None,
            worded: None,
            none: None,
            none_us: None,
            by,
            named: false,
            person_sure: None,
            voice: None,
            sure: None,
            over_room_db: None,
            opened,
            surely: None,
            whole: false,
            cut: false,
            kept_asleep: false,
            at_its_name: None,
            reader: None,
        };
        for (end_us, over_db) in &self.levels {
            told.level(*end_us, *over_db);
        }
        self.count += 1;
        let said = (told.line(), told.turn(None));
        self.open = Some(told);
        said
    }

    /// The 100 ms of the room that ended at `end_us` were `over_db` louder than its own quiet, and the lamp was silent. It is
    /// a line's by when it was, not by when it is told: a word can be over by then.
    pub fn level(&mut self, end_us: u64, over_db: u8) {
        if self.levels.len() == LEVELS_KEPT {
            self.levels.pop_front();
        }
        self.levels.push_back((end_us, over_db));
        for told in self.open.iter_mut().chain(&mut self.ended) {
            told.level(end_us, over_db);
        }
    }

    /// Who hears the open line.
    pub fn open_by(&self) -> Option<HeardBy> {
        self.open.as_ref().map(|told| told.by)
    }

    /// Voice heard at the beginning, if the voice service could tell.
    pub fn first_voice(&self) -> Option<u64> {
        self.open.as_ref()?.voice
    }

    /// The open line's id.
    pub fn open(&self) -> Option<&str> {
        self.open.as_ref().map(|told| told.line.as_str())
    }

    /// When the open line began.
    pub fn start_us(&self) -> Option<u64> {
        self.open.as_ref().map(|told| told.start_us)
    }

    /// Whether the open line is said by a voice that was there already as somebody asked.
    pub fn is_beside(&self) -> bool {
        (self.open.as_ref()).is_some_and(|told| told.state == TurnState::GoesOn)
    }

    /// The open line is said by such a voice since `since_us`, or it is somebody's who may ask.
    pub fn beside(&mut self, beside: bool, since_us: u64) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        told.began_after = false;
        (told.state, told.since_us) = if beside {
            (TurnState::GoesOn, since_us)
        } else {
            (TurnState::Speaking, since_us)
        };
        Some(told.turn(None))
    }

    /// The open line is faint no more, or is another's by now: the turn that says so, unless it said so already.
    pub fn faint(&mut self, faint: bool) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        if told.faint == faint {
            return None;
        }
        told.faint = faint;
        Some(told.open_turn())
    }

    /// The same of a voice that began behind whoever is owed an answer, and is another's by its sound.
    pub fn beside_after(&mut self, since_us: u64) -> Option<HearingTurn> {
        self.beside(true, since_us)?;
        let told = self.open.as_mut()?;
        told.began_after = true;
        Some(told.turn(None))
    }

    /// The whole line until `until_us`, with the word at the name and both voice comparisons.
    pub fn since_name(
        &self,
        until_us: u64,
        words: &str,
        name: pai_msgs::NameInLine,
    ) -> Option<HearingLine> {
        let told = self.open.as_ref()?;
        // A clipped transcript would give the judge different word indices.
        if words.len() > HearingLine::WORDS_MOST {
            return None;
        }
        Some(HearingLine {
            words: Some(kept(words)?),
            until_us: Some(until_us),
            name_in_line: Some(name),
            words_before_name: false,
            since_name: true,
            another_voice: name.after_other == Some(true),
            ..told.line()
        })
    }

    /// The lines whose last message is still to come, the oldest first: those over, and the open one.
    pub fn untold(&self) -> impl Iterator<Item = OpenLine> {
        self.ended.iter().chain(&self.open).map(|told| OpenLine {
            id: told.line.clone(),
            start_us: told.start_us,
        })
    }

    /// The open line's turn, as it is said again while it lasts.
    pub fn turn(&self) -> Option<HearingTurn> {
        self.open.as_ref().map(Told::open_turn)
    }

    /// The open line's settled words so far. The line, when they grew.
    pub fn grew(&mut self, words: &str) -> Option<HearingLine> {
        let told = self.open.as_mut()?;
        let words = kept(words)?;
        if told.words.as_ref() == Some(&words) {
            return None;
        }
        told.words = Some(words);
        told.still_none();
        Some(told.line())
    }

    /// All that was said by the pause since `until_us`: the open line with these words and that moment, while they still
    /// pause since then.
    pub fn paused(&mut self, until_us: u64, words: &str) -> Option<HearingLine> {
        let told = self.open.as_mut()?;
        let words = kept(words)?;
        if told.state != TurnState::Pausing || told.since_us != until_us {
            return None;
        }
        told.words = Some(words);
        told.still_none();
        Some(HearingLine {
            until_us: Some(until_us),
            person_sure: told.person_sure,
            sound: Some(told.sound(until_us)),
            ..told.line()
        })
    }

    /// The same, read again by the better reader, or by it in one piece. What it grew by stays the first reader's: this is told once more, whole,
    /// when the line is over.
    pub fn better(&self, until_us: u64, words: &str, of_two: Option<OfTwo>) -> Option<HearingLine> {
        let told = self.open.as_ref()?;
        if told.state != TurnState::Pausing || told.since_us != until_us {
            return None;
        }
        let sound = HeardSound {
            heard_by: Some(HeardBy::Nova),
            ..told.sound(until_us)
        };
        let mut line = HearingLine {
            until_us: Some(until_us),
            person_sure: told.person_sure,
            words: Some(kept(words)?),
            sound: Some(sound),
            again: Some(ReadAgain::Better),
            ..told.line()
        };
        read_in(&mut line, of_two);
        Some(line)
    }

    /// They pause since `since_us`, or went on at it.
    pub fn pauses(&mut self, pauses: bool, since_us: u64) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        // A radio's pauses are nobody's.
        if told.state == TurnState::GoesOn {
            return None;
        }
        told.state = if pauses {
            TurnState::Pausing
        } else {
            told.person_sure = None;
            TurnState::Resumed
        };
        told.since_us = since_us;
        // What they say from now on may have words.
        told.worded = told.worded.filter(|words| *words);
        Some(told.open_turn())
    }

    /// Read up to the pause since `until_us`, and it has no words: the turn that says so, while they still pause since then.
    pub fn wordless(&mut self, until_us: u64) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        if told.state != TurnState::Pausing || told.since_us != until_us || told.words.is_some() {
            return None;
        }
        told.worded = Some(false);
        Some(told.open_turn())
    }

    /// The reading in one piece has listened up to the pause since `until_us` and never had a word: the line won't have those
    /// of its pieces, a chair's. The turn that says so, while they still pause since then. Said of nobody else than its
    /// judge, an answer that was ready stood still for such a line for up to 7.6 s (the lamp, 28 Dec, 16:43:33).
    pub fn no_word_after_all(&mut self, until_us: u64) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        if told.state != TurnState::Pausing
            || told.since_us != until_us
            || told.open_turn().words == Some(false)
        {
            return None;
        }
        told.none = told.words.clone();
        told.none_us = Some(until_us);
        told.worded = Some(false);
        Some(told.open_turn())
    }

    /// The open line called the lamp: its words are those of its whole reading, so what was said of the one piece no longer
    /// counts. The turn that takes it back.
    pub fn called(&mut self) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        told.none_us.take()?;
        told.none = None;
        told.worded = None;
        Some(told.open_turn())
    }

    /// The first word is heard, though it may still change: the turn that says so, unless it said so already.
    pub fn worded(&mut self) -> Option<HearingTurn> {
        let told = self.open.as_mut()?;
        if told.has_words() || told.worded == Some(true) || told.is_none() {
            return None;
        }
        told.worded = Some(true);
        Some(told.open_turn())
    }

    /// The open line is over, its last speech at `spoke_us`. It waits for its words ([`Lines::read`]).
    pub fn ended(&mut self, spoke_us: u64, now_us: u64) -> Option<HearingTurn> {
        let mut told = self.open.take()?;
        told.state = TurnState::Ended;
        told.since_us = now_us;
        told.spoke_us = spoke_us;
        let turn = told.turn(None);
        self.ended.push(told);
        Some(turn)
    }

    /// How the reader ended `line`: said before anything is withheld from what it read, for the journal. `whole`: it was read
    /// whole, in one request.
    pub fn reader_ended(&mut self, line: &str, read: &Read, whole: bool) {
        if let Some(told) = self.told_mut(line) {
            told.reader = Some(Ending::of(read));
            told.whole |= whole;
        }
    }

    /// How the reading of `line` went: its last message, and its turn with whether it had words. None for a line that
    /// has been told already.
    pub fn read(&mut self, line: &str, read: Read) -> Option<(HearingLine, HearingTurn)> {
        let at = self.ended.iter().position(|told| told.line == line)?;
        let told = self.ended.remove(at);
        let reader = told.reader.unwrap_or_else(|| Ending::of(&read));
        let how = match reader.0 {
            _ if told.cut => Some("cut short"),
            Ending::BrokeOff => Some("broke off"),
            Ending::NotRead => Some("not read"),
            Ending::Read if told.whole => Some("read whole"),
            Ending::Read => Some("read live"),
        };
        let over = told.over(read);
        told.journal(how, reader, &over.0);
        Some(over)
    }

    /// How sure its reader was of `line`, for the journal.
    pub fn how_sure(&mut self, line: &str, sure: Option<(f64, f64)>) {
        if let Some(told) = self.told_mut(line) {
            told.surely = sure;
        }
    }

    /// The open line ends here, because somebody else goes on.
    pub fn cut_short(&mut self) {
        if let Some(open) = &mut self.open {
            open.cut = true;
        }
    }

    /// A sleeping lamp keeps the words of `line` to itself.
    pub fn kept_asleep(&mut self, line: &str, at_its_name: Option<(u64, &str)>) {
        if let Some(told) = self.told_mut(line) {
            told.kept_asleep = true;
            told.at_its_name = at_its_name.map(|(name_us, of)| (name_us, of.to_owned()));
        }
    }

    fn told_mut(&mut self, line: &str) -> Option<&mut Told> {
        let mut told = self.open.iter_mut().chain(&mut self.ended);
        told.find(|told| told.line == line)
    }

    /// `line` is open, or over and waiting for its words.
    pub fn waits(&self, line: &str) -> bool {
        self.open() == Some(line) || self.ended.iter().any(|told| told.line == line)
    }

    /// `line` calls the lamp by its name, by the piece up to it read by itself.
    pub fn named(&mut self, line: &str) {
        let told = self.open.iter_mut().chain(&mut self.ended);
        for told in told.filter(|told| told.line == line) {
            told.named = true;
        }
    }

    /// The ears are so sure that a person speaks in `line`, up to its pause since `since_us`. It says nothing of a line
    /// that went on since: a person may have begun to speak over a motor.
    pub fn sure(&mut self, line: &str, since_us: u64, sure: u8) {
        let paused = |told: &&mut Told| match told.state {
            TurnState::Pausing => told.since_us == since_us,
            TurnState::Ended => told.spoke_us == since_us,
            _ => false,
        };
        let told = self.open.iter_mut().chain(&mut self.ended);
        if let Some(told) = told.filter(|told| told.line == line).find(paused) {
            told.person_sure = Some(sure);
        }
    }

    /// `line` is said in this voice, or it is like nobody's. False for one that has been told already.
    pub fn voice(&mut self, line: &str, voice: Option<u64>, sure: Option<u8>) -> bool {
        let mut told = self.open.iter_mut().chain(&mut self.ended);
        let Some(told) = told.find(|told| told.line == line) else {
            return false;
        };
        (told.voice, told.sure) = (voice, sure);
        true
    }

    /// Another reader than the one that began it has read `line`.
    pub fn read_by(&mut self, line: &str, by: HeardBy) {
        if let Some(told) = self.ended.iter_mut().find(|told| told.line == line) {
            told.by = by;
            told.whole = true;
        }
    }

    /// The senses shut: every line not told whole is over, with no words.
    pub fn shut(&mut self, now_us: u64) -> Vec<(HearingLine, HearingTurn)> {
        self.levels.clear();
        if let Some(open) = &self.open {
            self.ended(open.spoke_us, now_us);
        }
        let ended = std::mem::take(&mut self.ended);
        (ended.iter())
            .map(|told| {
                let over = told.over(Read::Nothing);
                told.journal(None, (Ending::NotRead, 0), &over.0);
                over
            })
            .collect()
    }
}

fn written(line: &str) {
    log(line);
    #[cfg(test)]
    {
        let of = std::thread::current().name().unwrap_or_default().to_owned();
        let mut written = WRITTEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        written.push((of, line.to_owned()));
    }
}

/// What the tests read of the journal, each with the name of the thread that wrote it.
#[cfg(test)]
pub static WRITTEN: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
mod tests {
    use super::*;

    /// Every way out of [`Lines`] writes one line in the journal, with numbers and never a word.
    #[test]
    fn each_line_that_is_over_is_in_the_journal_once() {
        let journal = |lines: &mut Lines, way: &dyn Fn(&mut Lines, &str)| {
            lines.began(1_000, None, HeardBy::Parakeet, OpenedBy::Person, false);
            let line = lines.open().unwrap().to_owned();
            way(lines, &line);
            let written = WRITTEN.lock().unwrap();
            let of = format!("line {line}: ");
            let me = std::thread::current().name().unwrap().to_owned();
            (written.iter())
                .filter(|(by, one)| *by == me && one.starts_with(&of))
                .map(|(_, one)| one[of.len()..].to_owned())
                .collect::<Vec<_>>()
        };
        let read = |lines: &mut Lines, line: &str, read: Read| {
            lines.ended(2_000, 3_000);
            assert!(lines.read(line, read).is_some());
            // Told once, it is written once.
            assert!(lines.read(line, Read::Nothing).is_none());
        };
        let words = || Read::Words("Turn it up.".into());
        let lines = &mut Lines::new("journal".into());
        let live = journal(lines, &|lines, line| {
            lines.how_sure(line, Some((0.91, 0.4)));
            read(lines, line, words());
        });
        assert_eq!(
            live,
            ["read live by parakeet, 3 words, how sure 0.91, least 0.40"]
        );
        let whole = journal(lines, &|lines, line| {
            lines.ended(2_000, 3_000);
            lines.read_by(line, HeardBy::Nova);
            lines.read(line, words()).unwrap();
        });
        assert_eq!(whole, ["read whole by nova, 3 words, how sure not said"]);
        let early = journal(lines, &|lines, line| {
            read(lines, line, Read::Early("Hey Lamp,".into()));
        });
        assert_eq!(early, ["broke off by parakeet, 2 words, how sure not said"]);
        let failed = journal(lines, &|lines, line| read(lines, line, Read::Failed));
        assert_eq!(failed, ["not read by parakeet, words not known"]);
        let empty = journal(lines, &|lines, line| read(lines, line, Read::Nothing));
        assert_eq!(empty, ["read live by parakeet, 0 words, how sure not said"]);
        let cut = journal(lines, &|lines, line| {
            lines.cut_short();
            read(lines, line, words());
        });
        assert_eq!(cut, ["cut short by parakeet, 3 words, how sure not said"]);
        let asleep = journal(lines, &|lines, line| {
            lines.how_sure(line, Some((0.91, 0.4)));
            lines.kept_asleep(line, None);
            read(lines, line, Read::Nothing);
        });
        assert_eq!(asleep, ["read live, kept by the sleeping lamp"]);
        let at_its_name = journal(lines, &|lines, line| {
            lines.kept_asleep(line, Some((1_350, "3 words")));
            read(lines, line, Read::Nothing);
        });
        assert_eq!(
            at_its_name,
            [
                "read live, kept by the sleeping lamp; at its name: line 0.00 s from 0 ms before the name, 3 words"
            ]
        );
        // Read, and then withheld by a sleeping lamp: how the reader ended stands, and the piece's words aren't the line's.
        let withheld = journal(lines, &|lines, line| {
            lines.reader_ended(line, &words(), false);
            lines.kept_asleep(line, None);
            read(lines, line, Read::Failed);
        });
        assert_eq!(
            withheld,
            ["read live, its name not known, kept by the sleeping lamp"]
        );
        let cut_off = journal(lines, &|lines, line| {
            lines.reader_ended(line, &Read::Early("Hey".into()), false);
            lines.kept_asleep(line, None);
            read(lines, line, Read::Failed);
        });
        assert_eq!(
            cut_off,
            ["broke off, its name not known, kept by the sleeping lamp"]
        );
        let the_piece = journal(lines, &|lines, line| {
            lines.reader_ended(line, &Read::Failed, true);
            read(lines, line, Read::Words("Hey Lamp.".into()));
        });
        assert_eq!(the_piece, ["not read by parakeet, words not known"]);
        let shut = journal(lines, &|lines, _| {
            lines.shut(3_000);
        });
        assert_eq!(shut, ["shut before it was read"]);
    }

    /// How loud a line was, by when the room was so loud: also what was told before the line was known, and after its only
    /// word was over ("8."). What sounded before it, in its pause or after it is not its own.
    #[test]
    fn a_line_is_as_loud_as_the_room_was_while_they_spoke() {
        const MS: u64 = 1_000;
        let mut lines = Lines::new("run".into());
        for (end_us, over_db) in [(900, 60), (1_000, 50), (1_100, 21)] {
            lines.level(end_us * MS, over_db);
        }
        lines.began(1_000 * MS, None, HeardBy::Parakeet, OpenedBy::Person, false);
        lines.pauses(true, 1_250 * MS);
        // Told late, of its last speech, then of a door in the pause.
        lines.level(1_300 * MS, 27);
        lines.level(1_400 * MS, 70);
        let paused = lines.paused(1_250 * MS, "8.").unwrap();
        assert_eq!(paused.sound.unwrap().over_room_db, Some(27));
        lines.ended(1_250 * MS, 1_900 * MS);
        lines.level(1_800 * MS, 71);
        let (line, _) = lines.read("run-line-1", Read::Words("8.".into())).unwrap();
        assert_eq!(line.sound.unwrap().over_room_db, Some(27));

        // Over the lamp's own voice nobody says a level: it isn't known. And nothing outlives a mute.
        lines.began(5_000 * MS, None, HeardBy::Parakeet, OpenedBy::Person, false);
        let (line, _) = lines.shut(5_500 * MS).remove(0);
        assert_eq!(line.sound.unwrap().over_room_db, None);
        assert!(lines.levels.is_empty());
    }

    fn checked((line, turn): (HearingLine, HearingTurn)) -> (HearingLine, HearingTurn) {
        line.check().unwrap();
        turn.check().unwrap();
        assert_eq!(line.line, turn.line);
        assert!(!line.called.open);
        (line, turn)
    }

    /// The sound's stamps can cross where it comes in faster than it was said. The line goes without rather than not at all.
    #[test]
    fn a_line_never_says_that_it_is_read_from_after_its_start() {
        for (from_us, told) in [
            (None, None),
            (Some(0), None),
            (Some(1), Some(1)),
            (Some(9), Some(9)),
            (Some(10), None),
        ] {
            let mut lines = Lines::new("run".into());
            let begun = lines.began(9, from_us, HeardBy::Nova, OpenedBy::Person, false);
            assert_eq!(checked(begun).0.read_from_us, told, "{from_us:?}");
        }
    }

    #[test]
    fn a_line_is_told_as_it_begins_grows_pauses_and_is_over() {
        let mut lines = Lines::new("run".into());
        let (line, turn) = checked(lines.began(
            1_000_000,
            Some(400_000),
            HeardBy::Parakeet,
            OpenedBy::Person,
            false,
        ));
        assert_eq!(line.read_from_us, Some(400_000));
        assert_eq!(
            (line.line.as_str(), line.r#final, line.start_us),
            ("run-line-1", false, 1_000_000)
        );
        assert_eq!((line.words, line.sound), (None, None));
        assert_eq!(turn.state, TurnState::Speaking);

        let grown = lines.grew("Hey Lamp,").unwrap();
        grown.check().unwrap();
        assert_eq!(grown.words.as_deref(), Some("Hey Lamp,"));
        assert_eq!(grown.read_from_us, Some(400_000), "with each message");
        // Said once for each growth, never for none.
        assert_eq!(lines.grew("Hey Lamp,"), None);
        assert_eq!(lines.grew("  "), None);

        let turn = lines.pauses(true, 1_900_000).unwrap();
        assert_eq!((turn.state, turn.since_us), (TurnState::Pausing, 1_900_000));
        assert_eq!(turn.words, Some(true));
        assert_eq!(lines.wordless(1_900_000), None);
        assert_eq!(lines.turn(), Some(turn));
        let turn = lines.pauses(false, 2_300_000).unwrap();
        assert_eq!(turn.state, TurnState::Resumed);

        let turn = lines.ended(3_500_000, 3_900_000).unwrap();
        assert_eq!(
            (turn.state, turn.since_us, turn.words),
            (TurnState::Ended, 3_900_000, None)
        );
        assert_eq!((lines.open(), lines.turn()), (None, None));
        let read = Read::Words(" Hey Lamp, what time is it? ".into());
        let (line, turn) = checked(lines.read("run-line-1", read.clone()).unwrap());
        assert_eq!(line.words.as_deref(), Some("Hey Lamp, what time is it?"));
        assert!(line.r#final && !line.words_unknown);
        let sound = line.sound.unwrap();
        assert_eq!(
            (sound.for_ms, sound.heard_by),
            (2_500, Some(HeardBy::Parakeet))
        );
        assert_eq!(turn.words, Some(true));
        // Once only.
        assert_eq!(lines.read("run-line-1", read), None);
    }

    /// A sound nobody could read a word in says so at its pause, and only of what came before it.
    #[test]
    fn a_line_with_no_word_by_its_pause_says_so() {
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        assert_eq!(lines.wordless(1_000_000), None);
        assert_eq!(lines.pauses(true, 1_900_000).unwrap().words, None);
        assert_eq!(lines.wordless(1_800_000), None, "an earlier pause");
        let turn = lines.wordless(1_900_000).unwrap();
        turn.check().unwrap();
        assert_eq!((turn.state, turn.words), (TurnState::Pausing, Some(false)));
        assert_eq!(lines.turn(), Some(turn));
        assert_eq!(lines.pauses(false, 2_300_000).unwrap().words, None);
        // A word that may still change, said once. Read again up to a pause, there was none.
        let turn = lines.worded().unwrap();
        turn.check().unwrap();
        assert_eq!((turn.state, turn.words), (TurnState::Resumed, Some(true)));
        assert_eq!(lines.worded(), None);
        assert_eq!(lines.pauses(true, 2_500_000).unwrap().words, Some(true));
        assert_eq!(lines.wordless(2_500_000).unwrap().words, Some(false));
        assert_eq!(lines.pauses(false, 2_700_000).unwrap().words, None);
        lines.grew("Stop.").unwrap();
        assert_eq!(lines.turn().unwrap().words, Some(true));
        assert_eq!(lines.ended(3_000_000, 3_400_000).unwrap().words, None);
    }

    /// A chair scrapes, and its pieces have a word of it that the line won't have. Once that is known it has no words, until
    /// one more is heard than those.
    #[test]
    fn words_that_only_the_pieces_have_are_none() {
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.grew("Sure.").unwrap();
        assert_eq!(lines.no_word_after_all(1_000_000), None, "no pause");
        assert_eq!(lines.pauses(true, 1_900_000).unwrap().words, Some(true));
        assert_eq!(lines.no_word_after_all(1_800_000), None, "an earlier pause");
        let turn = lines.no_word_after_all(1_900_000).unwrap();
        turn.check().unwrap();
        assert_eq!((turn.state, turn.words), (TurnState::Pausing, Some(false)));
        assert_eq!(lines.turn(), Some(turn));
        assert_eq!(lines.no_word_after_all(1_900_000), None, "said once");
        // It goes on: whether what comes now has any isn't known, and what it had before is none.
        assert_eq!(lines.pauses(false, 2_300_000).unwrap().words, None);
        assert_eq!(lines.worded().unwrap().words, Some(true));
        assert_eq!(lines.pauses(true, 2_500_000).unwrap().words, Some(true));
        assert!(lines.no_word_after_all(2_500_000).is_some());
        lines.pauses(false, 2_600_000).unwrap();
        lines.grew("Sure. Stop that.").unwrap();
        assert_eq!(lines.turn().unwrap().words, Some(true));
        // Called, it has the words of its whole reading.
        lines.pauses(true, 2_900_000).unwrap();
        assert!(lines.no_word_after_all(2_900_000).is_some());
        assert_eq!(lines.called().unwrap().words, Some(true));
        assert_eq!(
            (lines.turn().unwrap().words, lines.called()),
            (Some(true), None)
        );
        lines.ended(3_000_000, 3_400_000).unwrap();
        let (line, turn) = lines.read("run-line-1", Read::Nothing).unwrap();
        assert_eq!((line.words, turn.words), (None, Some(false)));
    }

    #[test]
    fn words_settled_after_it_is_known_that_there_are_none() {
        for settled in ["paused", "grew"] {
            let mut lines = Lines::new("run".into());
            lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
            lines.worded().unwrap();
            lines.pauses(true, 1_900_000).unwrap();
            lines.no_word_after_all(1_900_000).unwrap();
            if settled == "paused" {
                lines.paused(1_900_000, "Sure.").unwrap();
            } else {
                lines.grew("Sure.").unwrap();
            }
            assert_eq!(lines.turn().unwrap().words, Some(false), "{settled}");
            assert_eq!(
                lines.worded(),
                None,
                "{settled}: a word of theirs that may still change"
            );
            lines.pauses(false, 2_000_000).unwrap();
            lines.grew("Sure. Stop.").unwrap();
            assert_eq!(
                lines.turn().unwrap().words,
                Some(true),
                "{settled}: a new one"
            );
            lines.pauses(true, 2_900_000).unwrap();
            lines.no_word_after_all(2_900_000).unwrap();
            assert_eq!(
                lines.called().unwrap().words,
                Some(true),
                "{settled}: called"
            );
        }
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.worded().unwrap();
        lines.pauses(true, 1_900_000).unwrap();
        lines.no_word_after_all(1_900_000).unwrap();
        assert_eq!(
            lines.called().unwrap().words,
            None,
            "called, before any word was settled"
        );
    }

    #[test]
    fn a_later_line_waits_for_no_earlier_one() {
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.ended(2_000_000, 2_400_000);
        lines.began(3_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.ended(4_000_000, 4_400_000);
        let second = lines.read("run-line-2", Read::Words("Stop.".into()));
        assert_eq!(checked(second.unwrap()).0.words.as_deref(), Some("Stop."));
        let first = lines.read("run-line-1", Read::Words("Play it.".into()));
        assert_eq!(checked(first.unwrap()).0.words.as_deref(), Some("Play it."));
    }

    #[test]
    fn no_words_and_words_nobody_could_read_are_two_things() {
        for (read, unknown) in [
            (Read::Nothing, false),
            (Read::Words(" ".into()), false),
            (Read::Failed, true),
            (Read::Early(" ".into()), false),
        ] {
            let mut lines = Lines::new("run".into());
            lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
            lines.grew("Hey");
            lines.ended(2_000_000, 2_400_000);
            let (line, turn) = checked(lines.read("run-line-1", read).unwrap());
            assert_eq!((line.words, line.words_unknown), (None, unknown));
            assert_eq!(turn.words, Some(false));
        }
    }

    #[test]
    fn a_shut_microphone_ends_every_line_and_tells_none_of_its_words() {
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.ended(2_000_000, 2_400_000);
        lines.began(3_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.grew("My secret");
        let told = lines.shut(3_500_000);
        assert_eq!(told.len(), 2);
        for told in told {
            let (line, turn) = checked(told);
            assert!(line.r#final && line.words.is_none());
            assert_eq!(turn.state, TurnState::Ended);
        }
        // A reading that comes later finds nothing to tell.
        let late = Read::Words("My secret".into());
        assert_eq!(lines.read("run-line-2", late), None);
        assert_eq!(lines.shut(4_000_000), []);
    }

    #[test]
    fn more_words_than_a_message_holds_are_cut_between_two_letters() {
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.ended(2_000_000, 2_400_000);
        let long = "đèn ".repeat(1_000);
        let (line, _) = checked(lines.read("run-line-1", Read::Words(long)).unwrap());
        assert!(line.words.unwrap().len() > HearingLine::WORDS_MOST - 4);
    }

    /// A motor began the line, and then a person spoke into it: "5 of 100" was said of the motor alone.
    #[test]
    fn how_sure_they_are_is_said_of_the_pause_it_was_asked_at_alone() {
        let mut lines = Lines::new("run".into());
        lines.began(1_000_000, None, HeardBy::Nova, OpenedBy::Person, false);
        lines.pauses(true, 1_900_000);
        lines.sure("run-line-1", 1_900_000, 5);
        let paused = lines.paused(1_900_000, "Okay.").unwrap();
        paused.check().unwrap();
        assert_eq!(paused.person_sure, Some(5));
        lines.pauses(false, 2_300_000);
        // Late, as is the next: they speak.
        lines.sure("run-line-1", 1_900_000, 5);
        lines.pauses(true, 3_000_000);
        lines.sure("run-line-1", 1_900_000, 5);
        let paused = lines.paused(3_000_000, "Okay. What time is it?").unwrap();
        assert_eq!(paused.person_sure, None);
        lines.ended(3_000_000, 4_000_000);
        lines.sure("run-line-1", 1_900_000, 5);
        lines.sure("another", 3_000_000, 5);
        lines.sure("run-line-1", 3_000_000, 99);
        let read = Read::Words("Okay. What time is it?".into());
        let (line, _) = checked(lines.read("run-line-1", read).unwrap());
        assert_eq!(line.person_sure, Some(99));
    }
}
