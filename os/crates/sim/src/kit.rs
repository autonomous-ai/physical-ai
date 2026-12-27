//! The developer kit's door (`sdk/bridge`: `pai` and `import pai`) beside the lamp, when asked
//! (`pai-sim run DIR --kit`), as the container's entrypoint starts it. The bridge looks for each
//! part's socket under a lamp's `/run`; on a desktop that is `DIR/kit-run`, links into the lamp's
//! folder. It asks no pairing, so it listens on loopback only, and it may not deploy programs
//! there: any local process could then run code as this user.
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The binary, beside `pai-control` and `pai-body`.
pub const PROGRAM: &str = "pai-bridge";
/// The kit's own port, a real lamp's.
pub const PORT: u16 = 8765;
/// The refusal the kit is given for `apps/deploy`: the bridge says the folder's name.
const NO_APPS: &str =
    "/dev/null/off: this virtual lamp deploys no programs; run yours with ROBOT set";

/// Where the bridge finds each part's socket under its `/run`, and where the lamp's folder has it.
const LINKS: [(&str, &str); 6] = [
    ("pai-say/say.sock", "say.sock"),
    ("pai-body/mood.sock", "mood.sock"),
    ("pai-body/gaze.sock", "gaze.sock"),
    ("pai-schedule/call.sock", "schedule/call.sock"),
    ("pai-skills-manage/manage.sock", "manage.sock"),
    ("pai-skills", "skills-tools"),
];
/// The eyes' folder for `camera/image`'s file under the bridge's `/run`, as a lamp's (`pai_eyes::camera_image::PATH`'s folder): a link to the
/// stand-in eyes' (eyes.rs `image_folder`), so the bridge's `camera/jpeg`, which takes a frame only from this folder, reads their frames.
const IMAGE_FOLDER: &str = "pai-eyes-image";

/// The port `--kit` (8765) or `--kit=PORT` asks for; `None` without the flag.
pub fn wanted(args: &[String]) -> Result<Option<u16>, String> {
    let Some(flag) = args
        .iter()
        .find(|a| *a == "--kit" || a.starts_with("--kit="))
    else {
        return Ok(None);
    };
    match flag.strip_prefix("--kit=") {
        None => Ok(Some(PORT)),
        Some(port) => port
            .parse()
            .ok()
            .filter(|p| *p != 0)
            .map(Some)
            .ok_or_else(|| format!("{flag}: --kit or --kit=PORT (1 to 65535)")),
    }
}

/// Said before anything of the lamp starts: the binary is there and the port is free.
pub fn ready(bin: &Path, port: u16) -> Result<(), String> {
    if !bin.join(PROGRAM).is_file() {
        return Err(format!(
            "--kit needs {PROGRAM} in {} (build it: cargo build --release -p pai-bridge)",
            bin.display()
        ));
    }
    TcpListener::bind(address(port)).map(drop).map_err(|error| {
        format!("--kit cannot listen on 127.0.0.1:{port}: {error} (pick another with --kit=PORT)")
    })
}

fn address(port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}

/// `DIR/kit-run`, made fresh: private folders and the links (one to a socket not there yet is
/// what the bridge reads as a part that is not running). The camera is a link to the stand-in
/// eyes' folder for `camera/image`'s file: the bridge reads no picture file of its own.
pub fn run_folder(dir: &Path) -> io::Result<PathBuf> {
    let run = dir.join("kit-run");
    match std::fs::remove_dir_all(&run) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut private = std::fs::DirBuilder::new();
    private.recursive(true).mode(0o700);
    private.create(&run)?;
    for (at, to) in LINKS {
        let at = run.join(at);
        if let Some(parent) = at.parent() {
            private.create(parent)?;
        }
        symlink(dir.join(to), at)?;
    }
    symlink(crate::eyes::image_folder(dir), run.join(IMAGE_FOLDER))?;
    // The stand-in brain's folder, or the real pai-tasks' (`--tasks-outside`): `tasks/call`.
    symlink(crate::tasks::folder(dir), run.join("pai-tasks"))?;
    Ok(run)
}

/// The product's catalogue (`deploy/product/settings/expression.json`), written into the lamp's folder.
const EXPRESSION: &str = include_str!("../../../deploy/product/settings/expression.json");
/// The startle, a glance at a sudden sound, is a core skill's file: a lamp's update places it, and pai-expression reads
/// it once as it starts. Without it a knock moved nothing here, and on a lamp it does.
const STARTLE: &str = include_str!("../../../../skills/startle/skill.toml");

/// pai-expression as `pai-expression.service` runs it (the lamp's own life, and who grants a skill's rest), or none
/// when there is none beside pai-sim.
pub fn expression(
    bin: &Path,
    bus_root: &Path,
    dir: &Path,
    clock_id: &str,
) -> io::Result<Option<(PathBuf, Vec<String>)>> {
    let program = bin.join("pai-expression");
    if !program.is_file() {
        return Ok(None);
    }
    let catalogue = dir.join("expression.json");
    std::fs::write(&catalogue, EXPRESSION)?;
    let startle = dir.join("startle.toml");
    std::fs::write(&startle, STARTLE)?;
    let given = [
        "serve",
        "--enable",
        "--bus-root",
        &bus_root.display().to_string(),
        // The sim's own: off Linux there is no boot id to read, and it must be the one the stand-ins stamp with.
        "--clock-id",
        clock_id,
        "--catalogue",
        &catalogue.display().to_string(),
        "--startle",
        &startle.display().to_string(),
        "--zone",
        "system",
        "--head-touch",
    ]
    .into_iter()
    // The unit's `--kernel-clock` gives no time of day off Linux, so the lamp would never know night there.
    .chain(cfg!(target_os = "linux").then_some("--kernel-clock"))
    .map(str::to_owned)
    .collect();
    Ok(Some((program, given)))
}

/// The bridge's arguments: loopback only, this lamp's bus and run folder, the kit's switch this lamp's pai-control
/// reads (`kit_flag`, `kit_skills::control_flag`: `camera/jpeg` reads the camera only while it is on), the sim's boot id
/// for the ring's camera mark (`light/mark`, which the ring stand-in says it drew on that id), and no deploys.
pub fn arguments(
    port: u16,
    bus_root: &Path,
    run: &Path,
    kit_flag: &Path,
    boot_id: &str,
) -> Vec<String> {
    [
        "--bind",
        "127.0.0.1",
        "--port",
        &port.to_string(),
        "--bus-root",
        &bus_root.display().to_string(),
        "--run",
        &run.display().to_string(),
        "--kit-flag",
        &kit_flag.display().to_string(),
        "--boot-id",
        boot_id,
        "--apps",
        NO_APPS,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Waits for the kit's door to take a connection, so that "up" is not said before it does.
pub fn listening(port: u16, within: Duration) -> bool {
    let until = Instant::now() + within;
    loop {
        if TcpStream::connect_timeout(&address(port), Duration::from_millis(200)).is_ok() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn the_kit_is_off_unless_asked_and_takes_a_port() {
        assert_eq!(wanted(&args(&["run", "d"])), Ok(None));
        assert_eq!(wanted(&args(&["run", "d", "--kit"])), Ok(Some(8765)));
        assert_eq!(wanted(&args(&["run", "d", "--kit=9001"])), Ok(Some(9001)));
        assert!(wanted(&args(&["--kit=0"])).is_err());
        assert!(wanted(&args(&["--kit=x"])).is_err());
    }

    /// As a lamp has it: with the glance at a sudden sound that a core skill's file holds.
    #[test]
    fn its_expression_starts_at_a_sudden_sound() {
        let dir = std::env::temp_dir().join(format!("lamp-sim-startle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pai-expression"), "").unwrap();
        let (_, given) = expression(&dir, &dir, &dir, "boot").unwrap().unwrap();
        let at = given.iter().position(|arg| arg == "--startle").unwrap();
        let skill = std::fs::read_to_string(&given[at + 1]).unwrap();
        assert!(skill.contains("[startle]"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_run_folder_leads_to_the_lamps_sockets_and_is_made_again() {
        let dir = std::env::temp_dir().join(format!("lamp-sim-kit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        run_folder(&dir).unwrap();
        let run = run_folder(&dir).unwrap();
        for (at, to) in [
            ("pai-say/say.sock", "say.sock"),
            ("pai-body/mood.sock", "mood.sock"),
            ("pai-body/gaze.sock", "gaze.sock"),
            ("pai-schedule/call.sock", "schedule/call.sock"),
            ("pai-skills-manage/manage.sock", "manage.sock"),
            ("pai-tasks", "tasks"),
            ("pai-eyes-image", "run/pai-eyes-image"),
        ] {
            assert_eq!(std::fs::read_link(run.join(at)).unwrap(), dir.join(to));
        }
        // The bridge's camera is the stand-in eyes' `camera/image`, in the folder a lamp's eyes keep its file in,
        // and no picture file of its own; no eyes' folder, as `eyes/who` is asked on the bus (#10152).
        assert_eq!(
            Path::new("/run").join(IMAGE_FOLDER),
            Path::new(pai_eyes::camera_image::PATH).parent().unwrap()
        );
        assert_eq!(
            std::fs::read_link(run.join(IMAGE_FOLDER)).unwrap(),
            crate::eyes::image_folder(&dir)
        );
        assert!(!run.join("pai-eyes").exists());
        // Once the stand-in eyes made their folder, the link leads to it, as the bridge reads it.
        crate::eyes::run_folder(&dir).unwrap();
        assert_eq!(
            std::fs::canonicalize(run.join(IMAGE_FOLDER)).unwrap(),
            std::fs::canonicalize(crate::eyes::image_folder(&dir)).unwrap()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_door_is_loopback_only_and_deploys_nothing() {
        let given = arguments(
            8765,
            Path::new("/d/bus"),
            Path::new("/d/kit-run"),
            Path::new("/d/kit-switch/on/developer.conf"),
            "boot-1",
        );
        assert_eq!(given[..4], ["--bind", "127.0.0.1", "--port", "8765"]);
        assert!(given.last().unwrap().starts_with("/dev/null/off"));
        // The kit's switch pai-control reads, and the sim's boot id for the ring's camera mark.
        let line = given.join(" ");
        assert!(
            line.contains("--kit-flag /d/kit-switch/on/developer.conf"),
            "{line}"
        );
        assert!(line.contains("--boot-id boot-1"), "{line}");
    }

    #[test]
    fn a_missing_bridge_or_a_taken_port_is_said_at_the_start() {
        let nowhere = Path::new("/nonexistent");
        assert!(ready(nowhere, 8765).unwrap_err().contains(PROGRAM));
        let held = TcpListener::bind(address(0)).unwrap();
        let port = held.local_addr().unwrap().port();
        let bin = std::env::temp_dir().join(format!("lamp-sim-kit-bin-{}", std::process::id()));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(PROGRAM), b"").unwrap();
        assert!(ready(&bin, port).unwrap_err().contains("cannot listen"));
        assert!(listening(port, Duration::from_secs(1)));
        std::fs::remove_dir_all(&bin).unwrap();
    }
}
