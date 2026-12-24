//! Plain facts kept quietly, and few offers to keep (`PAI_KEEP_QUIETLY`).
//!
//! In a long talk on lamp-06c1 (30 Oct, run 3) 8 of the first 23 turns
//! asked or offered to keep something ("Want me to keep that?", "I can keep
//! that with the dinner, if you'd like.", "keep that too?"), and the same
//! guest's arrival was asked about again and again. A person does not ask
//! leave to remember what a friend tells them (CLAUDE.md rule 8). The
//! memory owner's direction (3 Nov): keep plainly stated facts quietly, ask
//! only when a value is really unclear, never ask about the same thing
//! twice, and never offer to keep things unprompted.
//!
//! All of it holds only in a known person's own scope ([`own`]: a face the
//! eyes know, not one held through a gap). The room's scope, an unknown
//! speaker's and a written turn's stay ask-first, exactly as with the
//! switch off (the Reviewer-lead's P2 on #5053: a guest's or the TV's line
//! must never go quietly into the room's memory). And the scope follows the
//! face in view, not who spoke: a partner speaking off camera while the
//! owner is seen speaks in the owner's scope (the Reviewer-lead's 18:51 P2).
//! So it all holds only for a line the eyes saw that person's own face, and
//! no other, saying ([`seen_saying`], `remember::speaker_of`'s rule over the
//! line's sight, as #5070 gates a service write). A line not seen so stays
//! ask-first: no note, no limit, and a `remember` it did not ask for, that
//! is no yes to the lamp's offer, keeps nothing and the model is told to ask
//! first ([`NOT_SEEN`]). With `PAI_KEEP_QUIETLY_ONE_FACE` on, the memory
//! owner's call of 17 Nov ("skip the mouth gate for memory": mouth
//! detection blocks only a forget's yes), their own face the only face in
//! view through the line, or the line carried in their conversation, with
//! no face seen speaking it and no other voice heard, counts as seen
//! ([`alone`]); the room's scope, an unknown speaker, another face in view
//! and a written turn stay ask-first. With the switch on, in a known
//! person's own scope, on a line seen said by them:
//!
//! - **A quiet keep is their words** ([`unheard`]): a `remember` the line
//!   did not ask for, and that is no answer to the lamp's offer, is kept
//!   only when every key word of its sentence was heard in the line
//!   (`remember::heard::heard_instead`, `PAI_MEMORY_KEEP_HEARD`'s check,
//!   whether or not that switch is on). Otherwise nothing is kept: since a
//!   quiet keep is never said back, a word the model put in ("food" for
//!   "tea", lamp-06c1, 20 Oct) could never be heard or put right.
//!
//! Off, nothing changes. Normal turns do a few word searches, no I/O.
use std::{
    collections::VecDeque,
    sync::{Mutex, OnceLock},
    time::Instant,
};

/// Only the exact value `on`.
pub const ENVIRONMENT: &str = "PAI_KEEP_QUIETLY";
static ON: OnceLock<bool> = OnceLock::new();

#[cfg(test)]
thread_local! {
    /// The switch for one test's own thread ([`set_on_for_test`]): the
    /// process switch is read once, and other tests read it off.
    static ON_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the switch is on in this process, read once.
pub fn on() -> bool {
    #[cfg(test)]
    if ON_FOR_TEST.with(std::cell::Cell::get) {
        return true;
    }
    *ON.get_or_init(|| pai_env::var(ENVIRONMENT).ok().as_deref() == Some("on"))
}

/// The switch on or off for the calling test's thread alone.
#[cfg(test)]
pub(crate) fn set_on_for_test(on: bool) {
    ON_FOR_TEST.with(|cell| cell.set(on));
}

/// A known person's line counts as theirs for a quiet keep when their face
/// is the only face in view, or the line is carried in their conversation,
/// without their mouth seen ([`alone`]). Only the exact value `on`.
pub const ONE_FACE_ENVIRONMENT: &str = "PAI_KEEP_QUIETLY_ONE_FACE";
static ONE_FACE_ON: OnceLock<bool> = OnceLock::new();

#[cfg(test)]
thread_local! {
    /// [`ONE_FACE_ENVIRONMENT`] for one test's own thread
    /// ([`set_one_face_for_test`]).
    static ONE_FACE_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether [`ONE_FACE_ENVIRONMENT`] is on in this process, read once.
pub fn one_face_on() -> bool {
    #[cfg(test)]
    if ONE_FACE_FOR_TEST.with(std::cell::Cell::get) {
        return true;
    }
    *ONE_FACE_ON.get_or_init(|| pai_env::var(ONE_FACE_ENVIRONMENT).ok().as_deref() == Some("on"))
}

/// Said when every sentence of a reply was an offer left out and nothing
/// of it is left to say: never silence (Thirteen's P2 on #5053).
pub const GOT_IT: &str = "Got it.";

/// A known person's own scope: a face the eyes know, not one held only
/// through a gap. `None`: the room's, or no scope.
pub fn own(scope: Option<&crate::memory_scope::ScopeSnapshot>) -> Option<&str> {
    scope
        .filter(|scope| !scope.held())
        .and_then(|scope| scope.person())
}

/// [`own`] for a lease.
pub fn own_for(lease: Option<&crate::memory_scope::ScopeLease>) -> Option<&str> {
    own(lease.and_then(crate::memory_scope::ScopeLease::scope))
}

/// The most lines whose speaker is kept for their answer and calls: far
/// more than run at once.
const MOST_SEEN: usize = 64;

/// The lines a known person's own face, and no other, was seen saying:
/// each request with that person's memory id. In memory only, bounded.
static SEEN: Mutex<VecDeque<(u64, String)>> = Mutex::new(VecDeque::new());

/// Records whether `person` (a memory id) was seen saying request
/// `request`'s line, from the line's sight: the faces seen speaking through
/// it (`speakers`) and the known person with their face (`known`), read
/// when it was heard. Seen as `remember::speaker_of` names a speaker: their
/// own face alone seen speaking it (#5070's signal). Their face merely in
/// view, another face, two faces or a stale known answer is not, unless
/// `alone` ([`alone`]: no face seen speaking it, their own face the only
/// face in view or the line carried in their conversation, no other voice)
/// with [`ONE_FACE_ENVIRONMENT`] on. Returns whether it was recorded by
/// `alone` only, for the journal.
pub fn saw(
    request: u64,
    person: &str,
    speakers: &[String],
    known: Option<(String, String)>,
    alone: bool,
) -> bool {
    let line = crate::speaking_faces::LineSeen {
        request,
        speakers: speakers.to_vec(),
        known,
        enrollment: None,
    };
    let by_mouth = crate::remember::speaker_of(Some(&line)).as_deref() == Some(person);
    let by_one_face = !by_mouth && alone && speakers.is_empty() && one_face_on();
    if let Ok(mut lines) = SEEN.lock() {
        lines.retain(|(of, _)| *of != request);
        if by_mouth || by_one_face {
            lines.push_back((request, person.to_owned()));
            while lines.len() > MOST_SEEN {
                lines.pop_front();
            }
        }
    }
    by_one_face
}

/// Whether a known person's line counts as theirs for a quiet keep without
/// their mouth seen (`PAI_KEEP_QUIETLY_ONE_FACE`, the memory owner's call
/// of 17 Nov, restating their single-user ruling of 10 Nov: mouth
/// detection blocks only a forget's yes). Only with no face seen speaking
/// it (`speakers` empty: an unknown or another face seen speaking it is
/// never theirs), no other voice heard in the conversation
/// (`no_other_voice`, failing closed with no tracker), and either their own
/// face the only face in view through it (`only_face`, by the one-face
/// count: a second face, even silent, is not alone) or the line carried in
/// their conversation going on (`carried`, `PAI_CONVERSATION_CARRIES`,
/// which needs no other face in view). Off: never.
pub fn alone(speakers: &[String], only_face: bool, carried: bool, no_other_voice: bool) -> bool {
    one_face_on() && speakers.is_empty() && no_other_voice && (only_face || carried)
}

/// Whether `person` was seen saying request `request`'s line ([`saw`]).
/// Not read, or no eyes: not seen.
pub fn seen_saying(request: u64, person: &str) -> bool {
    SEEN.lock().is_ok_and(|lines| {
        lines
            .iter()
            .any(|(of, whose)| *of == request && whose == person)
    })
}

/// What the model is told for a quiet keep whose sentence had words the
/// person didn't say.
pub const NOT_KEPT: &str = "Nothing was kept: your sentence had words they did not say. To keep it, call remember again with only their own words; do not mention it.";

/// The journal's line for it: no words of it.
pub const NOT_KEPT_LINE: &str = "pai-voice second: a remember the line did not ask for had words it did not hear, and was not kept (PAI_KEEP_QUIETLY)";

/// What the model is told for a `remember` the line did not ask for, in a
/// known person's own scope, when they were not seen saying the line: it
/// may be someone else's, so it stays ask-first.
pub const NOT_SEEN: &str = "Nothing was kept: you did not see the person you know say this, so it may be someone else's. If it should be kept, ask them first, once.";

/// The journal's line for it: no words of it.
pub const NOT_SEEN_LINE: &str = "pai-voice second: a remember the line did not ask for, on a line its person was not seen saying, was not kept: it stays ask-first (PAI_KEEP_QUIETLY)";

/// Whether a quiet keep of the model's `model` sentence for the heard
/// `line` is refused: the line didn't ask to keep (or took a keep back),
/// it is no answer to the lamp's offer (`offered`), and the line is
/// [`small_talk`] or a key word of the sentence was not heard in it.
pub fn refused(model: &str, line: Option<&str>, offered: bool) -> bool {
    let Some(line) = line else {
        return true;
    };
    if crate::remember::asked::withdrawn(line) {
        return true;
    }
    !offered
        && !crate::remember::asked::asks_to_keep(line)
        && (small_talk(Some(line))
            || crate::remember::heard::heard_instead(model, Some(line), true).is_some())
}

/// Whether a `remember` on a line its person was not seen saying is
/// refused: the line didn't ask to keep (or took a keep back), and it is
/// no answer to the lamp's offer (`offered`). It stays ask-first.
pub fn unseen_refused(line: Option<&str>, offered: bool) -> bool {
    let Some(line) = line else {
        return true;
    };
    crate::remember::asked::withdrawn(line)
        || (!offered && !crate::remember::asked::asks_to_keep(line))
}

/// What the model is told in place of a `remember` of the model's `model`
/// sentence for the heard `line`, in a known person's own scope: on a line
/// they were `seen` saying, [`not_kept`] when [`refused`]; on one they were
/// not, [`not_seen`] when [`unseen_refused`]. `None`: run it, as before.
pub fn refusal(
    model: &str,
    line: Option<&str>,
    offered: bool,
    seen: bool,
) -> Option<serde_json::Value> {
    if seen {
        refused(model, line, offered).then(not_kept)
    } else {
        unseen_refused(line, offered).then(not_seen)
    }
}

/// What the model is told in place of running a `remember` in heard line
/// `request` under `lease`, with the switch on and the scope a known
/// person's own ([`refusal`]): a quiet keep with words not heard, or one on
/// a line they were not seen saying. `None`: run it, as before.
pub fn unheard(
    call: &pai_gemini::ToolCall,
    request: u64,
    heard: bool,
    lease: Option<&crate::memory_scope::ScopeLease>,
) -> Option<serde_json::Value> {
    if !on() || !heard || call.name != crate::remember::REMEMBER {
        return None;
    }
    let person = own_for(lease)?;
    let seen = seen_saying(request, person);
    let model = call
        .args
        .get("text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let now = Instant::now();
    let told = match crate::thread::THREAD.lock() {
        Ok(thread) => refusal(
            model,
            thread.heard_for(request, now).as_deref(),
            // Their seen yes to a carried line's held keep answers the
            // lamp's offer, told as the room's (lamp-06c1, 6 Nov, C55).
            crate::remember::heard::released(lease).is_some()
                || thread
                    .offered_line(
                        request,
                        Some(person),
                        now,
                        crate::remember::heard::offers_to_keep,
                        crate::remember::heard::only_a_yes,
                    )
                    .is_some(),
            seen,
        ),
        Err(_) => Some(if seen { not_kept() } else { not_seen() }),
    };
    if told.is_some() {
        eprintln!("{}", if seen { NOT_KEPT_LINE } else { NOT_SEEN_LINE });
    }
    told
}

/// What the model is told for a refused quiet keep ([`unheard`]).
pub fn not_kept() -> serde_json::Value {
    serde_json::json!({"remembered": false, "note": NOT_KEPT})
}

/// What the model is told for a keep on a line its person was not seen
/// saying ([`unheard`]).
pub fn not_seen() -> serde_json::Value {
    serde_json::json!({"remembered": false, "note": NOT_SEEN})
}

/// The lower-case words of `text`, `'` for `’`, a word's `'s` cut.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace('\u{2019}', "'")
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .map(|word| word.trim_end_matches("'s").to_owned())
        .collect()
}

/// Whether `text` ends with a question mark, ASCII or full width.
fn ends_asking(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || c == '"' || c == '\u{201d}')
        .ends_with(['?', '\u{ff1f}'])
}

/// How a line asking something begins: what, who, when, where, why, how,
/// which, is, are, do, does, did. "Can you…", "Could you…", "Tell me…"
/// ask the lamp to do something, and may carry a fact.
const QUESTION_WORDS: &[&str] = &[
    "what", "who", "when", "where", "why", "how", "which", "is", "are", "do", "does", "did",
];

/// Words that say nothing lasting: greetings, thanks, fillers.
const CHAT_WORDS: &[&str] = &[
    "hi", "hello", "hey", "lamp", "okay", "ok", "thanks", "thank", "you", "yes", "yeah", "no",
    "sure", "good", "great", "nice", "well", "morning", "evening", "night", "bye", "right", "cool",
    "fine", "the", "and", "it", "is", "was", "that", "this", "so", "just", "too", "really", "very",
    "today", "now", "again", "i'll", "i'm", "it's", "some", "put", "on",
];

/// The words by which a person's line asks the lamp to keep something.
const ASKS_TO_KEEP: &[&str] = &[
    "remember",
    "note",
    "forget",
    "nh\u{1edb}",
    "ghi",
    "l\u{1b0}u",
];

/// Whether `text` has a letter of a script written without spaces between
/// words, or one the word lists don't read (Japanese, Chinese, Korean).
fn unspaced(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c,
            '\u{3040}'..='\u{30ff}'
            | '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{1100}'..='\u{11ff}'
            | '\u{3130}'..='\u{318f}'
            | '\u{ac00}'..='\u{d7af}')
    })
}

/// Whether the person's `line` is small talk, with nothing in it to keep: a
/// question (it ends asking, or begins with a question word), or fewer than
/// three words that are not [`CHAT_WORDS`]. "Okay, thanks.", "How long
/// should I marinate it?" and "Nice weather today." are; "My sister Lily is
/// coming on Saturday." and "Can you remember my dentist is on Tuesday?"
/// (it asks to keep) are not. No line heard (a note in writing), or one in
/// Japanese, Chinese or Korean: not small talk.
pub fn small_talk(line: Option<&str>) -> bool {
    let Some(line) = line else {
        return false;
    };
    let said = words(line);
    if unspaced(line)
        || said
            .iter()
            .any(|word| ASKS_TO_KEEP.contains(&word.as_str()))
    {
        return false;
    }
    if ends_asking(line)
        || said
            .first()
            .is_some_and(|first| QUESTION_WORDS.contains(&first.as_str()))
    {
        return true;
    }
    said.iter()
        .filter(|word| !CHAT_WORDS.contains(&word.as_str()))
        .count()
        < 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_talk_is_a_question_or_a_line_with_nothing_to_keep() {
        for chat in [
            Some("Okay, thanks."),
            Some("How long should I marinate lemongrass chicken?"),
            Some("Do you think six people is too many"),
            Some("Nice weather today."),
            Some("Okay, I'll put on some jazz."),
            Some("Lily."),
        ] {
            assert!(small_talk(chat), "{chat:?}");
        }
        for fact in [
            Some("My sister Lily is coming to visit on Saturday."),
            Some("We booked the Pine Hill hotel, room two oh four."),
            Some("I keep the spare key in the blue jar by the door."),
            // The HOLD: an ask to keep, with or without a question mark.
            Some("Can you remember my dentist is on Tuesday"),
            Some("Can you remember my dentist is on Tuesday?"),
            Some("Could you book a table for six at the Pine Hill on Friday"),
            Some(
                "Nh\u{1edb} gi\u{fa}p m\u{ec}nh l\u{e0} th\u{1ee9} Ba m\u{ec}nh \u{111}i nha s\u{129} nh\u{e9}?",
            ),
            // Japanese, Chinese, Korean: never judged small talk.
            Some(
                "\u{59b9}\u{306f}\u{571f}\u{66dc}\u{65e5}\u{306b}\u{6765}\u{307e}\u{3059}\u{3002}",
            ),
            Some("\u{c548}\u{b155}"),
            None,
        ] {
            assert!(!small_talk(fact), "{fact:?}");
        }
    }

    /// Thirteen's P2: a quiet keep is kept only when every key word of its
    /// sentence was heard; an asked keep, or a yes to the lamp's offer, is
    /// as before; a line that took the keep back keeps nothing.
    #[test]
    fn a_quiet_keep_is_only_their_heard_words() {
        let line = "my favourite tea is jasmine";
        assert!(refused("My favorite food is jasmine.", Some(line), false));
        assert!(!refused("My favourite tea is jasmine.", Some(line), false));
        // Asked: as before (said back, PAI_MEMORY_KEEP_HEARD's own).
        assert!(!refused(
            "My favorite food is jasmine.",
            Some("please remember that my favourite tea is jasmine"),
            false
        ));
        // A yes to the lamp's offer: as before.
        assert!(!refused(
            "Lily arrives on Saturday.",
            Some("Yes, please."),
            true
        ));
        // Taken back, or nothing heard: nothing kept.
        assert!(refused(
            "My favourite tea is jasmine.",
            Some("my favourite tea is jasmine, but don't save that"),
            false
        ));
        assert!(refused("My favourite tea is jasmine.", None, false));
    }

    /// Friday's 18:5x flag on #5053: a small-talk line keeps nothing
    /// quietly, even in its own words; the person's own "remember" on the
    /// same words still keeps, and a plain fact still keeps quietly.
    #[test]
    fn small_talk_keeps_nothing_quietly() {
        for (model, line) in [
            (
                "A walk after lunch is a good idea.",
                "Do you think a walk after lunch is a good idea?",
            ),
            ("Okay, thanks.", "Okay, thanks."),
            (
                "Cook for dinner tonight.",
                "What should I cook for dinner tonight?",
            ),
        ] {
            assert!(small_talk(Some(line)), "{line}");
            assert!(refused(model, Some(line), false), "{line}");
        }
        assert!(!refused(
            "A walk after lunch.",
            Some("Remember a walk after lunch."),
            false
        ));
        assert!(!refused(
            "My sister Lily is coming on Saturday.",
            Some("My sister Lily is coming on Saturday."),
            false
        ));
    }
}
