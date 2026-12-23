//! The sounds made ahead while the voice refuses every sentence
//! (`super::ahead::Pause`): lamp-a63e on 23 Dec, its usage limit reached.
use super::*;
use crate::second_provider::ahead::{FIRST_WAIT, MOST_WAIT};

/// The engine with the limit's own lines to make ahead, its voice refusing.
fn refused() -> (Engine, Arc<Script>) {
    let script = Arc::new(Script {
        refusing: AtomicBool::new(true),
        ..Script::default()
    });
    let (built, _, _) = scripted(script.clone());
    let engine = built.saying_when_down(true).for_limit_language(None);
    (engine, script)
}

/// What was asked of the voice since the last call, once it is quiet: the
/// down lines, then the fixed lines (two tasks, in either order).
async fn asked(script: &Script) -> (Vec<String>, Vec<String>) {
    for _ in 0..500 {
        tokio::task::yield_now().await;
    }
    std::mem::take(&mut *script.spoken.lock().unwrap())
        .into_iter()
        .partition(|line| DOWN_LINES.contains(&line.as_str()))
}

/// A pass ends at its first refused fixed line, no heard line asks again
/// within the wait, and the next pass begins with a line not yet tried.
#[tokio::test(start_paused = true)]
async fn a_voice_that_refuses_is_not_asked_for_every_line_at_each_heard_line() {
    let _thread = thread_held();
    let (mut engine, script) = refused();
    engine.render_lines();
    let (down, first) = asked(&script).await;
    assert_eq!(down.len(), DOWN_LINES.len(), "{down:?}");
    assert_eq!(first.len(), 1, "{first:?}");
    for request in 1..=5 {
        engine.submit(start(request));
    }
    assert_eq!(asked(&script).await, Default::default());
    tokio::time::advance(FIRST_WAIT).await;
    engine.submit(start(6));
    let (down, second) = asked(&script).await;
    assert_eq!(down.len(), DOWN_LINES.len(), "{down:?}");
    assert_eq!(second.len(), 1, "{second:?}");
    assert_ne!(first, second, "another line is tried");
}

/// A turn whose voice answers ends the wait, and the next heard line makes
/// every line; a chat that answers with the voice still refusing does not.
#[tokio::test(start_paused = true)]
async fn only_the_voice_answering_ends_the_wait() {
    let _thread = thread_held();
    let (mut engine, script) = refused();
    // The longest wait, so no time a turn takes ends it.
    while engine.shared.fixed_clips.pause.failed() < MOST_WAIT {
        tokio::time::advance(MOST_WAIT).await;
    }
    engine.shared.down.as_ref().unwrap().pause.failed();
    for request in 1..=2 {
        script.heard.lock().unwrap().push_back(Ok("Hello.".into()));
        let answer = vec![text("Hi there."), Ok(ChatEvent::Done)];
        script.chats.lock().unwrap().push_back(answer);
        script.refusing.store(request == 1, Ordering::Relaxed);
        engine.submit(start(request));
        engine.submit(audio(request, 1));
        engine.submit(end(request));
        let out = turn(&mut engine).await;
        assert_eq!(script.asked.lock().unwrap().len(), request as usize);
        assert_eq!(
            out.iter().any(|label| label.starts_with("audio:")),
            request == 2,
            "{out:?}"
        );
        assert_eq!(engine.shared.fixed_clips.pause.on(), request == 1);
    }
    engine.submit(start(3));
    asked(&script).await;
    let shared = &engine.shared;
    for line in crate::action_claim::SAID_LINES
        .into_iter()
        .chain(crate::second_provider::limit_local::time_pieces())
    {
        assert!(shared.fixed_clips.kept(line).is_some(), "{line}");
    }
    assert!(
        shared
            .down
            .as_ref()
            .unwrap()
            .limit
            .lock()
            .unwrap()
            .is_some()
    );
}
