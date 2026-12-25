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
        let (mut engine, told) = telling(engine.heeding(Arc::new(|_, _, _, _, _| None)));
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
