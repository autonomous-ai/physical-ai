//! The virtual lamp's microphone and speaker, for `pai-sim` on a developer's computer: `mic1/audio`, which it
//! publishes from the computer's or the browser's microphone, and `speaker1/play`, which it plays. Off unless
//! `--microphone bus:mic1` and `--speaker bus:speaker1` ask for them, and in no product unit.
use crate::{card::Card, log};
use pai_audio::{
    CAPTURE_RATE, CAPTURE_SAMPLES, RENDER_SAMPLES,
    capture::{CaptureConfig, CaptureFormat},
    device::{CaptureDevice, CaptureStatus, ConfigureError, DeviceFault, DeviceState, errno},
    soft_pcm::SoftPcm,
};
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::Audio;
use std::{collections::VecDeque, io, path::Path, time::Duration};

/// What asks for the microphone, and for the speaker.
pub const MICROPHONE: &str = "bus:mic1";
pub const SPEAKER: &str = "bus:speaker1";
/// The most sound held for a slow reader, 1 s.
const MOST_HELD: usize = CAPTURE_RATE as usize;
/// How long a block of the speaker's may wait on the bus, as `pai-control`'s.
const LASTS: Duration = Duration::from_millis(250);

/// Mono sound of `rate`, or none.
fn sound(payload: &[u8], rate: u32) -> Option<impl Iterator<Item = i16>> {
    let (header, bytes) = Audio::split(payload).ok()?;
    let usable = header.sample_rate == rate
        && header.channels == 1
        && header.sample_format == Audio::S16LE
        && bytes.len().is_multiple_of(2);
    let samples = bytes.chunks_exact(2);
    usable.then(|| samples.map(|two| i16::from_le_bytes([two[0], two[1]])))
}

fn fault(call: &'static str) -> impl Fn(io::Error) -> DeviceFault {
    move |error| DeviceFault::new(call, error.raw_os_error().unwrap_or(errno::IO))
}

/// [`MICROPHONE`]. Its device name is its bus's directory.
pub struct BusMicrophone {
    sound: Subscriber,
    held: VecDeque<i16>,
}

impl BusMicrophone {
    fn take_in(&mut self) -> Result<(), DeviceFault> {
        while let Some(message) = self.sound.recv(Duration::ZERO).map_err(fault("bus_recv"))? {
            self.held
                .extend(sound(&message.payload, CAPTURE_RATE).into_iter().flatten());
            let more = self.held.len().saturating_sub(MOST_HELD);
            self.held.drain(..more);
        }
        Ok(())
    }
}

impl CaptureDevice for BusMicrophone {
    fn open(root: &str) -> Result<Self, DeviceFault> {
        let bus = Bus::new(Path::new(root)).map_err(fault("bus_open"))?;
        let sound = bus
            .subscribe_typed(Audio::TOPICS[0], crate::serve::NAME, Audio::TYPE)
            .map_err(fault("bus_subscribe"))?;
        Ok(Self {
            sound,
            held: VecDeque::new(),
        })
    }

    fn configure(&mut self, config: CaptureConfig) -> Result<CaptureFormat, ConfigureError> {
        Ok(CaptureFormat {
            rate: CAPTURE_RATE,
            channels: 1,
            period_frames: CAPTURE_SAMPLES as i64,
            buffer_frames: config.requested_frames(),
            monotonic_status_timestamps: false,
        })
    }

    fn start(&mut self) -> Result<(), DeviceFault> {
        Ok(())
    }

    fn read(&mut self, into: &mut [i16]) -> Result<usize, DeviceFault> {
        self.take_in()?;
        if self.held.is_empty() {
            return Err(DeviceFault::new("read", errno::AGAIN));
        }
        let frames = into.len().min(self.held.len());
        for (target, sample) in into.iter_mut().zip(self.held.drain(..frames)) {
            *target = sample;
        }
        Ok(frames)
    }

    fn status(&mut self) -> Result<CaptureStatus, DeviceFault> {
        self.take_in()?;
        Ok(CaptureStatus {
            state: DeviceState::Running,
            monotonic_us: None,
            available: self.held.len() as i64,
            delayed: self.held.len() as i64,
        })
    }

    fn discard(&mut self) -> Result<(), DeviceFault> {
        self.held.clear();
        Ok(())
    }
}

/// [`SPEAKER`]: it drains at a card's pace, and each block it takes goes out on the bus.
pub fn speaker(bus: &Bus) -> io::Result<Card> {
    let declared = Audio::speaker_declaration().lasting(LASTS);
    let mut plays = bus.publisher_declared(Audio::PLAY_TOPIC, &declared, crate::serve::NAME)?;
    plays.expires_after(Some(LASTS));
    let (mut sequence, mut refused) = (0, false);
    let queue = SoftPcm::real_time(move |taken: &[i16]| {
        let header = Audio {
            sample_rate: Audio::SPEAKER_SAMPLE_RATE,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence,
        };
        sequence += 1;
        let bytes: Vec<u8> = taken.iter().flat_map(|s| s.to_le_bytes()).collect();
        let said = header
            .block(&bytes)
            .and_then(|payload| plays.publish_bytes(monotonic_us(), Audio::ENCODING, &payload));
        if let Err(error) = said
            && !std::mem::replace(&mut refused, true)
        {
            log(&format!("{}: {error}", Audio::PLAY_TOPIC));
        }
    });
    Ok(Card {
        queue: Box::new(queue),
        ahead: RENDER_SAMPLES * 2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::{MICROPHONE as CLEANED, serve};
    use pai_msgs::{GateSenses, MicrophoneSound, PlayedEnd, SpeakerPlay, SpeakerPlayed};
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        thread,
        time::Instant,
    };

    /// Ends the program when the test ends, also by a failure: its thread is waited for.
    struct Ends<'a>(&'a AtomicBool);

    impl Drop for Ends<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }

    /// The program as `pai-sim` has it: a microphone's blocks go in on `mic1/audio` and come out cleaned; an ask goes
    /// in on `speaker/play` and comes out on `speaker1/play`, to the sample. On a busy computer the bus drops what waits
    /// too long to be read. So the last block is said again while nothing is told, as `pai-speak` does.
    #[test]
    fn it_runs_with_the_virtual_lamps_microphone_and_speaker() {
        let root = std::env::temp_dir().join(format!("snd-{}-virtual", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let made = |topic, declared: pai_bus::Declaration| {
            bus.publisher_declared(topic, &declared, "test").unwrap()
        };
        let mut microphone = made(Audio::TOPICS[0], Audio::declaration());
        let mut senses = made(GateSenses::TOPIC, GateSenses::declaration());
        let mut plays = made(SpeakerPlay::TOPIC, SpeakerPlay::declaration());
        let hears = |topic| bus.subscribe(topic, "test").unwrap();
        let (mut out, mut cleaned) = (hears(Audio::PLAY_TOPIC), hears(CLEANED));
        let mut played = hears(SpeakerPlayed::TOPIC);
        let stop = AtomicBool::new(false);
        let name = root.to_str().unwrap();
        thread::scope(|scope| {
            let ends = Ends(&stop);
            let runs = scope
                .spawn(|| serve::<BusMicrophone>(&bus, name, || speaker(&bus), |_| None, &stop));
            let words: Vec<i16> = (1..=4_800).collect();
            let bytes = |samples: &[i16]| -> Vec<u8> {
                samples.iter().flat_map(|s| s.to_le_bytes()).collect()
            };
            let mut plays = |from: usize| {
                let header = SpeakerPlay {
                    before: None,
                    of: Some("a".into()),
                    from: from as u64,
                    last: from + 2_400 == words.len(),
                    drop: false,
                    warns: false,
                };
                let payload = header.block(&bytes(&words[from..from + 2_400])).unwrap();
                plays
                    .publish_bytes(monotonic_us(), Audio::ENCODING, &payload)
                    .unwrap();
            };
            let holds = SpeakerPlayed::declaration().lifespan_ms.unwrap();
            let holds = Duration::from_millis(holds);
            let (mut told, mut sequence, mut heard) = (None::<Instant>, 0, 0);
            let (mut sounds, mut end) = (Vec::new(), None);
            let began = Instant::now();
            while end.is_none() || heard < 10 {
                assert!(began.elapsed() < Duration::from_secs(20), "{heard} {end:?}");
                let open = GateSenses {
                    open: true,
                    why: None,
                    name: false,
                };
                senses.publish_json(monotonic_us(), &open).unwrap();
                let header = Audio {
                    sample_rate: 16_000,
                    channels: 1,
                    sample_format: Audio::S16LE.into(),
                    sequence,
                };
                sequence += 1;
                let payload = header.block(&bytes(&[50; 320])).unwrap();
                microphone
                    .publish_bytes(monotonic_us(), Audio::ENCODING, &payload)
                    .unwrap();
                match told {
                    None if !bus.subscribers(SpeakerPlay::TOPIC).unwrap().is_empty() => {
                        plays(0);
                        plays(2_400);
                        told = Some(Instant::now());
                    }
                    Some(at) if end.is_none() && at.elapsed() > holds => {
                        plays(2_400);
                        told = Some(Instant::now());
                    }
                    _ => {}
                }
                thread::sleep(Duration::from_millis(20));
                while let Some(message) = out.recv(Duration::ZERO).unwrap() {
                    let (header, _) = Audio::split(&message.payload).unwrap();
                    let block: Vec<i16> = sound(&message.payload, 24_000).unwrap().collect();
                    sounds.push((header.sequence, block));
                }
                while let Some(message) = cleaned.recv(Duration::ZERO).unwrap() {
                    MicrophoneSound::split(&message.payload).unwrap();
                    heard += 1;
                }
                while let Some(message) = played.recv(Duration::ZERO).unwrap() {
                    end = message.parse::<SpeakerPlayed>().unwrap().ended.or(end);
                    told = Some(Instant::now());
                }
            }
            assert_eq!(end, Some(PlayedEnd::Whole));
            // Its samples are 1, 2, 3 and on: each block goes on where the one before it ended.
            let mut before: Option<(u64, i16)> = None;
            for (sequence, mut block) in sounds {
                block.retain(|&sample| sample != 0);
                let (Some(&first), Some(&last)) = (block.first(), block.last()) else {
                    continue;
                };
                assert!(block.iter().copied().eq(first..=last), "{first} to {last}");
                if let Some((nth, ended)) = before.filter(|(nth, _)| nth + 1 == sequence) {
                    assert_eq!(first, ended + 1, "after block {nth}");
                }
                before = Some((sequence, last));
            }
            assert!(before.is_some(), "none of its sound came");
            drop(ends);
            runs.join().unwrap().unwrap();
        });
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Sound of another form is nothing it can use.
    #[test]
    fn only_mono_sound_of_its_rate_is_taken() {
        let block = |sample_rate, channels| {
            Audio {
                sample_rate,
                channels,
                sample_format: Audio::S16LE.into(),
                sequence: 0,
            }
            .block(&[7, 0, 8, 0])
            .unwrap()
        };
        let taken = |payload: &[u8]| sound(payload, 16_000).map(Iterator::collect::<Vec<_>>);
        assert_eq!(taken(&block(16_000, 1)), Some(vec![7, 8]));
        assert_eq!(taken(&block(16_000, 2)), None);
        assert_eq!(taken(&block(24_000, 1)), None);
        assert_eq!(taken(b"{}"), None);
    }
}
