//! The shared layers (`embed.rs`) with the real models: every score is the
//! one the whole model gives on each grid's own frames, at every step,
//! after the lead's silence as the program has it. The models are not in
//! the repository, so this runs only where they are installed:
//!
//!     PAI_NAME_MODELS=/opt/pai/name/models PAI_NAME_SOUND=a.wav:b.raw \
//!         cargo test -p pai-name --test it shared_models:: -- --ignored
//!
//! Each file is 16 kHz, one channel, 16 bits, raw or WAV.
use pai_name::hear::Hearer;
use pai_name::quiet::{LEAD, Quiet};
use std::path::Path;

fn samples_of(path: &str) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap();
    let sound = if bytes.starts_with(b"RIFF") && bytes.len() >= 44 {
        &bytes[44..]
    } else {
        &bytes[..]
    };
    sound
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

#[test]
#[ignore = "needs the installed models: PAI_NAME_MODELS and PAI_NAME_SOUND"]
fn the_shared_layers_give_the_whole_models_scores() {
    let models = std::env::var("PAI_NAME_MODELS").expect("PAI_NAME_MODELS");
    let sound = std::env::var("PAI_NAME_SOUND").expect("PAI_NAME_SOUND");
    let models = Path::new(&models);
    for step_ms in [10, 20, 40, 80] {
        let hearer = |whole: bool| {
            let hearer = Hearer::load(models).unwrap().with_step_ms(step_ms).unwrap();
            let hearer = if whole {
                hearer.with_whole_model()
            } else {
                hearer
            };
            Quiet::new(hearer.with_lead(LEAD).unwrap())
        };
        let (mut shared, mut whole) = (hearer(false), hearer(true));
        assert!(shared.models().shared().is_ok());
        assert!(whole.models().shared().is_err());
        for file in sound.split(':') {
            shared.forget();
            whole.forget();
            for block in samples_of(file).chunks(320) {
                let a = shared.hear(block).unwrap().scores;
                let b = whole.hear(block).unwrap().scores;
                assert_eq!(a.len(), b.len(), "{file} at {step_ms} ms");
                for (a, b) in a.iter().zip(&b) {
                    assert!(
                        (a.name - b.name).abs() < 1e-4 && a.late == b.late,
                        "{file} at {step_ms} ms: {a:?} against {b:?}"
                    );
                }
            }
        }
        let (worked, taken) = shared.models().shared_counts();
        assert!(worked > 0 && (taken > 0 || step_ms == 80));
        assert_eq!(whole.models().shared_counts(), (0, 0));
    }
}
