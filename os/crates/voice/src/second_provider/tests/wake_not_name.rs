//! #3504 finding N4: on lamp-06c1 the lamp's name was written "Ramon"
//! (T4), "Edeland" (P7r) and "Hey, mom" (P15p), and on 23 Oct "Elan"; the
//! lamp called the person by it, and P7r kept "Edeland's dog is called
//! Moe". With `PAI_MEMORY_KEEP_HEARD` and pai-name's hearing of the name
//! in the line (or the name note given), such an opening word is told to
//! the model as no name, and the request's line is held without it. Text
//! alone never decides it: Ramon, Ilan and Elan are people's names too.
use super::*;

/// The openings seen on the lamps are the lamp's name as heard.
#[test]
fn a_set_off_near_miss_of_the_name_is_the_name_as_heard() {
    for (heard, word, rest) in [
        (
            "Ramon. Forget everything you know about me.",
            "Ramon",
            "Forget everything you know about me.",
        ),
        (
            "Edeland, my dog is called Moe.",
            "Edeland",
            "my dog is called Moe.",
        ),
        (
            "Hey, mom. Forget low female allergy.",
            "mom",
            "Forget low female allergy.",
        ),
        (
            "Elan. What is your favorite drink?",
            "Elan",
            "What is your favorite drink?",
        ),
        (
            "Ilan, remember my locker is 12.",
            "Ilan",
            "remember my locker is 12.",
        ),
        ("Alone. What time is it?", "Alone", "What time is it?"),
    ] {
        assert_eq!(wake_heard_as(heard), Some((word, rest)), "{heard}");
    }
}

/// The name itself, a common opener, a word with no sound of the name, a
/// name alone and a first word not set off are left as they are.
#[test]
fn the_name_itself_and_common_openers_are_not_taken() {
    for heard in [
        "Lamp, remember my dog is called Moe.",
        "Hey Lamp, what time is it?",
        "Yes, please.",
        "Well, my dog is called Moe.",
        "No, it was the tulip.",
        "Please, remember my locker.",
        "Vâng, nhớ giúp tôi.",
        "Okay, thanks.",
        "Ramon.",
        "So far. The goals would be treat it.",
        "Ramon is my brother.",
        // The reviewer-lead's HOLD on `0990f0a27`: words that are said,
        // never a name heard for the lamp's.
        "Tomorrow, I see the dentist at 3, remember that.",
        "Today, I fed the cat.",
        "Tonight, remind me to call Mum.",
        "Remember, my locker is 12.",
        "Honestly, I prefer tea.",
        "Mai, tôi đi khám răng lúc 3 giờ.",
        "Nhớ, tủ của tôi là số 12.",
    ] {
        assert_eq!(wake_heard_as(heard), None, "{heard}");
    }
}

/// N4b (lamp-06c1, 28 Oct): "Hey Lamp, guess what" was written "Hello.
/// Gaswa, I changed jobs…", so the lamp kept "Gaswa" in the heard line and
/// asked a known face what to call them. One greeting of the line's own,
/// set off, is passed over before the name as heard.
#[test]
fn a_greeting_before_the_name_as_heard_is_passed_over() {
    for (heard, word, rest) in [
        (
            "Hello. Gaswa, I changed jobs. I'm at the library now.",
            "Gaswa",
            "I changed jobs. I'm at the library now.",
        ),
        (
            "Hi. Ramon, remember my locker is 12.",
            "Ramon",
            "remember my locker is 12.",
        ),
        (
            "Good morning, Edeland. My dog is called Moe.",
            "Edeland",
            "My dog is called Moe.",
        ),
        (
            "Xin chào, Ramon. Nhớ giúp tôi tủ số 12.",
            "Ramon",
            "Nhớ giúp tôi tủ số 12.",
        ),
        // The Reviewer-lead's P2 on #4078: the noun later in the line is
        // no call of the lamp, so the name as heard is still passed over.
        (
            "Hello. Gaswa, turn off the lamp.",
            "Gaswa",
            "turn off the lamp.",
        ),
        (
            "Hello. Gaswa, dim the lamp please.",
            "Gaswa",
            "dim the lamp please.",
        ),
        (
            "Good morning, Ramon. Is the lamp too bright? My lamp's shade, I mean.",
            "Ramon",
            "Is the lamp too bright? My lamp's shade, I mean.",
        ),
        ("Ramon, turn on the lamps.", "Ramon", "turn on the lamps."),
        (
            "Gaswa, dim my lamp, please.",
            "Gaswa",
            "dim my lamp, please.",
        ),
        (
            "Gaswa, the lamp is too bright.",
            "Gaswa",
            "the lamp is too bright.",
        ),
    ] {
        assert_eq!(wake_heard_as(heard), Some((word, rest)), "{heard}");
    }
    // A greeting before the name itself, a common opener or a day is left
    // as it was; so is a greeting with nothing set off after it.
    for heard in [
        "Hello, Lamp. What time is it?",
        "Hello. Thanks for that.",
        "Good morning. Tomorrow, I see the dentist.",
        "Hello.",
        "Hello there, my dog is called Moe.",
        // Reviewer-three's P2 on #4069: past a greeting, the name said as
        // itself means the first word was heard right, a person's name.
        "Good morning, Anna. Lamp, remember Anna's birthday is the fifth of May.",
        "Hello, Anna. Lamp, what's the weather today?",
        // The Reviewer-lead's P3 on #4078: past "Hey" or "Hi" as well, and
        // with no greeting at all. "Hi, honey. …" was read as a wake
        // before; the call after it says "honey" was said to a person.
        "Hey, Anna. Lamp, what's the weather today?",
        "Hi, honey. Lamp, what time is it?",
        "Anna. Lamp, remember Anna's birthday.",
        "Hello, Anna. Hey Lamp what's the weather?",
        // Both readers' P2 on #4274: a call whose comma speech to text
        // dropped is still a call.
        "Hello, Anna. Lamp what's the weather?",
        "Hello, Anna. Hey, Lamp what time is it?",
        "Anna. Lamp what's the weather?",
        "Anna. Lamp ơi, mấy giờ rồi?",
        "Anna. Lamp à, mấy giờ rồi?",
        "Anna. Lamp nhé, nhớ giúp.",
    ] {
        assert_eq!(wake_heard_as(heard), None, "{heard}");
    }
}

/// The Reviewer-lead's P3 on #4069: a greeting written decomposed ("chào"
/// as "cha", a combining grave and "o") is passed over whole, never cut
/// inside its accent.
#[test]
fn a_decomposed_greeting_is_passed_over_whole() {
    const NFD: &str = "Xin cha\u{300}o. Gaswa, nho\u{31b}\u{301} giu\u{301}p to\u{302}i.";
    assert_eq!(
        wake_heard_as(NFD),
        Some(("Gaswa", "nho\u{31b}\u{301} giu\u{301}p to\u{302}i."))
    );
    assert_eq!(
        wake_heard_as("Cha\u{300}o, Ramon. Nhớ giúp tôi."),
        Some(("Ramon", "Nhớ giúp tôi."))
    );
}

/// What `KEEP_HEARD` keeps for the model's "Edeland's dog is called Moe."
/// against the line held without the word: the heard line, not the wake.
#[test]
fn keep_heard_keeps_the_line_without_the_wake() {
    let (_, rest) = wake_heard_as("Edeland, my dog is called Moe.").unwrap();
    let kept =
        crate::remember::heard::heard_instead("Edeland's dog is called Moe.", Some(rest), true)
            .expect("the model's word was not heard");
    assert!(!kept.contains("Edeland"), "{kept}");
    assert!(kept.contains("my dog is called Moe"), "{kept}");
}

/// [`past_the_name_heard_as`] (#8022): on a line that names the lamp, the words past
/// its name heard as another word, which the made-skill matcher and
/// `PAI_MAKE_SKILL_ASKED`'s force both read; on a line that doesn't, or
/// one that opens with no call of the lamp, none (its own name: below).
#[test]
fn past_the_name_is_the_line_past_the_misheard_name_on_a_named_line() {
    for (said, rest) in [
        (
            "Hey, Lynn, make me a skill that hums at noon.",
            "make me a skill that hums at noon.",
        ),
        ("Hey, Lynn. Mail check.", "Mail check."),
        ("Lynn, apple file.", "apple file."),
        ("Edeland, my dog is called Moe.", "my dog is called Moe."),
    ] {
        assert_eq!(past_the_name_heard_as(said, true), Some(rest), "{said}");
        assert_eq!(past_the_name_heard_as(said, false), None, "{said}");
    }
    for said in [
        "Yes, please.",
        "Lynn.",
        "Mail check.",
        "Hello, Anna. Lamp, mail check.",
    ] {
        assert_eq!(past_the_name_heard_as(said, true), None, "{said}");
    }
}

/// [`past_the_name_heard_as`] reads past the lamp's name heard as itself too,
/// set off by a stop or a comma (kit-8101's second ROW, lamp-52e6, 20 Nov
/// 15:54: "Hey Lamp." and then the make, two sentences).
#[test]
fn past_the_name_is_the_line_past_the_lamps_own_name_too() {
    for (said, rest) in [
        (
            "Hey Lamp. Make me a skill that hums at noon.",
            "Make me a skill that hums at noon.",
        ),
        ("Lamp, apple file.", "apple file."),
        ("Hey, Lamp, mail check.", "mail check."),
    ] {
        assert_eq!(past_the_name_heard_as(said, true), Some(rest), "{said}");
        assert_eq!(past_the_name_heard_as(said, false), Some(rest), "{said}");
    }
    for said in [
        "Hey Lamp.",
        "Turn off the lamp.",
        "Hello, Anna. Lamp, mail check.",
    ] {
        assert_eq!(past_the_name_heard_as(said, true), None, "{said}");
    }
}
