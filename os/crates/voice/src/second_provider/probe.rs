//! `pai-voice probe-cascade PROVIDER_CONFIG SECOND_CONFIG [RUNS]
//! [--wire [--kept] --speech | --wire --socket]`: the second route's voices
//! timed from where it runs, for the A/B of 19 Oct: the configured voice and
//! Gemini's speech model in the provider configuration's voice, one fixed
//! sentence each. A candidate without its key is left out, saying so.
//!
//! It prints milliseconds and counts only: never the words said, nor a key
//! or a URL. Each time runs from the request's start: to the first audio and
//! to the end, with the audio's length. Then the median and the 90th
//! percentile of each.
//!
//! As the voice does, the probe asks the relay for its near addresses once
//! as it starts, with the route's key, and each arm that goes through the
//! relay reaches the address the voice would: near where the routes name one and the voice
//! may route that service (`worker::relay_routable`), else its normal
//! address; an address the unit's environment gives
//! (`PAI_SECOND_*_BASE_URL`) is pinned and never routed. Each such arm's
//! run line ends `relay=near`, `relay=normal` or `relay=pinned` and the
//! host it reached, never a path or a key ([`Relay`]).
//!
//! With `--wire`, where a piece of speech's time goes between the lamp and
//! ElevenLabs ([`wire`]).
use super::net::{
    self, GeminiTts, Tts,
    routes::{self, Routes},
};
use super::worker::{RouteFlags, SpeechRoute, relay_routable};

pub mod nightly;
pub mod wire;
use crate::second_config::{CREDENTIALS_ENV, Key, SecondConfig};
use futures_util::{
    StreamExt,
    stream::{self, BoxStream},
};
use std::{io, path::Path, sync::Arc};
use tokio::time::Instant;

/// The sentence every voice says: a short first clause, as the route asks.
pub const SENTENCE: &str = "Sure, I can help with that.";

/// One speech request's times, in ms from its start, and its audio's length.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct SpeechTimes {
    pub first: Option<u64>,
    pub done: u64,
    pub audio: u64,
}

fn ms(from: Instant) -> u64 {
    from.elapsed().as_millis().try_into().unwrap_or(u64::MAX)
}

/// The times of a voice saying something: its first audio and its end.
pub async fn time_speech(
    mut speech: BoxStream<'_, net::Result<Vec<i16>>>,
    from: Instant,
) -> net::Result<SpeechTimes> {
    let mut times = SpeechTimes::default();
    let mut samples = 0u64;
    while let Some(packet) = speech.next().await {
        let packet = packet?;
        if times.first.is_none() && !packet.is_empty() {
            times.first = Some(ms(from));
        }
        samples += packet.len() as u64;
    }
    times.done = ms(from);
    times.audio = samples * 1_000 / u64::from(net::TTS_SAMPLE_RATE);
    Ok(times)
}

/// The `p`th percentile of `values` (nearest rank); `None` when empty.
pub fn percentile(values: &[u64], p: u64) -> Option<u64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let rank = (p * sorted.len() as u64).div_ceil(100).max(1);
    sorted.get(usize::try_from(rank).ok()? - 1).copied()
}

enum Voice {
    Configured(Box<Tts>),
    Gemini(GeminiTts),
}

impl Voice {
    fn speak(self: Arc<Self>, text: &'static str) -> BoxStream<'static, net::Result<Vec<i16>>> {
        stream::once(async move {
            match &*self {
                Voice::Configured(tts) => match tts.speak(text).await {
                    Ok(speech) => stream::try_unfold(speech, |mut speech| async move {
                        Ok(speech.next().await?.map(|packet| (packet, speech)))
                    })
                    .boxed(),
                    Err(error) => stream::iter([Err(error)]).boxed(),
                },
                Voice::Gemini(tts) => match tts.speak(text).await {
                    Ok(speech) => stream::try_unfold(speech, |mut speech| async move {
                        Ok(speech.next().await?.map(|packet| (packet, speech)))
                    })
                    .boxed(),
                    Err(error) => stream::iter([Err(error)]).boxed(),
                },
            }
        })
        .flatten()
        .boxed()
    }
}

/// One candidate's times over the runs, for the summary.
#[derive(Default)]
struct Kept {
    first: Vec<u64>,
    done: Vec<u64>,
    failed: u32,
}

impl Kept {
    fn summary(&self, name: &str) -> String {
        let show =
            |values: &[u64], p| percentile(values, p).map_or("none".into(), |v| v.to_string());
        format!(
            "{name} runs={} failed={} first_p50_ms={} first_p90_ms={} done_p50_ms={}",
            self.done.len() as u32 + self.failed,
            self.failed,
            show(&self.first, 50),
            show(&self.first, 90),
            show(&self.done, 50),
        )
    }
}

fn shown(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |v| v.to_string())
}

/// The address an arm through the relay reaches, as the voice would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relay {
    /// The relay's near address for the service.
    Near(String),
    /// The service's normal address: `second.json`'s.
    Normal(String),
    /// The address the unit's environment gave (`PAI_SECOND_*_BASE_URL`):
    /// never routed.
    Pinned(String),
}

impl Relay {
    /// Where the arm's requests go.
    pub fn url(&self) -> &str {
        match self {
            Self::Near(url) | Self::Normal(url) | Self::Pinned(url) => url,
        }
    }

    /// The end of a run's line: which relay and its host, never a path or
    /// a key ([`crate::second_config::host`]).
    pub fn told(&self) -> String {
        let which = match self {
            Self::Near(_) => "near",
            Self::Normal(_) => "normal",
            Self::Pinned(_) => "pinned",
        };
        format!(
            " relay={which} host={}",
            crate::second_config::host(self.url())
        )
    }

    /// The run line's ending for an arm that may have a relay.
    fn shown(relay: Option<&Self>) -> String {
        relay.map(Self::told).unwrap_or_default()
    }
}

/// The relay's near addresses, when `on` (always, as on a lamp; off only in
/// a test): asked once where the voice asks them ([`routes::url`]), with
/// the route's key, and read as it reads them ([`routes::read`]); off, or
/// not read, none. Says which services are near, never where.
pub async fn relay_routes(config: &SecondConfig, on: bool) -> Routes {
    if !on {
        println!("relay routes: off");
        return Routes::default();
    }
    let url = routes::url(&config.llm_base_url);
    let authorization = format!("Bearer {}", config.llm_key.expose());
    match routes::read(net::get_json(&url, &authorization).await) {
        routes::Read::Routes {
            routes, refused, ..
        } => {
            for service in refused {
                println!(
                    "relay routes: the {service} route is not an address to use; {service} stays at its normal one"
                );
            }
            println!("relay {}", routes.told());
            routes
        }
        routes::Read::Keep(why) => {
            println!("relay routes: not read ({why}); every arm at its normal address");
            Routes::default()
        }
    }
}

/// [`relay_routes`] for the route at `second_config`, with the unit's
/// environment over the file, for `--wire`, whose requests are made by hand.
pub async fn relay_routes_at(second_config: &Path) -> io::Result<Routes> {
    let config = crate::second_config::load_from_path(second_config)?
        .with_environment(|name| pai_env::var_os(name))?;
    Ok(relay_routes(&config, true).await)
}

/// A service's relay: the near address `near` when the voice may route it
/// (`routable`, never a pinned one), else the address the unit pinned, else
/// its normal one.
fn relay_for(normal: &str, pinned: bool, routable: bool, near: Option<&String>) -> Relay {
    match near.filter(|_| routable) {
        Some(url) => Relay::Near(url.clone()),
        None if pinned => Relay::Pinned(normal.to_owned()),
        None => Relay::Normal(normal.to_owned()),
    }
}

/// The configured voice's relay (`tts_base_url`), as the route reaches it
/// when it is the lamp's one voice.
pub fn speech_relay(config: &SecondConfig, routes: &Routes) -> Relay {
    let routable = relay_routable(config, RouteFlags::default(), None).speech;
    relay_for(
        &config.tts_base_url,
        config.pinned.speech,
        routable,
        routes.speech.as_ref(),
    )
}

/// The route's own Gemini's relay (`gemini_base_url`) with `key`, as
/// `PAI_SECOND_SPEECH=gemini` reaches it.
pub fn gemini_relay(config: &SecondConfig, routes: &Routes, key: &Key) -> Relay {
    let route = RouteFlags {
        speech: Some(SpeechRoute::Gemini),
        ..RouteFlags::default()
    };
    let routable = relay_routable(config, route, Some(key)).gemini;
    relay_for(
        &config.gemini.base_url,
        config.pinned.gemini,
        routable,
        routes.gemini.as_ref(),
    )
}

/// The probe, as `pai-voice probe-cascade` runs it.
pub async fn run(provider_config: &Path, second_config: &Path, runs: u32) -> io::Result<()> {
    let provider = crate::config::ProviderConfig::load(provider_config)?;
    // The unit's environment over the file, as the worker reads it: a
    // drop-in's PAI_SECOND_DEEPSEEK_BASE_URL is then probed too (#1934).
    let config = crate::second_config::load_from_path(second_config)?
        .with_environment(|name| pai_env::var_os(name))?;
    // The relay's near addresses, as the voice unit's environment asks.
    let routes = relay_routes(&config, true).await;
    let credentials = pai_env::var_os(CREDENTIALS_ENV);
    let left_out = |what: &str, error: &io::Error| {
        println!("{what}: left out: {error}");
    };
    let speech = speech_relay(&config, &routes);
    let mut at = config.clone();
    at.tts_base_url = speech.url().to_owned();
    let mut voices: Vec<(String, Arc<Voice>, Option<Relay>)> = vec![(
        format!("speech={}", config.tts_provider.name().replace(' ', "_")),
        Arc::new(Voice::Configured(Box::new(
            Tts::new(&at).map_err(io::Error::other)?,
        ))),
        Some(speech),
    )];
    match super::worker::gemini_key(&provider, credentials.as_deref()) {
        Ok(key) => {
            let gemini = gemini_relay(&config, &routes, &key);
            voices.push((
                format!(
                    "speech=gemini({},{})",
                    config.gemini.speech_model,
                    provider.voice()
                ),
                Arc::new(Voice::Gemini(
                    GeminiTts::new(
                        gemini.url(),
                        &config.gemini.speech_model,
                        key.expose(),
                        provider.voice(),
                    )
                    .map_err(io::Error::other)?,
                )),
                Some(gemini),
            ));
        }
        Err(error) => left_out("gemini", &error),
    }
    let mut voice_kept: Vec<Kept> = voices.iter().map(|_| Kept::default()).collect();
    for run in 1..=runs {
        for ((name, voice, relay), kept) in voices.iter().zip(&mut voice_kept) {
            let relay = Relay::shown(relay.as_ref());
            let from = Instant::now();
            match time_speech(voice.clone().speak(SENTENCE), from).await {
                Ok(times) => {
                    println!(
                        "{name} run={run} first_audio_ms={} done_ms={} audio_ms={}{relay}",
                        shown(times.first),
                        times.done,
                        times.audio
                    );
                    kept.first.extend(times.first);
                    kept.done.push(times.done);
                }
                Err(error) => {
                    println!(
                        "{name} run={run} failed after {} ms: {error}{relay}",
                        ms(from)
                    );
                    kept.failed += 1;
                }
            }
        }
    }
    for ((name, ..), kept) in voices.iter().zip(&voice_kept) {
        println!("{}", kept.summary(name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    fn later<T: Send + 'static>(
        items: Vec<(u64, net::Result<T>)>,
    ) -> BoxStream<'static, net::Result<T>> {
        stream::iter(items)
            .then(|(wait, item)| async move {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                item
            })
            .boxed()
    }

    /// The first event, the first clause the route would say, the first
    /// search result, and the end, each from the request's start.
    #[tokio::test(start_paused = true)]
    async fn a_chat_is_timed_to_its_first_event_first_clause_search_and_end() {
        let answer = later(vec![
            (300, Ok(ChatEvent::Searched)),
            (500, Ok(ChatEvent::Text("Curl up".into()))),
            (100, Ok(ChatEvent::Text(" with a good book. Or".into()))),
            (300, Ok(ChatEvent::Text(" bake something.".into()))),
            (50, Ok(ChatEvent::Done)),
        ]);
        let times = time_chat(answer, Instant::now()).await.unwrap();
        assert_eq!(
            times,
            ChatTimes {
                first: Some(800),
                clause: Some(900),
                done: 1_250,
                searched: Some(300),
            }
        );
        // A call first: an event, no clause; one short answer is a clause
        // at its end; reasoning is not an event.
        let answer = later(vec![
            (100, Ok(ChatEvent::Reasoning(json!([])))),
            (500, Ok(ChatEvent::ToolCalls(Vec::new()))),
            (20, Ok(ChatEvent::Text("Done".into()))),
            (10, Ok(ChatEvent::Done)),
        ]);
        let times = time_chat(answer, Instant::now()).await.unwrap();
        assert_eq!(
            times,
            ChatTimes {
                first: Some(600),
                clause: Some(630),
                done: 630,
                searched: None,
            }
        );
        let failed = later::<ChatEvent>(vec![(5, Err(net::Error::Status(429)))]);
        assert_eq!(
            time_chat(failed, Instant::now()).await.unwrap_err(),
            net::Error::Status(429)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn speech_is_timed_to_its_first_audio_and_its_length_counted() {
        let speech = later(vec![
            (450, Ok(vec![1i16; 960])),
            (40, Ok(vec![1i16; 960])),
            (40, Ok(vec![1i16; 480])),
        ]);
        assert_eq!(
            time_speech(speech, Instant::now()).await.unwrap(),
            SpeechTimes {
                first: Some(450),
                done: 530,
                audio: 100
            }
        );
    }

    #[test]
    fn percentiles_are_the_nearest_rank() {
        let values = [900, 100, 500, 300, 700, 200, 400, 600, 800, 1_000];
        assert_eq!(percentile(&values, 50), Some(500));
        assert_eq!(percentile(&values, 90), Some(900));
        assert_eq!(percentile(&[42], 90), Some(42));
        assert_eq!(percentile(&[], 50), None);
    }

    use crate::second_provider::services::tests::{
        BASE, CHAT, ROUTES, answered, config_at, json_answer, stub,
    };

    /// The route at `relay`, DeepSeek through it at its normal address.
    fn through(name: &str, key: &str, relay: &str) -> crate::second_config::SecondConfig {
        let mut config = config_at(name, key, relay, relay);
        config.hosted.deepseek_base_url = Some(format!("{relay}{BASE}/deepseek"));
        config
    }

    /// The relay's DeepSeek arm asked once, as a run asks it.
    async fn asked(arm: &Candidate) -> ChatTimes {
        let messages = vec![Message::system("character"), Message::user(QUESTION)];
        time_chat(chat_stream(arm.1.clone(), messages), Instant::now())
            .await
            .unwrap()
    }

    /// The first builder on the Queue (#3126): the probe reads the relay's routes as the voice does, and its DeepSeek
    /// arm reaches the near address they name, saying so on each run's line;
    /// so does the configured voice.
    #[tokio::test]
    async fn a_probe_with_routes_on_reaches_the_near_address() {
        let near = stub("k-probe-near", vec![(CHAT, answered("near"))]).await;
        let routes = json!({"status": 1, "data": {
            "chat": format!("{}{BASE}/deepseek", near.url),
            "speech": format!("{}{BASE}", near.url),
            "listening": null, "gemini": null, "ttl_seconds": 600}});
        let relay = stub(
            "k-probe-near",
            vec![(ROUTES, json_answer(routes)), (CHAT, answered("relay"))],
        )
        .await;
        let config = through("probe-near", "k-probe-near", &relay.url);
        let routes = relay_routes(&config, true).await;
        assert_eq!(relay.seen(), ["GET /relay/routes HTTP/1.1"]);
        let arm = deepseek_relay_arm(&config, &routes, Arc::new(Vec::new))
            .unwrap()
            .unwrap();
        assert_eq!(
            arm.3,
            Some(Relay::Near(format!("{}{BASE}/deepseek", near.url)))
        );
        assert!(asked(&arm).await.first.is_some());
        assert_eq!(
            near.seen(),
            ["POST /api/v1/ai/v1/deepseek/chat/completions HTTP/1.1"]
        );
        assert_eq!(relay.asked(CHAT), 0);
        let told = arm.3.as_ref().unwrap().told();
        assert_eq!(told, format!(" relay=near host={}", &near.url[7..]));
        assert_eq!(
            speech_relay(&config, &routes),
            Relay::Near(format!("{}{BASE}", near.url))
        );
    }

    /// #8367: with the person's own ElevenLabs voice the speech never goes
    /// to the relay's near address, whatever the routes say, so their key
    /// never leaves for anywhere but ElevenLabs' own API; even a key that
    /// matched the relay's is not routed while the own voice is in place.
    #[test]
    fn an_own_voice_key_is_never_sent_to_the_relay() {
        let mut config = config_at(
            "probe-own-voice",
            "k-relay",
            "https://relay.invalid",
            "https://relay.invalid",
        );
        let routes = Routes {
            speech: Some("https://near.invalid/api/v1/ai".into()),
            ..Routes::default()
        };
        assert!(
            matches!(speech_relay(&config, &routes), Relay::Near(_)),
            "the lamp's own voice is routed"
        );
        config.hosted.lamps_voice = Some(crate::second_config::LampsVoice {
            base_url: config.tts_base_url.clone(),
            key: config.tts_key.clone(),
            voice: config.tts_voice.clone(),
        });
        config.tts_base_url = crate::second_config::ELEVENLABS_API.to_owned();
        assert_eq!(
            speech_relay(&config, &routes),
            Relay::Normal(crate::second_config::ELEVENLABS_API.to_owned()),
            "the same key: still not routed"
        );
        config.tts_key = crate::second_config::Key::for_test("sk-planted-8367-elevenlabs-fake");
        let relay = speech_relay(&config, &routes);
        assert_eq!(relay.url(), crate::second_config::ELEVENLABS_API);
        assert!(!relay.told().contains("near"), "{}", relay.told());
    }

    /// #8754: with the person's own Gemini voice the probe's speech is not
    /// routed to a near address either, as the voice's own isn't; the
    /// person's Gemini key is never the key of any arm, which the probe
    /// takes from the route's configured voice and Gemini alone.
    #[test]
    fn an_own_gemini_voice_key_is_never_sent_to_the_relay() {
        let mut config = config_at(
            "probe-own-gemini-voice",
            "k-relay",
            "https://relay.invalid",
            "https://relay.invalid",
        );
        let routes = Routes {
            speech: Some("https://near.invalid/api/v1/ai".into()),
            ..Routes::default()
        };
        assert!(matches!(speech_relay(&config, &routes), Relay::Near(_)));
        config.hosted.own_gemini_voice = Some(crate::second_config::OwnGeminiVoice {
            key: crate::second_config::Key::for_test("AIza-planted-8754"),
            voice: "Puck".into(),
        });
        let relay = speech_relay(&config, &routes);
        assert_eq!(relay, Relay::Normal(config.tts_base_url.clone()));
        assert!(!relay.told().contains("near"), "{}", relay.told());
        assert_eq!(config.tts_key.expose(), "k-relay");
        assert!(!format!("{config:?}").contains("AIza-planted"));
    }

    /// The same for the person's own Gradium or HeyGen voice: the probe's
    /// speech is not routed to a near address, and their key is never the
    /// key of any arm.
    #[test]
    fn an_own_gradium_or_heygen_voice_key_is_never_sent_to_the_relay() {
        let mut config = config_at(
            "probe-own-pcm-voice",
            "k-relay",
            "https://relay.invalid",
            "https://relay.invalid",
        );
        let routes = Routes {
            speech: Some("https://near.invalid/api/v1/ai".into()),
            ..Routes::default()
        };
        assert!(matches!(speech_relay(&config, &routes), Relay::Near(_)));
        for provider in [
            crate::second_config::PcmProvider::Gradium,
            crate::second_config::PcmProvider::HeyGen,
        ] {
            config.hosted.own_pcm_voice = Some(crate::second_config::OwnPcmVoice {
                provider,
                key: crate::second_config::Key::for_test("planted-pcm-8800"),
                voice: "NoJdNY6JTz".into(),
            });
            let relay = speech_relay(&config, &routes);
            assert_eq!(relay, Relay::Normal(config.tts_base_url.clone()));
            assert!(!relay.told().contains("near"), "{}", relay.told());
            assert_eq!(config.tts_key.expose(), "k-relay");
            assert!(!format!("{config:?}").contains("planted-pcm"));
        }
    }

    /// With the routes off the probe never asks for them, and its arms
    /// reach the normal address; an address the unit's environment gave is
    /// never routed, whatever the routes say.
    #[tokio::test]
    async fn a_probe_with_routes_off_reaches_the_normal_address() {
        let near = stub("k-probe-normal", vec![(CHAT, answered("near"))]).await;
        let routes = json!({"status": 1, "data": {
            "chat": format!("{}{BASE}/deepseek", near.url),
            "speech": format!("{}{BASE}", near.url), "ttl_seconds": 600}});
        let relay = stub(
            "k-probe-normal",
            vec![(ROUTES, json_answer(routes)), (CHAT, answered("relay"))],
        )
        .await;
        let config = through("probe-normal", "k-probe-normal", &relay.url);
        let off = relay_routes(&config, false).await;
        assert_eq!(off, Routes::default());
        assert_eq!(relay.asked(ROUTES), 0);
        let arm = deepseek_relay_arm(&config, &off, Arc::new(Vec::new))
            .unwrap()
            .unwrap();
        let normal = format!("{}{BASE}/deepseek", relay.url);
        assert_eq!(arm.3, Some(Relay::Normal(normal.clone())));
        assert!(asked(&arm).await.first.is_some());
        assert_eq!(relay.asked(CHAT), 1);
        assert_eq!(
            arm.3.as_ref().unwrap().told(),
            format!(" relay=normal host={}", &relay.url[7..])
        );
        assert_eq!(
            speech_relay(&config, &off),
            Relay::Normal(relay.url.clone())
        );
        // Pinned by the unit: the routes on, its own address all the same.
        let mut pinned = config.clone();
        pinned.pinned.chat = true;
        pinned.pinned.speech = true;
        let on = relay_routes(&pinned, true).await;
        assert!(on.chat.is_some());
        let arm = deepseek_relay_arm(&pinned, &on, Arc::new(Vec::new))
            .unwrap()
            .unwrap();
        assert_eq!(arm.3, Some(Relay::Pinned(normal)));
        assert!(asked(&arm).await.first.is_some());
        assert_eq!(relay.asked(CHAT), 2);
        assert!(near.seen().is_empty(), "{:?}", near.seen());
        assert_eq!(speech_relay(&pinned, &on), Relay::Pinned(relay.url.clone()));
        assert!(arm.3.unwrap().told().starts_with(" relay=pinned host="));
    }

    /// DeepSeek's list as its docs show it: each model, and whether it
    /// takes a picture; `deepseek-v4-pro` never does, whatever it says.
    #[test]
    fn deepseeks_models_are_read_with_whether_each_takes_a_picture() {
        let listed = json!({"object": "list", "data": [
            {"id": "deepseek-flash", "object": "model", "owned_by": "deepseek", "input_modalities": ["text", "image"]},
            {"id": "deepseek-v4-pro", "object": "model", "owned_by": "deepseek", "input_modalities": ["text", "image"]},
            {"id": "odd name", "object": "model", "owned_by": "x"},
            {"id": "deepseek-text", "object": "model", "owned_by": "deepseek"},
        ]});
        assert_eq!(
            deepseek_models(&listed),
            [
                ("deepseek-flash".to_owned(), true),
                ("deepseek-v4-pro".to_owned(), false),
                ("deepseek-text".to_owned(), false),
            ]
        );
        assert!(deepseek_models(&json!({})).is_empty());
    }
}
