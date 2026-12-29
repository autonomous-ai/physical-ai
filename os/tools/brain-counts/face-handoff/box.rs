mod comparison;
use comparison::signals;
use pai_eyes::{bus_out::Ids, who};
use std::io::BufRead;
type Look = (Vec<[f32; 4]>, Option<(usize, bool, Vec<f32>)>, f64);

fn control(looks: &[Look], unique: bool) -> Option<[bool; 5]> {
    // Select exactly the earlier cohort using geometry alone. In parallel
    // feed every frame and every detection, even if no print was taken.
    let mut selection = Ids::default();
    let mut geometry = Ids::default();
    let mut tested = Ids::default();
    let mut seq = Vec::new();
    let mut first = None;
    let mut pending = false;
    let mut last_luma = 0.;
    let (mut gap, mut changed, mut geometry_change) = (false, false, false);
    for (index, (boxes, sample, luma)) in looks.iter().enumerate() {
        let tick = (index as u64 + 1) * 250_000;
        let raw = geometry.of(boxes, tick);
        let actual = tested.of(boxes, tick);
        if let Some(id) = first
            && !raw.contains(&id)
        {
            pending = true;
        }
        let Some((which, fresh, v)) = sample else {
            continue;
        };
        if unique && !fresh {
            continue;
        }
        if selection.of(&[boxes[*which]], tick)[0] != 1 {
            return None;
        }
        assert_eq!(v.len(), who::PRINT);
        assert!((who::likeness(v, v) - 1.).abs() < 1e-5);
        let id = *first.get_or_insert(raw[*which]);
        geometry_change |= raw[*which] != id;
        if pending && !unique {
            eprintln!("mean luma across missing look {last_luma:.2} -> {luma:.2}");
        }
        last_luma = *luma;
        gap |= pending;
        pending = false;
        tested.printed_at(*which, v);
        changed |= tested.id_at(*which) != Some(actual[*which]);
        seq.push(v.clone());
    }
    if seq.len() < 4 {
        return None;
    }
    Some([
        gap,
        signals(&seq)[2],
        changed,
        geometry_change,
        seq_is_gap_free(looks),
    ])
}
fn seq_is_gap_free(looks: &[Look]) -> bool {
    let mut present = looks.iter().skip_while(|(_, s, _)| s.is_none());
    let mut skipped = false;
    for (_, s, _) in &mut present {
        if s.is_none() {
            skipped = true;
        } else if skipped {
            return false;
        }
    }
    true
}

fn main() {
    let mut totals = [[[0usize; 6]; 2]; 2];
    let mut series = 0;
    for line in std::io::stdin().lock().lines() {
        let looks: Vec<Look> = serde_json::from_str(&line.unwrap()).expect("clip");
        series += 1;
        for (group, rows) in totals.iter_mut().enumerate() {
            if let Some([gap, old, changed, other, full]) = control(&looks, group == 1) {
                let row = &mut rows[usize::from(gap)];
                for (n, value) in
                    row.iter_mut()
                        .zip([true, old, changed, other, !full, changed && !old])
                {
                    *n += usize::from(value);
                }
            }
        }
    }
    assert_eq!(series, 100);
    println!(
        "unique missing_id stable previous_probe actual_split geometry_change missed_sample new_split"
    );
    for (g, rows) in totals.iter().enumerate() {
        for (gap, row) in rows.iter().enumerate() {
            println!(
                "{g} {gap} {} {} {} {} {} {}",
                row[0], row[1], row[2], row[3], row[4], row[5]
            );
        }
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
                        let split = other && gap > 0 && axes.len() >= 6;
                        let expected = if split { 2 } else { 1 };
                        assert_eq!(ids.of(&[[0.1, 0.1, 0.3, 0.4]], now), [expected]);
                        assert_eq!(ids.unlike(expected).contains(&1), split);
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
