//! Memory's own word that it forgot (`memory/forgot`, `memory/forgot_one`): by voice, in the app, of
//! everybody, of a person or of one thing. The work lets go of its words with it
//! ([`crate::engine::Engine::forgets`], contract 0.242).
use crate::works::Forgot;
use pai_bus::{Bus, Subscriber};
use pai_msgs::{MemoryForgot, MemoryForgotOne};
use std::io;
use std::time::Duration;

/// The name this part listens under.
const NAME: &str = "tasks";

/// Taken from memory's own part alone: a forget can't be undone.
#[cfg(target_os = "linux")]
fn hear(bus: &Bus, topic: &str, kind: &str) -> io::Result<Subscriber> {
    const MEMORY: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-memory.service", "pai-memory")];
    bus.subscribe_from(topic, NAME, kind, MEMORY)
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
fn hear(bus: &Bus, topic: &str, kind: &str) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, NAME, kind)
}

/// Both topics, read by the store's loop.
pub struct Forgets {
    any: Subscriber,
    one: Subscriber,
}

impl Forgets {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            any: hear(bus, MemoryForgot::TOPIC, MemoryForgot::TYPE)?,
            one: hear(bus, MemoryForgotOne::TOPIC, MemoryForgotOne::TYPE)?,
        })
    }

    /// What was forgotten since the last look; it never waits.
    pub fn take(&mut self) -> Vec<Forgot> {
        let mut told = Vec::new();
        while let Ok(Some(message)) = self.any.recv(Duration::ZERO) {
            let Ok(forgot) = message.parse::<MemoryForgot>() else {
                continue;
            };
            if forgot.check().is_ok() {
                told.push(forgot.person.map_or(Forgot::Everybody, Forgot::Person));
            }
        }
        while let Ok(Some(_)) = self.one.recv(Duration::ZERO) {
            told.push(Forgot::OneThing);
        }
        told
    }
}
