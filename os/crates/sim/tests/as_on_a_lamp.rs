//! Every part the virtual lamp starts is given what its product unit gives it on a lamp. Programs that only
//! write down what they were given stand beside pai-sim, and pai-sim says of itself what it can't place
//! (`units::complete`). By hand it was found on 26 Dec that eleven parts of seventeen differed (#12964).
use std::collections::BTreeMap;
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PARTS: [&str; 17] = [
    "pai-act",
    "pai-actions",
    "pai-attention",
    "pai-body",
    "pai-bridge",
    "pai-control",
    "pai-controls",
    "pai-expression",
    "pai-gate",
    "pai-light",
    "pai-memory",
    "pai-mind",
    "pai-posture",
    "pai-schedule",
    "pai-skills",
    "pai-thought",
    "pai-world",
];

/// Ends the lamp however the test ends; its parts end with it.
struct Ends(Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = Command::new("kill").arg(self.0.id().to_string()).status();
        let _ = self.0.wait();
    }
}

/// A program that writes down its arguments and its switches, a line each, and stays.
fn write_part(bin: &Path, took: &Path, name: &str) {
    let file = took.join(name).display().to_string();
    let program = bin.join(name);
    let script = format!(
        "#!/bin/sh\n{{ printf '%s\\n' \"$@\"; env | grep '^PAI_'; }} > '{file}.part'\nmv '{file}.part' '{file}'\nexec sleep 60\n"
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn every_part_is_started_with_what_its_product_unit_gives_it() {
    // The stream and the mind's model come only with a build that has the virtual lamp's caller names.
    let whole = pai_bus::sim_units::SIM_PATHS;
    let parts: Vec<&str> = (PARTS.into_iter())
        .filter(|name| whole || *name != "pai-thought")
        .collect();
    // A short path, as the lamp's sockets are in it, and none that others may write to, which the body refuses.
    let home = std::env::var_os("HOME").expect("a home");
    let root = Path::new(&home).join(format!(".aol-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, took, lamp) = (root.join("bin"), root.join("took"), root.join("l"));
    for folder in [&root, &bin, &took] {
        (std::fs::DirBuilder::new().mode(0o700).create(folder)).unwrap();
    }
    for name in PARTS {
        write_part(&bin, &took, name);
    }
    let port = || {
        let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        held.local_addr().unwrap().port()
    };
    let (kit, listen) = (port(), port());
    let log = std::fs::File::create(root.join("log")).unwrap();
    let _lamp = Ends(
        Command::new(env!("CARGO_BIN_EXE_pai-sim"))
            .args(["run", &lamp.display().to_string(), "--bin-dir"])
            .arg(&bin)
            .args(["--full", &format!("--kit={kit}")])
            .args(if whole {
                &["--brain", "--tasks"][..]
            } else {
                &[]
            })
            .args(["--listen", &format!("127.0.0.1:{listen}")])
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap(),
    );
    let by = Instant::now() + Duration::from_secs(50);
    let said = || std::fs::read_to_string(root.join("log")).unwrap();
    while let Some(missing) = parts.iter().find(|name| !took.join(name).is_file()) {
        assert!(
            Instant::now() < by,
            "{missing} was never started: {}",
            said()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let otherwise: Vec<String> = (said().lines())
        .filter(|line| line.contains("is otherwise than on a lamp"))
        .map(str::to_owned)
        .collect();
    assert!(otherwise.is_empty(), "{}", otherwise.join("\n"));
    // An option and a switch, and what a launcher places.
    let took: BTreeMap<&str, String> = parts
        .iter()
        .map(|name| (*name, std::fs::read_to_string(took.join(name)).unwrap()))
        .collect();
    for (part, given) in [
        ("pai-thought", "--seen-dir"),
        ("pai-skills", "PAI_WATCH_HOLDS=on"),
        ("pai-memory", "PAI_MEMORY_ABOUT_ME_MORE=on"),
        ("pai-schedule", "--kernel-clock"),
    ] {
        let Some(took) = took.get(part) else {
            continue;
        };
        assert!(took.lines().any(|line| line == given), "{part}: {took}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
