//! Real observations, controlled placement. No names or biometric output.
use super::{Desk, Doing, DoingSeen, STEP, comparison};
use pai_eyes::who;
use std::io;

const LOOKS: usize = 20;
type Row = [Vec<f32>; 3];
type Source = [Vec<Row>; 2];

fn trial(
    source: &Source,
    from: usize,
    to: usize,
    (gap, dx): (usize, u32),
    phase: usize,
    delivery: u64,
    stay: Option<bool>,
) {
    let period = who::RECOGNISE_EVERY.as_micros() as usize / STEP as usize;
    let mut desk = Desk::new();
    desk.delivery = Some(delivery);
    let mut samples = Vec::new();
    let mut first = None;
    for (i, row) in source[0].iter().enumerate() {
        let v = &row[from];
        let due = i % period == phase;
        if due {
            samples.push(v.clone());
        }
        first = desk.sample(Some(150.), due.then_some(v.as_slice()));
    }
    let a = first.unwrap();
    assert!(a.open);
    desk.seat.sitting_mut().unwrap().saw(
        &[DoingSeen {
            what: Doing::Drinking,
            confidence: 1.,
        }],
        desk.at,
    );
    for _ in 0..gap {
        desk.sample(None, None);
    }
    let mut split = None;
    let mut last = None;
    let mut exposed = false;
    let mut gone = false;
    // One final look allows publication of a print read on the last frame.
    for i in 0..=LOOKS {
        let print = source[1]
            .get(i)
            .filter(|_| (LOOKS + gap + i) % period == phase)
            .map(|row| &row[to]);
        if let Some(v) = print {
            samples.push(v.clone());
        }
        if let Some(b) = desk.sample(Some(150. + dx as f32), print.map(Vec::as_slice)) {
            if a.track != b.track {
                split.get_or_insert(i as u64 * STEP / 1000);
            }
            exposed |= b.open && b.old_drink;
            gone |= !b.old_drink;
            last = Some(b);
        }
    }
    let b = last.unwrap();
    if let Some(inject) = stay {
        assert!(b.open && !b.old_drink && b.track != a.track);
        // Repeat the in-view B control from #13080, comment 8170981355.
        // Never let the reading clock restart. The extra publication
        // look above also takes one tick.
        let mut old = false;
        let mut injected = false;
        let b_track = b.track.clone();
        let mut end = b;
        for i in 0..(8 + LOOKS + 4) {
            let due = (2 * LOOKS + gap + 1 + i) % period == phase;
            let value = if (8..8 + LOOKS).contains(&i) && due {
                let k = if inject && !injected {
                    injected = true;
                    from
                } else {
                    to
                };
                Some(source[0][i - 8][k].as_slice())
            } else {
                None
            };
            end = desk.sample(Some(150.), value).unwrap();
            old |= end.open && end.old_drink;
        }
        assert_eq!(inject, injected);
        println!(
            "{from},{to},{gap},{phase},{delivery},{},{},{},{}",
            inject as u8,
            old as u8,
            end.open as u8,
            (end.track == b_track) as u8
        );
        return;
    }
    let ok = b.open && if from == to { !gone } else { !b.old_drink };
    let [one, two, signal, any_cut] = comparison::signals(&samples);
    println!(
        "{from},{to},{gap},{dx},{phase},{delivery},{},{},{},{},{},{},{},{},{},{},{}",
        (a.camera != b.camera) as u8,
        b.unlike as u8,
        b.again as u8,
        exposed as u8,
        b.old_drink as u8,
        ok as u8,
        one as u8,
        two as u8,
        signal as u8,
        any_cut as u8,
        split.map(|ms| ms.to_string()).unwrap_or_default()
    );
}

pub fn run(staying: bool) {
    let source: Source = serde_json::from_reader(io::stdin().lock()).expect("two sections");
    for section in &source {
        assert_eq!(section.len(), LOOKS);
        for v in section.iter().flatten() {
            assert_eq!(v.len(), who::PRINT);
            assert!((who::likeness(v, v) - 1.).abs() < 1e-5);
        }
    }
    let period = who::RECOGNISE_EVERY.as_micros() as usize / STEP as usize;
    if staying {
        println!("from,to,gap,phase,delivery,injected,ever_old,open,same_track");
        for from in 0..3 {
            for to in (0..3).filter(|to| *to != from) {
                for gap in [1, 3, 5] {
                    for phase in 0..period {
                        for delivery in 0..4 {
                            for inject in [false, true] {
                                trial(&source, from, to, (gap, 0), phase, delivery, Some(inject));
                            }
                        }
                    }
                }
            }
        }
        return;
    }
    println!(
        "from,to,gap,dx,phase,delivery,new_id,unlike,again,ever_old,end_old,right,one,two,probe,any_cut,split_ms"
    );
    for from in 0..3 {
        for to in 0..3 {
            for gap in [0, 1, 3, 5, 6] {
                for dx in [0, 150] {
                    for phase in 0..period {
                        for delivery in 0..4 {
                            trial(&source, from, to, (gap, dx), phase, delivery, None);
                        }
                    }
                }
            }
        }
    }
}
