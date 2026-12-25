//! Words that plainly ask for a light scene or a light show, and plain
//! questions about the lamp itself, each with the skill's function or the act it means:
//! `skill_named` reads them to tell an ask from a skill's name.

/// Light scenes' function.
pub const SCENE: &str = "light_scene";
/// The light show, an act of `pai-act`'s library (`os/acts/acts/light_show.py`).
pub const SHOW: &str = "light_show";
/// The lamp's help skill's function (faq's `tool`): the name `use_skill`
/// gives it, as it gives light-scenes' as `light_scene`.
pub const HELP: &str = "lamp_help";

/// The asks, as words in a row, and the skill's function each calls: the
/// scenes' names before "light" (light-scenes' `one_of`, and "relaxing" as
/// its SKILL.md says it) and a light show, no skill's
/// to take though it is an act now.
// ponytail: two asks named here, not read from the skill or the act; a
// declared list of asks when a third needs one.
pub(crate) const ASKS: &[(&[&str], &str)] = &[
    (&["reading", "light"], SCENE),
    (&["focus", "light"], SCENE),
    (&["relax", "light"], SCENE),
    (&["relaxing", "light"], SCENE),
    (&["movie", "light"], SCENE),
    (&["night", "light"], SCENE),
    (&["light", "show"], SHOW),
    (&["party", "lights"], SHOW),
];

/// The plain questions about the lamp itself, each whole, and the help
/// skill each calls: who made it, where it is sold, what it costs (faq's
/// `about`, and its SKILL.md's "who made you?", "where can I buy you?").
/// Only [`AROUND`] words may stand beside one, and no request: "do you know
/// who made you" or "who made you sad" is the model's.
// ponytail: questions named here, not read from the skill, as [`ASKS`].
pub(crate) const QUESTIONS: &[(&[&str], &str)] = &[
    (&["who", "made", "you"], HELP),
    (&["who", "makes", "you"], HELP),
    (&["who", "built", "you"], HELP),
    (&["who", "created", "you"], HELP),
    (&["what", "company", "made", "you"], HELP),
    (&["which", "company", "made", "you"], HELP),
    (&["where", "can", "i", "buy", "you"], HELP),
    (&["where", "can", "i", "get", "you"], HELP),
    (&["where", "do", "i", "buy", "you"], HELP),
    (&["where", "can", "i", "buy", "one"], HELP),
    (
        &["where", "can", "i", "buy", "a", "lamp", "like", "you"],
        HELP,
    ),
    (&["how", "much", "do", "you", "cost"], HELP),
    (&["how", "much", "are", "you"], HELP),
    (&["what", "do", "you", "cost"], HELP),
    (&["what", "is", "your", "price"], HELP),
    (&["what's", "your", "price"], HELP),
    (&["whats", "your", "price"], HELP),
    // The same in Vietnamese: "ra" whole, since "ai làm bạn …" is "who
    // makes you …" (sad, a friend); a longer question before its start.
    (&["ai", "làm", "ra", "bạn"], HELP),
    (&["ai", "tạo", "ra", "bạn"], HELP),
    (&["ai", "đã", "làm", "ra", "bạn"], HELP),
    (&["ai", "đã", "tạo", "ra", "bạn"], HELP),
    (&["ai", "sản", "xuất", "ra", "bạn"], HELP),
    (&["công", "ty", "nào", "làm", "ra", "bạn"], HELP),
    (&["công", "ty", "nào", "tạo", "ra", "bạn"], HELP),
    (&["công", "ty", "nào", "sản", "xuất", "ra", "bạn"], HELP),
    (&["hãng", "nào", "làm", "ra", "bạn"], HELP),
    (&["mua", "bạn", "ở", "đâu"], HELP),
    (&["có", "thể", "mua", "bạn", "ở", "đâu"], HELP),
    (&["tôi", "có", "thể", "mua", "bạn", "ở", "đâu"], HELP),
    (&["mình", "có", "thể", "mua", "bạn", "ở", "đâu"], HELP),
    (&["tôi", "mua", "bạn", "ở", "đâu"], HELP),
    (&["mình", "mua", "bạn", "ở", "đâu"], HELP),
    (&["bạn", "giá", "bao", "nhiêu", "tiền"], HELP),
    (&["bạn", "giá", "bao", "nhiêu"], HELP),
    (&["bạn", "bao", "nhiêu", "tiền"], HELP),
    (&["giá", "của", "bạn", "là", "bao", "nhiêu"], HELP),
    (&["giá", "bạn", "bao", "nhiêu"], HELP),
];

/// Words the line may hold anywhere: a greeting, the lamp's name, a
/// "please", a "thanks", an article. Any word not here, in a request
/// ([`REQUESTS`]) or in the ask ("off", "don't", "no", "what", "later", a
/// story) leaves the line to the model: a missed force only means the model
/// answers as without the switch, while a wrong one changes the light nobody
/// asked to change.
pub(crate) const AROUND: &[&[&str]] = &[
    &["hey"],
    &["hi"],
    &["hello"],
    &["ok"],
    &["okay"],
    &["lamp"],
    &["so"],
    &["oh"],
    &["wait"],
    &["please"],
    &["now"],
    &["thanks"],
    &["thank", "you"],
    &["a"],
    &["an"],
    &["the"],
    &["my"],
    &["some"],
];

/// The request constructions, whole, and only before the ask: "can you",
/// "give me", "turn on", "show me", "do", "I'd like", "I want". "I", "like",
/// "you" and "do" alone are not one, so a preference ("I like movie light")
/// or a question ("do you like movie light?", "would you like a light
/// show?") is the model's.
pub(crate) const REQUESTS: &[&[&str]] = &[
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
    &["give", "me"],
    &["give", "us"],
    &["show", "me"],
    &["show", "us"],
    &["set"],
    &["put", "on"],
    &["turn", "on"],
    &["switch", "on"],
    &["do"],
    &["start"],
    &["play"],
    &["make", "it"],
    &["let's"],
    &["lets"],
    &["i'd", "like"],
    &["id", "like"],
    &["i", "would", "like"],
    &["i", "want"],
    &["i", "need"],
];

/// How many words of `words` from `at` the first of `phrases` takes, if one.
pub(crate) fn phrase_at(words: &[String], at: usize, phrases: &[&[&str]]) -> Option<usize> {
    phrases
        .iter()
        .find(|phrase| {
            phrase
                .iter()
                .enumerate()
                .all(|(next, word)| words.get(at + next).is_some_and(|said| said == word))
        })
        .map(|phrase| phrase.len())
}
