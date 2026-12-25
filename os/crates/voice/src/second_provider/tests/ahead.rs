//! The sounds made ahead while the voice refuses every sentence
//! (`super::ahead::Pause`): lamp-a63e on 23 Dec, its usage limit reached.
use super::*;
use crate::second_provider::ahead::{FIRST_WAIT, MOST_WAIT};

/// The engine with a spoken stop's two lines and the usage limit's to make ahead, its voice refusing.
fn refused() -> (Engine, Arc<Script>) {
    let script = Arc::new(Script {
        refusing: AtomicBool::new(true),
        ..Script::default()
    });
    let (built, _) = scripted(script.clone());
    let engine = built.saying_the_limit().ending_spoken_stops(true);
    (engine, script)
}

/// What was asked of the voice since the last call, once it is quiet.
async fn asked(script: &Script) -> Vec<String> {
    for _ in 0..500 {
        tokio::task::yield_now().await;
    }
    std::mem::take(&mut *script.spoken.lock().unwrap())
}

/// A pass ends at its first refused fixed line, no heard line asks again
/// within the wait, and the next pass begins with a line not yet tried.
#[tokio::test(start_paused = true)]
async fn a_voice_that_refuses_is_not_asked_for_every_line_at_each_heard_line() {
    let _thread = thread_held();
    let (mut engine, script) = refused();
    engine.render_lines();
    let first = asked(&script).await;
    assert_eq!(first.len(), 1, "{first:?}");
    for request in 1..=5 {
        engine.submit(start(request));
    }
    assert!(asked(&script).await.is_empty());
    tokio::time::advance(FIRST_WAIT).await;
    engine.submit(start(6));
    let second = asked(&script).await;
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
    for line in [
        crate::spoken_stop::LINE,
        crate::make_skill_local::WONT_MAKE_LINE,
        DOWN_LINE_LIMIT,
    ] {
        assert!(shared.fixed_kept(line).is_some(), "{line}");
    }
}

/// A clip kept in one voice is never played once the lamp speaks in another,
/// nor is one kept whose rendering the change overtook (#12831).
#[test]
fn a_fixed_lines_clip_is_kept_for_the_voice_it_was_rendered_in() {
    let clips = FixedClips::default();
    clips.keep(0, DOWN_LINE_LIMIT, vec![1]);
    assert_eq!(clips.kept(0, DOWN_LINE_LIMIT), Some(vec![1]));
    assert_eq!(clips.kept(1, DOWN_LINE_LIMIT), None);
    clips.keep(1, DOWN_LINE_LIMIT, vec![2]);
    clips.keep(0, DOWN_LINE_LIMIT, vec![3]);
    assert_eq!(clips.kept(1, DOWN_LINE_LIMIT), Some(vec![2]));
}
