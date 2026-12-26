//! `pai-sim`: the virtual desktop lamp's hardware edge (docs/simulator-lamp.md).
//!
//! pai-sim run DIR [--bin-dir BIN] [--listen ADDR] [--camera|--camera=always [--camera-gain N] [--camera-warp=off]] [--faces[=mouth,who] [--faces-models DIR] (real faces on the camera's picture, the page's or --camera=always's; on with --full; the weights are fetched once on first use)] [--microphone] [--controls] [--slide] [--kit[=PORT]]
//!     Starts everything in DIR (short, private, outside a world-writable
//!     folder): the simulated servo bus, the real pai-body on it, the ring,
//!     the voice and the volume, and the real pai-control; prints a pairing
//!     code on demand with `pai-sim code DIR`.
use pai_sim::units::SpawnPart as _;
use pai_sim::{
    camera::{Camera, Warp},
    mic,
    people::People,
    pty::Port,
    ring::Ring,
    senses::Senses,
    servo::Bus,
    stimuli::Stimuli,
    voice,
};
use std::{
    os::unix::{fs::symlink, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::Duration,
};

/// Every grant, as pai-control names them: the sim is a developer's own desk
/// lamp, so its pairing gives all of them unless `--grants` says fewer.
const ALL_GRANTS: &str =
    "body,light,speak,speech,look,hear,sound,skills,air,device,camera,microphone,speaker,notes";

/// A short id of the lamp's folder, so that two virtual lamps (or one made
/// again elsewhere) are two lamps to a computer's key store, not one.
fn lamp_name(dir: &Path) -> String {
    let full = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned());
    let hash = full
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
    format!("virtual-{:06x}", hash & 0xff_ffff)
}

const USAGE: &str = "usage: pai-sim scene-clock DIR [--at HH:MM (the scene's hour of the day, in the system's zone) | --at-last HH:MM (the last time that hour came: for a scene with remind)] | scene FILE DIR [--speed N] | people N DIR | hear TEXT DIR | slide open|closed DIR | hand DIR | sound music|laughter|door|footsteps DIR | touch tap|pet DIR | button press|long_press DIR | air KEY=VALUE... DIR | clap DIR | push DIR | sat MINUTES DIR (a person in front of the lamp, by hand) | pai-sim run DIR [--bin-dir BIN] [--listen ADDR] [--camera|--camera=always [--camera-gain N] [--camera-warp=off]] [--microphone] [--controls (the real pai-controls beside the lamp: controls/state, no slide)] [--slide (virtual switch and pads, DIR/slide reads open or closed)] [--pads (and its head to touch: the names of the pads touched now in DIR/pads, none for no hand)] [--kit[=PORT] (the developer kit door for pai and import pai, 127.0.0.1:8765, no pairing)] [--full (with --kit: the real memory and policy beside the lamp, and real faces on its camera)] [--tasks (a stand-in pai-tasks for agent.task: no real agent runs)] [--agent (the real agent on your relay key, OpenClaw with no command or file tool; the stand-in without a key)] [--models DIR] [--mujoco SOCKET (the servos follow a MuJoCo world, tools/mujoco)] [--mujoco-world DIR --mujoco-python PATH (pai-sim starts that world itself)] [--real-voice=second (the real pai-voice, with your team's relay key, or your own DeepSeek, Deepgram and ElevenLabs/OpenAI keys; needs --microphone) [--region CN (with =second: the voice's region file says mainland China, so its first-round limits are the China ones; sim only)]] [--brain [--mind-listen 127.0.0.1:PORT] [--mind-script FILE] [--asked-script FILE (the scripted model pai-mind asks whom a line was said to)] [--thought-script FILE (the scripted model of pai-thought, the stream, started beside the mind)] (Brain v3: pai-mind beside the lamp, and the voice's hand-over to it; docs/brain-v3-try.md)] [--new (a lamp nobody has talked with yet: the real pai-setup meeting says so on setup/meeting) [--met FILE (what it had kept when its power went in the first talk)]] [--settings (the settings' keepers, played: watching the desk and the reports are kept and said, a language or a voice is refused) [--setup-helper (those two are kept too)]] | pai-sim code DIR [--grants a,b,...] (default: every grant) | pai-sim forget-faces DIR (removes the prints and names --faces=who kept) | pai-sim kit-who BUS (the kit's eyes/who on that bus root, eyes that know nobody: the virtual lamp's) | pai-sim units started BUS PID PROGRAM (a part another launcher started, pai-schedule say, written in the parts' table in that bus root with its product unit's unit and user: the container's entry script) | pai-sim servo DIR | pai-sim speech DIR [--listen 127.0.0.1:PORT] [--engine resident|say] [--language en-US] (a local OpenAI-compatible /audio/speech in the host's voice, pcm only, for the real voice's second route; its token in DIR/speech.token; on macOS the resident synthesizer unless --engine say) | pai-sim listen DIR [--listen 127.0.0.1:PORT] [--whisper http://127.0.0.1:PORT] (a local speech-to-text socket in Deepgram's protocol, before your own whisper-server, for the real voice's second route; its token in DIR/listen.token) | pai-sim model DIR --script FILE [--listen 127.0.0.1:PORT] [--scene-clock DIR/scene-clock (waits on a desk played fast)] (Brain v3's scripted model: an OpenAI-compatible /chat/completions answering from the script, for the mind's tests; its token in DIR/model.token, every request in DIR/model.asked.jsonl) | pai-sim voice-keys (which of your voice keys are set, from the environment, a .env or the file; never a value) | pai-sim keys set NAME [--stdin] [--no-check] [--fix-mode] | keys remove NAME (an older way to put a voice key in your keys file from a hidden prompt, mode 0600; the relay key goes in a .env: PAI_RELAY_KEY=...)";

fn option(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|k| args.get(k + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "--help" || a == "-h") || args.len() == 1 {
        println!("{USAGE}");
        return;
    }
    // `scene-clock DIR`: the scene clock made ahead, so the loop and the recorder attach before a scene plays (scene.rs).
    if args.get(1).map(String::as_str) == Some("scene-clock")
        && (args.len() == 3
            || (args.len() == 5 && matches!(args[3].as_str(), "--at" | "--at-last")))
    {
        // `--at HH:MM`: the scene's hour of the day, in the system's zone, as the parts read it (`--zone system`): today's.
        // `--at-last HH:MM`: the last time that hour came, today's or yesterday's (a scene that sets a reminder).
        let last = args.get(3).is_some_and(|option| option == "--at-last");
        let at = match args.get(4) {
            None => None,
            Some(text) => {
                let Some(minute) = pai_sim::scene::minute_of_day(text) else {
                    eprintln!(
                        "pai-sim: scene-clock: {} takes HH:MM, 00:00 to 23:59, not {text}",
                        args[3]
                    );
                    std::process::exit(2);
                };
                match pai_local_time::LocalTime::zone("system") {
                    Ok(zone) => Some((minute, zone)),
                    Err(error) => {
                        eprintln!("pai-sim: scene-clock: --at needs the system's zone: {error}");
                        std::process::exit(1);
                    }
                }
            }
        };
        let dir = Path::new(&args[2]);
        let made = match &at {
            Some((minute, zone)) if last => pai_sim::scene::make_clock_at_last(dir, *minute, zone),
            at => pai_sim::scene::make_clock_at(
                dir,
                at.as_ref().map(|(minute, zone)| (*minute, zone)),
            ),
        };
        match made {
            Ok(_) => println!(
                "pai-sim: the scene clock is at {} (boot id {}{}); attach with --clock-file and --boot-id, then play with `pai-sim scene FILE DIR`",
                pai_sim::scene::clock_path(Path::new(&args[2])).display(),
                pai_sim::scene::BOOT_ID,
                args.get(4).map_or(String::new(), |hour| format!(
                    ", its day at {hour} in the system's zone"
                ))
            ),
            Err(error) => {
                eprintln!("pai-sim: scene-clock: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    // `scene FILE DIR`: a scripted person played fast as the detectors' topics, on a clock the scene moves (scene.rs).
    if args.get(1).map(String::as_str) == Some("scene") && args.len() >= 4 {
        let mut speed = None;
        let mut rest = args[4..].iter();
        while let Some(option) = rest.next() {
            match option.as_str() {
                "--speed" => match rest
                    .next()
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|s| *s > 0.0)
                {
                    Some(value) => speed = Some(value),
                    None => {
                        eprintln!(
                            "pai-sim: scene: --speed takes a number above 0 (times real time)"
                        );
                        std::process::exit(2);
                    }
                },
                other => {
                    eprintln!("pai-sim: scene: unknown option {other}; scene FILE DIR [--speed N]");
                    std::process::exit(2);
                }
            }
        }
        let began = std::time::Instant::now();
        match pai_sim::scene::run(Path::new(&args[2]), Path::new(&args[3]), speed) {
            Ok(played) => {
                println!(
                    "pai-sim: played {} s of scene in {:.2} s: {} looks, {} lines heard, {} by name, {} stood up",
                    played.length.as_secs(),
                    began.elapsed().as_secs_f64(),
                    played.looks,
                    played.lines,
                    played.names,
                    played.stood
                );
            }
            Err(error) => {
                eprintln!("pai-sim: scene: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    // `voice-keys`: which of the developer's voice keys are set, and from where; no lamp folder, never a value.
    if args.get(1).map(String::as_str) == Some("voice-keys") && args.len() == 2 {
        let (text, code) = pai_sim::keys::report(&|name| pai_env::var_os(name));
        if code == 0 {
            print!("{text}");
        } else {
            eprint!("{text}");
        }
        std::process::exit(code);
    }
    // `keys`: the voice keys file, from a hidden prompt (key_store.rs); `keys` alone is `voice-keys`. Never a value in any output.
    if args.get(1).map(String::as_str) == Some("keys") {
        let environment = |name: &str| pai_env::var_os(name);
        if args.len() == 2 {
            let (text, code) = pai_sim::keys::report(&environment);
            if code == 0 {
                print!("{text}");
            } else {
                eprint!("{text}");
            }
            std::process::exit(code);
        }
        let Some(path) = pai_sim::keys::path_from(&environment) else {
            eprintln!("pai-sim: no home folder is known (set HOME or LAMPOS_VOICE_KEYS_FILE)");
            std::process::exit(2);
        };
        let from_stdin = args.iter().any(|a| a == "--stdin");
        let mut read_key = |question: &str| {
            if from_stdin {
                pai_sim::key_store::read_line(&mut std::io::stdin().lock())
            } else {
                pai_sim::key_store::prompt(question)
            }
        };
        let (text, code) = pai_sim::key_store::command(&args[2..], &path, "curl", &mut read_key);
        if code == 0 {
            print!("{text}");
        } else {
            eprint!("{text}");
        }
        std::process::exit(code);
    }
    if let Some(done) = stimulus(&args) {
        if let Err(error) = done {
            eprintln!("pai-sim: {error}");
            std::process::exit(1);
        }
        return;
    }
    // A part the container's entry script started itself, written in the parts' table (#11774).
    if args.get(1).map(String::as_str) == Some("units") {
        let done = match &args[2..] {
            [verb, bus_root, pid, program] if verb == "started" => pid
                .parse()
                .map_err(|_| std::io::Error::other("units started: PID is a number"))
                .and_then(|pid| pai_sim::units::started_outside(Path::new(bus_root), pid, program)),
            _ => Err(std::io::Error::other(
                "usage: pai-sim units started BUS PID PROGRAM",
            )),
        };
        if let Err(error) = done {
            eprintln!("pai-sim: {error}");
            std::process::exit(1);
        }
        return;
    }
    let dir = args.get(2).map(PathBuf::from);
    let result = match (args.get(1).map(String::as_str), dir) {
        (Some("servo"), Some(dir)) => servo(&dir),
        (Some("run"), Some(dir)) => run(&dir, &args),
        (Some("code"), Some(dir)) => code(&dir, &args),
        (Some("speech"), Some(dir)) => speech(&dir, &args),
        (Some("listen"), Some(dir)) => listen(&dir, &args),
        (Some("model"), Some(dir)) => model(&dir, &args),
        (Some("forget-faces"), Some(dir)) => forget_faces(&dir),
        (Some("kit-who"), Some(bus_root)) => kit_who(&bus_root),
        // The stand-in voice's hearing, started by `run --brain` itself (brain.rs).
        (Some(pai_sim::brain::HEAR_LINES), Some(bus_root)) if args.len() >= 4 => {
            pai_sim::brain::run_hear_lines(
                &bus_root,
                Path::new(&args[3]),
                args.get(4).map(Path::new),
            )
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(error) = result {
        eprintln!("pai-sim: {error}");
        if let Some(log) = pai_sim::quiet::log() {
            pai_sim::quiet::say(&format!(
                "pai-sim: the lamp stopped: {error} (log: {})",
                log.display()
            ));
        }
        std::process::exit(1);
    }
}

/// `pai-sim kit-who BUS`: the kit's `eyes/who` on that bus root, as eyes that know nobody, until the bus ends. The virtual lamp
/// starts its bridge itself, so its entrypoint starts this beside it (#10152: the bridge asks the eyes on the bus).
fn kit_who(bus_root: &Path) -> std::io::Result<()> {
    let eyes = pai_sim::kit_stand_ins::who_on_bus(bus_root)?;
    eprintln!(
        "pai-sim: eyes/who on {} answers as eyes that know nobody",
        bus_root.display()
    );
    let _ = eyes.join();
    Ok(())
}

/// `pai-sim forget-faces DIR`: removes the prints and names `--faces=who` kept in `DIR/faces`.
fn forget_faces(dir: &Path) -> std::io::Result<()> {
    if pai_sim::who_here::forget_all(dir)? {
        eprintln!("pai-sim: the faces the lamp remembered are removed");
    } else {
        eprintln!("pai-sim: no faces were remembered here");
    }
    Ok(())
}

/// A fresh token for a local service, written to `DIR/NAME` (0600, in a 0700
/// folder made if need be) for the route's credential file: 16 random bytes.
/// `model DIR --script FILE [--listen ADDR] [--scene-clock FILE]`: Brain v3's scripted model (its
/// test rig, part 3: `pai-model-standin`), an OpenAI-compatible
/// `/chat/completions` on loopback answering from the script, for the mind
/// and the voice's second route beside a virtual lamp. Its token is written
/// to `DIR/model.token` (0600) and every request it is sent to
/// `DIR/model.asked.jsonl`, in order of arrival. Runs until stopped.
fn model(dir: &Path, args: &[String]) -> std::io::Result<()> {
    let script = option(args, "--script")
        .ok_or_else(|| std::io::Error::other("model: --script FILE is needed"))?;
    let script =
        pai_model_standin::Script::read(Path::new(&script)).map_err(std::io::Error::other)?;
    let listen = option(args, "--listen").unwrap_or_else(|| "127.0.0.1:7735".to_owned());
    let address = listen
        .parse()
        .map_err(|_| std::io::Error::other(format!("--listen {listen}: not an address")))?;
    let (token, file) = new_token(dir, "model.token")?;
    let record = dir.join("model.asked.jsonl");
    let _ = std::fs::remove_file(&record);
    let turns = script.turns.len();
    let standin =
        pai_model_standin::Standin::start_at(script, address, token, Some(record.clone()))?;
    // On a desk played fast (`pai-sim scene`, its clock in `DIR/scene-clock`): the
    // script's timing is the scene's.
    let clock = option(args, "--scene-clock");
    if let Some(clock) = &clock {
        standin.follow_clock(PathBuf::from(clock))?;
    }
    eprintln!(
        "pai-sim model: on {} (POST /chat/completions, {turns} scripted turns), token in {}, requests kept in {}, waits on {}",
        standin.base_url(),
        file.display(),
        record.display(),
        clock.as_deref().unwrap_or("real time")
    );
    loop {
        std::thread::park();
    }
}

fn new_token(dir: &Path, name: &str) -> std::io::Result<(String, PathBuf)> {
    use std::io::Read;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let mut random = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    std::io::Write::write_all(
        &mut std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)?,
        format!("{token}\n").as_bytes(),
    )?;
    Ok((token, file))
}

/// `listen DIR [--listen ADDR] [--whisper http://127.0.0.1:PORT]`: the local
/// speech-to-text socket (listen.rs) on loopback, before the developer's own
/// whisper-server, its token written to `DIR/listen.token` (0600). Runs until
/// stopped.
fn listen(dir: &Path, args: &[String]) -> std::io::Result<()> {
    let listen = option(args, "--listen").unwrap_or_else(|| "127.0.0.1:7733".to_owned());
    let address = listen
        .parse()
        .map_err(|_| std::io::Error::other(format!("--listen {listen}: not an address")))?;
    let whisper = option(args, "--whisper").unwrap_or_else(|| "http://127.0.0.1:7734".to_owned());
    let recognizer = pai_sim::listen::Whisper::at(&whisper)?;
    let listener = pai_sim::listen::bind(address)?;
    let (token, file) = new_token(dir, "listen.token")?;
    eprintln!(
        "pai-sim listen: on ws://{} (/ws/audio/transcriptions, /v1/listen; linear16 16 kHz), whisper-server at {whisper}, token in {}",
        listener.local_addr()?,
        file.display()
    );
    pai_sim::listen::serve(listener, token, std::sync::Arc::new(recognizer))
}

/// `speech DIR [--listen ADDR]`: the local text-to-speech service (speech.rs) on
/// loopback, its token written to `DIR/speech.token` (0600) for the route's
/// TTS credential file. Runs until stopped.
fn speech(dir: &Path, args: &[String]) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let listen = option(args, "--listen").unwrap_or_else(|| "127.0.0.1:7732".to_owned());
    let address = listen
        .parse()
        .map_err(|_| std::io::Error::other(format!("--listen {listen}: not an address")))?;
    let listener = pai_sim::speech::bind(address)?;
    let (token, file) = new_token(dir, "speech.token")?;
    let folder = dir.join("speech");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    // A killed run leaves its ready say's file behind: only the engine's own
    // files (`say-<pid>-<n>.wav`) are cleared, never anything else a folder of
    // that name may hold (nine's P3 on #6954).
    for entry in std::fs::read_dir(&folder)?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("say-") && name.ends_with(".wav") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    // macOS: the resident synthesizer (apple_speech.rs) unless `--engine say`;
    // it owns the main thread, so the HTTP side runs on another. Elsewhere, say.
    let engine = option(args, "--engine").unwrap_or_else(|| "resident".to_owned());
    if engine != "resident" && engine != "say" {
        return Err(std::io::Error::other(format!(
            "--engine {engine}: resident or say"
        )));
    }
    eprintln!(
        "pai-sim speech: on http://{} (POST /audio/speech, pcm), token in {}, engine {}",
        listener.local_addr()?,
        file.display(),
        if cfg!(target_os = "macos") {
            engine.as_str()
        } else {
            "say"
        }
    );
    #[cfg(target_os = "macos")]
    if engine == "resident" {
        let language = option(args, "--language").unwrap_or_else(|| "en-US".to_owned());
        let (resident, lines) = pai_sim::apple_speech::resident();
        let server = std::thread::Builder::new()
            .name("speech-http".to_owned())
            .spawn(move || {
                pai_sim::speech::serve(listener, token, std::sync::Arc::new(resident))
            })?;
        pai_sim::apple_speech::serve_on_main_thread(lines, &language)?;
        return server
            .join()
            .unwrap_or_else(|_| Err(std::io::Error::other("the speech service ended")));
    }
    pai_sim::speech::serve(
        listener,
        token,
        std::sync::Arc::new(pai_sim::speech::Say::new(folder)),
    )
}

/// `people N DIR`, `hear TEXT DIR`, `hand DIR`, `air KEY=VALUE... DIR`,
/// `clap DIR`, `push DIR`, `sat MINUTES DIR` (this sitting is that old): what a
/// person in front of the lamp does, written as a file in the lamp's folder
/// for the running lamp to take. None if `args` is not one of these.
fn stimulus(args: &[String]) -> Option<std::io::Result<()>> {
    let (what, rest) = (args.get(1)?.as_str(), &args[2..]);
    // The lamp's folder is the last word.
    let (dir, rest) = rest.split_last()?;
    let mut words = vec![what];
    words.extend(rest.iter().map(String::as_str));
    if words == ["people", "0"] {
        eprintln!(
            "pai-sim: nobody in view; person.arrived comes from `people 1` only after person.left, which needs 5 s of nobody (arrival itself wants 3 s since the last face; watch.rs)"
        );
    }
    pai_sim::stimuli::do_word(Path::new(dir), &words)
}

/// The servo bus alone, on a pty linked at `DIR/servo`.
fn servo(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut port = Port::open()?;
    let link = dir.join("servo");
    let _ = std::fs::remove_file(&link);
    symlink(&port.slave, &link)?;
    eprintln!(
        "pai-sim: servo bus on {} ({})",
        link.display(),
        port.slave.display()
    );
    port.serve(&mut found_bus(&body_counts()?)?, &link, || false)
}

/// Servos found folded at the body counts' home (lamp-fc4b's, or lamp-75c9's): base
/// yaw, shoulder, elbow, head roll, head pitch.
fn found_bus(counts: &pai_sim::servo::Counts) -> std::io::Result<Bus> {
    // The limits the servos store: a real lamp's spans around this body's home unless `PAI_SIM_SERVO_RANGES` says (README).
    let ranges = pai_sim::servo::stored_ranges_from(
        pai_env::var("PAI_SIM_SERVO_RANGES").ok().as_deref(),
        counts,
    )
    .map_err(std::io::Error::other)?;
    Ok(Bus::new(counts.found, ranges))
}

/// The body's counts: `PAI_SIM_ARM`'s, else lamp-fc4b's, or lamp-75c9's with a MuJoCo world (README).
fn body_counts() -> std::io::Result<pai_sim::servo::Counts> {
    let args: Vec<String> = std::env::args().collect();
    pai_sim::servo::counts_for(
        pai_env::var("PAI_SIM_ARM").ok().as_deref(),
        pai_sim::mujoco::asked(&args),
    )
    .map_err(std::io::Error::other)
}

/// `1,2,3` for `--home` and the like.
fn counts_arg(counts: &[u16]) -> String {
    counts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Why `pai-body` would refuse an ancestor of its lock folder, the rule of
/// `trusted_metadata` in crates/body/src/linux.rs, copied: any group or other
/// write bit (a sticky `/tmp` and a root-owned folder are NOT exempt), and an
/// owner that is neither root nor the user running it. (Its last rule, the lock
/// folder's own mode 0700, is pai-sim's own `private_dir`.)
fn ancestor_trouble(mode: u32, owner: u32, uid: u32) -> Option<&'static str> {
    if owner != 0 && owner != uid {
        Some("owned by another user")
    } else if mode & 0o022 != 0 {
        Some("writable by group or others")
    } else {
        None
    }
}

/// The first folder above (or at) `path` that `pai-body` would refuse, and why.
/// The body walks the literal path with no symlink followed (so a path with a
/// link in it fails there whatever it points to); this walks the real path, so
/// it never refuses a folder the body would take.
fn writable_ancestor(path: &Path) -> Option<(PathBuf, u32, &'static str)> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let uid = rustix::process::geteuid().as_raw();
    let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    full.ancestors().find_map(|folder| {
        let metadata = std::fs::metadata(folder).ok()?;
        let mode = metadata.permissions().mode() & 0o7777;
        ancestor_trouble(mode, metadata.uid(), uid).map(|why| (folder.to_owned(), mode, why))
    })
}

fn private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir.join("locks"))?;
    std::fs::create_dir_all(dir.join("state"))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    std::fs::set_permissions(dir.join("locks"), std::fs::Permissions::from_mode(0o700))?;
    Ok(())
}

/// What it takes to prepare the real voice again: its keys and settings. The voice is started up to three times when it ends right after
/// its start (real_voice.rs `Voice`), and each start writes the key's copy again (the voice's watcher removes it when the voice ends).
struct VoicePlan {
    keys: pai_sim::keys::Keys,
    second: bool,
    model: String,
    speaker: String,
    home: pai_sim::real_voice::KeyHome,
    dir: PathBuf,
    bin: PathBuf,
    bus_root: PathBuf,
    /// `--region CN`: written to `DIR/voice/region` after every preparation (a start makes the folder new).
    region: Option<&'static str>,
    /// The lamp has the camera grant (`--camera`): the voice is told of the stand-in eyes (eyes.rs, which run on every lamp), whose
    /// `camera/image` frames it takes a look's picture from.
    eyes: bool,
    /// pai-tasks' sockets' folder, when the real pai-tasks serves it (`--tasks-outside`): the voice hands spoken work to it.
    tasks_folder: Option<PathBuf>,
    /// The real pai-skills, pai-actions and pai-schedule run beside pai-sim (`--services-outside`, the container): only then are the voice's skills and
    /// schedule switches set, as a voice with nothing behind them would offer functions that fail.
    services_outside: bool,
    /// `--faces=...who`: the eyes on the run's bus (`eyes/who`, `eyes/known`) the voice asks to remember, forget and say who is at the lamp (who_here.rs).
    who_socket: Option<PathBuf>,
    /// The same-voice model's path, once fetched (second route); the voice is set to use it (real_voice.rs).
    same_voice: Option<PathBuf>,
    /// The real ears and name run beside the lamp: a microphone, and their programs and weights in hand.
    sounds: bool,
    /// `--full`'s pai-memory: its socket and folder.
    memory: Option<(PathBuf, PathBuf)>,
    /// The mind's address, which the voice hands each final line to (brain.rs).
    mind: Option<std::net::SocketAddr>,
}

impl VoicePlan {
    fn prepare(&self) -> std::io::Result<pai_sim::real_voice::Launch> {
        let unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        let setup = pai_sim::real_voice::Setup {
            dir: &self.dir,
            bin: &self.bin,
            bus_root: &self.bus_root,
            model: &self.model,
            speaker: &self.speaker,
            unix_ms,
            home: &self.home,
        };
        let mut launch = if self.second {
            let route = pai_sim::real_voice::second_route(&self.keys);
            let mut launch = match route.map_err(std::io::Error::other)? {
                pai_sim::real_voice::SecondRoute::Own(own) => {
                    pai_sim::real_voice::prepare_second(&setup, &own)?
                }
                pai_sim::real_voice::SecondRoute::Relay(relay) => {
                    pai_sim::real_voice::prepare_second_relay(&setup, &relay)?
                }
            };
            // The voice hands each final line to pai-mind instead of the route's own chat, on either's keys, as the product's
            // units do; listening and speech stay the route's.
            if self.mind.is_some() {
                pai_sim::brain::hand_voice_to_mind(&mut launch.set);
            }
            launch
        } else {
            let key = self
                .keys
                .gemini
                .as_ref()
                .ok_or_else(|| std::io::Error::other("no Gemini key"))?;
            pai_sim::real_voice::prepare(&setup, key)?
        };
        // The preparation made the voice's folder new: the region goes in it now, before the voice starts.
        if let Some(region) = self.region {
            pai_sim::real_voice::write_region_or_forget_key(&self.dir, region, &launch.key_home)?;
        }
        // pai-memory beside the lamp (the container's entrypoint starts the product's service and says where its socket is): the voice is told as the
        // product unit tells it, and its conversation thread is kept in the same folder, so a restart finds both.
        // With `--full`, pai-sim runs pai-memory itself (kit_parts.rs).
        let outside = |name: &str| {
            pai_env::var_os(name)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        };
        let socket = outside("PAI_SIM_MEMORY_SOCKET")
            .or_else(|| self.memory.as_ref().map(|(socket, _)| socket.clone()));
        if let Some(socket) = socket {
            launch
                .set
                .extend(pai_sim::real_voice::memory_environment(&socket));
            let folder = outside("PAI_SIM_MEMORY_DIR")
                .or_else(|| self.memory.as_ref().map(|(_, folder)| folder.clone()));
            if let Some(folder) = folder {
                let thread = folder.join("thread.json");
                launch.set.retain(|(name, _)| name != "PAI_THREAD_FILE");
                launch
                    .set
                    .push(("PAI_THREAD_FILE".to_owned(), thread.display().to_string()));
            }
        }
        // `--faces=who`: the voice asks the simulator's recognition, as it asks a lamp's eyes, to remember and forget a face.
        if let Some(socket) = &self.who_socket {
            launch.set.push((
                pai_sim::who_here::ENVIRONMENT.to_owned(),
                socket.display().to_string(),
            ));
        }
        if let Some(model) = &self.same_voice {
            launch
                .set
                .extend(pai_sim::real_voice::same_voice_environment(model));
        }
        // The voice's own say socket is the lamp's (DIR/say.sock, where pai-control asks), as the product's pai-voice.service sets PAI_SAY and
        // PAI_SAY_SOCKET: a line a computer or a skill says is spoken by the real voice (its relay speech, played in the page), not by pai-sim's stand-in.
        launch
            .set
            .retain(|(name, _)| name != "PAI_SAY_SOCKET" && name != "PAI_SAY");
        launch
            .set
            .extend(pai_sim::real_voice::say_environment(&self.dir));
        // With the sounds, pai-name says the name on the bus, so the voice hears a call as the product's unit has it.
        if self.sounds {
            launch.set.extend(pai_sim::real_voice::name_environment());
        }
        if self.services_outside {
            // The lamp's built-in skills: the voice reads each skill's function from the tools folder pai-skills keeps (`PAI_SKILLS_DIR`) and offers them
            // through `use_skill`, as the product unit sets both (the container's entrypoint runs pai-skills on the same folder).
            launch
                .set
                .retain(|(name, _)| name != "PAI_SKILLS_DIR" && name != "PAI_USE_SKILL");
            launch
                .set
                .extend(pai_sim::real_voice::skills_environment(&self.dir));
            // Timers and reminders: the voice's switches as the product unit sets them, and the pai-schedule the container runs.
            launch.set.retain(|(name, _)| {
                !name.starts_with("PAI_SCHEDULE_") && name != "PAI_TIMER_ASKS_HOW_LONG"
            });
            launch
                .set
                .extend(pai_sim::real_voice::schedule_environment(&self.dir));
        }
        // Spoken work for the lamp's agent: the voice finds pai-tasks through its folder and the Harness program the unit names (the container's stub),
        // as the product's unit tells it, so "ask the agent to ..." is offered and handed over instead of "I cannot reach an agent".
        if let Some(folder) = &self.tasks_folder {
            let harness = Path::new("/usr/local/bin/harness");
            if harness.exists() {
                launch
                    .set
                    .extend(pai_sim::real_voice::tasks_environment(folder, harness));
            }
        }
        // Only with the camera grant: the voice says on `voice/camera_permit` when the camera may be open, and
        // `pai_sim::eyes` says `camera/image` from the lamp's picture while it may.
        if self.eyes {
            launch.set.extend(pai_sim::eyes::voice_environment());
        }
        // The eyes' stand-in (people.rs) says eyes/near from DIR/people (`pai-sim people N`, the MuJoCo person) on the
        // sim's bus, which the voice reads (#10152: once a file named here), so news held for a person is told once one is
        // in view.
        Ok(launch)
    }
}

/// The real voice will run: `--real-voice=second`, and the keys its route needs. A keys file that does not read is said where
/// the voice is prepared.
fn real_voice_ready(args: &[String]) -> bool {
    let environment = |name: &str| pai_env::var_os(name);
    pai_sim::real_voice::second_wanted(args)
        && pai_sim::keys::load(
            &environment,
            pai_sim::keys::path_from(&environment).as_deref(),
        )
        .is_ok_and(|keys| pai_sim::real_voice::second_route(&keys).is_ok())
}

/// Why a run that starts the mind (`--brain`, or a real voice that will run) or the tasks stand-in (`--tasks`) cannot work when
/// the build is not the virtual lamp's (no `sim-paths`): the parts' table names no caller, so each private door refuses the mind's asks with no line of its
/// own (`timed_out`, `unavailable`, `not allowed`; Bench M2, sim-2 and scene 11, 21 Dec). `None` when the run can work.
fn without_sim_paths(args: &[String], real_voice: bool, built_with: bool) -> Option<String> {
    if built_with || !(real_voice || pai_sim::brain::wanted(args) || pai_sim::tasks::wanted(args)) {
        return None;
    }
    Some(
        "the real voice, --brain and --tasks need a build with the virtual lamp's caller names, or the mind's asks go unanswered: \
         rebuild every program with `--features pai-bus/sim-paths` (docs/brain-v3-acceptance.md, \"How a scene is run\")"
            .to_owned(),
    )
}

fn run(dir: &Path, args: &[String]) -> std::io::Result<()> {
    private_dir(dir)?;
    if let Some(log) = option(args, "--log") {
        pai_sim::quiet::to_log(Path::new(&log))?;
    }
    // One absolute folder for the whole lamp: the real voice's files and bus root must be absolute paths.
    let dir = &dir.canonicalize()?;
    // Before anything starts: a socket path past the limit was not refused by any part, and a line never reached the mind.
    if let Some(problem) = pai_sim::socket_path_problem(dir) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            problem,
        ));
    }
    // Before anything starts: without `sim-paths` no private door names its caller, so the mind's asks go unanswered.
    let voice_ready = real_voice_ready(args);
    if let Some(line) = without_sim_paths(args, voice_ready, pai_bus::sim_units::SIM_PATHS) {
        return Err(std::io::Error::other(line));
    }
    // Say it here, not as five silent body restarts: the real pai-body refuses
    // a lock folder under a folder others can write to.
    if let Some((folder, mode, why)) = writable_ancestor(dir) {
        return Err(std::io::Error::other(format!(
            "{} is {why} (mode {mode:o}): pai-body refuses a lock folder under it. \
             Make the lamp folder under a private parent, e.g. `mkdir -m 700 ~/.lampsim` and `pai-sim run ~/.lampsim/b`",
            folder.display()
        )));
    }
    let bin = option(args, "--bin-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_default()
        });
    let slide = args.iter().any(|a| a == pai_sim::controls::SLIDE_FLAG);
    if slide
        && (pai_sim::real_voice::wanted(args)
            || args.iter().any(|a| {
                a.starts_with("--page")
                    || matches!(a.as_str(), "--microphone" | "--camera" | "--camera=always")
            }))
    {
        return Err(std::io::Error::other(
            "--slide is for simulated inputs only, without a live camera, microphone, page or voice",
        ));
    }
    // `--controls` without the binary is said before anything starts.
    if pai_sim::controls::wanted(args) {
        pai_sim::controls::present(&bin).map_err(std::io::Error::other)?;
    }
    // `--kit`: the developer kit's door (kit.rs), checked before anything starts.
    let kit_port = pai_sim::kit::wanted(args).map_err(std::io::Error::other)?;
    if let Some(port) = kit_port {
        pai_sim::kit::ready(&bin, port).map_err(std::io::Error::other)?;
    }
    // `--agent`: the real agent (agent.rs), or why not, before anything starts.
    let mut agent = None;
    if pai_sim::agent::wanted(args) {
        match pai_sim::agent::plan(&bin, &|name| pai_env::var_os(name)) {
            Ok(plan) => agent = Some(plan),
            Err(why) => eprintln!("pai-sim: --agent: {why}; the stand-in answers instead"),
        }
    }
    // The relay key is in use (the real agent, or the voice's second route on it): ask the relay once, off to the side, and say in one
    // line if it refuses the key, is out of quota or does not answer. Never delays the start.
    if agent.is_some() || args.iter().any(|a| a == "--real-voice=second") {
        let keys = pai_sim::keys::path_from(&|name| pai_env::var_os(name))
            .and_then(|file| pai_sim::keys::load(&|name| pai_env::var_os(name), Some(&file)).ok());
        let relay = keys.filter(|keys| {
            agent.is_some()
                || matches!(
                    pai_sim::real_voice::second_route(keys),
                    Ok(pai_sim::real_voice::SecondRoute::Relay(_))
                )
        });
        if let Some(keys) = relay
            && let Some(key) = keys.relay.as_ref().map(|key| key.expose().to_owned())
        {
            let url = keys
                .relay_url
                .as_ref()
                .map(|url| url.expose().trim().to_owned());
            drop(spawn_named("relay check", move || {
                let (line, bad) = pai_sim::key_store::relay_start("curl", &key, url.as_deref());
                eprintln!("pai-sim: {line}");
                // A refused key, or a relay that did not answer, is said on the quiet start's terminal too: a developer with a bad
                // key would otherwise never see it. An accepted key stays in the log only.
                if bad {
                    pai_sim::quiet::say(&format!("pai-sim: {line}"));
                }
            }));
        }
    }
    let listen = option(args, "--listen").unwrap_or_else(|| "127.0.0.1:7731".to_owned());
    // Say so here, not as a pairing failure later: another pai-sim (or any
    // program) already has the door's address.
    if let Err(error) = std::net::TcpListener::bind(&listen) {
        return Err(std::io::Error::other(format!(
            "cannot listen on {listen}: {error} (another pai-sim runs there? pick another with --listen 127.0.0.1:PORT)"
        )));
    }
    // In the runtime folder's memory when there is one, as a lamp's is (pai_sim::real_voice::bus_root): a bus on a busy disk stalls every
    // publish. A stale one of an earlier run of this lamp is removed here, and this run's goes on every way out of `run`; a killed run
    // (SIGKILL) leaves a few small files in the runtime folder until that lamp's next run. `pai-bus --root` finds it by this name.
    let bus_root =
        pai_sim::real_voice::bus_root(dir, std::env::var_os("XDG_RUNTIME_DIR").as_deref());
    let _ = std::fs::remove_dir_all(&bus_root);
    let _ = std::fs::create_dir_all(bus_root.parent().unwrap_or(dir));
    let _bus_guard = pai_sim::real_voice::BusGuard::new(&bus_root);
    // The parts' table in the bus root (#11774): opened before anything starts, the `--tasks` stand-in included, so every
    // part, and pai-sim standing in for one, is written there with the lamp unit and user it stands for, and a `sim-paths`
    // build of pai-bus names its callers as a lamp's kernel would.
    pai_sim::units::open(&bus_root)?;
    let _ = LAMP.set(dir.to_owned());
    // `--real-voice=second`: the real pai-voice on the relay's or the developer's own keys (real_voice.rs). Said
    // before anything starts when it cannot be; with no key, one line and the stand-in voice as always. The key
    // is read into its file here and dropped (zeroed) at once.
    // `--page-audio`: the page is the lamp's microphone and speaker (page_audio.rs), for a laptop or a container with
    // no host microphone; one microphone only.
    // `--page` (page.rs): the same, and pai-sim serves the page itself, for the bundle that has no try-it page.
    let page_port = pai_sim::page::wanted(args).map_err(std::io::Error::other)?;
    let page_audio = page_port.is_some() || args.iter().any(|a| a == "--page-audio");
    // The room's sounds follow the microphone (sounds.rs): the real pai-ears and pai-name, with their weights (the product's pins,
    // fetched once, models.rs) before anything starts. Without the programs or the weights, one line and the lamp starts without them.
    let mut sounds = false;
    if page_audio || args.iter().any(|a| a == "--microphone") {
        match pai_sim::sounds::missing(&bin) {
            Some(why) => eprintln!("{why}"),
            None => {
                match pai_sim::sounds::ensure_weights(&pai_sim::faces::models_folder(dir, None)) {
                    Ok(()) => sounds = true,
                    Err(why) => eprintln!("{}", pai_sim::sounds::without_weights(&why)),
                }
            }
        }
    }
    // `--region CN`: the voice reads a region file; this one says mainland China (said before anything starts when it cannot be).
    let region = pai_sim::real_voice::region_wanted(args).map_err(std::io::Error::other)?;
    // The mind, which answers every line the real voice hears, as on a lamp: a real voice that will run always has it, and one is
    // refused without its program. `--brain` starts it with the stand-in voice too, and the stream and the rest beside it (brain.rs).
    let brain = pai_sim::brain::wanted(args);
    if voice_ready {
        pai_sim::brain::mind_for_real_voice(&bin).map_err(std::io::Error::other)?;
    }
    // Its address is claimed now, before the voice is told it: `--mind-listen`'s if free, else a free loopback port of this lamp's own,
    // so two lamps on one computer never share a mind. A given address that is taken starts no mind and no hand-over.
    let mind = if brain || voice_ready {
        let given = pai_sim::brain::mind_address(args).map_err(std::io::Error::other)?;
        match pai_sim::brain::claim(given) {
            Ok(address) => Some(address),
            Err(error) if voice_ready => {
                return Err(std::io::Error::other(format!(
                    "{error}: the real voice has no pai-mind to answer it (give another --mind-listen, or none for a free port)"
                )));
            }
            Err(error) => {
                eprintln!(
                    "pai-sim: Brain v3: {error}: no pai-mind and no hand-over on this lamp (give another --mind-listen, or none for a free port)"
                );
                None
            }
        }
    } else {
        None
    };
    // `--brain` on a scene's clock (`pai-sim scene-clock DIR` before the start, the acceptance's step 0): the parts that take it,
    // the stand-in voice's hand-over and the scripted model run on the scene's time (brain.rs `scene_clock`, `SCENE_CLOCK_PARTS`).
    let brain = brain && mind.is_some();
    let scene_clock = brain.then(|| pai_sim::brain::scene_clock(dir)).flatten();
    if slide && scene_clock.is_some() {
        return Err(std::io::Error::other(
            "on the scene clock use the scene's slide closed and slide open events",
        ));
    }
    if let Some(clock) = &scene_clock {
        eprintln!(
            "pai-sim: Brain v3 on the scene's clock {}: {} take it",
            clock.display(),
            pai_sim::brain::SCENE_CLOCK_PARTS.join(", ")
        );
    }
    // The eyes' thread and frame live as long as `run` does: any way out of it removes them, and the voice's still (eyes.rs `Eyes`).
    // Started below, before pai-control, whose camera they are.
    let mut _eyes = None;
    let (mut real_voice, mut voice_plan) = if pai_sim::real_voice::wanted(args) {
        pai_sim::real_voice::check(args, &bin).map_err(std::io::Error::other)?;
        let environment = |name: &str| pai_env::var_os(name);
        let file = pai_sim::keys::path_from(&environment);
        let keys =
            pai_sim::keys::load(&environment, file.as_deref()).map_err(std::io::Error::other)?;
        // The voice's route needs the relay key or the three own keys (the bare `--real-voice` is refused above).
        let second = pai_sim::real_voice::second_wanted(args);
        let second_check = if second {
            Some(pai_sim::real_voice::second_route(&keys).map(|_| ()))
        } else {
            None
        };
        let ready = match &second_check {
            Some(Ok(())) => true,
            Some(Err(line)) => {
                eprintln!("pai-sim: {line}; using the stand-in voice");
                false
            }
            None => keys.gemini.is_some(),
        };
        if ready {
            pai_sim::controls::present(&bin).map_err(std::io::Error::other)?;
            let model = std::env::var(pai_sim::real_voice::MODEL_ENVIRONMENT)
                .unwrap_or_else(|_| pai_sim::real_voice::DEFAULT_MODEL.to_owned());
            // The page plays the voice's sound: it is on the bus, whatever the host's speaker variable says.
            // A silent lamp's voice plays onto the bus too, where it is only counted: never straight to a device.
            let speaker = if page_audio || pai_sim::voice::silent() {
                pai_sim::bus_speaker::DEVICE.to_owned()
            } else {
                pai_env::var(pai_sim::real_voice::SPEAKER_ENVIRONMENT)
                    .unwrap_or_else(|_| "default".to_owned())
            };
            // The keys' one folder: in memory-backed storage when there is any, and said when not.
            let home =
                pai_sim::real_voice::key_home(dir, std::env::var_os("XDG_RUNTIME_DIR").as_deref());
            if !home.in_memory {
                eprintln!("pai-sim: {}", pai_sim::real_voice::on_disk_line(&home));
            }
            // The same-voice check, on with the second route as the product has it: the model is there (fetched once) and its program is beside
            // the voice, before it starts. Without either the voice runs with no check, and says why. Only for a voice that will run: with no
            // key nothing is fetched.
            let same_voice = if second {
                let models = pai_sim::faces::models_folder(
                    dir,
                    option(args, "--models").or_else(|| option(args, "--faces-models")),
                );
                pai_sim::real_voice::same_voice_model(&bin, &models)
                    .map_err(|why| {
                        eprintln!("pai-sim: the same-voice check is OFF this run: {why}");
                    })
                    .ok()
            } else {
                None
            };
            let plan = VoicePlan {
                keys,
                second,
                model,
                speaker,
                home,
                dir: dir.to_owned(),
                bin: bin.clone(),
                bus_root: bus_root.clone(),
                region,
                tasks_folder: (pai_sim::tasks::outside(args) || agent.is_some())
                    .then(|| pai_sim::tasks::folder(dir)),
                // With the kit, pai-sim runs the lamp's skills, actions and schedule itself: the voice is told of them the same way.
                services_outside: pai_sim::real_voice::services_outside(args) || kit_port.is_some(),
                sounds,
                memory: pai_sim::kit_parts::memory_of(&bin, dir, args),
                who_socket: pai_sim::faces::who_asked(args)
                    .then(|| pai_sim::who_here::socket_of(dir)),
                same_voice,
                eyes: args
                    .iter()
                    .any(|a| a == "--camera" || a == "--camera=always"),
                mind,
            };
            (Some(plan.prepare()?), Some(plan))
        } else {
            if second_check.is_none() {
                eprintln!(
                    "pai-sim: {}",
                    pai_sim::real_voice::no_key_line(file.as_deref())
                );
            }
            (None, None)
        }
    } else {
        (None, None)
    };
    // The key's copy goes on every way out of this function (an error below, a signal's end, the normal end).
    let _key_guard = real_voice
        .as_ref()
        .map(|launch| pai_sim::real_voice::KeyGuard::new(&launch.key_home));
    // The servo bus, on its own thread.
    let mut port = Port::open()?;
    let link = dir.join("servo");
    let _ = std::fs::remove_file(&link);
    symlink(&port.slave, &link)?;
    let counts = body_counts()?;
    let mut servo_bus = found_bus(&counts)?.pushed_by(dir.join("push"));
    // A MuJoCo world the servos follow (`--mujoco SOCKET`, tools/mujoco): its
    // head camera is the eyes' sight then, in place of the host's camera.
    // pai-sim's own world (`--mujoco-world`), started and waited for, so that the servos begin where its joints are. If it cannot be had or
    // ends, the lamp runs on with its own model.
    let mut world_part: Option<Child> = None;
    let own = pai_sim::mujoco::own_world(args, dir).map_err(std::io::Error::other)?;
    let socket = match own {
        None => pai_sim::mujoco::wanted(args),
        Some((python, given)) => {
            let socket = dir.join("world.sock");
            let _ = std::fs::remove_file(&socket);
            let _ = std::fs::remove_file(dir.join("world.nodraw"));
            match watched_group(python).args(given).spawn() {
                Ok(mut child) => {
                    let until = std::time::Instant::now() + Duration::from_secs(60);
                    while !socket.exists()
                        && std::time::Instant::now() < until
                        && matches!(child.try_wait(), Ok(None))
                    {
                        thread::sleep(Duration::from_millis(50));
                    }
                    world_part = Some(child);
                }
                Err(error) => eprintln!("pai-sim: the MuJoCo world did not start: {error}"),
            }
            // No socket, no world: the plain lamp, with its stand-in picture for the kit.
            if !socket.exists() {
                eprintln!(
                    "pai-sim: the MuJoCo world did not come up: the lamp runs with its own model"
                );
                if let Some(mut child) = world_part.take() {
                    if let Some(group) = rustix::process::Pid::from_raw(child.id() as i32) {
                        let _ = rustix::process::kill_process_group(
                            group,
                            rustix::process::Signal::TERM,
                        );
                    }
                    let _ = child.wait();
                }
            }
            socket.exists().then_some(socket)
        }
    };
    let world = socket.map(pai_sim::mujoco::Link::start);
    if let Some(world) = &world {
        servo_bus = servo_bus.following(world.clone());
    }
    let servo_pose = servo_bus.pose();
    let mut threads = vec![spawn_named("servo bus", move || {
        let _ = port.serve(&mut servo_bus, &link, || false);
    })];
    // The voice and the volume. The bus first: the voice tells its lines on it.
    let bus = pai_bus::Bus::new(&bus_root)?;
    let say = dir.join("say.sock");
    // With the kit: pai-sim's own pai-phonon (phonon_run.rs), before the stand-in voice that speaks through it. With no page
    // as the speaker, this computer's plays what it puts on `speaker1/play`.
    if kit_port.is_some()
        && real_voice.is_none()
        && pai_sim::phonon_run::start(&bin, dir, page_audio)?
        && !page_audio
    {
        let bus = bus.clone();
        threads.push(spawn_named("voice speaker", move || {
            pai_sim::bus_speaker::run(&bus);
        }));
    }
    {
        // The pai-expression pai-sim runs itself (kit.rs; with the kit, or with `--brain` for its listening signs), which this voice
        // feeds; the container's own is fed by its real voice.
        let own_expression = (kit_port.is_some() || brain)
            && !pai_sim::real_voice::services_outside(args)
            && bin.join("pai-expression").is_file();
        // On a scene's clock (`--brain`, brain.rs `scene_clock`) the stand-in voice and its hand-over say what the voice says on
        // the scene's time, as the parts that read it (pai-world) take it.
        let scene = scene_clock
            .as_deref()
            .map(pai_sim::scene::Clock::attach)
            .transpose()?;
        let voice_bus = match &scene {
            Some(clock) => clock.bus(&bus_root)?,
            None => bus.clone(),
        };
        threads.extend(stand_in_voice(
            real_voice.is_some(),
            own_expression,
            &say,
            &voice_bus,
            scene.clone(),
            slide,
        ));
        // On a scene's clock pai-sim says `controls/state` itself: the real pai-controls keeps the host's (controls.rs).
        if let Some(clock) = scene {
            let bus = voice_bus.clone();
            threads.push(spawn_named("scene controls", move || {
                if let Err(error) = pai_sim::controls::on_a_scene(&bus, &clock) {
                    eprintln!("pai-sim: controls/state on the scene's clock ended: {error}");
                }
            }));
        }
        // Asked and read as the voice's own, beside a real voice too, which has no control here.
        pai_sim::units::standing_in("pai-voice.service", "root");
        let volume_bus = bus.clone();
        threads.push(spawn_named("volume", move || {
            let on = std::sync::atomic::AtomicBool::new(false);
            if let Err(error) = voice::serve_volume(&volume_bus, &on) {
                eprintln!("pai-sim: the volume ended: {error}");
            }
        }));
        // `--settings`: the settings' keepers, played; with a real voice it keeps its own.
        if real_voice.is_none() && args.iter().any(|arg| arg == pai_sim::kept_settings::FLAG) {
            let bus = bus.clone();
            let helper = args
                .iter()
                .any(|arg| arg == pai_sim::kept_settings::HELPER_FLAG);
            threads.push(spawn_named("settings", move || {
                if let Err(error) = pai_sim::kept_settings::serve(&bus, helper) {
                    eprintln!("pai-sim: the settings' keepers ended: {error}");
                }
            }));
        }
    }
    // `--tasks`: a stand-in pai-tasks for `agent.task` (tasks.rs): no real agent runs, and it says so.
    // `--agent` with no agent: the kit's own stand-in answers think slow (kit_stand_ins.rs); with no kit, `--tasks`' one.
    let tasks_stand_in = agent.is_none()
        && (pai_sim::tasks::wanted(args) || (pai_sim::agent::wanted(args) && kit_port.is_none()));
    // `--tasks-outside`: the real pai-tasks serves the same folder (the container), so pai-control is given it and no stand-in listens.
    let agent_on = agent.is_some();
    let tasks_on = tasks_stand_in || agent_on || pai_sim::tasks::outside(args);
    if tasks_stand_in {
        let (folder, tasks_bus) = (pai_sim::tasks::folder(dir), bus.clone());
        // The mind's runs end on `robot/outcome`, on the scene's time when the lamp runs on its clock, as the other actors'.
        let outcomes_bus = match &scene_clock {
            Some(clock) => pai_sim::scene::Clock::attach(clock)?.bus(&bus_root)?,
            None => bus.clone(),
        };
        let lasts = pai_sim::tasks::lasts(args);
        let stop_after = pai_sim::tasks::stop_after(args);
        let fails = pai_sim::tasks::fail(args);
        threads.push(spawn_named("tasks stand-in", move || {
            if let Err(error) =
                pai_sim::tasks::serve(&folder, &tasks_bus, &outcomes_bus, lasts, stop_after, fails)
            {
                eprintln!("pai-sim: the tasks stand-in ended: {error}");
            }
        }));
        eprintln!("pai-sim: --tasks: {}", pai_sim::tasks::STAND_IN);
    }
    // Skill push: the real `pai-skills asked` on a socket of ours, as systemd's
    // manage socket starts it on a lamp, if pai-skills is beside the others;
    // without it skill push is off, as on a lamp that has no helper.
    let skills_bin = bin.join("pai-skills");
    let manage_on = skills_bin.is_file();
    // `pai skill deploy` through the kit's door, on this computer only (the container has its own).
    let kit_push =
        if manage_on && kit_port.is_some() && !pai_sim::real_voice::services_outside(args) {
            Some(pai_sim::kit_skills::push(&bin, dir)?)
        } else {
            None
        };
    if manage_on {
        let (socket, log) = (dir.join("manage.sock"), dir.join("skills.log"));
        let mut folders = pai_sim::manage::Folders::in_dir(dir);
        folders.kit = kit_push
            .as_ref()
            .map(|push| (push.stage.clone(), push.flag.clone()));
        threads.push(spawn_named("skills manage socket", move || {
            if let Err(error) = pai_sim::manage::serve(&socket, &skills_bin, folders, &log) {
                // pai-control is still given the socket: without a word here,
                // a skill push would just fail (a long lamp folder path is the usual cause).
                eprintln!("pai-sim: the skills manage socket ended: {error}");
            }
        }));
    } else {
        eprintln!("pai-sim: no pai-skills beside pai-sim: skill.push is off");
    }
    // The ring, before pai-control asks it anything.
    // One boot id for the ring, pai-control and pai-body (lib.rs `boot_id`).
    let clock_id = pai_sim::boot_id();
    let boot_id = clock_id.clone();
    let mut ring = Ring::on(&bus)?;
    let mut people = People::on(&bus, dir)?;
    let mut stimuli = Stimuli::on(&bus, dir, &clock_id)?;
    let mut senses = Senses::on(&bus, dir, pai_ipc::monotonic_us())?;
    // Beside the real voice, or the real ears, the microphone is real: no `ears/level` is made up.
    if real_voice.is_some() || sounds {
        senses = senses.beside_real_voice();
    }
    // On a scene's clock the scene is the eyes (`scene.rs`): it says the faces, `room/presence`, `eyes/near`,
    // `room/activity` and `room/stood_up` as the person arrives, sits, leaves and comes back. The stand-in's one face
    // from `DIR/people` would be said beside it, as fresh at `--speed 1`, and every reader would see someone there
    // throughout.
    let scene_says_people = scene_clock.is_some();
    if scene_says_people {
        senses = senses.scene_says_people();
        eprintln!(
            "pai-sim: on the scene's clock the scene says who is here; the stand-in eyes say nothing"
        );
    }
    let view = dir.join("ring.json");
    let sight = dir.join("sight.jpg");
    // The picture turns with the head (`--camera-warp=off` leaves it as it is);
    // `--camera-gain=N` makes the head's small turns N times bigger for the camera.
    let gain: f64 = option(args, "--camera-gain")
        .and_then(|g| g.parse().ok())
        .unwrap_or(1.0);
    let warp = (!args.iter().any(|a| a == "--camera-warp=off")).then(|| Warp {
        pose: servo_pose.clone(),
        gain,
    });
    let warp_for_page = warp.clone();
    let mut camera = Camera::new(&sight, warp);
    // The host's camera is off unless asked for. `--camera=always`: open for the
    // lamp's whole life, as the eyes' is (the host's camera light stays on).
    // `--camera`: open while a computer's camera mark is on the ring (the ring
    // renews it every 250 ms while it is held, and one seen in the last 1.5 s
    // counts), and `Camera`'s own hold keeps it open 10 s after the last such
    // moment: about 10 to 11.5 s after the mark is let go. So the host's camera
    // light means someone is looking. It needs pai-control's
    // `--camera-opens-on-demand`, which is passed. Each picture still goes only
    // while the ring shows the camera's mark.
    let camera_always = args.iter().any(|a| a == "--camera=always");
    // `--page`: the camera is the browser's, opened by the page on the same rule as `--camera` (page.rs); the host's is not opened.
    let page_camera = page_port.is_some();
    let camera_on_mark = !camera_always && (page_camera || args.iter().any(|a| a == "--camera"));
    // The world draws the lamp's view, unless pai-sim's own says it cannot (a Mac or a Linux with nothing to draw with): then
    // the camera is as with no world. pai-sim's own world shows the browser's camera on its room's wall; one that is there
    // (`--mujoco SOCKET`) has no wall this lamp knows of.
    let head_camera =
        world.is_some() && !(world_part.is_some() && dir.join("world.nodraw").exists());
    let wall = page_camera && head_camera && world_part.is_some();
    if wall {
        pai_sim::page::wall_at(&dir.join("screen-feed.sock"));
    } else if page_camera {
        pai_sim::page::sight_at(&sight, warp_for_page);
    }
    // `--faces[=mouth,who]`: the eyes' own detector and mesh on the lamp's picture, in place of the stand-in's one fixed face (faces.rs).
    // Off unless asked for: the stand-ins stay the default. It reads `sight.jpg`, so the host's webcam must be open for the lamp's whole life.
    // Whether `--faces=who` started: the eyes then know faces, and the kit gets no know-nobody stand-in.
    let mut recognising = false;
    // Whether the real eyes look through the page's camera: it is then asked for while a page is open.
    let mut eyes_on_page = false;
    let asked = args
        .iter()
        .find(|a| *a == "--faces" || a.starts_with("--faces="));
    // `--full` reads faces too, where the picture can hold one: the browser's camera (on the world's wall when there is a
    // world), or the host's own held open with no world.
    let full_reads = pai_sim::kit_parts::full(args)
        && ((page_camera && (wall || !head_camera)) || (camera_always && !head_camera));
    if let Some(words) = asked
        .map(String::as_str)
        .or(full_reads.then_some("--faces"))
    {
        let switches = pai_sim::faces::Switches::parse(words.strip_prefix("--faces="))
            .map_err(std::io::Error::other)?;
        if words.split(['=', ',']).any(|word| word.trim() == "seems") {
            eprintln!(
                "pai-sim: --faces=seems is no longer used: the eyes do not read how a face seems (#12464); the faces and their mouths are read"
            );
        }
        if !camera_always && !page_camera {
            return Err(std::io::Error::other(
                "--faces reads the lamp's picture, so it needs the browser's camera (--page) or --camera=always (the host's webcam open for the lamp's whole life; its light stays on)",
            ));
        }
        if world.is_some() && !wall {
            eprintln!(
                "pai-sim: --faces with --mujoco reads the head camera's picture, and the MuJoCo person is a capsule and a head with no face on it: nothing will be found. A face is found on the browser's camera or the host's webcam (the plain body)"
            );
        }
        let folder = pai_sim::faces::models_folder(
            dir,
            option(args, "--models").or_else(|| option(args, "--faces-models")),
        );
        // A model that cannot be had (no network on the first run, a stalled one, a full disk) leaves the lamp running with its stand-in
        // face: real faces are an extra, and the rest of the lamp does not wait for them.
        match pai_sim::faces::Eyes::start(&sight, &folder, switches, dir, &bus_root) {
            Err(why) => {
                eprintln!("{}", pai_sim::faces::off_line(&why, &folder, switches.who));
                // Nothing serves the eyes' who service now, so the voice (not started yet) is not told of eyes, at this start or a later one.
                if let Some(plan) = &mut voice_plan {
                    plan.who_socket = None;
                }
                if let Some(launch) = &mut real_voice {
                    pai_sim::who_here::not_told(&mut launch.set);
                }
            }
            Ok(eyes) => {
                recognising = switches.who;
                eyes_on_page = page_camera;
                let live = if page_camera {
                    pai_sim::page::camera_live
                } else {
                    || true
                };
                people = people.seeing(eyes, live);
                if page_camera {
                    eprintln!(
                        "pai-sim: the page's camera stays on while the page is open, so the lamp can see you (the page's camera switch turns it off; the lamp then goes by the stand-in again)"
                    );
                }
                eprintln!(
                    "pai-sim: real faces on the lamp's picture{}: the eyes' own detector (CPU){}; the head does not follow a face in this version",
                    if switches.mouth {
                        ", their mouths (speaking)"
                    } else {
                        ""
                    },
                    if switches.who {
                        ", and who is there (SFace): prints of those who ask the lamp to remember them are kept in DIR/faces/people.json on this computer (no picture is kept); `pai-sim forget-faces DIR` removes them"
                    } else {
                        ", no picture, print or name kept"
                    }
                );
            }
        }
    }
    // The microphone the same way: only with --microphone. The ears' sound
    // still goes to a computer only while the ring shows its mark.
    let host_microphone = args.iter().any(|a| a == "--microphone");
    if host_microphone && page_audio {
        return Err(std::io::Error::other(
            "--microphone and --page-audio are two microphones: give one",
        ));
    }
    let microphone_on = host_microphone || page_audio;
    // The lamp's microphone streams from here on, one block every 20 ms (silence until a source has sound): a real lamp's
    // microphone does, and the real voice (started last) needs its first block within ~80 ms (mic_feed.rs).
    // The kit's programs read `mic1/audio` too: with `--kit` and no microphone asked for it is that silence, and the host's is not opened.
    let mic_feed = if microphone_on || kit_port.is_some() {
        Some(pai_sim::mic_feed::start(&pai_bus::Bus::new(&bus_root)?)?)
    } else {
        None
    };
    // Bound before the microphone's thread, so a taken port ends the start; the link's file goes with the lamp.
    let page = page_port
        .map(|port| pai_sim::page::Page::bind(dir, port))
        .transpose()?;
    let _page_link = page
        .as_ref()
        .map(|page| pai_sim::page::LinkGuard(page.link_file().to_owned()));
    if let (true, Some(feed)) = (page_audio, mic_feed.clone()) {
        let bus = pai_bus::Bus::new(&bus_root)?;
        let socket = dir.join("page-audio.sock");
        threads.push(spawn_named("page audio", move || {
            if let Err(error) = pai_sim::page_audio::serve(&bus, &feed, &socket) {
                eprintln!("pai-sim: the page's audio ended: {error}");
            }
        }));
    }
    if let Some(page) = &page {
        let socket = dir.join("page-audio.sock");
        let serving = page.server()?;
        pai_sim::page::serving_this_lamp();
        if let Some(kit) = kit_port {
            pai_sim::page::shows_mirror(kit);
        }
        threads.push(spawn_named("page", move || serving.serve(&socket)));
    }
    if let (true, Some(feed)) = (host_microphone, mic_feed) {
        threads.push(spawn_named("microphone", move || {
            if let Err(error) = mic::run(&feed) {
                eprintln!("{}", mic::lost(&error));
            }
            // No microphone is not the lamp's end: the thread stays, so the lamp goes on (a panic still ends it and is seen).
            loop {
                thread::park();
            }
        }));
    }
    // The real voice's speaker on the bus (`PAI_SIM_VOICE_SPEAKER=bus:speaker1`): pai-sim plays it on the host,
    // subscribed before the voice starts (bus_speaker.rs).
    let voice_speaker = pai_env::var(pai_sim::real_voice::SPEAKER_ENVIRONMENT).ok();
    if real_voice.is_some()
        && !page_audio
        && (pai_sim::voice::silent() || pai_sim::bus_speaker::wanted(voice_speaker.as_deref()))
    {
        let bus = pai_bus::Bus::new(&bus_root)?;
        threads.push(spawn_named("voice speaker", move || {
            pai_sim::bus_speaker::run(&bus);
        }));
    }
    // The kit's test card (kit_stand_ins.rs `test_card`): with `--kit` and no camera asked for, nor a head camera to draw (with `--page`,
    // while no page holds a camera), the stand-in eyes say it on `camera/image` while a kit program reads the camera.
    let kit_card =
        kit_port.is_some() && !head_camera && (page_camera || (!camera_on_mark && !camera_always));
    // A kit program that reads the camera counts as looking, with `--page` (the browser's camera), with a MuJoCo world (the
    // simulated head's) and for the test card: the kit's bridge writes this file while one does.
    let kit_wanted_here = (kit_port.is_some() && (page_camera || head_camera || kit_card))
        .then(|| dir.join("camera.wanted"));
    if let Some(file) = &kit_wanted_here {
        let _ = std::fs::remove_file(file);
    }
    let kit_camera = pai_env::var_os(pai_sim::eyes::KIT_WANTED_ENVIRONMENT)
        .map(std::path::PathBuf::from)
        .or_else(|| kit_wanted_here.clone());
    // A computer looking through pai-control: the ring draws no mark for it (the red dot removed, #12464), so pai-control says its camera
    // is wanted by writing this file while it looks (`PAI_CONTROL_CAMERA_WANTED_FILE`), as the kit's bridge writes `camera.wanted`.
    let control_camera = dir.join("control-camera.wanted");
    let _ = std::fs::remove_file(&control_camera);
    let control_camera_seen = control_camera.clone();
    // The stand-in eyes (eyes.rs), for every lamp and its whole run: pai-control's camera, the real voice's look and the kit's
    // `camera/jpeg` take every picture from their `camera/image` (#10152), never from the lamp's own picture file (`DIR/sight.jpg`).
    // Their folder is made here, before pai-control is given it. They say a frame while the voice permits, the ring sees a mark or the
    // always switch, or the kit asks (the ring's ticks below).
    _eyes = Some(pai_sim::eyes::start(
        dir,
        &bus_root,
        kit_card
            .then(pai_sim::kit_stand_ins::test_card)
            .transpose()?,
    )?);
    let mut ring_film = args
        .iter()
        .any(|a| a == "--ring-film")
        .then(|| pai_sim::ring_film::RingFilm::on(&bus, &bus_root, dir))
        .transpose()?;
    let ring_bus = bus.clone();
    let inputs = dir.to_owned();
    let scene_switch = scene_clock
        .as_deref()
        .map(pai_sim::scene::Clock::attach)
        .transpose()?;
    threads.push(spawn_named("ring", move || {
        let mut tick = 0u32;
        loop {
            let muted = if slide {
                pai_sim::controls::slide_reading(&ring_bus, &clock_id).and_then(|s| s.muted)
            } else {
                Some(
                    scene_switch
                        .as_ref()
                        .is_some_and(|c| c.slide() == pai_sim::scene::Slide::Closed),
                )
            };
            let privacy_red = match muted {
                Some(false) => None,
                Some(true) => Some(pai_ring::privacy_red(pai_ipc::monotonic_us())),
                None => Some(0),
            };
            if ring.step_with_privacy(&clock_id, privacy_red).is_err() {
                thread::sleep(Duration::from_millis(100));
            }
            if let Some(film) = ring_film.as_mut()
                && let Err(error) = film.look(&ring.given, pai_ipc::monotonic_us())
            {
                eprintln!("pai-sim: the ring's film stops: {error}");
                ring_film = None;
            }
            // A kit program that looks, or the real eyes on an open page.
            let kit_looking =
                pai_sim::eyes::kit_wants(kit_camera.as_deref(), std::time::SystemTime::now());
            let eyes_looking = eyes_on_page && pai_sim::page::connected();
            // pai-control's file while a computer looks; the ring's mark goes with the mark's types (#12464, step 3).
            let marked =
                pai_sim::eyes::kit_wants(Some(&control_camera_seen), std::time::SystemTime::now())
                    || (ring.camera_marked_us != 0
                        && pai_ipc::monotonic_us().saturating_sub(ring.camera_marked_us)
                            < 1_500_000);
            // A client's look (`--camera`, pai-control's file) or the always switch opens any camera. The voice's permit (`voice/camera_permit`) opens only the SIMULATED head
            // (the MuJoCo world's): the host's own webcam is never opened for the voice's listening, only for a mark, a kit program's `camera/jpeg` or `--camera=always`.
            let (head_open, host_open) = pai_sim::eyes::camera_open(
                camera_always,
                camera_on_mark,
                marked,
                pai_sim::eyes::permitted(std::time::SystemTime::now()),
                kit_looking,
            );
            pai_sim::eyes::note_host(host_open);
            pai_sim::eyes::note_kit(kit_looking);
            match world.as_ref().filter(|_| head_camera) {
                // The simulated head also draws for a kit program that listens, with no `--camera`: it is nobody's webcam.
                Some(world) => {
                    world.camera(head_open || kit_looking || eyes_looking);
                    if wall {
                        pai_sim::page::camera_step(head_open || kit_looking || eyes_looking);
                    }
                }
                None if page_camera => {
                    pai_sim::page::camera_step(host_open || kit_looking || eyes_looking);
                }
                None => camera.step(host_open),
            }
            if tick.is_multiple_of(5) && !scene_says_people {
                let _ = people.say();
                let _ = people.say_presence();
            }
            // A close during this frame also wins over a previously open sample.
            let hearing =
                muted == Some(false) && (!slide || pai_sim::controls::open_for_input(&inputs));
            let _ = stimuli.step_with_hearing(hearing);
            let _ = senses.step_with_hearing(pai_ipc::monotonic_us(), people.count(), hearing);
            tick += 1;
            // Whole or not at all, for a reader (a viewer) that looks at any time.
            let temp = view.with_extension("json.tmp");
            if std::fs::write(&temp, ring.view().to_string()).is_ok() {
                let _ = std::fs::rename(&temp, &view);
            }
            thread::sleep(Duration::from_millis(40));
        }
    }));
    // The real body, then the real door.
    let mut children: Vec<Child> = Vec::new();
    let d = |name: &str| dir.join(name).display().to_string();
    // With the kit or `--brain`, and pai-expression to give them, the body takes its moves (kit_parts.rs).
    let expression = (kit_port.is_some() || brain)
        && !pai_sim::real_voice::services_outside(args)
        && bin.join(pai_sim::kit_parts::EXPRESSION_PROGRAM).is_file();
    let mut body = body_command(
        &bin,
        dir,
        &bus_root,
        expression,
        sounds,
        scene_clock.as_deref(),
    )?
    .spawn_part()?;
    thread::sleep(Duration::from_secs(1));
    // `--controls`: the real pai-controls, which publishes `controls/state` for a real voice (controls.rs);
    // off unless asked. It ends with the lamp, as the others do. `--brain` in real time needs it too, where no kit starts one:
    // pai-gate keeps the senses shut until it hears `controls/state`, and the choice then holds every impulse with words.
    let mut brain_controls = brain
        && scene_clock.is_none()
        && kit_port.is_none()
        && !pai_sim::real_voice::services_outside(args);
    if brain_controls && let Err(line) = pai_sim::controls::present(&bin) {
        eprintln!("pai-sim: Brain v3: the gate keeps the senses shut: {line}");
        brain_controls = false;
    }
    // The real voice opens its microphones only on the real pai-gate's open: refused in words without it.
    if real_voice.is_some() {
        pai_sim::kit_parts::gate_for_real_voice(&bin).map_err(std::io::Error::other)?;
    }
    let mut controls: Option<Child> =
        if pai_sim::controls::wanted(args) || real_voice.is_some() || brain_controls {
            let mut launch = pai_sim::controls::launch(&bin, &bus_root, &boot_id)
                .map_err(std::io::Error::other)?;
            if slide || args.iter().any(|arg| arg == pai_sim::controls::PADS_FLAG) {
                launch = pai_sim::controls::with_inputs(launch, dir, slide)?;
            }
            let mut command = watched_group(launch.program);
            command.args(&launch.args);
            for (name, value) in &launch.env {
                command.env(name, value);
            }
            Some(command.spawn_part()?)
        } else {
            None
        };
    let agent_coming = agent.as_ref().and_then(|plan| plan.coming());
    let mut agent_parts: Vec<Child> = Vec::new();
    if let Some(plan) = agent {
        agent_parts = plan.start(
            dir,
            &pai_sim::tasks::folder(dir),
            &bus_root,
            &boot_id,
            kit_port,
        )?;
        eprintln!(
            "pai-sim: --agent: OpenClaw is starting, with no command or file tool (logs in {})",
            dir.join("agent").display()
        );
    }
    // The microphone on and the weights in hand: the real pai-ears and pai-name, which end with the lamp.
    if sounds {
        let folder = pai_sim::faces::models_folder(dir, None);
        let yes = pai_sim::sounds::give_yes(dir)?;
        for launch in [
            pai_sim::sounds::ears(&bin, &bus_root, &folder, &yes),
            pai_sim::sounds::name(&bin, &bus_root, &folder),
        ] {
            let mut command = watched_group(launch.program.clone());
            pai_sim::sounds::apply(&launch, &mut command);
            children.push(command.spawn_part()?);
        }
        eprintln!("{}", pai_sim::sounds::TOLD);
    }
    children.push(
        watched_group(bin.join("pai-control"))
            // Its camera's use, for the on-demand cameras above (`control_camera`).
            .env("PAI_CONTROL_CAMERA_WANTED_FILE", &control_camera)
            // The door's pre-check of a pushed move finds the virtual lamp's own map as its body does (reach.rs): the same
            // switches, the file the body was given, and the body's unit with this user's file (`PAI_BODY_REACH_MAP_VIRTUAL`,
            // pai-sim's only), so a far move the body takes is not held to today's reach at the door.
            .env("PAI_BODY_REACH_MAP_FILE", dir.join(pai_sim::reach::FILE))
            .env("PAI_BODY_REACH_MAP_VIRTUAL", pai_sim::reach::UNIT)
            .args([
                "serve",
                "--state-dir",
                &d("state"),
                "--listen",
                &listen,
                "--admin-socket",
                &d("a.sock"),
            ])
            .arg("--kit-flag")
            .arg(pai_sim::kit_skills::control_flag(dir)?)
            .args([
                "--boot-id",
                &boot_id,
                "--name",
                &lamp_name(dir),
                "--bus-root",
                &bus_root.display().to_string(),
            ])
            .args([
                "--mood-socket",
                &d("mood.sock"),
                "--lease-socket",
                &d("lease.sock"),
            ])
            .args(["--say-socket", &d("say.sock")])
            // The camera is the stand-in eyes' `camera/image`, its file read only from their folder (eyes.rs).
            .arg("--camera-image-folder")
            .arg(pai_sim::eyes::image_folder(dir))
            .args(
                tasks_on
                    .then(|| {
                        [
                            "--tasks-dir".to_owned(),
                            pai_sim::tasks::folder(dir).display().to_string(),
                        ]
                    })
                    .into_iter()
                    .flatten(),
            )
            .args(camera_on_mark.then_some("--camera-opens-on-demand"))
            .args(
                manage_on
                    .then(|| ["--manage-socket".to_owned(), d("manage.sock")])
                    .into_iter()
                    .flatten(),
            )
            .args(["--microphone", if microphone_on { "on" } else { "off" }])
            // The desk lamp's speaker is the developer's own: a program granted `speaker` may play its sound on the host
            // (the stand-in voice takes the stream; the grant is in every default pairing).
            .args(["--speaker", "on"])
            .env("PAI_BUS_AUDIO", "on")
            .process_group(0)
            .spawn_part()?,
    );
    // The kit's door, under the same watcher; "up" is said once it takes a connection.
    let mut kit: Option<Child> = None;
    // Parts the lamp goes on without (kit_parts.rs).
    let mut extras: Vec<(&str, Child)> = Vec::new();
    // The real pai-world, as every lamp runs it, kit or not: it reads the senses' topics and says `world/state`, which Brain
    // v3's test rig reads (kit_parts.rs `world_view`). Under the container's entrypoint too, which starts pai-sim run.
    match pai_sim::kit_parts::world_view(&bin, &bus_root) {
        Ok(part) => {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        Err(line) => eprintln!("pai-sim: {line}"),
    }
    // The real pai-posture, as every lamp runs it: it reads the real pai-body's joints and poses and says `body/posture`
    // for the world view (kit_parts.rs `posture`).
    match pai_sim::kit_parts::posture(&bin, &bus_root) {
        Ok(part) => {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        Err(line) => eprintln!("pai-sim: {line}"),
    }
    // The real pai-gate, as every lamp runs it: it reads the slide on `controls/state` and
    // says `gate/senses` and `gate/hold`, which the choice obeys (kit_parts.rs `gate`). A person's mute is kept in the
    // lamp's own folder, as `/var/lib/pai-gate` (0700) is on a lamp.
    let gate_state = dir.join("gate");
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&gate_state)?;
    }
    match pai_sim::kit_parts::gate(&bin, &bus_root, &gate_state) {
        Ok(part) => {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        Err(line) => eprintln!("pai-sim: {line}"),
    }
    // The real pai-light, as every lamp runs it: it settles the person's light and the lights asked for on `light/show`, which
    // the stand-in ring draws (kit_parts.rs `light`). In a scene only its `robot/outcome` is on the scene's clock.
    match pai_sim::kit_parts::light(&bin, &bus_root) {
        Ok(part) => {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        Err(line) => eprintln!("pai-sim: {line}"),
    }
    // The real pai-attention, as every lamp runs it: it reads the lamp's one picture (`world/state`) and says
    // `attention/focus`, which pai-world reads back into it (kit_parts.rs `attention`).
    match pai_sim::kit_parts::attention(&bin, &bus_root) {
        Ok(part) => {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        Err(line) => eprintln!("pai-sim: {line}"),
    }
    // Whether each heard line was for the lamp, and to stop or pause: the real pai-mind judges it. `--brain` starts the whole
    // program below; without it, the judge alone (kit_parts.rs `judge`).
    if mind.is_none() {
        let judge = pai_sim::brain::claim(None)
            .map_err(|error| error.to_string())
            .and_then(|listen| pai_sim::kit_parts::judge(&bin, &bus_root, listen));
        match judge {
            Ok(part) => {
                let child = watched_group(part.program).args(part.args).spawn_part()?;
                extras.push((part.name, child));
            }
            Err(line) => eprintln!("pai-sim: {line}"),
        }
    }
    // The real pai-act, as every lamp runs it: the shared action layer, the one writer of what the lamp's minds ask
    // the parts (kit_parts.rs `act`), so the stream's acts reach the body, the light, the talker and the skills.
    match pai_sim::kit_parts::act(&bin, &bus_root) {
        Ok(part) => {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        Err(line) => eprintln!("pai-sim: {line}"),
    }
    // `--new`: a lamp nobody has talked with yet. Asked for, so without its program the run ends (kit_parts.rs `new_lamp`).
    if args.iter().any(|arg| arg == pai_sim::kit_parts::NEW_FLAG) {
        let met = args
            .iter()
            .position(|arg| arg == pai_sim::kit_parts::MET_FLAG)
            .and_then(|at| args.get(at + 1))
            .map(PathBuf::from);
        let part = pai_sim::kit_parts::new_lamp(&bin, &bus_root, met.as_deref())?;
        let mut args = part.args;
        pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
        let child = watched_group(part.program).args(args).spawn_part()?;
        extras.push((part.name, child));
    }
    // pai-mind beside the world view, listening for the voice's hand-over (brain.rs).
    // Its model: the real voice's own settings, else the scripted model, kept running for the lamp's life (`_mind_model`).
    let mut _mind_model = None;
    let mut _thought_model = None;
    if let Some(mind) = mind {
        let voice_config = real_voice
            .as_ref()
            .and_then(|launch| pai_sim::brain::voice_second_config(&launch.set));
        let script = pai_sim::brain::script(args);
        let model = pai_sim::brain::model(
            dir,
            voice_config.as_deref(),
            script.as_deref(),
            pai_sim::brain::asked_script(args).as_deref(),
            scene_clock.as_deref(),
        )?;
        eprintln!("pai-sim: Brain v3: pai-mind's model is {}", model.told);
        let (parts, missing) = pai_sim::brain::parts(
            &bin,
            &bus_root,
            mind,
            &model.second_config,
            model.asked.as_deref(),
            dir,
        );
        _mind_model = Some(model);
        for line in missing {
            eprintln!("pai-sim: {line}");
        }
        for part in parts {
            let mut args = part.args;
            pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
            let child = watched_group(part.program)
                .args(args)
                .envs(part.env.iter().copied())
                .spawn_part()?;
            extras.push((part.name, child));
        }
        // The stream (Dec 22 design): pai-thought, its model always the scripted one here, kept running for the lamp's life
        // (`_thought_model`). A lamp without the binary runs on without the stream, and says so.
        let thought_program = bin.join(pai_sim::brain::THOUGHT_PROGRAM);
        if !brain {
            // A real voice alone: the mind, and no stream, whose model here is always the scripted one.
        } else if thought_program.is_file() {
            let script = pai_sim::brain::thought_script(args);
            let model =
                pai_sim::brain::thought_model(dir, script.as_deref(), scene_clock.as_deref())?;
            eprintln!("pai-sim: Brain v3: pai-thought's model is {}", model.told);
            match pai_sim::brain::thought(&bin, &bus_root, &model) {
                Ok(part) => {
                    let mut args = part.args;
                    pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
                    let child = watched_group(part.program)
                        .args(args)
                        .envs(part.env.iter().copied())
                        .spawn_part()?;
                    extras.push((part.name, child));
                }
                Err(line) => eprintln!("pai-sim: {line}"),
            }
            _thought_model = Some(model);
        } else if let Some(line) = pai_sim::brain::thought_missing(&bin) {
            eprintln!("pai-sim: {line}");
        }
        // With no real voice the stand-in says each heard line, in a process the readers of a person's words take as pai-voice.
        if real_voice.is_none() {
            let mut hearing = watched_group(std::env::current_exe()?);
            hearing
                .arg(pai_sim::brain::HEAR_LINES)
                .args([&bus_root, &say]);
            hearing.args(&scene_clock);
            extras.push(("the stand-in's hearing", hearing.spawn_part()?));
        }
        eprintln!(
            "pai-sim: Brain v3: pai-mind answers the voice's lines by {}; watch it with `pai-bus tap world/state --root {}`",
            pai_sim::brain::TALKS_ON_THE_BUS,
            bus_root.display()
        );
        // The listening signs and the feeling in the head are pai-expression's: with no kit, `--brain` starts it as the kit does
        // (kit.rs `expression`); the container runs its own.
        if brain && kit_port.is_none() && !pai_sim::real_voice::services_outside(args) {
            match pai_sim::kit::expression(&bin, &bus_root, dir, &boot_id)? {
                Some((program, mut given)) => {
                    // On a scene, its arrival's light reads the scene's clock (piece 11).
                    pai_sim::brain::on_scene_clock(
                        "pai-expression",
                        &mut given,
                        scene_clock.as_deref(),
                    );
                    let log = std::fs::File::create(dir.join("expression.log"))?;
                    children.push(
                        watched_group(program)
                            .args(given)
                            .stdout(log.try_clone()?)
                            .stderr(log)
                            .spawn_part()?,
                    );
                }
                None => eprintln!(
                    "pai-sim: no pai-expression beside pai-sim: no listening signs and no feeling in the head"
                ),
            }
        }
    }
    if let Some(port) = kit_port {
        let run = pai_sim::kit::run_folder(dir)?;
        // The lamp's own schedule, expression and controls, where they are beside pai-sim (kit_parts.rs): before pai-actions,
        // which offers the timers when the schedule answers.
        if !pai_sim::real_voice::services_outside(args) {
            // One publisher of `controls/state`: the one started above, or pai-sim itself on a scene's clock.
            let kit_controls = controls.is_none() && scene_clock.is_none();
            let (parts, missing) =
                pai_sim::kit_parts::parts(&bin, &bus_root, dir, &boot_id, kit_controls)?;
            for line in missing {
                eprintln!("pai-sim: {line}");
            }
            for part in parts {
                let child = watched_group(part.program)
                    .args(part.args)
                    .envs(part.env.iter().copied())
                    .spawn_part()?;
                extras.push((part.name, child));
            }
        }
        if pai_sim::kit_parts::full(args) && !pai_sim::real_voice::services_outside(args) {
            let (parts, missing) = pai_sim::kit_parts::full_parts(&bin, &bus_root, dir)?;
            for line in missing {
                eprintln!("pai-sim: {line}");
            }
            for part in parts {
                let mut args = part.args;
                pai_sim::brain::on_scene_clock(part.name, &mut args, scene_clock.as_deref());
                let child = watched_group(part.program)
                    .args(args)
                    .envs(part.env.iter().copied())
                    .spawn_part()?;
                extras.push((part.name, child));
            }
        }
        // What the container's entrypoint starts for itself (it never passes `--kit`): the lamp's own pai-actions, and stand-ins for the
        // think sockets (kit_stand_ins.rs). The picture with no camera asked for is the stand-in eyes' (`kit_card` above).
        if !pai_sim::real_voice::services_outside(args) {
            match pai_sim::kit::actions(&bin, &bus_root, dir)? {
                Some((program, given)) => {
                    children.push(watched_group(program).args(given).spawn_part()?)
                }
                None => eprintln!(
                    "pai-sim: no pai-actions beside pai-sim: light_colour and the other actions are off"
                ),
            }
        }
        if !pai_sim::real_voice::services_outside(args) {
            match pai_sim::kit::expression(&bin, &bus_root, dir, &boot_id)? {
                Some((program, mut given)) => {
                    // On a scene, its arrival's light reads the scene's clock (piece 11).
                    pai_sim::brain::on_scene_clock(
                        "pai-expression",
                        &mut given,
                        scene_clock.as_deref(),
                    );
                    let log = std::fs::File::create(dir.join("expression.log"))?;
                    children.push(
                        watched_group(program)
                            .args(given)
                            .stdout(log.try_clone()?)
                            .stderr(log)
                            .spawn_part()?,
                    );
                }
                None => eprintln!(
                    "pai-sim: no pai-expression beside pai-sim: a skill cannot rest the lamp"
                ),
            }
        }
        if !pai_sim::real_voice::services_outside(args) {
            match pai_sim::kit_skills::service(&bin, &bus_root, dir, &boot_id)? {
                Some((program, mut given)) => {
                    pai_sim::brain::skills_on_scene_clock(&mut given, scene_clock.as_deref());
                    let log = pai_sim::kit_skills::log(dir)?;
                    children.push(
                        watched_group(program)
                            .args(given)
                            // The container's switches, and the virtual lamp's marker (kit_skills.rs `VIRTUAL_LAMP`).
                            .envs(pai_sim::kit_skills::environment())
                            .stdout(log.try_clone()?)
                            .stderr(log)
                            .spawn_part()?,
                    );
                }
                None => eprintln!("pai-sim: no built-in skills beside pai-sim"),
            }
        }
        if !pai_sim::tasks::outside(args) {
            // With the real agent, think slow is its pai-tasks'; think fast
            // stays a stand-in (a Mac or laptop has no /run socket of its own).
            let slow = !tasks_stand_in && !agent_on;
            pai_sim::kit_stand_ins::think(&pai_sim::tasks::folder(dir), slow)?;
            // While the agent downloads, think slow says so; its pai-tasks takes these sockets once it is in (agent.rs).
            if agent_coming.as_ref().is_some_and(|mark| mark.is_file()) {
                pai_sim::kit_stand_ins::tasks_while_coming(&pai_sim::tasks::folder(dir))?;
            }
            eprintln!(
                "pai-sim: {}",
                if agent_on {
                    "think slow asks your agent; think fast is a stand-in here and answers a fixed line"
                } else {
                    "think fast and think slow are stand-ins here: no model or agent is asked, each answers a fixed line"
                }
            );
        }
        if !recognising && let Err(error) = pai_sim::kit_stand_ins::who_on_bus(&bus_root) {
            eprintln!("pai-sim: eyes/who has no stand-in: {error}");
        }
        kit = Some(
            watched(bin.join(pai_sim::kit::PROGRAM))
                .args(pai_sim::kit::arguments(
                    port,
                    &bus_root,
                    &run,
                    &pai_sim::kit_skills::control_flag(dir)?,
                    &boot_id,
                ))
                .envs(
                    kit_wanted_here
                        .as_ref()
                        .map(|file| ("PAI_BRIDGE_CAMERA_WANTED", file)),
                )
                .envs(kit_push.iter().flat_map(|push| push.bridge.clone()))
                .process_group(0)
                .spawn_part()?,
        );
        if pai_sim::kit::listening(port, Duration::from_secs(5)) {
            eprintln!(
                "pai-sim: the developer kit is on 127.0.0.1:{port} (no pairing): export ROBOT=127.0.0.1:{port}"
            );
        } else {
            eprintln!("pai-sim: the developer kit's door is not answering on 127.0.0.1:{port}");
        }
    }
    eprintln!(
        "pai-sim: up on {listen}; pair with: pai-sim code {}",
        dir.display()
    );
    if let Some(log) = pai_sim::quiet::log() {
        let page = args.iter().any(|arg| arg.starts_with("--page"));
        if let Some(Ok(link)) = page.then(|| std::fs::read_to_string(dir.join("page.link"))) {
            pai_sim::quiet::say(&format!(
                "the lamp's page: {} (camera, mic, speaker)",
                link.trim()
            ));
        }
        if let Some(port) = kit_port {
            pai_sim::quiet::say(&format!(
                "in another terminal: export ROBOT=127.0.0.1:{port}"
            ));
        }
        pai_sim::quiet::say(&format!("log: {}", log.display()));
    }
    // What a program can use of the room, said once: the host's camera and microphone are closed unless asked for.
    eprintln!(
        "pai-sim: speaker stream on; camera {}; microphone {}",
        if camera_always {
            "open always (--camera=always)"
        } else if wall {
            "the simulated head's; the browser's, once its page turns it on, is on the room's wall, while a program is looking"
        } else if page_camera {
            "the browser's, once its page turns it on, while a program is looking"
        } else if camera_on_mark {
            "open while a computer's camera mark is on (--camera)"
        } else {
            "off (start with --camera to turn it on)"
        },
        if page_audio {
            "the browser's, once its page turns it on"
        } else if microphone_on {
            "on (--microphone)"
        } else {
            "off (start with --microphone to turn it on)"
        }
    );
    // Last, so the link is the line left on the screen.
    if let Some(page) = &page {
        page.announce();
    }
    // The real voice, last (it asks the bus and the door's parts): under the same watcher, with the environment
    // real_voice.rs names and none of the switches a desktop must not pass. If it ends, one line and the lamp stays up.
    let mut voice: Option<pai_sim::real_voice::Voice<'_>> = match (&real_voice, &voice_plan) {
        (Some(first), Some(plan)) => {
            let mut first_launch = Some(first.clone());
            let owner = std::process::id();
            let started = pai_sim::real_voice::Voice::start(move || {
                // The first start uses what is prepared above; a later one prepares again (new key copy, new session).
                let launch = match first_launch.take() {
                    Some(prepared) => prepared,
                    None => plan.prepare()?,
                };
                let given = pai_sim::real_voice::environment(&launch, std::env::vars_os());
                let mut command = pai_sim::real_voice::watched_command(&launch, owner, given);
                command.stderr(std::process::Stdio::piped());
                eprintln!(
                    "pai-sim: real voice started ({}; session {})",
                    if plan.second {
                        "the second route, the one a customer lamp runs"
                    } else {
                        "the Live route, not a customer lamp's"
                    },
                    launch.session.display()
                );
                command.spawn_part()
            })?;
            Some(started)
        }
        _ => None,
    };
    // The body is restarted when it ends (a busy laptop can make it miss a
    // servo reply and the real body then stops, as it should), with its why
    // said; more than five times in ten minutes, or the door or a part of pai-sim
    // ending, ends the lamp.
    let mut restarts: Vec<std::time::Instant> = Vec::new();
    // An interrupt or a TERM ends the lamp the orderly way (the parts stop and the still goes), not by being cut off.
    let interrupted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for signal in [
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGHUP,
    ] {
        let _ = signal_hook::flag::register(signal, std::sync::Arc::clone(&interrupted));
    }
    loop {
        thread::sleep(Duration::from_millis(500));
        let mut ended = false;
        if interrupted.load(std::sync::atomic::Ordering::Relaxed) {
            eprintln!("pai-sim: stopped by a signal");
            ended = true;
        }
        if let Some(thread) = threads.iter().find(|t| t.is_finished()) {
            eprintln!(
                "pai-sim: its {} thread ended (a panic, if nothing was said above)",
                thread.thread().name().unwrap_or("unnamed")
            );
            ended = true;
        }
        if let Ok(Some(status)) = body.try_wait() {
            eprintln!(
                "pai-sim: pai-body ended ({status}): {}",
                why_body_ended(dir)
            );
            restarts.retain(|at| at.elapsed() < Duration::from_secs(600));
            if restarts.len() >= 5 {
                eprintln!("pai-sim: pai-body ended five times in ten minutes: giving up");
                ended = true;
            } else {
                restarts.push(std::time::Instant::now());
                match body_command(
                    &bin,
                    dir,
                    &bus_root,
                    expression,
                    sounds,
                    scene_clock.as_deref(),
                )
                .and_then(|mut c| c.spawn_part())
                {
                    Ok(next) => {
                        body = next;
                        eprintln!("pai-sim: pai-body started again");
                    }
                    Err(error) => {
                        eprintln!("pai-sim: pai-body did not start again: {error}");
                        ended = true;
                    }
                }
            }
        }
        if children
            .iter_mut()
            .any(|c| matches!(c.try_wait(), Ok(Some(_))))
        {
            eprintln!("pai-sim: pai-control ended");
            ended = true;
        }
        // The agent going is not the lamp going: stop its other parts and say where to look.
        if agent_parts
            .iter_mut()
            .any(|c| matches!(c.try_wait(), Ok(Some(_))))
        {
            eprintln!(
                "pai-sim: --agent: a part of the agent ended, so the lamp goes on without it; see the logs in {}",
                dir.join("agent").display()
            );
            pai_sim::agent::stop(&mut agent_parts);
        }
        if let Some(running) = voice.as_mut() {
            match running.poll() {
                pai_sim::real_voice::Poll::Running => {}
                pai_sim::real_voice::Poll::Again(line) => eprintln!("pai-sim: {line}"),
                pai_sim::real_voice::Poll::Gone(line) => {
                    eprintln!("pai-sim: {line}");
                    // Its watcher has removed the key's copy; this makes sure.
                    if let Some(launch) = &real_voice {
                        pai_sim::real_voice::remove_key_home(&launch.key_home);
                    }
                    voice = None;
                }
            }
        }
        if let Some(child) = controls.as_mut()
            && matches!(child.try_wait(), Ok(Some(_)))
        {
            eprintln!("pai-sim: pai-controls ended");
            ended = true;
        }
        if let Some(child) = world_part.as_mut()
            && matches!(child.try_wait(), Ok(Some(_)))
        {
            eprintln!("pai-sim: the MuJoCo world ended: the lamp runs on with its own model");
            world_part = None;
        }
        extras.retain_mut(|(name, child)| {
            let gone = matches!(child.try_wait(), Ok(Some(_)));
            if gone {
                eprintln!("pai-sim: {name} ended; the lamp goes on without it");
            }
            !gone
        });
        if let Some(child) = kit.as_mut()
            && matches!(child.try_wait(), Ok(Some(_)))
        {
            eprintln!("pai-sim: pai-bridge ended");
            ended = true;
        }
        if ended {
            // The parts run in their own process groups under a watcher shell:
            // end each group, not only the shell.
            children.push(body);
            children.extend(controls);
            children.extend(kit);
            pai_sim::agent::stop(&mut agent_parts);
            children.extend(world_part.take());
            children.extend(extras.drain(..).map(|(_, child)| child));
            children.extend(
                voice
                    .as_mut()
                    .and_then(pai_sim::real_voice::Voice::take_child),
            );
            if let Some(launch) = &real_voice {
                pai_sim::real_voice::remove_key_home(&launch.key_home);
            }
            end_parts(&mut children, PARTS_CLOSE_WITHIN);
            return Err(std::io::Error::other("the lamp ended"));
        }
    }
}

/// `--gaze` for the MuJoCo head camera: counts of base yaw and head pitch that bring a face from the right and the
/// bottom edge to the middle (atan(tan 30 deg x 4/3) = 37.6 deg and 30 deg, at 4096 counts a turn).
const GAZE: &str = "428,341";

/// The real `pai-body` on the simulated servo bus; its exit reports go to
/// `DIR/body.log`, one after another.
fn body_command(
    bin: &Path,
    dir: &Path,
    bus_root: &Path,
    expression: bool,
    sounds: bool,
    scene_clock: Option<&Path>,
) -> std::io::Result<Command> {
    let counts = body_counts()?;
    let d = |name: &str| dir.join(name).display().to_string();
    // A real V1 lamp's reach (as lamp-75c9's product unit has it): its own map, read and holding, and the app's reach under it,
    // so a computer's hold and look go as far as on that lamp and no farther. The map is written here, this user's, and taken by
    // `--reach-map-owner-self on` (the body's opt-in for the virtual lamp; no product unit passes it).
    let map = pai_sim::reach::write_map(dir, &counts)?;
    let mut command = watched(bin.join("pai-body"));
    if expression {
        command.env(pai_sim::kit_parts::BODY.0, pai_sim::kit_parts::BODY.1);
    }
    command
        .env("PAI_BUS", "on")
        .env("PAI_BUS_ROOT", bus_root)
        .env("PAI_BODY_REACH_MAP_FILE", &map);
    command
        // As the product while someone is there (#7301): it stays up, from the `room/presence` this sim says (people.rs),
        // instead of folding 90 s after the last request; and at rest nothing moves it by a clock (`--idle off`, #12872).
        .args([
            "--device",
            &d("servo"),
            "--unit-id",
            pai_sim::reach::UNIT,
            "--lock-directory",
            &d("locks"),
        ])
        .args([
            "--mood-socket",
            &d("mood.sock"),
            "--lease-socket",
            &d("lease.sock"),
        ])
        .args([
            "--reach",
            "150,15,1,250",
            "--speed",
            "300",
            "--servo-speed",
            "1000",
        ])
        .args([
            "--servo-acceleration",
            "60",
            "--stand-share",
            "100",
            "--stand-seconds",
            "6",
        ])
        .args([
            "--awake-seconds",
            "90",
            "--idle",
            "off",
            "--force-limit",
            "600",
        ])
        .args([
            "--home",
            &counts_arg(&counts.home),
            "--folded-arm",
            &counts_arg(&counts.folded_arm),
        ])
        .args([
            "--stand",
            &counts_arg(&counts.stand),
            "--pitch-window",
            "1740,2030",
            "--torque",
            "on",
        ])
        // Where a face is, as pai-eyes says it on a lamp: the MuJoCo world (`tools/mujoco`) sends the person
        // stand-in's head there from its own geometry; nothing else does. `--gaze`: the MuJoCo head camera's
        // (60 degrees high at 4:3: 37.6 degrees from the middle to the right edge, 30 to the bottom; more yaw turns
        // right, more pitch tips the head down), in counts. A scene's faces are in the product camera's picture
        // (`head_settle::CAMERA_TURN`), which the body has by itself, as on a lamp.
        .args(["--gaze-socket", &d("gaze.sock")]);
    if scene_clock.is_none() {
        command.args(["--gaze", GAZE]);
    }
    command.args(lease_holder(rustix::process::getuid().as_raw()));
    command.args(["--reach-map-owner-self", "on"]);
    // The mood socket and `body/request` let in this user's own programs: a virtual lamp has no lamp user or units. The body
    // refuses it as root or as the lamp's user, so a product unit cannot carry it.
    command.args(["--accept-own-user", "on"]);
    // On a scene's clock its `robot/outcome` is the scene's (`brain::SCENE_CLOCK_PARTS`); its pose and joints stay the host's.
    let mut clock = Vec::new();
    pai_sim::brain::on_scene_clock("pai-body", &mut clock, scene_clock);
    command.args(clock);
    // With the real pai-name on the bus the body turns to a call, as the product unit has it.
    command.args(pai_sim::sounds::body_arguments(sounds));
    command
        .stdout(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("body.log"))?,
        )
        .process_group(0);
    Ok(command)
}

/// On a desktop pai-control runs as the developer, not as `lampos` under
/// systemd, so pai-body must be told to let this user hold the body (its own
/// opt-in, never passed by a product unit). Root may hold already, and
/// pai-body refuses the option for uid 0 (a container, `sudo`). A pai-body
/// from before that option does not start: its reason is in body.log.
fn lease_holder(uid: u32) -> Vec<String> {
    if uid == 0 {
        return Vec::new();
    }
    vec!["--lease-holder-uid".to_owned(), uid.to_string()]
}

/// Why the body ended, from the exit report it printed (`body.stop`), else
/// the last line it wrote.
fn why_body_ended(dir: &Path) -> String {
    let text = std::fs::read_to_string(dir.join("body.log")).unwrap_or_default();
    why_in(&text)
}

/// The reason in a body log: the stop of the last exit report, else (a body that
/// refused to start prints its reason as the report's other fields or as plain
/// text) the last line of the log itself, cut short.
fn why_in(text: &str) -> String {
    let last = text.lines().rev().find(|line| !line.trim().is_empty());
    let stop = last.and_then(|line| {
        let report: serde_json::Value = serde_json::from_str(line).ok()?;
        stop_said(&report["body"]["stop"])
    });
    match (stop, last) {
        (Some(stop), _) => stop,
        (None, Some(line)) => {
            let line = line.trim();
            let cut: String = line.chars().take(400).collect();
            if line.chars().count() > 400 {
                format!("{cut}...")
            } else {
                cut
            }
        }
        (None, None) => "no exit report".to_owned(),
    }
}

/// A body's `stop`, said: its text, or for a stop given as an object (`{"kind":"bus","detail":"a reply did not come in time"}`,
/// the servos gone quiet) its kind and detail, else the object itself. None when there is no stop.
fn stop_said(stop: &serde_json::Value) -> Option<String> {
    match stop {
        serde_json::Value::Null => None,
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Object(_) => {
            Some(match (stop["kind"].as_str(), stop["detail"].as_str()) {
                (Some(kind), Some(detail)) => format!("{kind}: {detail}"),
                _ => stop.to_string(),
            })
        }
        other => Some(other.to_string()),
    }
}

/// A thread with a name, so that the lamp can say which one ended.
/// The stand-in voice on the say socket, and on the bus all a voice says. None beside the real one,
/// whose socket it is (`PAI_SAY_SOCKET`, VoicePlan): never two publishers, never a made-up privacy
/// reading beside a real one.
fn stand_in_voice(
    real_voice: bool,
    for_expression: bool,
    say: &Path,
    bus: &pai_bus::Bus,
    scene: Option<pai_sim::scene::Clock>,
    slide: bool,
) -> Option<thread::JoinHandle<()>> {
    if real_voice {
        return None;
    }
    // What it says is taken from the voice's own unit alone, on Linux by this process's row.
    pai_sim::units::standing_in("pai-voice.service", "root");
    let (say, bus) = (say.to_owned(), bus.clone());
    Some(spawn_named("say socket", move || {
        if let Err(error) = voice::serve_say_with_controls(&say, &bus, for_expression, scene, slide)
        {
            eprintln!("pai-sim: the say socket ended: {error}");
        }
    }))
}

/// How long the parts have to close down before they are killed. pai-sim serves their servo bus meanwhile, so pai-body runs its whole
/// rest after a move (2 s and more), and `tools/lamp-sim-check.sh` wants the lamp gone 3 s after the signal, half a second of which is
/// the main loop's own.
const PARTS_CLOSE_WITHIN: Duration = Duration::from_millis(1500);

/// Ends each part's group and returns only when the groups are empty. Waiting for the child alone is not enough: that is the watcher shell,
/// which the TERM ends at once while its part is still closing down, and a part of the old lamp that outlives pai-sim removes the socket a
/// new lamp has just made at the same path (a restart within a second lost `body/mood`). A group not empty `within` the time is killed.
fn end_parts(children: &mut [Child], within: Duration) {
    let groups: Vec<_> = children
        .iter()
        .filter_map(|child| rustix::process::Pid::from_raw(child.id() as i32))
        .collect();
    for child in children {
        if let Some(group) = rustix::process::Pid::from_raw(child.id() as i32) {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::TERM);
        }
        let _ = child.wait();
    }
    let until = std::time::Instant::now() + within;
    for group in groups {
        while rustix::process::test_kill_process_group(group) != Err(rustix::io::Errno::SRCH) {
            if std::time::Instant::now() >= until {
                let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn spawn_named(name: &str, work: impl FnOnce() + Send + 'static) -> thread::JoinHandle<()> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .expect("a thread")
}

/// The folder of the lamp that runs, for [`watched`].
static LAMP: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// A part of the lamp (`pai-body`, `pai-control`) under a shell that stops it
/// when pai-sim ends, even killed: the parts never outlive their lamp. A scene's `restart PROGRAM`
/// leaves a file ([`pai_sim::scene::again_path`]): the shell takes it away, kills the part and
/// starts it again within a second, as systemd does on a lamp.
fn watched(program: PathBuf) -> Command {
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    let again = LAMP.get().map(|dir| pai_sim::scene::again_path(dir, &name));
    let mut command = pai_sim::keys::command("sh");
    command
        .args([
            "-c",
            "\"$@\" & F=$!; \
             while kill -0 \"$OWNER\" 2>/dev/null && kill -0 $F 2>/dev/null; do \
             if [ -n \"$AGAIN\" ] && [ -e \"$AGAIN\" ]; then rm -f \"$AGAIN\"; kill -9 $F; wait $F 2>/dev/null; \
             \"$@\" & F=$!; echo \"pai-sim: ${1##*/} was killed, and is started again\" >&2; fi; \
             sleep 1; done; \
             kill $F 2>/dev/null; wait $F 2>/dev/null",
            "lamp-part",
        ])
        .arg(program)
        .env("AGAIN", again.unwrap_or_default())
        .env("OWNER", std::process::id().to_string());
    command
}

/// `watched`, in a process group of its own, as the lamp's end-of-run cleanup expects: it sends TERM to the group named by
/// the child's pid, and a shell that leads no group of its own is not found by that, so it would stay until pai-sim was
/// gone, while pai-sim waits for it.
fn watched_group(program: PathBuf) -> Command {
    let mut command = watched(program);
    command.process_group(0);
    command
}

/// A pairing code, from the running pai-control's admin socket.
fn code(dir: &Path, args: &[String]) -> std::io::Result<()> {
    let bin = option(args, "--bin-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_default()
        });
    let grants = option(args, "--grants").unwrap_or_else(|| ALL_GRANTS.to_owned());
    let status = watched(bin.join("pai-control"))
        .args([
            "code",
            "--grants",
            &grants,
            "--admin-socket",
            &dir.join("a.sock").display().to_string(),
        ])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(
            "pai-control did not give a code (is `pai-sim run` running for this DIR?)",
        ))
    }
}

#[cfg(test)]
mod tests {
    /// `--brain`, `--tasks` or a real voice on a build without `sim-paths` is refused with one line; with it, or with none of
    /// them, it is not.
    #[test]
    fn brain_or_tasks_without_sim_paths_is_refused_in_one_line() {
        let args = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        for flag in ["--brain", "--tasks"] {
            let line = super::without_sim_paths(&args(&["run", "d", flag]), false, false).unwrap();
            assert!(line.contains("sim-paths") && !line.contains('\n'), "{line}");
            assert_eq!(
                super::without_sim_paths(&args(&["run", "d", flag]), false, true),
                None
            );
        }
        assert_eq!(
            super::without_sim_paths(&args(&["run", "d", "--kit"]), false, false),
            None
        );
        let voice = args(&["run", "d", "--page", "--real-voice=second"]);
        assert!(super::without_sim_paths(&voice, true, false).is_some());
        assert_eq!(super::without_sim_paths(&voice, true, true), None);
        // With no key the stand-in voice speaks, and nothing asks the mind.
        assert_eq!(super::without_sim_paths(&voice, false, false), None);
    }

    /// The refusal reads pai-bus's own flag, which is what the bundle turns on (`--features pai-bus/sim-paths`, never `pai-sim/sim-paths`):
    /// a build with that flag is not refused, one without it is. Run it both ways (`cargo test -p pai-sim`, and with `--features pai-bus/sim-paths`).
    #[test]
    fn the_refusal_follows_the_buss_flag_as_the_bundle_builds_it() {
        let args = ["run", "d", "--brain"].map(String::from);
        assert_eq!(
            super::without_sim_paths(&args, false, pai_bus::sim_units::SIM_PATHS).is_none(),
            pai_bus::sim_units::SIM_PATHS
        );
    }

    /// A part that takes a moment to close down is gone when `end_parts` returns, not a moment after.
    #[test]
    fn the_end_of_a_run_waits_for_a_part_still_closing_down() {
        let mut children = [watched_group(PathBuf::from("/bin/sh"))
            .args(["-c", "trap 'sleep 0.5; exit 0' TERM; sleep 30 & wait"])
            .spawn()
            .unwrap()];
        let group = rustix::process::Pid::from_raw(children[0].id() as i32).unwrap();
        thread::sleep(Duration::from_millis(300));
        let began = std::time::Instant::now();
        super::end_parts(&mut children, Duration::from_secs(10));
        assert!(began.elapsed() >= Duration::from_millis(500));
        assert_eq!(
            rustix::process::test_kill_process_group(group),
            Err(rustix::io::Errno::SRCH)
        );
    }

    /// The end-of-run cleanup ends a watched part by TERM to the group of the child's pid: a part that leads its own group
    /// is gone within seconds, where one that does not stayed (and held pai-sim's `wait`, and so a CI job, open).
    #[test]
    fn a_watched_part_ends_when_its_own_group_is_ended() {
        let mut child = watched_group(PathBuf::from("/bin/sleep"))
            .arg("30")
            .spawn()
            .unwrap();
        let group = rustix::process::Pid::from_raw(child.id() as i32).unwrap();
        assert_eq!(rustix::process::getpgid(Some(group)).unwrap(), group);
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::TERM);
        let until = std::time::Instant::now() + Duration::from_secs(5);
        let ended = loop {
            if child.try_wait().unwrap().is_some() {
                break true;
            }
            if std::time::Instant::now() > until {
                break false;
            }
            thread::sleep(Duration::from_millis(50));
        };
        if !ended {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
            let _ = child.wait();
        }
        assert!(
            ended,
            "a watched part did not end within 5 s of its group's TERM"
        );
        // No orphan: the part itself (the shell's background child) and the shell's `sleep` are in the group too, so none is left.
        let empty = || {
            matches!(
                rustix::process::test_kill_process_group(group),
                Err(rustix::io::Errno::SRCH)
            )
        };
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while !empty() && std::time::Instant::now() < until {
            thread::sleep(Duration::from_millis(50));
        }
        if !empty() {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
        }
        assert!(
            empty(),
            "a process of a watched part's group was left after its TERM"
        );
    }

    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A scene's `restart`: the shell kills the part and starts it again, once for each file left.
    #[test]
    fn a_part_a_scene_restarts_is_killed_and_started_again() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sim-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = super::LAMP.get_or_init(|| dir);
        let (part, starts) = (dir.join("pai-mind"), dir.join("starts"));
        let script = format!(
            "#!/bin/sh\necho $$ >> '{}'\nexec sleep 60\n",
            starts.display()
        );
        std::fs::write(&part, script).unwrap();
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut shell = super::watched_group(part).spawn().unwrap();
        let began = |times: usize| {
            for _ in 0..200 {
                let text = std::fs::read_to_string(&starts).unwrap_or_default();
                if text.lines().count() >= times {
                    return text;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            panic!("it was not started {times} time(s)");
        };
        began(1);
        let again = pai_sim::scene::again_path(dir, "pai-mind");
        std::fs::write(&again, "").unwrap();
        let text = began(2);
        let pids: Vec<&str> = text.lines().collect();
        assert_ne!(pids[0], pids[1]);
        assert!(!again.exists(), "the file is taken away");
        let alive = |pid: &str| {
            let looked = std::process::Command::new("kill")
                .args(["-0", pid])
                .output();
            looked.unwrap().status.success()
        };
        assert!(!alive(pids[0]) && alive(pids[1]));
        std::process::Command::new("kill")
            .arg(pids[1])
            .status()
            .unwrap();
        shell.wait().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_stand_in_voice_never_runs_beside_the_real_one() {
        let dir = std::path::PathBuf::from(format!("/tmp/lsm-standin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bus = pai_bus::Bus::new(dir.join("bus")).unwrap();
        let say = dir.join("say.sock");
        assert!(stand_in_voice(true, false, &say, &bus, None, false).is_none());
        assert!(!say.exists() && bus.declaration("voice/privacy").unwrap().is_none());
        assert!(stand_in_voice(false, false, &say, &bus, None, false).is_some());
        let started = std::time::Instant::now();
        while !say.exists() {
            assert!(started.elapsed() < Duration::from_secs(5), "no say socket");
            thread::sleep(Duration::from_millis(10));
        }
        assert!(bus.declaration("voice/privacy").unwrap().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// On a scene's clock the body is given it, for its `robot/outcome` alone (`brain::SCENE_CLOCK_PARTS`); with none, nothing.
    /// A scene's faces are the product camera's, so there the body isn't told of another.
    #[test]
    fn on_a_scene_clock_the_body_is_given_it() {
        let dir = std::env::temp_dir().join(format!("lsm-clock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clock = dir.join("scene-clock");
        let args = |clock: Option<&Path>| -> Vec<String> {
            let command = body_command(
                Path::new("/nowhere"),
                &dir,
                Path::new("/nowhere/bus"),
                false,
                false,
                clock,
            )
            .unwrap();
            command
                .get_args()
                .filter_map(|arg| arg.to_str().map(str::to_owned))
                .collect()
        };
        let on = args(Some(&clock));
        let at = on
            .iter()
            .position(|arg| arg == "--clock-file")
            .expect("given the clock");
        assert_eq!(
            on[at + 1..at + 4],
            [
                clock.display().to_string(),
                "--boot-id".to_owned(),
                pai_sim::scene::BOOT_ID.to_owned()
            ]
        );
        assert!(!args(None).iter().any(|arg| arg == "--clock-file"));
        let told = |clock| args(clock).iter().any(|arg| arg == "--gaze");
        assert_eq!((told(Some(&clock)), told(None)), (false, true));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The virtual lamp's body gets a real V1 lamp's reach: its own map, read and holding (the file
    /// written into the run's folder, this user's), the app's reach under it, and the body's opt-in to a map owned by this user.
    #[test]
    fn the_body_takes_a_real_lamps_reach_with_its_own_map() {
        let dir = std::env::temp_dir().join(format!("lsm-reach-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let command = body_command(
            Path::new("/nowhere"),
            &dir,
            Path::new("/nowhere/bus"),
            false,
            false,
            None,
        )
        .unwrap();
        let env: std::collections::HashMap<_, _> = command
            .get_envs()
            .filter_map(|(key, value)| {
                Some((key.to_str()?.to_owned(), value?.to_str()?.to_owned()))
            })
            .collect();
        let map = dir.join(pai_sim::reach::FILE);
        assert_eq!(env["PAI_BODY_REACH_MAP_FILE"], map.display().to_string());
        let args: Vec<_> = command.get_args().filter_map(|arg| arg.to_str()).collect();
        let after = |flag: &str| {
            args.iter()
                .position(|arg| *arg == flag)
                .map(|at| args[at + 1])
        };
        assert_eq!(after("--reach-map-owner-self"), Some("on"));
        assert_eq!(after("--accept-own-user"), Some("on"));
        assert_eq!(after("--unit-id"), Some(pai_sim::reach::UNIT));
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&map).unwrap()).unwrap();
        assert_eq!(written["unit"], pai_sim::reach::UNIT);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn each_folder_names_its_own_lamp() {
        let (a, b) = (Path::new("/tmp/lamp-sim-a"), Path::new("/tmp/lamp-sim-b"));
        assert_ne!(lamp_name(a), lamp_name(b));
        assert_eq!(lamp_name(a), lamp_name(a));
        assert!(lamp_name(a).starts_with("virtual-") && lamp_name(a).len() == 14);
    }

    #[test]
    fn a_folder_others_can_write_to_is_named_as_the_lock_folders_trouble() {
        let base = std::env::temp_dir().join(format!("lsm-anc-{}", std::process::id()));
        let inner = base.join("a").join("b");
        std::fs::create_dir_all(&inner).unwrap();
        for folder in [&base, &base.join("a"), &inner] {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        // Private all the way up to the temp folder itself (usually 1777): the
        // first offender is above `base`, never `inner`.
        let found = writable_ancestor(&inner);
        assert!(
            found
                .as_ref()
                .is_none_or(|(folder, _, _)| !folder.starts_with(&base)),
            "{found:?}"
        );
        std::fs::set_permissions(base.join("a"), std::fs::Permissions::from_mode(0o775)).unwrap();
        let (folder, mode, why) = writable_ancestor(&inner).unwrap();
        assert_eq!(why, "writable by group or others");
        assert_eq!(folder, std::fs::canonicalize(base.join("a")).unwrap());
        assert_eq!(mode, 0o775);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The same table as pai-body's `lock_directory_policy_rejects_shared_or_untrusted_ancestors`.
    #[test]
    fn the_ancestor_rule_is_lamp_bodys() {
        for mode in [0o777, 0o1777, 0o775, 0o702] {
            assert!(ancestor_trouble(mode, 0, 1000).is_some(), "{mode:o}");
        }
        assert!(ancestor_trouble(0o755, 1001, 1000).is_some());
        assert!(ancestor_trouble(0o755, 0, 1000).is_none());
        assert!(ancestor_trouble(0o700, 1000, 1000).is_none());
        // The final folder's mode is checked by pai-body alone, on a folder pai-sim made 0700.
        assert!(ancestor_trouble(0o750, 1000, 1000).is_none());
    }

    #[test]
    fn only_a_user_other_than_root_is_named_to_the_body() {
        assert!(lease_holder(0).is_empty(), "root may hold already");
        assert_eq!(lease_holder(1000), ["--lease-holder-uid", "1000"]);
    }

    #[test]
    fn the_body_log_gives_the_stop_else_its_last_line() {
        assert_eq!(why_in(""), "no exit report");
        assert_eq!(
            why_in("{\"body\":{\"stop\":\"a hand held it\"}}\n"),
            "a hand held it"
        );
        // A body that refused to start: a report with no stop, or plain text.
        let refused = "{\"error\":\"lock directory ancestor is group/world writable\"}\n";
        assert_eq!(why_in(refused), refused.trim());
        assert_eq!(
            why_in("first\npai-body: bad flag\n\n"),
            "pai-body: bad flag"
        );
        let long = "x".repeat(500);
        assert!(why_in(&long).ends_with("...") && why_in(&long).len() < 410);
        // A stop given as an object (the servos gone quiet, the actors' owner on #11876): its kind and detail, never cut away.
        let port = format!(
            "{{\"port\":\"{}\",\"body\":{{\"stop\":{{\"kind\":\"bus\",\"detail\":\"a reply did not come in time\"}}}}}}\n",
            "p".repeat(500)
        );
        assert_eq!(why_in(&port), "bus: a reply did not come in time");
        assert_eq!(
            why_in("{\"body\":{\"stop\":{\"code\":3}}}\n"),
            "{\"code\":3}"
        );
    }
}
