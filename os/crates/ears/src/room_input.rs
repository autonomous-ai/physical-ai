//! The room, heard by the voice board's microphone in the head: `mic2/audio`, which `pai-sound` publishes with the lamp's
//! own sound taken out. The one in the base stays the ears' own to open and to pass on (`mic1/audio`); its noise lies so
//! high that a knock or a dog across the room hardly rose over it (26 Dec, twenty sounds beside a lamp).
//!
//! It holds no sound but what the loop takes at once, and none while the senses are shut.
use crate::{BLOCK, Heard, Listener, Settings};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{Audio, MicrophoneSound, OwnVoiceEvidence};
use std::{io, time::Duration};

/// What `--room` takes for it.
pub const ROOM: &str = "bus:mic2";
const TOPIC: &str = "mic2/audio";
const NAME: &str = "ears_room";
/// The most messages looked at in one turn of the loop: a third of a second.
const AT_ONCE: usize = 16;

/// A block of the room's sound.
pub struct RoomBlock {
    pub samples: [i16; BLOCK],
    /// Its place in the microphone's count: a lost one leaves a gap.
    pub sequence: u64,
    /// When its last sample was heard.
    pub at_us: u64,
    /// What `pai-sound` knows of whose sound is left in it.
    pub own: OwnVoiceEvidence,
}

impl Drop for RoomBlock {
    fn drop(&mut self) {
        self.samples.fill(0);
    }
}

pub struct RoomInput {
    sound: Subscriber,
    settings: Settings,
    listener: Listener,
    /// Which start of its publisher the count is of.
    boot: String,
    /// When a block last came.
    came_us: Option<u64>,
}

impl RoomInput {
    pub fn on(bus: &Bus, settings: Settings) -> io::Result<Self> {
        Ok(Self {
            sound: bus.subscribe_typed(TOPIC, NAME, Audio::TYPE)?,
            settings,
            listener: Listener::new(settings),
            boot: String::new(),
            came_us: None,
        })
    }

    /// The blocks that came since, each to `take`. One of another kind than the lamp's microphones have is passed over.
    pub fn blocks(&mut self, now_us: u64, mut take: impl FnMut(RoomBlock)) -> io::Result<()> {
        for _ in 0..AT_ONCE {
            let Some(message) = self.sound.recv(Duration::ZERO)? else {
                return Ok(());
            };
            let Ok((MicrophoneSound { audio, own }, bytes)) =
                MicrophoneSound::split(&message.payload)
            else {
                continue;
            };
            let as_heard = audio.sample_rate == 16_000
                && audio.channels == 1
                && audio.sample_format == Audio::S16LE
                && bytes.len() == 2 * BLOCK;
            if !as_heard {
                continue;
            }
            if self.boot != message.header.boot {
                self.boot.clone_from(&message.header.boot);
                self.listener = Listener::new(self.settings);
            }
            let mut samples = [0; BLOCK];
            for (sample, pair) in samples.iter_mut().zip(bytes.chunks_exact(2)) {
                *sample = i16::from_le_bytes([pair[0], pair[1]]);
            }
            self.came_us = Some(now_us);
            take(RoomBlock {
                samples,
                sequence: audio.sequence,
                // A clock ahead of this one tells of nothing that is still to come.
                at_us: message.header.at_us.min(now_us),
                own: match own {
                    Some(true) => OwnVoiceEvidence::Present,
                    Some(false) => OwnVoiceEvidence::Clear,
                    None => OwnVoiceEvidence::Unknown,
                },
            });
        }
        Ok(())
    }

    /// How loud it is and whether it was sudden, against this microphone's own quiet.
    pub fn hear(&mut self, block: &RoomBlock) -> Heard {
        let own = block.own == OwnVoiceEvidence::Present;
        self.listener.block(&block.samples, own)
    }

    /// The senses are shut: what came is let go unheard, and nothing learned before counts.
    pub fn shut(&mut self) -> io::Result<()> {
        while self.sound.recv(Duration::ZERO)?.is_some() {}
        if self.came_us.take().is_some() {
            self.listener = Listener::new(self.settings);
        }
        Ok(())
    }

    /// Whether sound comes: a second without any is a microphone that is gone.
    pub fn comes(&self, now_us: u64) -> bool {
        self.came_us
            .is_some_and(|at| now_us.saturating_sub(at) < 1_000_000)
    }
}
