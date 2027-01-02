//! A sleeping lamp whose ears its name has opened (`gate/senses`, `like_its_name`). Whether anybody asked it for anything isn't known yet.
//! What was said until then comes from `pai-name`, which alone hears it asleep, and goes before what the microphone gives from there on.
//! Until a line was for the lamp, only the room's own reader hears it, a server of ours, and none of others: what it hears leaves the lamp
//! all the same, and that is why no sound less like its name than `NameHeard::OPENS_EARS` opens the ears. What was said is
//! told only where its name is written.
use crate::{
    ear::{NAME, log},
    line::Read,
    reading::Told,
    turn::BLOCK,
};
use pai_bus::{Bus, Message, Writer, service::Server};
use pai_msgs::{
    HearingHeard, HearingItsName, NameHeard,
    address::{GREETINGS, has_name},
};
use std::{
    io,
    time::{Duration, Instant},
};

/// What was heard of a sleeping lamp's sound, and until when.
pub struct Slept {
    /// The hearing that opened the ears, by its first sign.
    pub hearing: u64,
    pub until_us: u64,
    pub sound: Vec<i16>,
}

impl Slept {
    /// How far the piece that is read for the name alone goes behind where the name was surest: the rest of the name, and no more. Not from
    /// its first sign: of "Hello? Hey, Lamp" that is often the "Hello?". So it was counted: "Lamp" is written in it or in the whole line for
    /// 130 of 143 calls, and for none of 31 sounds of a television (hear-m2 on #13080, 29 Dec).
    pub const NAME_ENDS_US: u64 = 150_000;

    /// What was said up to the name, surest at `name_us`.
    pub fn up_to_the_name(&self, name_us: u64) -> &[i16] {
        let behind_us = (self.until_us).saturating_sub(name_us + Self::NAME_ENDS_US);
        let behind = usize::try_from(behind_us * 16 / 1_000).unwrap_or(usize::MAX);
        &self.sound[..self.sound.len().saturating_sub(behind)]
    }
}

/// The name that opened the ears, by the piece up to it read by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ByItself {
    /// It is being read.
    Read,
    /// What is written in it with the lamp's name; none without that.
    Known(Option<String>),
    /// Nobody knows: the reader didn't answer in time, or the piece never came.
    NotKnown,
}

pub struct Asleep {
    asks: Server,
    /// Since when the ears are open and what came before is waited for, and the sound that came since.
    waits: Option<(Instant, Vec<Message>)>,
    /// The hearing of something like its name that opened the ears, or a surer one since, and when it was told: it is of a line that
    /// begins only with that sound.
    pub name: Option<(NameHeard, u64)>,
    /// `like_its_name` stands.
    opened_by_it: bool,
    /// A line since then was for the lamp.
    spoken_to: bool,
    /// The hearing that opened the ears, by its first sign, and what the reader makes of it by itself.
    its_name: Option<(u64, ByItself)>,
    /// For the journal, of the piece up to the name: when its sound began and how long it was, and once it is read, how many
    /// words it had and whether a greeting opened it.
    piece_sound: Option<(u64, u64)>,
    piece_words: Option<(usize, bool)>,
    /// The same of each line at the name that its words weren't told of.
    measured: Vec<(String, String)>,
    /// The lines since then that its name is written in, or in the piece up to the name they were heard with.
    named: Vec<String>,
    /// Those that are over and had words, and its name wasn't among them.
    without: Vec<String>,
    /// Those of them of which nobody has said for good whom they were for, with when each began.
    unjudged: Vec<(String, u64)>,
}

impl Asleep {
    pub fn bind(bus: &Bus) -> io::Result<Self> {
        let allowed: &[Writer] = HearingItsName::CALLERS;
        let (name, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        Ok(Self::new(Server::bind_private(
            bus, name, of, NAME, allowed,
        )?))
    }

    pub fn new(asks: Server) -> Self {
        Self {
            asks,
            waits: None,
            name: None,
            opened_by_it: false,
            spoken_to: false,
            its_name: None,
            piece_sound: None,
            piece_words: None,
            measured: Vec::new(),
            named: Vec::new(),
            without: Vec::new(),
            unjudged: Vec::new(),
        }
    }

    /// Whether `like_its_name` stands now. True as the ears have just opened by it.
    pub fn opened(&mut self, by_it: bool) -> bool {
        let was = std::mem::replace(&mut self.opened_by_it, by_it);
        let just = by_it && !was;
        if !by_it {
            self.waits = None;
        }
        self.spoken_to &= by_it;
        if just {
            self.its_name = None;
            (self.piece_sound, self.piece_words) = (None, None);
            self.measured.clear();
            self.named.clear();
            self.without.clear();
            self.unjudged.clear();
            self.waits = Some((Instant::now(), Vec::new()));
        }
        just
    }

    /// Whether what is heard now stays with the room's own reader.
    pub fn stays_here(&self) -> bool {
        self.opened_by_it && !self.spoken_to
    }

    /// Something like its name was heard. While its ears are open by one, a weaker one behind it takes nothing back: "Hey Lamp, how bright
    /// is the lamp?"
    pub fn heard(&mut self, name: NameHeard, sent_us: u64) {
        // Its last word was that it was no call: what was said of this hearing before is struck out.
        if name.score == 0.0 {
            self.name = (self.name).filter(|(was, _)| was.hearing != name.hearing);
            return;
        }
        let surer = self.name.is_none_or(|(was, _)| name.score >= was.score);
        if surer || !self.opened_by_it {
            self.name = Some((name, sent_us));
        }
    }

    /// The piece up to the name is read by itself from now on; `hearing` is the name's first sign. The piece is `samples` of
    /// sound, up to `until_us`.
    pub fn reads_its_name(&mut self, hearing: u64, samples: usize, until_us: u64) {
        self.its_name = Some((hearing, ByItself::Read));
        let lasts_us = samples as u64 * 1_000 / 16;
        self.piece_sound = Some((until_us.saturating_sub(lasts_us), lasts_us));
        self.piece_words = None;
    }

    /// What the reader made of the piece up to `hearing`. Of an earlier one nobody asks any more.
    pub fn its_name_read(&mut self, hearing: u64, read: Read) {
        if let Some((of, by_itself)) = &mut self.its_name
            && *of == hearing
        {
            self.piece_words = match &read {
                Read::Words(words) => Some(counted(words)),
                Read::Nothing => Some((0, false)),
                Read::Early(_) | Read::Failed => None,
            };
            *by_itself = match read {
                Read::Words(words) => ByItself::Known(Some(words).filter(|words| has_name(words))),
                Read::Nothing => ByItself::Known(None),
                Read::Early(_) | Read::Failed => ByItself::NotKnown,
            };
        }
    }

    /// What was said before the ears opened didn't come, and with it the piece up to the name. So the line begins behind the name, and it is of
    /// the one that has begun by when it was told.
    pub fn its_name_never_came(&mut self) {
        self.its_name = self.name.map(|(_, sent_us)| (sent_us, ByItself::NotKnown));
    }

    /// When the name's first sign was that opened the ears.
    pub fn its_name_us(&self) -> Option<u64> {
        self.its_name.as_ref().map(|(hearing, _)| *hearing)
    }

    /// Whether `line` is over and had words, and the lamp's name wasn't among them. It is told so, without them: a line with no word at all
    /// behind a sure name is "Lamp?", and wakes it.
    pub fn had_others(&self, line: &str) -> bool {
        self.without.iter().any(|known| known == line)
    }

    /// What the journal says of a line at the name that nobody is given the words of, and of the piece up to the name: lengths,
    /// counts, and whether a greeting opens them. Never a word. None for every other line.
    pub fn at_its_name(&self, line: &str) -> Option<(u64, &str)> {
        let (_, of) = self.measured.iter().find(|(known, _)| known == line)?;
        Some((self.its_name_us()?, of))
    }

    fn measures(&mut self, line: &str, read: &Read) {
        let of_line = match read {
            Read::Words(words) | Read::Early(words) => said(Some(counted(words))),
            Read::Nothing => said(Some((0, false))),
            Read::Failed => said(None),
        };
        let piece = match (self.its_name_us(), self.piece_sound) {
            (Some(name_us), Some((began_us, lasts_us))) => format!(
                "piece {}, {}",
                sounded(name_us, began_us, lasts_us),
                said(self.piece_words)
            ),
            _ => "piece never came".to_owned(),
        };
        self.measured.retain(|(known, _)| known != line);
        self.measured
            .push((line.to_owned(), format!("{of_line}; {piece}")));
    }

    /// A line was for the lamp: it is awake, and that line is read as any.
    pub fn spoken_to(&mut self) {
        self.spoken_to = self.opened_by_it;
    }

    /// Whom `line` was for is known for good.
    pub fn judged(&mut self, line: &str) {
        self.unjudged.retain(|(known, _)| known != line);
    }

    /// Whether `told` ends a line that hasn't got its name yet, and something is still to come that decides whether it is told. `with_it`: the
    /// name that opened the ears was heard in it, and the piece up to that is still being read. Or it began at `start_us` behind a line that
    /// has the name and is still to be judged: "Hey Lamp", and a breath later what they want. If that one was for the lamp it is awake, and
    /// this one is told as any.
    pub fn waits(&self, line: &str, with_it: bool, start_us: u64, told: &Told) -> bool {
        let (Told::Read(read, _) | Told::Whole(read, _)) = told else {
            return false;
        };
        let words = match read {
            Read::Words(words) | Read::Early(words) => Some(words.as_str()),
            Read::Nothing | Read::Failed => None,
        };
        if !self.stays_here() || self.has_it(line, with_it, words) {
            return false;
        }
        // Also without a word: a bare "Hey Lamp." is over so soon that the piece can have it where the line hasn't.
        let is_read = matches!(self.its_name, Some((_, ByItself::Read)));
        let behind = |(_, name_us): &(String, u64)| *name_us < start_us;
        with_it && is_read || words.is_some() && self.unjudged.iter().any(behind)
    }

    /// The words of the piece up to the name, if it is in this line and the name is written there.
    fn piece(&self, with_it: bool) -> Option<&String> {
        match &self.its_name {
            Some((_, ByItself::Known(words))) if with_it => words.as_ref(),
            _ => None,
        }
    }

    fn has_it(&self, line: &str, with_it: bool, words: Option<&str>) -> bool {
        self.named.iter().any(|known| known == line)
            || self.piece(with_it).is_some()
            || words.is_some_and(has_name)
    }

    /// What a reading of `line` tells, as far as it may go on from here. **Whoever sent the lamp to sleep was told that it listens for its
    /// name alone.** So until its name was in it no word of a line is told to anybody: the judge asks a model with the words, and the memory
    /// keeps them (the PM on #13038, 28 Dec). Such a line is over as one without words. Each line for itself: while one with its name is
    /// being judged, others go on talking. **The name has to be written:** in the line, or in the piece up to it (`with_it`: that name was heard
    /// in this line). The sound alone isn't enough: a television had 15 sure ones in an hour, and none was its name (#13080, 29 Dec).
    pub fn may_tell(
        &mut self,
        line: &str,
        with_it: bool,
        start_us: u64,
        told: Told,
    ) -> Option<Told> {
        if !self.stays_here() {
            return Some(told);
        }
        let words = match &told {
            Told::Grew(words) | Told::InOne(_, words, _) | Told::Better(_, words, _) => Some(words),
            Told::Paused(_, read, _) | Told::Read(read, _) | Told::Whole(read, _) => match read {
                Read::Words(words) | Read::Early(words) => Some(words),
                Read::Nothing | Read::Failed => None,
            },
            Told::Word
            | Told::NoWord(_)
            | Told::SinceName(_)
            | Told::NotFollowed
            | Told::Sure(..)
            | Told::Broke(_) => None,
        };
        if self.has_it(line, with_it, words.map(String::as_str)) {
            if !self.named.iter().any(|known| known == line) {
                self.named.push(line.to_owned());
                self.unjudged.push((line.to_owned(), start_us));
            }
            // What the piece has was said in this line. Where nobody has more of it, those are its words: "Hey Lamp." They are the
            // room's own reader's, so the line is read again once it was for the lamp: they may have said more behind the name.
            let whole = |read: &Read| matches!(read, Read::Words(_));
            let unnamed = !words.is_some_and(|words| has_name(words));
            return Some(match (told, self.piece(with_it)) {
                (Told::Read(read, _) | Told::Whole(read, _), Some(piece))
                    if unnamed && !whole(&read) =>
                {
                    Told::Read(Read::Words(piece.clone()), None)
                }
                (told, _) => told,
            });
        }
        if with_it && let Told::Read(read, _) | Told::Whole(read, _) = &told {
            self.measures(line, read);
        }
        // Half of a line, or a piece that nobody has read: that the name isn't there isn't known, and so it is told.
        let not_known = with_it && matches!(self.its_name, Some((_, ByItself::NotKnown)));
        match told {
            Told::Read(Read::Early(_), _) => Some(Told::Read(Read::Failed, None)),
            // Kept from the better reader, it was read by the room's own alone: that one hasn't had it, and does once it was for the lamp.
            Told::Whole(Read::Early(_) | Read::Failed, _) => Some(Told::Read(Read::Failed, None)),
            Told::Read(Read::Words(_), _) if not_known => Some(Told::Read(Read::Failed, None)),
            Told::Whole(Read::Words(_), _) if not_known => Some(Told::Read(Read::Failed, None)),
            // They may go on, and say it: that there is no word so far isn't known.
            Told::Paused(since_us, Read::Words(_) | Read::Early(_), _) => {
                Some(Told::Paused(since_us, Read::Failed, None))
            }
            Told::Read(Read::Words(_), _) => {
                self.without.push(line.to_owned());
                Some(Told::Read(Read::Nothing, None))
            }
            Told::Whole(Read::Words(_), _) => {
                self.without.push(line.to_owned());
                Some(Told::Whole(Read::Nothing, None))
            }
            Told::Word
            | Told::Grew(_)
            | Told::InOne(..)
            | Told::Better(..)
            | Told::SinceName(_) => None,
            Told::Paused(..)
            | Told::Read(..)
            | Told::Whole(..)
            | Told::NoWord(_)
            | Told::NotFollowed
            | Told::Sure(..)
            | Told::Broke(_) => Some(told),
        }
    }

    /// `message` of the microphone's sound, unless what was said before it is still to come.
    pub fn after_it(&mut self, message: Message) -> Option<Message> {
        match &mut self.waits {
            Some((_, since)) => {
                since.push(message);
                None
            }
            None => Some(message),
        }
    }

    /// What was said before, and the sound since: once the first is here, or nobody gives it for as long as an ear that says nothing
    /// counts as one that is there.
    pub fn look(&mut self) -> Option<(Option<Slept>, Vec<Message>)> {
        let mut slept = None;
        loop {
            match self.asks.recv(Duration::ZERO) {
                Ok(Some(mut request)) => {
                    let asked = serde_json::from_value::<HearingItsName>(request.body.clone());
                    let sound = request.attachment(pai_bus::attach::MOST_BYTES);
                    let answer = match (self.waits.is_some(), asked, sound) {
                        (false, ..) => Err("shut".to_owned()),
                        (true, Ok(asked), Ok(Some(sound)))
                            if asked.hearing != 0
                                && sound.len() >= 2 * BLOCK
                                && sound.len().is_multiple_of(2) =>
                        {
                            let pairs = sound.as_chunks::<2>().0.iter();
                            slept = Some(Slept {
                                hearing: asked.hearing,
                                until_us: asked.until_us,
                                sound: pairs.map(|pair| i16::from_le_bytes(*pair)).collect(),
                            });
                            Ok(serde_json::json!({}))
                        }
                        _ => Err("invalid".to_owned()),
                    };
                    if let Err(error) = self.asks.reply(request, answer) {
                        failed_with(&error);
                    }
                }
                Ok(None) => break,
                // Of one caller: the next look takes the next.
                Err(error) => break failed_with(&error),
            }
        }
        let late =
            |(since, _): &mut (Instant, Vec<Message>)| since.elapsed() >= HearingHeard::LASTS;
        let (_, since) = self.waits.take_if(|waits| slept.is_some() || late(waits))?;
        if slept.is_none() {
            log("asleep: what was said before its ears opened didn't come");
        }
        Some((slept, since))
    }
}

/// How many words, and whether a greeting opens them.
fn counted(words: &str) -> (usize, bool) {
    let mut words = words
        .split_whitespace()
        .map(|word| word.trim_matches(|one: char| !one.is_alphanumeric()));
    let greets = words
        .clone()
        .next()
        .is_some_and(|first| GREETINGS.iter().any(|one| first.eq_ignore_ascii_case(one)));
    (words.by_ref().count(), greets)
}

fn said(words: Option<(usize, bool)>) -> String {
    words.map_or_else(
        || "not read in time".to_owned(),
        |(many, greets)| {
            let greets = if greets { "yes" } else { "no" };
            format!("{many} words, greeting {greets}, read in time")
        },
    )
}

/// How long a sound is, and where it begins by the name's first sign.
pub fn sounded(name_us: u64, began_us: u64, lasts_us: u64) -> String {
    let (by, side) = match name_us.checked_sub(began_us) {
        Some(before) => (before, "before"),
        None => (began_us - name_us, "after"),
    };
    format!(
        "{:.2} s from {} ms {side} the name",
        lasts_us as f64 / 1e6,
        by / 1_000
    )
}

fn failed_with(error: &io::Error) {
    log(&format!("{}: {error}", HearingItsName::SERVICE));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the journal may say of words: how many, whether a greeting opens them, and never one of them.
    #[test]
    fn of_words_only_how_many_and_whether_they_greet() {
        assert_eq!(
            said(Some(counted("Hey, Taylor, lights."))),
            "3 words, greeting yes, read in time"
        );
        assert_eq!(
            said(Some(counted("Put it on."))),
            "3 words, greeting no, read in time"
        );
        assert_eq!(said(None), "not read in time");
        assert_eq!(
            sounded(2_000_000, 1_650_000, 2_100_000),
            "2.10 s from 350 ms before the name"
        );
        assert_eq!(
            sounded(2_000_000, 2_250_000, 900_000),
            "0.90 s from 250 ms after the name"
        );
    }

    /// A sleeping lamp whose ears a name opened, and what is known of the piece up to it.
    fn opened(piece: ByItself) -> Asleep {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("hear-asleep-{}-{made}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let (name, of) = (HearingItsName::SERVICE, HearingItsName::TYPE);
        let caller = pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-name.service".into()),
        };
        let allowed = &[Writer::new("pai-name.service", "root")];
        let asks = Server::bind_private_for_test(&bus, name, of, NAME, allowed, caller).unwrap();
        // Nobody asks here: its socket isn't needed any more.
        let _ = std::fs::remove_dir_all(&root);
        let mut asleep = Asleep::new(asks);
        asleep.opened(true);
        asleep.its_name = Some((1, piece));
        asleep
    }

    /// A hearing whose last word is 0 was no call: what was said of itself is struck out, and nothing of another.
    #[test]
    fn a_hearing_that_was_turned_down_is_struck_out_and_no_other() {
        let mut asleep = opened(ByItself::Read);
        let mut told = |hearing, score| {
            let name = NameHeard {
                hearing,
                score,
                ago_ms: 0,
                rising: false,
                greeted: None,
            };
            asleep.heard(name, hearing);
            asleep.name.map(|(name, _)| name.hearing)
        };
        assert_eq!(told(1, 0.7), Some(1));
        assert_eq!(told(2, 0.0), Some(1));
        assert_eq!(told(1, 0.0), None);
        assert_eq!(told(3, 0.95), Some(3));
    }

    /// How a line ends, by what its reader made of it and what is known of the piece up to the name. Only where both are known to have no name
    /// is it told that there were other words. What nobody knows is told as not known, and the piece's words are the line's where that one
    /// has none of its own, or half of them.
    #[test]
    fn a_line_ends_by_what_is_known_of_it_and_of_the_piece_up_to_the_name() {
        let words = |text: &str| Read::Words(text.to_owned());
        let half = || Read::Early("Hey".to_owned());
        let call = || ByItself::Known(Some("Hey Lamp.".to_owned()));
        let none = || ByItself::Known(None);
        for (read, piece, told, others) in [
            (words("Hey man."), none(), Read::Nothing, true),
            (words("Hey man."), call(), words("Hey man."), false),
            (words("Hey man."), ByItself::NotKnown, Read::Failed, false),
            (
                words("Hey Lamp, hi."),
                none(),
                words("Hey Lamp, hi."),
                false,
            ),
            (half(), none(), Read::Failed, false),
            (half(), call(), words("Hey Lamp."), false),
            (Read::Nothing, none(), Read::Nothing, false),
            (Read::Nothing, call(), words("Hey Lamp."), false),
            (Read::Failed, call(), words("Hey Lamp."), false),
            (Read::Failed, none(), Read::Failed, false),
        ] {
            let mut asleep = opened(piece.clone());
            let end = Told::Read(read.clone(), None);
            assert!(!asleep.waits("l-1", true, 5, &end), "{read:?} {piece:?}");
            let end = asleep.may_tell("l-1", true, 5, end);
            assert_eq!(end, Some(Told::Read(told, None)), "{read:?} {piece:?}");
            assert_eq!(asleep.had_others("l-1"), others, "{read:?} {piece:?}");
        }
        // Kept from the better reader, it hasn't had it: with the piece's words the line counts as the room's own reader's.
        let end = Told::Whole(Read::Failed, None);
        let end = opened(call()).may_tell("l-1", true, 5, end);
        assert_eq!(end, Some(Told::Read(words("Hey Lamp."), None)));
        // The same where nobody has the name: what was said isn't known, and the better reader hasn't had it.
        let end = Told::Whole(Read::Failed, None);
        let end = opened(none()).may_tell("l-1", true, 5, end);
        assert_eq!(end, Some(Told::Read(Read::Failed, None)));
        // While the piece is being read its line isn't over, with words or without; another one goes on without it.
        let asleep = opened(ByItself::Read);
        for read in [words("Hey man."), half(), Read::Nothing, Read::Failed] {
            let end = Told::Read(read, None);
            assert!(asleep.waits("l-1", true, 5, &end), "{end:?}");
            assert!(!asleep.waits("l-2", false, 5, &end), "{end:?}");
        }
    }
}
