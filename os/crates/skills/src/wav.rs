//! Asset validation at load and at play. Both short sounds and the
//! separately authorized recordings use the same PCM and loudness limits.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read},
    path::Path,
};

pub const SOUND_RATE: u32 = 24_000;

pub const SOUND_MOST_FRAMES: u32 = SOUND_RATE * 3;

pub const SOUND_MOST_BYTES: u64 = 44 + 2 * SOUND_MOST_FRAMES as u64 + 4_096;

/// As loud as the lamp's own sounds: one that is softer than its speech and still heard across a room.
pub const SOUND_LOUDEST_DBFS: f64 = pai_msgs::OwnSound::DBFS;

pub const SOUND_PEAK_DBFS: f64 = pai_msgs::OwnSound::PEAK_DBFS;

/// A clip a person asked for (a paired computer's or an app's, such as a sung line): as loud as the lamp's speech,
/// which is about 4 dB over its own sounds (`pai_msgs::OwnSound::DBFS`), so a song is heard as its words are.
pub const CLIP_LOUDEST_DBFS: f64 = SOUND_LOUDEST_DBFS + 4.0;

/// A clip's peak: a sung or spoken line peaks some 10 dB over its loudest 10 ms, so -12 dBFS held it 8 dB under its
/// own bound. Still short of full scale.
pub const CLIP_PEAK_DBFS: f64 = -6.0;

const SOUND_WINDOW: usize = 240;

pub(crate) fn read_sound_bytes(path: &Path, most_bytes: u64) -> Result<Vec<u8>, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits() as i32)
        .open(path)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                "not found".to_owned()
            } else if error.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()) {
                // A link, refused by `O_NOFOLLOW`.
                "not a regular file".to_owned()
            } else {
                "not readable".to_owned()
            }
        })?;
    let metadata = file.metadata().map_err(|_| "not readable".to_owned())?;
    if !metadata.is_file() {
        return Err("not a regular file".into());
    }
    if metadata.len() > most_bytes {
        return Err(format!("more than {most_bytes} bytes"));
    }
    let mut bytes = Vec::new();
    file.take(most_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "not readable".to_owned())?;
    if bytes.len() as u64 > most_bytes {
        return Err(format!("more than {most_bytes} bytes"));
    }
    Ok(bytes)
}

pub fn decode_sound_with_limit(bytes: &[u8], most_frames: u32) -> Result<Vec<i16>, String> {
    decode_within(bytes, most_frames, SOUND_LOUDEST_DBFS, SOUND_PEAK_DBFS)
}

/// A clip a person asked for, held to [`CLIP_LOUDEST_DBFS`] and [`CLIP_PEAK_DBFS`] in place of a sound's bounds.
pub fn decode_clip_with_limit(bytes: &[u8], most_frames: u32) -> Result<Vec<i16>, String> {
    decode_within(bytes, most_frames, CLIP_LOUDEST_DBFS, CLIP_PEAK_DBFS)
}

fn decode_within(
    bytes: &[u8],
    most_frames: u32,
    loudest_dbfs: f64,
    peak_dbfs: f64,
) -> Result<Vec<i16>, String> {
    let reader = hound::WavReader::new(Cursor::new(bytes)).map_err(|_| "not a WAV file")?;
    let spec = reader.spec();
    if spec.channels != 1
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
        || spec.sample_rate != SOUND_RATE
    {
        return Err(format!("not 16-bit mono PCM at {SOUND_RATE} Hz"));
    }
    if !(1..=most_frames).contains(&reader.duration()) {
        return Err(format!(
            "not 1 to {most_frames} frames ({} s at most)",
            most_frames / SOUND_RATE
        ));
    }
    let samples = reader
        .into_samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "a WAV file cut short")?;
    let full = 32_767.0;
    let peak = samples
        .iter()
        .map(|&sample| f64::from(sample).abs())
        .fold(0.0, f64::max);
    if peak > full * 10f64.powf(peak_dbfs / 20.0) {
        return Err(format!("a peak past {peak_dbfs} dBFS"));
    }
    let loudest = samples
        .chunks(SOUND_WINDOW)
        .map(|window| {
            let power = window.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
            (power / window.len() as f64).sqrt()
        })
        .fold(0.0, f64::max);
    if loudest > full * 10f64.powf(loudest_dbfs / 20.0) {
        return Err(format!("louder than {loudest_dbfs} dBFS RMS over 10 ms"));
    }
    Ok(samples)
}
pub const MOST_FRAMES: u32 = SOUND_RATE * 60;

pub const MOST_BYTES: u64 = 44 + 2 * MOST_FRAMES as u64 + 4_096;

pub struct CheckedSound {
    pub samples: Vec<i16>,
    pub sha256: String,
}

pub fn read_sound(path: &Path) -> Result<CheckedSound, String> {
    let bytes = read_sound_bytes(path, MOST_BYTES)?;
    let samples = decode_sound_with_limit(&bytes, MOST_FRAMES)?;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Ok(CheckedSound { samples, sha256 })
}
pub fn check(path: &Path) -> Result<(), String> {
    let bytes = read_sound_bytes(path, SOUND_MOST_BYTES)?;
    decode_sound_with_limit(&bytes, SOUND_MOST_FRAMES).map(drop)
}
