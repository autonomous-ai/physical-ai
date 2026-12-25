//! The voice's service: a piece's words out, its sound in.
//!
//! One piece is one request, and its sound is read as it is made. Only what the service is asked and
//! what it answers is here: which service it is, and what follows a refusal, is not.
use pai_msgs::{Audio, chosen_voice::ELEVENLABS_VOICES, own_voice::ELEVENLABS_HOSTS};
use serde_json::{Value, json};
use std::{fmt, time::Duration};

/// Whose service speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    ElevenLabs,
    OpenAi,
}

/// Where the voice is asked, and how it is to sound.
#[derive(Clone, PartialEq)]
pub struct Setting {
    pub provider: Provider,
    pub base_url: String,
    pub key: String,
    /// A voice by its name, or by the service's own id.
    pub voice: String,
    pub model: String,
    /// How fast it speaks: 1.0 is the voice's own pace.
    pub speed: f64,
}

/// Its key and address are nobody's to read in a journal.
impl fmt::Debug for Setting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Setting")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("speed", &self.speed)
            .finish_non_exhaustive()
    }
}

/// Why there is no sound, or no more of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The setting can't be asked: an address or a voice that is none.
    Setting,
    /// The service said no, with this HTTP status.
    Refused(u16),
    /// Nothing came in time.
    Slow,
    /// The connection failed or broke.
    Lost,
}

/// To open a connection.
const CONNECT: Duration = Duration::from_secs(10);
/// For the service to say anything more.
const STALL: Duration = Duration::from_secs(30);

impl Setting {
    /// The address, the key's header and the body for `text`; none where nothing in it would be said.
    fn request(&self, text: &str) -> Result<Option<(String, [String; 2], Value)>, Fault> {
        let plain = without_directions(text);
        if plain.trim().is_empty() {
            return Ok(None);
        }
        let base = self.base()?;
        Ok(Some(match self.provider {
            Provider::OpenAi => (
                format!("{base}/audio/speech"),
                ["authorization".to_owned(), format!("Bearer {}", self.key)],
                json!({
                    "model": self.model,
                    "input": plain.trim(),
                    "voice": self.voice,
                    "response_format": "pcm",
                }),
            ),
            Provider::ElevenLabs => (
                format!(
                    "{base}/text-to-speech/{}/stream?output_format=pcm_{}",
                    self.voice_id()?,
                    Audio::SPEAKER_SAMPLE_RATE
                ),
                ["xi-api-key".to_owned(), self.key.clone()],
                json!({
                    // Its v3 and v4 say a phrase as the words in square brackets before it tell them
                    // to; any other model would read those out.
                    "text": if self.model.starts_with("eleven_v") { text } else { &plain },
                    "model_id": self.model,
                    "voice_settings": {"speed": self.speed},
                }),
            ),
        }))
    }

    /// ElevenLabs is asked at its own address, or through the relay under a path of its own.
    fn base(&self) -> Result<String, Fault> {
        let base = self.base_url.trim_end_matches('/');
        let url = reqwest::Url::parse(base).map_err(|_| Fault::Setting)?;
        let relay = url.host_str() == Some(RELAY) && base.ends_with("/ai");
        let base = format!("{base}{}", if relay { "/v1" } else { "" });
        let own = url
            .host_str()
            .is_some_and(|host| ELEVENLABS_HOSTS.contains(&host));
        Ok(if self.provider == Provider::OpenAi || own {
            base
        } else {
            format!("{base}/elevenlabs")
        })
    }

    fn voice_id(&self) -> Result<&str, Fault> {
        let id = ELEVENLABS_VOICES
            .iter()
            .find(|(name, _)| *name == self.voice)
            .map_or(self.voice.as_str(), |(_, id)| id);
        // It is a part of the address.
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Fault::Setting);
        }
        Ok(id)
    }
}

/// The company's relay, whose API begins one step below the address a lamp is given.
const RELAY: &str = "campaign-api.autonomous.ai";

/// `text` without what stands in square brackets: how to say it, not words.
fn without_directions(text: &str) -> String {
    let mut depth = 0_usize;
    text.chars()
        .filter(|c| match c {
            '[' => {
                depth += 1;
                false
            }
            ']' if depth > 0 => {
                depth -= 1;
                false
            }
            _ => depth == 0,
        })
        .collect()
}

/// The service, ready to be asked.
pub struct Service {
    setting: Setting,
    client: reqwest::Client,
}

impl Service {
    pub fn new(setting: Setting) -> Result<Self, Fault> {
        let tls = rustls::ClientConfig::builder_with_provider(
            rustls::crypto::ring::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .map_err(|_| Fault::Setting)?
        .with_root_certificates(rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        })
        .with_no_client_auth();
        // The key goes over TLS alone, but to a service on this very machine.
        let here = reqwest::Url::parse(&setting.base_url)
            .ok()
            .is_some_and(|url| matches!(url.host_str(), Some("127.0.0.1" | "[::1]")));
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(!here)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT)
            .read_timeout(STALL)
            .build()
            .map_err(|_| Fault::Setting)?;
        Ok(Self { setting, client })
    }

    /// Ask for the sound of `text`. Dropping it ends the request.
    pub async fn say(&self, text: &str) -> Result<Sound, Fault> {
        let Some((url, [header, key], body)) = self.setting.request(text)? else {
            return Ok(Sound::default());
        };
        let mut key = reqwest::header::HeaderValue::from_str(&key).map_err(|_| Fault::Setting)?;
        key.set_sensitive(true);
        let response = self
            .client
            .post(url)
            .header(header, key)
            .header("content-type", "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(why)?;
        if !response.status().is_success() {
            return Err(Fault::Refused(response.status().as_u16()));
        }
        Ok(Sound {
            response: Some(response),
            half: None,
        })
    }
}

fn why(error: reqwest::Error) -> Fault {
    if error.is_timeout() {
        Fault::Slow
    } else {
        Fault::Lost
    }
}

/// A piece's sound, as it comes.
#[derive(Debug, Default)]
pub struct Sound {
    response: Option<reqwest::Response>,
    /// The first byte of a sample whose second is still to come.
    half: Option<u8>,
}

impl Sound {
    /// The next of it; none at its end.
    pub async fn next(&mut self) -> Result<Option<Vec<i16>>, Fault> {
        while let Some(response) = &mut self.response {
            match response.chunk().await.map_err(why)? {
                None => self.response = None,
                Some(bytes) => {
                    let samples = self.samples(&bytes);
                    if !samples.is_empty() {
                        return Ok(Some(samples));
                    }
                }
            }
        }
        Ok(None)
    }

    fn samples(&mut self, bytes: &[u8]) -> Vec<i16> {
        let mut samples = Vec::with_capacity(bytes.len() / 2 + 1);
        for &byte in bytes {
            match self.half.take() {
                None => self.half = Some(byte),
                Some(low) => samples.push(louder(i16::from_le_bytes([low, byte]))),
            }
        }
        samples
    }
}

/// Twice as loud, as the old voice makes it: the services speak more quietly than the lamp's other
/// sounds.
fn louder(sample: i16) -> i16 {
    sample.saturating_mul(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_cut_in_two_stays_one_and_the_loudest_is_clipped() {
        let mut sound = Sound::default();
        assert_eq!(sound.samples(&[1]), Vec::<i16>::new());
        assert_eq!(sound.samples(&[0, 0xff]), [2]);
        assert_eq!(sound.samples(&[0x7f, 0, 0x80, 9]), [i16::MAX, i16::MIN]);
    }

    /// The key is never where a journal could take it from.
    #[test]
    fn a_setting_told_for_a_journal_has_no_key_and_no_address() {
        let setting = Setting {
            provider: Provider::ElevenLabs,
            base_url: "https://there.example.invalid".to_owned(),
            key: "planted".to_owned(),
            voice: "Piper".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        };
        let told = format!("{setting:?}");
        assert!(
            !told.contains("planted") && !told.contains("there"),
            "{told}"
        );
        let voice = Setting {
            voice: "../x".to_owned(),
            ..setting
        };
        assert_eq!(voice.request("Hi."), Err(Fault::Setting));
    }
}
