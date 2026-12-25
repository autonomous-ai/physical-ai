//! What the eyes' hands name on a folder of still photos: the count behind
//! "it sees a raised hand" (#12964). Each photo goes the product's own way,
//! `faces` (YuNet), the near face, the square around it, the palm detector,
//! the hand landmarks, the fingers' rules and `gestures`, with the two hand
//! models' float files under tract in place of pai-npu's int16 ones. A still
//! is shown to the judging `HOLD_LOOKS` times, as a hand held quite still.
//!
//! `cargo run --release -p pai-eyes --example hands_count -- YUNET PALM HAND < LIST`
//!
//! `LIST` is one JPEG's path a line; one JSON row a photo comes out. Nothing
//! else is written, kept or published. Not part of the product.
use pai_eyes::{
    faces::Detector,
    gestures::{self, Gestures, HandSeen},
    hands::{self, HandCrop, Rgb, Square},
    picture::Picture,
    who::NEAR_ENOUGH,
};
use std::{error::Error, io::BufRead, path::Path, sync::Arc, time::Instant};
use tract_onnx::prelude::*;

type Failure = Box<dyn Error + Send + Sync>;
type Plan = Arc<TypedRunnableModel>;

fn load(path: &str, side: usize) -> Result<Plan, Failure> {
    Ok(tract_onnx::onnx()
        .with_ignore_value_info(true)
        .with_ignore_output_shapes(true)
        .model_for_path(path)?
        .with_input_fact(0, f32::fact([1, side, side, 3]).into())?
        .into_optimized()?
        .into_runnable()?)
}

fn run(plan: &Plan, side: usize, bytes: &[u8]) -> Result<Vec<Vec<f32>>, Failure> {
    let input: Vec<f32> = bytes
        .iter()
        .map(|value| f32::from(*value) / 255.0)
        .collect();
    let outputs = plan.run(tvec!(
        Tensor::from_shape(&[1, side, side, 3], &input)?.into()
    ))?;
    outputs
        .iter()
        .map(|output| {
            Ok(output
                .to_plain_array_view::<f32>()?
                .iter()
                .copied()
                .collect())
        })
        .collect()
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [yunet, palm, hand] = args.as_slice() else {
        return Err("hands_count YUNET PALM HAND < LIST".into());
    };
    let detector = Detector::load(Path::new(yunet)).map_err(|error| error.to_string())?;
    let (palm, hand) = (load(palm, hands::PALM_SIDE)?, load(hand, hands::HAND_SIDE)?);
    let anchors = hands::anchors();
    for line in std::io::stdin().lock().lines() {
        let path = line?;
        let (picture, frame) = Picture::from_jpeg_full(&std::fs::read(&path)?)?;
        let faces = detector.find(&picture).map_err(|error| error.to_string())?;
        let near = faces
            .iter()
            .filter(|face| face.height / picture.filled.1 as f32 >= NEAR_ENOUGH)
            .max_by(|a, b| a.height.total_cmp(&b.height));
        let mut row =
            serde_json::json!({"path": path, "faces": faces.len(), "near": near.is_some()});
        if let Some(face) = near {
            let began = Instant::now();
            let at = |value: f32| value / frame.scale;
            let (x, y, w, h) = (at(face.x), at(face.y), at(face.width), at(face.height));
            let rgb = Rgb {
                rgb: &frame.rgb,
                width: frame.width,
                height: frame.height,
            };
            let square = Square::around_face((x, y, w, h), frame.width, frame.height)
                .unwrap_or_else(|| Square::whole(frame.width, frame.height));
            let input = hands::palm_input(&rgb, square).ok_or("no palm input")?;
            let outputs = run(&palm, hands::PALM_SIDE, &input)?;
            let (numbers, scores) = pai_eyes::hands_look::palm_outputs(outputs)?;
            let mut palms = hands::decode_palms(&numbers, &scores, true, square, &anchors)?;
            palms.truncate(hands::MOST_HANDS);
            let (across, down) = (frame.width as f32, frame.height as f32);
            let mut seen = Vec::new();
            for found in &palms {
                let Some(crop) = HandCrop::of(found) else {
                    continue;
                };
                let Some(input) = crop.input(&rgb) else {
                    continue;
                };
                let outputs = run(&hand, hands::HAND_SIDE, &input)?;
                let (landmarks, presence) = pai_eyes::hands_look::hand_outputs(&outputs)?;
                if let Ok(Some(hand)) = hands::decode_hand(landmarks, presence, crop) {
                    let (cx, cy) = hand.centre();
                    seen.push(HandSeen {
                        x: cx / across,
                        y: cy / down,
                        palm: hand.palm() / across,
                        pose: hands::pose(&hand),
                        presence: hand.presence,
                    });
                }
            }
            let shares = gestures::Face {
                x: x / across,
                y: y / down,
                width: w / across,
                height: h / down,
            };
            let mut judging = Gestures::default();
            let said = (0..gestures::HOLD_LOOKS)
                .flat_map(|look| {
                    judging.look(
                        u64::from(look) * 250_000,
                        &seen,
                        Some(shares),
                        across / down,
                    )
                })
                .count();
            row["face"] = serde_json::json!([shares.x, shares.y, shares.width, shares.height]);
            row["palms"] = palms.len().into();
            row["hands"] = seen
                .iter()
                .map(|hand| serde_json::json!({"x": hand.x, "y": hand.y, "palm": hand.palm, "sure": hand.presence,
                    "pose": hand.pose.map(|pose| format!("{pose:?}"))}))
                .collect();
            row["raised"] = (said > 0).into();
            row["ms"] = (began.elapsed().as_secs_f64() * 1e3).into();
        }
        println!("{row}");
    }
    Ok(())
}
