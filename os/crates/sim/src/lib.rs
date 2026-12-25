//! The virtual desktop lamp's hardware edge (docs/simulator-lamp.md).
/// Tests that write a script and run it take this first: a script just
/// written can be refused as busy ("text file busy") when another test's
/// fork holds its write handle for a moment, which failed one of them about
/// one run in three.
#[cfg(test)]
pub(crate) static FAKE_PROGRAM: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The folder a test makes its own under: the memory-backed `/dev/shm` where there is one (a test's bus is thousands of small
/// files, and on a disk that others are writing to the desk's ten minutes took 801 s in place of 1: a lamp keeps its bus in
/// memory for the same reason), else the system's temp folder, or `/tmp` when that one is too long for the bus's sockets. A Unix
/// socket's address holds 103 bytes, and macOS's temp folder (`/var/folders/…/T/`, about 49 bytes) left the ring's and the
/// voice's test sockets at 105 to 119.
#[cfg(test)]
pub(crate) fn test_root() -> std::path::PathBuf {
    let memory = std::path::Path::new("/dev/shm");
    if memory.is_dir() {
        return memory.to_path_buf();
    }
    let temp = std::env::temp_dir();
    if temp.as_os_str().len() > 24 {
        std::path::PathBuf::from("/tmp")
    } else {
        temp
    }
}

/// This machine's boot id, the one id the ring, pai-control and pai-body
/// share as the bus's clock id: Linux's `/proc/sys/kernel/random/boot_id`, or
/// on macOS the boot session uuid (`kern.bootsessionuuid`, as pai-body reads
/// it there, #6953), else one made for this run. The body refuses a lease whose
/// clock id is not its own, so a made-up id here would refuse every expression
/// request once the body runs on macOS.
pub fn boot_id() -> String {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .or_else(macos_boot_session)
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty() && id.len() <= 128)
        .unwrap_or_else(|| {
            format!(
                "lamp-sim-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos())
            )
        })
}

#[cfg(target_os = "macos")]
fn macos_boot_session() -> Option<String> {
    let out = keys::command("/usr/sbin/sysctl")
        .args(["-n", "kern.bootsessionuuid"])
        .output()
        .ok()?;
    out.status.success().then_some(())?;
    String::from_utf8(out.stdout).ok()
}

#[cfg(not(target_os = "macos"))]
fn macos_boot_session() -> Option<String> {
    None
}

use std::path::Path;

pub mod agent;
#[cfg(target_os = "macos")]
pub mod apple_speech;
pub mod brain;
pub mod bus_speaker;
pub mod camera;
pub mod controls;
pub mod eyes;
pub mod faces;
pub mod kept_settings;
pub mod key_store;
pub mod keys;
pub mod kit;
pub mod kit_parts;
pub mod kit_skills;
pub mod kit_stand_ins;
pub mod listen;
pub mod manage;
pub mod mic;
pub mod mic_feed;
pub mod models;
pub mod mujoco;
pub mod page;
pub mod page_audio;
pub mod people;
pub mod phonon_run;
pub mod phonon_say;
pub mod pose;
pub mod pty;
pub mod quiet;
pub mod reach;
pub mod real_voice;
pub mod ring;
pub mod ring_film;
pub mod scene;
pub mod senses;
pub mod servo;
pub mod sounds;
pub mod speech;
pub mod stimuli;
pub mod tasks;
pub mod units;
pub mod voice;
pub mod warp;
pub mod who_here;

#[cfg(test)]
mod boot_id_tests {
    // The boot id is the system's own where it has one, the same at every ask:
    // Linux's boot_id, macOS's boot session uuid (what pai-body reads, #6953).
    #[test]
    fn the_boot_id_is_the_systems_own_and_stays_the_same() {
        let id = super::boot_id();
        assert_eq!(id, super::boot_id());
        #[cfg(target_os = "linux")]
        assert_eq!(
            id,
            std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
                .unwrap()
                .trim()
        );
        #[cfg(target_os = "macos")]
        {
            let out = std::process::Command::new("/usr/sbin/sysctl")
                .args(["-n", "kern.bootsessionuuid"])
                .output()
                .unwrap();
            assert_eq!(id, String::from_utf8(out.stdout).unwrap().trim());
            assert!(!id.starts_with("lamp-sim-"), "{id}");
        }
    }
}

/// The sockets a lamp run makes in its folder that sit in a sub-folder: the one place each is named, which the code that makes
/// them and [`RUN_SOCKETS`] both read.
pub const SCHEDULE_SOCKET: &str = "schedule/call.sock";
pub const MEMORY_SOCKET: &str = "memory/memory.sock";
pub const ACTIONS_SOCKET: &str = "actions/call.sock";

/// EVERY socket a lamp run makes under its folder, by its path in it. A Unix socket's address is short
/// (`pai_bus::MOST_SOCKET_PATH_BYTES`), and a path past it was not refused anywhere: a part's listener could not bind, and the
/// hand-over's line never reached the mind. Start-up checks this list; a test reads the sources for a `.sock` name that is not
/// in it, so a new socket cannot be missed.
pub const RUN_SOCKETS: [&str; 12] = [
    "world.sock",
    "say.sock",
    "manage.sock",
    "screen-feed.sock",
    "page-audio.sock",
    "a.sock",
    "mood.sock",
    "lease.sock",
    "gaze.sock",
    SCHEDULE_SOCKET,
    MEMORY_SOCKET,
    ACTIONS_SOCKET,
];

/// Why a lamp run in `dir` cannot make all its sockets, or `None`: the longest of them under `dir` is checked against the limit,
/// and the answer names that path and says where to run instead.
pub fn socket_path_problem(dir: &Path) -> Option<String> {
    let longest = RUN_SOCKETS
        .iter()
        .map(|name| dir.join(name))
        .max_by_key(|path| path.as_os_str().len())?;
    let bytes = longest.as_os_str().len();
    (bytes > pai_bus::MOST_SOCKET_PATH_BYTES).then(|| {
        format!(
            "{} is {bytes} bytes, past the {} a Unix socket's path may have: use a shorter folder for this lamp, e.g. `mkdir -m 700 ~/.lampsim` and `pai-sim run ~/.lampsim/b` (the folder's own path may be at most {} bytes)",
            longest.display(),
            pai_bus::MOST_SOCKET_PATH_BYTES,
            most_folder_bytes(),
        )
    })
}

/// The most bytes a lamp folder's own path may have: the limit less the longest socket's name and the `/` before it.
pub fn most_folder_bytes() -> usize {
    pai_bus::MOST_SOCKET_PATH_BYTES
        - RUN_SOCKETS
            .iter()
            .map(|name| name.len() + 1)
            .max()
            .unwrap_or(0)
}

#[cfg(test)]
mod socket_path_tests {
    use super::*;

    /// A lamp folder whose longest socket (`memory/memory.sock`, `schedule/call.sock` and `actions/call.sock` are longer than
    /// `screen-feed.sock`) would pass the limit is refused with the path and the way out; the longest path at exactly the limit
    /// is not, and one byte over is.
    #[test]
    fn a_lamp_folder_too_long_for_its_sockets_is_said_before_anything_starts() {
        assert_eq!(socket_path_problem(Path::new("/tmp/lamp")), None);
        let edge = "/tmp/".to_owned() + &"d".repeat(most_folder_bytes() - "/tmp/".len());
        assert_eq!(
            socket_path_problem(Path::new(&edge)),
            None,
            "exactly at the limit"
        );
        let past = format!("{edge}d");
        let said = socket_path_problem(Path::new(&past)).expect("one byte past");
        assert!(said.contains(&past), "{said}");
        assert!(
            said.contains("memory/memory.sock"),
            "the longest socket is named: {said}"
        );
        assert!(said.contains("shorter folder"), "{said}");
        // A folder that fits `screen-feed.sock` but not a sub-folder's socket is refused too.
        let middle = "/tmp/".to_owned()
            + &"d".repeat(
                pai_bus::MOST_SOCKET_PATH_BYTES - "/screen-feed.sock".len() - "/tmp/".len(),
            );
        assert!(
            socket_path_problem(Path::new(&middle)).is_some(),
            "{middle}"
        );
    }

    /// Every `.sock` name the lamp's code makes is in the list start-up checks: a new socket cannot be missed.
    #[test]
    fn every_socket_the_code_names_is_in_the_list_start_up_checks() {
        let sources = [
            include_str!("main.rs"),
            include_str!("kit.rs"),
            include_str!("kit_parts.rs"),
            include_str!("kit_skills.rs"),
            include_str!("real_voice.rs"),
        ];
        let known: Vec<&str> = RUN_SOCKETS
            .iter()
            .map(|path| path.rsplit('/').next().unwrap())
            .collect();
        for source in sources {
            let code = source.split("mod tests {").next().unwrap();
            for part in code.split('"').skip(1).step_by(2) {
                if let Some(name) = part
                    .strip_suffix(".sock")
                    .map(|stem| stem.rsplit('/').next().unwrap_or(stem))
                {
                    if name.is_empty() || part.starts_with('/') || part.contains("{}") {
                        continue;
                    }
                    assert!(
                        known.contains(&format!("{name}.sock").as_str()),
                        "{part} is made but not in the socket list"
                    );
                }
            }
        }
    }
}
