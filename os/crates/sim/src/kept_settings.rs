//! The keepers of a lamp's settings, played (`--settings`): setup's `voice/set` with the yes it says on `consent/state`
//! (`pai-setup settings`), and `pai-cloud`'s end of `reports/request` with its `reports/state`. `pai-act` asks them as it does on a lamp (`docs/act.md`, contract
//! 0.167) and the mind reads from them which settings are on. What is asked for is kept here and said, for the run alone.
//!
//! A language, voice or speech speed is refused as `not_kept`, as when setup can't write its folder, so a scene also shows a setting
//! that could not be changed. With `--setup-helper` the speech settings are kept for this run.
//!
//! They stand on the host's clock, where `pai-act` asks. A scene's mind reads on the scene's, so what is kept is said with no
//! lifespan: a reader on either clock has it.
use pai_bus::{Bus, Declaration, Kind, Publisher, service::Server};
use pai_msgs::{
    Consent, ConsentState, ReportsBy, ReportsRequest, ReportsState, SetupLanguage, SetupVoice,
    VoiceSetReply, VoiceSetRequest,
};
use serde_json::{Value, json};
use std::{io, time::Duration};

/// The flag that starts them.
pub const FLAG: &str = "--settings";
/// The flag that has the language and the voice kept too.
pub const HELPER_FLAG: &str = "--setup-helper";
/// How often what is kept is said again, as setup does.
const SAY_EVERY: Duration = ConsentState::EVERY;

/// What setup keeps of how it speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Speech {
    language: &'static str,
    voice: &'static str,
    speed: &'static str,
}

/// The settings as they are, the first two on at first, as on a lamp nobody has said no to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kept {
    watching: bool,
    by_voice: bool,
    reports: bool,
    /// None where they can't be kept.
    speech: Option<Speech>,
    /// Its quiet night, none before anybody set one. Kept and answered here; the programs that go by it read the lamp's file.
    night: Option<Option<pai_local_time::QuietWindow>>,
}

impl Kept {
    const FIRST: Self = Self {
        watching: true,
        by_voice: false,
        reports: true,
        speech: None,
        night: None,
    };

    /// With the language and the voice kept too, or not.
    fn first(helper: bool) -> Self {
        Self {
            speech: helper.then_some(Speech {
                language: "en",
                voice: pai_msgs::chosen_voice::ELEVENLABS_VOICES[0].0,
                speed: "normal",
            }),
            ..Self::FIRST
        }
    }

    /// One ask of `voice/set`: what is kept then, or why it isn't.
    fn set(&mut self, body: &Value) -> Result<Value, String> {
        let ask = serde_json::from_value::<VoiceSetRequest>(body.clone())
            .ok()
            .filter(|ask| ask.check().is_ok())
            .ok_or("bad_request")?;
        if ask.name == pai_msgs::QUIET_AT_NIGHT {
            let night = pai_local_time::QuietWindow::parse(&ask.value).map_err(|_| "not_kept")?;
            let was = self.night.replace(night);
            return Ok(json!(VoiceSetReply {
                changed: was != Some(night),
                was: was.map(|was| was.map_or_else(|| "off".to_owned(), |night| night.setting())),
                value: ask.value,
                note: None,
            }));
        }
        let (was, note) = if ask.name == pai_msgs::WATCHING_DESK {
            let on = ask.value == "on";
            let was = std::mem::replace(&mut self.watching, on);
            self.by_voice |= !on || !was;
            (
                if was { "on" } else { "off" },
                Some(VoiceSetReply::desk_note(on).to_owned()),
            )
        } else {
            let speech = self.speech.as_mut().ok_or("not_kept")?;
            if ask.name == pai_msgs::SPEECH_SPEED {
                let speed = pai_msgs::SPEECH_SPEEDS
                    .into_iter()
                    .find(|&s| s == ask.value)
                    .ok_or("bad_request")?;
                let was = std::mem::replace(&mut speech.speed, speed);
                return Ok(json!(VoiceSetReply {
                    value: ask.value,
                    was: Some(was.to_owned()),
                    changed: was != speed,
                    note: None
                }));
            }
            let (kept, known) = if ask.name == pai_msgs::LANGUAGE {
                (&mut speech.language, &pai_msgs::LANGUAGES[..])
            } else {
                (&mut speech.voice, pai_msgs::chosen_voice::ELEVENLABS_VOICES)
            };
            let (now, _) = *known
                .iter()
                .find(|(name, _)| *name == ask.value)
                .ok_or("not_kept")?;
            let was = std::mem::replace(kept, now);
            // As setup says it.
            let note = "you begin with it in a few seconds, once you have finished speaking";
            (was, (was != now).then(|| note.to_owned()))
        };
        Ok(json!(VoiceSetReply {
            changed: was != ask.value,
            was: Some(was.to_owned()),
            value: ask.value,
            note,
        }))
    }

    /// An ask of `pai-cloud`: the bus can stop the reports, never start them.
    fn asked(&mut self, ask: &ReportsRequest) {
        self.reports &= ask.share;
    }

    fn consents(self) -> ConsentState {
        let seen_activity = Consent {
            allowed: self.watching,
            no: !self.watching,
            by: Some(if self.by_voice { "voice" } else { "app" }.into()),
            ..Consent::default()
        };
        ConsentState {
            seen_activity,
            ..ConsentState::default()
        }
    }

    fn sends(self) -> ReportsState {
        ReportsState {
            share: self.reports,
            by: Some(if self.reports {
                ReportsBy::Setup
            } else {
                ReportsBy::Voice
            }),
            ..ReportsState::default()
        }
    }
}

/// Keeps the settings on `bus` until the bus ends, the language and the voice too with `helper`.
pub fn serve(bus: &Bus, helper: bool) -> io::Result<()> {
    crate::units::standing_in("pai-setup-settings.service", "root");
    let mut asks = Server::bind_private(
        bus,
        VoiceSetRequest::SERVICE,
        VoiceSetRequest::STEM,
        "setup",
        &callers(),
    )?;
    let mut stops = bus.subscribe_typed(ReportsRequest::TOPIC, "cloud", ReportsRequest::TYPE)?;
    let latest = |topic, kind, version, source| {
        bus.publisher_declared(
            topic,
            &Declaration::new(kind, version, Kind::Latest).every(SAY_EVERY),
            source,
        )
    };
    let mut consents: Publisher = latest(
        ConsentState::TOPIC,
        ConsentState::TYPE,
        ConsentState::VERSION,
        "setup",
    )?;
    let mut reports: Publisher = latest(
        ReportsState::TOPIC,
        ReportsState::TYPE,
        ReportsState::VERSION,
        "cloud",
    )?;
    let mut setup = helper
        .then(|| {
            io::Result::Ok((
                bus.publisher_declared(
                    SetupLanguage::TOPIC,
                    &SetupLanguage::declaration(),
                    "setup",
                )?,
                bus.publisher_declared(SetupVoice::TOPIC, &SetupVoice::declaration(), "setup")?,
            ))
        })
        .transpose()?;
    let mut kept = Kept::first(helper);
    let mut said: Option<(std::time::Instant, Kept)> = None;
    let mut speaks: Option<Speech> = None;
    loop {
        // As setup: at its start, and at each change.
        if let (Some((language, voice)), Some(now)) = (&mut setup, kept.speech)
            && speaks != Some(now)
        {
            let now_us = pai_ipc::monotonic_us();
            language.publish_json(now_us, &SetupLanguage::of_text(Some(now.language)))?;
            voice.publish_json(
                now_us,
                &SetupVoice {
                    speed: Some(now.speed.to_owned()),
                    voice: Some(now.voice.to_owned()),
                    own: None,
                },
            )?;
            speaks = Some(now);
        }
        if said.is_none_or(|(at, was)| was != kept || at.elapsed() >= SAY_EVERY) {
            let now_us = pai_ipc::monotonic_us();
            consents.publish_json(now_us, &kept.consents())?;
            reports.publish_json(now_us, &kept.sends())?;
            said = Some((std::time::Instant::now(), kept));
        }
        // Short, so that a stop of the reports is said well inside the 2 s that pai-act waits for it.
        if let Some(call) = asks.recv(Duration::from_millis(50))? {
            let answer = kept.set(&call.body);
            asks.reply(call, answer)?;
        }
        while let Some(message) = stops.recv(Duration::ZERO)? {
            if let Ok(ask) = message.parse::<ReportsRequest>() {
                kept.asked(&ask);
            }
        }
    }
}

/// `pai-act` alone, and this process's own user where no unit names a caller, as setup has it.
fn callers() -> Vec<pai_bus::Writer> {
    let mut callers = VoiceSetRequest::CALLERS.to_vec();
    callers.push(pai_bus::Writer::same_user());
    callers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(name: &str, value: &str) -> Value {
        json!({"line": "l-1", "name": name, "value": value})
    }

    #[test]
    fn setting_the_pace_does_not_select_another_voice() {
        let mut kept = Kept::first(true);
        let first = kept.speech.unwrap();
        for speed in ["slow", "fast", "normal"] {
            let value = ask(pai_msgs::SPEECH_SPEED, speed);
            assert_eq!(kept.set(&value).unwrap()["changed"], true);
            assert_eq!(kept.set(&value).unwrap()["changed"], false);
            assert_eq!(kept.speech, Some(Speech { speed, ..first }));
        }
    }

    #[test]
    fn a_quiet_night_is_kept_and_so_is_none() {
        let mut kept = Kept::FIRST;
        for (value, was, changed) in [
            ("23:00-08:00", None, true),
            ("23:00-08:00", Some("23:00-08:00"), false),
            ("off", Some("23:00-08:00"), true),
        ] {
            let told = kept.set(&ask(pai_msgs::QUIET_AT_NIGHT, value)).unwrap();
            assert_eq!(
                (told["was"].as_str(), told["changed"].as_bool()),
                (was, Some(changed))
            );
        }
    }

    #[test]
    fn what_is_asked_for_is_kept_and_said() {
        let mut kept = Kept::FIRST;
        assert!(kept.consents().seen_activity.allowed && kept.sends().share);
        let off = ask(pai_msgs::WATCHING_DESK, "off");
        for (was, changed) in [("on", true), ("off", false)] {
            let note = VoiceSetReply::DESK_OFF_NOTE;
            let told = json!({"value": "off", "was": was, "changed": changed, "note": note});
            assert_eq!(kept.set(&off), Ok(told));
        }
        let consents = kept.consents();
        assert!(!consents.seen_activity.allowed && consents.seen_activity.no);
        consents.check().unwrap();
        for was in ["off", "on"] {
            let reply = kept.set(&ask(pai_msgs::WATCHING_DESK, "on")).unwrap();
            assert_eq!(reply["was"], was);
            assert_eq!(reply["note"], VoiceSetReply::DESK_NOTE);
            assert_eq!(kept.consents().seen_activity.by.as_deref(), Some("voice"));
        }
        kept.asked(&ReportsRequest::default());
        assert!(!kept.sends().share);
        // The bus never starts them again.
        kept.asked(&ReportsRequest {
            share: true,
            held: false,
        });
        assert!(!kept.sends().share);
    }

    #[test]
    fn one_that_can_not_be_kept_is_refused_and_changes_nothing() {
        let mut kept = Kept::FIRST;
        assert_eq!(
            kept.set(&ask(pai_msgs::LANGUAGE, "es")),
            Err("not_kept".into())
        );
        assert_eq!(
            kept.set(&ask(pai_msgs::REPORTS, "off")),
            Err("bad_request".into())
        );
        assert_eq!(kept, Kept::FIRST);
    }

    /// With the helper's flag both are kept, the one asked for and no other, and one that is so already is told as that.
    #[test]
    fn with_the_helper_there_a_language_and_a_voice_are_kept() {
        let mut kept = Kept::first(true);
        let first = kept.speech.unwrap();
        let spanish = kept.set(&ask(pai_msgs::LANGUAGE, "es")).unwrap();
        assert_eq!(
            (&spanish["value"], &spanish["changed"]),
            (&json!("es"), &json!(true))
        );
        assert_eq!(
            kept.set(&ask(pai_msgs::LANGUAGE, "es")),
            Ok(json!({"value": "es", "was": "es", "changed": false}))
        );
        assert_eq!(kept.speech.unwrap().voice, first.voice);
        kept.set(&ask(pai_msgs::VOICE, "Brian")).unwrap();
        assert_eq!(
            kept.speech,
            Some(Speech {
                language: "es",
                speed: "normal",
                voice: "Brian"
            })
        );
        assert_eq!(
            kept.set(&ask(pai_msgs::VOICE, "Nobody")),
            Err("bad_request".into())
        );
    }
}
