//! The real program on a bus: a sound of the lamp's own that is no speech (a "hm?", an act's music) is
//! none of the room's, though the voice's state says that it rests. On Linux it takes the gate's word
//! from `pai-gate.service` alone, so this runs on a developer's machine:
//!
//!     EARS_BUS_IN=/Volumes/MEMORY_DISK cargo test -p pai-ears --test its_own_sounds -- --ignored
#![cfg(not(target_os = "linux"))]
use pai_bus::{Bus, Publisher};
use pai_msgs::{Audio, GateSenses, RoomSound, SpeakerPlayed, SuddenSound, Voice, VoiceState};
use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const BLOCK: usize = 320;
const BLOCK_US: u64 = 20_000;

/// 20 ms of noise at about `dbfs`, never the same twice.
fn noise(dbfs: f64, seed: &mut u64) -> Vec<u8> {
    let most = 10f64.powf(dbfs / 20.0) * 3f64.sqrt() * 32_767.0;
    let sample = |_| {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let unit = ((*seed >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0;
        ((unit * most) as i16).to_le_bytes()
    };
    (0..BLOCK).flat_map(sample).collect()
}

struct Running(std::process::Child, std::path::PathBuf);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

#[test]
#[ignore = "its bus has to lie in memory, as on a lamp: EARS_BUS_IN=DIR"]
fn a_sound_of_its_own_that_is_no_speech_is_not_the_rooms() {
    let memory = std::env::var("EARS_BUS_IN").expect("EARS_BUS_IN");
    let root = std::path::Path::new(&memory).join(format!("ears-own-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let says = |topic, declared: &pai_bus::Declaration, by| -> Publisher {
        bus.publisher_declared(topic, declared, by).unwrap()
    };
    let mut gate = says(GateSenses::TOPIC, &GateSenses::declaration(), "gate");
    let mut state = says(VoiceState::TOPIC, &VoiceState::declaration(), "voice");
    let mut speaker = says(SpeakerPlayed::TOPIC, &SpeakerPlayed::declaration(), "sound");
    let mut microphone = says("mic1/audio", &Audio::declaration(), "sound");
    let mut sudden = bus.subscribe(SuddenSound::TOPIC, "test").unwrap();
    let mut levels = bus.subscribe(RoomSound::TOPIC, "test").unwrap();
    let program = Command::new(env!("CARGO_BIN_EXE_pai-ears"))
        .args(["--device", "bus:mic1", "--bus-root"])
        .arg(&root)
        .env("PAI_PRIVACY_CONTROLS", "no-slide")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _running = Running(program, root);
    let mut seed = 7;
    let (began, mut open) = (Instant::now(), 0);
    let (mut heard, mut own) = (Vec::new(), Vec::new());
    // A knock's worth of sound each: at 5 s the lamp's own, at 7 s the room's.
    for n in 0..425u64 {
        while began.elapsed() < Duration::from_micros(n * BLOCK_US) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let now = pai_bus::monotonic_us();
        if n % 25 == 0 {
            let word = GateSenses {
                open: true,
                why: None,
                name: false,
            };
            gate.publish_json(now, &word).unwrap();
            let rests = serde_json::json!({ "state": Voice::Resting });
            state.publish_json(now, &rests).unwrap();
        }
        let its_own = (248..256).contains(&n);
        if its_own {
            let played = serde_json::json!({"of": "hm", "from": n * 480, "to": (n + 1) * 480,
                "start_us": now, "end_us": now + BLOCK_US, "level": 0.4, "coming": [0.4]});
            speaker.publish_json(now, &played).unwrap();
        }
        let loud = (250..253).contains(&n) || (350..353).contains(&n);
        let head = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: n,
        };
        let block = head.block(&noise(if loud { -14.0 } else { -55.0 }, &mut seed));
        microphone
            .publish_bytes(now, Audio::ENCODING, &block.unwrap())
            .unwrap();
        while sudden.recv(Duration::ZERO).unwrap().is_some() {
            heard.push(n);
        }
        while let Some(message) = levels.recv(Duration::ZERO).unwrap() {
            open += 1;
            if message.parse::<RoomSound>().unwrap().own_voice {
                own.push(n);
            }
        }
    }
    assert!(open > 60, "this machine is too busy to say: {open}");
    assert!(
        matches!(heard[..], [at] if (360..380).contains(&at)),
        "{heard:?}"
    );
    assert!(
        own.iter().all(|at| (248..295).contains(at)) && own.len() >= 4,
        "{own:?}"
    );
}
