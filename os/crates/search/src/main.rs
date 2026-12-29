//! A private search for the mind, its thinking and the voice. Only pai-cloud talks to the relay.
//!
//! How many are looked up at once, whose come first and when a slow one ends are pai-cloud's to say:
//! it keeps two places for the questions somebody asked and one for the thinking's own, and ends a
//! search by itself. A question ends here only when its asker no longer waits.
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
    rc::Rc,
    time::{Duration, Instant},
};
use tokio::net::TcpStream;
use tokio::task::{JoinSet, LocalSet};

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
/// Kept of the asker's own wait for the reply's way back.
const WAY_BACK: Duration = Duration::from_millis(100);
/// How often new questions are looked for while others are looked up. The bus reader is synchronous.
const READ_EVERY: Duration = Duration::from_millis(10);
const MAX_BODY: usize = 128 * 1024;

struct Proxy {
    port: u16,
    token: String,
}

/// Providers return SearXNG-shaped data. Only the service constructs bus replies.
/// Dropping the future must cancel the lookup, including any pending socket reads.
trait Provider {
    /// `own`: the thinking's, which nobody waits for.
    /// `Err`: why there is none, as the asker is told it.
    async fn search(&self, query: &str, own: bool) -> Result<Value, &'static str>;
}

impl Provider for Proxy {
    async fn search(&self, query: &str, own: bool) -> Result<Value, &'static str> {
        self.asked(query, own).await.unwrap_or(Err("failed"))
    }
}

impl Proxy {
    /// None: pai-cloud wasn't reached, or what it said can't be read.
    async fn asked(&self, query: &str, own: bool) -> Option<Result<Value, &'static str>> {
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
            // pai-cloud keeps it out of an asked search's way.
            request = request.header("X-Lamp-Own", "1");
        }
        let request = request.body(Empty::<Bytes>::new()).ok()?;
        let stream = TcpStream::connect(address).await.ok()?;
        let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await.ok()?;
        // Drive both futures here. Dropping the lookup also drops the socket, even mid-body.
        let read = async move {
            let response = sender.send_request(request).await.ok()?;
            if response.status() == hyper::StatusCode::TOO_MANY_REQUESTS {
                return Some(Err("busy"));
            }
            if !response.status().is_success() {
                return None;
            }
            let bytes = Limited::new(response.into_body(), MAX_BODY)
                .collect()
                .await
                .ok()?
                .to_bytes();
            serde_json::from_slice(&bytes).ok().map(Ok)
        };
        let (_, answer) = tokio::join!(connection, read);
        answer
    }
}

/// All that pai-cloud passes on of one search: its `COUNT` pages and `CONTENT_CHARS` of each. With three
/// pages of 500 characters, more than two thirds of what had been fetched was thrown away, and the talk
/// looked a second time, 2 to 3 s more, in 5 of 18 look-ups (the test lamp, 26 Dec).
const PAGES: usize = 5;
const PAGE_CHARS: usize = 1_000;
/// DeepSeek's own bar for a page that matches: its `rerank_score` (0 to 3, relevance with authority and freshness), of
/// which its API says "scores of 1.5 or above are high quality" (api-docs.deepseek.com/api/search, read 29 Dec). The
/// provider's documented value, not one tuned here. It finds pages for any words: asked the price of a thing with an
/// invented name, it gave five, so the lamp heard "found" and never "nothing found" (Jade, 29 Dec 22:19).
const HIGH_QUALITY: f64 = 1.5;

fn results(body: &Value) -> Option<Value> {
    let cut = |s: &str| s.trim().chars().take(PAGE_CHARS).collect::<String>();
    let items: Vec<_> = body["results"]
        .as_array()?
        .iter()
        .filter_map(|item| {
            let url = item["url"].as_str()?.trim();
            if url.len() > 2048 || !matches!(url::Url::parse(url).ok()?.scheme(), "http" | "https")
            {
                return None;
            }
            let mut told = json!({
                "title": cut(item["title"].as_str().unwrap_or(url)),
                "url": url,
                "text": cut(item["content"].as_str().unwrap_or_default())
            });
            // As the engine gives it: which of two pages that disagree is the newer.
            if let Some(date) = item["publishedDate"].as_str().map(cut)
                && !date.is_empty()
            {
                told["date"] = json!(date);
            }
            // The engine's own score of the page, when it gives one (DeepSeek's; DuckDuckGo's page has none).
            if let Some(score) = item["score"].as_f64() {
                told["score"] = json!(score);
            }
            Some(told)
        })
        .take(PAGES)
        .collect();
    // Pages the engine itself scored, none of them up to its own bar: it found nothing that matches.
    let below = |item: &Value| {
        item["score"]
            .as_f64()
            .is_some_and(|score| score < HIGH_QUALITY)
    };
    if items.iter().all(below) {
        return Some(json!({"results": []}));
    }
    Some(json!({"results": items}))
}

/// The journal's line of the engine's own scores of one search's pages, as they came: how many pages, how many
/// scored, the best score and how many reached [`HIGH_QUALITY`]. Numbers only, never the question or a page, so that a
/// lamp run shows the live scores the bar is judged by.
fn scored(body: &Value) -> String {
    let pages = body["results"].as_array().map_or(&[][..], Vec::as_slice);
    let scores: Vec<f64> = pages
        .iter()
        .filter_map(|page| page["score"].as_f64())
        .collect();
    let best = (scores.iter().copied().reduce(f64::max))
        .map_or("none".to_owned(), |best| format!("{best:.2}"));
    let reached = scores
        .iter()
        .filter(|&&score| score >= HIGH_QUALITY)
        .count();
    format!(
        "pai-search: scores: {} pages, {} scored, best {best}, {reached} at or over {HIGH_QUALITY}",
        pages.len(),
        scores.len()
    )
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
        Ok(Ok(body)) => {
            eprintln!("{}", scored(&body));
            results(&body).unwrap_or_else(|| json!({"why":"failed"}))
        }
        Ok(Err(why)) => json!({ "why": why }),
        Err(_) => json!({"why":"late"}),
    }
}

/// The questions being looked up, each with the request it answers.
type Looking = JoinSet<(Request, Value, Instant)>;

/// Takes the questions that came and answers those whose lookup is over: one round, which waits
/// up to a second for a question when nothing is looked up. Whether it answered one. Runs in a
/// [`LocalSet`].
async fn serve_round<P: Provider + 'static>(
    server: &mut Server,
    provider: &Rc<P>,
    thinking: impl Fn(&Request) -> bool,
    looking: &mut Looking,
) -> io::Result<bool> {
    let mut wait = if looking.is_empty() {
        Duration::from_secs(1)
    } else {
        Duration::ZERO
    };
    while let Some(request) = server.recv(wait)? {
        wait = Duration::ZERO;
        let (provider, own) = (provider.clone(), thinking(&request));
        looking.spawn_local(async move {
            let began = Instant::now();
            let by = request.deadline.checked_sub(WAY_BACK);
            let by = by.unwrap_or(request.deadline);
            let said = answer(&*provider, &request.body, own, by).await;
            (request, said, began)
        });
    }
    let over = tokio::time::timeout(READ_EVERY, looking.join_next());
    if let Ok(Some(Ok((request, said, began)))) = over.await {
        eprintln!(
            "{}",
            journalled(request.caller.unit.as_deref(), &said, began.elapsed())
        );
        let _ = server.reply(request, Ok(said));
        return Ok(true);
    }
    Ok(false)
}

/// The journal's line of a question that is over: who asked, what came and how long it took. Never the
/// question, nor a page's words or address.
fn journalled(asker: Option<&str>, said: &Value, took: Duration) -> String {
    let asker = asker.unwrap_or("?");
    let came = match said["results"].as_array().map(Vec::len) {
        Some(0) => "nothing found".to_owned(),
        Some(1) => "1 page".to_owned(),
        Some(pages) => format!("{pages} pages"),
        None => format!("none ({})", said["why"].as_str().unwrap_or("failed")),
    };
    format!(
        "pai-search: asked by {asker}: {came}, after {} ms",
        took.as_millis()
    )
}

/// Whether the thinking or an agent asked, for itself: pai-cloud lets it go after a talk's.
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
    let (proxy, mut looking) = (Rc::new(proxy), Looking::new());
    let serve = async {
        loop {
            serve_round(&mut server, &proxy, thinking, &mut looking).await?;
        }
    };
    LocalSet::new().run_until(serve).await
}

#[cfg(test)]
mod tests;
