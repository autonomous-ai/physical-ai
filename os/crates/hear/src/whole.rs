//! A line that is over, read whole in one request: for a line whose live reading broke, and for the second reading of
//! one that was called. The live way takes sound hardly faster than it was spoken; this one took 0.91 s for a line of
//! 12 s (hear-m2 on #12831, 25 Dec).
use crate::{address::Address, net, stream::Service, words::Alternative};
use reqwest::header::HeaderValue;
use std::{io, time::Duration};

const CONNECT: Duration = Duration::from_secs(5);
/// How long the service may send nothing.
const STALL: Duration = Duration::from_secs(10);

/// The connection, kept between lines.
#[derive(Clone)]
pub struct Whole {
    pub(crate) address: Address,
    client: reqwest::Client,
    service: Service,
}

impl Whole {
    /// `service`'s address is the one that takes a whole recording, `https://…`.
    pub fn new(service: &Service) -> io::Result<Self> {
        url(service)?;
        signed(service)?;
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(net::tls()?)
            // No answer sends the sound anywhere else.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT)
            .read_timeout(STALL)
            .build()
            .map_err(|_| io::Error::other("speech to text: no web client"))?;
        Ok(Self {
            address: Address::default(),
            client,
            service: service.clone(),
        })
    }

    /// The words of `sound`, 16 kHz mono: none when it was read and there were none in it. The nearer
    /// server, while there is one, has as long for them as a connection has to open; then the relay's
    /// own address is asked.
    pub async fn read(&self, sound: &[i16]) -> io::Result<Option<String>> {
        if let Some((there, nearer)) = self.service.nearer() {
            let why = match tokio::time::timeout(CONNECT, self.read_at(&there, sound)).await {
                Ok(Ok(words)) => return Ok(words),
                Ok(Err(error)) => error.to_string(),
                Err(_) => "no whole line in time".to_owned(),
            };
            nearer.failed(&why);
        }
        self.read_at(&self.service, sound).await
    }

    async fn read_at(&self, service: &Service, sound: &[i16]) -> io::Result<Option<String>> {
        let failed = |why: &str| io::Error::other(format!("speech to text, a whole line: {why}"));
        let asked = (self.client.post(url(service)?))
            .header("authorization", signed(service)?)
            .header("content-type", "audio/wav")
            .body(wav(sound)?)
            .send();
        let answer = tokio::time::timeout(CONNECT + STALL, asked)
            .await
            .map_err(|_| failed("no answer in time"))?
            .map_err(|_| failed("no connection"))?;
        if !answer.status().is_success() {
            return Err(failed(&format!("HTTP {}", answer.status().as_u16())));
        }
        let body = answer
            .bytes()
            .await
            .map_err(|_| failed("the answer broke off"))?;
        let mut answer: serde_json::Value =
            serde_json::from_slice(&body).map_err(|_| failed("no answer it can read"))?;
        let best: Alternative = serde_json::from_value(
            answer
                .pointer_mut("/results/channels/0/alternatives/0")
                .ok_or_else(|| failed("no answer it can read"))?
                .take(),
        )
        .map_err(|_| failed("no answer it can read"))?;
        let (words, each) = best.line();
        self.address.timed(&each);
        Ok((!words.is_empty()).then(|| self.address.write(&words, &each)))
    }
}

/// The key as `service` wants it, kept out of every journal.
fn signed(service: &Service) -> io::Result<HeaderValue> {
    let mut key = HeaderValue::from_str(&format!("{} {}", service.signs, service.key))
        .map_err(|_| io::Error::other("speech to text: the key can't be sent"))?;
    key.set_sensitive(true);
    Ok(key)
}

/// Where `service` takes a whole recording, with what it is asked.
fn url(service: &Service) -> io::Result<String> {
    let asked = [
        ("model", "nova-3-general"),
        ("language", service.language.as_str()),
        ("smart_format", "true"),
    ];
    let terms = service.terms.iter().map(|term| ("keyterm", term.as_str()));
    let query = net::query(asked.into_iter().chain(terms));
    Ok(net::address(&service.address, &query, "https", "http")?.to_string())
}

/// `sound` as a WAV file.
fn wav(sound: &[i16]) -> io::Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = io::Cursor::new(Vec::with_capacity(44 + sound.len() * 2));
    let written = hound::WavWriter::new(&mut file, spec).and_then(|mut writer| {
        for sample in sound {
            writer.write_sample(*sample)?;
        }
        writer.finalize()
    });
    written.map_err(io::Error::other)?;
    Ok(file.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    /// Answers one request with `answer`; what it was sent comes back.
    async fn service(answer: String) -> (Service, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/listen", listener.local_addr().unwrap());
        let sent = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (mut got, mut piece) = (Vec::new(), [0; 4_096]);
            loop {
                let read = socket.read(&mut piece).await.unwrap();
                got.extend_from_slice(&piece[..read]);
                let head = got.windows(4).position(|four| four == b"\r\n\r\n");
                // The header, then a WAV file of ten samples.
                if read == 0 || head.is_some_and(|head| got.len() >= head + 4 + 44 + 20) {
                    break;
                }
            }
            socket.write_all(answer.as_bytes()).await.unwrap();
            got
        });
        let service = Service {
            address,
            key: "the-key".into(),
            signs: "Bearer",
            language: "en".into(),
            terms: vec!["Hey Lamp".into()],
            path: "listen",
            near: Default::default(),
        };
        (service, sent)
    }

    fn answer(status: &str, body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
    }

    async fn read(status: &str, body: &str) -> io::Result<Option<String>> {
        let (service, _sent) = service(answer(status, body)).await;
        Whole::new(&service).unwrap().read(&[5; 10]).await
    }

    #[tokio::test]
    async fn the_whole_line_goes_as_one_recording_and_its_words_come_back() {
        let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":" Hey Lamp. "}]}]}}"#;
        let (service, sent) = service(answer("200 OK", body)).await;
        let whole = Whole::new(&service).unwrap();
        let words = whole.read(&[5; 10]).await.unwrap();
        assert_eq!(words.as_deref(), Some("Hey Lamp."));
        let sent = sent.await.unwrap();
        let text = String::from_utf8_lossy(&sent);
        let first = "POST /listen?model=nova-3-general&language=en&smart_format=true&keyterm=Hey%20Lamp HTTP/1.1";
        assert!(text.starts_with(first), "{text}");
        assert!(text.contains("authorization: Bearer the-key"));
        assert!(sent.ends_with(&[5, 0].repeat(10)));
    }

    #[tokio::test]
    async fn no_words_in_it_and_no_reading_of_it_are_two_answers() {
        let none = r#"{"results":{"channels":[{"alternatives":[{"transcript":""}]}]}}"#;
        assert_eq!(read("200 OK", none).await.unwrap(), None);
        for (status, body, why) in [
            ("503 Busy", none, "HTTP 503"),
            ("307 Elsewhere", none, "HTTP 307"),
            ("200 OK", "{}", "no answer it can read"),
            ("200 OK", "not json", "no answer it can read"),
        ] {
            let error = read(status, body).await.unwrap_err().to_string();
            assert_eq!(error, format!("speech to text, a whole line: {why}"));
        }
    }

    /// A nearer server reads the line while it can; one that can't costs the line nothing but time.
    #[tokio::test]
    async fn the_relays_own_address_stands_behind_the_nearer_server() {
        let body = |words: &str| {
            format!(
                r#"{{"results":{{"channels":[{{"alternatives":[{{"transcript":"{words}"}}]}}]}}}}"#
            )
        };
        for (status, words) in [
            ("200 OK", "there"),
            ("503 Busy", "own"),
            ("404 None", "own"),
        ] {
            let (own, _sent) = service(answer("200 OK", &body("own"))).await;
            let (there, asked) = service(answer(status, &body("there"))).await;
            let now = pai_msgs::RelayNear {
                read_us: 1,
                listening: there.address.strip_suffix("/listen").map(str::to_owned),
                ..Default::default()
            };
            own.near.told(pai_ipc::near::Service::Listening, &now);
            let read = Whole::new(&own).unwrap().read(&[5; 10]).await;
            assert_eq!(read.unwrap().as_deref(), Some(words), "{status}");
            assert_eq!(own.nearer().is_some(), words == "there", "{status}");
            let asked = String::from_utf8_lossy(&asked.await.unwrap()).into_owned();
            assert!(asked.starts_with("POST /listen?model="), "{asked}");
        }
    }
}
