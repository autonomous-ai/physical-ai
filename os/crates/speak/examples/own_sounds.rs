//! The lamp's sounds with no words as WAV files, ten tellings of each, for somebody to hear.
//!
//!   cargo run -p pai-speak --example own_sounds -- FOLDER
use pai_msgs::OwnSound;
use pai_speak::own_sound::{RATE, samples};
use std::{fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let folder: PathBuf = (std::env::args_os().nth(1))
        .ok_or_else(|| io::Error::other("usage: own_sounds FOLDER"))?
        .into();
    fs::create_dir_all(&folder)?;
    for (name, sound) in [
        ("hm", OwnSound::Hm),
        ("waking", OwnSound::Waking),
        ("breath", OwnSound::Breath),
    ] {
        for telling in 0..10 {
            let told = samples(sound, &format!("a-{telling}"));
            let long = u32::try_from(told.len() * 2).map_err(io::Error::other)?;
            let mut file = b"RIFF".to_vec();
            file.extend((36 + long).to_le_bytes());
            file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
            file.extend(RATE.to_le_bytes());
            file.extend((RATE * 2).to_le_bytes());
            file.extend(b"\x02\0\x10\0data");
            file.extend(long.to_le_bytes());
            file.extend(told.iter().flat_map(|one| one.to_le_bytes()));
            fs::write(folder.join(format!("{name}-{telling}.wav")), file)?;
        }
    }
    Ok(())
}
