//! The language or the voice a person asks for, by `voice/set` from `pai-act`
//! ([`crate::settings_asked`], contract 0.167): "speak Spanish from now on",
//! "use Brian's voice". What the person's words mean is the mind's and
//! `pai-act`'s; this only has the setting kept.
//!
//! The change goes to the same root helper the app's does, `pai-setup
//! change` on [`SOCKET`], as the app's own line, `{"language": code}` or
//! `{"voice": name}`, and the helper checks it again, writes it with setup's
//! own writers and restarts the voice once it rests. The voice reads the
//! language at start and says its changed line in the new language, as after
//! the app's change.
//!
//! Each change restarts the voice. The helper doesn't let such a restart
//! count towards `pai-voice.service`'s start limit, which is for a voice
//! that fails, so a person may change it as often as they like.
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// Root's change helper (`deploy/product/pai-setup-change.socket`).
const SOCKET: &str = "/run/pai-setup-change/change.sock";
/// How long [`set`] waits on the helper: whoever asked is waiting to answer a
/// person. One that takes longer (an update holds its lock) is told as not
/// confirmed, never as not done.
const SET_WITHIN: Duration = Duration::from_secs(2);

/// The language or the voice a person asked for by `voice/set`
/// ([`crate::settings_asked`]), sent to the helper:
/// what it is now, or a short code why not.
pub fn set(name: &str, value: &str) -> Result<pai_msgs::VoiceSetReply, &'static str> {
    let now = if name == pai_msgs::VOICE {
        crate::chosen_voice::voice(|key| pai_env::var_os(key)).unwrap_or_else(|| {
            crate::language::from_environment()
                .map_or(pai_msgs::chosen_voice::ELEVENLABS_VOICES[0].0, |language| {
                    language.voice()
                })
                .to_owned()
        })
    } else {
        crate::language::from_environment()
            .map_or("en", crate::language::Language::code)
            .to_owned()
    };
    set_with(
        name,
        value,
        name == pai_msgs::VOICE && own_voice(),
        &now,
        |line| crate::tools::reached(Path::new(SOCKET), line, SET_WITHIN),
    )
}

/// Whether the lamp speaks in a voice of the person's own, from a service of theirs, as setup says
/// it (`setup/voice`): one of the lamp's own voices would be kept and never heard.
fn own_voice() -> bool {
    pai_bus::Bus::from_environment()
        .and_then(|bus| bus.latest(pai_msgs::SetupVoice::TOPIC))
        .ok()
        .flatten()
        .and_then(|kept| kept.parse::<pai_msgs::SetupVoice>().ok())
        .is_some_and(|kept| kept.own.is_some())
}

/// [`set`] with whether a voice asked for would never be heard ([`own_voice`]), what it is `now`
/// and the helper's exchange given.
fn set_with(
    name: &str,
    value: &str,
    own: bool,
    now: &str,
    ask: impl FnOnce(&Value) -> Option<Option<Value>>,
) -> Result<pai_msgs::VoiceSetReply, &'static str> {
    let kept = |changed: bool| pai_msgs::VoiceSetReply {
        value: value.to_owned(),
        changed,
        note: changed.then(|| {
            "you begin with it in a few seconds, once you have finished speaking".to_owned()
        }),
    };
    if own {
        return Err("they_use_a_voice_of_their_own_changed_in_the_app");
    }
    if now == value {
        return Ok(kept(false));
    }
    match Helper::of(ask(&json!({ name: value })).as_ref()) {
        Helper::Done => Ok(kept(true)),
        Helper::Refused => Err("not_kept"),
        Helper::NoAnswer | Helper::AnsweredOddly => Err("not_confirmed"),
        Helper::NotReached => Err("not_there"),
    }
}

/// What became of the helper's exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Helper {
    Done,
    Refused,
    AnsweredOddly,
    NoAnswer,
    NotReached,
}

impl Helper {
    /// From [`crate::tools::reached`]'s outcome.
    fn of(reply: Option<&Option<Value>>) -> Self {
        match reply {
            None => Self::NotReached,
            Some(None) => Self::NoAnswer,
            Some(Some(reply)) if reply.get("done").is_some() => Self::Done,
            Some(Some(reply)) if reply.get("refused").is_some() => Self::Refused,
            Some(Some(_)) => Self::AnsweredOddly,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asked by `voice/set`: the helper gets the app's own line, and only its own word that it is
    /// kept is told as a change.
    #[test]
    fn a_setting_asked_for_is_what_the_helper_kept() {
        let set = |value: &str, reply: Option<Option<Value>>| {
            let mut asked = None;
            let came = set_with("language", value, false, "en", |line| {
                asked = Some(line.clone());
                reply
            });
            (came.map(|kept| (kept.value, kept.changed)), asked)
        };
        let done = || Some(Some(json!({"done": {"language": "es"}})));
        let line = Some(json!({"language": "es"}));
        // With a voice of their own it would never be heard: not kept, and not told as done.
        assert_eq!(
            set_with("voice", "Brian", true, "Brian", |_| panic!()).unwrap_err(),
            "they_use_a_voice_of_their_own_changed_in_the_app"
        );
        assert_eq!(
            set("es", done()),
            (Ok(("es".to_owned(), true)), line.clone())
        );
        // So already: nothing is sent.
        assert_eq!(set("en", done()), (Ok(("en".to_owned(), false)), None));
        for (reply, why) in [
            (Some(Some(json!({"refused": "no"}))), "not_kept"),
            // Sent, and its answer not read or not one it gives: it may have been written.
            (Some(None), "not_confirmed"),
            (Some(Some(json!({"other": 1}))), "not_confirmed"),
            (None, "not_there"),
        ] {
            assert_eq!(set("es", reply), (Err(why), line.clone()));
        }
    }

    /// The table a model is offered names languages this voice speaks.
    #[test]
    fn the_settings_table_has_the_languages_the_voice_speaks() {
        for (code, _) in pai_msgs::LANGUAGES {
            let spoken = crate::language::Language::parse(code).unwrap();
            assert_eq!(spoken.is_none(), code == "en", "{code}");
        }
    }
}
