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
    pub fn look(&mut self, hears: bool) {
        loop {
            match self.asks.recv(Duration::ZERO) {
                Ok(Some(request)) => self.takes(request),
                Ok(None) => break,
                // Of one caller: the next look takes the next.
                Err(error) => break said(&error),
            }
        }
        if !hears {
            self.ends("muted");
        } else if (self.waits.as_ref()).is_some_and(|waits| waits.until <= Instant::now()) {
            self.ends("nobody_spoke");
        }
    }

    fn takes(&mut self, request: Request) {
        match serde_json::from_value::<HearingOpen>(request.body.clone()) {
            Ok(asked) => {
                if asked.for_ms == 0 {
                    self.ends("withdrawn");
                    self.tells(request, Ok(serde_json::json!({})));
                    return;
                }
                // One at a time: a newer one stands in its place.
                self.ends("newer");
                let until = Instant::now() + Duration::from_millis(asked.for_ms.into());
                // Whoever asked waits for no longer than their call: after that nobody opens a line for them.
                let until = until.min(request.deadline);
                self.waits = Some(Waits { request, until });
            }
            Err(_) => {
                self.tells(request, Err("invalid".into()));
            }
        }
    }

    fn ends(&mut self, why: &str) {
        if let Some(waits) = self.waits.take() {
            self.tells(waits.request, Err(why.into()));
        }
    }

    /// Whether a computer opened `line`, which begins now. It is told first: one that is gone opened nothing.
    pub fn opens(&mut self, line: &str) -> bool {
        self.waits
            .take()
            .is_some_and(|waits| self.tells(waits.request, Ok(serde_json::json!({"line": line}))))
    }

    /// Whether the answer got there. Whoever asked may be gone by now, and the lamp hears on.
    fn tells(&mut self, request: Request, answer: Result<serde_json::Value, String>) -> bool {
        let told = self.asks.reply(request, answer);
        told.inspect_err(said).is_ok()
    }
}

fn said(error: &io::Error) {
    eprintln!("pai-hear: {}: {error}", HearingOpen::SERVICE);
}
