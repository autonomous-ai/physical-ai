//! What would the eyes' judge have said of a day's record, and what does it say
//! now? The judge itself, twice over the same looks: **as it was**, never told
//! where the head points, and **as it is**, told that and whether the head
//! moved, by the eyes' own `JointHistory` (`activity::Judge::aimed`).
//!
//! `zcat -f BUS... | cargo run -q --release -p pai-eyes --example stood_replay -- YYYY-MM-DD HH:MM HH:MM`
//!
//! Reads `room/stood_up`, `humans/faces/tracked` and `body/joint_states` from
//! the bus's records, all of them from the first on (a sitting's baseline is its
//! first two minutes); the times (+07:00) say which words are counted. Each word
//! of the record goes by its number. **No clock times and no places are
//! printed**: told or not, seconds apart, and whether their face was taken again
//! with the head at rest.
//!
//! **Which word is real** is meant like this and no other way: no near face
//! stood at their carried place (the new judge's) in the 20 s behind it. Where
//! that place was never in the picture in those 20 s, nobody could have been
//! seen there, and the word is "not known".
//!
//! What it can't know: the record has the published faces and not the
//! detector's own, no pitch of a head, and no print of a face.
use pai_eyes::activity::{Judge, Look};
use pai_eyes::speaking::JointHistory;
use std::io::BufRead;

const TOPICS: [&str; 3] = ["room/stood_up", "humans/faces/tracked", "body/joint_states"];
/// The camera's picture, width per height.
const WIDE: f32 = 4.0 / 3.0;
/// A replayed word belongs to the record's if this near before it, and after it
/// (the judge's own 2 s later at the least, a put off one up to 20 s).
const BEFORE_MS: u64 = 5_000;
const AFTER_MS: u64 = 25_000;
/// Their face "taken again": from the loss (the word less 2 s) to then.
const LOSS_MS: u64 = 2_000;
/// Real: nobody at their place this long behind the word.
const REAL_MS: u64 = 20_000;

enum Row {
    Word,
    Faces(Vec<Look>, u64),
    Joints(pai_msgs::JointState),
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    for byte in text.bytes().take_while(|byte| *byte != b'=') {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

fn row(line: &str) -> Option<(u64, Row)> {
    if !TOPICS.iter().any(|topic| line.contains(topic)) {
        return None;
    }
    let one: serde_json::Value = serde_json::from_str(line).ok()?;
    let (topic, at, body) = match one.get("payload_b64") {
        Some(payload) => (
            one["header"]["topic"].as_str()?,
            one["header"]["at_unix_ms"].as_u64()?,
            serde_json::from_slice(&base64(payload.as_str()?)?).ok()?,
        ),
        None => (one["t"].as_str()?, one["at"].as_u64()?, one["b"].clone()),
    };
    let row = match TOPICS.iter().position(|one| *one == topic)? {
        0 => Row::Word,
        1 => {
            let edge = |face: &serde_json::Value, key: &str| face[key].as_f64().map(|v| v as f32);
            let looks = body["faces"].as_array()?.iter().filter_map(|face| {
                let (left, right) = (edge(face, "xmin")?, edge(face, "xmax")?);
                let (top, bottom) = (edge(face, "ymin")?, edge(face, "ymax")?);
                let across = (left + right) / 2.0;
                Some(Look {
                    height: bottom - top,
                    centre_x: across * WIDE,
                    centre_y: (top + bottom) / 2.0,
                    across,
                    pitch: 0.5,
                })
            });
            Row::Faces(looks.collect(), body["age_ms"].as_u64().unwrap_or(0))
        }
        _ => Row::Joints(serde_json::from_value(body).ok()?),
    };
    Some((at, row))
}

/// One judge's run: when it said "stood up", when it held a getting-up (said or
/// not yet), and when it took the sitter's face with the head at rest.
#[derive(Default)]
struct Run {
    judge: Judge,
    told: Vec<u64>,
    held: Vec<u64>,
    at_rest: Vec<u64>,
    /// When it took the sitter's face at all, and when their place was in the picture.
    seen: Vec<u64>,
    could_see: Vec<u64>,
}

impl Run {
    fn poll(&mut self, at: u64) {
        if self.judge.stood_up(at * 1_000).is_some() {
            self.told.push(at);
        }
    }

    fn looked(&mut self, at: u64, faces: &[Look], moving: bool) {
        self.judge.looked(at * 1_000, faces);
        let seen = (self.judge.sitting(at * 1_000))
            .is_some_and(|sitting| sitting.last_face_us == at * 1_000);
        if seen {
            self.seen.push(at);
        }
        if self.judge.place_in_picture() {
            self.could_see.push(at);
        }
        if seen && !moving {
            self.at_rest.push(at);
        }
        if !self.judge.not_standing_up() && self.judge.sitting(at * 1_000).is_some() {
            self.held.push(at);
        }
        self.poll(at);
    }

    /// Whether the word is real, as the head of this file means it.
    fn real(&self, word: u64) -> Option<bool> {
        let behind = |at: &u64| *at > word && *at <= word + REAL_MS;
        if self.seen.iter().any(behind) {
            return Some(false);
        }
        self.could_see.iter().any(behind).then_some(true)
    }

    fn near(times: &[u64], word: u64, after: u64) -> Option<u64> {
        (times.iter().copied()).find(|at| *at + BEFORE_MS >= word && *at <= word + after)
    }
}

fn count(mut rows: Vec<(u64, Row)>, start: u64, end: u64) -> String {
    rows.sort_by_key(|(at, _)| *at);
    let (mut old, mut new) = (Run::default(), Run::default());
    let mut joints = JointHistory::default();
    let (mut words, mut looks, mut moving_looks, mut unknown) = (Vec::new(), 0u32, 0u32, 0u32);
    for (at, row) in rows {
        let counted = (start..=end).contains(&at);
        match row {
            Row::Word if counted => words.push(at),
            Row::Word => {}
            Row::Joints(state) => joints.push(&state, at, false),
            Row::Faces(faces, age) => {
                let frame = at.saturating_sub(age);
                let (aim, moving) = (joints.aim_at(frame), joints.head_moved_at(frame));
                if counted {
                    looks += 1;
                    moving_looks += u32::from(moving == Some(true));
                    unknown += u32::from(moving.is_none());
                }
                new.judge.aimed(at * 1_000, aim, moving, WIDE);
                old.looked(at, &faces, moving == Some(true));
                new.looked(at, &faces, moving == Some(true));
            }
        }
        old.poll(at);
        new.poll(at);
    }
    let share = |part: u32| part * 100 / looks.max(1);
    let mut out = vec![
        format!(
            "{} words in the record's stretch; {looks} looks, the head moving in {} of 100, not known in {}",
            words.len(),
            share(moving_looks),
            share(unknown)
        ),
        String::new(),
        "| stood up | as it was | as it is | later than as it was | their face taken again, head at rest | if not told | real |".into(),
        "|---|---|---|---:|---|---|---|".into(),
    ];
    let (mut was_told, mut is_told) = (Vec::new(), Vec::new());
    let (mut real, mut unknown_real, mut real_told) = (0, 0, Vec::new());
    for (number, word) in (1..).zip(&words) {
        let was = Run::near(&old.told, *word, BEFORE_MS);
        let is = Run::near(&new.told, *word, AFTER_MS);
        let back = (new.at_rest.iter()).any(|at| *at + LOSS_MS > *word && *at <= *word + AFTER_MS);
        was_told.extend(was.map(|_| number));
        is_told.extend(is.map(|_| number));
        let why = if is.is_some() {
            "–"
        } else if back {
            "they are there"
        } else if Run::near(&new.held, *word, AFTER_MS).is_some() {
            "put off and dropped: the head never rested on their place"
        } else {
            "no getting-up in the looks"
        };
        let later = was.zip(is).map_or("–".into(), |(was, is)| {
            format!("{:.1} s", (is as f64 - was as f64) / 1_000.0)
        });
        let real_word = match new.real(*word) {
            Some(true) => {
                real += 1;
                if let Some(is) = is {
                    // Behind what the old one said; where it said nothing, behind the record's word.
                    let than = was.unwrap_or(*word);
                    real_told.push(format!(
                        "no. {number} {:.1} s",
                        (is as f64 - than as f64) / 1_000.0
                    ));
                }
                "yes"
            }
            Some(false) => "no",
            None => {
                unknown_real += 1;
                "not known"
            }
        };
        let yes = |told: bool| if told { "told" } else { "not" };
        out.push(format!(
            "| no. {number} | {} | {} | {later} | {} | {why} | {real_word} |",
            yes(was.is_some()),
            yes(is.is_some()),
            if back { "yes" } else { "no" },
        ));
    }
    let strays = |told: &[u64]| {
        (told.iter())
            .filter(|at| (start..=end).contains(*at))
            .filter(|at| {
                !(words.iter()).any(|word| **at + BEFORE_MS >= *word && **at <= word + AFTER_MS)
            })
            .count()
    };
    out.push(String::new());
    out.push(format!(
        "Told of the record's {}: {} as it was {was_told:?}, {} as it is {is_told:?}. Told where the record has no word: {} as it was, {} as it is.",
        words.len(),
        was_told.len(),
        is_told.len(),
        strays(&old.told),
        strays(&new.told)
    ));
    out.push(format!(
        "Real (no near face at their carried place in the 20 s behind the word): {real} of {}, {unknown_real} not known. Of the real the judge as it is still tells {}, later by: {}.",
        words.len(),
        real_told.len(),
        if real_told.is_empty() {
            "-".into()
        } else {
            real_told.join(", ")
        }
    ));
    out.join("\n")
}

/// `YYYY-MM-DD` and `HH:MM` at +07:00, as milliseconds since 1970.
fn unix_ms(day: &str, time: &str) -> Option<u64> {
    let mut date = day.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, date) = (date.next()??, date.next()??, date.next()??);
    let (hours, minutes) = time.split_once(':')?;
    let year = if month <= 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + date - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    let minutes =
        days * 1_440 + (hours.parse::<i64>().ok()? - 7) * 60 + minutes.parse::<i64>().ok()?;
    u64::try_from(minutes * 60_000).ok()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [day, from, to] = args.as_slice() else {
        eprintln!("zcat -f BUS... | stood_replay YYYY-MM-DD HH:MM HH:MM");
        std::process::exit(2);
    };
    let (Some(start), Some(end)) = (unix_ms(day, from), unix_ms(day, to)) else {
        eprintln!("not a day and two times: {day} {from} {to}");
        std::process::exit(2);
    };
    let rows: Vec<(u64, Row)> = (std::io::stdin().lock().split(b'\n'))
        .map_while(Result::ok)
        .filter_map(|line| row(&String::from_utf8_lossy(&line)))
        .collect();
    if rows.is_empty() {
        eprintln!("NOTHING READ: none of its topics in what came in");
        std::process::exit(1);
    }
    println!("{}", count(rows, start, end));
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_798_600_000_000;

    fn faces(at: u64, faces: &str) -> (u64, Row) {
        let line = format!(r#"{{"t":"humans/faces/tracked","at":{at},"b":{{"faces":[{faces}]}}}}"#);
        row(&line).unwrap()
    }

    fn joints(at: u64, pitch: f64, speed: f64) -> (u64, Row) {
        let line = format!(
            r#"{{"t":"body/joint_states","at":{at},"b":{{"name":["base_yaw","shoulder","elbow","head_roll","head_pitch"],"position":[0,0,0,0,{pitch}],"velocity":[0,0,0,0,{speed}],"effort":[],"commanded":[]}}}}"#
        );
        row(&line).unwrap()
    }

    fn face(across: f32, top: f32) -> String {
        format!(
            r#"{{"id":"f1","xmin":{},"xmax":{},"ymin":{top},"ymax":{}}}"#,
            across - 0.07,
            across + 0.07,
            top + 0.25
        )
    }

    /// Sat for 125 s; then the face goes up and away, the head still; back, and
    /// later the same in the picture, by the head's own turn down.
    #[test]
    fn the_old_judge_and_the_new_over_the_same_looks() {
        let mut rows = Vec::new();
        for tenth in 0..2_000u64 {
            let at = T0 + tenth * 100;
            let turning = (1_590..1_600).contains(&tenth);
            let pitch = 0.034 * (tenth.saturating_sub(1_589)).min(10) as f64;
            rows.push(joints(at, pitch, if turning { 0.34 } else { 0.0 }));
            let seen = match tenth {
                0..1_250 => face(0.45, 0.3),
                1_250..1_260 => face(0.45, 0.3 - 0.02 * (tenth - 1_249) as f32),
                1_400..1_590 => face(0.45, 0.3),
                1_590..1_600 => face(0.45, 0.3 - 0.02 * (tenth - 1_589) as f32),
                _ => String::new(),
            };
            rows.push(faces(at + 1, &seen));
        }
        rows.push((T0 + 128_000, Row::Word));
        rows.push((T0 + 162_000, Row::Word));
        let told = count(rows, T0, T0 + 200_000);
        assert!(
            told.contains("| no. 1 | told | told | 0.0 s | yes | – | no |"),
            "{told}"
        );
        assert!(told.contains("| no. 2 | told | not |"), "{told}");
        assert!(told.contains("Real (no near face at their carried place in the 20 s behind the word): 1 of 2, 0 not known"), "{told}");
    }

    #[test]
    fn a_day_and_a_time_at_plus_seven() {
        assert_eq!(unix_ms("1970-01-01", "07:00"), Some(0));
        assert_eq!(unix_ms("2026-12-31", "02:00"), Some(1_798_657_200_000));
    }
}
