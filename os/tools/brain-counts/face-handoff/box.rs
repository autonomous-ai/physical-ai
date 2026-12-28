mod comparison;
use comparison::signals;
use pai_eyes::{bus_out::Ids, who};
use std::io::BufRead;
type Look = (u64, [f32; 4], Vec<f32>);

fn tally(row: &mut [usize; 6], seq: &[Vec<f32>]) {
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
    let mut totals = [[0usize; 6]; 4];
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
    println!("frames series eligible one two unlike_and_agree any_cut");
    for (name, totals) in ["all", "unique", "stable", "stable-unique"]
        .iter()
        .zip(totals)
    {
        println!(
            "{name} {} {} {} {} {} {}",
            totals[0], totals[1], totals[2], totals[3], totals[4], totals[5]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn evidence(axes: &[usize]) -> [bool; 4] {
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
        assert_eq!(
            evidence(&[0, 0, 0, 0, 1, 1, 1, 1]),
            [true, true, true, true]
        );
        assert_eq!(
            evidence(&[0, 0, 0, 0, 0, 0, 0, 0]),
            [false, false, false, false]
        );
        assert_eq!(
            evidence(&[0, 0, 0, 0, 1, 0, 0, 0]),
            [true, false, false, false]
        );
        assert_eq!(
            evidence(&[0, 0, 0, 0, 1, 2, 0, 0]),
            [true, true, false, false]
        );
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
