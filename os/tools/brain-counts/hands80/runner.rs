//! Run the real palm crops, finger geometry and gesture tracker against
//! float model outputs from count.py. No camera, lamp or bus.
#![allow(dead_code)]
#[path = "../../../crates/eyes/src/gestures.rs"]
mod gestures;
#[path = "../../../crates/eyes/src/hands.rs"]
mod hands;

use gestures::{Face, Gestures, HandSeen};
use hands::{HandCrop, Rgb, Square};
use std::io::{self, Read, Write};

fn floats(input: &mut impl Read, n: usize) -> Vec<f32> {
    let mut bytes = vec![0; n * 4];
    input.read_exact(&mut bytes).unwrap();
    bytes
        .chunks_exact(4)
        .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
        .collect()
}

// Keep the scorer honest when the tracker grows another output kind.
fn raised(reports: Vec<gestures::Said>) -> bool {
    reports.iter().any(|report| match report.kind {
        gestures::Kind::RaisedHand => true,
    })
}

fn main() -> io::Result<()> {
    let (mut input, mut out) = (io::stdin().lock(), io::stdout().lock());
    let anchors = hands::anchors();
    let mut four = Gestures::default();
    let mut shifted = Gestures::default();
    let mut eight = Gestures::default();
    let mut tag = [0];
    while input.read(&mut tag)? == 1 {
        let header = floats(&mut input, 7);
        let [w, h, x, y, fw, fh, tick] = header.try_into().unwrap();
        let (width, height) = (w as usize, h as usize);
        let mut rgb = vec![0; width * height * 3];
        input.read_exact(&mut rgb)?;
        let frame = Rgb {
            rgb: &rgb,
            width,
            height,
        };
        let face = (fh > 0.).then_some(Face {
            x: x / w,
            y: y / h,
            width: fw / w,
            height: fh / h,
        });
        let whole = Square::whole(width, height);
        let base = Square::around_face((x, y, fw, fh), width, height).unwrap_or(whole);
        let sq = match tag[0] {
            b'B' | b'T' => base,
            b'W' => whole,
            mode @ b'0'..=b'3' => {
                let i = mode - b'0';
                let step = base.side / 3.;
                Square {
                    x: base.x + (i % 2) as f32 * step,
                    y: base.y + (i / 2) as f32 * step,
                    side: base.side - step,
                }
            }
            _ => panic!("unknown crop"),
        };
        let mut seen = Vec::new();
        let mut palms_found = 0;
        let mut motion = vec![];
        if !matches!(tag[0], b'B' | b'T') || face.is_some() {
            out.write_all(b"P")?;
            out.write_all(&hands::palm_input(&frame, sq).unwrap())?;
            out.flush()?;
            let numbers = floats(&mut input, hands::ANCHORS * hands::PALM_NUMBERS);
            let scores = floats(&mut input, hands::ANCHORS);
            let palms = hands::decode_palms(&numbers, &scores, true, sq, &anchors).unwrap();
            for palm in palms.iter().take(hands::MOST_HANDS) {
                palms_found += 1;
                let Some(crop) = HandCrop::of(palm) else {
                    continue;
                };
                let Some(data) = crop.input(&frame) else {
                    continue;
                };
                out.write_all(b"H")?;
                out.write_all(&data)?;
                out.flush()?;
                let answer = floats(&mut input, 64);
                let Ok(Some(hand)) = hands::decode_hand(&answer[..63], answer[63], crop) else {
                    continue;
                };
                let (cx, cy) = hand.centre();
                if tag[0] == b'T' {
                    // Temporary trajectory, only for the offline learned readout.
                    let tip = hand.points[12];
                    let wrist = hand.points[0];
                    motion.push([cx, cy, tip.0, tip.1, wrist.0, wrist.1, hand.palm()]);
                }
                seen.push(HandSeen {
                    x: cx / w,
                    y: cy / h,
                    palm: hand.palm() / w,
                    pose: hands::pose(&hand),
                    presence: hand.presence,
                });
            }
        }
        let mut said = [false; 3];
        if tag[0] == b'B' {
            let tick = tick as u64;
            if tick == 0 {
                four = Gestures::default();
                shifted = Gestures::default();
                eight = Gestures::default();
            }
            let time = tick * 125_000;
            if tick % 2 == 0 {
                said[0] = raised(four.look(time, &seen, face, w / h));
            } else {
                said[2] = raised(shifted.look(time, &seen, face, w / h));
            }
            said[1] = raised(eight.look(time, &seen, face, w / h));
        }
        write!(
            out,
            "R{palms_found} {} {} {}",
            said[0] as u8, said[1] as u8, said[2] as u8
        )?;
        for (i, hand) in seen.iter().enumerate() {
            let raised = hand.pose == Some(hands::Pose::OpenPalm)
                && face.is_some_and(|f| {
                    f.reaches(hand.x, hand.y, w / h)
                        && hand.y < f.neck()
                        && f.from_middle(hand.x, hand.y, w / h).0.abs() >= gestures::RAISED_BESIDE
                });
            write!(
                out,
                " {}:{}:{:.2}",
                hand.pose
                    .map(|p| format!("{p:?}"))
                    .unwrap_or("other".into()),
                raised as u8,
                hand.palm * w * 192. / sq.side
            )?;
            if tag[0] == b'T' {
                for value in motion[i] {
                    write!(out, ":{value}")?;
                }
            }
        }
        writeln!(out)?;
    }
    Ok(())
}
