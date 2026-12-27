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
    assert_eq!(input_gain(&[1, -1]), 2.0);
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
            heard.extend_from_slice(patch);
            Ok(0.5)
        })
        .unwrap();
        heard
    };
    assert_eq!(features(32), features(64));
    assert_ne!(features(64), features(128));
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
    let quiet = surest(&frontend, &[0; 40_000], loudest).unwrap();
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
        let heard = surest(&frontend, &beep_at(samples, at), loudest).unwrap();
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
        assert_eq!((at, sure), (looks, Ok(0.7)), "{samples}");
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
            serve_one(&mut server, &Frontend::new(), model, || open, wait).unwrap();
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
