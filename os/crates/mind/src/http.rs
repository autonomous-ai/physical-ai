//! The voice's hand-over door: a loopback chat-completions endpoint (`docs/second-voice.md`,
//! "Local agent as the mind"). The voice sends the final line as one user message to
//! `POST /v1/chat/completions` with model `lamp-mind`, streaming on, and speaks the answer as it
//! streams back. One request a connection; the answer's clauses go out as server-sent events,
//! ending `[DONE]` only when the answer is whole, so a cut answer reads as cut.
use crate::{Line, MODEL_NAME, Mind, quiet};
use serde_json::{Value, json};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

/// The address the voice's adapter base points at by default (`PAI_SECOND_AGENT_URL`'s example).
pub const DEFAULT_LISTEN: &str = "127.0.0.1:18454";
/// The most a request's head may be.
pub const MOST_HEAD: usize = 16 * 1024;
/// The most a request's body may be.
pub const MOST_BODY: usize = 256 * 1024;
/// How long a caller has to send its whole request.
pub const REQUEST_WITHIN: Duration = Duration::from_secs(5);

/// Only a loopback address with a port of its own: the voice reaches the mind on `127.0.0.1` or
/// `[::1]` alone, and nothing off the lamp may hand it a line.
pub fn check_listen(address: SocketAddr) -> Result<SocketAddr, String> {
    if !address.ip().is_loopback() {
        return Err(format!(
            "{address}: the mind listens on loopback only (127.0.0.1 or [::1])"
        ));
    }
    if address.port() == 0 {
        return Err(format!("{address}: give a port"));
    }
    Ok(address)
}

/// Who a caller is, from its address and the door's: [`crate::caller::of`] on a lamp.
pub type Identify = fn(SocketAddr, SocketAddr) -> crate::caller::Caller;

/// Serves the door until the listener fails. A caller not on loopback is closed unanswered, and
/// one that is not the voice is refused ([`crate::caller`]); one in no service is taken only when
/// `login_callers`.
pub async fn serve(listener: TcpListener, mind: Arc<Mind>, login_callers: bool) -> io::Result<()> {
    serve_identifying(listener, mind, crate::caller::of, login_callers).await
}

/// [`serve`], with callers named by `identify`: the tests' seam, since a test that runs inside a
/// systemd service (a CI runner's) would be refused as not the voice.
pub async fn serve_identifying(
    listener: TcpListener,
    mind: Arc<Mind>,
    identify: Identify,
    login_callers: bool,
) -> io::Result<()> {
    let lines = Arc::new(AtomicU64::new(0));
    loop {
        let (stream, peer) = listener.accept().await?;
        if !peer.ip().is_loopback() {
            continue;
        }
        tokio::spawn(checked(
            stream,
            peer,
            identify,
            login_callers,
            mind.clone(),
            lines.clone(),
        ));
    }
}

struct Request {
    method: String,
    path: String,
    json: bool,
    local_host: bool,
    body: Vec<u8>,
}

/// A connection taken only from the voice ([`crate::caller`]): any other service is refused with
/// a 403 before its request is read.
async fn checked(
    mut stream: TcpStream,
    peer: SocketAddr,
    identify: Identify,
    login_callers: bool,
    mind: Arc<Mind>,
    lines: Arc<AtomicU64>,
) {
    let Ok(local) = stream.local_addr() else {
        return;
    };
    let caller = tokio::task::spawn_blocking(move || identify(peer, local))
        .await
        .unwrap_or(crate::caller::Caller::Unknown);
    if !crate::caller::allowed(&caller, login_callers) {
        eprintln!(
            "pai-mind: a line refused from {caller:?}: only {} hands the mind a line",
            crate::caller::VOICE_UNIT
        );
        // Its request is read (and never used) first, so the refusal reaches it whole.
        let _ = tokio::time::timeout(REQUEST_WITHIN, read_request(&mut stream)).await;
        let _ = respond(
            &mut stream,
            403,
            &json!({"error": {"message": "the voice only"}}),
        )
        .await;
        return;
    }
    connection(stream, mind, lines).await;
}

async fn connection(mut stream: TcpStream, mind: Arc<Mind>, lines: Arc<AtomicU64>) {
    let request = match tokio::time::timeout(REQUEST_WITHIN, read_request(&mut stream)).await {
        Ok(Ok(request)) => request,
        Ok(Err(status)) => {
            let _ = respond(
                &mut stream,
                status,
                &json!({"error": {"message": "bad request"}}),
            )
            .await;
            return;
        }
        Err(_) => return,
    };
    if !request.local_host {
        // A name other than loopback's: a page that rebound a name to this address.
        let _ = respond(
            &mut stream,
            403,
            &json!({"error": {"message": "loopback only"}}),
        )
        .await;
        return;
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/v1/chat/completions") if request.json => {
            chat(stream, &request.body, mind, &lines).await;
        }
        ("POST", "/v1/chat/completions") => {
            let _ = respond(
                &mut stream,
                415,
                &json!({"error": {"message": "JSON only"}}),
            )
            .await;
        }
        ("GET", "/v1/models") => {
            let models = json!({"object": "list", "data": [{"id": MODEL_NAME, "object": "model"}]});
            let _ = respond(&mut stream, 200, &models).await;
        }
        _ => {
            let _ = respond(
                &mut stream,
                404,
                &json!({"error": {"message": "not found"}}),
            )
            .await;
        }
    }
}

/// The request's words: the last user message's text, a string or its text parts.
pub fn words_of(body: &Value) -> Option<String> {
    let message = body["messages"]
        .as_array()?
        .iter()
        .rev()
        .find(|message| message["role"] == "user")?;
    match &message["content"] {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => {
            let text: Vec<&str> = parts
                .iter()
                .filter(|part| part["type"] == "text")
                .filter_map(|part| part["text"].as_str())
                .collect();
            (!text.is_empty()).then(|| text.join(" "))
        }
        _ => None,
    }
}

async fn chat(mut stream: TcpStream, body: &[u8], mind: Arc<Mind>, lines: &AtomicU64) {
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        let _ = respond(&mut stream, 400, &json!({"error": {"message": "bad JSON"}})).await;
        return;
    };
    if body["stream"] != true {
        let _ = respond(
            &mut stream,
            400,
            &json!({"error": {"message": "stream only"}}),
        )
        .await;
        return;
    }
    let Some(words) = words_of(&body) else {
        let _ = respond(
            &mut stream,
            400,
            &json!({"error": {"message": "no user message"}}),
        )
        .await;
        return;
    };
    let n = lines.fetch_add(1, Ordering::SeqCst) + 1;
    let care = pai_care::said_harm(&words);
    let line = Line {
        line: crate::new_id("h"),
        words,
        why: None,
        note: false,
        who: None,
        face: None,
        start_us: crate::clock::now_us(),
        cut: None,
        earlier: Vec::new(),
        care,
        was: None,
        early: false,
        voice: None,
        sure: None,
    };
    let (tx, mut rx) = mpsc::channel(16);
    let handler = tokio::spawn(async move { mind.hear(line, tx).await });
    // The voice hanging up is a cut (it was talked over, told to stop, or touched), even before a
    // word is written: dropping `rx` closes the answer, and the mind asks no act after that.
    let first = tokio::select! {
        first = rx.recv() => first,
        () = hung_up(&mut stream) => return,
    };
    let Some(first) = first else {
        let id = format!("mind-{n}");
        let status = match handler.await {
            // It acted and had nothing to say, or chose to say nothing, or the line had no words
            // to answer (a sound, a touch): a whole answer with no words, which is staying quiet,
            // not a failure the voice would say its failure line for.
            Ok(heard) if [crate::ended::WHOLE, quiet::NO_WORDS].contains(&heard.ended) => {
                let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-cache\r\nconnection: close\r\n\r\n";
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(&finish(&id)).await;
                let _ = stream.write_all(b"data: [DONE]\n\n").await;
                let _ = stream.shutdown().await;
                return;
            }
            // Nothing said: a status, so the voice knows the mind failed this line.
            _ => 502,
        };
        let _ = respond(
            &mut stream,
            status,
            &json!({"error": {"message": "no answer"}}),
        )
        .await;
        return;
    };
    let id = format!("mind-{n}");
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-cache\r\nconnection: close\r\n\r\n";
    if stream.write_all(head.as_bytes()).await.is_err()
        || stream.write_all(&event(&id, &first)).await.is_err()
    {
        return;
    }
    loop {
        // Each piece as the model wrote it: the voice cuts its own clauses and first words.
        let piece = tokio::select! {
            piece = rx.recv() => piece,
            () = hung_up(&mut stream) => return,
        };
        let Some(piece) = piece else { break };
        // That the words so far are whole ([`crate::WHOLE_SO_FAR`]): the chat stream has no such chunk,
        // and its client has the words as they come.
        if piece == crate::WHOLE_SO_FAR {
            continue;
        }
        if stream.write_all(&event(&id, &piece)).await.is_err() {
            // The voice stopped reading (a cut-in): the handler stops at its next piece.
            return;
        }
    }
    if let Ok(heard) = handler.await
        && heard.ended == crate::ended::WHOLE
    {
        let _ = stream.write_all(&finish(&id)).await;
        let _ = stream.write_all(b"data: [DONE]\n\n").await;
    }
    let _ = stream.shutdown().await;
}

/// One chunk of the answer, in the chat-completions stream's shape.
/// Waits until the caller hangs up: its side of the connection ends, or fails. Anything more it
/// sends after its one request is passed over. Cancel-safe (`TcpStream::read`), for a `select!`.
async fn hung_up(stream: &mut TcpStream) {
    let mut passed_over = [0u8; 256];
    loop {
        match stream.read(&mut passed_over).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
    }
}

pub fn event(id: &str, text: &str) -> Vec<u8> {
    let chunk = json!({
        "id": id,
        "object": "chat.completion.chunk",
        "model": MODEL_NAME,
        "choices": [{"index": 0, "delta": {"role": "assistant", "content": text}, "finish_reason": null}],
    });
    format!("data: {chunk}\n\n").into_bytes()
}

fn finish(id: &str) -> Vec<u8> {
    let chunk = json!({
        "id": id,
        "object": "chat.completion.chunk",
        "model": MODEL_NAME,
        "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
    });
    format!("data: {chunk}\n\n").into_bytes()
}

async fn respond(stream: &mut TcpStream, status: u16, body: &Value) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        411 => "Length Required",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        _ => "Bad Gateway",
    };
    let body = body.to_string();
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.shutdown().await
}

/// A request's head and body, or the status it is refused with.
async fn read_request(stream: &mut TcpStream) -> Result<Request, u16> {
    let mut buffer = Vec::with_capacity(4096);
    let head_end = loop {
        if let Some(at) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break at;
        }
        if buffer.len() > MOST_HEAD {
            return Err(413);
        }
        let mut chunk = [0u8; 4096];
        let n = stream.read(&mut chunk).await.map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        buffer.extend_from_slice(&chunk[..n]);
    };
    let head = std::str::from_utf8(&buffer[..head_end]).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let path = first.next().unwrap_or_default().to_owned();
    let mut length = 0usize;
    let mut json = false;
    let mut local_host = false;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(400);
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().map_err(|_| 400u16)?,
            "transfer-encoding" => return Err(411),
            "content-type" => {
                json = value
                    .split(';')
                    .next()
                    .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"));
            }
            "host" => local_host = loopback_host(value),
            _ => {}
        }
    }
    if length > MOST_BODY {
        return Err(413);
    }
    let mut body = buffer.split_off(head_end + 4);
    while body.len() < length {
        let mut chunk = vec![0u8; (length - body.len()).min(16 * 1024)];
        let n = stream.read(&mut chunk).await.map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Ok(Request {
        method,
        path,
        json,
        local_host,
        body,
    })
}

/// A `Host` that names loopback: `127.0.0.1`, `[::1]` or `localhost`, with or without a port.
pub fn loopback_host(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        host.rsplit_once(':').map_or(host, |(name, _)| name)
    };
    name.eq_ignore_ascii_case("localhost")
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}
