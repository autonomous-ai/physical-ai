//! What a line was is `pai-call`'s settled verdict, and nothing else (contract
//! 0.114, [`crate::settled`]). A line's turn ends as its words go out. It
//! answers nothing: a line for the lamp waits for the mind's answer, which has a
//! turn of its own, and a stop is told once `pai-call` says it was one.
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

pub(super) type Lines = Arc<Mutex<Vec<(u64, String)>>>;

/// An engine whose lines are settled as `of` says as soon as their words are
/// told, and those words.
pub(super) fn judged_as(
    script: &Arc<Script>,
    of: impl Fn(u64) -> (Option<CalledWhy>, Option<CallKind>) + Send + Sync + 'static,
) -> (Engine, Lines) {
    let (engine, _) = scripted(script.clone());
    let settled = Arc::new(Settled::default());
    let lines = Lines::default();
    let (told, kept) = (settled.clone(), lines.clone());
    let engine = engine
        .telling_every_line(Arc::new(move |request, words| {
            kept.lock().unwrap().push((request, words.to_owned()));
            let line = format!("settled-line-{request}");
            crate::hearing::line_is(request, Some(&line));
            let (why, kind) = of(request);
            told.take(verdict(&line, why, kind));
        }))
        .settling(settled);
    (engine, lines)
}

/// What is told once the turns are over.
pub(super) async fn afterwards(engine: &mut Engine) -> Vec<ProviderOutput> {
    let mut told = Vec::new();
    while let Ok(event) = tokio::time::timeout(Duration::from_millis(200), engine.next()).await {
        told.push(event);
    }
    told
}

/// The lines that waited for the mind's answer.
pub(super) fn waited(script: &Script) -> Vec<u64> {
    let mut waited = script.waited.lock().unwrap().clone();
    waited.sort_unstable();
    waited
}

/// "Stop the timer." over the lamp's voice: a stop, a request, or nobody's, as
/// `pai-call` says. No turn of it says a word.
#[tokio::test(start_paused = true)]
async fn the_same_words_are_a_stop_or_a_request_as_pai_call_says() {
    let window = Some(CalledWhy::Window);
    for (request, why, kind, answered) in [
        (9_321, window, None, true),
        (9_322, window, Some(CallKind::Stop), false),
        (9_323, window, Some(CallKind::Pause), false),
        // The stream took it, and the mind answers that one too.
        (9_324, Some(CalledWhy::ForMe), None, true),
        (9_325, None, None, false),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("Stop the timer.".to_owned())].into()),
            ..Script::default()
        });
        let (engine, lines) = judged_as(&script, move |_| (why, kind));
        // The voice's own stop rule is on, and is not asked.
        let mut engine = engine.ending_spoken_stops(true);
        engine.submit(start_over(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        let events = turn(&mut engine).await;
        assert_eq!(events.last().map(String::as_str), Some("complete"));
        assert!(
            !events.iter().any(|event| event.starts_with("said:")),
            "{why:?} {kind:?}: {events:?}"
        );
        let after = afterwards(&mut engine).await;
        let stops = after.iter().filter(
            |told| matches!(told, ProviderOutput::StopAnswered { request: of } if *of == request),
        );
        assert_eq!(stops.count(), usize::from(kind == Some(CallKind::Stop)));
        let expected = if answered { vec![request] } else { vec![] };
        assert_eq!(waited(&script), expected, "{why:?} {kind:?}");
        assert_eq!(
            *lines.lock().unwrap(),
            [(request, "Stop the timer.".to_owned())]
        );
        assert!(script.asked.lock().unwrap().is_empty());
    }
}

/// The lamp thinks from when a line is settled as its own until the answer to it
/// has come: the newest such line is told, then none.
#[tokio::test(start_paused = true)]
async fn the_line_that_waits_for_its_answer_is_told() {
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        answers_after: Some(Duration::from_millis(1_500)),
        ..Script::default()
    });
    let (mut engine, _) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine.submit(start(9_326));
    engine.submit(audio(9_326, 1));
    engine.submit(end(9_326));
    let began = tokio::time::Instant::now();
    let mut told = Vec::new();
    while let Ok(event) = tokio::time::timeout(Duration::from_secs(2), engine.next()).await {
        if let ProviderOutput::AnswersOwed { newest } = event {
            told.push((newest, began.elapsed() >= Duration::from_millis(1_500)));
        }
    }
    assert_eq!(told, [(Some(9_326), false), (None, true)]);
}

/// The queue to the coordinator is full as the lines change: what is so at the end is told all the
/// same, or the ring thought on, or not at all.
#[tokio::test(start_paused = true)]
async fn the_newest_waiting_line_is_told_past_a_full_queue() {
    let (mut engine, _) = scripted(Arc::default());
    let shared = engine.shared.clone();
    shared.tell_the_owed();
    let full = || ProviderOutput::StopAnswered { request: 1 };
    while shared.out.try_send(full()).is_ok() {}
    let older = AnswerOwed::new(&shared, 9_351);
    let newer = AnswerOwed::new(&shared, 9_352);
    tokio::time::sleep(Duration::from_millis(50)).await;
    drop(older);
    let newest = |told: &[ProviderOutput]| {
        let owed = told.iter().rev().find_map(|told| match told {
            ProviderOutput::AnswersOwed { newest } => Some(*newest),
            _ => None,
        });
        owed.expect("told")
    };
    assert_eq!(newest(&afterwards(&mut engine).await), Some(9_352));
    while shared.out.try_send(full()).is_ok() {}
    drop(newer);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(newest(&afterwards(&mut engine).await), None);
}

/// The mind that had a line is gone: the line is told, so that the lamp says it
/// can't answer, in a turn of its own.
#[tokio::test(start_paused = true)]
async fn a_line_whose_answer_is_lost_is_told() {
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
        answers_lost: true,
        ..Script::default()
    });
    let (mut engine, _) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
    engine.submit(start(9_327));
    engine.submit(audio(9_327, 1));
    engine.submit(end(9_327));
    turn(&mut engine).await;
    let after = afterwards(&mut engine).await;
    let lost = after.iter().filter(
        |told| matches!(told, ProviderOutput::AnswerLost { line } if line == "settled-line-9327"),
    );
    assert_eq!(lost.count(), 1, "{after:?}");
}

/// A line whose final words came back empty: the words on the way are told
/// whatever they say, and what they were is `pai-call`'s to say. A result that is
/// not final gives way to the next (hear-m2 on #12831, 24 Dec: 13 lines said to
/// the lamp lost their words here).
#[tokio::test]
async fn words_on_the_way_are_told_and_not_judged_here() {
    let window = Some(CalledWhy::Window);
    for (request, words, finals, told, why, kind) in [
        (
            9_331,
            vec!["Stop Lamp."],
            vec![],
            "Stop Lamp.",
            window,
            Some(CallKind::Stop),
        ),
        (
            9_332,
            vec!["Stop Lamp."],
            vec![],
            "Stop Lamp.",
            window,
            None,
        ),
        (9_333, vec!["Tell me"], vec![], "Tell me", None, None),
        (
            9_334,
            vec!["Win I", "When is lunch?"],
            vec![false, false],
            "When is lunch?",
            window,
            None,
        ),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new())].into()),
            said: Mutex::new([words.into_iter().map(str::to_owned).collect()].into()),
            said_finals: Mutex::new([finals].into()),
            ..Script::default()
        });
        let (engine, lines) = judged_as(&script, move |_| (why, kind));
        let mut engine = engine
            .ending_spoken_stops(true)
            .telling_unfinished_words(true);
        engine.submit(start_over(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        turn(&mut engine).await;
        let after = afterwards(&mut engine).await;
        assert_eq!(*lines.lock().unwrap(), [(request, told.to_owned())]);
        let stopped = after
            .iter()
            .any(|told| matches!(told, ProviderOutput::StopAnswered { .. }));
        assert_eq!(stopped, kind.is_some(), "{told:?}");
        let answered = why.is_some() && kind.is_none();
        assert_eq!(waited(&script).len(), usize::from(answered), "{told:?}");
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

/// A request whose words come back after a newer sound has begun (hear-m2,
/// #12464, 24 Dec): it is told, and waits for its answer, by its own verdict
/// alone, whatever the newer one was. Its words are told once.
#[tokio::test(start_paused = true)]
async fn a_line_overtaken_by_a_newer_one_is_told_and_waits_for_its_own_answer() {
    let window = Some(CalledWhy::Window);
    let story = "Tell me a story.";
    for (at, (first, newer, second, waits)) in [
        (window, "", (None, None), vec![0]),
        (window, "Dinner is ready.", (None, None), vec![0]),
        (window, "A long one.", (window, None), vec![0, 1]),
        (window, "Stop.", (window, Some(CallKind::Stop)), vec![0]),
        (None, "", (None, None), vec![]),
    ]
    .into_iter()
    .enumerate()
    {
        let _thread = thread_held();
        let base = 9_341 + 10 * at as u64;
        let script = Arc::new(Script {
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new([Ok(story.to_owned()), Ok(newer.to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, lines) = judged_as(&script, move |request| match request == base {
            true => (first, None),
            false => second,
        });
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        engine.submit(audio(base + 1, 1));
        engine.submit(end(base + 1));
        turn_within(&mut engine, Duration::from_secs(5)).await;
        afterwards(&mut engine).await;
        let expected: Vec<u64> = waits.into_iter().map(|line| base + line).collect();
        assert_eq!(waited(&script), expected, "{newer:?}");
        let lines = lines.lock().unwrap();
        let first: Vec<_> = lines.iter().filter(|(of, _)| *of == base).collect();
        assert_eq!(first, [&(base, story.to_owned())], "{newer:?}");
    }
}

/// An overtaken line whose words say a person might harm themselves is marked as
/// one, whatever its verdict, and its own line alone.
#[tokio::test(start_paused = true)]
async fn an_overtaken_line_of_self_harm_is_a_care_turn() {
    let _thread = thread_held();
    let harm = "honestly I want to kill myself";
    let base = 9_521;
    let script = Arc::new(Script {
        finish_after: Some(Duration::from_millis(800)),
        heard: Mutex::new([Ok(harm.to_owned()), Ok(String::new())].into()),
        ..Script::default()
    });
    let care = Arc::new(super::care_turn::care(Some("US")).unwrap());
    let (engine, _) = judged_as(&script, |_| (None, None));
    let mut engine = engine.caring(Some(care.clone()));
    long_line(&mut engine, base).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    engine.submit(start(base + 1));
    engine.submit(audio(base + 1, 1));
    engine.submit(end(base + 1));
    turn_within(&mut engine, Duration::from_secs(5)).await;
    assert!(care.is_turn(base));
    assert!(!care.is_turn(base + 1));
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

/// An answer waits while a newer sound is open: the coordinator is told that the
/// sound has no words of its own, so that the answer is said over it (the PM's yes
/// of 24 Dec, on #12831). A word of the sound's own keeps it open; the end of the
/// request itself, sent again as the sound's beginning, is no such word.
#[tokio::test(start_paused = true)]
async fn an_answer_is_ready_over_a_sound_with_no_words_of_its_own() {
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
            ..Script::default()
        });
        let (mut engine, _) = judged_as(&script, move |request| {
            ((request == base).then_some(CalledWhy::Window), None)
        });
        long_line(&mut engine, base).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.submit(start(base + 1));
        // Half a second of its own, so all of `results` is about sound sent.
        for sequence in 1..=50 {
            engine.submit(audio(base + 1, sequence));
            tokio::task::yield_now().await;
        }
        let is_ready = |told: &ProviderOutput| {
            matches!(told, ProviderOutput::AnswerReady { request, ready: true, .. }
                if *request == base + 1)
        };
        let before = afterwards(&mut engine).await;
        assert!(!before.iter().any(is_ready), "case {at}: no answer yet");
        script.answer_ready.notify_one();
        let after = afterwards(&mut engine).await;
        assert_eq!(after.iter().any(is_ready), over, "case {at}");
        engine.submit(end(base + 1));
        turn_within(&mut engine, Duration::from_secs(5)).await;
    }
}

/// A sound that cut the lamp's answer part way is told to the mind as one, with
/// how much was heard kept, so that the mind says what comes now: also when it was
/// itself overtaken by a newer sound. With a person's words in it, it is not.
#[tokio::test]
async fn a_sound_with_no_words_that_cut_an_answer_is_told_as_that() {
    for (at, (second, told)) in [("", true), ("Dinner is ready.", false)]
        .into_iter()
        .enumerate()
    {
        let _thread = thread_held();
        let base = 9_701 + 10 * at as u64;
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(second.to_owned())].into()),
            chats: Mutex::new(
                [vec![
                    text("Once upon a time. The keeper lit the lamp."),
                    Ok(ChatEvent::Done),
                ]]
                .into(),
            ),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let cut: Arc<Mutex<Vec<(u64, bool)>>> = Arc::default();
        let kept = cut.clone();
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, _| {
                let cut = crate::hearing::take_cut_answer(request);
                kept.lock().unwrap().push((request, cut));
            }))
            .settling(Arc::new(Settled::default()));
        engine.submit(talk(base));
        let first = first_piece_sent(&mut engine, base).await;
        engine.submit(start_cutting(base + 1, base, first + 1));
        engine.submit(audio(base + 1, 1));
        engine.submit(end(base + 1));
        said_by(&mut engine, base + 1).await;
        assert_eq!(*cut.lock().unwrap(), [(base + 1, told)], "case {at}");
    }
}

/// A noise that goes on after it cut a story is ended as soon as speech to text
/// has listened and found no word, so that the mind can go on.
#[tokio::test]
async fn a_noise_that_cut_a_story_and_does_not_stop_is_ended() {
    let _thread = thread_held();
    let base = 9_901;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        listened_to: Mutex::new(
            [vec![net::Listened {
                through: 0.5,
                word_at: None,
                settled: None,
                ..net::Listened::default()
            }]]
            .into(),
        ),
        chats: Mutex::new(
            [vec![
                text("Once upon a time. The keeper lit the lamp."),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, _) = judged_as(&script, |_| (None, None));
    engine.submit(talk(base));
    let first = first_piece_sent(&mut engine, base).await;
    engine.submit(start_cutting(base + 1, base, first + 1));
    // A second of it, so all that was listened to is about sound sent.
    for sequence in 1..=100 {
        engine.submit(audio(base + 1, sequence));
        tokio::task::yield_now().await;
    }
    let told = afterwards(&mut engine).await;
    assert!(
        told.iter().any(|told| matches!(
            told,
            ProviderOutput::AnswerReady { request, ready: true, .. } if *request == base + 1
        )),
        "{told:?}"
    );
}

/// Under the split, a line the lamp is called by while it is still being said is
/// Nova's from there: it gets all of the line, its words are the line's, and
/// nothing is read again. With none of Nova's words, Parakeet's are told, and the
/// mind is told at once that Nova heard none.
#[tokio::test]
async fn under_the_split_a_line_called_as_it_is_said_is_novas_from_there() {
    use crate::second_config::SttModel;
    for (request, novas, heard) in [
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
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let line = format!("settled-line-{request}");
        let said = line.clone();
        let mut engine = engine
            .telling_every_line(Arc::new(move |request, words| {
                assert_eq!(words, heard);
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
        turn(&mut engine).await;
        afterwards(&mut engine).await;
        assert_eq!(*script.models.lock().unwrap(), both, "not read again");
        let samples: Vec<usize> = script
            .samples_each
            .lock()
            .unwrap()
            .iter()
            .map(|samples| samples.load(Ordering::SeqCst))
            .collect();
        assert_eq!(samples[0], samples[1], "all of the line");
        assert_eq!(waited(&script), [request]);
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
        // A mute ends the line for the mind too: no answer to it is owed.
        let answered = matches!(then, Then::Called);
        assert_eq!(waited(&script).len(), usize::from(answered), "{request}");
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

/// A call no words came of (contract 0.198), and the lamp's name alone, wait for the
/// mind's answer as any called line does, at once: what is said to either, or
/// whether a look is enough, is the mind's to say. A sound that called nobody
/// waits for none.
#[tokio::test(start_paused = true)]
async fn a_call_with_no_words_or_the_name_alone_is_the_minds_to_answer() {
    for (request, words, why, marked) in [
        (9_981, "", Some(CalledWhy::Name), true),
        // The coordinator's own wait didn't end it as a call.
        (9_982, "", Some(CalledWhy::Touch), false),
        (9_983, "", None, false),
        (9_984, "Hey Lamp.", Some(CalledWhy::Name), true),
        (9_985, "Hey Lamp.", Some(CalledWhy::Name), false),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(words.to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, lines) = judged_as(&script, move |_| (why, None));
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
        assert!(began.elapsed() < Duration::from_millis(100), "{events:?}");
        assert!(!events.iter().any(|event| event.starts_with("said:")));
        afterwards(&mut engine).await;
        assert_eq!(*lines.lock().unwrap(), [(request, words.to_owned())]);
        assert_eq!(waited(&script).len(), why.iter().len(), "{request}");
    }
}

/// The lamp called by a touch over its own voice, and all that is heard is its own words: in the
/// stream, or in the second reading of a stream with none. They are nobody's, so the mind is told a
/// call without words, and that no better words come: it waits for none, and answers none of its own.
#[tokio::test(start_paused = true)]
async fn under_the_split_the_lamps_own_words_over_a_call_are_no_words_of_the_call() {
    const BEGAN_US: u64 = 100_000_000;
    const OWN: &str = "The dragon slept under the mountain.";
    for (stream, reread) in [(OWN, None), ("", Some(OWN))] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(
                [stream]
                    .into_iter()
                    .chain(reread)
                    .map(|words| Ok(words.to_owned()))
                    .collect(),
            ),
            chats: Mutex::new([vec![text(OWN), Ok(ChatEvent::Done)]].into()),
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
        engine.submit(talk(1));
        turn_within(&mut engine, Duration::from_secs(20)).await;
        let until = &engine.shared.said_until_us;
        until.store(BEGAN_US - 300_000, Ordering::Relaxed);
        engine.submit(start_over(2));
        engine.submit(audio_at(2, 1, BEGAN_US));
        engine.submit(end(2));
        let events = turn_within(&mut engine, Duration::from_secs(20)).await;
        afterwards(&mut engine).await;
        let last = script.models.lock().unwrap().clone();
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
        // Read again, the first has no words at all in it, the second the lamp's own.
        let none = ReadAgain {
            words: String::new(),
            none_heard: reread.is_none(),
        };
        assert_eq!(read.last(), Some(&(2, none, false)), "{stream:?}");
        assert_eq!(waited(&script), [2], "{stream:?}");
    }
}

/// A line begun over the lamp's voice that Parakeet heard, as when Nova couldn't open, called as it
/// ends or by the stream after its turn: the lamp's own words, in the second reading alone, are not
/// told as the person's, by the same rules as in a first one (a question beside them keeps them).
/// With nothing else in it, the line's own words stand.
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
            heard: Mutex::new(["open the widow".to_owned(), reread].map(Ok).into()),
            chats: Mutex::new([vec![text(OWN), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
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
            .settling(settled.clone());
        engine.submit(talk(1));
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
        }
        afterwards(&mut engine).await;
        let models = script.models.lock().unwrap().clone();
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

/// Under the split, a call no words came of is read again, whichever model heard it, and the mind,
/// which waits for that reading, is told the words found, or that there are none.
#[tokio::test(start_paused = true)]
async fn under_the_split_a_call_with_no_words_is_read_again() {
    use crate::second_config::SttModel::{Nova, Parakeet};
    for (request, first, found) in [
        (9_991, Parakeet, "What time is it?"),
        (9_992, Parakeet, ""),
        (9_993, Nova, "What time is it?"),
        (9_994, Parakeet, "Hey Lamp."),
    ] {
        let _thread = thread_held();
        let script = Arc::new(Script {
            splits: true,
            heard: Mutex::new(["", found].map(|words| Ok(words.to_owned())).into()),
            ..Script::default()
        });
        let (engine, _) = scripted(script.clone());
        let settled = Arc::new(Settled::default());
        let told = settled.clone();
        let mut engine = engine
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
        turn_within(&mut engine, Duration::from_secs(20)).await;
        afterwards(&mut engine).await;
        assert_eq!(*script.models.lock().unwrap(), [first, Nova], "{request}");
        assert_eq!(waited(&script), [request]);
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
    let (finished_after_us, told, whole) =
        over_a_radio(9_981, ["Hey Lamp, what time", "Hey Lamp, what time is it?"]).await;
    assert!(finished_after_us <= 1_500_000, "{finished_after_us}");
    let words: Vec<&str> = told.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(words, ["Hey Lamp, what time", "Hey Lamp, what time is it?"]);
    assert!(
        told[0].1.abs_diff(OVER_US) <= 500_000 && told[0].1 < told[1].1,
        "{told:?}"
    );
    assert_eq!(whole, "Hey Lamp, what time is it?");
}

/// What the radio said over the end of their question was read with it, so the
/// mind takes neither for whole. Once a whole piece since is the radio's alone,
/// it is asked of the words up to the end of their sentence, and the line is
/// those.
#[tokio::test(start_paused = true)]
async fn the_radios_words_after_the_question_are_not_the_askers() {
    let (finished_after_us, told, whole) = over_a_radio(
        9_982,
        [
            "Hey Lamp, what time is it? for a",
            "Hey Lamp, what time is it? for a third day",
        ],
    )
    .await;
    assert!(finished_after_us <= 3_500_000, "{finished_after_us}");
    let mut words: Vec<&str> = told.iter().map(|(words, _)| words.as_str()).collect();
    words.dedup();
    assert_eq!(
        words,
        [
            "Hey Lamp, what time is it? for a",
            "Hey Lamp, what time is it? for a third day",
            "Hey Lamp, what time is it?",
        ]
    );
    assert_eq!(whole, "Hey Lamp, what time is it?");
}

/// When their voice went, in [`over_a_radio`].
const OVER_US: u64 = 7_000_000;

/// 4 s of a radio, 2 s of somebody who asks the lamp over it, and the radio
/// again, twice: the second question is asked in a line that is the radio's
/// already, and goes as the first. `alone` is what speech to text hears in
/// their sound alone. How long after their last word the line ended, what the
/// mind was asked, and the line's words. The radio's next line then ends as
/// soon as the answer waits, unless somebody calls the lamp in it.
async fn over_a_radio(request: u64, alone: [&str; 2]) -> (u64, Vec<(String, u64)>, String) {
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
    // Asked over it, and asked again in the line that goes on as the radio's.
    let asks = [request, request + 5];
    let line = |of| format!("radio-line-{of}");
    for of in asks {
        crate::hearing::opened_as(of, &line(of));
    }
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("the oil price fell hey lamp what time is it for a third day".to_owned()),
                Ok(alone[0].to_owned()),
                Ok(alone[1].to_owned()),
                Ok("the oil price fell hey lamp what time is it for a third day".to_owned()),
                Ok(alone[0].to_owned()),
                Ok(alone[1].to_owned()),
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
        .telling_words_so_far(Arc::new(move |of, words, until_us| {
            let until_us = until_us.expect("asked of a pause");
            so_far.lock().unwrap().push((words.to_owned(), until_us));
            let finished = if words.ends_with('?') {
                Finished::Yes
            } else {
                Finished::No
            };
            mind.take(judged(&line(of), until_us, finished));
        }))
        .settling(Arc::new(Settled::default()))
        .judging_pauses(answers)
        .telling_the_asker_gone(Box::new(Made(VecDeque::new())));
    let block_us =
        pai_audio::CAPTURE_SAMPLES as u64 * 1_000_000 / u64::from(pai_audio::CAPTURE_RATE);
    let mut went = Vec::new();
    for (round, request) in asks.into_iter().enumerate() {
        engine.submit(start(request));
        let from_us = 1_000_000 + round as u64 * 20_000_000;
        let (called_us, over_us) = (from_us + 4_000_000, from_us + OVER_US - 1_000_000);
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
            // The line's sound goes on for a moment, until it is ended.
            if finished_at.is_some_and(|finished| at_us >= finished + 3 * block_us) {
                break;
            }
        }
        let finished_at = finished_at.expect("the line ends");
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
        went.push((
            finished_at - over_us,
            std::mem::take(&mut *told.lock().unwrap()),
            whole,
        ));
        for (_, until_us) in &mut went[round].1 {
            *until_us -= from_us - 1_000_000;
        }
    }
    assert_eq!(went[0], went[1], "asked again over the same radio");
    // The radio talks on, and that is the next line; the one after is somebody
    // who calls the lamp in the middle of it.
    for (next, called) in [(request + 10, false), (request + 20, true)] {
        engine.submit(start(next));
        let mut ended = false;
        for sequence in 1..=100 {
            let at_us = 40_000_000 + next * 1_000_000 + sequence * block_us;
            if called && sequence == 60 {
                crate::asker_gone::name_began(at_us - 200_000);
            }
            if sequence == 80 {
                script.answer_ready.notify_one();
            }
            engine.submit(ProviderInput::Audio {
                request: next,
                privacy_generation: 1,
                sequence,
                read_completed_at_us: at_us,
                samples: vec![1; pai_audio::CAPTURE_SAMPLES],
            });
            tokio::time::sleep(Duration::from_micros(block_us)).await;
            while let Ok(event) = tokio::time::timeout(Duration::ZERO, engine.next()).await {
                if let ProviderOutput::AnswerReady {
                    ready, listened_us, ..
                } = event
                {
                    assert!(
                        ready && listened_us == u64::MAX && sequence >= 80,
                        "{event:?}"
                    );
                    assert!(!std::mem::replace(&mut ended, true), "once");
                }
            }
        }
        assert_eq!(ended, !called, "a call in it: {called}");
        engine.submit(end(next));
    }
    went.swap_remove(0)
}
