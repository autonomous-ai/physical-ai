//! Hide one additional eligible look per trial, retaining the original timing.
//! Phase 8 prints at every eligible look. Phases 0..7 use the two-second clock.
use pai_eyes::bus_out::Ids;
use std::io::BufRead;
type Look = (Vec<[f32; 4]>, Option<(usize, bool, Vec<f32>)>, f64);

fn occlude(looks: &[Look], skip: usize, phase: usize) -> Option<bool> {
    let mut geometry = Ids::default();
    let mut actual = Ids::default();
    let mut start_id = None;
    let mut split = false;
    for (i, (boxes, sample, _)) in looks.iter().enumerate() {
        let tick = (i + 1) as u64 * 250_000;
        if i == skip {
            geometry.of(&[], tick);
            actual.of(&[], tick);
            continue;
        }
        let base = geometry.of(boxes, tick);
        let ids = actual.of(boxes, tick);
        if let Some((k, _, print)) = sample {
            if *start_id.get_or_insert(base[*k]) != base[*k] {
                return None;
            }
            if phase < 8 && i % 8 != phase {
                continue;
            }
            actual.printed_at(*k, print);
            split |= actual.id_at(*k) != Some(ids[*k]);
        }
    }
    Some(split)
}
fn main() {
    let mut total = 0;
    for (ix, line) in std::io::stdin().lock().lines().enumerate() {
        let x: Vec<Look> = serde_json::from_str(&line.unwrap()).unwrap();
        let mut g = Ids::default();
        let mut frames = vec![];
        let mut stable = true;
        for (i, (boxes, sample, _)) in x.iter().enumerate() {
            if let Some((k, ..)) = sample {
                frames.push(i);
                stable &= g.of(&[boxes[*k]], (i + 1) as u64 * 250_000)[0] == 1;
            }
        }
        if !stable || frames.len() < 4 {
            continue;
        }
        total += 1;
        for phase in 0..=8 {
            assert_eq!(occlude(&x, usize::MAX, phase), Some(false));
            let reads: Vec<_> = frames
                .iter()
                .copied()
                .filter(|i| phase == 8 || i % 8 == phase)
                .collect();
            for &i in &frames {
                if reads.iter().filter(|&&t| t < i).count() < 2
                    || reads.iter().filter(|&&t| t > i).count() < 2
                {
                    continue;
                }
                if let Some(split) = occlude(&x, i, phase) {
                    println!("{ix} {i} {phase} {}", u8::from(split));
                }
            }
        }
    }
    assert_eq!(total, 91);
}
