//! What a line was is `pai-call`'s settled verdict, and nothing else (contract
//! 0.114, [`crate::settled`]): the words go out first, the turn waits for it,
//! and the same words are answered or stopped as it says.
use super::*;
use crate::settled::{Settled, tests::verdict};
use pai_msgs::{CallKind, CalledWhy};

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
    let (engine, _, _) = scripted(script.clone());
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
        let (engine, _, _) = scripted(script.clone());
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
            agent_route: true,
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new([Ok(story.to_owned()), Ok(newer.to_owned())].into()),
            chats: Mutex::new([vec![text("Once."), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (engine, _, _) = scripted(script.clone());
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
        agent_route: true,
        finish_after: Some(Duration::from_millis(800)),
        heard: Mutex::new(
            ["Tell me a story.", "A long one.", ""]
                .map(|words| Ok(words.to_owned()))
                .into(),
        ),
        chats: Mutex::new([vec![text("Once."), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _, _) = scripted(script.clone());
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
