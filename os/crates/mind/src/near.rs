//! The relay's nearer server for the talk's model (`relay/near`, contract 0.309): `pai-cloud` alone
//! asks the relay for it; the lamp's own model is asked there while it is good
//! ([`ChatModel::is_near`]). A person's own model never is.
use crate::model::ChatModel;
use pai_bus::Bus;
use pai_msgs::RelayNear;

/// `relay/near`, from its one writer, checked by the kernel on a lamp: the relay's key goes there.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(RelayNear::TOPIC, name, RelayNear::TYPE, RelayNear::WRITERS)
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-cloud.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(RelayNear::TOPIC, name, RelayNear::TYPE)
}

/// Has `chat` follow `relay/near` from now on, read under `name`. Only the relay's own model does:
/// an address the settings pin elsewhere stays.
pub fn follow(bus: &Bus, name: &str, chat: ChatModel) {
    if !chat.on_the_relay() {
        return;
    }
    let reading = subscribe(bus, name).and_then(|mut said| {
        std::thread::Builder::new()
            .name("mind-near".into())
            .spawn(move || {
                loop {
                    match said.recv(RelayNear::EVERY) {
                        Ok(Some(message)) => {
                            if let Ok(near) = message.parse::<RelayNear>()
                                && near.check().is_ok()
                            {
                                chat.is_near(near.chat.as_deref(), near.read_us);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(RelayNear::EVERY),
                    }
                }
            })
    });
    if let Err(error) = reading {
        eprintln!(
            "{name}: relay/near is not read, and the model stays at its own address: {error}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Route;
    use std::time::{Duration, Instant};

    fn at(url: &str) -> ChatModel {
        let route = Route {
            url: url.into(),
            model: "m".into(),
            extra: serde_json::Map::new(),
            deepseek: true,
        };
        ChatModel::new(route, "k").unwrap()
    }

    /// What `pai-cloud` says reaches the relay's own model, and not one the settings pin elsewhere.
    #[test]
    fn the_relays_own_model_follows_what_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let relays =
            at("https://campaign-api.autonomous.ai/api/v1/ai/v1/deepseek/chat/completions");
        let pinned = at("https://api.example.invalid/v1/chat/completions");
        follow(&bus, "one", relays.clone());
        follow(&bus, "two", pinned.clone());
        let mut out = bus
            .publisher_declared(RelayNear::TOPIC, &RelayNear::declaration(), "cloud")
            .unwrap();
        let near = RelayNear {
            read_us: 1,
            chat: Some("https://near.example.invalid/v1/deepseek".into()),
            ..Default::default()
        };
        out.publish_json(pai_bus::monotonic_us(), &near).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while relays.nearer().is_none() {
            assert!(Instant::now() < until, "not followed");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(pinned.nearer().is_none());
    }
}
