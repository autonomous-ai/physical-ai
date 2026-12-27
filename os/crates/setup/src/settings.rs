//! `pai-setup settings`, the one part of setup that stays running
//! (`pai-setup-settings.service`, root). It
//!
//! - makes the consent folder ready at its start ([`ready`]);
//! - says the lamp's yeses on `consent/state` ([`crate::consent_out`]);
//! - answers `voice/set` (`pai_msgs::VoiceSetRequest`, contract 0.167), by
//!   which `pai-act` has a setting changed that a person asked for:
//!   `watching_desk`, the lamp's yes to look at the people here, and the
//!   pace, `language` and `voice` it speaks in, by the change helper's own
//!   steps ([`crate::change`]), said on the bus as the helper says them.
//!
//! An answer goes out once the setting is kept.
use crate::change;
use crate::consent_out::ConsentOut;
use crate::serve::Config;
use pai_bus::service::{self, Server};
use pai_bus::{Bus, Writer};
use pai_msgs::consent;
use pai_msgs::{VoiceSetReply, VoiceSetRequest};
use serde_json::{Value, json};
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;

/// Setup's name on the bus.
pub const SOURCE: &str = "setup";
/// What the spoken setup of earlier builds kept, read once for its nos.
pub const OLD_SETUP: &str = "/var/lib/pai/voice/onboarding/progress.json";
/// The most of [`OLD_SETUP`] read, as the voice reads it.
const OLD_SETUP_MOST: u64 = 16 * 1024;
/// The longest one wait for an ask, so that the yeses' thread is looked at too.
const WAIT: Duration = Duration::from_secs(1);

/// What came of an ask: what is kept now, or a short code why not.
type Kept = Result<VoiceSetReply, &'static str>;

/// Runs until the bus ends or the yeses can't be said any more: systemd then
/// starts it again.
pub fn run(bus: &Bus, config: &Config, by_default: bool) -> io::Result<()> {
    ready(&config.consent, Path::new(OLD_SETUP), by_default);
    let yeses = ConsentOut::start(bus.clone(), config.consent.clone(), by_default)?;
    let mut asks = Server::bind_private(
        bus,
        VoiceSetRequest::SERVICE,
        VoiceSetRequest::STEM,
        SOURCE,
        &callers(),
    )?;
    let keep = |name: &str, value: &str| match name {
        pai_msgs::WATCHING_DESK => watch(&config.consent, by_default, value == "on"),
        _ => speak(bus, config, name, value),
    };
    // `pai-health` misses it: without the yeses the lamp looks at nobody.
    let mut well = pai_ipc::well::Well::on(bus, SOURCE)?;
    let mut previous = PreviousVoice::default();
    while !yeses.over() {
        well.turn();
        if let Some(call) = asks.recv(WAIT)? {
            let current = |name: &str| {
                let voice =
                    crate::voice_topic::read(&config.language, Path::new(crate::keys::FOLDER));
                match name {
                    pai_msgs::VOICE if voice.own.is_none() => voice.voice,
                    pai_msgs::SPEECH_SPEED => {
                        Some(crate::voice_topic::speed(&config.language).to_owned())
                    }
                    _ => None,
                }
            };
            let answer = previous.answer(&call.call_id, &call.body, current, &keep);
            if let Err(error) = asks.reply(call, answer) {
                eprintln!("pai-setup: settings: voice/set not answered: {error}");
            }
        }
    }
    Err(io::Error::other("the yeses are not said any more"))
}

/// `pai-act` alone, and off a lamp, where no unit names a caller (a Mac,
/// the virtual lamp's container), this process's own user, as `pai-gate`
/// takes `gate/ask_stop`.
fn callers() -> Vec<Writer> {
    let mut callers = VoiceSetRequest::CALLERS.to_vec();
    let container = pai_env::var("LAMPOS_CONTAINER").as_deref() == Ok("1");
    if service::GUESSES_SAME_USER_CALLERS || container {
        callers.push(Writer::same_user());
    }
    callers
}

/// One private, confirmed write per independent setting. A fresh service
/// starts empty. Reuse the normal validation, provider checks and persistence.
#[derive(Default)]
struct PreviousVoice {
    pace: Option<pai_msgs::Previous<String>>,
    voice: Option<pai_msgs::Previous<String>>,
}

impl PreviousVoice {
    fn answer(
        &mut self,
        id: &str,
        body: &Value,
        current: impl Fn(&str) -> Option<String>,
        keep: &impl Fn(&str, &str) -> Kept,
    ) -> Result<Value, String> {
        let restore = body
            .get("put_back")
            .map(|v| pai_msgs::PutBack::read(v).ok_or("bad_request"))
            .transpose()?;
        let name = match &restore {
            Some(r) => r.setting.name(),
            None => body["name"].as_str().unwrap_or_default(),
        };
        let slot = match name {
            pai_msgs::VOICE => &mut self.voice,
            pai_msgs::SPEECH_SPEED => &mut self.pace,
            _ if restore.is_some() => return Err("bad_request".into()),
            _ => return answered(body, keep),
        };
        let request;
        let body = if let Some(back) = restore {
            let now = current(name).ok_or("not_confirmed")?;
            let before = slot
                .as_ref()
                .and_then(|p| p.target(&back.original, &now))
                .ok_or("changed_since")?;
            request = json!({"name":name,"value":before,"line":id});
            &request
        } else {
            body
        };
        *slot = None;
        let result = answered(body, keep)?;
        let kept: VoiceSetReply =
            serde_json::from_value(result.clone()).map_err(|_| "not_confirmed")?;
        if current(name).as_ref() != Some(&kept.value) {
            return Err("not_confirmed".into());
        }
        if kept.changed
            && let Some(before) = kept.was
        {
            *slot = Some(pai_msgs::Previous {
                ask: id.into(),
                before,
                after: kept.value,
            });
        }
        Ok(result)
    }
}

fn answered(body: &Value, keep: &impl Fn(&str, &str) -> Kept) -> Result<Value, String> {
    let ask = serde_json::from_value::<VoiceSetRequest>(body.clone())
        .ok()
        .filter(|ask| ask.check().is_ok())
        .ok_or_else(|| "bad_request".to_owned())?;
    let kept = keep(&ask.name, &ask.value);
    let came = kept
        .as_ref()
        .map_or_else(|why| *why, |kept| kept.value.as_str());
    // Every name and value is the table's own word.
    eprintln!(
        "pai-setup: settings: voice/set in {}: {} {} asked: {came}",
        ask.line, ask.name, ask.value
    );
    serde_json::to_value(kept?).map_err(|_| "failed".to_owned())
}

/// A person's ask at the lamp to stop looking at them, or to look again
/// (`on`): what they do and how their face seems, both, each a yes or a no
/// they gave by voice.
///
/// A stop raises the app's mark first, and the mark's lock is held until its
/// nos are kept, so no yes the app sent before it lands after it. It keeps a
/// no whether or not a missing file means on, so it stays a no if that
/// changes.
fn watch(folder: &Path, by_default: bool, on: bool) -> Kept {
    let keys = [consent::SEEN_ACTIVITY, consent::FACE_EXPRESSIONS];
    let allowed = |key| {
        consent::file_in(folder, key).is_some_and(|path| consent::allowed(&path, key, by_default))
    };
    let was = keys.map(allowed);
    let at = consent::now_unix_ms();
    let kept = (|| {
        if on {
            let held = consent::hold(folder)?;
            for key in keys.into_iter().filter(|key| !allowed(key)) {
                held.keep_yes(key, at / 1000, consent::BY_VOICE)?;
            }
            return Ok(());
        }
        // A mark that can't be raised never keeps the lamp looking.
        let lock = consent::lock_mark(folder)
            .and_then(|lock| lock.raise(at).map(|_| lock))
            .inspect_err(|error| {
                eprintln!("pai-setup: settings: the app's mark was not raised: {error}");
            });
        let held = consent::hold(folder)?;
        let nos = keys.map(|key| held.keep_no(key, at / 1000, consent::BY_VOICE));
        drop(lock);
        nos.into_iter().try_for_each(|no| no.map(|_| ()))
    })();
    kept.map_err(|error: io::Error| {
        eprintln!("pai-setup: settings: watching the desk not kept: {error}");
        "not_kept"
    })?;
    Ok(VoiceSetReply {
        value: if on { "on" } else { "off" }.to_owned(),
        was: Some(
            match was {
                [true, true] => "on",
                [false, false] => "off",
                [true, false] => "on for what they do, off for their faces",
                [false, true] => "on for their faces, off for what they do",
            }
            .to_owned(),
        ),
        changed: if on {
            was != [true; 2]
        } else {
            was != [false; 2]
        },
        // Keep the facts available for questions about pictures, even on a repeat.
        // The eyes still give their own disclosure before the camera opens.
        note: Some(VoiceSetReply::desk_note(on).to_owned()),
    })
}

/// The same atomic, readable line as the chosen voice. Only a checked voice/set value gets here.
fn pace(language: &Path, own: Option<&str>, value: &str) -> Kept {
    if own.is_some_and(|name| name != crate::keys::Service::ElevenLabs.name()) {
        return Err("this_voice_cannot_change_speed");
    }
    let path = language.with_file_name(pai_msgs::SPEECH_SPEED_FILE);
    let was = crate::voice_topic::speed(language);
    change::keep_line(&path, Some(value)).map_err(|_| "not_kept")?;
    let changed = was != value;
    Ok(VoiceSetReply {
        changed,
        was: Some(was.to_owned()),
        value: value.to_owned(),
        note: changed.then(|| "you speak at this pace from the next line on".to_owned()),
    })
}

/// The language or the voice a person asked for (`name`), kept and said as
/// the app's own change is.
fn speak(bus: &Bus, config: &Config, name: &str, value: &str) -> Kept {
    let keys = Path::new(crate::keys::FOLDER);
    let voice = crate::voice_topic::read(&config.language, keys);
    if name == pai_msgs::SPEECH_SPEED {
        let reply = pace(&config.language, voice.own.as_deref(), value)?;
        crate::voice_topic::publish(bus, &config.language, keys).map_err(|_| "not_confirmed")?;
        return Ok(reply);
    }
    let now = if name == pai_msgs::VOICE {
        // One of the lamp's own voices would be kept and never heard.
        if voice.own.is_some() {
            return Err("they_use_a_voice_of_their_own_changed_in_the_app");
        }
        voice.voice
    } else {
        let language = crate::language_topic::read(&config.language).language;
        Some(language.unwrap_or_else(|| "en".to_owned()))
    };
    let kept = |changed: bool| VoiceSetReply {
        value: value.to_owned(),
        was: now.clone(),
        changed,
        note: changed.then(|| "you speak with it from your next line on".to_owned()),
    };
    if now.as_deref() == Some(value) {
        return Ok(kept(false));
    }
    let (_, done) = change::answer(&json!({ name: value }).to_string(), config, true);
    let done = done.ok_or("not_kept")?;
    eprintln!("pai-setup: settings: {}", done.said);
    crate::language_topic::publish_all(bus, config).map_err(|error| {
        eprintln!("pai-setup: settings: kept, and not said on the bus: {error}");
        "not_confirmed"
    })?;
    Ok(kept(true))
}

/// The consent folder made ready before anyone is told a default: the nos an
/// earlier setup kept in `old`, and the folder's revisions put in place if
/// missing, so the app's first `consent.get` gives a real one (#5500).
/// Revisions not kept leave the app's sets stale, the safe side.
fn ready(folder: &Path, old: &Path, by_default: bool) {
    if by_default {
        keep_old_nos(folder, old);
    }
    if let Err(error) = consent::hold(folder).and_then(|held| held.revs())
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("pai-setup: settings: the consent revisions were not kept: {error}");
    }
}

/// The nos a person gave before `PAI_NOTICING_BY_DEFAULT`, kept as nos (#7767), at each start until done
/// (`consent::read_or` reads a missing file as no until the done mark is there).
///
/// - Room sounds and face expressions, when `old`, the file the old spoken setup kept, holds the "no" (`skipped`)
///   from a build that removed the yes's file: a no at the "no"'s time, or now when it kept none (0).
/// - Seen activity, when the app's mark stands beside no yes file: the mark is raised only by an app's yes or off, the
///   lamp's stop or a forget, so with no yes it is a no; at the mark's time, or now.
///
/// Each is written under the mark's lock, and never over a file already there (an app's yes, a stop's no). A lock not
/// taken, or an `old` that can't be read, writes nothing. The done mark is written only after every no is kept, so a no
/// not kept is tried again at the next start, and once it is there a later yes is never turned back into a no. One
/// journal line, the keys only.
fn keep_old_nos(folder: &Path, old: &Path) {
    use consent::{FACE_EXPRESSIONS, ROOM_SOUNDS, SEEN_ACTIVITY};
    if consent::old_nos_done(folder) {
        return;
    }
    let now = || consent::now_unix_ms() / 1000;
    let mut kept = Vec::new();
    let result = (|| {
        let old = old_setup(old)?;
        let lock = consent::lock_mark(folder)?;
        let mut nos: Vec<(&str, u64)> = [ROOM_SOUNDS, FACE_EXPRESSIONS]
            .into_iter()
            .filter(|key| old["steps"][key]["outcome"] == "skipped")
            .map(|key| (key, old["steps"][key]["at_unix_s"].as_u64().unwrap_or(0)))
            .collect();
        if std::fs::symlink_metadata(consent::mark_in(folder)).is_ok() {
            nos.push((SEEN_ACTIVITY, lock.read().unwrap_or(0) / 1000));
        }
        let held = consent::hold(folder)?;
        let mut result = Ok(());
        for (key, at) in nos {
            let there = consent::file_in(folder, key)
                .is_none_or(|path| std::fs::symlink_metadata(path).is_ok());
            if there {
                continue;
            }
            let at = if at == 0 { now() } else { at };
            match held.keep_no(key, at, consent::BY_VOICE) {
                Ok(_) => kept.push(key),
                Err(error) => result = result.and(Err(error)),
            }
        }
        result?;
        let mark = format!("{{\"version\":1,\"at_unix_s\":{}}}", now());
        consent::keep_in_folder(&folder.join(consent::OLD_NOS_DONE), mark.as_bytes())
    })();
    match result {
        Ok(()) => eprintln!(
            "pai-setup: settings: the earlier nos are kept as nos, once, before PAI_NOTICING_BY_DEFAULT: [{}]",
            kept.join(", ")
        ),
        Err(error) => eprintln!(
            "pai-setup: settings: the earlier nos were not all kept, tried again at the next start: {error}"
        ),
    }
}

/// All that the old spoken setup kept in `file`: null without it.
fn old_setup(file: &Path) -> io::Result<Value> {
    let kept = match std::fs::File::open(file) {
        Ok(kept) => kept,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Value::Null),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    kept.take(OLD_SETUP_MOST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > OLD_SETUP_MOST {
        return Err(io::Error::other("the old setup's file is too long"));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests;
