use super::*;
use pai_bus::service::{Caller, Client};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};

/// The callers with the mind and the agents' door as root: these tests name their caller by uid 0,
/// as a host that builds this has no `pai`.
fn rooted() -> Vec<Writer> {
    assert!(CALLERS.contains(&Writer::new("pai-mind.service", "pai")));
    let root = |writer: &Writer| match writer.unit {
        "pai-mind.service" | "pai-control.service" => Writer::new(writer.unit, "root"),
        _ => *writer,
    };
    CALLERS.iter().map(root).collect()
}

fn fake() -> (Proxy, TcpListener) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let proxy = Proxy {
        port: listener.local_addr().unwrap().port(),
        token: "local-test-only".into(),
    };
    (proxy, listener)
}

fn read_request(listener: &TcpListener) -> (std::net::TcpStream, String) {
    let (stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut reader = BufReader::new(&stream);
    let mut headers = String::new();
    while !headers.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut headers).unwrap(), 0);
    }
    (stream, headers)
}

#[test]
fn only_short_public_fields_are_returned() {
    let item = json!({"title":"越".repeat(1_100),"url":"https://example.org","content":"x".repeat(1_900),"publishedDate":"2026-11-20","debug":"private"});
    let body = json!({"query":"private","results":[{},{"url":"file:///tmp/a"},item,item,item,item,item,item]});
    let reply = results(&body).unwrap();
    assert_eq!(reply["results"].as_array().unwrap().len(), PAGES);
    assert_eq!(reply["results"][0]["title"], "越".repeat(PAGE_CHARS));
    assert_eq!(reply["results"][0]["text"], "x".repeat(PAGE_CHARS));
    assert_eq!(reply["results"][0]["date"], "2026-11-20");
    assert!(!reply.to_string().contains("private"));
    assert_eq!(results(&json!({"results":[]})), Some(json!({"results":[]})));
    assert!(results(&Value::Null).is_none());
}

/// The engine's own score decides whether anything matched: pages it scored all below its bar are nothing found;
/// one up to it keeps them all; pages with no score (DuckDuckGo's) are as they came.
#[test]
fn pages_the_engine_scored_below_its_own_bar_are_nothing_found() {
    let page =
        |score: Value| json!({"title":"t","url":"https://example.org","content":"c","score":score});
    let told = |pages: Vec<Value>| results(&json!({"results": pages})).unwrap()["results"].clone();
    // As for a thing with an invented name (Jade, 29 Dec: five pages, their scores not kept then).
    assert_eq!(told(vec![page(json!(0.4)), page(json!(1.49))]), json!([]));
    let kept = told(vec![page(json!(0.4)), page(json!(HIGH_QUALITY))]);
    assert_eq!(kept.as_array().unwrap().len(), 2);
    assert_eq!(kept[1]["score"], json!(HIGH_QUALITY));
    let unscored = told(vec![
        json!({"title":"t","url":"https://example.org","content":"c"}),
    ]);
    assert_eq!(unscored.as_array().unwrap().len(), 1);
    assert!(unscored[0].get("score").is_none());
}

/// The scores' line has only numbers: pages, scored, the best and how many reached the bar.
#[test]
fn the_scores_line_has_numbers_only() {
    let body = json!({"query": "private words", "results": [
        {"title": "private", "url": "https://example.org", "score": 0.4},
        {"title": "t", "url": "https://example.org", "score": 1.73},
        {"title": "t", "url": "https://example.org"},
    ]});
    assert_eq!(
        scored(&body),
        "pai-search: scores: 3 pages, 2 scored, best 1.73, 1 at or over 1.5"
    );
    assert_eq!(
        scored(&json!({"results": []})),
        "pai-search: scores: 0 pages, 0 scored, best none, 0 at or over 1.5"
    );
}

#[tokio::test]
async fn blank_or_expired_questions_never_reach_cloud() {
    let (proxy, listener) = fake();
    let expired = Instant::now();
    assert_eq!(
        answer(&proxy, &json!({"query":"   "}), false, expired).await["why"],
        "no_query"
    );
    assert_eq!(
        answer(&proxy, &json!({"query":"x"}), false, expired).await["why"],
        "late"
    );
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[tokio::test]
async fn a_slow_body_is_cut_off_once_its_asker_no_longer_waits() {
    let (proxy, listener) = fake();
    let worker = thread::spawn(move || {
        let (mut stream, _) = read_request(&listener);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n{")
            .unwrap();
        let mut byte = [0];
        assert_eq!(std::io::Read::read(&mut stream, &mut byte).unwrap(), 0);
    });
    let start = Instant::now();
    assert_eq!(
        answer(
            &proxy,
            &json!({"query":"test"}),
            false,
            start + Duration::from_millis(400)
        )
        .await["why"],
        "late"
    );
    let elapsed = start.elapsed();
    eprintln!("partial response cut off after {elapsed:?}");
    assert!(elapsed < Duration::from_millis(1400));
    worker.join().unwrap();
}

#[tokio::test]
async fn private_mind_call_uses_cloud_bearer_and_searxng_shape() {
    private_lookup("pai-mind.service", "mind").await;
}

#[tokio::test]
async fn private_voice_call_uses_the_same_proxy() {
    private_lookup("pai-voice.service", "voice").await;
}

#[tokio::test]
async fn the_thinkings_own_call_uses_the_same_proxy() {
    private_lookup("pai-thought.service", "thought").await;
}

#[tokio::test]
async fn an_agents_call_uses_the_same_proxy_and_waits_for_the_talks() {
    private_lookup("pai-control.service", "control").await;
}

async fn private_lookup(unit: &str, source: &'static str) {
    let (proxy, listener) = fake();
    let cloud =
        thread::spawn(move || {
            let (mut stream, headers) = read_request(&listener);
            assert!(headers.starts_with(
                "GET /v1/search/search?q=Hanoi+%26+Hu%E1%BA%BF&format=json HTTP/1.1\r\n"
            ));
            assert!(
                headers
                    .to_lowercase()
                    .contains("authorization: bearer local-test-only\r\n")
            );
            // Only the thinking's own and an agent's say so to pai-cloud.
            assert_eq!(
                headers.to_lowercase().contains("x-lamp-own: 1\r\n"),
                ["thought", "control"].contains(&source)
            );
            let text =
                r#"{"results":[{"title":"Today","url":"https://example.org","content":"Clear"}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
            .unwrap();
        });
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some(unit.into()),
    };
    let mut server =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "search", &rooted(), caller).unwrap();
    let client = thread::spawn(move || {
        let mut client =
            Client::new_private(&bus, "search/ask", "pai_msgs/SearchAsk", source).unwrap();
        client
            .call(
                "query-1",
                &json!({"query":" Hanoi & Huế "}),
                Duration::from_millis(1800),
            )
            .unwrap()
    });
    serve_until(&mut server, proxy, thinking, 1).await;
    assert_eq!(
        client.join().unwrap(),
        json!({"results":[{"title":"Today","url":"https://example.org","text":"Clear"}]})
    );
    cloud.join().unwrap();
}

#[tokio::test]
async fn only_authorized_units_and_users_can_trigger_a_lookup() {
    denied_lookup("pai-other.service", 0).await;
    denied_lookup("pai-voice.service", 1000).await;
    denied_lookup("pai-thought.service", 1000).await;
    // The mind runs as pai, so its name as root is not it.
    denied_lookup("pai-mind.service", 0).await;
}

async fn denied_lookup(unit: &str, uid: u32) {
    let (proxy, listener) = fake();
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let caller = Caller {
        pid: 1,
        uid,
        unit: Some(unit.into()),
    };
    let mut server =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "search", CALLERS, caller).unwrap();
    let other = thread::spawn(move || {
        let mut client = Client::new_private(&bus, SERVICE, TYPE, "mind").unwrap();
        client.call("other-1", &json!({"query":"no"}), Duration::from_secs(1))
    });
    serve_until(&mut server, proxy, thinking, 0).await;
    assert!(
        other
            .join()
            .unwrap()
            .unwrap_err()
            .to_string()
            .contains("not allowed")
    );
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

/// Serves until `most` questions are answered; none: one round.
async fn serve_until<P: Provider + 'static>(
    server: &mut Server,
    provider: P,
    thinking: impl Fn(&Request) -> bool,
    most: usize,
) {
    let (provider, mut looking) = (Rc::new(provider), Looking::new());
    let serve = async {
        let mut answered = 0;
        loop {
            let round = serve_round(server, &provider, &thinking, &mut looking).await;
            answered += usize::from(round.unwrap());
            if answered >= most {
                return;
            }
        }
    };
    let local = LocalSet::new();
    let served = tokio::time::timeout(Duration::from_secs(20), local.run_until(serve));
    served.await.expect("all answered");
}

/// pai-cloud has no place left: told as that, not as a failure of the search.
#[tokio::test]
async fn no_place_left_in_the_cloud_is_told_as_busy() {
    let (proxy, listener) = fake();
    let cloud = thread::spawn(move || {
        let (mut stream, _) = read_request(&listener);
        stream
            .write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
    });
    let by = Instant::now() + Duration::from_secs(2);
    let said = answer(&proxy, &json!({"query": "x"}), false, by).await;
    assert_eq!(said, json!({"why": "busy"}));
    cloud.join().unwrap();
}

#[tokio::test]
async fn long_queries_are_cut_and_bad_replies_do_not_escape() {
    let (proxy, listener) = fake();
    let worker = thread::spawn(move || {
        for (status, body) in [
            ("302 Found", "private redirect".to_string()),
            ("200 OK", "malformed private reply".to_string()),
            (
                "200 OK",
                json!({"results":[],"private":"x".repeat(MAX_BODY)}).to_string(),
            ),
        ] {
            let (mut stream, headers) = read_request(&listener);
            let target = headers.split_whitespace().nth(1).unwrap();
            let url = url::Url::parse(&format!("http://localhost{target}")).unwrap();
            assert_eq!(url.query_pairs().next().unwrap().1, "ế".repeat(256));
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    for _ in 0..3 {
        let value = answer(
            &proxy,
            &json!({"query":"ế".repeat(300)}),
            false,
            Instant::now() + Duration::from_secs(2),
        )
        .await;
        assert_eq!(value, json!({"why":"failed"}));
    }
    worker.join().unwrap();
}

#[tokio::test]
async fn swapping_the_provider_keeps_service_limits_and_deadline() {
    struct Alternate;
    impl Provider for Alternate {
        async fn search(&self, query: &str, _: bool) -> Result<Value, &'static str> {
            if query == "stall" {
                return std::future::pending().await;
            }
            assert_eq!(query, "ế".repeat(256));
            let hit = json!({"url":"https://example.org","content":"x".repeat(PAGE_CHARS + 1),"extra":"private"});
            Ok(json!({"results":[{"url":"file:///private"},hit,hit,hit,hit,hit,hit]}))
        }
    }

    let reply = answer(
        &Alternate,
        &json!({"query":"ế".repeat(300)}),
        false,
        Instant::now() + Duration::from_secs(2),
    )
    .await;
    let expected = json!({"url":"https://example.org","title":"https://example.org","text":"x".repeat(PAGE_CHARS)});
    assert_eq!(
        reply,
        json!({"results":[expected,expected,expected,expected,expected]})
    );
    assert_eq!(
        answer(
            &Alternate,
            &json!({"query":"stall"}),
            false,
            Instant::now() + Duration::from_millis(20)
        )
        .await,
        json!({"why":"late"})
    );
}

/// A slow one holds up nobody: another asked meanwhile is answered first, and the slow one still
/// is, long after the 1.4 s it had before.
#[tokio::test]
async fn a_slow_question_is_answered_when_its_answer_comes_and_holds_up_no_other() {
    struct Slow;
    impl Provider for Slow {
        async fn search(&self, query: &str, own: bool) -> Result<Value, &'static str> {
            let took = if query == "slow" { 2_000 } else { 10 };
            tokio::time::sleep(Duration::from_millis(took)).await;
            let text = format!("{query}, {}", if own { "its own" } else { "asked" });
            Ok(json!({"results": [{"url": "https://example.org", "content": text}]}))
        }
    }
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let bus = Bus::new(dir.path()).unwrap();
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some("pai-thought.service".into()),
    };
    let mut server =
        Server::bind_private_for_test(&bus, SERVICE, TYPE, "search", &rooted(), caller).unwrap();
    let ask = |wait: u64, query: &'static str| {
        let bus = bus.clone();
        thread::spawn(move || {
            let mut client = Client::new_private(&bus, SERVICE, TYPE, "mind").unwrap();
            thread::sleep(Duration::from_millis(wait));
            let said = client.call(query, &json!({"query": query}), Duration::from_secs(8));
            (said.unwrap(), Instant::now())
        })
    };
    let (slow, quick, own) = (ask(0, "slow"), ask(300, "quick"), ask(300, "own"));
    // One test bus has one caller: the question says whose it is.
    let thinking = |request: &Request| request.body["query"] == "own";
    serve_until(&mut server, Slow, thinking, 3).await;
    let ((slow, slow_at), (quick, quick_at), (own, own_at)) = (
        slow.join().unwrap(),
        quick.join().unwrap(),
        own.join().unwrap(),
    );
    assert_eq!(slow["results"][0]["text"], "slow, asked");
    assert_eq!(quick["results"][0]["text"], "quick, asked");
    assert_eq!(own["results"][0]["text"], "own, its own");
    assert!(quick_at < slow_at && own_at < slow_at);
}

/// The journal has who asked, what came and how long it took, and none of the words.
#[test]
fn the_journal_has_one_line_for_a_question_and_none_of_its_words() {
    let page = json!({"title": "Hue", "url": "https://w.invalid/hue", "text": "Rain."});
    for (said, came) in [
        (json!({"results": [page, page]}), "2 pages"),
        (json!({"results": [page]}), "1 page"),
        (json!({"results": []}), "nothing found"),
        (json!({"why": "busy"}), "none (busy)"),
    ] {
        assert_eq!(
            journalled(
                Some("pai-mind.service"),
                &said,
                Duration::from_millis(1_234)
            ),
            format!("pai-search: asked by pai-mind.service: {came}, after 1234 ms")
        );
    }
}
