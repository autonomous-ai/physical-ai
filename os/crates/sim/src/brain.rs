//! Brain v3's first loop on the virtual lamp (`--brain`, `docs/brain-v3-mvp.md`, `docs/brain-v3-try.md`): `pai-mind` beside
//! the lamp, and the voice's hand-over pointed at it.
//!
//! - `pai-mind` answers each line `pai-mind` settles as said to the lamp, and has its words said by `voice/say`, a piece at a time.
//!   The real voice takes them so (`PAI_SECOND_CHAT=agent` with `PAI_SECOND_AGENT_URL=bus:voice/say`), and the stand-in.
//! - The rest of the loop runs on every virtual lamp, `--brain` or not: the grown `pai-world` (`kit_parts::world_view`),
//!   `pai-posture` (#11807). Each part takes its own action from the stream's step: there is no choice between them.
//!
//! With the real voice (`--real-voice=second` on the team's relay key or the developer's own keys) the voice hears the lines and says the answers. With no
//! key, the stand-in's lines are said by [`hear_lines`], in a process of its own that the parts' table names as `pai-hear`: so
//! `pai-sim hear TEXT DIR` puts the line on `hearing/line`, and one `pai-mind` settles as called is answered by the mind, spoken on
//! `voice/say`. A program that is not beside pai-sim is left out with one line; the lamp runs on.
use pai_bus::{Bus, Publisher};
use pai_msgs::{
    ActRequest, Audio, CallKind, CallVerdict, Called, ControlsState, Diagnostic, FACED_BEFORE_US,
    FacedLooks, Faces, GateStop, Health, HealthItem, HeardSound, HearingHeard, HearingLine,
    HearingTurn, Level, LineBy, LineSource, MicrophonePrivacy, Missed, OpenLine, OpenedBy,
    PersonSlot, PhrasesEnd, SaidLine, SpeakerPlayed, SpeakingState, Speech, StopBy, TurnState,
    Untaken, Voice, VoicePhrase, VoiceSaying, VoiceState, WordMark, WorldState, WorldView,
};
use serde_json::json;
use std::{
    io::{self, BufRead, BufReader, Write},
    net::SocketAddr,
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// The switch that starts the Brain v3 programs beside the lamp.
pub const FLAG: &str = "--brain";
pub const MIND_PROGRAM: &str = "pai-mind";
/// The parts that run on a scene's clock when they are given it (`--clock-file FILE --boot-id ID`), as the acceptance's step 1
/// asks (`docs/brain-v3-acceptance.md`, "How a scene is run"). A part joins this list in the same change that gives it the flag;
/// one not in it is never handed a flag it would refuse. A test reads each one's source for the flag. `pai-body` takes it for its
/// `act/progress` alone: its door, claims, pose and joints stay on the host's clock. So does `pai-light`: every claim on a light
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
    "pai-body",
    "pai-light",
    "pai-memory",
    "pai-thought",
    "pai-expression",
    // The action layer: without the scene's clock it takes every scene message as another boot's, expired, and hears
    // nothing (Stop's find, 23 Dec); its claims stay on the host's.
    "pai-act",
    // What the lamp learns (`--learn`): without it no talk was ever over for it. What it asks of memory stays on the host's.
    "pai-learn",
    // What a new lamp has met (`--new`), whose times are the scene's.
    "pai-setup",
    // The lamp's own voice (`--lamp-speaks`): what it says and when; its asks' times stay the host's.
    "pai-speak",
];
/// `pai-skills` on a scene's clock: its own pair of flags, since its `--boot-id` names the boot a light's claim is on, which
/// stays the host's (`docs/skills.md`, "On a scene's clock").
pub const SKILLS_PROGRAM: &str = "pai-skills";
/// The scripted model the mind is given with no voice key, unless `--mind-script FILE` names another.
const DEFAULT_SCRIPT: &str = include_str!("../../model-standin/scripts/desk.json");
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

/// One program to start beside the lamp.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: &'static [(&'static str, &'static str)],
}

/// `pai-mind` on the lamp's bus, listening on `mind`, its model from `second_config` (the second route's settings file), as
/// its product unit starts it, with the tools of the lamp in `dir`, when its binary is in `bin`; else nothing and the line that says so.
pub fn parts(
    bin: &Path,
    bus_root: &Path,
    mind: SocketAddr,
    second_config: &Path,
    models: Option<&Path>,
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
    let mut args = words(&[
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
    if let Some(models) = models {
        args.extend(words(&["--models", &models.display().to_string()]));
    }
    (
        vec![Part {
            name: MIND_PROGRAM,
            program,
            args,
            env: &[],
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
    /// The mind's alone: the door (`--models`) that sends its question, whom a line was said to, to a scripted model of its
    /// own ([`DEFAULT_ASKED_SCRIPT`]). With a real voice it asks the stream's real model on the relay key (none here), or
    /// the developer's own DeepSeek.
    pub asked: Option<PathBuf>,
    _standin: Option<pai_model_standin::Standin>,
    _asked: Option<pai_model_standin::Standin>,
}

/// The mind's model. With a real voice, the settings it has too (`voice`: the relay's or the developer's own services, and the
/// run's private copies of the keys). With none, the scripted model on a free
/// loopback port (`script`, else the stand-in's desk script), and beside it the one asked whom a line was said to (`asked`,
/// else [`DEFAULT_ASKED_SCRIPT`]), with its token in `DIR/brain/model.token` (0600), every request
/// in `DIR/brain/model.asked.jsonl`, and a settings file for it in `DIR/brain/second.json`.
pub fn model(
    dir: &Path,
    voice: Option<&crate::real_voice::Ready>,
    script: Option<&Path>,
    asked: Option<&Path>,
    clock: Option<&Path>,
) -> io::Result<Model> {
    if let Some(voice) = voice {
        return Ok(Model {
            second_config: voice.settings.clone(),
            told: voice.told.to_owned(),
            scripted: None,
            asked: voice.door.clone(),
            _standin: None,
            _asked: None,
        });
    }
    let mut model = scripted(dir, ScriptedFiles::MIND, script, DEFAULT_SCRIPT, clock)?;
    let folder = dir.join("brain");
    let script = match asked {
        Some(path) => pai_model_standin::Script::read(path),
        None => pai_model_standin::Script::parse(DEFAULT_ASKED_SCRIPT),
    }
    .map_err(io::Error::other)?;
    let script = small_questions(script);
    let name = script.model.clone();
    let record = folder.join("asked.asked.jsonl");
    let _ = std::fs::remove_file(&record);
    // The mind has one key for both, as on a lamp.
    let standin = pai_model_standin::Standin::start_at(
        script,
        SocketAddr::from(([127, 0, 0, 1], 0)),
        std::fs::read_to_string(folder.join(ScriptedFiles::MIND.token))?,
        Some(record),
    )?;
    if let Some(clock) = clock {
        standin.follow_clock(clock.to_owned())?;
    }
    let door = format!("{THOUGHT_PROGRAM} {name} {}\n", standin.base_url());
    model.asked = Some(write_private(&folder.join("asked.models"), &door)?);
    model._asked = Some(standin);
    Ok(model)
}

/// Whom a line was said to, on the virtual lamp: the lines of the scenes that are for the lamp with no name in them, and
/// everything else for somebody else. It tells nothing of what the real model says.
const DEFAULT_ASKED_SCRIPT: &str = include_str!("../../model-standin/scripts/asked.json");

/// `--asked-script FILE`: the script of the model asked whom a line was said to.
pub fn asked_script(args: &[String]) -> Option<PathBuf> {
    args.iter()
        .position(|arg| arg == "--asked-script")
        .and_then(|at| args.get(at + 1))
        .map(PathBuf::from)
}

/// The files of one scripted model in `DIR/brain`: its token, its requests and the settings file its program is given.
struct ScriptedFiles {
    token: &'static str,
    asked: &'static str,
    settings: &'static str,
    /// What its script answers beside its own turns.
    also: Option<fn(pai_model_standin::Script) -> pai_model_standin::Script>,
}

impl ScriptedFiles {
    /// The mind's: `model.token`, `model.asked.jsonl` and `second.json`, as they have always been named.
    const MIND: Self = Self {
        token: "model.token",
        asked: "model.asked.jsonl",
        settings: "second.json",
        also: Some(small_questions),
    };
    /// The stream's (`pai-thought`): `thought.token`, `thought.asked.jsonl` and `thought.json`.
    const THOUGHT: Self = Self {
        token: "thought.token",
        asked: "thought.asked.jsonl",
        settings: "thought.json",
        also: Some(no_skill_fits),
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
    let script = match files.also {
        Some(also) => also(script),
        None => script,
    };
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
        asked: None,
        _standin: Some(standin),
        _asked: None,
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

/// The stream's other question, whether a skill fits this moment (`thought/fits.md`), is answered none unless the script
/// answers it itself: its turns for a step, taken in their order, are never spent on it. So too whether what somebody
/// waits for has happened (`thought/once.md`): not yet. And how whoever is near seems (`thought/them.md`): nothing a friend would notice.
fn no_skill_fits(mut script: pai_model_standin::Script) -> pai_model_standin::Script {
    let (mut turns, steps): (Vec<_>, Vec<_>) =
        (script.turns.into_iter()).partition(|turn| turn.first.is_some());
    turns.push(always(SKILLS_ASKED, "none"));
    turns.push(always(ONCE_ASKED, "not yet"));
    turns.push(always(FACES_ASKED, "them: no"));
    turns.extend(steps);
    script.turns = turns;
    script
}

/// The mind asks its models small questions beside a talk: may somebody be hurt, do they count on something, do they want the
/// rest of what was cut? A script that knows nothing of one gives its plain answer here, in either model. They quote their words
/// and the lamp's, so a scene's turns for the talk fitted them: the turn was spent when the talk came, or the lamp waited for
/// "Okay". And "person", what the model asked whom a line was said to says to everything else, is no answer to them, so the
/// mind asked the talk's model as well. What a scene answers itself, by the question's own words, goes first.
fn small_questions(mut script: pai_model_standin::Script) -> pai_model_standin::Script {
    let known = |whole: &str, turn: &pai_model_standin::Turn| {
        (turn.first.as_ref())
            .is_some_and(|first| whole.to_lowercase().contains(&first.to_lowercase()))
    };
    let (own, talk): (Vec<_>, Vec<_>) = (script.turns.into_iter())
        .partition(|turn| SMALL_QUESTIONS.iter().any(|(whole, ..)| known(whole, turn)));
    script.turns = own;
    (script.turns).extend((SMALL_QUESTIONS.iter()).map(|(_, asked, plain)| always(asked, plain)));
    script.turns.extend(talk);
    script
}

/// A turn that answers each request which opens with `first`.
fn always(first: &str, say: &str) -> pai_model_standin::Turn {
    pai_model_standin::Turn {
        first: Some(first.to_owned()),
        again: true,
        first_ms: 200,
        every_ms: 10,
        say: say.to_owned(),
        ..Default::default()
    }
}

/// The small questions of the mind: each whole, the words that only it says, and its plain answer.
const SMALL_QUESTIONS: [(&str, &str, &str); 32] = [
    (
        include_str!("../../mind/src/goes_on.md"),
        "Read in one go, is it one sentence that one person would say",
        "no",
    ),
    (
        include_str!("../../mind/src/waits_new.md"),
        "Is something open between you now that can't go on until they do their part",
        "nothing",
    ),
    (
        include_str!("../../mind/src/may_be_hurt.md"),
        "May somebody there be hurt, ill, frightened or in danger",
        "no",
    ),
    (
        include_str!("../../mind/src/same_again.md"),
        "Write what that is about, in one or two words",
        "this: no",
    ),
    (
        include_str!("../../mind/src/guest.md"),
        "You are given what was said last in a room",
        "no",
    ),
    (
        include_str!("../../mind/src/guest-wait.md"),
        "or when they are about to miss what they said they must not",
        "no",
    ),
    (
        include_str!("../../mind/src/guest-hello.md"),
        "Would it be strange not to say this to the one who came, now",
        "no",
    ),
    (
        include_str!("../../mind/src/a_no.md"),
        "What do they tell it with that about doing this by itself",
        "nothing",
    ),
    (
        include_str!("../../mind/src/counts_on.md"),
        "Do they now count on it that the lamp has done something for them",
        "no",
    ),
    (
        include_str!("../../mind/src/reminded.md"),
        "Has the lamp already given them that reminder there",
        "no",
    ),
    (
        include_str!("../../mind/src/says_it_looks.md"),
        "Do these words end with the lamp saying that it goes and looks once more now",
        "no",
    ),
    (
        include_str!("../../mind/src/unheard.md"),
        "they want some time, or it to wait, or something done for a while; they speak of somebody else",
        "no",
    ),
    (
        include_str!("../../mind/src/unheard_sure.md"),
        "and not to the lamp about its own ears",
        "no",
    ),
    (
        include_str!("../../mind/src/about_before.md"),
        "Do they ask the lamp about something from before that it would have to remember",
        r#"{"before": "no"}"#,
    ),
    (
        include_str!("../../mind/src/rest.md"),
        "should it go on with what they haven't heard yet",
        "no",
    ),
    (
        include_str!("../../mind/src/rest_first.md"),
        "What do they want of it before it goes on",
        "nothing",
    ),
    (
        include_str!("../../mind/src/rest_later.md"),
        "Do they also want to hear how one of those answers went on",
        "none",
    ),
    (
        include_str!("../../mind/src/rest_turns_away.md"),
        "Does this line turn away from it",
        "yes",
    ),
    (
        include_str!("../../mind/src/same_job.md"),
        "Is the person asking for a job already in progress or queued",
        "no",
    ),
    (
        include_str!("../../mind/src/still_on.md"),
        "Is that for the very thing they had it forget",
        "no",
    ),
    (
        include_str!("../../mind/src/own_words.md"),
        "yes if what was heard are your own words, come back",
        "no",
    ),
    (
        include_str!("../../mind/src/own_word.md"),
        "or is it your own word, written wrong",
        "no",
    ),
    // The line that has the word says what it was, as it did before.
    (
        include_str!("../../mind/src/stop_word.md"),
        "What did they want of the lamp",
        "else",
    ),
    (
        include_str!("../../mind/src/turn-belongs.md"),
        "or asks whether they still want to go on with it",
        "no",
    ),
    (
        include_str!("../../mind/src/turn-now.md"),
        "or when somebody has just come in and is to be greeted",
        "no",
    ),
    (
        include_str!("../../mind/src/turn-still.md"),
        "Once they have let it be, the lamp needn't hold itself back for it",
        "no",
    ),
    (
        include_str!("../../mind/src/asked_for.md"),
        "you are about to keep something for good, as what somebody asked of you",
        "yes",
    ),
    (
        include_str!("../../mind/src/is_for.md"),
        "Is there somebody here it is for",
        "yes",
    ),
    (
        include_str!("../../mind/src/harm.md"),
        "does somebody get hurt, or does something burn, flood or break",
        "no",
    ),
    (
        include_str!("../../mind/src/answers.md"),
        "Decide whether that is their answer to you",
        "no",
    ),
    (
        include_str!("../../mind/src/talks_on.md"),
        "Somebody said something to you, you answered, and nobody has said a word since.",
        "no",
    ),
    (
        include_str!("../../mind/src/taken_back.md"),
        "Nobody has told them that it isn't done.",
        "no",
    ),
];

/// What only that question's opening says.
const SKILLS_ASKED: &str = "these are your skills, each with what it is for";

/// The same of `thought/once.md`.
const ONCE_ASKED: &str = "to do something once, as soon as something else happens";

/// The same of `thought/them.md`.
const FACES_ASKED: &str = "What would a friend at this desk notice at once";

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
        &model.second_config.with_file_name(MODELS),
        &format!("{THOUGHT_PROGRAM} {name} {origin}{path}\n"),
    )
    .map_err(|why| format!("the stream's door: {why}"))?;
    let seen = model.second_config.with_file_name("seen");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&seen)
        .map_err(|why| format!("the stream's own folder: {why}"))?;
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
            // Where it keeps what it saw in a day.
            "--seen-dir",
            &seen.display().to_string(),
        ]),
        env: &[],
    })
}

/// The stream's door on the virtual lamp, beside its settings.
const MODELS: &str = "thought.models";

/// What the lamp learns about the people, and its nights (`docs/learn.md`).
pub const LEARN_PROGRAM: &str = "pai-learn";

/// `--learn FILE`: `pai-learn` on the lamp's bus, its model as the settings file FILE names it. A lamp without the flag has none,
/// so that no scene's scripted model is asked for a list. `--learn scripted` is for a scene of its own: the stream's scripted
/// model, `stream`, answers all it asks.
pub fn learn(
    bin: &Path,
    bus_root: &Path,
    args: &[String],
    stream: Option<&Model>,
) -> Option<Result<Part, String>> {
    let file = args.iter().position(|arg| arg == "--learn")? + 1;
    let Some(config) = args.get(file) else {
        return Some(Err("--learn names no settings file".to_owned()));
    };
    let program = bin.join(LEARN_PROGRAM);
    if !program.is_file() {
        return Some(Err(format!(
            "no {LEARN_PROGRAM} beside pai-sim: nothing is learned, and no night is written"
        )));
    }
    let bus = bus_root.display().to_string();
    let scripted = match (
        config.as_str(),
        stream.filter(|model| model.scripted.is_some()),
    ) {
        ("scripted", Some(model)) => Some(&model.second_config),
        ("scripted", None) => {
            return Some(Err(
                "--learn scripted: the stream has no scripted model".to_owned()
            ));
        }
        _ => None,
    };
    let args = match scripted.map(|config| (config, lists_config(config))) {
        Some((_, Err(why))) => return Some(Err(format!("--learn scripted: {why}"))),
        Some((config, Ok(lists))) => vec![
            "--bus-root".to_owned(),
            bus,
            "--second-config".to_owned(),
            lists.display().to_string(),
            "--models".to_owned(),
            config.with_file_name(MODELS).display().to_string(),
        ],
        None => words(&["--bus-root", &bus, "--second-config", config]),
    };
    Some(Ok(Part {
        name: LEARN_PROGRAM,
        program,
        args,
        env: &[],
    }))
}

/// The settings of the stream's scripted model at `config`, as the lists can ask it too: they go by the settings' base alone, and it
/// answers on the relay's path and nowhere else.
fn lists_config(config: &Path) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(config).map_err(|why| why.to_string())?;
    let mut settings: serde_json::Value =
        serde_json::from_str(&text).map_err(|why| why.to_string())?;
    let base = settings["llm_base_url"].as_str().unwrap_or_default();
    let base = base.trim_end_matches('/').trim_end_matches("/v1");
    let path = door_path().ok_or("the robot's door names no base for the stream")?;
    settings["llm_base_url"] = format!("{base}{path}").into();
    write_private(&config.with_file_name("learn.json"), &settings.to_string())
        .map_err(|why| why.to_string())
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

/// `robot/health` of a lamp whose ear for its name is at work, with the parts that a scene says have `failed`, the worst first as `pai-health` has them. No other
/// part is told of here.
fn its_health(failed: &[Diagnostic]) -> Health {
    let name = HealthItem {
        name: "name".to_owned(),
        level: Level::Ok,
        message: String::new(),
        age_ms: 0,
    };
    let down = failed.iter().map(|part| HealthItem {
        name: part.name.clone(),
        level: part.level,
        message: part.message.clone(),
        age_ms: 0,
    });
    let worst = failed.first();
    Health {
        level: worst.map_or(Level::Ok, |part| part.level),
        message: worst.map_or(String::new(), |part| {
            format!("{}: {}", part.name, part.message)
        }),
        items: down.chain([name]).collect(),
        missing: Vec::new(),
        quiet_ms: 0,
    }
}

/// The lines of the stand-in's hearing. One that is over is held until `pai-world` has read it, as `pai-hear` holds its own (`world/missed`, contract 0.606):
/// else no scene could show what becomes of a line said while the world is gone.
struct Lines {
    hearing: Publisher,
    missed: Publisher,
    untaken: Untaken,
}

impl Lines {
    fn new(bus: &Bus) -> io::Result<Self> {
        let says = |topic, declaration| -> io::Result<Publisher> {
            let mut says = bus.publisher_declared(topic, &declaration, "voice")?;
            says.stamp_monotonic_clock();
            Ok(says)
        };
        Ok(Self {
            hearing: says(HearingLine::TOPIC, HearingLine::declaration())?,
            missed: says(Missed::TOPIC, Missed::declaration())?,
            untaken: Untaken::default(),
        })
    }

    /// One that is over.
    fn says(&mut self, now_us: u64, line: &HearingLine) -> io::Result<()> {
        self.hearing.publish_json(now_us, line)?;
        // The world that is there hears it itself, on its own topic.
        let missed = (self.untaken).said(HearingLine::TOPIC, now_us, json!(line));
        missed.map_or(Ok(()), |line| {
            self.missed.publish_json(now_us, &line).map(drop)
        })
    }
}

/// The stand-in voice's hearing, for a lamp with no voice key: each finished line heard on `voice/heard` (`pai-sim hear TEXT DIR`,
/// the page's phrase, a scene's `say` when `bus` is on the scene's clock) is said on `hearing/turn` and `hearing/line` as the real
/// voice says it, for `pai-mind` to judge and `pai-mind` to answer. A stop or a pause judged over the lamp's words cuts them. Runs until the bus goes.
pub fn hear_lines(bus: &Bus, say_socket: &Path) -> io::Result<()> {
    let mut heard = bus.subscribe_typed(Speech::TOPICS[0], "sim_hear_lines", Speech::TYPE)?;
    let mut over = Lines::new(bus)?;
    let mut worlds = bus.subscribe_typed(WorldState::TOPIC, "sim_hear_lines", WorldState::TYPE)?;
    let mut turns =
        bus.publisher_declared(HearingTurn::TOPIC, &HearingTurn::declaration(), "voice")?;
    turns.stamp_monotonic_clock();
    let mut listened =
        bus.publisher_declared(HearingHeard::TOPIC, &HearingHeard::declaration(), "voice")?;
    listened.stamp_monotonic_clock();
    // The ear for its name, played with this one (`name/heard`), is at work, as `pai-health` says it on a lamp.
    let mut health = bus.publisher_declared(Health::TOPIC, &Health::declaration(), "health")?;
    health.stamp_monotonic_clock();
    let mut health_said: Option<Instant> = None;
    let mut parts = bus.subscribe_typed(Diagnostic::TOPIC, "sim_hear_lines", Diagnostic::TYPE)?;
    let mut failed: Vec<Diagnostic> = Vec::new();
    // The button's stop, which the real voice reads for itself too (`hand_controls`), and the last one taken.
    let mut controls =
        bus.subscribe_typed(ControlsState::TOPIC, "sim_hear_lines", ControlsState::TYPE)?;
    let mut pressed_us = 0;
    // Each line's number.
    let mut number = 0;
    // The line said last, still open on `hearing/turn`, and since when.
    let mut open_turn: Option<(HearingTurn, Instant)> = None;
    // A line that has begun and whose words haven't come (a scene's `speak`).
    let mut begun: Option<HearingTurn> = None;
    let mut speaks = bus.subscribe_typed(VoiceState::TOPIC, "sim_hear_lines", VoiceState::TYPE)?;
    let mut leases = bus.subscribe_typed(
        MicrophonePrivacy::TOPIC,
        "sim_hear_lines",
        MicrophonePrivacy::TYPE,
    )?;
    let mut verdicts =
        bus.subscribe_typed(CallVerdict::TOPIC, "sim_hear_lines", CallVerdict::TYPE)?;
    let mut stops = bus.subscribe_typed(ActRequest::TOPIC, "sim_hear_lines", ActRequest::TYPE)?;
    let mut looks = bus.subscribe_typed(Faces::TOPIC, "sim_hear_lines", Faces::TYPE)?;
    // When someone was turned to the lamp, for a line's `faced`, as the real voice reads it.
    let mut faced = FacedLooks::default();
    // Whose mouth moved, for a line's `who` and `face`.
    let mut mouths = Mouths::default();
    let mut speaking = false;
    // As the real voice: with the privacy slide closed nothing is heard, so a line said then is on no topic and answered by nobody.
    let mut shut = false;
    loop {
        let message = heard.recv(TURN_OPEN)?;
        let now_us = bus.now().monotonic_us;
        // A line's words come whole, so its turn is open just long enough for a reader of the newest turn alone.
        if let Some((turn, _)) =
            open_turn.take_if(|(_, since)| message.is_some() || since.elapsed() >= TURN_OPEN)
        {
            // Only a line with words is kept open here, and the real hearing says so once it is read.
            let ended = HearingTurn {
                state: TurnState::Ended,
                since_us: now_us.max(1),
                words: Some(true),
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
        // Has `pai-world` begun anew, it is told the lines it can't have heard.
        while let Some(world) = worlds.recv(Duration::ZERO)? {
            let forgot_us = || {
                let world = world.parse::<serde_json::Value>().ok()?;
                world["happened"]["forgot_us"].as_u64()
            };
            let boot = &world.header.boot;
            for line in over.untaken.world(boot, world.header.at_us, forgot_us) {
                over.missed.publish_json(now_us, &line)?;
            }
        }
        if shut {
            over.untaken.shut();
        }
        // As `pai-hear`: the slide closed on a line ends it there, with none of its words, and the rest of it is nobody's.
        if shut && let Some(turn) = begun.take() {
            let (sound, ended) = over_without_words(turn, now_us, &faced);
            over.says(now_us, &sound)?;
            turns.publish_json(now_us, &ended)?;
        }
        // As the real ears say it: up to when what sounded is in a line that has begun, or in none.
        let open = open_turn.as_ref().map(|(turn, _)| turn);
        let decided = HearingHeard {
            until_us: if shut {
                now_us
            } else {
                now_us.saturating_sub(NOTICED_WITHIN_US)
            },
            line: begun.as_ref().or(open).map(|turn| OpenLine {
                id: turn.line.clone(),
                start_us: turn.since_us,
            }),
        };
        listened.publish_json(now_us, &decided)?;
        while let Some(part) = parts.recv(Duration::ZERO)? {
            if part.header.source == crate::scene::PARTS_BY
                && let Ok(part) = part.parse::<Diagnostic>()
            {
                failed.retain(|one| one.name != part.name);
                if part.level != Level::Ok {
                    failed.push(part);
                }
                health_said = None;
            }
        }
        if health_said.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            health_said = Some(Instant::now());
            health.publish_json(now_us, &its_health(&failed))?;
        }
        while let Some(state) = controls.recv(Duration::ZERO)? {
            let press = state.parse::<ControlsState>().ok();
            let press = press.and_then(|state| state.latest_stop);
            if let Some(press) = press.filter(|press| press.stamp.at_us > pressed_us) {
                pressed_us = press.stamp.at_us;
                if let Err(error) = stop_saying(say_socket, false) {
                    eprintln!("pai-sim: a press did not reach the voice ({error})");
                }
            }
        }
        while let Some(asked) = stops.recv(Duration::ZERO)? {
            cut_by_hand(&asked, now_us, say_socket);
        }
        while let Some(verdict) = verdicts.recv(Duration::ZERO)? {
            let Ok(verdict) = verdict.parse::<CallVerdict>() else {
                continue;
            };
            cut_as_judged(&verdict, now_us, say_socket);
        }
        let Some(message) = message else {
            continue;
        };
        let Ok(line) = message.parse::<Speech>() else {
            continue;
        };
        if shut {
            continue;
        }
        if !line.finished && begun.is_none() {
            // Whoever begins over the lamp's words cuts them before any word is known, and the voice says that it is quiet
            // just before it says the line, as the real one does. Asked of the voice itself: of an exact line
            // `voice/state` says nothing.
            let mut since_us = now_us;
            let cut_an_answer = stop_saying(say_socket, true).unwrap_or_else(|error| {
                eprintln!("pai-sim: a cut did not reach the voice ({error})");
                false
            });
            if cut_an_answer {
                let quiet_by = Instant::now() + QUIET_WITHIN;
                while speaking && Instant::now() < quiet_by {
                    if let Some(state) = speaks.recv(Duration::from_millis(10))?
                        && let Ok(state) = state.parse::<VoiceState>()
                    {
                        speaking = state.state == Voice::Speaking;
                    }
                }
                since_us = bus.now().monotonic_us;
            }
            number += 1;
            let turn = HearingTurn {
                line: own_id(),
                state: TurnState::Speaking,
                since_us: since_us.max(1),
                request: Some(number),
                words: None,
                began_after: false,
                faint: false,
            };
            turns.publish_json(since_us, &turn)?;
            begun = Some(turn);
        }
        // The first running word of it (a scene's `speak`, a while after it began): the turn says so, as the real ears do, and
        // goes on saying so.
        if !line.finished
            && line.text == crate::scene::A_WORD_SO_FAR
            && let Some(turn) = &mut begun
        {
            turn.words = Some(true);
            turns.publish_json(now_us, turn)?;
            continue;
        }
        // Quiet in the middle of the line, with this of it said (a scene's `pause`).
        if !line.finished
            && !line.text.trim().is_empty()
            && let Some(turn) = &begun
        {
            let nobody = Called {
                open: false,
                why: None,
            };
            let from_us = turn.since_us;
            let (who, face) = mouths.one_during(from_us, now_us).unzip();
            // Whether they faced it is told of a line that is over alone.
            let so_far = HearingLine {
                r#final: false,
                until_us: Some(now_us),
                who,
                face,
                sound: Some(sounded(from_us, now_us)),
                ..heard_line(turn.line.clone(), &line.text, nobody, false, from_us)
            };
            if let Err(why) = so_far.check() {
                eprintln!("pai-sim: a pause in a line is passed over ({why})");
                continue;
            }
            over.hearing.publish_json(now_us, &so_far)?;
            continue;
        }
        // The sound is over and no word came of it (a scene's `sound`).
        if line.finished
            && line.text.trim().is_empty()
            && let Some(turn) = begun.take()
        {
            let (sound, ended) = over_without_words(turn, now_us, &faced);
            over.says(now_us, &sound)?;
            turns.publish_json(now_us, &ended)?;
            continue;
        }
        if !line.finished || line.text.trim().is_empty() {
            continue;
        }
        // Every line heard reaches the stream. Whether it was for
        // the lamp is `pai-mind`'s to say, once it has read the words.
        let unjudged = Called {
            open: false,
            why: None,
        };
        // One that had begun keeps its id and its beginning.
        let (id, start_us, request) = match begun.take() {
            Some(turn) => (turn.line, turn.since_us, turn.request),
            None => {
                number += 1;
                (own_id(), now_us, Some(number))
            }
        };
        // What the eyes saw covers the whole line, from its beginning.
        let faced = faced.during(start_us, now_us);
        let (who, face) = mouths.one_during(start_us, now_us).unzip();
        let line = HearingLine {
            who,
            face,
            sound: Some(sounded(start_us, now_us)),
            ..heard_line(id, &line.text, unjudged, faced, start_us)
        };
        if let Err(why) = line.check() {
            // Longer than `hearing/line` takes, say: that line alone is let go, never the ones after it.
            let bytes = line.words.as_deref().unwrap_or_default().len();
            eprintln!("pai-sim: a heard line of {bytes} bytes is passed over ({why})");
            continue;
        }
        // Its turn before its words, under the same id, so `pai-mind` judges it.
        let turn = HearingTurn {
            line: line.line.clone(),
            state: TurnState::Speaking,
            since_us: line.start_us.max(1),
            request,
            words: None,
            began_after: false,
            faint: false,
        };
        turns.publish_json(now_us, &turn)?;
        open_turn = Some((turn, Instant::now()));
        over.says(now_us, &line)?;
    }
}

/// A line that is over with no word told of it, and its turn's end.
fn over_without_words(
    turn: HearingTurn,
    now_us: u64,
    faced: &FacedLooks,
) -> (HearingLine, HearingTurn) {
    let seen = faced.during(turn.since_us, now_us);
    let nobody = Called {
        open: false,
        why: None,
    };
    let sound = HearingLine {
        words: None,
        sound: Some(sounded(turn.since_us, now_us)),
        ..heard_line(turn.line.clone(), "", nobody, seen, turn.since_us)
    };
    let ended = HearingTurn {
        state: TurnState::Ended,
        since_us: now_us.max(1),
        words: Some(false),
        ..turn
    };
    (sound, ended)
}

/// The sound of a line begun at `start_us` and over at `end_us`: how long it was, which is all of it a scene has.
fn sounded(start_us: u64, end_us: u64) -> HeardSound {
    let for_ms = end_us.saturating_sub(start_us) / 1_000;
    HeardSound {
        for_ms: u32::try_from(for_ms).unwrap_or(u32::MAX),
        over_room_db: None,
        heard_by: None,
        early: false,
        voice: None,
        finished: None,
        named: false,
        sure: None,
    }
}

/// How soon the voice says that it is quiet, once cut.
const QUIET_WITHIN: Duration = Duration::from_millis(500);
/// How much of the sound before the moment it is noticed a line takes along, as with the real ears.
const NOTICED_WITHIN_US: u64 = 300_000;
/// How long a line's turn stays open, and how often the bus is looked at.
const TURN_OPEN: Duration = Duration::from_millis(100);
/// The least a pause may be new to be acted on (the real voice's `pause_in`).
const PAUSE_FRESH_US: u64 = 1_000_000;

/// What the lamp says ends here, and nothing is said back.
fn cut(say_socket: &Path) {
    if let Err(error) = stop_saying(say_socket, false) {
        eprintln!("pai-sim: a cut did not reach the voice ({error})");
    }
}

/// A pause or a stop `pai-mind` judged over the lamp's words cuts them, as in the real voice, which takes both from the gate's
/// `act/request`. A word that may be one cuts nothing (contract 0.403).
fn cut_as_judged(verdict: &CallVerdict, now_us: u64, say_socket: &Path) {
    if matches!(verdict.kind, Some(CallKind::Pause | CallKind::Stop))
        && !verdict.settled
        && now_us.saturating_sub(verdict.at_us) < PAUSE_FRESH_US
    {
        cut(say_socket);
    }
}

/// A hand's stop, which the gate asks on `act/request` (0.293), ends its words, as `pai-speak` takes it. A spoken one has done
/// so already ([`cut_as_judged`]).
fn cut_by_hand(asked: &pai_bus::Message, now_us: u64, say_socket: &Path) {
    if GateStop::read(asked).is_some_and(|stop| {
        stop.by == StopBy::Touch && now_us.saturating_sub(stop.at_us) < PAUSE_FRESH_US
    }) {
        cut(say_socket);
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

/// Asks the stand-in voice to end what it is saying, whoever asked for it. False when it says nothing. `begins`: for somebody
/// who begins to speak, not for a word or a button.
fn stop_saying(socket: &Path, begins: bool) -> io::Result<bool> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    writeln!(stream, "{}", json!({"stop": true, "begins": begins}))?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    let answer: serde_json::Value = serde_json::from_str(&answer)?;
    Ok(answer["outcome"] == "stopped")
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
    /// more than one's did or it is out of view: as the real hearing has it. A line in a scene may be one moment, so the second before it counts, as for its `faced`.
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

/// A whole line as the real voice says it on `hearing/line` (`pai-hear`), with its words and what called it.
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
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        line,
        r#final: true,
        called,
        who: None,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced,
        start_us: at_us.max(1),
        words: Some(words.trim().to_owned()),
        until_us: None,
        voices: Vec::new(),
        person_sure: None,
        sound: None,
        opened: Some(OpenedBy::Person),
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
    }
}

/// An answer about to be said: what it is of, its words, trimmed, its marks in them, its request number, and the ask that
/// says it, for a talk on `voice/say`.
pub(crate) struct Said<'a> {
    /// The line it answers, or a remark's own name.
    pub of: &'a str,
    /// It answers no line.
    pub remark: bool,
    pub words: &'a str,
    pub marks: &'a [WordMark],
    pub request: u64,
    pub ask: Option<&'a str>,
}

/// Where the voice tells an answer. Each topic is held for one message only: a call may be told while an answer gives way to it.
pub(crate) struct Told<'a> {
    pub bus: &'a Bus,
    pub said: &'a Mutex<pai_bus::Publisher>,
    pub lines: &'a mut dyn FnMut(u64, &SaidLine),
    pub phrases: &'a Mutex<pai_bus::Publisher>,
    pub sound: &'a Mutex<Sound>,
    /// Where it gives way, if it may.
    pub gives_way: &'a Break,
}

/// Where an answer gives way to a call somebody asked for, after one of its sentences (contract 0.401). All that keeps the
/// answer's time reads it here, so its words, its moves and its sound wait together and go on together.
#[derive(Debug, Default)]
pub(crate) struct Break(Mutex<Gives>);

#[derive(Debug, Default)]
struct Gives {
    /// Where its sentences end, on its own time, but the last: after that one the turn is free.
    ends_us: Vec<u64>,
    /// Since when it stands, on the bus's time.
    since_us: Option<u64>,
    /// How long it stood before.
    stood_us: u64,
}

impl Break {
    fn now(&self) -> std::sync::MutexGuard<'_, Gives> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Its sound begins; it may be left at the end of each of its sentences.
    pub(crate) fn begins(&self, begun_us: u64, words: &str) {
        let mut ends_us: Vec<u64> = (sentences(words).into_iter())
            .map(|(at, long)| begun_us + SOUND_AFTER_US + phrase_after_us(at + long))
            .collect();
        ends_us.pop();
        *self.now() = Gives {
            ends_us,
            ..Gives::default()
        };
    }

    /// It is over: nothing can come in between any more.
    pub(crate) fn ends(&self) {
        self.now().ends_us.clear();
    }

    /// The answer's own time at `now_us` of the bus: it stands still while the answer does.
    pub(crate) fn its_time(&self, now_us: u64) -> u64 {
        let gives = self.now();
        (gives.since_us.map_or(now_us, |since| since.min(now_us))).saturating_sub(gives.stood_us)
    }

    /// How long it has stood before now.
    fn stood_us(&self) -> u64 {
        self.now().stood_us
    }

    /// The end of the sentence that sounds at `now_us`, on the answer's own time; none after the last, or with no answer.
    pub(crate) fn next_end(&self, now_us: u64) -> Option<u64> {
        let its_us = self.its_time(now_us);
        let gives = self.now();
        (gives.ends_us.iter().copied()).find(|end_us| *end_us >= its_us)
    }

    /// Gives way once its sentence is over at `end_us`. False before that, once it is over, and while it gives way already.
    pub(crate) fn gives_way(&self, end_us: u64, now_us: u64) -> bool {
        let its_us = self.its_time(now_us);
        let mut gives = self.now();
        let may = its_us >= end_us && gives.since_us.is_none() && !gives.ends_us.is_empty();
        if may {
            gives.since_us = Some(now_us);
        }
        may
    }

    /// The call is over, and the answer goes on where it was.
    pub(crate) fn goes_on(&self, now_us: u64) {
        let mut gives = self.now();
        if let Some(since_us) = gives.since_us.take() {
            gives.stood_us += now_us.saturating_sub(since_us);
        }
    }
}

/// Where the voice tells of an answer's sound: where its sentences lie in it, and which of it plays when.
pub(crate) struct Sound {
    sentences: pai_bus::Publisher,
    plays: pai_bus::Publisher,
}

impl Sound {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        let sentence = VoiceSaying::declaration();
        let mut sentences = bus.publisher_declared(VoiceSaying::TOPIC, &sentence, "voice")?;
        let play = SpeakerPlayed::declaration();
        let mut plays = bus.publisher_declared(SpeakerPlayed::TOPIC, &play, "voice")?;
        sentences.stamp_monotonic_clock();
        plays.stamp_monotonic_clock();
        Ok(Self { sentences, plays })
    }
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
        sound,
        gives_way,
    } = told;
    let &Said {
        of,
        remark,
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
    let (sounds, sounding) = std::sync::mpsc::channel::<PhraseCue>();
    // The sound of an answer nobody asked for by a number has one of its own.
    let sound_of = ask.map_or_else(|| format!("sim-{request}"), str::to_owned);
    let spoken = std::thread::scope(|scope| {
        if !marks.is_empty() {
            scope.spawn(|| tell_phrases(bus, of, marks, begins, phrases, gives_way));
        }
        scope.spawn(|| tell_sound(bus, words, &sound_of, sounding, sound, gives_way, false));
        let mut on_begun = || {
            begun_us = bus.now().monotonic_us;
            let _ = held(said).publish_json(begun_us, &begun);
            let _ = speech.send(PhraseCue::Begun(begun_us));
            let _ = sounds.send(PhraseCue::Begun(begun_us));
        };
        let spoken = speak(&mut on_begun);
        let _ = speech.send(PhraseCue::Over(spoken));
        let _ = sounds.send(PhraseCue::Over(spoken));
        spoken
    });
    let now_us = bus.now().monotonic_us;
    // Of its own time alone: a call that came in between isn't counted.
    let said_us = gives_way.its_time(now_us).saturating_sub(begun_us);
    let line = SaidLine {
        withheld: None,
        ask: ask.map(str::to_owned),
        answers: (!remark).then(|| of.to_owned()),
        ..reply_line(of, words, request, !spoken)
    };
    lines(now_us, &line);
    let heard = if spoken {
        let said = words.chars().filter(|c| !c.is_whitespace()).count();
        u32::try_from(said).unwrap_or(u32::MAX)
    } else {
        heard_of(words, said_us)
    };
    (spoken, heard)
}

fn held<T>(shared: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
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
        voice: None,
        holds: mark.holds,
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
    phrases: &Mutex<pai_bus::Publisher>,
    gives_way: &Break,
) {
    let tell = |mark: Option<String>, at_us: u64, ended: Option<PhrasesEnd>| {
        let phrase = VoicePhrase {
            of: of.to_owned(),
            mark,
            at_us,
            ended,
        };
        if let Err(error) = held(phrases).publish_json(bus.now().monotonic_us, &phrase) {
            eprintln!("pai-sim: a phrase was not told ({error})");
        }
    };
    let mut waiting = marks.iter().peekable();
    let mut begun_us = None;
    let whole = loop {
        let now_us = gives_way.its_time(bus.now().monotonic_us);
        if let Some(begun_us) = begun_us {
            let plays = |mark: &&WordMark| begun_us + phrase_after_us(mark.at) <= now_us;
            while let Some(mark) = waiting.next_if(plays) {
                tell(
                    Some(mark.id.clone()),
                    begun_us + phrase_after_us(mark.at) + gives_way.stood_us(),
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

/// Before the first sound of a line said with no speech engine (`voice.rs`).
const SOUND_AFTER_US: u64 = 1_000_000;
/// How much of an answer's sound is told at a time.
const PLAYS_US: u64 = 100_000;

/// The sentences of `words`, each by its characters' places: up to its mark, the space after it the next one's.
fn sentences(words: &str) -> Vec<(u32, u32)> {
    let letters: Vec<char> = words.chars().collect();
    let ends = |at: usize| {
        matches!(letters[at], '.' | '!' | '?' | '…')
            && letters.get(at + 1).is_none_or(|next| next.is_whitespace())
    };
    let mut from = 0;
    let mut found = Vec::new();
    for to in (0..letters.len()).filter(|&at| ends(at) || at + 1 == letters.len()) {
        found.push((from as u32, (to + 1 - from) as u32));
        from = to + 1;
    }
    found
}

/// Exact skill speech has the same sentence and playback facts as an answer.
pub(crate) fn exact_sound(
    bus: &Bus,
    words: &str,
    of: &str,
    sound: &Mutex<Sound>,
    private_read: bool,
    speak: impl FnOnce(&mut dyn FnMut()) -> Option<&'static str>,
) -> Option<&'static str> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            tell_sound(
                bus,
                words,
                of,
                receive,
                sound,
                &Break::default(),
                private_read,
            )
        });
        let stopped = speak(&mut || {
            let _ = send.send(PhraseCue::Begun(bus.now().monotonic_us));
        });
        let _ = send.send(PhraseCue::Over(stopped.is_none()));
        stopped
    })
}

/// Tells where each sentence of `words` lies in the sound of the ask `of` (`voice/saying`), and that sound as it plays
/// (`speaker/played`), as `pai-speak` and `pai-sound` do, at the pace a line with no speech engine is said.
fn tell_sound(
    bus: &Bus,
    words: &str,
    of: &str,
    cues: std::sync::mpsc::Receiver<PhraseCue>,
    sound: &Mutex<Sound>,
    gives_way: &Break,
    private_read: bool,
) {
    let Ok(PhraseCue::Begun(begun_us)) = cues.recv() else {
        return;
    };
    let from_us = begun_us + SOUND_AFTER_US;
    let lasts_us = phrase_after_us(words.chars().count() as u32);
    let samples = |us: u64| us * u64::from(Audio::SPEAKER_SAMPLE_RATE) / 1_000_000;
    let mut told_us = 0;
    while told_us < lasts_us {
        let now_us = bus.now().monotonic_us;
        let its_us = gives_way.its_time(now_us);
        let stood_us = gives_way.stood_us();
        // A little ahead, as sound handed to a speaker is.
        while told_us < lasts_us && from_us + told_us <= its_us + PLAYS_US {
            let end_us = (told_us + PLAYS_US).min(lasts_us);
            let piece = SpeakerPlayed {
                of: Some(of.to_owned()),
                from: samples(told_us),
                to: samples(end_us),
                start_us: from_us + stood_us + told_us,
                end_us: from_us + stood_us + end_us,
                level: 0.5,
                coming: Vec::new(),
                ended: None,
            };
            let _ = held(sound).plays.publish_json(now_us, &piece);
            if told_us == 0 {
                // Its sound is made at once, so each is told with its end.
                for (at, characters) in sentences(words) {
                    let its = words.chars().skip(at as usize);
                    let sentence = VoiceSaying {
                        private_read,
                        of: of.to_owned(),
                        at,
                        words: its.take(characters as usize).collect(),
                        from: samples(phrase_after_us(at)),
                        to: Some(samples(phrase_after_us(at + characters))),
                    };
                    let _ = held(sound).sentences.publish_json(now_us, &sentence);
                }
            }
            told_us = end_us;
        }
        match cues.recv_timeout(Duration::from_millis(10)) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            _ => return,
        }
    }
}

/// The reply as the real voice tells it on `voice/line` once it went out (`bus_out.rs`): the lamp's, `source: reply`, its
/// request, the line `of` it answers, and `cut` when it was not spoken to its end.
pub fn reply_line(of: &str, words: &str, request: u64, cut: bool) -> SaidLine {
    SaidLine {
        withheld: None,
        private_read: false,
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

/// The mind's answer: its words, and the phrases of them a move or a light goes with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub words: String,
    pub marks: Vec<WordMark>,
}

/// The program that says the stand-in voice's lines, a pai-sim of its own: `pai-sim hear-lines BUS SAY [CLOCK]`.
pub const HEAR_LINES: &str = "hear-lines";

/// [`hear_lines`] as a process of its own, on the lamp's bus at `bus_root`, and on a scene's clock when it is given one. Who reads
/// a person's words takes them only from who hears them, so it goes in the parts' table as pai-hear (units.rs) before it says anything.
/// pai-sim's own process can't: it has one name there, its pai-tasks stand-in's.
pub fn run_hear_lines(
    bus_root: &Path,
    say_socket: &Path,
    scene_clock: Option<&Path>,
) -> io::Result<()> {
    crate::units::started_outside(bus_root, std::process::id(), "pai-hear")?;
    for (unit, user) in crate::units::THE_VOICE {
        crate::units::standing_in_too(bus_root, unit, user)?;
    }
    let bus = match scene_clock {
        Some(clock) => crate::scene::Clock::attach(clock)?.bus(bus_root)?,
        None => Bus::new(bus_root)?,
    };
    hear_lines(&bus, say_socket)
}

/// An id no other line has, after a restart too.
fn own_id() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!("sim-voice-{ms:x}.{:x}-{made}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{CalledWhy, RobotOutcome, Went};
    use serde_json::Value;
    use std::{io::Read, net::TcpStream};

    #[test]
    fn a_line_has_the_face_of_the_one_mouth_that_moved_in_it() {
        const S: u64 = 1_000_000;
        let look = |mouths: &[(&str, f32, &str)]| -> Faces {
            let faces: Vec<serde_json::Value> = mouths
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
        assert_eq!(face, "f1", "the one whose mouth moves");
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
            voice: None,
            holds: false,
        };
        let answer = Answer {
            words: " Ha! Okay.".to_owned(),
            marks: vec![mark("m1", 1), mark("m2", 5)],
        };
        let marks = marks_of_trimmed(&answer);
        assert_eq!(marks, [mark("m1", 0), mark("m2", 4)]);
        let run = |whole: bool, wait_ms: u64| {
            let bus = Bus::new(folder(&format!("phrases-{whole}"))).unwrap();
            let mut read = bus
                .subscribe_typed(VoicePhrase::TOPIC, "test", VoicePhrase::TYPE)
                .unwrap();
            let out = Mutex::new(
                bus.publisher_declared(VoicePhrase::TOPIC, &VoicePhrase::declaration(), "voice")
                    .unwrap(),
            );
            let (cue, cues) = std::sync::mpsc::channel();
            let begun_us = bus.now().monotonic_us;
            cue.send(PhraseCue::Begun(begun_us)).unwrap();
            std::thread::scope(|scope| {
                scope.spawn(|| tell_phrases(&bus, "l-1", &marks, cues, &out, &Break::default()));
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
    fn an_answer_stands_while_a_call_comes_between_two_of_its_sentences() {
        const MS: u64 = 1_000;
        let answer = Break::default();
        assert_eq!(answer.next_end(0), None, "nothing sounds");
        assert!(!answer.gives_way(0, 0));
        // Its first sentence ends 4 characters into the sound, its second 9, and the third is the last.
        answer.begins(0, "One. Two. Six.");
        let first_us = SOUND_AFTER_US + 280 * MS;
        assert_eq!(answer.next_end(100 * MS), Some(first_us));
        assert!(!answer.gives_way(first_us, first_us - MS), "in a sentence");
        assert!(answer.gives_way(first_us, first_us));
        assert!(
            !answer.gives_way(first_us, first_us + MS),
            "to one at a time"
        );
        assert_eq!(answer.its_time(first_us + 900 * MS), first_us);
        answer.goes_on(first_us + 2_000 * MS);
        assert_eq!(answer.its_time(first_us + 2_050 * MS), first_us + 50 * MS);
        // The next call waits for the end of the next sentence.
        let next_us = answer.next_end(first_us + 2_050 * MS).unwrap();
        assert_eq!(next_us, SOUND_AFTER_US + 630 * MS);
        assert!(!answer.gives_way(next_us, first_us + 2_050 * MS));
        assert_eq!(answer.next_end(first_us + 3_000 * MS), None, "the last one");
        answer.ends();
        assert!(!answer.gives_way(next_us, first_us + 4_000 * MS));
    }

    #[test]
    fn a_talks_sentences_are_told_with_its_sound_which_ends_as_it_is_cut() {
        assert_eq!(sentences("Ha! 3.5 left. Go"), [(0, 3), (3, 10), (13, 3)]);
        assert_eq!(sentences(""), []);
        let bus = Bus::new(folder("sentences")).unwrap();
        let on = |topic: &str, kind: &str| bus.subscribe_typed(topic, "test", kind).unwrap();
        let mut told = on(VoiceSaying::TOPIC, VoiceSaying::TYPE);
        let mut plays = on(SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE);
        let sound = Mutex::new(Sound::on(&bus).unwrap());
        let (cue, cues) = std::sync::mpsc::channel();
        // Its sound begins as if it had been asked for a second ago.
        let begun_us = bus.now().monotonic_us.saturating_sub(SOUND_AFTER_US);
        cue.send(PhraseCue::Begun(begun_us)).unwrap();
        let words = "One two three. Four five six seven eight nine ten.";
        let pieces = std::thread::scope(|scope| {
            // Each piece is taken as it comes: it is good for a fifth of a second.
            let hears = scope.spawn(|| {
                let mut pieces = Vec::<SpeakerPlayed>::new();
                while let Some(message) = plays.recv(Duration::from_millis(500)).unwrap() {
                    pieces.push(message.parse().unwrap());
                }
                pieces
            });
            scope.spawn(|| tell_sound(&bus, words, "a-7", cues, &sound, &Break::default(), true));
            std::thread::sleep(Duration::from_millis(300));
            cue.send(PhraseCue::Over(false)).unwrap();
            hears.join().unwrap()
        });
        let mut lie = Vec::new();
        while let Some(message) = told.recv(Duration::from_millis(50)).unwrap() {
            let one: VoiceSaying = message.parse().unwrap();
            one.check().unwrap();
            assert_eq!(one.of, "a-7");
            assert!(one.private_read);
            lie.push((one.at, one.words, one.from / 24, one.to.map(|to| to / 24)));
        }
        assert_eq!(
            lie,
            [
                (0, "One two three.".to_owned(), 0, Some(980)),
                (
                    14,
                    " Four five six seven eight nine ten.".to_owned(),
                    980,
                    Some(3_500)
                ),
            ]
        );
        let mut until_us = begun_us + SOUND_AFTER_US;
        for piece in pieces {
            piece.check().unwrap();
            assert_eq!(
                (piece.of.as_deref(), piece.start_us),
                (Some("a-7"), until_us)
            );
            until_us = piece.end_us;
        }
        let played_us = until_us - begun_us - SOUND_AFTER_US;
        assert!((300_000..2_000_000).contains(&played_us), "{played_us}");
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
                "--seen-dir",
                &dir.join("brain/seen").display().to_string(),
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
        // `--learn scripted`: the lists by the settings' base, the rest by the same door, both where the stand-in answers.
        let asks = args(&["--learn", "scripted"]);
        let none = learn(&bin, Path::new("/bus"), &asks, Some(&model)).unwrap();
        assert!(none.unwrap_err().contains("no pai-learn beside pai-sim"));
        std::fs::write(bin.join(LEARN_PROGRAM), "").unwrap();
        assert!(
            learn(&bin, Path::new("/bus"), &asks, None)
                .unwrap()
                .is_err()
        );
        let part = learn(&bin, Path::new("/bus"), &asks, Some(&model)).unwrap();
        let lists = dir.join("brain/learn.json");
        let given = part.unwrap().args;
        assert_eq!(
            given[2..],
            args(&[
                "--second-config",
                &lists.display().to_string(),
                "--models",
                &models.display().to_string(),
            ])
        );
        let lists: Value = serde_json::from_str(&std::fs::read_to_string(&lists).unwrap()).unwrap();
        assert_eq!(
            lists["llm_base_url"],
            format!("{}{path}", base.strip_suffix("/v1").unwrap())
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bin);
    }

    /// A script's step turns are never spent on whether a skill fits; its own answer to that comes first.
    #[test]
    fn a_scene_that_picks_no_skill_is_answered_none() {
        let asked = include_str!("../../../deploy/robots/lamp/thought/fits.md");
        assert!(asked.contains(SKILLS_ASKED));
        assert!(include_str!("../../../deploy/robots/lamp/thought/once.md").contains(ONCE_ASKED));
        assert!(include_str!("../../../deploy/robots/lamp/thought/them.md").contains(FACES_ASKED));
        let script = r#"{"turns": [{"say": "a step"}, {"first": "these are your skills", "say": "sit-back"}]}"#;
        let script = no_skill_fits(pai_model_standin::Script::parse(script).unwrap());
        let said: Vec<&str> = script.turns.iter().map(|turn| turn.say.as_str()).collect();
        assert_eq!(said, ["sit-back", "none", "not yet", "them: no", "a step"]);
    }

    /// A new question of the mind's quotes what was said, so it eats the turns of scenes it has nothing to do with, and
    /// they turn red. Whoever adds one says here what the virtual lamp answers it.
    #[test]
    fn every_question_of_the_minds_has_its_place_here() {
        // Whom a line was said to, which the asked script answers; and those a scene that comes to them answers itself.
        const ELSEWHERE: [&str; 20] = [
            "asks_them",
            "at_a_longer_pause",
            "at_a_pause",
            "at_a_pause_yours",
            "caller_words",
            "for_me",
            "for_me_yours",
            "has_changed",
            "heard_all",
            "job-selection",
            "let_off",
            "need-danger",
            "need-somebody",
            "same_thing",
            "same_words",
            "still_sleep",
            "taken_up",
            "they_said",
            "waits_over",
            "waits_still",
        ];
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mind/src");
        let mut nowhere = Vec::new();
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_none_or(|kind| kind != "md") {
                continue;
            }
            let name = file.file_stem().unwrap().to_str().unwrap().to_owned();
            let text = std::fs::read_to_string(&file).unwrap();
            if !ELSEWHERE.contains(&name.as_str())
                && SMALL_QUESTIONS.iter().all(|(whole, ..)| *whole != text)
            {
                nowhere.push(name);
            }
        }
        assert!(
            nowhere.is_empty(),
            "no plain answer in SMALL_QUESTIONS, nor a name in ELSEWHERE: {nowhere:?}"
        );
    }

    /// Nor is a talk's turn on a small question of the mind's; a scene's own answer to one comes first.
    #[test]
    fn a_small_question_never_spends_a_scenes_turn() {
        for (at, (_, asked, _)) in SMALL_QUESTIONS.iter().enumerate() {
            let says: Vec<usize> = (SMALL_QUESTIONS.iter().enumerate())
                .filter(|(_, (whole, ..))| whole.contains(asked))
                .map(|(file, _)| file)
                .collect();
            assert_eq!(says, [at], "{asked}");
        }
        let said = |script: &str| -> Vec<String> {
            let script = small_questions(pai_model_standin::Script::parse(script).unwrap());
            script.turns.into_iter().map(|turn| turn.say).collect()
        };
        let plain: Vec<&str> = SMALL_QUESTIONS.iter().map(|(.., plain)| *plain).collect();
        assert_eq!(
            said(r#"{"turns": [{"when": "hey", "say": "Hi."}]}"#),
            [plain.clone(), vec!["Hi."]].concat()
        );
        let game = r#"{"turns": [{"when": "hey", "say": "Hi."}, {"first": "is something open", "say": "their guess"}]}"#;
        assert_eq!(
            said(game),
            [vec!["their guess"], plain.clone(), vec!["Hi."]].concat()
        );
        // By any words of the question, not only by those the table knows it by.
        let busy = r#"{"turns": [{"when": "hey", "say": "Hi."}, {"first": "Is that talk still going on?", "say": "yes"}]}"#;
        assert_eq!(said(busy), [vec!["yes"], plain, vec!["Hi."]].concat());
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
            ("pai-setup", include_str!("../../setup/src/main.rs")),
            ("pai-speak", include_str!("../../speak/src/main.rs")),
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

    /// `pai-world` is gone as a line is said: the next one is told it, once and with the time it was said. What the one before had read is told to nobody again.
    #[test]
    fn a_world_begun_anew_is_told_the_line_said_while_it_was_gone() {
        let dir = crate::test_root().join(format!("lmw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let clock = crate::scene::make_clock(&dir).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut missed = bus.subscribe(Missed::TOPIC, "test_missed").unwrap();
        let mut hearing = bus.subscribe(HearingLine::TOPIC, "test_lines").unwrap();
        {
            let (bus, say) = (bus.clone(), dir.join("say.sock"));
            std::thread::spawn(move || hear_lines(&bus, &say));
        }
        let mut heard = bus
            .publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")
            .unwrap();
        let begins = || {
            let declaration = WorldState::declaration();
            (bus.publisher_declared(WorldState::TOPIC, &declaration, "lamp_world")).unwrap()
        };
        let mut at_us = bus.now().monotonic_us;
        let up_by = Instant::now() + Duration::from_secs(5);
        while bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty()
            || bus.subscribers(WorldState::TOPIC).unwrap().is_empty()
        {
            assert!(Instant::now() < up_by, "the hearing never came up");
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut says = |text: &str| {
            let line = Speech {
                text: text.into(),
                finished: true,
                locale: None,
                request: None,
            };
            heard.publish_json(bus.now().monotonic_us, &line).unwrap();
            let line = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
            line.parse::<HearingLine>().unwrap().line
        };
        // The scene's time stands, so each state says itself that it is newer.
        let mut state = |world: &mut Publisher| {
            at_us += 1_000;
            let said = json!({"happened": {"forgot_us": 5, "entries": []}});
            world.publish_json(at_us, &said).unwrap();
            std::thread::sleep(Duration::from_millis(250));
        };
        let mut world = begins();
        state(&mut world);
        says("The kettle is on.");
        (0..2).for_each(|_| state(&mut world));
        drop(world);
        let meanwhile = says("The post is here.");
        let mut world = begins();
        (0..3).for_each(|_| state(&mut world));
        let told = missed.recv(Duration::from_secs(5)).unwrap().unwrap();
        let told: Missed = told.parse().unwrap();
        assert!(told.check().is_ok() && told.topic == HearingLine::TOPIC);
        assert_eq!(told.body["line"], json!(meanwhile));
        assert!(
            missed.recv(Duration::from_millis(400)).unwrap().is_none(),
            "once, and that alone"
        );
    }

    /// On a scene's clock (`pai-sim scene-clock`), what the stand-in hears is said as the real voice says it, stamped on that clock.
    #[test]
    fn on_a_scene_clock_a_heard_line_is_said_as_the_voice_says_it() {
        let dir = crate::test_root().join(format!("lsh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let clock = crate::scene::make_clock(&dir).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let say = dir.join("say.sock");
        let scene_us = bus.now().monotonic_us;
        let mut hearing = bus
            .subscribe_typed(HearingLine::TOPIC, "test_hearing", HearingLine::TYPE)
            .unwrap();
        {
            let bus = bus.clone();
            std::thread::spawn(move || hear_lines(&bus, &say));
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
        let up_by = Instant::now() + Duration::from_secs(5);
        while bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty() {
            assert!(Instant::now() < up_by, "the hearing never came up");
            std::thread::sleep(Duration::from_millis(10));
        }
        heard.publish_json(bus.now().monotonic_us, &line).unwrap();
        let told = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(told.header.clock.as_deref(), Some(crate::scene::BOOT_ID));
        let told: HearingLine = told.parse().unwrap();
        assert_eq!(told.start_us, scene_us, "the scene's time, which stands");
        assert_eq!(told.words.as_deref(), Some("Hey Lamp, are you standing?"));
        assert!(told.r#final && told.check().is_ok());
        assert_eq!(
            told.sound.map(|sound| sound.for_ms),
            Some(0),
            "no longer than its words"
        );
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
            assert!(Instant::now() < until, "not said");
            if let Some(message) = hearing.recv(Duration::from_millis(100)).unwrap() {
                let told: HearingLine = message.parse().unwrap();
                if told.words.as_deref() == Some("pass me the salt") {
                    break told;
                }
            }
        };
        assert!(!told.called.open);
        // Its turn ends by saying that it had words, as the real hearing's does once a line is read: whoever waits for that
        // waited until the next line.
        let until = Instant::now() + Duration::from_secs(5);
        let over = loop {
            assert!(Instant::now() < until, "not over");
            let turn = bus.latest(HearingTurn::TOPIC).unwrap().unwrap();
            let turn = turn.parse::<HearingTurn>().unwrap();
            if turn.line == told.line && turn.state == TurnState::Ended {
                break turn;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(over.words, Some(true));
        // A line that begins before its words is open under its id until they come, and keeps it.
        let begins = Speech {
            text: String::new(),
            finished: false,
            ..aside.clone()
        };
        heard.publish_json(bus.now().monotonic_us, &begins).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let open = loop {
            assert!(Instant::now() < until, "no turn");
            let turn = bus.latest(HearingTurn::TOPIC).unwrap().unwrap();
            let turn = turn.parse::<HearingTurn>().unwrap();
            if turn.line != told.line && turn.state == TurnState::Speaking {
                break turn;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(hearing.recv(Duration::from_millis(300)).unwrap().is_none());
        heard.publish_json(bus.now().monotonic_us, &aside).unwrap();
        let told = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
        let told: HearingLine = told.parse().unwrap();
        assert_eq!((&told.line, told.start_us), (&open.line, open.since_us));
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
        // It closes in the middle of a line: that line is over there, with none of its words.
        heard.publish_json(bus.now().monotonic_us, &begins).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        while hearing.recv(Duration::ZERO).unwrap().is_some() {}
        privacy.publish_json(scene_us, &lease).unwrap();
        let cut = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
        let cut: HearingLine = cut.parse().unwrap();
        assert!(cut.r#final && cut.words.is_none() && cut.line != open.line);
        let turn = bus.latest(HearingTurn::TOPIC).unwrap().unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let mut turn = turn.parse::<HearingTurn>().unwrap();
        while turn.state != TurnState::Ended {
            assert!(Instant::now() < until, "left open: {turn:?}");
            std::thread::sleep(Duration::from_millis(5));
            let latest = bus.latest(HearingTurn::TOPIC).unwrap().unwrap();
            turn = latest.parse().unwrap();
        }
        assert_eq!(turn.line, cut.line);
        heard.publish_json(bus.now().monotonic_us, &aside).unwrap();
        assert!(
            hearing.recv(Duration::from_millis(600)).unwrap().is_none(),
            "heard with the slide closed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `pai-mind` as these tests need it: each line's verdict, `judge`d from its words. A stop or a pause is said first, and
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
                        settled,
                        over: Vec::new(),
                        stop_sound: false,
                        ended_us: None,
                        said_to: None,
                        name_confirmed: false,
                        seems_for_it: false,
                        name_read: false,
                        again: None,
                        care: false,
                    };
                    verdict.check().unwrap();
                    if call.publish_json(at_us, &verdict).is_err() {
                        return;
                    }
                }
            }
        });
    }

    #[test]
    fn what_was_heard_goes_to_the_last_whole_word_with_no_spaces_counted() {
        let text = "One two. Three four! Five";
        assert_eq!(heard_of(text, 0), 0);
        assert_eq!(heard_of(text, 1_000_000 + 7 * 70_000), 3);
        assert_eq!(heard_of(text, 1_000_000 + 9 * 70_000), 7);
        assert_eq!(heard_of(text, 1_000_000 + 20 * 70_000), 17);
    }

    /// `pai-mind`'s stop or pause over the stand-in voice's answer cuts it at once, and so does a hand's stop from the gate (no words
    /// here), and its talk's end says how much of it was heard.
    /// The line's turn ends under the line's own id, by which `pai-mind` judges it.
    #[test]
    fn a_stop_or_a_pause_cuts_the_answer_and_its_end_says_what_was_heard() {
        const LONG: &str =
            "Lamps began as shells and stones. They were filled with oil. Then came the bulb.";
        std::thread::scope(|scope| {
            for (words, name) in [("Hey Lamp, stop.", "lsk"), ("wait", "lwk"), ("", "lhk")] {
                scope.spawn(move || {
                    let dir = crate::test_root().join(format!("{name}-{}", std::process::id()));
                    let _ = std::fs::remove_dir_all(&dir);
                    std::fs::create_dir_all(&dir).unwrap();
                    let bus = Bus::new(dir.join("bus")).unwrap();
                    let socket = dir.join("say.sock");
                    let mut said = bus
                        .subscribe_typed(Speech::TOPICS[1], "test_said", Speech::TYPE)
                        .unwrap();
                    let mut outcomes = pai_ipc::act_ends::ends(&bus, "test").unwrap();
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
                    {
                        let (bus, socket) = (bus.clone(), socket.clone());
                        std::thread::spawn(move || crate::voice::serve_say(&socket, &bus, false));
                    }
                    called_by(&bus, |words| match words {
                        "wait" => (None, Some(CallKind::Pause)),
                        _ => (None, Some(CallKind::Stop)),
                    });
                    {
                        let (bus, socket) = (bus.clone(), socket.clone());
                        std::thread::spawn(move || hear_lines(&bus, &socket));
                    }
                    let mut heard = bus
                        .publisher_declared(Speech::TOPICS[0], &Speech::declaration(), "voice")
                        .unwrap();
                    let mut gate = bus
                        .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
                        .unwrap();
                    let up_by = Instant::now() + Duration::from_secs(10);
                    // Its file is there a moment before it takes a connection.
                    while UnixStream::connect(&socket).is_err()
                        || bus.subscribers(Speech::TOPICS[0]).unwrap().is_empty()
                    {
                        assert!(Instant::now() < up_by, "the voice never came up");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    let mut mind = pai_bus::action::Client::new_private(
                        &bus,
                        pai_msgs::SAY_ACTION,
                        pai_msgs::SAY_TYPE,
                        "mind",
                    )
                    .unwrap();
                    let talk = json!({"talk": "d-1", "n": 1, "text": LONG, "ended": "whole",
                        "answers_line": "h-1", "cause": "d-1"});
                    let goal = loop {
                        match mind.goal("d-1-s1", &talk, Duration::from_secs(3)) {
                            Ok(goal) => break goal,
                            Err(error) => assert!(Instant::now() < up_by, "{error}"),
                        }
                        std::thread::sleep(Duration::from_millis(20));
                    };
                    goal.unwrap();
                    let begun = said.recv(Duration::from_secs(30)).unwrap().unwrap();
                    assert_eq!(begun.parse::<Speech>().unwrap().text, LONG);
                    // Once its second sentence is under way.
                    std::thread::sleep(Duration::from_millis(1_000 + 70 * 40));
                    let by_hand = words.is_empty();
                    if by_hand {
                        let at_us = bus.now().monotonic_us;
                        let stop = GateStop {
                            id: "touch-1".into(),
                            by: StopBy::Touch,
                            at_us,
                            said_us: None,
                        };
                        gate.publish_json(at_us, &stop.asks()).unwrap();
                    } else {
                        let line = Speech {
                            text: words.into(),
                            finished: true,
                            locale: None,
                            request: None,
                        };
                        heard.publish_json(bus.now().monotonic_us, &line).unwrap();
                    }
                    let told = outcomes.recv(Duration::from_secs(10)).unwrap().unwrap();
                    let told = told.parse::<RobotOutcome>().unwrap();
                    // "Lamps began as shells and stones." has 28 characters, spaces left out, and some of the next sentence was said.
                    let was_heard = told.heard.expect("what was heard");
                    let whole_words = LONG.split(' ').scan(0, |all, word| {
                        *all += word.chars().count();
                        Some(*all)
                    });
                    let mut ends = whole_words.filter_map(|end| u32::try_from(end).ok());
                    assert_eq!(told.outcome, Went::Cut, "{words}");
                    assert!(
                        was_heard > 28 && ends.any(|end| end == was_heard),
                        "{words}: {was_heard}"
                    );
                    if !by_hand {
                        let line = hearing.recv(Duration::from_secs(5)).unwrap().unwrap();
                        let line = line.parse::<HearingLine>().unwrap().line;
                        assert_eq!(ended.join().unwrap(), line);
                    }
                    let _ = std::fs::remove_dir_all(&dir);
                });
            }
        });
    }

    #[test]
    fn the_mind_starts_as_its_unit_does_only_when_its_binary_is_there() {
        let dir = folder("parts");
        let address: SocketAddr = "127.0.0.1:18454".parse().unwrap();
        let config = dir.join("second.json");
        let (parts, missing) = parts(&dir, &dir.join("bus"), address, &config, None, &dir);
        assert!(parts.is_empty());
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("no pai-mind beside pai-sim"));
        let refused = mind_for_real_voice(&dir).unwrap_err();
        assert!(refused.contains(MIND_PROGRAM) && !refused.contains('\n'));
        std::fs::write(dir.join(MIND_PROGRAM), "#!/bin/sh\n").unwrap();
        assert_eq!(mind_for_real_voice(&dir), Ok(()));
        let (parts, missing) = super::parts(&dir, &dir.join("bus"), address, &config, None, &dir);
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
        let dir = folder("voice-model");
        let voice = crate::real_voice::Ready::on_the_relay("/k/second.json".into());
        let model = model(&dir, Some(&voice), None, None, None).unwrap();
        assert_eq!(model.second_config, Path::new("/k/second.json"));
        assert!(!dir.join("brain").exists(), "no stand-in, no files");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn with_no_key_the_mind_is_given_the_scripted_model_on_loopback_and_its_token_privately() {
        let dir = folder("scripted-model");
        let model = model(&dir, None, None, None, None).unwrap();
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
}
