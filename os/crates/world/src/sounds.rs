//! What a sound in the room was, by the sound model's own names (contract 0.370). `pai-ears` says every half second what
//! it hears (`ears/classes`), and at once that a loud short one rose out of the quiet (`ears/sudden`). Here the two become
//! one thing that happened, told once, with what it sounded like. Nothing is held back: a sound the model can't name is
//! told as before.
use crate::view::{SOUND_US, SUDDEN_APART_US};
use pai_msgs::{
    BodyNow, CannotListen, Listening, SoundGuess, SoundKind, SoundScores, SoundUnavailable,
};
use std::collections::VecDeque;

/// The windows that can still hold a sound told now: they are a second long and half a second apart.
const WINDOWS_KEPT: usize = 4;

/// What was heard from `from_us` to `to_us`, and what of it has a name.
#[derive(Debug)]
struct Window {
    from_us: u64,
    to_us: u64,
    names: Vec<SoundGuess>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// It rose out of the room's quiet, loud and short.
    Sudden,
    /// One that wasn't sudden began. It goes on until it is told as [`What::Over`].
    Began,
    Over,
}

/// A sound to tell of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sound {
    pub what: What,
    pub since_us: u64,
    /// Up to when it was heard: for one that is over.
    pub last_us: u64,
    pub names: Vec<SoundGuess>,
}

/// One that goes on, and for how long the ears have listened since without hearing it.
#[derive(Debug)]
struct Open {
    sound: Sound,
    missed_us: u64,
}

impl Sound {
    /// Whether a window with `names`, surest first, has this sound in it.
    fn is_in(&self, names: &[SoundGuess]) -> bool {
        let of = |list: &[SoundGuess], other: &[SoundGuess]| {
            (list.first()).is_some_and(|surest| other.iter().any(|one| one.name == surest.name))
        };
        of(&self.names, names) || of(names, &self.names)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Sounds {
    windows: VecDeque<Window>,
    /// When the ears last said anything of a window.
    said_us: Option<u64>,
    /// When a sudden sound began that waits for the windows it lies in.
    sudden_us: Option<u64>,
    /// One that has a name and wasn't sudden, until the next window: `ears/sudden` may still be on its way.
    named: Option<Sound>,
    /// Those that go on, a sudden one that rattles on among them.
    open: Vec<Open>,
    /// Whether a move of the lamp's own played when the body last said, and when that was.
    plays: Option<(bool, u64)>,
    /// Until when the lamp moved or was touched: what is heard then may be that.
    own_us: u64,
    /// Whether the ears can make out sounds, and since when.
    listening: Option<Listening>,
    /// When a window was last read, and when the ears last said anything, also why they can't.
    window_us: u64,
    word_us: u64,
}

/// How sure the model is of talk, music or a laugh, which the world tells by themselves.
fn told_already(scores: &SoundScores) -> f32 {
    scores.speech.max(scores.music).max(scores.laughter)
}

/// The names of a window, surest first: those the model is surer of than not.
fn names(kinds: &[SoundKind]) -> Vec<SoundGuess> {
    let sure = kinds.iter().filter(|kind| kind.score > 0.5);
    let guess = sure.map(|kind| SoundGuess {
        name: kind.name.clone(),
        // From 0 to 100, as the score was checked.
        sure_percent: (kind.score * 100.0).round() as u8,
    });
    guess.take(SoundGuess::MOST).collect()
}

/// The names of both, each as sure as it was at most.
fn both(mut one: Vec<SoundGuess>, other: &[SoundGuess]) -> Vec<SoundGuess> {
    for guess in other {
        match one.iter_mut().find(|known| known.name == guess.name) {
            Some(known) => known.sure_percent = known.sure_percent.max(guess.sure_percent),
            None => one.push(guess.clone()),
        }
    }
    one.sort_by_key(|guess| std::cmp::Reverse(guess.sure_percent));
    one.truncate(SoundGuess::MOST);
    one
}

impl Sounds {
    pub(crate) fn listening(&self) -> Option<Listening> {
        self.listening
    }

    /// The ears can't say what they hear. A pause as short as the ears' own silence ([`SOUND_US`]) is none; one that is
    /// longer began with the last window.
    pub(crate) fn cannot(&mut self, why: SoundUnavailable, at_us: u64) {
        self.word_us = at_us;
        let Some(why) = CannotListen::of(why) else {
            return;
        };
        let brief = matches!(why, CannotListen::Busy | CannotListen::NoSound)
            && at_us.saturating_sub(self.window_us) <= SOUND_US;
        let known = self.listening.is_some_and(|now| now.cannot.is_some());
        if brief && !known && self.listening.is_some() {
            return;
        }
        let since_us = match self.listening {
            Some(now) if now.cannot.is_some() => now.since_us,
            Some(_) => self.window_us,
            None => at_us,
        };
        self.listening = Some(Listening {
            since_us,
            cannot: Some(why),
        });
    }

    /// `body/now`. Its breath and its small shifts at rest are no move of its own there.
    pub(crate) fn body(&mut self, body: &BodyNow, at_us: u64) {
        let plays = body.ask.is_some() || body.reflex.is_some() || body.other;
        if plays || self.moves(at_us) {
            self.own_us = at_us;
        }
        self.plays = Some((plays, at_us));
    }

    /// Whether a move plays. A body that says nothing any more plays nothing.
    fn moves(&self, now_us: u64) -> bool {
        let lasts = u64::try_from(BodyNow::LASTS.as_micros()).unwrap_or(u64::MAX);
        self.plays
            .is_some_and(|(plays, said)| plays && now_us.saturating_sub(said) <= lasts)
    }

    /// A hand touches the lamp: a tap on it is a knock to the ears, and a stroke a scratch. It is told a moment after it was
    /// heard, so what was just heard has no name either. While a hand stays on it this comes ten times a second.
    pub(crate) fn touched(&mut self, at_us: u64) {
        self.own_us = at_us;
        self.windows
            .iter_mut()
            .for_each(|window| window.names.clear());
        self.named = None;
    }

    /// The names of all windows that `at_us` lies in.
    fn around(&self, at_us: u64) -> Vec<SoundGuess> {
        (self.windows.iter())
            .filter(|window| window.from_us <= at_us && at_us <= window.to_us)
            .fold(Vec::new(), |names, window| both(names, &window.names))
    }

    /// What a window has of the sounds that go on, `heard` in it at `now_us`; and those that are over by now. `listened_us`:
    /// how much of it could have had them, none while the lamp itself or somebody's talk was louder. That it couldn't be heard
    /// isn't that it is over.
    fn go_on(&mut self, heard: &[SoundGuess], listened_us: u64, now_us: u64) -> Vec<Sound> {
        for open in &mut self.open {
            if open.sound.is_in(heard) {
                (open.sound.last_us, open.missed_us) = (now_us, 0);
            } else {
                open.missed_us = open.missed_us.saturating_add(listened_us);
            }
        }
        let over = |open: &mut Open| open.missed_us > SUDDEN_APART_US;
        Self::over(self.open.extract_if(.., over))
    }

    /// Of a sudden sound the end isn't told: it was one moment.
    fn over(open: impl Iterator<Item = Open>) -> Vec<Sound> {
        let told = open.map(|open| open.sound);
        let told = told.filter(|sound| sound.what != What::Sudden);
        told.map(|sound| Sound {
            what: What::Over,
            ..sound
        })
        .collect()
    }

    /// `sound` is told now, and goes on if it has a name.
    fn told(&mut self, sound: Sound) -> Sound {
        if !sound.names.is_empty() {
            self.open.push(Open {
                sound: sound.clone(),
                missed_us: 0,
            });
        }
        sound
    }

    /// A loud short sound that began at `began_us` is told of now. It waits for the windows it lies in, if the ears say any.
    pub(crate) fn sudden(&mut self, began_us: u64, now_us: u64) -> Vec<Sound> {
        // One with a name that was read first is this one, if its window has it.
        self.named.take_if(|sound| began_us <= sound.last_us);
        self.sudden_us = Some(began_us);
        if self
            .said_us
            .is_none_or(|at| now_us.saturating_sub(at) > SOUND_US)
        {
            return self.unheard(now_us);
        }
        Vec::new()
    }

    /// A window from `from_us` to `to_us`, read at `now_us`; `whose`: not the lamp's own voice. What is to be told by now.
    pub(crate) fn window(
        &mut self,
        (from_us, to_us): (u64, u64),
        kinds: &[SoundKind],
        scores: &SoundScores,
        whose: bool,
        now_us: u64,
    ) -> Vec<Sound> {
        self.said_us = Some(now_us);
        (self.window_us, self.word_us) = (now_us, now_us);
        if self.listening.is_none_or(|now| now.cannot.is_some()) {
            self.listening = Some(Listening {
                since_us: now_us,
                cannot: None,
            });
        }
        // Whose sound it was isn't known then: its motors have been snoring, breathing and a crow.
        let own = !whose || self.moves(now_us) || from_us <= self.own_us;
        let heard = if own { Vec::new() } else { names(kinds) };
        let told = told_already(scores);
        let names = match kinds.first() {
            Some(surest) if surest.score > told => heard.clone(),
            _ => Vec::new(),
        };
        // What is new since the last one; by this beat the next one begins.
        let beat_us = (self.windows.back()).map_or(0, |last| from_us.saturating_sub(last.from_us));
        let next_us = from_us.saturating_add(beat_us);
        // Under talk or music it may go on unheard. Sound that was lost wasn't listened to.
        let listened_us = if own || told > 0.5 {
            0
        } else {
            beat_us.min(to_us.saturating_sub(from_us))
        };
        self.windows.push_back(Window {
            from_us,
            to_us,
            names: names.clone(),
        });
        if self.windows.len() > WINDOWS_KEPT {
            self.windows.pop_front();
        }
        let mut tell = self.go_on(&heard, listened_us, now_us);
        if let Some(mut sound) = self.named.take() {
            sound.names = both(sound.names, &names);
            sound.last_us = now_us;
            tell.push(self.told(sound));
        }
        // The next one begins later than it did: all that hold it are here.
        let all_here = |began_us: &mut u64| next_us > *began_us;
        if let Some(began_us) = self.sudden_us.take_if(all_here) {
            tell.push(self.told(Sound {
                what: What::Sudden,
                since_us: began_us,
                last_us: now_us,
                names: self.around(began_us),
            }));
        }
        if self.sudden_us.is_none()
            && !names.is_empty()
            && !self.open.iter().any(|open| open.sound.is_in(&names))
        {
            self.named = Some(Sound {
                what: What::Began,
                since_us: from_us,
                last_us: now_us,
                names,
            });
        }
        tell
    }

    /// The ears can't tell for a moment, as while the lamp speaks: what waited is told as it is. What goes on may still do so.
    pub(crate) fn unsaid(&mut self, now_us: u64) -> Vec<Sound> {
        self.said_us = Some(now_us);
        let sudden = self.sudden_us.take().map(|began_us| Sound {
            what: What::Sudden,
            since_us: began_us,
            last_us: now_us,
            names: self.around(began_us),
        });
        self.windows.clear();
        let named = self.named.take();
        let tell: Vec<Sound> = named.into_iter().chain(sudden).collect();
        tell.into_iter().map(|sound| self.told(sound)).collect()
    }

    /// The ears hear nothing any more, or are gone: nobody will know how long a sound still goes on, so each is told with when
    /// it was heard last.
    pub(crate) fn unheard(&mut self, now_us: u64) -> Vec<Sound> {
        let mut tell = self.unsaid(now_us);
        self.said_us = None;
        tell.extend(Self::over(self.open.drain(..)));
        tell
    }

    /// The same, once nothing has come from them for too long.
    pub(crate) fn tick(&mut self, now_us: u64) -> Vec<Sound> {
        let gone = |at: u64| now_us.saturating_sub(at) > SOUND_US;
        self.listening.take_if(|_| gone(self.word_us));
        if self.said_us.is_some_and(gone) {
            return self.unheard(now_us);
        }
        Vec::new()
    }
}
