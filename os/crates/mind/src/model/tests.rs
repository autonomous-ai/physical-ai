//! The model's connection over HTTP/2: shared by the asks, and left when it is dead.
use super::*;

/// A call with nothing beside it is a call of nothing. What is no object can't be read, and only that is told.
#[test]
fn arguments_that_cannot_be_read_are_told_from_none() {
    for nothing in ["", " ", "null", "{}"] {
        assert_eq!(given(nothing), Some(json!({})), "{nothing:?}");
    }
    assert_eq!(given(r#"{"id":"t-1"}"#), Some(json!({"id": "t-1"})));
    for unread in [r#"{"id":"t-"#, "kitchen", "[1]", "7"] {
        assert_eq!(given(unread), None, "{unread:?}");
    }
}
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the door does with an ask, by its message.
const WORDS: &str = "words";
const HALF: &str = "half";
const NOTHING: &str = "nothing";
const SLOW: &str = "slow";
/// Its head a second late: in time at the relay's nearer server ([`NEAR_HEAD_WITHIN`]).
const A_SECOND_LATE: &str = "a-second-late";
const FINISH_AT_LIMIT: &str = "finish-at-limit";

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
                        if said.contains(A_SECOND_LATE) {
                            tokio::time::sleep(Duration::from_secs(1)).await;
                        }
                        if said.contains(SLOW) {
                            let past = THERE_AFTER + THERE_WITHIN + Duration::from_millis(500);
                            tokio::time::sleep(past).await;
                        }
                        let head = http::Response::new(());
                        let mut out = answer.send_response(head, false).unwrap();
                        let words = "data: {\"choices\":[{\"delta\":{\"content\":\"Yes.\"}}]}\n\n";
                        out.send_data(words.into(), false).unwrap();
                        if said.contains(FINISH_AT_LIMIT) {
                            let finish = "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n";
                            out.send_data(finish.into(), false).unwrap();
                        }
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

/// `pai-cloud` says that the relay, asked at `read_us`, has a nearer server at `port`.
fn says(near: &Near, port: Option<u16>, read_us: u64) {
    let now = pai_msgs::RelayNear {
        read_us,
        chat: port.map(|port| format!("http://127.0.0.1:{port}/v1")),
        ..Default::default()
    };
    near.told(near::Service::Chat, &now);
}

/// A model at `port` that follows what is said, and where that is said.
fn follows(port: u16) -> (ChatModel, Near) {
    let (model, near) = (over_http2(port), Near::default());
    model.follow(near.clone());
    (model, near)
}

/// The relay names a nearer server: the asks and the warming go there, over one connection, and to
/// the model's own address again once it names none.
#[tokio::test]
async fn a_nearer_server_is_asked_while_the_relay_names_one() {
    let ((own, own_came), (there, there_came)) = (door().await, door().await);
    let (model, near) = follows(own);
    says(&near, Some(there), 1);
    model.warm().await;
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    // Said again every few seconds: the connection stays.
    says(&near, Some(there), 1);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    let came = || {
        (
            own_came.load(Ordering::SeqCst),
            there_came.load(Ordering::SeqCst),
        )
    };
    assert_eq!(came(), (0, 1));
    says(&near, None, 2);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(came(), (1, 1));
}

/// Nobody answers there: the same ask is answered at the model's own address, and those after it go past the nearer one.
#[tokio::test]
async fn a_nearer_server_that_fails_costs_one_ask_and_no_answer() {
    let ((own, _), (there, there_came)) = (door().await, door().await);
    let gone = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead = gone.local_addr().unwrap().port();
    drop(gone);
    let (model, near) = follows(own);
    says(&near, Some(dead), 1);
    assert!(model.there().is_some());
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert!(model.there().is_none());
    // The warming finds it dead before the line ends.
    let (warmed, near_it) = follows(own);
    says(&near_it, Some(dead), 1);
    warmed.warm().await;
    assert!(warmed.there().is_none());
    // Another server is another try.
    says(&near, Some(there), 2);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(there_came.load(Ordering::SeqCst), 1);
}

/// How a nearer server fails that takes the connection.
#[derive(Clone, Copy, Debug)]
enum Fault {
    Status(u16),
    NoHead,
    BreaksOff,
    Cut,
    StandsStill,
}

/// A door whose every answer fails so.
async fn faulty(fault: Fault) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut asks = h2::server::handshake(stream).await.unwrap();
                // Kept: one let go is reset.
                let mut held = Vec::new();
                while let Some(Ok((_, mut answer))) = asks.accept().await {
                    let status = match fault {
                        Fault::Status(status) => status,
                        Fault::NoHead => {
                            held.push((Some(answer), None));
                            continue;
                        }
                        _ => 200,
                    };
                    let head = http::Response::builder().status(status).body(()).unwrap();
                    let over = matches!(fault, Fault::Status(_));
                    let mut out = answer.send_response(head, over).unwrap();
                    if over {
                        continue;
                    }
                    let half = "data: {\"choices\":[{\"delta\":{\"content\":\"Ye\"}}]}\n\n";
                    out.send_data(half.into(), matches!(fault, Fault::Cut))
                        .unwrap();
                    match fault {
                        // Once its first words are out: a reset takes back what still waits.
                        Fault::BreaksOff => drop(tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(100)).await;
                            out.send_reset(h2::Reason::INTERNAL_ERROR);
                        })),
                        Fault::StandsStill => held.push((None, Some(out))),
                        _ => {}
                    }
                }
            });
        }
    });
    port
}

/// One that fails before it answers costs nothing but time: the same ask is answered at the model's
/// own address. What the relay itself says of an ask, as a limit, it would say there too.
#[tokio::test]
async fn a_nearer_server_that_refuses_or_says_nothing_gives_way_at_once() {
    use Fault::{NoHead, Status};
    let (own, _) = door().await;
    let away = [500, 502, 503, 401, 403, 404].map(Status);
    for fault in away.into_iter().chain([NoHead]) {
        let (model, near) = follows(own);
        says(&near, Some(faulty(fault).await), 1);
        let within = Duration::from_millis(300);
        assert!(model.nearer().is_some());
        model.nearest().chat.as_mut().unwrap().1.head_within = within;
        assert_eq!(all(ask(&model, WORDS)).await, whole(), "{fault:?}");
        assert!(model.there().is_none(), "{fault:?}");
    }
    for status in [400, 429] {
        let (model, near) = follows(own);
        says(&near, Some(faulty(Status(status)).await), 1);
        let said = vec![Piece::Failed(format!("status {status}"))];
        assert_eq!(all(ask(&model, WORDS)).await, said);
        assert!(model.nearer().is_some(), "{status}");
    }
}

/// One question it was silent to doesn't send all that follow the longer way until the relay has been asked again: it is asked
/// beside the next one, which waits for nothing, and has the one after that (29 Dec: eleven of twelve times the model behind
/// both addresses was silent, and for up to ten minutes every question went the longer way).
#[tokio::test]
async fn a_nearer_server_that_was_silent_once_is_asked_again_as_soon_as_it_answers() {
    let ((own, _), (there, asks, silent)) = (door().await, door_that_is_shut(None).await);
    let (model, near) = follows(own);
    says(&near, Some(there), 1);
    let within = Duration::from_millis(1_500);
    let nearer = model.nearer().unwrap();
    model.nearest().chat.as_mut().unwrap().1.head_within = within;
    let idle = || !nearer.out.asked.load(Ordering::SeqCst);
    let came = || asks.load(Ordering::SeqCst);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    let asked = std::time::Instant::now();
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert!(asked.elapsed() < within, "nobody waits for it twice");
    until(|| came() == 2).await;
    until(idle).await;
    assert!(model.there().is_none(), "silent still");
    silent.store(false, Ordering::SeqCst);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    until(|| came() == 3).await;
    until(|| model.there().is_some()).await;
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(came(), 4, "on the same reading of the relay");
}

/// A connection lost once, or a refusal, is over with the first answer after it, as a silence is (31 Dec, 21:07: one lost
/// connection, and 296 questions in nine and a half minutes went the longer way).
#[tokio::test]
async fn a_nearer_server_that_lost_a_connection_or_refused_once_is_asked_again_as_soon_as_it_answers()
 {
    // Shut, and there again at the same address.
    let gone = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead = gone.local_addr().unwrap().port();
    drop(gone);
    let ((own, _), (there, _)) = (door().await, door().await);
    let (model, near) = follows(own);
    says(&near, Some(dead), 1);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert!(model.there().is_none(), "no connection");
    tokio::spawn(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", dead))
            .await
            .unwrap();
        while let Ok((mut from, _)) = listener.accept().await {
            let mut to = tokio::net::TcpStream::connect(("127.0.0.1", there))
                .await
                .unwrap();
            tokio::spawn(async move {
                let _ = tokio::io::copy_bidirectional(&mut from, &mut to).await;
            });
        }
    });
    let by = std::time::Instant::now() + Duration::from_secs(10);
    while model.there().is_none() {
        assert!(
            std::time::Instant::now() < by,
            "on the same reading of the relay"
        );
        assert_eq!(all(ask(&model, WORDS)).await, whole());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let ((own, _), (shut, asks, refuses)) = (door().await, door_that_is_shut(Some(503)).await);
    let (model, near) = follows(own);
    says(&near, Some(shut), 1);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert!(model.there().is_none(), "refused");
    refuses.store(false, Ordering::SeqCst);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    until(|| model.there().is_some()).await;
    assert_eq!(asks.load(Ordering::SeqCst), 2);
}

/// Silent to one question, and it has answered another since that was asked: it is there, and nothing goes past it.
#[tokio::test]
async fn a_nearer_server_that_answers_others_keeps_its_place() {
    let ((own, own_came), (there, asks, silent)) = (door().await, door_that_is_shut(None).await);
    let (model, near) = follows(own);
    says(&near, Some(there), 1);
    assert!(model.nearer().is_some());
    model.nearest().chat.as_mut().unwrap().1.head_within = Duration::from_millis(600);
    let lost = ask(&model, WORDS);
    until(|| asks.load(Ordering::SeqCst) == 1).await;
    silent.store(false, Ordering::SeqCst);
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    assert_eq!(own_came.load(Ordering::SeqCst), 0);
    assert_eq!(all(lost).await, whole(), "at the relay's own address");
    assert_eq!(own_came.load(Ordering::SeqCst), 1);
    assert!(model.there().is_some());
}

/// A nearer server that lets nobody in, without a word, and the relay's own address silent too, as in an outage of the model
/// behind both: one question finds out, and those after it are the next model's at once.
#[tokio::test]
async fn with_both_addresses_silent_one_question_waits_and_no_other() {
    let nobody_in = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ((own, own_came, _), (port, _)) = (door_that_is_shut(None).await, door().await);
    let within = Duration::from_millis(700);
    let (first, near) = (named("first", own).head_within(within), Near::default());
    first.follow(near.clone());
    let first = first.then(named("next", port));
    says(&near, Some(nobody_in.local_addr().unwrap().port()), 1);
    assert!(first.nearer().is_some());
    first.nearest().chat.as_mut().unwrap().1.head_within = within;
    let by_next = vec!["next".to_owned()];
    let asked = std::time::Instant::now();
    assert_eq!(answered_by(&first).await, (whole(), by_next.clone()));
    assert!(asked.elapsed() >= within * 2, "one at each");
    assert!(first.is_out() && first.there().is_none());
    for _ in 0..3 {
        let asked = std::time::Instant::now();
        assert_eq!(answered_by(&first).await, (whole(), by_next.clone()));
        assert!(asked.elapsed() < within);
    }
    assert!(
        own_came.load(Ordering::SeqCst) <= 2,
        "one at a time beside them"
    );
}

/// A dead nearer server holds a line for [`NEAR_HEAD_WITHIN`], not for the 4 s a person's own model has: then the relay's own
/// address is asked (#13112, 31 Dec: headers at 5812 ms). One that begins within it is the one that answers.
#[tokio::test]
async fn a_nearer_server_has_its_own_head_bound() {
    let (own, own_came) = door().await;
    let (model, near) = follows(own);
    says(&near, Some(faulty(Fault::NoHead).await), 1);
    let asked = std::time::Instant::now();
    assert_eq!(all(ask(&model, WORDS)).await, whole());
    let took = asked.elapsed();
    assert!(took >= NEAR_HEAD_WITHIN, "{took:?}");
    assert!(took < NEAR_HEAD_WITHIN + Duration::from_secs(1), "{took:?}");
    assert_eq!(own_came.load(Ordering::SeqCst), 1);

    let ((own, own_came), (there, there_came)) = (door().await, door().await);
    let (model, near) = follows(own);
    says(&near, Some(there), 1);
    let asked = std::time::Instant::now();
    assert_eq!(all(ask(&model, A_SECOND_LATE)).await, whole());
    assert!(asked.elapsed() >= Duration::from_secs(1));
    assert_eq!(
        own_came.load(Ordering::SeqCst),
        0,
        "the nearer one answered in time"
    );
    assert_eq!(there_came.load(Ordering::SeqCst), 1);
    assert!(model.there().is_some());
}

/// Silent for good, with the relay's own address there: three questions one after the other, and one of them waits.
#[tokio::test]
async fn a_nearer_server_that_never_answers_keeps_one_question_waiting() {
    let (own, _) = door().await;
    let (model, near) = follows(own);
    says(&near, Some(faulty(Fault::NoHead).await), 1);
    let within = Duration::from_millis(700);
    assert!(model.nearer().is_some());
    model.nearest().chat.as_mut().unwrap().1.head_within = within;
    for waits in [true, false, false] {
        let asked = std::time::Instant::now();
        assert_eq!(all(ask(&model, WORDS)).await, whole());
        assert_eq!(asked.elapsed() >= within, waits);
    }
}

/// One that begins an answer and doesn't end it loses that answer, and keeps its place.
#[tokio::test]
async fn a_nearer_server_that_breaks_off_loses_one_answer() {
    let (own, _) = door().await;
    for (fault, why) in [(Fault::BreaksOff, "stream"), (Fault::Cut, "cut")] {
        let (model, near) = follows(own);
        says(&near, Some(faulty(fault).await), 1);
        let said = vec![Piece::Text("Ye".into()), Piece::Failed(why.into())];
        assert_eq!(all(ask(&model, WORDS)).await, said, "{fault:?}");
        assert!(
            model.there().is_some(),
            "{fault:?}: it had begun, so it's there"
        );
        assert_eq!(
            all(ask(&model, WORDS)).await,
            said,
            "{fault:?}: the next goes there"
        );
    }
}

/// The same for one that stands still with the answer begun: `NEXT_WITHIN`, in real time.
#[tokio::test]
async fn a_nearer_server_that_stands_still_loses_one_answer() {
    let (own, _) = door().await;
    let (model, near) = follows(own);
    says(&near, Some(faulty(Fault::StandsStill).await), 1);
    let mut said = ask(&model, WORDS);
    assert_eq!(said.recv().await, Some(Piece::Text("Ye".into())));
    assert!(matches!(said.recv().await, Some(Piece::Failed(_))));
    assert!(model.there().is_some(), "it had begun, so it's there");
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
        ChatModel::new(route, "k").unwrap().is_the_talks()
    };
    assert!(at(&format!(
        "https://{RELAY_HOST}/api/v1/ai/v1/deepseek/chat/completions"
    )));
    // Our Qwen stands on the relay too, on a route of its own.
    assert!(!at(&format!(
        "https://{RELAY_HOST}/api/v1/ai/v1/qwen/v1/chat/completions"
    )));
    assert!(!at("https://api.example.com/v1/chat/completions"));
    assert!(!at(&format!(
        "https://{RELAY_HOST}.example.com/v1/chat/completions"
    )));
}

/// A model called `name` at `port`.
fn named(name: &str, port: u16) -> ChatModel {
    let mut model = over_http2(port);
    model.route = Arc::new(Route {
        model: name.into(),
        ..Route::clone(&model.route)
    });
    model
}

/// What `model` answers, and who took the question.
async fn answered_by(model: &ChatModel) -> (Vec<Piece>, Vec<String>) {
    let by = By::default();
    let pieces = model.ask_telling(Ask::line("s", WORDS, Vec::new()), by.taken());
    (all(pieces).await, by.models())
}

/// Two models on the relay and one nearer server: it stands for the first one's route. What it refuses goes to the next one
/// at that one's own address, never there.
#[tokio::test]
async fn a_nearer_server_is_the_first_models_alone() {
    let ((own, _), (behind, came)) = (door().await, door().await);
    let (first, near) = (named("first", own), Near::default());
    first.follow(near.clone());
    let first = first.then(named("next", behind));
    says(&near, Some(faulty(Fault::Status(400)).await), 1);
    let (pieces, by) = answered_by(&first).await;
    assert_eq!(pieces, whole());
    assert_eq!(by, ["next"]);
    assert_eq!(came.load(Ordering::SeqCst), 1);
    let next = first.behind().unwrap();
    assert!(first.nearer().is_some() && next.nearer().is_none());
    assert_eq!(first.reach().await, Ok(400), "asked where an ask goes");
}

/// Whatever the first refuses, or says nothing to, the next one is asked the same, and so is the question after it.
#[tokio::test]
async fn a_model_that_gives_no_answer_gives_way_to_the_next_for_one_question() {
    use Fault::{NoHead, Status};
    let (port, came) = door().await;
    let refused = [400, 401, 402, 403, 404, 429, 500, 503].map(Status);
    for (n, fault) in refused.into_iter().chain([NoHead]).enumerate() {
        let first = named("first", faulty(fault).await).then(named("next", port));
        let first = first.head_within(Duration::from_millis(300));
        for _ in 0..2 {
            let took = vec!["next".to_owned()];
            assert_eq!(answered_by(&first).await, (whole(), took), "{fault:?}");
        }
        assert_eq!(
            came.load(Ordering::SeqCst),
            n + 1,
            "{fault:?}: one connection"
        );
    }
    let (well, _) = door().await;
    let first = named("first", well).then(named("next", port));
    let took = vec!["first".to_owned()];
    assert_eq!(answered_by(&first).await, (whole(), took));
}

/// A door that refuses for as long as it is told to: how often it was asked, and whether it refuses.
async fn door_that_refuses() -> (u16, Arc<AtomicUsize>, Arc<AtomicBool>) {
    door_that_is_shut(Some(402)).await
}

/// The same, which while it is shut answers with the status `with`, or not at all.
async fn door_that_is_shut(with: Option<u16>) -> (u16, Arc<AtomicUsize>, Arc<AtomicBool>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (asks, refuses) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicBool::new(true)),
    );
    let (count, shut) = (asks.clone(), refuses.clone());
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (count, shut) = (count.clone(), shut.clone());
            tokio::spawn(async move {
                let mut asked = h2::server::handshake(stream).await.unwrap();
                // Kept: one let go is reset.
                let mut held = Vec::new();
                while let Some(Ok((_, mut answer))) = asked.accept().await {
                    count.fetch_add(1, Ordering::SeqCst);
                    let shut = shut.load(Ordering::SeqCst);
                    let status = if shut { with } else { Some(200) };
                    let Some(status) = status else {
                        held.push(answer);
                        continue;
                    };
                    let mut head = http::Response::new(());
                    *head.status_mut() = http::StatusCode::from_u16(status).unwrap();
                    let mut out = answer.send_response(head, shut).unwrap();
                    if !shut {
                        let words = "data: {\"choices\":[{\"delta\":{\"content\":\"Yes.\"}}]}\n\ndata: [DONE]\n\n";
                        let _ = out.send_data(words.into(), true);
                    }
                }
            });
        }
    });
    (port, asks, refuses)
}

/// Refused at first: the next answer is waited for past each refusal, and is there with the first one that is none.
#[tokio::test]
async fn the_next_answer_is_the_first_that_is_no_refusal() {
    let (port, asks, refuses) = door_that_refuses().await;
    let model = over_http2(port);
    let mut answer = std::pin::pin!(model.next_answer());
    assert!(matches!(
        all(ask(&model, WORDS)).await[..],
        [Piece::Failed(_)]
    ));
    let soon = Duration::from_millis(50);
    assert!(tokio::time::timeout(soon, &mut answer).await.is_err());
    refuses.store(false, Ordering::SeqCst);
    // One of its clones, as each question has its own. Out, it asks by itself whether it is back.
    let clone = model.clone();
    let mut said = all(ask(&clone, WORDS)).await;
    let by = std::time::Instant::now() + Duration::from_secs(10);
    while said != whole() {
        assert!(std::time::Instant::now() < by, "{said:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
        said = all(ask(&clone, WORDS)).await;
    }
    tokio::time::timeout(Duration::from_secs(5), answer)
        .await
        .expect("it answers by now");
    assert!(asks.load(Ordering::SeqCst) >= 2);
}

/// Until `there`, for as long as a test may take.
async fn until(there: impl Fn() -> bool) {
    let by = std::time::Instant::now() + Duration::from_secs(10);
    while !there() {
        assert!(std::time::Instant::now() < by);
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// A refusal is kept: the next question goes to the next model at once, and the first is asked beside it whether it still
/// refuses. As it takes one again, the question after that is its own. A judge that has it alone, and another behind it of
/// its own, is told so at once.
#[tokio::test]
async fn a_model_that_refuses_is_passed_by_until_it_takes_a_question_again() {
    let ((shut, asks, refuses), (port, _)) = (door_that_refuses().await, door().await);
    let first = named("first", shut).then(named("next", port));
    let judge = first.clone().alone().at_temperature(0.0);
    let (by_next, by_first) = (vec!["next".to_owned()], vec!["first".to_owned()]);
    let idle = || !first.out.asked.load(Ordering::SeqCst);
    assert_eq!(first.name(), "first");
    assert_eq!(answered_by(&first).await, (whole(), by_next.clone()));
    assert_eq!(
        (asks.load(Ordering::SeqCst), first.name()),
        (1, "next".to_owned())
    );
    let before = vec![Piece::Failed("refused before".into())];
    assert_eq!(answered_by(&judge).await, (before, Vec::new()));
    until(idle).await;
    assert_eq!(asks.load(Ordering::SeqCst), 2);
    refuses.store(false, Ordering::SeqCst);
    assert_eq!(answered_by(&first).await, (whole(), by_next));
    until(idle).await;
    assert_eq!(asks.load(Ordering::SeqCst), 3);
    assert_eq!(answered_by(&judge).await, (whole(), by_first.clone()));
    assert_eq!(answered_by(&first).await, (whole(), by_first));
}

/// Silence is kept as a refusal is: whoever asks next doesn't wait for it once more, and it is asked beside their answer whether
/// it is there again (29 Dec: 83 asks in four minutes each waited 8 s for the same silence).
#[tokio::test]
async fn a_model_that_was_silent_keeps_nobody_waiting_until_it_answers_again() {
    let ((shut, asks, silent), (port, _)) = (door_that_is_shut(None).await, door().await);
    let within = Duration::from_millis(1_500);
    let first = named("first", shut).then(named("next", port));
    let first = first.head_within(within);
    let judge = first.clone().alone().at_temperature(0.0);
    let (by_next, by_first) = (vec!["next".to_owned()], vec!["first".to_owned()]);
    let idle = || !first.out.asked.load(Ordering::SeqCst);
    let asked = std::time::Instant::now();
    assert_eq!(answered_by(&first).await, (whole(), by_next.clone()));
    assert!(asked.elapsed() >= within, "somebody finds out");
    let asked = std::time::Instant::now();
    assert_eq!(answered_by(&first).await, (whole(), by_next.clone()));
    let before = vec![Piece::Failed("silent before".into())];
    assert_eq!(answered_by(&judge).await, (before, Vec::new()));
    assert!(asked.elapsed() < within, "nobody waits after them");
    until(idle).await;
    assert_eq!(asks.load(Ordering::SeqCst), 2, "one asks beside them");
    assert!(first.is_out(), "silent still");
    silent.store(false, Ordering::SeqCst);
    assert_eq!(answered_by(&first).await, (whole(), by_next));
    until(idle).await;
    assert_eq!(answered_by(&judge).await, (whole(), by_first.clone()));
    assert_eq!(answered_by(&first).await, (whole(), by_first));
}

/// One question lost while others were answered says nothing of the next: whoever answered since it was asked is there.
#[tokio::test]
async fn a_question_lost_beside_others_that_were_answered_is_no_silence() {
    let ((lost, asks, silent), (port, _)) = (door_that_is_shut(None).await, door().await);
    let first = named("first", lost).then(named("next", port));
    let first = first.head_within(Duration::from_millis(600));
    let one = first.clone();
    let one = tokio::spawn(async move { answered_by(&one).await });
    until(|| asks.load(Ordering::SeqCst) == 1).await;
    silent.store(false, Ordering::SeqCst);
    let by_first = vec!["first".to_owned()];
    assert_eq!(answered_by(&first).await, (whole(), by_first.clone()));
    assert_eq!(one.await.unwrap(), (whole(), vec!["next".to_owned()]));
    assert!(!first.is_out());
    assert_eq!(answered_by(&first).await, (whole(), by_first));
}

/// Its word on one question says nothing of the next. With nobody else to ask it is asked each time.
#[tokio::test]
async fn only_a_refusal_to_be_asked_is_kept_and_only_beside_another() {
    let (port, _) = door().await;
    for fault in [Fault::Status(400), Fault::Status(429)] {
        let first = named("first", faulty(fault).await).then(named("next", port));
        let first = first.head_within(Duration::from_millis(300));
        assert_eq!(answered_by(&first).await.0, whole(), "{fault:?}");
        assert!(!first.is_out(), "{fault:?}");
    }
    let (shut, asks, refuses) = door_that_refuses().await;
    for only in [named("first", shut), named("first", shut).alone()] {
        refuses.store(true, Ordering::SeqCst);
        let before = asks.load(Ordering::SeqCst);
        assert_eq!(
            answered_by(&only).await.0,
            [Piece::Failed("status 402".into())]
        );
        refuses.store(false, Ordering::SeqCst);
        assert_eq!(answered_by(&only).await.0, whole());
        assert_eq!(asks.load(Ordering::SeqCst), before + 2);
    }
}

/// A word of the answer is out: another's beside it would be a second answer.
#[tokio::test]
async fn an_answer_begun_is_not_asked_of_the_next() {
    let (port, came) = door().await;
    for (fault, why) in [(Fault::BreaksOff, "stream"), (Fault::Cut, "cut")] {
        let first = named("first", faulty(fault).await).then(named("next", port));
        let said = vec![Piece::Text("Ye".into()), Piece::Failed(why.into())];
        let took = vec!["first".to_owned()];
        assert_eq!(answered_by(&first).await, (said, took), "{fault:?}");
    }
    assert_eq!(came.load(Ordering::SeqCst), 0);
}

/// With both out the reason told is the last one's. The same model at the same address isn't asked twice.
#[tokio::test]
async fn with_nobody_left_to_ask_the_question_fails() {
    let (first, next) = (
        faulty(Fault::Status(403)).await,
        faulty(Fault::Status(503)).await,
    );
    let both = named("first", first).then(named("next", next));
    let failed = |why: &str| (vec![Piece::Failed(why.into())], Vec::new());
    assert_eq!(answered_by(&both).await, failed("status 503"));
    let alone = named("first", first).then(named("first", first));
    assert!(alone.next.is_none());
    assert_eq!(answered_by(&alone).await, failed("status 403"));
}

/// The one behind is asked as warmly as the first, and with its own fields.
#[test]
fn the_next_is_asked_at_the_same_temperature_and_in_its_own_way() {
    let mut next = named("next", 1);
    let mut route = Route::clone(&next.route);
    (route.extra).insert("reasoning_effort".into(), json!("none"));
    next.route = Arc::new(route);
    let first = named("first", 2).then(next).at_temperature(0.0);
    let body = |model: &ChatModel| model.body(&Ask::line("s", WORDS, Vec::new()));
    let (first, next) = (body(&first), body(first.next.as_ref().unwrap()));
    assert_eq!(
        (&first["temperature"], &next["temperature"]),
        (&json!(0.0), &json!(0.0))
    );
    assert_eq!(
        (&first["model"], &next["model"]),
        (&json!("first"), &json!("next"))
    );
    assert_eq!(first.get("reasoning_effort"), None);
    assert_eq!(next["reasoning_effort"], "none");
    assert_eq!(first["messages"], next["messages"]);
}

/// A function the server keeps for itself has its other name in all it is given, and ours again in the call it makes. Where
/// it isn't offered nothing is changed.
#[test]
fn a_function_the_server_keeps_for_itself_has_another_name_there() {
    let manner = Manner {
        names: [("web_search".to_owned(), "look_up_web".to_owned())].into(),
        ..Manner::default()
    };
    let model = named("next", 1).in_the_manner(manner);
    let tool = |name: &str| json!({"type": "function", "function": {"name": name}});
    let mut ask = Ask::line(
        "You call web_search.",
        WORDS,
        vec![tool("web_search"), tool("see")],
    );
    (ask.messages).push(json!({"role": "assistant", "tool_calls": [tool("web_search")]}));
    let body = model.body(&ask);
    assert!(!body.to_string().contains("web_search"), "{body}");
    assert_eq!(body["messages"][0]["content"], "You call look_up_web.");
    assert_eq!(body["tools"], json!([tool("look_up_web"), tool("see")]));
    let call = |name: &str| Call {
        id: "c".into(),
        name: name.into(),
        args: json!({}),
    };
    let made = Piece::Calls(vec![call("see"), call("look_up_web")]);
    let read = Piece::Calls(vec![call("see"), call("web_search")]);
    assert_eq!(model.in_our_names(made), read);
    let none = Ask::line("You call web_search.", WORDS, Vec::new());
    let content = &model.body(&none)["messages"][0]["content"];
    assert_eq!(content, "You call web_search.");
}

/// Whether a model is asked what its words left undone goes by who answered, not by who is asked first.
#[test]
fn who_answered_says_whether_it_looks_back() {
    let quiet = Manner {
        no_look_back: true,
        ..Manner::default()
    };
    let first = named("first", 2).then(named("next", 1).in_the_manner(quiet));
    assert!(first.looks_back("first"));
    assert!(!first.looks_back("next"));
    assert!(first.looks_back(""));
}

/// Its line's word stands on a row of its own behind the last thing said, beside a picture too, and only where functions are
/// offered: the judge's questions stay as they are.
#[test]
fn what_stands_behind_the_last_thing_said() {
    let manner = Manner {
        behind: Some("/no_think".into()),
        ..Manner::default()
    };
    let model = named("next", 1).in_the_manner(manner);
    let tool = json!({"type": "function", "function": {"name": "see"}});
    let mut ask = Ask::line("s", WORDS, vec![tool]);
    (ask.messages).push(json!({"role": "assistant", "content": "Yes."}));
    let content = |ask: &Ask, n: usize| model.body(ask)["messages"][n]["content"].clone();
    assert_eq!(content(&ask, 1), format!("{WORDS}\n/no_think"));
    assert_eq!(
        (content(&ask, 0), content(&ask, 2)),
        (json!("s"), json!("Yes."))
    );
    let picture = json!({"type": "image_url", "image_url": {"url": "data:"}});
    (ask.messages).push(json!({"role": "user", "content": [picture]}));
    let row = json!({"type": "text", "text": "\n/no_think"});
    assert_eq!(content(&ask, 3), json!([picture, row]));
    assert_eq!(content(&ask, 1), WORDS);
    ask.tools.clear();
    assert_eq!(content(&ask, 3), json!([picture]));
}

/// A door over HTTP/2 whose answer begins with `first` and then has `again` in it without end, but for an ask with
/// [`WORDS`], answered whole after a while: its port, how many connections came, and told as an ask is let go of.
async fn door_that_never_ends(
    first: &'static str,
    again: &'static str,
) -> (u16, Arc<AtomicUsize>, Arc<tokio::sync::Notify>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let came = Arc::new(AtomicUsize::new(0));
    let let_go = Arc::new(tokio::sync::Notify::new());
    let (count, tells) = (came.clone(), let_go.clone());
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            count.fetch_add(1, Ordering::SeqCst);
            let tells = tells.clone();
            tokio::spawn(async move {
                let mut asks = h2::server::handshake(stream).await.unwrap();
                while let Some(Ok((asked, mut answer))) = asks.accept().await {
                    let tells = tells.clone();
                    tokio::spawn(async move {
                        let mut body = asked.into_body();
                        let mut said = Vec::new();
                        while let Some(Ok(more)) = body.data().await {
                            said.extend_from_slice(&more);
                        }
                        let whole = String::from_utf8(said).unwrap().contains(WORDS);
                        let head = http::Response::new(());
                        let mut out = answer.send_response(head, false).unwrap();
                        if whole {
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            let words = "data: {\"choices\":[{\"delta\":{\"content\":\"Yes.\"}}]}\n\ndata: [DONE]\n\n";
                            let _ = out.send_data(words.into(), true);
                            return;
                        }
                        let _ = out.send_data(first.into(), false);
                        loop {
                            tokio::select! {
                                biased;
                                _ = std::future::poll_fn(|cx| out.poll_reset(cx)) => break,
                                () = tokio::time::sleep(Duration::from_millis(5)) => {
                                    let _ = out.send_data(again.into(), false);
                                }
                            }
                        }
                        tells.notify_one();
                    });
                }
            });
        }
    });
    (port, came, let_go)
}

const THINKS: &str = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hm\"}}]}\n\n";
const SAYS: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"Yes.\"}}]}\n\n";

/// It thought for as long as the model wrote, up to 42 minutes, with nobody waiting (27 Dec).
#[tokio::test]
async fn an_answer_that_only_thinks_ends_as_nobody_waits_for_it_and_takes_no_other_along() {
    let (port, came, let_go) = door_that_never_ends(THINKS, THINKS).await;
    let model = over_http2(port);
    let thinks = ask(&model, HALF);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let other = ask(&model, WORDS);
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(thinks);
    let ended = tokio::time::timeout(Duration::from_millis(100), let_go.notified()).await;
    assert!(ended.is_ok(), "read on with nobody there");
    assert_eq!(all(other).await, whole());
    assert_eq!(came.load(Ordering::SeqCst), 1);
}

/// Whoever wants one word lets go at the first: the rest is read for as long as an end takes, and no longer.
#[tokio::test]
async fn an_answer_that_thinks_on_after_its_word_ends_too() {
    let (port, _, let_go) = door_that_never_ends(SAYS, THINKS).await;
    let mut pieces = ask(&over_http2(port), HALF);
    assert_eq!(pieces.recv().await, Some(Piece::Text("Yes.".into())));
    drop(pieces);
    let within = BODY_END_WITHIN + Duration::from_secs(1);
    let ended = tokio::time::timeout(within, let_go.notified()).await;
    assert!(ended.is_ok(), "read on with nobody there");
}

/// Some questions nobody gives up: they end at what their answer can be at most.
#[tokio::test]
async fn an_answer_longer_than_it_can_be_is_none_and_ends() {
    for (first, had) in [(THINKS, vec![]), (SAYS, vec![Piece::Text("Yes.".into())])] {
        let (port, _, let_go) = door_that_never_ends(first, THINKS).await;
        let asked = Ask {
            most: Some(20),
            ..Ask::line("s", HALF, Vec::new())
        };
        let pieces = all(over_http2(port).ask(asked)).await;
        let_go.notified().await;
        let too_long = Piece::Failed(TOO_LONG.into());
        assert_eq!(pieces, [had, vec![too_long]].concat());
    }
}

/// Cut by the service at its length, a call's arguments are half there: it isn't given on with none.
#[tokio::test]
async fn a_call_cut_at_the_answers_length_is_not_given_on() {
    const CUT: &str = concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c\",\"function\":",
        "{\"name\":\"light\",\"arguments\":\"{\\\"to\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\n",
        "data: [DONE]\n\n"
    );
    let (port, _, _) = door_that_never_ends(CUT, THINKS).await;
    let pieces = all(ask(&over_http2(port), HALF)).await;
    assert_eq!(pieces, [Piece::Failed(TOO_LONG.into())]);
}

/// Our Qwen tells how many tokens a question took only where it is asked to. A person's own service isn't asked: it may
/// refuse a field it doesn't know.
#[test]
fn only_the_lamps_own_service_is_asked_how_many_tokens_it_took() {
    let model = over_http2(1);
    let asked = Ask::line("s", WORDS, Vec::new());
    assert_eq!(model.body(&asked).get("stream_options"), None);
    let model = model.the_lamps_own();
    assert_eq!(
        model.body(&asked)["stream_options"],
        json!({"include_usage": true})
    );
}

/// What is new at every line stands behind the functions, or they are read anew each time: no word of it is lost or moved,
/// and the lines come after. A person's own service may refuse a second system message.
#[test]
fn what_moves_from_line_to_line_stands_behind_the_functions() {
    let system = |text: &str| json!({"role": "system", "content": text});
    let line = json!({"role": "user", "content": WORDS});
    let who = "You are Lamp, größer than you look.";
    let mut asked = Ask::line(&format!("{who}\n\nIt is ten."), WORDS, Vec::new());
    let whole = json!([system(&format!("{who}\n\nIt is ten.")), line]);
    let (theirs, ours) = (over_http2(1), over_http2(1).the_lamps_own());
    assert_eq!(ours.body(&asked)["messages"], whole);
    asked.stays = who.len();
    assert_eq!(
        ours.body(&asked)["messages"],
        json!([system(who), system("It is ten."), line])
    );
    assert_eq!(theirs.body(&asked)["messages"], whole);
    // Nothing behind it, or no place to cut at: it stays whole.
    for stays in [
        asked.messages[0]["content"].as_str().unwrap().len(),
        17,
        9_999,
    ] {
        asked.stays = stays;
        assert_eq!(ours.body(&asked)["messages"], whole, "{stays}");
    }
}

/// The count comes in a chunk of its own, after the one that says why the answer stopped: that is no part of the answer.
#[tokio::test]
async fn the_count_of_tokens_after_the_answer_leaves_the_answer_as_it_is() {
    const COUNTED: &str = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"yes\"}}],\"usage\":null}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":null}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":1}}\n\n",
        "data: [DONE]\n\n"
    );
    let (port, _, _) = door_that_never_ends(COUNTED, THINKS).await;
    let pieces = all(ask(&over_http2(port), HALF)).await;
    assert_eq!(pieces, [Piece::Text("yes".into()), Piece::Done]);
    // Nor does it make an answer that is as long as it can be a longer one.
    let (port, _, _) = door_that_never_ends(COUNTED, THINKS).await;
    let asked = Ask {
        most: Some(3),
        ..Ask::line("s", HALF, Vec::new())
    };
    let pieces = all(over_http2(port).ask(asked)).await;
    assert_eq!(pieces, [Piece::Text("yes".into()), Piece::Done]);
}

/// The lamp's own service is told the most; a person's own is held to it here alone, as services differ in the name.
#[test]
fn only_the_lamps_own_service_is_told_how_long_an_answer_can_be() {
    let model = over_http2(1);
    let asked = Ask::line("s", WORDS, Vec::new()).of("a test", A_WORD);
    assert_eq!(model.body(&asked).get("max_tokens"), None);
    let model = model.the_lamps_own();
    assert_eq!(
        model.body(&asked)["max_tokens"],
        json!(THOUGHT_ABOUT + A_WORD)
    );
    // More than the service takes: it would refuse the question.
    let talk = Ask::line("s", WORDS, Vec::new()).of("a test", A_TALK);
    assert_eq!(model.body(&talk).get("max_tokens"), None);
    let unsaid = Ask::line("s", WORDS, Vec::new());
    assert_eq!(model.body(&unsaid).get("max_tokens"), None);
}

/// Where an answer ends our own service alone is told; to another it is asked as ever, and whoever asks reads the longer one as well.
#[test]
fn only_the_lamps_own_service_is_told_where_an_answer_ends() {
    let asked = Ask {
        ends_at: Some("\nseen:"),
        ..Ask::line("s", WORDS, Vec::new())
    };
    let model = over_http2(1);
    assert_eq!(model.body(&asked).get("stop"), None);
    let model = model.the_lamps_own();
    assert_eq!(model.body(&asked)["stop"], json!(["\nseen:"]));
    let other = Ask::line("s", WORDS, Vec::new());
    assert_eq!(model.body(&other).get("stop"), None);
}

/// The stop reason uses the last allowed piece. `[DONE]` crosses the limit, so the
/// client's failure must also be a failure in the journal, despite the stop reason.
#[tokio::test]
async fn a_rejected_answer_is_not_whole_in_the_journal() {
    const CHILD: &str = "PAI_MIND_JOURNAL_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let (port, _) = door().await;
        let mut question = Ask::line("s", FINISH_AT_LIMIT, Vec::new());
        question.most = Some(2);
        let answer = all(over_http2(port).ask(question)).await;
        assert_eq!(answer.last(), Some(&Piece::Failed(TOO_LONG.into())));
        return;
    }

    // Capture this request's stderr alone, even when the suite runs in parallel.
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "model::tests::a_rejected_answer_is_not_whole_in_the_journal",
            "--exact",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    let line = log
        .lines()
        .find(|line| line.contains("pai-mind: an ask: "))
        .expect("missing request timing");
    assert!(line.contains(", not whole"), "{line}");
}

/// DeepSeek's thinking is off for the talk, and on for a question that is thought about first, on the same way. Another model may
/// refuse the field, so there nobody thinks on that way.
#[test]
fn the_talks_model_thinks_first_only_where_it_is_known_how() {
    let chat = |deepseek: bool| {
        let mut extra = Map::new();
        extra.insert("thinking".into(), json!({"type": "disabled"}));
        let route = Route {
            url: "http://127.0.0.1:9/v1/chat/completions".to_owned(),
            model: "m".to_owned(),
            extra,
            deepseek,
        };
        ChatModel::new(route, "k").unwrap()
    };
    let (talks, ask) = (chat(true), Ask::line("s", "w", Vec::new()));
    let thinks = talks.clone().thinking().unwrap();
    assert_eq!(thinks.body(&ask)["thinking"]["type"], "enabled");
    assert_eq!(thinks.body(&ask)["reasoning_effort"], "low");
    assert_eq!(talks.body(&ask)["thinking"]["type"], "disabled");
    assert!(talks.body(&ask)["reasoning_effort"].is_null());
    assert!(chat(false).thinking().is_none());
}
