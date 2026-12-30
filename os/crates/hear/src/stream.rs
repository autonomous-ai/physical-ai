//! A connection to live speech to text: sound goes in as it is heard, results come back as they are made. Nova and
//! Parakeet take the same query and answer in the same shape, so one client does for both.
//!
//! It is opened before a line needs it and kept while nobody speaks. When it breaks, that is said once
//! ([`Said::Gone`]) and the line's sound is read whole by another way: nothing here waits or tries again.
use crate::{
    net, talk,
    turn::BLOCK,
    words::{self, Heard},
};
use futures_util::{SinkExt, StreamExt};
use pai_ipc::near::Near;
use std::{io, sync::Arc, time::Duration};
use tokio::{sync::mpsc, task::AbortHandle, time::timeout};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
    tungstenite::{
        self, Message,
        client::IntoClientRequest,
        http::{HeaderValue, Uri},
        protocol::WebSocketConfig,
    },
};

const CONNECT: Duration = Duration::from_secs(5);
/// The service closes a socket that hears nothing for 10 s.
const KEEP_ALIVE: Duration = Duration::from_secs(5);
/// What may wait to be written: 6 s of sound in blocks of 10 ms, longer than a connection may take to open. More
/// means the service stopped reading.
const QUEUE: usize = 600;
const MAX_MESSAGE: usize = 1 << 20;

/// Which service, and what it is told once, as the connection opens.
#[derive(Clone)]
pub struct Service {
    /// `wss://…`; plain `ws://` to this computer alone.
    pub address: String,
    pub key: String,
    /// The word before the key where a whole line is read: the relay's is another than Deepgram's. Live it is Deepgram's
    /// for both.
    pub signs: &'static str,
    pub language: String,
    /// The words it is told to listen for, the lamp's name first.
    pub terms: Vec<String>,
    /// What stands behind an address's base.
    pub path: &'static str,
    /// The relay's nearer server; made by default it names none.
    pub near: Near,
}

/// `base` as a live connection has it.
pub(crate) fn socket(base: &str) -> String {
    (base.replacen("https://", "wss://", 1)).replacen("http://127.0.0.1", "ws://127.0.0.1", 1)
}

/// The nearer server something is asked at, and who named it.
#[derive(Clone)]
pub struct Nearer {
    near: Near,
    base: String,
}

impl Nearer {
    /// It didn't answer, or not to the end: it is left alone until the relay has been asked again.
    pub fn failed(&self, why: &str) {
        self.near.failed(&self.base, why);
    }
}

impl std::fmt::Debug for Service {
    /// Never its key, nor its address, which may hold one.
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("speech to text")
    }
}

impl Service {
    /// The same service at the nearer server, while one is named that hasn't failed.
    pub fn nearer(&self) -> Option<(Self, Nearer)> {
        let base = self.near.now()?;
        let at = base.trim_end_matches('/');
        let at = if self.address.starts_with("ws") {
            socket(at)
        } else {
            at.to_owned()
        };
        let there = Self {
            address: format!("{at}/{}", self.path),
            ..self.clone()
        };
        let near = self.near.clone();
        Some((there, Nearer { near, base }))
    }

    fn uri(&self) -> io::Result<Uri> {
        let asked = [
            ("model", "nova-3-general"),
            ("encoding", "linear16"),
            ("sample_rate", "16000"),
            ("channels", "1"),
            ("language", self.language.as_str()),
            ("smart_format", "true"),
            ("interim_results", "true"),
            ("endpointing", "300"),
            ("vad_events", "true"),
        ];
        let terms = self.terms.iter().map(|term| ("keyterm", term.as_str()));
        net::address(
            &self.address,
            &net::query(asked.into_iter().chain(terms)),
            "wss",
            "ws",
        )
    }
}

/// What comes back.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Heard(Heard),
    /// It ended, and why, in words for the journal: never what anybody said.
    Gone(String),
}

enum Out {
    Sound(Vec<u8>),
    Recording(Vec<i16>),
    Ask,
    /// A line begins: what is heard from now on is told there.
    Line(mpsc::UnboundedSender<Said>),
    /// The line is read: nothing more comes.
    Close,
}

/// Dropped, it is cut at once, and sound still waiting to go out goes nowhere: the senses may have shut.
/// [`Stream::close`] ends one whose line is read. One line's part of a talk's leaves that open either way.
pub struct Stream {
    carries: Option<AbortHandle>,
    out: mpsc::Sender<Out>,
    said: mpsc::UnboundedReceiver<Said>,
    /// The nearer server, if it is open there.
    nearer: Option<Nearer>,
    /// The talk's, of which this is one line's part.
    of: Option<Arc<Stream>>,
    /// Until all of the line has gone in, and been asked for.
    turn: Option<talk::Turn>,
    /// Nothing has gone in since it was asked.
    asked: bool,
}

impl Stream {
    /// The part of `talk` for the line that begins now: its times begin with it. None when the talk's is gone.
    pub(crate) fn line(talk: &Arc<Self>, turn: talk::Turn) -> Option<Self> {
        let (says, said) = mpsc::unbounded_channel();
        talk.out.try_send(Out::Line(says)).ok()?;
        Some(Self {
            carries: None,
            out: talk.out.clone(),
            said,
            nearer: talk.nearer.clone(),
            of: Some(talk.clone()),
            turn: Some(turn),
            asked: true,
        })
    }

    /// At the nearer server while there is one; at the relay's own address where there is none, or it
    /// doesn't open.
    pub async fn open(service: &Service) -> io::Result<Self> {
        if let Some((there, nearer)) = service.nearer() {
            match Self::open_at(&there).await {
                Ok(mut stream) => {
                    stream.nearer = Some(nearer);
                    return Ok(stream);
                }
                Err(error) => nearer.failed(&error.to_string()),
            }
        }
        Self::open_at(service).await
    }

    /// It broke in the middle of a line, or didn't tell its last words.
    pub fn failed(&self, why: &str) {
        if let Some(nearer) = &self.nearer {
            nearer.failed(why);
        }
        // The next line of the talk begins with another.
        if let Some(carries) = self.of.as_ref().and_then(|talk| talk.carries.as_ref()) {
            carries.abort();
        }
    }

    async fn open_at(service: &Service) -> io::Result<Self> {
        let mut request = (service.uri()?.into_client_request()).map_err(told)?;
        let mut key = HeaderValue::from_str(&format!("Token {}", service.key))
            .map_err(|_| io::Error::other("speech to text: the key can't be sent"))?;
        key.set_sensitive(true);
        request.headers_mut().insert("authorization", key);
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let secure = Connector::Rustls(Arc::new(net::tls()?));
        let opening = connect_async_tls_with_config(request, Some(limits), true, Some(secure));
        let (socket, _) = (timeout(CONNECT, opening).await)
            .map_err(|_| io::Error::other("speech to text: no connection in time"))?
            .map_err(told)?;
        // What the system itself still holds as it is cut isn't sent either.
        let wire = match socket.get_ref() {
            MaybeTlsStream::Rustls(secure) => secure.get_ref().0,
            MaybeTlsStream::Plain(plain) => plain,
            _ => return Err(io::Error::other("speech to text: no connection")),
        };
        wire.set_zero_linger()?;
        let (out, sounds) = mpsc::channel(QUEUE);
        let (says, said) = mpsc::unbounded_channel();
        let carries = tokio::spawn(async move {
            let mut lines = Lines(vec![(0, says)]);
            let why = carry(socket, sounds, &mut lines).await;
            for (_, says) in lines.0 {
                let _ = says.send(Said::Gone(why.clone()));
            }
        });
        Ok(Self {
            carries: Some(carries.abort_handle()),
            out,
            said,
            nearer: None,
            of: None,
            turn: None,
            asked: true,
        })
    }

    /// Once on opening a reader beside speech already in progress. The captured part can
    /// exceed the live queue before the writer has had even one turn. Queue that recording
    /// as one, still sent in the usual blocks, ahead of any new speech.
    pub fn start_with(&mut self, samples: &[i16]) -> bool {
        self.out.try_send(Out::Recording(samples.to_vec())).is_ok()
    }

    /// Hands on `samples`, 16 kHz mono, in blocks as they were heard: of a longer message Parakeet keeps the first
    /// 0.12 s and drops the rest without a word, which was the start of each line (hear-m2 on #12964, 26 Dec). False when
    /// the service stopped reading or is gone: never waits.
    pub fn hear(&mut self, samples: &[i16]) -> bool {
        self.asked = false;
        samples.chunks(BLOCK).all(|block| {
            let bytes = block.iter().flat_map(|s| s.to_le_bytes()).collect();
            self.out.try_send(Out::Sound(bytes)).is_ok()
        })
    }

    /// Asks for the words of everything sent so far, now. The answer has [`Heard::asked_for`].
    pub fn ask(&mut self) -> bool {
        self.asked = self.out.try_send(Out::Ask).is_ok();
        self.asked
    }

    /// All of the line has gone in. Its words end here, before those of the talk's next line begin.
    pub fn over(&mut self) {
        if self.turn.is_some() && !self.asked {
            self.ask();
        }
        self.turn = None;
    }

    /// The line is read, so the service is told that this is all.
    pub fn close(mut self) {
        if self.of.is_none() && self.out.try_send(Out::Close).is_ok() {
            self.carries = None;
        }
    }

    /// Whether the service is still there: one kept open while nobody spoke may have gone, or be at a nearer server
    /// that failed since.
    pub fn there(&self) -> bool {
        let nearer = self.nearer.as_ref();
        !self.out.is_closed() && !nearer.is_some_and(|there| there.near.is_left(&there.base))
    }

    /// The next result. `Gone` is the last; none after it.
    pub async fn said(&mut self) -> Option<Said> {
        self.said.recv().await
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(carries) = &self.carries {
            carries.abort();
        }
        self.over();
    }
}

/// A failure in words that hold no address and no key.
fn told(error: tungstenite::Error) -> io::Error {
    io::Error::other(match error {
        tungstenite::Error::Http(answer) => {
            format!("speech to text: refused, HTTP {}", answer.status().as_u16())
        }
        tungstenite::Error::Io(error) => format!("speech to text: {}", error.kind()),
        _ => "speech to text: no connection".to_owned(),
    })
}

/// The lines whose results still come, the oldest first, each with the sample at which it began.
struct Lines(Vec<(usize, mpsc::UnboundedSender<Said>)>);

impl Lines {
    /// Tells `heard` to the line it belongs to. All of a line has been asked for before the next one's sound goes in, so a
    /// result lies in one of them: the one its middle is in, as its ends are only as exact as the service rounds. One with no
    /// length, just between two, is the older one's answer.
    fn tell(&mut self, heard: Heard) {
        let middle = f64::midpoint(heard.from, heard.to);
        let began = |(from, _): &(usize, _)| *from as f64 / 16_000.0;
        let Some(at) = self.0.iter().rposition(|line| began(line) < middle) else {
            return;
        };
        let from = began(&self.0[at]);
        let _ = self.0[at].1.send(Said::Heard(heard.since(from)));
        // Results come in the order of the sound, so a line that nobody reads any more gets no other.
        let mut seen = 0;
        self.0.retain(|(_, says)| {
            seen += 1;
            seen > at || !says.is_closed()
        });
    }
}

/// Carries sound out and results in until either side ends; why it ended.
async fn carry(
    socket: WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
    mut sounds: mpsc::Receiver<Out>,
    lines: &mut Lines,
) -> String {
    let (mut write, mut read) = socket.split();
    let mut samples = 0;
    let mut recording = Vec::<i16>::new().into_iter();
    loop {
        // Stay receptive to results and cancellation while catching up.
        let next = async {
            if recording.as_slice().is_empty() {
                return sounds.recv().await;
            }
            let bytes = recording
                .by_ref()
                .take(BLOCK)
                .flat_map(i16::to_le_bytes)
                .collect();
            Some(Out::Sound(bytes))
        };
        tokio::select! {
            out = timeout(KEEP_ALIVE, next) => {
                let message = match out {
                    Ok(Some(Out::Sound(bytes))) => {
                        samples += bytes.len() / 2;
                        Message::binary(bytes)
                    }
                    Ok(Some(Out::Line(says))) => {
                        lines.0.push((samples, says));
                        continue;
                    }
                    Ok(Some(Out::Recording(samples))) => {
                        recording = samples.into_iter();
                        continue;
                    }
                    Ok(Some(Out::Ask)) => Message::text(r#"{"type":"Finalize"}"#),
                    Err(_) => Message::text(r#"{"type":"KeepAlive"}"#),
                    Ok(Some(Out::Close) | None) => {
                        let _ = write.send(Message::text(r#"{"type":"CloseStream"}"#)).await;
                        // It closes its side once it has that.
                        let _ = timeout(CONNECT, async { while let Some(Ok(_)) = read.next().await {} }).await;
                        return "closed".to_owned();
                    }
                };
                if let Err(error) = write.send(message).await {
                    return told(error).to_string();
                }
            }
            message = read.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    if let Some(heard) = words::heard(&text) {
                        lines.tell(heard);
                    }
                }
                Some(Ok(Message::Close(_))) | None => return "speech to text closed it".to_owned(),
                Some(Ok(_)) => {}
                Some(Err(error)) => return told(error).to_string(),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};

    fn service(address: String) -> Service {
        Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: vec!["Lamp".into(), "Hey Lamp".into()],
            path: "ws/listen",
            near: Near::default(),
        }
    }

    const SAID: [&str; 3] = ["Hey Lamp.", "What time is it?", "Thanks."];

    /// A service that answers a `Finalize` with how much sound it had, and ends after `answers` of them. What it was
    /// asked as it opened comes back too.
    async fn listener(answers: usize) -> (String, Arc<Mutex<Vec<String>>>) {
        late(answers, 1).await
    }

    /// The same, which answers none before it was asked `behind` times.
    async fn late(answers: usize, behind: usize) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/ws/listen", listener.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let seen = got.clone();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            #[allow(clippy::result_large_err)] // tungstenite's own type
            let opened = |request: &Request, answer: Response| -> Result<Response, ErrorResponse> {
                let key = request.headers()["authorization"].to_str().unwrap();
                let mut seen = seen.lock().unwrap();
                seen.push(format!("{} {key}", request.uri()));
                Ok(answer)
            };
            let mut socket = tokio_tungstenite::accept_hdr_async(socket, opened)
                .await
                .unwrap();
            let (mut bytes, mut answered) = (0, 0);
            let (mut from, mut waits) = (0.0, Vec::new());
            while answered < answers
                && let Some(Ok(message)) = socket.next().await
            {
                match message {
                    // As Parakeet does: 0.12 s of a message, and the rest is dropped.
                    Message::Binary(sound) => bytes += sound.len().min(3_840),
                    Message::Text(text) if text.contains("Finalize") => {
                        answered += 1;
                        let seconds = bytes as f64 / 2.0 / 16_000.0;
                        let result = serde_json::json!({
                            "type": "Results", "is_final": true, "from_finalize": true,
                            "start": from, "duration": seconds - from,
                            "channel": {"alternatives": [{"transcript": SAID[answered - 1]}]},
                        });
                        from = seconds;
                        waits.push(result);
                        if answered < behind {
                            continue;
                        }
                        let started = r#"{"type":"SpeechStarted","timestamp":0.0}"#;
                        socket.send(Message::text(started)).await.unwrap();
                        for result in waits.drain(..) {
                            let result = Message::text(result.to_string());
                            socket.send(result).await.unwrap();
                        }
                    }
                    _ => {}
                }
            }
            let _ = socket.close(None).await;
        });
        (address, got)
    }

    /// On the single-thread test runtime the writer cannot run until the next yield.
    pub(crate) async fn with_full_queue() -> Stream {
        let (address, _) = listener(1).await;
        let mut stream = Stream::open(&service(address)).await.unwrap();
        assert!(stream.start_with(&vec![7; (QUEUE + 1) * BLOCK]));
        assert!(stream.hear(&vec![8; (QUEUE - 1) * BLOCK]));
        stream
    }

    #[tokio::test]
    async fn a_call_after_more_than_a_queue_of_radio_gets_all_of_it() {
        let (address, _) = listener(1).await;
        let mut stream = Stream::open(&service(address)).await.unwrap();
        let before = vec![7; (QUEUE + 1) * BLOCK];
        assert!(stream.start_with(&before));
        assert!(stream.hear(&[8; BLOCK]));
        assert!(stream.ask());
        let Some(Said::Heard(heard)) = stream.said().await else {
            panic!("no words")
        };
        assert_eq!(heard.to, (before.len() + BLOCK) as f64 / 16_000.0);
    }

    #[tokio::test]
    async fn sound_goes_in_and_its_words_come_back_when_asked() {
        let (address, got) = listener(1).await;
        let mut stream = Stream::open(&service(address)).await.unwrap();
        // The start of a line comes at once.
        assert!(stream.hear(&[7; 9_600]));
        for _ in 0..20 {
            assert!(stream.hear(&[7; 320]));
        }
        assert!(stream.ask());
        let Some(Said::Heard(heard)) = stream.said().await else {
            panic!("no words")
        };
        assert_eq!((heard.words.as_str(), heard.to), ("Hey Lamp.", 1.0));
        assert!(heard.r#final && heard.asked_for);
        // Then the service ended it: said once, and nothing more is taken.
        assert_eq!(
            stream.said().await,
            Some(Said::Gone("speech to text closed it".into()))
        );
        assert_eq!(stream.said().await, None);
        assert!(!stream.hear(&[7; 320]) && !stream.there());
        let opened = got.lock().unwrap()[0].clone();
        assert!(opened.starts_with("/ws/listen?model=nova-3-general&encoding=linear16"));
        assert!(
            opened.ends_with("&keyterm=Lamp&keyterm=Hey%20Lamp Token the-key"),
            "{opened}"
        );
    }

    /// Two lines of a talk in one connection: each has the words of its own sound, in its own time. The second one's sound
    /// goes in when all of the first one's has. When one hangs, the next one doesn't begin there.
    #[tokio::test]
    async fn a_talks_lines_go_through_one_connection_one_after_the_other() {
        let (address, got) = listener(3).await;
        let (service, talk) = (service(address), talk::Reader::default());
        let mut first = talk.line(&service).await.unwrap();
        assert!(first.hear(&[7; 16_000]));
        let soon = Duration::from_millis(50);
        assert!(timeout(soon, talk.line(&service)).await.is_err());
        assert!(first.ask());
        // Asked at a pause, it goes on.
        assert!(timeout(soon, talk.line(&service)).await.is_err());
        first.over();
        says(&mut first, SAID[0], 1.0).await;
        first.close();
        let mut second = talk.line(&service).await.unwrap();
        assert!(second.hear(&[7; 8_000]) && second.ask());
        second.over();
        says(&mut second, SAID[1], 0.5).await;
        assert_eq!(got.lock().unwrap().len(), 1);
        second.failed("no last words in time");
        assert!(matches!(second.said().await, None | Some(Said::Gone(_))));
        assert!(talk.line(&service).await.is_none());
    }

    /// On a link where no connection opens in time, a line that waited behind an opening that failed doesn't open its
    /// own: it is read whole at once, not a whole wait later. One that comes after the failure opens anew.
    #[tokio::test]
    async fn a_line_behind_an_opening_that_failed_does_not_open_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        // It takes each connection and never answers.
        let mute = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/ws/listen", mute.local_addr().unwrap());
        let took = Arc::new(AtomicUsize::new(0));
        let taking = took.clone();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = mute.accept().await {
                taking.fetch_add(1, Ordering::SeqCst);
                held.push(socket);
            }
        });
        let (service_now, talk) = (service(address), talk::Reader::default());
        let began = tokio::time::Instant::now();
        let (first, second) = tokio::join!(talk.line(&service_now), talk.line(&service_now));
        assert!(first.is_none() && second.is_none());
        assert_eq!(took.load(Ordering::SeqCst), 1);
        assert!(began.elapsed() < CONNECT + Duration::from_secs(1));
        let (address, _) = listener(1).await;
        assert!(talk.line(&service(address)).await.is_some());
    }

    /// The answer about a line comes when the next one has begun, at lengths whose sum of hundredths falls short. Of a line
    /// that was cut nobody gets it.
    #[tokio::test]
    async fn a_late_answer_goes_to_the_line_it_is_about() {
        for (length, cut) in [(33_280, false), (80_000, false), (33_280, true)] {
            let (address, _) = late(2, 2).await;
            let (service, talk) = (service(address), talk::Reader::default());
            let mut first = talk.line(&service).await.unwrap();
            assert!(first.hear(&vec![7; length]));
            let first = if cut {
                drop(first);
                None
            } else {
                assert!(first.ask());
                first.over();
                Some(first)
            };
            let mut second = talk.line(&service).await.unwrap();
            assert!(second.hear(&[7; 8_000]) && second.ask());
            if let Some(mut first) = first {
                says(&mut first, SAID[0], length as f64 / 16_000.0).await;
            }
            says(&mut second, SAID[1], 0.5).await;
        }
    }

    /// The next result is these words, up to `to` seconds of the line.
    async fn says(line: &mut Stream, words: &str, to: f64) {
        let Some(Said::Heard(heard)) = line.said().await else {
            panic!("no words")
        };
        assert_eq!(heard.words, words);
        assert!((heard.to - to).abs() < 0.001, "{} for {to}", heard.to);
    }

    /// A service that reads nothing until the line's stream has ended, given `most` bytes of sound or as much as is
    /// taken: what was given, what it got, and whether it was told that this is all.
    async fn slow(most: usize, end: impl FnOnce(Stream)) -> (usize, usize, bool) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/ws/listen", listener.local_addr().unwrap());
        let (ended, end_seen) = tokio::sync::oneshot::channel();
        let service_end = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(socket).await.unwrap();
            end_seen.await.unwrap();
            let (mut bytes, mut told) = (0, false);
            while let Some(Ok(message)) = socket.next().await {
                match message {
                    Message::Binary(sound) => bytes += sound.len(),
                    Message::Text(text) if text.contains("CloseStream") => {
                        told = true;
                        break;
                    }
                    _ => {}
                }
            }
            (bytes, told)
        });
        let mut stream = Stream::open(&service(address)).await.unwrap();
        let mut sent = 0;
        let mut full = 0;
        while sent < most && full < 20 {
            if stream.hear(&[7; 160]) {
                (sent, full) = (sent + 320, 0);
            } else {
                full += 1;
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        end(stream);
        tokio::time::sleep(Duration::from_millis(50)).await;
        ended.send(()).unwrap();
        let (got, told) = service_end.await.unwrap();
        (sent, got, told)
    }

    #[tokio::test]
    async fn a_stream_dropped_sends_none_of_the_sound_that_waits() {
        // Until the way is full: only then does any wait here.
        let (sent, got, told) = slow(usize::MAX, drop).await;
        assert!(!told);
        assert!(got + QUEUE * 320 <= sent, "{got} of {sent}");
    }

    #[tokio::test]
    async fn a_stream_closed_sends_all_of_it_and_says_so() {
        assert_eq!(slow(160_000, Stream::close).await, (160_000, 160_000, true));
    }

    #[tokio::test]
    async fn no_connection_is_said_with_no_address_and_no_key() {
        let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("ws://{}/ws/listen", free.local_addr().unwrap());
        drop(free);
        let error = Stream::open(&service(address))
            .await
            .err()
            .unwrap()
            .to_string();
        assert_eq!(error, "speech to text: connection refused");
    }

    /// `own`, whose nearer server is at `base`.
    fn with_nearer(own: Service, base: String) -> Service {
        let now = pai_msgs::RelayNear {
            read_us: 1,
            listening: Some(base),
            ..Default::default()
        };
        own.near.told(pai_ipc::near::Service::Listening, &now);
        own
    }

    #[tokio::test]
    async fn it_opens_at_the_nearer_server_and_at_the_relays_own_when_that_one_is_gone() {
        let (own, at_own) = listener(1).await;
        let (there, at_near) = listener(1).await;
        let base = there.strip_suffix("/ws/listen").unwrap();
        let base = format!("{}/v1/", base.replacen("ws", "http", 1));
        let service = with_nearer(service(own), base);
        let mut stream = Stream::open(&service).await.unwrap();
        let opened = at_near.lock().unwrap()[0].clone();
        assert!(opened.starts_with("/v1/ws/listen?model="), "{opened}");
        assert!(opened.ends_with("Token the-key"));
        assert!(at_own.lock().unwrap().is_empty());
        assert!(stream.hear(&[7; 320]) && stream.ask());
        assert!(matches!(stream.said().await, Some(Said::Heard(_))));

        // One that is let go is no fault of the server's.
        drop(stream);
        assert!(service.nearer().is_some());
        // Nobody takes a second connection there.
        let stream = Stream::open(&service).await.unwrap();
        assert!(stream.nearer.is_none() && service.nearer().is_none());
        assert_eq!(at_own.lock().unwrap().len(), 1);
    }

    /// The next line's connection is opened ahead: the nearer server that broke in this one isn't used for it.
    #[tokio::test]
    async fn one_opened_ahead_at_a_server_that_failed_since_is_not_there() {
        let (there, _got) = listener(1).await;
        let base = there.strip_suffix("/ws/listen").unwrap();
        let own = service("ws://127.0.0.1:1/ws/listen".into());
        let service = with_nearer(own, base.replacen("ws", "http", 1));
        let ahead = Stream::open(&service).await.unwrap();
        assert!(ahead.there());
        let (_, other) = service.nearer().unwrap();
        other.failed("a test");
        assert!(!ahead.there());
    }
}
