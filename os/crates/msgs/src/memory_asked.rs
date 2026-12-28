//! What a person asked of the lamp from then on: "never tell me the weather", "be a pirate"
//! (#12831, the PM's 22:16 of 24 Dec). One list for each person, and one for the room when nobody
//! can tell who said it, kept by `pai-memory` until the person takes one back. Being somebody else
//! is one of them, and being oneself again takes it back.
//!
//! The list is a fact about the person, for the model to go by. No program reads a sense out of
//! an entry. Two things are told apart, and the talk says them as it is kept: whose ears it is for
//! (`secret`), and that the body isn't to start at a sudden noise (`no_start`), as it does that
//! before any model could think of the wish.
//!
//! - **Kept:** `memory/remember` `{op: "asked", at_unix_ms, text, person?, until_unix_ms?, secret?, no_start?}` gives `{ok, id}`.
//! - **In place of another:** with `takes`, an `asked_back` as below, that one goes in the same write.
//!   Refused or failed, neither is changed. One that isn't there any more is refused as [`CHANGED_SINCE`].
//! - **Between the two of them:** with `secret` the words are told in that person's own talk and on
//!   the owner's own lines alone. Wherever somebody else could be told them, the room's list among
//!   those, stands only that somebody asked it to keep something to itself ([`Asked::for_others`]).
//! - **Not to start at noises:** while one with `no_start` holds, whoever asked it, `memory/rules` says so and the
//!   body stays still at a bang. Everybody in the room sees that, so it is the room's: each of them is told that somebody
//!   asked it, and may take it back. Kept is that alone ([`STILL`]): why, and for whom, is theirs who asked.
//! - **Once, when something happens:** with `when`, the occasion in their words ("When I'm back"), `text` is that and
//!   what is to be said or asked then ("When I'm back: call the bank"). It is no wish for how the lamp is: the thinking
//!   sees whether it has happened, the voice says it, and once it was heard `pai-mind` takes it back (contract 0.433).
//! - **For a time:** "for an hour" is kept with when it ends (`until_unix_ms`). Once the clock is past
//!   it, it is no longer told to anybody: nothing ends as it passes, and nobody has to judge it.
//! - **With nobody there** each of them holds, whoever asked it: the thinking has them all then
//!   ([`crate::memory_page::Page::AskedByAll`]).
//! - **Taken back:** `memory/forget` `{op: "asked_back", id, person?}` gives `{ok, removed}`, 0 when
//!   that person asked nothing under that id.
//!
//! Both are private, from `pai-mind` alone. `person` is memory's id for them; none is the room's.
use serde::{Deserialize, Serialize};

/// Keeps one, on `memory/remember`.
pub const KEEP: &str = "asked";
/// Takes one back, on `memory/forget`.
pub const TAKE_BACK: &str = "asked_back";

/// The most bytes memory holds of one kept thing, a wish's marks with its words.
pub const MOST_BYTES: usize = 300;

/// How many characters of `text` memory holds, with `beside` bytes taken by what stands beside it.
/// Whoever gave the text can't count its bytes: a character has more of them in many languages.
pub fn holds_of(text: &str, beside: usize) -> usize {
    let most = MOST_BYTES.saturating_sub(beside);
    let within = |(at, one): &(usize, char)| at + one.len_utf8() <= most;
    text.char_indices().take_while(within).count()
}

/// How the lists are told to a model, each entry after it with whose it is: by the talk and the
/// thinking alike (the words of 0.171, counted on the talk's model on 25 Dec).
pub const TOLD: &str = "What they asked of you, until they take it back. What one of them asked is \
for that one. Go by it in all you say and do, without being reminded, and tell them of it only when \
they ask what they asked of you. One that has you be somebody else changes how you speak, not what \
is true or what you can do.";

/// How everybody's are told together ([`crate::memory_page::Page::AskedByAll`]), for a moment with
/// nobody there, each entry after it with whose it is.
pub const TOLD_ALONE: &str = "What each of them asked of you, until they take it back. Nobody is there \
now, and it holds all the same.";

/// One thing asked of the lamp, as it is on the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// Memory's own number for it, for [`TakeBack`]. Never said to anyone.
    pub id: u64,
    pub text: String,
    /// When it ends, where they said for how long.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_unix_ms: Option<u64>,
    /// Whether it is about something of theirs that stays between the two of them: so is the one that
    /// takes its place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// Whether it is that the lamp isn't to start at a sudden noise ([`crate::Rules::no_start`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_start: bool,
    /// What has to happen first, for one that is to be done once, then: `text` begins with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// Why nothing was changed of what was asked, or of a kept thing: what it was to take the place of was itself
/// changed or taken back since whoever asks was told of it. Whether this one takes the new one's place or
/// stands beside it, they alone know.
pub const CHANGED_SINCE: &str = "changed_since";
/// What stands in front of a kept one that ends, before the digits of its time.
const UNTIL: &str = "[until ";
/// What stands in front of a kept one that is between the lamp and whoever asked it.
const BETWEEN_US: &str = "[between us] ";
/// What stands in front of a kept one that has the lamp not start at noises.
pub const NO_START: &str = "[no start] ";
/// What stands in front of a kept one that is to be done once, when something happens, before how many bytes of its
/// words say what.
const ONCE: &str = "[once ";
/// What others are told of such a one, in place of its words.
pub const TO_ITSELF: &str = "Keep something they told you to yourself.";
/// What is kept of a wish that the body doesn't start at noises, with its end behind it: what everybody sees.
pub const STILL: &str = "Don't start at noises.";
/// Where the marks end and the words begin, in front of words that begin with a bracket themselves:
/// so none of them is read as a mark. A direction mark, which [`crate::memory_note::one_line`] takes
/// out of every wish: so it is in none, whenever that was kept.
const WORDS: char = '\u{200e}';

impl Asked {
    /// Whether it still holds at `now_unix_ms`: one with no end of its own does until it is taken back.
    pub fn holds(&self, now_unix_ms: u64) -> bool {
        self.until_unix_ms.is_none_or(|until| now_unix_ms < until)
    }

    /// The one memory keeps as `text`. The voice before Brain v3 wrote a mark in front of some,
    /// `[quiet] `, `[quiet_mornings] ` or `[unprompted …] `, for programs to go by: the words after
    /// them say the same, and are all that is told.
    pub fn of_kept(id: u64, text: &str) -> Self {
        let mut text = text;
        let mut until_unix_ms = None;
        if let Some((digits, words)) = text
            .strip_prefix(UNTIL)
            .and_then(|rest| rest.split_once("] "))
            && let Ok(until) = digits.parse()
        {
            (until_unix_ms, text) = (Some(until), words);
        }
        let secret = text.strip_prefix(BETWEEN_US);
        text = secret.unwrap_or(text);
        let no_start = text.strip_prefix(NO_START);
        text = no_start.unwrap_or(text);
        let mut when = None;
        if let Some((bytes, words)) = text
            .strip_prefix(ONCE)
            .and_then(|rest| rest.split_once("] "))
            && let Ok(bytes) = bytes.parse::<usize>()
            && let Some(occasion) = words.trim_start_matches(WORDS).get(..bytes)
        {
            (when, text) = (Some(occasion.to_owned()), words);
        }
        for mark in ["[quiet] ", "[quiet_mornings] "] {
            text = text.strip_prefix(mark).unwrap_or(text);
        }
        if let Some((_, words)) = text
            .strip_prefix("[unprompted ")
            .and_then(|rest| rest.split_once("] "))
        {
            text = words;
        }
        Self {
            id,
            text: text.strip_prefix(WORDS).unwrap_or(text).to_owned(),
            until_unix_ms,
            secret: secret.is_some(),
            no_start: no_start.is_some(),
            when,
        }
    }

    /// The same as somebody else may be told it: of one that is between the lamp and whoever asked it,
    /// that there is one ([`TO_ITSELF`]).
    pub fn for_others(id: u64, text: &str) -> Self {
        let asked = Self::of_kept(id, text);
        if asked.secret {
            return Self {
                text: TO_ITSELF.to_owned(),
                when: None,
                ..asked
            };
        }
        asked
    }
}

/// The ask that keeps one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    pub op: String,
    pub at_unix_ms: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_unix_ms: Option<u64>,
    /// Whether it is about something of theirs that is to stay between the two of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// Whether it is that the lamp isn't to start at a sudden noise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_start: bool,
    /// What has to happen first, for one that is to be done once, then: `text` begins with it and a colon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The one whose place it takes, which goes as this one is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<TakeBack>,
}

impl Keep {
    /// `text` as one line, for `person` or the room, or a short code why not: `nothing_to_keep`,
    /// or `too_long` for more than a note's line holds ([`Self::fits`]). Never cut: without its end an
    /// ask can say the opposite.
    pub fn of(person: Option<&str>, at_unix_ms: u64, text: &str) -> Result<Self, &'static str> {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = crate::memory_note::one_line(&words).ok_or("nothing_to_keep")?;
        if words.chars().count() > crate::memory_note::MOST_CHARS {
            return Err("too_long");
        }
        Ok(Self {
            op: KEEP.to_owned(),
            at_unix_ms,
            text: line,
            person: person.map(str::to_owned),
            until_unix_ms: None,
            secret: false,
            no_start: false,
            when: None,
            takes: None,
        })
    }

    /// `text`, to be said or asked once, as soon as `when` has happened: both one line, or as [`Self::of`] why not.
    pub fn once(
        person: Option<&str>,
        at_unix_ms: u64,
        when: &str,
        text: &str,
    ) -> Result<Self, &'static str> {
        let when = when.split_whitespace().collect::<Vec<_>>().join(" ");
        let when = crate::memory_note::one_line(&when).ok_or("nothing_to_keep")?;
        Ok(Self {
            when: Some(when.clone()),
            ..Self::of(person, at_unix_ms, &format!("{when}: {text}"))?
        })
    }

    /// The same, in the place of `old`.
    pub fn in_place_of(self, old: Option<TakeBack>) -> Self {
        Self { takes: old, ..self }
    }

    /// The same, told to nobody else.
    pub fn secret(self, secret: bool) -> Self {
        Self { secret, ..self }
    }

    /// That the body stays still at a sudden noise for as long as it holds, which `ends` in words: the room's, whoever
    /// asks it, and nothing of what they said beside it.
    pub fn still(at_unix_ms: u64, ends: Option<&str>) -> Result<Self, &'static str> {
        let end = ends.map_or(String::new(), |ends| format!(" (until {ends})"));
        Ok(Self {
            no_start: true,
            ..Self::of(None, at_unix_ms, &format!("{STILL}{end}"))?
        })
    }

    /// The same, ending at `unix_ms`.
    pub fn until(self, unix_ms: Option<u64>) -> Self {
        Self {
            until_unix_ms: unix_ms,
            ..self
        }
    }

    /// Whether memory holds the whole of it: asked once its end is said, which takes
    /// its place beside the words.
    pub fn fits(&self) -> bool {
        self.kept().len() <= MOST_BYTES
    }

    /// Its line as memory keeps it, which [`Asked::of_kept`] reads back.
    pub fn kept(&self) -> String {
        let until = self.until_unix_ms.map(|until| format!("{UNTIL}{until}] "));
        let words = if self.text.starts_with('[') {
            WORDS.to_string()
        } else {
            String::new()
        };
        let between = if self.secret { BETWEEN_US } else { "" };
        let no_start = if self.no_start { NO_START } else { "" };
        let once = self.when.as_ref();
        let once = once.map(|when| format!("{ONCE}{}] ", when.len()));
        format!(
            "{}{between}{no_start}{}{words}{}",
            until.unwrap_or_default(),
            once.unwrap_or_default(),
            self.text
        )
    }

    /// Its own sense: this op, a line as a note's is, and one of memory's ids or none.
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.op != KEEP {
            return crate::invalid(format!("op: {KEEP}"));
        }
        if crate::memory_note::one_line(&self.text).as_deref() != Some(self.text.as_str()) {
            return crate::invalid("text: one line, as a note's is".into());
        }
        if !self.fits() {
            return crate::invalid("text: more than memory holds".into());
        }
        if let Some(when) = &self.when {
            let rest = self.text.strip_prefix(when.as_str());
            if when.is_empty() || !rest.is_some_and(|rest| rest.starts_with(": ")) {
                return crate::invalid("when: what text begins with, before a colon".into());
            }
        }
        if let Some(old) = &self.takes {
            old.check()?;
        }
        // The sentence, and its end in brackets where it has one: no word more.
        let ends = (self.text.strip_prefix(STILL)).map(|ends| {
            let ends = ends
                .strip_prefix(" (until ")
                .and_then(|ends| ends.strip_suffix(')'));
            ends.is_some_and(|ends| self.until_unix_ms.is_some() && !ends.contains(['(', ')']))
        });
        let still = self.text == STILL || ends == Some(true);
        if self.no_start && !(still && self.person.is_none() && !self.secret) {
            return crate::invalid(format!("no_start: the room's, and its text is {STILL:?}"));
        }
        check_person(self.person.as_deref())
    }
}

/// The ask that takes one back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeBack {
    pub op: String,
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

impl TakeBack {
    pub fn of(person: Option<&str>, id: u64) -> Self {
        Self {
            op: TAKE_BACK.to_owned(),
            id,
            person: person.map(str::to_owned),
        }
    }

    pub fn check(&self) -> Result<(), crate::Invalid> {
        if self.op != TAKE_BACK {
            return crate::invalid(format!("op: {TAKE_BACK}"));
        }
        if self.id == 0 {
            return crate::invalid("id: one from the list".into());
        }
        check_person(self.person.as_deref())
    }
}

fn check_person(person: Option<&str>) -> Result<(), crate::Invalid> {
    if person.is_none_or(crate::known::is_person_id) {
        Ok(())
    } else {
        crate::invalid("person: one of memory's ids".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: &str = "p-0123456789abcdef";

    #[test]
    fn an_ask_is_one_line_for_one_person_or_the_room() {
        let kept = Keep::of(Some(PERSON), 7, "  Never tell them\nthe weather. ").unwrap();
        assert!(kept.check().is_ok());
        assert!(!kept.text.contains('\n'), "{}", kept.text);
        assert!(Keep::of(None, 7, "Be a pirate.").unwrap().check().is_ok());
        assert_eq!(Keep::of(None, 7, " \n "), Err("nothing_to_keep"));
        assert_eq!(Keep::of(None, 7, &"never ".repeat(60)), Err("too_long"));
        for person in ["everyone", "r-0123456789abcdef", "Ada"] {
            assert!(Keep::of(Some(person), 7, "x").unwrap().check().is_err());
            assert!(TakeBack::of(Some(person), 1).check().is_err());
        }
        assert!(TakeBack::of(Some(PERSON), 1).check().is_ok());
        for (old, fits) in [(1, true), (0, false)] {
            let wish = Keep::of(Some(PERSON), 7, "Be a pirate.").unwrap();
            let wish = wish.in_place_of(Some(TakeBack::of(None, old)));
            assert_eq!(wish.check().is_ok(), fits);
        }
        assert!(TakeBack::of(None, 0).check().is_err());
    }

    #[test]
    fn what_it_holds_is_told_in_characters_of_these_very_words() {
        assert_eq!(holds_of(&"a".repeat(400), 0), MOST_BYTES);
        assert_eq!(holds_of(&"ờ".repeat(400), 0), MOST_BYTES / 3);
        assert_eq!(holds_of(&"ờ".repeat(400), 31), (MOST_BYTES - 31) / 3);
        assert_eq!(holds_of("a short one", 0), 11);
    }

    /// Its marks count, and so do bytes: a line of 280 characters is longer in many languages.
    #[test]
    fn one_that_memory_cannot_hold_whole_is_refused() {
        let wish = |text: &str| Keep::of(None, 7, text).unwrap();
        let line = "a".repeat(crate::memory_note::MOST_CHARS);
        assert!(wish(&line).fits());
        // An end as long as one is: 2026 in milliseconds.
        assert!(!wish(&line).until(Some(1_798_291_800_000)).fits());
        let theirs = wish(&"ờ".repeat(MOST_BYTES / 3 + 1));
        assert!(!theirs.fits() && theirs.check().is_err());
    }

    /// A wish is read back as it was asked, whatever its words are: none of them is taken for a mark,
    /// which would end it (Arena, 26 Dec).
    #[test]
    fn no_word_of_a_wish_is_read_as_a_mark() {
        for text in [
            "Keep the example.",
            "[unprompted light never] Keep the example.",
            "[until 1] A label.",
            "[until 1] [unprompted light never] Both.",
            "[quiet] Say this word first.",
            "[quiet_mornings] And this.",
            "[Avoid these] [quiet] In the middle.",
            "\u{200e}[quiet] It never has the mark that says where words begin.",
            "[unprompted",
            "[",
            "Say [quiet] now and then.",
        ] {
            for until in [None, Some(9_000)] {
                let wish = Keep::of(None, 100, text).unwrap().until(until);
                assert!(wish.check().is_ok());
                let asked = Asked::of_kept(1, &wish.kept());
                let read = (asked.text.as_str(), asked.until_unix_ms);
                let words = text.trim_start_matches(WORDS);
                assert_eq!(read, (words, until), "{}", wish.kept());
            }
        }
    }

    /// What was kept before there was a mark for where the words begin is read as it was then: its line
    /// was the marks and the words as they are, and those have no such mark.
    #[test]
    fn a_wish_kept_before_reads_as_it_did() {
        for text in [
            "[Avoid these] [words] Sing after midnight.",
            "[words] [Keep this] A label.",
            "[Keep this] A label.",
            "[] Nothing in it.",
            "[words]",
            "Say [words] now and then.",
        ] {
            assert_eq!(Keep::of(None, 7, text).unwrap().text, text);
            // The second is how one for the light was kept until 26 Dec.
            for light in ["", "[unprompted light never] "] {
                for until in [None, Some(9_000)] {
                    let end = until.map_or(String::new(), |until| format!("{UNTIL}{until}] "));
                    let asked = Asked::of_kept(1, &format!("{end}{light}{text}"));
                    let read = (asked.text.as_str(), asked.until_unix_ms);
                    assert_eq!(read, (text, until));
                }
            }
        }
    }

    /// One that has it not start at noises says so beside its other marks, and to others too.
    #[test]
    fn one_that_keeps_the_body_still_is_read_back_as_one() {
        for (until, ends, text) in [
            (None, None, STILL),
            (
                Some(9_000),
                Some("19:00"),
                "Don't start at noises. (until 19:00)",
            ),
        ] {
            let keep = Keep::still(7, ends).unwrap().until(until);
            assert!(keep.check().is_ok(), "{keep:?}");
            let back = Asked::of_kept(1, &keep.kept());
            assert_eq!(
                (back.text.as_str(), back.until_unix_ms, back.no_start),
                (text, until, true)
            );
            assert_eq!(Asked::for_others(1, &keep.kept()), back);
        }
        // Everybody sees it and is told it: no name on it, no secret, and nothing of why.
        let still = Keep::still(7, None).unwrap();
        let person = Some(PERSON.to_owned());
        let words = |text: &str| Keep {
            text: text.to_owned(),
            ..still.clone()
        };
        for wrong in [
            Keep {
                person,
                ..still.clone()
            },
            still.clone().secret(true),
            words("I don't start at noises while Ana's baby sleeps."),
            words("Don't start at noises. Ana's baby sleeps."),
            words("Don't start at noises. (until Ana's baby wakes)"),
            words("Don't start at noises. (until 19:00) for Ana (she is ill)").until(Some(9_000)),
        ] {
            assert!(wrong.check().is_err(), "{wrong:?}");
        }
        let said = Keep::of(None, 7, "[no start] at all").unwrap().kept();
        assert!(!Asked::of_kept(1, &said).no_start, "their own words");
    }

    /// One to be done once is read back with what it waits for, beside its other marks and whatever its words are; for
    /// others a secret one waits for nothing.
    #[test]
    fn one_for_an_occasion_is_read_back_with_what_it_waits_for() {
        for when in ["When I'm back", "Khi nào mẹ về", "[once 3] If: so"] {
            for until in [None, Some(9_000)] {
                for secret in [false, true] {
                    let keep = Keep::once(Some(PERSON), 7, when, "call the bank").unwrap();
                    let keep = keep.until(until).secret(secret);
                    assert!(keep.check().is_ok(), "{keep:?}");
                    let back = Asked::of_kept(1, &keep.kept());
                    assert_eq!(back.when.as_deref(), Some(when), "{}", keep.kept());
                    assert_eq!(back.text, format!("{when}: call the bank"));
                    assert_eq!((back.until_unix_ms, back.secret), (until, secret));
                    let others = Asked::for_others(1, &keep.kept());
                    assert_eq!(others.when.is_none(), secret);
                }
            }
        }
        assert_eq!(Keep::once(None, 7, " ", "x"), Err("nothing_to_keep"));
        let mut other = Keep::once(None, 7, "When I'm back", "call").unwrap();
        other.when = Some("When Ben is here".into());
        assert!(other.check().is_err());
        // Words that only look like the mark are words.
        for text in ["[once 40] short", "[once more] Hum."] {
            assert_eq!(Asked::of_kept(1, text).when, None);
        }
    }

    #[test]
    fn what_the_voice_kept_is_told_in_its_words_alone() {
        for (kept, told) in [
            ("Keep answers short.", "Keep answers short."),
            ("[quiet] Never speak first.", "Never speak first."),
            (
                "[quiet_mornings] Not first in the morning.",
                "Not first in the morning.",
            ),
            (
                "[unprompted greeting not_before 09:00] No hello before nine.",
                "No hello before nine.",
            ),
            (
                "[quiet] [unprompted both never] Leave me be.",
                "Leave me be.",
            ),
            ("[unprompted", "[unprompted"),
        ] {
            assert_eq!(
                Asked::of_kept(3, kept),
                Asked {
                    id: 3,
                    text: told.into(),
                    until_unix_ms: None,
                    secret: false,
                    no_start: false,
                    when: None,
                }
            );
        }
    }

    #[test]
    fn one_for_a_time_is_told_until_the_clock_is_past_it() {
        let keep = Keep::of(None, 7, "Say nothing until 15:10.").unwrap();
        let back = Asked::of_kept(1, &keep.clone().until(Some(9_000)).kept());
        assert_eq!(back.text, "Say nothing until 15:10.");
        assert!(back.holds(8_999) && !back.holds(9_000));
        assert!(Asked::of_kept(1, &keep.kept()).holds(u64::MAX));
        // Words of theirs that only begin like it stay words.
        let theirs = Asked::of_kept(1, "[until noon] Hum.");
        assert_eq!(
            (theirs.text.as_str(), theirs.until_unix_ms),
            ("[until noon] Hum.", None)
        );
    }

    /// Between the two of them it is read back whole for whoever asked it, and for others only that
    /// there is one, with its end. Any other is the same for both.
    #[test]
    fn what_is_between_them_is_told_to_nobody_else() {
        for until in [None, Some(900)] {
            for text in ["The party is a surprise.", "[between us] is a band."] {
                let wish = Keep::of(None, 100, text).unwrap().until(until);
                let open = wish.kept();
                assert_eq!(Asked::for_others(4, &open), Asked::of_kept(4, &open));
                let kept = wish.secret(true).kept();
                let theirs = Asked::of_kept(4, &kept);
                assert_eq!((theirs.text.as_str(), theirs.until_unix_ms), (text, until));
                assert!(theirs.secret && !Asked::of_kept(4, &open).secret);
                let others = Asked::for_others(4, &kept);
                assert_eq!((others.id, others.until_unix_ms), (4, until));
                assert_eq!(others.text, TO_ITSELF);
            }
        }
    }
}
