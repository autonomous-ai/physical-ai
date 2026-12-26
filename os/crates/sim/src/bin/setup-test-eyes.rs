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
    let mut first_track = None;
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
        let faces = looks
            .recv(Duration::from_millis(30))
            .unwrap()
            .and_then(|m| m.parse::<Faces>().ok());
        let open = clock.slide() != Slide::Closed;
        let faces = faces.filter(|_| open);
        let largest = faces.as_ref().and_then(|look| {
            look.faces
                .iter()
                .max_by(|a, b| (a.ymax - a.ymin).total_cmp(&(b.ymax - b.ymin)))
        });
        let track = largest.map(|face| face.id.as_str());
        if let Some(id) = track {
            first_track.get_or_insert_with(|| id.to_owned());
        }
        // A stranger in the chair has a different print. Looking away
        // produces no usable portrait. A shut slide supplies no frame.
        let seed = if stranger && track != first_track.as_deref() {
            seed + 153.0
        } else {
            seed
        };
        let heights: Vec<_> = faces
            .iter()
            .flat_map(|v| v.faces.iter())
            // The scene's "far" box is exactly the minimum height for a
            // close face. Model a wider camera frame for all three sizes:
            // desk .45, second person .15, across the room .075.
            .map(|f| (f.ymax - f.ymin) * 0.75)
            .collect();
        if faces.is_some() && heights != previous {
            eprintln!("visible {}", heights.len());
            eprintln!("heights {:?}", heights);
            previous.clone_from(&heights);
        }
        let mut sample = || {
            if largest?.facing == Some(false) {
                return None;
            }
            let vector: Vec<_> = (1..=128)
                .map(|i| (i as f32 * (0.37 + seed / 200.0)).sin())
                .collect();
            let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
            Some(vector.iter().map(|x| x / norm).collect())
        };
        eyes.turn(
            faces.as_ref().map(|_| Seen {
                heights: &heights,
                nearest: track,
                follows: largest.and_then(|face| face.follows.as_deref()),
                print: &mut sample,
            }),
            open,
        );
    }
}
