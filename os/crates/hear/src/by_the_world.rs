//! The owner's language by what the lamp knows (the part `me` of the world, contract 0.593), beside `setup/language` for one build: that one still
//! decides, and the journal says what the world says, how soon, and whether it is the same. The product owner on 31 December: one source of truth for
//! all programs (#13331, 8250042919); the PM: the new way runs beside the old one before the old one goes.
//!
//! **Not known is not "none chosen".** While nobody says how the world stands, or there is no language in it, what was known goes on: read as "none", a
//! home that speaks Vietnamese would get the English reader back because a program began anew.
use crate::ear::{NAME, log};
use pai_bus::service::{Client, call_id};
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{
    PartsHeld, SetupLanguage, WorldAnswer, WorldAsk, WorldMe, WorldPart, WorldParts, WorldState,
};
use serde::Deserialize;
use std::{
    io,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

/// Under which it reads the world here: the ear reads `world/state` under its own name.
const READER: &str = "hear_me";

/// What `world/state` says of its parts, and no more of it: this reads each one.
#[derive(Deserialize)]
struct Names {
    #[serde(default)]
    parts: Option<WorldParts>,
}

/// The two ways side by side. What the ear hears in goes by the setting's own topic.
pub struct ByTheWorld {
    said: mpsc::Receiver<SetupLanguage>,
    /// The thread that reads the world ends with it.
    _goes_on: Arc<()>,
    began: Instant,
    set: Option<SetupLanguage>,
    world: Option<SetupLanguage>,
}

impl ByTheWorld {
    pub fn begin(bus: &Bus) -> io::Result<Self> {
        let state = bus.subscribe_typed(WorldState::TOPIC, READER, WorldState::TYPE)?;
        let topic = WorldPart::topic(WorldMe::PART).ok_or(io::ErrorKind::NotFound)?;
        let part = crate::ear::from(bus, &topic, WorldPart::TYPE, WorldPart::WRITERS)?;
        let (tells, said) = mpsc::channel();
        let goes_on = Arc::new(());
        let (bus, here) = (bus.clone(), Arc::downgrade(&goes_on));
        // Off the sound's way: whoever asks for a part waits for its answer.
        thread::Builder::new()
            .name("hear-me".into())
            .spawn(move || {
                let mut me = Me::new(bus, state, part);
                while here.strong_count() > 0 {
                    if let Some(language) = me.next()
                        && tells.send(language).is_err()
                    {
                        return;
                    }
                }
            })?;
        Ok(Self {
            said,
            _goes_on: goes_on,
            began: Instant::now(),
            set: None,
            world: None,
        })
    }

    /// The setting's own topic said this.
    pub fn set(&mut self, set: &SetupLanguage) {
        self.set = Some(set.clone());
    }

    /// Tells the journal what the world has said since.
    pub fn look(&mut self) {
        while let Ok(language) = self.said.try_recv() {
            self.world = Some(language);
            log(&format!(
                "the language by the world: {}, {} ms after this began, {}",
                self.world.as_ref().map_or("not known", name),
                self.began.elapsed().as_millis(),
                self.stands(),
            ));
        }
    }

    /// How the world's word stands to the setting's own.
    pub fn stands(&self) -> &'static str {
        match (&self.set, &self.world) {
            (_, None) => "not said by the world",
            (None, Some(_)) => "not said by the setting",
            (Some(set), Some(world)) if set == world => "the same by both",
            _ => "another by the setting",
        }
    }
}

fn name(set: &SetupLanguage) -> &str {
    set.language.as_deref().unwrap_or("none chosen")
}

struct Me {
    bus: Bus,
    state: Subscriber,
    part: Subscriber,
    held: PartsHeld,
    asks: Option<Client>,
    /// That it can't ask is told once.
    unanswered: bool,
    told: Option<SetupLanguage>,
}

impl Me {
    fn new(bus: Bus, state: Subscriber, part: Subscriber) -> Self {
        Self {
            bus,
            state,
            part,
            held: PartsHeld::default(),
            asks: None,
            unanswered: false,
            told: None,
        }
    }

    /// Waits for the world's next word: the language, if by that it is another than was told before.
    fn next(&mut self) -> Option<SetupLanguage> {
        let state = match self.state.recv(WorldState::EVERY) {
            Ok(state) => state?,
            Err(error) => {
                log(&format!("{}: {error}", WorldState::TOPIC));
                thread::sleep(WorldState::EVERY);
                return None;
            }
        };
        let names = state.parse::<Names>().ok().filter(|_| !state.expired)?;
        // The part goes out first, so it is here by now, or it was said before this began and has to be asked for.
        while let Ok(Some(part)) = self.part.recv(Duration::ZERO) {
            if let Ok(part) = part.parse::<WorldPart>() {
                self.held.part(part);
            }
        }
        let until_us = monotonic_us() + WorldState::LASTS.as_micros() as u64;
        self.held.world(names.parts, until_us);
        self.ask();
        let body = self.held.told(WorldMe::PART, monotonic_us())?;
        let language = WorldMe::of(body)?.language?;
        (self.told.as_ref() != Some(&language)).then(|| {
            self.told = Some(language.clone());
            language
        })
    }

    /// Asks for the part, if `world/state` has another than the one held here.
    fn ask(&mut self) {
        let wanted = self.held.wanted(|name| name == WorldMe::PART);
        if wanted.parts.is_empty() {
            return;
        }
        let answer = self.answer(&wanted);
        match answer {
            Ok(answer) => {
                self.unanswered = false;
                for part in answer.parts {
                    self.held.part(part);
                }
            }
            Err(error) => {
                if !std::mem::replace(&mut self.unanswered, true) {
                    log(&format!("{}: {error}", WorldAsk::NAME));
                }
            }
        }
    }

    fn answer(&mut self, wanted: &pai_msgs::WorldAsked) -> io::Result<WorldAnswer> {
        let asks = match &mut self.asks {
            Some(asks) => asks,
            none => none.insert(pai_ipc::private_call::client(
                &self.bus,
                WorldAsk::NAME,
                WorldAsk::STEM,
                NAME,
                WorldAsk::SERVER,
            )?),
        };
        let wanted = serde_json::to_value(wanted)?;
        // The next `world/state` asks again.
        let answer = asks.call(&call_id(NAME), &wanted, WorldState::EVERY)?;
        Ok(serde_json::from_value(answer)?)
    }
}

#[cfg(test)]
mod tests;
