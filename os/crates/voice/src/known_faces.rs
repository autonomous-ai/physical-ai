//! Faces the lamp was asked to remember (`docs/eyes.md`, "Who is there").
//!
//! The eyes keep the prints of the people who asked, and nobody else's. The
//! voice gives the model two functions that ask the eyes to remember or
//! forget the face in front of the lamp, and reads which of those people is
//! at the lamp from what the eyes last answered to this process's ask of
//! them (`crate::eyes_known`, waits on the bus's `eyes/known`, #10152),
//! so that a skill's note and what a person says can carry their name. With the required-face walk on, the separate v2
//! observation carries the stable identity and an optional display name. Its
//! original kernel-clock acquisition expiry is never renewed by a read.
//! V2 forget runs on the existing tool worker, with two bounded calls on the
//! bus (500 ms each, `crate::eyes_bus`) and the request's live scope fence,
//! read before each call and after its answer. No new worker is installed.

use pai_gemini::{Tool, ToolCall};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Whether the voice service is given eyes: set (any value) while the unit
/// names them. Their socket, which it named, is no longer used: the eyes
/// are asked on the voice's bus ([`crate::eyes_bus::from_environment`],
/// #10152).
pub const ENVIRONMENT: &str = "PAI_EYES_WHO_SOCKET";
/// The provider worker's flag for the eyes' address: the bus root they are
/// asked on.
pub const FLAG: &str = "--who-bus";
/// The flag a worker of an older voice was given for the eyes' socket:
/// taken once and ignored, with the eyes' flags that follow it (the names
/// checked, the speaker's remembering, the photo's yes), so that worker
/// starts without the eyes rather than being refused (`tools::take`).
pub const OLD_FLAG: &str = "--who-socket";
pub const REMEMBER: &str = "remember_my_face";
pub const FORGET: &str = "forget_my_face";
/// Where the coordinator reads whether a name is checked before it is
/// kept (#829's names, the first builder at 13:24 on 16 October). `checked`
/// only.
pub const NAMES_ENVIRONMENT: &str = "PAI_NAMES";
/// The provider worker's flag for it, right after [`FLAG`] and its bus root.
pub const NAMES_FLAG: &str = "--names-checked";

/// Read nowhere now, nor are the three beside it: a face is no longer
/// renamed or kept by the voice. Kept while `process.rs` passes them on.
pub const RENAME_YES_ENVIRONMENT: &str = "PAI_NAMES_RENAME_YES";

/// A name given while nobody is known goes to the face
/// (`remember::needs_face`; lamp-74ff, #7331). `on` only; off unless set.
pub const NAME_LEARN_FIX_ENVIRONMENT: &str = "PAI_NAME_LEARN_FIX";

/// Whether [`NAME_LEARN_FIX_ENVIRONMENT`] is exactly `on`.
pub fn name_learn_fix_on() -> bool {
    pai_env::var(NAME_LEARN_FIX_ENVIRONMENT).ok().as_deref() == Some("on")
}

/// Live face saves still require confirmation.
pub fn face_no_ask_on() -> bool {
    false
}

/// Read nowhere now ([`RENAME_YES_ENVIRONMENT`]).
pub const FACE_SAVE_KNOWN_ONLY_ENVIRONMENT: &str = "PAI_FACE_SAVE_KNOWN_ONLY";

/// Read nowhere now ([`RENAME_YES_ENVIRONMENT`]).
pub const FACE_QUESTION_NOT_ASK_ENVIRONMENT: &str = "PAI_FACE_QUESTION_NOT_ASK";

/// The exchanges before the turn in hand that a name may have been said
/// in, to be kept once the lamp has said it back and the person agreed
/// ([`agreed_to`]).
pub const SAID_EXCHANGES: usize = 2;

/// What a name is kept from (`PAI_NAMES=checked`): the person's words of
/// the turn in hand, and of the exchanges before it, oldest first, each
/// with what the lamp said back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub this: String,
    pub before: Vec<(String, String)>,
}

impl Said {
    /// Only the turn in hand.
    pub fn now(this: &str) -> Self {
        Self {
            this: this.to_owned(),
            before: Vec::new(),
        }
    }
}

/// What agrees to what the lamp said back, a word or words in a row:
/// "Yes.", "That's right.", "Of course.", "Go ahead.", "Uh-huh.", and the
/// Vietnamese "Vâng.", "Dạ.", "Đúng rồi." (the reviewer on #1057).
const AGREE: &[&[&str]] = &[
    &["yes"],
    &["yeah"],
    &["yep"],
    &["yup"],
    &["correct"],
    &["right"],
    &["exactly"],
    &["sure"],
    &["ok"],
    &["okay"],
    &["absolutely"],
    &["definitely"],
    &["certainly"],
    &["of", "course"],
    &["please", "do"],
    &["go", "ahead"],
    &["uh", "huh"],
    &["mm", "hmm"],
    &["that's", "it"],
    &["vâng"],
    &["dạ"],
    &["ừ"],
    &["có"],
    &["được"],
    &["đúng", "rồi"],
];
/// Words that take a turn's agreement back, anywhere in it: "No, it's…",
/// "Yeah, no, it's Kim.", "Of course not.", "Dạ không." (Ten and the
/// reviewer on #1208: a correction mostly comes right after the yes word).
const DISAGREE: &[&str] = &[
    "no", "nope", "not", "wrong", "don't", "dont", "isn't", "isnt", "nah", "không", "chưa", "sai",
];
/// Yeses that hold a word that would take one back: "Sure, no problem!",
/// "Yes, I don't mind.", "Sure, why not?". Its words take nothing back.
const AGREE_WITH_A_NO: &[&[&str]] = &[
    &["no", "problem"],
    &["no", "worries"],
    &["why", "not"],
    &["don't", "mind"],
    &["dont", "mind"],
    &["do", "not", "mind"],
];

pub(crate) fn lower_words(text: &str) -> Vec<String> {
    text.replace('\u{2019}', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether the turn agrees to what the lamp said back: something that
/// agrees ([`AGREE`]), and nothing anywhere in it that takes it back
/// ([`DISAGREE`]) but in a yes that holds one ([`AGREE_WITH_A_NO`]).
/// Refusing a yes costs a turn; keeping a wrong name does not fail safe.
fn agrees(said: &str) -> bool {
    let words = lower_words(said);
    let pleasantry = pleasantries(&words);
    let agreeing = (0..words.len())
        .any(|at| pleasantry[at] || AGREE.iter().any(|phrase| phrase_at(&words, at, phrase)));
    agreeing && !takes_back(&words, &pleasantry)
}

/// Whether `phrase` is said in `words` from `at`.
fn phrase_at(words: &[String], at: usize, phrase: &[&str]) -> bool {
    phrase
        .iter()
        .enumerate()
        .all(|(next, word)| words.get(at + next).is_some_and(|said| said == word))
}

/// Which of `words` are in a yes that holds a no word ([`AGREE_WITH_A_NO`]:
/// "No problem", "why not").
fn pleasantries(words: &[String]) -> Vec<bool> {
    let mut pleasantry = vec![false; words.len()];
    for at in 0..words.len() {
        if let Some(phrase) = AGREE_WITH_A_NO
            .iter()
            .find(|phrase| phrase_at(words, at, phrase))
        {
            pleasantry[at..at + phrase.len()].fill(true);
        }
    }
    pleasantry
}

/// Whether a [`DISAGREE`] word stands in `words` outside a pleasantry
/// (`pleasantry`, [`pleasantries`]): the half of [`agrees`] that takes a
/// yes back.
fn takes_back(words: &[String], pleasantry: &[bool]) -> bool {
    words
        .iter()
        .zip(pleasantry)
        .any(|(word, kept)| !kept && DISAGREE.contains(&word.as_str()))
}

/// How many letters the person said a name has: "three letters", "it's 4
/// letters". The last count said, if any.
fn letters_counted(said: &str) -> Option<usize> {
    const NUMBERS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    let words = lower_words(said);
    words
        .windows(2)
        .rev()
        .filter(|pair| pair[1] == "letters" || pair[1] == "letter")
        .find_map(|pair| {
            NUMBERS
                .iter()
                .position(|number| *number == pair[0])
                .map(|at| at + 1)
                .or_else(|| pair[0].parse().ok())
        })
}

/// Words that may stand beside a yes to the lamp's read-back without
/// changing it: "Yes, please.", "Sure, that's fine.", "Yeah, call me
/// Kesh.", "Vâng ạ.".
const BESIDE_A_YES: &[&str] = &[
    "please", "call", "me", "that's", "that", "is", "it", "it's", "fine", "good", "great",
    "perfect", "i", "i'd", "my", "name", "thanks", "thank", "you", "lamp", "do", "go", "for",
    "like", "would", "be", "ạ", "gọi", "tôi", "là", "tên",
];

/// Whether `turn` is a plain yes to the lamp's saying `name` back: an
/// agreeing turn ([`agrees`]) holding nothing but yeses, the name itself and
/// words that stand beside a yes ([`BESIDE_A_YES`]). Anything else, a
/// correction with no "no" in it among them ("Yes, but it's Kess.", "Sure,
/// why not Kess?", "Yes, K, E, S, S.") or "Có lẽ." ("maybe"), is asked
/// about again (the reviewer on #1208): that costs a turn, and a misheard
/// name put in place costs the right one. So is a yes said as a question:
/// "Yes?", "Right?", and "Dạ?", which in Vietnamese is "sorry, what?".
fn plain_yes(name: &str, turn: &str) -> bool {
    plain_yes_beside(name, turn, &[])
}

/// The save's own ask, said with the yes to the read-back at setup: "Yes.
/// That's right. Please remember my face." (lamp-52e6 on stable 10226, 5
/// Nov, R1 and the walk's face step: the yes went past [`BESIDE_A_YES`],
/// so the face was never kept and the walk ended with the name only).
/// Only for the first save at setup ([`said_back_and_agreed`]); a rename's
/// yes and a held forget's keep [`plain_yes`].
const BESIDE_THE_SAVE: &[&str] = &[
    "remember", "face", "save", "keep", "and", "now", "go", "ahead", "can", "you",
];

/// Which of `words` are a yes's own ([`AGREE`], [`AGREE_WITH_A_NO`]).
fn agreeing_words(words: &[String]) -> Vec<bool> {
    let phrase_at = |at: usize, phrase: &[&str]| {
        phrase
            .iter()
            .enumerate()
            .all(|(next, word)| words.get(at + next).is_some_and(|said| said == word))
    };
    let mut covered = vec![false; words.len()];
    for at in 0..words.len() {
        for phrase in AGREE.iter().chain(AGREE_WITH_A_NO) {
            if phrase_at(at, phrase) {
                covered[at..at + phrase.len()].fill(true);
            }
        }
    }
    covered
}

/// [`plain_yes`], with `beside` also standing beside the yes.
fn plain_yes_beside(name: &str, turn: &str, beside: &[&str]) -> bool {
    if turn.trim_end().ends_with('?') {
        return false;
    }
    let words = lower_words(turn);
    let name = folded_words(name);
    let covered = agreeing_words(&words);
    agrees(turn)
        && words.iter().zip(&covered).all(|(word, covered)| {
            *covered
                || BESIDE_A_YES.contains(&word.as_str())
                || beside.contains(&word.as_str())
                || name.contains(&folded_words(word).concat())
        })
}

/// Whether the lamp said `name` back in the exchange just before the turn
/// in hand, and the person said a plain yes to it now ([`plain_yes`]):
/// what `replace` needs, and a name kept from an earlier exchange.
pub(crate) fn agreed_to(name: &str, said: &Said) -> bool {
    plain_yes(name, &said.this)
        && said
            .before
            .last()
            .is_some_and(|(_, lamp)| said_by_them(name, lamp))
}

/// Whether `a` and `b` differ by exactly one letter changed, added or
/// taken out.
pub(crate) fn one_letter_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    match long.len() - short.len() {
        0 => {
            short
                .iter()
                .zip(long.iter())
                .filter(|(x, y)| x != y)
                .count()
                == 1
        }
        1 => (0..long.len()).any(|skip| {
            long.iter()
                .enumerate()
                .filter(|(at, _)| *at != skip)
                .map(|(_, c)| c)
                .eq(short.iter())
        }),
        _ => false,
    }
}

/// Whether, in the exchanges `said` holds, the person said `name`, the lamp
/// then said it back, and the person's next line was a plain yes to it
/// ([`plain_yes`]): the next exchange's own line, or the turn in hand if
/// the read-back was the last. What the first save at setup needs
/// (#5140), so the usual walk, "Marie, right?" "Yes." and then the face's
/// question and its yes, keeps the name in one call. A correction after
/// the read-back ("No, it's Loren.") is no yes to it. `replace` keeps
/// [`agreed_to`], the read-back in the lamp's last answer only. The yes may
/// carry the save's own ask ([`BESIDE_THE_SAVE`]), as people say it.
fn said_back_and_agreed(name: &str, said: &Said) -> bool {
    said.before.iter().enumerate().any(|(at, (_, lamp))| {
        let next = said
            .before
            .get(at + 1)
            .map_or(said.this.as_str(), |(person, _)| person.as_str());
        said.before[..=at]
            .iter()
            .any(|(person, _)| said_by_them(name, person))
            && said_back(name, lamp)
            && plain_yes_beside(name, next, BESIDE_THE_SAVE)
    })
}

/// What becomes of the first setup save refused only for the read-back's
/// yes, held by the voice for the person's next turn
/// (`second_provider::HeldSave`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldSaveVerdict {
    /// The lamp said the name back and this turn is a plain yes to it
    /// ([`said_back_and_agreed`]): the voice runs the save itself.
    Runs,
    /// The lamp's last answer did not say it back: nothing to answer yet.
    Waits,
    /// The person answered the read-back with anything but a yes (a
    /// correction, a spelling, another name, a no): dropped.
    Drops,
}

/// [`HeldSaveVerdict`] for the save held under `name`, on the turn `said`
/// holds (lamp-52e6, 5 Nov, #5391's check: after "Walter. Have I got that
/// right?" and "Yes, that's my name." the model made no call, and no face
/// was kept).
pub(crate) fn held_save_verdict(name: &str, said: &Said) -> HeldSaveVerdict {
    // The held call keeps the model's raw name; it is judged as the word
    // its letters make, as `run_switched` judges it: "J-A-N-E" read back
    // as "Jane" and said yes to runs (Fifth's P2 on #5580).
    let joined = letters_as_word(name);
    let name = joined.as_deref().unwrap_or(name);
    if said_back_and_agreed(name, said) {
        return HeldSaveVerdict::Runs;
    }
    match said.before.last() {
        Some((_, lamp)) if said_back(name, lamp) => HeldSaveVerdict::Drops,
        // The face question with the name folded in is no read-back (El's
        // #5159 rule): its yes answers the face, so the hold goes.
        Some((_, lamp)) if said_by_them(name, lamp) => HeldSaveVerdict::Drops,
        _ if gives_a_name(&said.this) || spelled_name(&said.this).is_some() => {
            HeldSaveVerdict::Drops
        }
        _ => HeldSaveVerdict::Waits,
    }
}

/// Whether the turn in hand is a plain yes to `name` said back in the
/// lamp's last answer, that exchange alone.
pub(crate) fn yes_to_the_read_back(name: &str, said: &Said) -> bool {
    let Some(last) = said.before.last() else {
        return false;
    };
    let joined = letters_as_word(name);
    let name = joined.as_deref().unwrap_or(name);
    let last = Said {
        this: said.this.clone(),
        before: vec![last.clone()],
    };
    said_back_and_agreed(name, &last)
}

/// What asks leave to remember, just before "remember": "May I …", "Do
/// you want me to …".
const ASKS_LEAVE: &[&[&str]] = &[
    &["may", "i"],
    &["can", "i"],
    &["could", "i"],
    &["shall", "i"],
    &["should", "i"],
    &["do", "you", "want", "me", "to"],
    &["would", "you", "like", "me", "to"],
    &["is", "it", "okay", "if", "i"],
    &["is", "it", "ok", "if", "i"],
];

/// Words that turn a face question round, or make it a choice, so a yes
/// to it keeps nothing: "Would you rather I didn't remember your face?",
/// "Shall I not …?", "Should I remember your name or your face?", "…
/// without your face?" (Fourteen's HOLDs on #5720).
const TURNS_IT_ROUND: &[&str] = &[
    "not", "never", "forget", "rather", "unless", "instead", "or", "without", "skip", "no",
];

/// The same in Vietnamese anywhere in the line ("Đừng nhớ …", "quên",
/// "hay"/"hoặc" for a choice).
const TURNS_IT_ROUND_VI: &[&str] = &[
    "\u{111}\u{1eeb}ng",
    "qu\u{ea}n",
    "ch\u{1eb3}ng",
    "hay",
    "ho\u{1eb7}c",
];

/// Whether the lamp's line is setup's face question ("May I remember your
/// face, so I know you next time?"), with or without the name in it: it
/// asks leave to remember their face, the face right after "remember"
/// ("your face", "the face"), and nothing in it turns that round
/// (Fourteen's HOLDs on #5720: a yes to "Would you rather I didn't
/// remember your face?" or "May I remember just your name, without your
/// face?" kept the face). In Vietnamese ("Mình nhớ khuôn mặt bạn được
/// không?") it is the "nhớ" right before "khuôn mặt", and the "không"
/// that asks is after it; a "không" or "chưa" before it ("Mình nhớ tên
/// thôi, không nhớ khuôn mặt nhé?") turns it round.
pub(crate) fn asks_for_the_face(lamp: &str) -> bool {
    let words = lower_words(lamp);
    if !lamp.contains('?') {
        return false;
    }
    if let Some(at) = words
        .windows(3)
        .position(|three| three == ["nh\u{1edb}", "khu\u{f4}n", "m\u{1eb7}t"])
    {
        return !words
            .iter()
            .any(|word| TURNS_IT_ROUND_VI.contains(&word.as_str()))
            && !words[..at]
                .iter()
                .any(|word| ["kh\u{f4}ng", "ch\u{1b0}a"].contains(&word.as_str()));
    }
    let turned = words
        .iter()
        .any(|word| TURNS_IT_ROUND.contains(&word.as_str()) || word.ends_with("n't"));
    !turned
        && words.iter().enumerate().any(|(at, word)| {
            word == "remember"
                && matches!(
                    words.get(at + 1..at + 3),
                    Some([whose, face]) if (whose == "your" || whose == "the") && face == "face"
                )
                && ASKS_LEAVE
                    .iter()
                    .any(|leave| at >= leave.len() && words[at - leave.len()..at] == leave[..])
        })
}

/// Whether the turn's own words ask for their face to be kept: "Yes.
/// That's right. Please remember my face."
fn asks_to_keep_the_face(turn: &str) -> bool {
    let words = lower_words(turn);
    words.iter().any(|word| word == "face")
        && words
            .iter()
            .any(|word| ["remember", "keep", "save"].contains(&word.as_str()))
}

/// Whether the turn in hand agrees to their face kept under `name`, which
/// a setup face save the voice runs with no model call needs (the first
/// builder's HOLD on #5700: setup's skill asks "May I remember your face,
/// so I know you next time?" only after a clear yes to the name, and keeps
/// the face only after a clear yes to that). Either a plain yes to the face
/// question in the lamp's last answer, with the name said back and agreed
/// to before it, or a plain yes to the name said back whose own words ask
/// for the face ("Yes. That's right. Please remember my face."). A yes to
/// the name alone is no yes to the face.
pub(crate) fn face_agreed(name: &str, said: &Said) -> bool {
    let joined = letters_as_word(name);
    let name = joined.as_deref().unwrap_or(name);
    if yes_to_the_read_back(name, said) {
        return asks_to_keep_the_face(&said.this);
    }
    let Some(((asked_after, lamp), earlier)) = said.before.split_last() else {
        return false;
    };
    let agreed = Said {
        this: asked_after.clone(),
        before: earlier.to_vec(),
    };
    asks_for_the_face(lamp)
        && said_back_and_agreed(name, &agreed)
        && plain_yes_beside(name, &said.this, BESIDE_THE_SAVE)
}

/// The name a setup face save runs under with no save called
/// ([`face_agreed`]): the latest name the person gave
/// (`remember::named::name_in`) that the turn in hand agrees to keeping
/// their face under.
pub(crate) fn face_agreed_name(said: &Said) -> Option<String> {
    said.before.iter().rev().find_map(|(person, _)| {
        let name = crate::remember::named::name_in(person)?;
        let name = name.trim();
        (!name.is_empty() && face_agreed(name, said)).then(|| name.to_owned())
    })
}

/// Whether the lamp's line `lamp` says `name` back as a question of its
/// own: a line that also asks about their face ("Nice to meet you, Marie!
/// May I remember your face?") is not one, since its yes may answer only
/// the face (El's P3 on #5159).
pub(crate) fn said_back(name: &str, lamp: &str) -> bool {
    let words = lower_words(lamp);
    said_by_them(name, lamp)
        && !words.iter().any(|word| word == "face" || word == "faces")
        && !words
            .windows(2)
            .any(|two| two == ["khu\u{f4}n", "m\u{1eb7}t"])
}

/// The provider worker's argument for the names switch.
pub fn names_arguments(value: Option<&str>) -> Vec<String> {
    if value == Some("checked") {
        vec![NAMES_FLAG.to_owned()]
    } else {
        Vec::new()
    }
}

/// Whether `name` is in what the person said (`said`): each of its words
/// among theirs, or its letters spelled one by one ("J-I-M", "J I M"). A
/// name the model made up from words heard in another language is not
/// (lamp-4ace, 16 October at 12:11: "No, my name is …" was heard as
/// Spanish words and kept as a name nobody said).
///
/// A word with an apostrophe is kept whole, so that "It's cold" spells no
/// "S", and a spelled run must be the name's word itself, not hold it ("I'm
/// a teacher" spells no "Ma"; the reviewer on #1057). Accents count for
/// nothing ("Jose" is "José", and "J O S E" spells it), written as one
/// letter or as a letter and its mark ("Đức" either way), and "double N" is
/// two of them ("A, double N" spells "Ann"), but "double U" is W.
pub fn said_by_them(name: &str, said: &str) -> bool {
    let (name, theirs) = (folded_words(name), folded_words(said));
    let spelled = spelled_runs(&theirs);
    !name.is_empty()
        && (spelled_whole(&name, &spelled)
            || name
                .iter()
                .all(|word| theirs.contains(word) || spelled.iter().any(|letters| letters == word)))
}

/// Whether each of `name`'s words is spelled letter by letter in `said`
/// ("L I N H."), not only said ("Linh."): what `apart` needs (both
/// reviewers' P2 on #2269: a name said again can be misheard again, as
/// exactly the near name).
pub fn spelled_by_them(name: &str, said: &str) -> bool {
    let name = folded_words(name);
    let spelled = spelled_runs(&folded_words(said));
    !name.is_empty()
        && (spelled_whole(&name, &spelled)
            || name
                .iter()
                .all(|word| spelled.iter().any(|letters| letters == word)))
}

/// The name the person spelled letter by letter in `said`, as they spelled
/// it: each run of two letters or more capitalised, the runs joined by a
/// space ("L O R E N." is "Loren"). None when nothing is spelled, or the
/// letters disagree with a count they gave ("four letters", five spelled).
/// What a name not heard is kept as at setup (#5140 row 6).
fn spelled_name(said: &str) -> Option<String> {
    let runs: Vec<String> = spelled_runs(&folded_words(said))
        .into_iter()
        .filter(|letters| letters.chars().count() >= 2)
        .collect();
    let letters: usize = runs.iter().map(|run| run.chars().count()).sum();
    if runs.is_empty() || letters_counted(said).is_some_and(|counted| counted != letters) {
        return None;
    }
    let capitalised = runs.iter().map(|run| {
        let mut chars = run.chars();
        chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect::<String>())
            .unwrap_or_default()
    });
    Some(capitalised.collect::<Vec<_>>().join(" "))
}

/// A name written as its letters ("J-A-N-E", "J A N E", "j.a.n.e."), as
/// the word they make ([`spelled_name`]): "Jane". None for a name that is
/// not only letters, or of fewer than three, which may be initials ("A J",
/// "T.J."). Nobody calls a person by the spelling of their name: on
/// lamp-3e83 a spelled name came back as "Jane or J-A-N-E?" (#5564).
pub(crate) fn letters_as_word(name: &str) -> Option<String> {
    letters_as_word_of(name, 3)
}

/// [`letters_as_word`] of `least` letters or more: two once the lamp asked
/// for a spelling (`PAI_NAME_LEARN_FIX`, #7331: "A l" is "Al" then, never
/// initials).
fn letters_as_word_of(name: &str, least: usize) -> Option<String> {
    let words = folded_words(name);
    let only_letters = !words.is_empty()
        && words
            .iter()
            .all(|word| word.chars().count() == 1 || word == "double");
    let letters: usize = spelled_runs(&words)
        .iter()
        .map(|run| run.chars().count())
        .sum();
    (only_letters && letters >= least)
        .then(|| spelled_name(name))
        .flatten()
}

/// Whether a name of more than one word is spelled as one run of letters
/// ("M A R Y A N N" for "Mary Ann"), with no pause between its words
/// (Reviewer-lead's P3 on #2275: such a person was asked to spell on every
/// try).
fn spelled_whole(name: &[String], spelled: &[String]) -> bool {
    name.len() > 1 && spelled.iter().any(|letters| *letters == name.concat())
}

/// The runs of single letters in `theirs`, each put together as a word
/// ([`said_by_them`]'s rules).
fn spelled_runs(theirs: &[String]) -> Vec<String> {
    let mut spelled: Vec<String> = Vec::new();
    let mut run = String::new();
    let mut doubled = false;
    for word in theirs {
        if word == "double" {
            doubled = true;
            continue;
        }
        if doubled && word == "u" {
            run.push('w');
        } else if word.chars().count() == 1 {
            run.push_str(word);
            if doubled {
                run.push_str(word);
            }
        } else if !run.is_empty() {
            spelled.push(std::mem::take(&mut run));
        }
        doubled = false;
    }
    if !run.is_empty() {
        spelled.push(run);
    }
    // One letter said again and again ("It's Q. Q. Q.") is that letter,
    // not a name spelled.
    spelled.retain(|letters| {
        let mut chars = letters.chars();
        let first = chars.next();
        letters.chars().count() < 2 || chars.any(|c| Some(c) != first)
    });
    spelled
}

/// The words of `text` as a name is matched: lowercase, without accents,
/// written as one letter or as a letter and its mark, a word with an
/// apostrophe kept whole and ’ read as '.
pub(crate) fn folded_words(text: &str) -> Vec<String> {
    text.replace('\u{2019}', "'")
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase().chars().map(plain).collect())
        .collect()
}

/// Lower-case letters with their accents, by the letter without: the Latin
/// ones and Vietnamese's.
const ACCENTED: &[(&str, char)] = &[
    ("àáâãäåāăąảạằắẳẵặầấẩẫậ", 'a'),
    ("çćč", 'c'),
    ("ďđ", 'd'),
    ("èéêëēėęěẻẽẹềếểễệ", 'e'),
    ("ìíîïīįỉĩị", 'i'),
    ("ľłĺ", 'l'),
    ("ñńň", 'n'),
    ("òóôõöøōőơỏọồốổỗộờớởỡợ", 'o'),
    ("ŕř", 'r'),
    ("śšşș", 's'),
    ("ťţț", 't'),
    ("ùúûüūůűưủũụừứửữự", 'u'),
    ("ýÿỳỷỹỵ", 'y'),
    ("źżž", 'z'),
];

/// `c` without its accent, when it has one ([`ACCENTED`]).
fn plain(c: char) -> char {
    ACCENTED
        .iter()
        .find(|(letters, _)| letters.contains(c))
        .map_or(c, |(_, plain)| *plain)
}

/// Capitalised words the service writes that are no one's name: "I'm OK.",
/// "I'm American.", "Call me Monday." (the reviewer on #1057).
const NOT_A_NAME: &[&str] = &[
    "i",
    "ok",
    "okay",
    "sorry",
    "fine",
    "good",
    "great",
    "here",
    "back",
    "done",
    "ready",
    "home",
    "lamp",
    "lamb",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    // Not April, June or August: those are names too.
    "january",
    "february",
    "march",
    "july",
    "september",
    "october",
    "november",
    "december",
    "tomorrow",
    "today",
    "tonight",
    "american",
    "english",
    "british",
    "canadian",
    "australian",
    "vietnamese",
    "chinese",
    "japanese",
    "korean",
    "thai",
    "indian",
    "french",
    "german",
    "spanish",
    "italian",
    "mexican",
    "russian",
    "dutch",
    "swedish",
    "filipino",
    "indonesian",
    "brazilian",
    "portuguese",
];

/// Words that, just before "my name", make it a question about the name
/// and not the name given ("Do you know what my name is?"). Only these:
/// "Remember, my name is Jim." and "You know my name is Jim." give it (the
/// reviewer on #1057).
const ASKING: &[&str] = &["what", "what's", "whats"];

/// Question words that open a request and not a question about the name:
/// "Can you call me Jim?", "Could you remember that my name is Jim?".
const ASKING_FOR: &[&str] = &["can", "could", "will", "would"];

/// Words a question opens with: a sentence that opens with one and ends
/// with "?" asks, and gives no name.
const QUESTION: &[&str] = &[
    "do", "does", "did", "can", "could", "will", "would", "is", "are", "what", "who", "how", "why",
    "when", "where",
];

/// What the person says just before their name, as a line's last words:
/// the name still to come, in English and Vietnamese ("tên tôi là", "tôi
/// tên là", "gọi tôi là", with "mình" or "em" for "tôi"; the reviewer's P3
/// on #2355). Not "I'm" or "I am" alone: "Yes, I am." ends a line.
const OPENS_A_NAME: &[&[&str]] = &[
    &["my", "name", "is"],
    &["my", "name's"],
    &["call", "me"],
    &["i'm", "called"],
    &["i", "am", "called"],
    &["the", "name", "is"],
    &["the", "name's"],
    &["tên", "tôi", "là"],
    &["tôi", "tên", "là"],
    &["gọi", "tôi", "là"],
    &["tên", "mình", "là"],
    &["mình", "tên", "là"],
    &["gọi", "mình", "là"],
    &["tên", "em", "là"],
    &["em", "tên", "là"],
    &["gọi", "em", "là"],
];

/// Said while a name is found: "My name is, um,", "Tên tôi là, ờ,".
const FILLERS: &[&str] = &["um", "uh", "er", "erm", "ah", "eh", "hmm", "ờ", "ừm"];

/// Words that, just before an opening, mean no name follows: "Don't call
/// me.", "Never call me."
const NO_NAME_AFTER: &[&str] = &["don't", "dont", "never", "not"];

/// Words a line opens with that make "call me" a request to call them,
/// whose "?" speech to text often drops: "Can you call me", "Please call
/// me" (the reviewer's P3 on #2355). "You can call me" still opens a name.
const CALL_ME_ASKS: &[&str] = &["can", "could", "will", "would", "please"];

/// Words before what a line says: a greeting and the lamp's name, skipped
/// to find the word it opens with ("Hey Lamp, can you call me").
const BEFORE_A_LINE: &[&str] = &["hey", "hi", "hello", "ok", "okay", "lamp", "so"];

/// Whether what the person said ends opening their name, the name still to
/// come: "Hey Lamp, my name is", "You can call me, um,". A line the
/// turn-end model ends there is cut before the name: on lamp-4ace "my name
/// is" and 400 ms of quiet was `model_complete` (0.933), and the name came
/// as the next line (#2135, the first builder on #1722 at 01:58). Never a
/// question ("Do you know what my name is?", "Can you call me?"), one asking
/// what it is ("Tell me what my name is."), "Don't call me.", or a line that
/// opens with "can", "could" or "please" before "call me" ("Can you call
/// me", a call asked for with its "?" lost).
pub fn opens_a_name(said: &str) -> bool {
    let said = said.replace('\u{2019}', "'");
    if said.trim_end().ends_with('?') {
        return false;
    }
    let mut words: Vec<String> = said
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    while words
        .last()
        .is_some_and(|word| FILLERS.contains(&word.as_str()))
    {
        words.pop();
    }
    // The word the last sentence opens with, past a greeting and the name.
    let last_sentence = said
        .split(['.', '!', '?'])
        .rfind(|sentence| sentence.chars().any(char::is_alphanumeric))
        .unwrap_or_default()
        .to_lowercase();
    let opens_with = last_sentence
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .find(|word| !word.is_empty() && !BEFORE_A_LINE.contains(word))
        .unwrap_or_default()
        .to_owned();
    OPENS_A_NAME.iter().any(|opening| {
        if *opening == ["call", "me"] && CALL_ME_ASKS.contains(&opens_with.as_str()) {
            return false;
        }
        let Some(at) = words.len().checked_sub(opening.len()) else {
            return false;
        };
        let before = at.checked_sub(1).map(|before| words[before].as_str());
        words[at..]
            .iter()
            .zip(opening.iter())
            .all(|(word, open)| word == open)
            && !before
                .is_some_and(|before| ASKING.contains(&before) || NO_NAME_AFTER.contains(&before))
    })
}

/// Whether what the person said gives their name: "my name is Jim", "my
/// name's Jim", "call me Jim", "I am called Jim", "I'm Jim" or "I am Jim",
/// with the name as the service writes one, capitalised and not a word that
/// is no one's name. Not after "what", and not in a question (the reviewer
/// on #1057: "Do you know what my name is, Lamp?"), except one asking the
/// lamp to call them so or to remember it ("Could you call me Jim?", "Do you
/// remember my name is Jim?").
pub fn gives_a_name(said: &str) -> bool {
    let said = said.replace('\u{2019}', "'");
    let words: Vec<String> = said
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    // Their own name, not someone else's: "his name", "your name" are not
    // (Ten on #1224).
    let speaks_of_my_name = words
        .windows(2)
        .any(|pair| pair[0] == "my" && (pair[1] == "name" || pair[1] == "name's"));
    said.split_inclusive(['.', '!', '?'])
        .any(|sentence| gives_a_name_in(sentence, speaks_of_my_name))
}

/// One sentence of [`gives_a_name`]; `speaks_of_my_name`: the request
/// speaks of their own name somewhere, so that "It's Jim." gives one ("Will
/// you remember my name? It's Jim.", the reviewer on #1057), and "What's
/// his name? It's Bob." none.
fn gives_a_name_in(sentence: &str, speaks_of_my_name: bool) -> bool {
    let words: Vec<&str> = sentence
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .collect();
    let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    if sentence.trim_end().ends_with('?')
        && lower.first().is_some_and(|first| {
            QUESTION.contains(&first.as_str()) && !ASKING_FOR.contains(&first.as_str())
        })
        && !lower.iter().any(|word| word == "remember")
    {
        return false;
    }
    let at = |i: usize| lower.get(i).map(String::as_str);
    let named = |i: usize| {
        words.get(i).is_some_and(|word| {
            word.chars().next().is_some_and(char::is_uppercase)
                && !NOT_A_NAME.contains(&word.to_lowercase().as_str())
        })
    };
    let asked = |i: usize| {
        i.checked_sub(1)
            .and_then(at)
            .is_some_and(|before| ASKING.contains(&before))
    };
    // The name first: "Jim's my name.", "Jim is my name.", never a
    // question word or a pointing one ("What's my name?", "That is my
    // name.").
    let name_first = |i: usize| {
        let word = lower[i].trim_end_matches("'s");
        let pointing = ["that", "this", "it", "here", "there", "which"].contains(&word);
        // Someone else's words: "He said Jim is my name." (the reviewer on
        // #1224).
        let reported = i
            .checked_sub(1)
            .and_then(at)
            .is_some_and(|before| ["said", "says", "told", "tells", "tell"].contains(&before));
        !pointing
            && !reported
            && !QUESTION.contains(&word)
            && !NOT_A_NAME.contains(&word)
            && match (at(i + 1), at(i + 2), at(i + 3)) {
                (Some("my"), Some("name"), _) => lower[i].ends_with("'s") && named(i),
                (Some("is"), Some("my"), Some("name")) => named(i),
                _ => false,
            }
    };
    (0..lower.len()).any(|i| match (at(i), at(i + 1), at(i + 2)) {
        (Some("my"), Some("name"), Some("is")) => !asked(i) && named(i + 3),
        (Some("my"), Some("name's"), _) => !asked(i) && named(i + 2),
        (Some("call"), Some("me"), _) => named(i + 2),
        (Some("i"), Some("am"), Some("called")) => named(i + 3),
        (Some("i'm"), _, _) => named(i + 1),
        (Some("i"), Some("am"), _) => named(i + 2),
        // An introduction of themselves: "This is Jim speaking.", "Hi Lamp,
        // this is Jim here.", or in a request that says "my name". A bare
        // "Lamp, this is Jim." at a desk mostly introduces a friend, and the
        // eyes would file the friend's name on the one face they see (the
        // reviewer on #1224).
        (Some("this"), Some("is"), _) => {
            named(i + 2) && (matches!(at(i + 3), Some("speaking" | "here")) || speaks_of_my_name)
        }
        (Some("it's"), _, _) => speaks_of_my_name && named(i + 1),
        (Some("it"), Some("is"), _) => speaks_of_my_name && named(i + 2),
        _ => name_first(i),
    })
}

/// What asks the lamp to remember the speaker's own face or who they are.
/// Only their own: "remember her face" and "remember my friend" are not.
const ASKS_TO_REMEMBER: &[&[&str]] = &[
    &["remember", "my", "face"],
    &["remember", "my", "name"],
    &["remember", "me"],
    &["remember", "who", "i", "am"],
    &["remember", "what", "i", "look", "like"],
    &["learn", "my", "face"],
    &["save", "my", "face"],
];

/// Words anywhere in a line that make it no plain ask to remember them: a
/// refusal or a wish not to be kept ("I'd rather you didn't remember me",
/// "Please never remember me", "You cannot remember my face"), any word
/// ending in "n't" ("I don't want you to remember my face"), and the same
/// words written without the apostrophe ("You cant remember me"). With one,
/// the model is asked as before (reviewer-three's and the reviewer-lead's
/// P2s on #3298).
const NOT_A_PLAIN_ASK: &[&str] = &[
    "no", "not", "never", "nope", "rather", "stop", "without", "nobody", "neither", "nor",
    "cannot", "dont", "cant", "wont", "didnt", "doesnt", "shouldnt", "wouldnt", "couldnt", "isnt",
    "arent", "wasnt", "mustnt",
];

/// What may stand before the ask at a sentence's start, past a greeting and
/// the lamp's name ([`BEFORE_A_LINE`]): "please", and "can you", "could
/// you", "would you" or "will you", in that order, each at most once.
const ASKING_OPENERS: &[&str] = &["can", "could", "would", "will"];

/// Whether what the person said is a plain ask that the lamp remember their
/// own face or who they are ([`ASKS_TO_REMEMBER`]), at a sentence's start:
/// "Lamp, remember my face", "Can you remember me?", "Please save my face".
/// Never with a refusal anywhere in the line ([`NOT_A_PLAIN_ASK`]); never
/// the phrase further in, so reported speech ("She said remember my face"),
/// a question of what the lamp knows ("Do you remember me?") and "Help me
/// remember my name tag" are not; and never a bare question ("Remember
/// me?"), which asks whether the lamp knows them (the reviewer-lead's P2 on
/// #3298). English only: [`gives_a_name`], which a forced call needs beside
/// it, has no Vietnamese forms.
pub fn asks_to_remember(said: &str) -> bool {
    let refused = lower_words(said)
        .iter()
        .any(|word| NOT_A_PLAIN_ASK.contains(&word.as_str()) || word.ends_with("n't"));
    let said = said.replace('\u{2019}', "'");
    !refused
        && said.split_inclusive(['.', '!', '?', ';']).any(|sentence| {
            let words = lower_words(sentence);
            let mut at = 0;
            while words
                .get(at)
                .is_some_and(|word| BEFORE_A_LINE.contains(&word.as_str()))
            {
                at += 1;
            }
            if words.get(at).is_some_and(|word| word == "please") {
                at += 1;
            }
            let asking = words
                .get(at)
                .is_some_and(|word| ASKING_OPENERS.contains(&word.as_str()))
                && words.get(at + 1).is_some_and(|word| word == "you");
            if asking {
                at += 2;
                if words.get(at).is_some_and(|word| word == "please") {
                    at += 1;
                }
            }
            let a_question = sentence.trim_end().ends_with('?') && !asking;
            !a_question
                && ASKS_TO_REMEMBER.iter().any(|phrase| {
                    words.len() >= at + phrase.len()
                        && words[at..at + phrase.len()]
                            .iter()
                            .zip(phrase.iter())
                            .all(|(word, asked)| word == asked)
                })
        })
}

/// Where the voice reads whether the eyes mark a name kept by a hold, not
/// a match, set by the eyes with their own `PAI_FACE_STICKY=on` (#7933).
pub const FACE_STICKY_ENVIRONMENT: &str = "PAI_FACE_STICKY";

/// Read nowhere now ([`RENAME_YES_ENVIRONMENT`]).
pub const RENAME_ASKED_ENVIRONMENT: &str = "PAI_NAMES_RENAME_ASKED";

/// Remembering looks for up to four seconds.
pub const DEADLINE: Duration = Duration::from_secs(6);
/// The known answer and its face count while they are this fresh: twice the
/// eyes' check, which renews both while the person is there
/// ([`pai_msgs::known::FRESH`], #7146).
pub(crate) const FRESH: Duration = pai_msgs::known::FRESH;
const MOST_NAME_BYTES: usize = 120;

/// A server-acknowledged v2 erasure, retained beside the model's answer.
/// This never supplies identity from a name, visible face or model field.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedForget {
    pub person: pai_msgs::required_face::PersonId,
    pub before: pai_msgs::required_face::Authority,
    pub after: pai_msgs::required_face::Authority,
}

impl VerifiedForget {
    pub(crate) fn valid(&self) -> bool {
        self.before.privacy_epoch == self.after.privacy_epoch
            && self.before.reset_generation.checked_add(1) == Some(self.after.reset_generation)
    }
}

/// A face forgotten while old face records the eyes couldn't read are kept
/// apart (#1586): what the person is told, plainly.
pub const FORGOTTEN_SOME_KEPT_APART: &str = "Forgotten. Tell them so, and that a few old face records you could not read are kept apart: if those ever come back, their face is forgotten in them too, and a factory reset clears them.";

/// A fresh observation of the eyes' answer, with expiry anchored to the age
/// the eyes gave (`crate::eyes_known`). This identifies a visible face, not
/// the speaker, and never extends session ownership. Reading is a copy of
/// what this process last heard: nothing waits on the eyes.
#[derive(Clone, Debug)]
pub struct FaceObservation {
    name: String,
    /// The memory id the eyes give beside the name (#2176), with
    /// `PAI_MEMORY_STABLE_ID=on` on their side; `None` with the name alone.
    id: Option<String>,
    required: Option<pai_msgs::required_face::KnownObservation>,
    valid_until: Instant,
}

impl FaceObservation {
    /// The one known under `known` ([`known_of`]), while fresh; with the
    /// required-face walk on, the v2 record alone ([`Self::read_required`]).
    pub fn read(known: &Path) -> Option<Self> {
        if crate::onboarding::walk_v2::on() {
            return Self::read_required(known);
        }
        Self::of_named(crate::eyes_known::now(known).named.as_ref())
    }

    /// [`Self::read`], or while the eyes hold the one known unsure and
    /// name nobody, the one held (#5738): the second voice's face cache
    /// alone ([`crate::memory_scope::Naming::read`]).
    pub fn read_or_unsure(known: &Path) -> Option<Self> {
        if crate::onboarding::walk_v2::on() {
            return Self::read_required(known);
        }
        let seen = crate::eyes_known::now(known);
        let now = Instant::now();
        match (&seen.named, seen.unsure_fresh(now)) {
            (None, Some(unsure)) => Self::of_named(Some(unsure)),
            _ => Self::of_named(seen.named.as_ref()),
        }
    }

    /// One named record of the eyes', checked as the known answer's text was:
    /// a name of at most [`MOST_NAME_BYTES`] with no control character, and
    /// an id, if any, of the shape the eyes give; fresh until [`FRESH`]
    /// after the eyes wrote it.
    pub(crate) fn of_named(named: Option<&crate::eyes_known::Named>) -> Option<Self> {
        let named = named?;
        if named
            .id
            .as_deref()
            .is_some_and(|id| !pai_msgs::known::is_person_id(id))
        {
            return None;
        }
        let mut observation = Self::from_source(&named.name, named.written)?;
        observation.id = named.id.clone();
        if let Some(line) = disagreement(stable_ids(), named.id.is_some(), &SAID_DISAGREE) {
            eprintln!("{line}");
        }
        note_seen(&observation.name, observation.id.as_deref());
        observation.is_fresh(Instant::now()).then_some(observation)
    }

    fn from_source(name: &str, written: Instant) -> Option<Self> {
        let valid_until = written.checked_add(FRESH)?;
        if name.is_empty() || name.len() > MOST_NAME_BYTES || name.chars().any(char::is_control) {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            id: None,
            required: None,
            valid_until,
        })
    }

    /// Strict v2-only source. Neither a missing v2 record nor a rejected
    /// clock, age or identity may fall back to the legacy name.
    pub(crate) fn read_required(known: &Path) -> Option<Self> {
        let now = Instant::now();
        let mono_us = pai_ipc::monotonic_us();
        let clock = pai_bus::kernel_boot_id()?;
        let (source, written) = crate::eyes_known::now(known).v2?;
        let observation = Self::from_required(source, written, now, mono_us, clock)?;
        if !observation.is_fresh(Instant::now()) {
            return None;
        }
        note_seen(observation.name(), observation.id.as_deref());
        Some(observation)
    }

    fn from_required(
        source: pai_msgs::required_face::KnownObservation,
        written: Instant,
        now: Instant,
        mono_us: u64,
        clock: &str,
    ) -> Option<Self> {
        if source.clock_id != clock || source.capture.sequence == 0 {
            return None;
        }
        let capture_age = Duration::from_micros(mono_us.checked_sub(source.capture.at_us)?);
        let written_age = now.saturating_duration_since(written);
        let remaining = FRESH.checked_sub(capture_age.max(written_age))?;
        if remaining.is_zero() {
            return None;
        }
        Some(Self {
            name: source
                .display_name
                .as_ref()
                .map_or_else(String::new, |name| name.as_str().to_owned()),
            id: Some(source.person.as_str().to_owned()),
            required: Some(source),
            valid_until: now.checked_add(remaining)?,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    /// Fresh, strict v2 identity only. A legacy name or expired observation is
    /// never authority to choose an existing enrollment target.
    pub(crate) fn required_person(&self) -> Option<&pai_msgs::required_face::PersonId> {
        self.is_fresh(Instant::now()).then_some(())?;
        Some(&self.required.as_ref()?.person)
    }
    /// Whose memory this face is: [`person_of`] its name and id.
    pub fn person(&self) -> String {
        if let Some(source) = &self.required {
            return source.person.as_str().to_owned();
        }
        person_of(&self.name, self.id.as_deref(), stable_ids())
    }
    pub fn valid_until(&self) -> Instant {
        self.valid_until
    }
    pub fn is_fresh(&self, now: Instant) -> bool {
        now < self.valid_until
    }
}

/// Whether memory is keyed on the eyes' stable id
/// ([`pai_msgs::known::ENVIRONMENT`]), read once for the process.
fn stable_ids() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(pai_msgs::known::stable_ids)
}

/// Whether the voice's switch and the eyes' disagree, said in the journal
/// once for the process.
static SAID_DISAGREE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The journal line, the first time only, when the voice's own
/// `PAI_MEMORY_STABLE_ID` (`on`) and what the eyes say (`eyes_id`: an id
/// line in the known answer) differ. The voice follows the eyes only when
/// both agree; on a mismatch it uses no ids ([`person_of`] gives
/// `person_id` of the name). No name and no id in the line.
fn disagreement(
    on: bool,
    eyes_id: bool,
    said: &std::sync::atomic::AtomicBool,
) -> Option<&'static str> {
    if on == eyes_id || said.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    Some(if on {
        "pai-voice: PAI_MEMORY_STABLE_ID is on here but the eyes keep no memory id; memory uses no ids"
    } else {
        "pai-voice: the eyes keep a memory id but PAI_MEMORY_STABLE_ID is off here; memory uses no ids"
    })
}

/// The one resolver for whose memory a known person's is (#2176): with the
/// stable id `on` here and an id from the eyes (theirs on too), that id;
/// else `person_id` of the name, the memory's key before the stable id, so
/// off, or with the two switches apart, nothing moves.
pub fn person_of(name: &str, id: Option<&str>, on: bool) -> String {
    match id {
        Some(id) if on && pai_msgs::known::is_person_id(id) => id.to_owned(),
        _ => pai_msgs::known::person_id(name),
    }
}

/// The ids the eyes last gave beside each name, as the known answer was read:
/// so a name the voice holds (the one counted at the lamp, the one at its
/// start) resolves to the id it was read with. A file of the name alone
/// takes the name's id away. At most [`MOST_SEEN_IDS`], the oldest let go.
#[derive(Default)]
pub struct SeenIds(Vec<(String, String)>);

/// More than the eyes keep (20 people).
const MOST_SEEN_IDS: usize = 32;

impl SeenIds {
    fn key(name: &str) -> String {
        name.trim().to_lowercase()
    }
    /// `name` was read with `id` beside it, or none.
    pub fn note(&mut self, name: &str, id: Option<&str>) {
        let key = Self::key(name);
        if key.is_empty() {
            return;
        }
        self.0.retain(|(seen, _)| *seen != key);
        if let Some(id) = id.filter(|id| pai_msgs::known::is_person_id(id)) {
            self.0.push((key, id.to_owned()));
            if self.0.len() > MOST_SEEN_IDS {
                self.0.remove(0);
            }
        }
    }
    /// [`person_of`] `name` and the id it was last read with.
    pub fn person(&self, name: &str, on: bool) -> String {
        let key = Self::key(name);
        let id = self
            .0
            .iter()
            .find(|(seen, _)| *seen == key)
            .map(|(_, id)| id.as_str());
        person_of(name, id, on)
    }
}

static SEEN_IDS: std::sync::Mutex<SeenIds> = std::sync::Mutex::new(SeenIds(Vec::new()));

#[cfg(test)]
mod required_v2_tests {
    use super::*;
    use pai_msgs::required_face::{
        Authority, Capture, KnownObservation, Name, PersonId, Reply, Request,
    };
    use pai_turn_owner::BootId;
    use std::cell::{Cell, RefCell};

    const PERSON: &str = "p-0123456789abcdef";
    const OTHER: &str = "p-fedcba9876543210";
    const CLOCK: &str = "generated-clock";

    struct Switch;
    impl Switch {
        fn on() -> Self {
            crate::onboarding::walk_v2::set_on_for_test(true);
            Self
        }
    }
    impl Drop for Switch {
        fn drop(&mut self) {
            crate::onboarding::walk_v2::set_on_for_test(false);
        }
    }

    fn source(name: Option<&str>) -> KnownObservation {
        KnownObservation {
            person: PersonId::new(PERSON).unwrap(),
            display_name: name.map(|n| Name::new(n).unwrap()),
            clock_id: CLOCK.into(),
            camera_boot: BootId::new([7; 16]).unwrap(),
            camera_epoch: 9,
            capture: Capture {
                sequence: 11,
                at_us: 9_000_000,
            },
        }
    }
    fn observation(name: Option<&str>) -> FaceObservation {
        let now = Instant::now();
        FaceObservation::from_required(source(name), now, now, 10_000_000, CLOCK).unwrap()
    }
    fn call(args: Value) -> ToolCall {
        ToolCall {
            id: "generated".into(),
            name: FORGET.into(),
            args,
        }
    }
    fn auth() -> Authority {
        Authority {
            privacy_epoch: 4,
            reset_generation: 5,
        }
    }
    fn forgotten() -> Reply {
        Reply::Forgotten {
            person: PersonId::new(PERSON).unwrap(),
            authority: Authority {
                privacy_epoch: 4,
                reset_generation: 6,
            },
        }
    }

    #[test]
    fn anonymous_v2_identity_has_no_name_but_uses_its_exact_stable_id() {
        let observation = observation(None);
        assert_eq!(observation.name(), "");
        assert_eq!(observation.person(), PERSON);
        assert_eq!(
            person_of("", Some(PERSON), false),
            pai_msgs::known::person_id("")
        );
        let mut ids = SeenIds::default();
        ids.note("", Some(PERSON));
        ids.note("  ", Some(OTHER));
        assert!(ids.0.is_empty());
    }

    #[test]
    fn source_age_is_the_stricter_of_original_capture_and_written_time() {
        let now = Instant::now();
        let first =
            FaceObservation::from_required(source(None), now, now, 10_000_000, CLOCK).unwrap();
        let later = now + Duration::from_secs(1);
        let again =
            FaceObservation::from_required(source(None), later, later, 11_000_000, CLOCK).unwrap();
        assert_eq!(
            first.valid_until(),
            again.valid_until(),
            "writing it again cannot freshen capture"
        );
        let old_write = FaceObservation::from_required(
            source(None),
            now - Duration::from_secs(3),
            now,
            10_000_000,
            CLOCK,
        )
        .unwrap();
        assert_eq!(
            old_write.valid_until(),
            now + FRESH - Duration::from_secs(3)
        );
        assert!(
            FaceObservation::from_required(source(None), now, now, 13_000_000, CLOCK).is_none()
        );
        assert!(
            FaceObservation::from_required(source(None), now - FRESH, now, 10_000_000, CLOCK)
                .is_none()
        );
    }

    #[test]
    fn strict_clock_and_capture_reject_bad_sources() {
        let parse = |source| {
            FaceObservation::from_required(
                source,
                Instant::now(),
                Instant::now(),
                10_000_000,
                CLOCK,
            )
        };
        for change in 0..4 {
            let mut source = source(None);
            match change {
                0 => source.clock_id = "other-clock".into(),
                1 => source.capture.at_us = 10_000_001,
                2 => source.capture.sequence = 0,
                _ => source.clock_id = "invalid clock".into(),
            }
            assert!(parse(source).is_none());
        }
        // The record's own strict shape is the eyes' answer's
        // (`pai_msgs::known::KnownV2`): a guessed id is no answer at all.
        let mut value =
            json!({"name":null,"v2":{"observation":source(None),"age_ms":0},"names_rev":0});
        assert!(pai_msgs::known::known_answer(&value.to_string()).is_some());
        value["v2"]["observation"]["person"] = json!("guessed-name");
        assert!(pai_msgs::known::known_answer(&value.to_string()).is_none());
    }

    #[test]
    fn cache_mark_changes_for_identity_or_camera_lineage_not_frame_sequence() {
        let first = observation(None);
        let mut later = first.clone();
        later.required.as_mut().unwrap().capture.sequence += 1;
        later.required.as_mut().unwrap().capture.at_us += 500_000;
        assert_eq!(
            KnownMark::required(Some(&first)),
            KnownMark::required(Some(&later))
        );
        later.required.as_mut().unwrap().camera_epoch += 1;
        assert_ne!(
            KnownMark::required(Some(&first)),
            KnownMark::required(Some(&later))
        );
        later = first.clone();
        later.required.as_mut().unwrap().person = PersonId::new(OTHER).unwrap();
        assert_ne!(
            KnownMark::required(Some(&first)),
            KnownMark::required(Some(&later))
        );
        later = first.clone();
        later.required.as_mut().unwrap().display_name = Some(Name::new("Generated").unwrap());
        assert_ne!(
            KnownMark::required(Some(&first)),
            KnownMark::required(Some(&later))
        );
    }

    #[test]
    fn missing_v2_never_uses_a_fresh_legacy_name_or_hold() {
        let _on = Switch::on();
        let known = std::env::temp_dir().join(format!(
            "required-known-{}",
            crate::process::boot_text(crate::process::new_boot().unwrap())
        ));
        crate::eyes_known::name(&known, "Generated", Some("p-0123456789abcdef"));
        crate::eyes_known::held(&known, true);
        assert!(FaceObservation::read(&known).is_none());
        assert!(known_now(&known).is_none());
        assert!(known_lately(&known).is_none());
        assert!(!held_mark(&known));
        assert_eq!(KnownMark::read(&known), KnownMark::required(None));
    }

    #[test]
    fn verified_forget_is_strict_and_has_checked_authority_successor() {
        let effect = VerifiedForget {
            person: PersonId::new(PERSON).unwrap(),
            before: auth(),
            after: Authority {
                privacy_epoch: 4,
                reset_generation: 6,
            },
        };
        assert!(effect.valid());
        let mut changed = effect.clone();
        changed.after.privacy_epoch += 1;
        assert!(!changed.valid());
        changed = effect.clone();
        changed.after.reset_generation = changed.before.reset_generation;
        assert!(!changed.valid());
        changed.before.reset_generation = u64::MAX;
        changed.after.reset_generation = 0;
        assert!(!changed.valid());
        let mut value = serde_json::to_value(effect).unwrap();
        value["extra"] = json!(true);
        assert!(serde_json::from_value::<VerifiedForget>(value).is_err());
    }
}

fn note_seen(name: &str, id: Option<&str>) {
    if (crate::onboarding::walk_v2::on() || stable_ids())
        && let Ok(mut seen) = SEEN_IDS.lock()
    {
        seen.note(name, id);
    }
}

/// Whose memory the known person by this name is ([`person_of`]): every
/// place the voice makes a memory id from a name the eyes gave comes here.
pub fn memory_person(name: &str) -> String {
    let on = crate::onboarding::walk_v2::on() || stable_ids();
    if !on {
        return pai_msgs::known::person_id(name);
    }
    SEEN_IDS.lock().map_or_else(
        |_| pai_msgs::known::person_id(name),
        |seen| seen.person(name, on),
    )
}

/// Existing face lookup, backed by a bounded observation read. Future or
/// expired source timestamps fail closed rather than appearing freshly seen.
pub fn known_now(path: &Path) -> Option<String> {
    FaceObservation::read(path)
        .map(|observation| observation.name)
        .filter(|name| !name.is_empty())
}

/// The names of everyone the eyes know (`{"list":true}` on the bus),
/// or `None` when they can't be asked within [`LIST_WITHIN`].
pub fn names_known(socket: &Path) -> Option<Vec<String>> {
    names_reached(socket).flatten()
}

/// [`names_known`], told apart: `None` for eyes that can't be reached (none
/// serving `eyes/who`: stopped, crashed, never started), `Some(None)` for eyes
/// reached that gave no answer within [`LIST_WITHIN`] (the Reviewer-lead's
/// P2 on #4325).
pub fn names_reached(socket: &Path) -> Option<Option<Vec<String>>> {
    if crate::onboarding::walk_v2::on() {
        return owner_presence::names(socket).map(Some);
    }
    let listed = people_reached(socket)?;
    Some(listed.map(|people| people.into_iter().map(|(name, _)| name).collect()))
}

/// Somebody the eyes keep: their name, and the memory id it is kept under, where the eyes say one.
type Kept = (String, Option<String>);

/// [`names_reached`], each name with its id.
fn people_reached(socket: &Path) -> Option<Option<Vec<Kept>>> {
    let answer = crate::eyes_bus::reached(socket, &serde_json::json!({"list": true}), LIST_WITHIN)?;
    Some(answer.and_then(|answer| {
        answer["people"].as_array().map(|people| {
            (people.iter().enumerate())
                .filter_map(|(place, name)| {
                    let id = answer["ids"][place].as_str().map(str::to_owned);
                    Some((name.as_str()?.to_owned(), id))
                })
                .collect()
        })
    }))
}

/// The memory id the eyes last gave with the owner's name, by onboarding file, with that name. A new name keeps the id,
/// so the owner is known by the next one. Learned only while the eyes still have the name: an id is never worked out
/// from it, since somebody renamed from that name may hold that one.
static OWNER_IDS: std::sync::Mutex<std::collections::BTreeMap<PathBuf, (String, String)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The new name of `owner`, kept in the onboarding file `file`, when the eyes' `people` no longer have it but keep
/// their id under another; `None` when they do have it, or nobody has the id.
fn renamed_owner(file: &Path, owner: &str, people: &[Kept]) -> Option<String> {
    let mut ids = OWNER_IDS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let same = |name: &str| name.to_lowercase() == owner.to_lowercase();
    if let Some((_, id)) = people.iter().find(|(name, _)| same(name)) {
        match id {
            Some(id) => ids.insert(file.to_owned(), (owner.to_owned(), id.clone())),
            None => ids.remove(file),
        };
        return None;
    }
    let (_, id) = ids.get(file).filter(|(name, _)| same(name))?;
    (people.iter())
        .find(|(_, theirs)| theirs.as_ref() == Some(id))
        .map(|(name, _)| name.clone())
}

/// How long [`names_known`] waits for the eyes: only [`keep_owner_fresh`]
/// asks, off any reply's path, and the eyes answer between two of their
/// looks, slower on a busy lamp (lamp-29e7, 29 Oct: a remembering answered
/// in 2.1 s), so a wait of 250 ms could leave the owner unnamed (#4118).
pub const LIST_WITHIN: Duration = Duration::from_secs(3);

/// Whether the eyes still know `owner` ([`names_known`]), by their own
/// rule for one name (any case): so a forgotten face is never named (the
/// Reviewer-lead's P3 on #4290). No socket, or the eyes not answering, is
/// no.
pub fn still_known(socket: Option<&Path>, owner: &str) -> bool {
    socket
        .and_then(names_known)
        .is_some_and(|names| among(&names, owner))
}

/// Whether `owner` is one of the eyes' `names`, as the eyes match a name.
fn among(names: &[String], owner: &str) -> bool {
    names
        .iter()
        .any(|name| name.to_lowercase() == owner.to_lowercase())
}

/// How often [`keep_owner_fresh`] reads the owner mark and asks the eyes:
/// a save is seen within it; a forget clears the owner at once
/// ([`owner_forgotten`]).
pub const OWNER_EVERY: Duration = Duration::from_secs(10);

/// The owner as [`keep_owner_fresh`] last found them, and how many forgets
/// there have been, so a refresh begun before a forget never brings back
/// the name it cleared.
// The optional target fences a v2 owner's display alias against SeenIds.
struct OwnerCache {
    name: Option<String>,
    revision: u64,
    target: Option<[u8; 32]>,
    present: bool,
    absence_known: bool,
}
static OWNER_NOW: std::sync::Mutex<OwnerCache> = std::sync::Mutex::new(OwnerCache {
    name: None,
    revision: 0,
    target: None,
    present: false,
    absence_known: false,
});

mod owner_presence;

#[cfg(test)]
thread_local! {
    /// [`owner_for_test`]'s owner, this thread's only.
    static OWNER_FOR_TEST: std::cell::RefCell<Option<Option<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// Tests: [`owner_now`] answers `owner` on this thread; `None` gives back
/// the kept one.
#[cfg(test)]
pub(crate) fn owner_for_test(owner: Option<Option<String>>) {
    OWNER_FOR_TEST.with(|cell| *cell.borrow_mut() = owner);
}

/// The owner kept at setup while the eyes still know them, as last found:
/// no reply waits on the eyes (Reviewer-two's P3 on #4290).
pub fn owner_now() -> Option<String> {
    owner_snapshot()
        .filter(|owner| owner.person.is_some())
        .map(|owner| owner.name)
}

/// One cache read binds the display name to its memory identity. A bound v2
/// owner with no matching observed stable ID stays unavailable, not anonymous.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerSnapshot {
    pub name: String,
    pub person: Option<String>,
}

/// Unknown is distinct from a saved setup affirming there is no face owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnerState {
    Unknown,
    NoFace,
    Known(OwnerSnapshot),
}

pub fn owner_snapshot() -> Option<OwnerSnapshot> {
    match owner_state() {
        OwnerState::Known(owner) => Some(owner),
        OwnerState::Unknown | OwnerState::NoFace => None,
    }
}

/// The owner's memory ids, the face's first (the id the person's own memory
/// is kept under once their face is), then the typed name's and any other
/// (`person::owner_ids`), each once.
pub fn owners_face_first() -> Vec<String> {
    let face = owner_snapshot();
    let mut ids: Vec<String> = face
        .as_ref()
        .and_then(|face| face.person.clone())
        .into_iter()
        .collect();
    for id in crate::person::owner_ids_with_face(face.as_ref()) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

pub fn owner_state() -> OwnerState {
    #[cfg(test)]
    if let Some(owner) = OWNER_FOR_TEST.with(|cell| cell.borrow().clone()) {
        return owner
            .map(|name| {
                OwnerState::Known(OwnerSnapshot {
                    person: Some(memory_person(&name)),
                    name,
                })
            })
            .unwrap_or(OwnerState::NoFace);
    }
    let now = OWNER_NOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(name) = now.name.clone() else {
        return if now.absence_known || !crate::onboarding::walk_v2::on() {
            OwnerState::NoFace
        } else {
            OwnerState::Unknown
        };
    };
    let seen = SEEN_IDS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let person = if !now.present {
        None
    } else if let Some(target) = now.target {
        // A cold alias table is not a stable ID, and another live person's
        // identical display name must never acquire this owner's role.
        let key = SeenIds::key(&name);
        seen.0
            .iter()
            .find(|(seen, _)| *seen == key)
            .filter(|(_, id)| {
                pai_msgs::required_face::PersonId::new(id)
                    .is_ok_and(|id| id.target_digest() == target)
            })
            .map(|(_, id)| id.clone())
    } else {
        Some(seen.person(&name, crate::onboarding::walk_v2::on() || stable_ids()))
    };
    OwnerState::Known(OwnerSnapshot { name, person })
}

/// A face forgotten, whoever's: the owner is named no more from now, and
/// the onboarding walk drops the mark (Reviewer-three's P3 on #4290).
pub fn owner_forgotten() {
    let mut now = OWNER_NOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *now = OwnerCache {
        name: None,
        revision: now.revision.wrapping_add(1),
        target: None,
        present: false,
        absence_known: false,
    };
}

/// V2 presence publication is bound to the same forget counter as erasure.
/// Contention refuses publication rather than blocking the interaction loop.
pub(crate) fn owner_revision() -> Option<u64> {
    OWNER_NOW.try_lock().ok().map(|now| now.revision)
}
pub(crate) fn publish_owner_present(
    owner: Option<&str>,
    revision: u64,
    target: Option<[u8; 32]>,
) -> bool {
    let Ok(mut now) = OWNER_NOW.try_lock() else {
        return false;
    };
    if now.revision != revision {
        return false;
    }
    now.name = owner.map(str::to_owned);
    now.target = target;
    now.present = true;
    now.absence_known = false;
    true
}

/// The owner named (`now`, [`OWNER_NOW`]'s) follows a rename from `from`
/// to `to`, when it is still `from` (any case).
fn renamed_in(now: &mut Option<String>, from: &str, to: &str) {
    if now
        .as_ref()
        .is_some_and(|owner| owner.to_lowercase() == from.to_lowercase())
    {
        *now = Some(to.to_owned());
    }
}

/// The owner kept at setup (`onboarding::owner_of`) while the eyes still
/// know them ([`still_known`]), refreshed into [`owner_now`] every
/// [`OWNER_EVERY`] on a thread of its own.
/// Started once per process, however many parts ask for it (the by-default
/// name and the connected services).
pub fn keep_owner_fresh(file: Option<PathBuf>, socket: Option<PathBuf>) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| keep_owner_fresh_now(file, socket));
}

/// The names of everyone the eyes know, as last read for
/// `PAI_NAME_NOT_ANOTHERS` (#8114, the first builder's 10:52): a word
/// written for the lamp's name that is one of them ("Lynn") calls that
/// person, not the lamp; for `PAI_MEMORY_GUEST_MARKED`
/// (`remember::guest::only_enrolled`); and for
/// `PAI_MEMORY_UNPLACED_SOLE_OWNER` (`remember::sole_owner`). Empty until
/// read, or without any of these switches.
static FACE_NAMES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// How many owner refreshes ([`OWNER_EVERY`]) pass between reads of
/// [`FACE_NAMES`]: about a minute.
const FACE_NAMES_EVERY: u32 = 6;

/// Sets [`FACE_NAMES`] as a read of the eyes would, for tests.
#[cfg(test)]
pub(crate) fn keep_names_for_test(names: Vec<String>) {
    *FACE_NAMES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = names;
}

/// The names in [`FACE_NAMES`]: those the eyes knew at the last read. Never
/// waits.
pub fn names_kept() -> Vec<String> {
    FACE_NAMES
        .try_lock()
        .map(|names| names.clone())
        .unwrap_or_default()
}

fn keep_owner_fresh_now(file: Option<PathBuf>, socket: Option<PathBuf>) {
    std::thread::spawn(move || {
        let mut count_tries = 0;
        let mut tick: u32 = 0;
        loop {
            let v2 = crate::onboarding::walk_v2::on();
            if v2 {
                // Presence gets the first bounded exchange at startup, before
                // optional inventory/logging work. Replies only read RAM.
                refresh_owner(file.as_deref(), socket.as_deref());
            }
            if (crate::remember::guest::on() || crate::remember::sole_owner::on())
                && tick.is_multiple_of(FACE_NAMES_EVERY)
                && let Some(Some(names)) = socket.as_deref().and_then(names_reached)
            {
                *FACE_NAMES
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = names;
            }
            tick = tick.wrapping_add(1);
            if count_tries < OWNER_COUNT_TRIES {
                count_tries = if owner_counted(file.as_deref(), socket.as_deref()) {
                    OWNER_COUNT_TRIES
                } else {
                    count_tries + 1
                };
            }
            if !v2 {
                refresh_owner(file.as_deref(), socket.as_deref());
            }
            std::thread::sleep(OWNER_EVERY);
        }
    });
}

/// How many refreshes [`owner_counted`] is tried at, at most, while the
/// eyes don't answer their names: five minutes at [`OWNER_EVERY`].
const OWNER_COUNT_TRIES: u32 = 30;

/// The start-up line that counts a lamp whose owner is the typed name only
/// (`owner_link::startup_line`, #7501), said once the eyes answer their
/// names; whether they did (none to ask is done too).
fn owner_counted(file: Option<&Path>, socket: Option<&Path>) -> bool {
    let Some(socket) = socket else {
        return true;
    };
    let Some(Some(names)) = names_reached(socket) else {
        return false;
    };
    let kept = file.and_then(|file| {
        if crate::onboarding::walk_v2::on() {
            owner_presence::saved_owner(file)
        } else {
            crate::onboarding::owner_of(file)
        }
    });
    if let Some(line) =
        crate::owner_link::startup_line(crate::person::now().as_deref(), kept.as_deref(), &names)
    {
        eprintln!("{line}");
    }
    true
}

/// One refresh of [`owner_now`]: dropped if a forget came while the eyes
/// were asked. An owner the eyes answer they no longer know loses the mark
/// for good, however they were forgotten (the app's face removal too), so
/// a face saved later under that name is never taken for the owner (the
/// Reviewer-lead's and Reviewer-two's P2 on #4290). The eyes' ids can't
/// tell them apart: a name forgotten gets the same id back.
///
/// The drop names the owner it drops ([`crate::onboarding::owner_gone`]), so
/// one read before a move the walk had not yet committed is let go once the
/// owner is the new name.
// ponytail: a forget and a save of the same name within one OWNER_EVERY
// keeps the mark; the eyes would need to say when a face was added.
fn refresh_owner(file: Option<&Path>, socket: Option<&Path>) {
    // Each reply process needs its own read-only presence cache. Only main
    // service maintenance may erase setup on authenticated exact-target proof.
    if crate::onboarding::walk_v2::on() {
        owner_presence::refresh(file, socket);
        return;
    }
    let forgets = OWNER_NOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .revision;
    let owner = file.and_then(crate::onboarding::owner_of);
    let people = owner.as_ref().and(socket).and_then(people_reached);
    // The same person under a new name, however they were given it: the mark goes with them.
    if let (Some(file), Some(owner), Some(Some(people))) = (file, &owner, &people)
        && let Some(to) = renamed_owner(file, owner, people)
    {
        crate::onboarding::owner_renamed(file, owner, &to);
        renamed_in(
            &mut OWNER_NOW
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .name,
            owner,
            &to,
        );
        return;
    }
    let names: Option<Option<Vec<String>>> = people
        .map(|people| people.map(|people| people.into_iter().map(|(name, _)| name).collect()));
    let found = match (owner, names) {
        (Some(owner), Some(Some(names))) if among(&names, &owner) => Some(owner),
        (Some(owner), Some(Some(_))) => {
            if let Some(file) = file {
                crate::onboarding::owner_gone(file, &owner);
            }
            None
        }
        // Eyes reached but slow to answer take nothing back: the mark
        // stands as kept, and a forget by voice still clears it at once
        // ([`owner_forgotten`]) (lamp-29e7, 29 Oct, #4118). Eyes that can't
        // be reached at all name nobody, as before: nothing could then
        // tell a stranger is there (the Reviewer-lead's P2 on #4325).
        // ponytail: a slow-eyes outage keeps the mark as long as it lasts;
        // a bound of a few refreshes if that ever matters (Reviewer-three's P3).
        (Some(owner), Some(None)) => Some(owner),
        _ => None,
    };
    let mut now = OWNER_NOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if now.revision == forgets {
        now.name = found;
        now.target = None;
        now.present = true;
        now.absence_known = now.name.is_none();
    }
}

/// The key the eyes' answers to who is known are read by for the eyes at
/// `socket` (their address: the bus root they are asked on): the address
/// itself (`crate::eyes_known`, #10152). It starts this process's one run of
/// waits on those eyes, once, so every reader that names them reads what the
/// eyes last said.
pub fn known_of(socket: &Path) -> PathBuf {
    crate::eyes_known::watch(socket);
    socket.to_owned()
}

/// What the eyes say of the known person, and their count of changes of
/// who said yes to being named, as one refresh of the face cache read them:
/// a change from the last refresh's makes the cache cold
/// ([`crate::memory_scope::FaceCache::known_file_read`], #2807), whoever
/// made it (the eyes' own socket, the app, the voice's tool). The name and
/// id change when the known face at the lamp does (nobody when no known
/// face is near); the count changes after every face remembered, forgotten
/// or renamed while anyone has said yes to being named. The count only,
/// never those names. Not freshness: a name renewed each look is no change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownMark {
    known: Option<Vec<u8>>,
    names_written: Option<u64>,
}

impl KnownMark {
    /// The one known under `known` ([`known_of`]), however old, and the
    /// eyes' count; nothing heard is `None` in each place.
    pub fn read(known: &Path) -> Self {
        if crate::onboarding::walk_v2::on() {
            return Self::required(FaceObservation::read_required(known).as_ref());
        }
        let seen = crate::eyes_known::now(known);
        Self::of(seen.named.as_ref(), seen.names_rev)
    }

    /// [`Self::read`] of one named record (the one known, or the one held
    /// unsure for the second voice's cache) and the eyes' count.
    pub(crate) fn of(named: Option<&crate::eyes_known::Named>, names_rev: Option<u64>) -> Self {
        Self {
            known: named.map(|named| {
                pai_msgs::known::known_text(&named.name, named.id.as_deref()).into_bytes()
            }),
            names_written: names_rev,
        }
    }

    pub(crate) fn required(observation: Option<&FaceObservation>) -> Self {
        // Capture sequence and timestamp change every frame, and must not
        // invalidate an unchanged identity's cache. Lineage/epoch changes do.
        let known = observation
            .and_then(|o| o.required.as_ref())
            .and_then(|source| {
                serde_json::to_vec(&(
                    source.person.as_str(),
                    source.display_name.as_ref().map(|n| n.as_str()),
                    source.clock_id.as_str(),
                    source.camera_boot,
                    source.camera_epoch,
                ))
                .ok()
            });
        Self {
            known,
            names_written: None,
        }
    }
}

/// Only faces of people at the desk are counted as people at the lamp
/// (`PAI_FACES_AT_DESK_ONLY=on`, [`people_at_lamp`]); off unless set, and
/// then every face the eyes report is one, as before. On lamp-a0ae (2 Nov,
/// right after setup) the owner's name was held back on 51 of 79 turns as
/// "more than one face in view": beside the owner's face (0.09 to 0.19 of
/// the frame wide, 0.80 to 0.92 sure) the eyes kept reporting faces 0.02 to
/// 0.06 wide at 0.61 to 0.78, a new track id nearly every look, in about
/// half of all looks. The memory owner's rule: only people at the desk
/// count.
pub const AT_DESK_ENVIRONMENT: &str = "PAI_FACES_AT_DESK_ONLY";

/// A face is someone at the desk only if its box is at least this share of
/// the reference face's height in the same look ([`at_desk`]): relative,
/// so it holds near the lamp and far from it. From lamp-06c1's recording (3
/// Nov): a same-size face beside the owner read 0.93 to 0.95 of their
/// height, one at 0.75 of the size 0.83, at 0.625 0.63 to 0.70, at 0.55
/// 0.55 to 0.56; a0ae's far faces were at most 0.46 of the owner's width.
/// 0.5 would count the 0.55 face.
pub const AT_DESK_HEIGHT: f32 = 0.6;

/// A face is someone at the desk only if the eyes are at least this sure it
/// is a face ([`at_desk`]): a second guard behind the size. On lamp-06c1 the
/// weakest real same-size second face read 0.78, so 0.75 sat too close;
/// a0ae's far faces read 0.61 to 0.78.
pub const AT_DESK_CONFIDENCE: f32 = 0.70;

/// The reference face is the tallest of those at least
/// [`AT_DESK_CONFIDENCE`] sure and at most this share of the frame tall: on
/// lamp-06c1 (3 Nov, the arm moving) a false box 0.85 to 0.97 of the frame
/// tall at 0.61 to 0.81 came and went, and as the reference it would have
/// dropped the owner (0.16 to 0.27 tall).
pub const AT_DESK_TALLEST: f32 = 0.6;

/// Whether [`AT_DESK_ENVIRONMENT`] is exactly `on`, read once.
pub fn at_desk_only() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| pai_env::var(AT_DESK_ENVIRONMENT).ok().as_deref() == Some("on"))
}

/// For each face of one look, whether it is someone at the desk: with
/// `desk_only`, at least [`AT_DESK_CONFIDENCE`] sure and at least
/// [`AT_DESK_HEIGHT`] of the reference face's height, the reference being
/// the tallest face at least that sure and at most [`AT_DESK_TALLEST`] of the
/// frame tall, so a giant false box never drops the owner. A look with a
/// face in it never counts nobody: when none passes, its tallest face counts
/// (the owner's own confidence fell to 0.61 at an edge on lamp-06c1).
/// Without `desk_only`, every face. The eyes' list itself is never changed.
pub fn at_desk(faces: &[pai_msgs::Face], desk_only: bool) -> Vec<bool> {
    if !desk_only {
        return vec![true; faces.len()];
    }
    let height = |face: &pai_msgs::Face| face.ymax - face.ymin;
    let sure = |face: &pai_msgs::Face| face.confidence >= AT_DESK_CONFIDENCE;
    let reference = faces
        .iter()
        .filter(|face| sure(face) && height(face) <= AT_DESK_TALLEST)
        .map(height)
        .fold(0.0_f32, f32::max);
    let mut counted: Vec<bool> = faces
        .iter()
        .map(|face| sure(face) && reference > 0.0 && height(face) >= AT_DESK_HEIGHT * reference)
        .collect();
    if !counted.contains(&true)
        && let Some(tallest) = (0..faces.len())
            .max_by(|one, other| height(&faces[*one]).total_cmp(&height(&faces[*other])))
    {
        counted[tallest] = true;
    }
    counted
}

/// A face this tall, as a share of the picture's height, is near the lamp:
/// the eyes' own near rule (`pai_eyes::who::NEAR_ENOUGH`, 0.10; people at
/// lamp-4ace were 0.12 to 0.27). With `PAI_FACE_STICKY`, only near faces
/// count toward the by-default name's "more than one face" and "an unknown
/// face in view" ([`most_near_faces_lately`]).
pub const NEAR_ENOUGH: f32 = 0.10;

/// The faces of one look [`count_at_desk`] counts that are also near
/// ([`NEAR_ENOUGH`] tall).
pub fn count_near_at_desk(faces: &pai_msgs::Faces, desk_only: bool) -> usize {
    at_desk(&faces.faces, desk_only)
        .into_iter()
        .zip(&faces.faces)
        .filter(|(counted, face)| *counted && face.ymax - face.ymin >= NEAR_ENOUGH)
        .count()
}

/// How many people are at the lamp in one look of the eyes: the faces
/// [`at_desk`] keeps, with [`at_desk_only`]; every face without.
pub fn people_at_lamp(faces: &pai_msgs::Faces) -> usize {
    count_at_desk(faces, at_desk_only())
}

/// [`people_at_lamp`] with the switch given.
pub fn count_at_desk(faces: &pai_msgs::Faces, desk_only: bool) -> usize {
    at_desk(&faces.faces, desk_only)
        .into_iter()
        .filter(|counted| *counted)
        .count()
}

/// For the journal: each face of one look as its box's width and height
/// and its confidence, counted ones first, then the dropped ones
/// ([`at_desk`]). Sizes only, no id, no place in the picture.
pub fn faces_told(faces: &pai_msgs::Faces, desk_only: bool) -> String {
    let counted = at_desk(&faces.faces, desk_only);
    let told = |keep: bool| {
        let sizes: Vec<String> = faces
            .faces
            .iter()
            .zip(&counted)
            .filter(|(_, counted)| **counted == keep)
            .map(|(face, _)| {
                format!(
                    "w{:.2} h{:.2} c{:.2}",
                    face.xmax - face.xmin,
                    face.ymax - face.ymin,
                    face.confidence
                )
            })
            .collect();
        if sizes.is_empty() {
            "none".to_owned()
        } else {
            sizes.join(", ")
        }
    };
    format!("counted {}; dropped {}", told(true), told(false))
}

/// Whether a face of one look that the eyes read speaking (`yes`) is one
/// [`at_desk`] does not count: someone far behind the owner talking to the
/// lamp (the Reviewer-lead's P2 on #4987). Never without `desk_only`, as
/// every face counts then.
pub fn speaking_not_at_desk(faces: &pai_msgs::Faces, desk_only: bool) -> bool {
    at_desk(&faces.faces, desk_only)
        .into_iter()
        .zip(&faces.faces)
        .any(|(counted, face)| {
            !counted
                && face
                    .speaking
                    .as_ref()
                    .is_some_and(|speaking| speaking.state == pai_msgs::SpeakingState::Yes)
        })
}

/// Whether the name-by-default decision line tells the deciding look's
/// faces ([`faces_told`]): with `desk_only`, or when a face was dropped,
/// so the line reads as before with the switch off.
pub fn faces_worth_telling(told: &str, desk_only: bool) -> bool {
    !told.is_empty() && (desk_only || !told.ends_with("; dropped none"))
}

/// How many people the eyes see at the lamp now ([`people_at_lamp`]), from
/// their newest look on the bus (`humans/faces/tracked`), `None` when there
/// is no unexpired look: for a known face's held gap
/// ([`crate::memory_scope::FaceCache::replace_seen`]), which holds only when
/// the eyes looked and saw none.
pub fn faces_in_view(bus: &pai_bus::Bus) -> Option<usize> {
    bus.latest(pai_msgs::Faces::TOPIC)
        .ok()
        .flatten()
        .filter(|message| !message.expired)
        .and_then(|message| message.parse::<pai_msgs::Faces>().ok())
        .map(|faces| people_at_lamp(&faces))
}

/// How far back [`most_faces_lately`] looks: one look that missed a face
/// (lamp-52e6, 29 Oct 13:03: two faces in 36 of 37 looks, and the reply
/// read the one with none) never makes two people one.
pub const FACES_WITHIN: Duration = Duration::from_secs(3);

/// How long a face not at the desk seen speaking holds the owner's name
/// back ([`spoke_not_at_desk_lately`]): longer than [`FACES_WITHIN`], so a
/// line that ended a few seconds before its reply is still covered.
pub const SPOKE_NOT_AT_DESK_WITHIN: Duration = Duration::from_secs(10);

/// How often [`keep_faces_counted`] reads the eyes' newest look: they look
/// about four times a second.
pub const FACES_EVERY: Duration = Duration::from_millis(100);

/// The eyes' face counts of the last [`FACES_WITHIN`], as [`faces_in_view`]
/// read them, each with its faces' sizes for the journal ([`faces_told`]).
#[derive(Debug, Default)]
pub struct FacesLately(
    std::collections::VecDeque<(std::time::Instant, usize, String)>,
    /// The last look counted, by its publisher's boot and `seq`.
    Option<(String, u64)>,
    /// When a face not at the desk last read speaking
    /// ([`speaking_not_at_desk`]).
    Option<std::time::Instant>,
);

impl FacesLately {
    pub fn seen(&mut self, at: std::time::Instant, faces: usize) {
        self.seen_told(at, faces, String::new());
    }

    /// [`Self::seen`] with the look's faces as the journal tells them.
    pub fn seen_told(&mut self, at: std::time::Instant, faces: usize, told: String) {
        self.0.push_back((at, faces, told));
        self.forget_before(at);
    }

    /// [`Self::seen`] for one of the eyes' looks, counted once however
    /// often it is read: the bus keeps a look as its latest value for 2 s
    /// and [`keep_faces_counted`] reads it every [`FACES_EVERY`], so one
    /// spurious look read three times would pass for two (the Reviewer-lead's
    /// and Fourth's P2 on #4364).
    pub fn look(&mut self, at: std::time::Instant, look: (String, u64), faces: usize) {
        self.look_told(at, look, faces, String::new());
    }

    /// [`Self::look`] with the look's faces as the journal tells them.
    pub fn look_told(
        &mut self,
        at: std::time::Instant,
        look: (String, u64),
        faces: usize,
        told: String,
    ) {
        if self.1.as_ref() != Some(&look) {
            self.1 = Some(look);
            self.seen_told(at, faces, told);
        }
    }

    /// The most faces seen in at least two looks within [`FACES_WITHIN`] of
    /// `now` (in the one look, when there is only one), `None` with no look
    /// in it: one look that missed a face never makes two people one, and
    /// one look that saw a second face that isn't there (lamp-52e6, 29 Oct
    /// 16:52, the one screen face) never makes one person two (#4118).
    pub fn most(&mut self, now: std::time::Instant) -> Option<usize> {
        self.forget_before(now);
        let mut counts: Vec<usize> = self.0.iter().map(|(_, faces, _)| *faces).collect();
        counts.sort_unstable_by(|a, b| b.cmp(a));
        counts.get(1).or(counts.first()).copied()
    }

    /// The faces' sizes of the newest look in [`FACES_WITHIN`] of `now`
    /// with as many people as [`Self::most`] gives, for the journal: the
    /// look that decided it. Empty with none.
    pub fn most_told(&mut self, now: std::time::Instant) -> String {
        let Some(most) = self.most(now) else {
            return String::new();
        };
        self.0
            .iter()
            .rev()
            .find(|(_, faces, _)| *faces == most)
            .map(|(_, _, told)| told.clone())
            .unwrap_or_default()
    }

    /// A face not at the desk read speaking in a look at `at`
    /// ([`speaking_not_at_desk`]).
    pub fn spoke_not_at_desk(&mut self, at: std::time::Instant) {
        self.2 = Some(at);
    }

    /// Whether a face not at the desk read speaking within
    /// [`SPOKE_NOT_AT_DESK_WITHIN`] of `now`.
    pub fn spoke_not_at_desk_since(&self, now: std::time::Instant) -> bool {
        self.2
            .is_some_and(|at| now.saturating_duration_since(at) <= SPOKE_NOT_AT_DESK_WITHIN)
    }

    fn forget_before(&mut self, now: std::time::Instant) {
        while self
            .0
            .front()
            .is_some_and(|(at, _, _)| now.saturating_duration_since(*at) > FACES_WITHIN)
        {
            self.0.pop_front();
        }
    }
}

static FACES_LATELY: std::sync::Mutex<FacesLately> =
    std::sync::Mutex::new(FacesLately(std::collections::VecDeque::new(), None, None));

/// [`FACES_LATELY`] counting near faces only ([`count_near_at_desk`]).
static NEAR_FACES_LATELY: std::sync::Mutex<FacesLately> =
    std::sync::Mutex::new(FacesLately(std::collections::VecDeque::new(), None, None));

/// Read the eyes' newest look every [`FACES_EVERY`] into
/// [`most_faces_lately`], on a thread of its own.
// ponytail: polls `latest`, so a look between two reads can be missed; a
// bus subscriber if that ever matters.
pub fn keep_faces_counted(bus: pai_bus::Bus) {
    // Once per process: the by-default name and the connected services
    // both count faces.
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| keep_faces_counted_now(bus));
}

fn keep_faces_counted_now(bus: pai_bus::Bus) {
    std::thread::spawn(move || {
        loop {
            if let Some((look, faces)) = bus
                .latest(pai_msgs::Faces::TOPIC)
                .ok()
                .flatten()
                .filter(|message| !message.expired)
                .and_then(|message| {
                    let look = (message.header.boot.clone(), message.header.seq);
                    message
                        .parse::<pai_msgs::Faces>()
                        .ok()
                        .map(|faces| (look, faces))
                })
            {
                let desk_only = at_desk_only();
                let mut lately = FACES_LATELY
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                // Told only for a new look: the sizes are formatted once.
                if lately.1.as_ref() != Some(&look) {
                    let at = std::time::Instant::now();
                    if speaking_not_at_desk(&faces, desk_only) {
                        lately.spoke_not_at_desk(at);
                    }
                    lately.look_told(
                        at,
                        look.clone(),
                        count_at_desk(&faces, desk_only),
                        faces_told(&faces, desk_only),
                    );
                    drop(lately);
                    NEAR_FACES_LATELY
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .look(at, look, count_near_at_desk(&faces, desk_only));
                }
            }
            std::thread::sleep(FACES_EVERY);
        }
    });
}

/// The most faces in any of the eyes' looks of the last [`FACES_WITHIN`]
/// ([`keep_faces_counted`]), `None` with none in it.
pub fn most_faces_lately() -> Option<usize> {
    FACES_LATELY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .most(std::time::Instant::now())
}

/// [`most_faces_lately`] counting only near faces ([`NEAR_ENOUGH`]): a tiny
/// face far in the background is no one at the lamp. For the by-default
/// name only (`person::someone_else_now`, with `PAI_FACE_STICKY`); the
/// private read-backs' "owner alone in view" checks count every face
/// ([`most_faces_lately`]). On lamp-74ff (19 Nov 12:07:29) the owner's
/// name was held back for a second face 0.08 tall behind them.
pub fn most_near_faces_lately() -> Option<usize> {
    NEAR_FACES_LATELY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .most(std::time::Instant::now())
}

/// Whether a face not at the desk read speaking in the eyes' looks of the
/// last [`SPOKE_NOT_AT_DESK_WITHIN`] ([`keep_faces_counted`]), for
/// `person::someone_else_now`.
pub fn spoke_not_at_desk_lately() -> bool {
    FACES_LATELY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .spoke_not_at_desk_since(std::time::Instant::now())
}

/// The faces' sizes of the look [`most_faces_lately`] took its count from
/// ([`FacesLately::most_told`], [`faces_told`]), for the journal; empty
/// with none.
pub fn most_faces_lately_told() -> String {
    FACES_LATELY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .most_told(std::time::Instant::now())
}

/// How long ago the eyes may have written the one known for
/// [`known_lately`]: they renew it at each check, about every 2 s and
/// slower when busy, and let it go as soon as the near face matches nobody,
/// so a name still answered is the last check's word.
pub const KNOWN_LATELY: Duration = Duration::from_secs(8);

/// The name of the one known under `path` ([`known_of`]) while it is at
/// most [`KNOWN_LATELY`] old, for the by-default rule (#3884): [`known_now`]'s
/// read, then 3 s ([`FRESH`] since #7146), read a name renewed every 2–3 s as nobody (lamp-52e6, 29 Oct
/// 16:49, "an unknown face in view" with the file there; #4118).
pub fn known_lately(path: &Path) -> Option<String> {
    if crate::onboarding::walk_v2::on() {
        return known_now(path);
    }
    let named = crate::eyes_known::now(path).named?;
    if named.age(Instant::now()) > KNOWN_LATELY
        || named
            .id
            .as_deref()
            .is_some_and(|id| !pai_msgs::known::is_person_id(id))
    {
        return None;
    }
    Some(named.name)
}

/// [`known_now`] for the eyes the environment names.
pub fn known_from_environment() -> Option<String> {
    let eyes = crate::eyes_bus::from_environment()?;
    known_now(&known_of(&eyes))
}

/// Only the exact value `on`: the sticky identity plan's voice part
/// (`docs/face-recognition-sticky-identity-plan.md`). The eyes' held mark
/// (`held` in their answer to `{"known":true}`, set while they keep a name
/// by a hold and not by a match, with their own `PAI_FACE_STICKY`) is
/// read: a line whose memory scope comes from a held
/// name reads and keeps as theirs with their face in view, never runs a
/// forget, correction, rule or yes, and a held name never counts as the
/// owner present or alone for a private read-back ([`held_now`]). With it,
/// a lone face's late match may move a room conversation's unseen lines
/// (`follows_face::theirs_alone`), and a carried line read as theirs is
/// journalled in their record. Off, nothing reads the mark.
pub const STICKY_ENVIRONMENT: &str = "PAI_FACE_STICKY";

/// [`STICKY_ENVIRONMENT`], read once for the process.
pub fn sticky_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| sticky_from(|name| pai_env::var(name).ok()))
}

/// [`STICKY_ENVIRONMENT`] as `var` gives it: on only for exactly `on`.
pub fn sticky_from(var: impl Fn(&str) -> Option<String>) -> bool {
    var(STICKY_ENVIRONMENT).as_deref() == Some("on")
}

/// Whether the eyes' held mark under `known` ([`known_of`]) is fresh:
/// answered within [`FRESH`], as the name is. Read whatever the switch;
/// callers gate.
pub fn held_mark(known: &Path) -> bool {
    if crate::onboarding::walk_v2::on() {
        return false;
    }
    crate::eyes_known::now(known).held_fresh(Instant::now())
}

/// With [`STICKY_ENVIRONMENT`], whether the name the eyes give (the eyes
/// `PAI_EYES_WHO_SOCKET` switches on) is held, not matched, now
/// ([`held_mark`]). Off, or with no eyes, never.
pub fn held_now() -> bool {
    held_in(sticky_on(), crate::eyes_bus::from_environment().as_deref())
}

/// [`held_now`] with the switch `sticky` and the eyes' address `socket`
/// (the bus root they are asked on).
pub fn held_in(sticky: bool, socket: Option<&Path>) -> bool {
    sticky
        && socket
            .filter(|socket| socket.is_absolute())
            .is_some_and(|socket| held_mark(&known_of(socket)))
}

/// The owner's checks for a private read-back read the known name through
/// this: `None` while it is held ([`held_now`]), so a held name is never the
/// owner present or alone (the sticky plan's §2).
pub fn known_for_owner_checks() -> Option<String> {
    if held_now() {
        return None;
    }
    known_from_environment()
}

/// [`known_for_owner_checks`] with the switch `sticky` and the eyes'
/// socket `socket`: `None` while the eyes' held mark is fresh (a held name,
/// or a T7 rematch, which the eyes write held).
pub fn known_for_owner_checks_in(sticky: bool, socket: Option<&Path>) -> Option<String> {
    if held_in(sticky, socket) {
        return None;
    }
    socket
        .filter(|socket| socket.is_absolute())
        .and_then(|socket| known_now(&known_of(socket)))
}

/// A known person counts as gone only after this long without a fresh known
/// file. The eyes renew it at each check, about every 2 s, while they see the face, so a person
/// who looks away for a few seconds is still there; a new session for the
/// room is opened only once they have been unseen this long (#764).
pub const GONE_AFTER: Duration = Duration::from_secs(30);

/// A different known person counts only once the eyes have known them,
/// and not the one at the lamp, this long. On lamp-4ace on 16 October from
/// 16:06 the eyes flipped the owner between two names kept for one face,
/// and each flip opened a new session: the lamp was deaf to them (the first
/// builder, #705, 16:09). A person who sits down in someone's place keeps
/// on being known as themselves, so they count after this.
pub const SOMEONE_ELSE_AFTER: Duration = Duration::from_secs(10);

/// Who is at the lamp, as the voice counts it for whose session it is:
/// someone known counts at once when nobody was, or when the one counted
/// was last seen [`GONE_AFTER`] ago or more; a different known person only
/// after [`SOMEONE_ELSE_AFTER`] of being known with the one at the lamp
/// unseen; and nobody only after [`GONE_AFTER`]. It decides only whose
/// session it is: an exchange is the person's the eyes name as it is made
/// (`crate::thread::Thread::seen_now`).
#[derive(Default)]
pub struct Presence {
    who: Option<String>,
    seen_at: Option<Instant>,
    /// Someone else known, and since when, while the one at the lamp has
    /// not been seen.
    other: Option<(String, Instant)>,
}

impl Presence {
    /// What the known answer said now (`None`: nobody fresh), and who is at
    /// the lamp after it.
    pub fn seen(&mut self, known: Option<String>, now: Instant) -> Option<&str> {
        // The one counted, unseen this long, is gone, whether or not it
        // was read between: the second route reads only as a turn opens,
        // and never sees the 30 s between turns (the reviewer on #1100).
        let gone = self
            .seen_at
            .is_some_and(|at| now.saturating_duration_since(at) >= GONE_AFTER);
        match known {
            Some(who) if !gone && self.who.as_ref().is_some_and(|at| *at != who) => {
                match &self.other {
                    Some((other, since))
                        if *other == who
                            && now.saturating_duration_since(*since) >= SOMEONE_ELSE_AFTER =>
                    {
                        self.who = Some(who);
                        self.seen_at = Some(now);
                        self.other = None;
                    }
                    Some((other, _)) if *other == who => {}
                    _ => self.other = Some((who, now)),
                }
            }
            Some(who) => {
                self.who = Some(who);
                self.seen_at = Some(now);
                self.other = None;
            }
            None if gone => self.who = None,
            None => {}
        }
        self.who.as_deref()
    }
}

/// What a request is told when someone the lamp knows is at it, with their
/// role: the lamp's owner when the face's memory person is one of the
/// owner's ids (`person::owner_ids`, the same fact `services::owner_of`
/// acts on), else someone it knows who is not its owner. With no owner known
/// at all the role is left out, never guessed; so is "not its owner" in the
/// private room (`person::private_room`), where `services::owner_of` acts
/// for whoever speaks as the owner: there only the owner's own face is told
/// a role.
pub fn note(name: &str) -> String {
    let owners = crate::person::owner_ids();
    let owner = if owners.contains(&memory_person(name)) {
        Some(true)
    } else if owners.is_empty() || crate::person::private_room() {
        None
    } else {
        Some(false)
    };
    note_as(name, owner)
}

fn note_as(name: &str, owner: Option<bool>) -> String {
    match owner {
        Some(true) => format!(
            "(The person at the lamp now is {name}, the lamp's owner: you know their face.)"
        ),
        Some(false) => format!(
            "(The person at the lamp now is {name}, someone the lamp knows, not its owner: you know their face.)"
        ),
        None => format!("(The person at the lamp now is {name}: you know their face.)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observations_expire_from_source_age_without_renewal_on_reread() {
        let monotonic = Instant::now();
        let written = monotonic - Duration::from_secs(2);
        let left = FRESH - Duration::from_secs(2);
        let first = FaceObservation::from_source("Ann", written).unwrap();
        assert_eq!(first.valid_until(), monotonic + left);
        // Heard again later, the same write: the same expiry.
        let again = FaceObservation::from_source("Ann", written).unwrap();
        assert_eq!(first.valid_until(), again.valid_until());
        assert!(!again.is_fresh(monotonic + left));
        let named = |written| crate::eyes_known::Named {
            written,
            ..crate::eyes_known::Named::now("Ann", None, None)
        };
        assert!(FaceObservation::of_named(Some(&named(written))).is_some());
        assert!(FaceObservation::of_named(Some(&named(monotonic - FRESH))).is_none());
        for invalid in ["", "Ann\nBob"] {
            assert!(FaceObservation::from_source(invalid, monotonic).is_none());
        }
        // An id not of the eyes' shape is no observation, as a second line
        // that was no id was.
        let mut bad = named(monotonic);
        bad.id = Some("Sam".into());
        assert!(FaceObservation::of_named(Some(&bad)).is_none());
    }

    #[test]
    fn a_known_person_looking_away_is_still_there_and_another_counts_once_known_10_s() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut presence = Presence::default();
        assert_eq!(presence.seen(None, at(0)), None);
        assert_eq!(presence.seen(Some("a".into()), at(1)), Some("a"));
        // Looking away: still there until 30 s unseen.
        assert_eq!(presence.seen(None, at(5)), Some("a"));
        assert_eq!(presence.seen(None, at(30)), Some("a"));
        assert_eq!(presence.seen(Some("a".into()), at(31)), Some("a"));
        assert_eq!(presence.seen(None, at(60)), Some("a"));
        assert_eq!(presence.seen(None, at(61)), None);
        // Someone known counts as soon as the eyes know them when nobody was.
        assert_eq!(presence.seen(Some("a".into()), at(62)), Some("a"));
        // Someone else only once known 10 s with "a" unseen: a face flipping
        // between two names kept for it never counts as someone else.
        for second in [63, 66, 70, 72] {
            assert_eq!(presence.seen(Some("b".into()), at(second)), Some("a"));
        }
        assert_eq!(presence.seen(Some("a".into()), at(73)), Some("a"));
        assert_eq!(presence.seen(Some("b".into()), at(74)), Some("a"));
        assert_eq!(presence.seen(Some("b".into()), at(83)), Some("a"));
        assert_eq!(presence.seen(Some("b".into()), at(84)), Some("b"));
        // And "a" again, as someone else, only after 10 s.
        assert_eq!(presence.seen(Some("a".into()), at(85)), Some("b"));
        assert_eq!(presence.seen(Some("a".into()), at(95)), Some("a"));
        // The reviewer on #1100: read only as turns open, the one counted
        // last seen 30 s ago or more is gone, and someone else counts at
        // once. "b" at 3,600 s, an hour after "a".
        assert_eq!(presence.seen(Some("b".into()), at(95 + 3_600)), Some("b"));
        assert_eq!(presence.seen(Some("a".into()), at(95 + 3_629)), Some("b"));
        assert_eq!(presence.seen(Some("a".into()), at(95 + 3_630)), Some("a"));
    }

    #[test]
    fn the_known_name_counts_only_while_the_eyes_keep_it_fresh() {
        use crate::eyes_known as eyes;
        let path = std::env::temp_dir().join(format!("lamp-voice-known-{}", std::process::id()));
        assert_eq!(known_now(&path), None);
        eyes::name(&path, "Minh", None);
        assert_eq!(known_now(&path).as_deref(), Some("Minh"));
        eyes::age(&path, Duration::from_secs(10));
        assert_eq!(known_now(&path), None);
        eyes::name(&path, "Minh\u{7}", None);
        assert_eq!(known_now(&path), None);
        // The eyes' memory id beside the name (#2176): the name is read, and
        // an id that is not one is nothing.
        eyes::name(&path, "Minh", Some(&crate::remember::person_id("Sam")));
        assert_eq!(known_now(&path).as_deref(), Some("Minh"));
        eyes::name(&path, "Minh", Some("Sam"));
        assert_eq!(known_now(&path), None);
        eyes::nobody(&path);
        assert_eq!(known_now(&path), None);
        assert!(note("Minh").contains("Minh"));
        // The eyes are asked on their bus root, which `known_of` keys as it is.
        assert_eq!(
            known_of(Path::new("/run/pai-bus")),
            PathBuf::from("/run/pai-bus")
        );
    }

    #[test]
    fn a_name_given_is_told_from_talk_that_only_mentions_a_name() {
        for given in [
            "Hi Lamp, my name is Jim.",
            "My name's Jim.",
            "You can call me Jim.",
            "I'm Jim.",
            "Hello, I am Jim.",
            "I am called Jim.",
            // Curly apostrophes, as the service writes them too.
            "I\u{2019}m Jim.",
            "My name\u{2019}s Jim.",
            "Hi, my name is Jim, what's yours?",
            // The reviewer on #1057: the usual ways of asking to be
            // remembered give the name.
            "Remember, my name is Jim.",
            "Please remember my name is Jim.",
            "Don't forget, my name is Jim.",
            "You know my name is Jim.",
            "Can you call me Jim?",
            "Could you call me Jim from now on?",
            "Could you remember that my name is Jim?",
            "Do you remember my name is Jim?",
            // The reviewer on #1057 at 03:49: names given with no note.
            "Will you remember my name? It's Jim.",
            "This is Jim speaking.",
            "Hi Lamp, this is Jim here.",
            "Jim's my name.",
            "Jim is my name.",
            "My name? It is Jim.",
        ] {
            assert!(gives_a_name(given), "{given}");
        }
        for not in [
            "I'm tired.",
            "I am going home.",
            "Call me later.",
            "What is my name?",
            "Did Jim call?",
            "",
            // The reviewer on #1057: asking for the name, and capitalised
            // words that are no one's.
            "Do you know what my name is, Lamp?",
            "Tell me what my name is again.",
            "Why do you call me Jim?",
            "Did you call me Jim?",
            "I'm OK.",
            "I'm American.",
            "Call me Monday.",
            // "It's …" gives a name only where a name is spoken of.
            "It's Jim's turn.",
            "It's Monday.",
            "My name? It's a secret.",
            "What's my name? It's Monday.",
            "This is great.",
            "Is my name right?",
            // Ten and the reviewer on #1224: someone else introduced, or
            // named, or quoted; a place; the lamp's own name.
            "Lamp, this is Jim.",
            "This is Jim.",
            "Hey Lamp, this is Jim!",
            "Lamp, this is Jim. He sits next to me.",
            "Who is this? This is Jim.",
            "He said Jim is my name.",
            "He said \"Jim is my name.\"",
            "This is Hanoi.",
            "Lamp's my name.",
            "Lamp, this is Jim, my colleague.",
            "This is Jim from accounts.",
            "What's his name? It's Bob.",
            "Her name? It's Anna.",
            "What's your name? It's Lamp.",
            "That's my name.",
            "Who's my name for?",
        ] {
            assert!(!gives_a_name(not), "{not}");
        }
    }

    /// #2135: a line that ends opening a name, the name still to come, is
    /// told from one that gives it, asks about it, or ends.
    #[test]
    fn a_line_ending_before_its_name_is_told_apart() {
        for open in [
            "Hey Lamp, my name is",
            "Hey Lamp, my name is.",
            "Hey, Lamp. My name is",
            "My name's",
            "Hi, my name is, um,",
            "You can call me",
            "Lamp, just call me uh",
            "I'm called",
            "I am called",
            "The name is",
            "My name\u{2019}s",
            "Chào Lamp, tên tôi là",
            "Tôi tên là, ờ,",
            "Lamp ơi, gọi em là",
            "Hey Lamp, you can call me",
            "Can you remember? Call me",
        ] {
            assert!(opens_a_name(open), "{open}");
            assert!(!gives_a_name(open), "{open}");
        }
        for not in [
            "Hey Lamp, my name is Jim.",
            "Call me Jim.",
            "Do you know what my name is?",
            "Tell me what my name is.",
            "Can you call me?",
            "Don't call me.",
            "Yes, I am.",
            "I'm",
            "What's my name",
            "Remember my name.",
            "My name is Jim, and I'm",
            "Tên tôi là Lan.",
            "Tên bạn là gì?",
            "Can you call me",
            "Hey Lamp, could you call me.",
            "Please call me",
            "Lamp, will you call me",
            "",
        ] {
            assert!(!opens_a_name(not), "{not}");
        }
    }

    /// A plain ask to remember the speaker's
    /// own face or who they are, never a refusal or a question of what the
    /// lamp knows (reviewer-three's six lines on #3298 among them).
    #[test]
    fn an_ask_to_remember_is_their_own_face_and_never_a_question_or_a_no() {
        for asked in [
            "Lamp, remember my face, I'm Kess.",
            "Can you remember my face?",
            "Please remember me.",
            "Remember who I am.",
            "Hey Lamp, remember what I look like.",
            "Learn my face.",
            "Could you save my face?",
            "Please remember my name is Jim.",
            "I'm Kess. Remember my face.",
            "Lamp, could you please remember my face?",
            "Will you remember me? I'm Kess.",
        ] {
            assert!(asks_to_remember(asked), "{asked}");
        }
        for not in [
            "Do you remember me?",
            "Did you remember my face?",
            "Lamp, do you remember me?",
            "Have you remembered me?",
            "Don't remember my face.",
            "Never remember me.",
            "You don't remember me.",
            "I don't want you to remember my face, I'm Kess.",
            "Please don't ever remember me, I'm Kess.",
            "You shouldn't remember my face, I'm Kess.",
            "I'd rather you didn't remember me, I'm Kess.",
            "Do you still remember me? I'm Kess.",
            "Do you even remember my face? I'm Kess.",
            "Remember my face? No.",
            // The reviewer-lead's two P2s on #3298, and their neighbours.
            "You cannot remember my face, I'm Kess.",
            "You cant remember my face, I'm Kess.",
            "I didnt ask you to remember me, I'm Kess.",
            "She said remember my face, I'm Kess.",
            "He told me to remember my name.",
            "Help me remember my name tag.",
            "Remember me?",
            // An ask said another way is the model's, as before.
            "I want you to remember my face, I'm Kess.",
            "Keep my face, I'm Kess.",
            "Remember her face.",
            "Remember my friend.",
            "Remember to turn the light off.",
            "I remembered my keys.",
            // English only, as `gives_a_name` is.
            "Nhớ mặt tôi nhé.",
        ] {
            assert!(!asks_to_remember(not), "{not}");
        }
    }

    #[test]
    fn a_name_counts_only_when_the_person_said_it_or_spelled_it() {
        assert!(said_by_them("Jim", "Hi, my name is Jim."));
        assert!(said_by_them("Jim", "It's J-I-M."));
        assert!(said_by_them("Jim", "j i m"));
        assert!(said_by_them("Mary Ann", "I'm Mary Ann"));
        assert!(said_by_them("Jo", "Jo. Just Jo."));
        // Made up from words heard in another language, or only the lamp's.
        assert!(!said_by_them("B", "No, mi nombre es y la"));
        assert!(!said_by_them("Mary Ann", "I'm Mary"));
        assert!(!said_by_them("Jim", "Yes."));
        assert!(!said_by_them("  ", "Jim"));
        // The reviewer on #1057: letters split off a word are not spelled,
        // and a spelled run is the name, not a part of one.
        for (name, said) in [
            ("S", "It's cold."),
            ("M", "I'm tired."),
            ("D", "I'd like tea."),
            ("Ma", "I'm a teacher."),
            ("Im", "J I M"),
        ] {
            assert!(!said_by_them(name, said), "{name}: {said}");
        }
        assert!(said_by_them("Jim", "It\u{2019}s J I M."));
        // Reviewer-lead's P3 on #2275: a name of two words spelled as one
        // run counts, said or spelled, and a part of it spelled doesn't.
        assert!(said_by_them("Mary Ann", "M A R Y A N N."));
        assert!(spelled_by_them("Mary Ann", "It's M, A, R, Y, A, N, N."));
        assert!(spelled_by_them("Mary Ann", "M A R Y, A N N."));
        assert!(!spelled_by_them("Mary Ann", "Mary Ann."));
        assert!(!said_by_them("Mary Ann", "M A R Y."));
        assert!(!spelled_by_them("Mary Ann", "M A R Y A N."));
        // The reviewer on #1057: accents count for nothing, and "double N"
        // is two.
        for (name, said) in [
            ("Jose", "My name is José."),
            ("José", "It's J O S E."),
            ("Zoe", "I'm Zoë."),
            ("Ann", "A, double N."),
            ("Phương", "Tôi là Phuong."),
            // The reviewer's small gaps at 03:49: a letter and its mark
            // written apart (NFD), the comma below, and "double U".
            ("Đức", "I'm \u{110}u\u{31b}\u{301}c."),
            ("Duc", "I'm \u{110}u\u{31b}\u{301}c."),
            ("Ștefan", "I'm Stefan."),
            ("Ţara", "It's Țara."),
            ("Wu", "Double U, U."),
            ("Lee", "L, double E."),
        ] {
            assert!(said_by_them(name, said), "{name}: {said}");
        }
        assert!(!said_by_them("Anne", "A, double N."));
        assert!(!said_by_them("Uuu", "Double U, U."));
        assert_eq!(names_arguments(Some("checked")), [NAMES_FLAG]);
        assert!(names_arguments(Some("on")).is_empty());
        assert!(names_arguments(None).is_empty());
    }

    /// The first builder's three records of 16:46 on lamp-4ace (#1057 at
    /// 02:42), with made-up words in the same shapes.
    /// - D: a letter said three times spells no name but that letter.
    /// - E: "Hey, I'm Kesh Varo" while still correcting: agreed to only once
    ///   said back and agreed to ([`agreed_to`]), never on "No, Kess."
    #[test]
    fn the_three_names_of_16_46_are_refused_or_read_back() {
        assert!(!said_by_them("Qqq", "Q. Q. Q."));
        assert!(said_by_them("Q", "Q. Q. Q."));

        let still_correcting = Said {
            this: "No, Kess. K, E, S, S.".into(),
            before: vec![(
                "Hey, I'm Kesh Varo.".into(),
                "I know you as Qix. Shall I call you Kesh instead?".into(),
            )],
        };
        assert!(!agreed_to("Kesh", &still_correcting));
        let agreed = Said {
            this: "Yes.".into(),
            ..still_correcting.clone()
        };
        assert!(agreed_to("Kesh", &agreed));
    }

    /// The reviewer on #1057: ordinary yeses agree. A word that takes a yes
    /// back takes it back anywhere in the turn, but in a yes that holds one
    /// ("no problem"): Ten and the reviewer on #1208.
    #[test]
    fn a_yes_is_any_ordinary_one_and_any_no_takes_it_back() {
        for yes in [
            "Yes.",
            "Sure, no problem!",
            "Yes, no problem.",
            "Sure, why not?",
            "Yes, I don't mind.",
            "Of course.",
            "Absolutely.",
            "Please do.",
            "Go ahead.",
            "Uh-huh.",
            "That's it.",
            "That's right.",
            "Vâng.",
            "Dạ.",
            "Đúng rồi.",
            "Có.",
            "Được.",
            "No problem.",
        ] {
            assert!(agrees(yes), "{yes}");
        }
        for not in [
            "No, not yet.",
            "No, Kess. K, E, S, S.",
            "Not quite. Yes, K, E, S, S.",
            "Nope.",
            "That's not right.",
            "7",
            "Kess.",
            // Ten and the reviewer on #1208: a yes word, then a no.
            "Yeah, no, it's Kim.",
            "Yeah no.",
            "Yes, no wait, it's Kim.",
            "Right, not Jim, Kim.",
            "Of course not.",
            "Absolutely not.",
            "Sure, no.",
            "Okay, no, it's Kess.",
            "Yes and no.",
            "Dạ không.",
            "Dạ, không phải ạ.",
            "Vâng, không phải.",
            "Ừ, sai rồi.",
        ] {
            assert!(!agrees(not), "{not}");
        }
        // So "Yeah, no, Kim." keeps no misheard "Jim", nor puts it in place.
        let corrected = Said {
            this: "Yeah, no, Kim.".into(),
            before: vec![("My name is Jim.".into(), "Shall I call you Jim?".into())],
        };
        assert!(!agreed_to("Jim", &corrected));
    }

    /// The reviewer on #1208 at 04:40: a yes to the lamp's read-back holds
    /// nothing but yeses, the name and words that stand beside a yes. A
    /// correction with no "no" in it is asked about again.
    #[test]
    fn a_yes_to_the_read_back_holds_nothing_but_the_yes_and_the_name() {
        let to = |this: &str| Said {
            this: this.into(),
            before: vec![(
                "Hey, I'm Kesh.".into(),
                "I know you as A. Shall I call you Kesh instead?".into(),
            )],
        };
        for yes in [
            "Yes.",
            "Yes, please.",
            "Sure, that's fine.",
            "Yeah, call me Kesh.",
            "Yes, my name is Kesh.",
            "Dạ.",
            "Vâng ạ.",
            "Yes, I don't mind.",
            "Of course.",
            "Sure, no problem!",
            "Sure, why not.",
            // The reviewer's 05:12 on #1208: ordinary yeses asked again.
            "Yes, I do.",
            "Yes, do it.",
            "Sure, go for it.",
            "Yes, I'd like that.",
            "Yes, that would be great.",
            "Ừ, gọi tôi là Kesh.",
            "Đúng rồi, tên tôi là Kesh.",
        ] {
            assert!(agreed_to("Kesh", &to(yes)), "{yes}");
        }
        for not in [
            "Yes, but it's Kess.",
            "Okay, actually it's Kess.",
            "Sure, it's Kess though.",
            "No worries, it's actually Kess.",
            "No problem, but my name is Kess.",
            "Sure, why not Kess?",
            "Dạ, Kess ạ.",
            "Có lẽ.",
            "Yes, K, E, S, S.",
            // A yes said as a question (the reviewer's 05:12 on #1208).
            "Yes?",
            "Okay?",
            "Right?",
            "Dạ?",
            "Sure, why not?",
        ] {
            assert!(!agreed_to("Kesh", &to(not)), "{not}");
        }
    }

    /// The lamp-29e7 rename of 6 Nov (#5485), with made-up names: B known,
    /// asking to be called A. None is a plain yes by the word list
    /// ([`agreed_to`]).
    #[test]
    fn the_29e7_yeses_to_a_rename_are_refused_by_the_word_list() {
        let cases = [
            // 14:02:31, request 18, as heard.
            (
                "Can you call me Marisol?",
                "I know this face as Tove. Do you want me to know you as Marisol instead?",
                "Yes. please forgot the name Tove and Marisol, and this is my faith the face of Marisol.",
            ),
            // 14:03:28: the name and its spelling again.
            (
                "Yes. please forgot the name Tove and Marisol, and this is my faith the face of Marisol.",
                "This face is known to me as Tove. You want to be known as Marisol instead, is that right?",
                "Okay. One more time. I'm Marisol. M a r i s o l, and this is my face.",
            ),
            // 14:28:00, request 61: no call at all then.
            (
                "Okay. I want to change my name Can you call me Marisol instead?",
                "Marisol instead of Tove, is that right?",
                "Okay. Can you repeat my name again?",
            ),
            (
                "Can you call me Marisol instead?",
                "Marisol instead of Tove, is that right?",
                "Sure, go ahead, forget Tove.",
            ),
        ];
        for (asked, lamp, yes) in cases {
            let said = Said {
                this: yes.into(),
                before: vec![(asked.into(), lamp.into())],
            };
            assert!(!agreed_to("Marisol", &said), "{yes}");
        }
    }

    /// lamp-29e7 (29 Oct): the owner kept at setup is named by default only
    /// while the eyes still know them, asked each time; no eyes is no.
    #[test]
    fn the_owner_is_named_only_while_the_eyes_still_know_them() {
        let (socket, asked) = eyes(vec![
            serde_json::json!({"people": ["Robin", "Example Name"]}),
            serde_json::json!({"people": ["Robin"]}),
        ]);
        assert!(still_known(Some(&socket), "Example Name"));
        // Forgotten since: not named, at the very next ask.
        assert!(!still_known(Some(&socket), "Example Name"));
        assert_eq!(
            asked.join().unwrap(),
            vec![serde_json::json!({"list": true}); 2]
        );
        assert!(!still_known(None, "Example Name"));
    }

    /// Reviewer-two's P3 on #4290: the owner is refreshed off the reply's
    /// path, from the onboarding file's mark and the eyes' list.
    #[test]
    fn the_owner_is_kept_fresh_off_the_replys_path() {
        let (socket, _asked) = eyes(vec![
            serde_json::json!({"people": ["Example Name"]}),
            serde_json::json!({"people": ["Example Name"]}),
        ]);
        let file = socket.join("progress.json");
        std::fs::write(&file, r#"{"steps":{},"owner":"Example Name"}"#).unwrap();
        // Other tests' forgets share the count: a refresh they cut is tried again.
        for _ in 0..2 {
            refresh_owner(Some(&file), Some(&socket));
            if owner_now().is_some() {
                break;
            }
        }
        assert_eq!(owner_now().as_deref(), Some("Example Name"));
        // Forgotten: named no more at once, not at the next refresh.
        owner_forgotten();
        assert_eq!(owner_now(), None);
    }

    /// The Reviewer-lead's and Reviewer-two's P2 on #4290: an owner the
    /// eyes no longer know, removed in the app too, loses the mark for good;
    /// the eyes not answering keeps it; a name in another case is theirs.
    #[test]
    fn an_owner_the_eyes_no_longer_know_loses_the_mark_however_forgotten() {
        let (socket, _asked) = eyes(vec![
            serde_json::json!({"people": ["example name"]}),
            serde_json::json!({"people": ["Robin"]}),
        ]);
        let file = socket.join("progress.json");
        std::fs::write(&file, r#"{"steps":{},"owner":"Example Name"}"#).unwrap();
        let mailbox = crate::onboarding::mailbox_of(&file);
        let told = || std::fs::read_to_string(&mailbox).unwrap_or_default();
        refresh_owner(Some(&file), Some(&socket));
        assert_eq!(told(), "");
        refresh_owner(Some(&file), Some(&socket));
        assert_eq!(
            told(),
            "{\"face_forgotten\":true,\"owner\":\"Example Name\"}\n"
        );
        // No eyes to ask: nothing is told.
        std::fs::remove_file(&mailbox).unwrap();
        refresh_owner(Some(&file), Some(&socket.join("none")));
        assert_eq!(told(), "");
    }

    /// The owner given a new name through `pai-act`, which tells the voice nothing: the eyes keep their id under it, so
    /// the mark goes with them. Once nobody has that id they are forgotten, and somebody else's name, or an id never
    /// seen with the owner's own, moves nothing.
    #[test]
    fn the_owner_is_known_under_a_new_name_by_the_id_it_keeps() {
        let people = |list: &[(&str, &str)]| -> Value {
            let (names, ids): (Vec<_>, Vec<_>) = list.iter().copied().unzip();
            serde_json::json!({"people": names, "ids": ids})
        };
        let after = |answers: Vec<Value>| {
            let looks = answers.len();
            let (socket, asked) = eyes(answers);
            let file = socket.join("progress.json");
            std::fs::write(&file, r#"{"steps":{},"owner":"Name A"}"#).unwrap();
            for _ in 0..looks {
                refresh_owner(Some(&file), Some(&socket));
            }
            asked.join().unwrap();
            std::fs::read_to_string(crate::onboarding::mailbox_of(&file)).unwrap_or_default()
        };
        let known = people(&[("Name A", "id-1"), ("Visitor", "id-2")]);
        assert_eq!(
            after(vec![
                known.clone(),
                people(&[("Name B", "id-1"), ("Visitor", "id-2")])
            ]),
            "{\"owner_renamed\":{\"from\":\"Name A\",\"to\":\"Name B\"}}\n"
        );
        let gone = "{\"face_forgotten\":true,\"owner\":\"Name A\"}\n";
        assert_eq!(after(vec![known, people(&[("Rosa", "id-2")])]), gone);
        assert_eq!(after(vec![people(&[("Name B", "id-1")])]), gone);
    }

    /// The owner the voice names follows the owner's own rename at once,
    /// and only while it is still them. Tried on a value of its own:
    /// [`OWNER_NOW`] is shared with the other owner tests.
    #[test]
    fn the_owner_named_follows_their_own_rename() {
        let mut now = Some("original owner".to_owned());
        renamed_in(&mut now, "Original Owner", "Rosa");
        assert_eq!(now.as_deref(), Some("Rosa"));
        renamed_in(&mut now, "Original Owner", "Ines");
        assert_eq!(now.as_deref(), Some("Rosa"), "someone else's name stays");
        let mut none = None;
        renamed_in(&mut none, "Original Owner", "Rosa");
        assert_eq!(none, None, "a forgotten owner is not brought back");
    }

    /// A face `width` of the frame wide at `confidence`, square in a 4:3
    /// frame, as the eyes report it.
    /// lamp-74ff, 19 Nov 12:07:29: the owner (w0.07 h0.13 c0.90) and a
    /// tiny face far behind (w0.05 h0.08 c0.81). With `PAI_FACE_STICKY`
    /// the by-default name counts near faces only: one face, the owner
    /// named; two near faces, not. The read-backs' alone check still counts
    /// every face: the far one blocks it.
    #[test]
    fn a_tiny_far_face_counts_for_no_one_but_still_blocks_an_alone_read_back() {
        let face = |id: &str, width: f32, height: f32, confidence: f32| pai_msgs::Face {
            ymax: 0.2 + height,
            ..desk_face(id, width, confidence)
        };
        let look = |faces: Vec<pai_msgs::Face>| pai_msgs::Faces { faces };
        let far = look(vec![
            face("f1", 0.07, 0.13, 0.90),
            face("f2", 0.05, 0.08, 0.81),
        ]);
        for desk_only in [false, true] {
            assert_eq!(count_near_at_desk(&far, desk_only), 1, "{desk_only}");
        }

        // Off the sticky switch, every face: held back, as before.
        let all = count_at_desk(&far, false);
        assert_eq!(all, 2);

        // Two near faces: not named.
        let two = look(vec![
            face("f1", 0.07, 0.13, 0.90),
            face("f2", 0.08, 0.11, 0.85),
        ]);
        assert_eq!(count_near_at_desk(&two, false), 2);

        // The alone read-back counts every face (`most_faces_lately`): the
        // far face blocks it.
        let mut every = FacesLately::default();
        let mut nearly = FacesLately::default();
        let at = std::time::Instant::now();
        for seq in 0..2 {
            every.look(at, ("b".into(), seq), count_at_desk(&far, at_desk_only()));
            nearly.look(
                at,
                ("b".into(), seq),
                count_near_at_desk(&far, at_desk_only()),
            );
        }
        assert_eq!(nearly.most(at), Some(1));
        assert_ne!(
            every.most(at),
            Some(1),
            "not alone: the read-back is blocked"
        );
        assert!(!crate::services::alone_in(every.most(at), false));
    }

    fn desk_face(id: &str, width: f32, confidence: f32) -> pai_msgs::Face {
        pai_msgs::Face {
            pitch: None,
            looking: None,
            id: id.to_owned(),
            xmin: 0.3,
            ymin: 0.2,
            xmax: 0.3 + width,
            ymax: 0.2 + width * 4.0 / 3.0,
            confidence,
            yaw: None,
            facing: None,
            speaking: None,
            follows: None,
        }
    }

    fn desk_look(faces: &[(f32, f32)]) -> pai_msgs::Faces {
        pai_msgs::Faces {
            faces: faces
                .iter()
                .enumerate()
                .map(|(k, (width, confidence))| desk_face(&format!("f{k}"), *width, *confidence))
                .collect(),
        }
    }

    /// The a0ae name-forget report (2 Nov), the first builder's shape: the owner 0.09 to 0.19 of the
    /// frame wide at 0.80 to 0.92, beside faces 0.02 to 0.06 wide at 0.61
    /// to 0.78 that come and go, is one person in every look; a second
    /// person at the desk beside them is still two.
    #[test]
    fn only_faces_at_the_desk_are_people_at_the_lamp() {
        let count = |faces: &[(f32, f32)]| count_at_desk(&desk_look(faces), true);
        // The live sample's looks, and the ranges' other ends.
        let a0ae: [&[(f32, f32)]; 7] = [
            &[(0.15, 0.88)],
            &[(0.15, 0.88), (0.06, 0.67), (0.02, 0.61)],
            &[(0.13, 0.80), (0.06, 0.67)],
            &[(0.12, 0.87), (0.04, 0.78), (0.02, 0.61)],
            &[(0.19, 0.92), (0.06, 0.78), (0.03, 0.70)],
            &[(0.09, 0.80), (0.04, 0.78)],
            &[(0.09, 0.80), (0.06, 0.61), (0.02, 0.61)],
        ];
        for look in a0ae {
            assert_eq!(count(look), 1, "{look:?}");
        }
        // Churning through 3 s of looks: one person, so the owner is named.
        let at = std::time::Instant::now();
        let mut lately = FacesLately::default();
        for (k, look) in a0ae.iter().cycle().take(12).enumerate() {
            let faces = desk_look(look);
            lately.look_told(
                at + Duration::from_millis(250 * k as u64),
                ("b".into(), k as u64),
                count_at_desk(&faces, true),
                faces_told(&faces, true),
            );
        }
        let now = at + Duration::from_millis(2_900);
        assert_eq!(lately.most(now), Some(1));

        // Off, as before: the same looks are two people, and the name held.
        let mut before = FacesLately::default();
        for (k, look) in a0ae.iter().cycle().take(12).enumerate() {
            before.seen(
                at + Duration::from_millis(250 * k as u64),
                count_at_desk(&desk_look(look), false),
            );
        }
        assert_eq!(before.most(now), Some(3));

        // A guest far behind the owner who is the only voice: their face,
        // not counted, read speaking holds the name back (the
        // Reviewer-lead's P2 on #4987); the owner speaking, or a far face
        // read still, does not. Off, nothing is dropped, so never.
        let speaking = |look: &[(f32, f32)], who: usize, state: pai_msgs::SpeakingState| {
            let mut faces = desk_look(look);
            faces.faces[who].speaking = Some(pai_msgs::Speaking {
                state,
                score: 0.05,
                from: None,
            });
            faces
        };
        let guest = speaking(
            &[(0.15, 0.88), (0.07, 0.80)],
            1,
            pai_msgs::SpeakingState::Yes,
        );
        assert_eq!(count_at_desk(&guest, true), 1);
        assert!(speaking_not_at_desk(&guest, true));
        assert!(!speaking_not_at_desk(&guest, false));
        let owner_speaking = speaking(
            &[(0.15, 0.88), (0.07, 0.80)],
            0,
            pai_msgs::SpeakingState::Yes,
        );
        assert!(!speaking_not_at_desk(&owner_speaking, true));
        let guest_still = speaking(
            &[(0.15, 0.88), (0.07, 0.80)],
            1,
            pai_msgs::SpeakingState::No,
        );
        assert!(!speaking_not_at_desk(&guest_still, true));
        let mut heard = FacesLately::default();
        assert!(!heard.spoke_not_at_desk_since(at));
        heard.spoke_not_at_desk(at);
        heard.look(at, ("b".into(), 1), count_at_desk(&guest, true));
        let reply = at + Duration::from_secs(4);
        assert_eq!(heard.most(reply), None, "past the count's 3 s");
        assert!(heard.spoke_not_at_desk_since(reply));

        assert!(
            !heard
                .spoke_not_at_desk_since(at + SPOKE_NOT_AT_DESK_WITHIN + Duration::from_millis(1))
        );
        // Two people side by side at the desk: two, and the name held.
        assert_eq!(count(&[(0.14, 0.85), (0.12, 0.82)]), 2);
        assert_eq!(count(&[(0.14, 0.85), (0.12, 0.82), (0.03, 0.66)]), 2);
        // Someone well behind the owner, sure it is a face: not at the desk.
        assert_eq!(count(&[(0.15, 0.90), (0.06, 0.80)]), 1);
        // A near face the eyes are unsure of: not counted beside the owner;
        // alone, a look with a face never counts nobody.
        assert_eq!(count(&[(0.15, 0.88), (0.13, 0.65)]), 1);
        assert_eq!(count(&[(0.13, 0.65)]), 1);
        // The owner at an edge, 0.61 sure, alone: still one.
        assert_eq!(count(&[(0.093, 0.61)]), 1);
        // A large unsure misdetection never pushes the owner out.
        assert_eq!(count(&[(0.40, 0.60), (0.12, 0.85)]), 1);
        // No face, no person.
        assert_eq!(count(&[]), 0);
        // lamp-06c1's recording (3 Nov), by height: a same-size face beside
        // the owner (0.93 of their height, the weaker 0.78 sure) is two.
        let by_height = |faces: &[(f32, f32)]| {
            let look = pai_msgs::Faces {
                faces: faces
                    .iter()
                    .enumerate()
                    .map(|(k, (height, confidence))| pai_msgs::Face {
                        ymax: 0.1 + height,
                        ymin: 0.1,
                        ..desk_face(&format!("f{k}"), 0.1, *confidence)
                    })
                    .collect(),
            };
            count_at_desk(&look, true)
        };
        assert_eq!(by_height(&[(0.177, 0.90), (0.165, 0.78)]), 2);
        // A face 0.55 of the owner's height at 0.84: not at the desk.
        assert_eq!(by_height(&[(0.177, 0.91), (0.098, 0.84)]), 1);
        // A giant false box (0.85 to 0.97 tall at 0.61 to 0.81, the arm
        // moving) never knocks the owner out: unsure, it is dropped; sure,
        // it is never the reference, so the owner still counts.
        let giant = |confidence: f32| {
            let faces = pai_msgs::Faces {
                faces: vec![
                    pai_msgs::Face {
                        xmin: 0.03,
                        xmax: 0.53,
                        ymin: 0.02,
                        ymax: 0.93,
                        ..desk_face("f10", 0.5, confidence)
                    },
                    pai_msgs::Face {
                        ymin: 0.5,
                        ymax: 0.67,
                        ..desk_face("f14", 0.10, 0.88)
                    },
                ],
            };
            at_desk(&faces.faces, true)
        };
        assert_eq!(giant(0.61), [false, true]);
        assert_eq!(giant(0.81), [true, true]);
        // Off: every face the eyes report, as `faces.len()`.
        for look in a0ae {
            assert_eq!(count_at_desk(&desk_look(look), false), look.len());
        }
        assert_eq!(count_at_desk(&desk_look(&[(0.13, 0.65)]), false), 1);
        // The eyes' list is never changed.
        let faces = desk_look(&[(0.15, 0.88), (0.02, 0.61)]);
        let kept = faces.clone();
        let _ = count_at_desk(&faces, true);
        assert_eq!(faces, kept);
    }

    /// The decision line's sizes: counted faces first, dropped ones after,
    /// sizes and confidence only (no id, no place in the picture).
    #[test]
    fn the_faces_told_are_sizes_only() {
        let faces = desk_look(&[(0.15, 0.88), (0.06, 0.67)]);
        let told = faces_told(&faces, true);
        assert_eq!(told, "counted w0.15 h0.20 c0.88; dropped w0.06 h0.08 c0.67");
        assert!(!told.contains("f0") && !told.contains("f1"), "{told}");
        assert_eq!(
            faces_told(&faces, false),
            "counted w0.15 h0.20 c0.88, w0.06 h0.08 c0.67; dropped none"
        );
        // Told with the switch on, or when a face was dropped; off, the
        // decision line reads as before (the Reviewer-lead's P3 on #4987).
        assert!(faces_worth_telling(&told, true));
        assert!(faces_worth_telling(&told, false));
        let off = faces_told(&faces, false);
        assert!(!faces_worth_telling(&off, false));
        assert!(faces_worth_telling(&off, true));
        assert!(!faces_worth_telling("", true));
        let mut lately = FacesLately::default();
        let at = std::time::Instant::now();
        assert_eq!(lately.most_told(at), "");
        lately.look_told(at, ("b".into(), 1), 1, told.clone());
        assert_eq!(lately.most_told(at), told);
    }

    /// lamp-52e6, 29 Oct 13:03: one look that missed a face among two in
    /// view never makes them one; the owner looking away is still none.
    #[test]
    fn the_most_faces_of_the_last_seconds_count_not_one_look() {
        let at = std::time::Instant::now();
        let mut lately = FacesLately::default();
        assert_eq!(lately.most(at), None);
        lately.seen(at, 2);
        assert_eq!(lately.most(at), Some(2), "one look alone counts");
        lately.seen(at + Duration::from_millis(250), 0);
        lately.seen(at + Duration::from_millis(500), 2);
        assert_eq!(lately.most(at + Duration::from_millis(600)), Some(2));
        // One look read three times is one look: a spurious second face
        // in it alone is still one person.
        let mut read = FacesLately::default();
        read.look(at, ("b".into(), 1), 1);
        for k in 1..4 {
            read.look(at + Duration::from_millis(100 * k), ("b".into(), 2), 2);
        }
        read.look(at + Duration::from_millis(500), ("b".into(), 3), 1);
        assert_eq!(read.most(at + Duration::from_secs(1)), Some(1));
        // One spurious second face among looks of one: one person.
        let mut one = FacesLately::default();
        for (k, faces) in [1, 1, 2, 1].into_iter().enumerate() {
            one.seen(at + Duration::from_millis(250 * k as u64), faces);
        }
        assert_eq!(one.most(at + Duration::from_secs(1)), Some(1));
        // Past the window: the newest look alone.
        lately.seen(at + Duration::from_secs(4), 0);
        assert_eq!(lately.most(at + Duration::from_secs(4)), Some(0));
        assert_eq!(lately.most(at + Duration::from_secs(8)), None);
    }

    /// lamp-29e7, 29 Oct (#4118): eyes reached but too busy to answer in
    /// time take nothing back; eyes nobody can reach (stopped, crashed), or
    /// no eyes at all, name no owner (the Reviewer-lead's P2 on #4325).
    #[test]
    fn the_owner_stands_while_the_eyes_are_slow_and_goes_while_they_are_down() {
        let dir = std::env::temp_dir().join(format!("owner-unanswered-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("progress.json");
        std::fs::write(&file, r#"{"steps":{},"owner":"Example Name"}"#).unwrap();
        // Slow: eyes on the bus that take the ask and never answer.
        let (slow, _) = crate::eyes_bus::test_eyes(|_| None);
        // Other tests' forgets share the count: a refresh they cut is tried again.
        for _ in 0..3 {
            refresh_owner(Some(&file), Some(&slow));
            if owner_now().is_some() {
                break;
            }
        }
        assert_eq!(owner_now().as_deref(), Some("Example Name"));
        assert!(
            !crate::onboarding::mailbox_of(&file).exists(),
            "nothing is forgotten"
        );
        // Down: a bus nobody serves the eyes on, then no eyes at all.
        for socket in [Some(dir.join("down")), None] {
            for _ in 0..3 {
                refresh_owner(Some(&file), socket.as_deref());
                if owner_now().is_none() {
                    break;
                }
            }
            assert_eq!(owner_now(), None, "{socket:?}");
            assert!(
                !crate::onboarding::mailbox_of(&file).exists(),
                "the mark is kept"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&slow);
    }

    /// lamp-52e6, 29 Oct 16:49 (#4118): a name renewed every 2–3 s still
    /// names its person at 5 s, as `known_now`'s [`FRESH`] does not; one
    /// past [`KNOWN_LATELY`], or none, names nobody.
    #[test]
    fn the_known_name_counts_for_the_by_default_rule_a_few_seconds_old() {
        let path = std::env::temp_dir().join(format!("known-lately-{}", std::process::id()));
        assert_eq!(known_lately(&path), None);
        crate::eyes_known::name(&path, "Example Name", None);
        let aged = |seconds| crate::eyes_known::age(&path, Duration::from_secs(seconds));
        aged(5);
        assert_eq!(known_now(&path), None, "the FRESH read misses it");
        assert_eq!(known_lately(&path).as_deref(), Some("Example Name"));
        aged(KNOWN_LATELY.as_secs() + 2);
        assert_eq!(known_lately(&path), None);
    }

    /// The eyes stand-in on a bus of their own (#10152): what each request
    /// sent, and the answer it gives to each; the bus root is their address.
    fn eyes(answers: Vec<Value>) -> (PathBuf, std::thread::JoinHandle<Vec<Value>>) {
        let root = pai_ipc::eyes_who::test_root();
        let asked = pai_ipc::eyes_who::fake_eyes(&root, "pai-voice.service", answers);
        (root, asked)
    }

    /// #5564 (lamp-3e83, 6 Nov): a spelled name came back to the person as
    /// letters, "Jane or J-A-N-E?". A name written as its letters is the
    /// word they make, properly cased; a name that is not only letters, and
    /// initials of two, stay as they are.
    #[test]
    fn a_name_written_as_its_letters_is_the_word_they_make() {
        for (name, word) in [
            ("J-A-N-E", "Jane"),
            ("J A N E.", "Jane"),
            ("j.a.n.e.", "Jane"),
            ("L, O, R, E, N", "Loren"),
            ("A double N", "Ann"),
        ] {
            assert_eq!(letters_as_word(name).as_deref(), Some(word), "{name}");
        }
        for name in [
            "Jane",
            "Mary Ann",
            "A J",
            "T.J.",
            "Q Q Q",
            "Jane J-A-N-E",
            "",
        ] {
            assert_eq!(letters_as_word(name), None, "{name}");
        }
    }

    /// #5564: the walk's script asks for a spelling only when the name was
    /// missed or said to be wrong, once, and says the name it spells.
    #[test]
    fn the_walks_script_asks_for_a_spelling_once_and_says_the_name_it_spells() {
        // The walk's own script (`skills/onboarding/skill.toml`): after its
        // read-back (#5532), a spelling only when the name was missed or
        // said to be wrong, once, and the name it spells said back.
        const SCRIPT: &str = include_str!("../../../../skills/onboarding/skill.toml");
        let who = SCRIPT
            .split("[onboarding.steps.who_you_are]")
            .nth(1)
            .and_then(|step| step.split("\n[").next())
            .expect("who_you_are");
        const ONCE: &str = " and wait for their answer. Ask to spell it only if it's wrong or missed, once; then say the name it spells, as a word. Only after a clear yes to their name";
        for mode in ["first = ", "reoffer = "] {
            let note = who
                .lines()
                .find(|line| line.starts_with(mode))
                .expect("who_you_are's note");
            assert!(note.contains(ONCE), "{note}");
        }
        assert!(crate::onboarding::WHO_NOTE.contains(ONCE));
    }

    /// A rename's yes keeps the strict words ([`agreed_to`]): the face save's
    /// own ask in it isn't one (stable 10226, lamp-52e6, 5 Nov 11:28).
    #[test]
    fn a_yes_that_asks_for_the_save_is_no_yes_to_a_rename() {
        const HEARD: &str = "Hey, Lamp. My name is Henry. Please remember my face.";
        const READ_BACK: &str =
            "I'll take a look at you, Henry, so I know you next time. Henry, did I get that right?";
        let after = |lamp: &str, this: &str| Said {
            this: this.into(),
            before: vec![(HEARD.into(), lamp.into())],
        };
        assert!(!agreed_to(
            "Henry",
            &after(READ_BACK, "Yes. That's right. Please remember my face.")
        ));
    }

    /// The verdict of a face save held for the read-back, on the yes after it:
    /// a yes, plain or with the save's ask, runs it; a correction or a
    /// read-back folded into the face question drops it (lamp-52e6, #5391).
    #[test]
    fn a_held_save_runs_on_the_yes_to_the_read_back() {
        use HeldSaveVerdict::{Drops, Runs, Waits};
        const HEARD: &str = "My name is Walter.";
        const READ_BACK: &str = "Walter. Have I got that right?";
        let after = |lamp: &str, this: &str| Said {
            this: this.into(),
            before: vec![(HEARD.into(), lamp.into())],
        };
        // The hold is judged only on the turn after the refused call, so
        // the name line itself is never judged.
        for (lamp, this, verdict) in [
            // (a) and (b): a yes, plain or with the save's ask.
            (READ_BACK, "Yes, that's my name.", Runs),
            (
                READ_BACK,
                "Yes. That's right. Please remember my face.",
                Runs,
            ),
            // (c) A correction, a spelling, a no.
            (READ_BACK, "No, it's Walt.", Drops),
            (READ_BACK, "W A L T.", Drops),
            (READ_BACK, "No.", Drops),
            // (e) The read-back folded into the face question (El's #5159).
            (
                "Nice to meet you, Walter! May I remember your face?",
                "Yes.",
                Drops,
            ),
            // Something else asked: it waits.
            ("What would you like me to call the room?", "Hmm.", Waits),
        ] {
            assert_eq!(
                held_save_verdict("Walter", &after(lamp, this)),
                verdict,
                "{lamp} / {this}"
            );
        }
        // A name the model gave as letters is held raw and judged as the
        // word: "Jane, did I get that right?" and a yes runs it (Fifth's
        // P2 on #5580), and a no still drops it.
        for heard in ["My name is Jane.", "J A N E."] {
            for (name, this, verdict) in [
                ("J-A-N-E", "Yes.", Runs),
                ("J A N E", "Yes, that's right.", Runs),
                ("j.a.n.e.", "Yes.", Runs),
                ("J-A-N-E", "No.", Drops),
            ] {
                let said = Said {
                    this: this.into(),
                    before: vec![(heard.into(), "Jane, did I get that right?".into())],
                };
                assert_eq!(
                    held_save_verdict(name, &said),
                    verdict,
                    "{heard} / {name} / {this}"
                );
            }
        }
    }

    /// #2176 row 3: with the stable id on, a renamed person's memory is the
    /// id the eyes keep beside the new name, their old name's; a file of the
    /// name alone (a person from before, or the stable id off) keys it on
    /// `person_id` of the name, as before; off, an id is never used.
    #[test]
    fn whose_memory_is_the_eyes_id_with_the_stable_id_else_the_names() {
        use crate::remember::person_id;
        let minh = person_id("Minh");
        // Renamed Minh to Sam: Sam's memory is Minh's.
        assert_eq!(person_of("Sam", Some(&minh), true), minh);
        // An old record, no id: unchanged.
        assert_eq!(person_of("Lan", None, true), person_id("Lan"));
        // Off: the name's, whatever the file says.
        assert_eq!(person_of("Sam", Some(&minh), false), person_id("Sam"));
        // Not an id: the name's.
        assert_eq!(person_of("Sam", Some("../x"), true), person_id("Sam"));
        // A name the voice holds resolves to the id it was read with.
        let mut seen = SeenIds::default();
        seen.note("Sam", Some(&minh));
        assert_eq!(seen.person("sam", true), minh);
        assert_eq!(seen.person("Sam", false), person_id("Sam"));
        seen.note("Sam", None);
        assert_eq!(seen.person("Sam", true), person_id("Sam"));
        // The observation itself, read from the eyes' answer.
        let path = std::env::temp_dir().join(format!("lamp-voice-known-id-{}", std::process::id()));
        crate::eyes_known::name(&path, "Sam", Some(&minh));
        let observation = FaceObservation::read(&path).unwrap();
        assert_eq!(observation.name(), "Sam");
        assert_eq!(
            person_of(observation.name(), observation.id.as_deref(), true),
            minh
        );
        // Off (no PAI_MEMORY_STABLE_ID in tests): the name's, as before.
        assert_eq!(observation.person(), person_id("Sam"));
        crate::eyes_known::nobody(&path);
    }

    /// The voice follows the eyes (#2176): when its own switch and the eyes'
    /// id line differ, it says so once, with no name and no id, and uses no
    /// ids; when they agree it says nothing.
    #[test]
    fn a_switch_apart_from_the_eyes_is_said_once_and_uses_no_ids() {
        use crate::remember::person_id;
        use std::sync::atomic::AtomicBool;
        let said = AtomicBool::new(false);
        assert_eq!(disagreement(true, true, &said), None);
        assert_eq!(disagreement(false, false, &said), None);
        let line = disagreement(false, true, &said).unwrap();
        assert!(
            line.starts_with("pai-voice: ") && line.contains("off here"),
            "{line}"
        );
        assert!(!line["pai-voice: ".len()..].contains("p-"), "{line}");
        assert_eq!(disagreement(false, true, &said), None, "once");
        assert_eq!(disagreement(true, false, &said), None, "once in all");
        let said = AtomicBool::new(false);
        let line = disagreement(true, false, &said).unwrap();
        assert!(
            line.contains("on here") && line.contains("no ids"),
            "{line}"
        );
        // Apart, no ids: on with no id, or off with one, is the name's.
        let minh = person_id("Minh");
        assert_eq!(person_of("Sam", None, true), person_id("Sam"));
        assert_eq!(person_of("Sam", Some(&minh), false), person_id("Sam"));
    }

    /// The first builder's HOLD on #5700: a setup face save run with no
    /// model call needs a yes to the face, never the name's yes alone.
    #[test]
    fn a_face_is_agreed_only_by_a_yes_to_the_face() {
        const READ_BACK: &str = "Walter, did I get that right?";
        const FACE: &str = "May I remember your face, so I know you next time?";
        let window = |exchanges: &[(&str, &str)], this: &str| Said {
            this: this.into(),
            before: exchanges
                .iter()
                .map(|(person, lamp)| ((*person).into(), (*lamp).into()))
                .collect(),
        };
        // The name's yes alone is no yes to the face.
        let said = window(&[("Name is Walter.", READ_BACK)], "Yes. That's my name.");
        assert!(!face_agreed("Walter", &said));
        assert_eq!(face_agreed_name(&said), None);
        // A yes to the name that asks for the face itself is.
        let said = window(
            &[("Name is Walter.", READ_BACK)],
            "Yes. Please remember my face.",
        );
        assert_eq!(face_agreed_name(&said).as_deref(), Some("Walter"));
        // So is a plain yes to the face question after the name's yes, with
        // the name in it or not, in English or Vietnamese.
        for face in [
            FACE,
            "Walter, may I remember your face?",
            "M\u{ec}nh nh\u{1edb} khu\u{f4}n m\u{1eb7}t b\u{1ea1}n \u{111}\u{1b0}\u{1ee3}c kh\u{f4}ng?",
        ] {
            let said = window(
                &[
                    ("Name is Walter.", READ_BACK),
                    ("Yes. That's my name.", face),
                ],
                "Yes.",
            );
            assert_eq!(face_agreed_name(&said).as_deref(), Some("Walter"), "{face}");
        }
        // A no, a hedge or a question to it; the face question with no yes
        // to the name before it, or after a correction; a line that only
        // says it will look.
        let asked = [
            ("Name is Walter.", READ_BACK),
            ("Yes. That's my name.", FACE),
        ];
        for (exchanges, this) in [
            (&asked[..], "No."),
            (&asked[..], "Not now."),
            (&asked[..], "What for?"),
            (
                &[(
                    "Name is Walter.",
                    "Nice to meet you, Walter! May I remember your face?",
                )][..],
                "Yes.",
            ),
            (
                &[("Name is Walter.", READ_BACK), ("No, it's Walt.", FACE)][..],
                "Yes.",
            ),
            (
                &[
                    ("Name is Walter.", READ_BACK),
                    (
                        "Yes. That's my name.",
                        "Now I'll take a quick look so I know your face.",
                    ),
                ][..],
                "Okay.",
            ),
        ] {
            assert_eq!(face_agreed_name(&window(exchanges, this)), None, "{this}");
        }
    }

    /// Fourteen's HOLD on #5720: a yes to a line that asks NOT to keep the
    /// face is no yes to the face, nor is a yes to a line that asks no leave.
    #[test]
    fn a_yes_to_a_face_question_turned_round_keeps_nothing() {
        for face in [
            "Would you rather I didn't remember your face?",
            "I won't remember your face unless you want me to. Is that okay?",
            "Shall I not remember your face?",
            "Do you want me to forget your face, rather than remember it?",
            "I can't remember your face yet. Should I just call you Walter?",
            "May I remember your face, or would you rather I didn't?",
            "M\u{ec}nh kh\u{f4}ng nh\u{1edb} khu\u{f4}n m\u{1eb7}t b\u{1ea1}n nh\u{e9}?",
            "\u{110}\u{1eeb}ng nh\u{1edb} khu\u{f4}n m\u{1eb7}t m\u{ec}nh nh\u{e9}?",
            // Fourteen's second HOLD: "remember" with something else
            // than the face, or a choice.
            "May I remember just your name, without your face?",
            "May I remember your name, but skip your face?",
            "Can I remember your voice only, no face?",
            "Should I remember your name or your face?",
            "Should I remember your face or your name?",
            "M\u{ec}nh nh\u{1edb} t\u{ea}n th\u{f4}i, kh\u{f4}ng nh\u{1edb} khu\u{f4}n m\u{1eb7}t nh\u{e9}?",
            "M\u{ec}nh nh\u{1edb} khu\u{f4}n m\u{1eb7}t hay t\u{ea}n b\u{1ea1}n?",
        ] {
            let said = Said {
                this: "Yes.".into(),
                before: vec![
                    (
                        "Name is Walter.".into(),
                        "Walter, did I get that right?".into(),
                    ),
                    ("Yes. That's my name.".into(), face.into()),
                ],
            };
            assert_eq!(face_agreed_name(&said), None, "{face}");
        }
        for face in [
            "One more thing: may I remember your face now, so I can remember things for you?",
            "Do you want me to remember your face?",
            "M\u{ec}nh c\u{f3} th\u{1ec3} nh\u{1edb} khu\u{f4}n m\u{1eb7}t b\u{1ea1}n kh\u{f4}ng?",
            "M\u{ec}nh nh\u{1edb} khu\u{f4}n m\u{1eb7}t b\u{1ea1}n \u{111}\u{1b0}\u{1ee3}c kh\u{f4}ng, \u{111}\u{1ec3} l\u{1ea7}n sau nh\u{1ead}n ra b\u{1ea1}n?",
            "May I remember your face, so I know you next time?",
            "Nice to meet you, Henry! May I remember your face?",
        ] {
            assert!(asks_for_the_face(face), "{face}");
        }
    }

    /// Kai, 18 Dec: the owner, face placed, asked "am I your owner?" and the
    /// lamp was not sure; the note named them but never their role. The
    /// owner's face is told the role, another known face is told it is not
    /// the owner, and with no owner known the role is left out. Made-up names.
    #[test]
    fn the_known_face_note_says_whether_they_are_the_owner() {
        // No typed name from this shell's `PAI_PERSON_NAME`.
        crate::person::set_for_test(Some("/no-typed-name-for-this-test".into()));
        crate::person::set_private_room_for_test(Some(false));
        owner_for_test(Some(Some("Pippa".into())));
        assert_eq!(
            note("Pippa"),
            "(The person at the lamp now is Pippa, the lamp's owner: you know their face.)"
        );
        assert_eq!(
            note("Tom"),
            "(The person at the lamp now is Tom, someone the lamp knows, not its owner: you know their face.)"
        );
        // The private room acts for whoever speaks as the owner: the owner's
        // face is still told the role, anyone else none.
        crate::person::set_private_room_for_test(Some(true));
        assert_eq!(
            note("Pippa"),
            "(The person at the lamp now is Pippa, the lamp's owner: you know their face.)"
        );
        assert_eq!(
            note("Tom"),
            "(The person at the lamp now is Tom: you know their face.)"
        );
        crate::person::set_private_room_for_test(Some(false));
        owner_for_test(Some(None));
        assert_eq!(
            note("Pippa"),
            "(The person at the lamp now is Pippa: you know their face.)"
        );
        owner_for_test(None);
        crate::person::set_private_room_for_test(None);
        crate::person::set_for_test(None);
    }
}

#[cfg(test)]
pub(crate) fn refresh_owner_for_test(file: &Path, socket: &Path) {
    refresh_owner(Some(file), Some(socket));
}

#[cfg(test)]
#[path = "known_faces/owner_presence_tests.rs"]
mod owner_presence_tests;
