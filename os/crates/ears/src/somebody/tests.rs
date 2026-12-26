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
        (1, 1),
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

/// One call through the bus, as `pai-hear`'s unit makes it, or as `unit`'s.
fn asked(
    unit: &str,
    lent: &Lent,
    open: bool,
    sound: Option<&[u8]>,
) -> io::Result<Result<f32, String>> {
    let folder = folder();
    let caller = Caller {
        uid: 0,
        pid: 1,
        unit: Some(unit.into()),
    };
    let allowed = [Writer::new(EarsSomebody::CALLERS[0].unit, "root")];
    let (name, stem) = (EarsSomebody::NAME, EarsSomebody::STEM);
    let mut server =
        Server::bind_private_for_test(&folder.0, name, stem, "ears", &allowed, caller).unwrap();
    let mut client = Client::new_private(&folder.0, name, stem, "hear").unwrap();
    let lent = lent.clone();
    let serving = thread::spawn(move || {
        let wait = Duration::from_secs(5);
        serve_one(&mut server, &Frontend::new(), &lent, || open, wait)
    });
    let limit = Duration::from_secs(5);
    let answer = client.call_attached("1", &serde_json::json!({}), sound, 0, limit);
    serving.join().unwrap()?;
    Ok(match answer {
        Ok((body, _)) => {
            let told: Somebody = serde_json::from_value(body).unwrap();
            told.check().unwrap();
            Ok(told.sure)
        }
        Err(error) => Err(error.to_string()),
    })
}

fn refused(lent: &Lent, open: bool, sound: Option<&[u8]>) -> String {
    let answer = asked("pai-hear.service", lent, open, sound).unwrap();
    answer.unwrap_err()
}

#[test]
fn it_answers_nothing_while_muted_without_the_yes_or_without_a_model() {
    let lent = Lent::default();
    let sound = [0; 64];
    assert!(refused(&lent, true, Some(&sound)).contains(EarsSomebody::NOT_NOW));
    lent.lend(None);
    assert!(refused(&lent, true, Some(&sound)).contains(EarsSomebody::NO_MODEL));
    assert!(refused(&lent, false, Some(&sound)).contains(EarsSomebody::NOT_NOW));
    lent.take_back();
    assert!(refused(&lent, true, Some(&sound)).contains(EarsSomebody::NOT_NOW));
}

/// Runs only with the pinned files present, as `classes`' own:
/// `PAI_EARS_CLASSES_TEST_MODEL=/abs/yamnet.onnx cargo test -p pai-ears`.
#[test]
fn the_pinned_model_answers_a_call_and_no_one_elses() {
    let Some(path) = std::env::var_os("PAI_EARS_CLASSES_TEST_MODEL") else {
        eprintln!("skipped: PAI_EARS_CLASSES_TEST_MODEL is unset");
        return;
    };
    let lent = Lent::default();
    lent.lend(Some(&Arc::new(Model::load(Path::new(&path)).unwrap())));
    let quiet = vec![0; 32_000];
    let sure = asked("pai-hear.service", &lent, true, Some(&quiet));
    assert!(sure.unwrap().unwrap() < 0.1);
    for bad in [None, Some(&quiet[..0]), Some(&quiet[..31_999])] {
        assert!(refused(&lent, true, bad).contains(EarsSomebody::NO_SOUND));
    }
}
