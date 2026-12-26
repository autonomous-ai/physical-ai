//! Offline measurement only. From os/, run
//! cargo run --release -p pai-same-voice --example across_pause -- MODEL.onnx < local.tsv
//! Each row is tab-separated: same|different, WAV path, start, pause, resume, end.
//! Times are integer milliseconds in a 16 kHz mono 16-bit WAV. Give only
//! labelled speech with no lamp playback. The gap is excluded. Each pair
//! starts with empty history. Prints and paths stay out of the output.
use pai_msgs::WhoseVoice;
use pai_same_voice::{RATE, Voice, lately::Lately, read_wav};
use std::{io, path::Path};

#[derive(Debug, Eq, PartialEq)]
enum Said {
    Same,
    Different,
    Unknown,
    Short,
}

fn compare(
    first: &[f32],
    next: &[f32],
    print: impl Fn(&[f32]) -> Result<Vec<f32>, String>,
) -> Result<Said, String> {
    if first.len().min(next.len()) < WhoseVoice::LEAST_SAMPLES {
        return Ok(Said::Short);
    }
    let mut lately = Lately::default();
    let mut voice = |part: &[f32], at| {
        let samples = &part[..part.len().min(WhoseVoice::ASKED_SAMPLES)];
        print(samples).map(|one| lately.number(one, at))
    };
    Ok(match (voice(first, 1)?, voice(next, 2)?) {
        (Some(a), Some(b)) if a == b => Said::Same,
        (Some(_), Some(_)) => Said::Different,
        _ => Said::Unknown,
    })
}

fn pieces<'a>(sound: &'a [f32], times: [&str; 4]) -> Option<(&'a [f32], &'a [f32])> {
    let [start, pause, resume, end] =
        times.map(|ms| ms.parse::<usize>().ok()?.checked_mul(RATE as usize / 1000));
    let (start, pause, resume, end) = (start?, pause?, resume?, end?);
    if start >= pause || pause > resume || resume >= end {
        return None;
    }
    Some((sound.get(start..pause)?, sound.get(resume..end)?))
}

#[derive(Default)]
struct Counts {
    same: usize,
    different: usize,
    unknown: usize,
    short: usize,
}

fn main() -> Result<(), String> {
    let model = std::env::args_os().nth(1).ok_or("need a voice model")?;
    let voice = Voice::load(Path::new(&model))?;
    let (mut same, mut different) = (Counts::default(), Counts::default());
    for (i, row) in io::stdin().lines().enumerate() {
        let err = |why: &str| format!("row {}: {why}", i + 1);
        let row = row.map_err(|_| err("input error"))?;
        let fields: Vec<_> = row.split('\t').collect();
        let &[label, path, start, pause, resume, end] = fields.as_slice() else {
            return Err(err("expected six fields"));
        };
        let count = match label {
            "same" => &mut same,
            "different" => &mut different,
            _ => return Err(err("expected same or different")),
        };
        let sound = read_wav(Path::new(path)).map_err(|_| err("cannot read WAV"))?;
        let (a, b) =
            pieces(&sound, [start, pause, resume, end]).ok_or_else(|| err("invalid times"))?;
        match compare(a, b, |part| voice.embedding(part)).map_err(|_| err("model failed"))? {
            Said::Same => count.same += 1,
            Said::Different => count.different += 1,
            Said::Unknown => count.unknown += 1,
            Said::Short => count.short += 1,
        }
    }
    println!("known\tsame\tdifferent\tuncertain\ttoo_short");
    for (label, n) in [("same", same), ("different", different)] {
        println!(
            "{label}\t{}\t{}\t{}\t{}",
            n.same, n.different, n.unknown, n.short
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_is_no_part_of_either_voice() {
        let samples = [0.0; 96];
        let cut = |times| pieces(&samples, times);
        let (a, b) = cut(["1", "3", "5", "6"]).unwrap();
        assert_eq!((a.len(), b.len()), (32, 16));
        assert!(cut(["1", "4", "3", "6"]).is_none());
        assert!(cut(["1", "3", "5", "7"]).is_none());
    }

    #[test]
    fn two_short_parts_never_make_one_long_enough() {
        let short = vec![0.0; WhoseVoice::LEAST_SAMPLES - 1];
        let full = vec![1.0; WhoseVoice::ASKED_SAMPLES + 1];
        for (a, b) in [
            (&short[..], &short[..]),
            (&short[..], &full[..]),
            (&full[..], &short[..]),
        ] {
            assert_eq!(compare(a, b, |_| unreachable!()).unwrap(), Said::Short);
        }
        let other = vec![0.0; WhoseVoice::LEAST_SAMPLES];
        let model = |part: &[f32]| {
            assert!(part.len() <= WhoseVoice::ASKED_SAMPLES);
            Ok(vec![part[0], 1.0 - part[0]])
        };
        assert_eq!(compare(&full, &full, model).unwrap(), Said::Same);
        assert_eq!(compare(&full, &other, model).unwrap(), Said::Different);
        let unsure = |part: &[f32]| {
            let angle = (part[0] * 68.0).to_radians();
            Ok(vec![angle.cos(), angle.sin()])
        };
        assert_eq!(compare(&full, &other, unsure).unwrap(), Said::Unknown);
        assert!(compare(&full, &other, |_| Err("failed".into())).is_err());
    }
}
