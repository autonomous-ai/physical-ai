//! Brain v3's first loop on the virtual lamp (`--brain`, `docs/brain-v3-mvp.md`, `docs/brain-v3-try.md`): `pai-mind` beside
//! the lamp, and the voice's hand-over pointed at it.
//!
//! - `pai-mind` takes a heard line and answers it. It serves the voice's existing hand-over: `POST /v1/chat/completions`,
//!   streamed, on loopback (the voice's `PAI_SECOND_CHAT=agent` with `PAI_SECOND_AGENT_URL`).
//! - The rest of the loop runs on every virtual lamp, `--brain` or not: the grown `pai-world` (`kit_parts::world_view`),
//!   `pai-posture` (#11807), and, with `--brain`, the choice (`pai-choice`).
//!
//! With the real voice (`--real-voice=second` and the team's relay key) the voice hands each final line to `pai-mind`. With no
//! key, the stand-in voice does the same over the same wire ([`hand_over`]), so `pai-sim hear TEXT DIR` reaches the mind and
//! the answer is spoken on the say socket. A program that is not beside pai-sim is left out with one line; the lamp runs on.
use pai_bus::Bus;
use pai_msgs::{LineBy, LineSource, SaidLine, Speech};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The switch that starts the Brain v3 programs beside the lamp.
pub const FLAG: &str = "--brain";
/// The voice's chat route that hands a final line to a local agent (pai-voice's `PAI_SECOND_CHAT`).
pub const CHAT_ENVIRONMENT: &str = "PAI_SECOND_CHAT";
/// The local agent's address the voice posts to (pai-voice's `PAI_SECOND_AGENT_URL`, loopback `/v1` only).
pub const AGENT_URL_ENVIRONMENT: &str = "PAI_SECOND_AGENT_URL";
pub const MIND_PROGRAM: &str = "pai-mind";
/// The parts that run on a scene's clock when they are given it (`--clock-file FILE --boot-id ID`), as the acceptance's step 1
/// asks (`docs/brain-v3-acceptance.md`, "How a scene is run"). A part joins this list in the same change that gives it the flag;
/// one not in it is never handed a flag it would refuse. A test reads each one's source for the flag. `pai-body` takes it for its
/// `robot/outcome` alone: its door, claims, pose and joints stay on the host's clock. `pai-memory` (with `--full`) takes it for
/// its watcher and `memory/ahead`: its store, its services and `memory/forgot` stay on the host's clock.
pub const SCENE_CLOCK_PARTS: &[&str] = &[
    "pai-world",
    "pai-posture",
    "pai-attention",
    "pai-mood",
    "pai-gate",
    "pai-mind",
    "pai-choice",
    "pai-body",
    "pai-memory",
];
/// `pai-skills` on a scene's clock: its own pair of flags, since its `--boot-id` names the boot a light's claim is on, which
/// stays the host's (`docs/skills.md`, "On a scene's clock").
pub const SKILLS_PROGRAM: &str = "pai-skills";
/// Feelings and needs (`mood/state`, its needs, and the lamp's own impulses on `mood/impulses`).
pub const MOOD_PROGRAM: &str = "pai-mood";
/// The voice's setting that names its second route's settings file, which the mind reads for its model (`--second-config`).
pub const VOICE_SECOND_CONFIG: &str = "PAI_VOICE_SECOND_CONFIG";
/// The scripted model the mind is given with no voice key, unless `--mind-script FILE` names another.
const DEFAULT_SCRIPT: &str = include_str!("../../model-standin/scripts/desk.json");
/// How long the stand-in voice waits for the mind's whole answer (the design's "never past three" is the first word's bound;
/// this one only stops a stuck mind from holding the hand-over).
const ANSWER_WAIT: Duration = Duration::from_secs(20);

/// Whether `--brain` was given.
pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|arg| arg == FLAG)
}

/// The mind's address as `--mind-listen ADDR` gives it, or None. Only a loopback address with a port is taken, as the voice takes
/// only a loopback agent.
pub fn mind_address(args: &[String]) -> Result<Option<SocketAddr>, String> {
    let given = args
        .iter()
        .position(|arg| arg == "--mind-listen")
        .map(|at| {
            args.get(at + 1)
                .cloned()
                .ok_or_else(|| "--mind-listen needs an address, 127.0.0.1:PORT".to_owned())
        })
        .transpose()?;
    let Some(text) = given else {
        return Ok(None);
    };
    let address: SocketAddr = text
        .parse()
        .map_err(|_| format!("--mind-listen {text}: expected 127.0.0.1:PORT or [::1]:PORT"))?;
    if !address.ip().is_loopback() || address.port() == 0 {
        return Err(format!(
            "--mind-listen {text}: the mind listens on this computer's loopback only, with a port"
        ));
    }
    Ok(Some(address))
}

/// The address this lamp's mind will listen on, known free now: the one `--mind-listen` gave, if nothing holds it, or else a free
/// loopback port the system picks. Never a fixed port, so a second `--brain` lamp on one computer never hands its lines to the
/// first one's mind (and through it, to the first one's world). A given address that is taken is an error: the lamp then starts
/// no mind and no hand-over, rather than talk to whoever holds it.
pub fn claim(given: Option<SocketAddr>) -> io::Result<SocketAddr> {
    let wanted = given.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 0)));
    let probe = std::net::TcpListener::bind(wanted).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("{wanted} is not free for the mind ({error})"),
        )
    })?;
    probe.local_addr()
}

/// The scene's clock this lamp's Brain v3 parts run on: `DIR/scene-clock`, when `pai-sim scene-clock DIR` made it before the lamp
/// started (the acceptance's step 0). None: they run on real time, as on a lamp.
pub fn scene_clock(dir: &Path) -> Option<PathBuf> {
    let path = crate::scene::clock_path(dir);
    path.is_file().then_some(path)
}

/// `pai-skills`' arguments on the scene's clock: `--clock-file CLOCK --clock-boot-id pai-sim-scene`, its claim's `--boot-id`
/// left as it is; with no clock, nothing added.
pub fn skills_on_scene_clock(args: &mut Vec<String>, clock: Option<&Path>) {
    if let Some(clock) = clock
        && !args.iter().any(|arg| arg == "--clock-file")
    {
        args.extend(words(&[
            "--clock-file",
            &clock.display().to_string(),
            "--clock-boot-id",
            crate::scene::BOOT_ID,
        ]));
    }
}

/// A part's arguments on the scene's clock: `--clock-file CLOCK --boot-id pai-sim-scene` added for a part that takes them
/// ([`SCENE_CLOCK_PARTS`]), with a clock; anything else is left as it is.
pub fn on_scene_clock(name: &str, args: &mut Vec<String>, clock: Option<&Path>) {
    if let Some(clock) = clock
        && SCENE_CLOCK_PARTS.contains(&name)
        && !args.iter().any(|arg| arg == "--clock-file")
    {
        args.extend(words(&[
            "--clock-file",
            &clock.display().to_string(),
            "--boot-id",
            crate::scene::BOOT_ID,
        ]));
    }
}

/// The address the voice is told: `http://127.0.0.1:PORT/v1` (or `[::1]`), the one form pai-voice's agent route accepts.
pub fn agent_url(address: SocketAddr) -> String {
    format!("http://{address}/v1")
}

/// The voice's settings for the hand-over to the mind, over its route's own chat: the line goes to `pai-mind`, and speech to
/// text and text to speech stay the route's.
pub fn voice_environment(address: SocketAddr) -> Vec<(String, String)> {
    vec![
        (CHAT_ENVIRONMENT.to_owned(), "agent".to_owned()),
        (AGENT_URL_ENVIRONMENT.to_owned(), agent_url(address)),
    ]
}

/// The voice's prepared settings with the hand-over put in place of its chat route (one value each).
pub fn hand_voice_to_mind(set: &mut Vec<(String, String)>, address: SocketAddr) {
    set.retain(|(name, _)| name != CHAT_ENVIRONMENT && name != AGENT_URL_ENVIRONMENT);
    set.extend(voice_environment(address));
}

/// One program to start beside the lamp.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// `pai-mind` on the lamp's bus, listening on `mind`, its model from `second_config` (the second route's settings file), as
/// its product unit starts it, when its binary is in `bin`; else nothing and the line that says so.
pub fn parts(
    bin: &Path,
    bus_root: &Path,
    mind: SocketAddr,
    second_config: &Path,
) -> (Vec<Part>, Vec<String>) {
    let program = bin.join(MIND_PROGRAM);
    if !program.is_file() {
        return (
            Vec::new(),
            vec![format!(
                "no {MIND_PROGRAM} beside pai-sim: a heard line is answered as before, not by the new mind"
            )],
        );
    }
    let args = words(&[
        "--bus-root",
        &bus_root.display().to_string(),
        "--listen",
        &mind.to_string(),
        "--second-config",
        &second_config.display().to_string(),
        // The hand-over here is a caller in no service, which the mind refuses on a computer systemd runs. A Mac and the
        // container take it without this.
        "--login-callers",
    ]);
    (
        vec![Part {
            name: MIND_PROGRAM,
            program,
            args,
        }],
        Vec::new(),
    )
}

/// `pai-mood` on the lamp's bus, as its product unit starts it (`serve --zone system --bus-root`), with the sim's clock id
/// (off Linux there is no boot id for it to read, and its stamps must be the ones the stand-ins use), when its binary is in
/// `bin`; else the line that says the lamp runs without it.
pub fn mood(bin: &Path, bus_root: &Path, clock_id: &str) -> Result<Part, String> {
    let program = bin.join(MOOD_PROGRAM);
    if !program.is_file() {
        return Err(format!(
            "no {MOOD_PROGRAM} beside pai-sim: no feelings or needs, and the lamp starts nothing of its own for company"
        ));
    }
    Ok(Part {
        name: MOOD_PROGRAM,
        program,
        args: words(&[
            "serve",
            "--zone",
            "system",
            "--bus-root",
            &bus_root.display().to_string(),
            "--clock-id",
            clock_id,
        ]),
    })
}

/// The mind's model: the settings file it is given, and the scripted stand-in behind it when there is one (kept running while
/// this is held).
pub struct Model {
    pub second_config: PathBuf,
    pub told: String,
    _standin: Option<pai_model_standin::Standin>,
}

/// The mind's model. With a real voice, the voice's own second-route settings (`voice_second_config`: the relay's chat and the
/// voice's private copy of the key), so the mind asks what the voice would have asked. With none, the scripted model on a free
/// loopback port (`script`, else the stand-in's desk script), with its token in `DIR/brain/model.token` (0600), every request
/// in `DIR/brain/model.asked.jsonl`, and a settings file for it in `DIR/brain/second.json`.
pub fn model(
    dir: &Path,
    voice_second_config: Option<&Path>,
    script: Option<&Path>,
    clock: Option<&Path>,
) -> io::Result<Model> {
    if let Some(path) = voice_second_config {
        return Ok(Model {
            second_config: path.to_owned(),
            told: "the voice's own fast model, on the team's relay key".to_owned(),
            _standin: None,
        });
    }
    let script = match script {
        Some(path) => pai_model_standin::Script::read(path),
        None => pai_model_standin::Script::parse(DEFAULT_SCRIPT),
    }
    .map_err(io::Error::other)?;
    let folder = dir.join("brain");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    let token = pai_model_standin::fresh_token()?;
    let token_file = write_private(&folder.join("model.token"), &token)?;
    let record = folder.join("model.asked.jsonl");
    let _ = std::fs::remove_file(&record);
    let turns = script.turns.len();
    let standin = pai_model_standin::Standin::start_at(
        script,
        SocketAddr::from(([127, 0, 0, 1], 0)),
        token,
        Some(record.clone()),
    )?;
    // On a scene's clock, the script's waits are the scene's time, as the rig's recording stamps it.
    if let Some(clock) = clock {
        standin.follow_clock(clock.to_owned())?;
    }
    let settings = json!({
        "llm_base_url": standin.base_url(),
        "llm_model": "lamp-mind",
        "llm_credential_file": token_file,
    });
    let second_config = write_private(&folder.join("second.json"), &settings.to_string())?;
    Ok(Model {
        second_config,
        told: format!(
            "the scripted model ({turns} turns) on {}, its requests in {}",
            standin.base_url(),
            record.display()
        ),
        _standin: Some(standin),
    })
}

/// The voice's second-route settings file, from its prepared settings.
pub fn voice_second_config(set: &[(String, String)]) -> Option<PathBuf> {
    set.iter()
        .find(|(name, _)| name == VOICE_SECOND_CONFIG)
        .map(|(_, value)| PathBuf::from(value))
}

/// `--mind-script FILE`: the scripted model's script for a lamp with no voice key.
pub fn script(args: &[String]) -> Option<PathBuf> {
    args.iter()
        .position(|arg| arg == "--mind-script")
        .and_then(|at| args.get(at + 1))
        .map(PathBuf::from)
}

/// Writes `text` to `path`, readable by its owner only (0600), replacing what was there.
fn write_private(path: &Path, text: &str) -> io::Result<PathBuf> {
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::remove_file(path);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    Ok(path.to_owned())
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}

/// The stand-in voice's hand-over, for a lamp with no voice key: each finished line heard on `voice/heard` (`pai-sim hear TEXT
/// DIR`, the page's phrase, a scene's `say` when `bus` is on the scene's clock) goes to the mind as the real voice sends it, and the
/// mind's answer is said on the lamp's say socket, which the stand-in voice speaks. As the real voice does around a reply, the
/// answer's words are told on `voice/said` with a request number as they begin, and the reply on `voice/line` (`source: reply`,
/// that request, `cut` when it was not spoken to its end) once it is said: `pai-world` ends the voice's act from those. One line at
/// a time, in order. Runs until the bus goes.
pub fn hand_over(bus: &Bus, mind: SocketAddr, say_socket: &Path) -> io::Result<()> {
    let mut heard = bus.subscribe_typed(Speech::TOPICS[0], "sim_mind_hand_over", Speech::TYPE)?;
    let mut said = bus.publisher_declared(Speech::TOPICS[1], &Speech::declaration(), "voice")?;
    let mut lines = bus.publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")?;
    // Their `at_us` is the bus's own monotonic time (the scene's, on a scene's clock), so the header says whose clock it is.
    said.stamp_monotonic_clock();
    lines.stamp_monotonic_clock();
    let mut request: u64 = 0;
    loop {
        let Some(message) = heard.recv(Duration::from_secs(1))? else {
            continue;
        };
        let Ok(line) = message.parse::<Speech>() else {
            continue;
        };
        if !line.finished || line.text.trim().is_empty() {
            continue;
        }
        let asked = Instant::now();
        match ask_mind(mind, line.text.trim()) {
            Ok(answer) if answer.words.trim().is_empty() => {
                eprintln!(
                    "pai-sim: the mind answered with no words in {} ms (first piece at {} ms)",
                    asked.elapsed().as_millis(),
                    answer.first_ms.unwrap_or(0)
                );
            }
            Ok(answer) => {
                eprintln!(
                    "pai-sim: the mind answered {} characters, its first piece at {} ms, whole at {} ms",
                    answer.words.chars().count(),
                    answer.first_ms.unwrap_or(0),
                    asked.elapsed().as_millis()
                );
                request += 1;
                let words = answer.words.trim();
                let begun = Speech {
                    text: words.to_owned(),
                    finished: true,
                    locale: None,
                    request: Some(request),
                };
                // Told on `voice/said` as the words begin, as the real voice tells them.
                let on_begun = || {
                    let _ = said.publish_json(bus.now().monotonic_us, &begun);
                };
                let spoken = match say(say_socket, words, on_begun) {
                    Ok(outcome) => outcome == "spoken",
                    Err(error) => {
                        eprintln!("pai-sim: the mind's answer was not said ({error})");
                        false
                    }
                };
                let _ = lines
                    .publish_json(bus.now().monotonic_us, &reply_line(words, request, !spoken));
            }
            Err(error) => eprintln!("pai-sim: the mind did not answer ({error})"),
        }
    }
}

/// The reply as the real voice tells it on `voice/line` once it went out (`bus_out.rs`): the lamp's, `source: reply`, its
/// request, and `cut` when it was not spoken to its end.
pub fn reply_line(words: &str, request: u64, cut: bool) -> SaidLine {
    SaidLine {
        text: words.to_owned(),
        by: LineBy::Lamp,
        source: LineSource::Reply,
        app: None,
        request: Some(request),
        cut,
        scope: None,
        ask: None,
    }
}

/// The mind's answer: its words, and when its first piece came.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub words: String,
    pub first_ms: Option<u128>,
}

/// One line to the mind, as the voice's agent route sends it (`model` `lamp-mind`, streamed, the line as the one user message),
/// and its answer's words gathered from the stream.
pub fn ask_mind(mind: SocketAddr, words: &str) -> io::Result<Answer> {
    let body = json!({
        "model": "lamp-mind",
        "stream": true,
        "messages": [{"role": "user", "content": words}],
    })
    .to_string();
    let started = Instant::now();
    let mut stream = TcpStream::connect_timeout(&mind, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(ANSWER_WAIT))?;
    write!(
        stream,
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {mind}\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    let mut reader = BufReader::new(stream);
    let mut status = String::new();
    reader.read_line(&mut status)?;
    let code = status.split_whitespace().nth(1).unwrap_or("");
    if code != "200" {
        return Err(io::Error::other(format!("the mind said HTTP {code}")));
    }
    let mut chunked = false;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            return Err(io::Error::other("the mind closed before its answer"));
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("transfer-encoding")
            && value.trim().eq_ignore_ascii_case("chunked")
        {
            chunked = true;
        }
    }
    let mut answer = Answer::default();
    let mut events = Events::default();
    let mut piece = |bytes: &[u8], answer: &mut Answer| -> bool {
        for text in events.feed(bytes) {
            if text.is_none() {
                return true;
            }
            if let Some(text) = text
                && !text.is_empty()
            {
                answer.first_ms.get_or_insert(started.elapsed().as_millis());
                answer.words.push_str(&text);
            }
        }
        false
    };
    if chunked {
        loop {
            let mut size = String::new();
            if reader.read_line(&mut size)? == 0 {
                break;
            }
            let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or(""), 16)
                .map_err(|_| io::Error::other("the mind's stream has a bad chunk"))?;
            if size == 0 {
                break;
            }
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes)?;
            let mut end = [0; 2];
            reader.read_exact(&mut end)?;
            if piece(&bytes, &mut answer) {
                break;
            }
        }
    } else {
        let mut bytes = [0; 4096];
        loop {
            let read = reader.read(&mut bytes)?;
            if read == 0 || piece(&bytes[..read], &mut answer) {
                break;
            }
        }
    }
    Ok(answer)
}

/// Server-sent events, fed in pieces of any size: each complete `data:` line gives its text (`choices[0].delta.content`, or a
/// whole answer's `message.content`), and `[DONE]` gives `None`.
#[derive(Default)]
struct Events {
    partial: Vec<u8>,
}

impl Events {
    fn feed(&mut self, bytes: &[u8]) -> Vec<Option<String>> {
        self.partial.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim_end().strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                out.push(None);
                break;
            }
            let Ok(value) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            let choice = &value["choices"][0];
            let text = choice["delta"]["content"]
                .as_str()
                .or_else(|| choice["message"]["content"].as_str())
                .unwrap_or("");
            out.push(Some(text.to_owned()));
        }
        out
    }
}

/// Says `text` on the lamp's say socket, as a skill asks the voice, and waits for its outcome (`spoken`, `dropped` ...): the
/// voice answers `{"event":"begun"}` as the sound begins (`on_begun` is called then, once) and `{"outcome":...}` at its end.
fn say(socket: &Path, text: &str, mut on_begun: impl FnMut()) -> io::Result<String> {
    let mut stream = UnixStream::connect(socket)?;
    writeln!(stream, "{}", json!({"text": text, "skill": "mind"}))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut begun = false;
    for line in BufReader::new(stream).lines() {
        let said: Value = serde_json::from_str(line?.trim()).unwrap_or(Value::Null);
        if said["event"] == "begun" && !begun {
            begun = true;
            on_begun();
        }
        if let Some(outcome) = said["outcome"].as_str() {
            return Ok(outcome.to_owned());
        }
    }
    Err(io::Error::other(
        "the voice closed before the line's outcome",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn args(list: &[&str]) -> Vec<String> {
        words(list)
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pai-sim-brain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_mind_listens_on_loopback_only_and_the_voice_is_told_its_v1_address() {
        assert_eq!(mind_address(&args(&[])).unwrap(), None);
        let given = mind_address(&args(&["--mind-listen", "127.0.0.1:9100"]))
            .unwrap()
            .unwrap();
        assert_eq!(agent_url(given), "http://127.0.0.1:9100/v1");
        assert_eq!(
            agent_url(
                mind_address(&args(&["--mind-listen", "[::1]:9100"]))
                    .unwrap()
                    .unwrap()
            ),
            "http://[::1]:9100/v1"
        );
        for refused in [
            "0.0.0.0:9100",
            "192.168.1.2:9100",
            "127.0.0.1:0",
            "localhost:9100",
        ] {
            assert!(
                mind_address(&args(&["--mind-listen", refused])).is_err(),
                "{refused}"
            );
        }
        assert!(mind_address(&args(&["--mind-listen"])).is_err());
    }

    /// Two lamps on one computer: the second never gets the first one's mind. With no `--mind-listen` each takes a free port of its
    /// own; a given port that something holds is refused, so no hand-over is pointed at whoever holds it.
    #[test]
    fn a_taken_port_is_never_handed_lines_and_each_lamp_gets_its_own() {
        let first = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let held = first.local_addr().unwrap();
        let error = claim(Some(held)).unwrap_err();
        assert!(
            error.to_string().contains("not free for the mind"),
            "{error}"
        );
        let mine = claim(None).unwrap();
        assert!(mine.ip().is_loopback() && mine.port() != 0);
        assert_ne!(mine, held);
        // Free when claimed: the mind can bind it.
        drop(std::net::TcpListener::bind(mine).unwrap());
        let other = claim(None).unwrap();
        assert_ne!(other.port(), held.port());
        // A given port that is free is the one used.
        let free = claim(None).unwrap();
        assert_eq!(claim(Some(free)).unwrap(), free);
    }

    /// On a scene's clock, only the parts that take the clock are given it, once each; with no clock, nothing changes.
    #[test]
    fn the_scene_clock_goes_only_to_the_parts_that_take_it() {
        let clock = Path::new("/l/scene-clock");
        let mut world = words(&["--zone", "system", "--bus-root", "/b"]);
        on_scene_clock("pai-world", &mut world, Some(clock));
        on_scene_clock("pai-world", &mut world, Some(clock));
        assert_eq!(
            world,
            [
                "--zone",
                "system",
                "--bus-root",
                "/b",
                "--clock-file",
                "/l/scene-clock",
                "--boot-id",
                "pai-sim-scene"
            ]
        );
        // `--full`'s pai-memory: its watcher and `memory/ahead` follow the scene (`one-clock`).
        let mut memory = words(&["--bus-root", "/b"]);
        on_scene_clock("pai-memory", &mut memory, Some(clock));
        assert_eq!(
            memory,
            [
                "--bus-root",
                "/b",
                "--clock-file",
                "/l/scene-clock",
                "--boot-id",
                "pai-sim-scene"
            ]
        );
        for refusing in ["pai-expression", "pai-learn"] {
            let mut args = words(&["--bus-root", "/b"]);
            on_scene_clock(refusing, &mut args, Some(clock));
            assert_eq!(args, ["--bus-root", "/b"], "{refusing} takes no clock yet");
        }
        let mut real_time = words(&["--bus-root", "/b"]);
        on_scene_clock("pai-world", &mut real_time, None);
        assert_eq!(real_time, ["--bus-root", "/b"]);
    }

    /// `pai-skills` takes its own pair on a scene's clock, its claim's `--boot-id` untouched, and its source takes them.
    #[test]
    fn pai_skills_takes_the_scene_clock_by_its_own_flags() {
        let clock = Path::new("/l/scene-clock");
        let mut args = words(&["--boot-id", "host-boot"]);
        skills_on_scene_clock(&mut args, Some(clock));
        assert_eq!(
            args,
            [
                "--boot-id",
                "host-boot",
                "--clock-file",
                "/l/scene-clock",
                "--clock-boot-id",
                "pai-sim-scene"
            ]
        );
        skills_on_scene_clock(&mut args, Some(clock));
        assert_eq!(args.len(), 6, "given once");
        let mut real_time = words(&["--boot-id", "host-boot"]);
        skills_on_scene_clock(&mut real_time, None);
        assert_eq!(real_time, ["--boot-id", "host-boot"]);
        let source = include_str!("../../skills/src/main.rs");
        assert!(source.contains("\"--clock-file\"") && source.contains("\"--clock-boot-id\""));
        assert!(
            !SCENE_CLOCK_PARTS.contains(&SKILLS_PROGRAM),
            "its --boot-id is the claim's"
        );
    }

    /// Every part listed as taking the scene's clock takes both flags in its own source: a part is listed in the change that
    /// gives it the flag, never before.
    #[test]
    fn each_part_on_the_scene_clock_takes_the_flags_in_its_own_source() {
        let sources = [
            ("pai-world", include_str!("../../world/src/main.rs")),
            ("pai-posture", include_str!("../../posture/src/main.rs")),
            ("pai-attention", include_str!("../../attention/src/main.rs")),
            ("pai-mood", include_str!("../../mood/src/main.rs")),
            ("pai-gate", include_str!("../../gate/src/main.rs")),
            ("pai-mind", include_str!("../../mind/src/main.rs")),
            ("pai-choice", include_str!("../../choice/src/main.rs")),
            ("pai-body", include_str!("../../body/src/bin/pai-body.rs")),
            ("pai-memory", include_str!("../../memory/src/main.rs")),
        ];
        // In any order: each part's change adds its own line to both.
        let mut checked = sources.map(|(name, _)| name);
        checked.sort_unstable();
        let mut listed = SCENE_CLOCK_PARTS.to_vec();
        listed.sort_unstable();
        assert_eq!(
            checked.as_slice(),
            listed,
            "a part was listed without its source checked here"
        );
        for (name, source) in sources {
            assert!(
                source.contains("\"--clock-file\"") && source.contains("\"--boot-id\""),
                "{name} no longer takes --clock-file and --boot-id"
            );
        }
    }

    /// The hand-over on a scene's clock: it takes a line said on that clock, asks the mind as the voice does, says the answer, and
    /// tells it as the real voice does: `voice/said` with a request as it begins, then the reply on `voice/line` with the same
    /// request, not cut, each stamped on the scene's clock.
    #[test]
    fn on_a_scene_clock_the_hand_over_tells_the_reply_as_the_voice_does() {
        let dir = crate::test_root().join(format!("lsh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let clock = crate::scene::make_clock(&dir).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let say = dir.join("say.sock");
        let listener = std::os::unix::net::UnixListener::bind(&say).unwrap();
        let sayer = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut asked = String::new();
            BufReader::new(stream.try_clone().unwrap())
                .read_line(&mut asked)
                .unwrap();
            let mut stream = stream;
            writeln!(stream, "{}", json!({"event": "begun", "at_us": 1, "id": 1})).unwrap();
            std::thread::sleep(Duration::from_millis(200));
            writeln!(stream, "{}", json!({"outcome": "spoken"})).unwrap();
            asked
        });
        let (mind, asked_of_mind) = mind_once(false);
        let mut said = bus
            .subscribe_typed(Speech::TOPICS[1], "test_said", Speech::TYPE)
            .unwrap();
        let mut lines = bus
            .subscribe_typed(SaidLine::TOPIC, "test_line", SaidLine::TYPE)
            .unwrap();
        {
            let (bus, say) = (bus.clone(), say.clone());
            std::thread::spawn(move || hand_over(&bus, mind, &say));
        }
        let mut heard = bus
            .publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")
            .unwrap();
        let line = Speech {
            text: "Hey Lamp, are you standing?".into(),
            finished: true,
            locale: None,
            request: None,
        };
        // The subscriber may come a moment after the hand-over starts: the line is said until it is taken.
        let mut begun = None;
        for _ in 0..40 {
            heard.publish_json(bus.now().monotonic_us, &line).unwrap();
            if let Some(message) = said.recv(Duration::from_millis(250)).unwrap() {
                begun = Some(message);
                break;
            }
        }
        let begun = begun.expect("voice/said");
        assert_eq!(begun.header.clock.as_deref(), Some(crate::scene::BOOT_ID));
        let begun: Speech = begun.parse().unwrap();
        assert_eq!(begun.text, "I'm folded.");
        assert_eq!(begun.request, Some(1));
        let reply = lines
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("voice/line");
        assert_eq!(reply.header.clock.as_deref(), Some(crate::scene::BOOT_ID));
        let reply: SaidLine = reply.parse().unwrap();
        assert_eq!(reply.source, LineSource::Reply);
        assert_eq!(reply.request, Some(1));
        assert!(!reply.cut);
        assert!(asked_of_mind.join().unwrap().contains("are you standing?"));
        let asked: Value = serde_json::from_str(sayer.join().unwrap().trim()).unwrap();
        assert_eq!(asked["text"], "I'm folded.");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_voices_chat_route_is_replaced_by_the_hand_over_once() {
        let mut set = vec![
            ("PAI_VOICE_ROUTE".to_owned(), "second".to_owned()),
            (CHAT_ENVIRONMENT.to_owned(), "deepseek".to_owned()),
        ];
        let address: SocketAddr = "127.0.0.1:18454".parse().unwrap();
        hand_voice_to_mind(&mut set, address);
        hand_voice_to_mind(&mut set, address);
        let chat: Vec<_> = set.iter().filter(|(n, _)| n == CHAT_ENVIRONMENT).collect();
        assert_eq!(chat, [&(CHAT_ENVIRONMENT.to_owned(), "agent".to_owned())]);
        let url: Vec<_> = set
            .iter()
            .filter(|(n, _)| n == AGENT_URL_ENVIRONMENT)
            .collect();
        assert_eq!(url.len(), 1);
        assert_eq!(url[0].1, "http://127.0.0.1:18454/v1");
        assert!(
            set.iter()
                .any(|(n, v)| n == "PAI_VOICE_ROUTE" && v == "second")
        );
    }

    #[test]
    fn the_mind_starts_as_its_unit_does_only_when_its_binary_is_there() {
        let dir = folder("parts");
        let address: SocketAddr = "127.0.0.1:18454".parse().unwrap();
        let config = dir.join("second.json");
        let (parts, missing) = parts(&dir, &dir.join("bus"), address, &config);
        assert!(parts.is_empty());
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("no pai-mind beside pai-sim"));
        std::fs::write(dir.join(MIND_PROGRAM), "#!/bin/sh\n").unwrap();
        let (parts, missing) = super::parts(&dir, &dir.join("bus"), address, &config);
        assert!(missing.is_empty());
        let bus = dir.join("bus").display().to_string();
        let config = config.display().to_string();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].name, MIND_PROGRAM);
        assert_eq!(
            parts[0].args,
            [
                "--bus-root",
                bus.as_str(),
                "--listen",
                "127.0.0.1:18454",
                "--second-config",
                config.as_str(),
                "--login-callers"
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The mood starts as its product unit starts it, plus the sim's clock id, and only when its binary is there. A switch
    /// the unit gains has to be given to the part here too.
    #[test]
    fn the_mood_starts_as_its_unit_does_with_the_sims_clock() {
        let dir = folder("mood");
        let missing = mood(&dir, &dir.join("bus"), "sim-clock").unwrap_err();
        assert!(missing.contains("no pai-mood beside pai-sim"), "{missing}");
        std::fs::write(dir.join(MOOD_PROGRAM), "#!/bin/sh\n").unwrap();
        let part = mood(&dir, &dir.join("bus"), "sim-clock").unwrap();
        let bus = dir.join("bus").display().to_string();
        assert_eq!(
            part.args,
            [
                "serve",
                "--zone",
                "system",
                "--bus-root",
                bus.as_str(),
                "--clock-id",
                "sim-clock"
            ]
        );
        let unit = include_str!("../../../deploy/product/pai-mood.service");
        let start = unit
            .lines()
            .find_map(|line| line.strip_prefix("ExecStart="))
            .unwrap();
        assert!(
            start.ends_with("pai-mood serve --zone system --bus-root /run/pai-bus"),
            "the unit starts pai-mood otherwise now: {start}"
        );
        assert!(
            !unit
                .lines()
                .any(|line| line.starts_with("Environment=PAI_")),
            "pai-mood's unit has a switch now: give it to the part"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn with_a_real_voice_the_mind_reads_the_voices_own_settings() {
        let set = vec![
            ("PAI_VOICE_ROUTE".to_owned(), "second".to_owned()),
            (VOICE_SECOND_CONFIG.to_owned(), "/k/second.json".to_owned()),
        ];
        let path = voice_second_config(&set).unwrap();
        let dir = folder("voice-model");
        let model = model(&dir, Some(&path), None, None).unwrap();
        assert_eq!(model.second_config, Path::new("/k/second.json"));
        assert!(!dir.join("brain").exists(), "no stand-in, no files");
        assert!(voice_second_config(&set[..1]).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn with_no_key_the_mind_is_given_the_scripted_model_on_loopback_and_its_token_privately() {
        let dir = folder("scripted-model");
        let model = model(&dir, None, None, None).unwrap();
        assert_eq!(model.second_config, dir.join("brain/second.json"));
        let settings: Value =
            serde_json::from_slice(&std::fs::read(&model.second_config).unwrap()).unwrap();
        let base = settings["llm_base_url"].as_str().unwrap();
        assert!(
            base.starts_with("http://127.0.0.1:") && base.ends_with("/v1"),
            "{base}"
        );
        assert_eq!(settings["llm_model"], "lamp-mind");
        let token = settings["llm_credential_file"].as_str().unwrap();
        assert_eq!(Path::new(token), dir.join("brain/model.token"));
        for file in ["brain/second.json", "brain/model.token"] {
            let mode = std::os::unix::fs::PermissionsExt::mode(
                &std::fs::metadata(dir.join(file)).unwrap().permissions(),
            );
            assert_eq!(mode & 0o777, 0o600, "{file}");
        }
        let folder_mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(dir.join("brain")).unwrap().permissions(),
        );
        assert_eq!(folder_mode & 0o777, 0o700);
        // The stand-in answers on that address, to that token, as the mind will ask it.
        let address: SocketAddr = base
            .trim_start_matches("http://")
            .trim_end_matches("/v1")
            .parse()
            .unwrap();
        let key = std::fs::read_to_string(dir.join("brain/model.token")).unwrap();
        let body = json!({"model": "lamp-mind", "stream": false, "messages": [{"role": "user", "content": "hello"}]}).to_string();
        let mut stream = TcpStream::connect(address).unwrap();
        write!(
            stream,
            "POST /v1/chat/completions HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {key}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert!(
            std::fs::read_to_string(dir.join("brain/model.asked.jsonl"))
                .unwrap()
                .contains("hello")
        );
        drop(model);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Acceptance scene 4's model: every turn is silent, so the mind never answers the moment.
    #[test]
    fn the_stalled_scenes_script_never_answers() {
        let script = pai_model_standin::Script::read(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("scenes/reminder-stalled.model.json"),
        )
        .unwrap();
        assert!(!script.turns.is_empty());
        assert!(script.turns.iter().all(|turn| turn.silent && turn.again));
    }

    #[test]
    fn a_script_of_ones_own_is_taken_by_name() {
        assert_eq!(
            script(&args(&["--brain", "--mind-script", "/s.json"])),
            Some(PathBuf::from("/s.json"))
        );
        assert_eq!(script(&args(&["--brain"])), None);
    }

    #[test]
    fn a_streamed_answer_is_gathered_across_pieces_of_any_size_until_done() {
        let stream = concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Yes, I'm \"}}]}\n\n",
            ": a comment\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"standing.\"}}]}\n\n",
            "data: [DONE]\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"after\"}}]}\n\n",
        );
        for size in [1, 7, stream.len()] {
            let mut events = Events::default();
            let mut words = String::new();
            let mut done = false;
            'feed: for piece in stream.as_bytes().chunks(size) {
                for text in events.feed(piece) {
                    match text {
                        Some(text) => words.push_str(&text),
                        None => {
                            done = true;
                            break 'feed;
                        }
                    }
                }
            }
            assert!(done, "size {size}");
            assert_eq!(words, "Yes, I'm standing.", "size {size}");
        }
    }

    /// A stand-in mind on loopback: it answers a streamed request, chunked or not, and keeps the request it took.
    fn mind_once(chunked: bool) -> (SocketAddr, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                request.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            request.push_str(&String::from_utf8(body).unwrap());
            let events = [
                "data: {\"choices\":[{\"delta\":{\"content\":\"I'm \"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"folded.\"}}]}\n\n",
                "data: [DONE]\n\n",
            ];
            let mut stream = stream;
            if chunked {
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
                for event in events {
                    write!(stream, "{:x}\r\n{event}\r\n", event.len()).unwrap();
                }
                write!(stream, "0\r\n\r\n").unwrap();
            } else {
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n{}",
                    events.concat()
                )
                .unwrap();
            }
            request
        });
        (address, handle)
    }

    #[test]
    fn a_line_goes_to_the_mind_as_the_voices_agent_route_sends_it_and_the_answer_comes_back() {
        for chunked in [false, true] {
            let (address, mind) = mind_once(chunked);
            let answer = ask_mind(address, "are you standing?").unwrap();
            assert_eq!(answer.words, "I'm folded.", "chunked {chunked}");
            assert!(answer.first_ms.is_some());
            let request = mind.join().unwrap();
            assert!(
                request.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"),
                "{request}"
            );
            let body: Value =
                serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            assert_eq!(
                body,
                json!({"model": "lamp-mind", "stream": true, "messages": [{"role": "user", "content": "are you standing?"}]})
            );
        }
    }

    /// Reads one HTTP request off `stream` to its end: the head, then `Content-Length` bytes of body.
    fn read_request(stream: &mut TcpStream) {
        let mut seen = Vec::new();
        let mut chunk = [0; 1024];
        let (head, length) = loop {
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0, "the client closed before its request was whole");
            seen.extend_from_slice(&chunk[..n]);
            if let Some(end) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&seen[..end]).to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                break (end + 4, length);
            }
        };
        while seen.len() < head + length {
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0, "the client closed before its body was whole");
            seen.extend_from_slice(&chunk[..n]);
        }
    }

    #[test]
    fn a_mind_that_refuses_is_an_error_not_an_empty_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // The whole request first: a server that answers and closes with the client's request still unread resets the
            // connection, and the client then sees the reset in place of the 503 (a race under load).
            read_request(&mut stream);
            write!(
                stream,
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
        });
        let error = ask_mind(address, "hello").unwrap_err();
        assert!(error.to_string().contains("HTTP 503"), "{error}");
        handle.join().unwrap();
    }
}
