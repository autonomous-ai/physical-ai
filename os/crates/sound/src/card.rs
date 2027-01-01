//! The speaker's thread. The card's clock never stops: silence is written where there is no sound, so that the
//! canceller always knows what the speaker plays.
use crate::{AGAIN, amp::Amp, log, player::Player, reference::FromCard};
use pai_audio::{RENDER_RATE, RENDER_SAMPLES, pcm::PlaybackPcm};
use pai_bus::monotonic_us;
use pai_msgs::{SpeakerPlay, SpeakerPlayed};
use std::{
    io,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

/// How often it looks at the card. New sound is taken as it comes, not at the end of this wait.
const LOOK: Duration = Duration::from_millis(2);
/// What the card is given before it starts: two blocks, as the old voice's.
const FIRST: usize = RENDER_SAMPLES * 2;

/// An open speaker, not started yet.
pub struct Card {
    pub queue: Box<dyn PlaybackPcm>,
    /// A block is written while the card holds no more than this.
    pub ahead: usize,
}

/// What `diagnostics` says of the speaker.
#[derive(Default)]
pub struct Counts {
    pub open: AtomicBool,
    /// The card ran dry.
    pub dry: AtomicU64,
    /// Samples that never came.
    pub lost: AtomicU64,
}

struct Running {
    card: Card,
    block: [i16; RENDER_SAMPLES],
    /// How much of `block` the card has taken.
    taken: usize,
}

/// Why the card stopped.
enum Stopped {
    /// It played all it had before more came. It goes on.
    Dry,
    Gone(io::Error),
}

fn stopped(error: &pai_audio::pcm::PcmError) -> Stopped {
    if error.errno() == pai_audio::device::errno::PIPE {
        Stopped::Dry
    } else {
        Stopped::Gone(io::Error::other(error.to_string()))
    }
}

impl Running {
    /// The card with its first two blocks, all silence, and its clock running.
    fn start(card: Card, reference: &Sender<FromCard>) -> Result<Self, Stopped> {
        let _ = reference.send(FromCard::Starts);
        let running = Self {
            card,
            block: [0; RENDER_SAMPLES],
            taken: RENDER_SAMPLES,
        };
        for _ in 0..FIRST / RENDER_SAMPLES {
            let silence = [0; RENDER_SAMPLES];
            let taken = running
                .card
                .queue
                .writei(&silence)
                .map_err(|error| stopped(&error))?;
            if taken != RENDER_SAMPLES {
                return Err(Stopped::Gone(io::Error::other(
                    "an empty card took no whole block",
                )));
            }
            running.tell(&silence, reference)?;
        }
        running
            .card
            .queue
            .start()
            .map_err(|error| stopped(&error))?;
        Ok(running)
    }

    fn queued(&self) -> Result<usize, Stopped> {
        match self.card.queue.avail_delay() {
            Ok((available, queued)) if available >= 0 && queued >= 0 => Ok(queued as usize),
            Ok(_) => Err(Stopped::Dry),
            Err(error) => Err(stopped(&error)),
        }
    }

    /// Tells the canceller what the card just took, and says when its first sample sounds.
    fn tell(&self, samples: &[i16], reference: &Sender<FromCard>) -> Result<u64, Stopped> {
        let queued = self.queued()?;
        let at_us = monotonic_us();
        let _ = reference.send(FromCard::Took {
            at_us,
            queued,
            samples: samples.to_vec(),
        });
        let before = queued.saturating_sub(samples.len()) as u64;
        Ok(at_us + before * 1_000_000 / u64::from(RENDER_RATE))
    }

    /// Tells what has sounded, and writes until the card has enough.
    fn pass(
        &mut self,
        player: &mut Player,
        amp: &mut Amp,
        reference: &Sender<FromCard>,
        played: &mut impl FnMut(SpeakerPlayed),
    ) -> Result<(), Stopped> {
        loop {
            let queued = self.queued()?;
            for stretch in player.sounded(queued, monotonic_us()) {
                played(stretch);
            }
            if queued > self.card.ahead {
                return Ok(());
            }
            if self.taken == RENDER_SAMPLES {
                if amp.wakes(player.has_sound(), RENDER_SAMPLES) {
                    player.waits(&mut self.block);
                } else {
                    player.fill(&mut self.block);
                }
                amp.writes(&self.block, player.has_sound());
                self.taken = 0;
            }
            let rest = &self.block[self.taken..];
            let frames = match self.card.queue.writei(rest) {
                Ok(frames) => frames,
                Err(error) if error.errno() == pai_audio::device::errno::AGAIN => return Ok(()),
                Err(error) => return Err(stopped(&error)),
            };
            if frames == 0 {
                return Ok(());
            }
            let sounds_us = self.tell(&rest[..frames], reference);
            player.given(frames, *sounds_us.as_ref().unwrap_or(&monotonic_us()));
            self.taken += frames;
            sounds_us?;
        }
    }
}

/// Plays what `plays` brings until `stop`, or until nobody can send any more.
pub fn run(
    mut open: impl FnMut() -> io::Result<Card>,
    mut amp: Amp,
    plays: &Receiver<(SpeakerPlay, Vec<i16>)>,
    reference: &Sender<FromCard>,
    mut played: impl FnMut(SpeakerPlayed),
    counts: &Counts,
    stop: &AtomicBool,
) {
    let mut player = Player::default();
    let mut running: Option<Running> = None;
    let mut tried: Option<Instant> = None;
    let mut why = String::new();
    while !stop.load(Ordering::Relaxed) {
        let mut next = match plays.recv_timeout(LOOK) {
            Ok(play) => Some(play),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some((play, samples)) = next {
            player.take(play, samples);
            next = plays.try_recv().ok();
        }
        if running.is_none() && tried.is_none_or(|at| at.elapsed() >= AGAIN) {
            tried = Some(Instant::now());
            let started = open().map_err(Stopped::Gone);
            match started.and_then(|card| Running::start(card, reference)) {
                Ok(card) => {
                    log("the speaker is open");
                    counts.open.store(true, Ordering::Relaxed);
                    why.clear();
                    running = Some(card);
                }
                Err(Stopped::Dry) => {}
                Err(Stopped::Gone(error)) => {
                    let now = error.to_string();
                    if now != why {
                        log(&format!("the speaker doesn't open: {now}"));
                        why = now;
                    }
                }
            }
        }
        match running
            .as_mut()
            .map(|card| card.pass(&mut player, &mut amp, reference, &mut played))
        {
            Some(Ok(())) => {}
            Some(Err(Stopped::Dry)) => {
                counts.dry.fetch_add(1, Ordering::Relaxed);
                // All it had has sounded, and the rest of the ask goes on after the pause.
                for stretch in player.sounded(0, monotonic_us()) {
                    played(stretch);
                }
                let again = running.take().map(|running| {
                    let Running { card, block, taken } = running;
                    let ready = card.queue.prepare().map_err(|error| stopped(&error));
                    ready
                        .and_then(|()| Running::start(card, reference))
                        .map(|card| Running {
                            block,
                            taken,
                            ..card
                        })
                });
                match again {
                    Some(Ok(card)) => running = Some(card),
                    _ => {
                        amp.off();
                        gone("it did not start again", &mut player, &mut played, counts);
                    }
                }
            }
            Some(Err(Stopped::Gone(error))) => {
                running = None;
                amp.off();
                gone(&error.to_string(), &mut player, &mut played, counts);
            }
            // Nobody hears it: each ask is told so as it comes.
            None => {
                for stretch in player.fail(monotonic_us()) {
                    played(stretch);
                }
            }
        }
        counts.lost.store(player.lost, Ordering::Relaxed);
        for line in player.told_silences.drain(..) {
            let _ = reference.send(FromCard::Says(line));
        }
    }
}

fn gone(why: &str, player: &mut Player, played: &mut impl FnMut(SpeakerPlayed), counts: &Counts) {
    log(&format!("the speaker stopped: {why}"));
    counts.open.store(false, Ordering::Relaxed);
    for stretch in player.fail(monotonic_us()) {
        played(stretch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_audio::soft_pcm::SoftPcm;
    use std::sync::{Arc, Mutex, mpsc};

    /// Four seconds of the card's own clock, looked at every 2 ms: it never holds more than 30 ms, never runs dry, and
    /// every sample it took went to the canceller too, silence and all.
    #[test]
    fn the_cards_clock_never_stops_and_the_canceller_is_told_every_sample() {
        for blocks in [1, 2] {
            let clock = Arc::new(AtomicU64::new(0));
            let out = Arc::new(Mutex::new(Vec::new()));
            let (now, taken) = (clock.clone(), out.clone());
            let queue = SoftPcm::with_clock(
                move || now.load(Ordering::Relaxed),
                move |samples: &[i16]| taken.lock().unwrap().extend_from_slice(samples),
            );
            let card = Card {
                queue: Box::new(queue),
                ahead: RENDER_SAMPLES * blocks,
            };
            let (reference, told) = mpsc::channel();
            let Ok(mut running) = Running::start(card, &reference) else {
                panic!("it starts");
            };
            let mut player = Player::default();
            let mut amp = Amp::new(None);
            let words: Vec<i16> = (0..24_000).map(|at| at % 30_000 + 1).collect();
            let mut played = Vec::new();
            for look in 0..2_000u64 {
                clock.store(look * 2_000, Ordering::Relaxed);
                // Handed over 100 ms ahead, from the first second on.
                if look >= 500 && look % 10 == 0 {
                    let at = (look as usize - 500) / 10 * 480;
                    for from in [at, at + 480, at + 960] {
                        if from < words.len() {
                            let play = SpeakerPlay {
                                before: None,
                                of: Some("a".into()),
                                from: from as u64,
                                last: from + 480 == words.len(),
                                drop: false,
                            };
                            let samples = words[from..from + 480].to_vec();
                            player.take(play, samples);
                        }
                    }
                }
                let pass = running.pass(&mut player, &mut amp, &reference, &mut |told| {
                    played.push(told);
                });
                assert!(pass.is_ok(), "look {look}");
                let queued = running.queued().unwrap_or(0);
                let least = RENDER_SAMPLES * blocks - 48;
                assert!((least..=720).contains(&queued), "look {look}: {queued}");
            }
            let out = out.lock().unwrap();
            let begins = out.iter().position(|&sample| sample != 0).unwrap();
            assert!(
                out[begins..begins + words.len()] == words,
                "a gap in the words"
            );
            assert!(
                out[begins + words.len()..]
                    .iter()
                    .all(|&sample| sample == 0)
            );
            assert_eq!(
                played.last().unwrap().ended,
                Some(pai_msgs::PlayedEnd::Whole)
            );
            assert_eq!(played.last().unwrap().to, words.len() as u64);
            let mut heard = Vec::new();
            for said in told.try_iter() {
                if let FromCard::Took { samples, .. } = said {
                    heard.extend(samples);
                }
            }
            assert!(heard == *out);
        }
    }

    /// With an amplifier to switch: it goes off when nothing has sounded for half a second, no sample of the words goes to the card in the 80 ms behind
    /// its switching on, none is lost by that, and half a second behind the last it is off again.
    #[test]
    fn no_sample_goes_to_an_amplifier_that_is_off_or_still_wakes() {
        let clock = Arc::new(AtomicU64::new(0));
        let out = Arc::new(Mutex::new(Vec::new()));
        let (now, taken) = (clock.clone(), out.clone());
        let queue = SoftPcm::with_clock(
            move || now.load(Ordering::Relaxed),
            move |samples: &[i16]| taken.lock().unwrap().extend_from_slice(samples),
        );
        let card = Card {
            queue: Box::new(queue),
            ahead: RENDER_SAMPLES,
        };
        let (reference, _told) = mpsc::channel();
        let Ok(mut running) = Running::start(card, &reference) else {
            panic!("it starts");
        };
        // How much the card had been given at each change.
        let (changes, at) = (Arc::new(Mutex::new(Vec::new())), out.clone());
        let changed = changes.clone();
        let mut amp = Amp::new(Some(Box::new(move |on| {
            changed.lock().unwrap().push((on, at.lock().unwrap().len()));
            Ok(())
        })));
        let mut player = Player::default();
        let words = vec![7i16; 24_000];
        let mut played = Vec::new();
        for look in 0..5_000u64 {
            clock.store(look * 2_000, Ordering::Relaxed);
            // An ask with no sound of its own is over just before: the words behind it don't slip through in its block.
            if look == 1_500 {
                for (of, samples) in [("none", Vec::new()), ("a", words.clone())] {
                    let play = SpeakerPlay {
                        of: Some(of.into()),
                        last: true,
                        ..SpeakerPlay::default()
                    };
                    player.take(play, samples);
                }
            }
            let pass = running.pass(&mut player, &mut amp, &reference, &mut |told| {
                played.push(told);
            });
            assert!(pass.is_ok(), "look {look}");
        }
        let out = out.lock().unwrap();
        let begins = out.iter().position(|&sample| sample != 0).unwrap();
        assert!(
            out[begins..begins + words.len()] == words,
            "a gap in the words"
        );
        let ends = begins + words.len();
        let changes = changes.lock().unwrap();
        let [(true, 0..=960), (false, _), (true, on), (false, off)] = changes[..] else {
            panic!("{changes:?}");
        };
        let block = RENDER_SAMPLES;
        let rate = RENDER_RATE as usize;
        assert!(
            (rate * 2 / 25..=rate * 2 / 25 + block).contains(&(begins - on)),
            "{on} {begins}"
        );
        assert!(
            (rate / 2 - block..=rate / 2 + block).contains(&(off - ends)),
            "{ends} {off}"
        );
        assert_eq!(
            played.last().unwrap().ended,
            Some(pai_msgs::PlayedEnd::Whole)
        );
    }

    /// Six seconds of pure silence within what plays, as between two songs: the amplifier stays on, and nothing comes late.
    #[test]
    fn a_silence_within_an_ask_switches_nothing() {
        let clock = Arc::new(AtomicU64::new(0));
        let out = Arc::new(Mutex::new(Vec::new()));
        let (now, taken) = (clock.clone(), out.clone());
        let queue = SoftPcm::with_clock(
            move || now.load(Ordering::Relaxed),
            move |samples: &[i16]| taken.lock().unwrap().extend_from_slice(samples),
        );
        let card = Card {
            queue: Box::new(queue),
            ahead: RENDER_SAMPLES,
        };
        let (reference, _told) = mpsc::channel();
        let Ok(mut running) = Running::start(card, &reference) else {
            panic!("it starts")
        };
        let (changes, at) = (Arc::new(Mutex::new(Vec::new())), out.clone());
        let changed = changes.clone();
        let mut amp = Amp::new(Some(Box::new(move |on| {
            changed.lock().unwrap().push((on, at.lock().unwrap().len()));
            Ok(())
        })));
        let mut player = Player::default();
        let rate = RENDER_RATE as usize;
        let mut words = vec![7i16; 2 * rate];
        words.extend(vec![0i16; 6 * rate]);
        words.extend(vec![7i16; rate]);
        for look in 0..8_500u64 {
            clock.store(look * 2_000, Ordering::Relaxed);
            if look == 1_500 {
                player.take(
                    SpeakerPlay {
                        of: Some("a".into()),
                        last: true,
                        ..SpeakerPlay::default()
                    },
                    words.clone(),
                );
            }
            assert!(
                running
                    .pass(&mut player, &mut amp, &reference, &mut |_| {})
                    .is_ok()
            );
        }
        let out = out.lock().unwrap();
        let begins = out.iter().position(|&sample| sample != 0).unwrap();
        let ends = out.iter().rposition(|&sample| sample != 0).unwrap() + 1;
        let changes = changes.lock().unwrap();
        assert_eq!(changes.len(), 4, "{changes:?}");
        assert_eq!(ends - begins, words.len());
    }
}
