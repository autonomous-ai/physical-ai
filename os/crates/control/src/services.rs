//! A skill run's linked services (docs/control.md, "A skill run's linked
//! services", #6432): `service.read` and `service.write` on the run socket,
//! for the services the run's token names (`<code>-read`, `<code>-write`),
//! sent on to pai-services' tools socket, whose own gate answers them. No
//! service token ever reaches pai-control or the run: pai-services keeps
//! them in root's store, and a write is only prepared and held there for the
//! person's spoken yes. pai-services takes pai-control's cgroup for these two calls
//! only.
use crate::protocol::{Error, ErrorCode};
use serde_json::{Map, Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

/// pai-services' tools socket (`pai_services::tools::DIR`, `call.sock`).
pub const SOCKET: &str = "/run/pai-services/tools/call.sock";
/// How long a call may take: a mail box or a web service takes seconds.
pub const WAIT: Duration = Duration::from_secs(20);
/// The longest answer read: pai-services answers a run in one line under
/// 7 KiB (`pai_services::serve::RUN_ANSWER_MOST`), a longer read cut to
/// fit and marked `cut`, so 1 KiB of this is spare.
pub const ANSWER_MOST: u64 = 8 * 1024 + 1;

/// What a `service.read` or `service.write` is told on a door given no
/// services socket.
pub const OFF: &str = "a skill's linked services are off on this lamp";
/// What one from anyone but a skill's run is told.
pub const RUNS_ONLY: &str = "a linked service is a skill run's alone";

/// Where a run's service calls go.
#[derive(Clone)]
pub struct Services {
    socket: PathBuf,
    pub(crate) questions: Option<crate::tools::Tools>,
}

impl Services {
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            questions: None,
        }
    }

    /// The one line pai-services' tools socket takes for skill `skill`'s
    /// run `run`: its `service_read` or `service_write`, `service` among the
    /// args. The run's id goes beside it, for pai-services' `--run-calls`
    /// (the linked-service memory plan, slice 4); an older pai-services
    /// passes over it.
    pub fn line(
        skill: &str,
        run: &str,
        write: bool,
        service: &str,
        args: &Map<String, Value>,
    ) -> String {
        let mut args = args.clone();
        args.insert("service".to_owned(), json!(service));
        json!({
            "op": "call",
            "name": if write { "service_write" } else { "service_read" },
            "args": args,
            "skill": skill,
            "run": run,
        })
        .to_string()
    }

    /// `line` for a run minted for a skill's fixed write
    /// (`#6824`): with its run's id beside it
    /// (`pai_services::skill_writes::FIXED_WRITE_RUN`), so pai-services
    /// sends it only as the owner's kept yes has it, once a run.
    pub fn fixed_write(line: &str, run: &str) -> String {
        let mut value: Value = serde_json::from_str(line).unwrap_or_default();
        value["fixed_write_run"] = json!(run);
        value.to_string()
    }

    /// Attribute the run to a voice request without granting write permission.
    pub fn asked_aloud(line: &str, run: &str) -> String {
        let mut value: Value = serde_json::from_str(line).unwrap_or_default();
        value[pai_skills::TASK_ASKED_ALOUD_RUN] = json!(run);
        value.to_string()
    }

    /// Sends `line` and waits for its answer, off the door's lock: the
    /// reply's `result`, or pai-services' refusal in its own words.
    pub fn call(&self, line: &str) -> Result<Value, Error> {
        let mut call: Value = serde_json::from_str(line).unwrap_or_default();
        let write = call["name"] == "service_write" && call.get("fixed_write_run").is_none();
        let reply = if write {
            call["ask_person"] = json!(true);
            let reply = self.exchange(&call.to_string())?;
            self.ask(&call, &reply)?;
            reply
        } else {
            self.exchange(line)?
        };
        // Neither the receipt nor the answer ever goes back to a run.
        Ok(json!({"result": reply["result"]}))
    }

    fn ask(&self, call: &Value, reply: &Value) -> Result<(), Error> {
        use sha2::{Digest, Sha256};
        let refused = || {
            Error::new(
                ErrorCode::Refused,
                "the change could not be put to the person",
            )
        };
        let held = &reply["question"];
        let receipt = held["receipt"].as_str().ok_or_else(refused)?;
        let until_us = held["until_us"].as_u64().ok_or_else(refused)?;
        let read_back = reply["result"]["read_back"].as_str().ok_or_else(refused)?;
        let goes_to: Vec<String> =
            serde_json::from_value(held["goes_to"].clone()).map_err(|_| refused())?;
        let mut answer = json!({"op":"answer_person","run":call["run"],"skill":call["skill"],
            "receipt":receipt,"sha256":format!("{:x}",Sha256::digest(read_back.as_bytes())), "yes":false});
        let work = json!({"run":call["run"],"skill":call["skill"],"until_us":until_us});
        // Register the question while the authenticated run still exists. Do not
        // keep its script, or a service connection, open while the person answers.
        let Some(tools) = &self.questions else {
            let _ = self.exchange(&answer.to_string());
            return Err(refused());
        };
        let question = match tools.ask_change(work, read_back, &goes_to) {
            Ok(question) => question,
            Err(why) => {
                let _ = self.exchange(&answer.to_string());
                return Err(Error::new(ErrorCode::Refused, &why));
            }
        };
        let services = self.clone();
        let tools = tools.clone();
        std::thread::Builder::new()
            .spawn(move || {
                let said = tools.answer_to(&question);
                answer["yes"] = json!(said.as_ref().is_ok_and(|a| a["yes"] == true));
                // Never retry a send, even when the account gives no answer.
                let result = services.send_line(&answer.to_string());
                // Silence leaves no question to finish. An explicit no still needs
                // its cancellation receipt, even after the deadline.
                if matches!(said, Err(code) if matches!(code.as_str(), "no_answer" | "not_asked")) {
                    return;
                }
                let end = if answer["yes"] != true {
                    "cancelled"
                } else {
                    match result {
                        Ok(reply) if reply["ok"] == true => "done",
                        Ok(reply) if reply["ok"] == false && reply["unsure"] != true => "failed",
                        _ => "uncertain",
                    }
                };
                tools.finish_change(&question, end);
            })
            .map_err(|_| refused())?;
        Ok(())
    }

    fn exchange(&self, line: &str) -> Result<Value, Error> {
        let refused = |why: &str| Error::new(ErrorCode::Refused, why);
        let answer = self.send_line(line)?;
        if answer["ok"] == true {
            Ok(answer)
        } else {
            Err(refused(
                answer["error"]
                    .as_str()
                    .unwrap_or("pai-services refused it"),
            ))
        }
    }

    fn send_line(&self, line: &str) -> Result<Value, Error> {
        let refused = |why: &str| Error::new(ErrorCode::Refused, why);
        let gone = |_| refused("pai-services is not reachable");
        let mut stream = UnixStream::connect(&self.socket).map_err(gone)?;
        stream.set_read_timeout(Some(WAIT)).map_err(gone)?;
        stream.set_write_timeout(Some(WAIT)).map_err(gone)?;
        writeln!(stream, "{line}").map_err(gone)?;
        let mut answer = String::new();
        BufReader::new(stream.take(ANSWER_MOST))
            .read_line(&mut answer)
            .map_err(|_| refused("pai-services did not answer in time"))?;
        let answer: Value = serde_json::from_str(&answer)
            .map_err(|_| refused("pai-services gave an answer it can't read"))?;
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn the_line_names_the_function_the_service_and_the_skill() {
        let args: Map<String, Value> =
            serde_json::from_str(r#"{"what":"search","query":"is:unread"}"#).unwrap();
        let read: Value =
            serde_json::from_str(&Services::line("mail-count", "r1", false, "gmail", &args))
                .unwrap();
        assert_eq!(
            read,
            json!({"op":"call","name":"service_read","skill":"mail-count","run":"r1",
                "args":{"what":"search","query":"is:unread","service":"gmail"}})
        );
        let write: Value =
            serde_json::from_str(&Services::line("s", "r1", true, "github", &Map::new())).unwrap();
        assert_eq!(write["name"], "service_write");
        // A fixed write's run (#6824): its run's id beside
        // it, and nothing else changed.
        let line = Services::line("arrive-mail", "task-1", true, "gmail", &args);
        let fixed: Value = serde_json::from_str(&Services::fixed_write(&line, "task-1")).unwrap();
        let mut expected: Value = serde_json::from_str(&line).unwrap();
        expected["fixed_write_run"] = json!("task-1");
        assert_eq!(fixed, expected);
    }

    #[test]
    fn an_answer_is_its_result_and_a_refusal_its_words() {
        let dir =
            std::env::temp_dir().join(format!("lamp-control-services-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let socket = dir.join("call.sock");
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let served = std::thread::spawn(move || {
            for answer in [
                r#"{"ok":true,"result":{"items":[]}}"#,
                r#"{"ok":false,"error":"Gmail isn't linked to this lamp yet."}"#,
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                writeln!(stream, "{answer}").unwrap();
            }
        });
        let services = Services::new(socket.clone());
        assert_eq!(
            services.call("{}").unwrap(),
            json!({"result": {"items": []}})
        );
        let refused = services.call("{}").unwrap_err();
        assert_eq!(refused.code, ErrorCode::Refused);
        assert_eq!(refused.why, "Gmail isn't linked to this lamp yet.");
        served.join().unwrap();
        // Nobody there: refused in words.
        let _ = std::fs::remove_file(&socket);
        assert_eq!(
            services.call("{}").unwrap_err().why,
            "pai-services is not reachable"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
