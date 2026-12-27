//! The voice's service: a piece's words out, its sound in.
//!
//! One piece is one request, and its sound is read as it is made. Only what the service is asked and
//! what it answers is here: which service it is, and what follows a refusal, is not.
use crate::{
    phonon::Frames,
    took::{Asked, Took},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use pai_ipc::near::{self, Near};
use pai_msgs::{
    Audio,
    chosen_voice::ELEVENLABS_VOICES,
    own_voice::{
        ELEVENLABS_HOSTS, GRADIUM_SERVICE, HEYGEN_SAMPLE_RATE, HEYGEN_SERVICE, fits_voice_id,
        gradium_body, gradium_speech, heygen_body, heygen_speech,
    },
};
use serde_json::{Value, json};
use std::{fmt, path::Path, sync::Arc, time::Duration};
use tokio::sync::{Mutex, OwnedMutexGuard, OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock};

/// Whose service speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    ElevenLabs,
    OpenAi,
    Gemini,
    Gradium,
    HeyGen,
    /// The one that is made on the lamp: its address is a socket, and it has no key.
    Phonon,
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
    /// It is asked too much at once (429), and says in how many seconds it isn't, if it does.
    Busy(Option<u64>),
    /// Nothing came in time.
    Slow,
    /// The connection failed or broke.
    Lost,
    /// What came, or what is in the file, isn't sound as the lamp plays it.
    NoSound,
}

/// To open a connection.
const CONNECT: Duration = Duration::from_secs(10);
/// For the service to say anything more.
const STALL: Duration = Duration::from_secs(30);
/// For a sentence's first sound, each time it is asked: a service that never answers costs this, not
/// the time a connection has.
const FIRST_SOUND: Duration = Duration::from_secs(4);
/// HeyGen's own: it begins 2.4 to 3.9 s after it is asked from a lamp (measured on 21 Dec 2026).
const HEYGEN_FIRST_SOUND: Duration = Duration::from_secs(7);
/// Phonon's own: its first sound took 158 to 475 ms on a lamp, and while it makes another program's
/// sentence, the next voice speaks.
const PHONON_FIRST_SOUND: Duration = Duration::from_millis(1_500);
/// An event with a sentence's sound stays far under this; an answer with no line ends doesn't.
const LONGEST_EVENT: usize = 4 << 20;

impl Setting {
    /// The address, the key's header and the body for `text`; none where nothing in it would be said.
    fn request(&self, text: &str) -> Result<Option<(String, [String; 2], Value)>, Fault> {
        let plain = without_directions(text);
        if plain.trim().is_empty() {
            return Ok(None);
        }
        let base = self.base()?;
        let spoken = plain.as_str();
        let plain = plain.trim();
        let api_key = || ["x-api-key".to_owned(), self.key.clone()];
        Ok(Some(match self.provider {
            Provider::Phonon => return Err(Fault::Setting),
            Provider::Gemini => (
                format!("{base}/models/{}:streamGenerateContent?alt=sse", self.model),
                ["x-goog-api-key".to_owned(), self.key.clone()],
                json!({
                    "contents": [{"role": "user", "parts": [{"text": plain}]}],
                    "generationConfig": {
                        "responseModalities": ["AUDIO"],
                        "speechConfig": {"voiceConfig": {
                            "prebuiltVoiceConfig": {"voiceName": self.voice_id()?},
                        }},
                    },
                }),
            ),
            Provider::Gradium => (
                gradium_speech(&base),
                api_key(),
                gradium_body(self.voice_id()?, plain),
            ),
            Provider::HeyGen => (
                heygen_speech(&base),
                api_key(),
                heygen_body(self.voice_id()?, plain),
            ),
            Provider::OpenAi => {
                let mut body = json!({
                    "model": self.model,
                    "input": plain,
                    "voice": self.voice,
                    "response_format": "pcm",
                });
                // Keep the ordinary request byte for byte on compatible services too.
                if self.speed != 1.0 {
                    body["speed"] = json!(self.speed);
                }
                (
                    format!("{base}/audio/speech"),
                    ["authorization".to_owned(), format!("Bearer {}", self.key)],
                    body,
                )
            }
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
                    "text": if self.model.starts_with("eleven_v") { text } else { spoken },
                    "model_id": self.model,
                    "voice_settings": {"speed": self.speed},
                }),
            ),
        }))
    }

    /// The address and the key's header of what costs nothing to ask: the list of models. None where the voice is on the
    /// lamp itself.
    fn models(&self) -> Option<(String, [String; 2])> {
        let header = match self.provider {
            Provider::Phonon => return None,
            Provider::OpenAi => ["authorization".to_owned(), format!("Bearer {}", self.key)],
            Provider::Gemini => ["x-goog-api-key".to_owned(), self.key.clone()],
            Provider::ElevenLabs => ["xi-api-key".to_owned(), self.key.clone()],
            Provider::Gradium | Provider::HeyGen => ["x-api-key".to_owned(), self.key.clone()],
        };
        Some((format!("{}/models", self.base().ok()?), header))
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
        Ok(if self.provider == Provider::ElevenLabs && !own {
            format!("{base}/elevenlabs")
        } else {
            base
        })
    }

    fn voice_id(&self) -> Result<&str, Fault> {
        let named = ELEVENLABS_VOICES
            .iter()
            .find(|(name, _)| self.provider == Provider::ElevenLabs && *name == self.voice);
        let id = named.map_or(self.voice.as_str(), |(_, id)| id);
        let service = match self.provider {
            Provider::Gradium => GRADIUM_SERVICE,
            Provider::HeyGen => HEYGEN_SERVICE,
            _ => "",
        };
        // It may be a part of the address.
        fits_voice_id(service, id)
            .then_some(id)
            .ok_or(Fault::Setting)
    }
}

/// The company's relay, whose API begins one step below the address a lamp is given.
const RELAY: &str = "campaign-api.autonomous.ai";

/// Whether there is anything in `text` that has a sound. For "…" alone a service may rightly send none.
pub(crate) fn has_words(text: &str) -> bool {
    without_directions(text).contains(char::is_alphanumeric)
}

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
    /// It keeps no connection: what failed on one that was kept is asked anew.
    anew: reqwest::Client,
    /// Held by the sentence that is being made, where the service makes one at a time.
    one: Arc<Mutex<()>>,
    /// The sentences it makes now, each with a place, so that one it was too much for can wait for the others.
    places: Arc<RwLock<()>>,
    /// It is the relay's nearer server, and who names it: the same voice stands behind it, at the
    /// relay's own address.
    near: Option<Near>,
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
        let client = || {
            reqwest::Client::builder()
                .tls_backend_preconfigured(tls.clone())
                .https_only(!here)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(CONNECT)
                .read_timeout(STALL)
        };
        let anew = client().pool_max_idle_per_host(0);
        Ok(Self {
            client: client().build().map_err(|_| Fault::Setting)?,
            anew: anew.build().map_err(|_| Fault::Setting)?,
            one: Arc::default(),
            places: Arc::default(),
            near: None,
            setting,
        })
    }

    /// What makes its sound what it is: not its address, and not its key.
    pub fn sounds_as(&self) -> String {
        let set = &self.setting;
        let (voice, model) = (&set.voice, &set.model);
        format!("{:?}\n{voice}\n{model}\n{}", set.provider, set.speed)
    }

    /// As [`Service::new`], of the relay's nearer server, which `near` named.
    pub fn nearer(setting: Setting, near: Near) -> Result<Self, Fault> {
        let service = Self::new(setting)?;
        Ok(Self {
            near: Some(near),
            ..service
        })
    }

    #[cfg(test)]
    pub fn setting(&self) -> &Setting {
        &self.setting
    }

    pub fn is_nearer(&self) -> bool {
        self.near.is_some()
    }

    /// It is a nearer server that failed, or another is named now: the rest of an answer that was
    /// begun there goes on at the relay's own address.
    pub fn is_left(&self) -> bool {
        let near = self.near.as_ref();
        near.is_some_and(|near| near.is_left(&self.setting.base_url))
    }

    /// It couldn't begin a sentence, or not end one: the nearer server is then left alone until the
    /// relay has been asked again, unless what it said is the service's word on the sentence.
    pub fn failed(&self, why: Fault) {
        let word = match why {
            Fault::Refused(status) => !near::fails(status),
            Fault::Busy(_) => true,
            _ => false,
        };
        if let Some(near) = self.near.as_ref().filter(|_| !word) {
            near.failed(&self.setting.base_url, &format!("{why:?}"));
        }
    }

    pub fn provider(&self) -> Provider {
        self.setting.provider
    }

    /// How long this service may take for a sentence's first sound, each time it is asked.
    pub fn first_sound(&self) -> Duration {
        match self.setting.provider {
            Provider::HeyGen => HEYGEN_FIRST_SOUND,
            Provider::Phonon => PHONON_FIRST_SOUND,
            _ => FIRST_SOUND,
        }
    }

    /// A sentence's turn at a service that makes one at a time, in the order they came: before its
    /// time for a first sound begins. The [`Sound`] keeps it ([`Sound::holds`]).
    pub async fn turn(&self) -> Option<OwnedMutexGuard<()>> {
        match self.setting.provider {
            Provider::Phonon => Some(self.one.clone().lock_owned().await),
            _ => None,
        }
    }

    /// A place among the sentences it makes: the [`Sound`] keeps it.
    pub async fn place(&self) -> Place {
        Place::Beside(self.places.clone().read_owned().await)
    }

    /// Until it may be asked again, after it was asked too much at once: as long as it said, and without that until the
    /// other sentences here are made. That was too much for it, so this one then begins alone. None if that is longer
    /// than it may take for a first sound.
    pub async fn free(&self, after_s: Option<u64>) -> Option<Place> {
        let most = self.first_sound();
        let Some(after) = after_s.map(Duration::from_secs) else {
            let others = tokio::time::timeout(most, self.places.clone().write_owned());
            return others.await.ok().map(Place::Alone);
        };
        if after > most {
            return None;
        }
        tokio::time::sleep(after).await;
        Some(self.place().await)
    }

    /// Opens the connection that the next sentence is asked on, as a new one is a part of the wait for its first sound.
    /// Whatever is answered is let go; without it the sentence opens its own, as ever.
    pub async fn ready(&self) {
        let Some((url, [header, key])) = self.setting.models() else {
            return;
        };
        if let Ok(answer) = self.client.get(url).header(header, key).send().await {
            // Read to its end: only then is the connection kept.
            let _ = answer.bytes().await;
        }
    }

    /// Ask for the sound of `text`. Dropping it ends the request.
    pub async fn say(&self, text: &str) -> Result<Sound, Fault> {
        self.ask(&self.client, false, text).await
    }

    /// [`Service::say`] on a connection of its own: the one before may be what failed.
    pub async fn say_anew(&self, text: &str) -> Result<Sound, Fault> {
        self.ask(&self.anew, true, text).await
    }

    async fn ask(&self, client: &reqwest::Client, again: bool, text: &str) -> Result<Sound, Fault> {
        if self.setting.provider == Provider::Phonon {
            let plain = without_directions(text);
            let plain = plain.trim();
            if plain.is_empty() {
                return Ok(Sound::default());
            }
            let socket = Path::new(&self.setting.base_url);
            let frames = Frames::ask(socket, plain, &self.setting.voice).await?;
            return Ok(Sound {
                frames: Some(frames),
                ..Sound::default()
            });
        }
        let Some((url, [header, key], body)) = self.setting.request(text)? else {
            return Ok(Sound::default());
        };
        let mut key = reqwest::header::HeaderValue::from_str(&key).map_err(|_| Fault::Setting)?;
        key.set_sensitive(true);
        let provider = self.setting.provider;
        let asked = Asked {
            provider,
            nearer: self.is_nearer(),
            again,
        };
        let (mut took, body) = (Took::new(asked, text.chars().count()), body.to_string());
        let sent = client
            .post(url)
            .header(header, key)
            .header("content-type", "application/json")
            // With its length, as before, and not in chunks.
            .header("content-length", body.len())
            .body(took.body(body))
            .send()
            .await;
        let answer = sent.map_err(why).and_then(|response| {
            took.answered();
            match response.status().as_u16() {
                200..=299 => {}
                429 => {
                    let after = response.headers().get("retry-after");
                    let after = after.and_then(|after| after.to_str().ok()?.trim().parse().ok());
                    return Err(Fault::Busy(after));
                }
                status => return Err(Fault::Refused(status)),
            }
            if !is_sound(&response, provider == Provider::Gemini) {
                return Err(Fault::NoSound);
            }
            Ok(response)
        });
        let response = answer.inspect_err(|why| took.failed(*why))?;
        Ok(Sound {
            response: Some(response),
            took: Some(took),
            half: None,
            events: (provider == Provider::Gemini).then(Vec::new),
            louder: matches!(provider, Provider::ElevenLabs | Provider::OpenAi),
            ..Sound::default()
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

/// A sentence's place at its service, for as long as it is made there.
#[derive(Debug)]
pub enum Place {
    Beside(OwnedRwLockReadGuard<()>),
    Alone(OwnedRwLockWriteGuard<()>),
}

impl Place {
    /// The same place, with room for others beside it.
    pub fn shared(self) -> Self {
        match self {
            Self::Alone(alone) => Self::Beside(alone.downgrade()),
            beside => beside,
        }
    }
}

/// A piece's sound, as it comes.
#[derive(Debug, Default)]
pub struct Sound {
    response: Option<reqwest::Response>,
    /// The first byte of a sample whose second is still to come.
    half: Option<u8>,
    /// Where the sound comes in lines of text: the one that isn't whole yet.
    events: Option<Vec<u8>>,
    /// Whether it is made [`louder`].
    louder: bool,
    /// Where it is made on the lamp.
    frames: Option<Frames>,
    turn: Option<OwnedMutexGuard<()>>,
    place: Option<Place>,
    took: Option<Took>,
}

impl Sound {
    /// The next sentence waits until this one is made, or dropped; so does one that was too much beside it.
    pub fn holds(&mut self, turn: Option<OwnedMutexGuard<()>>, place: Place) {
        self.turn = turn;
        self.place = Some(place);
    }

    /// The next of it; none at its end.
    pub async fn next(&mut self) -> Result<Option<Vec<i16>>, Fault> {
        if let Some(frames) = &mut self.frames {
            return frames.next().await;
        }
        let next = self.read().await;
        if let Some(took) = &mut self.took {
            match &next {
                Ok(Some(_)) => took.sounds(),
                Ok(None) => took.whole(),
                Err(why) => took.failed(*why),
            }
        }
        // It is over: it is told now, and not once the sentence is let go.
        if !matches!(next, Ok(Some(_))) {
            self.took = None;
        }
        next
    }

    async fn read(&mut self) -> Result<Option<Vec<i16>>, Fault> {
        while let Some(response) = &mut self.response {
            match response.chunk().await.map_err(why)? {
                None => self.response = None,
                Some(bytes) => {
                    let bytes = match &mut self.events {
                        None => bytes.to_vec(),
                        Some(line) => told_in(line, &bytes)?,
                    };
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
                Some(low) => {
                    let sample = i16::from_le_bytes([low, byte]);
                    samples.push(if self.louder { louder(sample) } else { sample });
                }
            }
        }
        samples
    }
}

/// Whether an answer may be the sound asked for, by what it says of itself: a service, or the relay before it, may say
/// what is wrong in words with status 200, or send another rate, which would play too fast. `in_events`: its sound comes
/// in events, which are text, and each is looked at as it is read.
fn is_sound(response: &reqwest::Response, in_events: bool) -> bool {
    let says = |name: &str| {
        let said = response.headers().get(name)?.to_str().ok()?;
        Some(said.trim().to_ascii_lowercase())
    };
    let kind = says("content-type").unwrap_or_default();
    let rate = says("x-audio-sample-rate");
    let events = in_events && kind.starts_with("text/event-stream");
    let words = kind.contains("json") || (kind.starts_with("text/") && !events);
    !words
        && rate.is_none_or(|rate| rate == HEYGEN_SAMPLE_RATE.to_string())
        && says("x-audio-channels").is_none_or(|channels| channels == "1")
}

/// The sound in Gemini's events that `bytes` end; `line` keeps the one that isn't whole.
fn told_in(line: &mut Vec<u8>, bytes: &[u8]) -> Result<Vec<u8>, Fault> {
    line.extend_from_slice(bytes);
    let whole = line.iter().rposition(|&byte| byte == b'\n');
    let events: Vec<u8> = line.drain(..whole.map_or(0, |at| at + 1)).collect();
    if line.len() > LONGEST_EVENT {
        return Err(Fault::NoSound);
    }
    let mut sound = Vec::new();
    for event in events.split(|&byte| byte == b'\n') {
        if let Some(event) = event.strip_prefix(b"data:") {
            sound.extend(told_by(event).ok_or(Fault::NoSound)?);
        }
    }
    Ok(sound)
}

/// The sound of one event, all its parts in order; none if it is an error, or sound of another kind.
fn told_by(event: &[u8]) -> Option<Vec<u8>> {
    let event: Value = serde_json::from_slice(event).ok()?;
    if event.get("error").is_some() {
        return None;
    }
    let none = Vec::new();
    let candidates = event["candidates"].as_array().unwrap_or(&none);
    let parts = candidates
        .iter()
        .filter_map(|one| one.pointer("/content/parts")?.as_array())
        .flatten();
    let mut sound = Vec::new();
    for part in parts.filter_map(|part| part.get("inlineData")) {
        // Unsaid, it is what was asked for.
        let kind = part["mimeType"].as_str().unwrap_or_default();
        let kind = kind.to_ascii_lowercase();
        if !(kind.is_empty() || kind.starts_with("audio/l16") && kind.contains("rate=24000")) {
            return None;
        }
        sound.extend(STANDARD.decode(part["data"].as_str()?).ok()?);
    }
    Some(sound)
}

/// Twice as loud, as the old voice makes it: these two services speak more quietly than the lamp's
/// other sounds. The others play at their own level, as they did.
fn louder(sample: i16) -> i16 {
    sample.saturating_mul(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_cut_in_two_stays_one_and_the_loudest_is_clipped() {
        let mut sound = Sound {
            louder: true,
            ..Sound::default()
        };
        assert_eq!(sound.samples(&[1]), Vec::<i16>::new());
        assert_eq!(sound.samples(&[0, 0xff]), [2]);
        assert_eq!(sound.samples(&[0x7f, 0, 0x80, 9]), [i16::MAX, i16::MIN]);
    }

    /// Gemini's sound comes in events, cut anywhere; anything but sound at the lamp's rate is refused.
    #[test]
    fn the_sound_in_events_is_whole_however_they_are_cut() {
        let event = |kind: &str, data: &[u8]| {
            let part = json!({"inlineData": {"mimeType": kind, "data": STANDARD.encode(data)}});
            let told = json!({"candidates": [{"content": {"parts": [{"text": "x"}, part]}}]});
            format!("data: {told}\r\n\r\n")
        };
        let rate = "audio/L16; rate=24000; channels=1";
        let all = event(rate, &[1, 0, 2]) + ": more\n" + &event("", &[0, 3, 0]);
        for cut in [1, 7, 100, all.len()] {
            let (mut line, mut sound) = (Vec::new(), Vec::new());
            for some in all.as_bytes().chunks(cut) {
                sound.extend(told_in(&mut line, some).unwrap());
            }
            assert_eq!(sound, [1, 0, 2, 0, 3, 0], "cut at {cut}");
        }
        for wrong in [
            event("audio/L16; rate=16000", &[1, 0]),
            "data: {\"error\": {}}\n".to_owned(),
            "data: no\n".to_owned(),
        ] {
            let told = told_in(&mut Vec::new(), wrong.as_bytes());
            assert_eq!(told, Err(Fault::NoSound), "{wrong}");
        }
    }

    /// What is wrong, said in words with status 200, is no sound of any service. Gemini's was taken for a sentence with
    /// no sound in it, and counted as said.
    #[tokio::test]
    async fn an_answer_in_words_is_no_sound_of_any_service() {
        use std::io::{Read, Write};
        for (provider, kind, is_one) in [
            (Provider::ElevenLabs, "application/json", false),
            (Provider::ElevenLabs, "Text/HTML; charset=utf-8", false),
            (Provider::ElevenLabs, "audio/pcm", true),
            (Provider::ElevenLabs, "application/octet-stream", true),
            (Provider::OpenAi, "application/json; charset=utf-8", false),
            (Provider::OpenAi, "audio/pcm", true),
            (Provider::Gradium, "application/json", false),
            (Provider::HeyGen, "application/json", false),
            (Provider::Gemini, "application/json", false),
            (Provider::Gemini, "text/event-stream", true),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let base_url = format!("http://{}", listener.local_addr().unwrap());
            let service = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut asked = Vec::new();
                // Its body is JSON, and ends with it.
                while !asked.ends_with(b"}") {
                    let mut some = [0; 4096];
                    let n = stream.read(&mut some).unwrap();
                    assert!(n > 0, "the ask ended early");
                    asked.extend_from_slice(&some[..n]);
                }
                let head = format!("HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\n");
                let sent = head + "content-length: 0\r\nconnection: close\r\n\r\n";
                stream.write_all(sent.as_bytes()).unwrap();
            });
            let setting = Setting {
                provider,
                base_url,
                key: "a-key".to_owned(),
                voice: "Kore1".to_owned(),
                model: "a-model".to_owned(),
                speed: 1.0,
            };
            let said = Service::new(setting).unwrap().say("Hello.").await;
            service.join().unwrap();
            assert_eq!(
                said.err(),
                (!is_one).then_some(Fault::NoSound),
                "{provider:?}, {kind}"
            );
        }
    }

    #[test]
    fn the_next_line_uses_the_saved_pace_in_the_request_and_cache() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        std::fs::write(path("key"), "test").unwrap();
        std::fs::write(path("voice"), "Brian").unwrap();
        std::fs::write(path("second.json"), json!({
            "llm_base_url":"https://example.test", "llm_credential_file":path("key"),
            "llm_model":"test", "tts_provider":"elevenlabs","tts_base_url":"https://example.test"
        }).to_string()).unwrap();
        let files = crate::setting::Files {
            config: path("second.json"),
            key: None,
            language: path("language"),
            voice: path("voice"),
            own: None,
            model: Some("eleven_v4_turbo".to_owned()),
            speed: 1.0,
        };
        let request = || {
            let set = files.voices().unwrap().remove(0);
            let (url, _, body) = set.request("One more time.").unwrap().unwrap();
            (url, body, Service::new(set).unwrap().sounds_as())
        };
        let (voice, _, normal) = request();
        for (word, rate) in [("slow", 0.8), ("fast", 1.2), ("normal", 1.0), ("bad", 1.0)] {
            std::fs::write(path(pai_msgs::SPEECH_SPEED_FILE), word).unwrap();
            let (url, body, key) = request();
            assert_eq!(url, voice);
            assert_eq!(body["voice_settings"]["speed"], rate);
            assert_eq!(key == normal, matches!(word, "normal" | "bad"));

            let mut other = files.voices().unwrap().remove(0);
            other.provider = Provider::OpenAi;
            let (_, _, body) = other.request("One more time.").unwrap().unwrap();
            if matches!(word, "normal" | "bad") {
                assert!(body.get("speed").is_none());
            } else {
                assert_eq!(body["speed"], rate);
            }
        }
    }

    /// Each service is asked as the old voice asks it.
    #[test]
    fn each_service_is_asked_in_its_own_way() {
        let of = |provider, base_url: &str, model: &str| {
            let setting = Setting {
                provider,
                base_url: base_url.to_owned(),
                key: "k".to_owned(),
                voice: "Kore1".to_owned(),
                model: model.to_owned(),
                speed: 1.0,
            };
            setting.request("[softly] Hi there. ").unwrap().unwrap()
        };
        let (url, header, body) = of(Provider::Gemini, "https://g.example/v1beta/", "m-1");
        assert_eq!(
            url,
            "https://g.example/v1beta/models/m-1:streamGenerateContent?alt=sse"
        );
        assert_eq!(header, ["x-goog-api-key", "k"]);
        assert_eq!(body["contents"][0]["parts"][0]["text"], "Hi there.");
        let voice = "/generationConfig/speechConfig/voiceConfig/prebuiltVoiceConfig/voiceName";
        assert_eq!(body.pointer(voice).unwrap(), "Kore1");
        let (url, header, body) = of(Provider::Gradium, "https://r.example/api", "");
        assert_eq!(url, "https://r.example/api/speech/tts");
        assert_eq!(header, ["x-api-key", "k"]);
        assert_eq!(
            (&body["text"], &body["voice_id"]),
            (&json!("Hi there."), &json!("Kore1"))
        );
        let (url, _, body) = of(Provider::HeyGen, "https://h.example", "");
        assert_eq!(url, "https://h.example/v3/models/audio/tts/stream");
        assert_eq!(body["output_format"]["sample_rate_hertz"], 24_000);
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
