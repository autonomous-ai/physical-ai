//! Can a pair of prints in a single camera box supply the missing "unlike"?
//! Offline only. The second id is a counterfactual; no tracking decision is made.
use pai_eyes::{
    bus_out::Ids,
    who::{self, SaidBy},
};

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
pub fn signals(seq: &[Vec<f32>]) -> [bool; 4] {
    // Compare two adjoining pictures to the earlier aggregate before mixing either into it.
    // Keep the same normalization and rejection as Ids::printed. Last field uses Ids itself.
    let mut out = [false; 4];
    // Compare each possible cut with at least two samples on both sides,
    // without asking whether the first reading was individually rejected.
    out[3] = (4..=seq.len()).any(|end| pair(&seq[..end]));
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
