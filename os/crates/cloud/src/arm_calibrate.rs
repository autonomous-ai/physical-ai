//! The arm calibrated from the app (#13226, `docs/cloud.md`, "The arm calibrated from the app").
//!
//! `arm.calibrate.start` asks root's helper for changes after setup (`pai-setup change`, [`crate::settings::SOCKET`]), in a
//! unit of its own for each connection: it outlives this program, so a loose arm is never left to a body that starts. Each
//! line it says goes to the app on the same kind, with the start's `request_id`; `arm.calibrate.finish` and
//! `arm.calibrate.cancel` go back to it, a line each.
use crate::settings::Outcome;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `{"way": "quick" | "calibrate", "request_id"}`: taken `starting` at once, then every line of
/// it on this same kind until `up`, `nothing_to_do` or `refused`.
pub const START_KIND: &str = "arm.calibrate.start";

/// `{"request_id"}`: the arm lies folded again and the hands are off.
pub const FINISH_KIND: &str = "arm.calibrate.finish";

/// `{"request_id"}`: the owner stops it; the start then ends `refused`.
pub const CANCEL_KIND: &str = "arm.calibrate.cancel";

/// The kinds, in the order `system.info`'s `can` lists them.
pub const KINDS: [&str; 3] = [START_KIND, FINISH_KIND, CANCEL_KIND];

/// How long the helper may say nothing before it counts as gone: past its own longest quiet
/// (200 s between two reminders, 150 s for the arm's start).
const QUIET: Duration = Duration::from_secs(6 * 60);

/// How long a line to the helper may take.
const TAKES: Duration = Duration::from_secs(5);

/// The most a whole calibration may say.
const MOST: u64 = 256 * 1_024;

/// Whether the lamp has an arm of its own to calibrate, as `pai-body.service` has it: a body part, or no robot file yet, and
/// the numbers it folds to.
fn has_an_arm(root: &Path) -> bool {
    let there = |path: &str| root.join(path).exists();
    (there("etc/pai/parts/body") || !there("etc/pai/robot.toml")) && there("etc/pai/body/lamp.env")
}

/// The one under way: whose it is, and the way in to it.
#[derive(Debug)]
struct Run {
    request_id: String,
    helper: UnixStream,
}

/// The arm's calibration, one at a time.
#[derive(Debug)]
pub struct Arm {
    socket: PathBuf,
    root: PathBuf,
    run: Arc<Mutex<Option<Run>>>,
}

impl Arm {
    /// Asked at the helper's `socket`, for the lamp whose files are under `root`.
    pub fn at(socket: PathBuf, root: PathBuf) -> Self {
        Self {
            socket,
            root,
            run: Arc::default(),
        }
    }

    /// Whether there is a helper to ask, and an arm.
    pub fn here(&self) -> bool {
        self.socket.exists() && has_an_arm(&self.root)
    }

    /// Starts one for the app's `data`, its lines going to `done`. Why it can't start, once the
    /// app's id is known, is its last line as well: the app follows only lines with that id.
    pub fn start(&self, data: &Value, done: &Arc<Mutex<Vec<Outcome>>>) -> Result<(), String> {
        let way = data
            .get("way")
            .and_then(Value::as_str)
            .filter(|way| ["quick", "calibrate"].contains(way))
            .ok_or("way must be quick or calibrate")?;
        let id = crate::settings::request_id(data)?.ok_or("request_id is missing")?;
        let mut run = self.run.lock().map_err(|_| "not now".to_owned())?;
        if let Some(run) = &*run {
            // The same start again: the broker brings one twice when its ack is lost, and it goes on.
            if run.request_id != id {
                say(done, &id, refused("a calibration is already under way"));
            }
            return Ok(());
        }
        let Some((helper, lines)) = self.ask(way) else {
            say(done, &id, refused("the lamp's calibration is not running"));
            return Ok(());
        };
        *run = Some(Run {
            request_id: id.clone(),
            helper,
        });
        drop(run);
        let (run, done) = (self.run.clone(), done.clone());
        std::thread::spawn(move || {
            let mut ended = false;
            for line in BufReader::new(lines.take(MOST))
                .lines()
                .map_while(Result::ok)
            {
                let Some(line) = read(&line) else { continue };
                if ends(&line) {
                    ended = true;
                    // Before its last line is said: the app may start the other way on it.
                    over(&run, &id);
                }
                say(&done, &id, line);
            }
            if !ended {
                over(&run, &id);
                say(&done, &id, refused("the calibration ended by itself"));
            }
        });
        Ok(())
    }

    /// The helper asked for `way`: the way in, and its lines.
    fn ask(&self, way: &str) -> Option<(UnixStream, UnixStream)> {
        let mut helper = UnixStream::connect(&self.socket).ok()?;
        helper.set_read_timeout(Some(QUIET)).ok()?;
        helper.set_write_timeout(Some(TAKES)).ok()?;
        helper
            .write_all(format!("{}\n", json!({ "arm": way })).as_bytes())
            .ok()?;
        let lines = helper.try_clone().ok()?;
        Some((helper, lines))
    }

    /// The app's [`FINISH_KIND`] or [`CANCEL_KIND`], handed on to its own calibration. What comes
    /// of it is that one's next line.
    pub fn tell(&self, kind: &str, data: &Value) -> Result<(), String> {
        let none = || "no calibration under way".to_owned();
        let id = crate::settings::request_id(data)?;
        let mut run = self.run.lock().map_err(|_| none())?;
        let run = run
            .as_mut()
            .filter(|run| id.as_ref() == Some(&run.request_id))
            .ok_or_else(none)?;
        let word: &[u8] = if kind == FINISH_KIND {
            b"finish\n"
        } else {
            b"cancel\n"
        };
        run.helper.write_all(word).map_err(|_| none())
    }
}

/// A line of the helper's: a JSON object naming its `event`.
fn read(line: &str) -> Option<Value> {
    serde_json::from_str::<Value>(line.trim())
        .ok()
        .filter(|line| line.get("event").is_some_and(Value::is_string))
}

fn refused(why: &str) -> Value {
    json!({"event": "refused", "why": why})
}

/// Whether nothing of a calibration follows `line`.
fn ends(line: &Value) -> bool {
    ["up", "nothing_to_do", "refused"].contains(&line["event"].as_str().unwrap_or_default())
}

fn over(run: &Mutex<Option<Run>>, id: &str) {
    if let Ok(mut run) = run.lock()
        && run.as_ref().is_some_and(|run| run.request_id == id)
    {
        *run = None;
    }
}

fn say(done: &Mutex<Vec<Outcome>>, id: &str, line: Value) {
    if let Ok(mut done) = done.lock() {
        done.push(Outcome {
            kind: START_KIND.into(),
            result: Ok(Some(line)),
            request_id: Some(id.to_owned()),
            code: None,
        });
    }
}

/// `reply`'s status by the line it carries: `failure` with its `why` as the error for `refused`,
/// `success` for the other two that end it, `starting` for all before.
pub fn status(reply: &mut Value) {
    match reply["data"]["event"].as_str() {
        Some("up" | "nothing_to_do") | None => {}
        Some("refused") => {
            reply["error"] = reply["data"]["why"].clone();
            reply["status"] = json!("failure");
        }
        Some(_) => reply["status"] = json!("starting"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Changes;
    use std::os::unix::net::UnixListener;
    use std::time::Instant;

    fn identity() -> crate::wire::Identity {
        crate::wire::Identity {
            device: "lamp".into(),
            id: "d-42".into(),
            mac: "lamp-7f72".into(),
            ..Default::default()
        }
    }

    /// Changes that ask a helper of the test's own at a socket of its own.
    fn rig() -> (Arc<Changes>, UnixListener, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("change.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let own = folder.path().join("etc/pai/body");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("lamp.env"), "").unwrap();
        let changes = Changes::new(socket, Duration::from_secs(1)).of_the_lamp_at(folder.path());
        (changes, listener, folder)
    }

    /// The next `count` replies, as the app reads them.
    fn said(changes: &Changes, count: usize) -> Vec<Value> {
        let started = Instant::now();
        let mut said = Vec::new();
        while said.len() < count && started.elapsed() < Duration::from_secs(5) {
            said.extend(
                changes
                    .take()
                    .iter()
                    .map(|line| line.reply(&identity(), "t")),
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(said.len(), count, "{said:?}");
        said
    }

    fn start(changes: &Changes, way: &str, id: &str) -> Result<(), String> {
        changes.start_arm(&json!({"way": way, "request_id": id}))
    }

    /// Each line the helper says reaches the app on the start's own kind, with its id: `starting` until the one that ends it.
    /// Then the next can start at once.
    #[test]
    fn every_line_comes_back_with_the_starts_id_and_the_last_one_ends_it() {
        let (changes, listener, _folder) = rig();
        assert!(changes.arm_on());
        start(&changes, "quick", "a-1").unwrap();
        let (mut helper, _) = listener.accept().unwrap();
        let mut asked = String::new();
        BufReader::new(helper.try_clone().unwrap())
            .read_line(&mut asked)
            .unwrap();
        assert_eq!(asked, "{\"arm\":\"quick\"}\n");
        helper
            .write_all(b"{\"event\": \"numbers\", \"text\": \"For support: \"}\nno line of ours\n{\"event\": \"nothing_to_do\"}\n")
            .unwrap();
        let lines = said(&changes, 2);
        assert!(lines.iter().all(|line| line["kind"] == START_KIND));
        assert_eq!(lines[0]["status"], "starting");
        assert_eq!(
            lines[0]["data"],
            json!({"event": "numbers", "text": "For support: ", "request_id": "a-1"})
        );
        assert_eq!(lines[1]["status"], "success");
        assert_eq!(lines[1]["data"]["request_id"], "a-1");
        start(&changes, "calibrate", "a-2").unwrap();
        drop(helper);
        let (mut helper, _) = listener.accept().unwrap();
        helper
            .write_all(b"{\"event\": \"refused\", \"why\": \"cancelled.\", \"loose\": true}\n")
            .unwrap();
        let last = said(&changes, 1).remove(0);
        assert_eq!(last["status"], "failure");
        assert_eq!(last["error"], "cancelled.");
        assert_eq!(
            last["data"],
            json!({"event": "refused", "why": "cancelled.", "loose": true, "request_id": "a-2"})
        );
    }

    /// Finish and cancel reach the calibration they name, and no other. A second start is refused under its own id, and the
    /// first goes on; the first one brought twice is no second.
    #[test]
    fn finish_and_cancel_reach_the_one_under_way_and_a_second_start_is_refused() {
        let (changes, listener, _folder) = rig();
        let tell = |kind: &str, id: &str| changes.tell_arm(kind, &json!({"request_id": id}));
        assert!(tell(FINISH_KIND, "a-1").is_err(), "none under way");
        start(&changes, "calibrate", "a-1").unwrap();
        let (helper, _) = listener.accept().unwrap();
        let mut heard = BufReader::new(helper.try_clone().unwrap()).lines();
        assert_eq!(heard.next().unwrap().unwrap(), "{\"arm\":\"calibrate\"}");
        assert!(tell(CANCEL_KIND, "b-9").is_err(), "another's");
        assert!(changes.tell_arm(FINISH_KIND, &json!({})).is_err());
        start(&changes, "calibrate", "a-1").unwrap();
        start(&changes, "quick", "b-9").unwrap();
        let refused = said(&changes, 1).remove(0);
        assert_eq!(refused["status"], "failure");
        assert_eq!(refused["error"], "a calibration is already under way");
        assert_eq!(refused["data"]["request_id"], "b-9");
        tell(FINISH_KIND, "a-1").unwrap();
        tell(CANCEL_KIND, "a-1").unwrap();
        assert_eq!(heard.next().unwrap().unwrap(), "finish");
        assert_eq!(heard.next().unwrap().unwrap(), "cancel");
    }

    /// Never left waiting: a helper that isn't there or goes without a last word is said as a refusal with the app's id.
    #[test]
    fn a_helper_that_is_gone_is_said_so() {
        let (changes, listener, folder) = rig();
        start(&changes, "quick", "a-1").unwrap();
        drop(listener.accept().unwrap());
        let last = said(&changes, 1).remove(0);
        assert_eq!(last["status"], "failure");
        assert_eq!(last["error"], "the calibration ended by itself");
        drop(listener);
        start(&changes, "quick", "a-2").unwrap();
        let last = said(&changes, 1).remove(0);
        assert_eq!(last["error"], "the lamp's calibration is not running");
        assert_eq!(last["data"]["request_id"], "a-2");
        drop(folder);
        assert!(!changes.arm_on(), "and the app isn't offered it");
        for data in [
            json!({"way": "quick"}),
            json!({"way": "all", "request_id": "a"}),
            json!({}),
        ] {
            assert!(changes.start_arm(&data).is_err(), "{data}");
        }
    }

    /// The app is offered it only where there is an arm: not on a robot whose file names no body, nor before the arm's own
    /// numbers are known.
    #[test]
    fn only_a_lamp_with_an_arm_offers_it() {
        let (changes, _listener, folder) = rig();
        let path = |name: &str| folder.path().join("etc/pai").join(name);
        assert!(changes.arm_on());
        std::fs::write(path("robot.toml"), "").unwrap();
        assert!(!changes.arm_on());
        std::fs::create_dir(path("parts")).unwrap();
        std::fs::write(path("parts/body"), "").unwrap();
        assert!(changes.arm_on());
        std::fs::remove_file(path("body/lamp.env")).unwrap();
        assert!(!changes.arm_on());
    }
}
