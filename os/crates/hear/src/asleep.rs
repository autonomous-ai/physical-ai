//! A sleeping lamp whose ears something like its name has opened (`gate/senses`, `like_its_name`). Nobody has asked it for anything yet.
//! What was said until then comes from `pai-name`, which alone hears it asleep, and goes before what the microphone gives from there on.
//! Until a line was for the lamp, only the room's own reader hears it: no sound of it leaves for a reader outside.
use crate::{
    ear::{NAME, log},
    turn::BLOCK,
};
use pai_bus::{Bus, Message, Writer, service::Server};
use pai_msgs::{HearingHeard, HearingItsName, NameHeard};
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
    /// The newest hearing of something like its name, and when it was told: it is of a line that begins only with that sound.
    pub name: Option<(NameHeard, u64)>,
    /// `like_its_name` stands.
    opened_by_it: bool,
    /// A line since then was for the lamp.
    spoken_to: bool,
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
        }
    }

    /// Whether `like_its_name` stands now. True as the ears have just opened by it.
    pub fn opened(&mut self, by_it: bool) -> bool {
        let just = by_it && !std::mem::replace(&mut self.opened_by_it, by_it);
        if !by_it {
            self.waits = None;
        }
        self.spoken_to &= by_it;
        if just {
            self.waits = Some((Instant::now(), Vec::new()));
        }
        just
    }

    /// Whether what is heard now stays with the room's own reader.
    pub fn stays_here(&self) -> bool {
        self.opened_by_it && !self.spoken_to
    }

    /// A line was for the lamp: it is awake, and that line is read as any.
    pub fn spoken_to(&mut self) {
        self.spoken_to = self.opened_by_it;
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
