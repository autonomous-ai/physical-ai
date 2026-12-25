//! What a line was is `pai-call`'s settled verdict, and nothing else (contract
//! 0.114, [`crate::settled`]): the words go out first, the turn waits for it,
//! and the same words are answered or stopped as it says.
use super::*;
use crate::{
    pause_judged::{PauseAnswers, tests::judged},
    settled::{Settled, tests::verdict},
};
use pai_msgs::{CallKind, CallVerdict, CalledWhy, Finished};

/// A second reading that brought `words`, or that wasn't made.
fn brought(words: &str) -> ReadAgain {
    ReadAgain {
        words: words.to_owned(),
        none_heard: false,
    }
}

/// One line, "Stop the timer.", said over the lamp's answer and settled as
/// `why` and `kind`: its events, and how often the model was asked for it.
async fn settled_as(
    request: u64,
    why: Option<CalledWhy>,
    kind: Option<CallKind>,
) -> (Vec<String>, usize) {
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("Stop the timer.".to_owned())].into()),
        chats: Mutex::new([vec![text("It's off."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let settled = Arc::new(Settled::default());
    let (told, judge) = (settled.clone(), settled.clone());
    let mut engine = engine
        // The voice's own stop rule is on, and is not asked.
        .ending_spoken_stops(true)
        .telling_every_line(Arc::new(move |request, words| {
            assert_eq!(words, "Stop the timer.");
            let line = format!("settled-line-{request}");
            crate::hearing::line_is(request, Some(&line));
            told.take(verdict(&line, why, kind));
        }))
        .heeding(Arc::new(move |request, _, _, _, _| {
            let said = judge.now(request).expect("judged only once settled");
            match crate::settled::answered(&said) {
                crate::attention::Verdict::Play(_) => None,
                crate::attention::Verdict::Hold(why) => Some(why),
            }
        }))
        .settling(settled);
    engine.submit(start_over(request));
    engine.submit(audio(request, 1));
    engine.submit(end(request));
    let events = turn(&mut engine).await;
    let asked = script.asked.lock().unwrap().len();
    (events, asked)
}

#[tokio::test(start_paused = true)]
async fn the_same_words_are_a_stop_or_a_request_as_pai_call_says() {
    let (events, asked) = settled_as(9_321, Some(CalledWhy::Window), None).await;
    assert_eq!(asked, 1, "a request is the model's: {events:?}");
    for (request, why, kind) in [
        (9_322, Some(CalledWhy::Window), Some(CallKind::Stop)),
        (9_323, Some(CalledWhy::Window), Some(CallKind::Pause)),
        (9_324, Some(CalledWhy::ForMe), None),
        (9_325, None, None),
    ] {
        let (events, asked) = settled_as(request, why, kind).await;
        assert_eq!(asked, 0, "{why:?} {kind:?}: {events:?}");
        assert!(
            !events.iter().any(|event| event.starts_with("said:")),
            "{why:?} {kind:?}: {events:?}"
        );
    }
}

/// A line whose final words came back empty over the lamp's answer: the words
/// on the way are told whatever they say, and it is a stop only as `pai-call`
/// says.
#[tokio::test]
async fn words_on_the_way_are_told_and_not_judged_here() {
    for (request, words, kind) in [
        (9_331, "Stop Lamp.", Some(CallKind::Stop)),
        (9_332, "Stop Lamp.", None),
        (9_333, "Tell me", None),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            said: Mutex::new([vec![words.to_owned()]].into()),
            chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let judge = settled.clone();
        let told: Arc<Mutex<Vec<String>>> = Arc::default();
        let every = told.clone();
        let mut engine = engine
            .ending_spoken_stops(true)
            .telling_every_line(Arc::new(move |request, words| {
                every.lock().unwrap().push(words.to_owned());
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                judge.take(verdict(&line, Some(CalledWhy::Window), kind));
            }))
            .settling(settled);
        engine.submit(start_over(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        let events = turn(&mut engine).await;
        assert_eq!(*told.lock().unwrap(), [words]);
        assert_eq!(
            events.contains(&format!("stop:{request}")),
            kind.is_some(),
            "{words:?} {kind:?}: {events:?}"
        );
    }
}

/// A line in the clear whose final words came back empty (hear-m2 on #12831, 24
/// Dec: 13 lines `pai-call` had said were for the lamp lost their words here):
/// the words on the way are told, and asked as `pai-call` says, by the window as
/// by the name. A result that is not final gives way to the next.
#[tokio::test]
async fn words_on_the_way_are_asked_when_pai_call_says_they_were_for_the_lamp() {
    for (request, why) in [
        (9_334, Some(CalledWhy::Window)),
        (9_335, Some(CalledWhy::Name)),
        (9_336, None),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            said: Mutex::new([vec!["Win I".to_owned(), "When is lunch?".to_owned()]].into()),
            said_finals: Mutex::new([vec![false, false]].into()),
            chats: Mutex::new([vec![text("At noon."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (tell, judge) = (settled.clone(), settled.clone());
        let told: Arc<Mutex<Vec<String>>> = Arc::default();
        let every = told.clone();
        let mut engine = engine
            .telling_unfinished_words(true)
            .telling_every_line(Arc::new(move |request, words| {
                every.lock().unwrap().push(words.to_owned());
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                tell.take(verdict(&line, why, None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        let events = turn(&mut engine).await;
        assert_eq!(*told.lock().unwrap(), ["When is lunch?"], "{why:?}");
        let expected = if why.is_some() {
            vec![vec![Message::user("When is lunch?".to_owned())]]
        } else {
            vec![]
        };
        assert_eq!(
            *script.asked.lock().unwrap(),
            expected,
            "{why:?}: {events:?}"
        );
    }
}

/// A line longer than the sound kept for the next one, so that its words come
/// on their own: a shorter one's all goes first in the next line's.
async fn long_line(engine: &mut Engine, request: u64) {
    engine.submit(start(request));
    for sequence in 1..=(KEPT_SAMPLES / pai_audio::CAPTURE_SAMPLES) as u64 + 1 {
        engine.submit(audio(request, sequence));
        tokio::task::yield_now().await;
    }
    engine.submit(end(request));
}

/// hear-m2's 10:19:58 (#12464, 24 Dec): a request's words came back after a
/// newer sound had begun, and nothing was asked. Settled as called, it is asked
/// in the newer line's turn, once: alone when that one had no words or was not
/// called, beside it when it was. Not called, or let go by a stop, it is
/// not asked.
#[tokio::test(start_paused = true)]
async fn a_called_line_overtaken_by_a_newer_one_is_still_asked() {
    let window = Some(CalledWhy::Window);
    let story = "Tell me a story.";
    for (at, (first, newer, second, asks)) in [
        (window, "", (None, None), Some(story)),
        (window, "Dinner is ready.", (None, None), Some(story)),
        (window, "A long one.", (window, None), Some("A long one.")),
        (window, "Stop.", (window, Some(CallKind::Stop)), None),
        (None, "", (None, None), None),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let base = 9_341 + 10 * at as u64;
        let script = Arc::new(Script {
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new([Ok(story.to_owned()), Ok(newer.to_owned())].into()),
            chats: Mutex::new([vec![text("Once."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let (why, kind) = if request == base {
                    (first, None)
                } else {
                    second
                };
                told.take(verdict(&line, why, kind));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        engine.submit(audio(base + 1, 1));
        engine.submit(end(base + 1));
        turn_within(&mut engine, Duration::from_secs(5)).await;
        let asked = script.asked.lock().unwrap();
        let expected: Vec<_> = asks
            .iter()
            .map(|words| vec![Message::user((*words).to_owned())])
            .collect();
        assert_eq!(*asked, expected, "{newer:?}");
        let beside = engine.shared.overtaken.beside(base + 1);
        let beside: Vec<_> = beside.iter().map(|line| line.words.as_str()).collect();
        let both = asks == Some(newer);
        assert_eq!(beside, if both { vec![story] } else { vec![] }, "{newer:?}");
    }
}

/// A line called while an older one's words are still out, and overtaken in its
/// turn: the third sound's turn asks both, each as itself, once.
#[tokio::test(start_paused = true)]
async fn two_called_lines_overtaken_in_turn_are_both_asked() {
    let _thread = thread_held();
    let base = 9_501;
    let script = Arc::new(Script {
        finish_after: Some(Duration::from_millis(800)),
        heard: Mutex::new(
            ["Tell me a story.", "A long one.", ""]
                .map(|words| Ok(words.to_owned()))
                .into(),
        ),
        chats: Mutex::new([vec![text("Once."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let settled = Arc::new(Settled::default());
    let (told, judge) = (settled.clone(), settled.clone());
    let mut engine = engine
        .telling_every_line(Arc::new(move |request, _| {
            let line = format!("settled-line-{request}");
            crate::hearing::line_is(request, Some(&line));
            let why = (request < base + 2).then_some(CalledWhy::Window);
            told.take(verdict(&line, why, None));
        }))
        .heeding(Arc::new(move |request, _, _, _, _| {
            let said = judge.now(request).expect("judged only once settled");
            match crate::settled::answered(&said) {
                crate::attention::Verdict::Play(_) => None,
                crate::attention::Verdict::Hold(why) => Some(why),
            }
        }))
        .settling(settled);
    for request in base..base + 3 {
        if request < base + 2 {
            long_line(&mut engine, request).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
        } else {
            engine.submit(start(request));
            engine.submit(audio(request, 1));
            engine.submit(end(request));
        }
    }
    turn_within(&mut engine, Duration::from_secs(5)).await;
    assert_eq!(
        *script.asked.lock().unwrap(),
        [vec![Message::user("A long one.".to_owned())]]
    );
    assert_eq!(
        engine
            .shared
            .overtaken
            .beside(base + 2)
            .iter()
            .map(|line| line.words.as_str())
            .collect::<Vec<_>>(),
        ["Tell me a story."]
    );
}

/// An overtaken line whose words say a person might harm themselves is asked
/// whatever its verdict, alone or beside a newer line, and the turn that asks
/// it is a care turn.
#[tokio::test(start_paused = true)]
async fn an_overtaken_line_of_self_harm_is_a_care_turn() {
    let harm = "honestly I want to kill myself";
    for (at, (newer, called, asked)) in [
        ("", None, harm),
        ("A long one.", Some(CalledWhy::Window), "A long one."),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let base = 9_521 + 10 * at as u64;
        let script = Arc::new(Script {
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new([Ok(harm.to_owned()), Ok(newer.to_owned())].into()),
            chats: Mutex::new([vec![text("I'm here."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let care = Arc::new(super::care_turn::care(Some("US")).unwrap());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let mut engine = engine
            .caring(Some(care.clone()))
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                // The line of self-harm is not called.
                let why = called.filter(|_| request > base);
                told.take(verdict(&line, why, None));
            }))
            .settling(settled);
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        engine.submit(audio(base + 1, 1));
        engine.submit(end(base + 1));
        turn_within(&mut engine, Duration::from_secs(5)).await;
        assert_eq!(
            *script.asked.lock().unwrap(),
            [vec![Message::user(asked.to_owned())]]
        );
        let beside = engine.shared.overtaken.beside(base + 1);
        assert_eq!(beside.iter().any(|line| line.words == harm), at == 1);
        assert!(care.is_turn(base + 1), "{newer:?}");
    }
}

/// A line overtaken with its words in and its verdict still out is asked once
/// the verdict comes, in the newer line's turn, and its words are told once.
#[tokio::test(start_paused = true)]
async fn a_line_overtaken_as_it_waits_for_its_verdict_is_asked() {
    let _thread = thread_held();
    let base = 9_541;
    let story = "Tell me a story.";
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(story.to_owned()), Ok(String::new())].into()),
        chats: Mutex::new([vec![text("Once."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let settled = Arc::new(Settled::default());
    let every: Arc<Mutex<Vec<(u64, String)>>> = Arc::default();
    let (told, kept) = (settled.clone(), every.clone());
    let mut engine = engine
        .telling_every_line(Arc::new(move |request, words| {
            kept.lock().unwrap().push((request, words.to_owned()));
            let line = format!("settled-line-{request}");
            crate::hearing::line_is(request, Some(&line));
            let told = told.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let why = (request == base).then_some(CalledWhy::Window);
                told.take(verdict(&line, why, None));
            });
        }))
        .settling(settled);
    long_line(&mut engine, base).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    engine.submit(start(base + 1));
    engine.submit(audio(base + 1, 1));
    engine.submit(end(base + 1));
    turn_within(&mut engine, Duration::from_secs(5)).await;
    assert_eq!(
        *script.asked.lock().unwrap(),
        [vec![Message::user(story.to_owned())]]
    );
    let every = every.lock().unwrap();
    let first: Vec<_> = every.iter().filter(|(of, _)| *of == base).collect();
    assert_eq!(first, [&(base, story.to_owned())]);
}

/// "No words" is said only of the sound speech to text has listened to: it says
/// when the newest of that was read, and nothing of what came after.
#[test]
fn no_words_so_far_says_how_far_was_listened_to() {
    let mut own = crate::second_provider::OwnWords::default();
    let none = |through| net::Listened {
        through,
        word_at: None,
        settled: None,
        ..net::Listened::default()
    };
    // A second of the line before it, then its own, read every 10 ms from 5 s.
    own.carried(pai_audio::CAPTURE_RATE as usize);
    for block in 1..=100 {
        own.sent(pai_audio::CAPTURE_SAMPLES, 5_000_000 + block * 10_000);
    }
    assert_eq!(own.none_through(), None);
    own.listened(none(1.0));
    assert_eq!(own.none_through(), None);
    own.listened(none(1.505));
    assert_eq!(own.none_through(), Some(5_500_000));
    own.listened(none(2.0));
    assert_eq!(own.none_through(), Some(6_000_000));
    own.listened(net::Listened {
        through: 2.0,
        word_at: Some(1.7),
        settled: None,
        ..net::Listened::default()
    });
    assert_eq!(own.none_through(), None);
}

/// A line's words so far are told while it is still being said, each time
/// speech to text settles more of it (contract 0.158). Words not settled yet
/// are not told, and neither is the end of the request before it, sent again as
/// its beginning, by itself.
#[tokio::test]
async fn an_open_lines_words_are_told_as_they_are_settled() {
    let result = |through, word_at, settled: Option<&str>| net::Listened {
        through,
        word_at,
        settled: settled.map(str::to_owned),
        ..net::Listened::default()
    };
    for (at, (results, expected)) in [
        (
            vec![
                result(0.1, Some(0.05), None),
                result(0.2, Some(0.1), Some("Hey Lamp,")),
                result(0.3, None, None),
                result(0.4, Some(0.3), Some("what time is it?")),
            ],
            vec!["Hey Lamp,", "Hey Lamp, what time is it?"],
        ),
        (vec![result(0.4, None, None)], vec![]),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let request = 9_951 + at as u64;
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Hey Lamp, what time is it?".to_owned())].into()),
            listened_to: Mutex::new([results].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let told: Arc<Mutex<Vec<String>>> = Arc::default();
        let so_far = told.clone();
        let mut engine = engine
            .telling_words_so_far(Arc::new(move |of, words, _| {
                assert_eq!(of, request);
                so_far.lock().unwrap().push(words.to_owned());
            }))
            .settling(Arc::new(Settled::default()));
        engine.submit(start(request));
        for sequence in 1..=50 {
            engine.submit(audio(request, sequence));
            tokio::task::yield_now().await;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(*told.lock().unwrap(), expected, "case {at}");
    }
}

/// A called request is asked while a newer sound is still open, and its answer
/// is said over that sound as soon as it is there (the PM's yes of 24 Dec, on
/// #12831). A word of the sound's own keeps the sound open; the end of the
/// request itself, sent again as the sound's beginning, is no such word.
#[tokio::test(start_paused = true)]
async fn a_called_line_is_answered_over_a_sound_with_no_words_of_its_own() {
    let story = "Tell me a story.";
    // The request's last 1.5 s go first in the newer sound.
    let listened = |through, word_at| net::Listened {
        through,
        word_at,
        settled: None,
        ..net::Listened::default()
    };
    for (at, (results, newer, over)) in [
        (vec![listened(2.0, None)], "", true),
        (
            vec![listened(1.5, Some(1.2)), listened(2.0, None)],
            "a story.",
            true,
        ),
        // Only the request's end was listened to so far.
        (vec![listened(1.5, None)], "", false),
        (vec![listened(2.0, Some(1.7))], "Dinner is ready.", false),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let base = 9_601 + 10 * at as u64;
        let script = Arc::new(Script {
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new([Ok(story.to_owned()), Ok(newer.to_owned())].into()),
            listened_to: Mutex::new([vec![], results].into()),
            chats: Mutex::new([vec![text("Once."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                // The newer sound's words are not called.
                let why = (request == base).then_some(CalledWhy::Window);
                told.take(verdict(&line, why, None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        // Half a second of its own, so all of `results` is about sound sent.
        for sequence in 1..=50 {
            engine.submit(audio(base + 1, sequence));
            tokio::task::yield_now().await;
        }
        let mut ready = false;
        while let Ok(event) = tokio::time::timeout(Duration::from_secs(5), engine.next()).await {
            if let ProviderOutput::AnswerReady {
                request,
                ready: now,
                ..
            } = event
            {
                assert_eq!((request, now), (base + 1, true));
                ready = true;
                break;
            }
        }
        assert_eq!(ready, over, "case {at}");
        assert_eq!(
            *script.asked.lock().unwrap(),
            [vec![Message::user(story.to_owned())]],
            "asked while the sound is open, case {at}"
        );
        engine.submit(end(base + 1));
        let events = turn_within(&mut engine, Duration::from_secs(5)).await;
        // Also over a sound that ended by itself: the coordinator is told
        // before the first of it, so the next sound doesn't cut it unheard.
        let told = format!("answer_ready:{}:true", base + 1);
        let of = |wanted: &str| events.iter().position(|event| event == wanted);
        assert!(
            of(&told).is_some_and(|told| of("said:Once.").is_some_and(|said| told < said)),
            "case {at}: {events:?}"
        );
        assert_eq!(script.asked.lock().unwrap().len(), 1, "case {at}");
    }
}

/// A line asked in its own turn, and the next begun before a sound of its answer
/// (Reviewer 4): the next one's ask says that nobody heard it. An answer that was
/// over with no words is no such one.
#[tokio::test]
async fn an_answer_overtaken_before_its_first_sound_is_told_as_unheard() {
    for (at, worded) in [true, false].into_iter().enumerate() {
        let _thread = thread_held();
        let base = 9_871 + 10 * at as u64;
        let first = if worded {
            vec![text("Ten minutes."), Ok(ChatEvent::Done)]
        } else {
            vec![Ok(ChatEvent::Done)]
        };
        let script = Arc::new(Script {
            first_event_after: Some(Duration::from_millis(500)),
            heard: Mutex::new(
                ["Set a timer for ten minutes.", "And turn on the light."]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            chats: Mutex::new([first, vec![text("Both are done."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine.submit(start(base));
        engine.submit(audio(base, 1));
        engine.submit(end(base));
        if worded {
            until_the_agent_asked(&mut engine, &script, 1).await;
        } else {
            turn(&mut engine).await;
        }
        engine.submit(start(base + 1));
        engine.retire_through(base);
        engine.submit(audio(base + 1, 1));
        engine.submit(end(base + 1));
        let said = said_by(&mut engine, base + 1).await.concat();
        assert_eq!(said, "Both are done.", "worded: {worded}");
        let cuts = [None, worded.then_some((base, 0))];
        assert_eq!(*script.cuts.lock().unwrap(), cuts, "worded: {worded}");
        assert_eq!(*script.unheard.lock().unwrap(), [false, worded]);
    }
}

/// Three called lines in a row, no answer of theirs heard (Reviewer 4): each ask
/// is told of the one before it, so none is lost. The second is asked ahead,
/// over the third's sound, or in its own turn, its answer then cut unheard.
#[tokio::test(start_paused = true)]
async fn of_three_called_lines_in_a_row_each_ask_is_told_of_the_one_before() {
    for (at, ahead) in [true, false].into_iter().enumerate() {
        let _thread = thread_held();
        let base = 9_841 + 10 * at as u64;
        let third = if ahead { "" } else { "And close the blind." };
        let mut chats = vec![
            vec![text("Ten minutes. ")],
            vec![text("Both are done."), Ok(ChatEvent::Done)],
        ];
        if !ahead {
            chats.push(vec![text("All three are done."), Ok(ChatEvent::Done)]);
        }
        let script = Arc::new(Script {
            hold_chat: true,
            first_event_after: Some(Duration::from_secs(1)),
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new(
                [
                    "Set a timer for ten minutes.",
                    "And turn on the light.",
                    third,
                ]
                .map(|words| Ok(words.to_owned()))
                .into(),
            ),
            chats: Mutex::new(chats.into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let called = request < base + 2 || !ahead;
                told.take(verdict(&line, called.then_some(CalledWhy::Window), None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        for sequence in 1..=(KEPT_SAMPLES / pai_audio::CAPTURE_SAMPLES) as u64 + 1 {
            engine.submit(audio(base + 1, sequence));
            tokio::task::yield_now().await;
        }
        until_the_agent_asked(&mut engine, &script, 1).await;
        engine.submit(end(base + 1));
        if ahead {
            tokio::time::sleep(Duration::from_millis(300)).await;
        } else {
            until_the_agent_asked(&mut engine, &script, 2).await;
        }
        engine.submit(start(base + 2));
        engine.retire_through(base + 1);
        engine.submit(audio(base + 2, 1));
        if ahead {
            until_the_agent_asked(&mut engine, &script, 2).await;
        }
        engine.submit(end(base + 2));
        let said = said_by(&mut engine, base + 2).await.concat();
        let (expected, cuts, unheard) = if ahead {
            (
                "Both are done.",
                vec![None, Some((base, 0))],
                vec![false, true],
            )
        } else {
            (
                "All three are done.",
                vec![None, Some((base, 0)), Some((base + 1, 0))],
                vec![false, true, true],
            )
        };
        assert_eq!(said, expected, "ahead: {ahead}");
        assert_eq!(*script.cuts.lock().unwrap(), cuts, "ahead: {ahead}");
        assert_eq!(*script.unheard.lock().unwrap(), unheard, "ahead: {ahead}");
    }
}

/// Two called lines, the second begun before the first's words were back: the
/// first is asked while the second is still open, and the second's ask says that
/// nobody heard that answer. It never waits for the agent to be done with the
/// first (Reviewer 4: an act of that one can wait for the second's words). A
/// stop between the first and a later sound lets the first's answer go.
#[tokio::test(start_paused = true)]
async fn an_answer_asked_ahead_is_told_as_unheard_or_let_go_by_a_stop() {
    for (at, stopped) in [false, true].into_iter().enumerate() {
        let _thread = thread_held();
        let base = 9_801 + 10 * at as u64;
        let second = if stopped { "" } else { "Turn on the light." };
        let script = Arc::new(Script {
            hold_chat: true,
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new(
                ["What time is it?", second, ""]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            chats: Mutex::new(
                [
                    vec![text("It's three. ")],
                    vec![text("It's three, and it's on."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let why = (request == base || !stopped).then_some(CalledWhy::Window);
                told.take(verdict(&line, why, None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        engine.submit(audio(base + 1, 1));
        while tokio::time::timeout(Duration::from_secs(5), engine.next())
            .await
            .is_ok()
        {}
        assert_eq!(script.asked.lock().unwrap().len(), 1, "stopped: {stopped}");
        if stopped {
            engine.stop_through(base + 1);
            engine.submit(start(base + 2));
            engine.submit(audio(base + 2, 1));
            engine.submit(end(base + 2));
            assert_eq!(said_by(&mut engine, base + 2).await.concat(), "");
            assert_eq!(script.asked.lock().unwrap().len(), 1);
        } else {
            engine.submit(end(base + 1));
            let said = said_by(&mut engine, base + 1).await.concat();
            assert_eq!(said, "It's three, and it's on.");
            assert_eq!(*script.cuts.lock().unwrap(), [None, Some((base, 0))]);
            assert_eq!(*script.unheard.lock().unwrap(), [false, true]);
        }
    }
}

/// hear-m2's story of 24 Dec 11:54:14: a sound with no words cut it in its
/// middle, and a newer sound began before that one was judged. The newer one
/// asks the mind what is said now, told how much was heard. When the first
/// sound had a person's words after all, the story is over.
#[tokio::test]
async fn a_story_cut_by_one_sound_after_another_is_still_the_minds_to_go_on_with() {
    for (at, (second, goes_on)) in [("", true), ("Dinner is ready.", false)]
        .into_iter()
        .enumerate()
    {
        let _thread = thread_held();
        let base = 9_701 + 10 * at as u64;
        let script = Arc::new(Script {
            finish_after: Some(Duration::from_millis(300)),
            heard: Mutex::new(
                ["Tell me a story.", second, ""]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            chats: Mutex::new(
                [
                    vec![
                        text("Once upon a time. The keeper lit the lamp."),
                        Ok(ChatEvent::Done),
                    ],
                    vec![text("The keeper lit it."), Ok(ChatEvent::Done)],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let why = (request == base).then_some(CalledWhy::Window);
                told.take(verdict(&line, why, None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        engine.submit(start(base));
        engine.submit(audio(base, 1));
        engine.submit(end(base));
        let first = first_piece_sent(&mut engine, base).await;
        // Longer than what is sent again with the next line.
        engine.submit(start_cutting(base + 1, base, first + 1));
        for sequence in 1..=(KEPT_SAMPLES / pai_audio::CAPTURE_SAMPLES) as u64 + 1 {
            engine.submit(audio(base + 1, sequence));
            tokio::task::yield_now().await;
        }
        engine.submit(end(base + 1));
        engine.submit(start(base + 2));
        engine.submit(audio(base + 2, 1));
        engine.submit(end(base + 2));
        let said = said_by(&mut engine, base + 2).await.concat();
        let (expected, cuts) = if goes_on {
            ("The keeper lit it.", vec![None, Some((base, 14))])
        } else {
            ("", vec![None])
        };
        assert_eq!(said, expected, "case {at}");
        assert_eq!(*script.cuts.lock().unwrap(), cuts, "case {at}");
    }
}

/// A noise that goes on after it cut a story is ended as soon as speech to
/// text has listened and found no word, so that it is judged, and what the mind
/// says next is said over it. A word of a person's in it ends the story.
#[tokio::test]
async fn a_story_goes_on_over_a_noise_that_does_not_stop() {
    for (at, (results, second, goes_on, called)) in [
        (vec![(0.5, None)], "", true, false),
        (
            vec![(0.5, None), (1.0, Some(0.6))],
            "Dinner is ready.",
            false,
            false,
        ),
        (
            vec![(0.5, None), (1.0, Some(0.6))],
            "Now one about a fox.",
            false,
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let base = 9_901 + 10 * at as u64;
        let results = results
            .into_iter()
            .map(|(through, word_at)| net::Listened {
                through,
                word_at,
                settled: None,
                ..net::Listened::default()
            })
            .collect();
        let script = Arc::new(Script {
            heard: Mutex::new(
                ["Tell me a story.", second]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            listened_to: Mutex::new([vec![], results].into()),
            chats: Mutex::new(
                [
                    vec![
                        text("Once upon a time. The keeper lit the lamp."),
                        Ok(ChatEvent::Done),
                    ],
                    vec![
                        text(if called {
                            "A fox."
                        } else {
                            "The keeper lit it."
                        }),
                        Ok(ChatEvent::Done),
                    ],
                ]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let why = (request == base || called).then_some(CalledWhy::Window);
                told.take(verdict(&line, why, None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        engine.submit(start(base));
        engine.submit(audio(base, 1));
        engine.submit(end(base));
        let first = first_piece_sent(&mut engine, base).await;
        engine.submit(start_cutting(base + 1, base, first + 1));
        // A second of it, so all of `results` is about sound sent.
        for sequence in 1..=100 {
            engine.submit(audio(base + 1, sequence));
            tokio::task::yield_now().await;
        }
        let mut ready = false;
        while let Ok(event) = tokio::time::timeout(Duration::from_secs(1), engine.next()).await {
            if let ProviderOutput::AnswerReady {
                request,
                ready: now,
                ..
            } = event
            {
                assert_eq!((request, now), (base + 1, true));
                ready = true;
                break;
            }
        }
        // Told before a word was listened to as well: the coordinator ends no sound with speech
        // after that (`activity`'s `answer_ready`).
        assert!(ready || !goes_on, "case {at}");
        engine.submit(end(base + 1));
        let said = said_by(&mut engine, base + 1).await.concat();
        let expected = match (goes_on, called) {
            (true, _) => "The keeper lit it.",
            (false, true) => "A fox.",
            (false, false) => "",
        };
        assert_eq!(said, expected, "case {at}");
        // Asked once more at most, and told how much of the story was heard.
        let cuts = script.cuts.lock().unwrap().clone();
        let mut asked = vec![None];
        asked.extend((goes_on || called).then_some(Some((base, 14))));
        assert_eq!(cuts, asked, "case {at}");
        assert!(!script.unheard.lock().unwrap().contains(&true), "case {at}");
    }
}

/// Under the split, a line the lamp is called by while it is still being said is
/// Nova's from there: it gets all of the line, its words are the line's, and
/// nothing is read again. With none of Nova's words, Parakeet's answer, and the
/// mind is told at once that Nova heard none.
#[tokio::test]
async fn under_the_split_a_line_called_as_it_is_said_is_novas_from_there() {
    use crate::second_config::SttModel;
    for (request, novas, asked) in [
        (9_951, "What's the weather?", "What's the weather?"),
        (9_952, "", "what's the whether"),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                ["what's the whether", novas]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            chats: Mutex::new([vec![text("Sunny."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let line = format!("settled-line-{request}");
        let said = line.clone();
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                crate::hearing::line_is(request, Some(&said));
                told.take(verdict(&said, Some(CalledWhy::Name), None));
            }))
            .settling(settled.clone());
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(audio(request, 2));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(*script.models.lock().unwrap(), [SttModel::Parakeet]);
        crate::hearing::opened_as(request, &line);
        settled.take(CallVerdict {
            settled: false,
            ..verdict(&line, Some(CalledWhy::Name), None)
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        let both = [SttModel::Parakeet, SttModel::Nova];
        assert_eq!(*script.models.lock().unwrap(), both, "before its end");
        engine.submit(audio(request, 3));
        engine.submit(end(request));
        until_the_agent_asked(&mut engine, &script, 1).await;
        assert_eq!(*script.models.lock().unwrap(), both, "not read again");
        let heard: Vec<usize> = script
            .samples_each
            .lock()
            .unwrap()
            .iter()
            .map(|samples| samples.load(Ordering::SeqCst))
            .collect();
        assert_eq!(heard[0], heard[1], "all of the line");
        assert_eq!(
            *script.asked.lock().unwrap(),
            [vec![Message::user(asked.to_owned())]]
        );
        let owed = script.read_again.lock().unwrap().clone();
        let read = ReadAgain {
            words: String::new(),
            none_heard: true,
        };
        let none = vec![(request, read, false)];
        assert_eq!(owed, if novas.is_empty() { none } else { vec![] });
    }
}

/// Under the split, a line of the room that the stream takes as for the lamp only
/// after its turn is read again then, and the mind is told the better words. One
/// settled as nobody's never leaves for Nova, nor does one whose sound a mute let
/// go: the mind is told that no reading comes. Its turn over (no owner), which the
/// voice is told again and again, takes nothing.
#[tokio::test]
async fn under_the_split_a_line_the_stream_takes_late_is_read_again_then() {
    use crate::second_config::SttModel;
    enum Then {
        Called,
        Nobodys,
        Muted,
    }
    for (request, then) in [
        (9_961, Then::Called),
        (9_962, Then::Nobodys),
        (9_963, Then::Muted),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                ["could you dim the whether", "Could you dim the light?"]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let judge = settled.clone();
        let line = format!("settled-line-{request}");
        let said = line.clone();
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                crate::hearing::line_is(request, Some(&said));
                // Not called, as far as `pai-call` can tell: the stream is asked.
                told.take(CallVerdict {
                    settled: false,
                    ..verdict(&said, None, None)
                });
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged by now");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled.clone());
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        turn(&mut engine).await;
        assert_eq!(*script.models.lock().unwrap(), [SttModel::Parakeet]);
        assert!(script.read_again.lock().unwrap().is_empty(), "still owed");
        engine.privacy((true, 1, true, 1));
        for _ in 0..2 {
            engine.stop_through(request);
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        match then {
            Then::Called => settled.take(verdict(&line, Some(CalledWhy::ForMe), None)),
            Then::Nobodys => settled.take(verdict(&line, None, None)),
            Then::Muted => {
                engine.privacy((true, 1, false, 2));
                tokio::time::sleep(Duration::from_millis(50)).await;
                settled.take(verdict(&line, Some(CalledWhy::ForMe), None));
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        let models = script.models.lock().unwrap().clone();
        let (nova, words) = match then {
            Then::Called => (true, "Could you dim the light?"),
            Then::Nobodys | Then::Muted => (false, ""),
        };
        assert_eq!(models.contains(&SttModel::Nova), nova, "{request}");
        assert_eq!(
            *script.read_again.lock().unwrap(),
            [(request, brought(words), false)]
        );
        assert!(
            script.asked.lock().unwrap().is_empty(),
            "no turn of its own"
        );
    }
}

/// A line longer than what is kept of its sound is not read again: its end would be
/// missing from the better words.
#[tokio::test]
async fn a_line_whose_end_was_not_kept_is_not_read_again() {
    for (samples, words) in [
        (REREAD_MOST_SAMPLES - 160, Some("All of it.")),
        (REREAD_MOST_SAMPLES, None),
    ] {
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new([Ok("All of it.".to_owned())].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let (sound, said) = (vec![1; samples], Mutex::default());
        let sound = (&sound[..], None);
        let read = reread(&engine.shared, 9_971, sound, &said, &Marks::default()).await;
        assert_eq!(read.found().then_some(&read.words[..]), words);
        assert!(!read.none_heard, "not read is not none heard");
        assert_eq!(script.models.lock().unwrap().len(), words.iter().len());
    }
}

/// A call no words came of (contract 0.198): the mind is asked with none, and what it says is
/// said, at once and not after the name's wait. A sound that called nobody asks nothing, and
/// neither does a line the stream alone took.
#[tokio::test(start_paused = true)]
async fn a_call_with_no_words_of_it_is_the_minds_to_answer() {
    for (request, why, marked, asked) in [
        (9_981, Some(CalledWhy::Name), true, 1),
        // The coordinator's own wait didn't end it as a call.
        (9_982, Some(CalledWhy::Touch), false, 1),
        (9_983, None, false, 0),
        (9_984, Some(CalledWhy::ForMe), false, 0),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            chats: Mutex::new([vec![text("Say that again?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (tell, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .carrying_the_name(true)
            .looking_at_its_name(true)
            .telling_every_line(Arc::new(move |request, words| {
                assert_eq!(words, "");
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                tell.take(verdict(&line, why, None));
            }))
            .heeding(Arc::new(move |request, _, _, _, _| {
                let said = judge.now(request).expect("judged only once settled");
                match crate::settled::answered(&said) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                }
            }))
            .settling(settled);
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        if marked {
            engine.submit(ProviderInput::Called {
                request,
                privacy_generation: 1,
            });
        }
        engine.submit(end(request));
        let began = tokio::time::Instant::now();
        let events = turn(&mut engine).await;
        assert_eq!(
            script.asked.lock().unwrap().len(),
            asked,
            "{why:?}: {events:?}"
        );
        assert_eq!(
            events.iter().any(|event| event == "said:Say that again?"),
            asked == 1,
            "{why:?}: {events:?}"
        );
        assert!(began.elapsed() < Duration::from_secs(1), "{why:?}");
    }
}

/// Such a call, and a noise begun before its answer: it is asked in the noise's turn, as a line
/// with words is.
#[tokio::test(start_paused = true)]
async fn a_call_with_no_words_overtaken_by_a_noise_is_still_asked() {
    let _thread = thread_held();
    let script = Arc::new(Script {
        finish_after: Some(Duration::from_millis(800)),
        heard: Mutex::new([Ok(String::new()), Ok(String::new())].into()),
        chats: Mutex::new([vec![text("Say that again?"), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let settled = Arc::new(Settled::default());
    let tell = settled.clone();
    let mut engine = engine
        .telling_every_line(Arc::new(move |request, _| {
            let line = format!("settled-line-{request}");
            crate::hearing::line_is(request, Some(&line));
            let why = (request == 9_986).then_some(CalledWhy::Name);
            tell.take(verdict(&line, why, None));
        }))
        .settling(settled);
    long_line(&mut engine, 9_986).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    engine.submit(start(9_987));
    engine.submit(audio(9_987, 1));
    engine.submit(end(9_987));
    let events = turn_within(&mut engine, Duration::from_secs(5)).await;
    assert_eq!(script.asked.lock().unwrap().len(), 1, "{events:?}");
    assert!(
        events.iter().any(|event| event == "said:Say that again?"),
        "{events:?}"
    );
}

/// The lamp called by a touch over its own voice, and all that is heard is its own words: in the
/// stream, or in the second reading of a stream with none. They are nobody's, so the mind is told a
/// call without words, and that no better words come: it waits for none, and answers none of its own.
#[tokio::test(start_paused = true)]
async fn under_the_split_the_lamps_own_words_over_a_call_are_no_words_of_the_call() {
    const BEGAN_US: u64 = 100_000_000;
    const OWN: &str = "The dragon slept under the mountain.";
    for (stream, reread, asks) in [(OWN, None, 1), ("", Some(OWN), 2)] {
        let _thread = thread_held();
        let heard = ["Tell me a story."; 2].into_iter().chain([stream]);
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                heard
                    .chain(reread)
                    .map(|words| Ok(words.to_owned()))
                    .collect(),
            ),
            chats: Mutex::new(
                [OWN, "Hm?"]
                    .map(|says| vec![text(says), Ok(ChatEvent::Done)])
                    .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let kept = lines.clone();
        let mut engine = engine
            .holding_own_echo(true)
            .telling_every_line(Arc::new(move |request, words| {
                kept.lock().unwrap().push((request, words.to_owned()));
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                told.take(verdict(&line, Some(CalledWhy::Touch), None));
            }))
            .settling(settled);
        spoken_turn(&mut engine);
        turn_within(&mut engine, Duration::from_secs(20)).await;
        let until = &engine.shared.said_until_us;
        until.store(BEGAN_US - 300_000, Ordering::Relaxed);
        engine.submit(start_over(2));
        engine.submit(audio_at(2, 1, BEGAN_US));
        engine.submit(end(2));
        let events = turn_within(&mut engine, Duration::from_secs(20)).await;
        let last = script.models.lock().unwrap()[2..].to_vec();
        assert!(
            last.iter()
                .all(|model| *model == crate::second_config::SttModel::Nova)
        );
        assert_eq!(
            lines.lock().unwrap().last(),
            Some(&(2, String::new())),
            "{events:?}"
        );
        let read = script.read_again.lock().unwrap().clone();
        assert_eq!(
            read.last(),
            Some(&(2, ReadAgain::default(), false)),
            "{stream:?}"
        );
        let asked = script.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), asks, "{stream:?}: {asked:?} {events:?}");
        if asks == 2 {
            assert_eq!(asked[1], [Message::user(String::new())]);
        }
    }
}

/// The same, the noise begun before the name is held: before its words are back, or once they are and
/// before its verdict is. A request in the name's place is still asked. (Begun sooner than
/// [`CARRY_AFTER_END`], the noise takes the name's sound along, and its words are the name.)
#[tokio::test(start_paused = true)]
async fn a_noise_begun_before_a_name_is_held_has_nobody_answered() {
    for (words, words_late) in [
        ("Hey Lamp.", true),
        ("Hey Lamp.", false),
        ("What time is it?", true),
        ("What time is it?", false),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([words, ""].map(|words| Ok(words.to_owned())).into()),
            chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
            finish_after: words_late.then_some(Duration::from_secs(3)),
            ..Script::default()
        });
        let (engine, now) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let mut engine = engine
            .carrying_the_name(true)
            .looking_at_its_name(true)
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let why = (request == 9_981).then_some(CalledWhy::Name);
                if words_late || why.is_none() {
                    told.take(verdict(&line, why, None));
                }
            }))
            .settling(settled.clone());
        let after = CARRY_AFTER_END + Duration::from_millis(500);
        engine.submit(start(9_981));
        engine.submit(audio_at(9_981, 1, 1_000_000));
        engine.submit(end(9_981));
        tokio::time::sleep(after).await;
        *now.lock().unwrap() += after;
        engine.submit(start(9_982));
        engine.submit(audio_at(9_982, 1, 1_000_000 + after.as_micros() as u64));
        if !words_late {
            settled.take(verdict("settled-line-9981", Some(CalledWhy::Name), None));
        }
        engine.submit(end(9_982));
        let events = turn_within(&mut engine, Duration::from_secs(20)).await;
        let asks = usize::from(words != "Hey Lamp.");
        let asked = script.asked.lock().unwrap().len();
        assert_eq!(asked, asks, "{words} {words_late}: {events:?}");
        let said = events.iter().filter(|event| event.starts_with("said:"));
        assert_eq!(said.count(), asks, "{words} {words_late}: {events:?}");
    }
}

/// A line begun over the lamp's voice that Parakeet heard, as when Nova couldn't open, called as it
/// ends or by the stream after its turn: the lamp's own words, in the second reading alone, are not
/// told as the person's, by the same rules as in a first one (a question beside them keeps them).
/// With nothing else in it, the line's own words answer.
#[tokio::test(start_paused = true)]
async fn under_the_split_the_lamps_own_words_in_a_second_reading_are_taken_out() {
    const BEGAN_US: u64 = 100_000_000;
    const OWN: &str = "The dragon slept under the mountain.";
    const ASKED: &str = "Open the window.";
    for (late, reread, better) in [
        (false, format!("{OWN} {ASKED}"), ASKED),
        (false, OWN.to_owned(), ""),
        (true, format!("{OWN} {ASKED}"), ASKED),
        (true, OWN.to_owned(), ""),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                ["Tell me a story."; 2]
                    .map(str::to_owned)
                    .into_iter()
                    .chain(["open the widow".to_owned(), reread])
                    .map(Ok)
                    .collect(),
            ),
            chats: Mutex::new(
                [OWN, "Ten."]
                    .map(|says| vec![text(says), Ok(ChatEvent::Done)])
                    .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let (told, judge) = (settled.clone(), settled.clone());
        let mut engine = engine
            .holding_own_echo(true)
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let unsure = late && request == 2;
                told.take(CallVerdict {
                    settled: !unsure,
                    ..verdict(&line, (!unsure).then_some(CalledWhy::Window), None)
                });
            }))
            .heeding(Arc::new(
                move |request, _, _, _, _| match crate::settled::answered(&judge.now(request)?) {
                    crate::attention::Verdict::Play(_) => None,
                    crate::attention::Verdict::Hold(why) => Some(why),
                },
            ))
            .settling(settled.clone());
        spoken_turn(&mut engine);
        turn_within(&mut engine, Duration::from_secs(20)).await;
        // Out of the reply window on the lamp's clock, so the line is Parakeet's; its own sound
        // says it began in the lamp's tail.
        let until = &engine.shared.said_until_us;
        until.store(BEGAN_US - 300_000, Ordering::Relaxed);
        engine.submit(start(2));
        engine.submit(audio_at(2, 1, BEGAN_US));
        engine.submit(end(2));
        turn_within(&mut engine, Duration::from_secs(20)).await;
        if late {
            settled.take(verdict("settled-line-2", Some(CalledWhy::ForMe), None));
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let models = script.models.lock().unwrap()[2..].to_vec();
        use crate::second_config::SttModel::{Nova, Parakeet};
        assert_eq!(models, [Parakeet, Nova], "late {late}");
        let read = script.read_again.lock().unwrap().clone();
        assert_eq!(
            read.last(),
            Some(&(2, brought(better), false)),
            "late {late}"
        );
    }
}

/// "Hey Lamp", then a noise with no words, nobody's call: the lamp only looks, and says nothing.
#[tokio::test(start_paused = true)]
async fn a_name_then_a_noise_is_answered_by_nobody() {
    for splits in [true, false] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits,
            heard: Mutex::new(
                ["Hey Lamp.", "", ""]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, now) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let mut engine = engine
            .carrying_the_name(true)
            .looking_at_its_name(true)
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                let why = (request == 9_997).then_some(CalledWhy::Name);
                told.take(verdict(&line, why, None));
            }))
            .settling(settled);
        let after = Duration::from_millis(3_500);
        engine.submit(start(9_997));
        engine.submit(audio_at(9_997, 1, 1_000_000));
        engine.submit(end(9_997));
        tokio::time::sleep(after).await;
        *now.lock().unwrap() += after;
        engine.submit(start(9_998));
        engine.submit(audio_at(9_998, 1, 1_000_000 + after.as_micros() as u64));
        engine.submit(end(9_998));
        let events = turn_within(&mut engine, Duration::from_secs(20)).await;
        assert!(script.asked.lock().unwrap().is_empty(), "{events:?}");
        assert!(
            !events.iter().any(|event| event.starts_with("said:")),
            "{events:?}"
        );
    }
}

/// "Hey Lamp", a pause, the question: with the name heard by the second reading alone it goes as with
/// the name heard at once. The name is held, nothing said, and the question begun in its wait is all
/// that is asked and answered.
#[tokio::test(start_paused = true)]
async fn under_the_split_a_name_only_the_second_reading_hears_waits_for_the_question() {
    for first in [&["Hey Lamp."][..], &["", "Hey Lamp."]] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                (first.iter().chain(&["What time is it?"; 3]))
                    .map(|words| Ok((*words).to_owned()))
                    .collect(),
            ),
            ..Script::default()
        });
        let (engine, now) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let mut engine = engine
            .carrying_the_name(true)
            .looking_at_its_name(true)
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                told.take(verdict(&line, Some(CalledWhy::Name), None));
            }))
            .settling(settled);
        *script.chats.lock().unwrap() = [vec![text("Ten."), Ok(ChatEvent::Done)]].into();
        let after = Duration::from_millis(3_500);
        engine.submit(start(9_995));
        engine.submit(audio_at(9_995, 1, 1_000_000));
        engine.submit(end(9_995));
        tokio::time::sleep(after).await;
        assert!(script.asked.lock().unwrap().is_empty(), "{first:?}");
        *now.lock().unwrap() += after;
        engine.submit(start(9_996));
        engine.submit(audio_at(9_996, 1, 1_000_000 + after.as_micros() as u64));
        engine.submit(end(9_996));
        let events = turn_within(&mut engine, Duration::from_secs(20)).await;
        let asked = script.asked.lock().unwrap().clone();
        let question = vec![Message::user("What time is it?".to_owned())];
        assert_eq!(asked, [question], "{first:?}: {events:?}");
        let said: Vec<_> = events.iter().filter(|e| e.starts_with("said:")).collect();
        assert_eq!(said, ["said:Ten."], "{first:?}");
    }
}

/// Under the split, a call no words came of is read again before the mind is asked, whichever model
/// heard it: with the words found, or with none, and the mind, which waits for that reading, is told.
/// Only the lamp's name found, it is held as the name alone.
#[tokio::test(start_paused = true)]
async fn under_the_split_a_call_with_no_words_is_read_again_before_it_is_asked() {
    use crate::second_config::SttModel::{Nova, Parakeet};
    for (request, first, found, asked) in [
        (
            9_991,
            Parakeet,
            "What time is it?",
            Some("What time is it?"),
        ),
        (9_992, Parakeet, "", Some("")),
        (9_993, Nova, "What time is it?", Some("What time is it?")),
        (9_994, Parakeet, "Hey Lamp.", None),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(["", found].map(|words| Ok(words.to_owned())).into()),
            chats: Mutex::new([vec![text("Hm?"), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let mut engine = engine
            .carrying_the_name(true)
            .looking_at_its_name(true)
            .telling_every_line(Arc::new(move |request, _| {
                let line = format!("settled-line-{request}");
                crate::hearing::line_is(request, Some(&line));
                told.take(verdict(&line, Some(CalledWhy::Name), None));
            }))
            .settling(settled);
        if first == Nova {
            let now = pai_ipc::monotonic_us();
            engine.shared.said_until_us.store(now, Ordering::Relaxed);
        }
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        let events = turn_within(&mut engine, Duration::from_secs(20)).await;
        assert_eq!(*script.models.lock().unwrap(), [first, Nova], "{request}");
        let asks: Vec<_> = (asked.into_iter())
            .map(|words| vec![Message::user(words.to_owned())])
            .collect();
        assert_eq!(*script.asked.lock().unwrap(), asks, "{request}: {events:?}");
        let read = ReadAgain {
            none_heard: found.is_empty(),
            ..brought(found)
        };
        assert_eq!(*script.read_again.lock().unwrap(), [(request, read, false)]);
    }
}

/// A pause asked about is always answered. With words, the open line says them
/// with the pause's time, and the mind's answers come back as they change; with
/// no words, no answer of speech to text, or no mind, nobody knows.
#[tokio::test(start_paused = true)]
async fn a_pause_in_an_open_line_is_always_answered() {
    let result = |settled: Option<&str>| net::Listened {
        through: 0.2,
        word_at: settled.map(|_| 0.1),
        settled: settled.map(str::to_owned),
        r#final: true,
        asked_for: true,
    };
    for (at, (results, runs, expected)) in [
        (
            vec![result(Some("Set a timer for"))],
            true,
            vec![Finished::No, Finished::Yes],
        ),
        // A mind that would say "not finished" is not asked of words of
        // self-harm: the sound ends such a line, and it is answered at once.
        (
            vec![result(Some("I don't want to live anymore and"))],
            true,
            vec![Finished::NotKnown],
        ),
        (vec![result(None)], true, vec![Finished::NotKnown]),
        (vec![], true, vec![Finished::NotKnown]),
        (
            vec![result(Some("Set a timer for"))],
            false,
            vec![Finished::NotKnown],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let request = 9_971 + at as u64;
        let line = format!("paused-line-{request}");
        crate::hearing::opened_as(request, &line);
        let asks = !results.is_empty() && runs && expected.len() == 2;
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Set a timer for".to_owned())].into()),
            listened_to: Mutex::new([results].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let answers = Arc::new(PauseAnswers::new(move || {
            Some(runs.then(|| (1, "mind-1".to_owned())).into_iter().collect())
        }));
        type Told = Vec<(String, Option<u64>)>;
        let told: Arc<Mutex<Told>> = Arc::default();
        let (so_far, mind) = (told.clone(), answers.clone());
        let mut engine = engine
            .telling_words_so_far(Arc::new(move |_, words, until_us| {
                so_far.lock().unwrap().push((words.to_owned(), until_us));
                if let Some(until_us) = until_us {
                    mind.take(judged(&line, until_us, Finished::No));
                }
            }))
            .settling(Arc::new(Settled::default()))
            .judging_pauses(answers.clone());
        engine.submit(start(request));
        for sequence in 1..=10 {
            engine.submit(audio(request, sequence));
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
        engine.submit(ProviderInput::Paused {
            request,
            privacy_generation: 1,
            until_us: Some(77),
        });
        for sequence in 11..=40 {
            engine.submit(audio(request, sequence));
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let mut said = Vec::new();
        while said.len() < expected.len() {
            let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
                .await
                .unwrap_or_else(|_| panic!("case {at}: the pause is answered: {said:?}"));
            if let ProviderOutput::PauseJudged {
                request: of,
                until_us,
                finished,
            } = event
            {
                assert_eq!((of, until_us), (request, 77));
                said.push(finished);
                // Still quiet, and now they have.
                answers.take(judged(&format!("paused-line-{request}"), 77, Finished::Yes));
            }
        }
        assert_eq!(said, expected, "case {at}");
        if asks {
            assert_eq!(
                told.lock().unwrap().last(),
                Some(&("Set a timer for".to_owned(), Some(77)))
            );
        } else {
            let told = told.lock().unwrap();
            assert!(
                told.iter().all(|(_, until_us)| until_us.is_none() || !runs),
                "{told:?}"
            );
        }
    }
}

/// A radio talks, somebody calls the lamp over it and asks, and it talks on. No
/// pause comes, and still the line ends: their sound alone is read, the mind is
/// asked of those words at the moment their voice went, and once more with all
/// of the sound it went in, and by its yes the line is theirs, with no word of
/// the radio's.
#[tokio::test(start_paused = true)]
async fn a_line_ends_with_its_askers_words_though_a_radio_talks_on() {
    /// A sample is its voice's number, and a print tells how much of each it has.
    struct Made(VecDeque<(u64, Result<Vec<f32>, String>)>);
    impl crate::same_voice::Printer for Made {
        fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
            let share = |voice| samples.iter().filter(|s| **s == voice).count() as f32;
            self.0.push_back((request, Ok(vec![share(1), share(2)])));
            true
        }
        fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
            self.0.pop_front()
        }
    }
    let _thread = thread_held();
    let request = 9_981;
    let line = format!("radio-line-{request}");
    crate::hearing::opened_as(request, &line);
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("the oil price fell hey lamp what time is it for a third day".to_owned()),
                Ok("Hey Lamp, what time".to_owned()),
                Ok("Hey Lamp, what time is it?".to_owned()),
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let answers = Arc::new(PauseAnswers::new(|| Some(vec![(1, "mind-1".to_owned())])));
    let told: Arc<Mutex<Vec<(String, u64)>>> = Arc::default();
    let (so_far, mind) = (told.clone(), answers.clone());
    let mut engine = engine
        .telling_words_so_far(Arc::new(move |_, words, until_us| {
            let until_us = until_us.expect("asked of a pause");
            so_far.lock().unwrap().push((words.to_owned(), until_us));
            let finished = if words.ends_with('?') {
                Finished::Yes
            } else {
                Finished::No
            };
            mind.take(judged(&line, until_us, finished));
        }))
        .settling(Arc::new(Settled::default()))
        .judging_pauses(answers)
        .telling_the_asker_gone(Box::new(Made(VecDeque::new())));
    engine.submit(start(request));
    let block_us =
        pai_audio::CAPTURE_SAMPLES as u64 * 1_000_000 / u64::from(pai_audio::CAPTURE_RATE);
    // 4 s of the radio, 2 s of theirs, and the radio again.
    let (from_us, called_us, over_us) = (1_000_000, 5_000_000, 7_000_000);
    let mut finished_at = None;
    for sequence in 1..=1_400 {
        let at_us = from_us + sequence * block_us;
        let voice = if at_us > called_us && at_us <= over_us {
            2
        } else {
            1
        };
        if at_us == called_us + 700_000 {
            crate::asker_gone::name_began(called_us);
        }
        engine.submit(ProviderInput::Audio {
            request,
            privacy_generation: 1,
            sequence,
            read_completed_at_us: at_us,
            samples: vec![voice; pai_audio::CAPTURE_SAMPLES],
        });
        tokio::time::sleep(Duration::from_micros(block_us)).await;
        while let Ok(event) = tokio::time::timeout(Duration::ZERO, engine.next()).await {
            assert!(
                !matches!(event, ProviderOutput::PauseJudged { .. }),
                "{event:?}"
            );
            if let ProviderOutput::AskerFinished { request: of } = event {
                assert_eq!(of, request);
                assert_eq!(finished_at.replace(at_us), None, "once");
            }
        }
        if finished_at.is_some() {
            break;
        }
    }
    let finished_at = finished_at.expect("the line ends");
    assert!(finished_at - over_us <= 1_500_000, "{finished_at}");
    {
        let told = told.lock().unwrap();
        let words: Vec<&str> = told.iter().map(|(words, _)| words.as_str()).collect();
        assert_eq!(words, ["Hey Lamp, what time", "Hey Lamp, what time is it?"]);
        assert!(
            told[0].1.abs_diff(over_us) <= 500_000 && told[0].1 < told[1].1,
            "{told:?}"
        );
    }
    // Over: their words are the line's, and speech to text is asked for no more.
    engine.submit(end(request));
    let whole = loop {
        let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
            .await
            .expect("the line's words");
        if let ProviderOutput::Transcript { text, .. } = event {
            break text;
        }
    };
    assert_eq!(whole, "Hey Lamp, what time is it?");
}
