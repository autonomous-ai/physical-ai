//! The model's connection over HTTP/2: shared by the asks, and left when it is dead.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the door does with an ask, by its message.
const WORDS: &str = "words";
const HALF: &str = "half";
const NOTHING: &str = "nothing";
const SLOW: &str = "slow";

/// A door that speaks HTTP/2 without TLS: its port, and how many connections came.
async fn door() -> (u16, Arc<AtomicUsize>) {
    let (port, came, _) = door_that_goes().await;
    (port, came)
}

/// As [`door`]; told so, the connection there is stays open and does nothing more, as with the wifi gone.
async fn door_that_goes() -> (u16, Arc<AtomicUsize>, Arc<tokio::sync::Notify>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let came = Arc::new(AtomicUsize::new(0));
    let count = came.clone();
    let gone = Arc::new(tokio::sync::Notify::new());
    let goes = gone.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            count.fetch_add(1, Ordering::SeqCst);
            let goes = goes.clone();
            tokio::spawn(async move {
                let mut asks = h2::server::handshake(stream).await.unwrap();
                loop {
                    let next = tokio::select! {
                        biased;
                        () = goes.notified() => return std::future::pending().await,
                        next = asks.accept() => next,
                    };
                    let Some(Ok((asked, mut answer))) = next else {
                        return;
                    };
                    tokio::spawn(async move {
                        let mut body = asked.into_body();
                        let mut said = Vec::new();
                        while let Some(Ok(more)) = body.data().await {
                            said.extend_from_slice(&more);
                        }
                        let said = String::from_utf8(said).unwrap();
                        if said.contains(NOTHING) {
                            return std::future::pending().await;
                        }
                        if said.contains(SLOW) {
                            let past = THERE_AFTER + THERE_WITHIN + Duration::from_millis(500);
                            tokio::time::sleep(past).await;
                        }
                        let head = http::Response::new(());
                        let mut out = answer.send_response(head, false).unwrap();
                        let words = "data: {\"choices\":[{\"delta\":{\"content\":\"Yes.\"}}]}\n\n";
                        out.send_data(words.into(), false).unwrap();
                        if said.contains(HALF) {
                            tokio::time::sleep(Duration::from_millis(600)).await;
                        }
                        let _ = out.send_data("data: [DONE]\n\n".into(), true);
                    });
                }
            });
        }
    });
    (port, came, gone)
}

fn over_http2(port: u16) -> ChatModel {
    let route = Route {
        url: format!("http://127.0.0.1:{port}/v1/chat/completions"),
        model: "m".into(),
        extra: serde_json::Map::new(),
        deepseek: false,
    };
    // Without TLS nothing agrees on HTTP/2, so it is said beforehand.
    ChatModel::connecting(route, "k", || {
        let connecting = connecting()?.http2_prior_knowledge();
        connecting.build().map_err(io::Error::other)
    })
    .unwrap()
}

fn ask(model: &ChatModel, words: &str) -> mpsc::Receiver<Piece> {
    model.ask(Ask::line("s", words, Vec::new()))
}

async fn all(mut pieces: mpsc::Receiver<Piece>) -> Vec<Piece> {
    let mut all = Vec::new();
    while let Some(piece) = pieces.recv().await {
        all.push(piece);
    }
    all
}

fn whole() -> Vec<Piece> {
    vec![Piece::Text("Yes.".into()), Piece::Done]
}

#[test]
fn http2_is_offered_and_http1_taken_where_there_is_none() {
    assert_eq!(tls().unwrap().alpn_protocols, [&b"h2"[..], b"http/1.1"]);
}

/// The talk and the two questions beside it, after one warm: no other connection. One of them let go
/// halfway takes nothing from the others.
#[tokio::test]
async fn asks_at_one_moment_share_the_warm_connection() {
    let (port, came) = door().await;
    let model = over_http2(port);
    model.warm().await;
    let mut let_go = ask(&model, HALF);
    let (one, two) = (ask(&model, HALF), ask(&model, WORDS));
    assert_eq!(let_go.recv().await, Some(Piece::Text("Yes.".into())));
    drop(let_go);
    assert_eq!(tokio::join!(all(one), all(two)), (whole(), whole()));
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(came.load(Ordering::SeqCst), 1);
}

/// One that gives no answer is left: the next ask opens another, and an answer still coming on the
/// first comes to its end.
#[tokio::test]
async fn a_connection_that_gives_no_answer_is_left() {
    let (port, came) = door().await;
    let model = over_http2(port).head_within(Duration::from_millis(200));
    model.warm().await;
    let coming = ask(&model, HALF);
    let (dead, dead_too) = (ask(&model, NOTHING), ask(&model, NOTHING));
    let none = || vec![Piece::Failed("no answer in time".into())];
    assert_eq!(tokio::join!(all(dead), all(dead_too)), (none(), none()));
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(came.load(Ordering::SeqCst), 2);
    assert_eq!(all(coming).await, whole());
}

/// The wifi went and nobody was told. The person goes on, so the first ask is let go; the second is
/// answered on a new connection, long before the 8 s an answer may take.
#[tokio::test]
async fn an_ask_on_a_connection_that_went_silent_is_answered_on_another() {
    let (port, came, gone) = door_that_goes().await;
    let model = over_http2(port);
    model.warm().await;
    gone.notify_waiters();
    drop(ask(&model, WORDS));
    let asked = std::time::Instant::now();
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    let within = THERE_AFTER + THERE_WITHIN + Duration::from_secs(1);
    assert!(asked.elapsed() < within, "{:?}", asked.elapsed());
    assert_eq!(came.load(Ordering::SeqCst), 2);
}

/// A model that takes longer than the ping's time is not taken for a connection that is gone.
#[tokio::test]
async fn a_slow_answer_is_waited_for() {
    let (port, came) = door().await;
    let model = over_http2(port);
    assert_eq!(all(ask(&model, SLOW)).await, whole());
    assert_eq!(came.load(Ordering::SeqCst), 1);
}

fn base(port: u16) -> String {
    format!("http://127.0.0.1:{port}/v1")
}

/// The relay names a nearer server: the asks and the warming go there, over one connection, and to
/// the model's own address again once it names none.
#[tokio::test]
async fn a_nearer_server_is_asked_while_the_relay_names_one() {
    let ((own, own_came), (near, near_came)) = (door().await, door().await);
    let model = over_http2(own);
    model.is_near(Some(&base(near)), 1);
    model.warm().await;
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    // Said again every few seconds: the connection stays.
    model.is_near(Some(&base(near)), 1);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    let came = || {
        (
            own_came.load(Ordering::SeqCst),
            near_came.load(Ordering::SeqCst),
        )
    };
    assert_eq!(came(), (0, 1));
    model.is_near(None, 2);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(came(), (1, 1));
}

/// Nobody answers there: the same ask is answered at the model's own address, and the nearer one is
/// left alone until the relay has been asked again.
#[tokio::test]
async fn a_nearer_server_that_fails_costs_one_ask_and_no_answer() {
    let ((own, _), (near, near_came)) = (door().await, door().await);
    let gone = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead = gone.local_addr().unwrap().port();
    drop(gone);
    let model = over_http2(own);
    model.is_near(Some(&base(dead)), 1);
    assert!(model.nearer().is_some());
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert!(model.nearer().is_none());
    model.is_near(Some(&base(dead)), 1);
    assert!(model.nearer().is_none(), "tried again on the same reading");
    model.is_near(Some(&base(dead)), 2);
    assert!(model.nearer().is_some());
    // The warming finds it dead before the line ends.
    model.warm().await;
    assert!(model.nearer().is_none());
    // Another server is another try.
    model.is_near(Some(&base(near)), 2);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(near_came.load(Ordering::SeqCst), 1);
}

/// `pai-cloud` is gone: what it last said lapses.
#[tokio::test]
async fn a_nearer_server_nobody_names_any_more_lapses() {
    let model = over_http2(1);
    model.is_near(Some(&base(2)), 1);
    model.near.lock().unwrap().until = Some(std::time::Instant::now());
    assert!(model.nearer().is_none());
}

#[test]
fn only_the_relays_own_address_gives_way() {
    let at = |url: &str| {
        let route = Route {
            url: url.into(),
            model: "m".into(),
            extra: serde_json::Map::new(),
            deepseek: true,
        };
        ChatModel::new(route, "k").unwrap().on_the_relay()
    };
    assert!(at(&format!(
        "https://{RELAY_HOST}/api/v1/ai/v1/deepseek/chat/completions"
    )));
    assert!(!at("https://api.example.com/v1/chat/completions"));
    assert!(!at(&format!(
        "https://{RELAY_HOST}.example.com/v1/chat/completions"
    )));
}
