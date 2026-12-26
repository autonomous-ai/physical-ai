//! What the canceller is given, and so what `mic2/audio` is, against the old voice's own code on the same made sound:
//! the same to the bit. It goes with `pai-voice`.
use pai_audio::{CAPTURE_SAMPLES, EchoProcessor, RENDER_SAMPLES};
use pai_sound::reference::{FromCard, Reference};
use pai_voice::{
    reference::{RecoveryPolicy, ReferenceAssembly},
    wire::{ClockPrimed, RenderPayload, RenderReference},
};

fn noise(seed: &mut u64) -> i16 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (*seed >> 48) as i16 / 8
}

/// Both sides over `seconds` with the speaker's clock `ppm` faster than the microphone's, and the microphone hearing
/// the speaker 60 ms later. Returns how many blocks went through the canceller.
fn compare(seconds: u64, ppm: f64) -> usize {
    let mut old = ReferenceAssembly::recovering(RecoveryPolicy::BOUNDED);
    let mut old_echo = EchoProcessor::new(false).with_over_voice();
    let mut new = Reference::default();
    let mut new_echo = EchoProcessor::new(false).with_over_voice();
    let begins = 1_000_000;
    let prime = ClockPrimed {
        playback_epoch: 1,
        privacy_generation: 1,
        accepted_zero_frames: RENDER_SAMPLES * 2,
        accepted_at_us: begins,
        queue_observed_at_us: begins,
        queued_frames: RENDER_SAMPLES * 2,
        discarded: None,
    };
    old.prime(prime, begins, 1, &mut old_echo).unwrap();
    old.started(1, begins, begins, begins).unwrap();
    new.from_card(FromCard::Starts);
    for _ in 0..2 {
        new.from_card(FromCard::Took {
            at_us: begins,
            queued: RENDER_SAMPLES * 2,
            samples: vec![0; RENDER_SAMPLES],
        });
    }
    new.microphone_begins();
    // Whose the sound is plays no part here.
    let owner: pai_turn_owner::TurnOwner = serde_json::from_str(&format!(
        r#"{{"boot":{:?},"turn":1,"generation":1}}"#,
        [1; 16]
    ))
    .unwrap();
    let (mut seed, mut heard) = (7, vec![0i16; 960]);
    let (mut sent, mut compared) = (0u64, 0);
    let step = 10_000.0 / (1.0 + ppm * 1e-6);
    for block in 1..=seconds * 100 {
        // A little late, as a loop is, and never the same.
        let now = begins + block * 10_000 + (noise(&mut seed).unsigned_abs() % 900) as u64;
        while begins + 9_000 + (sent as f64 * step) as u64 <= now {
            let at_us = begins + 9_000 + (sent as f64 * step) as u64;
            // Two seconds of sound and one of silence.
            let samples: Vec<i16> = (0..RENDER_SAMPLES)
                .map(|_| {
                    if sent % 300 < 200 {
                        noise(&mut seed)
                    } else {
                        0
                    }
                })
                .collect();
            heard.extend(
                samples
                    .chunks_exact(3)
                    .flat_map(|of| [of[0] / 4, of[1] / 4]),
            );
            let payload = if samples.iter().all(|&sample| sample == 0) {
                RenderPayload::Silence {
                    frames: RENDER_SAMPLES as u16,
                }
            } else {
                RenderPayload::Speech {
                    owner,
                    samples: samples.clone(),
                }
            };
            old.accept(
                RenderReference {
                    playback_epoch: 1,
                    privacy_generation: 1,
                    sequence: sent + 1,
                    accepted_at_us: at_us,
                    queue_observed_at_us: at_us,
                    first_sample: (sent + 2) * RENDER_SAMPLES as u64,
                    queued_frames: 460,
                    payload,
                },
                now,
                1,
                &mut old_echo,
            )
            .unwrap();
            new.from_card(FromCard::Took {
                at_us,
                queued: 460,
                samples,
            });
            sent += 1;
        }
        let waiting = (seed % 48) as usize;
        let mut microphone = [0; CAPTURE_SAMPLES];
        for (to, from) in microphone.iter_mut().zip(heard.drain(..CAPTURE_SAMPLES)) {
            *to = from + noise(&mut seed) / 64;
        }
        let was = old
            .capture_step(waiting as i64, now, now, &mut old_echo)
            .unwrap();
        let is = new.step(waiting, now, &mut new_echo).unwrap();
        assert_eq!(is, was, "block {block}: how late the microphone hears it");
        let Some(late) = is else { continue };
        let was = old_echo.capture(&microphone, late).unwrap();
        let is = new_echo.capture(&microphone, late).unwrap();
        assert_eq!(is, was, "block {block}");
        assert_eq!(
            new_echo.over_voice(),
            old_echo.over_voice(),
            "block {block}"
        );
        assert_eq!(new_echo.evidence(), old_echo.evidence(), "block {block}");
        compared += 1;
    }
    assert_eq!(new.begun, 1);
    compared
}

#[test]
fn the_canceller_hears_the_same_speaker_as_in_the_old_voice() {
    assert_eq!(compare(10, 0.0), 1_000);
}

#[test]
fn and_with_a_speaker_whose_clock_is_faster() {
    assert_eq!(compare(10, 157.0), 1_000);
}

#[test]
fn and_with_one_whose_clock_is_slower() {
    assert_eq!(compare(10, -157.0), 1_000);
}
