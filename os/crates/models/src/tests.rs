use super::*;
use serde_json::json;

#[test]
fn the_door_is_one_line_a_program_and_the_owners_line_wins() {
    let lines = parse(
        "# a comment\n\npai-thought qwen/qwen4-35b-a3b https://x.example/v1/  # the stream\npai-mind deepseek/flash\n",
    )
    .unwrap();
    assert_eq!(
        lines["pai-thought"].base.as_deref(),
        Some("https://x.example/v1")
    );
    assert_eq!(lines["pai-mind"].base, None);
    for bad in [
        "pai-thought",
        "pai-thought a b c",
        "thought m",
        "pai-thought m http://example.com/v1",
        "pai-thought a\npai-thought b",
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
    assert!(allowed_base("http://127.0.0.1:9/v1") && allowed_base("https://h/v1"));
    assert!(!allowed_base("http://example.com/v1") && !allowed_base("ftp://h"));
    // The robot's door has the stream's line: the relay's Qwen route, where the desk trials asked it.
    let robot = parse(ROBOT).unwrap();
    assert_eq!(robot["pai-thought"].model, "qwen/qwen4-35b-a3b");
    assert_eq!(
        robot["pai-thought"].base.as_deref(),
        Some("https://campaign-api.autonomous.ai/ai/v1/qwen/v1")
    );
    // The owner's file goes over the robot's line; one that isn't there leaves it.
    let dir = std::env::temp_dir().join(format!("pai-models-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let owner = dir.join("models");
    let first = answer("pai-thought", &owner).unwrap();
    assert_eq!(
        (first.model.as_deref(), first.from),
        (Some("qwen/qwen4-35b-a3b"), From::Robot)
    );
    assert_eq!(first.check(), Ok(()));
    std::fs::write(&owner, "pai-thought qwen/qwen4-9b https://y.example/v1\n").unwrap();
    let swapped = answer("pai-thought", &owner).unwrap();
    assert_eq!(
        (
            swapped.model.as_deref(),
            swapped.base.as_deref(),
            swapped.from
        ),
        (
            Some("qwen/qwen4-9b"),
            Some("https://y.example/v1"),
            From::Owner
        )
    );
    // A program with no line has no model, and that's no error.
    let none = answer("pai-other", &owner).unwrap();
    assert_eq!((none.model, none.from), (None, From::None));
    // An owner's broken file is said, not passed over for the robot's.
    std::fs::write(&owner, "pai-thought\n").unwrap();
    assert!(
        answer("pai-thought", &owner)
            .unwrap_err()
            .contains("line 1")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_program_is_answered_its_own_line_only() {
    assert_eq!(
        asked(
            Some("pai-thought.service"),
            &json!({"program": "pai-thought"})
        )
        .unwrap(),
        "pai-thought"
    );
    assert_eq!(
        asked(Some("pai-thought.service"), &json!({})).unwrap(),
        "pai-thought"
    );
    assert!(asked(Some("pai-thought.service"), &json!({"program": "pai-mind"})).is_err());
    // A host with no units: the program it names.
    assert_eq!(
        asked(None, &json!({"program": "pai-mind"})).unwrap(),
        "pai-mind"
    );
    assert!(asked(None, &json!({"program": "mind"})).is_err());
    assert!(asked(None, &json!({})).is_err());
}

#[test]
fn every_caller_is_a_program_the_door_answers() {
    for caller in CALLERS {
        let program = caller.unit.strip_suffix(".service").unwrap();
        assert!(is_program(program), "{program}");
    }
}
