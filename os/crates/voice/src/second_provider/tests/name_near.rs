//! Opening words must reach the model unchanged.
use super::*;
#[tokio::test]
async fn a_similar_opening_is_never_replaced_with_the_lamps_name() {
    for heard in [
        "Life, what time is it?",
        "Hey Lynn, can we talk?",
        "Mom, can you help?",
    ] {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(heard.to_owned())].into()),
            ..Script::default()
        });
        let (mut engine, lines) = judged_as(&script, |_| (Some(CalledWhy::Name), None));
        engine.submit(start(1));
        engine.submit(audio(1, 1));
        engine.submit(end(1));
        assert_eq!(turn(&mut engine).await.last().unwrap(), "complete");
        assert_eq!(*lines.lock().unwrap(), [(1, heard.to_owned())]);
    }
}
/// Set off as a name is: first, past a greeting at most, then a comma or
/// a stop, or the whole line.
#[test]
fn a_first_word_is_set_off_by_a_comma_a_stop_or_the_lines_end() {
    use super::super::first_word_set_off;
    fn word(text: &str) -> Option<&str> {
        first_word_set_off(text).map(|(from, to)| &text[from..to])
    }
    assert_eq!(word("Louvre, I want"), Some("Louvre"));
    assert_eq!(word("  Life. I need a gift"), Some("Life"));
    assert_eq!(word("Hey Month, what"), Some("Month"));
    assert_eq!(word("Hey, Life."), Some("Life"));
    assert_eq!(word("Lynn"), Some("Lynn"));
    assert_eq!(word("Louvre is a museum"), None);
    assert_eq!(word("Hey"), None);
    assert_eq!(word(""), None);
}
