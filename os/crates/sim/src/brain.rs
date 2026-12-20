//! Brain v3's first loop on the virtual lamp (`--brain`, `docs/brain-v3-mvp.md`, `docs/brain-v3-try.md`): the Brain v3
//! programs beside the lamp, as their product units start them, and the voice's hand-over pointed at `pai-mind`.
//!
//! - `pai-posture` turns the body's joints into folded or standing (`body/posture`).
//! - `pai-mind` takes a heard line and answers it. It serves the voice's existing hand-over: `POST /v1/chat/completions`,
//!   streamed, on loopback (the voice's `PAI_SECOND_CHAT=agent` with `PAI_SECOND_AGENT_URL`).
//! - The grown `pai-world` already runs on every virtual lamp (`kit_parts::world_view`).
//! - The choice is `pai-policy`: pai-sim starts it with `--full`, the container's entrypoint otherwise; `--brain` adds the
//!   choice's switch to that line ([`CHOICE_SWITCHES`]).
//!
//! With the real voice (`--real-voice=second` and the team's relay key) the voice hands each final line to `pai-mind`. With no
//! key, the stand-in voice does the same over the same wire ([`hand_over`]), so `pai-sim hear TEXT DIR` reaches the mind and
//! the answer is spoken on the say socket. A program that is not beside pai-sim is left out with one line; the lamp runs on.
use pai_bus::Bus;
use pai_msgs::Speech;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The switch that starts the Brain v3 programs beside the lamp.
pub const FLAG: &str = "--brain";
/// Where `pai-mind` listens unless `--mind-listen ADDR` names another loopback address.
pub const MIND_ADDRESS: &str = "127.0.0.1:7736";
/// The voice's chat route that hands a final line to a local agent (pai-voice's `PAI_SECOND_CHAT`).
pub const CHAT_ENVIRONMENT: &str = "PAI_SECOND_CHAT";
/// The local agent's address the voice posts to (pai-voice's `PAI_SECOND_AGENT_URL`, loopback `/v1` only).
pub const AGENT_URL_ENVIRONMENT: &str = "PAI_SECOND_AGENT_URL";
pub const POSTURE_PROGRAM: &str = "pai-posture";
pub const MIND_PROGRAM: &str = "pai-mind";
/// The switches `--brain` adds to `pai-policy`'s line, so that it is the choice (impulses in, a go at an opening).
pub const CHOICE_SWITCHES: &[&str] = &["--choice"];
/// How long the stand-in voice waits for the mind's whole answer (the design's "never past three" is the first word's bound;
/// this one only stops a stuck mind from holding the hand-over).
const ANSWER_WAIT: Duration = Duration::from_secs(20);

/// Whether `--brain` was given.
pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|arg| arg == FLAG)
}

/// The mind's address: `--mind-listen ADDR` or [`MIND_ADDRESS`]. Only a loopback address with a port is taken, as the voice takes
/// only a loopback agent.
pub fn mind_address(args: &[String]) -> Result<SocketAddr, String> {
    let given = args
        .iter()
        .position(|arg| arg == "--mind-listen")
        .map(|at| {
            args.get(at + 1)
                .cloned()
                .ok_or_else(|| "--mind-listen needs an address, 127.0.0.1:PORT".to_owned())
        })
        .transpose()?;
    let text = given.as_deref().unwrap_or(MIND_ADDRESS);
    let address: SocketAddr = text
        .parse()
        .map_err(|_| format!("--mind-listen {text}: expected 127.0.0.1:PORT or [::1]:PORT"))?;
    if !address.ip().is_loopback() || address.port() == 0 {
        return Err(format!(
            "--mind-listen {text}: the mind listens on this computer's loopback only, with a port"
        ));
    }
    Ok(address)
}

/// The address the voice is told: `http://127.0.0.1:PORT/v1` (or `[::1]`), the one form pai-voice's agent route accepts.
pub fn agent_url(address: SocketAddr) -> String {
    format!("http://{address}/v1")
}

/// The voice's settings for the hand-over to the mind, over its route's own chat: the line goes to `pai-mind`, and speech to
/// text and text to speech stay the route's.
pub fn voice_environment(address: SocketAddr) -> Vec<(String, String)> {
    vec![
        (CHAT_ENVIRONMENT.to_owned(), "agent".to_owned()),
        (AGENT_URL_ENVIRONMENT.to_owned(), agent_url(address)),
    ]
}

/// The voice's prepared settings with the hand-over put in place of its chat route (one value each).
pub fn hand_voice_to_mind(set: &mut Vec<(String, String)>, address: SocketAddr) {
    set.retain(|(name, _)| name != CHAT_ENVIRONMENT && name != AGENT_URL_ENVIRONMENT);
    set.extend(voice_environment(address));
}

/// One program to start beside the lamp.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// The Brain v3 programs whose binaries are in `bin`, on the lamp's bus, as their product units start them; and a line for each
/// one that is not there. The mind keeps what it needs in `DIR/brain/mind` (0700).
pub fn parts(
    bin: &Path,
    bus_root: &Path,
    dir: &Path,
    mind: SocketAddr,
) -> io::Result<(Vec<Part>, Vec<String>)> {
    let bus = bus_root.display().to_string();
    let (mut parts, mut missing) = (Vec::new(), Vec::new());
    let posture = bin.join(POSTURE_PROGRAM);
    if posture.is_file() {
        parts.push(Part {
            name: POSTURE_PROGRAM,
            program: posture,
            args: words(&["--zone", "system", "--bus-root", &bus]),
        });
    } else {
        missing.push(format!(
            "no {POSTURE_PROGRAM} beside pai-sim: no body/posture, the world view does not know folded from standing"
        ));
    }
    let program = bin.join(MIND_PROGRAM);
    if program.is_file() {
        let folder = dir.join("brain/mind");
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        parts.push(Part {
            name: MIND_PROGRAM,
            program,
            args: words(&[
                "--zone",
                "system",
                "--bus-root",
                &bus,
                "--listen",
                &mind.to_string(),
                "--dir",
                &folder.display().to_string(),
            ]),
        });
    } else {
        missing.push(format!(
            "no {MIND_PROGRAM} beside pai-sim: a heard line is answered as before, not by the new mind"
        ));
    }
    Ok((parts, missing))
}

/// `pai-policy`'s arguments with the choice's switches added once, before `--bus-root` (the product unit's order).
pub fn with_choice(mut args: Vec<String>) -> Vec<String> {
    let at = args
        .iter()
        .position(|arg| arg == "--bus-root")
        .unwrap_or(args.len());
    for switch in CHOICE_SWITCHES.iter().rev() {
        if !args.iter().any(|arg| arg == switch) {
            args.insert(at, (*switch).to_owned());
        }
    }
    args
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}

/// The stand-in voice's hand-over, for a lamp with no voice key: each finished line heard on `voice/heard` (`pai-sim hear TEXT
/// DIR`, the page's phrase) goes to the mind as the real voice sends it, and the mind's answer is said on the lamp's say socket,
/// which the stand-in voice speaks. One line at a time, in order. Runs until the bus goes.
pub fn hand_over(bus: &Bus, mind: SocketAddr, say_socket: &Path) -> io::Result<()> {
    let mut heard = bus.subscribe_typed(Speech::TOPICS[0], "sim_mind_hand_over", Speech::TYPE)?;
    loop {
        let Some(message) = heard.recv(Duration::from_secs(1))? else {
            continue;
        };
        let Ok(line) = message.parse::<Speech>() else {
            continue;
        };
        if !line.finished || line.text.trim().is_empty() {
            continue;
        }
        let asked = Instant::now();
        match ask_mind(mind, line.text.trim()) {
            Ok(answer) if answer.words.trim().is_empty() => {
                eprintln!(
                    "pai-sim: the mind answered with no words in {} ms (first piece at {} ms)",
                    asked.elapsed().as_millis(),
                    answer.first_ms.unwrap_or(0)
                );
            }
            Ok(answer) => {
                eprintln!(
                    "pai-sim: the mind answered {} characters, its first piece at {} ms, whole at {} ms",
                    answer.words.chars().count(),
                    answer.first_ms.unwrap_or(0),
                    asked.elapsed().as_millis()
                );
                if let Err(error) = say(say_socket, answer.words.trim()) {
                    eprintln!("pai-sim: the mind's answer was not said ({error})");
                }
            }
            Err(error) => eprintln!("pai-sim: the mind did not answer ({error})"),
        }
    }
}

/// The mind's answer: its words, and when its first piece came.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub words: String,
    pub first_ms: Option<u128>,
}

/// One line to the mind, as the voice's agent route sends it (`model` `lamp-mind`, streamed, the line as the one user message),
/// and its answer's words gathered from the stream.
pub fn ask_mind(mind: SocketAddr, words: &str) -> io::Result<Answer> {
    let body = json!({
        "model": "lamp-mind",
        "stream": true,
        "messages": [{"role": "user", "content": words}],
    })
    .to_string();
    let started = Instant::now();
    let mut stream = TcpStream::connect_timeout(&mind, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(ANSWER_WAIT))?;
    write!(
        stream,
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {mind}\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    let mut reader = BufReader::new(stream);
    let mut status = String::new();
    reader.read_line(&mut status)?;
    let code = status.split_whitespace().nth(1).unwrap_or("");
    if code != "200" {
        return Err(io::Error::other(format!("the mind said HTTP {code}")));
    }
    let mut chunked = false;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            return Err(io::Error::other("the mind closed before its answer"));
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("transfer-encoding")
            && value.trim().eq_ignore_ascii_case("chunked")
        {
            chunked = true;
        }
    }
    let mut answer = Answer::default();
    let mut events = Events::default();
    let mut piece = |bytes: &[u8], answer: &mut Answer| -> bool {
        for text in events.feed(bytes) {
            if text.is_none() {
                return true;
            }
            if let Some(text) = text
                && !text.is_empty()
            {
                answer.first_ms.get_or_insert(started.elapsed().as_millis());
                answer.words.push_str(&text);
            }
        }
        false
    };
    if chunked {
        loop {
            let mut size = String::new();
            if reader.read_line(&mut size)? == 0 {
                break;
            }
            let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or(""), 16)
                .map_err(|_| io::Error::other("the mind's stream has a bad chunk"))?;
            if size == 0 {
                break;
            }
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes)?;
            let mut end = [0; 2];
            reader.read_exact(&mut end)?;
            if piece(&bytes, &mut answer) {
                break;
            }
        }
    } else {
        let mut bytes = [0; 4096];
        loop {
            let read = reader.read(&mut bytes)?;
            if read == 0 || piece(&bytes[..read], &mut answer) {
                break;
            }
        }
    }
    Ok(answer)
}

/// Server-sent events, fed in pieces of any size: each complete `data:` line gives its text (`choices[0].delta.content`, or a
/// whole answer's `message.content`), and `[DONE]` gives `None`.
#[derive(Default)]
struct Events {
    partial: Vec<u8>,
}

impl Events {
    fn feed(&mut self, bytes: &[u8]) -> Vec<Option<String>> {
        self.partial.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim_end().strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                out.push(None);
                break;
            }
            let Ok(value) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            let choice = &value["choices"][0];
            let text = choice["delta"]["content"]
                .as_str()
                .or_else(|| choice["message"]["content"].as_str())
                .unwrap_or("");
            out.push(Some(text.to_owned()));
        }
        out
    }
}

/// Says `text` on the lamp's say socket, as a skill asks the voice, and waits for its outcome.
fn say(socket: &Path, text: &str) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    writeln!(stream, "{}", json!({"text": text, "skill": "mind"}))?;
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut outcome = String::new();
    BufReader::new(stream).read_line(&mut outcome)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn args(list: &[&str]) -> Vec<String> {
        words(list)
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pai-sim-brain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_mind_listens_on_loopback_only_and_the_voice_is_told_its_v1_address() {
        assert_eq!(mind_address(&args(&[])).unwrap().to_string(), MIND_ADDRESS);
        let given = mind_address(&args(&["--mind-listen", "127.0.0.1:9100"])).unwrap();
        assert_eq!(agent_url(given), "http://127.0.0.1:9100/v1");
        assert_eq!(
            agent_url(mind_address(&args(&["--mind-listen", "[::1]:9100"])).unwrap()),
            "http://[::1]:9100/v1"
        );
        for refused in [
            "0.0.0.0:9100",
            "192.168.1.2:9100",
            "127.0.0.1:0",
            "localhost:9100",
        ] {
            assert!(
                mind_address(&args(&["--mind-listen", refused])).is_err(),
                "{refused}"
            );
        }
        assert!(mind_address(&args(&["--mind-listen"])).is_err());
    }

    #[test]
    fn the_voices_chat_route_is_replaced_by_the_hand_over_once() {
        let mut set = vec![
            ("PAI_VOICE_ROUTE".to_owned(), "second".to_owned()),
            (CHAT_ENVIRONMENT.to_owned(), "deepseek".to_owned()),
        ];
        let address = mind_address(&[]).unwrap();
        hand_voice_to_mind(&mut set, address);
        hand_voice_to_mind(&mut set, address);
        let chat: Vec<_> = set.iter().filter(|(n, _)| n == CHAT_ENVIRONMENT).collect();
        assert_eq!(chat, [&(CHAT_ENVIRONMENT.to_owned(), "agent".to_owned())]);
        let url: Vec<_> = set
            .iter()
            .filter(|(n, _)| n == AGENT_URL_ENVIRONMENT)
            .collect();
        assert_eq!(url.len(), 1);
        assert_eq!(url[0].1, "http://127.0.0.1:7736/v1");
        assert!(
            set.iter()
                .any(|(n, v)| n == "PAI_VOICE_ROUTE" && v == "second")
        );
    }

    #[test]
    fn each_program_starts_on_the_lamps_bus_only_when_its_binary_is_there() {
        let dir = folder("parts");
        let address = mind_address(&[]).unwrap();
        let (parts, missing) = parts(&dir, &dir.join("bus"), &dir, address).unwrap();
        assert!(parts.is_empty());
        assert_eq!(missing.len(), 2);
        assert!(missing[0].contains("no pai-posture beside pai-sim"));
        assert!(missing[1].contains("no pai-mind beside pai-sim"));
        for name in [POSTURE_PROGRAM, MIND_PROGRAM] {
            std::fs::write(dir.join(name), "#!/bin/sh\n").unwrap();
        }
        let (parts, missing) = super::parts(&dir, &dir.join("bus"), &dir, address).unwrap();
        assert!(missing.is_empty());
        let bus = dir.join("bus").display().to_string();
        assert_eq!(parts[0].name, POSTURE_PROGRAM);
        assert_eq!(
            parts[0].args,
            ["--zone", "system", "--bus-root", bus.as_str()]
        );
        assert_eq!(parts[1].name, MIND_PROGRAM);
        let mind = dir.join("brain/mind").display().to_string();
        assert_eq!(
            parts[1].args,
            [
                "--zone",
                "system",
                "--bus-root",
                bus.as_str(),
                "--listen",
                "127.0.0.1:7736",
                "--dir",
                mind.as_str()
            ]
        );
        let mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(dir.join("brain/mind"))
                .unwrap()
                .permissions(),
        );
        assert_eq!(mode & 0o777, 0o700);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_choice_switch_goes_in_once_before_the_bus_root() {
        let line = with_choice(args(&["--zone", "system", "--hello", "--bus-root", "/b"]));
        assert_eq!(
            line,
            [
                "--zone",
                "system",
                "--hello",
                "--choice",
                "--bus-root",
                "/b"
            ]
        );
        assert_eq!(with_choice(line.clone()), line);
        assert_eq!(with_choice(args(&["--zone"])), ["--zone", "--choice"]);
    }

    #[test]
    fn a_streamed_answer_is_gathered_across_pieces_of_any_size_until_done() {
        let stream = concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Yes, I'm \"}}]}\n\n",
            ": a comment\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"standing.\"}}]}\n\n",
            "data: [DONE]\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"after\"}}]}\n\n",
        );
        for size in [1, 7, stream.len()] {
            let mut events = Events::default();
            let mut words = String::new();
            let mut done = false;
            'feed: for piece in stream.as_bytes().chunks(size) {
                for text in events.feed(piece) {
                    match text {
                        Some(text) => words.push_str(&text),
                        None => {
                            done = true;
                            break 'feed;
                        }
                    }
                }
            }
            assert!(done, "size {size}");
            assert_eq!(words, "Yes, I'm standing.", "size {size}");
        }
    }

    /// A stand-in mind on loopback: it answers a streamed request, chunked or not, and keeps the request it took.
    fn mind_once(chunked: bool) -> (SocketAddr, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                request.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            request.push_str(&String::from_utf8(body).unwrap());
            let events = [
                "data: {\"choices\":[{\"delta\":{\"content\":\"I'm \"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"folded.\"}}]}\n\n",
                "data: [DONE]\n\n",
            ];
            let mut stream = stream;
            if chunked {
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
                for event in events {
                    write!(stream, "{:x}\r\n{event}\r\n", event.len()).unwrap();
                }
                write!(stream, "0\r\n\r\n").unwrap();
            } else {
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n{}",
                    events.concat()
                )
                .unwrap();
            }
            request
        });
        (address, handle)
    }

    #[test]
    fn a_line_goes_to_the_mind_as_the_voices_agent_route_sends_it_and_the_answer_comes_back() {
        for chunked in [false, true] {
            let (address, mind) = mind_once(chunked);
            let answer = ask_mind(address, "are you standing?").unwrap();
            assert_eq!(answer.words, "I'm folded.", "chunked {chunked}");
            assert!(answer.first_ms.is_some());
            let request = mind.join().unwrap();
            assert!(
                request.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"),
                "{request}"
            );
            let body: Value =
                serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            assert_eq!(
                body,
                json!({"model": "lamp-mind", "stream": true, "messages": [{"role": "user", "content": "are you standing?"}]})
            );
        }
    }

    #[test]
    fn a_mind_that_refuses_is_an_error_not_an_empty_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = [0; 1024];
            let _ = stream.read(&mut bytes);
            write!(
                stream,
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
        });
        let error = ask_mind(address, "hello").unwrap_err();
        assert!(error.to_string().contains("HTTP 503"), "{error}");
        handle.join().unwrap();
    }
}
