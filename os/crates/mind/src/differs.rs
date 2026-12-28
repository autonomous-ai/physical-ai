//! What in the words the lamp's microphone heard differs from what the lamp was saying, by the longest run of words they share.
//! It is a comparison of two texts and no judgment: whose word it is, the model says.

/// The words of a text as they are compared: small, without what stands around them.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace('’', "'")
        .split(|letter: char| !letter.is_alphanumeric() && letter != '\'')
        .map(|word| word.trim_matches('\'').to_owned())
        .filter(|word| !word.is_empty())
        .collect()
}

/// (What it said there, what was heard), in order, and only where something was heard.
fn differs(saying: &str, heard: &str) -> Vec<(String, String)> {
    let (said, was) = (words(saying), words(heard));
    let mut most = vec![vec![0_usize; was.len() + 1]; said.len() + 1];
    for i in (0..said.len()).rev() {
        for j in (0..was.len()).rev() {
            most[i][j] = if said[i] == was[j] {
                most[i + 1][j + 1] + 1
            } else {
                most[i + 1][j].max(most[i][j + 1])
            };
        }
    }
    let mut there = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut mine, mut theirs) = (Vec::new(), Vec::new());
    while i < said.len() || j < was.len() {
        if i < said.len() && j < was.len() && said[i] == was[j] {
            if !theirs.is_empty() {
                there.push((mine.join(" "), theirs.join(" ")));
            }
            (mine, theirs) = (Vec::new(), Vec::new());
            (i, j) = (i + 1, j + 1);
        } else if j == was.len() || i < said.len() && most[i + 1][j] >= most[i][j + 1] {
            mine.push(said[i].as_str());
            i += 1;
        } else {
            theirs.push(was[j].as_str());
            j += 1;
        }
    }
    if !theirs.is_empty() {
        there.push((mine.join(" "), theirs.join(" ")));
    }
    there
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
                "What differs: \"stop\" where you said \"an hour\".",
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
                "What differs: \"stop it\" where you said \"he waited\".",
            ),
        ] {
            assert_eq!(told(saying, heard), is);
        }
    }
}
