//! A recording the lamp plays in place of words: a skill's sound, or one a paired computer sent. Whoever
//! took the file in has checked how loud it is; here it is only read.
use pai_msgs::Audio;
use std::{
    fs::{self, OpenOptions},
    io::{self, BufReader},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

/// The longest, 30 s, as a paired computer's sounds may be: it is held in memory whole.
const LONGEST: u32 = 30 * Audio::SPEAKER_SAMPLE_RATE;

/// Its samples. Only a file that really lies in one of `folders`, every link followed, is read.
pub fn read(path: &Path, folders: &[PathBuf]) -> io::Result<Vec<i16>> {
    let other = |why: &str| io::Error::other(why.to_owned());
    let real = fs::canonicalize(path)?;
    let lies_in = |folder: &PathBuf| fs::canonicalize(folder).is_ok_and(|at| real.starts_with(at));
    if !folders.iter().any(lies_in) {
        return Err(other("not in a folder of recordings"));
    }
    // A pipe in a file's place would hold the reader.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(
            rustix::fs::OFlags::NOFOLLOW.bits() as i32 | rustix::fs::OFlags::NONBLOCK.bits() as i32,
        )
        .open(&real)?;
    if !file.metadata()?.is_file() {
        return Err(other("not a file"));
    }
    let sound = hound::WavReader::new(BufReader::new(file)).map_err(io::Error::other)?;
    let spec = sound.spec();
    let as_played = (
        spec.channels,
        spec.sample_rate,
        spec.bits_per_sample,
        spec.sample_format,
    ) == (1, Audio::SPEAKER_SAMPLE_RATE, 16, hound::SampleFormat::Int);
    if !as_played || sound.duration() > LONGEST {
        return Err(other(
            "not 24 kHz, one channel, 16 bits, or longer than 30 s",
        ));
    }
    sound
        .into_samples()
        .collect::<Result<_, _>>()
        .map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, rate: u32, samples: &[i16]) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut file = hound::WavWriter::create(path, spec).unwrap();
        for sample in samples {
            file.write_sample(*sample).unwrap();
        }
        file.finalize().unwrap();
    }

    #[test]
    fn it_reads_a_sound_of_its_folders_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let (sounds, outside) = (dir.path().join("sounds"), dir.path().join("outside.wav"));
        fs::create_dir(&sounds).unwrap();
        let folders = [dir.path().join("not-there"), sounds.clone()];
        write(&sounds.join("chime.wav"), 24_000, &[1, -2, 3]);
        assert_eq!(
            read(&sounds.join("chime.wav"), &folders).unwrap(),
            [1, -2, 3]
        );
        write(&outside, 24_000, &[1]);
        write(&sounds.join("slow.wav"), 16_000, &[1]);
        std::os::unix::fs::symlink(&outside, sounds.join("link.wav")).unwrap();
        fs::write(sounds.join("words.wav"), "no sound").unwrap();
        fs::create_dir(sounds.join("folder.wav")).unwrap();
        for name in [
            "../outside.wav",
            "slow.wav",
            "link.wav",
            "words.wav",
            "folder.wav",
            "none.wav",
        ] {
            assert!(read(&sounds.join(name), &folders).is_err(), "{name}");
        }
    }
}
