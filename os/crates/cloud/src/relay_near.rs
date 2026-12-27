//! The relay's nearer addresses (`relay/near`, #2882): the relay is asked at `…/relay/routes`, with
//! the voice's key, which of its services this lamp should reach at a nearer address and for how
//! long that holds. Asked here alone, off every answer's way; the programs that use a service read
//! what was last said. The journal says which are near, never an address or the key.
use pai_msgs::RelayNear;
use serde_json::Value;
use std::time::Duration;
use tokio::time::Instant;

/// How long an answer holds that doesn't say.
pub const HOLDS: Duration = Duration::from_secs(600);
/// How soon a failed asking is asked again: a lamp whose network comes after this program.
pub const RETRY: Duration = Duration::from_secs(60);
/// The least and the most seconds an answer is taken to hold.
const LEAST_S: u64 = 60;
const MOST_S: u64 = 3600;
/// The most of an answer read: a few addresses.
const MOST_ANSWER: usize = 16 * 1024;

/// Where the relay is asked, beside its DeepSeek ([`crate::hermes_llm::relay_base`]).
pub fn url(deepseek: &str) -> String {
    let base = deepseek.trim_end_matches('/');
    format!(
        "{}/relay/routes",
        base.strip_suffix("/deepseek").unwrap_or(base)
    )
}

/// What the relay's `status` and `body` say: the near addresses, and how long they hold. A relay
/// that knows no routes (404) has none. Why not, otherwise: what was last read stays.
pub fn read(status: u16, body: &[u8]) -> Result<(RelayNear, Duration), String> {
    if status == 404 {
        return Ok((RelayNear::default(), HOLDS));
    }
    if status != 200 {
        return Err(status.to_string());
    }
    let answer: Value = serde_json::from_slice(body).map_err(|_| "answer")?;
    let data = &answer["data"];
    if answer["status"].as_i64() != Some(1) || !data.is_object() {
        return Err("answer".into());
    }
    let near = |name: &str| {
        let url = data[name].as_str()?;
        pai_msgs::relay_near::usable(url).then(|| url.to_owned())
    };
    let holds = data["ttl_seconds"].as_u64().map_or(HOLDS, |seconds| {
        Duration::from_secs(seconds.clamp(LEAST_S, MOST_S))
    });
    let near = RelayNear {
        read_us: 0,
        chat: near("chat"),
        speech: near("speech"),
        listening: near("listening"),
    };
    Ok((near, holds))
}

/// The journal's words: which services are near, never where.
pub fn told(near: &RelayNear) -> String {
    let word = |url: &Option<String>| if url.is_some() { "near" } else { "normal" };
    format!(
        "the relay's servers: chat {}, speech {}, listening {}",
        word(&near.chat),
        word(&near.speech),
        word(&near.listening)
    )
}

async fn asked(
    client: &reqwest::Client,
    url: &str,
    key: &str,
) -> Result<(RelayNear, Duration), String> {
    let why = |error: reqwest::Error| {
        if error.is_timeout() {
            "timeout"
        } else {
            "transport"
        }
    };
    let mut response = client
        .get(url)
        .header("authorization", format!("Bearer {key}"))
        .send()
        .await
        .map_err(why)?;
    let mut body = Vec::new();
    while let Some(more) = response.chunk().await.map_err(why)? {
        body.extend_from_slice(&more);
        if body.len() > MOST_ANSWER {
            return Err("answer".into());
        }
    }
    read(response.status().as_u16(), &body)
}

/// Asks the relay at `url` at once and then as its answers end, and says what it last said on
/// `relay/near` for as long as this program runs. Nothing is said before its first answer.
pub async fn run(bus: Option<pai_bus::Bus>, url: String, key: String, say: &mut dyn FnMut(&str)) {
    let out = bus.map(|bus| {
        bus.publisher_declared(RelayNear::TOPIC, &RelayNear::declaration(), "cloud")
            .map_err(|error| error.to_string())
    });
    let (mut out, client) = match (out, crate::beat::client()) {
        (Some(Ok(out)), Ok(client)) if !key.is_empty() => (out, client),
        (Some(Err(why)), _) | (_, Err(why)) => {
            say(&format!("relay/near off: {why}"));
            return std::future::pending().await;
        }
        _ => return std::future::pending().await,
    };
    let mut near: Option<RelayNear> = None;
    let mut ask_at = Instant::now();
    let mut failing = false;
    loop {
        if Instant::now() >= ask_at {
            // The last answer goes on being said while this one is waited for.
            let asking = asked(&client, &url, &key);
            tokio::pin!(asking);
            let answer = loop {
                tokio::select! {
                    answer = &mut asking => break answer,
                    () = tokio::time::sleep(RelayNear::EVERY) => tell(&mut out, near.as_ref()),
                }
            };
            match answer {
                Ok((mut now, holds)) => {
                    ask_at = Instant::now() + holds;
                    now.read_us = pai_bus::monotonic_us();
                    let words = told(&now);
                    if std::mem::take(&mut failing)
                        || near.as_ref().map(told) != Some(words.clone())
                    {
                        say(&words);
                    }
                    near = Some(now);
                }
                Err(why) => {
                    ask_at = Instant::now() + RETRY;
                    if !std::mem::replace(&mut failing, true) {
                        say(&format!(
                            "the relay's nearer servers were not read ({why}): what it last said stays"
                        ));
                    }
                }
            }
        }
        tell(&mut out, near.as_ref());
        let next = Instant::now() + RelayNear::EVERY;
        tokio::time::sleep_until(next.min(ask_at)).await;
    }
}

fn tell(out: &mut pai_bus::Publisher, near: Option<&RelayNear>) {
    if let Some(near) = near {
        // A full queue or a reader gone: said again within `EVERY`.
        let _ = out.publish_json(pai_bus::monotonic_us(), near);
    }
}

#[cfg(test)]
mod tests;
