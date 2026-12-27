//! "Hm?" and the breath it falls asleep with sound as they did in the lamp's old voice, to the sample: each by its
//! SHA-256, taken on 26 December 2026 from a second working of the old voice's own sums.
use pai_msgs::OwnSound;
use pai_speak::own_sound::samples;
use sha2::{Digest, Sha256};

fn sum(sound: OwnSound) -> (usize, String) {
    let samples = samples(sound);
    let bytes: Vec<u8> = samples.iter().flat_map(|one| one.to_le_bytes()).collect();
    let sum = Sha256::digest(bytes);
    let sum = sum.iter().map(|byte| format!("{byte:02x}")).collect();
    (samples.len(), sum)
}

#[test]
fn its_own_sounds_are_the_old_voices() {
    let hum = "8260e113da3ba8c93821100d1aec9ec5bd45fdef8123b96827c528342021800f";
    let breath = "d08f24eb09619e1cd428b6cd07d8c8c0ce27c0a277443b943ecfc5c486e598a8";
    assert_eq!(sum(OwnSound::Hm), (7_200, hum.to_owned()));
    assert_eq!(sum(OwnSound::Breath), (21_600, breath.to_owned()));
}
