//! Replay suspected splits and paired unmodified controls into World and Seen.
use super::{Desk, Doing, DoingSeen, Face, Read};
use std::io::BufRead;

type Look = (Vec<[f32; 4]>, Option<(usize, bool, Vec<f32>)>, f64);
type Series = (usize, Vec<(usize, usize)>, Vec<Look>);

fn step(d: &mut Desk, look: &Look, due: bool) -> Option<Read> {
    let (boxes, reading, _) = look;
    assert!(boxes.len() <= 1);
    let faces: Vec<_> = boxes
        .iter()
        .map(|&[x, y, r, b]| Face {
            x: x * 640.,
            y: y * 480.,
            width: (r - x) * 640.,
            height: (b - y) * 480.,
            score: 0.99,
            marks: [(0., 0.); 5],
        })
        .collect();
    let v = reading.as_ref().filter(|_| due).map(|(k, _, v)| {
        assert_eq!(*k, 0);
        v.as_slice()
    });
    d.observe(&faces, v)
}

fn trial(series: &Series, skip: usize, phase: usize, delivery: u64, hide: bool, away: bool) {
    let (ix, _, looks) = series;
    assert_eq!(looks.len(), 30);
    assert!(skip < looks.len() && phase <= 8);
    let mut d = Desk::new();
    d.delivery = Some(delivery);
    let mut first = None;
    let mut loss = None;
    let mut split = None;
    let mut published = None;
    let mut world = None;
    // The source stops at look 29. Drain a delivery cycle without a new
    // print. Then play the first 16 looks in place, and once more after
    // eight more looks with the last box or without it, both unprinted.
    for i in 0..74 {
        let due = phase == 8 || i % 8 == phase;
        let seen = match i {
            _ if i == skip && hide => d.observe(&[], None),
            0..30 => step(&mut d, &looks[i], due),
            30..34 => step(&mut d, &looks[29], false),
            34..50 => step(&mut d, &looks[i - 34], due),
            50..58 if away => d.observe(&[], None),
            50..58 => step(&mut d, &looks[15], false),
            _ => step(&mut d, &looks[i - 58], due),
        };
        let Some(r) = seen else { continue };
        if first.is_none() && r.open {
            assert!(i < skip);
            d.seat.sitting_mut().unwrap().saw(
                &[DoingSeen {
                    what: Doing::Drinking,
                    confidence: 1.,
                }],
                d.at,
            );
            first = Some(r);
            continue;
        }
        let Some(a) = &first else { continue };
        if i < 30
            && d.eyes
                .id_at(0)
                .is_some_and(|id| format!("f{id}") != r.camera)
        {
            split.get_or_insert(i);
        }
        if r.camera != a.camera {
            published.get_or_insert(i);
        }
        if r.track != a.track {
            world.get_or_insert(i);
        }
        if r.open && !r.old_drink {
            loss.get_or_insert(i);
        }
        if i == 73 || (!away && [29, 33, 49].contains(&i)) {
            let time = |at: Option<usize>| at.map(|t| t.to_string()).unwrap_or_default();
            println!(
                "{ix},{skip},{phase},{delivery},{},{},{i},{},{},{},{},{},{},{},{},{}",
                hide as u8,
                away as u8,
                time(split),
                time(published),
                time(world),
                time(loss),
                (a.track == r.track) as u8,
                (a.visit == r.visit) as u8,
                (a.face == r.face) as u8,
                r.open as u8,
                r.old_drink as u8
            );
        }
    }
}

pub fn run() {
    println!(
        "series,skip,phase,delivery,hide,away,look,split,published,world,lost,track,visit,face,open,drink"
    );
    for line in std::io::stdin().lock().lines() {
        let row: Series = serde_json::from_str(&line.unwrap()).expect("series");
        for &(skip, phase) in &row.1 {
            for offset in 0..4 {
                for hide in [false, true] {
                    for away in [false, true] {
                        trial(&row, skip, phase, offset, hide, away)
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_eyes::who;

    fn picture(axis: usize) -> Look {
        let mut print = vec![0.; who::PRINT];
        print[axis] = 1.;
        (vec![[0.3, 0.2, 0.5, 0.6]], Some((0, true, print)), 0.)
    }

    #[test]
    fn the_sitting_can_be_recovered_when_the_old_track_returns() {
        let a = picture(0);
        let b = picture(1);
        for offset in 0..4 {
            let mut d = Desk::new();
            d.delivery = Some(offset);
            for _ in 0..16 {
                step(&mut d, &a, true);
            }
            let before = step(&mut d, &a, true).unwrap();
            assert!(before.open);
            d.seat.sitting_mut().unwrap().saw(
                &[DoingSeen {
                    what: Doing::Drinking,
                    confidence: 1.,
                }],
                d.at,
            );
            d.observe(&[], None);
            for _ in 0..8 {
                step(&mut d, &b, true);
            }
            for _ in 0..8 {
                let active = step(&mut d, &a, true).unwrap();
                assert_ne!(active.track, before.track);
                assert!(active.open && !active.old_drink);
            }
            for _ in 0..8 {
                d.observe(&[], None);
            }
            for _ in 0..8 {
                step(&mut d, &a, true);
            }
            let back = step(&mut d, &a, true).unwrap();
            assert_eq!(back.track, before.track);
            assert!(back.open && back.old_drink);
        }
    }
}
