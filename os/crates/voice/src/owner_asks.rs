//! The owner's language and typed name, asked of the voice on the bus
//! (#10709: no skill data in a file another program reads), as the eyes
//! answer who is known on `eyes/who`. Two private services, each taken from
//! `pai-skills.service` as `pai` alone, by the unit and uid the kernel names
//! for the call ([`CALLERS`]):
//!
//! - [`LANGUAGE_SERVICE`] answers `{"language":CODE}`: the language this
//!   voice speaks ([`crate::language::at_start`]; English is `en`). A change
//!   restarts the voice, so the answer is always the one in force.
//! - [`OWNER_NAME_SERVICE`] answers `{"name":NAME,"pad":"  …"}` or
//!   `{"name":null,"pad":"  …"}`: the name the owner typed at setup, read
//!   again at each ask from the file `PAI_PERSON_NAME` names
//!   ([`crate::person::read`], quietly: the journal's "the person's name is
//!   used" stays the hello's). A person's name, so never a topic, and never
//!   in the journal. The answer is padded to [`OWNER_NAME_BYTES`] whatever
//!   the name, so the call's content-free receipt
//!   (`voice/owner_name/done`, its `reply_bytes`) never tells the name's
//!   length.
//!
//! Served with `PAI_BUS=on` (the product's), on threads of their own for as
//! long as the voice runs. Without the bus, an asker has no answer: English,
//! and no owner's name.
use crate::language::Language;
use pai_bus::service::{Server, Writer};
use serde_json::{Value, json};
use std::{io, time::Duration};

/// The voice's language on the bus.
pub const LANGUAGE_SERVICE: &str = "voice/language";
/// [`LANGUAGE_SERVICE`]'s type stem: `pai_msgs/VoiceLanguageRequest` and
/// `...Reply`.
pub const LANGUAGE_TYPE: &str = "pai_msgs/VoiceLanguage";
/// The owner's typed name on the bus.
pub const OWNER_NAME_SERVICE: &str = "voice/owner_name";
/// [`OWNER_NAME_SERVICE`]'s type stem: `pai_msgs/VoiceOwnerNameRequest`
/// and `...Reply`.
pub const OWNER_NAME_TYPE: &str = "pai_msgs/VoiceOwnerName";
/// Who may ask either: pai-skills alone (a turn-off's spoken yes, and a
/// made skill's read to its owner).
pub const CALLERS: &[Writer] = &[Writer::new("pai-skills.service", "pai")];
/// The one server an asker takes either answer from: this voice.
pub const SERVER: &[Writer] = &[Writer::new("pai-voice.service", "root")];

/// [`LANGUAGE_SERVICE`]'s answer for `language` (none is English).
pub fn language_answer(language: Option<Language>) -> Value {
    json!({ "language": language.map_or("en", Language::code) })
}

/// The size of every [`OWNER_NAME_SERVICE`] answer, as sent: past the
/// longest name the voice takes (`person::MOST_CHARS`, 64 characters of up
/// to 4 bytes) with each byte escaped.
pub const OWNER_NAME_BYTES: usize = 600;

/// [`OWNER_NAME_SERVICE`]'s answer for `name`, padded to
/// [`OWNER_NAME_BYTES`].
pub fn owner_name_answer(name: Option<String>) -> Value {
    // `,"pad":""` is 9 bytes beside the bare answer.
    let bare = json!({ "name": name }).to_string().len() + 9;
    json!({ "name": name, "pad": " ".repeat(OWNER_NAME_BYTES.saturating_sub(bare)) })
}

/// The owner's typed name, read quietly from the file `PAI_PERSON_NAME`
/// names: unset, relative, missing or unfit is none.
fn owner_name_now() -> Option<String> {
    let path = std::path::PathBuf::from(pai_env::var_os(crate::person::ENVIRONMENT)?);
    path.is_absolute()
        .then(|| crate::person::read(&path).ok().flatten())
        .flatten()
}

/// With `PAI_BUS=on`, both services served on the lamp's bus. A failure is
/// said once; the voice goes on.
pub fn start_from_environment() {
    if pai_env::var(crate::bus_out::ENVIRONMENT).as_deref() != Ok("on") {
        return;
    }
    let started = pai_bus::Bus::from_environment().and_then(|bus| {
        let bind = |name, type_name| {
            Server::bind_private(&bus, name, type_name, crate::bus_out::SOURCE, CALLERS)
        };
        serve(bind(LANGUAGE_SERVICE, LANGUAGE_TYPE)?, || {
            language_answer(crate::language::at_start())
        })?;
        serve(bind(OWNER_NAME_SERVICE, OWNER_NAME_TYPE)?, || {
            owner_name_answer(owner_name_now())
        })
    });
    if let Err(error) = started {
        eprintln!(
            "pai-voice: {LANGUAGE_SERVICE} and {OWNER_NAME_SERVICE} not served: {error}; \
             pai-skills takes English and no owner's name"
        );
    }
}

/// `server`'s asks each answered `answer()`, on a thread of its own, for as
/// long as the process runs.
pub fn serve(mut server: Server, answer: impl Fn() -> Value + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new()
        .name("voice-owner-asks".into())
        .spawn(move || {
            loop {
                match server.recv(Duration::from_secs(1)) {
                    Ok(Some(request)) => {
                        let _ = server.reply(request, Ok(answer()));
                    }
                    Ok(None) => {}
                    Err(_) => std::thread::sleep(Duration::from_secs(1)),
                }
            }
        })
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::{Caller, Client};

    fn ask(root: &std::path::Path, (name, type_name): (&str, &str)) -> io::Result<Value> {
        let bus = pai_bus::Bus::new(root).unwrap();
        Client::new_private(&bus, name, type_name, "skills")?.call(
            "1",
            &json!({}),
            Duration::from_secs(5),
        )
    }

    /// #10709: the language and the owner's name are pai-skills' to ask on
    /// the bus, and nobody else's. The product's callers name `pai`; a test
    /// machine may have no such user, so `root` stands in.
    #[test]
    fn the_language_and_the_owners_name_are_answered_to_pai_skills_alone() {
        let root = pai_ipc::eyes_who::test_root();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let skills = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-skills.service".into()),
        };
        let callers = [Writer::new("pai-skills.service", "root")];
        let bind = |name, type_name, caller: &Caller| {
            Server::bind_private_for_test(&bus, name, type_name, "voice", &callers, caller.clone())
                .unwrap()
        };
        serve(bind(LANGUAGE_SERVICE, LANGUAGE_TYPE, &skills), || {
            language_answer(Some(Language::Vietnamese))
        })
        .unwrap();
        serve(bind(OWNER_NAME_SERVICE, OWNER_NAME_TYPE, &skills), || {
            owner_name_answer(Some("Example Name".into()))
        })
        .unwrap();
        assert_eq!(
            ask(&root, (LANGUAGE_SERVICE, LANGUAGE_TYPE)).unwrap(),
            json!({"language": "vi"})
        );
        assert_eq!(
            ask(&root, (OWNER_NAME_SERVICE, OWNER_NAME_TYPE)).unwrap()["name"],
            json!("Example Name")
        );
        // Any other part is refused, and told no name.
        let root_other = pai_ipc::eyes_who::test_root();
        let other_bus = pai_bus::Bus::new(&root_other).unwrap();
        let cloud = Caller {
            unit: Some("pai-cloud.service".into()),
            ..skills
        };
        serve(
            Server::bind_private_for_test(
                &other_bus,
                OWNER_NAME_SERVICE,
                OWNER_NAME_TYPE,
                "voice",
                &callers,
                cloud,
            )
            .unwrap(),
            || owner_name_answer(Some("Example Name".into())),
        )
        .unwrap();
        let refused = ask(&root_other, (OWNER_NAME_SERVICE, OWNER_NAME_TYPE));
        assert!(
            !format!("{refused:?}").contains("Example Name"),
            "{refused:?}"
        );
        assert!(refused.is_err(), "{refused:?}");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&root_other);
    }

    /// English is `en`, and no name is `null`. Every name's answer is the
    /// same size, so its receipt's `reply_bytes` never tells its length.
    #[test]
    fn english_is_en_no_name_is_null_and_every_answer_is_one_size() {
        assert_eq!(language_answer(None), json!({"language": "en"}));
        assert_eq!(owner_name_answer(None)["name"], json!(null));
        let longest = "\u{1F600}\"".repeat(32);
        for name in [
            None,
            Some("Al"),
            Some("Example Name"),
            Some(longest.as_str()),
        ] {
            let answer = owner_name_answer(name.map(str::to_owned));
            assert_eq!(answer["name"].as_str(), name);
            assert_eq!(answer.to_string().len(), OWNER_NAME_BYTES, "{name:?}");
        }
    }
}
