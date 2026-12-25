//! A connection to live speech to text: sound goes in as it is heard, results come back as they are made. Nova and
//! Parakeet take the same query and answer in the same shape, so one client does for both.
//!
//! It is opened before a line needs it and kept while nobody speaks. When it breaks, that is said once
//! ([`Said::Gone`]) and the line's sound is read whole by another way: nothing here waits or tries again.
use crate::words::{self, Heard};
use futures_util::{SinkExt, StreamExt};
use std::{io, sync::Arc, time::Duration};
use tokio::{sync::mpsc, time::timeout};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
    tungstenite::{
        self, Message,
        client::IntoClientRequest,
        http::{HeaderValue, Uri},
        protocol::WebSocketConfig,
    },
};

const RATE: f64 = 16_000.0;
const CONNECT: Duration = Duration::from_secs(5);
/// The service closes a socket that hears nothing for 10 s.
const KEEP_ALIVE: Duration = Duration::from_secs(5);
/// What may wait to be written: about 6 s of sound in blocks of 20 ms. More means the service stopped reading.
const QUEUE: usize = 300;
const MAX_MESSAGE: usize = 1 << 20;

/// Which service, and what it is told once, as the connection opens.
#[derive(Clone)]
pub struct Service {
    /// `wss://…`; plain `ws://` to this computer alone.
    pub address: String,
    pub key: String,
    pub language: String,
    /// The words it is told to listen for, the lamp's name first.
    pub terms: Vec<String>,
}

impl Service {
    fn uri(&self) -> io::Result<Uri> {
        let refused = || io::Error::other("speech to text: not a secure address");
        let mut uri = format!(
            "{}?model=nova-3-general&encoding=linear16&sample_rate=16000&channels=1&language={}&smart_format=true&interim_results=true&endpointing=300&vad_events=true",
            self.address,
            escaped(&self.language)
        );
        for term in &self.terms {
            uri.push_str("&keyterm=");
            uri.push_str(&escaped(term));
        }
        let uri: Uri = uri.parse().map_err(|_| refused())?;
        let here = matches!(uri.host(), Some("127.0.0.1" | "[::1]"));
        match uri.scheme_str() {
            Some("wss") => Ok(uri),
            Some("ws") if here => Ok(uri),
            _ => Err(refused()),
        }
    }
}

/// `text` as a query's value: letters and digits stay, every other byte is written as `%XX`.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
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
}

pub struct Stream {
    out: mpsc::Sender<Out>,
    said: mpsc::UnboundedReceiver<Said>,
    sent: u64,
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
        let secure = Connector::Rustls(Arc::new(tls()?));
        let opening = connect_async_tls_with_config(request, Some(limits), true, Some(secure));
        let (socket, _) = (timeout(CONNECT, opening).await)
            .map_err(|_| io::Error::other("speech to text: no connection in time"))?
            .map_err(told)?;
        let (out, sounds) = mpsc::channel(QUEUE);
        let (says, said) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let why = carry(socket, sounds, &says).await;
            let _ = says.send(Said::Gone(why));
        });
        Ok(Self { out, said, sent: 0 })
    }

    /// Hands on `samples`, 16 kHz mono. False when the service stopped reading or is gone: never waits.
    pub fn hear(&mut self, samples: &[i16]) -> bool {
        let bytes = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let taken = self.out.try_send(Out::Sound(bytes)).is_ok();
        if taken {
            self.sent += samples.len() as u64;
        }
        taken
    }

    /// Asks for the words of everything sent so far, now. The answer has [`Heard::asked_for`].
    pub fn ask(&mut self) -> bool {
        self.out.try_send(Out::Ask).is_ok()
    }

    /// Seconds of sound handed on: results tell their place in these.
    pub fn sent(&self) -> f64 {
        self.sent as f64 / RATE
    }

    /// The next result. `Gone` is the last; none after it.
    pub async fn said(&mut self) -> Option<Said> {
        self.said.recv().await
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

fn tls() -> io::Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth())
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
                    // Nobody reads its results any more.
                    Ok(None) => {
                        let _ = write.send(Message::text(r#"{"type":"CloseStream"}"#)).await;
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
                    Message::Binary(sound) => bytes += sound.len(),
                    Message::Text(text) if text.contains("Finalize") => {
                        answered += 1;
                        let seconds = bytes as f64 / 2.0 / RATE;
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
        for _ in 0..50 {
            assert!(stream.hear(&[7; 320]));
        }
        assert_eq!(stream.sent(), 1.0);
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
        assert!(!stream.hear(&[7; 320]));
        let opened = got.lock().unwrap()[0].clone();
        assert!(opened.starts_with("/ws/listen?model=nova-3-general&encoding=linear16"));
        assert!(
            opened.ends_with("&keyterm=Lamp&keyterm=Hey%20Lamp Token the-key"),
            "{opened}"
        );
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

    #[test]
    fn sound_goes_only_where_it_is_safe() {
        for (address, taken) in [
            ("wss://example.com/v1/ws", true),
            ("ws://127.0.0.1:4000/ws", true),
            ("ws://[::1]:4000/ws", true),
            ("ws://example.com/ws", false),
            ("ws://127.0.0.1.example.com/ws", false),
            ("ws://127.0.0.1@example.com/ws", false),
            ("https://example.com/ws", false),
            ("", false),
        ] {
            let uri = service(address.into()).uri();
            assert_eq!(uri.is_ok(), taken, "{address}");
        }
    }

    #[test]
    fn a_term_can_not_add_to_the_query() {
        assert_eq!(escaped("Hey Lamp&model=x"), "Hey%20Lamp%26model%3Dx");
        assert_eq!(escaped("Đèn"), "%C4%90%C3%A8n");
    }
}
