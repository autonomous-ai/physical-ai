use super::*;
use pai_bus::{
    Bus,
    caller::Caller,
    service::{Client, Writer},
};
use std::{
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
    thread,
};

#[test]
fn quiet_input_is_lifted_without_changing_silence_or_clipping_a_peak() {
    for sound in [&[][..], &[0; 20], &[64, -64], &[300, -300]] {
        assert_eq!(input_gain(sound), 1.0);
    }
    // However soft: a voice from across the room is under 32 of them.
    assert_eq!(input_gain(&[1, -1]), 64.0);
    assert_eq!(input_gain(&[8, -8]), 8.0);
    assert_eq!(input_gain(&[32, -32]), 2.0);
    let mut isolated = vec![0; 480_000];
    isolated[0] = i16::MIN;
    assert_eq!(input_gain(&isolated), 1.0);
}

#[test]
fn the_same_quiet_tone_has_the_same_features_across_the_lift() {
    let frontend = Frontend::new();
    let features = |level: i16| {
        let sound: Vec<_> = (0..9_600)
            .map(|i| if i % 16 < 8 { level } else { -level })
            .collect();
        let mut heard = Vec::new();
        surest(&frontend, &sound, |patch| {
            // Turned up first, then as it is.
            if heard.is_empty() {
                heard.extend_from_slice(patch);
            }
            Ok(0.5)
        })
        .unwrap();
        heard
    };
    assert_eq!(features(32), features(64));
    assert_eq!(features(4), features(64));
    assert_ne!(features(64), features(128));
}

/// Turned up a noise can be a voice, and as it is a soft voice can be a noise: neither says it alone.
#[test]
fn heard_both_ways_a_noise_is_nobody_and_a_soft_voice_is_somebody() {
    let sure = |lifted, as_it_is| Most { lifted, as_it_is }.sure();
    // What the room alone makes of it, and a soft voice, by the lamp's own numbers.
    assert!(sure(0.8, 0.05) < 0.5);
    assert!(sure(0.99, 0.05) > 0.5);
    // Nobody either way, and somebody either way: surer than each by itself.
    assert!(sure(0.3, 0.2) < 0.2);
    assert!(sure(0.8, 0.7) > 0.8);
    // One that can't tell says nothing.
    assert_eq!(sure(0.75, 0.5), 0.75);
    // Wholly sure of opposite things: a number all the same.
    assert_eq!((sure(1.0, 0.0), sure(0.0, 1.0)), (1.0, 0.0));
    assert_eq!((sure(0.0, 0.0), sure(1.0, 1.0)), (0.0, 1.0));
}

/// A quiet second is heard twice, and a loud one once: it is the same sound turned up or not.
#[test]
fn a_quiet_second_is_heard_turned_up_and_as_it_is() {
    let frontend = Frontend::new();
    for (loudness, looks) in [(6, 2), (3_000, 1)] {
        let mut heard = Vec::new();
        let sound = &noise(15_712, loudness);
        let most = surest(&frontend, sound, |features| {
            heard.push(loudest(features)?);
            Ok(if heard.len() == 1 { 0.8 } else { 0.05 })
        });
        assert_eq!(heard.len(), looks, "{loudness}");
        let as_it_is = if looks == 2 { 0.05 } else { 0.8 };
        let lifted = 0.8;
        assert_eq!(most, Ok(Most { lifted, as_it_is }), "{loudness}");
        assert!(heard.iter().skip(1).all(|as_it_is| *as_it_is < heard[0]));
    }
}

/// Features' loudest value stands in for the model's sureness.
fn loudest(features: &[f32]) -> Result<f32, String> {
    Ok(features.iter().copied().fold(f32::MIN, f32::max))
}

/// 40 ms of a 1 kHz tone, shorter than any word.
fn beep_at(samples: usize, at: usize) -> Vec<i16> {
    let mut sound = vec![0; samples];
    for (i, sample) in sound[at..at + 640].iter_mut().enumerate() {
        *sample = if i % 16 < 8 { 20_000 } else { -20_000 };
    }
    sound
}

#[test]
fn every_part_of_a_sound_is_heard_its_very_end_too() {
    let frontend = Frontend::new();
    let quiet = surest(&frontend, &[0; 40_000], loudest).unwrap().lifted;
    for (samples, at) in [
        (40_000, 0),
        (40_000, 20_000),
        (40_000, 39_360),
        (5_000, 0),
        (5_000, 4_360),
        (15_712, 15_072),
        (15_713, 15_073),
        (640, 0),
    ] {
        let heard = surest(&frontend, &beep_at(samples, at), loudest)
            .unwrap()
            .lifted;
        assert!(heard > quiet + 3.0, "{samples} {at}: {heard} {quiet}");
    }
}

#[test]
fn it_is_heard_a_second_at_a_time_each_half_second_and_the_surest_is_told() {
    let frontend = Frontend::new();
    for (samples, looks) in [
        (1, 3),
        (9_600, 3),
        (15_712, 1),
        (15_713, 2),
        (23_712, 2),
        (23_713, 3),
        (48_000, 6),
    ] {
        let mut at = 0;
        let sure = surest(&frontend, &vec![0; samples], |_| {
            at += 1;
            Ok(if at == 1 { 0.7 } else { 0.1 })
        });
        let sure = sure.map(|most| (most.lifted, most.as_it_is));
        assert_eq!((at, sure), (looks, Ok((0.7, 0.7))), "{samples}");
    }
}

#[test]
fn a_short_sound_is_heard_at_the_end_in_the_middle_and_at_the_begin_of_a_second() {
    let mut loud = Vec::new();
    surest(&Frontend::new(), &beep_at(640, 0), |features| {
        let frames = features.chunks_exact(crate::classes::MELS);
        let level: Vec<f32> = frames.map(|frame| frame.iter().sum()).collect();
        let most = level.iter().copied().fold(f32::MIN, f32::max);
        loud.push(level.iter().position(|&at| at == most).unwrap());
        Ok(0.0)
    })
    .unwrap();
    assert!(
        matches!(loud[..], [end, middle, begin] if end > 88 && (44..=52).contains(&middle) && begin < 8),
        "{loud:?}"
    );
}

/// Half a minute of noise, no two half seconds of it alike.
fn noise(samples: usize, loudness: i32) -> Vec<i16> {
    let mut state = 7_u32;
    (0..samples)
        .map(|i| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let swell = 1 + (i / 12_000) as i32 % 7;
            (((state >> 16) as i32 % (2 * loudness + 1) - loudness) * swell / 7) as i16
        })
        .collect()
}

/// The answer and how many patches were heard for it.
fn lately_heard(lately: &mut Lately, frontend: &Frontend, sound: &[i16]) -> (u32, Most) {
    let mut looks = 0;
    let sure = lately.surest(frontend, sound, |features| {
        looks += 1;
        loudest(features)
    });
    (looks, sure.unwrap())
}

#[test]
fn a_line_that_goes_on_is_heard_only_where_it_is_new_and_answered_the_same() {
    let frontend = Frontend::new();
    // Loud, where nothing is lifted; soft, where each second is by its own loudness; and between.
    for loudness in [3_000, 6, 40, 90] {
        let line = noise(200_000, loudness);
        let mut lately = Lately::default();
        for end in [
            5_000, 15_712, 15_713, 24_000, 39_712, 40_000, 40_001, 120_000, 200_000,
        ] {
            let sound = &line[..end];
            let (looks, sure) = lately_heard(&mut lately, &frontend, sound);
            let whole = surest(&frontend, sound, loudest).unwrap();
            let bits = |most: Most| [most.lifted, most.as_it_is].map(f32::to_bits);
            assert_eq!(bits(sure), bits(whole), "{loudness} {end}");
            if end == 200_000 {
                // Of 25: the ten new ones that stay, and the one at its end. A soft line's too, whose seconds are heard twice each.
                match loudness {
                    3_000 => assert_eq!(looks, 11),
                    6 => assert_eq!(looks, 22),
                    _ => assert!((11..=22).contains(&looks), "{loudness} {looks}"),
                }
            }
        }
    }
}

#[test]
fn another_line_is_heard_whole() {
    let frontend = Frontend::new();
    let mut lately = Lately::default();
    let line = noise(80_000, 3_000);
    lately_heard(&mut lately, &frontend, &line);
    let mut other = noise(96_000, 3_000);
    other[100] = other[100].wrapping_add(500);
    let (looks, sure) = lately_heard(&mut lately, &frontend, &other);
    assert_eq!(
        looks,
        lately_heard(&mut Lately::default(), &frontend, &other).0
    );
    assert_eq!(sure, surest(&frontend, &other, loudest).unwrap());
    // A shorter one too, and nothing is gone on from after a model that failed.
    assert!(
        lately
            .surest(&frontend, &other, |_| Err("x".into()))
            .is_err()
    );
    assert_eq!(lately_heard(&mut lately, &frontend, &other).0, looks);
}

#[test]
fn a_kept_score_never_outlives_a_shut_microphone() {
    let frontend = Frontend::new();
    let line = noise(200_000, 3_000);
    let whole = lately_heard(&mut Lately::default(), &frontend, &line).0;
    let mut kept = Kept::default();
    let heard = |kept: &mut Kept| {
        lately_heard(&mut kept.lately, &frontend, &line[..160_000]);
        lately_heard(&mut kept.lately, &frontend, &line).0
    };
    // The same opening: only what is new.
    kept.opening(Some((1, 1)));
    assert!(heard(&mut kept) < whole);
    // Shut, seen shut: dropped at once, with no call.
    kept.opening(None);
    assert_eq!(kept.lately.read, 0);
    // Shut and open again between two looks: another fence, or another epoch.
    for next in [(2, 1), (2, 2)] {
        kept.opening(Some((1, 1)));
        heard(&mut kept);
        assert_ne!(kept.lately.read, 0);
        kept.opening(Some(next));
        assert_eq!(kept.lately.read, 0);
        assert_eq!(lately_heard(&mut kept.lately, &frontend, &line).0, whole);
    }
}

#[test]
fn a_model_that_fails_gives_no_answer() {
    let failed = surest(&Frontend::new(), &[0; 16_000], |_| Err("x".into()));
    assert!(failed.is_err());
}

struct Folder(Bus);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.root());
    }
}

fn folder() -> Folder {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    Folder(Bus::new(format!("/tmp/somebody-{}-{n}", std::process::id())).unwrap())
}

/// The answer to one call through the bus, as `pai-hear`'s unit makes it.
fn asked(model: Option<&Model>, open: bool, sound: Option<&[u8]>) -> Option<f32> {
    let folder = folder();
    let unit = Somebody::CALLERS[0].unit;
    let caller = Caller {
        uid: 0,
        pid: 1,
        unit: Some(unit.into()),
    };
    let allowed = [Writer::new(unit, "root")];
    let (name, stem) = (Somebody::SERVICE, Somebody::TYPE);
    let mut server =
        Server::bind_private_for_test(&folder.0, name, stem, "ears", &allowed, caller).unwrap();
    let mut client = Client::new_private(&folder.0, name, stem, "hear").unwrap();
    let wait = Duration::from_secs(5);
    let answer = thread::scope(|threads| {
        threads.spawn(|| {
            let kept = &mut Kept::default();
            let opening = || open.then_some((1, 1));
            serve_one(&mut server, &Frontend::new(), model, kept, opening, wait).unwrap();
        });
        client.call_attached("1", &serde_json::json!({}), sound, 0, wait)
    });
    let told: Somebody = serde_json::from_value(answer.unwrap().0).unwrap();
    told.check().unwrap();
    told.sure
}

#[test]
fn a_lamp_without_the_model_cannot_say() {
    assert_eq!(asked(None, true, Some(&[0; 64])), None);
}

/// Runs only with the pinned files present, as `classes`' own:
/// `PAI_EARS_CLASSES_TEST_MODEL=/abs/yamnet.onnx cargo test -p pai-ears`.
#[test]
fn the_pinned_model_answers_while_the_microphones_are_open() {
    let Some(path) = std::env::var_os("PAI_EARS_CLASSES_TEST_MODEL") else {
        eprintln!("skipped: PAI_EARS_CLASSES_TEST_MODEL is unset");
        return;
    };
    let model = Model::load(Path::new(&path)).unwrap();
    let quiet = vec![0; 32_000];
    let sure = asked(Some(&model), true, Some(&quiet));
    assert!(sure.is_some_and(|sure| sure < 0.1), "{sure:?}");
    assert_eq!(asked(Some(&model), false, Some(&quiet)), None, "muted");
    for bad in [None, Some(&quiet[..0]), Some(&quiet[..31_999])] {
        assert_eq!(asked(Some(&model), true, bad), None);
    }
}
