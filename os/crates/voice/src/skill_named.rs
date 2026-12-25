//! A heard line that plainly asks for an installed skill by its name calls
//! that skill's function in code, on the second route; the model only
//! words the answer (#6772, the lead's rule on #6071). Off unless
//! [`ENVIRONMENT`] is `on`. On lamp-52e6 at 12587 (Seventh's photo-booth
//! row on #6413) the pushed `photo-booth` skill was on and offered, one of 48 functions, and "photo booth" was
//! answered "I'm Lamp — I don't have a camera, so I can't take photos…"
//! with no call: the model's own idea of what the lamp can do stood over a
//! skill that was installed and offered. Asked by its name, a skill is no
//! longer the model's to decide on: it runs, as the heard words read a
//! skill back in code (#6619, [`crate::make_skill_local::read_back_heard`]).
//!
//! How it runs: round 1 is that call, not the model's, and goes the way a
//! model's round-1 call goes (`second_provider::answer`): the rule's hold,
//! the Policy's for a spoken turn (`PAI_POLICY_HOLDS_ACTIONS`, which ends
//! the turn held and runs nothing), the pause's grace, the turn's runner, a
//! recording offered, and what the skill's answer asks for after it (a look,
//! a search walked on). The model words its result in round 2.
//!
//! Which skills: those the lamp's skills offer the voice
//! ([`crate::tools::skill_tools`], through `use_skill` as it offers them
//! when it is on), but never a core skill's: the lamp's own skills are
//! told whole to the model and asked by their own words, some with a
//! choice the model makes (which scene, which dance), and
//! the skill ask forces them ([`crate::tools::skill_asked`]). A skill
//! installed from the Store, pushed from a computer or made at the lamp is
//! the one the model talks itself out of. Only a skill that takes no choice
//! and no yes-or-no: one that does ("white noise", rain or ocean) is the
//! model's, which gives it one.
//!
//! Which lines: the skill's function's name said as words in a row,
//! loosely (`photo_booth` as "photo booth" or "photobooth", a number as a
//! word or a digit, [`crate::made_skill::name_digits`]), and nothing else
//! but what is said around a plain ask: a greeting, the lamp's name, a
//! "please" ([`crate::tools::skill_asked`]'s `AROUND`, but never "wait",
//! which may be a person stopping: [`NOT_AROUND`]), a filler ("um",
//! [`FILLERS`]), a request before it
//! ("can you", "start", "I want", its `REQUESTS`), or a word that asks to
//! run it ([`RUNS`]: "run", "use", "open", "try", "skill"). Any other word
//! leaves the line to the model, as before: a question about the skill
//! ("what does photo booth use?", which #6619 reads back), a no ("don't
//! run photo booth"), something about it ("I loved the photo booth"), and
//! a line that names no skill ("is there a camera in here?"). A missed
//! line only means the model answers as it did; a wrong one runs a skill
//! nobody asked for. Two skills named, none.
//!
//! "Take a photo" names no skill, so a skill may give the phrases that ask
//! for it: `asks` in its skill.toml (#6772's second part, the first
//! builder's ruling on #6059), which the tools file carries beside its tool
//! ([`crate::tools::skill_asks`]). An ask is matched as the name is, whole,
//! with the same words around it, and runs the same way: "take a photo"
//! runs the photo booth that asks it, and "Lamp, can you play some relaxing
//! music?" the relaxing music. A phrase two skills give runs neither, and
//! one that holds another installed skill's name (core and with a choice
//! included: "light scene", "dance for me") is dropped; the names still run.
//! With `PAI_MADE_SKILL_ASKS` on, a phrase two skills give, one of them
//! made on the lamp, still runs neither, but the lamp says so, naming each
//! ([`SHARED`], the first builder's answer 2 on #7249), so the person
//! knows which to make again with other words.
//!
//! An ask never takes ordinary speech (Thirteen's P1 and P2s and the
//! Reviewer-lead's P2 on #6842): [`ask_refused`] refuses, as pai-skills
//! loads a skill and again here, a phrase with a negation or a question
//! word ("not now", "what time is it"), a stop ("stop it"), the lamp's own
//! words for what it does itself ("turn off the light", "good night",
//! "remind me in ten minutes", the first-round rules' phrases:
//! `PAI_MEMORY_KEEP_ASKED`, `PAI_SCHEDULE_ASKED`, `PAI_REMINDERS_ASKED`,
//! `tools::skill_asked`), or only words said around an ask ("hey lamp").
//! Whether a line means yes is never judged by a word list (the owner's
//! ruling on #6842): while the lamp waits for an answer (its last words
//! asked something, or a read-back, a confirm or a held yes of any kind
//! waits), no line is read for a skill at all, and the model reads it in
//! context (`second_provider`'s `lamp_awaits_answer`).
//! After an exact miss, a whole declared ask is also allowed with one
//! conservative transcription difference (always on). Two different candidate skills never start by this rule.
use crate::known_faces::lower_words;
use crate::tools::skill_asked::{AROUND, REQUESTS, phrase_at};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Only the exact value `on`; off unless set. The second route alone.
pub const ENVIRONMENT: &str = "PAI_SKILL_NAMED";

/// Whether the switch is on.
pub fn on() -> bool {
    pai_env::var(ENVIRONMENT).ok().as_deref() == Some("on")
}

/// What a skill made on the lamp is known by among the functions matched
/// ([`functions`], with `PAI_MADE_SKILL_ASKS` on): a made skill has no
/// function of its own, so its `asks` (the tools file's `made_asks`,
/// [`crate::tools::made_skill_asks`]) run it through the run-now path
/// ([`call`]: `make_skill` with `run`, [`crate::made_run`]), and so does
/// its name, held as its asks are (the owner, 19 Nov: "a skill must be
/// called by its exact name"; pai-skills lists one with no asks by its
/// name with none).
pub const MADE: &str = "made:";

/// The removed switch of the speech hints and whole-line near matching of
/// declared asks (always on since 11 Dec), kept as the name the
/// coordinator passes on.
pub const SPEECH_ENVIRONMENT: &str = "PAI_SKILL_ASK_SPEECH";

/// Always on: the switch was removed (it was on unless set `off`). Kept for
/// the second route's key terms.
pub(crate) fn speech_on() -> bool {
    true
}

mod speech;

/// The id round 1's call is given when the heard words named its skill:
/// the round's call loop knows it by it.
pub const CALL_ID: &str = "skill_named_by_words";

/// Of `AROUND`'s words, those that never go around a skill's name here:
/// "Photo booth, wait" and "wait, photo booth" may be a person stopping or
/// changing their mind, so such a line is the model's (Twelve's P2 4 on
/// #6782). A skill named "wait" is still never matched ([`plain_word`]).
pub const NOT_AROUND: &[&str] = &["wait"];

/// Fillers a spoken line may hold anywhere around a skill's name or ask,
/// as the words `AROUND` it are: "um, daily brief now" (the lead's live
/// test, 19 Nov). Sounds, never words with a meaning of their own, so no
/// yes or no is read from them.
pub const FILLERS: &[&str] = &["um", "umm", "uh", "uhm", "er", "erm", "hmm"];

/// Words a line that names a skill may hold anywhere besides those
/// `AROUND` it: what asks to run a skill, and the skill itself ("run the
/// photo booth skill", "use your photo booth", "photo booth for me").
pub const RUNS: &[&[&str]] = &[
    &["run"],
    &["use"],
    &["open"],
    &["launch"],
    &["try"],
    &["skill"],
    &["your"],
    &["for", "me"],
    &["for", "us"],
];

/// The most words a skill's name or one of its asks is said in: an ask is
/// at most 8 (pai-skills' `ASK_WORDS`).
const NAME_WORDS: usize = 8;

/// A heard line longer than this is never a plain ask for a skill by its
/// name: no skills' file is read for it.
const MOST_WORDS: usize = 16;

/// A function's name as it is matched: number words as digits, and no
/// `_` or `-` between its words.
fn loose(name: &str) -> String {
    crate::made_skill::name_digits(&name.replace('_', "-")).replace('-', "")
}

/// Whether `name`, loosely, is a word or words a plain ask holds anyway
/// ([`AROUND`], [`REQUESTS`], [`RUNS`]): a skill named "hello" or "start"
/// is never run for a line that only greets or asks.
fn plain_word(name: &str) -> bool {
    static PLAIN: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        [AROUND, REQUESTS, RUNS]
            .iter()
            .flat_map(|phrases| phrases.iter())
            .map(|phrase| loose(&phrase.join("-")))
            .collect()
    });
    PLAIN.iter().any(|plain| plain == name)
}

/// An ask phrase as it is matched: its words as a heard line's are read
/// ([`lower_words`]), then made [`loose`] as a name is.
fn loose_ask(ask: &str) -> String {
    loose(&lower_words(ask).join("-"))
}

/// Words that, anywhere in an ask, make it a no or a refusal: what is said
/// to refuse is the model's, never a skill's run.
pub(crate) const NEGATIONS: &[&str] = &[
    "no",
    "not",
    "never",
    "none",
    "nothing",
    "nobody",
    "neither",
    "nor",
    "without",
    "nope",
    "nah",
    "don't",
    "dont",
    "doesn't",
    "doesnt",
    "didn't",
    "didnt",
    "can't",
    "cant",
    "cannot",
    "won't",
    "wont",
    "isn't",
    "isnt",
    "aren't",
    "arent",
    "wasn't",
    "wasnt",
    "shouldn't",
    "wouldn't",
    "couldn't",
];

/// Words that, anywhere in an ask, make it a question (as
/// `tools::skill_asked` leaves "what", "who" and the rest to the model).
const QUESTION_WORDS: &[&str] = &[
    "what", "what's", "whats", "who", "who's", "whos", "whom", "whose", "why", "how", "how's",
    "hows", "where", "where's", "wheres", "when", "which", "whether",
];

/// Words that, first in an ask, begin a question ("is there a camera").
const QUESTION_FIRST: &[&str] = &[
    "is", "are", "am", "was", "were", "does", "did", "should", "shall",
];

/// Words that, anywhere in an ask, are the lamp's own doing: its light and
/// sound turned off or changed, its sleep, its reminders and timers, a
/// skill taken off: "turn off the light", "remind me in ten minutes".
const LAMPS_OWN: &[&str] = &[
    "off",
    "brighter",
    "dimmer",
    "dim",
    "brightness",
    "volume",
    "louder",
    "quieter",
    "softer",
    "mute",
    "unmute",
    "sleep",
    "asleep",
    "wake",
    "awake",
    "goodnight",
    "goodbye",
    "bye",
    "cancel",
    "delete",
    "remove",
    "uninstall",
    "install",
    "update",
    "restart",
    "reboot",
    "remind",
    "reminder",
    "reminders",
    "timer",
    "timers",
    "alarm",
    "alarms",
];

/// Greetings and goodbyes, words in a row: "good night" is said to the
/// lamp, never a skill's ask.
const GREETINGS: &[&[&str]] = &[
    &["good", "morning"],
    &["good", "night"],
    &["good", "evening"],
    &["good", "afternoon"],
    &["good", "bye"],
    &["see", "you"],
    &["see", "ya"],
];

/// An ask's words that say nothing of a skill of its own: with only these
/// beside the words said around an ask, it is the lamp's own ("turn on
/// the light", "play some music", "show me something").
const NOTHING_OF_ITS_OWN: &[&str] = &[
    "light",
    "lights",
    "lamp",
    "music",
    "song",
    "songs",
    "sound",
    "sounds",
    "time",
    "date",
    "day",
    "today",
    "weather",
    "news",
    "voice",
    "it",
    "this",
    "that",
    "these",
    "those",
    "there",
    "here",
    "me",
    "us",
    "you",
    "something",
    "anything",
    "everything",
    "one",
    "more",
    "again",
    "go",
];

/// Whether `words` hold `phrase` as words in a row.
fn holds(words: &[String], phrase: &[&str]) -> bool {
    !phrase.is_empty()
        && words
            .windows(phrase.len())
            .any(|window| window.iter().zip(phrase).all(|(said, word)| said == word))
}

/// Why [`ask_refused`] refuses an ask, each as it says it (#8451: a made
/// skill whose asks are the person's own words is told each plainly,
/// `crate::made_skill`'s `their_ask_refused`): a no or a question.
pub const REFUSED_NO_OR_QUESTION: &str =
    "it holds a no or a question, which is the model's to answer";
/// [`ask_refused`]'s: a stop.
pub const REFUSED_STOP: &str = "it is a stop, which is the lamp's own";
/// [`ask_refused`]'s: the lamp's own words for what it does itself.
pub const REFUSED_LAMPS_OWN: &str = "it is the lamp's own words for what it does itself";
/// [`ask_refused`]'s: only words said around an ask.
pub const REFUSED_ONLY_AROUND: &str =
    "it is only words said around an ask, a greeting or a request";
/// [`ask_refused`]'s: nothing of the skill's own, only the lamp's.
pub const REFUSED_NOTHING_OWN: &str = "it names nothing of the skill's own, only the lamp's";
/// [`made_ask_refused`]'s: every word of its own is a short answer
/// ([`ANSWER_WORDS`]), a yes or a no being the lamp's to answer (#8451):
/// a made skill's alone ([`made_ask_refused`]).
pub const REFUSED_ANSWER: &str =
    "it is only a short answer, and a yes or a no is the lamp's to answer";

/// The short answers an ask may not have as all its words of its own past
/// those said around an ask ([`made_ask_refused`]): "yes please", "fine
/// thanks", "yeah sure", "yes yes" are answers said to the lamp, never a
/// skill's start (#8451, the first builder's call; Twelve's P2 on #8469).
/// Beside another word of its own one passes ("great job pebble", "yes
/// indeed"). "ok" and "okay" are also said around an ask, so "okay please"
/// is refused as only such words ([`REFUSED_ONLY_AROUND`]), and "no" and
/// "nope" as a no ([`REFUSED_NO_OR_QUESTION`]), [`ask_refused`] first.
const ANSWER_WORDS: &[&str] = &[
    "yes", "yeah", "yep", "ok", "okay", "sure", "alright", "no", "nope", "fine", "good", "great",
    "cool", "right", "maybe",
];

/// Why `ask`, one of a skill's `asks` (#6772), is never matched, if it is
/// refused: pai-skills refuses such a skill as it loads
/// (`lamp_skills`' `checked_asks`), and [`wanted`] drops the phrase all
/// the same. Its checks are of its shape, never of what a word means (the
/// owner's ruling on #6842: whether a line is a yes is the model's to
/// judge, and while the lamp waits for an answer no line is read for a
/// skill at all, `second_provider`'s `lamp_awaits_answer`): never a no or a
/// question; never a stop; never the lamp's own words for what it does
/// itself, which its first-round rules force (Thirteen's P2s); and never
/// only the words said around an ask (the Reviewer-lead's P2). A made
/// skill's asks are held to [`made_ask_refused`] too.
pub fn ask_refused(ask: &str) -> Option<&'static str> {
    let words = lower_words(ask);
    let any = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let holds_any = |phrases: &[&[&str]]| phrases.iter().any(|phrase| holds(&words, phrase));
    if any(NEGATIONS)
        || any(QUESTION_WORDS)
        || words
            .first()
            .is_some_and(|word| QUESTION_FIRST.contains(&word.as_str()))
    {
        return Some(REFUSED_NO_OR_QUESTION);
    }
    if crate::stop_words::stop_phrase(ask) {
        return Some(REFUSED_STOP);
    }
    let rules = crate::tools::schedule_asked::ASKS
        .iter()
        .map(|(phrase, _)| *phrase)
        .chain(
            crate::tools::skill_asked::ASKS
                .iter()
                .map(|(phrase, _)| *phrase),
        )
        .chain(
            crate::tools::skill_asked::QUESTIONS
                .iter()
                .map(|(phrase, _)| *phrase),
        )
        .chain(crate::tools::reminders_asked::ASKS.iter().copied())
        .chain(crate::remember::asked::ASKS.iter().copied());
    if any(LAMPS_OWN)
        || holds_any(GREETINGS)
        || rules.into_iter().any(|phrase| holds(&words, phrase))
    {
        return Some(REFUSED_LAMPS_OWN);
    }
    let own = own_words(&words);
    if own.is_empty() {
        return Some(REFUSED_ONLY_AROUND);
    }
    if own.iter().all(|word| NOTHING_OF_ITS_OWN.contains(word)) {
        return Some(REFUSED_NOTHING_OWN);
    }
    None
}

/// Why `ask`, one of a skill's asks made here (`crate::made_skill`: its
/// cap, its keep and the person's own words at the make), is refused:
/// [`ask_refused`]'s, or only short answers as its words of its own
/// ([`ANSWER_WORDS`], [`REFUSED_ANSWER`], #8451: "yes please", "fine
/// thanks", "yeah sure"). Only a made skill's: a pushed or Store skill's "yes please"
/// still loads, a yes heard judged by the model in context (the owner's
/// ruling on #6842, pai-skills' `it::asks`).
pub fn made_ask_refused(ask: &str) -> Option<&'static str> {
    ask_refused(ask).or_else(|| {
        let words = lower_words(ask);
        let own = own_words(&words);
        (!own.is_empty() && own.iter().all(|word| ANSWER_WORDS.contains(word)))
            .then_some(REFUSED_ANSWER)
    })
}

/// What is left of a line's `words` past those said around an ask (a
/// greeting, the lamp's name, a "please", a request before it, a word that
/// asks to run it), as [`named_among`] skips them.
fn own_words(words: &[String]) -> Vec<&str> {
    let mut own = Vec::new();
    let mut at = 0;
    while at < words.len() {
        if let Some(taken) = phrase_at(words, at, AROUND)
            .or_else(|| FILLERS.contains(&words[at].as_str()).then_some(1))
            .or_else(|| phrase_at(words, at, REQUESTS))
            .or_else(|| phrase_at(words, at, RUNS))
        {
            at += taken;
        } else {
            own.push(words[at].as_str());
            at += 1;
        }
    }
    own
}

/// How many words of its own an ask phrase has past those said around an
/// ask ([`own_words`]): a made skill's the making model chose needs two
/// (`crate::made_skill::made_asks`, #7233), so one ordinary word with a
/// "please" ("play please") never starts one; the person's own words may
/// have one (#8451), never a short answer alone ([`made_ask_refused`]:
/// "yes please" is refused for a made skill on every path).
pub fn own_words_of(ask: &str) -> usize {
    own_words(&lower_words(ask)).len()
}

/// The words of its own an ask phrase has ([`own_words`]), lowercased: a
/// made skill refused on [`own_words_of`] names them (#8451).
pub fn own_words_in(ask: &str) -> Vec<String> {
    let words = lower_words(ask);
    own_words(&words).into_iter().map(str::to_owned).collect()
}

/// Whether `ask` is a run of words said in `line`, the person's own line
/// for a make, compared as a heard line's words are read
/// ([`lower_words`]: their case and punctuation not told apart): "pebble
/// hello" in "whenever I say pebble hello" (#8451, the first builder's
/// call (b)). None of `ask`'s words, or no line, is no run.
pub fn said_in(ask: &str, line: &str) -> bool {
    let phrase = lower_words(ask);
    let phrase: Vec<&str> = phrase.iter().map(String::as_str).collect();
    holds(&lower_words(line), &phrase)
}

/// What ends a clause of the person's line for a make ([`said_whole`]).
const CLAUSE_ENDS: &[char] = &[',', '.', ';', ':', '!', '?'];

/// The words a person names a skill's start after ("whenever I say ...").
/// Never "says" or "saying", which in a make's line mostly tell what the
/// skill says ("a skill that says good morning", Thirteen's P2 on #8469).
const SAY_CUES: &[&str] = &["say", "said", "hear", "heard"];

/// The words one of [`SAY_CUES`] counts only right after: "whenever I say",
/// "when you hear", "I said". An order to the skill ("when I wake up, say
/// good morning") names what it says, never its start (Thirteen's P2 on
/// #8469, at 77700b81fb).
const CUE_SAYERS: &[&str] = &["i", "you"];

/// What speech to text puts right after a cue without ending the clause
/// ([`said_whole`]): "whenever I say, pebble hello", "when you hear:
/// pebble hello".
const AFTER_CUE: &[char] = &[',', ':'];

/// The person's whole phrase in `line` that holds `ask` as words in a row
/// ([`said_in`]), lowercased (#8451, the first builder's required change
/// on #8469): the words after the last of [`SAY_CUES`] before it with
/// "I" or "you" right before that ([`CUE_SAYERS`]), to the end of its
/// clause ([`CLAUSE_ENDS`]): "hello there pebble" for "hello there" in
/// "whenever I say hello there pebble, email me". After a `,` or `:`
/// right after the cue ([`AFTER_CUE`]), the next clause when it starts
/// with `ask`: "pebble hello" in "whenever I say, pebble hello". Of the
/// places a line holds it so, the shortest phrase that starts with `ask`
/// is theirs ("pebble hello" in "when I say hi pebble hello, and also
/// when I say pebble hello", #8451), of equal lengths the earliest, else
/// the first. None when no clause
/// holds it after such words ("say good morning" alone).
pub fn said_whole(ask: &str, line: &str) -> Option<Vec<String>> {
    let phrase = lower_words(ask);
    if phrase.is_empty() {
        return None;
    }
    // Each clause's words and what ended it.
    let mut clauses: Vec<(Vec<String>, Option<char>)> = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        match rest.find(CLAUSE_ENDS) {
            Some(at) => {
                let end = rest[at..].chars().next();
                clauses.push((lower_words(&rest[..at]), end));
                rest = &rest[at + end.map_or(1, char::len_utf8)..];
            }
            None => {
                clauses.push((lower_words(rest), None));
                rest = "";
            }
        }
    }
    // Every place the clause holds the ask, never only its first: a skill
    // named with its own trigger ("make a skill called pebble hello …
    // whenever I say pebble hello") holds it first in its name, with no
    // cue before it (lamp-06c1 on #8469, run-1843).
    let (all, wanted) = (&clauses, phrase.as_slice());
    let found: Vec<Vec<String>> = all
        .iter()
        .enumerate()
        .flat_map(move |(index, (words, _))| {
            words
                .windows(wanted.len())
                .enumerate()
                .filter(move |(_, window)| *window == wanted)
                .filter_map(move |(at, _)| {
                    let cue = (1..at).rev().find(|&cue| {
                        SAY_CUES.contains(&words[cue].as_str())
                            && CUE_SAYERS.contains(&words[cue - 1].as_str())
                    });
                    if let Some(cue) = cue {
                        return Some(words[cue + 1..].to_vec());
                    }
                    // A comma or a colon speech to text put right after the
                    // cue ([`AFTER_CUE`], the first builder, 19:01, 24 Nov):
                    // the phrase starting the next clause is still theirs.
                    // Only then: "I say, and then pebble hello" names nothing.
                    let (before, ended) = all.get(index.checked_sub(1)?)?;
                    (at == 0
                        && ended.is_some_and(|end| AFTER_CUE.contains(&end))
                        && before.len() >= 2
                        && SAY_CUES.contains(&before[before.len() - 1].as_str())
                        && CUE_SAYERS.contains(&before[before.len() - 2].as_str()))
                    .then(|| words.clone())
                })
        })
        .collect();
    // The shortest that starts with the ask is the person's own phrase
    // (#8451, the first builder's P3 on #8469): one place said with more
    // before it ("hi pebble hello") never hides the ask said alone. Of
    // equal lengths the earliest: `min_by_key` keeps the first.
    found
        .iter()
        .filter(|whole| whole.starts_with(&phrase))
        .min_by_key(|whole| whole.len())
        .or_else(|| found.first())
        .cloned()
}

/// Whether two ask phrases are matched as the same ([`loose_ask`]): "Take
/// a photo" and "take a photo".
pub fn same_ask(one: &str, other: &str) -> bool {
    let one = loose_ask(one);
    !one.is_empty() && one == loose_ask(other)
}

/// Whether `ask` holds the skill `name` (a function's or a skill's, loosely,
/// [`loose`]) as words in a row: "dance for me" holds `dance`,
/// "light scene" `light_scene`.
pub fn ask_holds_name(ask: &str, name: &str) -> bool {
    let name = loose(name);
    let words = lower_words(ask);
    !name.is_empty()
        && (1..=words.len()).any(|length| {
            words
                .windows(length)
                .any(|window| loose(&window.join("-")) == name)
        })
}

/// `functions` as [`named`] matches them: each loosely, by its own name
/// and by each of its `asks` (#6772), none empty or a plain word. A name
/// two functions share names neither. An ask is dropped when it is refused
/// ([`ask_refused`]), when it holds another function's name or the name of
/// any skill in `taken` (every installed one, core and with a choice
/// included), or when two functions give it; the names still run.
fn wanted<'a>(
    functions: impl IntoIterator<Item = &'a str>,
    asks: &BTreeMap<String, Vec<String>>,
    taken: &[String],
) -> Vec<(String, &'a str)> {
    let functions: Vec<&'a str> = functions.into_iter().collect();
    let shared_among = |list: &mut Vec<(String, &'a str)>| {
        let shared: Vec<String> = list
            .iter()
            .filter(|(name, function)| {
                list.iter()
                    .any(|(other, theirs)| other == name && theirs != function)
            })
            .map(|(name, _)| name.clone())
            .collect();
        list.retain(|(name, _)| !shared.contains(name));
    };
    let mut wanted: Vec<(String, &'a str)> = functions
        .iter()
        .filter(|function| !function.starts_with(MADE))
        .map(|function| (loose(function), *function))
        .filter(|(name, _)| !name.is_empty() && !plain_word(name))
        .collect();
    // A made skill by its name too (the owner, 19 Nov: "a skill must be
    // called by its exact name"), held as its asks are: two words of its
    // own and never a refused ask, so a one-word name ("yes") never runs.
    wanted.extend(
        functions
            .iter()
            .filter_map(|function| Some((made_name(function)?, *function)))
            .map(|(said, function)| (loose_ask(&said), function)),
    );
    shared_among(&mut wanted);
    let mut phrases: Vec<(String, &'a str)> = given(&functions, asks, taken)
        .into_iter()
        .map(|(phrase, function, _)| (phrase, function))
        .collect();
    shared_among(&mut phrases);
    phrases.retain(|(phrase, _)| !wanted.iter().any(|(name, _)| name == phrase));
    wanted.extend(phrases);
    wanted
}

/// A made skill's name as it is said, by its function (`made:` and its
/// name, [`MADE`]), when that name alone may run it ([`wanted`]): two words
/// of its own, never a refused ask nor a plain word; else none, as for
/// any other function.
fn made_name(function: &str) -> Option<String> {
    let said = spoken(function.strip_prefix(MADE)?);
    let loose = loose_ask(&said);
    (ask_refused(&said).is_none()
        && own_words_of(&said) >= 2
        && !loose.is_empty()
        && !plain_word(&loose))
    .then_some(said)
}

/// Each of `functions`' asks [`wanted`] may match, loosely, by the function
/// that gives it, and as it is given: none refused ([`ask_refused`]),
/// holding another function's name or one of `taken`, empty or a plain
/// word.
fn given<'a>(
    functions: &[&'a str],
    asks: &BTreeMap<String, Vec<String>>,
    taken: &[String],
) -> Vec<(String, &'a str, String)> {
    let mut given = Vec::new();
    for function in functions {
        for ask in asks.get(*function).into_iter().flatten() {
            let held = functions
                .iter()
                .copied()
                .filter(|name| !name.starts_with(MADE))
                .chain(taken.iter().map(String::as_str))
                .filter(|name| loose(name) != loose(function))
                .any(|name| ask_holds_name(ask, name));
            let phrase = loose_ask(ask);
            if ask_refused(ask).is_none() && !held && !phrase.is_empty() && !plain_word(&phrase) {
                given.push((phrase, *function, ask.clone()));
            }
        }
    }
    given
}

/// The call [`heard`] makes of a phrase two skills give, one of them made
/// on the lamp (`PAI_MADE_SKILL_ASKS` on, [`shared`]): no skill's. It
/// runs nothing; the second route tells the model the words and each
/// skill, by `words` and `skills`, to say so ([`shared_note`]).
pub const SHARED: &str = "skill_named_shared";

/// A phrase [`wanted`] drops for two skills giving it: loosely, as the
/// first gives it, and each function giving it.
type Shared = (String, String, Vec<String>);

/// The phrases two or more of `functions` give ([`given`]), one of them a
/// made skill's ([`MADE`]), that [`wanted`] dropped and so run none of
/// them (`wanted`, as it kept them): told when heard, with
/// `PAI_MADE_SKILL_ASKS` on alone. A name or an ask one function gives
/// is never one.
fn shared(
    functions: &[&str],
    asks: &BTreeMap<String, Vec<String>>,
    taken: &[String],
    wanted: &[(String, &str)],
) -> Vec<Shared> {
    if !crate::made_skill::asks_on() {
        return Vec::new();
    }
    let mut shared: Vec<Shared> = Vec::new();
    for (phrase, function, ask) in given(functions, asks, taken) {
        if wanted.iter().any(|(name, _)| *name == phrase) {
            continue;
        }
        match shared.iter_mut().find(|(them, _, _)| *them == phrase) {
            Some((_, _, giving)) => {
                if !giving.iter().any(|other| other == function) {
                    giving.push(function.to_owned());
                }
            }
            None => shared.push((phrase, ask, vec![function.to_owned()])),
        }
    }
    shared.retain(|(_, _, giving)| {
        giving.len() > 1 && giving.iter().any(|function| function.starts_with(MADE))
    });
    shared
}

/// [`SHARED`]'s call for `heard`, matched as [`named_among`] matches an
/// ask, when it is one of `shared` alone.
fn shared_call(heard: &str, shared: &[Shared]) -> Option<(String, Value)> {
    let phrases: Vec<(String, &str)> = shared
        .iter()
        .map(|(phrase, _, _)| (phrase.clone(), phrase.as_str()))
        .collect();
    let phrase = named_among(heard, &phrases)?;
    let (_, words, giving) = shared.iter().find(|(them, _, _)| them == phrase)?;
    let skills: Vec<String> = giving
        .iter()
        .map(|function| spoken(function.strip_prefix(MADE).unwrap_or(function)))
        .collect();
    Some((
        SHARED.to_owned(),
        json!({ "words": words, "skills": skills }),
    ))
}

/// [`named`] among functions already made [`wanted`].
fn named_among<'a>(heard: &str, wanted: &[(String, &'a str)]) -> Option<&'a str> {
    let words = lower_words(heard);
    let mut found: Option<&str> = None;
    let mut at = 0;
    while at < words.len() {
        // The longest name said from here, as it is spelled, else with one
        // "s" on its last word ([`spelled_as`]).
        let name = (1..=NAME_WORDS.min(words.len() - at))
            .rev()
            .find_map(|length| {
                let said = loose(&words[at..at + length].join("-"));
                wanted
                    .iter()
                    .find(|(name, _)| *name == said)
                    .or_else(|| wanted.iter().find(|(name, _)| spelled_as(name, &said)))
                    .map(|(_, function)| (length, *function))
            });
        if let Some((length, function)) = name {
            if found.is_some_and(|before| before != function) {
                return None;
            }
            found = Some(function);
            at += length;
        } else if let Some(taken) = around_at(&words, at)
            .or_else(|| phrase_at(&words, at, RUNS))
            .or_else(|| {
                found
                    .is_none()
                    .then(|| phrase_at(&words, at, REQUESTS))
                    .flatten()
            })
        {
            at += taken;
        } else {
            return None;
        }
    }
    found
}

/// Whether `said`, words heard in a row made [`loose`], is the name or ask
/// `name` with one "s" put on its last word: speech to text gave "Um,
/// daily brief." back as "Daily briefs." and "Lamp, um, daily brief." as
/// "Lamp, daily briefs." on lamp-9adf (#7916's row, 19 Nov 14:36 and
/// 14:44), and each was left to the model. Spelling only, as a number is
/// matched as a word or a digit: no word is judged by what it means, and a
/// name spelled exactly is always matched first ([`named_among`]).
fn spelled_as(name: &str, said: &str) -> bool {
    !name.is_empty() && said.strip_suffix('s') == Some(name)
}

/// How many words from `at` an `AROUND` phrase takes, never one of
/// [`NOT_AROUND`].
fn around_at(words: &[String], at: usize) -> Option<usize> {
    if NOT_AROUND.contains(&words[at].as_str()) {
        None
    } else if FILLERS.contains(&words[at].as_str()) {
        Some(1)
    } else {
        phrase_at(words, at, AROUND)
    }
}

/// The call that runs `function`: through `use_skill`, its `skill` that
/// function, when the voice reaches skills by it (`PAI_USE_SKILL`), else
/// the function itself, with no choice or yes-or-no: what the skill does
/// when it is asked for by name alone.
pub fn call(use_skill: bool, function: &str) -> (String, Value) {
    // A skill made on the lamp, by its own words: run now, as its owner
    // asked ([`MADE`], `crate::made_run`), its bounds held there.
    if let Some(made) = function.strip_prefix(MADE) {
        return (
            crate::made_skill::MAKE.to_owned(),
            json!({ crate::made_run::RUN: made }),
        );
    }
    if use_skill {
        (
            crate::use_skill::NAME.to_owned(),
            json!({ "skill": function }),
        )
    } else {
        (function.to_owned(), json!({}))
    }
}

/// The skill's function a call (`name`, `args`) runs: `use_skill`'s
/// `skill`, a made skill's `make_skill` `run`, or its own name.
pub fn function_of<'a>(name: &'a str, args: &'a Value) -> &'a str {
    if name == crate::use_skill::NAME {
        args["skill"].as_str().unwrap_or_default()
    } else if name == crate::made_skill::MAKE {
        args[crate::made_run::RUN].as_str().unwrap_or_default()
    } else {
        name
    }
}

/// The call a heard line asks for by a skill's name ([`named`]), among the
/// skills `settings` offers the voice now that take no choice and no
/// yes-or-no, never a core skill's: what the second route makes its first
/// round. The skills' files are read only for a line of at most
/// [`MOST_WORDS`] words.
pub fn heard(settings: &crate::tools::Settings, heard: &str) -> Option<(String, Value)> {
    if !short(heard) {
        return None;
    }
    Catalog::read(settings).call(settings.use_skill, heard)
}

/// Whether `heard` is a line short enough to be a plain ask by a name.
fn short(heard: &str) -> bool {
    let count = lower_words(heard).len();
    count > 0 && count <= MOST_WORDS
}

/// What [`heard`] matches a line against, read from the files.
type Read = (Vec<String>, BTreeMap<String, Vec<String>>, Vec<String>);

/// The functions [`heard`] matches a line against, read from the files,
/// their asks, and every function's name an ask may never hold: each
/// skill's, core and with a choice or a flag included, and the voice's and
/// the executive's own (Thirteen's and the Reviewer-lead's P2 on #6842).
fn functions(settings: &crate::tools::Settings) -> Read {
    let skills = crate::tools::skill_tools(settings);
    let reached = if settings.use_skill {
        crate::use_skill::offered(&skills)
    } else {
        &skills[..]
    };
    let core = crate::tools::core_skills(settings);
    let functions: Vec<String> = reached
        .iter()
        .filter(|tool| crate::use_skill::takes_nothing(tool))
        .map(|tool| tool.name.clone())
        .filter(|name| !core.contains(name))
        .collect();
    let mut asks = crate::tools::skill_asks(settings);
    asks.retain(|function, _| functions.contains(function));
    // The skills made on the lamp that give their own words
    // (`PAI_MADE_SKILL_ASKS`), each by [`MADE`] and its name.
    let mut functions = functions;
    if crate::made_skill::asks_on() {
        for (made, phrases) in crate::tools::made_skill_asks(settings) {
            let function = format!("{MADE}{made}");
            asks.insert(function.clone(), phrases);
            functions.push(function);
        }
    }
    let taken = skills
        .iter()
        .chain(&crate::tools::core_tools(settings))
        .map(|tool| tool.name.clone())
        .chain(core)
        .collect();
    (functions, asks, taken)
}

/// A file's time and length as last changed, or none for no file.
type Stamp = Option<(std::time::SystemTime, u64)>;

/// All three matchers are built from one reading of the eligible functions.
struct Catalog {
    wanted: Vec<(String, String)>,
    shared: Vec<Shared>,
    phrases: Vec<(Vec<String>, String)>,
}

impl Catalog {
    fn read(settings: &crate::tools::Settings) -> Self {
        let (functions, asks, taken) = functions(settings);
        let functions: Vec<_> = functions.iter().map(String::as_str).collect();
        Self::new(&functions, &asks, &taken)
    }

    fn new(functions: &[&str], asks: &BTreeMap<String, Vec<String>>, taken: &[String]) -> Self {
        let wanted = wanted(functions.iter().copied(), asks, taken);
        let shared = shared(functions, asks, taken, &wanted);
        let phrases = given(functions, asks, taken)
            .into_iter()
            // A made skill's own name still requires its established exact-name match,
            // even when its author also wrote the name in the list of asks.
            .filter(|(phrase, function, _)| {
                function
                    .strip_prefix(MADE)
                    .is_none_or(|name| loose(name) != *phrase)
            })
            .map(|(_, function, ask)| (lower_words(&ask), function.to_owned()))
            .collect();
        Self {
            wanted: wanted
                .into_iter()
                .map(|(name, function)| (name, function.to_owned()))
                .collect(),
            shared,
            phrases,
        }
    }

    fn call(&self, use_skill: bool, heard: &str) -> Option<(String, Value)> {
        let wanted: Vec<_> = self
            .wanted
            .iter()
            .map(|(name, function)| (name.clone(), function.as_str()))
            .collect();
        let exact = |line: &str| {
            named_among(line, &wanted)
                .map(|f| call(use_skill, f))
                .or_else(|| shared_call(line, &self.shared))
        };
        if let Some(found) = exact(heard) {
            return Some(found);
        }
        let request = crate::call_name::without_call(heard);
        let words = lower_words(request);
        let body = speech::after_greeting(&words);
        if request.len() < heard.len() || body.len() < words.len() {
            let line = body.join(" ");
            if let Some(found) = exact(&line) {
                return ask_refused(&line).is_none().then_some(found);
            }
        }
        let function = speech::unique(body, &self.phrases)?;
        ask_refused(&body.join(" "))
            .is_none()
            .then(|| call(use_skill, function))
    }
}

/// [`heard`], with the functions it matches kept while the files they are
/// read from are unchanged ([`Heard::stamps`]): reading and parsing the
/// tools files and making their names loose on every short line cost
/// 0.65 ms (3.9 ms in a debug build) for 45 skills on a Mac (Twelve's P3 1
/// on #6782); kept, a line looks only at the files' times: 7 µs (34 µs).
pub struct Heard {
    settings: crate::tools::Settings,
    kept: std::sync::Mutex<Option<(Vec<Stamp>, Catalog)>>,
}

impl Heard {
    pub fn new(settings: crate::tools::Settings) -> Self {
        Self {
            settings,
            kept: std::sync::Mutex::new(None),
        }
    }

    /// [`heard`] for these settings.
    pub fn heard(&self, heard: &str) -> Option<(String, Value)> {
        if !short(heard) {
            return None;
        }
        let stamps = self.stamps();
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if kept.as_ref().is_none_or(|(at, _)| *at != stamps) {
            *kept = Some((stamps, Catalog::read(&self.settings)));
        }
        kept.as_ref()?.1.call(self.settings.use_skill, heard)
    }

    /// What the functions are read from: each skills folder's tools file
    /// and call socket (whose presence says which folder is read,
    /// `tools::skills_folders`), and the executive's tools file, whose
    /// names a skill's never takes.
    fn stamps(&self) -> Vec<Stamp> {
        let mut files: Vec<std::path::PathBuf> = Vec::new();
        for folder in crate::tools::every_skills_folder(&self.settings) {
            files.push(crate::tools::skills_catalog(&folder));
            files.push(folder.join(crate::tools::CALL_SOCKET));
        }
        if let Some(exec) = &self.settings.exec {
            files.push(exec.join(crate::tools::CATALOG_FILE));
        }
        files
            .iter()
            .map(|file| {
                let meta = std::fs::metadata(file).ok()?;
                Some((meta.modified().ok()?, meta.len()))
            })
            .collect()
    }
}

/// A function's name as it is said: `photo_booth` as "photo booth".
pub fn spoken(function: &str) -> String {
    function.replace(['_', '-'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own, with `tools` as its tools file.
    fn skills_folder(name: &str, tools: Value) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let base = if std::path::Path::new("/private/tmp").is_dir() {
            std::path::PathBuf::from("/private/tmp")
        } else {
            std::env::temp_dir()
        };
        let dir = base.join(format!(
            "lvs-named-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::tools::CATALOG_FILE), tools.to_string()).unwrap();
        dir
    }

    /// The skills on a lamp: two that take nothing, one with a choice, one
    /// with a yes-or-no, and a core skill.
    fn on_a_lamp() -> Value {
        json!({"tools":[
            {"name":"photo_booth","description":"Take a photo."},
            {"name":"desk_check","description":"Check the desk."},
            {"name":"white_noise","description":"Play a sound.",
             "parameters":{"type":"object","properties":{
                "sound":{"type":"string","enum":["rain","ocean"],"description":"Which."}}}},
            {"name":"focus_timer","description":"A focus timer.",
             "parameters":{"type":"object","properties":{
                "long":{"type":"boolean","description":"A long one."}}}},
            {"name":"light_scene","description":"A light scene."}],
          "core":["light_scene"]})
    }

    #[test]
    fn desk_transcripts_only_run_a_whole_unambiguous_skill_ask() {
        let mut tools = on_a_lamp();
        tools["tools"].as_array_mut().unwrap().extend([
            json!({"name":"evening_plan","description":"Plan the evening."}),
            json!({"name":"pep_talk","description":"A pep talk."}),
        ]);
        tools["asks"] = json!({"evening_plan":["plan my evening","plan my night"],"desk_check":["visit Anne","visit Joanne","call Joanna","visit Joanne tomorrow"]});
        let dir = skills_folder("desk-speech", tools.clone());
        let settings = crate::tools::Settings {
            skills: Some(dir.clone()),
            ..Default::default()
        };
        let catalog = Catalog::read(&settings);
        let cached = Heard::new(settings.clone());
        for line in [
            "A lamp. Play in my evening.",
            "Hello? Playing my evening.",
            "Hey, Lamp. Please plam my evening.",
            "HI LAMP, okay, playing my night!",
        ] {
            assert_eq!(
                catalog.call(false, line),
                Some(call(false, "evening_plan")),
                "{line}"
            );
            assert_eq!(cached.heard(line), heard(&settings, line), "{line}");
        }
        for line in [
            "Hey, Lamp. Line by night.",
            "what's the plan for tonight",
            "play my music",
            "plan my day",
            "I wonder if you could help me plan my evening after the meeting",
            "don't play in my evening",
            "never plan my evenin",
            "plan their evening",
            "plan my evenin",
            "visit Anna",
            "visit Joann",
            "call Joann",
            "visit Joann tomorrow",
            "my evening plan was to call a friend",
            "playing my evening instead please stop",
            "play in my evening and play music",
            "playing my evening tomorrow",
            "evening my plan",
        ] {
            assert_eq!(catalog.call(false, line), None, "{line}");
            assert_eq!(cached.heard(line), None, "{line}");
        }
        for line in [
            "pep talk",
            "give me a pep talk",
            "Hey Lamp, please give me a pep talk.",
        ] {
            assert_eq!(
                catalog.call(false, line),
                Some(call(false, "pep_talk")),
                "{line}"
            );
        }
        // These are examples in pep-talk's description. They remain the model's to interpret.
        for line in ["cheer me on", "I need a boost"] {
            assert_eq!(catalog.call(false, line), None, "{line}");
        }

        // A new, similar skill makes the noisy line ambiguous; either exact ask still wins.
        tools["asks"]["desk_check"] = json!(["pray my evening"]);
        std::fs::write(dir.join(crate::tools::CATALOG_FILE), tools.to_string()).unwrap();
        // "play" is one letter from both "plan" and "pray".
        assert_eq!(cached.heard("play my evening"), None);
        assert_eq!(
            cached.heard("plan my evening"),
            Some(call(false, "evening_plan"))
        );
        assert_eq!(
            cached.heard("pray my evening"),
            Some(call(false, "desk_check"))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Twelve's P2 1 on #6782: a skill that takes a choice or a yes-or-no
    /// is never run by its name with none ("white noise", rain or ocean):
    /// the model gives it one. A core skill is the model's too. With
    /// `use_skill` and without it.
    #[test]
    fn only_a_skill_that_takes_nothing_is_run_by_its_name() {
        let dir = skills_folder("takes", on_a_lamp());
        for use_skill in [true, false] {
            let settings = crate::tools::Settings {
                skills: Some(dir.clone()),
                use_skill,
                ..Default::default()
            };
            assert_eq!(
                heard(&settings, "photo booth"),
                Some(call(use_skill, "photo_booth"))
            );
            assert_eq!(
                heard(&settings, "Desk check, please."),
                Some(call(use_skill, "desk_check"))
            );
            for line in [
                "white noise",
                "play white noise",
                "focus timer",
                "light scene",
            ] {
                assert_eq!(heard(&settings, line), None, "{line}");
            }
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// Twelve's P3 1 on #6782: what reading the skills' files costs a short
    /// line, as `heard` reads them on every spoken line of at most 16 words.
    /// Printed with `--nocapture`; the bound only catches a reading gone
    /// far wrong on a slow runner.
    #[test]
    fn what_reading_the_skills_costs_a_short_line() {
        let mut tools = on_a_lamp();
        // A lamp with 40 skills of its own beside them.
        for at in 0..40 {
            tools["tools"].as_array_mut().unwrap().push(json!({
                "name": format!("store_skill_{at}"),
                "description": "A skill from the Store, with a description of about the length a skill's has. "
                    .repeat(3),
            }));
        }
        let dir = skills_folder("cost", tools);
        let settings = crate::tools::Settings {
            skills: Some(dir.clone()),
            use_skill: true,
            ..Default::default()
        };
        const LINES: u32 = 200;
        let began = std::time::Instant::now();
        for _ in 0..LINES {
            assert!(heard(&settings, "Lamp, photo booth please.").is_some());
        }
        let each = began.elapsed() / LINES;
        let kept = Heard::new(settings);
        let began = std::time::Instant::now();
        for _ in 0..LINES {
            assert!(kept.heard("Lamp, photo booth please.").is_some());
        }
        let each_kept = began.elapsed() / LINES;
        eprintln!(
            "skill_named over 45 skills: {each:?} a line read each time, {each_kept:?} kept by the files' times"
        );
        assert!(each < std::time::Duration::from_millis(50), "{each:?}");
        assert!(
            each_kept < std::time::Duration::from_millis(50),
            "{each_kept:?}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    /// #8451, the first builder's required change on #8469: the person's
    /// whole phrase holding an ask is the words after their "say" to the
    /// end of its clause; none without such a word before it.
    #[test]
    fn the_persons_whole_phrase_runs_from_their_say_to_the_end_of_its_clause() {
        let line = "Whenever I say hello there pebble, email me the note.";
        let whole = Some(vec![
            "hello".to_owned(),
            "there".to_owned(),
            "pebble".to_owned(),
        ]);
        assert_eq!(said_whole("hello there", line), whole);
        assert_eq!(said_whole("there pebble", line), whole);
        assert_eq!(said_whole("Hello there pebble", line), whole);
        assert_eq!(
            said_whole("stop the music", "when I say \"stop the music\", email me"),
            Some(vec![
                "stop".to_owned(),
                "the".to_owned(),
                "music".to_owned()
            ])
        );
        assert_eq!(said_whole("email me", line), None);
        assert_eq!(said_whole("pebble hello", line), None);
        assert_eq!(said_whole("hello there", "hello there pebble"), None);
        // Thirteen's P2 on #8469: only say, said, hear and heard name a
        // start; "says" and "saying" tell what the skill says.
        let morning = "make a skill that says good morning and plays jazz when I wake up";
        assert_eq!(said_whole("good morning", morning), None);
        assert_eq!(said_whole("good morning", "one saying good morning"), None);
        // Thirteen's P2 at 77700b81fb: a cue counts only after "I" or
        // "you"; an order to say something names no start.
        assert_eq!(said_whole("good morning", "say good morning"), None);
        assert_eq!(
            said_whole("good morning", "when I wake up, say good morning"),
            None
        );
        assert_eq!(
            said_whole("pebble chime", "when you hear pebble chime"),
            Some(vec!["pebble".to_owned(), "chime".to_owned()])
        );
        // lamp-06c1 on #8469 (run-1843): speech to text often puts a
        // comma or a colon right after the cue; it never costs the person
        // their phrase. Any other clause end still splits.
        let hello = Some(vec!["pebble".to_owned(), "hello".to_owned()]);
        for line in [
            "Lamp, make a skill that says hello whenever I say, pebble hello.",
            "when you hear: pebble hello",
            "whenever I say , pebble hello",
        ] {
            assert_eq!(said_whole("Pebble Hello", line), hello, "{line}");
        }
        assert_eq!(
            said_whole("pebble hello", "when I say, and then pebble hello"),
            None
        );
        // Named with its own trigger: its first place, the name, has no
        // cue; the one after "I say" is the person's (run-1843).
        assert_eq!(
            said_whole(
                "Pebble Hello",
                "Lamp, make a skill called pebble hello that says hello little pebble whenever I say pebble hello."
            ),
            hello
        );
        assert_eq!(
            said_whole(
                "pebble hello",
                "make a skill called pebble hello that waves"
            ),
            None
        );
        assert_eq!(said_whole("pebble hello", "when I say. Pebble hello"), None);
        assert_eq!(
            said_whole("pebble hello", "when I wake up, pebble hello"),
            None
        );
        assert_eq!(
            said_whole(
                "pebble night",
                "when I heard pebble night turn off the lights"
            ),
            Some(
                ["pebble", "night", "turn", "off", "the", "lights"]
                    .map(str::to_owned)
                    .to_vec()
            )
        );
    }

    /// #8451, the first builder's P3 on #8469: with the ask said more than
    /// once after a cue, the shortest phrase that starts with it is the
    /// person's own; with none that starts with it, the first found.
    #[test]
    fn the_persons_own_phrase_is_the_shortest_that_starts_with_the_ask() {
        let hello = Some(vec!["pebble".to_owned(), "hello".to_owned()]);
        assert_eq!(
            said_whole(
                "pebble hello",
                "make a skill that waves when I say hi pebble hello, and also when I say pebble hello"
            ),
            hello
        );
        assert_eq!(
            said_whole(
                "pebble hello",
                "when I say hi pebble hello and when I say pebble hello"
            ),
            hello
        );
        assert_eq!(
            said_whole(
                "pebble hello",
                "when I say pebble hello there, or when I say pebble hello"
            ),
            hello
        );
        assert_eq!(
            said_whole(
                "pebble hello",
                "when I say hi pebble hello, or when you hear oh pebble hello"
            ),
            Some(["hi", "pebble", "hello"].map(str::to_owned).to_vec())
        );
    }

    /// The functions kept are read again once the tools file changes: a
    /// skill installed is matched on the next line, one removed is not.
    #[test]
    fn the_functions_kept_follow_the_tools_file() {
        let dir = skills_folder("kept", on_a_lamp());
        let kept = Heard::new(crate::tools::Settings {
            skills: Some(dir.clone()),
            use_skill: true,
            ..Default::default()
        });
        assert!(kept.heard("photo booth").is_some());
        assert_eq!(kept.heard("dance party"), None);
        std::fs::write(
            dir.join(crate::tools::CATALOG_FILE),
            json!({"tools":[{"name":"dance_party","description":"Dance, with lights, for a while."}]})
                .to_string(),
        )
        .unwrap();
        assert_eq!(kept.heard("dance party"), Some(call(true, "dance_party")));
        assert_eq!(kept.heard("photo booth"), None);
        std::fs::remove_dir_all(dir).ok();
    }

    /// Thirteen's and the Reviewer-lead's P2 on #6842: an ask that holds an
    /// installed skill's name, a core skill's or one with a choice ("dance
    /// for me", "white noise please"), is dropped, read from the tools file as on
    /// the lamp; the pushed skill's own name and its other asks still run.
    #[test]
    fn an_ask_holding_any_installed_skills_name_is_dropped() {
        let dir = skills_folder(
            "clash",
            json!({"tools":[
                {"name":"photo_booth","description":"Take a photo."},
                {"name":"dance","description":"Dance.",
                 "parameters":{"type":"object","properties":{
                    "style":{"type":"string","enum":["salsa","disco"],"description":"Which."}}}},
                {"name":"white_noise","description":"Play a sound.",
                 "parameters":{"type":"object","properties":{
                    "sound":{"type":"string","enum":["rain","ocean"],"description":"Which."}}}}],
              "core":["dance"],
              "asks":{"photo_booth":["dance for me","white noise please","take a photo"]}}),
        );
        for use_skill in [true, false] {
            let settings = crate::tools::Settings {
                skills: Some(dir.clone()),
                use_skill,
                ..Default::default()
            };
            for line in ["dance for me", "Lamp, dance for me.", "white noise please"] {
                assert_eq!(heard(&settings, line), None, "{line}");
            }
            assert_eq!(
                heard(&settings, "take a photo"),
                Some(call(use_skill, "photo_booth"))
            );
            assert_eq!(
                heard(&settings, "photo booth"),
                Some(call(use_skill, "photo_booth"))
            );
            assert_eq!(
                Heard::new(settings.clone()).heard("dance for me"),
                None,
                "kept"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// The lead's live test, 19 Nov 09:06 (`PAI_MADE_SKILL_ASKS` on): a
    /// made skill's phrase or its name, wrapped in the lamp's name, a
    /// greeting, a "please", a "now", a request or a filler ("um"), runs it
    /// in code, whatever the case and punctuation; one with no asks
    /// (tech-news, a trigger alone) by its name. A longer line that only
    /// holds the phrase, a no, a question, a part of the name, the switch
    /// off, or a made skill pai-skills doesn't list (turned off), none.
    #[test]
    fn a_made_skills_phrase_or_name_wrapped_in_fillers_runs_it() {
        let mut tools = on_a_lamp();
        tools[crate::tools::MADE_ASKS] = json!({
            "daily-brief": ["daily brief"],
            "tech-news": [],
        });
        let dir = skills_folder("fillers", tools);
        let settings = crate::tools::Settings {
            skills: Some(dir.clone()),
            use_skill: true,
            ..Default::default()
        };
        let run = |made: &str| {
            Some((
                crate::made_skill::MAKE.to_owned(),
                json!({ crate::made_run::RUN: made }),
            ))
        };
        crate::made_skill::set_asks_here(Some(true));
        for (line, made) in [
            ("Hey Lamp, daily brief", "daily-brief"),
            ("Lamp, daily brief please", "daily-brief"),
            ("daily brief", "daily-brief"),
            ("Daily brief.", "daily-brief"),
            ("um, daily brief now", "daily-brief"),
            ("Uh, can you do my daily brief?", "daily-brief"),
            ("tech news", "tech-news"),
            ("run tech news", "tech-news"),
            ("Hey Lamp, run tech news please.", "tech-news"),
            ("um, tech news now", "tech-news"),
            // As speech to text gave them back on lamp-9adf (#7916's row,
            // 19 Nov): the "um" dropped, an "s" put on the last word.
            ("Daily briefs.", "daily-brief"),
            ("Lamp, daily briefs.", "daily-brief"),
        ] {
            assert_eq!(heard(&settings, line), run(made), "{line}");
            assert_eq!(
                Heard::new(settings.clone()).heard(line),
                run(made),
                "{line}"
            );
        }
        for line in [
            "tell me about your daily brief idea",
            "what's in the daily brief?",
            "don't run tech news",
            "I liked the tech news today",
            "daily",
            "tech",
            "news",
            "um",
            "off news",
            "dailys brief",
            "daily briefss",
        ] {
            assert_eq!(heard(&settings, line), None, "{line}");
        }
        crate::made_skill::set_asks_here(Some(false));
        for line in ["daily brief", "tech news"] {
            assert_eq!(heard(&settings, line), None, "{line}");
        }
        crate::made_skill::set_asks_here(None);
        std::fs::remove_dir_all(dir).ok();
    }

    /// #8022's kit-8043 ROW (lamp-52e6, 20 Nov 12:11): a skill made by
    /// voice was kept, pai-skills loaded it and the key terms took it 2 s
    /// later, and its trigger 32 s on journaled "0 of them among the made
    /// skills the heard words are read for". Its name was one word,
    /// "applefile", as speech to text wrote the make. Its `made_asks`
    /// written, the very next line is matched against it, and it counts as
    /// read, whatever its name's length.
    #[test]
    fn a_skill_kept_is_read_on_the_next_line() {
        let dir = skills_folder("kept-made", on_a_lamp());
        let kept = Heard::new(crate::tools::Settings {
            skills: Some(dir.clone()),
            use_skill: true,
            ..Default::default()
        });
        crate::made_skill::set_asks_here(Some(true));
        assert_eq!(kept.heard("apple file"), None);
        let mut tools = on_a_lamp();
        tools[crate::tools::MADE_ASKS] = json!({ "applefile": ["apple file"] });
        std::fs::write(dir.join(crate::tools::CATALOG_FILE), tools.to_string()).unwrap();
        let run = (
            crate::made_skill::MAKE.to_owned(),
            json!({ crate::made_run::RUN: "applefile" }),
        );
        assert_eq!(kept.heard("apple file"), Some(run));
        crate::made_skill::set_asks_here(None);
        std::fs::remove_dir_all(dir).ok();
    }
}
