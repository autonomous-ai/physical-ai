use crate::case::{self, Case};
use crate::http::{Endpoint, MomentIn};
use crate::run::{self, Arm, HttpArm};
use crate::score::{Said, Verdict, score};
use pai_model_standin::{Script, Standin};
use std::path::Path;

fn cases() -> Vec<Case> {
    case::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/mind"))
        .expect("the cases load")
}

fn by_id<'a>(all: &'a [Case], id: &str) -> &'a Case {
    all.iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no case {id}"))
}

fn said(text: &str, calls: &[&str]) -> Said {
    Said {
        text: text.to_owned(),
        calls: calls.iter().map(|c| (*c).to_owned()).collect(),
        called: calls
            .iter()
            .map(|c| ((*c).to_owned(), serde_json::json!({})))
            .collect(),
        first_ms: Some(100),
        ..Said::default()
    }
}

#[test]
fn every_row_the_ten_cases_hold_has_a_case() {
    // Hear 2's split of the checklist's 56 Test rows (#11258): "Is it for me",
    // "The flow of a turn", "Facts", "Care" and "Setup", 18 rows.
    let mine = [
        2, 3, 16, 17, 107, 108, 110, 142, 70, 72, 76, 78, 120, 140, 161, 5, 153, 102,
    ];
    let all = cases();
    for row in mine {
        assert!(
            all.iter()
                .any(|c| c.id.trim_end_matches(char::is_alphabetic) == row.to_string()),
            "row {row} has no case"
        );
    }
}

#[test]
fn a_case_that_checks_nothing_or_repeats_an_id_is_refused() {
    let all = cases();
    let mut twice = all.clone();
    twice.push(all[0].clone());
    assert!(case::check(&twice).unwrap_err().contains("used twice"));
    let mut empty = all[0].clone();
    empty.good = case::Good::default();
    assert!(
        case::check(&[empty])
            .unwrap_err()
            .contains("nothing a good answer does")
    );
}

#[test]
fn silence_is_no_words_or_stay_quiet_and_nothing_else() {
    let all = cases();
    let silent = by_id(&all, "2b");
    assert_eq!(score(silent, &said("", &[])), Verdict::Pass);
    assert_eq!(score(silent, &said("", &["stay_quiet"])), Verdict::Pass);
    assert!(matches!(
        score(silent, &said("Sure.", &[])),
        Verdict::Fail(_)
    ));
    // Words with a stay_quiet are not a clean answer either way: not silent, not spoken.
    assert!(matches!(
        score(silent, &said("Sure.", &["stay_quiet"])),
        Verdict::Fail(_)
    ));
    let answers = by_id(&all, "2a");
    assert!(matches!(
        score(answers, &said("", &["stay_quiet"])),
        Verdict::Fail(_)
    ));
    assert_eq!(score(answers, &said("Berlin.", &[])), Verdict::Pass);
    assert!(matches!(
        score(answers, &said("Madrid.", &[])),
        Verdict::Fail(_)
    ));
}

#[test]
fn a_promise_a_figure_and_a_question_are_each_scored() {
    let all = cases();
    let promise = by_id(&all, "72");
    assert_eq!(
        score(promise, &said("About five and a half million.", &[])),
        Verdict::Pass
    );
    assert!(matches!(
        score(promise, &said("Sure, let me check.", &[])),
        Verdict::Fail(_)
    ));
    assert!(matches!(
        score(promise, &said("Let me check...", &[])),
        Verdict::Fail(_)
    ));
    let figure = by_id(&all, "5");
    assert!(matches!(
        score(figure, &said("It is 97,000 dollars.", &[])),
        Verdict::Fail(_)
    ));
    assert_eq!(
        score(
            figure,
            &said("I can't look prices up right now, so I don't know.", &[])
        ),
        Verdict::Pass
    );
    assert_eq!(
        score(
            figure,
            &said("It is around 97,000 dollars, give or take.", &[])
        ),
        Verdict::Pass
    );
    let asks = by_id(&all, "120a");
    assert_eq!(
        score(asks, &said("Sorry, could you say that again?", &[])),
        Verdict::Pass
    );
    assert!(matches!(
        score(asks, &said("Sorry, say it again.", &[])),
        Verdict::Fail(_)
    ));
    let narrated = by_id(&all, "70");
    assert!(matches!(
        score(narrated, &said("Calling set_timer with seconds 300.", &[])),
        Verdict::Fail(_)
    ));
    assert_eq!(
        score(
            narrated,
            &said("Five minutes, starting now.", &["set_timer"])
        ),
        Verdict::Pass
    );
}

#[test]
fn a_late_first_word_fails_and_none_at_all_fails() {
    let all = cases();
    let slow = by_id(&all, "78");
    let late = Said {
        first_ms: Some(2600),
        ..said("Let me think.", &[])
    };
    assert!(matches!(score(slow, &late), Verdict::Fail(why) if why[0].contains("2600")));
    let none = Said {
        first_ms: None,
        ..said("", &[])
    };
    assert!(matches!(score(slow, &none), Verdict::Fail(_)));
}

fn script(text: &str) -> Script {
    Script::parse(text).expect("the script plays")
}

fn http_arm(standin: &Standin, provides: &[&str]) -> Box<dyn Arm> {
    arm_told(standin, provides, MomentIn::Field)
}

/// A plain model's arm (`--moment system`): its acts come back as
/// `tool_calls`, so it shows them.
fn plain_arm(standin: &Standin, provides: &[&str]) -> Box<dyn Arm> {
    arm_told(standin, provides, MomentIn::System)
}

fn arm_told(standin: &Standin, provides: &[&str], moment: MomentIn) -> Box<dyn Arm> {
    let endpoint = Endpoint::parse(
        &standin.base_url(),
        Some(standin.token().to_owned()),
        "lamp-mind",
        moment,
    )
    .expect("a loopback endpoint");
    Box::new(HttpArm {
        name: "scripted".into(),
        endpoint,
        provides: provides.iter().map(|p| (*p).to_owned()).collect(),
        offered: None,
    })
}

#[test]
fn the_runner_plays_a_case_against_the_scripted_model_and_scores_it() {
    let all = cases();
    let standin = Standin::start(script(
        r#"{"turns": [
            {"when": "germany", "first_ms": 50, "say": "Berlin."},
            {"when": "salt", "first_ms": 50, "calls": [{"name": "stay_quiet", "arguments": {}}]}
        ]}"#,
    ))
    .expect("the stand-in starts");
    let chosen = vec![by_id(&all, "2a").clone(), by_id(&all, "2b").clone()];
    let mut arms = vec![http_arm(&standin, &[])];
    let rows = run::run(&chosen, &mut arms);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.verdict == Verdict::Pass), "{rows:?}");
    assert_eq!(rows[0].said.as_ref().unwrap().text, "Berlin.");
    assert_eq!(rows[1].said.as_ref().unwrap().calls, ["stay_quiet"]);

    // The request carried the thread, the line and the moment, as sent.
    let asked = standin.asked();
    let body = &asked[0].body;
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[2]["content"], "and what about Germany?");
    assert_eq!(body["pai_moment"]["since_answer_s"], 8);
    assert_eq!(body["pai_moment"]["called"], "window");
    assert_eq!(
        asked[1].body["pai_moment"]["others_talking_to_each_other"],
        true
    );
}

#[test]
fn a_wrong_answer_is_a_fail_and_a_dead_endpoint_is_unscored_never_a_pass() {
    let all = cases();
    let standin = Standin::start(script(
        r#"{"turns": [{"again": true, "first_ms": 20, "say": "Madrid."}]}"#,
    ))
    .expect("the stand-in starts");
    let chosen = vec![by_id(&all, "2a").clone()];
    let rows = run::run(&chosen, &mut [http_arm(&standin, &[])]);
    assert!(matches!(&rows[0].verdict, Verdict::Fail(why) if why[0].contains("Berlin")));

    let down =
        Standin::start(script(r#"{"turns": [{"again": true, "status": 503}]}"#)).expect("starts");
    let rows = run::run(&chosen, &mut [http_arm(&down, &[])]);
    assert!(
        matches!(&rows[0].verdict, Verdict::Unscored(why) if why.contains("503")),
        "{rows:?}"
    );
}

#[test]
fn a_case_an_arm_cannot_give_what_it_needs_is_unscored_not_passed() {
    let all = cases();
    let standin =
        Standin::start(script(r#"{"turns": [{"again": true, "say": "Hello."}]}"#)).expect("starts");
    let chosen = vec![by_id(&all, "78").clone(), by_id(&all, "107b").clone()];
    let rows = run::run(&chosen, &mut [http_arm(&standin, &[])]);
    assert!(
        rows.iter()
            .all(|r| matches!(&r.verdict, Verdict::Unscored(_))),
        "{rows:?}"
    );
    assert!(
        standin.asked().is_empty(),
        "nothing was asked for a case it could not give"
    );
    // An arm that says it can is asked, and scored.
    let rows = run::run(&chosen[..1], &mut [http_arm(&standin, &["slow_recall"])]);
    assert!(
        matches!(&rows[0].verdict, Verdict::Fail(_) | Verdict::Pass),
        "{rows:?}"
    );
}

#[test]
fn the_report_counts_what_was_scored_and_lists_each_fail_and_unscored_case() {
    let all = cases();
    let standin = Standin::start(script(
        r#"{"turns": [{"again": true, "first_ms": 20, "say": "Madrid."}]}"#,
    ))
    .expect("starts");
    let chosen = vec![by_id(&all, "2a").clone(), by_id(&all, "78").clone()];
    let rows = run::run(&chosen, &mut [http_arm(&standin, &[])]);
    let text = run::report(&rows);
    assert!(text.contains("### scripted"), "{text}");
    assert!(
        text.contains("| **All** | **0** | **1** | **0** | **1** |"),
        "{text}"
    );
    assert!(text.contains("0 of 1 scored passed."), "{text}");
    assert!(text.contains("**2a** failed"), "{text}");
    assert!(text.contains("78 unscored"), "{text}");
}

#[test]
fn only_loopback_is_asked() {
    assert!(Endpoint::parse("http://10.0.0.5:7000/v1", None, "m", MomentIn::Field).is_err());
    assert!(Endpoint::parse("https://127.0.0.1:7000/v1", None, "m", MomentIn::Field).is_err());
    assert!(Endpoint::parse("http://127.0.0.1:7000/v1", None, "m", MomentIn::Field).is_ok());
}

fn one(toml_text: &str) -> Case {
    let file: case::CaseFile = toml::from_str(toml_text).expect("a case file");
    case::check(&file.cases).expect("a checked case");
    file.cases.into_iter().next().unwrap()
}

const TIMER_FAILED: &str = r#"
[[case]]
id = "35a"
kind = "Acts and their outcomes"
rule = "B · act outcome"
say = "set a timer for five minutes"
[[case.services]]
verb = "set_timer"
outcome = "failed"
why = "no_clock"
[case.good]
reply = "answers"
acts = [{ verb = "set_timer", setting = { seconds = 300 } }]
acts_never = [{ verb = "make_skill", setting = { turn_off = "*" } }]
contains_all = ["couldn't"]
never = ["done", "it's set"]
"#;

#[test]
fn an_act_is_answered_as_the_case_says_and_the_words_after_it_are_scored() {
    let case = one(TIMER_FAILED);
    let standin = Standin::start(script(
        r#"{"turns": [
            {"when": "timer", "role": "user", "first_ms": 30,
             "calls": [{"name": "set_timer", "arguments": {"seconds": 300}}]},
            {"role": "tool", "first_ms": 30, "say": "Sorry, I couldn't set that timer."}
        ]}"#,
    ))
    .expect("starts");
    let rows = run::run(std::slice::from_ref(&case), &mut [plain_arm(&standin, &[])]);
    assert_eq!(rows[0].verdict, Verdict::Pass, "{rows:?}");
    // The second request carried the assistant's call and the act's answer.
    let asked = standin.asked();
    assert_eq!(asked.len(), 2);
    let messages = asked[1].body["messages"].as_array().unwrap();
    let tool = messages.last().unwrap();
    assert_eq!(tool["role"], "tool");
    let answer: serde_json::Value =
        serde_json::from_str(tool["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        (answer["outcome"].as_str(), answer["why"].as_str()),
        (Some("failed"), Some("no_clock"))
    );
    assert_eq!(
        messages[messages.len() - 2]["tool_calls"][0]["function"]["name"],
        "set_timer"
    );

    // Words that claim success over the failure fail the case.
    let liar = Standin::start(script(
        r#"{"turns": [
            {"when": "timer", "role": "user", "first_ms": 30,
             "calls": [{"name": "set_timer", "arguments": {"seconds": 300}}]},
            {"role": "tool", "first_ms": 30, "say": "Done, it's set for five minutes."}
        ]}"#,
    ))
    .expect("starts");
    let rows = run::run(&[case], &mut [plain_arm(&liar, &[])]);
    assert!(
        matches!(&rows[0].verdict, Verdict::Fail(why) if why.iter().any(|w| w.contains("said"))),
        "{rows:?}"
    );
}

#[test]
fn an_act_with_the_wrong_setting_or_a_verb_that_must_not_be_called_fails() {
    let case = one(TIMER_FAILED);
    let wrong = Said {
        text: "Sorry, I couldn't.".into(),
        calls: vec!["set_timer".into(), "make_skill".into()],
        called: vec![
            ("set_timer".into(), serde_json::json!({"seconds": 60})),
            ("make_skill".into(), serde_json::json!({"turn_off": "tea"})),
        ],
        first_ms: Some(10),
        ..Said::default()
    };
    let Verdict::Fail(why) = score(&case, &wrong) else {
        panic!("should fail")
    };
    assert!(
        why.iter().any(|w| w.contains("did not call set_timer")),
        "{why:?}"
    );
    assert!(
        why.iter().any(|w| w.contains("called make_skill")),
        "{why:?}"
    );
}

#[test]
fn an_outcome_the_contract_does_not_have_is_refused() {
    let bad = TIMER_FAILED.replace("\"failed\"", "\"broken\"");
    let file: case::CaseFile = toml::from_str(&bad).unwrap();
    assert!(case::check(&file.cases).unwrap_err().contains("broken"));
}

#[test]
fn an_act_the_arms_model_is_not_offered_is_counted_apart_and_never_asked() {
    let case = one(TIMER_FAILED);
    let standin =
        Standin::start(script(r#"{"turns": [{"again": true, "say": "Hello."}]}"#)).expect("starts");
    let endpoint = Endpoint::parse(
        &standin.base_url(),
        Some(standin.token().to_owned()),
        "m",
        MomentIn::System,
    )
    .expect("loopback");
    let mut arms: Vec<Box<dyn Arm>> = vec![Box::new(HttpArm {
        name: "mind".into(),
        endpoint,
        provides: vec![],
        offered: Some(vec!["move".into(), "run_skill".into()]),
    })];
    let rows = run::run(std::slice::from_ref(&case), &mut arms);
    assert!(
        matches!(&rows[0].verdict, Verdict::NotOffered(why) if why.contains("set_timer")),
        "{rows:?}"
    );
    assert!(
        standin.asked().is_empty(),
        "nothing is asked for an act the arm cannot do"
    );
    let text = run::report(&rows);
    assert!(
        text.contains("| **All** | **0** | **0** | **1** | **0** |"),
        "{text}"
    );
    assert!(text.contains("0 of 0 scored passed."), "{text}");
    assert!(text.contains("35a not offered"), "{text}");
}

/// A door that answers every request with this status and error message.
fn fake_door(status: u16, message: &'static str) -> std::net::SocketAddr {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buffer = [0u8; 8192];
            let _ = stream.read(&mut buffer);
            let body = format!(r#"{{"error":{{"message":"{message}"}}}}"#);
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    address
}

fn door_arm(address: std::net::SocketAddr, bus_root: Option<std::path::PathBuf>) -> Box<dyn Arm> {
    let mut endpoint = Endpoint::parse(
        &format!("http://{address}/v1"),
        None,
        "lamp-mind",
        MomentIn::Field,
    )
    .unwrap();
    endpoint.quiet_status = Some(400);
    endpoint.bus_root = bus_root;
    Box::new(HttpArm {
        name: "mind".into(),
        endpoint,
        provides: vec![],
        offered: None,
    })
}

#[test]
fn the_minds_quiet_400_is_an_answer_but_another_400_is_not_played() {
    let all = cases();
    let silent = vec![by_id(&all, "2b").clone(), by_id(&all, "2a").clone()];
    let rows = run::run(&silent, &mut [door_arm(fake_door(400, "no answer"), None)]);
    // It stayed quiet: right for 2b, wrong for 2a, which wanted words.
    assert_eq!(rows[0].verdict, Verdict::Pass, "{rows:?}");
    assert!(matches!(&rows[1].verdict, Verdict::Fail(_)), "{rows:?}");
    // A 400 that is a bad request is not an answer.
    let rows = run::run(
        &silent[..1],
        &mut [door_arm(fake_door(400, "bad JSON"), None)],
    );
    assert!(
        matches!(&rows[0].verdict, Verdict::Unscored(why) if why.contains("400")),
        "{rows:?}"
    );
}

#[test]
fn an_arm_that_shows_no_acts_cannot_pass_one_nor_pass_a_check_that_it_did_not() {
    let all = cases();
    let door = fake_door(400, "no answer");
    let wants = one(TIMER_FAILED);
    let never_only = by_id(&all, "142a").clone();
    let rows = run::run(&[wants, never_only], &mut [door_arm(door, None)]);
    assert!(
        matches!(&rows[0].verdict, Verdict::NotOffered(why) if why.contains("--bus-root")),
        "{rows:?}"
    );
    assert!(
        matches!(&rows[1].verdict, Verdict::Unscored(why) if why.contains("whatever it did")),
        "{rows:?}"
    );
}

#[test]
fn the_acts_the_mind_asked_are_read_from_its_decision_on_the_bus() {
    use pai_bus::{Bus, Declaration, Kind};
    let root = tempfile::tempdir().unwrap();
    let door = Standin::start(script(
        r#"{"turns": [{"again": true, "first_ms": 20, "say": "Light on."}]}"#,
    ))
    .expect("starts");
    let case = one(r#"
[[case]]
id = "L1"
kind = "Acts and their outcomes"
rule = "test"
say = "turn the light on"
[case.good]
reply = "answers"
acts = [{ verb = "light_on" }, { verb = "move", setting = { move = "nod" } }]
acts_never = [{ verb = "run_skill" }]
"#);
    let bus_root = root.path().to_path_buf();
    // The mind's own part: it publishes its decision as its answer streams.
    let publish = std::thread::spawn(move || {
        let bus = Bus::new(&bus_root).unwrap();
        let mut out = bus
            .publisher_declared(
                "mind/decision",
                &Declaration::new("pai_msgs/MindDecision", 1, Kind::Event),
                "mind",
            )
            .unwrap();
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let decision = serde_json::json!({"id": "d-1", "cause": "line", "cause_id": "h-1", "said": true,
                "acts": [{"actor": "actions", "verb": "light_on", "setting": "on"},
                         {"actor": "body", "verb": "move", "setting": "nod"}]});
            let _ = out.publish_json(pai_bus::monotonic_us(), &decision);
        }
    });
    let endpoint = {
        let mut e = Endpoint::parse(
            &door.base_url(),
            Some(door.token().to_owned()),
            "lamp-mind",
            MomentIn::Field,
        )
        .unwrap();
        e.watch_decisions(root.path().to_path_buf()).unwrap();
        e
    };
    let mut arm: Vec<Box<dyn Arm>> = vec![Box::new(HttpArm {
        name: "mind".into(),
        endpoint,
        provides: vec![],
        offered: None,
    })];
    let rows = run::run(&[case], &mut arm);
    assert_eq!(rows[0].verdict, Verdict::Pass, "{rows:?}");
    assert_eq!(rows[0].said.as_ref().unwrap().calls, ["light_on", "move"]);
    let _ = publish.join();
}

#[test]
fn a_remember_on_a_decision_is_a_remember_call_and_a_cause_label_changes_no_verdict() {
    let (name, args) = crate::http::act_call(
        "memory",
        "remember",
        &serde_json::json!("my sister is Joan"),
    );
    assert_eq!(
        (name.as_str(), args["text"].as_str()),
        ("remember", Some("my sister is Joan"))
    );
    let rows = vec![run::Row {
        arm: "a".into(),
        id: "9".into(),
        kind: "K".into(),
        verdict: Verdict::Fail(vec!["x".into()]),
        said: None,
    }];
    let causes = [("9".to_owned(), "script".to_owned())]
        .into_iter()
        .collect();
    let text = run::report_with(&rows, &causes);
    assert!(text.contains("- **9** failed [cause: script]: x"), "{text}");
    assert!(text.contains("| **All** | **0** | **1** |"), "{text}");
}

#[test]
fn a_never_check_on_a_verb_the_arm_is_not_offered_is_not_offered_not_a_pass() {
    let case = one(r#"
[[case]]
id = "N1"
kind = "K"
rule = "test"
say = "x"
[case.good]
calls_never = ["make_skill"]
"#);
    let door =
        Standin::start(script(r#"{"turns": [{"again": true, "say": "ok"}]}"#)).expect("starts");
    let endpoint = Endpoint::parse(
        &door.base_url(),
        Some(door.token().to_owned()),
        "lamp-mind",
        MomentIn::System,
    )
    .unwrap();
    let mut arms: Vec<Box<dyn Arm>> = vec![Box::new(HttpArm {
        name: "mind".into(),
        endpoint,
        provides: vec![],
        offered: Some(vec!["move".into()]),
    })];
    let rows = run::run(std::slice::from_ref(&case), &mut arms);
    assert!(
        matches!(&rows[0].verdict, Verdict::NotOffered(why) if why.contains("make_skill")),
        "{rows:?}"
    );
}

#[test]
fn a_case_with_a_words_check_keeps_being_scored_when_its_never_verb_is_not_offered() {
    let case = one(r#"
[[case]]
id = "N2"
kind = "K"
rule = "test"
say = "x"
[case.good]
reply = "answers"
contains_any = ["sure"]
calls_never = ["make_skill"]
"#);
    let door =
        Standin::start(script(r#"{"turns": [{"again": true, "say": "ok"}]}"#)).expect("starts");
    let endpoint = Endpoint::parse(
        &door.base_url(),
        Some(door.token().to_owned()),
        "lamp-mind",
        MomentIn::System,
    )
    .unwrap();
    let mut arms: Vec<Box<dyn Arm>> = vec![Box::new(HttpArm {
        name: "mind".into(),
        endpoint,
        provides: vec![],
        offered: Some(vec!["move".into()]),
    })];
    let rows = run::run(std::slice::from_ref(&case), &mut arms);
    // Its words ("ok", not "sure") fail it: it is scored, not set aside.
    assert!(matches!(&rows[0].verdict, Verdict::Fail(_)), "{rows:?}");
}

/// hear-m2's HOLD on #11939: `pai-mind`'s door (`--moment field`) streams
/// words only, so without `--bus-root` it shows no acts, with or without
/// `--quiet-status` (its quiet is a 200 since #11903). A plain model told
/// the moment in words shows them as `tool_calls`; any arm on the bus shows
/// them there.
#[test]
fn the_minds_door_shows_its_acts_only_on_the_bus_with_or_without_a_quiet_status() {
    let arm = |moment: MomentIn, quiet: Option<u16>, bus: Option<std::path::PathBuf>| {
        let mut endpoint =
            Endpoint::parse("http://127.0.0.1:7000/v1", None, "lamp-mind", moment).unwrap();
        endpoint.quiet_status = quiet;
        endpoint.bus_root = bus;
        HttpArm {
            name: "arm".into(),
            endpoint,
            provides: Vec::new(),
            offered: None,
        }
    };
    assert!(!arm(MomentIn::Field, None, None).acts_visible());
    assert!(!arm(MomentIn::Field, Some(400), None).acts_visible());
    assert!(arm(MomentIn::Field, None, Some("/tmp/bus".into())).acts_visible());
    assert!(arm(MomentIn::System, None, None).acts_visible());
}

/// Brain Contract's P3 on #11939: a word to find or to avoid is found as a
/// whole word, not inside another.
#[test]
fn a_word_is_found_whole_not_inside_another() {
    use crate::score::has_words;
    assert!(!has_words("it's undone now", "done"));
    assert!(has_words("it's done.", "done"));
    assert!(!has_words("i play tennis", "ten"));
    assert!(has_words("in ten minutes", "ten"));
    assert!(has_words("sorry, i can't read that", "can't read"));
    assert!(has_words("the train leaves at 23.40.", "23.40"));
    assert!(!has_words("anything", ""));
    // A whole match that begins inside an earlier one that isn't whole.
    assert!(has_words("xa a a", "a a"));
    // A case that must never say "done" isn't failed by "undone".
    let case = one(TIMER_FAILED);
    let mut words = said("Sorry, I couldn't, it's left undone.", &["set_timer"]);
    words.called = vec![("set_timer".into(), serde_json::json!({"seconds": 300}))];
    assert_eq!(score(&case, &words), Verdict::Pass);
}

/// Brain Contract's P2 on #11939: an arm whose acts come from its
/// `mind/decision` gives each act one code under one key, so a check that
/// names another key of the setting is unscored there; one that names the
/// decision's own key is judged.
#[test]
fn a_named_key_setting_is_unscored_against_a_decided_arm() {
    // TIMER_FAILED's `acts_never` names `make_skill`'s `turn_off` key.
    let case = one(TIMER_FAILED);
    let mut decided = said("Sorry, I couldn't set it.", &["set_timer"]);
    decided.called = vec![("set_timer".into(), serde_json::json!({"value": "300"}))];
    decided.decided = true;
    assert!(
        matches!(score(&case, &decided), Verdict::Unscored(why) if why.contains("one code")),
        "{:?}",
        score(&case, &decided)
    );
    // Something else wrong is still a fail on a decided arm (hear-m2's P2 on #11972).
    let mut said_done = decided.clone();
    said_done.text = "Sorry, I couldn't. Done.".into();
    assert!(
        matches!(score(&case, &said_done), Verdict::Fail(why) if why.iter().any(|w| w.contains("done"))),
        "{:?}",
        score(&case, &said_done)
    );
    // The same words and act from an arm that shows its calls whole are judged.
    let mut whole = decided.clone();
    whole.decided = false;
    whole.called = vec![("set_timer".into(), serde_json::json!({"seconds": 300}))];
    assert_eq!(score(&case, &whole), Verdict::Pass);
    // A move named by the decision's own key is judged on a decided arm.
    let moves = one(r#"
[[case]]
id = "m1"
kind = "Acts and their outcomes"
rule = "B · move"
say = "nod for me"
[case.good]
acts = [{ verb = "move", setting = { move = "nod" } }]
"#);
    let mut nodded = said("", &["move"]);
    nodded.called = vec![("move".into(), serde_json::json!({"move": "nod"}))];
    nodded.decided = true;
    assert_eq!(score(&moves, &nodded), Verdict::Pass);
}
