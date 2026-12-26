//! What a sound in the room is, by one of the everyday kinds a person has a word for, or nothing.
//!
//! The sound model knows 521 kinds from clean recordings. What the microphone in the base hears lies in its own rumble, and
//! there the model called a knock a "Wood block" and an alarm a "Frog" (20 sounds beside a lamp, 26 Dec 2026). So its names
//! aren't told. A small layer over what the model hears inside was taught 14 kinds, and what is none of them.
use crate::classes::EMBEDDED;
use pai_msgs::{SOUND_KINDS_MOST, SoundKind};

/// One line to a kind: its name, how likely it is by itself, and a weight for each of the model's inner values. What
/// begins with `-` is no name: some other sound, and the room alone.
const TAUGHT: &str = include_str!("everyday.txt");
/// Kinds that have a score of their own beside these names (`SoundScores`), which their readers go by.
const TOLD_BY_THEMSELVES: [&str; 3] = ["talking", "music", "laughter"];

struct Kind {
    name: &'static str,
    alone: f32,
    weights: Vec<f32>,
}

pub struct Everyday(Vec<Kind>);

impl Everyday {
    pub fn new() -> Result<Self, String> {
        let kind = |line: &'static str| {
            let (name, numbers) = line.split_once('\t')?;
            let mut numbers = numbers.split(' ').map(|number| number.parse::<f32>().ok());
            let alone = numbers.next()??;
            let weights: Vec<f32> = numbers.collect::<Option<_>>()?;
            (weights.len() == EMBEDDED).then_some(Kind {
                name,
                alone,
                weights,
            })
        };
        let kinds: Option<Vec<Kind>> = TAUGHT.lines().map(kind).collect();
        kinds
            .map(Self)
            .ok_or_else(|| "the everyday sounds can't be read".to_owned())
    }

    /// The likeliest kinds in a patch by what the model heard inside, surest first, each with its share of all there is.
    pub fn likeliest(&self, inside: &[f32]) -> Vec<SoundKind> {
        let fits = |kind: &Kind| {
            let weighed = kind.weights.iter().zip(inside);
            kind.alone + weighed.map(|(weight, value)| weight * value).sum::<f32>()
        };
        let fits: Vec<f32> = self.0.iter().map(fits).collect();
        let most = fits.iter().copied().fold(f32::MIN, f32::max);
        let shares: Vec<f32> = fits.iter().map(|fit| (fit - most).exp()).collect();
        let all: f32 = shares.iter().sum();
        let is_told = |name: &str| !name.starts_with('-') && !TOLD_BY_THEMSELVES.contains(&name);
        let mut told: Vec<SoundKind> = (self.0.iter().zip(shares))
            .filter(|(kind, _)| is_told(kind.name))
            .map(|(kind, share)| SoundKind {
                name: kind.name.to_owned(),
                score: share / all,
            })
            .collect();
        told.sort_by(|a, b| b.score.total_cmp(&a.score));
        told.truncate(SOUND_KINDS_MOST);
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the model would hear inside for a sound just like what `name` was taught to be.
    fn like(everyday: &Everyday, name: &str) -> Vec<f32> {
        let kind = everyday.0.iter().find(|kind| kind.name == name).unwrap();
        kind.weights.iter().map(|weight| weight.max(0.0)).collect()
    }

    #[test]
    fn a_kind_it_was_taught_is_told_by_its_name_the_surest_first() {
        let everyday = Everyday::new().unwrap();
        for name in ["knocking", "a dog barking", "an alarm or a ringing phone"] {
            let told = everyday.likeliest(&like(&everyday, name));
            assert_eq!(told.len(), SOUND_KINDS_MOST);
            assert!(told[0].name == name && told[0].score > 0.9, "{told:?}");
            assert!(told.is_sorted_by(|a, b| a.score >= b.score));
        }
    }

    /// Talk, music and a laugh have their own scores, and the room and an unknown sound no name: none of the others is sure.
    #[test]
    fn what_has_no_name_here_leaves_the_others_unsure() {
        let everyday = Everyday::new().unwrap();
        for name in ["talking", "music", "laughter", "-other", "-room"] {
            let told = everyday.likeliest(&like(&everyday, name));
            assert!(told.iter().all(|kind| kind.name != name), "{told:?}");
            assert!(told[0].score < 0.1, "{name}: {told:?}");
        }
    }
}
