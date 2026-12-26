//! `memory/forgot`: memory tells the lamp's other parts that it has
//! forgotten everything it kept under a person, asked by the app or by
//! voice, so each lets its own go too (the first builder, 10:5x on #2467).
//! The person's id only, never a name. Published after the asker has its
//! answer; a bus that can't be written to is said in the journal and tried
//! again at the next forget.
use crate::ahead::Clock;
use crate::protocol::Forgot;
use pai_bus::{Bus, Publisher};
use pai_msgs::{MemoryForgot, MemoryForgotOne};
use std::{io, path::Path};

/// Memory's source on the bus.
const SOURCE: &str = "memory";

pub struct ForgotOut {
    bus: Bus,
    clock: Clock,
    publisher: Option<Publisher>,
    one: Option<Publisher>,
}

impl ForgotOut {
    pub fn on(root: &Path) -> io::Result<Self> {
        Self::on_clock(root, Clock::Host)
    }

    /// The same on `clock`: a scene's when the virtual lamp plays one, so that the models, which run
    /// on it, take a forget as of now and not as another boot's.
    pub fn on_clock(root: &Path, clock: Clock) -> io::Result<Self> {
        Ok(Self {
            bus: clock.bus(root)?,
            clock,
            publisher: None,
            one: None,
        })
    }

    /// Now, on the clock its messages are on.
    pub fn now_us(&self) -> u64 {
        self.clock.now_us()
    }

    /// What the message says of `forgot`.
    pub fn message(forgot: &Forgot) -> MemoryForgot {
        MemoryForgot {
            person: match forgot {
                Forgot::One(person) => Some(person.clone()),
                Forgot::Every => None,
            },
        }
    }

    /// Tells at `at_us` that one thing was forgotten (`memory/forgot_one`, contract 0.108): never
    /// what.
    pub fn tell_one(&mut self, at_us: u64) -> io::Result<()> {
        if self.one.is_none() {
            self.one = Some(self.bus.publisher_declared(
                MemoryForgotOne::TOPIC,
                &MemoryForgotOne::declaration(),
                SOURCE,
            )?);
        }
        let result = self
            .one
            .as_mut()
            .expect("just made")
            .publish_json(at_us, &MemoryForgotOne {})
            .map(|_| ());
        if result.is_err() {
            self.one = None;
        }
        result
    }

    /// Tells `forgot` at `at_us`. A person who is no id of memory's own (a slug a caller chose,
    /// which could be a name) is never told ([`MemoryForgot::check`]): only that something was
    /// forgotten ([`Self::tell_one`]), so that the others let go of what may hold it.
    pub fn tell(&mut self, forgot: &Forgot, at_us: u64) -> io::Result<()> {
        let message = Self::message(forgot);
        if message.check().is_err() {
            return self.tell_one(at_us);
        }
        if self.publisher.is_none() {
            self.publisher = Some(self.bus.publisher_declared(
                MemoryForgot::TOPIC,
                &MemoryForgot::declaration(),
                SOURCE,
            )?);
        }
        let result = self
            .publisher
            .as_mut()
            .expect("just made")
            .publish_json(at_us, &message)
            .map(|_| ());
        if result.is_err() {
            // Made again at the next forget, as the health reports' is.
            self.publisher = None;
        }
        result
    }
}
