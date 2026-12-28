//! A person's kept "no" to face expressions, room sounds or seen activity
//! (8138012060). Their default on the product is yes, so a "no" lost on the way
//! to Brain v3 or back would turn into a yes without a word. Each is carried
//! through an update over the air, a boot, the way back, and an install by hand.
use super::*;

const NOS: [(&str, &str); 3] = [
    (
        "face_expressions",
        "/var/lib/pai/consent/face-expressions.json",
    ),
    ("room_sounds", "/var/lib/pai/consent/room-sounds.json"),
    ("seen_activity", "/var/lib/pai/consent/seen-activity.json"),
];
const DONE: &str = "/var/lib/pai/consent/noticing-old-nos.done";
const TALK: &str = "/var/lib/pai/voice/onboarding/progress.json";
const UNITS: &str = "/etc/systemd/system";

fn put(lamp: &Lamp, path: &str, text: &str) {
    let path = lamp.root.join(path.trim_start_matches('/'));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// What the old voice leaves of the three: the nos as files, the migration's
/// mark, and what its talk kept. Every file's bytes, to compare.
fn keep(lamp: &Lamp) -> Vec<(&'static str, String)> {
    let mut kept: Vec<(&str, String)> = NOS
        .iter()
        .map(|(key, path)| {
            let no = format!(r#"{{"version":1,"{key}":"no","at_unix_s":7,"by":"voice"}}"#);
            (*path, no)
        })
        .collect();
    kept.push((DONE, r#"{"version":1,"at_unix_s":7}"#.to_owned()));
    let talk = r#"{"steps":{"room_sounds":{"outcome":"skipped","at_unix_s":7}}}"#;
    kept.push((TALK, talk.to_owned()));
    for (path, text) in &kept {
        put(lamp, path, text);
    }
    kept
}

/// Each file is as it was, and the one rule every reader takes still reads no.
fn still_no(lamp: &Lamp, kept: &[(&'static str, String)], when: &str) {
    for (path, text) in kept {
        assert_eq!(&lamp.read(path), text, "{path} {when}: {:?}", lamp.said);
    }
    for (key, path) in NOS {
        let path = lamp.root.join(path.trim_start_matches('/'));
        let read = pai_msgs::consent::read_or(&path, key, true);
        assert!(read.no && !read.yes, "{key} {when}: {read:?}");
    }
}

fn unit(part: &str) -> String {
    format!(
        "[Service]\nExecStart=/opt/pai/{part}/current/pai-{part}\nRestart=on-failure\n[Install]\nWantedBy=pai.target\n"
    )
}

/// A build over the air with these parts beside the eyes.
fn publish(lamp: &mut Lamp, sequence: u64, parts: &[&str]) {
    let mut binaries = vec![
        ("pai-eyes".to_owned(), "eyes 1".to_owned()),
        ("lamp-update".to_owned(), "update 1".to_owned()),
    ];
    for part in parts {
        binaries.push((format!("pai-{part}"), format!("{part} {sequence}")));
    }
    let binaries: Vec<(&str, &str)> = binaries
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    let mut build = lamp.manifest(sequence, &binaries, &[]);
    for part in std::iter::once(&"eyes").chain(parts) {
        let text = if *part == "eyes" {
            product_adds::product_eyes_unit()
        } else {
            unit(part)
        };
        let carried = Unit {
            lamp: manifest::PRODUCT_LAMP.into(),
            unit: manifest::manifest_name(&format!("pai-{part}.service")),
            sha256: sha(&text),
            size: text.len() as u64,
        };
        lamp.channel.files.insert(
            format!("{}{}", build.files_url, carried.file_name()),
            text.into_bytes(),
        );
        build.units.push(carried);
    }
    build.rollout_bps = Some(pai_update::rollout::FIRST_WAVE);
    needing(lamp, build, pai_update::rollout::LEVEL);
}

/// A new boot: the target runs, and what had been started starts again.
fn reboot(lamp: &mut Lamp) {
    let ran: Vec<String> = lamp
        .systemd
        .units
        .keys()
        .filter(|unit| unit.ends_with(".service") && lamp.exists(&format!("{UNITS}/{unit}")))
        .cloned()
        .collect();
    lamp.systemd
        .units
        .retain(|unit, _| unit.ends_with(".target"));
    for unit in ran {
        lamp.systemd.start(&unit);
    }
}

#[test]
fn over_the_air_to_brain_v3_a_boot_and_back() {
    let mut lamp = product_adds::product_lamp();
    let hash = sha("voice 1");
    put(
        &lamp,
        &format!("/opt/pai/voice/{hash}/pai-voice"),
        "voice 1",
    );
    std::os::unix::fs::symlink(&hash, lamp.root.join("opt/pai/voice/current")).unwrap();
    put(&lamp, &format!("{UNITS}/pai-voice.service"), &unit("voice"));
    lamp.systemd.start("pai-voice.service");
    let kept = keep(&lamp);

    publish(&mut lamp, 2, &["sound", "hear", "speak"]);
    assert_eq!(lamp.round(), Outcome::Switched(2), "{:?}", lamp.said);
    still_no(&lamp, &kept, "after the update");
    reboot(&mut lamp);
    lamp.round();
    still_no(&lamp, &kept, "after a boot");
    publish(&mut lamp, 3, &["voice"]);
    assert_eq!(lamp.round(), Outcome::Switched(3), "{:?}", lamp.said);
    still_no(&lamp, &kept, "after the way back");
    reboot(&mut lamp);
    lamp.round();
    still_no(&lamp, &kept, "after the way back and a boot");
}

/// `pai-update install` over a lamp that has its nos.
fn by_hand(lamp: &mut Lamp, sequence: u64) {
    product_build(lamp, sequence);
    let config = pai_update::install::Install {
        root: lamp.root.clone(),
        channel: "lamp-voice".into(),
        channel_url: CHANNEL.into(),
        key: lamp.config.key,
        records: lamp.config.records.clone(),
        setup: false,
        models: Vec::new(),
    };
    let mut host = InstallHost(lamp.root.clone());
    let no_fork = no_fork();
    pai_update::install::install(&config, &mut lamp.channel, &mut host, &mut |_| {}).unwrap();
    drop(no_fork);
}

#[test]
fn an_install_by_hand_and_one_again() {
    let mut lamp = Lamp::installed();
    let kept = keep(&lamp);
    by_hand(&mut lamp, 2);
    assert!(lamp.exists("/opt/pai/hear/current/pai-hear"));
    still_no(&lamp, &kept, "after an install by hand");
    reboot(&mut lamp);
    lamp.round();
    still_no(&lamp, &kept, "after a boot");
    by_hand(&mut lamp, 3);
    still_no(&lamp, &kept, "after a second install by hand");
}
