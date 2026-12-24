//! A sentence with a pause in it, cut in two lines (#12464, 24 Dec 08:09).
//! The next line begins with the last 1.5 s of the first part's sound
//! ([`super::KEPT_SAMPLES`]: more of it held the words back 1 to 2.5 s), so a
//! longer first part's opening words were in no question the lamp answered.
//! They come back on their own, mostly before the next line ends: the mind is
//! asked with them first, and told which line they were.

/// `first`'s words and then `next`'s, said once where both heard the same
/// sound: `next` began with the end of it. Its first word may be a piece of
/// one, cut where the 1.5 s begins: then the two after it must agree.
pub(super) fn joined(first: &str, next: &str) -> String {
    let (before, after): (Vec<&str>, Vec<&str>) = (
        first.split_whitespace().collect(),
        next.split_whitespace().collect(),
    );
    let (ended, began) = (plain(&before), plain(&after));
    let same = |skip: usize, least: usize| {
        let most = ended.len().min(began.len().saturating_sub(skip));
        (least..=most)
            .rev()
            .find(|n| ended[ended.len() - n..] == began[skip..skip + n])
            .map(|n| skip + n)
    };
    let twice = same(0, 1).or_else(|| same(1, 2)).unwrap_or(0);
    [&before[..], &after[twice..]].concat().join(" ")
}

/// Each word as it is compared: its letters and digits, lower case.
fn plain(words: &[&str]) -> Vec<String> {
    words
        .iter()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::joined;

    #[test]
    fn the_first_parts_words_come_first_and_are_said_once() {
        for (first, next, whole) in [
            // The last 1.5 s heard twice.
            (
                "I got the job at the bakery",
                "at the bakery, and I start on Monday.",
                "I got the job at the bakery and I start on Monday.",
            ),
            // A word cut where the carried sound begins.
            (
                "remind me about the washing",
                "bout the washing at six",
                "remind me about the washing at six",
            ),
            // Nothing of it heard again, or another word for it.
            (
                "what's the weather",
                "in Hanoi tomorrow",
                "what's the weather in Hanoi tomorrow",
            ),
            // One word alike after another is no sign of a cut word.
            ("call the", "in the morning", "call the in the morning"),
            ("tell me a joke.", "Tell me a joke", "tell me a joke."),
            ("", "hello there", "hello there"),
            ("hello there", "", "hello there"),
        ] {
            assert_eq!(joined(first, next), whole);
        }
    }
}
