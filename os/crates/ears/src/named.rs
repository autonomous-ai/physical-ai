//! The likeliest few of the 521 kinds of sound the model knows, by name, each with how sure it is
//! (`SoundClasses::Scored`'s `kinds`). There is no bar here: whoever reads them decides what matters.
use crate::classes::sigmoid;
use pai_msgs::{SOUND_KINDS_MOST, SoundKind};

/// AudioSet's names in the model's own order: `yamnet_class_map.csv` of
/// TensorFlow's YAMNet (Apache-2.0), one a line.
const NAMES: &str = include_str!("named_kinds.txt");

/// What names no sound: AudioSet's whole branch of the place and the recording (Silence, the insides and outsides, an echo,
/// noise, a radio), and its headings over the animals ("Animal", "Domestic animals, pets"), which stand first beside a dog
/// and alone beside a motor.
fn no_name(kind: usize) -> bool {
    matches!(kind, 67 | 68 | 81 | 103 | 494 | 500..=520)
}

/// The likeliest kinds in one patch's logits, surest first.
pub fn likeliest(logits: &[f32]) -> Vec<SoundKind> {
    let mut told: Vec<(f32, &str)> = NAMES
        .lines()
        .zip(logits)
        .enumerate()
        .filter(|(kind, _)| !no_name(*kind))
        .map(|(_, (name, &logit))| (logit, name))
        .collect();
    told.sort_by(|a, b| b.0.total_cmp(&a.0));
    told.truncate(SOUND_KINDS_MOST);
    told.into_iter()
        .map(|(logit, name)| SoundKind {
            name: name.to_owned(),
            score: sigmoid(logit),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(name: &str) -> usize {
        NAMES.lines().position(|line| line == name).unwrap()
    }

    #[test]
    fn the_names_are_the_models_own_in_its_order() {
        assert_eq!(NAMES.lines().count(), 521);
        for (at, name) in [
            (0, "Speech"),
            (13, "Laughter"),
            (48, "Walk, footsteps"),
            (132, "Music"),
            (348, "Door"),
            (353, "Knock"),
        ] {
            assert_eq!(kind(name), at);
        }
    }

    #[test]
    fn the_likeliest_come_by_name_surest_first_with_no_bar() {
        let mut logits = vec![-9.0; 521];
        logits[kind("Dog")] = 2.0;
        logits[kind("Alarm clock")] = -3.0;
        let told = likeliest(&logits);
        assert_eq!(told.len(), SOUND_KINDS_MOST);
        assert_eq!(told[0].name, "Dog");
        assert_eq!(told[1].name, "Alarm clock");
        assert!((told[0].score - 0.881).abs() < 0.001 && (told[1].score - 0.047).abs() < 0.001);
    }

    #[test]
    fn a_cough_is_told_and_the_place_is_not() {
        let mut logits = vec![-9.0; 521];
        for name in [
            "Silence",
            "Inside, small room",
            "Outside, urban or manmade",
            "Echo",
        ] {
            logits[kind(name)] = 5.0;
        }
        logits[kind("Cough")] = 2.0;
        let told = likeliest(&logits);
        assert_eq!(told[0].name, "Cough");
        assert!(told[1..].iter().all(|kind| kind.score < 0.2), "{told:?}");
    }
}
