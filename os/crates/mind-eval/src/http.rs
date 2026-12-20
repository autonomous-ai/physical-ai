//! A loopback OpenAI-compatible chat client over std: the wire the voice's
//! hand-over to the mind already uses (`PAI_SECOND_AGENT_URL`, `POST
//! {base}/chat/completions`, streamed), and the one `pai-model-standin` speaks.

use crate::case::{Case, Moment};
use crate::score::Said;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Where the moment goes in the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentIn {
    /// A top-level `pai_moment` field, which `pai-mind` reads (the
    /// contract's `mind/hear` fields, and the world view's part). Provisional
    /// until Brain Mind's endpoint names it.
    Field,
    /// A system message that tells it in words, for a plain model that knows
    /// no world view.
    System,
}

/// An endpoint and how to ask it.
#[derive(Clone, Debug)]
pub struct Endpoint {
    pub address: SocketAddr,
    /// The path before `/chat/completions`, as the base URL has it (`/v1`).
    pub base_path: String,
    pub token: Option<String>,
    pub model: String,
    pub moment_in: MomentIn,
    pub timeout: Duration,
}

impl Endpoint {
    /// `http://127.0.0.1:PORT/v1` or `http://[::1]:PORT/v1`. Loopback only,
    /// as the voice's own hand-over is.
    pub fn parse(
        base: &str,
        token: Option<String>,
        model: &str,
        moment_in: MomentIn,
    ) -> Result<Self, String> {
        let rest = base
            .strip_prefix("http://")
            .ok_or("an http:// loopback URL")?;
        let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
        let address: SocketAddr = host
            .parse()
            .map_err(|_| format!("{host}: not an address"))?;
        if !address.ip().is_loopback() {
            return Err(format!("{address}: loopback only"));
        }
        Ok(Self {
            address,
            base_path: format!("/{}", path.trim_matches('/'))
                .trim_end_matches('/')
                .to_owned(),
            token,
            model: model.to_owned(),
            moment_in,
            timeout: Duration::from_secs(30),
        })
    }

    /// The request body for `case`.
    pub fn body(&self, case: &Case) -> Value {
        self.body_after(case, &[])
    }

    /// The same, with `after` messages following the line: an assistant's
    /// calls and the acts' answers, for the words that follow them.
    pub fn body_after(&self, case: &Case, after: &[Value]) -> Value {
        let mut messages = Vec::new();
        if self.moment_in == MomentIn::System {
            messages.push(json!({"role": "system", "content": moment_words(&case.moment)}));
        }
        for turn in &case.thread {
            messages.push(json!({"role": turn.role.as_str(), "content": turn.text}));
        }
        messages.push(json!({"role": "user", "content": case.say}));
        messages.extend_from_slice(after);
        let mut body = json!({"model": self.model, "stream": true, "messages": messages});
        if self.moment_in == MomentIn::Field {
            body["pai_moment"] = moment_json(&case.moment);
        }
        body
    }

    /// Ask, and read the streamed answer.
    pub fn ask(&self, case: &Case) -> Result<Said, String> {
        self.ask_body(self.body(case))
    }

    /// Ask with `after` messages (see [`Self::body_after`]).
    pub fn ask_after(&self, case: &Case, after: &[Value]) -> Result<Said, String> {
        self.ask_body(self.body_after(case, after))
    }

    fn ask_body(&self, body: Value) -> Result<Said, String> {
        let body = body.to_string();
        let auth = self
            .token
            .as_ref()
            .map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
        let request = format!(
            "POST {}/chat/completions HTTP/1.1\r\nHost: {}\r\n{auth}Content-Type: application/json\r\nAccept: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            self.base_path,
            self.address,
            body.len()
        );
        let started = Instant::now();
        let mut stream = TcpStream::connect_timeout(&self.address, self.timeout)
            .map_err(|e| format!("{}: {e}", self.address))?;
        stream
            .set_read_timeout(Some(self.timeout))
            .map_err(|e| e.to_string())?;
        stream
            .write_all(request.as_bytes())
            .map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(stream);
        let (status, chunked, length) = read_head(&mut reader)?;
        if status != 200 {
            return Err(format!("status {status}"));
        }
        let mut said = Said::default();
        let mut pending = String::new();
        let mut slots = std::collections::BTreeMap::new();
        let mut take = |bytes: &[u8], said: &mut Said, pending: &mut String| {
            pending.push_str(&String::from_utf8_lossy(bytes));
            while let Some(end) = pending.find("\n\n") {
                let event: String = pending.drain(..end + 2).collect();
                read_event(event.trim(), started, said, &mut slots);
            }
        };
        if chunked {
            while let Some(chunk) = read_chunk(&mut reader)? {
                take(&chunk, &mut said, &mut pending);
            }
        } else {
            let mut all = Vec::new();
            match length {
                Some(n) => reader.take(n as u64).read_to_end(&mut all),
                None => reader.read_to_end(&mut all),
            }
            .map_err(|e| e.to_string())?;
            read_whole_or_events(&all, started, &mut said, &mut pending, &mut take);
        }
        said.finish();
        Ok(said)
    }
}

fn read_whole_or_events(
    all: &[u8],
    started: Instant,
    said: &mut Said,
    pending: &mut String,
    take: &mut impl FnMut(&[u8], &mut Said, &mut String),
) {
    // A model that ignores `stream` answers one JSON body.
    if let Ok(value) = serde_json::from_slice::<Value>(all) {
        let message = &value["choices"][0]["message"];
        if let Some(text) = message["content"].as_str() {
            said.text.push_str(text);
        }
        for call in message["tool_calls"].as_array().into_iter().flatten() {
            if let Some(name) = call["function"]["name"].as_str() {
                said.calls.push(name.to_owned());
                said.raw_args.push(
                    call["function"]["arguments"]
                        .as_str()
                        .unwrap_or("")
                        .to_owned(),
                );
            }
        }
        if said.first_ms.is_none() && (!said.text.is_empty() || !said.calls.is_empty()) {
            said.first_ms = Some(elapsed_ms(started));
        }
    } else {
        take(all, said, pending);
    }
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn read_event(
    event: &str,
    started: Instant,
    said: &mut Said,
    slots: &mut std::collections::BTreeMap<u64, usize>,
) {
    let Some(data) = event.strip_prefix("data:").map(str::trim) else {
        return;
    };
    if data == "[DONE]" {
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return;
    };
    let delta = &value["choices"][0]["delta"];
    let mut got = false;
    if let Some(text) = delta["content"].as_str().filter(|t| !t.is_empty()) {
        said.text.push_str(text);
        got = true;
    }
    for call in delta["tool_calls"].as_array().into_iter().flatten() {
        let index = call["index"].as_u64().unwrap_or(0);
        // A streamed call names itself once; its later pieces carry arguments only.
        if let Some(name) = call["function"]["name"].as_str().filter(|n| !n.is_empty()) {
            slots.insert(index, said.calls.len());
            said.calls.push(name.to_owned());
            said.raw_args.push(String::new());
            got = true;
        }
        if let (Some(piece), Some(at)) = (call["function"]["arguments"].as_str(), slots.get(&index))
        {
            said.raw_args[*at].push_str(piece);
        }
    }
    if got && said.first_ms.is_none() {
        said.first_ms = Some(elapsed_ms(started));
    }
}

/// The status, whether the body is chunked, and its length when given.
fn read_head(reader: &mut impl BufRead) -> Result<(u16, bool, Option<usize>), String> {
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("not an HTTP answer: {line:?}"))?;
    let (mut chunked, mut length) = (false, None);
    loop {
        line.clear();
        reader.read_line(&mut line).map_err(|e| e.to_string())?;
        let header = line.trim().to_ascii_lowercase();
        if header.is_empty() {
            return Ok((status, chunked, length));
        }
        if header.starts_with("transfer-encoding:") && header.contains("chunked") {
            chunked = true;
        }
        if let Some(n) = header.strip_prefix("content-length:") {
            length = n.trim().parse().ok();
        }
    }
}

/// The next chunk of a chunked body; none at the closing chunk or when the
/// connection ends (a dropped stream gives what came, and the caller scores it).
fn read_chunk(reader: &mut impl BufRead) -> Result<Option<Vec<u8>>, String> {
    let mut line = String::new();
    if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Ok(None);
    }
    let size =
        usize::from_str_radix(line.trim(), 16).map_err(|_| format!("bad chunk size {line:?}"))?;
    if size == 0 {
        return Ok(None);
    }
    let mut data = vec![0; size + 2];
    if reader.read_exact(&mut data).is_err() {
        return Ok(None);
    }
    data.truncate(size);
    Ok(Some(data))
}

/// The moment as the request field.
pub fn moment_json(moment: &Moment) -> Value {
    let mut out = serde_json::Map::new();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(v) = value {
            out.insert(key.to_owned(), v);
        }
    };
    put("who", moment.who.as_ref().map(|v| json!(v)));
    put("called", moment.called.as_ref().map(|v| json!(v)));
    put("open", moment.open.as_ref().map(|v| json!(v)));
    put("people", moment.people.map(|v| json!(v)));
    put("since_answer_s", moment.since_answer_s.map(|v| json!(v)));
    put("since_tap_s", moment.since_tap_s.map(|v| json!(v)));
    put(
        "since_question_s",
        moment.since_question_s.map(|v| json!(v)),
    );
    put("since_call_s", moment.since_call_s.map(|v| json!(v)));
    for (key, value) in &moment.extra {
        out.insert(key.clone(), value.clone());
    }
    Value::Object(out)
}

/// The moment in words, for a model that reads no world view.
pub fn moment_words(moment: &Moment) -> String {
    let fields = moment_json(moment);
    let mut lines = vec![
        "You are a table lamp that can hear. You answer only a line meant for you; if it is not, call stay_quiet and say nothing. What you know about this moment:".to_owned(),
    ];
    if let Value::Object(map) = fields {
        for (key, value) in map {
            lines.push(format!("- {}: {}", key.replace('_', " "), value));
        }
    }
    lines.join("\n")
}
