//! The real `pai-controls`, started beside the lamp when asked (`pai-sim run DIR --controls`): it
//! publishes `controls/state` on the lamp's bus, which a real `pai-voice`'s privacy route waits
//! for. No stand-in: on a desktop it runs as it does on a lamp with no slide
//! (`PAI_PRIVACY_CONTROLS=no-slide`, no pins file, so it reads no pin and reports its input as
//! missing) and says `no_privacy_slide` on every state, on this boot's clock, as the voice's
//! fence requires (`crates/voice/src/privacy_bus.rs`). The optional `--slide` reads a simulated switch through the product file reader.
//!
//! With `--pads` its head can be touched: it reads the product's four pads (and its button) from `DIR/pads`, by their names (`none`:
//! no hand), as they would read their lines ([`with_pads`]), so what is a tap, a stroke or a hold is the product's own.
//!
//! On a scene's clock ([`crate::brain::scene_clock`]) the real one can't be heard: it stamps this
//! boot's clock, which a reader on the scene's refuses. There pai-sim says the same state itself
//! ([`on_a_scene`]), so `pai-gate` opens the senses as on a lamp with no slide, until the scene
//! moves one (`slide closed`).
use crate::scene::{Clock, Slide};
use pai_bus::Bus;
use pai_msgs::{
    ClockStamp, ControlFault, ControlGesture, ControlIntent, ControlSource, ControlsState, Gesture,
    HoldTier, PrivacySwitch,
};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The flag that starts it; off unless given, because nothing uses it before a real voice does.
pub const FLAG: &str = "--controls";
/// The binary, beside `pai-control` and `pai-body`.
pub const PROGRAM: &str = "pai-controls";
/// The route with no slide wired (`crates/controls/src/privacy.rs`).
pub const ROUTE: (&str, &str) = ("PAI_PRIVACY_CONTROLS", "no-slide");

/// The flag that gives the real `pai-controls` a head to touch ([`with_pads`]); it starts it too.
pub const PADS_FLAG: &str = "--pads";
/// Use the product slide reader on a real-time virtual lamp, in addition to the pads.
pub const SLIDE_FLAG: &str = "--slide";
/// The switch persists across restarts. Only an explicit open position permits hearing.
pub const SLIDE: &str = "slide";

/// The file in `DIR` that names the pads touched now.
pub const PADS: &str = "pads";
/// The product's pins: the pads' names, lines and pace are taken from it.
const PRODUCT_PINS: &str = include_str!("../../../deploy/product/settings/controls-pins.json");
/// The product's settings, which name the same inputs.
const PRODUCT_CONFIG: &str = include_str!("../../../deploy/product/settings/controls.json");

/// The launch with a head: the product's pads, and its button (`primary`), read from `DIR/pads` (`--touch-from`), which
/// says no hand yet. The reset and the slide stay out: a computer has no line to read them from.
pub fn with_pads(launch: Launch, dir: &Path) -> io::Result<Launch> {
    with_inputs(launch, dir, false)
}

/// Give the product reader a file for each input instead of GPIO. Never give it a reset pin.
pub fn with_inputs(mut launch: Launch, dir: &Path, slide: bool) -> io::Result<Launch> {
    let mut pins: serde_json::Value = serde_json::from_str(PRODUCT_PINS)?;
    if let Some(pins) = pins.as_object_mut() {
        pins.remove("reset");
        if !slide {
            pins.remove("privacy");
        }
    }
    let (config, file) = (dir.join("controls.json"), dir.join("controls-pins.json"));
    let touched = dir.join(PADS);
    std::fs::write(&config, PRODUCT_CONFIG)?;
    std::fs::write(&file, serde_json::to_vec_pretty(&pins)?)?;
    std::fs::write(&touched, "none")?;
    launch.args.extend([
        "--touch".to_owned(),
        "--config".to_owned(),
        config.display().to_string(),
        "--pins".to_owned(),
        file.display().to_string(),
        "--touch-from".to_owned(),
        touched.display().to_string(),
    ]);
    if slide {
        let switch = dir.join(SLIDE);
        match std::fs::File::create_new(&switch) {
            Ok(mut file) => std::io::Write::write_all(&mut file, b"open")?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
        launch.env.retain(|(key, _)| key != ROUTE.0);
        launch.env.push((ROUTE.0.into(), "on".into()));
        launch
            .args
            .extend(["--privacy-from".into(), switch.display().to_string()]);
    }
    Ok(launch)
}

/// Only a fresh acquisition by the controls process counts. A missing or stale
/// sample denies hearing but is not evidence that the switch is physically shut.
pub fn slide_reading(bus: &Bus, clock: &str) -> Option<PrivacySwitch> {
    let msg = bus.latest(ControlsState::TOPIC).ok()??;
    if msg.expired
        || msg.header.source != "controls"
        || msg.header.type_name.as_deref() != Some(ControlsState::TYPE)
    {
        return None;
    }
    let state = msg.parse::<ControlsState>().ok()?;
    state.check().ok()?;
    if !state.enabled || state.no_privacy_slide || state.stamp.at_us > pai_ipc::monotonic_us() {
        return None;
    }
    state
        .privacy
        .filter(|s| s.fresh_at(clock, pai_ipc::monotonic_us()))
}

/// The switch should not queue sound between two ring ticks if it was shut and
/// reopened in that time. Only admit stimuli from the current open interval.
pub fn open_for_input(dir: &Path) -> bool {
    let switch = dir.join(SLIDE);
    let Ok(since) = switch.metadata().and_then(|m| m.modified()) else {
        return false;
    };
    std::fs::read_to_string(switch).is_ok_and(|s| s.trim() == "open")
        && ["hear", "sound", "clap"].iter().all(|name| {
            match dir.join(name).metadata().and_then(|m| m.modified()) {
                Ok(at) => at >= since,
                Err(e) => e.kind() == io::ErrorKind::NotFound,
            }
        })
}

/// Whether `--controls` was given to `pai-sim run`, or `--pads` or `--slide`, which need it.
pub fn wanted(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg == FLAG || arg == PADS_FLAG || arg == SLIDE_FLAG)
}

/// What to run: the program, its arguments and the environment it is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// The binary, or why it is not there: said before anything else of the lamp starts.
pub fn present(bin: &Path) -> Result<PathBuf, String> {
    let program = bin.join(PROGRAM);
    if program.is_file() {
        Ok(program)
    } else {
        Err(format!(
            "--controls needs {PROGRAM} in {} (build it: cargo build --release -p pai-controls)",
            bin.display()
        ))
    }
}

/// `pai-controls serve --enable` on the lamp's bus and this boot's clock, with the no-slide route.
/// Refused in words when the binary is not beside the others.
pub fn launch(bin: &Path, bus_root: &Path, boot_id: &str) -> Result<Launch, String> {
    let program = present(bin)?;
    Ok(Launch {
        program,
        args: vec![
            "serve".to_owned(),
            "--enable".to_owned(),
            "--bus-root".to_owned(),
            bus_root.display().to_string(),
            "--clock-id".to_owned(),
            boot_id.to_owned(),
        ],
        env: vec![(ROUTE.0.to_owned(), ROUTE.1.to_owned())],
    })
}

/// `controls/state` on a scene's clock, until the process ends: what the real `pai-controls` says on
/// a computer (no slide wired, its input missing), said at each step of `clock`, which `bus` is on.
/// Once the scene says `slide open` or `slide closed`, the state carries that slide, at once, and
/// after `press` the button's last short press, which is a stop.
pub fn on_a_scene(bus: &Bus, clock: &Clock) -> io::Result<()> {
    let mut out = bus.publisher_declared(
        ControlsState::TOPIC,
        &ControlsState::declaration(),
        "controls",
    )?;
    out.stamp_monotonic_clock();
    let session_id = out.boot().to_owned();
    let (mut said, mut sequence) = (None, 0);
    loop {
        let (at_us, slide) = (bus.now().monotonic_us, clock.slide());
        let pressed_us = clock.pressed_us().filter(|pressed_us| *pressed_us <= at_us);
        if said != Some((at_us, slide, pressed_us)) {
            sequence += 1;
            said = Some((at_us, slide, pressed_us));
            let mut now = state(&session_id, at_us, sequence, slide);
            now.latest_stop = pressed_us.map(|at_us| pressed(&session_id, at_us));
            now.event_sequence = pressed_us.unwrap_or_default();
            let _ = out.publish_json(at_us, &now);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A tap of the base's button at `at_us`. The time is its number too: no two presses share one.
fn pressed(session_id: &str, at_us: u64) -> ControlGesture {
    ControlGesture {
        stamp: ClockStamp {
            clock_id: crate::scene::BOOT_ID.to_owned(),
            at_us,
            sequence: at_us,
        },
        session_id: session_id.to_owned(),
        source: ControlSource::Button,
        name: "base".to_owned(),
        gesture: Gesture::Tap,
        intent: ControlIntent::Stop,
        duration_us: at_us.min(120_000),
        released_us: at_us,
        enabled: true,
    }
}

fn state(session_id: &str, at_us: u64, sequence: u64, slide: Slide) -> ControlsState {
    let stamp = ClockStamp {
        clock_id: crate::scene::BOOT_ID.to_owned(),
        at_us,
        sequence,
    };
    ControlsState {
        privacy: (slide != Slide::NotWired).then(|| PrivacySwitch {
            stamp: stamp.clone(),
            reader_session_id: session_id.to_owned(),
            muted: Some(slide == Slide::Closed),
            fault: None,
        }),
        stamp,
        session_id: session_id.to_owned(),
        enabled: true,
        ready: false,
        fault: Some(ControlFault::Missing),
        buttons: Vec::new(),
        head_active: false,
        base_ready: false,
        base_held_us: None,
        base_tier: HoldTier::None,
        latest_stop: None,
        latest_mute: None,
        event_sequence: 0,
        rejected_inputs: 0,
        no_privacy_slide: slide == Slide::NotWired,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    fn folder(name: &str) -> PathBuf {
        let dir = crate::test_root().join(format!("lsm-controls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_flag_is_off_unless_given() {
        let args = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        assert!(!wanted(&args(&["pai-sim", "run", "/d", "--camera"])));
        assert!(wanted(&args(&["pai-sim", "run", "/d", "--controls"])));
        assert!(
            !wanted(&args(&["pai-sim", "run", "/d", "--controls=off"])),
            "only the exact flag"
        );
    }

    /// A reader on the scene's clock hears the state, sound and fresh, again after the clock moves.
    #[test]
    fn on_a_scene_clock_the_no_slide_state_is_heard_at_each_step() {
        let dir = folder("scene");
        let clock = crate::scene::make_clock(&dir).unwrap();
        let bus = clock.bus(&dir.join("bus")).unwrap();
        let mut states = bus
            .subscribe_typed(ControlsState::TOPIC, "test", ControlsState::TYPE)
            .unwrap();
        {
            let (bus, clock) = (bus.clone(), clock.clone());
            std::thread::spawn(move || on_a_scene(&bus, &clock));
        }
        for _ in 0..3 {
            let now_us = clock.read().unwrap().monotonic_us;
            loop {
                let message = states
                    .recv(Duration::from_secs(5))
                    .unwrap()
                    .expect("no controls/state on the scene's clock");
                let state: ControlsState = message.parse().unwrap();
                state.check().unwrap();
                assert!(state.no_privacy_slide && state.privacy.is_none());
                assert_eq!(state.session_id, message.header.boot);
                if state.stamp.at_us == now_us {
                    break;
                }
            }
            clock.advance(crate::scene::LOOK_EVERY).unwrap();
        }
        // The scene moves the slide: said at once, with the clock where it is.
        for (slide, muted) in [
            (Slide::Closed, Some(true)),
            (Slide::Open, Some(false)),
            (Slide::NotWired, None),
        ] {
            clock.leave_slide(slide).unwrap();
            loop {
                let message = states
                    .recv(Duration::from_secs(5))
                    .unwrap()
                    .expect("the slide's move was not said");
                let state: ControlsState = message.parse().unwrap();
                state.check().unwrap();
                let said = state.privacy.and_then(|switch| switch.muted);
                if said == muted && state.no_privacy_slide == muted.is_none() {
                    assert!(state.latest_stop.is_none(), "nobody pressed the button");
                    break;
                }
            }
        }
        // The scene presses the button: a stop, said at once and kept.
        let now_us = clock.read().unwrap().monotonic_us;
        clock.leave_press(Some(now_us)).unwrap();
        loop {
            let message = states
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("the press was not said");
            let state: ControlsState = message.parse().unwrap();
            state.check().unwrap();
            if let Some(press) = state.latest_stop {
                assert_eq!(
                    (press.stamp.at_us, press.intent),
                    (now_us, ControlIntent::Stop)
                );
                break;
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_binary_is_said_in_words_with_the_way_to_build_it() {
        let dir = folder("missing");
        let refusal = launch(&dir, Path::new("/bus"), "boot").unwrap_err();
        assert!(
            refusal.contains("--controls needs pai-controls")
                && refusal.contains("cargo build --release -p pai-controls"),
            "{refusal}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_is_started_on_the_lamps_bus_and_boot_with_the_no_slide_route_and_no_pins() {
        let dir = folder("argv");
        std::fs::write(dir.join(PROGRAM), "#!/bin/sh\n").unwrap();
        let made = launch(&dir, Path::new("/lamp/bus"), "boot-1234").unwrap();
        assert_eq!(made.program, dir.join(PROGRAM));
        assert_eq!(
            made.args,
            [
                "serve",
                "--enable",
                "--bus-root",
                "/lamp/bus",
                "--clock-id",
                "boot-1234"
            ]
        );
        assert_eq!(
            made.env,
            [("PAI_PRIVACY_CONTROLS".to_owned(), "no-slide".to_owned())]
        );
        assert!(
            !made.args.iter().any(|a| a == "--pins" || a == "--touch"),
            "no pins file, no touch path: nothing to read"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slide_is_wired_to_the_product_reader_and_stays_closed_over_restart() {
        let dir = folder("slide");
        std::fs::write(dir.join(PROGRAM), "#!/bin/sh\n").unwrap();
        let plain = launch(&dir, Path::new("/lamp/bus"), "boot-1234").unwrap();
        let made = with_inputs(plain.clone(), &dir, true).unwrap();
        assert_eq!(made.env, [(ROUTE.0.to_owned(), "on".to_owned())]);
        let switch = dir.join(SLIDE);
        assert!(
            made.args
                .ends_with(&["--privacy-from".into(), switch.display().to_string()])
        );
        assert_eq!(std::fs::read_to_string(&switch).unwrap(), "open");
        let pins: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("controls-pins.json")).unwrap())
                .unwrap();
        assert!(pins.get("privacy").is_some() && pins.get("reset").is_none());
        crate::stimuli::do_word(&dir, &["slide", "closed"])
            .unwrap()
            .unwrap();
        with_inputs(plain, &dir, true).unwrap();
        assert_eq!(std::fs::read_to_string(&switch).unwrap(), "closed");
        assert!(crate::stimuli::do_word(&dir, &["slide", "bogus"]).is_none());
    }

    #[test]
    fn a_quick_reopen_does_not_admit_an_earlier_sound() {
        let dir = folder("slide-time");
        assert!(!open_for_input(&dir));
        let words = std::fs::File::create(dir.join("hear")).unwrap();
        words
            .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1))
            .unwrap();
        std::fs::write(dir.join(SLIDE), "open").unwrap();
        assert!(!open_for_input(&dir));
        words.set_modified(std::time::SystemTime::now()).unwrap();
        assert!(open_for_input(&dir));
        std::fs::write(dir.join(SLIDE), "closed").unwrap();
        assert!(!open_for_input(&dir));
    }

    #[test]
    fn with_pads_it_reads_the_products_pads_from_a_file_and_no_line() {
        let asked = ["pai-sim", "run", "/d", "--pads"].map(str::to_owned);
        assert!(wanted(&asked));
        let dir = folder("pads");
        std::fs::write(dir.join(PROGRAM), "#!/bin/sh\n").unwrap();
        let plain = launch(&dir, Path::new("/lamp/bus"), "boot-1234").unwrap();
        let made = with_pads(plain.clone(), &dir).unwrap();
        assert_eq!(made.env, plain.env);
        let (pins, pads) = (dir.join("controls-pins.json"), dir.join(PADS));
        assert_eq!(
            made.args[plain.args.len()..],
            [
                "--touch",
                "--config",
                dir.join("controls.json").to_str().unwrap(),
                "--pins",
                pins.to_str().unwrap(),
                "--touch-from",
                pads.to_str().unwrap()
            ]
        );
        assert_eq!(std::fs::read_to_string(&pads).unwrap(), "none");
        let said: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&pins).unwrap()).unwrap();
        let product: serde_json::Value = serde_json::from_str(PRODUCT_PINS).unwrap();
        assert_eq!(said["head_pads"], product["head_pads"]);
        assert_eq!(said["every_ms"], product["every_ms"]);
        assert_eq!(said["buttons"], product["buttons"]);
        assert!(said.get("reset").is_none() && said.get("privacy").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fake_program_is_given_exactly_that_argv_and_environment() {
        let _serial = crate::FAKE_PROGRAM
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = folder("fake");
        let record = dir.join("seen");
        let program = dir.join(PROGRAM);
        std::fs::write(&program, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > {0}\nprintf 'route=%s\\n' \"$PAI_PRIVACY_CONTROLS\" >> {0}\n", record.display())).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let made = launch(&dir, Path::new("/lamp/bus"), "boot-1234").unwrap();
        // Run by the shell: executing a file just written fails ("Text file busy") while another
        // test's child, forked meanwhile, still holds it open.
        let mut command = Command::new("/bin/sh");
        command.arg(&made.program).args(&made.args);
        for (name, value) in &made.env {
            command.env(name, value);
        }
        assert!(command.status().unwrap().success());
        assert_eq!(
            std::fs::read_to_string(&record).unwrap(),
            "serve\n--enable\n--bus-root\n/lamp/bus\n--clock-id\nboot-1234\nroute=no-slide\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
