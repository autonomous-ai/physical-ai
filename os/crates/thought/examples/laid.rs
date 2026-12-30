//! Lays older pictures on newer ones, for a count: `laid FOLDER [OUT]`. FOLDER has a folder for each pair with `older.jpg`, `newer.jpg` and `poses.json`
//! (`{"was": {"base_yaw": …, "shoulder": …, "elbow": …, "head_roll": …, "head_pitch": …}, "now": {…}}`, in radians, as `Glimpse::pose` has them). It prints numbers alone, a
//! line for each: how far the lamp had moved, what both show, by how many of 100 cells they differ before and after, and how long it took. With OUT it
//! writes the two laid pictures there, to be asked of; without, no picture is written anywhere.
use pai_msgs::head_settle::Pose;
use pai_thought::{another::Grey, laid::laid};
use std::path::Path;

#[derive(serde::Deserialize)]
struct Poses {
    was: Pose,
    now: Pose,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().ok_or("which folder?")?;
    let out = args.next();
    let mut pairs: Vec<_> = std::fs::read_dir(folder)?
        .filter_map(|one| Some(one.ok()?.path()))
        .filter(|one| one.is_dir())
        .collect();
    pairs.sort();
    let differ = |older: &[u8], newer: &[u8]| match (Grey::of(older), Grey::of(newer)) {
        (Some(older), Some(newer)) => newer.differs(&older).to_string(),
        _ => "-".to_owned(),
    };
    println!("pair\tmoved\tleft\ttop\tright\tbottom\tcells_before\tcells_laid\tms");
    for pair in pairs {
        let name = pair.file_name().unwrap_or_default().to_string_lossy();
        let read = |file: &str| std::fs::read(pair.join(file));
        let (older, newer) = (read("older.jpg")?, read("newer.jpg")?);
        let Poses { was, now } = serde_json::from_slice(&read("poses.json")?)?;
        let (moved, before) = (was.moved(&now), differ(&older, &newer));
        let began = std::time::Instant::now();
        let on = laid(&older, &was, &newer, &now);
        let ms = began.elapsed().as_millis();
        let Some(on) = on else {
            println!("{name}\t{moved:.3}\t-\t-\t-\t-\t{before}\tnone\t{ms}");
            continue;
        };
        let [left, top, right, bottom] = on.shown;
        let after = differ(&on.older, &on.newer);
        println!(
            "{name}\t{moved:.3}\t{left:.2}\t{top:.2}\t{right:.2}\t{bottom:.2}\t{before}\t{after}\t{ms}"
        );
        if let Some(out) = &out {
            let to = Path::new(out).join(&*name);
            std::fs::create_dir_all(&to)?;
            std::fs::write(to.join("older.jpg"), &on.older)?;
            std::fs::write(to.join("newer.jpg"), &on.newer)?;
        }
    }
    Ok(())
}
