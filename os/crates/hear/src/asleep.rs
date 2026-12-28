//! A sleeping lamp whose ears its name has opened (`gate/senses`, `like_its_name`). Whether anybody asked it for anything isn't known yet.
//! What was said until then comes from `pai-name`, which alone hears it asleep, and goes before what the microphone gives from there on.
//! Until a line was for the lamp, only the room's own reader hears it, a server of ours, and none of others: what it hears leaves the lamp
//! all the same, and that is why nothing less than a name nearly heard opens the ears. What was said is told only where its name is written.
use crate::{
    ear::{NAME, log},
    line::Read,
    reading::Told,
    turn::BLOCK,
};
use pai_bus::{Bus, Message, Writer, service::Server};
use pai_msgs::{HearingHeard, HearingItsName, NameHeard, address::has_name};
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ByItself {
    /// It is being read.
    Read,
    /// Whether the lamp's name is written in it.
    Known(bool),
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
        let surer = self.name.is_none_or(|(was, _)| name.score >= was.score);
        if surer || !self.opened_by_it {
            self.name = Some((name, sent_us));
        }
    }

    /// The piece up to the name is read by itself from now on; `hearing` is the name's first sign.
    pub fn reads_its_name(&mut self, hearing: u64) {
        self.its_name = Some((hearing, ByItself::Read));
    }

    /// Whether the lamp's name is written in the piece up to `hearing`. Of an earlier one nobody asks any more.
    pub fn its_name_read(&mut self, hearing: u64, written: bool) {
        if let Some((of, by_itself)) = &mut self.its_name
            && *of == hearing
        {
            *by_itself = ByItself::Known(written);
        }
    }

    /// When the name's first sign was that opened the ears.
    pub fn its_name_us(&self) -> Option<u64> {
        self.its_name.map(|(hearing, _)| hearing)
    }

    /// Whether `line` is over and had words, and the lamp's name wasn't among them. It is told so, without them: a line with no word at all
    /// behind a sure name is "Lamp?", and wakes it.
    pub fn had_others(&self, line: &str) -> bool {
        self.without.iter().any(|known| known == line)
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
        let (Read::Words(words) | Read::Early(words)) = read else {
            return false;
        };
        if !self.stays_here() || self.has_it(line, with_it, Some(words)) {
            return false;
        }
        let is_read = self
            .its_name
            .is_some_and(|(_, by_itself)| by_itself == ByItself::Read);
        let behind = |(_, name_us): &(String, u64)| *name_us < start_us;
        with_it && is_read || self.unjudged.iter().any(behind)
    }

    fn has_it(&self, line: &str, with_it: bool, words: Option<&str>) -> bool {
        let written = self
            .its_name
            .is_some_and(|(_, by_itself)| by_itself == ByItself::Known(true));
        self.named.iter().any(|known| known == line)
            || with_it && written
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
            | Told::Broke(_) => None,
        };
        if self.has_it(line, with_it, words.map(String::as_str)) {
            if !self.named.iter().any(|known| known == line) {
                self.named.push(line.to_owned());
                self.unjudged.push((line.to_owned(), start_us));
            }
            return Some(told);
        }
        match told {
            // They may go on, and say it: that there is no word so far isn't known.
            Told::Paused(since_us, Read::Words(_) | Read::Early(_), _) => {
                Some(Told::Paused(since_us, Read::Failed, None))
            }
            Told::Read(Read::Words(_) | Read::Early(_), _) => {
                self.without.push(line.to_owned());
                Some(Told::Read(Read::Nothing, None))
            }
            Told::Whole(Read::Words(_) | Read::Early(_), _) => {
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
                        said(&error);
                    }
                }
                Ok(None) => break,
                // Of one caller: the next look takes the next.
                Err(error) => break said(&error),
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

fn said(error: &io::Error) {
    log(&format!("{}: {error}", HearingItsName::SERVICE));
}
