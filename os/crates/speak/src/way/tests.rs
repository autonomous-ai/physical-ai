use super::*;

/// What `pai-sound` does with `speaker/play`, by the page: it plays 20 ms at each step.
#[derive(Default)]
struct Sound {
    of: Option<String>,
    /// All of it that has come, silence where a block was lost.
    have: Vec<u8>,
    /// How many bytes of it were heard.
    heard: usize,
    whole: bool,
    /// The last one that ended, and how.
    ended: Option<(String, PlayedEnd)>,
}

impl Sound {
    fn told(of: &str, from: u64, to: u64, ended: Option<PlayedEnd>) -> SpeakerPlayed {
        SpeakerPlayed {
            of: Some(of.to_owned()),
            from,
            to,
            start_us: 1,
            end_us: 1 + (to - from),
            level: 0.0,
            ended,
        }
    }

    fn end(&mut self, of: &str, how: PlayedEnd) -> SpeakerPlayed {
        let at = self.heard as u64 / 2;
        self.of = None;
        self.ended = Some((of.to_owned(), how));
        Self::told(of, at, at, Some(how))
    }

    fn comes(&mut self, block: &Block) -> Option<SpeakerPlayed> {
        block.header.check(&block.samples).unwrap();
        let of = block.header.of.clone().unwrap();
        if let Some((_, how)) = self.ended.clone().filter(|(ended, _)| *ended == of) {
            return Some(self.end(&of, how));
        }
        let from = 2 * block.header.from as usize;
        if self.of.as_ref() != Some(&of) {
            if from > 0 || block.header.drop {
                return Some(self.end(&of, PlayedEnd::Failed));
            }
            *self = Self {
                of: Some(of.clone()),
                ended: self.ended.take(),
                ..Self::default()
            };
        }
        if block.header.drop {
            return Some(self.end(&of, PlayedEnd::Dropped));
        }
        if from >= self.have.len() {
            self.have.resize(from, 0);
            self.have.extend(&block.samples);
            self.whole = block.header.last;
        }
        None
    }

    fn plays(&mut self) -> Option<SpeakerPlayed> {
        let of = self.of.clone()?;
        let from = self.heard;
        self.heard = (from + 2 * BLOCK).min(self.have.len());
        if self.whole && self.heard == self.have.len() {
            let how = Self::told(&of, from as u64 / 2, self.heard as u64 / 2, None);
            self.end(&of, PlayedEnd::Whole);
            return Some(SpeakerPlayed {
                ended: Some(PlayedEnd::Whole),
                ..how
            });
        }
        (self.heard > from).then(|| Self::told(&of, from as u64 / 2, self.heard as u64 / 2, None))
    }
}

/// A sound no part of which is like another.
fn sound(samples: usize) -> Vec<i16> {
    (0..samples).map(|n| (n * 7 % 30_011) as i16).collect()
}

fn bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// Steps of 20 ms until it ends, or for at most `steps`. `lost(step)`: whether what goes to
/// `pai-sound`, and what it tells, is lost at that step. More is handed over at each step, as many
/// blocks as are due.
fn run(way: &mut Way, sound: &mut Sound, steps: usize, lost: impl Fn(usize) -> [bool; 2]) -> usize {
    for step in 0..steps {
        let [to_sound, from_sound] = lost(step);
        let mut told = Vec::new();
        while let Some(block) = way.due() {
            let again = way.newest.as_ref() == Some(&block) || block.header.drop;
            if to_sound {
                break;
            }
            told.extend(sound.comes(&block));
            way.taken(block);
            assert!(way.sent - way.heard <= AHEAD, "too much is ahead");
            if again {
                break;
            }
        }
        told.extend(sound.plays());
        for told in told.iter().filter(|_| !from_sound) {
            told.check().unwrap();
            way.played(told);
        }
        if way.ended().is_some() {
            return step;
        }
    }
    panic!("it never ended: {way:?}");
}

#[test]
fn what_is_heard_is_what_was_given_to_the_byte() {
    for samples in [0, 1, BLOCK, BLOCK + 1, LEAD, 24_000, 100_001] {
        let given = sound(samples);
        let mut way = Way::new("say-1");
        given.chunks(961).for_each(|piece| way.sound(piece));
        way.whole();
        let mut speaker = Sound::default();
        run(&mut way, &mut speaker, 400, |_| [false; 2]);
        assert_eq!(way.ended(), Some(PlayedEnd::Whole), "{samples}");
        assert_eq!(way.heard(), samples as u64);
        assert!(speaker.have == bytes(&given), "{samples}: changed");
        assert_eq!(way.due(), None);
    }
}

/// Messages are lost both ways, one in three each: nothing is missing, nothing comes twice, and it
/// ends.
#[test]
fn a_lost_message_changes_nothing_that_is_heard() {
    let given = sound(48_000);
    // Each of the last messages is lost once, the one that says how it ended too.
    for lost in 0..3 {
        let mut way = Way::new("say-1");
        way.sound(&given);
        way.whole();
        let mut speaker = Sound::default();
        run(&mut way, &mut speaker, 2_000, |step| {
            [step % 3 == lost, step % 3 == (lost + 1) % 3]
        });
        assert_eq!(way.ended(), Some(PlayedEnd::Whole));
        assert!(speaker.have == bytes(&given));
    }
}

/// A slow service doesn't break the first word; a short line doesn't wait for more than it has.
#[test]
fn it_begins_with_enough_in_hand_or_with_all_there_is() {
    let mut way = Way::new("say-1");
    way.sound(&sound(LEAD - 1));
    assert_eq!(way.due(), None);
    way.sound(&[1]);
    assert_eq!(way.due().unwrap().samples.len(), 2 * BLOCK);
    let mut short = Way::new("say-2");
    short.sound(&[5; 10]);
    assert_eq!(short.due(), None);
    short.whole();
    let block = short.due().unwrap();
    assert!(block.header.last && block.samples.len() == 20);
}

/// A piece that comes late leaves a pause, and what follows it is whole.
#[test]
fn a_late_piece_leaves_a_pause_and_loses_nothing() {
    let given = sound(2 * LEAD);
    let mut way = Way::new("say-1");
    way.sound(&given[..LEAD]);
    let mut speaker = Sound::default();
    for _ in 0..100 {
        while let Some(block) = way.due().filter(|block| Some(block) != way.newest.as_ref()) {
            speaker.comes(&block);
            way.taken(block);
        }
        speaker.plays().iter().for_each(|told| way.played(told));
    }
    let whole_blocks = (LEAD / BLOCK * BLOCK) as u64;
    assert_eq!((way.heard(), way.ended()), (whole_blocks, None));
    way.sound(&given[LEAD..]);
    way.whole();
    run(&mut way, &mut speaker, 100, |_| [false; 2]);
    assert!(speaker.have == bytes(&given));
}

/// A stop leaves only what was handed over to drop, and what was heard until then is known. So also
/// when the first ones to say it are lost.
#[test]
fn a_stop_ends_it_at_once_and_says_how_much_was_heard() {
    for lost in [0, 5] {
        let mut way = Way::new("say-1");
        way.sound(&sound(240_000));
        let mut speaker = Sound::default();
        for _ in 0..20 {
            while let Some(block) = way.due() {
                let again = way.newest.as_ref() == Some(&block);
                speaker.comes(&block);
                way.taken(block);
                if again {
                    break;
                }
            }
            speaker.plays().iter().for_each(|told| way.played(told));
        }
        way.stop();
        way.sound(&sound(100));
        let took = run(&mut way, &mut speaker, 50, |step| [step < lost, false]);
        assert_eq!(took, lost);
        assert_eq!(way.ended(), Some(PlayedEnd::Dropped));
        assert_eq!(way.heard(), ((20 + lost) * BLOCK) as u64);
    }
    let mut unsaid = Way::new("say-2");
    unsaid.sound(&[1; 10]);
    unsaid.stop();
    assert_eq!(
        (unsaid.ended(), unsaid.due()),
        (Some(PlayedEnd::Dropped), None)
    );
}

/// `pai-sound` starts anew in the middle: it knows nothing of the ask, and says so.
#[test]
fn it_ends_as_failed_where_the_speaker_started_anew_or_is_gone() {
    let mut way = Way::new("say-1");
    way.sound(&sound(240_000));
    let mut speaker = Sound::default();
    while way.heard() < 24_000 {
        while let Some(block) = way.due().filter(|block| Some(block) != way.newest.as_ref()) {
            speaker.comes(&block);
            way.taken(block);
        }
        speaker.plays().iter().for_each(|told| way.played(told));
    }
    // As much as may be is handed over, so nothing new is due.
    while let Some(block) = way.due().filter(|block| Some(block) != way.newest.as_ref()) {
        way.taken(block);
    }
    let took = run(&mut way, &mut Sound::default(), 50, |_| [false; 2]);
    assert_eq!((took, way.ended()), (0, Some(PlayedEnd::Failed)));
    let mut alone = Way::new("say-2");
    alone.sound(&sound(LEAD));
    alone.nobody();
    assert_eq!(
        (alone.ended(), alone.due()),
        (Some(PlayedEnd::Failed), None)
    );
}

#[test]
fn what_is_told_of_another_ask_changes_nothing() {
    let mut way = Way::new("say-1");
    way.sound(&sound(LEAD));
    way.taken(way.due().unwrap());
    way.played(&Sound::told("say-0", 0, 480, Some(PlayedEnd::Whole)));
    assert_eq!((way.heard(), way.ended()), (0, None));
}
