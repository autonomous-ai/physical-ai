//! The print of the face in the middle of each picture, as the lamp makes it: YuNet finds it, `who::align_full` cuts it out by its marks,
//! SFace makes the print. Copy it to `os/crates/eyes/examples/`, then
//! `cargo run --release -p pai-eyes --example prints -- MODELS LIST SHARD OF > OUT.tsv`; LIST has one JPEG's path a line.
//! A row: path, faces found, how far it is turned (the nose between the eyes, 0 is straight ahead), the print, the print of the same face made
//! dark and noisy. Nothing is kept but what is printed.
use pai_eyes::{faces::Detector, picture::Picture, who};
use std::path::Path;

/// As a dim room gives it: one part in eight of the light, and noise of some 4 levels, in whole levels.
fn dark(rgb: &[u8]) -> Vec<u8> {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut noise = || {
        // Twelve even draws make a bell.
        let sum: f32 = (0..12)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed >> 40) as f32 / (1 << 24) as f32
            })
            .sum();
        (sum - 6.0) * 4.0
    };
    rgb.iter().map(|level| (f32::from(*level) / 8.0 + noise()).round().clamp(0.0, 255.0) as u8).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let models = Path::new(&args[0]);
    let (shard, of): (usize, usize) = (args[2].parse()?, args[3].parse()?);
    let detector = Detector::load(&models.join("face_detection_yunet_2023mar.onnx"))?;
    let recogniser = who::Recogniser::load(&models.join(who::MODEL_FILE))?;
    let written = |print: Option<Vec<f32>>| print.map_or("-".into(), |print| print.iter().map(|x| format!("{x:.5}")).collect::<Vec<_>>().join(" "));
    for path in std::fs::read_to_string(&args[1])?.lines().skip(shard).step_by(of) {
        let (picture, mut frame) = Picture::from_jpeg_full(&std::fs::read(path)?)?;
        let faces = detector.find(&picture)?;
        let middle = (picture.filled.0 as f32 / 2.0, picture.filled.1 as f32 / 2.0);
        let away = |face: &pai_eyes::faces::Face| (face.x + face.width / 2.0 - middle.0).hypot(face.y + face.height / 2.0 - middle.1);
        let Some(face) = faces.iter().min_by(|a, b| away(a).total_cmp(&away(b))) else {
            println!("{path}\t0\t-\t-\t-");
            continue;
        };
        let [left, right, nose, ..] = face.marks;
        let turned = (nose.0 - (left.0 + right.0) / 2.0) / (right.0 - left.0).abs().max(1.0);
        let print = |frame: &pai_eyes::picture::Frame| who::align_full(frame, &face.marks).and_then(|aligned| recogniser.print(&aligned).ok());
        let bright = print(&frame);
        frame.rgb = dark(&frame.rgb);
        println!("{path}\t{}\t{turned:.3}\t{}\t{}", faces.len(), written(bright), written(print(&frame)));
    }
    Ok(())
}
