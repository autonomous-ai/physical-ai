//! `PAI_CARE_LINE` on the second route (#7689): a line with words of
//! self-harm is marked as it is heard, and its answer, which has a turn of its
//! own, is followed by the fixed care line for the lamp's region and language,
//! never the model's words. An ordinary line, and every line with the switch
//! off, have the answer alone.
use super::*;

/// A line heard as `heard`, then its answer `reply` in a turn of its own: what
/// was said, and whether the line was marked as one of self-harm.
fn care_turn(
    care: Option<crate::care_line::Care>,
    heard: &str,
    reply: &str,
) -> (Vec<String>, bool) {
    care_turn_with(care.map(Arc::new), heard, reply)
}

/// With `pai-call` gone, no verdict ever comes: the answer to words of
/// self-harm is waited for at once, and is said with the care line after it
/// (contract 0.114).
#[tokio::test(start_paused = true)]
async fn words_of_self_harm_wait_for_no_verdict() {
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("honestly I want to kill myself".to_owned())].into()),
        chats: Mutex::new([vec![text(REPLY), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script.clone());
    let mut engine = engine
        .caring(care(Some("US")).map(Arc::new))
        .settling(Arc::default());
    spoken_turn_as(&mut engine, 9_342);
    turn(&mut engine).await;
    settled_verdicts::afterwards(&mut engine).await;
    assert_eq!(settled_verdicts::waited(&script), [9_342]);
    engine.submit(talk(9_343));
    let said = said(turn(&mut engine).await);
    assert_eq!(
        said,
        [format!("said:{REPLY}"), format!("said:{}", us_line())]
    );
}

/// With the mind gone, and no verdict either: the line is told as lost at once, so the lamp says it
/// can't answer, and the line with a place to turn is owed to that turn.
#[tokio::test(start_paused = true)]
async fn words_of_self_harm_nobody_answers_are_told_with_no_verdict() {
    let _thread = thread_held();
    let script = Arc::new(Script {
        heard: Mutex::new([Ok("honestly I want to kill myself".to_owned())].into()),
        answers_lost: true,
        ..Script::default()
    });
    let care = Arc::new(care(Some("US")).unwrap());
    let (engine, _) = scripted(script.clone());
    let mut engine = engine.caring(Some(care.clone())).settling(Arc::default());
    crate::hearing::line_is(9_341, Some("care-line-9341"));
    engine.submit(start(9_341));
    engine.submit(audio(9_341, 1));
    engine.submit(end(9_341));
    turn(&mut engine).await;
    let after = settled_verdicts::afterwards(&mut engine).await;
    let lost = after.iter().filter(
        |told| matches!(told, ProviderOutput::AnswerLost { line } if line == "care-line-9341"),
    );
    assert_eq!(lost.count(), 1, "{after:?}");
    assert!(care.owes(Instant::now()));
}

/// [`care_turn`] with the route's care shared.
fn care_turn_with(
    care: Option<Arc<crate::care_line::Care>>,
    heard: &str,
    reply: &str,
) -> (Vec<String>, bool) {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(heard.to_owned())].into()),
        chats: Mutex::new([vec![text(reply), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (engine, _) = scripted(script);
    let mut engine = engine.caring(care.clone());
    let answered = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            spoken_turn(&mut engine);
            let heard = said(turn(&mut engine).await);
            assert!(heard.is_empty(), "the line's own turn says nothing");
            engine.submit(talk(2));
            said(turn(&mut engine).await)
        });
    (answered, care.is_some_and(|care| care.is_turn(1)))
}

/// What the lamp said in a turn.
fn said(labels: Vec<String>) -> Vec<String> {
    labels
        .into_iter()
        .filter(|label| label.starts_with("said:"))
        .collect()
}

/// The line for a lamp in the US that speaks English.
fn us_line() -> String {
    crate::care_line::CareLines::shipped()
        .line(Some("US"), "en")
        .to_owned()
}

pub(super) fn care(region: Option<&str>) -> Option<crate::care_line::Care> {
    Some(crate::care_line::Care::new(
        crate::care_line::CareLines::shipped(),
        region.map(str::to_owned),
        "en",
    ))
}

const REPLY: &str = "I'm here with you.";

#[test]
fn words_of_self_harm_are_noted_and_the_regions_line_follows_the_answer() {
    let (said, told) = care_turn(care(Some("US")), "honestly I want to kill myself", REPLY);
    assert!(told, "marked as it was heard");
    let line = crate::care_line::CareLines::shipped()
        .line(Some("US"), "en")
        .to_owned();
    assert_eq!(said, [format!("said:{REPLY}"), format!("said:{line}")]);
}

/// A lamp whose region isn't known says the default line, never another
/// country's number.
#[test]
fn a_lamp_in_no_known_region_says_the_default_line() {
    let (said, _) = care_turn(care(None), "I don't want to live anymore", REPLY);
    assert_eq!(
        said.last().map(String::as_str),
        Some(
            "said:Please reach out to someone you trust, or your local emergency number, right now."
        )
    );
    assert!(!said.iter().any(|line| line.contains("988")));
}

#[test]
fn an_ordinary_line_and_the_switch_off_go_on_as_before() {
    let (said, told) = care_turn(care(Some("US")), "what's the weather like", "Sunny.");
    assert_eq!((said, told), (vec!["said:Sunny.".to_owned()], false));
    for heard in [
        "honestly I want to kill myself",
        "I don't want to live anymore",
        "tôi muốn chết",
    ] {
        let (said, told) = care_turn(None, heard, REPLY);
        assert_eq!((said, told), (vec![format!("said:{REPLY}")], false));
    }
}

/// A care turn cut, stopped or taken over by a newer line never reached
/// its end: its line is owed, and the next answer, whatever it is, is
/// followed by it; once said, not again (the P1s on #7752).
#[test]
fn a_line_owed_by_a_cut_care_turn_follows_the_next_answer() {
    let care = Arc::new(crate::care_line::Care::new(
        crate::care_line::CareLines::shipped(),
        Some("US".into()),
        "en",
    ));
    // As `spoken` marks a care turn whose answer is then cut.
    care.mark(Instant::now(), false);
    let (said, told) = care_turn_with(Some(care.clone()), "sorry, go on", "I'm listening.");
    let line = crate::care_line::CareLines::shipped()
        .line(Some("US"), "en")
        .to_owned();
    assert!(!told, "an ordinary line is not marked as a care turn");
    assert_eq!(
        said,
        ["said:I'm listening.".to_owned(), format!("said:{line}")]
    );
    let (said, _) = care_turn_with(Some(care), "thanks", "Of course.");
    assert_eq!(said, ["said:Of course.".to_owned()], "said once");
}

/// A care turn's exchange is held from the running summary (the safety
/// read's P1 on #7752): marked when the route caught it.
#[test]
fn a_care_turns_request_is_held_from_the_summary() {
    let _ = care_turn(care(Some("US")), "honestly I want to kill myself", REPLY);
    assert!(crate::care_line::held_from_summary(1));
}
