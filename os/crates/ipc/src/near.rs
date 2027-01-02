//! The relay's nearer server for one of its services, as a program that asks the service takes it
//! (`relay/near`, contract 0.309). `pai-cloud` alone finds out which there are; here it is read, and
//! a server that fails is left alone until the relay has been asked again. The program asks its
//! service at [`Near::now`] and, when that fails, at the relay's own address.
use pai_bus::{Bus, Subscriber};
use pai_msgs::RelayNear;
use std::{
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

/// The company's relay: only an address of its own gives way to a nearer one.
pub const RELAY_HOST: &str = "campaign-api.autonomous.ai";

/// Whether `url` is the relay's own, over TLS.
pub fn on_the_relay(url: &str) -> bool {
    let host = url.strip_prefix("https://");
    host.and_then(|rest| rest.split('/').next()) == Some(RELAY_HOST)
}

/// Whether `base` is the relay's route to the talk's model: `relay/near`'s `chat` takes the place of the address that ends
/// `/deepseek` and of no other. The relay has more models, each on a route of its own, and a server for one hasn't the
/// others: a Qwen asked on DeepSeek's was refused on the lamp, every time (27 Dec, #12992).
pub fn is_the_talks(base: &str) -> bool {
    on_the_relay(base) && base.trim_end_matches('/').ends_with("/deepseek")
}

/// Whether a server that answers with `status` is down, lacks the service or is shut to this lamp.
/// Any other refusal is the service's word on what was asked, at either address.
pub fn fails(status: u16) -> bool {
    matches!(status, 401 | 403 | 404 | 500..)
}

/// Which of the relay's services.
#[derive(Clone, Copy, Debug)]
pub enum Service {
    /// The talk's model.
    Chat,
    /// The voice.
    Speech,
    /// Speech to text.
    Listening,
}

#[derive(Default)]
struct Kept {
    /// Whose, for the journal.
    name: String,
    url: Option<String>,
    read_us: u64,
    until: Option<Instant>,
    /// It failed: left alone until the relay has been asked again.
    failed: bool,
}

/// The nearer server of one service. Every clone is the same one; made by default it names none.
#[derive(Clone, Default)]
pub struct Near(Arc<Mutex<Kept>>);

impl Near {
    /// Follows `relay/near` for `service`, under the program's `name`: from `pai-cloud` alone, as the
    /// kernel names it, since the relay's key goes where it says. If it can't be read every ask stays
    /// at the relay's own address.
    pub fn follow(bus: &Bus, name: &str, service: Service) -> Self {
        let near = Self::default();
        near.kept().name = name.to_owned();
        let reading = bus
            .subscribe_from(RelayNear::TOPIC, name, RelayNear::TYPE, RelayNear::WRITERS)
            .and_then(|said| near.read(said, service));
        if let Err(error) = reading {
            eprintln!("{name}: relay/near isn't read, the relay's own address stays: {error}");
        }
        near
    }

    /// Reads `said` on a thread of its own, for as long as anyone holds this.
    fn read(&self, mut said: Subscriber, service: Service) -> io::Result<()> {
        let held = Arc::downgrade(&self.0);
        std::thread::Builder::new()
            .name("relay-near".into())
            .spawn(move || {
                while let Some(kept) = held.upgrade() {
                    let near = Self(kept);
                    match said.recv(RelayNear::EVERY) {
                        Ok(Some(message)) => {
                            if let Ok(now) = message.parse::<RelayNear>()
                                && now.check().is_ok()
                            {
                                near.told(service, &now);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(RelayNear::EVERY),
                    }
                }
            })
            .map(drop)
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What `pai-cloud` says now. One that failed is tried again once it is another one, or the relay
    /// has been asked since.
    pub fn told(&self, service: Service, now: &RelayNear) {
        let url = match service {
            Service::Chat => &now.chat,
            Service::Speech => &now.speech,
            Service::Listening => &now.listening,
        };
        let mut kept = self.kept();
        if kept.url != *url || kept.read_us != now.read_us {
            kept.url.clone_from(url);
            kept.read_us = now.read_us;
            kept.failed = false;
        }
        kept.until = Some(Instant::now() + RelayNear::GOOD_FOR);
    }

    /// Where to ask: none is the relay's own address.
    pub fn now(&self) -> Option<String> {
        let kept = self.kept();
        let good = !kept.failed && kept.until.is_some_and(|until| Instant::now() < until);
        kept.url.clone().filter(|_| good)
    }

    /// Whether the server at `url` failed, or isn't the one that was named last: what was opened there
    /// ahead isn't used.
    pub fn is_left(&self, url: &str) -> bool {
        let kept = self.kept();
        kept.failed || kept.url.as_deref() != Some(url)
    }

    /// The server at `url` gave no answer, or not a whole one. `why` is for the journal: no address.
    pub fn failed(&self, url: &str, why: &str) {
        let mut kept = self.kept();
        if kept.url.as_deref() == Some(url) && !kept.failed {
            kept.failed = true;
            eprintln!(
                "{}: the relay's nearer server failed ({why}): its own address is asked",
                kept.name
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const HERE: &str = "https://near.example.invalid/v1";
    const THERE: &str = "https://there.example.invalid/v1";

    fn says(url: Option<&str>, read_us: u64) -> RelayNear {
        RelayNear {
            read_us,
            speech: url.map(str::to_owned),
            ..Default::default()
        }
    }

    #[test]
    fn one_that_failed_is_left_until_the_relay_was_asked_again() {
        let near = Near::default();
        let told = |url, read_us| near.told(Service::Speech, &says(url, read_us));
        assert_eq!(near.now(), None);
        told(Some(HERE), 1);
        assert_eq!(near.now().as_deref(), Some(HERE));
        near.failed(THERE, "an older one");
        assert!(near.now().is_some());
        near.failed(HERE, "a test");
        told(Some(HERE), 1);
        assert_eq!(near.now(), None, "said again, not asked again");
        assert!(near.is_left(HERE));
        told(Some(HERE), 2);
        assert!(near.now().is_some());
        near.failed(HERE, "a test");
        told(Some(THERE), 2);
        assert_eq!(near.now().as_deref(), Some(THERE));
        assert!(near.is_left(HERE) && !near.is_left(THERE));
        told(None, 3);
        assert_eq!(near.now(), None);
    }

    #[test]
    fn each_service_has_its_own_and_one_nobody_says_any_more_lapses() {
        let near = Near::default();
        near.told(Service::Chat, &says(Some(HERE), 1));
        assert_eq!(near.now(), None);
        near.told(Service::Speech, &says(Some(HERE), 1));
        assert!(near.now().is_some());
        near.kept().until = Some(Instant::now());
        assert_eq!(near.now(), None);
        assert!(!near.is_left(HERE), "what is open there goes on");
    }

    #[test]
    fn what_is_said_on_the_bus_is_followed() {
        let dir = std::env::temp_dir().join(format!("ipc-near-{}", std::process::id()));
        let bus = Bus::new(&dir).unwrap();
        let near = Near::default();
        let said = bus.subscribe_typed(RelayNear::TOPIC, "test", RelayNear::TYPE);
        near.read(said.unwrap(), Service::Speech).unwrap();
        let mut out = bus
            .publisher_declared(RelayNear::TOPIC, &RelayNear::declaration(), "cloud")
            .unwrap();
        out.publish_json(pai_bus::monotonic_us(), &says(Some(HERE), 1))
            .unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while near.now().is_none() {
            assert!(Instant::now() < until, "not followed");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_relays_own_address_gives_way() {
        for (url, relays) in [
            ("https://campaign-api.autonomous.ai/api/v1/ai", true),
            ("http://campaign-api.autonomous.ai/api/v1/ai", false),
            ("https://campaign-api.autonomous.ai.example.com/v1", false),
            ("https://me@campaign-api.autonomous.ai/v1", false),
            ("https://api.example.com/campaign-api.autonomous.ai", false),
        ] {
            assert_eq!(on_the_relay(url), relays, "{url}");
        }
    }

    #[test]
    fn the_talks_nearer_server_stands_for_its_route_alone() {
        for (base, its) in [
            (
                "https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek",
                true,
            ),
            (
                "https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek/",
                true,
            ),
            (
                "https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1",
                false,
            ),
            ("https://campaign-api.autonomous.ai/api/v1/ai/v1", false),
            ("https://api.example.com/deepseek", false),
        ] {
            assert_eq!(is_the_talks(base), its, "{base}");
        }
    }
}
