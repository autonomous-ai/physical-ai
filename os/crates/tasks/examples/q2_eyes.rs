//! Scratch: the eyes of a virtual lamp. Answers `camera/glimpse` with the picture of the place the body really
//! points at: `PLACES/places.json` has each place's joints, `PLACES/<name>.jpg` its picture. `q2_eyes BUS PLACES`.
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, time::Duration};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (root, folder) = (Path::new(&a[1]), Path::new(&a[2]));
    let mut table =
        pai_bus::sim_units::Table::at(root.join(pai_bus::sim_units::TABLE_FILE)).unwrap();
    let me = std::process::id();
    table.started(me, "pai-eyes.service", "pai").unwrap();
    let bus = pai_bus::Bus::new(root).unwrap();
    let places: BTreeMap<String, Vec<f64>> =
        serde_json::from_slice(&fs::read(folder.join("places.json")).unwrap()).unwrap();
    use pai_msgs::camera_glimpse as g;
    let mut server =
        pai_bus::service::Server::bind_private(&bus, g::SERVICE, g::TYPE, "eyes", g::CALLERS)
            .unwrap();
    let mut joints = bus.subscribe("body/joint_states", "q2_eyes").unwrap();
    let mut now: Vec<f64> = vec![];
    loop {
        while let Ok(Some(said)) = joints.recv(Duration::ZERO) {
            let said: Value = said.parse().unwrap();
            now = serde_json::from_value(said["position"].clone()).unwrap();
        }
        let Ok(Some(call)) = server.recv(Duration::from_millis(10)) else {
            continue;
        };
        let far =
            |there: &[f64]| -> f64 { now.iter().zip(there).map(|(a, b)| (a - b).powi(2)).sum() };
        let place = places.iter().min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        println!("{} {now:.3?}", place.map_or("nowhere", |place| place.0));
        let picture =
            place.and_then(|place| fs::read(folder.join(format!("{}.jpg", place.0))).ok());
        let said = json!({"width": 800, "height": 600, "at_us": pai_bus::monotonic_us(),
            "at_unix_ms": 1_766_000_000_000_u64});
        let done = match &picture {
            Some(picture) => server.reply_attached(call, Ok(said), Some(picture)),
            None => server.reply(call, Err(g::NONE.to_owned())),
        };
        if let Err(error) = done {
            println!("not answered: {error}");
        }
    }
}
