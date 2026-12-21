//! Add-ons (`docs/addons.md`): a skill of kind `addon` loads only as one that
//! proposes, and the program writes its proposals on `addon/proposal` with
//! `PAI_ADDONS=on`, and nothing without it.
use pai_bus::Bus;
use pai_msgs::{AddonProposal, SkillEvent, SkillStage, VoiceState};
use pai_skills::{SkillKind, load};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};

/// An add-on folder named `name` in `dir`, with this `skill.toml`, as is.
fn addon_with(dir: &Path, name: &str, toml: &str) -> PathBuf {
    let skill = dir.join(name);
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: A partner's add-on.\n---\n"),
    )
    .unwrap();
    fs::write(skill.join("skill.toml"), toml).unwrap();
    skill
}

/// `docs/addons.md`'s emotion example: music lifts the lamp's mood.
const MUSIC: &str = r#"
kind = "addon"
version = "1.0.0"

[permissions]
topics = ["ears/classes", "voice/state"]
propose = ["mood"]

[trigger]
topic = "ears/classes"
field = "scores.music"
above = 0.7
for = "20s"
rearm = "ends"
cooldown = "15m"

[[while]]
topic = "voice/state"
field = "state"
equals = "resting"

[[do]]
propose = { act = "mood", why = "music", sure = 0.7, holds = "30s", mood = { energy = 0.1, for = "10m" } }
"#;

/// `docs/addons.md`'s light example: a warm evening breath.
const EVENING: &str = r#"
kind = "addon"
version = "1.0.0"
most_a_day = 1

[permissions]
topics = ["room/presence", "clock/local", "light/state"]
propose = ["light"]

[trigger]
name = "evening"
topic = "room/presence"
field = "someone"
equals = true
for = "2m"
during = { from = "19:00", to = "22:00" }
once_per_day = true

[[do]]
propose = { act = "light", why = "evening", sure = 0.6, holds = "30s", light = { colour = "warm", level = 2, pattern = { kind = "breathe", period = "8s" } } }
"#;

#[test]
fn the_documents_examples_load_as_add_ons_that_propose() {
    let dir = tempfile::tempdir().unwrap();
    let music = load(&addon_with(dir.path(), "happy-with-music", MUSIC)).unwrap();
    assert_eq!(music.kind, SkillKind::Addon);
    assert!(music.policy.is_empty(), "an add-on asks nobody here");
    assert_eq!(
        music.permissions.said(),
        "reads ears/classes, voice/state; proposes mood"
    );
    let proposals = music.proposals();
    let [proposal] = proposals.as_slice() else {
        panic!("{proposals:?}");
    };
    assert_eq!(proposal.addon, "happy-with-music");
    assert_eq!(proposal.version, "1.0.0");
    assert_eq!(proposal.holds_ms, 30_000);
    assert_eq!(proposal.mood.as_ref().unwrap().for_ms, 600_000);
    let evening = load(&addon_with(dir.path(), "evening-glow", EVENING)).unwrap();
    let proposals = evening.proposals();
    let [proposal] = proposals.as_slice() else {
        panic!("{proposals:?}");
    };
    assert_eq!(proposal.light.as_ref().unwrap().colour, "warm");
    assert_eq!(
        proposal.light.as_ref().unwrap().pattern.unwrap().period_ms,
        8_000
    );
}

/// What an add-on may not be, each refused with why (`docs/addons.md`).
#[test]
fn the_loader_refuses_an_add_on_anything_but_proposing() {
    let dir = tempfile::tempdir().unwrap();
    let cases: &[(&str, &str, &str)] = &[
        ("version = \"1.0.0\"\n", "", "says its version"),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nspeak = true",
            "speak in [permissions]",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nlight = true",
            "light in [permissions]",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nbody = true",
            "body in [permissions]",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nactions = [\"light_off\"]",
            "actions in [permissions]",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nknown_faces = true",
            "known_faces in [permissions]",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nlook = true",
            "look in [permissions]",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\ncamera = true",
            "camera in [permissions]",
        ),
        ("propose = [\"mood\"]\n", "", "lists what it may propose"),
        (
            "topics = [\"ears/classes\", \"voice/state\"]",
            "topics = [\"ears/classes\", \"voice/state\", \"voice/heard\"]",
            "reading voice/heard",
        ),
        (
            "topics = [\"ears/classes\", \"voice/state\"]",
            "topics = [\"ears/classes\", \"voice/state\", \"humans/faces/tracked\"]",
            "reading humans/faces/tracked",
        ),
        (
            "[[do]]\n",
            "[ask]\npolicy = \"unprompted\"\n\n[[do]]\n",
            "[ask]",
        ),
        (
            "version = \"1.0.0\"\n",
            "version = \"1.0.0\"\ntool = \"lift_mood\"\n",
            "a tool",
        ),
        (
            "[[do]]\npropose",
            "[[do]]\nsay = \"Music!\"\n\n[[do]]\npropose",
            "a step that is not a proposal",
        ),
        (
            "[[do]]\npropose",
            "[[do]]\nlight = { colour = \"warm\" }\n\n[[do]]\npropose",
            "a step that is not a proposal",
        ),
        // The act is checked against [permissions] propose where it leaves.
        (
            "propose = [\"mood\"]",
            "propose = [\"light\"]",
            "propose mood needs \"mood\"",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"dance\"]",
            "is not one of",
        ),
        ("sure = 0.7", "sure = 2.0", "sure is 0 to 1"),
        ("holds = \"30s\"", "holds = \"1m\"", "1 s to 30 s"),
        (
            "why = \"music\"",
            "why = \"because I said so\"",
            "why is one of",
        ),
        ("energy = 0.1", "energy = 0.5", "at most 0.1"),
        // The say grant (#2530 part 2): declared with propose naming say,
        // "quoted" only.
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\", \"say\"]",
            "declares say = \"quoted\"",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\"]\nsay = \"quoted\"",
            "goes with propose naming \"say\"",
        ),
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\", \"say\"]\nsay = \"spoken\"",
            "say is \"quoted\" only",
        ),
        // A note is refused at load until notes are typed (#2530).
        (
            "propose = [\"mood\"]",
            "propose = [\"mood\", \"note\"]",
            "\"note\" is refused for now",
        ),
        (
            "mood = { energy = 0.1, for = \"10m\" }",
            "mood = { energy = 0.1, for = \"10m\" }, note = \"Hi.\"",
            "the part its act names",
        ),
    ];
    for (n, (from, to, why)) in cases.iter().enumerate() {
        assert!(MUSIC.contains(from), "{from}");
        let name = format!("refused-{n}");
        let error = load(&addon_with(dir.path(), &name, &MUSIC.replacen(from, to, 1))).unwrap_err();
        assert!(error.contains(why), "{from:?} -> {to:?}: {error}");
    }
    // With no trigger it never starts itself, and a tool is refused.
    let lone = MUSIC.split("[trigger]").next().unwrap().to_owned()
        + "\n[[do]]\npropose = { act = \"mood\", why = \"music\", sure = 0.7, holds = \"30s\", mood = { energy = 0.1, for = \"10m\" } }\n";
    let error = load(&addon_with(dir.path(), "lone", &lone)).unwrap_err();
    assert!(error.contains("by its triggers alone"), "{error}");
    let gesture = EVENING
        .replace("propose = [\"light\"]", "propose = [\"move\"]")
        .replace(
            "light = { colour = \"warm\", level = 2, pattern = { kind = \"breathe\", period = \"8s\" } }",
            "gesture = \"backflip\"",
        )
        .replace("act = \"light\"", "act = \"move\"");
    let error = load(&addon_with(dir.path(), "flips", &gesture)).unwrap_err();
    assert!(error.contains("is not one of the body's"), "{error}");
    // One of the body's gestures, but not an add-on's (the first builder on
    // #2530, 22 Oct 04:25): refused; nod, curious and stretching load.
    let scan = gesture.replace("\"backflip\"", "\"scanning\"");
    let error = load(&addon_with(dir.path(), "scans", &scan)).unwrap_err();
    assert!(
        error.contains("a move is nod, curious or stretching"),
        "{error}"
    );
    for allowed in pai_msgs::ADDON_GESTURES {
        let moves = gesture.replace("\"backflip\"", &format!("\"{allowed}\""));
        load(&addon_with(dir.path(), &format!("moves-{allowed}"), &moves))
            .unwrap_or_else(|error| panic!("{allowed}: {error}"));
    }
}

/// #2530 part 2: an add-on that proposes `say` loads with its say grant,
/// which no other kind may declare.
#[test]
fn a_say_needs_the_quoted_grant_and_only_an_add_on_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let saying = MUSIC.replace(
        "propose = [\"mood\"]",
        "propose = [\"mood\", \"say\"]\nsay = \"quoted\"",
    );
    load(&addon_with(dir.path(), "says", &saying)).unwrap();
    let installable = MUSIC
        .replace("kind = \"addon\"", "kind = \"installable\"")
        .replace("propose = [\"mood\"]", "say = \"quoted\"");
    let error = load(&addon_with(dir.path(), "not-addon", &installable)).unwrap_err();
    assert!(error.contains("an add-on's say grant"), "{error}");
}

/// A skill that is not an add-on proposes nothing.
#[test]
fn only_an_add_on_proposes() {
    let dir = tempfile::tempdir().unwrap();
    let installable = MUSIC.replace("kind = \"addon\"", "kind = \"installable\"");
    let error = load(&addon_with(dir.path(), "not-addon", &installable)).unwrap_err();
    assert!(
        error.contains("[permissions] propose is an add-on's"),
        "{error}"
    );
    let step_only = installable
        .replace("propose = [\"mood\"]\n", "")
        .replace("[[while]]", "[ask]\npolicy = \"unprompted\"\n\n[[while]]");
    let error = load(&addon_with(dir.path(), "steps", &step_only)).unwrap_err();
    assert!(error.contains("propose is an add-on's step"), "{error}");
}

struct Running(Child);

impl Running {
    fn waiting(&mut self, deadline: Instant, root: &Path, what: &str) {
        let status = self.0.try_wait().unwrap();
        assert!(
            status.is_none(),
            "pai-skills exited {status:?} while waiting for {what}; stderr:\n{}",
            fs::read_to_string(root.join("stderr")).unwrap()
        );
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}; stderr:\n{}",
            fs::read_to_string(root.join("stderr")).unwrap()
        );
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A trigger on the voice resting, which an add-on may read.
const RESTING: &str = r#"
kind = "addon"
version = "1.2.0"

[permissions]
topics = ["voice/state"]
propose = ["say"]
say = "quoted"

[trigger]
topic = "voice/state"
field = "state"
equals = "resting"

[[do]]
propose = { act = "say", why = "quiet", sure = 0.5, holds = "10s", note = "The room is quiet." }
"#;

/// The program with one add-on, the switch `on` or not: what it wrote on
/// `addon/proposal` after the voice said it rests three times, and its
/// skill events.
fn the_program(on: bool) -> (Vec<AddonProposal>, Vec<SkillEvent>, bool) {
    let dir = tempfile::Builder::new()
        .prefix("ad")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let addon = "quiet-say";
    addon_with(&root.join("skills"), addon, RESTING);
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut events = bus.subscribe(SkillEvent::TOPIC, "test").unwrap();
    let mut proposals = bus.subscribe(AddonProposal::TOPIC, "judge").unwrap();
    // On the test's clock either way: no add-on is loaded, so nothing comes.
    let clock = Some(super::skills::Clock::at(root));
    let mut command = Command::new(env!("CARGO_BIN_EXE_pai-skills"));
    // The tests' stand-in for pai-voice's cgroup: their calls are the voice's.
    command.env("PAI_SKILLS_ANY_ASKER", "on");
    for (flag, path) in [
        ("--dir", root.join("skills")),
        ("--bus-root", root.join("bus")),
        ("--gaze-socket", root.join("gaze.sock")),
        ("--mood-socket", root.join("mood.sock")),
        ("--actions-socket", root.join("actions.sock")),
        ("--say-socket", root.join("say.sock")),
    ] {
        command.arg(flag).arg(path);
    }
    command
        .env_remove("PAI_SKILLS_ASK")
        .env_remove(pai_skills::ADDONS_ENVIRONMENT)
        .stderr(std::fs::File::create(root.join("stderr")).unwrap());
    if on {
        command.env(pai_skills::ADDONS_ENVIRONMENT, "on");
    }
    if let Some(clock) = &clock {
        command.args(clock.args());
    }
    // A boot for the claims: Linux reads its own; elsewhere it is given.
    command.args(["--boot-id", "test-boot"]);
    let mut running = Running(command.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(10);
    let subscribed = if let Some(clock) = &clock {
        while !std::fs::read_to_string(root.join("stderr"))
            .unwrap()
            .contains("pai-skills: loaded ")
        {
            running.waiting(deadline, root, "the loaded announcement");
            std::thread::sleep(Duration::from_millis(10));
        }
        // The loaded line precedes subscription setup. A skip requested
        // after that line is taken after setup, so its acknowledgement
        // makes this absence check independent of a startup sleep (#1806).
        running.waiting(deadline, root, "the startup acknowledgement");
        clock.skip(Duration::ZERO);
        !bus.subscribers(VoiceState::TOPIC).unwrap().is_empty()
    } else {
        loop {
            running.waiting(deadline, root, "the voice/state subscription");
            if !bus.subscribers(VoiceState::TOPIC).unwrap().is_empty() {
                break true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let mut voice = bus
        .publisher_declared(VoiceState::TOPIC, &VoiceState::declaration(), "voice")
        .unwrap();
    let mut seen = Vec::new();
    for publication in 1..=3 {
        voice
            .publish_json(1, &serde_json::json!({ "state": "resting" }))
            .unwrap();
        if let Some(clock) = &clock {
            // No add-on is loaded, so there can be no completion event.
            // A zero skip takes in any input already sent without moving
            // the clock ahead; the absence drains below still run.
            clock.skip(Duration::ZERO);
        } else {
            // Each proposal or limit refusal completes before the next
            // trigger. Latest-state publications could otherwise coalesce,
            // and a clock acknowledgement alone does not clear a busy run.
            let deadline = Instant::now() + Duration::from_secs(10);
            let what = format!("{addon} completion after publication {publication}");
            loop {
                running.waiting(deadline, root, &what);
                let wait = deadline
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(100));
                if let Some(message) = events.recv(wait).unwrap() {
                    let event = message.parse::<SkillEvent>().unwrap();
                    let done = event.skill == addon && event.stage == SkillStage::Done;
                    seen.push(event);
                    if done {
                        break;
                    }
                }
            }
        }
    }
    let mut written = Vec::new();
    while let Some(message) = proposals.recv(Duration::from_millis(500)).unwrap() {
        written.push(message.parse::<AddonProposal>().unwrap());
    }
    while let Some(message) = events.recv(Duration::from_millis(100)).unwrap() {
        seen.push(message.parse::<SkillEvent>().unwrap());
    }
    (written, seen, subscribed)
}

/// An add-on is never loaded and nothing is written, with `PAI_ADDONS=on`
/// or not: their judge, pai-addons, is gone (Brain v3, 20 Dec 2026).
#[test]
fn no_add_on_is_loaded_and_nothing_is_written_with_the_switch_or_not() {
    for on in [false, true] {
        let (written, events, subscribed) = the_program(on);
        assert!(!subscribed, "an add-on was loaded (switch {on})");
        assert!(written.is_empty(), "{written:?}");
        assert!(events.is_empty(), "{events:?}");
    }
}
