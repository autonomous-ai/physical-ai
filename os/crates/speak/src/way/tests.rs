use super::*;
use crate::stand_in::Sound;

/// A sound no part of which is like another.
fn sound(samples: usize) -> Vec<i16> {
    (0..samples).map(|n| (n * 7 % 30_011) as i16).collect()
}

fn bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// The steps for which what `pai-sound` told holds: 200 ms.
const HOLDS: usize = 10;

/// Steps of 20 ms until it ends, or for at most `steps`. `lost(step)`: whether what goes to
/// `pai-sound` doesn't arrive at that step, and whether what it tells is lost. More is handed over at
/// each step, as many blocks as are due, each once; the newest goes again only after nothing was told
/// for as long as the last word holds.
fn run(way: &mut Way, sound: &mut Sound, steps: usize, lost: impl Fn(usize) -> [bool; 2]) -> usize {
    let mut nothing = 0;
    for step in 0..steps {
        let [to_sound, from_sound] = lost(step);
        let mut told = Vec::new();
        while let Some(block) = way.due().filter(|_| !to_sound) {
            assert!(way.newest.as_ref() != Some(&block), "said twice");
            told.extend(sound.comes(&block));
            way.taken(block);
            nothing = 0;
            assert!(way.sent - way.heard <= AHEAD, "too much is ahead");
        }
        if nothing >= HOLDS
            && let Some(block) = way.again().filter(|_| !to_sound)
        {
            told.extend(sound.comes(&block));
            nothing = 0;
        }
        told.extend(sound.plays());
        nothing += 1;
        for told in told.iter().filter(|_| !from_sound) {
            told.check().unwrap();
            way.played(told);
            nothing = 0;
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

/// A later sentence begins once all of it is here, or [`NEXT_LEAD`] of it: never on its first burst, to break off
/// inside a word while the rest comes (#13224).
#[test]
fn a_later_sentence_begins_whole_or_well_in_hand() {
    let mut way = Way::new("say-1");
    way.sound(&sound(LEAD));
    way.pause();
    let mut speaker = Sound::default();
    let mut step = |way: &mut Way| {
        while let Some(block) = way.due() {
            speaker.comes(&block);
            way.taken(block);
        }
        speaker.plays().iter().for_each(|told| way.played(told));
    };
    for _ in 0..50 {
        step(&mut way);
    }
    assert_eq!(way.sent, LEAD as u64);
    // Its first burst waits.
    way.sound(&sound(NEXT_LEAD - 1));
    step(&mut way);
    assert_eq!(way.sent, LEAD as u64);
    // All of it came: it begins.
    way.pause();
    step(&mut way);
    assert!(way.sent > LEAD as u64);
    // And a long one begins with enough of it in hand.
    for _ in 0..200 {
        step(&mut way);
    }
    let before = way.sent;
    way.sound(&sound(NEXT_LEAD - 1));
    step(&mut way);
    assert_eq!(way.sent, before);
    way.sound(&[1]);
    step(&mut way);
    assert!(way.sent > before);
}

/// A piece that comes late leaves a pause, and what follows it is whole.
#[test]
fn a_late_piece_leaves_a_pause_and_loses_nothing() {
    let given = sound(2 * LEAD);
    let mut way = Way::new("say-1");
    way.sound(&given[..LEAD]);
    let mut speaker = Sound::default();
    for _ in 0..100 {
        while let Some(block) = way.due() {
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
                speaker.comes(&block);
                way.taken(block);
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
        while let Some(block) = way.due() {
            speaker.comes(&block);
            way.taken(block);
        }
        speaker.plays().iter().for_each(|told| way.played(told));
    }
    // As much as may be is handed over, so nothing new is due.
    while let Some(block) = way.due() {
        way.taken(block);
    }
    let took = run(&mut way, &mut Sound::default(), 50, |_| [false; 2]);
    assert_eq!((took, way.ended()), (HOLDS, Some(PlayedEnd::Failed)));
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

/// The end says no place of its own where its last stretch was told before it (`pai-sound`'s `tell_over`). That may be lost, and all of
/// it was heard all the same. A drop or a failure says only what is known.
#[test]
fn a_whole_end_is_all_of_it_whatever_was_lost_before() {
    for (end, heard) in [
        (PlayedEnd::Whole, 1_440),
        (PlayedEnd::Dropped, 960),
        (PlayedEnd::Failed, 960),
    ] {
        let mut way = Way::new("say-1");
        way.sound(&sound(3 * BLOCK));
        way.whole();
        while let Some(block) = way.due() {
            way.taken(block);
        }
        way.played(&Sound::told("say-1", 0, 960, None));
        way.played(&Sound::told("say-1", 0, 0, Some(end)));
        assert_eq!((way.ended(), way.heard()), (Some(end), heard));
    }
}
