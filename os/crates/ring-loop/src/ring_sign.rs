//! What the ring shows over the light, why and since when (`light/sign`, `docs/contract/light-sign.md`). It is said after
//! the ring took the frame, and each reason comes from the place that chose the frame, never from its colour.
use crate::{ring_light::RingLight, ring_update::Look};
use pai_bus::{Bus, Publisher};
use pai_msgs::{
    Light, LightRequest, LightShow, LightSign, PatternKind, SignLooks, SignMoves, SignWhat,
};
use std::{
    io,
    path::Path,
    sync::{Arc, Mutex},
};

/// A sign as it was drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sign {
    pub what: SignWhat,
    pub looks: SignLooks,
    /// The ask it came of.
    pub of: Option<String>,
}

impl Sign {
    /// `colour`: none for the light's own, or one that has none of the light's ten names.
    pub fn of(what: SignWhat, colour: Option<&str>, moves: SignMoves) -> Self {
        Self {
            what,
            looks: SignLooks {
                colour: colour.map(str::to_owned),
                moves,
            },
            of: None,
        }
    }

    /// The sign `ask` is with its `light`, over the light `under` it: by its `cause`, and of the lamp's expression alone.
    pub fn asked(ask: &LightRequest, light: &Light, under: &Light) -> Option<Self> {
        let its = ask.claim.source.starts_with("expression-");
        let what = SignWhat::asked(ask.cause.as_deref().filter(|_| its)?)?;
        let moves = match ask.pattern.map(|pattern| pattern.kind) {
            Some(PatternKind::Circle | PatternKind::Pulse) => SignMoves::Round,
            Some(PatternKind::Breathe) => SignMoves::Breathes,
            Some(PatternKind::Candle) => SignMoves::Still,
            None if under.on && light.level < under.level => SignMoves::Darker,
            None => SignMoves::Brighter,
        };
        let other = !under.on || light.colour != under.colour;
        let colour = other.then_some(light.colour.as_str());
        let sign = Self::of(what, colour, moves);
        Some(Self {
            of: ask.id.clone(),
            ..sign
        })
    }

    /// The sign of a lamp whose senses are shut, by the gate's own `why`, where its ring shows nothing else.
    pub fn shut(why: &str) -> Option<Self> {
        Some(match why {
            "slide" => Self::of(SignWhat::Slide, Some("red"), SignMoves::Breathes),
            "put_to_sleep" => Self::of(SignWhat::Asleep, Some("warm"), SignMoves::Breathes),
            "muted" => Self::of(SignWhat::Muted, None, SignMoves::Dark),
            _ => return None,
        })
    }
}

/// Tells the signs. The thread that draws keeps one and hands it on from face to face, so that a sign that goes on through
/// such a change is one, with one beginning.
#[derive(Clone)]
pub struct Signs(Arc<Mutex<Teller>>);

impl std::fmt::Debug for Signs {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Signs")
    }
}

struct Teller {
    out: Publisher,
    shown: Option<(Sign, u64)>,
    said_us: Option<u64>,
}

impl Signs {
    pub fn on(root: &Path) -> io::Result<Self> {
        Self::on_bus(&Bus::new(root)?)
    }

    pub fn on_bus(bus: &Bus) -> io::Result<Self> {
        Ok(Self(Arc::new(Mutex::new(Teller {
            out: bus.publisher_declared(LightSign::TOPIC, &LightSign::declaration(), "ring")?,
            shown: None,
            said_us: None,
        }))))
    }

    /// The ring took a frame at `at_us`, with `sign` on it or none. The same sign goes on, also as its looks change.
    pub fn drew(&self, at_us: u64, sign: Option<Sign>) {
        if let Ok(mut teller) = self.0.lock() {
            teller.drew(at_us, sign);
        }
    }
}

impl Teller {
    fn drew(&mut self, at_us: u64, sign: Option<Sign>) {
        let was = self.shown.take();
        let same = was.as_ref().map(|(was, _)| was) == sign.as_ref();
        self.shown = sign.map(|sign| {
            let goes_on = was.filter(|(was, _)| was.what == sign.what && was.of == sign.of);
            let since_us = goes_on.map_or(at_us, |(_, since_us)| since_us);
            (sign, since_us)
        });
        // Said again while nothing changes, so that a reader knows a sign from one whose ring has gone.
        let lately = (self.said_us)
            .is_some_and(|said| at_us.saturating_sub(said) < LightShow::EVERY_MS * 1_000);
        if same && lately {
            return;
        }
        self.said_us = Some(at_us);
        let (sign, since_us) = self.shown.clone().unzip();
        let said = LightSign {
            since_us,
            what: sign.as_ref().map(|sign| sign.what),
            looks: sign.as_ref().map(|sign| sign.looks.clone()),
            of: sign.and_then(|sign| sign.of),
        };
        crate::loud(self.out.publish_json(at_us, &said), self.out.topic());
    }
}

/// What lies over the lamp's own light in a frame, the topmost first.
pub(crate) struct Over<'a> {
    pub light: Option<&'a RingLight>,
    /// The face rests on its light. Else it is still closing after something, and the light isn't there yet.
    pub rests: bool,
    /// The night's asleep face is over it, part or whole.
    pub asleep: bool,
    pub hand: bool,
    pub update: Look,
}

impl Over<'_> {
    pub fn sign(self) -> Option<Sign> {
        if self.asleep {
            return Some(Sign::of(
                SignWhat::Asleep,
                Some("warm"),
                SignMoves::Breathes,
            ));
        }
        if self.hand {
            return Some(Sign::of(SignWhat::Hand, Some("warm"), SignMoves::Brighter));
        }
        let asked = (self.light)
            .filter(|_| self.rests)
            .and_then(RingLight::sign);
        asked.or_else(|| {
            let (what, moves) = match self.update {
                Look::Plain => return None,
                Look::Updating { .. } => (SignWhat::Updating, SignMoves::Breathes),
                Look::Done { .. } => (SignWhat::Updated, SignMoves::Brighter),
                Look::Failed { .. } => (SignWhat::UpdateFailed, SignMoves::Darker),
            };
            Some(Sign::of(what, None, moves))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// It is said as it changes and once a second, with the time of its first frame. Other looks are the same sign, and one
    /// that comes back is another.
    #[test]
    fn a_sign_is_said_as_it_changes_and_since_when() {
        const S: u64 = 1_000_000;
        let root = std::path::PathBuf::from(format!("/tmp/rl-sign-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut told = bus
            .subscribe_typed(LightSign::TOPIC, "test", LightSign::TYPE)
            .unwrap();
        let signs = Signs::on_bus(&bus).unwrap();
        let reset = |moves| Some(Sign::of(SignWhat::WillReset, Some("red"), moves));
        for (at_us, sign) in [
            (S, None),
            (S + 20_000, None),
            (2 * S, reset(SignMoves::Blinks)),
            (2 * S + 20_000, reset(SignMoves::Blinks)),
            (2 * S + 40_000, reset(SignMoves::Still)),
            (3 * S + 40_000, reset(SignMoves::Still)),
            (3 * S + 60_000, None),
            (4 * S, reset(SignMoves::Still)),
        ] {
            signs.drew(at_us, sign);
        }
        let mut said = Vec::new();
        while let Some(message) = told.recv(Duration::ZERO).unwrap() {
            let sign: LightSign = message.parse().unwrap();
            sign.check().unwrap();
            let moves = sign.looks.map(|looks| looks.moves);
            said.push((message.header.at_us, sign.since_us, moves));
        }
        assert_eq!(
            said,
            [
                (S, None, None),
                (2 * S, Some(2 * S), Some(SignMoves::Blinks)),
                (2 * S + 40_000, Some(2 * S), Some(SignMoves::Still)),
                (3 * S + 40_000, Some(2 * S), Some(SignMoves::Still)),
                (3 * S + 60_000, None, None),
                (4 * S, Some(4 * S), Some(SignMoves::Still)),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
