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
fn a_chat_held_to_one_path_is_a_404_on_any_other() {
    let standin = Standin::start(script(
        r#"{"model": "lamp-mind", "turns": [{"say": "hello", "again": true}]}"#,
    ))
    .unwrap();
    standin.only_chat_at("/api/v1/x/chat/completions");
    let asked = |path| post(&standin, path, Some(standin.token()), &user("hi", false)).0;
    assert_eq!(asked("/x/chat/completions"), 404);
    assert_eq!(asked("/v1/chat/completions"), 404);
    assert_eq!(asked("/api/v1/x/chat/completions"), 200);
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
fn one_answer_tells_each_thing_the_request_holds_and_a_turn_may_need_several_words() {
    let standin = Standin::start(script(
        r#"{"turns": [
            {"when": "heard", "holds": ["tea", "ready"], "again": true, "first_ms": 0, "say": "yes"},
            {"when": "due", "again": true, "first_ms": 0, "each": [
                {"when": "tea", "say": "Your tea is ready."},
                {"when": "eggs", "say": "Your eggs are done."},
                {"when": "bread", "say": "Your bread is baked."}]},
            {"again": true, "first_ms": 0, "say": "no"}]}"#,
    ))
    .unwrap();
    let said = |text: &str| {
        let token = Some(standin.token());
        let (status, text, _) = post(&standin, "/v1/chat/completions", token, &user(text, false));
        assert_eq!(status, 200);
        let whole: Value = serde_json::from_str(&text).unwrap();
        let words = &whole["choices"][0]["message"]["content"];
        words.as_str().unwrap().to_owned()
    };
    assert_eq!(
        said("due: Bread, tea"),
        "Your tea is ready. Your bread is baked."
    );
    assert_eq!(said("due: eggs"), "Your eggs are done.");
    assert_eq!(said("heard of the tea: it is ready"), "yes");
    assert_eq!(said("heard of the tea"), "no");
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

/// The thinking asks anew whether a skill fits as soon as the moment changes, and lets the question before go: the
/// answer it never heard isn't spent (made-skills was red for that, 27 Dec). Heard whole, it is.
#[test]
fn a_whole_turn_is_not_spent_on_a_caller_that_went_away() {
    let standin = Standin::start(script(
        r#"{"turns": [{"when": "eyes", "whole": true, "first_ms": 150, "every_ms": 1, "say": "rest-your-eyes: they burn"},
            {"again": true, "first_ms": 1, "say": "none"}]}"#,
    ))
    .unwrap();
    let body = user("my eyes burn", true).to_string();
    let mut leaves = TcpStream::connect(standin.address()).unwrap();
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\n\r\n{body}",
        standin.token(),
        body.len()
    );
    leaves.write_all(request.as_bytes()).unwrap();
    while standin.asked().is_empty() {
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(leaves);
    let ask = || {
        let body = user("my eyes burn", true);
        post(
            &standin,
            "/v1/chat/completions",
            Some(standin.token()),
            &body,
        )
        .1
    };
    assert!(ask().contains("rest-your-eyes"));
    assert!(ask().contains("none"));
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

/// Two programs' requests at the same moment (the stream's step and its
/// summary) each keep their own whole line in the record.
#[test]
fn requests_kept_at_the_same_moment_do_not_mix_their_lines() {
    let dir = clock_folder("whole-lines");
    let path = dir.join("asked.jsonl");
    let messages: Vec<Value> = (0..40)
        .map(|n| json!({"role": "user", "content": format!("line {n}")}))
        .collect();
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let (path, messages) = (&path, &messages);
            scope.spawn(move || {
                for turn in 0..5 {
                    let line = json!({"writer": writer, "turn": turn, "messages": messages});
                    append(path, &line).unwrap();
                }
            });
        }
    });
    let kept = std::fs::read_to_string(&path).unwrap();
    assert_eq!(kept.lines().count(), 20);
    for line in kept.lines() {
        let line: Value = serde_json::from_str(line).expect("a whole line");
        assert_eq!(line["messages"].as_array().unwrap().len(), 40);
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

/// A scene clock's file as part 1's `Clock` writes it: whole, by rename.
fn set_clock(path: &Path, monotonic_us: u64, wall_ms: u64) {
    let new = path.with_extension("new");
    std::fs::write(&new, format!("{monotonic_us} {wall_ms}\n")).unwrap();
    std::fs::rename(&new, path).unwrap();
}

fn clock_folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("model-standin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// On a scene played fast, a turn's `first_ms` is the scene's time: five
/// scene seconds pass in a moment of real time, and the answer comes then,
/// kept with the scene's time it was asked at.
#[test]
fn on_a_scene_clock_a_turn_waits_the_scenes_time_not_real_time() {
    let dir = clock_folder("fast");
    let clock = dir.join("scene-clock");
    set_clock(&clock, 1_000_000, 0);
    let standin = Standin::start(script(
        r#"{"turns": [{"first_ms": 5000, "say": "Five scene seconds later."}]}"#,
    ))
    .unwrap();
    standin.follow_clock(clock.clone()).unwrap();
    let moving = clock.clone();
    let player = std::thread::spawn(move || {
        // The player moves the scene on, a look at a time, as fast as it can.
        for look in 1..=30u64 {
            std::thread::sleep(Duration::from_millis(5));
            set_clock(&moving, 1_000_000 + look * 200_000, look * 200);
        }
    });
    let asked_at = Instant::now();
    let (status, text, _) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("x", false),
    );
    let took = asked_at.elapsed();
    player.join().unwrap();
    assert_eq!(status, 200, "{text}");
    assert!(
        took < Duration::from_secs(2),
        "waited {took:?} of real time"
    );
    assert!(text.contains("Five scene seconds later."));
    assert_eq!(standin.asked()[0].scene_us, Some(1_000_000));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A turn with a time answers only in its part of the scene, counted from where its clock stood as it was followed; the one after it from that second on. With no
/// clock neither fits.
#[test]
fn a_turn_with_a_time_answers_in_its_part_of_the_scene() {
    let dir = clock_folder("film");
    let clock = dir.join("scene-clock");
    set_clock(&clock, 7_000_000, 0);
    let film = r#"{"turns": [
        {"until_s": 2.5, "again": true, "first_ms": 0, "say": "An empty table."},
        {"from_s": 2.5, "until_s": 4, "again": true, "first_ms": 0, "say": "Somebody came."},
        {"again": true, "first_ms": 0, "say": "No film."}
    ]}"#;
    let standin = Standin::start(script(film)).unwrap();
    let says = || {
        post(
            &standin,
            "/v1/chat/completions",
            Some(standin.token()),
            &user("what do you see", false),
        )
        .1
    };
    assert!(says().contains("No film."));
    standin.follow_clock(clock.clone()).unwrap();
    for (at_us, said) in [
        (7_000_000, "An empty table."),
        (9_499_999, "An empty table."),
        (9_500_000, "Somebody came."),
        (11_000_000, "No film."),
    ] {
        set_clock(&clock, at_us, 0);
        let answer = says();
        assert!(answer.contains(said), "{at_us}: {answer}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// On a scene played at ten times, whose clock moves a look (200 ms) every
/// 20 ms of real time, a streamed sentence takes its script's time in the
/// scene to within a look: each word waits until its own time from the
/// answer's start. Chained, every 30 ms between words waited a whole look,
/// and the hello's six words (700 ms, then 30 ms each: 850 ms) took 1.8 s of
/// scene 5, as long as its person's 2 s before they talk (Bench M2 (b),
/// #11876 c7908320265).
#[test]
fn on_a_scene_clock_a_streamed_sentence_takes_its_own_time_not_a_look_a_word() {
    let dir = clock_folder("words");
    let clock = dir.join("scene-clock");
    let start = 1_000_000u64;
    set_clock(&clock, start, 0);
    let standin = Standin::start(script(
        r#"{"turns": [{"first_ms": 700, "every_ms": 30, "say": "Sorry, could you say that again?"}]}"#,
    ))
    .unwrap();
    standin.follow_clock(clock.clone()).unwrap();
    let moving = clock.clone();
    let done = Arc::new(AtomicBool::new(false));
    let playing = done.clone();
    let player = std::thread::spawn(move || {
        for look in 1..=100u64 {
            if playing.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            set_clock(&moving, start + look * 200_000, look * 200);
        }
    });
    let (status, body, _) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("x", true),
    );
    let ended = scene_us(&clock).unwrap();
    done.store(true, Ordering::SeqCst);
    player.join().unwrap();
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("again?"), "{body}");
    let took_ms = (ended - start) / 1000;
    // 850 ms of script, ended at the next look (1 s), with room for a
    // loaded host; a look a word is 1.8 s.
    assert!(
        (850..=1400).contains(&took_ms),
        "the sentence took {took_ms} ms of the scene"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A scene that has ended stops its clock: a wait on it is never longer than
/// the same span of real time, so nothing hangs.
#[test]
fn a_stopped_scene_clock_waits_no_longer_than_real_time() {
    let dir = clock_folder("stopped");
    let clock = dir.join("scene-clock");
    set_clock(&clock, 7, 0);
    let standin =
        Standin::start(script(r#"{"turns": [{"first_ms": 300, "say": "Ok."}]}"#)).unwrap();
    standin.follow_clock(clock).unwrap();
    let asked_at = Instant::now();
    let (status, _, _) = post(
        &standin,
        "/v1/chat/completions",
        Some(standin.token()),
        &user("x", false),
    );
    let took = asked_at.elapsed();
    assert_eq!(status, 200);
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_millis(1500),
        "{took:?}"
    );
    let not_a_clock = dir.join("words");
    std::fs::write(&not_a_clock, "noon\n").unwrap();
    assert_eq!(
        standin.follow_clock(not_a_clock).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert!(standin.follow_clock(dir.join("absent")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `ends` fits a message by its last words, not by the same words further up.
#[test]
fn a_turn_can_ask_how_the_message_ends() {
    let turn = Turn {
        ends: Some("said: \"And tomorrow?\"".to_owned()),
        ..Turn::default()
    };
    let last = |text: &str| Last {
        role: "user".to_owned(),
        text: text.to_owned(),
        first: String::new(),
    };
    assert!(turn.fits(&last("Voice A said: \"And Tomorrow?\"\n")));
    assert!(!turn.fits(&last(
        "Voice A said: \"And tomorrow?\"\nVoice B said: \"No.\""
    )));
}

/// A program that asks its model two kinds of question gets each its own answer, by what the first
/// message says; the last message alone doesn't tell them apart.
#[test]
fn a_turn_may_ask_for_what_the_model_was_told_first() {
    let turn = Turn {
        first: Some("These are your skills".into()),
        ..Default::default()
    };
    let last = |told: &str| {
        Last::of(&json!({"messages": [
            {"role": "system", "content": told},
            {"role": "user", "content": "Now: he drank."},
        ]}))
    };
    assert!(turn.fits(&last("You are a lamp, and these are your skills: none.")));
    assert!(!turn.fits(&last("You are a lamp. Answer with the record.")));
    // Told in two messages, the second counts as well; what somebody says with the same words doesn't.
    for (role, fits) in [("system", true), ("user", false)] {
        let two = Last::of(&json!({"messages": [
            {"role": "system", "content": "You are a lamp."},
            {"role": role, "content": "These are your skills: none."},
            {"role": "user", "content": "Now: he drank."},
        ]}));
        assert_eq!(turn.fits(&two), fits, "{role}");
    }
}

/// The script a virtual lamp with no voice key answers from: its timer is one the schedule takes, a refused call is not
/// told as done, and the ring is told.
#[test]
fn the_desk_script_sets_a_timer_the_schedule_takes_and_tells_how_it_went() {
    let desk = script(include_str!("../scripts/desk.json"));
    // `pai-schedule` refuses a `set_timer` with no label (docs/schedule.md, "Model tools").
    let timers: Vec<&Call> = (desk.turns.iter().flat_map(|turn| &turn.calls))
        .filter(|call| call.name == "set_timer")
        .collect();
    assert!(!timers.is_empty());
    for call in timers {
        let label = call.arguments["text"].as_str().unwrap_or_default();
        assert!(!label.is_empty(), "set_timer with no text: {call:?}");
    }
    let standin = Standin::start(desk).unwrap();
    let said = |body: &Value| {
        let (status, reply, _) = post(
            &standin,
            "/v1/chat/completions",
            Some(standin.token()),
            body,
        );
        assert_eq!(status, 200);
        let reply: Value = serde_json::from_str(&reply).unwrap();
        reply["choices"][0]["message"]["content"].clone()
    };
    let tool = |result: &str| {
        json!({"model": "lamp-mind", "stream": false,
            "messages": [{"role": "tool", "tool_call_id": "call_1_0", "content": result}]})
    };
    assert_eq!(
        said(&tool(
            r#"{"ok":false,"state":"not_done","why":"bad_arguments"}"#
        )),
        "I couldn't set it."
    );
    let answered = |body: &Value| {
        let (status, reply, _) = post(
            &standin,
            "/v1/chat/completions",
            Some(standin.token()),
            body,
        );
        assert_eq!(status, 200);
        let reply: Value = serde_json::from_str(&reply).unwrap();
        reply["choices"][0]["message"].clone()
    };
    // Twice in one run: each request is a call of its own, and each call that went well is told.
    for _ in 0..2 {
        let asked = answered(&user("Hey Lamp, set a timer for one minute", false));
        assert_eq!(asked["content"], "One minute, starting now.");
        assert_eq!(asked["tool_calls"][0]["function"]["name"], "set_timer");
        assert_eq!(said(&tool(r#"{"ok":true,"state":"done"}"#)), "It's set.");
    }
    // A tool's answer that holds the word asks for no next timer.
    let held = answered(&tool(r#"{"ok":true,"state":"done","text":"timer"}"#));
    assert_eq!(held["content"], "It's set.");
    assert!(held["tool_calls"].is_null(), "{held}");
    let due = |kind: &str, text: &str| {
        let told = "Something the person asked you to tell them is due now.";
        let item = format!(r#"{{"kind":"{kind}","text":"{text}"}}"#);
        said(&user(&format!("{told} {item}"), false))
    };
    for _ in 0..2 {
        assert_eq!(due("timer", "timer"), "Your timer is up.");
        assert_eq!(due("reminder", "call Ana"), "You asked me to remind you.");
    }
}
