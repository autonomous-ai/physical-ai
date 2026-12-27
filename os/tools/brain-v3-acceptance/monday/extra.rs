//! Fixed sensory stimuli for the four additional plays.
use crate::clock;
use pai_bus::{Bus, service::Server};
use pai_msgs::{
    OwnVoiceEvidence, SoundClasses, SoundKind, SoundScores, SoundWindow, camera_glimpse,
};
use std::{fs, path::PathBuf, thread, time::Duration};

/// Scores at the output of the virtual ears. No waveform or microphone.
pub fn sound(bus: &Bus, root: PathBuf, phone: bool) {
    let mut ears = bus
        .publisher_declared(SoundClasses::TOPIC, &SoundClasses::declaration(), "ears")
        .unwrap();
    let start = clock(&root, 0);
    thread::spawn(move || {
        let name = if phone {
            "Telephone bell ringing"
        } else {
            "Knock"
        };
        let times: &[u64] = if phone { &[12, 13, 15, 16] } else { &[8] };
        for t in times {
            let due = start + t * 1_000_000;
            while clock(&root, 0) < due {
                thread::sleep(Duration::from_millis(25));
            }
            let now = clock(&root, 0);
            let classes = SoundClasses::Scored {
                model_id: "pai-sim-scene".into(),
                window: SoundWindow {
                    start_us: now - 960_000,
                    end_us: now,
                    completed_us: now,
                    capture_epoch: 1,
                },
                scores: SoundScores {
                    speech: 0.,
                    music: 0.,
                    laughter: 0.,
                    door: if phone { 0. } else { 0.93 },
                    footsteps: 0.,
                },
                own_voice: if phone {
                    OwnVoiceEvidence::Present
                } else {
                    OwnVoiceEvidence::Clear
                },
                styles: vec![],
                kinds: vec![SoundKind {
                    name: name.into(),
                    score: 0.93,
                }],
            };
            classes.check().unwrap();
            ears.publish_json(now, &classes).unwrap();
        }
    });
}

/// A simple test card in the same field of view before and after placement.
fn desk(with_box: bool) -> Vec<u8> {
    let mut rgb = Vec::new();
    for y in 0..240 {
        for x in 0..320 {
            let pixel = if with_box && (40..109).contains(&x) && (136..196).contains(&y) {
                if (70..79).contains(&x) || (150..157).contains(&y) {
                    [255, 248, 232]
                } else {
                    [206, 30, 23]
                }
            } else if (146..272).contains(&x) && (132..214).contains(&y) {
                [242, 245, 248]
            } else if (204..217).contains(&x) && (42..106).contains(&y) {
                [58, 60, 66]
            } else if y > 105 {
                [181, 132, 84]
            } else {
                [222, 228, 228]
            };
            rgb.extend(pixel);
        }
    }
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 90)
        .encode(&rgb, 320, 240, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    jpeg
}

pub fn camera(root: PathBuf) {
    for w in camera_glimpse::SERVER {
        pai_sim::units::standing_in_too(&root.join("bus").canonicalize().unwrap(), w.unit, w.user)
            .unwrap();
    }
    let host = Bus::new(root.join("bus")).unwrap();
    let mut server = Server::bind_private(
        &host,
        camera_glimpse::SERVICE,
        camera_glimpse::TYPE,
        "eyes",
        camera_glimpse::CALLERS,
    )
    .unwrap();
    let before = desk(false);
    let after = desk(true);
    fs::write(
        root.join("before.jpg"),
        pai_eyes::glimpse::glimpse(&before, 320, 1, 1).unwrap().1,
    )
    .unwrap();
    fs::write(
        root.join("after.jpg"),
        pai_eyes::glimpse::glimpse(&after, 320, 1, 1).unwrap().1,
    )
    .unwrap();
    let start = clock(&root, 0);
    let folder = root.clone();
    let shelf = pai_eyes::glimpse::Shelf::on(move || clock(&folder, 0));
    let provider = shelf.clone();
    let wish = pai_msgs::ConsentFollow::start(&host, "monday_consent").unwrap();
    thread::spawn(move || {
        pai_eyes::glimpse::serve(&mut server, &provider, &|| Some(1), &|| {
            wish.state().is_none_or(|s| s.seen_activity.allowed)
        });
    });
    thread::spawn(move || {
        loop {
            let t = clock(&root, 0) - start;
            if t >= 1_000_000 {
                shelf.frame(if t >= 10_000_000 { &after } else { &before }, 0, 1);
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
}
