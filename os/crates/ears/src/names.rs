//! Which sudden sound a patch holds, however quiet it is: a small layer over
//! all the model says of it. The model alone names a knock only when it is
//! loud; what it says of its 521 sounds together tells a quiet one too.
//!
//! `names.csv` is what was learned (docs/ears.md): one row for each input it
//! uses, and one weight for each kind. The likeliest kind is the answer, so
//! there is no bar. Only a knock, a clap and glass are ever told; the other
//! kinds are there so that those three aren't said in their place.
use pai_msgs::SuddenKind;
use std::sync::LazyLock;

/// How much louder the model hears a patch the second time: 20 dB. The layer
/// learned from the model's two answers, at this gain.
pub const LOUDER: f32 = 10.0;
/// The model's answers stay in this range, as they were learned from.
const RANGE: (f32, f32) = (-25.0, 10.0);

struct Names {
    /// None for a kind that is never told.
    kinds: Vec<Option<SuddenKind>>,
    begin: Vec<f32>,
    /// An input, and its weight for each kind.
    rows: Vec<(usize, Vec<f32>)>,
}

static NAMES: LazyLock<Names> = LazyLock::new(|| read(include_str!("names.csv")));

fn read(text: &str) -> Names {
    let numbers = |line: &str| -> Vec<f32> {
        line.split(',')
            .skip(1)
            .map(|cell| cell.parse().expect("names.csv holds numbers"))
            .collect()
    };
    let mut lines = text.lines();
    let kinds = lines.next().expect("names.csv names its kinds");
    let begin = lines.next().expect("names.csv has where each begins");
    Names {
        kinds: kinds
            .split(',')
            .skip(1)
            .map(|kind| match kind {
                "knock" => Some(SuddenKind::Knock),
                "clap" => Some(SuddenKind::Clap),
                "glass" => Some(SuddenKind::Glass),
                _ => None,
            })
            .collect(),
        begin: numbers(begin),
        rows: lines
            .map(|line| {
                let input = line.split(',').next().and_then(|cell| cell.parse().ok());
                (input.expect("names.csv says which input"), numbers(line))
            })
            .collect(),
    }
}

/// The likeliest kind and its share among all of them, if it is one that is
/// told. `answers` are the model's
/// for the patch as it is, then for the same patch [`LOUDER`].
pub fn likeliest(answers: &[f32]) -> Option<(SuddenKind, f32)> {
    let names = &*NAMES;
    let mut sums = names.begin.clone();
    for (input, weights) in &names.rows {
        let answer = answers[*input].clamp(RANGE.0, RANGE.1);
        for (sum, weight) in sums.iter_mut().zip(weights) {
            *sum += answer * weight;
        }
    }
    let (kind, most) = sums.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    let all: f32 = sums.iter().map(|sum| (sum - most).exp()).sum();
    names.kinds[kind].map(|kind| (kind, 1.0 / all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole_and_tells_three_kinds() {
        let names = &*NAMES;
        let told: Vec<_> = names.kinds.iter().flatten().collect();
        assert_eq!(
            told,
            [&SuddenKind::Clap, &SuddenKind::Glass, &SuddenKind::Knock]
        );
        assert_eq!(names.begin.len(), names.kinds.len());
        assert!(!names.rows.is_empty());
        for (input, weights) in &names.rows {
            assert!(*input < 2 * crate::classes::CLASSES);
            assert_eq!(weights.len(), names.kinds.len());
        }
    }

    /// The kinds the table was made with (`tools/ears-names`).
    #[test]
    fn the_kinds_are_the_nine_it_learned() {
        let kinds = include_str!("names.csv").lines().next().unwrap();
        assert_eq!(
            kinds,
            "input,clap,creak,glass,keys,knock,other,room,steps,talk"
        );
    }
}
