//! A private, deadline-bound search for the mind, its thinking and the voice. Only pai-cloud talks to the relay.
use http_body_util::{BodyExt, Empty, Limited};
use hyper::{body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;
use pai_bus::{
    Bus,
    service::{Request, Server, Writer},
};
use serde_json::{Value, json};
use std::{
    io,
    net::{Ipv4Addr, SocketAddrV4},
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::net::TcpStream;

const SERVICE: &str = "search/ask";
const TYPE: &str = "pai_msgs/SearchAsk";
/// The thinking, which asks for itself: nobody waits for its answer.
const THOUGHT: Writer = Writer::new("pai-thought.service", "root");
/// An agent at its work, by its door: it isn't in a talk with somebody either.
const AGENT: Writer = Writer::new("pai-control.service", "pai");
const CALLERS: &[Writer] = &[
    Writer::new("pai-mind.service", "pai"),
    Writer::new("pai-voice.service", "root"),
    THOUGHT,
    AGENT,
];
// Keep 100 ms for the local reply within the 1.5 second service budget.
const BUDGET: Duration = Duration::from_millis(1400);
const MAX_BODY: usize = 128 * 1024;

struct Proxy {
    port: u16,
    token: String,
}

/// Providers return SearXNG-shaped data. Only the service constructs bus replies.
/// Dropping the future must cancel the lookup, including any pending socket reads.
trait Provider {
    /// `own`: the thinking's, which nobody waits for.
    async fn search(&self, query: &str, own: bool) -> Option<Value>;
}

impl Provider for Proxy {
    async fn search(&self, query: &str, own: bool) -> Option<Value> {
        let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.port);
        let params = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("q", query)
            .append_pair("format", "json")
            .finish();
        let mut request = hyper::Request::get(format!("/v1/search/search?{params}"))
            .header("Host", address.to_string())
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Connection", "close");
        if own {
            // pai-cloud keeps it out of an asked search's way too.
            request = request.header("X-Lamp-Own", "1");
        }
        let request = request.body(Empty::<Bytes>::new()).ok()?;
        let stream = TcpStream::connect(address).await.ok()?;
        let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await.ok()?;
        // Drive both futures here. Dropping the lookup also drops the socket, even mid-body.
        let read = async move {
            let response = sender.send_request(request).await.ok()?;
            if !response.status().is_success() {
                return None;
            }
            let bytes = Limited::new(response.into_body(), MAX_BODY)
                .collect()
                .await
                .ok()?
                .to_bytes();
            serde_json::from_slice(&bytes).ok()
        };
        let (_, answer) = tokio::join!(connection, read);
        answer
    }
}

fn results(body: &Value) -> Option<Value> {
    let cut = |s: &str| s.trim().chars().take(500).collect::<String>();
    let items: Vec<_> = body["results"]
        .as_array()?
        .iter()
        .filter_map(|item| {
            let url = item["url"].as_str()?.trim();
            if url.len() > 2048 || !matches!(url::Url::parse(url).ok()?.scheme(), "http" | "https")
            {
                return None;
            }
            Some(json!({
                "title": cut(item["title"].as_str().unwrap_or(url)),
                "url": url,
                "text": cut(item["content"].as_str().unwrap_or_default())
            }))
        })
        .take(3)
        .collect();
    Some(json!({"results": items}))
}

async fn answer(provider: &impl Provider, body: &Value, own: bool, deadline: Instant) -> Value {
    let Some(query) = body["query"]
        .as_str()
        .map(str::trim)
        .filter(|q| !q.is_empty())
    else {
        return json!({"why":"no_query"});
    };
    if Instant::now() >= deadline {
        return json!({"why":"late"});
    }
    let query: String = query.chars().take(256).collect();
    match tokio::time::timeout_at(deadline.into(), provider.search(&query, own)).await {
        Ok(Some(body)) => results(&body).unwrap_or_else(|| json!({"why":"failed"})),
        Ok(None) => json!({"why":"failed"}),
        Err(_) => json!({"why":"late"}),
    }
}

/// Answers one question. The talk's come first: one that comes while the thinking's is looked up
/// takes its place, and the thinking is told `busy`.
async fn serve_one(
    server: &mut Server,
    provider: &impl Provider,
    thinking: impl Fn(&Request) -> bool,
) -> io::Result<()> {
    let Some(mut request) = server.recv(Duration::from_secs(1))? else {
        return Ok(());
    };
    let result = loop {
        let deadline = request.deadline.min(Instant::now() + BUDGET);
        let own = thinking(&request);
        let looked = {
            let lookup = answer(provider, &request.body, own, deadline);
            tokio::pin!(lookup);
            // Never queue a second query behind a slow relay. The bus reader is synchronous.
            let mut poll = tokio::time::interval(Duration::from_millis(10));
            loop {
                tokio::select! {
                    biased;
                    result = &mut lookup => break Ok(result),
                    _ = poll.tick() => {
                        if let Some(other) = server.recv(Duration::ZERO)? {
                            if own && !thinking(&other) {
                                break Err(other);
                            }
                            let _ = server.reply(other, Ok(json!({"why":"busy"})));
                        }
                    }
                }
            }
        };
        match looked {
            Ok(result) => break result,
            Err(talks) => {
                let own = std::mem::replace(&mut request, talks);
                let _ = server.reply(own, Ok(json!({"why":"busy"})));
            }
        }
    };
    let _ = server.reply(request, Ok(result));
    Ok(())
}

/// Whether the thinking or an agent asked, for itself: it gives way to a talk's.
fn thinking(request: &Request) -> bool {
    let unit = request.caller.unit.as_deref();
    [THOUGHT, AGENT].iter().any(|own| unit == Some(own.unit))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = match (args.next(), args.next(), args.next()) {
        (Some(flag), Some(path), None)
            if flag == "--bus-root" && std::path::Path::new(&path).is_absolute() =>
        {
            PathBuf::from(path)
        }
        _ => {
            return Err(io::Error::other(
                "usage: pai-search --bus-root ABSOLUTE_DIR",
            ));
        }
    };
    let credentials = std::env::var_os("CREDENTIALS_DIRECTORY")
        .ok_or_else(|| io::Error::other("missing search credential directory"))?;
    let token = std::fs::read_to_string(PathBuf::from(credentials).join("search-token"))?;
    let proxy = Proxy {
        port: 7741,
        token: token.trim().to_owned(),
    };
    if proxy.token.is_empty() {
        return Err(io::Error::other("missing search credential"));
    }
    let mut server = Server::bind_private(&Bus::new(root)?, SERVICE, TYPE, "search", CALLERS)?;
    eprintln!("pai-search: serving search/ask");
    loop {
        serve_one(&mut server, &proxy, thinking).await?;
    }
}

#[cfg(test)]
mod tests;
