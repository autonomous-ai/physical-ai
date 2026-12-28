//! Can a pair of prints in a single camera box supply the missing "unlike"?
//! Offline only. The second id is a counterfactual; no tracking decision is made.
use pai_eyes::{
    bus_out::Ids,
    who::{self, SaidBy},
};
use std::io::BufRead;

fn pair(seq: &[Vec<f32>]) -> bool {
    // Give the last two pictures their own box. Only the position changes;
    // use Eyes' actual comparisons on both sides, including single bad looks.
    let mut ids = Ids::default();
    let cut = seq.len() - 2;
    let left = [0.1, 0.1, 0.3, 0.4];
    let right = [0.6, 0.1, 0.8, 0.4];
    for (i, v) in seq.iter().enumerate() {
        let id = ids.of(
            &[if i < cut { left } else { right }],
            (i as u64 + 1) * 250_000,
        )[0];
        ids.printed(id, v);
    }
    let second = SaidBy {
        face: "f2".into(),
        from_us: 0,
        to_us: u64::MAX,
    };
    ids.print_of(&second).is_some() && ids.unlike(2).contains(&1)
}
fn signals(seq: &[Vec<f32>]) -> [bool; 3] {
    // Compare two adjoining pictures to the earlier aggregate before mixing either into it.
    // Keep the same normalization and rejection as Ids::printed. Last field uses Ids itself.
    let mut out = [false; 3];
    let mut sum = vec![0.; who::PRINT];
    for (i, v) in seq.iter().enumerate() {
        let norm = who::likeness(&sum, &sum).sqrt().max(1e-6);
        let unlike = |x: &[f32]| who::likeness(&sum, x) / norm < who::HOLD_LIKENESS;
        if i >= 2 && unlike(v) {
            out[0] = true;
            if let Some(next) = seq.get(i + 1)
                && unlike(next)
            {
                out[1] = true;
                out[2] |= pair(&seq[..i + 2]);
            }
        } else {
            for (s, x) in sum.iter_mut().zip(v) {
                *s += x
            }
        }
    }
    out
}
type Look = (u64, [f32; 4], Vec<f32>);

fn tally(row: &mut [usize; 5], seq: &[Vec<f32>]) {
    if seq.len() < 4 {
        return;
    }
    row[1] += 1;
    for (n, yes) in row[2..].iter_mut().zip(signals(seq)) {
        *n += usize::from(yes);
    }
}
fn main() {
    // A single pipe from controls.py. Never retain a series after its count.
    let mut totals = [[0usize; 5]; 4];
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (group, looks): (usize, Vec<Look>) = serde_json::from_str(&line).expect("series");
        let mut ids = Ids::default();
        let mut seq = Vec::new();
        let mut stable = true;
        for (frame, edges, v) in looks {
            assert_eq!(v.len(), who::PRINT);
            assert!((who::likeness(&v, &v) - 1.).abs() < 1e-5);
            stable &= ids.of(&[edges], (frame + 1) * 250_000)[0] == 1;
            seq.push(v);
        }
        totals[group][0] += 1;
        tally(&mut totals[group], &seq);
        if stable && !seq.is_empty() {
            totals[group + 2][0] += 1;
            tally(&mut totals[group + 2], &seq);
        }
    }
    println!("frames series eligible one two unlike_and_agree");
    for (name, totals) in ["all", "unique", "stable", "stable-unique"]
        .iter()
        .zip(totals)
    {
        println!(
            "{name} {} {} {} {} {}",
            totals[0], totals[1], totals[2], totals[3], totals[4]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn evidence(axes: &[usize]) -> [bool; 3] {
        let seq: Vec<_> = axes
            .iter()
            .map(|&a| {
                let mut p = vec![0.; who::PRINT];
                p[a] = 1.;
                p
            })
            .collect();
        signals(&seq)
    }
    #[test]
    fn first_and_second_sitter() {
        assert_eq!(evidence(&[0, 0, 0, 0, 1, 1, 1, 1]), [true, true, true]);
        assert_eq!(evidence(&[0, 0, 0, 0, 0, 0, 0, 0]), [false, false, false]);
        assert_eq!(evidence(&[0, 0, 0, 0, 1, 0, 0, 0]), [true, false, false]);
        assert_eq!(evidence(&[0, 0, 0, 0, 1, 2, 0, 0]), [true, true, false]);
    }

    // Reproduce the four unsplit positions, retaining the absolute phase
    // of the two-second clock across a gap. Report the earliest *next*
    // look which could carry the comparison, without sending anything.
    #[test]
    fn four_misses_and_their_controls() {
        let step = 250_000;
        let every = who::RECOGNISE_EVERY.as_micros() as u64 / step;
        let mut at = Vec::new();
        for gap in [0, 1, 3, 5] {
            for phase in 0..every {
                for (other, one_bad) in [(true, false), (false, false), (false, true)] {
                    let mut ids = Ids::default();
                    let mut axes = Vec::new();
                    let mut first = None;
                    let back = 4 * every + gap;
                    for i in 0..(back + 4 * every) {
                        let now = (i + 1) * step;
                        if (4 * every..back).contains(&i) {
                            ids.of(&[], now);
                            continue;
                        }
                        assert_eq!(ids.of(&[[0.1, 0.1, 0.3, 0.4]], now), [1]);
                        assert!(ids.unlike(1).is_empty());
                        if i % every != phase {
                            continue;
                        }
                        let n = usize::from(i >= back && (other || (one_bad && axes.len() == 4)));
                        let mut v = vec![0.; who::PRINT];
                        v[n] = 1.;
                        ids.printed_at(0, &v);
                        axes.push(n);
                        if evidence(&axes)[2] && first.is_none() {
                            assert!(i >= back);
                            first = Some((i - back + 1) * step);
                        }
                    }
                    assert_eq!(first.is_some(), other);
                    at.extend(first);
                }
            }
        }
        assert_eq!(at.len(), 32);
        println!(
            "{} replacements, comparison available at next look in {}..{} us",
            at.len(),
            at.iter().min().unwrap(),
            at.iter().max().unwrap()
        );
    }
}
