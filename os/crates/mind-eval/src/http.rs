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
    /// contract's `hearing/line` fields, and the world view's part). Provisional
    /// until Brain Mind's endpoint names it.
    Field,
    /// A system message that tells it in words, for a plain model that knows
    /// no world view.
    System,
}

/// An endpoint and how to ask it.
pub struct Endpoint {
    pub address: SocketAddr,
    /// The path before `/chat/completions`, as the base URL has it (`/v1`).
    pub base_path: String,
    pub token: Option<String>,
    pub model: String,
    pub moment_in: MomentIn,
    pub timeout: Duration,
    /// An HTTP status that is the arm's way of saying "I stayed quiet" (the
    /// mind's chat door answers 400, "no answer", when it said nothing and did
    /// nothing): read as a silent answer, not a failure to play.
    pub quiet_status: Option<u16>,
    /// The bus of the lamp the arm runs on. When given, the acts the arm
    /// asked are read from its `mind/decision`, since its door returns words only.
    pub bus_root: Option<std::path::PathBuf>,
    /// The subscriber to `mind/decision`, made once by [`Endpoint::watch_decisions`]:
    /// a publisher finds a new subscriber at its next look, so one made per
    /// ask would miss the decision it was made for.
    decisions: std::sync::Mutex<Option<pai_bus::Subscriber>>,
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
            quiet_status: None,
            bus_root: None,
            decisions: std::sync::Mutex::new(None),
        })
    }

    /// Subscribe to `mind/decision` on `bus_root`, and wait for the publisher
    /// to find the subscriber. Call once, before the first ask.
    pub fn watch_decisions(&mut self, root: std::path::PathBuf) -> Result<(), String> {
        let subscriber = pai_bus::Bus::new(&root)
            .and_then(|bus| bus.subscribe(DECISIONS, "mind_eval"))
            .map_err(|e| format!("{}: mind/decision: {e}", root.display()))?;
        *self
            .decisions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(subscriber);
        self.bus_root = Some(root);
        std::thread::sleep(FIND_SUBSCRIBER);
        Ok(())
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
        let mut guard = self
            .decisions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // What came before this ask is not its decision.
        if let Some(decisions) = guard.as_mut() {
            while let Ok(Some(_)) = decisions.recv(Duration::ZERO) {}
        }
        let mut said = self.ask_wire(body)?;
        if let Some(decisions) = guard.as_mut() {
            read_decision(decisions, &mut said);
        }
        said.finish();
        Ok(said)
    }

    fn ask_wire(&self, body: Value) -> Result<Said, String> {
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
            // The quiet status counts only with the door's own words, so a
            // bad request on the same status is still not played.
            if Some(status) == self.quiet_status
                && error_message(&mut reader, chunked, length) == "no answer"
            {
                return Ok(Said {
                    quiet_status: true,
                    ..Said::default()
                });
            }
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
        Ok(said)
    }
}

/// How long a publisher may take to find a new subscriber (its rescan).
const FIND_SUBSCRIBER: Duration = Duration::from_millis(1500);

/// The topic the mind's decisions go out on.
pub const DECISIONS: &str = "mind/decision";

/// The acts of the newest `mind/decision` that has come, as calls: the mind's
/// door never returns them. The wait is short: the decision is published as
/// the first words go, and again, whole, if it acted after them.
fn read_decision(decisions: &mut pai_bus::Subscriber, said: &mut Said) {
    let mut newest = None;
    while let Ok(Some(message)) = decisions.recv(Duration::from_millis(400)) {
        if let Ok(value) = message.json() {
            newest = Some(value);
        }
    }
    let Some(decision) = newest else { return };
    said.decided = true;
    for act in decision["acts"].as_array().into_iter().flatten() {
        let (name, args) = act_call(
            act["actor"].as_str().unwrap_or(""),
            act["verb"].as_str().unwrap_or(""),
            &act["setting"],
        );
        said.calls.push(name.clone());
        said.raw_args.push(args.to_string());
    }
}

/// A decision's act as the function the case names: `body` `move` is `move`,
/// `skills` `run` is `run_skill`, a setting of `pai-actions` is its own name.
pub fn act_call(actor: &str, verb: &str, setting: &Value) -> (String, Value) {
    match (actor, verb) {
        ("body", "move") => ("move".into(), json!({"move": setting})),
        ("skills", "run") => ("run_skill".into(), json!({"skill": setting})),
        // What it kept, in its words, if a decision lists it (the tip's does not yet: then a case
        // that wants a `remember` fails, labelled, and is not made to pass).
        ("memory", "remember") | (_, "remember") => ("remember".into(), json!({"text": setting})),
        ("actions", name) => (name.to_owned(), json!({"value": setting})),
        (_, verb) => (verb.to_owned(), json!({"setting": setting})),
    }
}

/// The `error.message` of a non-200 answer, or empty.
fn error_message(reader: &mut impl BufRead, chunked: bool, length: Option<usize>) -> String {
    let mut all = Vec::new();
    if chunked {
        while let Ok(Some(chunk)) = read_chunk(reader) {
            all.extend(chunk);
        }
    } else if let Some(n) = length {
        let _ = reader.take(n as u64).read_to_end(&mut all);
    } else {
        let _ = reader.read_to_end(&mut all);
    }
    serde_json::from_slice::<Value>(&all)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or_default()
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
