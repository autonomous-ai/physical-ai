//! Admission, interruption and carry under the ordinary follow-up policy.
use super::*;

#[tokio::test(start_paused = true)]
async fn interrupting_an_admitted_line_does_not_repeat_its_verdict() {
    for action in ["retire", "stop", "replace"] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok("What time is it?".to_owned())].into()),
            chats: Mutex::new([vec![text("Well, ")]].into()),
            hold_chat: true,
            ..Script::default()
        });
        let (engine, _) = scripted(script);
        let (mut engine, told) = telling(engine);
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        tokio::time::sleep(Duration::from_secs(2)).await;
        let expected = [(1, pai_msgs::TurnVerdict::Answered)];
        assert_eq!(
            *told.lock().unwrap(),
            expected,
            "{action} before interruption"
        );
        match action {
            "retire" => engine.retire_through(1),
            "stop" => engine.stop_through(1),
            _ => engine.submit(start(2)),
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            *told.lock().unwrap(),
            expected,
            "{action} after interruption"
        );
    }
}

/// A packet of silence read at `at_us`.
fn audio_at(request: u64, at_us: u64) -> ProviderInput {
    ProviderInput::Audio {
        request,
        privacy_generation: 1,
        sequence: 1,
        read_completed_at_us: at_us,
        samples: vec![0; pai_audio::CAPTURE_SAMPLES],
    }
}

/// Brain v3's `hearing/line`: in talk between people the next line often
/// begins before the last one's words are back. Its turn is over, it asks
/// and says nothing, and its words are still told, by its own number. Told
/// too, as having none, so that nobody waits for them: a short line, whose
/// sound all went first in the next one's, and one before a stop or a change
/// of the privacy switch.
#[tokio::test(start_paused = true)]
async fn a_line_the_next_one_began_before_its_words_is_still_told() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Then {
        Talk,
        Stop,
        Privacy,
    }
    for (blocks, then, first) in [
        (200, Then::Talk, true),
        (20, Then::Talk, false),
        (200, Then::Stop, false),
        (200, Then::Privacy, false),
    ] {
        let played = Arc::new(Script {
            finish_after: Some(Duration::from_millis(800)),
            heard: Mutex::new(
                ["shall we eat at eight?", "yes, let's."]
                    .map(|words| Ok(words.to_owned()))
                    .into(),
            ),
            ..Script::default()
        });
        let (engine, now) = scripted(played.clone());
        let told: Arc<Mutex<Vec<(u64, String)>>> = Arc::default();
        let every = told.clone();
        let mut engine = engine.telling_every_line(Arc::new(move |request, words| {
            every.lock().unwrap().push((request, words.to_owned()));
        }));
        engine.privacy((true, 1, true, 1));
        engine.submit(start(1));
        for block in 0..blocks {
            engine.submit(audio_at(1, 1_000_000 + block * 10_000));
            tokio::task::yield_now().await;
        }
        engine.submit(end(1));
        tokio::time::sleep(Duration::from_millis(300)).await;
        *now.lock().unwrap() += Duration::from_millis(300);
        match then {
            Then::Talk => engine.retire_through(1),
            Then::Stop => engine.stop_through(1),
            Then::Privacy => {
                engine.retire_through(1);
                engine.privacy((true, 2, true, 2));
            }
        }
        engine.submit(start(2));
        engine.submit(audio_at(2, 1_000_000 + 2_300_000));
        engine.submit(end(2));
        let heard = turn_within(&mut engine, Duration::from_secs(5)).await;
        assert_eq!(heard.last().unwrap(), "complete", "{blocks} {then:?}");
        let said = "heard:shall we eat at eight?";
        assert!(!heard.iter().any(|label| label == said), "{heard:?}");
        assert!(played.asked.lock().unwrap().is_empty(), "{blocks} {then:?}");
        let of_1 = if first { "shall we eat at eight?" } else { "" };
        let expected = [(1, of_1.to_owned()), (2, "yes, let's.".to_owned())];
        assert_eq!(*told.lock().unwrap(), expected, "{blocks} {then:?}");
    }
}
