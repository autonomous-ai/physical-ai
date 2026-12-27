//! Whether the ears can make out sounds in the room (contract 0.497): `ears/classes` says a window, or why there is none. That
//! none was heard and that none could be are two answers.
use crate::view::SOUND_US;
use pai_msgs::{CannotListen, Listening, SoundUnavailable};

#[derive(Debug, Default)]
pub(crate) struct Ears {
    now: Option<Listening>,
    /// When a window was last read, and when the ears last said anything, also why they can't.
    window_us: u64,
    word_us: u64,
}

impl Ears {
    /// A window of the room was read.
    pub(crate) fn heard(&mut self, at_us: u64) {
        (self.window_us, self.word_us) = (at_us, at_us);
        if self.now.is_none_or(|now| now.cannot.is_some()) {
            self.now = Some(Listening {
                since_us: at_us,
                cannot: None,
            });
        }
    }

    /// The ears can't say what they hear. A pause as short as the ears' own silence ([`SOUND_US`]) is none; one that is
    /// longer began with the last window.
    pub(crate) fn cannot(&mut self, why: SoundUnavailable, at_us: u64) {
        self.word_us = at_us;
        if let Some(why) = CannotListen::of(why) {
            self.doesnt(why, at_us);
        }
    }

    pub(crate) fn doesnt(&mut self, why: CannotListen, at_us: u64) {
        self.word_us = at_us;
        use CannotListen::{Busy, NoSound, Whose};
        let brief = matches!(why, Busy | NoSound | Whose)
            && at_us.saturating_sub(self.window_us) <= SOUND_US;
        let since_us = match self.now {
            Some(now) if now.cannot.is_some() => now.since_us,
            Some(_) if brief => return,
            Some(_) => self.window_us,
            None => at_us,
        };
        self.now = Some(Listening {
            since_us,
            cannot: Some(why),
        });
    }

    /// None once nothing has come from them for too long: nobody says then.
    pub(crate) fn at(&self, now_us: u64) -> Option<Listening> {
        let fresh = now_us.saturating_sub(self.word_us) <= SOUND_US;
        self.now.filter(|_| fresh)
    }
}
