use super::*;

/// One request to `standin`, as raw HTTP/1.1; the status and the body as
/// sent (a chunked body put back together, and whether it ended whole).
fn post(standin: &Standin, path: &str, token: Option<&str>, body: &Value) -> (u16, String, bool) {
    let body = body.to_string();
    let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    send(standin, &request)
}

fn send(standin: &Standin, request: &str) -> (u16, String, bool) {
    let mut stream = TcpStream::connect(standin.address()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status = head[9..12].parse().unwrap();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let (body, whole) = unchunk(&raw[split..]);
        (status, body, whole)
    } else {
        (
            status,
            String::from_utf8_lossy(&raw[split..]).to_string(),
            true,
        )
    }
}

/// A chunked body, and whether it had its closing chunk.
fn unchunk(mut rest: &[u8]) -> (String, bool) {
    let mut out = Vec::new();
    loop {
        let Some(end) = rest.windows(2).position(|w| w == b"\r\n") else {
            return (String::from_utf8_lossy(&out).to_string(), false);
        };
        let size = usize::from_str_radix(std::str::from_utf8(&rest[..end]).unwrap(), 16).unwrap();
        if size == 0 {
            return (String::from_utf8_lossy(&out).to_string(), true);
        }
        out.extend_from_slice(&rest[end + 2..end + 2 + size]);
        rest = &rest[end + 2 + size + 2..];
    }
}

/// The `data:` lines of an event stream.
fn events(body: &str) -> Vec<String> {
    body.split("\n\n")
        .filter_map(|event| event.strip_prefix("data: "))
        .map(str::to_owned)
        .collect()
}

fn user(text: &str, stream: bool) -> Value {
    json!({"model": "lamp-mind", "stream": stream, "messages": [{"role": "user", "content": text}]})
}

fn script(text: &str) -> Script {
    Script::parse(text).unwrap()
}

#[test]
fn a_streamed_turn_says_its_words_one_at_a_time_then_its_call_then_done() {
    let standin = Standin::start(script(
        r#"{"turns": [{"when": "timer", "first_ms": 150, "every_ms": 10,
            "say": "One minute.", "calls": [{"name": "set_timer", "arguments": {"seconds": 60}}]}]}"#,
    ))
    .unwrap();
    let asked_at = Instant::now();
    let (status, body, whole) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("Set a TIMER for a minute", true),
    );
    assert!(asked_at.elapsed() >= Duration::from_millis(150));
    assert_eq!((status, whole), (200, true));
    let events = events(&body);
    let chunks: Vec<Value> = events[..events.len() - 1]
        .iter()
        .map(|data| serde_json::from_str(data).unwrap())
        .collect();
    assert_eq!(events.last().unwrap(), "[DONE]");
    let deltas: Vec<&Value> = chunks.iter().map(|c| &c["choices"][0]["delta"]).collect();
    assert_eq!(deltas[0], &json!({"role": "assistant", "content": "One "}));
    assert_eq!(deltas[1], &json!({"content": "minute."}));
    assert_eq!(
        deltas[2],
        &json!({"tool_calls": [{"index": 0, "id": "call_0_0", "type": "function",
            "function": {"name": "set_timer", "arguments": "{\"seconds\":60}"}}]})
    );
    assert_eq!(deltas[3], &json!({}));
    assert_eq!(chunks[3]["choices"][0]["finish_reason"], "tool_calls");
    assert!(chunks.iter().all(|c| c["model"] == "lamp-mind"));
    let asked = standin.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].turn, Some(0));
    assert_eq!(asked[0].body, user("Set a TIMER for a minute", true));
    assert!(standin.unused().is_empty());
}

#[test]
fn turns_are_used_once_in_order_unless_again_and_a_role_must_match() {
    let standin = Standin::start(script(
        r#"{"turns": [
            {"when": "hello", "first_ms": 0, "say": "Hi."},
            {"role": "tool", "first_ms": 0, "say": "Done."},
            {"when": "hello", "first_ms": 0, "say": "Hi again."},
            {"again": true, "first_ms": 0, "say": "Sorry?"}]}"#,
    ))
    .unwrap();
    let said = |body: &Value| {
        let (status, text, _) = post(
            &standin,
            "/v1/chat/completions",
            Some(standin.token()),
            body,
        );
        assert_eq!(status, 200);
        let whole: Value = serde_json::from_str(&text).unwrap();
        whole["choices"][0]["message"]["content"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(said(&user("hello there", false)), "Hi.");
    assert_eq!(said(&user("hello", false)), "Hi again.");
    assert_eq!(said(&user("hello", false)), "Sorry?");
    let tool = json!({"messages": [{"role": "user", "content": "x"},
        {"role": "tool", "tool_call_id": "call_0_0", "content": "{\"ok\":true}"}]});
    assert_eq!(said(&tool), "Done.");
    assert_eq!(said(&user("what", false)), "Sorry?");
    let turns: Vec<Option<usize>> = standin.asked().iter().map(|a| a.turn).collect();
    assert_eq!(turns, [Some(0), Some(2), Some(3), Some(1), Some(3)]);
    assert!(standin.unused().is_empty());
}

#[test]
fn text_in_parts_is_read_and_a_whole_answer_carries_its_calls() {
    let standin = Standin::start(script(
        r#"{"model": "m", "turns": [{"when": "light", "first_ms": 0,
            "calls": [{"name": "light_on"}, {"name": "light_colour", "arguments": {"colour": "blue"}}]}]}"#,
    ))
    .unwrap();
    let body = json!({"messages": [{"role": "user", "content": [
        {"type": "image_url", "image_url": {"url": "data:,"}}, {"type": "text", "text": "the Light please"}]}]});
    let (status, text, _) = post(
        &standin,
        "/x/chat/completions",
        Some(standin.token()),
        &body,
    );
    assert_eq!(status, 200);
    let whole: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(whole["model"], "m");
    assert_eq!(whole["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(whole["choices"][0]["message"]["content"], Value::Null);
    assert_eq!(
        whole["choices"][0]["message"]["tool_calls"],
        json!([
            {"id": "call_0_0", "type": "function", "function": {"name": "light_on", "arguments": "{}"}},
            {"id": "call_0_1", "type": "function", "function": {"name": "light_colour", "arguments": "{\"colour\":\"blue\"}"}}
        ])
    );
}

#[test]
fn a_request_no_turn_fits_is_answered_500_and_kept_with_no_turn() {
    let standin =
        Standin::start(script(r#"{"turns": [{"when": "timer", "say": "Ok."}]}"#)).unwrap();
    let (status, text, _) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("weather?", true),
    );
    assert_eq!(status, 500);
    assert!(
        text.contains("no scripted turn answers: user \\\"weather?\\\""),
        "{text}"
    );
    assert_eq!(standin.asked()[0].turn, None);
    assert_eq!(standin.unused(), [0]);
}

#[test]
fn only_its_token_on_loopback_is_answered() {
    let standin = Standin::start(script(r#"{"turns": [{"again": true, "say": "Ok."}]}"#)).unwrap();
    for token in [None, Some("wrong"), Some("")] {
        let (status, _, _) = post(&standin, "/v1/chat/completions", token, &user("x", true));
        assert_eq!(status, 401, "{token:?}");
    }
    assert!(standin.asked().is_empty());
    let away = SocketAddr::from(([192, 0, 2, 1], 0));
    let refused = Standin::start_at(
        script(r#"{"turns": [{"say": "Ok."}]}"#),
        away,
        "t".into(),
        None,
    );
    assert_eq!(refused.err().unwrap().kind(), io::ErrorKind::InvalidInput);
    let (status, text, _) = send(
        &standin,
        &format!(
            "GET /v1/models HTTP/1.1\r\nAuthorization: Bearer {}\r\n\r\n",
            standin.token()
        ),
    );
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["data"][0]["id"],
        "lamp-mind"
    );
}

#[test]
fn a_scripted_failure_is_an_http_error_a_cut_stream_or_silence() {
    let standin = Standin::start(script(
        r#"{"turns": [
            {"when": "broken", "first_ms": 0, "status": 503},
            {"when": "cut", "first_ms": 0, "every_ms": 0, "say": "This stops half way", "cut_after": 2},
            {"when": "never", "silent": true}]}"#,
    ))
    .unwrap();
    let (status, _, _) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("broken", true),
    );
    assert_eq!(status, 503);
    let (status, body, whole) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("cut", true),
    );
    assert_eq!(status, 200);
    assert!(!whole, "a cut stream has no closing chunk");
    let events = events(&body);
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(!events.iter().any(|e| e == "[DONE]"));
    // Silent: nothing comes, the connection stays open, and the caller's own
    // limit ends it.
    let mut stream = TcpStream::connect(standin.address()).unwrap();
    let body = user("never", true).to_string();
    write!(
        stream,
        "POST /v1/chat/completions HTTP/1.1\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\n\r\n{body}",
        standin.token(),
        body.len()
    )
    .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(400)))
        .unwrap();
    let mut byte = [0u8; 1];
    let read = stream.read(&mut byte);
    assert!(
        read.as_ref().is_err_and(|e| matches!(
            e.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        )),
        "{read:?}"
    );
    assert_eq!(standin.asked().len(), 3);
}

#[test]
fn each_request_is_appended_to_its_record_as_a_json_line() {
    let dir = std::env::temp_dir().join(format!("model-standin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let record = dir.join("asked.jsonl");
    let standin = Standin::start_at(
        script(r#"{"turns": [{"first_ms": 0, "say": "Ok."}]}"#),
        SocketAddr::from(([127, 0, 0, 1], 0)),
        "token".into(),
        Some(record.clone()),
    )
    .unwrap();
    post(
        &standin,
        "/v1/chat/completions",
        Some("token"),
        &user("one", false),
    );
    post(
        &standin,
        "/v1/chat/completions",
        Some("token"),
        &user("two", false),
    );
    let lines: Vec<Value> = std::fs::read_to_string(&record)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["turn"], 0);
    assert_eq!(lines[1]["turn"], Value::Null);
    assert_eq!(lines[1]["body"]["messages"][0]["content"], "two");
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&record).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_script_that_cannot_be_played_is_refused_with_why() {
    for (text, why) in [
        (r#"{"turns": []}"#, "no turns"),
        (r#"{"turns": [{"when": "x"}]}"#, "say or calls"),
        (r#"{"turns": [{"say": "a", "status": 200}]}"#, "400 to 599"),
        (
            r#"{"turns": [{"status": 503, "silent": true}]}"#,
            "not more",
        ),
        (r#"{"turns": [{"calls": [{"name": ""}]}]}"#, "no name"),
        (
            r#"{"turns": [{"say": "a", "colour": "red"}]}"#,
            "unknown field",
        ),
    ] {
        let error = Script::parse(text).unwrap_err();
        assert!(error.contains(why), "{text}: {error}");
    }
}
