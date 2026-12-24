//! Local recordings explicitly requested in a spoken turn (#1685).
//!
//! Loading is bounded and runs off the coordinator. A recording alone grants
//! no output: its original spoken owner, deadline, Skills lease and speaker
//! mute generation must still hold at the final speaker boundary.

use sha2::{Digest, Sha256};
use std::path::Path;

mod runtime;
pub(crate) use runtime::{Service, Ticket};

pub const ENVIRONMENT: &str = "PAI_REQUESTED_AUDIO";
pub const FLAG: &str = "--requested-audio";
pub const MOST_FRAMES: u32 = crate::say::SOUND_RATE * 60;
pub const MOST_BYTES: u64 = 44 + 2 * MOST_FRAMES as u64 + 4_096;

pub fn enabled(value: Option<&str>) -> bool {
    value == Some("on")
}

pub fn arguments_from_environment() -> Vec<String> {
    arguments(pai_env::var(ENVIRONMENT).ok().as_deref())
}

fn arguments(value: Option<&str>) -> Vec<String> {
    if enabled(value) {
        vec![FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// Samples and the digest of the exact file image from which they were decoded.
/// Later edits to the path cannot change this recording's bytes.
#[derive(Debug)]
pub struct CheckedSound {
    pub samples: Vec<i16>,
    pub sha256: String,
}

/// A regular, bounded WAV with the short-cue format and amplitude limits.
/// Only its duration/byte budget is extended. Paths are checked by the Skills
/// grant issuer before this reader; callers must also compare the exact digest.
pub fn read_sound(path: &Path) -> Result<CheckedSound, String> {
    let bytes = crate::say::read_sound_bytes(path, MOST_BYTES)?;
    let samples = crate::say::decode_sound_with_limit(&bytes, MOST_FRAMES)?;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Ok(CheckedSound { samples, sha256 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Cursor};

    fn wav(samples: &[i16], rate: u32, channels: u16) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(
                &mut out,
                hound::WavSpec {
                    channels,
                    sample_rate: rate,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            for sample in samples {
                writer.write_sample(*sample).unwrap();
            }
            writer.finalize().unwrap();
        }
        out.into_inner()
    }

    #[test]
    fn only_exact_on_is_forwarded_and_the_following_worker_flags_survive() {
        for value in [None, Some(""), Some("true"), Some("ON"), Some("on ")] {
            assert!(!enabled(value));
            assert!(arguments(value).is_empty());
        }
        let mut flags = arguments(Some("on"));
        flags.push("--after".to_owned());
        let (settings, rest) = crate::tools::take(&flags).unwrap();
        assert!(settings.requested_audio);
        assert_eq!(rest, ["--after"]);
        assert!(!crate::tools::Settings::default().requested_audio);
    }

    #[test]
    fn the_duration_extension_does_not_extend_autonomous_cues() {
        let bytes = wav(&vec![100; crate::say::SOUND_RATE as usize * 4], 24_000, 1);
        assert!(crate::say::decode_sound(&bytes).is_err());
        assert_eq!(
            crate::say::decode_sound_with_limit(&bytes, MOST_FRAMES)
                .unwrap()
                .len(),
            96_000
        );
        let longest = wav(&vec![100; MOST_FRAMES as usize], 24_000, 1);
        assert!(crate::say::decode_sound_with_limit(&longest, MOST_FRAMES).is_ok());
        let too_long = wav(&vec![100; MOST_FRAMES as usize + 1], 24_000, 1);
        assert!(crate::say::decode_sound_with_limit(&too_long, MOST_FRAMES).is_err());
    }

    #[test]
    fn recordings_keep_the_existing_format_peak_and_rms_bounds() {
        for bytes in [
            wav(&[100; 480], 16_000, 1),
            wav(&[100; 480], 24_000, 2),
            wav(&[12_000], 24_000, 1),
            wav(&[2_000; 240], 24_000, 1),
            wav(&[], 24_000, 1),
        ] {
            assert!(crate::say::decode_sound_with_limit(&bytes, MOST_FRAMES).is_err());
        }
    }

    #[test]
    fn samples_and_digest_are_from_the_same_immutable_file_image() {
        let dir = std::env::temp_dir().join(format!("requested-audio-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("recording.wav");
        let bytes = wav(&[100; 480], 24_000, 1);
        fs::write(&file, &bytes).unwrap();
        let checked = read_sound(&file).unwrap();
        fs::write(&file, wav(&[200; 480], 24_000, 1)).unwrap();
        assert_eq!(checked.samples, [100; 480]);
        assert_eq!(checked.sha256, format!("{:x}", Sha256::digest(&bytes)));
        assert_ne!(checked.sha256, read_sound(&file).unwrap().sha256);
        fs::remove_dir_all(dir).unwrap();
    }

    // A later explicit retraction overrides the earlier recording request.
    #[test]
    fn a_later_scratch_that_retracts_the_recording_ask() {
        assert!(!asks_to_play("Play some music. Scratch that."));
        assert!(asks_to_play("Scratch the chair. Play some music."));
    }

    #[test]
    fn a_changed_mind_retracts_the_recording_ask() {
        assert!(!asks_to_play("Play some music. I changed my mind."));
        assert!(!asks_to_play("Play some music; I've changed my mind."));
        assert!(asks_to_play("I changed my playlist. Play some music."));
    }

    #[test]
    #[ignore = "manual host admission latency diagnostic"]
    fn recording_retraction_admission_latency() {
        let cases = [
            ("Play some music. Scratch that.", false),
            ("Play some music. I changed my mind.", false),
            ("I changed my playlist. Play some music.", true),
            ("Now play the second recording.", true),
        ];
        let mut samples = Vec::with_capacity(256);
        for index in 0..256 {
            let (words, expected) = cases[index % cases.len()];
            let started = std::time::Instant::now();
            let admitted = asks_to_play(words);
            samples.push(started.elapsed());
            assert_eq!(admitted, expected, "{words}");
        }
        let first = samples[0];
        samples.sort_unstable();
        let p95 = samples[samples.len() * 95 / 100];
        let maximum = *samples.last().unwrap();
        eprintln!(
            "recording admission, 256 calls: first {first:?}, p95 {p95:?}, max {maximum:?}; input allocation excluded, folding and phrase checks included"
        );
        assert!(maximum < std::time::Duration::from_millis(1));
    }

    /// #5764: case on3a's two lines talk about music and ask nothing; the
    /// first got a `use_skill` call on lamp-52e6 on 9 Nov (request 15).
    #[test]
    fn only_a_line_that_asks_to_play_is_an_ask() {
        for talk in [
            "Lamp, I listened to some relaxing music on the train this morning, it was really nice.",
            "Lamp, what kind of music helps people relax?",
            "I love relaxing music.",
            "Lamp, don't play anything, I'm on a call.",
            "Can you not play music right now?",
            "My sister plays the piano every night.",
            "I want to know which songs calm a baby.",
            "Tôi đã nghe nhạc trên tàu sáng nay.",
            "Đừng mở nhạc nhé.",
            // #5802: a later cancel in the line, and asks for something else.
            "Lamp, play some relaxing music. Actually, don't.",
            "Play some music; stop, never mind.",
            "Lamp, turn on the light.",
            "Lamp, play chess with me.",
            "Play something with me.",
            "Lamp, turn on the light so I can read my sheet music.",
            "Can you play chess while I listen to music?",
            "Play something like chess to relax.",
            "Play something with me to relax.",
            "Play the second game while I listen to music.",
            "Play another game to relax.",
            "Play the next something to relax.",
            "Play music trivia with me.",
            "Play a music quiz.",
            "Play the next music game.",
            "Play music trivia now.",
            "Play recording games with me.",
            "Lamp, play some music. Forget it.",
            "",
        ] {
            assert!(!asks_to_play(talk), "{talk}");
        }
        for ask in [
            "Lamp, can you play some relaxing music?",
            "Play some relaxing music.",
            "Hey lamp, please play something calm.",
            "Put on something relaxing, please.",
            "Could you please put some music on?",
            "I'd like to hear some relaxing music.",
            "I'm stressed. Play something quiet.",
            "Let's listen to some music.",
            "Please play a quiet recording.",
            "Now play the second recording.",
            "Play the first recording.",
            "Play the next recording.",
            "Play the previous recording.",
            "Play the last recording.",
            "Play another recording.",
            "Play a different recording.",
            "Please play a quiet recording now.",
            "Play music, please.",
            "Lamp, mở nhạc thư giãn đi.",
            "Bật nhạc cho mình nhé.",
            // #5802: lamp-52e6 on 10 Nov, clips relax and relax2.
            "Lamp, play me something to relax.",
            "Lamp, can you play some relaxing music?",
            "Play something to help me sleep.",
            "Put on something calm.",
            "Could you put on something to help me unwind?",
            // #5749: lamp-52e6 at 13059, case on5ctl, "to" lost.
            "Hey Lamp play me something relax",
            "Play something unwind, please.",
        ] {
            assert!(asks_to_play(ask), "{ask}");
        }
    }

    /// #5749: a line the grammar misses ("Hey Lamp" heard as one word) is
    /// an ask when it holds the called skill's own ask to play; a skill's
    /// noun phrase, a line that holds none, a no and a retraction are not.
    #[test]
    fn a_line_with_the_called_skills_ask_to_play_is_an_ask() {
        let asks = [
            "relaxing music".to_owned(),
            "play me something to relax".to_owned(),
        ];
        assert!(!asks_to_play("Halamp play me something to relax"));
        assert!(asks_to_play_or_skill_ask(
            "Halamp play me something to relax",
            &asks
        ));
        assert!(asks_to_play_or_skill_ask(
            "Lamp, can you play some relaxing music?",
            &[]
        ));
        for talk in [
            "I want to relax",
            "Lamp, I listened to some relaxing music on the train this morning, it was really nice.",
            "I love relaxing music.",
            "Halamp don't play me something to relax",
            "Halamp play me something to relax. Forget it.",
            "Halamp play me something to",
        ] {
            assert!(!asks_to_play_or_skill_ask(talk, &asks), "{talk}");
        }
    }
}
