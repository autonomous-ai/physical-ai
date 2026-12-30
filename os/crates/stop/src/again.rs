//! A second look at what may have been a stop word over the lamp's own voice (`stop/looked`, contract 0.551).
//!
//! Under its own voice a soft "stop" reaches the bar seldom, and where it does no reader may be able to write it. What hides it
//! is what the canceller leaves of that voice, and in a piece that is over it can be taken out far better ([`crate::behind`]). So
//! each hint, far under the bar, is looked at once more: the same model over the last seconds as they were heard, and over
//! the same seconds without the lamp's voice. A person's word stays in both; what was only the lamp's goes in the second.
//!
//! It is told, and decides nothing here. It looks once, as the hint comes, and never again until it likes the answer.
use crate::behind;
use pai_bus::{Bus, monotonic_us, service::Calls};
use pai_msgs::{StopLooked, sound_pair};
use pai_name::{
    hear::{Hearer, STEP},
    quiet::Quiet,
};
use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender},
    time::Duration,
};

/// The model with what it hears by.
pub type Model = Quiet<Hearer>;

/// A block of `mic2/over_voice`: 20 ms.
const BLOCK: usize = 320;
/// A word counts if its score came in the last 0.9 s: a score stays up for as long.
const LAST: usize = 45 * BLOCK;
/// The model looks back over 2.03 s: with [`LAST`] that is all a look needs, to whole steps from the end of what is kept.
const NEEDS: usize = 38 * STEP;
const _: () = assert!(NEEDS >= LAST + 2_030 * 16 && NEEDS <= sound_pair::HEARD);
const _: () = assert!((sound_pair::HEARD - NEEDS).is_multiple_of(STEP));
/// The answer has to be made of four seconds in memory, no more.
const ANSWERS: Duration = Duration::from_millis(300);

/// The last four seconds of `mic2/over_voice`, while the program listens: a ring of just that size, taken at the start, so that
/// [`Self::forget`] leaves nothing of them in it.
pub struct Kept {
    ring: Vec<i16>,
    next: usize,
    filled: usize,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            ring: vec![0; sound_pair::HEARD],
            next: 0,
            filled: 0,
        }
    }
}

impl Kept {
    pub fn hear(&mut self, block: &[i16]) {
        for sample in block {
            self.ring[self.next] = *sample;
            self.next = (self.next + 1) % self.ring.len();
        }
        self.filled = (self.filled + block.len()).min(self.ring.len());
    }

    pub fn forget(&mut self) {
        self.ring.fill(0);
        (self.next, self.filled) = (0, 0);
    }

    /// All four seconds, if there are so many in one piece.
    pub fn all(&self) -> Option<Vec<i16>> {
        let (new, old) = self.ring.split_at(self.next);
        (self.filled == self.ring.len()).then(|| [old, new].concat())
    }
}

/// A hint, and the four seconds that end with it.
pub struct Hint {
    pub word_us: u64,
    /// The stamp of the block it came in: what `pai-sound` is asked by.
    pub until_us: u64,
    pub sound: Vec<i16>,
}

/// How sure the model is of a word in the last 0.9 s of `sound`, four seconds.
pub fn look(hearer: &mut Model, sound: &[i16]) -> Result<f32, String> {
    hearer.forget();
    let sound = &sound[sound.len().saturating_sub(NEEDS)..];
    let mut most = 0.0_f32;
    for (n, block) in sound.chunks_exact(BLOCK).enumerate() {
        let scores = hearer.hear(block)?.scores;
        if (n + 1) * BLOCK > sound.len() - LAST {
            most = scores.iter().fold(most, |most, score| most.max(score.name));
        }
    }
    hearer.forget();
    Ok(most.clamp(0.0, 1.0))
}

/// Both looks at a hint, `heard` and `played` as `pai-sound` gave them.
pub fn both(
    hearer: &mut Model,
    hint: &Hint,
    heard: &[i16],
    played: &[i16],
) -> Result<StopLooked, String> {
    Ok(StopLooked {
        word_us: hint.word_us,
        heard: look(hearer, &hint.sound)?,
        alone: look(hearer, &behind::clean(heard, played))?,
    })
}

/// Looks at hints again on a thread of its own, with a model of its own, so that listening never waits for it, nor for its start. One
/// at a time: a hint that comes while one is looked at isn't kept for later, when nobody would need it any more. What can't begin
/// is logged, and then no hint is taken: a stop word is heard without it as ever.
pub fn start(
    bus: &Bus,
    name: &'static str,
    model: impl FnOnce() -> io::Result<Model> + Send + 'static,
    log: fn(&str),
) -> SyncSender<Hint> {
    let (gives, hints) = mpsc::sync_channel(0);
    let bus = bus.clone();
    let looks = move || {
        let looked = model().and_then(|hearer| run(&bus, name, hearer, &hints, log));
        if let Err(error) = looked {
            log(&format!("no hint is looked at again: {error}"));
        }
    };
    let began = std::thread::Builder::new()
        .name("looks-again".into())
        .spawn(looks);
    if let Err(error) = began {
        log(&format!("no hint is looked at again: {error}"));
    }
    gives
}

/// Looks at each hint until there come none any more, and says what it made of it. What fails is logged and left out.
fn run(
    bus: &Bus,
    name: &str,
    mut hearer: Model,
    hints: &Receiver<Hint>,
    log: fn(&str),
) -> io::Result<()> {
    let mut says = bus.publisher_declared(StopLooked::TOPIC, &StopLooked::declaration(), name)?;
    let calls = Calls::new_private_from(
        bus,
        sound_pair::SERVICE,
        sound_pair::TYPE,
        name,
        sound_pair::SERVER,
    );
    while let Ok(hint) = hints.recv() {
        let began_us = monotonic_us();
        let ask = sound_pair::SoundPair {
            until_us: hint.until_us,
        };
        let id = format!("stop-{}", hint.word_us);
        let answer = calls.call_attached(
            &id,
            &serde_json::json!(ask),
            None,
            sound_pair::BYTES,
            ANSWERS,
        );
        let looked = (answer.map_err(|error| error.to_string()))
            .and_then(|answer| {
                let bytes = answer.1.unwrap_or_default();
                sound_pair::both(&bytes).ok_or("no pair of sounds came".into())
            })
            .and_then(|(heard, played)| both(&mut hearer, &hint, &heard, &played));
        match looked {
            Ok(looked) => {
                let _ = says.publish_json(monotonic_us(), &looked);
                log(&format!(
                    "looked again: heard={:.3} without_its_voice={:.3} sure={:.2} took_ms={}",
                    looked.heard,
                    looked.alone,
                    looked.sure(),
                    (monotonic_us() - began_us) / 1_000
                ));
            }
            Err(why) => log(&format!("not looked at again: {why}")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_seconds_are_kept_in_one_piece_or_none() {
        let mut kept = Kept::default();
        for n in 0..199_i16 {
            kept.hear(&[n; BLOCK]);
        }
        assert_eq!(kept.all(), None, "a block too few");
        for n in 199..230_i16 {
            kept.hear(&[n; BLOCK]);
        }
        let all = kept.all().unwrap();
        assert_eq!(
            (all.len(), all[0], all[all.len() - 1]),
            (sound_pair::HEARD, 30, 229)
        );
        kept.forget();
        kept.hear(&[1; BLOCK]);
        assert_eq!(kept.all(), None);
    }

    /// Nothing of the sound is left in its memory, whatever was heard before and however often it was forgotten.
    #[test]
    fn a_muted_room_leaves_nothing_in_it() {
        let mut kept = Kept::default();
        for blocks in [3, 450, 199, 7] {
            for _ in 0..blocks {
                kept.hear(&[77; BLOCK]);
            }
            kept.forget();
            assert_eq!(kept.ring.capacity(), sound_pair::HEARD);
            assert!(kept.ring.iter().all(|sample| *sample == 0));
        }
    }

    /// Without a second model, or a thread for it, nobody takes a hint, and whoever gives one goes on.
    #[test]
    fn where_it_cannot_begin_the_ear_goes_on() {
        let root = std::env::temp_dir().join(format!("stop-again-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let none = || Err(io::Error::other("no memory for it"));
        let gives = start(&bus, "stop", none, |_| ());
        let mut hint = Hint {
            word_us: 1,
            until_us: 1,
            sound: Vec::new(),
        };
        let until = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            match gives.try_send(hint) {
                Ok(()) => panic!("nobody is there to take it"),
                Err(mpsc::TrySendError::Disconnected(_)) => break,
                Err(mpsc::TrySendError::Full(back)) => hint = back,
            }
            assert!(std::time::Instant::now() < until, "it never ended");
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
