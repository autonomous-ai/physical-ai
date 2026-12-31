//! What a person asks about their own face (contract 0.202), asked of `pai-eyes` on `eyes/who`, and what came of it as
//! the eyes say it: `remember_face`, `forget_face`, `keep_photo_face`, and the setting `tell_others_i_was_here`.
//!
//! A forget and that setting are for whoever said the line, by memory's id as `world/state` has it. When nobody can tell
//! who said it, nothing is asked. A remembering is of the face that said the line and of no other (contract 0.351), under
//! the name they said. A yes or no
//! about a photo is for the face the eyes have asked about and see now.
use crate::Replied;
use pai_bus::Bus;
use pai_bus::service::Client;
use pai_msgs::known::{WHO_SERVICE, WHO_TYPE};
use pai_msgs::{FORGET_FACE, KEEP_PHOTO_FACE, REMEMBER_FACE, TheirFace, TheirWish, Went};
use serde_json::{Value, json};
use std::io;
use std::time::Duration;

/// The eyes answer these from what they keep.
const ANSWERS_WITHIN: Duration = Duration::from_millis(1_500);
/// The eyes look for up to 4 s before they give a remembering up (`who::TAKING_FOR_US`).
const LOOKS_WITHIN: Duration = Duration::from_millis(4_500);

const EYES: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-eyes.service", "pai")];

/// The voice's words for a name to be spelled, and for one the face can't be kept under, as they were.
const NEAR_TO: &str = "You may have misheard their name. Do not say any name you know. Ask them to spell their name, \
     letter by letter, then call this again with the name their letters make, written as a word, never as letters, and \
     spelled true.";
const NOT_LIKE_THEM: &str = "You cannot keep this face under that name. Do not say why, and do not say whether you know \
     anyone by it. Ask them for another name they would like to be known by. The lamp's owner can remove an old face in \
     the app.";

/// A face is kept under the name its person says, never under one a model fills in.
const NO_NAME: &str = "They haven't told you their name. Ask for it, then call this again with it.";
/// A name comes with the words it was said in.
const NO_WORDS: &str = "You gave a name without the words they said it in. If they told you their name, call this again \
     with those words as said. If they haven't, ask for it.";

const NO_PHOTO: &str = "Nobody whose face came from a photo is in front of you now. They should look at you and say it \
     again.";
const KNOWN_ALREADY: &str =
    "You already know this face, by another name, so the photo changed nothing.";

const WHO_SPEAKS: &str = "You can't tell who is speaking, so you kept no face. Say so, and ask them to look at you and say it once \
     more.";

/// Nobody can tell who said the line.
const WHO_ASKED: &str = "cant_tell_who_asked";

/// Whom the call `name` is for: whoever said its line. Of a forget that line may be gone with everything else they asked to
/// be forgotten: then whoever the mind had settled on before (`caller`).
pub(crate) fn whose<'a>(
    name: &str,
    said_it: Option<&'a str>,
    caller: Option<&'a pai_msgs::ScheduleCaller>,
) -> Option<&'a str> {
    let settled = caller.filter(|_| name == FORGET_FACE);
    said_it.or_else(|| settled?.asker.person.as_deref())
}

/// One call about a face, for the line said by `person`, whose passing `face` the eyes saw saying it.
pub(crate) fn call(
    bus: &Bus,
    eyes: &mut Option<Client>,
    id: &str,
    name: &str,
    args: &Value,
    (person, face): (Option<&str>, Option<&(String, [u64; 2])>),
) -> Replied {
    if !pai_msgs::asks_their_face(name, args) {
        return failed("args_not_facts", None);
    }
    match name {
        REMEMBER_FACE => {
            let Some(called) = args["name"].as_str().filter(|name| !name.trim().is_empty()) else {
                return failed("no_name", Some(NO_NAME));
            };
            if args["said"]
                .as_str()
                .is_none_or(|said| said.trim().is_empty())
            {
                return failed("no_name", Some(NO_WORDS));
            }
            // Whose yes it was: a face beside them, or one there in their place, said none.
            let Some((face, [from_us, to_us])) = face else {
                return failed(WHO_ASKED, Some(WHO_SPEAKS));
            };
            // Two questions, and a yes to each of its own.
            let spelled = args["spelled"] == true;
            let ask = json!({"remember": called, "one_face": true, "of": {"face": face, "from_us": from_us, "to_us": to_us},
                "replace": args["new_name"] == true, "apart": spelled});
            match asked(bus, eyes, id, &ask, LOOKS_WITHIN) {
                Ok(answer) => remembered(&answer, spelled),
                Err(error) => gone(&error),
            }
        }
        FORGET_FACE => theirs(bus, eyes, id, person, TheirWish::Forget, forgotten),
        KEEP_PHOTO_FACE => photo(bus, eyes, id, args["keep"] == true),
        _ => failed("unknown_function", None),
    }
}

/// `tell_others_i_was_here`, for the line said by `person`.
pub(crate) fn tell_others(
    bus: &Bus,
    eyes: &mut Option<Client>,
    id: &str,
    value: &str,
    person: Option<&str>,
) -> Replied {
    let wish = match value {
        "yes" => TheirWish::Tell,
        _ => TheirWish::DontTell,
    };
    theirs(
        bus,
        eyes,
        id,
        person,
        wish,
        |answer| match answer["visits"].as_str() {
            Some(kept) if kept == value => {
                let mut result = json!({"name": pai_msgs::TELL_OTHERS, "value": kept});
                if let Some(was @ ("yes" | "no")) = answer["was"].as_str()
                    && let Some(change) =
                        pai_msgs::Setting::change(pai_msgs::TELL_OTHERS, was, kept)
                {
                    change.beside(&mut result);
                }
                // Their permission stays in the answer to who asked.
                did(result)
            }
            _ => not_done(answer),
        },
    )
}

/// An ask for the person who said the line, by memory's id.
fn theirs(
    bus: &Bus,
    eyes: &mut Option<Client>,
    id: &str,
    person: Option<&str>,
    wish: TheirWish,
    told: impl FnOnce(&Value) -> Replied,
) -> Replied {
    let Some(person) = person else {
        return failed(
            WHO_ASKED,
            Some("You can't tell who asked. They should look at you and ask again."),
        );
    };
    let ask = json!(TheirFace {
        theirs: person.to_owned(),
        wish,
    });
    match asked(bus, eyes, id, &ask, ANSWERS_WITHIN) {
        Ok(answer) => told(&answer),
        Err(error) => gone(&error),
    }
}

/// Their yes or no about a face from a photo. The eyes name the one at the lamp and take the answer for that one only.
fn photo(bus: &Bus, eyes: &mut Option<Client>, id: &str, keep: bool) -> Replied {
    let here = match asked(bus, eyes, id, &json!({"photo_here": true}), ANSWERS_WITHIN) {
        Ok(answer) => answer,
        Err(error) => return gone(&error),
    };
    let Some(name) = here["photo_here"].as_str() else {
        return match here["error"].is_string() {
            true => not_done(&here),
            false => failed("not_here", Some(NO_PHOTO)),
        };
    };
    let answer = match keep {
        true => json!({"photo_yes": name}),
        false => json!({"photo_no": name}),
    };
    match asked(bus, eyes, &format!("{id}-answer"), &answer, ANSWERS_WITHIN) {
        Ok(told) if told["known_as"].is_string() => failed("known_as", Some(KNOWN_ALREADY)),
        Ok(told) if keep => remembered(&told, false),
        Ok(told) if told["let_go"] == true => did(json!({"forgotten": "the face from the photo"})),
        Ok(told) => not_done(&told),
        Err(error) => gone(&error),
    }
}

fn asked(
    bus: &Bus,
    eyes: &mut Option<Client>,
    id: &str,
    ask: &Value,
    within: Duration,
) -> io::Result<Value> {
    let answer = crate::held(eyes, || {
        pai_ipc::private_call::client(bus, WHO_SERVICE, WHO_TYPE, crate::BUS_NAME, EYES)
    })
    .and_then(|client| client.call(id, ask, within));
    if answer.is_err() {
        *eyes = None;
    }
    answer
}

/// What a remembering came to.
fn remembered(answer: &Value, spelled: bool) -> Replied {
    let Some(name) = answer["remembered"].as_str() else {
        if let Some(known) = answer["known_as"].as_str() {
            return failed("known_as", Some(&known_as(known, spelled)));
        }
        return not_done(answer);
    };
    let mut result = json!({"name": name});
    if answer["already"] == true {
        result["already"] = json!(true);
    }
    if answer["visits"] == true {
        result["note"] = json!("You also notice how often they come by: say so in a few words.");
    }
    did(result)
}

/// What a forget came to: the face alone, which is all the eyes keep.
fn forgotten(answer: &Value) -> Replied {
    if answer["forgot"] != true {
        return match answer["forgot"].is_boolean() {
            true => failed("not_known", Some("You keep no face of theirs.")),
            false => not_done(answer),
        };
    }
    let mut result = json!({"forgotten": "their face", "kept": "what you remember of them"});
    if answer["unsearched"].as_u64().is_some_and(|files| files > 0) {
        result["note"] = json!(
            "A few old face records can't be read. They are kept apart, and theirs goes from them too once they can be."
        );
    }
    did(result)
}

/// The question for a face known by another name. That they `spelled` this one stays said with the yes; a yes to the new
/// name is never carried to another question's ask.
fn known_as(known: &str, spelled: bool) -> String {
    let with = if spelled {
        ", new_name true and spelled true"
    } else {
        " and new_name true"
    };
    format!(
        "You know this face as {known}. Ask whether they want to be called by the new name from now on. Only if they say \
         yes, call this again with the same name{with}."
    )
}

/// Why the eyes didn't, in words for the model: some end in a question to the person.
fn not_done(answer: &Value) -> Replied {
    let why = answer["error"].as_str().unwrap_or("no_answer");
    let words = match why {
        "near_to" => Some(NEAR_TO),
        "not_like_them" => Some(NOT_LIKE_THEM),
        "no_face" => Some("You saw no face. They should look at you and ask again."),
        "too_far" => Some("Their face was too far away. They should come closer and ask again."),
        "not_them" => Some(
            "You can't tell that the one in front of you is the one who said it, so you kept no face. Whoever wants \
             it kept should look at you and say it once more.",
        ),
        "two_faces" => Some("There was more than one face. Only they should be in front of you."),
        "not_here" => Some("You can't see them now. They should look at you and ask again."),
        "not_known" => Some("You don't know their face, so you name them to nobody."),
        "eyes_shut" => Some("Your eyes are shut just now."),
        "full" => Some("You know as many faces as you can keep. One has to be forgotten first."),
        "not_a_name" => Some("That is no name you can keep: letters alone."),
        _ => None,
    };
    // Neither code says more than its words do.
    let why = match why {
        "near_to" | "not_like_them" => "not_kept",
        why => why,
    };
    failed(why, words)
}

fn did(result: Value) -> Replied {
    Replied {
        result: Some(result),
        ends: Some(Went::Did),
        ..Replied::taken()
    }
}

fn failed(why: &str, words: Option<&str>) -> Replied {
    Replied {
        result: words.map(|words| json!({"error": words})),
        ends: Some(Went::Failed),
        ..Replied::refused(why)
    }
}

fn gone(error: &io::Error) -> Replied {
    Replied {
        ends: Some(Went::Failed),
        ..Replied::failed(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Server;
    use std::path::PathBuf;
    use std::thread;

    fn a_bus(name: &str) -> (Bus, PathBuf) {
        let root = PathBuf::from(format!("/tmp/pface-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        (Bus::new(&root).unwrap(), root)
    }

    /// `pai-eyes`, played: each ask it is to hear, and its answer.
    fn eyes(bus: &Bus, said: Vec<(Value, Value)>) -> thread::JoinHandle<()> {
        let mut eyes = Server::bind_private_for_test(
            bus,
            WHO_SERVICE,
            WHO_TYPE,
            "eyes",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        thread::spawn(move || {
            for (ask, answer) in said {
                let call = eyes.recv(Duration::from_secs(5)).unwrap().expect("asked");
                assert_eq!(call.body, ask);
                eyes.reply(call, Ok(answer)).unwrap();
            }
        })
    }

    /// A yes and a no reach the eyes for the face they name, and nothing is said as done that they didn't do.
    #[test]
    fn a_yes_or_no_about_a_photo_is_for_the_face_the_eyes_asked_about() {
        let (bus, root) = a_bus("photo");
        let here = || {
            (
                json!({"photo_here": true}),
                json!({"photo_here": "Generated Person", "asked": true}),
            )
        };
        let yes = || json!({"photo_yes": "Generated Person"});
        let no = || json!({"photo_no": "Generated Person"});
        let played = eyes(
            &bus,
            vec![
                here(),
                (yes(), json!({"remembered": "Generated Person"})),
                here(),
                (no(), json!({"let_go": true})),
                here(),
                (no(), json!({"let_go": false})),
                here(),
                (yes(), json!({"error": "not_here"})),
                (json!({"photo_here": true}), json!({"photo_here": null})),
                (
                    json!({"photo_here": true}),
                    json!({"photo_here": "Generated Person", "asked": false}),
                ),
                // Said so soon that the eyes hadn't heard yet that they were asked.
                (yes(), json!({"remembered": "Generated Person"})),
            ],
        );
        let mut client = None;
        let mut answer = |id: &str, keep: bool| {
            let args = json!({"keep": keep});
            call(&bus, &mut client, id, KEEP_PHOTO_FACE, &args, (None, None))
        };
        let kept = answer("s-1", true);
        assert_eq!(kept.ends, Some(Went::Did));
        assert_eq!(kept.result, Some(json!({"name": "Generated Person"})));
        assert_eq!(answer("s-2", false).ends, Some(Went::Did));
        for (id, keep) in [("s-3", false), ("s-4", true), ("s-5", true)] {
            assert_eq!(answer(id, keep).ends, Some(Went::Failed), "{id}");
        }
        assert_eq!(answer("s-6", true).ends, Some(Went::Did));
        played.join().unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_forget_is_for_whoever_said_it_and_for_nobody_when_no_one_can_tell() {
        let (bus, root) = a_bus("forget");
        let id = pai_msgs::known::person_id("Generated Person");
        let ask = json!({"theirs": id, "do": "forget"});
        let played = eyes(
            &bus,
            vec![
                (ask.clone(), json!({"forgot": true, "name_id_free": true})),
                (ask, json!({"error": "not_known"})),
            ],
        );
        let mut client = None;
        let mut forget =
            |ask: &str, who| call(&bus, &mut client, ask, FORGET_FACE, &json!({}), (who, None));
        // Nobody can tell who asked: the eyes hear nothing of it.
        let nobody = forget("s-0", None);
        assert_eq!((nobody.accepted, nobody.why.as_str()), (false, WHO_ASKED));
        assert_eq!(nobody.ends, Some(Went::Failed));
        let went = forget("s-1", Some(&id));
        assert_eq!((went.accepted, went.ends), (true, Some(Went::Did)));
        assert_eq!(went.result.unwrap()["forgotten"], "their face");
        let not = forget("s-2", Some(&id));
        assert_eq!((not.accepted, not.why.as_str()), (false, "not_known"));
        played.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// "Forget me, my name and my face": the line that says who asked is gone before the face is (dev.sh, 27 Dec).
    #[test]
    fn a_forgotten_line_leaves_whom_the_mind_settled_on() {
        let settled: pai_msgs::ScheduleCaller =
            serde_json::from_value(json!({"asker": {"person": "p-ana"}})).unwrap();
        let of = |name, said_it, caller| whose(name, said_it, caller);
        assert_eq!(of(FORGET_FACE, None, Some(&settled)), Some("p-ana"));
        assert_eq!(
            of(FORGET_FACE, Some("p-ben"), Some(&settled)),
            Some("p-ben")
        );
        assert_eq!(of(FORGET_FACE, None, None), None);
        // Nothing else is anybody's by it.
        assert_eq!(of(KEEP_PHOTO_FACE, None, Some(&settled)), None);
    }

    /// Nobody knows whose yes it was: the eyes are asked nothing, and the lamp says that it can't tell.
    #[test]
    fn a_face_is_kept_of_nobody_when_it_cant_be_told_who_spoke() {
        let (bus, root) = a_bus("whose");
        let args = json!({"name": "Mara", "said": "I'm Mara."});
        let told = call(&bus, &mut None, "s-1", REMEMBER_FACE, &args, (None, None));
        assert_eq!((told.accepted, told.why.as_str()), (false, WHO_ASKED));
        assert_eq!(told.ends, Some(Went::Failed));
        let words = told.result.unwrap()["error"].as_str().unwrap().to_owned();
        assert!(words.contains("can't tell who is speaking"), "{words}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_name_the_eyes_know_otherwise_is_asked_about_before_it_changes() {
        let (bus, root) = a_bus("remember");
        let ask = |new_name: bool| json!({"remember": "Anna", "one_face": true, "of": {"face": "f3", "from_us": 7, "to_us": 9}, "replace": new_name, "apart": false});
        let played = eyes(
            &bus,
            vec![
                (ask(false), json!({"error": "known_as", "known_as": "Ana"})),
                (
                    ask(true),
                    json!({"remembered": "Anna", "replaced": ["Ana"], "visits": true}),
                ),
            ],
        );
        let mut client = None;
        let mut remember = |id: &str, args: Value| {
            call(
                &bus,
                &mut client,
                id,
                REMEMBER_FACE,
                &args,
                (None, Some(&("f3".to_owned(), [7, 9]))),
            )
        };
        let first = remember("s-1", json!({"name": "Anna", "said": "I'm Anna."}));
        assert_eq!((first.accepted, first.why.as_str()), (false, "known_as"));
        let words = first.result.unwrap()["error"].as_str().unwrap().to_owned();
        assert!(words.contains("as Ana. Ask whether"), "{words}");
        let then = remember(
            "s-2",
            json!({"name": "Anna", "said": "I'm Anna.", "new_name": true}),
        );
        assert_eq!((then.accepted, then.ends), (true, Some(Went::Did)));
        let result = then.result.unwrap();
        assert_eq!(result["name"], "Anna");
        assert!(result["note"].is_string());
        played.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A yes to the spelling is no yes to a new name: a look that then finds a face known by another name asks about
    /// that, and only its own yes sends it.
    #[test]
    fn a_name_they_spelled_is_no_yes_to_being_called_by_it() {
        let (bus, root) = a_bus("spelled");
        let ask = |new_name: bool, spelled: bool| json!({"remember": "Bram", "one_face": true, "of": {"face": "f3", "from_us": 7, "to_us": 9}, "replace": new_name, "apart": spelled});
        let known = json!({"error": "known_as", "known_as": "Bea"});
        let played = eyes(
            &bus,
            vec![
                (
                    ask(false, false),
                    json!({"error": "near_to", "near_to": "Bea"}),
                ),
                (ask(false, true), known),
                (
                    ask(true, true),
                    json!({"remembered": "Bram", "replaced": ["Bea"]}),
                ),
            ],
        );
        let mut client = None;
        let mut remember = |id: &str, args: Value| {
            call(
                &bus,
                &mut client,
                id,
                REMEMBER_FACE,
                &args,
                (None, Some(&("f3".to_owned(), [7, 9]))),
            )
        };
        let words = |told: Replied| told.result.unwrap()["error"].as_str().unwrap().to_owned();
        let first = words(remember("s-1", json!({"name": "Bram", "said": "Bram."})));
        assert!(first.ends_with("and spelled true."), "{first}");
        let then = remember(
            "s-2",
            json!({"name": "Bram", "said": "B, R, A, M.", "spelled": true}),
        );
        assert_eq!((then.accepted, then.why.as_str()), (false, "known_as"));
        let then = words(then);
        assert!(
            then.ends_with("with the same name, new_name true and spelled true."),
            "{then}"
        );
        let both =
            json!({"name": "Bram", "said": "B, R, A, M.", "new_name": true, "spelled": true});
        assert!(remember("s-3", both).accepted);
        played.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Without a name of theirs the eyes are asked nothing, and the lamp is told to ask for it.
    #[test]
    fn a_face_is_kept_under_no_name_until_they_say_theirs() {
        let (bus, root) = a_bus("no-name");
        let mut client = None;
        for (args, words) in [
            (json!({}), NO_NAME),
            (json!({"name": " ", "said": "Yes, sure."}), NO_NAME),
            (json!({"said": "Yes, sure."}), NO_NAME),
            (json!({"name": "Tom"}), NO_WORDS),
            (json!({"name": "Tom", "said": " "}), NO_WORDS),
        ] {
            let told = call(
                &bus,
                &mut client,
                "s-1",
                REMEMBER_FACE,
                &args,
                (None, Some(&("f3".to_owned(), [7, 9]))),
            );
            assert_eq!((told.accepted, told.why.as_str()), (false, "no_name"));
            assert_eq!(told.ends, Some(Went::Failed));
            assert_eq!(told.result, Some(json!({"error": words})));
        }
        assert!(client.is_none(), "the eyes were asked");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The eyes' own answer goes no further than the words for it.
    #[test]
    fn a_name_it_cant_take_is_told_in_its_words_alone() {
        for (code, words) in [("near_to", NEAR_TO), ("not_like_them", NOT_LIKE_THEM)] {
            let told = not_done(&json!({"error": code, "near_to": "Ana"}));
            assert_eq!((told.accepted, told.why.as_str()), (false, "not_kept"));
            assert_eq!(told.result, Some(json!({"error": words})));
        }
    }

    #[test]
    fn being_named_to_others_is_what_the_eyes_kept() {
        let (bus, root) = a_bus("tell");
        let id = pai_msgs::known::person_id("Generated Person");
        let played = eyes(
            &bus,
            vec![
                (
                    json!({"theirs": id, "do": "dont_tell"}),
                    json!({"visits": "no", "was": "yes"}),
                ),
                (
                    json!({"theirs": id, "do": "dont_tell"}),
                    json!({"visits": "no", "was": "no"}),
                ),
                (
                    json!({"theirs": id, "do": "dont_tell"}),
                    json!({"visits": "no"}),
                ),
                (
                    json!({"theirs": id, "do": "tell"}),
                    json!({"error": "not_here"}),
                ),
            ],
        );
        let mut client = None;
        let mut tell =
            |ask: &str, value: &str| tell_others(&bus, &mut client, ask, value, Some(&id));
        for (ask, was, effect) in [
            ("s-1", "yes", pai_msgs::Effect::Changed),
            ("s-same", "no", pai_msgs::Effect::Already),
        ] {
            let reply = tell(ask, "no");
            assert_eq!(reply.effect(), Some(effect));
            assert!(reply.changes.is_empty());
            let mut expected = json!({"name": pai_msgs::TELL_OTHERS, "value": "no"});
            pai_msgs::Setting::change(pai_msgs::TELL_OTHERS, was, "no")
                .unwrap()
                .beside(&mut expected);
            assert_eq!(reply.result, Some(expected));
        }
        // Older eyes said only what is kept.
        assert_eq!(
            tell("s-old", "no").result,
            Some(json!({"name": "tell_others_i_was_here", "value": "no"}))
        );
        let not = tell("s-2", "yes");
        assert_eq!((not.accepted, not.why.as_str()), (false, "not_here"));
        played.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }
}
