//! A skill's page, sent along with the person's words as its run starts
//! (contract 0.188): the agent has it from its first step, instead of a call
//! to the model to open it. `pai-skills` keeps the skills and alone says which
//! may run, so the page is asked of it each time (`skills/open`), never read
//! from its folder here.
use crate::runtime::REQUEST_DEADLINE;
use pai_bus::{Bus, service};
use pai_msgs::{SkillsOpenReply, SkillsOpenRequest};
use serde_json::json;
use std::io;

const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-skills.service", "pai")];
/// The answer when `pai-skills` can't be asked.
const AWAY: &str = "skills_away";

/// `skills/open` on `bus`, answered by `pai-skills` alone.
pub fn client(bus: &Bus) -> io::Result<service::Client> {
    service::Client::new_private_from(
        bus,
        SkillsOpenRequest::SERVICE,
        SkillsOpenRequest::STEM,
        "tasks",
        SERVER,
    )
}

/// Opens `skill` for the store's task `work`; the code of its refusal when it
/// may not run, or [`AWAY`].
pub fn open(
    client: io::Result<service::Client>,
    work: u64,
    skill: &str,
) -> Result<SkillsOpenReply, String> {
    let ask = |mut client: service::Client| {
        let (part, now) = (std::process::id(), crate::works::unix_ms());
        let call = format!("tasks.{part}.{work}.{now}");
        client.call(&call, &json!({"skill": skill}), REQUEST_DEADLINE)
    };
    let answer = client.and_then(ask).map_err(|error| {
        eprintln!("tasks: {skill}: its page: {error}");
        let code = error.to_string().replace(' ', "_");
        if pai_msgs::is_code(&code) {
            code
        } else {
            AWAY.to_owned()
        }
    })?;
    serde_json::from_value::<SkillsOpenReply>(answer)
        .ok()
        .filter(|opened| opened.check().is_ok())
        .ok_or_else(|| AWAY.to_owned())
}

/// What the agent is given: the page, where its files are, and the words
/// last, in the form Hermes's own chats give a skill asked for by its name.
pub fn prompt(skill: &str, opened: &SkillsOpenReply, words: &str) -> String {
    format!(
        "[IMPORTANT: The user has invoked the \"{skill}\" skill, indicating they want you to follow \
         its instructions. The full skill content is loaded below.]\n\n{}\n\n\
         [Skill directory: {}]\n\n\
         The user has provided the following instruction alongside the skill invocation: {words}",
        opened.page.trim(),
        opened.folder,
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value;
    use std::time::Duration;

    /// What `asks` makes of a stand-in of `pai-skills` that answers `says`; what that was asked.
    pub(crate) fn asked_of<R>(
        says: Result<Value, String>,
        asks: impl FnOnce(io::Result<service::Client>) -> R,
    ) -> (R, Value) {
        let folder = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(folder.path()).unwrap();
        let (name, stem) = (SkillsOpenRequest::SERVICE, SkillsOpenRequest::STEM);
        let caller = service::Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some("pai-tasks.service".into()),
        };
        let only = [pai_bus::Writer::new("pai-tasks.service", "root")];
        let mut skills =
            service::Server::bind_private_for_test(&bus, name, stem, "skills", &only, caller)
                .unwrap();
        let client = service::Client::new_private(&bus, name, stem, "tasks");
        let answers = std::thread::spawn(move || {
            let asked = loop {
                if let Some(asked) = skills.recv(Duration::from_millis(50)).unwrap() {
                    break asked;
                }
            };
            let body = asked.body.clone();
            skills.reply(asked, says).unwrap();
            body
        });
        (asks(client), answers.join().unwrap())
    }

    fn opened(says: Result<Value, String>) -> (Result<SkillsOpenReply, String>, Value) {
        asked_of(says, |client| open(client, 7, "look-for-things"))
    }

    /// The page and the folder come from `pai-skills`, and the words go last.
    #[test]
    fn the_page_is_asked_for_and_goes_before_the_words() {
        let page = "---\nname: look-for-things\n---\nLook at the desk first.\n";
        let (came, asked) = opened(Ok(json!({"page": page, "folder": "/x/look-for-things"})));
        assert_eq!(asked, json!({"skill": "look-for-things"}));
        let given = prompt("look-for-things", &came.unwrap(), "Where are my keys?");
        assert!(given.contains("Look at the desk first."), "{given}");
        assert!(given.contains("/x/look-for-things"), "{given}");
        assert!(given.ends_with("Where are my keys?"), "{given}");
    }

    /// A skill that may not run says why; an answer that is no page is no skill.
    #[test]
    fn a_skill_that_may_not_run_says_why() {
        assert_eq!(
            opened(Err("no_such_skill".into())).0.unwrap_err(),
            "no_such_skill"
        );
        assert_eq!(
            opened(Ok(json!({"page": " ", "folder": "/x"})))
                .0
                .unwrap_err(),
            AWAY
        );
        assert_eq!(
            open(Err(io::Error::other("gone away!")), 7, "x").unwrap_err(),
            AWAY
        );
    }
}
