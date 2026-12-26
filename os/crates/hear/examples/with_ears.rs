//! `with_ears PAI_HEAR PAI_EARS YAMNET.onnx OUT_DIR MIC1.raw MIC2.raw FROM_S TO_S`: the real pai-hear and the real
//! pai-ears on one bus, both microphones' sound (16 kHz, one channel, S16LE) given at the speed it was recorded. The
//! gate, the voice's lease and speech to text ("words" to everything) are this program's. There is no yes to room
//! sounds. `OUT_DIR/FROM.jsonl` gets each final line's times in the recording and `person_sure`. Build all with
//! `--features pai-bus/sim-paths`: this program names the two units as pai-sim does.
use futures_util::{SinkExt, StreamExt};
use pai_bus::{Bus, Publisher, sim_units};
use pai_msgs::{
    Audio, ClockStamp, GateSenses, HearingLine, MicrophonePrivacy, MicrophoneSound, Voice,
    VoiceState,
};
use std::{
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tokio_tungstenite::tungstenite::Message as Frame;

const BLOCK: usize = 640;
const PERIOD: Duration = Duration::from_millis(20);

async fn live(socket: TcpStream) {
    let Ok(mut socket) = tokio_tungstenite::accept_async(socket).await else {
        return;
    };
    let (mut samples, mut from) = (0, 0.0);
    while let Some(Ok(frame)) = socket.next().await {
        match frame {
            Frame::Binary(sound) => samples += sound.len() / 2,
            Frame::Text(text) if text.contains("Finalize") => {
                let to = samples as f64 / 16_000.0;
                let result = serde_json::json!({
                    "type": "Results", "is_final": true, "from_finalize": true,
                    "start": from, "duration": to - from,
                    "channel": {"alternatives": [{"transcript": "words"}]},
                });
                from = to;
                // As long as the real one takes, about.
                tokio::time::sleep(Duration::from_millis(300)).await;
                let _ = socket.send(Frame::text(result.to_string())).await;
            }
            _ => {}
        }
    }
}

async fn whole(mut socket: TcpStream) {
    let (mut got, mut piece) = (Vec::new(), [0; 4_096]);
    while let Ok(read @ 1..) = socket.read(&mut piece).await {
        got.extend_from_slice(&piece[..read]);
        let text = String::from_utf8_lossy(&got);
        let all = text.split_once("\r\n\r\n").and_then(|(head, _)| {
            let length = head.split("content-length: ").nth(1)?.lines().next()?;
            Some(head.len() + 4 + length.parse::<usize>().ok()?)
        });
        if all.is_some_and(|all| got.len() >= all) {
            let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"words"}]}]}}"#;
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
            );
            let _ = socket.write_all(answer.as_bytes()).await;
            return;
        }
    }
}

fn give(
    to: &mut Publisher,
    sequence: &mut u64,
    at_us: u64,
    own: Option<bool>,
    bytes: &[u8],
) -> io::Result<()> {
    let audio = Audio {
        sample_rate: 16_000,
        channels: 1,
        sample_format: Audio::S16LE.to_owned(),
        sequence: *sequence,
    };
    *sequence += 1;
    let block = MicrophoneSound { audio, own }.block(bytes)?;
    to.publish_bytes(at_us, Audio::ENCODING, &block)?;
    Ok(())
}

/// The voice's word that the microphone may be open, every 10 ms, and the gate's.
fn permits(bus: &Bus, longest_us: &AtomicU64) -> io::Result<()> {
    let clock_id = pai_bus::kernel_boot_id().ok_or_else(|| io::Error::other("no boot id"))?;
    let lease = MicrophonePrivacy::declaration();
    let mut lease = bus.publisher_declared(MicrophonePrivacy::TOPIC, &lease, "voice")?;
    let mut state =
        bus.publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")?;
    let mut gate = bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")?;
    let mut before_us = pai_bus::monotonic_us();
    for sequence in 1.. {
        let at_us = pai_bus::monotonic_us();
        longest_us.fetch_max(at_us - before_us, Ordering::Relaxed);
        before_us = at_us;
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
        // As with no old voice: the gate alone says that the microphones may be open.
        if std::env::var_os("NO_VOICE").is_none() {
            lease.publish_json(at_us, &said)?;
        }
        if sequence % 50 == 1 {
            let doing = Voice::Resting;
            state.publish_json(
                at_us,
                &VoiceState {
                    state: doing,
                    remark: false,
                },
            )?;
            let open = GateSenses {
                open: true,
                why: None,
            };
            gate.publish_json(at_us, &open)?;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [hear, ears, model, out, mic1, mic2, from, to] = arguments.as_slice() else {
        return Err(io::Error::other(
            "with_ears PAI_HEAR PAI_EARS YAMNET.onnx OUT_DIR MIC1 MIC2 FROM_S TO_S",
        ));
    };
    let seconds = |text: &str| text.parse::<usize>().map_err(io::Error::other);
    let (from, to) = (seconds(from)?, seconds(to)?);
    let part = |file: &str| -> io::Result<Vec<u8>> {
        let bytes = std::fs::read(file)?;
        let end = bytes.len().min(to * 32_000);
        Ok(bytes[(from * 32_000).min(end)..end].to_vec())
    };
    let (mic1, mic2) = (part(mic1)?, part(mic2)?);
    // Whether each 20 ms of mic2 is the lamp's own sound, '1' or '0', as it was recorded. None: never.
    let own = match std::env::var_os("OWN") {
        Some(file) => std::fs::read(file)?,
        None => Vec::new(),
    };
    let out = PathBuf::from(out);
    let root = PathBuf::from(format!("/tmp/we-{}", std::process::id()));
    std::fs::create_dir_all(&root)?;
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
    let runtime = tokio::runtime::Runtime::new()?;
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0"))?;
    let port = listener.local_addr()?.port();
    runtime.spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut first = [0; 4];
                if socket.peek(&mut first).await.is_ok() && &first == b"POST" {
                    whole(socket).await;
                } else {
                    live(socket).await;
                }
            });
        }
    });
    std::fs::write(root.join("key"), "none")?;
    std::fs::write(
        root.join("second.json"),
        serde_json::json!({"llm_base_url": format!("http://127.0.0.1:{port}/v1"), "llm_credential_file": root.join("key")}).to_string(),
    )?;
    let bus_root = root.join("bus");
    std::fs::create_dir(&bus_root)?;
    let bus = Bus::new(&bus_root)?;
    let mut units = sim_units::Table::at(bus_root.join(sim_units::TABLE_FILE))?;
    let me = std::process::id();
    units.standing_in(me, "pai-gate.service", "pai")?;
    units.standing_in(me, "pai-voice.service", "root")?;
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, "call", HearingLine::TYPE)?;
    let audio = Audio::declaration();
    let mut one = bus.publisher_declared("mic1/audio", &audio, "voice")?;
    let mut two = bus.publisher_declared("mic2/audio", &audio, "voice")?;
    let said = |name: &str| std::fs::File::create(out.join(format!("{from}.{name}.err")));
    let mut ears = Command::new(ears)
        .args(["--device", "bus:mic1", "--bus-root"])
        .arg(&bus_root)
        .env("PAI_PRIVACY_CONTROLS", "no-slide")
        .env("PAI_EARS_CLASSES_MODEL", model)
        .stdin(Stdio::null())
        .stderr(said("ears")?)
        .spawn()?;
    units.started(ears.id(), "pai-ears.service", "pai")?;
    let mut hear = Command::new(hear)
        .arg("--bus-root")
        .arg(&bus_root)
        .arg("--second-config")
        .arg(root.join("second.json"))
        .args(["--turn-end", "/nowhere"])
        .stdin(Stdio::null())
        .stderr(said("hear")?)
        .spawn()?;
    units.started(hear.id(), "pai-hear.service", "pai")?;
    let voices = bus.clone();
    let longest_us = Arc::new(AtomicU64::new(0));
    let longest = longest_us.clone();
    std::thread::spawn(move || permits(&voices, &longest));
    std::thread::sleep(Duration::from_secs(4));

    let mut told = std::fs::File::create(out.join(format!("{from}.jsonl")))?;
    let (began, began_us) = (Instant::now(), pai_bus::monotonic_us());
    let (mut sequences, mut given, mut late) = ([0, 0], 0, Duration::ZERO);
    let silence = [0; BLOCK];
    let blocks = mic2.len() / BLOCK;
    // Four seconds past the end, for the last line.
    while given < blocks + 200 {
        let due = PERIOD * u32::try_from(given).unwrap_or(u32::MAX);
        if began.elapsed() >= due {
            late = late.max(began.elapsed() - due);
            let at_us = began_us + given as u64 * 20_000;
            let block = |of: &[u8]| -> Vec<u8> {
                let bytes = of.get(given * BLOCK..(given + 1) * BLOCK);
                bytes.unwrap_or(&silence).to_vec()
            };
            give(&mut one, &mut sequences[0], at_us, None, &block(&mic1))?;
            let own = Some(own.get(from * 50 + given) == Some(&b'1'));
            give(&mut two, &mut sequences[1], at_us, own, &block(&mic2))?;
            given += 1;
        }
        while let Some(message) = lines.recv(Duration::ZERO)? {
            let Ok(line) = message.parse::<HearingLine>() else {
                continue;
            };
            let in_file = |us: u64| (us as i64 - began_us as i64) / 1_000 + from as i64 * 1_000;
            let row = serde_json::json!({
                "final": line.r#final, "line": line.line, "begin_ms": in_file(line.start_us),
                "until_ms": line.until_us.map(in_file), "for_ms": line.sound.as_ref().map(|sound| sound.for_ms),
                "came_ms": in_file(pai_bus::monotonic_us()), "person_sure": line.person_sure,
            });
            writeln!(told, "{row}")?;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    println!(
        "{from}: the latest block {} ms late, the longest between two permissions {} ms (50 ms close the microphones)",
        late.as_millis(),
        longest_us.load(Ordering::Relaxed) / 1_000
    );
    for program in [&mut hear, &mut ears] {
        program.kill()?;
        program.wait()?;
    }
    // What still permits may be writing there.
    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}
