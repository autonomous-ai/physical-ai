//! The program's loop: the gate and `speaker/play` off the bus, and what was heard and played onto it.
use crate::{
    amp::{self, Amp},
    card::{self, Card},
    log,
    microphone::{self, Block, Gate, Hears},
    pair::Pairs,
    speaker_check::Check,
};
use pai_audio::{BLOCK_MS, CAPTURE_RATE, device::CaptureDevice};
use pai_bus::{Bus, Publisher, Subscriber, Writer, monotonic_us, service::Server};
use pai_msgs::{
    Audio, Diagnostic, GateSenses, Level, MicrophoneSound, SpeakerPlay, SpeakerPlayed, sound_pair,
};
use std::{
    io,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

/// The name it publishes under and reports as.
pub const NAME: &str = "sound";
/// Microphone 2 with the lamp's own sound taken out.
pub const MICROPHONE: &str = Audio::TOPICS[1];
/// The longest wait before it looks at the gate and the stop.
const LOOK: Duration = Duration::from_millis(10);
const REPORT: Duration = Duration::from_millis(950);
/// A message of sound: two of the microphone's blocks, 20 ms.
const MESSAGE_US: u64 = 2 * BLOCK_MS as u64 * 1_000;

/// Subscribes to what one writer alone may say. Off Linux no kernel names a writer, and a test is no service.
fn from(bus: &Bus, topic: &str, of: &str, writers: &'static [Writer]) -> io::Result<Subscriber> {
    if cfg!(all(target_os = "linux", not(test))) {
        bus.subscribe_from(topic, NAME, of, writers)
    } else {
        bus.subscribe_typed(topic, NAME, of)
    }
}

/// Hands `pai-stop` the last seconds of the microphone and of the speaker, for each ask, until `over`. It never ends the
/// program: without it a stop word is heard as ever, and only not looked at again.
fn gives_pairs(mut asks: Server, pairs: &Pairs, over: &AtomicBool) {
    while !over.load(Ordering::Relaxed) {
        let ask = match asks.recv(LOOK) {
            Ok(Some(ask)) => ask,
            Ok(None) => continue,
            // Of one caller: the next look takes the next.
            Err(error) => {
                log(&format!("{}: {error}", sound_pair::SERVICE));
                thread::sleep(LOOK);
                continue;
            }
        };
        let asked = serde_json::from_value::<sound_pair::SoundPair>(ask.body.clone());
        let both = asked.map_err(|error| error.to_string()).and_then(|asked| {
            let both = pairs.until(asked.until_us);
            both.map(|both| (asked, both))
                .ok_or(sound_pair::NONE.into())
        });
        let done = match both {
            Ok((asked, (heard, played))) => {
                let attached = sound_pair::attached(&heard, &played);
                asks.reply_attached(ask, Ok(serde_json::json!(asked)), Some(&attached))
            }
            Err(why) => asks.reply(ask, Err(why)),
        };
        if let Err(error) = done {
            log(&format!("{}: not answered: {error}", sound_pair::SERVICE));
        }
    }
}

enum Told {
    Heard(Box<Block>),
    Played(SpeakerPlayed),
}

/// `pai-name`'s name on the bus: a subscriber's socket begins with it.
const NAME_LISTENER: &str = "name";

/// The microphone's topics, 20 ms to a message.
struct Microphone {
    bus: Bus,
    sound: Publisher,
    over_voice: Publisher,
    /// A sleeping lamp's, for `pai-name` alone.
    asleep: Publisher,
    /// Somebody else listens there, as said in the journal last.
    another: Option<String>,
    first: Option<Box<Block>>,
    sequence: u64,
    said_us: Option<u64>,
}

impl Microphone {
    fn hears(&mut self, block: Box<Block>) -> io::Result<()> {
        if block.begins {
            self.first = None;
            // What is missing before it counts as lost, however short.
            if let Some(said) = self.said_us {
                self.sequence += (block.at_us.saturating_sub(said) / MESSAGE_US).max(1);
            }
        }
        // Two halves make a message only if both are for the same one.
        let first = (self.first.take()).filter(|first| first.hears == block.hears);
        let Some(first) = first else {
            self.first = Some(block);
            return Ok(());
        };
        let header = MicrophoneSound {
            audio: Audio {
                sample_rate: CAPTURE_RATE,
                channels: 1,
                sample_format: Audio::S16LE.into(),
                sequence: self.sequence,
            },
            own: first.own.filter(|_| first.own == block.own),
        };
        self.sequence += 1;
        self.said_us = Some(block.at_us);
        let bytes = |first: &[i16], second: &[i16]| -> Vec<u8> {
            first
                .iter()
                .chain(second)
                .flat_map(|sample| sample.to_le_bytes())
                .collect()
        };
        if block.hears == Hears::ItsName {
            return self.for_its_name(
                block.at_us,
                &header.block(&bytes(&first.sound, &block.sound))?,
            );
        }
        // The same moment of the room, so it is the same one's. It goes first: whoever goes by the other finds it there.
        let kept = header.block(&bytes(&first.over_voice, &block.over_voice))?;
        self.over_voice
            .publish_bytes(block.at_us, Audio::ENCODING, &kept)?;
        let sound = header.block(&bytes(&first.sound, &block.sound))?;
        self.sound
            .publish_bytes(block.at_us, Audio::ENCODING, &sound)?;
        Ok(())
    }

    /// To `pai-name`, and to nobody if anybody else listens: looked at before each message, as one may come at any time.
    fn for_its_name(&mut self, at_us: u64, sound: &[u8]) -> io::Result<()> {
        let listeners = self.bus.subscribers(Audio::SLEEP_TOPIC)?;
        let another = (listeners.iter().filter(|one| one.listening))
            .find(|one| one.socket.split('.').next() != Some(NAME_LISTENER))
            .map(|one| one.socket.clone());
        if another.is_some() {
            if self.another != another {
                log(&format!(
                    "{}: {another:?} listens too: nothing is said there",
                    Audio::SLEEP_TOPIC
                ));
                self.another = another;
            }
            return Ok(());
        }
        self.another = None;
        self.asleep.publish_bytes(at_us, Audio::ENCODING, sound)?;
        Ok(())
    }
}

/// Runs until `stop`. An error is one that only a fresh start mends.
pub fn serve<D: CaptureDevice>(
    bus: &Bus,
    microphone: &str,
    open_speaker: impl FnMut() -> io::Result<Card> + Send,
    stop: &AtomicBool,
) -> io::Result<()> {
    let sound = Audio::declaration();
    let mut ears = Microphone {
        bus: bus.clone(),
        asleep: bus.publisher_declared(Audio::SLEEP_TOPIC, &sound, NAME)?,
        another: None,
        sound: bus.publisher_declared(MICROPHONE, &sound, NAME)?,
        over_voice: bus.publisher_declared(Audio::OVER_VOICE_TOPIC, &sound, NAME)?,
        first: None,
        sequence: 0,
        said_us: None,
    };
    let mut says =
        bus.publisher_declared(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), NAME)?;
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let writers = GateSenses::WRITERS;
    let mut senses = from(bus, GateSenses::TOPIC, GateSenses::TYPE, writers)?;
    let writers = SpeakerPlay::WRITERS;
    let mut asks = from(bus, SpeakerPlay::TOPIC, SpeakerPlay::TYPE, writers)?;

    let mut check = Check::on(bus)?;
    let pair_asks = Server::bind_private(
        bus,
        sound_pair::SERVICE,
        sound_pair::TYPE,
        NAME,
        sound_pair::CALLERS,
    );
    let pairs = Pairs::default();

    let gate = Gate::default();
    let refused = AtomicU64::new(0);
    let (speaker_counts, microphone_counts) =
        (card::Counts::default(), microphone::Counts::default());
    let (plays, to_play) = mpsc::channel();
    let (from_card, reference) = mpsc::channel();
    let (tells, told) = mpsc::channel();
    let over = AtomicBool::new(false);
    log(&format!("started, listening to {microphone}"));

    thread::scope(|scope| {
        let (over, gate, refused, pairs) = (&over, &gate, &refused, &pairs);
        let (speaker_counts, microphone_counts) = (&speaker_counts, &microphone_counts);
        let named = |name: &str| thread::Builder::new().name(name.into());
        let reader = move || -> io::Result<()> {
            while !over.load(Ordering::Relaxed) {
                let Some(message) = asks.recv(LOOK)? else {
                    continue;
                };
                match SpeakerPlay::split(&message.payload) {
                    Ok((play, sound)) => {
                        let sound = sound.chunks_exact(2);
                        let samples = sound.map(|s| i16::from_le_bytes([s[0], s[1]]));
                        let _ = plays.send((play, samples.collect()));
                    }
                    Err(why) => {
                        if refused.fetch_add(1, Ordering::Relaxed) == 0 {
                            log(&format!("{}: not played: {why}", SpeakerPlay::TOPIC));
                        }
                    }
                }
            }
            Ok(())
        };
        let played = tells.clone();
        let speaker = move || {
            let played = |stretch| {
                let _ = played.send(Told::Played(stretch));
            };
            card::run(
                open_speaker,
                Amp::new(amp::of_this_board()),
                &to_play,
                &from_card,
                played,
                speaker_counts,
                over,
            );
        };
        let hears = move || {
            let heard = |block| {
                let _ = tells.send(Told::Heard(Box::new(block)));
            };
            let counts = microphone_counts;
            microphone::run::<D>(microphone, gate, &reference, pairs, heard, counts, over)
                .map_err(|error| io::Error::other(error.to_string()))
        };
        let result = (|| {
            let reader = named("speaker-play").spawn_scoped(scope, reader)?;
            let speaker = named("speaker").spawn_scoped(scope, speaker)?;
            let hears = named("microphone").spawn_scoped(scope, hears)?;
            // Without it no stop word is looked at again; the lamp still speaks and hears.
            let answers = pair_asks.and_then(|asks| {
                named("sound-pair").spawn_scoped(scope, move || gives_pairs(asks, pairs, over))
            });
            if let Err(error) = answers {
                log(&format!(
                    "{}: nobody is answered: {error}",
                    sound_pair::SERVICE
                ));
            }
            let mut reported: Option<Instant> = None;
            while !stop.load(Ordering::Relaxed) {
                // A thread that ended says why below.
                if reader.is_finished() || speaker.is_finished() || hears.is_finished() {
                    break;
                }
                while let Some(message) = senses.recv(Duration::ZERO)? {
                    match message.parse::<GateSenses>() {
                        Ok(says) if says.open && !message.expired => {
                            gate.open_until(monotonic_us() + GateSenses::LASTS.as_micros() as u64);
                        }
                        Ok(says) if says.name && says.check().is_ok() && !message.expired => {
                            let lasts = GateSenses::LASTS.as_micros() as u64;
                            gate.for_its_name_until(monotonic_us() + lasts);
                        }
                        _ => gate.shut(),
                    }
                }
                check.answers();
                match told.recv_timeout(LOOK) {
                    Ok(Told::Heard(block)) if gate.hears() == Some(block.hears) => {
                        if block.hears == Hears::All {
                            check.hears(&block);
                        }
                        if let Err(error) = ears.hears(block) {
                            log(&format!("{MICROPHONE}: {error}"));
                        }
                    }
                    Ok(Told::Played(stretch)) => {
                        if let Err(error) = says.publish_json(monotonic_us(), &stretch) {
                            log(&format!("{}: {error}", SpeakerPlayed::TOPIC));
                        }
                    }
                    Ok(Told::Heard(_)) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if reported.is_none_or(|at| at.elapsed() >= REPORT) {
                    reported = Some(Instant::now());
                    let _ = health.publish_json(
                        monotonic_us(),
                        &report(gate, refused, speaker_counts, microphone_counts),
                    );
                    let _ = says.alive();
                    if !gate.is_open() {
                        // Closed isn't gone. One that should hear and can't is: whoever waits for its sound has to
                        // know that none comes.
                        let _ = ears.sound.alive();
                        let _ = ears.over_voice.alive();
                    }
                    if gate.hears() != Some(Hears::ItsName) {
                        let _ = ears.asleep.alive();
                    }
                }
            }
            over.store(true, Ordering::Relaxed);
            let ended = |of| move |_| io::Error::other(format!("the {of} thread failed"));
            reader.join().map_err(ended("speaker/play"))??;
            speaker.join().map_err(ended("speaker"))?;
            hears.join().map_err(ended("microphone"))?
        })();
        over.store(true, Ordering::Relaxed);
        result
    })
}

fn report(
    gate: &Gate,
    refused: &AtomicU64,
    speaker: &card::Counts,
    microphone: &microphone::Counts,
) -> Diagnostic {
    let count = |of: &AtomicU64| of.load(Ordering::Relaxed);
    let speaks = speaker.open.load(Ordering::Relaxed);
    let hears = microphone.open.load(Ordering::Relaxed);
    let (level, message) = match (speaks, hears || gate.hears().is_none()) {
        (true, true) => (Level::Ok, ""),
        (false, true) => (Level::Error, "the speaker doesn't open"),
        (true, false) => (Level::Error, "the microphone doesn't open"),
        (false, false) => (Level::Error, "neither the speaker nor the microphone opens"),
    };
    Diagnostic::new(level, NAME, message)
        .with(
            "microphone",
            match gate.hears() {
                _ if !hears => "closed",
                Some(Hears::ItsName) => "open for its name",
                _ => "open",
            },
        )
        .with("speaker_ran_dry", count(&speaker.dry))
        .with("speaker_lost_samples", count(&speaker.lost))
        .with("speaker_refused", count(refused))
        .with("microphone_stopped", count(&microphone.stopped))
        .with("canceller_begun", count(&microphone.begun))
        .with("uncancelled_blocks", count(&microphone.uncancelled))
}

#[cfg(test)]
mod tests;
