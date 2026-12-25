use super::*;

pub(crate) fn judged(line: &str, until_us: u64, finished: Finished) -> CallPause {
    CallPause {
        line: line.into(),
        until_us,
        finished,
        at_us: until_us + 1,
    }
}

/// An answer is for its own line and pause, comes again when it changes, and
/// isn't known once the judge that was asked no longer runs.
#[tokio::test(start_paused = true)]
async fn a_pause_is_answered_by_the_judge_that_was_asked() {
    crate::hearing::opened_as(9_351, "pause-1");
    let answers = PauseAnswers::default();
    let of = |until_us, told| {
        let asked = answers.of(9_351, until_us, "mind-1", told);
        tokio::time::timeout(Duration::from_millis(1), asked)
    };
    assert_eq!(of(7, None).await, Ok(Finished::NotKnown));
    answers.judge_is(Some("mind-1"));
    answers.take(judged("pause-1", 5, Finished::Yes));
    answers.take(judged("pause-2", 7, Finished::Yes));
    assert!(of(7, None).await.is_err(), "another pause's, or line's");
    answers.take(judged("pause-1", 7, Finished::No));
    assert_eq!(of(7, None).await, Ok(Finished::No));
    assert!(of(7, Some(Finished::No)).await.is_err(), "told twice");
    answers.take(judged("pause-1", 7, Finished::Yes));
    assert_eq!(of(7, Some(Finished::No)).await, Ok(Finished::Yes));
    // A new one was never asked, and it may come while the line waits.
    let (last, ()) = tokio::join!(answers.of(9_351, 9, "mind-1", None), async {
        answers.judge_is(Some("mind-2"));
    });
    assert_eq!(last, Finished::NotKnown);
}

/// Words the hearing doesn't say ask nobody: the line isn't left waiting for
/// an answer that never comes. Here it has no such line open, and newer words
/// took the place of the ones the question was with.
#[tokio::test(start_paused = true)]
async fn a_pause_whose_words_are_not_said_is_not_known() {
    let answers = PauseAnswers::default();
    answers.judge_is(Some("mind-1"));
    let of = |until_us| {
        let asked = answers.of(9_352, until_us, "mind-1", None);
        tokio::time::timeout(Duration::from_millis(1), asked)
    };
    assert!(of(7).await.is_err());
    let mut hearing = crate::hearing::Hearing::new("unasked");
    hearing.so_far(9_352, "what time is it", None);
    assert!(of(7).await.is_err());
    hearing.so_far(9_352, "what time is it", Some(7));
    assert_eq!(of(7).await, Ok(Finished::NotKnown));
    assert!(of(8).await.is_err(), "another pause's");
    crate::hearing::so_far(9_352, "what time is it", Some(8));
    assert!(of(8).await.is_err(), "still to be said");
    crate::hearing::so_far(9_352, "what time is it in", None);
    assert_eq!(of(8).await, Ok(Finished::NotKnown));
}

/// All words up to the pause are in with the last answer asked for, or with a
/// final result that listened past it; not with an older pause's answer, nor
/// with words that may still change.
#[tokio::test]
async fn the_words_up_to_a_pause_are_whole_only_once_all_are_in() {
    let answers = Arc::new(PauseAnswers::default());
    answers.judge_is(Some("mind-1"));
    let result = |r#final, asked_for| net::Listened {
        r#final,
        asked_for,
        ..net::Listened::default()
    };
    let mut pause = OpenPause::new(Some(answers));
    pause.words_asked_for();
    assert!(pause.begins(100, true));
    // They went on, and paused again.
    pause.words_asked_for();
    assert!(pause.begins(200, true));
    assert_eq!(pause.listened(&result(true, true), Some(100)), None);
    assert_eq!(pause.listened(&result(false, false), Some(300)), None);
    assert_eq!(pause.listened(&result(true, true), Some(190)), Some(200));
    assert!(pause.words_told(true));
    assert_eq!(pause.listened(&result(true, false), Some(400)), None);
    pause.words_asked_for();
    assert!(pause.begins(500, true));
    assert_eq!(pause.listened(&result(true, false), Some(500)), Some(500));
    assert!(!pause.words_told(false), "it had none");
}

/// What the bus says reaches the lines: the judge that runs, its answers, and
/// that it stops. Another program's health is none of the judge's.
#[test]
fn the_judge_and_its_answers_are_read_from_the_bus() {
    let root = Path::new("/tmp").join(format!("vp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let answers = start(&root).unwrap();
    let bus = Bus::new(&root).unwrap();
    let mut health = bus
        .publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), "call")
        .unwrap();
    let mut pauses = bus
        .publisher_declared(CallPause::TOPIC, &CallPause::declaration(), "call")
        .unwrap();
    // Said again until it is read: the reader may still be on its way.
    let mut until = |health_said: &Diagnostic, is: &dyn Fn() -> bool| {
        let by = std::time::Instant::now() + Duration::from_secs(10);
        while !is() {
            assert!(std::time::Instant::now() < by, "{health_said:?}");
            let now_us = pai_bus::monotonic_us();
            health.publish_json(now_us, health_said).unwrap();
            let answer = judged("bus-1", 7, Finished::Yes);
            pauses.publish_json(now_us, &answer).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    until(&Diagnostic::ok("eyes"), &|| !held(&answers.kept).is_empty());
    assert_eq!(answers.judge(), None);
    until(&Diagnostic::ok(HEALTH_NAME), &|| answers.judge().is_some());
    until(&Diagnostic::stopping(HEALTH_NAME), &|| {
        answers.judge().is_none()
    });
    let _ = std::fs::remove_dir_all(&root);
}
