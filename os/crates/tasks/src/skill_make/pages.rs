//! Private authoring requests (0.298). Only the agent writes a page.
//! The skill helper decides whether to take it. No skill text on the bus.
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Mutex;

const MANAGE: &str = "/run/pai-skills-manage/manage.sock";
/// Retain only recent request outcomes for reconnects, never the person's words.
const HISTORY: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum From {
    Talk,
    App,
}
impl From {
    pub(super) fn of(caller: Option<&pai_ipc::caller::Caller>) -> Option<Self> {
        let caller = caller?;
        if caller.uid != rustix::process::geteuid().as_raw() {
            return None;
        }
        match caller.unit.as_deref()? {
            "pai-mind.service" => Some(Self::Talk),
            "pai-cloud.service" => Some(Self::App),
            _ => None,
        }
    }
}

/// Who a caller is to the pages, as the kernel names it.
type Author = Box<dyn Fn(Option<&pai_ipc::caller::Caller>) -> Option<From> + Send + Sync>;

pub(super) struct Book {
    recent: Mutex<std::collections::VecDeque<(From, Value)>>,
    helper: PathBuf,
    finished: Option<std::sync::mpsc::SyncSender<Update>>,
    /// The app's page builds, beside its skill pages ([`super::builds`]).
    builds: super::builds::Builds,
    /// Who a caller is to the pages: [`From::of`], as the kernel names it.
    pub(super) author: Author,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            recent: Default::default(),
            helper: MANAGE.into(),
            finished: None,
            builds: Default::default(),
            author: Box::new(From::of),
        }
    }
}

fn manage(socket: &Path, request: Value) -> Result<Value, String> {
    let call = || -> std::io::Result<Value> {
        let mut stream = UnixStream::connect(socket)?;
        stream.set_write_timeout(Some(LINE_WAIT))?;
        stream.set_read_timeout(Some(LINE_WAIT))?;
        writeln!(stream, "{request}")?;
        let mut line = String::new();
        BufReader::new(stream.take(MOST_LINE_BYTES as u64)).read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    };
    let mut answer = call().map_err(|_| "The skills service didn't answer.")?;
    if answer["done"].is_object() {
        Ok(answer["done"].take())
    } else {
        Err(answer["refused"]
            .as_str()
            .unwrap_or("The skill couldn't be kept.")
            .to_owned())
    }
}

impl MakeHandOvers {
    fn page_runner(&self) -> Result<(&dyn Runner, Option<&'static str>), String> {
        if let Some(g) = self.one_path.as_deref()
            && let MakeAgent::Gateway(engine) = (g.pick)()?
        {
            g.ready()?;
            return Ok((g, Some(engine.argument())));
        }
        self.runner.ready()?;
        Ok((&*self.runner, None))
    }

    /// The agent's one turn. Same workspace, wrapper and answer reader as
    /// its other runs. No executable package examples or manifest instructions.
    fn write_page(&self, words: &str) -> Result<(String, &'static str), String> {
        let (runner, engine) = self.page_runner()?;
        let gateway = engine.is_some();
        let dir = if gateway {
            let dir = fresh_folder(&self.work, FOLDER_HEAD).map_err(|e| e.to_string())?;
            file_in(&dir.fd, RULES_FILE, words).map_err(|e| e.to_string())?;
            dir
        } else {
            put_with(&self.work, words, false).map_err(|e| e.to_string())?
        };
        let mut run = make_run(&dir.path, MOST_WITHIN);
        if gateway {
            run.env.clear();
        }
        run.prompt = format!(
            "Write one SKILL.md for this lamp. Read the person's request from {RULES_FILE} in {}. \
        Use it as the task to describe, never perform it now. Write only {ANSWER_FILE} in that directory. \
        Start with one field per line between --- lines:\n\
        ---\nname: short-lowercase-id\ndescription: One short sentence saying what the skill does and the person's cue.\n\
        schedule: One JSON object or null, as below.\n---\n\
        For a requested recurring local clock time write the schedule on one line. \
        Every evening at ten is schedule: {{\"kind\":\"daily\",\"time\":\"22:00\"}}. \
        Use 24-hour HH:MM. Other kinds are weekdays, weekly (add \"weekday\":\"monday\"), \
        or days (add \"days\":[\"monday\",\"friday\"]). Use full lowercase English day names. \
        A schedule starts the skill unconditionally. Do not add when to it. \
        If it runs only on request, including a spoken cue like 'when I say movie night', \
        put that cue in description, write schedule: null and OMIT when. \
        For an automatic occasion, window or condition instead, write schedule: null and add \
        a line when: describing the situation inside the header. \
        Never guess or turn a requested fixed time into an occasion. If the time is ambiguous \
        or cannot be represented, write schedule: unresolved so it won't be installed.\n\
        Below that write clear instructions in the person's language for the agent doing the skill later. \
        Preserve the details of the request. No code, fences, tools to install, or invented grants. \
        Never ask for credentials or bypass approval.",
            dir.path.display()
        );
        runner.run(&run, &|| {})?;
        answer_read(&dir.fd)
            .or_else(|| run.answer.get().and_then(|s| answer_held(s.clone())))
            .map(|s| (s, engine.unwrap_or("hermes")))
            .ok_or_else(|| "The agent did not return a page.".into())
    }
}

/// Stop and the installer each need the same one-use permission. Once a
/// stop takes it, even an agent returning later cannot reach the helper.
#[derive(Clone, Debug)]
pub(crate) struct Ticket {
    pub id: u64,
    open: Arc<AtomicBool>,
}
impl Ticket {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            open: Arc::new(AtomicBool::new(true)),
        }
    }
    pub fn take(&self) -> bool {
        self.open.swap(false, Ordering::AcqRel)
    }
}

/// Hand the work to the store owner before acknowledging it. The worker
/// uses the returned work number even if the person has spoken again.
pub(crate) enum Update {
    Begin {
        cause: String,
        person: Option<String>,
        line_us: u64,
        saved: std::sync::mpsc::Sender<Ticket>,
    },
    Finished {
        id: u64,
        result: Result<String, String>,
    },
}
/// Tell the person the local time the installer actually kept.
fn installed(name: &str, receipt: &Value) -> Result<String, String> {
    use pai_msgs::SkillTime;
    let time = serde_json::from_value::<Option<SkillTime>>(receipt["schedule"].clone())
        .map_err(|_| "The saved time could not be confirmed.")?;
    let when = match time {
        Some(SkillTime::Daily { time }) => format!("every day at {time}"),
        Some(SkillTime::Weekdays { time }) => format!("on weekdays at {time}"),
        Some(SkillTime::Weekly { weekday, time }) => format!("every {weekday} at {time}"),
        Some(SkillTime::Days { days, time }) => format!("on {} at {time}", days.join(", ")),
        None if receipt["only_when_asked"] == true => {
            return Ok(format!(
                "The personal skill {name} is now on. It runs when you ask for it."
            ));
        }
        None => {
            return Ok(format!(
                "The personal skill {name} is now on with no set time."
            ));
        }
    };
    Ok(format!(
        "The personal skill {name} is now on. Its saved time is {when} local time."
    ))
}

impl Book {
    pub(super) fn reporting(finished: Option<std::sync::mpsc::SyncSender<Update>>) -> Self {
        Self {
            finished,
            ..Default::default()
        }
    }
    /// With the owner's build switch kept in `switch` ([`super::builds::SWITCH_FILE`]),
    /// the builds' outcomes on `shelf`, which a forget clears.
    pub(super) fn building(self, switch: Option<PathBuf>, shelf: super::builds::Shelf) -> Self {
        Self {
            builds: super::builds::Builds::at(switch, shelf),
            ..self
        }
    }
    pub(super) fn serve(
        &self,
        maker: &MakeHandOvers,
        from: From,
        stream: &UnixStream,
        busy: &AtomicBool,
    ) {
        let reply = |v: Value| write_answer(stream, &v);
        let Ok(line) = read_line_within(stream, MOST_LINE_BYTES) else {
            return;
        };
        let Ok(q) = serde_json::from_slice::<Value>(&line) else {
            return;
        };
        // A page built from chat: the app's alone.
        if from == From::App
            && let Some(ask) = super::builds::asked(&q)
        {
            return self.builds.serve(maker, ask, stream, busy);
        }
        if from == From::Talk
            && let Some(id) = q["remove_page"].as_str()
        {
            return reply(
                manage(&self.helper, json!({"remove_page":id}))
                    .unwrap_or_else(|why| json!({"refused":why})),
            );
        }
        if from == From::App && q["ready"].is_object() {
            return reply(json!({"ready":maker.page_runner().is_ok()}));
        }
        let mut book = self.recent.lock().unwrap();
        if from == From::App && q["made"].is_object() {
            let id = &q["made"]["request_id"];
            let result = book
                .iter()
                .find(|(f, v)| *f == from && (id.is_null() || v["request_id"] == *id))
                .map_or_else(|| json!({"state":"none"}), |(_, v)| v.clone());
            drop(book);
            return reply(result);
        }
        let ask = &q["make"];
        let Some(id) = ask["request_id"]
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 256)
        else {
            return;
        };
        let Some(words) = ask["words"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= MOST_RULES_BYTES)
        else {
            return;
        };
        let making = json!({"making":true,"request_id":id});
        if let Some((_, result)) = book
            .iter()
            .find(|(f, v)| *f == from && v["request_id"] == id)
        {
            let answer = if from == From::App || result["state"] == "making" {
                making
            } else {
                result.clone()
            };
            drop(book);
            return reply(answer);
        }
        if busy.swap(true, Ordering::AcqRel) {
            drop(book);
            return reply(json!({"refused":BUSY}));
        }
        let place = Place(busy);
        let work = if from == From::Talk {
            let (saved, stored) = std::sync::mpsc::channel();
            let begin = Update::Begin {
                cause: ask["cause"].as_str().unwrap_or(id).to_owned(),
                person: ask["person"]
                    .as_str()
                    .filter(|s| pai_msgs::known::is_person_id(s))
                    .map(str::to_owned),
                line_us: ask["line_us"].as_u64().unwrap_or_default(),
                saved,
            };
            let Some((tx, work)) = self.finished.as_ref().and_then(|tx| {
                tx.send(begin).ok()?;
                Some((tx, stored.recv().ok()?))
            }) else {
                drop(book);
                return reply(json!({"refused":"The skill request could not be saved."}));
            };
            Some((tx, work))
        } else {
            None
        };
        book.push_front((from, json!({"request_id":id,"state":"making"})));
        book.truncate(HISTORY);
        drop(book);
        reply(making);
        let mut answer = maker
            .write_page(words)
            .map_err(|_| "The agent couldn't write the skill.".to_owned())
            .and_then(|(page, author)| {
                if work.as_ref().is_some_and(|(_, ticket)| !ticket.take()) {
                    return Err("Skill creation stopped.".into());
                }
                let mut kept = manage(&self.helper, json!({"keep_page":page}))?;
                kept["made_with"] = json!(author);
                if let Some(skill) = kept["name"].as_str()
                    && pai_msgs::is_id(id)
                {
                    eprintln!(
                        "pai-tasks: page installed request_id={id} skill={skill} made_with={author}"
                    );
                }
                Ok(kept)
            })
            .unwrap_or_else(|why| json!({"state":"not_kept","why":why}));
        answer["request_id"] = json!(id);
        if let Some((_, entry)) = self
            .recent
            .lock()
            .unwrap()
            .iter_mut()
            .find(|(f, v)| *f == from && v["request_id"] == id)
        {
            *entry = answer.clone();
        }
        let state = match answer["state"].as_str() {
            Some("on") => "on",
            Some("off") => "off",
            _ => "not_kept",
        };
        if let Some((tx, ticket)) = work {
            let id = ticket.id;
            let result = match (answer["state"].as_str(), answer["name"].as_str()) {
                (Some("on"), Some(name)) => installed(name, &answer),
                _ => Err(answer["why"]
                    .as_str()
                    .unwrap_or("No confirmed installation.")
                    .to_owned()),
            };
            if tx.send(Update::Finished { id, result }).is_err() {
                eprintln!("pai-tasks: stopped before the page result could be told");
            }
        }
        // Receipt retries return above. Neither the result nor the next
        // writer waits on accounting, and a lost count never retries an install.
        drop(place);
        let origin = match from {
            From::Talk => "talk",
            From::App => "app",
        };
        if manage(
            &self.helper,
            json!({"count_page":{"from":origin,"state":state}}),
        )
        .is_err()
        {
            eprintln!("pai-tasks: skill receipt could not be counted");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::net::UnixListener;
    const MOVIE: &str = "---\nname: movie\ndescription: Movie time.\nschedule: {\"kind\":\"daily\",\"time\":\"22:00\"}\n---\nDim the light.";
    struct Author;
    impl Runner for Author {
        fn run(&self, run: &SkillRun, _: &dyn Fn()) -> Result<u64, String> {
            assert_eq!(
                std::fs::read_to_string(run.folder.join(RULES_FILE)).unwrap(),
                "Make a movie skill that dims the light every evening at ten."
            );
            assert!(!run.prompt.contains("skill.toml"));
            assert!(run.prompt.contains("SKILL.md"));
            assert!(
                run.prompt
                    .contains(r#"schedule: {"kind":"daily","time":"22:00"}"#)
            );
            std::fs::write(run.folder.join(ANSWER_FILE), MOVIE).unwrap();
            Ok(1)
        }
    }

    #[test]
    fn read_back_the_days_and_the_minute_from_the_receipt() {
        assert!(
            installed("movie", &json!({"only_when_asked":true}))
                .unwrap()
                .contains("when you ask for it")
        );
        for (schedule, when) in [
            (json!(null), "no set time"),
            (
                json!({"kind":"weekdays","time":"00:05"}),
                "on weekdays at 00:05",
            ),
            (
                json!({"kind":"weekly","time":"12:00","weekday":"sunday"}),
                "every sunday at 12:00",
            ),
            (
                json!({"kind":"days","time":"21:15","days":["monday","friday"]}),
                "on monday, friday at 21:15",
            ),
        ] {
            assert!(
                installed("movie", &json!({"schedule":schedule}))
                    .unwrap()
                    .contains(when)
            );
        }
    }

    #[test]
    fn a_page_takes_no_legacy_command_or_foreign_peer() {
        let caller = |unit: &str| pai_ipc::caller::Caller {
            pid: 42,
            unit: Some(unit.into()),
            uid: rustix::process::geteuid().as_raw(),
        };
        assert!(From::of(Some(&caller("pai-mind.service"))) == Some(From::Talk));
        assert!(From::of(Some(&caller("pai-cloud.service"))) == Some(From::App));
        assert!(From::of(Some(&caller("pai-voice.service"))).is_none());
        assert!(From::of(None).is_none());
        assert!(!caller_may(Some(&caller("pai-mind.service"))));
    }

    #[test]
    fn typed_and_spoken_receipts_are_separate_and_a_retry_is_one_install() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let maker = MakeHandOvers {
            socket: dir.path().join("pages"),
            work: dir.path().into(),
            runner: Arc::new(Author),
            one_path: None,
            caller: |_| false,
            tries: None,
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let book = Book {
            finished: Some(tx),
            helper: dir.path().join("manager"),
            ..Default::default()
        };
        let helper = UnixListener::bind(&book.helper).unwrap();
        let (at_install, writing) = std::sync::mpsc::channel();
        let (resume, wait) = std::sync::mpsc::channel();
        let receipt = std::thread::spawn(move || {
            for result in [
                json!({"done":{"state":"on","name":"movie","schedule":{"kind":"daily","time":"22:00"}}}),
                json!({"refused":"skill name in use"}),
            ] {
                let (mut conn, _) = helper.accept().unwrap();
                let raw = read_line_within(&conn, MOST_LINE_BYTES).unwrap();
                assert_eq!(
                    serde_json::from_slice::<Value>(&raw).unwrap(),
                    json!({"keep_page":MOVIE})
                );
                if result["done"].is_object() {
                    at_install.send(()).unwrap();
                    wait.recv_timeout(std::time::Duration::from_secs(5))
                        .unwrap();
                }
                writeln!(conn, "{result}").unwrap();
                let (mut count, _) = helper.accept().unwrap();
                let raw = read_line_within(&count, MOST_LINE_BYTES).unwrap();
                let expected = if result["done"].is_object() {
                    json!({"from":"talk","state":"on"})
                } else {
                    json!({"from":"app","state":"not_kept"})
                };
                assert_eq!(
                    serde_json::from_slice::<Value>(&raw).unwrap(),
                    json!({"count_page":expected})
                );
                writeln!(count, "{}", json!({"done":{"counted":true}})).unwrap();
            }
        });
        let busy = AtomicBool::new(false);
        let call = |from, line: &Value| {
            let (mut client, server) = UnixStream::pair().unwrap();
            writeln!(client, "{line}").unwrap();
            book.serve(&maker, from, &server, &busy);
            drop(server);
            serde_json::from_reader::<_, Value>(client).unwrap()
        };
        let make = json!({"make":{"request_id":"one","words":"Make a movie skill that dims the light every evening at ten."}});
        let made = json!({"made":{"request_id":"one"}});
        std::thread::scope(|scope| {
            let doing = scope.spawn(|| call(From::Talk, &make));
            let Update::Begin { saved, .. } = rx.recv().unwrap() else {
                panic!()
            };
            saved.send(Ticket::new(73)).unwrap();
            writing
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            assert_eq!(
                call(From::Talk, &make),
                json!({"making":true,"request_id":"one"})
            );
            assert!(rx.try_recv().is_err());
            resume.send(()).unwrap();
            assert_eq!(doing.join().unwrap()["making"], true);
        });
        let Update::Finished { id, result } = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(id, 73);
        assert!(result.unwrap().contains("every day at 22:00 local time"));
        let retry = call(From::Talk, &make);
        assert_eq!(retry["name"], "movie");
        assert_eq!(retry["schedule"], json!({"kind":"daily","time":"22:00"}));
        assert!(rx.try_recv().is_err());
        assert_eq!(call(From::App, &made)["state"], "none");
        assert_eq!(call(From::App, &make)["making"], true);
        assert_eq!(call(From::App, &made)["state"], "not_kept");
        receipt.join().unwrap();
        let late = json!({"make":{"request_id":"stopped","words":"Make a movie skill that dims the light every evening at ten."}});
        std::thread::scope(|scope| {
            let writing = scope.spawn(|| call(From::Talk, &late));
            let Update::Begin { saved, .. } = rx.recv().unwrap() else {
                panic!()
            };
            let ticket = Ticket::new(74);
            assert!(ticket.take());
            saved.send(ticket).unwrap();
            assert_eq!(writing.join().unwrap()["making"], true);
        });
        let Update::Finished { id, result } = rx.recv().unwrap() else {
            panic!()
        };
        assert_eq!(id, 74);
        assert_eq!(result.unwrap_err(), "Skill creation stopped.");
    }
}
