//! A recording the lamp plays in place of words: a skill's sound, or one a paired computer sent. Whoever
//! took the file in has checked how loud it may be for anybody who asks for it. Who asked is known here alone: one that
//! no person asked for is no louder than a sound of the lamp's own ([`no_louder_than_its_own`]).
use pai_msgs::{Audio, OwnSound};
use std::{
    fs::{self, OpenOptions},
    io::{self, BufReader},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

/// The longest, 30 s, as a paired computer's sounds may be: it is held in memory whole.
const LONGEST: u32 = 30 * Audio::SPEAKER_SAMPLE_RATE;

/// 10 ms, as a clip is weighed where it is taken in (`pai_skills::wav`).
const WINDOW: usize = (Audio::SPEAKER_SAMPLE_RATE / 100) as usize;

/// `samples` as loud as they are, or, where they are louder than the lamp's own sounds may be, all of them turned down by as much:
/// nobody has to have asked for those (`OwnSound::DBFS`).
pub fn no_louder_than_its_own(samples: Vec<i16>) -> Vec<i16> {
    let square = |sample: &i16| f64::from(*sample).powi(2);
    let mean = |part: &[i16]| part.iter().map(square).sum::<f64>() / part.len() as f64;
    let loudest = samples.chunks(WINDOW).map(mean).fold(0.0, f64::max).sqrt();
    let peak = samples.iter().map(square).fold(0.0, f64::max).sqrt();
    let most = |dbfs: f64| f64::from(i16::MAX) * 10_f64.powf(dbfs / 20.0);
    let by = (most(OwnSound::DBFS) / loudest).min(most(OwnSound::PEAK_DBFS) / peak);
    // Silence has nothing to turn down.
    if by.is_nan() || by >= 1.0 {
        return samples;
    }
    let down = |sample: i16| (f64::from(sample) * by) as i16;
    samples.into_iter().map(down).collect()
}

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

    /// A clip within the bound stays as it is, to the sample. A louder one comes down as a whole: its softest part stays as far
    /// under its loudest as it was.
    #[test]
    fn one_nobody_asked_for_is_no_louder_than_the_lamps_own_sounds() {
        let tone = |dbfs: f64| -> Vec<i16> {
            let high = f64::from(i16::MAX) * 10_f64.powf(dbfs / 20.0) * 2_f64.sqrt();
            (0..4_800)
                .map(|n| (high * (f64::from(n) * 0.2).sin()) as i16)
                .collect()
        };
        let level = |samples: &[i16]| {
            let square = |sample: &i16| f64::from(*sample).powi(2);
            let mean = samples.iter().map(square).sum::<f64>() / samples.len() as f64;
            20.0 * (mean.sqrt() / f64::from(i16::MAX)).log10()
        };
        for soft in [tone(-24.0), Vec::new(), vec![0; 480]] {
            assert_eq!(no_louder_than_its_own(soft.clone()), soft);
        }
        let song = [tone(-26.0), tone(-14.0)].concat();
        let down = no_louder_than_its_own(song);
        let (soft, loud) = down.split_at(4_800);
        assert!(
            (level(loud) - OwnSound::DBFS).abs() < 0.5,
            "{}",
            level(loud)
        );
        assert!(
            (level(loud) - level(soft) - 12.0).abs() < 0.5,
            "{}",
            level(soft)
        );
        // One click over the peak brings all of it down too.
        let mut click = tone(-40.0);
        click[7] = i16::MAX;
        let most = no_louder_than_its_own(click).into_iter().max().unwrap();
        let peak = 20.0 * (f64::from(most) / f64::from(i16::MAX)).log10();
        assert!(peak <= OwnSound::PEAK_DBFS && peak > -20.0, "{peak}");
    }
}
