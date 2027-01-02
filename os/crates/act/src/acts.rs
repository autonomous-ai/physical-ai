//! The library of acts (contract 0.197, `docs/act.md`): an act is a Python file, and `pai-act` runs
//! it. Its script never touches the bus: it speaks with `pai-act` alone, a line of JSON each way, and
//! what it asks goes inside the act's own turn ([`crate::turns::Turns::step`]).
//!
//! - **On a lamp** systemd starts it for one connection ([`Runner::Socket`]), as a user of its own with
//!   no bus and no network. As a child of `pai-act` the bus would take it for `pai-act` itself, since a
//!   program is known there by its service.
//! - **On the virtual lamp**, which has no systemd, `pai-act` starts the same command ([`Runner::Command`]).
//! - **It ends** by its last line, `done` or `failed`; one that goes with neither has failed. Closing its
//!   input is a stop: dropping a [`Script`] does.
use pai_msgs::{ActLibrary, Drawn, StepAction, Went};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, SystemTime};

/// The most bytes one line of a script's has: several whole drawn moves.
const LINE_MOST: u64 = 262_144;

/// What starts a script.
#[derive(Clone, Debug, PartialEq)]
pub enum Runner {
    /// The socket whose each connection systemd starts one for.
    Socket(PathBuf),
    /// The command itself, the library's folders after it.
    Command(Vec<String>),
}

/// One line of a script's: an ask of the act's, its end, or the library's list.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Line {
    pub id: Option<String>,
    pub action: Option<StepAction>,
    pub drawn: Option<Drawn>,
    /// The ask this one begins together with.
    pub with: Option<String>,
    pub done: bool,
    pub failed: Option<String>,
    pub acts: Option<Vec<pai_msgs::NamedAct>>,
}

/// A line a script doesn't take in this time is one it can't: it reads nothing, and its buffer is full.
const TAKES_IN: Duration = Duration::from_millis(1);

/// A script under way. Dropped, it is stopped.
pub struct Script {
    stream: UnixStream,
    lines: Receiver<Result<Line, String>>,
    child: Option<Child>,
    /// It reads nothing of what it is told.
    deaf: bool,
}

impl Runner {
    /// A script told what is wanted of it at once.
    fn start(&self, folders: &[PathBuf], first: &Value) -> io::Result<Script> {
        let mut script = self.open(folders)?;
        script.tell(first)?;
        Ok(script)
    }

    /// One that waits for its first line, which says what is wanted.
    fn open(&self, folders: &[PathBuf]) -> io::Result<Script> {
        let (stream, child) = match self {
            Self::Socket(path) => (UnixStream::connect(path)?, None),
            Self::Command(words) => {
                let (program, words) = words
                    .split_first()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no command"))?;
                // One socket both ways, as systemd gives it.
                let (stream, its) = UnixStream::pair()?;
                let child = Command::new(program)
                    .args(words)
                    .args(folders)
                    .stdin(OwnedFd::from(its.try_clone()?))
                    .stdout(OwnedFd::from(its))
                    .spawn()?;
                (stream, Some(child))
            }
        };
        stream.set_write_timeout(Some(TAKES_IN))?;
        let output = stream.try_clone()?;
        // It holds no line: a script that asks faster than its asks are taken waits itself.
        let (said, lines) = mpsc::sync_channel(0);
        let script = Script {
            stream,
            lines,
            child,
            deaf: false,
        };
        thread::Builder::new()
            .name("act-script".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                loop {
                    let mut line = Vec::new();
                    match (&mut output).take(LINE_MOST).read_until(b'\n', &mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    let read = serde_json::from_slice::<Line>(&line);
                    let bad = read.is_err();
                    if said.send(read.map_err(|error| error.to_string())).is_err() || bad {
                        break;
                    }
                }
            })?;
        Ok(script)
    }
}

impl Script {
    fn tell(&mut self, line: &Value) -> io::Result<()> {
        let mut bytes = line.to_string().into_bytes();
        bytes.push(b'\n');
        let told = self.stream.write_all(&bytes);
        let full = |error: &io::Error| {
            matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            )
        };
        self.deaf |= told.as_ref().is_err_and(full);
        told
    }

    /// How the ask `id` ended. A script that is gone is told nothing: its own end says so.
    pub fn ended(&mut self, id: &str, went: &Went, why: Option<&str>) {
        let mut line = json!({"id": id, "went": went});
        if let Some(why) = why {
            line["why"] = why.into();
        }
        let _ = self.tell(&line);
    }

    /// The body plays its move `id` from now: what a script times by it, it times from here.
    pub fn begins(&mut self, id: &str) {
        let _ = self.tell(&json!({"id": id, "begins": true}));
    }

    /// Its next line, if one came: `Err` once no other will.
    pub fn next(&self) -> Result<Option<Line>, String> {
        if self.deaf {
            return Err("it reads nothing of what it is told".into());
        }
        match self.lines.try_recv() {
            Ok(line) => line.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("it went with no last word".into()),
        }
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A file of the library, as its folder has it: a change of any of them has the list asked for again.
type File = (PathBuf, u64, Option<SystemTime>);

/// The acts there are.
#[derive(Default)]
pub struct Library {
    runner: Option<Runner>,
    folders: Vec<PathBuf>,
    /// The files the list was last read from.
    files: Option<Vec<File>>,
    /// The list, asked for, and the files as they were then.
    asking: Option<(Script, Vec<File>)>,
    /// Why the last one wasn't read, said once.
    unread: Option<String>,
    /// A script that waits for its first line, so that the next act begins without a program's start,
    /// a third of a second on a lamp (#12964).
    ready: Option<Script>,
    pub list: ActLibrary,
    /// The acts of that list whose name or line won't do, each with why: the others are there.
    pub left_out: Vec<String>,
}

impl Library {
    pub fn new(runner: Runner, folders: Vec<PathBuf>) -> Self {
        Self {
            runner: Some(runner),
            folders,
            ..Self::default()
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.list.acts.iter().any(|act| act.name == name)
    }

    /// The act `name`, begun.
    pub fn begin(&mut self, name: &str, args: Map<String, Value>) -> io::Result<Script> {
        let runner = self.runner.as_ref();
        let runner = runner.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let first = json!({"act": name, "args": args});
        // One that is gone takes no line: another is started, as if none had waited.
        if let Some(mut ready) = self.ready.take()
            && ready.tell(&first).is_ok()
        {
            return Ok(ready);
        }
        runner.start(&self.folders, &first)
    }

    pub(crate) fn files(&self) -> Vec<File> {
        let inside = |folder: PathBuf| {
            let entries = std::fs::read_dir(folder).into_iter().flatten();
            entries.flatten().map(|entry| entry.path())
        };
        // The acts, and what they are made of: a pose changed is another act too.
        let kinds = (self.folders.iter()).flat_map(|folder| inside(folder.clone()));
        let mut files: Vec<File> = kinds
            .flat_map(inside)
            .filter_map(|file| {
                let about = std::fs::metadata(&file).ok()?;
                (about.is_file()).then(|| (file, about.len(), about.modified().ok()))
            })
            .collect();
        files.sort();
        files
    }

    /// Asks for the list when a file has changed. One that wasn't read is asked for again
    /// at the next look.
    pub fn look(&mut self) -> io::Result<()> {
        let Some(runner) = &self.runner else {
            return Ok(());
        };
        if self.ready.is_none() {
            self.ready = Some(runner.open(&self.folders)?);
        }
        let files = self.files();
        if self.asking.is_some() || self.files.as_ref() == Some(&files) {
            return Ok(());
        }
        let script = runner.start(&self.folders, &json!({"list": true}))?;
        self.asking = Some((script, files));
        Ok(())
    }

    /// Whether a new list came, or why it didn't.
    pub fn read(&mut self) -> Result<bool, String> {
        let Some((script, _)) = &self.asking else {
            return Ok(false);
        };
        let said = match script.next() {
            Ok(None) => return Ok(false),
            Ok(Some(Line {
                acts: Some(acts), ..
            })) => Ok(acts),
            Ok(Some(_)) => Err("no list in its answer".to_owned()),
            Err(why) => Err(why),
        };
        let files = self.asking.take().map(|(_, files)| files);
        let mut acts = match said {
            Ok(acts) => acts,
            Err(why) if self.unread.as_ref() == Some(&why) => return Ok(false),
            Err(why) => {
                self.unread = Some(why.clone());
                return Err(why);
            }
        };
        (self.files, self.unread) = (files, None);
        let mut left_out = Vec::new();
        acts.retain(|act| {
            let bad = act.check().err();
            left_out.extend(bad.iter().map(|why| format!("{:?}: {}", act.name, why.0)));
            bad.is_none()
        });
        let list = ActLibrary { acts };
        let new = list != self.list || left_out != self.left_out;
        (self.list, self.left_out) = (list, left_out);
        Ok(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Says who it is once it is told what to play.
    fn library(script: &str) -> Library {
        let words = ["sh", "-c", script, "sh"].map(str::to_owned);
        Library::new(Runner::Command(words.to_vec()), Vec::new())
    }

    fn says(script: &Script) -> String {
        loop {
            match script.next() {
                Ok(Some(line)) => return line.id.unwrap(),
                Ok(None) => thread::sleep(Duration::from_millis(1)),
                Err(why) => return why,
            }
        }
    }

    /// An act goes to the script that waits for it, and the next look has another one waiting. One that
    /// went meanwhile costs its start alone.
    #[test]
    fn an_act_begins_in_the_script_that_waits_for_it() {
        let mut library = library(r#"read told; echo "{\"id\": \"$$\"}"; read more"#);
        for _ in 0..2 {
            library.look().unwrap();
            let waits = library.ready.as_ref().unwrap().child.as_ref().unwrap().id();
            let act = library.begin("nod", Map::new()).unwrap();
            assert_eq!(says(&act), waits.to_string());
            assert!(library.ready.is_none());
        }
        library.look().unwrap();
        let ready = library.ready.as_mut().unwrap().child.as_mut().unwrap();
        let gone = ready.id();
        ready.kill().unwrap();
        ready.wait().unwrap();
        // It is gone once nobody has its end of the socket any more. A program that another test starts at that
        // moment has a copy of it, until that program itself runs.
        let shut = says(library.ready.as_ref().unwrap());
        assert_eq!(shut, "it went with no last word");
        let act = library.begin("nod", Map::new()).unwrap();
        let another = says(&act).parse::<u32>().unwrap();
        assert_ne!(another, gone);
    }
}
