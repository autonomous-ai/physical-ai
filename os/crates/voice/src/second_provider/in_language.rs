//! The services in the language and voice the owner has chosen now
//! (#12831, the PM's 18:44 of 25 Dec): a change needs no new start of the
//! voice, which was deaf for about 3 s each time and lost the line said then.
//!
//! What a start makes, made again: the whole of [`Net`] from the same files
//! by the same steps, so a voice is asked for exactly as after a restart.
//! It is made as a line begins (or a listener is opened for the next), never
//! in a line already begun, whose speech keeps the services it has.
use super::{
    AgentLine, Listener, Net, ReadAgain, Services,
    net::{self, ChatEvent},
};
use crate::language::Chosen;
use futures_util::{future::BoxFuture, stream::BoxStream};
use std::{
    io,
    sync::{Arc, Mutex, PoisonError},
};

type Again = Box<dyn Fn() -> io::Result<Net> + Send + Sync>;
type Asked = Box<dyn Fn() -> Chosen + Send + Sync>;

pub(super) struct InLanguage {
    chosen: Asked,
    again: Again,
    now: Mutex<Now>,
}

struct Now {
    chosen: Chosen,
    /// How many times the services were made again.
    setting: u64,
    net: Arc<Net>,
    /// Those the turn in hand began with: a listener opened for the next
    /// line while it is answered changes nothing of its speech.
    turns: Arc<Net>,
    /// The `setting` of those.
    turns_setting: u64,
}

impl InLanguage {
    /// `net`, made for `chosen`, and how it is made `again` from the files.
    pub(super) fn new(
        net: Net,
        chosen: Chosen,
        again: impl Fn() -> io::Result<Net> + Send + Sync + 'static,
    ) -> Self {
        Self::asking(net, chosen, Chosen::now, again)
    }

    fn asking(
        net: Net,
        chosen: Chosen,
        asked: impl Fn() -> Chosen + Send + Sync + 'static,
        again: impl Fn() -> io::Result<Net> + Send + Sync + 'static,
    ) -> Self {
        let net = Arc::new(net);
        Self {
            chosen: Box::new(asked),
            again: Box::new(again),
            now: Mutex::new(Now {
                chosen,
                setting: 0,
                turns: net.clone(),
                turns_setting: 0,
                net,
            }),
        }
    }

    /// The services the turn in hand began with.
    fn turns(&self) -> Arc<Net> {
        let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        now.turns.clone()
    }

    /// The services for what begins now, made again if another language or
    /// voice was chosen; ones that can't be made leave those there are, and
    /// the next line tries again.
    fn settled(&self) -> (Arc<Net>, u64) {
        let chosen = (self.chosen)();
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        if now.chosen != chosen {
            match (self.again)() {
                Ok(net) => {
                    now.net = Arc::new(net.in_place_of(&now.net));
                    now.setting += 1;
                    now.chosen = chosen;
                    eprintln!(
                        "pai-voice second: another language or voice was chosen: heard and spoken in it from here on, with no new start"
                    );
                }
                Err(error) => eprintln!(
                    "pai-voice second: another language or voice was chosen, but its services can't be made ({error}): as before"
                ),
            }
        }
        (now.net.clone(), now.setting)
    }
}

impl Services for InLanguage {
    fn agent_chat(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
        self.turns().agent_chat(line)
    }
    fn read_again(&self, request: u64, read: ReadAgain, care: bool) {
        self.turns().read_again(request, read, care);
    }
    fn agent_talk(&self, name: &str) -> BoxStream<'static, net::Result<ChatEvent>> {
        self.turns().agent_talk(name)
    }
    fn answer_lost(&self, request: u64, sure: bool) -> BoxFuture<'static, Option<String>> {
        self.turns().answer_lost(request, sure)
    }
    fn answer_waits(&self) -> BoxFuture<'static, ()> {
        self.turns().answer_waits()
    }
    fn listen(&self) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
        self.settled().0.listen()
    }
    fn listen_as(
        &self,
        model: crate::second_config::SttModel,
    ) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
        self.settled().0.listen_as(model)
    }
    fn read_whole(&self, request: u64, sound: Vec<i16>) -> BoxFuture<'static, net::Result<String>> {
        self.turns().read_whole(request, sound)
    }
    fn splits(&self) -> bool {
        self.turns().splits()
    }
    fn speak(&self, text: String) -> BoxStream<'static, net::Result<Vec<i16>>> {
        self.turns().speak(text)
    }
    fn speak_for(
        &self,
        text: String,
        turn: net::Turn,
    ) -> BoxStream<'static, net::Result<Vec<i16>>> {
        self.turns().speak_for(text, turn)
    }
    fn spoken(&self, request: u64) {
        self.turns().spoken(request);
    }
    fn warm(&self) -> BoxFuture<'static, ()> {
        self.turns().warm()
    }
    fn open_speech_ahead(&self, request: u64) {
        self.turns().open_speech_ahead(request);
    }
    fn turn_begins(&self) {
        let (net, setting) = self.settled();
        net.turn_begins();
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        now.turns = net;
        now.turns_setting = setting;
    }
    fn setting(&self) -> u64 {
        self.settled().1
    }
    fn speaks_in(&self) -> u64 {
        let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        now.turns_setting
    }
    fn link_back(&self) {
        self.turns().link_back();
    }
}

#[cfg(test)]
mod tests {
    use super::super::services::tests::{
        Stub, config_at, kept, near_speech, recording, routed, stub,
    };
    use super::*;
    use crate::language::Language;
    use crate::second_config::SecondConfig;
    use futures_util::StreamExt;
    use std::time::Duration;

    const KEY: &str = "k-in-language";

    /// `config` as `with_environment` makes it for `chosen`, whose files are
    /// the environment's on a lamp.
    fn told(mut config: SecondConfig, chosen: &Chosen) -> SecondConfig {
        if let Some(language) = chosen.language {
            config.stt_language = Some(language.stt().to_owned());
            if let Some(model) = language.speech_model() {
                config.tts_model = Some(model.to_owned());
            }
            config.tts_voice = Some(language.voice().to_owned());
        }
        if let Some(voice) = &chosen.voice {
            config.tts_voice = Some(voice.clone());
        }
        config
    }

    /// Services at a stand-in, and the choice they follow.
    fn following(name: &str, url: &str) -> (InLanguage, Arc<Mutex<Chosen>>) {
        let chosen = Arc::new(Mutex::new(Chosen::default()));
        let (asked, made) = (chosen.clone(), chosen.clone());
        let config = config_at(name, KEY, url, url);
        let net = Net::new(told(config.clone(), &Chosen::default())).unwrap();
        let services = InLanguage::asking(
            net,
            Chosen::default(),
            move || asked.lock().unwrap().clone(),
            move || Net::new(told(config.clone(), &made.lock().unwrap())).map_err(io::Error::other),
        );
        (services, chosen)
    }

    fn vietnamese() -> Chosen {
        Chosen {
            language: Some(Language::Vietnamese),
            voice: None,
        }
    }

    async fn say(services: &dyn Services, text: &str) {
        let mut speech = services.speak(text.into());
        while speech.next().await.is_some() {}
    }

    /// What the mind's answers do is passed on: that words of one wait to be
    /// said, and that there is none to a line, as no mind runs.
    #[tokio::test]
    async fn an_answer_that_waits_and_one_that_is_lost_are_told() {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir_all(&root).unwrap();
        let config = config_at(
            "answers-told",
            KEY,
            "http://127.0.0.1:9",
            "ws://127.0.0.1:9",
        );
        let net = Net::new(config).unwrap();
        let net = net.asking_the_mind_on(Some(&root)).unwrap();
        let services = InLanguage::asking(net, Chosen::default(), Chosen::default, || {
            unreachable!("nothing else is chosen")
        });
        let told = async |future: BoxFuture<'static, ()>| {
            tokio::time::timeout(Duration::from_secs(5), future).await
        };
        let mut waits = services.answer_waits();
        assert!(futures_util::FutureExt::now_or_never(&mut waits).is_none());

        crate::hearing::line_is(9_970, Some("in-language-line"));
        let lost = services.answer_lost(9_970, false);
        let lost = tokio::time::timeout(Duration::from_secs(5), lost).await;
        assert_eq!(lost.unwrap().as_deref(), Some("in-language-line"));

        services.turns().words_come("d-1", "h-1.2-3");
        told(waits).await.expect("words of an answer wait");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The language each listener opened at `stub` asked for, in turn.
    fn heard_in(stub: &Stub) -> Vec<Option<String>> {
        stub.seen()
            .iter()
            .map(|line| {
                let path = line.split(' ').nth(1).unwrap();
                reqwest::Url::parse(&format!("ws://x{path}"))
                    .unwrap()
                    .query_pairs()
                    .find(|(name, _)| name == "language")
                    .map(|(_, language)| language.into_owned())
            })
            .collect()
    }

    async fn speech_service() -> (String, Arc<Mutex<Vec<String>>>) {
        let head = "HTTP/1.1 200 OK\r\ncontent-length: 4\r\nconnection: close\r\n\r\n";
        recording(head.into(), vec![1, 0, 1, 0], KEY, Duration::ZERO).await
    }

    /// The product owner loves the voice: what a voice is asked for after a
    /// change is, byte for byte, what it is asked for after a start in the
    /// same language and voice; and with nothing changed, nothing is.
    #[tokio::test]
    async fn after_a_change_the_voice_is_asked_as_after_a_start() {
        for (at, chosen) in [
            Chosen::default(),
            vietnamese(),
            Chosen {
                language: Some(Language::Korean),
                voice: None,
            },
            Chosen {
                language: None,
                voice: Some("Kanna".into()),
            },
            Chosen {
                language: Some(Language::Spanish),
                voice: Some("Brian".into()),
            },
        ]
        .into_iter()
        .enumerate()
        {
            // Each body as it came; and each request line, which names the
            // voice.
            let (bodies, asked) = speech_service().await;
            let lines = stub(KEY, vec![]).await;
            for url in [&bodies, &lines.url] {
                let name = format!("same-voice-{at}");
                let started = Net::new(told(config_at(&name, KEY, url, url), &chosen)).unwrap();
                started.turn_begins();
                say(&started, "Good morning.").await;
                let (services, now) = following(&name, url);
                *now.lock().unwrap() = chosen.clone();
                services.turn_begins();
                say(&services, "Good morning.").await;
                assert_eq!(services.setting(), u64::from(chosen != Chosen::default()));
            }
            for asked in [asked.lock().unwrap().clone(), lines.seen()] {
                let (start, change) = asked.split_at(asked.len() / 2);
                assert!(!start.is_empty(), "{chosen:?}");
                assert_eq!(start, change, "{chosen:?}");
            }
        }
    }

    /// An answer begun keeps its voice to its end, though the listener for
    /// the next line is opened under it in the new language.
    #[tokio::test]
    async fn an_answer_keeps_its_voice_and_the_next_line_has_the_new_one() {
        let own = stub(KEY, vec![]).await;
        let (services, now) = following("mid-answer", &own.url);
        services.turn_begins();
        say(&services, "One.").await;
        *now.lock().unwrap() = vietnamese();
        assert!(
            services.listen().await.is_err(),
            "the stand-in is no socket"
        );
        assert_eq!((services.setting(), services.speaks_in()), (1, 0));
        say(&services, "One.").await;
        services.turn_begins();
        assert_eq!(services.speaks_in(), 1);
        say(&services, "One.").await;
        // Each request line names the voice.
        let mut asked = own.seen();
        asked.retain(|line| line.contains("/text-to-speech/"));
        assert_eq!(asked.len() % 3, 0, "{asked:?}");
        let one = asked.len() / 3;
        assert_eq!(asked[..one], asked[one..2 * one], "the same answer");
        assert_ne!(asked[one..2 * one], asked[2 * one..], "the next one");
    }

    /// The next listener hears the new language, and one kept from before is
    /// known as the old one's by its setting.
    #[tokio::test]
    async fn the_next_listener_hears_the_language_chosen_now() {
        let own = stub(KEY, vec![]).await;
        let (services, now) = following("listens", &own.url);
        let kept = services.setting();
        assert!(
            services.listen().await.is_err(),
            "the stand-in is no socket"
        );
        *now.lock().unwrap() = vietnamese();
        assert!(services.listen().await.is_err());
        assert_ne!(services.setting(), kept);
        assert!(services.listen().await.is_err());
        let heard = heard_in(&own);
        assert_eq!(heard.len(), 3);
        assert_ne!(heard[0].as_deref(), Some("vi"));
        assert_eq!(&heard[1..], [Some("vi".into()), Some("vi".into())]);
    }

    /// The near addresses the first services' task keeps reading are the new
    /// ones' too.
    #[tokio::test]
    async fn the_relays_near_addresses_stay() {
        let own = stub(KEY, vec![]).await;
        let near = stub(KEY, vec![]).await;
        let routable = super::super::services::Routable {
            speech: true,
            listening: true,
            gemini: false,
        };
        let net = routed(config_at("near", KEY, &own.url, &own.url), routable);
        let routes = kept(&net);
        let url = own.url.clone();
        let services = InLanguage::asking(net, Chosen::default(), vietnamese, move || {
            let config = config_at("near", KEY, &url, &url);
            Ok(routed(told(config, &vietnamese()), routable))
        });
        routes.set(near_speech(&near));
        services.turn_begins();
        assert_eq!(services.setting(), 1);
        say(&services, "One.").await;
        assert!(near.asked("/text-to-speech/") > 0);
    }

    /// Services that can't be made leave those there are; the next line
    /// tries again.
    #[tokio::test]
    async fn services_that_cannot_be_made_leave_the_old_ones() {
        let (url, asked) = speech_service().await;
        let config = config_at("refused", KEY, &url, &url);
        let tries = Arc::new(Mutex::new(0));
        let tried = tries.clone();
        let services = InLanguage::asking(
            Net::new(config).unwrap(),
            Chosen::default(),
            vietnamese,
            move || {
                *tried.lock().unwrap() += 1;
                Err(io::Error::other("no file"))
            },
        );
        for _ in 0..2 {
            services.turn_begins();
            say(&services, "One.").await;
        }
        assert_eq!(*tries.lock().unwrap(), 2);
        assert_eq!(services.setting(), 0);
        assert_eq!(asked.lock().unwrap().len(), 2);
    }
}
