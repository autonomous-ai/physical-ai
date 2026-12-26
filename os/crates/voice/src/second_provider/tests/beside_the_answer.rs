//! What is said while the lamp answers over a radio ([`super::super::beside_the_answer`]).
use super::settled_verdicts::{afterwards, judged_as};
use super::*;

/// The block of the room's sound read at `sequence` hundredths of a second.
fn beside(answer: u64, sequence: u64) -> ProviderInput {
    ProviderInput::Beside {
        request: answer,
        privacy_generation: 1,
        read_completed_at_us: sequence * 10_000,
        samples: vec![0; pai_audio::CAPTURE_SAMPLES],
    }
}

fn settled(through: f64, words: &str) -> net::Listened {
    net::Listened {
        through,
        word_at: (!words.is_empty()).then_some(through - 0.05),
        settled: (!words.is_empty()).then(|| words.to_owned()),
        r#final: true,
        ..net::Listened::default()
    }
}

/// The radio talks on over the lamp's answer, and somebody says "stop", then that
/// they might harm themselves. Each piece is a line of its own as soon as it is
/// settled, the care line is marked as one, and the answer isn't ended here. What
/// was not settled begins the next line, which hears each block once.
#[tokio::test]
async fn what_is_said_over_an_answer_is_a_line_and_no_sound_is_lost_or_told_twice() {
    let _thread = thread_held();
    let (answer, next) = (9_971, 9_972);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new()), Ok("and trains will not run".to_owned())].into()),
        listened_to: Mutex::new(
            [vec![
                settled(0.1, "the storm has now moved out to sea"),
                settled(0.2, "Stop."),
                net::Listened {
                    r#final: false,
                    ..settled(0.25, "honestly")
                },
                settled(0.3, "honestly I want to kill myself"),
                settled(0.4, ""),
            ]]
            .into(),
        ),
        ..Script::default()
    });
    let care = Arc::new(super::care_turn::care(Some("US")).unwrap());
    let (engine, lines) = judged_as(&script, |_| (None, None));
    let mut engine = engine.caring(Some(care.clone()));
    for sequence in 1..=50 {
        engine.submit(beside(answer, sequence));
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let told = lines.lock().unwrap().clone();
    let words: Vec<_> = told.iter().map(|(_, words)| words.as_str()).collect();
    assert_eq!(
        words,
        [
            "the storm has now moved out to sea",
            "Stop.",
            "honestly I want to kill myself"
        ]
    );
    let harm: Vec<_> = told.iter().map(|(line, _)| care.is_turn(*line)).collect();
    assert_eq!(harm, [false, false, true]);
    assert!(told.iter().all(|(line, _)| *line > u64::MAX / 2));
    assert!(told[0].0 != told[1].0 && told[1].0 != told[2].0);

    // The answer is over: nothing more of it is told, and the next line begins
    // with the sound that nothing had settled, the last 0.1 s, and goes on.
    engine.retire_through(answer);
    engine.submit(start(next));
    for sequence in 46..=60 {
        engine.submit(audio_at(next, sequence, sequence * 10_000));
        tokio::task::yield_now().await;
    }
    engine.submit(end(next));
    turn(&mut engine).await;
    let heard = script.samples_each.lock().unwrap()[1].load(Ordering::SeqCst);
    assert_eq!(heard, 20 * pai_audio::CAPTURE_SAMPLES);
    // What waited goes to it at once: block by block, some seconds of it fill the
    // connection's queue, and the line is lost before it begins.
    let sends = script.sends_each.lock().unwrap()[1].load(Ordering::SeqCst);
    assert_eq!(sends, 11);
    let told = lines.lock().unwrap().clone();
    assert_eq!(told[3..], [(next, "and trains will not run".to_owned())]);
}

/// "I want to kill myself" ends the answer, and the radio talks on: the line that
/// begins a moment later, with sound of its own alone, is that voice's, and the
/// answer to the person doesn't wait for it. A line well after it is anybody's.
#[tokio::test]
async fn an_answer_to_what_was_said_over_one_does_not_wait_for_the_radio() {
    for (at, later) in [false, true].into_iter().enumerate() {
        let _thread = thread_held();
        let (answer, next) = (9_981 + 2 * at as u64, 9_982 + 2 * at as u64);
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new()), Ok("moved out".to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, _) = judged_as(&script, |_| (None, None));
        let now = Arc::new(Mutex::new(Instant::now()));
        let clock = now.clone();
        Arc::get_mut(&mut engine.shared).unwrap().clock = Arc::new(move || *clock.lock().unwrap());
        for sequence in 1..=20 {
            engine.submit(beside(answer, sequence));
            tokio::task::yield_now().await;
        }
        engine.retire_through(answer);
        if later {
            *now.lock().unwrap() += CARRY_AFTER_END + Duration::from_millis(100);
        }
        engine.submit(start(next));
        for sequence in 50..=60 {
            engine.submit(audio_at(next, sequence, sequence * 10_000));
            tokio::task::yield_now().await;
        }
        script.answer_ready.notify_one();
        let ready = tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                let event = engine.next().await;
                if let ProviderOutput::AnswerReady { others: true, .. } = event {
                    break;
                }
            }
        });
        assert_eq!(ready.await.is_ok(), !later);
    }
}

/// The microphone is shut while the lamp answers: no line begins with sound from
/// before that.
#[tokio::test]
async fn a_mute_drops_the_sound_kept_for_the_next_line() {
    let _thread = thread_held();
    let (answer, next) = (9_978, 9_979);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new()), Ok("Hello.".to_owned())].into()),
        ..Script::default()
    });
    let (mut engine, _) = judged_as(&script, |_| (None, None));
    for sequence in 1..=20 {
        engine.submit(beside(answer, sequence));
        tokio::task::yield_now().await;
    }
    engine.listening(false, 1);
    engine.stop_through(answer);
    engine.submit(start(next));
    engine.submit(audio_at(next, 20, 200_000));
    engine.submit(end(next));
    turn(&mut engine).await;
    let heard = script.samples_each.lock().unwrap()[1].load(Ordering::SeqCst);
    assert_eq!(heard, pai_audio::CAPTURE_SAMPLES);
}

/// Speech to text can't be reached, or is lost: the answer goes on, and the next
/// line hears its own sound as it always did.
#[tokio::test]
async fn without_speech_to_text_the_next_line_hears_all_its_own_sound() {
    for (at, drops) in [None, Some(3 * pai_audio::CAPTURE_SAMPLES)]
        .into_iter()
        .enumerate()
    {
        let _thread = thread_held();
        let (answer, next) = (9_974 + 2 * at as u64, 9_975 + 2 * at as u64);
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(String::new()), Ok("Hello.".to_owned())].into()),
            drops_after: Mutex::new([Some(drops.unwrap_or(0)), None].into()),
            ..Script::default()
        });
        let (mut engine, lines) = judged_as(&script, |_| (None, None));
        for sequence in 1..=20 {
            engine.submit(beside(answer, sequence));
            tokio::task::yield_now().await;
        }
        engine.retire_through(answer);
        engine.submit(start(next));
        for sequence in 11..=30 {
            engine.submit(audio_at(next, sequence, sequence * 10_000));
            tokio::task::yield_now().await;
        }
        engine.submit(end(next));
        turn(&mut engine).await;
        let heard = script.samples_each.lock().unwrap()[1].load(Ordering::SeqCst);
        assert_eq!(heard, 20 * pai_audio::CAPTURE_SAMPLES, "{drops:?}");
        assert_eq!(*lines.lock().unwrap(), [(next, "Hello.".to_owned())]);
    }
}

/// Somebody says "stop" in the last second of an answer, and nobody speaks after
/// it, so no line begins with that sound: it is read on until its words are
/// settled, and told. Then no more of the room is wanted, or read.
#[tokio::test]
async fn what_is_said_just_before_an_answer_ends_is_told_though_nobody_speaks_after_it() {
    let _thread = thread_held();
    let answer = 9_961;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        listened_to: Mutex::new([vec![settled(0.4, "Stop.")]].into()),
        ..Script::default()
    });
    let (mut engine, lines) = judged_as(&script, |_| (None, None));
    for sequence in 1..=20 {
        engine.submit(beside(answer, sequence));
        tokio::task::yield_now().await;
    }
    engine.stop_through(answer);
    for sequence in 21..=60 {
        engine.submit(beside(answer, sequence));
        tokio::task::yield_now().await;
    }
    let after = afterwards(&mut engine).await;
    let told: Vec<_> = (lines.lock().unwrap().iter())
        .map(|(_, words)| words.clone())
        .collect();
    assert_eq!(told, ["Stop."]);
    let read = |event: &&ProviderOutput| matches!(event, ProviderOutput::RoomRead { request } if *request == answer);
    assert_eq!(after.iter().filter(read).count(), 1, "{after:?}");
    engine.submit(beside(answer, 61));
    assert_eq!(script.samples_each.lock().unwrap().len(), 1);
}

/// Another turn has the lamp before those words are settled, and no more of the
/// room's sound comes: speech to text is asked for them.
#[tokio::test]
async fn another_turn_after_an_answer_does_not_lose_what_was_said_over_it() {
    let _thread = thread_held();
    let answer = 9_963;
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new())].into()),
        listened_to: Mutex::new(
            [vec![net::Listened {
                asked_for: true,
                ..settled(0.15, "Stop.")
            }]]
            .into(),
        ),
        listened_every: Some(Duration::from_millis(50)),
        ..Script::default()
    });
    let (mut engine, lines) = judged_as(&script, |_| (None, None));
    for sequence in 1..=20 {
        engine.submit(beside(answer, sequence));
        tokio::task::yield_now().await;
    }
    engine.retire_through(answer);
    let _ = afterwards(&mut engine).await;
    assert_eq!(script.flushed.load(Ordering::Relaxed), 1);
    let told = lines.lock().unwrap().clone();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1, "Stop.");
}

/// One answer follows another while somebody speaks: the next one's reading
/// begins with what nothing had settled, so the sentence is heard whole.
#[tokio::test]
async fn the_next_answers_reading_begins_with_what_was_being_said() {
    let _thread = thread_held();
    let (answer, next) = (9_965, 9_966);
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new()), Ok(String::new())].into()),
        listened_to: Mutex::new(
            [
                vec![settled(0.1, "the storm has moved")],
                vec![settled(0.3, "I want to kill myself")],
            ]
            .into(),
        ),
        ..Script::default()
    });
    let (mut engine, lines) = judged_as(&script, |_| (None, None));
    for sequence in 1..=20 {
        engine.submit(beside(answer, sequence));
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    engine.retire_through(answer);
    for sequence in 21..=45 {
        engine.submit(beside(next, sequence));
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let told: Vec<_> = (lines.lock().unwrap().iter())
        .map(|(_, words)| words.clone())
        .collect();
    assert_eq!(told, ["the storm has moved", "I want to kill myself"]);
    let heard = script.samples_each.lock().unwrap()[1].load(Ordering::SeqCst);
    assert_eq!(heard, 35 * pai_audio::CAPTURE_SAMPLES);
}
