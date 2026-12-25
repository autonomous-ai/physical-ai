//! Test-only audio wiring for the 50 paired scenes. Loopback endpoints as in
//! answers_aloud (echo/three-in-sim-d). Only the requested programs handle speech.
use pai_bus::Bus;
use pai_msgs::{Audio, NameHeard};
use pai_sim::{listen, mic_feed, speech, units, units::SpawnPart};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    net::SocketAddr,
    path::Path,
    process::Child,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

struct Words(Arc<Mutex<String>>);
impl listen::Recognizer for Words {
    fn words(&self, samples: &[i16]) -> io::Result<String> {
        Ok(if samples.iter().any(|&s| s.unsigned_abs() > 100) {
            self.0.lock().unwrap().clone()
        } else {
            String::new()
        })
    }
}
const TONE: usize = 24_000 / 15;
struct Tone(Arc<Mutex<Vec<String>>>, Vec<i16>);

impl speech::Engine for Tone {
    fn speak(&self, text: &str, out: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        self.0.lock().unwrap().push(text.to_owned());
        thread::sleep(Duration::from_millis(200));
        let tone = |at: usize| if at / 60 % 2 == 0 { 3_000 } else { -3_000 };
        let speech = |at: usize| self.1.get(at % self.1.len().max(1)).copied();
        let samples: Vec<u8> = (0..text.chars().count() * TONE)
            .flat_map(|at| speech(at).unwrap_or_else(|| tone(at)).to_le_bytes())
            .collect();
        samples.chunks(4_800).try_for_each(out)
    }
}
fn private(path: &Path, text: &str) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

pub fn start(
    bin: &Path,
    dir: &Path,
    bus_root: &Path,
    feed: mic_feed::Feed,
) -> io::Result<Vec<(&'static str, Child)>> {
    let bus = Bus::new(bus_root)?;
    units::standing_in("pai-name.service", "root");
    let token = pai_model_standin::fresh_token()?;
    let here = SocketAddr::from(([127, 0, 0, 1], 0));
    let words = Arc::new(Mutex::new(String::new()));
    let hears = listen::bind(here)?;
    let speaks = speech::bind(here)?;
    let (hears_at, speaks_at) = (hears.local_addr()?, speaks.local_addr()?);
    let recognizer = Arc::new(Words(words.clone()));
    let engine = Arc::new(Tone(Default::default(), Vec::new()));
    let one = token.clone();
    private(&dir.join("paired.key"), &token)?;
    thread::spawn(move || listen::serve(hears, one, recognizer));
    thread::spawn(move || speech::serve(speaks, token, engine));
    let config = dir.join("second.json");
    private(&config,&json!({
        "llm_base_url":"https://model.invalid","llm_model":"lamp-mind",
        "llm_credential_file":dir.join("paired.key"),"deepseek_base_url":"https://model.invalid",
        "stt_base_url":format!("http://{hears_at}"),"tts_provider":"openai","tts_base_url":format!("http://{speaks_at}")
    }).to_string())?;
    let mut name = bus.publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")?;
    let mut speaker = bus.subscribe(Audio::PLAY_TOPIC, "pair_out")?;
    let mut frames = fs::File::create(dir.join("frames"))?;
    thread::spawn(move || {
        loop {
            if let Ok(Some(message)) = speaker.recv(Duration::from_millis(100))
                && let Ok((_, bytes)) = Audio::split(&message.payload)
                && bytes.iter().any(|byte| *byte != 0)
            {
                let _ = writeln!(frames, "{} {}", pai_ipc::monotonic_us(), bytes.len());
            }
        }
    });
    let input = dir.join("input");
    thread::spawn(move || -> io::Result<()> {
        let mut last = String::new();
        loop {
            thread::sleep(Duration::from_millis(10));
            let Ok(line) = fs::read_to_string(&input) else {
                continue;
            };
            if line == last {
                continue;
            }
            let data: Value = serde_json::from_str(&line)?;
            last = line;
            let clip = fs::read(data["file"].as_str().unwrap())?;
            *words.lock().unwrap() = data["text"].as_str().unwrap().to_owned();
            let from = Instant::now();
            for (at, block) in clip.chunks_exact(mic_feed::BLOCK_BYTES).enumerate() {
                if at == 40 && data["named"] == true {
                    name.publish_json(
                        pai_ipc::monotonic_us(),
                        &NameHeard {
                            score: 0.97,
                            ago_ms: 500,
                        },
                    )?;
                }
                feed.give(block.to_vec());
                thread::sleep(
                    (from + mic_feed::PERIOD * (at as u32 + 1))
                        .saturating_duration_since(Instant::now()),
                );
            }
        }
    });
    let settings = config.display().to_string();
    let turn = bin.display().to_string();
    let mut children = Vec::new();
    for (part, args) in [
        (
            "pai-sound",
            vec!["--microphone", "bus:mic1", "--speaker", "bus:speaker1"],
        ),
        ("pai-speak", vec!["--config", &settings]),
        (
            "pai-hear",
            vec!["--second-config", &settings, "--turn-end", &turn],
        ),
    ] {
        let child = super::watched_group(bin.join(part))
            .args(args)
            .arg("--bus-root")
            .arg(bus_root)
            .spawn_part()?;
        children.push((part, child));
    }
    Ok(children)
}
