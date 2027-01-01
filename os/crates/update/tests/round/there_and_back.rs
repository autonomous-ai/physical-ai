//! A lamp that goes to a newer build and back (#13392): the parts on it are
//! the build's own each time, and no others. On the lamp of 31 Dec 17 units
//! of the newer build stayed on the way back, 13 of them running a program
//! that was gone, and on the way up the old `pai-actions` held the timers'
//! store for six minutes while `pai-sound` asked for it.
use super::*;

/// The older build, as 29751 was in kind: parts the newer one doesn't have,
/// one of them (`pai-records`) started by a timer.
const OLD: &[(&str, &str)] = &[
    ("pai-setup.service", SETUP),
    ("pai-eyes.service", EYES),
    ("pai-skills.service", SKILLS),
    (
        "pai-actions.service",
        "[Service]\nUser=pai\nExecStart=/opt/pai/actions/current/pai-actions\n[Install]\nWantedBy=pai.target\n",
    ),
    (
        "pai-records.service",
        "[Service]\nType=oneshot\nExecStart=/opt/pai/records/current/pai-records check\n",
    ),
    (
        "pai-records.timer",
        "[Timer]\nOnCalendar=hourly\nUnit=pai-records.service\n[Install]\nWantedBy=timers.target\n",
    ),
];

/// The newer one: two parts of its own, one of them with a socket and its
/// template, and a second unit of a part both have.
const NEW: &[(&str, &str)] = &[
    ("pai-setup.service", SETUP),
    ("pai-eyes.service", EYES),
    ("pai-skills.service", SKILLS),
    (
        "pai-sound.service",
        "[Service]\nUser=pai\nExecStart=/opt/pai/sound/current/pai-sound\n[Install]\nWantedBy=pai.target\n",
    ),
    (
        "pai-act.service",
        "[Service]\nUser=pai\nExecStart=/opt/pai/act/current/pai-act serve\n[Install]\nWantedBy=pai.target\n",
    ),
    (
        "pai-act-run@.service",
        "[Service]\nUser=pai\nExecStart=/opt/pai/act/current/pai-act --play-act\n",
    ),
    (
        "pai-act-run.socket",
        "[Socket]\nListenStream=/run/pai-act-run/run.sock\nAccept=yes\n[Install]\nWantedBy=sockets.target\n",
    ),
    (
        "pai-setup-language.service",
        "[Service]\nType=oneshot\nRemainAfterExit=yes\nExecStart=/opt/pai/setup/current/pai-setup language\n[Install]\nWantedBy=pai.target\n",
    ),
];

const SETUP: &str = "[Service]\nExecStart=/opt/pai/setup/current/pai-setup serve\n[Install]\nWantedBy=multi-user.target\n";
const EYES: &str = "[Service]\nExecStart=/opt/pai/eyes/current/pai-eyes --device /dev/video0\nRestart=on-failure\n";
const SKILLS: &str =
    "[Service]\nExecStart=/opt/pai/skills/current/pai-skills serve\nRestart=on-failure\n";

/// Build `sequence` with these units, and the programs they start but the
/// skills', which the build leaves as they are.
fn publish(lamp: &mut Lamp, sequence: u64, eyes: &str, units: &[(&str, &str)]) {
    let mut binaries: BTreeMap<String, String> = units
        .iter()
        .filter_map(|(_, text)| unit::linked(text))
        .map(|(_, binary)| (binary.clone(), format!("{binary} 1")))
        .collect();
    binaries.remove("pai-skills");
    binaries.insert("pai-eyes".into(), eyes.into());
    binaries.insert("lamp-update".into(), "update 1".into());
    let binaries: Vec<(&str, &str)> = binaries
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    let mut build = lamp.manifest(sequence, &binaries, &[]);
    for (name, text) in units {
        let unit = Unit {
            lamp: manifest::PRODUCT_LAMP.into(),
            unit: manifest::manifest_name(name),
            sha256: sha(text),
            size: text.len() as u64,
        };
        lamp.channel.files.insert(
            format!("{}{}", build.files_url, unit.file_name()),
            text.as_bytes().to_vec(),
        );
        build.units.push(unit);
    }
    build.rollout_bps = Some(pai_update::rollout::FIRST_WAVE);
    needing(lamp, build, pai_update::rollout::LEVEL);
}

/// The product's units on the lamp, but lamp-update's and the image's own.
fn units(lamp: &Lamp) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(lamp.root.join("etc/systemd/system"))
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().unwrap().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("pai-") && name != "pai-cmedia-speaker.service")
        .collect();
    found.sort();
    found
}

fn names(units: &[(&str, &str)]) -> Vec<String> {
    let mut names: Vec<String> = units.iter().map(|(name, _)| (*name).to_owned()).collect();
    names.sort();
    names
}

/// Each enabling link on the lamp, which starts its unit at the next boot.
fn enabled(lamp: &Lamp) -> Vec<String> {
    let mut found = Vec::new();
    for folder in fs::read_dir(lamp.root.join("etc/systemd/system")).unwrap() {
        let folder = folder.unwrap();
        if !folder.file_name().to_string_lossy().ends_with(".wants") {
            continue;
        }
        for link in fs::read_dir(folder.path()).unwrap() {
            found.push(format!(
                "{}/{}",
                folder.file_name().to_string_lossy(),
                link.unwrap().file_name().to_string_lossy()
            ));
        }
    }
    found.sort();
    found
}

/// What runs on the lamp has its unit there and its program, and none
/// failed.
fn nothing_runs_without_its_program(lamp: &Lamp) {
    for (unit, running) in &lamp.systemd.units {
        if !unit.starts_with("pai-") || running.active == "inactive" {
            continue;
        }
        assert_eq!(running.active, "active", "{unit}");
        let text = lamp.read(&format!("/etc/systemd/system/{unit}"));
        if let Some((builds, binary)) = unit::linked(&text) {
            assert!(lamp.exists(&format!("{builds}current/{binary}")), "{unit}");
        }
    }
}

fn at(calls: &[String], call: &str) -> usize {
    calls
        .iter()
        .position(|made| made == call)
        .unwrap_or_else(|| panic!("no {call:?} in {calls:?}"))
}

/// The lamp on the older build, its socket and timers as a boot has them.
fn on_the_old_build() -> Lamp {
    let mut lamp = product_adds::product_lamp();
    publish(&mut lamp, 2, "eyes 1", OLD);
    assert_eq!(lamp.round(), Outcome::Switched(2), "{:?}", lamp.said);
    assert_eq!(units(&lamp), names(OLD));
    lamp
}

fn up(lamp: &mut Lamp, sequence: u64) {
    publish(lamp, sequence, "eyes 1", NEW);
    assert_eq!(lamp.round(), Outcome::Switched(sequence), "{:?}", lamp.said);
    // As at the next boot: a round leaves an added socket to it.
    lamp.systemd.start("pai-act-run.socket");
}

#[test]
fn a_lamp_that_goes_to_a_newer_build_and_back_has_the_builds_own_parts_each_time() {
    let mut lamp = on_the_old_build();
    let (had, links) = (lamp.lamp_files(), enabled(&lamp));
    for link in [
        "timers.target.wants/pai-records.timer",
        "pai.target.wants/pai-actions.service",
    ] {
        assert!(links.iter().any(|made| made == link), "{link}: {links:?}");
    }
    nothing_runs_without_its_program(&lamp);
    assert!(lamp.systemd.units.contains_key("pai-records.timer"));

    // Up: what only the old build has is stopped before the new one's own
    // parts start, so no store is asked for by two.
    let before = lamp.calls().len();
    up(&mut lamp, 3);
    assert_eq!(units(&lamp), names(NEW));
    nothing_runs_without_its_program(&lamp);
    let calls = lamp.calls().split_off(before);
    assert!(
        at(&calls, "stop pai-actions.service") < at(&calls, "start --no-block pai-sound.service")
    );
    assert!(!lamp.exists("/opt/pai/actions"));
    assert!(!lamp.systemd.units.contains_key("pai-records.timer"));

    // What a part keeps, and what somebody laid beside its unit, is theirs.
    let kept = lamp.root.join("var/lib/pai-act/kept");
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(&kept, "as it was").unwrap();
    let laid = lamp
        .root
        .join("etc/systemd/system/pai-sound.service.d/mine.conf");
    fs::create_dir_all(laid.parent().unwrap()).unwrap();
    fs::write(&laid, "[Service]\nNice=4\n").unwrap();

    // And back: the same build as before, published again.
    let before = lamp.calls().len();
    publish(&mut lamp, 4, "eyes 1", OLD);
    assert_eq!(lamp.round(), Outcome::Switched(4), "{:?}", lamp.said);
    assert_eq!(units(&lamp), names(OLD));
    assert_eq!(enabled(&lamp), links);
    nothing_runs_without_its_program(&lamp);
    assert!(lamp.systemd.units.contains_key("pai-actions.service"));
    assert!(lamp.systemd.units.contains_key("pai-records.timer"));
    let calls = lamp.calls().split_off(before);
    let back = at(&calls, "start --no-block pai-actions.service");
    for gone in ["pai-act-run.socket", "pai-act.service", "pai-sound.service"] {
        assert!(at(&calls, &format!("stop {gone}")) < back, "{gone}");
    }
    // The socket first, or it would start one more; of the template, its
    // instances.
    assert!(at(&calls, "stop pai-act-run.socket") < at(&calls, "stop pai-act.service"));
    at(&calls, "stop pai-act-run@*.service");
    // Setup's program has a unit of the old build still, and stays.
    assert!(lamp.exists("/opt/pai/setup/current/pai-setup"));
    for gone in ["/opt/pai/sound", "/opt/pai/act"] {
        assert!(!lamp.exists(gone), "{gone}");
    }
    // The lamp as it was, to the letter, but for what was laid by hand.
    let mut now = lamp.lamp_files();
    now.retain(|name, _| !name.contains("/pai-sound.service.d/"));
    assert_eq!(
        now.keys().collect::<Vec<_>>(),
        had.keys().collect::<Vec<_>>()
    );
    assert_eq!(now, had);
    assert_eq!(fs::read_to_string(&kept).unwrap(), "as it was");

    // Nothing is left to do, and up again is as the first time.
    assert_eq!(lamp.round(), Outcome::UpToDate(4), "{:?}", lamp.said);
    up(&mut lamp, 5);
    assert_eq!(units(&lamp), names(NEW));
    nothing_runs_without_its_program(&lamp);
    assert_eq!(fs::read_to_string(&laid).unwrap(), "[Service]\nNice=4\n");
}

/// The way back put back itself: the newer build's parts as they were, each
/// started again only if it ran.
#[test]
fn a_way_back_that_fails_leaves_the_newer_build_as_it_was() {
    let mut lamp = on_the_old_build();
    up(&mut lamp, 3);
    let before = lamp.lamp_files();
    let calls = lamp.calls().len();
    publish(&mut lamp, 4, "eyes 2 which crashes", OLD);
    assert!(
        matches!(
            lamp.round(),
            Outcome::RolledBack {
                sequence: 4,
                after: Ok(()),
                ..
            }
        ),
        "{:?}",
        lamp.said
    );
    assert_eq!(lamp.lamp_files(), before);
    assert_eq!(units(&lamp), names(NEW));
    nothing_runs_without_its_program(&lamp);
    let calls = lamp.calls().split_off(calls);
    for again in ["pai-act-run.socket", "pai-act.service", "pai-sound.service"] {
        at(&calls, &format!("start {again}"));
    }
    assert!(
        !calls
            .iter()
            .any(|call| call.starts_with("start ") && call.contains('@')),
        "{calls:?}"
    );
}

/// A build that lists some parts only says nothing about the others.
#[test]
fn a_build_that_does_not_list_the_whole_product_takes_nothing_off() {
    let mut lamp = on_the_old_build();
    up(&mut lamp, 3);
    publish(
        &mut lamp,
        4,
        "eyes 2",
        &[("pai-eyes.service", EYES), ("pai-skills.service", SKILLS)],
    );
    assert_eq!(lamp.round(), Outcome::Switched(4), "{:?}", lamp.said);
    assert_eq!(units(&lamp), names(NEW));
}
