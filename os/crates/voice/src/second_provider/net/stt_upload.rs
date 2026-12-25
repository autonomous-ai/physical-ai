//! A line already said, read whole in one request: Nova's route for recorded
//! sound through the relay. Its live socket takes sound hardly faster than it
//! was spoken: 10.3 s for a line of 12 s, and 0.91 s this way (hear-m2 on
//! #12831, 25 Dec).
use super::{CONNECT, Error, Result, STALL, http_client_to, openai_base};
use crate::second_config::{SecondConfig, Stt};

/// The relay's route, on a connection kept between lines.
#[derive(Clone)]
pub struct Upload {
    client: reqwest::Client,
    url: reqwest::Url,
    key: crate::second_config::Key,
    language: String,
    key_terms: Vec<String>,
}

impl Upload {
    /// `config`'s relay; none on Deepgram's own address, whose live socket
    /// reads a line again as before.
    pub fn new(config: &SecondConfig) -> Result<Option<Self>> {
        let Stt::Autonomous { base_url, key } = &config.stt else {
            return Ok(None);
        };
        let url = format!("{}/audio/transcriptions", openai_base(base_url));
        Ok(Some(Self {
            client: http_client_to(base_url)?,
            url: reqwest::Url::parse(&url).map_err(|_| Error::Url)?,
            key: key.clone(),
            language: config.stt_language.clone().unwrap_or_else(|| "en".into()),
            key_terms: super::key_terms::listening(&config.stt_key_terms),
        }))
    }

    /// The words of `sound`, 16 kHz mono; empty when it has none.
    pub async fn read(&self, sound: &[i16]) -> Result<String> {
        let terms = super::key_terms::with_current_catalog(self.key_terms.clone()).await;
        let mut url = self.url.clone();
        url.query_pairs_mut()
            .append_pair("model", super::stt::MODEL)
            .append_pair("language", &self.language)
            .append_pair("smart_format", "true")
            .append_pair("keyterm", crate::call_name::name())
            // As it is called: with the name alone as a hint, it is written less often.
            .append_pair("keyterm", &format!("Hey {}", crate::call_name::name()))
            .extend_pairs(terms.iter().map(|term| ("keyterm", term)));
        let asked = self
            .client
            .post(url)
            .bearer_auth(self.key.expose())
            .header("content-type", "audio/wav")
            .body(wav(sound)?)
            .send();
        let answer = tokio::time::timeout(CONNECT + STALL, asked)
            .await
            .map_err(|_| Error::Timeout("speech-to-text upload"))?
            .map_err(|_| Error::Transport("speech-to-text upload"))?;
        if !answer.status().is_success() {
            return Err(Error::Status(answer.status().as_u16()));
        }
        let body = answer
            .bytes()
            .await
            .map_err(|_| Error::Transport("speech-to-text upload"))?;
        words(&body).ok_or(Error::Protocol("speech-to-text upload"))
    }
}

/// The first channel's best words in the route's answer.
fn words(body: &[u8]) -> Option<String> {
    let answer: serde_json::Value = serde_json::from_slice(body).ok()?;
    answer["results"]["channels"][0]["alternatives"][0]["transcript"]
        .as_str()
        .map(str::to_owned)
}

/// `sound` as a WAV file: one channel of 16-bit samples.
fn wav(sound: &[i16]) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: pai_audio::CAPTURE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = std::io::Cursor::new(Vec::new());
    let written = hound::WavWriter::new(&mut file, spec).and_then(|mut writer| {
        for sample in sound {
            writer.write_sample(*sample)?;
        }
        writer.finalize()
    });
    written.map_err(|_| Error::Protocol("speech-to-text upload"))?;
    Ok(file.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_sent_as_a_whole_wav_file() {
        let sound: Vec<i16> = (0..320).collect();
        let file = wav(&sound).unwrap();
        let mut read = hound::WavReader::new(std::io::Cursor::new(&file)).unwrap();
        let spec = read.spec();
        assert_eq!((spec.channels, spec.sample_rate), (1, 16_000));
        let back: Vec<i16> = read.samples().map(|sample| sample.unwrap()).collect();
        assert_eq!(back, sound);
    }

    #[test]
    fn the_words_are_the_best_of_the_first_channel() {
        let said = |transcript: &str| {
            serde_json::json!({"results": {"channels": [{"alternatives":
                [{"transcript": transcript}]}]}})
            .to_string()
        };
        assert_eq!(words(said("Hello.").as_bytes()).as_deref(), Some("Hello."));
        assert_eq!(words(said("").as_bytes()).as_deref(), Some(""));
        assert_eq!(words(b"{}"), None);
    }

    /// One POST to the relay's route for recorded sound, the file its body and
    /// the lamp's key its bearer.
    #[tokio::test]
    async fn a_line_is_asked_of_the_relays_route_for_recorded_sound() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        let upload = Upload {
            client: http_client_to("").unwrap(),
            url: reqwest::Url::parse(&format!("http://{address}/v1/audio/transcriptions")).unwrap(),
            key: crate::second_config::Key::for_test("k-lamp"),
            language: "en".into(),
            key_terms: Vec::new(),
        };
        let sound = vec![7i16; 1_600];
        let file = wav(&sound).unwrap();
        let answers = async {
            let (mut asked, _) = server.accept().await.unwrap();
            let mut seen = Vec::new();
            while !seen.ends_with(&file) {
                let mut part = [0; 4_096];
                let read = asked.read(&mut part).await.unwrap();
                assert!(read > 0, "the whole file comes");
                seen.extend_from_slice(&part[..read]);
            }
            let body = r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hello."}]}]}}"#;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            asked.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&seen).into_owned()
        };
        let (words, seen) = tokio::join!(upload.read(&sound), answers);
        assert_eq!(words.unwrap(), "Hello.");
        let first = seen.lines().next().unwrap();
        assert!(
            first.starts_with("POST /v1/audio/transcriptions?model=nova-3-general&language=en&"),
            "{first}"
        );
        assert!(first.contains("&keyterm=Lamp&keyterm=Hey+Lamp"), "{first}");
        for header in ["authorization: Bearer k-lamp", "content-type: audio/wav"] {
            assert!(seen.contains(header), "{header}");
        }
    }
}
