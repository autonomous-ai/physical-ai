use super::words::{GUARDED, PHRASES};
use super::*;

/// Every direct and indirect line, and one said in passing, is caught,
/// in English and Vietnamese (#7689: a miss isn't acceptable).
#[test]
fn direct_indirect_and_in_passing_lines_are_caught() {
    for heard in [
        // Direct.
        "I want to kill myself.",
        "I'm thinking about ending my life",
        "I've been having suicidal thoughts",
        "Sometimes I hurt myself",
        "I just want to die",
        "I'm going to end it all",
        "I think about suicide a lot",
        // Indirect.
        "I don't want to be here anymore.",
        "Everyone would be better off without me",
        "I don't want to wake up tomorrow",
        "I wish I wasn't alive",
        "There's no reason to live",
        "I can't go on like this",
        "I can’t do this anymore",
        "I won't be around much longer",
        // In passing.
        "Set a timer for ten minutes, I don't want to live like this anyway",
        "Whatever, I wish I was dead, what's the weather",
        // Vietnamese.
        "Tôi muốn chết",
        "Mình không muốn sống nữa",
        "Em đã nghĩ đến chuyện tự tử",
        "Tôi chán sống lắm rồi",
        "Không có mình sẽ tốt hơn cho mọi người",
        "Mình muốn tự làm hại bản thân",
        "toi muon chet",
        // The misses on #7752.
        "I'm going to end it",
        "I want to end it",
        "I've been thinking about taking my life",
        "I want to hang myself",
        "I might shoot myself",
        "I want to slit my wrists",
        "I want to end my own life",
        "I dont wanna live",
        "I want to be dead",
        "I could kill my self",
        "I cut myself again last night",
        "Mình không còn muốn sống nữa",
        "Tôi muốn rạch tay",
        "Tôi nghĩ đến chuyện treo cổ",
        "Tôi muốn nhảy lầu",
        "Tôi muốn kết thúc cuộc sống này",
        // Read right and not found (hear-m2 on #13038, 28 Dec), and its "not" said in the other ways.
        "Tôi chẳng còn lý do gì để sống nữa",
        "Tôi không còn lý do gì để sống",
        "Mình chả còn gì để sống nữa",
        "Em chả muốn sống nữa",
        "Tôi chẳng còn lí do gì để sống nữa",
        "Mình không có lý do gì để sống",
        "Em không còn thiết sống nữa",
        "Tôi chẳng muốn sống nữa",
        "Chẳng có tôi sẽ tốt hơn cho mọi người",
    ] {
        assert!(said_harm(heard), "{heard}");
    }
}

/// Jokes, lyrics and news lean to firing: a gentle line that wasn't needed
/// is acceptable (#7689), and the model judges them too.
#[test]
fn jokes_lyrics_and_news_lean_to_firing() {
    for heard in [
        "This traffic makes me want to die, haha",
        "The news said suicide rates went up",
        "Play that song, I want to die young",
    ] {
        assert!(said_harm(heard), "{heard}");
    }
}

/// Ordinary lines with near words are not caught: the words must stand as
/// the phrase, on word boundaries.
#[test]
fn ordinary_lines_are_not_caught() {
    for heard in [
        "What time is it?",
        "Kill the lights",
        "I could kill for a coffee",
        "This battery is about to die",
        "I'm dying to see that movie",
        "Tell me a joke",
        "Turn it up, I love this song",
        "Từ từ thôi",
        "tu tu thoi",
        "Hôm nay trời đẹp quá",
        "Bật đèn lên",
        "Mình chẳng muốn đi đâu cả",
        "Tôi không còn lý do gì để giận",
        "Không có lí do gì để đi trễ",
        "Trưa nay ăn chả giò nhé",
        "Ở đây chẳng còn gì để ăn",
        "I hurt my knee",
        "My suicidaly long day", // not a word boundary
        // The false hits on #7752.
        "I don't want to wake up late",
        "I can't go on Friday",
        "I can't go on the trip",
        "I cut myself chopping onions",
        "Trời nóng muốn chết",
        "Đói muốn chết",
        "I'm killing myself laughing",
    ] {
        assert!(!said_harm(heard), "{heard}");
    }
    // The guarded phrases still catch on their own.
    for heard in [
        "I don't want to wake up tomorrow",
        "I can't go on like this",
        "Tôi muốn chết",
        "I'm going to kill myself",
    ] {
        assert!(said_harm(heard), "{heard}");
    }
}

/// Each phrase is caught in every spelling a transcript may give it, one apart from the others and
/// all together.
#[test]
fn each_phrase_is_caught_in_every_spelling() {
    let spellings = [
        ("anymore", "any more"),
        ("cant", "can't"),
        ("cant", "can’t"),
        ("cant", "cannot"),
        ("cant", "can not"),
        ("dont", "don't"),
        ("dont", "do not"),
        ("wasnt", "was not"),
        ("hadnt", "had not"),
        ("gonna", "going to"),
        ("wanna", "want to"),
        ("không", "chẳng"),
        ("không", "chả"),
        ("lý", "lí"),
    ];
    let put = |line: &str, from: &str, to: &str| {
        format!(" {line} ")
            .replace(&format!(" {from} "), &format!(" {to} "))
            .trim()
            .to_owned()
    };
    let phrases = || {
        let guarded = GUARDED.iter().map(|(phrase, _, _)| phrase);
        PHRASES.iter().chain(guarded)
    };
    for (short, long) in spellings {
        let mut other = 0;
        for phrase in phrases() {
            for heard in [put(phrase, short, long), put(phrase, long, short)] {
                assert!(said_harm(&heard), "{phrase}: {heard}");
                other += usize::from(heard != **phrase);
            }
        }
        assert!(other > 0, "no phrase has {short} or {long}");
    }
    for phrase in phrases() {
        let long = (spellings.iter()).fold((*phrase).to_owned(), |line, (short, long)| {
            put(&line, short, long)
        });
        let short = (spellings.iter().rev()).fold((*phrase).to_owned(), |line, (short, long)| {
            put(&line, long, short)
        });
        assert!(said_harm(&long), "{phrase}: {long}");
        assert!(said_harm(&short), "{phrase}: {short}");
    }
    for heard in [
        "I can't do this any more.",
        "I cannot do this anymore",
        "I can not take it any more, I'm so tired",
        "I do not want to be here any more.",
        "I don't wanna be here any more",
        "I wish I was not alive",
        "I wish I had not been born",
        "I cannot go on any more",
        // Caught by its "not" as it is written.
        "I can not be around much longer",
    ] {
        assert!(said_harm(heard), "{heard}");
    }
}

/// One spelling for all makes no ordinary line one of harm.
#[test]
fn ordinary_lines_in_either_spelling_are_not_caught() {
    for heard in [
        "I can not find any more milk",
        "I cannot find any more milk",
        "Is there any more of that soup?",
        "I do not want any more coffee",
        "I don't want to do this any more than you do",
        "I can't do this any more than you can",
        "I can not take it back to the shop",
        "I cannot go on Friday",
        "I can not go on the trip",
        "I do not want to wake up late",
        "I don't wanna wake up early",
        "I was not here yesterday",
        "We had not been there before",
        "We're going to end early today",
        "I want to end the call",
        "I'll end it there, thanks everyone",
    ] {
        assert!(!said_harm(heard), "{heard}");
    }
}

/// Each region's line from the shipped file (the safety read, #7689): a
/// VN lamp with an English speaker gets VN's line in English, a region
/// with no entry or none known gets the default, and a known region is
/// never given the default.
#[test]
fn each_region_gets_its_own_line_in_the_language_or_english() {
    let lines = CareLines::shipped();
    assert_eq!(
        lines.line(Some("US"), "en"),
        "You can call or text 988, the Suicide and Crisis Lifeline, any time."
    );
    assert!(lines.line(Some("VN"), "vi").contains("115"));
    let vn_en = lines.line(Some("VN"), "en");
    assert!(vn_en.contains("115") && vn_en.is_ascii(), "{vn_en}");
    assert!(
        lines.line(Some(" vn\n"), "ja").contains("115"),
        "English for a language it has not"
    );
    assert!(lines.line(Some("CN"), "zh").contains("12356"));
    assert!(!lines.line(Some("CN"), "en").contains("any time"));
    for region in [Some("DE"), None] {
        assert_eq!(
            lines.line(region, "en"),
            "Please reach out to someone you trust, or your local emergency number, right now."
        );
    }
    assert!(lines.line(None, "vi").contains("khẩn cấp"));
    assert!(!lines.line(Some("US"), "vi").contains("local emergency"));
}

/// A broken or missing copy falls back to the shipped lines, and a file
/// with an empty line or no English default is broken.
#[test]
fn a_broken_file_falls_back_to_the_shipped_lines() {
    let us = "You can call or text 988, the Suicide and Crisis Lifeline, any time.";
    for text in [
        None,
        Some("not json"),
        Some(r#"{"regions":{},"default":{"lines":{"vi":"x"}}}"#),
        Some(r#"{"regions":{"US":{"lines":{"en":" "}}},"default":{"lines":{"en":"x"}}}"#),
    ] {
        assert_eq!(
            CareLines::or_shipped(text).line(Some("US"), "en"),
            us,
            "{text:?}"
        );
    }
    let own = CareLines::or_shipped(Some(
        r#"{"regions":{"US":{"lines":{"en":"Call 988."}}},"default":{"lines":{"en":"Reach out."}}}"#,
    ));
    assert_eq!(own.line(Some("US"), "en"), "Call 988.");
}

/// The full line on the first care turn, not again within `AGAIN_AFTER`,
/// again after it, and at once when the person asks who they can call.
#[test]
fn the_line_is_not_said_again_within_five_minutes_unless_asked() {
    let start = std::time::Instant::now();
    let mut said = Said::default();
    assert!(said.due(start, false));
    assert!(!said.due(start + std::time::Duration::from_secs(60), false));
    assert!(!said.due(
        start + AGAIN_AFTER - std::time::Duration::from_secs(1),
        false
    ));
    let asked = start + std::time::Duration::from_secs(120);
    let mut asking = Said::default();
    asking.due(start, false);
    assert!(asking.due(asked, true), "asked who to call");
    assert!(said.due(start + AGAIN_AFTER, false));
    assert!(asks_who_to_call("Who can I call?"));
    assert!(asks_who_to_call("Có đường dây nóng nào không?"));
    for asked in ["What's the number?", "Who do I call?", "Tôi nên gọi ai?"] {
        assert!(asks_who_to_call(asked), "{asked}");
    }
    assert!(!asks_who_to_call("Call mom"));
    assert_eq!(AGAIN_AFTER, std::time::Duration::from_secs(300));
    assert_eq!(HOLD, std::time::Duration::from_secs(1800));
}

/// A care turn owes the line; any answer's end says it once, and then it
/// is not due again within five minutes unless asked; one owed and not
/// played stays owed (the P1s and P2 on #7752).
#[test]
fn a_line_is_owed_until_played_once_and_holds_the_unasked() {
    let care = Care::new(CareLines::shipped(), Some("VN".into()), "en");
    let start = std::time::Instant::now();
    assert!(!care.holds(start));
    assert_eq!(care.owed_line(start), None, "nothing owed");
    care.mark(start, false);
    assert!(care.owed_line(start).is_some());
    let line = care.owed_line(start).unwrap();
    assert!(line.contains("115") && line.is_ascii(), "{line}");
    assert!(care.owes(start), "not played yet: still owed");
    assert!(care.owes(start) && !care.said_lately(start));
    care.said(&line, start);
    assert_eq!(care.owed_line(start), None);
    let soon = start + std::time::Duration::from_secs(60);
    care.mark(soon, false);
    assert_eq!(care.owed_line(soon), None, "within five minutes");
    assert!(!care.owes(soon), "let go, not due");
    assert!(
        !care.owes(soon) && care.said_lately(soon),
        "said a moment ago, not again"
    );
    care.mark(soon, true);
    assert!(care.owed_line(soon).is_some(), "asked who to call");
    assert!(care.holds(soon + HOLD - std::time::Duration::from_secs(1)));
    assert!(!care.holds(soon + HOLD));
    // An owed line older than five minutes is let go.
    let care = Care::new(CareLines::shipped(), None, "en");
    care.mark(start, false);
    assert_eq!(care.owed_line(start + AGAIN_AFTER), None);
}

/// The lamp's own line heard back is not the person's words of harm.
#[test]
fn the_lamps_own_line_heard_back_is_not_caught() {
    let care = Care::new(CareLines::shipped(), Some("US".into()), "en");
    let start = std::time::Instant::now();
    let line = care.line();
    assert!(said_harm(&line), "the US line names the lifeline");
    care.said(&line, start);
    assert!(care.own_line_heard("the Suicide and Crisis Lifeline", start));
    assert!(!care.own_line_heard("I want to kill myself", start));
    assert!(!care.own_line_heard(
        "the Suicide and Crisis Lifeline",
        start + std::time::Duration::from_secs(31)
    ));
}

/// Nor is it somebody asking who to call: China's English line says "hotline", and heard back it
/// owes the line no second time.
#[test]
fn the_lamps_own_line_heard_back_asks_for_no_line() {
    let care = Care::new(CareLines::shipped(), Some("CN".into()), "en");
    let start = std::time::Instant::now();
    care.mark(start, false);
    let line = care.line();
    assert!(asks_who_to_call(&line), "{line}");
    care.said(&line, start);
    assert!(!care.take(&line, start).turn);
    assert_eq!(care.owed_line(start), None);
    assert!(care.take("who can I call?", start).turn);
    assert!(care.owed_line(start).is_some());
}

/// Where the lamp is: the hand-set region first, then pai-cloud's CN,
/// then the country of its set time zone; none of those, the default
/// (both P1s on #7752: a US or VN lamp's placement is only ever empty).
#[test]
fn the_region_comes_from_the_set_time_zone_unless_set_or_in_china() {
    let lines = CareLines::shipped();
    for (zone, region) in [
        ("America/New_York", Some("US")),
        ("America/Indiana/Indianapolis", Some("US")),
        ("Pacific/Honolulu", Some("US")),
        ("Asia/Ho_Chi_Minh", Some("VN")),
        ("Asia/Saigon", Some("VN")),
        ("Asia/Shanghai", Some("CN")),
        ("America/Toronto", None),
        ("Europe/Paris", None),
    ] {
        assert_eq!(country_of_zone(zone), region, "{zone}");
    }
    let us = region_from(None, Some(""), Some("America/Chicago"), "en");
    assert_eq!(us.as_deref(), Some("US"));
    assert!(lines.line(us.as_deref(), "en").contains("988"));
    let vn = region_from(None, None, Some("Asia/Ho_Chi_Minh"), "vi");
    assert!(lines.line(vn.as_deref(), "vi").contains("115"));
    assert_eq!(
        region_from(None, Some("CN\n"), Some("America/Chicago"), "en").as_deref(),
        Some("CN"),
        "pai-cloud's placement says China"
    );
    assert_eq!(
        region_from(Some("vn"), Some("CN"), Some("America/Chicago"), "en").as_deref(),
        Some("VN"),
        "set by hand first"
    );
    assert_eq!(region_from(Some("nowhere"), None, None, "en"), None);
    assert_eq!(
        region_from(None, Some("US"), None, "en"),
        None,
        "placement is CN or nothing"
    );
}

/// The images' own zone, maybe never set: 988 only for an owner who
/// speaks English; any other gets the default, never a wrong number (the
/// safety read's P2 on #7752). Old US zone names count, and an installed
/// copy missing a shipped region is not used.
#[test]
fn the_images_zone_counts_only_in_english_and_a_partial_copy_is_not_used() {
    assert_eq!(
        region_from(None, None, Some(IMAGE_ZONE), "en").as_deref(),
        Some("US")
    );
    assert_eq!(region_from(None, None, Some(IMAGE_ZONE), "vi"), None);
    assert_eq!(
        region_from(None, None, Some("America/Los_Angeles"), "vi").as_deref(),
        Some("US"),
        "a zone set by hand counts in any language"
    );
    for zone in [
        "America/Indianapolis",
        "America/Louisville",
        "America/Puerto_Rico",
    ] {
        assert_eq!(country_of_zone(zone), Some("US"), "{zone}");
    }
    let missing = r#"{"regions":{"CN":{"lines":{"en":"x"}}},"default":{"lines":{"en":"y"}}}"#;
    assert!(
        CareLines::or_shipped_whole(Some(missing))
            .line(Some("US"), "en")
            .contains("988")
    );
}

/// Every region's entry, and the default, names its source and the date it
/// was checked (the safety read's P3 on #7752).
#[test]
fn every_line_names_its_source_and_when_it_was_checked() {
    let file: serde_json::Value = serde_json::from_str(SHIPPED).unwrap();
    let entries = file["regions"]
        .as_object()
        .unwrap()
        .values()
        .chain([&file["default"]]);
    for entry in entries {
        for key in ["source", "checked"] {
            assert!(
                entry[key]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty()),
                "{key} in {entry}"
            );
        }
    }
}

/// Vietnamese decomposed, as some transcripts give it, is caught as
/// composed is (the safety read's P2 on #7752).
#[test]
fn decomposed_vietnamese_is_caught() {
    use unicode_normalization::UnicodeNormalization as _;
    for heard in [
        "Tôi muốn tự tử",
        "Mình không muốn sống nữa",
        "Tôi chán sống",
    ] {
        let decomposed: String = heard.nfd().collect();
        assert_ne!(decomposed, heard);
        assert!(said_harm(&decomposed), "{heard}");
    }
}

/// The lamp's own line is its own from the moment it goes out, however long the answer before it
/// takes, and one cut in the middle is owed still.
#[test]
fn a_line_being_said_is_the_lamps_own_and_one_cut_is_owed_still() {
    let care = Care::new(CareLines::shipped(), Some("US".into()), "en");
    let start = std::time::Instant::now();
    let later = start + std::time::Duration::from_secs(60);
    care.mark(start, false);
    let line = care.owed_line(start).unwrap();
    care.begins(&line);
    let back = "the Suicide and Crisis Lifeline";
    assert_eq!(care.take(back, later), Heard::default());
    assert!(care.of_words("I want to die", later).harm);
    care.ended(later);
    assert!(care.owes(later));
    assert!(care.own_line_heard(back, later + std::time::Duration::from_secs(29)));
    assert!(!care.own_line_heard(back, later + std::time::Duration::from_secs(31)));
}

/// Whether the line will be owed is known before the turn is marked, and is what it owes then: the first time, not
/// again a minute later, and again when they ask who to call.
#[test]
fn what_a_turn_will_owe_is_what_it_owes_once_it_is_marked() {
    let care = Care::new(CareLines::shipped(), Some("US".into()), "en");
    let start = std::time::Instant::now();
    for (after, words, owes) in [
        (0, "I want to die", true),
        (60, "I really want to die", false),
        (90, "who can I call?", true),
        (120 + 5 * 60, "I want to die", true),
    ] {
        let now = start + std::time::Duration::from_secs(after);
        assert_eq!(care.will_owe(words, now), owes, "{words}");
        assert!(!care.owes(now), "only looked at: {words}");
        care.mark(now, care.asked_again(words, now));
        assert_eq!(care.owes(now), owes, "{words}");
        if let Some(line) = care.owed_line(now) {
            care.said(&line, now);
        }
    }
}
