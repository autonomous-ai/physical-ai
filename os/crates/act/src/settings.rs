//! A setting a person asked for that isn't the volume (`set_setting`, contract 0.167),
//! asked of the program that keeps it, and what it is then, as that program says it:
//!
//! - `usage_reports`: `pai-cloud`, on `reports/request`. It can only be asked to stop, and it has stopped
//!   once its own `reports/state` says so.
//! - `watching_desk`, `language`, `voice`: `pai-voice`, on `voice/set`.
//! - `work_goes_to`: `pai-tasks` ([`Work::goes_to`]).
//!
//! The volume goes to `pai-voice` on `volume/call`, as every other call for it does.
use crate::Replied;
use crate::tasks::Work;
use pai_bus::Bus;
use pai_bus::service::Client;
use pai_msgs::{
    ConsentState, ReportsRequest, ReportsState, Setting, SettingOwner, VoiceSetReply,
    VoiceSetRequest, Went,
};
use serde_json::{Value, json};
use std::io;
use std::thread;
use std::time::{Duration, Instant};

/// How long `pai-cloud` has to say the reports stopped: it looks for an ask at each turn of its
/// loop.
const STOPPED_WITHIN: Duration = Duration::from_secs(2);
/// How long `pai-voice` has to keep one: it asks root's helper for a language, up to 2 s.
const KEPT_WITHIN: Duration = Duration::from_millis(2_500);
/// How often `reports/state` is looked at meanwhile.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// Whether the call `name` with `args` is a setting asked for here, not on `volume/call`.
pub(crate) fn is_asked_here(name: &str, args: &Value) -> bool {
    name == pai_msgs::SET_SETTING
        && Setting::asked(args).is_some_and(|(setting, _)| setting.owner != SettingOwner::Volume)
}

/// One setting asked of its program, for the line `cause`. Its end is told here: neither program
/// tells one.
pub(crate) fn set(
    bus: &Bus,
    voice: &mut Option<Client>,
    tasks: &mut Option<Work>,
    id: &str,
    cause: Option<&str>,
    args: &Value,
) -> Replied {
    let came = match Setting::asked(args) {
        Some((setting, _)) if setting.owner == SettingOwner::Cloud => reports_off(bus),
        Some((setting, value)) if setting.owner == SettingOwner::Voice => {
            let ask = VoiceSetRequest {
                line: cause.unwrap_or(id).to_owned(),
                name: setting.name.to_owned(),
                value,
            };
            let came = of_the_voice(bus, voice, id, &ask);
            if came.is_err() {
                *voice = None;
            }
            came
        }
        Some((setting, value)) if setting.owner == SettingOwner::Tasks => {
            let tasks = tasks.get_or_insert_with(|| Work::new(bus.clone()));
            tasks.goes_to(id, &value).map_err(io::Error::other)
        }
        _ => Err(io::Error::other("unknown_setting")),
    };
    match came {
        Ok(result) => Replied {
            result: Some(result),
            ends: Some(Went::Did),
            ..Replied::taken()
        },
        Err(error) => Replied {
            ends: Some(Went::Failed),
            ..Replied::failed(&error)
        },
    }
}

/// The reports stopped, once `pai-cloud` says so.
fn reports_off(bus: &Bus) -> io::Result<Value> {
    let off = |already: bool| {
        let mut result = json!({"name": pai_msgs::REPORTS, "value": "off"});
        if already {
            result["already"] = json!(true);
        }
        result
    };
    if stopped(bus) == Some(true) {
        return Ok(off(true));
    }
    let mut out = bus.publisher_declared(
        ReportsRequest::TOPIC,
        &ReportsRequest::declaration(),
        crate::BUS_NAME,
    )?;
    let sent = out.publish_json(pai_ipc::monotonic_us(), &ReportsRequest::default())?;
    if sent.delivered == 0 {
        return Err(io::ErrorKind::NotConnected.into());
    }
    let until = Instant::now() + STOPPED_WITHIN;
    while Instant::now() < until {
        if stopped(bus) == Some(true) {
            return Ok(off(false));
        }
        thread::sleep(LOOK_EVERY);
    }
    Err(io::ErrorKind::TimedOut.into())
}

/// Whether `pai-cloud` says now that it sends none. None when it says nothing.
fn stopped(bus: &Bus) -> Option<bool> {
    let state = bus.latest(ReportsState::TOPIC).ok()??;
    let state = (!state.expired).then(|| state.parse::<ReportsState>().ok())??;
    Some(!state.share)
}

/// A setting `pai-voice` keeps, and what it is then.
fn of_the_voice(
    bus: &Bus,
    voice: &mut Option<Client>,
    id: &str,
    ask: &VoiceSetRequest,
) -> io::Result<Value> {
    let client = crate::held(voice, || {
        pai_ipc::private_call::client(
            bus,
            VoiceSetRequest::SERVICE,
            VoiceSetRequest::STEM,
            crate::BUS_NAME,
            ConsentState::WRITERS,
        )
    })?;
    let kept: VoiceSetReply = serde_json::from_value(client.call(id, &json!(ask), KEPT_WITHIN)?)?;
    let mut result = json!({"name": ask.name, "value": kept.value});
    if !kept.changed {
        result["already"] = json!(true);
    }
    if let Some(note) = kept.note {
        result["note"] = json!(note);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Server;
    use std::path::PathBuf;

    fn a_bus(name: &str) -> (Bus, PathBuf) {
        let root = PathBuf::from(format!("/tmp/pset-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        (Bus::new(&root).unwrap(), root)
    }

    fn off(name: &str) -> Value {
        json!({"name": name, "value": "off"})
    }

    #[test]
    fn the_volume_alone_is_asked_of_pai_actions() {
        let here = |name: &str, args: Value| is_asked_here(name, &args);
        assert!(here("set_setting", off("usage_reports")));
        assert!(here("set_setting", off("watching_desk")));
        assert!(here(
            "set_setting",
            json!({"name": "language", "value": "Spanish"})
        ));
        assert!(!here(
            "set_setting",
            json!({"name": "volume", "value": "louder"})
        ));
        assert!(!here("volume_up", json!({})));
    }

    /// `pai-cloud`, played: the reports have stopped only once its own state says so.
    #[test]
    fn the_reports_have_stopped_once_the_cloud_says_so() {
        let (bus, root) = a_bus("reports");
        let mut state = bus
            .publisher_declared(ReportsState::TOPIC, &ReportsState::declaration(), "cloud")
            .unwrap();
        let mut says = move |share: bool| {
            let state_now = ReportsState {
                share,
                ..ReportsState::default()
            };
            state
                .publish_json(pai_ipc::monotonic_us(), &state_now)
                .unwrap();
        };
        let set = |bus: &Bus| {
            set(
                bus,
                &mut None,
                &mut None,
                "s-1",
                Some("l-1"),
                &off("usage_reports"),
            )
        };
        says(true);
        // Nobody takes the ask: not there, and never told as stopped.
        let gone = set(&bus);
        assert_eq!((gone.accepted, gone.why.as_str()), (false, "not_there"));
        assert_eq!(gone.ends, Some(Went::Failed));
        let mut asks = bus
            .subscribe_typed(ReportsRequest::TOPIC, "cloud", ReportsRequest::TYPE)
            .unwrap();
        let cloud = thread::spawn(move || {
            let ask = asks.recv(Duration::from_secs(5)).unwrap().expect("asked");
            assert!(!ask.parse::<ReportsRequest>().unwrap().share);
            says(false);
        });
        let went = set(&bus);
        cloud.join().unwrap();
        assert!(went.accepted);
        assert_eq!(went.ends, Some(Went::Did));
        assert_eq!(went.result, Some(off("usage_reports")));
        // Off already: said so, and nothing is asked.
        let again = set(&bus).result.unwrap();
        assert_eq!(
            again,
            json!({"name": "usage_reports", "value": "off", "already": true})
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `pai-voice`, played: the setting is what it kept, and one it could not keep is told so.
    #[test]
    fn the_watching_is_what_the_voice_kept() {
        let (bus, root) = a_bus("watching");
        let mut keeper = Server::bind_private_for_test(
            &bus,
            VoiceSetRequest::SERVICE,
            VoiceSetRequest::STEM,
            "voice",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let voice = thread::spawn(move || {
            for reply in [
                Ok(json!({"value": "off", "changed": true})),
                Err("not_kept".to_owned()),
            ] {
                let call = keeper.recv(Duration::from_secs(5)).unwrap().expect("asked");
                assert_eq!(
                    call.body,
                    json!({"line": "l-1", "name": "watching_desk", "value": "off"})
                );
                keeper.reply(call, reply).unwrap();
            }
        });
        let mut client = None;
        let mut set = |id: &str| {
            set(
                &bus,
                &mut client,
                &mut None,
                id,
                Some("l-1"),
                &off("watching_desk"),
            )
        };
        assert_eq!(set("s-1").result, Some(off("watching_desk")));
        let not = set("s-2");
        assert_eq!((not.accepted, not.why.as_str()), (false, "not_kept"));
        assert_eq!(not.ends, Some(Went::Failed));
        voice.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }
}
