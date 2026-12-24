//! 23 Dec, #10680, Lead: a make whose turn was cut says its line only when
//! every later line's settled words are known and none had any
//! (`make_skill_local::LinesSince`). What each spoken line tells it.
use super::*;

/// Line `request`, heard as `own` with `on_the_way` before its end, begun
/// over the lamp's voice when `over`; its turn played out.
async fn line(request: u64, own: &str, on_the_way: &[&str], over: bool) {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(own.to_owned())].into()),
        said: Mutex::new([on_the_way.iter().map(|w| (*w).to_owned()).collect()].into()),
        chats: Mutex::new([vec![text("Yes?"), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (built, _, _) = scripted(script);
    let mut engine = built.ending_spoken_stops(true);
    engine.submit(start_marked(request, over, false, false));
    engine.submit(audio(request, 1));
    engine.submit(end(request));
    let _ = turn(&mut engine).await;
}

#[tokio::test]
async fn a_cut_make_is_told_each_lines_settled_words() {
    let lines = crate::make_skill_local::lines_since();
    let now = Duration::ZERO;
    // A line with no words, its final empty and nothing on the way.
    line(2, "", &[], true).await;
    assert!(lines.only_wordless_after(1, now), "0 words: noise");
    // Its final empty, but "Stop Lamp." on the way over the lamp's voice:
    // a stop, the person's words.
    line(3, "", &["Stop", "Stop Lamp."], true).await;
    assert!(!lines.only_wordless_after(2, now), "a stop on the way");
    // A line with words.
    line(4, "What time is it?", &[], false).await;
    assert!(!lines.only_wordless_after(3, now), "words");
    // Its final empty, its words on the way thrown away: still a person's.
    line(5, "", &["Tell me"], true).await;
    assert!(!lines.only_wordless_after(4, now), "words on the way");
}

/// A line begun whose words never came, given up for a newer line with
/// none: its words are not known, so nothing is said.
#[tokio::test]
async fn a_line_given_up_unheard_keeps_a_cut_make_silent() {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(String::new()), Ok(String::new())].into()),
        ..Script::default()
    });
    let (built, _, _) = scripted(script);
    let mut engine = built;
    engine.submit(start(2));
    engine.submit(audio(2, 1));
    engine.submit(start(3));
    engine.submit(audio(3, 1));
    engine.submit(end(3));
    let _ = turn(&mut engine).await;
    let lines = crate::make_skill_local::lines_since();
    assert!(
        !lines.only_wordless_after(1, Duration::ZERO),
        "request 2 never heard"
    );
    // The newer line alone, after it, had no words.
    assert!(lines.only_wordless_after(2, Duration::ZERO));
}

/// The Reviewer-lead's P2 on #12659: one line with no words cuts a turn
/// whose make runs on. Only the make may say a line for it: the cut turn's
/// round is the lamp's own model's, which keeps no agent's answer, so
/// #12608's `kept_round::answer_counted` has none to keep for the wordless
/// line, and that line says nothing of the cut turn (an agent's answer is
/// kept only by `agent_reply`, whose turns run no local make).
#[tokio::test]
async fn a_make_cut_by_one_wordless_line_has_one_speaker() {
    let script = Arc::new(Script {
        heard: Mutex::new(
            [
                Ok("Make a skill: when I come back to my desk, nod at me.".to_owned()),
                Ok(String::new()),
            ]
            .into(),
        ),
        chats: Mutex::new(
            [vec![
                text("I'll make it."),
                Ok(ChatEvent::ToolCalls(vec![call(
                    "c1",
                    crate::made_skill::MAKE,
                    json!({"request": "when I come back to my desk, nod at me"}),
                )])),
                Ok(ChatEvent::Done),
            ]]
            .into(),
        ),
        ..Script::default()
    });
    let (began, under_way) = std::sync::mpsc::channel();
    let runner: ToolRunner = Arc::new(move |_, _, _, _| {
        let _ = began.send(());
        Box::pin(async {
            tokio::time::sleep(Duration::from_secs(30)).await;
            json!({"ok": true})
        })
    });
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let mut engine = Engine::with_clock(
        script,
        Arc::new(|| "SYSTEM".to_owned().into()),
        runner,
        Arc::new(move || *clock.lock().unwrap()),
    )
    .announcing(false);
    engine.submit(start(1));
    engine.submit(audio(1, 1));
    engine.submit(end(1));
    let (mut calling, mut heard) = (false, false);
    while !(calling && heard) {
        calling |= under_way.try_recv().is_ok();
        if let Ok(event) = tokio::time::timeout(Duration::from_millis(20), engine.next()).await {
            heard |= matches!(event, ProviderOutput::Audio { .. });
        }
    }
    engine.submit(start_marked(2, true, false, false));
    engine.retire_through(1);
    engine.submit(audio(2, 1));
    engine.submit(end(2));
    let mut said = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), engine.next())
            .await
            .expect("line 2's turn ends");
        match event {
            ProviderOutput::Transcript {
                request: Some(2),
                text,
                ..
            } if !text.is_empty() => said.push(text),
            ProviderOutput::TurnComplete { request: 2, .. } => break,
            _ => {}
        }
    }
    assert!(
        engine.shared.kept_answer.lock().unwrap().is_none(),
        "no kept answer for the wordless line to say"
    );
    assert!(said.is_empty(), "the wordless line said {said:?}");
    assert!(
        crate::make_skill_local::lines_since().only_wordless_after(1, Duration::ZERO),
        "the make is the one that says its line"
    );
}
