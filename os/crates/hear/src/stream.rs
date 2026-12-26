//! A connection to live speech to text: sound goes in as it is heard, results come back as they are made. Nova and
//! Parakeet take the same query and answer in the same shape, so one client does for both.
//!
//! It is opened before a line needs it and kept while nobody speaks. When it breaks, that is said once
//! ([`Said::Gone`]) and the line's sound is read whole by another way: nothing here waits or tries again.
use crate::{
    net,
    turn::BLOCK,
    words::{self, Heard},
};
use futures_util::{SinkExt, StreamExt};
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
}

impl std::fmt::Debug for Service {
    /// Never its key, nor its address, which may hold one.
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("speech to text")
    }
}

impl Service {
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
    Ask,
    /// The line is read: nothing more comes.
    Close,
}

/// Dropped, it is cut at once, and sound still waiting to go out goes nowhere: the senses may have shut.
/// [`Stream::close`] ends one whose line is read.
pub struct Stream {
    carries: Option<AbortHandle>,
    out: mpsc::Sender<Out>,
    said: mpsc::UnboundedReceiver<Said>,
}

impl Stream {
    pub async fn open(service: &Service) -> io::Result<Self> {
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
            let why = carry(socket, sounds, &says).await;
            let _ = says.send(Said::Gone(why));
        });
        Ok(Self {
            carries: Some(carries.abort_handle()),
            out,
            said,
        })
    }

    /// Hands on `samples`, 16 kHz mono, in blocks as they were heard: of a longer message Parakeet keeps the first
    /// 0.12 s and drops the rest without a word, which was the start of each line (hear-m2 on #12964, 26 Dec). False when
    /// the service stopped reading or is gone: never waits.
    pub fn hear(&mut self, samples: &[i16]) -> bool {
        samples.chunks(BLOCK).all(|block| {
            let bytes = block.iter().flat_map(|s| s.to_le_bytes()).collect();
            self.out.try_send(Out::Sound(bytes)).is_ok()
        })
    }

    /// Asks for the words of everything sent so far, now. The answer has [`Heard::asked_for`].
    pub fn ask(&mut self) -> bool {
        self.out.try_send(Out::Ask).is_ok()
    }

    /// The line is read, so the service is told that this is all.
    pub fn close(mut self) {
        if self.out.try_send(Out::Close).is_ok() {
            self.carries = None;
        }
    }

    /// Whether the service is still there: one kept open while nobody spoke may have gone.
    pub fn there(&self) -> bool {
        !self.out.is_closed()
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

/// Carries sound out and results in until either side ends; why it ended.
async fn carry(
    socket: WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>,
    mut sounds: mpsc::Receiver<Out>,
    says: &mpsc::UnboundedSender<Said>,
) -> String {
    let (mut write, mut read) = socket.split();
    loop {
        tokio::select! {
            out = timeout(KEEP_ALIVE, sounds.recv()) => {
                let message = match out {
                    Ok(Some(Out::Sound(bytes))) => Message::binary(bytes),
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
                        let _ = says.send(Said::Heard(heard));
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
mod tests {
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
        }
    }

    /// A service that answers a `Finalize` with how much sound it had, and ends after `answers` of them. What it was
    /// asked as it opened comes back too.
    async fn listener(answers: usize) -> (String, Arc<Mutex<Vec<String>>>) {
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
                            "start": 0.0, "duration": seconds,
                            "channel": {"alternatives": [{"transcript": "Hey Lamp."}]},
                        });
                        let started = r#"{"type":"SpeechStarted","timestamp":0.0}"#;
                        socket.send(Message::text(started)).await.unwrap();
                        let result = Message::text(result.to_string());
                        socket.send(result).await.unwrap();
                    }
                    _ => {}
                }
            }
            let _ = socket.close(None).await;
        });
        (address, got)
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
}
