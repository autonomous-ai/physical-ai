use super::*;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const NEAR: &str = "https://near.example.invalid/v1";

fn said(data: Value) -> Vec<u8> {
    json!({"status": 1, "data": data}).to_string().into_bytes()
}

#[test]
fn it_is_asked_beside_the_relays_deepseek() {
    let base = crate::hermes_llm::relay_base(None);
    assert!(url(&base).ends_with("/ai/v1/relay/routes"));
}

#[test]
fn each_service_is_near_or_normal_and_an_answer_holds_as_long_as_it_says() {
    let body = said(json!({"chat": format!("{NEAR}/deepseek"), "speech": null,
        "listening": "http://plain.example", "ttl_seconds": 5}));
    let (near, holds) = read(200, &body).unwrap();
    assert_eq!(near.chat, Some(format!("{NEAR}/deepseek")));
    assert_eq!((near.speech, near.listening), (None, None));
    assert_eq!(holds, Duration::from_secs(LEAST_S));
    assert_eq!(read(200, &said(json!({}))).unwrap().1, HOLDS);
    assert_eq!(read(404, b"").unwrap(), (RelayNear::default(), HOLDS));
}

#[test]
fn any_other_answer_changes_nothing() {
    for (status, body) in [
        (401, &b""[..]),
        (500, b""),
        (200, b"no"),
        (200, b"{\"status\":0}"),
    ] {
        assert!(read(status, body).is_err(), "{status}");
    }
}

#[test]
fn the_journal_has_no_address() {
    let near = RelayNear {
        chat: Some(NEAR.into()),
        ..Default::default()
    };
    assert_eq!(
        told(&near),
        "the relay's servers: chat near, speech normal, listening normal"
    );
}

/// One asking, with the key, and what it said is on the bus.
#[tokio::test]
async fn what_the_relay_says_is_on_the_bus() {
    let dir = tempfile::tempdir().unwrap();
    let bus = pai_bus::Bus::new(dir.path()).unwrap();
    let relay = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}/v1/deepseek", relay.local_addr().unwrap());
    let reading = bus.clone();
    let mut said_aloud = Vec::new();
    let mut say = |line: &str| said_aloud.push(line.to_owned());
    let asked = async {
        let (mut stream, _) = relay.accept().await.unwrap();
        let mut head = [0; 1024];
        let n = stream.read(&mut head).await.unwrap();
        let head = String::from_utf8_lossy(&head[..n]).to_ascii_lowercase();
        assert!(head.starts_with("get /v1/relay/routes "));
        assert!(head.contains("authorization: bearer k\r\n"));
        let body = said(json!({"chat": format!("{NEAR}/deepseek")}));
        let answer = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", body.len());
        stream.write_all(answer.as_bytes()).await.unwrap();
        stream.write_all(&body).await.unwrap();
        loop {
            if let Ok(Some(message)) = reading.latest(RelayNear::TOPIC) {
                return message.parse::<RelayNear>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let near = tokio::select! {
        near = asked => near,
        () = run(Some(bus), url(&at), "k".into(), &mut say) => unreachable!(),
        () = tokio::time::sleep(Duration::from_secs(10)) => panic!("not said"),
    };
    assert_eq!(near.chat, Some(format!("{NEAR}/deepseek")));
    assert!(near.read_us > 0);
    assert_eq!(said_aloud.len(), 1);
}
