//! How a program reads what the lamp knows in parts (contract 0.600), once for all of them: it listens to `world/state` and to the
//! parts it names, asks for one it missed or began too late for (`world/ask`), and hands one out only as `world/state` names it
//! now ([`pai_msgs::PartsHeld`]).
//!
//! [`Me`] is the first use of it: who the lamp is, beside the settings' own topics for one build. They still decide, and the
//! journal says of each whether both say the same: at its first word, and whenever that turns.
use pai_bus::service::{Client, call_id};
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{
    Energy, PartsHeld, SetupCharacter, SetupLanguage, SetupPlace, SetupVoice, SetupZone,
    WorldAnswer, WorldAsk, WorldMe, WorldPart, WorldParts, WorldState,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// What `world/state` says of its parts, and no more of it.
#[derive(Deserialize)]
struct Names {
    #[serde(default)]
    parts: Option<WorldParts>,
}

/// Some of the parts, as one program holds them.
pub struct Reader {
    bus: Bus,
    source: String,
    reader: String,
    state: Subscriber,
    parts: Vec<(String, Subscriber)>,
    held: PartsHeld,
    asks: Option<Client>,
    /// Why it can't ask, for as long as that goes on.
    unanswered: Option<String>,
}

impl Reader {
    /// `reader` is the name it listens under, one that this program uses for nothing else; `source` the one it asks under.
    pub fn open(bus: &Bus, reader: &str, source: &str, reads: &[&str]) -> io::Result<Self> {
        let state = bus.subscribe_typed(WorldState::TOPIC, reader, WorldState::TYPE)?;
        let mut parts = Self {
            bus: bus.clone(),
            source: source.to_owned(),
            reader: reader.to_owned(),
            state,
            parts: Vec::new(),
            held: PartsHeld::default(),
            asks: None,
            unanswered: None,
        };
        reads.iter().try_for_each(|name| parts.also(name))?;
        Ok(parts)
    }

    /// Reads the part `name` too from here on, as of somebody met only now. It is known from the world's next word on, asked for if need be.
    pub fn also(&mut self, name: &str) -> io::Result<()> {
        if self.parts.iter().any(|(one, _)| one == name) {
            return Ok(());
        }
        let topic = WorldPart::topic(name).ok_or(io::ErrorKind::NotFound)?;
        let (bus, reader) = (&self.bus, &self.reader);
        // What stands in a part is taken for true, so it is taken from `pai-world` alone.
        let part = if cfg!(all(
            target_os = "linux",
            not(any(test, feature = "test-seam"))
        )) {
            bus.subscribe_from(&topic, reader, WorldPart::TYPE, WorldPart::WRITERS)
        } else {
            bus.subscribe_typed(&topic, reader, WorldPart::TYPE)
        };
        self.parts.push((name.to_owned(), part?));
        Ok(())
    }

    /// Waits for the world's next word, and has all that it names, or knows why not ([`Self::unanswered`]). False if none came
    /// in time. Asking for a part waits for the answer: so not on a thread that has something else to do.
    pub fn hears(&mut self) -> io::Result<bool> {
        let Some(mut state) = self.state.recv(WorldState::EVERY)? else {
            return Ok(false);
        };
        // Some may have come while it asked for a part: only the newest says how the world stands now.
        while let Some(newer) = self.state.recv(Duration::ZERO)? {
            state = newer;
        }
        let Some(names) = state.parse::<Names>().ok().filter(|_| !state.expired) else {
            return Ok(false);
        };
        // A part goes out before the word that names it: it is here by now, or was said before this began.
        for (_, part) in &mut self.parts {
            while let Some(part) = part.recv(Duration::ZERO)? {
                if let Ok(part) = part.parse::<WorldPart>() {
                    self.held.part(part);
                }
            }
        }
        let lasts_us = u64::try_from(WorldState::LASTS.as_micros()).unwrap_or(u64::MAX);
        self.held.world(names.parts, monotonic_us() + lasts_us);
        let reads = |name: &str| self.parts.iter().any(|(one, _)| one == name);
        let wanted = self.held.wanted(reads);
        if wanted.parts.is_empty() {
            self.unanswered = None;
        } else {
            // Unanswered, the next `world/state` asks again.
            match self.answer(&wanted) {
                Ok(answer) => {
                    self.unanswered = None;
                    for part in answer.parts {
                        self.held.part(part);
                    }
                }
                Err(error) => self.unanswered = Some(error.to_string()),
            }
        }
        Ok(true)
    }

    fn answer(&mut self, wanted: &pai_msgs::WorldAsked) -> io::Result<WorldAnswer> {
        let asks = match &mut self.asks {
            Some(asks) => asks,
            // On the host's clock, on a scene's too: a call is over by that one.
            none => none.insert(crate::private_call::client(
                &Bus::new(self.bus.root().to_path_buf())?,
                WorldAsk::NAME,
                WorldAsk::STEM,
                &self.source,
                WorldAsk::SERVER,
            )?),
        };
        let wanted = serde_json::to_value(wanted)?;
        let answer = asks.call(&call_id(&self.source), &wanted, WorldState::EVERY)?;
        Ok(serde_json::from_value(answer)?)
    }

    /// The part `name` as it is now; none while nobody says how the world stands.
    pub fn told(&self, name: &str) -> Option<&Value> {
        self.held.told(name, monotonic_us())
    }

    /// Whether there is a part `name` now, here or still to come; none while nobody says how the world stands.
    pub fn names(&self, name: &str) -> Option<bool> {
        self.held.names(name, monotonic_us())
    }

    /// Why the last part that was missed isn't here.
    pub fn unanswered(&self) -> Option<&str> {
        self.unanswered.as_deref()
    }
}

/// One of the settings in `me`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Character,
    Energy,
    Language,
    Voice,
    Zone,
    Place,
}

/// How the two ways stand to each other for one setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Both {
    Same,
    Another,
    NotByTheWorld,
    NotByItsTopic,
}

impl Setting {
    fn name(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::Energy => "energy",
            Self::Language => "language",
            Self::Voice => "voice",
            Self::Zone => "zone",
            Self::Place => "place",
        }
    }

    /// None where neither way has it: a lamp whose person has set none.
    fn both(self, bus: &Bus, me: &WorldMe) -> Option<Both> {
        fn held<T: DeserializeOwned + PartialEq>(
            bus: &Bus,
            topic: &str,
            world: Option<&T>,
        ) -> Option<Both> {
            let own = bus.latest(topic).ok().flatten();
            let own = own.and_then(|own| own.parse::<T>().ok());
            match (own, world) {
                (None, None) => None,
                (Some(own), Some(world)) if own == *world => Some(Both::Same),
                (Some(_), Some(_)) => Some(Both::Another),
                (Some(_), None) => Some(Both::NotByTheWorld),
                (None, Some(_)) => Some(Both::NotByItsTopic),
            }
        }
        match self {
            Self::Character => held(bus, SetupCharacter::TOPIC, me.character.as_ref()),
            Self::Energy => held(bus, Energy::TOPIC, me.energy.as_ref()),
            Self::Language => held(bus, SetupLanguage::TOPIC, me.language.as_ref()),
            Self::Voice => held(bus, SetupVoice::TOPIC, me.voice.as_ref()),
            Self::Zone => held(bus, SetupZone::TOPIC, me.zone.as_ref()),
            Self::Place => held(bus, SetupPlace::TOPIC, me.place.as_ref()),
        }
    }
}

/// What the journal is told of the two ways: a turn is told once it still stands at the world's next word, as one of them is always
/// some milliseconds ahead.
#[derive(Default)]
struct Told {
    said: Vec<(Setting, Option<Both>)>,
    seen: Vec<(Setting, Option<Both>)>,
}

impl Told {
    fn line(&mut self, now: Vec<(Setting, Option<Both>)>) -> Option<String> {
        let stands = std::mem::replace(&mut self.seen, now.clone()) == now;
        if !stands || self.said == now {
            return None;
        }
        let each = now.iter().map(|(setting, both)| {
            let both = match both {
                None => "set by neither",
                Some(Both::Same) => "the same by both",
                Some(Both::Another) => "ANOTHER by its own topic",
                Some(Both::NotByTheWorld) => "NOT SAID by the world",
                Some(Both::NotByItsTopic) => "not said by its own topic",
            };
            format!("{} {both}", setting.name())
        });
        let line = each.collect::<Vec<_>>().join(", ");
        self.said = now;
        Some(line)
    }
}

/// Who the lamp is, read on a thread of its own.
pub struct Me {
    now: Arc<Mutex<Option<WorldMe>>>,
    /// The thread ends with it.
    _goes_on: Arc<()>,
}

impl Me {
    /// Begins to read `me` under `reader`, and holds `beside` against their own topics, which still decide. `log` is told how they
    /// stand to each other, never what they say.
    pub fn beside(
        bus: &Bus,
        reader: &str,
        source: &str,
        beside: &'static [Setting],
        log: fn(&str),
    ) -> io::Result<Self> {
        let mut parts = Reader::open(bus, reader, source, &[WorldMe::PART])?;
        let (now, goes_on) = (Arc::new(Mutex::new(None)), Arc::new(()));
        let (bus, held, here) = (bus.clone(), Arc::clone(&now), Arc::downgrade(&goes_on));
        thread::Builder::new()
            .name(format!("{reader} me"))
            .spawn(move || {
                let (began, mut told, mut unasked) = (Instant::now(), Told::default(), None);
                while here.strong_count() > 0 {
                    match parts.hears() {
                        Ok(true) => {}
                        Ok(false) => continue,
                        Err(error) => {
                            log(&format!("who it is, by the world: {error}"));
                            thread::sleep(WorldState::EVERY);
                            continue;
                        }
                    }
                    let why = parts.unanswered().map(str::to_owned);
                    if why != unasked {
                        if let Some(why) = &why {
                            log(&format!("{}: {why}", WorldAsk::NAME));
                        }
                        unasked = why;
                    }
                    // Not known just now: what was known goes on.
                    let Some(me) = parts.told(WorldMe::PART).and_then(WorldMe::of) else {
                        continue;
                    };
                    let each = beside.iter().map(|one| (*one, one.both(&bus, &me)));
                    if let Some(line) = told.line(each.collect()) {
                        let ms = began.elapsed().as_millis();
                        log(&format!(
                            "who it is, by the world, {ms} ms after this began: {line}"
                        ));
                    }
                    *held.lock().unwrap_or_else(PoisonError::into_inner) = Some(me);
                }
            })?;
        Ok(Self {
            now,
            _goes_on: goes_on,
        })
    }

    /// The last that was known; none until the world has said it once.
    pub fn now(&self) -> Option<WorldMe> {
        (self.now.lock().unwrap_or_else(PoisonError::into_inner)).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Publisher;
    use pai_bus::service::{Caller, Server, Writer};
    use serde_json::json;
    use std::collections::BTreeMap;

    /// A bus of its own, and a world that says what it is told to.
    struct Lamp {
        root: std::path::PathBuf,
        bus: Bus,
        state: Publisher,
        part: Publisher,
    }

    impl Drop for Lamp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Lamp {
        fn new(name: &str) -> Self {
            let root = std::path::PathBuf::from(format!("/tmp/pwp-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let state = bus
                .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
                .unwrap();
            let topic = WorldPart::topic("me").unwrap();
            let part = bus
                .publisher_declared(&topic, &WorldPart::declaration(), "world")
                .unwrap();
            Self {
                root,
                bus,
                state,
                part,
            }
        }

        fn me(n: u64, body: Value) -> WorldPart {
            WorldPart {
                name: "me".into(),
                run_us: 1,
                n,
                forgot_us: None,
                body,
            }
        }

        fn names(&mut self, n: u64) {
            let parts = json!({"parts": {"run_us": 1, "n": BTreeMap::from([("me", n)])}});
            self.state.publish_json(monotonic_us(), &parts).unwrap();
        }
    }

    fn language(code: Option<&str>) -> Value {
        json!({"language": {"language": code}})
    }

    #[test]
    fn a_part_that_was_missed_is_asked_for_and_one_that_comes_is_taken() {
        let mut lamp = Lamp::new("ask");
        let mut reader = Reader::open(&lamp.bus, "test_me", "mind", &["me"]).unwrap();
        // Said before it listened, and nobody to ask: it isn't known, and that is told.
        lamp.names(1);
        while !reader.hears().unwrap() {}
        assert_eq!(reader.told("me"), None);
        assert!(reader.unanswered().is_some());
        let caller = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-mind.service".into()),
        };
        let allowed = [Writer::new("pai-mind.service", "root")];
        let mut server = Server::bind_private_for_test(
            &lamp.bus,
            WorldAsk::NAME,
            WorldAsk::STEM,
            "world",
            &allowed,
            caller,
        )
        .unwrap();
        thread::spawn(move || {
            loop {
                if let Ok(Some(request)) = server.recv(Duration::from_secs(1)) {
                    let asked = serde_json::from_value(request.body.clone()).unwrap();
                    let me = Lamp::me(1, language(Some("vi")));
                    let answer = WorldAnswer::to(&asked, |_| Some(&me));
                    let _ = server.reply(request, Ok(serde_json::to_value(answer).unwrap()));
                }
            }
        });
        let until = Instant::now() + Duration::from_secs(20);
        while reader.told("me") != Some(&language(Some("vi"))) {
            assert!(Instant::now() < until, "{:?}", reader.unanswered());
            lamp.names(1);
            reader.hears().unwrap();
        }
        assert_eq!(reader.unanswered(), None);
        // The next one comes by itself, before the word that names it.
        let next = Lamp::me(2, language(None));
        lamp.part.publish_json(monotonic_us(), &next).unwrap();
        lamp.names(2);
        while !reader.hears().unwrap() {}
        assert_eq!(reader.told("me"), Some(&language(None)));
        // Of several words of the world that wait, the newest counts, and one step takes them all.
        lamp.names(2);
        lamp.names(1);
        lamp.state.publish_json(monotonic_us(), &json!({})).unwrap();
        thread::sleep(Duration::from_millis(50));
        while !reader.hears().unwrap() {}
        assert_eq!(reader.told("me"), None);
        assert!(!reader.hears().unwrap());
    }

    /// The talk begins to read of somebody as it first hears them.
    #[test]
    fn a_part_can_be_read_from_later_on() {
        let mut lamp = Lamp::new("also");
        let mut reader = Reader::open(&lamp.bus, "test_also", "mind", &[]).unwrap();
        let mut says = |reader: &mut Reader, n| {
            let part = Lamp::me(n, language(Some("vi")));
            lamp.part.publish_json(monotonic_us(), &part).unwrap();
            lamp.names(n);
            while !reader.hears().unwrap() {}
        };
        says(&mut reader, 1);
        assert_eq!(reader.told("me"), None);
        assert_eq!(reader.unanswered(), None, "nobody asked for it");
        reader.also("me").unwrap();
        reader.also("me").unwrap();
        assert_eq!(reader.parts.len(), 1);
        says(&mut reader, 2);
        assert_eq!(reader.told("me"), Some(&language(Some("vi"))));
        assert!(reader.also("no such part!").is_err());
    }

    #[test]
    fn who_it_is_is_kept_while_nobody_says_and_known_once_it_is_said() {
        let mut lamp = Lamp::new("me");
        let me = Me::beside(&lamp.bus, "test_me", "mind", &[Setting::Language], |_| {}).unwrap();
        assert_eq!(me.now(), None);
        let until = Instant::now() + Duration::from_secs(20);
        let vi = WorldMe::of(&language(Some("vi")));
        while me.now() != vi {
            assert!(Instant::now() < until, "{:?}", me.now());
            let part = Lamp::me(1, language(Some("vi")));
            lamp.part.publish_json(monotonic_us(), &part).unwrap();
            lamp.names(1);
            thread::sleep(Duration::from_millis(20));
        }
        // A world begun anew that has none yet.
        for _ in 0..5 {
            lamp.state.publish_json(monotonic_us(), &json!({})).unwrap();
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(me.now(), vi);
    }

    /// The journal has a line at the first word of the world, also where both say the same, and one each time that turns and stays so.
    #[test]
    fn the_journal_says_that_both_are_the_same_and_what_turns() {
        use Both::{Another, Same};
        use Setting::{Language, Voice};
        let mut told = Told::default();
        let same = vec![(Language, Some(Same)), (Voice, None)];
        assert_eq!(
            told.line(same.clone()),
            None,
            "one word of the world is no standing"
        );
        assert_eq!(
            told.line(same.clone()).unwrap(),
            "language the same by both, voice set by neither"
        );
        assert_eq!(told.line(same.clone()), None);
        // Its own topic is some milliseconds ahead: no difference.
        let another = vec![(Language, Some(Another)), (Voice, None)];
        assert_eq!(told.line(another.clone()), None);
        assert_eq!(told.line(same), None);
        assert_eq!(told.line(another.clone()), None);
        assert!(told.line(another).unwrap().contains("language ANOTHER"));
    }

    /// Each setting is held as its own topic has it: set to none is another thing than not said.
    #[test]
    fn a_setting_is_held_against_its_own_topic() {
        let lamp = Lamp::new("set");
        let mut says = lamp
            .bus
            .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
            .unwrap();
        let of = |body: Value| Setting::Language.both(&lamp.bus, &WorldMe::of(&body).unwrap());
        assert_eq!(of(json!({})), None);
        assert_eq!(of(language(None)), Some(Both::NotByItsTopic));
        says.publish_json(monotonic_us(), &json!({"language": null}))
            .unwrap();
        assert_eq!(of(language(None)), Some(Both::Same));
        assert_eq!(of(language(Some("vi"))), Some(Both::Another));
        assert_eq!(of(json!({})), Some(Both::NotByTheWorld));
    }
}
