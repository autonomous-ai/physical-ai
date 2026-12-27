//! What the sounds in the room were like, for whoever asks "what was that?" (contract 0.494): `ears/head_classes`, which hears
//! them by the microphone in the head. Nobody is told of them by themselves, as a name is a guess and is taken for a fact.
use crate::{listening::Ears, view::SUDDEN_APART_US};
use pai_msgs::{
    OwnVoiceEvidence, SoundClasses, SoundGuess, SoundHeard, SoundKind, SoundScores, SoundsHeard,
};
use std::collections::VecDeque;

#[derive(Debug, Default)]
pub(crate) struct Sounds {
    ears: Ears,
    /// Oldest first.
    heard: VecDeque<SoundHeard>,
}

/// The names of a window, surest first: those the model is surer of than not. None where it is surer of talk, music or a
/// laugh, which the world tells by themselves.
fn names(kinds: &[SoundKind], scores: &SoundScores) -> Vec<SoundGuess> {
    let told_already = scores.speech.max(scores.music).max(scores.laughter);
    if kinds
        .first()
        .is_none_or(|surest| surest.score <= told_already)
    {
        return Vec::new();
    }
    let sure = kinds.iter().filter(|kind| kind.score > 0.5);
    let guess = sure.map(|kind| SoundGuess {
        name: kind.name.clone(),
        sure_percent: (kind.score * 100.0).round() as u8,
    });
    guess.take(SoundGuess::MOST).collect()
}

/// Whether both are the same sound: the surest name of one is among the other's.
fn alike(one: &[SoundGuess], other: &[SoundGuess]) -> bool {
    let of = |list: &[SoundGuess], other: &[SoundGuess]| {
        (list.first()).is_some_and(|surest| other.iter().any(|one| one.name == surest.name))
    };
    of(one, other) || of(other, one)
}

/// The names of both, each as sure as it was at most.
fn both(mut one: Vec<SoundGuess>, other: Vec<SoundGuess>) -> Vec<SoundGuess> {
    for guess in other {
        match one.iter_mut().find(|known| known.name == guess.name) {
            Some(known) => known.sure_percent = known.sure_percent.max(guess.sure_percent),
            None => one.push(guess),
        }
    }
    one.sort_by_key(|guess| std::cmp::Reverse(guess.sure_percent));
    one.truncate(SoundGuess::MOST);
    one
}

impl Sounds {
    /// What the ears say at `at_us`, on the bus's clock.
    pub(crate) fn hear(&mut self, sound: &SoundClasses, at_us: u64) {
        let (window, scores, kinds, own) = match sound {
            SoundClasses::Unavailable { reason } => return self.ears.cannot(*reason, at_us),
            SoundClasses::Scored {
                window,
                scores,
                kinds,
                own_voice,
                ..
            } => (window, scores, kinds, own_voice),
        };
        self.ears.heard(at_us);
        let names = names(kinds, scores);
        // Where nobody knows whose it is, it may be the lamp's own.
        if *own != OwnVoiceEvidence::Clear || names.is_empty() {
            return;
        }
        // The window's own clock needn't be the bus's: it is taken as it lies before the moment it was scored.
        let on_the_bus =
            |own_us: u64| at_us.saturating_sub(window.completed_us.saturating_sub(own_us));
        let (since_us, until_us) = (on_the_bus(window.start_us), on_the_bus(window.end_us));
        let goes_on = |known: &&mut SoundHeard| {
            since_us <= known.until_us.saturating_add(SUDDEN_APART_US)
                && alike(&known.sounded_like, &names)
        };
        if let Some(known) = self.heard.iter_mut().rev().find(goes_on) {
            known.until_us = until_us;
            known.sounded_like = both(std::mem::take(&mut known.sounded_like), names);
            return;
        }
        if self.heard.len() == SoundsHeard::MOST {
            self.heard.pop_front();
        }
        self.heard.push_back(SoundHeard {
            since_us,
            until_us,
            sounded_like: names,
        });
    }

    /// A forget takes what was heard before it, as it does what was said.
    pub(crate) fn forget(&mut self, at_us: u64) {
        self.heard.retain(|sound| sound.since_us > at_us);
    }

    /// None while nobody says.
    pub(crate) fn at(&self, now_us: u64) -> Option<SoundsHeard> {
        Some(SoundsHeard {
            listening: self.ears.at(now_us)?,
            heard: self.heard.iter().cloned().collect(),
        })
    }
}
