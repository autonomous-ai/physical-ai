//! Whether anybody is at the lamp: what the eyes see (`room/presence`, sight alone), what the lamp
//! hears and what it feels, put together. A voice from out of the picture shows somebody too: they said
//! something to the lamp. So does a hand on it with nobody in view, as in a dark room. Seen then with no
//! face, a sure body holds them, as it holds one whose face was seen.
use pai_msgs::{RoomPresence, TouchSource};
use std::time::Duration;

const HELD_US: u64 = RoomPresence::SOMEONE_WITHIN_S as u64 * 1_000_000;

/// Whether what was there at `since_us` without moving may still be somebody: a coat on a chair isn't.
pub fn holds(since_us: u64, at_us: u64) -> bool {
    Duration::from_micros(at_us.saturating_sub(since_us)) < RoomPresence::BODY_HOLDS_AT_MOST
}

/// What lies on the lamp's pads, one contact on each: since when it hasn't moved. A hand does before long,
/// and a cap or a cloth that was laid there doesn't.
#[derive(Clone, Debug, Default)]
pub struct Laid(Vec<((TouchSource, Option<u64>), u64)>);

impl Laid {
    /// Whether one of these contacts, all that lie there at `at_us`, may be a hand still.
    pub fn lie(&mut self, contacts: &[(TouchSource, Option<u64>)], at_us: u64) -> bool {
        self.0.retain(|(contact, _)| contacts.contains(contact));
        for contact in contacts {
            if !self.0.iter().any(|(known, _)| known == contact) {
                self.0.push((*contact, at_us));
            }
        }
        (self.0.iter()).any(|(_, still_us)| holds(*still_us, at_us))
    }
}

/// Somebody the lamp heard, felt or saw by a look of its own, and whom the eyes didn't see, or doesn't see any more.
#[derive(Clone, Copy, Debug)]
pub struct Unseen {
    /// When they last said something to it.
    heard_us: Option<u64>,
    /// When a hand was last on it.
    felt_us: Option<u64>,
    /// When the picture was taken in which the lamp's own look last saw them near.
    looked_us: Option<u64>,
    /// Their last sign: one of these, their body since, or what one seen across the room said to it.
    last_us: u64,
}

impl Unseen {
    /// With a sign of them at `at_us`, and no more: they were seen, and aren't now. Whoever was there before and is gone has nothing
    /// to do with it.
    pub fn sign(was: Option<Self>, at_us: u64) -> Self {
        let was = was.filter(|was| was.here(at_us));
        Self {
            heard_us: was.and_then(|was| was.heard_us),
            felt_us: was.and_then(|was| was.felt_us),
            looked_us: was.and_then(|was| was.looked_us),
            last_us: was.map_or(at_us, |was| was.last_us.max(at_us)),
        }
    }

    /// They said something to the lamp, settled at `at_us`. Who said an earlier line may be known after a later one's: the newest stays.
    pub fn heard(was: Option<Self>, at_us: u64) -> Self {
        let sign = Self::sign(was, at_us);
        Self {
            heard_us: sign.heard_us.max(Some(at_us)),
            ..sign
        }
    }

    pub fn felt(was: Option<Self>, at_us: u64) -> Self {
        Self {
            felt_us: Some(at_us),
            ..Self::sign(was, at_us)
        }
    }

    /// A look at a picture taken at `at_us` shows somebody near.
    pub fn looked(was: Option<Self>, at_us: u64) -> Self {
        let sign = Self::sign(was, at_us);
        Self {
            looked_us: sign.looked_us.max(Some(at_us)),
            ..sign
        }
    }

    /// The eyes see somebody: a hand is taken for theirs. A voice they didn't see is somebody beside them. Whom a look saw is
    /// theirs once somebody they see is at the lamp (`near`), and somebody else as long as they see one across the room alone.
    pub fn seen(self, near: bool) -> Option<Self> {
        let looked_us = self.looked_us.filter(|_| !near);
        self.heard_us.or(looked_us).map(|_| Self {
            felt_us: None,
            looked_us,
            ..self
        })
    }

    /// A sure body in view at `at_us` holds them while they are here, for as long as the eyes let one
    /// hold somebody they saw.
    pub fn body(&mut self, at_us: u64) {
        let signs = [self.heard_us, self.felt_us, self.looked_us];
        let sign_us = signs.into_iter().flatten().max().unwrap_or(self.last_us);
        if self.here(at_us) && holds(sign_us, at_us) {
            self.last_us = self.last_us.max(at_us);
        }
    }

    pub fn here(&self, now_us: u64) -> bool {
        now_us.saturating_sub(self.last_us) < HELD_US
    }

    pub fn heard_us(&self) -> Option<u64> {
        self.heard_us
    }

    pub fn felt_us(&self) -> Option<u64> {
        self.felt_us
    }

    pub fn looked_us(&self) -> Option<u64> {
        self.looked_us
    }

    pub fn last_us(&self) -> u64 {
        self.last_us
    }
}
