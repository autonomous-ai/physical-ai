use super::*;

pub(crate) fn judged(line: &str, until_us: u64, finished: Finished) -> CallPause {
    CallPause {
        theirs: None,
        to_others: None,
        others_follow: false,
        leaves: None,
        line: line.into(),
        until_us,
        finished,
        at_us: until_us + 1,
    }
}

/// The mind that runs as the test begins, by the start it is given.
fn mind(boot: &str) -> (u32, String) {
    (1, boot.to_owned())
}

/// An answer is for its own line and pause, comes again when it changes, and
/// isn't known once the mind that was asked is gone, however it went.
#[tokio::test(start_paused = true)]
async fn a_pause_is_answered_by_the_mind_that_was_asked() {
    crate::hearing::opened_as(9_351, "pause-1");
    let runs = Arc::new(Mutex::new(Some(vec![mind("one")])));
    let now = runs.clone();
    let answers = PauseAnswers::new(move || held(&now).clone());
    let asked = [mind("one")];
    let of = |until_us, told| {
        let answer = answers.of(9_351, until_us, &asked, told);
        tokio::time::timeout(LOOK_EVERY * 2, answer)
    };
    answers.take(judged("pause-1", 5, Finished::Yes));
    answers.take(judged("pause-2", 7, Finished::Yes));
    assert!(of(7, None).await.is_err(), "another pause's, or line's");
    // No answer yet, said at once, and then one that counts.
    for finished in [Finished::NotKnown, Finished::No, Finished::Yes] {
        answers.take(judged("pause-1", 7, finished));
        assert_eq!(of(7, None).await, Ok(finished));
        assert!(of(7, Some(finished)).await.is_err(), "told twice");
    }
    // The bus can't be read: that tells nothing of the mind.
    *held(&runs) = None;
    assert!(of(9, None).await.is_err());
    // It died, or runs anew: this one was never asked. Told once.
    for left in [vec![], vec![mind("two")]] {
        *held(&runs) = Some(vec![mind("one")]);
        let (last, ()) = tokio::join!(of(9, None), async {
            *held(&runs) = Some(left);
        });
        assert_eq!(last, Ok(Finished::NotKnown));
        assert!(of(9, Some(Finished::NotKnown)).await.is_err());
    }
}

/// Words the hearing doesn't say ask nobody: the line isn't left waiting for
/// an answer that never comes. Here it has no such line open, and newer words
/// took the place of the ones the question was with.
#[tokio::test(start_paused = true)]
async fn a_pause_whose_words_are_not_said_is_not_known() {
    let answers = PauseAnswers::new(|| Some(vec![mind("one")]));
    let asked = [mind("one")];
    let of = |until_us| {
        let answer = answers.of(9_352, until_us, &asked, None);
        tokio::time::timeout(LOOK_EVERY * 2, answer)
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

/// The same pause told again before the first telling is said is still asked of:
/// the asker's words are, for as long as another voice goes on.
#[tokio::test(start_paused = true)]
async fn a_pause_told_again_at_once_is_still_asked_of() {
    crate::hearing::opened_as(9_353, "pause-again");
    let answers = PauseAnswers::new(|| Some(vec![mind("one")]));
    let asked = [mind("one")];
    crate::hearing::so_far(9_353, "what time is it", Some(7));
    crate::hearing::so_far(9_353, "what time is it", Some(7));
    answers.take(judged("pause-again", 7, Finished::Yes));
    assert_eq!(answers.of(9_353, 7, &asked, None).await, Finished::Yes);
}

/// All words up to the pause are in with the last answer asked for, or with a
/// final result that listened past it; not with an older pause's answer, nor
/// with words that may still change.
#[tokio::test]
async fn the_words_up_to_a_pause_are_whole_only_once_all_are_in() {
    let answers = Arc::new(PauseAnswers::new(|| Some(vec![mind("one")])));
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

/// What the bus says reaches the lines: which mind runs, and its answers.
#[test]
fn the_mind_and_its_answers_are_read_from_the_bus() {
    let root = Path::new("/tmp").join(format!("vj-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let answers = start(&root).unwrap();
    assert_eq!(answers.minds(), []);
    let bus = Bus::new(&root).unwrap();
    let mut alive = bus
        .publisher_declared(
            pai_msgs::MindDecision::TOPIC,
            &pai_msgs::MindDecision::declaration(),
            "mind",
        )
        .unwrap();
    let mut pauses = bus
        .publisher_declared(CallPause::TOPIC, &CallPause::declaration(), "call")
        .unwrap();
    // Said again until it is read: the reader may still be on its way.
    let by = std::time::Instant::now() + Duration::from_secs(10);
    while held(&answers.kept).is_empty() || answers.minds().is_empty() {
        assert!(std::time::Instant::now() < by);
        alive.alive().unwrap();
        let answer = judged("bus-1", 7, Finished::Yes);
        pauses
            .publish_json(pai_bus::monotonic_us(), &answer)
            .unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = std::fs::remove_dir_all(&root);
}
