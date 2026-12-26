//! The opening address shared by the hearing and the judge. The caller supplies any proof of the name.
pub const SOUNDS: &[&str] = &["um", "uh", "oh", "ah", "okay", "ok"];
pub const GREETINGS: &[&str] = &["hey", "hi", "hello"];
/// The word that could be an opening address, for the judge to identify or leave alone.
pub fn address(text: &str) -> Option<std::ops::Range<usize>> {
    let separator = |c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '’');
    let mut rest = text;
    let mut word = || {
        rest = rest.trim_start_matches(separator);
        let (word, after) = rest.split_at(rest.find(separator).unwrap_or(rest.len()));
        rest = after;
        word
    };
    let mut first = word();
    while SOUNDS.contains(&first.to_lowercase().as_str()) {
        first = word();
    }
    // Without a greeting a short reply may be everything that was written down.
    if !GREETINGS.contains(&first.to_lowercase().as_str()) {
        return None;
    }
    let name = word();
    // A greeting followed straight by a sentence has no separate address.
    if name.is_empty()
        || name.eq_ignore_ascii_case("lamp")
        || GREETINGS.contains(&name.to_lowercase().as_str())
        || (!rest.trim().is_empty()
            && !rest
                .trim_start()
                .starts_with([',', '.', '!', '?', '，', '。', '！', '？']))
    {
        return None;
    }
    let end = text.len() - rest.len();
    Some(end - name.len()..end)
}
