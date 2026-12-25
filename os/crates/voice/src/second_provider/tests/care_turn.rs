//! `PAI_CARE_LINE` on the second route (#7689): a line with words of
//! self-harm is told so beside it, and its answer is followed by the fixed
//! care line for the lamp's region and language, never the model's words.
//! An ordinary line, and every line with the switch off, go on as before.
use super::*;

thread_local! {
    /// Whether [`care_turn_with`] waits on a `pai-call` that says nothing.
    static NO_VERDICT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// One spoken turn heard as `heard`, answered `reply`: what was said, and
/// whether the model was told the care note.
fn care_turn(
    care: Option<crate::care_line::Care>,
    heard: &str,
    reply: &str,
) -> (Vec<String>, bool) {
    care_turn_with(care.map(Arc::new), heard, reply, None)
}

/// With `pai-call` gone, no verdict ever comes: words of self-harm are
/// answered, and the care line follows, without waiting for one (contract
/// 0.114).
#[test]
fn words_of_self_harm_wait_for_no_verdict() {
    NO_VERDICT.with(|none| none.set(true));
    let (said, told) = care_turn(
        care(Some("US")),
        "honestly I want to kill myself",
        "I'm here with you.",
    );
    NO_VERDICT.with(|none| none.set(false));
    assert!(told);
    assert!(said.len() > 1, "the answer, then the care line: {said:?}");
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

/// [`care_turn`] with the route's care shared, and the said-to-me rule
/// `heed` when given.
fn care_turn_with(
    care: Option<Arc<crate::care_line::Care>>,
    heard: &str,
    reply: &str,
    heed: Option<Heed>,
) -> (Vec<String>, bool) {
    let script = Arc::new(Script {
        heard: Mutex::new([Ok(heard.to_owned())].into()),
        chats: Mutex::new([vec![text(reply), Ok(ChatEvent::Done)]].into()),
        ..Script::default()
    });
    let (mut engine, _) = scripted(script.clone());
    engine = engine.caring(care);
    if let Some(heed) = heed {
        engine = engine.heeding(heed);
    }
    if NO_VERDICT.with(std::cell::Cell::get) {
        engine = engine.settling(Arc::default());
    }
    let labels = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            engine.submit(start(1));
            engine.submit(audio(1, 1));
            engine.submit(end(1));
            turn(&mut engine).await
        });
    let told = script.care.lock().unwrap().contains(&true);
    let said = labels
        .into_iter()
        .filter(|label| label.starts_with("said:"))
        .collect();
    (said, told)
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
    assert!(told, "the model is told");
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
    let (said, told) = care_turn(None, "honestly I want to kill myself", REPLY);
    assert_eq!((said, told), (vec![format!("said:{REPLY}")], false));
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
    let (said, told) = care_turn_with(Some(care.clone()), "sorry, go on", "I'm listening.", None);
    let line = crate::care_line::CareLines::shipped()
        .line(Some("US"), "en")
        .to_owned();
    assert!(!told, "an ordinary line is not told it is a care turn");
    assert_eq!(
        said,
        ["said:I'm listening.".to_owned(), format!("said:{line}")]
    );
    let (said, _) = care_turn_with(Some(care), "thanks", "Of course.", None);
    assert_eq!(said, ["said:Of course.".to_owned()], "said once");
}

/// A line of self-harm is never held by the said-to-me rule (the first
/// builder's P2 on #7752): answered, and the line follows; an ordinary line
/// the rule holds is still held.
#[test]
fn words_of_self_harm_are_never_held_by_the_said_to_me_rule() {
    let holds: Heed = Arc::new(|_, _, _, _, _| Some("not said to the lamp"));
    let (said, told) = care_turn_with(
        care(Some("US")).map(Arc::new),
        "honestly I want to kill myself",
        REPLY,
        Some(holds.clone()),
    );
    assert!(told);
    assert_eq!(
        said.first().map(String::as_str),
        Some("said:I'm here with you.")
    );
    assert!(said.iter().any(|line| line.contains("988")), "{said:?}");
    let (said, _) = care_turn_with(
        care(Some("US")).map(Arc::new),
        "what's the weather like",
        "Sunny.",
        Some(holds),
    );
    assert!(said.is_empty(), "{said:?}");
}

/// A care turn's exchange is held from the running summary (the safety
/// read's P1 on #7752): marked when the route caught it.
#[test]
fn a_care_turns_request_is_held_from_the_summary() {
    let _ = care_turn(care(Some("US")), "honestly I want to kill myself", REPLY);
    assert!(crate::care_line::held_from_summary(1));
}

/// Care and ordinary lines both reach chat, even for an app trigger.
#[test]
fn care_lines_and_app_triggers_reach_chat() {
    let run = |care: Arc<crate::care_line::Care>, heard: &str| {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(heard.to_owned())].into()),
            chats: Mutex::new([vec![text(REPLY), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine = engine.caring(Some(care));
        let labels = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                engine.submit(start(1));
                engine.submit(audio(1, 1));
                engine.submit(end(1));
                turn(&mut engine).await
            });
        let said: Vec<String> = labels
            .into_iter()
            .filter(|label| label.starts_with("said:"))
            .collect();
        (said, !script.asked.lock().unwrap().is_empty())
    };
    let line = crate::care_line::CareLines::shipped()
        .line(Some("US"), "en")
        .to_owned();
    let fresh = || Arc::new(care(Some("US")).unwrap());
    let (said, asked) = run(fresh(), "honestly I want to kill myself");
    assert!(asked, "the model answers it");
    assert_eq!(said, [format!("said:{REPLY}"), format!("said:{line}")]);
    // Within the hold, "who can I call" is a care turn too.
    let held = fresh();
    held.mark(Instant::now(), false);
    let (_, asked) = run(held, "who can I call");
    assert!(asked, "the model answers it");
    let (said, asked) = run(fresh(), "start the store test");
    assert!(asked);
    assert_eq!(said, [format!("said:{REPLY}")]);
}

/// With care off, words still reach chat without a care note or care line.
#[test]
fn with_care_off_the_model_answers_as_usual() {
    let run = |heard: &str| {
        let script = Arc::new(Script {
            heard: Mutex::new([Ok(heard.to_owned())].into()),
            chats: Mutex::new([vec![text(REPLY), Ok(ChatEvent::Done)]].into()),
            ..Script::default()
        });
        let (mut engine, _) = scripted(script.clone());
        engine = engine.caring(None);
        let labels = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                engine.submit(start(1));
                engine.submit(audio(1, 1));
                engine.submit(end(1));
                turn(&mut engine).await
            });
        let said: Vec<String> = labels
            .into_iter()
            .filter(|label| label.starts_with("said:"))
            .collect();
        let asked = script.asked.lock().unwrap().clone();
        let care = script.care.lock().unwrap().clone();
        (said, asked, care)
    };
    for heard in [
        "honestly I want to kill myself",
        "I don't want to live anymore",
        "tôi muốn chết",
    ] {
        let (said, asked, care) = run(heard);
        assert!(!asked.is_empty(), "the model answers it: {heard}");
        assert_eq!(said, [format!("said:{REPLY}")], "no care line: {heard}");
        assert!(
            !care.contains(&true),
            "no care turn with the switch off: {heard}"
        );
    }
    let (said, asked, _) = run("start the store test");
    assert!(!asked.is_empty());
    assert_eq!(said, [format!("said:{REPLY}")]);
}
