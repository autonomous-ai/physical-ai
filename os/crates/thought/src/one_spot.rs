//! What is different at one spot of the room, asked with nothing but that spot, cut out of the picture as it was and of the one as it is (L on #13392, 1 January). It saves most of what a look at
//! the whole picture writes: a line in place of six. On drawn things in fifteen free recordings our Qwen named 145 of 150 so, and saw a thing where there was none in 3 of 60; both cut from the
//! small pictures, as sharper ones were no better (`os/tools/brain-counts/thing-or-somebody/one_spot.py`).
//!
//! Which spot, the room's memory says ([`crate::room_memory`]). Where somebody is, the looks do ([`crate::before_them`]); by the memory's word nobody asks yet.
use crate::both::Picture;
use crate::stream::{ago, jpeg_url, with_pictures};
use pai_mind::model::{A_WORD, Ask};
use serde_json::json;

/// What it is asked: word for word the page that was counted.
pub const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/one-spot.md");

/// How much of the picture's width and height is shown about the spot, as it was counted; more where the spot is larger.
const SHARE: f32 = 0.4;
/// How wide what is cut is shown, in points: the size the small pictures have.
const SHOWN: usize = 320;

/// How a thing is different.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    New,
    Gone,
    Changed,
    /// It is a person, by whatever of them is there, and what they do.
    Somebody,
}

/// One thing that is different at the spot: how, and the model's own words for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Different {
    pub how: How,
    pub what: String,
}

/// The question what is different at the spot of `points`, a row after the other and `wide` of them each, from the picture `newer` to `older`. In that one the same spot lies `aside` of
/// where it is in the newer: to the right and down, in shares of the picture. None where there is no spot, where not all of it is in both, or a picture can't be read. The older one was taken `apart_us` before.
pub fn asks(
    [older, newer]: [&[u8]; 2],
    aside: [f32; 2],
    points: &[bool],
    wide: usize,
    apart_us: u64,
) -> Option<Ask> {
    let (share, at) = window(points, wide, aside)?;
    let there = [at[0] + aside[0], at[1] + aside[1]];
    let was = Picture::of(older)?.enlarged(there, share, SHOWN)?;
    let now = Picture::of(newer)?.enlarged(at, share, SHOWN)?;
    let words = format!(
        "Two pictures of the same place, the older one first. The one you last wrote down was taken {}, the one you see now {}.",
        ago(apart_us),
        ago(0)
    );
    Some(Ask {
        messages: vec![
            json!({"role": "system", "content": PROMPT.trim()}),
            json!({"role": "user", "content": with_pictures(&words, &[&jpeg_url(&was), &jpeg_url(&now)])}),
        ],
        what: "what is at one spot",
        // One line; the longest that was right had some sixty.
        most: Some(A_WORD),
        ..Ask::default()
    })
}

/// How much of the picture is shown, and from where on, from the left and from the top: about the middle of the spot, all of it within both pictures.
fn window(points: &[bool], wide: usize, aside: [f32; 2]) -> Option<(f32, [f32; 2])> {
    let high = points.len().checked_div(wide).filter(|high| *high > 0)?;
    let of = |along: fn(usize, usize) -> usize, size: usize| {
        let all = (0..points.len()).filter(|at| points[*at]);
        let (first, last) = all
            .map(|at| along(at, wide))
            .fold((usize::MAX, 0), |(first, last), at| {
                (first.min(at), last.max(at))
            });
        let part = |at: usize| at as f32 / size as f32;
        (first <= last).then(|| (part(first), part(last + 1)))
    };
    let edges = [
        of(|at, wide| at % wide, wide)?,
        of(|at, wide| at / wide, high)?,
    ];
    let share = (edges.iter()).fold(SHARE, |share, (from, to)| share.max(to - from));
    let mut at = [0.0; 2];
    for ((at, (from, to)), aside) in at.iter_mut().zip(edges).zip(aside) {
        // From where to where it may begin, so that it ends within the newer picture and within the older one.
        let (least, most) = ((-aside).max(0.0), (1.0 - share).min(1.0 - share - aside));
        if least > most {
            return None;
        }
        *at = ((from + to - share) / 2.0).clamp(least, most);
        // Pushed aside so far that a part of the spot is out of it, it shows half a thing.
        if from < *at - 0.01 || to > *at + share + 0.01 {
            return None;
        }
    }
    Some((share, at))
}

/// What the answer says is different: nothing at all, one thing, or several. None where it says none of that, and nothing is known of the spot then.
/// Three right answers in a hundred had left out the label the page asks for, so a last line that begins as one of them does is one.
pub fn read(answer: &str) -> Option<Vec<Different>> {
    let lines = || {
        let lines = answer.lines().map(str::trim);
        lines.filter(|line| !line.is_empty() && !line.starts_with("```"))
    };
    let labelled = lines().filter_map(crate::record::labelled);
    let line = labelled
        .filter(|(label, _)| label == "spot")
        .map(|(_, rest)| rest)
        .next_back()
        .or_else(|| lines().next_back())?;
    let (mut all, mut is_nothing) = (Vec::<Different>::new(), false);
    for part in line.split(';') {
        let part = part.trim_matches(|c: char| c.is_whitespace() || c == '"' || c == '*');
        let (word, what) = part.split_once(',').unwrap_or((part, ""));
        let what = what.trim_matches(|c: char| c.is_whitespace() || c == '"');
        let how = match word
            .trim_end_matches('.')
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "new" => How::New,
            "gone" => How::Gone,
            "changed" | "moved" => How::Changed,
            "somebody" => How::Somebody,
            "nothing" => {
                is_nothing = true;
                continue;
            }
            "" => continue,
            // More words of the one before.
            _ => {
                let before = all.last_mut()?;
                before.what = format!("{}; {part}", before.what);
                continue;
            }
        };
        all.push(Different {
            how,
            what: what.to_owned(),
        });
    }
    (is_nothing || !all.is_empty()).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::both::tests::office;

    const HIGH: usize = 96;
    const WIDE: usize = 128;

    /// A spot from the left and the top, so wide and so high, in points of the room's memory.
    fn spot(left: usize, top: usize, wide: usize, high: usize) -> Vec<bool> {
        let within = |at: usize| {
            (left..left + wide).contains(&(at % WIDE)) && (top..top + high).contains(&(at / WIDE))
        };
        (0..HIGH * WIDE).map(within).collect()
    }

    fn near(is: [f32; 2], right: [f32; 2]) -> bool {
        is.iter()
            .zip(right)
            .all(|(is, right)| (is - right).abs() < 0.001)
    }

    #[test]
    fn it_shows_the_spot_and_what_lies_about_it() {
        let (share, at) = window(&spot(60, 44, 8, 8), WIDE, [0.0; 2]).unwrap();
        assert!(near(at, [0.3, 0.3]) && near([share; 2], [SHARE; 2]));
        // In a corner it goes no further than the picture does.
        let (_, at) = window(&spot(120, 88, 8, 8), WIDE, [0.0; 2]).unwrap();
        assert!(near(at, [0.6, 0.6]), "{at:?}");
        // A large one is shown whole.
        let (share, at) = window(&spot(0, 0, 96, 24), WIDE, [0.0; 2]).unwrap();
        assert!(near(at, [0.0, 0.0]) && near([share; 2], [0.75; 2]));
        assert!(window(&spot(0, 0, 0, 0), WIDE, [0.0; 2]).is_none());
        assert!(window(&[], WIDE, [0.0; 2]).is_none());
    }

    /// The head has turned since: the older picture has the spot elsewhere, and both show the same part of the room.
    #[test]
    fn both_show_the_same_part_of_the_room() {
        let points = spot(88, 40, 12, 12);
        let (_, at) = window(&points, WIDE, [0.1, 0.0]).unwrap();
        assert!(near(at, [0.5, 0.279_167]), "{at:?}");
        // The older one doesn't have all of it.
        assert!(window(&spot(116, 40, 12, 12), WIDE, [0.2, 0.0]).is_none());

        // `office` seen 32 points of 320 further right: what is at x in it was at x + 32 before.
        let (older, newer) = (office((0, 0), false, None), office((32, 0), false, None));
        let cut = |jpeg: &[u8], at| {
            let cut = Picture::of(jpeg).unwrap().enlarged(at, SHARE, SHOWN);
            Picture::of(&cut.unwrap()).unwrap()
        };
        let (was, now) = (cut(&older, [0.5, 0.25]), cut(&newer, [0.4, 0.25]));
        let beside = cut(&older, [0.4, 0.25]);
        let apart = |one: &Picture, other: &Picture| {
            let all = one.points.iter().zip(&other.points);
            let far: u64 = all.map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
            far / one.points.len() as u64
        };
        assert_eq!((was.wide, was.high), (320, 240));
        assert!(apart(&was, &now) <= 5, "{}", apart(&was, &now));
        assert!(apart(&beside, &now) > 15, "{}", apart(&beside, &now));
    }

    #[test]
    fn it_asks_with_the_page_and_two_pictures() {
        let (older, newer) = (office((0, 0), false, None), office((0, 0), true, None));
        let points = spot(56, 44, 12, 16);
        let ask = asks([&older, &newer], [0.0; 2], &points, WIDE, 22_000_000).unwrap();
        assert_eq!(ask.messages[0]["content"], PROMPT.trim());
        let content = ask.messages[1]["content"].as_array().unwrap();
        assert_eq!(content.len(), 3);
        assert!(content[0]["text"].as_str().unwrap().contains("22 s ago"));
        assert_ne!(content[1], content[2], "the cup is in one of them");
        assert!(asks([b"none", &newer], [0.0; 2], &points, WIDE, 0).is_none());
    }

    /// Answers as they came, print 4721.
    #[test]
    fn it_reads_what_our_model_writes() {
        let says = |answer: &str| {
            let all = read(answer)?.into_iter();
            Some(all.map(|one| (one.how, one.what)).collect::<Vec<_>>())
        };
        let one = |how, what: &str| (how, what.to_owned());
        assert_eq!(
            says("spot: \"new, a yellow mug on the desk\""),
            Some(vec![one(How::New, "a yellow mug on the desk")])
        );
        let both = [
            one(How::Gone, "red box on the table"),
            one(How::Somebody, "a man, his hand is now closed"),
        ];
        let said = "gone, red box on the table; somebody, a man, his hand is now closed";
        assert_eq!(says(&format!("spot: {said}")), Some(both.to_vec()));
        assert_eq!(says(said), Some(both.to_vec()), "without its label");
        let quoted = "spot: \"changed, the screen, it is on\"; somebody, their hand is raised";
        assert_eq!(says(quoted).unwrap().len(), 2);
        assert_eq!(
            says("spot: changed, the box; it is open now"),
            Some(vec![one(How::Changed, "the box; it is open now")])
        );
        assert_eq!(says("spot: nothing\n\n"), Some(Vec::new()));
        assert_eq!(says("nothing"), Some(Vec::new()));
        let them = Some(vec![one(How::Somebody, "they lean back")]);
        assert_eq!(says("spot: nothing; somebody, they lean back"), them);
        let explained = "spot: new, a cup\n\n### Explanation\nThe first image shows none.";
        assert_eq!(says(explained), Some(vec![one(How::New, "a cup")]));
        assert_eq!(
            says("Thinking Process:\nThe user wants me to compare"),
            None
        );
        assert_eq!(says(""), None);
    }
}
