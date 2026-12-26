//! Test companion to made-new-lamp, only on the plays branch. Feed the virtual
//! lamp's own recognition service a synthetic vector when a face is in view.
//! No camera, model, saved face, name or 'known' label supplied by the test.
use pai_msgs::Faces;
use pai_sim::scene::{Clock, Slide, clock_path};
use pai_sim::{
    units,
    who_here::{Recognition, Seen},
};
use std::{path::PathBuf, time::Duration};

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let seed: f32 = std::env::args().nth(2).unwrap().parse().unwrap();
    let root = dir.join("bus");
    units::started_outside(&root, std::process::id(), "pai-eyes").unwrap();
    // Tracked faces carry the scene boot ID and expire on the scene clock.
    let clock = Clock::attach(&clock_path(&dir)).unwrap();
    let bus = clock.bus(&root).unwrap();
    let stranger = std::env::var_os("SETUP_NEW_PERSON").is_some();
    let mut ids = pai_eyes::bus_out::Ids::default();
    ids.mouths = Some(pai_eyes::speaking::Mouths::default());
    let mut saying = None;
    let mut changed_person = false;
    let leaning = std::env::var_os("SETUP_LEAN").is_some();
    let mut looks = bus
        .subscribe_typed(Faces::TOPIC, "setup_eyes", Faces::TYPE)
        .unwrap();
    let mut eyes = Recognition::open(&dir, &root).unwrap();
    let mut previous = Vec::new();
    // Independently ask who the service sees. A successful tool reply alone
    // does not prove it can match the person after they return.
    std::thread::spawn(move || {
        loop {
            let answer = pai_ipc::eyes_who::ask(
                &root,
                "voice",
                &serde_json::json!({"who":true}),
                Duration::from_secs(2),
            );
            eprintln!("probe {:?}", answer.map(|v| v.to_string()));
            if let Ok(reply) = pai_ipc::eyes_who::ask(
                &root,
                "voice",
                &serde_json::json!({"known":true}),
                Duration::from_secs(2),
            ) {
                eprintln!(
                    "match name={} id={} track={} face={} person={}",
                    reply["name"].is_string(),
                    reply["id"].is_string(),
                    reply["face"].is_string(),
                    reply["face"],
                    reply["id"]
                );
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    loop {
        let packet = looks.recv(Duration::from_millis(30)).unwrap();
        let open = clock.slide() != Slide::Closed;
        if !open && !previous.is_empty() {
            // Closing the shutter ends the camera sequence. Leave
            // all actual name and match state to Recognition::turn.
            previous.clear();
            changed_person = stranger;
            eprintln!("camera closed during visit");
        }
        let faces = packet
            .as_ref()
            .and_then(|m| m.parse::<Faces>().ok())
            .filter(|_| open);
        if let (Some(frame), Some(packet)) = (&faces, &packet) {
            let boxes: Vec<_> = frame
                .faces
                .iter()
                .map(|f| [f.xmin, f.ymin, f.xmax, f.ymax])
                .collect();
            let observed = ids.of(&boxes, packet.header.at_us);
            // Only one speaker in these scenes. Mark the interval,
            // without supplying the track that should be recognized.
            if frame.faces.iter().any(|f| {
                f.speaking
                    .is_some_and(|s| s.state == pai_msgs::SpeakingState::Yes)
            }) {
                saying.get_or_insert(packet.header.at_us);
            } else {
                saying = None;
            }
            ids.mouths.as_mut().unwrap().set_span(saying);
            for (face, id) in frame.faces.iter().zip(observed) {
                assert_eq!(face.id, format!("f{id}"), "camera and scene tracks differ");
            }
            if stranger && !previous.is_empty() && frame.faces.is_empty() {
                changed_person = true;
            }
        }
        let nearest = faces.as_ref().and_then(|look| {
            look.faces
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| (a.ymax - a.ymin).total_cmp(&(b.ymax - b.ymin)))
        });
        let largest = nearest.map(|(_, face)| face);
        // Identity is independent of the tracker. A stranger may inherit
        // the original id. Their actual print must still be different.
        // In the lean-in trial only, the nearer face belongs to the
        // speaker. No ID, tool response or timing determines the print.
        let speaker = leaning && largest.is_some_and(|face| face.ymax - face.ymin > 0.5);
        let replacement = speaker || changed_person;
        let seed = if replacement { seed + 153.0 } else { seed };
        let heights: Vec<_> = faces
            .iter()
            .flat_map(|v| v.faces.iter())
            // The scene's "far" box is exactly the minimum height for a
            // close face. Model a wider camera frame for all three sizes:
            // desk .45, second person .15, across the room .075.
            .map(|f| (f.ymax - f.ymin) * 0.75)
            .collect();
        if faces.is_some() && heights != previous {
            eprintln!(
                "edge {} {}",
                packet.as_ref().unwrap().header.at_us,
                if heights.is_empty() {
                    "empty"
                } else if replacement {
                    "stranger"
                } else {
                    "owner"
                }
            );
            eprintln!("visible {}", heights.len());
            eprintln!("heights {:?}", heights);
            previous.clone_from(&heights);
        }
        let mut sample = || {
            let shown = largest?.facing != Some(false);
            eprintln!(
                "sample {} {}",
                packet.as_ref()?.header.at_us,
                if !shown {
                    "unavailable"
                } else if replacement {
                    "stranger"
                } else {
                    "owner"
                }
            );
            if !shown {
                return None;
            }
            let vector: Vec<_> = (1..=128)
                .map(|i| (i as f32 * (0.37 + seed / 200.0)).sin())
                .collect();
            let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
            Some(vector.iter().map(|x| x / norm).collect())
        };
        eyes.turn(
            &mut ids,
            faces.as_ref().map(|_| Seen {
                heights: &heights,
                nearest: nearest.map(|(i, _)| i),
                print: &mut sample,
            }),
            open,
        );
    }
}
