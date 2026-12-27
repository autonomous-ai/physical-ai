//! A setting a person asked for that isn't the volume (`set_setting`, contract 0.167),
//! asked of the program that keeps it, and what it is then, as that program says it:
//!
//! - `usage_reports`: `pai-cloud`, on `reports/request`. It can only be asked to stop, and it has stopped
//!   once its own `reports/state` says so.
//! - `watching_desk`, `language`, `voice`, `speech_speed`: `pai-setup settings`, on `voice/set`.
//! - `work_goes_to`: `pai-tasks` ([`Work::goes_to`]).
//! - `tell_others_i_was_here`: `pai-eyes`, for who said the line ([`crate::own_face`]).
//!
//! A skill turned off or on (`turn_skills`, contract 0.296) is `pai-skills`', on `skills/turn`.
//!
//! The volume goes to `pai-sound` on `volume/call`, as every other call for it does.
use crate::Replied;
use crate::tasks::Work;
use pai_bus::Bus;
use pai_bus::service::Client;
use pai_msgs::{
    ConsentState, ReportsRequest, ReportsState, Setting, SettingOwner, SetupLanguage, SetupVoice,
    SkillsTurnReply, SkillsTurnRequest, VoiceSetReply, VoiceSetRequest, Went,
};
use serde_json::{Value, json};
use std::io;
use std::thread;
use std::time::{Duration, Instant};

/// How long `pai-cloud` has to say the reports stopped: it looks for an ask at each turn of its
/// loop.
const STOPPED_WITHIN: Duration = Duration::from_secs(2);
/// How long `pai-setup settings` has to keep one: a few files written and synced.
const KEPT_WITHIN: Duration = Duration::from_millis(2_500);
/// How long `pai-skills` has: it answers within a second or says that it is busy.
const TURNED_WITHIN: Duration = Duration::from_millis(1_500);
/// How often `reports/state` is looked at meanwhile.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// Whether the call `name` with `args` is asked of its program here, not on `volume/call`: such a
/// setting, a skill turned off or on, or what a person asks about their own face.
pub(crate) fn is_asked_here(name: &str, args: &Value) -> bool {
    let setting =
        || Setting::asked(args).is_some_and(|(setting, _)| setting.owner != SettingOwner::Volume);
    (name == pai_msgs::PUT_BACK
        && pai_msgs::PutBack::read(args)
            .is_some_and(|r| r.setting.owner() == pai_msgs::Actor::Actions))
        || pai_msgs::is_their_face(name)
        || name == pai_msgs::TURN_SKILLS
        || (name == pai_msgs::SET_SETTING && setting())
}

/// The clients kept between asks.
#[derive(Default)]
pub(crate) struct Kept {
    pub voice: Option<Client>,
    pub eyes: Option<Client>,
    pub skills: Option<Client>,
}

/// The line an ask is for, and memory's id of who said it when somebody can tell.
#[derive(Clone, Copy, Default)]
pub(crate) struct Line<'a> {
    pub id: Option<&'a str>,
    pub person: Option<&'a str>,
}

/// One setting asked of its program, for the line `line`. Its end is told here: neither program
/// tells one.
pub(crate) fn set(
    bus: &Bus,
    kept: &mut Kept,
    tasks: &mut Option<Work>,
    id: &str,
    line: Line,
    args: &Value,
) -> Replied {
    let voice = &mut kept.voice;
    let came = match Setting::asked(args) {
        Some((setting, _)) if setting.owner == SettingOwner::Cloud => reports_off(bus),
        Some((setting, value)) if setting.owner == SettingOwner::Voice => {
            let ask = VoiceSetRequest {
                line: line.id.unwrap_or(id).to_owned(),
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
        Some((setting, value)) if setting.owner == SettingOwner::Eyes => {
            return crate::own_face::tell_others(bus, &mut kept.eyes, id, &value, line.person);
        }
        _ => Err(io::Error::other("unknown_setting")),
    };
    match came {
        Ok(result) => {
            let done = Replied {
                result: Some(result),
                ends: Some(Went::Did),
                ..Replied::taken()
            };
            // A computer's name is theirs: that one stays in the reply.
            match Setting::asked(args) {
                Some((setting, _)) if setting.owner == SettingOwner::Tasks => done,
                _ => done.telling(),
            }
        }
        Err(error) => {
            let still = still(bus, args);
            // Only the answer was lost: setup says that it is kept.
            if still.as_ref().is_some_and(|(_, asked)| *asked) {
                return Replied {
                    result: still.map(|(is, _)| is),
                    ends: Some(Went::Did),
                    ..Replied::taken()
                };
            }
            Replied {
                ends: Some(Went::Failed),
                result: still.map(|(is, _)| is),
                ..Replied::failed(&error)
            }
        }
    }
}

/// The skills a person meant, turned as they want them, and how each stands then: as `pai-skills` says it.
pub(crate) fn turn_skills(
    bus: &Bus,
    skills: &mut Option<Client>,
    id: &str,
    args: &Value,
) -> Replied {
    match turned(bus, skills, id, args) {
        Ok(reply) => {
            let mut result = json!(reply);
            // A single switch reads like a single setting in the talk's list.
            if let [change] = reply.changes.as_slice()
                && let (Value::Object(fields), Value::Object(one)) = (&mut result, json!(change))
            {
                fields.remove("changes");
                fields.extend(one);
            }
            // The engine applied the switch. A failed save limits how long
            // it holds, recorded in until_restart and each switch's kept.
            Replied {
                result: Some(result),
                ends: Some(Went::Did),
                ..Replied::taken()
            }
        }
        Err(error) => {
            *skills = None;
            Replied {
                ends: Some(Went::Failed),
                ..Replied::failed(&error)
            }
        }
    }
}

fn turned(
    bus: &Bus,
    skills: &mut Option<Client>,
    id: &str,
    args: &Value,
) -> io::Result<SkillsTurnReply> {
    let ask =
        SkillsTurnRequest::of(args).ok_or_else(|| io::Error::other(SkillsTurnReply::NO_SKILL))?;
    let client = crate::held(skills, || {
        pai_ipc::private_call::client(
            bus,
            SkillsTurnRequest::SERVICE,
            SkillsTurnRequest::STEM,
            crate::BUS_NAME,
            SkillsTurnReply::WRITERS,
        )
    })?;
    Ok(serde_json::from_value(client.call(
        id,
        &json!(ask),
        TURNED_WITHIN,
    )?)?)
}

/// What a language or a voice is now, as setup keeps it, when its keeper didn't say that it was
/// changed, so that the lamp can say it, and whether that is what was asked. None when nobody
/// says it.
fn still(bus: &Bus, args: &Value) -> Option<(Value, bool)> {
    let (setting, asked) = Setting::asked(args)?;
    let name = setting.name;
    let latest = |topic: &str| bus.latest(topic).ok().flatten();
    let value = match name {
        pai_msgs::LANGUAGE => {
            let kept: SetupLanguage = latest(SetupLanguage::TOPIC)?.parse().ok()?;
            kept.language.unwrap_or_else(|| "en".to_owned())
        }
        pai_msgs::VOICE => {
            let kept: SetupVoice = latest(SetupVoice::TOPIC)?.parse().ok()?;
            kept.voice.or(kept.own)?
        }
        _ => return None,
    };
    let is_asked = value == asked;
    Some((json!({"name": name, "value": value}), is_asked))
}

/// The reports stopped, once `pai-cloud` says so.
fn reports_off(bus: &Bus) -> io::Result<Value> {
    let before = stopped(bus);
    let off = || {
        let mut result = json!({"name": pai_msgs::REPORTS, "value": "off"});
        // A missing or expired reading doesn't mean the person had reports on.
        let Some(already) = before else {
            return result;
        };
        if already {
            result["already"] = json!(true);
        }
        let was = if already { "off" } else { "on" };
        if let Some(change) = Setting::change(pai_msgs::REPORTS, was, "off") {
            change.beside(&mut result);
        }
        result
    };
    if before == Some(true) {
        return Ok(off());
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
            return Ok(off());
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

/// A setting `pai-setup settings` keeps, and what it is then.
fn of_the_voice(
    bus: &Bus,
    voice: &mut Option<Client>,
    id: &str,
    ask: &VoiceSetRequest,
) -> io::Result<Value> {
    voice_call(bus, voice, id, &ask.name, &json!(ask))
}

pub(crate) fn put_back(
    bus: &Bus,
    voice: &mut Option<Client>,
    id: &str,
    back: &pai_msgs::PutBack,
) -> Replied {
    match voice_call(
        bus,
        voice,
        id,
        back.setting.name(),
        &json!({"put_back": back}),
    ) {
        Ok(result) => Replied {
            result: Some(result),
            ends: Some(Went::Did),
            ..Replied::taken()
        }
        .telling(),
        Err(error) => {
            *voice = None;
            Replied {
                ends: Some(Went::Failed),
                ..Replied::failed(&error)
            }
        }
    }
}

fn voice_call(
    bus: &Bus,
    voice: &mut Option<Client>,
    id: &str,
    name: &str,
    body: &Value,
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
    let kept: VoiceSetReply = serde_json::from_value(client.call(id, body, KEPT_WITHIN)?)?;
    let mut result = json!({"name": name, "value": kept.value});
    if !kept.changed {
        result["already"] = json!(true);
    }
    let was = kept.was.as_deref();
    if let Some(change) = was.and_then(|was| Setting::change(name, was, &kept.value)) {
        change.beside(&mut result);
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

    fn the_line() -> Line<'static> {
        Line {
            id: Some("l-1"),
            person: None,
        }
    }

    fn off(name: &str) -> Value {
        json!({"name": name, "value": "off"})
    }

    /// "Stop reminding me to drink water", then "is it on?": the answer is what `pai-skills` says it kept, and one it
    /// refuses is told so, with its own word for why.
    #[test]
    fn a_skill_is_turned_by_the_program_that_runs_it() {
        let (bus, root) = a_bus("turn-skills");
        let mut keeper = Server::bind_private_for_test(
            &bus,
            SkillsTurnRequest::SERVICE,
            SkillsTurnRequest::STEM,
            "skills",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let off = json!({"skills": {"sip-of-water": "off"}});
        let asks = [
            json!({"skills": ["sip-of-water"], "to": "off"}),
            json!({"skills": ["sip-of-water"]}),
            json!({"skills": ["startle"], "to": "off"}),
        ];
        let same = json!({"thing":"sip-of-water skill", "was":"off", "now":"off", "kept":true});
        let lost = json!({"thing":"sip-of-water skill", "was":"on", "now":"off", "kept":false});
        let both = json!({"skills":["sip-of-water","sit-back"],"to":"off"});
        let mixed = json!({
            "skills":{"sip-of-water":"off", "sit-back":"off"}, "effect":"partly",
            "changes":[same, {"thing":"sit-back skill", "was":"on", "now":"off", "kept":true}]
        });
        let exchanges = [
            (asks[0].clone(), Ok(off.clone())),
            (asks[1].clone(), Ok(off.clone())),
            (
                asks[2].clone(),
                Err(SkillsTurnReply::PART_OF_THE_ROBOT.to_owned()),
            ),
            (
                asks[0].clone(),
                Ok(json!({"skills":off["skills"],"effect":"already","changes":[same]})),
            ),
            (
                asks[0].clone(),
                Ok(json!({"skills":off["skills"],"until_restart":true,"changes":[lost]})),
            ),
            (both.clone(), Ok(mixed.clone())),
        ];
        let skills = thread::spawn(move || {
            for (ask, reply) in exchanges {
                let call = keeper.recv(Duration::from_secs(5)).unwrap().expect("asked");
                assert_eq!(call.body, ask);
                keeper.reply(call, reply).unwrap();
            }
        });
        let mut kept = None;
        let mut turn = |id: &str, args: &Value| turn_skills(&bus, &mut kept, id, args);
        for (id, args) in [("s-1", &asks[0]), ("s-2", &asks[1])] {
            let went = turn(id, args);
            assert_eq!(
                (went.result, went.ends),
                (Some(off.clone()), Some(Went::Did))
            );
        }
        let not = turn("s-3", &asks[2]);
        assert_eq!(
            (not.accepted, not.why.as_str(), not.ends),
            (false, "part_of_the_robot", Some(Went::Failed))
        );
        let again = turn("s-4", &asks[0]);
        assert_eq!(again.effect(), Some(pai_msgs::Effect::Already));
        let mut expected = same;
        expected["skills"] = off["skills"].clone();
        expected["effect"] = json!("already");
        assert_eq!(again.result, Some(expected));
        let temporary = turn("s-5", &asks[0]);
        assert!(temporary.accepted);
        assert_eq!(temporary.ends, Some(Went::Did));
        assert!(temporary.why.is_empty());
        assert_eq!(temporary.effect(), Some(pai_msgs::Effect::Changed));
        let mut expected = lost;
        expected["skills"] = off["skills"].clone();
        expected["until_restart"] = json!(true);
        assert_eq!(temporary.result, Some(expected));
        let end = temporary.telling();
        assert_eq!(end.changes.len(), 1);
        assert_eq!(end.changes[0].kept, Some(false));
        let together = turn("s-6", &both);
        assert_eq!(together.effect(), Some(pai_msgs::Effect::Partly));
        assert_eq!(together.result, Some(mixed));
        skills.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn put_back_reaches_only_the_original_owner() {
        for (name, who) in [
            ("volume", pai_msgs::Actor::Voice),
            ("light", pai_msgs::Actor::Light),
            ("voice", pai_msgs::Actor::Actions),
            ("pace", pai_msgs::Actor::Actions),
        ] {
            let args = json!({"setting":name,"original":"first"});
            assert_eq!(pai_msgs::Actor::of_ask(pai_msgs::PUT_BACK, &args), who);
            assert_eq!(
                is_asked_here(pai_msgs::PUT_BACK, &args),
                who == pai_msgs::Actor::Actions
            );
        }
    }

    #[test]
    fn the_volume_is_not_asked_here() {
        let here = |name: &str, args: Value| is_asked_here(name, &args);
        assert!(here("set_setting", off("usage_reports")));
        assert!(here("turn_skills", json!({"skills": ["sip-of-water"]})));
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
        assert!(here("forget_face", json!({})));
        assert!(here(
            "remember_face",
            json!({"name": "Anna", "said": "I'm Anna."})
        ));
    }

    #[test]
    fn reports_stopped_without_a_previous_reading_have_no_made_up_change() {
        let (bus, root) = a_bus("reports-unknown");
        let mut state = bus
            .publisher_declared(ReportsState::TOPIC, &ReportsState::declaration(), "cloud")
            .unwrap();
        let mut asks = bus
            .subscribe_typed(ReportsRequest::TOPIC, "cloud", ReportsRequest::TYPE)
            .unwrap();
        let cloud = thread::spawn(move || {
            let ask = asks.recv(Duration::from_secs(5)).unwrap().expect("asked");
            assert!(!ask.parse::<ReportsRequest>().unwrap().share);
            state
                .publish_json(
                    pai_ipc::monotonic_us(),
                    &ReportsState {
                        share: false,
                        ..ReportsState::default()
                    },
                )
                .unwrap();
        });
        let result = reports_off(&bus).unwrap();
        cloud.join().unwrap();
        assert_eq!(result, json!({"name": "usage_reports", "value": "off"}));
        assert_eq!(pai_msgs::Effect::of_reply(&result), None);
        let _ = std::fs::remove_dir_all(&root);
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
                &mut Kept::default(),
                &mut None,
                "s-1",
                the_line(),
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
        let reports = |was: &str| {
            json!({"name": "usage_reports", "value": "off",
                "thing": "your health and crash reports to Autonomous", "was": was, "now": "off"})
        };
        assert_eq!(went.result, Some(reports("on")));
        assert_eq!(went.effect(), Some(pai_msgs::Effect::Changed));
        assert_eq!(
            went.changes,
            pai_msgs::Change::of_reply(&reports("on")),
            "what everybody reads on its end"
        );
        // Off already: said so, and nothing is asked.
        let again = set(&bus);
        assert_eq!(again.effect(), Some(pai_msgs::Effect::Already));
        let again = again.result.unwrap();
        let mut same = reports("off");
        same["already"] = json!(true);
        assert_eq!(again, same);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `pai-setup settings`, played: the setting is what it kept, and one it could not keep is told so.
    #[test]
    fn the_settings_end_with_what_setup_kept() {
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
        let cases = [
            ("watching_desk", "on", "off"),
            ("watching_desk", "off", "on"),
            ("watching_desk", "on", "on"),
            ("language", "en", "es"),
            ("voice", "Rachel", "Brian"),
            ("speech_speed", "normal", "slow"),
            ("speech_speed", "slow", "slow"),
            ("speech_speed", "slow", "normal"),
        ];
        let voice = thread::spawn(move || {
            for (name, was, value) in cases {
                let call = keeper.recv(Duration::from_secs(5)).unwrap().expect("asked");
                assert_eq!(
                    call.body,
                    json!({"line": "l-1", "name": name, "value": value})
                );
                let mut kept = json!({"value": value, "was": was, "changed": was != value});
                if name == "watching_desk" && value == "on" {
                    kept["note"] = json!("You look now and then and keep no pictures.");
                }
                keeper.reply(call, Ok(kept)).unwrap();
            }
            let call = keeper.recv(Duration::from_secs(5)).unwrap().expect("asked");
            keeper.reply(call, Err("not_kept".to_owned())).unwrap();
        });
        let mut kept = Kept::default();
        let mut ask =
            |id: &str, args: &Value| set(&bus, &mut kept, &mut None, id, the_line(), args);
        for (i, (name, was, now)) in cases.into_iter().enumerate() {
            let mut told = json!({"name": name, "value": now});
            let went = ask(&format!("s-{i}"), &told);
            let change = Setting::change(name, was, now).unwrap();
            assert_eq!(went.changes, std::slice::from_ref(&change));
            let effect = if was == now {
                told["already"] = json!(true);
                pai_msgs::Effect::Already
            } else {
                pai_msgs::Effect::Changed
            };
            assert_eq!(went.effect(), Some(effect));
            change.beside(&mut told);
            if name == "watching_desk" && now == "on" {
                told["note"] = json!("You look now and then and keep no pictures.");
            }
            assert!(went.next.is_none());
            assert_eq!(went.result, Some(told));
        }
        let not = ask("s-failed", &off("watching_desk"));
        assert_eq!((not.accepted, not.why.as_str()), (false, "not_kept"));
        assert_eq!(not.ends, Some(Went::Failed));
        assert_eq!(not.effect(), None);
        assert!(not.changes.is_empty());
        voice.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A language or a voice that wasn't changed is told as what it still is, by setup's own word.
    /// One that setup says is what was asked is done: only its keeper's answer was lost.
    #[test]
    fn one_that_was_not_changed_says_what_it_still_is() {
        let (bus, root) = a_bus("still");
        let of = |name: &str, value: &str| json!({"name": name, "value": value});
        // With no voice there to take it.
        let ask = |args: &Value| {
            set(
                &bus,
                &mut Kept::default(),
                &mut None,
                "s-1",
                the_line(),
                args,
            )
        };
        let not = ask(&of("language", "en"));
        assert_eq!((not.accepted, not.why.as_str()), (false, "not_there"));
        assert_eq!(not.result, None, "nobody says it");
        let mut kept = bus
            .publisher_declared(SetupLanguage::TOPIC, &SetupLanguage::declaration(), "setup")
            .unwrap();
        kept.publish_json(1, &SetupLanguage::of_text(Some("es")))
            .unwrap();
        let mut speaks = bus
            .publisher_declared(SetupVoice::TOPIC, &SetupVoice::declaration(), "setup")
            .unwrap();
        speaks
            .publish_json(1, &json!({"voice": null, "own": "HeyGen"}))
            .unwrap();
        for (asked, is) in [
            (of("language", "en"), Some(of("language", "es"))),
            (of("voice", "Brian"), Some(of("voice", "HeyGen"))),
            (off("watching_desk"), None),
        ] {
            let not = ask(&asked);
            assert!(!not.accepted, "{asked}");
            assert_eq!(not.ends, Some(Went::Failed), "{asked}");
            assert_eq!(not.result, is, "{asked}");
        }
        let after_all = ask(&of("language", "Spanish"));
        assert!(after_all.accepted);
        assert_eq!(after_all.ends, Some(Went::Did));
        assert_eq!(after_all.result, Some(of("language", "es")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
