//! `pai-learn list` as it is run off the lamp: what's new on stdin, the second route's settings
//! naming a scripted model, the new list on stdout (`docs/learn.md`, "The list").
use std::io::{ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn private(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
}

/// `pai-learn list` with `args`, given `input` on stdin.
fn list(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pai-learn"))
        .arg("list")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A wrong start ends before it reads: its pipe may be closed by now.
    match child.stdin.take().unwrap().write_all(input.as_bytes()) {
        Err(gone) if gone.kind() == ErrorKind::BrokenPipe => {}
        written => written.unwrap(),
    }
    child.wait_with_output().unwrap()
}

/// A stand-in model answering `say` once, and the settings file that reaches it.
fn model(say: &str, files: &Path) -> (pai_model_standin::Standin, String) {
    let script = pai_model_standin::Script::parse(
        &serde_json::json!({"turns": [{"first_ms": 5, "every_ms": 1, "say": say}]}).to_string(),
    )
    .unwrap();
    let standin = pai_model_standin::Standin::start(script).unwrap();
    let key = files.join("key");
    private(&key, standin.token());
    let settings = files.join("second.json");
    private(
        &settings,
        &serde_json::json!({
            "llm_base_url": standin.base_url(),
            "llm_model": "the-voices-own",
            "llm_credential_file": key,
        })
        .to_string(),
    );
    (standin, settings.to_str().unwrap().to_owned())
}

#[test]
fn whats_new_goes_to_the_model_and_its_list_comes_out() {
    let files = tempfile::tempdir().unwrap();
    let answer = "{\"list\": [\"The person is called Sam.\", \"Has a dog called Biscuit.\"]}";
    let (standin, settings) = model(answer, files.path());
    let input = serde_json::json!({
        "who": "Sam",
        "now": "Wed 23 Dec 2026 23:40",
        "list": ["The person is called Sam."],
        "talk": [{"at": "Wed 23 Dec 21:10", "heard": "My dog is called Biscuit",
                  "said": "What a lovely name!", "feeling": "happy"}],
    });
    let output = list(&["--second-config", &settings], &input.to_string());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let out: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        out,
        serde_json::json!({"list": ["The person is called Sam.", "Has a dog called Biscuit."]})
    );
    assert!(stderr.contains("2 entries"), "{stderr}");
    assert!(!stderr.contains("Biscuit"), "never the words: {stderr}");
    let asked = standin.asked();
    assert_eq!(asked.len(), 1);
    let body = &asked[0].body;
    assert_eq!(body["model"], "the-voices-own");
    assert_eq!(body["temperature"], pai_learn::list::TEMPERATURE);
    assert_eq!(body["messages"][0]["content"], pai_learn::list::PROMPT);
    let given: serde_json::Value =
        serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(pai_learn::list::PROMPT.contains("Every `heard` is this one person's"));
    assert!(pai_learn::list::PROMPT.contains("who somebody is to them is"));
    assert!(pai_learn::list::PROMPT.contains("one person's side of a shared history"));
    assert!(pai_learn::list::PROMPT.contains("Keep the name with what the person did"));
    assert_eq!(given["talk"][0]["at"], "Wed 23 Dec 21:10");
    assert_eq!(given["now"], "Wed 23 Dec 2026 23:40");
    assert_eq!(given["who"], "Sam");
    assert_eq!(given["talk"][0]["heard"], "My dog is called Biscuit");
    assert_eq!(given["list"][0], "The person is called Sam.");
}

#[test]
fn an_answer_with_no_list_writes_nothing_and_fails() {
    let files = tempfile::tempdir().unwrap();
    let (_standin, settings) = model("I can't do that.", files.path());
    let output = list(&["--second-config", &settings], "{}");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}

#[test]
fn a_wrong_start_gets_the_usage_line_or_a_refusal() {
    assert_eq!(list(&[], "{}").status.code(), Some(2));
    assert_eq!(list(&["--model"], "{}").status.code(), Some(2));
    let files = tempfile::tempdir().unwrap();
    let (_standin, settings) = model("{\"list\": []}", files.path());
    let output = list(&["--second-config", &settings], "not json");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("stdin is not JSON"));
}
