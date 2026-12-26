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
        match caller?.unit.as_deref()? {
            "pai-mind.service" => Some(Self::Talk),
            "pai-cloud.service" => Some(Self::App),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Book(Mutex<std::collections::VecDeque<(From, Value)>>);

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
    fn page_runner(&self) -> Result<(&dyn Runner, bool), String> {
        if let Some(g) = self.one_path.as_deref()
            && matches!((g.pick)()?, MakeAgent::Gateway(_))
        {
            g.ready()?;
            return Ok((g, true));
        }
        self.runner.ready()?;
        Ok((&*self.runner, false))
    }

    /// The agent's one turn. Same workspace, wrapper and answer reader as
    /// its other runs. No executable package examples or manifest instructions.
    pub fn write_page(&self, words: &str) -> Result<String, String> {
        let (runner, gateway) = self.page_runner()?;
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
        Start exactly with these three fields between --- lines, replacing the placeholders:\n\
        ---\nname: short-lowercase-id\ndescription: One short sentence saying when to use it and what it does, including the person's own cue.\nwhen: The situation when it fits.\n---\n\
        Below that write clear instructions in the person's language for the agent doing the skill later. \
        Preserve the details of the request. No code, fences, tools to install, or invented grants. \
        Never ask for credentials or bypass approval.",
            dir.path.display()
        );
        runner.run(&run, &|| {})?;
        answer_read(&dir.fd)
            .or_else(|| run.answer.get().and_then(|s| answer_held(s.clone())))
            .ok_or_else(|| "The agent did not return a page.".into())
    }
}

impl Book {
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
        if from == From::Talk
            && let Some(id) = q["remove_page"].as_str()
        {
            return reply(
                manage(Path::new(MANAGE), json!({"remove_page":id}))
                    .unwrap_or_else(|why| json!({"refused":why})),
            );
        }
        if from == From::App && q["ready"].is_object() {
            return reply(json!({"ready":maker.page_runner().is_ok()}));
        }
        let mut book = self.0.lock().unwrap();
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
            let answer = if from == From::App {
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
        let _place = Place(busy);
        book.push_front((from, json!({"request_id":id,"state":"making"})));
        book.truncate(HISTORY);
        drop(book);
        if from == From::App {
            reply(making)
        }
        let mut answer = maker
            .write_page(words)
            .map_err(|_| "The agent couldn't write the skill.".to_owned())
            .and_then(|page| manage(Path::new(MANAGE), json!({"keep_page":page})))
            .unwrap_or_else(|why| json!({"state":"not_kept","why":why}));
        answer["request_id"] = json!(id);
        self.0.lock().unwrap().front_mut().unwrap().1 = answer.clone();
        if from == From::Talk {
            reply(answer)
        }
    }
}
