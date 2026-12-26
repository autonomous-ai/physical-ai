//! When the canceller is told how late the microphone hears the speaker, and what: block by block as the old voice told it
//! (`lateness.txt`, taken while both were compared to the bit, 26 December 2026).
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES};
use pai_sound::reference::{FromCard, Reference};

fn noise(seed: &mut u64) -> i16 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (*seed >> 48) as i16 / 8
}

/// Ten seconds with the speaker's clock `ppm` faster than the microphone's: how late its hundred blocks were told in each,
/// added up.
fn lateness(ppm: f64) -> String {
    let mut reference = Reference::default();
    let mut echo = EchoProcessor::new(false).with_over_voice();
    let begins = 1_000_000;
    reference.from_card(FromCard::Starts);
    for _ in 0..2 {
        reference.from_card(FromCard::Took {
            at_us: begins,
            queued: RENDER_SAMPLES * 2,
            samples: vec![0; RENDER_SAMPLES],
        });
    }
    reference.microphone_begins();
    let (mut seed, mut sent) = (7, 0u64);
    let step = 10_000.0 / (1.0 + ppm * 1e-6);
    let (mut told, mut second) = (String::new(), 0);
    for block in 1..=1_000_u64 {
        // A little late, as a loop is, and never the same.
        let now = begins + block * 10_000 + (noise(&mut seed).unsigned_abs() % 900) as u64;
        while begins + 9_000 + (sent as f64 * step) as u64 <= now {
            // Two seconds of sound and one of silence.
            let sounds = sent % 300 < 200;
            let mut sample = || if sounds { noise(&mut seed) } else { 0 };
            let samples: Vec<i16> = (0..RENDER_SAMPLES).map(|_| sample()).collect();
            reference.from_card(FromCard::Took {
                at_us: begins + 9_000 + (sent as f64 * step) as u64,
                queued: 460,
                samples,
            });
            sent += 1;
        }
        let waiting = (seed % 48) as usize;
        let mut microphone = [0; CAPTURE_SAMPLES];
        for to in &mut microphone {
            *to = noise(&mut seed) / 64;
        }
        let late = reference.step(waiting, now, &mut echo).unwrap();
        let late = late.expect("it knows from the first block on");
        echo.capture(&microphone, late).unwrap();
        second += u64::from(late);
        if block % 100 == 0 {
            told += &format!("{ppm} {} {second}\n", block / 100);
            second = 0;
        }
    }
    assert_eq!(reference.begun, 1);
    told
}

#[test]
fn the_canceller_is_told_as_the_old_voice_told_it() {
    let told: String = [0.0, 157.0, -157.0].map(lateness).concat();
    assert!(
        told == include_str!("lateness.txt"),
        "another lateness:\n<<<\n{told}>>>"
    );
}
