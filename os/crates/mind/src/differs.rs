//! What in the words the lamp's microphone heard differs from what the lamp was saying, by the longest run of words they share.
//! It is a comparison of two texts and no judgment: whose word it is, the model says.

use std::ops::Range;

/// A word as it is compared, small, and where it stands in its text.
struct Word {
    small: String,
    from: usize,
    to: usize,
}

fn words(text: &str) -> Vec<Word> {
    let in_a_word = |letter: char| letter.is_alphanumeric() || matches!(letter, '\'' | '’');
    let mut found = Vec::new();
    let mut from = None;
    let ends = std::iter::once((text.len(), ' '));
    for (at, letter) in text.char_indices().chain(ends) {
        match (from, in_a_word(letter)) {
            (None, true) => from = Some(at),
            (Some(began), false) => {
                from = None;
                let small = text[began..at].to_lowercase().replace('’', "'");
                let small = small.trim_matches('\'').to_owned();
                if !small.is_empty() {
                    found.push(Word {
                        small,
                        from: began,
                        to: at,
                    });
                }
            }
            _ => {}
        }
    }
    found
}

/// (What it said there, what was heard, as it was written), in order, and only where something was heard. One shared word alone
/// between two that differ shows nothing, as most sentences have a "the": it belongs to what differs.
fn differs<'a>(saying: &str, heard: &'a str) -> Vec<(String, &'a str)> {
    let mut joined: Vec<(String, Range<usize>)> = Vec::new();
    for (mut said, mut at) in apart(saying, heard) {
        let shared = joined
            .last()
            .map(|(_, last)| words(&heard[last.end..at.start]));
        if let Some(shared) = shared.filter(|shared| shared.len() < 2)
            && let Some((before, last)) = joined.pop()
        {
            let all = std::iter::once(before)
                .chain(shared.into_iter().map(|word| word.small))
                .chain([said]);
            said = all
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            at.start = last.start;
        }
        joined.push((said, at));
    }
    joined
        .into_iter()
        .map(|(said, at)| (said, &heard[at]))
        .collect()
}

/// (What it said there, where in the text what was heard stands), by the longest run of words the two share.
fn apart(saying: &str, heard: &str) -> Vec<(String, Range<usize>)> {
    let (said, was) = (words(saying), words(heard));
    let mut most = vec![vec![0_usize; was.len() + 1]; said.len() + 1];
    for i in (0..said.len()).rev() {
        for j in (0..was.len()).rev() {
            most[i][j] = if said[i].small == was[j].small {
                most[i + 1][j + 1] + 1
            } else {
                most[i + 1][j].max(most[i][j + 1])
            };
        }
    }
    let mut there = Vec::new();
    let (mut i, mut j) = (0, 0);
    // Where the two began to differ.
    let (mut mine, mut theirs) = (0, 0);
    loop {
        let over = i == said.len() && j == was.len();
        let same = !over && i < said.len() && j < was.len() && said[i].small == was[j].small;
        if (over || same) && theirs < j {
            let mine: Vec<&str> = said[mine..i].iter().map(|word| &*word.small).collect();
            let to = was[j - 1].to;
            let marks =
                heard[to..].len() - heard[to..].trim_start_matches(['.', ',', '!', '?']).len();
            there.push((mine.join(" "), was[theirs].from..to + marks));
        }
        if over {
            return there;
        }
        if same {
            (i, j) = (i + 1, j + 1);
            (mine, theirs) = (i, j);
        } else if j == was.len() || i < said.len() && most[i + 1][j] >= most[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
}

/// What isn't the lamp's own, as it was written. None if nothing is.
pub fn remark(saying: &str, heard: &str) -> Option<String> {
    let theirs: Vec<&str> = (differs(saying, heard).iter())
        .map(|(_, was)| *was)
        .collect();
    (!theirs.is_empty()).then(|| theirs.join(" … "))
}

/// The same as a sentence for the model.
pub fn told(saying: &str, heard: &str) -> String {
    let parts: Vec<String> = (differs(saying, heard).iter())
        .map(|(said, was)| match said.as_str() {
            "" => format!("\"{was}\", where you said nothing else"),
            said => format!("\"{was}\" where you said \"{said}\""),
        })
        .collect();
    if parts.is_empty() {
        return "Nothing in it differs from your words.".to_owned();
    }
    format!("What differs: {}.", parts.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_differs_is_told_with_what_the_lamp_said_there() {
        for (saying, heard, is) in [
            (
                "the dough has to rest for an hour",
                "The dough has to rest for. Stop.",
                "What differs: \"Stop.\" where you said \"an hour\".",
            ),
            (
                "and then the little fox",
                "Then the little stop fox",
                "What differs: \"stop\", where you said nothing else.",
            ),
            (
                "at the top of the mast, where",
                "At the stop of the mast, wait",
                "What differs: \"stop\" where you said \"top\"; \"wait\" where you said \"where\".",
            ),
            (
                "it’s the little fox",
                "It's the little",
                "Nothing in it differs from your words.",
            ),
            (
                "He waited",
                "Stop it.",
                "What differs: \"Stop it.\" where you said \"he waited\".",
            ),
        ] {
            assert_eq!(told(saying, heard), is);
        }
    }

    #[test]
    fn a_remark_is_what_is_not_its_own() {
        let saying = "Bread needs salt, water and";
        for (heard, is) in [
            (
                "Bread needs. Max, stop that. Water and",
                Some("Max, stop that."),
            ),
            ("Bread needs. Stop! Water, wait", Some("Stop! Water, wait")),
            ("Bread stop salt, water wait", Some("stop … wait")),
            ("Needs salt, water", None),
            ("", None),
        ] {
            assert_eq!(remark(saying, heard).as_deref(), is, "{heard}");
        }
    }
}
