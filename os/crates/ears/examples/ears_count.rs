//! `ears_count PAI_EARS MODELS_DIR OUT_DIR FILE.wav...`: what the real pai-ears says of files of sound. Each FILE (16 kHz,
//! one channel, 16 bits, a 44-byte head) gets a bus of its own, the voice's lease on `voice/privacy` and a pai-ears that
//! reads the file off `mic1/audio` at the speed it was recorded; the files run side by side. A FILE named `own-...` is fed
//! as the lamp's own voice: `voice/state` says speaking all through it. `OUT_DIR/FILE.jsonl` gets each `ears/sudden` and
//! `ears/classes` with `came_s` (when it reached the bus) and `at_s` (its own time), both in seconds into the file. No
//! microphone or speaker is opened.
use pai_bus::Bus;
use pai_msgs::{
    Audio, ClockStamp, JointState, MicrophonePrivacy, SoundClasses, SuddenSound, Voice, VoiceState,
};
use std::{
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const BLOCK_BYTES: usize = 640;
const PERIOD: Duration = Duration::from_millis(20);

/// The voice's word that the microphone may be open, every 10 ms, and what it is doing.
fn voice(bus: &Bus, doing: Voice, latest_us: &AtomicU64) -> io::Result<()> {
    let clock_id = pai_bus::kernel_boot_id().ok_or_else(|| io::Error::other("no boot id"))?;
    let mut lease = bus.publisher_declared(
        MicrophonePrivacy::TOPIC,
        &MicrophonePrivacy::declaration(),
        "voice",
    )?;
    let mut state =
        bus.publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")?;
    let mut before = None;
    for sequence in 1.. {
        let at_us = pai_ipc::monotonic_us();
        // From one lease to the next: over 50 ms is this stand-in's fault, not pai-ears'.
        latest_us.fetch_max(
            at_us - before.replace(at_us).unwrap_or(at_us),
            Ordering::Relaxed,
        );
        let said = MicrophonePrivacy {
            stamp: ClockStamp {
                clock_id: clock_id.to_owned(),
                at_us,
                sequence,
            },
            session_id: lease.boot().to_owned(),
            controller_boot: format!("{:032x}", 1),
            microphone_generation: 1,
            observed_us: at_us,
            expires_at_us: at_us + pai_msgs::MICROPHONE_PRIVACY_FRESH_US,
            permitted: true,
            physical_muted: None,
            no_slide: true,
        };
        lease.publish_json(at_us, &said)?;
        if sequence % 50 == 1 {
            state.publish_json(at_us, &VoiceState { state: doing })?;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn count(ears: &Path, models: &Path, out: &Path, file: &Path) -> io::Result<String> {
    let name = file
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let root = out.join(format!("bus-{name}"));
    std::fs::create_dir_all(&root)?;
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
    let yes = root.join("room-sounds.json");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    std::fs::write(
        &yes,
        pai_msgs::consent::bytes(pai_msgs::consent::ROOM_SOUNDS, now, "developer"),
    )?;
    std::fs::set_permissions(&yes, std::fs::Permissions::from_mode(0o600))?;
    let bus = Bus::new(root.join("bus"))?;
    let doing = if name.starts_with("own-") {
        Voice::Speaking
    } else {
        Voice::Resting
    };
    let voices = bus.clone();
    let lease_us = Arc::new(AtomicU64::new(0));
    let gaps = lease_us.clone();
    std::thread::spawn(move || voice(&voices, doing, &gaps));
    let mut microphone = bus.publisher_declared(Audio::TOPICS[0], &Audio::declaration(), "ears")?;
    let mut sequence = 0;
    let mut send = |bytes: &[u8]| {
        let head = Audio {
            sample_rate: 16_000,
            channels: 1,
            sample_format: Audio::S16LE.to_owned(),
            sequence,
        };
        sequence += 1;
        let block = head.block(bytes).map_err(io::Error::other)?;
        microphone.publish_bytes(pai_ipc::monotonic_us(), Audio::ENCODING, &block)
    };
    let bytes = std::fs::read(file)?;
    let sound: Vec<&[u8]> = bytes
        .get(44..)
        .unwrap_or_default()
        .chunks_exact(BLOCK_BYTES)
        .collect();
    let silence = [0; BLOCK_BYTES];
    let mut classes = bus.subscribe_typed(SoundClasses::TOPIC, "count", SoundClasses::TYPE)?;
    let mut sudden = bus.subscribe_typed(SuddenSound::TOPIC, "count", SuddenSound::TYPE)?;
    // With EARS_COUNT_WORLD, the real pai-world on the same bus, and a body whose head turns
    // every other ten seconds.
    let world = std::env::var_os("EARS_COUNT_WORLD");
    let mut state = bus.subscribe("world/state", "count")?;
    let mut body = bus.publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")?;
    let mut looked = String::new();
    let mut program = Command::new(ears)
        .args(["--device", "bus:mic1", "--bus-root"])
        .arg(root.join("bus"))
        .env_remove("PAI_BUS_AUDIO")
        .env("PAI_PRIVACY_CONTROLS", "no-slide")
        .env("PAI_EARS_CLASSES_MODEL", models.join("yamnet.onnx"))
        .env("PAI_EARS_ROOM_SOUNDS_FILE", &yes)
        .stdin(Stdio::null())
        .stderr(std::fs::File::create(out.join(format!("{name}.err")))?)
        .spawn()?;
    // The model is loaded before the file begins.
    let opened = Instant::now();
    loop {
        send(&silence)?;
        if classes.recv(Duration::from_millis(20))?.is_some_and(|m| {
            m.parse::<serde_json::Value>()
                .is_ok_and(|v| v["status"] == "scored")
        }) {
            break;
        }
        if opened.elapsed() > Duration::from_secs(30) {
            let _ = program.kill();
            return Err(io::Error::other("pai-ears scored nothing for 30 s"));
        }
    }
    let mut watching = world
        .map(|program| {
            Command::new(program)
                .arg("--bus-root")
                .arg(root.join("bus"))
                .stdin(Stdio::null())
                .stderr(std::fs::File::create(out.join(format!("{name}.world")))?)
                .spawn()
        })
        .transpose()?;
    let mut lines = io::BufWriter::new(std::fs::File::create(out.join(format!("{name}.jsonl")))?);
    let (mut said, mut unscored) = (0, 0);
    let (began, began_us) = (Instant::now(), pai_ipc::monotonic_us());
    let (mut given, mut latest) = (0, Duration::ZERO);
    // Two seconds past the end, for what is still being scored.
    while given < sound.len() + 100 {
        while given < sound.len() + 100
            && began.elapsed() >= PERIOD * u32::try_from(given).unwrap_or(u32::MAX)
        {
            latest = latest.max(began.elapsed() - PERIOD * u32::try_from(given).unwrap_or(0));
            send(sound.get(given).copied().unwrap_or(&silence))?;
            given += 1;
            if watching.is_some() && given % 4 == 0 {
                let turning = f64::from(u8::from(given / 500 % 2 == 1));
                let joints = JointState {
                    name: ["base_yaw", "head_pitch"].map(str::to_owned).to_vec(),
                    position: vec![0.0; 2],
                    velocity: vec![0.0, turning],
                    effort: Vec::new(),
                    commanded: Vec::new(),
                };
                // Its own clock, as pai-body's is.
                body.publish_json(given as u64, &joints)?;
            }
        }
        for topic in [&mut classes, &mut sudden] {
            while let Some(message) = topic.recv(Duration::ZERO)? {
                let Ok(body) = message.parse::<serde_json::Value>() else {
                    continue;
                };
                said += 1;
                unscored += u64::from(body["status"] == "unavailable");
                let line = serde_json::json!({
                    "topic": message.header.topic,
                    "came_s": began.elapsed().as_secs_f64(),
                    "at_s": (message.header.at_us as f64 - began_us as f64) / 1e6,
                    "body": body,
                });
                writeln!(lines, "{line}")?;
            }
        }
        while let Some(message) = state.recv(Duration::ZERO)? {
            let Ok(view) = message.parse::<serde_json::Value>() else {
                continue;
            };
            let list = &view["heard"]["sudden"];
            let told = list
                .as_array()
                .map(|all| all.iter().map(|one| one["sounded_like"].to_string()));
            let told = told.map_or(String::new(), |all| all.collect::<Vec<_>>().join("|"));
            if told != looked {
                looked = told;
                let line = serde_json::json!({
                    "topic": "world/state",
                    "came_s": began.elapsed().as_secs_f64(),
                    "at_s": (message.header.at_us as f64 - began_us as f64) / 1e6,
                    "body": list,
                });
                writeln!(lines, "{line}")?;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    if let Some(watching) = &mut watching {
        let _ = watching.kill();
        let _ = watching.wait();
    }
    let _ = program.kill();
    let _ = program.wait();
    lines.flush()?;
    Ok(format!(
        "{name}: {said} messages, {unscored} with no score; the latest block {} ms late, the lease at most {} ms after the one before",
        latest.as_millis(),
        lease_us.load(Ordering::Relaxed) / 1000
    ))
}

fn main() -> io::Result<()> {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [ears, models, out, files @ ..] = arguments.as_slice() else {
        return Err(io::Error::other(
            "ears_count PAI_EARS MODELS_DIR OUT_DIR FILE.wav...",
        ));
    };
    std::fs::create_dir_all(out)?;
    let ok = std::thread::scope(|scope| {
        let runs: Vec<_> = files
            .iter()
            .map(|file| scope.spawn(move || count(ears, models, out, file)))
            .collect();
        runs.into_iter().fold(true, |ok, run| match run.join() {
            Ok(Ok(line)) => {
                println!("{line}");
                ok
            }
            Ok(Err(why)) => {
                println!("not counted: {why}");
                false
            }
            Err(_) => false,
        })
    });
    if ok {
        Ok(())
    } else {
        Err(io::Error::other("a file was not counted"))
    }
}
