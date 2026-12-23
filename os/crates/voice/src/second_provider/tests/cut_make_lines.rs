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
