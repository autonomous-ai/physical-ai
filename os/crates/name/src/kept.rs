//! The sound the name is listened for in, while the lamp speaks.
//!
//! Microphone 2 is told twice (`docs/msgs.md`). In `mic2/audio` a person who speaks over the lamp's voice is taken out with it, and
//! "Hey Lamp" goes too, half of it or more. `mic2/over_voice` is the same moment with the person kept. Its blocks say whether
//! what is left in them is the lamp's own voice: where it isn't, the person is heard where they were kept.
use pai_bus::{Bus, Message, Subscriber};
use pai_msgs::{Audio, MicrophoneSound};
use std::{io, mem::take, time::Duration};

/// Microphone 2 with a person over the lamp's voice kept, beside `mic2/audio`.
pub struct Kept {
    sound: Subscriber,
    /// Read already, and its moment is still to come.
    next: Option<Message>,
    taken: u64,
    missed: u64,
}

impl Kept {
    pub fn on(bus: &Bus, name: &str) -> io::Result<Self> {
        Ok(Self {
            sound: bus.subscribe_typed(Audio::OVER_VOICE_TOPIC, name, Audio::TYPE)?,
            next: None,
            taken: 0,
            missed: 0,
        })
    }

    /// The samples to listen to at the moment of `heard`, a message of `mic2/audio` with `samples`: the ones that kept the person if
    /// it isn't the lamp's own voice that is left in them, or else `samples` as they are. `mic2/audio` says that of itself: there a
    /// person under the lamp's voice is gone, and what is left is the lamp's.
    pub fn or<'a>(&'a mut self, heard: &Message, samples: &'a [u8]) -> io::Result<&'a [u8]> {
        // Always read on, so that what waits there is of now.
        let there = self.same_moment(heard)?;
        let kept = (self.next.as_ref())
            .filter(|_| there)
            .and_then(|message| MicrophoneSound::split(&message.payload).ok())
            .filter(|(_, kept)| kept.len() == samples.len());
        let Some((header, kept)) = kept else {
            self.missed += 1;
            return Ok(samples);
        };
        if header.own != Some(false) {
            return Ok(samples);
        }
        self.taken += 1;
        Ok(kept)
    }

    /// How many blocks were taken from it since this was last asked, and of how many moments it wasn't there.
    pub fn counted(&mut self) -> (u64, u64) {
        (take(&mut self.taken), take(&mut self.missed))
    }

    /// Reads to the block of `heard`'s moment, which is told before `heard` is. Whether it is `next` now.
    fn same_moment(&mut self, heard: &Message) -> io::Result<bool> {
        loop {
            // Each topic's publisher has a boot of its own: what the two share is the host's clock.
            if let Some(next) = &self.next
                && next.header.at_us >= heard.header.at_us
            {
                return Ok(next.header.at_us == heard.header.at_us);
            }
            self.next = self.sound.recv(Duration::ZERO)?;
            if self.next.is_none() {
                return Ok(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Publisher;

    /// The two sounds as `pai-sound` tells them: what kept the person first. Its samples are 1 there and 2 in `mic2/audio`.
    struct Microphone {
        kept: Publisher,
        sound: Publisher,
        heard: Subscriber,
        sequence: u64,
    }

    impl Microphone {
        fn on(bus: &Bus) -> Self {
            let declared = Audio::declaration();
            let publisher = |topic| bus.publisher_declared(topic, &declared, "sound").unwrap();
            Self {
                kept: publisher(Audio::OVER_VOICE_TOPIC),
                sound: publisher("mic2/audio"),
                heard: (bus.subscribe_typed("mic2/audio", "test", Audio::TYPE)).unwrap(),
                sequence: 0,
            }
        }

        fn hears(&mut self, own: Option<bool>, keeps: bool) {
            self.sequence += 1;
            let header = |own| MicrophoneSound {
                audio: Audio {
                    sample_rate: 16_000,
                    channels: 1,
                    sample_format: Audio::S16LE.into(),
                    sequence: self.sequence,
                },
                own,
            };
            let at_us = self.sequence * 20_000;
            for (one, publisher) in [(1, &mut self.kept), (2, &mut self.sound)] {
                if one == 2 || keeps {
                    // `mic2/audio` takes it for the lamp's all the same.
                    let own = if one == 1 { own } else { Some(true) };
                    let block = header(own).block(&[one; 640]).unwrap();
                    (publisher.publish_bytes(at_us, Audio::ENCODING, &block)).unwrap();
                }
            }
        }

        /// Which of the two the next block is listened to in.
        fn next(&mut self, kept: &mut Kept) -> u8 {
            let message = (self.heard.recv(Duration::from_secs(5)).unwrap()).expect("a block");
            let (_, samples) = Audio::split(&message.payload).unwrap();
            kept.or(&message, samples).unwrap()[0]
        }
    }

    /// Only where what is left isn't the lamp's own voice: not where it is, and not where nobody knows.
    /// What was lost is heard as before, and so is all that waits while the listener is behind, each block with its own.
    #[test]
    fn a_person_over_its_voice_is_heard_where_they_were_kept() {
        let root = std::env::temp_dir().join(format!("pai-name-kept-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut kept = Kept::on(&bus, "name").unwrap();
        let mut microphone = Microphone::on(&bus);
        let blocks = [
            (None, true, 2),
            (Some(true), true, 2),
            (Some(false), true, 1),
            (Some(false), false, 2),
            (Some(false), true, 1),
            (Some(true), true, 2),
        ];
        // One at a time, and then all of them before the first is listened to.
        for (own, keeps, from) in blocks {
            microphone.hears(own, keeps);
            assert_eq!(microphone.next(&mut kept), from, "{own:?} {keeps}");
        }
        for (own, keeps, _) in blocks {
            microphone.hears(own, keeps);
        }
        for (own, keeps, from) in blocks {
            assert_eq!(microphone.next(&mut kept), from, "{own:?} {keeps}, behind");
        }
        assert_eq!((kept.counted(), kept.counted()), ((4, 2), (0, 0)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
