use super::*;

const SECOND: usize = pai_audio::RENDER_RATE as usize;

fn mark(id: &str, at: u32) -> WordsMark {
    WordsMark { id: id.into(), at }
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
    assert!(phrases.tick(Some(8), None, 11_000_000).is_empty());
    phrases.piece(9, Some("No."));
    let told = phrases.tick(Some(9), None, 12_000_000);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].ended, Some(PhrasesEnd::Cut));
}

#[test]
fn an_answer_with_no_mark_tells_nothing_and_a_wait_sound_is_counted() {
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
    let (playing, now) = at(10);
    let told = read(&phrases.tick(Some(7), playing, now));
    assert_eq!(told, [("nod".into(), 10_000), ("lean".into(), 10_000)]);
    // A mark after the last word goes as the words end, not when cut.
    assert_eq!(
        read(&phrases.ended(7, PhrasesEnd::Done, 11_000_000)),
        [("end".into(), 11_000), ("Done".into(), 11_000)]
    );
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
