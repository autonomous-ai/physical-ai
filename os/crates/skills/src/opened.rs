//! `skills/open` (contract 0.188): a skill as its run starts, for `pai-tasks`
//! alone, which sends the page along to the agent. Private, as a skill made on
//! the lamp can hold what a person said; only its name is journalled.
use crate::{Engine, task::folder_of};
use pai_msgs::{SkillsOpenReply, SkillsOpenRequest};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use std::{fs, io, thread};

/// Where the lamp's skills are (`--dir`), and those a computer pushed
/// (`--dev-dir`).
#[derive(Clone, Debug, Default)]
pub struct Folders {
    pub root: PathBuf,
    pub dev: Option<PathBuf>,
}

/// How long the main loop has to answer an ask, as for `skills/run`.
const ANSWER_WITHIN: Duration = Duration::from_secs(1);
/// One wait for an ask, before the thread looks again.
const ONE_WAIT: Duration = Duration::from_millis(200);
/// The pause after the bus gave an error.
const AFTER_AN_ERROR: Duration = Duration::from_secs(1);

type Answer = Result<Value, String>;

/// `skills/open` served: its asks wait here for the main loop, which alone
/// has the skills as loaded.
pub struct Opens {
    asks: mpsc::Receiver<(Value, mpsc::Sender<Answer>)>,
    folders: Folders,
}

impl Opens {
    /// Served on `bus` by a thread of its own, which wakes the main loop for
    /// each ask.
    pub fn serve(
        bus: &pai_bus::Bus,
        folders: Folders,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let service = SkillsOpenRequest::SERVICE;
        let stem = SkillsOpenRequest::STEM;
        let mut server =
            pai_bus::service::Server::bind_private(bus, service, stem, "skills", &callers())?;
        let (asks_in, asks) = mpsc::channel();
        thread::Builder::new()
            .name("skills-open".into())
            .spawn(move || {
                loop {
                    match server.recv(ONE_WAIT) {
                        Ok(Some(request)) => {
                            let (answer, answered) = mpsc::channel();
                            if asks_in.send((request.body.clone(), answer)).is_err() {
                                return;
                            }
                            wake();
                            let answer = answered
                                .recv_timeout(ANSWER_WITHIN)
                                .unwrap_or_else(|_| Err("busy".into()));
                            if let Err(error) = server.reply(request, answer) {
                                eprintln!("pai-skills: {service} not answered: {error}");
                            }
                        }
                        Ok(None) => {}
                        Err(error) => {
                            eprintln!("pai-skills: {service}: {error}");
                            thread::sleep(AFTER_AN_ERROR);
                        }
                    }
                }
            })?;
        Ok(Self { asks, folders })
    }

    /// The main loop's turn: every ask waiting is answered.
    pub fn answer(&self, engine: &Engine, now_us: u64) {
        while let Ok((body, asker)) = self.asks.try_recv() {
            let answer = answer(engine, &self.folders, &body, now_us);
            if let Err(why) = &answer {
                eprintln!("pai-skills: skills/open refused: {why}");
            }
            let _ = asker.send(answer);
        }
    }
}

/// Who may ask: `pai-tasks` alone ([`crate::with_own_user`]).
pub fn callers() -> Vec<pai_bus::Writer> {
    crate::with_own_user(vec![pai_bus::Writer::new("pai-tasks.service", "pai")])
}

/// The answer to one ask, from the skills as loaded at `now_us`: the page as
/// it is in its folder now, or why not, as a code.
pub fn answer(engine: &Engine, folders: &Folders, body: &Value, now_us: u64) -> Answer {
    let code = |why: &str| why.to_owned();
    let ask: SkillsOpenRequest =
        serde_json::from_value(body.clone()).map_err(|_| code("bad_request"))?;
    ask.check().map_err(|_| code("bad_request"))?;
    let skill = engine
        .skills()
        .iter()
        .find(|skill| skill.name == ask.skill)
        .ok_or_else(|| code("no_skill"))?;
    if engine.stopped(&skill.name, now_us) {
        return Err(code("skill_off"));
    }
    if skill.looks() && engine.picture_refused(&skill.name).is_some() {
        return Err(code("camera_not_allowed"));
    }
    let folder = folder_of(
        &folders.root,
        folders.dev.as_deref(),
        &skill.name,
        skill.pushed_by.is_some(),
    )
    .and_then(|folder| folder.canonicalize().ok())
    .ok_or_else(|| code("no_skill"))?;
    let page = fs::read_to_string(folder.join("SKILL.md")).map_err(|_| code("unreadable"))?;
    let folder = folder
        .to_str()
        .ok_or_else(|| code("unreadable"))?
        .to_owned();
    let reply = SkillsOpenReply { page, folder };
    reply.check().map_err(|_| code("unreadable"))?;
    serde_json::to_value(reply).map_err(|_| code("unreadable"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    /// A skill an agent does by its page: loaded with no step of its own, opened, and never run on
    /// `skills/run`. Its camera waits for the owner's yes though it has no look step.
    #[test]
    fn a_skill_that_is_only_a_page_is_opened_and_never_run() {
        let kept = tempfile::tempdir().unwrap();
        let root = kept.path().join("skills");
        let folder = root.join("find-it");
        fs::create_dir_all(&folder).unwrap();
        let write = |page: &str, more: &str| {
            let front = "---\nname: find-it\ndescription: Someone asks you to find a thing.\n---\n";
            fs::write(folder.join("SKILL.md"), format!("{front}{page}")).unwrap();
            let manifest =
                format!("page = true\nneeds = [\"eyes\"]\n{more}[permissions]\ncamera = true\n");
            fs::write(folder.join("skill.toml"), manifest).unwrap();
            crate::load(&folder)
        };
        let why = write("# Find it\n", "").unwrap_err();
        assert!(why.contains("nothing below"), "{why}");
        let why = write("Look for it.\n", "tool = \"find_it\"\n").unwrap_err();
        assert!(why.contains("page = true, and tool"), "{why}");
        assert!(write("# Find it\n\nLook for it.\n", "").unwrap().page);

        let folders = Folders {
            root: root.clone(),
            dev: None,
        };
        let mut engine = Engine::new(crate::load_all(&root).0);
        engine.keep_off_in(kept.path()).unwrap();
        let ask = json!({"skill": "find-it"});
        let refused = answer(&engine, &folders, &ask, 1);
        assert_eq!(refused, Err("camera_not_allowed".to_owned()));
        fs::write(kept.path().join(crate::CAMERA_FILE), "find-it\n").unwrap();
        let opened = answer(&engine, &folders, &ask, 1).unwrap();
        assert!(opened["page"].as_str().unwrap().contains("Look for it."));
        assert!(engine.run_now_on("find-it", None, 1).is_err());
    }

    #[test]
    fn a_skill_is_opened_as_it_is_now_and_one_that_may_not_run_is_not() {
        let kept = tempfile::tempdir().unwrap();
        let root = kept.path().join("skills");
        let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/look-for-things");
        let folder = root.join("look-for-things");
        fs::create_dir_all(&folder).unwrap();
        for file in ["SKILL.md", "skill.toml"] {
            fs::copy(page.join(file), folder.join(file)).unwrap();
        }
        let folders = Folders {
            root: root.clone(),
            dev: None,
        };
        let load = || {
            let mut engine = Engine::new(crate::load_all(&root).0);
            engine.keep_off_in(kept.path()).unwrap();
            engine
        };
        let engine = load();
        let open = |engine: &Engine, body| answer(engine, &folders, &body, 1);
        let ask = json!({"skill": "look-for-things"});

        // The owner's yes to its camera comes first, as for any run of it.
        let looks = engine.skills()[0].looks();
        if looks && engine.picture_refused("look-for-things").is_some() {
            assert_eq!(
                open(&engine, ask.clone()),
                Err("camera_not_allowed".to_owned())
            );
            fs::write(kept.path().join(crate::CAMERA_FILE), "look-for-things\n").unwrap();
        }
        let opened = open(&engine, ask.clone()).unwrap();
        assert_eq!(
            opened["page"],
            fs::read_to_string(folder.join("SKILL.md")).unwrap()
        );
        assert_eq!(
            opened["folder"].as_str().unwrap(),
            folder.canonicalize().unwrap().to_str().unwrap()
        );

        for (body, why) in [
            (json!({"skill": "no-such-skill"}), "no_skill"),
            (json!({"skill": "../look-for-things"}), "bad_request"),
            (json!({}), "bad_request"),
        ] {
            assert_eq!(open(&engine, body), Err(why.to_owned()));
        }
        fs::write(kept.path().join(crate::OFF_FILE), "look-for-things\n").unwrap();
        assert_eq!(open(&load(), ask), Err("skill_off".to_owned()));
    }
}
