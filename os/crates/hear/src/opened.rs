//! A paired computer opens the next line (`hearing/open`): whoever speaks next speaks to the lamp, with no name and no
//! hand. The lamp hears as it always does; only the line says who opened it, and the mind takes it from there.
use pai_bus::{
    Bus, Writer,
    service::{Request, Server},
};
use pai_msgs::HearingOpen;
use std::{
    io,
    time::{Duration, Instant},
};

/// The one who asked last, until somebody speaks.
struct Waits {
    request: Request,
    until: Instant,
}

pub struct Door {
    asks: Server,
    waits: Option<Waits>,
}

impl Door {
    pub fn new(asks: Server) -> Self {
        Self { asks, waits: None }
    }

    /// The door of the bus.
    pub fn bind(bus: &Bus) -> io::Result<Self> {
        let allowed: &[Writer] = HearingOpen::CALLERS;
        let (service, of) = (HearingOpen::SERVICE, HearingOpen::TYPE);
        Server::bind_private(bus, service, of, crate::ear::NAME, allowed).map(Self::new)
    }

    /// Takes who asks now, and tells those that nobody spoke for. `hears`: the senses are open.
    pub fn look(&mut self, hears: bool) -> io::Result<()> {
        while let Some(request) = self.asks.recv(Duration::ZERO)? {
            let asked = serde_json::from_value::<HearingOpen>(request.body.clone());
            match asked {
                Ok(asked) if asked.check().is_ok() => {
                    // One at a time: a newer one stands in its place.
                    self.ends("newer")?;
                    let until = Instant::now() + Duration::from_millis(asked.for_ms.into());
                    self.waits = Some(Waits { request, until });
                }
                _ => self.asks.reply(request, Err("invalid".into()))?,
            }
        }
        if !hears {
            self.ends("muted")?;
        } else if (self.waits.as_ref()).is_some_and(|waits| waits.until <= Instant::now()) {
            self.ends("nobody_spoke")?;
        }
        Ok(())
    }

    fn ends(&mut self, why: &str) -> io::Result<()> {
        match self.waits.take() {
            Some(waits) => self.asks.reply(waits.request, Err(why.into())),
            None => Ok(()),
        }
    }

    /// Whether a computer opened the line that begins now.
    pub fn opened(&self) -> bool {
        self.waits.is_some()
    }

    /// It is `line`.
    pub fn is(&mut self, line: &str) -> io::Result<()> {
        match self.waits.take() {
            Some(waits) => (self.asks).reply(waits.request, Ok(serde_json::json!({"line": line}))),
            None => Ok(()),
        }
    }
}
