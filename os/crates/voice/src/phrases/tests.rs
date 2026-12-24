use super::*;

const SECOND: usize = pai_audio::RENDER_RATE as usize;

fn mark(id: &str, at: u32) -> WordMark {
    WordMark { id: id.into(), at }
}

/// `told` as (mark, when in ms), or (end, when).
fn read(told: &[VoicePhrase]) -> Vec<(String, u64)> {
    told.iter()
        .map(|phrase| {
            assert_eq!(phrase.check(), Ok(()));
            assert_eq!(phrase.of, "line-7");
            let what = match (&phrase.mark, phrase.ended) {
                (Some(mark), _) => mark.clone(),
                (None, how) => format!("{:?}", how.unwrap()),
            };
            (what, phrase.at_us / 1_000)
        })
        .collect()
}

/// The speaker with `ms` of the reply, all of it played at `now`.
fn at(ms: u64) -> (Option<Playing>, u64) {
    let playing = Playing {
        handed: ms * SECOND as u64 / 1_000,
        until_us: 10_000_000 + ms * 1_000,
    };
    (Some(playing), 10_000_000 + ms * 1_000)
}

#[test]
fn each_phrase_is_told_just_before_it_plays_and_then_the_end() {
    let phrases = Phrases::default();
    phrases.mark(7, "line-7", mark("nod", 0));
    phrases.mark(7, "line-7", mark("lean", 10));
    phrases.mark(7, "line-7", mark("warm", 20));
    phrases.piece(7, Some("Oh, hello. "));
    phrases.samples(7, SECOND);
    // Its second sentence: "abcd efghi", ten characters into the second.
    phrases.piece(7, Some("abcdefgh ijklmnop."));
    phrases.samples(7, 2 * SECOND);
    phrases.piece_over(7);
    let (playing, now) = at(10);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("nod".into(), 10_000)]
    );
    // "lean" stands on the space before the second sentence, 1 s in: not
    // told 300 ms ahead, told 200 ms ahead, once.
    let (playing, now) = at(700);
    assert!(phrases.tick(Some(7), playing, now).is_empty());
    let (playing, now) = at(800);
    let lean = read(&phrases.tick(Some(7), playing, now));
    assert_eq!(lean.len(), 1);
    assert!(
        lean[0].0 == "lean" && lean[0].1 <= 11_000 && lean[0].1 >= 10_850,
        "{lean:?}"
    );
    // "warm": 9 of its 18 characters in, 8 of the 17 said.
    let (playing, now) = at(1_800);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("warm".into(), 11_941)]
    );
    assert_eq!(
        read(&phrases.ended(7, PhrasesEnd::Done, 13_000_000)),
        [("Done".into(), 13_000)]
    );
    // Nothing more of it, whatever still comes.
    phrases.mark(7, "line-7", mark("late", 30));
    phrases.piece(7, Some("More."));
    phrases.samples(7, SECOND);
    let (playing, now) = at(3_000);
    assert!(phrases.tick(Some(7), playing, now).is_empty());
}

/// What the route sends is all the coordinator has of an answer: the marks,
/// each piece's words before its sound, and a wait sound with none.
#[test]
fn an_answers_phrases_are_placed_by_what_the_route_sends() {
    let phrases = Phrases::default();
    let marked = |id: &str, at| ProviderOutput::Marked {
        request: 7,
        of: "line-7".into(),
        mark: mark(id, at),
    };
    let words = |text: &str, finished| ProviderOutput::Transcript {
        request: Some(7),
        text: text.into(),
        finished,
    };
    let sound = |spoken, samples| ProviderOutput::Audio {
        spoken,
        request: 7,
        sequence: 1,
        provider_event_at_us: 1,
        source_frames: samples,
        source_offset: 0,
        samples: vec![0; samples],
    };
    for sent in [
        sound(false, SECOND / 4),
        sound(false, SECOND / 4),
        marked("nod", 0),
        words("Oh, hello. ", false),
        sound(true, SECOND / 2),
        sound(true, SECOND / 2),
        ProviderOutput::PieceOver { request: 7 },
        marked("lean", 11),
        words("Sit down.", false),
        sound(true, SECOND),
        ProviderOutput::PieceOver { request: 7 },
        words("", true),
    ] {
        // As it comes: written as JSON by the one, read by the other.
        let sent = serde_json::to_vec(&sent).unwrap();
        phrases.observe(&serde_json::from_slice(&sent).unwrap());
    }
    // After half a second of wait sound, then a second of the first words.
    let (playing, now) = at(300);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("nod".into(), 10_500)]
    );
    let (playing, now) = at(1_300);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("lean".into(), 11_500)]
    );
}

#[test]
fn a_cut_drops_what_waits_and_says_so_once() {
    let phrases = Phrases::default();
    phrases.mark(7, "line-7", mark("nod", 0));
    phrases.mark(7, "line-7", mark("later", 12));
    phrases.piece(7, Some("Oh, hello. There."));
    phrases.samples(7, 3 * SECOND);
    let (playing, now) = at(100);
    assert_eq!(phrases.tick(Some(7), playing, now).len(), 1);
    // Talked over: the reply is gone.
    assert_eq!(
        read(&phrases.tick(None, None, 10_200_000)),
        [("Cut".into(), 10_200)]
    );
    phrases.samples(7, SECOND);
    assert!(phrases.tick(None, None, 10_300_000).is_empty());

    // The next line's answer begins before the coordinator has looked.
    phrases.mark(8, "line-7", mark("nod", 0));
    phrases.piece(8, Some("Yes."));
    phrases.samples(8, SECOND);
    let (playing, now) = at(0);
    assert_eq!(phrases.tick(Some(8), playing, now).len(), 1);
    phrases.piece(9, Some("No."));
    let told = phrases.tick(Some(9), None, 12_000_000);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].ended, Some(PhrasesEnd::Cut));
}

#[test]
fn an_answer_cut_unheard_and_said_in_another_lines_place_keeps_its_phrases() {
    let said = |phrases: &Phrases, request| {
        phrases.mark(request, "line-7", mark("nod", 0));
        phrases.piece(request, Some("Hello."));
        phrases.samples(request, SECOND);
    };
    let phrases = Phrases::default();
    said(&phrases, 7);
    assert!(phrases.tick(Some(7), None, 10_000_000).is_empty());
    // A noise cut it before any of it was heard: not told as an end yet.
    assert!(phrases.tick(Some(8), None, 10_100_000).is_empty());
    // The noise had no words, so its request says the answer.
    said(&phrases, 8);
    let (playing, now) = at(200);
    assert_eq!(phrases.tick(Some(8), playing, now).len(), 1);
    let over = phrases.ended(8, PhrasesEnd::Done, 12_000_000);
    assert_eq!(read(&over), [("Done".into(), 12_000)]);
    assert!(phrases.tick(None, None, 60_000_000).is_empty());

    // The same when the new request's first word is what cuts it.
    let phrases = Phrases::default();
    said(&phrases, 7);
    phrases.tick(Some(7), None, 10_000_000);
    said(&phrases, 8);
    assert!(phrases.tick(Some(8), None, u64::MAX / 2).is_empty());

    // Never said: its end comes once it can't be any more.
    let phrases = Phrases::default();
    said(&phrases, 7);
    phrases.tick(Some(7), None, 10_000_000);
    assert!(phrases.tick(None, None, 10_100_000).is_empty());
    assert!(phrases.tick(None, None, 30_000_000).is_empty());
    let told = phrases.tick(None, None, 30_100_000);
    assert_eq!(read(&told), [("Cut".into(), 10_100)]);
}

#[test]
fn what_still_comes_of_an_older_answer_leaves_the_newer_ones_marks() {
    let phrases = Phrases::default();
    phrases.piece(6, Some("Before."));
    phrases.mark(7, "line-7", mark("nod", 0));
    phrases.samples(6, SECOND);
    phrases.piece_over(6);
    phrases.piece(6, Some("More."));
    phrases.piece(7, Some("Hello."));
    phrases.samples(7, SECOND);
    let (playing, now) = at(0);
    let told = phrases.tick(Some(7), playing, now);
    assert_eq!(read(&told), [("nod".into(), 10_000)]);
}

#[test]
fn an_exact_lines_phrases_wait_for_the_pieces_before_them() {
    let phrases = Phrases::default();
    let words = vec!["One sentence. ".to_owned(), "Another one.".to_owned()];
    assert!(!phrases.has(7));
    phrases.line(7, "line-7", &[mark("nod", 0), mark("lean", 14)], words);
    assert!(phrases.has(7));
    let sound = SECOND as u64;
    // Its first piece is in; the next is being rendered.
    phrases.laid(7, &[sound], sound);
    let (playing, now) = at(900);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("nod".into(), 10_000)]
    );
    phrases.laid(7, &[sound, 2 * sound], 2 * sound);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("lean".into(), 11_000)]
    );
    // Cut, it is told at once: nothing says the rest of it later.
    assert_eq!(
        read(&phrases.tick(None, None, 11_100_000)),
        [("Cut".into(), 11_100)]
    );
    assert!(phrases.has(7), "and is never taken again");
}

#[test]
fn a_place_counts_unicode_characters_never_bytes() {
    let phrases = Phrases::default();
    // "Ừ, chào bạn. " is 13 characters and 18 bytes.
    let first = "Ừ, chào bạn. ";
    assert_eq!((first.chars().count(), first.len()), (13, 18));
    phrases.mark(7, "line-7", mark("lean", 13));
    phrases.piece(7, Some(first));
    phrases.samples(7, SECOND);
    phrases.piece(7, Some("Khỏe không?"));
    phrases.samples(7, SECOND);
    let (playing, now) = at(900);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("lean".into(), 11_000)]
    );
}

#[test]
fn words_under_no_line_tell_nothing_and_a_wait_sound_is_counted() {
    let phrases = Phrases::default();
    phrases.piece(6, Some("Hello."));
    phrases.samples(6, SECOND);
    let (playing, now) = at(500);
    assert!(phrases.tick(Some(6), playing, now).is_empty());
    assert!(phrases.ended(6, PhrasesEnd::Done, now).is_empty());

    // Half a second of wait sound, then the words.
    phrases.piece(7, None);
    phrases.samples(7, SECOND / 2);
    phrases.mark(7, "line-7", mark("nod", 0));
    phrases.piece(7, Some("[soft] Hello."));
    phrases.samples(7, SECOND);
    let (playing, now) = at(400);
    assert_eq!(
        read(&phrases.tick(Some(7), playing, now)),
        [("nod".into(), 10_500)]
    );
}

#[test]
fn while_its_sound_still_comes_a_piece_is_as_long_as_its_words_or_longer() {
    // "defghijk" after "abc": 3 of its 12 (11 characters and its last).
    let said = |sound: usize| {
        let phrases = Phrases::default();
        phrases.mark(7, "line-7", mark("lean", 4));
        phrases.piece(7, Some("abc defghijk."));
        phrases.samples(7, sound);
        let (playing, _) = at(0);
        read(&phrases.tick(Some(7), playing, 20_000_000))
    };
    // A fifth of a second in by its words; not come yet, it isn't told.
    assert_eq!(said(SECOND / 2), [("lean".into(), 20_200)]);
    assert!(said(SECOND / 8).is_empty());
    // Four seconds of it have come: a second in, so not told yet.
    assert!(said(4 * SECOND).is_empty());
}

#[test]
fn a_speech_tag_takes_no_time_and_a_piece_not_started_goes_with_the_next() {
    let phrases = Phrases::default();
    // The mark stands after the tag: the piece's first word all the same.
    phrases.mark(7, "line-7", mark("nod", 7));
    phrases.mark(7, "line-7", mark("lean", 14));
    phrases.mark(7, "line-7", mark("end", 21));
    phrases.piece(7, Some("[soft] Hello. "));
    phrases.piece_over(7);
    let (playing, now) = at(0);
    assert!(
        phrases.tick(Some(7), playing, now).is_empty(),
        "no sound yet"
    );
    phrases.piece(7, Some("Bye now"));
    phrases.samples(7, SECOND);
    phrases.piece_over(7);
    let (playing, now) = at(10);
    let told = read(&phrases.tick(Some(7), playing, now));
    assert_eq!(told, [("nod".into(), 10_000)]);
    // The second piece's first word, after the first's in one sound of a
    // second: 11 of its 18 characters in.
    let (playing, now) = at(400);
    let told = read(&phrases.tick(Some(7), playing, now));
    assert_eq!(told, [("lean".into(), 10_611)]);
    // A mark after the last word goes as the words end, not when cut.
    assert_eq!(
        read(&phrases.ended(7, PhrasesEnd::Done, 11_000_000)),
        [("end".into(), 11_000), ("Done".into(), 11_000)]
    );
}

#[test]
fn a_piece_not_started_waits_through_a_wait_sound() {
    let phrases = Phrases::default();
    phrases.mark(7, "line-7", mark("nod", 0));
    phrases.piece(7, Some("Hello. "));
    phrases.piece_over(7);
    phrases.piece(7, None);
    phrases.samples(7, SECOND);
    let (playing, now) = at(10);
    assert!(phrases.tick(Some(7), playing, now).is_empty());
    phrases.piece(7, Some("Bye now"));
    phrases.samples(7, SECOND);
    let (playing, now) = at(800);
    let told = read(&phrases.tick(Some(7), playing, now));
    assert_eq!(told, [("nod".into(), 11_000)]);
}

#[test]
fn held_back_for_a_person_no_time_is_told() {
    let phrases = Phrases::default();
    phrases.mark(7, "line-7", mark("nod", 0));
    phrases.piece(7, Some("Hello."));
    phrases.samples(7, SECOND);
    assert!(phrases.tick(Some(7), None, 10_000_000).is_empty());
    let (playing, now) = at(0);
    assert_eq!(phrases.tick(Some(7), playing, now).len(), 1);
}

/// The rest of the lamp's own line is said from the start of the sentence it
/// was cut in, and nothing once all of it played.
#[test]
fn the_rest_of_a_cut_line_begins_at_the_sentence_it_was_cut_in() {
    let story = "A small cat sat by the door. It waited all day long. Then the rain came, and it ran inside.";
    let words = [story.to_owned()];
    let whole = 6 * SECOND as u64;
    let rest = |handed| rest_of_line(&words, &[whole], whole, handed);
    assert_eq!(rest(whole).len(), 0);
    assert_eq!(rest(whole - 1), ["Then the rain came, and it ran inside."]);
    let middle = [
        "It waited all day long.",
        "Then the rain came, and it ran inside.",
    ];
    assert_eq!(rest(whole / 2), middle);
    assert_eq!(rest(1).join(" "), story);
    // In two pieces, the second still coming: the first played whole.
    let words = ["Look at that. ".to_owned(), "There it goes.".to_owned()];
    let one = SECOND as u64;
    assert_eq!(rest_of_line(&words, &[one], one, one), ["There it goes."]);
    assert_eq!(rest_of_line(&words, &[one], one + 9, one / 9).len(), 2);
    assert_eq!(
        sentences("It is 3.5 now... Yes"),
        ["It is 3.5 now...", " Yes"]
    );
}

#[test]
fn the_rest_of_a_cut_line_is_that_lines_alone() {
    let phrases = Phrases::default();
    phrases.line_cut(7, vec!["There it goes.".into()]);
    assert_eq!(phrases.rest_of(8), None);
    assert_eq!(phrases.rest_of(7), Some(vec!["There it goes.".into()]));
    phrases.line_cut(9, Vec::new());
    assert_eq!(phrases.rest_of(7), None);
    assert_eq!(phrases.rest_of(9), None);
}

/// What `told` says, in order: "began", "waits" for one cut that may still
/// be said, a mark, or how it ended.
fn steps(told: &[VoicePhrase]) -> Vec<(String, String)> {
    let step = |said: &VoicePhrase| match (&said.mark, said.ended) {
        _ if said.began == Some(true) => "began".to_owned(),
        _ if said.began == Some(false) => "waits".to_owned(),
        (Some(mark), _) => mark.clone(),
        (None, how) => format!("{how:?}"),
    };
    told.iter()
        .map(|said| (said.of.clone(), step(said)))
        .collect()
}

fn step(of: &str, step: &str) -> (String, String) {
    (of.into(), step.into())
}

#[test]
fn an_answer_with_no_mark_tells_its_start_and_its_end() {
    let phrases = Phrases::default();
    phrases.observe(&ProviderOutput::Answering {
        request: 7,
        of: "line-7".into(),
    });
    // Before any of its words, and once.
    let told = phrases.tick(Some(7), None, 10_000_000);
    assert_eq!(steps(&told), [step("line-7", "began")]);
    assert!(phrases.tick(Some(7), None, 10_100_000).is_empty());
    phrases.piece(7, Some("Hello."));
    phrases.samples(7, SECOND);
    let (playing, now) = at(200);
    assert!(phrases.tick(Some(7), playing, now).is_empty());
    let over = phrases.ended(7, PhrasesEnd::Done, 12_000_000);
    assert_eq!(steps(&over), [step("line-7", "Some(Done)")]);
    assert!(phrases.tick(None, None, 60_000_000).is_empty());
}

#[test]
fn an_answer_that_never_came_or_that_a_newer_one_replaces_ends_at_once() {
    let begin = |phrases: &Phrases, request, of: &str| {
        phrases.begin(request, of);
        phrases.tick(Some(request), None, 10_000_000)
    };
    // The route failed with no sound, then the reply is taken away.
    let phrases = Phrases::default();
    begin(&phrases, 7, "line-7");
    phrases.observe(&ProviderOutput::TurnComplete {
        request: 7,
        idle: true,
    });
    let told = phrases.tick(None, None, 10_100_000);
    assert_eq!(steps(&told), [step("line-7", "Some(Cut)")]);

    // Cut unheard, and the newer line has an answer of its own.
    let phrases = Phrases::default();
    begin(&phrases, 7, "line-7");
    let told = phrases.tick(Some(8), None, 10_100_000);
    assert_eq!(steps(&told), [step("line-7", "waits")]);
    let told = begin(&phrases, 8, "line-8");
    assert_eq!(
        steps(&told),
        [step("line-7", "Some(Cut)"), step("line-8", "began")]
    );

    // Cut unheard, and said in the newer line's place: it starts again, and
    // ends once.
    let phrases = Phrases::default();
    begin(&phrases, 7, "line-7");
    let told = phrases.tick(Some(8), None, 10_100_000);
    assert_eq!(steps(&told), [step("line-7", "waits")]);
    let told = begin(&phrases, 8, "line-7");
    assert_eq!(steps(&told), [step("line-7", "began")]);
    let over = phrases.ended(8, PhrasesEnd::Done, 12_000_000);
    assert_eq!(steps(&over), [step("line-7", "Some(Done)")]);
}
