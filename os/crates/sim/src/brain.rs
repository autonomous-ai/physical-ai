//! Brain v3's first loop on the virtual lamp (`--brain`, `docs/brain-v3-mvp.md`, `docs/brain-v3-try.md`): `pai-mind` beside
//! the lamp, and the voice's hand-over pointed at it.
//!
//! - `pai-mind` takes a heard line and answers it. Both voices hand it over on the bus, by `mind/hear` and `mind/words`: the
//!   real one (`PAI_SECOND_CHAT=agent` with `PAI_SECOND_AGENT_URL=bus:mind/hear`), and the stand-in.
//! - The rest of the loop runs on every virtual lamp, `--brain` or not: the grown `pai-world` (`kit_parts::world_view`),
//!   `pai-posture` (#11807). Each part takes its own action from the stream's step: there is no choice between them.
//!
//! With the real voice (`--real-voice=second`, on the team's relay key or the developer's own keys) the voice hands each final line to `pai-mind`. With no
//! key, the stand-in voice does the same ([`hand_over`]), in a process of its own that the parts' table names as `pai-voice`, the
//! one caller the mind takes; so `pai-sim hear TEXT DIR` puts the line on `hearing/line`, and one `pai-call` settles
//! as called reaches the mind and its answer is spoken on the say socket. A program that is not beside pai-sim is left out with one line; the lamp runs on.
use pai_bus::{Bus, service::Client};
use pai_msgs::{
    AnswerEnd, CallKind, CallVerdict, Called, CalledWhy, CutHeard, FACED_BEFORE_US, FacedLooks,
    Faces, HeardSound, HearingLine, HearingTurn, LineBy, LineSource, LineWas, MicrophonePrivacy,
    MindHearReply, MindHearRequest, MindWordsReply, MindWordsRequest, OpenedBy, PersonSlot,
    PhrasesEnd, SaidLine, SpeakingState, Speech, TurnState, Voice, VoiceNow, VoicePhrase,
    VoiceState, WordMark, WorldView,
};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Write},
    net::SocketAddr,
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// The switch that starts the Brain v3 programs beside the lamp.
pub const FLAG: &str = "--brain";
/// The voice's chat route that hands a final line to a local agent (pai-voice's `PAI_SECOND_CHAT`).
pub const CHAT_ENVIRONMENT: &str = "PAI_SECOND_CHAT";
/// Where the voice's local agent is (pai-voice's `PAI_SECOND_AGENT_URL`).
pub const AGENT_URL_ENVIRONMENT: &str = "PAI_SECOND_AGENT_URL";
/// `pai-mind` on the lamp's own bus, as pai-voice names it (`second_config::MIND_ON_THE_BUS`).
pub const MIND_ON_THE_BUS: &str = "bus:mind/hear";
pub const MIND_PROGRAM: &str = "pai-mind";
/// The parts that run on a scene's clock when they are given it (`--clock-file FILE --boot-id ID`), as the acceptance's step 1
/// asks (`docs/brain-v3-acceptance.md`, "How a scene is run"). A part joins this list in the same change that gives it the flag;
/// one not in it is never handed a flag it would refuse. A test reads each one's source for the flag. `pai-body` takes it for its
/// `robot/outcome` alone: its door, claims, pose and joints stay on the host's clock. So does `pai-light`: every claim on a light
/// stays on the host's. `pai-memory` (with `--full`) takes it for
/// its watcher, `memory/ahead` and the forgets it tells: its store and its services stay on the host's clock. `pai-thought` takes it for
/// its steps: it reads `world/events` and the world view on the scene's clock, so without it a scene's stream never stepped.
/// `pai-expression` takes it for what it reads and says; what it asks of the light and the body, and the body's joints, stay on the host's.
pub const SCENE_CLOCK_PARTS: &[&str] = &[
    "pai-world",
    "pai-posture",
    "pai-attention",
    "pai-gate",
    "pai-mind",
    "pai-call",
    "pai-body",
    "pai-light",
    "pai-memory",
    "pai-thought",
    "pai-expression",
    // The action layer: without the scene's clock it takes every scene message as another boot's, expired, and hears
    // nothing (Stop's find, 23 Dec); its claims stay on the host's.
    "pai-act",
    // What the person did after an act: on the host's clock it takes every scene message as another boot's, and never says a note.
    "pai-learn",
];
/// `pai-skills` on a scene's clock: its own pair of flags, since its `--boot-id` names the boot a light's claim is on, which
/// stays the host's (`docs/skills.md`, "On a scene's clock").
pub const SKILLS_PROGRAM: &str = "pai-skills";
/// The voice's setting that names its second route's settings file, which the mind reads for its model (`--second-config`).
pub const VOICE_SECOND_CONFIG: &str = "PAI_VOICE_SECOND_CONFIG";
/// The scripted model the mind is given with no voice key, unless `--mind-script FILE` names another.
const DEFAULT_SCRIPT: &str = include_str!("../../model-standin/scripts/desk.json");
/// How long the stand-in voice waits for the mind's whole answer (the design's "never past three" is the first word's bound;
/// this one only stops a stuck mind from holding the hand-over).
const ANSWER_WAIT: Duration = Duration::from_secs(20);
/// How long the mind has for one ask: it holds an ask for words half a second ([`MindWordsRequest::HOLD_MS`]), with room for a
/// loaded computer, and inside the 3 s after which it takes a silent caller for gone.
const MIND_REPLIES_WITHIN: Duration = Duration::from_secs(2);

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

/// The voice's settings for the hand-over to the mind, over its route's own chat: the line goes to `pai-mind`, and speech to
/// text and text to speech stay the route's.
pub fn voice_environment() -> Vec<(String, String)> {
    vec![
        (CHAT_ENVIRONMENT.to_owned(), "agent".to_owned()),
        (AGENT_URL_ENVIRONMENT.to_owned(), MIND_ON_THE_BUS.to_owned()),
    ]
}

/// The voice's prepared settings with the hand-over put in place of its chat route (one value each).
pub fn hand_voice_to_mind(set: &mut Vec<(String, String)>) {
    set.retain(|(name, _)| name != CHAT_ENVIRONMENT && name != AGENT_URL_ENVIRONMENT);
    set.extend(voice_environment());
}

/// One program to start beside the lamp.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// `pai-mind` on the lamp's bus, listening on `mind`, its model from `second_config` (the second route's settings file), as
/// its product unit starts it, with the tools of the lamp in `dir`, when its binary is in `bin`; else nothing and the line that says so.
pub fn parts(
    bin: &Path,
    bus_root: &Path,
    mind: SocketAddr,
    second_config: &Path,
    dir: &Path,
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
        // Where the kit's `pai-skills` keeps its tools (`kit_skills`).
        "--skills-dir",
        &dir.join("skills-tools").display().to_string(),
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

/// A real voice answers nothing of itself: `pai-mind` answers each line it hears, so `--real-voice` is refused in these words
/// without it, as it is without `pai-gate`.
pub fn mind_for_real_voice(bin: &Path) -> Result<(), String> {
    if bin.join(MIND_PROGRAM).is_file() {
        Ok(())
    } else {
        Err(format!(
            "--real-voice needs {MIND_PROGRAM} in {}: it answers every line the real voice hears (build it: cargo build --release -p {MIND_PROGRAM} --features pai-bus/sim-paths)",
            bin.display()
        ))
    }
}

/// The mind's model: the settings file it is given, and the scripted stand-in behind it when there is one (kept running while
/// this is held).
pub struct Model {
    pub second_config: PathBuf,
    pub told: String,
    /// The scripted model's name and base, when it is the stand-in: the stream is given both on its command line, over the
    /// robot's line in its door, so it asks the stand-in and never the relay.
    pub scripted: Option<(String, String)>,
    _standin: Option<pai_model_standin::Standin>,
}

/// The mind's model. With a real voice, the voice's own second-route settings (`voice_second_config`: the relay's chat or the
/// developer's own DeepSeek, and the voice's private copy of the key), so the mind asks what the voice would have asked. With none, the scripted model on a free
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
            told: "the voice's own fast model, on the voice's key".to_owned(),
            scripted: None,
            _standin: None,
        });
    }
    scripted(dir, ScriptedFiles::MIND, script, DEFAULT_SCRIPT, clock)
}

/// The files of one scripted model in `DIR/brain`: its token, its requests and the settings file its program is given.
struct ScriptedFiles {
    token: &'static str,
    asked: &'static str,
    settings: &'static str,
}

impl ScriptedFiles {
    /// The mind's: `model.token`, `model.asked.jsonl` and `second.json`, as they have always been named.
    const MIND: Self = Self {
        token: "model.token",
        asked: "model.asked.jsonl",
        settings: "second.json",
    };
    /// The stream's (`pai-thought`): `thought.token`, `thought.asked.jsonl` and `thought.json`.
    const THOUGHT: Self = Self {
        token: "thought.token",
        asked: "thought.asked.jsonl",
        settings: "thought.json",
    };
}

/// A scripted model on a free loopback port: `script` if given, else `default`, its waits on the scene's `clock` when there is
/// one, and a settings file for it in the same shape as the voice's second route (`llm_base_url`, `llm_model`,
/// `llm_credential_file`).
fn scripted(
    dir: &Path,
    files: ScriptedFiles,
    script: Option<&Path>,
    default: &str,
    clock: Option<&Path>,
) -> io::Result<Model> {
    let script = match script {
        Some(path) => pai_model_standin::Script::read(path),
        None => pai_model_standin::Script::parse(default),
    }
    .map_err(io::Error::other)?;
    let folder = dir.join("brain");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    let token = pai_model_standin::fresh_token()?;
    let token_file = write_private(&folder.join(files.token), &token)?;
    let record = folder.join(files.asked);
    let _ = std::fs::remove_file(&record);
    let turns = script.turns.len();
    let model = script.model.clone();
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
        "llm_model": model,
        "llm_credential_file": token_file,
    });
    let scripted = Some((model.clone(), standin.base_url()));
    let second_config = write_private(&folder.join(files.settings), &settings.to_string())?;
    Ok(Model {
        second_config,
        told: format!(
            "the scripted model ({turns} turns) on {}, its requests in {}",
            standin.base_url(),
            record.display()
        ),
        scripted,
        _standin: Some(standin),
    })
}

/// Brain v3's stream (the Dec 22 design): `pai-thought`, one conversation with its model that answers each moment with a
/// nine-line record and its actions, published on `thought/step`.
pub const THOUGHT_PROGRAM: &str = "pai-thought";
/// The stream's scripted model when `--thought-script FILE` names none: a record for each moment.
const DEFAULT_THOUGHT_SCRIPT: &str = include_str!("../../model-standin/scripts/stream.json");

/// `--thought-script FILE`: the stream's scripted model's script.
pub fn thought_script(args: &[String]) -> Option<PathBuf> {
    args.iter()
        .position(|arg| arg == "--thought-script")
        .and_then(|at| args.get(at + 1))
        .map(PathBuf::from)
}

/// The stream's line in the robot's own door, built into `pai-thought` as well: the virtual lamp asks the path it names.
const ROBOT_DOOR: &str = include_str!("../../../deploy/robots/lamp/models");
/// Where the company relay answers the stream's chat. The stand-in answers there alone, so a door line that writes another path
/// gets the 404 a lamp would (23 Dec: the line lacked `/api/v1`). This is our own copy of the path: it catches a line that
/// differs from it, not a path the relay has moved.
const RELAY_CHAT: &str = "/api/v1/ai/v1/qwen/v1/chat/completions";

/// The path of [`THOUGHT_PROGRAM`]'s base in the robot's door, its scheme and host left out.
fn door_path() -> Option<&'static str> {
    let base = ROBOT_DOOR.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some(THOUGHT_PROGRAM))
            .then(|| words.nth(1))
            .flatten()
    })?;
    let (_, rest) = base.split_once("://")?;
    rest.find('/').map(|at| rest[at..].trim_end_matches('/'))
}

/// The stream's model on the virtual lamp: always the scripted one (`script`, else [`DEFAULT_THOUGHT_SCRIPT`]), with its token in
/// `DIR/brain/thought.token` (0600), every request in `DIR/brain/thought.asked.jsonl` and its settings in
/// `DIR/brain/thought.json`. The virtual lamp holds no key for the stream's real model.
pub fn thought_model(dir: &Path, script: Option<&Path>, clock: Option<&Path>) -> io::Result<Model> {
    let model = scripted(
        dir,
        ScriptedFiles::THOUGHT,
        script,
        DEFAULT_THOUGHT_SCRIPT,
        clock,
    )?;
    if let Some(standin) = &model._standin {
        standin.only_chat_at(RELAY_CHAT);
    }
    Ok(model)
}

/// The line that says the lamp runs without the stream, when its binary isn't in `bin`.
pub fn thought_missing(bin: &Path) -> Option<String> {
    (!bin.join(THOUGHT_PROGRAM).is_file())
        .then(|| format!("no {THOUGHT_PROGRAM} beside pai-sim: no stream, and no thought/step"))
}

/// `pai-thought` on the lamp's bus, its key from `model`'s settings (the same shape as the mind's `--second-config`), and its
/// door an owner's file (`--models`, `thought.md`, "The door") made from the robot's own line with only the scheme and host the
/// stand-in's, when its binary is in `bin`; else the line that says the lamp runs without the stream.
pub fn thought(bin: &Path, bus_root: &Path, model: &Model) -> Result<Part, String> {
    if let Some(line) = thought_missing(bin) {
        return Err(line);
    }
    let program = bin.join(THOUGHT_PROGRAM);
    let Some((name, base)) = &model.scripted else {
        return Err(format!(
            "{THOUGHT_PROGRAM}'s model isn't the scripted one: no stream, and no thought/step"
        ));
    };
    let (origin, path) = base
        .strip_suffix("/v1")
        .zip(door_path())
        .ok_or_else(|| "the robot's door names no base for the stream".to_owned())?;
    let models = write_private(
        &model.second_config.with_file_name("thought.models"),
        &format!("{THOUGHT_PROGRAM} {name} {origin}{path}\n"),
    )
    .map_err(|why| format!("the stream's door: {why}"))?;
    Ok(Part {
        name: THOUGHT_PROGRAM,
        program,
        args: words(&[
            "--bus-root",
            &bus_root.display().to_string(),
            "--second-config",
            &model.second_config.display().to_string(),
            "--models",
            &models.display().to_string(),
        ]),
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
/// a time, in order. Runs until the bus goes. `bus` carries the topics; `asks` is the same bus on the host's clock, where every ask
/// stays, on a scene too: the mind drops one stamped on another clock unseen.
pub fn hand_over(bus: &Bus, asks: &Bus, say_socket: &Path) -> io::Result<()> {
    let mut heard = bus.subscribe_typed(Speech::TOPICS[0], "sim_mind_hand_over", Speech::TYPE)?;
    let mut said = bus.publisher_declared(Speech::TOPICS[1], &Speech::declaration(), "voice")?;
    let mut lines = bus.publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "voice")?;
    // Their `at_us` is the bus's own monotonic time (the scene's, on a scene's clock), so the header says whose clock it is.
    said.stamp_monotonic_clock();
    lines.stamp_monotonic_clock();
    let mut phrases =
        bus.publisher_declared(VoicePhrase::TOPIC, &VoicePhrase::declaration(), "voice")?;
    phrases.stamp_monotonic_clock();
    let mut hearing =
        bus.publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")?;
    hearing.stamp_monotonic_clock();
    let mut turns =
        bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")?;
    turns.stamp_monotonic_clock();
    let mut voice_now =
        bus.publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "voice")?;
    voice_now.stamp_monotonic_clock();
    let answering = Mutex::new(None);
    let mut told_now: Option<VoiceNow> = None;
    // The line said last, still open on `hearing/turn`, and since when.
    let mut open_turn: Option<(HearingTurn, Instant)> = None;
    // A line that has begun and whose words haven't come (a scene's `speak`).
    let mut begun: Option<HearingTurn> = None;
    // The line whose beginning cut the lamp's words.
    let mut cut_by: Option<String> = None;
    let mut speaks =
        bus.subscribe_typed(VoiceState::TOPIC, "sim_mind_hand_over", VoiceState::TYPE)?;
    let mut leases = bus.subscribe_typed(
        MicrophonePrivacy::TOPIC,
        "sim_mind_hand_over",
        MicrophonePrivacy::TYPE,
    )?;
    let mut verdicts =
        bus.subscribe_typed(CallVerdict::TOPIC, "sim_mind_hand_over", CallVerdict::TYPE)?;
    let mut looks = bus.subscribe_typed(Faces::TOPIC, "sim_mind_hand_over", Faces::TYPE)?;
    // When someone was turned to the lamp, for a line's `faced`, as the real voice reads it.
    let mut faced = FacedLooks::default();
    // Whose mouth moved, for a line's `who` and `face`.
    let mut mouths = Mouths::default();
    let mut speaking = false;
    // The lines said and not yet settled by `pai-call`.
    let mut unsettled: Vec<HearingLine> = Vec::new();
    // As the real voice: with the privacy slide closed nothing is heard, so a line said then is on no topic and answered by nobody.
    let mut shut = false;
    std::thread::scope(|scope| {
        let (hand, handed) = std::sync::mpsc::channel::<(u64, HearingLine, LineWas)>();
        // The newest line handed over or stop heard: it ends the answer still on its way.
        let newest = std::sync::Arc::new(AtomicU64::new(0));
        let handed_over = std::sync::Arc::clone(&newest);
        let answering = &answering;
        scope.spawn(move || {
            answer_lines(
                bus,
                asks,
                say_socket,
                (&handed, &handed_over, answering),
                &mut said,
                &mut lines,
                &mut phrases,
            )
        });
        loop {
            // Looked at more often while a line waits for its verdict, so the wait costs the answer little.
            let look = if unsettled.is_empty() {
                TURN_OPEN
            } else {
                SETTLE_LOOK
            };
            let message = heard.recv(look)?;
            let now_us = bus.now().monotonic_us;
            tell_answering(answering, &mut told_now, &mut voice_now, now_us);
            // A line's words come whole, so its turn is open just long enough for a reader of the newest turn alone.
            if let Some((turn, _)) =
                open_turn.take_if(|(_, since)| message.is_some() || since.elapsed() >= TURN_OPEN)
            {
                let ended = HearingTurn {
                    state: TurnState::Ended,
                    since_us: now_us.max(1),
                    ..turn
                };
                turns.publish_json(now_us, &ended)?;
            }
            // Said again for as long as they speak, as the real voice says it ([`HearingTurn::EVERY`]).
            if let Some(turn) = &begun {
                turns.publish_json(now_us, turn)?;
            }
            while let Some(look) = looks.recv(Duration::ZERO)? {
                if let Ok(faces) = look.parse::<Faces>() {
                    faced.look(&faces, now_us);
                    mouths.look(&faces, now_us);
                }
            }
            while let Some(state) = speaks.recv(Duration::ZERO)? {
                if let Ok(state) = state.parse::<VoiceState>() {
                    speaking = state.state == Voice::Speaking;
                }
            }
            while let Some(lease) = leases.recv(Duration::ZERO)? {
                if let Ok(lease) = lease.parse::<MicrophonePrivacy>() {
                    shut = !lease.permitted || lease.physical_muted == Some(true);
                }
            }
            while let Some(verdict) = verdicts.recv(Duration::ZERO)? {
                let Ok(verdict) = verdict.parse::<CallVerdict>() else {
                    continue;
                };
                if !verdict.settled {
                    // An answer not yet begun is ended by a stop too.
                    if verdict.kind == Some(CallKind::Stop) {
                        newest.fetch_add(1, Ordering::Release);
                    }
                    cut_as_judged(&verdict, speaking, now_us, say_socket);
                    continue;
                }
                let Some(at) = unsettled.iter().position(|line| line.line == verdict.line) else {
                    continue;
                };
                let line = HearingLine {
                    called: verdict.called,
                    ..unsettled.remove(at)
                };
                let line = if line.words.is_some() {
                    line
                } else {
                    // A sound with no words is asked only when it cut an answer, and as no stop or pause (contract 0.110).
                    if cut_by.as_ref() != Some(&line.line)
                        || matches!(verdict.kind, Some(CallKind::Pause | CallKind::Stop))
                    {
                        continue;
                    }
                    HearingLine {
                        called: Called {
                            open: true,
                            why: Some(CalledWhy::Window),
                        },
                        ..line
                    }
                };
                if line.words.is_none() || is_the_minds(&verdict) {
                    let n = newest.fetch_add(1, Ordering::Release) + 1;
                    if hand.send((n, line, LineWas::from(&verdict))).is_err() {
                        return Err(io::Error::other("the hand-over's answers stopped"));
                    }
                }
            }
            let Some(message) = message else {
                continue;
            };
            let Ok(line) = message.parse::<Speech>() else {
                continue;
            };
            if shut {
                begun = None;
                continue;
            }
            if !line.finished && begun.is_none() {
                let turn = HearingTurn {
                    line: own_id(),
                    state: TurnState::Speaking,
                    since_us: now_us.max(1),
                    request: None,
                    words: None,
                };
                turns.publish_json(now_us, &turn)?;
                // Whoever begins over the lamp's words cuts them before any word is known, as in the real voice.
                if speaking {
                    match stop_saying(say_socket) {
                        Ok(()) => cut_by = Some(turn.line.clone()),
                        Err(error) => {
                            eprintln!("pai-sim: a cut did not reach the voice ({error})");
                        }
                    }
                }
                begun = Some(turn);
            }
            // The sound is over and no word came of it (a scene's `sound`).
            if line.finished
                && line.text.trim().is_empty()
                && let Some(turn) = begun.take()
            {
                let for_ms = now_us.saturating_sub(turn.since_us) / 1_000;
                let seen = faced.during(turn.since_us, now_us);
                let nobody = Called {
                    open: false,
                    why: None,
                };
                let sound = HearingLine {
                    words: None,
                    sound: Some(HeardSound {
                        for_ms: u32::try_from(for_ms).unwrap_or(u32::MAX),
                        over_room_db: None,
                        heard_by: None,
                        early: false,
                    }),
                    ..heard_line(turn.line.clone(), "", nobody, seen, turn.since_us)
                };
                let ended = HearingTurn {
                    state: TurnState::Ended,
                    since_us: now_us.max(1),
                    words: Some(false),
                    ..turn
                };
                hearing.publish_json(now_us, &sound)?;
                turns.publish_json(now_us, &ended)?;
                unsettled.push(sound);
                continue;
            }
            if !line.finished || line.text.trim().is_empty() {
                continue;
            }
            // Said at once, whatever the mind is still answering: every line heard reaches the stream. Whether it was for
            // the lamp is `pai-call`'s to say, once it has read the words.
            let unjudged = Called {
                open: false,
                why: None,
            };
            // One that had begun keeps its id and its beginning.
            let (id, start_us) = match begun.take() {
                Some(turn) => (turn.line, turn.since_us),
                None => (own_id(), now_us),
            };
            // What the eyes saw covers the whole line, from its beginning.
            let faced = faced.during(start_us, now_us);
            let (who, face) = mouths.one_during(start_us, now_us).unzip();
            let line = HearingLine {
                who,
                face,
                ..heard_line(id, &line.text, unjudged, faced, start_us)
            };
            if let Err(why) = line.check() {
                // Longer than `hearing/line` takes, say: that line alone is let go, never the ones after it.
                let bytes = line.words.as_deref().unwrap_or_default().len();
                eprintln!("pai-sim: a heard line of {bytes} bytes is passed over ({why})");
                continue;
            }
            // Its turn before its words, under the same id, so `pai-call` judges it.
            let turn = HearingTurn {
                line: line.line.clone(),
                state: TurnState::Speaking,
                since_us: line.start_us.max(1),
                request: None,
                words: None,
            };
            turns.publish_json(now_us, &turn)?;
            open_turn = Some((turn, Instant::now()));
            hearing.publish_json(now_us, &line)?;
            unsettled.push(line);
        }
    })
}

/// Tells which line is being answered, on a change and once a second, as the real voice does (`voice/now`).
fn tell_answering(
    answering: &Mutex<Option<String>>,
    told: &mut Option<VoiceNow>,
    voice_now: &mut pai_bus::Publisher,
    now_us: u64,
) {
    let answers = answering
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if told.as_ref().is_some_and(|last| {
        last.answers == answers && now_us.saturating_sub(last.at_us) < 1_000_000
    }) {
        return;
    }
    let now = VoiceNow {
        answers,
        at_us: now_us,
    };
    if let Err(error) = voice_now.publish_json(now_us, &now) {
        eprintln!("pai-sim: the line answered was not told ({error})");
    }
    *told = Some(now);
}

/// How long a line's turn stays open, and how often the bus is looked at with nothing to wait for.
const TURN_OPEN: Duration = Duration::from_millis(100);
/// How often it is looked at while a line waits for its settled verdict.
const SETTLE_LOOK: Duration = Duration::from_millis(10);

/// Whether a settled `verdict` hands its line to the mind: a called one, but for one the stream took, which the mind starts on by itself.
fn is_the_minds(verdict: &CallVerdict) -> bool {
    verdict.called.open && verdict.called.why != Some(CalledWhy::ForMe)
}

/// The least a pause may be new to be acted on (the real voice's `pause_in`).
const PAUSE_FRESH_US: u64 = 1_000_000;

/// A pause or a stop `pai-call` heard over the lamp's words cuts them, as in the real voice (`pause_in::PauseIn`, which takes
/// the stop from `act/request`): nothing is said back.
fn cut_as_judged(verdict: &CallVerdict, speaking: bool, now_us: u64, say_socket: &Path) {
    if matches!(verdict.kind, Some(CallKind::Pause | CallKind::Stop))
        && !verdict.settled
        && now_us.saturating_sub(verdict.at_us) < PAUSE_FRESH_US
        && speaking
        && let Err(error) = stop_saying(say_socket)
    {
        eprintln!("pai-sim: a cut did not reach the voice ({error})");
    }
}

/// How many characters of `text`, spaces left out, were heard, to the last word said whole, once it was said for `said_us`,
/// at the pace a line with no speech engine is said (`voice.rs`: 1 s, then 70 ms a character).
fn heard_of(text: &str, said_us: u64) -> u32 {
    let said = usize::try_from(said_us.saturating_sub(1_000_000) / 70_000).unwrap_or(usize::MAX);
    let (mut heard, mut whole) = (0, 0);
    let mut after = text.chars().skip(1);
    for c in text.chars().take(said) {
        heard += u32::from(!c.is_whitespace());
        if after.next().is_none_or(char::is_whitespace) {
            whole = heard;
        }
    }
    whole
}

/// Asks the stand-in voice to end what it is saying, whoever asked for it.
fn stop_saying(socket: &Path) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    writeln!(stream, "{}", json!({"stop": true}))?;
    BufReader::new(stream).read_line(&mut String::new())?;
    Ok(())
}

/// When each face was last seen speaking, and the newest look: the stand-in for the real voice's `speaking_faces`, which hears no sound here.
#[derive(Default)]
struct Mouths {
    spoke: std::collections::HashMap<String, u64>,
    newest: Option<Faces>,
}

impl Mouths {
    fn look(&mut self, faces: &Faces, at_us: u64) {
        for face in &faces.faces {
            if face.speaking.as_ref().map(|speaking| speaking.state) == Some(SpeakingState::Yes) {
                self.spoke.insert(face.id.clone(), at_us);
            }
        }
        self.spoke
            .retain(|_, last| at_us.saturating_sub(*last) < 60_000_000);
        self.newest = Some(faces.clone());
    }

    /// The one face whose mouth moved in a line, with its place in the newest look (nearest first), none when no face's or
    /// more than one's did or it is out of view: as the real voice has it (`hearing::who_said`, held to it by a test). A line in a scene may be one moment, so the second before it counts, as for its `faced`.
    fn one_during(&self, start_us: u64, end_us: u64) -> Option<(PersonSlot, String)> {
        let from = start_us.saturating_sub(FACED_BEFORE_US);
        let mut spoke = self
            .spoke
            .iter()
            .filter(|(_, last)| (from..=end_us).contains(*last));
        let (Some((one, _)), None) = (spoke.next(), spoke.next()) else {
            return None;
        };
        let mut near: Vec<_> = self.newest.as_ref()?.faces.iter().collect();
        near.sort_by(|a, b| (b.ymax - b.ymin).total_cmp(&(a.ymax - a.ymin)));
        let place = near
            .iter()
            .take(WorldView::PEOPLE_MOST)
            .position(|face| face.id == *one)?;
        Some((PersonSlot::try_from(place).ok()?, one.clone()))
    }
}

/// A whole line as the real voice says it on `hearing/line` (`crates/voice/src/hearing.rs`), with its words and what called it.
/// The stand-ins hear no sound; whose face said it is the caller's to add ([`Mouths`]).
/// `faced`: whether someone was turned to the lamp as it was said, by the looks the sim's faces were read by.
pub fn heard_line(
    line: String,
    words: &str,
    called: Called,
    faced: bool,
    at_us: u64,
) -> HearingLine {
    HearingLine {
        line,
        r#final: true,
        called,
        who: None,
        face: None,
        faced,
        start_us: at_us.max(1),
        words: Some(words.trim().to_owned()),
        sound: None,
        opened: Some(OpenedBy::Person),
        care: false,
    }
}

/// The lines handed over, each with what `pai-call` settled of it, the newest one's number, and which line is answered now.
type Handed<'a> = (
    &'a std::sync::mpsc::Receiver<(u64, HearingLine, LineWas)>,
    &'a AtomicU64,
    &'a Mutex<Option<String>>,
);

/// Asks the mind each line handed over, one at a time and in order, and says its answers. Each line goes with how much was heard of the answer cut last, as the real voice hands it over.
fn answer_lines(
    bus: &Bus,
    asks: &Bus,
    say_socket: &Path,
    (handed, newest, answering): Handed<'_>,
    said: &mut pai_bus::Publisher,
    lines: &mut pai_bus::Publisher,
    phrases: &mut pai_bus::Publisher,
) {
    let answers = |of| *answering.lock().unwrap_or_else(PoisonError::into_inner) = of;
    let mut request: u64 = 0;
    let mut cut: Option<CutHeard> = None;
    // How much of it was heard, if a person cut it.
    let mut tell = |of: &str, words: &str, marks: &[WordMark]| -> Option<u32> {
        request += 1;
        let spoken = |on_begun: &mut dyn FnMut()| match say(say_socket, words, on_begun) {
            Ok(outcome) => outcome == "spoken",
            Err(error) => {
                eprintln!("pai-sim: the voice's answer was not said ({error})");
                false
            }
        };
        let answer = Said {
            of,
            words,
            marks,
            request,
            ask: None,
        };
        let told = Told {
            bus,
            said: &mut *said,
            lines: &mut |at_us, line| {
                let _ = lines.publish_json(at_us, line);
            },
            phrases: &mut *phrases,
        };
        let (whole, heard) = say_answer(told, &answer, spoken);
        (!whole).then_some(heard)
    };
    for (n, line, was) in handed {
        // As in the real voice, a newer line or a stop takes the place of an answer not yet begun: none of it is said.
        let newer = || newest.load(Ordering::Acquire) > n;
        let asked = Instant::now();
        let words = line.words.as_deref().unwrap_or_default();
        // The answer had just been said whole: there is no cut to ask of.
        if words.is_empty() && cut.is_none() {
            continue;
        }
        let request = MindHearRequest {
            line: line.line.clone(),
            words: words.to_owned(),
            who: None,
            face: None,
            called: line.called,
            start_us: line.start_us.max(1),
            cut: cut.clone(),
            earlier: Vec::new(),
            care: false,
            was: Some(was),
            early: false,
        };
        answers(Some(line.line.clone()));
        match ask_mind_unless(asks, &request, &newer) {
            Ok(_) if newer() => {
                eprintln!(
                    "pai-sim: a newer line or a stop came before the answer began: it is not said"
                );
            }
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
                let marks = marks_of_trimmed(&answer);
                if let Some(heard) = tell(&line.line, answer.words.trim(), &marks) {
                    cut = Some(CutHeard {
                        line: line.line.clone(),
                        heard,
                        unheard: false,
                    });
                }
            }
            Err(error) => eprintln!(
                "pai-sim: the mind did not answer ({error}){}",
                refused_hint(&error)
            ),
        }
        answers(None);
    }
}

/// An answer about to be said: the line it is of, its words, trimmed, its marks in them, its request number, and the ask that
/// says it, for a talk on `voice/say`.
pub(crate) struct Said<'a> {
    pub of: &'a str,
    pub words: &'a str,
    pub marks: &'a [WordMark],
    pub request: u64,
    pub ask: Option<&'a str>,
}

/// Where the voice tells an answer.
pub(crate) struct Told<'a> {
    pub bus: &'a Bus,
    pub said: &'a mut pai_bus::Publisher,
    pub lines: &'a mut dyn FnMut(u64, &SaidLine),
    pub phrases: &'a mut pai_bus::Publisher,
}

/// Says `answer` by `speak`, which calls what it is given as the sound begins and gives whether it was spoken to its end: its
/// words are told as they begin, its phrases as they play and its reply line as it is over. Gives whether it was said whole, and
/// how many of its characters were heard.
pub(crate) fn say_answer(
    told: Told<'_>,
    answer: &Said<'_>,
    speak: impl FnOnce(&mut dyn FnMut()) -> bool,
) -> (bool, u32) {
    let Told {
        bus,
        said,
        lines,
        phrases,
    } = told;
    let &Said {
        of,
        words,
        marks,
        request,
        ask,
    } = answer;
    let begun = Speech {
        text: words.to_owned(),
        finished: true,
        locale: None,
        request: Some(request),
    };
    // Told on `voice/said` as the words begin, as the real voice tells them.
    let mut begun_us = bus.now().monotonic_us;
    let (speech, begins) = std::sync::mpsc::channel::<PhraseCue>();
    let spoken = std::thread::scope(|scope| {
        if !marks.is_empty() {
            scope.spawn(|| tell_phrases(bus, of, marks, begins, phrases));
        }
        let mut on_begun = || {
            begun_us = bus.now().monotonic_us;
            let _ = said.publish_json(begun_us, &begun);
            let _ = speech.send(PhraseCue::Begun(begun_us));
        };
        let spoken = speak(&mut on_begun);
        let _ = speech.send(PhraseCue::Over(spoken));
        spoken
    });
    let now_us = bus.now().monotonic_us;
    let line = SaidLine {
        ask: ask.map(str::to_owned),
        ..reply_line(of, words, request, !spoken)
    };
    lines(now_us, &line);
    let heard = if spoken {
        let said = words.chars().filter(|c| !c.is_whitespace()).count();
        u32::try_from(said).unwrap_or(u32::MAX)
    } else {
        heard_of(words, now_us.saturating_sub(begun_us))
    };
    (spoken, heard)
}

/// What the voice's saying of one answer tells the phrases of it.
enum PhraseCue {
    /// Its sound began, at this time of the bus.
    Begun(u64),
    /// It is over: spoken to its end, or not.
    Over(bool),
}

/// How far into a line a phrase that begins `at` characters in plays, at the pace a line with no speech engine is said.
fn phrase_after_us(at: u32) -> u64 {
    u64::from(at) * 70_000
}

/// `answer`'s marks as they stand in its words with the space around them gone.
pub(crate) fn marks_of_trimmed(answer: &Answer) -> Vec<WordMark> {
    let before = answer
        .words
        .chars()
        .take_while(|c| c.is_whitespace())
        .count();
    let before = u32::try_from(before).unwrap_or(u32::MAX);
    let less = |mark: &WordMark| WordMark {
        id: mark.id.clone(),
        at: mark.at.saturating_sub(before),
    };
    answer.marks.iter().map(less).collect()
}

/// Tells each marked phrase of the answer to `of` on `voice/phrase` as it begins, and then how the words ended, as the real
/// voice does (`phrases.rs`): `pai-act` plays a move marked in the words by it.
fn tell_phrases(
    bus: &Bus,
    of: &str,
    marks: &[WordMark],
    cues: std::sync::mpsc::Receiver<PhraseCue>,
    phrases: &mut pai_bus::Publisher,
) {
    let mut tell = |mark: Option<String>, at_us: u64, ended: Option<PhrasesEnd>| {
        let phrase = VoicePhrase {
            of: of.to_owned(),
            mark,
            at_us,
            ended,
        };
        if let Err(error) = phrases.publish_json(bus.now().monotonic_us, &phrase) {
            eprintln!("pai-sim: a phrase was not told ({error})");
        }
    };
    let mut waiting = marks.iter().peekable();
    let mut begun_us = None;
    let whole = loop {
        let now_us = bus.now().monotonic_us;
        if let Some(begun_us) = begun_us {
            let plays = |mark: &&WordMark| begun_us + phrase_after_us(mark.at) <= now_us;
            while let Some(mark) = waiting.next_if(plays) {
                tell(
                    Some(mark.id.clone()),
                    begun_us + phrase_after_us(mark.at),
                    None,
                );
            }
        }
        match cues.recv_timeout(Duration::from_millis(10)) {
            Ok(PhraseCue::Begun(at_us)) => begun_us = Some(at_us),
            Ok(PhraseCue::Over(whole)) => break whole,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false,
        }
    };
    let ended = if whole {
        PhrasesEnd::Done
    } else {
        PhrasesEnd::Cut
    };
    tell(None, bus.now().monotonic_us, Some(ended));
}

/// The reply as the real voice tells it on `voice/line` once it went out (`bus_out.rs`): the lamp's, `source: reply`, its
/// request, the line `of` it answers, and `cut` when it was not spoken to its end.
pub fn reply_line(of: &str, words: &str, request: u64, cut: bool) -> SaidLine {
    SaidLine {
        text: words.to_owned(),
        by: LineBy::Lamp,
        source: LineSource::Reply,
        app: None,
        request: Some(request),
        cut,
        scope: None,
        ask: None,
        own: None,
        answers: Some(of.to_owned()),
    }
}

/// The mind's answer: its words, the phrases of them a move or a light goes with, and when its first piece came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub words: String,
    pub marks: Vec<WordMark>,
    pub first_ms: Option<u128>,
}

/// What a refusal of the hand-over most often means: `pai-mind` takes a line only from `pai-voice`, and a build of `pai-bus`
/// without `sim-paths` can't name this process so from the parts' table (`docs/bus.md`, "On a developer's machine"), so on
/// Linux it refuses every line as `not allowed` (sim-2 on #12167, 21 Dec). Empty for any other error.
fn refused_hint(error: &io::Error) -> &'static str {
    if error.to_string().contains("not allowed") {
        ": pai-mind takes a line only from pai-voice, and names this process so only when built with \
         `--features pai-bus/sim-paths,pai-sim/sim-paths` (docs/brain-v3-acceptance.md, \"How a scene is run\")"
    } else {
        ""
    }
}

/// The program that hands the stand-in voice's lines over, a pai-sim of its own: `pai-sim mind-hand-over BUS SAY [CLOCK]`.
pub const HAND_OVER: &str = "mind-hand-over";

/// [`hand_over`] as a process of its own, on the lamp's bus at `bus_root`, and on a scene's clock when it is given one. The mind
/// takes a line only from pai-voice, so it goes in the parts' table as that part (units.rs) before it asks for anything. pai-sim's
/// own process can't: it has one name there, its pai-tasks stand-in's.
pub fn run_hand_over(
    bus_root: &Path,
    say_socket: &Path,
    scene_clock: Option<&Path>,
) -> io::Result<()> {
    crate::units::started_outside(bus_root, std::process::id(), "pai-voice")?;
    let asks = Bus::new(bus_root)?;
    let bus = match scene_clock {
        Some(clock) => crate::scene::Clock::attach(clock)?.bus(bus_root)?,
        None => asks.clone(),
    };
    hand_over(&bus, &asks, say_socket)
}

/// One line to the mind as the voice hands it over (pai-voice's `mind_ask.rs`): taken by `mind/hear`, then its answer's words
/// asked for by `mind/words`, again after each reply, until it ends. `asks` is on the host's clock; the line's `start_us` is on
/// the topics' (the scene's, on a scene), and its `line` is its id on `hearing/line`.
pub fn ask_mind(asks: &Bus, request: &MindHearRequest) -> io::Result<Answer> {
    ask_mind_unless(asks, request, &|| false)
}

/// [`ask_mind`], given up as soon as `newer` says a newer line came: the mind is told to stop, and what it wrote by then comes back.
fn ask_mind_unless(
    asks: &Bus,
    request: &MindHearRequest,
    newer: &dyn Fn() -> bool,
) -> io::Result<Answer> {
    let started = Instant::now();
    let client = |service, stem| Client::new_private(asks, service, stem, "voice");
    let mut hear = client(MindHearRequest::SERVICE, MindHearRequest::STEM)?;
    let mut more = client(MindWordsRequest::SERVICE, MindWordsRequest::STEM)?;
    request
        .check()
        .map_err(|why| io::Error::other(why.to_string()))?;
    let taken: MindHearReply = asked(&mut hear, serde_json::to_value(request)?)?;
    if !taken.accepted {
        return Err(io::Error::other(format!(
            "it did not take the line: {}",
            taken.why.as_deref().unwrap_or("no reason given")
        )));
    }
    let mut answer = Answer::default();
    let mut from = 0;
    loop {
        // One given up on is told to stop, so the mind is not left writing it.
        let late = started.elapsed() > ANSWER_WAIT;
        let stop = late || newer();
        let ask = MindWordsRequest {
            line: request.line.clone(),
            from,
            stop,
        };
        let reply: MindWordsReply = asked(&mut more, serde_json::to_value(&ask)?)?;
        if stop && !late {
            return Ok(answer);
        }
        if late {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "its answer did not end",
            ));
        }
        from += u32::try_from(reply.words.len()).unwrap_or(u32::MAX);
        answer.marks.extend(reply.marks);
        for piece in reply.words.iter().filter(|piece| !piece.is_empty()) {
            answer.first_ms.get_or_insert(started.elapsed().as_millis());
            answer.words.push_str(piece);
        }
        match reply.ended {
            None => {}
            // What it wrote before it broke off is said, as the real voice has said it by then.
            Some(end) if end != AnswerEnd::Whole && answer.words.trim().is_empty() => {
                return Err(io::Error::other("its answer ended with no words"));
            }
            Some(_) => return Ok(answer),
        }
    }
}

fn asked<T: serde::de::DeserializeOwned>(client: &mut Client, ask: Value) -> io::Result<T> {
    let reply = client.call(&own_id(), &ask, MIND_REPLIES_WITHIN)?;
    serde_json::from_value(reply).map_err(io::Error::other)
}

/// An id no other ask has, after a restart too: the bus answers one made again with the old one's reply.
fn own_id() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!("sim-voice-{ms:x}.{:x}-{made}", std::process::id())
}

/// Says `text` on the lamp's say socket, as a skill asks the voice, and waits for its outcome (`spoken`, `dropped` ...): the
/// voice answers `{"event":"begun"}` as the sound begins (`on_begun` is called then, once) and `{"outcome":...}` at its end.
fn say(socket: &Path, text: &str, on_begun: &mut dyn FnMut()) -> io::Result<String> {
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
    use std::{io::Read, net::TcpStream};

    #[test]
    fn a_line_has_the_face_of_the_one_mouth_that_moved_in_it() {
        const S: u64 = 1_000_000;
        let look = |mouths: &[(&str, f32, &str)]| -> Faces {
            let faces: Vec<Value> = mouths
                .iter()
                .map(|(id, bottom, state)| {
                    json!({"id": id, "xmin": 0.3, "ymin": 0.2, "xmax": 0.6, "ymax": bottom,
                        "confidence": 0.9, "facing": true, "speaking": {"state": state, "score": 0.0}})
                })
                .collect();
            serde_json::from_value(json!({ "faces": faces })).unwrap()
        };
        let mut mouths = Mouths::default();
        let seen = look(&[("f1", 0.4, "yes"), ("f2", 0.9, "no")]);
        mouths.look(&seen, 10 * S);
        let (who, face) = mouths.one_during(10 * S, 11 * S).unwrap();
        let real = pai_voice::hearing::who_said(&["f1".into()], Some(&seen)).unwrap();
        assert_eq!((who, &face), (real.at, &real.face), "as the real voice");
        assert_eq!(who, 1, "the nearer face is first");
        let called = Called {
            open: false,
            why: None,
        };
        let line = HearingLine {
            who: Some(who),
            face: Some(face),
            ..heard_line("l1".into(), "hello", called, true, 10 * S)
        };
        line.check().expect("a line the contract takes");
        assert_eq!(mouths.one_during(12 * S, 13 * S), None, "before the line");
        mouths.look(&look(&[("f2", 0.9, "yes")]), 11 * S);
        assert_eq!(mouths.one_during(10 * S, 11 * S), None, "two of them spoke");
    }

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
    fn a_marked_phrase_is_told_as_it_begins_and_the_end_after_it() {
        let mark = |id: &str, at| WordMark {
            id: id.to_owned(),
            at,
        };
        let answer = Answer {
            words: " Ha! Okay.".to_owned(),
            marks: vec![mark("m1", 1), mark("m2", 5)],
            first_ms: None,
        };
        let marks = marks_of_trimmed(&answer);
        assert_eq!(marks, [mark("m1", 0), mark("m2", 4)]);
        let run = |whole: bool, wait_ms: u64| {
            let bus = Bus::new(folder(&format!("phrases-{whole}"))).unwrap();
            let mut read = bus
                .subscribe_typed(VoicePhrase::TOPIC, "test", VoicePhrase::TYPE)
                .unwrap();
            let mut out = bus
                .publisher_declared(VoicePhrase::TOPIC, &VoicePhrase::declaration(), "voice")
                .unwrap();
            let (cue, cues) = std::sync::mpsc::channel();
            let begun_us = bus.now().monotonic_us;
            cue.send(PhraseCue::Begun(begun_us)).unwrap();
            std::thread::scope(|scope| {
                scope.spawn(|| tell_phrases(&bus, "l-1", &marks, cues, &mut out));
                std::thread::sleep(Duration::from_millis(wait_ms));
                cue.send(PhraseCue::Over(whole)).unwrap();
            });
            let mut told = Vec::new();
            while let Some(message) = read.recv(Duration::from_millis(50)).unwrap() {
                let said: VoicePhrase = message.parse().unwrap();
                said.check().unwrap();
                assert_eq!(said.of, "l-1");
                let after = said.mark.is_some().then(|| said.at_us - begun_us);
                told.push((said.mark, after, said.ended));
            }
            told
        };
        assert_eq!(
            run(true, 600),
            [
                (Some("m1".to_owned()), Some(0), None),
                (Some("m2".to_owned()), Some(280_000), None),
                (None, None, Some(PhrasesEnd::Done)),
            ]
        );
        assert_eq!(
            run(false, 100),
            [
                (Some("m1".to_owned()), Some(0), None),
                (None, None, Some(PhrasesEnd::Cut)),
            ],
            "a phrase the cut came before is not told"
        );
    }

    #[test]
    fn the_stream_gets_its_own_scripted_model_and_the_minds_command_line() {
        let dir = folder("thought");
        let model = thought_model(&dir, None, None).unwrap();
        let settings: Value =
            serde_json::from_str(&std::fs::read_to_string(&model.second_config).unwrap()).unwrap();
        assert_eq!(model.second_config, dir.join("brain/thought.json"));
        assert!(
            settings["llm_base_url"]
                .as_str()
                .unwrap()
                .starts_with("http://127.0.0.1:")
        );
        assert_eq!(
            settings["llm_credential_file"].as_str().unwrap(),
            dir.join("brain/thought.token").display().to_string()
        );
        // The mind's own files are not the stream's.
        assert!(!dir.join("brain/second.json").exists());
        assert!(thought_script(&args(&["--thought-script", "a.json"])) == Some("a.json".into()));
        assert!(thought_script(&args(&["--mind-script", "a.json"])).is_none());

        let bin = folder("thought-bin");
        let line = thought(&bin, Path::new("/bus"), &model).unwrap_err();
        assert!(line.contains("no pai-thought beside pai-sim"), "{line}");
        std::fs::write(bin.join(THOUGHT_PROGRAM), "").unwrap();
        let part = thought(&bin, Path::new("/bus"), &model).unwrap();
        // The robot's own door line with the stand-in's scheme and host: never the relay from here.
        let base = settings["llm_base_url"].as_str().unwrap();
        let models = dir.join("brain/thought.models");
        assert_eq!(
            part.args,
            args(&[
                "--bus-root",
                "/bus",
                "--second-config",
                &model.second_config.display().to_string(),
                "--models",
                &models.display().to_string(),
            ])
        );
        let path = door_path().unwrap();
        assert_eq!(
            std::fs::read_to_string(&models).unwrap(),
            format!(
                "pai-thought {} {}{path}\n",
                settings["llm_model"].as_str().unwrap(),
                base.strip_suffix("/v1").unwrap()
            )
        );
        assert_eq!(format!("{path}/chat/completions"), RELAY_CHAT);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn the_minds_chat_door_is_on_loopback_only() {
        assert_eq!(mind_address(&args(&[])).unwrap(), None);
        for given in ["127.0.0.1:9100", "[::1]:9100"] {
            let address = mind_address(&args(&["--mind-listen", given])).unwrap();
            assert_eq!(address, Some(given.parse().unwrap()));
        }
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
        let mut expression = words(&["serve"]);
        on_scene_clock("pai-expression", &mut expression, Some(clock));
        assert_eq!(
            expression,
            [
                "serve",
                "--clock-file",
                "/l/scene-clock",
                "--boot-id",
                "pai-sim-scene"
            ]
        );
        let mut learn = words(&["--bus-root", "/b"]);
        on_scene_clock("pai-learn", &mut learn, Some(clock));
        assert_eq!(
            learn,
            [
                "--bus-root",
                "/b",
                "--clock-file",
                "/l/scene-clock",
                "--boot-id",
                "pai-sim-scene"
            ]
        );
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
            ("pai-gate", include_str!("../../gate/src/main.rs")),
            ("pai-mind", include_str!("../../mind/src/main.rs")),
            ("pai-call", include_str!("../../call/src/main.rs")),
            ("pai-body", include_str!("../../body/src/bin/pai-body.rs")),
            ("pai-light", include_str!("../../light/src/main.rs")),
            ("pai-memory", include_str!("../../memory/src/main.rs")),
            ("pai-thought", include_str!("../../thought/src/main.rs")),
            (
                "pai-expression",
                include_str!("../../expression/src/main.rs"),
            ),
            ("pai-act", include_str!("../../act/src/main.rs")),
            ("pai-learn", include_str!("../../learn/src/main.rs")),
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
        // The mind takes its asks on the host's clock, on a scene too.
        let asks = Bus::new(dir.join("bus")).unwrap();
        let asked_of_mind = mind_once(&asks, true, &["I'm ", "folded."], AnswerEnd::Whole);
        let scene_us = bus.now().monotonic_us;
        let mut hearing = bus
            .subscribe_typed(HearingLine::TOPIC, "test_hearing", HearingLine::TYPE)
            .unwrap();
        let mut said = bus
            .subscribe_typed(Speech::TOPICS[1], "test_said", Speech::TYPE)
            .unwrap();
        let mut lines = bus
            .subscribe_typed(SaidLine::TOPIC, "test_line", SaidLine::TYPE)
            .unwrap();
        called_by(&bus, by_name);
        {
            let (bus, say) = (bus.clone(), say.clone());
            std::thread::spawn(move || hand_over(&bus, &asks, &say));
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
        // Said once, when the hand-over listens: said again, it is a newer line, which takes the first one's place.
        let up_by = Instant::now() + Duration::from_secs(5);
        while bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty() {
            assert!(Instant::now() < up_by, "the hand-over never came up");
            std::thread::sleep(Duration::from_millis(10));
        }
        heard.publish_json(bus.now().monotonic_us, &line).unwrap();
        let begun = said
            .recv(Duration::from_secs(10))
            .unwrap()
            .expect("voice/said");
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
        let asked = asked_of_mind.join().unwrap();
        assert_eq!(asked.words, "Hey Lamp, are you standing?");
        assert_eq!(asked.called.why, Some(CalledWhy::Name));
        assert_eq!(asked.start_us, scene_us, "the scene's time, which stands");
        // The same line, under the same id, was on `hearing/line` with its words; and one said while the mind is not there to
        // answer, called by nobody, is said all the same.
        let told = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(told.header.clock.as_deref(), Some(crate::scene::BOOT_ID));
        let told: HearingLine = told.parse().unwrap();
        assert_eq!(told.line, asked.line);
        assert_eq!(told.words.as_deref(), Some("Hey Lamp, are you standing?"));
        assert!(told.r#final && told.check().is_ok());
        assert!(!told.called.open, "nobody has judged it yet");
        assert_eq!(told.opened, Some(OpenedBy::Person));
        // A line longer than `hearing/line` takes is passed over, and the next one is heard as ever.
        let long = Speech {
            text: "word ".repeat(1_000),
            ..line.clone()
        };
        heard.publish_json(bus.now().monotonic_us, &long).unwrap();
        let aside = Speech {
            text: "pass me the salt".into(),
            ..line
        };
        heard.publish_json(bus.now().monotonic_us, &aside).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        let told = loop {
            assert!(Instant::now() < until, "not said while the mind was asked");
            if let Some(message) = hearing.recv(Duration::from_millis(100)).unwrap() {
                let told: HearingLine = message.parse().unwrap();
                if told.words.as_deref() == Some("pass me the salt") {
                    break told;
                }
            }
        };
        assert!(!told.called.open);
        // With the privacy slide closed nothing is heard: the line is on no topic of the stream's.
        let mut privacy = bus
            .publisher_declared(
                MicrophonePrivacy::TOPIC,
                &MicrophonePrivacy::declaration(),
                "voice",
            )
            .unwrap();
        let lease = MicrophonePrivacy {
            stamp: pai_msgs::ClockStamp {
                clock_id: crate::scene::BOOT_ID.into(),
                at_us: scene_us,
                sequence: 1,
            },
            session_id: "0123456789abcdef".into(),
            controller_boot: "0123456789abcdef0123456789abcdef".into(),
            microphone_generation: 1,
            observed_us: scene_us,
            expires_at_us: scene_us + 50_000,
            permitted: false,
            physical_muted: Some(true),
            no_slide: false,
        };
        privacy.publish_json(scene_us, &lease).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        while hearing.recv(Duration::ZERO).unwrap().is_some() {}
        heard.publish_json(bus.now().monotonic_us, &aside).unwrap();
        assert!(
            hearing.recv(Duration::from_millis(600)).unwrap().is_none(),
            "heard with the slide closed"
        );
        let asked: Value = serde_json::from_str(sayer.join().unwrap().trim()).unwrap();
        assert_eq!(asked["text"], "I'm folded.");
        let _ = std::fs::remove_dir_all(&dir);
    }

    const WINDOW: Called = Called {
        open: true,
        why: Some(CalledWhy::Window),
    };

    /// `pai-call` as these tests need it: each line's verdict, `judge`d from its words. A stop or a pause is said first, and
    /// the settled verdict after it.
    fn called_by(bus: &Bus, judge: fn(&str) -> (Option<CalledWhy>, Option<CallKind>)) {
        let mut lines = bus
            .subscribe_typed(HearingLine::TOPIC, "test_call", HearingLine::TYPE)
            .unwrap();
        let mut call = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        call.stamp_monotonic_clock();
        let bus = bus.clone();
        std::thread::spawn(move || {
            while let Ok(message) = lines.recv(Duration::from_millis(100)) {
                let Some(message) = message else {
                    continue;
                };
                let line: HearingLine = message.parse().unwrap();
                let (why, kind) = judge(line.words.as_deref().unwrap_or_default());
                let act = matches!(kind, Some(CallKind::Stop | CallKind::Pause));
                for settled in [false, true] {
                    if !settled && !act {
                        continue;
                    }
                    let at_us = bus.now().monotonic_us;
                    let verdict = CallVerdict {
                        line: line.line.clone(),
                        called: Called {
                            open: why.is_some(),
                            why,
                        },
                        score: None,
                        waited_ms: 0,
                        at_us,
                        kind,
                        unsure: false,
                        settled,
                        over: Vec::new(),
                        stop_sound: false,
                        ended_us: None,
                    };
                    verdict.check().unwrap();
                    if call.publish_json(at_us, &verdict).is_err() {
                        return;
                    }
                }
            }
        });
    }

    /// Called by the lamp's name, whatever is asked.
    fn by_name(words: &str) -> (Option<CalledWhy>, Option<CallKind>) {
        let named = words.starts_with("Hey Lamp");
        (
            named.then_some(CalledWhy::Name),
            named.then_some(CallKind::Start),
        )
    }

    /// Only a line settled as called goes to the mind, and not one the stream took, which the mind starts on by itself.
    #[test]
    fn the_settled_verdict_says_which_lines_the_mind_is_handed() {
        let verdict = |why: Option<CalledWhy>, kind| CallVerdict {
            line: "l-1".into(),
            called: Called {
                open: why.is_some(),
                why,
            },
            score: None,
            waited_ms: 0,
            at_us: 1,
            kind,
            unsure: false,
            settled: true,
            over: Vec::new(),
            stop_sound: false,
            ended_us: None,
        };
        for why in [CalledWhy::Name, CalledWhy::Window, CalledWhy::Touch] {
            assert!(is_the_minds(&verdict(Some(why), None)), "{why:?}");
        }
        assert!(!is_the_minds(&verdict(Some(CalledWhy::ForMe), None)));
        assert!(!is_the_minds(&verdict(None, Some(CallKind::Stop))));
        assert!(!is_the_minds(&verdict(None, None)));
    }

    #[test]
    fn what_was_heard_goes_to_the_last_whole_word_with_no_spaces_counted() {
        let text = "One two. Three four! Five";
        assert_eq!(heard_of(text, 0), 0);
        assert_eq!(heard_of(text, 1_000_000 + 7 * 70_000), 3);
        assert_eq!(heard_of(text, 1_000_000 + 9 * 70_000), 7);
        assert_eq!(heard_of(text, 1_000_000 + 20 * 70_000), 17);
    }

    /// "Hey Lamp, stop." over the stand-in voice's answer: the answer is cut at once, nothing more is said, and the mind is
    /// never asked it.
    #[test]
    fn a_stop_over_the_answer_cuts_it_and_the_mind_is_not_asked() {
        let dir = crate::test_root().join(format!("lsk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bus = Bus::new(dir.join("bus")).unwrap();
        let socket = dir.join("say.sock");
        let mut said = bus
            .subscribe_typed(Speech::TOPICS[1], "test_said", Speech::TYPE)
            .unwrap();
        let mut lines = bus
            .subscribe_typed(SaidLine::TOPIC, "test_line", SaidLine::TYPE)
            .unwrap();
        // 200 characters: 15 s of the silent voice. One ask is all this mind takes.
        const LONG: &str = "Lamps began as shells and stones filled with oil, then clay, then bronze, then glass with wicks \
             and chimneys, then gas mantles in the streets, then the bulb, then the tube, and now small bright chips.";
        let asked_of_mind = mind_once(&bus, true, &[LONG], AnswerEnd::Whole);
        {
            let (bus, socket) = (bus.clone(), socket.clone());
            std::thread::spawn(move || crate::voice::serve_say(&socket, &bus, false));
        }
        let up_by = Instant::now() + Duration::from_secs(5);
        while !socket.exists() {
            assert!(Instant::now() < up_by, "no say socket");
            std::thread::sleep(Duration::from_millis(10));
        }
        called_by(&bus, |words| match words {
            "Hey Lamp, stop." => (None, Some(CallKind::Stop)),
            _ => by_name(words),
        });
        {
            let (bus, socket) = (bus.clone(), socket.clone());
            std::thread::spawn(move || hand_over(&bus, &bus, &socket));
        }
        let mut heard = bus
            .publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")
            .unwrap();
        while bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty() {
            assert!(Instant::now() < up_by, "the hand-over never listened");
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut hear = |text: &str| {
            let line = Speech {
                text: text.into(),
                finished: true,
                locale: None,
                request: None,
            };
            heard.publish_json(bus.now().monotonic_us, &line).unwrap();
        };
        hear("Hey Lamp, tell me about the history of lamps.");
        let begun = said
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("voice/said");
        assert_eq!(begun.parse::<Speech>().unwrap().text, LONG);
        std::thread::sleep(Duration::from_millis(300));
        let stopped = Instant::now();
        hear("Hey Lamp, stop.");
        let mut reply = || {
            let line = lines
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("voice/line");
            line.parse::<SaidLine>().unwrap()
        };
        let cut = reply();
        assert!(cut.cut && cut.text == LONG, "{cut:?}");
        // At once here, by `pai-call`'s verdict; 15 s if it weren't cut. A busy machine's slow bus writes
        // took 2 s of it (23 Dec).
        assert!(
            stopped.elapsed() < Duration::from_secs(5),
            "{:?}",
            stopped.elapsed()
        );
        let more = said.recv(Duration::from_millis(500)).unwrap();
        assert!(more.is_none(), "nothing is said after a stop");
        let asked = asked_of_mind.join().unwrap();
        assert_eq!(asked.words, "Hey Lamp, tell me about the history of lamps.");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "Hey Lamp, stop." before the answer began: the mind is told to stop, that answer is never said, and the newer line is
    /// answered (sim-2 on #12593: under load the old answer was spoken after the stop).
    #[test]
    fn a_newer_line_before_the_answer_begins_takes_its_place() {
        use pai_bus::service::{Caller, Server, Writer};
        let dir = crate::test_root().join(format!("nl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bus = Bus::new(dir.join("bus")).unwrap();
        let socket = dir.join("say.sock");
        let mut said = bus
            .subscribe_typed(Speech::TOPICS[1], "test_said", Speech::TYPE)
            .unwrap();
        let serve = |service: &str, stem: &str| {
            let caller = Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-voice.service".into()),
            };
            let from = [Writer::new("pai-voice.service", "root")];
            Server::bind_private_for_test(&bus, service, stem, "mind", &from, caller).unwrap()
        };
        let mut takes = serve(MindHearRequest::SERVICE, MindHearRequest::STEM);
        let mut gives = serve(MindWordsRequest::SERVICE, MindWordsRequest::STEM);
        let (asked_for, first_asked) = std::sync::mpsc::channel();
        // A mind still writing its first answer until it is told to stop, then one that answers at once.
        let mind = std::thread::spawn(move || {
            let within = Duration::from_secs(10);
            let mut stopped = Vec::new();
            for n in 0..2 {
                let request = takes.recv(within).unwrap().expect("a line");
                let taken = json!({"accepted": true});
                takes.reply(request, Ok(taken)).unwrap();
                loop {
                    let request = gives.recv(within).unwrap().expect("an ask for its words");
                    let ask: MindWordsRequest =
                        serde_json::from_value(request.body.clone()).unwrap();
                    let _ = asked_for.send(());
                    let ended = match n {
                        0 => ask.stop.then_some(AnswerEnd::Cut),
                        _ => Some(AnswerEnd::Whole),
                    };
                    let words = match (n, ask.from) {
                        (0, 0) => vec!["Lamps began as shells.".to_owned()],
                        (0, _) => Vec::new(),
                        _ => vec!["All right.".to_owned()],
                    };
                    std::thread::sleep(Duration::from_millis(20));
                    let over = ended.is_some();
                    let reply = serde_json::to_value(MindWordsReply {
                        words,
                        marks: Vec::new(),
                        ended,
                        why: None,
                        back_at: None,
                    })
                    .unwrap();
                    gives.reply(request, Ok(reply)).unwrap();
                    if over {
                        stopped.push(ask.stop);
                        break;
                    }
                }
            }
            stopped
        });
        {
            let (bus, socket) = (bus.clone(), socket.clone());
            std::thread::spawn(move || crate::voice::serve_say(&socket, &bus, false));
        }
        called_by(&bus, by_name);
        {
            let (bus, socket) = (bus.clone(), socket.clone());
            std::thread::spawn(move || hand_over(&bus, &bus, &socket));
        }
        let mut heard = bus
            .publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")
            .unwrap();
        let up_by = Instant::now() + Duration::from_secs(5);
        while !socket.exists() || bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty() {
            assert!(
                Instant::now() < up_by,
                "the voice and the hand-over never came up"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut hear = |text: &str| {
            let line = Speech {
                text: text.into(),
                finished: true,
                locale: None,
                request: None,
            };
            heard.publish_json(bus.now().monotonic_us, &line).unwrap();
        };
        hear("Hey Lamp, tell me about the history of lamps.");
        first_asked.recv_timeout(Duration::from_secs(5)).unwrap();
        hear("Hey Lamp, stop.");
        let begun = said
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("voice/said");
        assert_eq!(begun.parse::<Speech>().unwrap().text, "All right.");
        assert_eq!(mind.join().unwrap(), [true, false]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `pai-call`'s pause cuts the stand-in voice's answer at once with nothing said back, and the next line goes to the mind with
    /// how much of it was heard.
    #[test]
    fn a_pause_cuts_the_answer_and_the_next_line_says_what_was_heard() {
        let dir = crate::test_root().join(format!("lwk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bus = Bus::new(dir.join("bus")).unwrap();
        let socket = dir.join("say.sock");
        let mut said = bus
            .subscribe_typed(Speech::TOPICS[1], "test_said", Speech::TYPE)
            .unwrap();
        let mut lines = bus
            .subscribe_typed(SaidLine::TOPIC, "test_line", SaidLine::TYPE)
            .unwrap();
        let mut hearing = bus
            .subscribe_typed(HearingLine::TOPIC, "test_hearing", HearingLine::TYPE)
            .unwrap();
        let mut turns = bus
            .subscribe_typed(HearingTurn::TOPIC, "test_turn", HearingTurn::TYPE)
            .unwrap();
        // Read as it comes: a turn is good for half a second, and a busy machine's test comes later.
        let ended = std::thread::spawn(move || {
            loop {
                let turn = turns.recv(Duration::from_secs(30)).unwrap().unwrap();
                let turn = turn.parse::<HearingTurn>().unwrap();
                if turn.state == TurnState::Ended {
                    return turn.line;
                }
            }
        });
        const LONG: &str =
            "Lamps began as shells and stones. They were filled with oil. Then came the bulb.";
        let asked_of_mind = mind_once(&bus, true, &[LONG], AnswerEnd::Whole);
        {
            let (bus, socket) = (bus.clone(), socket.clone());
            std::thread::spawn(move || crate::voice::serve_say(&socket, &bus, false));
        }
        let up_by = Instant::now() + Duration::from_secs(5);
        // Its file is there a moment before it takes a connection.
        while UnixStream::connect(&socket).is_err() {
            assert!(Instant::now() < up_by, "no say socket");
            std::thread::sleep(Duration::from_millis(10));
        }
        called_by(&bus, |words| match words {
            "wait" => (None, Some(CallKind::Pause)),
            "go on" => (Some(CalledWhy::Window), None),
            _ => by_name(words),
        });
        {
            let (bus, socket) = (bus.clone(), socket.clone());
            std::thread::spawn(move || hand_over(&bus, &bus, &socket));
        }
        let mut heard = bus
            .publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")
            .unwrap();
        while bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty() {
            assert!(Instant::now() < up_by, "the hand-over never listened");
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut hear = |text: &str| {
            let line = Speech {
                text: text.into(),
                finished: !text.is_empty(),
                locale: None,
                request: None,
            };
            heard.publish_json(bus.now().monotonic_us, &line).unwrap();
        };
        // The line begins half a second before its words: it is open under its id until they come.
        let began = bus.now().monotonic_us;
        hear("");
        let open = loop {
            if let Some(turn) = bus.latest(HearingTurn::TOPIC).unwrap() {
                break turn.parse::<HearingTurn>().unwrap();
            }
            assert!(Instant::now() < up_by + Duration::from_secs(5), "no turn");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(open.state, TurnState::Speaking);
        assert!(open.since_us >= began);
        assert!(hearing.recv(Duration::from_millis(500)).unwrap().is_none());
        hear("Hey Lamp, tell me about the history of lamps.");
        let begun = said
            .recv(Duration::from_secs(30))
            .unwrap()
            .expect("voice/said");
        assert_eq!(begun.parse::<Speech>().unwrap().text, LONG);
        // `pai-call` judges a line by its turn, which ends under the line's own id.
        let line = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
        let line = line.parse::<HearingLine>().unwrap();
        assert_eq!(line.start_us, open.since_us, "from when it began");
        let line = line.line;
        assert_eq!(line, open.line, "one line, one id");
        assert_eq!(ended.join().unwrap(), line);
        let first = asked_of_mind.join().unwrap();
        assert_eq!((first.line, first.cut), (line.clone(), None));
        // Once its second sentence is under way.
        std::thread::sleep(Duration::from_millis(1_000 + 70 * 40));
        hear("wait");
        let cut = lines.recv(Duration::from_secs(10)).unwrap().unwrap();
        let cut = cut.parse::<SaidLine>().unwrap();
        assert!(cut.cut && cut.text == LONG, "{cut:?}");
        let back = said.recv(Duration::from_millis(500)).unwrap();
        assert!(back.is_none(), "nothing said back");
        let asked_of_mind = mind_once(&bus, true, &["Then came the bulb."], AnswerEnd::Whole);
        hear("go on");
        let next = asked_of_mind.join().unwrap();
        assert_eq!(next.words, "go on");
        // "Lamps began as shells and stones." has 28 characters, spaces left out, and some of the next sentence was said.
        let cut = next.cut.expect("what was heard");
        assert_eq!((cut.line, cut.unheard), (line, false));
        let whole_words = LONG.split(' ').scan(0, |all, word| {
            *all += word.chars().count();
            Some(*all)
        });
        let mut ends = whole_words.filter_map(|end| u32::try_from(end).ok());
        assert!(
            cut.heard > 28 && ends.any(|end| end == cut.heard),
            "{}",
            cut.heard
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_voices_chat_route_is_replaced_by_the_hand_over_once() {
        let mut set = vec![
            ("PAI_VOICE_ROUTE".to_owned(), "second".to_owned()),
            (CHAT_ENVIRONMENT.to_owned(), "deepseek".to_owned()),
        ];
        hand_voice_to_mind(&mut set);
        hand_voice_to_mind(&mut set);
        let chat: Vec<_> = set.iter().filter(|(n, _)| n == CHAT_ENVIRONMENT).collect();
        assert_eq!(chat, [&(CHAT_ENVIRONMENT.to_owned(), "agent".to_owned())]);
        let url: Vec<_> = set
            .iter()
            .filter(|(n, _)| n == AGENT_URL_ENVIRONMENT)
            .collect();
        assert_eq!(url.len(), 1);
        assert_eq!(url[0].1, MIND_ON_THE_BUS);
        // The very word the voice takes for it.
        let voice = include_str!("../../voice/src/second_config.rs");
        let taken = format!("pub const MIND_ON_THE_BUS: &str = \"{MIND_ON_THE_BUS}\";");
        assert!(voice.contains(&taken));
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
        let (parts, missing) = parts(&dir, &dir.join("bus"), address, &config, &dir);
        assert!(parts.is_empty());
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("no pai-mind beside pai-sim"));
        let refused = mind_for_real_voice(&dir).unwrap_err();
        assert!(refused.contains(MIND_PROGRAM) && !refused.contains('\n'));
        std::fs::write(dir.join(MIND_PROGRAM), "#!/bin/sh\n").unwrap();
        assert_eq!(mind_for_real_voice(&dir), Ok(()));
        let (parts, missing) = super::parts(&dir, &dir.join("bus"), address, &config, &dir);
        assert!(missing.is_empty());
        let bus = dir.join("bus").display().to_string();
        let config = config.display().to_string();
        let skills = dir.join("skills-tools").display().to_string();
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
                "--skills-dir",
                skills.as_str()
            ]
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

    /// A bus's folder, short enough for its sockets' names.
    fn short_folder(name: &str) -> PathBuf {
        let dir = crate::test_root().join(format!("lsm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A mind's `not allowed` tells how to build so the line is taken; any other error says nothing more.
    #[test]
    fn a_refused_hand_over_says_how_to_build_for_the_virtual_lamp() {
        assert!(refused_hint(&io::Error::other("not allowed")).contains("pai-bus/sim-paths"));
        assert_eq!(refused_hint(&io::Error::other("timed out")), "");
    }

    fn to_the_mind(line: &str, words: &str, start_us: u64) -> MindHearRequest {
        MindHearRequest {
            line: line.into(),
            words: words.into(),
            who: None,
            face: None,
            called: WINDOW,
            start_us,
            cut: None,
            earlier: Vec::new(),
            care: false,
            was: None,
            early: false,
        }
    }

    /// A stand-in mind on `bus`, as pai-mind serves the voice: it takes one line, or is busy, then gives `pieces` one an ask, the
    /// last with `ended`. It gives back the line it was asked.
    fn mind_once(
        bus: &Bus,
        takes: bool,
        pieces: &'static [&'static str],
        ended: AnswerEnd,
    ) -> std::thread::JoinHandle<MindHearRequest> {
        use pai_bus::service::{Caller, Server, Writer};
        let serve = |service: &str, stem: &str| {
            Server::bind_private_for_test(
                bus,
                service,
                stem,
                "mind",
                // The product's caller is `pai-voice.service`; `root` is a user every test machine has.
                &[Writer::new("pai-voice.service", "root")],
                Caller {
                    pid: 1,
                    uid: 0,
                    unit: Some("pai-voice.service".into()),
                },
            )
            .unwrap()
        };
        let mut hear = serve(MindHearRequest::SERVICE, MindHearRequest::STEM);
        let mut words = serve(MindWordsRequest::SERVICE, MindWordsRequest::STEM);
        std::thread::spawn(move || {
            let within = Duration::from_secs(20);
            let request = hear.recv(within).unwrap().expect("a line");
            let line: MindHearRequest = serde_json::from_value(request.body.clone()).unwrap();
            line.check().unwrap();
            let reply = MindHearReply {
                accepted: takes,
                why: (!takes).then(|| MindHearReply::BUSY.to_owned()),
            };
            hear.reply(request, Ok(serde_json::to_value(reply).unwrap()))
                .unwrap();
            if !takes {
                return line;
            }
            let mut given = 0;
            loop {
                let request = words.recv(within).unwrap().expect("an ask for its words");
                let ask: MindWordsRequest = serde_json::from_value(request.body.clone()).unwrap();
                assert_eq!(
                    (ask.line.as_str(), ask.from as usize, ask.stop),
                    (line.line.as_str(), given, false)
                );
                let piece: Vec<String> = pieces
                    .iter()
                    .skip(given)
                    .take(1)
                    .map(|p| (*p).to_owned())
                    .collect();
                given += piece.len();
                let last = given == pieces.len();
                let reply = MindWordsReply {
                    words: piece,
                    marks: Vec::new(),
                    ended: last.then_some(ended),
                    why: None,
                    back_at: None,
                };
                words
                    .reply(request, Ok(serde_json::to_value(reply).unwrap()))
                    .unwrap();
                if last {
                    return line;
                }
            }
        })
    }

    #[test]
    fn a_line_goes_to_the_mind_by_mind_hear_and_its_words_come_by_mind_words() {
        let dir = short_folder("ask");
        let bus = Bus::new(&dir).unwrap();
        let mind = mind_once(&bus, true, &["I'm ", "folded."], AnswerEnd::Whole);
        let answer = ask_mind(&bus, &to_the_mind("l-1", "are you standing?", 7)).unwrap();
        assert_eq!(answer.words, "I'm folded.");
        assert!(answer.first_ms.is_some());
        let asked = mind.join().unwrap();
        assert_eq!(
            (asked.words.as_str(), asked.start_us),
            ("are you standing?", 7)
        );
        assert_eq!(
            asked.called,
            Called {
                open: true,
                why: Some(CalledWhy::Window)
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Nothing said by choice is an answer; a busy mind, or one that failed before a word, is an error.
    #[test]
    fn a_mind_that_refuses_or_fails_is_an_error_not_an_empty_answer() {
        for (takes, pieces, ended, expected) in [
            (true, &[][..], AnswerEnd::Whole, Ok("")),
            (true, &[][..], AnswerEnd::Failed, Err("no words")),
            (true, &["Half an"][..], AnswerEnd::Failed, Ok("Half an")),
            (false, &[][..], AnswerEnd::Whole, Err("busy")),
        ] {
            let dir = short_folder("refuse");
            let bus = Bus::new(&dir).unwrap();
            let mind = mind_once(&bus, takes, pieces, ended);
            match (
                ask_mind(&bus, &to_the_mind(&own_id(), "hello", 1)),
                expected,
            ) {
                (Ok(answer), Ok(words)) => assert_eq!(answer.words, words),
                (Err(error), Err(why)) => assert!(error.to_string().contains(why), "{error}"),
                (other, _) => panic!("{takes} {pieces:?} {ended:?}: {other:?}"),
            }
            mind.join().unwrap();
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
