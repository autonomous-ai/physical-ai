use super::*;
use pai_model_standin::{Script, Standin};
use std::os::unix::fs::PermissionsExt;

fn put(folder: &Path, name: &str, text: &str) {
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
}

fn standin(turn: Value) -> Standin {
    let script: Script = serde_json::from_value(json!({"turns": [turn]})).unwrap();
    Standin::start(script).unwrap()
}

fn lamps(standin: &Standin) -> ChatModel {
    let route = Route {
        url: format!("{}/chat/completions", standin.base_url()),
        model: "the-lamps".into(),
        extra: Map::new(),
        deepseek: false,
    };
    ChatModel::new(route, standin.token()).unwrap()
}

/// The person's OpenAI-compatible model, `standin`, kept as the app keeps it.
fn give(folder: &Path, standin: &Standin) {
    put(folder, "openai_compatible.url", &standin.base_url());
    put(folder, "openai_compatible.model", "the-persons\n");
    put(folder, "openai_compatible.key", standin.token());
}

async fn said(model: &OwnFirst) -> (String, Piece) {
    let mut pieces = model.ask(Ask::line("be brief", "hello", vec![]));
    let mut text = String::new();
    loop {
        match pieces.recv().await.unwrap() {
            Piece::Text(piece) => text.push_str(&piece),
            end => return (text, end),
        }
    }
}

#[tokio::test]
async fn the_persons_model_answers_from_the_line_after_its_key_is_given_until_it_is_removed() {
    let folder = tempfile::tempdir().unwrap();
    let ours = standin(json!({"again": true, "say": "from the lamp"}));
    let own = standin(json!({"again": true, "say": "from the person"}));
    let model = OwnFirst::new(Some(folder.path().to_owned()), lamps(&ours));
    assert_eq!(said(&model).await, ("from the lamp".into(), Piece::Done));
    assert_eq!(model.health(), None);
    give(folder.path(), &own);
    assert_eq!(said(&model).await, ("from the person".into(), Piece::Done));
    assert_eq!(own.asked()[0].body["model"], "the-persons");
    assert_eq!(ours.asked().len(), 1, "the lamp's own isn't asked too");
    std::fs::remove_file(folder.path().join("openai_compatible.key")).unwrap();
    assert_eq!(said(&model).await, ("from the lamp".into(), Piece::Done));
}

#[tokio::test]
async fn the_lamps_own_answers_when_the_persons_gives_no_first_word() {
    for failed in [
        json!({"again": true, "status": 401}),
        json!({"again": true, "status": 503}),
        json!({"again": true, "silent": true}),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let ours = standin(json!({"again": true, "say": "from the lamp"}));
        let own = standin(failed.clone());
        give(folder.path(), &own);
        let model = OwnFirst::new(Some(folder.path().to_owned()), lamps(&ours));
        let begun = std::time::Instant::now();
        assert_eq!(
            said(&model).await,
            ("from the lamp".into(), Piece::Done),
            "{failed}"
        );
        assert!(begun.elapsed() < OWN_HEAD_WITHIN + Duration::from_secs(3));
        assert_eq!(own.asked().len(), 1, "{failed}");
    }
}

/// A whole answer with no word in it is no answer.
#[tokio::test]
async fn the_lamps_own_answers_when_the_persons_ends_with_no_word() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut asked = [0; 8192];
        let _ = stream.read(&mut asked).await;
        let _ = stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 14\r\n\r\ndata: [DONE]\n\n")
            .await;
    });
    let folder = tempfile::tempdir().unwrap();
    let ours = standin(json!({"again": true, "say": "from the lamp"}));
    put(
        folder.path(),
        "openai_compatible.url",
        &format!("http://{address}/v1"),
    );
    put(folder.path(), "openai_compatible.model", "m");
    put(folder.path(), "openai_compatible.key", "k");
    let model = OwnFirst::new(Some(folder.path().to_owned()), lamps(&ours));
    assert_eq!(said(&model).await, ("from the lamp".into(), Piece::Done));
}

#[tokio::test]
async fn an_answer_begun_and_cut_is_not_said_again_by_the_lamps_own() {
    let folder = tempfile::tempdir().unwrap();
    let ours = standin(json!({"again": true, "say": "from the lamp"}));
    let own = standin(json!({"say": "this stops half way", "cut_after": 2}));
    give(folder.path(), &own);
    let model = OwnFirst::new(Some(folder.path().to_owned()), lamps(&ours));
    let (text, end) = said(&model).await;
    assert!(text.starts_with("this"), "{text}");
    assert!(matches!(end, Piece::Failed(_)), "{end:?}");
    assert!(ours.asked().is_empty());
}

/// The warning comes with a failure, says a refused key as one, and goes with the next answer or
/// with the key. A lamp whose own link is down never blames the person's model.
#[tokio::test]
async fn the_lamps_health_says_when_the_persons_model_fails() {
    let folder = tempfile::tempdir().unwrap();
    let ours = standin(json!({"again": true, "say": "from the lamp"}));
    let script = json!({"turns": [
        {"status": 401}, {"status": 503}, {"say": "from the person"}
    ]});
    let own = Standin::start(serde_json::from_value(script).unwrap()).unwrap();
    give(folder.path(), &own);
    let model = OwnFirst::new(Some(folder.path().to_owned()), lamps(&ours));
    assert_eq!(model.health(), Some(well()));
    for words in [REFUSED_WORDS, DOWN_WORDS] {
        said(&model).await;
        let health = model.health().unwrap();
        assert_eq!(
            (health.level, health.message.as_str()),
            (Level::Warn, words)
        );
    }
    said(&model).await;
    assert_eq!(model.health(), Some(well()));
    drop(ours);
    drop(own);
    said(&model).await;
    assert_eq!(model.health(), Some(well()), "both unreachable");
    std::fs::remove_file(folder.path().join("openai_compatible.key")).unwrap();
    assert_eq!(model.health(), None);
}

#[test]
fn each_service_is_asked_at_its_address_with_its_own_fields() {
    for (service, model, url, extra) in [
        (
            Service::OpenRouter,
            Some("a/b"),
            "https://openrouter.ai/api/v1/chat/completions",
            json!({"provider": {"sort": "latency"}, "reasoning": {"effort": "minimal"}}),
        ),
        (
            Service::Gemini,
            Some("g"),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
            json!({"reasoning_effort": "minimal"}),
        ),
        (
            Service::Anthropic,
            Some("c"),
            "https://api.anthropic.com/v1/chat/completions",
            json!({"max_tokens": 4096}),
        ),
        (
            Service::DeepSeek,
            None,
            "https://api.deepseek.com/chat/completions",
            json!({"thinking": {"type": "disabled"}, "temperature": 0.3}),
        ),
    ] {
        let folder = tempfile::tempdir().unwrap();
        put(folder.path(), &format!("{}.key", service.id()), "k\n");
        if let Some(model) = model {
            put(folder.path(), &format!("{}.model", service.id()), model);
        }
        let own = read(folder.path()).unwrap().unwrap();
        assert_eq!((own.service, own.key.as_str()), (service, "k"));
        assert_eq!(own.route.url, url);
        assert_eq!(Value::Object(own.route.extra), extra, "{}", service.id());
    }
}

#[test]
fn a_key_that_cant_be_used_is_refused_and_never_told() {
    let folder = tempfile::tempdir().unwrap();
    assert!(read(folder.path()).unwrap().is_none(), "none given");
    assert!(read(&folder.path().join("none")).unwrap().is_none());
    // A model with no name, an address that isn't https, a key open to others.
    put(folder.path(), "openai_compatible.key", "k");
    put(
        folder.path(),
        "openai_compatible.url",
        "https://m.example.com/v1",
    );
    assert!(read(folder.path()).is_err());
    put(folder.path(), "openai_compatible.model", "m");
    assert!(read(folder.path()).unwrap().is_some());
    put(
        folder.path(),
        "openai_compatible.url",
        "http://m.example.com/v1",
    );
    assert!(read(folder.path()).is_err());
    put(
        folder.path(),
        "openai_compatible.url",
        "https://m.example.com/v1",
    );
    let key = folder.path().join("openai_compatible.key");
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(read(folder.path()).is_err());
    // As systemd's copy can show, its user named beside root.
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o440)).unwrap();
    assert!(read(folder.path()).unwrap().is_some());
}

/// The unit's credentials on a lamp: a blank one for each file the person hasn't set is as none,
/// and a key among them is used.
#[test]
fn a_blank_file_is_as_none() {
    let folder = tempfile::tempdir().unwrap();
    for service in PRECEDENCE {
        for end in ["key", "url", "model"] {
            put(folder.path(), &format!("{}.{end}", service.id()), "\n");
        }
    }
    assert!(read(folder.path()).unwrap().is_none());
    put(folder.path(), "deepseek.key", "k");
    let own = read(folder.path()).unwrap().expect("a key");
    assert_eq!(own.service, Service::DeepSeek);
}

/// The person's own model at its usage limit gives way like any other failure, and is said to be
/// down; the limit is told on only when the lamp's own is at its own.
#[tokio::test]
async fn a_usage_limit_is_told_on_only_when_it_is_the_lamps_own() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = [0; 8192];
            let _ = stream.read(&mut asked).await;
            let body = r#"{"error":{"code":"usage_limit","reset_at":"2026-11-17T07:00:00+07:00"}}"#;
            let answer = format!(
                "HTTP/1.1 429 Too Many Requests\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    let folder = tempfile::tempdir().unwrap();
    let ours = standin(json!({"again": true, "say": "from the lamp"}));
    put(folder.path(), "openai_compatible.url", &base);
    put(folder.path(), "openai_compatible.model", "m");
    put(folder.path(), "openai_compatible.key", "k");
    let model = OwnFirst::new(Some(folder.path().to_owned()), lamps(&ours));
    assert_eq!(said(&model).await, ("from the lamp".into(), Piece::Done));
    assert_eq!(model.health().unwrap().message, DOWN_WORDS);
    let limited = Route {
        url: format!("{base}/chat/completions"),
        model: "the-lamps".into(),
        extra: Map::new(),
        deepseek: false,
    };
    // A model behind it changes nothing of that: the person is told when it answers again.
    let limited = ChatModel::new(limited, "k").unwrap();
    for limited in [limited.clone(), limited.then(lamps(&ours))] {
        let model = OwnFirst::new(None, limited);
        let limit = Piece::UsageLimit(Some(1_794_873_600));
        assert_eq!(said(&model).await, (String::new(), limit));
    }
    assert_eq!(ours.asked().len(), 1);
}
