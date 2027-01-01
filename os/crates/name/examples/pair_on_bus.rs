//! A trial of `pai-name --pair` on a bus of one's own, with no microphone:
//! `pair_on_bus BUS_ROOT FILE...` says WAV files (16 kHz, one channel, 16 bits) on mic2/audio and
//! mic2/over_voice as `pai-sound` does, 20 ms at a time and no faster, a second of quiet between
//! them. The lamp is said to speak from halfway through the files on, and the board to have
//! `TRIAL_C` degrees (50; "none" says nothing of it). What `name/heard` says meanwhile is printed.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{Audio, BoardState, NameHeard, Voice, VoiceState};
use std::time::{Duration, Instant};

fn main() -> std::io::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [root, files @ ..] = given.as_slice() else {
        return Err(std::io::Error::other("usage: pair_on_bus BUS_ROOT FILE..."));
    };
    let bus = Bus::new(root)?;
    let mut sounds = Vec::new();
    for topic in [Audio::TOPICS[1], Audio::OVER_VOICE_TOPIC] {
        sounds.push(bus.publisher_declared(topic, &Audio::declaration(), "sound")?);
    }
    let mut state =
        bus.publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "speak")?;
    let mut board =
        bus.publisher_declared(BoardState::TOPIC, &BoardState::declaration(), "health")?;
    let warm = std::env::var("TRIAL_C").unwrap_or("50".into());
    let mut names = bus.subscribe_typed(NameHeard::TOPIC, "trial", NameHeard::TYPE)?;
    let (began, mut sequence) = (Instant::now(), 0);
    for (at, file) in files.iter().enumerate() {
        let says = if at * 2 >= files.len() {
            Voice::Speaking
        } else {
            Voice::Resting
        };
        state.publish_json(monotonic_us(), &VoiceState::of(says))?;
        if let Ok(degrees) = warm.parse::<f32>() {
            let state = BoardState {
                temperature_c: [("cpu".to_owned(), degrees)].into(),
                cpu_load: 0.1,
                memory_used: 0.1,
                disk_free: 0.9,
                uptime_s: 1,
                wifi_dbm: None,
                clock_synced: None,
            };
            board.publish_json(monotonic_us(), &state)?;
        }
        let bytes = std::fs::read(file)?;
        let data = bytes.windows(4).position(|name| name == b"data");
        let mut sound = bytes[data.map_or(0, |at| at + 8)..].to_vec();
        sound.resize(sound.len().next_multiple_of(640) + 50 * 640, 0);
        println!("{} {file} {says:?}", monotonic_us());
        for block in sound.chunks(640) {
            let audio = Audio {
                sample_rate: 16_000,
                channels: 1,
                sample_format: Audio::S16LE.to_owned(),
                sequence,
            };
            sequence += 1;
            let due = Duration::from_millis(20 * sequence);
            std::thread::sleep(due.saturating_sub(began.elapsed()));
            for topic in &mut sounds {
                topic.publish_bytes(monotonic_us(), Audio::ENCODING, &audio.block(block)?)?;
            }
            while let Some(name) = names.recv(Duration::ZERO)? {
                println!("  name/heard {}", String::from_utf8_lossy(&name.payload));
            }
        }
    }
    Ok(())
}
