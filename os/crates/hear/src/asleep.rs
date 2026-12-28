//! A sleeping lamp whose ears its name has opened (`gate/senses`, `like_its_name`). Whether anybody asked it for anything isn't known yet.
//! What was said until then comes from `pai-name`, which alone hears it asleep, and goes before what the microphone gives from there on.
//! Until a line was for the lamp, only the room's own reader hears it, a server of ours, and none of others: what it hears leaves the lamp
//! all the same, and that is why nothing less than a sure name opens the ears.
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
    pub until_us: u64,
    pub sound: Vec<i16>,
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
    /// When its name was surely heard, that opened the ears and since: each since its first sign.
    sure_us: Vec<u64>,
    /// The lines since then that its name was in: surely heard, or written by the room's own reader.
    named: Vec<String>,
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
            sure_us: Vec::new(),
            named: Vec::new(),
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
            self.named.clear();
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
        if !self.opened_by_it {
            self.sure_us.clear();
        }
        let first_us = name.first_us(sent_us);
        if name.score >= NameHeard::ITS_NAME && self.sure_us.last() != Some(&first_us) {
            self.sure_us.push(first_us);
        }
    }

    /// A line was for the lamp: it is awake, and that line is read as any.
    pub fn spoken_to(&mut self) {
        self.spoken_to = self.opened_by_it;
    }

    /// Whom `line` was for is known for good.
    pub fn judged(&mut self, line: &str) {
        self.unjudged.retain(|(known, _)| known != line);
    }

    /// Whether a line with its name in it is still to be judged.
    pub fn awaits_a_verdict(&self) -> bool {
        self.stays_here() && !self.unjudged.is_empty()
    }

    /// Whether `told` ends a line that hasn't got its name, begun at `start_us` behind one that has and is still to be judged: "Hey Lamp",
    /// and a breath later what they want. If that one was for the lamp it is awake, and this one is told as any; until then it isn't over.
    pub fn waits(&self, line: &str, sure: bool, start_us: u64, told: &Told) -> bool {
        let (Told::Read(read, _) | Told::Whole(read, _)) = told else {
            return false;
        };
        let (Read::Words(words) | Read::Early(words)) = read else {
            return false;
        };
        let has_it = sure || has_name(words) || self.named.iter().any(|known| known == line);
        let behind = |(_, name_us): &(String, u64)| *name_us < start_us;
        self.stays_here() && !has_it && self.unjudged.iter().any(behind)
    }

    /// When its name was surely heard, each since its first sign.
    pub fn sure_us(&self) -> &[u64] {
        &self.sure_us
    }

    /// What a reading of `line` tells, as far as it may go on from here. **Whoever sent the lamp to sleep was told that it listens for its
    /// name alone.** So until its name was in it no word of a line is told to anybody: the judge asks a model with the words, and the memory
    /// keeps them (the PM on #13038, 28 Dec). Such a line is over as one without words. Each line for itself: while one with its name is
    /// being judged, others go on talking. `sure`: its name was surely heard in this one.
    pub fn may_tell(&mut self, line: &str, sure: bool, start_us: u64, told: Told) -> Option<Told> {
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
        let named = self.named.iter().any(|known| known == line);
        if named || sure || words.is_some_and(|words| has_name(words)) {
            if !named {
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
            Told::Read(Read::Words(_) | Read::Early(_), _) => Some(Told::Read(Read::Nothing, None)),
            Told::Whole(Read::Words(_) | Read::Early(_), _) => {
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
