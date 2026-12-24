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
