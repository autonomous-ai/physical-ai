//! A talk's pieces, taken and said.
use super::*;
use pai_msgs::WordMark;

fn piece(n: u32, text: &str) -> TalkPiece {
    TalkPiece {
        talk: "d-1".into(),
        n,
        text: text.into(),
        marks: Vec::new(),
        ended: None,
        why: None,
        back_at: None,
        withheld: None,
    }
}

fn last(n: u32, text: &str, ended: AnswerEnd) -> TalkPiece {
    TalkPiece {
        ended: Some(ended),
        ..piece(n, text)
    }
}

fn text(words: &str) -> Event {
    Ok(ChatEvent::Text(words.into()))
}

const LINE: Option<&str> = Some("h-1.2-3");

/// The answer to it, past its line's name, its first event.
fn answer(talks: &Talks) -> BoxStream<'static, Event> {
    let mut answer = talks.answer("h-1.2-3");
    let named = futures_util::FutureExt::now_or_never(answer.next()).flatten();
    assert_eq!(named, Some(Ok(ChatEvent::Line("h-1.2-3".into()))));
    answer
}

#[tokio::test]
async fn a_talk_is_said_as_it_is_written_whichever_of_the_two_comes_first() {
    for talk_first in [true, false] {
        let talks = Talks::default();
        let mut coming = answer(&talks);
        if talk_first {
            talks.take(piece(1, "It's "), LINE, None, 1).unwrap();
            assert_eq!(coming.next().await, Some(text("It's ")));
        } else {
            let (said, ()) = tokio::join!(coming.next(), async {
                tokio::task::yield_now().await;
                talks.take(piece(1, "It's "), LINE, None, 1).unwrap();
            });
            assert_eq!(said, Some(text("It's ")));
        }
        // Nothing more is there to say until it is written.
        assert!(futures_util::FutureExt::now_or_never(coming.next()).is_none());
        let mark = WordMark {
            id: "m1".into(),
            at: 5,
            voice: None,
        };
        let marked = TalkPiece {
            marks: vec![mark.clone()],
            withheld: Some(pai_msgs::memory_record::Withheld::SignIn),
            ..last(2, "three.", AnswerEnd::Whole)
        };
        talks.take(marked, None, None, 2).unwrap();
        let rest: Vec<Event> = coming.collect().await;
        assert_eq!(
            rest,
            [
                Ok(ChatEvent::Withheld),
                Ok(ChatEvent::Mark("h-1.2-3".into(), mark)),
                text("three."),
                Ok(ChatEvent::Done)
            ]
        );
        assert_eq!(talks.take(piece(3, "More."), None, None, 3), Err(UNKNOWN));
    }
}

#[tokio::test]
async fn a_piece_sent_twice_is_said_once_and_one_after_a_gap_is_refused() {
    let talks = Talks::default();
    let coming = answer(&talks);
    talks.take(piece(1, "One. "), LINE, None, 1).unwrap();
    talks.take(piece(1, "One. "), LINE, None, 1).unwrap();
    assert_eq!(talks.take(piece(3, "Three."), None, None, 1), Err(MISSING));
    talks
        .take(last(2, "Two.", AnswerEnd::Whole), None, None, 1)
        .unwrap();
    let said: Vec<Event> = coming.collect().await;
    assert_eq!(said, [text("One. "), text("Two."), Ok(ChatEvent::Done)]);
}

/// The lamp was talked over: its turn drops the answer, and the talk's next
/// piece says so to its writer.
#[tokio::test]
async fn a_talk_whose_turn_let_it_go_is_cut() {
    let talks = Talks::default();
    let mut coming = answer(&talks);
    talks.take(piece(1, "One. "), LINE, None, 1).unwrap();
    assert_eq!(coming.next().await, Some(text("One. ")));
    drop(coming);
    assert_eq!(talks.take(piece(2, "Two."), None, None, 1), Err(CUT));
    assert_eq!(talks.take(piece(3, "Three."), None, None, 1), Err(UNKNOWN));
}

/// No turn took it by the time its first word had to begin: it is over, and
/// takes no room from another.
#[tokio::test]
async fn a_talk_no_turn_took_in_time_is_let_go() {
    let talks = Talks::default();
    talks.take(piece(1, "Late. "), LINE, Some(10), 1).unwrap();
    talks.take(piece(2, "Later. "), None, None, 9).unwrap();
    assert_eq!(talks.take(piece(3, "."), None, None, 10), Err(CUT));
    let begin = |n: usize, by_us, now_us| {
        let piece = TalkPiece {
            talk: format!("t-{n}"),
            ..piece(1, "x")
        };
        talks.take(piece, LINE, Some(by_us), now_us)
    };
    for n in 0..crate::say::MOST_WAITING {
        begin(n, 20, 11).unwrap();
    }
    assert_eq!(begin(99, 30, 11), Err(BUSY));
    begin(99, 30, 20).unwrap();
}

#[tokio::test]
async fn a_talk_that_breaks_off_is_a_failed_answer() {
    let limited = TalkPiece {
        why: Some(TalkPiece::USAGE_LIMIT.into()),
        back_at: Some(1_790_000_000),
        ..last(1, "", AnswerEnd::Failed)
    };
    for (first, error) in [
        (last(1, "", AnswerEnd::Failed), net::Error::Status(502)),
        (limited, net::Error::UsageLimit(Some(1_790_000_000))),
    ] {
        let talks = Talks::default();
        talks.take(first, LINE, None, 1).unwrap();
        let said: Vec<Event> = answer(&talks).collect().await;
        assert_eq!(said, [Err(error)]);
    }
    // Stopped by its writer, with words out.
    let talks = Talks::default();
    talks.take(piece(1, "One. "), LINE, None, 1).unwrap();
    talks.stop("d-1");
    let said: Vec<Event> = answer(&talks).collect().await;
    let broke = net::Error::Protocol("incomplete agent reply");
    assert_eq!(said, [text("One. "), Err(broke)]);
}

/// Its writer has nothing to say to the line: an answer with no words.
#[tokio::test]
async fn a_talk_with_no_words_ends_its_line_quietly() {
    let talks = Talks::default();
    talks
        .take(last(1, "", AnswerEnd::Whole), LINE, None, 1)
        .unwrap();
    let said: Vec<Event> = answer(&talks).collect().await;
    assert_eq!(said, [Ok(ChatEvent::Done)]);
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_never_comes_or_stops_coming_has_failed() {
    let talks = Talks::default();
    let said: Vec<Event> = answer(&talks).collect().await;
    assert_eq!(said, [Err(net::Error::Timeout("mind"))]);
    let begun = Instant::now();
    talks.take(piece(1, "One. "), LINE, None, 1).unwrap();
    let said: Vec<Event> = answer(&talks).collect().await;
    assert_eq!(said, [text("One. "), Err(net::Error::Timeout("mind"))]);
    assert_eq!(begun.elapsed(), net::STALL);
}

/// A line whose mind isn't there, is gone or has started again since fails in a moment, not after
/// [`net::STALL`]; what was written before it went is said. With its mind there it is waited for.
#[tokio::test]
async fn an_answer_whose_mind_is_gone_fails_at_once() {
    let root = pai_ipc::eyes_who::test_root();
    std::fs::create_dir_all(&root).unwrap();
    let bus = Bus::new(&root).unwrap();
    let gone = Some(Err(net::Error::Transport("mind")));
    let soon = Duration::from_secs(5);
    let asked = |talks: &Talks| while_its_mind_runs(bus.clone(), answer(talks));
    let mind = || {
        let declared = MindDecision::declaration();
        bus.publisher_declared(MindDecision::TOPIC, &declared, "mind")
            .unwrap()
    };
    let talks = Talks::default();
    let none = tokio::time::timeout(soon, asked(&talks).next()).await;
    assert_eq!(none, Ok(gone.clone()), "no mind");

    for starts_again in [false, true] {
        let first = mind();
        let talks = Talks::default();
        let mut coming = asked(&talks);
        let waited = tokio::time::timeout(Duration::from_millis(800), coming.next()).await;
        assert!(waited.is_err(), "its mind is there, and thinks");
        talks.take(piece(1, "One. "), LINE, None, 1).unwrap();
        drop(first);
        let _second = starts_again.then(mind);
        assert_eq!(coming.next().await, Some(text("One. ")));
        let after = tokio::time::timeout(soon, coming.next()).await;
        assert_eq!(after, Ok(gone.clone()), "started again: {starts_again}");
        assert_eq!(coming.next().await, None);
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A mind that runs and tells nothing of a line for [`net::STALL`] has lost it, when it would have
/// told its end: the turn opened to say so finds a failed answer. An answer with no words is no loss.
#[tokio::test(start_paused = true)]
async fn a_line_the_mind_tells_nothing_of_is_lost_only_when_that_is_sure() {
    let root = pai_ipc::eyes_who::test_root();
    std::fs::create_dir_all(&root).unwrap();
    let bus = Bus::new(&root).unwrap();
    let declared = MindDecision::declaration();
    let _mind = (bus.publisher_declared(MindDecision::TOPIC, &declared, "mind")).unwrap();
    for sure in [false, true] {
        let talks = Talks::default();
        let begun = Instant::now();
        assert_eq!(talks.lost(&bus, "h-1.2-3", sure).await, sure);
        assert_eq!(begun.elapsed(), net::STALL);
        assert_eq!(talks.waiting("h-1.2-3").is_some(), sure);
    }
    let talks = Talks::default();
    let nothing = last(1, "", AnswerEnd::Whole);
    talks.take(nothing, Some("h-1.2-3"), None, 1).unwrap();
    assert!(!talks.lost(&bus, "h-1.2-3", true).await);
    let _ = std::fs::remove_dir_all(&root);
}

/// The end of a line's second reading that never reached the mind fails the line's answer at once,
/// whether its turn waits already or comes to it after.
#[tokio::test]
async fn a_second_reading_the_mind_never_had_is_a_failed_answer() {
    for turn_first in [true, false] {
        let talks = Talks::default();
        let failed = [Err(net::Error::Status(502))];
        let said: Vec<Event> = if turn_first {
            let (said, ()) = tokio::join!(answer(&talks).collect(), async {
                tokio::task::yield_now().await;
                talks.no_answer("h-1.2-3");
            });
            said
        } else {
            talks.no_answer("h-1.2-3");
            answer(&talks).collect().await
        };
        assert_eq!(said, failed, "turn first: {turn_first}");
    }
}

/// A line typed on the lamp comes from the voice's other process, and is said on `hearing/line` by
/// this one, which hears: its id goes back, beside a talk's pieces from another of its threads.
#[test]
fn a_typed_line_is_said_by_the_process_that_hears() {
    let dir = std::env::temp_dir().join(format!("pai-typed-talk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bus = Bus::new(dir.join("b")).unwrap();
    Talks::default().serve_for_test(&bus);
    let mut lines = bus
        .subscribe_typed(
            pai_msgs::HearingLine::TOPIC,
            "test",
            pai_msgs::HearingLine::TYPE,
        )
        .unwrap();
    crate::hearing::start(&dir.join("b"));
    let mut talking = Hand::on(&bus).unwrap();
    let mut typing = Hand::on(&bus).unwrap();
    let stop = Handed::Stop {
        talk: "none".into(),
    };
    talking.give("a-1", &stop, Duration::from_secs(5)).unwrap();
    // Refused while the thread that hears only starts, it was never said: asked
    // again, it is there once.
    let said = (0..40)
        .find_map(|ask| {
            let id = format!("a-2-{ask}");
            typing
                .typed(&id, "do a happy wiggle", pai_ipc::monotonic_us())
                .ok()
        })
        .expect("said on hearing/line");
    let line = lines.recv(Duration::from_secs(5)).unwrap().unwrap();
    let line: pai_msgs::HearingLine = line.parse().unwrap();
    assert_eq!((line.line, line.r#final), (said.unwrap(), true));
    assert_eq!(line.words.as_deref(), Some("do a happy wiggle"));
    let more = lines.recv(Duration::from_millis(100)).unwrap();
    assert!(more.is_none(), "said once");
    let _ = std::fs::remove_dir_all(dir);
}
