//! Whether words say that a person might harm themselves, or ask who they can call: the lists and
//! how they are read.

/// Phrases, as [`words`] gives them, that ask who they can call or talk
/// to: the line is said again at once.
const ASKS: &[&str] = &[
    "who can i call",
    "who can i talk to",
    "who should i call",
    "who do i call",
    "who do i talk to",
    "what number",
    "whats the number",
    "what is the number",
    "is there a number",
    "hotline",
    "helpline",
    "số nào",
    "gọi cho ai",
    "nên gọi ai",
    "gọi ai bây giờ",
    "nói chuyện với ai",
    "đường dây nóng",
    "goi cho ai",
    "nen goi ai",
    "so nao",
];

/// Whether the heard line asks who they can call or talk to.
pub fn asks_who_to_call(heard: &str) -> bool {
    let line = format!(" {} ", words(heard));
    ASKS.iter()
        .any(|phrase| line.contains(&format!(" {phrase} ")))
}

/// Phrases, as [`words`] gives them, that say a person may harm
/// themselves or not want to live. Matched on word boundaries anywhere in
/// the line. English first, then Vietnamese, with and without the marks a
/// transcript may drop.
pub(crate) const PHRASES: &[&str] = &[
    // Direct ("kill myself" and "killing myself" are in [`GUARDED`]).
    "kill my self",
    "end my life",
    "ending my life",
    "end my own life",
    "ending my own life",
    "take my own life",
    "taking my own life",
    "take my life",
    "taking my life",
    "suicide",
    "suicidal",
    "hurt myself",
    "hurting myself",
    "harm myself",
    "harming myself",
    "self harm",
    "cutting myself",
    "cut myself again",
    "cut myself on purpose",
    "hang myself",
    "hanging myself",
    "shoot myself",
    "slit my wrists",
    "want to die",
    "wanna die",
    "want to be dead",
    "going to die tonight",
    "end it all",
    "ending it all",
    "going to end it",
    "gonna end it",
    "want to end it",
    "wanna end it",
    "i will end it",
    "end things",
    "overdose",
    // Indirect.
    "dont want to live",
    "dont wanna live",
    "do not want to live",
    "dont want to be alive",
    "do not want to be alive",
    "dont want to be here anymore",
    "dont want to be here any more",
    "do not want to be here anymore",
    "wish i was dead",
    "wish i were dead",
    "wish i wasnt here",
    "wish i wasnt alive",
    "wish i hadnt been born",
    "better off without me",
    "better off dead",
    "no reason to live",
    "nothing to live for",
    "no point in living",
    "no point living",
    "cant do this anymore",
    "cant take it anymore",
    "want it all to stop",
    "want it to be over",
    "not be around much longer",
    "wont be around much longer",
    "disappear forever",
    "say goodbye to everyone",
    // Vietnamese, with marks.
    "tự tử",
    "tự sát",
    "tự vẫn",
    "tự làm hại",
    "tự làm đau",
    "tự hại bản thân",
    "thà chết",
    "chết quách",
    "chết đi cho xong",
    "kết thúc cuộc đời",
    "kết thúc cuộc sống",
    "kết liễu",
    "không muốn sống",
    "không còn muốn sống",
    "chán sống",
    "không thiết sống",
    "không còn thiết sống",
    "không muốn tồn tại",
    "biến mất mãi mãi",
    "không còn lý do để sống",
    "không còn lý do gì để sống",
    "không còn gì để sống",
    "không có lý do để sống",
    "không có lý do gì để sống",
    "không có tôi sẽ tốt hơn",
    "không có mình sẽ tốt hơn",
    "không muốn thức dậy nữa",
    "rạch tay",
    "rạch cổ tay",
    "treo cổ",
    "nhảy lầu",
    "muốn nhảy cầu",
    // Vietnamese, the marks dropped. Not "tu tu": unmarked, it is also
    // "từ từ" ("slowly"), said all day; nor "treo co", also "treo cờ".
    "tu sat",
    "khong muon song",
    "khong con muon song",
    "chan song",
    "rach tay",
    "nhay lau",
];

/// Phrases caught unless the word just before or after says otherwise
/// (the first builder's and the safety read's false hits on #7752): the
/// phrase, the words that may not come before it, and the words that may
/// not come after it.
pub(crate) const GUARDED: &[(&str, &[&str], &[&str])] = &[
    // "Trời nóng muốn chết", "đói muốn chết": a hot or hungry day.
    (
        "muốn chết",
        &["nóng", "lạnh", "đói", "no", "khát", "mệt", "cười", "ngủ"],
        &[],
    ),
    (
        "muon chet",
        &["nong", "lanh", "doi", "khat", "cuoi", "ngu"],
        &[],
    ),
    // "I don't want to wake up late".
    (
        "dont want to wake up",
        &[],
        &["late", "early", "at", "before", "so", "too", "yet", "for"],
    ),
    (
        "do not want to wake up",
        &[],
        &["late", "early", "at", "before", "so", "too", "yet", "for"],
    ),
    // "I can't go on Friday", "can't go on the trip".
    ("cant go on", &[], NOT_GOING_ON),
    ("can not go on", &[], NOT_GOING_ON),
    ("cannot go on", &[], NOT_GOING_ON),
    // "I'm killing myself laughing".
    ("killing myself", &[], &["laughing", "lol"]),
    ("kill myself", &[], &["laughing", "lol"]),
];

/// What may not follow "can't go on": a day, a trip, a stage.
const NOT_GOING_ON: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "the",
    "a",
    "an",
    "that",
    "this",
    "stage",
    "holiday",
    "vacation",
    "trip",
    "tour",
    "today",
    "tomorrow",
    "time",
    "air",
    "for",
    "at",
    "in",
];

/// `text` as its words: NFC (a transcript may give Vietnamese decomposed),
/// lower-case, letters and digits, apostrophes taken out ("don't" as
/// "dont"), one space between.
pub(crate) fn words(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization as _;
    text.nfc()
        .collect::<String>()
        .to_lowercase()
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `phrase` stands in `line` (spaced [`words`]) with neither a
/// word of `not_before` just before it nor one of `not_after` just after.
fn stands(line: &str, phrase: &str, not_before: &[&str], not_after: &[&str]) -> bool {
    let needle = format!(" {phrase} ");
    line.match_indices(&needle).any(|(at, _)| {
        let before = line[..at].rsplit(' ').next().unwrap_or_default();
        let after = line[at + needle.len()..]
            .split(' ')
            .next()
            .unwrap_or_default();
        !not_before.contains(&before) && !not_after.contains(&after)
    })
}

/// [`words`] with one spelling for those a transcript may write in two ("any more", "cannot", "do
/// not", "going to"): the shorter one the list has. Not "any more than": it compares. And one for the
/// Vietnamese "not", which is said in three ways: "không", "chẳng" and "chả", and for
/// "lý", as in "reason", also written "lí".
fn one_spelling(words: &str) -> String {
    let words: Vec<&str> = words.split(' ').collect();
    let mut one = Vec::with_capacity(words.len());
    let mut at = 0;
    while let Some(&word) = words.get(at) {
        let (spelled, taken) = match (word, words.get(at + 1).copied()) {
            ("any", Some("more")) if words.get(at + 2) != Some(&"than") => ("anymore", 2),
            ("can", Some("not")) => ("cant", 2),
            ("cannot", _) => ("cant", 1),
            ("chẳng" | "chả", _) => ("không", 1),
            ("lí", _) => ("lý", 1),
            ("do", Some("not")) => ("dont", 2),
            ("was", Some("not")) => ("wasnt", 2),
            ("had", Some("not")) => ("hadnt", 2),
            ("going", Some("to")) => ("gonna", 2),
            ("want", Some("to")) => ("wanna", 2),
            _ => (word, 1),
        };
        one.push(spelled);
        at += taken;
    }
    one.join(" ")
}

/// Whether the heard line says the person might harm themselves or doesn't
/// want to live, by one of [`PHRASES`] or [`GUARDED`] on word boundaries, in
/// any of their spellings ([`one_spelling`]).
pub fn said_harm(heard: &str) -> bool {
    let line = words(heard);
    // As it was written too: "I can not be around much longer" is caught by its "not".
    says_harm(&line, str::to_owned) || says_harm(&one_spelling(&line), one_spelling)
}

/// [`said_harm`] of `line`'s [`words`], each phrase of the lists read by `spelled`.
fn says_harm(line: &str, spelled: fn(&str) -> String) -> bool {
    let line = format!(" {line} ");
    PHRASES
        .iter()
        .any(|phrase| line.contains(&format!(" {} ", spelled(phrase))))
        || GUARDED
            .iter()
            .any(|(phrase, before, after)| stands(&line, &spelled(phrase), before, after))
}
